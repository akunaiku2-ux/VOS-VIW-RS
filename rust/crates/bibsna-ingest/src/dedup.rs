//! Layered deduplication and record fusion (master §8.7–8.10).
//!
//! Stages, in order:
//! 1. exact DOI
//! 2. exact PMID/PMCID/OpenAlex id
//! 3. exact normalized title + year
//! 4. fuzzy title (Jaro-Winkler ≥ configurable threshold, default 0.92)
//!    with a supporting author/year signal.
//!
//! Matching uses blocking (identifier keys, title+year key, surname+year
//! bucket, first-title-token + surname bucket) so the pairwise space stays
//! small.
//!
//! Fusion keeps the more complete record as base, fills missing fields from
//! duplicates in original order, unions keywords/references/affiliations,
//! preserves base author order, and logs every conflict instead of resolving
//! it silently (master §8.9).

use crate::csv_parse::csv_escape_cell;
use crate::error::{IngestError, Result};
use bibsna_model::text::jaro_winkler;
use bibsna_model::{
    emit_progress, CancellationToken, PaperRecord, ProgressCallback, ProgressEvent, ResourceLimits,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Instant;

/// Deduplication configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DedupConfig {
    /// Jaro-Winkler threshold for fuzzy title matches (default 0.92).
    pub fuzzy_threshold: f64,
    /// Year tolerance used as supporting signal only (default ±1).
    pub year_tolerance: i32,
    /// Whether the fuzzy stage runs at all (default true).
    pub use_fuzzy: bool,
}

impl Default for DedupConfig {
    fn default() -> Self {
        Self {
            fuzzy_threshold: 0.92,
            year_tolerance: 1,
            use_fuzzy: true,
        }
    }
}

/// One auditable merge decision (master §8.10).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DedupAuditEntry {
    pub record_a: String,
    pub record_b: String,
    pub similarity: f64,
    pub strategy: String,
    pub matched_identifiers: Vec<String>,
    pub field_conflicts: Vec<String>,
    pub fusion_decisions: Vec<String>,
}

/// User decision for one candidate pair. The serde representation is the
/// stable JSON/FFI vocabulary `merge`, `split`, and `defer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DedupDecision {
    /// Fuse the two records (directly or through an approved merge component).
    Merge,
    /// Keep the two records separate.
    Split,
    /// Keep the two records separate and leave the pair for later review.
    Defer,
}

/// A decision addressed to an unordered pair of stable paper IDs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DedupPairDecision {
    pub record_a: String,
    pub record_b: String,
    pub decision: DedupDecision,
    /// Optional candidate-audit position. Required when duplicate paper IDs
    /// make a pair ambiguous; omitted for the usual unique-ID case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audit_index: Option<usize>,
}

/// Candidate audit metadata plus the final user decision.
///
/// This is deliberately a new type rather than an added field on
/// [`DedupAuditEntry`], so the legacy Rust struct and its JSON schema remain
/// unchanged. Fusion notes describe the final reviewed operation: they are
/// populated for approved merge entries and empty for split/deferred entries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DedupReviewedAuditEntry {
    pub record_a: String,
    pub record_b: String,
    pub similarity: f64,
    pub strategy: String,
    pub matched_identifiers: Vec<String>,
    pub field_conflicts: Vec<String>,
    pub fusion_decisions: Vec<String>,
    pub decision: DedupDecision,
    /// Position in the supplied candidate audit.
    pub audit_index: usize,
    /// Original record indices used to disambiguate duplicate paper IDs.
    pub record_a_index: usize,
    pub record_b_index: usize,
}

/// Result of applying per-pair review decisions to the original records.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DedupReviewOutcome {
    pub papers: Vec<PaperRecord>,
    pub audit: Vec<DedupReviewedAuditEntry>,
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            let next = self.parent[x];
            let grand = self.parent[next];
            self.parent[x] = grand;
            x = next;
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            let (lo, hi) = (ra.min(rb), ra.max(rb));
            self.parent[hi] = lo;
        }
    }
}

fn exact_identifier_match(a: &PaperRecord, b: &PaperRecord) -> Option<(String, &'static str)> {
    if let (Some(x), Some(y)) = (&a.doi, &b.doi) {
        if x == y {
            return Some((x.clone(), "doi"));
        }
    }
    if let (Some(x), Some(y)) = (&a.pmid, &b.pmid) {
        if x == y {
            return Some((x.clone(), "pmid"));
        }
    }
    if let (Some(x), Some(y)) = (&a.pmcid, &b.pmcid) {
        if x == y {
            return Some((x.clone(), "pmcid"));
        }
    }
    if let (Some(x), Some(y)) = (&a.openalex_id, &b.openalex_id) {
        if x == y {
            return Some((x.clone(), "openalex"));
        }
    }
    None
}

/// Fuse `other` into `base`, logging conflicts and decisions.
fn fuse(
    base: &mut PaperRecord,
    other: &PaperRecord,
    decisions: &mut Vec<String>,
    conflicts: &mut Vec<String>,
) {
    // Identifiers: fill missing, log conflicts.
    for (slot_name, base_val, other_val) in [
        ("doi", &mut base.doi, &other.doi),
        ("pmid", &mut base.pmid, &other.pmid),
        ("pmcid", &mut base.pmcid, &other.pmcid),
        ("openalex_id", &mut base.openalex_id, &other.openalex_id),
        ("scopus_eid", &mut base.scopus_eid, &other.scopus_eid),
        ("wos_id", &mut base.wos_id, &other.wos_id),
    ] {
        match (base_val.as_ref(), other_val.as_ref()) {
            (None, Some(v)) => {
                *base_val = Some(v.clone());
                decisions.push(format!("filled {slot_name} from duplicate"));
            }
            (Some(a), Some(b)) if a != b => {
                conflicts.push(format!(
                    "{slot_name} conflict: kept '{a}', duplicate had '{b}'"
                ));
            }
            _ => {}
        }
    }
    // Year: filling is safe; differing years are conflicts, never settled silently.
    match (base.publication_year, other.publication_year) {
        (None, Some(y)) => {
            base.publication_year = Some(y);
            decisions.push("filled publication_year from duplicate".to_string());
        }
        (Some(a), Some(b)) if a != b => {
            conflicts.push(format!(
                "publication_year conflict: kept {a}, duplicate had {b}"
            ));
        }
        _ => {}
    }
    // Abstract: the longest (most complete) wins, decision logged.
    let base_len = base.abstract_text.as_ref().map(|s| s.len()).unwrap_or(0);
    let other_len = other.abstract_text.as_ref().map(|s| s.len()).unwrap_or(0);
    if other_len > base_len {
        base.abstract_text = other.abstract_text.clone();
        decisions.push("replaced abstract with longer duplicate abstract".to_string());
    }
    // Title: fill only.
    if base.title.is_none() {
        base.title = other.title.clone();
        decisions.push("filled title from duplicate".to_string());
    }
    // Scalar text fields: fill missing only.
    for (slot_name, base_val, other_val) in [
        ("source", &mut base.source, &other.source),
        ("publisher", &mut base.publisher, &other.publisher),
        ("volume", &mut base.volume, &other.volume),
        ("issue", &mut base.issue, &other.issue),
        ("pages", &mut base.pages, &other.pages),
        ("issn", &mut base.issn, &other.issn),
        ("isbn", &mut base.isbn, &other.isbn),
        ("language", &mut base.language, &other.language),
        (
            "document_type",
            &mut base.document_type,
            &other.document_type,
        ),
        (
            "publication_date",
            &mut base.publication_date,
            &other.publication_date,
        ),
        ("url", &mut base.url, &other.url),
        (
            "corresponding_author",
            &mut base.corresponding_author,
            &other.corresponding_author,
        ),
    ] {
        if base_val.is_none() {
            if let Some(v) = other_val {
                *base_val = Some(v.clone());
                decisions.push(format!("filled {slot_name} from duplicate"));
            }
        }
    }
    // Authors: keep base order; fill only when base has none.
    if base.authors.is_empty() && !other.authors.is_empty() {
        base.authors = other.authors.clone();
        decisions.push("filled authors from duplicate".to_string());
    }
    // Unions preserving order.
    for value in &other.affiliations {
        if !base.affiliations.contains(value) {
            base.affiliations.push(value.clone());
        }
    }
    for value in &other.author_keywords {
        if !base.author_keywords.contains(value) {
            base.author_keywords.push(value.clone());
        }
    }
    for value in &other.index_keywords {
        if !base.index_keywords.contains(value) {
            base.index_keywords.push(value.clone());
        }
    }
    for value in &other.references {
        if !base.references.contains(value) {
            base.references.push(value.clone());
        }
    }
    for value in &other.countries {
        if !base.countries.contains(value) {
            base.countries.push(value.clone());
        }
    }
    for value in &other.funding {
        if !base.funding.contains(value) {
            base.funding.push(value.clone());
        }
    }
    // Citation count: sources/dates differ; keep base value and log conflict.
    match (base.cited_by_count, other.cited_by_count) {
        (None, Some(c)) => {
            base.cited_by_count = Some(c);
            decisions.push("filled cited_by_count from duplicate".to_string());
        }
        (Some(a), Some(b)) if a != b => {
            conflicts.push(format!(
                "cited_by_count conflict: kept {a} ({}) , duplicate had {b} ({})",
                base.source_database, other.source_database
            ));
        }
        _ => {}
    }
    for (k, v) in &other.extra_identifiers {
        base.extra_identifiers
            .entry(k.clone())
            .or_insert_with(|| v.clone());
    }
}

struct CandidateMatch {
    a: usize,
    b: usize,
    similarity: f64,
    strategy: String,
    matched_identifiers: Vec<String>,
}

fn push_candidate(
    matches: &mut Vec<CandidateMatch>,
    matched: &mut BTreeSet<(usize, usize)>,
    a: usize,
    b: usize,
    similarity: f64,
    strategy: &str,
    identifiers: Vec<String>,
) {
    let key = (a.min(b), a.max(b));
    if matched.insert(key) {
        matches.push(CandidateMatch {
            a: key.0,
            b: key.1,
            similarity,
            strategy: strategy.to_string(),
            matched_identifiers: identifiers,
        });
    }
}

/// Find candidate pairs with their original record indices. This is shared by
/// legacy deduplication and the indexed review path so both see the same
/// deterministic candidate order.
fn find_candidate_matches(
    records: &[PaperRecord],
    config: &DedupConfig,
    token: &CancellationToken,
) -> Result<Vec<CandidateMatch>> {
    let mut matches = Vec::new();
    let mut matched_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();

    // Blocking buckets: exact keys first.
    let mut buckets: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, rec) in records.iter().enumerate() {
        if i % 1024 == 0 {
            token.check()?;
        }
        if let Some(doi) = &rec.doi {
            buckets.entry(format!("doi:{doi}")).or_default().push(i);
        }
        if let Some(pmid) = &rec.pmid {
            buckets.entry(format!("pmid:{pmid}")).or_default().push(i);
        }
        if let Some(pmcid) = &rec.pmcid {
            buckets.entry(format!("pmcid:{pmcid}")).or_default().push(i);
        }
        if let Some(oa) = &rec.openalex_id {
            buckets.entry(format!("openalex:{oa}")).or_default().push(i);
        }
        let tk = rec.title_key();
        if !tk.is_empty() {
            if let Some(year) = rec.publication_year {
                buckets
                    .entry(format!("ty:{tk}|{year}"))
                    .or_default()
                    .push(i);
            }
            // Fuzzy blocking: first surname+year and first-title-token+surname.
            let surname = rec.first_author_surname_key();
            if !surname.is_empty() {
                if let Some(year) = rec.publication_year {
                    buckets
                        .entry(format!("sy:{surname}|{year}"))
                        .or_default()
                        .push(i);
                }
                let first_token = tk.split_whitespace().next().unwrap_or("");
                if !first_token.is_empty() {
                    buckets
                        .entry(format!("ts:{first_token}|{surname}"))
                        .or_default()
                        .push(i);
                }
            }
        }
    }

    // Deterministic bucket order.
    let mut bucket_keys: Vec<String> = buckets.keys().cloned().collect();
    bucket_keys.sort();
    for key in &bucket_keys {
        token.check()?;
        let members = &buckets[key];
        if members.len() < 2 {
            continue;
        }
        for x in 0..members.len() {
            for y in (x + 1)..members.len() {
                let (a, b) = (members[x], members[y]);
                if matched_pairs.contains(&(a, b)) {
                    continue;
                }
                let ra = &records[a];
                let rb = &records[b];
                if let Some((ident, kind)) = exact_identifier_match(ra, rb) {
                    push_candidate(
                        &mut matches,
                        &mut matched_pairs,
                        a,
                        b,
                        1.0,
                        &format!("exact-{kind}"),
                        vec![format!("{kind}:{ident}")],
                    );
                    continue;
                }
                // Exact normalized title + year.
                let (ta, tb) = (ra.title_key(), rb.title_key());
                if !ta.is_empty()
                    && ta == tb
                    && ra.publication_year.is_some()
                    && ra.publication_year == rb.publication_year
                {
                    push_candidate(
                        &mut matches,
                        &mut matched_pairs,
                        a,
                        b,
                        1.0,
                        "exact-title-year",
                        vec![format!("title-year:{ta}")],
                    );
                    continue;
                }
                // Fuzzy title with supporting author/year signal.
                if config.use_fuzzy && !ta.is_empty() && !tb.is_empty() {
                    let year_ok = match (ra.publication_year, rb.publication_year) {
                        (Some(ya), Some(yb)) => (ya - yb).abs() <= config.year_tolerance,
                        _ => false,
                    };
                    let author_ok = !ra.first_author_surname_key().is_empty()
                        && ra.first_author_surname_key() == rb.first_author_surname_key();
                    if year_ok || author_ok {
                        let sim = jaro_winkler(&ta, &tb);
                        if sim >= config.fuzzy_threshold {
                            push_candidate(
                                &mut matches,
                                &mut matched_pairs,
                                a,
                                b,
                                sim,
                                "fuzzy-title-jaro-winkler",
                                vec![format!("jaro-winkler:{sim:.4}")],
                            );
                        }
                    }
                }
            }
        }
    }
    Ok(matches)
}

/// Deduplicate records, returning fused records and the audit log.
pub fn deduplicate(
    records: Vec<PaperRecord>,
    config: &DedupConfig,
    limits: &ResourceLimits,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<(Vec<PaperRecord>, Vec<DedupAuditEntry>)> {
    let _started = Instant::now();
    let n = records.len();
    if n > limits.max_records {
        return Err(IngestError::LimitExceeded(format!(
            "record count {n} exceeds limit {}",
            limits.max_records
        )));
    }
    let matches = find_candidate_matches(&records, config, token)?;
    let mut uf = UnionFind::new(n);
    let mut audit: Vec<DedupAuditEntry> = Vec::with_capacity(matches.len());
    for candidate in matches {
        token.check()?;
        uf.union(candidate.a, candidate.b);
        audit.push(DedupAuditEntry {
            record_a: records[candidate.a].id.clone(),
            record_b: records[candidate.b].id.clone(),
            similarity: candidate.similarity,
            strategy: candidate.strategy,
            matched_identifiers: candidate.matched_identifiers,
            field_conflicts: Vec::new(),
            fusion_decisions: Vec::new(),
        });
    }

    // Group by union-find root, groups in original record order.
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..n {
        let root = uf.find(i);
        groups.entry(root).or_default().push(i);
    }
    let mut ordered_groups: Vec<Vec<usize>> = groups.into_values().collect();
    ordered_groups.sort_by_key(|g| g.iter().min().copied().unwrap_or(usize::MAX));

    let mut fused_records: Vec<PaperRecord> = Vec::new();
    for group in &ordered_groups {
        token.check()?;
        if group.len() == 1 {
            fused_records.push(records[group[0]].clone());
            continue;
        }
        // Base = most complete record (ties: earliest in original order).
        let base_idx = group
            .iter()
            .max_by_key(|&&i| (records[i].completeness_score(), std::cmp::Reverse(i)))
            .copied()
            .unwrap_or(group[0]);
        let mut base = records[base_idx].clone();
        let mut decisions: Vec<String> = Vec::new();
        let mut conflicts: Vec<String> = Vec::new();
        for &i in group {
            if i == base_idx {
                continue;
            }
            fuse(&mut base, &records[i], &mut decisions, &mut conflicts);
        }
        // Attach fusion notes to audit entries touching this group.
        for entry in audit.iter_mut() {
            if group
                .iter()
                .any(|&i| records[i].id == entry.record_a || records[i].id == entry.record_b)
            {
                entry.field_conflicts = conflicts.clone();
                entry.fusion_decisions = decisions.clone();
            }
        }
        fused_records.push(base);
    }

    emit_progress(
        progress,
        ProgressEvent::new("dedup", "deduplication", 1.0, "done")
            .with_counts(fused_records.len() as u64, n as u64),
    );
    Ok((fused_records, audit))
}

struct ReviewedCandidate {
    a: usize,
    b: usize,
    entry: DedupAuditEntry,
    decision: DedupDecision,
}

/// Apply user review decisions to a previously generated candidate audit.
///
/// The input records are the original, pre-deduplication records. `audit` is
/// the candidate list returned by [`deduplicate`] with the same `config`, or
/// an equivalent caller supplied candidate list. Candidate matching is repeated
/// internally to retain original record indices even when duplicate records
/// have the same stable paper ID. Pair orientation is not significant.
/// Candidates without an explicit decision are conservatively marked `defer`
/// and are not merged. Only `merge` edges participate in union-find. A `split`
/// or `defer` edge that would become connected through other approved merge
/// edges is rejected as a contradictory decision instead of silently
/// violating the user's choice.
///
/// `DedupPairDecision::audit_index` can identify a candidate directly. It is
/// required when multiple candidates have the same pair of paper IDs; unique
/// ID pairs can omit it. The returned audit preserves candidate metadata and
/// adds `decision`, `audit_index`, and original record indices.
/// `field_conflicts` and `fusion_decisions` describe the final reviewed fusion
/// for merge entries; they are empty for split/deferred entries. The legacy
/// [`deduplicate`] function and [`DedupAuditEntry`] schema are not changed.
pub fn deduplicate_with_decisions(
    records: Vec<PaperRecord>,
    audit: &[DedupAuditEntry],
    decisions: &[DedupPairDecision],
    config: &DedupConfig,
    limits: &ResourceLimits,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<DedupReviewOutcome> {
    token.check()?;
    let n = records.len();
    if n > limits.max_records {
        return Err(IngestError::LimitExceeded(format!(
            "record count {n} exceeds limit {}",
            limits.max_records
        )));
    }
    for record in &records {
        token.check()?;
        if record.id.is_empty() {
            return Err(IngestError::InvalidInput(
                "dedup review requires non-empty paper IDs".to_string(),
            ));
        }
    }

    // Recompute the deterministic candidate list to recover record indices.
    // The supplied audit remains the source of display metadata and is checked
    // against this list before any decision is applied.
    let matches = find_candidate_matches(&records, config, token)?;
    if audit.len() != matches.len() {
        return Err(IngestError::InvalidInput(format!(
            "dedup review audit has {} candidates but records/config produce {}",
            audit.len(),
            matches.len()
        )));
    }

    let mut candidates = Vec::with_capacity(matches.len());
    for (entry, matched) in audit.iter().zip(matches.iter()) {
        token.check()?;
        let forward = entry.record_a.as_str() == records[matched.a].id.as_str()
            && entry.record_b.as_str() == records[matched.b].id.as_str();
        let reverse = entry.record_a.as_str() == records[matched.b].id.as_str()
            && entry.record_b.as_str() == records[matched.a].id.as_str();
        if (!forward && !reverse)
            || entry.strategy != matched.strategy
            || entry.similarity != matched.similarity
            || entry.matched_identifiers != matched.matched_identifiers
        {
            return Err(IngestError::InvalidInput(
                "dedup review audit does not match the original records/config".to_string(),
            ));
        }
        candidates.push(ReviewedCandidate {
            a: matched.a,
            b: matched.b,
            entry: entry.clone(),
            decision: DedupDecision::Defer,
        });
    }

    let ids_match = |entry: &DedupAuditEntry, decision: &DedupPairDecision| {
        (entry.record_a.as_str() == decision.record_a.as_str()
            && entry.record_b.as_str() == decision.record_b.as_str())
            || (entry.record_a.as_str() == decision.record_b.as_str()
                && entry.record_b.as_str() == decision.record_a.as_str())
    };
    let mut explicit_decisions = BTreeSet::new();
    for decision in decisions {
        token.check()?;
        let candidate_index = if let Some(index) = decision.audit_index {
            if index >= candidates.len() {
                return Err(IngestError::InvalidInput(format!(
                    "dedup decision audit_index {index} is out of bounds"
                )));
            }
            if !ids_match(&candidates[index].entry, decision) {
                return Err(IngestError::InvalidInput(format!(
                    "dedup decision IDs do not match candidate audit index {index}"
                )));
            }
            index
        } else {
            let mut matching = candidates
                .iter()
                .enumerate()
                .filter(|(_, candidate)| ids_match(&candidate.entry, decision))
                .map(|(index, _)| index);
            let Some(index) = matching.next() else {
                return Err(IngestError::InvalidInput(format!(
                    "dedup decision references pair '{}'/'{}' that is not in the candidate audit",
                    decision.record_a, decision.record_b
                )));
            };
            if matching.next().is_some() {
                return Err(IngestError::InvalidInput(format!(
                    "dedup decision pair '{}'/'{}' is ambiguous because paper IDs repeat; supply audit_index",
                    decision.record_a, decision.record_b
                )));
            }
            index
        };
        if !explicit_decisions.insert(candidate_index) {
            return Err(IngestError::InvalidInput(format!(
                "dedup review contains duplicate decision for candidate audit index {candidate_index}"
            )));
        }
        candidates[candidate_index].decision = decision.decision;
    }

    let mut uf = UnionFind::new(n);
    for candidate in &candidates {
        token.check()?;
        if candidate.decision == DedupDecision::Merge {
            uf.union(candidate.a, candidate.b);
        }
    }

    // A non-merge choice must remain a real boundary even when other approved
    // edges would otherwise connect the same two records transitively.
    for candidate in &candidates {
        token.check()?;
        let root_a = uf.find(candidate.a);
        let root_b = uf.find(candidate.b);
        if candidate.decision != DedupDecision::Merge && root_a == root_b {
            return Err(IngestError::InvalidInput(format!(
                "contradictory dedup review decisions: pair '{}'/'{}' is non-merge but belongs to an approved merge component",
                records[candidate.a].id, records[candidate.b].id
            )));
        }
    }

    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..n {
        token.check()?;
        let root = uf.find(i);
        groups.entry(root).or_default().push(i);
    }
    let mut ordered_groups: Vec<Vec<usize>> = groups.into_values().collect();
    ordered_groups.sort_by_key(|group| group.iter().min().copied().unwrap_or(usize::MAX));

    let mut fused_records = Vec::with_capacity(ordered_groups.len());
    let mut record_group_keys = vec![usize::MAX; n];
    let mut fusion_notes: BTreeMap<usize, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for group in &ordered_groups {
        token.check()?;
        let group_key = group.iter().min().copied().unwrap_or(usize::MAX);
        for &index in group {
            record_group_keys[index] = group_key;
        }
        if group.len() == 1 {
            fused_records.push(records[group[0]].clone());
            continue;
        }

        // Use exactly the legacy fusion policy, but only for approved merge
        // components. Ties retain the earliest original record as base.
        let base_idx = group
            .iter()
            .max_by_key(|&&i| (records[i].completeness_score(), std::cmp::Reverse(i)))
            .copied()
            .unwrap_or(group[0]);
        let mut base = records[base_idx].clone();
        let mut decisions: Vec<String> = Vec::new();
        let mut conflicts: Vec<String> = Vec::new();
        for &index in group {
            if index != base_idx {
                fuse(&mut base, &records[index], &mut decisions, &mut conflicts);
            }
        }
        fusion_notes.insert(group_key, (conflicts, decisions));
        fused_records.push(base);
    }

    let mut reviewed_audit = Vec::with_capacity(candidates.len());
    for (audit_index, candidate) in candidates.iter().enumerate() {
        token.check()?;
        let entry = &candidate.entry;
        let mut reviewed = DedupReviewedAuditEntry {
            record_a: entry.record_a.clone(),
            record_b: entry.record_b.clone(),
            similarity: entry.similarity,
            strategy: entry.strategy.clone(),
            matched_identifiers: entry.matched_identifiers.clone(),
            field_conflicts: Vec::new(),
            fusion_decisions: Vec::new(),
            decision: candidate.decision,
            audit_index,
            record_a_index: candidate.a,
            record_b_index: candidate.b,
        };
        if candidate.decision == DedupDecision::Merge {
            if let Some((conflicts, decisions)) = fusion_notes.get(&record_group_keys[candidate.a])
            {
                reviewed.field_conflicts = conflicts.clone();
                reviewed.fusion_decisions = decisions.clone();
            }
        }
        reviewed_audit.push(reviewed);
    }

    token.check()?;
    emit_progress(
        progress,
        ProgressEvent::new("dedup", "deduplication", 1.0, "done")
            .with_counts(fused_records.len() as u64, n as u64),
    );
    token.check()?;
    Ok(DedupReviewOutcome {
        papers: fused_records,
        audit: reviewed_audit,
    })
}

/// Export the deduplication audit log as CSV.
pub fn dedup_audit_to_csv(entries: &[DedupAuditEntry]) -> String {
    let mut out = String::from(
        "record_a,record_b,similarity,strategy,matched_identifiers,field_conflicts,fusion_decisions\n",
    );
    for e in entries {
        let row = [
            csv_escape_cell(&e.record_a),
            csv_escape_cell(&e.record_b),
            format!("{:.6}", e.similarity),
            csv_escape_cell(&e.strategy),
            csv_escape_cell(&e.matched_identifiers.join(";")),
            csv_escape_cell(&e.field_conflicts.join(";")),
            csv_escape_cell(&e.fusion_decisions.join(";")),
        ];
        out.push_str(&row.join(","));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(id: &str, title: &str, year: i32, author: &str) -> PaperRecord {
        let mut p = PaperRecord::new(id);
        p.title = Some(title.to_string());
        p.publication_year = Some(year);
        p.authors = vec![author.to_string()];
        p
    }

    fn automatic_audit(records: &[PaperRecord]) -> Vec<DedupAuditEntry> {
        deduplicate(
            records.to_vec(),
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("automatic candidate audit")
        .1
    }

    #[test]
    fn exact_doi_merge_with_conflict_log() {
        let mut a = paper("a", "Deep Nets", 2020, "Smith, Jane");
        a.doi = Some("10.1000/x".to_string());
        a.cited_by_count = Some(5);
        let mut b = paper("b", "Deep Nets", 2021, "Smith, Jane");
        b.doi = Some("10.1000/x".to_string());
        b.abstract_text = Some("A much longer abstract text here.".to_string());
        b.cited_by_count = Some(9);
        let (out, audit) = deduplicate(
            vec![a, b],
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("dedup");
        assert_eq!(out.len(), 1);
        assert_eq!(
            out[0].abstract_text.as_deref(),
            Some("A much longer abstract text here.")
        );
        assert_eq!(audit.len(), 1);
        assert_eq!(audit[0].strategy, "exact-doi");
        assert!(
            audit[0]
                .field_conflicts
                .iter()
                .any(|c| c.contains("publication_year")),
            "conflicts: {:?}",
            audit[0].field_conflicts
        );
    }

    #[test]
    fn fuzzy_title_merge_and_near_miss_kept() {
        let a = paper(
            "a",
            "Deep Neural Networks for Graph Learning",
            2020,
            "Smith, Jane",
        );
        let b = paper(
            "b",
            "Deep Neural Network for Graph Learning",
            2020,
            "Smith, Jane",
        );
        let c = paper(
            "c",
            "Deep Neural Networks for Quantum Chemistry",
            2020,
            "Smith, Jane",
        );
        let (out, audit) = deduplicate(
            vec![a, b, c],
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("dedup");
        assert_eq!(out.len(), 2, "audit={audit:?}");
    }

    #[test]
    fn reviewed_decisions_control_fusion_and_audit() {
        let expected_abstract = "A longer abstract from the approved merge.";
        let mut records = vec![
            paper("a", "A", 2020, "Smith, Jane"),
            paper("b", "B", 2021, "Smith, Jane"),
            paper("c", "C", 2020, "Smith, Jane"),
            paper("d", "D", 2020, "Smith, Jane"),
            paper("e", "E", 2020, "Smith, Jane"),
            paper("f", "F", 2020, "Smith, Jane"),
        ];
        records[1].abstract_text = Some(expected_abstract.to_string());
        for (a, b, doi) in [(0, 1, "a"), (2, 3, "c"), (4, 5, "e")] {
            records[a].doi = Some(format!("10.1000/{doi}"));
            records[b].doi = Some(format!("10.1000/{doi}"));
        }
        let audit = automatic_audit(&records);
        let decisions = vec![
            DedupPairDecision {
                record_a: "b".to_string(),
                record_b: "a".to_string(),
                decision: DedupDecision::Merge,
                audit_index: None,
            },
            DedupPairDecision {
                record_a: "c".to_string(),
                record_b: "d".to_string(),
                decision: DedupDecision::Split,
                audit_index: None,
            },
            DedupPairDecision {
                record_a: "e".to_string(),
                record_b: "f".to_string(),
                decision: DedupDecision::Defer,
                audit_index: None,
            },
        ];
        let outcome = deduplicate_with_decisions(
            records,
            &audit,
            &decisions,
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("reviewed dedup");

        assert_eq!(outcome.papers.len(), 5);
        assert_eq!(outcome.audit.len(), 3);
        assert_eq!(outcome.audit[0].decision, DedupDecision::Merge);
        assert_eq!(outcome.audit[1].decision, DedupDecision::Split);
        assert_eq!(outcome.audit[2].decision, DedupDecision::Defer);
        assert!(outcome.audit[0]
            .field_conflicts
            .iter()
            .any(|conflict| conflict.contains("publication_year")));
        assert!(outcome.audit[1].field_conflicts.is_empty());
        assert!(outcome.audit[1].fusion_decisions.is_empty());
        assert!(outcome.audit[2].field_conflicts.is_empty());
        assert!(outcome.audit[2].fusion_decisions.is_empty());
        assert!(outcome
            .papers
            .iter()
            .any(|paper| paper.abstract_text.as_deref() == Some(expected_abstract)));
    }

    #[test]
    fn omitted_review_decision_is_conservative_defer() {
        let mut records = vec![
            paper("a", "A", 2020, "Smith, Jane"),
            paper("b", "B", 2020, "Smith, Jane"),
        ];
        records[0].doi = Some("10.1000/a".to_string());
        records[1].doi = Some("10.1000/a".to_string());
        let audit = automatic_audit(&records);
        let outcome = deduplicate_with_decisions(
            records,
            &audit,
            &[],
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("reviewed dedup");
        assert_eq!(outcome.papers.len(), 2);
        assert_eq!(outcome.audit[0].decision, DedupDecision::Defer);
        assert!(outcome.audit[0].fusion_decisions.is_empty());
    }

    #[test]
    fn reviewed_decisions_support_duplicate_stable_ids_with_audit_index() {
        let mut records = vec![
            PaperRecord::new("same"),
            PaperRecord::new("same"),
            PaperRecord::new("same"),
            PaperRecord::new("same"),
        ];
        for record in &mut records {
            record.doi = Some("10.1000/same".to_string());
        }
        let audit = automatic_audit(&records);
        assert_eq!(audit.len(), 6);

        let ambiguous = DedupPairDecision {
            record_a: "same".to_string(),
            record_b: "same".to_string(),
            decision: DedupDecision::Merge,
            audit_index: None,
        };
        let error = deduplicate_with_decisions(
            records.clone(),
            &audit,
            &[ambiguous],
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect_err("duplicate IDs must require an audit index");
        assert!(matches!(&error, IngestError::InvalidInput(_)));
        assert!(error.to_string().contains("ambiguous"));

        let indexed = DedupPairDecision {
            record_a: "same".to_string(),
            record_b: "same".to_string(),
            decision: DedupDecision::Merge,
            audit_index: Some(0),
        };
        let outcome = deduplicate_with_decisions(
            records,
            &audit,
            &[indexed],
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("indexed reviewed dedup");
        assert_eq!(outcome.papers.len(), 3);
        assert_eq!(outcome.audit[0].decision, DedupDecision::Merge);
        assert_ne!(
            outcome.audit[0].record_a_index,
            outcome.audit[0].record_b_index
        );
        assert!(outcome.audit[1..]
            .iter()
            .all(|entry| entry.decision == DedupDecision::Defer));
    }

    #[test]
    fn reviewed_decisions_reject_transitive_contradiction_and_unknown_pairs() {
        let mut records = vec![
            paper("a", "A", 2020, "Smith, Jane"),
            paper("b", "B", 2020, "Smith, Jane"),
            paper("c", "C", 2020, "Smith, Jane"),
        ];
        for record in &mut records {
            record.doi = Some("10.1000/same".to_string());
        }
        let audit = automatic_audit(&records);
        let contradictory = audit
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let is_split = (entry.record_a.as_str() == "a" && entry.record_b.as_str() == "c")
                    || (entry.record_a.as_str() == "c" && entry.record_b.as_str() == "a");
                DedupPairDecision {
                    record_a: entry.record_a.clone(),
                    record_b: entry.record_b.clone(),
                    decision: if is_split {
                        DedupDecision::Split
                    } else {
                        DedupDecision::Merge
                    },
                    audit_index: Some(index),
                }
            })
            .collect::<Vec<_>>();
        let error = deduplicate_with_decisions(
            records.clone(),
            &audit,
            &contradictory,
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect_err("contradictory review must fail");
        assert!(matches!(&error, IngestError::InvalidInput(_)));
        assert!(error.to_string().contains("contradictory"));

        let unknown = vec![DedupPairDecision {
            record_a: "a".to_string(),
            record_b: "missing".to_string(),
            decision: DedupDecision::Merge,
            audit_index: None,
        }];
        let error = deduplicate_with_decisions(
            records,
            &audit,
            &unknown,
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect_err("unknown review pair must fail");
        assert!(matches!(error, IngestError::InvalidInput(_)));
    }

    #[test]
    fn reviewed_dedup_honors_pre_cancellation() {
        let token = CancellationToken::new();
        token.cancel();
        let error = deduplicate_with_decisions(
            vec![paper("a", "A", 2020, "Smith, Jane")],
            &[],
            &[],
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &token,
            &None,
        )
        .expect_err("pre-cancelled review must fail");
        assert!(matches!(error, IngestError::Cancelled));
    }

    #[test]
    fn reviewed_decisions_reject_duplicate_out_of_bounds_mismatch_and_self_pairs() {
        let mut records = vec![
            paper("a", "A", 2020, "Smith, Jane"),
            paper("b", "B", 2020, "Smith, Jane"),
        ];
        records[0].doi = Some("10.1000/a".to_string());
        records[1].doi = Some("10.1000/a".to_string());
        let audit = automatic_audit(&records);
        let decision = |a: &str, b: &str, action, audit_index| DedupPairDecision {
            record_a: a.to_string(),
            record_b: b.to_string(),
            decision: action,
            audit_index,
        };
        let call = |decisions: &[DedupPairDecision]| {
            deduplicate_with_decisions(
                records.clone(),
                &audit,
                decisions,
                &DedupConfig::default(),
                &ResourceLimits::default(),
                &CancellationToken::new(),
                &None,
            )
        };

        let duplicate = call(&[
            decision("a", "b", DedupDecision::Merge, None),
            decision("b", "a", DedupDecision::Split, None),
        ])
        .expect_err("duplicate decisions must fail");
        assert!(matches!(duplicate, IngestError::InvalidInput(_)));
        assert!(duplicate.to_string().contains("duplicate decision"));

        let out_of_bounds = call(&[decision(
            "a",
            "b",
            DedupDecision::Merge,
            Some(1),
        )])
        .expect_err("out-of-bounds audit index must fail");
        assert!(matches!(out_of_bounds, IngestError::InvalidInput(_)));
        assert!(out_of_bounds.to_string().contains("out of bounds"));

        let mismatched = call(&[decision(
            "a",
            "missing",
            DedupDecision::Merge,
            Some(0),
        )])
        .expect_err("mismatched audit index must fail");
        assert!(matches!(mismatched, IngestError::InvalidInput(_)));
        assert!(mismatched.to_string().contains("do not match"));

        let self_pair = call(&[decision("a", "a", DedupDecision::Merge, None)])
            .expect_err("self pair without an indexed candidate must fail");
        assert!(matches!(self_pair, IngestError::InvalidInput(_)));
    }

    #[test]
    fn reviewed_decisions_enforce_record_limit_and_support_transitive_merges() {
        let mut records = vec![
            paper("a", "A", 2020, "Smith, Jane"),
            paper("b", "B", 2020, "Smith, Jane"),
            paper("c", "C", 2020, "Smith, Jane"),
        ];
        for record in &mut records {
            record.doi = Some("10.1000/same".to_string());
        }
        let audit = automatic_audit(&records);
        let limited = ResourceLimits {
            max_records: 2,
            ..ResourceLimits::default()
        };
        let error = deduplicate_with_decisions(
            records.clone(),
            &audit,
            &[],
            &DedupConfig::default(),
            &limited,
            &CancellationToken::new(),
            &None,
        )
        .expect_err("record limit must be enforced");
        assert!(matches!(error, IngestError::LimitExceeded(_)));

        let decisions = audit
            .iter()
            .enumerate()
            .map(|(index, entry)| DedupPairDecision {
                record_a: entry.record_a.clone(),
                record_b: entry.record_b.clone(),
                decision: DedupDecision::Merge,
                audit_index: Some(index),
            })
            .collect::<Vec<_>>();
        let outcome = deduplicate_with_decisions(
            records,
            &audit,
            &decisions,
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("fully approved transitive component");
        assert_eq!(outcome.papers.len(), 1);
        assert!(
            outcome
                .audit
                .iter()
                .all(|entry| entry.decision == DedupDecision::Merge)
        );
    }

    #[test]
    fn reviewed_decisions_support_two_hundred_independent_pairs() {
        let mut records = Vec::with_capacity(400);
        for index in 0..200 {
            for suffix in ["a", "b"] {
                let id = format!("record-{index}-{suffix}");
                let mut record =
                    paper(&id, &format!("Title {index} {suffix}"), 2020, "Smith, Jane");
                record.doi = Some(format!("10.1000/{index}"));
                records.push(record);
            }
        }
        let audit = automatic_audit(&records);
        assert_eq!(audit.len(), 200);
        let decisions = audit
            .iter()
            .enumerate()
            .map(|(index, entry)| DedupPairDecision {
                record_a: entry.record_a.clone(),
                record_b: entry.record_b.clone(),
                decision: DedupDecision::Merge,
                audit_index: Some(index),
            })
            .collect::<Vec<_>>();
        let outcome = deduplicate_with_decisions(
            records,
            &audit,
            &decisions,
            &DedupConfig::default(),
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("200 reviewed pairs");
        assert_eq!(outcome.papers.len(), 200);
        assert_eq!(outcome.audit.len(), 200);
        assert!(
            outcome
                .audit
                .iter()
                .all(|entry| entry.decision == DedupDecision::Merge)
        );
    }

    #[test]
    fn audit_csv_export() {
        let entries = vec![DedupAuditEntry {
            record_a: "a".into(),
            record_b: "b".into(),
            similarity: 0.97,
            strategy: "fuzzy-title-jaro-winkler".into(),
            matched_identifiers: vec!["jaro-winkler:0.9700".into()],
            field_conflicts: vec![],
            fusion_decisions: vec!["filled source from duplicate".into()],
        }];
        let csv = dedup_audit_to_csv(&entries);
        assert!(csv.starts_with("record_a,record_b"));
        assert!(csv.contains("fuzzy-title-jaro-winkler"));
        let legacy_json = serde_json::to_value(&entries[0]).expect("legacy audit JSON");
        assert!(legacy_json.get("decision").is_none());
    }
}
