use bibsna_core::{BibSnaEngine, ViewportBounds};
use bibsna_model::{Graph, GraphBuilder, GraphEdge};
use std::time::Instant;

const NODE_COUNT: usize = 50_000;
const EDGE_COUNT: usize = 200_000;
const GRID_WIDTH: usize = 250;
const GRID_HEIGHT: usize = 200;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

struct Case {
    name: &'static str,
    bounds: ViewportBounds,
    expected_visible: usize,
}

const CASES: [Case; 5] = [
    Case {
        name: "full",
        bounds: ViewportBounds {
            min_x: 0.0,
            max_x: 249.0,
            min_y: 0.0,
            max_y: 199.0,
        },
        expected_visible: 50_000,
    },
    Case {
        name: "quadrant",
        bounds: ViewportBounds {
            min_x: 0.0,
            max_x: 124.0,
            min_y: 0.0,
            max_y: 99.0,
        },
        expected_visible: 12_500,
    },
    Case {
        name: "center",
        bounds: ViewportBounds {
            min_x: 50.0,
            max_x: 199.0,
            min_y: 50.0,
            max_y: 149.0,
        },
        expected_visible: 15_000,
    },
    Case {
        name: "vertical_strip",
        bounds: ViewportBounds {
            min_x: 100.0,
            max_x: 149.0,
            min_y: 0.0,
            max_y: 199.0,
        },
        expected_visible: 10_000,
    },
    Case {
        name: "outside",
        bounds: ViewportBounds {
            min_x: 250.0,
            max_x: 300.0,
            min_y: 0.0,
            max_y: 199.0,
        },
        expected_visible: 0,
    },
];

/// Build a deterministic directed fixture with a 250×200 position grid.
/// The four edge bands are distinct ordered pairs, so the fixture contains
/// exactly 200,000 edges without relying on duplicate-edge handling.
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
            .add_edge(GraphEdge::new(
                source.to_string(),
                target.to_string(),
                1.0,
            ))
            .expect("viewport fixture endpoints must exist");
    }
    let graph = builder.build();
    assert_eq!(graph.node_count(), NODE_COUNT);
    assert_eq!(graph.edge_count(), EDGE_COUNT);
    (graph, positions)
}

/// Independent grid oracle for the visible indices. Keeping this separate
/// from `viewport_nodes` makes the benchmark check both count and mapping.
fn expected_indices(case: &Case) -> Vec<usize> {
    (0..NODE_COUNT)
        .filter(|&index| {
            let x = (index % GRID_WIDTH) as f64;
            let y = (index / GRID_WIDTH) as f64;
            x >= case.bounds.min_x
                && x <= case.bounds.max_x
                && y >= case.bounds.min_y
                && y <= case.bounds.max_y
        })
        .collect()
}

/// Opt-in viewport scale matrix for master §26. Graph construction is
/// reported separately; only `BibSnaEngine::viewport_nodes` is timed. The
/// current API does not query edges or LOD, so those remain outside this test.
#[test]
#[ignore = "scale viewport matrix: run explicitly with --ignored"]
fn scale_viewport_matrix() {
    let build_started = Instant::now();
    let (graph, positions) = build_fixture();
    let build_elapsed = build_started.elapsed().as_secs_f64();

    for case in &CASES {
        let expected = expected_indices(case);
        assert_eq!(expected.len(), case.expected_visible, "case {}", case.name);
        for _ in 0..WARMUP_RUNS {
            let visible = BibSnaEngine::viewport_nodes(&positions, &case.bounds);
            assert_eq!(visible, expected, "warm-up case {}", case.name);
        }

        let mut first_visible: Option<Vec<usize>> = None;
        let mut samples = Vec::with_capacity(MEASURED_RUNS);
        for repeat in 0..MEASURED_RUNS {
            let started = Instant::now();
            let visible = BibSnaEngine::viewport_nodes(&positions, &case.bounds);
            let elapsed = started.elapsed().as_secs_f64();
            assert_eq!(visible, expected, "measured case {}", case.name);
            if let Some(reference) = &first_visible {
                assert_eq!(&visible, reference, "determinism case {}", case.name);
            } else {
                first_visible = Some(visible.clone());
            }
            samples.push(elapsed);
            eprintln!(
                "scale_viewport_matrix: case={} nodes={} edges={} min_x={} max_x={} min_y={} max_y={} repeat={} warmup_runs={} measured_runs={} visible_nodes={} elapsed_secs={:.9}",
                case.name,
                graph.node_count(),
                graph.edge_count(),
                case.bounds.min_x,
                case.bounds.max_x,
                case.bounds.min_y,
                case.bounds.max_y,
                repeat + 1,
                WARMUP_RUNS,
                MEASURED_RUNS,
                visible.len(),
                elapsed,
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
        let range = max - min;
        eprintln!(
            "scale_viewport_matrix_summary: case={} nodes={} edges={} min_x={} max_x={} min_y={} max_y={} visible_nodes={} runs={} warmup_runs={} min_secs={:.9} max_secs={:.9} mean_secs={:.9} range_secs={:.9} deterministic=true correctness=passed build_elapsed_secs={:.9}",
            case.name,
            graph.node_count(),
            graph.edge_count(),
            case.bounds.min_x,
            case.bounds.max_x,
            case.bounds.min_y,
            case.bounds.max_y,
            case.expected_visible,
            samples.len(),
            WARMUP_RUNS,
            min,
            max,
            mean,
            range,
            build_elapsed,
        );
    }
}
