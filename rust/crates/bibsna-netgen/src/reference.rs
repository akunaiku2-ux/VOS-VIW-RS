//! Cited-reference parsing and fuzzy matching (master §12.5).
//!
//! Raw reference strings are messy across databases, so parsing is
//! best-effort and components carry `Option`s (never fabricated). Matching
//! blocks candidates by first-author surname + year and scores DOI
//! identity, surname, year, source, and title similarity with an explicit,
//! configurable threshold.

use crate::error::Result;
use bibsna_model::text::{jaro_winkler, normalize_doi, title_key};
use bibsna_model::{CancellationToken, PaperRecord};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Structured components parsed from one raw cited-reference string.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParsedReference {
    pub raw: String,
    pub doi: Option<String>,
    pub first_author_surname: Option<String>,
    pub year: Option<i32>,
    pub source: Option<String>,
    pub volume: Option<String>,
    pub first_page: Option<String>,
    pub title_prefix: Option<String>,
}

/// Find a DOI inside free text (token starting with `10.`).
fn extract_doi(text: &str) -> Option<String> {
    for token in text.split(|c: char| c.is_whitespace() || c == ';' || c == ',') {
        let t = token.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '"' | '<' | '>'));
        if let Some(idx) = t.find("10.") {
            let cand = &t[idx..];
            let cand = cand.trim_end_matches(['.', ')', ']', ',']);
            if cand.contains('/') {
                let normalized = normalize_doi(cand);
                if normalized.is_some() {
                    return normalized;
                }
            }
        }
    }
    None
}

/// Extract a plausible publication year (first 1900–2099 4-digit number).
fn extract_ref_year(text: &str) -> Option<i32> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i + 4 <= chars.len() {
        if chars[i..i + 4].iter().all(|c| c.is_ascii_digit()) {
            let digits: String = chars[i..i + 4].iter().collect();
            if let Ok(y) = digits.parse::<i32>() {
                if (1900..=2099).contains(&y) {
                    return Some(y);
                }
            }
            i += 4;
        } else {
            i += 1;
        }
    }
    None
}

/// Parse one raw cited-reference string.
///
/// Strategies (documented heuristics, intentionally conservative):
/// - DOI: first `10..../...` token.
/// - Year: first plausible 4-digit year.
/// - First-author surname: first alphabetic token before the year (or the
///   first token overall), stripped of punctuation.
/// - Source: the comma-separated segment immediately after the segment
///   containing the year, when present and not purely numeric.
/// - Volume/first page: a `volume(issue):page` or `volume:page` digit
///   pattern after the year, best-effort.
/// - Title prefix: the segment after the year segment (first ~60 chars).
pub fn parse_reference(raw: &str) -> ParsedReference {
    let year = extract_ref_year(raw);
    let mut segments: Vec<&str> = raw.split(',').map(|s| s.trim()).collect();
    if segments.is_empty() {
        segments.push(raw.trim());
    }
    // Surname: first token of the first segment, letters only.
    let first_segment = segments.first().copied().unwrap_or("");
    let surname = first_segment
        .split_whitespace()
        .next()
        .map(|tok| {
            tok.trim_matches(|c: char| !c.is_alphabetic())
                .to_lowercase()
        })
        .filter(|s| !s.is_empty());

    // Segment containing the year (index), for source/title extraction.
    let year_segment_idx = year.and_then(|y| {
        let needle = y.to_string();
        segments.iter().position(|s| s.contains(&needle))
    });

    let source = year_segment_idx.and_then(|idx| {
        segments.get(idx + 1).and_then(|seg| {
            let s = seg.trim();
            let purely_numeric = s.chars().all(|c| c.is_ascii_digit() || c.is_whitespace());
            if s.is_empty() || purely_numeric {
                None
            } else {
                Some(s.to_string())
            }
        })
    });

    let title_prefix = year_segment_idx.and_then(|idx| {
        segments.get(idx + 1).map(|seg| {
            let seg = seg.trim();
            let truncated: String = seg.chars().take(80).collect();
            truncated
        })
    });

    // Volume / first page heuristic: "<vol>(<issue>):<page>" or "<vol>:<page>".
    let mut volume = None;
    let mut first_page = None;
    {
        let digit_runs: Vec<String> = raw
            .split(|c: char| !(c.is_ascii_digit() || matches!(c, '(' | ')' | ':')))
            .map(|s| s.trim().to_string())
            .filter(|s| s.chars().any(|c| c.is_ascii_digit()))
            .collect();
        for chunk in digit_runs {
            let cleaned = chunk.trim_matches(|c: char| !c.is_ascii_digit() && c != '(' && c != ')');
            if let Some((vol, rest)) = cleaned.split_once(':') {
                let vol_digits: String = vol.chars().filter(|c| c.is_ascii_digit()).collect();
                let page_digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
                if !vol_digits.is_empty() && !page_digits.is_empty() && vol_digits.len() <= 4 {
                    volume = Some(vol_digits);
                    first_page = Some(page_digits);
                    break;
                }
            }
        }
    }

    ParsedReference {
        raw: raw.to_string(),
        doi: extract_doi(raw),
        first_author_surname: surname,
        year,
        source,
        volume,
        first_page,
        title_prefix,
    }
}

/// Identity key for a parsed reference used by coupling/co-citation:
/// DOI when present, otherwise the normalized alphanumeric form of the raw
/// string (stable within a corpus).
pub fn reference_key(parsed: &ParsedReference) -> String {
    match &parsed.doi {
        Some(doi) => format!("doi:{doi}"),
        None => format!("ref:{}", title_key(&parsed.raw)),
    }
}

/// One fuzzy-match decision for a cited reference.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferenceMatch {
    pub raw_reference: String,
    /// Matched corpus paper id when the score clears the threshold.
    pub matched_paper_id: Option<String>,
    pub score: f64,
    pub strategy: String,
}

fn surname_of_name(name: &str) -> String {
    // "Smith, Jane" / "Jane Smith" both reduce to the alphabetic token that
    // appears first before a comma or last overall for matching purposes:
    // we take the token before the first comma when present, else the last.
    if let Some((first, _)) = name.split_once(',') {
        let fw = first
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_matches(|c: char| !c.is_alphabetic())
            .to_lowercase();
        if !fw.is_empty() {
            return fw;
        }
    }
    name.split_whitespace()
        .last()
        .unwrap_or("")
        .trim_matches(|c: char| !c.is_alphabetic())
        .to_lowercase()
}

/// Match every cited-reference string against the corpus.
///
/// Blocking: first-author surname (+ year within ±`year_tolerance`).
/// Scoring: DOI identity = 1.0; otherwise weighted combination of title
/// similarity (Jaro-Winkler of normalized paper title vs the reference's
/// title-ish normalized text), year proximity, and source containment.
/// Below-threshold candidates stay unmatched (reported, not forced).
pub fn match_cited_references(
    papers: &[PaperRecord],
    threshold: f64,
    year_tolerance: i32,
    token: &CancellationToken,
) -> Result<Vec<ReferenceMatch>> {
    // Blocking index: surname -> paper indices.
    let mut by_surname: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut by_doi: BTreeMap<String, usize> = BTreeMap::new();
    for (i, paper) in papers.iter().enumerate() {
        if let Some(first) = paper.authors.first() {
            let key = surname_of_name(first);
            if !key.is_empty() {
                by_surname.entry(key).or_default().push(i);
            }
        }
        if let Some(doi) = &paper.doi {
            by_doi.insert(doi.clone(), i);
        }
    }

    let mut out = Vec::new();
    for (idx, paper) in papers.iter().enumerate() {
        if idx % 256 == 0 {
            token.check()?;
        }
        for raw in &paper.references {
            token.check()?;
            let parsed = parse_reference(raw);
            if let Some(doi) = &parsed.doi {
                if let Some(&hit) = by_doi.get(doi) {
                    out.push(ReferenceMatch {
                        raw_reference: raw.clone(),
                        matched_paper_id: Some(papers[hit].id.clone()),
                        score: 1.0,
                        strategy: "doi-exact".to_string(),
                    });
                    continue;
                }
            }
            let mut best: Option<(usize, f64)> = None;
            if let Some(surname) = &parsed.first_author_surname {
                if let Some(candidates) = by_surname.get(surname) {
                    let ref_title_key = title_key(
                        &parsed
                            .title_prefix
                            .clone()
                            .unwrap_or_else(|| parsed.raw.clone()),
                    );
                    for &ci in candidates {
                        let cand = &papers[ci];
                        let year_points = match (parsed.year, cand.publication_year) {
                            (Some(a), Some(b)) if a == b => 1.0,
                            (Some(a), Some(b)) if (a - b).abs() <= year_tolerance => 0.5,
                            (Some(_), Some(_)) => 0.0,
                            _ => 0.3,
                        };
                        let title_points = match &cand.title {
                            Some(t) => jaro_winkler(&ref_title_key, &title_key(t)).clamp(0.0, 1.0),
                            None => 0.0,
                        };
                        let source_points = match (&parsed.source, &cand.source) {
                            (Some(rs), Some(cs)) => {
                                let (rk, ck) = (title_key(rs), title_key(cs));
                                if !rk.is_empty() && (ck.contains(&rk) || rk.contains(&ck)) {
                                    1.0
                                } else if !rk.is_empty() && !ck.is_empty() {
                                    jaro_winkler(&rk, &ck)
                                } else {
                                    0.0
                                }
                            }
                            _ => 0.0,
                        };
                        let score = 0.55 * title_points + 0.25 * year_points + 0.20 * source_points;
                        match best {
                            Some((_, bs)) if bs >= score => {}
                            _ => best = Some((ci, score)),
                        }
                    }
                }
            }
            match best {
                Some((ci, score)) if score >= threshold => out.push(ReferenceMatch {
                    raw_reference: raw.clone(),
                    matched_paper_id: Some(papers[ci].id.clone()),
                    score,
                    strategy: "fuzzy-components".to_string(),
                }),
                Some((_, score)) => out.push(ReferenceMatch {
                    raw_reference: raw.clone(),
                    matched_paper_id: None,
                    score,
                    strategy: "below-threshold".to_string(),
                }),
                None => out.push(ReferenceMatch {
                    raw_reference: raw.clone(),
                    matched_paper_id: None,
                    score: 0.0,
                    strategy: "no-candidate".to_string(),
                }),
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_components() {
        let raw = "Smith, Jane (2020). Deep learning methods. Journal of Nets 4(2):101-110. doi:10.1000/ABC123";
        let p = parse_reference(raw);
        assert_eq!(p.doi.as_deref(), Some("10.1000/abc123"));
        assert_eq!(p.year, Some(2020));
        assert_eq!(p.first_author_surname.as_deref(), Some("smith"));
    }

    #[test]
    fn fuzzy_match_finds_paper() {
        let mut paper = PaperRecord::new("p1");
        paper.title = Some("Deep Learning Methods for Networks".to_string());
        paper.authors = vec!["Jane Smith".to_string()];
        paper.publication_year = Some(2020);
        paper.source = Some("Journal of Nets".to_string());
        let mut citing = PaperRecord::new("p2");
        citing.references = vec![
            "Smith, J. (2020). Deep learning methods for networks. Journal of Nets.".to_string(),
        ];
        let matches = match_cited_references(&[paper, citing], 0.6, 1, &CancellationToken::new())
            .expect("match");
        assert_eq!(matches.len(), 1);
        assert_eq!(
            matches[0].matched_paper_id.as_deref(),
            Some("p1"),
            "{matches:?}"
        );
    }
}
