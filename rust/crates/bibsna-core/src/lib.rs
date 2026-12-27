//! `bibsna-core` — the public Biblionexa engine facade.
//!
//! [`BibSnaEngine`] wires ingestion, NLP, network generation,
//! algorithms, statistics, rendering, and the SQLite-backed store
//! behind one deterministic, cancellable API (master §18). See
//! `docs/contracts/core-api-spec.md`.

pub mod engine;
pub mod error;
pub mod export;
pub mod viewport;

pub use bibsna_ingest::{
    CsvColumnMapping, CsvImportPreview, DedupAuditEntry, DedupConfig, DedupDecision,
    DedupPairDecision, DedupReviewOutcome, DedupReviewedAuditEntry, OpenAlexFetchOutcome,
    MAX_CSV_PREVIEW_ROWS,
};
pub use bibsna_algo::{
    AutoSelectContext, CircularOrder, CircularParams, LayoutBounds, LayoutPreset, RadialParams,
};
pub use bibsna_netgen::{BipartiteEdge, CountingMethod, ProjectionMode, WeightNormalization};
pub use bibsna_stats::AnonymizationResult;
pub use engine::{
    AnalysisBundle, AnalyzeOptions, BibSnaEngine, CheckResult, CorpusStatistics, DedupOutcome,
    EgoEdge, EgoNetwork, EgoNode, EngineConfig, GraphImportFormat, GraphImportOutcome,
    ImportOutcome, LayoutKind, LayoutOutcome, LayoutRequest, MapFormat, MemoryEstimate,
    MemoryEstimateInput, NetworkKind, PaperImportFormat, SelfCheckReport, ShortestPath, ViewportBounds,
    ANDROID_MAX_RAYON_THREADS, MAX_RAYON_THREADS, MIN_RAYON_THREADS, MIN_SQLITE,
};
pub use error::{CoreError, EngineConfigError, Result};
pub use export::{
    network_snapshot_json, paper_to_neutral_json, papers_json, NetworkSnapshot, SnapshotParameters,
};
pub use viewport::{query as viewport_query, ViewportBuffer, ViewportQueryOptions};

/// Crate version (matches workspace release version).
pub const VERSION: &str = "1.0.0";

/// Contract version shared with UI/FFI (`docs/contracts`).
pub const CONTRACT_VERSION: &str = "1.11.0";
