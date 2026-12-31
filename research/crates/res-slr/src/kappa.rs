//! T2-04: Cohen's kappa, Landis & Koch interpretation, conflict detection and
//! blind-mode gating for multi-reviewer screening.

use crate::shuffle;
use crate::{SlrResult, invalid};
use res_model::SeededRng;
use std::collections::{BTreeMap, BTreeSet};

/// Agreement statistics between two raters.
#[derive(Debug, Clone, PartialEq)]
pub struct Agreement {
    /// Number of rated items.
    pub n: usize,
    /// Observed agreement P_o.
    pub observed: f64,
    /// Chance agreement P_e.
    pub expected: f64,
    /// Cohen's kappa.
    pub kappa: f64,
    /// Landis & Koch band.
    pub interpretation: &'static str,
    /// Categories in confusion-matrix order (sorted).
    pub categories: Vec<String>,
    /// `confusion[i][j]` = items rated `categories[i]` by A and `categories[j]` by B.
    pub confusion: Vec<Vec<usize>>,
}

/// Landis & Koch (1977) interpretation band.
pub fn landis_koch(kappa: f64) -> &'static str {
    if kappa < 0.0 {
        "Poor"
    } else if kappa <= 0.20 {
        "Slight"
    } else if kappa <= 0.40 {
        "Fair"
    } else if kappa <= 0.60 {
        "Moderate"
    } else if kappa <= 0.80 {
        "Substantial"
    } else {
        "Almost perfect"
    }
}

/// Cohen's kappa. When P_e = 1 (both raters used one identical category) kappa is
/// defined as 1.0 if P_o = 1 and 0.0 otherwise — never NaN.
pub fn cohen_kappa(a: &[&str], b: &[&str]) -> SlrResult<Agreement> {
    if a.len() != b.len() {
        return invalid("both raters must rate the same number of items");
    }
    if a.is_empty() {
        return invalid("kappa needs at least one rated item");
    }
    let categories: Vec<&str> = a
        .iter()
        .chain(b.iter())
        .copied()
        .collect::<BTreeSet<&str>>()
        .into_iter()
        .collect();
    let index: BTreeMap<&str, usize> = categories
        .iter()
        .enumerate()
        .map(|(i, c)| (*c, i))
        .collect();
    let k = categories.len();
    let mut confusion = vec![vec![0usize; k]; k];
    for (x, y) in a.iter().zip(b) {
        let (i, j) = (index[x], index[y]);
        confusion[i][j] += 1;
    }
    let n = a.len() as f64;
    let diagonal: usize = (0..k).map(|c| confusion[c][c]).sum();
    let observed = diagonal as f64 / n;
    let expected: f64 = (0..k)
        .map(|c| {
            let row: usize = confusion[c].iter().sum();
            let col: usize = confusion.iter().map(|r| r[c]).sum();
            (row as f64 / n) * (col as f64 / n)
        })
        .sum();
    let kappa = if (1.0 - expected).abs() < 1e-12 {
        if (1.0 - observed).abs() < 1e-12 {
            1.0
        } else {
            0.0
        }
    } else {
        (observed - expected) / (1.0 - expected)
    };
    Ok(Agreement {
        n: a.len(),
        observed,
        expected,
        kappa,
        interpretation: landis_koch(kappa),
        categories: categories.iter().map(|s| s.to_string()).collect(),
        confusion,
    })
}

/// Conflict severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    /// Include vs Exclude.
    Hard,
    /// Any other disagreement (e.g. Include vs Maybe).
    Soft,
}

/// A disagreement between two reviewers on one record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// Paper identifier.
    pub paper_id: String,
    /// Reviewer A's decision.
    pub first: String,
    /// Reviewer B's decision.
    pub second: String,
    /// Severity.
    pub kind: ConflictKind,
}

/// Records decided differently by the two reviewers (only papers both decided).
pub fn detect_conflicts(
    a: &BTreeMap<String, String>,
    b: &BTreeMap<String, String>,
) -> Vec<Conflict> {
    a.iter()
        .filter_map(|(paper, da)| {
            let db = b.get(paper)?;
            if da == db {
                return None;
            }
            let hard = matches!(
                (da.as_str(), db.as_str()),
                ("include", "exclude") | ("exclude", "include")
            );
            Some(Conflict {
                paper_id: paper.clone(),
                first: da.clone(),
                second: db.clone(),
                kind: if hard {
                    ConflictKind::Hard
                } else {
                    ConflictKind::Soft
                },
            })
        })
        .collect()
}

/// Reveal conflicts only when BOTH reviewers have decided every record (blind gate).
pub fn reveal_conflicts(
    total_records: usize,
    a: &BTreeMap<String, String>,
    b: &BTreeMap<String, String>,
) -> SlrResult<Vec<Conflict>> {
    if a.len() != total_records || b.len() != total_records {
        return invalid("blind mode: both reviewers must complete every record before reveal");
    }
    Ok(detect_conflicts(a, b))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        h ^= u64::from(*byte);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The reviewer's own blind queue: unscreened papers only, in a seeded,
/// reviewer-specific order. It takes only the reviewer's OWN decided ids, so
/// other reviewers' decisions can never leak into the queue.
pub fn blind_queue(
    paper_ids: &[String],
    own_decided: &BTreeSet<String>,
    reviewer_id: &str,
    seed: u64,
) -> SlrResult<Vec<String>> {
    if reviewer_id.trim().is_empty() {
        return invalid("reviewer_id is required");
    }
    let mut pending: Vec<String> = paper_ids
        .iter()
        .filter(|p| !own_decided.contains(p.as_str()))
        .cloned()
        .collect();
    pending.sort();
    let mut rng = SeededRng::new(seed ^ fnv1a(reviewer_id.as_bytes()));
    shuffle(&mut pending, &mut rng);
    Ok(pending)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perfect_agreement_is_one() -> SlrResult<()> {
        let k = cohen_kappa(&["include", "exclude"], &["include", "exclude"])?;
        assert!((k.kappa - 1.0).abs() < 1e-12);
        assert_eq!(k.interpretation, "Almost perfect");
        Ok(())
    }

    #[test]
    fn known_example_gives_half() -> SlrResult<()> {
        let k = cohen_kappa(&["y", "y", "n", "n"], &["y", "n", "n", "n"])?;
        assert!((k.observed - 0.75).abs() < 1e-12);
        assert!((k.expected - 0.5).abs() < 1e-12);
        assert!((k.kappa - 0.5).abs() < 1e-12);
        assert_eq!(k.interpretation, "Moderate");
        Ok(())
    }

    #[test]
    fn degenerate_single_category_is_one_not_nan() -> SlrResult<()> {
        let k = cohen_kappa(&["y", "y"], &["y", "y"])?;
        assert_eq!(k.kappa, 1.0);
        Ok(())
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        assert!(cohen_kappa(&["y"], &["y", "n"]).is_err());
        assert!(cohen_kappa(&[], &[]).is_err());
    }

    #[test]
    fn conflicts_are_classified() -> SlrResult<()> {
        let a: BTreeMap<String, String> = [("p1", "include"), ("p2", "exclude"), ("p3", "maybe")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let b: BTreeMap<String, String> = [("p1", "exclude"), ("p2", "exclude"), ("p3", "include")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let conflicts = reveal_conflicts(3, &a, &b)?;
        assert_eq!(conflicts.len(), 2);
        assert_eq!(conflicts[0].kind, ConflictKind::Hard);
        assert_eq!(conflicts[1].kind, ConflictKind::Soft);
        Ok(())
    }

    #[test]
    fn reveal_is_blocked_until_both_complete() {
        let a: BTreeMap<String, String> = BTreeMap::new();
        let b: BTreeMap<String, String> = BTreeMap::new();
        assert!(reveal_conflicts(2, &a, &b).is_err());
    }

    #[test]
    fn blind_queue_excludes_own_decisions_and_is_reproducible() -> SlrResult<()> {
        let ids: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        let decided: BTreeSet<String> = ["a".to_string()].into_iter().collect();
        let q1 = blind_queue(&ids, &decided, "r1", 9)?;
        let q2 = blind_queue(&ids, &decided, "r1", 9)?;
        assert_eq!(q1, q2);
        assert!(!q1.contains(&"a".to_string()));
        assert_eq!(q1.len(), 3);
        Ok(())
    }
}

#[cfg(test)]
mod property_tests {
    //! §31.3: Cohen's kappa stays inside its mathematical domain for every
    //! rating distribution — finite, at most 1, and bounded below by
    //! `-Pe/(1-Pe)` (from `Po >= 0`) — and perfect agreement is exactly 1.
    use super::*;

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

    #[test]
    fn kappa_stays_in_domain_for_random_ratings() {
        const LABELS: [&str; 5] = ["include", "maybe", "exclude", "unclear", "retrieve"];
        let mut rng = Rng(0x5EED_0021);
        for _ in 0..400 {
            let categories = 2 + rng.below(4) as usize;
            let n = 1 + rng.below(60) as usize;
            let a: Vec<&str> = (0..n)
                .map(|_| LABELS[rng.below(categories as u64) as usize])
                .collect();
            let b: Vec<&str> = (0..n)
                .map(|_| LABELS[rng.below(categories as u64) as usize])
                .collect();
            let agreement = cohen_kappa(&a, &b).expect("kappa over random ratings");
            assert!(
                agreement.kappa.is_finite(),
                "kappa finite: {}",
                agreement.kappa
            );
            assert!(
                agreement.kappa <= 1.0 + 1e-9,
                "kappa <= 1: {}",
                agreement.kappa
            );
            if agreement.expected < 1.0 - 1e-12 {
                let lower = -agreement.expected / (1.0 - agreement.expected);
                assert!(
                    agreement.kappa >= lower - 1e-9,
                    "kappa {} above bound {lower}",
                    agreement.kappa
                );
            }
            assert!(!landis_koch(agreement.kappa).is_empty());
        }
    }

    #[test]
    fn kappa_perfect_agreement_and_degenerate_cases() {
        let same = ["include", "exclude", "include", "maybe"];
        let agreement = cohen_kappa(&same, &same).expect("perfect agreement");
        assert!(
            (agreement.kappa - 1.0).abs() < 1e-12,
            "perfect agreement is 1: {}",
            agreement.kappa
        );
        let constant = ["include", "include", "include"];
        let degenerate = cohen_kappa(&constant, &constant).expect("constant ratings");
        assert!(
            (degenerate.kappa - 1.0).abs() < 1e-12,
            "Pe=1 with Po=1 is 1"
        );
        assert!(cohen_kappa(&[], &[]).is_err(), "empty ratings are rejected");
        assert!(
            cohen_kappa(&["a"], &["a", "b"]).is_err(),
            "length mismatch is rejected"
        );
    }
}
