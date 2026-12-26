//! Small dense linear-algebra kernels, pure Rust and deterministic.
//!
//! Used by the conceptual-structure map (T3-03). The matrices are capped at a
//! few hundred rows, so an O(n³) cyclic Jacobi method is fast enough and needs
//! no external dependency.
#![allow(clippy::needless_range_loop)]

use res_model::{CancellationToken, ModelResult};

/// Eigen-decomposition of a symmetric matrix by cyclic Jacobi rotations.
///
/// Returns eigenvalues sorted in descending order and the matching unit
/// eigenvectors (`vectors[k]` belongs to `values[k]`).
#[allow(dead_code)] // kept for callers that do not need cancellation
pub fn jacobi_eigen(input: &[Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    jacobi_eigen_observed(input, &CancellationToken::new(), &mut |_| {}).unwrap_or_default()
}

/// Maximum number of Jacobi sweeps.
pub const MAX_SWEEPS: usize = 100;

/// [`jacobi_eigen`] with a cancellation checkpoint and a progress callback
/// (`0.0..=1.0`) before every sweep; the final call reports `1.0`.
pub fn jacobi_eigen_observed(
    input: &[Vec<f64>],
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> ModelResult<(Vec<f64>, Vec<Vec<f64>>)> {
    let n = input.len();
    let mut a: Vec<Vec<f64>> = input.to_vec();
    let mut v = vec![vec![0.0; n]; n];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for sweep in 0..MAX_SWEEPS {
        cancel.checkpoint()?;
        progress(sweep as f64 / MAX_SWEEPS as f64);
        let mut off = 0.0;
        for p in 0..n {
            for q in (p + 1)..n {
                off += a[p][q] * a[p][q];
            }
        }
        if off < 1e-24 {
            break;
        }
        for p in 0..n {
            for q in (p + 1)..n {
                let apq = a[p][q];
                if apq.abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let akp = a[k][p];
                    let akq = a[k][q];
                    a[k][p] = c * akp - s * akq;
                    a[k][q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let apk = a[p][k];
                    let aqk = a[q][k];
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let vkp = v[k][p];
                    let vkq = v[k][q];
                    v[k][p] = c * vkp - s * vkq;
                    v[k][q] = s * vkp + c * vkq;
                }
            }
        }
    }
    progress(1.0);
    let diag: Vec<f64> = (0..n).map(|i| a[i][i]).collect();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&x, &y| diag[y].total_cmp(&diag[x]));
    let values = order.iter().map(|&i| diag[i]).collect();
    let vectors = order
        .iter()
        .map(|&k| (0..n).map(|r| v[r][k]).collect())
        .collect();
    Ok((values, vectors))
}

/// One agglomeration step of Ward's linkage.
#[derive(Debug, Clone, PartialEq)]
pub struct Merge {
    /// Id of the first merged cluster (leaves are `0..n`, merges are `n..`).
    pub a: usize,
    /// Id of the second merged cluster.
    pub b: usize,
    /// Ward dissimilarity at which the merge happened (square root of the cost).
    pub height: f64,
    /// Number of leaves under the new cluster.
    pub size: usize,
}

/// Ward's minimum-variance agglomerative clustering on Euclidean points.
///
/// Returns `n - 1` merges for `n` points. Ties are broken by lowest index pair.
pub fn ward(points: &[Vec<f64>]) -> Vec<Merge> {
    let n = points.len();
    let mut active: Vec<(usize, Vec<f64>, usize)> = points
        .iter()
        .enumerate()
        .map(|(i, p)| (i, p.clone(), 1))
        .collect();
    let mut merges: Vec<Merge> = Vec::new();
    while active.len() > 1 {
        let mut best = (f64::INFINITY, 0usize, 1usize);
        for i in 0..active.len() {
            for j in (i + 1)..active.len() {
                let (_, ci, ni) = &active[i];
                let (_, cj, nj) = &active[j];
                let d2: f64 = ci
                    .iter()
                    .zip(cj.iter())
                    .map(|(x, y)| (x - y) * (x - y))
                    .sum();
                let (nif, njf) = (*ni as f64, *nj as f64);
                let cost = nif * njf / (nif + njf) * d2;
                if cost < best.0 {
                    best = (cost, i, j);
                }
            }
        }
        let (cost, i, j) = best;
        let (id_j, cj, nj) = active.remove(j);
        let (id_i, ci, ni) = active.remove(i);
        let total = ni + nj;
        let (nif, njf, tf) = (ni as f64, nj as f64, total as f64);
        let centroid: Vec<f64> = ci
            .iter()
            .zip(cj.iter())
            .map(|(x, y)| (x * nif + y * njf) / tf)
            .collect();
        merges.push(Merge {
            a: id_i,
            b: id_j,
            height: cost.sqrt(),
            size: total,
        });
        let new_id = n + merges.len() - 1;
        active.push((new_id, centroid, total));
    }
    merges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eigen_of_diagonal_matrix_is_sorted() {
        let m = [
            vec![1.0, 0.0, 0.0],
            vec![0.0, 5.0, 0.0],
            vec![0.0, 0.0, 3.0],
        ];
        let (vals, vecs) = jacobi_eigen(&m);
        assert!((vals[0] - 5.0).abs() < 1e-9);
        assert!((vals[1] - 3.0).abs() < 1e-9);
        assert!((vals[2] - 1.0).abs() < 1e-9);
        assert!((vecs[0][1].abs() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn eigen_of_2x2_symmetric() {
        let m = [vec![2.0, 1.0], vec![1.0, 2.0]];
        let (vals, _) = jacobi_eigen(&m);
        assert!((vals[0] - 3.0).abs() < 1e-9);
        assert!((vals[1] - 1.0).abs() < 1e-9);
    }
}
