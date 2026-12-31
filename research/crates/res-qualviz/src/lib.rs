//! `res-qualviz` — qualitative & mixed-methods visualisation
//! (addendum v1.1: T4-07 .. T4-10).
//!
//! Pure functions over in-memory code trees and coded segments
//! (mirroring `qual_codes` / `qual_segments` in `res-db` V001):
//!
//! * **T4-07** code-hierarchy **sunburst** (polar arcs) and squarified
//!   **treemap** (Bruls et al. 2000) with WCAG-contrastadaptive labels;
//! * **T4-08** **code matrix** browser (documents/sources/years × codes)
//!   whose cells carry `data-cell-key="{row}|{code}"` for the X-02
//!   evidence drill-down click path;
//! * **T4-09** **document portrait** (100-cell grid or proportional
//!   strip) mapping character ranges onto document position, splitting
//!   overlapped cells vertically;
//! * **T4-10** **joint display**: quant stats per group beside 2–3
//!   representative excerpts, exported as SVG, HTML, or spreadsheet
//!   rows.
//!
//! SVGs are assembled as raw strings (with XML escaping) because the
//! matrix needs `data-cell-key` attributes the shared `res-svg`
//! builder intentionally does not emit. All numbers are formatted
//! finite-checked; all user text is escaped.

use std::collections::BTreeMap;
use thiserror::Error;

/// Feature identifiers owned by this crate.
pub const MODULE_IDS: [&str; 4] = ["T4-07", "T4-08", "T4-09", "T4-10"];

/// Errors for qualitative visualisation.
#[derive(Debug, Error, PartialEq)]
pub enum QualVizError {
    /// Input violates a documented precondition.
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

/// One qualitative code (mirrors a `qual_codes` row).
#[derive(Debug, Clone, PartialEq)]
pub struct QualCode {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    /// `#rrggbb` colour assigned in the coding UI.
    pub color_hex: String,
}

/// One coded segment (mirrors a `qual_segments` row; character offsets
/// are Unicode scalar indices, not bytes).
#[derive(Debug, Clone, PartialEq)]
pub struct QualSegment {
    pub id: String,
    pub paper_id: String,
    pub code_id: String,
    pub source_field: String,
    pub char_start: usize,
    pub char_end: usize,
    pub excerpt_text: String,
}

/// How segment counts propagate through the code tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountMode {
    /// Count includes descendants (parent shows the whole subtree).
    Inclusive,
    /// Count includes only segments coded directly with this code.
    Exclusive,
}

/// A code-tree node with computed counts.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeNode {
    pub code: QualCode,
    pub children: Vec<CodeNode>,
    /// Segments coded directly with this code.
    pub exclusive: usize,
    /// Exclusive + all descendants.
    pub inclusive: usize,
}

impl CodeNode {
    /// Weight under the requested counting mode.
    pub fn weight(&self, mode: CountMode) -> usize {
        match mode {
            CountMode::Inclusive => self.inclusive,
            CountMode::Exclusive => self.exclusive,
        }
    }
}

fn validate_hex(colour: &str) -> Result<(), QualVizError> {
    let ok = colour.len() == 7
        && colour.starts_with('#')
        && colour[1..].chars().all(|c| c.is_ascii_hexdigit());
    if ok {
        Ok(())
    } else {
        Err(QualVizError::InvalidInput(format!(
            "invalid colour_hex '{colour}' (expected #rrggbb)"
        )))
    }
}

/// Build the code forest from flat codes + segments.
///
/// Segment counts are validated against the code set; cycles and
/// unknown parents are rejected.
pub fn build_tree(
    codes: &[QualCode],
    segments: &[QualSegment],
) -> Result<Vec<CodeNode>, QualVizError> {
    let mut by_id: BTreeMap<&str, &QualCode> = BTreeMap::new();
    for code in codes {
        validate_hex(&code.color_hex)?;
        if by_id.insert(code.id.as_str(), code).is_some() {
            return Err(QualVizError::InvalidInput(format!(
                "duplicate code id '{}'",
                code.id
            )));
        }
    }
    let mut exclusive: BTreeMap<&str, usize> = BTreeMap::new();
    for seg in segments {
        if !by_id.contains_key(seg.code_id.as_str()) {
            return Err(QualVizError::InvalidInput(format!(
                "segment '{}' references unknown code '{}'",
                seg.id, seg.code_id
            )));
        }
        *exclusive.entry(seg.code_id.as_str()).or_insert(0) += 1;
    }
    // Parent links + cycle detection via DFS colouring.
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Unvisited,
        Visiting,
        Done,
    }
    let mut marks: BTreeMap<&str, Mark> = codes
        .iter()
        .map(|c| (c.id.as_str(), Mark::Unvisited))
        .collect();
    fn visit<'a>(
        id: &'a str,
        by_id: &BTreeMap<&'a str, &'a QualCode>,
        marks: &mut BTreeMap<&'a str, Mark>,
    ) -> Result<(), QualVizError> {
        match marks.get(id) {
            Some(Mark::Done) => return Ok(()),
            Some(Mark::Visiting) => {
                return Err(QualVizError::InvalidInput(format!(
                    "cycle in code hierarchy at '{id}'"
                )));
            }
            _ => {}
        }
        marks.insert(id, Mark::Visiting);
        if let Some(code) = by_id.get(id)
            && let Some(parent) = &code.parent_id
        {
            if !by_id.contains_key(parent.as_str()) {
                return Err(QualVizError::InvalidInput(format!(
                    "code '{}' references unknown parent '{}'",
                    id, parent
                )));
            }
            visit(parent.as_str(), by_id, marks)?;
        }
        marks.insert(id, Mark::Done);
        Ok(())
    }
    for code in codes {
        visit(code.id.as_str(), &by_id, &mut marks)?;
    }
    fn build<'a>(
        code: &'a QualCode,
        children_of: &BTreeMap<Option<&'a str>, Vec<&'a QualCode>>,
        exclusive: &BTreeMap<&'a str, usize>,
    ) -> CodeNode {
        let kids: Vec<CodeNode> = children_of
            .get(&Some(code.id.as_str()))
            .map(|kids| {
                kids.iter()
                    .map(|k| build(k, children_of, exclusive))
                    .collect()
            })
            .unwrap_or_default();
        let own = exclusive.get(code.id.as_str()).copied().unwrap_or(0);
        let inclusive = own + kids.iter().map(|k| k.inclusive).sum::<usize>();
        CodeNode {
            code: code.clone(),
            children: kids,
            exclusive: own,
            inclusive,
        }
    }
    let mut children_of: BTreeMap<Option<&str>, Vec<&QualCode>> = BTreeMap::new();
    for code in codes {
        children_of
            .entry(code.parent_id.as_deref())
            .or_default()
            .push(code);
    }
    Ok(children_of
        .get(&None)
        .map(|roots| {
            roots
                .iter()
                .map(|r| build(r, &children_of, &exclusive))
                .collect()
        })
        .unwrap_or_default())
}

// --------------------------------------------------------------- helpers

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

fn num(v: f64) -> String {
    if v.is_finite() {
        format!("{v:.2}")
    } else {
        "0.00".to_string()
    }
}

fn svg_open(width: f64, height: f64) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">",
        num(width),
        num(height),
        num(width),
        num(height)
    )
}

/// WCAG relative luminance of a `#rrggbb` colour.
pub fn relative_luminance(hex: &str) -> f64 {
    let channel = |s: &str| -> f64 {
        let v = u8::from_str_radix(s, 16).unwrap_or(0) as f64 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let h = hex.trim_start_matches('#');
    if h.len() != 6 {
        return 0.0;
    }
    0.2126 * channel(&h[0..2]) + 0.7152 * channel(&h[2..4]) + 0.0722 * channel(&h[4..6])
}

/// Contrasting label colour (white on dark fills, near-black on light).
pub fn contrast_text(hex: &str) -> &'static str {
    if relative_luminance(hex) < 0.35 {
        "#FFFFFF"
    } else {
        "#111111"
    }
}

fn check_size(width: f64, height: f64) -> Result<(), QualVizError> {
    if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
        Ok(())
    } else {
        Err(QualVizError::InvalidInput(
            "canvas dimensions must be positive and finite".to_string(),
        ))
    }
}

// ----------------------------------------------------------------- T4-07

fn sunburst_arc(cx: f64, cy: f64, r_in: f64, r_out: f64, a0: f64, a1: f64) -> String {
    let steps = ((a1 - a0).abs() * 24.0).ceil().clamp(2.0, 64.0) as usize;
    let mut pts: Vec<String> = Vec::new();
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * i as f64 / steps as f64;
        pts.push(format!(
            "{},{}",
            num(cx + r_out * a.cos()),
            num(cy + r_out * a.sin())
        ));
    }
    for i in (0..=steps).rev() {
        let a = a0 + (a1 - a0) * i as f64 / steps as f64;
        pts.push(format!(
            "{},{}",
            num(cx + r_in * a.cos()),
            num(cy + r_in * a.sin())
        ));
    }
    format!("M{}Z", pts.join("L"))
}

#[allow(clippy::too_many_arguments)]
fn sunburst_node(
    node: &CodeNode,
    mode: CountMode,
    cx: f64,
    cy: f64,
    r_in: f64,
    r_out: f64,
    a0: f64,
    a1: f64,
    total: f64,
    out: &mut String,
) {
    let w = node.weight(mode) as f64;
    if w <= 0.0 || total <= 0.0 || a1 <= a0 {
        return;
    }
    let colour = &node.code.color_hex;
    let mid = (a0 + a1) / 2.0;
    let d = sunburst_arc(cx, cy, r_in, r_out, a0, a1);
    out.push_str(&format!(
        "<path d=\"{d}\" fill=\"{}\" stroke=\"#FFFFFF\" stroke-width=\"1\"><title>{} ({})</title></path>",
        esc(colour),
        esc(&node.code.name),
        node.weight(mode)
    ));
    let _ = mid;
    let band = r_out - r_in;
    let mut cursor = a0;
    for child in &node.children {
        let cw = child.weight(mode) as f64;
        if cw <= 0.0 {
            continue;
        }
        let span = (a1 - a0) * cw / w;
        sunburst_node(
            child,
            mode,
            cx,
            cy,
            r_in + band,
            r_out + band,
            cursor,
            cursor + span,
            total,
            out,
        );
        cursor += span;
    }
}

fn tree_depth(node: &CodeNode) -> usize {
    1 + node.children.iter().map(tree_depth).max().unwrap_or(0)
}

/// Sunburst diagram sized `width`×`height` over the code forest.
pub fn sunburst_svg(
    roots: &[CodeNode],
    mode: CountMode,
    width: f64,
    height: f64,
) -> Result<String, QualVizError> {
    check_size(width, height)?;
    let total: usize = roots.iter().map(|r| r.weight(mode)).sum();
    let depth = roots.iter().map(tree_depth).max().unwrap_or(1).max(1);
    let cx = width / 2.0;
    let cy = height / 2.0;
    let radius = (width.min(height) / 2.0 - 4.0).max(1.0);
    let r0 = radius * 0.16;
    let band = (radius - r0) / depth as f64;
    let mut out = svg_open(width, height);
    out.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>",
        num(width),
        num(height)
    ));
    if total > 0 {
        let mut cursor = -std::f64::consts::FRAC_PI_2;
        for root in roots {
            let w = root.weight(mode) as f64;
            if w <= 0.0 {
                continue;
            }
            let span = 2.0 * std::f64::consts::PI * w / total as f64;
            sunburst_node(
                root,
                mode,
                cx,
                cy,
                r0,
                r0 + band,
                cursor,
                cursor + span,
                total as f64,
                &mut out,
            );
            cursor += span;
        }
    }
    out.push_str("</svg>");
    Ok(out)
}

#[derive(Clone, Copy)]
struct RectF {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn worst_row(areas: &[f64], side: f64) -> f64 {
    let sum: f64 = areas.iter().sum();
    if sum <= 0.0 || side <= 0.0 {
        return f64::INFINITY;
    }
    let max = areas.iter().copied().fold(0.0f64, f64::max);
    let min = areas.iter().copied().fold(f64::INFINITY, f64::min);
    (side * side * max / (sum * sum)).max((sum * sum) / (side * side * min))
}

/// Squarified treemap layout (Bruls–Huizing–van Wijk 2000): writes
/// `(rect, node)` leaves into `out`.
fn squarify<'a>(items: &[(&'a CodeNode, f64)], rect: RectF, out: &mut Vec<(RectF, &'a CodeNode)>) {
    if items.is_empty() || rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let total: f64 = items.iter().map(|i| i.1).sum();
    if total <= 0.0 {
        return;
    }
    let scale = rect.w * rect.h / total;
    let areas: Vec<f64> = items.iter().map(|i| i.1 * scale).collect();
    let side = rect.w.min(rect.h);
    // Grow the current row while it improves the worst aspect ratio.
    let mut row: Vec<usize> = vec![0];
    let mut idx = 1;
    while idx < areas.len() {
        let mut trial = row.clone();
        trial.push(idx);
        let trial_areas: Vec<f64> = trial.iter().map(|&i| areas[i]).collect();
        let row_areas: Vec<f64> = row.iter().map(|&i| areas[i]).collect();
        if worst_row(&trial_areas, side) <= worst_row(&row_areas, side) {
            row.push(idx);
            idx += 1;
        } else {
            break;
        }
    }
    let row_area: f64 = row.iter().map(|&i| areas[i]).sum();
    let horiz = rect.w >= rect.h;
    let (row_w, row_h) = if horiz {
        (row_area / rect.h, rect.h)
    } else {
        (rect.w, row_area / rect.w)
    };
    let mut cursor = if horiz { rect.y } else { rect.x };
    for &i in &row {
        let (w, h) = if horiz {
            (row_w, areas[i] / row_w.max(1e-12))
        } else {
            (areas[i] / row_h.max(1e-12), row_h)
        };
        let cell = if horiz {
            RectF {
                x: rect.x,
                y: cursor,
                w,
                h,
            }
        } else {
            RectF {
                x: cursor,
                y: rect.y,
                w,
                h,
            }
        };
        cursor += if horiz { h } else { w };
        out.push((cell, items[i].0));
    }
    let rest = RectF {
        x: if horiz { rect.x + row_w } else { rect.x },
        y: if horiz { rect.y } else { rect.y + row_h },
        w: if horiz {
            (rect.w - row_w).max(0.0)
        } else {
            rect.w
        },
        h: if horiz {
            rect.h
        } else {
            (rect.h - row_h).max(0.0)
        },
    };
    squarify(&items[row.len()..], rest, out);
}

fn treemap_node(node: &CodeNode, mode: CountMode, rect: RectF, out: &mut String, font: f64) {
    let items: Vec<(&CodeNode, f64)> = node
        .children
        .iter()
        .filter(|c| c.weight(mode) > 0)
        .map(|c| (c, c.weight(mode) as f64))
        .collect();
    if items.is_empty() {
        return;
    }
    let mut leaves: Vec<(RectF, &CodeNode)> = Vec::new();
    squarify(&items, rect, &mut leaves);
    for (cell, child) in leaves {
        if child.children.is_empty() || mode == CountMode::Exclusive {
            let colour = &child.code.color_hex;
            out.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"#FFFFFF\" stroke-width=\"1\"><title>{} ({})</title></rect>",
                num(cell.x),
                num(cell.y),
                num(cell.w.max(0.0)),
                num(cell.h.max(0.0)),
                esc(colour),
                esc(&child.code.name),
                child.weight(mode)
            ));
            if cell.w > font * 4.0 && cell.h > font * 1.4 {
                out.push_str(&format!(
                    "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"{}\" text-anchor=\"middle\">{}</text>",
                    num(cell.x + cell.w / 2.0),
                    num(cell.y + cell.h / 2.0 + font * 0.35),
                    num(font),
                    contrast_text(colour),
                    esc(&child.code.name)
                ));
            }
        } else {
            treemap_node(child, mode, cell, out, font);
        }
    }
}

/// Squarified treemap sized `width`×`height`; leaves are childless
/// codes (inclusive mode) or every code (exclusive mode).
pub fn treemap_svg(
    roots: &[CodeNode],
    mode: CountMode,
    width: f64,
    height: f64,
) -> Result<String, QualVizError> {
    check_size(width, height)?;
    let font = (width.min(height) * 0.035).clamp(8.0, 16.0);
    let mut out = svg_open(width, height);
    out.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>",
        num(width),
        num(height)
    ));
    let items: Vec<(&CodeNode, f64)> = roots
        .iter()
        .filter(|r| r.weight(mode) > 0)
        .map(|r| (r, r.weight(mode) as f64))
        .collect();
    let mut leaves: Vec<(RectF, &CodeNode)> = Vec::new();
    squarify(
        &items,
        RectF {
            x: 0.0,
            y: 0.0,
            w: width,
            h: height,
        },
        &mut leaves,
    );
    for (cell, root) in leaves {
        if root.children.is_empty() || mode == CountMode::Exclusive {
            let colour = &root.code.color_hex;
            out.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"#FFFFFF\" stroke-width=\"1\"><title>{} ({})</title></rect>",
                num(cell.x),
                num(cell.y),
                num(cell.w.max(0.0)),
                num(cell.h.max(0.0)),
                esc(colour),
                esc(&root.code.name),
                root.weight(mode)
            ));
        } else {
            treemap_node(root, mode, cell, &mut out, font);
        }
    }
    out.push_str("</svg>");
    Ok(out)
}

// ----------------------------------------------------------------- T4-08

/// Row dimension of the code matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowDim {
    Document,
    Source,
    Year,
}

/// Minimal paper reference for matrix row labelling.
#[derive(Debug, Clone, PartialEq)]
pub struct MatrixPaper {
    pub id: String,
    pub title: String,
    pub year: Option<i64>,
}

/// Code matrix browser SVG. Cells carry
/// `data-cell-key="{row_key}|{code_id}"` for drill-down routing (X-02).
pub fn code_matrix_svg(
    codes: &[QualCode],
    segments: &[QualSegment],
    papers: &[MatrixPaper],
    dim: RowDim,
    width: f64,
    height: f64,
) -> Result<String, QualVizError> {
    check_size(width, height)?;
    for code in codes {
        validate_hex(&code.color_hex)?;
    }
    // Row keys in first-appearance order.
    let paper_by_id: BTreeMap<&str, &MatrixPaper> =
        papers.iter().map(|p| (p.id.as_str(), p)).collect();
    let row_key_of = |seg: &QualSegment| -> String {
        match dim {
            RowDim::Document => seg.paper_id.clone(),
            RowDim::Source => seg.source_field.clone(),
            RowDim::Year => paper_by_id
                .get(seg.paper_id.as_str())
                .and_then(|p| p.year)
                .map(|y| y.to_string())
                .unwrap_or_else(|| "unknown".to_string()),
        }
    };
    let mut rows: Vec<String> = Vec::new();
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for seg in segments {
        let rk = row_key_of(seg);
        if !rows.contains(&rk) {
            rows.push(rk.clone());
        }
        *counts.entry((rk, seg.code_id.clone())).or_insert(0) += 1;
    }
    let row_label = |key: &str| -> String {
        match dim {
            RowDim::Document => paper_by_id
                .get(key)
                .map(|p| {
                    let t: String = p.title.chars().take(28).collect();
                    if p.title.chars().count() > 28 {
                        format!("{t}…")
                    } else {
                        t
                    }
                })
                .unwrap_or_else(|| key.to_string()),
            _ => key.to_string(),
        }
    };
    let font = (width.min(height) * 0.03).clamp(8.0, 15.0);
    let margin_l = font * 16.0;
    let margin_t = font * 5.0;
    let nrows = rows.len().max(1);
    let ncols = codes.len().max(1);
    let cell_w = ((width - margin_l - font) / ncols as f64).max(4.0);
    let cell_h = ((height - margin_t - font) / nrows as f64).max(4.0);
    let max_count = counts.values().copied().max().unwrap_or(0).max(1);
    let max_r = cell_w.min(cell_h) * 0.42;
    let mut out = svg_open(width, height);
    out.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>",
        num(width),
        num(height)
    ));
    // Column headers (rotated labels).
    for (ci, code) in codes.iter().enumerate() {
        let x = margin_l + (ci as f64 + 0.5) * cell_w;
        let y = margin_t - font * 0.4;
        out.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"#222222\" text-anchor=\"end\" transform=\"rotate(-35 {} {})\" >{}</text>",
            num(x),
            num(y),
            num(font * 0.85),
            num(x),
            num(y),
            esc(&code.name)
        ));
    }
    for (ri, row_key) in rows.iter().enumerate() {
        let y0 = margin_t + ri as f64 * cell_h;
        out.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"#222222\" text-anchor=\"end\">{}</text>",
            num(margin_l - font * 0.6),
            num(y0 + cell_h / 2.0 + font * 0.35),
            num(font * 0.85),
            esc(&row_label(row_key))
        ));
        for (ci, code) in codes.iter().enumerate() {
            let cx = margin_l + (ci as f64 + 0.5) * cell_w;
            let cy = y0 + cell_h / 2.0;
            let key = format!("{row_key}|{}", code.id);
            let count = counts
                .get(&(row_key.clone(), code.id.clone()))
                .copied()
                .unwrap_or(0);
            if count > 0 {
                let r = max_r * (count as f64 / max_count as f64).sqrt();
                out.push_str(&format!(
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" data-cell-key=\"{}\"><title>{} × {}: {} segments</title></circle>",
                    num(cx),
                    num(cy),
                    num(r.max(1.0)),
                    esc(&code.color_hex),
                    esc(&key),
                    esc(&row_label(row_key)),
                    esc(&code.name),
                    count
                ));
            } else {
                out.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#F0F0F0\" stroke=\"#DDDDDD\" data-cell-key=\"{}\"/>",
                    num(cx - max_r),
                    num(cy - max_r * 0.4),
                    num(max_r * 2.0),
                    num(max_r * 0.8),
                    esc(&key)
                ));
            }
        }
    }
    out.push_str("</svg>");
    Ok(out)
}

// ----------------------------------------------------------------- T4-09

/// Document portrait layout mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortraitMode {
    /// 10×10 grid of 100 cells over the document span.
    Grid100,
    /// One proportional lane per code.
    Strip,
}

/// Code segment projected onto a document (character offsets).
#[derive(Debug, Clone, PartialEq)]
pub struct PortraitSegment {
    pub code_id: String,
    pub char_start: usize,
    pub char_end: usize,
}

/// Document portrait / code-sequence strip SVG. Overlapping codes in
/// one cell split the cell vertically in half (first two codes).
pub fn document_portrait_svg(
    codes: &[QualCode],
    segments: &[PortraitSegment],
    doc_len_chars: usize,
    mode: PortraitMode,
    width: f64,
    height: f64,
) -> Result<String, QualVizError> {
    check_size(width, height)?;
    let mut color_of: BTreeMap<&str, &str> = BTreeMap::new();
    for code in codes {
        validate_hex(&code.color_hex)?;
        color_of.insert(code.id.as_str(), code.color_hex.as_str());
    }
    for seg in segments {
        if !color_of.contains_key(seg.code_id.as_str()) {
            return Err(QualVizError::InvalidInput(format!(
                "portrait segment references unknown code '{}'",
                seg.code_id
            )));
        }
    }
    let doc_len = doc_len_chars.max(1) as f64;
    let mut out = svg_open(width, height);
    out.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>",
        num(width),
        num(height)
    ));
    match mode {
        PortraitMode::Grid100 => {
            let cols = 10.0;
            let rows_n = 10.0;
            let cw = width / cols;
            let ch = height / rows_n;
            for cell in 0..100usize {
                let start = cell as f64 * doc_len / 100.0;
                let end = (cell + 1) as f64 * doc_len / 100.0;
                let covering: Vec<&PortraitSegment> = segments
                    .iter()
                    .filter(|s| (s.char_start as f64) < end && (s.char_end as f64) > start)
                    .collect();
                let cx = (cell % 10) as f64 * cw;
                let cy = (cell / 10) as f64 * ch;
                match covering.len() {
                    0 => {
                        out.push_str(&format!(
                            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#F5F5F5\" stroke=\"#E0E0E0\"/>",
                            num(cx),
                            num(cy),
                            num(cw),
                            num(ch)
                        ));
                    }
                    1 => {
                        out.push_str(&format!(
                            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"#FFFFFF\"/>",
                            num(cx),
                            num(cy),
                            num(cw),
                            num(ch),
                            esc(color_of.get(covering[0].code_id.as_str()).copied().unwrap_or("#999999"))
                        ));
                    }
                    _ => {
                        let half = cw / 2.0;
                        for (j, seg) in covering.iter().take(2).enumerate() {
                            out.push_str(&format!(
                                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"#FFFFFF\"/>",
                                num(cx + j as f64 * half),
                                num(cy),
                                num(half),
                                num(ch),
                                esc(color_of.get(seg.code_id.as_str()).copied().unwrap_or("#999999"))
                            ));
                        }
                    }
                }
            }
        }
        PortraitMode::Strip => {
            let mut lanes: Vec<&str> = Vec::new();
            for seg in segments {
                if !lanes.contains(&seg.code_id.as_str()) {
                    lanes.push(seg.code_id.as_str());
                }
            }
            let n = lanes.len().max(1);
            let lh = height / n as f64;
            for (li, code_id) in lanes.iter().enumerate() {
                let y = li as f64 * lh;
                out.push_str(&format!(
                    "<rect x=\"0\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#F5F5F5\"/>",
                    num(y),
                    num(width),
                    num(lh)
                ));
                for seg in segments.iter().filter(|s| s.code_id == *code_id) {
                    let x0 = seg.char_start as f64 / doc_len * width;
                    let x1 =
                        (seg.char_end.max(seg.char_start + 1) as f64 / doc_len * width).min(width);
                    out.push_str(&format!(
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"#FFFFFF\"/>",
                        num(x0),
                        num(y),
                        num((x1 - x0).max(1.0)),
                        num(lh),
                        esc(color_of.get(code_id).copied().unwrap_or("#999999"))
                    ));
                }
            }
        }
    }
    out.push_str("</svg>");
    Ok(out)
}

// ----------------------------------------------------------------- T4-10

/// Quantitativesummary for one joint-display group.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuantStats {
    pub n: usize,
    pub mean: f64,
    pub median: f64,
    pub q1: f64,
    pub q3: f64,
}

/// One representative qualitative excerpt.
#[derive(Debug, Clone, PartialEq)]
pub struct JointExcerpt {
    pub doc_id: String,
    pub excerpt_text: String,
}

/// One joint-display row.
#[derive(Debug, Clone, PartialEq)]
pub struct JointRow {
    pub group: String,
    pub quant: QuantStats,
    pub excerpts: Vec<JointExcerpt>,
}

/// Summarise numeric values into joint-display statistics.
pub fn quant_stats(values: &[f64]) -> QuantStats {
    let n = values.len();
    if n == 0 {
        return QuantStats {
            n: 0,
            mean: 0.0,
            median: 0.0,
            q1: 0.0,
            q3: 0.0,
        };
    }
    let mean = res_studio::stats::mean(values);
    let sorted = res_studio::stats::sorted(values);
    QuantStats {
        n,
        mean,
        median: res_studio::stats::quantile_sorted(&sorted, 0.5),
        q1: res_studio::stats::quantile_sorted(&sorted, 0.25),
        q3: res_studio::stats::quantile_sorted(&sorted, 0.75),
    }
}

/// Build joint-display rows from (group, values, excerpts) triples,
/// keeping at most 3 excerpts per group (spec: 2–3 representative).
pub fn build_joint_display(groups: Vec<(String, Vec<f64>, Vec<JointExcerpt>)>) -> Vec<JointRow> {
    groups
        .into_iter()
        .map(|(group, values, mut excerpts)| {
            excerpts.truncate(3);
            JointRow {
                group,
                quant: quant_stats(&values),
                excerpts,
            }
        })
        .collect()
}

/// Spreadsheet-ready rows: [Group, n, Mean, Median, Q1, Q3, Excerpts].
pub fn joint_display_rows(rows: &[JointRow]) -> Vec<[String; 7]> {
    rows.iter()
        .map(|r| {
            let excerpts = r
                .excerpts
                .iter()
                .map(|e| format!("[{}] {}", e.doc_id, e.excerpt_text))
                .collect::<Vec<_>>()
                .join("\n\n");
            [
                r.group.clone(),
                r.quant.n.to_string(),
                format!("{:.3}", r.quant.mean),
                format!("{:.3}", r.quant.median),
                format!("{:.3}", r.quant.q1),
                format!("{:.3}", r.quant.q3),
                excerpts,
            ]
        })
        .collect()
}

fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(8);
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.lines() {
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                current = word.to_string();
            }
            while current.chars().count() > max_chars {
                let cut: String = current.chars().take(max_chars).collect();
                lines.push(cut);
                current = current.chars().skip(max_chars).collect();
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Joint display as a clean HTML table (all text escaped).
pub fn joint_display_html(rows: &[JointRow], title: &str) -> String {
    let mut out = String::from("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">");
    out.push_str(&format!("<title>{}</title></head><body>", esc(title)));
    out.push_str(&format!("<h1>{}</h1>", esc(title)));
    out.push_str(
        "<table border=\"1\" cellspacing=\"0\" cellpadding=\"6\"><thead><tr><th>Group</th><th>n</th><th>Mean</th><th>Median</th><th>Q1</th><th>Q3</th><th>Excerpts</th></tr></thead><tbody>",
    );
    for row in rows {
        out.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td><td>",
            esc(&row.group),
            row.quant.n,
            row.quant.mean,
            row.quant.median,
            row.quant.q1,
            row.quant.q3
        ));
        for ex in &row.excerpts {
            out.push_str(&format!(
                "<p>[{}] {}</p>",
                esc(&ex.doc_id),
                esc(&ex.excerpt_text)
            ));
        }
        out.push_str("</td></tr>");
    }
    out.push_str("</tbody></table></body></html>");
    out
}

/// Joint display as SVG (table layout with wrapped excerpts).
pub fn joint_display_svg(
    rows: &[JointRow],
    title: &str,
    width: f64,
    height: f64,
) -> Result<String, QualVizError> {
    check_size(width, height)?;
    let font = (width * 0.011).clamp(9.0, 15.0);
    let margin = font * 1.2;
    let col_group_w = width * 0.14;
    let col_num_w = width * 0.055;
    let col_excerpt_x = margin + col_group_w + col_num_w * 5.0;
    let excerpt_w = width - col_excerpt_x - margin;
    let chars_per_line = (excerpt_w / (font * 0.55)).floor().max(10.0) as usize;
    let line_h = font * 1.35;
    // Row heights from wrapped excerpt lines.
    let mut row_lines: Vec<Vec<String>> = Vec::new();
    let mut total_h = font * 4.0;
    for row in rows {
        let mut lines: Vec<String> = Vec::new();
        for ex in &row.excerpts {
            let wrapped = wrap_text(&ex.excerpt_text, chars_per_line);
            for (i, l) in wrapped.into_iter().enumerate() {
                if i == 0 {
                    lines.push(format!("[{}] {l}", ex.doc_id));
                } else {
                    lines.push(l);
                }
            }
            lines.push(String::new());
        }
        total_h += (lines.len().max(1) as f64 + 1.2) * line_h;
        row_lines.push(lines);
    }
    let height = height.max(total_h);
    let mut out = svg_open(width, height);
    out.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>",
        num(width),
        num(height)
    ));
    out.push_str(&format!(
        "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"#111111\">{}</text>",
        num(margin),
        num(font * 2.0),
        num(font * 1.25),
        esc(title)
    ));
    let headers = ["Group", "n", "Mean", "Median", "Q1", "Q3", "Excerpts"];
    let mut hx = margin;
    let hy = font * 3.1;
    out.push_str(&format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#EEEEEE\"/>",
        num(margin),
        num(hy - font * 0.9),
        num(width - 2.0 * margin),
        num(font * 1.4)
    ));
    for (i, h) in headers.iter().enumerate() {
        let w = if i == 0 {
            col_group_w
        } else if i < 6 {
            col_num_w
        } else {
            excerpt_w
        };
        out.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"#111111\">{}</text>",
            num(hx + font * 0.3),
            num(hy),
            num(font * 0.9),
            esc(h)
        ));
        hx += w;
    }
    let mut y = hy + line_h * 1.4;
    for (row, lines) in rows.iter().zip(&row_lines) {
        let row_h = (lines.len().max(1) as f64 + 1.2) * line_h;
        out.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#CCCCCC\"/>",
            num(margin),
            num(y - line_h * 0.95),
            num(width - 2.0 * margin),
            num(row_h)
        ));
        let baseline = y + font * 0.35;
        out.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"#111111\">{}</text>",
            num(margin + font * 0.3),
            num(baseline),
            num(font * 0.9),
            esc(&row.group)
        ));
        let nums = [
            row.quant.n.to_string(),
            format!("{:.2}", row.quant.mean),
            format!("{:.2}", row.quant.median),
            format!("{:.2}", row.quant.q1),
            format!("{:.2}", row.quant.q3),
        ];
        for (i, v) in nums.iter().enumerate() {
            out.push_str(&format!(
                "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"#111111\">{}</text>",
                num(margin + col_group_w + i as f64 * col_num_w + font * 0.3),
                num(baseline),
                num(font * 0.9),
                esc(v)
            ));
        }
        let mut ly = baseline;
        for line in lines {
            if !line.is_empty() {
                out.push_str(&format!(
                    "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"#333333\">{}</text>",
                    num(col_excerpt_x + font * 0.3),
                    num(ly),
                    num(font * 0.85),
                    esc(line)
                ));
            }
            ly += line_h;
        }
        y += row_h;
    }
    out.push_str("</svg>");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(id: &str, parent: Option<&str>, name: &str, colour: &str) -> QualCode {
        QualCode {
            id: id.to_string(),
            parent_id: parent.map(str::to_string),
            name: name.to_string(),
            color_hex: colour.to_string(),
        }
    }

    fn seg(id: &str, code: &str, start: usize, end: usize) -> QualSegment {
        QualSegment {
            id: id.to_string(),
            paper_id: "p1".to_string(),
            code_id: code.to_string(),
            source_field: "abstract".to_string(),
            char_start: start,
            char_end: end,
            excerpt_text: "some excerpt".to_string(),
        }
    }

    fn sample() -> (Vec<QualCode>, Vec<QualSegment>) {
        let codes = vec![
            code("A", None, "Tema A", "#2166AC"),
            code("A1", Some("A"), "Sub A1", "#92C5DE"),
            code("A2", Some("A"), "Sub A2", "#F4A582"),
            code("B", None, "Tema B", "#D6604D"),
        ];
        let segments = vec![
            seg("s1", "A1", 0, 10),
            seg("s2", "A1", 20, 30),
            seg("s3", "A2", 40, 50),
            seg("s4", "B", 60, 70),
            seg("s5", "B", 80, 90),
            seg("s6", "B", 100, 110),
        ];
        (codes, segments)
    }

    #[test]
    fn tree_counts_propagate() {
        let (codes, segments) = sample();
        let roots = build_tree(&codes, &segments).expect("tree");
        assert_eq!(roots.len(), 2);
        let a = &roots[0];
        assert_eq!(a.exclusive, 0);
        assert_eq!(a.inclusive, 3);
        assert_eq!(a.children.len(), 2);
        assert_eq!(a.children[0].inclusive, 2);
        assert_eq!(roots[1].inclusive, 3);
    }

    #[test]
    fn tree_rejects_cycle_and_unknown() {
        let cyclic = vec![
            code("X", Some("Y"), "X", "#111111"),
            code("Y", Some("X"), "Y", "#222222"),
        ];
        assert!(matches!(
            build_tree(&cyclic, &[]),
            Err(QualVizError::InvalidInput(_))
        ));
        let orphan = vec![code("X", Some("ZZ"), "X", "#111111")];
        assert!(matches!(
            build_tree(&orphan, &[]),
            Err(QualVizError::InvalidInput(_))
        ));
        let bad_colour = vec![code("X", None, "X", "red")];
        assert!(matches!(
            build_tree(&bad_colour, &[]),
            Err(QualVizError::InvalidInput(_))
        ));
        let (codes, _) = sample();
        assert!(matches!(
            build_tree(&codes, &[seg("s", "NOPE", 0, 1)]),
            Err(QualVizError::InvalidInput(_))
        ));
    }

    #[test]
    fn sunburst_and_treemap_render() {
        let (codes, segments) = sample();
        let roots = build_tree(&codes, &segments).expect("tree");
        let sun = sunburst_svg(&roots, CountMode::Inclusive, 400.0, 400.0).expect("sun");
        assert!(sun.contains("<path"), "sunburst paths");
        assert!(sun.contains("Sub A1"));
        let sun_ex = sunburst_svg(&roots, CountMode::Exclusive, 400.0, 400.0).expect("sun ex");
        assert!(sun_ex.contains("Tema B"));
        let tree = treemap_svg(&roots, CountMode::Inclusive, 600.0, 400.0).expect("treemap");
        assert!(tree.contains("<rect"), "treemap rects");
        assert!(tree.contains("Sub A1") || tree.contains("Tema B"));
        // Deterministic.
        let again = sunburst_svg(&roots, CountMode::Inclusive, 400.0, 400.0).expect("sun2");
        assert_eq!(sun, again);
    }

    #[test]
    fn contrast_text_flips_with_luminance() {
        assert_eq!(contrast_text("#000000"), "#FFFFFF");
        assert_eq!(contrast_text("#FFFFFF"), "#111111");
        assert_eq!(contrast_text("#2166AC"), "#FFFFFF");
        assert!((relative_luminance("#FFFFFF") - 1.0).abs() < 1e-9);
    }

    #[test]
    fn matrix_cells_carry_keys() {
        let (codes, segments) = sample();
        let papers = vec![MatrixPaper {
            id: "p1".to_string(),
            title: "Keberlanjutan Pendidikan".to_string(),
            year: Some(2024),
        }];
        let svg = code_matrix_svg(&codes, &segments, &papers, RowDim::Document, 600.0, 400.0)
            .expect("matrix");
        assert!(svg.contains("data-cell-key=\"p1|A1\""), "doc cell key");
        assert!(svg.contains("data-cell-key=\"p1|B\""));
        assert!(svg.contains("<circle"), "filled cells are circles");
        let by_year = code_matrix_svg(&codes, &segments, &papers, RowDim::Year, 600.0, 400.0)
            .expect("matrix year");
        assert!(by_year.contains("data-cell-key=\"2024|A1\""));
        let by_source = code_matrix_svg(&codes, &segments, &papers, RowDim::Source, 600.0, 400.0)
            .expect("matrix source");
        assert!(by_source.contains("data-cell-key=\"abstract|A1\""));
    }

    #[test]
    fn portrait_handles_multilingual_char_offsets() {
        // Indonesian + Arabic + Japanese prose. Segment offsets are in
        // Unicode scalar values (chars), mirroring caller-side windowing
        // over `str::chars()`; multibyte text must not panic or skew.
        let text = "Pendidikan karakter di sekolah menengah. \
            \u{627}\u{644}\u{62A}\u{639}\u{644}\u{64A}\u{645} \
            \u{655}\u{636}\u{628}\u{631} \u{308}\u{627}\u{644}\u{645}\u{62B}\u{627}\u{628}\u{631}\u{629} \
            \u{655}\u{644} \u{64A}\u{648}\u{645}. \
            \u{6559}\u{80B2}\u{306F}\u{5FCD}\u{8010}\u{3068}\u{7D99}\u{7D9A}\u{306B}\u{3088}\u{3063}\u{3066}\u{652F}\u{3048}\u{3089}\u{308C}\u{3066}\u{3044}\u{307E}\u{3059}\u{3002}";
        let total = text.chars().count();
        let third = total / 3;
        let codes = vec![
            code("ID", None, "ID", "#FF0000"),
            code("AR", None, "AR", "#00AA00"),
            code("JP", None, "JP", "#0000FF"),
        ];
        let segments = vec![
            PortraitSegment {
                code_id: "ID".into(),
                char_start: 0,
                char_end: third,
            },
            PortraitSegment {
                code_id: "AR".into(),
                char_start: third,
                char_end: 2 * third,
            },
            PortraitSegment {
                code_id: "JP".into(),
                char_start: 2 * third,
                char_end: total,
            },
        ];
        let svg = document_portrait_svg(
            &codes,
            &segments,
            total,
            PortraitMode::Grid100,
            500.0,
            300.0,
        )
        .expect("multilingual portrait renders");
        assert!(svg.contains("<rect"), "portrait body present");
    }

    #[test]
    fn portrait_grid_splits_overlaps() {
        let codes = vec![
            code("A", None, "A", "#FF0000"),
            code("B", None, "B", "#0000FF"),
        ];
        // doc 1000 chars; segments cover cell 0..10 (A) and 5..50 (B):
        // cell 0-4 have A only (with B absent), cells 1-4 overlap.
        let segments = vec![
            PortraitSegment {
                code_id: "A".into(),
                char_start: 0,
                char_end: 100,
            },
            PortraitSegment {
                code_id: "B".into(),
                char_start: 50,
                char_end: 500,
            },
        ];
        let svg =
            document_portrait_svg(&codes, &segments, 1000, PortraitMode::Grid100, 500.0, 500.0)
                .expect("portrait");
        assert!(svg.contains("#FF0000") && svg.contains("#0000FF"));
        // Overlapping cells produce two half-width rects: at least
        // 4 cells * 2 halves + single cells > 100 rects total.
        let rects = svg.matches("<rect").count();
        assert!(rects > 100, "overlap halves expected, got {rects}");
        let strip =
            document_portrait_svg(&codes, &segments, 1000, PortraitMode::Strip, 500.0, 200.0)
                .expect("strip");
        assert!(strip.contains("#FF0000"));
    }

    #[test]
    fn joint_display_stats_and_exports() {
        let rows = build_joint_display(vec![(
            "Kelompok intervensi".to_string(),
            vec![1.0, 2.0, 3.0, 4.0],
            vec![
                JointExcerpt {
                    doc_id: "d1".into(),
                    excerpt_text: "Pembelajaran <b>meningkat</b> & signifikan".into(),
                },
                JointExcerpt {
                    doc_id: "d2".into(),
                    excerpt_text: "Siswa lebih percaya diri".into(),
                },
            ],
        )]);
        assert_eq!(rows[0].quant.n, 4);
        assert_eq!(rows[0].quant.mean, 2.5);
        assert_eq!(rows[0].quant.median, 2.5);
        assert_eq!(rows[0].quant.q1, 1.75);
        assert_eq!(rows[0].quant.q3, 3.25);
        let html = joint_display_html(&rows, "Joint Display");
        assert!(html.contains("&lt;b&gt;"), "html escapes excerpt markup");
        assert!(html.contains("&amp;"));
        let svg = joint_display_svg(&rows, "Joint Display", 900.0, 300.0).expect("svg");
        assert!(svg.contains("Kelompok intervensi"));
        assert!(svg.contains("&lt;b&gt;"));
        let sheet = joint_display_rows(&rows);
        assert_eq!(sheet[0][0], "Kelompok intervensi");
        assert_eq!(sheet[0][1], "4");
    }

    #[test]
    fn module_ids_match_spec() {
        assert_eq!(MODULE_IDS, ["T4-07", "T4-08", "T4-09", "T4-10"]);
    }
}
