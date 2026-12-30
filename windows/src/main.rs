//! Biblionexa — workstation bibliometrik & SNA untuk Windows (AGENT-UI).
//!
//! 100% Pure Rust. Engine ada di `rust/crates/bibsna-*` (AGENT-CORE);
//! UI ini hanya konsumen melalui `state::bridge`.
//!
//! Catatan: modul ini memuat token desain yang lengkap (`theme::palette`)
//! dan helper uji; tidak semua token dikonsumsi pada M1, sehingga
//! `dead_code` diizinkan secara sengaja di level crate.
#![allow(dead_code)]

mod portable;
mod state;
mod theme;
mod ui;

use std::process::ExitCode;

/// `--self-check`: pemeriksaan engine lalu pemeriksaan UI. Satu baris per
/// pemeriksaan; kode keluar bukan nol bila ada yang gagal.
fn self_check(location: &portable::DataLocation) -> ExitCode {
    let engine = state::bridge::self_check();
    let mut all_passed = engine.passed;
    for check in &engine.checks {
        println!(
            "[{}] {}: {}",
            if check.passed { "PASS" } else { "FAIL" },
            check.name,
            check.detail
        );
    }
    for check in state::selfcheck::ui_checks(&location.data_dir) {
        all_passed &= check.passed;
        println!(
            "[{}] {}: {}",
            if check.passed { "PASS" } else { "FAIL" },
            check.name,
            check.detail
        );
    }
    if all_passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--version") {
        println!(
            "Biblionexa {} (engine {})",
            env!("CARGO_PKG_VERSION"),
            state::bridge::engine_version()
        );
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "--self-check") {
        return self_check(&portable::current_data_location());
    }

    let location = portable::current_data_location();
    // Folder data tidak bisa ditulis bukan alasan keluar diam-diam: UI menampilkan
    // dialog pilihan (master §5.18). Kegagalan dicatat tanpa jalur/isi apa pun.
    let data_problem = portable::ensure_data_dirs(&location.data_dir).err();
    let event = if data_problem.is_some() {
        "data_dir_unwritable"
    } else {
        "startup"
    };
    let level = if data_problem.is_some() {
        state::logrot::Level::Error
    } else {
        state::logrot::Level::Info
    };
    let _ = state::logrot::append(&location.data_dir.join("logs"), level, event);

    // Argumen non-flag adalah berkas yang dibuka saat start (CLI §5.19).
    let files: Vec<std::path::PathBuf> = args
        .iter()
        .filter(|a| !a.starts_with("--"))
        .map(std::path::PathBuf::from)
        .collect();

    match ui::app::run(location, files, data_problem) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Biblionexa: window failed: {e}");
            ExitCode::FAILURE
        }
    }
}
