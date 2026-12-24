//! Kleinberg burst detection (two-state specialization).
//! Kleinberg (2002) "Bursty and Hierarchical Structure in Streams".
//! See `docs/algorithms.md` §16.
//!
//! Model: each yearly bin count is Poisson with rate λ0 (background) or
//! λ1 = s·λ0 (burst), s > 1. λ0 is the corpus MLE (total events / bins).
//! State switching costs γ·ln(T). A Viterbi dynamic program finds the
//! minimum-cost state sequence; maximal state-1 runs are the bursts.
//! Each bin is one period unit (declare consecutive years).

use crate::error::{Result, StatsError};
use bibsna_model::PaperRecord;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One detected burst interval.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Burst {
    pub start_year: i32,
    pub end_year: i32,
    /// Events inside the interval.
    pub total_events: u64,
    /// Summed log-likelihood-ratio gain over the interval's bins.
    pub weight: f64,
}

/// Detect bursts in yearly counts. `years` must be strictly increasing
/// and aligned with `counts`.
pub fn detect_bursts(years: &[i32], counts: &[u64], scale: f64, gamma: f64) -> Result<Vec<Burst>> {
    if years.len() != counts.len() {
        return Err(StatsError::InvalidInput(
            "years and counts must have equal length".to_string(),
        ));
    }
    if !scale.is_finite() || scale <= 1.0 {
        return Err(StatsError::InvalidInput(
            "burst scale must be finite and > 1".to_string(),
        ));
    }
    if !gamma.is_finite() || gamma < 0.0 {
        return Err(StatsError::InvalidInput(
            "burst gamma must be finite and >= 0".to_string(),
        ));
    }
    if years.windows(2).any(|w| w[1] <= w[0]) {
        return Err(StatsError::InvalidInput(
            "years must be strictly increasing".to_string(),
        ));
    }
    let t_bins = counts.len();
    if t_bins == 0 {
        return Ok(Vec::new());
    }
    let total: u64 = counts.iter().sum();
    if total == 0 {
        return Ok(Vec::new());
    }
    let lambda0 = total as f64 / t_bins as f64;
    let lambda1 = scale * lambda0;
    let (ln0, ln1) = (lambda0.ln(), lambda1.ln());
    let transition = gamma * (t_bins as f64).ln();
    let emission = |c: u64, state: usize| -> f64 {
        let (lambda, ln_lambda) = if state == 0 {
            (lambda0, ln0)
        } else {
            (lambda1, ln1)
        };
        -(c as f64) * ln_lambda + lambda
    };

    // Viterbi DP. back[t][q] = previous state chosen for state q at bin t.
    let inf = f64::INFINITY;
    let mut dp_prev = [emission(counts[0], 0), inf];
    let mut back: Vec<[usize; 2]> = vec![[0, 0]];
    for &count_t in &counts[1..] {
        let mut dp_cur = [inf, inf];
        let mut back_t = [0usize, 0usize];
        for q in 0..2usize {
            // Prefer staying (p == q) on ties: evaluate q first, then 1-q,
            // and replace only on a strictly smaller cost.
            let mut best_cost = dp_prev[q] + emission(count_t, q);
            let mut best_prev = q;
            let other = 1 - q;
            let alt = dp_prev[other] + transition + emission(count_t, q);
            if alt < best_cost {
                best_cost = alt;
                best_prev = other;
            }
            dp_cur[q] = best_cost;
            back_t[q] = best_prev;
        }
        back.push(back_t);
        dp_prev = dp_cur;
    }
    let mut states = vec![0usize; t_bins];
    states[t_bins - 1] = if dp_prev[1] < dp_prev[0] { 1 } else { 0 };
    let mut current_state = states[t_bins - 1];
    let mut idx = t_bins - 1;
    while idx > 0 {
        current_state = back[idx][current_state];
        idx -= 1;
        states[idx] = current_state;
    }

    let log_ratio = ln1 - ln0;
    let mut bursts = Vec::new();
    let mut start: Option<usize> = None;
    for (t, &state) in states.iter().enumerate() {
        if state == 1 && start.is_none() {
            start = Some(t);
        }
        if (state == 0 || t == t_bins - 1) && start.is_some() {
            let s = start.expect("burst start recorded");
            let e = if state == 1 { t } else { t - 1 };
            let total_events: u64 = counts[s..=e].iter().sum();
            let weight: f64 = counts[s..=e]
                .iter()
                .map(|&c| c as f64 * log_ratio - (lambda1 - lambda0))
                .sum();
            bursts.push(Burst {
                start_year: years[s],
                end_year: years[e],
                total_events,
                weight,
            });
            start = None;
        }
    }
    Ok(bursts)
}

/// Yearly counts of papers matching `matches` over the given year axis.
pub fn counts_by_year(
    papers: &[PaperRecord],
    years: &[i32],
    matches: impl Fn(&PaperRecord) -> bool,
) -> Vec<u64> {
    let mut by_year: BTreeMap<i32, u64> = BTreeMap::new();
    for p in papers {
        if matches(p) {
            if let Some(y) = p.publication_year {
                *by_year.entry(y).or_insert(0) += 1;
            }
        }
    }
    years
        .iter()
        .map(|y| by_year.get(y).copied().unwrap_or(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_planted_burst() {
        let years: Vec<i32> = (2000..=2019).collect();
        let mut counts = vec![1u64; 20];
        counts[15] = 8; // 2015
        counts[16] = 9; // 2016
        counts[17] = 7; // 2017
        let bursts = detect_bursts(&years, &counts, 3.0, 1.0).expect("bursts");
        assert_eq!(bursts.len(), 1, "{bursts:?}");
        assert_eq!(bursts[0].start_year, 2015);
        assert_eq!(bursts[0].end_year, 2017);
        assert_eq!(bursts[0].total_events, 24);
        assert!(bursts[0].weight > 0.0);
    }

    #[test]
    fn flat_series_has_no_burst() {
        let years: Vec<i32> = (2000..=2019).collect();
        let counts = vec![2u64; 20];
        let bursts = detect_bursts(&years, &counts, 3.0, 1.0).expect("bursts");
        assert!(bursts.is_empty(), "{bursts:?}");
    }

    #[test]
    fn empty_and_zero_series() {
        assert!(detect_bursts(&[], &[], 2.0, 1.0).expect("empty").is_empty());
        let bursts = detect_bursts(&[2020, 2021], &[0, 0], 2.0, 1.0).expect("zero");
        assert!(bursts.is_empty());
    }

    #[test]
    fn validation_errors() {
        assert!(detect_bursts(&[2020], &[1, 2], 2.0, 1.0).is_err());
        assert!(detect_bursts(&[2020, 2020], &[1, 2], 2.0, 1.0).is_err());
        assert!(detect_bursts(&[2020, 2021], &[1, 2], 1.0, 1.0).is_err());
        assert!(detect_bursts(&[2020, 2021], &[1, 2], 2.0, -1.0).is_err());
    }

    #[test]
    fn counts_by_year_helper() {
        let mk = |id: &str, year: i32, kw: &str| {
            let mut p = PaperRecord::new(id);
            p.publication_year = Some(year);
            p.author_keywords = vec![kw.to_string()];
            p
        };
        let papers = vec![
            mk("a", 2020, "ai"),
            mk("b", 2020, "ai"),
            mk("c", 2021, "bio"),
        ];
        let counts = counts_by_year(&papers, &[2020, 2021, 2022], |p| {
            p.author_keywords.iter().any(|k| k == "ai")
        });
        assert_eq!(counts, vec![2, 0, 0]);
    }
}
