use bibsna_model::CancellationToken;
use bibsna_render::{density_grid_cancellable, RenderError};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const POINT_COUNT: usize = 5_000;
const GRID_COLS: usize = 128;
const GRID_ROWS: usize = 128;
const BANDWIDTH: f64 = 2.5;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

#[derive(Clone, Copy)]
struct Sample {
    total_secs: f64,
    cancel_latency_secs: f64,
}

#[derive(Clone, Copy)]
enum KdeCase {
    UniformWeights,
    ExplicitWeights,
}

impl KdeCase {
    fn name(self) -> &'static str {
        match self {
            Self::UniformWeights => "kde_grid_5k_uniform_weights",
            Self::ExplicitWeights => "kde_grid_5k_explicit_weights",
        }
    }
}

/// Deterministic scatter: an Archimedean golden-angle spiral over a
/// sqrt-spaced radius range, so the fixture is position-independent of RNG.
fn build_points() -> Vec<(f64, f64)> {
    (0..POINT_COUNT)
        .map(|index| {
            let t = index as f64 * 0.618_033_988_749_895;
            let r = (index as f64 / POINT_COUNT as f64).sqrt() * 100.0;
            (r * t.cos(), r * t.sin())
        })
        .collect()
}

/// Run one KDE grid evaluation while another thread requests cancellation.
/// The point cloud is built before the timed region; the timestamp is taken
/// immediately before `cancel()`, so the reported latency covers the time
/// until the cooperative job returns the structured Cancelled error.
fn run_once(points: &[(f64, f64)], weights: &[f64], case: KdeCase, delay: Duration) -> Sample {
    let selected: &[f64] = match case {
        KdeCase::UniformWeights => &[],
        KdeCase::ExplicitWeights => weights,
    };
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
    let result = density_grid_cancellable(
        points, selected, -100.0, 100.0, -100.0, 100.0, GRID_COLS, GRID_ROWS, BANDWIDTH, &token,
    );
    let returned_at = Instant::now();
    let cancelled_at = receiver
        .recv()
        .expect("canceller must publish its timestamp");
    canceller.join().expect("canceller thread must not panic");

    assert!(matches!(result, Err(RenderError::Cancelled)));
    assert!(token.is_cancelled());
    Sample {
        total_secs: returned_at.duration_since(started).as_secs_f64(),
        cancel_latency_secs: returned_at
            .saturating_duration_since(cancelled_at)
            .as_secs_f64(),
    }
}

/// Opt-in cancellation latency matrix for the KDE heatmap surface
/// (master §26). Both cases exercise the real cooperative loop inside
/// `density_grid_cancellable` (token check at the entry and per 1.024 points
/// inside `kde_density_cancellable`, plus one final check per grid), so the
/// cases measure the render surface end-to-end rather than a probe.
/// Timing is informational; cancellation scheduling is not deterministic.
#[test]
#[ignore = "KDE cancellation matrix: run explicitly with --ignored"]
fn scale_kde_cancellation_latency() {
    let build_started = Instant::now();
    let points = build_points();
    let weights: Vec<f64> = (0..POINT_COUNT)
        .map(|index| 1.0 + (index % 7) as f64)
        .collect();
    let build_elapsed = build_started.elapsed().as_secs_f64();

    let cases = [KdeCase::UniformWeights, KdeCase::ExplicitWeights];
    let delays: [(&str, u64); 3] = [("delay_1ms", 1), ("delay_5ms", 5), ("delay_20ms", 20)];

    for case in cases {
        for &(delay_name, delay_ms) in &delays {
            let delay = Duration::from_millis(delay_ms);
            for _ in 0..WARMUP_RUNS {
                run_once(&points, &weights, case, delay);
            }

            let mut samples = Vec::with_capacity(MEASURED_RUNS);
            for repeat in 0..MEASURED_RUNS {
                let sample = run_once(&points, &weights, case, delay);
                samples.push(sample);
                eprintln!(
                    "scale_kde_cancellation_latency: case={} points={} grid={}x{} delay={} repeat={} warmup_runs={} measured_runs={} total_secs={:.9} cancel_latency_secs={:.9} error=Cancelled",
                    case.name(),
                    POINT_COUNT,
                    GRID_COLS,
                    GRID_ROWS,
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
                "scale_kde_cancellation_latency_summary: case={} points={} grid={}x{} delay={} runs={} warmup_runs={} min_total_secs={:.9} max_total_secs={:.9} mean_total_secs={:.9} min_cancel_latency_secs={:.9} max_cancel_latency_secs={:.9} mean_cancel_latency_secs={:.9} range_cancel_latency_secs={:.9} build_elapsed_secs={:.9} correctness=passed cancelled=true",
                case.name(),
                POINT_COUNT,
                GRID_COLS,
                GRID_ROWS,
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
