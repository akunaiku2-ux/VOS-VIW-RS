//! Paper corpus persistence (`res_papers`, `res_projects`).
//!
//! The functions take borrowed strings so that `res-db` does not depend on the
//! research DTO crate. The facade (`res-core`) maps `ResearchPaper` to
//! [`PaperRow`]. Authors and references are stored as JSON arrays.

use rusqlite::{Connection, params};

use crate::DbError;

/// One row to insert into `res_papers`.
#[derive(Debug, Clone, Copy)]
pub struct PaperRow<'a> {
    /// Primary key (non-empty, globally unique).
    pub id: &'a str,
    /// Owning project (must exist).
    pub project_id: &'a str,
    /// Lowercase DOI without resolver prefix.
    pub doi: Option<&'a str>,
    /// Origin label, for example `core`.
    pub source_db: &'a str,
    /// Title (non-empty).
    pub title: &'a str,
    /// Abstract text.
    pub abstract_text: Option<&'a str>,
    /// JSON array of author names.
    pub authors_json: &'a str,
    /// Publication year.
    pub year: Option<i32>,
    /// Journal or venue name.
    pub venue: Option<&'a str>,
    /// JSON array of local cited-paper ids.
    pub references_json: &'a str,
    /// Import time (milliseconds since epoch, caller supplied).
    pub imported_at_ms: i64,
}

/// Create the project row if it does not exist yet. Existing rows are kept.
pub fn ensure_project(
    conn: &Connection,
    id: &str,
    title: &str,
    now_ms: i64,
) -> Result<(), DbError> {
    if id.trim().is_empty() {
        return Err(DbError::InvalidInput("project id must not be empty".into()));
    }
    conn.execute(
        "INSERT OR IGNORE INTO res_projects (id, title, created_at_ms, updated_at_ms) \
         VALUES (?1, ?2, ?3, ?3)",
        params![id, title, now_ms],
    )?;
    Ok(())
}

/// Insert one paper. A duplicate id is an error (`UNIQUE` constraint).
pub fn insert_paper(conn: &Connection, row: &PaperRow<'_>) -> Result<(), DbError> {
    if row.id.trim().is_empty() || row.title.trim().is_empty() {
        return Err(DbError::InvalidInput(
            "paper id and title must not be empty".into(),
        ));
    }
    conn.execute(
        "INSERT INTO res_papers (id, project_id, doi, source_db, title, abstract_text, \
         authors_json, year, venue, references_json, imported_at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            row.id,
            row.project_id,
            row.doi,
            row.source_db,
            row.title,
            row.abstract_text,
            row.authors_json,
            row.year,
            row.venue,
            row.references_json,
            row.imported_at_ms,
        ],
    )?;
    Ok(())
}

/// Number of papers stored for a project.
pub fn count_papers(conn: &Connection, project_id: &str) -> Result<i64, DbError> {
    conn.query_row(
        "SELECT COUNT(*) FROM res_papers WHERE project_id = ?1",
        params![project_id],
        |r| r.get(0),
    )
    .map_err(DbError::from)
}

/// `references_json` of one paper, or `None` when the paper is absent.
pub fn references_json(conn: &Connection, paper_id: &str) -> Result<Option<String>, DbError> {
    match conn.query_row(
        "SELECT references_json FROM res_papers WHERE id = ?1",
        params![paper_id],
        |r| r.get::<_, String>(0),
    ) {
        Ok(v) => Ok(Some(v)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(DbError::from(e)),
    }
}

/// Title of a project, or `None` when the project does not exist.
pub fn project_title(conn: &Connection, project_id: &str) -> Result<Option<String>, DbError> {
    match conn.query_row(
        "SELECT title FROM res_projects WHERE id = ?1",
        params![project_id],
        |r| r.get::<_, String>(0),
    ) {
        Ok(v) => Ok(Some(v)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(DbError::from(e)),
    }
}

/// True when the project corpus already holds a paper with the given
/// OpenAlex id or DOI (either may be `None`, but not both). Used by the
/// live derivative-works path to flag `in_local_corpus` (T1-02).
pub fn contains_work(
    conn: &Connection,
    project_id: &str,
    openalex_id: Option<&str>,
    doi: Option<&str>,
) -> Result<bool, DbError> {
    if openalex_id.is_none() && doi.is_none() {
        return Err(DbError::InvalidInput(
            "contains_work needs an OpenAlex id or a DOI".into(),
        ));
    }
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM res_papers WHERE project_id = ?1 \
         AND (openalex_id = ?2 OR doi = ?3)",
        params![project_id, openalex_id, doi],
        |r| r.get(0),
    )?;
    Ok(count > 0)
}

/// Aggregate corpus statistics for one project (report builder input, T3-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusStats {
    /// Papers stored for the project.
    pub papers: i64,
    /// Earliest publication year (ignores rows without a year).
    pub year_min: Option<i32>,
    /// Latest publication year (ignores rows without a year).
    pub year_max: Option<i32>,
    /// Distinct `source_db` labels.
    pub sources: i64,
    /// Retracted papers (`is_retracted = 1`).
    pub retracted: i64,
    /// Papers whose OA status is known (not `unknown`).
    pub oa_known: i64,
}

/// Aggregate statistics over `res_papers` for the report builder. All values
/// are computed from the stored rows only; a missing project yields zeros.
pub fn corpus_stats(conn: &Connection, project_id: &str) -> Result<CorpusStats, DbError> {
    conn.query_row(
        "SELECT COUNT(*), MIN(year), MAX(year), \
         COUNT(DISTINCT source_db), COALESCE(SUM(is_retracted), 0), \
         COALESCE(SUM(CASE WHEN oa_status <> 'unknown' THEN 1 ELSE 0 END), 0) \
         FROM res_papers WHERE project_id = ?1",
        params![project_id],
        |r| {
            Ok(CorpusStats {
                papers: r.get(0)?,
                year_min: r.get(1)?,
                year_max: r.get(2)?,
                sources: r.get(3)?,
                retracted: r.get(4)?,
                oa_known: r.get(5)?,
            })
        },
    )
    .map_err(DbError::from)
}

/// `(cited_by_count, year)` for every paper of the project, in stored order.
/// Negative citation counts from damaged sources are clamped to zero at the
/// point of use (impact metrics), not silently rewritten here.
pub fn citation_values(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<(i64, Option<i32>)>, DbError> {
    let mut stmt = conn
        .prepare("SELECT cited_by_count, year FROM res_papers WHERE project_id = ?1 ORDER BY id")?;
    let rows = stmt.query_map(params![project_id], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i32>>(1)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Screening decision counts as `(stage, decision, count)` rows sorted by
/// stage then decision — the numbers behind the PRISMA section of a report.
pub fn screening_counts(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<(String, String, i64)>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT stage, decision, COUNT(*) FROM screening_decisions \
         WHERE project_id = ?1 GROUP BY stage, decision ORDER BY stage, decision",
    )?;
    let rows = stmt.query_map(params![project_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Appraisal counts as `(instrument, assessments)` rows (T2-09 coverage).
pub fn appraisal_counts(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<(String, i64)>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT instrument, COUNT(*) FROM appraisal_assessments \
         WHERE project_id = ?1 GROUP BY instrument ORDER BY instrument",
    )?;
    let rows = stmt.query_map(params![project_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Minimal JSON string escaping (res-db has no serde_json dependency);
/// sufficient for the flat `domains_json` records written here.
pub(crate) fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Record (upsert) one checklist appraisal (CASP or JBI answer scale) in
/// `appraisal_assessments`. `domains` are `(label, judgement, rationale)`
/// triples in checklist order; for checklists the judgement is the answer
/// label (`yes` / `no` / `unclear` / `cant_tell` / `not_applicable`), and
/// `overall` is the screening outcome (`proceed` / `stop`) for CASP or the
/// reviewer's decision for JBI. The JBI design is recoverable from the
/// answer count (8 / 11 / 10), which is unique per design.
pub fn record_checklist_appraisal(
    conn: &Connection,
    project_id: &str,
    paper_id: &str,
    instrument: &str,
    domains: &[(String, String, String)],
    overall: &str,
    now_ms: i64,
) -> Result<(), DbError> {
    if !matches!(instrument, "casp" | "jbi") {
        return Err(DbError::InvalidInput(format!(
            "unknown checklist instrument '{instrument}'"
        )));
    }
    if domains.is_empty() {
        return Err(DbError::InvalidInput(
            "checklist appraisal needs at least one domain".into(),
        ));
    }
    let mut json = String::from("[");
    for (i, (label, judgement, rationale)) in domains.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        json.push_str(&format!(
            "{{\"domain_id\":\"Q{}\",\"label\":\"{}\",\"judgement\":\"{}\",\"rationale\":\"{}\"}}",
            i + 1,
            json_escape(label),
            json_escape(judgement),
            json_escape(rationale)
        ));
    }
    json.push(']');
    conn.execute(
        "INSERT INTO appraisal_assessments (project_id, paper_id, instrument, domains_json, overall_judgement, updated_at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT(project_id, paper_id, instrument) DO UPDATE SET \
           domains_json = excluded.domains_json, \
           overall_judgement = excluded.overall_judgement, \
           updated_at_ms = excluded.updated_at_ms",
        params![project_id, paper_id, instrument, json, overall, now_ms],
    )?;
    Ok(())
}

/// Papers per `source_db` for one project, sorted by source label
/// (PRISMA "records identified" input, T2-10 package assembly).
pub fn source_counts(conn: &Connection, project_id: &str) -> Result<Vec<(String, i64)>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT source_db, COUNT(*) FROM res_papers \
         WHERE project_id = ?1 GROUP BY source_db ORDER BY source_db",
    )?;
    let rows = stmt.query_map(params![project_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Number of papers flagged as duplicates of another paper in the project
/// (PRISMA "duplicate records removed" input, T2-10).
pub fn duplicate_count(conn: &Connection, project_id: &str) -> Result<i64, DbError> {
    conn.query_row(
        "SELECT COUNT(*) FROM res_papers \
         WHERE project_id = ?1 AND is_duplicate_of IS NOT NULL",
        params![project_id],
        |r| r.get(0),
    )
    .map_err(DbError::from)
}

/// Full-text exclusion counts per reason code (PRISMA eligibility input,
/// T2-10). Exclusions without a reason code group under `unspecified`.
pub fn ft_reason_counts(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<(String, i64)>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT COALESCE(NULLIF(reason_code, ''), 'unspecified'), COUNT(*) \
         FROM screening_decisions \
         WHERE project_id = ?1 AND stage = 'full_text' AND decision = 'exclude' \
         GROUP BY 1 ORDER BY 1",
    )?;
    let rows = stmt.query_map(params![project_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Manual PRISMA adjustments stored by the reviewer (`prisma_overrides`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrismaOverrideRow {
    /// JSON object with other-source counts (`registers`, `websites`,
    /// `citation_searching`).
    pub other_sources_json: String,
    /// Records removed by automation tools.
    pub removed_automation_count: i64,
    /// Records removed for other reasons.
    pub removed_other_count: i64,
    /// Optional manual override of reports sought for retrieval.
    pub reports_sought_override: Option<i64>,
    /// Free-text note about reports not retrieved.
    pub reports_not_retrieved_note: Option<String>,
}

/// Load the PRISMA override row for a project, when present.
pub fn prisma_override_row(
    conn: &Connection,
    project_id: &str,
) -> Result<Option<PrismaOverrideRow>, DbError> {
    match conn.query_row(
        "SELECT other_sources_json, removed_automation_count, removed_other_count, \
         reports_sought_override, reports_not_retrieved_note \
         FROM prisma_overrides WHERE project_id = ?1",
        params![project_id],
        |r| {
            Ok(PrismaOverrideRow {
                other_sources_json: r.get(0)?,
                removed_automation_count: r.get(1)?,
                removed_other_count: r.get(2)?,
                reports_sought_override: r.get(3)?,
                reports_not_retrieved_note: r.get(4)?,
            })
        },
    ) {
        Ok(v) => Ok(Some(v)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(DbError::from(e)),
    }
}

/// Extraction matrix for one project: schema fields in display order and
/// one row per paper (ordered by paper id) with the raw `value_json` per
/// field (`None` when the paper has no value for that field). Input to the
/// reproducibility package CSV (T2-10); rendering happens in the facade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractionMatrix {
    /// `(field_key, label)` pairs in `sort_order` order.
    pub fields: Vec<(String, String)>,
    /// `(paper_id, raw value_json per field)` rows.
    pub rows: Vec<(String, Vec<Option<String>>)>,
}

/// Load the extraction matrix for one project.
pub fn extraction_matrix(conn: &Connection, project_id: &str) -> Result<ExtractionMatrix, DbError> {
    let fields = {
        let mut stmt = conn.prepare(
            "SELECT field_key, label FROM extraction_schema \
             WHERE project_id = ?1 ORDER BY sort_order, field_key",
        )?;
        let rows = stmt.query_map(params![project_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        out
    };
    let paper_ids = {
        let mut stmt =
            conn.prepare("SELECT id FROM res_papers WHERE project_id = ?1 ORDER BY id")?;
        let rows = stmt.query_map(params![project_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        out
    };
    let mut values: std::collections::BTreeMap<(String, String), String> =
        std::collections::BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT paper_id, field_key, value_json FROM extraction_values \
             WHERE project_id = ?1",
        )?;
        let rows = stmt.query_map(params![project_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        for row in rows {
            let (paper_id, field_key, value_json) = row?;
            values.insert((paper_id, field_key), value_json);
        }
    }
    let rows = paper_ids
        .into_iter()
        .map(|paper_id| {
            let cells = fields
                .iter()
                .map(|(field_key, _)| values.get(&(paper_id.clone(), field_key.clone())).cloned())
                .collect();
            (paper_id, cells)
        })
        .collect();
    Ok(ExtractionMatrix { fields, rows })
}

/// Effective screening tallies for the PRISMA derivation (T2-10 package
/// assembly). The effective decision of one paper at one stage is the
/// `primary` reviewer's row when present, otherwise the latest row
/// (`decided_at_ms`, then reviewer id). Tallies only cover papers that are
/// not flagged as duplicates of another paper; full-text tallies only
/// cover papers whose effective title/abstract decision is `include`
/// (the reports-sought set).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrismaScreeningCounts {
    /// Non-duplicate papers excluded at title/abstract.
    pub ta_excluded: i64,
    /// Non-duplicate papers included at title/abstract (reports sought).
    pub ta_included: i64,
    /// Sought reports whose full text was not retrieved.
    pub ft_not_retrieved: i64,
    /// Full-text exclusions per reason code (sorted by reason).
    pub ft_excluded_reasons: Vec<(String, i64)>,
    /// Sought reports included at full text.
    pub ft_included: i64,
}

/// Effective decision rank + payload: `(is_primary_reviewer, decided_at_ms,
/// reviewer_id, decision, reason_code)`.
type EffectiveDecision = (bool, i64, String, String, Option<String>);

/// Load the effective screening tallies for one project.
pub fn prisma_screening_counts(
    conn: &Connection,
    project_id: &str,
) -> Result<PrismaScreeningCounts, DbError> {
    use std::collections::{BTreeMap, HashSet};
    // Effective (decision, reason_code) per (paper, stage); rank prefers
    // the primary reviewer, then the latest decision, then reviewer id.
    let mut effective: BTreeMap<(String, String), EffectiveDecision> = BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT paper_id, reviewer_id, stage, decision, reason_code, decided_at_ms \
             FROM screening_decisions WHERE project_id = ?1",
        )?;
        let rows = stmt.query_map(params![project_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?;
        for row in rows {
            let (paper_id, reviewer_id, stage, decision, reason_code, decided_at_ms) = row?;
            let rank = (reviewer_id == "primary", decided_at_ms, reviewer_id);
            let key = (paper_id, stage);
            let replace = match effective.get(&key) {
                Some((primary, at, who, _, _)) => {
                    (rank.0, rank.1, rank.2.as_str()) > (*primary, *at, who.as_str())
                }
                None => true,
            };
            if replace {
                effective.insert(key, (rank.0, rank.1, rank.2, decision, reason_code));
            }
        }
    }
    let in_scope: HashSet<String> = {
        let mut stmt = conn.prepare(
            "SELECT id FROM res_papers \
             WHERE project_id = ?1 AND is_duplicate_of IS NULL",
        )?;
        let rows = stmt.query_map(params![project_id], |r| r.get::<_, String>(0))?;
        let mut out = HashSet::new();
        for row in rows {
            out.insert(row?);
        }
        out
    };
    let decision_of = |paper_id: &str, stage: &str| -> Option<&EffectiveDecision> {
        effective.get(&(paper_id.to_string(), stage.to_string()))
    };
    let mut ta_excluded = 0i64;
    let mut ta_included = 0i64;
    let mut sought: Vec<&String> = Vec::new();
    for paper_id in &in_scope {
        match decision_of(paper_id, "title_abstract") {
            Some((_, _, _, decision, _)) if decision == "exclude" => ta_excluded += 1,
            Some((_, _, _, decision, _)) if decision == "include" => {
                ta_included += 1;
                sought.push(paper_id);
            }
            _ => {}
        }
    }
    let mut ft_not_retrieved = 0i64;
    let mut ft_included = 0i64;
    let mut reasons: BTreeMap<String, i64> = BTreeMap::new();
    for paper_id in sought {
        match decision_of(paper_id, "full_text") {
            Some((_, _, _, decision, _)) if decision == "not_retrieved" => {
                ft_not_retrieved += 1;
            }
            Some((_, _, _, decision, _)) if decision == "include" => {
                ft_included += 1;
            }
            Some((_, _, _, decision, reason_code)) if decision == "exclude" => {
                let reason = reason_code
                    .clone()
                    .filter(|r| !r.is_empty())
                    .unwrap_or_else(|| "unspecified".to_string());
                *reasons.entry(reason).or_insert(0) += 1;
            }
            _ => {}
        }
    }
    Ok(PrismaScreeningCounts {
        ta_excluded,
        ta_included,
        ft_not_retrieved,
        ft_excluded_reasons: reasons.into_iter().collect(),
        ft_included,
    })
}

/// Flat paper row for workbook export (X-10): core bibliographic fields plus
/// the *effective* screening decisions, ranked exactly like
/// [`prisma_screening_counts`] (primary reviewer first, then latest).
#[derive(Debug, Clone, PartialEq)]
pub struct PaperExportRow {
    /// Paper identifier.
    pub id: String,
    /// Paper title.
    pub title: String,
    /// DOI without resolver prefix, when known.
    pub doi: Option<String>,
    /// Publication year, when known.
    pub year: Option<i32>,
    /// Journal / venue display name, when known.
    pub venue: Option<String>,
    /// Citation count.
    pub citations: i64,
    /// Open-access status label.
    pub oa_status: String,
    /// Retraction flag.
    pub is_retracted: bool,
    /// Raw `authors_json` (array of `{name, orcid, affiliation, country_iso}`).
    pub authors_json: String,
    /// Canonical paper id when this row is a merged duplicate.
    pub is_duplicate_of: Option<String>,
    /// Effective title/abstract decision (`unscreened` when none recorded).
    pub screening_ta: String,
    /// Effective full-text decision (`unscreened` when none recorded).
    pub screening_ft: String,
    /// Effective exclusion reason (full-text first, then title/abstract).
    pub reason: String,
}

/// Load every paper of a project (including merged duplicates) for export,
/// ordered by title then id for deterministic output.
pub fn paper_export_rows(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<PaperExportRow>, DbError> {
    let decision_subquery = |stage: &str, column: &str| -> String {
        format!(
            "(SELECT {column} FROM screening_decisions d \
             WHERE d.project_id = p.project_id AND d.paper_id = p.id \
             AND d.stage = '{stage}' \
             ORDER BY (d.reviewer_id = 'primary') DESC, \
             d.decided_at_ms DESC, d.reviewer_id DESC LIMIT 1)"
        )
    };
    let ta_decision = decision_subquery("title_abstract", "decision");
    let ft_decision = decision_subquery("full_text", "decision");
    let sql = format!(
        "SELECT p.id, p.title, p.doi, p.year, p.venue, p.cited_by_count, \
         p.oa_status, p.is_retracted, p.authors_json, p.is_duplicate_of, \
         COALESCE({ta_decision}, 'unscreened'), \
         COALESCE({ft_decision}, 'unscreened'), \
         COALESCE({ft_reason}, {ta_reason}, '') \
         FROM res_papers p WHERE p.project_id = ?1 \
         ORDER BY p.title, p.id",
        ta_decision = ta_decision,
        ft_decision = ft_decision,
        ft_reason = decision_subquery("full_text", "reason_code"),
        ta_reason = decision_subquery("title_abstract", "reason_code"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![project_id], |r| {
        Ok(PaperExportRow {
            id: r.get(0)?,
            title: r.get(1)?,
            doi: r.get(2)?,
            year: r.get(3)?,
            venue: r.get(4)?,
            citations: r.get(5)?,
            oa_status: r.get(6)?,
            is_retracted: r.get::<_, i64>(7)? != 0,
            authors_json: r.get(8)?,
            is_duplicate_of: r.get(9)?,
            screening_ta: r.get(10)?,
            screening_ft: r.get(11)?,
            reason: r.get(12)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open_in_memory;

    fn seeded() -> Result<Connection, DbError> {
        let mut conn = open_in_memory()?;
        crate::migrate(&mut conn, 1)?;
        ensure_project(&conn, "p1", "Project One", 1)?;
        for (id, source, year, citations) in [
            ("a", "scopus", 2020_i32, 10_i64),
            ("b", "wos", 2022, 3),
            ("c", "scopus", 2022, 0),
        ] {
            insert_paper(
                &conn,
                &PaperRow {
                    id,
                    project_id: "p1",
                    doi: None,
                    source_db: source,
                    title: id,
                    abstract_text: None,
                    authors_json: "[]",
                    year: Some(year),
                    venue: None,
                    references_json: "[]",
                    imported_at_ms: 1,
                },
            )?;
            conn.execute(
                "UPDATE res_papers SET cited_by_count = ?1 WHERE id = ?2",
                params![citations, id],
            )?;
        }
        conn.execute(
            "UPDATE res_papers SET is_retracted = 1, oa_status = 'gold' WHERE id = 'a'",
            [],
        )?;
        conn.execute(
            "INSERT INTO screening_decisions (project_id, paper_id, reviewer_id, stage, decision, decided_at_ms) \
             VALUES ('p1', 'a', 'primary', 'title_abstract', 'include', 1)",
            [],
        )?;
        conn.execute(
            "INSERT INTO appraisal_assessments (project_id, paper_id, instrument, domains_json, overall_judgement, updated_at_ms) \
             VALUES ('p1', 'a', 'rob2', '[]', 'low', 1)",
            [],
        )?;
        Ok(conn)
    }

    #[test]
    fn report_stats_read_stored_rows() -> Result<(), DbError> {
        let conn = seeded()?;
        assert_eq!(project_title(&conn, "p1")?, Some("Project One".to_string()));
        assert_eq!(project_title(&conn, "missing")?, None);
        let stats = corpus_stats(&conn, "p1")?;
        assert_eq!(stats.papers, 3);
        assert_eq!(stats.year_min, Some(2020));
        assert_eq!(stats.year_max, Some(2022));
        assert_eq!(stats.sources, 2);
        assert_eq!(stats.retracted, 1);
        assert_eq!(stats.oa_known, 1);
        assert_eq!(corpus_stats(&conn, "missing")?.papers, 0);
        let values = citation_values(&conn, "p1")?;
        assert_eq!(values.len(), 3);
        assert!(values.contains(&(10, Some(2020))));
        assert_eq!(
            screening_counts(&conn, "p1")?,
            [("title_abstract".to_string(), "include".to_string(), 1)]
        );
        assert_eq!(appraisal_counts(&conn, "p1")?, [("rob2".to_string(), 1)]);
        Ok(())
    }

    #[test]
    fn contains_work_matches_openalex_id_or_doi() -> Result<(), DbError> {
        let conn = seeded()?;
        conn.execute(
            "UPDATE res_papers SET openalex_id = 'W999', doi = '10.1000/abc' WHERE id = 'a'",
            [],
        )?;
        assert!(contains_work(&conn, "p1", Some("W999"), None)?);
        assert!(contains_work(&conn, "p1", None, Some("10.1000/abc"))?);
        assert!(!contains_work(
            &conn,
            "p1",
            Some("W000"),
            Some("10.9999/nope")
        )?);
        assert!(!contains_work(&conn, "other", Some("W999"), None)?);
        assert!(contains_work(&conn, "p1", None, None).is_err());
        Ok(())
    }

    #[test]
    fn checklist_appraisal_upserts_and_counts() -> Result<(), DbError> {
        let conn = seeded()?;
        let domains = vec![
            (
                "Was there a clear statement of the aims of the research?".to_string(),
                "yes".to_string(),
                "p.2 \"quoted\"".to_string(),
            ),
            (
                "Is a qualitative methodology appropriate?".to_string(),
                "cant_tell".to_string(),
                String::new(),
            ),
        ];
        record_checklist_appraisal(&conn, "p1", "a", "casp", &domains, "stop", 10)?;
        assert_eq!(
            appraisal_counts(&conn, "p1")?,
            [("casp".to_string(), 1), ("rob2".to_string(), 1)]
        );
        let json: String = conn.query_row(
            "SELECT domains_json FROM appraisal_assessments \
             WHERE paper_id = 'a' AND instrument = 'casp'",
            [],
            |r| r.get(0),
        )?;
        assert!(json.contains("clear statement of the aims"));
        assert!(json.contains("\"judgement\":\"cant_tell\""));
        assert!(json.contains("p.2 \\\"quoted\\\""));
        // Upsert replaces rather than duplicates.
        record_checklist_appraisal(&conn, "p1", "a", "casp", &domains, "proceed", 20)?;
        assert_eq!(
            appraisal_counts(&conn, "p1")?,
            [("casp".to_string(), 1), ("rob2".to_string(), 1)]
        );
        let overall: String = conn.query_row(
            "SELECT overall_judgement FROM appraisal_assessments \
             WHERE paper_id = 'a' AND instrument = 'casp'",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(overall, "proceed");
        // Non-checklist instruments and empty domain lists are rejected here.
        assert!(record_checklist_appraisal(&conn, "p1", "a", "rob2", &domains, "low", 1).is_err());
        assert!(record_checklist_appraisal(&conn, "p1", "a", "jbi", &[], "include", 1).is_err());
        Ok(())
    }

    #[test]
    fn prisma_and_extraction_helpers_read_seeded_rows() -> Result<(), DbError> {
        let mut conn = crate::open_in_memory()?;
        crate::migrate(&mut conn, 1)?;
        ensure_project(&conn, "p", "P", 1)?;
        for (id, source, dup_of) in [
            ("a", "scopus", None),
            ("b", "wos", Some("a")),
            ("c", "scopus", None),
        ] {
            insert_paper(
                &conn,
                &PaperRow {
                    id,
                    project_id: "p",
                    doi: None,
                    source_db: source,
                    title: id,
                    abstract_text: None,
                    authors_json: "[]",
                    year: None,
                    venue: None,
                    references_json: "[]",
                    imported_at_ms: 1,
                },
            )?;
            if let Some(target) = dup_of {
                conn.execute(
                    "UPDATE res_papers SET is_duplicate_of = ?1 WHERE id = ?2",
                    params![target, id],
                )?;
            }
        }
        assert_eq!(
            source_counts(&conn, "p")?,
            [("scopus".to_string(), 2), ("wos".to_string(), 1)]
        );
        assert_eq!(duplicate_count(&conn, "p")?, 1);
        conn.execute(
            "INSERT INTO prisma_overrides (project_id, removed_automation_count) VALUES ('p', 3)",
            [],
        )?;
        let row = prisma_override_row(&conn, "p")?.expect("override row");
        assert_eq!(row.removed_automation_count, 3);
        assert_eq!(row.reports_sought_override, None);
        assert_eq!(prisma_override_row(&conn, "missing")?, None);

        conn.execute(
            "INSERT INTO screening_decisions (project_id, paper_id, reviewer_id, stage, decision, reason_code, decided_at_ms) \
             VALUES ('p', 'a', 'r', 'full_text', 'exclude', 'wrong_outcome', 1), \
                    ('p', 'c', 'r', 'full_text', 'exclude', NULL, 1)",
            [],
        )?;
        assert_eq!(
            ft_reason_counts(&conn, "p")?,
            [
                ("unspecified".to_string(), 1),
                ("wrong_outcome".to_string(), 1),
            ]
        );

        conn.execute(
            "INSERT INTO extraction_schema (id, project_id, field_key, label, field_type, sort_order) \
             VALUES ('f2', 'p', 'n', 'Sample size', 'number', 2), \
                    ('f1', 'p', 'outcome', 'Outcome', 'text', 1)",
            [],
        )?;
        conn.execute(
            "INSERT INTO extraction_values (project_id, paper_id, field_key, value_json, updated_at_ms) \
             VALUES ('p', 'a', 'outcome', '\"recovered\"', 1), \
                    ('p', 'a', 'n', '42', 1), \
                    ('p', 'c', 'n', '7', 1)",
            [],
        )?;
        let matrix = extraction_matrix(&conn, "p")?;
        assert_eq!(
            matrix.fields,
            [
                ("outcome".to_string(), "Outcome".to_string()),
                ("n".to_string(), "Sample size".to_string()),
            ]
        );
        assert_eq!(matrix.rows.len(), 3);
        assert_eq!(
            matrix.rows[0],
            (
                "a".to_string(),
                vec![Some("\"recovered\"".to_string()), Some("42".to_string())]
            )
        );
        assert_eq!(matrix.rows[1].1, vec![None, None]);
        assert_eq!(matrix.rows[2].1, vec![None, Some("7".to_string())]);
        Ok(())
    }

    #[test]
    fn prisma_screening_counts_resolve_effective_decisions() -> Result<(), DbError> {
        let mut conn = crate::open_in_memory()?;
        crate::migrate(&mut conn, 1)?;
        ensure_project(&conn, "p", "P", 1)?;
        for (id, dup_of) in [("a", None), ("b", Some("a")), ("c", None), ("d", None)] {
            insert_paper(
                &conn,
                &PaperRow {
                    id,
                    project_id: "p",
                    doi: None,
                    source_db: "scopus",
                    title: id,
                    abstract_text: None,
                    authors_json: "[]",
                    year: None,
                    venue: None,
                    references_json: "[]",
                    imported_at_ms: 1,
                },
            )?;
            if let Some(target) = dup_of {
                conn.execute(
                    "UPDATE res_papers SET is_duplicate_of = ?1 WHERE id = ?2",
                    params![target, id],
                )?;
            }
        }
        // a: TA include (primary), FT exclude wrong_outcome.
        // b: duplicate of a; its decisions must not count.
        // c: TA exclude by secondary, but primary said include (primary wins).
        // d: TA include by secondary only; no FT decision (pending).
        conn.execute(
            "INSERT INTO screening_decisions (project_id, paper_id, reviewer_id, stage, decision, reason_code, decided_at_ms) \
             VALUES ('p', 'a', 'primary', 'title_abstract', 'include', NULL, 1), \
                    ('p', 'a', 'primary', 'full_text', 'exclude', 'wrong_outcome', 2), \
                    ('p', 'b', 'primary', 'title_abstract', 'exclude', NULL, 1), \
                    ('p', 'c', 'second', 'title_abstract', 'exclude', NULL, 5), \
                    ('p', 'c', 'primary', 'title_abstract', 'include', NULL, 1), \
                    ('p', 'd', 'second', 'title_abstract', 'include', NULL, 1)",
            [],
        )?;
        let counts = prisma_screening_counts(&conn, "p")?;
        assert_eq!(counts.ta_excluded, 0);
        assert_eq!(counts.ta_included, 3);
        assert_eq!(counts.ft_not_retrieved, 0);
        assert_eq!(
            counts.ft_excluded_reasons,
            [("wrong_outcome".to_string(), 1)]
        );
        assert_eq!(counts.ft_included, 0);
        Ok(())
    }
}
