//! `bibsna-db` — SQLite persistence (rusqlite bundled).

/// Crate version (matches workspace release version).
pub const VERSION: &str = "1.0.0";

/// Runtime SQLite version string of the bundled library.
pub fn sqlite_runtime_version() -> String {
    let conn = rusqlite::Connection::open_in_memory().expect("in-memory sqlite");
    conn.query_row("SELECT sqlite_version()", [], |row| row.get::<_, String>(0))
        .expect("sqlite_version query")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_runtime_version_meets_requirement() {
        let version = sqlite_runtime_version();
        println!("SQLITE_VERSION={version}");
        let parts: Vec<u64> = version
            .split('.')
            .map(|p| {
                p.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
            })
            .map(|s| s.parse::<u64>().unwrap_or(0))
            .collect();
        assert!(parts.len() >= 2, "unparsable sqlite version: {version}");
        let meets = parts[0] > 3 || (parts[0] == 3 && parts[1] >= 54);
        assert!(meets, "bundled SQLite {version} < 3.54 (RUSTSEC-2026-0459)");
    }
}
