//! Cancellation token, progress events, and job lifecycle (master §19).

use crate::error::{ModelError, Result};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Cooperative cancellation token shared between a job producer and the UI.
///
/// Cheap to clone (an `Arc`), idempotent to cancel, and safe to cancel after
/// the job has finished. Heavy operations must call [`check`](Self::check)
/// at documented work boundaries.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    flag: Arc<AtomicBool>,
}

impl CancellationToken {
    /// Create a fresh, not-cancelled token.
    pub fn new() -> Self {
        Self::default()
    }

    /// Request cancellation. Safe to call repeatedly and from any thread.
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    /// Whether cancellation has been requested.
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    /// Return `Err(ModelError::Cancelled)` when cancellation was requested.
    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            Err(ModelError::Cancelled)
        } else {
            Ok(())
        }
    }
}

/// Terminal lifecycle states of a job (master §19.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobState {
    Created,
    Queued,
    Running,
    Cancelling,
    Cancelled,
    Completed,
    Failed,
}

/// Progress report emitted by heavy jobs.
///
/// `fraction` is clamped into `0.0..=1.0`; it is monotonically
/// non-decreasing within one stage (a new stage may restart it).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressEvent {
    pub job_id: String,
    pub stage: String,
    pub fraction: f64,
    pub message: String,
    pub processed: Option<u64>,
    pub total: Option<u64>,
    pub sequence: u64,
}

impl ProgressEvent {
    /// Construct an event, clamping `fraction` into the valid range.
    pub fn new(
        job_id: impl Into<String>,
        stage: impl Into<String>,
        fraction: f64,
        message: impl Into<String>,
    ) -> Self {
        let fraction = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            job_id: job_id.into(),
            stage: stage.into(),
            fraction,
            message: message.into(),
            processed: None,
            total: None,
            sequence: 0,
        }
    }

    /// Attach processed/total counters.
    pub fn with_counts(mut self, processed: u64, total: u64) -> Self {
        self.processed = Some(processed);
        self.total = Some(total);
        self
    }

    /// Attach a per-job sequence number.
    pub fn with_sequence(mut self, sequence: u64) -> Self {
        self.sequence = sequence;
        self
    }
}

/// Callback receiving progress events. Implementations must be fast and
/// non-blocking; failures inside a callback never fail the job.
pub type ProgressCallback = Arc<dyn Fn(ProgressEvent) + Send + Sync>;

/// Emit an event if a callback is present.
pub fn emit_progress(callback: &Option<ProgressCallback>, event: ProgressEvent) {
    if let Some(cb) = callback {
        cb(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn token_cancel_idempotent() {
        let token = CancellationToken::new();
        assert!(token.check().is_ok());
        token.cancel();
        token.cancel();
        assert!(token.is_cancelled());
        assert_eq!(token.check(), Err(ModelError::Cancelled));
    }

    #[test]
    fn token_clone_shares_state() {
        let token = CancellationToken::new();
        let clone = token.clone();
        clone.cancel();
        assert!(token.is_cancelled());
    }

    #[test]
    fn progress_fraction_clamped() {
        let e = ProgressEvent::new("j", "s", 1.5, "m");
        assert_eq!(e.fraction, 1.0);
        let e = ProgressEvent::new("j", "s", f64::NAN, "m");
        assert_eq!(e.fraction, 0.0);
    }

    #[test]
    fn emit_progress_calls_back() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let cb: Option<ProgressCallback> = Some(Arc::new(move |e| {
            sink.lock()
                .map(|mut v| v.push(e))
                .unwrap_or_default();
        }));
        emit_progress(&cb, ProgressEvent::new("j1", "import", 0.5, "half"));
        let guardless = seen.lock().unwrap_or_else(|p| p.into_inner());
        assert_eq!(guardless.len(), 1);
        assert_eq!(guardless[0].job_id, "j1");
    }
}
