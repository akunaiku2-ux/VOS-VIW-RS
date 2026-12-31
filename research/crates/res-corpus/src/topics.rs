//! T3-11 — Local topic modelling (pure Rust, deterministic for a given seed).
//!
//! * NMF: multiplicative updates minimising the Frobenius error of `V ≈ W H`
//!   on a TF-IDF document × term matrix. The objective never increases.
//! * LDA: collapsed Gibbs sampling with `alpha = 50 / K` and `beta = 0.01`.
//! * Coherence: UMass over the top words of each topic.
//!
//! Every stochastic step draws from [`SeededRng`] (RES-HC-08).

// Index-based loops mirror the matrix formulas in the specification.
#![allow(clippy::needless_range_loop)]

use std::collections::{BTreeMap, BTreeSet};

use res_model::{CancellationToken, ModelError, ModelResult, SeededRng};

/// Small English and Indonesian stop-word list.
pub const STOPWORDS: [&str; 40] = [
    "the", "and", "of", "in", "to", "a", "an", "for", "with", "on", "by", "is", "are", "was",
    "were", "be", "it", "as", "at", "or", "from", "that", "this", "these", "which", "we", "their",
    "dan", "yang", "di", "ke", "dari", "untuk", "dengan", "pada", "ini", "itu", "dalam", "adalah",
    "tidak",
];

/// Lowercase Unicode-aware tokens of length ≥ 2 without stop words.
pub fn tokenize(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 2)
        .map(|t| t.to_lowercase())
        .filter(|t| !STOPWORDS.contains(&t.as_str()))
        .collect()
}

/// Document × term count matrix with a sorted vocabulary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Corpus {
    /// Document identifiers in input order.
    pub doc_ids: Vec<String>,
    /// Publication year per document.
    pub years: Vec<Option<i32>>,
    /// Sorted vocabulary.
    pub vocab: Vec<String>,
    /// `counts[d][t]` occurrences of term `t` in document `d`.
    pub counts: Vec<Vec<u32>>,
}

/// Build a corpus from `(doc_id, year, text)` triples.
pub fn build_corpus(docs: &[(String, Option<i32>, String)]) -> ModelResult<Corpus> {
    if docs.is_empty() {
        return Err(ModelError::InvalidInput("corpus has no documents".into()));
    }
    let mut seen = BTreeSet::new();
    let tokens: Vec<Vec<String>> = docs
        .iter()
        .map(|(id, _, text)| {
            seen.insert(id.clone());
            tokenize(text)
        })
        .collect();
    if seen.len() != docs.len() {
        return Err(ModelError::InvalidInput("duplicate document id".into()));
    }
    let vocab_set: BTreeSet<String> = tokens.iter().flatten().cloned().collect();
    if vocab_set.is_empty() {
        return Err(ModelError::InvalidInput(
            "corpus vocabulary is empty".into(),
        ));
    }
    let vocab: Vec<String> = vocab_set.into_iter().collect();
    let index: BTreeMap<&str, usize> = vocab
        .iter()
        .enumerate()
        .map(|(i, t)| (t.as_str(), i))
        .collect();
    let counts = tokens
        .iter()
        .map(|toks| {
            let mut row = vec![0u32; vocab.len()];
            for t in toks {
                row[index[t.as_str()]] += 1;
            }
            row
        })
        .collect();
    Ok(Corpus {
        doc_ids: docs.iter().map(|d| d.0.clone()).collect(),
        years: docs.iter().map(|d| d.1).collect(),
        vocab,
        counts,
    })
}

/// TF-IDF weights: `tf × (ln((N+1)/(df+1)) + 1)`.
pub fn tfidf(corpus: &Corpus) -> Vec<Vec<f64>> {
    let n = corpus.counts.len() as f64;
    let mut df = vec![0usize; corpus.vocab.len()];
    for row in &corpus.counts {
        for (t, &c) in row.iter().enumerate() {
            if c > 0 {
                df[t] += 1;
            }
        }
    }
    let idf: Vec<f64> = df
        .iter()
        .map(|&d| ((n + 1.0) / (d as f64 + 1.0)).ln() + 1.0)
        .collect();
    corpus
        .counts
        .iter()
        .map(|row| {
            row.iter()
                .zip(idf.iter())
                .map(|(&c, &w)| c as f64 * w)
                .collect()
        })
        .collect()
}

/// Top words of one topic with their weights, sorted by weight (desc) then word.
#[derive(Clone, Debug, PartialEq)]
pub struct Topic {
    /// Words and weights.
    pub terms: Vec<(String, f64)>,
}

fn top_terms(weights: &[f64], vocab: &[String], n: usize) -> Vec<(String, f64)> {
    let mut pairs: Vec<(String, f64)> =
        vocab.iter().cloned().zip(weights.iter().copied()).collect();
    pairs.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    pairs.truncate(n);
    pairs
}

fn matmul(a: &[Vec<f64>], b: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let cols = b.first().map_or(0, Vec::len);
    a.iter()
        .map(|row| {
            (0..cols)
                .map(|j| {
                    row.iter()
                        .zip(b.iter())
                        .map(|(x, brow)| x * brow[j])
                        .sum::<f64>()
                })
                .collect()
        })
        .collect()
}

fn transpose(m: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let rows = m.len();
    let cols = m.first().map_or(0, Vec::len);
    (0..cols)
        .map(|j| (0..rows).map(|i| m[i][j]).collect())
        .collect()
}

/// NMF result.
#[derive(Clone, Debug, PartialEq)]
pub struct Nmf {
    /// Document × topic weights.
    pub w: Vec<Vec<f64>>,
    /// Topic × term weights.
    pub h: Vec<Vec<f64>>,
    /// Frobenius norm of `V − W H`.
    pub error: f64,
}

/// Non-negative matrix factorisation with multiplicative updates.
pub fn nmf(
    v: &[Vec<f64>],
    k: usize,
    iterations: usize,
    seed: u64,
    cancel: &CancellationToken,
) -> ModelResult<Nmf> {
    nmf_observed(v, k, iterations, seed, cancel, &mut |_| {})
}

/// NMF with a progress callback (`0.0..=1.0`, one call per iteration).
/// Cancellation is checked before every iteration (RES-HC-10).
pub fn nmf_observed(
    v: &[Vec<f64>],
    k: usize,
    iterations: usize,
    seed: u64,
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> ModelResult<Nmf> {
    let n = v.len();
    let m = v.first().map_or(0, Vec::len);
    if k == 0 || k > n.min(m) {
        return Err(ModelError::InvalidInput(
            "k must be between 1 and min(documents, terms)".into(),
        ));
    }
    if v.iter()
        .any(|row| row.len() != m || row.iter().any(|x| !x.is_finite() || *x < 0.0))
    {
        return Err(ModelError::InvalidInput(
            "matrix must be rectangular, finite and non-negative".into(),
        ));
    }
    const EPS: f64 = 1e-12;
    let mut rng = SeededRng::new(seed);
    let mut w: Vec<Vec<f64>> = (0..n)
        .map(|_| (0..k).map(|_| 0.1 + rng.next_unit_f64()).collect())
        .collect();
    let mut h: Vec<Vec<f64>> = (0..k)
        .map(|_| (0..m).map(|_| 0.1 + rng.next_unit_f64()).collect())
        .collect();
    for it in 0..iterations {
        cancel.checkpoint()?;
        // H ← H ⊙ (WᵀV) ⊘ (WᵀW H)
        let wt = transpose(&w);
        let wtv = matmul(&wt, v);
        let wtwh = matmul(&matmul(&wt, &w), &h);
        for t in 0..k {
            for j in 0..m {
                h[t][j] *= wtv[t][j] / (wtwh[t][j] + EPS);
            }
        }
        // W ← W ⊙ (V Hᵀ) ⊘ (W H Hᵀ)
        let ht = transpose(&h);
        let vht = matmul(v, &ht);
        let whht = matmul(&w, &matmul(&h, &ht));
        for i in 0..n {
            for t in 0..k {
                w[i][t] *= vht[i][t] / (whht[i][t] + EPS);
            }
        }
        progress(res_model::clamp_progress(
            (it + 1) as f64 / iterations as f64,
        ));
    }
    if !w.iter().flatten().all(|x| x.is_finite()) || !h.iter().flatten().all(|x| x.is_finite()) {
        return Err(ModelError::InvalidInput(
            "nmf diverged to non-finite factors for this matrix".into(),
        ));
    }
    let approx = matmul(&w, &h);
    let mut sq = 0.0;
    for i in 0..n {
        for j in 0..m {
            let d = v[i][j] - approx[i][j];
            sq += d * d;
        }
    }
    if !sq.is_finite() {
        return Err(ModelError::InvalidInput(
            "nmf reconstruction error overflowed for this matrix".into(),
        ));
    }
    Ok(Nmf {
        w,
        h,
        error: sq.sqrt(),
    })
}

/// Top `n` terms per NMF topic.
pub fn nmf_topics(model: &Nmf, vocab: &[String], n: usize) -> Vec<Topic> {
    model
        .h
        .iter()
        .map(|row| Topic {
            terms: top_terms(row, vocab, n),
        })
        .collect()
}

/// LDA result from collapsed Gibbs sampling.
#[derive(Clone, Debug, PartialEq)]
pub struct Lda {
    /// Document × topic proportions (rows sum to 1).
    pub theta: Vec<Vec<f64>>,
    /// Topic × term probabilities.
    pub phi: Vec<Vec<f64>>,
}

/// Collapsed Gibbs sampler for LDA (`alpha = 50/K`, `beta = 0.01`).
pub fn lda(
    corpus: &Corpus,
    k: usize,
    iterations: usize,
    seed: u64,
    cancel: &CancellationToken,
) -> ModelResult<Lda> {
    lda_observed(corpus, k, iterations, seed, cancel, &mut |_| {})
}

/// LDA Gibbs sampler with a progress callback (`0.0..=1.0`, one call per sweep).
pub fn lda_observed(
    corpus: &Corpus,
    k: usize,
    iterations: usize,
    seed: u64,
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> ModelResult<Lda> {
    let docs_n = corpus.counts.len();
    let v = corpus.vocab.len();
    if k == 0 || docs_n == 0 || v == 0 {
        return Err(ModelError::InvalidInput(
            "lda needs k >= 1 and a non-empty corpus".into(),
        ));
    }
    let alpha = 50.0 / k as f64;
    let beta = 0.01;
    let mut rng = SeededRng::new(seed);
    // Expand counts into token streams.
    let docs: Vec<Vec<usize>> = corpus
        .counts
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .flat_map(|(t, &c)| std::iter::repeat_n(t, c as usize))
                .collect()
        })
        .collect();
    let mut z: Vec<Vec<usize>> = docs
        .iter()
        .map(|d| {
            d.iter()
                .map(|_| (rng.next_u64() % k as u64) as usize)
                .collect()
        })
        .collect();
    let mut ndk = vec![vec![0f64; k]; docs_n];
    let mut nkw = vec![vec![0f64; v]; k];
    let mut nk = vec![0f64; k];
    for (d, doc) in docs.iter().enumerate() {
        for (n, &w) in doc.iter().enumerate() {
            let t = z[d][n];
            ndk[d][t] += 1.0;
            nkw[t][w] += 1.0;
            nk[t] += 1.0;
        }
    }
    let v_beta = v as f64 * beta;
    let mut p = vec![0f64; k];
    for it in 0..iterations {
        cancel.checkpoint()?;
        for (d, doc) in docs.iter().enumerate() {
            for (n, &w) in doc.iter().enumerate() {
                let old = z[d][n];
                ndk[d][old] -= 1.0;
                nkw[old][w] -= 1.0;
                nk[old] -= 1.0;
                let mut total = 0.0;
                for t in 0..k {
                    total += (ndk[d][t] + alpha) * (nkw[t][w] + beta) / (nk[t] + v_beta);
                    p[t] = total;
                }
                let u = rng.next_unit_f64() * total;
                let new = p.iter().position(|&c| c > u).unwrap_or(k - 1);
                z[d][n] = new;
                ndk[d][new] += 1.0;
                nkw[new][w] += 1.0;
                nk[new] += 1.0;
            }
        }
        progress(res_model::clamp_progress(
            (it + 1) as f64 / iterations as f64,
        ));
    }
    let theta = (0..docs_n)
        .map(|d| {
            let nd: f64 = ndk[d].iter().sum();
            (0..k)
                .map(|t| (ndk[d][t] + alpha) / (nd + k as f64 * alpha))
                .collect()
        })
        .collect();
    let phi = (0..k)
        .map(|t| {
            (0..v)
                .map(|w| (nkw[t][w] + beta) / (nk[t] + v_beta))
                .collect()
        })
        .collect();
    Ok(Lda { theta, phi })
}

/// Top `n` terms per LDA topic.
pub fn lda_topics(model: &Lda, vocab: &[String], n: usize) -> Vec<Topic> {
    model
        .phi
        .iter()
        .map(|row| Topic {
            terms: top_terms(row, vocab, n),
        })
        .collect()
}

/// UMass topic coherence over the given words (unknown words are skipped).
/// Values closer to zero indicate more coherent topics.
pub fn umass_coherence(corpus: &Corpus, words: &[String]) -> f64 {
    let index: BTreeMap<&str, usize> = corpus
        .vocab
        .iter()
        .enumerate()
        .map(|(i, t)| (t.as_str(), i))
        .collect();
    let ids: Vec<usize> = words
        .iter()
        .filter_map(|w| index.get(w.as_str()).copied())
        .collect();
    let doc_sets: Vec<BTreeSet<usize>> = corpus
        .counts
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .filter(|(_, c)| **c > 0)
                .map(|(t, _)| t)
                .collect()
        })
        .collect();
    let df = |t: usize| doc_sets.iter().filter(|s| s.contains(&t)).count() as f64;
    let mut score = 0.0;
    for m in 1..ids.len() {
        for l in 0..m {
            let co = doc_sets
                .iter()
                .filter(|s| s.contains(&ids[m]) && s.contains(&ids[l]))
                .count() as f64;
            let dl = df(ids[l]);
            if dl > 0.0 {
                score += ((co + 1.0) / dl).ln();
            }
        }
    }
    score
}

/// Mean topic proportion per publication year (documents without a year are ignored).
pub fn proportions_by_year(years: &[Option<i32>], theta: &[Vec<f64>]) -> BTreeMap<i32, Vec<f64>> {
    let mut sums: BTreeMap<i32, (usize, Vec<f64>)> = BTreeMap::new();
    for (year, row) in years.iter().zip(theta.iter()) {
        if let Some(y) = year {
            let entry = sums.entry(*y).or_insert_with(|| (0, vec![0.0; row.len()]));
            entry.0 += 1;
            for (acc, x) in entry.1.iter_mut().zip(row.iter()) {
                *acc += x;
            }
        }
    }
    sums.into_iter()
        .map(|(y, (count, acc))| (y, acc.iter().map(|x| x / count as f64).collect()))
        .collect()
}

/// Okabe–Ito palette for the stacked-area topic trends (T3-11).
const TREND_COLOURS: [&str; 8] = [
    "#0072B2", "#D55E00", "#009E73", "#CC79A7", "#E69F00", "#56B4E9", "#F0E442", "#000000",
];

pub(crate) fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

/// Stacked-area SVG of mean topic proportions per year (T3-11).
///
/// `by_year` maps publication year to the mean `theta` row of that year
/// (see [`proportions_by_year`]). Each year row is normalised to sum to 1
/// for display; a row that is empty, has a different length than the others,
/// contains negative or non-finite values, or sums to zero is an error.
/// `labels` gives one legend label per topic (empty means `Topic 1..K`).
/// Output is deterministic and self-contained (no scripts, no external
/// references), matching the other renderers in this workspace.
pub fn stacked_area_svg(
    by_year: &BTreeMap<i32, Vec<f64>>,
    labels: &[String],
    title: &str,
) -> ModelResult<String> {
    if by_year.is_empty() {
        return Err(ModelError::InvalidInput(
            "stacked area needs at least one year".into(),
        ));
    }
    let topics = by_year.values().next().map_or(0, Vec::len);
    if topics == 0 {
        return Err(ModelError::InvalidInput(
            "topic rows must not be empty".into(),
        ));
    }
    if !labels.is_empty() && labels.len() != topics {
        return Err(ModelError::InvalidInput(
            "topic labels must match the number of topics".into(),
        ));
    }
    let years: Vec<i32> = by_year.keys().copied().collect();
    let mut rows: Vec<Vec<f64>> = Vec::with_capacity(years.len());
    for year in &years {
        let row = &by_year[year];
        if row.len() != topics {
            return Err(ModelError::InvalidInput(
                "all years must have the same number of topics".into(),
            ));
        }
        if row.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(ModelError::InvalidInput(
                "topic proportions must be finite and >= 0".into(),
            ));
        }
        let sum: f64 = row.iter().sum();
        if sum <= 0.0 {
            return Err(ModelError::InvalidInput(
                "a year with zero total topic proportion cannot be drawn".into(),
            ));
        }
        rows.push(row.iter().map(|v| v / sum).collect());
    }
    let label_of = |k: usize| -> String {
        if labels.is_empty() {
            format!("Topic {}", k + 1)
        } else {
            labels[k].clone()
        }
    };

    const W: f64 = 1000.0;
    const H: f64 = 560.0;
    const X0: f64 = 70.0;
    const X1: f64 = 740.0;
    const Y0: f64 = 64.0;
    const Y1: f64 = 480.0;
    let x_at = |i: usize| -> f64 {
        if years.len() == 1 {
            (X0 + X1) / 2.0
        } else {
            X0 + (X1 - X0) * (i as f64) / ((years.len() - 1) as f64)
        }
    };
    let y_at = |cum: f64| Y1 - cum * (Y1 - Y0);

    let mut out = String::new();
    out.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{W:.2}\" height=\"{H:.2}\" viewBox=\"0 0 {W:.2} {H:.2}\">\n"
    ));
    out.push_str(&format!(
        "  <rect x=\"0.00\" y=\"0.00\" width=\"{W:.2}\" height=\"{H:.2}\" fill=\"#ffffff\"/>\n"
    ));
    out.push_str(&format!(
        "  <text x=\"20.00\" y=\"36.00\" font-family=\"sans-serif\" font-size=\"18\">{}</text>\n",
        xml_escape(title)
    ));
    for pct in [0.0, 25.0, 50.0, 75.0, 100.0] {
        let y = y_at(pct / 100.0);
        out.push_str(&format!(
            "  <line x1=\"{X0:.2}\" y1=\"{y:.2}\" x2=\"{X1:.2}\" y2=\"{y:.2}\" stroke=\"#cccccc\" stroke-width=\"0.6\"/>\n"
        ));
        out.push_str(&format!(
            "  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"sans-serif\" font-size=\"11\" text-anchor=\"end\">{pct:.0}%</text>\n",
            X0 - 8.0,
            y + 4.0
        ));
    }
    out.push_str(&format!(
        "  <line x1=\"{X0:.2}\" y1=\"{Y0:.2}\" x2=\"{X0:.2}\" y2=\"{Y1:.2}\" stroke=\"#333333\" stroke-width=\"1.2\"/>\n"
    ));
    out.push_str(&format!(
        "  <line x1=\"{X0:.2}\" y1=\"{Y1:.2}\" x2=\"{X1:.2}\" y2=\"{Y1:.2}\" stroke=\"#333333\" stroke-width=\"1.2\"/>\n"
    ));

    // Stacked bands, bottom topic first.
    for k in 0..topics {
        let mut lower: Vec<f64> = Vec::with_capacity(rows.len());
        let mut upper: Vec<f64> = Vec::with_capacity(rows.len());
        for row in &rows {
            let lo: f64 = row[..k].iter().sum();
            lower.push(lo);
            upper.push(lo + row[k]);
        }
        let mut d = String::new();
        for (i, &up) in upper.iter().enumerate() {
            d.push_str(&format!(
                "{} {:.2} {:.2} ",
                if i == 0 { "M" } else { "L" },
                x_at(i),
                y_at(up)
            ));
        }
        for (i, &lo) in lower.iter().enumerate().rev() {
            d.push_str(&format!("L {:.2} {:.2} ", x_at(i), y_at(lo)));
        }
        d.push('Z');
        out.push_str(&format!(
            "  <path d=\"{d}\" fill=\"{}\" fill-opacity=\"0.85\"><title>{}</title></path>\n",
            TREND_COLOURS[k % TREND_COLOURS.len()],
            xml_escape(&label_of(k))
        ));
    }

    // Year labels: first, last, and a spread of at most eight positions.
    let step = (years.len() / 8).max(1);
    for (i, year) in years.iter().enumerate() {
        if i % step == 0 || i + 1 == years.len() {
            out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"sans-serif\" font-size=\"11\" text-anchor=\"middle\">{year}</text>\n",
                x_at(i),
                Y1 + 20.0
            ));
        }
    }

    // Legend, wrapped in columns of at most 22 entries.
    out.push_str(&format!(
        "  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"sans-serif\" font-size=\"13\">Topics</text>\n",
        X1 + 24.0,
        Y0 + 4.0
    ));
    for k in 0..topics {
        let col = k / 22;
        let row_in_col = k % 22;
        let lx = X1 + 24.0 + (col as f64) * 150.0;
        let ly = Y0 + 16.0 + (row_in_col as f64) * 20.0;
        if lx + 140.0 > W {
            break;
        }
        out.push_str(&format!(
            "  <rect x=\"{lx:.2}\" y=\"{ly:.2}\" width=\"14.00\" height=\"14.00\" fill=\"{}\"/>\n",
            TREND_COLOURS[k % TREND_COLOURS.len()]
        ));
        out.push_str(&format!(
            "  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"sans-serif\" font-size=\"12\">{}</text>\n",
            lx + 20.0,
            ly + 12.0,
            xml_escape(&label_of(k))
        ));
    }
    out.push_str("</svg>\n");
    Ok(out)
}

/// Convenience wrapper: mean proportions per year from a document-topic
/// matrix, drawn as the T3-11 stacked-area SVG.
pub fn topic_trends_svg(
    years: &[Option<i32>],
    theta: &[Vec<f64>],
    labels: &[String],
    title: &str,
) -> ModelResult<String> {
    let by_year = proportions_by_year(years, theta);
    stacked_area_svg(&by_year, labels, title)
}

/// Normalise each row to sum to 1 (rows of zeros stay zero).
pub fn normalise_rows(m: &[Vec<f64>]) -> Vec<Vec<f64>> {
    m.iter()
        .map(|row| {
            let s: f64 = row.iter().sum();
            if s > 0.0 {
                row.iter().map(|x| x / s).collect()
            } else {
                row.clone()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docs() -> Vec<(String, Option<i32>, String)> {
        let mut out = Vec::new();
        for i in 0..6 {
            out.push((
                format!("a{i}"),
                Some(2020 + (i % 3)),
                "neural network training deep learning model neural".to_string(),
            ));
            out.push((
                format!("b{i}"),
                Some(2021 + (i % 2)),
                "soil water crop irrigation harvest soil".to_string(),
            ));
        }
        out
    }

    #[test]
    fn tokenizer_keeps_unicode_and_drops_stopwords() {
        let toks = tokenize("Analisis data dan model الشبكة العصبية, a x");
        assert!(toks.contains(&"analisis".to_string()));
        assert!(toks.contains(&"الشبكة".to_string()));
        assert!(!toks.contains(&"dan".to_string()));
        assert!(!toks.contains(&"a".to_string()));
    }

    #[test]
    fn corpus_rejects_duplicates_and_empty_vocab() {
        let dup = [
            ("x".to_string(), None, "alpha beta".to_string()),
            ("x".to_string(), None, "gamma delta".to_string()),
        ];
        assert!(build_corpus(&dup).is_err());
        let empty = [("y".to_string(), None, "a the".to_string())];
        assert!(build_corpus(&empty).is_err());
    }

    #[test]
    fn single_document_corpus_is_accepted() -> ModelResult<()> {
        // §36.1 "satu dokumen": a one-document corpus is valid input.
        let one = [(
            "only".to_string(),
            Some(2024),
            "neural network training".to_string(),
        )];
        let corpus = build_corpus(&one)?;
        assert_eq!(corpus.doc_ids.len(), 1);
        assert!(!corpus.vocab.is_empty());
        let x = tfidf(&corpus);
        assert_eq!(x.len(), 1);
        assert!(x[0].iter().all(|v| v.is_finite()));
        Ok(())
    }

    #[test]
    fn nmf_separates_blocks_and_never_increases_error() -> ModelResult<()> {
        let corpus = build_corpus(&docs())?;
        let x = tfidf(&corpus);
        let token = CancellationToken::new();
        let short = nmf(&x, 2, 5, 7, &token)?;
        let long = nmf(&x, 2, 300, 7, &token)?;
        assert!(long.error <= short.error + 1e-9);
        let again = nmf(&x, 2, 300, 7, &token)?;
        assert_eq!(long, again, "same seed must give identical output");
        let topics = nmf_topics(&long, &corpus.vocab, 3);
        let neural_block = ["neural", "network", "training", "deep", "learning", "model"];
        let top0 = topics[0].terms[0].0.as_str();
        let top1 = topics[1].terms[0].0.as_str();
        assert_ne!(
            neural_block.contains(&top0),
            neural_block.contains(&top1),
            "top terms should come from different word blocks"
        );
        Ok(())
    }

    #[test]
    fn nmf_rejects_divergence_on_extreme_matrices() {
        // Bagian 28 putaran kedua (audit): entries near f64::MAX make the
        // multiplicative updates overflow to inf/NaN; that must error,
        // never return non-finite factors as a successful model.
        let token = CancellationToken::new();
        let huge = [vec![1e308, 1e308], vec![1e308, 1e308]];
        assert!(nmf(&huge, 1, 10, 7, &token).is_err());
    }

    #[test]
    fn nmf_validates_rank_and_matrix() {
        let token = CancellationToken::new();
        assert!(nmf(&[vec![1.0, 2.0]], 0, 1, 1, &token).is_err());
        assert!(nmf(&[vec![1.0, -2.0]], 1, 1, 1, &token).is_err());
        assert!(nmf(&[vec![1.0], vec![1.0, 2.0]], 1, 1, 1, &token).is_err());
    }

    #[test]
    fn lda_is_deterministic_and_rows_are_distributions() -> ModelResult<()> {
        let corpus = build_corpus(&docs())?;
        let token = CancellationToken::new();
        let a = lda(&corpus, 2, 50, 99, &token)?;
        let b = lda(&corpus, 2, 50, 99, &token)?;
        assert_eq!(a, b);
        for row in &a.theta {
            let s: f64 = row.iter().sum();
            assert!((s - 1.0).abs() < 1e-9);
        }
        for row in &a.phi {
            let s: f64 = row.iter().sum();
            assert!((s - 1.0).abs() < 1e-9);
        }
        let topics = lda_topics(&a, &corpus.vocab, 4);
        assert_eq!(topics.len(), 2);
        assert!(
            umass_coherence(
                &corpus,
                &topics[0]
                    .terms
                    .iter()
                    .map(|t| t.0.clone())
                    .collect::<Vec<_>>()
            )
            .is_finite()
        );
        Ok(())
    }

    #[test]
    fn cancellation_stops_sampling() -> ModelResult<()> {
        let corpus = build_corpus(&docs())?;
        let token = CancellationToken::new();
        token.cancel();
        assert_eq!(lda(&corpus, 2, 10, 1, &token), Err(ModelError::Cancelled));
        assert_eq!(
            nmf(&tfidf(&corpus), 2, 10, 1, &token),
            Err(ModelError::Cancelled)
        );
        Ok(())
    }

    #[test]
    fn yearly_proportions_average_documents() {
        let years = [Some(2020), Some(2020), Some(2021), None];
        let theta = [
            vec![1.0, 0.0],
            vec![0.0, 1.0],
            vec![1.0, 0.0],
            vec![0.5, 0.5],
        ];
        let by_year = proportions_by_year(&years, &theta);
        assert_eq!(by_year.get(&2020), Some(&vec![0.5, 0.5]));
        assert_eq!(by_year.get(&2021), Some(&vec![1.0, 0.0]));
        assert_eq!(by_year.len(), 2);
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
    fn stacked_area_svg_matches_golden() -> ModelResult<()> {
        let by_year: BTreeMap<i32, Vec<f64>> = [
            (2020, vec![0.25, 0.75]),
            (2021, vec![0.5, 0.5]),
            (2022, vec![1.0, 0.0]),
        ]
        .into_iter()
        .collect();
        let labels = ["Alpha".to_string(), "Beta <script>".to_string()];
        let svg = stacked_area_svg(&by_year, &labels, "Topics per year")?;
        assert_golden("stacked_area.svg", &svg);
        Ok(())
    }

    #[test]
    fn stacked_area_draws_one_band_per_topic_deterministically() -> ModelResult<()> {
        let by_year: BTreeMap<i32, Vec<f64>> = [
            (2020, vec![0.25, 0.75]),
            (2021, vec![0.5, 0.5]),
            (2022, vec![1.0, 0.0]),
        ]
        .into_iter()
        .collect();
        let labels = ["Alpha".to_string(), "Beta <script>".to_string()];
        let svg1 = stacked_area_svg(&by_year, &labels, "Topics per year")?;
        let svg2 = stacked_area_svg(&by_year, &labels, "Topics per year")?;
        assert_eq!(svg1, svg2);
        assert_eq!(svg1.matches("<path ").count(), 2);
        assert!(svg1.contains(">Alpha<"));
        assert!(svg1.contains("Beta &lt;script&gt;"));
        assert!(!svg1.contains("<script>"));
        assert!(svg1.contains("100%"));
        assert!(svg1.contains("2020") && svg1.contains("2022"));
        // Unnormalised rows are normalised for display (sum 2 -> same stack).
        let doubled: BTreeMap<i32, Vec<f64>> = by_year
            .iter()
            .map(|(y, row)| (*y, row.iter().map(|v| v * 2.0).collect()))
            .collect();
        assert_eq!(
            stacked_area_svg(&doubled, &labels, "Topics per year")?,
            svg1
        );
        Ok(())
    }

    #[test]
    fn stacked_area_rejects_bad_rows() {
        let one = |v: Vec<f64>| BTreeMap::from([(2020_i32, v)]);
        assert!(stacked_area_svg(&BTreeMap::new(), &[], "t").is_err());
        assert!(stacked_area_svg(&one(vec![]), &[], "t").is_err());
        assert!(stacked_area_svg(&one(vec![-0.5, 1.5]), &[], "t").is_err());
        assert!(stacked_area_svg(&one(vec![f64::NAN, 1.0]), &[], "t").is_err());
        assert!(stacked_area_svg(&one(vec![0.0, 0.0]), &[], "t").is_err());
        let ragged: BTreeMap<i32, Vec<f64>> =
            BTreeMap::from([(2020, vec![1.0]), (2021, vec![0.5, 0.5])]);
        assert!(stacked_area_svg(&ragged, &[], "t").is_err());
        assert!(stacked_area_svg(&one(vec![1.0]), &["a".into(), "b".into()], "t").is_err());
    }

    #[test]
    fn topic_trends_svg_composes_proportions_and_stack() -> ModelResult<()> {
        let years = [Some(2020), Some(2020), Some(2021)];
        let theta = [vec![1.0, 0.0], vec![0.0, 1.0], vec![0.25, 0.75]];
        let svg = topic_trends_svg(&years, &theta, &[], "Trend")?;
        assert_eq!(svg.matches("<path ").count(), 2);
        assert!(svg.contains("Topic 1"));
        assert!(svg.contains("Topic 2"));
        assert!(topic_trends_svg(&[], &[], &[], "t").is_err());
        Ok(())
    }
}

#[cfg(test)]
mod property_tests {
    //! §31.3/§31.4 deterministic property and metamorphic tests for the
    //! topic models: probability rows sum to one, runs are seed-deterministic,
    //! and scaling one document's counts cannot change its cosines.
    use super::*;
    use res_model::CancellationToken;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        fn below(&mut self, n: u64) -> u64 {
            if n == 0 { 0 } else { self.next() % n }
        }
    }

    fn synthetic_corpus() -> ModelResult<Corpus> {
        const VOCAB: [&str; 12] = [
            "alpha", "beta", "gamma", "delta", "omega", "sigma", "theta", "lambda", "mu", "nu",
            "xi", "rho",
        ];
        let mut rng = Rng(0x5EED_0011);
        let docs: Vec<(String, Option<i32>, String)> = (0..12)
            .map(|d| {
                let text: Vec<&str> = (0..18)
                    .map(|_| VOCAB[rng.below(VOCAB.len() as u64) as usize])
                    .collect();
                (format!("doc{d}"), Some(2018 + (d % 4)), text.join(" "))
            })
            .collect();
        build_corpus(&docs)
    }

    fn cosine(a: &[f64], b: &[f64]) -> f64 {
        let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        let na: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
        let nb: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();
        if na == 0.0 || nb == 0.0 {
            0.0
        } else {
            dot / (na * nb)
        }
    }

    #[test]
    fn lda_probabilities_sum_to_one_and_run_is_deterministic() -> ModelResult<()> {
        let corpus = synthetic_corpus()?;
        let token = CancellationToken::new();
        let first = lda(&corpus, 3, 25, 42, &token)?;
        for row in &first.theta {
            let sum: f64 = row.iter().sum();
            assert!((sum - 1.0).abs() < 1e-6, "theta row sum {sum}");
        }
        for row in &first.phi {
            let sum: f64 = row.iter().sum();
            assert!((sum - 1.0).abs() < 1e-6, "phi row sum {sum}");
        }
        let second = lda(&corpus, 3, 25, 42, &token)?;
        assert_eq!(
            first.theta, second.theta,
            "same seed, same theta (§31.3 determinism)"
        );
        let years: Vec<Option<i32>> = (0..12).map(|d| Some(2018 + (d % 4))).collect();
        for (_, row) in proportions_by_year(&years, &first.theta) {
            let sum: f64 = row.iter().sum();
            assert!((sum - 1.0).abs() < 1e-6, "yearly proportions sum {sum}");
        }
        Ok(())
    }

    #[test]
    fn nmf_error_is_finite_nonnegative_and_deterministic() -> ModelResult<()> {
        let corpus = synthetic_corpus()?;
        let matrix = tfidf(&corpus);
        let token = CancellationToken::new();
        let first = nmf(&matrix, 3, 40, 7, &token)?;
        assert!(
            first.error.is_finite() && first.error >= 0.0,
            "error {}",
            first.error
        );
        assert!(
            first
                .w
                .iter()
                .flatten()
                .chain(first.h.iter().flatten())
                .all(|x| x.is_finite() && *x >= 0.0),
            "factors stay non-negative and finite"
        );
        let second = nmf(&matrix, 3, 40, 7, &token)?;
        assert_eq!(first, second, "same seed, same factors");
        Ok(())
    }

    #[test]
    fn tfidf_cosine_is_invariant_to_document_scaling() -> ModelResult<()> {
        // §31.4: tripling every count of one document scales its tf-idf row
        // uniformly (df unchanged), so normalised cosines cannot change.
        let base: Vec<(String, Option<i32>, String)> = vec![
            ("a".into(), Some(2020), "alpha beta gamma alpha beta".into()),
            ("b".into(), Some(2021), "alpha beta delta gamma".into()),
            ("c".into(), Some(2022), "omega sigma theta lambda".into()),
        ];
        let mut scaled = base.clone();
        scaled[0].2 =
            "alpha beta gamma alpha beta alpha beta gamma alpha beta alpha beta gamma alpha beta"
                .into();
        let before = tfidf(&build_corpus(&base)?);
        let after = tfidf(&build_corpus(&scaled)?);
        let cos_before = cosine(&before[0], &before[1]);
        let cos_after = cosine(&after[0], &after[1]);
        assert!(
            (cos_before - cos_after).abs() < 1e-9,
            "cos {cos_before} vs {cos_after}"
        );
        assert!((-1.0 - 1e-9..=1.0 + 1e-9).contains(&cos_before));
        Ok(())
    }
}
