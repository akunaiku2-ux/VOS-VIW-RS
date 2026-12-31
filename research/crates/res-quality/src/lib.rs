//! `res-quality` — cross-cutting quality gates for the research
//! workspace (addendum v1.1: X-01..X-07, X-09, X-11, X-12).
//!
//! * **X-01** Data Doctor: corpus health score 0–100 with findings
//!   (missing fields, implausible years, mojibake, DOI conflicts,
//!   extreme author homonyms, retracted items).
//! * **X-02** evidence drill-down from UI clicks (network edge,
//!   cluster, RPYS peak, code-matrix cell, burst term, venue badge)
//!   to source documents with match offsets.
//! * **X-03** local venue watchlist import + matching (no hardcoded
//!   blacklist, ADD-HC-09).
//! * **X-04** journal preflight (print widths, effective font pt,
//!   export DPI, colour-distance warnings) and Viénot colourblind
//!   simulation on RGBA pixel buffers.
//! * **X-05** deterministic EN/ID captions and methods snippets.
//! * **X-06/X-07** exact ARI/NMI and parameter sweep driver.
//! * **X-09** KWIC concordance and bilingual thesaurus export.
//! * **X-11** assumption & missing-data checks (Shapiro–Francia
//!   W′ with deterministic Monte-Carlo p-values; Lilliefors for very
//!   large samples; Brown–Forsythe variance homogeneity).
//! * **X-12** auto-checkpoints (`VACUUM INTO`, retention 5) plus an
//!   in-session undo/redo label stack.
//!
//! Everything is pure and deterministic: no clocks, no ambient RNG.

pub mod assumptions;
pub mod captions;
pub mod checkpoints;
pub mod clusters;
pub mod colorblind;
pub mod doctor;
pub mod drilldown;
pub mod kwic;
pub mod preflight;
pub mod watchlist;

use thiserror::Error;

/// Feature identifiers owned by this crate.
pub const MODULE_IDS: [&str; 10] = [
    "X-01", "X-02", "X-03", "X-04", "X-05", "X-06", "X-07", "X-09", "X-11", "X-12",
];

/// Errors for quality-gate operations.
#[derive(Debug, Error, PartialEq)]
pub enum QualityError {
    /// Input violates a documented precondition.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// Database layer failure (checkpoint persistence).
    #[error("database error: {0}")]
    Db(String),
}

impl From<res_db::DbError> for QualityError {
    fn from(err: res_db::DbError) -> Self {
        QualityError::Db(err.to_string())
    }
}

/// Bilingual output language (X-05/X-11 templates).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Id,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_ids_match_spec() {
        assert_eq!(
            MODULE_IDS,
            [
                "X-01", "X-02", "X-03", "X-04", "X-05", "X-06", "X-07", "X-09", "X-11", "X-12"
            ]
        );
    }
}
