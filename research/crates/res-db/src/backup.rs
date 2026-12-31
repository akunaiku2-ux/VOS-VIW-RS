//! Master prompt §20.4: consistent backup, verification, restore, and
//! neutral-format project export.
//!
//! Backups are made with `VACUUM INTO`, which produces a single
//! self-contained consistent snapshot while the live database keeps running
//! in WAL mode — operators must never copy the live `.db`/`-wal`/`-shm`
//! files by hand. Verification re-opens the file read-only and reports
//! integrity, schema version, per-table row counts, and a SHA-256 of the
//! file bytes. Restore copies table contents from a verified backup into
//! the current database in one transaction (the live file and its WAL are
//! never swapped under an open connection), after checking that the
//! backup's schema version and table/column layout match exactly.
//!
//! An incomplete migration is detectable two ways: [`super::migrate`]
//! records the schema version and checksum in the same transaction as the
//! DDL, so a half-applied migration leaves version 0 (or a checksum
//! mismatch error on the next open); and [`verify_backup`] reports
//! `schema_version: 0` for files without a completed migration record,
////! which [`restore_from`] refuses.

use crate::DbError;
use crate::papers::json_escape;
use crate::sha256_hex;
use rusqlite::{Connection, params};
use std::path::Path;

/// Verification result for one backup file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupInfo {
    /// Backup file path, as supplied.
    pub path: String,
    /// `PRAGMA integrity_check` returned `ok`.
    pub integrity_ok: bool,
    /// Highest recorded schema version (0 when no migration completed).
    pub schema_version: i64,
    /// SHA-256 (lowercase hex) of the file bytes at verification time.
    pub sha256: String,
    /// User tables present in the file, with row counts, sorted by name.
    pub tables: Vec<(String, i64)>,
}

/// Outcome of a successful restore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreReport {
    /// Schema version of the restored backup (matches the database).
    pub schema_version: i64,
    /// Total rows copied across all tables.
    pub rows_restored: i64,
    /// `PRAGMA integrity_check` on the database after the restore.
    pub integrity_ok: bool,
}

fn sql_literal(text: &str) -> String {
    text.replace('\'', "''")
}

fn ident_ok(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn quoted_ident(name: &str) -> Result<String, DbError> {
    if ident_ok(name) {
        Ok(format!("\"{name}\""))
    } else {
        Err(DbError::InvalidInput(format!("unsafe table name '{name}'")))
    }
}

/// Names of user tables in `conn` under `schema` (`main` by default),
/// sorted; `sqlite_%` internal tables are excluded.
fn user_tables(conn: &Connection, schema: &str) -> Result<Vec<String>, DbError> {
    let sql = format!(
        "SELECT name FROM {schema}.sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Column names of `schema.table` in definition order.
fn columns(conn: &Connection, schema: &str, table: &str) -> Result<Vec<String>, DbError> {
    if !ident_ok(schema) || !ident_ok(table) {
        return Err(DbError::InvalidInput(format!(
            "unsafe table reference '{schema}.{table}'"
        )));
    }
    let mut stmt = conn.prepare(&format!("PRAGMA {schema}.table_info({table})"))?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(1))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Highest recorded schema version in `conn` (0 when none completed).
fn schema_version_of(conn: &Connection, schema: &str) -> Result<i64, DbError> {
    if !user_tables(conn, schema)?
        .iter()
        .any(|t| t == "schema_migrations")
    {
        return Ok(0);
    }
    let version: i64 = conn.query_row(
        &format!("SELECT COALESCE(MAX(version), 0) FROM {schema}.schema_migrations"),
        [],
        |r| r.get(0),
    )?;
    Ok(version)
}

/// Create a consistent backup of `conn` at `path` via `VACUUM INTO`.
/// The target must not exist yet (choose a fresh timestamped name); the
/// result is one self-contained file needing no `-wal`/`-shm` sidecars.
pub fn backup_to(conn: &Connection, path: &Path) -> Result<(), DbError> {
    if path.exists() {
        return Err(DbError::InvalidInput(format!(
            "backup target already exists: {} (choose a fresh path)",
            path.display()
        )));
    }
    let literal = sql_literal(&path.to_string_lossy());
    conn.execute_batch(&format!("VACUUM INTO '{literal}'"))?;
    Ok(())
}

/// Flush the WAL into the main database file (`wal_checkpoint(TRUNCATE)`).
/// Returns the number of frames remaining in the WAL (0 when fully
/// flushed). Safe to call before closing the application or copying
/// diagnostics; on non-WAL databases (where SQLite reports -1 frames)
/// this is a no-op returning 0.
pub fn checkpoint_wal(conn: &Connection) -> Result<i64, DbError> {
    let mode: String = conn.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
    if mode != "wal" {
        return Ok(0);
    }
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
        r.get::<_, i64>(1)
    })
    .map_err(DbError::from)
}

/// Verify a backup file: read-only open, integrity check, recorded schema
/// version, per-table row counts, and SHA-256 of the file bytes. A file
/// that is not a readable SQLite database is an error; a readable database
/// whose integrity check fails returns `integrity_ok: false`.
pub fn verify_backup(path: &Path) -> Result<BackupInfo, DbError> {
    let bytes = std::fs::read(path).map_err(|e| {
        DbError::InvalidInput(format!("cannot read backup {}: {e}", path.display()))
    })?;
    let sha256 = sha256_hex(&bytes);
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let integrity: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    let mut tables = Vec::new();
    for table in user_tables(&conn, "main")? {
        let count: i64 = conn.query_row(
            &format!("SELECT COUNT(*) FROM {}", quoted_ident(&table)?),
            [],
            |r| r.get(0),
        )?;
        tables.push((table, count));
    }
    Ok(BackupInfo {
        path: path.display().to_string(),
        integrity_ok: integrity == "ok",
        schema_version: schema_version_of(&conn, "main")?,
        sha256,
        tables,
    })
}

/// Restore the contents of a verified backup into `conn`.
///
/// Refuses backups whose integrity check fails, whose schema version does
/// not match the database, or whose table/column layout differs. The copy
/// runs in one transaction with foreign keys temporarily off (restored
/// afterwards); `schema_migrations` itself is never overwritten. On any
/// error the destination is left unchanged.
pub fn restore_from(conn: &mut Connection, path: &Path) -> Result<RestoreReport, DbError> {
    let info = verify_backup(path)?;
    if !info.integrity_ok {
        return Err(DbError::InvalidInput(
            "backup integrity check failed; refusing to restore".into(),
        ));
    }
    let dst_version = schema_version_of(conn, "main")?;
    if info.schema_version != dst_version {
        return Err(DbError::InvalidInput(format!(
            "backup schema version {} does not match database version {dst_version}",
            info.schema_version
        )));
    }
    let src_tables: Vec<String> = info.tables.iter().map(|(t, _)| t.clone()).collect();
    let dst_tables = user_tables(conn, "main")?;
    if src_tables != dst_tables {
        return Err(DbError::InvalidInput(
            "backup table layout does not match database".into(),
        ));
    }
    let literal = sql_literal(&path.to_string_lossy());
    conn.execute_batch(&format!("ATTACH DATABASE '{literal}' AS restore_src"))?;
    let outcome = restore_attached(conn, dst_version);
    let _ = conn.execute_batch("DETACH DATABASE restore_src");
    conn.pragma_update(None, "foreign_keys", "ON")?;
    outcome
}

fn restore_attached(conn: &mut Connection, version: i64) -> Result<RestoreReport, DbError> {
    let tables = user_tables(conn, "main")?;
    for table in &tables {
        if columns(conn, "main", table)? != columns(conn, "restore_src", table)? {
            return Err(DbError::InvalidInput(format!(
                "column layout mismatch for table '{table}'"
            )));
        }
    }
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    let tx = conn.transaction()?;
    let mut rows_restored: i64 = 0;
    for table in &tables {
        if table == "schema_migrations" {
            continue;
        }
        let ident = quoted_ident(table)?;
        tx.execute(&format!("DELETE FROM main.{ident}"), [])?;
        tx.execute(
            &format!("INSERT INTO main.{ident} SELECT * FROM restore_src.{ident}"),
            [],
        )?;
        rows_restored += tx.changes() as i64;
    }
    tx.commit()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    let fk_violations = {
        let mut stmt = conn.prepare("PRAGMA foreign_key_check")?;
        let mut rows = stmt.query([])?;
        let mut count: i64 = 0;
        while rows.next()?.is_some() {
            count += 1;
        }
        count
    };
    if fk_violations != 0 {
        return Err(DbError::InvalidInput(
            "restore left foreign key violations".into(),
        ));
    }
    let integrity: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    Ok(RestoreReport {
        schema_version: version,
        rows_restored,
        integrity_ok: integrity == "ok",
    })
}

/// JSON encoding of one SQLite value. Blobs become `{"blob_hex": "..."}`;
/// non-finite reals become `null` (JSON has no representation for them).
fn value_json(value: &rusqlite::types::Value) -> String {
    match value {
        rusqlite::types::Value::Null => "null".to_string(),
        rusqlite::types::Value::Integer(n) => n.to_string(),
        rusqlite::types::Value::Real(f) => {
            if f.is_finite() {
                format!("{f}")
            } else {
                "null".to_string()
            }
        }
        rusqlite::types::Value::Text(s) => format!("\"{}\"", json_escape(s)),
        rusqlite::types::Value::Blob(b) => {
            let mut hex = String::with_capacity(b.len() * 2);
            for byte in b {
                hex.push_str(&format!("{byte:02x}"));
            }
            format!("{{\"blob_hex\":\"{hex}\"}}")
        }
    }
}

/// Dump rows of `table` matching `where_sql` (which must reference `?1`)
/// as a JSON array of objects.
fn dump_table(
    conn: &Connection,
    table: &str,
    where_sql: &str,
    key: &str,
) -> Result<String, DbError> {
    let ident = quoted_ident(table)?;
    let mut stmt = conn.prepare(&format!("SELECT * FROM {ident} WHERE {where_sql}"))?;
    let names: Vec<String> = stmt.column_names().map(str::to_string).collect();
    let mut rows = stmt.query(params![key])?;
    let mut out = String::from("[");
    let mut first_row = true;
    while let Some(row) = rows.next()? {
        if !first_row {
            out.push(',');
        }
        first_row = false;
        out.push('{');
        for (i, name) in names.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let value: rusqlite::types::Value = row.get(i)?;
            out.push_str(&format!("\"{}\":{}", json_escape(name), value_json(&value)));
        }
        out.push('}');
    }
    out.push(']');
    Ok(out)
}

/// Dump rows of `table` belonging to `project_id` as a JSON array string
/// (same generic shape as [`export_project_neutral`] tables). Used by the
/// reproducibility-package assembly (T2-10) to emit per-file payloads.
pub fn dump_project_table(
    conn: &Connection,
    table: &str,
    project_id: &str,
) -> Result<String, DbError> {
    dump_table(conn, table, "\"project_id\" = ?1", project_id)
}

/// Dump rows of `table` matching a custom single-parameter `WHERE` clause
/// (`?1` binds `key`) as a JSON array string.
pub fn dump_table_where(
    conn: &Connection,
    table: &str,
    where_sql: &str,
    key: &str,
) -> Result<String, DbError> {
    dump_table(conn, table, where_sql, key)
}

/// Export one project to neutral JSON: the project row plus every table
/// carrying a `project_id` column, dumped generically from the live schema
/// so the export stays valid across migrations. Format version 1.
pub fn export_project_neutral(
    conn: &Connection,
    project_id: &str,
    now_ms: i64,
) -> Result<String, DbError> {
    let mut tables_json = String::from("{\"res_projects\":");
    tables_json.push_str(&dump_table(
        conn,
        "res_projects",
        "\"id\" = ?1",
        project_id,
    )?);
    for table in user_tables(conn, "main")? {
        if table == "res_projects" || table == "schema_migrations" {
            continue;
        }
        if !columns(conn, "main", &table)?
            .iter()
            .any(|c| c == "project_id")
        {
            continue;
        }
        tables_json.push(',');
        tables_json.push_str(&format!(
            "\"{}\":{}",
            json_escape(&table),
            dump_table(conn, &table, "\"project_id\" = ?1", project_id)?
        ));
    }
    tables_json.push('}');
    Ok(format!(
        "{{\"format\":\"vos-research-neutral-export\",\"format_version\":1,\
         \"project_id\":\"{}\",\"exported_at_ms\":{now_ms},\
         \"schema_version\":{},\"tables\":{tables_json}}}",
        json_escape(project_id),
        schema_version_of(conn, "main")?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::papers::{PaperRow, ensure_project, insert_paper};

    fn migrated() -> Connection {
        let mut conn = crate::open_in_memory().expect("open");
        crate::migrate(&mut conn, 1_700_000_000_000).expect("migrate");
        conn
    }

    fn seeded_conn() -> Connection {
        let conn = migrated();
        ensure_project(&conn, "p1", "Project One", 1).expect("project");
        insert_paper(
            &conn,
            &PaperRow {
                id: "a",
                project_id: "p1",
                doi: Some("10.1000/abc"),
                source_db: "test",
                title: "Alpha paper",
                abstract_text: None,
                authors_json: "[]",
                year: Some(2024),
                venue: None,
                references_json: "[]",
                imported_at_ms: 1,
            },
        )
        .expect("paper");
        conn
    }

    fn temp_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "vos-research-backup-test-{tag}-{}.db",
            std::process::id()
        ))
    }

    #[test]
    fn backup_verify_restore_roundtrip() {
        let src = seeded_conn();
        let path = temp_path("roundtrip");
        let _ = std::fs::remove_file(&path);
        backup_to(&src, &path).expect("backup");
        // Existing targets are refused instead of overwritten.
        assert!(backup_to(&src, &path).is_err());

        let info = verify_backup(&path).expect("verify");
        assert!(info.integrity_ok);
        assert_eq!(info.schema_version, crate::CURRENT_SCHEMA_VERSION);
        assert_eq!(info.sha256.len(), 64);
        assert_eq!(
            info.tables.iter().find(|(t, _)| t == "res_papers"),
            Some(&("res_papers".to_string(), 1))
        );

        let mut dst = migrated();
        let report = restore_from(&mut dst, &path).expect("restore");
        assert_eq!(report.schema_version, crate::CURRENT_SCHEMA_VERSION);
        assert!(report.rows_restored >= 2);
        assert!(report.integrity_ok);
        let papers: i64 = dst
            .query_row("SELECT COUNT(*) FROM res_papers", [], |r| r.get(0))
            .expect("count");
        assert_eq!(papers, 1);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn verify_rejects_garbage_and_restore_rejects_unmigrated() {
        let path = temp_path("garbage");
        std::fs::write(&path, b"this is not a sqlite database").expect("write");
        assert!(verify_backup(&path).is_err());
        let _ = std::fs::remove_file(&path);

        // A database whose migration never completed reports version 0 and
        // is refused as a restore source (incomplete-migration detection).
        let empty_path = temp_path("unmigrated");
        let _ = std::fs::remove_file(&empty_path);
        let conn = Connection::open(&empty_path).expect("open empty");
        drop(conn);
        let info = verify_backup(&empty_path).expect("verify empty");
        assert_eq!(info.schema_version, 0);
        let mut dst = migrated();
        assert!(restore_from(&mut dst, &empty_path).is_err());
        let _ = std::fs::remove_file(&empty_path);
    }

    #[test]
    fn neutral_export_contains_project_rows() {
        let conn = seeded_conn();
        let json = export_project_neutral(&conn, "p1", 42).expect("export");
        assert!(json.contains("\"format\":\"vos-research-neutral-export\""));
        assert!(json.contains("\"project_id\":\"p1\""));
        assert!(json.contains("\"exported_at_ms\":42"));
        assert!(json.contains(&format!(
            "\"schema_version\":{}",
            crate::CURRENT_SCHEMA_VERSION
        )));
        assert!(json.contains("\"Alpha paper\""));
        assert!(json.contains("\"res_papers\""));
        assert!(json.contains("\"res_projects\""));
        // Unknown projects export empty tables, not an error.
        let empty = export_project_neutral(&conn, "missing", 42).expect("export empty");
        assert!(empty.contains("\"res_papers\":[]"));
    }

    #[test]
    fn checkpoint_wal_on_in_memory_is_zero() {
        let conn = migrated();
        assert_eq!(checkpoint_wal(&conn).expect("checkpoint"), 0);
    }
}
