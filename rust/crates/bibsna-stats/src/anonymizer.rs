//! Structural pseudonymization of author/affiliation identities.
//! See `docs/security.md`.
//!
//! The same name always maps to the same pseudonym within a result, so
//! the co-authorship structure is preserved isomorphically. Assignment
//! follows sorted-name order (`Author_001`, `Author_002`, …) and is
//! therefore deterministic but leaks alphabetical rank; treat outputs
//! as pseudonymized, not as a re-identification guarantee.

use bibsna_model::PaperRecord;
use std::collections::{BTreeMap, BTreeSet};

/// Build a deterministic pseudonym map for unique labels.
pub fn pseudonym_map(labels: &[String], prefix: &str) -> BTreeMap<String, String> {
    let unique: BTreeSet<&String> = labels.iter().collect();
    unique
        .iter()
        .enumerate()
        .map(|(i, label)| ((*label).clone(), format!("{prefix}_{:03}", i + 1)))
        .collect()
}

/// Anonymization outcome.
#[derive(Debug, Clone)]
pub struct AnonymizationResult {
    pub papers: Vec<PaperRecord>,
    pub author_map: BTreeMap<String, String>,
    /// Empty when affiliations were not anonymized.
    pub affiliation_map: BTreeMap<String, String>,
}

/// Pseudonymize authors (always) and affiliations (on request).
pub fn anonymize_papers(
    papers: &[PaperRecord],
    anonymize_affiliations: bool,
) -> AnonymizationResult {
    let mut author_labels: Vec<String> = Vec::new();
    let mut affiliation_labels: Vec<String> = Vec::new();
    for p in papers {
        author_labels.extend(p.authors.iter().cloned());
        if let Some(corr) = &p.corresponding_author {
            author_labels.push(corr.clone());
        }
        if anonymize_affiliations {
            affiliation_labels.extend(p.affiliations.iter().cloned());
        }
    }
    let author_map = pseudonym_map(&author_labels, "Author");
    let affiliation_map = if anonymize_affiliations {
        pseudonym_map(&affiliation_labels, "Affiliation")
    } else {
        BTreeMap::new()
    };
    let papers = papers
        .iter()
        .map(|p| {
            let mut out = p.clone();
            out.authors = p
                .authors
                .iter()
                .map(|a| author_map.get(a).cloned().unwrap_or_else(|| a.clone()))
                .collect();
            if let Some(corr) = &p.corresponding_author {
                out.corresponding_author = Some(
                    author_map
                        .get(corr)
                        .cloned()
                        .unwrap_or_else(|| corr.clone()),
                );
            }
            if anonymize_affiliations {
                out.affiliations = p
                    .affiliations
                    .iter()
                    .map(|a| {
                        affiliation_map
                            .get(a)
                            .cloned()
                            .unwrap_or_else(|| a.clone())
                    })
                    .collect();
            }
            out
        })
        .collect();
    AnonymizationResult {
        papers,
        author_map,
        affiliation_map,
    }
}

/// Pseudonymize arbitrary labels (for example graph node labels).
pub fn anonymize_labels(labels: &[String], prefix: &str) -> BTreeMap<String, String> {
    pseudonym_map(labels, prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(id: &str, authors: &[&str], affs: &[&str]) -> PaperRecord {
        let mut p = PaperRecord::new(id);
        p.authors = authors.iter().map(|s| s.to_string()).collect();
        p.affiliations = affs.iter().map(|s| s.to_string()).collect();
        p
    }

    #[test]
    fn consistent_pseudonyms() {
        let papers = vec![
            paper("p1", &["Zed", "Ada"], &["MIT"]),
            paper("p2", &["Ada", "Ben"], &["MIT", "ETH"]),
        ];
        let r = anonymize_papers(&papers, true);
        assert_eq!(r.author_map.len(), 3);
        // Sorted order: Ada, Ben, Zed
        assert_eq!(r.author_map.get("Ada").map(String::as_str), Some("Author_001"));
        assert_eq!(r.author_map.get("Zed").map(String::as_str), Some("Author_003"));
        // Same author -> same pseudonym across papers
        assert_eq!(r.papers[0].authors[1], r.papers[1].authors[0]);
        assert_ne!(r.papers[0].authors[0], r.papers[0].authors[1]);
        assert_eq!(r.affiliation_map.len(), 2);
        assert_ne!(r.papers[0].affiliations[0], "MIT");
    }

    #[test]
    fn affiliations_preserved_when_disabled() {
        let papers = vec![paper("p1", &["Ada"], &["MIT"])];
        let r = anonymize_papers(&papers, false);
        assert_eq!(r.papers[0].affiliations, vec!["MIT".to_string()]);
        assert!(r.affiliation_map.is_empty());
        assert_eq!(r.papers[0].authors, vec!["Author_001".to_string()]);
    }

    #[test]
    fn inputs_not_mutated() {
        let papers = vec![paper("p1", &["Ada"], &[])];
        let r = anonymize_papers(&papers, true);
        assert_eq!(papers[0].authors, vec!["Ada".to_string()]);
        assert_eq!(r.papers[0].authors, vec!["Author_001".to_string()]);
    }
}
