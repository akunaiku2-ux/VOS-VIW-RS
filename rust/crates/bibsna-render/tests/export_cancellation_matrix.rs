use bibsna_model::{AttrValue, CancellationToken, Graph, GraphBuilder, GraphEdge};
use bibsna_render::{export_vosviewer_map_cancellable, RenderError};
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
enum ExportCase {
    Positions,
    Attributes,
}

impl ExportCase {
    fn name(self) -> &'static str {
        match self {
            Self::Positions => "export_vosviewer_map_positions_50k",
            Self::Attributes => "export_vosviewer_map_attributes_50k",
        }
    }
}

/// Ring fixture: 50k nodes/50k edges, alternating labels, optional
/// `x`/`y`/`cluster`/`weight` Number attributes for the attribute-driven path.
fn build_ring(with_attributes: bool) -> (Graph, Vec<(f64, f64)>) {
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
            .expect("export cancellation fixture endpoints must exist");
    }
    let mut graph = builder.build();
    if with_attributes {
        for (index, node) in graph.nodes.iter_mut().enumerate() {
            node.attributes
                .insert("x".to_string(), AttrValue::Number((index % 250) as f64));
            node.attributes
                .insert("y".to_string(), AttrValue::Number((index / 250) as f64));
            node.attributes
                .insert("cluster".to_string(), AttrValue::Number((index % 8) as f64));
            node.attributes.insert(
                "weight".to_string(),
                AttrValue::Number(1.0 + (index % 5) as f64),
            );
        }
    }
    assert_eq!(graph.node_count(), NODE_COUNT);
    assert_eq!(graph.edge_count(), NODE_COUNT);
    let positions: Vec<(f64, f64)> = (0..NODE_COUNT)
        .map(|index| ((index % 250) as f64, (index / 250) as f64))
        .collect();
    (graph, positions)
}

/// Run one export while another thread requests cancellation. Graph and
/// positions are built before the timed region; the timestamp is taken
/// immediately before `cancel()`, so the reported latency covers the time
/// until the cooperative job returns the structured Cancelled error.
fn run_once(
    positions_graph: &Graph,
    positions: &[(f64, f64)],
    attributes_graph: &Graph,
    case: ExportCase,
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
        ExportCase::Positions => {
            export_vosviewer_map_cancellable(positions_graph, Some(positions), None, &token)
        }
        ExportCase::Attributes => {
            export_vosviewer_map_cancellable(attributes_graph, None, None, &token)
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

/// Opt-in cancellation latency matrix for large VOSviewer `.map` export
/// (master §26). Both paths are real cooperative loops (token check per
/// 256 nodes plus per bounded stride inside `incident_strengths`), so the
/// cases exercise the export surface end-to-end rather than a probe.
/// Timing is informational; cancellation scheduling is not deterministic.
#[test]
#[ignore = "export cancellation matrix: run explicitly with --ignored"]
fn scale_export_cancellation_latency() {
    let build_started = Instant::now();
    let (positions_graph, positions) = build_ring(false);
    let (attributes_graph, _) = build_ring(true);
    let build_elapsed = build_started.elapsed().as_secs_f64();

    let cases = [ExportCase::Positions, ExportCase::Attributes];
    let delays: [(&str, u64); 3] = [("delay_1ms", 1), ("delay_5ms", 5), ("delay_20ms", 20)];

    for case in cases {
        for &(delay_name, delay_ms) in &delays {
            let delay = Duration::from_millis(delay_ms);
            for _ in 0..WARMUP_RUNS {
                run_once(&positions_graph, &positions, &attributes_graph, case, delay);
            }

            let mut samples = Vec::with_capacity(MEASURED_RUNS);
            for repeat in 0..MEASURED_RUNS {
                let sample = run_once(&positions_graph, &positions, &attributes_graph, case, delay);
                samples.push(sample);
                eprintln!(
                    "scale_export_cancellation_latency: case={} nodes={} edges={} delay={} repeat={} warmup_runs={} measured_runs={} total_secs={:.9} cancel_latency_secs={:.9} error=Cancelled",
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
                "scale_export_cancellation_latency_summary: case={} nodes={} edges={} delay={} runs={} warmup_runs={} min_total_secs={:.9} max_total_secs={:.9} mean_total_secs={:.9} min_cancel_latency_secs={:.9} max_cancel_latency_secs={:.9} mean_cancel_latency_secs={:.9} range_cancel_latency_secs={:.9} build_elapsed_secs={:.9} correctness=passed cancelled=true",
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
