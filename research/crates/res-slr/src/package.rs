//! T2-10: reproducibility package (ZIP). Entries are stored without compression
//! so the crate needs no C or deflate backend. Import is hardened: path
//! traversal, absolute paths, duplicate names, entry-count and total-size
//! limits, and per-file SHA-256 verification against `manifest.json`.

use crate::{SlrError, SlrResult, invalid};
use res_db::sha256_hex;
use res_model::{CancellationToken, clamp_progress};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};

/// Maximum number of entries (manifest included).
pub const MAX_ENTRIES: usize = 64;
/// Maximum total uncompressed size on import (64 MiB).
pub const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
/// Maximum length of an entry name.
pub const MAX_NAME_LEN: usize = 128;
/// Name of the manifest entry.
pub const MANIFEST_NAME: &str = "manifest.json";

/// Files the package is expected to carry (T2-10 list). Others are allowed but reported.
pub const EXPECTED_FILES: [&str; 9] = [
    "search_queries.json",
    "papers.json",
    "dedup_log.json",
    "screening_decisions.json",
    "screening_audit_log.json",
    "prisma_summary.json",
    "extraction_matrix.csv",
    "appraisal.json",
    "analysis_params_and_seeds.json",
];

/// Validate an entry name: relative, ASCII, no traversal, no backslashes.
pub fn safe_entry_name(name: &str) -> SlrResult<()> {
    if name.is_empty() || name.len() > MAX_NAME_LEN {
        return invalid("entry name must be 1..=128 bytes");
    }
    if name.starts_with('/') || name.contains('\\') || name.contains(':') {
        return invalid(format!("unsafe entry name '{name}'"));
    }
    for part in name.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return invalid(format!("unsafe path component in '{name}'"));
        }
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/'))
    {
        return invalid(format!("entry name '{name}' has disallowed characters"));
    }
    Ok(())
}

fn stored_options() -> zip::write::SimpleFileOptions {
    zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)
}

/// Build the archive. `created_at_ms` is UTC Unix milliseconds supplied by the caller.
pub fn build_package(
    files: &[(String, Vec<u8>)],
    engine_version: &str,
    created_at_ms: i64,
) -> SlrResult<Vec<u8>> {
    build_package_observed(
        files,
        engine_version,
        created_at_ms,
        &CancellationToken::new(),
        &mut |_| {},
    )
}

/// [`build_package`] with cancellation (RES-HC-10: checked before each entry)
/// and progress `0.0..=1.0`, reported once per entry and once at completion.
pub fn build_package_observed(
    files: &[(String, Vec<u8>)],
    engine_version: &str,
    created_at_ms: i64,
    cancel: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> SlrResult<Vec<u8>> {
    cancel.checkpoint()?;
    progress(0.0);
    if files.len() + 1 > MAX_ENTRIES {
        return invalid(format!("package exceeds {MAX_ENTRIES} entries"));
    }
    let mut seen = BTreeSet::new();
    let mut total: u64 = 0;
    for (name, data) in files {
        safe_entry_name(name)?;
        if name == MANIFEST_NAME {
            return invalid("manifest.json is reserved");
        }
        if !seen.insert(name.as_str()) {
            return invalid(format!("duplicate entry '{name}'"));
        }
        total = total
            .checked_add(data.len() as u64)
            .ok_or_else(|| SlrError::InvalidInput("package size overflow".into()))?;
    }
    if total > MAX_TOTAL_BYTES {
        return invalid("package exceeds the total size limit");
    }
    let entries: Vec<Value> = files
        .iter()
        .map(|(name, data)| json!({"name": name, "sha256": sha256_hex(data), "bytes": data.len()}))
        .collect();
    let manifest = json!({
        "engine_version": engine_version,
        "created_at_ms_utc": created_at_ms,
        "files": entries,
    });
    let manifest_bytes =
        serde_json::to_vec_pretty(&manifest).map_err(|e| SlrError::InvalidInput(e.to_string()))?;

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer.start_file(MANIFEST_NAME, stored_options())?;
    writer
        .write_all(&manifest_bytes)
        .map_err(|e| SlrError::InvalidInput(e.to_string()))?;
    let count = files.len().max(1) as f64;
    for (index, (name, data)) in files.iter().enumerate() {
        cancel.checkpoint()?;
        writer.start_file(name.as_str(), stored_options())?;
        writer
            .write_all(data)
            .map_err(|e| SlrError::InvalidInput(e.to_string()))?;
        progress(clamp_progress((index + 1) as f64 / count));
    }
    let bytes = writer.finish()?.into_inner();
    progress(1.0);
    Ok(bytes)
}

/// Import an archive. Every file is checked against the manifest SHA-256.
/// Returns the verified payload files (manifest excluded).
pub fn read_package(bytes: &[u8]) -> SlrResult<Vec<(String, Vec<u8>)>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() > MAX_ENTRIES {
        return invalid(format!("archive has more than {MAX_ENTRIES} entries"));
    }
    let mut names = BTreeSet::new();
    let mut declared_total: u64 = 0;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let name = entry.name()?.to_string();
        safe_entry_name(&name)?;
        if !names.insert(name.clone()) {
            return invalid(format!("duplicate entry '{name}'"));
        }
        declared_total = declared_total.saturating_add(entry.size());
        if declared_total > MAX_TOTAL_BYTES {
            return invalid("archive exceeds the total size limit");
        }
    }

    let manifest_bytes = read_entry(&mut archive, MANIFEST_NAME)?;
    let manifest: Value = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| SlrError::InvalidInput(format!("manifest.json: {e}")))?;
    let listed = manifest
        .get("files")
        .and_then(Value::as_array)
        .ok_or_else(|| SlrError::InvalidInput("manifest.json has no files list".into()))?;

    let mut payload = Vec::new();
    for name in names.iter().filter(|n| n.as_str() != MANIFEST_NAME) {
        let data = read_entry(&mut archive, name)?;
        let expected = listed
            .iter()
            .find(|f| f.get("name").and_then(Value::as_str) == Some(name.as_str()))
            .and_then(|f| f.get("sha256").and_then(Value::as_str))
            .ok_or_else(|| {
                SlrError::InvalidInput(format!("'{name}' is not listed in the manifest"))
            })?;
        if sha256_hex(&data) != expected {
            return invalid(format!("checksum mismatch for '{name}'"));
        }
        payload.push((name.clone(), data));
    }
    Ok(payload)
}

fn read_entry<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    name: &str,
) -> SlrResult<Vec<u8>> {
    let entry = archive.by_name(name)?;
    let limit = MAX_TOTAL_BYTES;
    let mut buffer = Vec::new();
    // Read at most one byte past the limit so a lying size header cannot exhaust memory.
    entry.take(limit + 1).read_to_end(&mut buffer)?;
    if buffer.len() as u64 > limit {
        return invalid(format!("'{name}' exceeds the size limit"));
    }
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<(String, Vec<u8>)> {
        vec![
            ("papers.json".to_string(), b"[]".to_vec()),
            ("extraction_matrix.csv".to_string(), b"a,b\n1,2\n".to_vec()),
        ]
    }

    #[test]
    fn round_trip_verifies_checksums() -> SlrResult<()> {
        let bytes = build_package(&sample(), "res-slr 1.0.0", 1_700_000_000_000)?;
        let back = read_package(&bytes)?;
        // read_package returns entries in deterministic (sorted) name order.
        let mut expected = sample();
        expected.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(back, expected);
        Ok(())
    }

    #[test]
    fn traversal_and_absolute_names_are_rejected() {
        assert!(safe_entry_name("../evil.json").is_err());
        assert!(safe_entry_name("/etc/passwd").is_err());
        assert!(safe_entry_name("a\\b.json").is_err());
        assert!(safe_entry_name("C:x.json").is_err());
        assert!(safe_entry_name("ok/file.json").is_ok());
    }

    #[test]
    fn duplicate_and_reserved_names_are_rejected() {
        let dup = vec![
            ("a.json".to_string(), vec![]),
            ("a.json".to_string(), vec![]),
        ];
        assert!(build_package(&dup, "v", 0).is_err());
        let reserved = vec![(MANIFEST_NAME.to_string(), vec![])];
        assert!(build_package(&reserved, "v", 0).is_err());
    }

    #[test]
    fn too_many_entries_are_rejected() {
        let many: Vec<(String, Vec<u8>)> = (0..MAX_ENTRIES)
            .map(|i| (format!("f{i}.json"), vec![]))
            .collect();
        assert!(build_package(&many, "v", 0).is_err());
    }

    #[test]
    fn non_zip_input_is_rejected() {
        assert!(read_package(b"not a zip").is_err());
    }

    #[test]
    fn expected_file_list_is_complete() {
        assert_eq!(EXPECTED_FILES.len(), 9);
    }

    #[test]
    fn cancelled_package_build_is_rejected_before_writing() {
        let token = CancellationToken::new();
        token.cancel();
        let err =
            build_package_observed(&sample(), "v", 0, &token, &mut |_| {}).expect_err("cancelled");
        assert!(matches!(
            err,
            SlrError::Model(res_model::ModelError::Cancelled)
        ));
    }

    #[test]
    fn package_build_reports_monotone_progress_ending_at_one() {
        let mut seen: Vec<f64> = Vec::new();
        let bytes =
            build_package_observed(&sample(), "v", 0, &CancellationToken::new(), &mut |f| {
                seen.push(f)
            })
            .expect("build");
        assert!(!bytes.is_empty());
        assert_eq!(seen.last(), Some(&1.0));
        assert!(seen.windows(2).all(|w| w[0] <= w[1]));
        assert!(seen.iter().all(|f| (0.0..=1.0).contains(f)));
    }
}

#[cfg(test)]
mod property_tests {
    //! §31.4 metamorphic package relations: export-import round-trips the
    //! supported data, entry order does not matter, and renaming a file
    //! does not change its payload bytes.
    use super::*;
    use std::collections::BTreeMap;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        fn below(&mut self, n: u64) -> u64 {
            if n == 0 { 0 } else { self.next() % n }
        }
    }

    fn as_map(files: &[(String, Vec<u8>)]) -> BTreeMap<String, Vec<u8>> {
        files.iter().cloned().collect()
    }

    #[test]
    fn package_roundtrip_preserves_files_regardless_of_order() {
        let mut rng = Rng(0x5EED_0041);
        for case in 0..60 {
            let count = 1 + rng.below(6) as usize;
            let files: Vec<(String, Vec<u8>)> = (0..count)
                .map(|i| {
                    let len = rng.below(300) as usize;
                    let bytes: Vec<u8> = (0..len).map(|_| rng.below(251) as u8).collect();
                    (format!("file{i}.dat"), bytes)
                })
                .collect();
            let archive = build_package(&files, "property-test", 1_700_000_000_000)
                .unwrap_or_else(|e| panic!("case {case}: build: {e:?}"));
            let read_back =
                read_package(&archive).unwrap_or_else(|e| panic!("case {case}: read: {e:?}"));
            assert_eq!(as_map(&read_back), as_map(&files), "case {case} round-trip");

            let mut permuted = files.clone();
            permuted.reverse();
            for i in (1..permuted.len()).rev() {
                let j = rng.below((i + 1) as u64) as usize;
                permuted.swap(i, j);
            }
            let archive2 = build_package(&permuted, "property-test", 1_700_000_000_000)
                .expect("permuted build");
            assert_eq!(
                as_map(&read_package(&archive2).expect("permuted read")),
                as_map(&files),
                "case {case} order invariance"
            );
        }
    }

    #[test]
    fn package_rename_preserves_payload_bytes() {
        let files: Vec<(String, Vec<u8>)> = vec![
            ("before.json".into(), b"{\"a\":1}".to_vec()),
            ("other.bin".into(), vec![1, 2, 3, 4]),
        ];
        let archive = build_package(&files, "property-test", 1_700_000_000_000).expect("build");
        let read_back = as_map(&read_package(&archive).expect("read"));
        assert_eq!(read_back["before.json"], b"{\"a\":1}".to_vec());
        let renamed: Vec<(String, Vec<u8>)> = files
            .iter()
            .map(|(name, data)| {
                let name = if name == "before.json" {
                    "after.json".to_string()
                } else {
                    name.clone()
                };
                (name, data.clone())
            })
            .collect();
        let archive2 =
            build_package(&renamed, "property-test", 1_700_000_000_000).expect("build renamed");
        let read_back2 = as_map(&read_package(&archive2).expect("read renamed"));
        assert_eq!(read_back2["after.json"], read_back["before.json"]);
        assert_eq!(read_back2["other.bin"], read_back["other.bin"]);
    }

    #[test]
    fn extreme_compression_ratio_entry_reads_under_declared_caps() -> SlrResult<()> {
        // \u{a7}36.5 case 6: 1 MiB of zeros deflates to ~1 KiB (ratio well
        // above 100:1). The declared-size caps, not the ratio, bound the
        // read; the payload must still round-trip byte-exact.
        use std::io::Write as _;
        let payload = vec![0u8; 1024 * 1024];
        let manifest = format!(
            "{{\"files\": [{{\"name\": \"zeros.bin\", \"sha256\": \"{}\"}}]}}",
            sha256_hex(&payload)
        );
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let deflated = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer
            .start_file("zeros.bin", deflated)
            .expect("start payload");
        writer.write_all(&payload).expect("write payload");
        writer
            .start_file(MANIFEST_NAME, zip::write::SimpleFileOptions::default())
            .expect("start manifest");
        writer
            .write_all(manifest.as_bytes())
            .expect("write manifest");
        let archive = writer.finish().expect("finish zip").into_inner();
        assert!(
            archive.len() < payload.len() / 100,
            "fixture must really be high-ratio ({} bytes)",
            archive.len()
        );
        let files = read_package(&archive)?;
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, "zeros.bin");
        assert_eq!(files[0].1, payload);
        Ok(())
    }
}
