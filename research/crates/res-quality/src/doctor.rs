//! X-01 — pre-flight Data Doctor: corpus health score and findings.

use std::collections::BTreeMap;

/// One paper as seen by the Data Doctor (subset of `res_papers`).
#[derive(Debug, Clone, PartialEq)]
pub struct HealthPaper {
    pub id: String,
    pub title: String,
    pub doi: Option<String>,
    /// Raw year text as stored (may be `in press`, `2024`, garbage).
    pub year_raw: Option<String>,
    pub has_abstract: bool,
    pub has_references: bool,
    pub has_affiliations: bool,
    pub has_countries: bool,
    pub is_retracted: bool,
    pub authors: Vec<String>,
}

/// One finding category with affected-paper count and sample ids.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub kind: &'static str,
    pub count: usize,
    pub sample_ids: Vec<String>,
}

/// Full Data Doctor report.
#[derive(Debug, Clone, PartialEq)]
pub struct HealthReport {
    /// Weighted health score in [0, 100] (100 = no defects found).
    pub score: u32,
    pub total: usize,
    pub findings: Vec<Finding>,
    /// Paper ids whose title/DOI text looks mojibake-corrupted.
    pub mojibake_ids: Vec<String>,
}

/// Classic mojibake signatures: replacement char, `Ã` + latin-1
/// continuation, `â€`, or `Â ` (NBSP mojibake).
pub fn detect_mojibake(text: &str) -> bool {
    if text.contains('\u{FFFD}') {
        return true;
    }
    let chars: Vec<char> = text.chars().collect();
    for pair in chars.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a == '\u{00C3}' && (('\u{0080}'..='\u{00BF}').contains(&b) || b == '\u{20AC}') {
            return true;
        }
        if a == '\u{00E2}' && b == '\u{20AC}' {
            return true;
        }
        if a == '\u{00C2}' && b == ' ' {
            return true;
        }
    }
    false
}

/// Dry-run mojibake repair: reinterpret the text as Windows-1252
/// bytes and decode as UTF-8. Returns `Some` only when the repair
/// succeeds and changes the text (always a preview; callers decide).
pub fn repair_mojibake(text: &str) -> Option<String> {
    let (bytes, _, had_errors) = encoding_rs::WINDOWS_1252.encode(text);
    if had_errors {
        return None;
    }
    let repaired = std::str::from_utf8(&bytes).ok()?.to_string();
    if repaired != text {
        Some(repaired)
    } else {
        None
    }
}

/// Parse a plausible 4-digit year out of raw text.
fn parse_year(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if let Ok(y) = trimmed.parse::<i64>() {
        return Some(y);
    }
    let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 4 {
        digits[..4].parse::<i64>().ok()
    } else {
        None
    }
}

fn normalize_doi(doi: &str) -> String {
    let lowered = doi.trim().to_ascii_lowercase();
    lowered
        .strip_prefix("https://doi.org/")
        .or_else(|| lowered.strip_prefix("http://doi.org/"))
        .unwrap_or(&lowered)
        .to_string()
}

fn normalize_title(title: &str) -> String {
    title
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Run the Data Doctor over a corpus.
///
/// Scoring rubric (deterministic, weights sum to at most 100):
/// missing abstract −20·frac, missing DOI −12·frac, missing
/// references −12·frac, missing year −8·frac, implausible year
/// −8·frac, missing affiliations −8·frac, missing countries
/// −8·frac, mojibake −12·frac, duplicate-DOI conflicts −3 each
/// (cap 10), extreme author homonyms −5 each (cap 10), retracted
/// items −2 each (cap 10).
pub fn doctor(papers: &[HealthPaper], current_year: i64) -> HealthReport {
    let total = papers.len();
    let mut findings: Vec<Finding> = Vec::new();
    let mut deduction = 0.0f64;
    if total == 0 {
        return HealthReport {
            score: 100,
            total: 0,
            findings,
            mojibake_ids: Vec::new(),
        };
    }
    let frac = |n: usize| n as f64 / total as f64;
    let mut record = |kind: &'static str, ids: Vec<String>, weight: f64| {
        if !ids.is_empty() {
            deduction += weight * frac(ids.len());
            let sample = ids.iter().take(5).cloned().collect();
            findings.push(Finding {
                kind,
                count: ids.len(),
                sample_ids: sample,
            });
        }
    };
    let collect = |pred: &dyn Fn(&HealthPaper) -> bool| -> Vec<String> {
        papers
            .iter()
            .filter(|p| pred(p))
            .map(|p| p.id.clone())
            .collect()
    };
    record(
        "missing_abstract",
        collect(&|p: &HealthPaper| !p.has_abstract),
        20.0,
    );
    record(
        "missing_doi",
        collect(&|p: &HealthPaper| p.doi.as_deref().is_none_or(|d| d.trim().is_empty())),
        12.0,
    );
    record(
        "missing_references",
        collect(&|p: &HealthPaper| !p.has_references),
        12.0,
    );
    record(
        "missing_affiliations",
        collect(&|p: &HealthPaper| !p.has_affiliations),
        8.0,
    );
    record(
        "missing_countries",
        collect(&|p: &HealthPaper| !p.has_countries),
        8.0,
    );

    // Years: missing vs implausible (spec bucket).
    let mut missing_year: Vec<String> = Vec::new();
    let mut bad_year: Vec<String> = Vec::new();
    let mut year_of: BTreeMap<&str, Option<i64>> = BTreeMap::new();
    for p in papers {
        match p.year_raw.as_deref().map(str::trim) {
            None | Some("") => missing_year.push(p.id.clone()),
            Some(raw) => {
                let parsed = parse_year(raw);
                year_of.insert(p.id.as_str(), parsed);
                let bad = match parsed {
                    None => true,
                    Some(y) => y < 1600 || y == 0 || y > current_year + 1,
                };
                if bad {
                    bad_year.push(p.id.clone());
                }
            }
        }
    }
    record("missing_year", missing_year, 8.0);
    record("invalid_year", bad_year, 8.0);

    // Mojibake over title (+doi-ish text fields).
    let mojibake_ids: Vec<String> = papers
        .iter()
        .filter(|p| detect_mojibake(&p.title))
        .map(|p| p.id.clone())
        .collect();
    record("mojibake", mojibake_ids.clone(), 12.0);

    // Duplicate DOI with conflicting title/year.
    let mut by_doi: BTreeMap<String, Vec<&HealthPaper>> = BTreeMap::new();
    for p in papers {
        if let Some(doi) = p.doi.as_deref() {
            let key = normalize_doi(doi);
            if !key.is_empty() {
                by_doi.entry(key).or_default().push(p);
            }
        }
    }
    let mut conflict_groups = 0usize;
    let mut conflict_ids: Vec<String> = Vec::new();
    for (_doi, group) in &by_doi {
        if group.len() < 2 {
            continue;
        }
        let mut signatures: Vec<(String, Option<i64>)> = Vec::new();
        for p in group {
            signatures.push((
                normalize_title(&p.title),
                year_of.get(p.id.as_str()).copied().unwrap_or(None),
            ));
        }
        signatures.sort();
        signatures.dedup();
        if signatures.len() > 1 {
            conflict_groups += 1;
            for p in group {
                conflict_ids.push(p.id.clone());
            }
        }
    }
    if conflict_groups > 0 {
        deduction += (3.0 * conflict_groups as f64).min(10.0);
        findings.push(Finding {
            kind: "duplicate_doi_conflict",
            count: conflict_groups,
            sample_ids: conflict_ids.into_iter().take(5).collect(),
        });
    }

    // Extreme author homonyms: >15% of corpus, or >60-year span.
    let mut author_years: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    let mut author_papers: BTreeMap<String, usize> = BTreeMap::new();
    for p in papers {
        let year = year_of.get(p.id.as_str()).copied().flatten();
        for author in &p.authors {
            let key = author.trim().to_ascii_lowercase();
            if key.is_empty() {
                continue;
            }
            *author_papers.entry(key.clone()).or_insert(0) += 1;
            if let Some(y) = year {
                author_years.entry(key).or_default().push(y);
            }
        }
    }
    let mut homonym_count = 0usize;
    for (name, count) in &author_papers {
        let over_share = *count as f64 > 0.15 * total as f64;
        let span = author_years
            .get(name)
            .and_then(|ys| {
                let lo = ys.iter().min().copied().unwrap_or(0);
                let hi = ys.iter().max().copied().unwrap_or(0);
                Some(hi - lo)
            })
            .unwrap_or(0);
        if over_share || span > 60 {
            homonym_count += 1;
        }
    }
    if homonym_count > 0 {
        deduction += (5.0 * homonym_count as f64).min(10.0);
        findings.push(Finding {
            kind: "author_homonym_extreme",
            count: homonym_count,
            sample_ids: Vec::new(),
        });
    }

    // Retracted items.
    let retracted = collect(&|p: &HealthPaper| p.is_retracted);
    if !retracted.is_empty() {
        deduction += (2.0 * retracted.len() as f64).min(10.0);
        findings.push(Finding {
            kind: "retracted",
            count: retracted.len(),
            sample_ids: retracted.into_iter().take(5).collect(),
        });
    }

    findings.sort_by_key(|f| f.kind);
    let score = (100.0 - deduction).round().clamp(0.0, 100.0) as u32;
    HealthReport {
        score,
        total,
        findings,
        mojibake_ids,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(id: &str) -> HealthPaper {
        HealthPaper {
            id: id.to_string(),
            title: format!("Study {id} on learning"),
            doi: Some(format!("10.1000/{id}")),
            year_raw: Some("2024".to_string()),
            has_abstract: true,
            has_references: true,
            has_affiliations: true,
            has_countries: true,
            is_retracted: false,
            authors: vec!["Ada Lovelace".to_string()],
        }
    }

    #[test]
    fn clean_corpus_scores_100() {
        let papers: Vec<HealthPaper> = (0..5).map(|i| paper(&format!("p{i}"))).collect();
        let report = doctor(&papers, 2026);
        assert_eq!(report.score, 100);
        assert!(report.findings.is_empty());
        let empty = doctor(&[], 2026);
        assert_eq!(empty.score, 100);
    }

    #[test]
    fn defects_lower_the_score() {
        let mut papers: Vec<HealthPaper> = (0..4).map(|i| paper(&format!("p{i}"))).collect();
        papers[0].has_abstract = false;
        papers[0].doi = None;
        papers[1].year_raw = Some("in press".to_string());
        papers[2].is_retracted = true;
        papers[3].title = "Caf\u{00c3}\u{00a9} riset".to_string(); // mojibake "Café"
        let report = doctor(&papers, 2026);
        assert!(report.score < 100, "score={}", report.score);
        let kinds: Vec<&str> = report.findings.iter().map(|f| f.kind).collect();
        assert!(kinds.contains(&"missing_abstract"));
        assert!(kinds.contains(&"missing_doi"));
        assert!(kinds.contains(&"invalid_year"));
        assert!(kinds.contains(&"retracted"));
        assert_eq!(report.mojibake_ids, vec!["p3"]);
    }

    #[test]
    fn mojibake_detect_and_repair() {
        // "café" UTF-8 bytes misread as Windows-1252.
        let broken = "caf\u{00c3}\u{00a9}";
        assert!(detect_mojibake(broken));
        assert_eq!(repair_mojibake(broken), Some("caf\u{00e9}".to_string()));
        assert!(!detect_mojibake("café study \u{2014} results"));
        assert!(detect_mojibake("broken \u{FFFD} char"));
        assert_eq!(repair_mojibake("plain ascii"), None);
    }

    #[test]
    fn duplicate_doi_conflict_detected() {
        let mut a = paper("a");
        a.title = "First title".to_string();
        let mut b = paper("b");
        b.title = "Different title".to_string();
        b.doi = a.doi.clone();
        let report = doctor(&[a, b], 2026);
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.kind == "duplicate_doi_conflict" && f.count == 1)
        );
    }

    #[test]
    fn implausible_years_flagged() {
        let mut papers: Vec<HealthPaper> = (0..4).map(|i| paper(&format!("p{i}"))).collect();
        papers[0].year_raw = Some("1599".to_string());
        papers[1].year_raw = Some("0".to_string());
        papers[2].year_raw = Some("2999".to_string());
        papers[3].year_raw = Some("early access".to_string());
        let report = doctor(&papers, 2026);
        let finding = report
            .findings
            .iter()
            .find(|f| f.kind == "invalid_year")
            .expect("invalid year finding");
        assert_eq!(finding.count, 4);
    }
}
