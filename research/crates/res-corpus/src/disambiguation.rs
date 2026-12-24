//! T3-16 — Author disambiguation and affiliation normalisation.
//!
//! Candidates are blocked by `(last name, first initial)`. A shared ORCID scores
//! `1.0`; conflicting ORCIDs never form a candidate. Otherwise the score is a
//! weighted mean of co-author Jaccard, affiliation Jaro–Winkler and keyword
//! Jaccard over the components that are present on both records.
//!
//! Nothing is merged silently: a candidate starts with `approved = false` and
//! only [`approve`] followed by [`clusters`] produces merged groups.

// Matrix-free index loops are kept explicit for the Jaro matching algorithm.
#![allow(clippy::needless_range_loop)]

use std::collections::{BTreeMap, BTreeSet};

use res_model::{ModelError, ModelResult};

/// Default minimum score for a pair to become a candidate.
pub const DEFAULT_THRESHOLD: f64 = 0.75;

const W_COAUTHOR: f64 = 0.4;
const W_AFFILIATION: f64 = 0.3;
const W_KEYWORD: f64 = 0.3;

/// One author mention to be disambiguated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorRecord {
    /// Unique record identifier.
    pub id: String,
    /// Display name as provided (`"Last, First"` or `"First Last"`).
    pub name: String,
    /// ORCID iD, when known.
    pub orcid: Option<String>,
    /// Co-author names.
    pub coauthors: Vec<String>,
    /// Affiliation string, when known.
    pub affiliation: Option<String>,
    /// Keywords or topics of the author's papers.
    pub keywords: Vec<String>,
}

/// A proposed merge. Never applied until `approved` is set by [`approve`].
#[derive(Clone, Debug, PartialEq)]
pub struct MergeCandidate {
    /// Lexicographically smaller record id.
    pub a: String,
    /// Lexicographically larger record id.
    pub b: String,
    /// Combined similarity in `0.0..=1.0`.
    pub score: f64,
    /// Whether a human approved this merge.
    pub approved: bool,
}

/// Normalise an ORCID iD (accepts the `orcid.org` URL form). Returns `None` when invalid.
pub fn normalise_orcid(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let bare = trimmed
        .strip_prefix("https://orcid.org/")
        .or_else(|| trimmed.strip_prefix("http://orcid.org/"))
        .unwrap_or(trimmed)
        .to_ascii_uppercase();
    let chars: Vec<char> = bare.chars().collect();
    if chars.len() != 19 {
        return None;
    }
    for (i, c) in chars.iter().enumerate() {
        let ok = match i {
            4 | 9 | 14 => *c == '-',
            18 => c.is_ascii_digit() || *c == 'X',
            _ => c.is_ascii_digit(),
        };
        if !ok {
            return None;
        }
    }
    Some(bare)
}

/// Last name (lowercase) and first initial (lowercase) of a display name.
pub fn last_name_and_initial(name: &str) -> Option<(String, char)> {
    let name = name.trim();
    let (last, first) = if let Some((last, first)) = name.split_once(',') {
        (last.trim().to_string(), first.trim().to_string())
    } else {
        let tokens: Vec<&str> = name.split_whitespace().collect();
        let last = (*tokens.last()?).to_string();
        let first = tokens.first().map(|t| t.to_string()).unwrap_or_default();
        (last, first)
    };
    let initial = first.chars().find(|c| c.is_alphabetic())?;
    if last.trim().is_empty() {
        return None;
    }
    Some((last.to_lowercase(), initial.to_lowercase().next()?))
}

/// Jaccard similarity of two string sets. `None` when both sets are empty.
pub fn jaccard(a: &[String], b: &[String]) -> Option<f64> {
    let sa: BTreeSet<String> = a.iter().map(|s| s.to_lowercase()).collect();
    let sb: BTreeSet<String> = b.iter().map(|s| s.to_lowercase()).collect();
    let union = sa.union(&sb).count();
    if union == 0 {
        return None;
    }
    Some(sa.intersection(&sb).count() as f64 / union as f64)
}

fn jaro(a: &[char], b: &[char]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let window = (a.len().max(b.len()) / 2).saturating_sub(1);
    let mut a_used = vec![false; a.len()];
    let mut b_used = vec![false; b.len()];
    let mut matches = 0usize;
    for i in 0..a.len() {
        let lo = i.saturating_sub(window);
        let hi = (i + window + 1).min(b.len());
        for j in lo..hi {
            if !b_used[j] && a[i] == b[j] {
                a_used[i] = true;
                b_used[j] = true;
                matches += 1;
                break;
            }
        }
    }
    if matches == 0 {
        return 0.0;
    }
    let mut half_transpositions = 0usize;
    let mut k = 0usize;
    for i in 0..a.len() {
        if a_used[i] {
            while !b_used[k] {
                k += 1;
            }
            if a[i] != b[k] {
                half_transpositions += 1;
            }
            k += 1;
        }
    }
    let m = matches as f64;
    let t = half_transpositions as f64 / 2.0;
    (m / a.len() as f64 + m / b.len() as f64 + (m - t) / m) / 3.0
}

/// Jaro–Winkler similarity (prefix scale 0.1, prefix up to 4) on lowercase text.
pub fn jaro_winkler(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let j = jaro(&a, &b);
    let prefix = a
        .iter()
        .zip(b.iter())
        .take(4)
        .take_while(|(x, y)| x == y)
        .count() as f64;
    j + prefix * 0.1 * (1.0 - j)
}

/// Combined similarity of two records. `None` when ORCIDs conflict.
pub fn score(a: &AuthorRecord, b: &AuthorRecord) -> Option<f64> {
    let oa = a.orcid.as_deref().and_then(normalise_orcid);
    let ob = b.orcid.as_deref().and_then(normalise_orcid);
    match (&oa, &ob) {
        (Some(x), Some(y)) if x == y => return Some(1.0),
        (Some(_), Some(_)) => return None,
        _ => {}
    }
    let mut weighted = 0.0;
    let mut total = 0.0;
    if let Some(s) = jaccard(&a.coauthors, &b.coauthors) {
        weighted += W_COAUTHOR * s;
        total += W_COAUTHOR;
    }
    if let (Some(x), Some(y)) = (&a.affiliation, &b.affiliation) {
        weighted += W_AFFILIATION * jaro_winkler(x, y);
        total += W_AFFILIATION;
    }
    if let Some(s) = jaccard(&a.keywords, &b.keywords) {
        weighted += W_KEYWORD * s;
        total += W_KEYWORD;
    }
    Some(if total > 0.0 { weighted / total } else { 0.0 })
}

/// Propose merge candidates at or above `threshold`. Output is sorted by score (desc), then ids.
pub fn candidates(records: &[AuthorRecord], threshold: f64) -> ModelResult<Vec<MergeCandidate>> {
    if !(0.0..=1.0).contains(&threshold) {
        return Err(ModelError::InvalidInput(
            "threshold must be within 0..=1".into(),
        ));
    }
    let mut ids = BTreeSet::new();
    for r in records {
        if r.id.trim().is_empty() {
            return Err(ModelError::InvalidInput(
                "author id must not be empty".into(),
            ));
        }
        if !ids.insert(r.id.as_str()) {
            return Err(ModelError::InvalidInput(format!(
                "duplicate author id {}",
                r.id
            )));
        }
    }
    let mut blocks: BTreeMap<(String, char), Vec<usize>> = BTreeMap::new();
    for (i, r) in records.iter().enumerate() {
        if let Some(key) = last_name_and_initial(&r.name) {
            blocks.entry(key).or_default().push(i);
        }
    }
    let mut out = Vec::new();
    for members in blocks.values() {
        for (p, &i) in members.iter().enumerate() {
            for &j in &members[p + 1..] {
                let (ra, rb) = (&records[i], &records[j]);
                if let Some(s) = score(ra, rb)
                    && s >= threshold
                {
                    let (a, b) = if ra.id <= rb.id {
                        (ra.id.clone(), rb.id.clone())
                    } else {
                        (rb.id.clone(), ra.id.clone())
                    };
                    out.push(MergeCandidate {
                        a,
                        b,
                        score: s,
                        approved: false,
                    });
                }
            }
        }
    }
    out.sort_by(|x, y| {
        y.score
            .total_cmp(&x.score)
            .then_with(|| x.a.cmp(&y.a))
            .then_with(|| x.b.cmp(&y.b))
    });
    Ok(out)
}

/// Mark one candidate pair (in either order) as approved by a human.
pub fn approve(candidates: &mut [MergeCandidate], a: &str, b: &str) -> ModelResult<()> {
    let found = candidates
        .iter_mut()
        .find(|c| (c.a == a && c.b == b) || (c.a == b && c.b == a))
        .ok_or_else(|| ModelError::InvalidInput(format!("no candidate between {a} and {b}")))?;
    found.approved = true;
    Ok(())
}

/// Merged groups from approved candidates only (union-find). Groups have at least two ids.
pub fn clusters(candidates: &[MergeCandidate]) -> Vec<Vec<String>> {
    let mut parent: BTreeMap<String, String> = BTreeMap::new();
    fn find(parent: &mut BTreeMap<String, String>, x: &str) -> String {
        let p = parent.get(x).cloned().unwrap_or_else(|| x.to_string());
        if p == x {
            return p;
        }
        let root = find(parent, &p);
        parent.insert(x.to_string(), root.clone());
        root
    }
    for c in candidates.iter().filter(|c| c.approved) {
        parent.entry(c.a.clone()).or_insert_with(|| c.a.clone());
        parent.entry(c.b.clone()).or_insert_with(|| c.b.clone());
        let ra = find(&mut parent, &c.a);
        let rb = find(&mut parent, &c.b);
        if ra != rb {
            let (keep, drop) = if ra <= rb { (ra, rb) } else { (rb, ra) };
            parent.insert(drop, keep);
        }
    }
    let ids: Vec<String> = parent.keys().cloned().collect();
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in ids {
        let root = find(&mut parent, &id);
        groups.entry(root).or_default().push(id);
    }
    groups.into_values().filter(|g| g.len() >= 2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str, name: &str) -> AuthorRecord {
        AuthorRecord {
            id: id.into(),
            name: name.into(),
            orcid: None,
            coauthors: vec![],
            affiliation: None,
            keywords: vec![],
        }
    }

    #[test]
    fn jaro_winkler_matches_reference_values() {
        assert!((jaro_winkler("MARTHA", "MARHTA") - 0.9611).abs() < 1e-3);
        assert!((jaro_winkler("DWAYNE", "DUANE") - 0.84).abs() < 1e-2);
        assert!((jaro_winkler("abc", "abc") - 1.0).abs() < 1e-12);
        assert_eq!(jaro_winkler("abc", "xyz"), 0.0);
    }

    #[test]
    fn orcid_is_validated_and_normalised() {
        assert_eq!(
            normalise_orcid("https://orcid.org/0000-0002-1825-009x").as_deref(),
            Some("0000-0002-1825-009X")
        );
        assert!(normalise_orcid("0000-0002-1825-0097-1").is_none());
        assert!(normalise_orcid("not-an-orcid").is_none());
    }

    #[test]
    fn blocking_groups_both_name_orders() {
        assert_eq!(
            last_name_and_initial("Smith, John"),
            last_name_and_initial("John Smith")
        );
        assert_eq!(last_name_and_initial("Smith, Jane").map(|k| k.1), Some('j'));
        assert!(last_name_and_initial("  ").is_none());
    }

    #[test]
    fn shared_orcid_scores_one_but_is_not_auto_merged() -> ModelResult<()> {
        let mut a = rec("a1", "Smith, John");
        let mut b = rec("b1", "J. Smith");
        a.orcid = Some("0000-0002-1825-0097".into());
        b.orcid = Some("https://orcid.org/0000-0002-1825-0097".into());
        let cands = candidates(&[a, b], DEFAULT_THRESHOLD)?;
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0].score, 1.0);
        assert!(!cands[0].approved);
        assert!(
            clusters(&cands).is_empty(),
            "unapproved candidate must not merge"
        );
        Ok(())
    }

    #[test]
    fn conflicting_orcids_never_form_a_candidate() -> ModelResult<()> {
        let mut a = rec("a1", "Smith, John");
        let mut b = rec("b1", "Smith, John");
        a.orcid = Some("0000-0002-1825-0097".into());
        b.orcid = Some("0000-0001-5109-3700".into());
        assert!(candidates(&[a, b], 0.0)?.is_empty());
        Ok(())
    }

    #[test]
    fn different_initials_are_not_compared() -> ModelResult<()> {
        let a = rec("a1", "Smith, John");
        let b = rec("b1", "Smith, Jane");
        assert!(candidates(&[a, b], 0.0)?.is_empty());
        Ok(())
    }

    #[test]
    fn approved_candidates_cluster_and_duplicates_are_rejected() -> ModelResult<()> {
        let mut a = rec("a1", "Smith, John");
        let mut b = rec("b1", "John Smith");
        a.coauthors = vec!["Doe, A".into(), "Roe, B".into()];
        b.coauthors = vec!["Doe, A".into(), "Roe, B".into()];
        a.affiliation = Some("Universitas Sumatera Utara".into());
        b.affiliation = Some("Universitas Sumatera Utara".into());
        let records = [a, b, rec("c1", "Smith, Jane")];
        let mut cands = candidates(&records, DEFAULT_THRESHOLD)?;
        assert_eq!(cands.len(), 1);
        assert!(approve(&mut cands, "a1", "zzz").is_err());
        approve(&mut cands, "b1", "a1")?;
        assert_eq!(
            clusters(&cands),
            vec![vec!["a1".to_string(), "b1".to_string()]]
        );
        let dup = [rec("x", "A, B"), rec("x", "A, B")];
        assert!(candidates(&dup, 0.5).is_err());
        assert!(candidates(&records, 1.5).is_err());
        Ok(())
    }
}
