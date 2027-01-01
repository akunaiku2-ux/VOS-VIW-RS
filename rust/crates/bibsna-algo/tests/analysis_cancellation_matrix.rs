use bibsna_algo::{betweenness, leiden, AlgoError, BetweennessParams};
use bibsna_model::{CancellationToken, Graph, GraphBuilder, GraphEdge};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const BETWEENNESS_NODES: usize = 20_000;
const LEIDEN_NODES: usize = 50_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

#[derive(Clone, Copy)]
struct Sample {
    total_secs: f64,
    cancel_latency_secs: f64,
}

#[derive(Clone, Copy)]
enum AnalysisAlgorithm {
    BetweennessExact,
    Leiden,
}

impl AnalysisAlgorithm {
    fn name(self) -> &'static str {
        match self {
            Self::BetweennessExact => "betweenness_exact",
            Self::Leiden => "leiden",
        }
    }
}

fn build_ring(node_count: usize) -> Graph {
    let mut builder = GraphBuilder::new(false);
    for index in 0..node_count {
        let id = index.to_string();
        builder.add_node(id.clone(), id);
    }
    for index in 0..node_count {
        let source = index.to_string();
        let target = ((index + 1) % node_count).to_string();
        builder
            .add_edge(GraphEdge::new(source, target, 1.0))
            .expect("analysis cancellation fixture endpoints must exist");
    }
    let graph = builder.build();
    assert_eq!(graph.node_count(), node_count);
    assert_eq!(graph.edge_count(), node_count);
    graph
}

/// Run one analysis while another thread requests cancellation. Graph
/// construction is outside the timed region; the timestamp is taken
/// immediately before `cancel()`, so the reported latency covers the time
/// until the cooperative job returns the structured Cancelled error.
fn run_once(
    betweenness_graph: &Graph,
    leiden_graph: &Graph,
    algorithm: AnalysisAlgorithm,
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
    let result = match algorithm {
        AnalysisAlgorithm::BetweennessExact => betweenness(
            betweenness_graph,
            &BetweennessParams {
                weighted: false,
                sample_sources: None,
                seed: 42,
                normalized: true,
            },
            &token,
            &None,
        )
        .map(|_| ()),
        AnalysisAlgorithm::Leiden => leiden(leiden_graph, 1.0, 42, &token).map(|_| ()),
    };
    let returned_at = Instant::now();
    let cancelled_at = receiver
        .recv()
        .expect("canceller must publish its timestamp");
    canceller.join().expect("canceller thread must not panic");

    assert!(matches!(result, Err(AlgoError::Cancelled)));
    assert!(token.is_cancelled());
    Sample {
        total_secs: returned_at.duration_since(started).as_secs_f64(),
        cancel_latency_secs: returned_at
            .saturating_duration_since(cancelled_at)
            .as_secs_f64(),
    }
}

/// Opt-in cancellation latency matrix for the non-import, non-layout,
/// non-Louvain analysis surface that cooperative cancellation covers (master
/// §26). Betweenness runs exact all-sources Brandes on a 20k ring (the callout
/// case for a long-running sweep; 20k keeps the 20 ms delay case safely
/// slower than the cancellation delay on fast runners); Leiden runs on a 50k
/// ring with the same cooperative token checks as Louvain. Graph
/// construction is excluded from the timed region. Timing is informational:
/// cancellation scheduling is not expected to be deterministic across
/// runners.
#[test]
#[ignore = "analysis cancellation matrix: run explicitly with --ignored"]
fn scale_analysis_cancellation_latency() {
    let build_started = Instant::now();
    let betweenness_graph = build_ring(BETWEENNESS_NODES);
    let leiden_graph = build_ring(LEIDEN_NODES);
    let build_elapsed = build_started.elapsed().as_secs_f64();

    let algorithms = [
        AnalysisAlgorithm::BetweennessExact,
        AnalysisAlgorithm::Leiden,
    ];
    let delays: [(&str, u64); 3] = [("delay_1ms", 1), ("delay_5ms", 5), ("delay_20ms", 20)];

    for algorithm in algorithms {
        let delay_graph = match algorithm {
            AnalysisAlgorithm::BetweennessExact => &betweenness_graph,
            AnalysisAlgorithm::Leiden => &leiden_graph,
        };
        for &(delay_name, delay_ms) in &delays {
            let delay = Duration::from_millis(delay_ms);
            for _ in 0..WARMUP_RUNS {
                run_once(&betweenness_graph, &leiden_graph, algorithm, delay);
            }

            let mut samples = Vec::with_capacity(MEASURED_RUNS);
            for repeat in 0..MEASURED_RUNS {
                let sample = run_once(&betweenness_graph, &leiden_graph, algorithm, delay);
                samples.push(sample);
                eprintln!(
                    "scale_analysis_cancellation_latency: case={} nodes={} edges={} delay={} repeat={} warmup_runs={} measured_runs={} total_secs={:.9} cancel_latency_secs={:.9} error=Cancelled",
                    algorithm.name(),
                    delay_graph.node_count(),
                    delay_graph.edge_count(),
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
                "scale_analysis_cancellation_latency_summary: case={} nodes={} edges={} delay={} runs={} warmup_runs={} min_total_secs={:.9} max_total_secs={:.9} mean_total_secs={:.9} min_cancel_latency_secs={:.9} max_cancel_latency_secs={:.9} mean_cancel_latency_secs={:.9} range_cancel_latency_secs={:.9} build_elapsed_secs={:.9} correctness=passed cancelled=true",
                algorithm.name(),
                delay_graph.node_count(),
                delay_graph.edge_count(),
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
