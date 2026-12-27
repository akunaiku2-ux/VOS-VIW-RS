//! Forest and funnel plots as deterministic SVG (spec §9.2, T3-10).
//!
//! Colours follow the Okabe-Ito palette. Ratio measures (OR/RR) are drawn on the
//! exponentiated scale with the null line at 1; other measures use 0.

use crate::bias::{ForestRow, Funnel};
use crate::pool::{Heterogeneity, RandomEffects};
use crate::{MetaError, MetaResult};
use res_svg::SvgDoc;

const W: f64 = 1200.0;
const LEFT_X: f64 = 20.0;
const PLOT_X0: f64 = 420.0;
const PLOT_X1: f64 = 960.0;
const RIGHT_X: f64 = 980.0;
const ROW_H: f64 = 34.0;
const TOP: f64 = 90.0;
const BOTTOM_PAD: f64 = 120.0;
const BLUE: &str = "#0072B2";
const VERMILLION: &str = "#D55E00";
const GREEN: &str = "#009E73";
const LINE: &str = "#333333";
const GREY: &str = "#888888";
const WHITE: &str = "#ffffff";

/// Scale on which the forest plot is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleKind {
    /// Identity scale (MD, SMD, Fisher z); null line at 0.
    Linear,
    /// Exponentiated scale (OR, RR); null line at 1.
    Ratio,
}

impl ScaleKind {
    fn transform(self, x: f64) -> f64 {
        match self {
            Self::Linear => x,
            Self::Ratio => x.exp(),
        }
    }

    fn null_value(self) -> f64 {
        match self {
            Self::Linear => 0.0,
            Self::Ratio => 1.0,
        }
    }
}

fn map_range(v: f64, lo: f64, hi: f64, x0: f64, x1: f64) -> f64 {
    x0 + (v - lo) / (hi - lo) * (x1 - x0)
}

/// Axis bounds with 5% padding. Degenerate ranges get ±1.
fn axis_bounds(values: &[f64]) -> MetaResult<(f64, f64)> {
    let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !(lo.is_finite() && hi.is_finite()) {
        return Err(MetaError::Numeric("axis values are not finite".into()));
    }
    let pad = if hi > lo { (hi - lo) * 0.05 } else { 1.0 };
    Ok((lo - pad, hi + pad))
}

/// Render a forest plot. Rows and pooled CI use the model scale; `scale` decides the display.
pub fn forest_svg(
    rows: &[ForestRow],
    pooled: &RandomEffects,
    het: &Heterogeneity,
    scale: ScaleKind,
    title: &str,
) -> MetaResult<String> {
    if rows.is_empty() {
        return Err(MetaError::InvalidInput(
            "forest plot needs at least one study".into(),
        ));
    }
    let null = scale.null_value();
    let tr = |x: f64| scale.transform(x);
    let mut values = vec![null, tr(pooled.pooled.ci_low), tr(pooled.pooled.ci_high)];
    for r in rows {
        values.push(tr(r.ci_low));
        values.push(tr(r.ci_high));
    }
    let (lo, hi) = axis_bounds(&values)?;
    let x_of = |v: f64| map_range(v, lo, hi, PLOT_X0, PLOT_X1);
    let max_w = rows
        .iter()
        .map(|r| r.weight_pct)
        .fold(0.0_f64, f64::max)
        .max(f64::MIN_POSITIVE);
    let n = rows.len() as f64;
    let plot_bottom = TOP + ROW_H * n;
    let height = plot_bottom + BOTTOM_PAD;

    let mut doc = SvgDoc::new(W, height)?;
    doc.rect(0.0, 0.0, W, height, WHITE)?;
    doc.text(LEFT_X, 40.0, title)?;
    doc.text(LEFT_X, 66.0, "Study")?;
    doc.text(RIGHT_X, 66.0, "Effect [95% CI]  weight")?;

    let null_x = x_of(null);
    doc.line(null_x, TOP - 10.0, null_x, plot_bottom + ROW_H, GREY)?;

    for (i, r) in rows.iter().enumerate() {
        let y = TOP + ROW_H * i as f64 + ROW_H / 2.0;
        let est = tr(r.effect);
        let (low, high) = (tr(r.ci_low), tr(r.ci_high));
        doc.text(LEFT_X, y + 4.0, &r.label)?;
        doc.line(x_of(low), y, x_of(high), y, LINE)?;
        let size = 6.0 + 14.0 * (r.weight_pct / max_w).sqrt();
        doc.rect(x_of(est) - size / 2.0, y - size / 2.0, size, size, BLUE)?;
        doc.text(
            RIGHT_X,
            y + 4.0,
            &format!("{est:.2} [{low:.2}, {high:.2}]  {:.1}%", r.weight_pct),
        )?;
    }

    let y_p = plot_bottom + ROW_H / 2.0;
    let p = &pooled.pooled;
    let (p_est, p_low, p_high) = (tr(p.estimate), tr(p.ci_low), tr(p.ci_high));
    doc.text(LEFT_X, y_p + 4.0, "Random effects (pooled)")?;
    doc.polygon(
        &[
            (x_of(p_low), y_p),
            (x_of(p_est), y_p - 8.0),
            (x_of(p_high), y_p),
            (x_of(p_est), y_p + 8.0),
        ],
        VERMILLION,
    )?;
    doc.text(
        RIGHT_X,
        y_p + 4.0,
        &format!("{p_est:.2} [{p_low:.2}, {p_high:.2}]"),
    )?;

    let y_h = plot_bottom + ROW_H * 1.5 + 20.0;
    doc.text(
        LEFT_X,
        y_h,
        &format!(
            "I² = {:.1}%   τ² = {:.4}   Q = {:.2} (df = {:.0}, p = {:.4})   k = {}",
            het.i2, pooled.tau2, het.q, het.df, het.p_q, pooled.k
        ),
    )?;
    let y_axis = y_h + 30.0;
    doc.text(PLOT_X0, y_axis, &format!("{lo:.2}"))?;
    doc.text(PLOT_X1 - 40.0, y_axis, &format!("{hi:.2}"))?;
    Ok(doc.finish())
}

/// Render a funnel plot: effect on X, standard error on an inverted Y axis (0 at top).
pub fn funnel_svg(funnel: &Funnel, title: &str) -> MetaResult<String> {
    if funnel.points.is_empty() {
        return Err(MetaError::InvalidInput(
            "funnel plot needs at least one study".into(),
        ));
    }
    let se_max = funnel.boundary.last().map(|b| b.0).unwrap_or(0.0);
    if se_max.is_nan() || se_max <= 0.0 {
        return Err(MetaError::Numeric(
            "largest standard error must be > 0".into(),
        ));
    }
    let mut xs: Vec<f64> = funnel.points.iter().map(|p| p.effect).collect();
    xs.push(funnel.centre);
    for (_, low, high) in &funnel.boundary {
        xs.push(*low);
        xs.push(*high);
    }
    let (lo, hi) = axis_bounds(&xs)?;

    const X0: f64 = 120.0;
    const X1: f64 = 1080.0;
    const Y0: f64 = 110.0;
    const Y1: f64 = 480.0;
    let height = 560.0;
    let x_of = |v: f64| map_range(v, lo, hi, X0, X1);
    let y_of = |se: f64| Y0 + se / se_max * (Y1 - Y0);

    let mut doc = SvgDoc::new(W, height)?;
    doc.rect(0.0, 0.0, W, height, WHITE)?;
    doc.text(20.0, 40.0, title)?;
    // Pseudo-CI triangle: left and right edges from the apex to the base.
    for pair in funnel.boundary.windows(2) {
        if let [a, b] = pair {
            doc.line(x_of(a.1), y_of(a.0), x_of(b.1), y_of(b.0), LINE)?;
            doc.line(x_of(a.2), y_of(a.0), x_of(b.2), y_of(b.0), LINE)?;
        }
    }
    doc.line(x_of(funnel.centre), Y0, x_of(funnel.centre), Y1, GREY)?;
    for p in &funnel.points {
        doc.circle(x_of(p.effect), y_of(p.se), 4.0, GREEN)?;
    }
    doc.text(20.0, Y0, "SE 0")?;
    doc.text(20.0, Y1, &format!("SE {se_max:.3}"))?;
    doc.text(X0, Y1 + 24.0, &format!("{lo:.2}"))?;
    doc.text(X1 - 40.0, Y1 + 24.0, &format!("{hi:.2}"))?;
    doc.text(X0 + 360.0, Y1 + 44.0, "Effect")?;
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bias::{forest_rows, funnel};
    use crate::effect::Effect;
    use crate::pool::{heterogeneity, random_effects_dl};

    fn sample() -> (Vec<String>, Vec<Effect>) {
        let effects = vec![
            Effect { y: 0.3, v: 0.04 },
            Effect { y: 0.5, v: 0.09 },
            Effect { y: 0.1, v: 0.16 },
            Effect { y: 0.6, v: 0.25 },
        ];
        let labels = ["Alpha", "Beta & Co", "Gamma", "Delta"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        (labels, effects)
    }

    /// Golden-file assertion (§31): compares `actual` with the stored file
    /// under `tests/golden/`. Refresh with `GOLDEN_UPDATE=1 cargo test`.
    /// A missing golden panics with the content hex-encoded (160-char
    /// lines) so the file can be bootstrapped from CI logs.
    fn assert_golden(name: &str, actual: &str) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("golden")
            .join(name);
        if std::env::var_os("GOLDEN_UPDATE").is_some() {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("create golden dir");
            }
            std::fs::write(&path, actual).expect("write golden");
            return;
        }
        match std::fs::read_to_string(&path) {
            Ok(expected) => assert_eq!(
                expected, actual,
                "golden mismatch: {name} (refresh: GOLDEN_UPDATE=1 cargo test)"
            ),
            Err(_) => {
                let hex: String = actual.bytes().map(|b| format!("{b:02x}")).collect();
                for chunk in hex.as_bytes().chunks(160) {
                    println!(
                        "GOLDEN_HEX {name} {}",
                        std::str::from_utf8(chunk).expect("hex is ascii")
                    );
                }
                panic!("missing golden file {name}; hex harvested above");
            }
        }
    }

    #[test]
    fn forest_svg_matches_golden() -> MetaResult<()> {
        let (labels, effects) = sample();
        let re = random_effects_dl(&effects)?;
        let rows = forest_rows(&labels, &effects, re.tau2)?;
        let het = heterogeneity(&effects)?;
        let svg = forest_svg(&rows, &re, &het, ScaleKind::Linear, "Forest")?;
        assert_golden("forest.svg", &svg);
        Ok(())
    }

    #[test]
    fn forest_svg_contains_labels_pooled_diamond_and_escapes_text() -> MetaResult<()> {
        let (labels, effects) = sample();
        let re = random_effects_dl(&effects)?;
        let rows = forest_rows(&labels, &effects, re.tau2)?;
        let het = heterogeneity(&effects)?;
        let svg = forest_svg(&rows, &re, &het, ScaleKind::Linear, "Forest")?;
        assert!(svg.contains("<svg"));
        assert!(svg.contains("Alpha"));
        assert!(svg.contains("Beta &amp; Co"));
        assert!(svg.contains("<polygon"));
        Ok(())
    }

    #[test]
    fn forest_svg_ratio_scale_renders() -> MetaResult<()> {
        let (labels, effects) = sample();
        let re = random_effects_dl(&effects)?;
        let rows = forest_rows(&labels, &effects, re.tau2)?;
        let het = heterogeneity(&effects)?;
        assert!(forest_svg(&rows, &re, &het, ScaleKind::Ratio, "OR").is_ok());
        Ok(())
    }

    #[test]
    fn funnel_svg_has_one_marker_per_study() -> MetaResult<()> {
        let (_, effects) = sample();
        let f = funnel(&effects)?;
        let svg = funnel_svg(&f, "Funnel")?;
        assert_eq!(svg.matches("<circle").count(), effects.len());
        Ok(())
    }

    #[test]
    fn empty_inputs_are_rejected() {
        let re = RandomEffects {
            pooled: crate::pool::Pooled {
                estimate: 0.0,
                se: 1.0,
                ci_low: -1.0,
                ci_high: 1.0,
                z: 0.0,
                p: 1.0,
            },
            tau2: 0.0,
            k: 0,
            prediction: None,
        };
        let het = Heterogeneity {
            q: 0.0,
            df: 0.0,
            p_q: 1.0,
            i2: 0.0,
        };
        assert!(forest_svg(&[], &re, &het, ScaleKind::Linear, "x").is_err());
    }
}
