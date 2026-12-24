//! Gaussian kernel density estimation over node positions (heatmap).
//! See `docs/algorithms.md` §17.

/// Silverman-style automatic bandwidth from pooled coordinates.
/// Returns 1.0 for degenerate inputs (empty or a single repeated point).
pub fn auto_bandwidth(points: &[(f64, f64)]) -> f64 {
    let n = points.len();
    if n == 0 {
        return 1.0;
    }
    let mut coords: Vec<f64> = Vec::with_capacity(2 * n);
    for &(x, y) in points {
        coords.push(x);
        coords.push(y);
    }
    let m = coords.len() as f64;
    let mean = coords.iter().sum::<f64>() / m;
    let var = coords.iter().map(|c| (c - mean) * (c - mean)).sum::<f64>() / m;
    let sd = var.sqrt();
    if sd <= 0.0 || !sd.is_finite() {
        return 1.0;
    }
    0.9 * sd * (m.powf(-0.2))
}

fn resolve_weights(points: &[(f64, f64)], weights: &[f64]) -> Vec<f64> {
    if weights.len() == points.len() && !weights.is_empty() {
        weights.to_vec()
    } else {
        vec![1.0; points.len()]
    }
}

/// Gaussian KDE value at `at`. Non-positive `bandwidth` selects the
/// automatic bandwidth.
pub fn kde_density(
    points: &[(f64, f64)],
    weights: &[f64],
    at: (f64, f64),
    bandwidth: f64,
) -> f64 {
    if points.is_empty() {
        return 0.0;
    }
    let h = if bandwidth > 0.0 && bandwidth.is_finite() {
        bandwidth
    } else {
        auto_bandwidth(points)
    };
    let w = resolve_weights(points, weights);
    let total_w: f64 = w.iter().sum();
    if total_w <= 0.0 {
        return 0.0;
    }
    let h2 = h * h;
    let mut sum = 0.0f64;
    for (i, &(x, y)) in points.iter().enumerate() {
        let dx = at.0 - x;
        let dy = at.1 - y;
        sum += w[i] * (-(dx * dx + dy * dy) / (2.0 * h2)).exp();
    }
    sum / (total_w * 2.0 * std::f64::consts::PI * h2)
}

/// Density on a regular grid: `rows` rows (y from `min_y` to `max_y`),
/// each with `cols` columns. Cell (r, c) samples the grid center.
#[allow(clippy::too_many_arguments)]
pub fn density_grid(
    points: &[(f64, f64)],
    weights: &[f64],
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    cols: usize,
    rows: usize,
    bandwidth: f64,
) -> Vec<Vec<f64>> {
    if cols == 0 || rows == 0 {
        return Vec::new();
    }
    let dx = (max_x - min_x) / cols as f64;
    let dy = (max_y - min_y) / rows as f64;
    let mut grid = Vec::with_capacity(rows);
    for r in 0..rows {
        let y = min_y + dy * (r as f64 + 0.5);
        let mut row = Vec::with_capacity(cols);
        for c in 0..cols {
            let x = min_x + dx * (c as f64 + 0.5);
            row.push(kde_density(points, weights, (x, y), bandwidth));
        }
        grid.push(row);
    }
    grid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_peaks_at_cluster() {
        let pts = vec![(0.0, 0.0), (0.1, 0.0), (0.0, 0.1)];
        let near = kde_density(&pts, &[], (0.0, 0.0), 0.5);
        let far = kde_density(&pts, &[], (5.0, 5.0), 0.5);
        assert!(near > far, "near={near} far={far}");
        assert!(near > 0.0);
    }

    #[test]
    fn grid_shape_and_empty() {
        let pts = vec![(0.0, 0.0), (1.0, 1.0)];
        let grid = density_grid(&pts, &[], 0.0, 1.0, 0.0, 1.0, 3, 2, 0.3);
        assert_eq!(grid.len(), 2);
        assert_eq!(grid[0].len(), 3);
        assert!(density_grid(&[], &[], 0.0, 1.0, 0.0, 1.0, 3, 2, 0.3)
            .iter()
            .flatten()
            .all(|v| *v == 0.0));
    }

    #[test]
    fn auto_bandwidth_positive() {
        let pts = vec![(0.0, 0.0), (2.0, 0.0), (0.0, 2.0), (2.0, 2.0)];
        let h = auto_bandwidth(&pts);
        assert!(h > 0.0 && h.is_finite());
        assert_eq!(auto_bandwidth(&[]), 1.0);
    }
}
