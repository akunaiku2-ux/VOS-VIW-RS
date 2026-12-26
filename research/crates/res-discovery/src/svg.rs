//! SVG renderers for Tier 1: the seed-similarity graph (T1-01) and the
//! chronological citation timeline (T1-03). Output is vector SVG that
//! `res-svg` builds; PDF and PNG conversion is done by the caller.

use crate::layout::viridis;
use crate::{DiscoveryError, DiscoveryResult, deterministic_jitter, normalized_log_citations};
use res_svg::SvgDoc;

/// Okabe–Ito colours used for categorical groups.
const GROUPS: [&str; 8] = [
    "#0072B2", "#D55E00", "#009E73", "#CC79A7", "#E69F00", "#56B4E9", "#F0E442", "#000000",
];
const SEED_RING: &str = "#D55E00";

fn svg_err(e: res_svg::SvgError) -> DiscoveryError {
    DiscoveryError::InvalidInput(format!("svg: {e}"))
}

/// One node of the similarity graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphNode {
    /// Label drawn next to seed nodes.
    pub label: String,
    /// Publication year (colour gradient, Viridis).
    pub year: i32,
    /// Citation count (node radius).
    pub citations: u64,
    /// True for seed papers (highlighted ring).
    pub is_seed: bool,
}

/// Seed-similarity graph as SVG.
///
/// Node radius is proportional to `sqrt(citations)`, colour follows the year
/// gradient (Viridis), and seeds get an orange ring. `positions` are unit-square
/// coordinates, such as those from [`crate::layout::force_layout`].
pub fn similarity_svg(
    nodes: &[GraphNode],
    positions: &[(f64, f64)],
    edges: &[(usize, usize, f64)],
    title: &str,
) -> DiscoveryResult<String> {
    if nodes.len() != positions.len() {
        return Err(DiscoveryError::InvalidInput(
            "positions must match nodes".into(),
        ));
    }
    if edges
        .iter()
        .any(|&(a, b, _)| a >= nodes.len() || b >= nodes.len())
    {
        return Err(DiscoveryError::InvalidInput(
            "edge index out of range".into(),
        ));
    }
    const W: f64 = 1000.0;
    const H: f64 = 720.0;
    const X0: f64 = 60.0;
    const Y0: f64 = 90.0;
    let (pw, ph) = (W - 120.0, H - 190.0);
    let project = |(x, y): (f64, f64)| (X0 + x * pw, Y0 + y * ph);

    let max_c = nodes.iter().map(|n| n.citations).max().unwrap_or(0).max(1) as f64;
    let (ymin, ymax) = nodes.iter().fold((i32::MAX, i32::MIN), |(lo, hi), n| {
        (lo.min(n.year), hi.max(n.year))
    });
    let year_t = |year: i32| {
        if ymax > ymin {
            f64::from(year - ymin) / f64::from(ymax - ymin)
        } else {
            0.5
        }
    };

    let mut doc = SvgDoc::new(W, H).map_err(svg_err)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff").map_err(svg_err)?;
    doc.text(20.0, 40.0, title).map_err(svg_err)?;
    doc.rect(X0, Y0, pw, ph, "#f7f7f7").map_err(svg_err)?;
    for &(a, b, _) in edges {
        let (x1, y1) = project(positions[a]);
        let (x2, y2) = project(positions[b]);
        doc.line(x1, y1, x2, y2, "#bbbbbb").map_err(svg_err)?;
    }
    for (node, &pos) in nodes.iter().zip(positions) {
        let (x, y) = project(pos);
        let r = 4.0 + 16.0 * (node.citations as f64 / max_c).sqrt();
        if node.is_seed {
            doc.circle(x, y, r + 4.0, SEED_RING).map_err(svg_err)?;
        }
        doc.circle(x, y, r, &viridis(year_t(node.year)))
            .map_err(svg_err)?;
        if node.is_seed {
            doc.text(x + r + 6.0, y + 4.0, &node.label)
                .map_err(svg_err)?;
        }
    }

    // Legend: size, colour gradient and seed ring.
    let ly = H - 70.0;
    doc.text(X0, ly, "Node size = citations (sqrt scale). Colour = publication year (Viridis). Orange ring = seed.")
        .map_err(svg_err)?;
    for i in 0..5 {
        let t = f64::from(i) / 4.0;
        let x = X0 + f64::from(i) * 70.0;
        doc.rect(x, ly + 14.0, 60.0, 12.0, &viridis(t))
            .map_err(svg_err)?;
        let year = ymin as f64 + t * (ymax - ymin) as f64;
        doc.text(x, ly + 40.0, &format!("{}", year.round() as i64))
            .map_err(svg_err)?;
    }
    Ok(doc.finish())
}

/// One paper on the chronological timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelinePoint {
    /// Stable identifier (drives the deterministic jitter).
    pub id: String,
    /// Publication year.
    pub year: i32,
    /// Citation count (vertical axis, `log10(c+1)`).
    pub citations: u64,
    /// Collection index (colour group).
    pub group: usize,
}

/// Chronological citation timeline with curved arrows (T1-03).
///
/// X is the year plus a deterministic jitter that separates papers from the
/// same year. Y is the normalised `log10(citations + 1)`. Each arrow is drawn
/// from the older to the newer paper, so the direction of the pair is ignored.
pub fn citation_timeline_svg(
    points: &[TimelinePoint],
    arrows: &[(usize, usize)],
    seed: u64,
    title: &str,
) -> DiscoveryResult<String> {
    if points.is_empty() {
        return Err(DiscoveryError::InvalidInput("no points to draw".into()));
    }
    if arrows
        .iter()
        .any(|&(a, b)| a >= points.len() || b >= points.len())
    {
        return Err(DiscoveryError::InvalidInput(
            "arrow index out of range".into(),
        ));
    }
    const W: f64 = 1200.0;
    const H: f64 = 620.0;
    const X0: f64 = 80.0;
    const X1: f64 = 1140.0;
    const Y0: f64 = 90.0;
    const Y1: f64 = 540.0;

    let years = points.iter().map(|p| p.year);
    let (ymin, ymax) = years
        .clone()
        .fold((i32::MAX, i32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
    let span = f64::from((ymax - ymin).max(1));
    let max_c = points.iter().map(|p| p.citations).max().unwrap_or(0);

    let mut coords = Vec::with_capacity(points.len());
    for p in points {
        let jitter = deterministic_jitter(seed, &p.id, 0.3)?;
        let x = X0 + (f64::from(p.year - ymin) + 0.5 + jitter) / (span + 1.0) * (X1 - X0);
        let y = Y1 - normalized_log_citations(p.citations, max_c) * (Y1 - Y0);
        coords.push((x, y));
    }

    let mut doc = SvgDoc::new(W, H).map_err(svg_err)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff").map_err(svg_err)?;
    doc.text(20.0, 40.0, title).map_err(svg_err)?;
    doc.line(X0, Y1, X1, Y1, "#333333").map_err(svg_err)?;
    doc.text(X0, Y1 + 20.0, &ymin.to_string())
        .map_err(svg_err)?;
    doc.text(X1 - 40.0, Y1 + 20.0, &ymax.to_string())
        .map_err(svg_err)?;

    for &(a, b) in arrows {
        // Draw from the older paper to the newer one.
        let (from, to) = if points[a].year <= points[b].year {
            (a, b)
        } else {
            (b, a)
        };
        let (x1, y1) = coords[from];
        let (x2, y2) = coords[to];
        let (mx, my) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
        let bow = ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt() * 0.25;
        let d = format!(
            "M {x1:.2} {y1:.2} Q {mx:.2} {:.2} {x2:.2} {y2:.2}",
            my - bow
        );
        doc.path(&d, "none", "#999999", 0.6).map_err(svg_err)?;
    }
    for (p, &(x, y)) in points.iter().zip(&coords) {
        let colour = GROUPS[p.group % GROUPS.len()];
        doc.circle(x, y, 5.0, colour).map_err(svg_err)?;
    }

    // Legend: axes and group colours.
    doc.text(
        X0,
        H - 40.0,
        "X = publication year (+ deterministic jitter). Y = log10(citations + 1), normalised. Arrow: older to newer citation link.",
    )
    .map_err(svg_err)?;
    let mut groups: Vec<usize> = points.iter().map(|p| p.group).collect();
    groups.sort_unstable();
    groups.dedup();
    for (i, g) in groups.iter().enumerate() {
        let x = X0 + i as f64 * 140.0;
        doc.rect(x, H - 30.0, 12.0, 12.0, GROUPS[g % GROUPS.len()])
            .map_err(svg_err)?;
        doc.text(x + 18.0, H - 20.0, &format!("Collection {g}"))
            .map_err(svg_err)?;
    }
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(year: i32, citations: u64, is_seed: bool) -> GraphNode {
        GraphNode {
            label: format!("y{year}"),
            year,
            citations,
            is_seed,
        }
    }

    #[test]
    fn similarity_svg_draws_every_node_and_the_seed_ring() -> DiscoveryResult<()> {
        let nodes = [
            node(2019, 10, true),
            node(2021, 100, false),
            node(2023, 0, false),
        ];
        let positions = [(0.1, 0.2), (0.5, 0.5), (0.9, 0.8)];
        let svg = similarity_svg(&nodes, &positions, &[(0, 1, 1.0)], "Graph")?;
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains(SEED_RING));
        assert!(svg.matches("<circle").count() >= 3 + 1);
        assert!(svg.contains("Viridis"));
        Ok(())
    }

    #[test]
    fn similarity_svg_rejects_mismatched_input() {
        let nodes = [node(2020, 1, false)];
        assert!(similarity_svg(&nodes, &[], &[], "x").is_err());
        assert!(similarity_svg(&nodes, &[(0.5, 0.5)], &[(0, 3, 1.0)], "x").is_err());
    }

    #[test]
    fn timeline_draws_one_curve_per_arrow_and_is_deterministic() -> DiscoveryResult<()> {
        let points = vec![
            TimelinePoint {
                id: "a".into(),
                year: 2010,
                citations: 50,
                group: 0,
            },
            TimelinePoint {
                id: "b".into(),
                year: 2015,
                citations: 5,
                group: 1,
            },
            TimelinePoint {
                id: "c".into(),
                year: 2015,
                citations: 500,
                group: 1,
            },
        ];
        let arrows = [(0, 1), (2, 0)];
        let svg1 = citation_timeline_svg(&points, &arrows, 7, "T")?;
        let svg2 = citation_timeline_svg(&points, &arrows, 7, "T")?;
        assert_eq!(svg1, svg2);
        assert_eq!(svg1.matches(" Q ").count(), 2);
        assert!(svg1.contains("Collection 1"));
        Ok(())
    }

    #[test]
    fn timeline_rejects_empty_input_and_bad_arrows() {
        assert!(citation_timeline_svg(&[], &[], 1, "t").is_err());
        let p = vec![TimelinePoint {
            id: "a".into(),
            year: 2000,
            citations: 1,
            group: 0,
        }];
        assert!(citation_timeline_svg(&p, &[(0, 4)], 1, "t").is_err());
    }
}
