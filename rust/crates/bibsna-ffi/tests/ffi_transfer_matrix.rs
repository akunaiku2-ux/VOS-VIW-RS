//! Opt-in large-payload UniFFI boundary benchmark for master §26
//! (§26.5 priority 8, FFI transfer overhead).
//!
//! What this benchmark can and cannot measure: from inside Rust we cannot
//! observe Kotlin/Swift marshalling, UniFFI internals, or on-device UI
//! consumption. What we can measure honestly is the full in-process boundary
//! path a large payload exercises through the JSON facade: input JSON
//! parsing, the typed core operation, and response JSON serialization —
//! versus the same typed operation called directly. The annotated
//! `delta_secs` is the JSON overhead of the boundary path under that
//! definition. Numbers are observational, single-runner, and not SLOs.

use bibsna_core::{BibSnaEngine, GraphImportFormat, ViewportBounds, ViewportQueryOptions};
use bibsna_ffi::FfiEngine;
use bibsna_model::{CancellationToken, Graph, GraphBuilder, GraphEdge};
use std::time::Instant;

const NODE_COUNT: usize = 50_000;
const GRID_WIDTH: usize = 250;
const GRID_HEIGHT: usize = 200;
const EDGE_COUNT: usize = 200_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

struct Fixture {
    graph: Graph,
    positions: Vec<(f64, f64)>,
    graph_json: String,
    positions_json: String,
    options: ViewportQueryOptions,
    options_json: String,
    import_csv: String,
    engine: BibSnaEngine,
}

/// Directed 250x200 grid (50k nodes, 200k edges) with alternating `kind`
/// attributes, mirroring the viewport fixture of `resource_graph_matrix` so
/// payload sizes are comparable across matrices.
fn build_fixture() -> Fixture {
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
            .expect("FFI transfer fixture endpoints must exist");
    }
    let mut graph = builder.build();
    use bibsna_model::AttrValue;
    for (index, node) in graph.nodes.iter_mut().enumerate() {
        let kind = if index % 2 == 0 { "even" } else { "odd" };
        node.attributes
            .insert("kind".to_string(), AttrValue::Text(kind.to_string()));
    }
    assert_eq!(graph.node_count(), NODE_COUNT);
    assert_eq!(graph.edge_count(), EDGE_COUNT);

    let options = ViewportQueryOptions {
        bounds: ViewportBounds {
            min_x: -1.0,
            max_x: (GRID_WIDTH - 1) as f64 + 1.0,
            min_y: -1.0,
            max_y: (GRID_HEIGHT - 1) as f64 + 1.0,
        },
        lod: 0,
        weights: None,
        clusters: None,
        attribute_names: vec!["kind".to_string()],
    };
    let options_json = serde_json::to_string(&options).expect("options json");
    let graph_json = serde_json::to_string(&graph).expect("graph json");
    let positions_json = serde_json::to_string(&positions).expect("positions json");

    // Edge-list CSV with the same banded pattern as the grid.
    let mut import_csv = String::with_capacity(EDGE_COUNT * 12 + 32);
    import_csv.push_str("source,target,weight\n");
    for index in 0..EDGE_COUNT {
        let source = index % NODE_COUNT;
        let band = index / NODE_COUNT;
        let target = (source + 1 + band * 1_009) % NODE_COUNT;
        import_csv.push_str(&source.to_string());
        import_csv.push(',');
        import_csv.push_str(&target.to_string());
        import_csv.push_str(",1.0\n");
    }

    Fixture {
        graph,
        positions,
        graph_json,
        positions_json,
        options,
        options_json,
        import_csv,
        engine: BibSnaEngine::new(),
    }
}

#[derive(Clone, Copy)]
enum Case {
    ViewportQuery,
    ExportVosviewerMap,
    ImportEdgeListCsv,
}

impl Case {
    fn name(self) -> &'static str {
        match self {
            Self::ViewportQuery => "viewport_query_50k_200k",
            Self::ExportVosviewerMap => "export_vosviewer_map_50k_200k",
            Self::ImportEdgeListCsv => "import_edge_list_csv_50k_200k",
        }
    }
}

struct Sample {
    boundary_secs: f64,
    internal_secs: f64,
    response_bytes: usize,
}

fn run_once(fixture: &Fixture, ffi: &FfiEngine, case: Case) -> Sample {
    let token = CancellationToken::new();
    match case {
        Case::ViewportQuery => {
            let options_json = fixture.options_json.clone();
            let started = Instant::now();
            let boundary = ffi
                .viewport_query_json(&fixture.graph_json, &fixture.positions_json, &options_json)
                .expect("boundary viewport query must succeed");
            let boundary_secs = started.elapsed().as_secs_f64();

            let started = Instant::now();
            let buffer =
                BibSnaEngine::viewport_query(&fixture.graph, &fixture.positions, &fixture.options)
                    .expect("internal viewport query must succeed");
            let internal_secs = started.elapsed().as_secs_f64();

            assert_eq!(buffer.node_count(), NODE_COUNT);
            assert_eq!(buffer.edge_count(), EDGE_COUNT);
            assert_eq!(
                boundary,
                serde_json::to_string(&buffer).expect("buffer json"),
                "boundary response must equal the serialized internal buffer"
            );
            Sample {
                boundary_secs,
                internal_secs,
                response_bytes: boundary.len(),
            }
        }
        Case::ExportVosviewerMap => {
            let positions_json = fixture.positions_json.clone();
            let started = Instant::now();
            let boundary = ffi
                .export_vosviewer_map_json(&fixture.graph_json, Some(positions_json), None)
                .expect("boundary VOSviewer export must succeed");
            let boundary_secs = started.elapsed().as_secs_f64();

            let started = Instant::now();
            let internal = fixture
                .engine
                .export_vosviewer_map_with_layout(
                    &fixture.graph,
                    Some(&fixture.positions),
                    None,
                    &token,
                    &None,
                )
                .expect("internal VOSviewer export must succeed");
            let internal_secs = started.elapsed().as_secs_f64();

            assert_eq!(
                boundary, internal,
                "boundary and internal exports must match"
            );
            assert!(!boundary.is_empty());
            Sample {
                boundary_secs,
                internal_secs,
                response_bytes: boundary.len(),
            }
        }
        Case::ImportEdgeListCsv => {
            let started = Instant::now();
            let boundary = ffi
                .import_graph_json(&fixture.import_csv, "edge_list_csv")
                .expect("boundary edge list import must succeed");
            let boundary_secs = started.elapsed().as_secs_f64();

            let started = Instant::now();
            let outcome = fixture
                .engine
                .import_graph(&fixture.import_csv, GraphImportFormat::EdgeListCsv)
                .expect("internal edge list import must succeed");
            let internal_secs = started.elapsed().as_secs_f64();

            let doc: serde_json::Value =
                serde_json::from_str(&boundary).expect("boundary response must be JSON");
            assert_eq!(
                doc["graph"]["nodes"].as_array().map(Vec::len),
                Some(NODE_COUNT)
            );
            assert_eq!(
                doc["graph"]["edges"].as_array().map(Vec::len),
                Some(EDGE_COUNT)
            );
            assert!(doc["warnings"].is_array());
            assert_eq!(
                doc["graph"],
                serde_json::to_value(&outcome.graph).expect("outcome graph json"),
                "boundary graph must equal the internal import outcome"
            );
            Sample {
                boundary_secs,
                internal_secs,
                response_bytes: boundary.len(),
            }
        }
    }
}

/// Opt-in FFI transfer overhead matrix (master §26, §26.5 priority 8).
/// Wall-clock only; construction of the fixture is excluded from the timed
/// region. Each case runs one warm-up plus three measured runs of the full
/// boundary call and the equivalent typed internal call.
#[test]
#[ignore = "FFI transfer benchmark: run explicitly with --ignored"]
fn scale_ffi_transfer_matrix() {
    eprintln!("ffi_transfer_matrix: building fixture");
    let fixture = build_fixture();
    let input_bytes = fixture.graph_json.len()
        + fixture.positions_json.len()
        + fixture.options_json.len()
        + fixture.import_csv.len();

    let ffi = FfiEngine::new(1);
    for case in [
        Case::ViewportQuery,
        Case::ExportVosviewerMap,
        Case::ImportEdgeListCsv,
    ] {
        for _ in 0..WARMUP_RUNS {
            run_once(&fixture, &ffi, case);
        }

        let mut samples = Vec::with_capacity(MEASURED_RUNS);
        for repeat in 0..MEASURED_RUNS {
            let sample = run_once(&fixture, &ffi, case);
            samples.push(sample);
            let delta = sample.boundary_secs - sample.internal_secs;
            eprintln!(
                "ffi_transfer_matrix: case={} nodes={} edges={} repeat={} warmup_runs={} measured_runs={} boundary_secs={:.9} internal_secs={:.9} delta_secs={:.9} input_bytes={} response_bytes={} correctness=passed",
                case.name(),
                NODE_COUNT,
                EDGE_COUNT,
                repeat + 1,
                WARMUP_RUNS,
                MEASURED_RUNS,
                sample.boundary_secs,
                sample.internal_secs,
                delta,
                input_bytes,
                sample.response_bytes,
            );
        }

        let mut boundary_min = f64::INFINITY;
        let mut boundary_max = 0.0f64;
        let mut boundary_sum = 0.0f64;
        let mut internal_sum = 0.0f64;
        let mut delta_min = f64::INFINITY;
        let mut delta_max = f64::NEG_INFINITY;
        let mut delta_sum = 0.0f64;
        let mut response_bytes = 0usize;
        for sample in &samples {
            boundary_min = boundary_min.min(sample.boundary_secs);
            boundary_max = boundary_max.max(sample.boundary_secs);
            boundary_sum += sample.boundary_secs;
            internal_sum += sample.internal_secs;
            let delta = sample.boundary_secs - sample.internal_secs;
            delta_min = delta_min.min(delta);
            delta_max = delta_max.max(delta);
            delta_sum += delta;
            response_bytes = sample.response_bytes;
        }
        // Response size is deterministic; all runs must agree.
        assert!(samples.iter().all(|s| s.response_bytes == response_bytes));
        let count = samples.len() as f64;
        eprintln!(
            "ffi_transfer_matrix_summary: case={} nodes={} edges={} runs={} warmup_runs={} boundary_min_secs={:.9} boundary_mean_secs={:.9} boundary_max_secs={:.9} boundary_range_secs={:.9} internal_mean_secs={:.9} delta_min_secs={:.9} delta_mean_secs={:.9} delta_max_secs={:.9} input_bytes={} response_bytes={} correctness=passed",
            case.name(),
            NODE_COUNT,
            EDGE_COUNT,
            samples.len(),
            WARMUP_RUNS,
            boundary_min,
            boundary_sum / count,
            boundary_max,
            boundary_max - boundary_min,
            internal_sum / count,
            delta_min,
            delta_sum / count,
            delta_max,
            input_bytes,
            response_bytes,
        );
    }
}
