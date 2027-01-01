#![no_main]

use libfuzzer_sys::fuzz_target;
use res_tabular::{import_bytes, list_sheets, ImportOptions};

fuzz_target!(|data: &[u8]| {
    // Default dispatch (magic sniffing + delimited fallback) plus the
    // parser-heavy explicit format hints. Any panic here is a bug:
    // untrusted files must always produce Ok or a typed Err.
    let options = ImportOptions::default();
    let _ = import_bytes(data, &options);
    for format in ["dta", "sav", "por", "xlsx", "csv"] {
        let hinted = ImportOptions {
            format: Some(format.to_string()),
            ..ImportOptions::default()
        };
        let _ = import_bytes(data, &hinted);
    }
    let _ = list_sheets(data, None);
    let _ = list_sheets(data, Some("xlsx"));
});
