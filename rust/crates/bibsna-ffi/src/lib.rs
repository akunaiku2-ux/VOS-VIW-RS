//! `bibsna-ffi` — UniFFI boundary for Android (see docs/contracts/uniffi-contract.md).
//!
//! v1 API is synchronous (ADR-0012): input payloads cross the boundary
//! as JSON strings and every export is wrapped in a panic boundary
//! (HC-08) that converts panics into [`FfiError::Panic`]. The additive PNG
//! DPI entry point returns an owned byte buffer. Legacy entry points retain
//! their original signatures; cancellable variants accept an explicit
//! [`FfiCancellationToken`].

use bibsna_core::{
    AnalyzeOptions, BibSnaEngine, CoreError, CsvColumnMapping, DedupAuditEntry, DedupConfig,
    DedupPairDecision, EngineConfig, EngineConfigError, GraphImportFormat, LayoutKind,
    LayoutRequest, MapFormat, NetworkKind, NetworkSnapshot, PaperImportFormat, SnapshotParameters,
    ViewportBounds, ViewportQueryOptions,
};
use bibsna_model::{CancellationToken, Graph, PaperRecord, ResourceLimits};
use bibsna_netgen::{
    BipartiteEdge, CoauthorshipEntity, CocitationAspect, KeywordField, NetworkBuildConfig,
    ProjectionMode,
};
use bibsna_nlp::relevance::TermCounting;
use bibsna_nlp::{StopwordSet, TermExtractionConfig, Thesaurus, ThesaurusEntry};
use bibsna_render::GraphExportFormat;
use std::collections::BTreeMap;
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

fn map_engine_config_error(err: &EngineConfigError) -> FfiError {
    match err {
        EngineConfigError::InvalidThreadCount | EngineConfigError::ThreadCountExceeded(_) => {
            FfiError::InvalidInput(err.to_string())
        }
        EngineConfigError::PoolBuild(_) => FfiError::Internal(err.to_string()),
    }
}

fn map_core_error(err: CoreError) -> FfiError {
    match &err {
        CoreError::InvalidInput(m) => FfiError::InvalidInput(m.clone()),
        CoreError::Model(bibsna_model::ModelError::Cancelled)
        | CoreError::Render(bibsna_render::RenderError::Cancelled) => FfiError::Cancelled,
        CoreError::Ingest(bibsna_ingest::IngestError::Cancelled)
        | CoreError::Algo(bibsna_algo::AlgoError::Cancelled)
        | CoreError::Stats(bibsna_stats::StatsError::Cancelled)
        | CoreError::Nlp(bibsna_nlp::NlpError::Cancelled) => FfiError::Cancelled,
        _ => FfiError::Internal(err.to_string()),
    }
}

fn map_additive_core_error(err: CoreError) -> FfiError {
    match &err {
        CoreError::Algo(bibsna_algo::AlgoError::InvalidGraph(message))
        | CoreError::Algo(bibsna_algo::AlgoError::InvalidWeight(message))
        | CoreError::Algo(bibsna_algo::AlgoError::InvalidParameter(message))
        | CoreError::Stats(bibsna_stats::StatsError::InvalidInput(message)) => {
            FfiError::InvalidInput(message.clone())
        }
        _ => map_core_error(err),
    }
}

fn map_layout_core_error(err: CoreError) -> FfiError {
    match err {
        CoreError::Model(bibsna_model::ModelError::LimitExceeded(message))
        | CoreError::Algo(bibsna_algo::AlgoError::LimitExceeded(message)) => {
            FfiError::InvalidInput(message)
        }
        other => map_additive_core_error(other),
    }
}

fn map_csv_core_error(err: CoreError) -> FfiError {
    match err {
        CoreError::Ingest(bibsna_ingest::IngestError::InvalidInput(message))
        | CoreError::Ingest(bibsna_ingest::IngestError::LimitExceeded(message))
        | CoreError::Model(bibsna_model::ModelError::InvalidInput(message))
        | CoreError::Model(bibsna_model::ModelError::LimitExceeded(message)) => {
            FfiError::InvalidInput(message)
        }
        other => map_additive_core_error(other),
    }
}

fn map_openalex_core_error(err: CoreError) -> FfiError {
    match &err {
        CoreError::Ingest(bibsna_ingest::IngestError::InvalidInput(message))
        | CoreError::Ingest(bibsna_ingest::IngestError::InvalidUrl(message))
        | CoreError::Ingest(bibsna_ingest::IngestError::LimitExceeded(message))
        | CoreError::Model(bibsna_model::ModelError::InvalidInput(message))
        | CoreError::Model(bibsna_model::ModelError::LimitExceeded(message)) => {
            FfiError::InvalidInput(message.clone())
        }
        CoreError::Ingest(bibsna_ingest::IngestError::ResponseTooLarge) => {
            FfiError::InvalidInput("OpenAlex response exceeds the configured limit".to_string())
        }
        CoreError::Ingest(bibsna_ingest::IngestError::Network(_)) => {
            FfiError::Internal("OpenAlex network request failed".to_string())
        }
        CoreError::Ingest(bibsna_ingest::IngestError::HttpStatus(status)) => {
            FfiError::Internal(format!("OpenAlex HTTP status {status}"))
        }
        CoreError::Ingest(bibsna_ingest::IngestError::Parse { message, .. })
        | CoreError::Ingest(bibsna_ingest::IngestError::Json(message)) => {
            FfiError::Internal(format!("OpenAlex response error: {message}"))
        }
        _ => map_additive_core_error(err),
    }
}

fn map_network_core_error(err: CoreError) -> FfiError {
    match err {
        CoreError::Netgen(bibsna_netgen::NetgenError::InvalidInput(message))
        | CoreError::Netgen(bibsna_netgen::NetgenError::LimitExceeded(message))
        | CoreError::Nlp(bibsna_nlp::NlpError::InvalidInput(message))
        | CoreError::Nlp(bibsna_nlp::NlpError::CircularThesaurus(message))
        | CoreError::Nlp(bibsna_nlp::NlpError::ConflictingThesaurus(message))
        | CoreError::Model(bibsna_model::ModelError::InvalidInput(message))
        | CoreError::Model(bibsna_model::ModelError::LimitExceeded(message)) => {
            FfiError::InvalidInput(message)
        }
        CoreError::Netgen(bibsna_netgen::NetgenError::Cancelled) => FfiError::Cancelled,
        other => map_core_error(other),
    }
}

fn parse_graph(json: &str) -> std::result::Result<Graph, FfiError> {
    serde_json::from_str::<Graph>(json)
        .map_err(|e| FfiError::InvalidInput(format!("graph JSON: {e}")))
}

fn to_json<T: serde::Serialize>(value: &T) -> std::result::Result<String, FfiError> {
    serde_json::to_string(value).map_err(|e| FfiError::Internal(e.to_string()))
}

fn parse_optional_json<T: serde::de::DeserializeOwned>(
    value: Option<String>,
    field: &str,
) -> std::result::Result<Option<T>, FfiError> {
    value
        .map(|json| {
            serde_json::from_str(&json)
                .map_err(|e| FfiError::InvalidInput(format!("{field} JSON: {e}")))
        })
        .transpose()
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum StopwordInput {
    Words(Vec<String>),
    Set(StopwordSetInput),
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct StopwordSetInput {
    language: Option<String>,
    words: Option<Vec<String>>,
    custom_added: Vec<String>,
    custom_removed: Vec<String>,
}

impl Default for StopwordInput {
    fn default() -> Self {
        Self::Set(StopwordSetInput::default())
    }
}

impl StopwordInput {
    fn into_stopword_set(self) -> Result<StopwordSet, FfiError> {
        match self {
            Self::Words(words) => Ok(StopwordSet::from_words(words)),
            Self::Set(input) => {
                // An explicit words array replaces the base list. Otherwise
                // select a built-in language, defaulting to English.
                let mut set = if let Some(words) = input.words {
                    StopwordSet::from_words(words)
                } else {
                    match input
                        .language
                        .as_deref()
                        .map(|language| language.trim().to_ascii_lowercase())
                        .as_deref()
                    {
                        None | Some("") => StopwordSet::english(),
                        Some("en") | Some("english") => StopwordSet::english(),
                        Some("id") | Some("in") | Some("indonesian") | Some("indonesia") => {
                            StopwordSet::indonesian()
                        }
                        Some(language) => {
                            return Err(FfiError::InvalidInput(format!(
                                "unknown stopwords language '{language}'"
                            )));
                        }
                    }
                };
                set = set
                    .with_custom(&input.custom_added)
                    .without(&input.custom_removed);
                Ok(set)
            }
        }
    }
}

#[derive(Debug, serde::Deserialize)]
#[serde(default)]
struct TermExtractionConfigInput {
    max_ngram: usize,
    min_frequency: usize,
    counting: TermCounting,
    stopwords: StopwordInput,
    top_fraction: f64,
    min_docs_for_kl: usize,
    limits: ResourceLimits,
}

impl Default for TermExtractionConfigInput {
    fn default() -> Self {
        Self {
            max_ngram: 2,
            min_frequency: 1,
            counting: TermCounting::Full,
            stopwords: StopwordInput::default(),
            top_fraction: 0.6,
            min_docs_for_kl: 20,
            limits: ResourceLimits::default(),
        }
    }
}

impl TermExtractionConfigInput {
    fn into_config(self) -> Result<TermExtractionConfig, FfiError> {
        let stopwords = self.stopwords.into_stopword_set()?;
        Ok(TermExtractionConfig {
            max_ngram: self.max_ngram,
            min_frequency: self.min_frequency,
            counting: self.counting,
            stopwords,
            top_fraction: self.top_fraction,
            min_docs_for_kl: self.min_docs_for_kl,
            limits: self.limits,
        })
    }
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum ThesaurusInput {
    Entries(Vec<ThesaurusEntry>),
    Document { entries: Vec<ThesaurusEntry> },
}

fn parse_papers(json: &str) -> Result<Vec<PaperRecord>, FfiError> {
    serde_json::from_str(json).map_err(|e| FfiError::InvalidInput(format!("papers JSON: {e}")))
}

fn parse_dedup_config(config_json: Option<&str>) -> Result<DedupConfig, FfiError> {
    match config_json {
        Some(json) if !json.trim().is_empty() && json.trim() != "null" => {
            serde_json::from_str::<DedupConfig>(json)
                .map_err(|e| FfiError::InvalidInput(format!("dedup config JSON: {e}")))
        }
        _ => Ok(DedupConfig::default()),
    }
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum CsvMappingInput {
    Entries(Vec<CsvColumnMapping>),
    Object(BTreeMap<String, Option<String>>),
}

/// Parse either `[{"column":"Raw","field":"title"}]` or
/// `{"Raw":"title"}`. `null` and an omitted mapping request automatic aliases;
/// a null field in an entry/object deliberately ignores that column.
fn parse_csv_mapping_json(value: Option<&str>) -> Result<Option<Vec<CsvColumnMapping>>, FfiError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok(None);
    }
    let input: CsvMappingInput = serde_json::from_str(trimmed)
        .map_err(|e| FfiError::InvalidInput(format!("CSV mapping JSON: {e}")))?;
    let entries = match input {
        CsvMappingInput::Entries(entries) => entries,
        CsvMappingInput::Object(object) => object
            .into_iter()
            .map(|(column, field)| CsvColumnMapping { column, field })
            .collect(),
    };
    Ok(Some(entries))
}

fn parse_string_map(json: &str, field: &str) -> Result<BTreeMap<String, String>, FfiError> {
    serde_json::from_str(json).map_err(|e| FfiError::InvalidInput(format!("{field} JSON: {e}")))
}

fn parse_network_config(json: &str) -> Result<NetworkBuildConfig, FfiError> {
    serde_json::from_str(json)
        .map_err(|e| FfiError::InvalidInput(format!("network config JSON: {e}")))
}

fn parse_nlp_config(json: &str) -> Result<TermExtractionConfig, FfiError> {
    let input: TermExtractionConfigInput = serde_json::from_str(json)
        .map_err(|e| FfiError::InvalidInput(format!("NLP config JSON: {e}")))?;
    input.into_config()
}

fn parse_network_kind(value: &str) -> Result<NetworkKind, FfiError> {
    let trimmed = value.trim();
    let normalized = trimmed.to_ascii_lowercase().replace(['-', ' ', '/'], "_");
    let kind = match normalized.as_str() {
        "coauthorship"
        | "co_authorship"
        | "coauthorship_authors"
        | "co_authorship_authors"
        | "authors"
        | "author" => NetworkKind::Coauthorship(CoauthorshipEntity::Authors),
        "coauthorshipauthors" => NetworkKind::Coauthorship(CoauthorshipEntity::Authors),
        "coauthorship_organizations"
        | "co_authorship_organizations"
        | "organizations"
        | "affiliations" => NetworkKind::Coauthorship(CoauthorshipEntity::Organizations),
        "coauthorship_countries" | "co_authorship_countries" | "countries" => {
            NetworkKind::Coauthorship(CoauthorshipEntity::Countries)
        }
        "keyword"
        | "keywords"
        | "keyword_cooccurrence"
        | "keyword_co_occurrence"
        | "cooccurrence"
        | "co_occurrence"
        | "all_keywords" => NetworkKind::KeywordCooccurrence(KeywordField::All),
        "keywordcooccurrence" => NetworkKind::KeywordCooccurrence(KeywordField::All),
        "keyword_author" | "author_keywords" => {
            NetworkKind::KeywordCooccurrence(KeywordField::Author)
        }
        "keyword_index" | "index_keywords" => NetworkKind::KeywordCooccurrence(KeywordField::Index),
        "citation" | "citations" => NetworkKind::Citation,
        "bibliographic_coupling" | "coupling" => NetworkKind::BibliographicCoupling,
        "bibliographiccoupling" => NetworkKind::BibliographicCoupling,
        "cocitation"
        | "co_citation"
        | "cocitation_references"
        | "co_citation_references"
        | "references" => NetworkKind::Cocitation(CocitationAspect::References),
        "cocitation_sources" | "co_citation_sources" | "sources" => {
            NetworkKind::Cocitation(CocitationAspect::Sources)
        }
        "cocitation_authors" | "co_citation_authors" => {
            NetworkKind::Cocitation(CocitationAspect::Authors)
        }
        _ if trimmed.starts_with('{') || trimmed.starts_with('"') => {
            return serde_json::from_str::<NetworkKind>(trimmed)
                .map_err(|e| FfiError::InvalidInput(format!("network kind JSON: {e}")));
        }
        _ => {
            return Err(FfiError::InvalidInput(format!(
                "unknown network kind '{value}'"
            )));
        }
    };
    Ok(kind)
}

fn parse_projection_mode(value: &str) -> Result<ProjectionMode, FfiError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "raw" => Ok(ProjectionMode::Raw),
        "jaccard" => Ok(ProjectionMode::Jaccard),
        "cosine" => Ok(ProjectionMode::Cosine),
        _ => Err(FfiError::InvalidInput(format!(
            "unknown projection mode '{value}' (expected raw|jaccard|cosine)"
        ))),
    }
}

fn parse_thesaurus(value: Option<String>) -> Result<Option<Thesaurus>, FfiError> {
    let Some(json) = value else {
        return Ok(None);
    };
    if json.trim().is_empty() || json.trim() == "null" {
        return Ok(None);
    }
    let input: ThesaurusInput = serde_json::from_str(&json)
        .map_err(|e| FfiError::InvalidInput(format!("thesaurus JSON: {e}")))?;
    let entries = match input {
        ThesaurusInput::Entries(entries) | ThesaurusInput::Document { entries } => entries,
    };
    Thesaurus::from_entries(entries)
        .map(Some)
        .map_err(|e| FfiError::InvalidInput(format!("thesaurus JSON: {e}")))
}

fn map_render_core_error(err: CoreError) -> FfiError {
    match err {
        CoreError::Render(bibsna_render::RenderError::InvalidInput(message)) => {
            FfiError::InvalidInput(message)
        }
        other => map_core_error(other),
    }
}

fn map_vos_map_core_error(err: CoreError) -> FfiError {
    match err {
        CoreError::Render(bibsna_render::RenderError::InvalidInput(message))
        | CoreError::Model(bibsna_model::ModelError::InvalidInput(message))
        | CoreError::Model(bibsna_model::ModelError::LimitExceeded(message)) => {
            FfiError::InvalidInput(message)
        }
        other => map_render_core_error(other),
    }
}

const MAX_PNG_BYTE_PAYLOAD_BYTES: usize = 64 * 1024 * 1024;

fn check_cancellation(token: &CancellationToken) -> Result<(), FfiError> {
    token.check().map_err(|err| match err {
        bibsna_model::ModelError::Cancelled => FfiError::Cancelled,
        other => FfiError::Internal(other.to_string()),
    })
}

fn check_png_byte_len(len: usize) -> Result<(), FfiError> {
    if len > MAX_PNG_BYTE_PAYLOAD_BYTES {
        Err(FfiError::InvalidInput(format!(
            "PNG output size {len} bytes exceeds the 64 MiB limit"
        )))
    } else {
        Ok(())
    }
}

fn render_map_png_dpi_impl(
    graph_json: &str,
    positions_json: &str,
    clusters_json: Option<String>,
    dpi: f64,
    token: &CancellationToken,
) -> Result<Vec<u8>, FfiError> {
    check_cancellation(token)?;
    let graph = parse_graph(graph_json)?;
    let positions: Vec<(f64, f64)> = serde_json::from_str(positions_json)
        .map_err(|e| FfiError::InvalidInput(format!("positions JSON: {e}")))?;
    let clusters: Option<Vec<u32>> = parse_optional_json(clusters_json, "clusters")?;
    check_cancellation(token)?;
    let bytes = BibSnaEngine::new()
        .render_map_with_dpi(
            &graph,
            &positions,
            clusters.as_deref(),
            None,
            MapFormat::Png,
            dpi,
        )
        .map_err(map_render_core_error)?;
    check_cancellation(token)?;
    check_png_byte_len(bytes.len())?;
    Ok(bytes)
}

fn export_vosviewer_map_json_impl(
    graph_json: &str,
    positions_json: Option<&str>,
    clusters_json: Option<String>,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let graph = parse_graph(graph_json)?;
    let positions: Option<Vec<(f64, f64)>> = positions_json
        .map(|json| {
            serde_json::from_str(json)
                .map_err(|e| FfiError::InvalidInput(format!("positions JSON: {e}")))
        })
        .transpose()?;
    let clusters: Option<Vec<u32>> = parse_optional_json(clusters_json, "clusters")?;
    check_cancellation(token)?;
    let text = BibSnaEngine::new()
        .export_vosviewer_map_with_layout(
            &graph,
            positions.as_deref(),
            clusters.as_deref(),
            token,
            &None,
        )
        .map_err(map_vos_map_core_error)?;
    check_cancellation(token)?;
    Ok(text)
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

/// Biblionexa engine handle exposed to Android and other FFI callers.
#[derive(uniffi::Object)]
pub struct FfiEngine {
    engine: std::result::Result<Arc<BibSnaEngine>, EngineConfigError>,
    rayon_threads: u32,
}

impl FfiEngine {
    fn build(rayon_threads: u32, android_mode: bool) -> Self {
        let requested = usize::try_from(rayon_threads).unwrap_or(usize::MAX);
        let config = EngineConfig {
            rayon_threads: Some(requested),
            android_mode,
            ..EngineConfig::default()
        };
        let engine = BibSnaEngine::with_config(config).map(Arc::new);
        Self {
            engine,
            rayon_threads,
        }
    }

    /// Legacy Rust constructor. Initialization errors are retained and are
    /// returned by operations through [`FfiEngine::guard`], avoiding a panic
    /// on untrusted input. FFI callers use the fallible `new` constructor below.
    pub fn new(rayon_threads: u32) -> Self {
        Self::build(rayon_threads, false)
    }

    fn ensure_initialized(&self) -> Result<(), FfiError> {
        match &self.engine {
            Ok(_) => Ok(()),
            Err(error) => Err(map_engine_config_error(error)),
        }
    }

    fn guard<T, F>(&self, f: F) -> Result<T, FfiError>
    where
        F: FnOnce() -> Result<T, FfiError> + Send,
        T: Send,
    {
        match &self.engine {
            Ok(engine) => engine.run_in_pool(|| guard(f)),
            Err(error) => Err(map_engine_config_error(error)),
        }
    }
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

fn layout_graph_json_impl(
    graph_json: &str,
    request_json: &str,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let graph = parse_graph(graph_json)?;
    check_cancellation(token)?;
    let request: LayoutRequest = serde_json::from_str(request_json)
        .map_err(|error| FfiError::InvalidInput(format!("layout request JSON: {error}")))?;
    check_cancellation(token)?;
    let outcome = BibSnaEngine::new()
        .layout_graph(&graph, &request, token, &None)
        .map_err(map_layout_core_error)?;
    check_cancellation(token)?;
    let json = to_json(&outcome)?;
    check_cancellation(token)?;
    Ok(json)
}

fn ego_network_json_impl(
    graph_json: &str,
    seed_id: &str,
    max_hops: u32,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let graph = parse_graph(graph_json)?;
    let result = BibSnaEngine::new()
        .ego_network(&graph, seed_id, max_hops as usize, token, &None)
        .map_err(map_additive_core_error)?;
    check_cancellation(token)?;
    to_json(&result)
}

fn shortest_path_json_impl(
    graph_json: &str,
    source_id: &str,
    target_id: &str,
    weighted: bool,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let graph = parse_graph(graph_json)?;
    let result = BibSnaEngine::new()
        .shortest_path(&graph, source_id, target_id, weighted, token, &None)
        .map_err(map_additive_core_error)?;
    check_cancellation(token)?;
    to_json(&result)
}

fn validate_oql_json_impl(
    query: &str,
    api_key: Option<&str>,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let result = BibSnaEngine::new()
        .validate_oql(query, api_key, token)
        .map_err(map_openalex_core_error)?;
    check_cancellation(token)?;
    to_json(&result)
}

fn execute_oql_json_impl(
    query: &str,
    per_page: u32,
    cursor: Option<&str>,
    api_key: Option<&str>,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let result = BibSnaEngine::new()
        .execute_oql(query, per_page as usize, cursor, api_key, token, &None)
        .map_err(map_openalex_core_error)?;
    check_cancellation(token)?;
    to_json(&result)
}

fn search_works_json_impl(
    search: Option<&str>,
    filter: Option<&str>,
    per_page: u32,
    max_records: u32,
    api_key: Option<&str>,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let result = BibSnaEngine::new()
        .search_works(
            search,
            filter,
            per_page as usize,
            max_records as usize,
            api_key,
            token,
            &None,
        )
        .map_err(map_openalex_core_error)?;
    check_cancellation(token)?;
    to_json(&result)
}

fn build_network_json_impl(
    papers_json: &str,
    kind: &str,
    config_json: &str,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let papers = parse_papers(papers_json)?;
    let kind = parse_network_kind(kind)?;
    let config = parse_network_config(config_json)?;
    let built = BibSnaEngine::new()
        .build_network_with_progress(&papers, kind, &config, token, &None)
        .map_err(map_network_core_error)?;
    check_cancellation(token)?;
    to_json(&built)
}

fn bipartite_projection_json_impl(
    edges_json: &str,
    mode: &str,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let edges: Vec<BipartiteEdge> = serde_json::from_str(edges_json)
        .map_err(|e| FfiError::InvalidInput(format!("bipartite edges JSON: {e}")))?;
    let mode = parse_projection_mode(mode)?;
    let graph = BibSnaEngine::new()
        .bipartite_projection_with_progress(&edges, mode, token, &None)
        .map_err(map_network_core_error)?;
    check_cancellation(token)?;
    to_json(&graph)
}

fn term_network_json_impl(
    papers_json: &str,
    config_json: &str,
    nlp_config_json: &str,
    thesaurus_json: Option<String>,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let papers = parse_papers(papers_json)?;
    let config = parse_network_config(config_json)?;
    let nlp_config = parse_nlp_config(nlp_config_json)?;
    let thesaurus = parse_thesaurus(thesaurus_json)?;
    let mut built = BibSnaEngine::new()
        .term_network_with_progress(
            &papers,
            &config,
            &nlp_config,
            thesaurus.as_ref(),
            token,
            &None,
        )
        .map_err(map_network_core_error)?;
    if let Some(thesaurus) = thesaurus.as_ref() {
        for issue in &thesaurus.issues {
            built.diagnostics.push(format!("thesaurus: {issue:?}"));
        }
    }
    check_cancellation(token)?;
    to_json(&built)
}

fn relevant_terms_json_impl(
    papers_json: &str,
    nlp_config_json: &str,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let papers = parse_papers(papers_json)?;
    let nlp_config = parse_nlp_config(nlp_config_json)?;
    let terms = BibSnaEngine::new()
        .relevant_terms_with_progress(&papers, &nlp_config, token, &None)
        .map_err(map_network_core_error)?;
    check_cancellation(token)?;
    to_json(&terms)
}

fn callon_themes_json_impl(
    graph_json: &str,
    assignment_json: &str,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let graph = parse_graph(graph_json)?;
    let assignment: Vec<u32> = serde_json::from_str(assignment_json)
        .map_err(|e| FfiError::InvalidInput(format!("assignment JSON: {e}")))?;
    let result = BibSnaEngine::new()
        .callon_themes(&graph, &assignment, token, &None)
        .map_err(map_additive_core_error)?;
    check_cancellation(token)?;
    to_json(&result)
}

fn detect_bursts_json_impl(
    years_json: &str,
    counts_json: &str,
    scale: f64,
    gamma: f64,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let years: Vec<i32> = serde_json::from_str(years_json)
        .map_err(|e| FfiError::InvalidInput(format!("years JSON: {e}")))?;
    let counts: Vec<u64> = serde_json::from_str(counts_json)
        .map_err(|e| FfiError::InvalidInput(format!("counts JSON: {e}")))?;
    let result = BibSnaEngine::new()
        .detect_bursts(&years, &counts, scale, gamma, token, &None)
        .map_err(map_additive_core_error)?;
    check_cancellation(token)?;
    to_json(&result)
}

fn trend_topics_json_impl(
    term_years_json: &str,
    corpus_end_year: i32,
    top_n: u32,
    min_total: u32,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let term_years: Vec<(String, Vec<i32>)> = serde_json::from_str(term_years_json)
        .map_err(|e| FfiError::InvalidInput(format!("term years JSON: {e}")))?;
    let result = BibSnaEngine::new()
        .trend_topics(
            &term_years,
            corpus_end_year,
            top_n as usize,
            min_total as usize,
            token,
            &None,
        )
        .map_err(map_additive_core_error)?;
    check_cancellation(token)?;
    to_json(&result)
}

fn leiden_json_impl(
    graph_json: &str,
    resolution: f64,
    seed: u64,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let graph = parse_graph(graph_json)?;
    let result = BibSnaEngine::new()
        .leiden(&graph, resolution, seed, token, &None)
        .map_err(map_additive_core_error)?;
    check_cancellation(token)?;
    to_json(&result)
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
    check_cancellation(token)?;
    let doc = serde_json::json!({
        "paper_count": outcome.papers.len(),
        "papers": outcome.papers,
        "report": outcome.report,
    });
    let json = to_json(&doc)?;
    check_cancellation(token)?;
    Ok(json)
}

fn preview_csv_import_json_impl(
    content: &str,
    source_database: &str,
    mapping_json: Option<&str>,
    max_preview_rows: u32,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let mapping = parse_csv_mapping_json(mapping_json)?;
    let preview = BibSnaEngine::new()
        .preview_csv_import(
            content,
            source_database,
            mapping.as_deref(),
            max_preview_rows as usize,
            token,
            &None,
        )
        .map_err(map_csv_core_error)?;
    check_cancellation(token)?;
    to_json(&preview)
}

fn import_papers_mapped_json_impl(
    content: &str,
    source_database: &str,
    mapping_json: &str,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let mapping = parse_csv_mapping_json(Some(mapping_json))?.unwrap_or_default();
    let outcome = BibSnaEngine::new()
        .import_papers_with_mapping(content, source_database, &mapping, token, &None)
        .map_err(map_csv_core_error)?;
    check_cancellation(token)?;
    let doc = serde_json::json!({
        "paper_count": outcome.papers.len(),
        "papers": outcome.papers,
        "report": outcome.report,
    });
    let json = to_json(&doc)?;
    check_cancellation(token)?;
    Ok(json)
}

fn deduplicate_candidates_json_impl(
    papers_json: &str,
    config_json: Option<&str>,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let papers = parse_papers(papers_json)?;
    let config = parse_dedup_config(config_json)?;
    let outcome = BibSnaEngine::new()
        .deduplicate_papers(papers, &config, token, &None)
        .map_err(map_csv_core_error)?;
    check_cancellation(token)?;
    // This additive envelope deliberately exposes candidates only. The legacy
    // automatic-dedup envelope and its fused `papers` payload are unchanged.
    let json = to_json(&serde_json::json!({ "audit": outcome.audit }))?;
    check_cancellation(token)?;
    Ok(json)
}

fn deduplicate_with_decisions_json_impl(
    papers_json: &str,
    audit_json: &str,
    decisions_json: &str,
    config_json: Option<&str>,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let papers = parse_papers(papers_json)?;
    let audit: Vec<DedupAuditEntry> = serde_json::from_str(audit_json)
        .map_err(|e| FfiError::InvalidInput(format!("dedup audit JSON: {e}")))?;
    let decisions: Vec<DedupPairDecision> = serde_json::from_str(decisions_json)
        .map_err(|e| FfiError::InvalidInput(format!("dedup decisions JSON: {e}")))?;
    let config = parse_dedup_config(config_json)?;
    let outcome = BibSnaEngine::new()
        .deduplicate_papers_with_decisions(papers, &audit, &decisions, &config, token, &None)
        .map_err(map_csv_core_error)?;
    check_cancellation(token)?;
    to_json(&outcome)
}

fn anonymize_papers_json_impl(
    papers_json: &str,
    anonymize_affiliations: bool,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let papers = parse_papers(papers_json)?;
    let result = BibSnaEngine::new()
        .anonymize_papers(&papers, anonymize_affiliations, token)
        .map_err(map_csv_core_error)?;
    check_cancellation(token)?;
    // author_map and affiliation_map are private restoration data. They are
    // deliberately not part of the sharing-specific envelope below.
    to_json(&result)
}

fn restore_papers_json_impl(
    papers_json: &str,
    author_map_json: &str,
    affiliation_map_json: &str,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let papers = parse_papers(papers_json)?;
    let author_map = parse_string_map(author_map_json, "author map")?;
    let affiliation_map = parse_string_map(affiliation_map_json, "affiliation map")?;
    let restored = BibSnaEngine::new()
        .restore_papers(&papers, &author_map, &affiliation_map, token)
        .map_err(map_csv_core_error)?;
    check_cancellation(token)?;
    to_json(&serde_json::json!({ "papers": restored }))
}

fn anonymized_papers_for_sharing_json_impl(
    papers_json: &str,
    anonymize_affiliations: bool,
    token: &CancellationToken,
) -> Result<String, FfiError> {
    check_cancellation(token)?;
    let papers = parse_papers(papers_json)?;
    let shared = BibSnaEngine::new()
        .anonymized_papers_for_sharing(&papers, anonymize_affiliations, token)
        .map_err(map_csv_core_error)?;
    check_cancellation(token)?;
    // No pseudonym map or raw source metadata is included in this envelope.
    to_json(&serde_json::json!({ "papers": shared }))
}

#[uniffi::export]
impl FfiEngine {
    /// Fallible UniFFI constructor. The foreign primary constructor remains
    /// `FfiEngine(rayon_threads)`; invalid counts and pool allocation failures
    /// cross the boundary as `FfiError` instead of panicking.
    #[uniffi::constructor(name = "new")]
    pub fn create(rayon_threads: u32) -> Result<Self, FfiError> {
        let engine = Self::build(rayon_threads, false);
        engine.ensure_initialized()?;
        Ok(engine)
    }

    /// Additive constructor with explicit platform mode. Android mode caps
    /// the dedicated pool at four workers; desktop mode permits 1–64.
    #[uniffi::constructor(name = "new_with_mode")]
    pub fn create_with_mode(rayon_threads: u32, android_mode: bool) -> Result<Self, FfiError> {
        let engine = Self::build(rayon_threads, android_mode);
        engine.ensure_initialized()?;
        Ok(engine)
    }

    /// Core crate version.
    pub fn core_version(&self) -> String {
        bibsna_core::VERSION.to_string()
    }

    /// Frozen contract version.
    pub fn contract_version(&self) -> String {
        bibsna_core::CONTRACT_VERSION.to_string()
    }

    /// Actual dedicated-pool worker count for a valid engine. For an engine
    /// whose legacy Rust initialization failed, this returns the requested
    /// value; operations on that engine return the initialization error.
    pub fn rayon_threads(&self) -> u32 {
        match &self.engine {
            Ok(engine) => u32::try_from(engine.job_pool_size()).unwrap_or(u32::MAX),
            Err(_) => self.rayon_threads,
        }
    }

    /// Bundled SQLite runtime version.
    pub fn sqlite_version(&self) -> String {
        BibSnaEngine::new().sqlite_version()
    }

    /// Run the deterministic self-check; returns JSON.
    pub fn self_check_json(&self) -> Result<String, FfiError> {
        self.guard(|| {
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
        self.guard(|| {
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
        self.guard(|| {
            analyze_graph_json_impl(graph_json, seed, layout, exact_betweenness, &token.token)
        })
    }

    /// Compute a layout from an adjacently tagged `LayoutRequest` JSON value.
    ///
    /// Examples use `{"layout":"circular","parameters":{...}}`,
    /// `{"layout":"radial","parameters":{...}}`, or
    /// `{"layout":"auto","parameters":{...}}`. A wholly empty `{}` request is
    /// rejected because `layout` is required. The result contains the selected
    /// preset, positions, and optional display-only radial edges.
    pub fn layout_graph_json(
        &self,
        graph_json: &str,
        request_json: &str,
    ) -> Result<String, FfiError> {
        self.guard(|| layout_graph_json_impl(graph_json, request_json, &CancellationToken::new()))
    }

    /// Cancellable variant of [`FfiEngine::layout_graph_json`].
    pub fn layout_graph_json_cancellable(
        &self,
        graph_json: &str,
        request_json: &str,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| layout_graph_json_impl(graph_json, request_json, &token.token))
    }

    /// Build a bibliometric network from a JSON array of `PaperRecord`.
    ///
    /// `kind` accepts friendly names such as `co-authorship`, `keyword`,
    /// `citation`, `bibliographic-coupling`, and `co-citation`, or a JSON
    /// representation of `NetworkKind`. `config_json` uses `NetworkBuildConfig`
    /// and may be `{}` to select defaults. The result is a JSON `BuiltNetwork`
    /// with `graph`, `parameters`, and `diagnostics` fields. `cancel` is the
    /// requested cooperative cancellation handle.
    pub fn build_network_json(
        &self,
        papers_json: &str,
        kind: &str,
        config_json: &str,
        cancel: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| build_network_json_impl(papers_json, kind, config_json, &cancel.token))
    }

    /// Alias for the cancellable `build_network_json` entry point.
    /// The synchronous UniFFI boundary does not retain a UI progress listener;
    /// Rust callers can use `build_network_with_progress` directly.
    pub fn build_network_json_cancellable(
        &self,
        papers_json: &str,
        kind: &str,
        config_json: &str,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| build_network_json_impl(papers_json, kind, config_json, &token.token))
    }

    /// Non-cancellable convenience variant using a fresh token.
    pub fn build_network_json_sync(
        &self,
        papers_json: &str,
        kind: &str,
        config_json: &str,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            build_network_json_impl(papers_json, kind, config_json, &CancellationToken::new())
        })
    }

    /// Project a JSON array of weighted bipartite edges onto left-mode nodes.
    ///
    /// `edges_json` contains `[{"left": string, "right": string, "weight":
    /// number}, ...]`; duplicate left/right pairs are summed. `mode` is
    /// case-insensitive `raw`, `jaccard`, or `cosine` (the serde spellings
    /// `Raw`, `Jaccard`, and `Cosine` are therefore accepted too). The result
    /// is a JSON `Graph`, not a `BuiltNetwork` envelope. This convenience
    /// method uses a fresh token; use the cancellable variant to share one.
    pub fn bipartite_projection_json(
        &self,
        edges_json: &str,
        mode: &str,
    ) -> Result<String, FfiError> {
        self.guard(|| bipartite_projection_json_impl(edges_json, mode, &CancellationToken::new()))
    }

    /// Cancellable variant of `bipartite_projection_json` with the same JSON
    /// graph envelope and cooperative checkpoints inside the projection.
    pub fn bipartite_projection_json_cancellable(
        &self,
        edges_json: &str,
        mode: &str,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| bipartite_projection_json_impl(edges_json, mode, &token.token))
    }

    /// Build a term co-occurrence network from paper titles and abstracts.
    ///
    /// `config_json` is a `NetworkBuildConfig` object. `nlp_config_json` accepts
    /// the additive NLP config schema documented in the core contract. The
    /// optional thesaurus is an array of `{label, replace_by}` entries or an
    /// object with an `entries` array. The result has the same `BuiltNetwork`
    /// envelope as `build_network_json`; `cancel` is the cancellation handle.
    pub fn term_network_json(
        &self,
        papers_json: &str,
        config_json: &str,
        nlp_config_json: &str,
        thesaurus_json: Option<String>,
        cancel: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            term_network_json_impl(
                papers_json,
                config_json,
                nlp_config_json,
                thesaurus_json,
                &cancel.token,
            )
        })
    }

    /// Alias for the cancellable `term_network_json` entry point.
    pub fn term_network_json_cancellable(
        &self,
        papers_json: &str,
        config_json: &str,
        nlp_config_json: &str,
        thesaurus_json: Option<String>,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            term_network_json_impl(
                papers_json,
                config_json,
                nlp_config_json,
                thesaurus_json,
                &token.token,
            )
        })
    }

    /// Non-cancellable convenience variant using a fresh token.
    pub fn term_network_json_sync(
        &self,
        papers_json: &str,
        config_json: &str,
        nlp_config_json: &str,
        thesaurus_json: Option<String>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            term_network_json_impl(
                papers_json,
                config_json,
                nlp_config_json,
                thesaurus_json,
                &CancellationToken::new(),
            )
        })
    }

    /// Select relevant terms from paper titles and abstracts as a JSON array.
    /// Each item contains `term`, `score`, and `method`. `cancel` is the
    /// requested cooperative cancellation handle.
    pub fn relevant_terms_json(
        &self,
        papers_json: &str,
        nlp_config_json: &str,
        cancel: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| relevant_terms_json_impl(papers_json, nlp_config_json, &cancel.token))
    }

    /// Alias for the cancellable `relevant_terms_json` entry point.
    pub fn relevant_terms_json_cancellable(
        &self,
        papers_json: &str,
        nlp_config_json: &str,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| relevant_terms_json_impl(papers_json, nlp_config_json, &token.token))
    }

    /// Non-cancellable convenience variant using a fresh token.
    pub fn relevant_terms_json_sync(
        &self,
        papers_json: &str,
        nlp_config_json: &str,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            relevant_terms_json_impl(papers_json, nlp_config_json, &CancellationToken::new())
        })
    }

    /// Return an induced ego network within `max_hops` of `seed_id` as JSON.
    /// Directed graphs follow outgoing edges; undirected graphs follow both
    /// directions. Use `ego_network_json_cancellable` for cooperative cancellation.
    pub fn ego_network_json(
        &self,
        graph_json: &str,
        seed_id: &str,
        max_hops: u32,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            ego_network_json_impl(graph_json, seed_id, max_hops, &CancellationToken::new())
        })
    }

    /// Cancellable variant of `ego_network_json` with the same JSON envelope.
    /// Core callers can additionally supply a `ProgressCallback`; this
    /// synchronous UniFFI boundary intentionally has no retained UI listener.
    pub fn ego_network_json_cancellable(
        &self,
        graph_json: &str,
        seed_id: &str,
        max_hops: u32,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| ego_network_json_impl(graph_json, seed_id, max_hops, &token.token))
    }

    /// Return a shortest path as JSON. `weighted=false` uses BFS hops and
    /// `weighted=true` uses non-negative edge costs with Dijkstra. A
    /// disconnected target returns `reachable=false` and an empty path.
    pub fn shortest_path_json(
        &self,
        graph_json: &str,
        source_id: &str,
        target_id: &str,
        weighted: bool,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            shortest_path_json_impl(
                graph_json,
                source_id,
                target_id,
                weighted,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `shortest_path_json` with the same JSON envelope.
    pub fn shortest_path_json_cancellable(
        &self,
        graph_json: &str,
        source_id: &str,
        target_id: &str,
        weighted: bool,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            shortest_path_json_impl(graph_json, source_id, target_id, weighted, &token.token)
        })
    }

    /// Compute Callon themes from a graph and cluster assignment JSON.
    pub fn callon_themes_json(
        &self,
        graph_json: &str,
        assignment_json: &str,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            callon_themes_json_impl(graph_json, assignment_json, &CancellationToken::new())
        })
    }

    /// Cancellable variant of `callon_themes_json` with the same JSON envelope.
    pub fn callon_themes_json_cancellable(
        &self,
        graph_json: &str,
        assignment_json: &str,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| callon_themes_json_impl(graph_json, assignment_json, &token.token))
    }

    /// Detect bursts from yearly counts and return a JSON array.
    pub fn detect_bursts_json(
        &self,
        years_json: &str,
        counts_json: &str,
        scale: f64,
        gamma: f64,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            detect_bursts_json_impl(
                years_json,
                counts_json,
                scale,
                gamma,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `detect_bursts_json` with the same JSON envelope.
    pub fn detect_bursts_json_cancellable(
        &self,
        years_json: &str,
        counts_json: &str,
        scale: f64,
        gamma: f64,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| detect_bursts_json_impl(years_json, counts_json, scale, gamma, &token.token))
    }

    /// Rank trend topics from `[[term, [year, ...]], ...]` JSON input.
    pub fn trend_topics_json(
        &self,
        term_years_json: &str,
        corpus_end_year: i32,
        top_n: u32,
        min_total: u32,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            trend_topics_json_impl(
                term_years_json,
                corpus_end_year,
                top_n,
                min_total,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `trend_topics_json` with the same JSON envelope.
    pub fn trend_topics_json_cancellable(
        &self,
        term_years_json: &str,
        corpus_end_year: i32,
        top_n: u32,
        min_total: u32,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            trend_topics_json_impl(
                term_years_json,
                corpus_end_year,
                top_n,
                min_total,
                &token.token,
            )
        })
    }

    /// Detect Leiden communities and return assignment/count/modularity/
    /// iterations as JSON. The synchronous FFI boundary has no retained UI
    /// progress listener; Rust callers can use `ProgressCallback` directly.
    pub fn leiden_json(
        &self,
        graph_json: &str,
        resolution: f64,
        seed: u64,
    ) -> Result<String, FfiError> {
        self.guard(|| leiden_json_impl(graph_json, resolution, seed, &CancellationToken::new()))
    }

    /// Cancellable variant of `leiden_json` with the same JSON envelope.
    pub fn leiden_json_cancellable(
        &self,
        graph_json: &str,
        resolution: f64,
        seed: u64,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| leiden_json_impl(graph_json, resolution, seed, &token.token))
    }

    /// Validate an OpenAlex OQL query and return the server verdict as a JSON
    /// string. `api_key` is optional and is used only in the Authorization
    /// header for this call; it is never retained by `FfiEngine`.
    pub fn validate_oql_json(
        &self,
        query: &str,
        api_key: Option<String>,
    ) -> Result<String, FfiError> {
        self.guard(|| validate_oql_json_impl(query, api_key.as_deref(), &CancellationToken::new()))
    }

    /// Cancellable variant of `validate_oql_json` with the same JSON envelope.
    pub fn validate_oql_json_cancellable(
        &self,
        query: &str,
        api_key: Option<String>,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| validate_oql_json_impl(query, api_key.as_deref(), &token.token))
    }

    /// Execute one OpenAlex OQL page and return its paper-list JSON envelope.
    /// `cursor` is optional; pass it back to request a continuation page.
    pub fn execute_oql_json(
        &self,
        query: &str,
        per_page: u32,
        cursor: Option<String>,
        api_key: Option<String>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            execute_oql_json_impl(
                query,
                per_page,
                cursor.as_deref(),
                api_key.as_deref(),
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `execute_oql_json` with the same JSON envelope.
    pub fn execute_oql_json_cancellable(
        &self,
        query: &str,
        per_page: u32,
        cursor: Option<String>,
        api_key: Option<String>,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            execute_oql_json_impl(
                query,
                per_page,
                cursor.as_deref(),
                api_key.as_deref(),
                &token.token,
            )
        })
    }

    /// Search OpenAlex works with cursor pagination and return paper-list JSON.
    /// `max_records` and page/response limits use the core defaults. The
    /// optional API key is supplied explicitly by the UI for this call.
    #[allow(clippy::too_many_arguments)]
    pub fn search_works_json(
        &self,
        search: Option<String>,
        filter: Option<String>,
        per_page: u32,
        max_records: u32,
        api_key: Option<String>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            search_works_json_impl(
                search.as_deref(),
                filter.as_deref(),
                per_page,
                max_records,
                api_key.as_deref(),
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `search_works_json` with the same JSON envelope.
    /// Core progress is available to Rust callers; this synchronous boundary
    /// does not retain a UI progress listener.
    #[allow(clippy::too_many_arguments)]
    pub fn search_works_json_cancellable(
        &self,
        search: Option<String>,
        filter: Option<String>,
        per_page: u32,
        max_records: u32,
        api_key: Option<String>,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            search_works_json_impl(
                search.as_deref(),
                filter.as_deref(),
                per_page,
                max_records,
                api_key.as_deref(),
                &token.token,
            )
        })
    }

    /// Import a graph from text content; returns the graph as JSON.
    ///
    /// `format` is one of `"gexf"`, `"graphml"`, `"gml"`, `"pajek"`,
    /// `"vos_json"`, `"vos_map"`, `"edge_list_csv"`, `"node_list_csv"`.
    pub fn import_graph_json(&self, content: &str, format: &str) -> Result<String, FfiError> {
        self.guard(|| {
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
        self.guard(|| {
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
        self.guard(|| {
            import_papers_summary_json_impl(content, format, source_database, &token.token)
        })
    }

    /// Preview CSV headers, resolved column mapping, and up to 1000 parsed
    /// records. `mapping_json` accepts an entry array or a source-column object;
    /// `None`/`null` uses automatic aliases. The report describes the full input.
    pub fn preview_csv_import_json(
        &self,
        content: &str,
        source_database: &str,
        mapping_json: Option<String>,
        max_preview_rows: u32,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            preview_csv_import_json_impl(
                content,
                source_database,
                mapping_json.as_deref(),
                max_preview_rows,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `preview_csv_import_json`.
    pub fn preview_csv_import_json_cancellable(
        &self,
        content: &str,
        source_database: &str,
        mapping_json: Option<String>,
        max_preview_rows: u32,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            preview_csv_import_json_impl(
                content,
                source_database,
                mapping_json.as_deref(),
                max_preview_rows,
                &token.token,
            )
        })
    }

    /// Import CSV using an explicit mapping preset. The output uses the same
    /// `paper_count`/`papers`/`report` envelope as the legacy import method;
    /// that legacy method and its signature are unchanged.
    pub fn import_papers_mapped_json(
        &self,
        content: &str,
        source_database: &str,
        mapping_json: &str,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            import_papers_mapped_json_impl(
                content,
                source_database,
                mapping_json,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `import_papers_mapped_json`.
    pub fn import_papers_mapped_json_cancellable(
        &self,
        content: &str,
        source_database: &str,
        mapping_json: &str,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            import_papers_mapped_json_impl(content, source_database, mapping_json, &token.token)
        })
    }

    /// Run CORE deduplication candidate matching and return only the candidate
    /// audit. `papers_json` is a JSON array of `PaperRecord`; `config_json` is
    /// an optional `DedupConfig` JSON value (`null`, empty, or omitted selects
    /// defaults). The response is `{ "audit": [DedupAuditEntry...] }`, ready to
    /// be passed as `audit_json` to `deduplicate_with_decisions_json`.
    pub fn deduplicate_candidates_json(
        &self,
        papers_json: String,
        config_json: Option<String>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            deduplicate_candidates_json_impl(
                &papers_json,
                config_json.as_deref(),
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `deduplicate_candidates_json`.
    pub fn deduplicate_candidates_json_cancellable(
        &self,
        papers_json: String,
        config_json: Option<String>,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            deduplicate_candidates_json_impl(&papers_json, config_json.as_deref(), &token.token)
        })
    }

    /// Apply per-pair deduplication review decisions to original papers and a
    /// candidate audit. The first three inputs are JSON arrays and
    /// `config_json` is an optional `DedupConfig` JSON value. Decisions use
    /// `merge`, `split`, or `defer`; omitted candidates remain deferred.
    /// The response is `{ "papers": [...], "audit": [...] }`, with a
    /// `decision` field added to each reviewed audit entry.
    pub fn deduplicate_with_decisions_json(
        &self,
        papers_json: String,
        audit_json: String,
        decisions_json: String,
        config_json: Option<String>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            deduplicate_with_decisions_json_impl(
                &papers_json,
                &audit_json,
                &decisions_json,
                config_json.as_deref(),
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `deduplicate_with_decisions_json`.
    pub fn deduplicate_with_decisions_json_cancellable(
        &self,
        papers_json: String,
        audit_json: String,
        decisions_json: String,
        config_json: Option<String>,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            deduplicate_with_decisions_json_impl(
                &papers_json,
                &audit_json,
                &decisions_json,
                config_json.as_deref(),
                &token.token,
            )
        })
    }

    /// Structurally pseudonymize paper authors and optionally affiliations.
    /// The response contains `papers`, `author_map`, and `affiliation_map`.
    /// The maps are private restoration data and must not be publicly exported.
    pub fn anonymize_papers_json(
        &self,
        papers_json: &str,
        anonymize_affiliations: bool,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            anonymize_papers_json_impl(
                papers_json,
                anonymize_affiliations,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `anonymize_papers_json`.
    pub fn anonymize_papers_json_cancellable(
        &self,
        papers_json: &str,
        anonymize_affiliations: bool,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| anonymize_papers_json_impl(papers_json, anonymize_affiliations, &token.token))
    }

    /// Restore author/affiliation labels with private mapping JSON objects.
    /// Unknown pseudonyms are preserved rather than discarded.
    pub fn restore_papers_json(
        &self,
        papers_json: &str,
        author_map_json: &str,
        affiliation_map_json: &str,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            restore_papers_json_impl(
                papers_json,
                author_map_json,
                affiliation_map_json,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `restore_papers_json`.
    pub fn restore_papers_json_cancellable(
        &self,
        papers_json: &str,
        author_map_json: &str,
        affiliation_map_json: &str,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            restore_papers_json_impl(
                papers_json,
                author_map_json,
                affiliation_map_json,
                &token.token,
            )
        })
    }

    /// Lossy sharing export: pseudonymized identities plus removal of direct
    /// identifiers, titles, abstracts, raw metadata, URLs, references, and
    /// other potentially identifying fields. No private mapping is returned.
    pub fn anonymized_papers_for_sharing_json(
        &self,
        papers_json: &str,
        anonymize_affiliations: bool,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            anonymized_papers_for_sharing_json_impl(
                papers_json,
                anonymize_affiliations,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `anonymized_papers_for_sharing_json`.
    pub fn anonymized_papers_for_sharing_json_cancellable(
        &self,
        papers_json: &str,
        anonymize_affiliations: bool,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            anonymized_papers_for_sharing_json_impl(
                papers_json,
                anonymize_affiliations,
                &token.token,
            )
        })
    }

    /// Export a graph (JSON input) to a text format.
    ///
    /// `format` is one of `"gexf"`, `"graphml"`, `"gml"`, `"pajek"`,
    /// `"edge_csv"`, `"vos_json"`, `"vos_map"`. The `.map` form exports node
    /// items from attributes; use `export_vosviewer_map_json` to supply an
    /// explicit analysis layout and cluster assignment.
    pub fn export_graph_text(&self, graph_json: &str, format: &str) -> Result<String, FfiError> {
        self.guard(|| {
            let graph = parse_graph(graph_json)?;
            if format == "vos_map" {
                return BibSnaEngine::new()
                    .export_vosviewer_map(&graph)
                    .map_err(map_vos_map_core_error);
            }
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

    /// Export VOSviewer `.map` node items as UTF-8 tab-separated text.
    /// Optional `positions_json` and `clusters_json` arrays must align with
    /// `graph.nodes`; omitted values use the corresponding node attributes.
    pub fn export_vosviewer_map_json(
        &self,
        graph_json: &str,
        positions_json: Option<String>,
        clusters_json: Option<String>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            export_vosviewer_map_json_impl(
                graph_json,
                positions_json.as_deref(),
                clusters_json,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `export_vosviewer_map_json` with the same text
    /// output and optional layout/cluster inputs.
    pub fn export_vosviewer_map_json_cancellable(
        &self,
        graph_json: &str,
        positions_json: Option<String>,
        clusters_json: Option<String>,
        token: Arc<FfiCancellationToken>,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            export_vosviewer_map_json_impl(
                graph_json,
                positions_json.as_deref(),
                clusters_json,
                &token.token,
            )
        })
    }

    /// Render a PNG at an explicit DPI and return owned PNG bytes.
    ///
    /// `clusters_json` is an optional JSON array aligned with `graph.nodes`.
    /// `None` gives every node the renderer's default cluster (one community).
    /// The core facade's default PNG options are used: 960x720 logical pixels
    /// at 96 DPI with a white background. Output is limited to 64 MiB.
    pub fn render_map_png_dpi(
        &self,
        graph_json: &str,
        positions_json: &str,
        clusters_json: Option<String>,
        dpi: f64,
    ) -> Result<Vec<u8>, FfiError> {
        self.guard(|| {
            render_map_png_dpi_impl(
                graph_json,
                positions_json,
                clusters_json,
                dpi,
                &CancellationToken::new(),
            )
        })
    }

    /// Cancellable variant of `render_map_png_dpi`.
    ///
    /// The token is checked before rendering and again after rendering. There
    /// is no per-tile progress callback; the operation is treated as short.
    pub fn render_map_png_dpi_cancellable(
        &self,
        graph_json: &str,
        positions_json: &str,
        clusters_json: Option<String>,
        dpi: f64,
        token: Arc<FfiCancellationToken>,
    ) -> Result<Vec<u8>, FfiError> {
        self.guard(|| {
            render_map_png_dpi_impl(graph_json, positions_json, clusters_json, dpi, &token.token)
        })
    }

    /// Convert a JSON array of `PaperRecord` into neutral `papers.json`.
    pub fn papers_json(&self, papers_json: &str) -> Result<String, FfiError> {
        self.guard(|| {
            let papers: Vec<PaperRecord> = serde_json::from_str(papers_json)
                .map_err(|e| FfiError::InvalidInput(format!("papers JSON: {e}")))?;
            BibSnaEngine::new()
                .export_papers_json(&papers)
                .map_err(map_core_error)
        })
    }

    /// Build and validate a neutral `network_snapshot.json` document.
    ///
    /// Positions and cluster assignments must be aligned with graph node
    /// order. `parameters_json` uses the `SnapshotParameters` schema.
    pub fn network_snapshot_json(
        &self,
        graph_json: &str,
        positions_json: &str,
        clusters_json: &str,
        parameters_json: &str,
    ) -> Result<String, FfiError> {
        self.guard(|| {
            let graph = parse_graph(graph_json)?;
            let positions: Vec<(f64, f64)> = serde_json::from_str(positions_json)
                .map_err(|e| FfiError::InvalidInput(format!("positions JSON: {e}")))?;
            let clusters: Vec<u32> = serde_json::from_str(clusters_json)
                .map_err(|e| FfiError::InvalidInput(format!("clusters JSON: {e}")))?;
            let parameters: SnapshotParameters = serde_json::from_str(parameters_json)
                .map_err(|e| FfiError::InvalidInput(format!("parameters JSON: {e}")))?;
            let snapshot = NetworkSnapshot::from_parts(graph, &positions, &clusters, parameters)
                .map_err(map_core_error)?;
            BibSnaEngine::new()
                .export_network_snapshot_json(&snapshot)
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
        self.guard(|| {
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
        self.guard(|| {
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
        self.guard(|| {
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
    use bibsna_core::OpenAlexFetchOutcome;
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
    fn dedup_candidates_json_returns_review_ready_audit() {
        let mut papers = vec![
            PaperRecord::new("a"),
            PaperRecord::new("b"),
            PaperRecord::new("c"),
        ];
        papers[0].doi = Some("10.1000/shared".to_string());
        papers[1].doi = Some("10.1000/shared".to_string());
        papers[2].doi = Some("10.1000/unique".to_string());
        let papers_json = serde_json::to_string(&papers).expect("papers json");
        let engine = FfiEngine::new(1);

        let text = engine
            .deduplicate_candidates_json(papers_json.clone(), None)
            .expect("candidate JSON");
        let document: serde_json::Value = serde_json::from_str(&text).expect("candidate document");
        assert_eq!(document.as_object().map(|object| object.len()), Some(1));
        assert!(document.get("papers").is_none());
        let audit = document["audit"].as_array().expect("candidate audit");
        assert_eq!(audit.len(), 1);
        assert_eq!(audit[0]["record_a"], "a");
        assert_eq!(audit[0]["record_b"], "b");
        assert_eq!(audit[0]["strategy"], "exact-doi");
        assert_eq!(audit[0]["similarity"].as_f64(), Some(1.0));

        // The exact array returned by the candidate API is accepted by the
        // review API, including its deterministic audit ordering.
        let reviewed = engine
            .deduplicate_with_decisions_json(
                papers_json,
                document["audit"].to_string(),
                "[]".to_string(),
                None,
            )
            .expect("review from candidate JSON");
        let reviewed: serde_json::Value = serde_json::from_str(&reviewed).expect("review document");
        assert_eq!(reviewed["papers"].as_array().map(Vec::len), Some(3));
        assert_eq!(reviewed["audit"][0]["decision"], "defer");
        assert_eq!(reviewed["audit"][0]["audit_index"].as_u64(), Some(0));
        assert_eq!(reviewed["audit"][0]["record_a_index"].as_u64(), Some(0));
        assert_eq!(reviewed["audit"][0]["record_b_index"].as_u64(), Some(1));
    }

    #[test]
    fn dedup_candidates_json_honors_config_and_cancellation() {
        let mut papers = vec![PaperRecord::new("fuzzy-a"), PaperRecord::new("fuzzy-b")];
        papers[0].title = Some("Deep Neural Networks for Graph Learning".to_string());
        papers[1].title = Some("Deep Neural Network for Graph Learning".to_string());
        for paper in &mut papers {
            paper.publication_year = Some(2020);
            paper.authors = vec!["Smith, Jane".to_string()];
        }
        let papers_json = serde_json::to_string(&papers).expect("papers json");
        let engine = FfiEngine::new(1);

        let default = engine
            .deduplicate_candidates_json(papers_json.clone(), None)
            .expect("default candidate JSON");
        let default: serde_json::Value =
            serde_json::from_str(&default).expect("default candidate document");
        assert_eq!(default["audit"].as_array().map(Vec::len), Some(1));

        let config = DedupConfig {
            use_fuzzy: false,
            ..DedupConfig::default()
        };
        let config_json = serde_json::to_string(&config).expect("config json");
        let without_fuzzy = engine
            .deduplicate_candidates_json(papers_json.clone(), Some(config_json))
            .expect("candidate JSON without fuzzy matching");
        let without_fuzzy: serde_json::Value =
            serde_json::from_str(&without_fuzzy).expect("candidate document");
        assert_eq!(without_fuzzy["audit"].as_array().map(Vec::len), Some(0));

        assert!(matches!(
            engine.deduplicate_candidates_json(papers_json.clone(), Some("{".to_string())),
            Err(FfiError::InvalidInput(_))
        ));
        assert!(matches!(
            engine.deduplicate_candidates_json("{".to_string(), None),
            Err(FfiError::InvalidInput(_))
        ));

        let token = FfiCancellationToken::new();
        token.cancel();
        assert!(matches!(
            engine.deduplicate_candidates_json_cancellable(papers_json, None, token),
            Err(FfiError::Cancelled)
        ));
    }

    #[test]
    fn dedup_review_json_applies_decisions_and_checks_cancellation() {
        let mut papers = vec![
            PaperRecord::new("a"),
            PaperRecord::new("b"),
            PaperRecord::new("c"),
        ];
        for paper in &mut papers {
            paper.publication_year = Some(2020);
            paper.authors = vec!["Smith, Jane".to_string()];
        }
        papers[0].title = Some("A".to_string());
        papers[0].doi = Some("10.1000/x".to_string());
        papers[1].title = Some("B".to_string());
        papers[1].doi = Some("10.1000/x".to_string());
        papers[2].title = Some("B".to_string());
        papers[2].doi = Some("10.1000/y".to_string());
        let audit = BibSnaEngine::new()
            .deduplicate_papers(
                papers.clone(),
                &DedupConfig::default(),
                &CancellationToken::new(),
                &None,
            )
            .expect("automatic candidate audit")
            .audit;
        let decisions = vec![
            DedupPairDecision {
                record_a: "a".to_string(),
                record_b: "b".to_string(),
                decision: bibsna_core::DedupDecision::Merge,
                audit_index: None,
            },
            DedupPairDecision {
                record_a: "b".to_string(),
                record_b: "c".to_string(),
                decision: bibsna_core::DedupDecision::Defer,
                audit_index: None,
            },
        ];
        let papers_json = serde_json::to_string(&papers).expect("papers json");
        let audit_json = serde_json::to_string(&audit).expect("audit json");
        let decisions_json = serde_json::to_string(&decisions).expect("decisions json");
        let engine = FfiEngine::new(1);
        let text = engine
            .deduplicate_with_decisions_json(
                papers_json.clone(),
                audit_json.clone(),
                decisions_json.clone(),
                None,
            )
            .expect("review JSON");
        let document: serde_json::Value = serde_json::from_str(&text).expect("review document");
        assert_eq!(document["papers"].as_array().map(Vec::len), Some(2));
        assert_eq!(document["audit"][0]["decision"], "merge");
        assert_eq!(document["audit"][1]["decision"], "defer");

        let explicit_config = serde_json::to_string(&DedupConfig::default()).expect("config json");
        for config in [
            Some(String::new()),
            Some("null".to_string()),
            Some(explicit_config),
        ] {
            let text = engine
                .deduplicate_with_decisions_json(
                    papers_json.clone(),
                    audit_json.clone(),
                    decisions_json.clone(),
                    config,
                )
                .expect("review JSON with optional config");
            let document: serde_json::Value = serde_json::from_str(&text).expect("review document");
            assert_eq!(document["papers"].as_array().map(Vec::len), Some(2));
        }

        let token = FfiCancellationToken::new();
        token.cancel();
        let cancelled = engine.deduplicate_with_decisions_json_cancellable(
            papers_json,
            audit_json,
            decisions_json,
            None,
            token,
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
    }

    #[test]
    fn engine_constructor_validates_thread_counts_without_panicking() {
        let legacy = FfiEngine::new(0);
        assert!(matches!(
            legacy.self_check_json(),
            Err(FfiError::InvalidInput(_))
        ));
        assert!(matches!(
            FfiEngine::create(0),
            Err(FfiError::InvalidInput(_))
        ));
        assert!(matches!(
            FfiEngine::create(u32::MAX),
            Err(FfiError::InvalidInput(_))
        ));

        let android = FfiEngine::create_with_mode(8, true).expect("Android pool");
        assert_eq!(android.rayon_threads(), 4);
        let desktop = FfiEngine::create_with_mode(8, false).expect("desktop pool");
        assert_eq!(desktop.rayon_threads(), 8);
    }

    fn network_papers_json() -> String {
        let papers = vec![
            PaperRecord {
                id: "p1".to_string(),
                title: Some("Neural networks".to_string()),
                abstract_text: Some("Graph learning systems".to_string()),
                authors: vec!["Ada".to_string(), "Ben".to_string()],
                author_keywords: vec!["graph".to_string(), "network".to_string()],
                index_keywords: vec!["bibliometrics".to_string()],
                ..PaperRecord::default()
            },
            PaperRecord {
                id: "p2".to_string(),
                title: Some("Graph systems".to_string()),
                abstract_text: Some("Neural graph systems".to_string()),
                authors: vec!["Ada".to_string(), "Cid".to_string()],
                author_keywords: vec!["graph".to_string(), "systems".to_string()],
                index_keywords: vec!["bibliometrics".to_string()],
                ..PaperRecord::default()
            },
        ];
        serde_json::to_string(&papers).expect("network papers json")
    }

    #[test]
    fn paper_network_json_envelopes_and_cancellation() {
        let engine = FfiEngine::new(1);
        let papers = network_papers_json();
        let config = "{}";

        let built_text = engine
            .build_network_json(
                &papers,
                "co-authorship",
                config,
                FfiCancellationToken::new(),
            )
            .expect("build network JSON");
        let built: bibsna_netgen::BuiltNetwork =
            serde_json::from_str(&built_text).expect("BuiltNetwork round trip");
        assert_eq!(built.graph.nodes.len(), 3);
        assert_eq!(built.graph.edges.len(), 2);
        let built_document: serde_json::Value =
            serde_json::from_str(&built_text).expect("built network document");
        assert!(built_document.get("graph").is_some());
        assert!(built_document.get("parameters").is_some());
        assert!(built_document.get("diagnostics").is_some());

        let cancellable = engine
            .build_network_json_cancellable(
                &papers,
                "co-authorship",
                config,
                FfiCancellationToken::new(),
            )
            .expect("cancellable build network");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&built_text).expect("built json"),
            serde_json::from_str::<serde_json::Value>(&cancellable).expect("cancellable json")
        );

        let json_kind = serde_json::to_string(&NetworkKind::KeywordCooccurrence(KeywordField::All))
            .expect("network kind json");
        let keyword_text = engine
            .build_network_json(&papers, &json_kind, config, FfiCancellationToken::new())
            .expect("JSON NetworkKind");
        let keyword: serde_json::Value =
            serde_json::from_str(&keyword_text).expect("keyword network document");
        assert!(keyword["graph"]["nodes"].as_array().is_some());

        let term_text = engine
            .term_network_json(&papers, config, "{}", None, FfiCancellationToken::new())
            .expect("term network JSON");
        let term_cancellable = engine
            .term_network_json_cancellable(&papers, config, "{}", None, FfiCancellationToken::new())
            .expect("cancellable term network");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&term_text).expect("term json"),
            serde_json::from_str::<serde_json::Value>(&term_cancellable)
                .expect("cancellable term json")
        );

        let thesaurus = r#"[{"label":"graph","replace by":"network"}]"#;
        engine
            .term_network_json(
                &papers,
                config,
                "{}",
                Some(thesaurus.to_string()),
                FfiCancellationToken::new(),
            )
            .expect("thesaurus aliases");

        let relevant_text = engine
            .relevant_terms_json(&papers, "{}", FfiCancellationToken::new())
            .expect("relevant terms JSON");
        let relevant: serde_json::Value =
            serde_json::from_str(&relevant_text).expect("relevant terms document");
        assert!(relevant.as_array().is_some_and(|terms| !terms.is_empty()));
        assert!(relevant[0].get("term").is_some());
        assert!(relevant[0].get("score").is_some());
        assert!(relevant[0].get("method").is_some());
        let relevant_cancellable = engine
            .relevant_terms_json_cancellable(&papers, "{}", FfiCancellationToken::new())
            .expect("cancellable relevant terms");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&relevant_text).expect("relevant json"),
            serde_json::from_str::<serde_json::Value>(&relevant_cancellable)
                .expect("cancellable relevant json")
        );

        let invalid = engine
            .build_network_json(
                &papers,
                "not-a-network",
                config,
                FfiCancellationToken::new(),
            )
            .expect_err("unknown network kind");
        assert!(matches!(invalid, FfiError::InvalidInput(_)));

        let token = FfiCancellationToken::new();
        token.cancel();
        let cancelled = engine.build_network_json_cancellable(
            &papers,
            "co-authorship",
            config,
            std::sync::Arc::clone(&token),
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
        let cancelled = engine.term_network_json_cancellable(
            &papers,
            config,
            "{}",
            None,
            std::sync::Arc::clone(&token),
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
        let cancelled =
            engine.relevant_terms_json_cancellable(&papers, "{}", std::sync::Arc::clone(&token));
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
    }

    #[test]
    fn bipartite_projection_json_modes_envelopes_and_cancellation() {
        let engine = FfiEngine::new(1);
        let edges = serde_json::to_string(&vec![
            BipartiteEdge {
                left: "a".into(),
                right: "x".into(),
                weight: 1.0,
            },
            BipartiteEdge {
                left: "a".into(),
                right: "y".into(),
                weight: 1.0,
            },
            BipartiteEdge {
                left: "b".into(),
                right: "x".into(),
                weight: 1.0,
            },
            BipartiteEdge {
                left: "b".into(),
                right: "z".into(),
                weight: 1.0,
            },
        ])
        .expect("bipartite edges JSON");

        for (mode, expected) in [("raw", 1.0), ("Jaccard", 1.0 / 3.0), ("Cosine", 0.5)] {
            let text = engine
                .bipartite_projection_json(&edges, mode)
                .expect("bipartite projection JSON");
            let graph: Graph = serde_json::from_str(&text).expect("projected Graph");
            assert_eq!(graph.nodes.len(), 2);
            assert_eq!(graph.edges.len(), 1);
            assert!((graph.edges[0].weight - expected).abs() < 1e-12);
            assert!(!graph.directed);

            let cancellable = engine
                .bipartite_projection_json_cancellable(&edges, mode, FfiCancellationToken::new())
                .expect("cancellable bipartite projection");
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&text).expect("projected JSON"),
                serde_json::from_str::<serde_json::Value>(&cancellable)
                    .expect("cancellable projected JSON")
            );
        }

        assert!(matches!(
            engine.bipartite_projection_json(&edges, "unknown"),
            Err(FfiError::InvalidInput(_))
        ));
        assert!(matches!(
            engine.bipartite_projection_json("not JSON", "raw"),
            Err(FfiError::InvalidInput(_))
        ));

        let token = FfiCancellationToken::new();
        token.cancel();
        assert!(matches!(
            engine.bipartite_projection_json_cancellable("[]", "raw", token),
            Err(FfiError::Cancelled)
        ));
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
    fn ego_and_path_json_envelopes_support_cancellation() {
        let engine = FfiEngine::new(1);
        let graph = tiny_graph_json();
        let ego_text = engine.ego_network_json(&graph, "a", 0).expect("ego JSON");
        let ego: serde_json::Value = serde_json::from_str(&ego_text).expect("ego document");
        assert_eq!(ego["nodes"].as_array().map(Vec::len), Some(1));
        assert_eq!(ego["edges"].as_array().map(Vec::len), Some(0));
        assert_eq!(ego["directed"], false);

        let path_text = engine
            .shortest_path_json(&graph, "a", "c", false)
            .expect("path JSON");
        let path: serde_json::Value = serde_json::from_str(&path_text).expect("path document");
        assert_eq!(path["reachable"], true);
        assert_eq!(path["node_ids"], serde_json::json!(["a", "c"]));
        assert_eq!(path["hops"], 1);

        let token = FfiCancellationToken::new();
        token.cancel();
        let cancelled = engine
            .ego_network_json_cancellable(&graph, "a", 1, std::sync::Arc::clone(&token))
            .expect_err("pre-cancelled FFI traversal");
        assert!(matches!(cancelled, FfiError::Cancelled));
        let cancelled = engine
            .shortest_path_json_cancellable(&graph, "a", "c", false, std::sync::Arc::clone(&token))
            .expect_err("pre-cancelled FFI path");
        assert!(matches!(cancelled, FfiError::Cancelled));
    }

    #[test]
    fn statistics_and_leiden_json_envelopes_are_structured() {
        let engine = FfiEngine::new(1);
        let graph = tiny_graph_json();
        let themes_text = engine
            .callon_themes_json(&graph, "[0, 0, 1]")
            .expect("Callon JSON");
        let themes: serde_json::Value =
            serde_json::from_str(&themes_text).expect("Callon document");
        assert_eq!(themes.as_array().map(Vec::len), Some(2));

        let bursts_text = engine
            .detect_bursts_json("[2000, 2001, 2002]", "[1, 8, 1]", 3.0, 1.0)
            .expect("burst JSON");
        let bursts: serde_json::Value = serde_json::from_str(&bursts_text).expect("burst document");
        assert!(bursts.is_array());

        let trends_text = engine
            .trend_topics_json("[[\"ai\", [2023, 2024]], [\"old\", [2000]]]", 2024, 1, 1)
            .expect("trend JSON");
        let trends: serde_json::Value = serde_json::from_str(&trends_text).expect("trend document");
        assert_eq!(trends[0]["term"], "ai");

        let communities_text = engine.leiden_json(&graph, 1.0, 42).expect("Leiden JSON");
        let communities: serde_json::Value =
            serde_json::from_str(&communities_text).expect("Leiden document");
        assert_eq!(communities["assignment"].as_array().map(Vec::len), Some(3));
        assert!(communities.get("modularity").is_some());
        assert!(communities.get("iterations").is_some());

        let invalid = engine
            .callon_themes_json(&graph, "[0]")
            .expect_err("misaligned assignment");
        assert!(matches!(invalid, FfiError::InvalidInput(_)));

        let token = FfiCancellationToken::new();
        token.cancel();
        let cancelled = engine
            .detect_bursts_json_cancellable(
                "[2000, 2001]",
                "[1, 1]",
                2.0,
                1.0,
                std::sync::Arc::clone(&token),
            )
            .expect_err("pre-cancelled statistics FFI");
        assert!(matches!(cancelled, FfiError::Cancelled));
    }

    #[test]
    fn openalex_json_envelopes_and_cancellation_are_structured() {
        let engine = FfiEngine::new(1);
        let token = FfiCancellationToken::new();
        token.cancel();
        let api_key = Some("test-only-secret".to_string());

        let cancelled = engine.validate_oql_json_cancellable(
            "select id",
            api_key.clone(),
            std::sync::Arc::clone(&token),
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
        let cancelled = engine.execute_oql_json_cancellable(
            "select id",
            10,
            None,
            api_key.clone(),
            std::sync::Arc::clone(&token),
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
        let cancelled = engine.search_works_json_cancellable(
            None,
            None,
            10,
            1,
            api_key,
            std::sync::Arc::clone(&token),
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));

        // No live request is needed for the zero-record envelope or for
        // serializing a representative fetched outcome.
        let empty = engine
            .search_works_json(None, None, 10, 0, None)
            .expect("empty OpenAlex search JSON");
        let empty: serde_json::Value = serde_json::from_str(&empty).expect("empty document");
        assert_eq!(empty["pages_fetched"], 0);
        assert!(empty["records"].is_array());

        let outcome = OpenAlexFetchOutcome {
            records: vec![PaperRecord::new("p1")],
            partial: true,
            pages_fetched: 1,
            total_count: Some(1),
            next_cursor: Some("cursor-2".to_string()),
        };
        let text = to_json(&outcome).expect("OpenAlex outcome JSON");
        let document: serde_json::Value = serde_json::from_str(&text).expect("outcome document");
        assert_eq!(document["records"][0]["id"], "p1");
        assert_eq!(document["partial"], true);
        assert!(document.get("api_key").is_none());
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
    fn csv_mapping_preview_import_and_cancellation() {
        let engine = FfiEngine::new(1);
        let csv = "My Title,Writer,IgnoreMe\nDeep Nets,Ada;Ben,x\nSecond,Cy,y";
        let mapping = r#"[{"column":"My Title","field":"title"},{"column":"Writer","field":"authors"},{"column":"IgnoreMe","field":null}]"#;
        let preview = engine
            .preview_csv_import_json(csv, "custom", Some(mapping.to_string()), 1)
            .expect("mapped CSV preview");
        let preview: serde_json::Value = serde_json::from_str(&preview).expect("preview JSON");
        assert_eq!(preview["preview_count"], 1);
        assert_eq!(preview["papers"].as_array().map(Vec::len), Some(1));
        assert_eq!(preview["report"]["records_valid"], 2);
        assert_eq!(preview["papers"][0]["title"], "Deep Nets");
        assert_eq!(
            preview["papers"][0]["authors"].as_array().map(Vec::len),
            Some(2)
        );
        assert_eq!(preview["mapping"][2]["field"], serde_json::Value::Null);

        let imported = engine
            .import_papers_mapped_json(
                csv,
                "custom",
                r#"{"My Title":"title","Writer":"authors","IgnoreMe":null}"#,
            )
            .expect("mapped CSV import");
        let imported: serde_json::Value = serde_json::from_str(&imported).expect("import JSON");
        assert_eq!(imported["paper_count"], 2);
        assert_eq!(imported["papers"][1]["title"], "Second");
        assert!(imported.get("report").is_some());

        let automatic = engine
            .preview_csv_import_json("Title,Unknown\nDeep Nets,x", "custom", None, 10)
            .expect("automatic CSV preview");
        let automatic: serde_json::Value =
            serde_json::from_str(&automatic).expect("automatic preview JSON");
        assert_eq!(
            automatic["report"]["unknown_fields"]
                .as_array()
                .map(Vec::len),
            Some(1)
        );

        let invalid = engine
            .import_papers_mapped_json(csv, "custom", r#"[{"column":"missing","field":"title"}]"#)
            .expect_err("unknown mapping column");
        assert!(matches!(invalid, FfiError::InvalidInput(_)));

        let token = FfiCancellationToken::new();
        token.cancel();
        let cancelled = engine.preview_csv_import_json_cancellable(
            csv,
            "custom",
            Some(mapping.to_string()),
            1,
            std::sync::Arc::clone(&token),
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
        let cancelled = engine.import_papers_mapped_json_cancellable(
            csv,
            "custom",
            mapping,
            std::sync::Arc::clone(&token),
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
    }

    #[test]
    fn anonymization_restore_sharing_and_cancellation() {
        let engine = FfiEngine::new(1);
        let mut paper = PaperRecord::new("p1");
        paper.title = Some("Sensitive title".to_string());
        paper.authors = vec!["Ada Lovelace".to_string()];
        paper.corresponding_author = Some("Ada Lovelace".to_string());
        paper.affiliations = vec!["Example University".to_string()];
        paper.doi = Some("10.1000/sensitive".to_string());
        paper.url = Some("https://example.test/private".to_string());
        paper.raw_metadata = Some(serde_json::json!({"author": "Ada Lovelace"}));
        let input = serde_json::to_string(&vec![paper]).expect("papers JSON");

        let anonymized = engine
            .anonymize_papers_json(&input, true)
            .expect("anonymized papers");
        let anonymized: serde_json::Value =
            serde_json::from_str(&anonymized).expect("anonymized JSON");
        assert_eq!(anonymized["papers"][0]["authors"][0], "Author_001");
        assert_eq!(
            anonymized["papers"][0]["affiliations"][0],
            "Affiliation_001"
        );
        assert!(anonymized["author_map"]["Ada Lovelace"].is_string());
        assert!(anonymized["affiliation_map"]["Example University"].is_string());

        let restored = engine
            .restore_papers_json(
                &anonymized["papers"].to_string(),
                &anonymized["author_map"].to_string(),
                &anonymized["affiliation_map"].to_string(),
            )
            .expect("restored papers");
        let restored: serde_json::Value = serde_json::from_str(&restored).expect("restored JSON");
        assert_eq!(restored["papers"][0]["authors"][0], "Ada Lovelace");
        assert_eq!(
            restored["papers"][0]["affiliations"][0],
            "Example University"
        );

        let shared_text = engine
            .anonymized_papers_for_sharing_json(&input, true)
            .expect("sharing papers");
        assert!(!shared_text.contains("Ada Lovelace"));
        assert!(!shared_text.contains("Sensitive title"));
        assert!(!shared_text.contains("Example University"));
        let shared: serde_json::Value = serde_json::from_str(&shared_text).expect("shared JSON");
        assert!(shared.get("author_map").is_none());
        assert!(shared.get("affiliation_map").is_none());
        assert_eq!(shared["papers"][0]["id"], "Paper_001");
        assert!(shared["papers"][0]["title"].is_null());
        assert!(shared["papers"][0]["doi"].is_null());
        assert!(shared["papers"][0]["raw_metadata"].is_null());
        assert_eq!(shared["papers"][0]["authors"][0], "Author_001");

        let token = FfiCancellationToken::new();
        token.cancel();
        let cancelled =
            engine.anonymize_papers_json_cancellable(&input, true, std::sync::Arc::clone(&token));
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
        let cancelled = engine.anonymized_papers_for_sharing_json_cancellable(
            &input,
            true,
            std::sync::Arc::clone(&token),
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
        let cancelled = engine.restore_papers_json_cancellable(
            &anonymized["papers"].to_string(),
            &anonymized["author_map"].to_string(),
            &anonymized["affiliation_map"].to_string(),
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
    fn neutral_paper_export_does_not_change_legacy_paper_list_envelope() {
        let engine = FfiEngine::new(1);
        let mut paper = PaperRecord::new("p1");
        paper.issn = Some("1234-5678".to_string());
        paper.references = vec!["Raw reference".to_string()];
        let input = serde_json::to_string(&vec![paper]).expect("papers json");
        let neutral = engine.papers_json(&input).expect("neutral papers");
        let neutral: serde_json::Value =
            serde_json::from_str(&neutral).expect("neutral papers json");
        assert_eq!(neutral[0]["raw_references"], neutral[0]["references"]);
        assert_eq!(neutral[0]["issn"], "1234-5678");

        let ris = "TY  - JOUR\nTI  - Deep Nets\nSN  - 1234-5678\nER  - ";
        let legacy = engine
            .import_papers_summary_json(ris, "ris", "")
            .expect("legacy import");
        let legacy: serde_json::Value = serde_json::from_str(&legacy).expect("legacy import json");
        let legacy_object = legacy.as_object().expect("legacy envelope object");
        assert_eq!(legacy_object.len(), 3);
        assert!(legacy.get("paper_count").is_some());
        assert!(legacy.get("papers").is_some());
        assert!(legacy.get("report").is_some());
        let papers = legacy["papers"].as_array().expect("legacy papers");
        assert!(!papers.is_empty());
        let expected_value =
            serde_json::to_value(PaperRecord::new("key")).expect("expected paper json");
        let expected_object = expected_value.as_object().expect("expected paper object");
        let actual_object = papers[0].as_object().expect("legacy paper object");
        assert_eq!(actual_object.len(), expected_object.len());
        for key in expected_object.keys() {
            assert!(actual_object.contains_key(key), "missing legacy key {key}");
        }
        assert!(!actual_object.contains_key("raw_references"));

        let error = engine.papers_json("not JSON").expect_err("invalid papers");
        assert!(matches!(error, FfiError::InvalidInput(_)));
    }

    #[test]
    fn neutral_paper_export_matches_core_fixture() {
        let engine = FfiEngine::new(1);
        let fixture = include_str!("../../bibsna-core/tests/fixtures/papers.json");
        let neutral = engine.papers_json(fixture).expect("neutral papers");
        let actual: serde_json::Value =
            serde_json::from_str(&neutral).expect("neutral papers JSON");
        let expected: serde_json::Value = serde_json::from_str(fixture).expect("fixture JSON");
        assert_eq!(actual, expected);
    }

    #[test]
    fn network_snapshot_json_validates_lengths_and_returns_file_ready_document() {
        let engine = FfiEngine::new(1);
        let graph = tiny_graph_json();
        let positions = serde_json::to_string(&vec![(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)])
            .expect("positions json");
        let clusters = serde_json::to_string(&vec![0, 1, 1]).expect("clusters json");
        let parameters = serde_json::to_string(&SnapshotParameters {
            seed: 42,
            layout: "vos".to_string(),
            resolution: 1.0,
            betweenness_exact: true,
            network: None,
        })
        .expect("parameters json");

        let short_positions =
            serde_json::to_string(&vec![(0.0, 0.0), (1.0, 1.0)]).expect("short positions json");
        let error = engine
            .network_snapshot_json(&graph, &short_positions, &clusters, &parameters)
            .expect_err("short positions must fail");
        match error {
            FfiError::InvalidInput(message) => {
                assert!(message.contains("positions length 2"), "{message}");
            }
            other => panic!("unexpected error: {other:?}"),
        }

        let short_clusters = serde_json::to_string(&vec![0, 1]).expect("short clusters json");
        let error = engine
            .network_snapshot_json(&graph, &positions, &short_clusters, &parameters)
            .expect_err("short clusters must fail");
        match error {
            FfiError::InvalidInput(message) => {
                assert!(
                    message.contains("cluster assignments length 2"),
                    "{message}"
                );
            }
            other => panic!("unexpected error: {other:?}"),
        }

        let text = engine
            .network_snapshot_json(&graph, &positions, &clusters, &parameters)
            .expect("snapshot json");
        let document: serde_json::Value =
            serde_json::from_str(&text).expect("snapshot document json");
        assert_eq!(document["seed"], 42);
        assert_eq!(document["graph"]["nodes"].as_array().map(Vec::len), Some(3));
        assert_eq!(
            document["layout"]["nodes"].as_array().map(Vec::len),
            Some(3)
        );
        assert_eq!(
            document["layout"]["clusters"].as_array().map(Vec::len),
            Some(3)
        );
        assert_eq!(
            document["node_id_to_cluster_id"]
                .as_object()
                .map(|map| map.len()),
            Some(3)
        );
        NetworkSnapshot::from_json(&text).expect("validated snapshot round trip");

        let invalid_parameters = parameters.replace("\"layout\":\"vos\"", "\"layout\":\"bad\"");
        let error = engine
            .network_snapshot_json(&graph, &positions, &clusters, &invalid_parameters)
            .expect_err("unknown layout must fail");
        assert!(matches!(error, FfiError::InvalidInput(_)));

        let mut blank_builder = GraphBuilder::new(false);
        blank_builder.add_node("", "blank");
        let blank_graph = serde_json::to_string(&blank_builder.build()).expect("blank graph json");
        let blank_positions = serde_json::to_string(&vec![(0.0, 0.0)]).expect("blank positions");
        let blank_clusters = serde_json::to_string(&vec![0]).expect("blank clusters");
        let error = engine
            .network_snapshot_json(&blank_graph, &blank_positions, &blank_clusters, &parameters)
            .expect_err("blank node ID must fail");
        assert!(matches!(&error, FfiError::InvalidInput(_)));
        assert!(error.to_string().contains("empty"));
    }

    #[test]
    fn vos_map_export_supports_legacy_format_layout_and_cancellation() {
        let engine = FfiEngine::new(1);
        let graph = tiny_graph_json();
        let positions = serde_json::to_string(&vec![(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
            .expect("positions json");
        let text = engine
            .export_vosviewer_map_json(
                &graph,
                Some(positions.clone()),
                Some("[0, 1, 1]".to_string()),
            )
            .expect("VOS map export");
        assert!(text.starts_with("id\tlabel\tx\ty\tcluster\tweight\n"));
        assert!(text.contains("a\ta\t0\t0\t0\t2\n"));

        let legacy = engine
            .export_graph_text(&graph, "vos_map")
            .expect("legacy VOS map format");
        assert!(legacy.starts_with("id\tlabel\tx\ty\tcluster\tweight\n"));

        let error = engine
            .export_vosviewer_map_json(&graph, Some("not JSON".to_string()), None)
            .expect_err("malformed positions must fail");
        assert!(matches!(error, FfiError::InvalidInput(_)));

        let token = FfiCancellationToken::new();
        token.cancel();
        let error = engine
            .export_vosviewer_map_json_cancellable(&graph, Some(positions), None, token)
            .expect_err("pre-cancelled export must fail");
        assert!(matches!(error, FfiError::Cancelled));
    }

    #[test]
    fn vos_map_export_enforces_fresh_engine_default_limits() {
        let engine = FfiEngine::new(1);
        let limits = ResourceLimits::default();
        let mut builder = GraphBuilder::new(false);
        builder.add_node("a", "x".repeat(limits.max_field_chars + 1));
        let graph = serde_json::to_string(&builder.build()).expect("oversized graph json");

        for result in [
            engine.export_vosviewer_map_json(&graph, None, None),
            engine.export_graph_text(&graph, "vos_map"),
        ] {
            let error = result.expect_err("default field limit must reject oversized label");
            match error {
                FfiError::InvalidInput(message) => {
                    assert!(message.contains("limit"), "{message}");
                }
                other => panic!("unexpected error: {other:?}"),
            }
        }
    }

    #[test]
    fn render_map_png_dpi_returns_byte_payload() {
        let engine = FfiEngine::new(1);
        let positions = serde_json::to_string(&vec![(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
            .expect("positions json");
        let bytes = engine
            .render_map_png_dpi(
                &tiny_graph_json(),
                &positions,
                Some("[0, 1, 1]".to_string()),
                300.0,
            )
            .expect("PNG byte payload");
        assert!(bytes.len() >= 8);
        assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        let ihdr = bytes
            .windows(4)
            .position(|window| window == b"IHDR")
            .expect("IHDR chunk");
        let width = u32::from_be_bytes(bytes[ihdr + 4..ihdr + 8].try_into().expect("width"));
        let height = u32::from_be_bytes(bytes[ihdr + 8..ihdr + 12].try_into().expect("height"));
        assert_eq!((width, height), (3000, 2250));
        let phys = bytes
            .windows(4)
            .position(|window| window == b"pHYs")
            .expect("pHYs chunk");
        let data = &bytes[phys + 4..phys + 13];
        assert_eq!(
            u32::from_be_bytes(data[0..4].try_into().expect("x ppm")),
            11_811
        );
        assert_eq!(data[8], 1);
    }

    #[test]
    fn render_map_png_dpi_none_clusters_matches_zero_cluster() {
        let engine = FfiEngine::new(1);
        let graph = tiny_graph_json();
        let positions = serde_json::to_string(&vec![(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
            .expect("positions json");
        let default_bytes = engine
            .render_map_png_dpi(&graph, &positions, None, 96.0)
            .expect("default cluster PNG");
        let zero_bytes = engine
            .render_map_png_dpi(&graph, &positions, Some("[0, 0, 0]".to_string()), 96.0)
            .expect("zero cluster PNG");
        assert_eq!(default_bytes, zero_bytes);
    }

    #[test]
    fn render_map_png_dpi_cancellable_preserves_bytes_and_checks_token() {
        let engine = FfiEngine::new(1);
        let graph = tiny_graph_json();
        let positions = serde_json::to_string(&vec![(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
            .expect("positions json");
        let expected = engine
            .render_map_png_dpi(&graph, &positions, None, 96.0)
            .expect("legacy additive PNG");
        let actual = engine
            .render_map_png_dpi_cancellable(
                &graph,
                &positions,
                None,
                96.0,
                FfiCancellationToken::new(),
            )
            .expect("cancellable PNG");
        assert_eq!(expected, actual);

        let token = FfiCancellationToken::new();
        token.cancel();
        let cancelled = engine.render_map_png_dpi_cancellable(
            &graph,
            &positions,
            None,
            96.0,
            std::sync::Arc::clone(&token),
        );
        assert!(matches!(cancelled, Err(FfiError::Cancelled)));
    }

    #[test]
    fn render_map_png_dpi_rejects_invalid_input_and_enforces_byte_limit() {
        let engine = FfiEngine::new(1);
        let graph = tiny_graph_json();
        let positions = serde_json::to_string(&vec![(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
            .expect("positions json");
        let error = engine
            .render_map_png_dpi(&graph, "not JSON", None, 300.0)
            .expect_err("malformed positions must fail");
        assert!(matches!(error, FfiError::InvalidInput(_)));
        let error = engine
            .render_map_png_dpi(&graph, &positions, None, 0.0)
            .expect_err("zero DPI must fail");
        assert!(matches!(error, FfiError::InvalidInput(_)));
        let error = engine
            .render_map_png_dpi(&graph, &positions, Some("not JSON".to_string()), 96.0)
            .expect_err("malformed clusters must fail");
        assert!(matches!(error, FfiError::InvalidInput(_)));
        let error = engine
            .render_map_png_dpi(&graph, &positions, Some("[0]".to_string()), 96.0)
            .expect_err("misaligned clusters must fail");
        assert!(matches!(error, FfiError::InvalidInput(_)));
        assert!(check_png_byte_len(MAX_PNG_BYTE_PAYLOAD_BYTES).is_ok());
        assert!(matches!(
            check_png_byte_len(MAX_PNG_BYTE_PAYLOAD_BYTES + 1),
            Err(FfiError::InvalidInput(_))
        ));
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
