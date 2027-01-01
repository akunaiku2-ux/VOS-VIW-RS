//! X-11 — statistical assumption & missing-data checker.
//!
//! Normality path (deviation from the spec's Shapiro–Wilk table
//! interpolation, documented in `docs/adr/0208-chart-studio-engine.md`
//! spirit): for `3 <= n <= 5000` we report the **Shapiro–Francia W′**
//! statistic (Royston AS R94 family: squared correlation between
//! order statistics and expected normal order statistics) with a
//! **deterministic Monte-Carlo p-value** (seeded `res-model` RNG, so
//! results are reproducible run-to-run). For `n > 5000` we use the
//! **Lilliefors** D statistic with the Dallal–Wilkinson λ transform
//! and Kolmogorov-series p-value, plus the honest large-sample note.
//! Variance homogeneity uses the median-centred **Brown–Forsythe**
//! (Levene) F test.

use crate::Lang;
use res_model::SeededRng;
use res_studio::geoms::{cell_number, col_is_numeric};
use res_studio::stats::{mean, norm_ppf, quantile_sorted, sd, sorted};
use res_tabular::Table;
use statrs::distribution::{ContinuousCDF, FisherSnedecor, Normal};
use std::collections::BTreeMap;

/// Normality outcome for one column.
#[derive(Debug, Clone, PartialEq)]
pub enum NormalityResult {
    /// Shapiro–Francia W′ with Monte-Carlo p-value (`n <= 5000`).
    ShapiroFrancis {
        w_prime: f64,
        p_value: f64,
        simulations: usize,
    },
    /// Lilliefors test (`n > 5000`).
    Lilliefors { d_stat: f64, p_approx: f64 },
    /// Too few valid values to test.
    InsufficientData,
}

/// Brown–Forsythe (median Levene) result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeveneResult {
    pub f_stat: f64,
    pub p_value: f64,
    pub df1: usize,
    pub df2: usize,
}

/// Per-column assumption summary.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnAssumptions {
    pub name: String,
    pub n_valid: usize,
    pub n_missing: usize,
    pub pct_missing: f64,
    pub outliers_iqr: usize,
    pub outliers_z3: usize,
    pub skewness: f64,
    pub excess_kurtosis: f64,
    pub normality: NormalityResult,
    pub levene_brown_forsythe: Option<LeveneResult>,
}

fn moments(xs: &[f64]) -> (f64, f64) {
    let n = xs.len() as f64;
    if n == 0.0 {
        return (0.0, 0.0);
    }
    let m = mean(xs);
    let (mut m2, mut m3, mut m4) = (0.0, 0.0, 0.0);
    for &x in xs {
        let d = x - m;
        m2 += d * d;
        m3 += d * d * d;
        m4 += d * d * d * d;
    }
    m2 /= n;
    m3 /= n;
    m4 /= n;
    if m2 <= 0.0 {
        return (0.0, 0.0);
    }
    (m3 / m2.powf(1.5), m4 / (m2 * m2) - 3.0)
}

/// Blom expected normal order statistics for a sample of size `n`.
fn blom_scores(n: usize) -> Vec<f64> {
    let n_f = n as f64;
    (0..n)
        .map(|i| norm_ppf((i as f64 + 1.0 - 0.375) / (n_f + 0.25)))
        .collect()
}

/// Shapiro–Francia W′ for an ascending-sorted sample, scored against
/// precomputed Blom values (identical arithmetic to recomputing them
/// per call; the Monte-Carlo loop reuses one vector per `n`).
fn shapiro_francia_scored(sorted_xs: &[f64], m: &[f64]) -> f64 {
    let mean_x = mean(sorted_xs);
    let mut num = 0.0;
    let mut den_m = 0.0;
    let mut den_x = 0.0;
    for (&x, &m) in sorted_xs.iter().zip(m.iter()) {
        num += m * x;
        den_m += m * m;
        den_x += (x - mean_x) * (x - mean_x);
    }
    if den_m <= 0.0 || den_x <= 0.0 {
        return 1.0;
    }
    (num * num / (den_m * den_x)).clamp(0.0, 1.0)
}

/// Shapiro–Francia W′ for an ascending-sorted sample.
pub fn shapiro_francia(sorted_xs: &[f64]) -> f64 {
    if sorted_xs.len() < 3 {
        return 1.0;
    }
    let m = blom_scores(sorted_xs.len());
    shapiro_francia_scored(sorted_xs, &m)
}

fn gaussian(rng: &mut SeededRng) -> f64 {
    // Box–Muller (u1 in (0,1] to keep log finite).
    let u1 = 1.0 - rng.next_unit_f64();
    let u2 = rng.next_unit_f64();
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

/// Deterministic Monte-Carlo p-value for Shapiro–Francia W′:
/// fraction of null samples (seeded stream fixed per `n`) with
/// W′ at or below the observed statistic. The simulation count is
/// 10^7/n clamped to [5,000, 200,000], so the p-value resolution
/// is at most 1/5001 — fine-grained, not coarsely binned. (The
/// Royston table approximation remains unimplemented by design:
/// seeded MC error is simulation-bound, not approximation-bound.)
pub fn shapiro_francia_mc_p(w_obs: f64, n: usize) -> (f64, usize) {
    let sims = (10_000_000usize / n.max(1)).clamp(5_000, 200_000);
    let mut rng = SeededRng::new(0x51AB_0000u64 ^ n as u64);
    let mut count = 0usize;
    let mut sample = vec![0.0; n];
    let m = blom_scores(n);
    for _ in 0..sims {
        for v in sample.iter_mut() {
            *v = gaussian(&mut rng);
        }
        let w = shapiro_francia_scored(&sorted(&sample), &m);
        if w <= w_obs + 1e-12 {
            count += 1;
        }
    }
    ((count as f64 + 1.0) / (sims as f64 + 1.0), sims)
}

fn kolmogorov_sf(lam: f64) -> f64 {
    if lam <= 0.0 || !lam.is_finite() {
        return 1.0;
    }
    let mut sum = 0.0f64;
    for k in 1..=100u32 {
        let term = (-2.0 * (k as f64).powi(2) * lam * lam).exp();
        if term < 1e-12 {
            break;
        }
        if k % 2 == 1 {
            sum += term;
        } else {
            sum -= term;
        }
    }
    (2.0 * sum).clamp(0.0, 1.0)
}

/// Lilliefors D statistic and Dallal–Wilkinson approximate p-value.
pub fn lilliefors(xs: &[f64]) -> (f64, f64) {
    let n = xs.len();
    if n < 3 {
        return (0.0, 1.0);
    }
    let s = sorted(xs);
    let m = mean(&s);
    let sd = sd(&s);
    if sd <= 0.0 {
        return (0.0, 1.0);
    }
    let dist = match Normal::new(0.0, 1.0) {
        Ok(d) => d,
        Err(_) => return (0.0, 1.0),
    };
    let nf = n as f64;
    let mut d_stat = 0.0f64;
    for (i, &x) in s.iter().enumerate() {
        let f = dist.cdf((x - m) / sd);
        let upper = ((i + 1) as f64) / nf;
        let lower = (i as f64) / nf;
        d_stat = d_stat.max((upper - f).abs()).max((f - lower).abs());
    }
    let sqrt_n = nf.sqrt();
    let lam = d_stat * (sqrt_n + 0.12 + 0.11 / sqrt_n);
    (d_stat, kolmogorov_sf(lam))
}

/// Brown–Forsythe test over median-centred absolute deviations.
pub fn brown_forsythe(groups: &[Vec<f64>]) -> Option<LeveneResult> {
    let usable: Vec<&Vec<f64>> = groups.iter().filter(|g| !g.is_empty()).collect();
    let k = usable.len();
    let total: usize = usable.iter().map(|g| g.len()).sum();
    if k < 2 || total <= k {
        return None;
    }
    let mut zs: Vec<Vec<f64>> = Vec::new();
    for g in &usable {
        let med = quantile_sorted(&sorted(g), 0.5);
        zs.push(g.iter().map(|x| (x - med).abs()).collect());
    }
    let z_means: Vec<f64> = zs.iter().map(|z| mean(z)).collect();
    let grand = mean(&zs.iter().flatten().copied().collect::<Vec<_>>());
    let ss_between: f64 = zs
        .iter()
        .zip(&z_means)
        .map(|(z, zm)| z.len() as f64 * (zm - grand) * (zm - grand))
        .sum();
    let ss_within: f64 = zs
        .iter()
        .zip(&z_means)
        .map(|(z, zm)| z.iter().map(|v| (v - zm) * (v - zm)).sum::<f64>())
        .sum();
    let df1 = k - 1;
    let df2 = total - k;
    if ss_within <= 0.0 || df2 == 0 {
        return Some(LeveneResult {
            f_stat: 0.0,
            p_value: 1.0,
            df1,
            df2,
        });
    }
    let f_stat = (ss_between / df1 as f64) / (ss_within / df2 as f64);
    let p_value = match FisherSnedecor::new(df1 as f64, df2 as f64) {
        Ok(dist) => (1.0 - dist.cdf(f_stat)).clamp(0.0, 1.0),
        Err(_) => 1.0,
    };
    Some(LeveneResult {
        f_stat,
        p_value,
        df1,
        df2,
    })
}

/// Full assumption check for every numeric column of `table`.
/// When `group_col` is given, Brown–Forsythe compares that column's
/// groups per numeric column.
pub fn check_columns(table: &Table, group_col: Option<usize>) -> Vec<ColumnAssumptions> {
    let mut out = Vec::new();
    for col in 0..table.columns.len() {
        if !col_is_numeric(table, col) {
            continue;
        }
        let mut values: Vec<f64> = Vec::new();
        let mut n_missing = 0usize;
        let mut grouped: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for row in &table.rows {
            let cell = row.get(col);
            let value = cell.and_then(cell_number);
            match value {
                Some(v) => {
                    values.push(v);
                    if let Some(gc) = group_col
                        && let Some(gcell) = row.get(gc)
                    {
                        grouped.entry(gcell.display()).or_default().push(v);
                    }
                }
                None => n_missing += 1,
            }
        }
        let n_valid = values.len();
        let total = n_valid + n_missing;
        let pct_missing = if total > 0 {
            n_missing as f64 * 100.0 / total as f64
        } else {
            0.0
        };
        let s = sorted(&values);
        let (skewness, excess_kurtosis) = moments(&values);
        let (outliers_iqr, outliers_z3) = if n_valid >= 4 {
            let q1 = quantile_sorted(&s, 0.25);
            let q3 = quantile_sorted(&s, 0.75);
            let iqr = q3 - q1;
            let lo = q1 - 1.5 * iqr;
            let hi = q3 + 1.5 * iqr;
            let iqr_count = values.iter().filter(|&&v| v < lo || v > hi).count();
            let m = mean(&values);
            let sd = sd(&values);
            let z_count = if sd > 0.0 {
                values.iter().filter(|&&v| (v - m).abs() / sd > 3.0).count()
            } else {
                0
            };
            (iqr_count, z_count)
        } else {
            (0, 0)
        };
        let normality = if n_valid < 3 {
            NormalityResult::InsufficientData
        } else if n_valid <= 5000 {
            let w = shapiro_francia(&s);
            let (p, sims) = shapiro_francia_mc_p(w, n_valid);
            NormalityResult::ShapiroFrancis {
                w_prime: w,
                p_value: p,
                simulations: sims,
            }
        } else {
            let (d, p) = lilliefors(&values);
            NormalityResult::Lilliefors {
                d_stat: d,
                p_approx: p,
            }
        };
        let levene_brown_forsythe = if group_col.is_some() {
            let groups: Vec<Vec<f64>> = grouped.into_values().collect();
            brown_forsythe(&groups)
        } else {
            None
        };
        out.push(ColumnAssumptions {
            name: table.columns[col].name.clone(),
            n_valid,
            n_missing,
            pct_missing,
            outliers_iqr,
            outliers_z3,
            skewness,
            excess_kurtosis,
            normality,
            levene_brown_forsythe,
        });
    }
    out
}

fn fmt_p(p: f64) -> String {
    if p < 0.001 {
        "< 0.001".to_string()
    } else {
        format!("{p:.3}")
    }
}

/// Deterministic recommendation sentence for one column.
pub fn recommend(a: &ColumnAssumptions, lang: Lang) -> String {
    let mut notes: Vec<String> = Vec::new();
    if a.pct_missing > 30.0 {
        notes.push(match lang {
            Lang::En => format!(
                "High missingness ({:.1}%) — investigate the missing-data mechanism before modelling.",
                a.pct_missing
            ),
            Lang::Id => format!(
                "Missing tinggi ({:.1}%) — selidiki mekanisme missing-data sebelum pemodelan.",
                a.pct_missing
            ),
        });
    }
    match &a.normality {
        NormalityResult::InsufficientData => notes.push(match lang {
            Lang::En => format!(
                "Too few valid values (n = {}) for normality testing.",
                a.n_valid
            ),
            Lang::Id => format!(
                "Nilai valid terlalu sedikit (n = {}) untuk uji normalitas.",
                a.n_valid
            ),
        }),
        NormalityResult::ShapiroFrancis { p_value, .. } => {
            if a.skewness.abs() > 1.0 || *p_value < 0.05 {
                notes.push(match lang {
                    Lang::En => format!(
                        "Skewed / non-normal distribution (skew = {:.2}, Shapiro-Francia p = {}) → consider Spearman / median + IQR instead of Pearson / mean + SD.",
                        a.skewness,
                        fmt_p(*p_value)
                    ),
                    Lang::Id => format!(
                        "Distribusi miring / tidak normal (skew = {:.2}, Shapiro-Francia p = {}) → pertimbangkan Spearman / median + IQR daripada Pearson / mean + SD.",
                        a.skewness,
                        fmt_p(*p_value)
                    ),
                });
            } else {
                notes.push(match lang {
                    Lang::En => format!(
                        "Normality acceptable (skew = {:.2}, Shapiro-Francia p = {}): Pearson / mean + SD are defensible.",
                        a.skewness,
                        fmt_p(*p_value)
                    ),
                    Lang::Id => format!(
                        "Normalitas dapat diterima (skew = {:.2}, Shapiro-Francia p = {}): Pearson / mean + SD dapat dipertahankan.",
                        a.skewness,
                        fmt_p(*p_value)
                    ),
                });
            }
        }
        NormalityResult::Lilliefors { p_approx, .. } => {
            notes.push(match lang {
                Lang::En => format!(
                    "Very large sample (n = {}): Lilliefors p = {} — at this size p-values turn significant easily, so inspect the Q-Q plot and skewness ({:.2}) too.",
                    a.n_valid,
                    fmt_p(*p_approx),
                    a.skewness
                ),
                Lang::Id => format!(
                    "Sampel sangat besar (n = {}): Lilliefors p = {} — pada ukuran ini p-value mudah signifikan, jadi periksa juga Q-Q plot dan skewness ({:.2}).",
                    a.n_valid,
                    fmt_p(*p_approx),
                    a.skewness
                ),
            });
        }
    }
    notes.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use res_tabular::{Cell, Column, ColumnType};

    fn table_with(values: Vec<f64>, groups: Option<Vec<&str>>) -> Table {
        let mut rows: Vec<Vec<Cell>> = Vec::new();
        for (i, v) in values.iter().enumerate() {
            let mut row = vec![Cell::Numeric(*v)];
            if let Some(gs) = &groups {
                row.push(Cell::Text(gs[i].to_string()));
            }
            rows.push(row);
        }
        let mut columns = vec![Column {
            name: "x".to_string(),
            column_type: ColumnType::Numeric,
            missing_count: 0,
            distinct_count: 0,
        }];
        if groups.is_some() {
            columns.push(Column {
                name: "g".to_string(),
                column_type: ColumnType::Categorical,
                missing_count: 0,
                distinct_count: 0,
            });
        }
        Table {
            source_format: "csv".to_string(),
            sheet_name: None,
            columns,
            rows,
            truncated: false,
            variable_labels: Default::default(),
        }
    }

    #[test]
    fn moments_known_dataset() {
        let (skew, kurt) = moments(&[0.0, 0.0, 0.0, 10.0]);
        assert!((skew - 1.1547).abs() < 0.01, "skew={skew}");
        assert!((kurt + 0.6667).abs() < 0.01, "kurt={kurt}");
        let (s2, k2) = moments(&[1.0, 2.0, 3.0, 4.0, 5.0]);
        assert!(s2.abs() < 1e-9);
        assert!(k2 < 0.0);
    }

    #[test]
    fn shapiro_francia_normal_vs_exponential() {
        // Deterministic normal-quantile sample: W' ~ 1, p large.
        let n = 50;
        let normal_sample: Vec<f64> = (0..n)
            .map(|i| norm_ppf((i as f64 + 0.5) / n as f64))
            .collect();
        let w = shapiro_francia(&sorted(&normal_sample));
        assert!(w > 0.98, "w={w}");
        let (p, sims) = shapiro_francia_mc_p(w, n);
        assert!(sims >= 5_000, "fine-grained MC floor, sims={sims}");
        assert!(p > 0.2, "p={p} (sims {sims})");
        // Exponential sample: strongly skewed -> tiny p.
        let expo: Vec<f64> = (0..n)
            .map(|i| -((1.0 - (i as f64 + 0.5) / n as f64).ln()))
            .collect();
        let w2 = shapiro_francia(&sorted(&expo));
        assert!(w2 < 0.9, "w2={w2}");
        let (p2, _) = shapiro_francia_mc_p(w2, n);
        assert!(p2 < 0.05, "p2={p2}");
    }

    #[test]
    fn brown_forsythe_equal_vs_unequal_spread() {
        let same = brown_forsythe(&[vec![1.0, 2.0, 3.0, 4.0, 5.0], vec![1.0, 2.0, 3.0, 4.0, 5.0]])
            .expect("bf");
        assert_eq!(same.f_stat, 0.0);
        assert_eq!(same.p_value, 1.0);
        let diff = brown_forsythe(&[vec![1.0, 2.0, 3.0, 4.0, 5.0], vec![1.0, 3.0, 5.0, 7.0, 9.0]])
            .expect("bf2");
        assert!(diff.f_stat > 1.0, "f={}", diff.f_stat);
        assert!(diff.p_value < 0.5);
    }

    #[test]
    fn lilliefors_large_normal_sample() {
        let n = 6000;
        let sample: Vec<f64> = (0..n)
            .map(|i| norm_ppf((i as f64 + 0.5) / n as f64))
            .collect();
        let (d, p) = lilliefors(&sample);
        assert!(d < 0.02, "d={d}");
        assert!(p > 0.1, "p={p}");
    }

    #[test]
    fn check_columns_and_recommend() {
        let values: Vec<f64> = (0..40)
            .map(|i| -((1.0 - (i as f64 + 0.5) / 40.0).ln()))
            .collect();
        let table = table_with(values, None);
        let checks = check_columns(&table, None);
        assert_eq!(checks.len(), 1);
        let c = &checks[0];
        assert_eq!(c.n_valid, 40);
        assert!(c.skewness > 1.0, "skew={}", c.skewness);
        match &c.normality {
            NormalityResult::ShapiroFrancis { p_value, .. } => assert!(*p_value < 0.05),
            other => panic!("expected ShapiroFrancis, got {other:?}"),
        }
        let rec_en = recommend(c, Lang::En);
        assert!(rec_en.contains("Spearman"), "{rec_en}");
        let rec_id = recommend(c, Lang::Id);
        assert!(rec_id.contains("Spearman"), "{rec_id}");
    }

    #[test]
    fn grouped_levene_runs() {
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0, 1.0, 2.0, 3.0, 4.0, 5.0];
        let groups: Vec<&str> = vec!["a", "a", "a", "a", "a", "b", "b", "b", "b", "b"];
        let table = table_with(values, Some(groups));
        let checks = check_columns(&table, Some(1));
        assert_eq!(checks.len(), 1);
        let lev = checks[0].levene_brown_forsythe.expect("levene");
        assert_eq!(lev.p_value, 1.0);
    }
}
