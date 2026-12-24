use bibsna_core::{BibSnaEngine, ViewportBounds, ViewportBuffer, ViewportQueryOptions};
use bibsna_model::{AttrValue, Graph, GraphBuilder, GraphEdge};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

const NODE_COUNT: usize = 50_000;
const EDGE_COUNT: usize = 200_000;
const GRID_WIDTH: usize = 250;
const GRID_HEIGHT: usize = 200;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

#[derive(Clone, Copy)]
struct BoundsCase {
    name: &'static str,
    bounds: ViewportBounds,
}

const BOUNDS_CASES: [BoundsCase; 4] = [
    BoundsCase {
        name: "full",
        bounds: ViewportBounds {
            min_x: 0.0,
            max_x: 249.0,
            min_y: 0.0,
            max_y: 199.0,
        },
    },
    BoundsCase {
        name: "quadrant",
        bounds: ViewportBounds {
            min_x: 0.0,
            max_x: 124.0,
            min_y: 0.0,
            max_y: 99.0,
        },
    },
    BoundsCase {
        name: "vertical_strip",
        bounds: ViewportBounds {
            min_x: 100.0,
            max_x: 149.0,
            min_y: 0.0,
            max_y: 199.0,
        },
    },
    BoundsCase {
        name: "outside",
        bounds: ViewportBounds {
            min_x: 250.0,
            max_x: 300.0,
            min_y: 0.0,
            max_y: 199.0,
        },
    },
];

const LOD_LEVELS: [u32; 3] = [0, 1, 2];

fn build_fixture() -> (Graph, Vec<(f64, f64)>) {
    assert_eq!(GRID_WIDTH * GRID_HEIGHT, NODE_COUNT);
    let mut builder = GraphBuilder::new(true);
    let mut positions = Vec::with_capacity(NODE_COUNT);
    for index in 0..NODE_COUNT {
        let id = index.to_string();
        positions.push(((index % GRID_WIDTH) as f64, (index / GRID_WIDTH) as f64));
        builder.add_node(id.clone(), id);
    }
    for index in 0..EDGE_COUNT {
        let source = index % NODE_COUNT;
        let band = index / NODE_COUNT;
        let target = (source + 1 + band * 1_009) % NODE_COUNT;
        builder
            .add_edge(GraphEdge::new(source.to_string(), target.to_string(), 1.0))
            .expect("viewport query fixture endpoints must exist");
    }
    let mut graph = builder.build();
    for (index, node) in graph.nodes.iter_mut().enumerate() {
        let kind = if index % 2 == 0 { "even" } else { "odd" };
        node.attributes
            .insert("kind".to_string(), AttrValue::Text(kind.to_string()));
    }
    assert_eq!(graph.node_count(), NODE_COUNT);
    assert_eq!(graph.edge_count(), EDGE_COUNT);
    (graph, positions)
}

fn expected_query(
    graph: &Graph,
    positions: &[(f64, f64)],
    bounds: &ViewportBounds,
    lod: u32,
) -> (Vec<usize>, Vec<usize>) {
    let stride = 1usize.checked_shl(lod).unwrap_or(usize::MAX);
    let visible: Vec<usize> = positions
        .iter()
        .enumerate()
        .filter(|(_, (x, y))| {
            x.is_finite()
                && y.is_finite()
                && *x >= bounds.min_x
                && *x <= bounds.max_x
                && *y >= bounds.min_y
                && *y <= bounds.max_y
        })
        .map(|(index, _)| index)
        .collect();
    let selected: Vec<usize> = visible
        .into_iter()
        .enumerate()
        .filter(|(position, _)| *position % stride == 0)
        .map(|(_, index)| index)
        .collect();
    let selected_set: BTreeSet<usize> = selected.iter().copied().collect();
    let index_map = graph.index_map();
    let edges = graph
        .edges
        .iter()
        .enumerate()
        .filter(|(_, edge)| {
            let source = index_map.get(&edge.source).copied().expect("source");
            let target = index_map.get(&edge.target).copied().expect("target");
            selected_set.contains(&source) && selected_set.contains(&target)
        })
        .map(|(index, _)| index)
        .collect();
    (selected, edges)
}

fn assert_buffer(
    graph: &Graph,
    buffer: &ViewportBuffer,
    expected_nodes: &[usize],
    expected_edges: &[usize],
) {
    let expected_node_indices: Vec<u32> = expected_nodes
        .iter()
        .map(|index| u32::try_from(*index).expect("node index"))
        .collect();
    let expected_edge_indices: Vec<u32> = expected_edges
        .iter()
        .map(|index| u32::try_from(*index).expect("edge index"))
        .collect();
    assert_eq!(buffer.node_indices, expected_node_indices);
    assert_eq!(buffer.edge_indices, expected_edge_indices);
    assert_eq!(buffer.node_ids.len(), expected_nodes.len());
    assert_eq!(buffer.positions.len(), expected_nodes.len() * 2);
    assert_eq!(buffer.sizes.len(), expected_nodes.len());
    assert_eq!(buffer.colors_rgb.len(), expected_nodes.len());
    assert_eq!(buffer.edge_endpoints.len(), expected_edges.len() * 2);
    for values in buffer.attributes.values() {
        assert_eq!(values.len(), expected_nodes.len());
    }

    let buffer_by_source: BTreeMap<u32, u32> = buffer
        .node_indices
        .iter()
        .enumerate()
        .map(|(buffer_index, source)| {
            (
                *source,
                u32::try_from(buffer_index).expect("buffer index"),
            )
        })
        .collect();
    let index_map = graph.index_map();
    for (edge_position, edge_index) in buffer.edge_indices.iter().enumerate() {
        let edge = &graph.edges[*edge_index as usize];
        let source = index_map.get(&edge.source).copied().expect("source");
        let target = index_map.get(&edge.target).copied().expect("target");
        let source_buffer = buffer_by_source[&(source as u32)];
        let target_buffer = buffer_by_source[&(target as u32)];
        assert_eq!(buffer.edge_endpoints[edge_position * 2], source_buffer);
        assert_eq!(buffer.edge_endpoints[edge_position * 2 + 1], target_buffer);
    }
}

fn options() -> ViewportQueryOptions {
    ViewportQueryOptions {
        bounds: ViewportBounds {
            min_x: 0.0,
            max_x: 0.0,
            min_y: 0.0,
            max_y: 0.0,
        },
        lod: 0,
        weights: Some(vec![1.0; NODE_COUNT]),
        clusters: Some((0..NODE_COUNT as u32).map(|index| index % 8).collect()),
        attribute_names: vec!["kind".to_string(), "missing".to_string()],
    }
}

/// Opt-in visible-edge/LOD matrix for master §19.7 and §26. Graph construction
/// and oracle computation are excluded from the timed query.
#[test]
#[ignore = "scale viewport query matrix: run explicitly with --ignored"]
fn scale_viewport_query_matrix() {
    let build_started = Instant::now();
    let (graph, positions) = build_fixture();
    let build_elapsed = build_started.elapsed().as_secs_f64();
    let base_options = options();

    for bounds_case in &BOUNDS_CASES {
        for lod in LOD_LEVELS {
            let (expected_nodes, expected_edges) =
                expected_query(&graph, &positions, &bounds_case.bounds, lod);
            if bounds_case.name == "full" && lod == 0 {
                assert_eq!(expected_nodes.len(), NODE_COUNT);
                assert_eq!(expected_edges.len(), EDGE_COUNT);
            }
            if bounds_case.name == "outside" {
                assert!(expected_nodes.is_empty());
                assert!(expected_edges.is_empty());
            }
            let mut query_options = base_options.clone();
            query_options.bounds = bounds_case.bounds;
            query_options.lod = lod;

            for _ in 0..WARMUP_RUNS {
                let buffer = BibSnaEngine::viewport_query(&graph, &positions, &query_options)
                    .expect("warm-up viewport query");
                assert_buffer(&graph, &buffer, &expected_nodes, &expected_edges);
            }

            let mut first: Option<ViewportBuffer> = None;
            let mut samples = Vec::with_capacity(MEASURED_RUNS);
            for repeat in 0..MEASURED_RUNS {
                let started = Instant::now();
                let buffer = BibSnaEngine::viewport_query(&graph, &positions, &query_options)
                    .expect("measured viewport query");
                let elapsed = started.elapsed().as_secs_f64();
                assert_buffer(&graph, &buffer, &expected_nodes, &expected_edges);
                if let Some(reference) = &first {
                    assert_eq!(&buffer, reference, "determinism");
                } else {
                    first = Some(buffer.clone());
                }
                samples.push(elapsed);
                eprintln!(
                    "scale_viewport_query_matrix: case={} lod={} nodes={} edges={} visible_nodes={} visible_edges={} repeat={} warmup_runs={} measured_runs={} elapsed_secs={:.9} nodes_per_sec={:.3} edges_per_sec={:.3}",
                    bounds_case.name,
                    lod,
                    graph.node_count(),
                    graph.edge_count(),
                    buffer.node_count(),
                    buffer.edge_count(),
                    repeat + 1,
                    WARMUP_RUNS,
                    MEASURED_RUNS,
                    elapsed,
                    buffer.node_count() as f64 / elapsed,
                    buffer.edge_count() as f64 / elapsed,
                );
            }

            let mut min = f64::INFINITY;
            let mut max = 0.0f64;
            let mut sum = 0.0f64;
            for sample in &samples {
                min = min.min(*sample);
                max = max.max(*sample);
                sum += *sample;
            }
            let mean = sum / samples.len() as f64;
            eprintln!(
                "scale_viewport_query_matrix_summary: case={} lod={} nodes={} edges={} visible_nodes={} visible_edges={} runs={} warmup_runs={} min_secs={:.9} max_secs={:.9} mean_secs={:.9} range_secs={:.9} mean_nodes_per_sec={:.3} mean_edges_per_sec={:.3} deterministic=true correctness=passed build_elapsed_secs={:.9}",
                bounds_case.name,
                lod,
                graph.node_count(),
                graph.edge_count(),
                expected_nodes.len(),
                expected_edges.len(),
                samples.len(),
                WARMUP_RUNS,
                min,
                max,
                mean,
                max - min,
                expected_nodes.len() as f64 / mean,
                expected_edges.len() as f64 / mean,
                build_elapsed,
            );
        }
    }
}
