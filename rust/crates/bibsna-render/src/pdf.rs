//! Minimal PDF 1.4 network-map writer (hand-written, no dependencies).
//! See `docs/algorithms.md` §17. Text uses the core Helvetica font with
//! WinAnsi assumptions; non-ASCII glyphs degrade to `?` (documented).

use crate::error::{RenderError, Result};
use crate::svg::{cluster_rgb, prepare};
use bibsna_model::{CancellationToken, Graph};

fn check_pdf_cancellation(token: &CancellationToken) -> Result<()> {
    token.check().map_err(|error| match error {
        bibsna_model::ModelError::Cancelled => RenderError::Cancelled,
        other => RenderError::from(other),
    })
}

/// PDF rendering options (page units are PostScript points).
#[derive(Debug, Clone)]
pub struct PdfOptions {
    pub page_width: f64,
    pub page_height: f64,
    pub margin: f64,
    pub show_labels: bool,
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            page_width: 612.0,
            page_height: 792.0,
            margin: 36.0,
            show_labels: true,
        }
    }
}

fn n2(v: f64) -> String {
    format!("{v:.2}")
}

fn num(v: f64) -> String {
    if v.fract() == 0.0 && v.is_finite() {
        format!("{}", v as i64)
    } else {
        n2(v)
    }
}

fn sanitize_pdf_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\n' | '\r' | '\t' => out.push(' '),
            c if (' '..='~').contains(&c) => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

/// Render a network map as a single-page PDF document.
pub fn render_pdf(
    graph: &Graph,
    positions: &[(f64, f64)],
    clusters: Option<&[u32]>,
    weights: Option<&[f64]>,
    options: &PdfOptions,
) -> Result<Vec<u8>> {
    render_pdf_cancellable(
        graph,
        positions,
        clusters,
        weights,
        options,
        &CancellationToken::new(),
    )
    .expect("fresh cancellation token cannot be cancelled")
}

/// Cancellable PDF render. Cancellation is checked at the entry, per 1.024
/// points in the bounds scan, per 256 edges, per 256 nodes, per 256 labels,
/// and before returning.
pub fn render_pdf_cancellable(
    graph: &Graph,
    positions: &[(f64, f64)],
    clusters: Option<&[u32]>,
    weights: Option<&[f64]>,
    options: &PdfOptions,
    token: &CancellationToken,
) -> Result<Vec<u8>> {
    check_pdf_cancellation(token)?;
    let prep = prepare(graph, positions, clusters, weights)?;
    let pw = options.page_width.max(72.0);
    let ph = options.page_height.max(72.0);
    let margin_raw = if options.margin.is_finite() {
        options.margin
    } else {
        0.0
    };
    let margin = margin_raw.clamp(0.0, (pw / 4.0).min(ph / 4.0));

    // Data → page transform (PDF y grows upward; no flip needed).
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for (index, &(x, y)) in positions.iter().enumerate() {
        if index % 1024 == 0 {
            check_pdf_cancellation(token)?;
        }
        if x.is_finite() && y.is_finite() {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    let (scale, off_x, off_y) = if min_x.is_finite() {
        let span_x = (max_x - min_x).max(1e-9);
        let span_y = (max_y - min_y).max(1e-9);
        let s = ((pw - 2.0 * margin) / span_x)
            .min((ph - 2.0 * margin) / span_y)
            .clamp(0.0, 1.0e6);
        let ox = margin + ((pw - 2.0 * margin) - span_x * s) / 2.0;
        let oy = margin + ((ph - 2.0 * margin) - span_y * s) / 2.0;
        (s, ox, oy)
    } else {
        (1.0, margin, margin)
    };
    let to_page = |x: f64, y: f64| -> (f64, f64) {
        (off_x + (x - min_x) * scale, off_y + (y - min_y) * scale)
    };
    let pixels: Vec<(f64, f64)> = positions.iter().map(|&(x, y)| to_page(x, y)).collect();
    check_pdf_cancellation(token)?;

    let mut content = String::new();
    content.push_str("1 1 1 rg 0 0 ");
    content.push_str(&num(pw));
    content.push(' ');
    content.push_str(&num(ph));
    content.push_str(" re f\n");
    // Edges.
    content.push_str("0.65 0.65 0.65 RG 0.7 w\n");
    for (edge_index, e) in graph.edges.iter().enumerate() {
        if edge_index % 256 == 0 {
            check_pdf_cancellation(token)?;
        }
        let (Some(&u), Some(&v)) = (prep.index.get(&e.source), prep.index.get(&e.target)) else {
            continue;
        };
        content.push_str(&format!(
            "{} {} m {} {} l S\n",
            n2(pixels[u].0),
            n2(pixels[u].1),
            n2(pixels[v].0),
            n2(pixels[v].1)
        ));
    }
    // Node discs (ascending weight, large on top).
    let mut order: Vec<usize> = (0..graph.nodes.len()).collect();
    order.sort_by(|&a, &b| {
        prep.weights[a]
            .total_cmp(&prep.weights[b])
            .then_with(|| a.cmp(&b))
    });
    for (node_index, &i) in order.iter().enumerate() {
        if node_index % 256 == 0 {
            check_pdf_cancellation(token)?;
        }
        let cluster = clusters.map(|c| c[i]).unwrap_or(0);
        let (r8, g8, b8) = cluster_rgb(cluster);
        let r = crate::svg::node_radius(prep.weights[i], prep.wmax);
        let (cx, cy) = pixels[i];
        let k = 0.5522847498307936 * r;
        content.push_str(&format!(
            "{:.3} {:.3} {:.3} rg\n",
            r8 as f64 / 255.0,
            g8 as f64 / 255.0,
            b8 as f64 / 255.0
        ));
        content.push_str(&format!(
            "{} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c h f\n",
            n2(cx + r), n2(cy),
            n2(cx + r), n2(cy + k), n2(cx + k), n2(cy + r), n2(cx), n2(cy + r),
            n2(cx - k), n2(cy + r), n2(cx - r), n2(cy + k), n2(cx - r), n2(cy),
            n2(cx - r), n2(cy - k), n2(cx - k), n2(cy - r), n2(cx), n2(cy - r),
            n2(cx + k), n2(cy - r), n2(cx + r), n2(cy - k), n2(cx + r), n2(cy)
        ));
    }
    // Labels (centered above each node, Helvetica 9pt).
    if options.show_labels {
        for (i, node) in graph.nodes.iter().enumerate() {
            if i % 256 == 0 {
                check_pdf_cancellation(token)?;
            }
            let r = crate::svg::node_radius(prep.weights[i], prep.wmax);
            let tw = node.label.chars().count() as f64 * 9.0 * 0.5;
            let x = pixels[i].0 - tw / 2.0;
            let y = pixels[i].1 + r + 2.0;
            content.push_str(&format!(
                "BT /F1 9 Tf 0.2 0.2 0.2 rg 1 0 0 1 {} {} Tm ({}) Tj ET\n",
                n2(x),
                n2(y),
                sanitize_pdf_text(&node.label)
            ));
        }
    }

    let objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
            num(pw),
            num(ph)
        ),
        format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            content
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_string(),
    ];

    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n");
    let mut offsets = [0usize; 6];
    for (i, obj) in objects.iter().enumerate() {
        offsets[i + 1] = out.len();
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(obj.as_bytes());
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_pos = out.len();
    let mut xref = String::new();
    xref.push_str("xref\n0 6\n");
    xref.push_str("0000000000 65535 f \n");
    for &off in &offsets[1..] {
        xref.push_str(&format!("{:010} 00000 n \n", off));
    }
    xref.push_str("trailer\n<< /Size 6 /Root 1 0 R >>\n");
    xref.push_str(&format!("startxref\n{xref_pos}\n%%EOF\n"));
    check_pdf_cancellation(token)?;
    out.extend_from_slice(xref.as_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge};

    fn sample() -> (Graph, Vec<(f64, f64)>) {
        let mut b = GraphBuilder::new(false);
        b.add_node("a", "Alpha (test)");
        b.add_node("b", "Beta");
        b.add_edge(GraphEdge::new("a", "b", 1.0)).expect("e");
        (b.build(), vec![(0.0, 0.0), (1.0, 1.0)])
    }

    #[test]
    fn pdf_header_eof_and_xref() {
        let (g, pos) = sample();
        let bytes = render_pdf(&g, &pos, None, None, &PdfOptions::default()).expect("pdf");
        assert!(bytes.starts_with(b"%PDF-1.4\n"));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.trim_end().ends_with("%%EOF"));
        assert!(text.contains("xref"));
        assert!(text.contains("/MediaBox [0 0 612 792]"));
        assert!(text.contains("\\(test\\)"));
        assert!(bytes.len() > 300);
    }

    #[test]
    fn pdf_empty_and_mismatch() {
        let b = GraphBuilder::new(false);
        let g = b.build();
        let bytes = render_pdf(&g, &[], None, None, &PdfOptions::default()).expect("pdf");
        assert!(bytes.starts_with(b"%PDF-1.4"));
        let (g2, _) = sample();
        assert!(render_pdf(&g2, &[(0.0, 0.0)], None, None, &PdfOptions::default()).is_err());
    }
}
