//! Publication indices: h-index, g-index, m-index (Hirsch 2005; Egghe
//! 2006). See `docs/algorithms.md` §16.

use bibsna_model::PaperRecord;

/// Hirsch h-index of a citation-count multiset.
pub fn h_index(citations: &[u64]) -> u64 {
    let mut sorted: Vec<u64> = citations.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    let mut h = 0u64;
    for (i, &c) in sorted.iter().enumerate() {
        if c >= (i as u64) + 1 {
            h = (i as u64) + 1;
        } else {
            break;
        }
    }
    h
}

/// Egghe g-index: largest g such that the top g papers jointly hold at
/// least g² citations.
pub fn g_index(citations: &[u64]) -> u64 {
    let mut sorted: Vec<u64> = citations.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    let mut g = 0u64;
    let mut cumulative: u64 = 0;
    for (i, &c) in sorted.iter().enumerate() {
        cumulative += c;
        let rank = (i as u64) + 1;
        if cumulative >= rank * rank {
            g = rank;
        }
    }
    g
}

/// m-index = h / years-active. `None` when the active span is unknown.
pub fn m_index(h: u64, years_active: u32) -> Option<f64> {
    if years_active == 0 {
        None
    } else {
        Some(h as f64 / years_active as f64)
    }
}

fn citations_of(papers: &[PaperRecord]) -> Vec<u64> {
    papers
        .iter()
        .map(|p| p.cited_by_count.map(|c| c.max(0) as u64).unwrap_or(0))
        .collect()
}

/// Publication indices bundle for a paper set.
#[derive(Debug, Clone, PartialEq)]
pub struct PublicationIndices {
    pub publications: usize,
    pub total_citations: u64,
    pub h_index: u64,
    pub g_index: u64,
    /// `None` when no publication year is known (never fabricated).
    pub m_index: Option<f64>,
    pub first_year: Option<i32>,
    pub last_year: Option<i32>,
    pub years_active: u32,
}

/// Compute indices for an arbitrary paper set.
pub fn publication_indices(papers: &[PaperRecord], current_year: i32) -> PublicationIndices {
    let citations = citations_of(papers);
    let h = h_index(&citations);
    let g = g_index(&citations);
    let years: Vec<i32> = papers.iter().filter_map(|p| p.publication_year).collect();
    let first = years.iter().copied().min();
    let last = years.iter().copied().max();
    let years_active = match first {
        Some(f) => (current_year - f + 1).max(1) as u32,
        None => 0,
    };
    PublicationIndices {
        publications: papers.len(),
        total_citations: citations.iter().sum(),
        h_index: h,
        g_index: g,
        m_index: m_index(h, years_active),
        first_year: first,
        last_year: last,
        years_active,
    }
}

/// Indices restricted to papers authored by `author` (exact name match).
pub fn indices_for_author(
    papers: &[PaperRecord],
    author: &str,
    current_year: i32,
) -> PublicationIndices {
    let subset: Vec<PaperRecord> = papers
        .iter()
        .filter(|p| p.authors.iter().any(|a| a == author))
        .cloned()
        .collect();
    publication_indices(&subset, current_year)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(id: &str, citations: i64, year: Option<i32>, authors: &[&str]) -> PaperRecord {
        let mut p = PaperRecord::new(id);
        p.cited_by_count = Some(citations);
        p.publication_year = year;
        p.authors = authors.iter().map(|s| s.to_string()).collect();
        p
    }

    #[test]
    fn h_and_g_classic() {
        // Hirsch's canonical example shape: 10, 8, 5, 4, 3 -> h = 4.
        assert_eq!(h_index(&[10, 8, 5, 4, 3]), 4);
        // cumulative 10, 18, 23, 27, 30 vs squares 1, 4, 9, 16, 25 -> g = 5.
        assert_eq!(g_index(&[10, 8, 5, 4, 3]), 5);
        assert_eq!(h_index(&[]), 0);
        assert_eq!(g_index(&[0, 0, 0]), 0);
        assert_eq!(h_index(&[1]), 1);
        assert_eq!(h_index(&[100]), 1);
        assert_eq!(g_index(&[100]), 1);
    }

    #[test]
    fn h_index_order_independent() {
        assert_eq!(h_index(&[4, 10, 3, 8, 5]), 4);
        assert_eq!(g_index(&[3, 5, 10, 4, 8]), 5);
    }

    #[test]
    fn bundle_and_author_filter() {
        let papers = vec![
            paper("p1", 10, Some(2020), &["Ada"]),
            paper("p2", 8, Some(2021), &["Ada", "Ben"]),
            paper("p3", 5, Some(2022), &["Ben"]),
            paper("p4", 4, Some(2023), &["Ada"]),
            paper("p5", 3, Some(2024), &["Ben"]),
        ];
        let all = publication_indices(&papers, 2024);
        assert_eq!(all.h_index, 4);
        assert_eq!(all.total_citations, 30);
        assert_eq!(all.first_year, Some(2020));
        assert_eq!(all.years_active, 5);
        let m = all.m_index.expect("m");
        assert!((m - 0.8).abs() < 1e-12);

        let ada = indices_for_author(&papers, "Ada", 2024);
        assert_eq!(ada.publications, 3);
        assert_eq!(ada.h_index, 3);

        let none = indices_for_author(&papers, "Nobody", 2024);
        assert_eq!(none.publications, 0);
        assert_eq!(none.h_index, 0);
    }

    #[test]
    fn m_index_undefined_without_years() {
        let papers = vec![paper("p1", 5, None, &["Ada"])];
        let idx = publication_indices(&papers, 2024);
        assert_eq!(idx.m_index, None);
        assert_eq!(idx.first_year, None);
    }
}
