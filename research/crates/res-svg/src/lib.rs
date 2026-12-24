//! `res-svg` — deterministic publication SVG builder.
//!
//! Output is byte-stable for identical inputs (ADR-0201). All text is XML-escaped
//! and every colour and coordinate is validated, so untrusted labels cannot
//! inject markup or non-finite geometry.

pub mod render;

use std::fmt::Write as _;
use thiserror::Error;

/// SVG construction errors.
#[derive(Debug, Error, PartialEq)]
pub enum SvgError {
    /// Width or height is not a finite, strictly positive number.
    #[error("canvas size must be finite and > 0")]
    InvalidSize,
    /// A fill or stroke value is not `#rrggbb`.
    #[error("invalid colour `{0}` (expected #rrggbb)")]
    InvalidColour(String),
    /// A coordinate or length is NaN or infinite.
    #[error("coordinate must be finite")]
    NonFinite,
    /// The SVG text could not be parsed or rendered.
    #[error("render failed: {0}")]
    Render(String),
    /// Raster resolution outside the supported 72..=600 DPI range.
    #[error("unsupported resolution {0} DPI (expected 72..=600)")]
    InvalidDpi(u32),
    /// The requested raster would exceed the pixel budget.
    #[error("raster is too large for the pixel budget")]
    TooLarge,
    /// The caller cancelled the job (RES-HC-10).
    #[error("operation cancelled")]
    Cancelled,
    /// Path data contains characters outside the allowed command set.
    #[error("path data contains unsupported characters")]
    InvalidPath,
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

/// Accepts `#rrggbb` or the literal `none`.
pub fn validate_paint(paint: &str) -> Result<(), SvgError> {
    if paint == "none" {
        Ok(())
    } else {
        validate_colour(paint)
    }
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

fn check_finite(values: &[f64]) -> Result<(), SvgError> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(SvgError::NonFinite)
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
        check_finite(&[x, y, w, h])?;
        let _ = writeln!(
            self.body,
            r#"  <rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" fill="{fill}"/>"#
        );
        Ok(())
    }

    /// Filled circle (traffic-light markers).
    pub fn circle(&mut self, cx: f64, cy: f64, r: f64, fill: &str) -> Result<(), SvgError> {
        validate_colour(fill)?;
        check_finite(&[cx, cy, r])?;
        let _ = writeln!(
            self.body,
            r#"  <circle cx="{cx:.2}" cy="{cy:.2}" r="{r:.2}" fill="{fill}"/>"#
        );
        Ok(())
    }

    /// Filled rectangle with a stroke outline of width 1.5.
    pub fn rect_stroked(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        fill: &str,
        stroke: &str,
    ) -> Result<(), SvgError> {
        validate_colour(fill)?;
        validate_colour(stroke)?;
        check_finite(&[x, y, w, h])?;
        let _ = writeln!(
            self.body,
            r#"  <rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" fill="{fill}" stroke="{stroke}" stroke-width="1.5"/>"#
        );
        Ok(())
    }

    /// Straight line segment with stroke width 1.5.
    pub fn line(
        &mut self,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        stroke: &str,
    ) -> Result<(), SvgError> {
        validate_colour(stroke)?;
        check_finite(&[x1, y1, x2, y2])?;
        let _ = writeln!(
            self.body,
            r#"  <line x1="{x1:.2}" y1="{y1:.2}" x2="{x2:.2}" y2="{y2:.2}" stroke="{stroke}" stroke-width="1.5"/>"#
        );
        Ok(())
    }

    /// Path with `M L C Q Z` commands. `fill` and `stroke` accept `#rrggbb` or `none`.
    pub fn path(
        &mut self,
        d: &str,
        fill: &str,
        stroke: &str,
        opacity: f64,
    ) -> Result<(), SvgError> {
        validate_paint(fill)?;
        validate_paint(stroke)?;
        let allowed = |c: char| {
            matches!(
                c,
                'M' | 'L' | 'C' | 'Q' | 'Z' | '0'..='9' | ' ' | '.' | '-' | ','
            )
        };
        if d.is_empty() || !d.chars().all(allowed) {
            return Err(SvgError::InvalidPath);
        }
        if !(opacity.is_finite() && (0.0..=1.0).contains(&opacity)) {
            return Err(SvgError::NonFinite);
        }
        let _ = writeln!(
            self.body,
            r#"  <path d="{d}" fill="{fill}" stroke="{stroke}" fill-opacity="{opacity:.3}"/>"#
        );
        Ok(())
    }

    /// Closed filled polygon (used for arrowheads). Needs at least three points.
    pub fn polygon(&mut self, points: &[(f64, f64)], fill: &str) -> Result<(), SvgError> {
        validate_colour(fill)?;
        let flat: Vec<f64> = points.iter().flat_map(|(x, y)| [*x, *y]).collect();
        check_finite(&flat)?;
        if points.len() < 3 {
            return Err(SvgError::NonFinite);
        }
        let mut list = String::new();
        for (x, y) in points {
            let _ = write!(list, "{x:.2},{y:.2} ");
        }
        let _ = writeln!(
            self.body,
            r#"  <polygon points="{}" fill="{fill}"/>"#,
            list.trim_end()
        );
        Ok(())
    }

    /// Text label at `(x, y)`; the content is escaped.
    pub fn text(&mut self, x: f64, y: f64, content: &str) -> Result<(), SvgError> {
        check_finite(&[x, y])?;
        let _ = writeln!(
            self.body,
            r#"  <text x="{x:.2}" y="{y:.2}" font-family="sans-serif" font-size="12">{}</text>"#,
            escape_xml(content)
        );
        Ok(())
    }

    /// Text label with an explicit font size (user units, must be > 0).
    pub fn text_sized(
        &mut self,
        x: f64,
        y: f64,
        size: f64,
        content: &str,
    ) -> Result<(), SvgError> {
        check_finite(&[x, y, size])?;
        if size <= 0.0 {
            return Err(SvgError::InvalidSize);
        }
        let _ = writeln!(
            self.body,
            r#"  <text x="{x:.2}" y="{y:.2}" font-family="sans-serif" font-size="{size:.2}">{}</text>"#,
            escape_xml(content)
        );
        Ok(())
    }

    /// Text rotated by `angle` degrees around its anchor (used for band labels).
    pub fn text_rotated(
        &mut self,
        x: f64,
        y: f64,
        angle: f64,
        content: &str,
    ) -> Result<(), SvgError> {
        check_finite(&[x, y, angle])?;
        let _ = writeln!(
            self.body,
            r#"  <text transform="rotate({angle:.2} {x:.2} {y:.2})" x="{x:.2}" y="{y:.2}" text-anchor="middle" font-family="sans-serif" font-size="13">{}</text>"#,
            escape_xml(content)
        );
        Ok(())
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
    fn rejects_bad_size_colour_and_coordinates() {
        assert_eq!(SvgDoc::new(0.0, 10.0).unwrap_err(), SvgError::InvalidSize);
        assert_eq!(
            SvgDoc::new(f64::NAN, 10.0).unwrap_err(),
            SvgError::InvalidSize
        );
        let mut doc = SvgDoc::new(10.0, 10.0).expect("doc");
        assert!(doc.rect(0.0, 0.0, 1.0, 1.0, "red").is_err());
        assert!(doc.rect(0.0, 0.0, 1.0, 1.0, "#0072B2").is_ok());
        assert_eq!(
            doc.line(0.0, f64::INFINITY, 1.0, 1.0, "#000000")
                .unwrap_err(),
            SvgError::NonFinite
        );
        assert!(doc.polygon(&[(0.0, 0.0), (1.0, 0.0)], "#000000").is_err());
        assert!(
            doc.rect_stroked(0.0, 0.0, 1.0, 1.0, "#ffffff", "#zzzzzz")
                .is_err()
        );
    }

    #[test]
    fn output_is_deterministic_and_escaped() {
        let build = || {
            let mut doc = SvgDoc::new(100.0, 50.0).expect("doc");
            doc.rect(1.0, 2.0, 3.0, 4.0, "#009E73").expect("rect");
            doc.line(0.0, 0.0, 10.0, 10.0, "#000000").expect("line");
            doc.text(5.0, 6.0, "<script>").expect("text");
            doc.finish()
        };
        let first = build();
        assert_eq!(first, build());
        assert!(first.starts_with("<svg "));
        assert!(first.contains("&lt;script&gt;"));
        assert!(!first.contains("<script>"));
    }
}
