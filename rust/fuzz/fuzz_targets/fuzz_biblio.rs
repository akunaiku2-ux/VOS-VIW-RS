#![no_main]

use bibsna_ingest::{
    parse_bibtex, parse_csv_bibliographic, parse_endnote_tagged, parse_medline_nbib, parse_ris,
};
use bibsna_model::{CancellationToken, ResourceLimits};
use libfuzzer_sys::fuzz_target;

fn fuzz_limits() -> ResourceLimits {
    let mut limits = ResourceLimits::default();
    limits.max_file_bytes = 64 * 1024;
    limits.max_records = 256;
    limits.max_field_chars = 4096;
    limits
}

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let limits = fuzz_limits();
    let token = CancellationToken::new();
    let _ = parse_ris(&text, &limits, &token, &None);
    let _ = parse_bibtex(&text, &limits, &token, &None);
    let _ = parse_medline_nbib(&text, &limits, &token, &None);
    let _ = parse_endnote_tagged(&text, &limits, &token, &None);
    let _ = parse_csv_bibliographic(&text, "scopus", &limits, &token, &None);
});
