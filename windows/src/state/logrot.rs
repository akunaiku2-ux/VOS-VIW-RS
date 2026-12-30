//! Log aplikasi yang dirotasi (master §5.18): `data/logs/biblionexa.log`
//! dipindah ke `.1`, `.2`, ... bila melewati batas ukuran.
//!
//! Privasi: API hanya menerima kode kejadian tetap (`&'static str`) dan
//! angka. Tidak ada jalur untuk isi dokumen, query lengkap, atau key.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Nama berkas log aktif.
pub const LOG_FILE: &str = "biblionexa.log";
/// Batas ukuran sebelum rotasi (1 MiB).
pub const MAX_BYTES: u64 = 1024 * 1024;
/// Jumlah arsip yang disimpan (`.1` sampai `.KEEP`).
pub const KEEP: usize = 3;

/// Tingkat keparahan baris log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Error,
}

impl Level {
    fn label(self) -> &'static str {
        match self {
            Level::Info => "INFO",
            Level::Error => "ERROR",
        }
    }
}

/// Path arsip ke-`n` (`biblionexa.log.1`, ...).
fn archive_path(dir: &Path, n: usize) -> PathBuf {
    dir.join(format!("{LOG_FILE}.{n}"))
}

/// Rotasi bila berkas aktif sudah mencapai `max_bytes`. Arsip tertua dibuang.
pub fn rotate_if_needed(dir: &Path, max_bytes: u64, keep: usize) -> io::Result<bool> {
    let active = dir.join(LOG_FILE);
    let size = match fs::metadata(&active) {
        Ok(m) => m.len(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    if size < max_bytes {
        return Ok(false);
    }
    if keep == 0 {
        fs::remove_file(&active)?;
        return Ok(true);
    }
    let oldest = archive_path(dir, keep);
    if oldest.exists() {
        fs::remove_file(&oldest)?;
    }
    for n in (1..keep).rev() {
        let from = archive_path(dir, n);
        if from.exists() {
            fs::rename(&from, archive_path(dir, n + 1))?;
        }
    }
    fs::rename(&active, archive_path(dir, 1))?;
    Ok(true)
}

/// Tambahkan satu baris `unix_detik LEVEL kode` lalu rotasi bila perlu.
pub fn append(dir: &Path, level: Level, event: &'static str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    rotate_if_needed(dir, MAX_BYTES, KEEP)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(LOG_FILE))?;
    writeln!(file, "{now} {} {event}", level.label())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("biblionexa-logrot-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).expect("mkdir");
        p
    }

    #[test]
    fn no_rotation_below_limit() {
        let dir = temp("below");
        fs::write(dir.join(LOG_FILE), vec![b'x'; 10]).expect("write");
        assert!(!rotate_if_needed(&dir, 100, 3).expect("rotate"));
        assert!(dir.join(LOG_FILE).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotates_and_keeps_bounded_archives() {
        let dir = temp("bounded");
        for _ in 0..6 {
            fs::write(dir.join(LOG_FILE), vec![b'x'; 200]).expect("write");
            assert!(rotate_if_needed(&dir, 100, 2).expect("rotate"));
        }
        assert!(archive_path(&dir, 1).exists());
        assert!(archive_path(&dir, 2).exists());
        assert!(!archive_path(&dir, 3).exists(), "arsip melebihi KEEP");
        assert!(!dir.join(LOG_FILE).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn append_writes_code_only_line() {
        let dir = temp("append");
        append(&dir, Level::Info, "startup").expect("append");
        let text = fs::read_to_string(dir.join(LOG_FILE)).expect("read");
        assert!(text.trim_end().ends_with(" INFO startup"), "{text}");
        let _ = fs::remove_dir_all(&dir);
    }
}
