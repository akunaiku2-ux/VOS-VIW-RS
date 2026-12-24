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
