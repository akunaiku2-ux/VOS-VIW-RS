//! T1-06 topic bubble map: seeded k-means over TF-IDF cosine similarity, the
//! top keywords of each cluster, and deterministic circle packing for the
//! bubble layout. Retrieval from OpenAlex is performed by the caller.

use crate::{DiscoveryError, DiscoveryResult, PaperId, SparseVector, cosine_sparse};
use res_model::SeededRng;
use std::collections::BTreeMap;

/// Upper bound on k-means refinement rounds (fixed for reproducibility).
const MAX_ITERATIONS: usize = 50;
/// Candidate directions tried per tangent position in the circle packing.
const ANGLE_STEPS: usize = 24;

fn bad<T>(message: impl Into<String>) -> DiscoveryResult<T> {
    Err(DiscoveryError::InvalidInput(message.into()))
}

/// Cluster documents by cosine similarity with a seeded k-means.
///
/// Initial centres: a seeded first document, then farthest-first (the document
/// least similar to every chosen centre, ties by identifier). This keeps the
/// result independent of accidental duplicate starts. Returns the cluster index
/// (`0..k`) of every document.
pub fn kmeans_cosine(
    vectors: &BTreeMap<PaperId, SparseVector>,
    k: usize,
    seed: u64,
) -> DiscoveryResult<BTreeMap<PaperId, usize>> {
    if k == 0 {
        return bad("k must be >= 1");
    }
    if k > vectors.len() {
        return bad("k must not exceed the number of documents");
    }
    let ids: Vec<&PaperId> = vectors.keys().collect();
    let n = ids.len();

    let mut rng = SeededRng::new(seed);
    let mut chosen: Vec<usize> = vec![(rng.next_u64() % n as u64) as usize];
    while chosen.len() < k {
        let mut best: Option<(usize, f64)> = None;
        for (i, id) in ids.iter().enumerate() {
            if chosen.contains(&i) {
                continue;
            }
            let nearest = chosen
                .iter()
                .map(|&c| cosine_sparse(&vectors[*id], &vectors[ids[c]]))
                .fold(f64::NEG_INFINITY, f64::max);
            if best.is_none_or(|(_, score)| nearest < score) {
                best = Some((i, nearest));
            }
        }
        let (pick, _) = best.ok_or_else(|| DiscoveryError::InvalidInput("no seed".into()))?;
        chosen.push(pick);
    }

    let mut centroids: Vec<SparseVector> =
        chosen.iter().map(|&i| vectors[ids[i]].clone()).collect();
    // `usize::MAX` marks "unassigned" so the first round always recomputes centroids.
    let mut assign: Vec<usize> = vec![usize::MAX; n];
    for _ in 0..MAX_ITERATIONS {
        let mut changed = false;
        for (slot, id) in assign.iter_mut().zip(&ids) {
            let mut best = 0usize;
            let mut best_sim = f64::NEG_INFINITY;
            for (c, centre) in centroids.iter().enumerate() {
                let sim = cosine_sparse(&vectors[*id], centre);
                if sim > best_sim {
                    best_sim = sim;
                    best = c;
                }
            }
            if *slot != best {
                *slot = best;
                changed = true;
            }
        }
        if !changed {
            break;
        }
        for (c, centre) in centroids.iter_mut().enumerate() {
            let mut sum: SparseVector = SparseVector::new();
            let mut members = 0usize;
            for (slot, id) in assign.iter().zip(&ids) {
                if *slot == c {
                    members += 1;
                    for (term, w) in &vectors[*id] {
                        *sum.entry(term.clone()).or_insert(0.0) += w;
                    }
                }
            }
            if members == 0 {
                continue;
            }
            let norm = sum.values().map(|w| w * w).sum::<f64>().sqrt();
            if norm > 0.0 {
                for w in sum.values_mut() {
                    *w /= norm;
                }
                *centre = sum;
            }
        }
    }

    Ok(ids
        .iter()
        .zip(&assign)
        .map(|(id, &c)| ((*id).clone(), c))
        .collect())
}

/// The `top` terms with the largest summed TF-IDF weight over `members`.
/// Ties are broken alphabetically so the output is deterministic.
pub fn cluster_keywords(
    vectors: &BTreeMap<PaperId, SparseVector>,
    members: &[PaperId],
    top: usize,
) -> Vec<String> {
    let mut weight: BTreeMap<&str, f64> = BTreeMap::new();
    for id in members {
        if let Some(vector) = vectors.get(id) {
            for (term, w) in vector {
                *weight.entry(term.as_str()).or_insert(0.0) += w;
            }
        }
    }
    let mut ranked: Vec<(&str, f64)> = weight.into_iter().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    ranked
        .into_iter()
        .take(top)
        .map(|(term, _)| term.to_string())
        .collect()
}

fn overlaps_any(
    x: f64,
    y: f64,
    r: f64,
    placed: &[usize],
    centres: &[(f64, f64)],
    radii: &[f64],
) -> bool {
    placed.iter().any(|&k| {
        let (kx, ky) = centres[k];
        let min_gap = radii[k] + r - 1e-9;
        let (dx, dy) = (x - kx, y - ky);
        dx * dx + dy * dy < min_gap * min_gap
    })
}

/// Deterministic, non-overlapping circle packing (greedy front placement).
///
/// Circles are placed largest first. The first sits at the origin; each next
/// circle is tangent to an already placed one, tested in 24 directions, and
/// takes the non-overlapping position closest to the origin. Returns the centre
/// of each circle in input order. Radii must be finite and `> 0`.
pub fn circle_pack(radii: &[f64]) -> DiscoveryResult<Vec<(f64, f64)>> {
    if radii.iter().any(|r| !(r.is_finite() && *r > 0.0)) {
        return bad("radii must be finite and > 0");
    }
    let mut order: Vec<usize> = (0..radii.len()).collect();
    order.sort_by(|&a, &b| radii[b].total_cmp(&radii[a]).then_with(|| a.cmp(&b)));

    let mut centres = vec![(0.0_f64, 0.0_f64); radii.len()];
    let mut placed: Vec<usize> = Vec::with_capacity(radii.len());
    for (rank, &i) in order.iter().enumerate() {
        let r = radii[i];
        if rank == 0 {
            placed.push(i);
            continue;
        }
        let mut best: Option<(f64, f64, f64)> = None;
        for &j in &placed {
            let (jx, jy) = centres[j];
            let reach = radii[j] + r;
            for step in 0..ANGLE_STEPS {
                let angle = std::f64::consts::TAU * step as f64 / ANGLE_STEPS as f64;
                let (x, y) = (jx + reach * angle.cos(), jy + reach * angle.sin());
                if overlaps_any(x, y, r, &placed, &centres, radii) {
                    continue;
                }
                let d2 = x * x + y * y;
                if best.is_none_or(|(b, _, _)| d2 < b) {
                    best = Some((d2, x, y));
                }
            }
        }
        let (x, y) = match best {
            Some((_, x, y)) => (x, y),
            None => {
                // Fallback: append to the right of everything placed so far.
                let right = placed
                    .iter()
                    .map(|&k| centres[k].0 + radii[k])
                    .fold(f64::NEG_INFINITY, f64::max);
                (right + r, 0.0)
            }
        };
        centres[i] = (x, y);
        placed.push(i);
    }
    Ok(centres)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_of(pairs: &[(&str, f64)]) -> SparseVector {
        pairs.iter().map(|(t, w)| (t.to_string(), *w)).collect()
    }

    #[test]
    fn kmeans_separates_two_obvious_topics() -> DiscoveryResult<()> {
        let mut vectors: BTreeMap<PaperId, SparseVector> = BTreeMap::new();
        vectors.insert("a1".into(), vec_of(&[("x", 1.0)]));
        vectors.insert("a2".into(), vec_of(&[("x", 1.0)]));
        vectors.insert("b1".into(), vec_of(&[("y", 1.0)]));
        vectors.insert("b2".into(), vec_of(&[("y", 1.0)]));
        for seed in [1_u64, 7, 99] {
            let labels = kmeans_cosine(&vectors, 2, seed)?;
            assert_eq!(labels["a1"], labels["a2"]);
            assert_eq!(labels["b1"], labels["b2"]);
            assert_ne!(labels["a1"], labels["b1"]);
        }
        assert_eq!(
            kmeans_cosine(&vectors, 2, 7)?,
            kmeans_cosine(&vectors, 2, 7)?
        );
        assert!(kmeans_cosine(&vectors, 0, 1).is_err());
        assert!(kmeans_cosine(&vectors, 5, 1).is_err());
        Ok(())
    }

    #[test]
    fn keywords_rank_by_summed_weight_then_alphabetically() {
        let mut vectors: BTreeMap<PaperId, SparseVector> = BTreeMap::new();
        vectors.insert("a".into(), vec_of(&[("x", 0.6), ("y", 0.8)]));
        vectors.insert("b".into(), vec_of(&[("x", 1.0)]));
        let members = ["a".to_string(), "b".to_string()];
        assert_eq!(cluster_keywords(&vectors, &members, 1), ["x"]);
        assert_eq!(cluster_keywords(&vectors, &members, 2), ["x", "y"]);
        assert!(cluster_keywords(&vectors, &["missing".to_string()], 3).is_empty());
    }

    #[test]
    fn circle_pack_has_no_overlaps() -> DiscoveryResult<()> {
        let radii: Vec<f64> = (0..30).map(|i| 1.0 + f64::from(i % 4) * 0.5).collect();
        let centres = circle_pack(&radii)?;
        assert_eq!(centres.len(), radii.len());
        for (i, (ci, ri)) in centres.iter().zip(&radii).enumerate() {
            for (j, (cj, rj)) in centres.iter().zip(&radii).enumerate().skip(i + 1) {
                let (dx, dy) = (ci.0 - cj.0, ci.1 - cj.1);
                let dist = (dx * dx + dy * dy).sqrt();
                assert!(dist >= ri + rj - 1e-6, "overlap {i} {j}");
            }
        }
        Ok(())
    }

    #[test]
    fn two_equal_circles_touch_and_bad_radii_fail() -> DiscoveryResult<()> {
        let centres = circle_pack(&[1.0, 1.0])?;
        assert_eq!(centres[0], (0.0, 0.0));
        let dist = (centres[1].0.powi(2) + centres[1].1.powi(2)).sqrt();
        assert!((dist - 2.0).abs() < 1e-6);
        assert!(circle_pack(&[1.0, 0.0]).is_err());
        assert!(circle_pack(&[f64::NAN]).is_err());
        Ok(())
    }
}
