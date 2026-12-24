//! The `BibSnaEngine` facade (master §18): import, deduplication,
//! network construction, graph analysis, viewport queries, export,
//! rendering, corpus statistics, and `self_check()`.

use crate::error::{CoreError, Result};
use bibsna_algo::{
    betweenness, closeness, degree, force_atlas2, fruchterman_reingold, graph_metrics, louvain,
    vos_mapping, BetweennessParams, Communities, DegreeKind, ForceAtlas2Params, GraphMetricParams,
    Layout, LayoutParams, VosParams,
};
use bibsna_ingest::{DedupAuditEntry, DedupConfig, ImportReport};
use bibsna_model::{
    CancellationToken, Graph, GraphBuilder, GraphEdge, PaperRecord, ProgressCallback,
    ResourceLimits, Rng,
};
use bibsna_netgen::{
    bibliographic_coupling, citation_network, coauthorship_network, cocitation_network,
    cooccurrence_network, BuiltNetwork, CoauthorshipEntity, CocitationAspect, KeywordField,
    NetworkBuildConfig,
};
use bibsna_nlp::Thesaurus;
use bibsna_render::{
    export_graph, render_pdf, render_png, render_png_with_dpi, render_svg, GraphExportFormat,
    PdfOptions, PngOptions, SvgOptions,
};
use bibsna_stats::{BradfordResult, LotkaResult, PublicationIndices};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Minimum bundled SQLite version (RUSTSEC-2026-0459 remediation).
pub const MIN_SQLITE: (u32, u32, u32) = (3, 54, 1);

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    limits: ResourceLimits,
}

impl Default for BibSnaEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl BibSnaEngine {
    /// Engine with default resource limits.
    pub fn new() -> Self {
        Self {
            limits: ResourceLimits::default(),
        }
    }

    /// Engine with explicit resource limits.
    pub fn with_limits(limits: ResourceLimits) -> Self {
        Self { limits }
    }

    /// Engine resource limits.
    pub fn limits(&self) -> &ResourceLimits {
        &self.limits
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
                bibsna_ingest::parse_ris(content, &self.limits, token, progress)?
            }
            PaperImportFormat::Bibtex => {
                bibsna_ingest::parse_bibtex(content, &self.limits, token, progress)?
            }
            PaperImportFormat::MedlineNbib => {
                bibsna_ingest::parse_medline_nbib(content, &self.limits, token, progress)?
            }
            PaperImportFormat::EndNoteTagged => {
                bibsna_ingest::parse_endnote_tagged(content, &self.limits, token, progress)?
            }
            PaperImportFormat::PubMedXml => bibsna_ingest::parse_pubmed_xml(content, &self.limits)?,
            PaperImportFormat::EndNoteXml => {
                bibsna_ingest::parse_endnote_xml(content, &self.limits)?
            }
            PaperImportFormat::Csv => bibsna_ingest::parse_csv_bibliographic(
                content,
                source_database,
                &self.limits,
                token,
                progress,
            )?,
        };
        Ok(ImportOutcome { papers, report })
    }

    /// Import a graph from `content` in the given format.
    pub fn import_graph(
        &self,
        content: &str,
        format: GraphImportFormat,
    ) -> Result<GraphImportOutcome> {
        let (graph, warnings) = match format {
            GraphImportFormat::Gexf => bibsna_ingest::parse_gexf(content, &self.limits)?,
            GraphImportFormat::Graphml => bibsna_ingest::parse_graphml(content, &self.limits)?,
            GraphImportFormat::Gml => bibsna_ingest::parse_gml(content, &self.limits)?,
            GraphImportFormat::Pajek => bibsna_ingest::parse_pajek_net(content, &self.limits)?,
            GraphImportFormat::VosJson => {
                bibsna_ingest::parse_vosviewer_json(content, &self.limits)?
            }
            GraphImportFormat::VosMap => bibsna_ingest::parse_vosviewer_map(content, &self.limits)?,
            GraphImportFormat::EdgeListCsv => {
                bibsna_ingest::parse_edge_list_csv(content, None, &self.limits)?
            }
            GraphImportFormat::NodeListCsv => {
                // Node lists carry attributes, not edges: import as an
                // edgeless graph, preserving file order.
                let (entries, warnings) =
                    bibsna_ingest::parse_node_list_csv(content, &self.limits)?;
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
            bibsna_ingest::deduplicate(papers, config, &self.limits, token, progress)?;
        Ok(DedupOutcome { papers, audit })
    }

    /// Build a bibliometric network of the requested kind.
    pub fn build_network(
        &self,
        papers: &[PaperRecord],
        kind: NetworkKind,
        config: &NetworkBuildConfig,
        token: &CancellationToken,
    ) -> Result<BuiltNetwork> {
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
        Ok(built)
    }

    /// Relevant terms (KL-divergence or TF-IDF fallback) for titles+abstracts.
    pub fn relevant_terms(
        &self,
        papers: &[PaperRecord],
        config: &bibsna_nlp::TermExtractionConfig,
        token: &CancellationToken,
    ) -> Result<Vec<bibsna_nlp::TermRelevance>> {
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
        Ok(bibsna_nlp::select_relevant_terms(
            &scores,
            config.top_fraction,
        ))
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
        Ok(bibsna_netgen::term_cooccurrence_network(
            &terms_per_paper,
            config,
            token,
        )?)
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
        let betweenness = betweenness(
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
        )?;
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
        let decoded = crate::export::NetworkSnapshot::from_json(&snapshot_json)
            .expect("snapshot round trip");
        assert_eq!(decoded.graph.nodes.len(), built.graph.nodes.len());
        assert_eq!(
            decoded.node_id_to_cluster_id.len(),
            built.graph.nodes.len()
        );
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
