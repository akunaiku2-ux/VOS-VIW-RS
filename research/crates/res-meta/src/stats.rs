//! Descriptive statistics, correlation, chi-square independence and simple
//! regression (spec §9.3, T3-17). All arithmetic in `f64`.

use crate::dist::{chi2_upper_p, t_two_sided_p};
use crate::{MetaError, MetaResult};

fn finite_all(xs: &[f64], name: &str) -> MetaResult<()> {
    if xs.iter().all(|x| x.is_finite()) {
        Ok(())
    } else {
        Err(MetaError::InvalidInput(format!(
            "{name} contains non-finite values"
        )))
    }
}

/// Descriptive summary of one sample.
#[derive(Debug, Clone, PartialEq)]
pub struct Descriptive {
    /// Sample size.
    pub n: usize,
    /// Arithmetic mean.
    pub mean: f64,
    /// Median (type-7 quantile).
    pub median: f64,
    /// First quartile (type 7).
    pub q1: f64,
    /// Third quartile (type 7).
    pub q3: f64,
    /// Interquartile range.
    pub iqr: f64,
    /// Sample standard deviation (n − 1 denominator).
    pub sd_sample: f64,
    /// Minimum.
    pub min: f64,
    /// Maximum.
    pub max: f64,
    /// Bias-corrected sample skewness `G1` (needs `n >= 3`).
    pub skewness: Option<f64>,
}

/// Type-7 (linear interpolation) quantile of a sorted slice.
fn quantile_sorted(sorted: &[f64], p: f64) -> MetaResult<f64> {
    let last = sorted.len().saturating_sub(1);
    let h = last as f64 * p;
    let lo = h.floor() as usize;
    let hi = h.ceil() as usize;
    let (a, b) = match (sorted.get(lo), sorted.get(hi)) {
        (Some(a), Some(b)) => (*a, *b),
        _ => return Err(MetaError::InvalidInput("empty sample".into())),
    };
    Ok(a + (h - lo as f64) * (b - a))
}

/// Descriptive statistics. Requires at least two finite values.
pub fn describe(xs: &[f64]) -> MetaResult<Descriptive> {
    if xs.len() < 2 {
        return Err(MetaError::InvalidInput("describe needs n >= 2".into()));
    }
    finite_all(xs, "sample")?;
    let mut sorted = xs.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = xs.len();
    let nf = n as f64;
    let mean = xs.iter().sum::<f64>() / nf;
    if !mean.is_finite() {
        return Err(MetaError::Numeric(
            "describe: mean overflowed finite inputs".into(),
        ));
    }
    let m2: f64 = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / nf;
    if !m2.is_finite() {
        return Err(MetaError::Numeric(
            "describe: variance overflowed finite inputs".into(),
        ));
    }
    let sd_sample = (m2 * nf / (nf - 1.0)).sqrt();
    let skewness = if n >= 3 && m2 > 0.0 {
        let m3: f64 = xs.iter().map(|x| (x - mean).powi(3)).sum::<f64>() / nf;
        let g1 = m3 / m2.powf(1.5);
        let adjusted = g1 * (nf * (nf - 1.0)).sqrt() / (nf - 2.0);
        // Overflowed third moments read as "not computable", never inf.
        adjusted.is_finite().then_some(adjusted)
    } else {
        None
    };
    let q1 = quantile_sorted(&sorted, 0.25)?;
    let q3 = quantile_sorted(&sorted, 0.75)?;
    Ok(Descriptive {
        n,
        mean,
        median: quantile_sorted(&sorted, 0.5)?,
        q1,
        q3,
        iqr: q3 - q1,
        sd_sample,
        min: sorted.first().copied().unwrap_or(f64::NAN),
        max: sorted.last().copied().unwrap_or(f64::NAN),
        skewness,
    })
}

/// Correlation result with t-test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Correlation {
    /// Correlation coefficient.
    pub r: f64,
    /// t statistic on `n − 2` df.
    pub t: f64,
    /// Degrees of freedom.
    pub df: f64,
    /// Two-sided p-value.
    pub p: f64,
}

fn pearson_raw(x: &[f64], y: &[f64]) -> MetaResult<Correlation> {
    if x.len() != y.len() || x.len() < 3 {
        return Err(MetaError::InvalidInput(
            "correlation needs equal lengths and n >= 3".into(),
        ));
    }
    finite_all(x, "x")?;
    finite_all(y, "y")?;
    let n = x.len() as f64;
    let mx = x.iter().sum::<f64>() / n;
    let my = y.iter().sum::<f64>() / n;
    let sxx: f64 = x.iter().map(|v| (v - mx).powi(2)).sum();
    let syy: f64 = y.iter().map(|v| (v - my).powi(2)).sum();
    let sxy: f64 = x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum();
    if !(sxx.is_finite() && syy.is_finite() && sxy.is_finite()) {
        return Err(MetaError::Numeric(
            "correlation sums overflowed finite inputs".into(),
        ));
    }
    if !(sxx > 0.0 && syy > 0.0) {
        return Err(MetaError::InvalidInput(
            "correlation undefined for constant input".into(),
        ));
    }
    let r = (sxy / (sxx * syy).sqrt()).clamp(-1.0, 1.0);
    let df = n - 2.0;
    let t = if (1.0 - r * r) > 0.0 {
        r * (df / (1.0 - r * r)).sqrt()
    } else {
        f64::INFINITY * r.signum()
    };
    Ok(Correlation {
        r,
        t,
        df,
        p: t_two_sided_p(t, df)?,
    })
}

/// Pearson product-moment correlation with t-test.
pub fn pearson(x: &[f64], y: &[f64]) -> MetaResult<Correlation> {
    pearson_raw(x, y)
}

/// Tie-averaged ranks (1-based).
pub fn average_ranks(xs: &[f64]) -> MetaResult<Vec<f64>> {
    finite_all(xs, "ranks input")?;
    let mut order: Vec<usize> = (0..xs.len()).collect();
    order.sort_by(|&i, &j| xs[i].total_cmp(&xs[j]));
    let mut ranks = vec![0.0; xs.len()];
    let mut start = 0;
    while start < order.len() {
        let mut end = start + 1;
        while end < order.len() && xs[order[end]] == xs[order[start]] {
            end += 1;
        }
        // Positions start..end share the average of ranks start+1..=end.
        let avg = (start + 1 + end) as f64 / 2.0;
        for &idx in &order[start..end] {
            if let Some(slot) = ranks.get_mut(idx) {
                *slot = avg;
            }
        }
        start = end;
    }
    Ok(ranks)
}

/// Spearman rank correlation (Pearson on tie-averaged ranks), t-test approximation for p.
pub fn spearman(x: &[f64], y: &[f64]) -> MetaResult<Correlation> {
    let rx = average_ranks(x)?;
    let ry = average_ranks(y)?;
    pearson_raw(&rx, &ry)
}

/// Chi-square test of independence for an R × C contingency table.
#[derive(Debug, Clone, PartialEq)]
pub struct ChiSquare {
    /// Pearson chi-square statistic.
    pub chi2: f64,
    /// Degrees of freedom `(R − 1)(C − 1)`.
    pub df: f64,
    /// Upper-tail p-value.
    pub p: f64,
    /// Cramér's V.
    pub cramers_v: f64,
    /// Smallest expected cell count.
    pub min_expected: f64,
    /// Number of cells with expected count below 5.
    pub cells_below_5: usize,
    /// Human-readable warnings (empty when all expected counts are at least 5).
    pub warnings: Vec<String>,
}

/// Chi-square test of independence on observed counts.
pub fn chi_square_independence(table: &[Vec<f64>]) -> MetaResult<ChiSquare> {
    let rows = table.len();
    let cols = table.first().map(Vec::len).unwrap_or(0);
    if rows < 2 || cols < 2 || table.iter().any(|r| r.len() != cols) {
        return Err(MetaError::InvalidInput(
            "table needs at least 2×2 and equal row lengths".into(),
        ));
    }
    if table.iter().flatten().any(|v| !v.is_finite() || *v < 0.0) {
        return Err(MetaError::InvalidInput(
            "counts must be finite and non-negative".into(),
        ));
    }
    let row_sums: Vec<f64> = table.iter().map(|r| r.iter().sum::<f64>()).collect();
    let col_sums: Vec<f64> = (0..cols)
        .map(|j| table.iter().map(|r| r[j]).sum::<f64>())
        .collect();
    let total: f64 = row_sums.iter().sum();
    if !total.is_finite() || row_sums.iter().chain(&col_sums).any(|s| !s.is_finite()) {
        return Err(MetaError::Numeric(
            "chi-square count sums overflowed finite inputs".into(),
        ));
    }
    if total <= 0.0 || row_sums.iter().chain(&col_sums).any(|s| *s <= 0.0) {
        return Err(MetaError::InvalidInput(
            "every row and column needs a positive total".into(),
        ));
    }
    let mut chi2 = 0.0;
    let mut min_expected = f64::INFINITY;
    let mut cells_below_5 = 0usize;
    for (i, row) in table.iter().enumerate() {
        for (j, observed) in row.iter().enumerate() {
            let expected = row_sums[i] * col_sums[j] / total;
            chi2 += (observed - expected).powi(2) / expected;
            min_expected = min_expected.min(expected);
            if expected < 5.0 {
                cells_below_5 += 1;
            }
        }
    }
    let df = ((rows - 1) * (cols - 1)) as f64;
    let k = rows.min(cols) as f64 - 1.0;
    let warnings = if cells_below_5 > 0 {
        vec![format!(
            "{cells_below_5} cell(s) have expected count below 5; chi-square approximation may be unreliable"
        )]
    } else {
        Vec::new()
    };
    Ok(ChiSquare {
        chi2,
        df,
        p: chi2_upper_p(chi2, df)?,
        cramers_v: (chi2 / (total * k)).sqrt(),
        min_expected,
        cells_below_5,
        warnings,
    })
}

/// Simple linear regression `y = intercept + slope · x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Regression {
    /// Slope.
    pub slope: f64,
    /// Intercept.
    pub intercept: f64,
    /// Coefficient of determination.
    pub r2: f64,
    /// Standard error of the slope.
    pub se_slope: f64,
    /// t statistic of the slope.
    pub t_slope: f64,
    /// Two-sided p-value of the slope.
    pub p_slope: f64,
    /// Sample size.
    pub n: usize,
}

/// Ordinary least squares with slope inference (needs `n >= 3` and varying `x`).
pub fn linear_regression(x: &[f64], y: &[f64]) -> MetaResult<Regression> {
    if x.len() != y.len() || x.len() < 3 {
        return Err(MetaError::InvalidInput(
            "regression needs equal lengths and n >= 3".into(),
        ));
    }
    finite_all(x, "x")?;
    finite_all(y, "y")?;
    let n = x.len();
    let nf = n as f64;
    let mx = x.iter().sum::<f64>() / nf;
    let my = y.iter().sum::<f64>() / nf;
    let sxx: f64 = x.iter().map(|v| (v - mx).powi(2)).sum();
    let syy: f64 = y.iter().map(|v| (v - my).powi(2)).sum();
    let sxy: f64 = x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum();
    if !(sxx.is_finite() && syy.is_finite() && sxy.is_finite()) {
        return Err(MetaError::Numeric(
            "regression sums overflowed finite inputs".into(),
        ));
    }
    if !(sxx > 0.0 && syy > 0.0) {
        return Err(MetaError::InvalidInput(
            "regression undefined for constant input".into(),
        ));
    }
    let slope = sxy / sxx;
    let intercept = my - slope * mx;
    let rss_raw = syy - slope * sxy;
    if !rss_raw.is_finite() {
        return Err(MetaError::Numeric(
            "regression residual sum overflowed".into(),
        ));
    }
    let rss = rss_raw.max(0.0);
    let r2 = 1.0 - rss / syy;
    let df = nf - 2.0;
    let se_slope = (rss / df / sxx).sqrt();
    let t_slope = if se_slope > 0.0 {
        slope / se_slope
    } else if slope == 0.0 {
        0.0
    } else {
        f64::INFINITY * slope.signum()
    };
    Ok(Regression {
        slope,
        intercept,
        r2,
        se_slope,
        t_slope,
        p_slope: t_two_sided_p(t_slope, df)?,
        n,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptive_matches_hand_values() -> MetaResult<()> {
        let d = describe(&[1.0, 2.0, 3.0, 4.0, 5.0])?;
        assert!((d.mean - 3.0).abs() < 1e-12);
        assert!((d.median - 3.0).abs() < 1e-12);
        assert!((d.q1 - 2.0).abs() < 1e-12);
        assert!((d.q3 - 4.0).abs() < 1e-12);
        assert!((d.sd_sample - 2.5f64.sqrt()).abs() < 1e-12);
        assert!(d.skewness.is_some_and(|g| g.abs() < 1e-12));
        Ok(())
    }

    #[test]
    fn ties_receive_average_rank() -> MetaResult<()> {
        assert_eq!(
            average_ranks(&[1.0, 2.0, 2.0, 3.0])?,
            vec![1.0, 2.5, 2.5, 4.0]
        );
        Ok(())
    }

    #[test]
    fn perfect_monotone_gives_unit_correlation() -> MetaResult<()> {
        let x = [1.0, 2.0, 3.0, 4.0];
        let y = [2.0, 4.0, 6.0, 8.0];
        assert!((pearson(&x, &y)?.r - 1.0).abs() < 1e-12);
        let s = spearman(&x, &[1.0, 4.0, 9.0, 16.0])?;
        assert!((s.r - 1.0).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn independent_table_has_zero_chi_square() -> MetaResult<()> {
        let r = chi_square_independence(&[vec![10.0, 10.0], vec![10.0, 10.0]])?;
        assert!(r.chi2.abs() < 1e-12);
        assert!((r.p - 1.0).abs() < 1e-9);
        assert!(r.warnings.is_empty());
        Ok(())
    }

    #[test]
    fn small_expected_counts_are_flagged() -> MetaResult<()> {
        let r = chi_square_independence(&[vec![1.0, 2.0], vec![3.0, 1.0]])?;
        assert!(r.cells_below_5 > 0);
        assert!(!r.warnings.is_empty());
        Ok(())
    }

    #[test]
    fn regression_recovers_exact_line() -> MetaResult<()> {
        let r = linear_regression(&[1.0, 2.0, 3.0, 4.0], &[3.0, 5.0, 7.0, 9.0])?;
        assert!((r.slope - 2.0).abs() < 1e-12);
        assert!((r.intercept - 1.0).abs() < 1e-12);
        assert!((r.r2 - 1.0).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn zero_variance_sample_has_zero_spread_and_no_skewness() -> MetaResult<()> {
        // §36.4 case 3: constant sample.
        let d = describe(&[7.0, 7.0, 7.0, 7.0])?;
        assert_eq!(d.mean, 7.0);
        assert_eq!(d.sd_sample, 0.0);
        assert_eq!(d.min, 7.0);
        assert_eq!(d.max, 7.0);
        assert_eq!(d.iqr, 0.0);
        assert_eq!(d.skewness, None, "skewness undefined at zero variance");
        Ok(())
    }

    #[test]
    fn describe_rejects_overflow_instead_of_returning_infinity() {
        // Bagian 28 (audit): finite inputs whose sum/squares overflow f64
        // must error numerically, never surface inf/NaN statistics.
        assert!(matches!(
            describe(&[1e308, 1e308]),
            Err(MetaError::Numeric(_))
        ));
        assert!(matches!(
            describe(&[1e308, -1e308, 1e308]),
            Err(MetaError::Numeric(_))
        ));
    }

    #[test]
    fn correlation_and_regression_reject_overflow() {
        let big = [1e308, 1e308, -1e308, -1e308];
        let alt = [1e308, -1e308, 1e308, -1e308];
        assert!(matches!(pearson(&big, &alt), Err(MetaError::Numeric(_))));
        assert!(matches!(
            linear_regression(&big, &alt),
            Err(MetaError::Numeric(_))
        ));
    }

    #[test]
    fn chi_square_rejects_overflowing_counts() {
        let table = vec![vec![1e308, 1.0], vec![1.0, 1e308]];
        assert!(matches!(
            chi_square_independence(&table),
            Err(MetaError::Numeric(_))
        ));
    }

    #[test]
    fn describe_rejects_missing_values() {
        // §36.4 case 5 (descriptive estimator): NaN is missing, not data.
        assert!(describe(&[1.0, f64::NAN, 3.0]).is_err());
        assert!(describe(&[1.0, f64::INFINITY]).is_err());
    }
}
