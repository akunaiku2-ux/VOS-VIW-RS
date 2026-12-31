//! Themes, palettes and axis tick generation for Chart Studio.

/// Default ink colour for axes and box outlines.
pub const INK: &str = "#222222";

/// Resolved theme colours.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeSpec {
    pub bg: String,
    pub fg: String,
    pub grid: String,
    pub panel: String,
    pub point: String,
}

/// Theme by recipe name (`classic_apa` default, `stata`, `minimal`, `dark`).
pub fn theme_by_name(name: &str) -> ThemeSpec {
    let (bg, fg, grid, panel, point) = match name.to_ascii_lowercase().as_str() {
        "stata" => ("#FFFFFF", INK, "#BFBFBF", "#EDEDED", "#333333"),
        "minimal" => ("#FFFFFF", INK, "#F0F0F0", "#F7F7F7", "#444444"),
        "dark" => ("#1E1E1E", "#EDEDED", "#4A4A4A", "#2E2E2E", "#CCCCCC"),
        _ => ("#FFFFFF", INK, "#D9D9D9", "#F2F2F2", "#444444"),
    };
    ThemeSpec {
        bg: bg.to_string(),
        fg: fg.to_string(),
        grid: grid.to_string(),
        panel: panel.to_string(),
        point: point.to_string(),
    }
}

/// Categorical palettes plus sequential/diverging gradients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Palette {
    OkabeIto,
    Viridis,
    Tableau,
}

const OKABE_ITO: [&str; 8] = [
    "#E69F00", "#56B4E9", "#009E73", "#F0E442", "#0072B2", "#D55E00", "#CC79A7", "#999999",
];
const TABLEAU: [&str; 10] = [
    "#4E79A7", "#F28E2B", "#E15759", "#76B7B2", "#59A14F", "#EDC948", "#B07AA1", "#FF9DA7",
    "#9C755F", "#BAB0AC",
];
const VIRIDIS_STOPS: [&str; 10] = [
    "#440154", "#482878", "#3F4788", "#31688E", "#26828E", "#1F9E89", "#35B779", "#6ECE58",
    "#B5DE2B", "#FDE725",
];

fn parse_hex(colour: &str) -> (f64, f64, f64) {
    let h = colour.trim_start_matches('#');
    let part = |s: &str| u8::from_str_radix(s, 16).unwrap_or(0) as f64;
    if h.len() == 6 {
        (part(&h[0..2]), part(&h[2..4]), part(&h[4..6]))
    } else {
        (0.0, 0.0, 0.0)
    }
}

fn lerp_hex(a: &str, b: &str, t: f64) -> String {
    let (ar, ag, ab) = parse_hex(a);
    let (br, bg, bb) = parse_hex(b);
    let t = t.clamp(0.0, 1.0);
    let conv = |x: f64, y: f64| (x + (y - x) * t).round().clamp(0.0, 255.0) as u8;
    format!(
        "#{:02X}{:02X}{:02X}",
        conv(ar, br),
        conv(ag, bg),
        conv(ab, bb)
    )
}

fn multi_stop(stops: &[&str], t: f64) -> String {
    if stops.len() == 1 {
        return stops[0].to_string();
    }
    let t = t.clamp(0.0, 1.0) * (stops.len() - 1) as f64;
    let i = (t.floor() as usize).min(stops.len() - 2);
    lerp_hex(stops[i], stops[i + 1], t - i as f64)
}

impl Palette {
    /// Parse a palette name (`okabe_ito` default, `viridis`, `tableau`).
    pub fn parse(name: &str) -> Palette {
        match name.to_ascii_lowercase().as_str() {
            "viridis" => Palette::Viridis,
            "tableau" => Palette::Tableau,
            _ => Palette::OkabeIto,
        }
    }

    /// Categorical colour for series index `i` (cycles).
    pub fn color(&self, i: usize) -> String {
        match self {
            Palette::OkabeIto => OKABE_ITO[i % OKABE_ITO.len()].to_string(),
            Palette::Tableau => TABLEAU[i % TABLEAU.len()].to_string(),
            Palette::Viridis => multi_stop(&VIRIDIS_STOPS, (i % 8) as f64 / 7.0),
        }
    }

    /// Sequential gradient colour for `t` in [0, 1].
    pub fn gradient(&self, t: f64) -> String {
        match self {
            Palette::Viridis => multi_stop(&VIRIDIS_STOPS, t),
            Palette::OkabeIto => lerp_hex("#F7FBFF", "#0072B2", t),
            Palette::Tableau => lerp_hex("#F7FBFF", "#4E79A7", t),
        }
    }

    /// Diverging colour for correlation `r` in [-1, 1] (blue-white-coral).
    pub fn diverging(&self, r: f64) -> String {
        if r < 0.0 {
            lerp_hex("#F7F7F7", "#2166AC", (-r).clamp(0.0, 1.0))
        } else {
            lerp_hex("#F7F7F7", "#D6604D", r.clamp(0.0, 1.0))
        }
    }

    /// Likert level colour (1-based level of `levels`, diverging scale).
    pub fn likert_colour(&self, level: i64, levels: i64) -> String {
        if levels <= 1 {
            return "#999999".to_string();
        }
        let t = (level - 1) as f64 / (levels - 1) as f64;
        self.diverging(2.0 * t - 1.0)
    }
}

/// "Nice" axis ticks (1/2/2.5/5/10 steps) covering [lo, hi].
pub fn nice_ticks(lo: f64, hi: f64, target: usize) -> Vec<f64> {
    if !(lo.is_finite() && hi.is_finite()) || hi <= lo {
        return Vec::new();
    }
    let raw = (hi - lo) / target.max(1) as f64;
    if raw <= 0.0 || raw.is_nan() {
        return Vec::new();
    }
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let step_norm = if norm < 1.5 {
        1.0
    } else if norm < 3.0 {
        2.0
    } else if norm < 7.0 {
        5.0
    } else {
        10.0
    };
    let step = step_norm * mag;
    let start = (lo / step).ceil() * step;
    let mut ticks = Vec::new();
    let mut v = start;
    while v <= hi + step * 1e-9 && ticks.len() < 64 {
        ticks.push(v);
        v += step;
    }
    ticks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_cycle_and_parse() {
        let p = Palette::parse("okabe_ito");
        assert_eq!(p.color(0), "#E69F00");
        assert_eq!(p.color(8), "#E69F00");
        assert_eq!(Palette::parse("VIRIDIS").color(0), "#440154");
        assert_ne!(
            Palette::parse("tableau").color(1),
            Palette::parse("viridis").color(1)
        );
    }

    #[test]
    fn gradients_hit_endpoints() {
        let v = Palette::Viridis;
        assert_eq!(v.gradient(0.0), "#440154");
        assert_eq!(v.gradient(1.0), "#FDE725");
        let d = Palette::OkabeIto;
        assert_eq!(d.diverging(0.0), "#F7F7F7");
        assert_eq!(d.diverging(-1.0), "#2166AC");
        assert_eq!(d.diverging(1.0), "#D6604D");
        assert_eq!(d.likert_colour(3, 5), "#F7F7F7");
    }

    #[test]
    fn nice_ticks_cover_range() {
        let ticks = nice_ticks(0.0, 97.0, 5);
        assert!(ticks.len() >= 4 && ticks.len() <= 7, "{ticks:?}");
        assert!(ticks.first().copied().unwrap_or(0.0) <= 0.0);
        assert!(*ticks.last().expect("last") >= 80.0);
        let t2 = nice_ticks(-3.0, 3.0, 6);
        assert!(
            t2.windows(2).all(|w| (w[1] - w[0] - 1.0).abs() < 1e-9),
            "{t2:?}"
        );
        assert!(nice_ticks(5.0, 5.0, 5).is_empty());
    }

    #[test]
    fn themes_resolve() {
        assert_eq!(theme_by_name("dark").bg, "#1E1E1E");
        assert_eq!(theme_by_name("unknown").bg, "#FFFFFF");
        assert_eq!(theme_by_name("STATA").grid, "#BFBFBF");
    }
}
