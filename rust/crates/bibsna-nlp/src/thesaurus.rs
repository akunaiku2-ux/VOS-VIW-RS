//! Thesaurus handling in VOSviewer style (master §11.6): tab- or
//! comma-delimited `label` / `replace by` rows. Empty replacement means
//! "ignore this term". Duplicate, conflicting, and circular mappings are
//! detected and reported; application works on a cloned term list so the
//! original remains available for preview/reversal.

use crate::error::{NlpError, Result};
use bibsna_model::text::collapse_whitespace;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One thesaurus row: `label` is replaced by `replace_by` (empty = ignore).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThesaurusEntry {
    pub label: String,
    #[serde(alias = "replace by", alias = "replaceBy")]
    pub replace_by: String,
}

/// A non-fatal problem found while parsing a thesaurus file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ThesaurusIssue {
    DuplicateLabel { label: String },
    ConflictingMapping { label: String },
    CircularMapping { label: String },
    MalformedRow { line: usize, content: String },
}

/// Parsed thesaurus with case-insensitive label keys (lowercased).
#[derive(Debug, Clone, Default)]
pub struct Thesaurus {
    entries: BTreeMap<String, ThesaurusEntry>,
    pub issues: Vec<ThesaurusIssue>,
}

fn key_of(label: &str) -> String {
    collapse_whitespace(&label.to_lowercase())
}

impl Thesaurus {
    /// Build from entries, validating duplicates/conflicts/cycles.
    /// Returns Err on the first circular/conflicting mapping; duplicates
    /// with identical replacements are recorded as issues only.
    pub fn from_entries(entries: Vec<ThesaurusEntry>) -> Result<Self> {
        let mut map: BTreeMap<String, ThesaurusEntry> = BTreeMap::new();
        let mut issues = Vec::new();
        for entry in entries {
            if entry.label.trim().is_empty() {
                continue;
            }
            let key = key_of(&entry.label);
            match map.get(&key) {
                Some(existing) => {
                    if existing.replace_by == entry.replace_by {
                        issues.push(ThesaurusIssue::DuplicateLabel { label: entry.label });
                    } else {
                        return Err(NlpError::ConflictingThesaurus(entry.label));
                    }
                }
                None => {
                    map.insert(
                        key.clone(),
                        ThesaurusEntry {
                            label: entry.label.clone(),
                            replace_by: entry.replace_by.clone(),
                        },
                    );
                }
            }
        }
        // Cycle detection over label -> replace_by edges.
        let mut thesaurus = Thesaurus {
            entries: map,
            issues,
        };
        thesaurus.detect_cycles()?;
        Ok(thesaurus)
    }

    fn detect_cycles(&mut self) -> Result<()> {
        for start in self.entries.keys().cloned().collect::<Vec<_>>() {
            let mut seen: BTreeSet<String> = BTreeSet::new();
            let mut current = start.clone();
            while let Some(entry) = self.entries.get(&current) {
                let next_key = key_of(&entry.replace_by);
                if next_key.is_empty() {
                    break;
                }
                if next_key == start {
                    self.issues.push(ThesaurusIssue::CircularMapping {
                        label: start.clone(),
                    });
                    return Err(NlpError::CircularThesaurus(start));
                }
                if !seen.insert(current.clone()) {
                    break;
                }
                if !self.entries.contains_key(&next_key) {
                    break;
                }
                current = next_key;
            }
        }
        Ok(())
    }

    /// Replacement for a term (following chains), or the term itself.
    /// Returns `None` when the term must be ignored (empty replacement at
    /// the end of its chain).
    pub fn resolve(&self, term: &str) -> Option<String> {
        let mut current_key = key_of(term);
        let mut guard = 0usize;
        loop {
            guard += 1;
            if guard > self.entries.len() + 1 {
                return Some(term.to_string()); // cycle already rejected at build
            }
            let Some(entry) = self.entries.get(&current_key) else {
                return Some(term.to_string());
            };
            if entry.replace_by.trim().is_empty() {
                return None;
            }
            let next_key = key_of(&entry.replace_by);
            if next_key == current_key {
                return Some(entry.replace_by.clone());
            }
            if self.entries.contains_key(&next_key) {
                current_key = next_key;
                continue;
            }
            return Some(entry.replace_by.clone());
        }
    }

    /// Entries snapshot (sorted by label key).
    pub fn entries(&self) -> Vec<ThesaurusEntry> {
        self.entries.values().cloned().collect()
    }

    /// Whether the thesaurus is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Parse thesaurus text (TSV preferred; CSV accepted). The first row may be
/// a header (`label` / `replace by`, case-insensitive) and is skipped.
pub fn parse_thesaurus(content: &str) -> Result<Thesaurus> {
    let mut raw_entries: Vec<ThesaurusEntry> = Vec::new();
    let mut malformed = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        // Do NOT fully trim: "label<TAB>" (empty replacement = ignore the
        // term) must keep its trailing tab so the split still happens.
        let line_trimmed = line.trim_end_matches(['\r', '\n']);
        if line_trimmed.trim().is_empty() {
            continue;
        }
        let (label, replace_by) = if let Some((a, b)) = line_trimmed.split_once('\t') {
            (a, b)
        } else if let Some((a, b)) = line_trimmed.split_once(',') {
            (a, b)
        } else {
            malformed.push(ThesaurusIssue::MalformedRow {
                line: idx + 1,
                content: line_trimmed.to_string(),
            });
            continue;
        };
        let label = label.trim().trim_matches('"').to_string();
        let replace_by = replace_by.trim().trim_matches('"').trim().to_string();
        // Header detection (only plausible on the first non-empty row and
        // when the second column literally says "replace by").
        if label.eq_ignore_ascii_case("label") && replace_by.eq_ignore_ascii_case("replace by") {
            continue;
        }
        raw_entries.push(ThesaurusEntry { label, replace_by });
    }
    let mut thesaurus = Thesaurus::from_entries(raw_entries)?;
    thesaurus.issues.extend(malformed);
    Ok(thesaurus)
}

/// Apply a thesaurus to a term list, returning transformed terms with
/// ignored terms removed. Input is not mutated (preview-friendly).
pub fn apply_thesaurus(terms: &[String], thesaurus: &Thesaurus) -> Vec<String> {
    terms.iter().filter_map(|t| thesaurus.resolve(t)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_resolve_chain_and_ignore() {
        let text = "label\treplace by\nneural net\tneural network\nneural nets\tneural network\nobsolete\t\n";
        let th = parse_thesaurus(text).expect("parse");
        assert_eq!(th.resolve("Neural Net").as_deref(), Some("neural network"));
        assert_eq!(th.resolve("obsolete"), None);
        assert_eq!(th.resolve("other").as_deref(), Some("other"));
        let out = apply_thesaurus(
            &[
                "neural net".to_string(),
                "obsolete".to_string(),
                "graph".to_string(),
            ],
            &th,
        );
        assert_eq!(out, vec!["neural network".to_string(), "graph".to_string()]);
    }

    #[test]
    fn circular_and_conflicting_detected() {
        let cyclic = "a\tb\nb\ta\n";
        assert!(matches!(
            parse_thesaurus(cyclic),
            Err(NlpError::CircularThesaurus(_))
        ));
        let conflict = "x\ty\nx\tz\n";
        assert!(matches!(
            parse_thesaurus(conflict),
            Err(NlpError::ConflictingThesaurus(_))
        ));
        let duplicate = "x\ty\nx\ty\n";
        let th = parse_thesaurus(duplicate).expect("duplicate ok");
        assert!(th
            .issues
            .iter()
            .any(|i| matches!(i, ThesaurusIssue::DuplicateLabel { .. })));
    }
}
