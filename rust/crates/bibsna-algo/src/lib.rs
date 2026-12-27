//! `bibsna-algo` — graph algorithms for Biblionexa.
//!
//! Indexed adjacency conversion, SNA metrics (degree, betweenness exact
//! & sampled, closeness, harmonic, PageRank, eigenvector, k-core,
//! structural holes, graph-level density/diameter/transitivity/
//! reciprocity/assortativity), Louvain & simplified Leiden communities,
//! and layouts (VOS mapping, clean-room ForceAtlas2 with Barnes–Hut,
//! Fruchterman–Reingold). See `docs/algorithms.md` for conventions.

pub mod community;
pub mod error;
pub mod geometric;
pub mod graph_idx;
pub mod layouts;
pub mod metrics;

pub use community::{leiden, leiden_with_progress, louvain, Communities};
pub use error::{AlgoError, Result};
pub use geometric::{
    auto_select_layout, circular_layout, flip_x, flip_x_cancellable, flip_y, flip_y_cancellable,
    normalize_bounds, normalize_bounds_cancellable, radial_layout, rotate, rotate_cancellable,
    AutoSelectContext, CircularOrder, CircularParams, LayoutBounds, LayoutPreset, LayoutSelection,
    RadialLayoutOutcome, RadialParams,
};
pub use graph_idx::{IndexedGraph, TraversalResult};
pub use layouts::{
    force_atlas2, fruchterman_reingold, vos_mapping, ForceAtlas2Params, Layout, LayoutParams,
    VosParams,
};
pub use metrics::{
    betweenness, by_node_id, closeness, core_numbers, degree, eigenvector_centrality,
    graph_metrics, harmonic_centrality, k_core_nodes, local_clustering, modularity, pagerank,
    strength, structural_holes, BetweennessParams, DegreeKind, GraphMetricParams, GraphMetrics,
    PageRankParams, StructuralHole,
};

/// Crate version (matches workspace release version).
pub const VERSION: &str = "1.0.0";
