//! Effect sizes for one study (spec §9.1 items 1–5).

use crate::{MetaError, MetaResult};

/// Which effect measure to compute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    /// Mean difference on the raw scale.
    MeanDifference,
    /// Hedges' g (small-sample corrected standardized mean difference).
    Smd,
    /// Log odds ratio.
    LogOdds,
    /// Log risk ratio.
    LogRisk,
    /// Fisher's z transform of a correlation.
    FisherZ,
}

/// Raw study data. Binary cells: `a` exposed events, `b` exposed non-events,
/// `c` control events, `d` control non-events.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StudyData {
    /// Two-group continuous summary.
    Continuous {
        /// Mean of group 1.
        mean1: f64,
        /// SD of group 1.
        sd1: f64,
        /// Size of group 1.
        n1: u64,
        /// Mean of group 2.
        mean2: f64,
        /// SD of group 2.
        sd2: f64,
        /// Size of group 2.
        n2: u64,
    },
    /// 2×2 table.
    Binary {
        /// Exposed events.
        a: u64,
        /// Exposed non-events.
        b: u64,
        /// Control events.
        c: u64,
        /// Control non-events.
        d: u64,
    },
    /// Pearson correlation with sample size.
    Correlation {
        /// Correlation coefficient in (-1, 1).
        r: f64,
        /// Sample size.
        n: u64,
    },
}

/// One study's effect estimate on the model scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effect {
    /// Effect estimate `y_i`.
    pub y: f64,
    /// Within-study variance `v_i` (strictly positive).
    pub v: f64,
}

fn finite(name: &str, x: f64) -> MetaResult<f64> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(MetaError::InvalidInput(format!("{name} must be finite")))
    }
}

/// Apply the Haldane-Anscombe `+0.5` correction to all four cells when any cell is zero.
pub fn haldane(a: u64, b: u64, c: u64, d: u64) -> [f64; 4] {
    let cells = [a as f64, b as f64, c as f64, d as f64];
    if cells.contains(&0.0) {
        cells.map(|x| x + 0.5)
    } else {
        cells
    }
}

/// Compute one study's effect for the requested measure.
pub fn compute_effect(kind: EffectKind, data: &StudyData) -> MetaResult<Effect> {
    match (kind, data) {
        (
            EffectKind::MeanDifference,
            StudyData::Continuous {
                mean1,
                sd1,
                n1,
                mean2,
                sd2,
                n2,
            },
        ) => {
            check_groups(*n1, *n2, *sd1, *sd2)?;
            let (n1f, n2f) = (*n1 as f64, *n2 as f64);
            let y = finite("mean difference", mean1 - mean2)?;
            let v = sd1 * sd1 / n1f + sd2 * sd2 / n2f;
            positive_variance(Effect { y, v })
        }
        (
            EffectKind::Smd,
            StudyData::Continuous {
                mean1,
                sd1,
                n1,
                mean2,
                sd2,
                n2,
            },
        ) => {
            check_groups(*n1, *n2, *sd1, *sd2)?;
            let (n1f, n2f) = (*n1 as f64, *n2 as f64);
            let df = n1f + n2f - 2.0;
            let pooled_var = ((n1f - 1.0) * sd1 * sd1 + (n2f - 1.0) * sd2 * sd2) / df;
            if pooled_var <= 0.0 {
                return Err(MetaError::InvalidInput(
                    "pooled SD is zero; SMD undefined".into(),
                ));
            }
            let d = (mean1 - mean2) / pooled_var.sqrt();
            let j = 1.0 - 3.0 / (4.0 * df - 1.0);
            let total = n1f + n2f;
            let v = j * j * (total / (n1f * n2f) + d * d / (2.0 * total));
            positive_variance(Effect {
                y: finite("Hedges' g", j * d)?,
                v,
            })
        }
        (EffectKind::LogOdds, StudyData::Binary { a, b, c, d }) => {
            let [a, b, c, d] = haldane(*a, *b, *c, *d);
            require_cells(&[a, b, c, d])?;
            let y = (a * d).ln() - (b * c).ln();
            let v = 1.0 / a + 1.0 / b + 1.0 / c + 1.0 / d;
            positive_variance(Effect {
                y: finite("log odds ratio", y)?,
                v,
            })
        }
        (EffectKind::LogRisk, StudyData::Binary { a, b, c, d }) => {
            let [a, b, c, d] = haldane(*a, *b, *c, *d);
            require_cells(&[a, b, c, d])?;
            let (n1, n2) = (a + b, c + d);
            let y = (a / n1).ln() - (c / n2).ln();
            let v = 1.0 / a - 1.0 / n1 + 1.0 / c - 1.0 / n2;
            positive_variance(Effect {
                y: finite("log risk ratio", y)?,
                v,
            })
        }
        (EffectKind::FisherZ, StudyData::Correlation { r, n }) => {
            if *n <= 3 {
                return Err(MetaError::InvalidInput("correlation needs n > 3".into()));
            }
            if !(r.is_finite() && r.abs() < 1.0) {
                return Err(MetaError::InvalidInput(
                    "correlation must satisfy |r| < 1".into(),
                ));
            }
            positive_variance(Effect {
                y: r.atanh(),
                v: 1.0 / (*n as f64 - 3.0),
            })
        }
        _ => Err(MetaError::InvalidInput(
            "effect kind does not match study data".into(),
        )),
    }
}

fn check_groups(n1: u64, n2: u64, sd1: f64, sd2: f64) -> MetaResult<()> {
    if n1 < 2 || n2 < 2 {
        return Err(MetaError::InvalidInput("each group needs n >= 2".into()));
    }
    if !(sd1.is_finite() && sd2.is_finite() && sd1 >= 0.0 && sd2 >= 0.0) {
        return Err(MetaError::InvalidInput(
            "SD must be finite and non-negative".into(),
        ));
    }
    Ok(())
}

fn require_cells(cells: &[f64; 4]) -> MetaResult<()> {
    if cells.iter().all(|x| x.is_finite() && *x > 0.0) {
        Ok(())
    } else {
        Err(MetaError::InvalidInput(
            "binary cells must be positive after correction".into(),
        ))
    }
}

fn positive_variance(effect: Effect) -> MetaResult<Effect> {
    if effect.v.is_finite() && effect.v > 0.0 {
        Ok(effect)
    } else {
        Err(MetaError::InvalidInput(
            "variance must be finite and > 0".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mean_difference_matches_formula() -> MetaResult<()> {
        let e = compute_effect(
            EffectKind::MeanDifference,
            &StudyData::Continuous {
                mean1: 5.0,
                sd1: 2.0,
                n1: 10,
                mean2: 3.0,
                sd2: 2.0,
                n2: 10,
            },
        )?;
        assert!((e.y - 2.0).abs() < 1e-12);
        assert!((e.v - 0.8).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn hedges_g_applies_small_sample_correction() -> MetaResult<()> {
        let e = compute_effect(
            EffectKind::Smd,
            &StudyData::Continuous {
                mean1: 5.0,
                sd1: 2.0,
                n1: 10,
                mean2: 3.0,
                sd2: 2.0,
                n2: 10,
            },
        )?;
        // d = 1, J = 1 - 3/(4*18 - 1) = 1 - 3/71
        let j = 1.0 - 3.0 / 71.0;
        assert!((e.y - j).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn zero_cell_uses_haldane_correction() -> MetaResult<()> {
        let e = compute_effect(
            EffectKind::LogOdds,
            &StudyData::Binary {
                a: 10,
                b: 0,
                c: 5,
                d: 5,
            },
        )?;
        let expected = (10.5f64 * 5.5).ln() - (0.5f64 * 5.5).ln();
        assert!((e.y - expected).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn fisher_z_rejects_invalid_domain() {
        assert!(
            compute_effect(
                EffectKind::FisherZ,
                &StudyData::Correlation { r: 1.0, n: 20 }
            )
            .is_err()
        );
        assert!(
            compute_effect(
                EffectKind::FisherZ,
                &StudyData::Correlation { r: 0.5, n: 3 }
            )
            .is_err()
        );
    }

    #[test]
    fn mismatched_kind_is_rejected() {
        assert!(
            compute_effect(
                EffectKind::LogRisk,
                &StudyData::Correlation { r: 0.2, n: 30 }
            )
            .is_err()
        );
    }
}
