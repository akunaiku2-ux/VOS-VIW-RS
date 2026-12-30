//! Historiograph (spec T3-05).
//!
//! `LCS` (local citation score) counts citations from inside the supplied corpus.
//! `GCS` (global citation score) is the external total supplied by the caller
//! (e.g. `cited_by_count`). The top `top_n` works by GCS are kept, placed by year,
//! and linked by their local citations.

use crate::{VizError, VizResult};
use res_svg::SvgDoc;
use std::collections::{BTreeMap, BTreeSet};

/// One work in the corpus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    /// Stable identifier.
    pub id: String,
    /// Publication year.
    pub year: i32,
    /// Global citation score (external total).
    pub gcs: u64,
}

/// One citation edge (`citing` cites `cited`), both identifiers from the corpus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    /// Citing work id.
    pub citing: String,
    /// Cited work id.
    pub cited: String,
}

/// A selected work with its scores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Work id.
    pub id: String,
    /// Publication year.
    pub year: i32,
    /// Global citation score.
    pub gcs: u64,
    /// Local citation score (within the corpus).
    pub lcs: u64,
}

/// The historiograph graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Historiograph {
    /// Selected nodes, sorted by year then id.
    pub nodes: Vec<Node>,
    /// Local citation links between selected nodes: `(citing, cited)`.
    pub links: Vec<(String, String)>,
}

/// Build the historiograph. `top_n` must be between 1 and 100 (default 20–30).
pub fn build(works: &[Work], citations: &[Citation], top_n: usize) -> VizResult<Historiograph> {
    if !(1..=100).contains(&top_n) {
        return Err(VizError::InvalidInput(
            "top_n must be between 1 and 100".into(),
        ));
    }
    let mut ids = BTreeSet::new();
    for w in works {
        if w.id.trim().is_empty() {
            return Err(VizError::InvalidInput("work id is empty".into()));
        }
        if !(1000..=3000).contains(&w.year) {
            return Err(VizError::InvalidInput(format!(
                "year out of range for {}",
                w.id
            )));
        }
        if !ids.insert(w.id.as_str()) {
            return Err(VizError::InvalidInput(format!(
                "duplicate work id {}",
                w.id
            )));
        }
    }
    let mut lcs: BTreeMap<&str, u64> = BTreeMap::new();
    for c in citations {
        if ids.contains(c.citing.as_str()) && ids.contains(c.cited.as_str()) {
            *lcs.entry(c.cited.as_str()).or_insert(0) += 1;
        }
    }
    let mut ranked: Vec<&Work> = works.iter().collect();
    ranked.sort_by(|a, b| b.gcs.cmp(&a.gcs).then(a.id.cmp(&b.id)));
    ranked.truncate(top_n);
    let selected: BTreeSet<&str> = ranked.iter().map(|w| w.id.as_str()).collect();

    let mut nodes: Vec<Node> = ranked
        .iter()
        .map(|w| Node {
            id: w.id.clone(),
            year: w.year,
            gcs: w.gcs,
            lcs: lcs.get(w.id.as_str()).copied().unwrap_or(0),
        })
        .collect();
    nodes.sort_by(|a, b| a.year.cmp(&b.year).then(a.id.cmp(&b.id)));

    let mut links: Vec<(String, String)> = citations
        .iter()
        .filter(|c| selected.contains(c.citing.as_str()) && selected.contains(c.cited.as_str()))
        .map(|c| (c.citing.clone(), c.cited.clone()))
        .collect();
    links.sort();
    links.dedup();
    Ok(Historiograph { nodes, links })
}

/// Render the historiograph: years on the X axis, works stacked within a year, arrows for links.
pub fn to_svg(graph: &Historiograph, title: &str) -> VizResult<String> {
    const W: f64 = 1200.0;
    const H: f64 = 760.0;
    const X0: f64 = 90.0;
    const X1: f64 = 1120.0;
    const Y0: f64 = 110.0;
    if graph.nodes.is_empty() {
        return Err(VizError::InvalidInput("nothing to draw".into()));
    }
    let first = graph.nodes.iter().map(|n| n.year).min().unwrap_or(0);
    let last = graph.nodes.iter().map(|n| n.year).max().unwrap_or(first);
    let span = f64::from((last - first).max(1));
    let x_of = |year: i32| X0 + f64::from(year - first) / span * (X1 - X0);

    // Position within the year stack.
    let mut per_year: BTreeMap<i32, usize> = BTreeMap::new();
    let mut pos: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for n in &graph.nodes {
        let row = per_year.entry(n.year).or_insert(0);
        let y = Y0 + *row as f64 * 34.0;
        *row += 1;
        pos.insert(n.id.as_str(), (x_of(n.year), y));
    }

    let mut doc = SvgDoc::new(W, H)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;
    for (citing, cited) in &graph.links {
        if let (Some(&(x1, y1)), Some(&(x2, y2))) =
            (pos.get(citing.as_str()), pos.get(cited.as_str()))
        {
            doc.line(x1, y1, x2, y2, "#999999")?;
        }
    }
    for n in &graph.nodes {
        if let Some(&(x, y)) = pos.get(n.id.as_str()) {
            let r = 4.0 + (n.lcs as f64).sqrt() * 2.0;
            doc.circle(x, y, r.min(20.0), "#0072B2")?;
            doc.text(
                x + 8.0,
                y + 4.0,
                &format!("{} · GCS {} · LCS {}", n.id, n.gcs, n.lcs),
            )?;
        }
    }
    crate::legend(
        &mut doc,
        920.0,
        56.0,
        "Node and link",
        &[
            (
                "#0072B2",
                "Paper (radius grows with LCS, capped)".to_string(),
            ),
            ("#999999", "Citation link (citing to cited)".to_string()),
        ],
    )?;
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(id: &str, year: i32, gcs: u64) -> Work {
        Work {
            id: id.into(),
            year,
            gcs,
        }
    }

    fn c(a: &str, b: &str) -> Citation {
        Citation {
            citing: a.into(),
            cited: b.into(),
        }
    }

    #[test]
    fn lcs_counts_only_internal_citations() -> VizResult<()> {
        let works = [w("a", 2000, 50), w("b", 2005, 40), w("c", 2010, 10)];
        let cites = [c("b", "a"), c("c", "a"), c("c", "external")];
        let g = build(&works, &cites, 3)?;
        let a = g.nodes.iter().find(|n| n.id == "a").map(|n| n.lcs);
        assert_eq!(a, Some(2));
        assert_eq!(g.links.len(), 2);
        Ok(())
    }

    #[test]
    fn keeps_top_by_gcs_and_orders_by_year() -> VizResult<()> {
        let works = [w("old", 1990, 5), w("new", 2020, 100), w("mid", 2005, 50)];
        let g = build(&works, &[], 2)?;
        let years: Vec<i32> = g.nodes.iter().map(|n| n.year).collect();
        assert_eq!(years, vec![2005, 2020]);
        Ok(())
    }

    #[test]
    fn rejects_duplicates_and_bad_top_n() {
        let dup = [w("a", 2000, 1), w("a", 2001, 2)];
        assert!(build(&dup, &[], 5).is_err());
        assert!(build(&[w("a", 2000, 1)], &[], 0).is_err());
    }

    #[test]
    fn rejects_missing_year_sentinel_mixed_with_valid_works() -> VizResult<()> {
        // \u{a7}36.2 case 14: a work without a usable year (0 sentinel)
        // among valid works is rejected explicitly, never silently placed.
        let works = [w("dated", 2020, 10), w("undated", 0, 5)];
        let err = build(&works, &[], 2).expect_err("undated work must be rejected");
        assert!(
            err.to_string().contains("undated"),
            "error names the work: {err}"
        );
        Ok(())
    }
}
