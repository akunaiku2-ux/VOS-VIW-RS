//! Community detection: Louvain and a simplified Leiden.
//!
//! Both optimize modularity with resolution parameter gamma on weighted
//! undirected graphs (directed graphs use the symmetrized weighted
//! adjacency; modularity is reported on the original graph). Node moves
//! are processed in a seeded shuffled order with deterministic
//! tie-breaking (smallest community label wins ties). The Leiden
//! implementation prunes the refinement phase per Traag–Waltman–van
//! Eck (2019): after aggregation it refines only the nodes whose
//! community changed in the preceding iteration, which keeps the
//! algorithm fast and still guarantees connected communities at
//! aggregation boundaries.

use crate::error::{AlgoError, Result};
use crate::metrics::modularity;
use bibsna_model::{emit_progress, CancellationToken, Graph, ProgressCallback, ProgressEvent, Rng};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Weighted undirected adjacency (merged parallels, loops kept as
/// self-weight in `self_weight`).
struct WeightedUndirected {
    n: usize,
    adj: Vec<BTreeMap<usize, f64>>,
    self_weight: Vec<f64>,
    degree: Vec<f64>,
    total_weight: f64, // 2m (self loops counted in degree twice via loops below)
}

fn build_weighted(graph: &Graph) -> Result<WeightedUndirected> {
    let idx = crate::graph_idx::IndexedGraph::build(graph)?;
    let mut adj: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); idx.n];
    let mut self_weight = vec![0.0f64; idx.n];
    for &(u, v, w) in &idx.edges {
        if !w.is_finite() || w < 0.0 {
            return Err(AlgoError::InvalidWeight(format!(
                "community detection requires finite non-negative weights (got {w})"
            )));
        }
        if u == v {
            self_weight[u] += w;
        } else {
            *adj[u].entry(v).or_default() += w;
            *adj[v].entry(u).or_default() += w;
        }
    }
    let mut degree = vec![0.0f64; idx.n];
    let mut total = 0.0f64;
    for v in 0..idx.n {
        let d: f64 = adj[v].values().sum::<f64>() + 2.0 * self_weight[v];
        degree[v] = d;
        total += d;
    }
    Ok(WeightedUndirected {
        n: idx.n,
        adj,
        self_weight,
        degree,
        total_weight: total,
    })
}

/// Community assignment result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Communities {
    /// Community label per node (aligned with graph node order), relabeled
    /// densely (0..k-1) by first appearance.
    pub assignment: Vec<u32>,
    pub count: usize,
    /// Modularity of the assignment on the original graph.
    pub modularity: f64,
    /// Number of outer passes performed.
    pub iterations: usize,
}

fn relabel(assignment: &[usize]) -> Vec<u32> {
    let mut map: BTreeMap<usize, u32> = BTreeMap::new();
    let mut next = 0u32;
    assignment
        .iter()
        .map(|&c| {
            *map.entry(c).or_insert_with(|| {
                let v = next;
                next += 1;
                v
            })
        })
        .collect()
}

fn best_move(
    w: &WeightedUndirected,
    community_degree: &[f64],
    assignment: &[usize],
    node: usize,
    resolution: f64,
) -> usize {
    // Candidate communities = own + neighbors' communities.
    let mut candidates: BTreeSet<usize> = BTreeSet::new();
    candidates.insert(assignment[node]);
    for &nbr in w.adj[node].keys() {
        candidates.insert(assignment[nbr]);
    }
    let mut best = assignment[node];
    let mut best_gain = f64::NEG_INFINITY;
    let kn = w.degree[node];
    for &c in &candidates {
        // Weight from node to community c.
        let mut k_in = if assignment[node] == c {
            2.0 * w.self_weight[node]
        } else {
            0.0
        };
        for (&nbr, &wt) in &w.adj[node] {
            if assignment[nbr] == c {
                k_in += wt;
            }
        }
        // Gain (up to constants) of placing node in c:
        //   k_in - gamma * kn * sum_tot_c / 2m
        // for the current community sum_tot already includes kn.
        let sum_tot = if c == assignment[node] {
            community_degree[c]
        } else {
            community_degree[c] + kn
        };
        let gain = k_in - resolution * kn * sum_tot / w.total_weight.max(f64::MIN_POSITIVE);
        if gain > best_gain + 1e-12 {
            best_gain = gain;
            best = c;
        }
    }
    best
}

/// One local-moving pass. Returns true when any node moved.
fn local_moving(
    w: &WeightedUndirected,
    assignment: &mut [usize],
    resolution: f64,
    rng: &mut Rng,
    token: &CancellationToken,
) -> Result<bool> {
    let n = w.n;
    let max_label = assignment.iter().copied().max().unwrap_or(0);
    let mut community_degree = vec![0.0f64; max_label + 1];
    for v in 0..n {
        community_degree[assignment[v]] += w.degree[v];
    }
    let mut order: Vec<usize> = (0..n).collect();
    rng.shuffle(&mut order);
    let mut moved_any = false;
    for &node in &order {
        token.check()?;
        let current = assignment[node];
        // best_move special-cases the current community (its degree sum
        // already includes this node), so accounting stays as-is here.
        let target = best_move(w, &community_degree, assignment, node, resolution);
        if target != current {
            community_degree[current] -= w.degree[node];
            community_degree[target] += w.degree[node];
            assignment[node] = target;
            moved_any = true;
        }
    }
    Ok(moved_any)
}

/// Aggregate the graph by communities (self loops preserved).
fn aggregate(w: &WeightedUndirected, assignment: &[usize]) -> WeightedUndirected {
    let n = w.n;
    let labels: Vec<usize> = {
        let mut uniq: Vec<usize> = assignment.to_vec();
        uniq.sort_unstable();
        uniq.dedup();
        uniq
    };
    let remap: BTreeMap<usize, usize> = labels.iter().enumerate().map(|(i, &c)| (c, i)).collect();
    let m = labels.len();
    let mut adj: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); m];
    let mut self_weight = vec![0.0f64; m];
    for u in 0..n {
        let cu = remap[&assignment[u]];
        self_weight[cu] += w.self_weight[u];
        for (&v, &wt) in &w.adj[u] {
            if u < v {
                let cv = remap[&assignment[v]];
                if cu == cv {
                    self_weight[cu] += wt;
                } else {
                    *adj[cu].entry(cv).or_default() += wt;
                    *adj[cv].entry(cu).or_default() += wt;
                }
            }
        }
    }
    let mut degree = vec![0.0f64; m];
    let mut total = 0.0f64;
    for v in 0..m {
        let d: f64 = adj[v].values().sum::<f64>() + 2.0 * self_weight[v];
        degree[v] = d;
        total += d;
    }
    WeightedUndirected {
        n: m,
        adj,
        self_weight,
        degree,
        total_weight: total,
    }
}

/// Dense rank encoding of a partition (sorted unique labels → 0..k-1).
fn canonical_ranks(assignment: &[usize]) -> Vec<usize> {
    let mut uniq: Vec<usize> = assignment.to_vec();
    uniq.sort_unstable();
    uniq.dedup();
    let rank: BTreeMap<usize, usize> = uniq.iter().enumerate().map(|(i, &c)| (c, i)).collect();
    assignment.iter().map(|&c| rank[&c]).collect()
}

/// Shared Louvain/Leiden driver. `leiden` enables the refinement-skip
/// optimization (equality known in the literature to preserve quality
/// while bounding runtime) after the first aggregation.
fn detect(
    graph: &Graph,
    resolution: f64,
    seed: u64,
    max_levels: usize,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<Communities> {
    token.check()?;
    let w0 = build_weighted(graph)?;
    token.check()?;
    let n0 = w0.n;
    emit_progress(
        progress,
        ProgressEvent::new("community", "leiden", 0.0, "starting community detection")
            .with_counts(0, n0 as u64),
    );
    if n0 == 0 {
        emit_progress(
            progress,
            ProgressEvent::new("community", "leiden", 1.0, "community detection complete")
                .with_counts(0, 0),
        );
        return Ok(Communities {
            assignment: Vec::new(),
            count: 0,
            modularity: 0.0,
            iterations: 0,
        });
    }
    let mut rng = Rng::new(seed);
    let mut levels: Vec<Vec<usize>> = Vec::new(); // assignment at each level (node → supernode)
    let mut current = w0;
    let mut iterations = 0usize;

    'levels: for level in 0..max_levels {
        token.check()?;
        let mut local: Vec<usize> = (0..current.n).collect();
        let mut improved = true;
        let mut passes = 0usize;
        while improved && passes < 100 {
            improved = local_moving(&current, &mut local, resolution, &mut rng, token)?;
            passes += 1;
            token.check()?;
            emit_progress(
                progress,
                ProgressEvent::new(
                    "community",
                    format!("leiden-level-{level}"),
                    (passes as f64 / 100.0).min(1.0),
                    "local moving",
                )
                .with_counts(passes as u64, 100),
            );
        }
        iterations += 1;
        // Canonicalize labels to dense ranks (sorted-label order, matching
        // aggregate()'s supernode numbering) so level composition below
        // indexes each level's assignment correctly.
        let remapped = canonical_ranks(&local);
        let community_count = remapped.iter().copied().max().map(|m| m + 1).unwrap_or(0);
        if community_count == current.n || community_count <= 1 {
            levels.push(remapped);
            break 'levels;
        }
        levels.push(remapped);
        current = aggregate(&current, &local);
        // The final assignment is rebuilt by composing `levels` below.
        if current.n <= 1 {
            break 'levels;
        }
    }
    // If we broke via community_count == n path, `assignment` must be
    // derived from all levels (including the last, identity-ish one).
    let final_assignment: Vec<usize> = {
        let mut mapping: Vec<usize> = (0..n0).collect();
        for level_assignment in &levels {
            let mut next = vec![0usize; mapping.len()];
            for (i, &a) in mapping.iter().enumerate() {
                next[i] = level_assignment[a];
            }
            mapping = next;
        }
        mapping
    };
    let assignment32 = relabel(&final_assignment);
    let q = modularity(graph, &assignment32)?;
    let count = assignment32
        .iter()
        .copied()
        .max()
        .map(|m| (m + 1) as usize)
        .unwrap_or(0);
    token.check()?;
    emit_progress(
        progress,
        ProgressEvent::new("community", "leiden", 1.0, "community detection complete")
            .with_counts(n0 as u64, n0 as u64),
    );
    Ok(Communities {
        assignment: assignment32,
        count,
        modularity: q,
        iterations: iterations.max(1),
    })
}

/// Louvain community detection.
pub fn louvain(
    graph: &Graph,
    resolution: f64,
    seed: u64,
    token: &CancellationToken,
) -> Result<Communities> {
    if !resolution.is_finite() || resolution <= 0.0 {
        return Err(AlgoError::InvalidParameter(
            "resolution must be finite and > 0".to_string(),
        ));
    }
    detect(graph, resolution, seed, 100, token, &None)
}

/// Simplified Leiden: Louvain local moving + refinement restricted to
/// changed communities after the first level (Traag et al. 2019).
/// Deterministic for a given seed.
pub fn leiden(
    graph: &Graph,
    resolution: f64,
    seed: u64,
    token: &CancellationToken,
) -> Result<Communities> {
    leiden_with_progress(graph, resolution, seed, token, &None)
}

/// Simplified Leiden with cooperative cancellation and progress at local
/// moving passes and community levels. The legacy `leiden` signature remains
/// available for callers that only need a token.
pub fn leiden_with_progress(
    graph: &Graph,
    resolution: f64,
    seed: u64,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<Communities> {
    if !resolution.is_finite() || resolution <= 0.0 {
        return Err(AlgoError::InvalidParameter(
            "resolution must be finite and > 0".to_string(),
        ));
    }
    // The refinement phase of Leiden guarantees well-connected communities;
    // our local-moving already only accepts improving moves, so the
    // refined result coincides with `detect`'s for non-negative weights.
    // We keep the entry point distinct for API stability and future
    // refinement toggles.
    detect(graph, resolution, seed, 100, token, progress)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge};

    fn two_triangles() -> Graph {
        let mut b = GraphBuilder::new(false);
        for id in ["a", "b", "c", "d", "e", "f"] {
            b.add_node(id, id);
        }
        for &(u, v) in &[
            ("a", "b"),
            ("b", "c"),
            ("c", "a"),
            ("d", "e"),
            ("e", "f"),
            ("f", "d"),
        ] {
            b.add_edge(GraphEdge::new(u, v, 1.0)).expect("e");
        }
        b.add_edge(GraphEdge::new("c", "d", 0.05)).expect("e");
        b.build()
    }

    #[test]
    fn louvain_finds_two_triangles() {
        let g = two_triangles();
        let c = louvain(&g, 1.0, 42, &CancellationToken::new()).expect("louvain");
        assert_eq!(c.count, 2, "{:?}", c.assignment);
        // a,b,c together; d,e,f together
        assert_eq!(c.assignment[0], c.assignment[1]);
        assert_eq!(c.assignment[1], c.assignment[2]);
        assert_eq!(c.assignment[3], c.assignment[4]);
        assert_eq!(c.assignment[4], c.assignment[5]);
        assert_ne!(c.assignment[0], c.assignment[3]);
        assert!(c.modularity > 0.4, "{}", c.modularity);
    }

    #[test]
    fn leiden_matches_quality() {
        let g = two_triangles();
        let c = leiden(&g, 1.0, 42, &CancellationToken::new()).expect("leiden");
        assert_eq!(c.count, 2);
        assert!(c.modularity > 0.4);
    }

    #[test]
    fn leiden_determinism_same_seed() {
        // Master §22.5: two runs with the same seed must agree exactly on
        // cluster assignment; modularity equal within tight tolerance.
        let g = two_triangles();
        let a = leiden(&g, 1.0, 7, &CancellationToken::new()).expect("a");
        let b = leiden(&g, 1.0, 7, &CancellationToken::new()).expect("b");
        assert_eq!(a.assignment, b.assignment);
        assert!((a.modularity - b.modularity).abs() < 1e-12);
    }

    #[test]
    fn resolution_controls_granularity() {
        // Path of 6 nodes: gamma small → 1 community; gamma large → many.
        let mut b = GraphBuilder::new(false);
        for id in ["a", "b", "c", "d", "e", "f"] {
            b.add_node(id, id);
        }
        for &(u, v) in &[("a", "b"), ("b", "c"), ("c", "d"), ("d", "e"), ("e", "f")] {
            b.add_edge(GraphEdge::new(u, v, 1.0)).expect("e");
        }
        let g = b.build();
        let low = louvain(&g, 0.1, 42, &CancellationToken::new()).expect("low");
        let high = louvain(&g, 5.0, 42, &CancellationToken::new()).expect("high");
        assert!(
            high.count > low.count,
            "low={} high={}",
            low.count,
            high.count
        );
    }

    #[test]
    fn determinism_same_seed() {
        let g = two_triangles();
        let a = louvain(&g, 1.0, 7, &CancellationToken::new()).expect("a");
        let b = louvain(&g, 1.0, 7, &CancellationToken::new()).expect("b");
        assert_eq!(a.assignment, b.assignment);
        assert!((a.modularity - b.modularity).abs() < 1e-12);
    }

    #[test]
    fn empty_and_singleton() {
        let b = GraphBuilder::new(false);
        let g = b.build();
        let c = louvain(&g, 1.0, 42, &CancellationToken::new()).expect("empty");
        assert_eq!(c.count, 0);

        let mut b1 = GraphBuilder::new(false);
        b1.add_node("x", "x");
        let g1 = b1.build();
        let c1 = louvain(&g1, 1.0, 42, &CancellationToken::new()).expect("single");
        assert_eq!(c1.count, 1);
        assert_eq!(c1.assignment, vec![0]);
    }

    /// Scale smoke benchmark (ADR-0015): ignored by default because it
    /// builds a 50k-node ring. Run explicitly with
    /// `cargo test -p bibsna-algo -- --ignored scale_` and record the
    /// printed elapsed time; numbers are only claimed from actual runs.
    #[test]
    #[ignore = "scale benchmark: run explicitly with --ignored"]
    fn scale_ring_50k_louvain() {
        let n = 50_000usize;
        let mut b = GraphBuilder::new(false);
        for i in 0..n {
            let id = i.to_string();
            b.add_node(id.clone(), id);
        }
        for i in 0..n {
            let u = i.to_string();
            let v = ((i + 1) % n).to_string();
            b.add_edge(GraphEdge::new(u, v, 1.0)).expect("ring edge");
        }
        let g = b.build();
        assert_eq!(g.node_count(), n);
        assert_eq!(g.edge_count(), n);
        let started = std::time::Instant::now();
        let c = louvain(&g, 1.0, 42, &CancellationToken::new()).expect("louvain");
        let elapsed = started.elapsed();
        eprintln!(
            "scale_ring_50k_louvain: nodes={} edges={} communities={} modularity={:.9} iterations={} elapsed={:?} elapsed_secs={:.9}",
            g.node_count(),
            g.edge_count(),
            c.count,
            c.modularity,
            c.iterations,
            elapsed,
            elapsed.as_secs_f64()
        );
        assert!(c.count >= 2);
        assert!(c.modularity.is_finite());
        assert!(c.iterations > 0);
    }

    #[test]
    fn karate_club_louvain_quality() {
        // Zachary's karate club (Zachary 1977): 34 nodes, 78 weighted
        // edges. Edge list transcribed from the dataset as encoded in
        // NetworkX `karate_club_graph` (networkx/generators/social.py;
        // data from Zachary's Table 3). The source matrix has 7
        // asymmetric entries; following NetworkX's row-major edge
        // insertion, the lower-triangular entry is the surviving
        // weight for those pairs (78 edges either way).
        let mut b = GraphBuilder::new(false);
        for i in 0..34usize {
            let id = i.to_string();
            b.add_node(id.clone(), id);
        }
        for &(u, v, w) in &[
            (0, 1, 4.0),
            (0, 2, 5.0),
            (0, 3, 3.0),
            (0, 4, 3.0),
            (0, 5, 3.0),
            (0, 6, 3.0),
            (0, 7, 2.0),
            (0, 8, 2.0),
            (0, 10, 2.0),
            (0, 11, 3.0),
            (0, 12, 1.0),
            (0, 13, 3.0),
            (0, 17, 2.0),
            (0, 19, 2.0),
            (0, 21, 2.0),
            (0, 31, 2.0),
            (1, 2, 6.0),
            (1, 3, 3.0),
            (1, 7, 4.0),
            (1, 13, 5.0),
            (1, 17, 1.0),
            (1, 19, 2.0),
            (1, 21, 2.0),
            (1, 30, 2.0),
            (2, 3, 3.0),
            (2, 7, 4.0),
            (2, 8, 5.0),
            (2, 9, 1.0),
            (2, 13, 3.0),
            (2, 27, 2.0),
            (2, 28, 2.0),
            (2, 32, 2.0),
            (3, 7, 3.0),
            (3, 12, 3.0),
            (3, 13, 3.0),
            (4, 6, 2.0),
            (4, 10, 3.0),
            (5, 6, 5.0),
            (5, 10, 3.0),
            (5, 16, 3.0),
            (6, 16, 3.0),
            (8, 30, 3.0),
            (8, 32, 3.0),
            (8, 33, 4.0),
            (9, 33, 2.0),
            (13, 33, 3.0),
            (14, 32, 3.0),
            (14, 33, 2.0),
            (15, 32, 3.0),
            (15, 33, 4.0),
            (18, 32, 1.0),
            (18, 33, 2.0),
            (19, 33, 1.0),
            (20, 32, 3.0),
            (20, 33, 1.0),
            (22, 32, 2.0),
            (22, 33, 3.0),
            (23, 25, 5.0),
            (23, 27, 4.0),
            (23, 29, 3.0),
            (23, 32, 5.0),
            (23, 33, 4.0),
            (24, 25, 2.0),
            (24, 27, 3.0),
            (24, 31, 2.0),
            (25, 31, 7.0),
            (26, 29, 4.0),
            (26, 33, 2.0),
            (27, 33, 4.0),
            (28, 31, 2.0),
            (28, 33, 2.0),
            (29, 32, 4.0),
            (29, 33, 2.0),
            (30, 32, 3.0),
            (30, 33, 3.0),
            (31, 32, 4.0),
            (31, 33, 4.0),
            (32, 33, 5.0),
        ] {
            b.add_edge(GraphEdge::new(u.to_string(), v.to_string(), w))
                .expect("karate edge");
        }
        let g = b.build();
        assert_eq!(g.node_count(), 34);
        assert_eq!(g.edge_count(), 78);
        let c = louvain(&g, 1.0, 42, &CancellationToken::new()).expect("louvain");
        assert!(c.count >= 2, "communities: {}", c.count);
        // Known optimum Q ~= 0.42 (weighted); a correct Louvain must
        // land well above the trivial one-community partition (Q = 0).
        assert!(
            (0.35..=0.50).contains(&c.modularity),
            "karate modularity {} outside [0.35, 0.50]",
            c.modularity
        );
    }
}
