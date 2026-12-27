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
}

/// Map a visualisation error onto the shared model error so that jobs keep
/// one error type: cancellation stays `Cancelled`, everything else is input.
fn viz_to_model(err: res_viz_adv::VizError) -> ModelError {
    match err {
        res_viz_adv::VizError::Model(m) => m,
        other => ModelError::InvalidInput(other.to_string()),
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
                if *c >= (i as i64) + 1 {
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
            ok: CONTRACT_VERSION == "0.2.0",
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
        assert_eq!(engine.contract_version(), "0.2.0");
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
}
