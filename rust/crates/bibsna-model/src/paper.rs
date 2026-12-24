//! Bibliographic record model (master §7.1–7.4).
//!
//! Every record carries a stable internal `id` chosen by the importer
//! (source identifiers when available, otherwise a deterministic hash of
//! normalized content). Display labels such as titles are never used as ids.
//! Missing values are `None`; empty strings and fabricated zeros are not used
//! as substitutes for "unknown".

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One bibliographic record from any source database.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PaperRecord {
    /// Stable internal identifier (never a row number or a title).
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub abstract_text: Option<String>,
    #[serde(default)]
    pub publication_year: Option<i32>,
    #[serde(default)]
    pub publication_date: Option<String>,
    #[serde(default)]
    pub document_type: Option<String>,
    /// Author display names, in publication order.
    #[serde(default)]
    pub authors: Vec<String>,
    /// Affiliation strings as exported by the source.
    #[serde(default)]
    pub affiliations: Vec<String>,
    #[serde(default)]
    pub corresponding_author: Option<String>,
    /// Source / journal title as exported.
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(default)]
    pub volume: Option<String>,
    #[serde(default)]
    pub issue: Option<String>,
    #[serde(default)]
    pub pages: Option<String>,
    /// Normalized DOI (lowercase, resolver prefix removed).
    #[serde(default)]
    pub doi: Option<String>,
    #[serde(default)]
    pub issn: Option<String>,
    #[serde(default)]
    pub isbn: Option<String>,
    /// Normalized PMID (digits only).
    #[serde(default)]
    pub pmid: Option<String>,
    /// Normalized PMCID (`PMC<digits>`).
    #[serde(default)]
    pub pmcid: Option<String>,
    /// Normalized OpenAlex work id (`W...`).
    #[serde(default)]
    pub openalex_id: Option<String>,
    #[serde(default)]
    pub scopus_eid: Option<String>,
    #[serde(default)]
    pub wos_id: Option<String>,
    #[serde(default)]
    pub dimensions_id: Option<String>,
    #[serde(default)]
    pub lens_id: Option<String>,
    /// Additional database-specific identifiers, original and normalized keys.
    #[serde(default)]
    pub extra_identifiers: BTreeMap<String, String>,
    #[serde(default)]
    pub author_keywords: Vec<String>,
    #[serde(default)]
    pub index_keywords: Vec<String>,
    /// Cited references as raw strings exactly as exported. Structured
    /// parsing for matching happens in bibsna-netgen.
    #[serde(default)]
    pub references: Vec<String>,
    /// Citation count as exported (with implicit retrieval context of the
    /// source import; never fabricated).
    #[serde(default)]
    pub cited_by_count: Option<i64>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub countries: Vec<String>,
    #[serde(default)]
    pub funding: Vec<String>,
    #[serde(default)]
    pub url: Option<String>,
    /// Source database label, e.g. `scopus`, `pubmed`, `openalex`.
    #[serde(default)]
    pub source_database: String,
    #[serde(default)]
    pub import_timestamp: Option<String>,
    /// Raw source metadata retained verbatim for provenance.
    #[serde(default)]
    pub raw_metadata: Option<serde_json::Value>,
}

impl PaperRecord {
    /// Create a record with the given stable internal id.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            ..Self::default()
        }
    }

    /// Normalized title comparison key (empty when no title).
    pub fn title_key(&self) -> String {
        match &self.title {
            Some(t) => crate::text::title_key(t),
            None => String::new(),
        }
    }

    /// Surname key of the first author (empty when unknown).
    pub fn first_author_surname_key(&self) -> String {
        match self.authors.first() {
            Some(name) => crate::text::surname_key(name),
            None => String::new(),
        }
    }

    /// Number of populated core fields; used by record fusion to pick the
    /// more complete base record (master §8.9).
    pub fn completeness_score(&self) -> usize {
        let mut n = 0;
        if self.title.as_deref().is_some_and(|s| !s.is_empty()) {
            n += 1;
        }
        if self.abstract_text.as_deref().is_some_and(|s| !s.is_empty()) {
            n += 1;
        }
        if self.publication_year.is_some() {
            n += 1;
        }
        if !self.authors.is_empty() {
            n += 1;
        }
        if !self.affiliations.is_empty() {
            n += 1;
        }
        if self.source.is_some() {
            n += 1;
        }
        if self.doi.is_some() {
            n += 1;
        }
        if self.pmid.is_some() {
            n += 1;
        }
        if self.openalex_id.is_some() {
            n += 1;
        }
        if !self.author_keywords.is_empty() || !self.index_keywords.is_empty() {
            n += 1;
        }
        if !self.references.is_empty() {
            n += 1;
        }
        if self.cited_by_count.is_some() {
            n += 1;
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_completeness() {
        let mut p = PaperRecord::new("paper-1");
        p.title = Some("Café Society".to_string());
        p.authors = vec!["Ada Lovelace".to_string()];
        assert_eq!(p.title_key(), "cafe society");
        assert_eq!(p.first_author_surname_key(), "lovelace");
        assert!(p.completeness_score() >= 2);
    }

    #[test]
    fn serde_round_trip_partial_json() {
        let json = r#"{"id":"x","title":"T","authors":["A B"]}"#;
        let parsed: PaperRecord =
            serde_json::from_str(json).expect("partial JSON should deserialize with defaults");
        assert_eq!(parsed.id, "x");
        assert_eq!(parsed.title.as_deref(), Some("T"));
        assert!(parsed.doi.is_none());
    }
}
