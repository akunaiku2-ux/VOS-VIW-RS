//! `res-model` — neutral academic DTOs and shared runtime primitives for AGENT-RESEARCH.
//!
//! * Neutral DTOs carry no dependency on `rust/**` crates (ADR-0200, RES-HC-03).
//! * [`CancellationToken`] and [`clamp_progress`] implement RES-HC-10.
//! * [`SeededRng`] is an explicit-seed generator (RES-HC-08): the same seed
//!   always yields the same sequence on every platform.

pub mod core_adapter;

/// Re-exported so sibling crates can parse embedded JSON assets without a
/// second dependency edge (keeps `Cargo.lock` unchanged).
pub use serde_json;

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;

/// Version of the `docs/contracts/research-*.md` data contract.
pub const CONTRACT_VERSION: &str = "1.1.0";

/// Errors shared by every research crate. Messages never contain secrets.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ModelError {
    /// The job observed a cancellation request at a checkpoint.
    #[error("operation cancelled")]
    Cancelled,
    /// Input failed validation; the message names the offending field.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// A downstream provider or transport operation exceeded its time
    /// budget (Bagian 27). Distinct from `InvalidInput`: the caller's
    /// request was well-formed, so retry/backoff policy — not validation —
    /// is the right response. Produced only from deadline expiries at the
    /// transport layer, never from validation.
    #[error("timeout: {0}")]
    Timeout(String),
}

/// Result alias used by `res-model`.
pub type ModelResult<T> = Result<T, ModelError>;

/// Cooperative cancellation handle, cheap to clone and shared across threads.
#[derive(Clone, Debug, Default)]
pub struct CancellationToken {
    flag: Arc<AtomicBool>,
}

impl CancellationToken {
    /// Create a token that is not yet cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Request cancellation. Idempotent.
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    /// Whether cancellation has been requested.
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    /// Checkpoint helper: returns `Err(Cancelled)` once cancelled.
    pub fn checkpoint(&self) -> ModelResult<()> {
        if self.is_cancelled() {
            Err(ModelError::Cancelled)
        } else {
            Ok(())
        }
    }
}

/// Clamp a progress fraction into `0.0..=1.0`; NaN maps to `0.0` (RES-HC-10).
pub fn clamp_progress(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// SplitMix64 generator with an explicit seed (RES-HC-08).
#[derive(Clone, Debug)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    /// Create a generator from an explicit `seed`.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Next 64-bit value.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform `f64` in `[0, 1)` with 53 bits of precision.
    pub fn next_unit_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }
}

/// Neutral bibliographic record exchanged between modules and adapters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResearchPaper {
    /// Stable local identifier (non-empty).
    pub id: String,
    /// Title as provided by the source.
    pub title: String,
    /// Publication year; must be within 1000..=3000 when present.
    pub year: Option<i32>,
    /// DOI in lowercase form without resolver prefix, when known.
    pub doi: Option<String>,
    /// Author display names in source order.
    pub authors: Vec<String>,
    /// Source (journal, conference, repository) name.
    pub source: Option<String>,
    /// Abstract text, serialized as `abstract` for interchange.
    #[serde(rename = "abstract", default, skip_serializing_if = "Option::is_none")]
    pub abstract_text: Option<String>,
    /// Local ids of cited papers (directed edge source → target).
    pub references: Vec<String>,
}

impl ResearchPaper {
    /// Validate invariants that every consumer relies on.
    pub fn validate(&self) -> ModelResult<()> {
        if self.id.trim().is_empty() {
            return Err(ModelError::InvalidInput(
                "paper.id must not be empty".into(),
            ));
        }
        if let Some(year) = self.year
            && !(1000..=3000).contains(&year)
        {
            return Err(ModelError::InvalidInput(format!(
                "paper.year {year} outside 1000..=3000"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_same_seed_same_sequence() {
        let mut a = SeededRng::new(42);
        let mut b = SeededRng::new(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn rng_unit_interval() {
        let mut rng = SeededRng::new(7);
        for _ in 0..10_000 {
            let v = rng.next_unit_f64();
            assert!((0.0..1.0).contains(&v));
        }
    }

    #[test]
    fn cancellation_is_observed_by_checkpoint() {
        let token = CancellationToken::new();
        assert!(token.checkpoint().is_ok());
        let clone = token.clone();
        clone.cancel();
        assert_eq!(token.checkpoint(), Err(ModelError::Cancelled));
    }

    #[test]
    fn progress_is_clamped() {
        assert_eq!(clamp_progress(-0.5), 0.0);
        assert_eq!(clamp_progress(1.5), 1.0);
        assert_eq!(clamp_progress(f64::NAN), 0.0);
        assert_eq!(clamp_progress(0.25), 0.25);
    }

    #[test]
    fn paper_validation_rejects_bad_year_and_empty_id() {
        let mut paper = ResearchPaper {
            id: "p1".into(),
            title: "t".into(),
            year: Some(2024),
            doi: None,
            authors: vec![],
            source: None,
            abstract_text: None,
            references: vec![],
        };
        assert!(paper.validate().is_ok());
        paper.year = Some(9999);
        assert!(paper.validate().is_err());
        paper.year = None;
        paper.id = "  ".into();
        assert!(paper.validate().is_err());
    }

    #[test]
    fn paper_serializes_abstract_key() {
        let paper = ResearchPaper {
            id: "p2".into(),
            title: "t".into(),
            year: None,
            doi: None,
            authors: vec!["A".into()],
            source: None,
            abstract_text: Some("x".into()),
            references: vec![],
        };
        let json = serde_json::to_string(&paper).expect("serialize");
        assert!(json.contains("\"abstract\":\"x\""));
    }
}
