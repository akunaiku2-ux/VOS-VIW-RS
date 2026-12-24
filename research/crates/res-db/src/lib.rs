//! `res-db` — SQLite access for AGENT-RESEARCH.
//!
//! Bundled SQLite must be `>= 3.54.1` (RUSTSEC-2026-0459, RES-HC-07).
//! Schema DDL (`V001__research.sql`) arrives in milestone M1.

use rusqlite::Connection;
use thiserror::Error;

pub use rusqlite::Connection as SqliteConnection;

/// Minimum accepted SQLite runtime version (RUSTSEC-2026-0459).
pub const MIN_SQLITE_VERSION: (u32, u32, u32) = (3, 54, 1);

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
}

/// Open an in-memory database with foreign keys enforced.
pub fn open_in_memory() -> Result<Connection, DbError> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(conn)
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
