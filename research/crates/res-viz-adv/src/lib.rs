//! `res-viz-adv` — AGENT-RESEARCH module family (milestone-scoped; see docs/research-algorithms.md).
//!
//! M0 scope: this crate only publishes its module registry so the workspace
//! graph, CI gates and contract documents can be frozen (research-contract-v0.1.0).
//! Algorithms for these modules are delivered in the milestones listed in
//! `docs/research-audit.md`.

use res_model::CONTRACT_VERSION;

/// Feature identifiers (from the AGENT-RESEARCH spec) owned by this crate.
pub const MODULE_IDS: [&str; 10] = [
    "T3-01", "T3-02", "T3-03", "T3-04", "T3-05", "T3-06", "T3-07", "T3-08", "T3-13", "T3-15",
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
