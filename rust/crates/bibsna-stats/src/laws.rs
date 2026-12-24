//! Bradford's law of scattering and Lotka's law of author productivity.
//! See `docs/algorithms.md` §16.

use crate::error::{Result, StatsError};
use bibsna_model::PaperRecord;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Per-source article/citation totals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceProductivity {
    pub source: String,
    pub articles: usize,
    pub citations: u64,
}

/// One Bradford zone (sources contributing roughly one third of articles).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BradfordZone {
    /// 1-based zone number.
    pub zone: usize,
    pub sources: Vec<String>,
    pub articles: usize,
    pub cumulative_articles: usize,
}

/// Bradford scattering result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BradfordResult {
    pub ranked_sources: Vec<SourceProductivity>,
    pub zones: Vec<BradfordZone>,
    /// Sources in zone 1 (the "core").
    pub core_sources: Vec<String>,
    /// Mean ratio of successive zone source counts; `None` with < 2 zones.
    pub multiplier: Option<f64>,
    pub unknown_source_articles: usize,
}

/// Bradford analysis over a corpus. Papers without a source are grouped
/// under `"(unknown source)"` so no article is silently dropped.
pub fn bradford(papers: &[PaperRecord]) -> Result<BradfordResult> {
    if papers.is_empty() {
        return Err(StatsError::InsufficientData(
            "bradford requires at least one paper".to_string(),
        ));
    }
    let mut groups: BTreeMap<String, (usize, u64)> = BTreeMap::new();
    let mut unknown = 0usize;
    for p in papers {
        let key = match &p.source {
            Some(s) if !s.trim().is_empty() => s.clone(),
            _ => {
                unknown += 1;
                "(unknown source)".to_string()
            }
        };
        let entry = groups.entry(key).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += p.cited_by_count.map(|c| c.max(0) as u64).unwrap_or(0);
    }
    let mut ranked: Vec<SourceProductivity> = groups
        .into_iter()
        .map(|(source, (articles, citations))| SourceProductivity {
            source,
            articles,
            citations,
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.articles
            .cmp(&a.articles)
            .then_with(|| b.citations.cmp(&a.citations))
            .then_with(|| a.source.cmp(&b.source))
    });

    let total = ranked.iter().map(|s| s.articles).sum::<usize>() as f64;
    let mut zones: Vec<BradfordZone> = Vec::new();
    let mut current_sources: Vec<String> = Vec::new();
    let mut current_articles = 0usize;
    let mut cumulative = 0usize;
    let mut zone_no = 1usize;
    for src in &ranked {
        current_sources.push(src.source.clone());
        current_articles += src.articles;
        cumulative += src.articles;
        let boundary = zone_no as f64 * total / 3.0;
        if (cumulative as f64) >= boundary && zone_no < 3 {
            zones.push(BradfordZone {
                zone: zone_no,
                sources: std::mem::take(&mut current_sources),
                articles: current_articles,
                cumulative_articles: cumulative,
            });
            current_articles = 0;
            zone_no += 1;
        }
    }
    if !current_sources.is_empty() {
        zones.push(BradfordZone {
            zone: zone_no,
            sources: current_sources,
            articles: current_articles,
            cumulative_articles: cumulative,
        });
    }
    let multiplier = if zones.len() >= 2 {
        let ratios: Vec<f64> = zones
            .windows(2)
            .map(|w| w[1].sources.len() as f64 / w[0].sources.len().max(1) as f64)
            .collect();
        Some(ratios.iter().sum::<f64>() / ratios.len() as f64)
    } else {
        None
    };
    let core_sources = zones
        .first()
        .map(|z| z.sources.clone())
        .unwrap_or_default();
    Ok(BradfordResult {
        ranked_sources: ranked,
        zones,
        core_sources,
        multiplier,
        unknown_source_articles: unknown,
    })
}

/// Authors ranked by publication count (descending; name tie-break).
pub fn author_productivity(papers: &[PaperRecord]) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for p in papers {
        for a in &p.authors {
            *counts.entry(a.clone()).or_insert(0) += 1;
        }
    }
    let mut out: Vec<(String, usize)> = counts.into_iter().collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

/// One Lotka frequency row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LotkaEntry {
    pub papers_per_author: u64,
    pub authors: usize,
    pub theoretical_authors: f64,
}

/// Lotka fit result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LotkaResult {
    /// Fitted exponent n (frequency proportional to x^-n).
    pub exponent: f64,
    pub entries: Vec<LotkaEntry>,
    pub author_count: usize,
}

/// Lotka's law from per-author publication counts. The exponent comes
/// from a least-squares fit of ln f(x) = ln C − n·ln x over observed
/// frequencies; theoretical counts are normalized to the author total.
pub fn lotka_from_counts(counts: &[usize]) -> Result<LotkaResult> {
    if counts.is_empty() {
        return Err(StatsError::InsufficientData(
            "lotka requires at least one author".to_string(),
        ));
    }
    let mut freq: BTreeMap<u64, usize> = BTreeMap::new();
    for &c in counts {
        if c > 0 {
            *freq.entry(c as u64).or_insert(0) += 1;
        }
    }
    if freq.len() < 2 {
        return Err(StatsError::InsufficientData(
            "lotka requires at least two distinct productivity levels".to_string(),
        ));
    }
    // Least-squares slope of ln f vs ln x.
    let points: Vec<(f64, f64)> = freq
        .iter()
        .map(|(&x, &f)| ((x as f64).ln(), (f as f64).ln()))
        .collect();
    let n = points.len() as f64;
    let mx = points.iter().map(|p| p.0).sum::<f64>() / n;
    let my = points.iter().map(|p| p.1).sum::<f64>() / n;
    let mut cov = 0.0f64;
    let mut var = 0.0f64;
    for &(x, y) in &points {
        cov += (x - mx) * (y - my);
        var += (x - mx) * (x - mx);
    }
    if var <= 0.0 {
        return Err(StatsError::InsufficientData(
            "lotka fit degenerate (zero variance)".to_string(),
        ));
    }
    let exponent = -(cov / var);
    let total_authors: usize = counts.iter().filter(|&&c| c > 0).count();
    let max_x = *freq.keys().max().unwrap_or(&1);
    let norm: f64 = (1..=max_x).map(|x| (x as f64).powf(-exponent)).sum();
    let mut entries = Vec::new();
    for x in 1..=max_x {
        let observed = freq.get(&x).copied().unwrap_or(0);
        let theoretical = if norm > 0.0 {
            total_authors as f64 * (x as f64).powf(-exponent) / norm
        } else {
            0.0
        };
        entries.push(LotkaEntry {
            papers_per_author: x,
            authors: observed,
            theoretical_authors: theoretical,
        });
    }
    Ok(LotkaResult {
        exponent,
        entries,
        author_count: total_authors,
    })
}

/// Lotka's law over a corpus (productivities computed internally).
pub fn lotka(papers: &[PaperRecord]) -> Result<LotkaResult> {
    let counts: Vec<usize> = author_productivity(papers)
        .into_iter()
        .map(|(_, c)| c)
        .collect();
    lotka_from_counts(&counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(id: &str, source: Option<&str>, citations: i64, authors: &[&str]) -> PaperRecord {
        let mut p = PaperRecord::new(id);
        p.source = source.map(|s| s.to_string());
        p.cited_by_count = Some(citations);
        p.authors = authors.iter().map(|s| s.to_string()).collect();
        p
    }

    #[test]
    fn bradford_zones_ranked() {
        // Journal A: 9 articles, B: 6, C: 3, D: 3, E: 3, F: 3, ... total 27.
        let mut papers = Vec::new();
        let plan = [("A", 9), ("B", 6), ("C", 3), ("D", 3), ("E", 3), ("F", 3)];
        let mut seq = 0;
        for (src, n) in plan {
            for _ in 0..n {
                seq += 1;
                papers.push(paper(&format!("p{seq}"), Some(src), 1, &[]));
            }
        }
        let r = bradford(&papers).expect("bradford");
        assert_eq!(r.ranked_sources[0].source, "A");
        assert_eq!(r.ranked_sources[0].articles, 9);
        // Zone 1 ends at cumulative >= 9 -> source A alone.
        assert_eq!(r.core_sources, vec!["A".to_string()]);
        assert!(r.zones.len() >= 2);
        let total_zone_articles: usize = r.zones.iter().map(|z| z.articles).sum();
        assert_eq!(total_zone_articles, 27);
    }

    #[test]
    fn bradford_unknown_source_grouped() {
        let papers = vec![
            paper("p1", Some("A"), 1, &[]),
            paper("p2", None, 1, &[]),
        ];
        let r = bradford(&papers).expect("bradford");
        assert_eq!(r.unknown_source_articles, 1);
        assert!(r.ranked_sources.iter().any(|s| s.source == "(unknown source)"));
    }

    #[test]
    fn lotka_recovers_exponent_two() {
        // Synthetic Lotka: x=1:100, 2:25, 3:11, 4:6, 5:4 authors (approx 100/x^2).
        let mut counts = Vec::new();
        for (x, f) in [(1usize, 100usize), (2, 25), (3, 11), (4, 6), (5, 4)] {
            for _ in 0..f {
                counts.push(x);
            }
        }
        let r = lotka_from_counts(&counts).expect("lotka");
        assert!((r.exponent - 2.0).abs() < 0.35, "exponent {}", r.exponent);
        assert_eq!(r.author_count, 146);
        let theo_sum: f64 = r.entries.iter().map(|e| e.theoretical_authors).sum();
        assert!((theo_sum - 146.0).abs() < 1e-6);
        assert_eq!(r.entries[0].authors, 100);
    }

    #[test]
    fn lotka_insufficient_data() {
        assert!(lotka_from_counts(&[]).is_err());
        assert!(lotka_from_counts(&[2, 2, 2]).is_err());
    }

    #[test]
    fn author_productivity_ranking() {
        let papers = vec![
            paper("p1", None, 0, &["Ada", "Ben"]),
            paper("p2", None, 0, &["Ada"]),
            paper("p3", None, 0, &["Ben", "Cid"]),
        ];
        let rank = author_productivity(&papers);
        assert_eq!(rank[0].0, "Ada");
        assert_eq!(rank[0].1, 2);
        assert_eq!(rank[1].0, "Ben");
    }
}
