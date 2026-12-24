//! T2-03: offline active-learning prioritisation. Pure Rust, deterministic for
//! a given `seed`, cancellable, and reporting progress in `0.0..=1.0`.

use crate::shuffle;
use crate::text::{SparseVec, TfidfModel, feature_tokens};
use crate::{SlrResult, invalid};
use res_model::{CancellationToken, SeededRng, clamp_progress};

/// Default vocabulary cap (spec: top 25 000 features by document frequency).
pub const DEFAULT_MAX_FEATURES: usize = 25_000;

pub(crate) fn sigmoid(z: f64) -> f64 {
    if z >= 0.0 {
        1.0 / (1.0 + (-z).exp())
    } else {
        let e = z.exp();
        e / (1.0 + e)
    }
}

/// Multinomial Naive Bayes over TF-IDF weights with Laplace smoothing (alpha = 1).
#[derive(Debug, Clone, PartialEq)]
pub struct NaiveBayes {
    log_prior: [f64; 2],
    log_likelihood: Vec<Vec<f64>>,
}

impl NaiveBayes {
    /// Fit on labelled sparse vectors (`true` = Include, class 1).
    pub fn fit(x: &[SparseVec], y: &[bool], dim: usize) -> SlrResult<Self> {
        if x.len() != y.len() || x.is_empty() {
            return invalid("features and labels must be non-empty and of equal length");
        }
        let mut counts = [vec![0.0f64; dim], vec![0.0f64; dim]];
        let mut totals = [0.0f64; 2];
        let mut n = [0usize; 2];
        for (v, &label) in x.iter().zip(y) {
            let c = usize::from(label);
            n[c] += 1;
            for &(i, w) in v {
                let slot = counts[c].get_mut(i).ok_or_else(|| {
                    crate::SlrError::InvalidInput(format!("feature {i} outside dimension {dim}"))
                })?;
                *slot += w;
                totals[c] += w;
            }
        }
        if n[0] == 0 || n[1] == 0 {
            return invalid("naive Bayes needs both Include and Exclude examples");
        }
        let total_n = (n[0] + n[1]) as f64;
        let log_prior = [(n[0] as f64 / total_n).ln(), (n[1] as f64 / total_n).ln()];
        let log_likelihood = counts
            .iter()
            .zip(totals.iter())
            .map(|(cnt, total)| {
                let denom = total + dim as f64;
                cnt.iter()
                    .map(|c| ((c + 1.0) / denom).ln())
                    .collect::<Vec<f64>>()
            })
            .collect();
        Ok(Self {
            log_prior,
            log_likelihood,
        })
    }

    /// Log-odds of Include versus Exclude.
    pub fn log_odds(&self, v: &SparseVec) -> f64 {
        let mut score = self.log_prior;
        for (c, ll) in self.log_likelihood.iter().enumerate() {
            for &(i, w) in v {
                score[c] += w * ll.get(i).copied().unwrap_or(0.0);
            }
        }
        score[1] - score[0]
    }
}

/// Hyper-parameters for the balanced logistic regression.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogisticConfig {
    /// Full passes over the training data.
    pub epochs: usize,
    /// SGD step size.
    pub learning_rate: f64,
    /// L2 penalty strength.
    pub l2: f64,
}

impl Default for LogisticConfig {
    fn default() -> Self {
        Self {
            epochs: 20,
            learning_rate: 0.1,
            l2: 1e-4,
        }
    }
}

/// L2-regularised logistic regression trained by SGD with balanced class weights
/// (`w_c = n / (2 * n_c)`), so the minority Include class is not drowned out.
#[derive(Debug, Clone, PartialEq)]
pub struct LogisticModel {
    weights: Vec<f64>,
    bias: f64,
}

impl LogisticModel {
    /// Train. Cancellation is checked once per epoch; progress is reported per epoch.
    pub fn fit(
        x: &[SparseVec],
        y: &[bool],
        dim: usize,
        seed: u64,
        cfg: &LogisticConfig,
        cancel: &CancellationToken,
        progress: &mut dyn FnMut(f64),
    ) -> SlrResult<Self> {
        if x.len() != y.len() || x.is_empty() {
            return invalid("features and labels must be non-empty and of equal length");
        }
        if cfg.epochs == 0 || !cfg.learning_rate.is_finite() || cfg.learning_rate <= 0.0 {
            return invalid("epochs must be >= 1 and learning_rate a positive finite number");
        }
        if !cfg.l2.is_finite() || cfg.l2 < 0.0 {
            return invalid("l2 must be a finite non-negative number");
        }
        let n_pos = y.iter().filter(|&&b| b).count();
        let n_neg = y.len() - n_pos;
        if n_pos == 0 || n_neg == 0 {
            return invalid("logistic regression needs both classes");
        }
        let n = y.len() as f64;
        let w_pos = n / (2.0 * n_pos as f64);
        let w_neg = n / (2.0 * n_neg as f64);
        let mut weights = vec![0.0f64; dim];
        let mut bias = 0.0f64;
        let mut order: Vec<usize> = (0..x.len()).collect();
        let mut rng = SeededRng::new(seed);
        for epoch in 0..cfg.epochs {
            cancel.checkpoint()?;
            shuffle(&mut order, &mut rng);
            for &i in &order {
                let v = &x[i];
                let label = y[i];
                let z = bias
                    + v.iter()
                        .map(|&(j, w)| weights.get(j).copied().unwrap_or(0.0) * w)
                        .sum::<f64>();
                let p = sigmoid(z);
                let target = f64::from(u8::from(label));
                let class_weight = if label { w_pos } else { w_neg };
                let g = class_weight * (p - target);
                for &(j, w) in v {
                    if let Some(slot) = weights.get_mut(j) {
                        let current = *slot;
                        *slot = current - cfg.learning_rate * (g * w + cfg.l2 * current);
                    }
                }
                bias -= cfg.learning_rate * g;
            }
            progress(clamp_progress((epoch + 1) as f64 / cfg.epochs as f64));
        }
        Ok(Self { weights, bias })
    }

    /// P(Include | x).
    pub fn score(&self, v: &SparseVec) -> f64 {
        let z = self.bias
            + v.iter()
                .map(|&(j, w)| self.weights.get(j).copied().unwrap_or(0.0) * w)
                .sum::<f64>();
        sigmoid(z)
    }
}

/// One point of the recall curve used for the stopping rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecallCurvePoint {
    /// Records screened so far.
    pub screened_count: usize,
    /// Includes found so far.
    pub included_found: usize,
    /// Current run of consecutive excludes.
    pub consecutive_excludes: usize,
}

/// Build the recall curve from labels in screening order (`true` = Include).
pub fn recall_curve(labels_in_screening_order: &[bool]) -> Vec<RecallCurvePoint> {
    let mut found = 0usize;
    let mut run = 0usize;
    labels_in_screening_order
        .iter()
        .enumerate()
        .map(|(k, &is_include)| {
            if is_include {
                found += 1;
                run = 0;
            } else {
                run += 1;
            }
            RecallCurvePoint {
                screened_count: k + 1,
                included_found: found,
                consecutive_excludes: run,
            }
        })
        .collect()
}

/// First screened count at which `consecutive` excludes in a row were reached.
pub fn stopping_point(curve: &[RecallCurvePoint], consecutive: usize) -> Option<usize> {
    if consecutive == 0 {
        return None;
    }
    curve
        .iter()
        .find(|p| p.consecutive_excludes >= consecutive)
        .map(|p| p.screened_count)
}

/// Priority score in `[0, 1]` for every record (higher = screen sooner).
///
/// `labels[i]`: `Some(true)` = Include, `Some(false)` = Exclude, `None` = Unscreened.
/// The score averages the Naive Bayes and balanced logistic P(Include | x).
/// Until both classes exist, returns a seeded random order instead.
pub fn prioritise(
    texts: &[String],
    labels: &[Option<bool>],
    seed: u64,
    max_features: usize,
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> SlrResult<Vec<f64>> {
    if texts.len() != labels.len() || texts.is_empty() {
        return invalid("texts and labels must be non-empty and of equal length");
    }
    progress(0.0);
    cancel.checkpoint()?;
    let tokens: Vec<Vec<String>> = texts.iter().map(|t| feature_tokens(t)).collect();
    let tfidf = TfidfModel::fit(&tokens, max_features)?;
    let vectors: Vec<SparseVec> = tokens.iter().map(|t| tfidf.transform(t)).collect();

    let mut train_x: Vec<SparseVec> = Vec::new();
    let mut train_y: Vec<bool> = Vec::new();
    for (v, label) in vectors.iter().zip(labels) {
        if let Some(l) = label {
            train_x.push(v.clone());
            train_y.push(*l);
        }
    }
    let has_pos = train_y.iter().any(|&b| b);
    let has_neg = train_y.iter().any(|&b| !b);
    if !(has_pos && has_neg) {
        let mut order: Vec<usize> = (0..texts.len()).collect();
        shuffle(&mut order, &mut SeededRng::new(seed));
        let mut scores = vec![0.0f64; texts.len()];
        for (rank, idx) in order.into_iter().enumerate() {
            scores[idx] = 1.0 - rank as f64 / texts.len() as f64;
        }
        progress(1.0);
        return Ok(scores);
    }

    let dim = tfidf.vocabulary_size();
    let nb = NaiveBayes::fit(&train_x, &train_y, dim)?;
    let lr = LogisticModel::fit(
        &train_x,
        &train_y,
        dim,
        seed,
        &LogisticConfig::default(),
        cancel,
        &mut |p: f64| progress(0.05 + 0.9 * p),
    )?;
    let scores: Vec<f64> = vectors
        .iter()
        .map(|v| 0.5 * (sigmoid(nb.log_odds(v)) + lr.score(v)))
        .collect();
    progress(1.0);
    Ok(scores)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corpus() -> (Vec<String>, Vec<Option<bool>>) {
        let texts = vec![
            "randomised clinical trial mortality outcome",
            "clinical trial patients mortality randomised",
            "mouse cell culture assay enzyme",
            "rodent cell culture enzyme kinetics",
            "randomised trial mortality patients",
            "enzyme kinetics cell culture rodent",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let labels = vec![Some(true), Some(true), Some(false), Some(false), None, None];
        (texts, labels)
    }

    #[test]
    fn recall_curve_and_stopping_rule() {
        let curve = recall_curve(&[true, false, false, false, true]);
        assert_eq!(curve.last().map(|p| p.included_found), Some(2));
        assert_eq!(stopping_point(&curve, 3), Some(4));
        assert_eq!(stopping_point(&curve, 0), None);
    }

    #[test]
    fn ranks_similar_records_higher() -> SlrResult<()> {
        let (texts, labels) = corpus();
        let token = CancellationToken::new();
        let scores = prioritise(
            &texts,
            &labels,
            42,
            DEFAULT_MAX_FEATURES,
            &token,
            &mut |_| {},
        )?;
        assert!(scores[4] > scores[5]);
        assert!(scores.iter().all(|s| (0.0..=1.0).contains(s)));
        Ok(())
    }

    #[test]
    fn same_seed_gives_same_scores() -> SlrResult<()> {
        let (texts, labels) = corpus();
        let token = CancellationToken::new();
        let a = prioritise(&texts, &labels, 7, 100, &token, &mut |_| {})?;
        let b = prioritise(&texts, &labels, 7, 100, &token, &mut |_| {})?;
        assert_eq!(a, b);
        Ok(())
    }

    #[test]
    fn cancellation_is_honoured() {
        let (texts, labels) = corpus();
        let token = CancellationToken::new();
        token.cancel();
        assert!(prioritise(&texts, &labels, 1, 100, &token, &mut |_| {}).is_err());
    }

    #[test]
    fn falls_back_to_seeded_order_without_both_classes() -> SlrResult<()> {
        let (texts, _) = corpus();
        let labels = vec![Some(true); texts.len()];
        let token = CancellationToken::new();
        let scores = prioritise(&texts, &labels, 3, 100, &token, &mut |_| {})?;
        assert_eq!(scores.len(), texts.len());
        Ok(())
    }
}
