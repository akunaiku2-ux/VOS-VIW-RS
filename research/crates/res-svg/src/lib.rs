//! `res-svg` — deterministic publication SVG builder.
//!
//! Output is byte-stable for identical inputs (ADR-0201). All text is XML-escaped
//! and fill colours are validated, so untrusted labels cannot inject markup.

use std::fmt::Write as _;
use thiserror::Error;

/// SVG construction errors.
#[derive(Debug, Error, PartialEq)]
pub enum SvgError {
    /// Width or height is not a finite, strictly positive number.
    #[error("canvas size must be finite and > 0")]
    InvalidSize,
    /// A fill value is not `#rrggbb`.
    #[error("invalid colour `{0}` (expected #rrggbb)")]
    InvalidColour(String),
}

/// Escape the five XML special characters.
pub fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

/// Accepts only `#rrggbb` hexadecimal colours.
pub fn validate_colour(colour: &str) -> Result<(), SvgError> {
    let bytes = colour.as_bytes();
    let ok = bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit);
    if ok {
        Ok(())
    } else {
        Err(SvgError::InvalidColour(colour.to_string()))
    }
}

/// Incrementally built SVG document.
#[derive(Debug, Clone)]
pub struct SvgDoc {
    width: f64,
    height: f64,
    body: String,
}

impl SvgDoc {
    /// Start a document of `width` × `height` user units.
    pub fn new(width: f64, height: f64) -> Result<Self, SvgError> {
        if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
            return Err(SvgError::InvalidSize);
        }
        Ok(Self {
            width,
            height,
            body: String::new(),
        })
    }

    /// Filled rectangle.
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, fill: &str) -> Result<(), SvgError> {
        validate_colour(fill)?;
        let _ = writeln!(
            self.body,
            r#"  <rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" fill="{fill}"/>"#
        );
        Ok(())
    }

    /// Text label at `(x, y)`; the content is escaped.
    pub fn text(&mut self, x: f64, y: f64, content: &str) {
        let _ = writeln!(
            self.body,
            r#"  <text x="{x:.2}" y="{y:.2}" font-family="sans-serif" font-size="12">{}</text>"#,
            escape_xml(content)
        );
    }

    /// Render the complete document.
    pub fn finish(&self) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.2}\" height=\"{:.2}\" viewBox=\"0 0 {:.2} {:.2}\">\n{}</svg>\n",
            self.width, self.height, self.width, self.height, self.body
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_markup() {
        assert_eq!(
            escape_xml(r#"<a href="x">&'"#),
            "&lt;a href=&quot;x&quot;&gt;&amp;&apos;"
        );
    }

    #[test]
    fn rejects_bad_size_and_colour() {
        assert_eq!(SvgDoc::new(0.0, 10.0).unwrap_err(), SvgError::InvalidSize);
        assert_eq!(
            SvgDoc::new(f64::NAN, 10.0).unwrap_err(),
            SvgError::InvalidSize
        );
        let mut doc = SvgDoc::new(10.0, 10.0).expect("doc");
        assert!(doc.rect(0.0, 0.0, 1.0, 1.0, "red").is_err());
        assert!(doc.rect(0.0, 0.0, 1.0, 1.0, "#0072B2").is_ok());
    }

    #[test]
    fn output_is_deterministic_and_escaped() {
        let build = || {
            let mut doc = SvgDoc::new(100.0, 50.0).expect("doc");
            doc.rect(1.0, 2.0, 3.0, 4.0, "#009E73").expect("rect");
            doc.text(5.0, 6.0, "<script>");
            doc.finish()
        };
        let first = build();
        assert_eq!(first, build());
        assert!(first.starts_with("<svg "));
        assert!(first.contains("&lt;script&gt;"));
        assert!(!first.contains("<script>"));
    }
}
