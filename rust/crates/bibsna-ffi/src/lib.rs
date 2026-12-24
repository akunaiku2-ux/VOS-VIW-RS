//! `bibsna-ffi` — UniFFI boundary for Android (see docs/contracts/uniffi-contract.md).
//!
//! v1 API is synchronous (ADR-0012): graph payloads cross the boundary
//! as JSON strings, heavy work runs on the caller's thread with a
//! non-cancellable token, and every export is wrapped in a panic
//! boundary (HC-08) that converts panics into [`FfiError::Panic`].

use bibsna_core::{
    AnalyzeOptions, BibSnaEngine, CoreError, GraphImportFormat, LayoutKind, PaperImportFormat,
    ViewportBounds,
};
use bibsna_model::{CancellationToken, Graph, PaperRecord};
use bibsna_render::GraphExportFormat;
use std::panic::{catch_unwind, AssertUnwindSafe};

uniffi::setup_scaffolding!();

/// Errors crossing the FFI boundary; messages never contain secrets.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    #[error("operation cancelled")]
    Cancelled,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("internal error: {0}")]
    Internal(String),
    #[error("internal panic")]
    Panic,
}

fn map_core_error(err: CoreError) -> FfiError {
    match &err {
        CoreError::InvalidInput(m) => FfiError::InvalidInput(m.clone()),
        CoreError::Model(bibsna_model::ModelError::Cancelled) => FfiError::Cancelled,
        CoreError::Ingest(bibsna_ingest::IngestError::Cancelled)
        | CoreError::Algo(bibsna_algo::AlgoError::Cancelled)
        | CoreError::Stats(bibsna_stats::StatsError::Cancelled)
        | CoreError::Nlp(bibsna_nlp::NlpError::Cancelled) => FfiError::Cancelled,
        _ => FfiError::Internal(err.to_string()),
    }
}

fn parse_graph(json: &str) -> std::result::Result<Graph, FfiError> {
    serde_json::from_str::<Graph>(json)
        .map_err(|e| FfiError::InvalidInput(format!("graph JSON: {e}")))
}

fn to_json<T: serde::Serialize>(value: &T) -> std::result::Result<String, FfiError> {
    serde_json::to_string(value).map_err(|e| FfiError::Internal(e.to_string()))
}

/// Run `f`, converting any panic into [`FfiError::Panic`] (HC-08).
fn guard<T, F: FnOnce() -> std::result::Result<T, FfiError>>(f: F) -> Result<T, FfiError> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| Err(FfiError::Panic))
}

type Result<T, E> = std::result::Result<T, E>;

/// Biblionexa engine handle exposed to Android.
#[derive(uniffi::Object)]
pub struct FfiEngine {
    rayon_threads: u32,
}

#[uniffi::export]
impl FfiEngine {
    #[uniffi::constructor]
    pub fn new(rayon_threads: u32) -> Self {
        Self { rayon_threads }
    }

    /// Core crate version.
    pub fn core_version(&self) -> String {
        bibsna_core::VERSION.to_string()
    }

    /// Frozen contract version.
    pub fn contract_version(&self) -> String {
        bibsna_core::CONTRACT_VERSION.to_string()
    }

    /// Configured worker threads (echo of constructor argument).
    pub fn rayon_threads(&self) -> u32 {
        self.rayon_threads
    }

    /// Bundled SQLite runtime version.
    pub fn sqlite_version(&self) -> String {
        BibSnaEngine::new().sqlite_version()
    }

    /// Run the deterministic self-check; returns JSON.
    pub fn self_check_json(&self) -> Result<String, FfiError> {
        guard(|| {
            let report = BibSnaEngine::new().self_check();
            to_json(&report)
        })
    }

    /// Analyze a graph (metrics, communities, layout, centralities).
    ///
    /// `layout` is one of `"vos"`, `"force_atlas2"`,
    /// `"fruchterman_reingold"`. Returns the analysis bundle as JSON.
    pub fn analyze_graph_json(
        &self,
        graph_json: &str,
        seed: u64,
        layout: &str,
        exact_betweenness: bool,
    ) -> Result<String, FfiError> {
        guard(|| {
            let graph = parse_graph(graph_json)?;
            let layout_kind = match layout {
                "vos" => LayoutKind::Vos,
                "force_atlas2" => LayoutKind::ForceAtlas2,
                "fruchterman_reingold" => LayoutKind::FruchtermanReingold,
                other => {
                    return Err(FfiError::InvalidInput(format!(
                        "unknown layout '{other}' (expected vos|force_atlas2|fruchterman_reingold)"
                    )));
                }
            };
            let engine = BibSnaEngine::new();
            let options = AnalyzeOptions {
                seed,
                layout: layout_kind,
                resolution: 1.0,
                betweenness_exact: exact_betweenness,
            };
            let bundle = engine
                .analyze_graph(&graph, &options, &CancellationToken::new(), &None)
                .map_err(map_core_error)?;
            let m = &bundle.metrics;
            let metric = |r: &bibsna_model::MetricResult| {
                serde_json::json!({
                    "value": r.value,
                    "status": format!("{:?}", r.status).to_lowercase(),
                    "note": r.note,
                })
            };
            let doc = serde_json::json!({
                "metrics": {
                    "node_count": m.node_count,
                    "edge_count": m.edge_count,
                    "directed": m.directed,
                    "density": metric(&m.density),
                    "average_degree": metric(&m.average_degree),
                    "average_strength": metric(&m.average_strength),
                    "weakly_connected_components": m.weakly_connected_components,
                    "strongly_connected_components": m.strongly_connected_components,
                    "largest_wcc_ratio": metric(&m.largest_wcc_ratio),
                    "diameter": metric(&m.diameter),
                    "average_path_length": metric(&m.average_path_length),
                    "transitivity": metric(&m.transitivity),
                    "reciprocity": metric(&m.reciprocity),
                    "degree_assortativity": metric(&m.degree_assortativity),
                    "path_metrics_approximate": m.path_metrics_approximate,
                },
                "communities": {
                    "count": bundle.communities.count,
                    "modularity": bundle.communities.modularity,
                    "assignment": bundle.communities.assignment,
                },
                "layout": {
                    "positions": bundle.layout.positions,
                    "iterations_run": bundle.layout.iterations_run,
                    "converged": bundle.layout.converged,
                    "energy": bundle.layout.energy,
                },
                "degree": bundle.degree,
                "pagerank": bundle.pagerank,
                "betweenness": bundle.betweenness,
                "closeness": bundle.closeness,
            });
            to_json(&doc)
        })
    }

    /// Import a graph from text content; returns the graph as JSON.
    ///
    /// `format` is one of `"gexf"`, `"graphml"`, `"gml"`, `"pajek"`,
    /// `"vos_json"`, `"vos_map"`, `"edge_list_csv"`, `"node_list_csv"`.
    pub fn import_graph_json(&self, content: &str, format: &str) -> Result<String, FfiError> {
        guard(|| {
            let fmt = match format {
                "gexf" => GraphImportFormat::Gexf,
                "graphml" => GraphImportFormat::Graphml,
                "gml" => GraphImportFormat::Gml,
                "pajek" => GraphImportFormat::Pajek,
                "vos_json" => GraphImportFormat::VosJson,
                "vos_map" => GraphImportFormat::VosMap,
                "edge_list_csv" => GraphImportFormat::EdgeListCsv,
                "node_list_csv" => GraphImportFormat::NodeListCsv,
                other => {
                    return Err(FfiError::InvalidInput(format!(
                        "unknown graph format '{other}'"
                    )));
                }
            };
            let outcome = BibSnaEngine::new()
                .import_graph(content, fmt)
                .map_err(map_core_error)?;
            let doc = serde_json::json!({
                "graph": outcome.graph,
                "warnings": outcome.warnings,
            });
            to_json(&doc)
        })
    }

    /// Import papers from text content; returns paper count + report
    /// summary as JSON (full records are available via the Rust API).
    ///
    /// `format` is one of `"ris"`, `"bibtex"`, `"medline"`,
    /// `"endnote_tagged"`, `"pubmed_xml"`, `"endnote_xml"`, `"csv"`.
    pub fn import_papers_summary_json(
        &self,
        content: &str,
        format: &str,
        source_database: &str,
    ) -> Result<String, FfiError> {
        guard(|| {
            let fmt = match format {
                "ris" => PaperImportFormat::Ris,
                "bibtex" => PaperImportFormat::Bibtex,
                "medline" => PaperImportFormat::MedlineNbib,
                "endnote_tagged" => PaperImportFormat::EndNoteTagged,
                "pubmed_xml" => PaperImportFormat::PubMedXml,
                "endnote_xml" => PaperImportFormat::EndNoteXml,
                "csv" => PaperImportFormat::Csv,
                other => {
                    return Err(FfiError::InvalidInput(format!(
                        "unknown paper format '{other}'"
                    )));
                }
            };
            let outcome = BibSnaEngine::new()
                .import_papers(
                    content,
                    fmt,
                    source_database,
                    &CancellationToken::new(),
                    &None,
                )
                .map_err(map_core_error)?;
            let doc = serde_json::json!({
                "paper_count": outcome.papers.len(),
                "papers": outcome.papers,
                "report": outcome.report,
            });
            to_json(&doc)
        })
    }

    /// Export a graph (JSON input) to a text format.
    ///
    /// `format` is one of `"gexf"`, `"graphml"`, `"gml"`, `"pajek"`,
    /// `"edge_csv"`, `"vos_json"`.
    pub fn export_graph_text(&self, graph_json: &str, format: &str) -> Result<String, FfiError> {
        guard(|| {
            let graph = parse_graph(graph_json)?;
            let fmt = match format {
                "gexf" => GraphExportFormat::Gexf,
                "graphml" => GraphExportFormat::Graphml,
                "gml" => GraphExportFormat::Gml,
                "pajek" => GraphExportFormat::Pajek,
                "edge_csv" => GraphExportFormat::EdgeCsv,
                "vos_json" => GraphExportFormat::VosJson,
                other => {
                    return Err(FfiError::InvalidInput(format!(
                        "unknown export format '{other}'"
                    )));
                }
            };
            BibSnaEngine::new()
                .export_graph(&graph, fmt)
                .map_err(map_core_error)
        })
    }

    /// Indices (in graph order) of positions inside the viewport.
    pub fn viewport_nodes_json(
        &self,
        positions_json: &str,
        min_x: f64,
        max_x: f64,
        min_y: f64,
        max_y: f64,
    ) -> Result<String, FfiError> {
        guard(|| {
            let positions: Vec<(f64, f64)> = serde_json::from_str(positions_json)
                .map_err(|e| FfiError::InvalidInput(format!("positions JSON: {e}")))?;
            let visible = BibSnaEngine::viewport_nodes(
                &positions,
                &ViewportBounds {
                    min_x,
                    max_x,
                    min_y,
                    max_y,
                },
            );
            to_json(&visible)
        })
    }

    /// Corpus statistics (h/g/m + Bradford/Lotka) as JSON.
    pub fn corpus_statistics_json(
        &self,
        papers_json: &str,
        current_year: i32,
    ) -> Result<String, FfiError> {
        guard(|| {
            let papers: Vec<PaperRecord> = serde_json::from_str(papers_json)
                .map_err(|e| FfiError::InvalidInput(format!("papers JSON: {e}")))?;
            let stats = BibSnaEngine::new().corpus_statistics(&papers, current_year);
            let doc = serde_json::json!({
                "indices": {
                    "publications": stats.indices.publications,
                    "total_citations": stats.indices.total_citations,
                    "h_index": stats.indices.h_index,
                    "g_index": stats.indices.g_index,
                    "m_index": stats.indices.m_index,
                    "first_year": stats.indices.first_year,
                    "last_year": stats.indices.last_year,
                    "years_active": stats.indices.years_active,
                },
                "bradford": stats.bradford,
                "lotka": stats.lotka,
                "author_count": stats.author_count,
                "source_count": stats.source_count,
                "year_range": stats.year_range,
            });
            to_json(&doc)
        })
    }
}
