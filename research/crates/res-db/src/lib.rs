//! `res-db` — SQLite access for AGENT-RESEARCH.
//!
//! * Bundled SQLite must be `>= 3.54.1` (RUSTSEC-2026-0459, RES-HC-07).
//! * Schema: `migrations/V001__research.sql`, byte-for-byte from the master
//!   prompt §6, plus `V002__studio_and_extras.sql` from the v1.1 addendum.
//!   Applied idempotently; each SHA-256 is recorded in `schema_migrations`
//!   and a later mismatch is rejected (tamper detection).

use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use thiserror::Error;

pub use rusqlite::Connection as SqliteConnection;

/// Minimum accepted SQLite runtime version (RUSTSEC-2026-0459).
pub const MIN_SQLITE_VERSION: (u32, u32, u32) = (3, 54, 1);

/// Schema version 1 DDL, embedded at compile time.
pub const V001_SQL: &str = include_str!("../migrations/V001__research.sql");

/// Schema version 2 DDL (v1.1 addendum: Chart Studio + extras), embedded.
pub const V002_SQL: &str = include_str!("../migrations/V002__studio_and_extras.sql");

/// Maximum auto-checkpoints retained per project (X-12).
pub const MAX_CHECKPOINTS_PER_PROJECT: i64 = 5;

/// Highest schema version applied by [`migrate`].
pub const CURRENT_SCHEMA_VERSION: i64 = 2;

/// Database-layer errors.
#[derive(Debug, Error)]
pub enum DbError {
    /// Underlying rusqlite failure.
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The linked SQLite is older than [`MIN_SQLITE_VERSION`].
    #[error("SQLite {found} is older than required 3.54.1 (RUSTSEC-2026-0459)")]
    SqliteTooOld {
        /// Version string reported by the runtime.
        found: String,
    },
    /// A recorded migration checksum differs from the embedded DDL.
    #[error("migration {version} checksum mismatch (schema was modified)")]
    MigrationChecksum {
        /// Migration version whose checksum differs.
        version: i64,
    },
    /// A caller-supplied value failed validation before reaching SQLite.
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

pub mod backup;
pub mod cache;
pub mod papers;
pub mod studio;
pub mod watch;

/// Open an in-memory database with the research pragmas applied.
pub fn open_in_memory() -> Result<Connection, DbError> {
    let conn = Connection::open_in_memory()?;
    apply_pragmas(&conn)?;
    Ok(conn)
}

/// Open (or create) a file database in WAL mode with the research pragmas.
pub fn open_file(path: &std::path::Path) -> Result<Connection, DbError> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    apply_pragmas(&conn)?;
    Ok(conn)
}

/// Pragmas required by master prompt §6 (WAL is set by [`open_file`]).
pub fn apply_pragmas(conn: &Connection) -> Result<(), DbError> {
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "busy_timeout", 5000)?;
    conn.pragma_update(None, "secure_delete", "ON")?;
    Ok(())
}

/// Read the runtime SQLite version string, e.g. `"3.54.1"`.
pub fn sqlite_version(conn: &Connection) -> Result<String, DbError> {
    conn.query_row("SELECT sqlite_version()", [], |row| row.get::<_, String>(0))
        .map_err(DbError::from)
}

/// Parse `"major.minor[.patch]"`; returns `None` for malformed input.
pub fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = match parts.next() {
        Some(p) => p.parse().ok()?,
        None => 0,
    };
    Some((major, minor, patch))
}

/// Verify the runtime SQLite meets [`MIN_SQLITE_VERSION`]; returns the version string.
pub fn check_sqlite_version(conn: &Connection) -> Result<String, DbError> {
    let found = sqlite_version(conn)?;
    match parse_version(&found) {
        Some(version) if version >= MIN_SQLITE_VERSION => Ok(found),
        _ => Err(DbError::SqliteTooOld { found }),
    }
}

/// SHA-256 of `bytes` as lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Apply all embedded migrations inside one transaction.
///
/// Returns the highest applied schema version. Re-running is a no-op.
/// `now_ms` is the wall-clock timestamp recorded in `applied_at_ms`.
pub fn migrate(conn: &mut Connection, now_ms: i64) -> Result<i64, DbError> {
    let tx = conn.transaction()?;
    // Every migration is written with IF NOT EXISTS, so re-execution is safe.
    let migrations: [(i64, &str, &str); 2] = [
        (1, "research", V001_SQL),
        (2, "studio_and_extras", V002_SQL),
    ];
    for (version, name, sql) in migrations {
        tx.execute_batch(sql)?;
        let checksum = sha256_hex(sql.as_bytes());
        let recorded: Option<String> = tx
            .query_row(
                "SELECT checksum_sha256 FROM schema_migrations WHERE version = ?1",
                rusqlite::params![version],
                |row| row.get(0),
            )
            .optional()?;
        match recorded {
            Some(existing) if existing != checksum => {
                return Err(DbError::MigrationChecksum { version });
            }
            Some(_) => {}
            None => {
                tx.execute(
                    "INSERT INTO schema_migrations (version, name, checksum_sha256, applied_at_ms) \
                     VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![version, name, checksum, now_ms],
                )?;
            }
        }
    }
    let version: i64 = tx.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    tx.commit()?;
    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_TABLES: [&str; 29] = [
        "schema_migrations",
        "res_projects",
        "res_papers",
        "watched_seeds",
        "watched_alerts",
        "exclusion_reasons",
        "screening_highlights",
        "screening_decisions",
        "screening_audit_log",
        "prisma_overrides",
        "extraction_schema",
        "extraction_values",
        "appraisal_assessments",
        "meta_datasets",
        "qual_codes",
        "qual_segments",
        "disambiguation_rules",
        "saved_search_queries",
        "res_cache_kv",
        "studio_datasets",
        "chart_recipes",
        "venue_watchlists",
        "venue_watchlist_entries",
        "data_health_reports",
        "analysis_snapshots",
        "pipeline_recipes",
        "bilingual_aliases",
        "qual_joint_displays",
        "undo_checkpoints",
    ];

    fn migrated() -> Connection {
        let mut conn = open_in_memory().expect("open");
        migrate(&mut conn, 1_700_000_000_000).expect("migrate");
        conn
    }

    #[test]
    fn parses_versions() {
        assert_eq!(parse_version("3.54.1"), Some((3, 54, 1)));
        assert_eq!(parse_version("3.54"), Some((3, 54, 0)));
        assert_eq!(parse_version("three"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn version_ordering_gate() {
        assert!((3, 54, 1) >= MIN_SQLITE_VERSION);
        assert!((3, 53, 9) < MIN_SQLITE_VERSION);
    }

    #[test]
    fn bundled_sqlite_meets_requirement() {
        let conn = open_in_memory().expect("open");
        let version = check_sqlite_version(&conn).expect("bundled sqlite >= 3.54.1");
        assert!(version.starts_with("3."));
    }

    #[test]
    fn foreign_keys_are_enforced() {
        let conn = open_in_memory().expect("open");
        let on: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .expect("pragma");
        assert_eq!(on, 1);
    }

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn migration_creates_all_tables() {
        let conn = migrated();
        let mut stmt = conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            )
            .expect("prepare");
        let mut names: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .expect("query")
            .map(|r| r.expect("row"))
            .collect();
        names.sort();
        let mut expected = EXPECTED_TABLES.map(str::to_string).to_vec();
        expected.sort();
        assert_eq!(names, expected);
    }

    #[test]
    fn migration_is_idempotent_and_recorded_once() {
        let mut conn = migrated();
        let version = migrate(&mut conn, 1).expect("second run");
        assert_eq!(version, CURRENT_SCHEMA_VERSION);
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
            .expect("count");
        assert_eq!(rows, 2);
    }

    #[test]
    fn tampered_checksum_is_rejected() {
        let mut conn = migrated();
        conn.execute(
            "UPDATE schema_migrations SET checksum_sha256 = 'deadbeef' WHERE version = 1",
            [],
        )
        .expect("tamper");
        let err = migrate(&mut conn, 2).expect_err("must reject");
        assert!(matches!(err, DbError::MigrationChecksum { version: 1 }));
    }

    #[test]
    fn deleting_project_cascades_to_papers() {
        let conn = migrated();
        conn.execute(
            "INSERT INTO res_projects (id, title, created_at_ms, updated_at_ms) VALUES ('p', 'T', 0, 0)",
            [],
        )
        .expect("project");
        conn.execute(
            "INSERT INTO res_papers (id, project_id, source_db, title, imported_at_ms) \
             VALUES ('a', 'p', 'manual', 'Paper', 0)",
            [],
        )
        .expect("paper");
        conn.execute("DELETE FROM res_projects WHERE id = 'p'", [])
            .expect("delete");
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM res_papers", [], |r| r.get(0))
            .expect("count");
        assert_eq!(left, 0);
    }

    #[test]
    fn check_constraints_reject_invalid_enums() {
        let conn = migrated();
        conn.execute(
            "INSERT INTO res_projects (id, title, created_at_ms, updated_at_ms) VALUES ('p', 'T', 0, 0)",
            [],
        )
        .expect("project");
        let bad = conn.execute(
            "INSERT INTO res_papers (id, project_id, source_db, title, imported_at_ms, oa_status) \
             VALUES ('a', 'p', 'manual', 'Paper', 0, 'platinum')",
            [],
        );
        assert!(bad.is_err(), "oa_status CHECK must reject unknown value");
    }
}
