//! T3-14 — Open-access, retraction and funding enrichment: request planning.
//!
//! This module plans network work without performing it:
//!
//! * DOIs are normalised, de-duplicated and split into OpenAlex batches of at
//!   most [`MAX_BATCH`] DOIs (`filter=doi:d1|d2|...`).
//! * The request URL uses a fixed host constant; no caller-supplied host is ever
//!   used, so the SSRF surface of this step is zero.
//! * HTTP 429 back-off is computed here: `Retry-After` is honoured but capped,
//!   otherwise exponential back-off with a ceiling is used.
//! * Retracted records produce an explicit warning text for SLR/meta-analysis corpora.
//!
//! [`fetch_openalex_works`] performs the actual fetching through the
//! validated pipeline in [`crate::fetch`] (URL guard, DNS pin, TLS transport,
//! retry on 429/5xx); planning stays pure and never touches the network.

use crate::fetch::{PoliteRateLimiter, Resolver, Sleeper, Transport, fetch_validated_retry};
use res_model::{CancellationToken, ModelError, ModelResult};
use serde_json::Value;

/// OpenAlex works endpoint (fixed host, RES-HC-07 / SSRF guard).
pub const OPENALEX_WORKS: &str = "https://api.openalex.org/works";
/// Maximum DOIs per OpenAlex request.
pub const MAX_BATCH: usize = 50;
/// Maximum HTTP attempts for one batch.
pub const MAX_ATTEMPTS: u32 = 5;
const BACKOFF_BASE_MS: u64 = 500;
const BACKOFF_CAP_MS: u64 = 30_000;

/// Normalise a DOI: trim, strip resolver prefix, lowercase. Rejects non-DOI text.
pub fn normalise_doi(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let bare = trimmed
        .strip_prefix("https://doi.org/")
        .or_else(|| trimmed.strip_prefix("http://doi.org/"))
        .or_else(|| trimmed.strip_prefix("doi:"))
        .unwrap_or(trimmed)
        .trim()
        .to_lowercase();
    let (prefix, suffix) = bare.split_once('/')?;
    let registrant = prefix.strip_prefix("10.")?;
    let well_formed = registrant.len() >= 4
        && registrant.chars().all(|c| c.is_ascii_digit() || c == '.')
        && !suffix.is_empty()
        && !bare.chars().any(char::is_whitespace);
    if well_formed { Some(bare) } else { None }
}

/// Normalise, de-duplicate (first occurrence wins) and split DOIs into batches.
/// Invalid DOIs are reported as an error with their index.
pub fn plan_batches(dois: &[String], batch_size: usize) -> ModelResult<Vec<Vec<String>>> {
    if batch_size == 0 || batch_size > MAX_BATCH {
        return Err(ModelError::InvalidInput(format!(
            "batch size must be within 1..={MAX_BATCH}"
        )));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut unique = Vec::new();
    for (index, raw) in dois.iter().enumerate() {
        let doi = normalise_doi(raw).ok_or_else(|| {
            ModelError::InvalidInput(format!("doi at index {index} is not valid"))
        })?;
        if seen.insert(doi.clone()) {
            unique.push(doi);
        }
    }
    Ok(unique.chunks(batch_size).map(<[String]>::to_vec).collect())
}

/// Percent-encode a DOI for a query value. Unreserved characters and `/` stay as-is.
fn encode_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Caller-supplied provider identity (RES-HC-13): an optional contact
/// e-mail (`mailto`, required by Unpaywall, honoured where the provider
/// supports it) and an optional provider API key belonging to the user.
/// Nothing is ever hard-coded, logged, or persisted by this crate.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProviderConfig {
    /// Contact e-mail for polite-pool / mailto parameters.
    pub mailto: Option<String>,
    /// User-owned API key (sent as the `api_key` query parameter).
    pub api_key: Option<String>,
}

impl ProviderConfig {
    /// OpenAlex rate ceiling implied by this config (requests/second).
    pub fn openalex_rps(&self) -> f64 {
        match &self.api_key {
            Some(key) if !key.trim().is_empty() => crate::fetch::OPENALEX_AUTHENTICATED_RPS,
            _ => crate::fetch::OPENALEX_UNAUTHENTICATED_RPS,
        }
    }

    /// Validate the configured identity before any request is planned:
    /// e-mail shape and key hygiene (no whitespace/control characters,
    /// bounded length). Keys are never trimmed silently into a different
    /// credential — outer whitespace is rejected, not repaired.
    pub fn validate(&self) -> ModelResult<()> {
        if let Some(mailto) = &self.mailto {
            let ok = mailto.len() <= 254
                && mailto.contains('@')
                && !mailto.chars().any(|c| c.is_whitespace() || c.is_control());
            if !ok {
                return Err(ModelError::InvalidInput(
                    "mailto must be a single e-mail address without whitespace".into(),
                ));
            }
        }
        if let Some(key) = &self.api_key {
            let ok = !key.is_empty()
                && key.len() <= 256
                && key.chars().all(|c| !c.is_whitespace() && !c.is_control());
            if !ok {
                return Err(ModelError::InvalidInput(
                    "api_key must be non-empty without whitespace".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Build the OpenAlex URL for one batch. The `|` separator stays literal.
pub fn openalex_batch_url(batch: &[String]) -> ModelResult<String> {
    openalex_batch_url_with(batch, &ProviderConfig::default())
}

/// [`openalex_batch_url`] with the caller's provider identity applied:
/// `mailto=` and/or `api_key=` query parameters follow §22.1/RES-HC-13.
pub fn openalex_batch_url_with(batch: &[String], config: &ProviderConfig) -> ModelResult<String> {
    config.validate()?;
    if batch.is_empty() || batch.len() > MAX_BATCH {
        return Err(ModelError::InvalidInput(format!(
            "batch must contain 1..={MAX_BATCH} DOIs"
        )));
    }
    let filter = batch
        .iter()
        .map(|d| encode_component(d.as_str()))
        .collect::<Vec<String>>()
        .join("|");
    // `grants` was removed from Works by OpenAlex (select=grants now returns
    // HTTP 400); funders/awards are its replacements (help.openalex.org/api/deprecations).
    let mut url = format!(
        "{OPENALEX_WORKS}?filter=doi:{filter}&per-page={MAX_BATCH}&select=doi,open_access,is_retracted,funders,awards"
    );
    if let Some(mailto) = &config.mailto {
        url.push_str(&format!("&mailto={}", encode_component(mailto)));
    }
    if let Some(key) = &config.api_key {
        url.push_str(&format!("&api_key={}", encode_component(key)));
    }
    // RES-HC-11: every outbound scholarly URL passes the netguard before use.
    crate::netguard::validate_url(&url)?;
    Ok(url)
}

/// Back-off before retry `attempt` (0-based). `retry_after_s` comes from the server.
/// Returns `None` once the attempt budget is exhausted.
pub fn backoff_ms(attempt: u32, retry_after_s: Option<u64>) -> Option<u64> {
    if attempt + 1 >= MAX_ATTEMPTS {
        return None;
    }
    if let Some(seconds) = retry_after_s {
        return Some(seconds.saturating_mul(1000).min(BACKOFF_CAP_MS));
    }
    let exp = BACKOFF_BASE_MS.saturating_mul(1u64 << attempt.min(16));
    Some(exp.min(BACKOFF_CAP_MS))
}

/// Plan all batch URLs, checking cancellation between batches.
pub fn plan_requests(
    dois: &[String],
    batch_size: usize,
    cancel: &CancellationToken,
) -> ModelResult<Vec<String>> {
    plan_requests_with(dois, batch_size, &ProviderConfig::default(), cancel)
}

/// [`plan_requests`] with a provider identity applied (`mailto`/`api_key`).
pub fn plan_requests_with(
    dois: &[String],
    batch_size: usize,
    config: &ProviderConfig,
    cancel: &CancellationToken,
) -> ModelResult<Vec<String>> {
    let mut urls = Vec::new();
    for batch in plan_batches(dois, batch_size)? {
        cancel.checkpoint()?;
        urls.push(openalex_batch_url_with(&batch, config)?);
    }
    Ok(urls)
}

/// Warning text for a corpus containing retracted articles; `None` when none are retracted.
pub fn retraction_warning(retracted_dois: &[String]) -> Option<String> {
    if retracted_dois.is_empty() {
        return None;
    }
    let mut list: Vec<String> = retracted_dois
        .iter()
        .filter_map(|d| normalise_doi(d))
        .collect();
    list.sort();
    list.dedup();
    Some(format!(
        "WARNING: {} retracted article(s) in this corpus; review before synthesis: {}",
        list.len(),
        list.join(", ")
    ))
}

/// Largest accepted response body (anti-DoS); larger bodies are rejected before parsing.
pub const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

/// Enrichment fields for one work, taken from an OpenAlex response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkEnrichment {
    /// Normalised DOI.
    pub doi: String,
    /// `open_access.oa_status`, when present.
    pub oa_status: Option<String>,
    /// `open_access.oa_url`, when present.
    pub oa_url: Option<String>,
    /// `is_retracted`; `false` when the field is absent.
    pub is_retracted: bool,
    /// Distinct funder display names, sorted.
    pub funders: Vec<String>,
}

/// Parse an OpenAlex `works` response. Works without a valid DOI are skipped.
pub fn parse_openalex_works(json: &str) -> ModelResult<Vec<WorkEnrichment>> {
    if json.len() > MAX_RESPONSE_BYTES {
        return Err(ModelError::InvalidInput(
            "response exceeds size limit".into(),
        ));
    }
    let root: Value = serde_json::from_str(json)
        .map_err(|e| ModelError::InvalidInput(format!("response is not valid JSON: {e}")))?;
    let results = root
        .get("results")
        .and_then(Value::as_array)
        .ok_or_else(|| ModelError::InvalidInput("response has no results array".into()))?;
    let mut out = Vec::new();
    for item in results {
        let Some(doi) = item
            .get("doi")
            .and_then(Value::as_str)
            .and_then(normalise_doi)
        else {
            continue;
        };
        let oa = item.get("open_access");
        let text_field = |v: Option<&Value>, key: &str| {
            v.and_then(|x| x.get(key))
                .and_then(Value::as_str)
                .map(str::to_string)
        };
        // Funder names come from the current `funders`/`awards` fields;
        // legacy `grants` entries are still read when present (older mirrors
        // or fixtures), since OpenAlex removed the field from Works.
        let mut funders: Vec<String> = Vec::new();
        for key in ["funders", "awards", "grants"] {
            if let Some(entries) = item.get(key).and_then(Value::as_array) {
                for entry in entries {
                    let name = entry
                        .get("display_name")
                        .and_then(Value::as_str)
                        .or_else(|| entry.get("funder_display_name").and_then(Value::as_str));
                    if let Some(name) = name {
                        funders.push(name.to_string());
                    }
                }
            }
        }
        funders.sort();
        funders.dedup();
        out.push(WorkEnrichment {
            doi,
            oa_status: text_field(oa, "oa_status"),
            oa_url: text_field(oa, "oa_url"),
            is_retracted: item
                .get("is_retracted")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            funders,
        });
    }
    Ok(out)
}

/// Minimal response cache used by the provider fetchers (§22.4). The
/// production implementation is the `res_cache_kv` table behind
/// `res-db::cache`, adapted by the facade; tests use an in-memory map.
/// Keys are normalised request keys built here; values are the envelopes
/// produced by [`envelope_pack`].
pub trait ResponseCache {
    /// Cached envelope for `key`, if present and fresh.
    fn get(&self, key: &str) -> ModelResult<Option<String>>;
    /// Store `envelope` under `key` (replacing any previous entry).
    fn put(&self, key: &str, envelope: &str) -> ModelResult<()>;
}

/// Parser/schema version recorded in cache envelopes. Bump whenever the
/// response parsing below changes incompatibly, so old entries miss.
pub const ENVELOPE_VERSION: &str = "v3";

fn cache_key(provider: &str, url: &str) -> String {
    format!("{provider}|{ENVELOPE_VERSION}|{url}")
}

/// FNV-1a 64-bit integrity checksum (hex). This detects truncated or
/// tampered cache entries; it is an integrity check, not a signature.
fn integrity_hex(body: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in body.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn envelope_pack(provider: &str, body: &str) -> String {
    serde_json::json!({
        "provider": provider,
        "parser_version": ENVELOPE_VERSION,
        "integrity": integrity_hex(body),
        "body": body,
    })
    .to_string()
}

/// Unpack a cache envelope. `Ok(None)` means "treat as a miss" — the entry
/// was malformed, from another provider, or failed its integrity check.
fn envelope_unpack(envelope: &str, provider: &str) -> ModelResult<Option<String>> {
    let Ok(root) = serde_json::from_str::<Value>(envelope) else {
        return Ok(None);
    };
    if root.get("provider").and_then(Value::as_str) != Some(provider)
        || root.get("parser_version").and_then(Value::as_str) != Some(ENVELOPE_VERSION)
    {
        return Ok(None);
    }
    let Some(body) = root.get("body").and_then(Value::as_str) else {
        return Ok(None);
    };
    let intact = root
        .get("integrity")
        .and_then(Value::as_str)
        .is_some_and(|recorded| recorded == integrity_hex(body));
    Ok(intact.then(|| body.to_string()))
}

/// Fetch one provider URL as text, consulting `cache` first (when given)
/// and applying `limiter` before every network request (§22.2/§22.4).
#[allow(clippy::too_many_arguments)]
fn fetch_provider_text(
    provider: &str,
    url: &str,
    config: &ProviderConfig,
    limiter: Option<&PoliteRateLimiter>,
    cache: Option<&dyn ResponseCache>,
    cancel: &CancellationToken,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    sleeper: &dyn Sleeper,
) -> ModelResult<String> {
    config.validate()?;
    if let Some(cache) = cache
        && let Some(envelope) = cache.get(&cache_key(provider, url))?
        && let Some(body) = envelope_unpack(&envelope, provider)?
    {
        return Ok(body);
    }
    if let Some(limiter) = limiter {
        limiter.wait(cancel, sleeper)?;
    }
    let body = fetch_validated_retry(
        url,
        resolver,
        transport,
        MAX_RESPONSE_BYTES,
        cancel,
        sleeper,
    )?;
    let text = String::from_utf8(body)
        .map_err(|e| ModelError::InvalidInput(format!("{provider} response is not UTF-8: {e}")))?;
    if let Some(cache) = cache {
        let _ = cache.put(&cache_key(provider, url), &envelope_pack(provider, &text));
    }
    Ok(text)
}

/// Fetch enrichment for `dois` from OpenAlex: plan batches, download each
/// batch through the validated pipeline (retrying transient statuses), and
/// parse the responses. Cancellation is checked before every batch.
pub fn fetch_openalex_works(
    dois: &[String],
    batch_size: usize,
    cancel: &CancellationToken,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    sleeper: &dyn Sleeper,
) -> ModelResult<Vec<WorkEnrichment>> {
    fetch_openalex_works_full(
        dois,
        batch_size,
        &ProviderConfig::default(),
        None,
        None,
        cancel,
        resolver,
        transport,
        sleeper,
    )
}

/// Full OpenAlex fetch: provider identity (`mailto`/`api_key`), optional
/// polite rate limiting (§22.2), and optional `res_cache_kv`-backed caching
/// (§22.4) around the same validated pipeline.
#[allow(clippy::too_many_arguments)]
pub fn fetch_openalex_works_full(
    dois: &[String],
    batch_size: usize,
    config: &ProviderConfig,
    limiter: Option<&PoliteRateLimiter>,
    cache: Option<&dyn ResponseCache>,
    cancel: &CancellationToken,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    sleeper: &dyn Sleeper,
) -> ModelResult<Vec<WorkEnrichment>> {
    config.validate()?;
    let urls = plan_requests_with(dois, batch_size, config, cancel)?;
    let mut all = Vec::new();
    for url in &urls {
        cancel.checkpoint()?;
        let text = fetch_provider_text(
            "openalex", url, config, limiter, cache, cancel, resolver, transport, sleeper,
        )?;
        all.extend(parse_openalex_works(&text)?);
    }
    Ok(all)
}

/// Crossref works endpoint (fixed host, RES-HC-11).
pub const CROSSREF_WORKS: &str = "https://api.crossref.org/works";
/// Unpaywall DOI endpoint (fixed host, RES-HC-11).
pub const UNPAYWALL_BASE: &str = "https://api.unpaywall.org/v2";

/// Crossref URL for one DOI (`/works/{doi}`, polite `mailto` when configured).
pub fn crossref_work_url(doi: &str, config: &ProviderConfig) -> ModelResult<String> {
    config.validate()?;
    let doi = normalise_doi(doi)
        .ok_or_else(|| ModelError::InvalidInput(format!("not a valid DOI: {doi}")))?;
    let mut url = format!("{CROSSREF_WORKS}/{}", encode_component(&doi));
    if let Some(mailto) = &config.mailto {
        url.push_str(&format!("?mailto={}", encode_component(mailto)));
    }
    crate::netguard::validate_url(&url)?;
    Ok(url)
}

/// Unpaywall URL for one DOI. Unpaywall requires the caller's contact
/// e-mail, so a missing `mailto` is an error before any request (§22.5).
pub fn unpaywall_work_url(doi: &str, config: &ProviderConfig) -> ModelResult<String> {
    config.validate()?;
    let doi = normalise_doi(doi)
        .ok_or_else(|| ModelError::InvalidInput(format!("not a valid DOI: {doi}")))?;
    let mailto = config.mailto.as_deref().ok_or_else(|| {
        ModelError::InvalidInput(
            "Unpaywall requires a contact e-mail (ProviderConfig.mailto)".into(),
        )
    })?;
    let url = format!(
        "{UNPAYWALL_BASE}/{}?email={}",
        encode_component(&doi),
        encode_component(mailto)
    );
    crate::netguard::validate_url(&url)?;
    Ok(url)
}

/// Normalised, de-duplicated DOI list for the one-request-per-DOI providers
/// (batching by one reuses the shared validation and de-duplication).
fn planned_dois(dois: &[String]) -> ModelResult<Vec<String>> {
    Ok(plan_batches(dois, 1)?.into_iter().flatten().collect())
}

/// Parse one Crossref `works` response (`{"message": {...}}`).
pub fn parse_crossref_work(json: &str) -> ModelResult<WorkEnrichment> {
    if json.len() > MAX_RESPONSE_BYTES {
        return Err(ModelError::InvalidInput(
            "response exceeds size limit".into(),
        ));
    }
    let root: Value = serde_json::from_str(json)
        .map_err(|e| ModelError::InvalidInput(format!("response is not valid JSON: {e}")))?;
    let msg = root.get("message").unwrap_or(&root);
    let doi = msg
        .get("DOI")
        .and_then(Value::as_str)
        .and_then(normalise_doi)
        .ok_or_else(|| ModelError::InvalidInput("Crossref response has no valid DOI".into()))?;
    let text_field = |key: &str| msg.get(key).and_then(Value::as_str).map(str::to_string);
    let mut funders: Vec<String> = Vec::new();
    if let Some(entries) = msg.get("funder").and_then(Value::as_array) {
        for entry in entries {
            if let Some(name) = entry.get("name").and_then(Value::as_str) {
                funders.push(name.to_string());
            }
        }
    }
    funders.sort();
    funders.dedup();
    // Crossref marks retractions through relation entries such as
    // "is-retraction-of" / "is-retracted-by" (and an explicit boolean in
    // newer deposits); honour any of them.
    let retracted = msg
        .get("retracted")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || msg
            .get("relation")
            .and_then(Value::as_object)
            .is_some_and(|rel| {
                rel.iter().any(|(key, value)| {
                    key.contains("retract")
                        && value.as_array().is_some_and(|items| !items.is_empty())
                })
            });
    Ok(WorkEnrichment {
        doi,
        oa_status: None,
        oa_url: msg
            .get("link")
            .and_then(Value::as_array)
            .and_then(|links| links.first())
            .and_then(|link| link.get("URL"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| text_field("URL")),
        is_retracted: retracted,
        funders,
    })
}

/// Parse one Unpaywall `/v2/{doi}` response.
pub fn parse_unpaywall_work(json: &str) -> ModelResult<WorkEnrichment> {
    if json.len() > MAX_RESPONSE_BYTES {
        return Err(ModelError::InvalidInput(
            "response exceeds size limit".into(),
        ));
    }
    let root: Value = serde_json::from_str(json)
        .map_err(|e| ModelError::InvalidInput(format!("response is not valid JSON: {e}")))?;
    let doi = root
        .get("doi")
        .and_then(Value::as_str)
        .and_then(normalise_doi)
        .ok_or_else(|| ModelError::InvalidInput("Unpaywall response has no valid DOI".into()))?;
    let oa_url = root
        .get("best_oa_location")
        .and_then(|loc| loc.get("url"))
        .and_then(Value::as_str)
        .or_else(|| {
            root.get("oa_locations")
                .and_then(Value::as_array)
                .and_then(|locs| locs.first())
                .and_then(|loc| loc.get("url"))
                .and_then(Value::as_str)
        })
        .map(str::to_string);
    Ok(WorkEnrichment {
        doi,
        oa_status: root
            .get("oa_status")
            .and_then(Value::as_str)
            .map(str::to_string),
        oa_url,
        is_retracted: false,
        funders: Vec::new(),
    })
}

/// Fetch enrichment from Crossref, one request per DOI (the Crossref API
/// has no multi-DOI filter), with the same guard/limiter/cache pipeline as
/// OpenAlex.
#[allow(clippy::too_many_arguments)]
pub fn fetch_crossref_works(
    dois: &[String],
    config: &ProviderConfig,
    limiter: Option<&PoliteRateLimiter>,
    cache: Option<&dyn ResponseCache>,
    cancel: &CancellationToken,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    sleeper: &dyn Sleeper,
) -> ModelResult<Vec<WorkEnrichment>> {
    config.validate()?;
    let mut all = Vec::new();
    for doi in planned_dois(dois)? {
        cancel.checkpoint()?;
        let url = crossref_work_url(&doi, config)?;
        let text = fetch_provider_text(
            "crossref", &url, config, limiter, cache, cancel, resolver, transport, sleeper,
        )?;
        all.push(parse_crossref_work(&text)?);
    }
    Ok(all)
}

/// Crossref unixref XML transform suffix (RES-HC-11 guarded XML intake,
/// prompt §29.4): the `works` endpoint serves the deposited metadata as
/// XML under `/works/{doi}/transform/application/vnd.crossref.unixref+xml`.
pub const CROSSREF_UNIXREF_SUFFIX: &str = "/transform/application/vnd.crossref.unixref+xml";

/// Crossref URL serving one DOI's unixref XML deposit. Same fixed-host,
/// validated shape as [`crossref_work_url`]; the caller identity (`mailto`)
/// stays a query parameter only.
pub fn crossref_work_xml_url(doi: &str, config: &ProviderConfig) -> ModelResult<String> {
    config.validate()?;
    let doi = normalise_doi(doi)
        .ok_or_else(|| ModelError::InvalidInput(format!("not a valid DOI: {doi}")))?;
    let mut url = format!(
        "{CROSSREF_WORKS}/{}{CROSSREF_UNIXREF_SUFFIX}",
        encode_component(&doi)
    );
    if let Some(mailto) = &config.mailto {
        url.push_str(&format!("?mailto={}", encode_component(mailto)));
    }
    crate::netguard::validate_url(&url)?;
    Ok(url)
}

/// One work parsed from a Crossref unixref XML deposit ([`parse_crossref_work_xml`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossrefWorkXml {
    /// Normalised DOI from the deposit's `doi_data`.
    pub doi: String,
    /// First `titles/title` text, when present.
    pub title: Option<String>,
    /// Contributor display names (`given_name surname`), document order.
    pub authors: Vec<String>,
    /// First publication `year`, when present and numeric.
    pub year: Option<i64>,
    /// DOIs cited in `citation_list`, normalised, sorted and de-duplicated.
    pub cited_dois: Vec<String>,
    /// Resource URL from `doi_data` (the deposited landing page), when present.
    pub oa_url: Option<String>,
}

impl CrossrefWorkXml {
    /// Map to the shared enrichment shape (no funder/retraction data exists
    /// in unixref deposits; those stay empty/false, never invented).
    pub fn to_enrichment(&self) -> WorkEnrichment {
        WorkEnrichment {
            doi: self.doi.clone(),
            oa_status: None,
            oa_url: self.oa_url.clone(),
            is_retracted: false,
            funders: Vec::new(),
        }
    }
}

fn xml_local<'a, 'b>(node: &roxmltree::Node<'a, 'b>) -> &'b str {
    node.tag_name().name()
}

fn xml_parent_local<'a, 'b>(node: &roxmltree::Node<'a, 'b>) -> Option<&'b str> {
    node.parent().map(|parent| parent.tag_name().name())
}

fn xml_text(node: &roxmltree::Node<'_, '_>) -> Option<String> {
    node.text()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// First descendant (document order) with the given local name and its text.
fn xml_first_text(node: &roxmltree::Node<'_, '_>, name: &str) -> Option<String> {
    node.descendants()
        .find(|descendant| xml_local(descendant) == name)
        .and_then(|node| xml_text(&node))
}

/// Parse one Crossref unixref XML deposit. The payload is checked with
/// [`crate::xmlguard::check_xml`] BEFORE any XML parsing (RES-HC-11:
/// size cap, UTF-8, no DTD/entity declarations, depth cap), so XXE and
/// entity-expansion payloads are rejected structurally. A deposit without
/// a valid `doi_data/doi` is an error.
pub fn parse_crossref_work_xml(xml: &str) -> ModelResult<CrossrefWorkXml> {
    crate::xmlguard::check_xml(xml.as_bytes())?;
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| ModelError::InvalidInput(format!("response is not valid XML: {e}")))?;
    let root = doc.root_element();
    let doi = root
        .descendants()
        .find(|node| xml_local(node) == "doi" && xml_parent_local(node) == Some("doi_data"))
        .and_then(|node| xml_text(&node))
        .and_then(|text| normalise_doi(&text))
        .ok_or_else(|| ModelError::InvalidInput("Crossref XML response has no valid DOI".into()))?;
    let mut authors = Vec::new();
    for person in root
        .descendants()
        .filter(|node| xml_local(node) == "person")
    {
        let surname = xml_first_text(&person, "surname");
        let given = xml_first_text(&person, "given_name");
        let name = match (given, surname) {
            (Some(given), Some(surname)) => Some(format!("{given} {surname}")),
            (None, surname) => surname,
            (given, None) => given,
        };
        if let Some(name) = name {
            authors.push(name);
        }
    }
    let mut cited_dois: Vec<String> = Vec::new();
    for citation in root
        .descendants()
        .filter(|node| xml_local(node) == "citation")
    {
        if let Some(doi) = xml_first_text(&citation, "doi").and_then(|text| normalise_doi(&text)) {
            cited_dois.push(doi);
        }
    }
    cited_dois.sort();
    cited_dois.dedup();
    let oa_url = root
        .descendants()
        .find(|node| xml_local(node) == "resource" && xml_parent_local(node) == Some("doi_data"))
        .and_then(|node| xml_text(&node));
    Ok(CrossrefWorkXml {
        doi,
        title: xml_first_text(&root, "title"),
        authors,
        year: xml_first_text(&root, "year").and_then(|text| text.parse().ok()),
        cited_dois,
        oa_url,
    })
}

/// Fetch Crossref unixref XML deposits, one request per DOI (T2-10,
/// RES-HC-11). Same validated pipeline, rate limiting and caching as
/// [`fetch_crossref_works`]; responses live under the `crossref-xml`
/// provider cache key because their bytes differ from the JSON deposits.
#[allow(clippy::too_many_arguments)]
pub fn fetch_crossref_works_xml(
    dois: &[String],
    config: &ProviderConfig,
    limiter: Option<&PoliteRateLimiter>,
    cache: Option<&dyn ResponseCache>,
    cancel: &CancellationToken,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    sleeper: &dyn Sleeper,
) -> ModelResult<Vec<WorkEnrichment>> {
    config.validate()?;
    let mut all = Vec::new();
    for doi in planned_dois(dois)? {
        cancel.checkpoint()?;
        let url = crossref_work_xml_url(&doi, config)?;
        let text = fetch_provider_text(
            "crossref-xml",
            &url,
            config,
            limiter,
            cache,
            cancel,
            resolver,
            transport,
            sleeper,
        )?;
        all.push(parse_crossref_work_xml(&text)?.to_enrichment());
    }
    Ok(all)
}

/// Fetch open-access enrichment from Unpaywall, one request per DOI. A
/// contact e-mail is mandatory (see [`unpaywall_work_url`]).
#[allow(clippy::too_many_arguments)]
pub fn fetch_unpaywall_works(
    dois: &[String],
    config: &ProviderConfig,
    limiter: Option<&PoliteRateLimiter>,
    cache: Option<&dyn ResponseCache>,
    cancel: &CancellationToken,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    sleeper: &dyn Sleeper,
) -> ModelResult<Vec<WorkEnrichment>> {
    config.validate()?;
    let mut all = Vec::new();
    for doi in planned_dois(dois)? {
        cancel.checkpoint()?;
        let url = unpaywall_work_url(&doi, config)?;
        let text = fetch_provider_text(
            "unpaywall",
            &url,
            config,
            limiter,
            cache,
            cancel,
            resolver,
            transport,
            sleeper,
        )?;
        all.push(parse_unpaywall_work(&text)?);
    }
    Ok(all)
}

/// Normalise an OpenAlex work identifier (`W` + digits), accepting the
/// canonical `https://openalex.org/W…` form as well.
pub fn normalise_openalex_id(raw: &str) -> Option<String> {
    let bare = raw
        .trim()
        .strip_prefix("https://openalex.org/")
        .unwrap_or_else(|| raw.trim());
    let valid =
        bare.len() > 1 && bare.starts_with('W') && bare[1..].bytes().all(|b| b.is_ascii_digit());
    valid.then(|| bare.to_string())
}

/// One OpenAlex work with the fields the Tier 1 retrieval paths need
/// (T1-01/T1-02/T1-06/T1-08). Parsed defensively: absent fields become
/// `None`/empty, never errors, because provider records are messy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenAlexWork {
    /// Short OpenAlex work id (`W…`).
    pub id: String,
    /// Normalised DOI when present.
    pub doi: Option<String>,
    /// Display title.
    pub title: String,
    /// Publication year.
    pub year: Option<i32>,
    /// Global cited-by count (0 when unknown).
    pub cited_by_count: u64,
    /// Referenced work ids (short form, validated).
    pub referenced_works: Vec<String>,
    /// Open-access URL when known.
    pub oa_url: Option<String>,
    /// Open-access status when known.
    pub oa_status: Option<String>,
    /// Retraction flag.
    pub is_retracted: bool,
    /// Keyword display names.
    pub keywords: Vec<String>,
    /// First author display names (up to three stored by the parser).
    pub authors: Vec<String>,
}

impl OpenAlexWork {
    /// Comma-joined short author summary for alert storage (T1-08).
    pub fn authors_summary(&self) -> String {
        self.authors.join(", ")
    }
}

/// Fields selected for retrieval requests (stable contract with the parser).
const RETRIEVAL_SELECT: &str = "id,doi,display_name,publication_year,cited_by_count,referenced_works,open_access,is_retracted,keywords,authorships";

fn parse_openalex_work(item: &Value) -> Option<OpenAlexWork> {
    let id = item
        .get("id")
        .and_then(Value::as_str)
        .and_then(normalise_openalex_id)?;
    let title = item
        .get("display_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let referenced_works = item
        .get("referenced_works")
        .and_then(Value::as_array)
        .map(|refs| {
            refs.iter()
                .filter_map(|r| r.as_str().and_then(normalise_openalex_id))
                .collect()
        })
        .unwrap_or_default();
    let keywords = item
        .get("keywords")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|k| k.get("display_name").and_then(Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let authors = item
        .get("authorships")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .take(3)
                .filter_map(|a| {
                    a.get("author")
                        .and_then(|au| au.get("display_name"))
                        .and_then(Value::as_str)
                })
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let oa = item.get("open_access");
    Some(OpenAlexWork {
        id,
        doi: item
            .get("doi")
            .and_then(Value::as_str)
            .and_then(normalise_doi),
        title,
        year: item
            .get("publication_year")
            .and_then(Value::as_i64)
            .map(|y| y as i32),
        cited_by_count: item
            .get("cited_by_count")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        referenced_works,
        oa_url: oa
            .and_then(|o| o.get("oa_url"))
            .and_then(Value::as_str)
            .map(str::to_string),
        oa_status: oa
            .and_then(|o| o.get("oa_status"))
            .and_then(Value::as_str)
            .map(str::to_string),
        is_retracted: item
            .get("is_retracted")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        keywords,
        authors,
    })
}

/// Parse an OpenAlex works list response into [`OpenAlexWork`] rows.
/// Items without a valid work id are skipped.
pub fn parse_openalex_work_list(json: &str) -> ModelResult<Vec<OpenAlexWork>> {
    if json.len() > MAX_RESPONSE_BYTES {
        return Err(ModelError::InvalidInput(
            "response exceeds size limit".into(),
        ));
    }
    let root: Value = serde_json::from_str(json)
        .map_err(|e| ModelError::InvalidInput(format!("response is not valid JSON: {e}")))?;
    let results = root
        .get("results")
        .and_then(Value::as_array)
        .ok_or_else(|| ModelError::InvalidInput("response has no results array".into()))?;
    Ok(results.iter().filter_map(parse_openalex_work).collect())
}

/// Build a validated OpenAlex works URL from filter/search parts. `filter`
/// and `search` are caller-composed but must pass the fixed-host netguard;
/// the search text is percent-encoded here.
pub fn openalex_works_url(
    filter: Option<&str>,
    search: Option<&str>,
    per_page: usize,
    sort: Option<&str>,
    config: &ProviderConfig,
) -> ModelResult<String> {
    config.validate()?;
    if !(1..=200).contains(&per_page) {
        return Err(ModelError::InvalidInput(
            "per-page must be within 1..=200".into(),
        ));
    }
    let mut url = format!("{OPENALEX_WORKS}?per-page={per_page}&select={RETRIEVAL_SELECT}");
    if let Some(filter) = filter {
        url.push_str(&format!("&filter={filter}"));
    }
    if let Some(search) = search {
        url.push_str(&format!("&search={}", encode_component(search)));
    }
    if let Some(sort) = sort {
        url.push_str(&format!("&sort={sort}"));
    }
    if let Some(mailto) = &config.mailto {
        url.push_str(&format!("&mailto={}", encode_component(mailto)));
    }
    if let Some(key) = &config.api_key {
        url.push_str(&format!("&api_key={}", encode_component(key)));
    }
    crate::netguard::validate_url(&url)?;
    Ok(url)
}

/// Calendar date (`YYYY-MM-DD`, UTC) for an epoch-milliseconds instant —
/// the `from_publication_date` value used by watch checks (T1-08).
/// Howard Hinnant's civil-from-days algorithm; correct for negative times.
pub fn ymd_from_epoch_ms(epoch_ms: i64) -> String {
    let days = epoch_ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{year:04}-{month:02}-{day:02}")
}

/// Fetch one page of works matching an OpenAlex `filter` (for example a
/// `cites:W…` or `authors.id:A…` filter), with optional result sorting.
#[allow(clippy::too_many_arguments)]
pub fn fetch_openalex_works_by_filter(
    filter: &str,
    per_page: usize,
    sort: Option<&str>,
    config: &ProviderConfig,
    limiter: Option<&PoliteRateLimiter>,
    cache: Option<&dyn ResponseCache>,
    cancel: &CancellationToken,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    sleeper: &dyn Sleeper,
) -> ModelResult<Vec<OpenAlexWork>> {
    let url = openalex_works_url(Some(filter), None, per_page, sort, config)?;
    let text = fetch_provider_text(
        "openalex", &url, config, limiter, cache, cancel, resolver, transport, sleeper,
    )?;
    parse_openalex_work_list(&text)
}

/// Fetch works by OpenAlex ids, batching like the DOI enrichment path.
#[allow(clippy::too_many_arguments)]
pub fn fetch_openalex_works_by_ids(
    ids: &[String],
    config: &ProviderConfig,
    limiter: Option<&PoliteRateLimiter>,
    cache: Option<&dyn ResponseCache>,
    cancel: &CancellationToken,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    sleeper: &dyn Sleeper,
) -> ModelResult<Vec<OpenAlexWork>> {
    let mut normalised = Vec::with_capacity(ids.len());
    for (index, raw) in ids.iter().enumerate() {
        normalised.push(normalise_openalex_id(raw).ok_or_else(|| {
            ModelError::InvalidInput(format!("id at index {index} is not an OpenAlex work id"))
        })?);
    }
    normalised.sort();
    normalised.dedup();
    let mut all = Vec::new();
    for chunk in normalised.chunks(MAX_BATCH) {
        cancel.checkpoint()?;
        let filter = format!("ids.openalex:{}", chunk.join("|"));
        all.extend(fetch_openalex_works_by_filter(
            &filter, MAX_BATCH, None, config, limiter, cache, cancel, resolver, transport, sleeper,
        )?);
    }
    Ok(all)
}

/// Fetch works by DOI (one `doi:` filter request per batch of 50).
#[allow(clippy::too_many_arguments)]
pub fn fetch_openalex_works_by_dois(
    dois: &[String],
    config: &ProviderConfig,
    limiter: Option<&PoliteRateLimiter>,
    cache: Option<&dyn ResponseCache>,
    cancel: &CancellationToken,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    sleeper: &dyn Sleeper,
) -> ModelResult<Vec<OpenAlexWork>> {
    let mut all = Vec::new();
    for batch in plan_batches(dois, MAX_BATCH)? {
        cancel.checkpoint()?;
        let filter = format!(
            "doi:{}",
            batch
                .iter()
                .map(|d| encode_component(d))
                .collect::<Vec<String>>()
                .join("|")
        );
        all.extend(fetch_openalex_works_by_filter(
            &filter, MAX_BATCH, None, config, limiter, cache, cancel, resolver, transport, sleeper,
        )?);
    }
    Ok(all)
}

/// Full-text search over OpenAlex works (T1-06 instant topic map input).
#[allow(clippy::too_many_arguments)]
pub fn fetch_openalex_search(
    query: &str,
    per_page: usize,
    config: &ProviderConfig,
    limiter: Option<&PoliteRateLimiter>,
    cache: Option<&dyn ResponseCache>,
    cancel: &CancellationToken,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    sleeper: &dyn Sleeper,
) -> ModelResult<Vec<OpenAlexWork>> {
    if query.trim().is_empty() {
        return Err(ModelError::InvalidInput(
            "search query must not be empty".into(),
        ));
    }
    let url = openalex_works_url(None, Some(query), per_page, None, config)?;
    let text = fetch_provider_text(
        "openalex", &url, config, limiter, cache, cancel, resolver, transport, sleeper,
    )?;
    parse_openalex_work_list(&text)
}

/// DOIs of retracted works, for [`retraction_warning`].
pub fn retracted_dois(works: &[WorkEnrichment]) -> Vec<String> {
    works
        .iter()
        .filter(|w| w.is_retracted)
        .map(|w| w.doi.clone())
        .collect()
}

/// Funders of one work as a JSON array of strings (`funders_json` column).
pub fn funders_json(work: &WorkEnrichment) -> String {
    serde_json::to_string(&work.funders).unwrap_or_else(|_| "[]".to_string())
}

/// One funder node of the funding network (T3-14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunderNode {
    /// Funder display name (as reported by the provider).
    pub name: String,
    /// Works crediting this funder.
    pub works: usize,
}

/// One Funder × term edge: works crediting the funder and carrying the term.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunderEdge {
    /// Funder display name.
    pub funder: String,
    /// Keyword/term (normalised to lowercase by the caller pipeline here).
    pub term: String,
    /// Works carrying both.
    pub works: usize,
}

/// Funding network: funder nodes plus Funder × term edges, deterministically
/// ordered (works descending, then name ascending).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FunderGraph {
    /// Funder nodes.
    pub funders: Vec<FunderNode>,
    /// Funder × term edges.
    pub edges: Vec<FunderEdge>,
}

/// Build the Funder × Keyword network from enrichment results and the
/// per-work term lists (same order as `works`; typically the paper keywords
/// or title tokens). Terms are trimmed/lowercased and de-duplicated per
/// work, so one work contributes at most one count per pair.
pub fn funder_keyword_graph(
    works: &[WorkEnrichment],
    work_terms: &[Vec<String>],
) -> ModelResult<FunderGraph> {
    if works.len() != work_terms.len() {
        return Err(ModelError::InvalidInput(
            "works and work_terms must have the same length".into(),
        ));
    }
    let mut funder_counts: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    let mut edge_counts: std::collections::BTreeMap<(String, String), usize> =
        std::collections::BTreeMap::new();
    for (work, terms) in works.iter().zip(work_terms) {
        let mut seen_terms: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for raw in terms {
            let term = raw.trim().to_lowercase();
            if !term.is_empty() {
                seen_terms.insert(term);
            }
        }
        for funder in &work.funders {
            *funder_counts.entry(funder.clone()).or_default() += 1;
            for term in &seen_terms {
                *edge_counts
                    .entry((funder.clone(), term.clone()))
                    .or_default() += 1;
            }
        }
    }
    let mut funders: Vec<FunderNode> = funder_counts
        .into_iter()
        .map(|(name, works)| FunderNode { name, works })
        .collect();
    funders.sort_by(|a, b| b.works.cmp(&a.works).then_with(|| a.name.cmp(&b.name)));
    let mut edges: Vec<FunderEdge> = edge_counts
        .into_iter()
        .map(|((funder, term), works)| FunderEdge {
            funder,
            term,
            works,
        })
        .collect();
    edges.sort_by(|a, b| {
        b.works
            .cmp(&a.works)
            .then_with(|| a.funder.cmp(&b.funder))
            .then_with(|| a.term.cmp(&b.term))
    });
    Ok(FunderGraph { funders, edges })
}

fn truncate_label(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let kept: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{kept}…")
    }
}

/// Bipartite Funder × term network as a deterministic standalone SVG
/// (funders left sized by work count, terms right, edge width by shared
/// works). Only the strongest funders/terms are drawn (`max_side` each);
/// the underlying [`FunderGraph`] data is not truncated.
pub fn funder_graph_svg(graph: &FunderGraph, max_side: usize, title: &str) -> String {
    use crate::topics::xml_escape;
    let max_side = max_side.max(1);
    let funders: Vec<&FunderNode> = graph.funders.iter().take(max_side).collect();
    let mut term_works: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for edge in &graph.edges {
        *term_works.entry(edge.term.as_str()).or_default() += edge.works;
    }
    let mut terms: Vec<(&str, usize)> = term_works.into_iter().collect();
    terms.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    terms.truncate(max_side);

    const W: f64 = 1100.0;
    const X_FUNDER: f64 = 330.0;
    const X_TERM: f64 = 760.0;
    const TOP: f64 = 80.0;
    const ROW: f64 = 44.0;
    let rows = funders.len().max(terms.len()).max(1);
    let h = TOP + (rows as f64) * ROW + 40.0;
    let y_funder = |i: usize| TOP + (i as f64) * ROW + ROW / 2.0;
    let term_rank: std::collections::BTreeMap<&str, usize> = terms
        .iter()
        .enumerate()
        .map(|(i, (t, _))| (*t, i))
        .collect();

    let mut out = String::new();
    out.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{W:.2}\" height=\"{h:.2}\" viewBox=\"0 0 {W:.2} {h:.2}\">\n"
    ));
    out.push_str(&format!(
        "  <rect x=\"0.00\" y=\"0.00\" width=\"{W:.2}\" height=\"{h:.2}\" fill=\"#ffffff\"/>\n"
    ));
    out.push_str(&format!(
        "  <text x=\"20.00\" y=\"36.00\" font-family=\"sans-serif\" font-size=\"18\">{}</text>\n",
        xml_escape(title)
    ));
    out.push_str(&format!(
        "  <text x=\"{X_FUNDER:.2}\" y=\"60.00\" font-family=\"sans-serif\" font-size=\"13\" text-anchor=\"middle\">Funders</text>\n"
    ));
    out.push_str(&format!(
        "  <text x=\"{X_TERM:.2}\" y=\"60.00\" font-family=\"sans-serif\" font-size=\"13\" text-anchor=\"middle\">Keywords / terms</text>\n"
    ));
    let funder_y: std::collections::BTreeMap<&str, f64> = funders
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.as_str(), y_funder(i)))
        .collect();
    for edge in &graph.edges {
        let (Some(&fy), Some(&ti)) = (
            funder_y.get(edge.funder.as_str()),
            term_rank.get(edge.term.as_str()),
        ) else {
            continue;
        };
        let ty = y_funder(ti);
        let width = (1.0 + edge.works as f64).min(7.0);
        out.push_str(&format!(
            "  <line x1=\"{X_FUNDER:.2}\" y1=\"{fy:.2}\" x2=\"{X_TERM:.2}\" y2=\"{ty:.2}\" stroke=\"#0072B2\" stroke-opacity=\"0.45\" stroke-width=\"{width:.2}\"/>\n"
        ));
    }
    for (i, funder) in funders.iter().enumerate() {
        let cy = y_funder(i);
        let r = (9.0 + (funder.works as f64).sqrt() * 5.0).min(30.0);
        out.push_str(&format!(
            "  <circle cx=\"{X_FUNDER:.2}\" cy=\"{cy:.2}\" r=\"{r:.2}\" fill=\"#0072B2\"><title>{} ({} works)</title></circle>\n",
            xml_escape(&funder.name),
            funder.works
        ));
        out.push_str(&format!(
            "  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"sans-serif\" font-size=\"12\" text-anchor=\"end\">{}</text>\n",
            X_FUNDER - r - 8.0,
            cy + 4.0,
            xml_escape(&truncate_label(&funder.name, 38))
        ));
    }
    for ((term, works), i) in terms.iter().zip(0..) {
        let cy = y_funder(i);
        let r = (7.0 + (*works as f64).sqrt() * 4.0).min(26.0);
        out.push_str(&format!(
            "  <circle cx=\"{X_TERM:.2}\" cy=\"{cy:.2}\" r=\"{r:.2}\" fill=\"#009E73\"><title>{} ({} works)</title></circle>\n",
            xml_escape(term),
            works
        ));
        out.push_str(&format!(
            "  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"sans-serif\" font-size=\"12\">{}</text>\n",
            X_TERM + r + 8.0,
            cy + 4.0,
            xml_escape(&truncate_label(term, 30))
        ));
    }
    out.push_str("</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dois_are_normalised_and_validated() {
        assert_eq!(
            normalise_doi(" https://doi.org/10.1000/ABC.1 "),
            Some("10.1000/abc.1".to_string())
        );
        assert_eq!(
            normalise_doi("doi:10.2000/x"),
            Some("10.2000/x".to_string())
        );
        assert_eq!(normalise_doi("10.5/short"), None);
        assert_eq!(normalise_doi("not a doi"), None);
        assert_eq!(normalise_doi("10.1000/has space"), None);
    }

    #[test]
    fn batches_are_deduplicated_and_capped_at_fifty() -> ModelResult<()> {
        let dois: Vec<String> = (0..120)
            .map(|i| format!("10.1000/item{i}"))
            .chain(std::iter::once("10.1000/ITEM0".to_string()))
            .collect();
        let batches = plan_batches(&dois, 50)?;
        let sizes: Vec<usize> = batches.iter().map(Vec::len).collect();
        assert_eq!(sizes, [50, 50, 20]);
        assert!(plan_batches(&dois, 51).is_err());
        assert!(plan_batches(&dois, 0).is_err());
        let bad = ["10.1000/ok".to_string(), "nope".to_string()];
        assert!(plan_batches(&bad, 50).is_err());
        Ok(())
    }

    #[test]
    fn url_uses_fixed_host_and_encodes_unsafe_characters() -> ModelResult<()> {
        let url = openalex_batch_url(&["10.1000/a(b)<c>".to_string(), "10.1000/d".to_string()])?;
        assert!(url.starts_with("https://api.openalex.org/works?filter=doi:"));
        assert!(url.contains("10.1000/a%28b%29%3Cc%3E|10.1000/d"));
        assert!(url.contains("per-page=50"));
        assert!(url.contains("select=doi,open_access,is_retracted,funders,awards"));
        assert!(!url.contains("grants"));
        assert!(openalex_batch_url(&[]).is_err());
        Ok(())
    }

    #[test]
    fn backoff_honours_retry_after_with_cap_and_budget() {
        assert_eq!(backoff_ms(0, None), Some(500));
        assert_eq!(backoff_ms(2, None), Some(2000));
        assert_eq!(backoff_ms(0, Some(3)), Some(3000));
        assert_eq!(backoff_ms(0, Some(600)), Some(BACKOFF_CAP_MS));
        assert_eq!(backoff_ms(MAX_ATTEMPTS - 1, None), None);
    }

    #[test]
    fn planning_stops_when_cancelled() -> ModelResult<()> {
        let token = CancellationToken::new();
        let dois = ["10.1000/a".to_string()];
        assert_eq!(plan_requests(&dois, 50, &token)?.len(), 1);
        token.cancel();
        assert_eq!(plan_requests(&dois, 50, &token), Err(ModelError::Cancelled));
        Ok(())
    }

    #[test]
    fn retraction_warning_lists_unique_dois() {
        assert_eq!(retraction_warning(&[]), None);
        let w = retraction_warning(&[
            "10.1000/B".to_string(),
            "10.1000/a".to_string(),
            "10.1000/b".to_string(),
        ])
        .unwrap_or_default();
        assert!(w.starts_with("WARNING: 2 retracted"));
        assert!(w.ends_with("10.1000/a, 10.1000/b"));
    }
}

#[cfg(test)]
mod parse_tests {
    use super::*;

    const SAMPLE: &str = r#"{"results":[
      {"doi":"https://doi.org/10.1000/ABC","is_retracted":true,
       "open_access":{"oa_status":"gold","oa_url":"https://example.org/a.pdf"},
       "funders":[{"display_name":"Fund B"},{"display_name":"Fund A"}],
       "awards":[{"funder_display_name":"Fund A","funder_award_id":"X1"}]},
      {"doi":null,"is_retracted":false},
      {"doi":"https://doi.org/10.2000/xyz"}
    ]}"#;

    #[test]
    fn parses_status_retraction_and_funders() -> ModelResult<()> {
        let works = parse_openalex_works(SAMPLE)?;
        assert_eq!(works.len(), 2, "work without DOI is skipped");
        assert_eq!(works[0].doi, "10.1000/abc");
        assert_eq!(works[0].oa_status.as_deref(), Some("gold"));
        assert!(works[0].is_retracted);
        assert_eq!(works[0].funders, ["Fund A", "Fund B"]);
        assert!(!works[1].is_retracted);
        assert_eq!(works[1].oa_status, None);
        assert_eq!(retracted_dois(&works), ["10.1000/abc"]);
        assert_eq!(funders_json(&works[0]), r#"["Fund A","Fund B"]"#);
        Ok(())
    }

    #[test]
    fn rejects_malformed_and_oversized_input() {
        assert!(parse_openalex_works("not json").is_err());
        assert!(parse_openalex_works(r#"{"meta":{}}"#).is_err());
        let big = "x".repeat(MAX_RESPONSE_BYTES + 1);
        assert!(parse_openalex_works(&big).is_err());
    }
}

#[cfg(test)]
mod fetch_tests {
    use super::*;
    use crate::fetch::{HttpReply, Resolver, Sleeper, Transport};
    use std::net::IpAddr;

    struct OneResolver;

    impl Resolver for OneResolver {
        fn resolve(&self, _host: &str) -> ModelResult<Vec<IpAddr>> {
            Ok(vec!["8.8.8.8".parse().expect("test address")])
        }
    }

    struct StaticTransport(Vec<u8>);

    impl Transport for StaticTransport {
        fn get(&self, _url: &crate::netguard::SafeUrl, _pinned: IpAddr) -> ModelResult<HttpReply> {
            Ok(HttpReply {
                status: 200,
                location: None,
                retry_after_s: None,
                body: self.0.clone(),
            })
        }
    }

    struct NoopSleeper;

    impl Sleeper for NoopSleeper {
        fn sleep_ms(&self, _ms: u64) {}
    }

    #[test]
    fn fetches_and_parses_one_batch() -> ModelResult<()> {
        let dois = ["10.1000/abc".to_string()];
        let body =
            br#"{"results":[{"doi":"https://doi.org/10.1000/abc","is_retracted":true}]}"#.to_vec();
        let works = fetch_openalex_works(
            &dois,
            50,
            &CancellationToken::new(),
            &OneResolver,
            &StaticTransport(body),
            &NoopSleeper,
        )?;
        assert_eq!(works.len(), 1);
        assert_eq!(works[0].doi, "10.1000/abc");
        assert!(works[0].is_retracted);
        Ok(())
    }

    #[test]
    fn fetch_stops_when_cancelled_before_any_request() {
        let dois = ["10.1000/abc".to_string()];
        let token = CancellationToken::new();
        token.cancel();
        let result = fetch_openalex_works(
            &dois,
            50,
            &token,
            &OneResolver,
            &StaticTransport(Vec::new()),
            &NoopSleeper,
        );
        assert_eq!(result, Err(ModelError::Cancelled));
    }
}

#[cfg(test)]
mod live_contract {
    use super::*;

    /// Contract test against a real OpenAlex response. The CI workflow
    /// `ci-research-openalex-fixture.yml` fetches the response and runs:
    /// `RES_OPENALEX_FIXTURE=<path> cargo test -p res-corpus -- --ignored`.
    #[test]
    #[ignore = "needs RES_OPENALEX_FIXTURE pointing at a live OpenAlex response"]
    fn live_openalex_response_parses() {
        let path = std::env::var("RES_OPENALEX_FIXTURE").expect("RES_OPENALEX_FIXTURE must be set");
        let body = std::fs::read_to_string(&path).expect("read OpenAlex fixture");
        let works = parse_openalex_works(&body).expect("OpenAlex response must parse");
        assert!(!works.is_empty(), "no works in response");
        for work in &works {
            assert!(!work.doi.is_empty());
            assert!(
                !work.doi.starts_with("http"),
                "DOI must be normalised: {}",
                work.doi
            );
        }
        for expected in ["10.1038/nature14539", "10.1038/nature16961"] {
            assert!(
                works.iter().any(|w| w.doi == expected),
                "missing {expected} in live response"
            );
        }
    }

    /// End-to-end contract test for the production transport (ADR-0206):
    /// real DNS resolution and pin, TLS handshake, and HTTP fetch against
    /// `api.openalex.org`. Runs only in CI (`ci-research-openalex-fixture.yml`,
    /// step "Run live TLS transport test"); the development sandbox cannot
    /// reach OpenAlex.
    #[test]
    #[ignore = "needs live network access to api.openalex.org (CI only)"]
    fn live_openalex_tls_transport_fetch() {
        use crate::fetch::{SystemResolver, SystemSleeper, TlsTransport};

        let dois = [
            "10.1038/nature14539".to_string(),
            "10.1038/nature16961".to_string(),
        ];
        let transport =
            TlsTransport::new(MAX_RESPONSE_BYTES).expect("TLS transport must initialise");
        let works = fetch_openalex_works(
            &dois,
            50,
            &CancellationToken::new(),
            &SystemResolver,
            &transport,
            &SystemSleeper,
        )
        .expect("live OpenAlex fetch via TLS transport must succeed");
        assert_eq!(works.len(), 2, "both DOIs must be enriched: {works:?}");
        for expected in ["10.1038/nature14539", "10.1038/nature16961"] {
            assert!(
                works.iter().any(|w| w.doi == expected),
                "missing {expected} in live transport response"
            );
        }
    }
}

#[cfg(test)]
mod provider_tests {
    use super::*;
    use crate::fetch::{HttpReply, PoliteRateLimiter, Resolver, Sleeper, Transport};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::net::IpAddr;

    struct OneResolver;
    impl Resolver for OneResolver {
        fn resolve(&self, _host: &str) -> ModelResult<Vec<IpAddr>> {
            Ok(vec!["8.8.8.8".parse().expect("test address")])
        }
    }

    struct RoutingTransport {
        calls: RefCell<Vec<String>>,
    }
    impl RoutingTransport {
        fn new() -> Self {
            Self {
                calls: RefCell::new(Vec::new()),
            }
        }
        fn call_count(&self) -> usize {
            self.calls.borrow().len()
        }
    }
    impl Transport for RoutingTransport {
        fn get(&self, url: &crate::netguard::SafeUrl, _pinned: IpAddr) -> ModelResult<HttpReply> {
            self.calls.borrow_mut().push(url.url.clone());
            let body: &[u8] = if url.url.contains("api.crossref.org") {
                br#"{"message":{"DOI":"10.1000/ABC","URL":"https://doi.org/10.1000/abc","funder":[{"name":"Fund X"}],"link":[{"URL":"https://example.org/full.pdf"}]}}"#
            } else if url.url.contains("api.unpaywall.org") {
                br#"{"doi":"10.1000/abc","is_oa":true,"oa_status":"gold","best_oa_location":{"url":"https://example.org/oa.pdf"}}"#
            } else {
                br#"{"results":[{"doi":"https://doi.org/10.1000/abc","is_retracted":false,"open_access":{"oa_status":"green","oa_url":"https://example.org/oa.pdf"},"funders":[{"display_name":"Fund X"}]}]}"#
            };
            Ok(HttpReply {
                status: 200,
                location: None,
                retry_after_s: None,
                body: body.to_vec(),
            })
        }
    }

    struct RecordingSleeper {
        sleeps: RefCell<Vec<u64>>,
    }
    impl Sleeper for RecordingSleeper {
        fn sleep_ms(&self, ms: u64) {
            self.sleeps.borrow_mut().push(ms);
        }
    }

    #[derive(Default)]
    struct MapCache {
        map: RefCell<HashMap<String, String>>,
    }
    impl ResponseCache for MapCache {
        fn get(&self, key: &str) -> ModelResult<Option<String>> {
            Ok(self.map.borrow().get(key).cloned())
        }
        fn put(&self, key: &str, envelope: &str) -> ModelResult<()> {
            self.map
                .borrow_mut()
                .insert(key.to_string(), envelope.to_string());
            Ok(())
        }
    }

    fn work(doi: &str, funders: &[&str]) -> WorkEnrichment {
        WorkEnrichment {
            doi: doi.to_string(),
            oa_status: None,
            oa_url: None,
            is_retracted: false,
            funders: funders.iter().map(|f| f.to_string()).collect(),
        }
    }

    #[test]
    fn provider_config_validation_and_url_identity() -> ModelResult<()> {
        let bad_mail = ProviderConfig {
            mailto: Some("not-an-email".into()),
            api_key: None,
        };
        assert!(bad_mail.validate().is_err());
        let spaced_key = ProviderConfig {
            mailto: None,
            api_key: Some("a b".into()),
        };
        assert!(spaced_key.validate().is_err());
        let empty_key = ProviderConfig {
            mailto: None,
            api_key: Some(String::new()),
        };
        assert!(empty_key.validate().is_err());
        let cfg = ProviderConfig {
            mailto: Some("lab@uni.ac.id".into()),
            api_key: Some("KEY123".into()),
        };
        cfg.validate()?;
        assert_eq!(cfg.openalex_rps(), crate::fetch::OPENALEX_AUTHENTICATED_RPS);

        let url = openalex_batch_url_with(&["10.1000/abc".to_string()], &cfg)?;
        assert!(url.contains("&mailto=lab%40uni.ac.id"), "{url}");
        assert!(url.contains("&api_key=KEY123"), "{url}");
        let crossref = crossref_work_url("10.1000/ABC", &cfg)?;
        assert!(
            crossref.starts_with("https://api.crossref.org/works/10.1000/abc"),
            "{crossref}"
        );
        assert!(crossref.contains("?mailto="));
        assert!(unpaywall_work_url("10.1000/abc", &ProviderConfig::default()).is_err());
        let unpaywall = unpaywall_work_url("10.1000/abc", &cfg)?;
        assert!(unpaywall.contains("/v2/10.1000/abc?email="), "{unpaywall}");
        crate::netguard::validate_url(&crossref)?;
        crate::netguard::validate_url(&unpaywall)?;
        Ok(())
    }

    #[test]
    fn crossref_and_unpaywall_parsing() -> ModelResult<()> {
        let crossref = parse_crossref_work(
            r#"{"message":{"DOI":"10.1000/ABC","funder":[{"name":"Fund X"},{"name":"Fund X"}],"relation":{"is-retraction-of":[{"id":"10.1/old"}]},"link":[{"URL":"https://example.org/full.pdf"}]}}"#,
        )?;
        assert_eq!(crossref.doi, "10.1000/abc");
        assert_eq!(crossref.funders, ["Fund X"]);
        assert!(crossref.is_retracted);
        assert_eq!(
            crossref.oa_url.as_deref(),
            Some("https://example.org/full.pdf")
        );

        let unpaywall = parse_unpaywall_work(
            r#"{"doi":"10.2000/xyz","oa_status":"bronze","best_oa_location":{"url":"https://example.org/oa.pdf"}}"#,
        )?;
        assert_eq!(unpaywall.doi, "10.2000/xyz");
        assert_eq!(unpaywall.oa_status.as_deref(), Some("bronze"));
        assert_eq!(
            unpaywall.oa_url.as_deref(),
            Some("https://example.org/oa.pdf")
        );
        assert!(parse_crossref_work("{}").is_err());
        assert!(parse_unpaywall_work("{}").is_err());
        Ok(())
    }

    #[test]
    fn crossref_unpaywall_and_openalex_fetch_end_to_end() -> ModelResult<()> {
        let resolver = OneResolver;
        let transport = RoutingTransport::new();
        let sleeper = RecordingSleeper {
            sleeps: RefCell::new(Vec::new()),
        };
        let cfg = ProviderConfig {
            mailto: Some("lab@uni.ac.id".into()),
            api_key: None,
        };
        let token = CancellationToken::new();
        let dois = ["10.1000/abc".to_string()];

        let crossref = fetch_crossref_works(
            &dois, &cfg, None, None, &token, &resolver, &transport, &sleeper,
        )?;
        assert_eq!(crossref[0].funders, ["Fund X"]);
        assert_eq!(
            crossref[0].oa_url.as_deref(),
            Some("https://example.org/full.pdf")
        );

        let unpaywall = fetch_unpaywall_works(
            &dois, &cfg, None, None, &token, &resolver, &transport, &sleeper,
        )?;
        assert_eq!(unpaywall[0].oa_status.as_deref(), Some("gold"));

        let openalex = fetch_openalex_works_full(
            &dois, 50, &cfg, None, None, &token, &resolver, &transport, &sleeper,
        )?;
        assert_eq!(openalex[0].oa_status.as_deref(), Some("green"));
        assert_eq!(transport.call_count(), 3);
        Ok(())
    }

    #[test]
    fn cache_hit_skips_transport_and_corruption_refetches() -> ModelResult<()> {
        let resolver = OneResolver;
        let transport = RoutingTransport::new();
        let sleeper = RecordingSleeper {
            sleeps: RefCell::new(Vec::new()),
        };
        let cache = MapCache::default();
        let token = CancellationToken::new();
        let dois = ["10.1000/abc".to_string()];

        let first = fetch_openalex_works_full(
            &dois,
            50,
            &ProviderConfig::default(),
            None,
            Some(&cache),
            &token,
            &resolver,
            &transport,
            &sleeper,
        )?;
        assert_eq!(transport.call_count(), 1);
        let second = fetch_openalex_works_full(
            &dois,
            50,
            &ProviderConfig::default(),
            None,
            Some(&cache),
            &token,
            &resolver,
            &transport,
            &sleeper,
        )?;
        assert_eq!(first, second);
        assert_eq!(
            transport.call_count(),
            1,
            "cache hit must not call transport"
        );

        // Corrupt the stored body: integrity check must turn it into a miss.
        let key = cache.map.borrow().keys().next().expect("one entry").clone();
        cache.map.borrow_mut().insert(key, "{\"provider\":\"openalex\",\"parser_version\":\"v3\",\"integrity\":\"deadbeef\",\"body\":\"{}\"}".into());
        let _third = fetch_openalex_works_full(
            &dois,
            50,
            &ProviderConfig::default(),
            None,
            Some(&cache),
            &token,
            &resolver,
            &transport,
            &sleeper,
        )?;
        assert_eq!(transport.call_count(), 2, "corrupt entry must refetch");
        Ok(())
    }

    #[test]
    fn limiter_spaces_crossref_requests() -> ModelResult<()> {
        let resolver = OneResolver;
        let transport = RoutingTransport::new();
        let sleeper = RecordingSleeper {
            sleeps: RefCell::new(Vec::new()),
        };
        let limiter = PoliteRateLimiter::new(10.0)?;
        let token = CancellationToken::new();
        let dois = ["10.1000/abc".to_string(), "10.1000/def".to_string()];
        let _ = fetch_crossref_works(
            &dois,
            &ProviderConfig::default(),
            Some(&limiter),
            None,
            &token,
            &resolver,
            &transport,
            &sleeper,
        )?;
        assert_eq!(transport.call_count(), 2);
        let sleeps = sleeper.sleeps.borrow();
        assert_eq!(sleeps.len(), 1, "second request must wait: {sleeps:?}");
        assert!(sleeps[0] >= 90, "waited only {}ms", sleeps[0]);
        Ok(())
    }

    #[test]
    fn funder_graph_counts_pairs_and_draws_svg() -> ModelResult<()> {
        let works = vec![
            work("10.1000/a", &["Fund <X>", "Fund Y"]),
            work("10.1000/b", &["Fund <X>"]),
            work("10.1000/c", &[]),
        ];
        let terms = vec![
            vec![
                "Neural".to_string(),
                "neural".to_string(),
                " Learning ".to_string(),
            ],
            vec!["neural".to_string()],
            vec!["orphan".to_string()],
        ];
        let graph = funder_keyword_graph(&works, &terms)?;
        assert_eq!(graph.funders.len(), 2);
        assert_eq!(graph.funders[0].name, "Fund <X>");
        assert_eq!(graph.funders[0].works, 2);
        let edge = graph
            .edges
            .iter()
            .find(|e| e.funder == "Fund <X>" && e.term == "neural")
            .expect("edge");
        assert_eq!(edge.works, 2);
        assert!(funder_keyword_graph(&works, &terms[..2]).is_err());

        let svg = funder_graph_svg(&graph, 10, "Funding <2026>");
        assert_eq!(svg, funder_graph_svg(&graph, 10, "Funding <2026>"));
        assert!(svg.contains("Fund &lt;X&gt;"));
        assert!(!svg.contains("Fund <X>"));
        assert!(svg.contains("<line"));
        assert!(svg.contains("neural"));
        Ok(())
    }
}

#[cfg(test)]
mod retrieval_tests {
    use super::*;
    use crate::fetch::{HttpReply, Resolver, Transport};
    use std::cell::RefCell;
    use std::net::IpAddr;

    struct OneResolver;
    impl Resolver for OneResolver {
        fn resolve(&self, _host: &str) -> ModelResult<Vec<IpAddr>> {
            Ok(vec!["8.8.8.8".parse().expect("test address")])
        }
    }

    struct WorkTransport {
        calls: RefCell<Vec<String>>,
    }
    impl Transport for WorkTransport {
        fn get(&self, url: &crate::netguard::SafeUrl, _pinned: IpAddr) -> ModelResult<HttpReply> {
            self.calls.borrow_mut().push(url.url.clone());
            let body: &[u8] = br#"{"results":[
              {"id":"https://openalex.org/W123","doi":"https://doi.org/10.1000/ABC","display_name":"Graph <Study>","publication_year":2021,"cited_by_count":42,"referenced_works":["https://openalex.org/W200","not-a-url","W201"],"open_access":{"oa_status":"gold","oa_url":"https://example.org/a.pdf"},"is_retracted":false,"keywords":[{"display_name":"Networks"},{"display_name":"Science"}],"authorships":[{"author":{"display_name":"Ada Lovelace"}},{"author":{"display_name":"Alan Turing"}},{"author":{"display_name":"Grace Hopper"}},{"author":{"display_name":"Fourth Author"}}]},
              {"id":"W200","doi":null,"display_name":"Older cited work","publication_year":2015,"cited_by_count":7,"referenced_works":[],"open_access":null,"is_retracted":true,"keywords":[],"authorships":[]},
              {"doi":"10.1000/noid"}
            ]}"#;
            Ok(HttpReply {
                status: 200,
                location: None,
                retry_after_s: None,
                body: body.to_vec(),
            })
        }
    }

    struct NoopSleeper;
    impl crate::fetch::Sleeper for NoopSleeper {
        fn sleep_ms(&self, _ms: u64) {}
    }

    #[test]
    fn ids_and_dates_normalise() {
        assert_eq!(
            normalise_openalex_id("https://openalex.org/W123"),
            Some("W123".to_string())
        );
        assert_eq!(normalise_openalex_id(" W42 "), Some("W42".to_string()));
        assert_eq!(normalise_openalex_id("w42"), None);
        assert_eq!(normalise_openalex_id("A123"), None);
        assert_eq!(normalise_openalex_id("W"), None);
        assert_eq!(ymd_from_epoch_ms(0), "1970-01-01");
        assert_eq!(ymd_from_epoch_ms(1_704_067_200_000), "2024-01-01");
        assert_eq!(ymd_from_epoch_ms(1_709_164_800_000), "2024-02-29");
        assert_eq!(ymd_from_epoch_ms(-86_400_000), "1969-12-31");
    }

    #[test]
    fn work_list_parses_defensively() -> ModelResult<()> {
        let json = r#"{"results":[{"id":"https://openalex.org/W123","doi":"https://doi.org/10.1000/ABC","display_name":"Graph <Study>","publication_year":2021,"cited_by_count":42,"referenced_works":["https://openalex.org/W200","junk"],"open_access":{"oa_status":"gold","oa_url":"https://example.org/a.pdf"},"keywords":[{"display_name":"Networks"}],"authorships":[{"author":{"display_name":"Ada Lovelace"}}]},{"doi":"10.1000/noid"}]}"#;
        let works = parse_openalex_work_list(json)?;
        assert_eq!(works.len(), 1, "items without a valid id are skipped");
        let w = &works[0];
        assert_eq!(w.id, "W123");
        assert_eq!(w.doi.as_deref(), Some("10.1000/abc"));
        assert_eq!(w.year, Some(2021));
        assert_eq!(w.cited_by_count, 42);
        assert_eq!(w.referenced_works, ["W200"]);
        assert_eq!(w.keywords, ["Networks"]);
        assert_eq!(w.authors_summary(), "Ada Lovelace");
        assert!(parse_openalex_work_list("{}").is_err());
        Ok(())
    }

    #[test]
    fn retrieval_fetchers_build_expected_urls() -> ModelResult<()> {
        let resolver = OneResolver;
        let transport = WorkTransport {
            calls: RefCell::new(Vec::new()),
        };
        let sleeper = NoopSleeper;
        let cfg = ProviderConfig::default();
        let token = CancellationToken::new();

        let by_ids = fetch_openalex_works_by_ids(
            &[
                "W123".to_string(),
                "https://openalex.org/W200".to_string(),
                "W123".to_string(),
            ],
            &cfg,
            None,
            None,
            &token,
            &resolver,
            &transport,
            &sleeper,
        )?;
        assert_eq!(by_ids.len(), 2);
        assert_eq!(
            by_ids[0].authors.len(),
            3,
            "parser keeps at most three authors"
        );
        assert!(transport.calls.borrow()[0].contains("filter=ids.openalex:W123|W200"));

        let by_dois = fetch_openalex_works_by_dois(
            &["10.1000/abc".to_string()],
            &cfg,
            None,
            None,
            &token,
            &resolver,
            &transport,
            &sleeper,
        )?;
        assert_eq!(by_dois.len(), 2);
        assert!(transport.calls.borrow()[1].contains("filter=doi:10.1000/abc"));

        let citing = fetch_openalex_works_by_filter(
            "cites:W123",
            50,
            Some("publication_date:desc"),
            &cfg,
            None,
            None,
            &token,
            &resolver,
            &transport,
            &sleeper,
        )?;
        assert_eq!(citing.len(), 2);
        assert!(transport.calls.borrow()[2].contains("filter=cites:W123"));
        assert!(transport.calls.borrow()[2].contains("sort=publication_date:desc"));

        let found = fetch_openalex_search(
            "graph theory",
            25,
            &cfg,
            None,
            None,
            &token,
            &resolver,
            &transport,
            &sleeper,
        )?;
        assert_eq!(found.len(), 2);
        assert!(transport.calls.borrow()[3].contains("search=graph%20theory"));
        assert!(transport.calls.borrow()[3].contains("per-page=25"));

        assert!(
            fetch_openalex_works_by_ids(
                &["bogus".to_string()],
                &cfg,
                None,
                None,
                &token,
                &resolver,
                &transport,
                &sleeper
            )
            .is_err()
        );
        assert!(
            fetch_openalex_search(
                "  ", 25, &cfg, None, None, &token, &resolver, &transport, &sleeper
            )
            .is_err()
        );
        assert!(openalex_works_url(None, None, 0, None, &cfg).is_err());
        assert!(openalex_works_url(None, None, 201, None, &cfg).is_err());
        Ok(())
    }
}

#[cfg(test)]
mod crossref_xml_tests {
    use super::*;
    use crate::fetch::{HttpReply, Resolver, Transport};
    use std::cell::RefCell;
    use std::net::IpAddr;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<doi_records>
  <doi_record>
    <crossref>
      <journal>
        <journal_issue>
          <publication_date media_type="print"><year>2021</year><month>3</month></publication_date>
        </journal_issue>
        <journal_article publication_type="full_text">
          <titles><title>Graph <i>Study</i> Results</title></titles>
          <contributors>
            <person contributor_role="author" sequence="first"><given_name>Ada</given_name><surname>Lovelace</surname></person>
            <person contributor_role="author"><surname>Turing</surname></person>
          </contributors>
          <citation_list>
            <citation key="b1"><doi>10.1000/XYZ</doi></citation>
            <citation key="b2"><doi>10.1000/abc</doi></citation>
            <citation key="b3"><doi>not-a-doi</doi></citation>
          </citation_list>
          <doi_data><doi>10.1000/ABC</doi><resource>https://example.org/abi</resource></doi_data>
        </journal_article>
      </journal>
    </crossref>
  </doi_record>
</doi_records>"#;

    struct OneResolver;
    impl Resolver for OneResolver {
        fn resolve(&self, _host: &str) -> ModelResult<Vec<IpAddr>> {
            Ok(vec!["8.8.8.8".parse().expect("test address")])
        }
    }

    struct XmlTransport {
        calls: RefCell<Vec<String>>,
    }
    impl Transport for XmlTransport {
        fn get(&self, url: &crate::netguard::SafeUrl, _pinned: IpAddr) -> ModelResult<HttpReply> {
            self.calls.borrow_mut().push(url.url.clone());
            Ok(HttpReply {
                status: 200,
                location: None,
                retry_after_s: None,
                body: SAMPLE.as_bytes().to_vec(),
            })
        }
    }

    struct NoopSleeper;
    impl crate::fetch::Sleeper for NoopSleeper {
        fn sleep_ms(&self, _ms: u64) {}
    }

    #[test]
    fn xml_url_uses_transform_path() -> ModelResult<()> {
        let config = ProviderConfig {
            mailto: Some("lab@example.org".into()),
            api_key: None,
        };
        let url = crossref_work_xml_url("10.1000/ABC", &config)?;
        assert!(
            url.starts_with("https://api.crossref.org/works/10.1000/abc"),
            "{url}"
        );
        assert!(url.contains(CROSSREF_UNIXREF_SUFFIX), "{url}");
        assert!(url.contains("mailto=lab%40example.org"), "{url}");
        Ok(())
    }

    #[test]
    fn parse_unixref_sample() -> ModelResult<()> {
        let work = parse_crossref_work_xml(SAMPLE)?;
        assert_eq!(work.doi, "10.1000/abc");
        assert_eq!(work.title.as_deref(), Some("Graph"));
        assert_eq!(work.authors, ["Ada Lovelace", "Turing"]);
        assert_eq!(work.year, Some(2021));
        assert_eq!(work.cited_dois, ["10.1000/abc", "10.1000/xyz"]);
        assert_eq!(work.oa_url.as_deref(), Some("https://example.org/abi"));
        let enrichment = work.to_enrichment();
        assert_eq!(enrichment.doi, "10.1000/abc");
        assert_eq!(
            enrichment.oa_url.as_deref(),
            Some("https://example.org/abi")
        );
        assert!(!enrichment.is_retracted);
        assert!(enrichment.funders.is_empty());
        Ok(())
    }

    #[test]
    fn xxe_payload_is_rejected_before_parsing() {
        let payload = "<?xml version=\"1.0\"?><!DOCTYPE r [<!ENTITY xxe SYSTEM \"file:///etc/passwd\">]><r>&xxe;</r>";
        let err = parse_crossref_work_xml(payload).expect_err("XXE must be rejected");
        assert!(err.to_string().contains("xml rejected"), "{err}");
    }

    #[test]
    fn fetch_xml_uses_validated_pipeline_and_cancellation() -> ModelResult<()> {
        let transport = XmlTransport {
            calls: RefCell::new(Vec::new()),
        };
        let config = ProviderConfig::default();
        let works = fetch_crossref_works_xml(
            &["10.1000/abc".to_string()],
            &config,
            None,
            None,
            &CancellationToken::new(),
            &OneResolver,
            &transport,
            &NoopSleeper,
        )?;
        assert_eq!(works.len(), 1);
        assert_eq!(works[0].doi, "10.1000/abc");
        assert_eq!(works[0].oa_url.as_deref(), Some("https://example.org/abi"));
        let calls = transport.calls.borrow();
        assert_eq!(calls.len(), 1);
        assert!(calls[0].contains(CROSSREF_UNIXREF_SUFFIX), "{}", calls[0]);

        let cancelled = CancellationToken::new();
        cancelled.cancel();
        let err = fetch_crossref_works_xml(
            &["10.1000/abc".to_string()],
            &config,
            None,
            None,
            &cancelled,
            &OneResolver,
            &transport,
            &NoopSleeper,
        )
        .expect_err("cancelled token must abort");
        assert!(matches!(err, ModelError::Cancelled));
        Ok(())
    }
}
