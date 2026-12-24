//! `res-slr` — Tier 2 systematic literature review (T2-01 .. T2-10).
//!
//! M2 status (see `docs/research-audit.md` §4): T2-01..T2-08 are implemented
//! with unit tests. T2-06 renders SVG only (PDF/PNG arrive with
//! `svg2pdf`/`resvg`). T2-09 (risk-of-bias plots) and T2-10 (ZIP package)
//! are not started.

pub mod active;
pub mod appraisal;
pub mod boolean;
pub mod extraction;
pub mod highlight;
pub mod kappa;
pub mod package;
pub mod prisma;
pub mod screening;
pub mod text;

use res_model::SeededRng;
use thiserror::Error;

/// Feature identifiers owned by this crate.
pub const MODULE_IDS: [&str; 10] = [
    "T2-01", "T2-02", "T2-03", "T2-04", "T2-05", "T2-06", "T2-07", "T2-08", "T2-09", "T2-10",
];

/// Errors for Tier 2 operations.
#[derive(Debug, Error)]
pub enum SlrError {
    /// Input violates a documented precondition.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// A PRISMA 2020 balance equation (RES-HC-09) does not hold.
    #[error("PRISMA balance violated: {0}")]
    PrismaBalance(String),
    /// Boolean query syntax error at a character position.
    #[error("boolean syntax error at position {position}: {message}")]
    BooleanSyntax {
        /// Zero-based character index of the offending token.
        position: usize,
        /// Human-readable diagnostic.
        message: String,
    },
    /// Database error.
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// Regular-expression compile error (highlight rules).
    #[error("regex error: {0}")]
    Regex(#[from] regex::Error),
    /// SVG construction error.
    #[error(transparent)]
    Svg(#[from] res_svg::SvgError),
    /// Database-layer error (open, pragmas, migrations).
    #[error(transparent)]
    Db(#[from] res_db::DbError),
    /// I/O error while reading or writing a package.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// ZIP container error.
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    /// Shared model error (cancellation, progress).
    #[error(transparent)]
    Model(#[from] res_model::ModelError),
}

/// Result alias for this crate.
pub type SlrResult<T> = Result<T, SlrError>;

/// Shorthand for an [`SlrError::InvalidInput`].
pub(crate) fn invalid<T>(message: impl Into<String>) -> SlrResult<T> {
    Err(SlrError::InvalidInput(message.into()))
}

/// Seeded Fisher–Yates shuffle (deterministic for a given RNG state).
pub(crate) fn shuffle<T>(items: &mut [T], rng: &mut SeededRng) {
    for i in (1..items.len()).rev() {
        let j = (rng.next_u64() % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}
