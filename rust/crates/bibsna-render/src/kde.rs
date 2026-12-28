//! Gaussian kernel density estimation over node positions (heatmap).
//! See `docs/algorithms.md` §17.

use crate::error::{RenderError, Result};
use bibsna_model::CancellationToken;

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

fn check_kde_cancellation(token: &CancellationToken) -> Result<()> {
    token.check().map_err(|error| match error {
        bibsna_model::ModelError::Cancelled => RenderError::Cancelled,
        other => RenderError::from(other),
    })
}

/// Gaussian KDE value at `at`. Non-positive `bandwidth` selects the
/// automatic bandwidth.
pub fn kde_density(points: &[(f64, f64)], weights: &[f64], at: (f64, f64), bandwidth: f64) -> f64 {
    kde_density_cancellable(points, weights, at, bandwidth, &CancellationToken::new())
        .expect("fresh cancellation token cannot be cancelled")
}

/// Cancellable Gaussian KDE value at `at`. Cancellation is checked at the
/// entry, at bounded strides of 1.024 points, and before returning.
pub fn kde_density_cancellable(
    points: &[(f64, f64)],
    weights: &[f64],
    at: (f64, f64),
    bandwidth: f64,
    token: &CancellationToken,
) -> Result<f64> {
    check_kde_cancellation(token)?;
    if points.is_empty() {
        return Ok(0.0);
    }
    let h = if bandwidth > 0.0 && bandwidth.is_finite() {
        bandwidth
    } else {
        auto_bandwidth(points)
    };
    let w = resolve_weights(points, weights);
    let total_w: f64 = w.iter().sum();
    if total_w <= 0.0 {
        return Ok(0.0);
    }
    let h2 = h * h;
    let mut sum = 0.0f64;
    for (i, &(x, y)) in points.iter().enumerate() {
        if i % 1024 == 0 {
            check_kde_cancellation(token)?;
        }
        let dx = at.0 - x;
        let dy = at.1 - y;
        sum += w[i] * (-(dx * dx + dy * dy) / (2.0 * h2)).exp();
    }
    check_kde_cancellation(token)?;
    Ok(sum / (total_w * 2.0 * std::f64::consts::PI * h2))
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
    density_grid_cancellable(
        points,
        weights,
        min_x,
        max_x,
        min_y,
        max_y,
        cols,
        rows,
        bandwidth,
        &CancellationToken::new(),
    )
    .expect("fresh cancellation token cannot be cancelled")
}

/// Cancellable density on a regular grid. Cancellation is checked at the
/// entry, per cell through the per-cell density evaluation, and before
/// returning the completed grid.
#[allow(clippy::too_many_arguments)]
pub fn density_grid_cancellable(
    points: &[(f64, f64)],
    weights: &[f64],
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    cols: usize,
    rows: usize,
    bandwidth: f64,
    token: &CancellationToken,
) -> Result<Vec<Vec<f64>>> {
    check_kde_cancellation(token)?;
    if cols == 0 || rows == 0 {
        return Ok(Vec::new());
    }
    let dx = (max_x - min_x) / cols as f64;
    let dy = (max_y - min_y) / rows as f64;
    let mut grid = Vec::with_capacity(rows);
    for r in 0..rows {
        let y = min_y + dy * (r as f64 + 0.5);
        let mut row = Vec::with_capacity(cols);
        for c in 0..cols {
            let x = min_x + dx * (c as f64 + 0.5);
            row.push(kde_density_cancellable(
                points,
                weights,
                (x, y),
                bandwidth,
                token,
            )?);
        }
        grid.push(row);
    }
    check_kde_cancellation(token)?;
    Ok(grid)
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

    #[test]
    fn cancellable_grid_matches_plain_grid_and_cancels() {
        let pts: Vec<(f64, f64)> = (0..64)
            .map(|i| {
                let t = i as f64 * 0.618_033_988_749_895;
                let r = (i as f64 / 64.0).sqrt() * 10.0;
                (r * t.cos(), r * t.sin())
            })
            .collect();
        let token = CancellationToken::new();
        let grid = density_grid_cancellable(&pts, &[], 0.0, 10.0, 0.0, 10.0, 4, 4, 1.5, &token)
            .expect("fresh token cannot be cancelled");
        let plain = density_grid(&pts, &[], 0.0, 10.0, 0.0, 10.0, 4, 4, 1.5);
        assert_eq!(grid, plain);

        let precancelled = CancellationToken::new();
        precancelled.cancel();
        assert!(matches!(
            density_grid_cancellable(&pts, &[], 0.0, 10.0, 0.0, 10.0, 4, 4, 1.5, &precancelled),
            Err(RenderError::Cancelled)
        ));
        assert!(matches!(
            kde_density_cancellable(&pts, &[], (0.0, 0.0), 1.5, &precancelled),
            Err(RenderError::Cancelled)
        ));
    }
}
