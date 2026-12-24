#![no_main]

use bibsna_ingest::parse_xml_document;
use bibsna_model::ResourceLimits;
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
    let _ = parse_xml_document(&text, &fuzz_limits());
});
