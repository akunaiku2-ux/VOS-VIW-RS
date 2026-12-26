//! T1-02 derivative works: papers that cite several seed papers, ranked by
//! overlap, plus OpenAlex `cites:` filter construction. The network call itself
//! is made by the caller (RES-HC-11); this module is pure.

use crate::{DiscoveryError, DiscoveryResult, IdSet, PaperId};

/// OpenAlex work identifiers per `cites:` filter (matches the API batch limit).
pub const CITES_BATCH: usize = 50;

/// One candidate citing paper with its overlap with the seed set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitingCandidate {
    /// Identifier of the citing paper.
    pub id: PaperId,
    /// Publication year.
    pub year: i32,
    /// Total citations of the citing paper (`cited_by_count`).
    pub cited_by: u64,
    /// Number of seed papers this paper cites (`seed_overlap_count`).
    pub seed_overlap: usize,
    /// True when the paper is already in the local corpus.
    pub in_local_corpus: bool,
    /// Open-access URL, when known.
    pub oa_url: Option<String>,
    /// Retraction flag from enrichment.
    pub is_retracted: bool,
}

/// Overlap between a paper's reference set and the seed set.
pub fn seed_overlap_count(references: &IdSet, seeds: &IdSet) -> usize {
    references.intersection(seeds).count()
}

/// Derivative works with at least `min_overlap` seed citations.
///
/// Sorted by overlap, then citations, then year (newest first), then id.
/// `min_overlap` must be at least 1; the specification prefers 2.
pub fn derivative_works(
    candidates: &[CitingCandidate],
    min_overlap: usize,
) -> DiscoveryResult<Vec<CitingCandidate>> {
    if min_overlap == 0 {
        return Err(DiscoveryError::InvalidInput(
            "min_overlap must be >= 1".into(),
        ));
    }
    let mut out: Vec<CitingCandidate> = candidates
        .iter()
        .filter(|c| c.seed_overlap >= min_overlap)
        .cloned()
        .collect();
    out.sort_by(|a, b| {
        b.seed_overlap
            .cmp(&a.seed_overlap)
            .then_with(|| b.cited_by.cmp(&a.cited_by))
            .then_with(|| b.year.cmp(&a.year))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(out)
}

/// OpenAlex `filter=cites:` values for the seed works, in batches of at most
/// [`CITES_BATCH`]. Identifiers must look like OpenAlex work ids (`W` + digits).
pub fn cites_filters(seed_work_ids: &[&str]) -> DiscoveryResult<Vec<String>> {
    for &id in seed_work_ids {
        let valid = id.len() > 1
            && id.starts_with('W')
            && id[1..].bytes().all(|b| b.is_ascii_digit());
        if !valid {
            return Err(DiscoveryError::InvalidInput(format!(
                "not an OpenAlex work id: {id}"
            )));
        }
    }
    Ok(seed_work_ids
        .chunks(CITES_BATCH)
        .map(|chunk| format!("cites:{}", chunk.join("|")))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(id: &str, overlap: usize, cited_by: u64, year: i32) -> CitingCandidate {
        CitingCandidate {
            id: id.into(),
            year,
            cited_by,
            seed_overlap: overlap,
            in_local_corpus: false,
            oa_url: None,
            is_retracted: false,
        }
    }

    #[test]
    fn ranks_by_overlap_then_citations_then_recency() -> DiscoveryResult<()> {
        let list = [
            cand("c", 1, 1000, 2024),
            cand("a", 2, 10, 2020),
            cand("b", 2, 50, 2019),
            cand("d", 2, 50, 2023),
        ];
        let ranked = derivative_works(&list, 1)?;
        let ids: Vec<&str> = ranked.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["d", "b", "a", "c"]);
        let strict = derivative_works(&list, 2)?;
        assert_eq!(strict.len(), 3);
        assert!(derivative_works(&list, 0).is_err());
        Ok(())
    }

    #[test]
    fn overlap_counts_shared_seeds() {
        let refs: IdSet = ["s1", "s2", "x"].iter().map(|s| s.to_string()).collect();
        let seeds: IdSet = ["s2", "s3"].iter().map(|s| s.to_string()).collect();
        assert_eq!(seed_overlap_count(&refs, &seeds), 1);
    }

    #[test]
    fn cites_filters_batch_at_fifty_and_validate_ids() -> DiscoveryResult<()> {
        let ids: Vec<String> = (1..=120).map(|i| format!("W{i}")).collect();
        let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        let filters = cites_filters(&refs)?;
        assert_eq!(filters.len(), 3);
        assert!(filters[0].starts_with("cites:W1|W2|"));
        assert_eq!(filters[2].matches('|').count(), 19);
        assert!(cites_filters(&["W12", "https://openalex.org/W1"]).is_err());
        assert!(cites_filters(&["W"]).is_err());
        Ok(())
    }
}
