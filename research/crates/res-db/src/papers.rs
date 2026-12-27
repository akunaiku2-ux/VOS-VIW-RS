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
}
