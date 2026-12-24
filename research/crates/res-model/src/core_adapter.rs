//! Adapter for AGENT-CORE's `papers.json` (core contract §9.1, ADR-0020).
//!
//! The core export is read as plain JSON, so this crate needs no dependency on
//! `rust/**`. Mapping (core field → research DTO):
//!
//! * `id` → `id` (must be non-empty; otherwise the record is rejected)
//! * `title` → `title` (required; `null` rejects the record, never `""`)
//! * `publication_year` → `year` (range checked by [`ResearchPaper::validate`])
//! * `abstract_text` → `abstract_text`
//! * `doi`, `authors`, `source` → same-named fields
//! * `references` / `raw_references` → **not resolved**. The strings are raw
//!   source text, not local ids. They are counted in
//!   [`CoreImport::unresolved_references`] and `ResearchPaper.references` stays
//!   empty, so the loss is reported instead of hidden.
//! * `issn` → no DTO field yet; the number of records carrying one is reported
//!   in [`CoreImport::issn_not_carried`].

use crate::{ModelError, ModelResult, ResearchPaper};
use serde_json::{Map, Value};

/// Outcome of importing a core `papers.json` document.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoreImport {
    /// Accepted records, in source order.
    pub papers: Vec<ResearchPaper>,
    /// Rejected records: index in the source array and the reason.
    pub rejected: Vec<(usize, String)>,
    /// Raw reference strings dropped because they are not resolved local ids.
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
    for (index, item) in items.iter().enumerate() {
        match convert(item) {
            Ok((paper, unresolved, has_issn)) => {
                out.unresolved_references += unresolved;
                out.issn_not_carried += usize::from(has_issn);
                out.papers.push(paper);
            }
            Err(reason) => out.rejected.push((index, reason)),
        }
    }
    Ok(out)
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

/// Returns the paper, the number of dropped raw references, and whether an ISSN was present.
fn convert(item: &Value) -> Result<(ResearchPaper, usize, bool), String> {
    let obj = item.as_object().ok_or("record is not a JSON object")?;
    let id = text(obj, "id")
        .filter(|s| !s.trim().is_empty())
        .ok_or("id is missing or empty")?;
    let title = text(obj, "title").ok_or("title is null or missing; record rejected")?;
    let year = match obj.get("publication_year") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let n = v
                .as_i64()
                .ok_or("publication_year is not an integer")?;
            Some(i32::try_from(n).map_err(|_| "publication_year out of range".to_string())?)
        }
    };
    let references = strings(obj, "references");
    let raw = if references.is_empty() {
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
    Ok((paper, raw.len(), text(obj, "issn").is_some()))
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
}
