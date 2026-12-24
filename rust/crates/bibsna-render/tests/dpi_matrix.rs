use bibsna_model::{Graph, GraphBuilder, GraphEdge};
use bibsna_render::{render_png_with_dpi, PngOptions};
use std::time::Instant;

const NODE_COUNT: usize = 256;
const EDGE_COUNT: usize = 512;
const LOGICAL_WIDTH: u32 = 320;
const LOGICAL_HEIGHT: u32 = 240;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

#[derive(Clone, Copy)]
struct DpiCase {
    name: &'static str,
    dpi: f64,
    width: u32,
    height: u32,
    ppm: u32,
}

const CASES: [DpiCase; 2] = [
    DpiCase {
        name: "300dpi",
        dpi: 300.0,
        width: 1_000,
        height: 750,
        ppm: 11_811,
    },
    DpiCase {
        name: "600dpi",
        dpi: 600.0,
        width: 2_000,
        height: 1_500,
        ppm: 23_622,
    },
];

fn build_fixture() -> (Graph, Vec<(f64, f64)>) {
    let mut builder = GraphBuilder::new(false);
    let mut positions = Vec::with_capacity(NODE_COUNT);
    for index in 0..NODE_COUNT {
        let id = index.to_string();
        positions.push(((index % 16) as f64, (index / 16) as f64));
        builder.add_node(id.clone(), id);
    }
    for index in 0..EDGE_COUNT {
        let source = index % NODE_COUNT;
        let band = index / NODE_COUNT;
        let target = (source + 1 + band * 17) % NODE_COUNT;
        builder
            .add_edge(GraphEdge::new(source.to_string(), target.to_string(), 1.0))
            .expect("DPI fixture endpoints must exist");
    }
    let graph = builder.build();
    assert_eq!(graph.node_count(), NODE_COUNT);
    assert_eq!(graph.edge_count(), EDGE_COUNT);
    (graph, positions)
}

/// Return one PNG chunk's data while checking chunk boundaries.
fn chunk_data<'a>(bytes: &'a [u8], kind: &[u8; 4]) -> &'a [u8] {
    let mut offset = 8usize;
    while offset + 12 <= bytes.len() {
        let length = u32::from_be_bytes(
            bytes[offset..offset + 4]
                .try_into()
                .expect("PNG chunk length"),
        ) as usize;
        let data_start = offset + 8;
        let data_end = data_start
            .checked_add(length)
            .expect("PNG chunk length overflow");
        let next = data_end.checked_add(4).expect("PNG CRC overflow");
        assert!(next <= bytes.len(), "truncated PNG chunk");
        if &bytes[offset + 4..offset + 8] == kind {
            return &bytes[data_start..data_end];
        }
        offset = next;
    }
    panic!("missing PNG chunk {}", String::from_utf8_lossy(kind));
}

fn validate_png(bytes: &[u8], case: &DpiCase) {
    assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    let ihdr = chunk_data(bytes, b"IHDR");
    assert_eq!(ihdr.len(), 13);
    let width = u32::from_be_bytes(ihdr[0..4].try_into().expect("PNG width"));
    let height = u32::from_be_bytes(ihdr[4..8].try_into().expect("PNG height"));
    assert_eq!((width, height), (case.width, case.height));

    let phys = chunk_data(bytes, b"pHYs");
    assert_eq!(phys.len(), 9);
    let x_ppm = u32::from_be_bytes(phys[0..4].try_into().expect("pHYs x resolution"));
    let y_ppm = u32::from_be_bytes(phys[4..8].try_into().expect("pHYs y resolution"));
    assert_eq!((x_ppm, y_ppm), (case.ppm, case.ppm));
    assert_eq!(phys[8], 1, "pHYs must use pixels per metre");
}

fn render_case(
    graph: &Graph,
    positions: &[(f64, f64)],
    clusters: &[u32],
    weights: &[f64],
    options: &PngOptions,
    case: &DpiCase,
) -> (Vec<u8>, f64) {
    let started = Instant::now();
    let bytes = render_png_with_dpi(
        graph,
        positions,
        Some(clusters),
        Some(weights),
        options,
        case.dpi,
    )
    .expect("DPI render must succeed");
    let elapsed = started.elapsed().as_secs_f64();
    validate_png(&bytes, case);
    (bytes, elapsed)
}

/// Opt-in PNG DPI matrix for master §26. The fixture is intentionally small;
/// the measured operation includes rasterization and PNG encoding, while graph
/// construction is excluded from the timed region.
#[test]
#[ignore = "scale PNG DPI matrix: run explicitly with --ignored"]
fn scale_dpi_matrix() {
    let (graph, positions) = build_fixture();
    let clusters: Vec<u32> = (0..NODE_COUNT).map(|index| (index % 8) as u32).collect();
    let weights: Vec<f64> = (0..NODE_COUNT)
        .map(|index| 1.0 + (index % 5) as f64 * 0.25)
        .collect();
    let options = PngOptions {
        width: LOGICAL_WIDTH,
        height: LOGICAL_HEIGHT,
        background: [255, 255, 255],
    };

    for case in &CASES {
        let mut reference: Option<Vec<u8>> = None;
        for _ in 0..WARMUP_RUNS {
            let (bytes, _) = render_case(&graph, &positions, &clusters, &weights, &options, case);
            if let Some(expected) = &reference {
                assert_eq!(&bytes, expected, "warm-up determinism {}", case.name);
            } else {
                reference = Some(bytes);
            }
        }
        let reference = reference.expect("at least one warm-up run");

        let mut samples = Vec::with_capacity(MEASURED_RUNS);
        for repeat in 0..MEASURED_RUNS {
            let (bytes, elapsed) = render_case(
                &graph, &positions, &clusters, &weights, &options, case,
            );
            assert_eq!(&bytes, &reference, "measured determinism {}", case.name);
            samples.push(elapsed);
            eprintln!(
                "scale_dpi_matrix: case={} dpi={} nodes={} edges={} logical_width={} logical_height={} output_width={} output_height={} ppm={} repeat={} warmup_runs={} measured_runs={} bytes={} elapsed_secs={:.9} correctness=passed determinism=passed",
                case.name,
                case.dpi,
                graph.node_count(),
                graph.edge_count(),
                LOGICAL_WIDTH,
                LOGICAL_HEIGHT,
                case.width,
                case.height,
                case.ppm,
                repeat + 1,
                WARMUP_RUNS,
                MEASURED_RUNS,
                bytes.len(),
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
        eprintln!(
            "scale_dpi_matrix_summary: case={} dpi={} nodes={} edges={} logical_width={} logical_height={} output_width={} output_height={} ppm={} runs={} warmup_runs={} min_secs={:.9} max_secs={:.9} mean_secs={:.9} range_secs={:.9} deterministic=true correctness=passed",
            case.name,
            case.dpi,
            graph.node_count(),
            graph.edge_count(),
            LOGICAL_WIDTH,
            LOGICAL_HEIGHT,
            case.width,
            case.height,
            case.ppm,
            samples.len(),
            WARMUP_RUNS,
            min,
            max,
            mean,
            max - min,
        );
    }
}
