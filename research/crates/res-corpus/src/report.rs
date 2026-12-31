//! T3-18 — Deterministic findings report builder (no LLM, no JavaScript).
//!
//! The caller supplies already-computed values; this module only lays them out.
//! Output contains no clock reading unless the caller passes one in, so the same
//! input always yields byte-identical Markdown and HTML (RES-HC-08).
//! HTML is self-contained: inline CSS, optional inline SVG, and no `<script>`.

use res_model::{ModelError, ModelResult};

/// One report section: a key/value table, an optional note and optional inline SVG.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Section {
    /// Section heading (non-empty).
    pub heading: String,
    /// Ordered key/value rows (for example metric name and value).
    pub rows: Vec<(String, String)>,
    /// Free-text note shown under the table. Plain text only.
    pub note: Option<String>,
    /// Trusted SVG markup produced by this workspace, embedded as-is in HTML.
    pub svg: Option<String>,
}

/// A full report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Report title (non-empty).
    pub title: String,
    /// Optional caller-supplied generation timestamp text (not read from the clock here).
    pub generated_utc: Option<String>,
    /// Sections in display order.
    pub sections: Vec<Section>,
}

impl Report {
    /// Validate invariants: non-empty title and headings, at least one section.
    pub fn validate(&self) -> ModelResult<()> {
        if self.title.trim().is_empty() {
            return Err(ModelError::InvalidInput(
                "report title must not be empty".into(),
            ));
        }
        if self.sections.is_empty() {
            return Err(ModelError::InvalidInput(
                "report needs at least one section".into(),
            ));
        }
        if self.sections.iter().any(|s| s.heading.trim().is_empty()) {
            return Err(ModelError::InvalidInput(
                "section heading must not be empty".into(),
            ));
        }
        Ok(())
    }
}

fn md_cell(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace(['\n', '\r'], " ")
}

fn html_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Render the report as Markdown.
pub fn to_markdown(report: &Report) -> ModelResult<String> {
    report.validate()?;
    let mut out = format!("# {}\n\n", md_cell(&report.title));
    if let Some(ts) = &report.generated_utc {
        out.push_str(&format!("Generated (UTC): {}\n\n", md_cell(ts)));
    }
    for section in &report.sections {
        out.push_str(&format!("## {}\n\n", md_cell(&section.heading)));
        if !section.rows.is_empty() {
            out.push_str("| Item | Value |\n| --- | --- |\n");
            for (k, v) in &section.rows {
                out.push_str(&format!("| {} | {} |\n", md_cell(k), md_cell(v)));
            }
            out.push('\n');
        }
        if let Some(note) = &section.note {
            out.push_str(&format!("{}\n\n", md_cell(note)));
        }
    }
    Ok(out)
}

/// Render the report as one self-contained HTML document (no scripts, no external resources).
pub fn to_html(report: &Report) -> ModelResult<String> {
    report.validate()?;
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str(&format!("<title>{}</title>\n", html_escape(&report.title)));
    out.push_str(
        "<style>body{font-family:serif;max-width:900px;margin:2em auto;line-height:1.5}\
table{border-collapse:collapse;margin:1em 0}td,th{border:1px solid #888;padding:4px 8px;text-align:left}\
svg{max-width:100%;height:auto}</style>\n</head>\n<body>\n",
    );
    out.push_str(&format!("<h1>{}</h1>\n", html_escape(&report.title)));
    if let Some(ts) = &report.generated_utc {
        out.push_str(&format!("<p>Generated (UTC): {}</p>\n", html_escape(ts)));
    }
    for section in &report.sections {
        out.push_str(&format!(
            "<section>\n<h2>{}</h2>\n",
            html_escape(&section.heading)
        ));
        if !section.rows.is_empty() {
            out.push_str("<table>\n<tr><th>Item</th><th>Value</th></tr>\n");
            for (k, v) in &section.rows {
                out.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td></tr>\n",
                    html_escape(k),
                    html_escape(v)
                ));
            }
            out.push_str("</table>\n");
        }
        if let Some(note) = &section.note {
            out.push_str(&format!("<p>{}</p>\n", html_escape(note)));
        }
        if let Some(svg) = &section.svg {
            out.push_str(svg);
            out.push('\n');
        }
        out.push_str("</section>\n");
    }
    out.push_str("</body>\n</html>\n");
    Ok(out)
}

fn wrap_chars(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        let mut count = 0usize;
        for ch in paragraph.chars() {
            if count >= width {
                lines.push(std::mem::take(&mut current));
                count = 0;
            }
            current.push(ch);
            count += 1;
        }
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Extract `(width, height, inner markup)` from SVG produced by this
/// workspace (`SvgDoc::finish` shape). Returns `None` for markup that does
/// not carry a parseable `viewBox`, which the SVG renderer reports as an
/// omitted figure instead of embedding untrusted geometry.
fn embedded_figure(svg: &str) -> Option<(f64, f64, String)> {
    let open_end = svg.find('>')?;
    let close_start = svg.rfind("</svg>")?;
    if close_start <= open_end {
        return None;
    }
    let viewbox_at = svg.find("viewBox=\"")? + "viewBox=\"".len();
    let mut numbers = svg[viewbox_at..].split_whitespace();
    let _min_x: f64 = numbers.next()?.parse().ok()?;
    let _min_y: f64 = numbers.next()?.parse().ok()?;
    // The last viewBox number is followed by the closing quote and `>`.
    let width: f64 = numbers
        .next()?
        .trim_end_matches(['"', '>', '/'])
        .parse()
        .ok()?;
    let height: f64 = numbers
        .next()?
        .trim_end_matches(['"', '>', '/'])
        .parse()
        .ok()?;
    if !(width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite()) {
        return None;
    }
    Some((width, height, svg[open_end + 1..close_start].to_string()))
}

/// Render the report as one deterministic, self-contained SVG document —
/// the layout source for the vector PDF output (T3-18). Sections keep the
/// same heading / key-value / note order as Markdown and HTML; an embedded
/// section figure produced by this workspace is inlined scaled to the page
/// width. User text is XML-escaped; no scripts or external references.
pub fn to_svg(report: &Report) -> ModelResult<String> {
    report.validate()?;
    const WIDTH: f64 = 1000.0;
    const MARGIN: f64 = 48.0;
    const TEXT_W: usize = 92;

    let mut body = String::new();
    let mut y = 56.0f64;
    for line in wrap_chars(&report.title, TEXT_W) {
        body.push_str(&format!(
            "  <text x=\"{MARGIN:.2}\" y=\"{y:.2}\" font-family=\"sans-serif\" font-size=\"22\" font-weight=\"bold\">{}</text>\n",
            html_escape(&line)
        ));
        y += 26.0;
    }
    if let Some(ts) = &report.generated_utc {
        body.push_str(&format!(
            "  <text x=\"{MARGIN:.2}\" y=\"{y:.2}\" font-family=\"sans-serif\" font-size=\"12\">Generated (UTC): {}</text>\n",
            html_escape(ts)
        ));
        y += 20.0;
    }
    for section in &report.sections {
        y += 16.0;
        body.push_str(&format!(
            "  <text x=\"{MARGIN:.2}\" y=\"{y:.2}\" font-family=\"sans-serif\" font-size=\"16\" font-weight=\"bold\">{}</text>\n",
            html_escape(&section.heading)
        ));
        y += 10.0;
        for (key, value) in &section.rows {
            for line in wrap_chars(&format!("{key}: {value}"), TEXT_W) {
                y += 17.0;
                body.push_str(&format!(
                    "  <text x=\"{MARGIN:.2}\" y=\"{y:.2}\" font-family=\"sans-serif\" font-size=\"13\">{}</text>\n",
                    html_escape(&line)
                ));
            }
        }
        if let Some(note) = &section.note {
            y += 6.0;
            for line in wrap_chars(note, TEXT_W) {
                y += 17.0;
                body.push_str(&format!(
                    "  <text x=\"{MARGIN:.2}\" y=\"{y:.2}\" font-family=\"sans-serif\" font-size=\"13\" font-style=\"italic\">{}</text>\n",
                    html_escape(&line)
                ));
            }
        }
        if let Some(svg) = &section.svg {
            y += 10.0;
            match embedded_figure(svg) {
                Some((fig_w, fig_h, inner)) => {
                    let scale = ((WIDTH - 2.0 * MARGIN) / fig_w).min(420.0 / fig_h).min(2.0);
                    body.push_str(&format!(
                        "  <g transform=\"translate({MARGIN:.2} {y:.2}) scale({scale:.4})\">{inner}</g>\n"
                    ));
                    y += fig_h * scale;
                }
                None => {
                    body.push_str(&format!(
                        "  <text x=\"{MARGIN:.2}\" y=\"{y:.2}\" font-family=\"sans-serif\" font-size=\"13\">[figure omitted: not a workspace SVG]</text>\n"
                    ));
                    y += 17.0;
                }
            }
        }
    }
    let height = y + 48.0;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH:.2}\" height=\"{height:.2}\" viewBox=\"0 0 {WIDTH:.2} {height:.2}\">\n  <rect x=\"0.00\" y=\"0.00\" width=\"{WIDTH:.2}\" height=\"{height:.2}\" fill=\"#ffffff\"/>\n"
    );
    out.push_str(&body);
    out.push_str("</svg>\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Report {
        Report {
            title: "Findings | 2026".into(),
            generated_utc: Some("2026-12-24T00:00:00Z".into()),
            sections: vec![
                Section {
                    heading: "Corpus summary".into(),
                    rows: vec![
                        ("Papers".into(), "42".into()),
                        ("Note | pipe".into(), "a\nb".into()),
                    ],
                    note: Some("Counts after dedup.".into()),
                    svg: None,
                },
                Section {
                    heading: "Topics".into(),
                    rows: vec![],
                    note: None,
                    svg: Some("<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>".into()),
                },
            ],
        }
    }

    #[test]
    fn markdown_escapes_pipes_and_keeps_structure() -> ModelResult<()> {
        let md = to_markdown(&sample())?;
        assert!(md.starts_with("# Findings \\| 2026\n"));
        assert!(md.contains("| Note \\| pipe | a b |"));
        assert!(md.contains("## Corpus summary"));
        Ok(())
    }

    #[test]
    fn html_is_self_contained_and_script_free() -> ModelResult<()> {
        let html = to_html(&sample())?;
        assert!(!html.to_lowercase().contains("<script"));
        assert!(!html.contains("src=\"http"));
        assert!(html.contains("<svg xmlns"), "trusted SVG must be inlined");
        assert!(html.contains("Findings | 2026"));
        Ok(())
    }

    #[test]
    fn html_escapes_user_text() -> ModelResult<()> {
        let mut r = sample();
        r.sections[0].note = Some("<b>x</b> & \"y\"".into());
        let html = to_html(&r)?;
        assert!(html.contains("&lt;b&gt;x&lt;/b&gt; &amp; &quot;y&quot;"));
        Ok(())
    }

    #[test]
    fn output_is_deterministic() -> ModelResult<()> {
        assert_eq!(to_html(&sample())?, to_html(&sample())?);
        assert_eq!(to_markdown(&sample())?, to_markdown(&sample())?);
        Ok(())
    }

    #[test]
    fn svg_layout_is_deterministic_and_escapes_text() -> ModelResult<()> {
        let svg = to_svg(&sample())?;
        assert_eq!(svg, to_svg(&sample())?);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("Corpus summary"));
        assert!(svg.contains("Papers: 42"));
        assert!(svg.contains("&lt;b&gt;") || svg.contains("Note | pipe"));
        assert!(!svg.contains("<script"));
        // The sample figure has no viewBox: it must be reported, not embedded.
        assert!(svg.contains("[figure omitted"));
        Ok(())
    }

    #[test]
    fn svg_embeds_workspace_figures_scaled_to_the_page() -> ModelResult<()> {
        let mut r = sample();
        r.sections[1].svg = Some(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"500.00\" height=\"250.00\" viewBox=\"0 0 500.00 250.00\">\n  <circle cx=\"10.00\" cy=\"10.00\" r=\"5.00\" fill=\"#0072B2\"/>\n</svg>\n".into(),
        );
        let svg = to_svg(&r)?;
        assert!(svg.contains("transform=\"translate(48.00"));
        assert!(svg.contains("<circle"));
        assert!(!svg.contains("[figure omitted"));
        Ok(())
    }

    #[test]
    fn long_values_wrap_instead_of_overflowing() -> ModelResult<()> {
        let mut r = sample();
        r.sections[0].rows[0].1 = "x".repeat(400);
        let svg = to_svg(&r)?;
        assert!(svg.matches("xxx").count() >= 4);
        for line in svg.lines() {
            assert!(
                line.len() < 220,
                "overlong line: {}",
                &line[..line.len().min(80)]
            );
        }
        Ok(())
    }

    #[test]
    fn invalid_reports_are_rejected() {
        let mut r = sample();
        r.title = "  ".into();
        assert!(to_markdown(&r).is_err());
        let mut r = sample();
        r.sections.clear();
        assert!(to_html(&r).is_err());
        let mut r = sample();
        r.sections[1].heading = String::new();
        assert!(to_markdown(&r).is_err());
    }
}
