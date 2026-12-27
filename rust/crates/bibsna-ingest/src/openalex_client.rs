//! OpenAlex REST + OQL client (master §9), built on `ureq` with the Rustls
//! provider (ADR-0005/0011). Verified against the official OpenAlex docs
//! (December 2026):
//! - cursor pagination (`cursor=*` first, then `meta.next_cursor`);
//!   following the cursor past the first page requires an API key;
//! - `per_page` maximum 100;
//! - OQL validation `GET /query/oql/{query}` (free), execution
//!   `POST /` with JSON body `{"oql": "..."}`;
//! - server-side ~5s search limit returning partial results
//!   (`meta.timed_out`).
//!
//! SSRF posture: the base URL is a fixed allowlist
//! (`https://api.openalex.org`); every constructed URL is validated before
//! sending; redirects are disabled (`max_redirects(0)`); the client never
//! fetches URLs taken from imported metadata. The optional API key travels
//! only in the `Authorization: Bearer` header — never in URLs, logs, errors,
//! or caches.

use crate::error::{IngestError, Result};
use crate::openalex_parse::{parse_openalex_page, OpenAlexPageMeta};
use bibsna_model::text::normalize_openalex_id;
use bibsna_model::{
    emit_progress, CancellationToken, PaperRecord, ProgressCallback, ProgressEvent, ResourceLimits,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fmt;
use std::time::Duration;

/// Client configuration. The API key is optional; without it only the first
/// cursor page is retrievable (OpenAlex policy).
#[derive(Clone)]
pub struct OpenAlexConfig {
    pub base_url: String,
    pub api_key: Option<String>,
    pub timeout_secs: u64,
    pub max_response_bytes: usize,
    pub max_retries: u32,
    pub user_agent: String,
    pub max_pages: usize,
}

impl fmt::Debug for OpenAlexConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let api_key = self.api_key.as_ref().map(|_| "[redacted]");
        formatter
            .debug_struct("OpenAlexConfig")
            .field("base_url", &self.base_url)
            .field("api_key", &api_key)
            .field("timeout_secs", &self.timeout_secs)
            .field("max_response_bytes", &self.max_response_bytes)
            .field("max_retries", &self.max_retries)
            .field("user_agent", &self.user_agent)
            .field("max_pages", &self.max_pages)
            .finish()
    }
}

impl Default for OpenAlexConfig {
    fn default() -> Self {
        Self {
            base_url: "https://api.openalex.org".to_string(),
            api_key: None,
            timeout_secs: 30,
            max_response_bytes: 64 * 1024 * 1024,
            max_retries: 2,
            user_agent: "Biblionexa/1.0 (+bibsna-ingest; ureq rustls)".to_string(),
            max_pages: 10_000,
        }
    }
}

/// Outcome of a paginated works fetch.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenAlexFetchOutcome {
    pub records: Vec<PaperRecord>,
    /// True when the server reported a timeout/partial result on any page.
    pub partial: bool,
    pub pages_fetched: usize,
    pub total_count: Option<u64>,
    /// Cursor for the next page (`execute_oql` only); `None` when exhausted.
    #[serde(default)]
    pub next_cursor: Option<String>,
}

/// Percent-encode a query component (RFC 3986 unreserved kept literal).
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Validate that a URL belongs to the fixed OpenAlex allowlist (SSRF guard).
pub fn validate_openalex_url(url: &str) -> Result<()> {
    let Some(rest) = url.strip_prefix("https://") else {
        return Err(IngestError::InvalidUrl(
            "only https:// URLs are allowed".to_string(),
        ));
    };
    if rest.contains('@') {
        return Err(IngestError::InvalidUrl(
            "userinfo in URL is not allowed".to_string(),
        ));
    }
    let host = rest.split('/').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    // Reject explicit non-443 ports.
    if let Some(port) = rest.split('/').next().unwrap_or("").split(':').nth(1) {
        if port != "443" {
            return Err(IngestError::InvalidUrl(format!(
                "port {port} is not allowed"
            )));
        }
    }
    if host != "api.openalex.org" {
        return Err(IngestError::InvalidUrl(format!(
            "host '{host}' is not in the OpenAlex allowlist"
        )));
    }
    Ok(())
}

/// Thin blocking OpenAlex client with bounded retries and cancellation
/// checkpoints between pages.
pub struct OpenAlexClient {
    config: OpenAlexConfig,
    agent: ureq::Agent,
}

impl OpenAlexClient {
    /// Build a client from configuration.
    pub fn new(config: OpenAlexConfig) -> Self {
        let agent_config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(config.timeout_secs.max(1))))
            .http_status_as_error(false)
            .max_redirects(0)
            .build();
        let agent: ureq::Agent = agent_config.into();
        Self { config, agent }
    }

    /// Client with default configuration (no API key).
    pub fn without_key() -> Self {
        Self::new(OpenAlexConfig::default())
    }

    /// Whether an API key is configured (never exposes the key itself).
    pub fn has_api_key(&self) -> bool {
        self.config
            .api_key
            .as_deref()
            .map(|k| !k.is_empty())
            .unwrap_or(false)
    }

    fn build_url(&self, path_and_query: &str) -> Result<String> {
        let url = format!(
            "{}{}",
            self.config.base_url.trim_end_matches('/'),
            path_and_query
        );
        validate_openalex_url(&url)?;
        Ok(url)
    }

    fn sleep_backoff(&self, attempt: u32, token: &CancellationToken) -> Result<()> {
        let millis = 250u64.saturating_mul(1u64 << attempt.min(4));
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_millis(millis) {
            token.check()?;
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    /// GET helper returning the response body string, honoring status/retry
    /// policy and the response-size ceiling (checked after read; redirects
    /// disabled and host allowlisted bound the exposure).
    fn get_text(&self, url: &str, token: &CancellationToken) -> Result<String> {
        self.request_text("GET", url, None, token)
    }

    fn request_text(
        &self,
        method: &str,
        url: &str,
        json_body: Option<&Value>,
        token: &CancellationToken,
    ) -> Result<String> {
        validate_openalex_url(url)?;
        let mut attempt: u32 = 0;
        loop {
            token.check()?;
            let user_agent = self.config.user_agent.as_str();
            let api_key = self.config.api_key.as_deref().filter(|k| !k.is_empty());
            // ureq typestate: POST builders carry a body (send/send_json),
            // GET builders do not (call only). JSON bodies require POST.
            if json_body.is_some() && method != "POST" {
                return Err(IngestError::parse("JSON request bodies require POST"));
            }
            let send_result = match (method, json_body) {
                ("POST", Some(body)) => {
                    let mut req = self.agent.post(url).header("User-Agent", user_agent);
                    if let Some(key) = api_key {
                        req = req.header("Authorization", format!("Bearer {key}"));
                    }
                    req.header("Content-Type", "application/json")
                        .send_json(body)
                }
                ("POST", None) => {
                    let mut req = self.agent.post(url).header("User-Agent", user_agent);
                    if let Some(key) = api_key {
                        req = req.header("Authorization", format!("Bearer {key}"));
                    }
                    req.send(b"")
                }
                _ => {
                    let mut req = self.agent.get(url).header("User-Agent", user_agent);
                    if let Some(key) = api_key {
                        req = req.header("Authorization", format!("Bearer {key}"));
                    }
                    req.call()
                }
            };
            match send_result {
                Ok(mut response) => {
                    let status = response.status().as_u16();
                    if (200..300).contains(&status) {
                        let text = response
                            .body_mut()
                            .read_to_string()
                            .map_err(|e| IngestError::Network(e.to_string()))?;
                        if text.len() > self.config.max_response_bytes {
                            return Err(IngestError::ResponseTooLarge);
                        }
                        return Ok(text);
                    }
                    if (status == 429 || status >= 500) && attempt < self.config.max_retries {
                        attempt += 1;
                        self.sleep_backoff(attempt, token)?;
                        continue;
                    }
                    return Err(IngestError::HttpStatus(status));
                }
                Err(ureq::Error::StatusCode(code)) => {
                    if (code == 429 || code >= 500) && attempt < self.config.max_retries {
                        attempt += 1;
                        self.sleep_backoff(attempt, token)?;
                        continue;
                    }
                    return Err(IngestError::HttpStatus(code));
                }
                Err(other) => {
                    if attempt < self.config.max_retries {
                        attempt += 1;
                        self.sleep_backoff(attempt, token)?;
                        continue;
                    }
                    return Err(IngestError::Network(other.to_string()));
                }
            }
        }
    }

    fn fetch_page(
        &self,
        path_and_query: &str,
        limits: &ResourceLimits,
        token: &CancellationToken,
    ) -> Result<(Value, OpenAlexPageMeta)> {
        let url = self.build_url(path_and_query)?;
        let text = self.get_text(&url, token)?;
        if u64::try_from(text.len()).unwrap_or(u64::MAX) > limits.max_http_response_bytes {
            return Err(IngestError::ResponseTooLarge);
        }
        let value: Value =
            serde_json::from_str(&text).map_err(|e| IngestError::Json(e.to_string()))?;
        let meta = OpenAlexPageMeta {
            count: value
                .get("meta")
                .and_then(|m| m.get("count"))
                .and_then(|c| c.as_u64()),
            next_cursor: value
                .get("meta")
                .and_then(|m| m.get("next_cursor"))
                .and_then(|c| c.as_str())
                .map(|s| s.to_string()),
            timed_out: value
                .get("meta")
                .and_then(|m| m.get("timed_out"))
                .and_then(|t| t.as_bool())
                .unwrap_or(false),
        };
        Ok((value, meta))
    }

    /// Search works with cursor pagination.
    ///
    /// `search` maps to the `search=` parameter, `filter` to `filter=`.
    /// Pagination stops at `max_records`, at the configured page ceiling, or
    /// when the server offers no further cursor. Records are de-duplicated
    /// across pages by OpenAlex id.
    #[allow(clippy::too_many_arguments)]
    pub fn search_works(
        &self,
        search: Option<&str>,
        filter: Option<&str>,
        per_page: usize,
        max_records: usize,
        limits: &ResourceLimits,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<OpenAlexFetchOutcome> {
        token.check()?;
        limits.ensure_record_count(max_records)?;
        if max_records == 0 || self.config.max_pages == 0 || limits.max_pagination_pages == 0 {
            emit_progress(
                progress,
                ProgressEvent::new("openalex-search", "fetch", 1.0, "no pages requested")
                    .with_counts(0, 0),
            );
            return Ok(OpenAlexFetchOutcome {
                records: Vec::new(),
                partial: false,
                pages_fetched: 0,
                total_count: None,
                next_cursor: None,
            });
        }
        let per_page = per_page.clamp(1, 100);
        let mut cursor = "*".to_string();
        let mut records: Vec<PaperRecord> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut partial = false;
        let mut pages = 0usize;
        let mut total_count: Option<u64> = None;

        loop {
            token.check()?;
            if pages >= self.config.max_pages || pages >= limits.max_pagination_pages {
                break;
            }
            let mut query = format!("per_page={per_page}&cursor={}", percent_encode(&cursor));
            if let Some(s) = search {
                query.push_str(&format!("&search={}", percent_encode(s)));
            }
            if let Some(f) = filter {
                query.push_str(&format!("&filter={}", percent_encode(f)));
            }
            let (value, meta) = self.fetch_page(&format!("/works?{query}"), limits, token)?;
            pages += 1;
            if meta.timed_out {
                partial = true;
            }
            if total_count.is_none() {
                total_count = meta.count;
            }
            let (page_records, page_meta, _skipped) = parse_openalex_page(&value, limits)?;
            if page_meta.timed_out {
                partial = true;
            }
            let page_len = page_records.len();
            for rec in page_records {
                let dedup_key = rec.openalex_id.clone().unwrap_or_else(|| rec.id.clone());
                if seen.insert(dedup_key) {
                    records.push(rec);
                    if records.len() >= max_records {
                        break;
                    }
                }
            }
            emit_progress(
                progress,
                ProgressEvent::new(
                    "openalex-search",
                    "fetch",
                    if max_records == 0 {
                        1.0
                    } else {
                        (records.len() as f64 / max_records as f64).clamp(0.0, 1.0)
                    },
                    "fetched page",
                )
                .with_counts(records.len() as u64, max_records as u64),
            );
            if records.len() >= max_records || page_len == 0 {
                break;
            }
            match meta.next_cursor {
                Some(next) if !next.is_empty() => {
                    if !self.has_api_key() {
                        // OpenAlex requires a key to follow the cursor.
                        return Err(IngestError::Network(
                            "OpenAlex cursor pagination beyond the first page requires an API key"
                                .to_string(),
                        ));
                    }
                    cursor = next;
                }
                _ => break,
            }
        }
        Ok(OpenAlexFetchOutcome {
            records,
            partial,
            pages_fetched: pages,
            total_count,
            next_cursor: None,
        })
    }

    /// Fetch a single work by OpenAlex id.
    pub fn fetch_work_by_id(
        &self,
        openalex_id: &str,
        limits: &ResourceLimits,
        token: &CancellationToken,
    ) -> Result<PaperRecord> {
        let id = normalize_openalex_id(openalex_id).ok_or_else(|| {
            IngestError::InvalidInput(format!("invalid OpenAlex id: {openalex_id}"))
        })?;
        let (value, _meta) = self.fetch_page(&format!("/works/{id}"), limits, token)?;
        crate::openalex_parse::parse_openalex_work(&value, limits)
    }

    /// Validate an OQL query (free endpoint; returns the server's verdict
    /// text so callers can show it to users).
    pub fn validate_oql(&self, query: &str, token: &CancellationToken) -> Result<String> {
        let url = self.build_url(&format!("/query/oql/{}", percent_encode(query)))?;
        self.get_text(&url, token)
    }

    /// Execute an OQL query via `POST /` with a JSON body; returns the first
    /// page parsed like a works list (cursor continuation is available
    /// through a follow-up call by the caller).
    pub fn execute_oql(
        &self,
        query: &str,
        per_page: usize,
        cursor: Option<&str>,
        limits: &ResourceLimits,
        token: &CancellationToken,
    ) -> Result<OpenAlexFetchOutcome> {
        let per_page = per_page.clamp(1, 100);
        let mut path = format!("/?per_page={per_page}");
        if let Some(c) = cursor {
            path.push_str(&format!("&cursor={}", percent_encode(c)));
        }
        let url = self.build_url(&path)?;
        let body = serde_json::json!({ "oql": query });
        let text = self.request_text("POST", &url, Some(&body), token)?;
        if u64::try_from(text.len()).unwrap_or(u64::MAX) > limits.max_http_response_bytes {
            return Err(IngestError::ResponseTooLarge);
        }
        let value: Value =
            serde_json::from_str(&text).map_err(|e| IngestError::Json(e.to_string()))?;
        let (records, meta, _skipped) = parse_openalex_page(&value, limits)?;
        limits.ensure_record_count(records.len())?;
        Ok(OpenAlexFetchOutcome {
            partial: meta.timed_out,
            records,
            pages_fetched: 1,
            total_count: meta.count,
            next_cursor: meta.next_cursor,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssrf_guard_allows_only_openalex_https() {
        assert!(validate_openalex_url("https://api.openalex.org/works?cursor=*").is_ok());
        assert!(validate_openalex_url("http://api.openalex.org/works").is_err());
        assert!(validate_openalex_url("https://evil.example.com/works").is_err());
        assert!(validate_openalex_url("https://user@api.openalex.org/works").is_err());
        assert!(validate_openalex_url("https://api.openalex.org:8443/works").is_err());
        assert!(validate_openalex_url("https://api.openalex.org.evil.com/works").is_err());
    }

    #[test]
    fn percent_encoding() {
        assert_eq!(percent_encode("a b:c/d"), "a%20b%3Ac%2Fd");
        assert_eq!(percent_encode("plain-._~"), "plain-._~");
    }

    #[test]
    fn build_url_stays_on_allowlist() {
        let client = OpenAlexClient::without_key();
        let url = client.build_url("/works?per_page=10").expect("url");
        assert!(url.starts_with("https://api.openalex.org/works"));
    }

    #[test]
    fn api_key_is_redacted_from_debug_output() {
        let config = OpenAlexConfig {
            api_key: Some("test-only-secret".to_string()),
            ..OpenAlexConfig::default()
        };
        let debug = format!("{config:?}");
        assert!(!debug.contains("test-only-secret"));
        assert!(debug.contains("[redacted]"));
    }

    #[test]
    fn fetch_outcome_has_a_neutral_json_envelope() {
        let outcome = OpenAlexFetchOutcome {
            records: Vec::new(),
            partial: true,
            pages_fetched: 2,
            total_count: Some(3),
            next_cursor: None,
        };
        let value = serde_json::to_value(&outcome).expect("outcome JSON");
        assert_eq!(value["partial"], true);
        assert_eq!(value["pages_fetched"], 2);
        assert_eq!(value["total_count"], 3);
        assert!(value.get("api_key").is_none());
    }

    #[test]
    fn zero_record_search_returns_without_network_access() {
        let outcome = OpenAlexClient::without_key()
            .search_works(
                None,
                None,
                10,
                0,
                &ResourceLimits::default(),
                &CancellationToken::new(),
                &None,
            )
            .expect("empty search");
        assert!(outcome.records.is_empty());
        assert_eq!(outcome.pages_fetched, 0);
        assert!(!outcome.partial);

        let token = CancellationToken::new();
        token.cancel();
        let error = OpenAlexClient::without_key()
            .search_works(None, None, 10, 0, &ResourceLimits::default(), &token, &None)
            .expect_err("cancelled empty search");
        assert!(matches!(error, IngestError::Cancelled));
    }
}
