//! `bibsna-ffi` — UniFFI boundary for Android (see docs/contracts/uniffi-contract.md).
//!
//! v1 API is synchronous (ADR-0012): graph payloads cross the boundary
//! as JSON strings and every export is wrapped in a panic boundary
//! (HC-08) that converts panics into [`FfiError::Panic`]. Legacy entry
//! points retain their original signatures; cancellable variants accept
//! an explicit [`FfiCancellationToken`].

use bibsna_core::{
    AnalyzeOptions, BibSnaEngine, CoreError, GraphImportFormat, LayoutKind, PaperImportFormat,
    ViewportBounds, ViewportQueryOptions,
};
use bibsna_model::{CancellationToken, Graph, PaperRecord};
use bibsna_render::GraphExportFormat;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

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

/// Cancellation handle shared with Android callers (ADR-0012).
///
/// The inner token is cloneable and thread-safe. Cancelling is idempotent,
/// and all cancellable entry points pass this token to the core facade.
#[derive(uniffi::Object)]
pub struct FfiCancellationToken {
    token: CancellationToken,
}

#[uniffi::export]
impl FfiCancellationToken {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            token: CancellationToken::new(),
        })
    }

    /// Request cancellation. Safe to call repeatedly and after completion.
    pub fn cancel(&self) {
        self.token.cancel();
    }

    /// Whether cancellation has been requested.
    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }
}

/// Biblionexa engine handle exposed to Android.
#[derive(uniffi::Object)]
pub struct FfiEngine {
    rayon_threads: u32,
}

fn analyze_graph_json_impl(
    graph_json: &str,
    seed: u64,
    layout: &str,
    exact_betweenness: bool,
    token: &CancellationToken,
) -> Result<String, FfiError> {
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
        .analyze_graph(&graph, &options, token, &None)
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
}

fn import_papers_summary_json_impl(
    content: &str,
    format: &str,
    source_database: &str,
    token: &CancellationToken,
) -> Result<String, FfiError> {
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
        .import_papers(content, fmt, source_database, token, &None)
        .map_err(map_core_error)?;
    let doc = serde_json::json!({
        "paper_count": outcome.papers.len(),
        "papers": outcome.papers,
        "report": outcome.report,
    });
    to_json(&doc)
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
    /// This legacy entry point retains its original signature and uses a
    /// fresh, non-cancellable token; use `analyze_graph_json_cancellable`
    /// when the caller needs cooperative cancellation.
    pub fn analyze_graph_json(
        &self,
        graph_json: &str,
        seed: u64,
        layout: &str,
        exact_betweenness: bool,
    ) -> Result<String, FfiError> {
        guard(|| {
            analyze_graph_json_impl(
                graph_json,
                seed,
                layout,
                exact_betweenness,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `analyze_graph_json`.
    ///
    /// The token is passed through every core work boundary. The JSON
    /// envelope is identical to the legacy method.
    pub fn analyze_graph_json_cancellable(
        &self,
        graph_json: &str,
        seed: u64,
        layout: &str,
        exact_betweenness: bool,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        guard(|| analyze_graph_json_impl(graph_json, seed, layout, exact_betweenness, &token.token))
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
    /// This legacy entry point retains its original signature and uses a
    /// fresh, non-cancellable token; use
    /// `import_papers_summary_json_cancellable` for cooperative cancellation.
    pub fn import_papers_summary_json(
        &self,
        content: &str,
        format: &str,
        source_database: &str,
    ) -> Result<String, FfiError> {
        guard(|| {
            import_papers_summary_json_impl(
                content,
                format,
                source_database,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `import_papers_summary_json`.
    ///
    /// The token is passed to the core importer at its record boundaries.
    pub fn import_papers_summary_json_cancellable(
        &self,
        content: &str,
        format: &str,
        source_database: &str,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        guard(|| import_papers_summary_json_impl(content, format, source_database, &token.token))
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

    /// Build a flat viewport buffer from graph, positions, and options JSON.
    /// The response preserves source node/edge mappings and visible edges.
    pub fn viewport_query_json(
        &self,
        graph_json: &str,
        positions_json: &str,
        options_json: &str,
    ) -> Result<String, FfiError> {
        guard(|| {
            let graph = parse_graph(graph_json)?;
            let positions: Vec<(f64, f64)> = serde_json::from_str(positions_json)
                .map_err(|e| FfiError::InvalidInput(format!("positions JSON: {e}")))?;
            let options: ViewportQueryOptions = serde_json::from_str(options_json)
                .map_err(|e| FfiError::InvalidInput(format!("viewport options JSON: {e}")))?;
            let buffer = BibSnaEngine::viewport_query(&graph, &positions, &options)
                .map_err(map_core_error)?;
            to_json(&buffer)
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

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge, PaperRecord};

    fn tiny_graph_json() -> String {
        let mut b = GraphBuilder::new(false);
        for id in ["a", "b", "c"] {
            b.add_node(id, id);
        }
        for &(u, v) in &[("a", "b"), ("b", "c"), ("c", "a")] {
            b.add_edge(GraphEdge::new(u, v, 1.0)).expect("edge");
        }
        serde_json::to_string(&b.build()).expect("graph json")
    }

    #[test]
    fn analysis_json_schema_is_stable() {
        // Pin the wire envelope (core-api-spec §9.1): this manual FFI
        // envelope is the canonical JSON for neutral consumers.
        let engine = FfiEngine::new(1);
        let text = engine
            .analyze_graph_json(&tiny_graph_json(), 42, "vos", true)
            .expect("analyze");
        let doc: serde_json::Value = serde_json::from_str(&text).expect("json");
        for key in [
            "metrics",
            "communities",
            "layout",
            "degree",
            "pagerank",
            "betweenness",
            "closeness",
        ] {
            assert!(doc.get(key).is_some(), "missing bundle field {key}");
        }
        assert_eq!(
            doc["communities"]["assignment"].as_array().map(Vec::len),
            Some(3)
        );
        assert_eq!(doc["layout"]["positions"].as_array().map(Vec::len), Some(3));
        assert_eq!(
            doc["layout"]["positions"][0].as_array().map(Vec::len),
            Some(2)
        );
        assert_eq!(doc["degree"].as_array().map(Vec::len), Some(3));
        let density = &doc["metrics"]["density"];
        let status = density["status"].as_str().expect("density status");
        assert!(
            matches!(
                status,
                "defined" | "undefined" | "approximate" | "failedtoconverge"
            ),
            "unexpected wire status {status}"
        );
        // The wire envelope deliberately has no `name` key (unlike the
        // Rust struct serialization inside the core crates).
        assert!(density.get("name").is_none());
        assert!(density.get("note").is_some());
    }

    #[test]
    fn ffi_cancellation_token_is_shared_and_idempotent() {
        let token = FfiCancellationToken::new();
        let clone = std::sync::Arc::clone(&token);
        assert!(!token.is_cancelled());
        token.cancel();
        token.cancel();
        assert!(clone.is_cancelled());
        clone.cancel();
        assert!(token.is_cancelled());
    }

    #[test]
    fn cancellable_ffi_entry_points_preserve_json_and_propagate_cancellation() {
        let engine = FfiEngine::new(1);
        let graph = tiny_graph_json();
        let legacy = engine
            .analyze_graph_json(&graph, 42, "vos", true)
            .expect("legacy analyze");
        let current = engine
            .analyze_graph_json_cancellable(&graph, 42, "vos", true, FfiCancellationToken::new())
            .expect("cancellable analyze");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&legacy).expect("legacy json"),
            serde_json::from_str::<serde_json::Value>(&current).expect("current json")
        );

        let token = FfiCancellationToken::new();
        token.cancel();
        let cancelled = engine.analyze_graph_json_cancellable(
            &graph,
            42,
            "vos",
            true,
            std::sync::Arc::clone(&token),
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));

        let ris = "TY  - JOUR\nTI  - Deep Nets\nER  - ";
        let imported = engine.import_papers_summary_json_cancellable(
            ris,
            "ris",
            "",
            FfiCancellationToken::new(),
        );
        assert!(imported.is_ok());
        let cancelled = engine.import_papers_summary_json_cancellable(
            ris,
            "ris",
            "",
            std::sync::Arc::clone(&token),
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
    }

    #[test]
    fn viewport_query_json_preserves_flat_mappings() {
        let engine = FfiEngine::new(1);
        let positions = serde_json::to_string(&vec![(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)])
            .expect("positions json");
        let options = serde_json::to_string(&ViewportQueryOptions {
            bounds: ViewportBounds {
                min_x: 0.0,
                max_x: 1.0,
                min_y: 0.0,
                max_y: 1.0,
            },
            lod: 0,
            weights: None,
            clusters: None,
            attribute_names: Vec::new(),
        })
        .expect("options json");
        let text = engine
            .viewport_query_json(&tiny_graph_json(), &positions, &options)
            .expect("viewport query");
        let doc: serde_json::Value = serde_json::from_str(&text).expect("viewport json");
        assert_eq!(doc["node_indices"].as_array().map(Vec::len), Some(3));
        assert_eq!(doc["node_ids"].as_array().map(Vec::len), Some(3));
        assert_eq!(doc["positions"].as_array().map(Vec::len), Some(6));
        assert_eq!(doc["edge_indices"].as_array().map(Vec::len), Some(3));
        assert_eq!(doc["edge_endpoints"].as_array().map(Vec::len), Some(6));
        assert_eq!(doc["lod"], 0);
    }

    #[test]
    fn corpus_statistics_json_schema_is_stable() {
        let papers = vec![
            PaperRecord {
                id: "p1".to_string(),
                publication_year: Some(2020),
                cited_by_count: Some(3),
                authors: vec!["Ada".to_string()],
                ..PaperRecord::default()
            },
            PaperRecord {
                id: "p2".to_string(),
                publication_year: Some(2021),
                cited_by_count: Some(1),
                authors: vec!["Ada".to_string(), "Ben".to_string()],
                ..PaperRecord::default()
            },
        ];
        let papers_json = serde_json::to_string(&papers).expect("papers json");
        let engine = FfiEngine::new(1);
        let text = engine
            .corpus_statistics_json(&papers_json, 2024)
            .expect("stats");
        let doc: serde_json::Value = serde_json::from_str(&text).expect("json");
        for key in [
            "indices",
            "bradford",
            "lotka",
            "author_count",
            "source_count",
            "year_range",
        ] {
            assert!(doc.get(key).is_some(), "missing stats field {key}");
        }
        assert_eq!(doc["indices"]["publications"], 2);
    }
}
