//! `bibsna-ffi` — UniFFI boundary for Android (see docs/contracts/uniffi-contract.md).

uniffi::setup_scaffolding!();

/// Errors crossing the FFI boundary; messages never contain secrets.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    #[error("operation cancelled")]
    Cancelled,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("internal error: {0}")]
    Internal(String),
    #[error("internal panic")]
    Panic,
}

/// Biblionexa engine handle exposed to Android.
#[derive(uniffi::Object)]
pub struct FfiEngine {
    rayon_threads: u32,
}

#[uniffi::export]
impl FfiEngine {
    #[uniffi::constructor]
    pub fn new(rayon_threads: u32) -> Self {
        Self { rayon_threads }
    }

    /// Core crate version.
    pub fn core_version(&self) -> String {
        bibsna_core::VERSION.to_string()
    }

    /// Frozen contract version.
    pub fn contract_version(&self) -> String {
        bibsna_core::CONTRACT_VERSION.to_string()
    }

    /// Configured worker threads (echo of constructor argument).
    pub fn rayon_threads(&self) -> u32 {
        self.rayon_threads
    }
}
