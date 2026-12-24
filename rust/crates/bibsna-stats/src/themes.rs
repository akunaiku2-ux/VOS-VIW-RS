//! Callon thematic-map metrics (centrality & density) per cluster.
//! See `docs/algorithms.md` §16.
//!
//! Conventions (Callon, Courtial & Laville 1991; as in Bibliometrix):
//! - centrality(c) = sum of weights of edges between cluster c and others.
//! - density(c) = (2 / (|c|·(|c|−1))) · sum of internal edge weights
//!   (0 for singletons).
//! - Quadrants split at the medians of the observed theme sets:
//!   high/high = Motor, high centrality/low density = Basic,
//!   low/high = Niche, low/low = EmergingOrDeclining. A value exactly
//!   at the median counts as high on both dimensions.

use crate::error::{Result, StatsError};
use bibsna_model::Graph;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Callon quadrant of a theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quadrant {
    Motor,
    Basic,
    Niche,
    EmergingOrDeclining,
}

/// Metrics for one thematic cluster.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeMetrics {
    pub cluster: u32,
    /// Node labels in graph order.
    pub terms: Vec<String>,
    pub centrality: f64,
    pub density: f64,
    pub quadrant: Quadrant,
}

fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    }
}

/// Compute Callon centrality/density and quadrants for a clustered
/// weighted undirected co-occurrence graph. `assignment` aligns with
/// `graph.nodes`.
pub fn callon_themes(graph: &Graph, assignment: &[u32]) -> Result<Vec<ThemeMetrics>> {
    if assignment.len() != graph.nodes.len() {
        return Err(StatsError::InvalidInput(
            "assignment length must equal node count".to_string(),
        ));
    }
    if graph.nodes.is_empty() {
        return Ok(Vec::new());
    }
    // Merge parallel edges into cluster-level sums.
    let index = graph.index_map();
    let mut internal: BTreeMap<u32, f64> = BTreeMap::new();
    let mut external: BTreeMap<u32, f64> = BTreeMap::new();
    let mut members: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for (i, node) in graph.nodes.iter().enumerate() {
        members
            .entry(assignment[i])
            .or_default()
            .push(node.label.clone());
    }
    for e in &graph.edges {
        if !e.weight.is_finite() {
            return Err(StatsError::InvalidInput(
                "non-finite edge weight in thematic graph".to_string(),
            ));
        }
        let (Some(&u), Some(&v)) = (index.get(&e.source), index.get(&e.target)) else {
            return Err(StatsError::InvalidInput(format!(
                "edge endpoint missing: {} -> {}",
                e.source, e.target
            )));
        };
        let (cu, cv) = (assignment[u], assignment[v]);
        if cu == cv {
            if u != v {
                *internal.entry(cu).or_default() += e.weight;
            }
        } else {
            *external.entry(cu).or_default() += e.weight;
            *external.entry(cv).or_default() += e.weight;
        }
    }
    let mut themes: Vec<ThemeMetrics> = Vec::new();
    for (cluster, terms) in &members {
        let size = terms.len();
        let density = if size < 2 {
            0.0
        } else {
            let w = internal.get(cluster).copied().unwrap_or(0.0);
            2.0 * w / (size as f64 * (size - 1) as f64)
        };
        themes.push(ThemeMetrics {
            cluster: *cluster,
            terms: terms.clone(),
            centrality: external.get(cluster).copied().unwrap_or(0.0),
            density,
            quadrant: Quadrant::EmergingOrDeclining,
        });
    }
    let centralities: Vec<f64> = themes.iter().map(|t| t.centrality).collect();
    let densities: Vec<f64> = themes.iter().map(|t| t.density).collect();
    let med_c = median(&centralities);
    let med_d = median(&densities);
    for t in themes.iter_mut() {
        let high_c = t.centrality >= med_c;
        let high_d = t.density >= med_d;
        t.quadrant = match (high_c, high_d) {
            (true, true) => Quadrant::Motor,
            (true, false) => Quadrant::Basic,
            (false, true) => Quadrant::Niche,
            (false, false) => Quadrant::EmergingOrDeclining,
        };
    }
    themes.sort_by(|a, b| {
        b.centrality
            .total_cmp(&a.centrality)
            .then_with(|| a.cluster.cmp(&b.cluster))
    });
    Ok(themes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge};

    fn clustered_graph() -> (Graph, Vec<u32>) {
        // Cluster 0: dense triangle a-b-c. Cluster 1: pair d-e weakly
        // linked to cluster 0. Cluster 2: isolated pair f-g.
        let mut b = GraphBuilder::new(false);
        for id in ["a", "b", "c", "d", "e", "f", "g"] {
            b.add_node(id, id);
        }
        for &(u, v, w) in &[
            ("a", "b", 2.0),
            ("b", "c", 2.0),
            ("c", "a", 2.0),
            ("d", "e", 0.5),
            ("f", "g", 1.0),
            ("c", "d", 3.0),
        ] {
            b.add_edge(GraphEdge::new(u, v, w)).expect("edge");
        }
        (b.build(), vec![0, 0, 0, 1, 1, 2, 2])
    }

    #[test]
    fn centrality_density_values() {
        let (g, assignment) = clustered_graph();
        let themes = callon_themes(&g, &assignment).expect("themes");
        assert_eq!(themes.len(), 3);
        let c0 = themes.iter().find(|t| t.cluster == 0).expect("c0");
        // external: c-d weight 3
        assert!((c0.centrality - 3.0).abs() < 1e-12);
        // density: internal sum 6 -> 2*6/(3*2) = 2
        assert!((c0.density - 2.0).abs() < 1e-12);
        let c2 = themes.iter().find(|t| t.cluster == 2).expect("c2");
        assert_eq!(c2.centrality, 0.0);
        // density: 2*1/(2*1) = 1
        assert!((c2.density - 1.0).abs() < 1e-12);
    }

    #[test]
    fn quadrants_assigned() {
        let (g, assignment) = clustered_graph();
        let themes = callon_themes(&g, &assignment).expect("themes");
        // median centrality = 3 (values 3,3,0 -> sorted 0,3,3 median 3)
        // median density = 1 (2, 0.5, 1)
        // Boundary convention: a value exactly at the median counts as
        // high on both dimensions (see module docs).
        // c0: centrality 3 >= 3, density 2 >= 1 -> Motor
        let c0 = themes.iter().find(|t| t.cluster == 0).expect("c0");
        assert_eq!(c0.quadrant, Quadrant::Motor);
        // c1: centrality 3 >= 3, density 0.5 < 1 -> Basic
        let c1 = themes.iter().find(|t| t.cluster == 1).expect("c1");
        assert_eq!(c1.quadrant, Quadrant::Basic);
        // c2: centrality 0 < 3, density 1 >= 1 (at the median) -> Niche
        let c2 = themes.iter().find(|t| t.cluster == 2).expect("c2");
        assert_eq!(c2.quadrant, Quadrant::Niche);
    }

    #[test]
    fn length_mismatch_errors() {
        let (g, _) = clustered_graph();
        assert!(callon_themes(&g, &[0, 1]).is_err());
    }
}
