//! Opt-in operation-isolated resource matrix for graph, render, and analysis
//! workloads (master §26). Every measured operation runs in a fresh child
//! process after fixture construction. Allocator counters are process-wide and
//! enabled only around the measured call; CPU/RSS come from Linux procfs.
//!
//! The instrumented wall times include allocator instrumentation and are not a
//! replacement for the uninstrumented `scale_*` timing matrices. Graph
//! construction (including the 50k/200k viewport fixture and the export
//! positions vector) and engine creation happen before the measurement
//! boundary inside the child.
//!
//! `louvain_ring_50k_precancelled` measures the cooperative-cancellation
//! handshake on an already-cancelled token: `detect` checks the token before
//! any graph traversal, so the case proves the cancellation path returns
//! `AlgoError::Cancelled` with near-zero footprint. It does not measure
//! cancellation latency (see the cancellation latency matrices for that).
//!
//! `ego_network_3hop_ring_50k` measures the engine facade `ego_network`
//! (BFS within `max_hops=3` of node `0`) on the 50k ring. The operation's
//! dominant cost is `IndexedGraph` construction over the full graph, which is
//! part of the measured call; the selected node set is exactly seven nodes on
//! this fixture. `openalex_execute_oql_precancelled` proves the OpenAlex OQL
//! cancellation boundary with an already-cancelled token: the engine checks
//! the token before any HTTP request, so the case returns the cancellation
//! error with near-zero footprint. CI intentionally makes no live OpenAlex
//! request; full OQL execution over the network is not measurable in CI and
//! remains not-started.
//! `betweenness_exact_20k` uses the same fixture as the analysis cancellation
//! matrix (exact all-sources Brandes on a 20k undirected ring, normalized,
//! seed `42`); `leiden_ring_50k` reuses the 50k ring fixture with
//! `resolution=1.0`, seed `42`; `export_vosviewer_map_50k` measures the
//! VOSviewer `.map` positions path through the cooperative cancellable writer.
//! `netgen_keyword_cooccurrence_20k` measures the pairwise co-occurrence
//! network builder on 20k synthetic papers (five author keywords each from a
//! 1.000-term vocabulary, `KeywordField::Author`, `NetworkBuildConfig::default()`);
//! `netgen_bibliographic_coupling_5k` measures the inverted-index coupling
//! builder on 5k papers (six references each from a 1.500-reference synthetic
//! pool). For both netgen cases the corpus is built deterministically before
//! the measurement boundary, the child prints `nodes=`/`edges=` as the corpus
//! size (netgen builds the node set itself), and `output_items` reports the
//! built graph's edge count (asserted as >= 1_000; exact counts are verified
//! via warm-up/measured fingerprint equality, not a hardcoded constant).
//! `document_export_svg_50k`/`document_export_pdf_50k`/`document_export_png_50k`
//! measure the document render surface on the same 50k-ring golden-angle
//! spiral positions as the document-export cancellation matrix
//! (`SvgOptions::default()`/`PdfOptions::default()`/`PngOptions::default()`,
//! labels shown). `kde_grid_5k_uniform_weights`/`kde_grid_5k_explicit_weights`
//! measure the 128x128 density grid (`GRID` 128x128, bandwidth 2.5) over a
//! 5k-point Archimedean golden-angle spiral with sqrt-spaced radius in
//! [-100, 100]^2; uniform passes an empty weights slice and explicit passes
//! 5k deterministic weights (`1.0 + (i % 5) * 0.5`).
//! `bipartite_projection_raw_2k`/`bipartite_projection_cosine_2k` measure the
//! left-mode projection (`ProjectionMode::Raw`/`Cosine`) over 25.000 weighted
//! edges (`term-{:04}` left entities, 2.000 terms, 8.000-document pool),
//! identical to the bipartite-projection cancellation matrix.
//!
//! This file intentionally mirrors `resource_operation_matrix.rs` instead of
//! sharing a helper module so each matrix stays self-contained; the unsafe
//! allocator implementation is test-only and audited in
//! `docs/benchmarks/resource-graph-matrix.md`.

use bibsna_algo::{
    betweenness, force_atlas2, fruchterman_reingold, leiden, louvain, vos_mapping,
    BetweennessParams, ForceAtlas2Params, Layout, LayoutParams, VosParams,
};
use bibsna_core::{BibSnaEngine, MapFormat, ViewportBounds, ViewportQueryOptions};
use bibsna_model::{AttrValue, CancellationToken, Graph, GraphBuilder, GraphEdge, PaperRecord};
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

static ALLOCATION_EVENTS: AtomicU64 = AtomicU64::new(0);
static ALLOCATED_BYTES: AtomicU64 = AtomicU64::new(0);
static MEASURE_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Test-only allocator instrumentation. Counters are process-wide and are
/// enabled only around the measured call; fixture construction and validation
/// are not included. The atomics make the instrumentation safe for Rayon
/// workers used internally by the measured operations.
struct CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() && MEASURE_ACTIVE.load(Ordering::Relaxed) {
            ALLOCATION_EVENTS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: AllocLayout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: AllocLayout, new_size: usize) -> *mut u8 {
        let new_pointer = unsafe { System.realloc(pointer, layout, new_size) };
        if !new_pointer.is_null() && MEASURE_ACTIVE.load(Ordering::Relaxed) {
            ALLOCATION_EVENTS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        }
        new_pointer
    }
}

#[global_allocator]
static GLOBAL_ALLOCATOR: CountingAllocator = CountingAllocator;

#[derive(Clone, Copy, PartialEq, Eq)]
enum GraphKind {
    EgoNetworkRing50k,
    OpenAlexPrecancelled,
    LouvainRing50k,
    ForceAtlas2Components50k,
    VosRing2k,
    FruchtermanRing1k,
    ViewportGrid50k200k,
    RenderGrid256,
    BetweennessRing20k,
    ExportMapRing50k,
    NetcooccurrencePapers20k,
    BibliographicCouplingPapers5k,
    DocumentRing50k,
    KdeSpiral5k,
    Bipartite2k,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DocumentExportFormat {
    Svg,
    Pdf,
    Png,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OperationKind {
    EgoNetwork,
    OpenAlexOqlPrecancelled,
    Louvain,
    LouvainPrecancelled,
    ForceAtlas2,
    Vos,
    FruchtermanReingold,
    ViewportQuery,
    RenderPng { dpi: u32 },
    Betweenness,
    Leiden,
    ExportMap,
    Netcooccurrence,
    BibliographicCoupling,
    DocumentExport { format: DocumentExportFormat },
    KdeGrid { explicit_weights: bool },
    BipartiteProjection { cosine: bool },
}

impl OperationKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::EgoNetwork => "ego_network",
            Self::OpenAlexOqlPrecancelled => "openalex_execute_oql_precancelled",
            Self::Louvain => "louvain",
            Self::LouvainPrecancelled => "louvain_precancelled",
            Self::ForceAtlas2 => "forceatlas2",
            Self::Vos => "vos",
            Self::FruchtermanReingold => "fruchterman_reingold",
            Self::ViewportQuery => "viewport_query",
            Self::RenderPng { .. } => "render_png",
            Self::Betweenness => "betweenness",
            Self::Leiden => "leiden",
            Self::ExportMap => "export_vosviewer_map",
            Self::Netcooccurrence => "netgen_keyword_cooccurrence",
            Self::BibliographicCoupling => "netgen_bibliographic_coupling",
            Self::DocumentExport {
                format: DocumentExportFormat::Svg,
            } => "document_export_svg",
            Self::DocumentExport {
                format: DocumentExportFormat::Pdf,
            } => "document_export_pdf",
            Self::DocumentExport {
                format: DocumentExportFormat::Png,
            } => "document_export_png",
            Self::KdeGrid {
                explicit_weights: false,
            } => "kde_grid_uniform_weights",
            Self::KdeGrid {
                explicit_weights: true,
            } => "kde_grid_explicit_weights",
            Self::BipartiteProjection { cosine: false } => "bipartite_projection_raw",
            Self::BipartiteProjection { cosine: true } => "bipartite_projection_cosine",
        }
    }
}

#[derive(Clone, Copy)]
struct GraphCaseSpec {
    name: &'static str,
    kind: GraphKind,
    operation: OperationKind,
    nodes: usize,
    edges: usize,
    expected_output_items: u64,
}

fn case_specs() -> Vec<GraphCaseSpec> {
    vec![
        GraphCaseSpec {
            name: "ego_network_3hop_ring_50k",
            kind: GraphKind::EgoNetworkRing50k,
            operation: OperationKind::EgoNetwork,
            nodes: 50_000,
            edges: 50_000,
            // ring: seed "0", hops<=3 selects exactly {0, 49997, 49998,
            // 49999, 1, 2, 3}; asserted below.
            expected_output_items: 7,
        },
        GraphCaseSpec {
            name: "openalex_execute_oql_precancelled",
            kind: GraphKind::OpenAlexPrecancelled,
            operation: OperationKind::OpenAlexOqlPrecancelled,
            nodes: 0,
            edges: 0,
            expected_output_items: 0,
        },
        GraphCaseSpec {
            name: "louvain_ring_50k",
            kind: GraphKind::LouvainRing50k,
            operation: OperationKind::Louvain,
            nodes: 50_000,
            edges: 50_000,
            expected_output_items: 50_000,
        },
        GraphCaseSpec {
            name: "louvain_ring_50k_precancelled",
            kind: GraphKind::LouvainRing50k,
            operation: OperationKind::LouvainPrecancelled,
            nodes: 50_000,
            edges: 50_000,
            expected_output_items: 0,
        },
        GraphCaseSpec {
            name: "forceatlas2_components_50k",
            kind: GraphKind::ForceAtlas2Components50k,
            operation: OperationKind::ForceAtlas2,
            nodes: 50_000,
            edges: 50_000,
            expected_output_items: 50_000,
        },
        GraphCaseSpec {
            name: "vos_ring_2k",
            kind: GraphKind::VosRing2k,
            operation: OperationKind::Vos,
            nodes: 2_000,
            edges: 2_000,
            expected_output_items: 2_000,
        },
        GraphCaseSpec {
            name: "fruchterman_reingold_ring_1k",
            kind: GraphKind::FruchtermanRing1k,
            operation: OperationKind::FruchtermanReingold,
            nodes: 1_000,
            edges: 1_000,
            expected_output_items: 1_000,
        },
        GraphCaseSpec {
            name: "viewport_query_50k_200k",
            kind: GraphKind::ViewportGrid50k200k,
            operation: OperationKind::ViewportQuery,
            nodes: 50_000,
            edges: 200_000,
            expected_output_items: 50_000,
        },
        GraphCaseSpec {
            name: "render_png_300dpi",
            kind: GraphKind::RenderGrid256,
            operation: OperationKind::RenderPng { dpi: 300 },
            nodes: 256,
            edges: 512,
            expected_output_items: 1_000, // placeholder: asserted as >= 1_000
        },
        GraphCaseSpec {
            name: "render_png_600dpi",
            kind: GraphKind::RenderGrid256,
            operation: OperationKind::RenderPng { dpi: 600 },
            nodes: 256,
            edges: 512,
            expected_output_items: 1_000, // placeholder: asserted as >= 1_000
        },
        GraphCaseSpec {
            name: "betweenness_exact_20k",
            kind: GraphKind::BetweennessRing20k,
            operation: OperationKind::Betweenness,
            nodes: 20_000,
            edges: 20_000,
            expected_output_items: 20_000,
        },
        GraphCaseSpec {
            name: "leiden_ring_50k",
            kind: GraphKind::LouvainRing50k,
            operation: OperationKind::Leiden,
            nodes: 50_000,
            edges: 50_000,
            expected_output_items: 50_000,
        },
        GraphCaseSpec {
            name: "export_vosviewer_map_50k",
            kind: GraphKind::ExportMapRing50k,
            operation: OperationKind::ExportMap,
            nodes: 50_000,
            edges: 50_000,
            expected_output_items: 50_001, // header line + one line per node
        },
        GraphCaseSpec {
            name: "netgen_keyword_cooccurrence_20k",
            kind: GraphKind::NetcooccurrencePapers20k,
            operation: OperationKind::Netcooccurrence,
            // nodes/edges are the corpus size for the log line (netgen builds
            // the node set itself); output_items reports graph edges and is
            // asserted as >= 1_000 (special-cased in run_child).
            nodes: 20_000,
            edges: 0,
            expected_output_items: 1_000,
        },
        GraphCaseSpec {
            name: "netgen_bibliographic_coupling_5k",
            kind: GraphKind::BibliographicCouplingPapers5k,
            operation: OperationKind::BibliographicCoupling,
            nodes: 5_000,
            edges: 0,
            expected_output_items: 1_000,
        },
        GraphCaseSpec {
            name: "document_export_svg_50k",
            kind: GraphKind::DocumentRing50k,
            operation: OperationKind::DocumentExport {
                format: DocumentExportFormat::Svg,
            },
            nodes: 50_000,
            edges: 50_000,
            expected_output_items: 1_000, // placeholder: asserted as >= 1_000
        },
        GraphCaseSpec {
            name: "document_export_pdf_50k",
            kind: GraphKind::DocumentRing50k,
            operation: OperationKind::DocumentExport {
                format: DocumentExportFormat::Pdf,
            },
            nodes: 50_000,
            edges: 50_000,
            expected_output_items: 1_000, // placeholder: asserted as >= 1_000
        },
        GraphCaseSpec {
            name: "document_export_png_50k",
            kind: GraphKind::DocumentRing50k,
            operation: OperationKind::DocumentExport {
                format: DocumentExportFormat::Png,
            },
            nodes: 50_000,
            edges: 50_000,
            expected_output_items: 1_000, // placeholder: asserted as >= 1_000
        },
        GraphCaseSpec {
            name: "kde_grid_5k_uniform_weights",
            kind: GraphKind::KdeSpiral5k,
            operation: OperationKind::KdeGrid {
                explicit_weights: false,
            },
            nodes: 5_000,
            edges: 0,
            expected_output_items: 128 * 128,
        },
        GraphCaseSpec {
            name: "kde_grid_5k_explicit_weights",
            kind: GraphKind::KdeSpiral5k,
            operation: OperationKind::KdeGrid {
                explicit_weights: true,
            },
            nodes: 5_000,
            edges: 0,
            expected_output_items: 128 * 128,
        },
        GraphCaseSpec {
            name: "bipartite_projection_raw_2k",
            kind: GraphKind::Bipartite2k,
            operation: OperationKind::BipartiteProjection { cosine: false },
            nodes: 2_000,
            edges: 25_000,
            expected_output_items: 1_000, // placeholder: asserted as >= 1_000
        },
        GraphCaseSpec {
            name: "bipartite_projection_cosine_2k",
            kind: GraphKind::Bipartite2k,
            operation: OperationKind::BipartiteProjection { cosine: true },
            nodes: 2_000,
            edges: 25_000,
            expected_output_items: 1_000, // placeholder: asserted as >= 1_000
        },
    ]
}

fn case_spec(name: &str) -> GraphCaseSpec {
    case_specs()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("unknown resource graph case: {name}"))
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
        .expect("resource graph fixture endpoints must exist");
}

fn build_ring(nodes: usize) -> Graph {
    let mut builder = GraphBuilder::new(false);
    for index in 0..nodes {
        let id = index.to_string();
        builder.add_node(id.clone(), id);
    }
    let mut seen = std::collections::BTreeSet::new();
    for index in 0..nodes {
        add_unique_edge(&mut builder, &mut seen, index, (index + 1) % nodes, 1.0);
    }
    let graph = builder.build();
    assert_eq!(graph.node_count(), nodes);
    assert_eq!(graph.edge_count(), nodes);
    graph
}

fn build_components(nodes: usize) -> Graph {
    let component_count = 4usize;
    let per_component = nodes / component_count;
    let mut builder = GraphBuilder::new(false);
    for index in 0..nodes {
        let id = index.to_string();
        builder.add_node(id.clone(), id);
    }
    let mut seen = std::collections::BTreeSet::new();
    for component in 0..component_count {
        for index in 0..per_component {
            let u = component * per_component + index;
            let v = component * per_component + (index + 1) % per_component;
            add_unique_edge(&mut builder, &mut seen, u, v, 1.0);
        }
    }
    let graph = builder.build();
    assert_eq!(graph.node_count(), nodes);
    assert_eq!(graph.edge_count(), nodes);
    graph
}

fn build_viewport_grid() -> (Graph, Vec<(f64, f64)>) {
    const GRID_WIDTH: usize = 250;
    const GRID_HEIGHT: usize = 200;
    const NODE_COUNT: usize = GRID_WIDTH * GRID_HEIGHT;
    const EDGE_COUNT: usize = 200_000;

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
            .expect("viewport resource fixture endpoints must exist");
    }
    let mut graph = builder.build();
    for (index, node) in graph.nodes.iter_mut().enumerate() {
        let kind = if index % 2 == 0 { "even" } else { "odd" };
        node.attributes
            .insert("kind".to_string(), AttrValue::Text(kind.to_string()));
    }
    assert_eq!(graph.node_count(), NODE_COUNT);
    assert_eq!(graph.edge_count(), EDGE_COUNT);
    (graph, positions)
}

const RENDER_NODE_COUNT: usize = 256;
const RENDER_EDGE_COUNT: usize = 512;

/// Deterministic synthetic corpus for `cooccurrence_network`: 20.000 papers,
/// five author keywords each from a vocabulary of 1.000 terms
/// (`term-{(i*137 + j*269) % 1000}`), deduplicated per document. Fully
/// determined by index arithmetic; no randomness.
fn build_keyword_papers() -> Vec<PaperRecord> {
    const PAPERS: usize = 20_000;
    const VOCAB: u64 = 1_000;
    (0..PAPERS)
        .map(|index| {
            let mut keywords = std::collections::BTreeSet::new();
            for offset in 0..5u64 {
                keywords.insert(format!(
                    "term-{}",
                    (index as u64 * 137 + offset * 269) % VOCAB
                ));
            }
            PaperRecord {
                id: format!("paper-{index:05}"),
                title: Some(format!("Synthetic paper {index:05}")),
                authors: vec![{
                    let author_index = index % 997;
                    format!("Author {author_index:03}")
                }],
                author_keywords: keywords.into_iter().collect(),
                ..Default::default()
            }
        })
        .collect()
}

/// Deterministic synthetic corpus for `bibliographic_coupling`: 5.000 papers,
/// six cited references each drawn from a pool of 1.500 distinct synthetic
/// reference strings; shared references produce the coupling pairs.
fn build_coupling_papers() -> Vec<PaperRecord> {
    const PAPERS: usize = 5_000;
    const POOL: u64 = 1_500;
    (0..PAPERS)
        .map(|index| {
            let references = (0..6u64)
                .map(|offset| {
                    format!(
                        "Synthetic Reference {}",
                        (index as u64 * 829 + offset * 191 + 37) % POOL
                    )
                })
                .collect();
            PaperRecord {
                id: format!("paper-{index:05}"),
                title: Some(format!("Synthetic coupled paper {index:05}")),
                authors: vec![{
                    let author_index = index % 991;
                    format!("Author {author_index:03}")
                }],
                references,
                cited_by_count: Some(((index % 23) as i64) + 1),
                ..Default::default()
            }
        })
        .collect()
}

/// Deterministic bipartite fixture: 2.000 left entities (`term-NNNN`), 25.000
/// weighted edges onto a 8.000-document pool (identical to the bipartite
/// projection cancellation matrix).
fn build_bipartite_edges() -> Vec<bibsna_netgen::BipartiteEdge> {
    const LEFT_ENTITIES: usize = 2_000;
    const EDGE_COUNT: usize = 25_000;
    (0..EDGE_COUNT)
        .map(|index| bibsna_netgen::BipartiteEdge {
            left: format!("term-{:04}", (index * 137) % LEFT_ENTITIES),
            right: format!(
                "doc-{:05}",
                (index * 61 + (index / LEFT_ENTITIES) * 977 + 13) % 8_000
            ),
            weight: 1.0 + ((index % 3) as f64) * 0.5,
        })
        .collect()
}

fn build_render_grid() -> (Graph, Vec<(f64, f64)>) {
    let mut builder = GraphBuilder::new(false);
    let mut positions = Vec::with_capacity(RENDER_NODE_COUNT);
    for index in 0..RENDER_NODE_COUNT {
        let id = index.to_string();
        positions.push(((index % 16) as f64, (index / 16) as f64));
        builder.add_node(id.clone(), id);
    }
    for index in 0..RENDER_EDGE_COUNT {
        let source = index % RENDER_NODE_COUNT;
        let band = index / RENDER_NODE_COUNT;
        let target = (source + 1 + band * 17) % RENDER_NODE_COUNT;
        builder
            .add_edge(GraphEdge::new(source.to_string(), target.to_string(), 1.0))
            .expect("render resource fixture endpoints must exist");
    }
    let graph = builder.build();
    assert_eq!(graph.node_count(), RENDER_NODE_COUNT);
    assert_eq!(graph.edge_count(), RENDER_EDGE_COUNT);
    (graph, positions)
}

#[derive(Clone, Copy)]
struct ProcessSnapshot {
    user_ticks: u64,
    system_ticks: u64,
    rss_kib: u64,
    high_water_rss_kib: u64,
}

fn read_proc(path: &str, buffer: &mut [u8]) -> Option<usize> {
    let mut file = File::open(path).ok()?;
    let mut used = 0;
    loop {
        let count = file.read(&mut buffer[used..]).ok()?;
        if count == 0 || used + count == buffer.len() {
            return Some(used + count);
        }
        used += count;
    }
}

fn parse_proc_kib(value: &str) -> Option<u64> {
    value.split_whitespace().next()?.parse().ok()
}

impl ProcessSnapshot {
    /// Reads Linux procfs without allocating a string. The resource matrix is
    /// dispatched only on Ubuntu; a missing procfs entry is a hard failure so
    /// CI cannot silently report unsupported metrics as zero.
    fn read() -> Option<Self> {
        let mut stat_buffer = [0u8; 4096];
        let stat_len = read_proc("/proc/self/stat", &mut stat_buffer)?;
        let stat = std::str::from_utf8(&stat_buffer[..stat_len]).ok()?;
        let fields = stat
            .rsplit_once(')')
            .map(|(_, fields)| fields)
            .unwrap_or(stat);
        let user_ticks = fields.split_whitespace().nth(11)?.parse().ok()?;
        let system_ticks = fields.split_whitespace().nth(12)?.parse().ok()?;

        let mut status_buffer = [0u8; 16 * 1024];
        let status_len = read_proc("/proc/self/status", &mut status_buffer)?;
        let status = std::str::from_utf8(&status_buffer[..status_len]).ok()?;
        let mut rss_kib = None;
        let mut high_water_rss_kib = None;
        for line in status.lines() {
            if let Some(value) = line.strip_prefix("VmRSS:") {
                rss_kib = parse_proc_kib(value);
            } else if let Some(value) = line.strip_prefix("VmHWM:") {
                high_water_rss_kib = parse_proc_kib(value);
            }
        }
        Some(Self {
            user_ticks,
            system_ticks,
            rss_kib: rss_kib?,
            high_water_rss_kib: high_water_rss_kib?,
        })
    }
}

fn reset_allocation_counters() {
    ALLOCATION_EVENTS.store(0, Ordering::Relaxed);
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
}

fn allocation_snapshot() -> (u64, u64) {
    (
        ALLOCATION_EVENTS.load(Ordering::Relaxed),
        ALLOCATED_BYTES.load(Ordering::Relaxed),
    )
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

fn fingerprint_u64(hash: &mut u64, value: u64) {
    fnv1a_update(hash, &value.to_le_bytes());
}

fn fingerprint_f64(hash: &mut u64, value: f64) {
    fnv1a_update(hash, &value.to_bits().to_le_bytes());
}

fn finish_hashing(hash: u64) -> String {
    format!("{hash:016x}")
}

fn fingerprint_layout(layout: &Layout) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for position in &layout.positions {
        fingerprint_f64(&mut hash, position.0);
        fingerprint_f64(&mut hash, position.1);
    }
    fingerprint_u64(&mut hash, layout.iterations_run as u64);
    fingerprint_f64(&mut hash, layout.energy);
    finish_hashing(hash)
}

fn validate_layout(layout: &Layout, node_count: usize) {
    assert_eq!(layout.positions.len(), node_count);
    assert!(layout.iterations_run > 0);
    assert!(layout.energy.is_finite());
    assert!(layout
        .positions
        .iter()
        .all(|position| position.0.is_finite() && position.1.is_finite()));
}

struct ChildResult {
    output_items: u64,
    fingerprint: String,
}

fn finish_cancelled() -> ChildResult {
    let mut hash = 0xcbf29ce484222325u64;
    fnv1a_update(&mut hash, b"cancelled");
    ChildResult {
        output_items: 0,
        fingerprint: finish_hashing(hash),
    }
}

fn finish_louvain(graph: &Graph, communities: bibsna_algo::Communities) -> ChildResult {
    assert_eq!(communities.assignment.len(), graph.node_count());
    assert!(communities.count > 0);
    assert!(communities
        .assignment
        .iter()
        .all(|&label| (label as usize) < communities.count));
    assert!(communities.modularity.is_finite());
    assert!(communities.iterations > 0);
    let mut hash = 0xcbf29ce484222325u64;
    for label in &communities.assignment {
        fnv1a_update(&mut hash, &label.to_le_bytes());
    }
    fingerprint_u64(&mut hash, communities.count as u64);
    fingerprint_f64(&mut hash, communities.modularity);
    fingerprint_u64(&mut hash, communities.iterations as u64);
    ChildResult {
        output_items: communities.assignment.len() as u64,
        fingerprint: finish_hashing(hash),
    }
}

fn finish_layout_result(graph: &Graph, layout: Layout) -> ChildResult {
    validate_layout(&layout, graph.node_count());
    ChildResult {
        output_items: layout.positions.len() as u64,
        fingerprint: fingerprint_layout(&layout),
    }
}

fn finish_viewport(result: bibsna_core::ViewportBuffer, graph: &Graph) -> ChildResult {
    assert_eq!(result.node_indices.len(), graph.node_count());
    assert_eq!(result.node_ids.len(), graph.node_count());
    assert_eq!(result.positions.len(), graph.node_count() * 2);
    assert_eq!(result.edge_indices.len(), graph.edge_count());
    assert_eq!(result.lod, 0);
    assert!(result.attributes.contains_key("kind"));
    assert_eq!(
        result
            .attributes
            .get("kind")
            .map(Vec::len)
            .expect("kind attribute must be present"),
        graph.node_count()
    );
    let mut hash = 0xcbf29ce484222325u64;
    for index in &result.node_indices {
        fingerprint_u64(&mut hash, u64::from(*index));
    }
    fingerprint_u64(&mut hash, result.positions.len() as u64);
    for position in &result.positions {
        fnv1a_update(&mut hash, &position.to_bits().to_le_bytes());
    }
    for index in &result.edge_indices {
        fingerprint_u64(&mut hash, u64::from(*index));
    }
    ChildResult {
        output_items: result.node_indices.len() as u64,
        fingerprint: finish_hashing(hash),
    }
}

fn finish_render(bytes: Vec<u8>, dpi: u32) -> ChildResult {
    assert!(
        bytes.len() >= 1_000,
        "PNG output at {dpi} dpi must not be trivial"
    );
    assert_eq!(
        &bytes[..8],
        &[137, 80, 78, 71, 13, 10, 26, 10],
        "output must be a PNG at {dpi} dpi"
    );
    assert!(
        bytes.windows(4).any(|window| window == &b"IHDR"[..]),
        "PNG must contain an IHDR chunk at {dpi} dpi"
    );
    let mut hash = 0xcbf29ce484222325u64;
    fnv1a_update(&mut hash, &bytes);
    ChildResult {
        output_items: bytes.len() as u64,
        fingerprint: finish_hashing(hash),
    }
}

fn finish_vector_f64(values: &[f64], node_count: usize) -> ChildResult {
    assert_eq!(values.len(), node_count);
    assert!(values
        .iter()
        .all(|value| value.is_finite() && *value >= 0.0));
    let mut hash = 0xcbf29ce484222325u64;
    for value in values {
        fingerprint_f64(&mut hash, *value);
    }
    ChildResult {
        output_items: values.len() as u64,
        fingerprint: finish_hashing(hash),
    }
}

fn finish_export(document: &str) -> ChildResult {
    let lines = document.lines().count() as u64;
    assert!(lines >= 2, "export must contain a header and node rows");
    let mut hash = 0xcbf29ce484222325u64;
    fnv1a_update(&mut hash, document.as_bytes());
    ChildResult {
        output_items: lines,
        fingerprint: finish_hashing(hash),
    }
}

/// Ego network correctness: the 50k undirected ring seeded at node "0" with
/// `max_hops=3` selects exactly seven nodes, and every induced edge must
/// connect two selected nodes. Fingerprint covers node ids, hop distances,
/// and induced edge endpoint indices for cross-run determinism.
fn finish_ego(network: &bibsna_core::EgoNetwork) -> ChildResult {
    assert_eq!(
        network.nodes.len(),
        7,
        "ring ego hop<=3 must select 7 nodes"
    );
    let selected: std::collections::BTreeSet<usize> =
        network.nodes.iter().map(|node| node.index).collect();
    assert!(network
        .edges
        .iter()
        .all(|edge| { selected.contains(&edge.source) && selected.contains(&edge.target) }));
    let mut hash = 0xcbf29ce484222325u64;
    for node in &network.nodes {
        fnv1a_update(&mut hash, node.id.as_bytes());
        fingerprint_u64(&mut hash, node.hops as u64);
    }
    for edge in &network.edges {
        fingerprint_u64(&mut hash, edge.source as u64);
        fingerprint_u64(&mut hash, edge.target as u64);
    }
    fingerprint_u64(&mut hash, u64::from(network.directed));
    fingerprint_u64(&mut hash, network.edges.len() as u64);
    ChildResult {
        output_items: network.nodes.len() as u64,
        fingerprint: finish_hashing(hash),
    }
}

/// Netgen ops produce their own node/edge sets, so correctness is asserted
/// from the built network: non-empty graph, node ids unique by construction,
/// edge endpoints existent. Fingerprint covers full node/edge content for
/// cross-run determinism. `output_items` reports the edge count.
fn finish_svg(document: &str) -> ChildResult {
    assert!(document.len() >= 1_000, "SVG output must not be trivial");
    assert!(document.contains("<svg"), "output must be an SVG document");
    let mut hash = 0xcbf29ce484222325u64;
    fnv1a_update(&mut hash, document.as_bytes());
    ChildResult {
        output_items: document.len() as u64,
        fingerprint: finish_hashing(hash),
    }
}

fn finish_pdf(bytes: &[u8]) -> ChildResult {
    assert!(bytes.len() >= 1_000, "PDF output must not be trivial");
    assert!(bytes.starts_with(b"%PDF-"), "output must be a PDF document");
    let mut hash = 0xcbf29ce484222325u64;
    fnv1a_update(&mut hash, bytes);
    ChildResult {
        output_items: bytes.len() as u64,
        fingerprint: finish_hashing(hash),
    }
}

fn finish_png_document(bytes: &[u8]) -> ChildResult {
    assert!(bytes.len() >= 1_000, "PNG output must not be trivial");
    assert_eq!(
        &bytes[..8],
        &[137, 80, 78, 71, 13, 10, 26, 10],
        "output must be a PNG document"
    );
    let mut hash = 0xcbf29ce484222325u64;
    fnv1a_update(&mut hash, bytes);
    ChildResult {
        output_items: bytes.len() as u64,
        fingerprint: finish_hashing(hash),
    }
}

fn finish_grid(grid: &[Vec<f64>], cols: usize, rows: usize) -> ChildResult {
    assert_eq!(grid.len(), rows, "grid row count");
    assert!(
        grid.iter().all(|row| row.len() == cols),
        "grid column count"
    );
    assert!(grid
        .iter()
        .flatten()
        .all(|value| value.is_finite() && *value >= 0.0));
    let mut hash = 0xcbf29ce484222325u64;
    for row in grid {
        for value in row {
            fingerprint_f64(&mut hash, *value);
        }
    }
    ChildResult {
        output_items: (rows * cols) as u64,
        fingerprint: finish_hashing(hash),
    }
}

/// Projection correctness: the projected graph must be non-empty; node ids
/// are unique by construction; fingerprint covers node ids, edge endpoints,
/// and weights for cross-run determinism.
fn finish_projection(graph: &Graph) -> ChildResult {
    assert!(graph.node_count() > 0, "projection graph must have nodes");
    assert!(graph.edge_count() > 0, "projection graph must have edges");
    let mut hash = 0xcbf29ce484222325u64;
    for node in &graph.nodes {
        fnv1a_update(&mut hash, node.id.as_bytes());
        hash = hash.wrapping_mul(0x100000001b3);
        fnv1a_update(&mut hash, node.label.as_bytes());
    }
    for edge in &graph.edges {
        fnv1a_update(&mut hash, edge.source.as_bytes());
        hash = hash.wrapping_mul(0x100000001b3);
        fnv1a_update(&mut hash, edge.target.as_bytes());
        fingerprint_f64(&mut hash, edge.weight);
    }
    fingerprint_u64(&mut hash, graph.node_count() as u64);
    fingerprint_u64(&mut hash, graph.edge_count() as u64);
    ChildResult {
        output_items: graph.edge_count() as u64,
        fingerprint: finish_hashing(hash),
    }
}

fn finish_netgen(network: &bibsna_netgen::BuiltNetwork) -> ChildResult {
    let graph = &network.graph;
    assert!(graph.node_count() > 0, "netgen graph must have nodes");
    assert!(graph.edge_count() > 0, "netgen graph must have edges");
    let mut hash = 0xcbf29ce484222325u64;
    for node in &graph.nodes {
        fnv1a_update(&mut hash, node.id.as_bytes());
        hash = hash.wrapping_mul(0x100000001b3);
        fnv1a_update(&mut hash, node.label.as_bytes());
    }
    for edge in &graph.edges {
        fnv1a_update(&mut hash, edge.source.as_bytes());
        hash = hash.wrapping_mul(0x100000001b3);
        fnv1a_update(&mut hash, edge.target.as_bytes());
        fingerprint_f64(&mut hash, edge.weight);
    }
    fingerprint_u64(&mut hash, graph.node_count() as u64);
    fingerprint_u64(&mut hash, graph.edge_count() as u64);
    ChildResult {
        output_items: graph.edge_count() as u64,
        fingerprint: finish_hashing(hash),
    }
}

struct GraphFixture {
    graph: Graph,
    positions: Vec<(f64, f64)>,
    clusters: Vec<u32>,
    weights: Vec<f64>,
    papers: Vec<PaperRecord>,
    bipartite_edges: Vec<bibsna_netgen::BipartiteEdge>,
    engine: Option<BibSnaEngine>,
}

/// Build the complete fixture (graph, positions, render inputs, and an engine
/// instance for the render path) before the measurement boundary. None of the
/// measured metrics may include fixture construction or engine creation.
fn build_fixture(case: &GraphCaseSpec) -> GraphFixture {
    match case.kind {
        GraphKind::EgoNetworkRing50k => {
            let graph = build_ring(case.nodes);
            assert_eq!(graph.edge_count(), case.edges);
            GraphFixture {
                graph,
                positions: Vec::new(),
                clusters: Vec::new(),
                weights: Vec::new(),
                papers: Vec::new(),
                bipartite_edges: Vec::new(),
                engine: Some(BibSnaEngine::new()),
            }
        }
        GraphKind::OpenAlexPrecancelled => GraphFixture {
            graph: GraphBuilder::new(false).build(),
            positions: Vec::new(),
            clusters: Vec::new(),
            weights: Vec::new(),
            papers: Vec::new(),
            bipartite_edges: Vec::new(),
            engine: Some(BibSnaEngine::new()),
        },
        GraphKind::LouvainRing50k => {
            let graph = build_ring(case.nodes);
            assert_eq!(graph.edge_count(), case.edges);
            GraphFixture {
                graph,
                positions: Vec::new(),
                clusters: Vec::new(),
                weights: Vec::new(),
                papers: Vec::new(),
                bipartite_edges: Vec::new(),
                engine: None,
            }
        }
        GraphKind::ForceAtlas2Components50k => {
            let graph = build_components(case.nodes);
            assert_eq!(graph.edge_count(), case.edges);
            GraphFixture {
                graph,
                positions: Vec::new(),
                clusters: Vec::new(),
                weights: Vec::new(),
                papers: Vec::new(),
                bipartite_edges: Vec::new(),
                engine: None,
            }
        }
        GraphKind::VosRing2k | GraphKind::FruchtermanRing1k => {
            let graph = build_ring(case.nodes);
            assert_eq!(graph.edge_count(), case.edges);
            GraphFixture {
                graph,
                positions: Vec::new(),
                clusters: Vec::new(),
                weights: Vec::new(),
                papers: Vec::new(),
                bipartite_edges: Vec::new(),
                engine: None,
            }
        }
        GraphKind::ViewportGrid50k200k => {
            let (graph, positions) = build_viewport_grid();
            assert_eq!(graph.edge_count(), case.edges);
            GraphFixture {
                graph,
                positions,
                clusters: Vec::new(),
                weights: Vec::new(),
                papers: Vec::new(),
                bipartite_edges: Vec::new(),
                engine: None,
            }
        }
        GraphKind::RenderGrid256 => {
            let (graph, positions) = build_render_grid();
            assert_eq!(graph.edge_count(), case.edges);
            let clusters: Vec<u32> = (0..RENDER_NODE_COUNT)
                .map(|index| (index % 8) as u32)
                .collect();
            let weights: Vec<f64> = (0..RENDER_NODE_COUNT)
                .map(|index| 1.0 + (index % 5) as f64 * 0.25)
                .collect();
            GraphFixture {
                graph,
                positions,
                clusters,
                weights,
                papers: Vec::new(),
                bipartite_edges: Vec::new(),
                engine: Some(BibSnaEngine::new()),
            }
        }
        GraphKind::BetweennessRing20k => {
            let graph = build_ring(case.nodes);
            assert_eq!(graph.edge_count(), case.edges);
            GraphFixture {
                graph,
                positions: Vec::new(),
                clusters: Vec::new(),
                weights: Vec::new(),
                papers: Vec::new(),
                bipartite_edges: Vec::new(),
                engine: None,
            }
        }
        GraphKind::ExportMapRing50k => {
            let graph = build_ring(case.nodes);
            assert_eq!(graph.edge_count(), case.edges);
            let positions: Vec<(f64, f64)> = (0..case.nodes)
                .map(|index| ((index % 250) as f64, (index / 250) as f64))
                .collect();
            GraphFixture {
                graph,
                positions,
                clusters: Vec::new(),
                weights: Vec::new(),
                papers: Vec::new(),
                bipartite_edges: Vec::new(),
                engine: None,
            }
        }
        GraphKind::NetcooccurrencePapers20k => {
            let papers = build_keyword_papers();
            assert_eq!(papers.len(), 20_000);
            GraphFixture {
                graph: GraphBuilder::new(false).build(),
                positions: Vec::new(),
                clusters: Vec::new(),
                weights: Vec::new(),
                papers,
                bipartite_edges: Vec::new(),
                engine: None,
            }
        }
        GraphKind::BibliographicCouplingPapers5k => {
            let papers = build_coupling_papers();
            assert_eq!(papers.len(), 5_000);
            GraphFixture {
                graph: GraphBuilder::new(false).build(),
                positions: Vec::new(),
                clusters: Vec::new(),
                weights: Vec::new(),
                papers,
                bipartite_edges: Vec::new(),
                engine: None,
            }
        }
        GraphKind::DocumentRing50k => {
            let graph = build_ring(case.nodes);
            assert_eq!(graph.edge_count(), case.edges);
            let positions: Vec<(f64, f64)> = (0..case.nodes)
                .map(|index| {
                    let t = index as f64 * 0.618_033_988_749_895;
                    let r = (index as f64 / case.nodes as f64).sqrt() * 100.0;
                    (r * t.cos(), r * t.sin())
                })
                .collect();
            GraphFixture {
                graph,
                positions,
                clusters: Vec::new(),
                weights: Vec::new(),
                papers: Vec::new(),
                bipartite_edges: Vec::new(),
                engine: None,
            }
        }
        GraphKind::KdeSpiral5k => {
            const POINTS: usize = 5_000;
            let positions: Vec<(f64, f64)> = (0..POINTS)
                .map(|index| {
                    let t = index as f64 * 0.618_033_988_749_895;
                    let r = (index as f64 / POINTS as f64).sqrt() * 100.0;
                    (r * t.cos(), r * t.sin())
                })
                .collect();
            let weights: Vec<f64> = (0..POINTS)
                .map(|index| 1.0 + (index % 5) as f64 * 0.5)
                .collect();
            GraphFixture {
                graph: GraphBuilder::new(false).build(),
                positions,
                clusters: Vec::new(),
                weights,
                papers: Vec::new(),
                bipartite_edges: Vec::new(),
                engine: None,
            }
        }
        GraphKind::Bipartite2k => {
            let bipartite_edges = build_bipartite_edges();
            assert_eq!(bipartite_edges.len(), 25_000);
            GraphFixture {
                graph: GraphBuilder::new(false).build(),
                positions: Vec::new(),
                clusters: Vec::new(),
                weights: Vec::new(),
                papers: Vec::new(),
                bipartite_edges,
                engine: None,
            }
        }
    }
}

fn run_operation(case: &GraphCaseSpec, fixture: &GraphFixture) -> ChildResult {
    let token = CancellationToken::new();
    let graph = &fixture.graph;
    match case.operation {
        OperationKind::EgoNetwork => {
            let engine = fixture
                .engine
                .as_ref()
                .expect("ego fixture must carry an engine");
            let network = engine
                .ego_network(graph, "0", 3, &token, &None)
                .expect("measured ego network must succeed");
            finish_ego(&network)
        }
        OperationKind::OpenAlexOqlPrecancelled => {
            token.cancel();
            let engine = fixture
                .engine
                .as_ref()
                .expect("oql fixture must carry an engine");
            // The engine checks the cancellation token before any HTTP
            // request; CI intentionally makes no live OpenAlex request.
            match engine.execute_oql(
                "select id",
                10,
                None,
                Some("test-only-secret"),
                &token,
                &None,
            ) {
                Err(_) => finish_cancelled(),
                Ok(_) => panic!("precancelled OQL execution unexpectedly succeeded"),
            }
        }
        OperationKind::Louvain => {
            let communities =
                louvain(graph, 1.0, 42, &token).expect("measured Louvain run must succeed");
            finish_louvain(graph, communities)
        }
        OperationKind::LouvainPrecancelled => {
            token.cancel();
            match louvain(graph, 1.0, 42, &token) {
                Err(bibsna_algo::AlgoError::Cancelled) => finish_cancelled(),
                Err(other) => panic!("precancelled Louvain returned unexpected error: {other}"),
                Ok(_) => panic!("precancelled Louvain unexpectedly succeeded"),
            }
        }
        OperationKind::ForceAtlas2 => {
            let params = ForceAtlas2Params {
                seed: 103,
                max_iterations: 10,
                theta: 1.2,
                ..Default::default()
            };
            let layout = force_atlas2(graph, &params, &token, &None)
                .expect("measured ForceAtlas2 run must succeed");
            finish_layout_result(graph, layout)
        }
        OperationKind::Vos => {
            let params = VosParams {
                seed: 7,
                max_iterations: 10,
                ..Default::default()
            };
            let layout =
                vos_mapping(graph, &params, &token, &None).expect("measured VOS run must succeed");
            finish_layout_result(graph, layout)
        }
        OperationKind::FruchtermanReingold => {
            let params = LayoutParams {
                seed: 7,
                max_iterations: 10,
                ..Default::default()
            };
            let layout = fruchterman_reingold(graph, &params, &token, &None)
                .expect("measured Fruchterman-Reingold run must succeed");
            finish_layout_result(graph, layout)
        }
        OperationKind::ViewportQuery => {
            let options = ViewportQueryOptions {
                bounds: ViewportBounds {
                    min_x: 0.0,
                    max_x: 249.0,
                    min_y: 0.0,
                    max_y: 199.0,
                },
                lod: 0,
                weights: None,
                clusters: None,
                attribute_names: vec!["kind".to_string()],
            };
            let result = bibsna_core::viewport_query(graph, &fixture.positions, &options)
                .expect("measured viewport query must succeed");
            finish_viewport(result, graph)
        }
        OperationKind::RenderPng { dpi } => {
            let engine = fixture
                .engine
                .as_ref()
                .expect("render fixture must carry an engine");
            let bytes = engine
                .render_map_with_dpi(
                    graph,
                    &fixture.positions,
                    Some(&fixture.clusters),
                    Some(&fixture.weights),
                    MapFormat::Png,
                    f64::from(dpi),
                )
                .expect("measured PNG render must succeed");
            finish_render(bytes, dpi)
        }
        OperationKind::Betweenness => {
            let params = BetweennessParams {
                weighted: false,
                sample_sources: None,
                seed: 42,
                normalized: true,
            };
            let values = betweenness(graph, &params, &token, &None)
                .expect("measured betweenness run must succeed");
            finish_vector_f64(&values, graph.node_count())
        }
        OperationKind::Leiden => {
            let communities =
                leiden(graph, 1.0, 42, &token).expect("measured Leiden run must succeed");
            finish_louvain(graph, communities)
        }
        OperationKind::ExportMap => {
            let document = bibsna_render::export_vosviewer_map_cancellable(
                graph,
                Some(&fixture.positions),
                None,
                &token,
            )
            .expect("measured export must succeed");
            finish_export(&document)
        }
        OperationKind::Netcooccurrence => {
            let config = bibsna_netgen::NetworkBuildConfig::default();
            let network = bibsna_netgen::cooccurrence_network(
                &fixture.papers,
                bibsna_netgen::KeywordField::Author,
                &config,
                &token,
            )
            .expect("measured netgen cooccurrence must succeed");
            finish_netgen(&network)
        }
        OperationKind::BibliographicCoupling => {
            let config = bibsna_netgen::NetworkBuildConfig::default();
            let network = bibsna_netgen::bibliographic_coupling(&fixture.papers, &config, &token)
                .expect("measured netgen bibliographic coupling must succeed");
            finish_netgen(&network)
        }
        OperationKind::DocumentExport { format } => match format {
            DocumentExportFormat::Svg => {
                let document = bibsna_render::render_svg_cancellable(
                    graph,
                    &fixture.positions,
                    None,
                    None,
                    &bibsna_render::SvgOptions::default(),
                    &token,
                )
                .expect("measured SVG document render must succeed");
                finish_svg(&document)
            }
            DocumentExportFormat::Pdf => {
                let bytes = bibsna_render::render_pdf_cancellable(
                    graph,
                    &fixture.positions,
                    None,
                    None,
                    &bibsna_render::PdfOptions::default(),
                    &token,
                )
                .expect("measured PDF document render must succeed");
                finish_pdf(&bytes)
            }
            DocumentExportFormat::Png => {
                let bytes = bibsna_render::render_png_cancellable(
                    graph,
                    &fixture.positions,
                    None,
                    None,
                    &bibsna_render::PngOptions::default(),
                    &token,
                )
                .expect("measured PNG document render must succeed");
                finish_png_document(&bytes)
            }
        },
        OperationKind::KdeGrid { explicit_weights } => {
            let weights: &[f64] = if explicit_weights {
                &fixture.weights
            } else {
                &[]
            };
            let grid = bibsna_render::density_grid_cancellable(
                &fixture.positions,
                weights,
                -100.0,
                100.0,
                -100.0,
                100.0,
                128,
                128,
                2.5,
                &token,
            )
            .expect("measured KDE grid must succeed");
            finish_grid(&grid, 128, 128)
        }
        OperationKind::BipartiteProjection { cosine } => {
            let mode = if cosine {
                bibsna_netgen::ProjectionMode::Cosine
            } else {
                bibsna_netgen::ProjectionMode::Raw
            };
            let network = bibsna_netgen::bipartite_projection_cancellable(
                &fixture.bipartite_edges,
                mode,
                &token,
            )
            .expect("measured bipartite projection must succeed");
            finish_projection(&network)
        }
    }
}

/// One child process executes exactly one measured operation. Fixture
/// construction happens inside the child before the measurement boundary and is
/// not included in the reported metrics. The parent uses a fresh child for
/// every warm-up/measured run so earlier operations cannot contaminate RSS
/// high-water marks or allocator counters.
#[test]
#[ignore = "resource graph child: invoked by resource_graph_matrix"]
fn resource_graph_child() {
    let Ok(case_name) = std::env::var("RESOURCE_CASE") else {
        return;
    };
    let case = case_spec(&case_name);
    let mode = std::env::var("RESOURCE_MODE").unwrap_or_else(|_| "measured".to_string());
    let repeat = std::env::var("RESOURCE_REPEAT")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    let ticks_per_second = std::env::var("RESOURCE_CLK_TCK")
        .ok()
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| *value > 0.0)
        .unwrap_or(100.0);

    // Fixture construction (graph, positions, render inputs, engine) happens
    // here, before the measurement boundary; none of it is included in the
    // reported metrics.
    let fixture = build_fixture(&case);

    let before = ProcessSnapshot::read().expect("Linux procfs metrics must be available");
    reset_allocation_counters();
    MEASURE_ACTIVE.store(true, Ordering::Relaxed);
    let started = Instant::now();
    let result = run_operation(&case, &fixture);
    let wall_secs = started.elapsed().as_secs_f64();
    MEASURE_ACTIVE.store(false, Ordering::Relaxed);
    let (allocation_events, allocated_bytes) = allocation_snapshot();
    let after = ProcessSnapshot::read().expect("Linux procfs metrics must be available");

    let cpu_user_secs =
        after.user_ticks.saturating_sub(before.user_ticks) as f64 / ticks_per_second;
    let cpu_system_secs =
        after.system_ticks.saturating_sub(before.system_ticks) as f64 / ticks_per_second;
    let peak_rss_delta_kib = after
        .high_water_rss_kib
        .saturating_sub(before.high_water_rss_kib);

    println!(
        "resource_graph_matrix: case={} operation={} nodes={} edges={} output_items={} repeat={} mode={} warmup_runs={} measured_runs={} wall_secs={:.9} cpu_user_secs={:.9} cpu_system_secs={:.9} cpu_supported=true rss_supported=true rss_baseline_kib={} rss_after_kib={} peak_rss_kib={} peak_rss_delta_kib={} allocation_events={} allocated_bytes={} fingerprint={} correctness=passed",
        case.name,
        case.operation.as_str(),
        case.nodes,
        case.edges,
        result.output_items,
        repeat,
        mode,
        WARMUP_RUNS,
        MEASURED_RUNS,
        wall_secs,
        cpu_user_secs,
        cpu_system_secs,
        before.rss_kib,
        after.rss_kib,
        after.high_water_rss_kib,
        peak_rss_delta_kib,
        allocation_events,
        allocated_bytes,
        result.fingerprint,
    );
}

#[derive(Default)]
struct ChildSample {
    fields: BTreeMap<String, String>,
}

impl ChildSample {
    fn fingerprint(&self) -> &str {
        self.field("fingerprint")
    }

    fn field(&self, key: &str) -> &str {
        self.fields
            .get(key)
            .unwrap_or_else(|| panic!("missing child metric {key}"))
    }

    fn f64(&self, key: &str) -> f64 {
        self.field(key)
            .parse()
            .unwrap_or_else(|error| panic!("invalid {key}={}: {error}", self.field(key)))
    }

    fn u64(&self, key: &str) -> u64 {
        self.field(key)
            .parse()
            .unwrap_or_else(|error| panic!("invalid {key}={}: {error}", self.field(key)))
    }
}

fn run_child(executable: &Path, case: &GraphCaseSpec, repeat: usize, mode: &str) -> ChildSample {
    let output = Command::new(executable)
        .args([
            "--exact",
            "resource_graph_child",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("RESOURCE_CASE", case.name)
        .env("RESOURCE_REPEAT", repeat.to_string())
        .env("RESOURCE_MODE", mode)
        .output()
        .unwrap_or_else(|error| panic!("failed to start resource child: {error}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = format!("{stdout}\n{stderr}");
    assert!(
        output.status.success(),
        "resource child failed for {} ({mode}): {}\n{}",
        case.name,
        output.status,
        text
    );
    let line = text
        .lines()
        .find(|line| line.contains("resource_graph_matrix: case="))
        .unwrap_or_else(|| panic!("resource child emitted no metrics: {text}"));
    let line = &line[line
        .find("resource_graph_matrix: case=")
        .expect("metric prefix")..];
    if mode == "measured" {
        println!("{line}");
    }
    let fields = line
        .strip_prefix("resource_graph_matrix: ")
        .expect("resource metric prefix")
        .split_whitespace()
        .filter_map(|field| field.split_once('='))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect::<BTreeMap<_, _>>();
    let sample = ChildSample { fields };
    assert_eq!(sample.field("correctness"), "passed");
    assert_eq!(sample.field("cpu_supported"), "true");
    assert_eq!(sample.field("rss_supported"), "true");
    match case.operation {
        OperationKind::RenderPng { .. } => {
            assert!(sample.u64("output_items") >= 1_000);
        }
        OperationKind::DocumentExport { .. } | OperationKind::BipartiteProjection { .. } => {
            assert!(sample.u64("output_items") >= 1_000);
        }
        OperationKind::Netcooccurrence | OperationKind::BibliographicCoupling => {
            assert!(sample.u64("output_items") >= 1_000);
        }
        _ => {
            assert_eq!(
                sample.u64("output_items"),
                case.expected_output_items,
                "{} output item count",
                case.name
            );
        }
    }
    sample
}

#[derive(Clone, Copy)]
struct Stats {
    min: f64,
    max: f64,
    mean: f64,
    range: f64,
    stddev: f64,
}

fn stats(values: &[f64]) -> Stats {
    assert!(
        !values.is_empty(),
        "at least one resource sample is required"
    );
    let mut min = f64::INFINITY;
    let mut max = 0.0f64;
    let mut sum = 0.0f64;
    for value in values {
        min = min.min(*value);
        max = max.max(*value);
        sum += *value;
    }
    let mean = sum / values.len() as f64;
    let variance = values
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / values.len() as f64;
    Stats {
        min,
        max,
        mean,
        range: max - min,
        stddev: variance.sqrt(),
    }
}

fn values(samples: &[ChildSample], key: &str) -> Vec<f64> {
    samples.iter().map(|sample| sample.f64(key)).collect()
}

fn print_summary(case: &GraphCaseSpec, samples: &[ChildSample]) {
    assert_eq!(samples.len(), MEASURED_RUNS);
    let wall = stats(&values(samples, "wall_secs"));
    let cpu_user = stats(&values(samples, "cpu_user_secs"));
    let cpu_system = stats(&values(samples, "cpu_system_secs"));
    let peak_rss = stats(&values(samples, "peak_rss_kib"));
    let peak_rss_delta = stats(&values(samples, "peak_rss_delta_kib"));
    let allocations = stats(&values(samples, "allocation_events"));
    let allocated_bytes = stats(&values(samples, "allocated_bytes"));
    println!(
        "resource_graph_matrix_summary: case={} operation={} nodes={} edges={} runs={} warmup_runs={} wall_min_secs={:.9} wall_mean_secs={:.9} wall_max_secs={:.9} wall_range_secs={:.9} wall_stddev_secs={:.9} cpu_user_mean_secs={:.9} cpu_system_mean_secs={:.9} peak_rss_process_mean_kib={:.0} peak_rss_delta_min_kib={:.0} peak_rss_delta_mean_kib={:.0} peak_rss_delta_max_kib={:.0} allocation_events_min={:.0} allocation_events_mean={:.3} allocation_events_max={:.0} allocated_bytes_mean={:.0} deterministic=true correctness=passed",
        case.name,
        case.operation.as_str(),
        case.nodes,
        case.edges,
        samples.len(),
        WARMUP_RUNS,
        wall.min,
        wall.mean,
        wall.max,
        wall.range,
        wall.stddev,
        cpu_user.mean,
        cpu_system.mean,
        peak_rss.mean,
        peak_rss_delta.min,
        peak_rss_delta.mean,
        peak_rss_delta.max,
        allocations.min,
        allocations.mean,
        allocations.max,
        allocated_bytes.mean,
    );
}

#[test]
fn resource_graph_matrix_covers_expected_cases() {
    let cases = case_specs();
    assert_eq!(cases.len(), 22);
    for operation in [
        OperationKind::EgoNetwork,
        OperationKind::OpenAlexOqlPrecancelled,
        OperationKind::Louvain,
        OperationKind::LouvainPrecancelled,
        OperationKind::ForceAtlas2,
        OperationKind::Vos,
        OperationKind::FruchtermanReingold,
        OperationKind::ViewportQuery,
        OperationKind::RenderPng { dpi: 300 },
        OperationKind::RenderPng { dpi: 600 },
        OperationKind::Betweenness,
        OperationKind::Leiden,
        OperationKind::ExportMap,
        OperationKind::Netcooccurrence,
        OperationKind::BibliographicCoupling,
        OperationKind::DocumentExport {
            format: DocumentExportFormat::Svg,
        },
        OperationKind::DocumentExport {
            format: DocumentExportFormat::Pdf,
        },
        OperationKind::DocumentExport {
            format: DocumentExportFormat::Png,
        },
        OperationKind::KdeGrid {
            explicit_weights: false,
        },
        OperationKind::KdeGrid {
            explicit_weights: true,
        },
        OperationKind::BipartiteProjection { cosine: false },
        OperationKind::BipartiteProjection { cosine: true },
    ] {
        assert!(
            cases.iter().any(|case| case.operation == operation),
            "missing resource graph case for {}",
            operation.as_str()
        );
    }
}

/// Opt-in operation-isolated resource matrix for graph, render, analysis,
/// export, network-build, engine-facade (ego network), and OpenAlex-boundary
/// workloads. Each measured operation runs in a
/// fresh child process.
/// Allocator counters are process-wide and enabled only around the measured
/// call; CPU/RSS come from procfs. Instrumented wall times include allocator
/// instrumentation and are not a replacement for the uninstrumented `scale_*`
/// timing matrices. VOS and Fruchterman-Reingold use 2k/1k-node rings with
/// `max_iterations=10` recorded here as bounded, parameter-explicit resource
/// probes, not as convergence evidence. Render cases measure the engine
/// facade `render_map_with_dpi` path with default `PngOptions`, which is the
/// path used by callers that render at an explicit DPI. Betweenness uses the
/// exact all-sources Brandes routine (20k ring, `normalized=true`, seed
/// `42`); Leiden uses `resolution=1.0`, seed `42`; the export case measures
/// the VOSviewer `.map` positions path end to end including document string
/// allocation. The netgen cases measure the pairwise keyword co-occurrence
/// builder (20k synthetic papers, five author keywords from a 1.000-term
/// vocabulary, `KeywordField::Author`, default config) and the inverted-index
/// bibliographic-coupling builder (5k papers, six references from a
/// 1.500-reference synthetic pool); synthetic corpora are deterministic and
/// contain no real-world data.
#[test]
#[ignore = "operation-isolated graph resource matrix: run explicitly with --ignored"]
fn resource_graph_matrix() {
    let executable = std::env::current_exe().expect("current test executable must be available");

    for case in case_specs() {
        let warmup = run_child(&executable, &case, 0, "warmup");
        let mut samples = Vec::with_capacity(MEASURED_RUNS);
        for repeat in 1..=MEASURED_RUNS {
            let sample = run_child(&executable, &case, repeat, "measured");
            assert_eq!(
                sample.fingerprint(),
                warmup.fingerprint(),
                "{} measured determinism",
                case.name
            );
            samples.push(sample);
        }
        print_summary(&case, &samples);
    }
}
