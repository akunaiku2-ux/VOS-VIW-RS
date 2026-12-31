//! X-04 colourblind simulator: Viénot et al. (1999) 3×3 linear-RGB
//! projection matrices with correct sRGB ⇄ linear conversion, plus
//! CIELAB ΔE76 for colour-distance warnings.

/// Colour-vision deficiency simulation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimMode {
    Normal,
    Grayscale,
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

const PROTANOPIA: [[f64; 3]; 3] = [
    [0.567, 0.433, 0.0],
    [0.558, 0.442, 0.0],
    [0.0, 0.242, 0.758],
];
const DEUTERANOPIA: [[f64; 3]; 3] = [[0.625, 0.375, 0.0], [0.7, 0.3, 0.0], [0.0, 0.3, 0.7]];
const TRITANOPIA: [[f64; 3]; 3] = [[0.95, 0.05, 0.0], [0.0, 0.433, 0.567], [0.0, 0.475, 0.525]];

fn apply_matrix(m: [[f64; 3]; 3], rgb: [u8; 3]) -> [u8; 3] {
    let lin: Vec<f64> = rgb
        .iter()
        .map(|&c| srgb_to_linear(c as f64 / 255.0))
        .collect();
    let mut out = [0u8; 3];
    for (i, row) in m.iter().enumerate() {
        let v = row[0] * lin[0] + row[1] * lin[1] + row[2] * lin[2];
        out[i] = (linear_to_srgb(v) * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// Simulate one sRGB pixel under a colour-vision deficiency.
pub fn simulate_pixel(rgb: [u8; 3], mode: SimMode) -> [u8; 3] {
    match mode {
        SimMode::Normal => rgb,
        SimMode::Protanopia => apply_matrix(PROTANOPIA, rgb),
        SimMode::Deuteranopia => apply_matrix(DEUTERANOPIA, rgb),
        SimMode::Tritanopia => apply_matrix(TRITANOPIA, rgb),
        SimMode::Grayscale => {
            let lin: Vec<f64> = rgb
                .iter()
                .map(|&c| srgb_to_linear(c as f64 / 255.0))
                .collect();
            let y = 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
            let g = (linear_to_srgb(y) * 255.0).round().clamp(0.0, 255.0) as u8;
            [g, g, g]
        }
    }
}

/// Simulate an RGBA8 pixel buffer in place (alpha preserved; a
/// trailing partial pixel below 4 bytes is left untouched).
pub fn simulate_buffer_rgba(buf: &mut [u8], mode: SimMode) {
    if mode == SimMode::Normal {
        return;
    }
    for px in buf.as_chunks_mut::<4>().0 {
        let sim = simulate_pixel([px[0], px[1], px[2]], mode);
        px[0] = sim[0];
        px[1] = sim[1];
        px[2] = sim[2];
    }
}

/// CIELAB (D65) coordinates of an sRGB colour.
pub fn to_lab(rgb: [u8; 3]) -> [f64; 3] {
    let lin: Vec<f64> = rgb
        .iter()
        .map(|&c| srgb_to_linear(c as f64 / 255.0))
        .collect();
    // sRGB D65 -> XYZ.
    let x = lin[0] * 0.4123908 + lin[1] * 0.3575843 + lin[2] * 0.1804808;
    let y = lin[0] * 0.2126390 + lin[1] * 0.7151687 + lin[2] * 0.0721923;
    let z = lin[0] * 0.0193308 + lin[1] * 0.1191948 + lin[2] * 0.9505322;
    let f = |t: f64| -> f64 {
        let d = 6.0 / 29.0;
        if t > d * d * d {
            t.cbrt()
        } else {
            t / (3.0 * d * d) + 4.0 / 29.0
        }
    };
    let (fx, fy, fz) = (f(x / 0.95047), f(y / 1.0), f(z / 1.08883));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// CIE76 ΔE between two sRGB colours.
pub fn delta_e76(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (to_lab(a), to_lab(b));
    ((la[0] - lb[0]).powi(2) + (la[1] - lb[1]).powi(2) + (la[2] - lb[2]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_mode_is_identity() {
        assert_eq!(simulate_pixel([12, 34, 56], SimMode::Normal), [12, 34, 56]);
        let mut buf = vec![10u8, 20, 30, 128];
        simulate_buffer_rgba(&mut buf, SimMode::Normal);
        assert_eq!(buf, vec![10, 20, 30, 128]);
    }

    #[test]
    fn grayscale_matches_rec709_weights() {
        // Pure green -> luma 0.7152 linear -> sRGB ~ 218.
        let g = simulate_pixel([0, 255, 0], SimMode::Grayscale);
        assert_eq!(g[0], g[1]);
        assert_eq!(g[1], g[2]);
        assert!((218..=222).contains(&(g[0] as i32)), "gray={g:?}");
        let r = simulate_pixel([255, 0, 0], SimMode::Grayscale);
        assert!(r[0] < g[0], "red luma below green luma");
    }

    #[test]
    fn deuteranopia_collapses_red_green() {
        // Classic red/green pair becomes near-identical under deuteranopia.
        let red = simulate_pixel([230, 25, 25], SimMode::Deuteranopia);
        let green = simulate_pixel([25, 230, 25], SimMode::Deuteranopia);
        let d = delta_e76(red, green);
        let raw = delta_e76([230, 25, 25], [25, 230, 25]);
        assert!(d < raw * 0.6 && d < 100.0, "simulated {d} vs raw {raw}");
    }

    #[test]
    fn lab_white_point_and_delta() {
        let white = to_lab([255, 255, 255]);
        assert!((white[0] - 100.0).abs() < 0.5, "{white:?}");
        assert!(white[1].abs() < 1.0 && white[2].abs() < 1.0);
        assert!((delta_e76([0, 0, 0], [255, 255, 255]) - 100.0).abs() < 1.0);
        assert_eq!(delta_e76([10, 20, 30], [10, 20, 30]), 0.0);
    }

    #[test]
    fn buffer_preserves_alpha_and_tail() {
        let mut buf = vec![255u8, 0, 0, 77, 9];
        simulate_buffer_rgba(&mut buf, SimMode::Grayscale);
        assert_eq!(buf[3], 77);
        assert_eq!(buf[4], 9); // partial pixel untouched
        assert!(buf[0] != 255 || buf[1] != 0);
    }
}
