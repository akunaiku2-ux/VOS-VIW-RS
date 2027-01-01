//! Token warna semantik + palet klaster (master §4.5–4.6,
//! `docs/design-system.md`).
//!
//! Komponen dilarang memakai hex langsung — hanya token di sini.
//! Uji kontras menegaskan WCAG AA: teks normal ≥ 4.5:1, elemen
//! penting ≥ 3:1, untuk setiap pasangan pada setiap mode.

use crate::theme::colormaps::Rgb;

/// Okabe-Ito default klaster (master §4.6).
pub const OKABE_ITO: [Rgb; 8] = [
    [0xE6, 0x9F, 0x00],
    [0x56, 0xB4, 0xE9],
    [0x00, 0x9E, 0x73],
    [0xF0, 0xE4, 0x42],
    [0x00, 0x72, 0xB2],
    [0xD5, 0x5E, 0x00],
    [0xCC, 0x79, 0xA7],
    [0x00, 0x00, 0x00],
];

/// Tableau alternatif (tidak sepenuhnya aman buta warna).
pub const TABLEAU: [Rgb; 10] = [
    [0x4E, 0x79, 0xA7],
    [0xF2, 0x8E, 0x2B],
    [0xE1, 0x57, 0x59],
    [0x76, 0xB7, 0xB2],
    [0x59, 0xA1, 0x4F],
    [0xED, 0xC9, 0x48],
    [0xB0, 0x7A, 0xA1],
    [0xFF, 0x9D, 0xA7],
    [0x9C, 0x75, 0x5F],
    [0xBA, 0xB0, 0xAC],
];

/// Bentuk node per klaster (untuk klaster ke-9+: warna + bentuk +
/// nomor, bukan warna polos berulang).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeShape {
    Circle,
    Square,
    Triangle,
    Diamond,
}

/// Bentuk untuk indeks klaster (0-based). 8 pertama: lingkaran;
/// selanjutnya berputar kotak/segitiga/belah ketupat.
pub fn shape_for_cluster(index: usize) -> NodeShape {
    match (index / 8) % 4 {
        0 => NodeShape::Circle,
        1 => NodeShape::Square,
        2 => NodeShape::Triangle,
        _ => NodeShape::Diamond,
    }
}

/// Warna klaster Okabe-Ito untuk indeks (0-based).
///
/// Klaster ke-9+ memakai variasi terang/gelap dari warna dasar
/// (bukan pengulangan polos): indeks 8..15 = varian terang,
/// 16..23 = varian gelap, dst.
pub fn cluster_color(index: usize) -> Rgb {
    let base = OKABE_ITO[index % 8];
    let cycle = index / 8;
    match cycle % 3 {
        0 => base,
        1 => base.map(|c| c.saturating_add(40)),
        _ => base.map(|c| (c as f64 * 0.65) as u8),
    }
}

/// Token semantik untuk satu mode tampilan.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_base: Rgb,
    pub bg_surface: Rgb,
    pub bg_raised: Rgb,
    pub border_subtle: Rgb,
    pub border_strong: Rgb,
    pub text_primary: Rgb,
    pub text_secondary: Rgb,
    pub text_disabled: Rgb,
    pub accent: Rgb,
    pub on_accent: Rgb,
    pub focus_ring: Rgb,
    pub success: Rgb,
    pub warning: Rgb,
    pub danger: Rgb,
    pub info: Rgb,
    pub canvas_bg: Rgb,
    pub canvas_edge: Rgb,
    pub canvas_edge_highlight: Rgb,
    pub canvas_label: Rgb,
    pub canvas_label_halo: Rgb,
    pub canvas_selection: Rgb,
    pub canvas_dimmed: Rgb,
}

impl Palette {
    /// Light *Publication Canvas* (nilai awal `docs/design-system.md`).
    pub fn light() -> Self {
        Self {
            bg_base: [0xFF, 0xFF, 0xFF],
            bg_surface: [0xF7, 0xF8, 0xFA],
            bg_raised: [0xFF, 0xFF, 0xFF],
            border_subtle: [0xE1, 0xE4, 0xE8],
            border_strong: [0x6B, 0x74, 0x7E], // 4.75:1 on #FFFFFF (WCAG 1.4.11 >= 3:1)
            text_primary: [0x1A, 0x1D, 0x21],
            text_secondary: [0x5B, 0x64, 0x70],
            text_disabled: [0x9A, 0xA3, 0xAD],
            accent: [0x00, 0x72, 0xB2],
            on_accent: [0xFF, 0xFF, 0xFF],
            focus_ring: [0x00, 0x72, 0xB2],
            // Varian teks-aman (>= 4.5:1 pada #FFFFFF dan bg_surface).
            success: [0x00, 0x6B, 0x4F],
            warning: [0x8A, 0x5A, 0x00],
            danger: [0xA3, 0x45, 0x00],
            info: [0x56, 0xB4, 0xE9],
            canvas_bg: [0xFF, 0xFF, 0xFF],
            canvas_edge: [0x8A, 0x94, 0xA0],
            canvas_edge_highlight: [0x00, 0x72, 0xB2],
            canvas_label: [0x1A, 0x1D, 0x21],
            canvas_label_halo: [0xFF, 0xFF, 0xFF],
            canvas_selection: [0xE6, 0x9F, 0x00],
            canvas_dimmed: [0xC8, 0xCD, 0xD2],
        }
    }

    /// Dark *Analysis Studio*.
    pub fn dark() -> Self {
        Self {
            bg_base: [0x12, 0x14, 0x17],
            bg_surface: [0x1B, 0x1E, 0x23],
            bg_raised: [0x24, 0x28, 0x2F],
            border_subtle: [0x33, 0x38, 0x40],
            border_strong: [0x6B, 0x74, 0x7E],
            text_primary: [0xF2, 0xF4, 0xF6],
            text_secondary: [0xB8, 0xC0, 0xC9],
            text_disabled: [0x6B, 0x74, 0x7E],
            accent: [0x56, 0xB4, 0xE9],
            on_accent: [0x12, 0x14, 0x17],
            focus_ring: [0x56, 0xB4, 0xE9],
            success: [0x00, 0x9E, 0x73],
            warning: [0xE6, 0x9F, 0x00],
            danger: [0xE6, 0x9F, 0x00],
            info: [0x56, 0xB4, 0xE9],
            canvas_bg: [0x12, 0x14, 0x17],
            canvas_edge: [0x6B, 0x74, 0x7E],
            canvas_edge_highlight: [0x56, 0xB4, 0xE9],
            canvas_label: [0xF2, 0xF4, 0xF6],
            canvas_label_halo: [0x12, 0x14, 0x17],
            canvas_selection: [0xE6, 0x9F, 0x00],
            canvas_dimmed: [0x3A, 0x40, 0x47],
        }
    }

    /// *Paper-White* canvas (latar ekspor, lepas dari tema UI).
    pub fn paper_white() -> Self {
        let mut p = Self::light();
        p.canvas_bg = [0xFF, 0xFF, 0xFF];
        p
    }
}

/// Mode tampilan yang dipilih pengguna.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

impl ThemeMode {
    /// Palet untuk mode ini.
    pub fn palette(self) -> Palette {
        match self {
            ThemeMode::Light => Palette::light(),
            ThemeMode::Dark => Palette::dark(),
        }
    }
}

/// Konversi RGB ke `egui::Color32`.
pub fn to_color32(rgb: Rgb) -> egui::Color32 {
    egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Konversi RGB ke `egui::Color32` dengan alfa.
pub fn to_color32_a(rgb: Rgb, alpha: u8) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], alpha)
}

/// Luminans relatif WCAG (linearized sRGB).
#[cfg(test)]
fn relative_luminance(rgb: Rgb) -> f64 {
    fn lin(c: u8) -> f64 {
        let s = c as f64 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

/// Rasio kontras WCAG antara dua warna.
#[cfg(test)]
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_palettes() -> [Palette; 2] {
        [Palette::light(), Palette::dark()]
    }

    #[test]
    fn text_contrast_at_least_4_5() {
        for p in all_palettes() {
            assert!(
                contrast_ratio(p.text_primary, p.bg_base) >= 4.5,
                "text_primary on bg_base must be >= 4.5:1"
            );
            assert!(
                contrast_ratio(p.text_primary, p.bg_surface) >= 4.5,
                "text_primary on bg_surface must be >= 4.5:1"
            );
            assert!(
                contrast_ratio(p.on_accent, p.accent) >= 4.5,
                "on_accent on accent must be >= 4.5:1"
            );
        }
    }

    #[test]
    fn status_and_secondary_text_contrast_at_least_4_5() {
        for p in all_palettes() {
            for (name, fg) in [
                ("text_secondary", p.text_secondary),
                ("accent", p.accent),
                ("success", p.success),
                ("warning", p.warning),
                ("danger", p.danger),
            ] {
                for (bg_name, bg) in [("bg_base", p.bg_base), ("bg_surface", p.bg_surface)] {
                    assert!(
                        contrast_ratio(fg, bg) >= 4.5,
                        "{name} on {bg_name} must be >= 4.5:1"
                    );
                }
            }
        }
    }

    #[test]
    fn important_elements_at_least_3_0() {
        for p in all_palettes() {
            assert!(contrast_ratio(p.focus_ring, p.bg_base) >= 3.0);
            assert!(contrast_ratio(p.border_strong, p.bg_base) >= 3.0);
            assert!(contrast_ratio(p.canvas_label, p.canvas_bg) >= 4.5);
        }
    }

    #[test]
    fn cluster_colors_unique_beyond_eight() {
        // Klaster 0..8 = Okabe-Ito persis; 8..16 = varian terang
        // (tidak mengulang polos).
        for (i, expected) in OKABE_ITO.iter().enumerate() {
            assert_eq!(cluster_color(i), *expected);
        }
        let first8: Vec<Rgb> = (0..8).map(cluster_color).collect();
        for i in 8..16 {
            assert!(!first8.contains(&cluster_color(i)));
        }
    }

    #[test]
    fn shapes_cycle_after_eight() {
        assert_eq!(shape_for_cluster(0), NodeShape::Circle);
        assert_eq!(shape_for_cluster(8), NodeShape::Square);
        assert_eq!(shape_for_cluster(16), NodeShape::Triangle);
        assert_eq!(shape_for_cluster(24), NodeShape::Diamond);
    }
}
