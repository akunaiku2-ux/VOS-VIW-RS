//! Adapter ke engine `bibsna-*` (master §5.6, ADR-0100).
//!
//! Satu-satunya tempat UI menyentuh engine. Tidak ada algoritma baru
//! di sini: setiap fungsi hanya menyusun pemanggilan facade
//! `BibSnaEngine` dan menerjemahkan error ke teks. Bila facade belum
//! mengekspos sebuah operasi (lihat `handoff:ui-to-core` di
//! `docs/ui-inventory.md`), operasi itu ditunda, bukan diimplementasikan
//! ulang di UI.

use bibsna_core::engine::{
    AnalysisBundle, AnalyzeOptions, BibSnaEngine, CorpusStatistics, NetworkKind, PaperImportFormat,
    SelfCheckReport,
};
use bibsna_ingest::DedupConfig;
use bibsna_model::{CancellationToken, Graph, PaperRecord};
use bibsna_netgen::{KeywordField, NetworkBuildConfig};
use std::path::Path;

/// Tahun referensi untuk indeks statistik. Diset pada rilis; tidak
/// dibaca dari jam sistem agar hasil dapat direproduksi (HC-06).
pub const CURRENT_YEAR: i32 = 2026;

/// Format impor makalah yang ditawarkan UI (urutan = indeks combo).
pub const PAPER_FORMATS: [PaperImportFormat; 7] = [
    PaperImportFormat::Ris,
    PaperImportFormat::Bibtex,
    PaperImportFormat::MedlineNbib,
    PaperImportFormat::EndNoteTagged,
    PaperImportFormat::PubMedXml,
    PaperImportFormat::EndNoteXml,
    PaperImportFormat::Csv,
];

/// Label tampilan untuk format (nama produk, bukan teks terjemahan).
pub fn format_label(format: PaperImportFormat) -> &'static str {
    match format {
        PaperImportFormat::Ris => "RIS",
        PaperImportFormat::Bibtex => "BibTeX",
        PaperImportFormat::MedlineNbib => "MEDLINE (.nbib)",
        PaperImportFormat::EndNoteTagged => "EndNote tagged",
        PaperImportFormat::PubMedXml => "PubMed XML",
        PaperImportFormat::EndNoteXml => "EndNote XML",
        PaperImportFormat::Csv => "CSV (Scopus / WoS / Dimensions)",
    }
}

/// Tebak indeks format dari ekstensi file; `None` bila tidak dikenal.
pub fn format_index_for_path(path: &Path) -> Option<usize> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "ris" => Some(0),
        "bib" => Some(1),
        "nbib" => Some(2),
        "enw" => Some(3),
        "xml" => Some(4),
        "csv" => Some(6),
        _ => None,
    }
}

/// Versi engine (sumber kebenaran: `bibsna-core`).
pub fn engine_version() -> &'static str {
    BibSnaEngine::new().version()
}

/// Self-check deterministik engine (master §18).
pub fn self_check() -> SelfCheckReport {
    BibSnaEngine::new().self_check()
}

/// Ringkasan hasil impor + deduplikasi.
pub struct ImportSummary {
    pub papers: Vec<PaperRecord>,
    pub rows_read: usize,
    pub rejected: usize,
    pub parsed: usize,
}

/// Impor makalah lalu deduplikasi (layered, master §8.10).
///
/// `source_database` untuk CSV diisi `scopus` sebagai alias awal;
/// pemilihan database sumber per berkas akan ditambah di M2.
pub fn import_and_dedup(
    content: &str,
    format: PaperImportFormat,
    token: &CancellationToken,
) -> Result<ImportSummary, String> {
    let engine = BibSnaEngine::new();
    let imported = engine
        .import_papers(content, format, "scopus", token, &None)
        .map_err(|e| e.to_string())?;
    let rows_read = imported.report.rows_read;
    let rejected = imported.report.records_rejected;
    let parsed = imported.papers.len();
    let deduped = engine
        .deduplicate_papers(imported.papers, &DedupConfig::default(), token, &None)
        .map_err(|e| e.to_string())?;
    Ok(ImportSummary {
        papers: deduped.papers,
        rows_read,
        rejected,
        parsed,
    })
}

/// Bangun jaringan kata kunci (co-occurrence) lalu analisis penuh
/// (metrik, komunitas Louvain, layout VOS, sentralitas).
pub fn build_keyword_map(
    papers: &[PaperRecord],
    token: &CancellationToken,
) -> Result<(Graph, AnalysisBundle), String> {
    let engine = BibSnaEngine::new();
    let config = NetworkBuildConfig {
        min_occurrences: 2,
        ..NetworkBuildConfig::default()
    };
    let built = engine
        .build_network(
            papers,
            NetworkKind::KeywordCooccurrence(KeywordField::All),
            &config,
            token,
        )
        .map_err(|e| e.to_string())?;
    let analysis = engine
        .analyze_graph(&built.graph, &AnalyzeOptions::default(), token, &None)
        .map_err(|e| e.to_string())?;
    Ok((built.graph, analysis))
}

/// Statistik korpus (indeks h/g/m, Bradford, Lotka bila cocok).
pub fn corpus_stats(papers: &[PaperRecord]) -> CorpusStatistics {
    BibSnaEngine::new().corpus_statistics(papers, CURRENT_YEAR)
}
