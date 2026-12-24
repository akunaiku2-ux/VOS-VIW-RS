//! `res-discovery` — AGENT-RESEARCH module family (milestone-scoped; see docs/research-algorithms.md).
//!
//! M0 scope: this crate only publishes its module registry so the workspace
//! graph, CI gates and contract documents can be frozen (research-contract-v0.1.0).
//! Algorithms for these modules are delivered in the milestones listed in
//! `docs/research-audit.md`.

use res_model::CONTRACT_VERSION;

/// Feature identifiers (from the AGENT-RESEARCH spec) owned by this crate.
pub const MODULE_IDS: [&str; 8] = [
    "T1-01", "T1-02", "T1-03", "T1-04", "T1-05", "T1-06", "T1-07", "T1-08",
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
