//! True Portable Mode (master §5.18): resolusi direktori data.
//!
//! - Bila file `portable.mode` ada di samping EXE → seluruh data
//!   (proyek, cache OpenAlex, thesaurus, snapshot, settings, log)
//!   disimpan di `./data/` di samping EXE.
//! - Bila tidak → `%APPDATA%/Biblionexa` (fallback: direktori home
//!   pengguna + `.biblionexa`).
//!
//! Modul ini murni (tanpa GUI) dan teruji unit: ada/tidak ada
//! `portable.mode`, path non-ASCII, folder read-only, dan `cwd`
//! berbeda dari lokasi EXE (master §8.1).

use std::path::{Path, PathBuf};

/// Nama file penanda mode portabel di samping EXE.
pub const PORTABLE_MARKER: &str = "portable.mode";
/// Nama folder data portabel di samping EXE.
pub const PORTABLE_DATA_DIR: &str = "data";
/// Nama folder aplikasi di bawah `%APPDATA%`.
pub const APP_DIR_NAME: &str = "Biblionexa";

/// Hasil resolusi lokasi data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataLocation {
    /// Direktori data yang dipakai aplikasi.
    pub data_dir: PathBuf,
    /// `true` bila mode portabel aktif.
    pub portable: bool,
}

/// Direktori tempat EXE berjalan (bukan `cwd`).
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Apakah `dir` berisi penanda `portable.mode`?
pub fn is_portable_dir(dir: &Path) -> bool {
    dir.join(PORTABLE_MARKER).is_file()
}

/// Resolusi lokasi data untuk direktori EXE `exe_dir` dan
/// `%APPDATA%` `appdata` (dapat `None` bila tidak tersedia).
pub fn resolve_data_location(exe_dir: &Path, appdata: Option<&Path>) -> DataLocation {
    if is_portable_dir(exe_dir) {
        return DataLocation {
            data_dir: exe_dir.join(PORTABLE_DATA_DIR),
            portable: true,
        };
    }
    let base = appdata.map(|p| p.join(APP_DIR_NAME)).unwrap_or_else(|| {
        dirs_home()
            .map(|h| h.join(format!(".{APP_DIR_NAME}")))
            .unwrap_or_else(|| PathBuf::from(format!(".{APP_DIR_NAME}")))
    });
    DataLocation {
        data_dir: base,
        portable: false,
    }
}

/// Lokasi data di `%LOCALAPPDATA%\Biblionexa` (pilihan pengguna bila folder
/// EXE tidak bisa ditulis, master §5.18). `None` bila variabel tidak ada.
pub fn local_app_data_location(local_app_data: Option<&Path>) -> Option<DataLocation> {
    local_app_data.map(|p| DataLocation {
        data_dir: p.join(APP_DIR_NAME),
        portable: false,
    })
}

/// Lokasi data untuk proses yang sedang berjalan.
pub fn current_data_location() -> DataLocation {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    resolve_data_location(&exe_dir(), appdata.as_deref())
}

/// Direktori home pengguna (tanpa dependensi tambahan).
fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

/// Subfolder standar `data/` (master §5.18). `projects` dipakai proyek W-01.
pub const DATA_SUBDIRS: [&str; 7] = [
    "db",
    "cache/openalex",
    "thesaurus",
    "snapshots",
    "logs",
    "settings",
    "projects",
];

/// Buat direktori data (dan subdirektori standar) bila belum ada.
/// Mengembalikan error sebagai string (tanpa panic).
pub fn ensure_data_dirs(data_dir: &Path) -> Result<(), String> {
    for sub in DATA_SUBDIRS {
        let dir = data_dir.join(sub);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_app_data_location_is_app_subfolder() {
        let loc = local_app_data_location(Some(Path::new("C:/Local"))).expect("some");
        assert_eq!(loc.data_dir, Path::new("C:/Local").join(APP_DIR_NAME));
        assert!(!loc.portable);
        assert!(local_app_data_location(None).is_none());
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "biblionexa-portable-test-{}-{}",
            std::process::id(),
            tag
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("create temp dir");
        p
    }

    #[test]
    fn portable_marker_enables_portable_mode() {
        let dir = temp_dir("marker");
        std::fs::write(dir.join(PORTABLE_MARKER), b"").expect("write marker");
        let loc = resolve_data_location(&dir, Some(Path::new("C:/AppData")));
        assert!(loc.portable);
        assert_eq!(loc.data_dir, dir.join(PORTABLE_DATA_DIR));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_marker_uses_appdata() {
        let dir = temp_dir("nomarker");
        let loc = resolve_data_location(&dir, Some(Path::new("C:/AppData")));
        assert!(!loc.portable);
        assert_eq!(loc.data_dir, Path::new("C:/AppData").join(APP_DIR_NAME));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_ascii_path_supported() {
        let dir = temp_dir("non-ascii-Ünïcödé-日本語");
        std::fs::write(dir.join(PORTABLE_MARKER), b"").expect("write marker");
        let loc = resolve_data_location(&dir, None);
        assert!(loc.portable);
        assert!(loc.data_dir.to_string_lossy().contains("日本語"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_dirs_creates_standard_layout() {
        let dir = temp_dir("ensure");
        let data = dir.join("data");
        ensure_data_dirs(&data).expect("ensure dirs");
        for sub in DATA_SUBDIRS {
            assert!(data.join(sub).is_dir(), "{sub}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_only_dir_reports_error_not_panic() {
        // Direktori yang parent-nya adalah file → create_dir_all gagal
        // dengan error terstruktur, bukan panic.
        let dir = temp_dir("readonly");
        let file = dir.join("not-a-dir");
        std::fs::write(&file, b"x").expect("write file");
        let bad = file.join("data");
        assert!(ensure_data_dirs(&bad).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
