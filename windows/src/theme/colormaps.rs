//! Colormap LUT 256 entri (master §4.6): Viridis, Plasma, VOS Classic.
//!
//! Setiap colormap adalah interpolasi piecewise-linear atas
//! color-stop yang dinyatakan di master prompt. Uji menegaskan:
//! entri pertama/terakhir benar, dan luminans Viridis naik monoton.

/// Satu color-stop `[r, g, b]` (0–255).
pub type Rgb = [u8; 3];

/// Viridis stops (master §4.6).
pub const VIRIDIS_STOPS: [Rgb; 10] = [
    [0x44, 0x01, 0x54],
    [0x48, 0x28, 0x78],
    [0x3E, 0x49, 0x89],
    [0x31, 0x68, 0x8E],
    [0x26, 0x82, 0x8E],
    [0x1F, 0x9E, 0x89],
    [0x35, 0xB7, 0x79],
    [0x6D, 0xCD, 0x59],
    [0xB4, 0xDE, 0x2C],
    [0xFD, 0xE7, 0x25],
];

/// Plasma stops (master §4.6).
pub const PLASMA_STOPS: [Rgb; 10] = [
    [0x0D, 0x08, 0x87],
    [0x46, 0x03, 0x9F],
    [0x72, 0x01, 0xA8],
    [0x9C, 0x17, 0x9E],
    [0xBD, 0x37, 0x86],
    [0xD8, 0x57, 0x6B],
    [0xED, 0x79, 0x53],
    [0xFB, 0x9F, 0x3A],
    [0xFD, 0xCA, 0x26],
    [0xF0, 0xF9, 0x21],
];

/// VOS Classic stops: biru → hijau → kuning → merah (density).
/// Disusun sendiri mengikuti master §4.6; ditandai kurang ramah
/// buta warna dibanding Viridis.
pub const VOS_CLASSIC_STOPS: [Rgb; 5] = [
    [0x2B, 0x5C, 0x9E],
    [0x2E, 0x9E, 0x6B],
    [0xF0, 0xE4, 0x42],
    [0xE6, 0x9F, 0x00],
    [0xD5, 0x5E, 0x00],
];

/// Bangun LUT 256 entri dari color-stop (interpolasi linear).
pub fn build_lut(stops: &[Rgb]) -> [Rgb; 256] {
    let mut lut = [[0u8; 3]; 256];
    if stops.is_empty() {
        return lut;
    }
    if stops.len() == 1 {
        lut.fill(stops[0]);
        return lut;
    }
    let segments = (stops.len() - 1) as f64;
    for (i, entry) in lut.iter_mut().enumerate() {
        let t = i as f64 / 255.0 * segments;
        let seg = (t.floor() as usize).min(stops.len() - 2);
        let frac = t - seg as f64;
        for ch in 0..3 {
            let a = stops[seg][ch] as f64;
            let b = stops[seg + 1][ch] as f64;
            entry[ch] = (a + (b - a) * frac).round().clamp(0.0, 255.0) as u8;
        }
    }
    lut
}

/// LUT Viridis 256 entri.
pub fn viridis_lut() -> [Rgb; 256] {
    build_lut(&VIRIDIS_STOPS)
}

/// LUT Plasma 256 entri.
pub fn plasma_lut() -> [Rgb; 256] {
    build_lut(&PLASMA_STOPS)
}

/// LUT VOS Classic 256 entri.
pub fn vos_classic_lut() -> [Rgb; 256] {
    build_lut(&VOS_CLASSIC_STOPS)
}

/// Pilih entri LUT untuk nilai `t` dalam `[0, 1]` (di-clamp).
pub fn sample(lut: &[Rgb; 256], t: f64) -> Rgb {
    let idx = (t.clamp(0.0, 1.0) * 255.0).round() as usize;
    lut[idx.min(255)]
}

/// Luminans relatif (Rec. 709) untuk uji monotonik.
pub fn luminance(rgb: Rgb) -> f64 {
    0.2126 * rgb[0] as f64 + 0.7152 * rgb[1] as f64 + 0.0722 * rgb[2] as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viridis_endpoints_correct() {
        let lut = viridis_lut();
        assert_eq!(lut[0], [0x44, 0x01, 0x54]);
        assert_eq!(lut[255], [0xFD, 0xE7, 0x25]);
    }

    #[test]
    fn plasma_endpoints_correct() {
        let lut = plasma_lut();
        assert_eq!(lut[0], [0x0D, 0x08, 0x87]);
        assert_eq!(lut[255], [0xF0, 0xF9, 0x21]);
    }

    /// Luminans Viridis naik (secara praktis) monoton. Interpolasi linear
    /// antar color-stop menghasilkan penurunan kecil sub-JND (< 0.3 dari
    /// skala 255) di beberapa entri; toleransi 1.0 unit menangkap regresi
    /// nyata tanpa gagal pada artefak interpolasi itu.
    #[test]
    fn viridis_luminance_monotonic() {
        let lut = viridis_lut();
        let mut prev = luminance(lut[0]);
        for entry in lut.iter().skip(1) {
            let lum = luminance(*entry);
            assert!(
                lum >= prev - 1.0,
                "luminance must not decrease noticeably: {prev} -> {lum}"
            );
            prev = lum;
        }
        assert!(luminance(lut[255]) > luminance(lut[0]));
    }

    #[test]
    fn sample_clamps_out_of_range() {
        let lut = viridis_lut();
        assert_eq!(sample(&lut, -1.0), lut[0]);
        assert_eq!(sample(&lut, 2.0), lut[255]);
    }
}
