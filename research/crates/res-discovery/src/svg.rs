//! SVG renderers for Tier 1: the seed-similarity graph (T1-01), the
//! chronological citation timeline (T1-03), and the interactive topic
//! bubble map (T1-06). Output is vector SVG that `res-svg` builds; PDF and
//! PNG conversion is done by the caller.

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

/// One document inside a topic bubble (T1-06).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BubbleDoc {
    /// Document title shown in the tooltip and the side list.
    pub title: String,
    /// Open-access URL; linked only when it is an absolute `https://` URL.
    pub oa_url: Option<String>,
}

/// One topic bubble: the cluster's top keywords plus its documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BubbleCluster {
    /// Top keywords (three are drawn inside the bubble when it is large
    /// enough); may be empty, in which case a generic label is drawn.
    pub keywords: Vec<String>,
    /// Documents of the cluster; bubble radius is proportional to
    /// `sqrt(documents.len())`. Must not be empty.
    pub docs: Vec<BubbleDoc>,
}

const BUBBLE_W: f64 = 1400.0;
const BUBBLE_H: f64 = 760.0;
const BUBBLE_MAP_X0: f64 = 40.0;
const BUBBLE_MAP_Y0: f64 = 80.0;
const BUBBLE_MAP_W: f64 = 840.0;
const BUBBLE_MAP_H: f64 = 640.0;
const BUBBLE_PANEL_X: f64 = 910.0;

/// Canvas-space bubble layout `(centre x, centre y, radius)` per cluster, in
/// input order. Radii are proportional to `sqrt(document count)` and the
/// packed circles are scaled and translated as one rigid group into the map
/// area, so the non-overlap guarantee of [`crate::bubble::circle_pack`] is
/// preserved exactly.
pub fn bubble_layout(clusters: &[BubbleCluster]) -> DiscoveryResult<Vec<(f64, f64, f64)>> {
    if clusters.is_empty() {
        return Err(DiscoveryError::InvalidInput(
            "topic bubble map needs at least one cluster".into(),
        ));
    }
    if clusters.iter().any(|c| c.docs.is_empty()) {
        return Err(DiscoveryError::InvalidInput(
            "every bubble cluster needs at least one document".into(),
        ));
    }
    let radii: Vec<f64> = clusters
        .iter()
        .map(|c| (c.docs.len() as f64).sqrt())
        .collect();
    let centres = crate::bubble::circle_pack(&radii)?;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for (&(cx, cy), &r) in centres.iter().zip(&radii) {
        min_x = min_x.min(cx - r);
        min_y = min_y.min(cy - r);
        max_x = max_x.max(cx + r);
        max_y = max_y.max(cy + r);
    }
    let (box_w, box_h) = (
        (max_x - min_x).max(f64::MIN_POSITIVE),
        (max_y - min_y).max(f64::MIN_POSITIVE),
    );
    let scale = (BUBBLE_MAP_W / box_w).min(BUBBLE_MAP_H / box_h);
    let offset_x = BUBBLE_MAP_X0 + (BUBBLE_MAP_W - box_w * scale) / 2.0 - min_x * scale;
    let offset_y = BUBBLE_MAP_Y0 + (BUBBLE_MAP_H - box_h * scale) / 2.0 - min_y * scale;
    Ok(centres
        .iter()
        .zip(&radii)
        .map(|(&(cx, cy), &r)| (cx * scale + offset_x, cy * scale + offset_y, r * scale))
        .collect())
}

fn bubble_tooltip(index: usize, cluster: &BubbleCluster) -> String {
    let mut tip = format!(
        "Cluster {}: {} ({} documents)",
        index + 1,
        if cluster.keywords.is_empty() {
            "no keywords".to_string()
        } else {
            cluster.keywords.join(", ")
        },
        cluster.docs.len()
    );
    for doc in cluster.docs.iter().take(10) {
        tip.push('\n');
        tip.push_str(&doc.title);
        if let Some(url) = &doc.oa_url {
            // Same https-only surface as the link rendering (res-svg
            // safe_href): unsafe schemes are not echoed even as inert
            // tooltip text, so untrusted metadata leaves no trace of an
            // active URI anywhere in the document.
            let url = url.trim();
            if url.starts_with("https://")
                && !url.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                tip.push_str(" — ");
                tip.push_str(url);
            }
        }
    }
    if cluster.docs.len() > 10 {
        tip.push_str(&format!("\n… and {} more", cluster.docs.len() - 10));
    }
    tip
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let kept: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{kept}…")
    }
}

/// Interactive topic bubble map (T1-06) as a standalone SVG document.
///
/// Each bubble is sized by `sqrt(document count)`, coloured by cluster
/// (Okabe–Ito), labelled with up to three top keywords, and carries a
/// `<title>` tooltip listing its documents. The right-hand panel lists every
/// cluster with its documents; open-access titles link to their `https://`
/// URL. The layout is the deterministic [`bubble_layout`], so the same input
/// always yields byte-identical SVG. PDF/PNG conversion is the caller's job
/// via `res-svg`, exactly like the other Tier 1 renderers.
pub fn bubble_map_svg(clusters: &[BubbleCluster], title: &str) -> DiscoveryResult<String> {
    let layout = bubble_layout(clusters)?;
    let mut doc = SvgDoc::new(BUBBLE_W, BUBBLE_H).map_err(svg_err)?;
    doc.rect(0.0, 0.0, BUBBLE_W, BUBBLE_H, "#ffffff")
        .map_err(svg_err)?;
    doc.text_sized(20.0, 38.0, 20.0, title).map_err(svg_err)?;
    doc.text_sized(
        20.0,
        62.0,
        12.0,
        "Bubble area is proportional to the document count. Hover a bubble for its documents; open-access titles in the panel are links.",
    )
    .map_err(svg_err)?;

    for (i, ((cx, cy, r), cluster)) in layout.iter().zip(clusters).enumerate() {
        let colour = GROUPS[i % GROUPS.len()];
        doc.circle_linked(*cx, *cy, *r, colour, &bubble_tooltip(i, cluster), None)
            .map_err(svg_err)?;
        let shown = if *r >= 34.0 {
            3
        } else if *r >= 24.0 {
            2
        } else if *r >= 16.0 {
            1
        } else {
            0
        };
        let size = (r * 0.32).clamp(8.0, 15.0);
        for (line, keyword) in cluster.keywords.iter().take(shown).enumerate() {
            doc.text_centered(*cx, cy + size * ((line as f64) - 0.5), size, keyword)
                .map_err(svg_err)?;
        }
        if *r >= 30.0 {
            doc.text_centered(
                *cx,
                cy + r * 0.55,
                11.0,
                &format!("{} docs", cluster.docs.len()),
            )
            .map_err(svg_err)?;
        }
    }

    // Side panel: cluster legend + linked document list (space-guarded).
    doc.text_sized(BUBBLE_PANEL_X, 62.0, 14.0, "Clusters")
        .map_err(svg_err)?;
    let mut y = 86.0;
    let mut listed = 0usize;
    for (i, cluster) in clusters.iter().enumerate() {
        let block = 18.0 + 16.0 * (cluster.docs.len().min(4) as f64) + 10.0;
        if y + block > BUBBLE_H - 16.0 {
            break;
        }
        listed += 1;
        let colour = GROUPS[i % GROUPS.len()];
        doc.rect(BUBBLE_PANEL_X, y - 11.0, 12.0, 12.0, colour)
            .map_err(svg_err)?;
        let heading = format!(
            "Cluster {} — {} ({} docs)",
            i + 1,
            if cluster.keywords.is_empty() {
                "no keywords".to_string()
            } else {
                cluster.keywords.join(", ")
            },
            cluster.docs.len()
        );
        doc.text(BUBBLE_PANEL_X + 18.0, y, &heading)
            .map_err(svg_err)?;
        y += 16.0;
        for d in cluster.docs.iter().take(4) {
            doc.text_linked(
                BUBBLE_PANEL_X + 18.0,
                y,
                11.0,
                &truncate_chars(&d.title, 52),
                d.oa_url.as_deref(),
            )
            .map_err(svg_err)?;
            y += 16.0;
        }
        if cluster.docs.len() > 4 {
            doc.text_sized(
                BUBBLE_PANEL_X + 18.0,
                y,
                11.0,
                &format!("… and {} more (see bubble tooltip)", cluster.docs.len() - 4),
            )
            .map_err(svg_err)?;
            y += 16.0;
        }
        y += 8.0;
    }
    if listed < clusters.len() {
        doc.text_sized(
            BUBBLE_PANEL_X,
            BUBBLE_H - 20.0,
            11.0,
            &format!(
                "… and {} more clusters (see map tooltips)",
                clusters.len() - listed
            ),
        )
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
        assert!(svg.matches("<circle").count() >= 4);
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

    fn bubble_cluster(keywords: &[&str], docs: usize) -> BubbleCluster {
        BubbleCluster {
            keywords: keywords.iter().map(|k| k.to_string()).collect(),
            docs: (0..docs)
                .map(|i| BubbleDoc {
                    title: format!("Doc {i} <b>x</b>"),
                    oa_url: Some(format!("https://example.org/doc{i}")),
                })
                .collect(),
        }
    }

    #[test]
    fn bubble_layout_is_non_overlapping_with_sqrt_radii() -> DiscoveryResult<()> {
        let clusters = vec![
            bubble_cluster(&["a"], 1),
            bubble_cluster(&["b"], 4),
            bubble_cluster(&["c"], 9),
            bubble_cluster(&["d"], 16),
        ];
        let layout = bubble_layout(&clusters)?;
        assert_eq!(layout.len(), 4);
        // Radius is proportional to sqrt(count): 4 docs -> 2x, 16 docs -> 4x.
        let ratio = layout[1].2 / layout[0].2;
        assert!((ratio - 2.0).abs() < 1e-9, "ratio {ratio}");
        let ratio = layout[3].2 / layout[0].2;
        assert!((ratio - 4.0).abs() < 1e-9, "ratio {ratio}");
        for (i, (ax, ay, ar)) in layout.iter().enumerate() {
            for (bx, by, br) in layout.iter().skip(i + 1) {
                let dist = ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt();
                assert!(dist >= ar + br - 1e-6, "overlap between {i} and next");
            }
        }
        assert_eq!(layout, bubble_layout(&clusters)?);
        Ok(())
    }

    /// Golden-file assertion (§31): compares `actual` with the stored file
    /// under `tests/golden/`. Refresh with `GOLDEN_UPDATE=1 cargo test`.
    /// A missing golden panics with the content hex-encoded (160-char
    /// lines) so the file can be bootstrapped from CI logs.
    fn assert_golden(name: &str, actual: &str) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("golden")
            .join(name);
        if std::env::var_os("GOLDEN_UPDATE").is_some() {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("create golden dir");
            }
            std::fs::write(&path, actual).expect("write golden");
            return;
        }
        match std::fs::read_to_string(&path) {
            Ok(expected) => assert_eq!(
                expected, actual,
                "golden mismatch: {name} (refresh: GOLDEN_UPDATE=1 cargo test)"
            ),
            Err(_) => {
                let hex: String = actual.bytes().map(|b| format!("{b:02x}")).collect();
                for chunk in hex.as_bytes().chunks(160) {
                    println!(
                        "GOLDEN_HEX {name} {}",
                        std::str::from_utf8(chunk).expect("hex is ascii")
                    );
                }
                panic!("missing golden file {name}; hex harvested above");
            }
        }
    }

    #[test]
    fn bubble_map_svg_matches_golden() -> DiscoveryResult<()> {
        let clusters = vec![
            bubble_cluster(&["neural", "deep"], 2),
            bubble_cluster(&["graph"], 1),
        ];
        let svg = bubble_map_svg(&clusters, "Topics 2024")?;
        assert_golden("bubble_map.svg", &svg);
        Ok(())
    }

    #[test]
    fn bubble_map_svg_is_interactive_deterministic_and_escaped() -> DiscoveryResult<()> {
        let clusters = vec![
            bubble_cluster(&["neural", "deep", "learning"], 3),
            BubbleCluster {
                keywords: vec!["unsafe".into()],
                docs: vec![BubbleDoc {
                    title: "Evil".into(),
                    oa_url: Some("javascript:alert(1)".into()),
                }],
            },
        ];
        let svg1 = bubble_map_svg(&clusters, "Topics <2024>")?;
        let svg2 = bubble_map_svg(&clusters, "Topics <2024>")?;
        assert_eq!(svg1, svg2);
        assert!(svg1.contains("<title>Cluster 1: neural, deep, learning (3 documents)"));
        assert!(svg1.contains("&lt;b&gt;x&lt;/b&gt;"));
        assert!(!svg1.contains("<b>x</b>"));
        assert!(svg1.contains("<a href=\"https://example.org/doc0\""));
        assert!(!svg1.contains("javascript:"));
        assert!(svg1.contains("neural"));
        assert!(svg1.contains("3 docs"));
        Ok(())
    }

    #[test]
    fn bubble_map_rejects_empty_input() {
        assert!(bubble_map_svg(&[], "t").is_err());
        let empty = BubbleCluster {
            keywords: vec!["x".into()],
            docs: vec![],
        };
        assert!(bubble_map_svg(std::slice::from_ref(&empty), "t").is_err());
    }
}
