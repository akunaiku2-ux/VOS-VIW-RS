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

use crate::fetch::{Resolver, Sleeper, Transport, fetch_validated_retry};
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

/// Build the OpenAlex URL for one batch. The `|` separator stays literal.
pub fn openalex_batch_url(batch: &[String]) -> ModelResult<String> {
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
    let url = format!(
        "{OPENALEX_WORKS}?filter=doi:{filter}&per-page={MAX_BATCH}&select=doi,open_access,is_retracted,funders,awards"
    );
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
    let mut urls = Vec::new();
    for batch in plan_batches(dois, batch_size)? {
        cancel.checkpoint()?;
        urls.push(openalex_batch_url(&batch)?);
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
    let urls = plan_requests(dois, batch_size, cancel)?;
    let mut all = Vec::new();
    for url in &urls {
        cancel.checkpoint()?;
        let body = fetch_validated_retry(
            url,
            resolver,
            transport,
            MAX_RESPONSE_BYTES,
            cancel,
            sleeper,
        )?;
        let text = String::from_utf8(body).map_err(|e| {
            ModelError::InvalidInput(format!("OpenAlex response is not UTF-8: {e}"))
        })?;
        all.extend(parse_openalex_works(&text)?);
    }
    Ok(all)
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
