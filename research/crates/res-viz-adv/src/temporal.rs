//! Dynamic temporal network metrics and structural variation (spec T3-15).
//!
//! For each time slice the module computes `density`, `avg_degree`,
//! `modularity` and betweenness centrality. Communities come from a
//! deterministic label propagation (ties go to the smaller label), and the
//! modularity is evaluated on that partition. Between consecutive slices it
//! reports centrality deltas `ΔC = C_t − C_{t−1}` and *structural variation
//! edges*: new edges that join two communities of the previous slice. Frames
//! are emitted as numbered SVG files (`frame_001.svg`, …).

#![allow(clippy::needless_range_loop)]

use crate::{VizError, VizResult, palette};
use res_svg::SvgDoc;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Largest number of nodes per slice, to keep betweenness affordable.
pub const MAX_NODES: usize = 500;

/// One time slice: an undirected graph with a label (e.g. the year).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Slice label.
    pub label: i32,
    /// Node identifiers (unique).
    pub nodes: Vec<String>,
    /// Undirected edges between node identifiers.
    pub edges: Vec<(String, String)>,
}

/// Metrics of one slice.
#[derive(Debug, Clone, PartialEq)]
pub struct SliceMetrics {
    /// Slice label.
    pub label: i32,
    /// Number of nodes.
    pub nodes: usize,
    /// Number of distinct undirected edges.
    pub edges: usize,
    /// `2m / (n (n−1))`, 0 when `n < 2`.
    pub density: f64,
    /// `2m / n`.
    pub avg_degree: f64,
    /// Newman modularity of the label-propagation partition.
    pub modularity: f64,
    /// Number of communities.
    pub communities: usize,
}

/// A structural variation edge: new in `label`, joining two previous communities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variation {
    /// Label of the slice where the edge first appears.
    pub label: i32,
    /// First endpoint (sorted).
    pub a: String,
    /// Second endpoint (sorted).
    pub b: String,
}

/// Full temporal analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    /// One metrics row per slice.
    pub metrics: Vec<SliceMetrics>,
    /// Betweenness per slice, keyed by node id.
    pub betweenness: Vec<BTreeMap<String, f64>>,
    /// `deltas[t]` is `C_{t+1} − C_t` for the nodes of either slice (missing = 0).
    pub deltas: Vec<BTreeMap<String, f64>>,
    /// Structural variation edges across all consecutive pairs.
    pub variations: Vec<Variation>,
}

type Adjacency = BTreeMap<String, BTreeSet<String>>;

fn adjacency(snapshot: &Snapshot) -> VizResult<Adjacency> {
    if snapshot.nodes.len() > MAX_NODES {
        return Err(VizError::InvalidInput(format!(
            "slice {} exceeds {MAX_NODES} nodes",
            snapshot.label
        )));
    }
    let mut adj: Adjacency = BTreeMap::new();
    for node in &snapshot.nodes {
        if node.trim().is_empty() {
            return Err(VizError::InvalidInput("empty node id".into()));
        }
        if adj.insert(node.clone(), BTreeSet::new()).is_some() {
            return Err(VizError::InvalidInput(format!("duplicate node {node}")));
        }
    }
    for (u, v) in &snapshot.edges {
        if u == v {
            continue;
        }
        if !adj.contains_key(u) || !adj.contains_key(v) {
            return Err(VizError::InvalidInput(format!(
                "edge {u}–{v} references an unknown node"
            )));
        }
        adj.entry(u.clone()).or_default().insert(v.clone());
        adj.entry(v.clone()).or_default().insert(u.clone());
    }
    Ok(adj)
}

/// Deterministic label propagation. Returns a community index per node.
fn communities(adj: &Adjacency) -> BTreeMap<String, usize> {
    let mut label: BTreeMap<String, usize> = adj
        .keys()
        .enumerate()
        .map(|(i, k)| (k.clone(), i))
        .collect();
    for _ in 0..50 {
        let mut changed = false;
        for (node, nbrs) in adj {
            let mut freq: BTreeMap<usize, usize> = BTreeMap::new();
            for nb in nbrs {
                *freq.entry(label[nb]).or_insert(0) += 1;
            }
            let best = freq
                .iter()
                .max_by(|x, y| x.1.cmp(y.1).then(y.0.cmp(x.0)))
                .map_or(label[node], |(l, _)| *l);
            if best != label[node] {
                label.insert(node.clone(), best);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // Renumber communities by first appearance in sorted node order.
    let mut remap: BTreeMap<usize, usize> = BTreeMap::new();
    for l in label.values_mut() {
        let next = remap.len();
        *l = *remap.entry(*l).or_insert(next);
    }
    label
}

/// Newman modularity `Q = (1/2m) Σ_{uv} (A_uv − k_u k_v / 2m) δ(c_u, c_v)`.
fn modularity(adj: &Adjacency, part: &BTreeMap<String, usize>) -> f64 {
    let two_m: f64 = adj.values().map(|s| s.len() as f64).sum();
    if two_m <= 0.0 {
        return 0.0;
    }
    let mut q = 0.0;
    for (u, nu) in adj {
        for v in adj.keys() {
            if part[u] != part[v] {
                continue;
            }
            let a = f64::from(u8::from(nu.contains(v)));
            q += a - (nu.len() as f64) * (adj[v].len() as f64) / two_m;
        }
    }
    q / two_m
}

/// Unweighted betweenness centrality (Brandes), undirected, each pair counted once.
fn betweenness(adj: &Adjacency) -> BTreeMap<String, f64> {
    let names: Vec<&String> = adj.keys().collect();
    let index: BTreeMap<&String, usize> = names.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let nbrs: Vec<Vec<usize>> = names
        .iter()
        .map(|n| adj[*n].iter().map(|m| index[m]).collect())
        .collect();
    let n = names.len();
    let mut cb = vec![0.0; n];
    for s in 0..n {
        let mut stack = Vec::new();
        let mut pred: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut sigma = vec![0.0_f64; n];
        let mut dist = vec![-1_i64; n];
        sigma[s] = 1.0;
        dist[s] = 0;
        let mut queue = VecDeque::from([s]);
        while let Some(v) = queue.pop_front() {
            stack.push(v);
            for &w in &nbrs[v] {
                if dist[w] < 0 {
                    dist[w] = dist[v] + 1;
                    queue.push_back(w);
                }
                if dist[w] == dist[v] + 1 {
                    sigma[w] += sigma[v];
                    pred[w].push(v);
                }
            }
        }
        let mut delta = vec![0.0_f64; n];
        while let Some(w) = stack.pop() {
            for &v in &pred[w] {
                delta[v] += sigma[v] / sigma[w] * (1.0 + delta[w]);
            }
            if w != s {
                cb[w] += delta[w];
            }
        }
    }
    names
        .iter()
        .enumerate()
        .map(|(i, n)| ((*n).clone(), cb[i] / 2.0))
        .collect()
}

fn edge_key(u: &str, v: &str) -> (String, String) {
    if u <= v {
        (u.to_string(), v.to_string())
    } else {
        (v.to_string(), u.to_string())
    }
}

/// Analyse a sequence of snapshots (at least one, in chronological order).
pub fn analyse(snapshots: &[Snapshot]) -> VizResult<Analysis> {
    if snapshots.is_empty() {
        return Err(VizError::InvalidInput("no time slices".into()));
    }
    let mut metrics = Vec::with_capacity(snapshots.len());
    let mut bc = Vec::with_capacity(snapshots.len());
    let mut parts = Vec::with_capacity(snapshots.len());
    let mut adjs = Vec::with_capacity(snapshots.len());
    for snap in snapshots {
        let adj = adjacency(snap)?;
        let part = communities(&adj);
        let n = adj.len() as f64;
        let m: f64 = adj.values().map(|s| s.len() as f64).sum::<f64>() / 2.0;
        metrics.push(SliceMetrics {
            label: snap.label,
            nodes: adj.len(),
            edges: m as usize,
            density: if n < 2.0 {
                0.0
            } else {
                2.0 * m / (n * (n - 1.0))
            },
            avg_degree: if n == 0.0 { 0.0 } else { 2.0 * m / n },
            modularity: modularity(&adj, &part),
            communities: part.values().copied().collect::<BTreeSet<usize>>().len(),
        });
        bc.push(betweenness(&adj));
        parts.push(part);
        adjs.push(adj);
    }

    let mut deltas = Vec::new();
    let mut variations = Vec::new();
    for t in 1..snapshots.len() {
        let keys: BTreeSet<&String> = bc[t].keys().chain(bc[t - 1].keys()).collect();
        let delta: BTreeMap<String, f64> = keys
            .into_iter()
            .map(|k| {
                let now = bc[t].get(k).copied().unwrap_or(0.0);
                let before = bc[t - 1].get(k).copied().unwrap_or(0.0);
                (k.clone(), now - before)
            })
            .collect();
        deltas.push(delta);

        let prev_edges: BTreeSet<(String, String)> = adjs[t - 1]
            .iter()
            .flat_map(|(u, nb)| nb.iter().map(move |v| edge_key(u, v)))
            .collect();
        for (u, v) in &snapshots[t].edges {
            if u == v {
                continue;
            }
            let key = edge_key(u, v);
            if prev_edges.contains(&key) {
                continue;
            }
            let (Some(pu), Some(pv)) = (parts[t - 1].get(u), parts[t - 1].get(v)) else {
                continue;
            };
            if pu != pv {
                variations.push(Variation {
                    label: snapshots[t].label,
                    a: key.0,
                    b: key.1,
                });
            }
        }
    }
    variations.sort_by(|x, y| (x.label, &x.a, &x.b).cmp(&(y.label, &y.a, &y.b)));
    variations.dedup();
    Ok(Analysis {
        metrics,
        betweenness: bc,
        deltas,
        variations,
    })
}

/// Numbered SVG frames, one per slice: `frame_001.svg`, `frame_002.svg`, …
///
/// Nodes sit on a circle and are coloured by their community in that slice.
pub fn frames(snapshots: &[Snapshot]) -> VizResult<Vec<(String, String)>> {
    const W: f64 = 800.0;
    const CX: f64 = 400.0;
    const CY: f64 = 400.0;
    const R: f64 = 300.0;
    let mut out = Vec::with_capacity(snapshots.len());
    for (i, snap) in snapshots.iter().enumerate() {
        let adj = adjacency(snap)?;
        let part = communities(&adj);
        let names: Vec<&String> = adj.keys().collect();
        let n = names.len().max(1) as f64;
        let pos: BTreeMap<&String, (f64, f64)> = names
            .iter()
            .enumerate()
            .map(|(k, name)| {
                let angle = std::f64::consts::TAU * k as f64 / n;
                (*name, (CX + R * angle.cos(), CY + R * angle.sin()))
            })
            .collect();
        let mut doc = SvgDoc::new(W, W)?;
        doc.rect(0.0, 0.0, W, W, "#ffffff")?;
        doc.text(20.0, 40.0, &snap.label.to_string())?;
        for (u, v) in &snap.edges {
            if let (Some(&(x1, y1)), Some(&(x2, y2))) = (pos.get(u), pos.get(v)) {
                doc.line(x1, y1, x2, y2, "#bbbbbb")?;
            }
        }
        for name in &names {
            let (x, y) = pos[name];
            doc.circle(x, y, 6.0, palette(part[*name]))?;
        }
        out.push((format!("frame_{:03}.svg", i + 1), doc.finish()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(label: i32, nodes: &[&str], edges: &[(&str, &str)]) -> Snapshot {
        Snapshot {
            label,
            nodes: nodes.iter().map(|s| (*s).to_string()).collect(),
            edges: edges
                .iter()
                .map(|(a, b)| ((*a).to_string(), (*b).to_string()))
                .collect(),
        }
    }

    #[test]
    fn triangle_metrics() -> VizResult<()> {
        let s = snap(
            2000,
            &["a", "b", "c"],
            &[("a", "b"), ("b", "c"), ("c", "a")],
        );
        let an = analyse(&[s])?;
        let m = &an.metrics[0];
        assert_eq!(m.edges, 3);
        assert!((m.density - 1.0).abs() < 1e-12);
        assert!((m.avg_degree - 2.0).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn path_betweenness_centre_is_highest() -> VizResult<()> {
        let s = snap(2000, &["a", "b", "c"], &[("a", "b"), ("b", "c")]);
        let an = analyse(&[s])?;
        assert!((an.betweenness[0]["b"] - 1.0).abs() < 1e-12);
        assert!(an.betweenness[0]["a"].abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn detects_bridge_between_previous_communities() -> VizResult<()> {
        let first = snap(2000, &["a", "b", "c", "d"], &[("a", "b"), ("c", "d")]);
        let second = snap(
            2001,
            &["a", "b", "c", "d"],
            &[("a", "b"), ("c", "d"), ("b", "c")],
        );
        let an = analyse(&[first, second])?;
        assert_eq!(an.variations.len(), 1);
        assert_eq!(an.variations[0].label, 2001);
        assert_eq!(
            (an.variations[0].a.as_str(), an.variations[0].b.as_str()),
            ("b", "c")
        );
        Ok(())
    }

    #[test]
    fn unknown_edge_endpoint_is_rejected() {
        let bad = snap(2000, &["a"], &[("a", "zzz")]);
        assert!(analyse(&[bad]).is_err());
    }

    #[test]
    fn frames_are_numbered() -> VizResult<()> {
        let s = snap(2000, &["a", "b"], &[("a", "b")]);
        let out = frames(&[s.clone(), s])?;
        assert_eq!(out[0].0, "frame_001.svg");
        assert_eq!(out[1].0, "frame_002.svg");
        assert!(out[0].1.contains("<circle"));
        Ok(())
    }
}
