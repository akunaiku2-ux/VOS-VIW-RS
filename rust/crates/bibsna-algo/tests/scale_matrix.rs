use bibsna_algo::{force_atlas2, louvain, Communities, ForceAtlas2Params};
use bibsna_model::{AttrValue, CancellationToken, Graph, GraphBuilder, GraphEdge, Rng};
use std::collections::BTreeSet;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
enum DatasetKind {
    Ring,
    Random,
    Hub,
    Components,
    DirectedWeighted,
    Attributes,
}

struct Case {
    name: &'static str,
    kind: DatasetKind,
    nodes: usize,
    edges: usize,
    seed: u64,
    resolution: f64,
    attributes_per_node: usize,
    label_length: usize,
}

impl Case {
    fn directed(&self) -> bool {
        self.kind == DatasetKind::DirectedWeighted
    }
}

fn add_unique_edge(
    builder: &mut GraphBuilder,
    seen: &mut BTreeSet<(usize, usize)>,
    u: usize,
    v: usize,
    weight: f64,
    directed: bool,
) {
    if u == v {
        return;
    }
    let (source, target) = if directed || u < v { (u, v) } else { (v, u) };
    if !seen.insert((source, target)) {
        return;
    }
    builder
        .add_edge(GraphEdge::new(
            source.to_string(),
            target.to_string(),
            weight,
        ))
        .expect("benchmark endpoints must exist");
}

fn fill_random_edges(
    builder: &mut GraphBuilder,
    seen: &mut BTreeSet<(usize, usize)>,
    rng: &mut Rng,
    nodes: usize,
    target_edges: usize,
    directed: bool,
    weighted: bool,
) {
    let mut attempts = 0usize;
    while seen.len() < target_edges {
        attempts += 1;
        assert!(
            attempts <= target_edges * 100 + 1_000,
            "random graph generator could not reach its edge target"
        );
        let u = rng.next_usize(nodes);
        let v = rng.next_usize(nodes);
        let weight = if weighted {
            1.0 + (seen.len() % 17) as f64 * 0.25
        } else {
            1.0
        };
        add_unique_edge(builder, seen, u, v, weight, directed);
    }
}

fn apply_attributes(graph: &mut Graph, count: usize) {
    for (node_index, node) in graph.nodes.iter_mut().enumerate() {
        for attribute_index in 0..count {
            let value = match attribute_index % 3 {
                0 => AttrValue::Number((node_index + attribute_index) as f64),
                1 => AttrValue::Text(format!("value-{attribute_index}")),
                _ => AttrValue::Bool((node_index + attribute_index) % 2 == 0),
            };
            node.attributes
                .insert(format!("attr_{attribute_index}"), value);
        }
    }
}

fn build_graph(case: &Case) -> Graph {
    let directed = case.directed();
    let mut builder = GraphBuilder::new(directed);
    for i in 0..case.nodes {
        let id = i.to_string();
        let mut label = format!("n{i}-");
        while label.len() < case.label_length {
            label.push('x');
        }
        label.truncate(case.label_length);
        builder.add_node(id, label);
    }

    let mut seen = BTreeSet::new();
    let mut rng = Rng::new(case.seed);
    match case.kind {
        DatasetKind::Ring => {
            for i in 0..case.edges {
                add_unique_edge(
                    &mut builder,
                    &mut seen,
                    i % case.nodes,
                    (i + 1) % case.nodes,
                    1.0,
                    directed,
                );
            }
        }
        DatasetKind::Random | DatasetKind::Attributes => {
            fill_random_edges(
                &mut builder,
                &mut seen,
                &mut rng,
                case.nodes,
                case.edges,
                directed,
                false,
            );
        }
        DatasetKind::Hub => {
            for i in 0..case.edges {
                let u = i % case.nodes;
                let v = if i % 4 == 0 {
                    0
                } else {
                    (i * 37 + 11) % case.nodes
                };
                add_unique_edge(&mut builder, &mut seen, u, v, 1.0, directed);
            }
            fill_random_edges(
                &mut builder,
                &mut seen,
                &mut rng,
                case.nodes,
                case.edges,
                directed,
                false,
            );
        }
        DatasetKind::Components => {
            let component_count = 4usize;
            let per_component = case.nodes / component_count;
            for component in 0..component_count {
                for i in 0..per_component {
                    let u = component * per_component + i;
                    let v = component * per_component + (i + 1) % per_component;
                    add_unique_edge(&mut builder, &mut seen, u, v, 1.0, directed);
                }
            }
            fill_random_edges(
                &mut builder,
                &mut seen,
                &mut rng,
                case.nodes,
                case.edges,
                directed,
                false,
            );
        }
        DatasetKind::DirectedWeighted => {
            for i in 0..case.edges {
                let u = i % case.nodes;
                let v = (i * 37 + 11) % case.nodes;
                let weight = 1.0 + (i % 17) as f64 * 0.25;
                add_unique_edge(&mut builder, &mut seen, u, v, weight, directed);
            }
            fill_random_edges(
                &mut builder,
                &mut seen,
                &mut rng,
                case.nodes,
                case.edges,
                directed,
                true,
            );
        }
    }
    assert_eq!(seen.len(), case.edges, "dataset edge target");

    let mut graph = builder.build();
    apply_attributes(&mut graph, case.attributes_per_node);
    graph
}

fn assert_correctness(graph: &Graph, communities: &Communities) {
    assert_eq!(communities.assignment.len(), graph.node_count());
    assert!(communities.count > 0);
    assert!(communities
        .assignment
        .iter()
        .all(|&label| (label as usize) < communities.count));
    assert!(communities.modularity.is_finite());
    assert!(communities.iterations > 0);
}

/// Opt-in scale matrix for master §26. Graph construction and warm-up are
/// reported separately from the measured Louvain wall-clock samples.
#[test]
#[ignore = "scale benchmark matrix: run explicitly with --ignored"]
fn scale_louvain_matrix() {
    const WARMUP_RUNS: usize = 1;
    const MEASURED_RUNS: usize = 3;
    let cases = [
        Case {
            name: "ring",
            kind: DatasetKind::Ring,
            nodes: 1_000,
            edges: 1_000,
            seed: 42,
            resolution: 1.0,
            attributes_per_node: 0,
            label_length: 16,
        },
        Case {
            name: "random_sparse",
            kind: DatasetKind::Random,
            nodes: 2_000,
            edges: 4_000,
            seed: 43,
            resolution: 1.0,
            attributes_per_node: 0,
            label_length: 16,
        },
        Case {
            name: "hub",
            kind: DatasetKind::Hub,
            nodes: 3_000,
            edges: 9_000,
            seed: 44,
            resolution: 1.0,
            attributes_per_node: 0,
            label_length: 16,
        },
        Case {
            name: "components",
            kind: DatasetKind::Components,
            nodes: 2_000,
            edges: 2_000,
            seed: 45,
            resolution: 1.0,
            attributes_per_node: 0,
            label_length: 16,
        },
        Case {
            name: "directed_weighted",
            kind: DatasetKind::DirectedWeighted,
            nodes: 2_500,
            edges: 5_000,
            seed: 46,
            resolution: 0.8,
            attributes_per_node: 0,
            label_length: 16,
        },
        Case {
            name: "attributes_long_labels",
            kind: DatasetKind::Attributes,
            nodes: 4_000,
            edges: 8_000,
            seed: 47,
            resolution: 1.2,
            attributes_per_node: 3,
            label_length: 96,
        },
    ];

    for case in &cases {
        let build_started = Instant::now();
        let graph = build_graph(case);
        let build_elapsed = build_started.elapsed().as_secs_f64();
        assert_eq!(graph.node_count(), case.nodes);
        assert_eq!(graph.edge_count(), case.edges);
        assert_eq!(graph.directed, case.directed());

        let token = CancellationToken::new();
        for _ in 0..WARMUP_RUNS {
            let communities =
                louvain(&graph, case.resolution, case.seed, &token).expect("warm-up Louvain run");
            assert_correctness(&graph, &communities);
        }

        let mut first_assignment: Option<Vec<u32>> = None;
        let mut first_modularity: Option<f64> = None;
        let mut first_result: Option<(usize, f64, usize)> = None;
        let mut samples = Vec::with_capacity(MEASURED_RUNS);
        for repeat in 0..MEASURED_RUNS {
            let started = Instant::now();
            let communities =
                louvain(&graph, case.resolution, case.seed, &token).expect("measured Louvain run");
            let elapsed = started.elapsed().as_secs_f64();
            assert_correctness(&graph, &communities);
            if let Some(expected) = &first_assignment {
                assert_eq!(&communities.assignment, expected);
            } else {
                first_assignment = Some(communities.assignment.clone());
                first_modularity = Some(communities.modularity);
                first_result = Some((
                    communities.count,
                    communities.modularity,
                    communities.iterations,
                ));
            }
            if let Some(expected) = first_modularity {
                assert!((expected - communities.modularity).abs() < 1e-12);
            }
            samples.push(elapsed);
            let nodes_per_second = case.nodes as f64 / elapsed.max(f64::MIN_POSITIVE);
            eprintln!(
                "scale_louvain_matrix: dataset={} nodes={} edges={} directed={} attributes_per_node={} label_length={} seed={} resolution={} repeat={} warmup_runs={} measured_runs={} communities={} modularity={:.9} iterations={} elapsed_secs={:.9} nodes_per_sec={:.3}",
                case.name,
                graph.node_count(),
                graph.edge_count(),
                graph.directed,
                case.attributes_per_node,
                case.label_length,
                case.seed,
                case.resolution,
                repeat + 1,
                WARMUP_RUNS,
                MEASURED_RUNS,
                communities.count,
                communities.modularity,
                communities.iterations,
                elapsed,
                nodes_per_second,
            );
        }

        let (community_count, modularity_value, iterations) =
            first_result.expect("at least one measured run");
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
        let slow_fast_ratio = if min > 0.0 { max / min } else { f64::INFINITY };
        eprintln!(
            "scale_louvain_matrix_summary: dataset={} nodes={} edges={} directed={} attributes_per_node={} label_length={} seed={} resolution={} communities={} modularity={:.9} iterations={} runs={} warmup_runs={} min_secs={:.9} max_secs={:.9} mean_secs={:.9} range_secs={:.9} slow_fast_ratio={:.6} deterministic=true correctness=passed build_elapsed_secs={:.9}",
            case.name,
            graph.node_count(),
            graph.edge_count(),
            graph.directed,
            case.attributes_per_node,
            case.label_length,
            case.seed,
            case.resolution,
            community_count,
            modularity_value,
            iterations,
            samples.len(),
            WARMUP_RUNS,
            min,
            max,
            mean,
            range,
            slow_fast_ratio,
            build_elapsed,
        );
    }
}

fn assert_fa2_layout(layout: &bibsna_algo::Layout, node_count: usize) {
    assert_eq!(layout.positions.len(), node_count);
    assert!(layout.iterations_run > 0);
    assert!(layout.energy.is_finite());
    assert!(layout
        .positions
        .iter()
        .all(|position| position.0.is_finite() && position.1.is_finite()));
}

/// Opt-in ForceAtlas2 Barnes–Hut scale matrix. Graph construction and warm-up
/// are separate from measured wall-clock samples. The same seed and parameters
/// must produce identical positions on every measured run.
#[test]
#[ignore = "scale ForceAtlas2 Barnes-Hut matrix: run explicitly with --ignored"]
fn scale_force_atlas2_barnes_hut() {
    const WARMUP_RUNS: usize = 1;
    const MEASURED_RUNS: usize = 3;
    const MAX_ITERATIONS: usize = 10;
    const THETA: f64 = 1.2;

    let cases = [
        Case {
            name: "ring_10k",
            kind: DatasetKind::Ring,
            nodes: 10_000,
            edges: 10_000,
            seed: 101,
            resolution: 1.0,
            attributes_per_node: 0,
            label_length: 16,
        },
        Case {
            name: "random_sparse_20k",
            kind: DatasetKind::Random,
            nodes: 20_000,
            edges: 40_000,
            seed: 102,
            resolution: 1.0,
            attributes_per_node: 0,
            label_length: 16,
        },
        Case {
            name: "components_50k",
            kind: DatasetKind::Components,
            nodes: 50_000,
            edges: 50_000,
            seed: 103,
            resolution: 1.0,
            attributes_per_node: 0,
            label_length: 16,
        },
    ];

    for case in &cases {
        let build_started = Instant::now();
        let graph = build_graph(case);
        let build_elapsed = build_started.elapsed().as_secs_f64();
        assert_eq!(graph.node_count(), case.nodes);
        assert_eq!(graph.edge_count(), case.edges);

        let params = ForceAtlas2Params {
            seed: case.seed,
            max_iterations: MAX_ITERATIONS,
            theta: THETA,
            ..Default::default()
        };
        let token = CancellationToken::new();
        let mut expected = None;
        for _ in 0..WARMUP_RUNS {
            let layout = force_atlas2(&graph, &params, &token, &None)
                .expect("warm-up ForceAtlas2 Barnes-Hut run");
            assert_fa2_layout(&layout, graph.node_count());
            expected = Some(layout);
        }
        let expected = expected.expect("at least one warm-up ForceAtlas2 Barnes-Hut run");
        assert_fa2_layout(&expected, graph.node_count());
        let iterations = expected.iterations_run;

        let mut samples = Vec::with_capacity(MEASURED_RUNS);
        for repeat in 0..MEASURED_RUNS {
            let started = Instant::now();
            let layout = force_atlas2(&graph, &params, &token, &None)
                .expect("measured ForceAtlas2 Barnes-Hut run");
            let elapsed = started.elapsed().as_secs_f64();
            assert_fa2_layout(&layout, graph.node_count());
            assert_eq!(layout.iterations_run, iterations);
            assert_eq!(
                layout.positions, expected.positions,
                "Barnes-Hut positions must be deterministic"
            );
            samples.push(elapsed);
            eprintln!(
                "scale_force_atlas2_barnes_hut: case={} nodes={} edges={} theta={} max_iterations={} repeat={} warmup_runs={} measured_runs={} elapsed_secs={:.9} iterations={} energy={:.9} deterministic=true correctness=passed",
                case.name,
                graph.node_count(),
                graph.edge_count(),
                THETA,
                MAX_ITERATIONS,
                repeat + 1,
                WARMUP_RUNS,
                MEASURED_RUNS,
                elapsed,
                layout.iterations_run,
                layout.energy,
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
            "scale_force_atlas2_barnes_hut_summary: case={} nodes={} edges={} theta={} max_iterations={} runs={} warmup_runs={} min_secs={:.9} max_secs={:.9} mean_secs={:.9} range_secs={:.9} mean_nodes_per_sec={:.3} mean_node_iterations_per_sec={:.3} deterministic=true correctness=passed build_elapsed_secs={:.9}",
            case.name,
            graph.node_count(),
            graph.edge_count(),
            THETA,
            MAX_ITERATIONS,
            samples.len(),
            WARMUP_RUNS,
            min,
            max,
            mean,
            max - min,
            graph.node_count() as f64 / mean,
            graph.node_count() as f64 * iterations as f64 / mean,
            build_elapsed,
        );
    }
}
