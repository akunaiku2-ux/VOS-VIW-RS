//! T1-04 weighted shortest citation path (Dijkstra).
//!
//! The caller supplies the edge weights, typically the inverse similarity so
//! that strongly related papers form cheap hops. Weights must be finite and
//! strictly positive.

use crate::{Adjacency, DiscoveryError, DiscoveryResult, PaperId};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};

#[derive(Debug, Clone)]
struct State {
    cost: f64,
    node: PaperId,
}

impl PartialEq for State {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for State {}

impl Ord for State {
    // Reversed so that `BinaryHeap` pops the cheapest state first.
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| other.node.cmp(&self.node))
    }
}

impl PartialOrd for State {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Cheapest path `from → to` under `weights[(u, v)]`.
///
/// Returns the node sequence and its total cost, or `None` when `to` is
/// unreachable. Traverses `adj` as given; pass [`crate::symmetric_closure`] for
/// undirected search (the weight map must then contain both directions).
pub fn weighted_shortest_path(
    adj: &Adjacency,
    weights: &BTreeMap<(PaperId, PaperId), f64>,
    from: &str,
    to: &str,
) -> DiscoveryResult<Option<(Vec<PaperId>, f64)>> {
    for ((u, v), &w) in weights {
        if !(w.is_finite() && w > 0.0) {
            return Err(DiscoveryError::InvalidInput(format!(
                "weight {u}->{v} must be finite and > 0"
            )));
        }
    }
    if from == to {
        return Ok(Some((vec![from.to_string()], 0.0)));
    }

    let mut dist: BTreeMap<PaperId, f64> = BTreeMap::new();
    let mut prev: BTreeMap<PaperId, PaperId> = BTreeMap::new();
    let mut heap = BinaryHeap::new();
    dist.insert(from.to_string(), 0.0);
    heap.push(State {
        cost: 0.0,
        node: from.to_string(),
    });

    while let Some(State { cost, node }) = heap.pop() {
        if node == to {
            break;
        }
        if cost > dist.get(&node).copied().unwrap_or(f64::INFINITY) {
            continue;
        }
        let Some(neighbours) = adj.get(&node) else {
            continue;
        };
        for next in neighbours {
            let Some(&w) = weights.get(&(node.clone(), next.clone())) else {
                return Err(DiscoveryError::InvalidInput(format!(
                    "missing weight for {node}->{next}"
                )));
            };
            let candidate = cost + w;
            if !candidate.is_finite() {
                return Err(DiscoveryError::InvalidInput(format!(
                    "path cost overflowed at {node}->{next}"
                )));
            }
            if candidate < dist.get(next).copied().unwrap_or(f64::INFINITY) {
                dist.insert(next.clone(), candidate);
                prev.insert(next.clone(), node.clone());
                heap.push(State {
                    cost: candidate,
                    node: next.clone(),
                });
            }
        }
    }

    let Some(&total) = dist.get(to) else {
        return Ok(None);
    };
    let mut path = vec![to.to_string()];
    let mut cursor = to.to_string();
    while let Some(p) = prev.get(&cursor) {
        path.push(p.clone());
        cursor = p.clone();
    }
    path.reverse();
    Ok(Some((path, total)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(edges: &[(&str, &str, f64)]) -> (Adjacency, BTreeMap<(PaperId, PaperId), f64>) {
        let mut adj: Adjacency = BTreeMap::new();
        let mut weights = BTreeMap::new();
        for &(u, v, w) in edges {
            adj.entry(u.to_string()).or_default().insert(v.to_string());
            weights.insert((u.to_string(), v.to_string()), w);
        }
        (adj, weights)
    }

    #[test]
    fn picks_the_cheaper_route_not_the_shorter_one() -> DiscoveryResult<()> {
        // Direct A→C costs 10; A→B→C costs 1 + 2 = 3.
        let (adj, w) = graph(&[("A", "C", 10.0), ("A", "B", 1.0), ("B", "C", 2.0)]);
        let (path, cost) = weighted_shortest_path(&adj, &w, "A", "C")?
            .ok_or_else(|| DiscoveryError::InvalidInput("expected a path".into()))?;
        assert_eq!(path, ["A", "B", "C"]);
        assert!((cost - 3.0).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn single_node_without_edges_resolves_to_itself_only() -> DiscoveryResult<()> {
        // §36.2 case 2: explicit one-node graph.
        let mut adj: Adjacency = BTreeMap::new();
        adj.insert("A".to_string(), Default::default());
        let weights: BTreeMap<(PaperId, PaperId), f64> = BTreeMap::new();
        assert_eq!(
            weighted_shortest_path(&adj, &weights, "A", "A")?,
            Some((vec!["A".to_string()], 0.0))
        );
        assert_eq!(weighted_shortest_path(&adj, &weights, "A", "B")?, None);
        Ok(())
    }

    #[test]
    fn two_nodes_one_edge_path_costs_the_edge_weight() -> DiscoveryResult<()> {
        // §36.2 case 3: explicit two-node, one-edge graph.
        let (adj, w) = graph(&[("A", "B", 2.5)]);
        let (path, cost) =
            weighted_shortest_path(&adj, &w, "A", "B")?.expect("direct edge reachable");
        assert_eq!(path, vec!["A".to_string(), "B".to_string()]);
        assert_eq!(cost, 2.5);
        Ok(())
    }

    #[test]
    fn path_cost_overflow_is_an_error_not_infinity() -> DiscoveryResult<()> {
        // Bagian 28 (audit): individually valid weights near f64::MAX can
        // overflow the accumulated path cost; that must surface as an
        // error, never as an infinite-cost "shortest" path.
        let (adj, w) = graph(&[("A", "B", 1e308), ("B", "C", 1e308)]);
        let result = weighted_shortest_path(&adj, &w, "A", "C");
        assert!(
            matches!(result, Err(DiscoveryError::InvalidInput(_))),
            "expected overflow error, got {result:?}"
        );
        Ok(())
    }

    #[test]
    fn duplicate_edges_collapse_in_the_adjacency_set() -> DiscoveryResult<()> {
        // §36.2 case 6: multi-edges cannot exist in the set-based
        // adjacency; inserting the same edge twice keeps exactly one entry
        // and pathfinding is unaffected.
        let (adj, mut w) = graph(&[
            ("A", "B", 1.0),
            ("A", "B", 1.0),
            ("B", "A", 1.0),
            ("B", "C", 1.0),
            ("C", "B", 1.0),
        ]);
        assert_eq!(adj["A"].len(), 1);
        let closed = crate::symmetric_closure(&adj);
        w.entry(("B".to_string(), "A".to_string())).or_insert(1.0);
        w.entry(("C".to_string(), "B".to_string())).or_insert(1.0);
        assert_eq!(closed["A"].len(), 1);
        assert_eq!(closed["B"].len(), 2);
        let (path, cost) =
            weighted_shortest_path(&closed, &w, "A", "C")?.expect("path through B reachable");
        assert_eq!(
            path,
            vec!["A".to_string(), "B".to_string(), "C".to_string()]
        );
        assert_eq!(cost, 2.0);
        Ok(())
    }

    #[test]
    fn unreachable_target_returns_none_and_same_node_is_zero() -> DiscoveryResult<()> {
        let (adj, w) = graph(&[("A", "B", 1.0)]);
        assert_eq!(weighted_shortest_path(&adj, &w, "B", "A")?, None);
        assert_eq!(
            weighted_shortest_path(&adj, &w, "A", "A")?,
            Some((vec!["A".to_string()], 0.0))
        );
        Ok(())
    }

    #[test]
    fn rejects_invalid_or_missing_weights() {
        let (adj, mut w) = graph(&[("A", "B", 1.0), ("B", "C", 1.0)]);
        w.insert(("A".into(), "B".into()), 0.0);
        assert!(weighted_shortest_path(&adj, &w, "A", "C").is_err());
        let mut adj2: Adjacency = BTreeMap::new();
        adj2.entry("A".to_string())
            .or_default()
            .insert("B".to_string());
        let w2: BTreeMap<(PaperId, PaperId), f64> = BTreeMap::new();
        assert!(weighted_shortest_path(&adj2, &w2, "A", "C").is_err());
    }

    #[test]
    fn tiny_positive_weights_are_accepted() -> DiscoveryResult<()> {
        // §36.2 "bobot sangat kecil": positive-but-tiny weights are valid
        // and still ordered correctly against a slightly larger direct edge.
        let (adj, w) = graph(&[("A", "C", 1e-10), ("A", "B", 1e-12), ("B", "C", 1e-12)]);
        let (path, cost) = weighted_shortest_path(&adj, &w, "A", "C")?
            .ok_or_else(|| DiscoveryError::InvalidInput("expected a path".into()))?;
        assert_eq!(path, ["A", "B", "C"]);
        assert!((cost - 2e-12).abs() < 1e-18, "cost {cost}");
        Ok(())
    }
}
