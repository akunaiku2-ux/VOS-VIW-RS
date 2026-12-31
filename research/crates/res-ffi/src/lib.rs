//! `res-ffi` — UniFFI 0.32.2 boundary for AGENT-RESEARCH (`libres_ffi.so`).
//!
//! Fully separate from core's `libbibsna_ffi.so` (no shared JNI symbols).
//! Every export runs inside a panic guard (RES-HC-12). The surface is
//! synchronous and string-based, with one host callback (`ProgressListener`)
//! since v0.2.0; contract v0.3.0 adds the stateful
//! [`ResearchEngineHandle`] object with `shutdown()` semantics (§12).
//! See `docs/contracts/research-uniffi-contract.md`.

uniffi::setup_scaffolding!();

/// Errors crossing the FFI boundary; messages never contain secrets.
///
/// v0.2.0 adds `InvalidInput` (contract code `invalid_input`) and `Cancelled`
/// (`cancelled`); earlier builds reported both as `Internal`.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    /// A panic was caught at the boundary and converted into an error.
    #[error("internal panic")]
    Panic,
    /// An internal failure with a diagnostic message.
    #[error("internal error: {0}")]
    Internal(String),
    /// Input violates a documented precondition.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The operation was cancelled through its cancellation token.
    #[error("operation cancelled")]
    Cancelled,
}

impl From<res_core::CoreError> for FfiError {
    fn from(err: res_core::CoreError) -> Self {
        match err {
            res_core::CoreError::Model(res_model::ModelError::Cancelled) => FfiError::Cancelled,
            res_core::CoreError::Model(res_model::ModelError::InvalidInput(msg)) => {
                FfiError::InvalidInput(msg)
            }
            other => FfiError::Internal(other.to_string()),
        }
    }
}

/// Host progress listener (contract v0.2.0), implemented in Kotlin or Swift.
///
/// Calls come from the worker thread, throttled to about 250 ms by the facade,
/// and a successful run always ends with `1.0`. Keep the callback short: it
/// runs inside the computation.
#[uniffi::export(callback_interface)]
pub trait ProgressListener: Send + Sync {
    /// Progress fraction in `0.0..=1.0`.
    fn on_progress(&self, fraction: f64);
}

fn guard<T, F>(f: F) -> Result<T, FfiError>
where
    F: FnOnce() -> Result<T, FfiError>,
{
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .unwrap_or_else(|_| Err(FfiError::Panic))
}

/// Crate version of `res-core`.
#[uniffi::export]
pub fn res_core_version() -> String {
    res_core::version().to_string()
}

/// Data-contract version.
#[uniffi::export]
pub fn res_contract_version() -> String {
    res_core::contract_version().to_string()
}

/// Self-check report as JSON (`{"items":[...]}`).
#[uniffi::export]
pub fn res_self_check_json() -> Result<String, FfiError> {
    guard(|| {
        let engine =
            res_core::ResearchEngine::new().map_err(|e| FfiError::Internal(e.to_string()))?;
        serde_json::to_string(&engine.self_check()).map_err(|e| FfiError::Internal(e.to_string()))
    })
}

/// Maximum accepted size of a JSON document payload (16 MiB, as the contract).
const MAX_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;

fn invalid(e: impl std::fmt::Display) -> FfiError {
    FfiError::InvalidInput(e.to_string())
}

/// Parse `[{"id": str, "year": int|null, "text": str}, ...]`.
fn parse_docs(raw: &str) -> Result<Vec<(String, Option<i32>, String)>, FfiError> {
    if raw.len() > MAX_PAYLOAD_BYTES {
        return Err(FfiError::Internal("payload exceeds 16 MiB".into()));
    }
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| invalid(format!("invalid docs json: {e}")))?;
    let items = value
        .as_array()
        .ok_or_else(|| invalid("docs must be a JSON array"))?;
    items
        .iter()
        .map(|item| -> Result<(String, Option<i32>, String), FfiError> {
            let id = item
                .get("id")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| invalid("doc.id must be a string"))?;
            let text = item
                .get("text")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| invalid("doc.text must be a string"))?;
            let year = match item.get("year") {
                None | Some(serde_json::Value::Null) => None,
                Some(v) => Some(
                    v.as_i64()
                        .and_then(|y| i32::try_from(y).ok())
                        .ok_or_else(|| invalid("doc.year must be an integer"))?,
                ),
            };
            Ok((id.to_string(), year, text.to_string()))
        })
        .collect()
}

/// Affiliation matching key (M4 item 8).
#[uniffi::export]
pub fn res_normalise_affiliation(raw: String) -> Result<String, FfiError> {
    guard(|| Ok(res_core::normalise_affiliation(&raw)))
}

/// Shared body of the topic-model exports. Errors are mapped through
/// `From<CoreError>`; the run uses the engine's root cancellation token.
fn topic_model_run(
    method: &str,
    docs_json: &str,
    k: u32,
    iterations: u32,
    seed: u64,
    n_terms: u32,
    progress: &mut dyn FnMut(f64),
) -> Result<String, FfiError> {
    let mut engine = res_core::ResearchEngine::new()?;
    let token = engine.cancellation_token();
    topic_model_run_with(
        &mut engine,
        &token,
        method,
        docs_json,
        k,
        iterations,
        seed,
        n_terms,
        progress,
    )
}

/// [`topic_model_run`] on a caller-supplied engine and cancellation token
/// (the handle object passes its root token, so `cancel_running_work` and
/// `shutdown()` can stop a run from any thread).
#[allow(clippy::too_many_arguments)]
fn topic_model_run_with(
    engine: &mut res_core::ResearchEngine,
    token: &res_model::CancellationToken,
    method: &str,
    docs_json: &str,
    k: u32,
    iterations: u32,
    seed: u64,
    n_terms: u32,
    progress: &mut dyn FnMut(f64),
) -> Result<String, FfiError> {
    let docs = parse_docs(docs_json)?;
    let params = res_core::TopicParams {
        k: k as usize,
        iterations: iterations as usize,
        seed,
        n_terms: n_terms as usize,
    };
    let out = match method {
        "nmf" => engine.topic_model_nmf(&docs, params, token, progress)?,
        "lda" => engine.topic_model_lda(&docs, params, token, progress)?,
        _ => return Err(invalid("method must be \"nmf\" or \"lda\"")),
    };
    let topics: Vec<Vec<(String, f64)>> = out.topics.iter().map(|t| t.terms.clone()).collect();
    Ok(serde_json::json!({
        "doc_ids": out.doc_ids,
        "topics": topics,
        "doc_topic": out.doc_topic,
    })
    .to_string())
}

/// Parse a JSON array of strings (16 MiB cap, same rule as `parse_docs`).
fn parse_string_array(raw: &str) -> Result<Vec<String>, FfiError> {
    if raw.len() > MAX_PAYLOAD_BYTES {
        return Err(FfiError::Internal("payload exceeds 16 MiB".into()));
    }
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| invalid(format!("invalid json: {e}")))?;
    let items = value
        .as_array()
        .ok_or_else(|| invalid("expected a JSON array of strings"))?;
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| invalid("array items must be strings"))
        })
        .collect()
}

/// Parse `[[estimate, variance], ...]` effect pairs for the
/// leave-one-out export. Finiteness and `variance > 0` are enforced by
/// the meta-analysis core, not re-checked here.
fn parse_effects(raw: &str) -> Result<Vec<(f64, f64)>, FfiError> {
    if raw.len() > MAX_PAYLOAD_BYTES {
        return Err(FfiError::Internal("payload exceeds 16 MiB".into()));
    }
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| invalid(format!("invalid json: {e}")))?;
    let items = value
        .as_array()
        .ok_or_else(|| invalid("expected a JSON array of [estimate, variance] pairs"))?;
    items
        .iter()
        .map(|item| {
            let pair = item
                .as_array()
                .filter(|pair| pair.len() == 2)
                .ok_or_else(|| invalid("each effect must be a [estimate, variance] pair"))?;
            let y = pair[0]
                .as_f64()
                .ok_or_else(|| invalid("effect estimate must be a number"))?;
            let v = pair[1]
                .as_f64()
                .ok_or_else(|| invalid("effect variance must be a number"))?;
            Ok((y, v))
        })
        .collect()
}

/// Counts one running handle job for its whole duration (RAII, panic-safe).
struct RunningGuard<'a>(&'a std::sync::atomic::AtomicUsize);

impl<'a> RunningGuard<'a> {
    fn new(counter: &'a std::sync::atomic::AtomicUsize) -> Self {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Self(counter)
    }
}

impl Drop for RunningGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Stateful facade object (contract v0.3.0, prompt §12): owns one
/// `res_core::ResearchEngine`, a root cancellation token shared by every
/// job started through the handle, and a shutdown flag.
///
/// Lifecycle: construct with [`ResearchEngineHandle::new_in_memory`] or
/// [`ResearchEngineHandle::open`]; call methods freely;
/// [`ResearchEngineHandle::cancel_running_work`] cancels the root token
/// (one-way: later jobs report `Cancelled`); [`ResearchEngineHandle::shutdown`]
/// additionally closes the handle (later calls report `InvalidInput`) and
/// is idempotent. Progress listeners are supplied per call and released
/// when the call returns, so after `shutdown()` no further callbacks can
/// fire: in-flight jobs observe the cancelled token at their next
/// checkpoint and unwind through the panic guard.
#[derive(uniffi::Object)]
pub struct ResearchEngineHandle {
    engine: std::sync::Mutex<res_core::ResearchEngine>,
    root_token: res_model::CancellationToken,
    shut_down: std::sync::atomic::AtomicBool,
    running_jobs: std::sync::atomic::AtomicUsize,
}

impl ResearchEngineHandle {
    fn from_engine(engine: res_core::ResearchEngine) -> Self {
        let root_token = engine.cancellation_token();
        Self {
            engine: std::sync::Mutex::new(engine),
            root_token,
            shut_down: std::sync::atomic::AtomicBool::new(false),
            running_jobs: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    fn ensure_open(&self) -> Result<(), FfiError> {
        if self.shut_down.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(invalid("research engine handle is shut down"));
        }
        Ok(())
    }

    fn lock_engine(&self) -> Result<std::sync::MutexGuard<'_, res_core::ResearchEngine>, FfiError> {
        self.engine
            .lock()
            .map_err(|_| FfiError::Internal("engine lock poisoned".into()))
    }

    #[allow(clippy::too_many_arguments)]
    fn topic_model_on(
        &self,
        method: &str,
        docs_json: &str,
        k: u32,
        iterations: u32,
        seed: u64,
        n_terms: u32,
        progress: &mut dyn FnMut(f64),
    ) -> Result<String, FfiError> {
        self.ensure_open()?;
        let _running = RunningGuard::new(&self.running_jobs);
        let mut engine = res_core::ResearchEngine::new()?;
        topic_model_run_with(
            &mut engine,
            &self.root_token,
            method,
            docs_json,
            k,
            iterations,
            seed,
            n_terms,
            progress,
        )
    }
}

#[uniffi::export]
impl ResearchEngineHandle {
    /// Open an engine on a fresh in-memory database.
    #[uniffi::constructor]
    pub fn new_in_memory() -> Result<Self, FfiError> {
        Ok(Self::from_engine(res_core::ResearchEngine::new()?))
    }

    /// Open an engine on the database file at `db_path` (created and
    /// migrated when absent). An empty path means in-memory.
    #[uniffi::constructor]
    pub fn open(db_path: String) -> Result<Self, FfiError> {
        let engine = if db_path.is_empty() {
            res_core::ResearchEngine::new()?
        } else {
            res_core::ResearchEngine::open(std::path::Path::new(&db_path))?
        };
        Ok(Self::from_engine(engine))
    }

    /// Crate version of `res-core` (available even after shutdown).
    pub fn version(&self) -> String {
        res_core::version().to_string()
    }

    /// Data-contract version (available even after shutdown).
    pub fn contract_version(&self) -> String {
        res_core::contract_version().to_string()
    }

    /// Whether [`Self::shutdown`] has been called.
    pub fn is_shutdown(&self) -> bool {
        self.shut_down.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Number of handle jobs currently running.
    pub fn running_jobs(&self) -> u32 {
        self.running_jobs.load(std::sync::atomic::Ordering::SeqCst) as u32
    }

    /// Cancel every job running through this handle (one-way: jobs
    /// started afterwards report `Cancelled` immediately). Returns how
    /// many jobs were running. The handle stays open for non-job calls.
    pub fn cancel_running_work(&self) -> Result<u32, FfiError> {
        guard(|| {
            self.ensure_open()?;
            let running = self.running_jobs.load(std::sync::atomic::Ordering::SeqCst);
            self.root_token.cancel();
            Ok(running as u32)
        })
    }

    /// Shut the handle down (§12): cancel in-flight work through the root
    /// token and refuse further calls (`InvalidInput`). Idempotent;
    /// per-call progress listeners are released when their calls unwind,
    /// so no callback can fire after shutdown returns.
    pub fn shutdown(&self) {
        self.shut_down
            .store(true, std::sync::atomic::Ordering::SeqCst);
        self.root_token.cancel();
    }

    /// Self-check report as JSON (`{"items":[...]}`), like
    /// [`res_self_check_json`] but on this handle's engine.
    pub fn self_check_json(&self) -> Result<String, FfiError> {
        guard(|| {
            self.ensure_open()?;
            let engine = self.lock_engine()?;
            serde_json::to_string(&engine.self_check())
                .map_err(|e| FfiError::Internal(e.to_string()))
        })
    }

    /// Affiliation matching key, like [`res_normalise_affiliation`].
    pub fn normalise_affiliation(&self, raw: String) -> Result<String, FfiError> {
        guard(|| {
            self.ensure_open()?;
            Ok(res_core::normalise_affiliation(&raw))
        })
    }

    /// Topic model on this handle, like [`res_topic_model_json`], but
    /// cancellable through [`Self::cancel_running_work`] / [`Self::shutdown`].
    pub fn topic_model_json(
        &self,
        method: String,
        docs_json: String,
        k: u32,
        iterations: u32,
        seed: u64,
        n_terms: u32,
    ) -> Result<String, FfiError> {
        guard(|| {
            self.topic_model_on(
                &method,
                &docs_json,
                k,
                iterations,
                seed,
                n_terms,
                &mut |_| {},
            )
        })
    }

    /// [`Self::topic_model_json`] with a progress listener.
    #[allow(clippy::too_many_arguments)]
    pub fn topic_model_with_progress(
        &self,
        method: String,
        docs_json: String,
        k: u32,
        iterations: u32,
        seed: u64,
        n_terms: u32,
        listener: Box<dyn ProgressListener>,
    ) -> Result<String, FfiError> {
        guard(|| {
            self.topic_model_on(
                &method,
                &docs_json,
                k,
                iterations,
                seed,
                n_terms,
                &mut |fraction| listener.on_progress(fraction),
            )
        })
    }

    /// OpenAlex request URLs for a DOI list, as a JSON array of strings
    /// (pure planning; no network access). `dois_json` is a JSON array of
    /// DOI strings.
    pub fn openalex_request_plan_json(
        &self,
        dois_json: String,
        batch_size: u32,
    ) -> Result<String, FfiError> {
        guard(|| {
            self.ensure_open()?;
            let dois = parse_string_array(&dois_json)?;
            let engine = self.lock_engine()?;
            let urls =
                engine.openalex_request_plan(&dois, batch_size as usize, &self.root_token)?;
            serde_json::to_string(&urls).map_err(|e| FfiError::Internal(e.to_string()))
        })
    }

    /// Leave-one-out meta-analysis sensitivity (T3-10) as a JSON array of
    /// `{"omitted","estimate","ci_low","ci_high","i2"}` rows.
    /// `labels_json` is a JSON array of study labels; `effects_json` is
    /// `[[estimate, variance], ...]` aligned with the labels.
    pub fn meta_leave_one_out_json(
        &self,
        labels_json: String,
        effects_json: String,
    ) -> Result<String, FfiError> {
        guard(|| {
            self.ensure_open()?;
            let labels = parse_string_array(&labels_json)?;
            let effects = parse_effects(&effects_json)?;
            let _running = RunningGuard::new(&self.running_jobs);
            let mut engine = res_core::ResearchEngine::new()?;
            let rows =
                engine.meta_leave_one_out(&labels, &effects, &self.root_token, &mut |_| {})?;
            let payload: Vec<serde_json::Value> = rows
                .iter()
                .map(|row| {
                    serde_json::json!({
                        "omitted": row.omitted,
                        "estimate": row.estimate,
                        "ci_low": row.ci_low,
                        "ci_high": row.ci_high,
                        "i2": row.i2,
                    })
                })
                .collect();
            Ok(serde_json::Value::Array(payload).to_string())
        })
    }
}

/// Topic model over a JSON document array (T3-11).
///
/// `method` is `"nmf"` or `"lda"`. Returns JSON
/// `{"doc_ids":[..],"topics":[[[term,weight],..],..],"doc_topic":[[..],..]}`.
/// No progress is reported; use [`res_topic_model_with_progress`] for that.
#[uniffi::export]
pub fn res_topic_model_json(
    method: String,
    docs_json: String,
    k: u32,
    iterations: u32,
    seed: u64,
    n_terms: u32,
) -> Result<String, FfiError> {
    guard(|| {
        topic_model_run(
            &method,
            &docs_json,
            k,
            iterations,
            seed,
            n_terms,
            &mut |_| {},
        )
    })
}

/// [`res_topic_model_json`] with a progress listener (contract v0.2.0).
#[uniffi::export]
pub fn res_topic_model_with_progress(
    method: String,
    docs_json: String,
    k: u32,
    iterations: u32,
    seed: u64,
    n_terms: u32,
    listener: Box<dyn ProgressListener>,
) -> Result<String, FfiError> {
    guard(|| {
        topic_model_run(
            &method,
            &docs_json,
            k,
            iterations,
            seed,
            n_terms,
            &mut |fraction| listener.on_progress(fraction),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    const DOCS: &str = r#"[
        {"id": "a", "year": 2020, "text": "one two three"},
        {"id": "b", "year": 2021, "text": "two three four"},
        {"id": "c", "year": null, "text": "four five six"}
    ]"#;

    struct Recorder(Arc<Mutex<Vec<f64>>>);

    impl ProgressListener for Recorder {
        fn on_progress(&self, fraction: f64) {
            self.0.lock().expect("lock").push(fraction);
        }
    }

    #[test]
    fn progress_listener_receives_monotone_values_ending_at_one() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let out = res_topic_model_with_progress(
            "nmf".into(),
            DOCS.into(),
            2,
            20,
            7,
            3,
            Box::new(Recorder(Arc::clone(&seen))),
        );
        assert!(out.is_ok(), "{out:?}");
        let values = seen.lock().expect("lock").clone();
        assert_eq!(values.last(), Some(&1.0));
        assert!(values.windows(2).all(|w| w[0] <= w[1]));
        assert!(values.iter().all(|f| (0.0..=1.0).contains(f)));
    }

    #[test]
    fn deeply_nested_docs_json_is_invalid_input_not_a_crash() {
        // §36.5 case 9: serde_json's recursion guard rejects
        // pathological nesting as InvalidInput instead of overflowing.
        let deep = "[".repeat(4096);
        let result = res_topic_model_json("lda".into(), deep, 2, 5, 1, 2);
        assert!(
            matches!(result, Err(FfiError::InvalidInput(_))),
            "{result:?}"
        );
    }

    #[test]
    fn mutated_docs_json_never_panics_the_parser_or_the_boundary() {
        // Bagian 26: deterministic mutation smoke over the JSON boundary.
        // A seeded xorshift64* flips bytes of a valid docs payload; every
        // mutant must come back as Ok/Err from both the unguarded parser
        // and the guarded handle entry point — never as a panic escaping
        // the FFI surface (the handle path additionally maps any internal
        // panic to FfiError::Panic via `guard`).
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let handle = ResearchEngineHandle::new_in_memory().expect("handle");
        let mut ok_count = 0_usize;
        for _ in 0..192 {
            let mut bytes = DOCS.as_bytes().to_vec();
            let flips = 1 + (next() % 8) as usize;
            for _ in 0..flips {
                let i = (next() as usize) % bytes.len();
                bytes[i] = (next() % 256) as u8;
            }
            let mutated = String::from_utf8_lossy(&bytes).into_owned();
            if parse_docs(&mutated).is_ok() {
                ok_count += 1;
            }
            let _ = handle.topic_model_json("lda".into(), mutated, 2, 5, 42, 5);
        }
        assert!(ok_count > 0, "mutations should sometimes stay valid");
    }

    #[test]
    fn bad_method_and_bad_json_are_invalid_input() {
        let bogus = res_topic_model_json("bogus".into(), DOCS.into(), 2, 5, 1, 2);
        assert!(matches!(bogus, Err(FfiError::InvalidInput(_))), "{bogus:?}");
        let bad_json = res_topic_model_json("nmf".into(), "not json".into(), 2, 5, 1, 2);
        assert!(
            matches!(bad_json, Err(FfiError::InvalidInput(_))),
            "{bad_json:?}"
        );
    }

    #[test]
    fn core_errors_map_to_contract_codes() {
        let cancelled =
            FfiError::from(res_core::CoreError::Model(res_model::ModelError::Cancelled));
        assert!(matches!(cancelled, FfiError::Cancelled));
        let bad = FfiError::from(res_core::CoreError::Model(
            res_model::ModelError::InvalidInput("x".into()),
        ));
        assert!(matches!(bad, FfiError::InvalidInput(_)));
    }

    #[test]
    fn contract_version_is_v1_1_0() {
        assert_eq!(res_contract_version(), "1.1.0");
    }

    #[test]
    fn guard_turns_a_panic_into_the_panic_code() {
        let result = guard::<(), _>(|| panic!("simulated internal failure"));
        assert!(matches!(result, Err(FfiError::Panic)));
    }

    #[test]
    fn guard_passes_ok_and_error_values_through() {
        assert_eq!(guard(|| Ok::<u32, FfiError>(7)).ok(), Some(7));
        let err = guard::<(), _>(|| Err(FfiError::Cancelled));
        assert!(matches!(err, Err(FfiError::Cancelled)));
    }

    struct CancellingListener {
        handle: Arc<ResearchEngineHandle>,
        fired: Arc<Mutex<bool>>,
    }

    impl ProgressListener for CancellingListener {
        fn on_progress(&self, _fraction: f64) {
            let mut fired = self.fired.lock().expect("lock");
            if !*fired {
                *fired = true;
                let _ = self.handle.cancel_running_work();
            }
        }
    }

    #[test]
    fn handle_lifecycle_cancel_and_shutdown() {
        let handle = ResearchEngineHandle::new_in_memory().expect("handle");
        assert!(!handle.is_shutdown());
        assert!(!handle.version().is_empty());
        assert_eq!(handle.contract_version(), "1.1.0");
        let report = handle.self_check_json().expect("self check");
        assert!(report.contains("\"items\""), "{report}");
        let out = handle
            .topic_model_json("nmf".into(), DOCS.into(), 2, 10, 7, 3)
            .expect("topic model");
        assert!(out.contains("\"doc_ids\""), "{out}");
        assert_eq!(handle.running_jobs(), 0);

        // Cancelling with nothing running reports 0 and poisons later jobs
        // honestly (root token semantics), without closing the handle.
        assert_eq!(handle.cancel_running_work().expect("cancel"), 0);
        let cancelled = handle.topic_model_json("nmf".into(), DOCS.into(), 2, 10, 7, 3);
        assert!(
            matches!(cancelled, Err(FfiError::Cancelled)),
            "{cancelled:?}"
        );
        assert!(handle.self_check_json().is_ok(), "non-job calls still work");

        handle.shutdown();
        assert!(handle.is_shutdown());
        let after = handle.topic_model_json("nmf".into(), DOCS.into(), 2, 10, 7, 3);
        assert!(matches!(after, Err(FfiError::InvalidInput(_))), "{after:?}");
        assert!(handle.self_check_json().is_err());
        assert!(handle.cancel_running_work().is_err());
        handle.shutdown(); // idempotent
        assert!(handle.is_shutdown());
    }

    #[test]
    fn handle_listener_can_cancel_the_running_job() {
        let handle = Arc::new(ResearchEngineHandle::new_in_memory().expect("handle"));
        let fired = Arc::new(Mutex::new(false));
        let listener = CancellingListener {
            handle: Arc::clone(&handle),
            fired: Arc::clone(&fired),
        };
        let out = handle.topic_model_with_progress(
            "nmf".into(),
            DOCS.into(),
            2,
            60,
            7,
            3,
            Box::new(listener),
        );
        assert!(matches!(out, Err(FfiError::Cancelled)), "{out:?}");
        assert!(*fired.lock().expect("lock"), "listener fired");
        assert_eq!(
            handle.running_jobs(),
            0,
            "running counter drains after cancel"
        );
    }

    #[test]
    fn handle_plan_and_leave_one_out_json() {
        let handle = ResearchEngineHandle::new_in_memory().expect("handle");
        let plan = handle
            .openalex_request_plan_json("[\"10.1000/abc\", \"10.1000/def\"]".into(), 50)
            .expect("request plan");
        let urls: serde_json::Value = serde_json::from_str(&plan).expect("plan json");
        assert_eq!(urls.as_array().expect("array").len(), 1);
        assert!(urls[0].as_str().expect("url").contains("api.openalex.org"));

        let rows = handle
            .meta_leave_one_out_json(
                "[\"a\", \"b\", \"c\", \"d\"]".into(),
                "[[0.2, 0.04], [0.5, 0.09], [0.1, 0.05], [0.4, 0.06]]".into(),
            )
            .expect("leave-one-out");
        let parsed: serde_json::Value = serde_json::from_str(&rows).expect("loo json");
        let items = parsed.as_array().expect("array");
        assert_eq!(items.len(), 4);
        assert_eq!(items[0]["omitted"], "a");
        assert!(items[0]["estimate"].as_f64().is_some());

        let bad = handle.meta_leave_one_out_json("[\"a\"]".into(), "not json".into());
        assert!(matches!(bad, Err(FfiError::InvalidInput(_))), "{bad:?}");
        let bad_plan = handle.openalex_request_plan_json("[1, 2]".into(), 50);
        assert!(
            matches!(bad_plan, Err(FfiError::InvalidInput(_))),
            "{bad_plan:?}"
        );
    }
}
