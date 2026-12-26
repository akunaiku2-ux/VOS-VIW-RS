//! `res-core` — in-process `ResearchEngine` facade for AGENT-RESEARCH.
//!
//! Consumed directly by `windows/` (AGENT-UI) through a path dependency.
//! [`ResearchEngine::self_check`] runs fast, offline invariants: SQLite version
//! gate, seeded RNG reproducibility, SVG smoke render and cancellation semantics.

pub mod jobs;

pub use jobs::{JobId, JobRegistry, ProgressThrottle};

use res_db::SqliteConnection;
use res_model::{CONTRACT_VERSION, CancellationToken, ModelError, SeededRng};
use serde::Serialize;
use thiserror::Error;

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
    /// Open an engine backed by an in-memory database (persistent storage: M1).
    pub fn new() -> Result<Self, CoreError> {
        let conn = res_db::open_in_memory()?;
        Ok(Self {
            conn,
            cancel: CancellationToken::new(),
            jobs: JobRegistry::new(),
        })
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

    /// Run the offline self-check suite in a fixed order.
    pub fn self_check(&self) -> SelfCheckReport {
        let mut items = Vec::with_capacity(8);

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

        items.push(SelfCheckItem {
            name: "contract_version".into(),
            ok: CONTRACT_VERSION == "0.1.0",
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
        assert_eq!(report.items.len(), 8);
    }

    #[test]
    fn facade_reports_versions() {
        let engine = ResearchEngine::new().expect("engine");
        assert_eq!(engine.version(), version());
        assert_eq!(engine.contract_version(), "0.1.0");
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
    fn root_token_is_shared_with_clones() {
        let engine = ResearchEngine::new().expect("engine");
        let token = engine.cancellation_token();
        token.cancel();
        assert!(engine.cancellation_token().is_cancelled());
    }
}
