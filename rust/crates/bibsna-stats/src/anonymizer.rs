//! Structural pseudonymization of author/affiliation identities.
//! See `docs/security.md`.
//!
//! The same name always maps to the same pseudonym within a result, so
//! the co-authorship structure is preserved isomorphically. Assignment
//! follows sorted-name order (`Author_001`, `Author_002`, …) and is
//! therefore deterministic but leaks alphabetical rank; treat outputs
//! as pseudonymized, not as a re-identification guarantee.

use crate::error::Result;
use bibsna_model::{CancellationToken, PaperRecord};
use serde::{Deserialize, Serialize};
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

/// Anonymization outcome. The maps are private restoration data and must not
/// be included in a public export.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnonymizationResult {
    pub papers: Vec<PaperRecord>,
    pub author_map: BTreeMap<String, String>,
    /// Empty when affiliations were not anonymized.
    pub affiliation_map: BTreeMap<String, String>,
}

fn identity_labels(
    papers: &[PaperRecord],
    anonymize_affiliations: bool,
) -> (Vec<String>, Vec<String>) {
    let mut author_labels = Vec::new();
    let mut affiliation_labels = Vec::new();
    for paper in papers {
        author_labels.extend(paper.authors.iter().cloned());
        if let Some(corresponding) = &paper.corresponding_author {
            author_labels.push(corresponding.clone());
        }
        if anonymize_affiliations {
            affiliation_labels.extend(paper.affiliations.iter().cloned());
        }
    }
    (author_labels, affiliation_labels)
}

fn transform_paper(
    paper: &PaperRecord,
    author_map: &BTreeMap<String, String>,
    affiliation_map: &BTreeMap<String, String>,
    anonymize_affiliations: bool,
) -> PaperRecord {
    let mut out = paper.clone();
    out.authors = paper
        .authors
        .iter()
        .map(|label| {
            author_map
                .get(label)
                .cloned()
                .unwrap_or_else(|| label.clone())
        })
        .collect();
    if let Some(corresponding) = &paper.corresponding_author {
        out.corresponding_author = Some(
            author_map
                .get(corresponding)
                .cloned()
                .unwrap_or_else(|| corresponding.clone()),
        );
    }
    if anonymize_affiliations {
        out.affiliations = paper
            .affiliations
            .iter()
            .map(|label| {
                affiliation_map
                    .get(label)
                    .cloned()
                    .unwrap_or_else(|| label.clone())
            })
            .collect();
    }
    out
}

/// Pseudonymize authors (always) and affiliations (on request).
///
/// This is structural pseudonymization, not a guarantee of perfect
/// anonymization. Other metadata can still identify an actor; use the
/// facade's sharing-specific operation when a lossy public export is needed.
pub fn anonymize_papers(
    papers: &[PaperRecord],
    anonymize_affiliations: bool,
) -> AnonymizationResult {
    let (author_labels, affiliation_labels) = identity_labels(papers, anonymize_affiliations);
    let author_map = pseudonym_map(&author_labels, "Author");
    let affiliation_map = if anonymize_affiliations {
        pseudonym_map(&affiliation_labels, "Affiliation")
    } else {
        BTreeMap::new()
    };
    let papers = papers
        .iter()
        .map(|paper| transform_paper(paper, &author_map, &affiliation_map, anonymize_affiliations))
        .collect();
    AnonymizationResult {
        papers,
        author_map,
        affiliation_map,
    }
}

/// Cancellable counterpart of [`anonymize_papers`]. The original synchronous
/// function remains available for existing callers.
pub fn anonymize_papers_cancellable(
    papers: &[PaperRecord],
    anonymize_affiliations: bool,
    token: &CancellationToken,
) -> Result<AnonymizationResult> {
    token.check()?;
    let mut author_labels = Vec::new();
    let mut affiliation_labels = Vec::new();
    for paper in papers {
        token.check()?;
        author_labels.extend(paper.authors.iter().cloned());
        if let Some(corresponding) = &paper.corresponding_author {
            author_labels.push(corresponding.clone());
        }
        if anonymize_affiliations {
            affiliation_labels.extend(paper.affiliations.iter().cloned());
        }
    }
    let author_map = pseudonym_map(&author_labels, "Author");
    let affiliation_map = if anonymize_affiliations {
        pseudonym_map(&affiliation_labels, "Affiliation")
    } else {
        BTreeMap::new()
    };
    let mut output = Vec::with_capacity(papers.len());
    for paper in papers {
        token.check()?;
        output.push(transform_paper(
            paper,
            &author_map,
            &affiliation_map,
            anonymize_affiliations,
        ));
    }
    token.check()?;
    Ok(AnonymizationResult {
        papers: output,
        author_map,
        affiliation_map,
    })
}

fn reverse_pseudonym_map(map: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    map.iter()
        .map(|(original, pseudonym)| (pseudonym.clone(), original.clone()))
        .collect()
}

fn restore_paper(
    paper: &PaperRecord,
    authors: &BTreeMap<String, String>,
    affiliations: &BTreeMap<String, String>,
) -> PaperRecord {
    let mut out = paper.clone();
    out.authors = paper
        .authors
        .iter()
        .map(|label| authors.get(label).cloned().unwrap_or_else(|| label.clone()))
        .collect();
    if let Some(corresponding) = &paper.corresponding_author {
        out.corresponding_author = Some(
            authors
                .get(corresponding)
                .cloned()
                .unwrap_or_else(|| corresponding.clone()),
        );
    }
    if !affiliations.is_empty() {
        out.affiliations = paper
            .affiliations
            .iter()
            .map(|label| {
                affiliations
                    .get(label)
                    .cloned()
                    .unwrap_or_else(|| label.clone())
            })
            .collect();
    }
    out
}

/// Restore author/affiliation labels using a private original-to-pseudonym
/// map. Unknown pseudonyms are preserved rather than silently discarded.
pub fn restore_papers(
    papers: &[PaperRecord],
    author_map: &BTreeMap<String, String>,
    affiliation_map: &BTreeMap<String, String>,
) -> Vec<PaperRecord> {
    let authors = reverse_pseudonym_map(author_map);
    let affiliations = reverse_pseudonym_map(affiliation_map);
    papers
        .iter()
        .map(|paper| restore_paper(paper, &authors, &affiliations))
        .collect()
}

/// Cancellable counterpart of [`restore_papers`]. Cancellation is checked at
/// record boundaries so large paper collections remain responsive.
pub fn restore_papers_cancellable(
    papers: &[PaperRecord],
    author_map: &BTreeMap<String, String>,
    affiliation_map: &BTreeMap<String, String>,
    token: &CancellationToken,
) -> Result<Vec<PaperRecord>> {
    token.check()?;
    let authors = reverse_pseudonym_map(author_map);
    let affiliations = reverse_pseudonym_map(affiliation_map);
    let mut output = Vec::with_capacity(papers.len());
    for paper in papers {
        token.check()?;
        output.push(restore_paper(paper, &authors, &affiliations));
    }
    token.check()?;
    Ok(output)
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
        assert_eq!(
            r.author_map.get("Ada").map(String::as_str),
            Some("Author_001")
        );
        assert_eq!(
            r.author_map.get("Zed").map(String::as_str),
            Some("Author_003")
        );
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

    #[test]
    fn cancellable_anonymization_and_restore() {
        let papers = vec![paper("p1", &["Ada"], &["MIT"])];
        let token = CancellationToken::new();
        let result = anonymize_papers_cancellable(&papers, true, &token).expect("anonymize");
        assert_eq!(result.papers[0].authors, vec!["Author_001".to_string()]);
        let restored = restore_papers_cancellable(
            &result.papers,
            &result.author_map,
            &result.affiliation_map,
            &token,
        )
        .expect("restore");
        assert_eq!(restored[0].authors, papers[0].authors);
        assert_eq!(restored[0].affiliations, papers[0].affiliations);

        token.cancel();
        assert!(matches!(
            anonymize_papers_cancellable(&papers, true, &token),
            Err(crate::error::StatsError::Cancelled)
        ));
        assert!(matches!(
            restore_papers_cancellable(
                &result.papers,
                &result.author_map,
                &result.affiliation_map,
                &token,
            ),
            Err(crate::error::StatsError::Cancelled)
        ));
    }
}
