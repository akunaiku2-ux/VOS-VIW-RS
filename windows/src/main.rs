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
        let report = state::bridge::self_check();
        for check in &report.checks {
            println!(
                "[{}] {}: {}",
                if check.passed { "PASS" } else { "FAIL" },
                check.name,
                check.detail
            );
        }
        return if report.passed {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    let location = portable::current_data_location();
    if let Err(e) = portable::ensure_data_dirs(&location.data_dir) {
        eprintln!("Biblionexa: cannot prepare data folder: {e}");
        return ExitCode::FAILURE;
    }

    match ui::app::run(location) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Biblionexa: window failed: {e}");
            ExitCode::FAILURE
        }
    }
}
