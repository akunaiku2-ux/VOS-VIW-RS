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
    let approx = matmul(&w, &h);
    let mut sq = 0.0;
    for i in 0..n {
        for j in 0..m {
            let d = v[i][j] - approx[i][j];
            sq += d * d;
        }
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
}
