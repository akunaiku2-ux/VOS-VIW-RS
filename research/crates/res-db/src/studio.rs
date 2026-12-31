//! Persistence for the v1.1 Chart Studio & extras schema (migration V002):
//! tabular datasets (T4-01/02), chart recipes (T4-03..06), venue watchlists
//! (X-03), Data Doctor reports (X-01), analysis snapshots (X-06/07),
//! pipeline recipes (X-08), bilingual aliases (X-09), joint displays
//! (T4-10) and undo checkpoints (X-12).
//!
//! Style mirrors [`crate::papers`]: borrowed strings in, [`DbError`] out.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{DbError, MAX_CHECKPOINTS_PER_PROJECT};

fn require_id(kind: &str, id: &str) -> Result<(), DbError> {
    if id.trim().is_empty() {
        return Err(DbError::InvalidInput(format!(
            "{kind} id must not be empty"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// studio_datasets (T4-01, T4-02)
// ---------------------------------------------------------------------------

/// One row to insert into `studio_datasets`.
#[derive(Debug, Clone, Copy)]
pub struct DatasetRow<'a> {
    pub id: &'a str,
    pub project_id: &'a str,
    pub name: &'a str,
    /// One of the `source_format` CHECK values (`csv`, `xlsx`, `stata_dta`, ...).
    pub source_format: &'a str,
    /// Reference to the stored tabular copy (path or JSONL key).
    pub stored_ref: &'a str,
    pub row_count: i64,
    pub col_count: i64,
    /// JSON array `[{name, dtype, var_label, value_labels, missing_count}]`.
    pub columns_schema_json: &'a str,
    pub created_at_ms: i64,
}

/// Lightweight dataset listing record.
#[derive(Debug, Clone, PartialEq)]
pub struct DatasetInfo {
    pub id: String,
    pub name: String,
    pub source_format: String,
    pub row_count: i64,
    pub col_count: i64,
    pub created_at_ms: i64,
}

/// Insert one tabular dataset row.
pub fn insert_dataset(conn: &Connection, row: &DatasetRow<'_>) -> Result<(), DbError> {
    require_id("dataset", row.id)?;
    conn.execute(
        "INSERT INTO studio_datasets (id, project_id, name, source_format, stored_parquet_or_json, \
         row_count, col_count, columns_schema_json, created_at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            row.id,
            row.project_id,
            row.name,
            row.source_format,
            row.stored_ref,
            row.row_count,
            row.col_count,
            row.columns_schema_json,
            row.created_at_ms,
        ],
    )?;
    Ok(())
}

/// List a project's datasets, oldest first.
pub fn list_datasets(conn: &Connection, project_id: &str) -> Result<Vec<DatasetInfo>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, source_format, row_count, col_count, created_at_ms \
         FROM studio_datasets WHERE project_id = ?1 ORDER BY created_at_ms, id",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        Ok(DatasetInfo {
            id: row.get(0)?,
            name: row.get(1)?,
            source_format: row.get(2)?,
            row_count: row.get(3)?,
            col_count: row.get(4)?,
            created_at_ms: row.get(5)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Delete a dataset (its chart recipes cascade). Returns whether a row existed.
pub fn delete_dataset(conn: &Connection, id: &str) -> Result<bool, DbError> {
    let n = conn.execute("DELETE FROM studio_datasets WHERE id = ?1", params![id])?;
    Ok(n > 0)
}

// ---------------------------------------------------------------------------
// chart_recipes (T4-03..T4-06)
// ---------------------------------------------------------------------------

/// One chart recipe to save (upsert by id).
#[derive(Debug, Clone, Copy)]
pub struct ChartRecipeRow<'a> {
    pub id: &'a str,
    pub project_id: &'a str,
    pub dataset_id: Option<&'a str>,
    pub title: &'a str,
    pub chart_kind: &'a str,
    pub recipe_json: &'a str,
    pub last_svg_hash: Option<&'a str>,
    pub updated_at_ms: i64,
}

/// A stored chart recipe.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartRecipeRecord {
    pub id: String,
    pub project_id: String,
    pub dataset_id: Option<String>,
    pub title: String,
    pub chart_kind: String,
    pub recipe_json: String,
    pub last_svg_hash: Option<String>,
    pub updated_at_ms: i64,
}

fn recipe_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ChartRecipeRecord> {
    Ok(ChartRecipeRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        dataset_id: row.get(2)?,
        title: row.get(3)?,
        chart_kind: row.get(4)?,
        recipe_json: row.get(5)?,
        last_svg_hash: row.get(6)?,
        updated_at_ms: row.get(7)?,
    })
}

/// Save (insert or update) a chart recipe.
pub fn save_chart_recipe(conn: &Connection, row: &ChartRecipeRow<'_>) -> Result<(), DbError> {
    require_id("chart recipe", row.id)?;
    conn.execute(
        "INSERT INTO chart_recipes (id, project_id, dataset_id, title, chart_kind, recipe_json, \
         last_svg_hash, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
         ON CONFLICT(id) DO UPDATE SET dataset_id = excluded.dataset_id, title = excluded.title, \
         chart_kind = excluded.chart_kind, recipe_json = excluded.recipe_json, \
         last_svg_hash = excluded.last_svg_hash, updated_at_ms = excluded.updated_at_ms",
        params![
            row.id,
            row.project_id,
            row.dataset_id,
            row.title,
            row.chart_kind,
            row.recipe_json,
            row.last_svg_hash,
            row.updated_at_ms,
        ],
    )?;
    Ok(())
}

/// Fetch one chart recipe by id.
pub fn get_chart_recipe(conn: &Connection, id: &str) -> Result<Option<ChartRecipeRecord>, DbError> {
    let found = conn
        .query_row(
            "SELECT id, project_id, dataset_id, title, chart_kind, recipe_json, last_svg_hash, \
             updated_at_ms FROM chart_recipes WHERE id = ?1",
            params![id],
            recipe_from_row,
        )
        .optional()?;
    Ok(found)
}

/// List a project's chart recipes, most recently updated first.
pub fn list_chart_recipes(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<ChartRecipeRecord>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, dataset_id, title, chart_kind, recipe_json, last_svg_hash, \
         updated_at_ms FROM chart_recipes WHERE project_id = ?1 ORDER BY updated_at_ms DESC, id",
    )?;
    let rows = stmt.query_map(params![project_id], recipe_from_row)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// venue_watchlists (X-03)
// ---------------------------------------------------------------------------

/// Create a user-owned venue watchlist. `list_kind` is one of
/// `doaj | sinta | discontinued | custom` (CHECK-enforced).
pub fn create_watchlist(
    conn: &Connection,
    id: &str,
    list_name: &str,
    list_kind: &str,
    source_note: Option<&str>,
    now_ms: i64,
) -> Result<(), DbError> {
    require_id("watchlist", id)?;
    conn.execute(
        "INSERT INTO venue_watchlists (id, list_name, list_kind, source_note, entry_count, imported_at_ms) \
         VALUES (?1, ?2, ?3, ?4, 0, ?5)",
        params![id, list_name, list_kind, source_note, now_ms],
    )?;
    Ok(())
}

/// One watchlist entry to import (already normalized by the caller:
/// ISSN `XXXX-XXXX` uppercase, venue name lowercase alphanumeric).
#[derive(Debug, Clone, Copy)]
pub struct WatchlistEntry<'a> {
    pub issn_norm: Option<&'a str>,
    pub venue_name_norm: &'a str,
    pub category_badge: &'a str,
    pub effective_year: Option<i32>,
    pub note: Option<&'a str>,
}

/// Import entries into a watchlist in one transaction and refresh its
/// `entry_count`. Returns the number of entries inserted.
pub fn import_watchlist_entries(
    conn: &mut Connection,
    watchlist_id: &str,
    entries: &[WatchlistEntry<'_>],
) -> Result<usize, DbError> {
    let tx = conn.transaction()?;
    let mut inserted = 0usize;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO venue_watchlist_entries \
             (watchlist_id, issn_norm, venue_name_norm, category_badge, effective_year, note) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for entry in entries {
            stmt.execute(params![
                watchlist_id,
                entry.issn_norm,
                entry.venue_name_norm,
                entry.category_badge,
                entry.effective_year,
                entry.note,
            ])?;
            inserted += 1;
        }
    }
    tx.execute(
        "UPDATE venue_watchlists SET entry_count = \
         (SELECT COUNT(*) FROM venue_watchlist_entries WHERE watchlist_id = ?1) WHERE id = ?1",
        params![watchlist_id],
    )?;
    tx.commit()?;
    Ok(inserted)
}

/// Look up the warning badge for a venue: ISSN match first, then
/// normalized-name match. `None` when the venue is on no watchlist.
pub fn match_venue_badge(
    conn: &Connection,
    issn_norm: Option<&str>,
    venue_name_norm: &str,
) -> Result<Option<String>, DbError> {
    if let Some(issn) = issn_norm.filter(|s| !s.trim().is_empty()) {
        let badge: Option<String> = conn
            .query_row(
                "SELECT category_badge FROM venue_watchlist_entries WHERE issn_norm = ?1 LIMIT 1",
                params![issn],
                |row| row.get(0),
            )
            .optional()?;
        if badge.is_some() {
            return Ok(badge);
        }
    }
    let badge: Option<String> = conn
        .query_row(
            "SELECT category_badge FROM venue_watchlist_entries WHERE venue_name_norm = ?1 LIMIT 1",
            params![venue_name_norm],
            |row| row.get(0),
        )
        .optional()?;
    Ok(badge)
}

// ---------------------------------------------------------------------------
// data_health_reports (X-01)
// ---------------------------------------------------------------------------

/// Save a Data Doctor report (summary + issues JSON).
pub fn save_health_report(
    conn: &Connection,
    id: &str,
    project_id: &str,
    summary_json: &str,
    issues_json: &str,
    now_ms: i64,
) -> Result<(), DbError> {
    require_id("health report", id)?;
    conn.execute(
        "INSERT INTO data_health_reports (id, project_id, summary_json, issues_json, created_at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, project_id, summary_json, issues_json, now_ms],
    )?;
    Ok(())
}

/// The project's latest Data Doctor report as `(summary_json, issues_json, created_at_ms)`.
pub fn latest_health_report(
    conn: &Connection,
    project_id: &str,
) -> Result<Option<(String, String, i64)>, DbError> {
    let found = conn
        .query_row(
            "SELECT summary_json, issues_json, created_at_ms FROM data_health_reports \
             WHERE project_id = ?1 ORDER BY created_at_ms DESC, id DESC LIMIT 1",
            params![project_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    Ok(found)
}

// ---------------------------------------------------------------------------
// analysis_snapshots (X-06, X-07)
// ---------------------------------------------------------------------------

/// One analysis snapshot to save. `kind` is `network | slr | sweep_run`.
#[derive(Debug, Clone, Copy)]
pub struct SnapshotRow<'a> {
    pub id: &'a str,
    pub project_id: &'a str,
    pub label: &'a str,
    pub kind: &'a str,
    pub params_json: &'a str,
    pub metrics_json: &'a str,
    /// JSON map `node_id -> cluster_id` used by ARI/NMI diffs.
    pub clusters_json: Option<&'a str>,
    pub created_at_ms: i64,
}

/// A stored snapshot (listing view without the cluster map).
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotInfo {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub created_at_ms: i64,
}

/// Save one snapshot.
pub fn save_snapshot(conn: &Connection, row: &SnapshotRow<'_>) -> Result<(), DbError> {
    require_id("snapshot", row.id)?;
    conn.execute(
        "INSERT INTO analysis_snapshots (id, project_id, label, kind, params_json, metrics_json, \
         clusters_json, created_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            row.id,
            row.project_id,
            row.label,
            row.kind,
            row.params_json,
            row.metrics_json,
            row.clusters_json,
            row.created_at_ms,
        ],
    )?;
    Ok(())
}

/// List a project's snapshots, newest first.
pub fn list_snapshots(conn: &Connection, project_id: &str) -> Result<Vec<SnapshotInfo>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, label, kind, created_at_ms FROM analysis_snapshots \
         WHERE project_id = ?1 ORDER BY created_at_ms DESC, id",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        Ok(SnapshotInfo {
            id: row.get(0)?,
            label: row.get(1)?,
            kind: row.get(2)?,
            created_at_ms: row.get(3)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// The stored `node_id -> cluster_id` JSON map of a snapshot, if any.
pub fn snapshot_clusters(conn: &Connection, id: &str) -> Result<Option<String>, DbError> {
    let found: Option<Option<String>> = conn
        .query_row(
            "SELECT clusters_json FROM analysis_snapshots WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.flatten())
}

// ---------------------------------------------------------------------------
// pipeline_recipes (X-08)
// ---------------------------------------------------------------------------

/// Save (insert or update) a declarative pipeline recipe.
pub fn save_pipeline_recipe(
    conn: &Connection,
    id: &str,
    project_id: &str,
    name: &str,
    toml_content: &str,
    now_ms: i64,
) -> Result<(), DbError> {
    require_id("pipeline recipe", id)?;
    conn.execute(
        "INSERT INTO pipeline_recipes (id, project_id, name, toml_content, last_run_at_ms, last_status, updated_at_ms) \
         VALUES (?1, ?2, ?3, ?4, NULL, NULL, ?5) \
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, toml_content = excluded.toml_content, \
         updated_at_ms = excluded.updated_at_ms",
        params![id, project_id, name, toml_content, now_ms],
    )?;
    Ok(())
}

/// Record the outcome of a pipeline run.
pub fn mark_pipeline_run(
    conn: &Connection,
    id: &str,
    status: &str,
    now_ms: i64,
) -> Result<(), DbError> {
    conn.execute(
        "UPDATE pipeline_recipes SET last_run_at_ms = ?2, last_status = ?3 WHERE id = ?1",
        params![id, now_ms, status],
    )?;
    Ok(())
}

/// List a project's pipeline recipes as `(id, name, last_status)`.
pub fn list_pipeline_recipes(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<(String, String, Option<String>)>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, last_status FROM pipeline_recipes WHERE project_id = ?1 ORDER BY id",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// bilingual_aliases (X-09)
// ---------------------------------------------------------------------------

/// One bilingual alias to upsert. `project_id = None` is the global dictionary.
#[derive(Debug, Clone, Copy)]
pub struct BilingualAlias<'a> {
    pub id: &'a str,
    pub project_id: Option<&'a str>,
    pub term_id: &'a str,
    pub term_en: &'a str,
    /// `en` or `id` (CHECK-enforced).
    pub preferred: &'a str,
    pub approved: bool,
}

/// A stored bilingual alias.
#[derive(Debug, Clone, PartialEq)]
pub struct BilingualAliasRecord {
    pub id: String,
    pub term_id: String,
    pub term_en: String,
    pub preferred: String,
    pub approved: bool,
}

/// Insert or update an alias. Note: SQLite treats NULLs as distinct in the
/// UNIQUE constraint, so global (`project_id = NULL`) re-upserts insert a
/// new row instead of conflicting; project-scoped rows update in place.
pub fn upsert_bilingual_alias(
    conn: &Connection,
    alias: &BilingualAlias<'_>,
) -> Result<(), DbError> {
    require_id("bilingual alias", alias.id)?;
    conn.execute(
        "INSERT INTO bilingual_aliases (id, project_id, term_id, term_en, preferred, approved) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT(project_id, term_id, term_en) DO UPDATE SET \
         preferred = excluded.preferred, approved = excluded.approved",
        params![
            alias.id,
            alias.project_id,
            alias.term_id,
            alias.term_en,
            alias.preferred,
            i64::from(alias.approved),
        ],
    )?;
    Ok(())
}

/// Aliases visible to a project: its own rows plus the global dictionary.
pub fn list_bilingual_aliases(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<BilingualAliasRecord>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, term_id, term_en, preferred, approved FROM bilingual_aliases \
         WHERE project_id = ?1 OR project_id IS NULL ORDER BY term_id, term_en, id",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        Ok(BilingualAliasRecord {
            id: row.get(0)?,
            term_id: row.get(1)?,
            term_en: row.get(2)?,
            preferred: row.get(3)?,
            approved: row.get::<_, i64>(4)? != 0,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// qual_joint_displays (T4-10)
// ---------------------------------------------------------------------------

/// One joint display row to save (upsert by id).
#[derive(Debug, Clone, Copy)]
pub struct JointDisplayRow<'a> {
    pub id: &'a str,
    pub project_id: &'a str,
    pub title: &'a str,
    pub quant_field: &'a str,
    pub group_by_code: bool,
    pub config_json: &'a str,
    pub updated_at_ms: i64,
}

/// Save (insert or update) a mixed-methods joint display configuration.
pub fn save_joint_display(conn: &Connection, row: &JointDisplayRow<'_>) -> Result<(), DbError> {
    require_id("joint display", row.id)?;
    conn.execute(
        "INSERT INTO qual_joint_displays (id, project_id, title, quant_field, group_by_code, config_json, updated_at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
         ON CONFLICT(id) DO UPDATE SET title = excluded.title, quant_field = excluded.quant_field, \
         group_by_code = excluded.group_by_code, config_json = excluded.config_json, \
         updated_at_ms = excluded.updated_at_ms",
        params![
            row.id,
            row.project_id,
            row.title,
            row.quant_field,
            i64::from(row.group_by_code),
            row.config_json,
            row.updated_at_ms,
        ],
    )?;
    Ok(())
}

/// List a project's joint display titles.
pub fn list_joint_displays(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<(String, String, String)>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, title, quant_field FROM qual_joint_displays WHERE project_id = ?1 ORDER BY id",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// undo_checkpoints (X-12)
// ---------------------------------------------------------------------------

/// One auto-checkpoint row (the snapshot file itself is written by the
/// caller via `VACUUM INTO`; see `crate::backup`).
#[derive(Debug, Clone, Copy)]
pub struct CheckpointRow<'a> {
    pub id: &'a str,
    pub project_id: &'a str,
    pub action_label: &'a str,
    pub snapshot_path: &'a str,
    pub size_bytes: i64,
    pub created_at_ms: i64,
}

/// A stored checkpoint record.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckpointRecord {
    pub id: String,
    pub action_label: String,
    pub snapshot_path: String,
    pub size_bytes: i64,
    pub created_at_ms: i64,
}

/// Record a checkpoint for a project, pruning to the newest
/// [`MAX_CHECKPOINTS_PER_PROJECT`] rows. Returns the `snapshot_path`s of
/// pruned rows so the caller can unlink those files.
pub fn record_checkpoint(
    conn: &mut Connection,
    row: &CheckpointRow<'_>,
) -> Result<Vec<String>, DbError> {
    require_id("checkpoint", row.id)?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO undo_checkpoints (id, project_id, action_label, snapshot_path, size_bytes, created_at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            row.id,
            row.project_id,
            row.action_label,
            row.snapshot_path,
            row.size_bytes,
            row.created_at_ms,
        ],
    )?;
    let mut stmt = tx.prepare(
        "SELECT id, snapshot_path FROM undo_checkpoints WHERE project_id = ?1 \
         ORDER BY created_at_ms DESC, id DESC LIMIT -1 OFFSET ?2",
    )?;
    let excess = stmt
        .query_map(params![row.project_id, MAX_CHECKPOINTS_PER_PROJECT], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);
    let mut pruned_paths = Vec::with_capacity(excess.len());
    for (id, path) in excess {
        tx.execute("DELETE FROM undo_checkpoints WHERE id = ?1", params![id])?;
        pruned_paths.push(path);
    }
    tx.commit()?;
    Ok(pruned_paths)
}

/// List a project's checkpoints, newest first.
pub fn list_checkpoints(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<CheckpointRecord>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, action_label, snapshot_path, size_bytes, created_at_ms \
         FROM undo_checkpoints WHERE project_id = ?1 ORDER BY created_at_ms DESC, id DESC",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        Ok(CheckpointRecord {
            id: row.get(0)?,
            action_label: row.get(1)?,
            snapshot_path: row.get(2)?,
            size_bytes: row.get(3)?,
            created_at_ms: row.get(4)?,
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
    use crate::{migrate, open_in_memory, papers::ensure_project};

    fn migrated() -> Connection {
        let mut conn = open_in_memory().expect("open");
        migrate(&mut conn, 0).expect("migrate");
        ensure_project(&conn, "p1", "Project", 0).expect("project");
        conn
    }

    #[test]
    fn dataset_and_recipe_roundtrip_with_cascade() {
        let conn = migrated();
        insert_dataset(
            &conn,
            &DatasetRow {
                id: "ds1",
                project_id: "p1",
                name: "Survey",
                source_format: "xlsx",
                stored_ref: "datasets/ds1.jsonl",
                row_count: 412,
                col_count: 9,
                columns_schema_json: "[{\"name\":\"score\"}]",
                created_at_ms: 10,
            },
        )
        .expect("dataset");
        let listed = list_datasets(&conn, "p1").expect("list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Survey");
        assert_eq!(listed[0].row_count, 412);

        save_chart_recipe(
            &conn,
            &ChartRecipeRow {
                id: "r1",
                project_id: "p1",
                dataset_id: Some("ds1"),
                title: "Raincloud",
                chart_kind: "raincloud",
                recipe_json: "{\"schema_version\":1}",
                last_svg_hash: Some("abc"),
                updated_at_ms: 20,
            },
        )
        .expect("recipe");
        let got = get_chart_recipe(&conn, "r1").expect("get").expect("some");
        assert_eq!(got.chart_kind, "raincloud");
        assert_eq!(got.dataset_id.as_deref(), Some("ds1"));
        assert_eq!(list_chart_recipes(&conn, "p1").expect("list").len(), 1);

        // Deleting the dataset cascades to its recipes.
        assert!(delete_dataset(&conn, "ds1").expect("delete"));
        assert!(get_chart_recipe(&conn, "r1").expect("get").is_none());
        assert!(!delete_dataset(&conn, "ds1").expect("delete again"));
    }

    #[test]
    fn invalid_source_format_is_rejected() {
        let conn = migrated();
        let err = insert_dataset(
            &conn,
            &DatasetRow {
                id: "dsx",
                project_id: "p1",
                name: "Bad",
                source_format: "parquet",
                stored_ref: "x",
                row_count: 0,
                col_count: 0,
                columns_schema_json: "[]",
                created_at_ms: 0,
            },
        )
        .expect_err("CHECK must reject");
        assert!(matches!(err, DbError::Sqlite(_)));
    }

    #[test]
    fn watchlist_import_matches_by_issn_then_name() {
        let mut conn = migrated();
        create_watchlist(&conn, "w1", "SINTA", "sinta", Some("kemdikbud"), 1).expect("create");
        let inserted = import_watchlist_entries(
            &mut conn,
            "w1",
            &[
                WatchlistEntry {
                    issn_norm: Some("1234-5678"),
                    venue_name_norm: "jurnal contoh",
                    category_badge: "SINTA 1",
                    effective_year: Some(2024),
                    note: None,
                },
                WatchlistEntry {
                    issn_norm: None,
                    venue_name_norm: "jurnal lain",
                    category_badge: "Discontinued 2023",
                    effective_year: None,
                    note: Some("no longer indexed"),
                },
            ],
        )
        .expect("import");
        assert_eq!(inserted, 2);
        let count: i64 = conn
            .query_row(
                "SELECT entry_count FROM venue_watchlists WHERE id = 'w1'",
                [],
                |r| r.get(0),
            )
            .expect("count");
        assert_eq!(count, 2);

        assert_eq!(
            match_venue_badge(&conn, Some("1234-5678"), "unknown name")
                .expect("issn")
                .as_deref(),
            Some("SINTA 1")
        );
        assert_eq!(
            match_venue_badge(&conn, None, "jurnal lain")
                .expect("name")
                .as_deref(),
            Some("Discontinued 2023")
        );
        assert!(
            match_venue_badge(&conn, Some("9999-0000"), "nope")
                .expect("miss")
                .is_none()
        );
    }

    #[test]
    fn health_report_snapshot_and_pipeline_roundtrip() {
        let conn = migrated();
        save_health_report(&conn, "h1", "p1", "{\"score\":87}", "[{\"code\":\"x\"}]", 5)
            .expect("h1");
        save_health_report(&conn, "h2", "p1", "{\"score\":91}", "[]", 9).expect("h2");
        let latest = latest_health_report(&conn, "p1")
            .expect("latest")
            .expect("some");
        assert_eq!(latest.0, "{\"score\":91}");
        assert_eq!(latest.2, 9);

        save_snapshot(
            &conn,
            &SnapshotRow {
                id: "s1",
                project_id: "p1",
                label: "baseline",
                kind: "network",
                params_json: "{\"resolution\":1.0}",
                metrics_json: "{\"q\":0.61}",
                clusters_json: Some("{\"W1\":0,\"W2\":1}"),
                created_at_ms: 7,
            },
        )
        .expect("snapshot");
        assert_eq!(list_snapshots(&conn, "p1").expect("list").len(), 1);
        assert_eq!(
            snapshot_clusters(&conn, "s1").expect("clusters").as_deref(),
            Some("{\"W1\":0,\"W2\":1}")
        );

        save_pipeline_recipe(&conn, "pipe1", "p1", "main", "seed = 42", 3).expect("save");
        mark_pipeline_run(&conn, "pipe1", "ok", 11).expect("mark");
        let recipes = list_pipeline_recipes(&conn, "p1").expect("list");
        assert_eq!(recipes.len(), 1);
        assert_eq!(recipes[0].2.as_deref(), Some("ok"));

        save_joint_display(
            &conn,
            &JointDisplayRow {
                id: "jd1",
                project_id: "p1",
                title: "Themes x citations",
                quant_field: "cited_by_count",
                group_by_code: true,
                config_json: "{}",
                updated_at_ms: 4,
            },
        )
        .expect("joint");
        assert_eq!(list_joint_displays(&conn, "p1").expect("list").len(), 1);
    }

    #[test]
    fn bilingual_alias_upsert_and_global_visibility() {
        let conn = migrated();
        upsert_bilingual_alias(
            &conn,
            &BilingualAlias {
                id: "a1",
                project_id: Some("p1"),
                term_id: "pembelajaran mesin",
                term_en: "machine learning",
                preferred: "en",
                approved: true,
            },
        )
        .expect("a1");
        upsert_bilingual_alias(
            &conn,
            &BilingualAlias {
                id: "a2",
                project_id: None,
                term_id: "kecerdasan buatan",
                term_en: "artificial intelligence",
                preferred: "id",
                approved: true,
            },
        )
        .expect("global");
        // Project-scoped upsert updates in place.
        upsert_bilingual_alias(
            &conn,
            &BilingualAlias {
                id: "a1b",
                project_id: Some("p1"),
                term_id: "pembelajaran mesin",
                term_en: "machine learning",
                preferred: "id",
                approved: false,
            },
        )
        .expect("a1b");
        let aliases = list_bilingual_aliases(&conn, "p1").expect("list");
        assert_eq!(aliases.len(), 2, "{aliases:?}");
        let ml = aliases
            .iter()
            .find(|a| a.term_en == "machine learning")
            .expect("ml");
        assert_eq!(ml.preferred, "id");
        assert!(!ml.approved);
    }

    #[test]
    fn checkpoints_prune_to_five_and_return_paths() {
        let mut conn = migrated();
        let mut last_pruned: Vec<String> = Vec::new();
        for i in 0..7 {
            let id = format!("c{i}");
            let path = format!("checkpoints/p1/{id}.db");
            last_pruned = record_checkpoint(
                &mut conn,
                &CheckpointRow {
                    id: &id,
                    project_id: "p1",
                    action_label: "Before bulk edit",
                    snapshot_path: &path,
                    size_bytes: 1024,
                    created_at_ms: i64::from(i),
                },
            )
            .expect("record");
        }
        // 7 inserts, retention 5 -> exactly 2 pruned paths reported overall
        // (the final call prunes the oldest remaining one).
        assert_eq!(last_pruned.len(), 1);
        let listed = list_checkpoints(&conn, "p1").expect("list");
        assert_eq!(listed.len(), 5);
        assert_eq!(listed[0].id, "c6");
        assert_eq!(listed[4].id, "c2");
    }
}
