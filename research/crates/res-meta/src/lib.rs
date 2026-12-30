//! `res-meta` — meta-analysis and statistical utilities (AGENT-RESEARCH M3).
//!
//! * `effect` — effect sizes MD, SMD (Hedges' g), log OR, log RR, Fisher z (T3-09).
//! * `pool` — fixed effect, Mantel-Haenszel OR, heterogeneity, DerSimonian-Laird,
//!   REML, random-effects pooling with prediction interval (T3-09).
//! * `bias` — forest rows, funnel data, Egger, Begg, subgroup, leave-one-out (T3-10).
//! * `stats` — descriptive, Pearson, Spearman, chi-square independence, regression (T3-17).
//!
//! * `plot` — forest and funnel plots as SVG (T3-10).

pub mod bias;
pub mod dist;
pub mod effect;
pub mod plot;
pub mod pool;
pub mod stats;

use res_model::CONTRACT_VERSION;
use thiserror::Error;

/// Feature identifiers owned by this crate.
pub const MODULE_IDS: [&str; 3] = ["T3-09", "T3-10", "T3-17"];

/// Errors for meta-analysis and statistics.
#[derive(Debug, Error, PartialEq)]
pub enum MetaError {
    /// Input violates a documented precondition.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// A numerical routine failed (non-finite value, degenerate distribution).
    #[error("numeric failure: {0}")]
    Numeric(String),
    /// SVG construction failed.
    #[error(transparent)]
    Svg(#[from] res_svg::SvgError),
    /// Shared model failure (cancellation).
    #[error(transparent)]
    Model(#[from] res_model::ModelError),
}

/// Result alias used across the crate.
pub type MetaResult<T> = Result<T, MetaError>;

/// Contract version this crate is built against.
pub fn contract_version() -> &'static str {
    CONTRACT_VERSION
}

/// Two-sided 95% z critical value used throughout (spec §9.1).
pub const Z_975: f64 = 1.959_964;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_non_empty_and_unique() {
        let mut sorted = MODULE_IDS.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), MODULE_IDS.len());
    }

    #[test]
    fn zero_degrees_of_freedom_is_an_error_not_a_panic() -> MetaResult<()> {
        // \u{a7}36.4 case 14.
        assert!(dist::t_two_sided_p(1.0, 0.0).is_err());
        assert!(dist::t_quantile(0.975, 0.0).is_err());
        Ok(())
    }

    #[test]
    fn t_p_matches_normal_limit_for_large_df() -> MetaResult<()> {
        let p_t = dist::t_two_sided_p(1.96, 1.0e6)?;
        let p_z = dist::two_sided_p_normal(1.96)?;
        assert!((p_t - p_z).abs() < 1e-4);
        Ok(())
    }
}
