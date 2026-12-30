//! `res-core` — in-process `ResearchEngine` facade for AGENT-RESEARCH.
//!
//! Consumed directly by `windows/` (AGENT-UI) through a path dependency.
//! [`ResearchEngine::self_check`] runs fast, offline invariants: SQLite version
//! gate, seeded RNG reproducibility, SVG smoke render and cancellation semantics.

pub mod jobs;

pub use jobs::{JobId, JobRegistry, ProgressThrottle};

use res_corpus::disambiguation::{AuthorRecord, MergeCandidate};
use res_corpus::report::{Report, Section};
use res_corpus::topics::Topic;
use res_db::SqliteConnection;
use res_model::core_adapter::CoreImport;
use res_model::{CONTRACT_VERSION, CancellationToken, ModelError, ModelResult, SeededRng};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;
use thiserror::Error;

/// Result of [`ResearchEngine::import_core_papers`].
#[derive(Debug, Clone, PartialEq)]
pub struct CoreImportSummary {
    /// Papers written to the database.
    pub stored: usize,
    /// Adapter result: accepted papers, rejections, unresolved references.
    pub import: CoreImport,
}

fn json_array(items: &[String]) -> Result<String, CoreError> {
    res_model::serde_json::to_string(items)
        .map_err(|e| CoreError::Model(ModelError::InvalidInput(e.to_string())))
}

/// Default provider-response cache lifetime: 30 days (spec §22.4; the
/// envelope also records retrieval time so freshness stays auditable).
const CACHE_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;

/// [`res_corpus::enrich::ResponseCache`] backed by the engine's
/// `res_cache_kv` table. Expiry is evaluated against the logical `now`
/// captured when the adapter is created (one fetch operation = one `now`).
struct DbResponseCache<'a> {
    conn: &'a res_db::SqliteConnection,
    now_ms: i64,
}

impl<'a> DbResponseCache<'a> {
    fn new(conn: &'a res_db::SqliteConnection) -> Self {
        Self {
            conn,
            now_ms: now_ms(),
        }
    }
}

impl res_corpus::enrich::ResponseCache for DbResponseCache<'_> {
    fn get(&self, key: &str) -> ModelResult<Option<String>> {
        res_db::cache::cache_get(self.conn, key, self.now_ms)
            .map_err(|e| ModelError::InvalidInput(format!("response cache: {e}")))
    }

    fn put(&self, key: &str, envelope: &str) -> ModelResult<()> {
        let expires = self.now_ms.checked_add(CACHE_TTL_MS);
        res_db::cache::cache_put(self.conn, key, envelope, expires)
            .map_err(|e| ModelError::InvalidInput(format!("response cache: {e}")))
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Parameters shared by the topic-model facade calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopicParams {
    /// Number of topics `K` (`1..=min(documents, terms)`).
    pub k: usize,
    /// Number of multiplicative updates (NMF) or Gibbs sweeps (LDA).
    pub iterations: usize,
    /// Explicit RNG seed (RES-HC-08).
    pub seed: u64,
    /// Terms reported per topic.
    pub n_terms: usize,
}

/// Output of a topic-model run through the facade.
#[derive(Debug, Clone, PartialEq)]
pub struct TopicOutput {
    /// Document identifiers in input order.
    pub doc_ids: Vec<String>,
    /// Top terms per topic.
    pub topics: Vec<Topic>,
    /// Document × topic proportions (rows sum to 1).
    pub doc_topic: Vec<Vec<f64>>,
}

/// Engine-level errors (wrapping lower-layer errors without losing the cause).
#[derive(Debug, Error)]
pub enum CoreError {
    /// Database layer failure.
    #[error(transparent)]
    Db(#[from] res_db::DbError),
    /// Shared model failure (validation or cancellation).
    #[error(transparent)]
    Model(#[from] ModelError),
    /// SVG construction failure.
    #[error(transparent)]
    Svg(#[from] res_svg::SvgError),
    /// Visualisation data preparation failure (ordination, correspondence).
    #[error(transparent)]
    Viz(#[from] res_viz_adv::VizError),
    /// Tabular dataset import failure (T4-01).
    #[error(transparent)]
    Tabular(#[from] res_tabular::TabularError),
    /// Chart Studio recipe/render failure (T4-03..06).
    #[error(transparent)]
    Studio(#[from] res_studio::StudioError),
    /// Excel workbook export failure (X-10).
    #[error(transparent)]
    Xlsx(#[from] res_export_xlsx::ExportError),
}

/// Map a visualisation error onto the shared model error so that jobs keep
/// one error type: cancellation stays `Cancelled`, everything else is input.
fn viz_to_model(err: res_viz_adv::VizError) -> ModelError {
    match err {
        res_viz_adv::VizError::Model(m) => m,
        other => ModelError::InvalidInput(other.to_string()),
    }
}

/// Map an SVG render error onto the shared model error (jobs keep one type).
fn svg_to_model(err: res_svg::SvgError) -> ModelError {
    match err {
        res_svg::SvgError::Cancelled => ModelError::Cancelled,
        other => ModelError::InvalidInput(other.to_string()),
    }
}

/// Map an SLR error onto the shared model error (jobs keep one type).
fn slr_to_model(err: res_slr::SlrError) -> ModelError {
    match err {
        res_slr::SlrError::InvalidInput(message) => ModelError::InvalidInput(message),
        // Cancellation (and any other shared model error) propagates
        // faithfully instead of degrading to InvalidInput (§31.3: a
        // cancelled job must not masquerade as a different outcome).
        res_slr::SlrError::Model(model) => model,
        other => ModelError::InvalidInput(other.to_string()),
    }
}

/// Render one stored extraction `value_json` as a CSV cell: JSON strings
/// unwrap to their text, other JSON values keep their compact form, and
/// unparseable stored values pass through verbatim. Formula injection is
/// neutralised by [`res_corpus::qualcoding::csv_field`] at render time.
fn extraction_cell(raw: Option<&str>) -> String {
    match raw {
        None => String::new(),
        Some(raw) => match serde_json::from_str::<serde_json::Value>(raw) {
            Ok(serde_json::Value::String(text)) => text,
            Ok(value) => value.to_string(),
            Err(_) => raw.to_string(),
        },
    }
}

/// Map a Tier 1 discovery error onto the shared model error.
fn disc_to_model(err: res_discovery::DiscoveryError) -> ModelError {
    match err {
        res_discovery::DiscoveryError::InvalidInput(message) => ModelError::InvalidInput(message),
    }
}

/// Map a meta-analysis error onto the shared model error (jobs keep one
/// type; cancellation propagates faithfully, like `slr_to_model`).
fn meta_to_model(err: res_meta::MetaError) -> ModelError {
    match err {
        res_meta::MetaError::InvalidInput(message) => ModelError::InvalidInput(message),
        res_meta::MetaError::Model(model) => model,
        other => ModelError::InvalidInput(other.to_string()),
    }
}

/// One validated provider session for the live Tier 1 paths: identity,
/// polite rate limiter (§22.2), `res_cache_kv` cache (§22.4), and the
/// production TLS transport behind the §22.3 pipeline. Created per facade
/// call so limiter state never leaks between operations.
struct ProviderSession<'a> {
    config: res_corpus::enrich::ProviderConfig,
    limiter: res_corpus::fetch::PoliteRateLimiter,
    cache: DbResponseCache<'a>,
    transport: res_corpus::fetch::TlsTransport,
}

impl<'a> ProviderSession<'a> {
    fn new(
        conn: &'a SqliteConnection,
        config: res_corpus::enrich::ProviderConfig,
    ) -> Result<Self, CoreError> {
        config.validate().map_err(CoreError::from)?;
        let limiter = res_corpus::fetch::PoliteRateLimiter::new(config.openalex_rps())
            .map_err(CoreError::from)?;
        let transport =
            res_corpus::fetch::TlsTransport::new(res_corpus::enrich::MAX_RESPONSE_BYTES)
                .map_err(CoreError::from)?;
        Ok(Self {
            config,
            limiter,
            cache: DbResponseCache::new(conn),
            transport,
        })
    }

    fn works_by_filter(
        &self,
        filter: &str,
        per_page: usize,
        sort: Option<&str>,
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::OpenAlexWork>, CoreError> {
        let resolver = res_corpus::fetch::SystemResolver;
        let sleeper = res_corpus::fetch::SystemSleeper;
        res_corpus::enrich::fetch_openalex_works_by_filter(
            filter,
            per_page,
            sort,
            &self.config,
            Some(&self.limiter),
            Some(&self.cache),
            cancel,
            &resolver,
            &self.transport,
            &sleeper,
        )
        .map_err(CoreError::from)
    }

    fn works_by_ids(
        &self,
        ids: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::OpenAlexWork>, CoreError> {
        let resolver = res_corpus::fetch::SystemResolver;
        let sleeper = res_corpus::fetch::SystemSleeper;
        res_corpus::enrich::fetch_openalex_works_by_ids(
            ids,
            &self.config,
            Some(&self.limiter),
            Some(&self.cache),
            cancel,
            &resolver,
            &self.transport,
            &sleeper,
        )
        .map_err(CoreError::from)
    }

    fn works_by_dois(
        &self,
        dois: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::OpenAlexWork>, CoreError> {
        let resolver = res_corpus::fetch::SystemResolver;
        let sleeper = res_corpus::fetch::SystemSleeper;
        res_corpus::enrich::fetch_openalex_works_by_dois(
            dois,
            &self.config,
            Some(&self.limiter),
            Some(&self.cache),
            cancel,
            &resolver,
            &self.transport,
            &sleeper,
        )
        .map_err(CoreError::from)
    }

    fn search(
        &self,
        query: &str,
        per_page: usize,
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::OpenAlexWork>, CoreError> {
        let resolver = res_corpus::fetch::SystemResolver;
        let sleeper = res_corpus::fetch::SystemSleeper;
        res_corpus::enrich::fetch_openalex_search(
            query,
            per_page,
            &self.config,
            Some(&self.limiter),
            Some(&self.cache),
            cancel,
            &resolver,
            &self.transport,
            &sleeper,
        )
        .map_err(CoreError::from)
    }
}

/// Resolve seed references (OpenAlex id, DOI, or title) to OpenAlex work
/// ids, in first-seen order without duplicates.
fn resolve_seed_ids(
    session: &ProviderSession<'_>,
    seeds: &[String],
    cancel: &CancellationToken,
) -> Result<Vec<String>, CoreError> {
    let mut out: Vec<String> = Vec::new();
    for raw in seeds {
        if let Some(id) = res_corpus::enrich::normalise_openalex_id(raw) {
            if !out.contains(&id) {
                out.push(id);
            }
        } else if res_corpus::enrich::normalise_doi(raw).is_some() {
            let works = session.works_by_dois(std::slice::from_ref(raw), cancel)?;
            let work = works.first().ok_or_else(|| {
                CoreError::Model(ModelError::InvalidInput(format!(
                    "seed DOI not found on OpenAlex: {raw}"
                )))
            })?;
            if !out.contains(&work.id) {
                out.push(work.id.clone());
            }
        } else {
            let works = session.search(raw, 1, cancel)?;
            let work = works.first().ok_or_else(|| {
                CoreError::Model(ModelError::InvalidInput(format!(
                    "seed title not found on OpenAlex: {raw}"
                )))
            })?;
            if !out.contains(&work.id) {
                out.push(work.id.clone());
            }
        }
    }
    if out.is_empty() {
        return Err(CoreError::Model(ModelError::InvalidInput(
            "at least one seed is required".into(),
        )));
    }
    Ok(out)
}

/// Assemble topic-bubble clusters from retrieved works (T1-06): TF-IDF over
/// title + keywords, seeded cosine k-means, top-3 keywords per cluster.
/// Pure with respect to its inputs (no I/O), so it is unit-testable offline;
/// retrieval happens in [`ResearchEngine::topic_bubble_map_live`].
pub fn assemble_bubble_clusters(
    works: &[res_corpus::enrich::OpenAlexWork],
    k: usize,
    seed: u64,
) -> Result<Vec<res_discovery::svg::BubbleCluster>, CoreError> {
    if works.is_empty() {
        return Err(CoreError::Model(ModelError::InvalidInput(
            "topic bubble map needs at least one retrieved work".into(),
        )));
    }
    if k == 0 || k > works.len() {
        return Err(CoreError::Model(ModelError::InvalidInput(
            "k must be within 1..=number of works".into(),
        )));
    }
    let docs: Vec<(String, Option<i32>, String)> = works
        .iter()
        .map(|w| {
            (
                w.id.clone(),
                w.year,
                format!("{} {}", w.title, w.keywords.join(" ")),
            )
        })
        .collect();
    let corpus = res_corpus::topics::build_corpus(&docs).map_err(CoreError::from)?;
    let matrix = res_corpus::topics::tfidf(&corpus);
    let mut vectors: BTreeMap<String, res_discovery::SparseVector> = BTreeMap::new();
    for (row, id) in matrix.iter().zip(&corpus.doc_ids) {
        let mut vector = res_discovery::SparseVector::new();
        for (term, weight) in corpus.vocab.iter().zip(row.iter()) {
            if *weight > 0.0 {
                vector.insert(term.clone(), *weight);
            }
        }
        vectors.insert(id.clone(), vector);
    }
    let assignments =
        res_discovery::bubble::kmeans_cosine(&vectors, k, seed).map_err(disc_to_model)?;
    let mut groups: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (id, cluster) in &assignments {
        groups.entry(*cluster).or_default().push(id.clone());
    }
    let by_id: BTreeMap<&str, &res_corpus::enrich::OpenAlexWork> =
        works.iter().map(|w| (w.id.as_str(), w)).collect();
    let mut clusters: Vec<res_discovery::svg::BubbleCluster> = groups
        .into_values()
        .map(|members| {
            let keywords = res_discovery::bubble::cluster_keywords(&vectors, &members, 3);
            let docs = members
                .iter()
                .filter_map(|id| by_id.get(id.as_str()))
                .map(|w| res_discovery::svg::BubbleDoc {
                    title: if w.title.trim().is_empty() {
                        w.id.clone()
                    } else {
                        w.title.clone()
                    },
                    oa_url: w.oa_url.clone(),
                })
                .collect();
            res_discovery::svg::BubbleCluster { keywords, docs }
        })
        .collect();
    clusters.sort_by(|a, b| {
        b.docs
            .len()
            .cmp(&a.docs.len())
            .then_with(|| a.keywords.join(" ").cmp(&b.keywords.join(" ")))
            .then_with(|| {
                a.docs
                    .first()
                    .map(|d| d.title.as_str())
                    .unwrap_or("")
                    .cmp(b.docs.first().map(|d| d.title.as_str()).unwrap_or(""))
            })
    });
    Ok(clusters)
}

/// Output of [`ResearchEngine::seed_similarity_live`] (T1-01).
#[derive(Debug, Clone, PartialEq)]
pub struct SimilarityLiveOutput {
    /// Resolved OpenAlex seed ids, in input order.
    pub seed_ids: Vec<String>,
    /// Ranked candidates `(work id, similarity score)`, best first.
    pub ranked: Vec<(String, f64)>,
    /// Similarity graph SVG (seeds ringed, radius by citations).
    pub svg: String,
}

/// Output of [`ResearchEngine::check_watch_updates_live`] (T1-08).
#[derive(Debug, Clone, PartialEq)]
pub struct WatchCheckOutput {
    /// New alerts stored by this check.
    pub new_items: usize,
    /// `NewAlertsDetected` event when `new_items > 0`.
    pub event: Option<res_discovery::ResearchEvent>,
}

/// Node id at a position in the merged seeds-then-ranked ordering used by
/// [`ResearchEngine::seed_similarity_live`].
fn seed_ids_or_node<'a>(seeds: &'a [String], ranked: &'a [(String, f64)], index: usize) -> &'a str {
    if index < seeds.len() {
        &seeds[index]
    } else {
        &ranked[index - seeds.len()].0
    }
}

/// One named invariant evaluated by [`ResearchEngine::self_check`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SelfCheckItem {
    /// Stable check identifier.
    pub name: String,
    /// Whether the invariant holds.
    pub ok: bool,
    /// Human-readable diagnostic (never contains secrets).
    pub detail: String,
}

/// Aggregate report returned by [`ResearchEngine::self_check`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SelfCheckReport {
    /// Individual checks in a fixed order.
    pub items: Vec<SelfCheckItem>,
}

impl SelfCheckReport {
    /// True only when every check passed.
    pub fn all_ok(&self) -> bool {
        self.items.iter().all(|item| item.ok)
    }
}

/// Affiliation matching key without an engine instance (M4 item 8).
pub fn normalise_affiliation(raw: &str) -> String {
    res_corpus::affiliation::normalise_affiliation(raw)
}

/// Crate version reported by [`version`].
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Crate version string.
pub fn version() -> &'static str {
    CRATE_VERSION
}

/// Data-contract version (`docs/contracts/research-*.md`).
pub fn contract_version() -> &'static str {
    CONTRACT_VERSION
}

/// Facade handle owning the local SQLite connection and a root cancellation token.
pub struct ResearchEngine {
    conn: SqliteConnection,
    cancel: CancellationToken,
    jobs: JobRegistry,
}

impl ResearchEngine {
    /// Open an engine backed by a migrated in-memory database.
    pub fn new() -> Result<Self, CoreError> {
        let mut conn = res_db::open_in_memory()?;
        res_db::migrate(&mut conn, now_ms())?;
        Ok(Self::with_connection(conn))
    }

    /// Open (or create) a file database at `path`, applying migrations.
    pub fn open(path: &std::path::Path) -> Result<Self, CoreError> {
        let mut conn = res_db::open_file(path)?;
        res_db::migrate(&mut conn, now_ms())?;
        Ok(Self::with_connection(conn))
    }

    fn with_connection(conn: SqliteConnection) -> Self {
        Self {
            conn,
            cancel: CancellationToken::new(),
            jobs: JobRegistry::new(),
        }
    }

    /// Import a core `papers.json` array into `project_id` (AGENT-CORE §9.1).
    ///
    /// Records are converted by `res_model::core_adapter`: rejected records and
    /// unresolved references are reported, never stored as local ids. All
    /// accepted papers are written in one transaction; a duplicate paper id
    /// rolls back the whole import. The project row is created if missing.
    pub fn import_core_papers(
        &mut self,
        project_id: &str,
        papers_json: &str,
        now_ms: i64,
    ) -> Result<CoreImportSummary, CoreError> {
        let import = res_model::core_adapter::import_papers_json(papers_json)?;
        res_db::papers::ensure_project(&self.conn, project_id, project_id, now_ms)?;
        let tx = self.conn.transaction().map_err(res_db::DbError::from)?;
        let mut stored = 0usize;
        for paper in &import.papers {
            let authors = json_array(&paper.authors)?;
            let references = json_array(&paper.references)?;
            res_db::papers::insert_paper(
                &tx,
                &res_db::papers::PaperRow {
                    id: &paper.id,
                    project_id,
                    doi: paper.doi.as_deref(),
                    source_db: "core",
                    title: &paper.title,
                    abstract_text: paper.abstract_text.as_deref(),
                    authors_json: &authors,
                    year: paper.year,
                    venue: paper.source.as_deref(),
                    references_json: &references,
                    imported_at_ms: now_ms,
                },
            )?;
            stored += 1;
        }
        tx.commit().map_err(res_db::DbError::from)?;
        Ok(CoreImportSummary { stored, import })
    }

    /// Number of papers stored for `project_id`.
    pub fn paper_count(&self, project_id: &str) -> Result<i64, CoreError> {
        res_db::papers::count_papers(&self.conn, project_id).map_err(CoreError::from)
    }

    /// Crate version.
    pub fn version(&self) -> &'static str {
        CRATE_VERSION
    }

    /// Contract version.
    pub fn contract_version(&self) -> &'static str {
        CONTRACT_VERSION
    }

    /// Runtime SQLite version string.
    pub fn sqlite_version(&self) -> Result<String, CoreError> {
        res_db::sqlite_version(&self.conn).map_err(CoreError::from)
    }

    /// Root cancellation token; clones share the same flag.
    pub fn cancellation_token(&self) -> CancellationToken {
        self.cancel.clone()
    }

    /// Start a job with its own cancellation token.
    pub fn start_job(&mut self) -> (JobId, CancellationToken) {
        self.jobs.start()
    }

    /// Cancel a job by id; idempotent. `false` when the job is unknown or finished.
    pub fn cancel_job(&self, id: JobId) -> bool {
        self.jobs.cancel(id)
    }

    /// Mark a job as finished, removing it from the registry.
    pub fn finish_job(&mut self, id: JobId) -> bool {
        self.jobs.finish(id)
    }

    /// Number of jobs that are registered and not yet finished.
    pub fn active_jobs(&self) -> usize {
        self.jobs.active()
    }

    /// Run `work` as a registered job.
    ///
    /// The job uses the caller's `token`, so cancelling that token (from any
    /// thread holding a clone) stops the work at its next checkpoint. Progress
    /// is stored in the [`JobRegistry`] and forwarded to `on_progress` at most
    /// once per 250 ms, plus a final `1.0` on success. The job is always
    /// removed from the registry before returning.
    fn run_job<T>(
        &mut self,
        token: &CancellationToken,
        on_progress: &mut dyn FnMut(f64),
        work: impl FnOnce(&mut dyn FnMut(f64)) -> ModelResult<T>,
    ) -> Result<T, CoreError> {
        let id = self.jobs.start_with(token.clone());
        let started = Instant::now();
        let jobs = &mut self.jobs;
        let mut record = |fraction: f64, final_event: bool| {
            let now_ms = started.elapsed().as_millis() as u64;
            if jobs.record_progress(id, fraction, now_ms, final_event) {
                on_progress(res_model::clamp_progress(fraction));
            }
        };
        let outcome = work(&mut |fraction| record(fraction, false));
        if outcome.is_ok() {
            record(1.0, true);
        }
        self.jobs.finish(id);
        outcome.map_err(CoreError::from)
    }

    /// Correspondence analysis (T3-03) of a non-negative contingency table.
    pub fn correspondence(
        &mut self,
        counts: &[Vec<f64>],
        cancel: &CancellationToken,
        on_progress: &mut dyn FnMut(f64),
    ) -> Result<res_viz_adv::conceptual::Ca, CoreError> {
        self.run_job(cancel, on_progress, |progress| {
            res_viz_adv::conceptual::correspondence_observed(counts, cancel, progress)
                .map_err(viz_to_model)
        })
    }

    /// Import a user dataset from raw bytes (T4-01) and return the
    /// table metadata JSON: source format, sheet, row count, and
    /// per-column name/type/missing/distinct counts. Format and sheet
    /// hints are optional; spreadsheets auto-detect from magic bytes,
    /// delimited text sniffs its delimiter.
    pub fn import_dataset(
        &self,
        bytes: &[u8],
        format: Option<&str>,
        sheet: Option<&str>,
    ) -> Result<String, CoreError> {
        let options = res_tabular::ImportOptions {
            format: format.map(str::to_string),
            sheet: sheet.map(str::to_string),
            ..Default::default()
        };
        let table = res_tabular::import_bytes(bytes, &options)?;
        Ok(table.to_json())
    }

    /// Render a chart from dataset bytes plus a ChartRecipe JSON
    /// (T4-03..06): imports the table, parses/validates the recipe and
    /// returns a deterministic SVG document.
    pub fn render_chart_svg(
        &self,
        bytes: &[u8],
        format: Option<&str>,
        sheet: Option<&str>,
        recipe_json: &str,
    ) -> Result<String, CoreError> {
        let options = res_tabular::ImportOptions {
            format: format.map(str::to_string),
            sheet: sheet.map(str::to_string),
            ..Default::default()
        };
        let table = res_tabular::import_bytes(bytes, &options)?;
        let recipe = res_studio::parse_recipe(recipe_json)?;
        Ok(res_studio::render(&table, &recipe)?)
    }

    /// Export the curated nine-sheet Excel workbook for a project (X-10):
    /// Summary (caller-supplied generation date, seed and Data Doctor
    /// warnings), Papers with effective screening decisions, author impact
    /// profiles, sources with Bradford zones, countries (SCP/MCP), the
    /// dedup audit trail, and the PRISMA 2020 flow. The Clusters and
    /// SNA_Metrics sheets are header-only in this facade (no network run is
    /// stored); populate them through `res-export-xlsx` directly when a
    /// network analysis exists.
    pub fn export_xlsx_workbook(
        &self,
        project_id: &str,
        out_path: &std::path::Path,
        seed: Option<u64>,
        generated_on: &str,
        doctor_warnings: &[String],
    ) -> Result<(), CoreError> {
        let data =
            assemble_workbook_data(&self.conn, project_id, seed, generated_on, doctor_warnings)?;
        res_export_xlsx::write_workbook(&data, out_path)?;
        Ok(())
    }

    /// Descriptive Table 1 (HTML) for a project, built from the papers and
    /// their extraction matrix: sample / method / quality columns are taken
    /// from extraction fields whose key or label mentions those concepts
    /// (blank when the schema has none). Ready to paste into Word.
    pub fn export_table1_html(&self, project_id: &str) -> Result<String, CoreError> {
        let rows = self.table1_rows(project_id)?;
        Ok(res_export_xlsx::export_table1_html(&rows))
    }

    /// TSV variant of [`Self::export_table1_html`].
    pub fn export_table1_tsv(&self, project_id: &str) -> Result<String, CoreError> {
        let rows = self.table1_rows(project_id)?;
        Ok(res_export_xlsx::export_table1_tsv(&rows))
    }

    fn table1_rows(&self, project_id: &str) -> Result<Vec<res_export_xlsx::Table1Row>, CoreError> {
        let papers = res_db::papers::paper_export_rows(&self.conn, project_id)?;
        let matrix = res_db::papers::extraction_matrix(&self.conn, project_id)?;
        let field_index = |needles: &[&str]| -> Option<usize> {
            matrix.fields.iter().position(|(key, label)| {
                let haystack = format!("{key} {label}").to_lowercase();
                needles.iter().any(|n| haystack.contains(n))
            })
        };
        let sample_idx = field_index(&["sample", "participant", "respondent"]);
        let method_idx = field_index(&["method", "design", "approach"]);
        let quality_idx = field_index(&["quality", "risk", "appraisal", "rob"]);
        let extracted: std::collections::HashMap<&str, &Vec<Option<String>>> = matrix
            .rows
            .iter()
            .map(|(id, values)| (id.as_str(), values))
            .collect();
        let pick = |idx: Option<usize>, values: &[Option<String>]| -> String {
            match idx {
                Some(i) => values.get(i).cloned().flatten().unwrap_or_default(),
                None => String::new(),
            }
        };
        let mut out = Vec::new();
        for paper in &papers {
            let authors = parse_stored_authors(&paper.authors_json);
            let first = authors.first();
            let study = match (first, paper.year) {
                (Some(author), Some(year)) => format!("{} {year}", author.name),
                (Some(author), None) => author.name.clone(),
                (None, _) => paper.title.clone(),
            };
            let empty_values: Vec<Option<String>> = Vec::new();
            let values = extracted
                .get(paper.id.as_str())
                .copied()
                .unwrap_or(&empty_values);
            out.push(res_export_xlsx::Table1Row {
                study,
                year: paper.year,
                country: first
                    .and_then(|a| a.country_iso.clone())
                    .unwrap_or_default(),
                sample: pick(sample_idx, values),
                method: pick(method_idx, values),
                quality: pick(quality_idx, values),
            });
        }
        Ok(out)
    }

    /// Leave-one-out sensitivity analysis for a meta-analysis (T3-10):
    /// the random-effects estimate is re-pooled with each study omitted
    /// in turn. Runs as a registered job with progress reported once per
    /// omission. `effects` are `(estimate, variance)` pairs aligned with
    /// `labels`; at least three studies are required.
    pub fn meta_leave_one_out(
        &mut self,
        labels: &[String],
        effects: &[(f64, f64)],
        cancel: &CancellationToken,
        on_progress: &mut dyn FnMut(f64),
    ) -> Result<Vec<res_meta::bias::LeaveOneOut>, CoreError> {
        self.run_job(cancel, on_progress, |progress| {
            let mapped: Vec<res_meta::effect::Effect> = effects
                .iter()
                .map(|(y, v)| res_meta::effect::Effect { y: *y, v: *v })
                .collect();
            res_meta::bias::leave_one_out_observed(labels, &mapped, cancel, progress)
                .map_err(meta_to_model)
        })
    }

    /// Principal component analysis (T3-03) keeping `k` components.
    pub fn pca(
        &mut self,
        data: &[Vec<f64>],
        k: usize,
        cancel: &CancellationToken,
        on_progress: &mut dyn FnMut(f64),
    ) -> Result<res_viz_adv::ordination::Pca, CoreError> {
        self.run_job(cancel, on_progress, |progress| {
            res_viz_adv::ordination::pca_observed(data, k, cancel, progress).map_err(viz_to_model)
        })
    }

    /// Classical multidimensional scaling (T3-03) of a square distance matrix.
    pub fn mds(
        &mut self,
        dist: &[Vec<f64>],
        k: usize,
        cancel: &CancellationToken,
        on_progress: &mut dyn FnMut(f64),
    ) -> Result<res_viz_adv::ordination::Mds, CoreError> {
        self.run_job(cancel, on_progress, |progress| {
            res_viz_adv::ordination::mds_observed(dist, k, cancel, progress).map_err(viz_to_model)
        })
    }

    /// Multiple correspondence analysis (T3-03) of a 0/1 indicator matrix.
    pub fn mca(
        &mut self,
        indicator: &[Vec<f64>],
        cancel: &CancellationToken,
        on_progress: &mut dyn FnMut(f64),
    ) -> Result<res_viz_adv::conceptual::Ca, CoreError> {
        self.run_job(cancel, on_progress, |progress| {
            res_viz_adv::ordination::mca_observed(indicator, cancel, progress).map_err(viz_to_model)
        })
    }

    /// Topic model NMF (T3-11) over `(doc_id, year, text)` triples.
    pub fn topic_model_nmf(
        &mut self,
        docs: &[(String, Option<i32>, String)],
        params: TopicParams,
        cancel: &CancellationToken,
        on_progress: &mut dyn FnMut(f64),
    ) -> Result<TopicOutput, CoreError> {
        self.run_job(cancel, on_progress, |progress| {
            let corpus = res_corpus::topics::build_corpus(docs)?;
            let matrix = res_corpus::topics::tfidf(&corpus);
            let model = res_corpus::topics::nmf_observed(
                &matrix,
                params.k,
                params.iterations,
                params.seed,
                cancel,
                progress,
            )?;
            Ok(TopicOutput {
                doc_ids: corpus.doc_ids.clone(),
                topics: res_corpus::topics::nmf_topics(&model, &corpus.vocab, params.n_terms),
                doc_topic: res_corpus::topics::normalise_rows(&model.w),
            })
        })
    }

    /// Topic model LDA (T3-11, collapsed Gibbs) over `(doc_id, year, text)` triples.
    pub fn topic_model_lda(
        &mut self,
        docs: &[(String, Option<i32>, String)],
        params: TopicParams,
        cancel: &CancellationToken,
        on_progress: &mut dyn FnMut(f64),
    ) -> Result<TopicOutput, CoreError> {
        self.run_job(cancel, on_progress, |progress| {
            let corpus = res_corpus::topics::build_corpus(docs)?;
            let model = res_corpus::topics::lda_observed(
                &corpus,
                params.k,
                params.iterations,
                params.seed,
                cancel,
                progress,
            )?;
            Ok(TopicOutput {
                doc_ids: corpus.doc_ids.clone(),
                topics: res_corpus::topics::lda_topics(&model, &corpus.vocab, params.n_terms),
                doc_topic: model.theta.clone(),
            })
        })
    }

    /// Affiliation matching key (M4 item 8). Pure; no I/O.
    pub fn normalise_affiliation(&self, raw: &str) -> String {
        normalise_affiliation(raw)
    }

    /// Author merge candidates above `threshold` (T3-16). Nothing is merged
    /// until a candidate is explicitly approved by the caller.
    pub fn author_merge_candidates(
        &self,
        records: &[AuthorRecord],
        threshold: f64,
    ) -> Result<Vec<MergeCandidate>, CoreError> {
        res_corpus::disambiguation::candidates(records, threshold).map_err(CoreError::from)
    }

    /// Deterministic report rendering to HTML (T3-18).
    pub fn report_html(&self, report: &Report) -> Result<String, CoreError> {
        res_corpus::report::to_html(report).map_err(CoreError::from)
    }

    /// Deterministic report rendering to one SVG document (T3-18); the
    /// layout source behind [`Self::report_pdf`].
    pub fn report_svg(&self, report: &Report) -> Result<String, CoreError> {
        res_corpus::report::to_svg(report).map_err(CoreError::from)
    }

    /// Deterministic report rendering to a vector PDF (T3-18), run as a
    /// cancellable job with progress. The PDF is built from the same layout
    /// as the HTML/Markdown outputs, so all four formats agree.
    pub fn report_pdf(
        &mut self,
        report: &Report,
        cancel: &CancellationToken,
        on_progress: &mut dyn FnMut(f64),
    ) -> Result<Vec<u8>, CoreError> {
        self.run_job(cancel, on_progress, |progress| {
            let svg = res_corpus::report::to_svg(report)?;
            res_svg::render::svg_to_pdf(&svg, cancel, progress).map_err(svg_to_model)
        })
    }

    /// Assemble a findings report from the stored project data (T3-18):
    /// corpus summary, citation impact (`h`/`g` over the stored
    /// `cited_by_count` values, §7.7 formulas), screening decision counts,
    /// and appraisal coverage — each section present only when the
    /// underlying data exists — plus a caller-supplied appendix (analysis
    /// parameters and the RNG seed). Nothing is invented: every number is
    /// counted from `res_papers` / `screening_decisions` /
    /// `appraisal_assessments` at call time.
    pub fn build_report(
        &self,
        project_id: &str,
        appendix_rows: &[(String, String)],
        seed: Option<u64>,
        generated_utc: Option<String>,
    ) -> Result<Report, CoreError> {
        let title = res_db::papers::project_title(&self.conn, project_id)?
            .ok_or_else(|| ModelError::InvalidInput(format!("project not found: {project_id}")))?;
        let stats = res_db::papers::corpus_stats(&self.conn, project_id)?;
        let mut sections = vec![Section {
            heading: "Corpus summary".into(),
            rows: vec![
                ("Papers stored".into(), stats.papers.to_string()),
                (
                    "Publication years".into(),
                    match (stats.year_min, stats.year_max) {
                        (Some(lo), Some(hi)) => format!("{lo}–{hi}"),
                        _ => "unknown".into(),
                    },
                ),
                (
                    "Distinct source databases".into(),
                    stats.sources.to_string(),
                ),
                (
                    "Papers with known OA status".into(),
                    stats.oa_known.to_string(),
                ),
            ],
            note: None,
            svg: None,
        }];

        let values = res_db::papers::citation_values(&self.conn, project_id)?;
        if stats.papers > 0 {
            let mut citations: Vec<i64> = values.iter().map(|(c, _)| (*c).max(0)).collect();
            citations.sort_by(|a, b| b.cmp(a));
            let total: i64 = citations.iter().sum();
            let mut h = 0i64;
            for (i, c) in citations.iter().enumerate() {
                if *c > (i as i64) {
                    h = (i as i64) + 1;
                }
            }
            let mut running: i128 = 0;
            let mut g = 0i64;
            for (i, c) in citations.iter().enumerate() {
                running += i128::from(*c);
                let k = (i as i128) + 1;
                if running >= k * k {
                    g = i as i64 + 1;
                }
            }
            sections.push(Section {
                heading: "Citation impact".into(),
                rows: vec![
                    ("Total citations (stored)".into(), total.to_string()),
                    ("h-index".into(), h.to_string()),
                    ("g-index".into(), g.to_string()),
                    (
                        "Retracted papers in corpus".into(),
                        stats.retracted.to_string(),
                    ),
                ],
                note: Some(
                    "Computed from stored cited_by_count values (§7.7); citations from damaged sources are clamped at zero."
                        .into(),
                ),
                svg: None,
            });
        }

        let screening = res_db::papers::screening_counts(&self.conn, project_id)?;
        if !screening.is_empty() {
            sections.push(Section {
                heading: "Screening decisions".into(),
                rows: screening
                    .iter()
                    .map(|(stage, decision, count)| {
                        (format!("{stage} / {decision}"), count.to_string())
                    })
                    .collect(),
                note: None,
                svg: None,
            });
        }

        let appraisal = res_db::papers::appraisal_counts(&self.conn, project_id)?;
        if !appraisal.is_empty() {
            sections.push(Section {
                heading: "Quality appraisal coverage".into(),
                rows: appraisal
                    .iter()
                    .map(|(instrument, count)| (instrument.clone(), count.to_string()))
                    .collect(),
                note: None,
                svg: None,
            });
        }

        let mut appendix: Vec<(String, String)> = appendix_rows.to_vec();
        if let Some(seed) = seed {
            appendix.push(("Random seed".into(), seed.to_string()));
        }
        appendix.push(("Engine contract version".into(), CONTRACT_VERSION.into()));
        appendix.push((
            "Report builder".into(),
            "T3-18 deterministic (Markdown/HTML/SVG/PDF, no LLM)".into(),
        ));
        sections.push(Section {
            heading: "Appendix: parameters and reproducibility".into(),
            rows: appendix,
            note: None,
            svg: None,
        });

        Ok(Report {
            title: format!("Findings report — {title}"),
            generated_utc,
            sections,
        })
    }

    /// Assemble the T2-10 reproducibility package for one project: the
    /// nine expected files (saved searches, papers, de-duplication log,
    /// screening decisions and audit log, PRISMA summary, extraction
    /// matrix CSV, appraisals, analysis parameters/seeds) zipped with a
    /// SHA-256 manifest by `res_slr::package`. Every PRISMA number is
    /// derived from the stored project tables at call time (see
    /// `docs/research-reproducibility-package.md`); inconsistent stored
    /// counts return an error instead of balanced-but-invented numbers.
    /// Runs as a cancellable job with progress like the other builders.
    pub fn build_project_package(
        &mut self,
        project_id: &str,
        seed: Option<u64>,
        cancel: &CancellationToken,
        on_progress: &mut dyn FnMut(f64),
    ) -> Result<Vec<u8>, CoreError> {
        if res_db::papers::project_title(&self.conn, project_id)?.is_none() {
            return Err(CoreError::Model(ModelError::InvalidInput(format!(
                "project not found: {project_id}"
            ))));
        }
        let nonneg = |value: i64, label: &str| -> Result<u64, CoreError> {
            u64::try_from(value).map_err(|_| {
                CoreError::Model(ModelError::InvalidInput(format!(
                    "stored PRISMA override {label} is negative: {value}"
                )))
            })
        };
        let sub_checked = |a: u64, b: u64, what: &str| -> Result<u64, CoreError> {
            a.checked_sub(b).ok_or_else(|| {
                CoreError::Model(ModelError::InvalidInput(format!(
                    "stored PRISMA counts are inconsistent: {what}"
                )))
            })
        };

        let sources = res_db::papers::source_counts(&self.conn, project_id)?;
        let mut identified_by_source: Vec<(String, u64)> = sources
            .iter()
            .map(|(source, count)| (source.clone(), u64::try_from((*count).max(0)).unwrap_or(0)))
            .collect();
        let overrides = res_db::papers::prisma_override_row(&self.conn, project_id)?;
        let (removed_automation, removed_other, other_sources_json) = match &overrides {
            Some(row) => (
                nonneg(row.removed_automation_count, "removed_automation_count")?,
                nonneg(row.removed_other_count, "removed_other_count")?,
                row.other_sources_json.clone(),
            ),
            None => (0, 0, "{}".to_string()),
        };
        let other_sources = serde_json::from_str::<serde_json::Value>(&other_sources_json)
            .ok()
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default();
        for key in ["registers", "websites", "citation_searching"] {
            let count = other_sources
                .get(key)
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            if count > 0 {
                identified_by_source.push((format!("other:{key}"), count));
            }
        }

        let screening = res_db::papers::prisma_screening_counts(&self.conn, project_id)?;
        let duplicates =
            u64::try_from(res_db::papers::duplicate_count(&self.conn, project_id)?.max(0))
                .unwrap_or(0);
        let identified_total: u64 = identified_by_source.iter().map(|(_, n)| *n).sum();
        let screened_ta = sub_checked(
            identified_total,
            duplicates + removed_automation + removed_other,
            "removals exceed identified records",
        )?;
        let excluded_ta = u64::try_from(screening.ta_excluded.max(0)).unwrap_or(0);
        let included_ta = u64::try_from(screening.ta_included.max(0)).unwrap_or(0);
        let pending_ta = sub_checked(
            screened_ta,
            excluded_ta + included_ta,
            "title/abstract outcomes exceed screened records",
        )?;
        let not_retrieved = u64::try_from(screening.ft_not_retrieved.max(0)).unwrap_or(0);
        let excluded_ft_reasons: Vec<(String, u64)> = screening
            .ft_excluded_reasons
            .iter()
            .map(|(reason, count)| (reason.clone(), u64::try_from((*count).max(0)).unwrap_or(0)))
            .collect();
        let excluded_ft_total: u64 = excluded_ft_reasons.iter().map(|(_, n)| *n).sum();
        let ft_included = u64::try_from(screening.ft_included.max(0)).unwrap_or(0);
        let assessed_ft = sub_checked(
            included_ta,
            not_retrieved,
            "not-retrieved reports exceed reports sought",
        )?;
        let pending_ft = sub_checked(
            assessed_ft,
            excluded_ft_total + ft_included,
            "full-text outcomes exceed assessed reports",
        )?;

        let flow = res_slr::prisma::PrismaFlow::compute(&res_slr::prisma::PrismaInput {
            identified_by_source: identified_by_source.clone(),
            duplicates_removed: duplicates,
            removed_automation,
            removed_other,
            excluded_ta,
            pending_ta,
            not_retrieved,
            excluded_ft_reasons,
            pending_ft,
        })
        .map_err(slr_to_model)?;
        let prisma_json = serde_json::to_string_pretty(&serde_json::json!({
            "format": "vos-prisma-summary",
            "format_version": 1,
            "project_id": project_id,
            "generated_at_ms_utc": now_ms(),
            "flow": {
                "identified_by_source": flow.identified_by_source,
                "identified_total": flow.identified_total,
                "duplicates_removed": flow.duplicates_removed,
                "removed_automation": flow.removed_automation,
                "removed_other": flow.removed_other,
                "screened_ta": flow.screened_ta,
                "excluded_ta": flow.excluded_ta,
                "pending_ta": flow.pending_ta,
                "sought_ft": flow.sought_ft,
                "not_retrieved": flow.not_retrieved,
                "assessed_ft": flow.assessed_ft,
                "excluded_ft_reasons": flow.excluded_ft_reasons,
                "excluded_ft": flow.excluded_ft,
                "pending_ft": flow.pending_ft,
                "included_final": flow.included_final,
                "draft_incomplete": flow.draft_incomplete,
                "warnings": flow.warnings,
            },
            "derivation": {
                "identified_by_source": "res_papers rows per source_db, plus prisma_overrides.other_sources_json entries (registers/websites/citation_searching) when positive",
                "duplicates_removed": "res_papers rows with is_duplicate_of set",
                "removed_automation_and_other": "prisma_overrides counters (0 when no override row exists)",
                "screening": "effective decision per paper (primary reviewer preferred, else latest), over non-duplicate papers; pending counts are the balanced residuals",
                "other_sources_json_stored": other_sources_json,
            },
        }))
        .map_err(|e| {
            CoreError::Model(ModelError::InvalidInput(format!(
                "PRISMA summary serialisation failed: {e}"
            )))
        })?;

        let matrix = res_db::papers::extraction_matrix(&self.conn, project_id)?;
        let mut extraction_csv = String::new();
        extraction_csv.push_str(&res_corpus::qualcoding::csv_field("paper_id"));
        for (_, label) in &matrix.fields {
            extraction_csv.push(',');
            extraction_csv.push_str(&res_corpus::qualcoding::csv_field(label));
        }
        extraction_csv.push('\n');
        for (paper_id, cells) in &matrix.rows {
            extraction_csv.push_str(&res_corpus::qualcoding::csv_field(paper_id));
            for cell in cells {
                extraction_csv.push(',');
                extraction_csv.push_str(&res_corpus::qualcoding::csv_field(&extraction_cell(
                    cell.as_deref(),
                )));
            }
            extraction_csv.push('\n');
        }

        let params_json = serde_json::to_string_pretty(&serde_json::json!({
            "format": "vos-analysis-params-and-seeds",
            "format_version": 1,
            "project_id": project_id,
            "engine_version": CONTRACT_VERSION,
            "created_at_ms_utc": now_ms(),
            "seed": seed,
            "package_files": res_slr::package::EXPECTED_FILES,
        }))
        .map_err(|e| {
            CoreError::Model(ModelError::InvalidInput(format!(
                "package parameters serialisation failed: {e}"
            )))
        })?;

        let dump = |table: &str| -> Result<Vec<u8>, CoreError> {
            Ok(res_db::backup::dump_project_table(&self.conn, table, project_id)?.into_bytes())
        };
        let files: Vec<(String, Vec<u8>)> = vec![
            ("search_queries.json".into(), dump("saved_search_queries")?),
            ("papers.json".into(), dump("res_papers")?),
            (
                "dedup_log.json".into(),
                res_db::backup::dump_table_where(
                    &self.conn,
                    "res_papers",
                    "\"project_id\" = ?1 AND \"is_duplicate_of\" IS NOT NULL",
                    project_id,
                )?
                .into_bytes(),
            ),
            (
                "screening_decisions.json".into(),
                dump("screening_decisions")?,
            ),
            (
                "screening_audit_log.json".into(),
                dump("screening_audit_log")?,
            ),
            ("prisma_summary.json".into(), prisma_json.into_bytes()),
            ("extraction_matrix.csv".into(), extraction_csv.into_bytes()),
            ("appraisal.json".into(), dump("appraisal_assessments")?),
            (
                "analysis_params_and_seeds.json".into(),
                params_json.into_bytes(),
            ),
        ];

        self.run_job(cancel, on_progress, |progress| {
            res_slr::package::build_package_observed(
                &files,
                CONTRACT_VERSION,
                now_ms(),
                cancel,
                progress,
            )
            .map_err(slr_to_model)
        })
    }

    /// OpenAlex request URLs for a DOI list (T3-14 planning; pure and
    /// offline, see `docs/research-audit.md` §6).
    pub fn openalex_request_plan(
        &self,
        dois: &[String],
        batch_size: usize,
        cancel: &CancellationToken,
    ) -> Result<Vec<String>, CoreError> {
        res_corpus::enrich::plan_requests(dois, batch_size, cancel).map_err(CoreError::from)
    }

    /// Fetch OpenAlex enrichment for a DOI list (T3-14, ADR-0206). This is
    /// one of the facade entry points that performs network I/O, and only
    /// when the caller invokes it explicitly: requests go through the
    /// validated pipeline (URL guard, DNS pin to a public address, TLS with
    /// SNI and certificate verification, redirect revalidation, size cap,
    /// retry on 429/5xx), are politely rate-limited (§22.2), and are cached
    /// in `res_cache_kv` (§22.4). Cancellation is honoured before every
    /// batch and retry.
    pub fn openalex_fetch(
        &self,
        dois: &[String],
        batch_size: usize,
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::WorkEnrichment>, CoreError> {
        self.openalex_fetch_with_config(
            dois,
            batch_size,
            &res_corpus::enrich::ProviderConfig::default(),
            cancel,
        )
    }

    /// [`Self::openalex_fetch`] with a caller provider identity
    /// (`mailto`/`api_key`, RES-HC-13). The rate ceiling follows the
    /// identity: 10 requests/second unauthenticated, 30 with a key.
    pub fn openalex_fetch_with_config(
        &self,
        dois: &[String],
        batch_size: usize,
        config: &res_corpus::enrich::ProviderConfig,
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::WorkEnrichment>, CoreError> {
        config.validate().map_err(CoreError::from)?;
        let limiter = res_corpus::fetch::PoliteRateLimiter::new(config.openalex_rps())
            .map_err(CoreError::from)?;
        let cache = DbResponseCache::new(&self.conn);
        let resolver = res_corpus::fetch::SystemResolver;
        let transport =
            res_corpus::fetch::TlsTransport::new(res_corpus::enrich::MAX_RESPONSE_BYTES)
                .map_err(CoreError::from)?;
        let sleeper = res_corpus::fetch::SystemSleeper;
        res_corpus::enrich::fetch_openalex_works_full(
            dois,
            batch_size,
            config,
            Some(&limiter),
            Some(&cache),
            cancel,
            &resolver,
            &transport,
            &sleeper,
        )
        .map_err(CoreError::from)
    }

    /// Fetch enrichment from Crossref, one request per DOI (T3-14), with
    /// the default provider identity. See
    /// [`Self::crossref_fetch_with_config`].
    pub fn crossref_fetch(
        &self,
        dois: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::WorkEnrichment>, CoreError> {
        self.crossref_fetch_with_config(
            dois,
            &res_corpus::enrich::ProviderConfig::default(),
            cancel,
        )
    }

    /// Crossref enrichment with a caller identity, rate limiting derived
    /// from the identity (Crossref polite pool), and `res_cache_kv` caching.
    pub fn crossref_fetch_with_config(
        &self,
        dois: &[String],
        config: &res_corpus::enrich::ProviderConfig,
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::WorkEnrichment>, CoreError> {
        config.validate().map_err(CoreError::from)?;
        let limiter = res_corpus::fetch::PoliteRateLimiter::new(config.openalex_rps())
            .map_err(CoreError::from)?;
        let cache = DbResponseCache::new(&self.conn);
        let resolver = res_corpus::fetch::SystemResolver;
        let transport =
            res_corpus::fetch::TlsTransport::new(res_corpus::enrich::MAX_RESPONSE_BYTES)
                .map_err(CoreError::from)?;
        let sleeper = res_corpus::fetch::SystemSleeper;
        res_corpus::enrich::fetch_crossref_works(
            dois,
            config,
            Some(&limiter),
            Some(&cache),
            cancel,
            &resolver,
            &transport,
            &sleeper,
        )
        .map_err(CoreError::from)
    }

    /// Fetch Crossref enrichment from the unixref XML deposits (T2-10,
    /// RES-HC-11 \u00a729.4), one request per DOI, with the default provider
    /// identity. See [`Self::crossref_xml_fetch_with_config`].
    pub fn crossref_xml_fetch(
        &self,
        dois: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::WorkEnrichment>, CoreError> {
        self.crossref_xml_fetch_with_config(
            dois,
            &res_corpus::enrich::ProviderConfig::default(),
            cancel,
        )
    }

    /// Crossref unixref XML enrichment with a caller identity. Responses
    /// pass the RES-HC-11 structural XML guard (`xmlguard::check_xml`)
    /// before parsing and are cached under the `crossref-xml` provider key.
    pub fn crossref_xml_fetch_with_config(
        &self,
        dois: &[String],
        config: &res_corpus::enrich::ProviderConfig,
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::WorkEnrichment>, CoreError> {
        config.validate().map_err(CoreError::from)?;
        let limiter = res_corpus::fetch::PoliteRateLimiter::new(config.openalex_rps())
            .map_err(CoreError::from)?;
        let cache = DbResponseCache::new(&self.conn);
        let resolver = res_corpus::fetch::SystemResolver;
        let transport =
            res_corpus::fetch::TlsTransport::new(res_corpus::enrich::MAX_RESPONSE_BYTES)
                .map_err(CoreError::from)?;
        let sleeper = res_corpus::fetch::SystemSleeper;
        res_corpus::enrich::fetch_crossref_works_xml(
            dois,
            config,
            Some(&limiter),
            Some(&cache),
            cancel,
            &resolver,
            &transport,
            &sleeper,
        )
        .map_err(CoreError::from)
    }

    /// Fetch open-access enrichment from Unpaywall (T3-14). Unpaywall
    /// requires the caller's contact e-mail; it is sent only as the
    /// documented `email` query parameter.
    pub fn unpaywall_fetch(
        &self,
        dois: &[String],
        mailto: &str,
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::WorkEnrichment>, CoreError> {
        let config = res_corpus::enrich::ProviderConfig {
            mailto: Some(mailto.to_string()),
            api_key: None,
        };
        self.unpaywall_fetch_with_config(dois, &config, cancel)
    }

    /// Unpaywall enrichment with a full provider identity config.
    pub fn unpaywall_fetch_with_config(
        &self,
        dois: &[String],
        config: &res_corpus::enrich::ProviderConfig,
        cancel: &CancellationToken,
    ) -> Result<Vec<res_corpus::enrich::WorkEnrichment>, CoreError> {
        config.validate().map_err(CoreError::from)?;
        if config.mailto.is_none() {
            return Err(CoreError::Model(ModelError::InvalidInput(
                "Unpaywall requires a contact e-mail (mailto)".into(),
            )));
        }
        let limiter = res_corpus::fetch::PoliteRateLimiter::new(config.openalex_rps())
            .map_err(CoreError::from)?;
        let cache = DbResponseCache::new(&self.conn);
        let resolver = res_corpus::fetch::SystemResolver;
        let transport =
            res_corpus::fetch::TlsTransport::new(res_corpus::enrich::MAX_RESPONSE_BYTES)
                .map_err(CoreError::from)?;
        let sleeper = res_corpus::fetch::SystemSleeper;
        res_corpus::enrich::fetch_unpaywall_works(
            dois,
            config,
            Some(&limiter),
            Some(&cache),
            cancel,
            &resolver,
            &transport,
            &sleeper,
        )
        .map_err(CoreError::from)
    }

    /// Funder × term network from enrichment results (T3-14). Pure.
    pub fn funder_graph(
        &self,
        works: &[res_corpus::enrich::WorkEnrichment],
        work_terms: &[Vec<String>],
    ) -> Result<res_corpus::enrich::FunderGraph, CoreError> {
        res_corpus::enrich::funder_keyword_graph(works, work_terms).map_err(CoreError::from)
    }

    /// SVG rendering of [`Self::funder_graph`] (T3-14). Pure.
    pub fn funder_graph_svg(
        &self,
        works: &[res_corpus::enrich::WorkEnrichment],
        work_terms: &[Vec<String>],
        max_side: usize,
        title: &str,
    ) -> Result<String, CoreError> {
        let graph = self.funder_graph(works, work_terms)?;
        Ok(res_corpus::enrich::funder_graph_svg(
            &graph, max_side, title,
        ))
    }

    /// Live seed-similarity graph (T1-01, §7.1): resolve the seeds on
    /// OpenAlex, gather their referenced works plus the works citing them
    /// (capped at one 200-result page per `cites:` batch), merge any local
    /// corpus adjacency the caller supplies, then rank candidates with
    /// [`res_discovery::seed_similarity`] and render the similarity SVG.
    /// Network I/O happens only inside this explicit call, through the
    /// validated, rate-limited, cached provider session.
    #[allow(clippy::too_many_arguments)]
    pub fn seed_similarity_live(
        &self,
        seeds: &[String],
        local_references: &res_discovery::Adjacency,
        metric: res_discovery::SimilarityMetric,
        alpha: f64,
        max_nodes: usize,
        layout_seed: u64,
        config: &res_corpus::enrich::ProviderConfig,
        cancel: &CancellationToken,
    ) -> Result<SimilarityLiveOutput, CoreError> {
        let session = ProviderSession::new(&self.conn, config.clone())?;
        let seed_ids = resolve_seed_ids(&session, seeds, cancel)?;
        let seed_set: BTreeSet<&str> = seed_ids.iter().map(String::as_str).collect();

        let seed_works = session.works_by_ids(&seed_ids, cancel)?;
        let mut candidate_ids: BTreeSet<String> = BTreeSet::new();
        for work in &seed_works {
            for reference in &work.referenced_works {
                if !seed_set.contains(reference.as_str()) {
                    candidate_ids.insert(reference.clone());
                }
            }
        }
        let seed_refs: Vec<&str> = seed_ids.iter().map(String::as_str).collect();
        let filters =
            res_discovery::derivative::cites_filters(&seed_refs).map_err(disc_to_model)?;
        let mut citing_works = Vec::new();
        for filter in &filters {
            cancel.checkpoint()?;
            citing_works.extend(session.works_by_filter(filter, 200, None, cancel)?);
        }
        for work in &citing_works {
            if !seed_set.contains(work.id.as_str()) {
                candidate_ids.insert(work.id.clone());
            }
        }

        let candidate_works = if candidate_ids.is_empty() {
            Vec::new()
        } else {
            let ids: Vec<String> = candidate_ids.into_iter().collect();
            session.works_by_ids(&ids, cancel)?
        };
        let mut by_id: BTreeMap<String, &res_corpus::enrich::OpenAlexWork> = BTreeMap::new();
        for work in seed_works
            .iter()
            .chain(citing_works.iter())
            .chain(candidate_works.iter())
        {
            by_id.entry(work.id.clone()).or_insert(work);
        }

        // Reference adjacency: local corpus first, then everything fetched.
        let mut references: res_discovery::Adjacency = local_references.clone();
        for work in by_id.values() {
            let entry = references.entry(work.id.clone()).or_default();
            entry.extend(work.referenced_works.iter().cloned());
        }
        let mut citers: res_discovery::Adjacency = BTreeMap::new();
        for (paper, refs) in &references {
            for reference in refs {
                citers
                    .entry(reference.clone())
                    .or_default()
                    .insert(paper.clone());
            }
        }

        let mut scores: Vec<(String, f64)> = Vec::new();
        for work in by_id.values() {
            if seed_set.contains(work.id.as_str()) {
                continue;
            }
            let score = res_discovery::seed_similarity(
                &work.id,
                &seed_refs,
                &references,
                &citers,
                metric,
                alpha,
            )
            .map_err(disc_to_model)?;
            scores.push((work.id.clone(), score));
        }
        let ranked = res_discovery::rank_candidates(&scores, max_nodes).map_err(disc_to_model)?;

        let mut nodes: Vec<res_discovery::svg::GraphNode> = Vec::new();
        let mut node_index: BTreeMap<String, usize> = BTreeMap::new();
        let mut add_node =
            |id: &str, is_seed: bool, nodes: &mut Vec<res_discovery::svg::GraphNode>| {
                if node_index.contains_key(id) {
                    return;
                }
                let work = by_id.get(id);
                node_index.insert(id.to_string(), nodes.len());
                nodes.push(res_discovery::svg::GraphNode {
                    label: work
                        .map(|w| {
                            if w.title.trim().is_empty() {
                                w.id.clone()
                            } else {
                                w.title.clone()
                            }
                        })
                        .unwrap_or_else(|| id.to_string()),
                    year: work.and_then(|w| w.year).unwrap_or(0),
                    citations: work.map_or(0, |w| w.cited_by_count),
                    is_seed,
                });
            };
        for seed in &seed_ids {
            add_node(seed, true, &mut nodes);
        }
        for (id, _) in &ranked {
            add_node(id, false, &mut nodes);
        }
        let mut edges: Vec<(usize, usize, f64)> = Vec::new();
        for i in 0..nodes.len() {
            for j in (i + 1)..nodes.len() {
                let a = seed_ids_or_node(&seed_ids, &ranked, i);
                let b = seed_ids_or_node(&seed_ids, &ranked, j);
                let bc = res_discovery::bibliographic_coupling(&references, a, b);
                let cc = res_discovery::co_citation(&citers, a, b);
                let combined = alpha * bc + (1.0 - alpha) * cc;
                if combined > 0.0 {
                    edges.push((i, j, combined));
                }
            }
        }
        let pinned: Vec<usize> = (0..seed_ids.len()).collect();
        let positions =
            res_discovery::layout::force_layout(nodes.len(), &edges, &pinned, layout_seed)
                .map_err(disc_to_model)?;
        let svg = res_discovery::svg::similarity_svg(
            &nodes,
            &positions,
            &edges,
            "Seed similarity (live OpenAlex)",
        )
        .map_err(disc_to_model)?;
        Ok(SimilarityLiveOutput {
            seed_ids,
            ranked,
            svg,
        })
    }

    /// Live derivative works (T1-02, §7.2): fetch works citing the seeds,
    /// count their seed references from the provider record itself (never
    /// from the filter that found them), flag local-corpus members from the
    /// stored corpus, and rank with [`res_discovery::derivative_works`].
    /// Citing retrieval is capped at one 200-result page per `cites:` batch.
    pub fn derivative_works_live(
        &self,
        project_id: &str,
        seed_openalex_ids: &[String],
        min_overlap: usize,
        config: &res_corpus::enrich::ProviderConfig,
        cancel: &CancellationToken,
    ) -> Result<Vec<res_discovery::derivative::CitingCandidate>, CoreError> {
        let mut seed_ids: Vec<String> = Vec::new();
        for raw in seed_openalex_ids {
            let id = res_corpus::enrich::normalise_openalex_id(raw).ok_or_else(|| {
                CoreError::Model(ModelError::InvalidInput(format!(
                    "not an OpenAlex work id: {raw}"
                )))
            })?;
            if !seed_ids.contains(&id) {
                seed_ids.push(id);
            }
        }
        if seed_ids.is_empty() {
            return Err(CoreError::Model(ModelError::InvalidInput(
                "at least one seed work id is required".into(),
            )));
        }
        let session = ProviderSession::new(&self.conn, config.clone())?;
        let seed_refs: Vec<&str> = seed_ids.iter().map(String::as_str).collect();
        let filters =
            res_discovery::derivative::cites_filters(&seed_refs).map_err(disc_to_model)?;
        let seed_set: res_discovery::IdSet = seed_ids.iter().cloned().collect();
        let mut candidates = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for filter in &filters {
            cancel.checkpoint()?;
            for work in session.works_by_filter(filter, 200, None, cancel)? {
                if !seen.insert(work.id.clone()) {
                    continue;
                }
                let references: res_discovery::IdSet =
                    work.referenced_works.iter().cloned().collect();
                let in_local = res_db::papers::contains_work(
                    &self.conn,
                    project_id,
                    Some(&work.id),
                    work.doi.as_deref(),
                )?;
                candidates.push(res_discovery::derivative::CitingCandidate {
                    id: work.id.clone(),
                    year: work.year.unwrap_or(0),
                    cited_by: work.cited_by_count,
                    seed_overlap: res_discovery::derivative::seed_overlap_count(
                        &references,
                        &seed_set,
                    ),
                    in_local_corpus: in_local,
                    oa_url: work.oa_url.clone(),
                    is_retracted: work.is_retracted,
                });
            }
        }
        res_discovery::derivative::derivative_works(&candidates, min_overlap)
            .map_err(disc_to_model)
            .map_err(CoreError::from)
    }

    /// Live instant topic bubble map (T1-06, §7.6): search OpenAlex for
    /// `query`, cluster the top `top_n` results (30..=300) by TF-IDF cosine,
    /// and render the interactive bubble SVG. Retrieval uses the polite,
    /// cached provider session (rate limit + optional `api_key`/`mailto`).
    pub fn topic_bubble_map_live(
        &self,
        query: &str,
        top_n: usize,
        k: usize,
        seed: u64,
        config: &res_corpus::enrich::ProviderConfig,
        cancel: &CancellationToken,
    ) -> Result<String, CoreError> {
        if !(30..=300).contains(&top_n) {
            return Err(CoreError::Model(ModelError::InvalidInput(
                "top_n must be within 30..=300".into(),
            )));
        }
        let session = ProviderSession::new(&self.conn, config.clone())?;
        let works = session.search(query, top_n, cancel)?;
        let clusters = assemble_bubble_clusters(&works, k, seed)?;
        res_discovery::svg::bubble_map_svg(&clusters, &format!("Topic map: {query}"))
            .map_err(disc_to_model)
            .map_err(CoreError::from)
    }

    /// Check one stored watch against OpenAlex (T1-08, §7.8) and persist
    /// only new alerts, in one transaction (`res-db::watch::record_check`).
    ///
    /// * `paper` watches fetch works citing the seed (DOI resolved first);
    /// * `author` watches fetch by `authors.id:`/`authors.orcid:` filter;
    /// * `query_oql` watches run the stored identifier as a search query.
    ///
    /// When the watch was checked before, results are limited to
    /// publications on/after the last check date. Provider failures are
    /// recorded on the watch (`record_error`) and returned as errors.
    /// Official CASP qualitative-checklist questions (T2-09).
    pub fn casp_questions(&self) -> Vec<String> {
        res_slr::appraisal::casp_questions()
    }

    /// Official JBI checklist questions for `design`
    /// (`cross_sectional` / `cohort` / `qualitative`, T2-09).
    pub fn jbi_questions(&self, design: &str) -> Result<Vec<String>, CoreError> {
        let design = res_slr::appraisal::JbiDesign::parse(design).map_err(slr_to_model)?;
        Ok(res_slr::appraisal::jbi_questions(design))
    }

    /// Validate one CASP/JBI checklist appraisal and persist it for
    /// (`project_id`, `paper_id`). `tool` is `casp`, `jbi_cross_sectional`,
    /// `jbi_cohort`, or `jbi_qualitative`; `answers` are canonical answer
    /// labels in question order; `decision` is required for JBI tools and
    /// must be omitted for CASP. Returns the validated appraisal.
    pub fn record_checklist_appraisal(
        &mut self,
        project_id: &str,
        paper_id: &str,
        tool: &str,
        answers: &[&str],
        decision: Option<&str>,
        rationale: &str,
    ) -> Result<res_slr::appraisal::ChecklistAppraisal, CoreError> {
        let tool = res_slr::appraisal::ChecklistTool::parse(tool).map_err(slr_to_model)?;
        let mut parsed = Vec::with_capacity(answers.len());
        for answer in answers {
            parsed.push(res_slr::appraisal::ChecklistAnswer::parse(answer).map_err(slr_to_model)?);
        }
        let decision = match decision {
            Some(text) => Some(res_slr::appraisal::JbiDecision::parse(text).map_err(slr_to_model)?),
            None => None,
        };
        let appraisal = res_slr::appraisal::appraise_checklist(paper_id, tool, parsed, decision)
            .map_err(slr_to_model)?;
        let domains: Vec<(String, String, String)> = tool
            .questions()
            .iter()
            .zip(appraisal.answers.iter())
            .map(|(question, answer)| {
                (
                    question.clone(),
                    answer.as_str().to_string(),
                    rationale.to_string(),
                )
            })
            .collect();
        res_db::papers::record_checklist_appraisal(
            &self.conn,
            project_id,
            paper_id,
            tool.instrument(),
            &domains,
            &appraisal.overall_label(),
            now_ms(),
        )?;
        Ok(appraisal)
    }

    /// Per-question Yes/No/Unclear summary chart for one checklist tool.
    pub fn checklist_summary_svg(
        &self,
        appraisals: &[res_slr::appraisal::ChecklistAppraisal],
    ) -> Result<String, CoreError> {
        Ok(res_slr::appraisal::checklist_summary_svg(appraisals).map_err(slr_to_model)?)
    }

    /// Create a consistent backup of the engine database at `path`
    /// (§20.4, `VACUUM INTO`) and verify it. The target must not exist.
    pub fn backup_database(
        &self,
        path: &std::path::Path,
    ) -> Result<res_db::backup::BackupInfo, CoreError> {
        res_db::backup::backup_to(&self.conn, path)?;
        Ok(res_db::backup::verify_backup(path)?)
    }

    /// Verify a backup file without touching the engine database (§20.4).
    pub fn verify_backup_file(
        path: &std::path::Path,
    ) -> Result<res_db::backup::BackupInfo, CoreError> {
        Ok(res_db::backup::verify_backup(path)?)
    }

    /// Restore a verified backup into the engine database (§20.4). The
    /// backup's schema version and layout must match exactly; on error the
    /// database is left unchanged.
    pub fn restore_database(
        &mut self,
        path: &std::path::Path,
    ) -> Result<res_db::backup::RestoreReport, CoreError> {
        Ok(res_db::backup::restore_from(&mut self.conn, path)?)
    }

    /// Flush the WAL into the main database file; returns frames remaining.
    pub fn checkpoint_wal(&self) -> Result<i64, CoreError> {
        Ok(res_db::backup::checkpoint_wal(&self.conn)?)
    }

    /// Export one project (project row plus all project-scoped tables) as
    /// neutral JSON (§20.4), dumped generically from the live schema.
    pub fn export_project_neutral(&self, project_id: &str) -> Result<String, CoreError> {
        Ok(res_db::backup::export_project_neutral(
            &self.conn,
            project_id,
            now_ms(),
        )?)
    }

    pub fn check_watch_updates_live(
        &mut self,
        watch_id: &str,
        config: &res_corpus::enrich::ProviderConfig,
        cancel: &CancellationToken,
    ) -> Result<WatchCheckOutput, CoreError> {
        let watch = res_db::watch::get_watch(&self.conn, watch_id)?.ok_or_else(|| {
            CoreError::Model(ModelError::InvalidInput(format!(
                "unknown watch {watch_id}"
            )))
        })?;
        let session = ProviderSession::new(&self.conn, config.clone())?;
        let since = watch
            .last_checked_at_ms
            .map(res_corpus::enrich::ymd_from_epoch_ms);
        let fetched = (|| -> Result<Vec<res_corpus::enrich::OpenAlexWork>, CoreError> {
            match watch.kind.as_str() {
                "paper" => {
                    let seed_id = if let Some(id) =
                        res_corpus::enrich::normalise_openalex_id(&watch.identifier)
                    {
                        id
                    } else if res_corpus::enrich::normalise_doi(&watch.identifier).is_some() {
                        let works = session
                            .works_by_dois(std::slice::from_ref(&watch.identifier), cancel)?;
                        works.first().map(|w| w.id.clone()).ok_or_else(|| {
                            CoreError::Model(ModelError::InvalidInput(format!(
                                "watched DOI not found on OpenAlex: {}",
                                watch.identifier
                            )))
                        })?
                    } else {
                        return Err(CoreError::Model(ModelError::InvalidInput(format!(
                            "paper watch identifier is neither a DOI nor an OpenAlex id: {}",
                            watch.identifier
                        ))));
                    };
                    let mut filter = format!("cites:{seed_id}");
                    if let Some(date) = &since {
                        filter.push_str(&format!(",from_publication_date:{date}"));
                    }
                    session.works_by_filter(&filter, 25, Some("publication_date:desc"), cancel)
                }
                "author" => {
                    let identifier = watch.identifier.trim();
                    let base = if let Some(rest) = identifier.strip_prefix("A") {
                        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
                            format!("authors.id:{identifier}")
                        } else {
                            return Err(CoreError::Model(ModelError::InvalidInput(
                                "author watch id must look like A<digits>".into(),
                            )));
                        }
                    } else if identifier.contains("orcid.org/") {
                        let orcid = identifier.rsplit('/').next().unwrap_or_default();
                        format!("authors.orcid:{orcid}")
                    } else {
                        return Err(CoreError::Model(ModelError::InvalidInput(
                            "author watch identifier must be an OpenAlex author id (A…) or ORCID URL"
                                .into(),
                        )));
                    };
                    let filter = match &since {
                        Some(date) => format!("{base},from_publication_date:{date}"),
                        None => base,
                    };
                    session.works_by_filter(&filter, 25, Some("publication_date:desc"), cancel)
                }
                "query_oql" => session.search(&watch.identifier, 25, cancel),
                other => Err(CoreError::Model(ModelError::InvalidInput(format!(
                    "unknown watch kind {other}"
                )))),
            }
        })();
        let works = match fetched {
            Ok(works) => works,
            Err(err) => {
                let _ =
                    res_db::watch::record_error(&self.conn, watch_id, &err.to_string(), now_ms());
                return Err(err);
            }
        };
        let items: Vec<res_db::watch::AlertItem> = works
            .iter()
            .map(|w| res_db::watch::AlertItem {
                openalex_id: w.id.clone(),
                title: if w.title.trim().is_empty() {
                    w.id.clone()
                } else {
                    w.title.clone()
                },
                pub_date: w.year.map(|y| y.to_string()),
                authors_summary: Some(w.authors_summary()),
            })
            .collect();
        drop(session);
        let new_items = res_db::watch::record_check(&mut self.conn, watch_id, &items, now_ms())?;
        Ok(WatchCheckOutput {
            new_items,
            event: res_discovery::watch_event(watch_id, new_items),
        })
    }

    /// Run the offline self-check suite in a fixed order.
    pub fn self_check(&self) -> SelfCheckReport {
        let mut items = Vec::with_capacity(10);

        items.push(match res_db::check_sqlite_version(&self.conn) {
            Ok(v) => SelfCheckItem {
                name: "sqlite_version_gate".into(),
                ok: true,
                detail: format!("SQLite {v} >= 3.54.1"),
            },
            Err(e) => SelfCheckItem {
                name: "sqlite_version_gate".into(),
                ok: false,
                detail: e.to_string(),
            },
        });

        let mut a = SeededRng::new(2026);
        let mut b = SeededRng::new(2026);
        let reproducible = (0..16).all(|_| a.next_u64() == b.next_u64());
        items.push(SelfCheckItem {
            name: "seeded_rng_reproducible".into(),
            ok: reproducible,
            detail: "seed 2026, 16 draws".into(),
        });

        let svg_ok = res_svg::SvgDoc::new(120.0, 40.0)
            .and_then(|mut doc| {
                doc.rect(0.0, 0.0, 120.0, 40.0, "#0072B2")?;
                doc.text(4.0, 20.0, "smoke")?;
                Ok(doc.finish())
            })
            .map(|svg| svg.starts_with("<svg ") && svg.trim_end().ends_with("</svg>"));
        items.push(SelfCheckItem {
            name: "svg_smoke_render".into(),
            ok: matches!(svg_ok, Ok(true)),
            detail: "deterministic SVG document".into(),
        });

        // Hedges' g reference: d = 1 (mean gap 2, pooled SD 2), df = 38,
        // J = 1 - 3/(4*38 - 1) = 1 - 3/151, so g = J.
        let hedges = res_meta::effect::compute_effect(
            res_meta::effect::EffectKind::Smd,
            &res_meta::effect::StudyData::Continuous {
                mean1: 10.0,
                sd1: 2.0,
                n1: 20,
                mean2: 8.0,
                sd2: 2.0,
                n2: 20,
            },
        );
        let hedges_ok = hedges.is_ok_and(|e| (e.y - (1.0 - 3.0 / 151.0)).abs() < 1e-9);
        items.push(SelfCheckItem {
            name: "hedges_g_reference".into(),
            ok: hedges_ok,
            detail: "Hedges' g matches the closed-form small-sample correction".into(),
        });

        let png_ok = res_svg::render::svg_to_png(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#440154"/></svg>"##,
            96,
            &CancellationToken::new(),
            &mut |_| {},
        )
        .map(|png| png.starts_with(&[0x89, b'P', b'N', b'G']));
        items.push(SelfCheckItem {
            name: "resvg_png_render".into(),
            ok: matches!(png_ok, Ok(true)),
            detail: "resvg rasterises to a PNG signature".into(),
        });

        items.push(SelfCheckItem {
            name: "contract_version".into(),
            ok: CONTRACT_VERSION == "1.1.0",
            detail: format!("contract {CONTRACT_VERSION}"),
        });

        let token = CancellationToken::new();
        token.cancel();
        items.push(SelfCheckItem {
            name: "cancellation_checkpoint".into(),
            ok: token.checkpoint() == Err(ModelError::Cancelled),
            detail: "cancelled token reports Cancelled".into(),
        });

        let world_ok = matches!(
            res_viz_adv::world::outlines(),
            Ok(shapes) if !shapes.is_empty()
        );
        items.push(SelfCheckItem {
            name: "world_110m_load".into(),
            ok: world_ok,
            detail: "embedded Natural Earth 110m outlines decode".into(),
        });

        let prisma_input = res_slr::prisma::PrismaInput {
            identified_by_source: vec![("scopus".into(), 100), ("wos".into(), 50)],
            duplicates_removed: 30,
            excluded_ta: 80,
            not_retrieved: 10,
            excluded_ft_reasons: vec![
                ("wrong_outcome".into(), 12),
                ("wrong_study_design".into(), 3),
            ],
            ..Default::default()
        };
        let prisma_ok = res_slr::prisma::PrismaFlow::compute(&prisma_input)
            .and_then(|flow| flow.check_balance())
            .is_ok();
        items.push(SelfCheckItem {
            name: "prisma_balance".into(),
            ok: prisma_ok,
            detail: "reference PRISMA flow satisfies every RES-HC-09 identity".into(),
        });

        let corpus_token = CancellationToken::new();
        corpus_token.cancel();
        let corpus_docs = vec![
            ("a".to_string(), Some(2020), "alpha beta gamma".to_string()),
            ("b".to_string(), Some(2021), "beta gamma delta".to_string()),
        ];
        let corpus_matrix =
            res_corpus::topics::build_corpus(&corpus_docs).map(|c| res_corpus::topics::tfidf(&c));
        let corpus_cancel_ok = match corpus_matrix {
            Ok(m) => matches!(
                res_corpus::topics::nmf(&m, 1, 5, 7, &corpus_token),
                Err(ModelError::Cancelled)
            ),
            Err(_) => false,
        };
        items.push(SelfCheckItem {
            name: "corpus_cancel_propagates".into(),
            ok: corpus_cancel_ok,
            detail: "pre-cancelled NMF returns Cancelled before any iteration".into(),
        });

        let affiliation_ok =
            res_corpus::affiliation::normalise_affiliation("Univ. of Sumatera Utara")
                == "university sumatera utara";
        items.push(SelfCheckItem {
            name: "affiliation_normalise".into(),
            ok: affiliation_ok,
            detail: "reference abbreviation expansion and stopword removal".into(),
        });

        let mut registry = JobRegistry::new();
        let (job, job_token) = registry.start();
        let cancelled = registry.cancel(job);
        let finished = registry.finish(job);
        items.push(SelfCheckItem {
            name: "job_registry".into(),
            ok: cancelled
                && job_token.is_cancelled()
                && finished
                && !registry.cancel(job)
                && registry.active() == 0,
            detail: "cancel is idempotent; finished jobs are removed".into(),
        });

        SelfCheckReport { items }
    }
}

/// One author entry parsed from the stored `authors_json` array.
struct StoredAuthor {
    name: String,
    country_iso: Option<String>,
}

fn parse_stored_authors(authors_json: &str) -> Vec<StoredAuthor> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(authors_json) else {
        return Vec::new();
    };
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            Some(StoredAuthor {
                name,
                country_iso: item
                    .get("country_iso")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty()),
            })
        })
        .collect()
}

fn title_token_set(title: &str) -> std::collections::BTreeSet<String> {
    title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn title_similarity(a: &str, b: &str) -> f64 {
    let set_a = title_token_set(a);
    let set_b = title_token_set(b);
    let union = set_a.union(&set_b).count();
    if union == 0 {
        return 1.0;
    }
    let intersection = set_a.intersection(&set_b).count();
    intersection as f64 / union as f64
}

#[derive(Default)]
struct CountryAcc {
    documents: i64,
    citations: i64,
    scp: i64,
    mcp: i64,
}

/// Assemble the nine-sheet workbook content for one project from the store:
/// papers + effective screening, author impact profiles, Bradford-zoned
/// sources, SCP/MCP countries, the dedup audit trail, and PRISMA counts.
fn assemble_workbook_data(
    conn: &res_db::SqliteConnection,
    project_id: &str,
    seed: Option<u64>,
    generated_on: &str,
    doctor_warnings: &[String],
) -> Result<res_export_xlsx::WorkbookData, CoreError> {
    use std::collections::{BTreeMap, BTreeSet};
    let papers = res_db::papers::paper_export_rows(conn, project_id)?;
    let stats = res_db::papers::corpus_stats(conn, project_id)?;
    let prisma = res_db::papers::prisma_screening_counts(conn, project_id)?;
    let duplicates = res_db::papers::duplicate_count(conn, project_id)?;
    let project_title = res_db::papers::project_title(conn, project_id)?.unwrap_or_default();

    let now_year = generated_on
        .get(..4)
        .and_then(|prefix| prefix.parse::<i32>().ok())
        .filter(|year| (1900..=2100).contains(year))
        .or(stats.year_max)
        .unwrap_or(2000);

    let mut paper_rows = Vec::with_capacity(papers.len());
    let mut author_inputs: BTreeMap<String, Vec<res_discovery::ImpactInput>> = BTreeMap::new();
    let mut countries: BTreeMap<String, CountryAcc> = BTreeMap::new();
    let mut sources: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for paper in &papers {
        paper_rows.push(res_export_xlsx::PaperExportRow {
            title: paper.title.clone(),
            doi: paper.doi.clone(),
            year: paper.year,
            venue: paper.venue.clone(),
            citations: paper.citations,
            oa_status: paper.oa_status.clone(),
            is_retracted: paper.is_retracted,
            screening_ta: paper.screening_ta.clone(),
            screening_ft: paper.screening_ft.clone(),
            reason: paper.reason.clone(),
        });
        // Merged duplicates stay visible on the Papers sheet and the dedup
        // audit, but bibliometric aggregations count canonical rows only.
        if paper.is_duplicate_of.is_some() {
            continue;
        }
        let authors = parse_stored_authors(&paper.authors_json);
        let names: Vec<String> = authors.iter().map(|a| a.name.clone()).collect();
        let input = res_discovery::ImpactInput {
            year: paper.year.unwrap_or(0),
            citations: u64::try_from(paper.citations).unwrap_or(0),
            authors: names.clone(),
        };
        for author in &authors {
            author_inputs
                .entry(author.name.clone())
                .or_default()
                .push(input.clone());
            if let Some(iso) = &author.country_iso {
                countries.entry(iso.clone()).or_default();
            }
        }
        let distinct_countries: BTreeSet<&str> = authors
            .iter()
            .filter_map(|a| a.country_iso.as_deref())
            .collect();
        for iso in &distinct_countries {
            let Some(acc) = countries.get_mut(*iso) else {
                continue;
            };
            acc.documents += 1;
            acc.citations += paper.citations;
            if distinct_countries.len() <= 1 {
                acc.scp += 1;
            } else {
                acc.mcp += 1;
            }
        }
        if let Some(venue) = paper
            .venue
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            let entry = sources.entry(venue.to_string()).or_insert((0, 0));
            entry.0 += 1;
            entry.1 += paper.citations;
        }
    }

    let mut author_rows = Vec::new();
    for (name, inputs) in &author_inputs {
        let report = res_discovery::impact_profile(inputs, now_year)
            .map_err(|e| ModelError::InvalidInput(format!("author impact for {name}: {e}")))?;
        author_rows.push(res_export_xlsx::AuthorExportRow {
            author: name.clone(),
            documents: inputs.len() as i64,
            citations: i64::try_from(report.total_citations).unwrap_or(i64::MAX),
            h: report.h_index as i64,
            g: report.g_index as i64,
            m: report.m_index,
            e: report.e_index,
            hi_norm: report.hi_norm as i64,
            awcr: report.awcr,
        });
    }
    author_rows.sort_by(|a, b| {
        b.citations
            .cmp(&a.citations)
            .then_with(|| a.author.cmp(&b.author))
    });

    let mut country_rows: Vec<res_export_xlsx::CountryExportRow> = countries
        .into_iter()
        .map(|(iso, acc)| {
            let total = acc.scp + acc.mcp;
            res_export_xlsx::CountryExportRow {
                country_iso: iso,
                documents: acc.documents,
                citations: acc.citations,
                scp: acc.scp,
                mcp: acc.mcp,
                pct_mcp: if total > 0 {
                    acc.mcp as f64 / total as f64
                } else {
                    0.0
                },
            }
        })
        .collect();
    country_rows.sort_by(|a, b| {
        b.documents
            .cmp(&a.documents)
            .then_with(|| a.country_iso.cmp(&b.country_iso))
    });

    let total_docs: i64 = sources.values().map(|(docs, _)| *docs).sum();
    let mut source_rows: Vec<(String, i64, i64)> = sources
        .into_iter()
        .map(|(name, (d, c))| (name, d, c))
        .collect();
    source_rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut cumulative = 0i64;
    let mut source_export = Vec::with_capacity(source_rows.len());
    for (name, docs, cites) in source_rows {
        // Bradford zones by cumulative thirds: a source belongs to the zone
        // its preceding cumulative count falls into, so a lone source is
        // always zone 1 (core).
        let before = cumulative as f64;
        let zone = if total_docs == 0 || before < (total_docs as f64) / 3.0 {
            1
        } else if before < (2.0 * total_docs as f64) / 3.0 {
            2
        } else {
            3
        };
        cumulative += docs;
        source_export.push(res_export_xlsx::SourceExportRow {
            source: name,
            documents: docs,
            citations: cites,
            bradford_zone: zone,
            watchlist_badge: String::new(),
        });
    }

    let by_id: BTreeMap<&str, &res_db::papers::PaperExportRow> =
        papers.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut dedup_rows = Vec::new();
    for paper in &papers {
        let Some(kept_id) = paper.is_duplicate_of.as_deref() else {
            continue;
        };
        let (similarity, reason) = match by_id.get(kept_id) {
            Some(kept) if paper.doi.is_some() && paper.doi == kept.doi => (1.0, "DOI".to_string()),
            Some(kept) => (
                title_similarity(&paper.title, &kept.title),
                "Title".to_string(),
            ),
            None => (0.0, "Title".to_string()),
        };
        dedup_rows.push(res_export_xlsx::DedupExportRow {
            merged_id: paper.id.clone(),
            kept_id: kept_id.to_string(),
            similarity,
            reason,
        });
    }

    let mut prisma_stages: Vec<(String, i64)> = vec![
        ("Records identified (stored)".to_string(), stats.papers),
        ("Duplicate records removed".to_string(), duplicates),
        (
            "Records screened (title/abstract)".to_string(),
            stats.papers - duplicates,
        ),
        ("Excluded at title/abstract".to_string(), prisma.ta_excluded),
        (
            "Reports sought for retrieval".to_string(),
            prisma.ta_included,
        ),
        ("Reports not retrieved".to_string(), prisma.ft_not_retrieved),
    ];
    for (reason, count) in &prisma.ft_excluded_reasons {
        prisma_stages.push((format!("Excluded at full text: {reason}"), *count));
    }
    prisma_stages.push(("Studies included".to_string(), prisma.ft_included));

    let year_range = match (stats.year_min, stats.year_max) {
        (Some(lo), Some(hi)) => format!("{lo}\u{2013}{hi}"),
        (Some(only), None) | (None, Some(only)) => only.to_string(),
        (None, None) => "unknown".to_string(),
    };
    Ok(res_export_xlsx::WorkbookData {
        summary: res_export_xlsx::SummaryInfo {
            project_title,
            project_id: project_id.to_string(),
            generated_on: generated_on.to_string(),
            seed,
            total_records: stats.papers,
            parameters: vec![
                ("Corpus year range".to_string(), year_range),
                ("Retracted records".to_string(), stats.retracted.to_string()),
                (
                    "Records with known OA status".to_string(),
                    stats.oa_known.to_string(),
                ),
            ],
            doctor_warnings: doctor_warnings.to_vec(),
        },
        papers: paper_rows,
        authors: author_rows,
        sources: source_export,
        countries: country_rows,
        clusters: Vec::new(),
        sna: Vec::new(),
        dedup: dedup_rows,
        prisma_stages,
        meta_studies: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_check_passes_on_bundled_sqlite() {
        let engine = ResearchEngine::new().expect("engine");
        let report = engine.self_check();
        assert!(report.all_ok(), "{report:?}");
        assert_eq!(report.items.len(), 12);
    }

    #[test]
    fn facade_reports_versions() {
        let engine = ResearchEngine::new().expect("engine");
        assert_eq!(engine.version(), version());
        assert_eq!(engine.contract_version(), "1.1.0");
        assert!(engine.sqlite_version().expect("sqlite").starts_with("3."));
    }

    #[test]
    fn engine_jobs_are_cancellable_and_tracked() {
        let mut engine = ResearchEngine::new().expect("engine");
        let (job, token) = engine.start_job();
        assert_eq!(engine.active_jobs(), 1);
        assert!(engine.cancel_job(job));
        assert!(token.is_cancelled());
        assert!(engine.finish_job(job));
        assert_eq!(engine.active_jobs(), 0);
    }

    #[test]
    fn topic_model_runs_as_job_with_progress_and_final_event() {
        let mut engine = ResearchEngine::new().expect("engine");
        let docs = vec![
            (
                "a".to_string(),
                Some(2020),
                "solar panel energy grid".to_string(),
            ),
            (
                "b".to_string(),
                Some(2021),
                "solar energy storage battery".to_string(),
            ),
            (
                "c".to_string(),
                Some(2022),
                "protein folding enzyme structure".to_string(),
            ),
            (
                "d".to_string(),
                Some(2023),
                "enzyme protein catalysis structure".to_string(),
            ),
        ];
        let token = CancellationToken::new();
        let mut events: Vec<f64> = Vec::new();
        let out = engine
            .topic_model_nmf(
                &docs,
                TopicParams {
                    k: 2,
                    iterations: 30,
                    seed: 42,
                    n_terms: 3,
                },
                &token,
                &mut |p| events.push(p),
            )
            .expect("nmf");
        assert_eq!(out.doc_ids.len(), 4);
        assert_eq!(out.topics.len(), 2);
        assert_eq!(out.doc_topic.len(), 4);
        assert_eq!(events.last().copied(), Some(1.0));
        assert!(
            events.windows(2).all(|w| w[0] <= w[1]),
            "progress is monotone"
        );
        assert_eq!(engine.active_jobs(), 0, "job removed after completion");
    }

    #[test]
    fn cancelled_topic_model_leaves_no_job_behind() {
        let mut engine = ResearchEngine::new().expect("engine");
        let docs = vec![
            ("a".to_string(), None, "one two".to_string()),
            ("b".to_string(), None, "two three".to_string()),
        ];
        let token = CancellationToken::new();
        token.cancel();
        let err = engine
            .topic_model_lda(
                &docs,
                TopicParams {
                    k: 1,
                    iterations: 10,
                    seed: 1,
                    n_terms: 2,
                },
                &token,
                &mut |_| {},
            )
            .expect_err("cancelled");
        assert!(matches!(err, CoreError::Model(ModelError::Cancelled)));
        assert_eq!(engine.active_jobs(), 0);
    }

    #[test]
    fn affiliation_and_openalex_plan_are_pure_facade_calls() {
        let engine = ResearchEngine::new().expect("engine");
        assert_eq!(
            engine.normalise_affiliation("Universitas Sumatera Utara"),
            "university sumatera utara"
        );
        let token = CancellationToken::new();
        let urls = engine
            .openalex_request_plan(&["10.1000/a".to_string()], 50, &token)
            .expect("plan");
        assert_eq!(urls.len(), 1);
        assert!(urls[0].starts_with("https://api.openalex.org/works"));
        // A cancelled token must stop `openalex_fetch` before any network I/O.
        token.cancel();
        let err = engine
            .openalex_fetch(&["10.1000/a".to_string()], 50, &token)
            .expect_err("cancelled fetch must fail");
        assert!(matches!(err, CoreError::Model(ModelError::Cancelled)));
    }

    const CORE_FIXTURE: &str = include_str!("../tests/fixtures/core_papers.json");

    #[test]
    fn core_papers_json_is_stored_with_adapter_rules() {
        let mut engine = ResearchEngine::new().expect("engine");
        let summary = engine
            .import_core_papers("proj-1", CORE_FIXTURE, 1_000)
            .expect("import");
        // Fixture: 5 records, 1 without title (rejected), 4 accepted.
        assert_eq!(summary.import.rejected.len(), 1);
        assert_eq!(summary.import.rejected[0].0, 2);
        assert_eq!(summary.stored, 4);
        assert_eq!(engine.paper_count("proj-1").expect("count"), 4);
        // Only the first record carries an ISSN, which the DTO does not hold.
        assert_eq!(summary.import.issn_not_carried, 1);
        // The "Smith J." reference has no DOI and stays unresolved.
        assert_eq!(summary.import.unresolved_references, 1);
    }

    /// Verbatim copy of the AGENT-CORE exporter fixture
    /// (`rust/crates/bibsna-core/tests/fixtures/papers.json` on `main`, PR #77).
    const CORE_EXPORTER_FIXTURE: &str = include_str!("../tests/fixtures/core_exporter_papers.json");

    #[test]
    fn core_exporter_fixture_imports_and_resolves() {
        let mut engine = ResearchEngine::new().expect("engine");
        let summary = engine
            .import_core_papers("proj-core", CORE_EXPORTER_FIXTURE, 1_000)
            .expect("import actual core exporter output");
        // The exporter fixture: p1 (issn, cites p2 by raw reference) and p2.
        assert!(summary.import.rejected.is_empty());
        assert_eq!(summary.stored, 2);
        assert_eq!(engine.paper_count("proj-core").expect("count"), 2);
        // p1 carries an ISSN, which the neutral DTO does not hold yet.
        assert_eq!(summary.import.issn_not_carried, 1);
        // p1's raw reference contains p2's DOI and resolves to the local id.
        assert_eq!(summary.import.unresolved_references, 0);
        let refs = res_db::papers::references_json(&engine.conn, "p1")
            .expect("query")
            .expect("p1 stored");
        assert_eq!(refs, r#"["p2"]"#);
    }

    #[test]
    fn core_import_resolves_doi_references_into_stored_local_ids() {
        let mut engine = ResearchEngine::new().expect("engine");
        engine
            .import_core_papers("proj-1", CORE_FIXTURE, 1_000)
            .expect("import");
        let refs = res_db::papers::references_json(&engine.conn, "p1")
            .expect("query")
            .expect("p1 stored");
        assert_eq!(refs, r#"["p2"]"#);
    }

    #[test]
    fn core_import_is_atomic_on_duplicate_id() {
        let mut engine = ResearchEngine::new().expect("engine");
        engine
            .import_core_papers("proj-1", CORE_FIXTURE, 1_000)
            .expect("first import");
        let second = engine.import_core_papers("proj-1", CORE_FIXTURE, 2_000);
        assert!(second.is_err(), "duplicate ids must not be stored twice");
        assert_eq!(engine.paper_count("proj-1").expect("count"), 4);
    }

    #[test]
    fn malformed_core_document_is_an_error() {
        let mut engine = ResearchEngine::new().expect("engine");
        assert!(engine.import_core_papers("p", "{}", 1).is_err());
        assert!(engine.import_core_papers("p", "not json", 1).is_err());
        assert_eq!(engine.paper_count("p").expect("count"), 0);
    }

    #[test]
    fn ordination_facade_returns_shapes_and_validates_input() {
        let mut engine = ResearchEngine::new().expect("engine");
        let token = CancellationToken::new();
        let data = vec![
            vec![1.0, 2.0, 3.0],
            vec![2.0, 1.0, 0.0],
            vec![3.0, 5.0, 1.0],
            vec![4.0, 2.0, 2.0],
        ];
        let pca = engine.pca(&data, 2, &token, &mut |_| {}).expect("pca");
        assert_eq!(pca.components.len(), 2);
        assert_eq!(pca.scores.len(), 4);

        let dist = vec![
            vec![0.0, 1.0, 2.0],
            vec![1.0, 0.0, 1.0],
            vec![2.0, 1.0, 0.0],
        ];
        let mds = engine.mds(&dist, 2, &token, &mut |_| {}).expect("mds");
        assert_eq!(mds.coords.len(), 3);

        let counts = vec![vec![10.0, 2.0], vec![3.0, 8.0]];
        assert!(engine.correspondence(&counts, &token, &mut |_| {}).is_ok());

        let bad = vec![vec![2.0, 0.0], vec![0.0, 1.0]];
        let err = engine
            .mca(&bad, &token, &mut |_| {})
            .expect_err("non-indicator");
        assert!(matches!(err, CoreError::Model(ModelError::InvalidInput(_))));
        assert_eq!(engine.active_jobs(), 0);
    }

    #[test]
    fn cancelled_ordination_maps_to_model_cancelled() {
        let mut engine = ResearchEngine::new().expect("engine");
        let token = CancellationToken::new();
        token.cancel();
        let data = vec![vec![1.0, 2.0], vec![2.0, 1.0], vec![3.0, 3.0]];
        let err = engine
            .pca(&data, 1, &token, &mut |_| {})
            .expect_err("cancelled");
        assert!(matches!(err, CoreError::Model(ModelError::Cancelled)));
        assert_eq!(engine.active_jobs(), 0);
    }

    #[test]
    fn root_token_is_shared_with_clones() {
        let engine = ResearchEngine::new().expect("engine");
        let token = engine.cancellation_token();
        token.cancel();
        assert!(engine.cancellation_token().is_cancelled());
    }

    #[test]
    fn build_report_assembles_stored_data_and_pdf() {
        let mut engine = ResearchEngine::new().expect("engine");
        engine
            .import_core_papers("proj-report", CORE_EXPORTER_FIXTURE, 1_000)
            .expect("import");
        let report = engine
            .build_report(
                "proj-report",
                &[("Iterations".into(), "200".into())],
                Some(42),
                Some("2026-12-27T00:00:00Z".into()),
            )
            .expect("report");
        report.validate().expect("valid report");
        let headings: Vec<&str> = report.sections.iter().map(|s| s.heading.as_str()).collect();
        assert!(headings.contains(&"Corpus summary"), "{headings:?}");
        assert!(headings.contains(&"Citation impact"), "{headings:?}");
        assert!(
            headings.contains(&"Appendix: parameters and reproducibility"),
            "{headings:?}"
        );
        // No screening data was stored, so that section must be absent
        // rather than shown empty (§28.2).
        assert!(!headings.contains(&"Screening decisions"));
        let corpus = &report.sections[0];
        assert!(
            corpus
                .rows
                .iter()
                .any(|(k, v)| k == "Papers stored" && v == "2")
        );
        let appendix = report.sections.last().expect("appendix");
        assert!(
            appendix
                .rows
                .contains(&("Random seed".to_string(), "42".to_string()))
        );
        assert!(
            appendix
                .rows
                .contains(&("Iterations".to_string(), "200".to_string()))
        );

        let svg = engine.report_svg(&report).expect("svg");
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("Corpus summary"));

        let token = CancellationToken::new();
        let mut last = 0.0f64;
        let pdf = engine
            .report_pdf(&report, &token, &mut |f| last = f)
            .expect("pdf");
        assert!(pdf.starts_with(b"%PDF-"), "not a PDF");
        assert!(last >= 0.99, "final progress {last}");
        assert_eq!(engine.active_jobs(), 0);

        let cancelled = CancellationToken::new();
        cancelled.cancel();
        let err = engine
            .report_pdf(&report, &cancelled, &mut |_| {})
            .expect_err("cancelled pdf");
        assert!(matches!(err, CoreError::Model(ModelError::Cancelled)));
        assert_eq!(engine.active_jobs(), 0);

        assert!(engine.build_report("nope", &[], None, None).is_err());
    }

    fn live_work(id: &str, title: &str, keywords: &[&str]) -> res_corpus::enrich::OpenAlexWork {
        res_corpus::enrich::OpenAlexWork {
            id: id.to_string(),
            doi: None,
            title: title.to_string(),
            year: Some(2024),
            cited_by_count: 1,
            referenced_works: Vec::new(),
            oa_url: None,
            oa_status: None,
            is_retracted: false,
            keywords: keywords.iter().map(|k| k.to_string()).collect(),
            authors: Vec::new(),
        }
    }

    #[test]
    fn assemble_bubble_clusters_separates_topics_offline() {
        let works = vec![
            live_work("W1", "neural network deep learning", &["neural"]),
            live_work("W2", "deep neural networks training", &["deep"]),
            live_work("W3", "soil carbon climate warming", &["soil"]),
            live_work("W4", "climate soil carbon storage", &["climate"]),
        ];
        let clusters = assemble_bubble_clusters(&works, 2, 7).expect("clusters");
        assert_eq!(clusters.len(), 2);
        assert_eq!(clusters.iter().map(|c| c.docs.len()).sum::<usize>(), 4);
        let all_keywords: Vec<String> = clusters.iter().flat_map(|c| c.keywords.clone()).collect();
        assert!(
            all_keywords
                .iter()
                .any(|k| k.contains("neural") || k.contains("deep"))
        );
        assert!(
            all_keywords
                .iter()
                .any(|k| k.contains("soil") || k.contains("climate"))
        );
        let svg = res_discovery::svg::bubble_map_svg(&clusters, "offline").expect("svg");
        assert!(svg.contains("<circle"));
        assert!(assemble_bubble_clusters(&works, 0, 1).is_err());
        assert!(assemble_bubble_clusters(&[], 1, 1).is_err());
        assert!(assemble_bubble_clusters(&works, 99, 1).is_err());
    }

    #[test]
    fn watch_check_cancelled_records_error_without_network() {
        let mut engine = ResearchEngine::new().expect("engine");
        res_db::papers::ensure_project(&engine.conn, "p", "P", 1).expect("project");
        let watch_id =
            res_db::watch::add_watch(&engine.conn, "p", "paper", "10.1000/abc", "Seed", 1)
                .expect("watch");
        let token = CancellationToken::new();
        token.cancel();
        let err = engine
            .check_watch_updates_live(
                &watch_id,
                &res_corpus::enrich::ProviderConfig::default(),
                &token,
            )
            .expect_err("cancelled before any request");
        assert!(
            matches!(err, CoreError::Model(ModelError::Cancelled)),
            "{err:?}"
        );
        let watch = res_db::watch::get_watch(&engine.conn, &watch_id)
            .expect("query")
            .expect("watch");
        assert!(watch.last_error.is_some(), "failure must be recorded");
    }

    #[test]
    #[ignore = "needs live network access to api.openalex.org (manual CI only)"]
    fn live_topic_bubble_map_against_openalex() {
        let engine = ResearchEngine::new().expect("engine");
        let config = res_corpus::enrich::ProviderConfig::default();
        let svg = engine
            .topic_bubble_map_live(
                "bibliometric analysis",
                30,
                3,
                42,
                &config,
                &CancellationToken::new(),
            )
            .expect("live bubble map");
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("<circle"));
    }

    #[test]
    fn checklist_appraisals_record_casp_and_jbi() {
        let mut engine = ResearchEngine::new().expect("engine");
        res_db::papers::ensure_project(&engine.conn, "p", "P", 1).expect("project");
        res_db::papers::insert_paper(
            &engine.conn,
            &res_db::papers::PaperRow {
                id: "paper1",
                project_id: "p",
                doi: None,
                source_db: "test",
                title: "A paper",
                abstract_text: None,
                authors_json: "[]",
                year: Some(2024),
                venue: None,
                references_json: "[]",
                imported_at_ms: 1,
            },
        )
        .expect("paper");
        assert_eq!(engine.casp_questions().len(), 10);
        assert_eq!(engine.jbi_questions("cohort").expect("jbi").len(), 11);
        assert!(engine.jbi_questions("rct").is_err());

        let casp_answers = [
            "yes", "yes", "no", "yes", "yes", "yes", "yes", "yes", "no", "yes",
        ];
        let casp = engine
            .record_checklist_appraisal("p", "paper1", "casp", &casp_answers, None, "checked")
            .expect("casp");
        assert_eq!(casp.overall_label(), "proceed");
        assert_eq!(casp.yes_count(), 8);

        let jbi_answers = ["yes"; 11];
        let jbi = engine
            .record_checklist_appraisal(
                "p",
                "paper1",
                "jbi_cohort",
                &jbi_answers,
                Some("include"),
                "",
            )
            .expect("jbi");
        assert_eq!(jbi.overall_label(), "include");

        let counts = res_db::papers::appraisal_counts(&engine.conn, "p").expect("counts");
        assert!(counts.contains(&("casp".to_string(), 1)));
        assert!(counts.contains(&("jbi".to_string(), 1)));

        // Wrong count and off-scale answers are rejected before persistence.
        let short = ["yes"; 9];
        assert!(
            engine
                .record_checklist_appraisal("p", "paper1", "casp", &short, None, "")
                .is_err()
        );
        let mut off_scale = casp_answers;
        off_scale[0] = "not_applicable";
        assert!(
            engine
                .record_checklist_appraisal("p", "paper1", "casp", &off_scale, None, "")
                .is_err()
        );

        let svg = engine.checklist_summary_svg(&[casp]).expect("summary");
        assert!(svg.contains("<rect"));
    }

    #[test]
    fn backup_verify_restore_and_neutral_export() {
        let mut engine = ResearchEngine::new().expect("engine");
        res_db::papers::ensure_project(&engine.conn, "p", "P", 1).expect("project");
        res_db::papers::insert_paper(
            &engine.conn,
            &res_db::papers::PaperRow {
                id: "paper1",
                project_id: "p",
                doi: Some("10.1000/xyz"),
                source_db: "test",
                title: "Backup me",
                abstract_text: None,
                authors_json: "[]",
                year: Some(2023),
                venue: None,
                references_json: "[]",
                imported_at_ms: 1,
            },
        )
        .expect("paper");

        let path = std::env::temp_dir().join(format!(
            "vos-research-engine-backup-{}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let info = engine.backup_database(&path).expect("backup");
        assert!(info.integrity_ok);
        assert_eq!(info.schema_version, res_db::CURRENT_SCHEMA_VERSION);
        assert_eq!(
            ResearchEngine::verify_backup_file(&path).expect("verify"),
            info
        );

        engine
            .conn
            .execute("DELETE FROM res_papers WHERE id = 'paper1'", [])
            .expect("wipe");
        assert_eq!(engine.paper_count("p").expect("count"), 0);
        let report = engine.restore_database(&path).expect("restore");
        assert!(report.integrity_ok);
        assert_eq!(engine.paper_count("p").expect("count"), 1);

        let json = engine.export_project_neutral("p").expect("export");
        assert!(json.contains("\"Backup me\""));
        assert!(json.contains("\"res_papers\""));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn project_package_contains_expected_files_and_balanced_prisma() {
        let mut engine = ResearchEngine::new().expect("engine");
        res_db::papers::ensure_project(&engine.conn, "p", "P", 1).expect("project");
        for (id, source) in [("a", "scopus"), ("b", "scopus"), ("c", "wos")] {
            res_db::papers::insert_paper(
                &engine.conn,
                &res_db::papers::PaperRow {
                    id,
                    project_id: "p",
                    doi: None,
                    source_db: source,
                    title: id,
                    abstract_text: None,
                    authors_json: "[]",
                    year: None,
                    venue: None,
                    references_json: "[]",
                    imported_at_ms: 1,
                },
            )
            .expect("paper");
        }
        engine
            .conn
            .execute(
                "UPDATE res_papers SET is_duplicate_of = 'a' WHERE id = 'b'",
                [],
            )
            .expect("flag duplicate");
        engine
            .conn
            .execute(
                "INSERT INTO screening_decisions (project_id, paper_id, reviewer_id, stage, decision, reason_code, decided_at_ms) VALUES \
                 ('p', 'a', 'primary', 'title_abstract', 'include', NULL, 1), \
                 ('p', 'a', 'primary', 'full_text', 'exclude', 'wrong_outcome', 2), \
                 ('p', 'c', 'primary', 'title_abstract', 'exclude', NULL, 1)",
                [],
            )
            .expect("decisions");
        engine
            .conn
            .execute(
                "INSERT INTO extraction_schema (id, project_id, field_key, label, field_type, sort_order) VALUES \
                 ('f1', 'p', 'outcome', 'Outcome', 'text', 1), \
                 ('f2', 'p', 'n', 'Sample size', 'number', 2)",
                [],
            )
            .expect("schema");
        engine
            .conn
            .execute(
                r#"INSERT INTO extraction_values (project_id, paper_id, field_key, value_json, updated_at_ms) VALUES
                 ('p', 'a', 'outcome', '"recovered"', 1),
                 ('p', 'a', 'n', '42', 1),
                 ('p', 'c', 'n', '7', 1)"#,
                [],
            )
            .expect("values");

        let token = CancellationToken::new();
        let mut progress: Vec<f64> = Vec::new();
        let bytes = engine
            .build_project_package("p", Some(7), &token, &mut |f| progress.push(f))
            .expect("package");
        assert!(!progress.is_empty());

        let files = res_slr::package::read_package(&bytes).expect("readable package");
        let mut names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
        names.sort_unstable();
        let mut expected: Vec<&str> = res_slr::package::EXPECTED_FILES.to_vec();
        expected.sort_unstable();
        assert_eq!(names, expected);

        let payload = |name: &str| -> String {
            let (_, data) = files
                .iter()
                .find(|(entry, _)| entry == name)
                .expect("package file");
            String::from_utf8(data.clone()).expect("utf-8 payload")
        };
        let prisma: serde_json::Value =
            serde_json::from_str(&payload("prisma_summary.json")).expect("prisma json");
        let flow = &prisma["flow"];
        assert_eq!(flow["identified_total"], 3);
        assert_eq!(flow["duplicates_removed"], 1);
        assert_eq!(flow["excluded_ta"], 1);
        assert_eq!(flow["sought_ft"], 1);
        assert_eq!(flow["included_final"], 0);
        assert_eq!(flow["draft_incomplete"], false);
        assert_eq!(flow["excluded_ft_reasons"][0][0], "wrong_outcome");
        assert_eq!(flow["excluded_ft_reasons"][0][1], 1);

        let csv = payload("extraction_matrix.csv");
        assert!(csv.starts_with("paper_id,Outcome,Sample size"), "{csv}");
        assert!(csv.contains("a,recovered,42"), "{csv}");
        assert!(csv.contains("c,,7"), "{csv}");

        let params: serde_json::Value =
            serde_json::from_str(&payload("analysis_params_and_seeds.json")).expect("params json");
        assert_eq!(params["seed"], 7);
        assert_eq!(params["project_id"], "p");

        assert!(payload("dedup_log.json").contains("\"b\""));
        assert!(payload("screening_decisions.json").contains("wrong_outcome"));

        let token = CancellationToken::new();
        assert!(
            engine
                .build_project_package("missing", None, &token, &mut |_| {})
                .is_err()
        );
    }

    #[test]
    fn cancelled_package_build_fails_and_preserves_committed_data() {
        // §31.3/§31.4: cancellation must never report fake success, and a
        // cancelled job must not change already-committed data.
        let mut engine = ResearchEngine::new().expect("engine");
        res_db::papers::ensure_project(&engine.conn, "p", "P", 1).expect("project");
        res_db::papers::insert_paper(
            &engine.conn,
            &res_db::papers::PaperRow {
                id: "a",
                project_id: "p",
                doi: None,
                source_db: "scopus",
                title: "Alpha",
                abstract_text: None,
                authors_json: "[]",
                year: Some(2021),
                venue: None,
                references_json: "[]",
                imported_at_ms: 1,
            },
        )
        .expect("paper");
        engine
            .conn
            .execute(
                "INSERT INTO screening_decisions (project_id, paper_id, reviewer_id, stage, decision, reason_code, decided_at_ms) \
                 VALUES ('p', 'a', 'primary', 'title_abstract', 'include', NULL, 1)",
                [],
            )
            .expect("decision");
        let papers_before = res_db::papers::corpus_stats(&engine.conn, "p")
            .expect("stats before")
            .papers;
        let screening_before =
            res_db::papers::screening_counts(&engine.conn, "p").expect("screening before");

        let token = CancellationToken::new();
        token.cancel();
        let outcome = engine.build_project_package("p", None, &token, &mut |_| {});
        assert!(
            outcome.is_err(),
            "pre-cancelled package build must not succeed"
        );
        if let Err(CoreError::Model(ModelError::Cancelled)) = &outcome {
            // exact cancellation propagation
        } else {
            panic!("expected Cancelled, got {outcome:?}");
        }
        assert_eq!(
            res_db::papers::corpus_stats(&engine.conn, "p")
                .expect("stats after")
                .papers,
            papers_before
        );
        assert_eq!(
            res_db::papers::screening_counts(&engine.conn, "p").expect("screening after"),
            screening_before
        );
    }

    #[test]
    fn backup_restore_roundtrip_preserves_project_rows() {
        // §31.4 export-import equivalence through the §20.4 backup path.
        let engine = ResearchEngine::new().expect("engine");
        res_db::papers::ensure_project(&engine.conn, "p", "P", 1).expect("project");
        for (id, source) in [("a", "scopus"), ("b", "wos")] {
            res_db::papers::insert_paper(
                &engine.conn,
                &res_db::papers::PaperRow {
                    id,
                    project_id: "p",
                    doi: None,
                    source_db: source,
                    title: id,
                    abstract_text: None,
                    authors_json: "[]",
                    year: None,
                    venue: None,
                    references_json: "[]",
                    imported_at_ms: 1,
                },
            )
            .expect("paper");
        }
        engine
            .conn
            .execute(
                "INSERT INTO screening_decisions (project_id, paper_id, reviewer_id, stage, decision, reason_code, decided_at_ms) \
                 VALUES ('p', 'a', 'primary', 'title_abstract', 'include', NULL, 1), \
                        ('p', 'b', 'primary', 'full_text', 'exclude', 'wrong_outcome', 2)",
                [],
            )
            .expect("decisions");
        let screening_before =
            res_db::papers::screening_counts(&engine.conn, "p").expect("screening before");
        let sources_before =
            res_db::papers::source_counts(&engine.conn, "p").expect("sources before");

        let path = std::env::temp_dir().join(format!(
            "vos-rs-test-backup-{}-{}.db",
            std::process::id(),
            now_ms()
        ));
        let _ = std::fs::remove_file(&path);
        let info = engine.backup_database(&path).expect("backup");
        assert!(info.integrity_ok);
        let mut restored = ResearchEngine::new().expect("fresh engine");
        let report = restored.restore_database(&path).expect("restore");
        assert!(report.integrity_ok);
        assert_eq!(
            res_db::papers::screening_counts(&restored.conn, "p").expect("screening after"),
            screening_before
        );
        assert_eq!(
            res_db::papers::source_counts(&restored.conn, "p").expect("sources after"),
            sources_before
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn package_rebuild_readback_contents_are_stable() {
        // §31.4: rebuilding the same project package yields the same
        // payload contents (timestamps inside two JSON documents aside).
        let mut engine = ResearchEngine::new().expect("engine");
        res_db::papers::ensure_project(&engine.conn, "p", "P", 1).expect("project");
        res_db::papers::insert_paper(
            &engine.conn,
            &res_db::papers::PaperRow {
                id: "a",
                project_id: "p",
                doi: None,
                source_db: "scopus",
                title: "Alpha",
                abstract_text: None,
                authors_json: "[]",
                year: Some(2021),
                venue: None,
                references_json: "[]",
                imported_at_ms: 1,
            },
        )
        .expect("paper");
        let token = CancellationToken::new();
        let strip_times = |mut value: serde_json::Value| -> serde_json::Value {
            if let Some(obj) = value.as_object_mut() {
                obj.remove("generated_at_ms_utc");
                obj.remove("created_at_ms_utc");
            }
            value
        };
        let read_normalised = |bytes: &[u8]| -> Vec<(String, serde_json::Value)> {
            res_slr::package::read_package(bytes)
                .expect("read package")
                .into_iter()
                .map(|(name, data)| {
                    let value = if name.ends_with(".json") {
                        strip_times(
                            serde_json::from_slice(&data).unwrap_or(serde_json::Value::Null),
                        )
                    } else {
                        serde_json::Value::String(String::from_utf8_lossy(&data).into_owned())
                    };
                    (name, value)
                })
                .collect()
        };
        let first = engine
            .build_project_package("p", Some(7), &token, &mut |_| {})
            .expect("first package");
        let second = engine
            .build_project_package("p", Some(7), &token, &mut |_| {})
            .expect("second package");
        assert_eq!(read_normalised(&first), read_normalised(&second));
    }

    #[test]
    fn identical_titles_match_regardless_of_authors() {
        // \u{a7}36.1 case 8: dedup by title does not consult authors, so two
        // papers with the same title by different authors still match fully
        // (case and punctuation differences are normalised away).
        assert_eq!(
            title_similarity(
                "Deep Learning for Bibliometric Mapping",
                "deep learning for bibliometric-mapping!"
            ),
            1.0
        );
        assert_eq!(title_similarity("", ""), 1.0);
        assert!(title_similarity("alpha beta", "gamma delta") < 0.5);
    }

    #[test]
    fn export_xlsx_workbook_assembles_all_sheets() {
        let engine = ResearchEngine::new().expect("engine");
        res_db::papers::ensure_project(&engine.conn, "wb", "Workbook Project", 1).expect("project");
        let insert = |id: &str, title: &str, doi: Option<&str>, authors_json: &str| {
            res_db::papers::insert_paper(
                &engine.conn,
                &res_db::papers::PaperRow {
                    id,
                    project_id: "wb",
                    doi,
                    source_db: "test",
                    title,
                    abstract_text: None,
                    authors_json,
                    year: Some(2024),
                    venue: Some("Journal of Tests"),
                    references_json: "[]",
                    imported_at_ms: 1,
                },
            )
            .expect("insert paper");
        };
        insert(
            "p1",
            "Alpha study",
            Some("10.1/alpha"),
            "[{\"name\":\"Doe, Jane\",\"country_iso\":\"ID\"},             {\"name\":\"Smith, John\",\"country_iso\":\"US\"}]",
        );
        insert(
            "p2",
            "Alpha study duplicate",
            Some("10.1/alpha"),
            "[{\"name\":\"Doe, Jane\",\"country_iso\":\"ID\"}]",
        );
        insert(
            "p3",
            "Gamma excluded",
            None,
            "[{\"name\":\"Lee, Kai\",\"country_iso\":\"ID\"}]",
        );
        for sql in [
            "UPDATE res_papers SET cited_by_count = 17 WHERE id = 'p1'",
            "UPDATE res_papers SET cited_by_count = 12 WHERE id = 'p2'",
            "UPDATE res_papers SET is_duplicate_of = 'p1' WHERE id = 'p2'",
            "INSERT INTO screening_decisions (project_id, paper_id, reviewer_id, \
             stage, decision, reason_code, decided_at_ms) \
             VALUES ('wb', 'p1', 'primary', 'title_abstract', 'include', NULL, 1)",
            "INSERT INTO screening_decisions (project_id, paper_id, reviewer_id, \
             stage, decision, reason_code, decided_at_ms) \
             VALUES ('wb', 'p1', 'primary', 'full_text', 'include', NULL, 2)",
            "INSERT INTO screening_decisions (project_id, paper_id, reviewer_id, \
             stage, decision, reason_code, decided_at_ms) \
             VALUES ('wb', 'p3', 'primary', 'title_abstract', 'exclude', 'off-topic', 1)",
        ] {
            engine.conn.execute(sql, []).expect("seed sql");
        }

        let warnings = vec!["synthetic warning".to_string()];
        let data = assemble_workbook_data(&engine.conn, "wb", Some(7), "2026-12-28", &warnings)
            .expect("assemble workbook");
        // Papers sheet keeps every record, duplicates included, title order.
        assert_eq!(data.papers.len(), 3);
        assert_eq!(data.papers[0].screening_ta, "include");
        assert_eq!(data.papers[0].screening_ft, "include");
        assert_eq!(data.papers[2].reason, "off-topic");
        // Dedup audit: same DOI as the canonical row.
        assert_eq!(data.dedup.len(), 1);
        assert_eq!(data.dedup[0].merged_id, "p2");
        assert_eq!(data.dedup[0].kept_id, "p1");
        assert_eq!(data.dedup[0].reason, "DOI");
        assert!((data.dedup[0].similarity - 1.0).abs() < 1e-12);
        // Authors exclude the merged duplicate (Doe: p1 only, h = 1).
        let doe = data
            .authors
            .iter()
            .find(|a| a.author == "Doe, Jane")
            .expect("Doe row");
        assert_eq!(doe.documents, 1);
        assert_eq!(doe.citations, 17);
        assert_eq!(doe.h, 1);
        // Countries: ID = p1 (MCP with US) + p3 (SCP) -> pct_mcp 0.5.
        let id_row = data
            .countries
            .iter()
            .find(|c| c.country_iso == "ID")
            .expect("ID row");
        assert_eq!((id_row.scp, id_row.mcp), (1, 1));
        assert!((id_row.pct_mcp - 0.5).abs() < 1e-12);
        // Sources + PRISMA flow.
        assert_eq!(data.sources.len(), 1);
        assert_eq!(data.sources[0].documents, 2);
        assert_eq!(data.sources[0].bradford_zone, 1);
        assert_eq!(
            data.prisma_stages.last(),
            Some(&("Studies included".to_string(), 1))
        );
        assert_eq!(data.summary.seed, Some(7));
        assert_eq!(data.summary.doctor_warnings, warnings);

        // End-to-end file write + Table 1 facades.
        let out_path = std::env::temp_dir().join("res_core_xlsx_facade_test.xlsx");
        engine
            .export_xlsx_workbook("wb", &out_path, Some(7), "2026-12-28", &warnings)
            .expect("write workbook");
        let len = std::fs::metadata(&out_path).expect("workbook file").len();
        assert!(len > 2000, "workbook too small: {len}");
        let _ = std::fs::remove_file(&out_path);
        let html = engine.export_table1_html("wb").expect("table1 html");
        assert!(html.contains("Doe, Jane 2024"), "html={html}");
        let tsv = engine.export_table1_tsv("wb").expect("table1 tsv");
        assert!(tsv.contains("Doe, Jane 2024\t2024\tID"), "tsv={tsv}");
    }

    #[test]
    fn import_dataset_facade_detects_csv() {
        let engine = ResearchEngine::new().expect("engine");
        let json = engine
            .import_dataset(b"id,name\n1,alpha\n", None, None)
            .expect("import");
        assert!(json.contains("\"source_format\":\"csv\""), "got: {json}");
        assert!(json.contains("\"type\":\"integer\""), "got: {json}");
    }

    #[test]
    fn render_chart_facade_scatter_svg() {
        let engine = ResearchEngine::new().expect("engine");
        let svg = engine
            .render_chart_svg(
                b"x,y\n1,2\n2,4\n3,6\n",
                None,
                None,
                r#"{"schema_version":1,"chart_kind":"scatter","mapping":{"x":"x","y":"y"}}"#,
            )
            .expect("render");
        assert!(svg.contains("<circle"), "expected scatter points");
        assert!(svg.contains("<svg"), "expected svg document");
    }

    #[test]
    fn meta_leave_one_out_facade_pools_each_omission() {
        let mut engine = ResearchEngine::new().expect("engine");
        let labels: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        let effects = [(0.2, 0.04), (0.5, 0.09), (0.1, 0.05), (0.4, 0.06)];
        let token = CancellationToken::new();
        let mut progress: Vec<f64> = Vec::new();
        let out = engine
            .meta_leave_one_out(&labels, &effects, &token, &mut |f| progress.push(f))
            .expect("leave-one-out");
        assert_eq!(out.len(), 4);
        assert_eq!(
            out.iter()
                .map(|row| row.omitted.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c", "d"]
        );
        assert!(out.iter().all(|row| {
            row.estimate.is_finite() && row.ci_low <= row.estimate && row.estimate <= row.ci_high
        }));
        assert!(!progress.is_empty());
        // Fewer than three studies, and length mismatches, are rejected.
        assert!(
            engine
                .meta_leave_one_out(&labels[..2], &effects[..2], &token, &mut |_| {})
                .is_err()
        );
        assert!(
            engine
                .meta_leave_one_out(&labels, &effects[..3], &token, &mut |_| {})
                .is_err()
        );
        // A pre-cancelled token surfaces as Cancelled, not fake success.
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        let outcome = engine.meta_leave_one_out(&labels, &effects, &cancelled, &mut |_| {});
        assert!(matches!(
            outcome,
            Err(CoreError::Model(ModelError::Cancelled))
        ));
    }
}
