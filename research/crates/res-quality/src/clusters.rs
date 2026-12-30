//! X-06 — multi-scenario partition comparison (exact ARI & NMI);
//! X-07 — sensitivity sweep driver + stability chart SVG.

use std::collections::BTreeMap;

fn comb2(n: f64) -> f64 {
    if n < 2.0 { 0.0 } else { n * (n - 1.0) / 2.0 }
}

/// Adjusted Rand Index between two partitions (exact, via
/// contingency combinations). Lengths are truncated to the shorter.
pub fn adjusted_rand_index(a: &[usize], b: &[usize]) -> f64 {
    let n = a.len().min(b.len());
    if n < 2 {
        return 1.0;
    }
    let mut contingency: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut count_a: BTreeMap<usize, usize> = BTreeMap::new();
    let mut count_b: BTreeMap<usize, usize> = BTreeMap::new();
    for i in 0..n {
        *contingency.entry((a[i], b[i])).or_insert(0) += 1;
        *count_a.entry(a[i]).or_insert(0) += 1;
        *count_b.entry(b[i]).or_insert(0) += 1;
    }
    let sum_ij: f64 = contingency.values().map(|&c| comb2(c as f64)).sum();
    let sum_a: f64 = count_a.values().map(|&c| comb2(c as f64)).sum();
    let sum_b: f64 = count_b.values().map(|&c| comb2(c as f64)).sum();
    let total = comb2(n as f64);
    if total <= 0.0 {
        return 1.0;
    }
    let expected = sum_a * sum_b / total;
    let max_index = (sum_a + sum_b) / 2.0;
    let denom = max_index - expected;
    if denom.abs() <= f64::EPSILON {
        // Both partitions trivial (single cluster): agree if identical
        // shapes, else 0.
        let identical = count_a.len() == count_b.len()
            && contingency
                .values()
                .all(|&c| comb2(c as f64) == comb2(c as f64));
        return if identical { 1.0 } else { 0.0 };
    }
    ((sum_ij - expected) / denom).clamp(-1.0, 1.0)
}

fn entropy(counts: &BTreeMap<usize, usize>, n: f64) -> f64 {
    counts
        .values()
        .map(|&c| {
            let p = c as f64 / n;
            -p * p.ln()
        })
        .sum()
}

/// Normalized mutual information `2·I(U;V) / (H(U)+H(V))`
/// (geometric-mean-free arithmetic normalisation, §7.6).
pub fn normalized_mutual_info(a: &[usize], b: &[usize]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 1.0;
    }
    let nf = n as f64;
    let mut contingency: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut count_a: BTreeMap<usize, usize> = BTreeMap::new();
    let mut count_b: BTreeMap<usize, usize> = BTreeMap::new();
    for i in 0..n {
        *contingency.entry((a[i], b[i])).or_insert(0) += 1;
        *count_a.entry(a[i]).or_insert(0) += 1;
        *count_b.entry(b[i]).or_insert(0) += 1;
    }
    let ha = entropy(&count_a, nf);
    let hb = entropy(&count_b, nf);
    if ha <= 0.0 && hb <= 0.0 {
        return 1.0;
    }
    if ha <= 0.0 || hb <= 0.0 {
        return 0.0;
    }
    let mut mi = 0.0f64;
    for ((ai, bj), &nij) in &contingency {
        let nijf = nij as f64;
        let pmi = nijf / nf;
        mi += pmi * (nijf * nf / (count_a[ai] as f64 * count_b[bj] as f64)).ln();
    }
    (2.0 * mi / (ha + hb)).clamp(0.0, 1.0)
}

/// One sweep evaluation point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweepPoint {
    pub param: f64,
    pub modularity_q: f64,
    pub ari_vs_reference: f64,
    pub n_clusters: usize,
}

/// Run a parameter sweep: `run(param)` returns `(partition, Q)`;
/// ARI is computed against the reference partition.
pub fn sweep<F: Fn(f64) -> (Vec<usize>, f64)>(
    params: &[f64],
    reference: &[usize],
    run: F,
) -> Vec<SweepPoint> {
    params
        .iter()
        .map(|&param| {
            let (partition, q) = run(param);
            let n_clusters = partition
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .len();
            SweepPoint {
                param,
                modularity_q: q,
                ari_vs_reference: adjusted_rand_index(reference, &partition),
                n_clusters,
            }
        })
        .collect()
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn num(v: f64) -> String {
    if v.is_finite() {
        format!("{v:.2}")
    } else {
        "0.00".to_string()
    }
}

/// Stability line chart: modularity Q and ARI vs swept parameter.
pub fn sweep_svg(points: &[SweepPoint], param_label: &str, width: f64, height: f64) -> String {
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">",
        num(width),
        num(height),
        num(width),
        num(height)
    );
    out.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>",
        num(width),
        num(height)
    ));
    let (x0, y0, x1, y1) = (70.0, 30.0, width - 30.0, height - 50.0);
    out.push_str(&format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#F7F7F7\" stroke=\"#222222\"/>",
        num(x0),
        num(y0),
        num(x1 - x0),
        num(y1 - y0)
    ));
    if points.len() >= 2 {
        let pmin = points.iter().map(|p| p.param).fold(f64::INFINITY, f64::min);
        let pmax = points
            .iter()
            .map(|p| p.param)
            .fold(f64::NEG_INFINITY, f64::max);
        let pspan = if pmax > pmin { pmax - pmin } else { 1.0 };
        let px = |p: f64| x0 + (p - pmin) / pspan * (x1 - x0);
        let py = |v: f64| y1 - (v.clamp(-0.2, 1.05) + 0.2) / 1.25 * (y1 - y0);
        let line = |key: &dyn Fn(&SweepPoint) -> f64| -> String {
            points
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let cmd = if i == 0 { "M" } else { "L" };
                    format!("{}{} {}", cmd, num(px(p.param)), num(py(key(p))))
                })
                .collect::<Vec<_>>()
                .join("")
        };
        out.push_str(&format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"#2166AC\" stroke-width=\"2\"/>",
            line(&|p: &SweepPoint| p.modularity_q)
        ));
        out.push_str(&format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"#D6604D\" stroke-width=\"2\"/>",
            line(&|p: &SweepPoint| p.ari_vs_reference)
        ));
        for p in points {
            out.push_str(&format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"#2166AC\"/><circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"#D6604D\"/>",
                num(px(p.param)),
                num(py(p.modularity_q)),
                num(px(p.param)),
                num(py(p.ari_vs_reference))
            ));
        }
        out.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"12\" fill=\"#2166AC\">Modularity Q</text>",
            num(x0 + 10.0),
            num(y0 + 18.0)
        ));
        out.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"12\" fill=\"#D6604D\">ARI vs reference</text>",
            num(x0 + 10.0),
            num(y0 + 36.0)
        ));
        out.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"12\" fill=\"#222222\" text-anchor=\"middle\">{}</text>",
            num((x0 + x1) / 2.0),
            num(height - 12.0),
            esc(param_label)
        ));
    }
    out.push_str("</svg>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ari_identical_is_one() {
        let a = [0, 0, 1, 1, 2, 2];
        assert!((adjusted_rand_index(&a, &a) - 1.0).abs() < 1e-12);
        // Relabelled clusters are still identical partitions.
        let b = [7, 7, 3, 3, 9, 9];
        assert!((adjusted_rand_index(&a, &b) - 1.0).abs() < 1e-12);
        assert!((normalized_mutual_info(&a, &b) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn ari_known_value() {
        // Classic example: a=[0,0,0,1,1,1], b=[0,0,1,1,1,1]
        // contingency: (0,0)=2,(0,1)=1,(1,0)=0,(1,1)=3
        // sum_ij = C2+C3 = 1+3=4; sum_a = C3+C3=3+3=6; sum_b=C2+C4=1+6=7
        // total=C6,2=15; expected=6*7/15=2.8; max=(6+7)/2=6.5
        // ARI=(4-2.8)/(6.5-2.8)=1.2/3.7≈0.3243
        let a = [0, 0, 0, 1, 1, 1];
        let b = [0, 0, 1, 1, 1, 1];
        let ari = adjusted_rand_index(&a, &b);
        assert!((ari - 1.2 / 3.7).abs() < 1e-9, "ari={ari}");
        let nmi = normalized_mutual_info(&a, &b);
        assert!(nmi > 0.4 && nmi < 0.9, "nmi={nmi}");
    }

    #[test]
    fn nmi_identical_is_one_and_independent_is_zero() {
        let a: Vec<usize> = vec![0, 0, 1, 1, 2, 2];
        let identical = normalized_mutual_info(&a, &a);
        assert!(
            (identical - 1.0).abs() < 1e-9,
            "identical NMI = {identical}"
        );
        // Independent 4x4 partitions: uniform contingency, I = 0.
        let x: Vec<usize> = (0..16).map(|i| i / 4).collect();
        let y: Vec<usize> = (0..16).map(|i| i % 4).collect();
        let independent = normalized_mutual_info(&x, &y);
        assert!(independent.abs() < 1e-9, "independent NMI = {independent}");
        // Partial agreement stays inside [0, 1].
        let z: Vec<usize> = vec![0, 0, 1, 1, 2, 3];
        let partial = normalized_mutual_info(&a, &z);
        assert!((0.0..=1.0).contains(&partial), "partial NMI = {partial}");
    }

    #[test]
    fn ari_independent_partitions_near_zero() {
        // Orthogonal splits of a 4x4 grid: every contingency cell is 1, so
        // sum C(nij,2) = 0 while E = 24*24/120 = 4.8 and max = 24, giving
        // ARI = (0 - 4.8) / (24 - 4.8) = -0.25 exactly (chance-level). The
        // normalised mutual information is exactly 0.
        let a = [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3];
        let b = [0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3];
        let ari = adjusted_rand_index(&a, &b);
        assert!((ari + 0.25).abs() < 1e-9, "ari={ari}");
        let nmi = normalized_mutual_info(&a, &b);
        assert!(nmi < 1e-9, "nmi={nmi}");
    }

    #[test]
    fn sweep_and_chart() {
        let reference = [0, 0, 1, 1];
        let points = sweep(&[0.5, 1.0, 1.5], &reference, |p| {
            if p < 1.0 {
                (vec![0, 0, 0, 0], 0.2)
            } else {
                (vec![0, 0, 1, 1], 0.8)
            }
        });
        assert_eq!(points.len(), 3);
        assert!((points[1].ari_vs_reference - 1.0).abs() < 1e-12);
        assert!(points[0].ari_vs_reference < 0.5);
        let svg = sweep_svg(&points, "resolution", 600.0, 300.0);
        assert!(svg.contains("Modularity Q"));
        assert!(svg.contains("resolution"));
    }
}
