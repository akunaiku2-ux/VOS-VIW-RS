//! Adapter ke engine `bibsna-*` (master §5.6, ADR-0100).
//!
//! Satu-satunya tempat UI menyentuh engine. Tidak ada algoritma baru
//! di sini: setiap fungsi hanya menyusun pemanggilan facade
//! `BibSnaEngine` dan menerjemahkan error ke teks. Bila facade belum
//! mengekspos sebuah operasi (lihat `handoff:ui-to-core` di
//! `docs/ui-inventory.md`), operasi itu ditunda, bukan diimplementasikan
//! ulang di UI.

use bibsna_core::engine::{
    AnalysisBundle, AnalyzeOptions, BibSnaEngine, CorpusStatistics, LayoutKind, MapFormat,
    NetworkKind, PaperImportFormat, SelfCheckReport,
};
use bibsna_ingest::DedupConfig;
use bibsna_model::{CancellationToken, Graph, PaperRecord};
use bibsna_netgen::{KeywordField, NetworkBuildConfig};
use bibsna_render::GraphExportFormat;
use std::fs::File;
use std::io::Write;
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

/// Format peta yang ditawarkan layar Export (urutan = indeks radio).
pub const MAP_FORMATS: [MapFormat; 3] = [MapFormat::Svg, MapFormat::Pdf, MapFormat::Png];

/// Resolusi PNG yang ditawarkan (DPI); SVG dan PDF tetap vektor.
pub const EXPORT_DPI: [f64; 3] = [150.0, 300.0, 600.0];

/// Label tampilan format peta (nama produk).
pub fn map_format_label(format: MapFormat) -> &'static str {
    match format {
        MapFormat::Svg => "SVG",
        MapFormat::Pdf => "PDF",
        MapFormat::Png => "PNG",
    }
}

/// Ekstensi berkas untuk format peta.
pub fn map_format_extension(format: MapFormat) -> &'static str {
    match format {
        MapFormat::Svg => "svg",
        MapFormat::Pdf => "pdf",
        MapFormat::Png => "png",
    }
}

/// Render peta dari graf + hasil analisis. Posisi dan komunitas sejajar
/// dengan urutan node graf. PNG memakai `dpi`; format lain mengabaikannya.
pub fn render_map_bytes(
    graph: &Graph,
    analysis: &AnalysisBundle,
    format: MapFormat,
    dpi: f64,
) -> Result<Vec<u8>, String> {
    let engine = BibSnaEngine::new();
    let positions = analysis.layout.positions.as_slice();
    let clusters = Some(analysis.communities.assignment.as_slice());
    let bytes = match format {
        MapFormat::Png => engine.render_map_with_dpi(graph, positions, clusters, None, format, dpi),
        _ => engine.render_map(graph, positions, clusters, None, format),
    };
    bytes.map_err(|e| e.to_string())
}

/// Tulis berkas secara atomik: data ke berkas sementara lalu ganti nama.
/// Bila gagal (misalnya disk penuh), berkas tujuan lama tetap utuh.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "invalid file name".to_string())?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let tmp = dir.join(format!(".{name}.part"));
    match write_then_rename(&tmp, path, bytes) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e.to_string())
        }
    }
}

fn write_then_rename(tmp: &Path, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = File::create(tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(tmp, path)
}

/// Layout yang ditawarkan Inspector (urutan = indeks radio).
pub const LAYOUTS: [LayoutKind; 3] = [
    LayoutKind::Vos,
    LayoutKind::ForceAtlas2,
    LayoutKind::FruchtermanReingold,
];

/// Nama layout untuk tampilan (nama algoritma, bukan terjemahan).
pub fn layout_label(layout: LayoutKind) -> &'static str {
    match layout {
        LayoutKind::Vos => "VOS",
        LayoutKind::ForceAtlas2 => "ForceAtlas2",
        LayoutKind::FruchtermanReingold => "Fruchterman–Reingold",
    }
}

/// Analisis ulang graf dengan opsi dari Inspector (layout, seed, resolusi).
pub fn reanalyze(
    graph: &Graph,
    options: &AnalyzeOptions,
    token: &CancellationToken,
) -> Result<(Graph, AnalysisBundle), String> {
    let analysis = BibSnaEngine::new()
        .analyze_graph(graph, options, token, &None)
        .map_err(|e| e.to_string())?;
    Ok((graph.clone(), analysis))
}

/// Format ekspor graf (urutan = indeks radio).
pub const GRAPH_FORMATS: [GraphExportFormat; 6] = [
    GraphExportFormat::Gexf,
    GraphExportFormat::Graphml,
    GraphExportFormat::Gml,
    GraphExportFormat::Pajek,
    GraphExportFormat::EdgeCsv,
    GraphExportFormat::VosJson,
];

/// Label tampilan format graf (nama format, bukan terjemahan).
pub fn graph_format_label(format: GraphExportFormat) -> &'static str {
    match format {
        GraphExportFormat::Gexf => "GEXF",
        GraphExportFormat::Graphml => "GraphML",
        GraphExportFormat::Gml => "GML",
        GraphExportFormat::Pajek => "Pajek (.net)",
        GraphExportFormat::EdgeCsv => "Edge CSV",
        GraphExportFormat::VosJson => "VOS JSON",
    }
}

/// Ekspor graf lewat facade sebagai byte UTF-8.
pub fn export_graph_bytes(graph: &Graph, format: GraphExportFormat) -> Result<Vec<u8>, String> {
    BibSnaEngine::new()
        .export_graph(graph, format)
        .map(String::into_bytes)
        .map_err(|e| e.to_string())
}

/// Indeks node dalam ego network (W-05) dari node `seed` sampai `hops` lompatan.
pub fn ego_indices(graph: &Graph, seed: usize, hops: usize) -> Result<Vec<usize>, String> {
    let seed_id = graph
        .nodes
        .get(seed)
        .ok_or("seed out of range")?
        .id
        .as_str();
    BibSnaEngine::new()
        .ego_network(graph, seed_id, hops, &CancellationToken::new(), &None)
        .map(|ego| ego.nodes.iter().map(|n| n.index).collect())
        .map_err(|e| e.to_string())
}

/// Jalur terpendek tak berbobot (W-05). `Ok(None)` bila tidak terhubung.
pub fn path_indices(
    graph: &Graph,
    source: usize,
    target: usize,
) -> Result<Option<Vec<usize>>, String> {
    let (Some(src), Some(dst)) = (graph.nodes.get(source), graph.nodes.get(target)) else {
        return Err("node out of range".to_string());
    };
    BibSnaEngine::new()
        .shortest_path(
            graph,
            &src.id,
            &dst.id,
            false,
            &CancellationToken::new(),
            &None,
        )
        .map(|p| p.reachable.then_some(p.path))
        .map_err(|e| e.to_string())
}

/// Penanda boolean per node dari daftar indeks (indeks di luar jangkauan diabaikan).
pub fn mark(len: usize, indices: &[usize]) -> Vec<bool> {
    let mut out = vec![false; len];
    for &i in indices {
        if let Some(slot) = out.get_mut(i) {
            *slot = true;
        }
    }
    out
}
