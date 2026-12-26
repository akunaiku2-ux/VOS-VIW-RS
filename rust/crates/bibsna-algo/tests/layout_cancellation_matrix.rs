use bibsna_algo::{
    force_atlas2, fruchterman_reingold, vos_mapping, AlgoError, ForceAtlas2Params, LayoutParams,
    VosParams,
};
use bibsna_model::{CancellationToken, Graph, GraphBuilder, GraphEdge};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const NODE_COUNT: usize = 10_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

#[derive(Clone, Copy)]
struct Sample {
    total_secs: f64,
    cancel_latency_secs: f64,
}

#[derive(Clone, Copy)]
enum LayoutAlgorithm {
    Vos,
    ForceAtlas2,
    ForceAtlas2BarnesHut,
    FruchtermanReingold,
}

impl LayoutAlgorithm {
    fn name(self) -> &'static str {
        match self {
            Self::Vos => "vos",
            Self::ForceAtlas2 => "force_atlas2_exact",
            Self::ForceAtlas2BarnesHut => "force_atlas2_barnes_hut",
            Self::FruchtermanReingold => "fruchterman_reingold",
        }
    }
}

fn build_ring() -> Graph {
    let mut builder = GraphBuilder::new(false);
    for index in 0..NODE_COUNT {
        let id = index.to_string();
        builder.add_node(id.clone(), id);
    }
    for index in 0..NODE_COUNT {
        let source = index.to_string();
        let target = ((index + 1) % NODE_COUNT).to_string();
        builder
            .add_edge(GraphEdge::new(source, target, 1.0))
            .expect("layout fixture endpoints must exist");
    }
    let graph = builder.build();
    assert_eq!(graph.node_count(), NODE_COUNT);
    assert_eq!(graph.edge_count(), NODE_COUNT);
    graph
}

/// Run one layout while another thread requests cancellation. Graph construction
/// is outside the timed region; the timestamp is taken immediately before cancel().
fn run_once(graph: &Graph, algorithm: LayoutAlgorithm, delay: Duration) -> Sample {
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
        LayoutAlgorithm::Vos => vos_mapping(
            graph,
            &VosParams {
                max_iterations: 300,
                ..Default::default()
            },
            &token,
            &None,
        ),
        LayoutAlgorithm::ForceAtlas2 => force_atlas2(
            graph,
            &ForceAtlas2Params {
                max_iterations: 300,
                theta: 0.0,
                ..Default::default()
            },
            &token,
            &None,
        ),
        LayoutAlgorithm::ForceAtlas2BarnesHut => force_atlas2(
            graph,
            &ForceAtlas2Params {
                max_iterations: 300,
                theta: 1.2,
                ..Default::default()
            },
            &token,
            &None,
        ),
        LayoutAlgorithm::FruchtermanReingold => fruchterman_reingold(
            graph,
            &LayoutParams {
                max_iterations: 300,
                ..Default::default()
            },
            &token,
            &None,
        ),
    };
    let returned_at = Instant::now();
    let cancelled_at = receiver
        .recv()
        .expect("canceller must publish its timestamp");
    canceller.join().expect("canceller thread must not panic");

    assert!(
        matches!(result, Err(AlgoError::Cancelled)),
        "layout must return structured cancellation for {}",
        algorithm.name()
    );
    assert!(token.is_cancelled());
    Sample {
        total_secs: returned_at.duration_since(started).as_secs_f64(),
        cancel_latency_secs: returned_at
            .saturating_duration_since(cancelled_at)
            .as_secs_f64(),
    }
}

/// Opt-in layout cancellation matrix for master §26. The four algorithm paths
/// use the same synthetic ring and delay grid. ForceAtlas2 covers both exact
/// all-pairs and Barnes–Hut repulsion so both cancellation boundaries are
/// exercised. Results are observational and are not a cross-runner SLO.
#[test]
#[ignore = "scale layout cancellation matrix: run explicitly with --ignored"]
fn scale_layout_cancellation_latency() {
    let build_started = Instant::now();
    let graph = build_ring();
    let build_elapsed = build_started.elapsed().as_secs_f64();
    let algorithms = [
        LayoutAlgorithm::Vos,
        LayoutAlgorithm::ForceAtlas2,
        LayoutAlgorithm::ForceAtlas2BarnesHut,
        LayoutAlgorithm::FruchtermanReingold,
    ];
    let delays: [(&str, u64); 3] = [("delay_1ms", 1), ("delay_5ms", 5), ("delay_20ms", 20)];

    for algorithm in algorithms {
        for &(delay_name, delay_ms) in &delays {
            let delay = Duration::from_millis(delay_ms);
            for _ in 0..WARMUP_RUNS {
                run_once(&graph, algorithm, delay);
            }

            let mut samples = Vec::with_capacity(MEASURED_RUNS);
            for repeat in 0..MEASURED_RUNS {
                let sample = run_once(&graph, algorithm, delay);
                samples.push(sample);
                eprintln!(
                    "scale_layout_cancellation_latency: case={} nodes={} edges={} delay={} repeat={} warmup_runs={} measured_runs={} total_secs={:.9} cancel_latency_secs={:.9} error=Cancelled",
                    algorithm.name(),
                    graph.node_count(),
                    graph.edge_count(),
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
                "scale_layout_cancellation_latency_summary: case={} nodes={} edges={} delay={} runs={} warmup_runs={} min_total_secs={:.9} max_total_secs={:.9} mean_total_secs={:.9} min_cancel_latency_secs={:.9} max_cancel_latency_secs={:.9} mean_cancel_latency_secs={:.9} range_cancel_latency_secs={:.9} build_elapsed_secs={:.9} correctness=passed cancelled=true",
                algorithm.name(),
                graph.node_count(),
                graph.edge_count(),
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
