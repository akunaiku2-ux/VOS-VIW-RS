//! `res-ffi` — UniFFI 0.32.2 boundary for AGENT-RESEARCH (`libres_ffi.so`).
//!
//! Fully separate from core's `libbibsna_ffi.so` (no shared JNI symbols).
//! Every export runs inside a panic guard (RES-HC-12). The v0.1.0 surface is
//! synchronous and string-based; see `docs/contracts/research-uniffi-contract.md`.

uniffi::setup_scaffolding!();

/// Errors crossing the FFI boundary; messages never contain secrets.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    /// A panic was caught at the boundary and converted into an error.
    #[error("internal panic")]
    Panic,
    /// An internal failure with a diagnostic message.
    #[error("internal error: {0}")]
    Internal(String),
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

fn internal(e: impl std::fmt::Display) -> FfiError {
    FfiError::Internal(e.to_string())
}

/// Parse `[{"id": str, "year": int|null, "text": str}, ...]`.
fn parse_docs(raw: &str) -> Result<Vec<(String, Option<i32>, String)>, FfiError> {
    if raw.len() > MAX_PAYLOAD_BYTES {
        return Err(FfiError::Internal("payload exceeds 16 MiB".into()));
    }
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| internal(format!("invalid docs json: {e}")))?;
    let items = value
        .as_array()
        .ok_or_else(|| internal("docs must be a JSON array"))?;
    items
        .iter()
        .map(|item| -> Result<(String, Option<i32>, String), FfiError> {
            let id = item
                .get("id")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| internal("doc.id must be a string"))?;
            let text = item
                .get("text")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| internal("doc.text must be a string"))?;
            let year = match item.get("year") {
                None | Some(serde_json::Value::Null) => None,
                Some(v) => Some(
                    v.as_i64()
                        .and_then(|y| i32::try_from(y).ok())
                        .ok_or_else(|| internal("doc.year must be an integer"))?,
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

/// Topic model over a JSON document array (T3-11).
///
/// `method` is `"nmf"` or `"lda"`. Returns JSON
/// `{"doc_ids":[..],"topics":[[[term,weight],..],..],"doc_topic":[[..],..]}`.
/// The run uses the engine's root cancellation token; progress is not exposed
/// in v0.1.0 (no event listener, see the contract).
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
        let docs = parse_docs(&docs_json)?;
        let params = res_core::TopicParams {
            k: k as usize,
            iterations: iterations as usize,
            seed,
            n_terms: n_terms as usize,
        };
        let mut engine = res_core::ResearchEngine::new().map_err(internal)?;
        let token = engine.cancellation_token();
        let out = match method.as_str() {
            "nmf" => engine.topic_model_nmf(&docs, params, &token, &mut |_| {}),
            "lda" => engine.topic_model_lda(&docs, params, &token, &mut |_| {}),
            _ => return Err(internal("method must be \"nmf\" or \"lda\"")),
        }
        .map_err(internal)?;
        let topics: Vec<Vec<(String, f64)>> = out.topics.iter().map(|t| t.terms.clone()).collect();
        Ok(serde_json::json!({
            "doc_ids": out.doc_ids,
            "topics": topics,
            "doc_topic": out.doc_topic,
        })
        .to_string())
    })
}
