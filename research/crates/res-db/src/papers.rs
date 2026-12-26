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
