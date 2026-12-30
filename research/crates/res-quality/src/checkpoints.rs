//! X-12 — auto-checkpoint snapshots before bulk actions and the
//! in-session undo/redo label stack.
//!
//! Checkpoints use `VACUUM INTO` (see `res_db::backup`), so they are
//! consistent even in WAL mode without locking readers. Retention is
//! enforced by `res_db::studio::record_checkpoint` (max 5 per
//! project); pruned snapshot files are unlinked here.

use crate::QualityError;
use res_db::SqliteConnection;
use std::path::{Path, PathBuf};

/// Outcome of one checkpoint creation.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckpointOutcome {
    pub id: String,
    pub path: PathBuf,
    pub size_bytes: i64,
    /// Snapshot paths pruned by the retention policy (files removed).
    pub pruned: Vec<String>,
}

/// Create a pre-action checkpoint inside `dir` and register it for
/// the project (retention: newest 5 kept, older files deleted).
pub fn ensure_checkpoint(
    conn: &mut SqliteConnection,
    project_id: &str,
    dir: &Path,
    action_label: &str,
    now_ms: i64,
) -> Result<CheckpointOutcome, QualityError> {
    if project_id.trim().is_empty() {
        return Err(QualityError::InvalidInput(
            "project_id must be non-empty".to_string(),
        ));
    }
    if action_label.trim().is_empty() {
        return Err(QualityError::InvalidInput(
            "action_label must be non-empty".to_string(),
        ));
    }
    std::fs::create_dir_all(dir)
        .map_err(|e| QualityError::InvalidInput(format!("cannot create {}: {e}", dir.display())))?;
    let mut suffix = 0u32;
    let (id, path) = loop {
        let id = if suffix == 0 {
            format!("ckpt-{project_id}-{now_ms}")
        } else {
            format!("ckpt-{project_id}-{now_ms}-{suffix}")
        };
        let path = dir.join(format!("{id}.db"));
        if !path.exists() {
            break (id, path);
        }
        suffix += 1;
    };
    res_db::backup::backup_to(conn, &path)?;
    let size_bytes = std::fs::metadata(&path)
        .map(|m| m.len() as i64)
        .map_err(|e| QualityError::InvalidInput(format!("cannot stat {}: {e}", path.display())))?;
    let pruned = res_db::studio::record_checkpoint(
        conn,
        &res_db::studio::CheckpointRow {
            id: &id,
            project_id,
            action_label,
            snapshot_path: &path.to_string_lossy(),
            size_bytes,
            created_at_ms: now_ms,
        },
    )?;
    for old in &pruned {
        let _ = std::fs::remove_file(old);
    }
    Ok(CheckpointOutcome {
        id,
        path,
        size_bytes,
        pruned,
    })
}

/// Verify a checkpoint file (integrity + schema version + digest).
pub fn verify_checkpoint(path: &Path) -> Result<res_db::backup::BackupInfo, QualityError> {
    Ok(res_db::backup::verify_backup(path)?)
}

/// In-session undo/redo stack over action labels. Callers execute the
/// inverse operation named by the returned label.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryStack {
    undo: Vec<String>,
    redo: Vec<String>,
}

impl HistoryStack {
    /// Empty history.
    pub fn new() -> Self {
        HistoryStack::default()
    }

    /// Record a completed action (clears the redo branch).
    pub fn record(&mut self, label: &str) {
        self.undo.push(label.to_string());
        self.redo.clear();
    }

    /// Pop the last action for undo; the label moves to the redo stack.
    pub fn undo(&mut self) -> Option<String> {
        let label = self.undo.pop()?;
        self.redo.push(label.clone());
        Some(label)
    }

    /// Re-apply the last undone action.
    pub fn redo(&mut self) -> Option<String> {
        let label = self.redo.pop()?;
        self.undo.push(label.clone());
        Some(label)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo.len()
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_stack_roundtrip() {
        let mut h = HistoryStack::new();
        assert!(!h.can_undo());
        h.record("dedup-merge");
        h.record("bulk-screening");
        assert_eq!(h.undo_depth(), 2);
        assert_eq!(h.undo().as_deref(), Some("bulk-screening"));
        assert_eq!(h.undo().as_deref(), Some("dedup-merge"));
        assert_eq!(h.undo(), None);
        assert_eq!(h.redo().as_deref(), Some("dedup-merge"));
        h.record("thesaurus-apply");
        assert!(!h.can_redo());
        assert_eq!(h.undo_depth(), 2);
        h.clear();
        assert_eq!(h.undo_depth(), 0);
    }

    #[test]
    fn checkpoint_retention_keeps_five() {
        let dir = std::env::temp_dir().join(format!("res-quality-ckpt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut conn = SqliteConnection::open_in_memory().expect("memory db");
        res_db::migrate(&mut conn, 1).expect("migrate");
        res_db::papers::ensure_project(&conn, "proj", "Project", 1).expect("project");
        let mut last_pruned: Vec<String> = Vec::new();
        for i in 0..7 {
            let outcome = ensure_checkpoint(&mut conn, "proj", &dir, "bulk-delete", 1000 + i)
                .expect("checkpoint");
            assert!(outcome.path.exists());
            last_pruned = outcome.pruned;
        }
        let listed = res_db::studio::list_checkpoints(&conn, "proj").expect("list");
        assert_eq!(listed.len(), 5, "retention keeps newest 5");
        assert!(!last_pruned.is_empty(), "7th insert prunes the oldest");
        for old in &last_pruned {
            assert!(!Path::new(old).exists(), "pruned file removed: {old}");
        }
        let kept: Vec<String> = listed.iter().map(|c| c.snapshot_path.clone()).collect();
        assert!(kept.iter().all(|p| Path::new(p).exists()));
        assert!(
            verify_checkpoint(Path::new(&kept[0]))
                .expect("verify")
                .integrity_ok
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn checkpoint_restores_rows_after_bulk_delete() {
        let dir =
            std::env::temp_dir().join(format!("res-quality-ckpt-restore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut conn = SqliteConnection::open_in_memory().expect("memory db");
        res_db::migrate(&mut conn, 1).expect("migrate");
        res_db::papers::ensure_project(&conn, "proj", "Project", 1).expect("project");
        res_db::papers::insert_paper(
            &conn,
            &res_db::papers::PaperRow {
                id: "p1",
                project_id: "proj",
                doi: Some("10.1000/restore-me"),
                source_db: "test",
                title: "Restorable Paper",
                abstract_text: Some("abstract"),
                authors_json: "[]",
                year: Some(2024),
                venue: Some("Journal"),
                references_json: "[]",
                imported_at_ms: 1,
            },
        )
        .expect("insert paper");
        let outcome =
            ensure_checkpoint(&mut conn, "proj", &dir, "bulk-delete", 2000).expect("checkpoint");
        conn.execute("DELETE FROM res_papers", [])
            .expect("bulk delete");
        let remaining: i64 = conn
            .query_row("SELECT COUNT(*) FROM res_papers", [], |r| r.get(0))
            .expect("count after delete");
        assert_eq!(remaining, 0);
        res_db::backup::restore_from(&mut conn, &outcome.path).expect("restore checkpoint");
        let title: String = conn
            .query_row("SELECT title FROM res_papers WHERE id = 'p1'", [], |r| {
                r.get(0)
            })
            .expect("title restored");
        assert_eq!(title, "Restorable Paper");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
