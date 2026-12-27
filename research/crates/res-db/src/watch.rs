//! T1-08 persistence for update watches (`watched_seeds`, `watched_alerts`).
//!
//! Fetching the latest items from OpenAlex is the caller's job (RES-HC-11);
//! this module stores the watch definition, diffs nothing by itself, and
//! records the items the caller found. Everything runs locally.

use crate::{DbError, sha256_hex};
use rusqlite::{Connection, OptionalExtension, params};

/// Allowed `watched_seeds.kind` values (master prompt §6).
pub const WATCH_KINDS: [&str; 3] = ["paper", "author", "query_oql"];

/// One watch as stored in `watched_seeds`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchRecord {
    /// Deterministic watch identifier.
    pub id: String,
    /// Owning project.
    pub project_id: String,
    /// One of [`WATCH_KINDS`].
    pub kind: String,
    /// DOI, OpenAlex ID, or OQL query.
    pub identifier: String,
    /// Human-readable label.
    pub label: String,
    /// Number of alert items recorded so far.
    pub last_known_count: i64,
    /// Time of the last check, when any.
    pub last_checked_at_ms: Option<i64>,
    /// Error of the last check, when it failed.
    pub last_error: Option<String>,
}

/// One item found by the caller, to be stored as an alert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertItem {
    /// OpenAlex work identifier (unique per watch).
    pub openalex_id: String,
    /// Title of the item.
    pub title: String,
    /// Publication date as text, when known.
    pub pub_date: Option<String>,
    /// Short author summary, when known.
    pub authors_summary: Option<String>,
}

fn short_hash(parts: &[&str]) -> String {
    let joined = parts.join("\u{1f}");
    sha256_hex(joined.as_bytes())[..16].to_string()
}

/// Store a watch for `project_id`. Adding the same definition twice returns the
/// existing identifier and changes nothing.
pub fn add_watch(
    conn: &Connection,
    project_id: &str,
    kind: &str,
    identifier: &str,
    label: &str,
    now_ms: i64,
) -> Result<String, DbError> {
    if !WATCH_KINDS.contains(&kind) {
        return Err(DbError::InvalidInput(format!("unknown watch kind {kind}")));
    }
    if identifier.trim().is_empty() {
        return Err(DbError::InvalidInput("watch identifier is empty".into()));
    }
    let id = format!("w-{}", short_hash(&[project_id, kind, identifier]));
    conn.execute(
        "INSERT OR IGNORE INTO watched_seeds \
         (id, project_id, kind, identifier, label, created_at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, project_id, kind, identifier, label, now_ms],
    )?;
    Ok(id)
}

/// All watches of a project, ordered by identifier.
pub fn list_watches(conn: &Connection, project_id: &str) -> Result<Vec<WatchRecord>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, kind, identifier, label, last_known_count, \
         last_checked_at_ms, last_error FROM watched_seeds \
         WHERE project_id = ?1 ORDER BY identifier, id",
    )?;
    let rows = stmt.query_map(params![project_id], |r| {
        Ok(WatchRecord {
            id: r.get(0)?,
            project_id: r.get(1)?,
            kind: r.get(2)?,
            identifier: r.get(3)?,
            label: r.get(4)?,
            last_known_count: r.get(5)?,
            last_checked_at_ms: r.get(6)?,
            last_error: r.get(7)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

/// One watch by id, or `None` when it does not exist.
pub fn get_watch(conn: &Connection, watch_id: &str) -> Result<Option<WatchRecord>, DbError> {
    conn.query_row(
        "SELECT id, project_id, kind, identifier, label, last_known_count, \
         last_checked_at_ms, last_error FROM watched_seeds WHERE id = ?1",
        params![watch_id],
        |r| {
            Ok(WatchRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                kind: r.get(2)?,
                identifier: r.get(3)?,
                label: r.get(4)?,
                last_known_count: r.get(5)?,
                last_checked_at_ms: r.get(6)?,
                last_error: r.get(7)?,
            })
        },
    )
    .optional()
    .map_err(DbError::from)
}

fn ensure_watch_exists(conn: &Connection, watch_id: &str) -> Result<(), DbError> {
    let found: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM watched_seeds WHERE id = ?1",
            params![watch_id],
            |r| r.get(0),
        )
        .optional()?;
    match found {
        Some(_) => Ok(()),
        None => Err(DbError::InvalidInput(format!("unknown watch {watch_id}"))),
    }
}

/// Store the items found by a successful check, in one transaction.
///
/// Only items not yet stored are inserted (`UNIQUE (watch_id, new_openalex_id)`).
/// Returns how many items were new. Updates the check time and clears any
/// previous error.
pub fn record_check(
    conn: &mut Connection,
    watch_id: &str,
    fetched: &[AlertItem],
    now_ms: i64,
) -> Result<usize, DbError> {
    ensure_watch_exists(conn, watch_id)?;
    let tx = conn.transaction()?;
    let mut new_items: usize = 0;
    for item in fetched {
        let alert_id = format!("a-{}", short_hash(&[watch_id, item.openalex_id.as_str()]));
        let inserted = tx.execute(
            "INSERT OR IGNORE INTO watched_alerts \
             (id, watch_id, new_openalex_id, title, pub_date, authors_summary, is_read, detected_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
            params![
                alert_id,
                watch_id,
                item.openalex_id,
                item.title,
                item.pub_date,
                item.authors_summary,
                now_ms
            ],
        )?;
        new_items += inserted;
    }
    tx.execute(
        "UPDATE watched_seeds SET last_checked_at_ms = ?1, last_error = NULL, \
         last_known_count = last_known_count + ?2 WHERE id = ?3",
        params![now_ms, new_items as i64, watch_id],
    )?;
    tx.commit()?;
    Ok(new_items)
}

/// Record a failed check without touching the stored alerts.
pub fn record_error(
    conn: &Connection,
    watch_id: &str,
    message: &str,
    now_ms: i64,
) -> Result<(), DbError> {
    ensure_watch_exists(conn, watch_id)?;
    conn.execute(
        "UPDATE watched_seeds SET last_checked_at_ms = ?1, last_error = ?2 WHERE id = ?3",
        params![now_ms, message, watch_id],
    )?;
    Ok(())
}

/// Unread alerts of a watch, ordered by OpenAlex identifier.
pub fn unread_alerts(conn: &Connection, watch_id: &str) -> Result<Vec<AlertItem>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT new_openalex_id, title, pub_date, authors_summary FROM watched_alerts \
         WHERE watch_id = ?1 AND is_read = 0 ORDER BY new_openalex_id",
    )?;
    let rows = stmt.query_map(params![watch_id], |r| {
        Ok(AlertItem {
            openalex_id: r.get(0)?,
            title: r.get(1)?,
            pub_date: r.get(2)?,
            authors_summary: r.get(3)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{migrate, open_in_memory};

    fn db() -> Connection {
        let mut conn = open_in_memory().expect("open");
        migrate(&mut conn, 0).expect("migrate");
        conn.execute(
            "INSERT INTO res_projects (id, title, created_at_ms, updated_at_ms) \
             VALUES ('p', 'Test', 0, 0)",
            [],
        )
        .expect("project");
        conn
    }

    fn item(id: &str) -> AlertItem {
        AlertItem {
            openalex_id: id.to_string(),
            title: format!("Title {id}"),
            pub_date: Some("2026-01-01".into()),
            authors_summary: None,
        }
    }

    #[test]
    fn add_watch_is_idempotent_and_validates_kind() -> Result<(), DbError> {
        let conn = db();
        let a = add_watch(&conn, "p", "paper", "10.1/x", "Seed", 1)?;
        let b = add_watch(&conn, "p", "paper", "10.1/x", "Seed", 2)?;
        assert_eq!(a, b);
        assert_eq!(list_watches(&conn, "p")?.len(), 1);
        assert!(add_watch(&conn, "p", "bogus", "x", "x", 1).is_err());
        assert!(add_watch(&conn, "p", "author", "  ", "x", 1).is_err());
        Ok(())
    }

    #[test]
    fn get_watch_roundtrip() -> Result<(), DbError> {
        let conn = db();
        assert_eq!(get_watch(&conn, "w-missing")?, None);
        let id = add_watch(&conn, "p", "paper", "W42", "Seed", 5)?;
        let got = get_watch(&conn, &id)?.expect("watch exists");
        assert_eq!(got.id, id);
        assert_eq!(got.project_id, "p");
        assert_eq!(got.kind, "paper");
        assert_eq!(got.identifier, "W42");
        assert_eq!(got.last_checked_at_ms, None);
        Ok(())
    }

    #[test]
    fn record_check_stores_only_new_items() -> Result<(), DbError> {
        let mut conn = db();
        let w = add_watch(&conn, "p", "author", "A123", "Author", 1)?;
        assert_eq!(
            record_check(&mut conn, &w, &[item("W1"), item("W2")], 10)?,
            2
        );
        assert_eq!(
            record_check(&mut conn, &w, &[item("W2"), item("W3")], 20)?,
            1
        );
        let alerts = unread_alerts(&conn, &w)?;
        let ids: Vec<&str> = alerts.iter().map(|a| a.openalex_id.as_str()).collect();
        assert_eq!(ids, ["W1", "W2", "W3"]);
        let rec = &list_watches(&conn, "p")?[0];
        assert_eq!(rec.last_known_count, 3);
        assert_eq!(rec.last_checked_at_ms, Some(20));
        Ok(())
    }

    #[test]
    fn errors_are_recorded_and_cleared_by_next_success() -> Result<(), DbError> {
        let mut conn = db();
        let w = add_watch(&conn, "p", "query_oql", "title.search:x", "Q", 1)?;
        record_error(&conn, &w, "timeout", 5)?;
        assert_eq!(
            list_watches(&conn, "p")?[0].last_error.as_deref(),
            Some("timeout")
        );
        record_check(&mut conn, &w, &[], 6)?;
        let rec = &list_watches(&conn, "p")?[0];
        assert_eq!(rec.last_error, None);
        assert_eq!(rec.last_checked_at_ms, Some(6));
        Ok(())
    }

    #[test]
    fn unknown_watch_is_rejected() {
        let mut conn = db();
        assert!(record_check(&mut conn, "missing", &[item("W1")], 1).is_err());
        assert!(record_error(&conn, "missing", "x", 1).is_err());
    }
}
