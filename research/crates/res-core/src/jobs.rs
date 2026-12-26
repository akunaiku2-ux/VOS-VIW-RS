//! Job registry and progress throttling for the `ResearchEngine` facade
//! (spec §12 and §19.4–19.5).
//!
//! * [`JobRegistry`] gives every long-running job its own [`CancellationToken`].
//!   Cancelling is cooperative and idempotent; finished jobs are removed.
//! * [`ProgressThrottle`] limits progress events to one per interval. The
//!   interval is clamped to the 150–250 ms band from the specification. Time is
//!   passed in as milliseconds so the logic stays deterministic and testable.

use res_model::CancellationToken;
use std::collections::BTreeMap;

/// Lower bound of the progress-event interval, in milliseconds.
pub const PROGRESS_MIN_MS: u64 = 150;
/// Upper bound of the progress-event interval, in milliseconds.
pub const PROGRESS_MAX_MS: u64 = 250;

/// Identifier of a job started through [`JobRegistry::start`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobId(pub u64);

/// Per-job state kept by the registry.
#[derive(Debug)]
struct JobEntry {
    token: CancellationToken,
    progress: f64,
    throttle: ProgressThrottle,
}

/// Registry of active jobs, each with its own cancellation token and last
/// reported progress.
#[derive(Debug, Default)]
pub struct JobRegistry {
    next: u64,
    jobs: BTreeMap<JobId, JobEntry>,
}

impl JobRegistry {
    /// Empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a new job with a fresh token and return its id and token.
    pub fn start(&mut self) -> (JobId, CancellationToken) {
        let token = CancellationToken::new();
        let id = self.start_with(token.clone());
        (id, token)
    }

    /// Register a job that uses a token owned by the caller. Cancelling the
    /// job through the registry or through any clone of `token` has the same
    /// effect.
    pub fn start_with(&mut self, token: CancellationToken) -> JobId {
        self.next += 1;
        let id = JobId(self.next);
        self.jobs.insert(
            id,
            JobEntry {
                token,
                progress: 0.0,
                throttle: ProgressThrottle::new(PROGRESS_MAX_MS),
            },
        );
        id
    }

    /// Request cancellation of an active job. Idempotent: repeated calls keep
    /// returning `true` while the job is registered. Returns `false` for an
    /// unknown or already finished job.
    pub fn cancel(&self, id: JobId) -> bool {
        match self.jobs.get(&id) {
            Some(entry) => {
                entry.token.cancel();
                true
            }
            None => false,
        }
    }

    /// Record a progress fraction (clamped to `0.0..=1.0`) at `now_ms`.
    /// The latest value is always stored; the return value tells the caller
    /// whether an event should be emitted under the throttle. `final_event`
    /// bypasses the throttle. Unknown jobs return `false`.
    pub fn record_progress(
        &mut self,
        id: JobId,
        fraction: f64,
        now_ms: u64,
        final_event: bool,
    ) -> bool {
        match self.jobs.get_mut(&id) {
            Some(entry) => {
                entry.progress = res_model::clamp_progress(fraction);
                entry.throttle.admit(now_ms, final_event)
            }
            None => false,
        }
    }

    /// Last recorded progress of a registered job.
    pub fn progress(&self, id: JobId) -> Option<f64> {
        self.jobs.get(&id).map(|entry| entry.progress)
    }

    /// Remove a job after it has completed, failed or been cancelled.
    /// Returns `true` when the job was registered.
    pub fn finish(&mut self, id: JobId) -> bool {
        self.jobs.remove(&id).is_some()
    }

    /// Number of registered (not yet finished) jobs.
    pub fn active(&self) -> usize {
        self.jobs.len()
    }
}

/// Emits at most one progress event per interval.
#[derive(Debug, Clone)]
pub struct ProgressThrottle {
    interval_ms: u64,
    last_ms: Option<u64>,
}

impl ProgressThrottle {
    /// Throttle with `interval_ms` clamped to the 150–250 ms band.
    pub fn new(interval_ms: u64) -> Self {
        Self {
            interval_ms: interval_ms.clamp(PROGRESS_MIN_MS, PROGRESS_MAX_MS),
            last_ms: None,
        }
    }

    /// Effective interval in milliseconds.
    pub fn interval_ms(&self) -> u64 {
        self.interval_ms
    }

    /// Decide whether an event at `now_ms` is emitted. The first event always
    /// passes, and `final_event` bypasses the throttle so the last update is
    /// never lost.
    pub fn admit(&mut self, now_ms: u64, final_event: bool) -> bool {
        let due = match self.last_ms {
            None => true,
            Some(last) => now_ms.saturating_sub(last) >= self.interval_ms,
        };
        if final_event || due {
            self.last_ms = Some(now_ms);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_is_idempotent_and_finish_removes_the_job() {
        let mut jobs = JobRegistry::new();
        let (id, token) = jobs.start();
        assert_eq!(jobs.active(), 1);
        assert!(jobs.cancel(id));
        assert!(jobs.cancel(id));
        assert!(token.is_cancelled());
        assert!(jobs.finish(id));
        assert!(!jobs.finish(id));
        assert!(!jobs.cancel(id));
        assert_eq!(jobs.active(), 0);
    }

    #[test]
    fn job_ids_are_unique_and_tokens_are_independent() {
        let mut jobs = JobRegistry::new();
        let (a, token_a) = jobs.start();
        let (b, token_b) = jobs.start();
        assert_ne!(a, b);
        assert!(jobs.cancel(a));
        assert!(token_a.is_cancelled());
        assert!(!token_b.is_cancelled());
    }

    #[test]
    fn throttle_clamps_interval_to_the_specified_band() {
        assert_eq!(ProgressThrottle::new(10).interval_ms(), PROGRESS_MIN_MS);
        assert_eq!(ProgressThrottle::new(999).interval_ms(), PROGRESS_MAX_MS);
        assert_eq!(ProgressThrottle::new(200).interval_ms(), 200);
    }

    #[test]
    fn throttle_admits_first_event_then_one_per_interval() {
        let mut t = ProgressThrottle::new(200);
        assert!(t.admit(1_000, false));
        assert!(!t.admit(1_100, false));
        assert!(!t.admit(1_199, false));
        assert!(t.admit(1_200, false));
        assert!(!t.admit(1_300, false));
    }

    #[test]
    fn final_event_bypasses_the_throttle() {
        let mut t = ProgressThrottle::new(200);
        assert!(t.admit(1_000, false));
        assert!(t.admit(1_010, true));
        // The final event also resets the window.
        assert!(!t.admit(1_100, false));
    }

    #[test]
    fn progress_is_clamped_stored_and_throttled() {
        let mut jobs = JobRegistry::new();
        let (id, _token) = jobs.start();
        assert!(jobs.record_progress(id, 0.25, 1_000, false));
        assert!(!jobs.record_progress(id, 0.5, 1_100, false));
        assert_eq!(jobs.progress(id), Some(0.5));
        assert!(jobs.record_progress(id, f64::NAN, 1_300, false));
        assert_eq!(jobs.progress(id), Some(0.0));
        assert!(jobs.record_progress(id, 7.0, 1_310, true));
        assert_eq!(jobs.progress(id), Some(1.0));
        assert!(jobs.finish(id));
        assert_eq!(jobs.progress(id), None);
        assert!(!jobs.record_progress(id, 0.5, 2_000, true));
    }

    #[test]
    fn caller_token_cancels_the_registered_job() {
        let mut jobs = JobRegistry::new();
        let token = CancellationToken::new();
        let id = jobs.start_with(token.clone());
        token.cancel();
        assert!(jobs.cancel(id));
        assert!(jobs.finish(id));
    }
}
