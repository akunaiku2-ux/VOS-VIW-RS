//! `res-corpus` — AGENT-RESEARCH corpus-level modules (T3-11, T3-12, T3-16).
//!
//! Status (see `docs/research-audit.md`): T3-11 topic models (NMF, LDA, UMass),
//! T3-12 qualitative coding, T3-16 author disambiguation, T3-18 deterministic report layout
//! (Markdown/HTML) and affiliation normalisation (M4 item 8) are implemented
//! with unit tests. T3-14 is
//! partial: DOI normalisation, batch planning, OpenAlex URL, 429 back-off,
//! retraction warnings and response parsing (`enrich::parse_openalex_works`)
//! exist; HTTP fetching does not (no network in this crate).

pub mod affiliation;
pub mod disambiguation;
pub mod enrich;
pub mod fetch;
pub mod netguard;
pub mod qualcoding;
pub mod report;
pub mod topics;
pub mod xmlguard;

use res_model::CONTRACT_VERSION;

/// Feature identifiers (from the AGENT-RESEARCH spec) owned by this crate.
pub const MODULE_IDS: [&str; 5] = ["T3-11", "T3-12", "T3-14", "T3-16", "T3-18"];

/// Contract version this crate is built against.
pub fn contract_version() -> &'static str {
    CONTRACT_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_non_empty_and_unique() {
        assert!(!MODULE_IDS.is_empty());
        let mut sorted = MODULE_IDS.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), MODULE_IDS.len());
    }
}
