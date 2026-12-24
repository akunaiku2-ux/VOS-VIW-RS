//! Layered deduplication and record fusion (master §8.7–8.10).
//!
//! Stages, in order:
//! 1. exact DOI, 2. exact PMID/PMCID/OpenAlex id, 3. exact normalized title
//! + year, 4. fuzzy title (Jaro-Winkler ≥ configurable threshold, default
//! 0.92) with a supporting author/year signal. Matching uses blocking
//! (identifier keys, title+year key, surname+year bucket, first-title-token +
//! surname bucket) so the pairwise space stays small.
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
                **base_val = Some(v.clone());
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
                **base_val = Some(v.clone());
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
    let mut uf = UnionFind::new(n);
    let mut audit: Vec<DedupAuditEntry> = Vec::new();
    let mut matched_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();

    let mut union_pair = |uf: &mut UnionFind,
                          audit: &mut Vec<DedupAuditEntry>,
                          matched: &mut BTreeSet<(usize, usize)>,
                          a: usize,
                          b: usize,
                          similarity: f64,
                          strategy: &str,
                          identifiers: Vec<String>| {
        let key = (a.min(b), a.max(b));
        if matched.insert(key) {
            uf.union(a, b);
            audit.push(DedupAuditEntry {
                record_a: records[a].id.clone(),
                record_b: records[b].id.clone(),
                similarity,
                strategy: strategy.to_string(),
                matched_identifiers: identifiers,
                field_conflicts: Vec::new(),
                fusion_decisions: Vec::new(),
            });
        }
    };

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
                    union_pair(
                        &mut uf,
                        &mut audit,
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
                    union_pair(
                        &mut uf,
                        &mut audit,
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
                            union_pair(
                                &mut uf,
                                &mut audit,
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
    }
}
