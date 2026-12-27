//! `bibsna-ingest` — ingestion for the Biblionexa core.
//!
//! Parsers for bibliographic formats (multi-database CSV with alias
//! registry, RIS, BibTeX, MEDLINE, PubMed XML, EndNote XML/Tagged,
//! OpenAlex JSON), layered deduplication with audit log, universal SNA
//! importers (edge/node CSV, GML, Pajek, GEXF, GraphML, VOSviewer), and the
//! OpenAlex REST/OQL client. See `docs/formats.md` for coverage and
//! lossiness notes.

pub mod biblio;
pub mod biblio_xml;
pub mod csv_parse;
pub mod dedup;
pub mod error;
pub mod openalex_client;
pub mod openalex_parse;
pub mod report;
pub mod sna;
pub mod xml;

pub use biblio::{
    extract_year, parse_bibtex, parse_csv_bibliographic, parse_csv_bibliographic_with_mapping,
    parse_endnote_tagged, parse_medline_nbib, parse_ris, preview_csv_bibliographic,
    split_semicolon, stable_paper_id, CsvColumnMapping, CsvImportPreview, MAX_CSV_PREVIEW_ROWS,
};
pub use biblio_xml::{
    parse_endnote_xml, parse_endnote_xml_cancellable, parse_pubmed_xml,
    parse_pubmed_xml_cancellable,
};
pub use csv_parse::{parse_csv_table_cancellable, tokenize_delimited_cancellable};
pub use dedup::{
    dedup_audit_to_csv, deduplicate, deduplicate_with_decisions, DedupAuditEntry, DedupConfig,
    DedupDecision, DedupPairDecision, DedupReviewOutcome, DedupReviewedAuditEntry,
};
pub use error::{IngestError, Result};
pub use openalex_client::{
    percent_encode, validate_openalex_url, OpenAlexClient, OpenAlexConfig, OpenAlexFetchOutcome,
};
pub use openalex_parse::{
    parse_openalex_page, parse_openalex_work, reconstruct_abstract, OpenAlexPageMeta,
};
pub use report::{ColumnMappingSuggestion, FailedRow, ImportReport};
pub use sna::{
    graph_from_nodes_and_edges, parse_edge_list_csv, parse_gexf, parse_gml, parse_graphml,
    parse_node_list_csv, parse_pajek_net, parse_vosviewer_json, parse_vosviewer_map,
    EdgeColumnMapping, NodeListEntry,
};
pub use xml::{parse_xml_document, parse_xml_document_cancellable, XmlNode};

/// Crate version (matches workspace release version).
pub const VERSION: &str = "1.0.0";
