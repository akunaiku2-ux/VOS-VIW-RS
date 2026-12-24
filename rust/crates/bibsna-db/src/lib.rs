//! `bibsna-db` — SQLite persistence (rusqlite bundled).
//!
//! Implements contract §10 (`docs/contracts/core-api-spec.md`):
//! [`BibSnaDb::open`] / [`BibSnaDb::open_in_memory`], `user_version`
//! migrations, per-connection pragmas (WAL, foreign keys, busy timeout,
//! synchronous), the `papers` table with a standalone FTS5 index maintained
//! by triggers, `sources_imported`, `dedup_audit_log`, and the settings /
//! thesaurus / cache / anonymization tables as schema. `integrity_check()`
//! reports findings without silently repairing anything. No secrets are
//! stored (master §4.12): there is deliberately no credential column.

use bibsna_model::{CancellationToken, PaperRecord, ResourceLimits};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Crate version (matches workspace release version).
pub const VERSION: &str = "1.0.0";

/// Current schema version, tracked through `PRAGMA user_version`.
pub const SCHEMA_VERSION: i32 = 1;

/// Errors from the persistence layer (contract `events-and-errors.md` §3).
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    /// The operation was cancelled through its [`CancellationToken`].
    #[error("cancelled")]
    Cancelled,
    /// An underlying SQLite error (messages never contain record content).
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The on-disk schema is newer than this build understands.
    #[error("schema migration required: found {found}, required {required}")]
    Migration {
        /// `user_version` found in the database.
        found: i32,
        /// `user_version` required by this build.
        required: i32,
    },
    /// A configured resource limit was exceeded.
    #[error("limit exceeded: {0}")]
    LimitExceeded(String),
    /// Caller supplied invalid input (e.g. an empty record id).
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

/// Result alias for database operations.
pub type Result<T> = std::result::Result<T, DbError>;

fn cancelled(token: &CancellationToken) -> Result<()> {
    if token.is_cancelled() {
        Err(DbError::Cancelled)
    } else {
        Ok(())
    }
}

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS projects (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS sources_imported (
    id INTEGER PRIMARY KEY,
    project_id INTEGER REFERENCES projects(id) ON DELETE CASCADE,
    source_database TEXT NOT NULL,
    format TEXT,
    record_count INTEGER NOT NULL DEFAULT 0,
    imported_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS papers (
    id TEXT PRIMARY KEY,
    project_id INTEGER REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT,
    abstract_text TEXT,
    publication_year INTEGER,
    publication_date TEXT,
    document_type TEXT,
    authors_json TEXT NOT NULL DEFAULT '[]',
    authors_text TEXT NOT NULL DEFAULT '',
    affiliations_json TEXT NOT NULL DEFAULT '[]',
    corresponding_author TEXT,
    source TEXT,
    publisher TEXT,
    volume TEXT,
    issue TEXT,
    pages TEXT,
    doi TEXT,
    issn TEXT,
    isbn TEXT,
    pmid TEXT,
    pmcid TEXT,
    openalex_id TEXT,
    scopus_eid TEXT,
    wos_id TEXT,
    dimensions_id TEXT,
    lens_id TEXT,
    extra_identifiers_json TEXT NOT NULL DEFAULT '{}',
    author_keywords_json TEXT NOT NULL DEFAULT '[]',
    index_keywords_json TEXT NOT NULL DEFAULT '[]',
    references_json TEXT NOT NULL DEFAULT '[]',
    cited_by_count INTEGER,
    language TEXT,
    countries_json TEXT NOT NULL DEFAULT '[]',
    funding_json TEXT NOT NULL DEFAULT '[]',
    url TEXT,
    source_database TEXT NOT NULL DEFAULT '',
    import_timestamp TEXT,
    raw_metadata_json TEXT
);
CREATE INDEX IF NOT EXISTS idx_papers_project ON papers(project_id);
CREATE INDEX IF NOT EXISTS idx_papers_doi ON papers(doi);
CREATE INDEX IF NOT EXISTS idx_papers_pmid ON papers(pmid);

CREATE VIRTUAL TABLE IF NOT EXISTS papers_fts USING fts5(
    title,
    abstract_text,
    authors
);

CREATE TRIGGER IF NOT EXISTS papers_ai
AFTER INSERT ON papers BEGIN
    INSERT INTO papers_fts(rowid, title, abstract_text, authors)
    VALUES (new.rowid, new.title, new.abstract_text, new.authors_text);
END;

CREATE TRIGGER IF NOT EXISTS papers_ad
AFTER DELETE ON papers BEGIN
    INSERT INTO papers_fts(papers_fts, rowid, title, abstract_text, authors)
    VALUES ('delete', old.rowid, old.title, old.abstract_text, old.authors_text);
END;

CREATE TRIGGER IF NOT EXISTS papers_au
AFTER UPDATE ON papers BEGIN
    INSERT INTO papers_fts(papers_fts, rowid, title, abstract_text, authors)
    VALUES ('delete', old.rowid, old.title, old.abstract_text, old.authors_text);
    INSERT INTO papers_fts(rowid, title, abstract_text, authors)
    VALUES (new.rowid, new.title, new.abstract_text, new.authors_text);
END;

CREATE TABLE IF NOT EXISTS dedup_audit_log (
    id INTEGER PRIMARY KEY,
    kept_id TEXT NOT NULL,
    dropped_id TEXT NOT NULL,
    reason TEXT,
    score REAL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS thesaurus_entries (
    label TEXT PRIMARY KEY,
    replace_by TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS stopwords_custom (
    word TEXT PRIMARY KEY
);

CREATE TABLE IF NOT EXISTS networks (
    id INTEGER PRIMARY KEY,
    project_id INTEGER REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    payload_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS openalex_query_cache (
    query_hash TEXT PRIMARY KEY,
    response_json TEXT NOT NULL,
    fetched_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS anonymize_map (
    project_id INTEGER REFERENCES projects(id) ON DELETE CASCADE,
    original TEXT NOT NULL,
    replacement TEXT NOT NULL,
    PRIMARY KEY (project_id, original)
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

/// One row of `dedup_audit_log`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DedupAuditEntry {
    pub id: i64,
    pub kept_id: String,
    pub dropped_id: String,
    pub reason: Option<String>,
    pub score: Option<f64>,
}

/// SQLite-backed project database (contract §10).
pub struct BibSnaDb {
    conn: Connection,
}

impl BibSnaDb {
    /// Open (creating if needed) the database at `path` and migrate it to
    /// [`SCHEMA_VERSION`]. Fails with [`DbError::Migration`] when the file
    /// carries a newer schema than this build understands.
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    /// Open a private in-memory database (tests, previews, self-check).
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )?;
        let found: i32 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if found > SCHEMA_VERSION {
            return Err(DbError::Migration {
                found,
                required: SCHEMA_VERSION,
            });
        }
        conn.execute_batch(SCHEMA_SQL)?;
        if found < SCHEMA_VERSION {
            conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))?;
        }
        Ok(Self { conn })
    }

    /// Schema version recorded in the database (`PRAGMA user_version`).
    pub fn schema_version(&self) -> Result<i32> {
        Ok(self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))?)
    }

    /// Whether the bundled SQLite was compiled with FTS5 support.
    pub fn fts5_available(&self) -> bool {
        self.conn
            .execute_batch(
                "CREATE VIRTUAL TABLE temp.bibsna_fts5_probe USING fts5(x);
                 DROP TABLE temp.bibsna_fts5_probe;",
            )
            .is_ok()
    }

    /// Run `PRAGMA integrity_check` and return every non-`ok` finding.
    /// An empty vector means the database passed. Nothing is repaired:
    /// callers decide what to do with the findings.
    pub fn integrity_check(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare("PRAGMA integrity_check")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut findings = Vec::new();
        for row in rows {
            let message = row?;
            if message != "ok" {
                findings.push(message);
            }
        }
        Ok(findings)
    }

    /// Create a project and return its row id.
    pub fn create_project(&self, name: &str) -> Result<i64> {
        if name.trim().is_empty() {
            return Err(DbError::InvalidInput(
                "project name must not be empty".to_string(),
            ));
        }
        self.conn
            .execute("INSERT INTO projects(name) VALUES (?1)", params![name])?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Insert or replace one paper. Replacing re-indexes FTS through the
    /// delete/insert triggers, so the previous title stops matching at once.
    pub fn insert_paper(&mut self, record: &PaperRecord, project_id: Option<i64>) -> Result<()> {
        let tx = self.conn.transaction()?;
        insert_one(&tx, record, project_id)?;
        tx.commit()?;
        Ok(())
    }

    /// Insert or replace many papers in one transaction. Exceeding
    /// `limits.max_records` fails before anything is written; cancellation
    /// rolls the whole batch back.
    pub fn insert_papers(
        &mut self,
        records: &[PaperRecord],
        project_id: Option<i64>,
        limits: &ResourceLimits,
        token: &CancellationToken,
    ) -> Result<usize> {
        limits
            .ensure_record_count(records.len())
            .map_err(|e| DbError::LimitExceeded(e.to_string()))?;
        let tx = self.conn.transaction()?;
        for record in records {
            cancelled(token)?;
            insert_one(&tx, record, project_id)?;
        }
        tx.commit()?;
        Ok(records.len())
    }

    /// Fetch one paper by stable id, if present.
    pub fn get_paper(&self, id: &str) -> Result<Option<PaperRecord>> {
        let found = self
            .conn
            .query_row(
                "SELECT id, title, abstract_text, publication_year, publication_date, \
                 document_type, authors_json, affiliations_json, corresponding_author, \
                 source, publisher, volume, issue, pages, doi, issn, isbn, pmid, pmcid, \
                 openalex_id, scopus_eid, wos_id, dimensions_id, lens_id, \
                 extra_identifiers_json, author_keywords_json, index_keywords_json, \
                 references_json, cited_by_count, language, countries_json, funding_json, \
                 url, source_database, import_timestamp, raw_metadata_json \
                 FROM papers WHERE id = ?1",
                params![id],
                row_to_record,
            )
            .optional()?;
        Ok(found)
    }

    /// Number of stored papers, optionally restricted to one project.
    pub fn paper_count(&self, project_id: Option<i64>) -> Result<usize> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM papers WHERE (?1 IS NULL OR project_id = ?1)",
            params![project_id],
            |row| row.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or(usize::MAX))
    }

    /// Phrase search over title/abstract/authors via FTS5, best matches
    /// first. The query is quoted as a single phrase (embedded quotes are
    /// escaped), so user input can never inject FTS5 operators.
    pub fn search_papers(
        &self,
        query: &str,
        limit: usize,
        token: &CancellationToken,
    ) -> Result<Vec<String>> {
        cancelled(token)?;
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Err(DbError::InvalidInput(
                "search query must not be empty".to_string(),
            ));
        }
        let phrase = format!("\"{}\"", trimmed.replace('"', "\"\""));
        let limit_i64 = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut stmt = self.conn.prepare(
            "SELECT p.id FROM papers_fts AS f \
             JOIN papers AS p ON p.rowid = f.rowid \
             WHERE papers_fts MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![phrase, limit_i64], |row| row.get::<_, String>(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        Ok(ids)
    }

    /// Record one import in `sources_imported`; returns the row id.
    pub fn record_source_import(
        &self,
        project_id: Option<i64>,
        source_database: &str,
        format: &str,
        record_count: usize,
    ) -> Result<i64> {
        let count = i64::try_from(record_count).unwrap_or(i64::MAX);
        self.conn.execute(
            "INSERT INTO sources_imported(project_id, source_database, format, record_count) \
             VALUES (?1, ?2, ?3, ?4)",
            params![project_id, source_database, format, count],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Append one dedup decision to the audit log; returns the row id.
    pub fn record_dedup_audit(
        &self,
        kept_id: &str,
        dropped_id: &str,
        reason: Option<&str>,
        score: Option<f64>,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO dedup_audit_log(kept_id, dropped_id, reason, score) \
             VALUES (?1, ?2, ?3, ?4)",
            params![kept_id, dropped_id, reason, score],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Dedup audit entries, oldest first, capped at `limit`.
    pub fn dedup_audit_entries(&self, limit: usize) -> Result<Vec<DedupAuditEntry>> {
        let limit_i64 = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut stmt = self.conn.prepare(
            "SELECT id, kept_id, dropped_id, reason, score \
             FROM dedup_audit_log ORDER BY id LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit_i64], |row| {
            Ok(DedupAuditEntry {
                id: row.get(0)?,
                kept_id: row.get(1)?,
                dropped_id: row.get(2)?,
                reason: row.get(3)?,
                score: row.get(4)?,
            })
        })?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?);
        }
        Ok(entries)
    }

    /// Store one application setting (never credentials — see module docs).
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO app_settings(key, value) VALUES (?1, ?2) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Read one application setting, if present.
    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT value FROM app_settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?)
    }
}

fn json<T: Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|e| DbError::InvalidInput(e.to_string()))
}

fn insert_one(conn: &Connection, record: &PaperRecord, project_id: Option<i64>) -> Result<()> {
    if record.id.trim().is_empty() {
        return Err(DbError::InvalidInput(
            "paper id must not be empty".to_string(),
        ));
    }
    let raw_metadata_json = record
        .raw_metadata
        .as_ref()
        .map(|value| value.to_string());
    conn.execute("DELETE FROM papers WHERE id = ?1", params![record.id])?;
    conn.execute(
        "INSERT INTO papers(id, project_id, title, abstract_text, publication_year, \
         publication_date, document_type, authors_json, authors_text, affiliations_json, \
         corresponding_author, source, publisher, volume, issue, pages, doi, issn, isbn, \
         pmid, pmcid, openalex_id, scopus_eid, wos_id, dimensions_id, lens_id, \
         extra_identifiers_json, author_keywords_json, index_keywords_json, references_json, \
         cited_by_count, language, countries_json, funding_json, url, source_database, \
         import_timestamp, raw_metadata_json) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, \
         ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, \
         ?33, ?34, ?35, ?36, ?37, ?38)",
        params![
            record.id,
            project_id,
            record.title,
            record.abstract_text,
            record.publication_year,
            record.publication_date,
            record.document_type,
            json(&record.authors)?,
            record.authors.join("; "),
            json(&record.affiliations)?,
            record.corresponding_author,
            record.source,
            record.publisher,
            record.volume,
            record.issue,
            record.pages,
            record.doi,
            record.issn,
            record.isbn,
            record.pmid,
            record.pmcid,
            record.openalex_id,
            record.scopus_eid,
            record.wos_id,
            record.dimensions_id,
            record.lens_id,
            json(&record.extra_identifiers)?,
            json(&record.author_keywords)?,
            json(&record.index_keywords)?,
            json(&record.references)?,
            record.cited_by_count,
            record.language,
            json(&record.countries)?,
            json(&record.funding)?,
            record.url,
            record.source_database,
            record.import_timestamp,
            raw_metadata_json,
        ],
    )?;
    Ok(())
}

fn parse_or_default<T>(text: &str) -> T
where
    T: serde::de::DeserializeOwned + Default,
{
    serde_json::from_str(text).unwrap_or_default()
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<PaperRecord> {
    let authors_json: String = row.get(6)?;
    let affiliations_json: String = row.get(7)?;
    let extra_json: String = row.get(25)?;
    let author_kw_json: String = row.get(26)?;
    let index_kw_json: String = row.get(27)?;
    let references_json: String = row.get(28)?;
    let countries_json: String = row.get(31)?;
    let funding_json: String = row.get(32)?;
    let raw_json: Option<String> = row.get(36)?;
    Ok(PaperRecord {
        id: row.get(0)?,
        title: row.get(1)?,
        abstract_text: row.get(2)?,
        publication_year: row.get(3)?,
        publication_date: row.get(4)?,
        document_type: row.get(5)?,
        authors: parse_or_default(&authors_json),
        affiliations: parse_or_default(&affiliations_json),
        corresponding_author: row.get(8)?,
        source: row.get(9)?,
        publisher: row.get(10)?,
        volume: row.get(11)?,
        issue: row.get(12)?,
        pages: row.get(13)?,
        doi: row.get(14)?,
        issn: row.get(15)?,
        isbn: row.get(16)?,
        pmid: row.get(17)?,
        pmcid: row.get(18)?,
        openalex_id: row.get(19)?,
        scopus_eid: row.get(20)?,
        wos_id: row.get(21)?,
        dimensions_id: row.get(22)?,
        lens_id: row.get(23)?,
        extra_identifiers: parse_or_default(&extra_json),
        author_keywords: parse_or_default(&author_kw_json),
        index_keywords: parse_or_default(&index_kw_json),
        references: parse_or_default(&references_json),
        cited_by_count: row.get(29)?,
        language: row.get(30)?,
        countries: parse_or_default(&countries_json),
        funding: parse_or_default(&funding_json),
        url: row.get(33)?,
        source_database: row.get(34)?,
        import_timestamp: row.get(35)?,
        raw_metadata: raw_json
            .as_deref()
            .and_then(|text| serde_json::from_str(text).ok()),
    })
}

/// Runtime SQLite version string of the bundled library. Returns `"0.0.0"`
/// instead of panicking when the query cannot run (self-check then simply
/// reports a failed gate).
pub fn sqlite_runtime_version() -> String {
    let Ok(conn) = Connection::open_in_memory() else {
        return "0.0.0".to_string();
    };
    conn.query_row("SELECT sqlite_version()", [], |row| {
        row.get::<_, String>(0)
    })
    .unwrap_or_else(|_| "0.0.0".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sample_paper(id: &str, title: &str) -> PaperRecord {
        let mut record = PaperRecord::new(id);
        record.title = Some(title.to_string());
        record.abstract_text = Some("A study of graph structures.".to_string());
        record.authors = vec!["Smith, Jane".to_string(), "Doe, Alan".to_string()];
        record.publication_year = Some(2024);
        record.doi = Some("10.1000/xyz".to_string());
        record.source_database = "scopus".to_string();
        record
    }

    fn temp_db_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "bibsna-db-test-{}-{tag}.sqlite3",
            std::process::id()
        ))
    }

    fn remove_db_files(path: &Path) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn sqlite_runtime_version_meets_requirement() {
        let version = sqlite_runtime_version();
        println!("SQLITE_VERSION={version}");
        let parts: Vec<u64> = version
            .split('.')
            .map(|p| {
                p.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
            })
            .map(|s| s.parse::<u64>().unwrap_or(0))
            .collect();
        assert!(parts.len() >= 2, "unparsable sqlite version: {version}");
        let meets = parts[0] > 3 || (parts[0] == 3 && parts[1] >= 54);
        assert!(meets, "bundled SQLite {version} < 3.54 (RUSTSEC-2026-0459)");
    }

    #[test]
    fn migration_persists_and_is_idempotent() {
        let path = temp_db_path("migrate");
        remove_db_files(&path);
        {
            let mut db = BibSnaDb::open(&path).expect("open");
            assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
            assert!(db.fts5_available(), "FTS5 must be compiled in");
            let project = db.create_project("demo").expect("project");
            db.insert_paper(&sample_paper("p1", "Neural Graphs"), Some(project))
                .expect("insert");
            assert!(db.integrity_check().expect("integrity").is_empty());
        }
        {
            // Reopen: user_version is already current, no migration error,
            // and the stored paper survives the restart.
            let db = BibSnaDb::open(&path).expect("reopen");
            assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
            let stored = db.get_paper("p1").expect("get").expect("present");
            assert_eq!(stored.title.as_deref(), Some("Neural Graphs"));
            assert_eq!(
                stored.authors,
                vec!["Smith, Jane".to_string(), "Doe, Alan".to_string()]
            );
            assert_eq!(stored.publication_year, Some(2024));
            assert_eq!(stored.doi.as_deref(), Some("10.1000/xyz"));
            assert_eq!(db.paper_count(None).expect("count"), 1);
        }
        remove_db_files(&path);
    }

    #[test]
    fn fts5_search_and_replace_reindex() {
        let mut db = BibSnaDb::open_in_memory().expect("open");
        let token = CancellationToken::new();
        db.insert_paper(&sample_paper("p1", "Neural Graphs"), None)
            .expect("insert p1");
        db.insert_paper(&sample_paper("p2", "Cooking Recipes"), None)
            .expect("insert p2");

        let hits = db.search_papers("neural", 10, &token).expect("search");
        assert_eq!(hits, vec!["p1".to_string()]);
        let author_hits = db.search_papers("Smith", 10, &token).expect("author search");
        assert_eq!(author_hits, vec!["p1".to_string(), "p2".to_string()]);

        // Replacing p1 re-indexes: the old title no longer matches,
        // the new one does, and the row count stays at two.
        db.insert_paper(&sample_paper("p1", "Quantum Fields"), None)
            .expect("replace p1");
        assert_eq!(db.paper_count(None).expect("count"), 2);
        assert!(
            db.search_papers("neural", 10, &token)
                .expect("search")
                .is_empty()
        );
        assert_eq!(
            db.search_papers("quantum", 10, &token).expect("search"),
            vec!["p1".to_string()]
        );
    }

    #[test]
    fn dedup_audit_and_sources_roundtrip() {
        let db = BibSnaDb::open_in_memory().expect("open");
        let project = db.create_project("demo").expect("project");
        let source_row = db
            .record_source_import(Some(project), "scopus", "ris", 42)
            .expect("source");
        assert!(source_row > 0);
        db.record_dedup_audit("p1", "p2", Some("title+year match"), Some(0.97))
            .expect("audit 1");
        db.record_dedup_audit("p1", "p3", None, None)
            .expect("audit 2");
        let entries = db.dedup_audit_entries(10).expect("entries");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].kept_id, "p1");
        assert_eq!(entries[0].dropped_id, "p2");
        assert_eq!(entries[0].score, Some(0.97));
        assert_eq!(entries[1].dropped_id, "p3");
        assert_eq!(entries[1].reason, None);
    }

    #[test]
    fn cancelled_batch_rolls_back() {
        let mut db = BibSnaDb::open_in_memory().expect("open");
        let token = CancellationToken::new();
        token.cancel();
        let records = vec![sample_paper("p1", "Neural Graphs")];
        let err = db
            .insert_papers(&records, None, &ResourceLimits::default(), &token)
            .expect_err("cancelled batch must fail");
        assert!(matches!(err, DbError::Cancelled), "{err:?}");
        assert_eq!(db.paper_count(None).expect("count"), 0);
    }

    #[test]
    fn record_limit_and_empty_id_rejected() {
        let mut db = BibSnaDb::open_in_memory().expect("open");
        let mut limits = ResourceLimits::default();
        limits.max_records = 1;
        let records = vec![
            sample_paper("p1", "One"),
            sample_paper("p2", "Two"),
        ];
        let err = db
            .insert_papers(&records, None, &limits, &CancellationToken::new())
            .expect_err("limit must fail");
        assert!(matches!(err, DbError::LimitExceeded(_)), "{err:?}");
        assert_eq!(db.paper_count(None).expect("count"), 0);

        let err = db
            .insert_paper(&PaperRecord::new(""), None)
            .expect_err("empty id must fail");
        assert!(matches!(err, DbError::InvalidInput(_)), "{err:?}");
        assert!(db.get_paper("missing").expect("get").is_none());
    }

    #[test]
    fn settings_roundtrip() {
        let db = BibSnaDb::open_in_memory().expect("open");
        db.set_setting("ui.locale", "id-ID").expect("set");
        db.set_setting("ui.locale", "en").expect("overwrite");
        assert_eq!(
            db.get_setting("ui.locale").expect("get").as_deref(),
            Some("en")
        );
        assert_eq!(db.get_setting("absent").expect("get"), None);
    }
}
