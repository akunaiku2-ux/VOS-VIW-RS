use bibsna_model::CancellationToken;
use bibsna_netgen::{bipartite_projection_cancellable, BipartiteEdge, NetgenError, ProjectionMode};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const LEFT_ENTITIES: usize = 2_000;
const EDGE_COUNT: usize = 25_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

#[derive(Clone, Copy)]
struct Sample {
    total_secs: f64,
    cancel_latency_secs: f64,
}

#[derive(Clone, Copy)]
enum ProjectionCase {
    Raw,
    Cosine,
}

impl ProjectionCase {
    fn name(self) -> &'static str {
        match self {
            Self::Raw => "projection_raw_2k",
            Self::Cosine => "projection_cosine_2k",
        }
    }

    fn mode(self) -> ProjectionMode {
        match self {
            Self::Raw => ProjectionMode::Raw,
            Self::Cosine => ProjectionMode::Cosine,
        }
    }
}

/// Deterministic bipartite fixture: 2.000 left entities (`term-NNNN`), 25.000
/// weighted edges onto a 8.000-document pool. Duplicates (left,right) are
/// legitimate (weights accumulate) and keep construction O(E) without any
/// hash-map dedup. Deterministic index arithmetic; no randomness.
fn build_edges() -> Vec<BipartiteEdge> {
    (0..EDGE_COUNT)
        .map(|index| BipartiteEdge {
            left: format!("term-{:04}", (index * 137) % LEFT_ENTITIES),
            right: format!(
                "doc-{:05}",
                (index * 61 + (index / 2000) * 977 + 13) % 8_000
            ),
            weight: 1.0 + ((index % 3) as f64) * 0.5,
        })
        .collect()
}

fn run_once(edges: &[BipartiteEdge], case: ProjectionCase, delay: Duration) -> Sample {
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
    let result = bipartite_projection_cancellable(edges, case.mode(), &token);
    let returned_at = Instant::now();
    let cancelled_at = receiver
        .recv()
        .expect("canceller must publish its timestamp");
    canceller.join().expect("canceller thread must not panic");

    assert!(matches!(result, Err(NetgenError::Cancelled)));
    assert!(token.is_cancelled());
    Sample {
        total_secs: returned_at.duration_since(started).as_secs_f64(),
        cancel_latency_secs: returned_at
            .saturating_duration_since(cancelled_at)
            .as_secs_f64(),
    }
}

/// Opt-in cancellation latency matrix for bipartite projection (master §26).
/// Both modes run cooperative token checks per edge and per 1.024 nodes/
/// offsets in the aggregation and pairwise-similarity phases, so the cases
/// exercise the public projection end to end. Latency is expected to be
/// sub-millisecond by construction (one reference-check gap per ≤ 256 inner
/// iterations); timing is informational and cancellation scheduling is not
/// deterministic.
#[test]
#[ignore = "bipartite projection cancellation matrix: run explicitly with --ignored"]
fn scale_bipartite_projection_cancellation_latency() {
    let build_started = Instant::now();
    let edges = build_edges();
    let build_elapsed = build_started.elapsed().as_secs_f64();
    eprintln!(
        "scale_bipartite_projection_cancellation_latency_setup: left_entities={} edges={} build_elapsed_secs={:.9}",
        LEFT_ENTITIES,
        edges.len(),
        build_elapsed,
    );

    let cases = [ProjectionCase::Raw, ProjectionCase::Cosine];
    let delays: [(&str, u64); 3] = [("delay_1ms", 1), ("delay_5ms", 5), ("delay_20ms", 20)];

    for case in cases {
        for &(delay_name, delay_ms) in &delays {
            let delay = Duration::from_millis(delay_ms);
            for _ in 0..WARMUP_RUNS {
                run_once(&edges, case, delay);
            }

            let mut samples = Vec::with_capacity(MEASURED_RUNS);
            for repeat in 0..MEASURED_RUNS {
                let sample = run_once(&edges, case, delay);
                samples.push(sample);
                eprintln!(
                    "scale_bipartite_projection_cancellation_latency: case={} left_entities={} edges={} delay={} repeat={} warmup_runs={} measured_runs={} total_secs={:.9} cancel_latency_secs={:.9} error=Cancelled",
                    case.name(),
                    LEFT_ENTITIES,
                    edges.len(),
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
                "scale_bipartite_projection_cancellation_latency_summary: case={} left_entities={} edges={} delay={} runs={} warmup_runs={} min_total_secs={:.9} max_total_secs={:.9} mean_total_secs={:.9} min_cancel_latency_secs={:.9} max_cancel_latency_secs={:.9} mean_cancel_latency_secs={:.9} range_cancel_latency_secs={:.9} build_elapsed_secs={:.9} correctness=passed cancelled=true",
                case.name(),
                LEFT_ENTITIES,
                edges.len(),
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
