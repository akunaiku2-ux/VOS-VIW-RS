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
