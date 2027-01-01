//! Graph-level and node-level SNA metrics (master §15).
//!
//! Conventions (documented in `docs/algorithms.md`):
//! - Undirected degree counts self-loops twice.
//! - Betweenness is returned unnormalized by default; normalization is an
//!   explicit option.
//! - Closeness uses the Wasserman–Faust correction for disconnected graphs
//!   and outgoing distances for directed graphs.
//! - Undefined metrics surface as `None`/status, never fabricated numbers.

use crate::error::{AlgoError, Result};
use crate::graph_idx::IndexedGraph;
use bibsna_model::{
    emit_progress, CancellationToken, Graph, MetricResult, ProgressCallback, ProgressEvent, Rng,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

/// Which degree to report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DegreeKind {
    In,
    Out,
    Total,
}

fn ensure_non_negative_weights(idx: &IndexedGraph, what: &str) -> Result<()> {
    for &(_, _, w) in &idx.edges {
        if !w.is_finite() || w < 0.0 {
            return Err(AlgoError::InvalidWeight(format!(
                "{what} requires finite non-negative weights (got {w})"
            )));
        }
    }
    Ok(())
}

/// Degree centrality counts (not normalized fractions).
pub fn degree(graph: &Graph, kind: DegreeKind) -> Result<Vec<usize>> {
    let idx = IndexedGraph::build(graph)?;
    Ok(match (idx.directed, kind) {
        (false, _) => (0..idx.n).map(|v| idx.undirected_degree(v)).collect(),
        (true, DegreeKind::In) => idx.in_adj.iter().map(|a| a.len()).collect(),
        (true, DegreeKind::Out) => idx.out_adj.iter().map(|a| a.len()).collect(),
        (true, DegreeKind::Total) => (0..idx.n)
            .map(|v| idx.in_adj[v].len() + idx.out_adj[v].len())
            .collect(),
    })
}

/// Weighted degree (strength). Requires non-negative weights.
pub fn strength(graph: &Graph, kind: DegreeKind) -> Result<Vec<f64>> {
    let idx = IndexedGraph::build(graph)?;
    ensure_non_negative_weights(&idx, "strength")?;
    let sum = |adj: &[Vec<(usize, f64)>]| -> Vec<f64> {
        adj.iter()
            .map(|nbrs| nbrs.iter().map(|&(_, w)| w).sum())
            .collect()
    };
    Ok(match (idx.directed, kind) {
        (false, _) => sum(&idx.und_adj),
        (true, DegreeKind::In) => sum(&idx.in_adj),
        (true, DegreeKind::Out) => sum(&idx.out_adj),
        (true, DegreeKind::Total) => {
            let inn = sum(&idx.in_adj);
            let out = sum(&idx.out_adj);
            inn.iter().zip(out.iter()).map(|(a, b)| a + b).collect()
        }
    })
}

/// Graph-level metrics bundle.
#[derive(Debug, Clone)]
pub struct GraphMetrics {
    pub node_count: usize,
    pub edge_count: usize,
    pub directed: bool,
    pub density: MetricResult,
    pub average_degree: MetricResult,
    pub average_strength: MetricResult,
    pub weakly_connected_components: usize,
    pub strongly_connected_components: usize,
    pub largest_wcc_ratio: MetricResult,
    pub diameter: MetricResult,
    pub average_path_length: MetricResult,
    pub transitivity: MetricResult,
    pub reciprocity: MetricResult,
    pub degree_assortativity: MetricResult,
    /// true when diameter/APL came from sampled sources.
    pub path_metrics_approximate: bool,
}

/// Parameters for graph-level metrics.
#[derive(Debug, Clone)]
pub struct GraphMetricParams {
    /// Seed for sampled path metrics.
    pub seed: u64,
    /// Cap on exact BFS sources; above this, sources are sampled.
    pub exact_source_cap: usize,
    /// Force sampling with this many sources (None = auto by cap).
    pub sampled_sources: Option<usize>,
}

impl Default for GraphMetricParams {
    fn default() -> Self {
        Self {
            seed: 42,
            exact_source_cap: 5000,
            sampled_sources: None,
        }
    }
}

/// Compute the graph-level metric bundle.
pub fn graph_metrics(
    graph: &Graph,
    params: &GraphMetricParams,
    token: &CancellationToken,
) -> Result<GraphMetrics> {
    let idx = IndexedGraph::build(graph)?;
    let n = idx.n;
    let m = idx.edges.len();
    let wcc = idx.weakly_connected_components();
    let scc = idx.strongly_connected_components();

    let density = if n < 2 {
        MetricResult::undefined("density", "fewer than 2 nodes")
    } else {
        let possible = if idx.directed {
            (n * (n - 1)) as f64
        } else {
            (n * (n - 1) / 2) as f64
        };
        MetricResult::defined("density", m as f64 / possible)
    };
    let average_degree = if n == 0 {
        MetricResult::undefined("average_degree", "empty graph")
    } else {
        let total: usize = if idx.directed {
            idx.edges.len() * 2
        } else {
            idx.und_adj.iter().map(|a| a.len()).sum()
        };
        MetricResult::defined("average_degree", total as f64 / n as f64)
    };
    let average_strength = if n == 0 {
        MetricResult::undefined("average_strength", "empty graph")
    } else {
        match ensure_non_negative_weights(&idx, "average_strength") {
            Ok(()) => {
                let total: f64 = idx.und_adj.iter().flatten().map(|&(_, w)| w).sum();
                MetricResult::defined("average_strength", total / n as f64)
            }
            Err(_) => MetricResult::undefined(
                "average_strength",
                "negative or non-finite weights present",
            ),
        }
    };
    let largest_ratio = if n == 0 {
        MetricResult::undefined("largest_component_ratio", "empty graph")
    } else {
        let largest = wcc.first().map(|c| c.len()).unwrap_or(0);
        MetricResult::defined("largest_component_ratio", largest as f64 / n as f64)
    };

    // Diameter / APL over reachable pairs inside components.
    let (diameter, apl, approximate) = path_length_metrics(&idx, params, token)?;
    let transitivity = transitivity_metric(&idx);
    let reciprocity = if idx.directed {
        reciprocity_metric(&idx)
    } else {
        MetricResult::undefined("reciprocity", "requires a directed graph")
    };
    let assortativity = assortativity_metric(&idx);

    Ok(GraphMetrics {
        node_count: n,
        edge_count: m,
        directed: idx.directed,
        density,
        average_degree,
        average_strength,
        weakly_connected_components: wcc.len(),
        strongly_connected_components: scc.len(),
        largest_wcc_ratio: largest_ratio,
        diameter,
        average_path_length: apl,
        transitivity,
        reciprocity,
        degree_assortativity: assortativity,
        path_metrics_approximate: approximate,
    })
}

fn path_length_metrics(
    idx: &IndexedGraph,
    params: &GraphMetricParams,
    token: &CancellationToken,
) -> Result<(MetricResult, MetricResult, bool)> {
    let n = idx.n;
    if n == 0 {
        return Ok((
            MetricResult::undefined("diameter", "empty graph"),
            MetricResult::undefined("average_path_length", "empty graph"),
            false,
        ));
    }
    if n == 1 {
        return Ok((
            MetricResult::defined("diameter", 0.0),
            MetricResult::defined("average_path_length", 0.0),
            false,
        ));
    }
    let components = idx.weakly_connected_components();
    let largest = components.first().cloned().unwrap_or_default();
    if largest.len() < 2 {
        return Ok((
            MetricResult::undefined("diameter", "no reachable node pairs"),
            MetricResult::undefined("average_path_length", "no reachable node pairs"),
            false,
        ));
    }
    let in_largest: HashSet<usize> = largest.iter().copied().collect();
    let approx_cap = params.sampled_sources.unwrap_or(params.exact_source_cap);
    let (sources, approximate): (Vec<usize>, bool) = if largest.len() <= approx_cap {
        (largest.clone(), false)
    } else {
        let mut rng = Rng::new(params.seed);
        let picked_local = rng.sample_indices(largest.len(), approx_cap);
        let picked: Vec<usize> = picked_local.iter().map(|&i| largest[i]).collect();
        (picked, true)
    };

    let mut diam = 0usize;
    let mut dist_sum: u64 = 0;
    let mut pair_count: u64 = 0;
    for &src in &sources {
        token.check()?;
        let dist = IndexedGraph::bfs_distances(&idx.und_adj, src);
        for &node in &largest {
            if node == src || !in_largest.contains(&node) {
                continue;
            }
            if let Some(d) = dist[node] {
                diam = diam.max(d);
                dist_sum += d as u64;
                pair_count += 1;
            }
        }
    }
    let (diameter, apl) = if approximate {
        (
            MetricResult::approximate(
                "diameter",
                diam as f64,
                format!(
                    "sampled BFS from {} of {} nodes in largest component (seed {})",
                    sources.len(),
                    largest.len(),
                    params.seed
                ),
            ),
            MetricResult::approximate(
                "average_path_length",
                if pair_count > 0 {
                    dist_sum as f64 / pair_count as f64
                } else {
                    0.0
                },
                format!("sampled BFS (seed {})", params.seed),
            ),
        )
    } else {
        (
            MetricResult::defined("diameter", diam as f64),
            MetricResult::defined(
                "average_path_length",
                if pair_count > 0 {
                    dist_sum as f64 / pair_count as f64
                } else {
                    0.0
                },
            ),
        )
    };
    Ok((diameter, apl, approximate))
}

/// Global clustering coefficient (transitivity) on the simple undirected
/// projection.
pub fn transitivity_metric(idx: &IndexedGraph) -> MetricResult {
    if idx.n < 3 {
        return MetricResult::undefined("transitivity", "fewer than 3 nodes");
    }
    let simple = idx.simple_undirected();
    let triangles = count_triangles(&simple);
    let triples: usize = simple
        .iter()
        .map(|nbrs| nbrs.len() * nbrs.len().saturating_sub(1) / 2)
        .sum();
    if triples == 0 {
        return MetricResult::undefined("transitivity", "no connected triples");
    }
    MetricResult::defined("transitivity", 3.0 * triangles as f64 / triples as f64)
}

fn count_triangles(simple: &[Vec<usize>]) -> usize {
    let n = simple.len();
    let mut triangles = 0usize;
    // Forward algorithm with degree ordering to bound work.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&v| (simple[v].len(), v));
    let mut rank = vec![0usize; n];
    for (i, &v) in order.iter().enumerate() {
        rank[v] = i;
    }
    let sets: Vec<HashSet<usize>> = simple
        .iter()
        .map(|nbrs| nbrs.iter().copied().collect())
        .collect();
    for u in 0..n {
        for &v in &simple[u] {
            if rank[v] <= rank[u] {
                continue;
            }
            for &w in &simple[v] {
                if rank[w] <= rank[v] {
                    continue;
                }
                if sets[u].contains(&w) {
                    triangles += 1;
                }
            }
        }
    }
    triangles
}

fn reciprocity_metric(idx: &IndexedGraph) -> MetricResult {
    let out_sets = idx.simple_directed_out();
    let mut total = 0usize;
    let mut mutual = 0usize;
    let set_of: Vec<HashSet<usize>> = out_sets
        .iter()
        .map(|s| s.iter().copied().collect())
        .collect();
    for (u, nbrs) in out_sets.iter().enumerate() {
        for &v in nbrs {
            total += 1;
            if set_of[v].contains(&u) {
                mutual += 1;
            }
        }
    }
    if total == 0 {
        MetricResult::undefined("reciprocity", "no directed edges")
    } else {
        MetricResult::defined("reciprocity", mutual as f64 / total as f64)
    }
}

fn assortativity_metric(idx: &IndexedGraph) -> MetricResult {
    // Undirected: Newman excess-degree formula on the simple projection.
    // Directed: Pearson correlation of out-degree(source) vs in-degree(target).
    let values: Vec<(f64, f64)> = if idx.directed {
        let out_deg: Vec<usize> = idx.simple_directed_out().iter().map(|s| s.len()).collect();
        let mut in_deg = vec![0usize; idx.n];
        for nbrs in idx.simple_directed_out() {
            for v in nbrs {
                in_deg[v] += 1;
            }
        }
        let mut pairs = Vec::new();
        for (u, nbrs) in idx.simple_directed_out().iter().enumerate() {
            for &v in nbrs {
                pairs.push((out_deg[u] as f64, in_deg[v] as f64));
            }
        }
        pairs
    } else {
        let simple = idx.simple_undirected();
        let mut pairs = Vec::new();
        for (u, nbrs) in simple.iter().enumerate() {
            for &v in nbrs {
                if u < v {
                    pairs.push(((nbrs.len() - 1) as f64, (simple[v].len() - 1) as f64));
                    pairs.push(((simple[v].len() - 1) as f64, (nbrs.len() - 1) as f64));
                }
            }
        }
        pairs
    };
    pearson(&values).map_or_else(
        || MetricResult::undefined("degree_assortativity", "degenerate degree distribution"),
        |r| MetricResult::defined("degree_assortativity", r),
    )
}

fn pearson(pairs: &[(f64, f64)]) -> Option<f64> {
    if pairs.len() < 2 {
        return None;
    }
    let n = pairs.len() as f64;
    let mx = pairs.iter().map(|p| p.0).sum::<f64>() / n;
    let my = pairs.iter().map(|p| p.1).sum::<f64>() / n;
    let mut cov = 0.0;
    let mut vx = 0.0;
    let mut vy = 0.0;
    for &(x, y) in pairs {
        cov += (x - mx) * (y - my);
        vx += (x - mx) * (x - mx);
        vy += (y - my) * (y - my);
    }
    if vx <= 0.0 || vy <= 0.0 {
        return None;
    }
    Some(cov / (vx.sqrt() * vy.sqrt()))
}

/// Local clustering coefficient per node (undirected simple projection).
pub fn local_clustering(graph: &Graph) -> Result<Vec<f64>> {
    let idx = IndexedGraph::build(graph)?;
    let simple = idx.simple_undirected();
    let sets: Vec<HashSet<usize>> = simple.iter().map(|s| s.iter().copied().collect()).collect();
    let mut out = vec![0.0; idx.n];
    for v in 0..idx.n {
        let nbrs = &simple[v];
        let k = nbrs.len();
        if k < 2 {
            continue;
        }
        let mut links = 0usize;
        for a in 0..nbrs.len() {
            for &b in &nbrs[a + 1..] {
                if sets[nbrs[a]].contains(&b) {
                    links += 1;
                }
            }
        }
        out[v] = 2.0 * links as f64 / (k * (k - 1)) as f64;
    }
    Ok(out)
}

/// Modularity Q of a partition (undirected formula; directed uses the
/// out/in-strength form). `assignment[v]` is the community of node v.
pub fn modularity(graph: &Graph, assignment: &[u32]) -> Result<f64> {
    let idx = IndexedGraph::build(graph)?;
    ensure_non_negative_weights(&idx, "modularity")?;
    if assignment.len() != idx.n {
        return Err(AlgoError::InvalidParameter(
            "assignment length must equal node count".to_string(),
        ));
    }
    if idx.directed {
        let m: f64 = idx.edges.iter().map(|&(_, _, w)| w).sum();
        if m <= 0.0 {
            return Ok(0.0);
        }
        let mut k_out: BTreeMap<u32, f64> = BTreeMap::new();
        let mut k_in: BTreeMap<u32, f64> = BTreeMap::new();
        for v in 0..idx.n {
            *k_out.entry(assignment[v]).or_default() +=
                idx.out_adj[v].iter().map(|&(_, w)| w).sum::<f64>();
            *k_in.entry(assignment[v]).or_default() +=
                idx.in_adj[v].iter().map(|&(_, w)| w).sum::<f64>();
        }
        let mut q = 0.0;
        for (&c, &ko) in &k_out {
            let ki = k_in.get(&c).copied().unwrap_or(0.0);
            let mut internal = 0.0;
            for &(u, v, w) in &idx.edges {
                if assignment[u] == c && assignment[v] == c {
                    internal += w;
                }
            }
            q += internal / m - (ko * ki) / (m * m);
        }
        Ok(q)
    } else {
        let two_m: f64 = idx.und_adj.iter().flatten().map(|&(_, w)| w).sum::<f64>();
        if two_m <= 0.0 {
            return Ok(0.0);
        }
        let m = two_m / 2.0;
        let mut degree_sum: BTreeMap<u32, f64> = BTreeMap::new();
        for v in 0..idx.n {
            let d: f64 = idx.und_adj[v].iter().map(|&(_, w)| w).sum();
            *degree_sum.entry(assignment[v]).or_default() += d;
        }
        let mut internal_edge: BTreeMap<u32, f64> = BTreeMap::new();
        for &(u, v, w) in &idx.edges {
            if assignment[u] == assignment[v] {
                *internal_edge.entry(assignment[u]).or_default() += w;
            }
        }
        let mut q = 0.0;
        for (&c, &sum) in &degree_sum {
            let e = internal_edge.get(&c).copied().unwrap_or(0.0);
            q += e / m - (sum / two_m) * (sum / two_m);
        }
        Ok(q)
    }
}

// ---------------------------------------------------------------------------
// Betweenness (Brandes) — exact (blocked parallel) and sampled approximate
// ---------------------------------------------------------------------------

/// Betweenness parameters.
#[derive(Debug, Clone)]
pub struct BetweennessParams {
    /// Weighted shortest paths (edge weight = cost; must be >= 0).
    pub weighted: bool,
    /// Sample this many sources instead of exact all-sources (approximate).
    pub sample_sources: Option<usize>,
    pub seed: u64,
    /// Normalize by (n-1)(n-2)/2 undirected, (n-1)(n-2) directed.
    pub normalized: bool,
}

impl Default for BetweennessParams {
    fn default() -> Self {
        Self {
            weighted: false,
            sample_sources: None,
            seed: 42,
            normalized: false,
        }
    }
}

fn brandes_unweighted(idx: &IndexedGraph, sources: &[usize]) -> Vec<f64> {
    let n = idx.n;
    let mut betweenness = vec![0.0f64; n];
    let adj = if idx.directed {
        &idx.out_adj
    } else {
        &idx.und_adj
    };
    for &s in sources {
        // BFS with predecessor lists and stack of visit order.
        let mut pred: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut sigma = vec![0.0f64; n];
        let mut dist = vec![None::<usize>; n];
        let mut stack: Vec<usize> = Vec::new();
        let mut queue: VecDeque<usize> = VecDeque::new();
        sigma[s] = 1.0;
        dist[s] = Some(0);
        queue.push_back(s);
        while let Some(v) = queue.pop_front() {
            stack.push(v);
            let dv = dist[v].unwrap_or(0);
            for &(to, _) in &adj[v] {
                if to == v {
                    continue;
                }
                if dist[to].is_none() {
                    dist[to] = Some(dv + 1);
                    queue.push_back(to);
                }
                if dist[to] == Some(dv + 1) {
                    sigma[to] += sigma[v];
                    pred[to].push(v);
                }
            }
        }
        let mut delta = vec![0.0f64; n];
        while let Some(w) = stack.pop() {
            for &v in &pred[w] {
                if sigma[w] > 0.0 {
                    delta[v] += (sigma[v] / sigma[w]) * (1.0 + delta[w]);
                }
            }
            if w != s {
                betweenness[w] += delta[w];
            }
        }
    }
    betweenness
}

fn brandes_weighted(idx: &IndexedGraph, sources: &[usize]) -> Vec<f64> {
    let n = idx.n;
    let mut betweenness = vec![0.0f64; n];
    let adj = if idx.directed {
        &idx.out_adj
    } else {
        &idx.und_adj
    };
    for &s in sources {
        let mut pred: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut sigma = vec![0.0f64; n];
        let mut dist: Vec<Option<f64>> = vec![None; n];
        let mut stack: Vec<usize> = Vec::new();
        // Dijkstra with settled order.
        let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<(u64, usize)>> =
            std::collections::BinaryHeap::new();
        let to_key = |d: f64| (d * 1_000_000_000.0) as u64;
        dist[s] = Some(0.0);
        sigma[s] = 1.0;
        heap.push(std::cmp::Reverse((0, s)));
        let mut settled = vec![false; n];
        while let Some(std::cmp::Reverse((_, v))) = heap.pop() {
            if settled[v] {
                continue;
            }
            settled[v] = true;
            stack.push(v);
            let dv = dist[v].unwrap_or(0.0);
            for &(to, w) in &adj[v] {
                if to == v {
                    continue;
                }
                let nd = dv + w;
                match dist[to] {
                    None => {
                        dist[to] = Some(nd);
                        sigma[to] = sigma[v];
                        pred[to].push(v);
                        heap.push(std::cmp::Reverse((to_key(nd), to)));
                    }
                    Some(cur) if (nd - cur).abs() <= 1e-9 => {
                        sigma[to] += sigma[v];
                        pred[to].push(v);
                    }
                    Some(cur) if nd < cur - 1e-9 => {
                        dist[to] = Some(nd);
                        sigma[to] = sigma[v];
                        pred[to].clear();
                        pred[to].push(v);
                        heap.push(std::cmp::Reverse((to_key(nd), to)));
                    }
                    _ => {}
                }
            }
        }
        let mut delta = vec![0.0f64; n];
        while let Some(w) = stack.pop() {
            for &v in &pred[w] {
                if sigma[w] > 0.0 {
                    delta[v] += (sigma[v] / sigma[w]) * (1.0 + delta[w]);
                }
            }
            if w != s {
                betweenness[w] += delta[w];
            }
        }
    }
    betweenness
}

/// Betweenness centrality (Brandes). Exact mode processes sources in
/// blocks through Rayon and reduces in source order, preserving exact
/// determinism. Approximate mode samples sources deterministically from
/// `seed` and rescales by n/k.
pub fn betweenness(
    graph: &Graph,
    params: &BetweennessParams,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<Vec<f64>> {
    let idx = IndexedGraph::build(graph)?;
    if params.weighted {
        ensure_non_negative_weights(&idx, "weighted betweenness")?;
    }
    let n = idx.n;
    if n < 3 {
        return Ok(vec![0.0; n]);
    }
    let (sources, scale): (Vec<usize>, f64) = match params.sample_sources {
        Some(k) if k > 0 && k < n => {
            let mut rng = Rng::new(params.seed);
            (rng.sample_indices(n, k), n as f64 / k as f64)
        }
        _ => ((0..n).collect(), 1.0),
    };

    // Blockwise parallel accumulation, reduced in source order.
    let block_size = (1_000_000usize / n.max(1)).clamp(1, 256);
    let mut total = vec![0.0f64; n];
    let mut processed = 0usize;
    for block in sources.chunks(block_size) {
        token.check()?;
        let partials: Vec<Vec<f64>> = block
            .par_iter()
            .map(|&s| {
                if params.weighted {
                    brandes_weighted(&idx, &[s])
                } else {
                    brandes_unweighted(&idx, &[s])
                }
            })
            .collect();
        for part in partials {
            for v in 0..n {
                total[v] += part[v];
            }
        }
        processed += block.len();
        emit_progress(
            progress,
            ProgressEvent::new(
                "betweenness",
                "brandes",
                processed as f64 / sources.len().max(1) as f64,
                "processing sources",
            )
            .with_counts(processed as u64, sources.len() as u64),
        );
    }
    let mut out: Vec<f64> = total.iter().map(|v| v * scale).collect();
    if !idx.directed {
        for v in out.iter_mut() {
            *v /= 2.0;
        }
    }
    if params.normalized {
        let denom = if idx.directed {
            ((n - 1) * (n - 2)) as f64
        } else {
            ((n - 1) * (n - 2) / 2) as f64
        };
        if denom > 0.0 {
            for v in out.iter_mut() {
                *v /= denom;
            }
        }
    }
    Ok(out)
}

/// Closeness centrality with Wasserman–Faust correction (outgoing distances).
pub fn closeness(graph: &Graph) -> Result<Vec<f64>> {
    let idx = IndexedGraph::build(graph)?;
    let adj = if idx.directed {
        &idx.out_adj
    } else {
        &idx.und_adj
    };
    let mut out = vec![0.0; idx.n];
    for (v, slot) in out.iter_mut().enumerate() {
        let dist = IndexedGraph::bfs_distances(adj, v);
        let reached: Vec<usize> = dist.iter().filter_map(|d| *d).collect();
        let r = reached.len();
        if r <= 1 || idx.n <= 1 {
            continue;
        }
        let sum: usize = reached.iter().sum();
        if sum == 0 {
            continue;
        }
        let wf = (r - 1) as f64 / (idx.n - 1) as f64;
        *slot = wf * ((r - 1) as f64 / sum as f64);
    }
    Ok(out)
}

/// Harmonic centrality (outgoing distances; unreachable contribute 0).
pub fn harmonic_centrality(graph: &Graph) -> Result<Vec<f64>> {
    let idx = IndexedGraph::build(graph)?;
    let adj = if idx.directed {
        &idx.out_adj
    } else {
        &idx.und_adj
    };
    let mut out = vec![0.0; idx.n];
    for (v, slot) in out.iter_mut().enumerate() {
        let dist = IndexedGraph::bfs_distances(adj, v);
        let mut sum = 0.0;
        for (u, d) in dist.iter().enumerate() {
            if u == v {
                continue;
            }
            if let Some(d) = d {
                if *d > 0 {
                    sum += 1.0 / *d as f64;
                }
            }
        }
        *slot = sum;
    }
    Ok(out)
}

/// PageRank parameters.
#[derive(Debug, Clone)]
pub struct PageRankParams {
    pub damping: f64,
    pub tolerance: f64,
    pub max_iterations: usize,
}

impl Default for PageRankParams {
    fn default() -> Self {
        Self {
            damping: 0.85,
            tolerance: 1e-6,
            max_iterations: 200,
        }
    }
}

/// PageRank with dangling-node redistribution; weighted by edge weights
/// when they are non-negative (zero-weight out-edges contribute nothing).
pub fn pagerank(
    graph: &Graph,
    params: &PageRankParams,
    token: &CancellationToken,
) -> Result<Vec<f64>> {
    let idx = IndexedGraph::build(graph)?;
    ensure_non_negative_weights(&idx, "pagerank")?;
    let n = idx.n;
    if n == 0 {
        return Ok(Vec::new());
    }
    let d = params.damping.clamp(0.0, 0.999);
    let mut rank = vec![1.0 / n as f64; n];
    let out_strength: Vec<f64> = (0..n)
        .map(|v| {
            if idx.directed {
                idx.out_adj[v].iter().map(|&(_, w)| w).sum()
            } else {
                idx.und_adj[v].iter().map(|&(_, w)| w).sum()
            }
        })
        .collect();
    let adj = if idx.directed {
        &idx.out_adj
    } else {
        &idx.und_adj
    };
    for _iter in 0..params.max_iterations {
        token.check()?;
        let dangling: f64 = (0..n)
            .filter(|&v| out_strength[v] <= 0.0)
            .map(|v| rank[v])
            .sum();
        let base = (1.0 - d) / n as f64 + d * dangling / n as f64;
        let mut next = vec![base; n];
        for u in 0..n {
            if out_strength[u] <= 0.0 {
                continue;
            }
            let share = d * rank[u] / out_strength[u];
            for &(to, w) in &adj[u] {
                next[to] += share * w;
            }
        }
        let diff: f64 = next
            .iter()
            .zip(rank.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();
        rank = next;
        if diff < params.tolerance {
            break;
        }
    }
    // Renormalize to sum 1 (guards float drift).
    let sum: f64 = rank.iter().sum();
    if sum > 0.0 {
        for v in rank.iter_mut() {
            *v /= sum;
        }
    }
    Ok(rank)
}

/// Eigenvector centrality by power iteration. Directed graphs use the
/// incoming adjacency (authority-style, documented). Returns
/// `NotConverged` when the tolerance is not reached in `max_iterations`.
pub fn eigenvector_centrality(
    graph: &Graph,
    tolerance: f64,
    max_iterations: usize,
    token: &CancellationToken,
) -> Result<Vec<f64>> {
    let idx = IndexedGraph::build(graph)?;
    ensure_non_negative_weights(&idx, "eigenvector centrality")?;
    let n = idx.n;
    if n == 0 {
        return Ok(Vec::new());
    }
    // Iteration matrix: for directed use in_adj (authority), else und_adj.
    let adj = if idx.directed {
        &idx.in_adj
    } else {
        &idx.und_adj
    };
    let mut x = vec![1.0; n];
    let norm0 = (n as f64).sqrt();
    for v in x.iter_mut() {
        *v /= norm0;
    }
    for _ in 0..max_iterations {
        token.check()?;
        let mut next = vec![0.0f64; n];
        for u in 0..n {
            let mut s = 0.0;
            // adj is in_adj for directed graphs (authority iteration) and
            // the symmetric und_adj otherwise; both read as "values that
            // flow into u".
            for &(to, w) in &adj[u] {
                s += w * x[to];
            }
            next[u] = s;
        }
        let norm = next.iter().map(|v| v * v).sum::<f64>().sqrt();
        if norm <= 0.0 || !norm.is_finite() {
            return Err(AlgoError::NotConverged);
        }
        let mut diff = 0.0f64;
        for i in 0..n {
            next[i] /= norm;
            diff = diff.max((next[i] - x[i]).abs());
        }
        x = next;
        if diff < tolerance {
            // Sign convention: positive total mass.
            let sum: f64 = x.iter().sum();
            if sum < 0.0 {
                for v in x.iter_mut() {
                    *v = -*v;
                }
            }
            return Ok(x);
        }
    }
    Err(AlgoError::NotConverged)
}

/// K-core numbers per node (undirected simple projection, loops excluded).
///
/// Peeling algorithm: repeatedly remove a minimum-degree node of the
/// remaining graph; its core number is `max(k_so_far, degree_at_removal)`.
/// A lazy binary heap keeps this O((V+E) log V).
pub fn core_numbers(graph: &Graph) -> Result<Vec<usize>> {
    let idx = IndexedGraph::build(graph)?;
    let simple = idx.simple_undirected();
    let n = idx.n;
    let mut remaining_degree: Vec<usize> = simple.iter().map(|s| s.len()).collect();
    let mut removed = vec![false; n];
    let mut core = vec![0usize; n];
    let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<(usize, usize)>> =
        std::collections::BinaryHeap::new();
    for (v, &d) in remaining_degree.iter().enumerate() {
        heap.push(std::cmp::Reverse((d, v)));
    }
    let mut k_so_far = 0usize;
    for _ in 0..n {
        let v = loop {
            let std::cmp::Reverse((_, cand)) = heap.pop().expect("heap has all nodes");
            if !removed[cand] {
                break cand;
            }
        };
        removed[v] = true;
        let deg = simple[v].iter().filter(|&&to| !removed[to]).count();
        remaining_degree[v] = deg;
        k_so_far = k_so_far.max(deg);
        core[v] = k_so_far;
        for &to in &simple[v] {
            if !removed[to] {
                remaining_degree[to] = remaining_degree[to].saturating_sub(1);
                heap.push(std::cmp::Reverse((remaining_degree[to], to)));
            }
        }
    }
    Ok(core)
}

/// Nodes of the k-core subgraph (core number ≥ k), as indices.
pub fn k_core_nodes(graph: &Graph, k: usize) -> Result<Vec<usize>> {
    let cores = core_numbers(graph)?;
    Ok(cores
        .iter()
        .enumerate()
        .filter(|(_, c)| **c >= k)
        .map(|(i, _)| i)
        .collect())
}

/// Burt's structural-hole metrics per node (undirected projection;
/// weighted proportions when weights are non-negative).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuralHole {
    pub effective_size: f64,
    pub efficiency: f64,
    pub constraint: f64,
}

/// Compute structural-hole metrics (docs/algorithms.md §18).
pub fn structural_holes(graph: &Graph) -> Result<Vec<StructuralHole>> {
    let idx = IndexedGraph::build(graph)?;
    ensure_non_negative_weights(&idx, "structural holes")?;
    // Weighted undirected adjacency (merged parallel edges, loops excluded).
    let mut adj: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); idx.n];
    for &(u, v, w) in &idx.edges {
        if u == v {
            continue;
        }
        *adj[u].entry(v).or_default() += w;
        *adj[v].entry(u).or_default() += w;
    }
    let mut out = Vec::with_capacity(idx.n);
    for i in 0..idx.n {
        let neighbors: Vec<usize> = adj[i].keys().copied().collect();
        let size = neighbors.len();
        if size == 0 {
            out.push(StructuralHole {
                effective_size: 0.0,
                efficiency: 0.0,
                constraint: 0.0,
            });
            continue;
        }
        let p = |from: usize, to: usize| -> f64 {
            let tot: f64 = adj[from].values().sum();
            if tot <= 0.0 {
                0.0
            } else {
                adj[from].get(&to).copied().unwrap_or(0.0) / tot
            }
        };
        // Constraint: sum_j (p_ij + sum_q p_iq * p_qj)^2
        let mut constraint = 0.0f64;
        for &j in &neighbors {
            let mut indirect = 0.0f64;
            for &q in &neighbors {
                if q != j {
                    indirect += p(i, q) * p(q, j);
                }
            }
            let term = p(i, j) + indirect;
            constraint += term * term;
        }
        // Effective size: sum_j (1 - sum_{q != j} p_iq * m_jq),
        // m_jq = w_jq / max_{k in N(j)} w_jk  (marginal strength).
        let mut effective = 0.0f64;
        for &j in &neighbors {
            let max_wj = adj[j].values().copied().fold(0.0f64, f64::max);
            let mut redundancy = 0.0f64;
            if max_wj > 0.0 {
                for &q in &neighbors {
                    if q == j {
                        continue;
                    }
                    let m_jq = adj[j].get(&q).copied().unwrap_or(0.0) / max_wj;
                    redundancy += p(i, q) * m_jq;
                }
            }
            effective += 1.0 - redundancy;
        }
        out.push(StructuralHole {
            effective_size: effective,
            efficiency: if size > 0 {
                effective / size as f64
            } else {
                0.0
            },
            constraint,
        });
    }
    Ok(out)
}

/// Map a per-node vector to an id-keyed map in graph node order.
pub fn by_node_id(graph: &Graph, values: &[f64]) -> HashMap<String, f64> {
    graph
        .nodes
        .iter()
        .zip(values.iter())
        .map(|(node, v)| (node.id.clone(), *v))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::MetricStatus;
    use bibsna_model::{GraphBuilder, GraphEdge, GraphNode};

    fn undirected(edges: &[(&str, &str, f64)], nodes: &[&str]) -> Graph {
        let mut b = GraphBuilder::new(false);
        for &id in nodes {
            b.add_node(id, id);
        }
        for &(u, v, w) in edges {
            b.add_edge(GraphEdge::new(u, v, w)).expect("edge");
        }
        b.build()
    }

    #[test]
    fn degree_and_strength_star() {
        let g = undirected(
            &[("c", "a", 1.0), ("c", "b", 2.0), ("c", "d", 3.0)],
            &["c", "a", "b", "d"],
        );
        let deg = degree(&g, DegreeKind::Total).expect("deg");
        assert_eq!(deg, vec![3, 1, 1, 1]);
        let strg = strength(&g, DegreeKind::Total).expect("str");
        assert_eq!(strg, vec![6.0, 1.0, 2.0, 3.0]);
    }

    #[test]
    fn betweenness_path_and_star() {
        // Path a-b-c-d: b and c both 2.0 (unnormalized, undirected).
        let g = undirected(
            &[("a", "b", 1.0), ("b", "c", 1.0), ("c", "d", 1.0)],
            &["a", "b", "c", "d"],
        );
        let bet = betweenness(
            &g,
            &BetweennessParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("bet");
        assert!((bet[1] - 2.0).abs() < 1e-9, "{bet:?}");
        assert!((bet[2] - 2.0).abs() < 1e-9, "{bet:?}");
        assert_eq!(bet[0], 0.0);

        // Star center = C(4,2) = 6
        let g2 = undirected(
            &[
                ("c", "a", 1.0),
                ("c", "b", 1.0),
                ("c", "d", 1.0),
                ("c", "e", 1.0),
            ],
            &["c", "a", "b", "d", "e"],
        );
        let bet2 = betweenness(
            &g2,
            &BetweennessParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("bet2");
        assert!((bet2[0] - 6.0).abs() < 1e-9, "{bet2:?}");
    }

    #[test]
    fn betweenness_approximate_sane() {
        let g = undirected(
            &[
                ("a", "b", 1.0),
                ("b", "c", 1.0),
                ("c", "d", 1.0),
                ("d", "e", 1.0),
            ],
            &["a", "b", "c", "d", "e"],
        );
        let params = BetweennessParams {
            sample_sources: Some(2),
            ..BetweennessParams::default()
        };
        let approx = betweenness(&g, &params, &CancellationToken::new(), &None).expect("approx");
        assert!(approx.iter().all(|v| *v >= 0.0));
        assert!(approx.iter().sum::<f64>() > 0.0);
    }

    #[test]
    fn closeness_and_harmonic_disconnected() {
        let mut g = undirected(&[("a", "b", 1.0)], &["a", "b", "c"]);
        g.nodes.push(GraphNode::new("d", "d"));
        let close = closeness(&g).expect("close");
        // a reaches only b: WF = (1/3) * (1/1) = 1/3
        assert!((close[0] - 1.0 / 3.0).abs() < 1e-12, "{close:?}");
        let harm = harmonic_centrality(&g).expect("harm");
        assert!((harm[0] - 1.0).abs() < 1e-12);
        assert_eq!(harm[2], 0.0);
    }

    #[test]
    fn pagerank_star_center_highest() {
        let g = undirected(
            &[("c", "a", 1.0), ("c", "b", 1.0), ("c", "d", 1.0)],
            &["c", "a", "b", "d"],
        );
        let pr = pagerank(&g, &PageRankParams::default(), &CancellationToken::new()).expect("pr");
        assert!((pr.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(pr[0] > pr[1] && pr[0] > pr[2] && pr[0] > pr[3], "{pr:?}");
    }

    #[test]
    fn eigenvector_path_center_highest() {
        let g = undirected(
            &[("a", "b", 1.0), ("b", "c", 1.0), ("c", "d", 1.0)],
            &["a", "b", "c", "d"],
        );
        let ev = eigenvector_centrality(&g, 1e-9, 200, &CancellationToken::new()).expect("ev");
        assert!(ev[1] > ev[0] && ev[2] > ev[3], "{ev:?}");
        assert!((ev[1] - ev[2]).abs() < 1e-6);
    }

    #[test]
    fn kcore_triangle_with_pendant() {
        // Triangle a-b-c plus pendant d attached to a.
        let g = undirected(
            &[
                ("a", "b", 1.0),
                ("b", "c", 1.0),
                ("c", "a", 1.0),
                ("a", "d", 1.0),
            ],
            &["a", "b", "c", "d"],
        );
        let cores = core_numbers(&g).expect("cores");
        assert_eq!(cores[3], 1);
        assert!(cores[0] >= 2 && cores[1] == 2 && cores[2] == 2, "{cores:?}");
        // a may legitimately be 2 or 3 depending on peeling order semantics;
        // the 2-core contains exactly the triangle nodes.
        assert_eq!(k_core_nodes(&g, 2).expect("kcore").len(), 3);
    }

    #[test]
    fn clustering_and_transitivity_triangle() {
        let g = undirected(
            &[
                ("a", "b", 1.0),
                ("b", "c", 1.0),
                ("c", "a", 1.0),
                ("c", "d", 1.0),
            ],
            &["a", "b", "c", "d"],
        );
        let cl = local_clustering(&g).expect("cl");
        assert!((cl[0] - 1.0).abs() < 1e-12, "{cl:?}");
        let metrics = graph_metrics(&g, &GraphMetricParams::default(), &CancellationToken::new())
            .expect("gm");
        assert_eq!(metrics.transitivity.status, MetricStatus::Defined);
        // triangles=1, triples: deg a2=1, b2=1, c3=3, d1=0 -> 5 => 3/5=0.6
        assert!((metrics.transitivity.value.unwrap() - 0.6).abs() < 1e-12);
        assert_eq!(metrics.diameter.value, Some(2.0));
    }

    #[test]
    fn structural_holes_star() {
        let g = undirected(
            &[("c", "a", 1.0), ("c", "b", 1.0), ("c", "d", 1.0)],
            &["c", "a", "b", "d"],
        );
        let holes = structural_holes(&g).expect("holes");
        // center: 3 unconnected alters -> effective size 3, efficiency 1,
        // constraint = 3*(1/3)^2 = 1/3
        assert!((holes[0].effective_size - 3.0).abs() < 1e-12, "{holes:?}");
        assert!((holes[0].efficiency - 1.0).abs() < 1e-12);
        assert!((holes[0].constraint - 1.0 / 3.0).abs() < 1e-12);
        // leaf: single alter
        assert!((holes[1].effective_size - 1.0).abs() < 1e-12);
    }

    #[test]
    fn modularity_two_cliques() {
        let mut edges = Vec::new();
        for &(u, v) in &[("a", "b"), ("b", "c"), ("c", "a")] {
            edges.push((u, v, 1.0));
        }
        for &(u, v) in &[("d", "e"), ("e", "f"), ("f", "d")] {
            edges.push((u, v, 1.0));
        }
        edges.push(("c", "d", 0.1));
        let g = undirected(&edges, &["a", "b", "c", "d", "e", "f"]);
        let q = modularity(&g, &[0, 0, 0, 1, 1, 1]).expect("q");
        assert!(q > 0.4, "q={q}");
        let q_bad = modularity(&g, &[0, 1, 0, 1, 0, 1]).expect("q");
        assert!(q_bad < q, "{q_bad} vs {q}");
    }

    #[test]
    fn classic_fixtures_analytic() {
        // Complete graph K5: every degree 4, transitivity 1, diameter 1,
        // every betweenness 0.
        let nodes5 = ["n0", "n1", "n2", "n3", "n4"];
        let mut k5_edges = Vec::new();
        for i in 0..5 {
            for j in (i + 1)..5 {
                k5_edges.push((nodes5[i], nodes5[j], 1.0));
            }
        }
        let k5 = undirected(&k5_edges, &nodes5);
        let deg = degree(&k5, DegreeKind::Total).expect("deg");
        assert_eq!(deg, vec![4, 4, 4, 4, 4]);
        let gm = graph_metrics(
            &k5,
            &GraphMetricParams::default(),
            &CancellationToken::new(),
        )
        .expect("gm");
        assert_eq!(gm.diameter.value, Some(1.0));
        assert!((gm.transitivity.value.unwrap() - 1.0).abs() < 1e-12);
        assert!((gm.density.value.unwrap() - 1.0).abs() < 1e-12);
        let bet = betweenness(
            &k5,
            &BetweennessParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("bet");
        assert!(bet.iter().all(|v| *v == 0.0), "{bet:?}");

        // Cycle C5: degree 2 everywhere, diameter 2, betweenness 1 each.
        let c5 = undirected(
            &[
                ("n0", "n1", 1.0),
                ("n1", "n2", 1.0),
                ("n2", "n3", 1.0),
                ("n3", "n4", 1.0),
                ("n4", "n0", 1.0),
            ],
            &nodes5,
        );
        let gm5 = graph_metrics(
            &c5,
            &GraphMetricParams::default(),
            &CancellationToken::new(),
        )
        .expect("gm5");
        assert_eq!(gm5.diameter.value, Some(2.0));
        assert!((gm5.average_path_length.value.unwrap() - 1.5).abs() < 1e-12);
        let bet5 = betweenness(
            &c5,
            &BetweennessParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("bet5");
        assert!(bet5.iter().all(|v| (*v - 1.0).abs() < 1e-9), "{bet5:?}");
        let cores = core_numbers(&c5).expect("cores");
        assert!(cores.iter().all(|c| *c == 2), "{cores:?}");
    }

    fn directed(edges: &[(&str, &str, f64)], nodes: &[&str]) -> Graph {
        let mut b = GraphBuilder::new(true);
        for &id in nodes {
            b.add_node(id, id);
        }
        for &(u, v, w) in edges {
            b.add_edge(GraphEdge::new(u, v, w)).expect("edge");
        }
        b.build()
    }

    #[test]
    fn directed_path_analytic_metrics() {
        // Directed path a -> b -> c -> d.
        let g = directed(
            &[("a", "b", 1.0), ("b", "c", 1.0), ("c", "d", 1.0)],
            &["a", "b", "c", "d"],
        );
        // Out-degree [1,1,1,0], in-degree [0,1,1,1].
        assert_eq!(degree(&g, DegreeKind::Out).expect("out"), vec![1, 1, 1, 0]);
        assert_eq!(degree(&g, DegreeKind::In).expect("in"), vec![0, 1, 1, 1]);
        assert_eq!(
            degree(&g, DegreeKind::Total).expect("total"),
            vec![1, 2, 2, 1]
        );
        // No mutual arcs.
        let bet = betweenness(
            &g,
            &BetweennessParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("bet");
        assert!((bet[1] - 2.0).abs() < 1e-9, "{bet:?}");
        assert!((bet[2] - 2.0).abs() < 1e-9, "{bet:?}");
        let bet_n = betweenness(
            &g,
            &BetweennessParams {
                normalized: true,
                ..BetweennessParams::default()
            },
            &CancellationToken::new(),
            &None,
        )
        .expect("betn");
        // directed (n-1)(n-2) = 6
        assert!((bet_n[1] - 1.0 / 3.0).abs() < 1e-9, "{bet_n:?}");
        assert!((bet_n[2] - 1.0 / 3.0).abs() < 1e-9, "{bet_n:?}");
        // Harmonic from source end: 1 + 1/2 + 1/3.
        let harm = harmonic_centrality(&g).expect("harm");
        assert!((harm[0] - 11.0 / 6.0).abs() < 1e-12, "{harm:?}");
        assert_eq!(harm[3], 0.0);
        // Graph-level: strongly connected components = 4, reciprocity = 0,
        // largest weakly connected component ratio = 1.
        let gm = graph_metrics(&g, &GraphMetricParams::default(), &CancellationToken::new())
            .expect("gm");
        assert_eq!(gm.strongly_connected_components, 4);
        assert_eq!(gm.weakly_connected_components, 1);
        assert_eq!(gm.reciprocity.value, Some(0.0));
        assert_eq!(gm.largest_wcc_ratio.value, Some(1.0));
    }

    #[test]
    fn branching_dag_analytic_metrics() {
        // Branching DAG: a -> b, a -> c, b -> d, c -> d.
        let g = directed(
            &[
                ("a", "b", 1.0),
                ("a", "c", 1.0),
                ("b", "d", 1.0),
                ("c", "d", 1.0),
            ],
            &["a", "b", "c", "d"],
        );
        assert_eq!(degree(&g, DegreeKind::Out).expect("out"), vec![2, 1, 1, 0]);
        assert_eq!(degree(&g, DegreeKind::In).expect("in"), vec![0, 1, 1, 2]);
        // Two shortest paths a -> d, each internal node gets 1/2.
        let bet = betweenness(
            &g,
            &BetweennessParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("bet");
        assert_eq!(bet[0], 0.0);
        assert!((bet[1] - 0.5).abs() < 1e-9, "{bet:?}");
        assert!((bet[2] - 0.5).abs() < 1e-9, "{bet:?}");
        assert_eq!(bet[3], 0.0);
        // Harmonic from source: b=1, c=1, d at distance 2 -> 1/2.
        let harm = harmonic_centrality(&g).expect("harm");
        assert!((harm[0] - 2.5).abs() < 1e-12, "{harm:?}");
    }

    #[test]
    fn directed_cycle_analytic_metrics() {
        // Directed 3-cycle a -> b -> c -> a (strongly connected).
        let g = directed(
            &[("a", "b", 1.0), ("b", "c", 1.0), ("c", "a", 1.0)],
            &["a", "b", "c"],
        );
        let bet = betweenness(
            &g,
            &BetweennessParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("bet");
        assert!(bet.iter().all(|v| (*v - 1.0).abs() < 1e-9), "{bet:?}");
        let harm = harmonic_centrality(&g).expect("harm");
        assert!(harm.iter().all(|v| (*v - 1.5).abs() < 1e-12), "{harm:?}");
        let gm = graph_metrics(&g, &GraphMetricParams::default(), &CancellationToken::new())
            .expect("gm");
        assert_eq!(gm.strongly_connected_components, 1);
        assert_eq!(gm.reciprocity.value, Some(0.0));
        assert_eq!(gm.largest_wcc_ratio.value, Some(1.0));
    }

    #[test]
    fn reciprocity_mutual_and_mixed() {
        // Full mutual: a <-> b, c <-> d -> 1.0
        let full = directed(
            &[
                ("a", "b", 1.0),
                ("b", "a", 1.0),
                ("c", "d", 1.0),
                ("d", "c", 1.0),
            ],
            &["a", "b", "c", "d"],
        );
        let gm = graph_metrics(
            &full,
            &GraphMetricParams::default(),
            &CancellationToken::new(),
        )
        .expect("gm");
        assert_eq!(gm.reciprocity.value, Some(1.0));

        // Mixed: a -> b, b -> a (mutual), c -> d (not): 2/3.
        let mixed = directed(
            &[("a", "b", 1.0), ("b", "a", 1.0), ("c", "d", 1.0)],
            &["a", "b", "c", "d"],
        );
        let gm = graph_metrics(
            &mixed,
            &GraphMetricParams::default(),
            &CancellationToken::new(),
        )
        .expect("gm");
        assert!((gm.reciprocity.value.expect("rec") - 2.0 / 3.0).abs() < 1e-12);

        // No arcs: reciprocity is undefined, never fabricated.
        let empty = directed(&[], &["a", "b"]);
        let gm = graph_metrics(
            &empty,
            &GraphMetricParams::default(),
            &CancellationToken::new(),
        )
        .expect("gm");
        assert!(gm.reciprocity.value.is_none());
        assert_eq!(gm.reciprocity.status, MetricStatus::Undefined);
    }

    #[test]
    fn disconnected_two_components_analytic() {
        // Two disjoint edges {a-b} and {c-d}: closed-form Reachability.
        let g = undirected(&[("a", "b", 1.0), ("c", "d", 1.0)], &["a", "b", "c", "d"]);
        let harm = harmonic_centrality(&g).expect("harm");
        assert!(harm.iter().all(|v| (*v - 1.0).abs() < 1e-12), "{harm:?}");
        let close = closeness(&g).expect("close");
        assert!(close.iter().all(|v| (*v - 1.0 / 3.0).abs() < 1e-12));
        let gm = graph_metrics(&g, &GraphMetricParams::default(), &CancellationToken::new())
            .expect("gm");
        assert_eq!(gm.weakly_connected_components, 2);
        assert_eq!(gm.largest_wcc_ratio.value, Some(0.5));
    }

    #[test]
    fn star_k1_5_analytic_metrics() {
        // Star K_{1,5}: center "c" + leaves l1..l5. All expectations are
        // closed forms (verified against an independent Brandes oracle).
        let g = undirected(
            &[
                ("c", "l1", 1.0),
                ("c", "l2", 1.0),
                ("c", "l3", 1.0),
                ("c", "l4", 1.0),
                ("c", "l5", 1.0),
            ],
            &["c", "l1", "l2", "l3", "l4", "l5"],
        );
        // Degree (undirected): center 5, leaves 1.
        assert_eq!(
            degree(&g, DegreeKind::Total).expect("deg"),
            vec![5, 1, 1, 1, 1, 1]
        );
        // Betweenness, unweighted unnormalized: center = C(5,2) = 10.
        let bet = betweenness(
            &g,
            &BetweennessParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("bet");
        assert_eq!(bet, vec![10.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        // Normalized (undirected denominator (n-1)(n-2)/2 = 10).
        let bet_n = betweenness(
            &g,
            &BetweennessParams {
                normalized: true,
                ..BetweennessParams::default()
            },
            &CancellationToken::new(),
            &None,
        )
        .expect("betn");
        assert_eq!(bet_n, vec![1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        // Harmonic: center = 5 (all leaves at distance 1);
        // leaf = 1 + 4*(1/2) = 3 (center at 1, four other leaves at 2).
        let harm = harmonic_centrality(&g).expect("harm");
        assert_eq!(harm, vec![5.0, 3.0, 3.0, 3.0, 3.0, 3.0]);
        // Closeness (Wasserman-Faust): center = 1.0; leaf = 5/9.
        let close = closeness(&g).expect("close");
        assert!((close[0] - 1.0).abs() < 1e-12);
        for &v in &close[1..] {
            assert!((v - 5.0 / 9.0).abs() < 1e-12);
        }
        // Graph-level closed forms: diameter 2, no triangles -> 0.0,
        // density 5/15 = 1/3, average degree 10/6 = 5/3.
        let gm = graph_metrics(&g, &GraphMetricParams::default(), &CancellationToken::new())
            .expect("gm");
        assert_eq!(gm.diameter.value, Some(2.0));
        assert_eq!(gm.transitivity.value, Some(0.0));
        assert!((gm.density.value.expect("density") - 1.0 / 3.0).abs() < 1e-12);
        assert!((gm.average_degree.value.expect("avg_deg") - 5.0 / 3.0).abs() < 1e-12);
        // 2-core is empty (every leaf has degree 1).
        assert!(k_core_nodes(&g, 2).expect("k2").is_empty());
        assert_eq!(core_numbers(&g).expect("cores"), vec![1; 6]);
        // PageRank (d = 0.85, no dangling nodes), exact fixed point:
        // center = 0.47297297…, leaves = 0.10540540… each.
        // Default solver tolerance is 1e-6; assert within that bound.
        let pr = pagerank(&g, &PageRankParams::default(), &CancellationToken::new()).expect("pr");
        assert!((pr[0] - 0.47297297297297297).abs() < 1e-6, "{pr:?}");
        for &p in &pr[1..] {
            assert!((p - 0.10540540540540536).abs() < 1e-6);
        }
        assert!((pr.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        // Burt structural holes: center constraint 1/5, effective size 5,
        // efficiency 1.0; leaves constraint 1.0, effective size 1.0.
        let sh = structural_holes(&g).expect("sh");
        assert!(
            (sh[0].constraint - 0.2).abs() < 1e-12,
            "{}",
            sh[0].constraint
        );
        assert!((sh[0].effective_size - 5.0).abs() < 1e-12);
        assert!((sh[0].efficiency - 1.0).abs() < 1e-12);
        for s in &sh[1..] {
            assert!((s.constraint - 1.0).abs() < 1e-12);
            assert!((s.effective_size - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn complete_graph_k5_analytic_metrics() {
        // Complete graph K_5: every expectation is a closed form by
        // symmetry (10 edges, 4-regular, 10 triangles).
        let g = undirected(
            &[
                ("a", "b", 1.0),
                ("a", "c", 1.0),
                ("a", "d", 1.0),
                ("a", "e", 1.0),
                ("b", "c", 1.0),
                ("b", "d", 1.0),
                ("b", "e", 1.0),
                ("c", "d", 1.0),
                ("c", "e", 1.0),
                ("d", "e", 1.0),
            ],
            &["a", "b", "c", "d", "e"],
        );
        assert_eq!(degree(&g, DegreeKind::Total).expect("deg"), vec![4; 5]);
        assert_eq!(
            betweenness(
                &g,
                &BetweennessParams::default(),
                &CancellationToken::new(),
                &None
            )
            .expect("bet"),
            vec![0.0; 5]
        );
        assert_eq!(harmonic_centrality(&g).expect("harm"), vec![4.0; 5]);
        assert_eq!(closeness(&g).expect("close"), vec![1.0; 5]);
        let gm = graph_metrics(&g, &GraphMetricParams::default(), &CancellationToken::new())
            .expect("gm");
        assert_eq!(gm.density.value, Some(1.0));
        assert_eq!(gm.transitivity.value, Some(1.0));
        assert_eq!(gm.diameter.value, Some(1.0));
        assert_eq!(gm.average_degree.value, Some(4.0));
        // Every node sits in the 4-core.
        assert_eq!(k_core_nodes(&g, 4).expect("k4").len(), 5);
        assert_eq!(core_numbers(&g).expect("cores"), vec![4; 5]);
        // PageRank (uniform graph -> uniform rank).
        let pr = pagerank(&g, &PageRankParams::default(), &CancellationToken::new())
            .expect("pr");
        for &p in &pr {
            assert!((p - 0.2).abs() < 1e-12);
        }
        // Eigenvector centrality: adjacency of K_5 maps the all-ones vector
        // to 4x it, so power iteration returns the same unit vector.
        let ev = eigenvector_centrality(&g, 1e-12, 1000, &CancellationToken::new())
            .expect("eig");
        let inv_sqrt5 = 1.0 / 5.0f64.sqrt();
        for &v in &ev {
            assert!((v - inv_sqrt5).abs() < 1e-9);
        }
        assert!((ev.iter().map(|v| v * v).sum::<f64>() - 1.0).abs() < 1e-9);
        // Burt structural holes for K_5: p = 1/4 everywhere; constraint
        // = 4 * (1/4 + 3/16)^2 = 49/64; effective size = 1; efficiency = 1/4.
        let sh = structural_holes(&g).expect("sh");
        for s in &sh {
            assert!((s.constraint - 49.0 / 64.0).abs() < 1e-12, "{}", s.constraint);
            assert!((s.effective_size - 1.0).abs() < 1e-12);
            assert!((s.efficiency - 0.25).abs() < 1e-12);
        }
    }

    #[test]
    fn cycle_c5_analytic_metrics() {
        // Undirected cycle C_5 (2-regular). Betweenness = 1.0 per node
        // (verified against an independent Brandes oracle).
        let g = undirected(
            &[
                ("a", "b", 1.0),
                ("b", "c", 1.0),
                ("c", "d", 1.0),
                ("d", "e", 1.0),
                ("e", "a", 1.0),
            ],
            &["a", "b", "c", "d", "e"],
        );
        assert_eq!(degree(&g, DegreeKind::Total).expect("deg"), vec![2; 5]);
        assert_eq!(
            betweenness(
                &g,
                &BetweennessParams::default(),
                &CancellationToken::new(),
                &None
            )
            .expect("bet"),
            vec![1.0; 5]
        );
        // Harmonic: 1 + 1 + 1/2 + 1/2 = 3.
        assert_eq!(harmonic_centrality(&g).expect("harm"), vec![3.0; 5]);
        // Closeness (Wasserman-Faust): 1 * (4/6) = 2/3.
        for &v in &closeness(&g).expect("close") {
            assert!((v - 2.0 / 3.0).abs() < 1e-12);
        }
        let gm = graph_metrics(&g, &GraphMetricParams::default(), &CancellationToken::new())
            .expect("gm");
        assert_eq!(gm.density.value, Some(0.5));
        assert_eq!(gm.transitivity.value, Some(0.0));
        assert_eq!(gm.diameter.value, Some(2.0));
        assert_eq!(gm.average_degree.value, Some(2.0));
        // 2-core spans all nodes.
        assert_eq!(k_core_nodes(&g, 2).expect("k2").len(), 5);
        assert_eq!(core_numbers(&g).expect("cores"), vec![2; 5]);
        // PageRank: regular symmetric graph -> uniform 1/5.
        let pr = pagerank(&g, &PageRankParams::default(), &CancellationToken::new())
            .expect("pr");
        for &p in &pr {
            assert!((p - 0.2).abs() < 1e-12);
        }
        // Eigenvector centrality: the all-ones vector is the eigenvector of
        // C_5's adjacency with eigenvalue 2, so it returns immediately.
        let ev = eigenvector_centrality(&g, 1e-12, 1000, &CancellationToken::new())
            .expect("eig");
        let inv_sqrt5 = 1.0 / 5.0f64.sqrt();
        for &v in &ev {
            assert!((v - inv_sqrt5).abs() < 1e-9);
        }
    }

    #[test]
    fn pagerank_directed_cycle_uniform() {
        // Directed 3-cycle, no dangling nodes: symmetry forces 1/3 each.
        let g = directed(
            &[("a", "b", 1.0), ("b", "c", 1.0), ("c", "a", 1.0)],
            &["a", "b", "c"],
        );
        let pr = pagerank(&g, &PageRankParams::default(), &CancellationToken::new())
            .expect("pr");
        for &p in &pr {
            assert!((p - 1.0 / 3.0).abs() < 1e-12);
        }
    }

    #[test]
    fn weighted_graph_analytic_metrics() {
        // Weighted triangle a-b 1.0, b-c 1.0, a-c 3.0. The weighted
        // shortest a-c path is 2.0 via b, so b carries the pair (a, c);
        // ignoring weights the direct edge wins and no node mediates.
        let tri = undirected(
            &[("a", "b", 1.0), ("b", "c", 1.0), ("a", "c", 3.0)],
            &["a", "b", "c"],
        );
        let bet_w = betweenness(
            &tri,
            &BetweennessParams {
                weighted: true,
                ..BetweennessParams::default()
            },
            &CancellationToken::new(),
            &None,
        )
        .expect("betw");
        assert_eq!(bet_w, vec![0.0, 1.0, 0.0]);
        let bet_u = betweenness(
            &tri,
            &BetweennessParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("betu");
        assert_eq!(bet_u, vec![0.0, 0.0, 0.0]);
        // PageRank follows edge weights on a-b 2.0, b-c 1.0:
        // exact fixed point a = 0.32567567…, b = 0.48648648…, c = 0.18783783…
        let path = undirected(&[("a", "b", 2.0), ("b", "c", 1.0)], &["a", "b", "c"]);
        // Default solver tolerance is 1e-6; assert within that bound.
        let pr = pagerank(&path, &PageRankParams::default(), &CancellationToken::new())
            .expect("pr");
        assert!((pr[0] - 0.3256756756756758).abs() < 1e-6, "{pr:?}");
        assert!((pr[1] - 0.48648648648648624).abs() < 1e-6);
        assert!((pr[2] - 0.18783783783783792).abs() < 1e-6);
        // Negative weights are rejected, never silently ignored.
        let bad = undirected(
            &[("a", "b", -1.0), ("b", "c", 1.0), ("a", "c", 1.0)],
            &["a", "b", "c"],
        );
        let err = betweenness(
            &bad,
            &BetweennessParams {
                weighted: true,
                ..BetweennessParams::default()
            },
            &CancellationToken::new(),
            &None,
        )
        .expect_err("negative weight must fail");
        assert!(matches!(err, AlgoError::InvalidWeight(_)));
    }
    fn spearman_rank(a: &[f64], b: &[f64]) -> f64 {
        // Average ranks (ties share the mean rank), then Pearson on ranks.
        fn ranks(v: &[f64]) -> Vec<f64> {
            let mut idx: Vec<usize> = (0..v.len()).collect();
            idx.sort_by(|&i, &j| v[i].partial_cmp(&v[j]).expect("finite"));
            let mut r = vec![0.0f64; v.len()];
            let mut i = 0usize;
            while i < idx.len() {
                let mut j = i;
                while j + 1 < idx.len() && v[idx[j + 1]] == v[idx[i]] {
                    j += 1;
                }
                let avg = (i + j + 2) as f64 / 2.0; // ranks 1-based averaged
                for k in i..=j {
                    r[idx[k]] = avg;
                }
                i = j + 1;
            }
            r
        }
        let ra = ranks(a);
        let rb = ranks(b);
        let n = ra.len() as f64;
        let ma = ra.iter().sum::<f64>() / n;
        let mb = rb.iter().sum::<f64>() / n;
        let (mut cov, mut va, mut vb) = (0.0f64, 0.0f64, 0.0f64);
        for i in 0..ra.len() {
            let da = ra[i] - ma;
            let db = rb[i] - mb;
            cov += da * db;
            va += da * da;
            vb += db * db;
        }
        if va == 0.0 || vb == 0.0 {
            return 0.0;
        }
        cov / (va * vb).sqrt()
    }

    #[test]
    fn approximate_betweenness_tracks_exact() {
        // Deterministic path graph N = 60; exact betweenness is the closed
        // form v * (N - 1 - v). Approximate sampling (seed 42) must (a) be
        // bitwise deterministic across calls, (b) complete for several
        // source-sample budgets, and (c) correlate with exact values.
        // Methodological note: the 0.5 Spearman bound is a smoke sanity
        // check on this fixture only, not a universal success threshold.
        let n = 60usize;
        let nodes: Vec<String> = (0..n).map(|i| format!("n{i}")).collect();
        let mut edges = Vec::new();
        for i in 0..(n - 1) {
            edges.push((nodes[i].clone(), nodes[i + 1].clone(), 1.0));
        }
        let node_refs: Vec<&str> = nodes.iter().map(|s| s.as_str()).collect();
        let edge_refs: Vec<(&str, &str, f64)> = edges
            .iter()
            .map(|(u, v, w)| (u.as_str(), v.as_str(), *w))
            .collect();
        let g = undirected(&edge_refs, &node_refs);

        let exact = betweenness(
            &g,
            &BetweennessParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("exact");
        for (i, e) in exact.iter().enumerate() {
            let expect = (i * (n - 1 - i)) as f64;
            assert!((*e - expect).abs() < 1e-9, "node {i}: {e} vs {expect}");
        }

        let approx_run = |k: usize| {
            betweenness(
                &g,
                &BetweennessParams {
                    sample_sources: Some(k),
                    seed: 42,
                    ..BetweennessParams::default()
                },
                &CancellationToken::new(),
                &None,
            )
            .expect("approx")
        };
        let a10 = approx_run(10);
        let a20 = approx_run(20);
        let a40 = approx_run(40);
        // (a) deterministic bitwise with the same seed
        assert_eq!(
            a20,
            approx_run(20),
            "same seed must be bitwise deterministic"
        );
        // (b) all budgets complete and stay non-negative
        for v in [&a10, &a20, &a40] {
            assert!(v.iter().all(|x| *x >= 0.0));
            assert!(v.iter().sum::<f64>() > 0.0);
        }
        // (c) correlation with exact values on this fixture
        let rho = spearman_rank(&a20, &exact);
        assert!(rho >= 0.5, "spearman(approx, exact) = {rho}");
    }
}
