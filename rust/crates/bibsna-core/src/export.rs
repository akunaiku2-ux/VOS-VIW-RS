//! Stable, file-ready JSON exports for neutral consumers.
//!
//! The Rust domain models remain unchanged. These DTOs add the explicit
//! interchange keys required by external consumers while preserving the
//! legacy `PaperRecord` and `LayoutSnapshot` serialization contracts.

use crate::error::{CoreError, Result};
use bibsna_model::{Graph, LayoutSnapshot, ModelError, PaperRecord};
use bibsna_netgen::NetworkBuildConfig;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

fn serialization_error(error: serde_json::Error) -> CoreError {
    CoreError::Model(ModelError::Serialization(error.to_string()))
}

fn invalid_input(message: impl Into<String>) -> CoreError {
    CoreError::InvalidInput(message.into())
}

fn graph_validation_error(error: ModelError) -> CoreError {
    match error {
        ModelError::InvalidInput(message) => CoreError::InvalidInput(message),
        other => CoreError::Model(other),
    }
}

fn to_json<T: Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(serialization_error)
}

/// Parameters needed to interpret a network snapshot.
///
/// `network` is `null` when the snapshot came from an existing graph rather
/// than a bibliographic network build. No parameter is fabricated in that
/// case. `network.seed` belongs to graph construction and may differ from the
/// analysis `seed`; the top-level/layout/parameter seeds describe the analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotParameters {
    pub seed: u64,
    /// Layout identifier: `vos`, `force_atlas2`, or
    /// `fruchterman_reingold` for snapshots produced by `analyze_graph`.
    pub layout: String,
    /// Louvain resolution used for community detection.
    pub resolution: f64,
    pub betweenness_exact: bool,
    #[serde(default)]
    pub network: Option<NetworkBuildConfig>,
}

/// Neutral `network_snapshot.json` document.
///
/// `graph` contains the nodes and edges. `layout.nodes` and
/// `layout.clusters` retain graph node order, while
/// `node_id_to_cluster_id` is a sorted map keyed by stable node ID. The
/// top-level `seed` and `parameters.seed` are identical by construction and
/// validation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkSnapshot {
    pub graph: Graph,
    pub layout: LayoutSnapshot,
    pub node_id_to_cluster_id: BTreeMap<String, u32>,
    pub parameters: SnapshotParameters,
    pub seed: u64,
}

impl NetworkSnapshot {
    /// Build and validate a snapshot from an existing layout result.
    pub fn new(
        graph: Graph,
        layout: LayoutSnapshot,
        parameters: SnapshotParameters,
    ) -> Result<Self> {
        let seed = parameters.seed;
        let node_id_to_cluster_id = layout
            .clusters
            .iter()
            .map(|assignment| (assignment.id.clone(), assignment.cluster))
            .collect();
        let snapshot = Self {
            graph,
            layout,
            node_id_to_cluster_id,
            parameters,
            seed,
        };
        snapshot.validate()?;
        Ok(snapshot)
    }

    /// Read and validate a snapshot JSON document.
    pub fn from_json(json: &str) -> Result<Self> {
        let snapshot: Self = serde_json::from_str(json).map_err(serialization_error)?;
        snapshot.validate()?;
        Ok(snapshot)
    }

    /// Build a snapshot from graph-order positions and cluster assignments.
    ///
    /// Both slices must have exactly one entry per graph node. This prevents
    /// silent truncation or misalignment at the JSON boundary.
    pub fn from_parts(
        graph: Graph,
        positions: &[(f64, f64)],
        assignments: &[u32],
        parameters: SnapshotParameters,
    ) -> Result<Self> {
        if positions.len() != graph.nodes.len() {
            return Err(invalid_input(format!(
                "positions length {} does not match graph node count {}",
                positions.len(),
                graph.nodes.len()
            )));
        }
        if assignments.len() != graph.nodes.len() {
            return Err(invalid_input(format!(
                "cluster assignments length {} does not match graph node count {}",
                assignments.len(),
                graph.nodes.len()
            )));
        }
        let nodes = graph
            .nodes
            .iter()
            .zip(positions.iter())
            .map(|(node, &(x, y))| bibsna_model::PositionEntry {
                id: node.id.clone(),
                x,
                y,
            })
            .collect();
        let clusters = graph
            .nodes
            .iter()
            .zip(assignments.iter())
            .map(|(node, &cluster)| bibsna_model::ClusterAssignment {
                id: node.id.clone(),
                cluster,
            })
            .collect();
        let layout = LayoutSnapshot {
            algorithm: parameters.layout.clone(),
            seed: parameters.seed,
            nodes,
            clusters,
        };
        Self::new(graph, layout, parameters)
    }

    /// Validate graph, layout, cluster mapping, and reproducibility metadata.
    pub fn validate(&self) -> Result<()> {
        // Keep this check in the additive snapshot contract. Changing the
        // legacy Graph::validate acceptance rules would be a breaking change;
        // neutral snapshot IDs must nevertheless be stable and non-empty.
        // Validation only inspects IDs; it never trims or rewrites them.
        for (index, node) in self.graph.nodes.iter().enumerate() {
            if node.id.trim().is_empty() {
                return Err(invalid_input(format!(
                    "empty or whitespace-only node id at graph index {index}"
                )));
            }
        }
        self.graph.validate().map_err(graph_validation_error)?;
        if self.layout.seed != self.seed || self.parameters.seed != self.seed {
            return Err(invalid_input(
                "snapshot seed, layout seed, and parameters seed must match",
            ));
        }
        if !matches!(
            self.parameters.layout.as_str(),
            "vos" | "force_atlas2" | "fruchterman_reingold"
        ) {
            return Err(invalid_input(format!(
                "unknown snapshot layout '{}'; expected vos, force_atlas2, or fruchterman_reingold",
                self.parameters.layout
            )));
        }
        if self.layout.algorithm != self.parameters.layout {
            return Err(invalid_input(
                "layout algorithm does not match snapshot parameters",
            ));
        }
        if !self.parameters.resolution.is_finite() || self.parameters.resolution <= 0.0 {
            return Err(invalid_input("snapshot resolution must be finite and > 0"));
        }
        if self.layout.nodes.len() != self.graph.nodes.len() {
            return Err(invalid_input(format!(
                "layout positions length {} does not match graph node count {}",
                self.layout.nodes.len(),
                self.graph.nodes.len()
            )));
        }
        if self.layout.clusters.len() != self.graph.nodes.len() {
            return Err(invalid_input(format!(
                "layout clusters length {} does not match graph node count {}",
                self.layout.clusters.len(),
                self.graph.nodes.len()
            )));
        }

        let graph_ids: BTreeSet<String> = self
            .graph
            .nodes
            .iter()
            .map(|node| node.id.clone())
            .collect();
        let mut position_ids = BTreeSet::new();
        for (index, (node, position)) in self
            .graph
            .nodes
            .iter()
            .zip(self.layout.nodes.iter())
            .enumerate()
        {
            if position.id != node.id {
                return Err(invalid_input(format!(
                    "layout position at index {index} has id '{}', expected '{}'",
                    position.id, node.id
                )));
            }
            if !position_ids.insert(position.id.clone()) {
                return Err(invalid_input(format!(
                    "duplicate layout position for node '{}'",
                    position.id
                )));
            }
            if !graph_ids.contains(position.id.as_str()) {
                return Err(invalid_input(format!(
                    "layout position references unknown node '{}'",
                    position.id
                )));
            }
            if !position.x.is_finite() || !position.y.is_finite() {
                return Err(invalid_input(format!(
                    "layout position for node '{}' must be finite",
                    position.id
                )));
            }
        }

        let mut layout_clusters = BTreeMap::new();
        for (index, (node, assignment)) in self
            .graph
            .nodes
            .iter()
            .zip(self.layout.clusters.iter())
            .enumerate()
        {
            if assignment.id != node.id {
                return Err(invalid_input(format!(
                    "layout cluster at index {index} has id '{}', expected '{}'",
                    assignment.id, node.id
                )));
            }
            if !graph_ids.contains(assignment.id.as_str()) {
                return Err(invalid_input(format!(
                    "cluster assignment references unknown node '{}'",
                    assignment.id
                )));
            }
            if layout_clusters
                .insert(assignment.id.clone(), assignment.cluster)
                .is_some()
            {
                return Err(invalid_input(format!(
                    "duplicate cluster assignment for node '{}'",
                    assignment.id
                )));
            }
        }
        if self.node_id_to_cluster_id.len() != self.graph.nodes.len()
            || self.node_id_to_cluster_id != layout_clusters
        {
            return Err(invalid_input(
                "node_id_to_cluster_id does not match layout clusters and graph nodes",
            ));
        }
        Ok(())
    }
}

/// Convert one paper to its neutral JSON object.
///
/// `references` remains the canonical Rust field. `raw_references` is an
/// additive, identical JSON alias for neutral consumers. It contains raw
/// source strings, not resolved local paper IDs.
pub fn paper_to_neutral_json(paper: &PaperRecord) -> Result<serde_json::Value> {
    let mut value = serde_json::to_value(paper).map_err(serialization_error)?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| invalid_input("paper serialization did not produce an object"))?;
    let raw_references = serde_json::to_value(&paper.references).map_err(serialization_error)?;
    object.insert("raw_references".to_string(), raw_references);
    Ok(value)
}

/// Export a JSON array suitable for a `papers.json` file.
///
/// Record order is preserved. Every original `PaperRecord` field is retained;
/// `raw_references` is added as an identical alias of `references`.
pub fn papers_json(papers: &[PaperRecord]) -> Result<String> {
    let papers = papers
        .iter()
        .map(paper_to_neutral_json)
        .collect::<Result<Vec<_>>>()?;
    to_json(&papers)
}

/// Validate and export a `network_snapshot.json` document.
pub fn network_snapshot_json(snapshot: &NetworkSnapshot) -> Result<String> {
    snapshot.validate()?;
    to_json(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge};

    fn graph() -> Graph {
        let mut builder = GraphBuilder::new(false);
        builder.add_node("b", "Beta");
        builder.add_node("a", "Alpha");
        builder
            .add_edge(GraphEdge::new("b", "a", 1.0))
            .expect("edge");
        builder.build()
    }

    fn parameters() -> SnapshotParameters {
        SnapshotParameters {
            seed: 42,
            layout: "vos".to_string(),
            resolution: 1.0,
            betweenness_exact: true,
            network: None,
        }
    }

    #[test]
    fn paper_exports_include_issn_and_raw_references_without_changing_legacy_model_json() {
        let mut paper = PaperRecord::new("p1");
        paper.issn = Some("1234-5678".to_string());
        paper.references = vec!["Raw reference A".to_string(), "Raw reference B".to_string()];
        let legacy = serde_json::to_value(&paper).expect("legacy paper");
        assert!(!legacy
            .as_object()
            .expect("paper object")
            .contains_key("raw_references"));

        let value = paper_to_neutral_json(&paper).expect("neutral paper");
        assert_eq!(value["issn"], "1234-5678");
        assert_eq!(value["references"], legacy["references"]);
        assert_eq!(value["raw_references"], legacy["references"]);
        assert_eq!(
            value["raw_references"],
            serde_json::json!(["Raw reference A", "Raw reference B"])
        );

        let papers = vec![paper, PaperRecord::new("p2")];
        let array: serde_json::Value =
            serde_json::from_str(&papers_json(&papers).expect("papers")).expect("papers JSON");
        assert!(array.is_array());
        assert_eq!(array[0]["id"], "p1");
        assert_eq!(array[1]["id"], "p2");
        assert_eq!(array[0]["raw_references"], value["raw_references"]);
    }

    #[test]
    fn neutral_papers_fixture_matches_actual_export() {
        let fixture = include_str!("../tests/fixtures/papers.json");
        let papers: Vec<PaperRecord> =
            serde_json::from_str(fixture).expect("paper fixture deserializes");
        let actual: serde_json::Value =
            serde_json::from_str(&papers_json(&papers).expect("papers JSON"))
                .expect("actual papers JSON");
        let expected: serde_json::Value =
            serde_json::from_str(fixture).expect("fixture JSON");
        // PaperRecord ignores the additive alias when reading the fixture;
        // papers_json recreates it from the canonical references field.
        assert_eq!(actual, expected);
    }

    #[test]
    fn snapshot_export_contains_stable_mapping_parameters_and_seed() {
        let snapshot =
            NetworkSnapshot::from_parts(graph(), &[(0.0, 1.0), (2.0, 3.0)], &[4, 4], parameters())
                .expect("snapshot");
        let text = network_snapshot_json(&snapshot).expect("snapshot JSON");
        let document: serde_json::Value = serde_json::from_str(&text).expect("snapshot JSON");
        assert_eq!(document["seed"], 42);
        assert_eq!(document["parameters"]["seed"], 42);
        assert_eq!(document["parameters"]["layout"], "vos");
        assert_eq!(document["parameters"]["resolution"], 1.0);
        assert_eq!(
            document["node_id_to_cluster_id"],
            serde_json::json!({"a": 4, "b": 4})
        );
        assert_eq!(document["layout"]["nodes"][0]["id"], "b");
        assert_eq!(document["layout"]["clusters"][1]["id"], "a");
        assert_eq!(document["graph"]["nodes"].as_array().map(Vec::len), Some(2));

        let decoded = NetworkSnapshot::from_json(&text).expect("snapshot round trip");
        assert_eq!(decoded.seed, 42);
        assert_eq!(decoded.node_id_to_cluster_id.len(), 2);
    }

    #[test]
    fn snapshot_round_trip_preserves_optional_network_configuration() {
        let mut parameters = parameters();
        parameters.network = Some(NetworkBuildConfig::default());
        let snapshot =
            NetworkSnapshot::from_parts(graph(), &[(0.0, 1.0), (2.0, 3.0)], &[0, 1], parameters)
                .expect("snapshot");
        let text = network_snapshot_json(&snapshot).expect("snapshot JSON");
        let decoded = NetworkSnapshot::from_json(&text).expect("snapshot round trip");
        let network = decoded.parameters.network.expect("network parameters");
        assert_eq!(network.seed, 42);
        assert_eq!(network.counting, bibsna_netgen::CountingMethod::Full);
        assert!(text.contains("\"counting\":\"Full\""));
    }

    #[test]
    fn snapshot_rejects_misaligned_or_non_finite_parts() {
        let error = NetworkSnapshot::from_parts(graph(), &[(0.0, 0.0)], &[0, 0], parameters())
            .expect_err("short positions must fail");
        assert!(error.to_string().contains("positions length 1"));

        let error =
            NetworkSnapshot::from_parts(graph(), &[(0.0, 0.0), (1.0, 1.0)], &[0], parameters())
                .expect_err("short clusters must fail");
        assert!(error.to_string().contains("cluster assignments length 1"));

        assert!(NetworkSnapshot::from_parts(
            graph(),
            &[(0.0, 0.0), (f64::NAN, 1.0)],
            &[0, 1],
            parameters()
        )
        .is_err());
        assert!(NetworkSnapshot::from_parts(
            graph(),
            &[(0.0, 0.0), (1.0, f64::INFINITY)],
            &[0, 1],
            parameters()
        )
        .is_err());

        let mut duplicate_graph = graph();
        duplicate_graph.nodes[1].id = duplicate_graph.nodes[0].id.clone();
        let error = NetworkSnapshot::from_parts(
            duplicate_graph,
            &[(0.0, 0.0), (1.0, 1.0)],
            &[0, 1],
            parameters(),
        )
        .expect_err("duplicate graph IDs must fail");
        assert!(matches!(error, CoreError::InvalidInput(_)));
    }

    #[test]
    fn snapshot_rejects_inconsistent_order_mapping_and_metadata() {
        let mut snapshot =
            NetworkSnapshot::from_parts(graph(), &[(0.0, 1.0), (2.0, 3.0)], &[4, 4], parameters())
                .expect("snapshot");
        snapshot.layout.nodes.swap(0, 1);
        assert!(snapshot.validate().is_err());

        let mut snapshot =
            NetworkSnapshot::from_parts(graph(), &[(0.0, 1.0), (2.0, 3.0)], &[4, 4], parameters())
                .expect("snapshot");
        snapshot.layout.nodes.pop();
        let error = snapshot.validate().expect_err("short layout must fail");
        assert!(error.to_string().contains("layout positions length 1"));

        let mut snapshot =
            NetworkSnapshot::from_parts(graph(), &[(0.0, 1.0), (2.0, 3.0)], &[4, 4], parameters())
                .expect("snapshot");
        snapshot.layout.clusters.swap(0, 1);
        assert!(snapshot.validate().is_err());

        let mut snapshot =
            NetworkSnapshot::from_parts(graph(), &[(0.0, 1.0), (2.0, 3.0)], &[4, 4], parameters())
                .expect("snapshot");
        snapshot.node_id_to_cluster_id.insert("a".to_string(), 9);
        assert!(snapshot.validate().is_err());

        let mut snapshot =
            NetworkSnapshot::from_parts(graph(), &[(0.0, 1.0), (2.0, 3.0)], &[4, 4], parameters())
                .expect("snapshot");
        snapshot.seed = 43;
        assert!(snapshot.validate().is_err());

        let mut unknown_layout = parameters();
        unknown_layout.layout = "unknown".to_string();
        assert!(NetworkSnapshot::from_parts(
            graph(),
            &[(0.0, 1.0), (2.0, 3.0)],
            &[4, 4],
            unknown_layout
        )
        .is_err());

        let mut invalid_resolution = parameters();
        invalid_resolution.resolution = f64::NAN;
        assert!(NetworkSnapshot::from_parts(
            graph(),
            &[(0.0, 1.0), (2.0, 3.0)],
            &[4, 4],
            invalid_resolution
        )
        .is_err());
    }

    #[test]
    fn snapshot_rejects_empty_and_whitespace_only_node_ids() {
        for id in ["", " \t\n"] {
            let mut builder = GraphBuilder::new(false);
            builder.add_node(id, "blank");
            let invalid_graph = builder.build();
            let error =
                NetworkSnapshot::from_parts(invalid_graph, &[(0.0, 0.0)], &[0], parameters())
                    .expect_err("blank node IDs must not produce a file-ready snapshot");
            assert!(matches!(&error, CoreError::InvalidInput(_)));
            assert!(error.to_string().contains("empty"));
        }
    }

    #[test]
    fn snapshot_from_json_validates_semantic_errors() {
        let snapshot =
            NetworkSnapshot::from_parts(graph(), &[(0.0, 1.0), (2.0, 3.0)], &[4, 4], parameters())
                .expect("snapshot");
        let mut document = serde_json::to_value(&snapshot).expect("snapshot value");
        document["seed"] = serde_json::json!(43);
        assert!(NetworkSnapshot::from_json(&document.to_string()).is_err());
    }
}
