//! OpenAlex JSON → [`PaperRecord`] mapping (master §9.6), including
//! abstract reconstruction from the inverted index.

use crate::biblio::stable_paper_id;
use crate::error::{IngestError, Result};
use bibsna_model::text::normalize_doi;
use bibsna_model::text::normalize_openalex_id;
use bibsna_model::{PaperRecord, ResourceLimits};
use serde_json::Value;
use std::collections::BTreeMap;

fn get_str<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(|v| v.as_str())
}

/// Reconstruct abstract text from an OpenAlex `abstract_inverted_index`.
///
/// Positions are sorted ascending; duplicate positions keep the
/// alphabetically first token deterministically. Malformed entries are
/// skipped. Output length is checked against `limits.max_field_chars`.
pub fn reconstruct_abstract(index: &Value, limits: &ResourceLimits) -> Result<Option<String>> {
    let Some(map) = index.as_object() else {
        return Ok(None);
    };
    let mut pairs: Vec<(usize, String)> = Vec::new();
    for (word, positions) in map {
        let Some(positions) = positions.as_array() else {
            continue;
        };
        for pos in positions {
            if let Some(p) = pos.as_u64() {
                pairs.push((p as usize, word.clone()));
            }
        }
    }
    if pairs.is_empty() {
        return Ok(None);
    }
    pairs.sort();
    let mut seen = std::collections::HashSet::new();
    let mut words: Vec<&str> = Vec::new();
    for (pos, word) in &pairs {
        if seen.insert(*pos) {
            words.push(word.as_str());
        }
    }
    let text = words.join(" ");
    if text.chars().count() > limits.max_field_chars {
        return Err(IngestError::LimitExceeded(format!(
            "reconstructed abstract exceeds field limit {}",
            limits.max_field_chars
        )));
    }
    Ok(Some(text))
}

/// Pagination metadata of one OpenAlex list response.
#[derive(Debug, Clone, Default)]
pub struct OpenAlexPageMeta {
    pub count: Option<u64>,
    pub next_cursor: Option<String>,
    /// Server signalled a timeout with partial results (`meta.timed_out`).
    pub timed_out: bool,
}

/// Parse one OpenAlex `works` list response page.
/// Returns (records, meta, skipped_entries).
pub fn parse_openalex_page(
    page: &Value,
    limits: &ResourceLimits,
) -> Result<(Vec<PaperRecord>, OpenAlexPageMeta, usize)> {
    let meta_value = page.get("meta");
    let meta = OpenAlexPageMeta {
        count: meta_value
            .and_then(|m| m.get("count"))
            .and_then(|c| c.as_u64()),
        next_cursor: meta_value
            .and_then(|m| m.get("next_cursor"))
            .and_then(|c| c.as_str())
            .map(|s| s.to_string()),
        timed_out: meta_value
            .and_then(|m| m.get("timed_out"))
            .and_then(|t| t.as_bool())
            .unwrap_or(false)
            || meta_value
                .and_then(|m| m.get("partial"))
                .and_then(|t| t.as_bool())
                .unwrap_or(false),
    };
    let results = page
        .get("results")
        .and_then(|r| r.as_array())
        .cloned()
        .unwrap_or_default();
    let mut records = Vec::new();
    let mut skipped = 0usize;
    for work in &results {
        match parse_openalex_work(work, limits) {
            Ok(rec) => records.push(rec),
            Err(_) => skipped += 1,
        }
    }
    Ok((records, meta, skipped))
}

/// Map one OpenAlex work object to a [`PaperRecord`].
pub fn parse_openalex_work(work: &Value, limits: &ResourceLimits) -> Result<PaperRecord> {
    if !work.is_object() {
        return Err(IngestError::Json("work entry is not an object".to_string()));
    }
    let mut rec = PaperRecord {
        source_database: "openalex".to_string(),
        ..PaperRecord::default()
    };
    rec.openalex_id = get_str(work, "id").and_then(normalize_openalex_id);
    rec.doi = get_str(work, "doi").and_then(normalize_doi);
    rec.title = get_str(work, "display_name")
        .or_else(|| get_str(work, "title"))
        .map(|s| s.to_string());
    rec.publication_year = work
        .get("publication_year")
        .and_then(|v| v.as_i64())
        .map(|y| y as i32);
    rec.publication_date = get_str(work, "publication_date").map(|s| s.to_string());
    rec.document_type = get_str(work, "type").map(|s| s.to_string());
    rec.language = get_str(work, "language").map(|s| s.to_string());
    rec.cited_by_count = work.get("cited_by_count").and_then(|v| v.as_i64());

    if let Some(source_name) = work
        .get("primary_location")
        .and_then(|l| l.get("source"))
        .and_then(|s| s.get("display_name"))
        .and_then(|d| d.as_str())
    {
        rec.source = Some(source_name.to_string());
    }
    if let Some(biblio) = work.get("biblio") {
        rec.volume = get_str(biblio, "volume").map(|s| s.to_string());
        rec.issue = get_str(biblio, "issue").map(|s| s.to_string());
        let first = get_str(biblio, "first_page").unwrap_or("");
        let last = get_str(biblio, "last_page").unwrap_or("");
        rec.pages = match (first.is_empty(), last.is_empty()) {
            (false, false) => Some(format!("{first}-{last}")),
            (false, true) => Some(first.to_string()),
            _ => None,
        };
    }

    // Authorships: display names + institutions (order preserved, unique).
    let mut affiliations: Vec<String> = Vec::new();
    if let Some(authorships) = work.get("authorships").and_then(|a| a.as_array()) {
        for entry in authorships {
            if let Some(name) = entry
                .get("author")
                .and_then(|a| a.get("display_name"))
                .and_then(|d| d.as_str())
            {
                rec.authors.push(name.to_string());
            }
            if let Some(institutions) = entry.get("institutions").and_then(|i| i.as_array()) {
                for inst in institutions {
                    if let Some(name) = inst.get("display_name").and_then(|d| d.as_str()) {
                        if !affiliations.iter().any(|a| a == name) {
                            affiliations.push(name.to_string());
                        }
                    }
                }
            }
        }
    }
    rec.affiliations = affiliations;

    if let Some(index) = work.get("abstract_inverted_index") {
        rec.abstract_text = reconstruct_abstract(index, limits)?;
    }

    if let Some(keywords) = work.get("keywords").and_then(|k| k.as_array()) {
        for kw in keywords {
            if let Some(name) = kw.as_str() {
                rec.author_keywords.push(name.to_string());
            } else if let Some(name) = kw.get("display_name").and_then(|d| d.as_str()) {
                rec.author_keywords.push(name.to_string());
            }
        }
    }

    // Referenced works are OpenAlex ids, NOT raw reference strings; they are
    // retained in raw metadata and deliberately not put into `references`.
    let mut extra = BTreeMap::new();
    if let Some(refs) = work.get("referenced_works").and_then(|r| r.as_array()) {
        extra.insert("referenced_works_count".to_string(), refs.len().to_string());
    }
    if let Some(x) = work.get("x_concepts").and_then(|v| v.as_array()) {
        extra.insert("x_concepts_count".to_string(), x.len().to_string());
    }
    rec.extra_identifiers = extra;
    rec.raw_metadata = Some(work.clone());
    rec.id = stable_paper_id(&rec);
    Ok(rec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn abstract_reconstruction_known_text() {
        let index = json!({
            "deep": [0], "neural": [1], "networks": [2], "learn": [3, 5], "fast": [4]
        });
        let text = reconstruct_abstract(&index, &ResourceLimits::default())
            .expect("reconstruct")
            .expect("some text");
        assert_eq!(text, "deep neural networks learn fast learn");
    }

    #[test]
    fn abstract_empty_and_malformed() {
        let limits = ResourceLimits::default();
        assert_eq!(
            reconstruct_abstract(&json!({}), &limits).expect("empty"),
            None
        );
        assert_eq!(
            reconstruct_abstract(&json!(["x"]), &limits).expect("malformed"),
            None
        );
    }

    #[test]
    fn work_mapping_and_page_meta() {
        let page = json!({
            "meta": {"count": 1, "next_cursor": "abc", "timed_out": true},
            "results": [{
                "id": "https://openalex.org/W123",
                "doi": "https://doi.org/10.1000/XYZ",
                "display_name": "My Work",
                "publication_year": 2020,
                "type": "article",
                "cited_by_count": 42,
                "primary_location": {"source": {"display_name": "Journal X"}},
                "authorships": [{"author": {"display_name": "Jane Smith"}, "institutions": [{"display_name": "Uni A"}]}],
                "abstract_inverted_index": {"my": [0], "work": [1]},
                "referenced_works": ["https://openalex.org/W1"]
            }]
        });
        let (records, meta, skipped) =
            parse_openalex_page(&page, &ResourceLimits::default()).expect("page parse");
        assert_eq!(skipped, 0);
        assert!(meta.timed_out);
        assert_eq!(meta.next_cursor.as_deref(), Some("abc"));
        let r = &records[0];
        assert_eq!(r.openalex_id.as_deref(), Some("W123"));
        assert_eq!(r.doi.as_deref(), Some("10.1000/xyz"));
        assert_eq!(r.abstract_text.as_deref(), Some("my work"));
        assert_eq!(r.source.as_deref(), Some("Journal X"));
        assert!(r.references.is_empty());
        assert_eq!(
            r.extra_identifiers
                .get("referenced_works_count")
                .map(|s| s.as_str()),
            Some("1")
        );
    }
}
