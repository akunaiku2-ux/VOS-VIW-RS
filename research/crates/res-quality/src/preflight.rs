//! X-04 — journal submission preflight: print-width presets,
//! effective font-size verification on SVG output, export-DPIPY
//! warnings, and colour-distance (ΔE) clash warnings under simulated
//! colour-vision deficiencies.

use crate::colorblind::{SimMode, delta_e76, simulate_pixel};

/// Journal page/column preset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JournalPreset {
    pub name: &'static str,
    pub width_mm: f64,
    pub height_mm: Option<f64>,
}

/// Standard journal presets (§7.4).
pub const JOURNAL_PRESETS: [JournalPreset; 5] = [
    JournalPreset {
        name: "Single Column (84 mm)",
        width_mm: 84.0,
        height_mm: None,
    },
    JournalPreset {
        name: "1.5 Column (130 mm)",
        width_mm: 130.0,
        height_mm: None,
    },
    JournalPreset {
        name: "Double Column (174 mm)",
        width_mm: 174.0,
        height_mm: None,
    },
    JournalPreset {
        name: "Full Page (180×240 mm)",
        width_mm: 180.0,
        height_mm: Some(240.0),
    },
    JournalPreset {
        name: "Slide 16:9 (338×190 mm)",
        width_mm: 338.0,
        height_mm: Some(190.0),
    },
];

/// Preflight outcome.
#[derive(Debug, Clone, PartialEq)]
pub struct PreflightReport {
    pub preset_name: String,
    /// Smallest effective font size (pt) found, if any text exists.
    pub min_font_pt: Option<f64>,
    pub warnings: Vec<String>,
}

fn parse_viewbox(svg: &str) -> Option<(f64, f64)> {
    let start = svg.find("viewBox=\"")? + "viewBox=\"".len();
    let rest = &svg[start..];
    let end = rest.find('"')?;
    let parts: Vec<&str> = rest[..end]
        .split(|c: char| c == ' ' || c == ',')
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() != 4 {
        return None;
    }
    let w: f64 = parts[2].parse().ok()?;
    let h: f64 = parts[3].parse().ok()?;
    if w > 0.0 && h > 0.0 {
        Some((w, h))
    } else {
        None
    }
}

fn parse_font_sizes(svg: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(pos) = rest.find("font-size=\"") {
        let after = &rest[pos + "font-size=\"".len()..];
        if let Some(end) = after.find('"') {
            if let Ok(v) = after[..end].parse::<f64>() {
                if v > 0.0 {
                    out.push(v);
                }
            }
            rest = &after[end..];
        } else {
            break;
        }
    }
    out
}

fn parse_hex(colour: &str) -> Option<[u8; 3]> {
    let h = colour.trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let part = |s: &str| u8::from_str_radix(s, 16).ok();
    Some([part(&h[0..2])?, part(&h[2..4])?, part(&h[4..6])?])
}

/// Effective physical font size (pt) of `font_units` when the SVG
/// viewBox width `vb_w` is scaled onto `preset_width_mm`.
pub fn effective_font_pt(font_units: f64, vb_w: f64, preset_width_mm: f64) -> f64 {
    font_units * preset_width_mm * 72.0 / (vb_w * 25.4)
}

/// Check an SVG document against a journal preset: warns when any
/// text would render below 6 pt at the preset width.
pub fn check_svg_fonts(svg: &str, preset: &JournalPreset) -> PreflightReport {
    let mut warnings = Vec::new();
    let mut min_font_pt: Option<f64> = None;
    match parse_viewbox(svg) {
        Some((vb_w, _vb_h)) => {
            for f in parse_font_sizes(svg) {
                let eff = effective_font_pt(f, vb_w, preset.width_mm);
                min_font_pt = Some(match min_font_pt {
                    Some(cur) => cur.min(eff),
                    None => eff,
                });
                if eff < 6.0 {
                    warnings.push(format!(
                        "text at {f:.1} units renders at {eff:.1}pt (< 6pt minimum) at {}",
                        preset.name
                    ));
                }
            }
        }
        None => {
            warnings.push("missing/invalid viewBox — cannot verify print font sizes".to_string())
        }
    }
    PreflightReport {
        preset_name: preset.name.to_string(),
        min_font_pt,
        warnings,
    }
}

/// DPI warning for raster exports (300 minimum; 600 for line art).
pub fn check_export_dpi(dpi: u32, line_art: bool) -> Option<String> {
    let required = if line_art { 600 } else { 300 };
    if dpi < required {
        Some(format!(
            "export DPI {dpi} below recommended {required} DPI{}",
            if line_art { " for line art" } else { "" }
        ))
    } else {
        None
    }
}

/// Warn about colour pairs that become nearly indistinguishable
/// (ΔE76 < 10) under protanopia or deuteranopia simulation.
pub fn colour_clash_warnings(colours: &[String]) -> Vec<String> {
    let parsed: Vec<[u8; 3]> = colours.iter().filter_map(|c| parse_hex(c)).collect();
    let mut warnings = Vec::new();
    for (mode_name, mode) in [
        ("protanopia", SimMode::Protanopia),
        ("deuteranopia", SimMode::Deuteranopia),
    ] {
        let simulated: Vec<[u8; 3]> = parsed.iter().map(|c| simulate_pixel(*c, mode)).collect();
        for i in 0..parsed.len() {
            for j in (i + 1)..parsed.len() {
                if delta_e76(parsed[i], parsed[j]) < 10.0 {
                    continue; // already identical normally
                }
                let d = delta_e76(simulated[i], simulated[j]);
                if d < 10.0 {
                    warnings.push(format!(
                        "colours {} and {} clash under {mode_name} (ΔE {d:.1})",
                        colours[i], colours[j]
                    ));
                }
            }
        }
    }
    warnings
}

/// Full preflight: fonts + DPI + colour distance.
pub fn preflight(
    svg: &str,
    preset: &JournalPreset,
    dpi: u32,
    line_art: bool,
    palette: &[String],
) -> PreflightReport {
    let mut report = check_svg_fonts(svg, preset);
    if let Some(w) = check_export_dpi(dpi, line_art) {
        report.warnings.push(w);
    }
    report.warnings.extend(colour_clash_warnings(palette));
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_match_spec_widths() {
        let widths: Vec<f64> = JOURNAL_PRESETS.iter().map(|p| p.width_mm).collect();
        assert_eq!(widths, vec![84.0, 130.0, 174.0, 180.0, 338.0]);
        assert_eq!(JOURNAL_PRESETS[3].height_mm, Some(240.0));
    }

    #[test]
    fn tiny_text_warns_at_single_column() {
        // 2055-unit wide viewBox (174mm @300dpi) with 12-unit text:
        // at 84mm -> 12*84*72/(2055*25.4) = 1.39pt -> warns.
        let svg = "<svg viewBox=\"0 0 2055 1299\"><text font-size=\"12\">x</text></svg>";
        let report = check_svg_fonts(svg, &JOURNAL_PRESETS[0]);
        assert!(!report.warnings.is_empty());
        assert!(report.min_font_pt.expect("min") < 6.0);
        // At double-column the same text is ~2.9pt — still warns;
        // a 40-unit font passes at double column (9.6pt).
        let big = "<svg viewBox=\"0 0 2055 1299\"><text font-size=\"40\">x</text></svg>";
        let ok = check_svg_fonts(big, &JOURNAL_PRESETS[2]);
        assert!(ok.warnings.is_empty(), "{:?}", ok.warnings);
        assert!(ok.min_font_pt.expect("min") > 6.0);
    }

    #[test]
    fn effective_pt_formula() {
        // 37.5 units on a 2055-wide viewBox at 174mm == 9pt exactly
        // (9pt at 300dpi export = 37.5px).
        let eff = effective_font_pt(37.5, 2055.0, 174.0);
        assert!((eff - 9.0).abs() < 0.05, "{eff}");
    }

    #[test]
    fn dpi_thresholds() {
        assert!(check_export_dpi(300, false).is_none());
        assert!(check_export_dpi(299, false).is_some());
        assert!(check_export_dpi(300, true).is_some());
        assert!(check_export_dpi(600, true).is_none());
    }

    fn lin_to_hex(lin: [f64; 3]) -> String {
        let enc = |c: f64| -> u8 {
            let c = c.clamp(0.0, 1.0);
            let s = if c <= 0.0031308 {
                12.92 * c
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            };
            (s * 255.0).round() as u8
        };
        format!("#{:02X}{:02X}{:02X}", enc(lin[0]), enc(lin[1]), enc(lin[2]))
    }

    #[test]
    fn confusion_line_clash_detected() {
        // Two colours separated along the deuteranopia confusion
        // direction in linear RGB: far apart raw, close simulated.
        let a = lin_to_hex([0.30, 0.35, 0.10]);
        let b = lin_to_hex([0.48, 0.01, 0.20]);
        let warnings = colour_clash_warnings(&[a.clone(), b.clone(), "#2166AC".to_string()]);
        assert!(
            warnings.iter().any(|w| w.contains(&a) && w.contains(&b)),
            "expected clash warning for {a} vs {b}, got {warnings:?}"
        );
        // Distant colours produce no warnings.
        let calm = colour_clash_warnings(&["#2166AC".to_string(), "#F0E442".to_string()]);
        assert!(calm.is_empty(), "{calm:?}");
    }

    #[test]
    fn missing_viewbox_warns() {
        let report = check_svg_fonts("<svg><text>x</text></svg>", &JOURNAL_PRESETS[2]);
        assert!(report.warnings.iter().any(|w| w.contains("viewBox")));
    }
}
