//! Three-Fields Plot (Sankey), spec T3-01.
//!
//! Three columns (e.g. keywords, sources, years). Each column keeps its `top_n`
//! most frequent values. Records with any value outside those top sets are
//! dropped, so every link is consistent with the nodes drawn.

use crate::{VizError, VizResult, palette};
use res_svg::SvgDoc;
use std::collections::BTreeMap;

/// One node (value in one column).
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Column index 0, 1 or 2.
    pub column: usize,
    /// Value label.
    pub label: String,
    /// Number of kept records containing this value.
    pub weight: u64,
}

/// One link between adjacent columns.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// Index into `Sankey::nodes` (left column).
    pub source: usize,
    /// Index into `Sankey::nodes` (right column).
    pub target: usize,
    /// Number of kept records using this pair.
    pub value: u64,
}

/// Sankey data: nodes ordered by column then weight (desc, then label).
#[derive(Debug, Clone, PartialEq)]
pub struct Sankey {
    /// All nodes.
    pub nodes: Vec<Node>,
    /// All links (columns 0→1 and 1→2).
    pub links: Vec<Link>,
    /// Records dropped because a value fell outside the top sets.
    pub dropped_records: u64,
}

/// Build the three-column flow. `top_n` must be between 1 and 50 (default 15).
pub fn build(records: &[[String; 3]], top_n: usize) -> VizResult<Sankey> {
    if !(1..=50).contains(&top_n) {
        return Err(VizError::InvalidInput(
            "top_n must be between 1 and 50".into(),
        ));
    }
    let clean: Vec<[&str; 3]> = records
        .iter()
        .map(|r| [r[0].trim(), r[1].trim(), r[2].trim()])
        .filter(|r| r.iter().all(|v| !v.is_empty()))
        .collect();
    if clean.is_empty() {
        return Err(VizError::InvalidInput("no complete records".into()));
    }

    let mut top: Vec<Vec<&str>> = Vec::with_capacity(3);
    for c in 0..3 {
        let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
        for r in &clean {
            if let Some(v) = r.get(c) {
                *counts.entry(*v).or_insert(0) += 1;
            }
        }
        let mut ranked: Vec<(&str, u64)> = counts.into_iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        top.push(ranked.into_iter().take(top_n).map(|(v, _)| v).collect());
    }

    let kept: Vec<&[&str; 3]> = clean
        .iter()
        .filter(|r| {
            r.iter()
                .enumerate()
                .all(|(c, v)| top.get(c).is_some_and(|set| set.contains(v)))
        })
        .collect();
    let dropped_records = (clean.len() - kept.len()) as u64;

    let mut nodes: Vec<Node> = Vec::new();
    let mut index: BTreeMap<(usize, String), usize> = BTreeMap::new();
    for (c, values) in top.iter().enumerate() {
        let mut weights: Vec<(String, u64)> = values
            .iter()
            .map(|v| {
                let w = kept.iter().filter(|r| r.get(c) == Some(v)).count() as u64;
                ((*v).to_string(), w)
            })
            .filter(|(_, w)| *w > 0)
            .collect();
        weights.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        for (label, weight) in weights {
            index.insert((c, label.clone()), nodes.len());
            nodes.push(Node {
                column: c,
                label,
                weight,
            });
        }
    }

    let mut links = Vec::new();
    for c in 0..2 {
        let mut pairs: BTreeMap<(String, String), u64> = BTreeMap::new();
        for r in &kept {
            if let (Some(a), Some(b)) = (r.get(c), r.get(c + 1)) {
                *pairs
                    .entry(((*a).to_string(), (*b).to_string()))
                    .or_insert(0) += 1;
            }
        }
        for ((a, b), value) in pairs {
            if let (Some(&source), Some(&target)) =
                (index.get(&(c, a.clone())), index.get(&(c + 1, b.clone())))
            {
                links.push(Link {
                    source,
                    target,
                    value,
                });
            }
        }
    }

    Ok(Sankey {
        nodes,
        links,
        dropped_records,
    })
}

const WIDTH: f64 = 1200.0;
const HEIGHT: f64 = 860.0;
const TOP: f64 = 110.0;
const PLOT_H: f64 = 680.0;
const NODE_W: f64 = 18.0;
const GAP: f64 = 6.0;
const COL_X: [f64; 3] = [240.0, 600.0, 960.0];

/// Render the Sankey as SVG. Band height is proportional to the link value.
pub fn to_svg(sankey: &Sankey, title: &str) -> VizResult<String> {
    if sankey.nodes.is_empty() {
        return Err(VizError::InvalidInput("nothing to draw".into()));
    }
    let mut column_total = [0u64; 3];
    for n in &sankey.nodes {
        if let Some(t) = column_total.get_mut(n.column) {
            *t += n.weight;
        }
    }
    let max_total = column_total.iter().copied().max().unwrap_or(1).max(1) as f64;
    let scale = (PLOT_H - GAP * 2.0) / max_total;

    // Pixel top and height per node, stacked within its column.
    let mut y_top = vec![0.0f64; sankey.nodes.len()];
    let mut h = vec![0.0f64; sankey.nodes.len()];
    let mut cursor = [TOP; 3];
    for (i, n) in sankey.nodes.iter().enumerate() {
        let col = n.column.min(2);
        h[i] = n.weight as f64 * scale;
        y_top[i] = cursor[col];
        cursor[col] += h[i] + GAP;
    }

    let mut doc = SvgDoc::new(WIDTH, HEIGHT)?;
    doc.rect(0.0, 0.0, WIDTH, HEIGHT, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;

    // Links first so nodes sit on top.
    let mut out_off = y_top.clone();
    let mut in_off = y_top.clone();
    for link in &sankey.links {
        if link.source >= y_top.len() || link.target >= y_top.len() {
            continue;
        }
        let src_col = sankey
            .nodes
            .get(link.source)
            .map(|n| n.column)
            .unwrap_or(0)
            .min(2);
        let tgt_col = sankey
            .nodes
            .get(link.target)
            .map(|n| n.column)
            .unwrap_or(1)
            .min(2);
        let band = link.value as f64 * scale;
        let x1 = COL_X[src_col] + NODE_W;
        let x2 = COL_X[tgt_col];
        let xm = (x1 + x2) / 2.0;
        let s0 = out_off[link.source];
        let s1 = s0 + band;
        let t0 = in_off[link.target];
        let t1 = t0 + band;
        out_off[link.source] = s1;
        in_off[link.target] = t1;
        let d = format!(
            "M {x1:.2} {s0:.2} C {xm:.2} {s0:.2} {xm:.2} {t0:.2} {x2:.2} {t0:.2} L {x2:.2} {t1:.2} C {xm:.2} {t1:.2} {xm:.2} {s1:.2} {x1:.2} {s1:.2} Z"
        );
        doc.path(&d, palette(src_col + 1), "none", 0.35)?;
    }

    for (i, n) in sankey.nodes.iter().enumerate() {
        let col = n.column.min(2);
        let y = y_top[i];
        doc.rect(COL_X[col], y, NODE_W, h[i].max(1.0), palette(col))?;
        doc.text(
            COL_X[col] + NODE_W + 6.0,
            y + 12.0,
            &format!("{} ({})", n.label, n.weight),
        )?;
    }
    let columns: Vec<(&str, String)> = (0..COL_X.len())
        .map(|c| (palette(c), format!("Column {}", c + 1)))
        .collect();
    crate::legend(&mut doc, 820.0, 56.0, "Colour = column", &columns)?;
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(a: &str, b: &str, c: &str) -> [String; 3] {
        [a.to_string(), b.to_string(), c.to_string()]
    }

    #[test]
    fn link_totals_match_kept_records() -> VizResult<()> {
        let rows = [
            rec("k1", "s1", "2020"),
            rec("k1", "s2", "2021"),
            rec("k2", "s1", "2020"),
            rec("k3", "s9", "2019"),
        ];
        let s = build(&rows, 2)?;
        // Top-2 per column: keywords k1,k2; sources s1,s2; years 2020,2019.
        // (k3,s9,2019) falls outside the keyword and source sets; (k1,s2,2021) falls
        // outside the year set. Two records dropped, two kept.
        assert_eq!(s.dropped_records, 2);
        let first: u64 = s
            .links
            .iter()
            .filter(|l| s.nodes[l.source].column == 0)
            .map(|l| l.value)
            .sum();
        assert_eq!(first, 2);
        Ok(())
    }

    #[test]
    fn invalid_top_n_is_rejected() {
        assert!(build(&[rec("a", "b", "c")], 0).is_err());
        assert!(build(&[rec("a", "b", "c")], 51).is_err());
    }

    #[test]
    fn svg_contains_bands() -> VizResult<()> {
        let s = build(&[rec("k1", "s1", "2020"), rec("k2", "s1", "2021")], 5)?;
        let svg = to_svg(&s, "Three fields")?;
        assert!(svg.contains("<path"));
        assert!(svg.contains("k1 (1)"));
        Ok(())
    }
}
