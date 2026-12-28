//! SVG network-map rendering. See `docs/algorithms.md` §17.

use crate::error::{RenderError, Result};
use crate::kde::density_grid_cancellable;
use crate::labels::{place_labels_cancellable, LabelAnchor, LabelRequest};
use bibsna_model::{CancellationToken, Graph};
use std::collections::HashMap;

/// Categorical cluster palette (VOSviewer-like).
pub(crate) const PALETTE: [(&str, (u8, u8, u8)); 10] = [
    ("#d73027", (215, 48, 39)),
    ("#4575b4", (69, 117, 180)),
    ("#1a9850", (26, 152, 80)),
    ("#984ea3", (152, 78, 163)),
    ("#ff7f00", (255, 127, 0)),
    ("#a65628", (166, 86, 40)),
    ("#f781bf", (247, 129, 191)),
    ("#66a61e", (102, 166, 30)),
    ("#1b9e77", (27, 158, 119)),
    ("#7570b3", (117, 112, 179)),
];

pub(crate) fn cluster_hex(cluster: u32) -> &'static str {
    PALETTE[(cluster as usize) % PALETTE.len()].0
}

pub(crate) fn cluster_rgb(cluster: u32) -> (u8, u8, u8) {
    PALETTE[(cluster as usize) % PALETTE.len()].1
}

/// Escape XML text/attribute content.
pub(crate) fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// Shared validation + weight resolution for map renderers.
pub(crate) struct Prepared {
    pub weights: Vec<f64>,
    pub wmax: f64,
    pub index: HashMap<String, usize>,
}

pub(crate) fn prepare(
    graph: &Graph,
    positions: &[(f64, f64)],
    clusters: Option<&[u32]>,
    weights: Option<&[f64]>,
) -> Result<Prepared> {
    graph.validate()?;
    if positions.len() != graph.nodes.len() {
        return Err(RenderError::InvalidInput(format!(
            "positions length {} != node count {}",
            positions.len(),
            graph.nodes.len()
        )));
    }
    if let Some(c) = clusters {
        if c.len() != graph.nodes.len() {
            return Err(RenderError::InvalidInput(
                "clusters length must equal node count".to_string(),
            ));
        }
    }
    let index = graph.index_map();
    let weights: Vec<f64> = match weights {
        Some(w) => {
            if w.len() != graph.nodes.len() {
                return Err(RenderError::InvalidInput(
                    "weights length must equal node count".to_string(),
                ));
            }
            w.iter()
                .map(|v| if v.is_finite() { v.max(0.0) } else { 0.0 })
                .collect()
        }
        None => {
            // Undirected incident-edge count (self-loops count twice).
            let mut deg = vec![0.0f64; graph.nodes.len()];
            for e in &graph.edges {
                if let (Some(&u), Some(&v)) = (index.get(&e.source), index.get(&e.target)) {
                    deg[u] += 1.0;
                    deg[v] += 1.0;
                }
            }
            deg
        }
    };
    let wmax = weights.iter().copied().fold(0.0f64, f64::max);
    Ok(Prepared {
        weights,
        wmax,
        index,
    })
}

/// Node radius in pixels from weight (shared by SVG/PDF/PNG).
pub(crate) fn node_radius(weight: f64, wmax: f64) -> f64 {
    if wmax <= 0.0 {
        4.0
    } else {
        (2.0 + 8.0 * (weight.max(0.0) / wmax).sqrt()).clamp(2.0, 14.0)
    }
}

fn fmt(v: f64) -> String {
    format!("{v:.2}")
}

/// SVG rendering options.
#[derive(Debug, Clone)]
pub struct SvgOptions {
    pub width: u32,
    pub height: u32,
    pub show_labels: bool,
    pub show_heatmap: bool,
    /// KDE grid columns when the heatmap is shown.
    pub heatmap_cols: usize,
    pub background: String,
    pub font_family: String,
    pub title: Option<String>,
}

impl Default for SvgOptions {
    fn default() -> Self {
        Self {
            width: 960,
            height: 720,
            show_labels: true,
            show_heatmap: false,
            heatmap_cols: 48,
            background: "#ffffff".to_string(),
            font_family: "sans-serif".to_string(),
            title: None,
        }
    }
}

struct Transform {
    scale: f64,
    off_x: f64,
    off_y: f64,
    min_x: f64,
    min_y: f64,
    height: f64,
}

impl Transform {
    fn new(positions: &[(f64, f64)], width: f64, height: f64) -> Self {
        let pad = 24.0;
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        );
        for &(x, y) in positions {
            if x.is_finite() && y.is_finite() {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
        if !min_x.is_finite() {
            return Self {
                scale: 1.0,
                off_x: 0.0,
                off_y: 0.0,
                min_x: 0.0,
                min_y: 0.0,
                height,
            };
        }
        let span_x = (max_x - min_x).max(1e-9);
        let span_y = (max_y - min_y).max(1e-9);
        let avail_x = (width - 2.0 * pad).max(1.0);
        let avail_y = (height - 2.0 * pad).max(1.0);
        let scale = (avail_x / span_x).min(avail_y / span_y);
        let off_x = pad + (avail_x - span_x * scale) / 2.0;
        let off_y = pad + (avail_y - span_y * scale) / 2.0;
        Self {
            scale,
            off_x,
            off_y,
            min_x,
            min_y,
            height,
        }
    }
    /// Data → pixel (y flipped: SVG y grows downward).
    fn to_pixel(&self, x: f64, y: f64) -> (f64, f64) {
        let px = self.off_x + (x - self.min_x) * self.scale;
        let py = self.height - (self.off_y + (y - self.min_y) * self.scale);
        (px, py)
    }
}

fn heat_color(t: f64) -> (String, f64) {
    let stops: [(f64, (u8, u8, u8)); 3] = [
        (0.0, (255, 255, 200)),
        (0.5, (255, 140, 0)),
        (1.0, (210, 0, 0)),
    ];
    let t = t.clamp(0.0, 1.0);
    let (a, b, local_t) = if t < 0.5 {
        (stops[0].1, stops[1].1, t * 2.0)
    } else {
        (stops[1].1, stops[2].1, (t - 0.5) * 2.0)
    };
    let mix = |u: u8, v: u8| -> u8 { (u as f64 + (v as f64 - u as f64) * local_t).round() as u8 };
    (
        format!(
            "#{:02x}{:02x}{:02x}",
            mix(a.0, b.0),
            mix(a.1, b.1),
            mix(a.2, b.2)
        ),
        0.10 + 0.45 * t,
    )
}

fn check_svg_cancellation(token: &CancellationToken) -> Result<()> {
    token.check().map_err(|error| match error {
        bibsna_model::ModelError::Cancelled => RenderError::Cancelled,
        other => RenderError::from(other),
    })
}

/// Render a network map as SVG.
pub fn render_svg(
    graph: &Graph,
    positions: &[(f64, f64)],
    clusters: Option<&[u32]>,
    weights: Option<&[f64]>,
    options: &SvgOptions,
) -> Result<String> {
    render_svg_cancellable(
        graph,
        positions,
        clusters,
        weights,
        options,
        &CancellationToken::new(),
    )
    .expect("fresh cancellation token cannot be cancelled")
}

/// Cancellable SVG render. Cancellation is checked at the entry, per 256
/// edges, per 256 nodes, per 256 placed labels, per 1.024 heatmap points via
/// `density_grid_cancellable`, and before returning.
pub fn render_svg_cancellable(
    graph: &Graph,
    positions: &[(f64, f64)],
    clusters: Option<&[u32]>,
    weights: Option<&[f64]>,
    options: &SvgOptions,
    token: &CancellationToken,
) -> Result<String> {
    check_svg_cancellation(token)?;
    let prep = prepare(graph, positions, clusters, weights)?;
    let (w_px, h_px) = (options.width.max(1) as f64, options.height.max(1) as f64);
    let mut out = String::new();
    out.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" role=\"img\">\n",
        options.width, options.height, options.width, options.height
    ));
    out.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
        options.width,
        options.height,
        escape_xml(&options.background)
    ));
    if let Some(title) = &options.title {
        out.push_str(&format!(
            "<text x=\"12\" y=\"22\" font-family=\"{}\" font-size=\"15\" font-weight=\"bold\" fill=\"#222222\">{}</text>\n",
            escape_xml(&options.font_family),
            escape_xml(title)
        ));
    }
    check_svg_cancellation(token)?;
    if positions.is_empty() {
        out.push_str("</svg>\n");
        return Ok(out);
    }
    let tr = Transform::new(positions, w_px, h_px);
    let pixels: Vec<(f64, f64)> = positions.iter().map(|&(x, y)| tr.to_pixel(x, y)).collect();
    check_svg_cancellation(token)?;
    let (min_x, min_y) = (tr.min_x, tr.min_y);
    let max_x = positions
        .iter()
        .map(|p| p.0)
        .fold(f64::NEG_INFINITY, f64::max);
    let max_y = positions
        .iter()
        .map(|p| p.1)
        .fold(f64::NEG_INFINITY, f64::max);

    if options.show_heatmap {
        let cols = options.heatmap_cols.max(1);
        let span_x = (max_x - min_x).max(1e-9);
        let span_y = (max_y - min_y).max(1e-9);
        let rows = ((cols as f64 * span_y / span_x) as usize).clamp(1, 200);
        let grid = density_grid_cancellable(
            positions,
            &prep.weights,
            min_x,
            max_x,
            min_y,
            max_y,
            cols,
            rows,
            0.0,
            token,
        )?;
        let gmax = grid.iter().flatten().copied().fold(0.0f64, f64::max);
        if gmax > 0.0 {
            let cw = span_x / cols as f64;
            let ch = span_y / rows as f64;
            for (r, row) in grid.iter().enumerate() {
                for (c, &v) in row.iter().enumerate() {
                    let t = v / gmax;
                    if t <= 0.0 {
                        continue;
                    }
                    let (fill, opacity) = heat_color(t);
                    let x0 = min_x + cw * c as f64;
                    let y0 = min_y + ch * r as f64;
                    let (px0, py_top) = tr.to_pixel(x0, y0 + ch);
                    let cell_w = cw * tr.scale + 0.5;
                    let cell_h = ch * tr.scale + 0.5;
                    out.push_str(&format!(
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" fill-opacity=\"{}\"/>\n",
                        fmt(px0),
                        fmt(py_top),
                        fmt(cell_w),
                        fmt(cell_h),
                        fill,
                        fmt(opacity)
                    ));
                }
            }
        }
    }

    // Edges under nodes.
    let max_ew = graph
        .edges
        .iter()
        .map(|e| {
            if e.weight.is_finite() {
                e.weight.abs()
            } else {
                0.0
            }
        })
        .fold(0.0f64, f64::max);
    for (edge_index, e) in graph.edges.iter().enumerate() {
        if edge_index % 256 == 0 {
            check_svg_cancellation(token)?;
        }
        let (Some(&u), Some(&v)) = (prep.index.get(&e.source), prep.index.get(&e.target)) else {
            continue;
        };
        let norm = if max_ew > 0.0 {
            (e.weight.abs() / max_ew).clamp(0.0, 1.0)
        } else {
            0.0
        };
        out.push_str(&format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#999999\" stroke-width=\"1\" stroke-opacity=\"{}\"/>\n",
            fmt(pixels[u].0),
            fmt(pixels[u].1),
            fmt(pixels[v].0),
            fmt(pixels[v].1),
            fmt(0.12 + 0.5 * norm)
        ));
    }

    // Nodes ascending weight (large on top).
    let mut order: Vec<usize> = (0..graph.nodes.len()).collect();
    order.sort_by(|&a, &b| {
        prep.weights[a]
            .total_cmp(&prep.weights[b])
            .then_with(|| a.cmp(&b))
    });
    for (node_index, &i) in order.iter().enumerate() {
        if node_index % 256 == 0 {
            check_svg_cancellation(token)?;
        }
        let node = &graph.nodes[i];
        let cluster = clusters.map(|c| c[i]).unwrap_or(0);
        let r = node_radius(prep.weights[i], prep.wmax);
        out.push_str(&format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"#ffffff\" stroke-width=\"0.5\"><title>{}</title></circle>\n",
            fmt(pixels[i].0),
            fmt(pixels[i].1),
            fmt(r),
            cluster_hex(cluster),
            escape_xml(&node.label)
        ));
    }

    if options.show_labels {
        let font_size = 11.0;
        let requests: Vec<LabelRequest> = graph
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| LabelRequest {
                id: node.id.clone(),
                label: node.label.clone(),
                x: pixels[i].0,
                y: pixels[i].1,
                priority: prep.weights[i],
                font_size,
            })
            .collect();
        for (placed_index, placed) in place_labels_cancellable(&requests, token)?
            .into_iter()
            .enumerate()
        {
            if placed_index % 256 == 0 {
                check_svg_cancellation(token)?;
            }
            let (anchor_attr, text_x) = match placed.anchor {
                LabelAnchor::Above | LabelAnchor::Below => ("middle", placed.x),
                LabelAnchor::Right => ("start", placed.x - placed.width / 2.0),
                LabelAnchor::Left => ("end", placed.x + placed.width / 2.0),
            };
            out.push_str(&format!(
                "<text x=\"{}\" y=\"{}\" font-family=\"{}\" font-size=\"11\" fill=\"#333333\" text-anchor=\"{}\">{}</text>\n",
                fmt(text_x),
                fmt(placed.y + font_size * 0.35),
                escape_xml(&options.font_family),
                anchor_attr,
                escape_xml(&placed.label)
            ));
        }
    }
    check_svg_cancellation(token)?;
    out.push_str("</svg>\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge};

    fn sample() -> (Graph, Vec<(f64, f64)>) {
        let mut b = GraphBuilder::new(false);
        b.add_node("a", "Alpha & Co");
        b.add_node("b", "Be<ta");
        b.add_node("c", "Gamma");
        b.add_edge(GraphEdge::new("a", "b", 2.0)).expect("e");
        b.add_edge(GraphEdge::new("b", "c", 1.0)).expect("e");
        (b.build(), vec![(0.0, 0.0), (1.0, 0.5), (2.0, 0.0)])
    }

    #[test]
    fn renders_nodes_edges_and_escapes() {
        let (g, pos) = sample();
        let svg =
            render_svg(&g, &pos, Some(&[0, 0, 1]), None, &SvgOptions::default()).expect("svg");
        assert!(svg.starts_with("<svg"));
        assert_eq!(svg.matches("<circle").count(), 3);
        assert_eq!(svg.matches("<line").count(), 2);
        assert!(svg.contains("Alpha &amp; Co"));
        assert!(svg.contains("Be&lt;ta"));
        assert!(!svg.contains("Be<ta"));
        assert!(svg.ends_with("</svg>\n"));
    }

    #[test]
    fn heatmap_and_title_render() {
        let (g, pos) = sample();
        let opts = SvgOptions {
            show_heatmap: true,
            title: Some("My Map <2024>".to_string()),
            ..Default::default()
        };
        let svg = render_svg(&g, &pos, None, None, &opts).expect("svg");
        assert!(svg.contains("My Map &lt;2024&gt;"));
        // Heatmap rects beyond the background rect exist.
        assert!(svg.matches("<rect").count() > 1);
    }

    #[test]
    fn empty_graph_and_mismatch() {
        let b = GraphBuilder::new(false);
        let g = b.build();
        let svg = render_svg(&g, &[], None, None, &SvgOptions::default()).expect("svg");
        assert!(svg.starts_with("<svg"));
        assert!(!svg.contains("<circle"));

        let (g2, _) = sample();
        assert!(render_svg(&g2, &[(0.0, 0.0)], None, None, &SvgOptions::default()).is_err());
        assert!(render_svg(
            &g2,
            &[(0.0, 0.0); 3],
            Some(&[0]),
            None,
            &SvgOptions::default()
        )
        .is_err());
    }
}
