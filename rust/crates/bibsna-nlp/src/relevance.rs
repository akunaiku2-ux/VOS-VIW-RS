//! Term extraction and relevance scoring (master §11.4–11.5).
//!
//! Relevance (main method): for term *i*, compare the distribution of terms
//! co-occurring with *i* against the global co-occurrence distribution via
//! KL divergence, weighted by document frequency — inspired by the
//! VOSviewer relevance approach. For corpora below
//! `min_docs_for_kl` documents (default 20) a TF-IDF fallback is used
//! instead. Selection default keeps the top 60% (configurable). Tie-breaking
//! is always alphabetical by term.

use crate::error::{NlpError, Result};
use crate::stopwords::StopwordSet;
use crate::tokenize::tokenize_with;
use bibsna_model::{CancellationToken, ResourceLimits};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How term frequencies are counted.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TermCounting {
    /// Count every occurrence.
    #[default]
    Full,
    /// Count a term at most once per document.
    Binary,
}

/// Extraction parameters.
#[derive(Debug, Clone)]
pub struct TermExtractionConfig {
    pub max_ngram: usize,
    pub min_frequency: usize,
    pub counting: TermCounting,
    pub stopwords: StopwordSet,
    pub top_fraction: f64,
    pub min_docs_for_kl: usize,
    pub limits: ResourceLimits,
}

impl Default for TermExtractionConfig {
    fn default() -> Self {
        Self {
            max_ngram: 2,
            min_frequency: 1,
            counting: TermCounting::Full,
            stopwords: StopwordSet::english(),
            top_fraction: 0.6,
            min_docs_for_kl: 20,
            limits: ResourceLimits::default(),
        }
    }
}

/// Frequency of one extracted term.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TermFrequency {
    pub term: String,
    /// Occurrence count (Full) or document count (Binary).
    pub frequency: usize,
    /// Number of documents containing the term.
    pub document_frequency: usize,
    /// N-gram order (1 unigram, 2 bigram, ...).
    pub order: usize,
}

/// Which relevance method produced a score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelevanceMethod {
    KlDivergence,
    TfIdfFallback,
}

/// One term's relevance score.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TermRelevance {
    pub term: String,
    pub score: f64,
    pub method: RelevanceMethod,
}

fn doc_term_sequences(
    documents: &[String],
    config: &TermExtractionConfig,
    token: &CancellationToken,
) -> Result<Vec<Vec<String>>> {
    let max_ngram = config.max_ngram.clamp(1, 4);
    let mut sequences = Vec::with_capacity(documents.len());
    for (idx, doc) in documents.iter().enumerate() {
        if idx % 256 == 0 {
            token.check()?;
        }
        if doc.chars().count() > config.limits.max_field_chars {
            return Err(NlpError::InvalidInput(format!(
                "document {idx} exceeds field length limit"
            )));
        }
        let raw_tokens = tokenize_with(doc, &Default::default());
        // Unigram stream keeps hyphen-joined forms; n-gram sequence uses
        // the parts only (filters joined tokens) to avoid duplicates.
        let mut unigrams: Vec<String> = Vec::new();
        let mut sequence: Vec<String> = Vec::new();
        for t in raw_tokens {
            if config.stopwords.contains(&t) {
                continue;
            }
            if t.contains('-') {
                unigrams.push(t);
                continue;
            }
            unigrams.push(t.clone());
            sequence.push(t);
        }
        let mut terms: Vec<String> = Vec::new();
        terms.extend(unigrams.iter().cloned());
        if max_ngram >= 2 {
            for n in 2..=max_ngram {
                if sequence.len() >= n {
                    for window in sequence.windows(n) {
                        terms.push(window.join(" "));
                    }
                }
            }
        }
        sequences.push(terms);
    }
    Ok(sequences)
}

/// Extract term frequencies from a corpus of document texts.
pub fn extract_terms(
    documents: &[String],
    config: &TermExtractionConfig,
    token: &CancellationToken,
) -> Result<Vec<TermFrequency>> {
    let sequences = doc_term_sequences(documents, config, token)?;
    let mut freq: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    for terms in &sequences {
        let mut per_doc: BTreeMap<&str, usize> = BTreeMap::new();
        for t in terms {
            *per_doc.entry(t.as_str()).or_default() += 1;
        }
        for (term, count) in per_doc {
            let order = term.split(' ').count();
            let entry = freq.entry(term.to_string()).or_insert((0, 0, order));
            entry.0 += count;
            entry.1 += 1;
        }
    }
    let mut out: Vec<TermFrequency> = freq
        .into_iter()
        .filter(|(_, (f, _, _))| *f >= config.min_frequency)
        .map(|(term, (f, df, order))| TermFrequency {
            frequency: if config.counting == TermCounting::Binary {
                df
            } else {
                f
            },
            term,
            document_frequency: df,
            order,
        })
        .collect();
    out.sort_by(|a, b| {
        b.frequency
            .cmp(&a.frequency)
            .then_with(|| a.term.cmp(&b.term))
    });
    Ok(out)
}

/// Compute relevance scores for extracted terms over the same corpus.
pub fn relevance_scores(
    documents: &[String],
    terms: &[TermFrequency],
    config: &TermExtractionConfig,
    token: &CancellationToken,
) -> Result<Vec<TermRelevance>> {
    token.check()?;
    let n_docs = documents.len();
    if n_docs < config.min_docs_for_kl {
        // TF-IDF fallback for tiny corpora.
        let n = n_docs.max(1) as f64;
        let mut scores = Vec::with_capacity(terms.len());
        for (index, t) in terms.iter().enumerate() {
            if index % 256 == 0 {
                token.check()?;
            }
            let df = t.document_frequency.max(1) as f64;
            let idf = ((n + 1.0) / (df + 1.0)).ln() + 1.0;
            let score = (1.0 + t.frequency as f64).ln() * idf;
            scores.push(TermRelevance {
                term: t.term.clone(),
                score,
                method: RelevanceMethod::TfIdfFallback,
            });
        }
        token.check()?;
        return Ok(scores);
    }

    let sequences = doc_term_sequences(documents, config, token)?;
    token.check()?;
    let term_set: BTreeSet<&str> = terms.iter().map(|t| t.term.as_str()).collect();
    // Co-occurrence counts per document (set-based).
    let mut cooc: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    let mut global: BTreeMap<String, f64> = BTreeMap::new();
    let mut pair_steps = 0usize;
    for (doc_index, seq) in sequences.iter().enumerate() {
        if doc_index % 256 == 0 {
            token.check()?;
        }
        let present: BTreeSet<&str> = seq
            .iter()
            .map(|s| s.as_str())
            .filter(|t| term_set.contains(t))
            .collect();
        for a in &present {
            for b in &present {
                if a != b {
                    *cooc
                        .entry(a.to_string())
                        .or_default()
                        .entry(b.to_string())
                        .or_insert(0.0) += 1.0;
                    *global.entry(b.to_string()).or_insert(0.0) += 1.0;
                    pair_steps += 1;
                    if pair_steps == 1024 {
                        token.check()?;
                        pair_steps = 0;
                    }
                }
            }
        }
    }
    token.check()?;
    let global_total: f64 = global.values().sum();
    let df_map: BTreeMap<&str, usize> = terms
        .iter()
        .map(|t| (t.term.as_str(), t.document_frequency))
        .collect();

    let mut scores = Vec::with_capacity(terms.len());
    for (index, t) in terms.iter().enumerate() {
        if index % 256 == 0 {
            token.check()?;
        }
        let score = match cooc.get(&t.term) {
            Some(dist) if global_total > 0.0 => {
                let total_i: f64 = dist.values().sum();
                if total_i <= 0.0 {
                    0.0
                } else {
                    let mut kl = 0.0f64;
                    for (other, count) in dist {
                        let p_i = count / total_i;
                        let p_global = global.get(other).copied().unwrap_or(0.0) / global_total;
                        if p_i > 0.0 && p_global > 0.0 {
                            kl += p_i * (p_i / p_global).ln();
                        }
                    }
                    let df = df_map.get(t.term.as_str()).copied().unwrap_or(1) as f64;
                    df * kl
                }
            }
            _ => 0.0,
        };
        scores.push(TermRelevance {
            term: t.term.clone(),
            score,
            method: RelevanceMethod::KlDivergence,
        });
    }
    scores.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.term.cmp(&b.term))
    });
    token.check()?;
    Ok(scores)
}

/// Keep the top `config.top_fraction` of scored terms (at least one when
/// non-empty). Input order is preserved in its sorted output order:
/// descending score, ties alphabetical.
pub fn select_relevant_terms(scores: &[TermRelevance], top_fraction: f64) -> Vec<TermRelevance> {
    let mut sorted: Vec<TermRelevance> = scores.to_vec();
    sorted.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.term.cmp(&b.term))
    });
    if sorted.is_empty() {
        return sorted;
    }
    let frac = top_fraction.clamp(0.0, 1.0);
    let keep = ((sorted.len() as f64) * frac).ceil() as usize;
    let keep = keep.max(1).min(sorted.len());
    sorted.truncate(keep);
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> TermExtractionConfig {
        TermExtractionConfig::default()
    }

    #[test]
    fn extraction_stopwords_bigrams_binary() {
        let docs = vec![
            "The neural networks learn graphs".to_string(),
            "Neural networks learn fast".to_string(),
            "Graphs and neural models".to_string(),
        ];
        let mut c = cfg();
        c.max_ngram = 2;
        c.counting = TermCounting::Binary;
        let terms = extract_terms(&docs, &c, &CancellationToken::new()).expect("extract");
        let neural = terms.iter().find(|t| t.term == "neural").expect("neural");
        assert_eq!(neural.document_frequency, 3);
        assert_eq!(neural.frequency, 3); // binary == df
        assert!(terms
            .iter()
            .any(|t| t.term == "neural networks" && t.order == 2));
        assert!(!terms.iter().any(|t| t.term == "the"));
    }

    #[test]
    fn relevance_fallback_for_small_corpus() {
        let docs = vec!["alpha beta".to_string(), "alpha gamma".to_string()];
        let terms = extract_terms(&docs, &cfg(), &CancellationToken::new()).expect("extract");
        let scores =
            relevance_scores(&docs, &terms, &cfg(), &CancellationToken::new()).expect("scores");
        assert!(scores
            .iter()
            .all(|s| s.method == RelevanceMethod::TfIdfFallback));
        let selected = select_relevant_terms(&scores, 0.6);
        assert!(!selected.is_empty());
        assert!(selected.len() <= scores.len());
    }

    #[test]
    fn relevance_kl_for_larger_corpus() {
        let mut docs = Vec::new();
        for i in 0..30 {
            docs.push(format!(
                "topic{i} common words here neural networks learn graphs"
            ));
        }
        docs.push("quantum chemistry molecules reactions".to_string());
        let terms = extract_terms(&docs, &cfg(), &CancellationToken::new()).expect("extract");
        let mut c = cfg();
        c.min_docs_for_kl = 10;
        let scores =
            relevance_scores(&docs, &terms, &c, &CancellationToken::new()).expect("scores");
        assert!(scores
            .iter()
            .all(|s| s.method == RelevanceMethod::KlDivergence));
        assert!(scores.iter().any(|s| s.score > 0.0));
    }

    #[test]
    fn relevance_scores_check_cancellation_for_empty_input() {
        let token = CancellationToken::new();
        token.cancel();
        let result = relevance_scores(&[], &[], &cfg(), &token);
        assert!(matches!(result, Err(NlpError::Cancelled)));
    }
}
