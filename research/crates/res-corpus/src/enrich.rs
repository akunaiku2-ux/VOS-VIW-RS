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
//! Fetching and JSON parsing are deliberately not part of this module.

use res_model::{CancellationToken, ModelError, ModelResult};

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
    Ok(format!(
        "{OPENALEX_WORKS}?filter=doi:{filter}&per-page={MAX_BATCH}&select=doi,open_access,is_retracted,grants"
    ))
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
