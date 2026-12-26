//! `bibsna-netgen` — bibliometric network generation for Biblionexa.
//!
//! Builds co-authorship (authors/organizations/countries), keyword and
//! term co-occurrence, citation, bibliographic coupling, and co-citation
//! networks with Full/Fractional counting and Association-Strength /
//! Fractionalization normalization; parses and fuzzy-matches cited
//! references; and projects bipartite graphs (raw/Jaccard/cosine).
//! See `docs/algorithms.md` §2–3 for the exact formulas.

pub mod build;
pub mod error;
pub mod reference;

pub use build::{
    bibliographic_coupling, bipartite_projection, bipartite_projection_cancellable,
    citation_network, coauthorship_network, cocitation_network, cooccurrence_network,
    normalize_edge_weights, term_cooccurrence_network, BipartiteEdge, BuiltNetwork,
    CoauthorshipEntity, CocitationAspect, CountingMethod, KeywordField, NetworkBuildConfig,
    ProjectionMode, WeightNormalization,
};
pub use error::{NetgenError, Result};
pub use reference::{
    match_cited_references, parse_reference, reference_key, ParsedReference, ReferenceMatch,
};

/// Crate version (matches workspace release version).
pub const VERSION: &str = "1.0.0";
