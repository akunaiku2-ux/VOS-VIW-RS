//! Index-based adjacency representation built from [`bibsna_model::Graph`].
//!
//! The canonical model stores endpoints as string ids (ADR-0007). Algorithms
//! convert once to integer-indexed adjacency:
//! - `out_adj[i]`: `(target, weight)` for each stored edge i→target.
//! - `in_adj[i]`: `(source, weight)` for each stored edge source→i
//!   (the transpose used by SCC / directed eigenvector).
//! - `und_adj[i]`: symmetric closure; an undirected self-loop appears twice
//!   so undirected degree counts it twice (standard convention).
//!
//! Multiedges are preserved as parallel adjacency entries; algorithms that
//! need a simple graph build their own projection from these lists.

use crate::error::{AlgoError, Result};
use bibsna_model::Graph;
use std::collections::{BTreeSet, HashMap};

/// Integer-indexed view of a graph, aligned with node insertion order.
#[derive(Debug, Clone)]
pub struct IndexedGraph {
    pub n: usize,
    pub directed: bool,
    pub out_adj: Vec<Vec<(usize, f64)>>,
    pub in_adj: Vec<Vec<(usize, f64)>>,
    pub und_adj: Vec<Vec<(usize, f64)>>,
    /// Raw stored edge list as (source_idx, target_idx, weight).
    pub edges: Vec<(usize, usize, f64)>,
}

impl IndexedGraph {
    /// Build and validate the indexed view.
    pub fn build(graph: &Graph) -> Result<Self> {
        graph.validate()?;
        let index = graph.index_map();
        let n = graph.nodes.len();
        let mut out_adj = vec![Vec::new(); n];
        let mut in_adj = vec![Vec::new(); n];
        let mut und_adj = vec![Vec::new(); n];
        let mut edges = Vec::with_capacity(graph.edges.len());
        for e in &graph.edges {
            let (Some(&u), Some(&v)) = (index.get(&e.source), index.get(&e.target)) else {
                return Err(AlgoError::InvalidGraph(format!(
                    "edge endpoint missing: {} -> {}",
                    e.source, e.target
                )));
            };
            edges.push((u, v, e.weight));
            out_adj[u].push((v, e.weight));
            in_adj[v].push((u, e.weight));
            if graph.directed {
                und_adj[u].push((v, e.weight));
                if u != v {
                    und_adj[v].push((u, e.weight));
                } else {
                    und_adj[u].push((v, e.weight));
                }
            } else {
                und_adj[u].push((v, e.weight));
                und_adj[v].push((u, e.weight));
            }
        }
        Ok(Self {
            n,
            directed: graph.directed,
            out_adj,
            in_adj,
            und_adj,
            edges,
        })
    }

    /// Undirected degree (self-loop counts 2).
    pub fn undirected_degree(&self, v: usize) -> usize {
        self.und_adj[v].len()
    }

    /// Simple undirected adjacency sets (deduped, loops removed), sorted.
    pub fn simple_undirected(&self) -> Vec<Vec<usize>> {
        let mut sets: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); self.n];
        for &(u, v, _) in &self.edges {
            if u == v {
                continue;
            }
            sets[u].insert(v);
            sets[v].insert(u);
        }
        sets.into_iter().map(|s| s.into_iter().collect()).collect()
    }

    /// Simple directed adjacency sets (deduped, loops removed), sorted.
    pub fn simple_directed_out(&self) -> Vec<Vec<usize>> {
        let mut sets: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); self.n];
        for &(u, v, _) in &self.edges {
            if u != v {
                sets[u].insert(v);
            }
        }
        sets.into_iter().map(|s| s.into_iter().collect()).collect()
    }

    /// Weakly connected components (sorted node lists; components ordered by
    /// decreasing size then smallest node index for determinism).
    pub fn weakly_connected_components(&self) -> Vec<Vec<usize>> {
        let mut visited = vec![false; self.n];
        let mut components = Vec::new();
        for start in 0..self.n {
            if visited[start] {
                continue;
            }
            let mut stack = vec![start];
            let mut component = Vec::new();
            while let Some(v) = stack.pop() {
                if visited[v] {
                    continue;
                }
                visited[v] = true;
                component.push(v);
                for &(to, _) in &self.und_adj[v] {
                    if !visited[to] {
                        stack.push(to);
                    }
                }
            }
            component.sort_unstable();
            components.push(component);
        }
        components.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a[0].cmp(&b[0])));
        components
    }

    /// Strongly connected components via iterative Kosaraju.
    /// For undirected graphs this coincides with weak components.
    pub fn strongly_connected_components(&self) -> Vec<Vec<usize>> {
        if !self.directed {
            return self.weakly_connected_components();
        }
        let n = self.n;
        let mut visited = vec![false; n];
        let mut order: Vec<usize> = Vec::with_capacity(n);
        for start in 0..n {
            if visited[start] {
                continue;
            }
            // Iterative DFS producing finishing order.
            let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
            visited[start] = true;
            while let Some(&(v, idx)) = stack.last() {
                if idx < self.out_adj[v].len() {
                    let (to, _) = self.out_adj[v][idx];
                    if let Some(top) = stack.last_mut() {
                        top.1 += 1;
                    }
                    if !visited[to] {
                        visited[to] = true;
                        stack.push((to, 0));
                    }
                } else {
                    order.push(v);
                    stack.pop();
                }
            }
        }
        let mut assigned = vec![false; n];
        let mut components = Vec::new();
        for &start in order.iter().rev() {
            if assigned[start] {
                continue;
            }
            let mut stack = vec![start];
            let mut component = Vec::new();
            while let Some(v) = stack.pop() {
                if assigned[v] {
                    continue;
                }
                assigned[v] = true;
                component.push(v);
                for &(to, _) in &self.in_adj[v] {
                    if !assigned[to] {
                        stack.push(to);
                    }
                }
            }
            component.sort_unstable();
            components.push(component);
        }
        components.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a[0].cmp(&b[0])));
        components
    }

    /// Breadth-first distances (unweighted hops) from `source` over `adj`.
    pub fn bfs_distances(adj: &[Vec<(usize, f64)>], source: usize) -> Vec<Option<usize>> {
        let n = adj.len();
        let mut dist: Vec<Option<usize>> = vec![None; n];
        let mut queue: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
        dist[source] = Some(0);
        queue.push_back(source);
        while let Some(v) = queue.pop_front() {
            let d = dist[v].unwrap_or(0);
            for &(to, _) in &adj[v] {
                if dist[to].is_none() {
                    dist[to] = Some(d + 1);
                    queue.push_back(to);
                }
            }
        }
        dist
    }

    /// Dijkstra distances + predecessors (deterministic tie-break: smaller
    /// predecessor index wins). Edge weights are distances (costs).
    pub fn dijkstra(
        adj: &[Vec<(usize, f64)>],
        source: usize,
    ) -> (Vec<Option<f64>>, Vec<Option<usize>>) {
        let n = adj.len();
        let mut dist: Vec<Option<f64>> = vec![None; n];
        let mut pred: Vec<Option<usize>> = vec![None; n];
        // Lazy binary heap ordered by (dist, node).
        let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<(u64, usize)>> =
            std::collections::BinaryHeap::new();
        dist[source] = Some(0.0);
        heap.push(std::cmp::Reverse((0, source)));
        let to_key = |d: f64| -> u64 {
            // weights are finite & >= 0 in validated uses; quantize for heap keys
            (d * 1_000_000_000.0) as u64
        };
        while let Some(std::cmp::Reverse((_, v))) = heap.pop() {
            let dv = dist[v].unwrap_or(f64::INFINITY);
            for &(to, w) in &adj[v] {
                if to == v {
                    continue;
                }
                let nd = dv + w;
                let better = match dist[to] {
                    None => true,
                    Some(cur) => {
                        nd < cur - 1e-12
                            || ((nd - cur).abs() <= 1e-12
                                && pred[to].map(|p| v < p).unwrap_or(false))
                    }
                };
                if better {
                    dist[to] = Some(nd);
                    pred[to] = Some(v);
                    heap.push(std::cmp::Reverse((to_key(nd), to)));
                }
            }
        }
        (dist, pred)
    }

    /// Node id → index lookup helper.
    pub fn index_of(graph: &Graph, node_id: &str) -> Option<usize> {
        graph.nodes.iter().position(|n| n.id == node_id)
    }

    /// Build an id→index map (used by several algorithms).
    pub fn id_map(graph: &Graph) -> HashMap<String, usize> {
        graph.index_map()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge};

    fn path_graph() -> Graph {
        let mut b = GraphBuilder::new(true);
        for id in ["a", "b", "c"] {
            b.add_node(id, id);
        }
        b.add_edge(GraphEdge::new("a", "b", 1.0)).expect("e");
        b.add_edge(GraphEdge::new("b", "c", 1.0)).expect("e");
        b.build()
    }

    #[test]
    fn components_directed_cycle_vs_path() {
        let g = path_graph();
        let idx = IndexedGraph::build(&g).expect("idx");
        assert_eq!(idx.weakly_connected_components().len(), 1);
        assert_eq!(idx.strongly_connected_components().len(), 3);

        let mut b = GraphBuilder::new(true);
        for id in ["a", "b", "c"] {
            b.add_node(id, id);
        }
        b.add_edge(GraphEdge::new("a", "b", 1.0)).expect("e");
        b.add_edge(GraphEdge::new("b", "c", 1.0)).expect("e");
        b.add_edge(GraphEdge::new("c", "a", 1.0)).expect("e");
        let idx = IndexedGraph::build(&b.build()).expect("idx");
        assert_eq!(idx.strongly_connected_components().len(), 1);
    }

    #[test]
    fn bfs_and_dijkstra() {
        let g = Graph {
            directed: true,
            nodes: vec![
                bibsna_model::GraphNode::new("a", "a"),
                bibsna_model::GraphNode::new("b", "b"),
                bibsna_model::GraphNode::new("c", "c"),
            ],
            edges: vec![
                GraphEdge::new("a", "b", 5.0),
                GraphEdge::new("a", "c", 1.0),
                GraphEdge::new("c", "b", 1.0),
            ],
            name: None,
            metadata: serde_json::Value::Null,
        };
        let idx = IndexedGraph::build(&g).expect("idx");
        let dist = IndexedGraph::bfs_distances(&idx.out_adj, 0);
        assert_eq!(dist, vec![Some(0), Some(1), Some(1)]);
        let (wdist, pred) = IndexedGraph::dijkstra(&idx.out_adj, 0);
        assert_eq!(wdist[1], Some(2.0));
        assert_eq!(pred[1], Some(2));
    }
}
