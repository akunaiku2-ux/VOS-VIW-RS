//! `res-ffi` — UniFFI 0.32.2 boundary for AGENT-RESEARCH (`libres_ffi.so`).
//!
//! Fully separate from core's `libbibsna_ffi.so` (no shared JNI symbols).
//! Every export runs inside a panic guard (RES-HC-12). The surface is
//! synchronous and string-based, with one host callback (`ProgressListener`)
//! since v0.2.0; see `docs/contracts/research-uniffi-contract.md`.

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
    let docs = parse_docs(docs_json)?;
    let params = res_core::TopicParams {
        k: k as usize,
        iterations: iterations as usize,
        seed,
        n_terms: n_terms as usize,
    };
    let mut engine = res_core::ResearchEngine::new()?;
    let token = engine.cancellation_token();
    let out = match method {
        "nmf" => engine.topic_model_nmf(&docs, params, &token, progress)?,
        "lda" => engine.topic_model_lda(&docs, params, &token, progress)?,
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
    fn contract_version_is_v0_2_0() {
        assert_eq!(res_contract_version(), "0.2.0");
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
}
