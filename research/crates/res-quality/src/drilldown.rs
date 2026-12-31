//! X-02 — evidence drill-down: from a UI click source to the source
//! documents with highlighted match offsets (character indices).

use res_qualviz::QualSegment;

/// Minimal paper view for drill-down searches.
#[derive(Debug, Clone, PartialEq)]
pub struct CorpusPaper {
    pub id: String,
    pub title: String,
    pub abstract_text: Option<String>,
    pub year: Option<i64>,
    pub cited_by_count: i64,
    pub cluster_id: Option<String>,
    pub issn: Option<String>,
    pub venue_name: Option<String>,
}

/// A UI click source that can be drilled down into evidence.
#[derive(Debug, Clone, PartialEq)]
pub enum EvidenceQuery {
    /// Bibliographic coupling / co-word edge between two terms.
    NetworkEdge { term_a: String, term_b: String },
    /// A cluster (co-citation, bibliographic coupling, keyword...).
    Cluster { cluster_id: String },
    /// An RPYS peak year.
    RpysPeak { year: i64 },
    /// A code-matrix cell (`row_key` = paper id for document rows, or
    /// a year string for year rows).
    CodeMatrixCell { row_key: String, code_id: String },
    /// A burst term over a year window.
    BurstTerm {
        term: String,
        start_year: i64,
        end_year: i64,
    },
    /// A local-venue watchlist badge (ISSN or venue name).
    VenueBadge { issn_or_name: String },
}

/// One evidence document with highlighted character offsets
/// (`(char_start, char_end)` into title/abstract text).
#[derive(Debug, Clone, PartialEq)]
pub struct EvidenceItem {
    pub paper_id: String,
    pub title: String,
    pub year: Option<i64>,
    pub cited_by_count: i64,
    pub highlights: Vec<(usize, usize)>,
}

fn lower_chars(text: &str) -> Vec<char> {
    text.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

/// All case-insensitive occurrences of `term` in `text`, as char offsets.
pub fn find_offsets(text: &str, term: &str) -> Vec<(usize, usize)> {
    let hay = lower_chars(text);
    let needle = lower_chars(term);
    if needle.is_empty() || needle.len() > hay.len() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        if hay[i..i + needle.len()] == needle[..] {
            out.push((i, i + needle.len()));
            i += needle.len().max(1);
        } else {
            i += 1;
        }
    }
    out
}

fn contains_term(text: &str, term: &str) -> bool {
    !find_offsets(text, term).is_empty()
}

fn paper_texts(paper: &CorpusPaper) -> Vec<&str> {
    match &paper.abstract_text {
        Some(abs) => vec![paper.title.as_str(), abs.as_str()],
        None => vec![paper.title.as_str()],
    }
}

fn highlights_for(paper: &CorpusPaper, terms: &[&str]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for text in paper_texts(paper) {
        for term in terms {
            out.extend(find_offsets(text, term));
        }
    }
    out
}

fn make_item(paper: &CorpusPaper, highlights: Vec<(usize, usize)>) -> EvidenceItem {
    EvidenceItem {
        paper_id: paper.id.clone(),
        title: paper.title.clone(),
        year: paper.year,
        cited_by_count: paper.cited_by_count,
        highlights,
    }
}

/// Resolve a drill-down query to evidence documents, ordered by
/// citations (desc), then year (desc), then id (asc).
pub fn drill_down(
    papers: &[CorpusPaper],
    segments: &[QualSegment],
    query: &EvidenceQuery,
) -> Vec<EvidenceItem> {
    let mut items: Vec<EvidenceItem> = Vec::new();
    match query {
        EvidenceQuery::NetworkEdge { term_a, term_b } => {
            for paper in papers {
                let texts = paper_texts(paper);
                let has_a = texts.iter().any(|t| contains_term(t, term_a));
                let has_b = texts.iter().any(|t| contains_term(t, term_b));
                if has_a && has_b {
                    items.push(make_item(
                        paper,
                        highlights_for(paper, &[term_a.as_str(), term_b.as_str()]),
                    ));
                }
            }
        }
        EvidenceQuery::Cluster { cluster_id } => {
            for paper in papers {
                if paper.cluster_id.as_deref() == Some(cluster_id.as_str()) {
                    items.push(make_item(paper, Vec::new()));
                }
            }
        }
        EvidenceQuery::RpysPeak { year } => {
            for paper in papers {
                if paper.year == Some(*year) {
                    items.push(make_item(paper, Vec::new()));
                }
            }
        }
        EvidenceQuery::CodeMatrixCell { row_key, code_id } => {
            let by_id: std::collections::BTreeMap<&str, &CorpusPaper> =
                papers.iter().map(|p| (p.id.as_str(), p)).collect();
            let mut seen: Vec<String> = Vec::new();
            for seg in segments {
                if seg.code_id != *code_id {
                    continue;
                }
                // row_key is a paper id (Document dim) or a year (Year dim).
                let matches = seg.paper_id == *row_key
                    || by_id
                        .get(seg.paper_id.as_str())
                        .and_then(|p| p.year)
                        .is_some_and(|y| y.to_string() == *row_key);
                if matches && !seen.contains(&seg.paper_id) {
                    seen.push(seg.paper_id.clone());
                    if let Some(paper) = by_id.get(seg.paper_id.as_str()) {
                        let highlights = vec![(seg.char_start, seg.char_end)];
                        items.push(make_item(paper, highlights));
                    }
                }
            }
        }
        EvidenceQuery::BurstTerm {
            term,
            start_year,
            end_year,
        } => {
            for paper in papers {
                let in_window = paper
                    .year
                    .is_some_and(|y| y >= *start_year && y <= *end_year);
                if in_window && !highlights_for(paper, &[term.as_str()]).is_empty() {
                    items.push(make_item(paper, highlights_for(paper, &[term.as_str()])));
                }
            }
        }
        EvidenceQuery::VenueBadge { issn_or_name } => {
            let needle = issn_or_name.trim().to_ascii_lowercase();
            let needle_norm: String = needle.chars().filter(|c| *c != '-').collect();
            for paper in papers {
                let issn_hit = paper.issn.as_deref().is_some_and(|issn| {
                    let norm: String = issn
                        .trim()
                        .to_ascii_lowercase()
                        .chars()
                        .filter(|c| *c != '-')
                        .collect();
                    norm == needle_norm
                });
                let name_hit = paper
                    .venue_name
                    .as_deref()
                    .is_some_and(|name| name.to_ascii_lowercase().contains(&needle));
                if issn_hit || name_hit {
                    items.push(make_item(paper, Vec::new()));
                }
            }
        }
    }
    items.sort_by(|a, b| {
        b.cited_by_count
            .cmp(&a.cited_by_count)
            .then_with(|| b.year.cmp(&a.year))
            .then_with(|| a.paper_id.cmp(&b.paper_id))
    });
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(id: &str, title: &str, abs: &str, year: i64, cited: i64) -> CorpusPaper {
        CorpusPaper {
            id: id.to_string(),
            title: title.to_string(),
            abstract_text: Some(abs.to_string()),
            year: Some(year),
            cited_by_count: cited,
            cluster_id: Some("c1".to_string()),
            issn: Some("1234-5678".to_string()),
            venue_name: Some("Journal of Learning".to_string()),
        }
    }

    #[test]
    fn network_edge_requires_both_terms() {
        let papers = vec![
            paper(
                "p1",
                "Machine learning in schools",
                "Deep learning pedagogy",
                2023,
                10,
            ),
            paper("p2", "Machine learning basics", "An introduction", 2022, 99),
        ];
        let items = drill_down(
            &papers,
            &[],
            &EvidenceQuery::NetworkEdge {
                term_a: "machine learning".to_string(),
                term_b: "deep learning".to_string(),
            },
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].paper_id, "p1");
        assert!(!items[0].highlights.is_empty());
    }

    #[test]
    fn cluster_and_peak_and_badge() {
        let papers = vec![
            paper("p1", "A", "x", 2023, 1),
            paper("p2", "B", "burst term here", 2020, 50),
        ];
        let cluster = drill_down(
            &papers,
            &[],
            &EvidenceQuery::Cluster {
                cluster_id: "c1".to_string(),
            },
        );
        assert_eq!(cluster.len(), 2);
        // Citations order: p2 (50) first.
        assert_eq!(cluster[0].paper_id, "p2");
        let peak = drill_down(&papers, &[], &EvidenceQuery::RpysPeak { year: 2023 });
        assert_eq!(peak.len(), 1);
        assert_eq!(peak[0].paper_id, "p1");
        let badge = drill_down(
            &papers,
            &[],
            &EvidenceQuery::VenueBadge {
                issn_or_name: "12345678".to_string(),
            },
        );
        assert_eq!(badge.len(), 2);
        let burst = drill_down(
            &papers,
            &[],
            &EvidenceQuery::BurstTerm {
                term: "burst".to_string(),
                start_year: 2019,
                end_year: 2021,
            },
        );
        assert_eq!(burst.len(), 1);
        assert_eq!(burst[0].paper_id, "p2");
        assert_eq!(burst[0].highlights, vec![(0, 5)]);
    }

    #[test]
    fn code_matrix_cell_uses_segments() {
        let papers = vec![paper("p1", "A", "x", 2024, 3)];
        let segments = vec![QualSegment {
            id: "s1".to_string(),
            paper_id: "p1".to_string(),
            code_id: "CODE1".to_string(),
            source_field: "abstract".to_string(),
            char_start: 4,
            char_end: 9,
            excerpt_text: "hello".to_string(),
        }];
        let items = drill_down(
            &papers,
            &segments,
            &EvidenceQuery::CodeMatrixCell {
                row_key: "p1".to_string(),
                code_id: "CODE1".to_string(),
            },
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].highlights, vec![(4, 9)]);
        let by_year = drill_down(
            &papers,
            &segments,
            &EvidenceQuery::CodeMatrixCell {
                row_key: "2024".to_string(),
                code_id: "CODE1".to_string(),
            },
        );
        assert_eq!(by_year.len(), 1);
    }

    #[test]
    fn offsets_are_char_based_case_insensitive() {
        // 'é' is one char (two bytes): offsets count chars, not bytes.
        let hits = find_offsets("Café Machine café", "CAFÉ");
        assert_eq!(hits, vec![(0, 4), (13, 17)]);
    }
}
