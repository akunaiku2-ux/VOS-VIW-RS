//! Adapter for AGENT-CORE's `papers.json` (core contract §9.1, ADR-0020).
//!
//! The core export is read as plain JSON, so this crate needs no dependency on
//! `rust/**`. Mapping (core field → research DTO):
//!
//! * `id` → `id` (must be non-empty; otherwise the record is rejected)
//! * `title` → `title` (required; `null` rejects the record, never `\"\"`)
//! * `publication_year` → `year` (range checked by [`ResearchPaper::validate`])
//! * `abstract_text` → `abstract_text`
//! * `doi`, `authors`, `source` → same-named fields
//! * `references` / `raw_references` → **resolved by DOI only**. A raw string
//!   becomes a local id only when it contains a DOI that matches exactly one
//!   paper of the same import batch. Every other raw string is counted in
//!   [`CoreImport::unresolved_references`]; it never becomes a local id.
//!   Ambiguous DOIs (shared by several papers) are not resolved.
//! * `issn` → no DTO field yet; the number of records carrying one is reported
//!   in [`CoreImport::issn_not_carried`].

use std::collections::BTreeMap;

use crate::{ModelError, ModelResult, ResearchPaper};
use serde_json::{Map, Value};

/// Outcome of importing a core `papers.json` document.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoreImport {
    /// Accepted records, in source order.
    pub papers: Vec<ResearchPaper>,
    /// Rejected records: index in the source array and the reason.
    pub rejected: Vec<(usize, String)>,
    /// Raw reference strings that did not resolve to a local id.
    pub unresolved_references: usize,
    /// Accepted records whose ISSN has no field in the research DTO.
    pub issn_not_carried: usize,
}

/// Import a core `papers.json` array. Only a malformed document is an error;
/// individual bad records are reported in [`CoreImport::rejected`].
pub fn import_papers_json(json: &str) -> ModelResult<CoreImport> {
    let root: Value = serde_json::from_str(json)
        .map_err(|e| ModelError::InvalidInput(format!("papers.json is not valid JSON: {e}")))?;
    let Value::Array(items) = root else {
        return Err(ModelError::InvalidInput(
            "papers.json must be a JSON array".into(),
        ));
    };
    let mut out = CoreImport::default();
    let mut pending: Vec<(ResearchPaper, Vec<String>)> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match convert(item) {
            Ok(converted) => {
                out.issn_not_carried += usize::from(converted.has_issn);
                pending.push((converted.paper, converted.raw_refs));
            }
            Err(reason) => out.rejected.push((index, reason)),
        }
    }
    // DOI → local id. `None` marks a DOI shared by several papers (ambiguous).
    let mut by_doi: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (paper, _) in &pending {
        if let Some(doi) = &paper.doi {
            by_doi
                .entry(doi.clone())
                .and_modify(|slot| *slot = None)
                .or_insert_with(|| Some(paper.id.clone()));
        }
    }
    for (mut paper, raw_refs) in pending {
        for raw in &raw_refs {
            let target = doi_in_reference(raw).and_then(|doi| by_doi.get(&doi).cloned().flatten());
            match target {
                Some(id) => {
                    if !paper.references.contains(&id) {
                        paper.references.push(id);
                    }
                }
                None => out.unresolved_references += 1,
            }
        }
        out.papers.push(paper);
    }
    Ok(out)
}

/// Extract a DOI from a raw reference string: lowercase, no resolver prefix,
/// no trailing punctuation. Returns `None` when no well-formed DOI is present.
pub fn doi_in_reference(raw: &str) -> Option<String> {
    let lower = raw.to_lowercase();
    for (start, _) in lower.match_indices("10.") {
        let tail = &lower[start..];
        let end = tail.find(char::is_whitespace).unwrap_or(tail.len());
        let candidate = tail[..end].trim_end_matches(['.', ',', ';', ')', ']', '"', '\'']);
        if let Some((prefix, suffix)) = candidate.split_once('/') {
            let registrant = &prefix[3..];
            if registrant.len() >= 4
                && registrant.chars().all(|c| c.is_ascii_digit() || c == '.')
                && !suffix.is_empty()
            {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

fn text(obj: &Map<String, Value>, key: &str) -> Option<String> {
    obj.get(key)?.as_str().map(str::to_string)
}

fn strings(obj: &Map<String, Value>, key: &str) -> Vec<String> {
    obj.get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

struct Converted {
    paper: ResearchPaper,
    raw_refs: Vec<String>,
    has_issn: bool,
}

fn convert(item: &Value) -> Result<Converted, String> {
    let obj = item.as_object().ok_or("record is not a JSON object")?;
    let id = text(obj, "id")
        .filter(|s| !s.trim().is_empty())
        .ok_or("id is missing or empty")?;
    let title = text(obj, "title").ok_or("title is null or missing; record rejected")?;
    let year = match obj.get("publication_year") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let n = v.as_i64().ok_or("publication_year is not an integer")?;
            Some(i32::try_from(n).map_err(|_| "publication_year out of range".to_string())?)
        }
    };
    let references = strings(obj, "references");
    let raw_refs = if references.is_empty() {
        strings(obj, "raw_references")
    } else {
        references
    };
    let paper = ResearchPaper {
        id,
        title,
        year,
        doi: text(obj, "doi").map(|d| d.trim().to_lowercase()),
        authors: strings(obj, "authors"),
        source: text(obj, "source"),
        abstract_text: text(obj, "abstract_text"),
        references: Vec::new(),
    };
    paper.validate().map_err(|e| e.to_string())?;
    Ok(Converted {
        paper,
        raw_refs,
        has_issn: text(obj, "issn").is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[
      {"id": "p1", "title": "A study", "publication_year": 2020,
       "abstract_text": "Summary", "doi": "10.1000/ABC", "authors": ["Ana"],
       "source": "J Test", "issn": "1234-5678",
       "references": ["Smith 2010", "Doe 2011"], "raw_references": ["Smith 2010", "Doe 2011"]},
      {"id": "p2", "title": null, "publication_year": 2019},
      {"id": "p3", "title": "Old", "publication_year": 500},
      {"id": "", "title": "No id"}
    ]"#;

    #[test]
    fn maps_fields_and_reports_losses() -> ModelResult<()> {
        let got = import_papers_json(SAMPLE)?;
        assert_eq!(got.papers.len(), 1);
        let p = &got.papers[0];
        assert_eq!(p.year, Some(2020));
        assert_eq!(p.abstract_text.as_deref(), Some("Summary"));
        assert_eq!(p.doi.as_deref(), Some("10.1000/abc"));
        assert!(p.references.is_empty());
        assert_eq!(got.unresolved_references, 2);
        assert_eq!(got.issn_not_carried, 1);
        Ok(())
    }

    #[test]
    fn rejects_null_title_out_of_range_year_and_empty_id() -> ModelResult<()> {
        let got = import_papers_json(SAMPLE)?;
        assert_eq!(got.rejected.len(), 3);
        assert!(got.rejected[0].1.contains("title"));
        assert!(got.rejected[1].1.contains("year"));
        assert!(got.rejected[2].1.contains("id"));
        Ok(())
    }

    #[test]
    fn non_array_is_an_error() {
        assert!(import_papers_json(r#"{"paper_count": 0}"#).is_err());
        assert!(import_papers_json("not json").is_err());
    }

    #[test]
    fn extracts_doi_from_raw_reference_text() {
        assert_eq!(
            doi_in_reference("Doe J. Title. https://doi.org/10.1000/XYZ."),
            Some("10.1000/xyz".to_string())
        );
        assert_eq!(doi_in_reference("Smith 2010. Title"), None);
        assert_eq!(doi_in_reference("see 10.5/abc"), None);
    }

    #[test]
    fn resolves_references_by_unique_doi_only() -> ModelResult<()> {
        let json = r#"[
          {"id": "a", "title": "Cited", "doi": "10.1000/XYZ"},
          {"id": "b", "title": "Citing", "raw_references": [
              "Doe J. Cited work. https://doi.org/10.1000/xyz.",
              "Doe J. Other work. 10.2000/missing",
              "Smith 2010"
          ]},
          {"id": "c", "title": "Dup 1", "doi": "10.3000/dup"},
          {"id": "d", "title": "Dup 2", "doi": "10.3000/dup"},
          {"id": "e", "title": "Cites dup", "raw_references": ["x doi 10.3000/dup"]}
        ]"#;
        let got = import_papers_json(json)?;
        let citing = got
            .papers
            .iter()
            .find(|p| p.id == "b")
            .map(|p| p.references.clone());
        assert_eq!(citing, Some(vec!["a".to_string()]));
        let ambiguous = got
            .papers
            .iter()
            .find(|p| p.id == "e")
            .map(|p| p.references.clone());
        assert_eq!(ambiguous, Some(Vec::new()));
        // b: two unresolved (missing DOI, plain text); e: one (ambiguous DOI).
        assert_eq!(got.unresolved_references, 3);
        Ok(())
    }
}
