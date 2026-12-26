//! Horizontal cluster timeline and timezone view (spec T3-08).
//!
//! * Timeline: one horizontal row per cluster (`#0 …`, `#1 …`), nodes at their
//!   publication year, arcs for links within and across rows.
//! * Timezone: one vertical column per year, nodes stacked top to bottom.

use crate::{VizError, VizResult};
use res_svg::SvgDoc;
use std::collections::{BTreeMap, BTreeSet};

/// A node with its cluster and year.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Stable identifier.
    pub id: String,
    /// Cluster index (rows are ordered by this value).
    pub cluster: usize,
    /// Publication year.
    pub year: i32,
}

/// Undirected link between two node ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// First endpoint id.
    pub a: String,
    /// Second endpoint id.
    pub b: String,
}

const MAX_YEAR_SPAN: i32 = 200;

fn validate(nodes: &[Node]) -> VizResult<(i32, i32)> {
    if nodes.is_empty() {
        return Err(VizError::InvalidInput("no nodes".into()));
    }
    let mut ids = BTreeSet::new();
    for n in nodes {
        if !ids.insert(n.id.as_str()) {
            return Err(VizError::InvalidInput(format!(
                "duplicate node id {}",
                n.id
            )));
        }
        if !(1000..=3000).contains(&n.year) {
            return Err(VizError::InvalidInput(format!(
                "year out of range for {}",
                n.id
            )));
        }
    }
    let first = nodes.iter().map(|n| n.year).min().unwrap_or(0);
    let last = nodes.iter().map(|n| n.year).max().unwrap_or(first);
    if last - first > MAX_YEAR_SPAN {
        return Err(VizError::InvalidInput("year span exceeds 200 years".into()));
    }
    Ok((first, last))
}

/// Horizontal timeline SVG.
pub fn horizontal_svg(nodes: &[Node], links: &[Link], title: &str) -> VizResult<String> {
    let (first, last) = validate(nodes)?;
    const W: f64 = 1200.0;
    const X0: f64 = 180.0;
    const X1: f64 = 1140.0;
    const ROW: f64 = 60.0;
    const Y0: f64 = 100.0;
    let clusters: BTreeSet<usize> = nodes.iter().map(|n| n.cluster).collect();
    let row_of: BTreeMap<usize, usize> =
        clusters.iter().enumerate().map(|(i, c)| (*c, i)).collect();
    let height = Y0 + ROW * clusters.len() as f64 + 60.0;
    let span = f64::from((last - first).max(1));
    let x_of = |year: i32| X0 + f64::from(year - first) / span * (X1 - X0);
    let y_of = |cluster: usize| Y0 + ROW * *row_of.get(&cluster).unwrap_or(&0) as f64 + ROW / 2.0;

    let mut doc = SvgDoc::new(W, height)?;
    doc.rect(0.0, 0.0, W, height, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;
    let pos: BTreeMap<&str, (f64, f64)> = nodes
        .iter()
        .map(|n| (n.id.as_str(), (x_of(n.year), y_of(n.cluster))))
        .collect();
    for c in &clusters {
        let y = y_of(*c);
        doc.text(20.0, y + 4.0, &format!("#{c}"))?;
        doc.line(X0, y, X1, y, "#dddddd")?;
    }
    for link in links {
        if let (Some(&(x1, y1)), Some(&(x2, y2))) =
            (pos.get(link.a.as_str()), pos.get(link.b.as_str()))
        {
            let xm = (x1 + x2) / 2.0;
            let bow = (y1 - y2).abs() / 2.0 + 20.0;
            let ym = (y1 + y2) / 2.0 - bow;
            let d = format!("M {x1:.2} {y1:.2} Q {xm:.2} {ym:.2} {x2:.2} {y2:.2}");
            doc.path(&d, "none", "#888888", 0.6)?;
        }
    }
    for n in nodes {
        if let Some(&(x, y)) = pos.get(n.id.as_str()) {
            doc.circle(x, y, 5.0, "#0072B2")?;
        }
    }
    crate::legend(
        &mut doc,
        920.0,
        56.0,
        "Cluster row",
        &[
            ("#0072B2", "Paper (plotted at publication year)".to_string()),
            ("#888888", "Link between related papers".to_string()),
        ],
    )?;
    Ok(doc.finish())
}

/// Timezone view: `year → ids` in top-to-bottom order (cluster, then id).
pub fn timezone_columns(nodes: &[Node]) -> VizResult<BTreeMap<i32, Vec<String>>> {
    validate(nodes)?;
    let mut sorted: Vec<&Node> = nodes.iter().collect();
    sorted.sort_by(|a, b| a.cluster.cmp(&b.cluster).then(a.id.cmp(&b.id)));
    let mut columns: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for n in sorted {
        columns.entry(n.year).or_default().push(n.id.clone());
    }
    Ok(columns)
}

/// Timezone SVG: one column per year, nodes stacked downward.
pub fn timezone_svg(nodes: &[Node], title: &str) -> VizResult<String> {
    let columns = timezone_columns(nodes)?;
    const W: f64 = 1200.0;
    const H: f64 = 760.0;
    const X0: f64 = 60.0;
    const X1: f64 = 1140.0;
    const Y0: f64 = 110.0;
    let mut doc = SvgDoc::new(W, H)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;
    let years: Vec<i32> = columns.keys().copied().collect();
    let width = (X1 - X0) / years.len().max(1) as f64;
    for (i, year) in years.iter().enumerate() {
        let x = X0 + i as f64 * width;
        doc.text(x, Y0 - 16.0, &format!("{year}"))?;
        if let Some(ids) = columns.get(year) {
            for row in 0..ids.len() {
                let y = Y0 + row as f64 * 18.0;
                if y > H - 20.0 {
                    break;
                }
                doc.rect(x, y, (width - 4.0).max(1.0), 14.0, "#56B4E9")?;
            }
        }
    }
    crate::legend(
        &mut doc,
        20.0,
        H - 36.0,
        "Column = publication year",
        &[("#56B4E9", "One bar = one paper".to_string())],
    )?;
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(id: &str, cluster: usize, year: i32) -> Node {
        Node {
            id: id.into(),
            cluster,
            year,
        }
    }

    #[test]
    fn timezone_orders_by_cluster_within_year() -> VizResult<()> {
        let nodes = [n("b", 1, 2000), n("a", 0, 2000), n("c", 0, 2001)];
        let cols = timezone_columns(&nodes)?;
        assert_eq!(
            cols.get(&2000).cloned(),
            Some(vec!["a".to_string(), "b".to_string()])
        );
        Ok(())
    }

    #[test]
    fn horizontal_svg_draws_arcs_and_labels() -> VizResult<()> {
        let nodes = [n("a", 0, 2000), n("b", 1, 2010)];
        let links = [Link {
            a: "a".into(),
            b: "b".into(),
        }];
        let svg = horizontal_svg(&nodes, &links, "Timeline")?;
        assert!(svg.contains("<path"));
        assert!(svg.contains("#1"));
        Ok(())
    }

    #[test]
    fn rejects_duplicates_and_long_spans() {
        assert!(timezone_columns(&[n("a", 0, 2000), n("a", 0, 2001)]).is_err());
        assert!(timezone_columns(&[n("a", 0, 1000), n("b", 0, 2500)]).is_err());
    }
}
