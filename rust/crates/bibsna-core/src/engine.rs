//! The `BibSnaEngine` facade (master §18): import, deduplication,
//! network construction, graph analysis, viewport queries, export,
//! rendering, corpus statistics, and `self_check()`.

use crate::error::{CoreError, EngineConfigError, Result};
use bibsna_algo::{
    auto_select_layout, betweenness, circular_layout, closeness, degree, force_atlas2,
    fruchterman_reingold, graph_metrics, leiden_with_progress, louvain, radial_layout, vos_mapping,
    AutoSelectContext, BetweennessParams, CircularParams, Communities, DegreeKind,
    ForceAtlas2Params, GraphMetricParams, IndexedGraph, Layout, LayoutParams, LayoutPreset,
    RadialParams, VosParams,
};
use bibsna_ingest::{
    CsvColumnMapping, CsvImportPreview, DedupAuditEntry, DedupConfig, DedupPairDecision,
    DedupReviewOutcome, ImportReport, OpenAlexClient, OpenAlexConfig, OpenAlexFetchOutcome,
};
use bibsna_model::{
    CancellationToken, Graph, GraphBuilder, GraphEdge, PaperRecord, ProgressCallback,
    ResourceLimits, Rng,
};
use bibsna_netgen::{
    bibliographic_coupling, bipartite_projection_cancellable as project_bipartite,
    citation_network, coauthorship_network, cocitation_network, cooccurrence_network,
    BipartiteEdge, BuiltNetwork, CoauthorshipEntity, CocitationAspect, KeywordField,
    NetworkBuildConfig, ProjectionMode,
};
use bibsna_nlp::Thesaurus;
use bibsna_render::{
    export_graph, export_vosviewer_map_cancellable as render_vosviewer_map_cancellable, render_pdf,
    render_png, render_png_with_dpi, render_svg, GraphExportFormat, PdfOptions, PngOptions,
    SvgOptions,
};
use bibsna_stats::{
    callon_themes as compute_callon_themes, detect_bursts as compute_bursts,
    trend_topics as rank_trend_topics, BradfordResult, Burst, LotkaResult, PublicationIndices,
    ThemeMetrics, TrendTopic,
};
use rayon::{ThreadPool, ThreadPoolBuilder};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Minimum bundled SQLite version (RUSTSEC-2026-0459 remediation).
pub const MIN_SQLITE: (u32, u32, u32) = (3, 54, 1);

/// Smallest supported Rayon worker count.
pub const MIN_RAYON_THREADS: usize = 1;
/// Largest explicitly requested worker count outside Android mode.
pub const MAX_RAYON_THREADS: usize = 64;
/// Android-mode worker ceiling from the core contract.
pub const ANDROID_MAX_RAYON_THREADS: usize = 4;

/// Engine configuration, including an optional dedicated Rayon pool.
///
/// `None` preserves the legacy global-pool behavior unless `android_mode`
/// is enabled. Android mode always has a dedicated pool capped at four
/// workers; an explicit request above that ceiling is capped rather than
/// silently changing the global Rayon pool.
#[derive(Debug, Clone, Default)]
pub struct EngineConfig {
    pub rayon_threads: Option<usize>,
    pub limits: ResourceLimits,
    pub android_mode: bool,
}

/// Bibliographic paper import formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperImportFormat {
    Ris,
    Bibtex,
    MedlineNbib,
    EndNoteTagged,
    PubMedXml,
    EndNoteXml,
    /// Generic multi-database CSV; `source_database` selects aliases
    /// (Scopus/WoS/Dimensions/Lens/OpenAlex/…).
    Csv,
}

/// Graph import formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphImportFormat {
    Gexf,
    Graphml,
    Gml,
    Pajek,
    VosJson,
    VosMap,
    EdgeListCsv,
    NodeListCsv,
}

/// Network kinds the facade can build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetworkKind {
    Coauthorship(CoauthorshipEntity),
    KeywordCooccurrence(KeywordField),
    Citation,
    BibliographicCoupling,
    Cocitation(CocitationAspect),
}

/// Layout algorithms exposed by the facade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutKind {
    Vos,
    ForceAtlas2,
    FruchtermanReingold,
}

/// Map render formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapFormat {
    Svg,
    Pdf,
    Png,
}

/// Outcome of a paper import.
#[derive(Debug, Clone)]
pub struct ImportOutcome {
    pub papers: Vec<PaperRecord>,
    pub report: ImportReport,
}

/// Outcome of a deduplication run.
#[derive(Debug, Clone)]
pub struct DedupOutcome {
    pub papers: Vec<PaperRecord>,
    pub audit: Vec<DedupAuditEntry>,
}

/// Outcome of a graph import.
#[derive(Debug, Clone)]
pub struct GraphImportOutcome {
    pub graph: Graph,
    pub warnings: Vec<String>,
}

/// Node and edge membership in an ego network, using graph insertion order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EgoNetwork {
    /// Hop distance from the seed; the seed has hop zero.
    pub nodes: Vec<EgoNode>,
    pub edges: Vec<EgoEdge>,
    pub directed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EgoNode {
    pub index: usize,
    pub id: String,
    pub label: String,
    pub hops: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EgoEdge {
    pub source: usize,
    pub target: usize,
}

/// A shortest path between two node IDs. A disconnected destination is a
/// successful query with `reachable=false`, not an algorithmic failure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShortestPath {
    pub source: String,
    pub target: String,
    pub reachable: bool,
    pub weighted: bool,
    pub distance: Option<f64>,
    pub hops: Option<usize>,
    /// Node indices in traversal order, including both endpoints.
    pub path: Vec<usize>,
    pub node_ids: Vec<String>,
}

fn reconstruct_shortest_path(
    source: usize,
    target: usize,
    predecessors: &[Option<usize>],
) -> Option<Vec<usize>> {
    let mut path = vec![target];
    let mut current = target;
    while current != source {
        current = predecessors.get(current).copied().flatten()?;
        path.push(current);
        if path.len() > predecessors.len() + 1 {
            return None;
        }
    }
    path.reverse();
    Some(path)
}

fn emit_boundary_progress(
    progress: &Option<ProgressCallback>,
    job_id: &str,
    stage: &str,
    fraction: f64,
    message: &str,
) {
    bibsna_model::emit_progress(
        progress,
        bibsna_model::ProgressEvent::new(job_id, stage, fraction, message),
    );
}

/// Apply the lossy sharing policy after structural pseudonymization. This is
/// deliberately separate from the general anonymizer so analytical imports
/// do not silently lose their bibliographic metadata.
fn clear_sharing_identifiers(paper: &mut PaperRecord, index: usize) {
    paper.id = format!("Paper_{:03}", index + 1);
    paper.title = None;
    paper.abstract_text = None;
    paper.publication_date = None;
    paper.document_type = None;
    paper.source = None;
    paper.publisher = None;
    paper.volume = None;
    paper.issue = None;
    paper.pages = None;
    paper.doi = None;
    paper.issn = None;
    paper.isbn = None;
    paper.pmid = None;
    paper.pmcid = None;
    paper.openalex_id = None;
    paper.scopus_eid = None;
    paper.wos_id = None;
    paper.dimensions_id = None;
    paper.lens_id = None;
    paper.extra_identifiers.clear();
    paper.author_keywords.clear();
    paper.index_keywords.clear();
    paper.references.clear();
    paper.countries.clear();
    paper.funding.clear();
    paper.url = None;
    paper.import_timestamp = None;
    paper.raw_metadata = None;
}

/// Options for [`BibSnaEngine::analyze_graph`].
#[derive(Debug, Clone)]
pub struct AnalyzeOptions {
    pub seed: u64,
    pub layout: LayoutKind,
    /// Louvain resolution.
    pub resolution: f64,
    /// Exact betweenness vs sampled (512 sources) betweenness.
    pub betweenness_exact: bool,
}

impl Default for AnalyzeOptions {
    fn default() -> Self {
        Self {
            seed: 42,
            layout: LayoutKind::Vos,
            resolution: 1.0,
            betweenness_exact: true,
        }
    }
}

/// Additive layout request used by [`BibSnaEngine::layout_graph`].
///
/// The adjacently tagged JSON representation is, for example,
/// `{"layout":"circular","parameters":{...}}` or
/// `{"layout":"auto","parameters":{...}}`. A wholly empty `{}` request is
/// invalid because `layout` is required. Existing AnalyzeOptions and LayoutKind
/// signatures are deliberately unchanged.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "layout", content = "parameters", rename_all = "snake_case")]
pub enum LayoutRequest {
    Vos(VosParams),
    ForceAtlas2(ForceAtlas2Params),
    FruchtermanReingold(LayoutParams),
    Circular(CircularParams),
    Radial(RadialParams),
    Auto(AutoSelectContext),
}

/// Layout result with the selected preset and any display-only radial edges.
#[derive(Debug, Clone, Serialize)]
pub struct LayoutOutcome {
    pub selected_preset: LayoutPreset,
    /// Present for auto selection; explicit requests use `None`.
    pub selection_reason: Option<String>,
    pub layout: Layout,
    pub alter_alter_edges: Vec<(usize, usize)>,
}

/// Full analysis bundle for one graph.
#[derive(Debug, Clone)]
pub struct AnalysisBundle {
    pub metrics: bibsna_algo::GraphMetrics,
    pub communities: Communities,
    pub layout: Layout,
    pub degree: Vec<usize>,
    pub pagerank: Vec<f64>,
    pub betweenness: Vec<f64>,
    pub closeness: Vec<f64>,
}

/// Axis-aligned viewport in layout coordinates (inclusive bounds).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewportBounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

/// Corpus-level statistics bundle (best-effort law fits).
#[derive(Debug, Clone)]
pub struct CorpusStatistics {
    pub indices: PublicationIndices,
    pub bradford: Option<BradfordResult>,
    pub lotka: Option<LotkaResult>,
    pub author_count: usize,
    pub source_count: usize,
    pub year_range: Option<(i32, i32)>,
}

/// One self-check result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckResult {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

/// Self-check report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfCheckReport {
    pub passed: bool,
    pub sqlite_version: String,
    pub checks: Vec<CheckResult>,
}

/// Input sizes for [`BibSnaEngine::estimate_memory`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryEstimateInput {
    pub node_count: usize,
    pub edge_count: usize,
    pub record_count: usize,
    pub avg_attributes_per_node: usize,
}

/// Rough heap estimate for the given workload sizes. This is a planning
/// estimate (fixed per-unit allowances), not a measurement; arithmetic is
/// checked and saturates at `u64::MAX` with `saturated = true` instead of
/// wrapping (ADR-0015).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryEstimate {
    pub nodes_bytes: u64,
    pub edges_bytes: u64,
    pub records_bytes: u64,
    pub total_bytes: u64,
    pub saturated: bool,
}

/// The Biblionexa engine facade.
///
/// All heavy operations accept a [`CancellationToken`] and an optional
/// [`ProgressCallback`]; positions/metrics are deterministic for a
/// given seed (master HC-06).
#[derive(Debug, Clone)]
pub struct BibSnaEngine {
    config: EngineConfig,
    pool: Option<Arc<ThreadPool>>,
}

impl Default for BibSnaEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl BibSnaEngine {
    /// Engine with default resource limits and legacy global Rayon behavior.
    pub fn new() -> Self {
        Self {
            config: EngineConfig::default(),
            pool: None,
        }
    }

    /// Engine with explicit resource limits and legacy global Rayon behavior.
    pub fn with_limits(limits: ResourceLimits) -> Self {
        Self {
            config: EngineConfig {
                limits,
                ..EngineConfig::default()
            },
            pool: None,
        }
    }

    /// Construct an engine with explicit Rayon and resource configuration.
    ///
    /// A dedicated pool is created for an explicit `rayon_threads` value or
    /// for Android mode. The pool is instance-local, so constructing another
    /// engine never mutates Rayon's process-global pool.
    pub fn with_config(config: EngineConfig) -> std::result::Result<Self, EngineConfigError> {
        let requested = config.rayon_threads;
        let effective = match requested {
            Some(0) => return Err(EngineConfigError::InvalidThreadCount),
            Some(requested) if config.android_mode => {
                Some(requested.min(ANDROID_MAX_RAYON_THREADS))
            }
            Some(requested) if requested > MAX_RAYON_THREADS => {
                return Err(EngineConfigError::ThreadCountExceeded(requested));
            }
            Some(requested) => Some(requested),
            None if config.android_mode => {
                let available = std::thread::available_parallelism()
                    .map(|value| value.get())
                    .unwrap_or(MIN_RAYON_THREADS);
                Some(available.min(ANDROID_MAX_RAYON_THREADS))
            }
            None => None,
        };
        let pool = effective
            .map(|threads| {
                ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()
                    .map(Arc::new)
                    .map_err(|error| EngineConfigError::PoolBuild(error.to_string()))
            })
            .transpose()?;
        Ok(Self {
            config: EngineConfig {
                rayon_threads: effective,
                ..config
            },
            pool,
        })
    }

    /// Engine configuration. `rayon_threads` is the effective dedicated-pool
    /// size, or `None` when legacy global Rayon behavior is in use.
    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    /// Engine resource limits.
    pub fn limits(&self) -> &ResourceLimits {
        &self.config.limits
    }

    /// Number of workers in the configured pool, or the current global pool
    /// size when using legacy behavior.
    pub fn job_pool_size(&self) -> usize {
        match &self.pool {
            Some(pool) => pool.current_num_threads(),
            None => rayon::current_num_threads(),
        }
    }

    /// Run a closure in this engine's dedicated pool when one is configured.
    /// Nested Rayon operations therefore use the same pool. With no dedicated
    /// pool this is exactly the legacy direct invocation.
    pub fn run_in_pool<F, T>(&self, f: F) -> T
    where
        F: FnOnce() -> T + Send,
        T: Send,
    {
        match &self.pool {
            Some(pool) => pool.install(f),
            None => f(),
        }
    }

    /// Build a short-lived OpenAlex client without retaining the UI-provided
    /// API key in the engine. Resource limits come from this engine.
    fn openalex_client(&self, api_key: Option<&str>) -> OpenAlexClient {
        let config = OpenAlexConfig {
            api_key: api_key
                .filter(|key| !key.trim().is_empty())
                .map(str::to_owned),
            max_response_bytes: usize::try_from(self.config.limits.max_http_response_bytes)
                .unwrap_or(usize::MAX),
            max_pages: self.config.limits.max_pagination_pages,
            ..OpenAlexConfig::default()
        };
        OpenAlexClient::new(config)
    }

    /// Crate/engine version string.
    pub fn version(&self) -> &'static str {
        crate::VERSION
    }

    /// Contract version shared with UI/FFI (`docs/contracts`).
    pub fn contract_version(&self) -> &'static str {
        crate::CONTRACT_VERSION
    }

    /// Bundled SQLite runtime version.
    pub fn sqlite_version(&self) -> String {
        bibsna_db::sqlite_runtime_version()
    }

    /// Estimate heap usage for a workload of the given sizes, using
    /// checked arithmetic (saturates instead of wrapping; see
    /// [`MemoryEstimate`]). Per-unit allowances: 192 B/node + 48 B per
    /// attribute, 112 B/edge, 3072 B/record.
    pub fn estimate_memory(&self, input: &MemoryEstimateInput) -> MemoryEstimate {
        const NODE_BASE_BYTES: u64 = 192;
        const ATTRIBUTE_BYTES: u64 = 48;
        const EDGE_BYTES: u64 = 112;
        const RECORD_BYTES: u64 = 3072;
        fn mul_usize(count: usize, unit: u64) -> (u64, bool) {
            match u64::try_from(count)
                .ok()
                .and_then(|value| value.checked_mul(unit))
            {
                Some(value) => (value, false),
                None => (u64::MAX, true),
            }
        }
        let attrs = u64::try_from(input.avg_attributes_per_node).unwrap_or(u64::MAX);
        let (per_node, attrs_saturated) = match attrs
            .checked_mul(ATTRIBUTE_BYTES)
            .and_then(|extra| extra.checked_add(NODE_BASE_BYTES))
        {
            Some(value) => (value, false),
            None => (u64::MAX, true),
        };
        let (nodes_bytes, nodes_saturated) = mul_usize(input.node_count, per_node);
        let (edges_bytes, edges_saturated) = mul_usize(input.edge_count, EDGE_BYTES);
        let (records_bytes, records_saturated) = mul_usize(input.record_count, RECORD_BYTES);
        let mut saturated =
            attrs_saturated || nodes_saturated || edges_saturated || records_saturated;
        let total_bytes =
            [nodes_bytes, edges_bytes, records_bytes]
                .iter()
                .fold(0u64, |acc, value| match acc.checked_add(*value) {
                    Some(sum) => sum,
                    None => {
                        saturated = true;
                        u64::MAX
                    }
                });
        MemoryEstimate {
            nodes_bytes,
            edges_bytes,
            records_bytes,
            total_bytes,
            saturated,
        }
    }

    /// Import papers from `content` in the given format. For
    /// [`PaperImportFormat::Csv`], `source_database` selects the alias
    /// registry (ignored for other formats).
    pub fn import_papers(
        &self,
        content: &str,
        format: PaperImportFormat,
        source_database: &str,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<ImportOutcome> {
        token.check()?;
        let (papers, report) = match format {
            PaperImportFormat::Ris => {
                bibsna_ingest::parse_ris(content, &self.config.limits, token, progress)?
            }
            PaperImportFormat::Bibtex => {
                bibsna_ingest::parse_bibtex(content, &self.config.limits, token, progress)?
            }
            PaperImportFormat::MedlineNbib => {
                bibsna_ingest::parse_medline_nbib(content, &self.config.limits, token, progress)?
            }
            PaperImportFormat::EndNoteTagged => {
                bibsna_ingest::parse_endnote_tagged(content, &self.config.limits, token, progress)?
            }
            PaperImportFormat::PubMedXml => bibsna_ingest::parse_pubmed_xml_cancellable(
                content,
                &self.config.limits,
                token,
                progress,
            )?,
            PaperImportFormat::EndNoteXml => bibsna_ingest::parse_endnote_xml_cancellable(
                content,
                &self.config.limits,
                token,
                progress,
            )?,
            PaperImportFormat::Csv => bibsna_ingest::parse_csv_bibliographic(
                content,
                source_database,
                &self.config.limits,
                token,
                progress,
            )?,
        };
        token.check()?;
        Ok(ImportOutcome { papers, report })
    }

    /// Import CSV with explicit source-column overrides. This is additive to
    /// [`BibSnaEngine::import_papers`], whose signature and alias behavior are
    /// unchanged. Unlisted columns use alias detection; `field = None` ignores
    /// a column. The returned report uses the established import schema.
    pub fn import_papers_with_mapping(
        &self,
        content: &str,
        source_database: &str,
        mapping: &[CsvColumnMapping],
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<ImportOutcome> {
        token.check()?;
        let (papers, report) = bibsna_ingest::parse_csv_bibliographic_with_mapping(
            content,
            source_database,
            mapping,
            &self.config.limits,
            token,
            progress,
        )?;
        token.check()?;
        Ok(ImportOutcome { papers, report })
    }

    /// Parse CSV and return a bounded preview with the resolved mapping. A
    /// `None` mapping requests automatic alias detection. The full input is
    /// resource-checked, while `papers` contains at most the requested number
    /// of records (maximum 1000).
    pub fn preview_csv_import(
        &self,
        content: &str,
        source_database: &str,
        mapping: Option<&[CsvColumnMapping]>,
        max_preview_rows: usize,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<CsvImportPreview> {
        token.check()?;
        let preview = bibsna_ingest::preview_csv_bibliographic(
            content,
            source_database,
            mapping,
            max_preview_rows,
            &self.config.limits,
            token,
            progress,
        )?;
        token.check()?;
        Ok(preview)
    }

    /// Structurally pseudonymize paper authors and, optionally, affiliations.
    /// The returned maps are private restoration data and must not be included
    /// in a public export. Other metadata can still identify an actor.
    pub fn anonymize_papers(
        &self,
        papers: &[PaperRecord],
        anonymize_affiliations: bool,
        token: &CancellationToken,
    ) -> Result<bibsna_stats::AnonymizationResult> {
        token.check()?;
        let result =
            bibsna_stats::anonymize_papers_cancellable(papers, anonymize_affiliations, token)?;
        token.check()?;
        Ok(result)
    }

    /// Progress-aware counterpart of [`BibSnaEngine::anonymize_papers`].
    /// Boundary events bracket the operation; the primitive still checks the
    /// token at record boundaries. FFI does not retain a UI progress listener.
    pub fn anonymize_papers_with_progress(
        &self,
        papers: &[PaperRecord],
        anonymize_affiliations: bool,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<bibsna_stats::AnonymizationResult> {
        emit_boundary_progress(
            progress,
            "anonymize-papers",
            "pseudonymize",
            0.0,
            "pseudonymizing paper labels",
        );
        let result = self.anonymize_papers(papers, anonymize_affiliations, token);
        if result.is_ok() {
            emit_boundary_progress(
                progress,
                "anonymize-papers",
                "pseudonymize",
                1.0,
                "paper labels pseudonymized",
            );
            token.check()?;
        }
        result
    }

    /// Restore labels with a private original-to-pseudonym map. This operation
    /// is only reversible for fields handled by the structural pseudonymizer.
    pub fn restore_papers(
        &self,
        papers: &[PaperRecord],
        author_map: &BTreeMap<String, String>,
        affiliation_map: &BTreeMap<String, String>,
        token: &CancellationToken,
    ) -> Result<Vec<PaperRecord>> {
        token.check()?;
        let restored =
            bibsna_stats::restore_papers_cancellable(papers, author_map, affiliation_map, token)?;
        token.check()?;
        Ok(restored)
    }

    /// Progress-aware counterpart of [`BibSnaEngine::restore_papers`], with
    /// boundary events and the same per-record cancellation checks.
    pub fn restore_papers_with_progress(
        &self,
        papers: &[PaperRecord],
        author_map: &BTreeMap<String, String>,
        affiliation_map: &BTreeMap<String, String>,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<Vec<PaperRecord>> {
        emit_boundary_progress(
            progress,
            "restore-papers",
            "restore",
            0.0,
            "restoring paper labels",
        );
        let result = self.restore_papers(papers, author_map, affiliation_map, token);
        if result.is_ok() {
            emit_boundary_progress(
                progress,
                "restore-papers",
                "restore",
                1.0,
                "paper labels restored",
            );
            token.check()?;
        }
        result
    }

    /// Produce a lossy, sharing-oriented paper export. Authors (and optionally
    /// affiliations) are pseudonymized; direct identifiers, titles, abstracts,
    /// raw metadata, URLs, references, and other potentially identifying
    /// fields are removed. Non-identifying bibliometric values such as year,
    /// language, and citation count are retained. This is not a claim of
    /// perfect anonymization: corpus structure and residual metadata can still
    /// identify actors. Private pseudonym maps are not returned.
    pub fn anonymized_papers_for_sharing(
        &self,
        papers: &[PaperRecord],
        anonymize_affiliations: bool,
        token: &CancellationToken,
    ) -> Result<Vec<PaperRecord>> {
        let result = self.anonymize_papers(papers, anonymize_affiliations, token)?;
        let mut output = result.papers;
        for (index, paper) in output.iter_mut().enumerate() {
            token.check()?;
            clear_sharing_identifiers(paper, index);
            if !anonymize_affiliations {
                paper.affiliations.clear();
            }
        }
        token.check()?;
        Ok(output)
    }

    /// Progress-aware counterpart of
    /// [`BibSnaEngine::anonymized_papers_for_sharing`]. The progress listener
    /// receives boundary events; no private restoration map is returned.
    pub fn anonymized_papers_for_sharing_with_progress(
        &self,
        papers: &[PaperRecord],
        anonymize_affiliations: bool,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<Vec<PaperRecord>> {
        emit_boundary_progress(
            progress,
            "anonymized-papers-sharing",
            "share",
            0.0,
            "preparing lossy sharing export",
        );
        let result = self.anonymized_papers_for_sharing(papers, anonymize_affiliations, token);
        if result.is_ok() {
            emit_boundary_progress(
                progress,
                "anonymized-papers-sharing",
                "share",
                1.0,
                "lossy sharing export ready",
            );
            token.check()?;
        }
        result
    }

    /// Import a graph from `content` in the given format.
    pub fn import_graph(
        &self,
        content: &str,
        format: GraphImportFormat,
    ) -> Result<GraphImportOutcome> {
        let (graph, warnings) = match format {
            GraphImportFormat::Gexf => bibsna_ingest::parse_gexf(content, &self.config.limits)?,
            GraphImportFormat::Graphml => {
                bibsna_ingest::parse_graphml(content, &self.config.limits)?
            }
            GraphImportFormat::Gml => bibsna_ingest::parse_gml(content, &self.config.limits)?,
            GraphImportFormat::Pajek => {
                bibsna_ingest::parse_pajek_net(content, &self.config.limits)?
            }
            GraphImportFormat::VosJson => {
                bibsna_ingest::parse_vosviewer_json(content, &self.config.limits)?
            }
            GraphImportFormat::VosMap => {
                bibsna_ingest::parse_vosviewer_map(content, &self.config.limits)?
            }
            GraphImportFormat::EdgeListCsv => {
                bibsna_ingest::parse_edge_list_csv(content, None, &self.config.limits)?
            }
            GraphImportFormat::NodeListCsv => {
                // Node lists carry attributes, not edges: import as an
                // edgeless graph, preserving file order.
                let (entries, warnings) =
                    bibsna_ingest::parse_node_list_csv(content, &self.config.limits)?;
                let mut builder = GraphBuilder::new(false);
                for e in &entries {
                    builder.add_node(e.id.clone(), e.label.clone());
                }
                let mut graph = builder.build();
                for (i, e) in entries.iter().enumerate() {
                    if let Some(node) = graph.nodes.get_mut(i) {
                        node.attributes.extend(e.attributes.clone());
                    }
                }
                (graph, warnings)
            }
        };
        Ok(GraphImportOutcome { graph, warnings })
    }

    /// Deduplicate papers (layered: identifiers → title+year → fuzzy).
    pub fn deduplicate_papers(
        &self,
        papers: Vec<PaperRecord>,
        config: &DedupConfig,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<DedupOutcome> {
        let (papers, audit) =
            bibsna_ingest::deduplicate(papers, config, &self.config.limits, token, progress)?;
        Ok(DedupOutcome { papers, audit })
    }

    /// Apply per-pair review decisions to the original records and a candidate
    /// audit. This is additive; [`BibSnaEngine::deduplicate_papers`] retains
    /// its original automatic merge behavior and signature.
    pub fn deduplicate_papers_with_decisions(
        &self,
        papers: Vec<PaperRecord>,
        audit: &[DedupAuditEntry],
        decisions: &[DedupPairDecision],
        config: &DedupConfig,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<DedupReviewOutcome> {
        let outcome = bibsna_ingest::deduplicate_with_decisions(
            papers,
            audit,
            decisions,
            config,
            &self.config.limits,
            token,
            progress,
        )?;
        Ok(outcome)
    }

    /// Build a bibliometric network of the requested kind.
    pub fn build_network(
        &self,
        papers: &[PaperRecord],
        kind: NetworkKind,
        config: &NetworkBuildConfig,
        token: &CancellationToken,
    ) -> Result<BuiltNetwork> {
        token.check()?;
        let built = match kind {
            NetworkKind::Coauthorship(entity) => {
                coauthorship_network(papers, entity, config, token)?
            }
            NetworkKind::KeywordCooccurrence(field) => {
                cooccurrence_network(papers, field, config, token)?
            }
            NetworkKind::Citation => citation_network(papers, config, token)?,
            NetworkKind::BibliographicCoupling => bibliographic_coupling(papers, config, token)?,
            NetworkKind::Cocitation(aspect) => cocitation_network(papers, aspect, config, token)?,
        };
        token.check()?;
        Ok(built)
    }

    /// Build a network while reporting boundary progress to Rust callers.
    /// The original [`BibSnaEngine::build_network`] signature remains unchanged.
    pub fn build_network_with_progress(
        &self,
        papers: &[PaperRecord],
        kind: NetworkKind,
        config: &NetworkBuildConfig,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<BuiltNetwork> {
        emit_boundary_progress(progress, "network", "build", 0.0, "building network");
        let result = self.build_network(papers, kind, config, token);
        if result.is_ok() {
            emit_boundary_progress(progress, "network", "build", 1.0, "network ready");
        }
        result
    }

    /// Project weighted bipartite edges onto their left-mode entities.
    ///
    /// Input records and unique left nodes are checked against the engine's
    /// resource limits before projection; the output graph is checked afterward.
    /// The returned graph is undirected and
    /// contains only left-mode nodes; right-mode entities are represented by
    /// each node's `bipartite_degree` attribute. Cancellation is checked during
    /// aggregation and pairwise similarity computation.
    pub fn bipartite_projection(
        &self,
        edges: &[BipartiteEdge],
        mode: ProjectionMode,
        token: &CancellationToken,
    ) -> Result<Graph> {
        token.check()?;
        self.config.limits.ensure_record_count(edges.len())?;

        let mut left_ids = BTreeSet::new();
        for (index, edge) in edges.iter().enumerate() {
            if index % 1024 == 0 {
                token.check()?;
            }
            self.config
                .limits
                .ensure_field_len(&edge.left, "bipartite left")?;
            self.config
                .limits
                .ensure_field_len(&edge.right, "bipartite right")?;
            left_ids.insert(edge.left.as_str());
        }
        self.config.limits.ensure_graph_size(left_ids.len(), 0)?;

        let graph = project_bipartite(edges, mode, token)?;
        self.config
            .limits
            .ensure_graph_size(graph.nodes.len(), graph.edges.len())?;
        token.check()?;
        Ok(graph)
    }

    /// Progress-aware counterpart of
    /// [`BibSnaEngine::bipartite_projection`]. Progress is reported at the
    /// operation boundaries; the synchronous primitive does not emit per-pair
    /// UI events.
    pub fn bipartite_projection_with_progress(
        &self,
        edges: &[BipartiteEdge],
        mode: ProjectionMode,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<Graph> {
        emit_boundary_progress(
            progress,
            "network",
            "bipartite-projection",
            0.0,
            "projecting bipartite network",
        );
        let result = self.bipartite_projection(edges, mode, token);
        if result.is_ok() {
            emit_boundary_progress(
                progress,
                "network",
                "bipartite-projection",
                1.0,
                "bipartite projection ready",
            );
            token.check()?;
        }
        result
    }

    /// Relevant terms (KL-divergence or TF-IDF fallback) for titles+abstracts.
    pub fn relevant_terms(
        &self,
        papers: &[PaperRecord],
        config: &bibsna_nlp::TermExtractionConfig,
        token: &CancellationToken,
    ) -> Result<Vec<bibsna_nlp::TermRelevance>> {
        token.check()?;
        let documents: Vec<String> = papers
            .iter()
            .map(|p| {
                format!(
                    "{} {}",
                    p.title.as_deref().unwrap_or(""),
                    p.abstract_text.as_deref().unwrap_or("")
                )
            })
            .collect();
        let terms = bibsna_nlp::extract_terms(&documents, config, token)?;
        let scores = bibsna_nlp::relevance_scores(&documents, &terms, config, token)?;
        let selected = bibsna_nlp::select_relevant_terms(&scores, config.top_fraction);
        token.check()?;
        Ok(selected)
    }

    /// Extract relevant terms while reporting boundary progress to Rust callers.
    pub fn relevant_terms_with_progress(
        &self,
        papers: &[PaperRecord],
        config: &bibsna_nlp::TermExtractionConfig,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<Vec<bibsna_nlp::TermRelevance>> {
        emit_boundary_progress(
            progress,
            "relevant-terms",
            "extract",
            0.0,
            "extracting terms",
        );
        let result = self.relevant_terms(papers, config, token);
        if result.is_ok() {
            emit_boundary_progress(progress, "relevant-terms", "extract", 1.0, "terms ready");
        }
        result
    }

    /// Term co-occurrence network from titles+abstracts, with optional
    /// thesaurus merging (VOSviewer-style).
    pub fn term_network(
        &self,
        papers: &[PaperRecord],
        config: &NetworkBuildConfig,
        nlp_config: &bibsna_nlp::TermExtractionConfig,
        thesaurus: Option<&Thesaurus>,
        token: &CancellationToken,
    ) -> Result<BuiltNetwork> {
        token.check()?;
        let mut terms_per_paper: Vec<Vec<String>> = Vec::with_capacity(papers.len());
        for p in papers {
            token.check()?;
            let text = format!(
                "{} {}",
                p.title.as_deref().unwrap_or(""),
                p.abstract_text.as_deref().unwrap_or("")
            );
            let mut terms: Vec<String> = bibsna_nlp::tokenize(&text)
                .into_iter()
                .filter(|t| !nlp_config.stopwords.contains(t))
                .collect();
            if let Some(ts) = thesaurus {
                terms = bibsna_nlp::apply_thesaurus(&terms, ts);
            }
            let mut unique: Vec<String> = Vec::new();
            for t in terms {
                if !unique.contains(&t) {
                    unique.push(t);
                }
            }
            terms_per_paper.push(unique);
        }
        let built = bibsna_netgen::term_cooccurrence_network(&terms_per_paper, config, token)?;
        token.check()?;
        Ok(built)
    }

    /// Build a term network while reporting boundary progress to Rust callers.
    pub fn term_network_with_progress(
        &self,
        papers: &[PaperRecord],
        config: &NetworkBuildConfig,
        nlp_config: &bibsna_nlp::TermExtractionConfig,
        thesaurus: Option<&Thesaurus>,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<BuiltNetwork> {
        emit_boundary_progress(
            progress,
            "term-network",
            "extract",
            0.0,
            "extracting terms per paper",
        );
        let result = self.term_network(papers, config, nlp_config, thesaurus, token);
        if result.is_ok() {
            emit_boundary_progress(progress, "term-network", "build", 1.0, "term network ready");
        }
        result
    }

    /// Compute a layout through the additive request API.
    ///
    /// Auto selection is explainable through `selection_reason`; callers can
    /// override it by supplying an explicit request. Radial alter–alter edges
    /// are display metadata and never modify the input graph.
    pub fn layout_graph(
        &self,
        graph: &Graph,
        request: &LayoutRequest,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<LayoutOutcome> {
        self.limits()
            .ensure_graph_size(graph.nodes.len(), graph.edges.len())?;
        token.check()?;
        if let LayoutRequest::Auto(context) = request {
            let selection = auto_select_layout(graph.nodes.len(), context);
            let seed = context.seed;
            let explicit = match selection.preset {
                LayoutPreset::Vos => LayoutRequest::Vos(VosParams {
                    seed,
                    ..VosParams::default()
                }),
                LayoutPreset::ForceAtlas2 => LayoutRequest::ForceAtlas2(ForceAtlas2Params {
                    seed,
                    ..ForceAtlas2Params::default()
                }),
                LayoutPreset::FruchtermanReingold => {
                    LayoutRequest::FruchtermanReingold(LayoutParams {
                        seed,
                        ..LayoutParams::default()
                    })
                }
                LayoutPreset::Radial => LayoutRequest::Radial(RadialParams::default()),
                LayoutPreset::Circular => LayoutRequest::Circular(CircularParams::default()),
            };
            let mut outcome = self.layout_graph(graph, &explicit, token, progress)?;
            outcome.selection_reason = Some(selection.reason);
            return Ok(outcome);
        }

        let (selected_preset, layout, alter_alter_edges) = match request {
            LayoutRequest::Vos(params) => (
                LayoutPreset::Vos,
                vos_mapping(graph, params, token, progress)?,
                Vec::new(),
            ),
            LayoutRequest::ForceAtlas2(params) => (
                LayoutPreset::ForceAtlas2,
                force_atlas2(graph, params, token, progress)?,
                Vec::new(),
            ),
            LayoutRequest::FruchtermanReingold(params) => (
                LayoutPreset::FruchtermanReingold,
                fruchterman_reingold(graph, params, token, progress)?,
                Vec::new(),
            ),
            LayoutRequest::Circular(params) => (
                LayoutPreset::Circular,
                circular_layout(graph, params, token, progress)?,
                Vec::new(),
            ),
            LayoutRequest::Radial(params) => {
                let outcome = radial_layout(graph, params, token, progress)?;
                (
                    LayoutPreset::Radial,
                    outcome.layout,
                    outcome.alter_alter_edges,
                )
            }
            LayoutRequest::Auto(_) => {
                return Err(CoreError::InvalidInput(
                    "auto layout request was not resolved".to_string(),
                ));
            }
        };
        token.check()?;
        Ok(LayoutOutcome {
            selected_preset,
            selection_reason: None,
            layout,
            alter_alter_edges,
        })
    }

    /// Analyze a graph: metrics, communities, layout, centralities.
    pub fn analyze_graph(
        &self,
        graph: &Graph,
        options: &AnalyzeOptions,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<AnalysisBundle> {
        let metrics = graph_metrics(
            graph,
            &GraphMetricParams {
                seed: options.seed,
                ..GraphMetricParams::default()
            },
            token,
        )?;
        token.check()?;
        let communities = louvain(graph, options.resolution, options.seed, token)?;
        token.check()?;
        let layout = match options.layout {
            LayoutKind::Vos => vos_mapping(
                graph,
                &VosParams {
                    seed: options.seed,
                    ..VosParams::default()
                },
                token,
                progress,
            )?,
            LayoutKind::ForceAtlas2 => force_atlas2(
                graph,
                &ForceAtlas2Params {
                    seed: options.seed,
                    ..ForceAtlas2Params::default()
                },
                token,
                progress,
            )?,
            LayoutKind::FruchtermanReingold => fruchterman_reingold(
                graph,
                &LayoutParams {
                    seed: options.seed,
                    ..LayoutParams::default()
                },
                token,
                progress,
            )?,
        };
        token.check()?;
        let degree = degree(graph, DegreeKind::Total)?;
        let pagerank =
            bibsna_algo::pagerank(graph, &bibsna_algo::PageRankParams::default(), token)?;
        let betweenness = self.run_in_pool(|| {
            betweenness(
                graph,
                &BetweennessParams {
                    sample_sources: if options.betweenness_exact {
                        None
                    } else {
                        Some(512)
                    },
                    seed: options.seed,
                    ..BetweennessParams::default()
                },
                token,
                progress,
            )
        })?;
        let closeness = closeness(graph)?;
        Ok(AnalysisBundle {
            metrics,
            communities,
            layout,
            degree,
            pagerank,
            betweenness,
            closeness,
        })
    }

    /// Breadth-first ego network within `max_hops` edges of `seed_id`.
    ///
    /// Directed graphs follow outgoing edges; undirected graphs follow both
    /// directions. The result always includes the seed and is an induced
    /// subgraph: original edges are retained when both endpoints are selected.
    /// Progress reports visited nodes; cancellation is checked between nodes.
    pub fn ego_network(
        &self,
        graph: &Graph,
        seed_id: &str,
        max_hops: usize,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<EgoNetwork> {
        let idx = IndexedGraph::build_cancellable(graph, token)?;
        let source = IndexedGraph::index_of(graph, seed_id)
            .ok_or_else(|| CoreError::InvalidInput(format!("unknown seed node: {seed_id}")))?;
        let adjacency = if idx.directed {
            &idx.out_adj
        } else {
            &idx.und_adj
        };
        let distances =
            IndexedGraph::bfs_tree_cancellable(adjacency, source, Some(max_hops), token, progress)?
                .0;
        let mut selected = vec![false; idx.n];
        for (index, distance) in distances.iter().enumerate() {
            if let Some(hops) = distance {
                selected[index] = *hops <= max_hops;
            }
        }
        token.check()?;
        let nodes = graph
            .nodes
            .iter()
            .enumerate()
            .filter(|(index, _)| selected[*index])
            .map(|(index, node)| EgoNode {
                index,
                id: node.id.clone(),
                label: node.label.clone(),
                hops: distances[index].unwrap_or(0),
            })
            .collect();
        let mut edges = Vec::new();
        for &(source, target, _) in &idx.edges {
            if selected[source] && selected[target] {
                edges.push(EgoEdge { source, target });
            }
        }
        Ok(EgoNetwork {
            nodes,
            edges,
            directed: idx.directed,
        })
    }

    /// Shortest path using unweighted hops (`weighted=false`) or edge costs
    /// (`weighted=true`). Directed graphs follow outgoing edges; undirected
    /// graphs follow both directions. Weighted traversal rejects negative edges.
    pub fn shortest_path(
        &self,
        graph: &Graph,
        source_id: &str,
        target_id: &str,
        weighted: bool,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<ShortestPath> {
        let idx = IndexedGraph::build_cancellable(graph, token)?;
        let source = IndexedGraph::index_of(graph, source_id)
            .ok_or_else(|| CoreError::InvalidInput(format!("unknown source node: {source_id}")))?;
        let target = IndexedGraph::index_of(graph, target_id)
            .ok_or_else(|| CoreError::InvalidInput(format!("unknown target node: {target_id}")))?;
        let adjacency = if idx.directed {
            &idx.out_adj
        } else {
            &idx.und_adj
        };
        let (distance, hops, path) = if weighted {
            if idx.edges.iter().any(|&(_, _, weight)| weight < 0.0) {
                return Err(CoreError::InvalidInput(
                    "weighted shortest path requires non-negative weights".to_string(),
                ));
            }
            let (distances, predecessors) =
                IndexedGraph::dijkstra_cancellable(adjacency, source, token, progress)?;
            let distance = distances[target];
            let path = if distance.is_some() {
                reconstruct_shortest_path(source, target, &predecessors).ok_or_else(|| {
                    CoreError::Algo(bibsna_algo::AlgoError::InvalidGraph(
                        "invalid shortest-path predecessor chain".to_string(),
                    ))
                })?
            } else {
                Vec::new()
            };
            let hops = distance.map(|_| path.len().saturating_sub(1));
            (distance, hops, path)
        } else {
            let (distances, predecessors) =
                IndexedGraph::bfs_tree_cancellable(adjacency, source, None, token, progress)?;
            let hops = distances[target];
            let path = if hops.is_some() {
                reconstruct_shortest_path(source, target, &predecessors).ok_or_else(|| {
                    CoreError::Algo(bibsna_algo::AlgoError::InvalidGraph(
                        "invalid shortest-path predecessor chain".to_string(),
                    ))
                })?
            } else {
                Vec::new()
            };
            (hops.map(|value| value as f64), hops, path)
        };
        token.check()?;
        let reachable = distance.is_some();
        let node_ids = path
            .iter()
            .map(|&index| graph.nodes[index].id.clone())
            .collect();
        Ok(ShortestPath {
            source: graph.nodes[source].id.clone(),
            target: graph.nodes[target].id.clone(),
            reachable,
            weighted,
            distance,
            hops,
            path,
            node_ids,
        })
    }

    /// Compute Callon centrality, density, and quadrants for a clustered graph.
    /// `assignment` must align with `graph.nodes`. The statistics primitive is
    /// synchronous, so progress and cancellation are checked at its boundaries.
    pub fn callon_themes(
        &self,
        graph: &Graph,
        assignment: &[u32],
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<Vec<ThemeMetrics>> {
        token.check()?;
        emit_boundary_progress(progress, "statistics", "callon", 0.0, "computing themes");
        let themes = compute_callon_themes(graph, assignment)?;
        token.check()?;
        emit_boundary_progress(progress, "statistics", "callon", 1.0, "themes ready");
        Ok(themes)
    }

    /// Detect Kleinberg bursts in strictly increasing yearly counts.
    /// Progress and cancellation are checked at the primitive boundaries.
    pub fn detect_bursts(
        &self,
        years: &[i32],
        counts: &[u64],
        scale: f64,
        gamma: f64,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<Vec<Burst>> {
        token.check()?;
        emit_boundary_progress(progress, "statistics", "bursts", 0.0, "detecting bursts");
        let bursts = compute_bursts(years, counts, scale, gamma)?;
        token.check()?;
        emit_boundary_progress(progress, "statistics", "bursts", 1.0, "bursts ready");
        Ok(bursts)
    }

    /// Rank trend topics from per-term occurrence years.
    /// Progress and cancellation are checked at the wrapper boundaries.
    pub fn trend_topics(
        &self,
        term_years: &[(String, Vec<i32>)],
        corpus_end_year: i32,
        top_n: usize,
        min_total: usize,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<Vec<TrendTopic>> {
        token.check()?;
        emit_boundary_progress(progress, "statistics", "trends", 0.0, "ranking topics");
        let topics = rank_trend_topics(term_years, corpus_end_year, top_n, min_total);
        token.check()?;
        emit_boundary_progress(progress, "statistics", "trends", 1.0, "topics ready");
        Ok(topics)
    }

    /// Detect communities with the simplified Leiden algorithm.
    /// Token checkpoints cover node moves and pass/level progress is emitted
    /// through `ProgressCallback` when supplied.
    pub fn leiden(
        &self,
        graph: &Graph,
        resolution: f64,
        seed: u64,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<Communities> {
        let communities = leiden_with_progress(graph, resolution, seed, token, progress)?;
        Ok(communities)
    }

    /// Validate an OpenAlex OQL query through the free validation endpoint.
    /// The optional UI-provided API key is used only for this call's HTTP
    /// header and is never retained by the engine.
    pub fn validate_oql(
        &self,
        query: &str,
        api_key: Option<&str>,
        token: &CancellationToken,
    ) -> Result<String> {
        token.check()?;
        Ok(self.openalex_client(api_key).validate_oql(query, token)?)
    }

    /// Execute one OpenAlex OQL page. The returned paper list includes
    /// `partial`, page count, and total count metadata. Progress is emitted at
    /// the request boundaries; cursor continuation is a separate call.
    #[allow(clippy::too_many_arguments)]
    pub fn execute_oql(
        &self,
        query: &str,
        per_page: usize,
        cursor: Option<&str>,
        api_key: Option<&str>,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<OpenAlexFetchOutcome> {
        token.check()?;
        emit_boundary_progress(progress, "openalex-oql", "execute", 0.0, "executing query");
        let outcome = self.openalex_client(api_key).execute_oql(
            query,
            per_page,
            cursor,
            &self.config.limits,
            token,
        )?;
        token.check()?;
        emit_boundary_progress(progress, "openalex-oql", "execute", 1.0, "query complete");
        Ok(outcome)
    }

    /// Search OpenAlex works with cursor pagination. `max_records` is checked
    /// against the engine's record limit; progress is reported after each
    /// fetched page and cancellation is checked between requests.
    #[allow(clippy::too_many_arguments)]
    pub fn search_works(
        &self,
        search: Option<&str>,
        filter: Option<&str>,
        per_page: usize,
        max_records: usize,
        api_key: Option<&str>,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<OpenAlexFetchOutcome> {
        token.check()?;
        self.config.limits.ensure_record_count(max_records)?;
        let outcome = self.openalex_client(api_key).search_works(
            search,
            filter,
            per_page,
            max_records,
            &self.config.limits,
            token,
            progress,
        )?;
        token.check()?;
        Ok(outcome)
    }

    /// Indices (in graph order) of nodes inside `bounds`.
    pub fn viewport_nodes(positions: &[(f64, f64)], bounds: &ViewportBounds) -> Vec<usize> {
        positions
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.0.is_finite()
                    && p.1.is_finite()
                    && p.0 >= bounds.min_x
                    && p.0 <= bounds.max_x
                    && p.1 >= bounds.min_y
                    && p.1 <= bounds.max_y
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Build a deterministic flat viewport buffer with stable source mappings.
    pub fn viewport_query(
        graph: &Graph,
        positions: &[(f64, f64)],
        options: &crate::viewport::ViewportQueryOptions,
    ) -> Result<crate::viewport::ViewportBuffer> {
        crate::viewport::query(graph, positions, options)
    }

    /// Export a graph in the requested format.
    pub fn export_graph(&self, graph: &Graph, format: GraphExportFormat) -> Result<String> {
        Ok(export_graph(graph, format)?)
    }

    /// Export VOSviewer `.map` node items using node attributes for layout and
    /// clusters. This is additive; the existing `export_graph` enum and its
    /// exhaustive downstream matches are intentionally unchanged.
    pub fn export_vosviewer_map(&self, graph: &Graph) -> Result<String> {
        self.export_vosviewer_map_with_layout(graph, None, None, &CancellationToken::new(), &None)
    }

    /// Export VOSviewer `.map` node items with optional analysis layout and
    /// cluster assignments. Positions and clusters, when supplied, must align
    /// with `graph.nodes`; explicit values override the corresponding attrs.
    /// The operation enforces engine resource limits and cooperative
    /// cancellation and emits boundary progress for Rust callers.
    pub fn export_vosviewer_map_with_layout(
        &self,
        graph: &Graph,
        positions: Option<&[(f64, f64)]>,
        clusters: Option<&[u32]>,
        token: &CancellationToken,
        progress: &Option<ProgressCallback>,
    ) -> Result<String> {
        token.check()?;
        self.config
            .limits
            .ensure_graph_size(graph.nodes.len(), graph.edges.len())?;
        for (index, node) in graph.nodes.iter().enumerate() {
            if index % 256 == 0 {
                token.check()?;
            }
            self.config.limits.ensure_field_len(&node.id, "node id")?;
            self.config
                .limits
                .ensure_field_len(&node.label, "node label")?;
            for (name, value) in &node.attributes {
                self.config
                    .limits
                    .ensure_field_len(name, "attribute name")?;
                self.config
                    .limits
                    .ensure_field_len(&value.as_text(), "attribute value")?;
            }
        }
        emit_boundary_progress(
            progress,
            "export",
            "vos-map",
            0.0,
            "VOSviewer map export started",
        );
        let text = render_vosviewer_map_cancellable(graph, positions, clusters, token)?;
        token.check()?;
        emit_boundary_progress(
            progress,
            "export",
            "vos-map",
            1.0,
            "VOSviewer map export ready",
        );
        token.check()?;
        Ok(text)
    }

    /// Export a neutral `papers.json` array.
    pub fn export_papers_json(&self, papers: &[PaperRecord]) -> Result<String> {
        crate::export::papers_json(papers)
    }

    /// Build a neutral snapshot from an analysis result and its options.
    ///
    /// `network_parameters` is optional because an existing graph need not
    /// have been built by `bibsna-netgen`.
    pub fn network_snapshot(
        &self,
        graph: &Graph,
        bundle: &AnalysisBundle,
        options: &AnalyzeOptions,
        network_parameters: Option<&NetworkBuildConfig>,
    ) -> Result<crate::export::NetworkSnapshot> {
        let layout = match options.layout {
            LayoutKind::Vos => "vos",
            LayoutKind::ForceAtlas2 => "force_atlas2",
            LayoutKind::FruchtermanReingold => "fruchterman_reingold",
        };
        let parameters = crate::export::SnapshotParameters {
            seed: options.seed,
            layout: layout.to_string(),
            resolution: options.resolution,
            betweenness_exact: options.betweenness_exact,
            network: network_parameters.cloned(),
        };
        crate::export::NetworkSnapshot::from_parts(
            graph.clone(),
            &bundle.layout.positions,
            &bundle.communities.assignment,
            parameters,
        )
    }

    /// Validate and export a neutral `network_snapshot.json` document.
    pub fn export_network_snapshot_json(
        &self,
        snapshot: &crate::export::NetworkSnapshot,
    ) -> Result<String> {
        crate::export::network_snapshot_json(snapshot)
    }

    /// Render a network map (SVG/PDF/PNG bytes).
    ///
    /// `positions` must align with `graph.nodes`; `clusters` and
    /// `weights` are optional per-node vectors of the same length.
    pub fn render_map(
        &self,
        graph: &Graph,
        positions: &[(f64, f64)],
        clusters: Option<&[u32]>,
        weights: Option<&[f64]>,
        format: MapFormat,
    ) -> Result<Vec<u8>> {
        let bytes = match format {
            MapFormat::Svg => {
                render_svg(graph, positions, clusters, weights, &SvgOptions::default())?
                    .into_bytes()
            }
            MapFormat::Pdf => {
                render_pdf(graph, positions, clusters, weights, &PdfOptions::default())?
            }
            MapFormat::Png => {
                render_png(graph, positions, clusters, weights, &PngOptions::default())?
            }
        };
        Ok(bytes)
    }

    /// Render a map at an explicit DPI. DPI scaling is currently supported
    /// for PNG; SVG and PDF retain their vector semantics.
    pub fn render_map_with_dpi(
        &self,
        graph: &Graph,
        positions: &[(f64, f64)],
        clusters: Option<&[u32]>,
        weights: Option<&[f64]>,
        format: MapFormat,
        dpi: f64,
    ) -> Result<Vec<u8>> {
        match format {
            MapFormat::Png => Ok(render_png_with_dpi(
                graph,
                positions,
                clusters,
                weights,
                &PngOptions::default(),
                dpi,
            )?),
            _ => Err(CoreError::InvalidInput(
                "explicit DPI is supported only for PNG".to_string(),
            )),
        }
    }

    /// Corpus statistics: h/g/m indices plus best-effort Bradford and
    /// Lotka fits (`None` when the corpus cannot support a fit).
    pub fn corpus_statistics(&self, papers: &[PaperRecord], current_year: i32) -> CorpusStatistics {
        let indices = bibsna_stats::publication_indices(papers, current_year);
        let authors: BTreeSet<&str> = papers
            .iter()
            .flat_map(|p| p.authors.iter().map(String::as_str))
            .collect();
        let sources: BTreeSet<&str> = papers.iter().filter_map(|p| p.source.as_deref()).collect();
        let years: Vec<i32> = papers.iter().filter_map(|p| p.publication_year).collect();
        let year_range = match (years.iter().min(), years.iter().max()) {
            (Some(&a), Some(&b)) => Some((a, b)),
            _ => None,
        };
        CorpusStatistics {
            indices,
            bradford: bibsna_stats::bradford(papers).ok(),
            lotka: bibsna_stats::lotka(papers).ok(),
            author_count: authors.len(),
            source_count: sources.len(),
            year_range,
        }
    }

    /// Deterministic self-check (master §18): SQLite gate, FTS5
    /// availability + integrity, metric invariants, community detection,
    /// layout finiteness, RNG determinism. Never panics; failures are
    /// reported per check.
    pub fn self_check(&self) -> SelfCheckReport {
        let token = CancellationToken::new();
        let mut checks: Vec<CheckResult> = Vec::new();

        // 1) Bundled SQLite >= 3.54.1 (RUSTSEC-2026-0459).
        let version_string = self.sqlite_version();
        let sqlite_detail = format!("bundled SQLite {version_string} (minimum 3.54.1)");
        let sqlite_passed = parse_version_tuple(&version_string)
            .map(|v| v >= MIN_SQLITE)
            .unwrap_or(false);
        checks.push(CheckResult {
            name: "sqlite_version".to_string(),
            passed: sqlite_passed,
            detail: sqlite_detail,
        });

        // 2) RNG determinism.
        let rng_ok = {
            let mut a = Rng::new(42);
            let mut b = Rng::new(42);
            (0..16).all(|_| a.next_u64() == b.next_u64())
        };
        checks.push(CheckResult {
            name: "rng_determinism".to_string(),
            passed: rng_ok,
            detail: "SplitMix64→xoshiro256** streams identical for seed 42".to_string(),
        });

        // 3) Triangle transitivity == 1 and diameter == 1.
        let triangle_ok = (|| -> std::result::Result<(), String> {
            let mut b = GraphBuilder::new(false);
            for id in ["a", "b", "c"] {
                b.add_node(id, id);
            }
            for &(u, v) in &[("a", "b"), ("b", "c"), ("c", "a")] {
                b.add_edge(GraphEdge::new(u, v, 1.0))
                    .map_err(|e| e.to_string())?;
            }
            let g = b.build();
            let m = graph_metrics(&g, &GraphMetricParams::default(), &token)
                .map_err(|e| e.to_string())?;
            let t = m.transitivity.value.unwrap_or(f64::NAN);
            let d = m.diameter.value.unwrap_or(f64::NAN);
            if (t - 1.0).abs() < 1e-12 && (d - 1.0).abs() < 1e-12 {
                Ok(())
            } else {
                Err(format!("transitivity={t} diameter={d}"))
            }
        })();
        checks.push(match triangle_ok {
            Ok(()) => CheckResult {
                name: "metrics_triangle".to_string(),
                passed: true,
                detail: "transitivity=1 diameter=1 on K3".to_string(),
            },
            Err(detail) => CheckResult {
                name: "metrics_triangle".to_string(),
                passed: false,
                detail,
            },
        });

        // 4) Louvain separates two triangles joined by a weak bridge.
        let community_ok = (|| -> std::result::Result<(), String> {
            let mut b = GraphBuilder::new(false);
            for id in ["a", "b", "c", "d", "e", "f"] {
                b.add_node(id, id);
            }
            for &(u, v, w) in &[
                ("a", "b", 1.0),
                ("b", "c", 1.0),
                ("c", "a", 1.0),
                ("d", "e", 1.0),
                ("e", "f", 1.0),
                ("f", "d", 1.0),
                ("c", "d", 0.05),
            ] {
                b.add_edge(GraphEdge::new(u, v, w))
                    .map_err(|e| e.to_string())?;
            }
            let g = b.build();
            let c = louvain(&g, 1.0, 42, &token).map_err(|e| e.to_string())?;
            if c.count == 2 {
                Ok(())
            } else {
                Err(format!("expected 2 communities, got {}", c.count))
            }
        })();
        checks.push(match community_ok {
            Ok(()) => CheckResult {
                name: "communities_louvain".to_string(),
                passed: true,
                detail: "2 communities on two-triangle bridge fixture".to_string(),
            },
            Err(detail) => CheckResult {
                name: "communities_louvain".to_string(),
                passed: false,
                detail,
            },
        });

        // 5) VOS layout produces finite positions.
        let layout_ok = (|| -> std::result::Result<(), String> {
            let mut b = GraphBuilder::new(false);
            for id in ["a", "b", "c", "d"] {
                b.add_node(id, id);
            }
            for &(u, v) in &[("a", "b"), ("b", "c"), ("c", "d")] {
                b.add_edge(GraphEdge::new(u, v, 1.0))
                    .map_err(|e| e.to_string())?;
            }
            let g = b.build();
            let lay =
                vos_mapping(&g, &VosParams::default(), &token, &None).map_err(|e| e.to_string())?;
            if lay.positions.len() == 4
                && lay
                    .positions
                    .iter()
                    .all(|p| p.0.is_finite() && p.1.is_finite())
            {
                Ok(())
            } else {
                Err("non-finite or incomplete VOS positions".to_string())
            }
        })();
        checks.push(match layout_ok {
            Ok(()) => CheckResult {
                name: "layout_vos".to_string(),
                passed: true,
                detail: "finite VOS positions on path fixture".to_string(),
            },
            Err(detail) => CheckResult {
                name: "layout_vos".to_string(),
                passed: false,
                detail,
            },
        });

        // 6) Bundled SQLite offers FTS5 and a fresh database passes
        // integrity_check (contract §11).
        let fts5_ok = (|| -> std::result::Result<(), String> {
            let db = bibsna_db::BibSnaDb::open_in_memory().map_err(|e| e.to_string())?;
            if !db.fts5_available() {
                return Err("FTS5 module not available in bundled SQLite".to_string());
            }
            if db.schema_version().map_err(|e| e.to_string())? != bibsna_db::SCHEMA_VERSION {
                return Err("unexpected schema version after migration".to_string());
            }
            let findings = db.integrity_check().map_err(|e| e.to_string())?;
            if findings.is_empty() {
                Ok(())
            } else {
                Err(format!("integrity findings: {findings:?}"))
            }
        })();
        checks.push(match fts5_ok {
            Ok(()) => CheckResult {
                name: "sqlite_fts5".to_string(),
                passed: true,
                detail: format!(
                    "FTS5 available, schema v{} migrated, integrity_check clean",
                    bibsna_db::SCHEMA_VERSION
                ),
            },
            Err(detail) => CheckResult {
                name: "sqlite_fts5".to_string(),
                passed: false,
                detail,
            },
        });

        let passed = checks.iter().all(|c| c.passed);
        SelfCheckReport {
            passed,
            sqlite_version: version_string,
            checks,
        }
    }
}

/// Parse the leading `X.Y.Z` numeric tuple of a version-ish string.
fn parse_version_tuple(s: &str) -> Option<(u32, u32, u32)> {
    let mut parts = [0u32; 3];
    let mut count = 0usize;
    for segment in s.split('.') {
        if count == 3 {
            break;
        }
        let digits: String = segment.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            if count == 0 {
                continue;
            }
            break;
        }
        parts[count] = digits.parse().ok()?;
        count += 1;
    }
    if count == 3 {
        Some((parts[0], parts[1], parts[2]))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(id: &str, title: &str, authors: &[&str], year: i32) -> PaperRecord {
        let mut p = PaperRecord::new(id);
        p.title = Some(title.to_string());
        p.authors = authors.iter().map(|s| s.to_string()).collect();
        p.publication_year = Some(year);
        p
    }

    fn path_test_graph() -> Graph {
        let mut builder = GraphBuilder::new(false);
        for id in ["a", "b", "c", "d", "isolated"] {
            builder.add_node(id, id);
        }
        for (source, target, weight) in [
            ("a", "b", 5.0),
            ("a", "c", 1.0),
            ("c", "b", 1.0),
            ("c", "d", 1.0),
        ] {
            builder
                .add_edge(GraphEdge::new(source, target, weight))
                .expect("valid test edge");
        }
        builder.build()
    }

    #[test]
    fn self_check_passes() {
        let engine = BibSnaEngine::new();
        let report = engine.self_check();
        assert!(report.passed, "{report:?}");
        assert_eq!(report.checks.len(), 6);
    }

    #[test]
    fn estimate_memory_checked_and_saturating() {
        let engine = BibSnaEngine::new();
        let estimate = engine.estimate_memory(&MemoryEstimateInput {
            node_count: 10,
            edge_count: 20,
            record_count: 5,
            avg_attributes_per_node: 2,
        });
        assert_eq!(estimate.nodes_bytes, 10 * (192 + 2 * 48));
        assert_eq!(estimate.edges_bytes, 20 * 112);
        assert_eq!(estimate.records_bytes, 5 * 3072);
        assert_eq!(
            estimate.total_bytes,
            estimate.nodes_bytes + estimate.edges_bytes + estimate.records_bytes
        );
        assert!(!estimate.saturated);

        let huge = engine.estimate_memory(&MemoryEstimateInput {
            node_count: usize::MAX,
            edge_count: usize::MAX,
            record_count: usize::MAX,
            avg_attributes_per_node: usize::MAX,
        });
        assert!(huge.saturated);
        assert_eq!(huge.total_bytes, u64::MAX);
    }

    #[test]
    fn import_ris_and_dedup() {
        let engine = BibSnaEngine::new();
        let ris = "TY  - JOUR\nTI  - Deep Learning Revisited\nAU  - Smith, John\nPY  - 2020\nER  - \n\
                   TY  - JOUR\nTI  - Deep Learning Revisited\nAU  - Smith, John\nPY  - 2020\nER  - \n";
        let token = CancellationToken::new();
        let imported = engine
            .import_papers(ris, PaperImportFormat::Ris, "", &token, &None)
            .expect("import");
        assert_eq!(imported.papers.len(), 2, "{:?}", imported.report);
        let deduped = engine
            .deduplicate_papers(imported.papers, &DedupConfig::default(), &token, &None)
            .expect("dedup");
        assert_eq!(deduped.papers.len(), 1);
        assert_eq!(deduped.audit.len(), 1);
    }

    #[test]
    fn paper_import_rejects_pre_cancelled_token_for_every_format() {
        let engine = BibSnaEngine::new();
        let token = CancellationToken::new();
        token.cancel();
        for format in [
            PaperImportFormat::Ris,
            PaperImportFormat::Bibtex,
            PaperImportFormat::MedlineNbib,
            PaperImportFormat::EndNoteTagged,
            PaperImportFormat::PubMedXml,
            PaperImportFormat::EndNoteXml,
            PaperImportFormat::Csv,
        ] {
            let result = engine.import_papers("", format, "", &token, &None);
            assert!(
                matches!(
                    result,
                    Err(CoreError::Model(bibsna_model::ModelError::Cancelled))
                ),
                "format {format:?} must honour pre-cancellation"
            );
        }
    }

    #[test]
    fn paper_import_progress_can_cancel_during_import() {
        let engine = BibSnaEngine::new();
        for (kind, content) in [
            (
                PaperImportFormat::PubMedXml,
                "<PubmedArticleSet><PubmedArticle><MedlineCitation><Article><ArticleTitle>Title</ArticleTitle></Article></MedlineCitation></PubmedArticle></PubmedArticleSet>",
            ),
            (
                PaperImportFormat::EndNoteXml,
                "<xml><records><Record><Titles><Title>Title</Title></Titles></Record></records></xml>",
            ),
            (PaperImportFormat::Csv, "Title,DOI\nTitle,10.1000/abc\n"),
        ] {
            let token = CancellationToken::new();
            let canceller = token.clone();
            let progress: Option<ProgressCallback> =
                Some(std::sync::Arc::new(move |_| canceller.cancel()));
            let result = engine.import_papers(content, kind, "scopus", &token, &progress);
            assert!(
                matches!(
                    result,
                    Err(CoreError::Ingest(bibsna_ingest::IngestError::Cancelled))
                        | Err(CoreError::Model(bibsna_model::ModelError::Cancelled))
                ),
                "format {kind:?} must honour mid-import cancellation"
            );
        }
    }

    #[test]
    fn paper_privacy_progress_variants_emit_boundaries() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };

        let engine = BibSnaEngine::new();
        let papers = vec![paper("p1", "Sensitive", &["Ada"], 2024)];
        let token = CancellationToken::new();
        let events = Arc::new(AtomicUsize::new(0));
        let progress: Option<ProgressCallback> = {
            let events = Arc::clone(&events);
            Some(Arc::new(move |_| {
                events.fetch_add(1, Ordering::SeqCst);
            }))
        };
        let anonymized = engine
            .anonymize_papers_with_progress(&papers, true, &token, &progress)
            .expect("anonymize with progress");
        let restored = engine
            .restore_papers_with_progress(
                &anonymized.papers,
                &anonymized.author_map,
                &anonymized.affiliation_map,
                &token,
                &progress,
            )
            .expect("restore with progress");
        let shared = engine
            .anonymized_papers_for_sharing_with_progress(&papers, true, &token, &progress)
            .expect("sharing with progress");
        assert_eq!(restored[0].authors, papers[0].authors);
        assert_eq!(shared[0].id, "Paper_001");
        assert_eq!(events.load(Ordering::SeqCst), 6);
    }

    #[test]
    fn build_and_analyze_network() {
        let engine = BibSnaEngine::new();
        let papers = vec![
            paper("p1", "Alpha", &["Ada", "Ben"], 2020),
            paper("p2", "Beta", &["Ada", "Cid"], 2021),
        ];
        let config = NetworkBuildConfig::default();
        let token = CancellationToken::new();
        let built = engine
            .build_network(
                &papers,
                NetworkKind::Coauthorship(CoauthorshipEntity::Authors),
                &config,
                &token,
            )
            .expect("network");
        let ids: Vec<&str> = built.graph.nodes.iter().map(|n| n.id.as_str()).collect();
        assert!(ids.contains(&"Ada"), "{ids:?}");
        let options = AnalyzeOptions::default();
        let bundle = engine
            .analyze_graph(&built.graph, &options, &token, &None)
            .expect("analyze");
        assert_eq!(bundle.layout.positions.len(), built.graph.nodes.len());
        assert_eq!(bundle.pagerank.len(), built.graph.nodes.len());
        assert!((bundle.pagerank.iter().sum::<f64>() - 1.0).abs() < 1e-6);
        let snapshot = engine
            .network_snapshot(&built.graph, &bundle, &options, Some(&config))
            .expect("network snapshot");
        let snapshot_json = engine
            .export_network_snapshot_json(&snapshot)
            .expect("snapshot json");
        let decoded =
            crate::export::NetworkSnapshot::from_json(&snapshot_json).expect("snapshot round trip");
        assert_eq!(decoded.graph.nodes.len(), built.graph.nodes.len());
        assert_eq!(decoded.node_id_to_cluster_id.len(), built.graph.nodes.len());
    }

    #[test]
    fn paper_network_progress_variants_preserve_results() {
        let engine = BibSnaEngine::new();
        let papers = vec![
            paper("p1", "Alpha graph", &["Ada", "Ben"], 2020),
            paper("p2", "Beta networks", &["Ada", "Cid"], 2021),
        ];
        let config = NetworkBuildConfig::default();
        let nlp_config = bibsna_nlp::TermExtractionConfig::default();
        let token = CancellationToken::new();
        let events = std::sync::Arc::new(std::sync::Mutex::new(
            Vec::<bibsna_model::ProgressEvent>::new(),
        ));
        let sink = std::sync::Arc::clone(&events);
        let progress: Option<ProgressCallback> = Some(std::sync::Arc::new(move |event| {
            if let Ok(mut events) = sink.lock() {
                events.push(event);
            }
        }));

        let built = engine
            .build_network_with_progress(
                &papers,
                NetworkKind::Coauthorship(CoauthorshipEntity::Authors),
                &config,
                &token,
                &progress,
            )
            .expect("progress network");
        let decoded: BuiltNetwork =
            serde_json::from_str(&serde_json::to_string(&built).expect("built json"))
                .expect("built round trip");
        assert_eq!(decoded.graph.nodes.len(), built.graph.nodes.len());

        engine
            .term_network_with_progress(&papers, &config, &nlp_config, None, &token, &progress)
            .expect("progress term network");
        let terms = engine
            .relevant_terms_with_progress(&papers, &nlp_config, &token, &progress)
            .expect("progress relevant terms");
        assert!(!terms.is_empty());
        let events = events.lock().expect("progress lock");
        assert!(events.iter().any(|event| event.fraction == 0.0));
        assert!(events.iter().any(|event| event.fraction == 1.0));
        drop(events);

        token.cancel();
        let cancelled = engine
            .build_network_with_progress(
                &papers,
                NetworkKind::Coauthorship(CoauthorshipEntity::Authors),
                &config,
                &token,
                &None,
            )
            .expect_err("pre-cancelled network");
        assert!(matches!(
            cancelled,
            CoreError::Netgen(bibsna_netgen::NetgenError::Cancelled)
                | CoreError::Model(bibsna_model::ModelError::Cancelled)
        ));

        let cancelled = engine
            .term_network(&papers, &config, &nlp_config, None, &token)
            .expect_err("pre-cancelled term network");
        assert!(matches!(
            cancelled,
            CoreError::Netgen(bibsna_netgen::NetgenError::Cancelled)
                | CoreError::Nlp(bibsna_nlp::NlpError::Cancelled)
                | CoreError::Model(bibsna_model::ModelError::Cancelled)
        ));
        let cancelled = engine
            .relevant_terms(&papers, &nlp_config, &token)
            .expect_err("pre-cancelled relevant terms");
        assert!(matches!(
            cancelled,
            CoreError::Nlp(bibsna_nlp::NlpError::Cancelled)
                | CoreError::Model(bibsna_model::ModelError::Cancelled)
        ));

        let empty: &[PaperRecord] = &[];
        let cancelled = engine
            .build_network(
                empty,
                NetworkKind::Coauthorship(CoauthorshipEntity::Authors),
                &config,
                &token,
            )
            .expect_err("pre-cancelled empty network");
        assert!(matches!(
            cancelled,
            CoreError::Netgen(bibsna_netgen::NetgenError::Cancelled)
                | CoreError::Model(bibsna_model::ModelError::Cancelled)
        ));
        let cancelled = engine
            .term_network(empty, &config, &nlp_config, None, &token)
            .expect_err("pre-cancelled empty term network");
        assert!(matches!(
            cancelled,
            CoreError::Netgen(bibsna_netgen::NetgenError::Cancelled)
                | CoreError::Model(bibsna_model::ModelError::Cancelled)
        ));
        let cancelled = engine
            .relevant_terms(empty, &nlp_config, &token)
            .expect_err("pre-cancelled empty relevant terms");
        assert!(matches!(
            cancelled,
            CoreError::Nlp(bibsna_nlp::NlpError::Cancelled)
                | CoreError::Model(bibsna_model::ModelError::Cancelled)
        ));
    }

    #[test]
    fn paper_json_schema_is_stable() {
        // Pin the paper-list JSON schema (core-api-spec §9.1): every
        // field is always present; unknown values are null / [] / {}
        // rather than omitted keys. Analysis/statistics envelopes are
        // pinned at the FFI layer (their wire format is built there).
        let bare = PaperRecord::new("bare");
        let bare_json = serde_json::to_value(&bare).expect("paper json");
        assert_eq!(bare_json["id"], "bare");
        assert!(bare_json["doi"].is_null());
        assert!(bare_json["raw_metadata"].is_null());
        assert!(!bare_json
            .as_object()
            .expect("paper object")
            .contains_key("raw_references"));
        assert_eq!(bare_json["authors"], serde_json::json!([]));
        assert_eq!(bare_json["extra_identifiers"], serde_json::json!({}));
        for key in [
            "title",
            "abstract_text",
            "publication_year",
            "publication_date",
            "document_type",
            "authors",
            "affiliations",
            "corresponding_author",
            "source",
            "publisher",
            "volume",
            "issue",
            "pages",
            "doi",
            "issn",
            "isbn",
            "pmid",
            "pmcid",
            "openalex_id",
            "scopus_eid",
            "wos_id",
            "dimensions_id",
            "lens_id",
            "extra_identifiers",
            "author_keywords",
            "index_keywords",
            "references",
            "cited_by_count",
            "language",
            "countries",
            "funding",
            "url",
            "source_database",
            "import_timestamp",
            "raw_metadata",
        ] {
            assert!(bare_json.get(key).is_some(), "missing paper field {key}");
        }
    }

    #[test]
    fn ego_network_and_shortest_path_are_deterministic() {
        let engine = BibSnaEngine::new();
        let graph = path_test_graph();
        let token = CancellationToken::new();
        let events = std::sync::Arc::new(std::sync::Mutex::new(
            Vec::<bibsna_model::ProgressEvent>::new(),
        ));
        let sink = std::sync::Arc::clone(&events);
        let progress: Option<ProgressCallback> = Some(std::sync::Arc::new(move |event| {
            if let Ok(mut events) = sink.lock() {
                events.push(event);
            }
        }));
        let ego = engine
            .ego_network(&graph, "a", 1, &token, &progress)
            .expect("ego network");
        assert_eq!(
            ego.nodes
                .iter()
                .map(|node| node.id.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b", "c"]
        );
        assert_eq!(ego.edges.len(), 3, "induced edges include c-b");
        assert!(!events.lock().expect("progress lock").is_empty());

        let unweighted = engine
            .shortest_path(&graph, "a", "d", false, &token, &None)
            .expect("unweighted path");
        assert!(unweighted.reachable);
        assert_eq!(unweighted.node_ids, vec!["a", "c", "d"]);
        assert_eq!(unweighted.hops, Some(2));
        assert_eq!(unweighted.distance, Some(2.0));

        let weighted = engine
            .shortest_path(&graph, "a", "b", true, &token, &None)
            .expect("weighted path");
        assert_eq!(weighted.node_ids, vec!["a", "c", "b"]);
        assert_eq!(weighted.distance, Some(2.0));
        assert_eq!(weighted.hops, Some(2));

        let disconnected = engine
            .shortest_path(&graph, "a", "isolated", false, &token, &None)
            .expect("disconnected query is not an error");
        assert!(!disconnected.reachable);
        assert!(disconnected.path.is_empty());
        assert_eq!(disconnected.distance, None);

        let mut directed_builder = GraphBuilder::new(true);
        for id in ["a", "b"] {
            directed_builder.add_node(id, id);
        }
        directed_builder
            .add_edge(GraphEdge::new("a", "b", 1.0))
            .expect("directed edge");
        let directed = directed_builder.build();
        let reverse = engine
            .shortest_path(&directed, "b", "a", false, &token, &None)
            .expect("directed disconnected query");
        assert!(!reverse.reachable);
        let directed_ego = engine
            .ego_network(&directed, "b", 3, &token, &None)
            .expect("directed ego");
        assert_eq!(directed_ego.nodes.len(), 1);

        token.cancel();
        let cancelled = engine
            .ego_network(&graph, "a", 1, &token, &None)
            .expect_err("pre-cancelled traversal");
        assert!(matches!(
            cancelled,
            CoreError::Algo(bibsna_algo::AlgoError::Cancelled)
        ));
    }

    #[test]
    fn statistics_and_leiden_facade_cover_results_and_cancellation() {
        let engine = BibSnaEngine::new();
        let graph = path_test_graph();
        let token = CancellationToken::new();
        let events = std::sync::Arc::new(std::sync::Mutex::new(
            Vec::<bibsna_model::ProgressEvent>::new(),
        ));
        let sink = std::sync::Arc::clone(&events);
        let progress: Option<ProgressCallback> = Some(std::sync::Arc::new(move |event| {
            if let Ok(mut events) = sink.lock() {
                events.push(event);
            }
        }));

        let themes = engine
            .callon_themes(&graph, &[0, 0, 0, 1, 1], &token, &progress)
            .expect("Callon themes");
        assert_eq!(themes.len(), 2);

        let years: Vec<i32> = (2000..=2019).collect();
        let mut counts = vec![1u64; 20];
        counts[15] = 8;
        counts[16] = 9;
        counts[17] = 7;
        let bursts = engine
            .detect_bursts(&years, &counts, 3.0, 1.0, &token, &None)
            .expect("burst detection");
        assert_eq!(bursts.len(), 1);
        assert_eq!(bursts[0].start_year, 2015);

        let term_years = vec![
            ("ai".to_string(), vec![2022, 2023, 2024]),
            ("old".to_string(), vec![2000]),
        ];
        let topics = engine
            .trend_topics(&term_years, 2024, 1, 1, &token, &None)
            .expect("trend topics");
        assert_eq!(topics.len(), 1);
        assert_eq!(topics[0].term, "ai");

        let mut community_builder = GraphBuilder::new(false);
        for id in ["a", "b", "c", "d", "e", "f"] {
            community_builder.add_node(id, id);
        }
        for (source, target, weight) in [
            ("a", "b", 1.0),
            ("b", "c", 1.0),
            ("c", "a", 1.0),
            ("d", "e", 1.0),
            ("e", "f", 1.0),
            ("f", "d", 1.0),
            ("c", "d", 0.05),
        ] {
            community_builder
                .add_edge(GraphEdge::new(source, target, weight))
                .expect("community edge");
        }
        let community_graph = community_builder.build();
        let progress_before_leiden = events.lock().expect("progress lock").len();
        let communities = engine
            .leiden(&community_graph, 1.0, 42, &token, &progress)
            .expect("Leiden communities");
        assert_eq!(communities.assignment.len(), 6);
        assert!(events.lock().expect("progress lock").len() > progress_before_leiden);

        token.cancel();
        let cancelled = engine
            .callon_themes(&graph, &[0, 0, 0, 1, 1], &token, &None)
            .expect_err("pre-cancelled statistics");
        assert!(matches!(
            cancelled,
            CoreError::Model(bibsna_model::ModelError::Cancelled)
        ));
        let cancelled = engine
            .leiden(&community_graph, 1.0, 42, &token, &None)
            .expect_err("pre-cancelled Leiden");
        assert!(matches!(
            cancelled,
            CoreError::Algo(bibsna_algo::AlgoError::Cancelled)
        ));
    }

    #[test]
    fn openalex_facade_methods_cover_cancellation_and_limits() {
        let engine = BibSnaEngine::new();
        let token = CancellationToken::new();
        token.cancel();
        let api_key = Some("test-only-secret");

        // CI intentionally makes no live OpenAlex request. Each network method
        // is checked at its cancellation boundary with a UI-provided key.
        let cancelled = engine
            .validate_oql("select id", api_key, &token)
            .expect_err("pre-cancelled OQL validation");
        assert!(matches!(
            cancelled,
            CoreError::Model(bibsna_model::ModelError::Cancelled)
        ));
        let cancelled = engine
            .execute_oql("select id", 10, None, api_key, &token, &None)
            .expect_err("pre-cancelled OQL execution");
        assert!(matches!(
            cancelled,
            CoreError::Model(bibsna_model::ModelError::Cancelled)
        ));
        let cancelled = engine
            .search_works(None, None, 10, 1, api_key, &token, &None)
            .expect_err("pre-cancelled OpenAlex search");
        assert!(matches!(
            cancelled,
            CoreError::Model(bibsna_model::ModelError::Cancelled)
        ));

        // A zero-record request is a successful offline operation and must not
        // contact the network. Larger requests than the engine limit fail
        // structurally instead of being silently truncated.
        let outcome = engine
            .search_works(None, None, 10, 0, api_key, &CancellationToken::new(), &None)
            .expect("zero-record search");
        assert!(outcome.records.is_empty());
        assert_eq!(outcome.pages_fetched, 0);

        let limits = ResourceLimits {
            max_records: 1,
            ..ResourceLimits::default()
        };
        let limited = BibSnaEngine::with_limits(limits);
        let error = limited
            .search_works(None, None, 10, 2, None, &CancellationToken::new(), &None)
            .expect_err("record limit");
        assert!(matches!(
            error,
            CoreError::Model(bibsna_model::ModelError::LimitExceeded(_))
        ));
    }

    #[test]
    fn viewport_filtering() {
        let positions = vec![(0.0, 0.0), (5.0, 5.0), (10.0, 0.0), (f64::NAN, 1.0)];
        let visible = BibSnaEngine::viewport_nodes(
            &positions,
            &ViewportBounds {
                min_x: 4.0,
                max_x: 9.0,
                min_y: -1.0,
                max_y: 6.0,
            },
        );
        assert_eq!(visible, vec![1]);
    }

    #[test]
    fn corpus_statistics_bundle() {
        let engine = BibSnaEngine::new();
        let mut p1 = paper("p1", "Alpha", &["Ada"], 2020);
        p1.cited_by_count = Some(10);
        p1.source = Some("J1".to_string());
        let mut p2 = paper("p2", "Beta", &["Ada", "Ben"], 2021);
        p2.cited_by_count = Some(4);
        p2.source = Some("J1".to_string());
        let stats = engine.corpus_statistics(&[p1, p2], 2024);
        assert_eq!(stats.indices.h_index, 2);
        assert_eq!(stats.author_count, 2);
        assert_eq!(stats.source_count, 1);
        assert_eq!(stats.year_range, Some((2020, 2021)));
        assert!(stats.bradford.is_some());
    }

    #[test]
    fn term_network_and_render_smoke() {
        let engine = BibSnaEngine::new();
        let mut p1 = paper("p1", "Deep learning for graphs", &["Ada"], 2020);
        p1.abstract_text = Some("Neural networks on graph data with deep learning".to_string());
        let mut p2 = paper("p2", "Graph neural networks", &["Ben"], 2021);
        p2.abstract_text = Some("Deep neural networks for citation graphs".to_string());
        let papers = vec![p1, p2];
        let token = CancellationToken::new();
        let nlp_config = bibsna_nlp::TermExtractionConfig::default();
        let built = engine
            .term_network(
                &papers,
                &NetworkBuildConfig::default(),
                &nlp_config,
                None,
                &token,
            )
            .expect("term network");
        assert!(!built.graph.nodes.is_empty());
        let positions: Vec<(f64, f64)> = (0..built.graph.nodes.len())
            .map(|i| (i as f64, 0.0))
            .collect();
        let svg = engine
            .render_map(&built.graph, &positions, None, None, MapFormat::Svg)
            .expect("svg");
        assert!(svg.starts_with(b"<svg"));
        let exported = engine
            .export_graph(&built.graph, GraphExportFormat::VosJson)
            .expect("export");
        assert!(exported.contains("\"network\""));
    }
}
