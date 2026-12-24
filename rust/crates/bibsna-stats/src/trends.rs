//! Trend-topic ranking from term occurrence years.
//! See `docs/algorithms.md` §16.
//!
//! Ranking is recency-dominant and fully documented: the "recent"
//! window is the last three corpus years, and
//! `score = recent_count + 0.05 * total_count`. Ties break toward
//! higher recent count, then lexicographic term order.

use bibsna_model::PaperRecord;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One ranked trend topic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrendTopic {
    pub term: String,
    pub total: usize,
    /// Occurrences inside the recent window (last 3 corpus years).
    pub recent_count: usize,
    pub first_year: i32,
    pub last_year: i32,
    pub median_year: f64,
    pub score: f64,
}

fn median_year(years: &[i32]) -> f64 {
    if years.is_empty() {
        return 0.0;
    }
    let mut sorted = years.to_vec();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid] as f64
    } else {
        (sorted[mid - 1] as f64 + sorted[mid] as f64) / 2.0
    }
}

/// Rank trend topics. `top_n == 0` returns all qualifying topics.
pub fn trend_topics(
    term_years: &[(String, Vec<i32>)],
    corpus_end_year: i32,
    top_n: usize,
    min_total: usize,
) -> Vec<TrendTopic> {
    let recent_from = corpus_end_year - 2;
    let mut topics: Vec<TrendTopic> = term_years
        .iter()
        .filter(|(_, years)| years.len() >= min_total && !years.is_empty())
        .map(|(term, years)| {
            let recent = years.iter().filter(|&&y| y >= recent_from).count();
            TrendTopic {
                term: term.clone(),
                total: years.len(),
                recent_count: recent,
                first_year: *years.iter().min().expect("non-empty"),
                last_year: *years.iter().max().expect("non-empty"),
                median_year: median_year(years),
                score: recent as f64 + 0.05 * years.len() as f64,
            }
        })
        .collect();
    topics.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.recent_count.cmp(&a.recent_count))
            .then_with(|| a.term.cmp(&b.term))
    });
    if top_n > 0 {
        topics.truncate(top_n);
    }
    topics
}

/// Collect occurrence years per term from a corpus using `extract`.
pub fn collect_term_years(
    papers: &[PaperRecord],
    extract: impl Fn(&PaperRecord) -> Vec<String>,
) -> Vec<(String, Vec<i32>)> {
    let mut map: BTreeMap<String, Vec<i32>> = BTreeMap::new();
    for p in papers {
        let Some(year) = p.publication_year else {
            continue;
        };
        for term in extract(p) {
            map.entry(term).or_default().push(year);
        }
    }
    map.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_terms_rank_first() {
        let data: Vec<(String, Vec<i32>)> = vec![
            (
                "old-topic".to_string(),
                vec![2001, 2002, 2003, 2004, 2005, 2006, 2007, 2008, 2009, 2010],
            ),
            (
                "crispr".to_string(),
                vec![2022, 2023, 2023, 2024, 2024, 2024],
            ),
            ("mid".to_string(), vec![2015, 2016, 2017]),
        ];
        let ranked = trend_topics(&data, 2024, 10, 1);
        assert_eq!(ranked[0].term, "crispr");
        assert_eq!(ranked[0].recent_count, 6);
        assert_eq!(ranked[0].first_year, 2022);
        assert_eq!(ranked[0].last_year, 2024);
        // median of [2022,2023,2023,2024,2024,2024] = (2023+2024)/2
        assert!((ranked[0].median_year - 2023.5).abs() < 1e-12);
        let top1 = trend_topics(&data, 2024, 1, 1);
        assert_eq!(top1.len(), 1);
        assert_eq!(top1[0].term, "crispr");
    }

    #[test]
    fn min_total_filter() {
        let data: Vec<(String, Vec<i32>)> = vec![
            ("rare".to_string(), vec![2024, 2024]),
            ("common".to_string(), vec![2020, 2021, 2022, 2023]),
        ];
        let ranked = trend_topics(&data, 2024, 0, 3);
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].term, "common");
    }

    #[test]
    fn collect_from_papers() {
        let mk = |id: &str, year: Option<i32>| {
            let mut p = PaperRecord::new(id);
            p.publication_year = year;
            p.author_keywords = vec!["ai".to_string(), "ml".to_string()];
            p
        };
        let papers = vec![mk("a", Some(2020)), mk("b", Some(2021)), mk("c", None)];
        let collected = collect_term_years(&papers, |p| p.author_keywords.clone());
        let ai = collected.iter().find(|(t, _)| t == "ai").expect("ai");
        assert_eq!(ai.1, vec![2020, 2021]);
    }
}
