//! Opt-in shortest-path cancellation latency matrix for master §26.
//! `BibSnaEngine::shortest_path` is the engine facade for shortest-path
//! queries on both code paths: breadth-first traversal (`weighted=false`,
//! via `IndexedGraph::bfs_tree_cancellable`) and non-negative-weight
//! Dijkstra (`weighted=true`, via `IndexedGraph::dijkstra_cancellable`).
//! Cancellation is checked during traversal (per settled/visited item and
//! at bounded checkpoints) and the full `IndexedGraph` is built through
//! `IndexedGraph::build_cancellable` (checkpoints every 4.096 validate /
//! index-map items and every 8.192 adjacency-fill edges), so a cancel
//! requested during the build is honoured inside the build.
//! Fixtures are synthetic and deterministic and shared between weightings:
//! `*_ring_50k` uses the 50k undirected ring (seed `"0"` → `"25000"`);
//! `*_viewport_50k_200k` reuses the 50k node/200k edge directed grid from
//! the resource matrix (seed `"12500"` → `"49999"`). Weights are
//! non-uniform but deterministic and positive (ring: `1.0 + (i % 7) * 0.25`
//! by edge index; grid: `1.0 + (i % 5) * 0.5` by edge index); the
//! unweighted path ignores them. Each (fixture, weighting) pair runs with
//! one warm-up and three measured runs per delay (`1/5/20 ms`), yielding
//! 36 samples / 12 cases. Correctness means the job returns
//! `CoreError::Algo(AlgoError::Cancelled)` and the token is left in the
//! cancelled state. Timing is informational; cancellation scheduling is not
//! deterministic.

use bibsna_algo::AlgoError;
use bibsna_core::{BibSnaEngine, CoreError};
use bibsna_model::{CancellationToken, Graph, GraphBuilder, GraphEdge};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const NODE_COUNT: usize = 50_000;
const GRID_WIDTH: usize = 250;
const GRID_HEIGHT: usize = 200;
const GRID_EDGES: usize = 200_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

#[derive(Clone, Copy)]
struct Sample {
    total_secs: f64,
    cancel_latency_secs: f64,
}

#[derive(Clone, Copy)]
enum PathCase {
    Ring50k,
    ViewportGrid50k200k,
}

impl PathCase {
    fn name(self, weighted: bool) -> &'static str {
        match (self, weighted) {
            (Self::Ring50k, false) => "shortest_path_unweighted_ring_50k",
            (Self::Ring50k, true) => "shortest_path_weighted_ring_50k",
            (Self::ViewportGrid50k200k, false) => "shortest_path_unweighted_viewport_50k_200k",
            (Self::ViewportGrid50k200k, true) => "shortest_path_weighted_viewport_50k_200k",
        }
    }

    fn source(self) -> &'static str {
        match self {
            Self::Ring50k => "0",
            Self::ViewportGrid50k200k => "12500",
        }
    }

    fn target(self) -> &'static str {
        match self {
            Self::Ring50k => "25000",
            Self::ViewportGrid50k200k => "49999",
        }
    }

    fn nodes(self) -> usize {
        match self {
            Self::Ring50k => NODE_COUNT,
            Self::ViewportGrid50k200k => GRID_WIDTH * GRID_HEIGHT,
        }
    }

    fn edges(self) -> usize {
        match self {
            Self::Ring50k => NODE_COUNT,
            Self::ViewportGrid50k200k => GRID_EDGES,
        }
    }
}

fn add_unique_edge(
    builder: &mut GraphBuilder,
    seen: &mut std::collections::BTreeSet<(usize, usize)>,
    u: usize,
    v: usize,
    weight: f64,
) {
    if u == v {
        return;
    }
    let (source, target) = if u < v { (u, v) } else { (v, u) };
    if !seen.insert((source, target)) {
        return;
    }
    builder
        .add_edge(GraphEdge::new(
            source.to_string(),
            target.to_string(),
            weight,
        ))
        .expect("shortest path fixture endpoints must exist");
}

fn build_ring(nodes: usize) -> Graph {
    let mut builder = GraphBuilder::new(false);
    for index in 0..nodes {
        builder.add_node(index.to_string(), index.to_string());
    }
    let mut seen = std::collections::BTreeSet::new();
    for index in 0..nodes {
        // Non-uniform positive weights keep the weighted (Dijkstra) code
        // path exercised; the unweighted (BFS) path ignores them.
        let weight = 1.0 + (index % 7) as f64 * 0.25;
        add_unique_edge(&mut builder, &mut seen, index, (index + 1) % nodes, weight);
    }
    let graph = builder.build();
    assert_eq!(graph.node_count(), nodes);
    assert_eq!(graph.edge_count(), nodes);
    graph
}

fn build_viewport_grid() -> Graph {
    const GRID_NODES: usize = GRID_WIDTH * GRID_HEIGHT;

    let mut builder = GraphBuilder::new(true);
    for index in 0..GRID_NODES {
        builder.add_node(index.to_string(), index.to_string());
    }
    for index in 0..GRID_EDGES {
        let source = index % GRID_NODES;
        let band = index / GRID_NODES;
        let target = (source + 1 + band * 1_009) % GRID_NODES;
        let weight = 1.0 + (index % 5) as f64 * 0.5;
        builder
            .add_edge(GraphEdge::new(
                source.to_string(),
                target.to_string(),
                weight,
            ))
            .expect("shortest path fixture endpoints must exist");
    }
    let graph = builder.build();
    assert_eq!(graph.node_count(), GRID_NODES);
    assert_eq!(graph.edge_count(), GRID_EDGES);
    graph
}

/// Run one shortest-path query while another thread requests cancellation.
/// The timestamp is taken immediately before `cancel()`, so latency covers
/// the time until the cooperative job returns the structured Cancelled error.
fn run_once(
    engine: &BibSnaEngine,
    graph: &Graph,
    case: PathCase,
    weighted: bool,
    delay: Duration,
) -> Sample {
    let token = CancellationToken::new();
    let (sender, receiver) = mpsc::channel();
    let canceller_token = token.clone();
    let canceller = thread::spawn(move || {
        thread::sleep(delay);
        let cancelled_at = Instant::now();
        canceller_token.cancel();
        sender
            .send(cancelled_at)
            .expect("cancellation timestamp receiver must remain alive");
    });

    let started = Instant::now();
    let result = engine.shortest_path(graph, case.source(), case.target(), weighted, &token, &None);
    let returned_at = Instant::now();
    let cancelled_at = receiver
        .recv()
        .expect("canceller must publish its timestamp");
    canceller.join().expect("canceller thread must not panic");

    assert!(
        matches!(result, Err(CoreError::Algo(AlgoError::Cancelled))),
        "shortest path must return structured cancellation"
    );
    assert!(token.is_cancelled());
    Sample {
        total_secs: returned_at.duration_since(started).as_secs_f64(),
        cancel_latency_secs: returned_at
            .saturating_duration_since(cancelled_at)
            .as_secs_f64(),
    }
}

/// Opt-in shortest-path cancellation latency matrix for master §26. The
/// fixtures are synthetic; this matrix is observational evidence on one
/// runner, not a complete performance gate.
#[test]
#[ignore = "shortest path cancellation matrix: run explicitly with --ignored"]
fn scale_shortest_path_cancellation_latency() {
    let engine = BibSnaEngine::new();
    let build_started = Instant::now();
    let ring = build_ring(NODE_COUNT);
    let grid = build_viewport_grid();
    let build_elapsed = build_started.elapsed().as_secs_f64();

    let cases = [PathCase::Ring50k, PathCase::ViewportGrid50k200k];
    let weightings = [false, true];
    let delays: [(&str, u64); 3] = [("delay_1ms", 1), ("delay_5ms", 5), ("delay_20ms", 20)];

    for case in cases {
        let graph = match case {
            PathCase::Ring50k => &ring,
            PathCase::ViewportGrid50k200k => &grid,
        };
        for &weighted in &weightings {
            for &(delay_name, delay_ms) in &delays {
                let delay = Duration::from_millis(delay_ms);
                for _ in 0..WARMUP_RUNS {
                    run_once(&engine, graph, case, weighted, delay);
                }

                let mut samples = Vec::with_capacity(MEASURED_RUNS);
                for repeat in 0..MEASURED_RUNS {
                    let sample = run_once(&engine, graph, case, weighted, delay);
                    samples.push(sample);
                    eprintln!(
                    "scale_shortest_path_cancellation_latency: case={} nodes={} edges={} delay={} repeat={} warmup_runs={} measured_runs={} total_secs={:.9} cancel_latency_secs={:.9} error=Cancelled",
                    case.name(weighted),
                    case.nodes(),
                    case.edges(),
                    delay_name,
                    repeat + 1,
                    WARMUP_RUNS,
                    MEASURED_RUNS,
                    sample.total_secs,
                    sample.cancel_latency_secs,
                );
                }

                let mut min_total = f64::INFINITY;
                let mut max_total = 0.0f64;
                let mut sum_total = 0.0f64;
                let mut min_cancel = f64::INFINITY;
                let mut max_cancel = 0.0f64;
                let mut sum_cancel = 0.0f64;
                for sample in &samples {
                    min_total = min_total.min(sample.total_secs);
                    max_total = max_total.max(sample.total_secs);
                    sum_total += sample.total_secs;
                    min_cancel = min_cancel.min(sample.cancel_latency_secs);
                    max_cancel = max_cancel.max(sample.cancel_latency_secs);
                    sum_cancel += sample.cancel_latency_secs;
                }
                let count = samples.len() as f64;
                eprintln!(
                "scale_shortest_path_cancellation_latency_summary: case={} nodes={} edges={} delay={} runs={} warmup_runs={} min_total_secs={:.9} max_total_secs={:.9} mean_total_secs={:.9} min_cancel_latency_secs={:.9} max_cancel_latency_secs={:.9} mean_cancel_latency_secs={:.9} range_cancel_latency_secs={:.9} build_elapsed_secs={:.9} correctness=passed cancelled=true",
                case.name(weighted),
                case.nodes(),
                case.edges(),
                delay_name,
                samples.len(),
                WARMUP_RUNS,
                min_total,
                max_total,
                sum_total / count,
                min_cancel,
                max_cancel,
                sum_cancel / count,
                max_cancel - min_cancel,
                build_elapsed,
            );
            }
        }
    }
}
