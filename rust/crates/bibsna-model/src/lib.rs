//! `bibsna-model` — domain model for the Biblionexa core engine.
//!
//! Contains the bibliographic record model, the serializable graph model,
//! project/layout/cluster/metric result types, the deterministic RNG,
//! cancellation/progress primitives, and explicit resource limits. This
//! crate has no I/O and no dependency on other Biblionexa crates.

pub mod error;
pub mod graph;
pub mod job;
pub mod limits;
pub mod paper;
pub mod project;
pub mod rng;
pub mod text;

pub use error::{ModelError, Result};
pub use graph::{AttrValue, Graph, GraphBuilder, GraphEdge, GraphNode};
pub use job::{
    emit_progress, CancellationToken, JobState, ProgressCallback, ProgressEvent,
};
pub use limits::ResourceLimits;
pub use paper::PaperRecord;
pub use project::{
    AnalysisParameters, ClusterAssignment, ClusterResult, LayoutSnapshot, MetricResult,
    MetricStatus, PositionEntry, Project,
};
pub use rng::{stable_id, Rng};
