//! `res-slr` — AGENT-RESEARCH module family (milestone-scoped; see docs/research-algorithms.md).
//!
//! M0 scope: this crate only publishes its module registry so the workspace
//! graph, CI gates and contract documents can be frozen (research-contract-v0.1.0).
//! Algorithms for these modules are delivered in the milestones listed in
//! `docs/research-audit.md`.

use res_model::CONTRACT_VERSION;

/// Feature identifiers (from the AGENT-RESEARCH spec) owned by this crate.
pub const MODULE_IDS: [&str; 10] = [
    "T2-01", "T2-02", "T2-03", "T2-04", "T2-05", "T2-06", "T2-07", "T2-08", "T2-09", "T2-10",
];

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
