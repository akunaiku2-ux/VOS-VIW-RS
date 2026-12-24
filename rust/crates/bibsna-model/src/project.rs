//! Project metadata, layout snapshots, cluster results, metric results,
//! and shared analysis parameters (master §6.4, §7, §18.3).

use serde::{Deserialize, Serialize};

/// A user project persisted by bibsna-db.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Project {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    /// Database schema version this project was created/migrated with.
    #[serde(default)]
    pub schema_version: u32,
    /// User-visible analysis metadata (never secrets).
    #[serde(default)]
    pub metadata: serde_json::Value,
}

/// One node's position in a layout snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PositionEntry {
    pub id: String,
    pub x: f64,
    pub y: f64,
}

/// One node's cluster assignment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterAssignment {
    pub id: String,
    pub cluster: u32,
}

/// Reproducible layout outcome: algorithm + seed + positions (+ clusters).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LayoutSnapshot {
    pub algorithm: String,
    pub seed: u64,
    #[serde(default)]
    pub nodes: Vec<PositionEntry>,
    #[serde(default)]
    pub clusters: Vec<ClusterAssignment>,
}

/// Community-detection result with assignments sorted by node id.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClusterResult {
    #[serde(default)]
    pub assignments: Vec<ClusterAssignment>,
    /// Modularity of the partition when computed for this objective.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modularity: Option<f64>,
    /// Objective name actually used (`modularity` or `cpm`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
}

impl ClusterResult {
    /// Cluster id of a node, if assigned.
    pub fn cluster_of(&self, node_id: &str) -> Option<u32> {
        self.assignments
            .iter()
            .find(|a| a.id == node_id)
            .map(|a| a.cluster)
    }

    /// Number of distinct clusters.
    pub fn cluster_count(&self) -> usize {
        let mut seen = std::collections::HashSet::new();
        for a in &self.assignments {
            seen.insert(a.cluster);
        }
        seen.len()
    }
}

/// Whether a metric value is defined for the given graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetricStatus {
    Defined,
    Undefined,
    Approximate,
    FailedToConverge,
}

/// A single metric outcome. Undefined metrics use `value: None` with an
/// explanatory note — never a fabricated number (master §15.1).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricResult {
    pub name: String,
    pub value: Option<f64>,
    pub status: MetricStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl MetricResult {
    /// A defined metric value.
    pub fn defined(name: impl Into<String>, value: f64) -> Self {
        Self {
            name: name.into(),
            value: Some(value),
            status: MetricStatus::Defined,
            note: None,
        }
    }

    /// An undefined metric with a reason.
    pub fn undefined(name: impl Into<String>, note: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: None,
            status: MetricStatus::Undefined,
            note: Some(note.into()),
        }
    }

    /// An approximate (sampled) metric value.
    pub fn approximate(name: impl Into<String>, value: f64, note: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: Some(value),
            status: MetricStatus::Approximate,
            note: Some(note.into()),
        }
    }
}

/// Parameters shared by network construction + analysis pipelines.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisParameters {
    /// Explicit seed for every stochastic step.
    pub seed: u64,
    /// Minimum occurrences for an entity to create nodes.
    pub min_occurrences: usize,
    pub largest_component_only: bool,
    pub remove_isolated_nodes: bool,
}

impl Default for AnalysisParameters {
    fn default() -> Self {
        Self {
            seed: 42,
            min_occurrences: 1,
            largest_component_only: false,
            remove_isolated_nodes: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cluster_result_helpers() {
        let r = ClusterResult {
            assignments: vec![
                ClusterAssignment {
                    id: "a".into(),
                    cluster: 1,
                },
                ClusterAssignment {
                    id: "b".into(),
                    cluster: 1,
                },
                ClusterAssignment {
                    id: "c".into(),
                    cluster: 2,
                },
            ],
            modularity: Some(0.4),
            objective: Some("modularity".into()),
        };
        assert_eq!(r.cluster_of("b"), Some(1));
        assert_eq!(r.cluster_of("z"), None);
        assert_eq!(r.cluster_count(), 2);
    }

    #[test]
    fn metric_undefined_has_no_value() {
        let m = MetricResult::undefined("diameter", "disconnected graph");
        assert!(m.value.is_none());
        assert_eq!(m.status, MetricStatus::Undefined);
    }
}
