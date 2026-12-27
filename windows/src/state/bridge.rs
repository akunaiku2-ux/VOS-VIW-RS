//! Adapter ke engine `bibsna-*` (master §5.6, ADR-0100).
//!
//! Satu-satunya tempat UI menyentuh engine. Tidak ada algoritma baru
//! di sini: setiap fungsi hanya menyusun pemanggilan facade
//! `BibSnaEngine` dan menerjemahkan error ke teks. Bila facade belum
//! mengekspos sebuah operasi (lihat `handoff:ui-to-core` di
//! `docs/ui-inventory.md`), operasi itu ditunda, bukan diimplementasikan
//! ulang di UI.

use crate::state::builder::{BuilderSettings, ProjectionKind, Unit};
use bibsna_core::engine::{
    AnalysisBundle, AnalyzeOptions, BibSnaEngine, CorpusStatistics, LayoutKind, MapFormat,
    NetworkKind, PaperImportFormat, SelfCheckReport,
};
use bibsna_core::{BipartiteEdge, EngineConfig, MAX_RAYON_THREADS, MIN_RAYON_THREADS};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Jumlah thread pekerja yang dipilih di Settings (W-10). 0 = pool global default.
static THREADS: AtomicUsize = AtomicUsize::new(0);

/// Jumlah thread default: inti CPU, dibatasi ke rentang yang diterima engine.
pub fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(MIN_RAYON_THREADS, MAX_RAYON_THREADS)
}

/// Menerapkan jumlah thread untuk operasi berikutnya; mengembalikan nilai terpasang.
pub fn set_threads(n: usize) -> usize {
    let n = n.clamp(MIN_RAYON_THREADS, MAX_RAYON_THREADS);
    THREADS.store(n, Ordering::Relaxed);
    n
}

/// Engine dengan pool khusus sesuai pilihan thread (sekali per operasi).
fn engine() -> BibSnaEngine {
    match THREADS.load(Ordering::Relaxed) {
        0 => BibSnaEngine::new(),
        n => BibSnaEngine::with_config(EngineConfig {
            rayon_threads: Some(n),
            ..EngineConfig::default()
        })
        .unwrap_or_else(|_| BibSnaEngine::new()),
    }
}
use bibsna_ingest::DedupConfig;
use bibsna_model::{CancellationToken, Graph, PaperRecord};
use bibsna_netgen::{KeywordField, NetworkBuildConfig};
use bibsna_render::GraphExportFormat;
use bibsna_stats::{collect_term_years, Burst, ThemeMetrics, TrendTopic};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Berkas proyek di `data/projects/*.json` (W-01).
#[derive(Serialize, Deserialize)]
pub struct ProjectFile {
    pub name: String,
    pub papers: Vec<PaperRecord>,
}

/// Ringkasan satu proyek untuk daftar.
#[derive(Clone)]
pub struct ProjectEntry {
    pub stem: String,
    pub path: PathBuf,
    pub bytes: u64,
}

/// Folder proyek di dalam direktori data.
pub fn project_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("projects")
}

/// Penanda galat bila berkas proyek hilang (UI menampilkan "cari ulang").
pub const PROJECT_NOT_FOUND: &str = "project-not-found";

/// Nama berkas aman dari teks bebas (huruf, angka, spasi, `-`, `_`).
pub fn sanitize_project_name(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(60)
        .collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        "project".to_string()
    } else {
        cleaned
    }
}

/// Daftar proyek (berkas `.json`), urut nama.
pub fn list_projects(dir: &Path) -> Result<Vec<ProjectEntry>, String> {
    let read = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut out = Vec::new();
    for entry in read.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        out.push(ProjectEntry {
            stem: stem.to_string(),
            path,
            bytes,
        });
    }
    out.sort_by(|a, b| a.stem.cmp(&b.stem));
    Ok(out)
}

/// Simpan makalah sebagai proyek baru; nama bentrok diberi akhiran `(n)`.
pub fn save_project(dir: &Path, name: &str, papers: &[PaperRecord]) -> Result<PathBuf, String> {
    let base = sanitize_project_name(name);
    let mut path = dir.join(format!("{base}.json"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base} ({n}).json"));
        n += 1;
    }
    let file = ProjectFile {
        name: base,
        papers: papers.to_vec(),
    };
    let bytes = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
    write_atomic(&path, &bytes)?;
    Ok(path)
}

/// Muat proyek; berkas hilang dilaporkan sebagai `PROJECT_NOT_FOUND`.
pub fn load_project(path: &Path) -> Result<ProjectFile, String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(PROJECT_NOT_FOUND.to_string());
        }
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Hapus berkas proyek.
pub fn delete_project(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Parameter Kleinberg untuk burst kata kunci (skala s, gamma), sama dengan default CORE.
const BURST_SCALE: f64 = 2.0;
const BURST_GAMMA: f64 = 1.0;
/// Kata kunci dengan minimal sejumlah dokumen yang diuji burst.
const BURST_MIN_DOCS: u64 = 3;
const BURST_TOP_TERMS: usize = 10;
const BURST_ROWS_MAX: usize = 20;
/// Batas rentang tahun agar tahun salah ketik tidak membuat deret raksasa.
const BURST_MAX_SPAN: i32 = 200;

/// Jumlah topik tren yang ditampilkan dan ambang kemunculan minimal (W-07).
const TREND_TOP_N: usize = 20;
const TREND_MIN_TOTAL: usize = 3;

/// Topik tren kata kunci (W-07) lewat `trend_topics` CORE. Hanya menyusun
/// data per istilah dan tahun; perankingan dilakukan engine.
pub fn trend_topics_for(
    papers: &[PaperRecord],
    token: &CancellationToken,
) -> Result<Vec<TrendTopic>, String> {
    let Some(end_year) = papers.iter().filter_map(|p| p.publication_year).max() else {
        return Ok(Vec::new());
    };
    let term_years = collect_term_years(papers, |p| {
        let terms: BTreeSet<String> = p
            .author_keywords
            .iter()
            .chain(p.index_keywords.iter())
            .map(|k| k.trim().to_lowercase())
            .filter(|k| !k.is_empty())
            .collect();
        terms.into_iter().collect()
    });
    engine()
        .trend_topics(
            &term_years,
            end_year,
            TREND_TOP_N,
            TREND_MIN_TOTAL,
            token,
            &None,
        )
        .map_err(|e| e.to_string())
}

/// Satu interval burst milik sebuah kata kunci (W-07).
pub struct KeywordBurst {
    pub term: String,
    pub burst: Burst,
}

/// Validasi OQL OpenAlex (gratis, W-03). Vonis server dikembalikan apa adanya.
pub fn openalex_validate(
    query: &str,
    api_key: Option<&str>,
    token: &CancellationToken,
) -> Result<String, String> {
    engine()
        .validate_oql(query, api_key, token)
        .map_err(|e| e.to_string())
}

/// Ambil satu halaman OQL OpenAlex (W-03). Kunci API hanya untuk panggilan ini.
pub fn openalex_fetch_page(
    query: &str,
    per_page: usize,
    api_key: Option<&str>,
    token: &CancellationToken,
) -> Result<ImportSummary, String> {
    let outcome = engine()
        .execute_oql(query, per_page, None, api_key, token, &None)
        .map_err(|e| e.to_string())?;
    let parsed = outcome.records.len();
    Ok(ImportSummary {
        pre_dedup: outcome.records.clone(),
        audit: Vec::new(),
        papers: outcome.records,
        partial: outcome.partial,
        rows_read: parsed,
        rejected: 0,
        parsed,
    })
}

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
    engine().version()
}

/// Self-check deterministik engine (master §18).
pub fn self_check() -> SelfCheckReport {
    engine().self_check()
}

/// Ringkasan hasil impor + deduplikasi.
pub struct ImportSummary {
    pub papers: Vec<PaperRecord>,
    /// Makalah sebelum deduplikasi (untuk Undo di wizard W-02).
    pub pre_dedup: Vec<PaperRecord>,
    /// Audit deduplikasi per pasangan (W-02).
    pub audit: Vec<bibsna_ingest::DedupAuditEntry>,
    /// True when an OpenAlex page was cut short by the server (W-03).
    pub partial: bool,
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
    import_and_dedup_many(&[(content, format)], token)
}

/// Impor beberapa berkas sekaligus (seret-banyak-berkas, W-01/W-02): setiap
/// berkas diurai, hasilnya digabung, lalu deduplikasi dijalankan sekali.
/// Dengan begitu impor berurutan tidak saling menimpa.
pub fn import_and_dedup_many(
    files: &[(&str, PaperImportFormat)],
    token: &CancellationToken,
) -> Result<ImportSummary, String> {
    let engine = engine();
    let mut all: Vec<PaperRecord> = Vec::new();
    let mut rows_read = 0;
    let mut rejected = 0;
    for (content, format) in files {
        let imported = engine
            .import_papers(content, *format, "scopus", token, &None)
            .map_err(|e| e.to_string())?;
        rows_read += imported.report.rows_read;
        rejected += imported.report.records_rejected;
        all.extend(imported.papers);
    }
    let parsed = all.len();
    let pre_dedup = all.clone();
    let deduped = engine
        .deduplicate_papers(all, &DedupConfig::default(), token, &None)
        .map_err(|e| e.to_string())?;
    Ok(ImportSummary {
        papers: deduped.papers,
        pre_dedup,
        audit: deduped.audit,
        partial: false,
        rows_read,
        rejected,
        parsed,
    })
}

/// Terapkan keputusan review per pasangan (W-02, ADR-0028) pada kandidat hasil
/// `import_and_dedup_many`. Setiap kandidat `audit` menerima satu keputusan
/// (`decisions` sejajar dengan `audit`); `audit_index` selalu disertakan agar
/// pasangan dengan ID duplikat tetap tidak ambigu.
pub fn review_dedup(
    pre_dedup: Vec<PaperRecord>,
    audit: &[bibsna_ingest::DedupAuditEntry],
    decisions: &[bibsna_ingest::DedupDecision],
    token: &CancellationToken,
) -> Result<Vec<PaperRecord>, String> {
    let pairs: Vec<bibsna_ingest::DedupPairDecision> = audit
        .iter()
        .zip(decisions)
        .enumerate()
        .map(|(i, (entry, decision))| bibsna_ingest::DedupPairDecision {
            record_a: entry.record_a.clone(),
            record_b: entry.record_b.clone(),
            decision: *decision,
            audit_index: Some(i),
        })
        .collect();
    engine()
        .deduplicate_papers_with_decisions(
            pre_dedup,
            audit,
            &pairs,
            &DedupConfig::default(),
            token,
            &None,
        )
        .map(|outcome| outcome.papers)
        .map_err(|e| e.to_string())
}

/// Bangun jaringan kata kunci (co-occurrence) lalu analisis penuh
/// (metrik, komunitas Louvain, layout VOS, sentralitas).
pub fn build_keyword_map(
    papers: &[PaperRecord],
    token: &CancellationToken,
) -> Result<(Graph, AnalysisBundle), String> {
    let engine = engine();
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

/// Tema Callon dari graf kata kunci + komunitas Louvain, dan burst kata kunci.
/// Dipanggil saat impor selesai; kegagalan dikembalikan sebagai teks.
pub fn callon_and_bursts(
    papers: &[PaperRecord],
    token: &CancellationToken,
) -> Result<(Vec<ThemeMetrics>, Vec<KeywordBurst>), String> {
    let engine = engine();
    let (graph, analysis) = build_keyword_map(papers, token)?;
    let themes = engine
        .callon_themes(&graph, &analysis.communities.assignment, token, &None)
        .map_err(|e| e.to_string())?;
    let bursts = keyword_bursts(papers, token)?;
    Ok((themes, bursts))
}

/// Burst per kata kunci (author + index keywords, huruf kecil) dari jumlah
/// dokumen per tahun publikasi.
fn keyword_bursts(
    papers: &[PaperRecord],
    token: &CancellationToken,
) -> Result<Vec<KeywordBurst>, String> {
    let mut per_term: BTreeMap<String, BTreeMap<i32, u64>> = BTreeMap::new();
    let mut min_year = i32::MAX;
    let mut max_year = i32::MIN;
    for paper in papers {
        let Some(year) = paper.publication_year else {
            continue;
        };
        min_year = min_year.min(year);
        max_year = max_year.max(year);
        let terms: BTreeSet<String> = paper
            .author_keywords
            .iter()
            .chain(paper.index_keywords.iter())
            .map(|k| k.trim().to_lowercase())
            .filter(|k| !k.is_empty())
            .collect();
        for term in terms {
            *per_term.entry(term).or_default().entry(year).or_insert(0) += 1;
        }
    }
    if per_term.is_empty() || min_year >= max_year || max_year - min_year > BURST_MAX_SPAN {
        return Ok(Vec::new());
    }
    let years: Vec<i32> = (min_year..=max_year).collect();
    let mut ranked: Vec<(String, u64)> = per_term
        .iter()
        .map(|(term, by_year)| (term.clone(), by_year.values().sum::<u64>()))
        .filter(|(_, docs)| *docs >= BURST_MIN_DOCS)
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(BURST_TOP_TERMS);

    let engine = engine();
    let mut out = Vec::new();
    for (term, _) in ranked {
        let by_year = &per_term[&term];
        let counts: Vec<u64> = years
            .iter()
            .map(|y| by_year.get(y).copied().unwrap_or(0))
            .collect();
        let bursts = engine
            .detect_bursts(&years, &counts, BURST_SCALE, BURST_GAMMA, token, &None)
            .map_err(|e| e.to_string())?;
        out.extend(bursts.into_iter().map(|burst| KeywordBurst {
            term: term.clone(),
            burst,
        }));
    }
    out.sort_by(|a, b| b.burst.weight.total_cmp(&a.burst.weight));
    out.truncate(BURST_ROWS_MAX);
    Ok(out)
}

/// Statistik korpus (indeks h/g/m, Bradford, Lotka bila cocok).
pub fn corpus_stats(papers: &[PaperRecord]) -> CorpusStatistics {
    engine().corpus_statistics(papers, CURRENT_YEAR)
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
    let engine = engine();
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

/// Analisis ulang dengan komunitas Leiden sebagai pengganti Louvain bila
/// `use_leiden` (W-06). Layout dan metrik tetap dari `reanalyze`.
pub fn reanalyze_with_leiden(
    graph: &Graph,
    options: &AnalyzeOptions,
    use_leiden: bool,
    token: &CancellationToken,
) -> Result<(Graph, AnalysisBundle), String> {
    let (graph, mut analysis) = reanalyze(graph, options, token)?;
    if use_leiden {
        analysis.communities = engine()
            .leiden(&graph, options.resolution, options.seed, token, &None)
            .map_err(|e| e.to_string())?;
    }
    Ok((graph, analysis))
}

/// Bangun peta sesuai pengaturan Map Builder (W-04), lalu analisis dengan
/// opsi default. Unit `Terms` memakai `term_network` (NLP + thesaurus).
pub fn build_map(
    papers: &[PaperRecord],
    settings: &BuilderSettings,
    token: &CancellationToken,
) -> Result<(Graph, AnalysisBundle), String> {
    let engine = engine();
    let config = settings.network_config();
    let graph = match settings.unit {
        Unit::Bipartite => bipartite_graph(papers, settings.projection, token)?,
        unit => match unit.network_kind() {
            Some(kind) => {
                engine
                    .build_network(papers, kind, &config, token)
                    .map_err(|e| e.to_string())?
                    .graph
            }
            None => {
                let nlp = settings.term_config();
                let thesaurus = settings.thesaurus()?;
                engine
                    .term_network(papers, &config, &nlp, thesaurus.as_ref(), token)
                    .map_err(|e| e.to_string())?
                    .graph
            }
        },
    };
    let analysis = engine
        .analyze_graph(&graph, &AnalyzeOptions::default(), token, &None)
        .map_err(|e| e.to_string())?;
    Ok((graph, analysis))
}

/// Unit bipartit (W-04): tepi kata kunci (kiri) → makalah (kanan), lalu
/// proyeksi ke kata kunci lewat `bipartite_projection` CORE. Hanya menyusun
/// tepi dari data makalah; kemiripan dihitung engine.
fn bipartite_graph(
    papers: &[PaperRecord],
    projection: ProjectionKind,
    token: &CancellationToken,
) -> Result<Graph, String> {
    let mut edges = Vec::new();
    for paper in papers {
        let terms: BTreeSet<String> = paper
            .author_keywords
            .iter()
            .chain(paper.index_keywords.iter())
            .map(|k| k.trim().to_lowercase())
            .filter(|k| !k.is_empty())
            .collect();
        for term in terms {
            edges.push(BipartiteEdge {
                left: term,
                right: paper.id.clone(),
                weight: 1.0,
            });
        }
    }
    engine()
        .bipartite_projection(&edges, projection.core(), token)
        .map_err(|e| e.to_string())
}

/// Bangun ulang peta dari makalah yang dianonimkan untuk berbagi (W-09).
/// Penulis dipseudonimkan dan pengenal langsung dihapus; pemetaan rahasia
/// tidak pernah keluar dari engine.
pub fn anonymized_map(
    papers: &[PaperRecord],
    settings: &BuilderSettings,
    token: &CancellationToken,
) -> Result<(Graph, AnalysisBundle), String> {
    let shared = engine()
        .anonymized_papers_for_sharing(papers, false, token)
        .map_err(|e| e.to_string())?;
    build_map(&shared, settings, token)
}

/// Analisis ulang graf dengan opsi dari Inspector (layout, seed, resolusi).
pub fn reanalyze(
    graph: &Graph,
    options: &AnalyzeOptions,
    token: &CancellationToken,
) -> Result<(Graph, AnalysisBundle), String> {
    let analysis = engine()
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

/// Ekspor VOSviewer `.map` (W-09) dengan tata letak dan klaster dari analisis.
/// Posisi dan klaster diambil dari hasil analisis yang sama dengan kanvas.
pub fn export_vos_map_bytes(graph: &Graph, analysis: &AnalysisBundle) -> Result<Vec<u8>, String> {
    engine()
        .export_vosviewer_map_with_layout(
            graph,
            Some(analysis.layout.positions.as_slice()),
            Some(analysis.communities.assignment.as_slice()),
            &CancellationToken::new(),
            &None,
        )
        .map(String::into_bytes)
        .map_err(|e| e.to_string())
}

/// Ekspor graf lewat facade sebagai byte UTF-8.
pub fn export_graph_bytes(graph: &Graph, format: GraphExportFormat) -> Result<Vec<u8>, String> {
    engine()
        .export_graph(graph, format)
        .map(String::into_bytes)
        .map_err(|e| e.to_string())
}

/// Indeks node dalam ego network (W-05) dari node `seed` sampai `hops` lompatan.
pub fn ego_indices(
    graph: &Graph,
    seed: usize,
    hops: usize,
    token: &CancellationToken,
) -> Result<Vec<usize>, String> {
    let seed_id = graph
        .nodes
        .get(seed)
        .ok_or("seed out of range")?
        .id
        .as_str();
    engine()
        .ego_network(graph, seed_id, hops, token, &None)
        .map(|ego| ego.nodes.iter().map(|n| n.index).collect())
        .map_err(|e| e.to_string())
}

/// Jalur terpendek tak berbobot (W-05). `Ok(None)` bila tidak terhubung.
pub fn path_indices(
    graph: &Graph,
    source: usize,
    target: usize,
    token: &CancellationToken,
) -> Result<Option<Vec<usize>>, String> {
    let (Some(src), Some(dst)) = (graph.nodes.get(source), graph.nodes.get(target)) else {
        return Err("node out of range".to_string());
    };
    engine()
        .shortest_path(graph, &src.id, &dst.id, false, token, &None)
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

#[cfg(test)]
mod thread_tests {
    use super::*;

    #[test]
    fn set_threads_clamps_to_engine_range() {
        assert_eq!(set_threads(0), MIN_RAYON_THREADS);
        assert_eq!(set_threads(usize::MAX), MAX_RAYON_THREADS);
        assert_eq!(set_threads(3), 3);
        let d = default_threads();
        assert!((MIN_RAYON_THREADS..=MAX_RAYON_THREADS).contains(&d));
        set_threads(d);
    }
}

#[cfg(test)]
mod bipartite_tests {
    use super::*;

    fn paper(id: &str, author: &[&str], index: &[&str]) -> PaperRecord {
        let mut p = PaperRecord::new(id);
        p.author_keywords = author.iter().map(|s| s.to_string()).collect();
        p.index_keywords = index.iter().map(|s| s.to_string()).collect();
        p
    }

    #[test]
    fn bipartite_projects_keywords_only_with_raw_weight() {
        // Kata kunci dinormalisasi (huruf kecil, dipangkas) dan tiap makalah
        // hanya menyumbang satu tepi per kata kunci unik.
        let papers = vec![
            paper("p1", &["Graph", "network"], &["graph"]),
            paper("p2", &["graph", " Network "], &[]),
            paper("p3", &["graph"], &[]),
        ];
        let token = CancellationToken::new();
        let g = bipartite_graph(&papers, ProjectionKind::Raw, &token).expect("projection");

        let ids: BTreeSet<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
        assert!(ids.contains("graph") && ids.contains("network"), "{ids:?}");
        assert!(
            ids.iter()
                .all(|id| *id != "p1" && *id != "p2" && *id != "p3"),
            "simpul makalah tidak boleh muncul: {ids:?}"
        );

        // Raw = jumlah irisan makalah (p1 dan p2) dengan bobot 1 per tepi.
        let w = g
            .edges
            .iter()
            .find(|e| {
                (e.source == "graph" && e.target == "network")
                    || (e.source == "network" && e.target == "graph")
            })
            .map(|e| e.weight)
            .expect("tepi graph-network");
        assert!((w - 2.0).abs() < 1e-9, "bobot raw = {w}");
    }
}

#[cfg(test)]
mod dedup_review_tests {
    use super::*;
    use bibsna_ingest::DedupDecision;

    const RIS_SAME: &str = "TY  - JOUR\nTI  - Same paper\nAU  - Doe, J.\nPY  - 2020\nDO  - 10.1000/review-test\nJO  - Test Journal\nER  - \n";

    #[test]
    fn review_split_keeps_pair_and_merge_fuses_it() {
        let token = CancellationToken::new();
        let files = [
            (RIS_SAME, PaperImportFormat::Ris),
            (RIS_SAME, PaperImportFormat::Ris),
        ];
        let s = import_and_dedup_many(&files, &token).expect("batch import");
        assert_eq!(s.audit.len(), 1, "satu kandidat duplikat DOI");
        assert_eq!(s.papers.len(), 1, "default otomatis menggabung");

        let split = review_dedup(
            s.pre_dedup.clone(),
            &s.audit,
            &[DedupDecision::Split],
            &token,
        )
        .expect("review split");
        assert_eq!(split.len(), 2, "split tidak menggabung");

        let merge = review_dedup(
            s.pre_dedup.clone(),
            &s.audit,
            &[DedupDecision::Merge],
            &token,
        )
        .expect("review merge");
        assert_eq!(merge.len(), 1, "merge tetap menggabung");
    }
}

#[cfg(test)]
mod batch_import_tests {
    use super::*;

    const RIS_A: &str = "TY  - JOUR\nTI  - Co-word analysis of graph networks\nAU  - Doe, J.\nPY  - 2020\nJO  - Test Journal\nER  - \n";
    const RIS_B: &str = "TY  - JOUR\nTI  - Bibliometric mapping of research fronts\nAU  - Roe, K.\nPY  - 2021\nJO  - Test Journal\nER  - \n";

    #[test]
    fn batch_import_keeps_records_from_every_file() {
        let token = CancellationToken::new();
        let files = [
            (RIS_A, PaperImportFormat::Ris),
            (RIS_B, PaperImportFormat::Ris),
        ];
        let s = import_and_dedup_many(&files, &token).expect("batch import");
        assert_eq!(s.parsed, 2, "kedua berkas harus diurai");
        assert_eq!(s.pre_dedup.len(), 2);
        let titles: Vec<&str> = s
            .pre_dedup
            .iter()
            .filter_map(|p| p.title.as_deref())
            .collect();
        assert!(titles.iter().any(|t| t.contains("graph")), "{titles:?}");
        assert!(titles.iter().any(|t| t.contains("mapping")), "{titles:?}");
    }
}

#[cfg(test)]
mod graph_query_tests {
    use super::*;
    use bibsna_model::{GraphEdge, GraphNode};

    /// Graf a–b–c dengan node terisolasi d.
    fn chain() -> Graph {
        let mut g = Graph::new(false);
        for id in ["a", "b", "c", "d"] {
            g.nodes.push(GraphNode::new(id, id));
        }
        g.edges.push(GraphEdge::new("a", "b", 1.0));
        g.edges.push(GraphEdge::new("b", "c", 1.0));
        g
    }

    #[test]
    fn shortest_path_follows_the_chain() {
        let g = chain();
        let token = CancellationToken::new();
        let path = path_indices(&g, 0, 2, &token)
            .expect("path query")
            .expect("a dan c terhubung");
        assert_eq!(path.first(), Some(&0));
        assert_eq!(path.last(), Some(&2));
        assert_eq!(path.len(), 3);
    }

    #[test]
    fn shortest_path_reports_unreachable_as_none() {
        let g = chain();
        let token = CancellationToken::new();
        let path = path_indices(&g, 0, 3, &token).expect("path query");
        assert!(path.is_none(), "d terisolasi");
    }

    #[test]
    fn ego_network_one_hop_contains_neighbours() {
        let g = chain();
        let token = CancellationToken::new();
        let mut ego = ego_indices(&g, 1, 1, &token).expect("ego query");
        ego.sort_unstable();
        assert_eq!(ego, vec![0, 1, 2]);
    }
}
