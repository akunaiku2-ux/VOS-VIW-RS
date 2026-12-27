//! Provider response cache storage (`res_cache_kv`, §22.4).
//!
//! This module owns only the key/value persistence and expiry. What the
//! value means — an envelope recording the provider, parser version,
//! retrieval time, HTTP status and payload integrity — is defined by the
//! caller in `res-corpus::enrich`, which keeps `res-db` free of any JSON
//! dependency. Keys are the caller's normalised request keys; a production
//! key looks like `openalex|v2|https://api.openalex.org/works?...`.
//!
//! Expired entries are deleted lazily on read (and in bulk by
//! [`cache_clear_expired`]) so a stale response can never masquerade as a
//! fresh one: the caller also sees `fetched_at_ms` inside the envelope and
//! can distinguish "data retrieved at T" from "analysis run at T" (§22.4).

use rusqlite::{Connection, params};

use crate::DbError;

/// Number of rows removed by [`cache_clear_expired`] / lazy expiry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    /// Entries deleted because their expiry had passed.
    pub expired_removed: usize,
}

/// Look up `key`. Returns `None` when the entry is absent or expired
/// (expired entries are deleted on the spot). `now_ms` uses the same epoch
/// basis as `expires_at_ms` values written by [`cache_put`].
pub fn cache_get(conn: &Connection, key: &str, now_ms: i64) -> Result<Option<String>, DbError> {
    let row = conn.query_row(
        "SELECT value_json, expires_at_ms FROM res_cache_kv WHERE key = ?1",
        params![key],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?)),
    );
    match row {
        Ok((_value, Some(expires))) if expires <= now_ms => {
            conn.execute("DELETE FROM res_cache_kv WHERE key = ?1", params![key])?;
            Ok(None)
        }
        Ok((value, _)) => Ok(Some(value)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(DbError::from(e)),
    }
}

/// Store `value` under `key`, replacing any previous entry.
/// `expires_at_ms = None` means the entry never expires on its own; the
/// caller-visible freshness fields live inside the value envelope.
pub fn cache_put(
    conn: &Connection,
    key: &str,
    value: &str,
    expires_at_ms: Option<i64>,
) -> Result<(), DbError> {
    conn.execute(
        "INSERT OR REPLACE INTO res_cache_kv (key, value_json, expires_at_ms) \
         VALUES (?1, ?2, ?3)",
        params![key, value, expires_at_ms],
    )?;
    Ok(())
}

/// Delete one entry (used after an integrity failure so the next fetch
/// repopulates it from the provider).
pub fn cache_delete(conn: &Connection, key: &str) -> Result<bool, DbError> {
    let removed = conn.execute("DELETE FROM res_cache_kv WHERE key = ?1", params![key])?;
    Ok(removed > 0)
}

/// Delete every entry whose expiry has passed and report how many were
/// removed.
pub fn cache_clear_expired(conn: &Connection, now_ms: i64) -> Result<CacheStats, DbError> {
    let removed = conn.execute(
        "DELETE FROM res_cache_kv WHERE expires_at_ms IS NOT NULL AND expires_at_ms <= ?1",
        params![now_ms],
    )?;
    Ok(CacheStats {
        expired_removed: removed,
    })
}

/// Number of entries currently stored (fresh or not).
pub fn cache_len(conn: &Connection) -> Result<i64, DbError> {
    conn.query_row("SELECT COUNT(*) FROM res_cache_kv", [], |r| r.get(0))
        .map_err(DbError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{migrate, open_in_memory};

    fn db() -> Result<Connection, DbError> {
        let mut conn = open_in_memory()?;
        migrate(&mut conn, 1)?;
        Ok(conn)
    }

    #[test]
    fn put_get_overwrite_and_delete() -> Result<(), DbError> {
        let conn = db()?;
        assert_eq!(cache_get(&conn, "k", 100)?, None);
        cache_put(&conn, "k", "v1", None)?;
        assert_eq!(cache_get(&conn, "k", 100)?, Some("v1".to_string()));
        cache_put(&conn, "k", "v2", Some(1_000))?;
        assert_eq!(cache_get(&conn, "k", 100)?, Some("v2".to_string()));
        assert_eq!(cache_len(&conn)?, 1);
        assert!(cache_delete(&conn, "k")?);
        assert!(!cache_delete(&conn, "k")?);
        assert_eq!(cache_get(&conn, "k", 100)?, None);
        Ok(())
    }

    #[test]
    fn expired_entries_are_removed_not_returned() -> Result<(), DbError> {
        let conn = db()?;
        cache_put(&conn, "old", "x", Some(500))?;
        cache_put(&conn, "fresh", "y", Some(1_500))?;
        cache_put(&conn, "forever", "z", None)?;
        assert_eq!(cache_get(&conn, "old", 499)?, Some("x".to_string()));
        // Boundary: expiry time itself is already stale.
        assert_eq!(cache_get(&conn, "old", 500)?, None);
        assert_eq!(cache_len(&conn)?, 2);
        let stats = cache_clear_expired(&conn, 2_000)?;
        assert_eq!(stats.expired_removed, 1);
        assert_eq!(cache_get(&conn, "forever", 2_000)?, Some("z".to_string()));
        assert_eq!(cache_len(&conn)?, 1);
        Ok(())
    }
}
