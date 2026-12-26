//! Thematic evolution and alluvial flow (spec T3-04).
//!
//! The corpus is split into `2..=6` time slices. Each slice supplies its theme
//! clusters (term sets). Consecutive slices are linked by a similarity between
//! their clusters: the Inclusion Index `|A∩B| / min(|A|,|B|)` by default, or
//! Jaccard / Cosine on the same sets. The alluvial SVG draws one column per
//! slice and one band per link.

use crate::{VizError, VizResult, palette};
use res_svg::SvgDoc;
use std::collections::BTreeSet;

/// Minimum and maximum number of time slices.
pub const SLICE_RANGE: std::ops::RangeInclusive<usize> = 2..=6;

/// A theme cluster: a name and its term set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cluster {
    /// Display name, e.g. `#0`.
    pub name: String,
    /// Member terms.
    pub terms: BTreeSet<String>,
}

/// One time slice with its clusters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slice {
    /// Slice label, e.g. `2015–2018`.
    pub label: String,
    /// Theme clusters in this slice.
    pub clusters: Vec<Cluster>,
}

/// Similarity used between clusters of consecutive slices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// `|A∩B| / min(|A|,|B|)` (default in the spec).
    Inclusion,
    /// `|A∩B| / |A∪B|`.
    Jaccard,
    /// `|A∩B| / sqrt(|A|·|B|)` on binary term vectors.
    Cosine,
}

/// A link between cluster `from` of slice `slice` and cluster `to` of slice `slice + 1`.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// Index of the earlier slice.
    pub slice: usize,
    /// Cluster index inside the earlier slice.
    pub from: usize,
    /// Cluster index inside the next slice.
    pub to: usize,
    /// Similarity in `(0, 1]`.
    pub value: f64,
}

/// Thematic evolution result.
#[derive(Debug, Clone, PartialEq)]
pub struct Evolution {
    /// Links between consecutive slices, only those at or above the threshold.
    pub links: Vec<Link>,
}

/// Similarity of two non-empty term sets under `measure`.
pub fn similarity(a: &BTreeSet<String>, b: &BTreeSet<String>, measure: Measure) -> f64 {
    let inter = a.intersection(b).count() as f64;
    let (na, nb) = (a.len() as f64, b.len() as f64);
    match measure {
        Measure::Inclusion => inter / na.min(nb),
        Measure::Jaccard => inter / (na + nb - inter),
        Measure::Cosine => inter / (na * nb).sqrt(),
    }
}

/// Build the thematic-evolution links. `threshold` is in `[0, 1]`.
pub fn build(slices: &[Slice], measure: Measure, threshold: f64) -> VizResult<Evolution> {
    if !SLICE_RANGE.contains(&slices.len()) {
        return Err(VizError::InvalidInput("need 2 to 6 time slices".into()));
    }
    if !(0.0..=1.0).contains(&threshold) {
        return Err(VizError::InvalidInput("threshold must be in [0, 1]".into()));
    }
    for slice in slices {
        if slice.clusters.is_empty() {
            return Err(VizError::InvalidInput(format!(
                "slice {} has no clusters",
                slice.label
            )));
        }
        if slice.clusters.iter().any(|c| c.terms.is_empty()) {
            return Err(VizError::InvalidInput(format!(
                "empty cluster in slice {}",
                slice.label
            )));
        }
    }
    let mut links = Vec::new();
    for (t, pair) in slices.windows(2).enumerate() {
        for (i, a) in pair[0].clusters.iter().enumerate() {
            for (j, b) in pair[1].clusters.iter().enumerate() {
                let value = similarity(&a.terms, &b.terms, measure);
                if value > 0.0 && value >= threshold {
                    links.push(Link {
                        slice: t,
                        from: i,
                        to: j,
                        value,
                    });
                }
            }
        }
    }
    Ok(Evolution { links })
}

const W: f64 = 1200.0;
const H: f64 = 760.0;
const TOP: f64 = 110.0;
const PLOT_H: f64 = 600.0;
const GAP: f64 = 8.0;
const NODE_W: f64 = 16.0;

/// Alluvial diagram SVG. Node height ∝ number of terms; band thickness ∝ similarity.
///
/// Each node's outgoing (and incoming) bands share its height in proportion
/// to their similarity, so the bands never overlap a node's extent.
pub fn alluvial_svg(slices: &[Slice], evo: &Evolution, title: &str) -> VizResult<String> {
    if slices.is_empty() {
        return Err(VizError::InvalidInput("nothing to draw".into()));
    }
    let k = slices.len();
    let col_x: Vec<f64> = (0..k)
        .map(|t| 120.0 + t as f64 * (W - 240.0) / (k - 1).max(1) as f64)
        .collect();
    let max_total = slices
        .iter()
        .map(|s| {
            let terms: usize = s.clusters.iter().map(|c| c.terms.len()).sum();
            terms as f64 + GAP * s.clusters.len().saturating_sub(1) as f64
        })
        .fold(1.0_f64, f64::max);
    let scale = PLOT_H / max_total;

    // Node geometry: top y and height per (slice, cluster).
    let mut node_top: Vec<Vec<f64>> = Vec::with_capacity(k);
    let mut node_h: Vec<Vec<f64>> = Vec::with_capacity(k);
    for slice in slices {
        let mut tops = Vec::with_capacity(slice.clusters.len());
        let mut heights = Vec::with_capacity(slice.clusters.len());
        let mut cursor = TOP;
        for c in &slice.clusters {
            let h = c.terms.len() as f64 * scale;
            tops.push(cursor);
            heights.push(h);
            cursor += h + GAP;
        }
        node_top.push(tops);
        node_h.push(heights);
    }

    // Sum of outgoing and incoming similarities per node, to split node heights.
    let mut out_sum: Vec<Vec<f64>> = node_h.iter().map(|h| vec![0.0; h.len()]).collect();
    let mut in_sum: Vec<Vec<f64>> = node_h.iter().map(|h| vec![0.0; h.len()]).collect();
    for link in &evo.links {
        out_sum[link.slice][link.from] += link.value;
        in_sum[link.slice + 1][link.to] += link.value;
    }

    let mut doc = SvgDoc::new(W, H)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;
    for (t, slice) in slices.iter().enumerate() {
        doc.text(col_x[t] - 20.0, TOP - 20.0, &slice.label)?;
    }

    let mut out_off: Vec<Vec<f64>> = node_top.clone();
    let mut in_off: Vec<Vec<f64>> = node_top.clone();
    for link in &evo.links {
        let s = link.slice;
        let (a, b) = (link.from, link.to);
        let ha = node_h[s][a];
        let hb = node_h[s + 1][b];
        let band = (ha * link.value / out_sum[s][a]).min(hb * link.value / in_sum[s + 1][b]);
        let x1 = col_x[s] + NODE_W;
        let x2 = col_x[s + 1];
        let xm = (x1 + x2) / 2.0;
        let s0 = out_off[s][a];
        let s1 = s0 + band;
        let t0 = in_off[s + 1][b];
        let t1 = t0 + band;
        out_off[s][a] = s1;
        in_off[s + 1][b] = t1;
        let d = format!(
            "M {x1:.2} {s0:.2} C {xm:.2} {s0:.2} {xm:.2} {t0:.2} {x2:.2} {t0:.2} L {x2:.2} {t1:.2} C {xm:.2} {t1:.2} {xm:.2} {s1:.2} {x1:.2} {s1:.2} Z"
        );
        doc.path(&d, palette(a), "none", 0.4)?;
    }

    for (t, slice) in slices.iter().enumerate() {
        for (i, c) in slice.clusters.iter().enumerate() {
            let y = node_top[t][i];
            let h = node_h[t][i].max(1.0);
            doc.rect(col_x[t], y, NODE_W, h, palette(i))?;
            doc.text(
                col_x[t] + NODE_W + 6.0,
                y + 12.0,
                &format!("{} ({})", c.name, c.terms.len()),
            )?;
        }
    }
    let classes = slices.iter().map(|s| s.clusters.len()).max().unwrap_or(0);
    let entries: Vec<(&str, String)> = (0..classes)
        .take(6)
        .map(|i| (palette(i), format!("Cluster {} (rank in slice)", i + 1)))
        .collect();
    crate::legend(&mut doc, 940.0, 56.0, "Colour = cluster", &entries)?;
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    fn cluster(name: &str, items: &[&str]) -> Cluster {
        Cluster {
            name: name.into(),
            terms: set(items),
        }
    }

    #[test]
    fn inclusion_index_matches_formula() {
        let a = set(&["x", "y"]);
        let b = set(&["x", "y", "z", "w"]);
        assert!((similarity(&a, &b, Measure::Inclusion) - 1.0).abs() < 1e-12);
        assert!((similarity(&a, &b, Measure::Jaccard) - 0.5).abs() < 1e-12);
        assert!((similarity(&a, &b, Measure::Cosine) - (2.0 / (8.0_f64).sqrt())).abs() < 1e-12);
    }

    #[test]
    fn links_only_between_consecutive_slices() -> VizResult<()> {
        let slices = [
            Slice {
                label: "A".into(),
                clusters: vec![cluster("#0", &["x", "y"]), cluster("#1", &["q"])],
            },
            Slice {
                label: "B".into(),
                clusters: vec![cluster("#0", &["x", "z"])],
            },
        ];
        let evo = build(&slices, Measure::Inclusion, 0.1)?;
        assert_eq!(evo.links.len(), 1);
        assert_eq!((evo.links[0].from, evo.links[0].to), (0, 0));
        Ok(())
    }

    #[test]
    fn rejects_bad_slice_counts() {
        let one = [Slice {
            label: "A".into(),
            clusters: vec![cluster("#0", &["x"])],
        }];
        assert!(build(&one, Measure::Jaccard, 0.0).is_err());
    }

    #[test]
    fn alluvial_svg_contains_bands() -> VizResult<()> {
        let slices = [
            Slice {
                label: "A".into(),
                clusters: vec![cluster("#0", &["x", "y"])],
            },
            Slice {
                label: "B".into(),
                clusters: vec![cluster("#0", &["x"])],
            },
        ];
        let evo = build(&slices, Measure::Inclusion, 0.0)?;
        let svg = alluvial_svg(&slices, &evo, "Evolution")?;
        assert!(svg.contains("<path"));
        Ok(())
    }
}
