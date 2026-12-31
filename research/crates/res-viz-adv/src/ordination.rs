//! Ordination for the conceptual map (spec T3-03): PCA, classical (Torgerson)
//! MDS with Kruskal stress-1, and MCA.
//!
//! * PCA: eigen-decomposition of the covariance matrix (Jacobi, no new dependency).
//! * MDS: double-centred squared distances `B = -½ J D² J`; coordinates are the
//!   leading eigenvectors scaled by `sqrt(λ)`. Stress-1 measures the fit.
//! * MCA: correspondence analysis of a 0/1 indicator matrix (Greenacre's
//!   equivalence). Delegates to [`crate::conceptual::correspondence`].
#![allow(clippy::needless_range_loop)]

use crate::conceptual::{self, Ca, MAX_SIDE};
use crate::linalg::jacobi_eigen_observed;
use crate::{VizError, VizResult};
use res_model::CancellationToken;
use res_svg::SvgDoc;

/// PCA result.
#[derive(Debug, Clone, PartialEq)]
pub struct Pca {
    /// Observation × component scores.
    pub scores: Vec<Vec<f64>>,
    /// Unit principal axes, one per component.
    pub components: Vec<Vec<f64>>,
    /// Explained variance of each component, percent of total variance.
    pub explained_pct: Vec<f64>,
}

/// Classical MDS result.
#[derive(Debug, Clone, PartialEq)]
pub struct Mds {
    /// Point × dimension coordinates.
    pub coords: Vec<Vec<f64>>,
    /// Share of positive eigenvalue mass per dimension, percent.
    pub explained_pct: Vec<f64>,
    /// Kruskal stress-1 of the embedding (0 = perfect distance recovery).
    pub stress: f64,
}

fn check_rows(data: &[Vec<f64>], what: &str) -> VizResult<usize> {
    let n = data.len();
    if !(2..=MAX_SIDE).contains(&n) {
        return Err(VizError::InvalidInput(format!(
            "{what}: need 2..={MAX_SIDE} rows, got {n}"
        )));
    }
    let width = data[0].len();
    if width == 0 || data.iter().any(|r| r.len() != width) {
        return Err(VizError::InvalidInput(format!(
            "{what}: ragged or empty matrix"
        )));
    }
    if data.iter().flatten().any(|x| !x.is_finite()) {
        return Err(VizError::InvalidInput(format!(
            "{what}: values must be finite"
        )));
    }
    Ok(width)
}

/// Principal component analysis of an observation × variable matrix.
pub fn pca(data: &[Vec<f64>], k: usize) -> VizResult<Pca> {
    pca_observed(data, k, &CancellationToken::new(), &mut |_| {})
}

/// [`pca`] with cancellation and progress (`0.0..=1.0`).
pub fn pca_observed(
    data: &[Vec<f64>],
    k: usize,
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> VizResult<Pca> {
    let n = data.len();
    let p = check_rows(data, "pca")?;
    if p > MAX_SIDE {
        return Err(VizError::InvalidInput(format!(
            "pca: at most {MAX_SIDE} variables"
        )));
    }
    if k == 0 || k > p {
        return Err(VizError::InvalidInput(format!(
            "pca: k must be within 1..={p}"
        )));
    }
    let means: Vec<f64> = (0..p)
        .map(|j| data.iter().map(|r| r[j]).sum::<f64>() / n as f64)
        .collect();
    let centred: Vec<Vec<f64>> = data
        .iter()
        .map(|r| r.iter().zip(means.iter()).map(|(x, m)| x - m).collect())
        .collect();
    let mut cov = vec![vec![0.0; p]; p];
    for row in &centred {
        for a in 0..p {
            for b in 0..p {
                cov[a][b] += row[a] * row[b];
            }
        }
    }
    for a in 0..p {
        for b in 0..p {
            cov[a][b] /= (n - 1) as f64;
        }
    }
    if !cov.iter().flatten().all(|v| v.is_finite()) {
        return Err(VizError::Numeric(
            "pca: covariance overflowed finite inputs".into(),
        ));
    }
    let (values, vectors) = jacobi_eigen_observed(&cov, cancel, progress)?;
    let total: f64 = values.iter().map(|v| v.max(0.0)).sum();
    if total <= 0.0 || total.is_nan() {
        return Err(VizError::Numeric("pca: total variance is zero".into()));
    }
    let components: Vec<Vec<f64>> = vectors[..k].to_vec();
    let scores: Vec<Vec<f64>> = centred
        .iter()
        .map(|row| {
            components
                .iter()
                .map(|c| row.iter().zip(c.iter()).map(|(x, v)| x * v).sum::<f64>())
                .collect()
        })
        .collect();
    let explained_pct: Vec<f64> = values[..k]
        .iter()
        .map(|v| 100.0 * v.max(0.0) / total)
        .collect();
    Ok(Pca {
        scores,
        components,
        explained_pct,
    })
}

/// Classical MDS of a symmetric, non-negative distance matrix with zero diagonal.
pub fn mds(dist: &[Vec<f64>], k: usize) -> VizResult<Mds> {
    mds_observed(dist, k, &CancellationToken::new(), &mut |_| {})
}

/// [`mds`] with cancellation and progress (`0.0..=1.0`).
pub fn mds_observed(
    dist: &[Vec<f64>],
    k: usize,
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> VizResult<Mds> {
    let n = dist.len();
    if !(2..=MAX_SIDE).contains(&n) {
        return Err(VizError::InvalidInput(format!(
            "mds: need 2..={MAX_SIDE} points, got {n}"
        )));
    }
    if dist.iter().any(|r| r.len() != n) {
        return Err(VizError::InvalidInput(
            "mds: distance matrix must be square".into(),
        ));
    }
    for i in 0..n {
        if dist[i][i].abs() > 1e-9 {
            return Err(VizError::InvalidInput("mds: diagonal must be zero".into()));
        }
        for j in 0..n {
            let d = dist[i][j];
            if !d.is_finite() || d < 0.0 {
                return Err(VizError::InvalidInput(
                    "mds: distances must be finite and non-negative".into(),
                ));
            }
            if (d - dist[j][i]).abs() > 1e-9 {
                return Err(VizError::InvalidInput(
                    "mds: matrix must be symmetric".into(),
                ));
            }
        }
    }
    if k == 0 || k >= n {
        return Err(VizError::InvalidInput(format!(
            "mds: k must be within 1..{n}"
        )));
    }
    let sq: Vec<Vec<f64>> = dist
        .iter()
        .map(|r| r.iter().map(|x| x * x).collect())
        .collect();
    let row_mean: Vec<f64> = sq
        .iter()
        .map(|r| r.iter().sum::<f64>() / n as f64)
        .collect();
    let grand: f64 = row_mean.iter().sum::<f64>() / n as f64;
    let b: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| -0.5 * (sq[i][j] - row_mean[i] - row_mean[j] + grand))
                .collect()
        })
        .collect();
    let (values, vectors) = jacobi_eigen_observed(&b, cancel, progress)?;
    let positive: f64 = values.iter().map(|v| v.max(0.0)).sum();
    if positive <= 0.0 {
        return Err(VizError::Numeric("mds: no positive eigenvalue".into()));
    }
    let coords: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..k)
                .map(|d| vectors[d][i] * values[d].max(0.0).sqrt())
                .collect()
        })
        .collect();
    let explained_pct: Vec<f64> = values[..k]
        .iter()
        .map(|v| 100.0 * v.max(0.0) / positive)
        .collect();
    let mut num = 0.0;
    let mut den = 0.0;
    for i in 0..n {
        for j in (i + 1)..n {
            let fitted: f64 = coords[i]
                .iter()
                .zip(coords[j].iter())
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f64>()
                .sqrt();
            let d = dist[i][j];
            num += (d - fitted) * (d - fitted);
            den += d * d;
        }
    }
    let stress = if den > 0.0 { (num / den).sqrt() } else { 0.0 };
    Ok(Mds {
        coords,
        explained_pct,
        stress,
    })
}

/// Multiple correspondence analysis of a 0/1 indicator matrix (individuals × categories).
/// Returns the two principal dimensions, as [`conceptual::correspondence`] does.
pub fn mca(indicator: &[Vec<f64>]) -> VizResult<Ca> {
    mca_observed(indicator, &CancellationToken::new(), &mut |_| {})
}

/// [`mca`] with cancellation and progress (`0.0..=1.0`).
pub fn mca_observed(
    indicator: &[Vec<f64>],
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> VizResult<Ca> {
    check_rows(indicator, "mca")?;
    if indicator.iter().flatten().any(|x| *x != 0.0 && *x != 1.0) {
        return Err(VizError::InvalidInput(
            "mca: indicator must contain only 0 and 1".into(),
        ));
    }
    conceptual::correspondence_observed(indicator, cancel, progress)
}

/// Scatter plot of 2-D points with text labels, as a standalone SVG string.
pub fn scatter_svg(points: &[[f64; 2]], labels: &[String], title: &str) -> VizResult<String> {
    if points.len() != labels.len() {
        return Err(VizError::InvalidInput(
            "scatter: labels must match points".into(),
        ));
    }
    const W: f64 = 900.0;
    const H: f64 = 620.0;
    let (xlo, xhi) = span(points.iter().map(|p| p[0]));
    let (ylo, yhi) = span(points.iter().map(|p| p[1]));
    let sx = |v: f64| 80.0 + (v - xlo) / (xhi - xlo) * (W - 160.0);
    let sy = |v: f64| (H - 80.0) - (v - ylo) / (yhi - ylo) * (H - 160.0);
    let mut doc = SvgDoc::new(W, H)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;
    for (p, label) in points.iter().zip(labels.iter()) {
        doc.circle(sx(p[0]), sy(p[1]), 5.0, "#0072B2")?;
        doc.text(sx(p[0]) + 7.0, sy(p[1]) + 4.0, label)?;
    }
    crate::legend(
        &mut doc,
        20.0,
        H - 36.0,
        "Points",
        &[("#0072B2", "Item (label beside point)".to_string())],
    )?;
    Ok(doc.finish())
}

fn span(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in values {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if (hi - lo).abs() < 1e-12 {
        (lo - 1.0, hi + 1.0)
    } else {
        (lo, hi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pca_recovers_a_line() -> VizResult<()> {
        let data = [
            vec![0.0, 0.0],
            vec![1.0, 2.0],
            vec![2.0, 4.0],
            vec![3.0, 6.0],
            vec![4.0, 8.0],
        ];
        let res = pca(&data, 2)?;
        assert!(res.explained_pct[0] > 99.999, "got {:?}", res.explained_pct);
        let dot = (res.components[0][0] + 2.0 * res.components[0][1]) / 5f64.sqrt();
        assert!((dot.abs() - 1.0).abs() < 1e-6);
        assert_eq!(res.scores.len(), 5);
        Ok(())
    }

    #[test]
    fn pca_validates_input() {
        let data = [vec![1.0, 2.0], vec![3.0, 4.0]];
        assert!(pca(&data, 0).is_err());
        assert!(pca(&data, 3).is_err());
        let ragged = [vec![1.0, 2.0], vec![3.0]];
        assert!(pca(&ragged, 1).is_err());
    }

    #[test]
    fn pca_rejects_covariance_overflow() {
        // Bagian 28 (audit): finite-but-huge inputs whose covariance
        // overflows f64 must error numerically, not yield NaN components.
        let data = vec![vec![1e308, 1e308], vec![1e308, -1e308], vec![-1e308, 1e308]];
        assert!(matches!(pca(&data, 1), Err(VizError::Numeric(_))));
    }

    #[test]
    fn pca_handles_exactly_singular_data() -> VizResult<()> {
        // §36.4 case 15: perfectly collinear variables give a singular
        // covariance matrix; the second component must explain ~0 variance
        // instead of failing or producing NaN.
        let data = [
            vec![1.0, 2.0],
            vec![2.0, 4.0],
            vec![3.0, 6.0],
            vec![4.0, 8.0],
        ];
        let pca = pca(&data, 2)?;
        assert!(
            pca.explained_pct[1].abs() < 1e-6,
            "second component explains {}%",
            pca.explained_pct[1]
        );
        assert!(
            pca.scores.iter().flatten().all(|v| v.is_finite()),
            "scores stay finite on singular data"
        );
        Ok(())
    }

    #[test]
    fn pca_handles_nearly_singular_data() -> VizResult<()> {
        // §36.4 "matriks hampir singular": collinear data perturbed by a
        // tiny perpendicular offset must still yield finite output.
        let eps = 1e-9;
        let data = [
            vec![0.0, eps],
            vec![1.0, 2.0 - eps],
            vec![2.0, 4.0 + eps],
            vec![3.0, 6.0 - eps],
            vec![4.0, 8.0 + eps],
        ];
        let res = pca(&data, 2)?;
        assert!(res.explained_pct.iter().all(|v| v.is_finite() && *v >= 0.0));
        assert!(res.components.iter().flatten().all(|v| v.is_finite()));
        assert!(res.scores.iter().flatten().all(|v| v.is_finite()));
        assert!(res.explained_pct[0] > 99.0, "got {:?}", res.explained_pct);
        Ok(())
    }

    #[test]
    fn mds_recovers_euclidean_distances() -> VizResult<()> {
        // Points (0,0), (3,0), (0,4): distances 3, 4, 5.
        let d = [
            vec![0.0, 3.0, 4.0],
            vec![3.0, 0.0, 5.0],
            vec![4.0, 5.0, 0.0],
        ];
        let res = mds(&d, 2)?;
        assert!(res.stress < 1e-6, "stress {}", res.stress);
        for i in 0..3 {
            for j in 0..3 {
                let fitted: f64 = res.coords[i]
                    .iter()
                    .zip(res.coords[j].iter())
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum::<f64>()
                    .sqrt();
                assert!((fitted - d[i][j]).abs() < 1e-6);
            }
        }
        Ok(())
    }

    #[test]
    fn mds_rejects_bad_matrices() {
        assert!(
            mds(&[vec![0.0, 1.0], vec![2.0, 0.0]], 1).is_err(),
            "asymmetric"
        );
        assert!(
            mds(&[vec![1.0, 1.0], vec![1.0, 0.0]], 1).is_err(),
            "diagonal"
        );
        assert!(
            mds(&[vec![0.0, -1.0], vec![-1.0, 0.0]], 1).is_err(),
            "negative"
        );
        assert!(
            mds(&[vec![0.0, 1.0, 2.0], vec![1.0, 0.0]], 1).is_err(),
            "ragged"
        );
    }

    #[test]
    fn mca_returns_two_dimensions_with_bounded_inertia() -> VizResult<()> {
        // Two categorical variables, each row has exactly one category per variable.
        let z = [
            vec![1.0, 0.0, 1.0, 0.0],
            vec![1.0, 0.0, 0.0, 1.0],
            vec![0.0, 1.0, 1.0, 0.0],
            vec![0.0, 1.0, 0.0, 1.0],
            vec![1.0, 0.0, 1.0, 0.0],
        ];
        let ca = mca(&z)?;
        assert_eq!(ca.row_coords.len(), 5);
        assert_eq!(ca.col_coords.len(), 4);
        let sum: f64 = ca.inertia_pct.iter().sum();
        assert!(sum > 0.0 && sum <= 100.0 + 1e-6);
        assert!(mca(&[vec![0.5, 0.0], vec![0.0, 1.0]]).is_err());
        Ok(())
    }

    #[test]
    fn scatter_svg_contains_labels_and_checks_lengths() -> VizResult<()> {
        let pts = [[0.0, 0.0], [1.0, 2.0]];
        let labels = ["alpha".to_string(), "beta".to_string()];
        let svg = scatter_svg(&pts, &labels, "Map")?;
        assert!(svg.contains("<svg"));
        assert!(svg.contains("alpha") && svg.contains("beta"));
        assert!(scatter_svg(&pts, &labels[..1], "Map").is_err());
        Ok(())
    }
}
