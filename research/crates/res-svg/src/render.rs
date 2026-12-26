//! PDF and PNG renderers for finished SVG documents (T2-06, RES-HC-10).
//!
//! * PDF goes through `svg2pdf` 0.13 and stays vector.
//! * PNG goes through `resvg` 0.51 and carries a `pHYs` chunk with the
//!   requested DPI, so pixel size and print resolution are kept apart.
//!
//! `svg2pdf` 0.13 and `resvg` 0.51 use different `usvg` majors, so each one
//! parses the same SVG text with its own `usvg` re-export.

use crate::SvgError;
use res_model::{CancellationToken, clamp_progress};

/// Lowest accepted raster resolution.
pub const MIN_DPI: u32 = 72;
/// Highest accepted raster resolution (journal-quality ceiling).
pub const MAX_DPI: u32 = 600;
/// Pixel budget for one PNG. 600 DPI on a 1200 × 980 canvas needs about 46 M.
pub const MAX_PNG_PIXELS: u64 = 64_000_000;

/// CSS pixels per inch: one SVG user unit is one CSS pixel.
const CSS_DPI: f64 = 96.0;

fn check_cancel(token: &CancellationToken) -> Result<(), SvgError> {
    if token.is_cancelled() {
        Err(SvgError::Cancelled)
    } else {
        Ok(())
    }
}

fn report(progress: &mut dyn FnMut(f64), value: f64) {
    progress(clamp_progress(value));
}

/// Convert an SVG document to a standalone vector PDF.
///
/// Text needs installed fonts; when none are found the text is dropped but
/// the boxes and arrows still render.
pub fn svg_to_pdf(
    svg: &str,
    token: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> Result<Vec<u8>, SvgError> {
    check_cancel(token)?;
    report(progress, 0.0);
    let mut options = svg2pdf::usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = svg2pdf::usvg::Tree::from_str(svg, &options)
        .map_err(|e| SvgError::Render(format!("svg parse: {e}")))?;
    report(progress, 0.5);
    check_cancel(token)?;
    let pdf = svg2pdf::to_pdf(
        &tree,
        svg2pdf::ConversionOptions::default(),
        svg2pdf::PageOptions::default(),
    )
    .map_err(|e| SvgError::Render(format!("pdf: {e:?}")))?;
    report(progress, 1.0);
    Ok(pdf)
}

/// Rasterise an SVG document to a white-background PNG at `dpi`.
pub fn svg_to_png(
    svg: &str,
    dpi: u32,
    token: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> Result<Vec<u8>, SvgError> {
    if !(MIN_DPI..=MAX_DPI).contains(&dpi) {
        return Err(SvgError::InvalidDpi(dpi));
    }
    check_cancel(token)?;
    report(progress, 0.0);
    // usvg 0.51 selects fonts through a resolver; system fonts load lazily on first use.
    let fonts = resvg::usvg::FontdbResolver::system();
    let resolvers = resvg::usvg::Resolvers {
        font: &fonts,
        ..Default::default()
    };
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &options, &resolvers)
        .map_err(|e| SvgError::Render(format!("svg parse: {e}")))?;

    let scale = f64::from(dpi) / CSS_DPI;
    let width = (f64::from(tree.size().width()) * scale).ceil();
    let height = (f64::from(tree.size().height()) * scale).ceil();
    if !(width >= 1.0 && height >= 1.0) {
        return Err(SvgError::InvalidSize);
    }
    // Both sides are finite and positive here, so the casts are exact enough.
    let pixels = (width as u64).saturating_mul(height as u64);
    if pixels > MAX_PNG_PIXELS {
        return Err(SvgError::TooLarge);
    }
    let mut pixmap =
        resvg::tiny_skia::Pixmap::new(width as u32, height as u32).ok_or(SvgError::TooLarge)?;
    pixmap.fill(resvg::tiny_skia::Color::WHITE);
    report(progress, 0.3);
    check_cancel(token)?;

    let transform = resvg::tiny_skia::Transform::from_scale(scale as f32, scale as f32);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    report(progress, 0.8);
    check_cancel(token)?;

    let png = pixmap
        .encode_png()
        .map_err(|e| SvgError::Render(format!("png: {e}")))?;
    let png = insert_phys(&png, dpi)?;
    report(progress, 1.0);
    Ok(png)
}

/// Insert a `pHYs` chunk (pixels per metre) directly after `IHDR`.
fn insert_phys(png: &[u8], dpi: u32) -> Result<Vec<u8>, SvgError> {
    const SIGNATURE: usize = 8;
    // IHDR is always first: length (4) + type (4) + data (13) + CRC (4).
    const IHDR_END: usize = SIGNATURE + 25;
    if png.get(SIGNATURE + 4..SIGNATURE + 8) != Some(b"IHDR".as_slice()) {
        return Err(SvgError::Render("unexpected PNG layout".into()));
    }
    let Some(head) = png.get(..IHDR_END) else {
        return Err(SvgError::Render("truncated PNG header".into()));
    };
    let Some(tail) = png.get(IHDR_END..) else {
        return Err(SvgError::Render("truncated PNG header".into()));
    };
    let ppm = (f64::from(dpi) / 0.0254).round() as u32;
    let mut data = Vec::with_capacity(9);
    data.extend_from_slice(&ppm.to_be_bytes());
    data.extend_from_slice(&ppm.to_be_bytes());
    data.push(1);
    let mut chunk = Vec::with_capacity(21);
    chunk.extend_from_slice(&9u32.to_be_bytes());
    chunk.extend_from_slice(b"pHYs");
    chunk.extend_from_slice(&data);
    let crc = crc32(&chunk[4..]);
    chunk.extend_from_slice(&crc.to_be_bytes());

    let mut out = Vec::with_capacity(png.len() + chunk.len());
    out.extend_from_slice(head);
    out.extend_from_slice(&chunk);
    out.extend_from_slice(tail);
    Ok(out)
}

/// Bitwise CRC-32 (IEEE), as required for PNG chunks.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="980" viewBox="0 0 1200 980"><rect x="10" y="10" width="200" height="100" fill="#336699"/></svg>"##;

    fn no_progress(_: f64) {}

    #[test]
    fn pdf_has_signature_and_is_vector_output() -> Result<(), SvgError> {
        let token = CancellationToken::new();
        let pdf = svg_to_pdf(SVG, &token, &mut no_progress)?;
        assert!(pdf.starts_with(b"%PDF-"));
        Ok(())
    }

    #[test]
    fn png_has_signature_dimensions_and_dpi() -> Result<(), SvgError> {
        let token = CancellationToken::new();
        let png = svg_to_png(SVG, 300, &token, &mut no_progress)?;
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        // IHDR width/height live at bytes 16..24 (big-endian).
        let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
        let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
        assert_eq!(w, 3750);
        assert_eq!(h, 3063);
        // pHYs must follow IHDR directly.
        assert_eq!(&png[37..41], b"pHYs");
        Ok(())
    }

    #[test]
    fn invalid_dpi_is_rejected() {
        let token = CancellationToken::new();
        assert_eq!(
            svg_to_png(SVG, 1200, &token, &mut no_progress),
            Err(SvgError::InvalidDpi(1200))
        );
    }

    #[test]
    fn cancellation_is_honoured_before_rendering() {
        let token = CancellationToken::new();
        token.cancel();
        assert_eq!(
            svg_to_pdf(SVG, &token, &mut no_progress),
            Err(SvgError::Cancelled)
        );
        assert_eq!(
            svg_to_png(SVG, 300, &token, &mut no_progress),
            Err(SvgError::Cancelled)
        );
    }

    #[test]
    fn progress_stays_in_unit_interval() -> Result<(), SvgError> {
        let token = CancellationToken::new();
        let mut seen = Vec::new();
        svg_to_png(SVG, 150, &token, &mut |p| seen.push(p))?;
        assert!(seen.iter().all(|p| (0.0..=1.0).contains(p)));
        assert_eq!(seen.last().copied(), Some(1.0));
        Ok(())
    }

    #[test]
    fn crc32_matches_known_vector() {
        // CRC-32 of "IEND" is the well-known PNG trailer value.
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }
}
