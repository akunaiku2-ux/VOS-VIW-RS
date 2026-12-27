//! Small deterministic statistics used by the chart geoms: summaries,
//! correlations with p-values (via `statrs` Student-t, mirroring
//! `res-meta`), Gaussian KDE, OLS and a local-linear loess.

use statrs::distribution::{ContinuousCDF, StudentsT};

/// Arithmetic mean (0.0 for empty input).
pub fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        0.0
    } else {
        xs.iter().sum::<f64>() / xs.len() as f64
    }
}

/// Sample standard deviation (0.0 for fewer than two values).
pub fn sd(xs: &[f64]) -> f64 {
    if xs.len() < 2 {
        return 0.0;
    }
    let m = mean(xs);
    let var = xs.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (xs.len() - 1) as f64;
    var.sqrt()
}

/// Quantile of a sorted slice with linear interpolation (`q` in [0, 1]).
pub fn quantile_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(sorted.len() - 1);
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

/// Sorted copy of the input.
pub fn sorted(xs: &[f64]) -> Vec<f64> {
    let mut out = xs.to_vec();
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Tukey boxplot summary with 1.5*IQR whiskers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxStats {
    pub whisker_lo: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub whisker_hi: f64,
}

/// Boxplot statistics, or `None` for empty input.
pub fn box_stats(xs: &[f64]) -> Option<BoxStats> {
    if xs.is_empty() {
        return None;
    }
    let s = sorted(xs);
    let q1 = quantile_sorted(&s, 0.25);
    let median = quantile_sorted(&s, 0.5);
    let q3 = quantile_sorted(&s, 0.75);
    let iqr = q3 - q1;
    let lo_fence = q1 - 1.5 * iqr;
    let hi_fence = q3 + 1.5 * iqr;
    let whisker_lo = s.iter().copied().find(|v| *v >= lo_fence).unwrap_or(s[0]);
    let whisker_hi = s
        .iter()
        .copied()
        .rev()
        .find(|v| *v <= hi_fence)
        .unwrap_or(s[s.len() - 1]);
    Some(BoxStats {
        whisker_lo,
        q1,
        median,
        q3,
        whisker_hi,
    })
}

/// Pearson product-moment correlation (`None` for constant series).
pub fn pearson(xs: &[f64], ys: &[f64]) -> Option<f64> {
    let n = xs.len().min(ys.len());
    if n < 2 {
        return None;
    }
    let mx = mean(&xs[..n]);
    let my = mean(&ys[..n]);
    let mut sxy = 0.0;
    let mut sxx = 0.0;
    let mut syy = 0.0;
    for i in 0..n {
        let dx = xs[i] - mx;
        let dy = ys[i] - my;
        sxy += dx * dy;
        sxx += dx * dx;
        syy += dy * dy;
    }
    if sxx <= 0.0 || syy <= 0.0 {
        return None;
    }
    Some((sxy / (sxx * syy).sqrt()).clamp(-1.0, 1.0))
}

/// Average ranks (1-based; ties share the mean rank).
pub fn ranks(xs: &[f64]) -> Vec<f64> {
    let n = xs.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        xs[a]
            .partial_cmp(&xs[b])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out = vec![0.0; n];
    let mut i = 0;
    while i < n {
        let mut j = i;
        while j + 1 < n && xs[order[j + 1]] == xs[order[i]] {
            j += 1;
        }
        let avg = (i + j) as f64 / 2.0 + 1.0;
        for k in i..=j {
            out[order[k]] = avg;
        }
        i = j + 1;
    }
    out
}

/// Spearman rank correlation.
pub fn spearman(xs: &[f64], ys: &[f64]) -> Option<f64> {
    let n = xs.len().min(ys.len());
    if n < 3 {
        return None;
    }
    pearson(&ranks(&xs[..n]), &ranks(&ys[..n]))
}

/// Two-sided p-value for a correlation coefficient via Student-t
/// (`t = r*sqrt((n-2)/(1-r^2))`, df = n-2). Returns 1.0 when undefined.
pub fn p_from_r(r: f64, n: usize) -> f64 {
    if n < 3 || !r.is_finite() {
        return 1.0;
    }
    if r.abs() >= 1.0 {
        return 0.0;
    }
    let df = (n - 2) as f64;
    let t = r * ((df) / (1.0 - r * r)).sqrt();
    match StudentsT::new(0.0, 1.0, df) {
        Ok(dist) => (2.0 * dist.cdf(-t.abs())).clamp(0.0, 1.0),
        Err(_) => 1.0,
    }
}

/// Significance stars for a p-value (`***` < 0.001, `**` < 0.01, `*` < 0.05).
pub fn stars(p: f64) -> &'static str {
    if p < 0.001 {
        "***"
    } else if p < 0.01 {
        "**"
    } else if p < 0.05 {
        "*"
    } else {
        ""
    }
}

/// Two-sided 95% Student-t critical value for `df` degrees of freedom
/// (falls back to the normal 1.96 for degenerate input).
pub fn t_crit_975(df: f64) -> f64 {
    if df <= 0.0 || !df.is_finite() {
        return 1.96;
    }
    match StudentsT::new(0.0, 1.0, df) {
        Ok(dist) => {
            let v = dist.inverse_cdf(0.975);
            if v.is_finite() && v > 0.0 { v } else { 1.96 }
        }
        Err(_) => 1.96,
    }
}

/// Inverse standard-normal CDF (Acklam's rational approximation),
/// used for normal Q-Q plots.
#[allow(clippy::excessive_precision)]
pub fn norm_ppf(p: f64) -> f64 {
    if p <= 0.0 || p >= 1.0 || p.is_nan() {
        return 0.0;
    }
    const A: [f64; 6] = [
        -3.969683028665376e01,
        2.209460984245205e02,
        -2.759285984469534e02,
        1.383577518672690e02,
        -3.066479806614716e01,
        2.506628277459239e00,
    ];
    const B: [f64; 5] = [
        -5.447609879822406e01,
        1.615858368580409e02,
        -1.556989798598866e02,
        6.680131188771972e01,
        -1.328068155288572e01,
    ];
    const C: [f64; 6] = [
        -7.784894002430293e-03,
        -3.223964580411365e-01,
        -2.400758277161838e00,
        -2.549732539343734e00,
        4.374664141464968e00,
        2.938163982698783e00,
    ];
    const D: [f64; 4] = [
        7.784695709041462e-03,
        3.224671290700398e-01,
        2.445134137142996e00,
        3.754408661907416e00,
    ];
    let p_low = 0.02425;
    let p_high = 1.0 - p_low;
    if p < p_low {
        let q = (-2.0 * p.ln()).sqrt();
        return (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0);
    }
    if p > p_high {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        return -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0);
    }
    let q = p - 0.5;
    let r = q * q;
    (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
        / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
}

/// Silverman bandwidth for Gaussian KDE.
pub fn kde_bandwidth(xs: &[f64]) -> f64 {
    let n = xs.len();
    if n < 2 {
        return 1.0;
    }
    let s = sorted(xs);
    let sd = sd(xs);
    let iqr = quantile_sorted(&s, 0.75) - quantile_sorted(&s, 0.25);
    let mut bw = 0.9 * sd.min(iqr / 1.34) * (n as f64).powf(-0.2);
    if !bw.is_finite() || bw <= 0.0 {
        bw = 0.9 * sd * (n as f64).powf(-0.2);
    }
    if !bw.is_finite() || bw <= 0.0 {
        bw = 1.0;
    }
    bw
}

/// Evaluate a Gaussian KDE at the given points.
pub fn kde_eval(xs: &[f64], at: &[f64], bw: f64) -> Vec<f64> {
    let n = xs.len() as f64;
    if n == 0.0 || bw <= 0.0 || bw.is_nan() {
        return vec![0.0; at.len()];
    }
    let scale = 1.0 / (n * bw * (2.0 * std::f64::consts::PI).sqrt());
    at.iter()
        .map(|&x0| {
            let mut acc = 0.0;
            for &x in xs {
                let z = (x0 - x) / bw;
                acc += (-0.5 * z * z).exp();
            }
            acc * scale
        })
        .collect()
}

/// Least-squares line fit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ols {
    pub slope: f64,
    pub intercept: f64,
    /// Residual standard deviation (denominator n-2).
    pub resid_sd: f64,
    pub x_mean: f64,
    pub sxx: f64,
    pub n: usize,
}

/// Ordinary least squares over paired samples.
pub fn ols(xs: &[f64], ys: &[f64]) -> Option<Ols> {
    let n = xs.len().min(ys.len());
    if n < 3 {
        return None;
    }
    let mx = mean(&xs[..n]);
    let my = mean(&ys[..n]);
    let mut sxy = 0.0;
    let mut sxx = 0.0;
    for i in 0..n {
        sxy += (xs[i] - mx) * (ys[i] - my);
        sxx += (xs[i] - mx) * (xs[i] - mx);
    }
    if sxx <= 0.0 {
        return None;
    }
    let slope = sxy / sxx;
    let intercept = my - slope * mx;
    let mut sse = 0.0;
    for i in 0..n {
        let e = ys[i] - (intercept + slope * xs[i]);
        sse += e * e;
    }
    let resid_sd = (sse / (n - 2) as f64).sqrt();
    Some(Ols {
        slope,
        intercept,
        resid_sd,
        x_mean: mx,
        sxx,
        n,
    })
}

impl Ols {
    /// Fitted value at `x`.
    pub fn predict(&self, x: f64) -> f64 {
        self.intercept + self.slope * x
    }

    /// 95% confidence band half-width for the mean response at `x`.
    pub fn ci_half_width(&self, x: f64) -> f64 {
        if self.n < 3 || self.sxx <= 0.0 {
            return 0.0;
        }
        let se = self.resid_sd
            * (1.0 / self.n as f64 + (x - self.x_mean) * (x - self.x_mean) / self.sxx).sqrt();
        t_crit_975((self.n - 2) as f64) * se
    }
}

/// Local-linear loess (tricube weights) evaluated at `grid`.
/// `span` is the fraction of points in each local window.
pub fn loess(xs: &[f64], ys: &[f64], span: f64, grid: &[f64]) -> Vec<f64> {
    let n = xs.len().min(ys.len());
    if n == 0 {
        return vec![0.0; grid.len()];
    }
    let k = ((span.clamp(0.05, 1.0) * n as f64).ceil() as usize).clamp(2, n);
    let mut out = Vec::with_capacity(grid.len());
    for &x0 in grid {
        // Bandwidth: distance to the k-th nearest neighbour.
        let mut dists: Vec<f64> = xs[..n].iter().map(|x| (x - x0).abs()).collect();
        dists.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let h = dists[k - 1].max(f64::MIN_POSITIVE);
        let mut sw = 0.0;
        let mut swx = 0.0;
        let mut swy = 0.0;
        let mut swxx = 0.0;
        let mut swxy = 0.0;
        for i in 0..n {
            let u = (xs[i] - x0) / h;
            if u.abs() >= 1.0 {
                continue;
            }
            let w = (1.0 - u.abs().powi(3)).powi(3);
            let dx = xs[i] - x0;
            sw += w;
            swx += w * dx;
            swy += w * ys[i];
            swxx += w * dx * dx;
            swxy += w * dx * ys[i];
        }
        let pred = if sw <= 0.0 {
            mean(&ys[..n])
        } else {
            let denom = sw * swxx - swx * swx;
            if denom.abs() <= f64::MIN_POSITIVE {
                swy / sw
            } else {
                (swy * swxx - swx * swxy) / denom
            }
        };
        out.push(pred);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_stats_known_values() {
        let xs = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let b = box_stats(&xs).expect("box");
        assert_eq!(b.median, 4.5);
        assert_eq!(b.q1, 2.75);
        assert_eq!(b.q3, 6.25);
        assert_eq!(b.whisker_lo, 1.0);
        assert_eq!(b.whisker_hi, 8.0);
    }

    #[test]
    fn pearson_perfect_and_pvalues() {
        let xs = [1.0, 2.0, 3.0, 4.0, 5.0];
        let ys = [2.0, 4.0, 6.0, 8.0, 10.0];
        let r = pearson(&xs, &ys).expect("r");
        assert!((r - 1.0).abs() < 1e-12);
        assert_eq!(p_from_r(r, 5), 0.0);
        // Uncorrelated alternating series: r ~ 0 -> p ~ 1.
        let alt = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
        let xs2 = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let r2 = pearson(&xs2, &alt).expect("r2");
        assert!(r2.abs() < 1e-9, "r2={r2}");
        assert!(p_from_r(r2, 6) > 0.9);
    }

    #[test]
    fn spearman_matches_pearson_on_monotone() {
        let xs = [1.0, 2.0, 3.0, 10.0, 20.0];
        let ys = [5.0, 6.0, 7.0, 8.0, 9.0];
        let r = spearman(&xs, &ys).expect("spearman");
        assert!((r - 1.0).abs() < 1e-12);
        assert_eq!(ranks(&[10.0, 10.0, 30.0]), [1.5, 1.5, 3.0]);
    }

    #[test]
    fn ols_recovers_line_and_band() {
        let xs: Vec<f64> = (0..10).map(|i| i as f64).collect();
        let ys: Vec<f64> = xs.iter().map(|x| 2.0 * x + 1.0).collect();
        let fit = ols(&xs, &ys).expect("ols");
        assert!((fit.slope - 2.0).abs() < 1e-12);
        assert!((fit.intercept - 1.0).abs() < 1e-12);
        assert!(fit.resid_sd < 1e-9);
        assert!(fit.ci_half_width(5.0) < 1e-9);
    }

    #[test]
    fn kde_peaks_near_mode() {
        let xs = [0.0, 0.1, -0.1, 0.2, -0.2, 0.05, -0.05, 10.0];
        let bw = kde_bandwidth(&xs);
        let grid = [-1.0, 0.0, 1.0, 10.0];
        let dens = kde_eval(&xs, &grid, bw);
        assert!(dens[1] > dens[0] && dens[1] > dens[2], "{dens:?}");
        assert!(dens.iter().all(|d| *d >= 0.0));
    }

    #[test]
    fn loess_follows_line() {
        let xs: Vec<f64> = (0..20).map(|i| i as f64).collect();
        let ys: Vec<f64> = xs.iter().map(|x| 3.0 - x).collect();
        let grid = [0.0, 10.0, 19.0];
        let fit = loess(&xs, &ys, 0.5, &grid);
        assert!((fit[0] - 3.0).abs() < 0.6, "{fit:?}");
        assert!((fit[2] - (3.0 - 19.0)).abs() < 0.6, "{fit:?}");
    }

    #[test]
    fn norm_ppf_known_points() {
        assert!(norm_ppf(0.5).abs() < 1e-9);
        assert!((norm_ppf(0.975) - 1.96).abs() < 0.01);
        assert!((norm_ppf(0.025) + 1.96).abs() < 0.01);
    }

    #[test]
    fn t_crit_decreases_with_df() {
        assert!(t_crit_975(5.0) > t_crit_975(30.0));
        assert!(t_crit_975(30.0) > 2.0 && t_crit_975(30.0) < 2.1);
        assert_eq!(t_crit_975(0.0), 1.96);
    }
}
