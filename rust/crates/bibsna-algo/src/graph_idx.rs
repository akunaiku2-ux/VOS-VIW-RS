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
use bibsna_model::{emit_progress, CancellationToken, Graph, ProgressCallback, ProgressEvent};
use std::collections::{BTreeSet, HashMap};

/// Distances and predecessor indices produced by a graph traversal.
pub type TraversalResult<T> = (Vec<Option<T>>, Vec<Option<usize>>);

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
        Self::build_impl(graph, None)
    }

    /// Cancellable variant of [`Self::build`]: validates and indexes with a
    /// checkpoint every 4.096 nodes/edges (see
    /// [`bibsna_model::Graph::validate_cancellable`] and
    /// [`bibsna_model::Graph::index_map_cancellable`]), and checks the token
    /// every 8.192 stored edges while filling adjacency lists. Returns
    /// `Err(AlgoError::Cancelled)` when the token is cancelled.
    pub fn build_cancellable(graph: &Graph, token: &CancellationToken) -> Result<Self> {
        Self::build_impl(graph, Some(token))
    }

    fn build_impl(graph: &Graph, token: Option<&CancellationToken>) -> Result<Self> {
        match token {
            Some(token) => graph.validate_cancellable(token)?,
            None => graph.validate()?,
        }
        let index = match token {
            Some(token) => graph.index_map_cancellable(token)?,
            None => graph.index_map(),
        };
        let n = graph.nodes.len();
        let mut out_adj = vec![Vec::new(); n];
        let mut in_adj = vec![Vec::new(); n];
        let mut und_adj = vec![Vec::new(); n];
        let mut edges = Vec::with_capacity(graph.edges.len());
        for (edge_index, e) in graph.edges.iter().enumerate() {
            if let Some(token) = token {
                if edge_index.is_multiple_of(8192) {
                    token.check()?;
                }
            }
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

    fn bfs_distances_impl(
        adj: &[Vec<(usize, f64)>],
        source: usize,
        max_depth: Option<usize>,
        mut on_visit: impl FnMut(usize, usize) -> Result<()>,
    ) -> Result<TraversalResult<usize>> {
        if source >= adj.len() {
            return Err(AlgoError::InvalidParameter(
                "source index out of bounds".to_string(),
            ));
        }
        let n = adj.len();
        let mut dist: Vec<Option<usize>> = vec![None; n];
        let mut pred: Vec<Option<usize>> = vec![None; n];
        let mut queue: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
        dist[source] = Some(0);
        queue.push_back(source);
        let mut processed = 0usize;
        while let Some(v) = queue.pop_front() {
            on_visit(v, processed)?;
            processed += 1;
            let d = dist[v].unwrap_or(0);
            if max_depth.map(|limit| d >= limit).unwrap_or(false) {
                continue;
            }
            for &(to, _) in &adj[v] {
                match dist[to] {
                    None => {
                        dist[to] = Some(d + 1);
                        pred[to] = Some(v);
                        queue.push_back(to);
                    }
                    Some(existing)
                        if existing == d + 1
                            && pred[to].map(|predecessor| v < predecessor).unwrap_or(false) =>
                    {
                        pred[to] = Some(v);
                    }
                    _ => {}
                }
            }
        }
        Ok((dist, pred))
    }

    /// Breadth-first distances (unweighted hops) from `source` over `adj`.
    ///
    /// This legacy signature is preserved. New callers that need cooperative
    /// cancellation or progress should use [`Self::bfs_distances_cancellable`].
    pub fn bfs_distances(adj: &[Vec<(usize, f64)>], source: usize) -> Vec<Option<usize>> {
        assert!(source < adj.len(), "source index out of bounds");
        match Self::bfs_distances_impl(adj, source, None, |_, _| Ok(())) {
            Ok((dist, _)) => dist,
            Err(_) => unreachable!("legacy BFS callback is infallible"),
        }
    }

    /// Cancellable BFS with progress at each visited node.
    pub fn bfs_distances_cancellable(
        adj: &[Vec<(usize, f64)>],
        source: usize,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<Vec<Option<usize>>> {
        Ok(Self::bfs_tree_cancellable(adj, source, None, token, progress)?.0)
    }

    /// Cancellable BFS distances and predecessors for deterministic path
    /// reconstruction. The source has distance zero and no predecessor.
    /// `max_depth` optionally stops expansion beyond that many hops.
    pub fn bfs_tree_cancellable(
        adj: &[Vec<(usize, f64)>],
        source: usize,
        max_depth: Option<usize>,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<TraversalResult<usize>> {
        let n = adj.len();
        let mut visited = 0usize;
        let result = Self::bfs_distances_impl(adj, source, max_depth, |_, processed| {
            token.check()?;
            let completed = processed + 1;
            visited = completed;
            let fraction = if n == 0 {
                1.0
            } else {
                completed as f64 / n as f64
            };
            emit_progress(
                progress,
                ProgressEvent::new("path", "bfs", fraction, "traversing graph")
                    .with_counts(completed as u64, n as u64),
            );
            Ok(())
        })?;
        token.check()?;
        emit_progress(
            progress,
            ProgressEvent::new("path", "bfs", 1.0, "traversal complete")
                .with_counts(visited as u64, n as u64),
        );
        Ok(result)
    }

    fn dijkstra_impl(
        adj: &[Vec<(usize, f64)>],
        source: usize,
        mut on_visit: impl FnMut(usize, usize) -> Result<()>,
    ) -> Result<TraversalResult<f64>> {
        if source >= adj.len() {
            return Err(AlgoError::InvalidParameter(
                "source index out of bounds".to_string(),
            ));
        }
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
        let mut processed = 0usize;
        while let Some(std::cmp::Reverse((_, v))) = heap.pop() {
            on_visit(v, processed)?;
            processed += 1;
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
        Ok((dist, pred))
    }

    /// Dijkstra distances + predecessors (deterministic tie-break: smaller
    /// predecessor index wins). Edge weights are distances (costs).
    ///
    /// This legacy signature is preserved. New callers that need cooperative
    /// cancellation or progress should use [`Self::dijkstra_cancellable`].
    pub fn dijkstra(adj: &[Vec<(usize, f64)>], source: usize) -> TraversalResult<f64> {
        assert!(source < adj.len(), "source index out of bounds");
        match Self::dijkstra_impl(adj, source, |_, _| Ok(())) {
            Ok(result) => result,
            Err(_) => unreachable!("legacy Dijkstra callback is infallible"),
        }
    }

    /// Cancellable Dijkstra with progress for each settled heap node.
    pub fn dijkstra_cancellable(
        adj: &[Vec<(usize, f64)>],
        source: usize,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<TraversalResult<f64>> {
        let n = adj.len();
        let mut reported = vec![false; n];
        let result = Self::dijkstra_impl(adj, source, |v, _| {
            token.check()?;
            if let Some(seen) = reported.get_mut(v) {
                if !*seen {
                    *seen = true;
                    let completed = reported.iter().filter(|&&value| value).count();
                    let fraction = if n == 0 {
                        1.0
                    } else {
                        completed as f64 / n as f64
                    };
                    emit_progress(
                        progress,
                        ProgressEvent::new("path", "dijkstra", fraction, "traversing graph")
                            .with_counts(completed as u64, n as u64),
                    );
                }
            }
            Ok(())
        })?;
        token.check()?;
        emit_progress(
            progress,
            ProgressEvent::new("path", "dijkstra", 1.0, "traversal complete").with_counts(
                reported.iter().filter(|&&value| value).count() as u64,
                n as u64,
            ),
        );
        Ok(result)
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
    fn build_cancellable_precancelled_token() {
        let g = path_graph();
        let token = bibsna_model::CancellationToken::new();
        token.cancel();
        assert_eq!(
            IndexedGraph::build_cancellable(&g, &token).map(|idx| idx.n),
            Err(crate::error::AlgoError::Cancelled)
        );
    }

    #[test]
    fn build_cancellable_matches_build() {
        let g = path_graph();
        let token = bibsna_model::CancellationToken::new();
        let plain = IndexedGraph::build(&g).expect("plain");
        let cancelled = IndexedGraph::build_cancellable(&g, &token).expect("cancellable");
        assert_eq!(plain.n, cancelled.n);
        assert_eq!(plain.edges, cancelled.edges);
        assert_eq!(plain.out_adj.len(), cancelled.out_adj.len());
        assert_eq!(plain.und_adj.len(), cancelled.und_adj.len());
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
    fn bfs_predecessor_tie_break_is_independent_of_edge_order() {
        let adjacency = vec![
            vec![(2, 1.0), (1, 1.0)],
            vec![(3, 1.0)],
            vec![(3, 1.0)],
            vec![],
        ];
        let (_, predecessors) = IndexedGraph::bfs_tree_cancellable(
            &adjacency,
            0,
            None,
            &CancellationToken::new(),
            &None,
        )
        .expect("BFS tree");
        assert_eq!(predecessors[3], Some(1));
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
