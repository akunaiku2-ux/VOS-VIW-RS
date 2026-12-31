//! Forest rows, funnel data, publication-bias tests, subgroup and leave-one-out
//! (spec §9.2, T3-10). Rendering to SVG is handled elsewhere.

use crate::dist::{t_two_sided_p, two_sided_p_normal};
use crate::effect::Effect;
use crate::pool::{RandomEffects, heterogeneity, random_effects_dl};
use crate::{MetaError, MetaResult, Z_975};
use res_model::CancellationToken;

/// Minimum studies before Egger/Begg are considered adequately powered.
pub const MIN_STUDIES_POWER: usize = 10;

/// One forest-plot row on the model scale.
#[derive(Debug, Clone, PartialEq)]
pub struct ForestRow {
    /// Study label.
    pub label: String,
    /// Study effect `y_i`.
    pub effect: f64,
    /// Lower 95% CI of the study effect.
    pub ci_low: f64,
    /// Upper 95% CI of the study effect.
    pub ci_high: f64,
    /// Random-effects weight in percent of the total.
    pub weight_pct: f64,
}

/// Shared precondition for bias/forest entry points (Bagian 28, audit round
/// two): every effect finite with strictly positive variance. Without it,
/// `v <= 0` or non-finite values decay into inf/NaN rows returned as Ok.
fn valid_effects(effects: &[Effect]) -> MetaResult<()> {
    if effects
        .iter()
        .any(|e| !e.y.is_finite() || !e.v.is_finite() || e.v <= 0.0)
    {
        return Err(MetaError::InvalidInput(
            "effects must be finite with positive variance".into(),
        ));
    }
    Ok(())
}

/// Build forest rows with random-effects weights `1 / (v_i + τ²)`.
pub fn forest_rows(labels: &[String], effects: &[Effect], tau2: f64) -> MetaResult<Vec<ForestRow>> {
    if labels.len() != effects.len() {
        return Err(MetaError::InvalidInput(
            "labels and effects differ in length".into(),
        ));
    }
    valid_effects(effects)?;
    let weights: Vec<f64> = effects.iter().map(|e| 1.0 / (e.v + tau2)).collect();
    let total: f64 = weights.iter().sum();
    if !(total.is_finite() && total > 0.0) {
        return Err(MetaError::Numeric("weights sum is not positive".into()));
    }
    Ok(labels
        .iter()
        .zip(effects)
        .zip(&weights)
        .map(|((label, e), w)| {
            let se = e.v.sqrt();
            ForestRow {
                label: label.clone(),
                effect: e.y,
                ci_low: e.y - Z_975 * se,
                ci_high: e.y + Z_975 * se,
                weight_pct: w / total * 100.0,
            }
        })
        .collect())
}

/// One funnel-plot point: effect on X, standard error on Y (inverted axis).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FunnelPoint {
    /// Study effect.
    pub effect: f64,
    /// Standard error `sqrt(v_i)`.
    pub se: f64,
}

/// Funnel points plus the 95% pseudo-CI boundary at `se_max`.
#[derive(Debug, Clone, PartialEq)]
pub struct Funnel {
    /// One point per study.
    pub points: Vec<FunnelPoint>,
    /// Pooled centre used for the triangle (fixed effect).
    pub centre: f64,
    /// Boundary as `(se, low, high)` triples from SE 0 to the largest SE.
    pub boundary: Vec<(f64, f64, f64)>,
}

/// Build funnel data. The triangle uses the fixed-effect centre `μ̂ ± 1.96·SE`.
pub fn funnel(effects: &[Effect]) -> MetaResult<Funnel> {
    if effects.is_empty() {
        return Err(MetaError::InvalidInput("no studies".into()));
    }
    valid_effects(effects)?;
    let sum_w: f64 = effects.iter().map(|e| 1.0 / e.v).sum();
    let centre = effects.iter().map(|e| e.y / e.v).sum::<f64>() / sum_w;
    let se_max = effects.iter().map(|e| e.v.sqrt()).fold(0.0_f64, f64::max);
    let steps = 20;
    let boundary = (0..=steps)
        .map(|i| {
            let se = se_max * i as f64 / steps as f64;
            (se, centre - Z_975 * se, centre + Z_975 * se)
        })
        .collect();
    let points = effects
        .iter()
        .map(|e| FunnelPoint {
            effect: e.y,
            se: e.v.sqrt(),
        })
        .collect();
    Ok(Funnel {
        points,
        centre,
        boundary,
    })
}

/// Egger's regression test result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Egger {
    /// Intercept (bias indicator).
    pub intercept: f64,
    /// Standard error of the intercept.
    pub se: f64,
    /// t statistic on `k - 2` df.
    pub t: f64,
    /// Degrees of freedom `k - 2`.
    pub df: f64,
    /// Two-sided p-value.
    pub p: f64,
    /// True when `k < 10`: result is underpowered.
    pub underpowered: bool,
}

/// Egger's test: regress `y_i / SE_i` on `1 / SE_i`; the intercept tests asymmetry.
pub fn egger(effects: &[Effect]) -> MetaResult<Egger> {
    let k = effects.len();
    if k < 3 {
        return Err(MetaError::InvalidInput(
            "Egger needs at least 3 studies".into(),
        ));
    }
    valid_effects(effects)?;
    let x: Vec<f64> = effects.iter().map(|e| 1.0 / e.v.sqrt()).collect();
    let y: Vec<f64> = effects.iter().map(|e| e.y / e.v.sqrt()).collect();
    let (intercept, _slope, rss, sxx, xbar) = ols(&x, &y)?;
    let df = (k - 2) as f64;
    let s2 = rss / df;
    let se = (s2 * (1.0 / k as f64 + xbar * xbar / sxx)).sqrt();
    let t = if se > 0.0 {
        intercept / se
    } else {
        f64::INFINITY * intercept.signum()
    };
    Ok(Egger {
        intercept,
        se,
        t,
        df,
        p: t_two_sided_p(t, df)?,
        underpowered: k < MIN_STUDIES_POWER,
    })
}

/// Returns `(intercept, slope, residual SS, Sxx, mean x)`.
fn ols(x: &[f64], y: &[f64]) -> MetaResult<(f64, f64, f64, f64, f64)> {
    let n = x.len() as f64;
    let xbar = x.iter().sum::<f64>() / n;
    let ybar = y.iter().sum::<f64>() / n;
    let sxx: f64 = x.iter().map(|xi| (xi - xbar).powi(2)).sum();
    if sxx.is_nan() || sxx <= 0.0 {
        return Err(MetaError::InvalidInput(
            "regression predictor has no variation".into(),
        ));
    }
    let sxy: f64 = x
        .iter()
        .zip(y)
        .map(|(xi, yi)| (xi - xbar) * (yi - ybar))
        .sum();
    let slope = sxy / sxx;
    let intercept = ybar - slope * xbar;
    let rss: f64 = x
        .iter()
        .zip(y)
        .map(|(xi, yi)| (yi - intercept - slope * xi).powi(2))
        .sum();
    Ok((intercept, slope, rss, sxx, xbar))
}

/// Begg and Mazumdar rank correlation result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Begg {
    /// Kendall's τ between standardized effects and variances.
    pub tau: f64,
    /// Normal approximation z (no tie correction).
    pub z: f64,
    /// Two-sided p-value.
    pub p: f64,
    /// True when `k < 10`.
    pub underpowered: bool,
}

/// Begg's rank-correlation test on `t_i* = (y_i - μ̂) / sqrt(v_i - var(μ̂))` vs `v_i`.
pub fn begg(effects: &[Effect]) -> MetaResult<Begg> {
    let k = effects.len();
    if k < 3 {
        return Err(MetaError::InvalidInput(
            "Begg needs at least 3 studies".into(),
        ));
    }
    valid_effects(effects)?;
    let sum_w: f64 = effects.iter().map(|e| 1.0 / e.v).sum();
    let mu = effects.iter().map(|e| e.y / e.v).sum::<f64>() / sum_w;
    let var_mu = 1.0 / sum_w;
    let mut s: f64 = 0.0;
    for (i, ei) in effects.iter().enumerate() {
        let ti = (ei.y - mu) / (ei.v - var_mu).sqrt();
        for ej in &effects[i + 1..] {
            let tj = (ej.y - mu) / (ej.v - var_mu).sqrt();
            s += sign(tj - ti) * sign(ej.v - ei.v);
        }
    }
    let n = k as f64;
    let pairs = n * (n - 1.0) / 2.0;
    let var_s = n * (n - 1.0) * (2.0 * n + 5.0) / 18.0;
    let z = s / var_s.sqrt();
    Ok(Begg {
        tau: s / pairs,
        z,
        p: two_sided_p_normal(z)?,
        underpowered: k < MIN_STUDIES_POWER,
    })
}

fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// One subgroup result.
#[derive(Debug, Clone, PartialEq)]
pub struct SubgroupResult {
    /// Subgroup label and its random-effects pooled result.
    pub groups: Vec<(String, RandomEffects)>,
    /// Q between subgroups.
    pub q_between: f64,
    /// Degrees of freedom `G - 1`.
    pub df: f64,
    /// p-value of Q between.
    pub p: f64,
}

/// Subgroup analysis with DerSimonian-Laird pooling within each group.
pub fn subgroup(groups: &[(String, Vec<Effect>)]) -> MetaResult<SubgroupResult> {
    if groups.len() < 2 {
        return Err(MetaError::InvalidInput(
            "subgroup needs at least 2 groups".into(),
        ));
    }
    for (_, group_effects) in groups {
        valid_effects(group_effects)?;
    }
    let pooled: Vec<(String, RandomEffects)> = groups
        .iter()
        .map(|(name, effects)| -> MetaResult<(String, RandomEffects)> {
            Ok((name.clone(), random_effects_dl(effects)?))
        })
        .collect::<MetaResult<_>>()?;
    let weights: Vec<f64> = pooled
        .iter()
        .map(|(_, r)| 1.0 / (r.pooled.se * r.pooled.se))
        .collect();
    let sum_w: f64 = weights.iter().sum();
    let mean_mu: f64 = weights
        .iter()
        .zip(&pooled)
        .map(|(w, (_, r))| w * r.pooled.estimate)
        .sum::<f64>()
        / sum_w;
    let q_between: f64 = weights
        .iter()
        .zip(&pooled)
        .map(|(w, (_, r))| w * (r.pooled.estimate - mean_mu).powi(2))
        .sum();
    let df = groups.len() as f64 - 1.0;
    let p = crate::dist::chi2_upper_p(q_between, df)?;
    Ok(SubgroupResult {
        groups: pooled,
        q_between,
        df,
        p,
    })
}

/// One leave-one-out row.
#[derive(Debug, Clone, PartialEq)]
pub struct LeaveOneOut {
    /// Label of the study left out.
    pub omitted: String,
    /// Random-effects estimate without this study.
    pub estimate: f64,
    /// Lower 95% CI bound.
    pub ci_low: f64,
    /// Upper 95% CI bound.
    pub ci_high: f64,
    /// I² of the remaining studies, percent.
    pub i2: f64,
}

/// Leave-one-out sensitivity with DerSimonian-Laird pooling. Requires `k >= 3`.
pub fn leave_one_out(labels: &[String], effects: &[Effect]) -> MetaResult<Vec<LeaveOneOut>> {
    leave_one_out_observed(labels, effects, &CancellationToken::new(), &mut |_| {})
}

/// [`leave_one_out`] with cancellation (checked before each omitted study) and
/// progress (`0.0..=1.0`, one call per study).
pub fn leave_one_out_observed(
    labels: &[String],
    effects: &[Effect],
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> MetaResult<Vec<LeaveOneOut>> {
    if labels.len() != effects.len() {
        return Err(MetaError::InvalidInput(
            "labels and effects differ in length".into(),
        ));
    }
    if effects.len() < 3 {
        return Err(MetaError::InvalidInput(
            "leave-one-out needs at least 3 studies".into(),
        ));
    }
    valid_effects(effects)?;
    let mut out = Vec::with_capacity(effects.len());
    for omit in 0..effects.len() {
        cancel.checkpoint()?;
        let rest: Vec<Effect> = effects
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != omit)
            .map(|(_, e)| *e)
            .collect();
        let re = random_effects_dl(&rest)?;
        let i2 = heterogeneity(&rest)?.i2;
        out.push(LeaveOneOut {
            omitted: labels.get(omit).cloned().unwrap_or_default(),
            estimate: re.pooled.estimate,
            ci_low: re.pooled.ci_low,
            ci_high: re.pooled.ci_high,
            i2,
        });
        progress((omit + 1) as f64 / effects.len() as f64);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effects(y: &[f64], v: &[f64]) -> Vec<Effect> {
        y.iter().zip(v).map(|(&y, &v)| Effect { y, v }).collect()
    }

    #[test]
    fn egger_intercept_is_zero_when_effects_are_constant() -> MetaResult<()> {
        // y_i = 2 for all studies → y_i/SE_i = 2·(1/SE_i) exactly → intercept 0.
        let e = effects(&[2.0, 2.0, 2.0, 2.0], &[0.04, 0.09, 0.16, 0.25]);
        let r = egger(&e)?;
        assert!(r.intercept.abs() < 1e-9);
        assert!(r.underpowered);
        Ok(())
    }

    #[test]
    fn forest_weights_sum_to_hundred() -> MetaResult<()> {
        let e = effects(&[1.0, 2.0, 3.0], &[0.5, 1.0, 2.0]);
        let labels: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let rows = forest_rows(&labels, &e, 0.3)?;
        let total: f64 = rows.iter().map(|r| r.weight_pct).sum();
        assert!((total - 100.0).abs() < 1e-9);
        Ok(())
    }

    #[test]
    fn leave_one_out_returns_one_row_per_study() -> MetaResult<()> {
        let e = effects(&[1.0, 1.2, 0.8, 3.0], &[0.1, 0.1, 0.2, 0.2]);
        let labels: Vec<String> = (1..=4).map(|i| format!("S{i}")).collect();
        let rows = leave_one_out(&labels, &e)?;
        assert_eq!(rows.len(), 4);
        assert_eq!(rows.first().map(|r| r.omitted.as_str()), Some("S1"));
        Ok(())
    }

    #[test]
    fn subgroup_with_identical_groups_has_zero_q_between() -> MetaResult<()> {
        let g = effects(&[1.0, 1.0], &[0.1, 0.2]);
        let r = subgroup(&[("x".into(), g.clone()), ("y".into(), g)])?;
        assert!(r.q_between.abs() < 1e-9);
        assert_eq!(r.df, 1.0);
        Ok(())
    }

    #[test]
    fn bias_fns_reject_nonpositive_or_nonfinite_variance() {
        // Bagian 28 putaran kedua (audit): bias/forest entry points validate
        // effects up front instead of propagating inf/NaN geometry as Ok.
        let labels: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let zero_v = effects(&[1.0, 2.0, 3.0], &[0.0, 0.1, 0.2]);
        assert!(forest_rows(&labels, &zero_v, 0.1).is_err());
        assert!(funnel(&zero_v).is_err());
        assert!(egger(&zero_v).is_err());
        assert!(begg(&zero_v).is_err());
        assert!(leave_one_out(&labels, &zero_v).is_err());
        let nan_y = effects(&[f64::NAN, 2.0, 3.0], &[0.1, 0.1, 0.2]);
        assert!(egger(&nan_y).is_err());
        let neg_v = effects(&[1.0, 2.0, 3.0], &[-0.5, 0.1, 0.2]);
        assert!(funnel(&neg_v).is_err());
    }

    #[test]
    fn begg_needs_three_studies() {
        assert!(begg(&effects(&[1.0, 2.0], &[0.1, 0.2])).is_err());
    }
}

#[cfg(test)]
mod cancel_tests {
    use super::*;

    fn three() -> (Vec<String>, Vec<Effect>) {
        let labels = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let effects = vec![
            Effect { y: 0.5, v: 0.1 },
            Effect { y: 0.2, v: 0.2 },
            Effect { y: 0.9, v: 0.3 },
        ];
        (labels, effects)
    }

    #[test]
    fn cancelled_leave_one_out_reports_cancelled() {
        let (labels, effects) = three();
        let token = CancellationToken::new();
        token.cancel();
        let err =
            leave_one_out_observed(&labels, &effects, &token, &mut |_| {}).expect_err("cancelled");
        assert!(matches!(
            err,
            MetaError::Model(res_model::ModelError::Cancelled)
        ));
    }

    #[test]
    fn leave_one_out_progress_reaches_one_and_matches_plain_call() {
        let (labels, effects) = three();
        let mut seen = Vec::new();
        let observed =
            leave_one_out_observed(&labels, &effects, &CancellationToken::new(), &mut |p| {
                seen.push(p)
            })
            .expect("observed");
        assert_eq!(seen, vec![1.0 / 3.0, 2.0 / 3.0, 1.0]);
        assert_eq!(observed, leave_one_out(&labels, &effects).expect("plain"));
    }
}
