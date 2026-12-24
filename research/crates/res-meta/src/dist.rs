//! Distribution helpers backed by `statrs` (f64 throughout).

use crate::{MetaError, MetaResult};
use statrs::distribution::{ChiSquared, ContinuousCDF, Normal, StudentsT};

fn numeric<E: std::fmt::Debug>(err: E) -> MetaError {
    MetaError::Numeric(format!("{err:?}"))
}

/// Standard normal CDF.
pub fn norm_cdf(x: f64) -> MetaResult<f64> {
    Ok(Normal::new(0.0, 1.0).map_err(numeric)?.cdf(x))
}

/// Two-sided p-value of a standard normal statistic.
pub fn two_sided_p_normal(z: f64) -> MetaResult<f64> {
    if z.is_nan() {
        return Err(MetaError::Numeric("z statistic is NaN".into()));
    }
    Ok((2.0 * norm_cdf(-z.abs())?).min(1.0))
}

/// Two-sided p-value of a Student's t statistic with `df` degrees of freedom.
/// An infinite statistic gives p = 0.
pub fn t_two_sided_p(t: f64, df: f64) -> MetaResult<f64> {
    if t.is_nan() {
        return Err(MetaError::Numeric("t statistic is NaN".into()));
    }
    if t.is_infinite() {
        return Ok(0.0);
    }
    let dist = StudentsT::new(0.0, 1.0, df).map_err(numeric)?;
    Ok((2.0 * dist.cdf(-t.abs())).min(1.0))
}

/// Quantile of Student's t distribution.
pub fn t_quantile(p: f64, df: f64) -> MetaResult<f64> {
    if !(0.0..=1.0).contains(&p) {
        return Err(MetaError::InvalidInput("probability outside 0..=1".into()));
    }
    Ok(StudentsT::new(0.0, 1.0, df)
        .map_err(numeric)?
        .inverse_cdf(p))
}

/// Upper-tail probability of a chi-square statistic.
pub fn chi2_upper_p(x: f64, df: f64) -> MetaResult<f64> {
    if x.is_nan() {
        return Err(MetaError::Numeric("chi-square statistic is NaN".into()));
    }
    if x <= 0.0 {
        return Ok(1.0);
    }
    if x.is_infinite() {
        return Ok(0.0);
    }
    Ok((1.0 - ChiSquared::new(df).map_err(numeric)?.cdf(x)).clamp(0.0, 1.0))
}
