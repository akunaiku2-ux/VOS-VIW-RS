//! Reference Publication Year Spectroscopy (RPYS), spec T3-06.
//!
//! Counts cited reference years `f(y)` over the observed span. The deviation
//! `d(y) = f(y) - median(f(y-2..=y+2))` follows Marx et al. (2014). The window
//! is clipped to the observed span, so edge years use the years that exist.
//! Peaks are the largest positive deviations.

use crate::{VizError, VizResult};
use res_svg::SvgDoc;

/// One year of the spectrum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Cited year.
    pub year: i32,
    /// Number of references to that year.
    pub count: u64,
    /// Deviation from the local 5-year median.
    pub deviation: f64,
}

/// Full spectrum plus the strongest peaks.
#[derive(Debug, Clone, PartialEq)]
pub struct Rpys {
    /// One point per year from the first to the last observed year.
    pub points: Vec<Point>,
    /// Top peaks (positive deviation), largest first.
    pub peaks: Vec<Point>,
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    }
}

/// Compute the RPYS spectrum. `n_peaks` must be at least 1.
pub fn analyze(cited_years: &[i32], n_peaks: usize) -> VizResult<Rpys> {
    if n_peaks == 0 {
        return Err(VizError::InvalidInput("n_peaks must be at least 1".into()));
    }
    if cited_years.is_empty() {
        return Err(VizError::InvalidInput("no cited years".into()));
    }
    if cited_years.iter().any(|y| !(1000..=3000).contains(y)) {
        return Err(VizError::InvalidInput(
            "cited year outside 1000..=3000".into(),
        ));
    }
    let first = cited_years.iter().copied().min().unwrap_or(0);
    let last = cited_years.iter().copied().max().unwrap_or(0);
    let span = (last - first + 1) as usize;
    let mut counts = vec![0u64; span];
    for &y in cited_years {
        if let Some(slot) = counts.get_mut((y - first) as usize) {
            *slot += 1;
        }
    }
    let mut points = Vec::with_capacity(span);
    for (i, &count) in counts.iter().enumerate() {
        let lo = i.saturating_sub(2);
        let hi = (i + 2).min(span - 1);
        let mut window: Vec<f64> = counts
            .get(lo..=hi)
            .unwrap_or(&[])
            .iter()
            .map(|c| *c as f64)
            .collect();
        let deviation = count as f64 - median(&mut window);
        points.push(Point {
            year: first + i as i32,
            count,
            deviation,
        });
    }
    let mut ranked: Vec<Point> = points
        .iter()
        .copied()
        .filter(|p| p.deviation > 0.0)
        .collect();
    ranked.sort_by(|a, b| {
        b.deviation
            .total_cmp(&a.deviation)
            .then(a.year.cmp(&b.year))
    });
    ranked.truncate(n_peaks);
    Ok(Rpys {
        points,
        peaks: ranked,
    })
}

/// Bar chart of deviations; peaks are labelled.
pub fn to_svg(rpys: &Rpys, title: &str) -> VizResult<String> {
    const W: f64 = 1200.0;
    const H: f64 = 520.0;
    const X0: f64 = 80.0;
    const Y0: f64 = 90.0;
    const BASE: f64 = 330.0;
    let max_abs = rpys
        .points
        .iter()
        .map(|p| p.deviation.abs())
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let n = rpys.points.len().max(1) as f64;
    let bar_w = ((W - X0 - 40.0) / n).max(1.0);
    let scale = (BASE - Y0) / max_abs;
    let mut doc = SvgDoc::new(W, H)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;
    doc.line(X0, BASE, W - 40.0, BASE, "#333333")?;
    for (i, p) in rpys.points.iter().enumerate() {
        let x = X0 + i as f64 * bar_w;
        let h = p.deviation.abs() * scale;
        let (y, fill) = if p.deviation >= 0.0 {
            (BASE - h, "#0072B2")
        } else {
            (BASE, "#D55E00")
        };
        doc.rect(x, y, (bar_w - 1.0).max(0.5), h.max(0.5), fill)?;
    }
    for peak in &rpys.peaks {
        let i = (peak.year - rpys.points.first().map(|p| p.year).unwrap_or(peak.year)) as f64;
        let x = X0 + i * bar_w;
        let y = BASE - peak.deviation * scale;
        doc.text(x, y - 6.0, &peak.year.to_string())?;
    }
    crate::legend(
        &mut doc,
        900.0,
        56.0,
        "Bar height = |deviation|",
        &[
            ("#0072B2", "Positive deviation (peak candidate)".to_string()),
            ("#D55E00", "Negative deviation".to_string()),
        ],
    )?;
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_spike_is_the_top_peak() -> VizResult<()> {
        let mut years: Vec<i32> = (2000..=2020).collect();
        years.extend(std::iter::repeat_n(2010, 10));
        let r = analyze(&years, 3)?;
        let top = r.peaks.first().copied();
        assert_eq!(top.map(|p| p.year), Some(2010));
        assert!((top.map(|p| p.deviation).unwrap_or(0.0) - 10.0).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn neighbours_of_spike_are_not_peaks() -> VizResult<()> {
        let mut years: Vec<i32> = (2000..=2020).collect();
        years.extend(std::iter::repeat_n(2010, 10));
        let r = analyze(&years, 5)?;
        let near = r.points.iter().find(|p| p.year == 2008).copied();
        assert_eq!(near.map(|p| p.deviation), Some(0.0));
        Ok(())
    }

    #[test]
    fn rejects_empty_and_out_of_range() {
        assert!(analyze(&[], 1).is_err());
        assert!(analyze(&[12], 1).is_err());
        assert!(analyze(&[2000], 0).is_err());
    }
}
