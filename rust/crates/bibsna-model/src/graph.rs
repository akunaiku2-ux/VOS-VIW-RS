//! Graph model (master §7.5) and its builder.
//!
//! The canonical representation is serializable and id-based so it can cross
//! the FFI/DB boundaries. Algorithms convert it to index-based adjacency
//! structures internally (ADR-0007); multiedges and self-loops are preserved
//! in the stored graph and handled per-algorithm with documented policies.

use crate::error::{ModelError, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Cooperative cancellation checkpoint: every `every` items, observe the
/// token (when present) and return `Err(ModelError::Cancelled)` if cancelled.
fn checkpoint(
    token: Option<&crate::job::CancellationToken>,
    index: usize,
    every: usize,
) -> Result<()> {
    if let Some(token) = token {
        if index.is_multiple_of(every) {
            token.check()?;
        }
    }
    Ok(())
}

/// Typed node/edge attribute value. Types are preserved when they can be
/// identified reliably; values are never forced to strings (master §10.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AttrValue {
    Text(String),
    Bool(bool),
    Number(f64),
}

impl AttrValue {
    /// Numeric view when the value is numeric.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            AttrValue::Number(v) => Some(*v),
            AttrValue::Text(s) => s.trim().parse::<f64>().ok(),
            AttrValue::Bool(_) => None,
        }
    }

    /// Textual view (numbers are stringified).
    pub fn as_text(&self) -> String {
        match self {
            AttrValue::Text(s) => s.clone(),
            AttrValue::Bool(b) => b.to_string(),
            AttrValue::Number(v) => v.to_string(),
        }
    }
}

/// A graph node with stable string id and a mutable display label.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphNode {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: BTreeMap<String, AttrValue>,
}

impl GraphNode {
    /// Create a node with explicit id and label.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            attributes: BTreeMap::new(),
        }
    }

    /// Numeric attribute lookup.
    pub fn number_attr(&self, key: &str) -> Option<f64> {
        self.attributes.get(key).and_then(AttrValue::as_number)
    }

    /// Text attribute lookup (empty string default missing is caller's choice).
    pub fn text_attr(&self, key: &str) -> Option<&str> {
        match self.attributes.get(key) {
            Some(AttrValue::Text(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// A graph edge between stable node ids.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    pub weight: f64,
    /// Signed-relation marker when the edge encodes sign separately.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub relation_type: String,
    /// Per-edge directedness override; `None` inherits the graph-level flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: BTreeMap<String, AttrValue>,
}

impl GraphEdge {
    /// Create an unweighted-relation edge with the given multiplicity weight.
    pub fn new(source: impl Into<String>, target: impl Into<String>, weight: f64) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
            weight,
            sign: None,
            relation_type: String::new(),
            directed: None,
            timestamp: None,
            attributes: BTreeMap::new(),
        }
    }

    /// Whether this is a self-loop.
    pub fn is_self_loop(&self) -> bool {
        self.source == self.target
    }
}

/// Serializable directed/undirected weighted graph.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Graph {
    #[serde(default)]
    pub nodes: Vec<GraphNode>,
    #[serde(default)]
    pub edges: Vec<GraphEdge>,
    #[serde(default)]
    pub directed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub metadata: serde_json::Value,
}

impl Graph {
    /// Create an empty graph with the given directedness.
    pub fn new(directed: bool) -> Self {
        Self {
            directed,
            ..Self::default()
        }
    }

    /// Map stable node id → position index (insertion order).
    pub fn index_map(&self) -> HashMap<String, usize> {
        self.index_map_impl(None)
            .expect("index_map without cancellation cannot fail")
    }

    /// Cancellable variant of [`Self::index_map`]: checks the token every
    /// 4.096 nodes. Returns `Err(ModelError::Cancelled)` when cancelled.
    pub fn index_map_cancellable(
        &self,
        token: &crate::job::CancellationToken,
    ) -> Result<HashMap<String, usize>> {
        self.index_map_impl(Some(token))
    }

    fn index_map_impl(
        &self,
        token: Option<&crate::job::CancellationToken>,
    ) -> Result<HashMap<String, usize>> {
        let mut map = HashMap::with_capacity(self.nodes.len());
        for (i, node) in self.nodes.iter().enumerate() {
            checkpoint(token, i, 4096)?;
            map.entry(node.id.clone()).or_insert(i);
        }
        Ok(map)
    }

    /// Structural validation: unique node ids, existing endpoints, finite weights.
    pub fn validate(&self) -> Result<()> {
        self.validate_impl(None)
    }

    /// Cancellable variant of [`Self::validate`]: checks the token every
    /// 4.096 nodes and every 4.096 edges. Returns
    /// `Err(ModelError::Cancelled)` when cancelled.
    pub fn validate_cancellable(&self, token: &crate::job::CancellationToken) -> Result<()> {
        self.validate_impl(Some(token))
    }

    fn validate_impl(&self, token: Option<&crate::job::CancellationToken>) -> Result<()> {
        let mut seen = std::collections::HashSet::with_capacity(self.nodes.len());
        for (i, node) in self.nodes.iter().enumerate() {
            checkpoint(token, i, 4096)?;
            if !seen.insert(node.id.clone()) {
                return Err(ModelError::InvalidInput(format!(
                    "duplicate node id: {}",
                    node.id
                )));
            }
        }
        for (i, edge) in self.edges.iter().enumerate() {
            checkpoint(token, i, 4096)?;
            if !seen.contains(&edge.source) {
                return Err(ModelError::InvalidInput(format!(
                    "edge source not found: {}",
                    edge.source
                )));
            }
            if !seen.contains(&edge.target) {
                return Err(ModelError::InvalidInput(format!(
                    "edge target not found: {}",
                    edge.target
                )));
            }
            if !edge.weight.is_finite() {
                return Err(ModelError::InvalidInput(format!(
                    "non-finite edge weight {} -> {}",
                    edge.source, edge.target
                )));
            }
        }
        Ok(())
    }

    /// Number of nodes.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Number of edges (multiedges counted individually).
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }
}

/// Incremental graph construction with an id index (avoids O(n²) lookups).
#[derive(Debug, Default)]
pub struct GraphBuilder {
    graph: Graph,
    index: HashMap<String, usize>,
}

impl GraphBuilder {
    /// Start building a graph with the given directedness.
    pub fn new(directed: bool) -> Self {
        Self {
            graph: Graph::new(directed),
            index: HashMap::new(),
        }
    }

    /// Add a node (or return the existing index for a duplicate id, keeping
    /// the first non-empty label).
    pub fn add_node(&mut self, id: impl Into<String>, label: impl Into<String>) -> usize {
        let id = id.into();
        let label = label.into();
        if let Some(&idx) = self.index.get(&id) {
            if self.graph.nodes[idx].label.is_empty() && !label.is_empty() {
                self.graph.nodes[idx].label = label;
            }
            return idx;
        }
        let idx = self.graph.nodes.len();
        self.graph.nodes.push(GraphNode::new(id.clone(), label));
        self.index.insert(id, idx);
        idx
    }

    /// Add an edge between existing node ids.
    pub fn add_edge(&mut self, edge: GraphEdge) -> Result<()> {
        if !self.index.contains_key(&edge.source) {
            return Err(ModelError::InvalidInput(format!(
                "edge source not found: {}",
                edge.source
            )));
        }
        if !self.index.contains_key(&edge.target) {
            return Err(ModelError::InvalidInput(format!(
                "edge target not found: {}",
                edge.target
            )));
        }
        if !edge.weight.is_finite() {
            return Err(ModelError::InvalidInput(
                "non-finite edge weight".to_string(),
            ));
        }
        self.graph.edges.push(edge);
        Ok(())
    }

    /// Add nodes for both endpoints if missing, then add the edge.
    pub fn add_edge_auto(&mut self, edge: GraphEdge) -> Result<()> {
        let source = edge.source.clone();
        let target = edge.target.clone();
        self.add_node(source.clone(), source);
        self.add_node(target.clone(), target);
        self.add_edge(edge)
    }

    /// Set free-form graph metadata (stored verbatim).
    pub fn set_metadata(&mut self, metadata: serde_json::Value) {
        self.graph.metadata = metadata;
    }

    /// Finish construction.
    pub fn build(self) -> Graph {
        self.graph
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::CancellationToken;

    #[test]
    fn cancellable_validate_and_index_map_precancelled() {
        let mut b = GraphBuilder::new(false);
        for id in ["a", "b", "c"] {
            b.add_node(id, id);
        }
        b.add_edge_auto(GraphEdge::new("a", "b", 1.0)).expect("e");
        let g = b.build();
        let token = CancellationToken::new();
        token.cancel();
        assert_eq!(g.validate_cancellable(&token), Err(ModelError::Cancelled));
        assert_eq!(
            g.index_map_cancellable(&token).map(|m| m.len()),
            Err(ModelError::Cancelled)
        );
    }

    #[test]
    fn cancellable_validate_matches_plain_validate() {
        let mut b = GraphBuilder::new(false);
        for id in ["a", "b"] {
            b.add_node(id, id);
        }
        b.add_edge_auto(GraphEdge::new("a", "b", 1.0)).expect("e");
        let g = b.build();
        let token = CancellationToken::new();
        assert_eq!(g.validate_cancellable(&token), g.validate());
        assert_eq!(g.index_map_cancellable(&token).unwrap(), g.index_map());
    }

    #[test]
    fn builder_dedups_and_validates() {
        let mut b = GraphBuilder::new(false);
        assert_eq!(b.add_node("a", "Alpha"), 0);
        assert_eq!(b.add_node("a", "ignored"), 0);
        b.add_node("b", "Beta");
        b.add_edge(GraphEdge::new("a", "b", 1.5)).expect("edge ok");
        assert!(b.add_edge(GraphEdge::new("a", "missing", 1.0)).is_err());
        let g = b.build();
        assert_eq!(g.node_count(), 2);
        assert_eq!(g.nodes[0].label, "Alpha");
        g.validate().expect("valid graph");
    }

    #[test]
    fn validate_rejects_duplicate_ids() {
        let mut g = Graph::new(true);
        g.nodes.push(GraphNode::new("x", "X"));
        g.nodes.push(GraphNode::new("x", "X2"));
        assert!(g.validate().is_err());
    }
}
