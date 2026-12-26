//! Shared feature extraction for screening and active learning (T2-03).
//!
//! Tokens are lowercase alphanumeric runs without English/Indonesian stopwords
//! and without pure-number tokens. Unigrams and bigrams are emitted.

use crate::{SlrResult, invalid};
use std::collections::BTreeMap;

/// Common English stopwords (base list).
pub const STOPWORDS_EN: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "by", "for", "from", "has", "have", "in", "is",
    "it", "its", "of", "on", "or", "that", "the", "their", "this", "to", "was", "were", "with",
    "we", "our", "which", "not", "can", "been", "using", "used", "into", "than", "also",
];

/// Common Indonesian stopwords (base list).
pub const STOPWORDS_ID: &[&str] = &[
    "dan", "yang", "di", "ke", "dari", "dengan", "untuk", "pada", "dalam", "ini", "itu", "atau",
    "adalah", "akan", "oleh", "sebagai", "tidak", "juga", "karena", "dapat", "bahwa", "serta",
];

/// Whether `token` is a stopword in either base list.
pub fn is_stopword(token: &str) -> bool {
    STOPWORDS_EN.contains(&token) || STOPWORDS_ID.contains(&token)
}

/// Lowercase tokens, stopwords and pure numbers removed, plus bigrams.
pub fn feature_tokens(text: &str) -> Vec<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .filter(|w| !w.chars().all(|c| c.is_ascii_digit()))
        .filter(|w| !is_stopword(w))
        .collect();
    let mut out = words.clone();
    out.extend(
        words
            .windows(2)
            .map(|pair| format!("{} {}", pair[0], pair[1])),
    );
    out
}

/// Sparse vector: sorted `(feature_index, weight)` pairs.
pub type SparseVec = Vec<(usize, f64)>;

/// Dot product of two sorted sparse vectors.
pub fn sparse_dot(a: &SparseVec, b: &SparseVec) -> f64 {
    let (mut i, mut j, mut sum) = (0usize, 0usize, 0.0f64);
    while i < a.len() && j < b.len() {
        match a[i].0.cmp(&b[j].0) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                sum += a[i].1 * b[j].1;
                i += 1;
                j += 1;
            }
        }
    }
    sum
}

/// Vocabulary and smooth IDF fitted on a document collection.
#[derive(Debug, Clone, PartialEq)]
pub struct TfidfModel {
    index: BTreeMap<String, usize>,
    idf: Vec<f64>,
}

/// Minimum document frequency for a feature to enter the vocabulary (T2-03).
pub const MIN_DF: usize = 2;

impl TfidfModel {
    /// Fit on token lists. Keeps terms with `df >= 2`, the `max_features` most
    /// frequent of them (ties broken alphabetically), indexed alphabetically.
    pub fn fit(docs: &[Vec<String>], max_features: usize) -> SlrResult<Self> {
        if max_features == 0 {
            return invalid("max_features must be >= 1");
        }
        let n = docs.len() as f64;
        let mut df: BTreeMap<&str, usize> = BTreeMap::new();
        for doc in docs {
            let unique: std::collections::BTreeSet<&str> = doc.iter().map(String::as_str).collect();
            for term in unique {
                *df.entry(term).or_insert(0) += 1;
            }
        }
        let mut terms: Vec<(&str, usize)> = df.into_iter().filter(|(_, d)| *d >= MIN_DF).collect();
        terms.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        terms.truncate(max_features);
        terms.sort_by(|a, b| a.0.cmp(b.0));
        let mut index = BTreeMap::new();
        let mut idf = Vec::with_capacity(terms.len());
        for (i, (term, d)) in terms.iter().enumerate() {
            index.insert((*term).to_string(), i);
            idf.push(((1.0 + n) / (1.0 + *d as f64)).ln() + 1.0);
        }
        Ok(Self { index, idf })
    }

    /// Number of features in the vocabulary.
    pub fn vocabulary_size(&self) -> usize {
        self.idf.len()
    }

    /// Sublinear TF-IDF, L2-normalised. Unknown tokens are ignored.
    pub fn transform(&self, tokens: &[String]) -> SparseVec {
        let mut tf: BTreeMap<usize, usize> = BTreeMap::new();
        for token in tokens {
            if let Some(&i) = self.index.get(token) {
                *tf.entry(i).or_insert(0) += 1;
            }
        }
        let mut vector: SparseVec = tf
            .into_iter()
            .map(|(i, count)| {
                let idf = self.idf.get(i).copied().unwrap_or(0.0);
                (i, (1.0 + (count as f64).ln()) * idf)
            })
            .collect();
        let norm = vector.iter().map(|(_, w)| w * w).sum::<f64>().sqrt();
        if norm > 0.0 {
            for (_, w) in vector.iter_mut() {
                *w /= norm;
            }
        }
        vector
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_drop_stopwords_and_numbers_and_add_bigrams() {
        let tokens = feature_tokens("The 2020 study of machine learning dan kesehatan");
        assert!(tokens.contains(&"machine".to_string()));
        assert!(tokens.contains(&"machine learning".to_string()));
        assert!(!tokens.contains(&"the".to_string()));
        assert!(!tokens.contains(&"2020".to_string()));
        assert!(!tokens.contains(&"dan".to_string()));
    }

    #[test]
    fn vectors_are_unit_length_and_sorted() {
        let docs: Vec<Vec<String>> = vec![
            feature_tokens("alpha beta gamma"),
            feature_tokens("alpha beta delta"),
            feature_tokens("epsilon zeta"),
        ];
        let model = TfidfModel::fit(&docs, 100).expect("fit");
        let v = model.transform(&docs[0]);
        let norm: f64 = v.iter().map(|(_, w)| w * w).sum::<f64>().sqrt();
        assert!((norm - 1.0).abs() < 1e-9);
        assert!(v.windows(2).all(|w| w[0].0 < w[1].0));
        assert!((sparse_dot(&v, &v) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn min_df_removes_singletons() {
        let docs = vec![
            feature_tokens("unique term here"),
            feature_tokens("other words"),
        ];
        let model = TfidfModel::fit(&docs, 100).expect("fit");
        assert_eq!(model.vocabulary_size(), 0);
    }
}
