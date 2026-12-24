//! Deterministic flat viewport buffers for core and FFI consumers.
//!
//! Node and edge indices always refer to the source graph's insertion order.
//! `edge_endpoints` contains buffer indices, not string IDs, so consumers can
//! render a viewport without rebuilding a JSON object graph.

use crate::engine::ViewportBounds;
use crate::error::{CoreError, Result};
use bibsna_model::{AttrValue, Graph};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Options for a deterministic viewport query.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewportQueryOptions {
    pub bounds: ViewportBounds,
    /// Zero keeps every visible node. Higher values deterministically sample
    /// every `2^lod`-th visible node in graph order; edges are retained when
    /// both endpoints survive the sampling.
    pub lod: u32,
    /// Optional per-node sizes. Values must be finite and non-negative.
    pub weights: Option<Vec<f64>>,
    /// Optional per-node cluster IDs used for packed colors.
    pub clusters: Option<Vec<u32>>,
    /// Node attributes to include in the flat buffer. Missing values are
    /// represented by `None`, never by a fabricated value.
    pub attribute_names: Vec<String>,
}

/// Flat viewport data with stable source-graph mappings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewportBuffer {
    /// Source graph node index for each buffer node.
    pub node_indices: Vec<u32>,
    /// Stable source node ID for each buffer node.
    pub node_ids: Vec<String>,
    /// Flattened `(x, y)` pairs in buffer-node order.
    pub positions: Vec<f32>,
    /// Node sizes in buffer-node order.
    pub sizes: Vec<f32>,
    /// Packed `0xRRGGBB` colors in buffer-node order.
    pub colors_rgb: Vec<u32>,
    /// Source graph edge index for each visible edge.
    pub edge_indices: Vec<u32>,
    /// Flattened `(source_buffer_index, target_buffer_index)` pairs.
    pub edge_endpoints: Vec<u32>,
    /// Selected attributes, keyed by name and aligned with buffer nodes.
    pub attributes: BTreeMap<String, Vec<Option<AttrValue>>>,
    pub lod: u32,
}

impl ViewportBuffer {
    pub fn node_count(&self) -> usize {
        self.node_indices.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edge_indices.len()
    }
}

const VIEWPORT_PALETTE: [u32; 8] = [
    0x1B9E77, 0xD95F02, 0x7570B3, 0xE7298A, 0x66A61E, 0xE6AB02, 0xA6761D, 0x666666,
];

fn color_for_cluster(cluster: u32) -> u32 {
    VIEWPORT_PALETTE[cluster as usize % VIEWPORT_PALETTE.len()]
}

fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::InvalidInput(message.into())
}

fn validate_bounds(bounds: &ViewportBounds) -> Result<()> {
    if bounds.min_x.is_nan()
        || bounds.max_x.is_nan()
        || bounds.min_y.is_nan()
        || bounds.max_y.is_nan()
        || bounds.min_x > bounds.max_x
        || bounds.min_y > bounds.max_y
    {
        return Err(invalid("viewport bounds must be ordered and not NaN"));
    }
    Ok(())
}

/// Build a flat viewport buffer.
///
/// Only edges whose two endpoints survive the node query are returned. LOD
/// sampling is deterministic and based on graph order; it is an engineering
/// simplification, not a claim of optimal visual simplification.
pub fn query(
    graph: &Graph,
    positions: &[(f64, f64)],
    options: &ViewportQueryOptions,
) -> Result<ViewportBuffer> {
    graph.validate()?;
    validate_bounds(&options.bounds)?;
    if positions.len() != graph.nodes.len() {
        return Err(invalid("positions length must equal graph node count"));
    }
    if u32::try_from(graph.nodes.len()).is_err() || u32::try_from(graph.edges.len()).is_err() {
        return Err(invalid("viewport buffer indices exceed u32"));
    }
    if let Some(weights) = &options.weights {
        if weights.len() != graph.nodes.len() {
            return Err(invalid("weights length must equal graph node count"));
        }
        if weights
            .iter()
            .any(|weight| !weight.is_finite() || *weight < 0.0)
        {
            return Err(invalid("weights must be finite and non-negative"));
        }
    }
    if let Some(clusters) = &options.clusters {
        if clusters.len() != graph.nodes.len() {
            return Err(invalid("clusters length must equal graph node count"));
        }
    }

    let stride = 1usize.checked_shl(options.lod).unwrap_or(usize::MAX);
    let mut visible = Vec::new();
    for (index, position) in positions.iter().enumerate() {
        let (x, y) = *position;
        if x.is_finite()
            && y.is_finite()
            && x >= options.bounds.min_x
            && x <= options.bounds.max_x
            && y >= options.bounds.min_y
            && y <= options.bounds.max_y
        {
            visible.push(index);
        }
    }
    let selected: Vec<usize> = visible
        .into_iter()
        .enumerate()
        .filter(|(position, _)| *position % stride == 0)
        .map(|(_, index)| index)
        .collect();

    let mut buffer_index = vec![u32::MAX; graph.nodes.len()];
    let mut node_indices = Vec::with_capacity(selected.len());
    let mut node_ids = Vec::with_capacity(selected.len());
    let mut flat_positions = Vec::with_capacity(selected.len() * 2);
    let mut sizes = Vec::with_capacity(selected.len());
    let mut colors = Vec::with_capacity(selected.len());
    for (buffer_index_value, &source_index) in selected.iter().enumerate() {
        let buffer_index_value = u32::try_from(buffer_index_value)
            .map_err(|_| invalid("viewport buffer index exceeds u32"))?;
        let source_index_u32 =
            u32::try_from(source_index).map_err(|_| invalid("source node index exceeds u32"))?;
        buffer_index[source_index] = buffer_index_value;
        node_indices.push(source_index_u32);
        node_ids.push(graph.nodes[source_index].id.clone());

        let x = positions[source_index].0 as f32;
        let y = positions[source_index].1 as f32;
        if !x.is_finite() || !y.is_finite() {
            return Err(invalid("viewport position is outside f32 range"));
        }
        flat_positions.push(x);
        flat_positions.push(y);

        let size = options
            .weights
            .as_ref()
            .map(|weights| weights[source_index])
            .unwrap_or(1.0) as f32;
        if !size.is_finite() {
            return Err(invalid("viewport size is outside f32 range"));
        }
        sizes.push(size);

        let cluster = options
            .clusters
            .as_ref()
            .map(|clusters| clusters[source_index])
            .or_else(|| {
                graph.nodes[source_index]
                    .number_attr("cluster")
                    .filter(|value| value.is_finite() && *value >= 0.0)
                    .map(|value| value as u32)
            })
            .unwrap_or(0);
        colors.push(color_for_cluster(cluster));
    }

    let mut attributes: BTreeMap<String, Vec<Option<AttrValue>>> = options
        .attribute_names
        .iter()
        .map(|name| (name.clone(), Vec::with_capacity(selected.len())))
        .collect();
    for &source_index in &selected {
        for (name, values) in &mut attributes {
            values.push(graph.nodes[source_index].attributes.get(name).cloned());
        }
    }

    let index_map = graph.index_map();
    let mut edge_indices = Vec::new();
    let mut edge_endpoints = Vec::new();
    for (edge_index, edge) in graph.edges.iter().enumerate() {
        let (Some(&source), Some(&target)) =
            (index_map.get(&edge.source), index_map.get(&edge.target))
        else {
            continue;
        };
        let source_buffer = buffer_index[source];
        let target_buffer = buffer_index[target];
        if source_buffer == u32::MAX || target_buffer == u32::MAX {
            continue;
        }
        edge_indices
            .push(u32::try_from(edge_index).map_err(|_| invalid("source edge index exceeds u32"))?);
        edge_endpoints.push(source_buffer);
        edge_endpoints.push(target_buffer);
    }

    Ok(ViewportBuffer {
        node_indices,
        node_ids,
        positions: flat_positions,
        sizes,
        colors_rgb: colors,
        edge_indices,
        edge_endpoints,
        attributes,
        lod: options.lod,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge};

    fn fixture() -> (Graph, Vec<(f64, f64)>) {
        let mut builder = GraphBuilder::new(false);
        for index in 0..4 {
            let id = index.to_string();
            builder.add_node(id.clone(), id);
        }
        for (source, target) in [(0, 1), (1, 2), (2, 3), (0, 3)] {
            builder
                .add_edge(GraphEdge::new(source.to_string(), target.to_string(), 1.0))
                .expect("fixture edge");
        }
        let mut graph = builder.build();
        graph.nodes[0]
            .attributes
            .insert("kind".to_string(), AttrValue::Text("a".to_string()));
        (graph, vec![(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)])
    }

    fn options(bounds: ViewportBounds, lod: u32) -> ViewportQueryOptions {
        ViewportQueryOptions {
            bounds,
            lod,
            weights: Some(vec![1.0, 2.0, 3.0, 4.0]),
            clusters: Some(vec![0, 1, 0, 1]),
            attribute_names: vec!["kind".to_string(), "missing".to_string()],
        }
    }

    #[test]
    fn query_builds_stable_flat_buffers() {
        let (graph, positions) = fixture();
        let buffer = query(
            &graph,
            &positions,
            &options(
                ViewportBounds {
                    min_x: 0.0,
                    max_x: 1.0,
                    min_y: 0.0,
                    max_y: 1.0,
                },
                0,
            ),
        )
        .expect("viewport");
        assert_eq!(buffer.node_count(), 4);
        assert_eq!(buffer.edge_count(), 4);
        assert_eq!(buffer.node_ids, vec!["0", "1", "2", "3"]);
        assert_eq!(buffer.positions.len(), 8);
        assert_eq!(buffer.edge_endpoints.len(), 8);
        assert_eq!(
            buffer.attributes["kind"][0],
            Some(AttrValue::Text("a".into()))
        );
        assert_eq!(buffer.attributes["missing"][0], None);
        assert_eq!(
            buffer,
            query(
                &graph,
                &positions,
                &options(
                    ViewportBounds {
                        min_x: 0.0,
                        max_x: 1.0,
                        min_y: 0.0,
                        max_y: 1.0,
                    },
                    0,
                )
            )
            .expect("deterministic viewport")
        );
    }

    #[test]
    fn query_filters_edges_and_applies_lod() {
        let (graph, positions) = fixture();
        let bounds = ViewportBounds {
            min_x: 0.0,
            max_x: 0.0,
            min_y: 0.0,
            max_y: 1.0,
        };
        let buffer = query(&graph, &positions, &options(bounds, 0)).expect("viewport");
        assert_eq!(buffer.node_ids, vec!["0", "2"]);
        assert_eq!(buffer.edge_count(), 0);

        let full = ViewportBounds {
            min_x: 0.0,
            max_x: 1.0,
            min_y: 0.0,
            max_y: 1.0,
        };
        let lod = query(&graph, &positions, &options(full, 1)).expect("LOD viewport");
        assert_eq!(lod.node_ids, vec!["0", "2"]);
        assert_eq!(lod.edge_count(), 0);
    }

    #[test]
    fn query_rejects_invalid_inputs() {
        let (graph, positions) = fixture();
        let bounds = ViewportBounds {
            min_x: 0.0,
            max_x: 1.0,
            min_y: 0.0,
            max_y: 1.0,
        };
        assert!(query(&graph, &positions[..2], &options(bounds, 0)).is_err());
        let mut invalid_options = options(bounds, 0);
        invalid_options.weights = Some(vec![1.0]);
        assert!(query(&graph, &positions, &invalid_options).is_err());
        let mut invalid_bounds = options(bounds, 0);
        invalid_bounds.bounds.min_x = f64::NAN;
        assert!(query(&graph, &positions, &invalid_bounds).is_err());
    }
}
