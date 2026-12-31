//! Conceptual structure map (spec T3-03): correspondence analysis (CA), Ward
//! clustering of the factor coordinates, and a dendrogram.
//!
//! Deviation from the spec: CA uses a Jacobi eigen-decomposition of `SᵀS`
//! (the squared singular values and right singular vectors of the standardised
//! residual matrix `S`) instead of `nalgebra::DMatrix::svd`, so the crate needs
//! no new dependency. PCA, MDS and MCA live in `ordination`.
//!
//! `correspondence_observed` checks a cancellation token before each Jacobi
//! sweep and reports progress per sweep; `correspondence` is the same call
//! without a token.
#![allow(clippy::needless_range_loop)]

use crate::linalg::{Merge, jacobi_eigen_observed, ward};
use crate::{VizError, VizResult, palette};
use res_svg::SvgDoc;
use std::collections::BTreeMap;

/// Largest matrix side accepted; keeps the O(n³) steps fast.
pub const MAX_SIDE: usize = 300;

/// Correspondence analysis result (two principal dimensions).
#[derive(Debug, Clone, PartialEq)]
pub struct Ca {
    /// Row (term) principal coordinates.
    pub row_coords: Vec<[f64; 2]>,
    /// Column principal coordinates.
    pub col_coords: Vec<[f64; 2]>,
    /// Explained inertia of dimensions 1 and 2, in percent of total inertia.
    pub inertia_pct: [f64; 2],
}

/// Correspondence analysis of a non-negative contingency matrix (rows × columns).
pub fn correspondence(counts: &[Vec<f64>]) -> VizResult<Ca> {
    correspondence_observed(counts, &res_model::CancellationToken::new(), &mut |_| {})
}

/// [`correspondence`] with cancellation (checked before every Jacobi sweep)
/// and progress (`0.0..=1.0`).
pub fn correspondence_observed(
    counts: &[Vec<f64>],
    cancel: &res_model::CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> VizResult<Ca> {
    let nr = counts.len();
    if !(2..=MAX_SIDE).contains(&nr) {
        return Err(VizError::InvalidInput(format!(
            "need 2..={MAX_SIDE} rows, got {nr}"
        )));
    }
    let nc = counts[0].len();
    if !(2..=MAX_SIDE).contains(&nc) {
        return Err(VizError::InvalidInput(format!(
            "need 2..={MAX_SIDE} columns, got {nc}"
        )));
    }
    if counts.iter().any(|row| row.len() != nc) {
        return Err(VizError::InvalidInput("ragged matrix".into()));
    }
    if counts.iter().flatten().any(|x| !x.is_finite() || *x < 0.0) {
        return Err(VizError::InvalidInput(
            "counts must be finite and non-negative".into(),
        ));
    }
    let total: f64 = counts.iter().flatten().sum();
    let row_sums: Vec<f64> = counts.iter().map(|row| row.iter().sum::<f64>()).collect();
    let col_sums: Vec<f64> = (0..nc)
        .map(|j| counts.iter().map(|row| row[j]).sum::<f64>())
        .collect();
    if !total.is_finite() || row_sums.iter().chain(&col_sums).any(|s| !s.is_finite()) {
        return Err(VizError::Numeric(
            "correspondence: count sums overflowed finite inputs".into(),
        ));
    }
    if total <= 0.0 || row_sums.iter().any(|x| *x <= 0.0) || col_sums.iter().any(|x| *x <= 0.0) {
        return Err(VizError::InvalidInput(
            "rows and columns must each contain a positive count".into(),
        ));
    }
    let r: Vec<f64> = row_sums.iter().map(|x| x / total).collect();
    let c: Vec<f64> = col_sums.iter().map(|x| x / total).collect();

    // Standardised residuals S = D_r^{-1/2} (P - r cᵀ) D_c^{-1/2}.
    let s: Vec<Vec<f64>> = (0..nr)
        .map(|i| {
            (0..nc)
                .map(|j| (counts[i][j] / total - r[i] * c[j]) / (r[i] * c[j]).sqrt())
                .collect()
        })
        .collect();

    if !s.iter().flatten().all(|v| v.is_finite()) {
        return Err(VizError::Numeric(
            "correspondence: standardised residuals overflowed".into(),
        ));
    }

    // SᵀS (nc × nc); its eigenvalues are the squared singular values of S.
    let mut m = vec![vec![0.0; nc]; nc];
    for row in &s {
        for a in 0..nc {
            for b in 0..nc {
                m[a][b] += row[a] * row[b];
            }
        }
    }
    let (lambdas, vecs) = jacobi_eigen_observed(&m, cancel, progress)?;
    let lambdas: Vec<f64> = lambdas.iter().map(|l| l.max(0.0)).collect();
    let total_inertia: f64 = lambdas.iter().sum();
    if total_inertia <= 1e-12 {
        return Err(VizError::Numeric(
            "no inertia: the table has no association structure".into(),
        ));
    }
    let inertia_pct = [
        lambdas[0] / total_inertia * 100.0,
        lambdas[1] / total_inertia * 100.0,
    ];
    let sigma: Vec<f64> = lambdas.iter().map(|l| l.sqrt()).collect();

    // Row coordinates: D_r^{-1/2} S v_k.  Column coordinates: D_c^{-1/2} v_k σ_k.
    let row_coords = (0..nr)
        .map(|i| {
            let mut out = [0.0; 2];
            for k in 0..2 {
                let sv: f64 = (0..nc).map(|j| s[i][j] * vecs[k][j]).sum();
                out[k] = sv / r[i].sqrt();
            }
            out
        })
        .collect();
    let col_coords = (0..nc)
        .map(|j| {
            let mut out = [0.0; 2];
            for k in 0..2 {
                out[k] = vecs[k][j] * sigma[k] / c[j].sqrt();
            }
            out
        })
        .collect();
    Ok(Ca {
        row_coords,
        col_coords,
        inertia_pct,
    })
}

/// Full conceptual-structure analysis: CA, Ward merges and a flat cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Concept {
    /// The CA coordinates and inertia.
    pub ca: Ca,
    /// Ward merge history over the row coordinates.
    pub merges: Vec<Merge>,
    /// Cluster index (0-based) of each row.
    pub clusters: Vec<usize>,
    /// Row labels (terms).
    pub row_labels: Vec<String>,
    /// Column labels (keywords, sources or documents).
    pub col_labels: Vec<String>,
}

/// Run CA, cluster rows into `k` Ward clusters and keep the labels.
pub fn analyse(
    counts: &[Vec<f64>],
    row_labels: &[String],
    col_labels: &[String],
    k: usize,
) -> VizResult<Concept> {
    let nr = counts.len();
    if row_labels.len() != nr {
        return Err(VizError::InvalidInput("row label count mismatch".into()));
    }
    if counts.first().map(Vec::len) != Some(col_labels.len()) {
        return Err(VizError::InvalidInput("column label count mismatch".into()));
    }
    if !(1..=nr).contains(&k) {
        return Err(VizError::InvalidInput(format!("k must be 1..={nr}")));
    }
    let ca = correspondence(counts)?;
    let points: Vec<Vec<f64>> = ca.row_coords.iter().map(|p| p.to_vec()).collect();
    let merges = ward(&points);
    let clusters = cut(nr, &merges, k);
    Ok(Concept {
        ca,
        merges,
        clusters,
        row_labels: row_labels.to_vec(),
        col_labels: col_labels.to_vec(),
    })
}

/// Cut a Ward tree into `k` flat clusters. Labels are numbered by first leaf.
pub fn cut(n: usize, merges: &[Merge], k: usize) -> Vec<usize> {
    let mut parent = vec![usize::MAX; n + merges.len()];
    for (m, merge) in merges.iter().take(n.saturating_sub(k)).enumerate() {
        let id = n + m;
        parent[merge.a] = id;
        parent[merge.b] = id;
    }
    let mut labels: BTreeMap<usize, usize> = BTreeMap::new();
    (0..n)
        .map(|leaf| {
            let mut root = leaf;
            while parent[root] != usize::MAX {
                root = parent[root];
            }
            let next = labels.len();
            *labels.entry(root).or_insert(next)
        })
        .collect()
}

/// Dendrogram SVG: leaves in tree order, heights from Ward merge costs.
pub fn dendrogram_svg(concept: &Concept, title: &str) -> VizResult<String> {
    const W: f64 = 1200.0;
    const H: f64 = 620.0;
    const X0: f64 = 60.0;
    const X1: f64 = 1140.0;
    const TOP: f64 = 100.0;
    const BASE: f64 = 500.0;
    let n = concept.row_labels.len();
    let total = n + concept.merges.len();
    let mut doc = SvgDoc::new(W, H)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;

    // Leaf order by depth-first traversal from the root (last merge).
    let mut order = Vec::with_capacity(n);
    let mut stack = vec![total - 1];
    while let Some(node) = stack.pop() {
        if node < n {
            order.push(node);
        } else {
            let mg = &concept.merges[node - n];
            stack.push(mg.b);
            stack.push(mg.a);
        }
    }
    let step = (X1 - X0) / n.max(1) as f64;
    let mut pos_x = vec![0.0; total];
    let mut pos_y = vec![BASE; total];
    for (slot, &leaf) in order.iter().enumerate() {
        pos_x[leaf] = X0 + (slot as f64 + 0.5) * step;
    }
    let max_h = concept
        .merges
        .iter()
        .map(|m| m.height)
        .fold(0.0_f64, f64::max)
        .max(1e-12);
    for (m, mg) in concept.merges.iter().enumerate() {
        let id = n + m;
        pos_x[id] = (pos_x[mg.a] + pos_x[mg.b]) / 2.0;
        pos_y[id] = BASE - mg.height / max_h * (BASE - TOP);
    }
    for (m, mg) in concept.merges.iter().enumerate() {
        let y_id = pos_y[n + m];
        for &child in &[mg.a, mg.b] {
            doc.line(pos_x[child], pos_y[child], pos_x[child], y_id, "#333333")?;
        }
        doc.line(pos_x[mg.a], y_id, pos_x[mg.b], y_id, "#333333")?;
    }
    for leaf in 0..n {
        let colour = palette(concept.clusters[leaf]);
        doc.circle(pos_x[leaf], BASE + 4.0, 4.0, colour)?;
        doc.text_rotated(pos_x[leaf], BASE + 22.0, 90.0, &concept.row_labels[leaf])?;
    }
    let classes = concept.clusters.iter().copied().max().map_or(0, |m| m + 1);
    let entries: Vec<(&str, String)> = (0..classes)
        .map(|c| (palette(c), format!("Cluster {}", c + 1)))
        .collect();
    crate::legend(&mut doc, W - 260.0, 56.0, "Colour = Ward cluster", &entries)?;
    Ok(doc.finish())
}

/// Factor map SVG: rows coloured by cluster (circles), columns as squares.
pub fn map_svg(concept: &Concept, title: &str) -> VizResult<String> {
    const W: f64 = 1000.0;
    const H: f64 = 700.0;
    const X0: f64 = 90.0;
    const X1: f64 = 910.0;
    const Y0: f64 = 100.0;
    const Y1: f64 = 620.0;
    let ca = &concept.ca;
    let all: Vec<[f64; 2]> = ca
        .row_coords
        .iter()
        .chain(ca.col_coords.iter())
        .copied()
        .collect();
    let (xlo, xhi) = bounds(all.iter().map(|p| p[0]));
    let (ylo, yhi) = bounds(all.iter().map(|p| p[1]));
    let sx = |v: f64| scale(v, xlo, xhi, X0, X1);
    let sy = |v: f64| scale(v, ylo, yhi, Y1, Y0);

    let mut doc = SvgDoc::new(W, H)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;
    doc.line(X0, sy(0.0), X1, sy(0.0), "#cccccc")?;
    doc.line(sx(0.0), Y0, sx(0.0), Y1, "#cccccc")?;
    doc.text(X0, Y1 + 30.0, &format!("Dim 1 ({:.1}%)", ca.inertia_pct[0]))?;
    doc.text(
        X0 - 70.0,
        Y0 - 10.0,
        &format!("Dim 2 ({:.1}%)", ca.inertia_pct[1]),
    )?;
    for (i, p) in ca.row_coords.iter().enumerate() {
        let colour = palette(concept.clusters[i]);
        doc.circle(sx(p[0]), sy(p[1]), 5.0, colour)?;
        doc.text(sx(p[0]) + 7.0, sy(p[1]) + 4.0, &concept.row_labels[i])?;
    }
    for (j, p) in ca.col_coords.iter().enumerate() {
        doc.rect(sx(p[0]) - 4.0, sy(p[1]) - 4.0, 8.0, 8.0, "#444444")?;
        doc.text(sx(p[0]) + 7.0, sy(p[1]) + 4.0, &concept.col_labels[j])?;
    }
    let classes = concept.clusters.iter().copied().max().map_or(0, |m| m + 1);
    let entries: Vec<(&str, String)> = (0..classes)
        .map(|c| (palette(c), format!("Cluster {}", c + 1)))
        .collect();
    crate::legend(&mut doc, W - 260.0, 56.0, "Colour = Ward cluster", &entries)?;
    Ok(doc.finish())
}

fn bounds(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in values {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let pad = if hi - lo > 1e-12 {
        (hi - lo) * 0.08
    } else {
        1.0
    };
    (lo - pad, hi + pad)
}

fn scale(v: f64, lo: f64, hi: f64, a: f64, b: f64) -> f64 {
    a + (v - lo) / (hi - lo) * (b - a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(prefix: &str, n: usize) -> Vec<String> {
        (0..n).map(|i| format!("{prefix}{i}")).collect()
    }

    #[test]
    fn inertia_is_bounded_and_coords_finite() -> VizResult<()> {
        let counts = [
            vec![10.0, 2.0, 1.0],
            vec![1.0, 8.0, 2.0],
            vec![2.0, 1.0, 9.0],
        ];
        let ca = correspondence(&counts)?;
        let sum = ca.inertia_pct[0] + ca.inertia_pct[1];
        assert!(sum > 0.0 && sum <= 100.0 + 1e-9);
        assert!(ca.row_coords.iter().flatten().all(|x| x.is_finite()));
        Ok(())
    }

    #[test]
    fn rejects_negative_and_ragged_input() {
        assert!(correspondence(&[vec![1.0, -1.0], vec![1.0, 1.0]]).is_err());
        assert!(correspondence(&[vec![1.0, 1.0], vec![1.0]]).is_err());
    }

    #[test]
    fn ward_and_cut_give_requested_clusters() -> VizResult<()> {
        let counts = [
            vec![9.0, 0.0, 1.0],
            vec![8.0, 1.0, 0.0],
            vec![0.0, 9.0, 1.0],
            vec![1.0, 8.0, 0.0],
        ];
        let concept = analyse(&counts, &labels("t", 4), &labels("k", 3), 2)?;
        assert_eq!(concept.merges.len(), 3);
        let distinct: std::collections::BTreeSet<usize> =
            concept.clusters.iter().copied().collect();
        assert_eq!(distinct.len(), 2);
        assert_eq!(concept.clusters[0], concept.clusters[1]);
        assert_eq!(concept.clusters[2], concept.clusters[3]);
        Ok(())
    }

    #[test]
    fn svgs_render() -> VizResult<()> {
        let counts = [
            vec![9.0, 0.0, 1.0],
            vec![0.0, 9.0, 1.0],
            vec![1.0, 1.0, 8.0],
        ];
        let concept = analyse(&counts, &labels("t", 3), &labels("k", 3), 2)?;
        assert!(dendrogram_svg(&concept, "Dendrogram")?.contains("<line"));
        assert!(map_svg(&concept, "Map")?.contains("Dim 1"));
        Ok(())
    }
}

#[cfg(test)]
mod cancel_tests {
    use super::*;

    fn table() -> Vec<Vec<f64>> {
        vec![vec![1.0, 2.0], vec![3.0, 4.0]]
    }

    #[test]
    fn cancelled_correspondence_reports_cancelled() {
        let token = res_model::CancellationToken::new();
        token.cancel();
        let err = correspondence_observed(&table(), &token, &mut |_| {}).expect_err("cancelled");
        assert!(matches!(
            err,
            VizError::Model(res_model::ModelError::Cancelled)
        ));
    }

    #[test]
    fn correspondence_rejects_overflowing_counts() {
        // Bagian 28 putaran kedua (audit): finite counts whose sums
        // overflow must error numerically at the sums guard, not decay
        // into NaN residuals downstream.
        let table = vec![vec![1e308, 1.0], vec![1.0, 1e308]];
        assert!(
            matches!(correspondence(&table), Err(VizError::Numeric(ref m)) if m.contains("overflow")),
            "expected overflow numeric error"
        );
    }

    #[test]
    fn correspondence_progress_is_bounded_and_ends_at_one() {
        let token = res_model::CancellationToken::new();
        let mut seen = Vec::new();
        correspondence_observed(&table(), &token, &mut |p| seen.push(p)).expect("ca");
        assert_eq!(seen.last().copied(), Some(1.0));
        assert!(seen.iter().all(|p| (0.0..=1.0).contains(p)));
        assert!(seen.windows(2).all(|w| w[0] <= w[1]));
    }
}
