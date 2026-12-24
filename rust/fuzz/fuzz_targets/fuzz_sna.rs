#![no_main]

use bibsna_ingest::{parse_gexf, parse_gml, parse_graphml, parse_pajek_net};
use bibsna_model::ResourceLimits;
use libfuzzer_sys::fuzz_target;

fn fuzz_limits() -> ResourceLimits {
    let mut limits = ResourceLimits::default();
    limits.max_file_bytes = 64 * 1024;
    limits.max_nodes = 256;
    limits.max_edges = 1024;
    limits.max_xml_depth = 32;
    limits.max_xml_elements = 4096;
    limits
}

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let limits = fuzz_limits();
    let _ = parse_gml(&text, &limits);
    let _ = parse_pajek_net(&text, &limits);
    let _ = parse_gexf(&text, &limits);
    let _ = parse_graphml(&text, &limits);
});
