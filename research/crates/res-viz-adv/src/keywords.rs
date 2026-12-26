//! Keyword and term dynamics (spec T3-13).
//!
//! * **Word growth:** per-year document counts of each term, plus the running
//!   cumulative total.
//! * **Trend topics:** quartiles (Q1, median, Q3) of each term's yearly counts,
//!   with linear interpolation, and the total frequency for marker size.
//! * **Word cloud:** Archimedean spiral placement with a coarse occupancy grid,
//!   so labels never overlap. Deterministic: heavier words are placed first.

#![allow(clippy::needless_range_loop)]

use crate::{VizError, VizResult, palette};
use res_svg::SvgDoc;
use std::collections::{BTreeMap, BTreeSet};

/// Largest year span accepted for growth curves.
pub const MAX_SPAN: i32 = 200;

/// Growth series for a set of terms over a common year axis.
#[derive(Debug, Clone, PartialEq)]
pub struct Growth {
    /// Consecutive years from the first to the last record (inclusive).
    pub years: Vec<i32>,
    /// Terms, in input order.
    pub terms: Vec<String>,
    /// `yearly[t][y]`: number of documents with term `t` in year `years[y]`.
    pub yearly: Vec<Vec<u64>>,
    /// `cumulative[t][y]`: running total of `yearly[t]` up to year `y`.
    pub cumulative: Vec<Vec<u64>>,
}

/// Trend row for one term.
#[derive(Debug, Clone, PartialEq)]
pub struct Trend {
    /// The term.
    pub term: String,
    /// First quartile of the yearly counts.
    pub q1: f64,
    /// Median of the yearly counts.
    pub median: f64,
    /// Third quartile of the yearly counts.
    pub q3: f64,
    /// Total documents containing the term.
    pub frequency: u64,
}

/// A word placed in the cloud (top-left corner in SVG user units).
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The word.
    pub term: String,
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Font size.
    pub size: f64,
}

/// Each document contributes at most once per term.
pub fn growth(docs: &[(i32, Vec<String>)], terms: &[String]) -> VizResult<Growth> {
    if docs.is_empty() {
        return Err(VizError::InvalidInput("no documents".into()));
    }
    if terms.is_empty() {
        return Err(VizError::InvalidInput("no terms".into()));
    }
    let unique: BTreeSet<&String> = terms.iter().collect();
    if unique.len() != terms.len() {
        return Err(VizError::InvalidInput("duplicate terms".into()));
    }
    let first = docs.iter().map(|d| d.0).min().unwrap_or(0);
    let last = docs.iter().map(|d| d.0).max().unwrap_or(first);
    if last - first + 1 > MAX_SPAN {
        return Err(VizError::InvalidInput(format!(
            "year span exceeds {MAX_SPAN} years"
        )));
    }
    let years: Vec<i32> = (first..=last).collect();
    let index: BTreeMap<&str, usize> = terms
        .iter()
        .enumerate()
        .map(|(i, t)| (t.as_str(), i))
        .collect();
    let mut yearly = vec![vec![0u64; years.len()]; terms.len()];
    for (year, words) in docs {
        let y = (year - first) as usize;
        let seen: BTreeSet<&str> = words.iter().map(String::as_str).collect();
        for word in seen {
            if let Some(&t) = index.get(word) {
                yearly[t][y] += 1;
            }
        }
    }
    let cumulative: Vec<Vec<u64>> = yearly
        .iter()
        .map(|row| {
            row.iter()
                .scan(0u64, |acc, v| {
                    *acc += v;
                    Some(*acc)
                })
                .collect::<Vec<u64>>()
        })
        .collect();
    Ok(Growth {
        years,
        terms: terms.to_vec(),
        yearly,
        cumulative,
    })
}

/// Linear-interpolation quantile of a sorted, non-empty slice.
fn quantile(sorted: &[f64], p: f64) -> f64 {
    let pos = p * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] + (sorted[hi] - sorted[lo]) * frac
}

/// Trend rows for every term, sorted by frequency (desc) then term.
pub fn trends(g: &Growth) -> Vec<Trend> {
    let mut out: Vec<Trend> = g
        .terms
        .iter()
        .enumerate()
        .map(|(t, term)| {
            let mut vals: Vec<f64> = g.yearly[t].iter().map(|v| *v as f64).collect();
            vals.sort_by(f64::total_cmp);
            Trend {
                term: term.clone(),
                q1: quantile(&vals, 0.25),
                median: quantile(&vals, 0.5),
                q3: quantile(&vals, 0.75),
                frequency: g.yearly[t].iter().sum(),
            }
        })
        .collect();
    out.sort_by(|a, b| b.frequency.cmp(&a.frequency).then(a.term.cmp(&b.term)));
    out
}

/// Archimedean-spiral word cloud on a `width × height` canvas.
///
/// Font size scales with `√(weight / max_weight)` between `min_size` and
/// `max_size`. A word is placed at the first spiral position whose bounding box
/// (estimated as 0.6·size per character) hits no occupied grid cell.
pub fn cloud(
    words: &[(String, f64)],
    width: f64,
    height: f64,
    min_size: f64,
    max_size: f64,
) -> VizResult<Vec<Placed>> {
    if !(width > 0.0 && height > 0.0 && min_size > 0.0 && max_size >= min_size) {
        return Err(VizError::InvalidInput(
            "invalid canvas or font sizes".into(),
        ));
    }
    if words.iter().any(|(_, w)| !w.is_finite() || *w < 0.0) {
        return Err(VizError::InvalidInput(
            "weights must be finite and >= 0".into(),
        ));
    }
    let max_w = words.iter().map(|(_, w)| *w).fold(0.0_f64, f64::max);
    if max_w <= 0.0 {
        return Err(VizError::InvalidInput("all weights are zero".into()));
    }
    let mut order: Vec<&(String, f64)> = words.iter().filter(|(_, w)| *w > 0.0).collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));

    const CELL: f64 = 2.0;
    let cols = (width / CELL).ceil() as usize;
    let rows = (height / CELL).ceil() as usize;
    let mut occupied = vec![false; cols * rows];
    let (cx, cy) = (width / 2.0, height / 2.0);
    let mut placed = Vec::new();
    for (term, weight) in order {
        let size = min_size + (max_size - min_size) * (weight / max_w).sqrt();
        let w = 0.6 * size * term.chars().count() as f64;
        let h = size;
        let mut theta = 0.0_f64;
        while theta < 400.0 {
            let r = 1.5 * theta;
            let x = cx + r * theta.cos() - w / 2.0;
            let y = cy + r * theta.sin() - h / 2.0;
            theta += 0.05;
            if x < 0.0 || y < 0.0 || x + w > width || y + h > height {
                continue;
            }
            let c0 = (x / CELL) as usize;
            let c1 = (((x + w) / CELL).ceil() as usize).min(cols);
            let r0 = (y / CELL) as usize;
            let r1 = (((y + h) / CELL).ceil() as usize).min(rows);
            let free = (r0..r1).all(|row| (c0..c1).all(|col| !occupied[row * cols + col]));
            if free {
                for row in r0..r1 {
                    for col in c0..c1 {
                        occupied[row * cols + col] = true;
                    }
                }
                placed.push(Placed {
                    term: term.clone(),
                    x,
                    y,
                    size,
                });
                break;
            }
        }
    }
    Ok(placed)
}

/// Line chart of yearly (or cumulative) growth for every term.
pub fn growth_svg(g: &Growth, cumulative: bool, title: &str) -> VizResult<String> {
    const W: f64 = 1200.0;
    const H: f64 = 620.0;
    const X0: f64 = 80.0;
    const X1: f64 = 1120.0;
    const Y0: f64 = 90.0;
    const Y1: f64 = 540.0;
    let series = if cumulative { &g.cumulative } else { &g.yearly };
    let max_v = series.iter().flatten().copied().max().unwrap_or(0).max(1) as f64;
    let n = g.years.len();
    let x_of = |y: usize| {
        if n <= 1 {
            X0
        } else {
            X0 + y as f64 / (n - 1) as f64 * (X1 - X0)
        }
    };
    let y_of = |v: u64| Y1 - v as f64 / max_v * (Y1 - Y0);
    let mut doc = SvgDoc::new(W, H)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;
    doc.line(X0, Y1, X1, Y1, "#333333")?;
    doc.line(X0, Y0, X0, Y1, "#333333")?;
    if let (Some(first), Some(last)) = (g.years.first(), g.years.last()) {
        doc.text(X0, Y1 + 20.0, &first.to_string())?;
        doc.text(X1 - 30.0, Y1 + 20.0, &last.to_string())?;
    }
    for (t, term) in g.terms.iter().enumerate() {
        let colour = palette(t);
        for y in 1..n {
            doc.line(
                x_of(y - 1),
                y_of(series[t][y - 1]),
                x_of(y),
                y_of(series[t][y]),
                colour,
            )?;
        }
        if let Some(last) = series[t].last() {
            doc.text(X1 + 6.0, y_of(*last) + 4.0, term)?;
        }
    }
    let terms: Vec<(&str, String)> = g
        .terms
        .iter()
        .enumerate()
        .take(8)
        .map(|(t, term)| (palette(t), term.clone()))
        .collect();
    crate::legend(&mut doc, 940.0, 56.0, "Colour = term", &terms)?;
    Ok(doc.finish())
}

/// Trend-topics chart: Q1–Q3 bar, median tick, marker size ∝ √frequency.
pub fn trend_svg(trend_rows: &[Trend], title: &str) -> VizResult<String> {
    const W: f64 = 1200.0;
    let rows = trend_rows.len().max(1);
    let height = 200.0 + 36.0 * rows as f64;
    let max_v = trend_rows.iter().map(|t| t.q3).fold(1.0_f64, f64::max);
    let max_f = trend_rows
        .iter()
        .map(|t| t.frequency)
        .max()
        .unwrap_or(1)
        .max(1) as f64;
    const X0: f64 = 260.0;
    const X1: f64 = 1100.0;
    let mut doc = SvgDoc::new(W, height)?;
    doc.rect(0.0, 0.0, W, height, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;
    for (i, t) in trend_rows.iter().enumerate() {
        let y = 90.0 + i as f64 * 36.0;
        let xq1 = X0 + t.q1 / max_v * (X1 - X0);
        let xq3 = X0 + t.q3 / max_v * (X1 - X0);
        let xm = X0 + t.median / max_v * (X1 - X0);
        doc.text(20.0, y + 4.0, &t.term)?;
        doc.line(xq1, y, xq3, y, palette(0))?;
        doc.line(xm, y - 8.0, xm, y + 8.0, "#000000")?;
        let radius = 3.0 + 9.0 * (t.frequency as f64 / max_f).sqrt();
        doc.circle(xm, y, radius, palette(1))?;
    }
    crate::legend(
        &mut doc,
        20.0,
        height - 60.0,
        "Trend marks",
        &[
            (palette(0), "Interquartile range (Q1 to Q3)".to_string()),
            (
                palette(1),
                "Median circle (radius = sqrt of frequency)".to_string(),
            ),
            ("#000000", "Median tick".to_string()),
        ],
    )?;
    Ok(doc.finish())
}

/// Word-cloud SVG built from [`cloud`] output.
pub fn cloud_svg(placed: &[Placed], width: f64, height: f64, title: &str) -> VizResult<String> {
    let mut doc = SvgDoc::new(width, height)?;
    doc.rect(0.0, 0.0, width, height, "#ffffff")?;
    doc.text(20.0, 30.0, title)?;
    for p in placed {
        doc.text_sized(p.x, p.y + p.size, p.size, &p.term)?;
    }
    doc.text(
        20.0,
        height - 12.0,
        "Font size is proportional to document frequency.",
    )?;
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(year: i32, words: &[&str]) -> (i32, Vec<String>) {
        (year, words.iter().map(|w| (*w).to_string()).collect())
    }

    #[test]
    fn growth_counts_once_per_document_and_accumulates() -> VizResult<()> {
        let docs = [
            doc(2000, &["ai", "ai", "rust"]),
            doc(2001, &["ai"]),
            doc(2002, &["rust"]),
        ];
        let terms = ["ai".to_string(), "rust".to_string()];
        let g = growth(&docs, &terms)?;
        assert_eq!(g.years, vec![2000, 2001, 2002]);
        assert_eq!(g.yearly[0], vec![1, 1, 0]);
        assert_eq!(g.cumulative[0], vec![1, 2, 2]);
        assert_eq!(g.cumulative[1], vec![1, 1, 2]);
        Ok(())
    }

    #[test]
    fn quartiles_interpolate() {
        let sorted = [1.0, 2.0, 3.0, 4.0];
        assert!((quantile(&sorted, 0.5) - 2.5).abs() < 1e-12);
        assert!((quantile(&sorted, 0.25) - 1.75).abs() < 1e-12);
    }

    #[test]
    fn trends_are_sorted_by_frequency() -> VizResult<()> {
        let docs = [doc(2000, &["a", "b"]), doc(2001, &["a"])];
        let terms = ["b".to_string(), "a".to_string()];
        let rows = trends(&growth(&docs, &terms)?);
        assert_eq!(rows[0].term, "a");
        assert_eq!(rows[0].frequency, 2);
        Ok(())
    }

    #[test]
    fn cloud_places_words_without_overlap() -> VizResult<()> {
        let words = [
            ("alpha".to_string(), 10.0),
            ("beta".to_string(), 6.0),
            ("gamma".to_string(), 3.0),
            ("delta".to_string(), 1.0),
        ];
        let placed = cloud(&words, 400.0, 300.0, 10.0, 40.0)?;
        assert_eq!(placed.len(), 4);
        for (i, a) in placed.iter().enumerate() {
            for b in placed.iter().skip(i + 1) {
                let wa = 0.6 * a.size * a.term.chars().count() as f64;
                let wb = 0.6 * b.size * b.term.chars().count() as f64;
                let apart = a.x + wa <= b.x
                    || b.x + wb <= a.x
                    || a.y + a.size <= b.y
                    || b.y + b.size <= a.y;
                assert!(apart, "{} overlaps {}", a.term, b.term);
            }
        }
        Ok(())
    }

    #[test]
    fn svgs_render() -> VizResult<()> {
        let docs = [doc(2000, &["a"]), doc(2001, &["a", "b"])];
        let terms = ["a".to_string(), "b".to_string()];
        let g = growth(&docs, &terms)?;
        assert!(growth_svg(&g, true, "Growth")?.contains("<line"));
        assert!(trend_svg(&trends(&g), "Trends")?.contains("<circle"));
        let placed = cloud(&[("a".to_string(), 1.0)], 200.0, 100.0, 10.0, 20.0)?;
        assert!(cloud_svg(&placed, 200.0, 100.0, "Cloud")?.contains("<text"));
        Ok(())
    }
}
