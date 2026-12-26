//! Dual-map overlay (spec T3-07).
//!
//! Each citation links a citing journal (left) to a cited journal (right).
//! Journals are grouped into macro disciplines by an extensible rule list
//! (`(needle, category)`, first match wins, case-insensitive substring). For
//! every discipline pair the module reports the observed count `O`, the count
//! expected under independence `E = row·col / N`, and a z-score
//! `z = (O − E) / √E` (Poisson approximation). The SVG draws bezier bundles
//! coloured by the source discipline.

use crate::{VizError, VizResult, palette};
use res_svg::SvgDoc;
use std::collections::BTreeMap;

/// One citation: citing journal → cited journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    /// Citing journal name.
    pub citing: String,
    /// Cited journal name.
    pub cited: String,
}

/// Map a journal name to a discipline. Unmatched names go to `Other`.
pub fn categorise(journal: &str, rules: &[(&str, &str)]) -> String {
    let lower = journal.to_lowercase();
    rules
        .iter()
        .find(|(needle, _)| lower.contains(&needle.to_lowercase()))
        .map_or_else(|| "Other".to_string(), |(_, cat)| (*cat).to_string())
}

/// One discipline pair with its statistics.
#[derive(Debug, Clone, PartialEq)]
pub struct Flow {
    /// Source (citing) discipline.
    pub from: String,
    /// Target (cited) discipline.
    pub to: String,
    /// Observed citations.
    pub observed: u64,
    /// Expected under independence.
    pub expected: f64,
    /// `(O − E) / √E`.
    pub z: f64,
}

/// Dual-map result.
#[derive(Debug, Clone, PartialEq)]
pub struct DualMap {
    /// Source disciplines with totals, descending.
    pub sources: Vec<(String, u64)>,
    /// Target disciplines with totals, descending.
    pub targets: Vec<(String, u64)>,
    /// All observed pairs, sorted by z-score descending.
    pub flows: Vec<Flow>,
    /// Total citations.
    pub total: u64,
}

impl DualMap {
    /// Dominant paths: pairs whose z-score reaches `z_min` (1.96 ≈ p < 0.05).
    pub fn dominant(&self, z_min: f64) -> Vec<&Flow> {
        self.flows.iter().filter(|f| f.z >= z_min).collect()
    }
}

/// Build the dual map from citations and the two rule lists.
pub fn build(
    citations: &[Citation],
    source_rules: &[(&str, &str)],
    target_rules: &[(&str, &str)],
) -> VizResult<DualMap> {
    if citations.is_empty() {
        return Err(VizError::InvalidInput("no citations".into()));
    }
    let mut pairs: BTreeMap<(String, String), u64> = BTreeMap::new();
    let mut row: BTreeMap<String, u64> = BTreeMap::new();
    let mut col: BTreeMap<String, u64> = BTreeMap::new();
    for c in citations {
        let from = categorise(&c.citing, source_rules);
        let to = categorise(&c.cited, target_rules);
        *pairs.entry((from.clone(), to.clone())).or_insert(0) += 1;
        *row.entry(from).or_insert(0) += 1;
        *col.entry(to).or_insert(0) += 1;
    }
    let total = citations.len() as u64;
    let total_f = total as f64;
    let mut flows: Vec<Flow> = pairs
        .into_iter()
        .map(|((from, to), observed)| {
            let expected = row[&from] as f64 * col[&to] as f64 / total_f;
            let z = (observed as f64 - expected) / expected.sqrt();
            Flow {
                from,
                to,
                observed,
                expected,
                z,
            }
        })
        .collect();
    flows.sort_by(|a, b| {
        b.z.total_cmp(&a.z)
            .then(a.from.cmp(&b.from))
            .then(a.to.cmp(&b.to))
    });
    let mut sources: Vec<(String, u64)> = row.into_iter().collect();
    sources.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut targets: Vec<(String, u64)> = col.into_iter().collect();
    targets.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(DualMap {
        sources,
        targets,
        flows,
        total,
    })
}

const W: f64 = 1200.0;
const H: f64 = 720.0;
const LEFT_X: f64 = 260.0;
const RIGHT_X: f64 = 940.0;
const TOP: f64 = 100.0;
const PLOT_H: f64 = 560.0;
const NODE_W: f64 = 18.0;

/// Dual-map SVG. Node heights and band widths share one scale, so every node's
/// bands add up exactly to its height.
pub fn to_svg(map: &DualMap, title: &str) -> VizResult<String> {
    if map.flows.is_empty() {
        return Err(VizError::InvalidInput("nothing to draw".into()));
    }
    let max_total = map
        .sources
        .first()
        .map(|s| s.1)
        .unwrap_or(1)
        .max(map.targets.first().map(|t| t.1).unwrap_or(1)) as f64;
    let scale = PLOT_H / max_total;
    let src_index: BTreeMap<&str, usize> = map
        .sources
        .iter()
        .enumerate()
        .map(|(i, (name, _))| (name.as_str(), i))
        .collect();

    let mut doc = SvgDoc::new(W, H)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;

    let mut src_off: Vec<f64> = Vec::with_capacity(map.sources.len());
    let mut src_y: Vec<f64> = Vec::with_capacity(map.sources.len());
    let mut cursor = TOP;
    for (_, total) in &map.sources {
        src_y.push(cursor);
        src_off.push(cursor);
        cursor += *total as f64 * scale + 6.0;
    }
    let mut tgt_y: BTreeMap<&str, f64> = BTreeMap::new();
    let mut tgt_off: BTreeMap<&str, f64> = BTreeMap::new();
    let mut cursor = TOP;
    for (name, total) in &map.targets {
        tgt_y.insert(name.as_str(), cursor);
        tgt_off.insert(name.as_str(), cursor);
        cursor += *total as f64 * scale + 6.0;
    }

    for flow in &map.flows {
        let Some(&si) = src_index.get(flow.from.as_str()) else {
            continue;
        };
        let band = flow.observed as f64 * scale;
        let s0 = src_off[si];
        let s1 = s0 + band;
        src_off[si] = s1;
        let t0 = tgt_off[flow.to.as_str()];
        let t1 = t0 + band;
        tgt_off.insert(flow.to.as_str(), t1);
        let x1 = LEFT_X + NODE_W;
        let x2 = RIGHT_X;
        let xm = (x1 + x2) / 2.0;
        let d = format!(
            "M {x1:.2} {s0:.2} C {xm:.2} {s0:.2} {xm:.2} {t0:.2} {x2:.2} {t0:.2} L {x2:.2} {t1:.2} C {xm:.2} {t1:.2} {xm:.2} {s1:.2} {x1:.2} {s1:.2} Z"
        );
        doc.path(&d, palette(si), "none", 0.45)?;
    }

    for (i, (name, total)) in map.sources.iter().enumerate() {
        let h = *total as f64 * scale;
        doc.rect(LEFT_X, src_y[i], NODE_W, h.max(1.0), palette(i))?;
        doc.text(LEFT_X - 8.0, src_y[i] + 12.0, &format!("{name} ({total})"))?;
    }
    for (name, total) in &map.targets {
        let y = tgt_y[name.as_str()];
        let h = *total as f64 * scale;
        doc.rect(RIGHT_X, y, NODE_W, h.max(1.0), "#555555")?;
        doc.text(
            RIGHT_X + NODE_W + 6.0,
            y + 12.0,
            &format!("{name} ({total})"),
        )?;
    }
    let groups: Vec<(&str, String)> = map
        .sources
        .iter()
        .enumerate()
        .take(4)
        .map(|(i, (name, _))| (palette(i), name.clone()))
        .collect();
    crate::legend(&mut doc, 20.0, H - 90.0, "Colour = citing source", &groups)?;
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: [(&str, &str); 2] = [("chem", "Chemistry"), ("bio", "Biology")];
    const TGT: [(&str, &str); 1] = [("physics", "Physics")];

    fn cit(a: &str, b: &str) -> Citation {
        Citation {
            citing: a.into(),
            cited: b.into(),
        }
    }

    #[test]
    fn categorise_is_case_insensitive_with_default() {
        assert_eq!(categorise("Journal of CHEMISTRY", &SRC), "Chemistry");
        assert_eq!(categorise("Random Letters", &SRC), "Other");
    }

    #[test]
    fn expected_and_z_follow_formula() -> VizResult<()> {
        let cites = [
            cit("chem one", "physics a"),
            cit("chem two", "physics b"),
            cit("bio one", "physics c"),
            cit("bio two", "physics d"),
        ];
        let map = build(&cites, &SRC, &TGT)?;
        assert_eq!(map.total, 4);
        let chem = map
            .flows
            .iter()
            .find(|f| f.from == "Chemistry")
            .ok_or_else(|| VizError::Numeric("missing flow".into()))?;
        assert_eq!(chem.observed, 2);
        assert!((chem.expected - 2.0).abs() < 1e-12);
        assert!(chem.z.abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn dominant_paths_are_filtered_and_sorted() -> VizResult<()> {
        // Chemistry→Physics ×10, Biology→Physics ×1, Biology→Other ×9.
        // Expected: Bio→Other z≈2.12, Chem→Phys z≈1.92, Bio→Phys z≈−1.92.
        let mut cites = Vec::new();
        for _ in 0..10 {
            cites.push(cit("chem a", "physics a"));
        }
        cites.push(cit("bio a", "physics b"));
        for _ in 0..9 {
            cites.push(cit("bio b", "math c"));
        }
        let map = build(&cites, &SRC, &TGT)?;
        assert_eq!(map.flows[0].from, "Biology");
        assert_eq!(map.flows[0].to, "Other");
        assert!(map.flows.windows(2).all(|w| w[0].z >= w[1].z));
        assert_eq!(map.dominant(1.96).len(), 1);
        Ok(())
    }

    #[test]
    fn empty_input_is_rejected() {
        assert!(build(&[], &SRC, &TGT).is_err());
    }

    #[test]
    fn svg_draws_bundles() -> VizResult<()> {
        let cites = [cit("chem a", "physics a"), cit("bio a", "physics b")];
        let map = build(&cites, &SRC, &TGT)?;
        assert!(to_svg(&map, "Dual map")?.contains("<path"));
        Ok(())
    }
}
