use bibsna_model::{CancellationToken, Graph, GraphBuilder, GraphEdge};
use bibsna_render::{
    render_pdf_cancellable, render_png_cancellable, render_svg_cancellable, PdfOptions, PngOptions,
    RenderError, SvgOptions,
};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const NODE_COUNT: usize = 50_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

#[derive(Clone, Copy)]
struct Sample {
    total_secs: f64,
    cancel_latency_secs: f64,
}

#[derive(Clone, Copy)]
enum DocumentCase {
    Svg,
    Pdf,
    Png,
}

impl DocumentCase {
    fn name(self) -> &'static str {
        match self {
            Self::Svg => "render_svg_50k",
            Self::Pdf => "render_pdf_50k",
            Self::Png => "render_png_50k",
        }
    }
}

/// Ring fixture: 50k nodes/50k edges; positions on a deterministic
/// golden-angle spiral in [-100, 100]^2 so the transform path is shared
/// with the export matrix corpus.
fn build_ring() -> (Graph, Vec<(f64, f64)>) {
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
            .expect("document export cancellation fixture endpoints must exist");
    }
    let graph = builder.build();
    assert_eq!(graph.node_count(), NODE_COUNT);
    assert_eq!(graph.edge_count(), NODE_COUNT);
    let positions: Vec<(f64, f64)> = (0..NODE_COUNT)
        .map(|index| {
            let t = index as f64 * 0.618_033_988_749_895;
            let r = (index as f64 / NODE_COUNT as f64).sqrt() * 100.0;
            (r * t.cos(), r * t.sin())
        })
        .collect();
    (graph, positions)
}

/// Run one document render while another thread requests cancellation.
/// Built before the timed region; the timestamp is taken immediately
/// before `cancel()`, so the reported latency covers the time until the
/// cooperative render returns the structured Cancelled error.
fn run_once(
    graph: &Graph,
    positions: &[(f64, f64)],
    case: DocumentCase,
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
    let result = match case {
        DocumentCase::Svg => {
            render_svg_cancellable(graph, positions, None, None, &SvgOptions::default(), &token)
                .map(|_| ())
        }
        DocumentCase::Pdf => {
            render_pdf_cancellable(graph, positions, None, None, &PdfOptions::default(), &token)
                .map(|_| ())
        }
        DocumentCase::Png => {
            render_png_cancellable(graph, positions, None, None, &PngOptions::default(), &token)
                .map(|_| ())
        }
    };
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

/// Opt-in cancellation latency matrix for the SVG/PDF/PNG document export
/// surface (master §26). All three cases exercise the real cooperative
/// loops (token checks per edge/node/label stride, plus encoder checks for
/// PNG), so the cases measure the render surface end-to-end rather than a
/// probe. Timing is informational; cancellation scheduling is not
/// deterministic.
#[test]
#[ignore = "document export cancellation matrix: run explicitly with --ignored"]
fn scale_document_export_cancellation_latency() {
    let build_started = Instant::now();
    let (graph, positions) = build_ring();
    let build_elapsed = build_started.elapsed().as_secs_f64();

    let cases = [DocumentCase::Svg, DocumentCase::Pdf, DocumentCase::Png];
    let delays: [(&str, u64); 3] = [("delay_1ms", 1), ("delay_5ms", 5), ("delay_20ms", 20)];

    for case in cases {
        for &(delay_name, delay_ms) in &delays {
            let delay = Duration::from_millis(delay_ms);
            for _ in 0..WARMUP_RUNS {
                run_once(&graph, &positions, case, delay);
            }

            let mut samples = Vec::with_capacity(MEASURED_RUNS);
            for repeat in 0..MEASURED_RUNS {
                let sample = run_once(&graph, &positions, case, delay);
                samples.push(sample);
                eprintln!(
                    "scale_document_export_cancellation_latency: case={} nodes={} edges={} delay={} repeat={} warmup_runs={} measured_runs={} total_secs={:.9} cancel_latency_secs={:.9} error=Cancelled",
                    case.name(),
                    NODE_COUNT,
                    NODE_COUNT,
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
                "scale_document_export_cancellation_latency_summary: case={} nodes={} edges={} delay={} runs={} warmup_runs={} min_total_secs={:.9} max_total_secs={:.9} mean_total_secs={:.9} min_cancel_latency_secs={:.9} max_cancel_latency_secs={:.9} mean_cancel_latency_secs={:.9} range_cancel_latency_secs={:.9} build_elapsed_secs={:.9} correctness=passed cancelled=true",
                case.name(),
                NODE_COUNT,
                NODE_COUNT,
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
