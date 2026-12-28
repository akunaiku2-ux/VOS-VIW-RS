//! PNG network-map rendering with a tiny software rasterizer and a
//! dependency-free PNG encoder (zlib stored blocks). See
//! `docs/algorithms.md` §17. PNG output draws nodes/edges only (no text).

use crate::error::{RenderError, Result};
use crate::svg::{cluster_rgb, prepare};
use bibsna_model::{CancellationToken, Graph};

fn check_png_cancellation(token: &CancellationToken) -> Result<()> {
    token.check().map_err(|error| match error {
        bibsna_model::ModelError::Cancelled => RenderError::Cancelled,
        other => RenderError::from(other),
    })
}

/// PNG rendering options.
#[derive(Debug, Clone)]
pub struct PngOptions {
    pub width: u32,
    pub height: u32,
    pub background: [u8; 3],
}

impl Default for PngOptions {
    fn default() -> Self {
        Self {
            width: 960,
            height: 720,
            background: [255, 255, 255],
        }
    }
}

struct Canvas {
    w: usize,
    h: usize,
    px: Vec<u8>, // RGB triples
}

impl Canvas {
    fn new(w: usize, h: usize, bg: [u8; 3]) -> Self {
        let mut px = vec![0u8; w * h * 3];
        for i in (0..px.len()).step_by(3) {
            px[i] = bg[0];
            px[i + 1] = bg[1];
            px[i + 2] = bg[2];
        }
        Self { w, h, px }
    }
    fn set(&mut self, x: i32, y: i32, color: [u8; 3]) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return;
        }
        let idx = (y as usize * self.w + x as usize) * 3;
        self.px[idx] = color[0];
        self.px[idx + 1] = color[1];
        self.px[idx + 2] = color[2];
    }
    fn line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: [u8; 3]) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }
    fn disc(&mut self, cx: i32, cy: i32, r: f64, color: [u8; 3]) {
        let ri = r.ceil() as i32;
        let r2 = r * r;
        for yy in (cy - ri)..=(cy + ri) {
            for xx in (cx - ri)..=(cx + ri) {
                let dx = (xx - cx) as f64;
                let dy = (yy - cy) as f64;
                if dx * dx + dy * dy <= r2 {
                    self.set(xx, yy, color);
                }
            }
        }
    }
}

fn crc32(bytes: &[u8], token: &CancellationToken) -> Result<u32> {
    let mut crc: u32 = 0xFFFF_FFFF;
    for (index, &b) in bytes.iter().enumerate() {
        if index % 65_536 == 0 {
            check_png_cancellation(token)?;
        }
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    check_png_cancellation(token)?;
    Ok(!crc)
}

fn adler32(data: &[u8], token: &CancellationToken) -> Result<u32> {
    const MOD: u32 = 65_521;
    let (mut a, mut b) = (1u32, 0u32);
    for (index, &byte) in data.iter().enumerate() {
        if index % 65_536 == 0 {
            check_png_cancellation(token)?;
        }
        a = (a + byte as u32) % MOD;
        b = (b + a) % MOD;
    }
    check_png_cancellation(token)?;
    Ok((b << 16) | a)
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8], token: &CancellationToken) -> Result<()> {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_data = Vec::with_capacity(4 + data.len());
    crc_data.extend_from_slice(kind);
    crc_data.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_data, token)?.to_be_bytes());
    Ok(())
}

fn dpi_to_ppm(dpi: f64) -> Result<u32> {
    if !dpi.is_finite() || dpi <= 0.0 {
        return Err(RenderError::InvalidInput(
            "PNG DPI must be finite and > 0".to_string(),
        ));
    }
    let ppm = (dpi / 0.0254).round();
    if !ppm.is_finite() || ppm < 1.0 || ppm > u32::MAX as f64 {
        return Err(RenderError::InvalidInput(
            "PNG DPI is outside the supported pHYs range".to_string(),
        ));
    }
    Ok(ppm as u32)
}

fn scaled_dimension(value: u32, dpi: f64) -> Result<u32> {
    dpi_to_ppm(dpi)?;
    let scaled = (value as f64 * dpi / crate::DEFAULT_PNG_DPI).round();
    if !scaled.is_finite() || scaled < 1.0 || scaled > u32::MAX as f64 {
        return Err(RenderError::InvalidInput(
            "PNG DPI produces an invalid pixel dimension".to_string(),
        ));
    }
    Ok(scaled as u32)
}

fn encode_png(canvas: &Canvas, dpi: Option<f64>, token: &CancellationToken) -> Result<Vec<u8>> {
    check_png_cancellation(token)?;
    let mut out: Vec<u8> = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(canvas.w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(canvas.h as u32).to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(2); // color type RGB
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    chunk(&mut out, b"IHDR", &ihdr, token)?;
    if let Some(dpi) = dpi {
        let ppm = dpi_to_ppm(dpi)?;
        let mut phys = Vec::with_capacity(9);
        phys.extend_from_slice(&ppm.to_be_bytes());
        phys.extend_from_slice(&ppm.to_be_bytes());
        phys.push(1); // pixels per metre
        chunk(&mut out, b"pHYs", &phys, token)?;
    }

    let row_len = canvas.w * 3;
    let mut raw: Vec<u8> = Vec::with_capacity((row_len + 1) * canvas.h);
    for y in 0..canvas.h {
        if y % 64 == 0 {
            check_png_cancellation(token)?;
        }
        raw.push(0); // filter: none
        raw.extend_from_slice(&canvas.px[y * row_len..(y + 1) * row_len]);
    }
    // zlib stream with stored (uncompressed) DEFLATE blocks.
    let mut zlib: Vec<u8> = vec![0x78, 0x01];
    let mut offset = 0usize;
    loop {
        check_png_cancellation(token)?;
        let remaining = raw.len() - offset;
        let take = remaining.min(65_535);
        let is_final = offset + take >= raw.len();
        zlib.push(if is_final { 1 } else { 0 });
        let len = take as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + take]);
        offset += take;
        if is_final {
            break;
        }
    }
    zlib.extend_from_slice(&adler32(&raw, token)?.to_be_bytes());
    chunk(&mut out, b"IDAT", &zlib, token)?;
    chunk(&mut out, b"IEND", &[], token)?;
    Ok(out)
}

fn render_png_impl(
    graph: &Graph,
    positions: &[(f64, f64)],
    clusters: Option<&[u32]>,
    weights: Option<&[f64]>,
    options: &PngOptions,
    dpi: Option<f64>,
    token: &CancellationToken,
) -> Result<Vec<u8>> {
    check_png_cancellation(token)?;
    if options.width == 0 || options.height == 0 {
        return Err(RenderError::InvalidInput(
            "PNG width/height must be > 0".to_string(),
        ));
    }
    let (width, height) = match dpi {
        Some(dpi) => (
            scaled_dimension(options.width, dpi)?,
            scaled_dimension(options.height, dpi)?,
        ),
        None => (options.width, options.height),
    };
    let pixel_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| RenderError::InvalidInput("PNG dimensions overflow".to_string()))?;
    if pixel_count > 100_000_000 {
        return Err(RenderError::InvalidInput(
            "PNG dimensions exceed the safe pixel limit".to_string(),
        ));
    }
    let prep = prepare(graph, positions, clusters, weights)?;
    let (w_px, h_px) = (width as f64, height as f64);
    let mut canvas = Canvas::new(width as usize, height as usize, options.background);
    check_png_cancellation(token)?;
    if positions.is_empty() {
        return encode_png(&canvas, dpi, token);
    }
    // Data → pixel transform (same convention as SVG).
    let pad = 24.0f64;
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for (index, &(x, y)) in positions.iter().enumerate() {
        if index % 1024 == 0 {
            check_png_cancellation(token)?;
        }
        if x.is_finite() && y.is_finite() {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    if !min_x.is_finite() {
        return encode_png(&canvas, dpi, token);
    }
    let span_x = (max_x - min_x).max(1e-9);
    let span_y = (max_y - min_y).max(1e-9);
    let scale = ((w_px - 2.0 * pad).max(1.0) / span_x).min((h_px - 2.0 * pad).max(1.0) / span_y);
    let off_x = pad + ((w_px - 2.0 * pad).max(1.0) - span_x * scale) / 2.0;
    let off_y = pad + ((h_px - 2.0 * pad).max(1.0) - span_y * scale) / 2.0;
    let to_pixel = |x: f64, y: f64| -> (i32, i32) {
        let px = off_x + (x - min_x) * scale;
        let py = h_px - (off_y + (y - min_y) * scale);
        (px.round() as i32, py.round() as i32)
    };
    let pixels: Vec<(i32, i32)> = positions.iter().map(|&(x, y)| to_pixel(x, y)).collect();
    check_png_cancellation(token)?;

    for (edge_index, e) in graph.edges.iter().enumerate() {
        if edge_index % 256 == 0 {
            check_png_cancellation(token)?;
        }
        let (Some(&u), Some(&v)) = (prep.index.get(&e.source), prep.index.get(&e.target)) else {
            continue;
        };
        canvas.line(
            pixels[u].0,
            pixels[u].1,
            pixels[v].0,
            pixels[v].1,
            [170, 170, 170],
        );
    }
    let mut order: Vec<usize> = (0..graph.nodes.len()).collect();
    order.sort_by(|&a, &b| {
        prep.weights[a]
            .total_cmp(&prep.weights[b])
            .then_with(|| a.cmp(&b))
    });
    for (node_index, &i) in order.iter().enumerate() {
        if node_index % 256 == 0 {
            check_png_cancellation(token)?;
        }
        let cluster = clusters.map(|c| c[i]).unwrap_or(0);
        let (r, g, b) = cluster_rgb(cluster);
        let radius = crate::svg::node_radius(prep.weights[i], prep.wmax);
        canvas.disc(pixels[i].0, pixels[i].1, radius, [r, g, b]);
    }
    encode_png(&canvas, dpi, token)
}

/// Render a network map as PNG bytes using the legacy pixel dimensions.
pub fn render_png(
    graph: &Graph,
    positions: &[(f64, f64)],
    clusters: Option<&[u32]>,
    weights: Option<&[f64]>,
    options: &PngOptions,
) -> Result<Vec<u8>> {
    render_png_cancellable(
        graph,
        positions,
        clusters,
        weights,
        options,
        &CancellationToken::new(),
    )
    .expect("fresh cancellation token cannot be cancelled")
}

/// Cancellable PNG render (legacy dimensions). Cancellation is checked at
/// the entry, through the per-edge/per-node loops, and through the encoder
/// (raw assembly, stored DEFLATE blocks, Adler-32/CRC-32 per 64 KiB).
pub fn render_png_cancellable(
    graph: &Graph,
    positions: &[(f64, f64)],
    clusters: Option<&[u32]>,
    weights: Option<&[f64]>,
    options: &PngOptions,
    token: &CancellationToken,
) -> Result<Vec<u8>> {
    render_png_impl(graph, positions, clusters, weights, options, None, token)
}

/// Render a PNG at an explicit DPI.
///
/// `options.width` and `options.height` are logical pixels at 96 DPI. The
/// output dimensions are scaled by `dpi / 96`, and a PNG `pHYs` chunk records
/// the requested resolution. The legacy [`render_png`] function does not add
/// this chunk and remains byte-for-byte compatible.
pub fn render_png_with_dpi(
    graph: &Graph,
    positions: &[(f64, f64)],
    clusters: Option<&[u32]>,
    weights: Option<&[f64]>,
    options: &PngOptions,
    dpi: f64,
) -> Result<Vec<u8>> {
    render_png_with_dpi_cancellable(
        graph,
        positions,
        clusters,
        weights,
        options,
        dpi,
        &CancellationToken::new(),
    )
    .expect("fresh cancellation token cannot be cancelled")
}

/// Cancellable PNG render at an explicit DPI.
pub fn render_png_with_dpi_cancellable(
    graph: &Graph,
    positions: &[(f64, f64)],
    clusters: Option<&[u32]>,
    weights: Option<&[f64]>,
    options: &PngOptions,
    dpi: f64,
    token: &CancellationToken,
) -> Result<Vec<u8>> {
    dpi_to_ppm(dpi)?;
    render_png_impl(
        graph,
        positions,
        clusters,
        weights,
        options,
        Some(dpi),
        token,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge};

    fn sample() -> (Graph, Vec<(f64, f64)>) {
        let mut b = GraphBuilder::new(false);
        b.add_node("a", "Alpha");
        b.add_node("b", "Beta");
        b.add_edge(GraphEdge::new("a", "b", 1.0)).expect("e");
        (b.build(), vec![(0.0, 0.0), (1.0, 1.0)])
    }

    #[test]
    fn png_signature_and_chunks() {
        let (g, pos) = sample();
        let opts = PngOptions {
            width: 64,
            height: 48,
            ..Default::default()
        };
        let bytes = render_png(&g, &pos, None, None, &opts).expect("png");
        assert_eq!(&bytes[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert!(bytes.windows(4).any(|w| w == b"IHDR"));
        assert!(bytes.windows(4).any(|w| w == b"IDAT"));
        assert!(bytes.windows(4).any(|w| w == b"IEND"));
        // Deterministic.
        let again = render_png(&g, &pos, None, None, &opts).expect("png2");
        assert_eq!(bytes, again);
    }

    #[test]
    fn png_errors_and_empty() {
        let (g, pos) = sample();
        let bad = PngOptions {
            width: 0,
            height: 48,
            ..Default::default()
        };
        assert!(render_png(&g, &pos, None, None, &bad).is_err());
        assert!(render_png(&g, &[(0.0, 0.0)], None, None, &PngOptions::default()).is_err());

        let b = GraphBuilder::new(false);
        let empty = b.build();
        let bytes = render_png(
            &empty,
            &[],
            None,
            None,
            &PngOptions {
                width: 8,
                height: 8,
                ..Default::default()
            },
        )
        .expect("png empty");
        assert_eq!(&bytes[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    }

    fn dimensions(bytes: &[u8]) -> (u32, u32) {
        let pos = bytes
            .windows(4)
            .position(|window| window == b"IHDR")
            .expect("IHDR chunk");
        let width = u32::from_be_bytes(bytes[pos + 4..pos + 8].try_into().expect("width"));
        let height = u32::from_be_bytes(bytes[pos + 8..pos + 12].try_into().expect("height"));
        (width, height)
    }

    #[test]
    fn png_dpi_scales_dimensions_and_writes_phys() {
        let (g, pos) = sample();
        let opts = PngOptions {
            width: 96,
            height: 48,
            ..Default::default()
        };
        let bytes = render_png_with_dpi(&g, &pos, None, None, &opts, 300.0).expect("300 DPI");
        assert_eq!(dimensions(&bytes), (300, 150));
        let phys = bytes
            .windows(4)
            .position(|window| window == b"pHYs")
            .expect("pHYs chunk");
        let data = &bytes[phys + 4..phys + 13];
        assert_eq!(
            u32::from_be_bytes(data[0..4].try_into().expect("x ppm")),
            11_811
        );
        assert_eq!(
            u32::from_be_bytes(data[4..8].try_into().expect("y ppm")),
            11_811
        );
        assert_eq!(data[8], 1);

        let legacy = render_png(&g, &pos, None, None, &opts).expect("legacy");
        assert!(!legacy.windows(4).any(|window| window == b"pHYs"));
        assert!(render_png_with_dpi(&g, &pos, None, None, &opts, 0.0).is_err());
        assert!(render_png_with_dpi(&g, &pos, None, None, &opts, f64::NAN).is_err());
        assert!(render_png_with_dpi(&g, &pos, None, None, &opts, f64::INFINITY).is_err());
    }
}
