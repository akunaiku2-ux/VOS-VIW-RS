//! Pooling models (spec §9.1 item 6): fixed effect, Mantel-Haenszel OR,
//! heterogeneity, DerSimonian-Laird, REML, random effects and prediction interval.

use crate::dist::{chi2_upper_p, t_quantile, two_sided_p_normal};
use crate::effect::{Effect, haldane};
use crate::{MetaError, MetaResult, Z_975};

/// Pooled estimate with 95% CI and two-sided z-test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pooled {
    /// Pooled estimate on the model scale.
    pub estimate: f64,
    /// Standard error of the estimate.
    pub se: f64,
    /// Lower 95% CI bound.
    pub ci_low: f64,
    /// Upper 95% CI bound.
    pub ci_high: f64,
    /// z statistic.
    pub z: f64,
    /// Two-sided p-value.
    pub p: f64,
}

/// Heterogeneity statistics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heterogeneity {
    /// Cochran's Q around the fixed-effect estimate.
    pub q: f64,
    /// Degrees of freedom `k - 1`.
    pub df: f64,
    /// p-value of Q.
    pub p_q: f64,
    /// I² in percent, `max(0, (Q - df) / Q) × 100`.
    pub i2: f64,
}

/// Random-effects result with prediction interval (when `k >= 3`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RandomEffects {
    /// Pooled random-effects estimate and CI.
    pub pooled: Pooled,
    /// Between-study variance τ².
    pub tau2: f64,
    /// Number of studies.
    pub k: usize,
    /// 95% prediction interval `(low, high)`, present only for `k >= 3`.
    pub prediction: Option<(f64, f64)>,
}

fn validate(effects: &[Effect]) -> MetaResult<()> {
    if effects.is_empty() {
        return Err(MetaError::InvalidInput("no studies to pool".into()));
    }
    for e in effects {
        if !(e.y.is_finite() && e.v.is_finite() && e.v > 0.0) {
            return Err(MetaError::InvalidInput(
                "every effect needs finite y and v > 0".into(),
            ));
        }
    }
    Ok(())
}

fn pooled_from(estimate: f64, se: f64) -> MetaResult<Pooled> {
    if !(estimate.is_finite() && se.is_finite() && se > 0.0) {
        return Err(MetaError::Numeric(
            "pooled estimate overflowed or standard error is invalid".into(),
        ));
    }
    let ci_low = estimate - Z_975 * se;
    let ci_high = estimate + Z_975 * se;
    if !(ci_low.is_finite() && ci_high.is_finite()) {
        return Err(MetaError::Numeric(
            "pooled confidence interval overflowed".into(),
        ));
    }
    let z = estimate / se;
    Ok(Pooled {
        estimate,
        se,
        ci_low,
        ci_high,
        z,
        p: two_sided_p_normal(z)?,
    })
}

/// Fixed-effect inverse-variance pooling.
pub fn fixed(effects: &[Effect]) -> MetaResult<Pooled> {
    validate(effects)?;
    let sum_w: f64 = effects.iter().map(|e| 1.0 / e.v).sum();
    let sum_wy: f64 = effects.iter().map(|e| e.y / e.v).sum();
    pooled_from(sum_wy / sum_w, (1.0 / sum_w).sqrt())
}

/// Cochran's Q, I² and the p-value of Q (fixed-effect centre).
pub fn heterogeneity(effects: &[Effect]) -> MetaResult<Heterogeneity> {
    validate(effects)?;
    let centre = fixed(effects)?.estimate;
    let q: f64 = effects.iter().map(|e| (e.y - centre).powi(2) / e.v).sum();
    let df = effects.len() as f64 - 1.0;
    let i2 = if q > 0.0 && df > 0.0 {
        ((q - df) / q).max(0.0) * 100.0
    } else {
        0.0
    };
    let p_q = if df > 0.0 { chi2_upper_p(q, df)? } else { 1.0 };
    Ok(Heterogeneity { q, df, p_q, i2 })
}

/// DerSimonian-Laird τ² estimator. Returns 0 for a single study.
pub fn dersimonian_laird(effects: &[Effect]) -> MetaResult<f64> {
    validate(effects)?;
    if effects.len() < 2 {
        return Ok(0.0);
    }
    let het = heterogeneity(effects)?;
    let w: Vec<f64> = effects.iter().map(|e| 1.0 / e.v).collect();
    let sum_w: f64 = w.iter().sum();
    let sum_w2: f64 = w.iter().map(|x| x * x).sum();
    let c = sum_w - sum_w2 / sum_w;
    Ok(((het.q - het.df) / c).max(0.0))
}

/// Restricted log-likelihood (up to a constant) of τ² for REML.
fn reml_loglik(effects: &[Effect], tau2: f64) -> f64 {
    let mut sum_w = 0.0;
    let mut sum_wy = 0.0;
    for e in effects {
        let w = 1.0 / (e.v + tau2);
        sum_w += w;
        sum_wy += w * e.y;
    }
    let mu = sum_wy / sum_w;
    let mut ll = -0.5 * sum_w.ln();
    for e in effects {
        let s = e.v + tau2;
        ll -= 0.5 * (s.ln() + (e.y - mu).powi(2) / s);
    }
    ll
}

/// REML τ² estimator: golden-section maximisation on `τ² >= 0`
/// (tolerance `1e-10`, at most 200 iterations).
pub fn reml(effects: &[Effect]) -> MetaResult<f64> {
    validate(effects)?;
    if effects.len() < 2 {
        return Ok(0.0);
    }
    let k = effects.len() as f64;
    let mean_y: f64 = effects.iter().map(|e| e.y).sum::<f64>() / k;
    let var_y: f64 = effects.iter().map(|e| (e.y - mean_y).powi(2)).sum::<f64>() / (k - 1.0);
    let max_v = effects.iter().map(|e| e.v).fold(0.0_f64, f64::max);
    let hi0 = 100.0 * (var_y + max_v);

    let f = |t: f64| reml_loglik(effects, t);
    let ratio = (5.0_f64.sqrt() - 1.0) / 2.0;
    let (mut a, mut b) = (0.0_f64, hi0);
    let mut c = b - ratio * (b - a);
    let mut d = a + ratio * (b - a);
    let mut fc = f(c);
    let mut fd = f(d);
    for _ in 0..200 {
        if (b - a).abs() < 1e-10 {
            break;
        }
        if fc > fd {
            b = d;
            d = c;
            fd = fc;
            c = b - ratio * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + ratio * (b - a);
            fd = f(d);
        }
    }
    let tau2 = (a + b) / 2.0;
    if !tau2.is_finite() {
        return Err(MetaError::Numeric(
            "REML did not produce a finite τ²".into(),
        ));
    }
    Ok(if tau2 < 1e-10 { 0.0 } else { tau2 })
}

/// Random-effects pooling for a given τ², with prediction interval when `k >= 3`.
pub fn random_effects(effects: &[Effect], tau2: f64) -> MetaResult<RandomEffects> {
    validate(effects)?;
    if !(tau2.is_finite() && tau2 >= 0.0) {
        return Err(MetaError::InvalidInput("τ² must be finite and >= 0".into()));
    }
    let w: Vec<f64> = effects.iter().map(|e| 1.0 / (e.v + tau2)).collect();
    let sum_w: f64 = w.iter().sum();
    let sum_wy: f64 = w.iter().zip(effects).map(|(wi, e)| wi * e.y).sum();
    let se = (1.0 / sum_w).sqrt();
    let pooled = pooled_from(sum_wy / sum_w, se)?;
    let k = effects.len();
    let prediction = if k >= 3 {
        let t = t_quantile(0.975, (k - 2) as f64)?;
        let half = t * (tau2 + se * se).sqrt();
        Some((pooled.estimate - half, pooled.estimate + half))
    } else {
        None
    };
    Ok(RandomEffects {
        pooled,
        tau2,
        k,
        prediction,
    })
}

/// Random effects with the DerSimonian-Laird τ².
pub fn random_effects_dl(effects: &[Effect]) -> MetaResult<RandomEffects> {
    let tau2 = dersimonian_laird(effects)?;
    random_effects(effects, tau2)
}

/// Random effects with the REML τ².
pub fn random_effects_reml(effects: &[Effect]) -> MetaResult<RandomEffects> {
    let tau2 = reml(effects)?;
    random_effects(effects, tau2)
}

/// Mantel-Haenszel pooled odds ratio on the log scale (Robins-Breslow-Greenland variance).
/// Input rows are `(a, b, c, d)` per study; the Haldane correction applies per study.
pub fn mantel_haenszel_or(tables: &[(u64, u64, u64, u64)]) -> MetaResult<Pooled> {
    if tables.is_empty() {
        return Err(MetaError::InvalidInput("no 2x2 tables".into()));
    }
    let (mut sr, mut ss) = (0.0_f64, 0.0_f64);
    let (mut spr, mut sps_qr, mut sqs) = (0.0_f64, 0.0_f64, 0.0_f64);
    for &(a, b, c, d) in tables {
        let [a, b, c, d] = haldane(a, b, c, d);
        let n = a + b + c + d;
        let r = a * d / n;
        let s = b * c / n;
        let p = (a + d) / n;
        let q = (b + c) / n;
        sr += r;
        ss += s;
        spr += p * r;
        sps_qr += p * s + q * r;
        sqs += q * s;
    }
    if !(sr > 0.0 && ss > 0.0) {
        return Err(MetaError::InvalidInput(
            "Mantel-Haenszel sums must be positive".into(),
        ));
    }
    let estimate = (sr / ss).ln();
    let var = spr / (2.0 * sr * sr) + sps_qr / (2.0 * sr * ss) + sqs / (2.0 * ss * ss);
    if !(var.is_finite() && var > 0.0) {
        return Err(MetaError::Numeric(
            "Mantel-Haenszel variance invalid".into(),
        ));
    }
    pooled_from(estimate, var.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eff(y: f64, v: f64) -> Effect {
        Effect { y, v }
    }

    #[test]
    fn tau2_is_exactly_zero_for_identical_effects() -> MetaResult<()> {
        // \u{a7}36.4 case 11: no between-study variation.
        let effects = [eff(0.5, 0.04), eff(0.5, 0.04), eff(0.5, 0.04)];
        assert_eq!(dersimonian_laird(&effects)?, 0.0);
        let het = heterogeneity(&effects)?;
        assert!(het.q.abs() < 1e-12, "Q = {}", het.q);
        assert_eq!(het.i2, 0.0);
        let re = random_effects_dl(&effects)?;
        assert_eq!(re.tau2, 0.0);
        assert!((re.pooled.estimate - 0.5).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn pooling_rejects_missing_and_nonpositive_variance() {
        // \u{a7}36.4 case 5 (pooling estimators).
        assert!(fixed(&[eff(f64::NAN, 0.04)]).is_err());
        assert!(fixed(&[eff(0.5, f64::NAN)]).is_err());
        assert!(fixed(&[eff(0.5, 0.0)]).is_err());
        assert!(fixed(&[eff(0.5, -0.1)]).is_err());
        assert!(dersimonian_laird(&[eff(f64::INFINITY, 0.04)]).is_err());
    }

    #[test]
    fn pooling_rejects_overflow_instead_of_returning_infinity() {
        // \u{a7}36.4 case 17: sum overflow must error, never
        // surface an infinite pooled estimate.
        let effects = [eff(1e308, 1e-308), eff(1e308, 1e-308)];
        assert!(fixed(&effects).is_err());
    }

    #[test]
    fn pooling_handles_extreme_but_valid_magnitudes() -> MetaResult<()> {
        // \u{a7}36.4 case 6: huge effects with huge variances stay finite
        // and accurate in relative terms.
        let effects = [eff(1e12, 1e20), eff(1e12, 1e20)];
        let pooled = fixed(&effects)?;
        assert!(pooled.estimate.is_finite());
        assert!((pooled.estimate / 1e12 - 1.0).abs() < 1e-9);
        assert!(pooled.ci_low.is_finite() && pooled.ci_high.is_finite());
        Ok(())
    }
}
