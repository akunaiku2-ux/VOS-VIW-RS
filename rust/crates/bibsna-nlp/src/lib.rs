//! `bibsna-nlp` — lightweight deterministic NLP for term extraction
//! (master §11): Unicode-aware tokenization, English/Indonesian stopwords,
//! n-gram extraction (1–4), VOSviewer-inspired term relevance with a TF-IDF
//! fallback for tiny corpora, and thesaurus handling with cycle/conflict
//! detection.
//!
//! This is deliberately rule-based term extraction from titles/abstracts —
//! it does not claim linguistic noun-phrase validation or LLM-grade
//! semantics (master §11.7).

pub mod error;
pub mod relevance;
pub mod stopwords;
pub mod thesaurus;
pub mod tokenize;

pub use error::{NlpError, Result};
pub use relevance::{
    extract_terms, relevance_scores, select_relevant_terms, TermExtractionConfig,
    TermFrequency, TermRelevance,
};
pub use stopwords::{english_stopwords, indonesian_stopwords, StopwordSet};
pub use thesaurus::{
    apply_thesaurus, parse_thesaurus, Thesaurus, ThesaurusEntry, ThesaurusIssue,
};
pub use tokenize::{normalize_text, tokenize};

/// Crate version (matches workspace release version).
pub const VERSION: &str = "1.0.0";
