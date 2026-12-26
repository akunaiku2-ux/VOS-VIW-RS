#![no_main]

use bibsna_ingest::{
    parse_endnote_xml_cancellable, parse_pubmed_xml_cancellable, parse_xml_document,
};
use bibsna_model::{CancellationToken, ResourceLimits};
use libfuzzer_sys::fuzz_target;

fn fuzz_limits() -> ResourceLimits {
    let mut limits = ResourceLimits::default();
    limits.max_file_bytes = 64 * 1024;
    limits.max_field_chars = 4096;
    limits.max_xml_depth = 32;
    limits.max_xml_elements = 4096;
    limits
}

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let limits = fuzz_limits();
    let token = CancellationToken::new();
    let _ = parse_xml_document(&text, &limits);
    let _ = parse_pubmed_xml_cancellable(&text, &limits, &token, &None);
    let _ = parse_endnote_xml_cancellable(&text, &limits, &token, &None);
});
