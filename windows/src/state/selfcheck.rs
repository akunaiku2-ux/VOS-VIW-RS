//! Pemeriksaan `--self-check` sisi UI (master §5.19): i18n EN==ID, aset
//! tertanam terbaca, dan folder data bisa ditulis. Pemeriksaan engine
//! (SQLite, FTS5, klaster) berasal dari `bridge::self_check`.

use crate::state::i18n::{EN, ID};
use std::collections::BTreeSet;
use std::path::Path;

/// Satu baris hasil pemeriksaan UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiCheck {
    pub name: &'static str,
    pub passed: bool,
    pub detail: String,
}

/// Contoh CSV yang ditanam ke biner; harus bisa dibaca saat runtime.
const EMBEDDED_SAMPLE: &str = include_str!("../../assets/sample/learning-styles-contoh.csv");

/// Jalankan semua pemeriksaan UI terhadap folder data `data_dir`.
pub fn ui_checks(data_dir: &Path) -> Vec<UiCheck> {
    vec![
        i18n_parity(),
        embedded_sample(),
        data_dir_writable(data_dir),
    ]
}

/// Setiap kunci EN punya pasangan ID dan sebaliknya, tanpa kunci ganda.
pub fn i18n_parity() -> UiCheck {
    let en: BTreeSet<&str> = EN.iter().map(|(k, _)| *k).collect();
    let id: BTreeSet<&str> = ID.iter().map(|(k, _)| *k).collect();
    let duplicates = (EN.len() - en.len()) + (ID.len() - id.len());
    let missing_in_id: Vec<&str> = en.difference(&id).copied().collect();
    let missing_in_en: Vec<&str> = id.difference(&en).copied().collect();
    let passed = duplicates == 0 && missing_in_id.is_empty() && missing_in_en.is_empty();
    let detail = if passed {
        format!("EN==ID ({} kunci)", en.len())
    } else {
        format!("duplikat {duplicates}, hanya EN {missing_in_id:?}, hanya ID {missing_in_en:?}")
    };
    UiCheck {
        name: "i18n_parity",
        passed,
        detail,
    }
}

/// Aset CSV contoh yang tertanam tidak kosong dan punya baris header.
pub fn embedded_sample() -> UiCheck {
    let lines = EMBEDDED_SAMPLE.lines().count();
    let passed = lines > 1 && !EMBEDDED_SAMPLE.trim().is_empty();
    UiCheck {
        name: "embedded_assets",
        passed,
        detail: format!("contoh CSV tertanam: {lines} baris"),
    }
}

/// Folder data bisa ditulis: buat dan hapus berkas uji.
pub fn data_dir_writable(data_dir: &Path) -> UiCheck {
    let probe = data_dir.join(".self-check-write");
    let result = std::fs::create_dir_all(data_dir)
        .and_then(|_| std::fs::write(&probe, b"ok"))
        .and_then(|_| std::fs::remove_file(&probe));
    match result {
        Ok(()) => UiCheck {
            name: "data_dir_writable",
            passed: true,
            detail: format!("dapat ditulis: {}", data_dir.display()),
        },
        Err(e) => UiCheck {
            name: "data_dir_writable",
            passed: false,
            detail: format!("tidak dapat ditulis {}: {e}", data_dir.display()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i18n_tables_match() {
        let c = i18n_parity();
        assert!(c.passed, "{}", c.detail);
    }

    #[test]
    fn embedded_sample_is_readable() {
        assert!(embedded_sample().passed);
    }

    #[test]
    fn writable_temp_dir_passes_and_cleans_up() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("biblionexa-selfcheck-{}", std::process::id()));
        let c = data_dir_writable(&dir);
        assert!(c.passed, "{}", c.detail);
        assert!(!dir.join(".self-check-write").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
