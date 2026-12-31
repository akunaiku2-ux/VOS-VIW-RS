//! Shell aplikasi 3-pane (master §4.2): navigasi kiri, kanvas/konten
//! tengah, inspector kanan (kanvas), dan status bar bawah.
//!
//! Operasi berat berjalan di thread latar; UI hanya memolling kanal
//! hasil tiap frame. Pembatalan lewat `CancellationToken` engine.

use crate::portable::{self, DataLocation};
use crate::state::bridge::{self, PAPER_FORMATS};
use crate::state::builder::{BuilderSettings, Mode, ProjectionKind, Unit};
use crate::state::i18n::{fill, t, Lang};
use crate::state::logrot;
use crate::state::shortcuts::{self, Action};
use crate::state::table::{self, Field, SortState};
use crate::theme;
use crate::theme::palette::ThemeMode;
use crate::ui::camera;
use crate::ui::canvas::{self, Overlay, Scene, View};
use bibsna_core::engine::{AnalysisBundle, AnalyzeOptions, CorpusStatistics, PaperImportFormat};
use bibsna_core::MapFormat;
use bibsna_ingest::{DedupAuditEntry, DedupDecision};
use bibsna_model::{CancellationToken, Graph, PaperRecord};
use bibsna_stats::{Quadrant, ThemeMetrics};
use std::sync::mpsc::{self, TryRecvError};
use std::thread;
use std::time::Duration;

/// Proyek contoh (W-01 §5.5): metadata OpenAlex berlisensi CC0, subset 200 karya.
const SAMPLE_CSV: &str = include_str!("../../assets/sample/learning-styles-contoh.csv");

/// Layar yang bisa dipilih dari navigasi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Import,
    Builder,
    Canvas,
    Table,
    Inspector,
    Export,
    Stats,
    Settings,
    Projects,
}

/// Peta dengan node lebih sedikit dari ini diberi peringatan (W-04).
const FEW_NODES: usize = 10;

/// Hasil pekerjaan latar.
enum JobOutput {
    Imported(bridge::ImportSummary),
    /// Pesan singkat tanpa data (mis. vonis validasi OpenAlex).
    Notice(String),
    Mapped(Box<(Graph, AnalysisBundle)>),
    /// Hasil review dedup per pasangan (W-02) yang sudah diterapkan.
    Reviewed(Vec<PaperRecord>),
    /// Sorotan ego/jalur (W-05). `indices: None` = tidak ada sorotan baru.
    Highlight {
        indices: Option<Vec<usize>>,
        status: String,
    },
    Exported(String),
    Cancelled,
    Failed(String),
}

/// Ringkasan impor untuk wizard W-02 (sebelum dan sesudah dedup).
struct ImportReview {
    source: String,
    rows_read: usize,
    rejected: usize,
    parsed: usize,
    final_count: usize,
    pre_dedup: Vec<PaperRecord>,
    audit: Vec<DedupAuditEntry>,
    /// Keputusan per kandidat `audit` (sejajar); default `Merge` = perilaku lama.
    decisions: Vec<DedupDecision>,
    undone: bool,
}

/// Pekerjaan yang sedang berjalan.
struct RunningJob {
    label: String,
    token: CancellationToken,
    rx: mpsc::Receiver<JobOutput>,
}

/// Berkas yang sudah dibaca dan menunggu diimpor.
struct PendingFile {
    name: String,
    text: String,
    /// Indeks `PAPER_FORMATS` untuk berkas ini (dari ekstensi).
    format: usize,
}

/// Keadaan utama aplikasi.
pub struct App {
    location: DataLocation,
    /// Folder data tidak bisa ditulis: detail error. `Some` memunculkan dialog
    /// pilihan (§5.18) yang menghalangi pemakaian sampai pengguna memilih.
    data_problem: Option<String>,
    /// Diagnostik frame (W-10): tampilkan interval frame terakhir di status bar.
    diagnostics: bool,
    /// Pilihan Map Builder (W-04) yang sedang diedit.
    builder: BuilderSettings,
    /// Pengaturan yang menghasilkan peta aktif; `None` bila peta bukan dari Builder.
    builder_built: Option<BuilderSettings>,
    /// Pengaturan pekerjaan Builder yang sedang berjalan.
    builder_pending: Option<BuilderSettings>,
    /// Ekspor dari makalah yang dianonimkan untuk berbagi (W-09).
    export_anonymize: bool,
    /// Thread pekerja engine (W-10); diterapkan lewat `bridge::set_threads`.
    threads: usize,
    lang: Lang,
    mode: ThemeMode,
    screen: Screen,
    import_format: usize,
    /// Berkas siap diimpor (dari tombol Buka atau seret-berkas, W-01).
    pending: Vec<PendingFile>,
    papers: Vec<PaperRecord>,
    import_log: Vec<String>,
    stats: Option<CorpusStatistics>,
    /// Hasil impor terakhir untuk wizard W-02.
    import_review: Option<ImportReview>,
    wizard_step: usize,
    /// Tema Callon dan burst kata kunci (W-07), dihitung saat impor selesai.
    themes: Vec<ThemeMetrics>,
    bursts: Vec<bridge::KeywordBurst>,
    /// Topik tren kata kunci (W-07), dihitung bersama Callon dan Burst.
    trends: Vec<bibsna_stats::TrendTopic>,
    graph: Option<Graph>,
    analysis: Option<AnalysisBundle>,
    scene: Option<Scene>,
    view: View,
    overlay: Overlay,
    selected: Option<usize>,
    /// Sorotan ego/path per node (W-05); None = tanpa sorotan.
    highlight: Option<Vec<bool>>,
    /// Fokus ke kotak pencarian pada frame berikutnya (Ctrl+F).
    focus_search: bool,
    /// Esc pertama sudah ditekan; Esc kedua membatalkan job (master §5.16).
    esc_armed: bool,
    /// Kueri pencarian node di kanvas (W-05).
    search: String,
    /// Lompatan ego network (1–3).
    ego_hops: usize,
    /// Node awal jalur terpendek yang dipilih pengguna.
    path_start: Option<usize>,
    job: Option<RunningJob>,
    status: String,
    self_check_lines: Vec<String>,
    /// Kunci API OpenAlex: hanya di memori sesi, tidak pernah ditulis ke disk.
    api_key: String,
    /// Kueri OQL OpenAlex (W-03).
    oa_query: String,
    /// Nama proyek baru dan daftar proyek (W-01).
    project_name: String,
    projects: Vec<bridge::ProjectEntry>,
    /// Proyek yang menunggu konfirmasi hapus (klik kedua).
    pending_delete: Option<std::path::PathBuf>,
    table_query: String,
    table_sort: SortState,
    export_format: usize,
    export_dpi: usize,
    graph_format: usize,
    inspector_layout: usize,
    inspector_seed: u64,
    inspector_resolution: f64,
    inspector_exact: bool,
    /// Komunitas Leiden sebagai pengganti Louvain (W-06).
    inspector_leiden: bool,
    /// Appearance kanvas (W-06): skala node, opasitas edge, label.
    look: canvas::Appearance,
    /// Anonimkan peta dari Inspector (W-06) lewat sharing policy.
    inspector_anonymize: bool,
}

/// Jalankan jendela aplikasi.
pub fn run(
    location: DataLocation,
    files: Vec<std::path::PathBuf>,
    data_problem: Option<String>,
) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Biblionexa")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1024.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Biblionexa",
        options,
        Box::new(move |_cc| {
            let mut app = App::new(location);
            app.data_problem = data_problem;
            app.queue_startup_files(&files);
            Ok(Box::new(app))
        }),
    )
}

impl App {
    fn new(location: DataLocation) -> Self {
        Self {
            location,
            data_problem: None,
            lang: Lang::En,
            mode: ThemeMode::Light,
            screen: Screen::Import,
            import_format: 0,
            pending: Vec::new(),
            papers: Vec::new(),
            import_log: Vec::new(),
            stats: None,
            diagnostics: false,
            builder: BuilderSettings::default(),
            builder_built: None,
            builder_pending: None,
            export_anonymize: false,
            threads: bridge::set_threads(bridge::default_threads()),
            import_review: None,
            wizard_step: 0,
            themes: Vec::new(),
            bursts: Vec::new(),
            trends: Vec::new(),
            graph: None,
            analysis: None,
            scene: None,
            view: View::default(),
            overlay: Overlay::Clusters,
            selected: None,
            highlight: None,
            focus_search: false,
            esc_armed: false,
            search: String::new(),
            ego_hops: 1,
            path_start: None,
            job: None,
            status: String::new(),
            self_check_lines: Vec::new(),
            api_key: String::new(),
            oa_query: String::new(),
            project_name: String::new(),
            projects: Vec::new(),
            pending_delete: None,
            table_query: String::new(),
            table_sort: SortState::default(),
            export_format: 0,
            export_dpi: 1,
            graph_format: 0,
            inspector_layout: 0,
            inspector_seed: 42,
            inspector_resolution: 1.0,
            inspector_exact: true,
            inspector_leiden: false,
            look: canvas::Appearance::default(),
            inspector_anonymize: false,
        }
    }

    /// Mulai pekerjaan latar dan simpan kanal hasilnya.
    fn start_job(
        &mut self,
        label: String,
        work: impl FnOnce(CancellationToken) -> JobOutput + Send + 'static,
    ) {
        let token = CancellationToken::new();
        let (tx, rx) = mpsc::channel();
        let worker_token = token.clone();
        thread::spawn(move || {
            let out = work(worker_token);
            // Penerima bisa sudah hilang bila aplikasi ditutup; itu aman.
            let _ = tx.send(out);
        });
        self.job = Some(RunningJob { label, token, rx });
    }

    /// Periksa hasil pekerjaan; jangan blokir UI.
    fn poll_job(&mut self, ctx: &egui::Context) {
        let Some(job) = self.job.take() else {
            return;
        };
        match job.rx.try_recv() {
            Ok(out) => self.finish_job(&job.label, out),
            Err(TryRecvError::Empty) => {
                self.job = Some(job);
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Err(TryRecvError::Disconnected) => {
                self.status = fill(
                    t(self.lang, "status.job_failed"),
                    &[("job", &job.label), ("detail", "worker stopped")],
                );
            }
        }
    }

    fn finish_job(&mut self, label: &str, out: JobOutput) {
        let lang = self.lang;
        match out {
            JobOutput::Imported(summary) => {
                let merged = summary.parsed.saturating_sub(summary.papers.len());
                if summary.partial {
                    self.import_log.push(t(lang, "oa.partial").to_string());
                }
                self.import_log.push(fill(
                    t(lang, "import.summary_flow"),
                    &[
                        ("input", &summary.rows_read.to_string()),
                        ("failed", &summary.rejected.to_string()),
                        ("merged", &merged.to_string()),
                        ("final", &summary.papers.len().to_string()),
                    ],
                ));
                self.stats = Some(bridge::corpus_stats(&summary.papers));
                self.import_review = Some(ImportReview {
                    source: label.to_string(),
                    rows_read: summary.rows_read,
                    rejected: summary.rejected,
                    parsed: summary.parsed,
                    final_count: summary.papers.len(),
                    pre_dedup: summary.pre_dedup,
                    decisions: vec![DedupDecision::Merge; summary.audit.len()],
                    audit: summary.audit,
                    undone: false,
                });
                self.wizard_step = 0;
                let token = CancellationToken::new();
                match bridge::callon_and_bursts(&summary.papers, &token) {
                    Ok((themes, bursts)) => {
                        self.themes = themes;
                        self.bursts = bursts;
                    }
                    Err(_) => {
                        self.themes.clear();
                        self.bursts.clear();
                    }
                }
                self.trends = bridge::trend_topics_for(&summary.papers, &token).unwrap_or_default();
                self.papers = summary.papers;
                self.graph = None;
                self.analysis = None;
                self.scene = None;
                self.status = fill(t(lang, "status.job_done"), &[("job", label)]);
            }
            JobOutput::Notice(message) => {
                self.status = fill(t(lang, "oa.validated"), &[("verdict", &message)]);
            }
            JobOutput::Exported(path) => {
                self.status = fill(t(lang, "exp.done"), &[("path", &path)]);
            }
            JobOutput::Mapped(pair) => {
                // Peta dari Builder dicatat; peta keyword dari Import menghapus catatan lama.
                match self.builder_pending.take() {
                    Some(settings) => self.builder_built = Some(settings),
                    None if label == "keyword map" || label == "anonymized map" => {
                        self.builder_built = None
                    }
                    None => {}
                }
                let node_count = pair.0.nodes.len();
                match Scene::from_analysis(&pair.0, &pair.1) {
                    Some(scene) => {
                        let (graph, analysis) = *pair;
                        self.scene = Some(scene);
                        self.graph = Some(graph);
                        self.analysis = Some(analysis);
                        self.view = View::default();
                        self.selected = None;
                        self.highlight = None;
                        self.path_start = None;
                        self.screen = Screen::Canvas;
                        self.status = fill(t(lang, "status.job_done"), &[("job", label)]);
                        if node_count < FEW_NODES {
                            self.status = fill(
                                t(lang, "builder.few_nodes"),
                                &[("n", &node_count.to_string())],
                            );
                        }
                    }
                    None => {
                        self.status = fill(
                            t(lang, "status.job_failed"),
                            &[("job", label), ("detail", "node index mismatch")],
                        );
                    }
                }
            }
            JobOutput::Reviewed(papers) => {
                let count = papers.len();
                self.papers = papers;
                self.graph = None;
                self.analysis = None;
                self.scene = None;
                self.refresh_analysis();
                if let Some(review) = self.import_review.as_mut() {
                    review.final_count = count;
                }
                self.status = fill(
                    t(lang, "wizard.review_applied"),
                    &[("final", &count.to_string())],
                );
            }
            JobOutput::Highlight { indices, status } => {
                if let (Some(idx), Some(graph)) = (indices, self.graph.as_ref()) {
                    self.highlight = Some(bridge::mark(graph.nodes.len(), &idx));
                }
                self.status = status;
            }
            JobOutput::Cancelled => {
                self.builder_pending = None;
                self.status = fill(t(lang, "status.job_cancelled"), &[("job", label)]);
            }
            JobOutput::Failed(detail) => {
                self.builder_pending = None;
                self.status = fill(
                    t(lang, "status.job_failed"),
                    &[("job", label), ("detail", &detail)],
                );
            }
        }
    }

    /// Buka berkas dengan dialog native (tanpa WebView).
    fn pick_file(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "bibliographic",
                &["ris", "bib", "nbib", "enw", "xml", "csv"],
            )
            .pick_file()
        else {
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let format = bridge::format_index_for_path(&path).unwrap_or(self.import_format);
                self.import_format = format;
                self.pending = vec![PendingFile {
                    name: path.display().to_string(),
                    text,
                    format,
                }];
            }
            Err(e) => {
                self.status = fill(t(self.lang, "error.read"), &[("detail", &e.to_string())]);
            }
        }
    }

    /// Seret-berkas (W-01): berkas yang dijatuhkan di jendela mana pun masuk
    /// daftar siap impor, lalu layar pindah ke Import untuk ditinjau. Berkas
    /// dengan ekstensi tak dikenal dilewati dengan pesan status.
    /// Antrekan berkas dari argumen CLI (`<NamaApp>.exe FILE...`) ke layar impor.
    fn queue_startup_files(&mut self, paths: &[std::path::PathBuf]) {
        let lang = self.lang;
        let mut received = 0usize;
        for path in paths {
            let name = path.display().to_string();
            let Ok(text) = std::fs::read_to_string(path) else {
                self.status = fill(t(lang, "error.read"), &[("detail", &name)]);
                continue;
            };
            let Some(format) = bridge::format_index_for_path(path) else {
                self.status = fill(t(lang, "drop.unsupported"), &[("name", &name)]);
                continue;
            };
            self.pending.push(PendingFile { name, text, format });
            received += 1;
        }
        if received > 0 {
            self.screen = Screen::Import;
            self.status = fill(
                t(lang, "drop.received"),
                &[("count", &received.to_string())],
            );
        }
    }

    fn accept_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        let lang = self.lang;
        let mut received = 0usize;
        for file in dropped {
            let path = file.path().to_path_buf();
            let name = path.display().to_string();
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(e) => match file.bytes() {
                    Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                    Err(_) => {
                        self.status = fill(t(lang, "error.read"), &[("detail", &e.to_string())]);
                        continue;
                    }
                },
            };
            let Some(format) = bridge::format_index_for_path(&path) else {
                self.status = fill(t(lang, "drop.unsupported"), &[("name", &name)]);
                continue;
            };
            self.pending.push(PendingFile { name, text, format });
            received += 1;
        }
        if received > 0 {
            self.screen = Screen::Import;
            self.status = fill(
                t(lang, "drop.received"),
                &[("count", &received.to_string())],
            );
        }
    }

    fn nav(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.add_space(8.0);
        let items = [
            (Screen::Import, "nav.import"),
            (Screen::Builder, "nav.build"),
            (Screen::Canvas, "nav.canvas"),
            (Screen::Table, "nav.table"),
            (Screen::Inspector, "nav.inspector"),
            (Screen::Export, "nav.export"),
            (Screen::Stats, "nav.stats"),
            (Screen::Settings, "nav.settings"),
            (Screen::Projects, "nav.projects"),
        ];
        for (screen, key) in items {
            if ui
                .selectable_label(self.screen == screen, t(lang, key))
                .clicked()
            {
                self.screen = screen;
            }
        }
        ui.separator();
        if self.location.portable {
            ui.label(t(lang, "badge.portable"));
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.heading(t(lang, "inspector.appearance"));
        ui.add(
            egui::Slider::new(&mut self.look.node_scale, 0.3..=3.0)
                .text(t(lang, "inspector.node_size")),
        );
        ui.add(
            egui::Slider::new(&mut self.look.edge_opacity, 0.0..=1.0)
                .text(t(lang, "inspector.edge_opacity")),
        );
        ui.checkbox(&mut self.look.show_labels, t(lang, "inspector.show_labels"));
        egui::ComboBox::from_id_salt("overlay")
            .selected_text(self.overlay.label())
            .show_ui(ui, |ui| {
                for o in Overlay::ALL {
                    ui.selectable_value(&mut self.overlay, o, o.label());
                }
            });
        if ui.button(t(lang, "action.fit")).clicked() {
            self.view = View::default();
        }
        ui.separator();
        if let Some(scene) = &self.scene {
            ui.label(fill(
                t(lang, "inspector.clusters"),
                &[
                    ("count", &scene.community_count.to_string()),
                    ("q", &format!("{:.3}", scene.modularity)),
                ],
            ));
            if let Some(i) = self.selected {
                ui.separator();
                ui.strong(scene.labels[i].as_str());
                ui.label(format!("degree: {}", scene.degree[i]));
                ui.label(format!("PageRank: {:.5}", scene.pagerank[i]));
                ui.small(t(lang, "tooltip.degree"));
            }
        }
    }

    /// Banner "sedang bekerja" dengan tombol batal (master §8.2: aksi panjang
    /// punya progres dan batal). Tampil di layar yang memulai job, bukan hanya
    /// di status bar.
    fn busy_banner(&self, ui: &mut egui::Ui) {
        let Some(job) = &self.job else {
            return;
        };
        let lang = self.lang;
        ui.horizontal(|ui| {
            ui.spinner();
            let title = job_title(lang, &job.label);
            ui.label(fill(t(lang, "common.working"), &[("job", title)]));
            if ui.button(t(lang, "action.cancel")).clicked() {
                job.token.cancel();
            }
        });
        ui.separator();
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.horizontal(|ui| {
            ui.label(self.status.as_str());
            if let Some(job) = &self.job {
                let title = job_title(lang, &job.label);
                ui.label(fill(t(lang, "status.job_busy"), &[("job", title)]));
                if ui.button(t(lang, "action.cancel")).clicked() {
                    job.token.cancel();
                }
            }
            if self.diagnostics {
                let dt = ui.ctx().input(|i| i.unstable_dt).max(1e-6);
                ui.label(fill(
                    t(lang, "diag.frame"),
                    &[
                        ("ms", &format!("{:.1}", dt * 1000.0)),
                        ("fps", &format!("{:.0}", 1.0 / dt)),
                    ],
                ));
            }
            if let Some(g) = &self.graph {
                ui.label(fill(
                    t(lang, "status.nodes_edges"),
                    &[
                        ("nodes", &g.nodes.len().to_string()),
                        ("edges", &g.edges.len().to_string()),
                    ],
                ));
            }
        });
    }

    fn import_screen(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        self.busy_banner(ui);
        ui.heading(t(lang, "nav.import"));
        ui.label(t(lang, "drop.hint"));
        ui.small(t(lang, "drop.formats"));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(t(lang, "action.open")).clicked() {
                self.pick_file();
            }
            egui::ComboBox::from_id_salt("format")
                .selected_text(bridge::format_label(PAPER_FORMATS[self.import_format]))
                .show_ui(ui, |ui| {
                    for (i, f) in PAPER_FORMATS.iter().enumerate() {
                        ui.selectable_value(&mut self.import_format, i, bridge::format_label(*f));
                    }
                });
        });
        if !self.pending.is_empty() {
            for p in &self.pending {
                ui.label(fill(t(lang, "import.pending_file"), &[("name", &p.name)]));
            }
            let idle = self.job.is_none();
            if ui
                .add_enabled(idle, egui::Button::new(t(lang, "action.import")))
                .clicked()
            {
                let files = std::mem::take(&mut self.pending);
                let label = if files.len() == 1 {
                    files[0].name.clone()
                } else {
                    fill(
                        t(lang, "drop.batch_label"),
                        &[("count", &files.len().to_string())],
                    )
                };
                let items: Vec<(String, _)> = files
                    .into_iter()
                    .map(|p| (p.text, PAPER_FORMATS[p.format]))
                    .collect();
                self.start_job(label, move |token| {
                    let refs: Vec<(&str, _)> = items
                        .iter()
                        .map(|(text, format)| (text.as_str(), *format))
                        .collect();
                    match bridge::import_and_dedup_many(&refs, &token) {
                        Ok(summary) => JobOutput::Imported(summary),
                        Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                        Err(e) => JobOutput::Failed(e),
                    }
                });
            }
        }
        ui.add_space(8.0);
        if !self.papers.is_empty() {
            let idle = self.job.is_none();
            if ui
                .add_enabled(idle, egui::Button::new(t(lang, "action.build")))
                .clicked()
            {
                let papers = self.papers.clone();
                self.start_job("keyword map".to_string(), move |token| {
                    match bridge::build_keyword_map(&papers, &token) {
                        Ok(pair) => JobOutput::Mapped(Box::new(pair)),
                        Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                        Err(e) => JobOutput::Failed(e),
                    }
                });
            }
        }
        ui.add_space(12.0);
        ui.label(egui::RichText::new(t(lang, "oa.title")).strong());
        ui.add(
            egui::TextEdit::multiline(&mut self.oa_query)
                .desired_rows(2)
                .hint_text(t(lang, "oa.hint")),
        );
        let query = self.oa_query.trim().to_string();
        let key = {
            let k = self.api_key.trim();
            if k.is_empty() {
                None
            } else {
                Some(k.to_string())
            }
        };
        let ready = self.job.is_none() && !query.is_empty();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(ready, egui::Button::new(t(lang, "oa.validate")))
                .clicked()
            {
                let q = query.clone();
                let k = key.clone();
                self.start_job("OpenAlex validate".to_string(), move |token| {
                    match bridge::openalex_validate(&q, k.as_deref(), &token) {
                        Ok(verdict) => JobOutput::Notice(verdict),
                        Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                        Err(e) => JobOutput::Failed(e),
                    }
                });
            }
            if ui
                .add_enabled(ready, egui::Button::new(t(lang, "oa.fetch")))
                .clicked()
            {
                let q = query.clone();
                let k = key.clone();
                self.start_job("OpenAlex fetch".to_string(), move |token| {
                    match bridge::openalex_fetch_page(&q, 25, k.as_deref(), &token) {
                        Ok(summary) => JobOutput::Imported(summary),
                        Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                        Err(e) => JobOutput::Failed(e),
                    }
                });
            }
        });
        for line in &self.import_log {
            ui.label(line.as_str());
        }
        self.import_wizard(ui);
        if self.papers.is_empty() && self.pending.is_empty() {
            ui.label(t(lang, "common.empty"));
        }
    }

    /// Layar Map Builder (W-04): mode, unit, counting, ambang, NLP, thesaurus.
    fn builder_screen(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        self.busy_banner(ui);
        ui.heading(t(lang, "nav.build"));
        ui.add_space(8.0);
        if self.papers.is_empty() {
            ui.label(t(lang, "builder.no_papers"));
            return;
        }
        ui.horizontal(|ui| {
            ui.label(t(lang, "builder.mode"));
            ui.selectable_value(
                &mut self.builder.mode,
                Mode::Bibliometric,
                t(lang, "builder.mode_bibliometric"),
            );
            ui.selectable_value(
                &mut self.builder.mode,
                Mode::Sna,
                t(lang, "builder.mode_sna"),
            );
        });
        self.builder.normalize();
        ui.horizontal_wrapped(|ui| {
            ui.label(t(lang, "builder.unit"));
            for unit in Unit::available(self.builder.mode) {
                ui.selectable_value(&mut self.builder.unit, *unit, t(lang, unit.label_key()));
            }
        });
        if self.builder.unit == Unit::Bipartite {
            ui.horizontal(|ui| {
                ui.label(t(lang, "builder.projection"));
                for kind in ProjectionKind::ALL {
                    ui.selectable_value(
                        &mut self.builder.projection,
                        kind,
                        t(lang, kind.label_key()),
                    );
                }
            });
        } else {
            ui.horizontal(|ui| {
                ui.label(t(lang, "builder.counting"));
                ui.selectable_value(
                    &mut self.builder.fractional,
                    false,
                    t(lang, "builder.counting_full"),
                );
                ui.selectable_value(
                    &mut self.builder.fractional,
                    true,
                    t(lang, "builder.counting_fractional"),
                );
            });
            ui.horizontal(|ui| {
                ui.label(t(lang, "builder.threshold"));
                ui.add(egui::Slider::new(&mut self.builder.min_occurrences, 1..=50));
            });
        }
        let mut thesaurus_ok = true;
        if self.builder.unit == Unit::Terms {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(t(lang, "builder.nlp_title")).strong());
            ui.horizontal(|ui| {
                ui.label(t(lang, "builder.nlp_language"));
                ui.selectable_value(
                    &mut self.builder.indonesian,
                    false,
                    t(lang, "builder.nlp_en"),
                );
                ui.selectable_value(
                    &mut self.builder.indonesian,
                    true,
                    t(lang, "builder.nlp_id"),
                );
            });
            ui.add(
                egui::Slider::new(&mut self.builder.max_ngram, 1..=3)
                    .text(t(lang, "builder.ngram")),
            );
            ui.label(egui::RichText::new(t(lang, "builder.thesaurus")).strong());
            ui.add(
                egui::TextEdit::multiline(&mut self.builder.thesaurus_text)
                    .desired_rows(4)
                    .hint_text(t(lang, "builder.thesaurus_hint")),
            );
            match self.builder.thesaurus() {
                Ok(Some(th)) => {
                    ui.label(fill(
                        t(lang, "builder.thesaurus_issues"),
                        &[("n", &th.issues.len().to_string())],
                    ));
                }
                Ok(None) => {}
                Err(reason) => {
                    thesaurus_ok = false;
                    ui.label(fill(
                        t(lang, "builder.thesaurus_error"),
                        &[("reason", &reason)],
                    ));
                }
            }
        }
        ui.add_space(8.0);
        let can_build = self.job.is_none() && thesaurus_ok;
        if ui
            .add_enabled(can_build, egui::Button::new(t(lang, "action.build")))
            .clicked()
        {
            let settings = self.builder.clone();
            let papers = self.papers.clone();
            self.builder_pending = Some(settings.clone());
            self.start_job(
                "map builder".to_string(),
                move |token| match bridge::build_map(&papers, &settings, &token) {
                    Ok(pair) => JobOutput::Mapped(Box::new(pair)),
                    Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                    Err(e) => JobOutput::Failed(e),
                },
            );
        }
        if self.graph.is_some() && self.builder_built.as_ref() != Some(&self.builder) {
            ui.label(t(lang, "builder.rebuild_hint"));
        }
    }

    fn canvas_screen(&mut self, ui: &mut egui::Ui) {
        let pal = self.mode.palette();
        let lang = self.lang;
        self.busy_banner(ui);
        if self.graph.is_some() && self.scene.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.label(t(lang, "canvas.hops"));
                for h in 1..=3usize {
                    ui.selectable_value(&mut self.ego_hops, h, h.to_string());
                }
                let has_sel = self.selected.is_some();
                let idle = self.job.is_none();
                if ui
                    .add_enabled(has_sel && idle, egui::Button::new(t(lang, "canvas.ego")))
                    .clicked()
                {
                    self.run_ego();
                }
                if ui
                    .add_enabled(has_sel, egui::Button::new(t(lang, "canvas.path_start")))
                    .clicked()
                {
                    self.path_start = self.selected;
                    self.status = t(lang, "canvas.start_set").to_string();
                }
                let can_path = has_sel && idle && self.path_start.is_some();
                if ui
                    .add_enabled(can_path, egui::Button::new(t(lang, "canvas.path_to")))
                    .clicked()
                {
                    self.run_path();
                }
                ui.separator();
                let search_box = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(t(lang, "canvas.search_hint"))
                        .desired_width(160.0),
                );
                if self.focus_search {
                    search_box.request_focus();
                    self.focus_search = false;
                }
                if ui.button(t(lang, "canvas.search")).clicked() {
                    self.run_search();
                }
                let can_clear = self.highlight.is_some() || self.path_start.is_some();
                if ui
                    .add_enabled(can_clear, egui::Button::new(t(lang, "canvas.clear")))
                    .clicked()
                {
                    self.highlight = None;
                    self.path_start = None;
                }
            });
        }
        match &self.scene {
            None => {
                ui.label(t(lang, "canvas.empty"));
            }
            Some(scene) => {
                canvas::draw(
                    ui,
                    scene,
                    &mut self.view,
                    self.overlay,
                    &pal,
                    &mut self.selected,
                    self.highlight.as_deref(),
                    &self.look,
                );
            }
        }
    }

    /// Sorot node yang labelnya memuat kueri pencarian (W-05).
    fn run_search(&mut self) {
        let lang = self.lang;
        let query = self.search.trim().to_lowercase();
        if query.is_empty() {
            return;
        }
        let Some(scene) = self.scene.as_ref() else {
            return;
        };
        let hits: Vec<usize> = scene
            .labels
            .iter()
            .enumerate()
            .filter(|(_, label)| label.to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect();
        if hits.is_empty() {
            self.status = t(lang, "canvas.search_none").to_string();
            return;
        }
        let count = hits.len().to_string();
        self.status = fill(t(lang, "canvas.search_done"), &[("count", count.as_str())]);
        self.highlight = Some(bridge::mark(scene.labels.len(), &hits));
    }

    /// Dispatch pintasan keyboard (master §5.16). Tombol satu huruf dinonaktifkan
    /// saat input teks berfokus; Ctrl+kombinasi dan Esc tetap aktif.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let text_focus = ctx.text_edit_focused();
        let hit = ctx.input_mut(|i| {
            let mods = i.modifiers;
            for b in shortcuts::BINDINGS {
                if b.text_sensitive && text_focus {
                    continue;
                }
                if b.command != mods.command || b.shift != mods.shift {
                    continue;
                }
                let pattern = if b.command {
                    egui::Modifiers::COMMAND
                } else if b.shift {
                    egui::Modifiers::SHIFT
                } else {
                    egui::Modifiers::NONE
                };
                if i.consume_key(pattern, b.key) {
                    return Some(b.action);
                }
            }
            None
        });
        let Some(action) = hit else {
            return;
        };
        let lang = self.lang;
        let on_canvas = self.screen == Screen::Canvas;
        if action != Action::Escape {
            self.esc_armed = false;
        }
        match action {
            Action::OpenFile => self.pick_file(),
            Action::Import => self.screen = Screen::Import,
            Action::Export => self.screen = Screen::Export,
            Action::Search => {
                self.screen = Screen::Canvas;
                self.focus_search = true;
            }
            Action::ResetView => self.view = View::default(),
            Action::ZoomIn => self.view.zoom = (self.view.zoom * 1.2).clamp(0.2, 20.0),
            Action::RotateCw => {
                self.view.rotation = camera::step_rotation(self.view.rotation, true);
            }
            Action::RotateCcw => {
                self.view.rotation = camera::step_rotation(self.view.rotation, false);
            }
            Action::ZoomOut => self.view.zoom = (self.view.zoom / 1.2).clamp(0.2, 20.0),
            Action::Ego => {
                if on_canvas && self.selected.is_some() {
                    self.run_ego();
                }
            }
            Action::PathPicker => {
                if on_canvas && self.selected.is_some() {
                    self.path_start = self.selected;
                    self.status = t(lang, "canvas.start_set").to_string();
                }
            }
            Action::Escape => self.handle_escape(),
        }
    }

    /// Urutan Esc: picker jalur → sorotan (ego/hasil) → seleksi → job (dua kali).
    fn handle_escape(&mut self) {
        let lang = self.lang;
        let step = esc_step(
            self.path_start.is_some(),
            self.highlight.is_some(),
            self.selected.is_some(),
            self.job.is_some(),
            self.esc_armed,
        );
        match step {
            EscStep::ClearPath => self.path_start = None,
            EscStep::ClearHighlight => self.highlight = None,
            EscStep::ClearSelection => self.selected = None,
            EscStep::ArmCancel => {
                self.esc_armed = true;
                self.status = t(lang, "shortcuts.esc_confirm").to_string();
            }
            EscStep::CancelJob => {
                if let Some(job) = self.job.as_ref() {
                    job.token.cancel();
                }
                self.esc_armed = false;
            }
            EscStep::Nothing => {}
        }
    }

    /// Dialog saat folder data tidak bisa ditulis (master §5.18). Tidak ada
    /// peralihan diam-diam: pengguna memilih `%LOCALAPPDATA%` atau keluar.
    fn data_problem_dialog(&mut self, ctx: &egui::Context) {
        let Some(detail) = self.data_problem.clone() else {
            return;
        };
        let lang = self.lang;
        let path = self.location.data_dir.display().to_string();
        let mut use_local = false;
        let mut quit = false;
        egui::Window::new(t(lang, "dataprob.title"))
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(fill(
                    t(lang, "dataprob.body"),
                    &[("path", &path), ("detail", &detail)],
                ));
                ui.add_space(6.0);
                ui.label(t(lang, "dataprob.move_hint"));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(t(lang, "dataprob.use_local")).clicked() {
                        use_local = true;
                    }
                    if ui.button(t(lang, "dataprob.quit")).clicked() {
                        quit = true;
                    }
                });
            });
        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if use_local {
            self.switch_to_local_app_data();
        }
    }

    /// Pindah ke `%LOCALAPPDATA%\Biblionexa` atas pilihan pengguna, lalu coba
    /// siapkan foldernya. Gagal → dialog tetap tampil dengan detail baru.
    fn switch_to_local_app_data(&mut self) {
        let lang = self.lang;
        let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
        let Some(next) = portable::local_app_data_location(local.as_deref()) else {
            self.data_problem = Some(t(lang, "dataprob.no_local").to_string());
            return;
        };
        match portable::ensure_data_dirs(&next.data_dir) {
            Ok(()) => {
                let _ = logrot::append(
                    &next.data_dir.join("logs"),
                    logrot::Level::Info,
                    "data_dir_switched_local",
                );
                self.location = next;
                self.data_problem = None;
                self.status = t(lang, "dataprob.switched").to_string();
            }
            Err(e) => self.data_problem = Some(e),
        }
    }

    /// Daftar pintasan untuk bantuan (ditampilkan di Settings).
    fn shortcut_help(&self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.collapsing(t(lang, "shortcuts.title"), |ui| {
            for b in shortcuts::BINDINGS {
                ui.label(format!("{}  —  {}", b.label, t(lang, b.desc_key)));
            }
        });
    }

    /// Sorot ego network dari node terpilih (W-05), dihitung di job latar.
    fn run_ego(&mut self) {
        let lang = self.lang;
        let (Some(graph), Some(seed)) = (self.graph.as_ref(), self.selected) else {
            return;
        };
        if self.job.is_some() {
            return;
        }
        let graph = graph.clone();
        let hops = self.ego_hops;
        self.start_job(
            "ego network".to_string(),
            move |token| match bridge::ego_indices(&graph, seed, hops, &token) {
                Ok(indices) => JobOutput::Highlight {
                    indices: Some(indices),
                    status: t(lang, "canvas.ego_done").to_string(),
                },
                Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                Err(e) => JobOutput::Highlight {
                    indices: None,
                    status: fill(t(lang, "canvas.failed"), &[("reason", &e)]),
                },
            },
        );
    }

    /// Sorot jalur terpendek dari node awal ke node terpilih (W-05), di job latar.
    fn run_path(&mut self) {
        let lang = self.lang;
        let (Some(graph), Some(start), Some(target)) =
            (self.graph.as_ref(), self.path_start, self.selected)
        else {
            return;
        };
        if self.job.is_some() {
            return;
        }
        let graph = graph.clone();
        self.start_job(
            "shortest path".to_string(),
            move |token| match bridge::path_indices(&graph, start, target, &token) {
                Ok(Some(path)) => {
                    let hops = path.len().saturating_sub(1).to_string();
                    JobOutput::Highlight {
                        indices: Some(path),
                        status: fill(t(lang, "canvas.path_done"), &[("hops", &hops)]),
                    }
                }
                Ok(None) => JobOutput::Highlight {
                    indices: None,
                    status: t(lang, "canvas.unreachable").to_string(),
                },
                Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                Err(e) => JobOutput::Highlight {
                    indices: None,
                    status: fill(t(lang, "canvas.failed"), &[("reason", &e)]),
                },
            },
        );
    }

    /// Inspector (W-06): layout, seed, resolusi komunitas, dan detail node.
    fn inspector_screen(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.heading(t(lang, "nav.inspector"));
        if self.graph.is_none() || self.analysis.is_none() {
            ui.label(t(lang, "inspector.empty"));
            return;
        }
        ui.label(t(lang, "inspector.layout"));
        for (i, layout) in bridge::LAYOUTS.iter().enumerate() {
            ui.radio_value(&mut self.inspector_layout, i, bridge::layout_label(*layout));
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(t(lang, "inspector.seed"));
            ui.add(egui::DragValue::new(&mut self.inspector_seed));
        });
        ui.horizontal(|ui| {
            ui.label(t(lang, "inspector.resolution"));
            ui.add(egui::Slider::new(&mut self.inspector_resolution, 0.1..=5.0));
        });
        ui.checkbox(&mut self.inspector_exact, t(lang, "inspector.exact"));
        ui.checkbox(&mut self.inspector_leiden, t(lang, "inspector.leiden"));
        ui.checkbox(
            &mut self.inspector_anonymize,
            t(lang, "inspector.anonymize"),
        );
        ui.label(egui::RichText::new(t(lang, "inspector.anonymize_note")).weak());
        ui.add_space(8.0);
        let idle = self.job.is_none();
        if ui
            .add_enabled(
                idle && self.inspector_anonymize,
                egui::Button::new(t(lang, "inspector.anonymize_apply")),
            )
            .clicked()
        {
            let settings = self.builder.clone();
            let papers = self.papers.clone();
            self.start_job(
                "anonymized map".to_string(),
                move |token| match bridge::anonymized_map(&papers, &settings, &token) {
                    Ok(pair) => JobOutput::Mapped(Box::new(pair)),
                    Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                    Err(e) => JobOutput::Failed(e),
                },
            );
        }
        if ui
            .add_enabled(idle, egui::Button::new(t(lang, "inspector.recompute")))
            .clicked()
        {
            let options = AnalyzeOptions {
                seed: self.inspector_seed,
                layout: bridge::LAYOUTS[self.inspector_layout],
                resolution: self.inspector_resolution,
                betweenness_exact: self.inspector_exact,
            };
            let use_leiden = self.inspector_leiden;
            if let Some(graph) = self.graph.clone() {
                self.start_job("analysis".to_string(), move |token| {
                    match bridge::reanalyze_with_leiden(&graph, &options, use_leiden, &token) {
                        Ok(pair) => JobOutput::Mapped(Box::new(pair)),
                        Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                        Err(e) => JobOutput::Failed(e),
                    }
                });
            }
        }
        ui.add_space(12.0);
        ui.label(egui::RichText::new(t(lang, "inspector.node")).strong());
        match (self.selected, &self.scene) {
            (Some(i), Some(scene)) if i < scene.labels.len() => {
                egui::Grid::new("inspector_node")
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label(t(lang, "inspector.label_col"));
                        ui.label(scene.labels[i].as_str());
                        ui.end_row();
                        ui.label(t(lang, "inspector.degree"));
                        ui.label(theme::numeric(scene.degree[i].to_string()));
                        ui.end_row();
                        ui.label(t(lang, "inspector.pagerank"));
                        ui.label(theme::numeric(format!("{:.5}", scene.pagerank[i])));
                        ui.end_row();
                        ui.label(t(lang, "inspector.cluster"));
                        ui.label(theme::numeric(scene.clusters[i].to_string()));
                        ui.end_row();
                    });
            }
            _ => {
                ui.label(t(lang, "inspector.no_selection"));
            }
        }
    }

    /// Export peta (W-09): SVG/PDF/PNG 150–600 DPI, simpan lewat dialog native.
    fn export_screen(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        self.busy_banner(ui);
        ui.heading(t(lang, "nav.export"));
        if self.graph.is_none() || self.analysis.is_none() {
            ui.label(t(lang, "exp.empty"));
            return;
        }
        ui.checkbox(&mut self.export_anonymize, t(lang, "exp.anonymize"));
        ui.label(egui::RichText::new(t(lang, "exp.anonymize_note")).weak());
        ui.add_space(8.0);
        ui.label(t(lang, "export.format"));
        for (i, format) in bridge::MAP_FORMATS.iter().enumerate() {
            ui.radio_value(
                &mut self.export_format,
                i,
                bridge::map_format_label(*format),
            );
        }
        let is_png = bridge::MAP_FORMATS[self.export_format] == MapFormat::Png;
        ui.add_space(8.0);
        ui.label(t(lang, "export.dpi"));
        ui.add_enabled_ui(is_png, |ui| {
            for (i, dpi) in bridge::EXPORT_DPI.iter().enumerate() {
                ui.radio_value(&mut self.export_dpi, i, format!("{dpi:.0} DPI"));
            }
        });
        ui.add_space(12.0);
        let idle = self.job.is_none();
        if ui
            .add_enabled(idle, egui::Button::new(t(lang, "exp.save")))
            .clicked()
        {
            let format = bridge::MAP_FORMATS[self.export_format];
            let dpi = bridge::EXPORT_DPI[self.export_dpi];
            let ext = bridge::map_format_extension(format);
            let picked = rfd::FileDialog::new()
                .add_filter(bridge::map_format_label(format), &[ext])
                .set_file_name(format!("map.{ext}"))
                .save_file();
            if let Some(path) = picked {
                if let (Some(graph), Some(analysis)) = (self.graph.clone(), self.analysis.clone()) {
                    let label = path.display().to_string();
                    let anonymize = self.export_anonymize;
                    let papers = self.papers.clone();
                    let settings = self
                        .builder_built
                        .clone()
                        .unwrap_or_else(|| self.builder.clone());
                    self.start_job(label, move |token| {
                        let built = if anonymize {
                            bridge::anonymized_map(&papers, &settings, &token)
                        } else {
                            Ok((graph, analysis))
                        };
                        match built.and_then(|(g, a)| bridge::render_map_bytes(&g, &a, format, dpi))
                        {
                            Ok(bytes) => match bridge::write_atomic(&path, &bytes) {
                                Ok(()) => JobOutput::Exported(path.display().to_string()),
                                Err(e) => JobOutput::Failed(e),
                            },
                            Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                            Err(e) => JobOutput::Failed(e),
                        }
                    });
                }
            }
        }
        ui.add_space(16.0);
        ui.label(egui::RichText::new(t(lang, "exp.graph")).strong());
        for (i, format) in bridge::GRAPH_FORMATS.iter().enumerate() {
            ui.radio_value(
                &mut self.graph_format,
                i,
                bridge::graph_format_label(*format),
            );
        }
        // Pilihan terakhir: VOSviewer `.map` dengan tata letak dan klaster (W-09).
        let vos_map_index = bridge::GRAPH_FORMATS.len();
        ui.radio_value(&mut self.graph_format, vos_map_index, "VOSviewer .map");
        ui.add_space(8.0);
        let idle = self.job.is_none();
        if ui
            .add_enabled(idle, egui::Button::new(t(lang, "exp.save")))
            .clicked()
        {
            let vos_map = self.graph_format == vos_map_index;
            let format = bridge::GRAPH_FORMATS.get(self.graph_format).copied();
            let (ext, filter) = if vos_map {
                ("map", "VOSviewer .map".to_string())
            } else {
                let format = bridge::GRAPH_FORMATS[self.graph_format];
                (
                    format.extension(),
                    bridge::graph_format_label(format).to_string(),
                )
            };
            let picked = rfd::FileDialog::new()
                .add_filter(filter, &[ext])
                .set_file_name(format!("graph.{ext}"))
                .save_file();
            if let Some(path) = picked {
                if let (Some(graph), Some(analysis)) = (self.graph.clone(), self.analysis.clone()) {
                    let label = path.display().to_string();
                    let anonymize = self.export_anonymize;
                    let papers = self.papers.clone();
                    let settings = self
                        .builder_built
                        .clone()
                        .unwrap_or_else(|| self.builder.clone());
                    self.start_job(label, move |token| {
                        // Pasangan (graf, analisis): analisis dipakai untuk `.map`.
                        let pair = if anonymize {
                            bridge::anonymized_map(&papers, &settings, &token)
                        } else {
                            Ok((graph, analysis))
                        };
                        let bytes = pair.and_then(|(g, a)| match format {
                            Some(format) => bridge::export_graph_bytes(&g, format),
                            None => bridge::export_vos_map_bytes(&g, &a),
                        });
                        match bytes {
                            Ok(bytes) => match bridge::write_atomic(&path, &bytes) {
                                Ok(()) => JobOutput::Exported(path.display().to_string()),
                                Err(e) => JobOutput::Failed(e),
                            },
                            Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                            Err(e) => JobOutput::Failed(e),
                        }
                    });
                }
            }
        }
    }

    /// Data Table (W-08): filter, urut per kolom, tabel virtual.
    fn table_screen(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.heading(t(lang, "nav.table"));
        if self.papers.is_empty() {
            ui.label(t(lang, "table.empty"));
            return;
        }
        ui.horizontal(|ui| {
            ui.label(t(lang, "table.filter"));
            ui.add(egui::TextEdit::singleline(&mut self.table_query).desired_width(320.0));
        });
        let mut idx = table::filter_indices(&self.papers, &self.table_query);
        table::sort_indices(&self.papers, &mut idx, self.table_sort);
        ui.label(fill(
            t(lang, "table.rows"),
            &[
                ("shown", &idx.len().to_string()),
                ("total", &self.papers.len().to_string()),
            ],
        ));
        ui.separator();

        let sort = self.table_sort;
        let papers = &self.papers;
        let mut clicked: Option<Field> = None;
        let row_h = 20.0;
        egui_extras::TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .column(egui_extras::Column::remainder().at_least(180.0).clip(true))
            .column(
                egui_extras::Column::initial(180.0)
                    .at_least(80.0)
                    .clip(true),
            )
            .column(egui_extras::Column::initial(60.0).at_least(50.0))
            .column(
                egui_extras::Column::initial(200.0)
                    .at_least(80.0)
                    .clip(true),
            )
            .column(egui_extras::Column::initial(80.0).at_least(60.0))
            .header(row_h + 4.0, |mut header| {
                for field in Field::ALL {
                    header.col(|ui| {
                        let mark = match (sort.field == field, sort.descending) {
                            (true, true) => " ▼",
                            (true, false) => " ▲",
                            _ => "",
                        };
                        if ui
                            .button(format!("{}{mark}", t(lang, col_key(field))))
                            .clicked()
                        {
                            clicked = Some(field);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(row_h, idx.len(), |mut row| {
                    let paper = &papers[idx[row.index()]];
                    for field in Field::ALL {
                        row.col(|ui| {
                            let text = table::cell_text(paper, field);
                            if matches!(field, Field::Year | Field::Citations) {
                                ui.label(theme::numeric(text));
                            } else {
                                ui.label(text);
                            }
                        });
                    }
                });
            });
        if let Some(field) = clicked {
            self.table_sort = table::next_sort(self.table_sort, field);
        }
    }

    fn stats_screen(&self, ui: &mut egui::Ui) {
        let lang = self.lang;
        self.busy_banner(ui);
        ui.heading(t(lang, "nav.stats"));
        let Some(stats) = &self.stats else {
            ui.label(t(lang, "stats.empty"));
            return;
        };
        let idx = &stats.indices;
        let none = "—".to_string();
        let years = match stats.year_range {
            Some((a, b)) => format!("{a}–{b}"),
            None => none.clone(),
        };
        let cpd = if idx.publications == 0 {
            none.clone()
        } else {
            let value = idx.total_citations as f64 / idx.publications as f64;
            format!("{value:.2}")
        };
        let m = match idx.m_index {
            Some(v) => format!("{v:.2}"),
            None => none.clone(),
        };
        let span = match (idx.first_year, idx.last_year) {
            (Some(a), Some(b)) => format!("{a}–{b}"),
            _ => none.clone(),
        };
        let rows = vec![
            (t(lang, "stats.documents"), idx.publications.to_string()),
            (t(lang, "stats.authors"), stats.author_count.to_string()),
            (t(lang, "stats.sources"), stats.source_count.to_string()),
            (t(lang, "stats.years"), years),
            (
                t(lang, "stats.total_citations"),
                idx.total_citations.to_string(),
            ),
            (t(lang, "stats.citations_per_doc"), cpd),
            ("h-index", idx.h_index.to_string()),
            ("g-index", idx.g_index.to_string()),
            ("m-index", m),
            (t(lang, "stats.years_active"), idx.years_active.to_string()),
            (t(lang, "stats.first_last_year"), span),
        ];
        ui.label(egui::RichText::new(t(lang, "stats.kpi")).strong());
        egui::Grid::new("stats_grid").striped(true).show(ui, |ui| {
            for (label, value) in rows {
                ui.label(label);
                ui.label(egui::RichText::new(value).monospace());
                ui.end_row();
            }
        });

        ui.add_space(12.0);
        ui.label(egui::RichText::new(t(lang, "stats.bradford")).strong());
        match &stats.bradford {
            None => {
                ui.label(t(lang, "stats.not_enough_data"));
            }
            Some(b) => {
                let core = b.core_sources.len().to_string();
                ui.label(fill(t(lang, "stats.core_sources"), &[("count", &core)]));
                if let Some(mult) = b.multiplier {
                    let value = format!("{mult:.2}");
                    ui.label(fill(t(lang, "stats.multiplier"), &[("value", &value)]));
                } else {
                    ui.label(t(lang, "stats.not_enough_zones"));
                }
                egui::Grid::new("bradford_grid")
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label(t(lang, "stats.zone"));
                        ui.label(t(lang, "stats.sources"));
                        ui.label(t(lang, "stats.articles"));
                        ui.label(t(lang, "stats.cumulative"));
                        ui.end_row();
                        for z in &b.zones {
                            ui.label(z.zone.to_string());
                            ui.label(z.sources.len().to_string());
                            ui.label(z.articles.to_string());
                            ui.label(z.cumulative_articles.to_string());
                            ui.end_row();
                        }
                    });
                if b.unknown_source_articles > 0 {
                    let count = b.unknown_source_articles.to_string();
                    ui.label(fill(t(lang, "stats.unknown_source"), &[("count", &count)]));
                }
            }
        }

        ui.add_space(12.0);
        ui.label(egui::RichText::new(t(lang, "stats.lotka")).strong());
        match &stats.lotka {
            None => {
                ui.label(t(lang, "stats.not_enough_data"));
            }
            Some(l) => {
                let exponent = format!("{:.2}", l.exponent);
                ui.label(fill(t(lang, "stats.exponent"), &[("value", &exponent)]));
                egui::Grid::new("lotka_grid").striped(true).show(ui, |ui| {
                    ui.label(t(lang, "stats.papers_per_author"));
                    ui.label(t(lang, "stats.observed_authors"));
                    ui.label(t(lang, "stats.expected_authors"));
                    ui.end_row();
                    for e in &l.entries {
                        ui.label(e.papers_per_author.to_string());
                        ui.label(e.authors.to_string());
                        ui.label(format!("{:.1}", e.theoretical_authors));
                        ui.end_row();
                    }
                });
            }
        }
        self.theme_burst_sections(ui);
    }

    /// Kunci i18n untuk label keputusan dedup (W-02).
    fn decision_label_key(decision: DedupDecision) -> &'static str {
        match decision {
            DedupDecision::Merge => "wizard.decision_merge",
            DedupDecision::Split => "wizard.decision_split",
            DedupDecision::Defer => "wizard.decision_defer",
        }
    }

    /// Wizard tinjau impor (W-02): Berkas, Pemetaan, Pratinjau, Dedup, Ringkasan.
    fn import_wizard(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let Some(mut review) = self.import_review.take() else {
            return;
        };
        ui.add_space(12.0);
        ui.separator();
        ui.label(egui::RichText::new(t(lang, "wizard.title")).strong());
        ui.horizontal_wrapped(|ui| {
            let steps = [
                "wizard.step_file",
                "wizard.step_mapping",
                "wizard.step_preview",
                "wizard.step_dedup",
                "wizard.step_summary",
            ];
            for (i, &key) in steps.iter().enumerate() {
                if ui
                    .selectable_label(self.wizard_step == i, t(lang, key))
                    .clicked()
                {
                    self.wizard_step = i;
                }
            }
        });
        let mut undo_clicked = false;
        let mut apply_clicked = false;
        match self.wizard_step {
            0 => {
                let rows = review.rows_read.to_string();
                let rejected = review.rejected.to_string();
                ui.label(fill(
                    t(lang, "wizard.file"),
                    &[
                        ("source", &review.source),
                        ("rows", &rows),
                        ("rejected", &rejected),
                    ],
                ));
            }
            1 => {
                ui.label(t(lang, "wizard.mapping_auto"));
            }
            2 => {
                egui::Grid::new("wizard_preview")
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label(t(lang, "wizard.col_title"));
                        ui.label(t(lang, "wizard.col_year"));
                        ui.label(t(lang, "wizard.col_authors"));
                        ui.end_row();
                        for p in review.pre_dedup.iter().take(20) {
                            ui.label(p.title.as_deref().unwrap_or("—"));
                            ui.label(
                                p.publication_year
                                    .map(|y| y.to_string())
                                    .unwrap_or_else(|| "—".to_string()),
                            );
                            ui.label(p.authors.len().to_string());
                            ui.end_row();
                        }
                    });
            }
            3 => {
                if review.audit.is_empty() {
                    ui.label(t(lang, "wizard.no_duplicates"));
                } else {
                    let shown = review.audit.len().min(200);
                    ui.label(fill(
                        t(lang, "wizard.dedup_count"),
                        &[
                            ("shown", &shown.to_string()),
                            ("total", &review.audit.len().to_string()),
                        ],
                    ));
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            egui::Grid::new("wizard_dedup")
                                .striped(true)
                                .show(ui, |ui| {
                                    ui.label(t(lang, "wizard.col_pair_a"));
                                    ui.label(t(lang, "wizard.col_pair_b"));
                                    ui.label(t(lang, "wizard.col_similarity"));
                                    ui.label(t(lang, "wizard.col_strategy"));
                                    ui.label(t(lang, "wizard.col_decision"));
                                    ui.end_row();
                                    for (i, entry) in review.audit.iter().enumerate().take(shown) {
                                        ui.label(entry.record_a.as_str());
                                        ui.label(entry.record_b.as_str());
                                        ui.label(format!("{:.2}", entry.similarity));
                                        ui.label(entry.strategy.as_str());
                                        if let Some(decision) = review.decisions.get_mut(i) {
                                            egui::ComboBox::from_id_salt(("wizard_decision", i))
                                                .selected_text(t(
                                                    lang,
                                                    Self::decision_label_key(*decision),
                                                ))
                                                .show_ui(ui, |ui| {
                                                    for choice in [
                                                        DedupDecision::Merge,
                                                        DedupDecision::Split,
                                                        DedupDecision::Defer,
                                                    ] {
                                                        ui.selectable_value(
                                                            decision,
                                                            choice,
                                                            t(
                                                                lang,
                                                                Self::decision_label_key(choice),
                                                            ),
                                                        );
                                                    }
                                                });
                                        }
                                        ui.end_row();
                                    }
                                });
                        });
                    ui.small(t(lang, "wizard.decisions_note"));
                    let idle = self.job.is_none();
                    if ui
                        .add_enabled(
                            idle && !review.undone,
                            egui::Button::new(t(lang, "wizard.apply_decisions")),
                        )
                        .clicked()
                    {
                        apply_clicked = true;
                    }
                }
            }
            _ => {
                let merged = review.parsed.saturating_sub(review.final_count);
                ui.label(fill(
                    t(lang, "wizard.summary"),
                    &[
                        ("parsed", &review.parsed.to_string()),
                        ("final", &review.final_count.to_string()),
                        ("merged", &merged.to_string()),
                    ],
                ));
                let idle = self.job.is_none();
                if ui
                    .add_enabled(
                        idle && !review.undone,
                        egui::Button::new(t(lang, "wizard.undo")),
                    )
                    .clicked()
                {
                    undo_clicked = true;
                }
                if review.undone {
                    ui.label(t(lang, "wizard.undone"));
                }
            }
        }
        if apply_clicked {
            let pre = review.pre_dedup.clone();
            let audit = review.audit.clone();
            let decisions = review.decisions.clone();
            self.start_job(
                "dedup review".to_string(),
                move |token| match bridge::review_dedup(pre, &audit, &decisions, &token) {
                    Ok(papers) => JobOutput::Reviewed(papers),
                    Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                    Err(e) => JobOutput::Failed(e),
                },
            );
        }
        if undo_clicked {
            self.papers = review.pre_dedup.clone();
            self.graph = None;
            self.refresh_analysis();
            review.undone = true;
            review.final_count = self.papers.len();
            self.status = t(lang, "wizard.undone").to_string();
        }
        self.import_review = Some(review);
    }

    /// Hitung ulang statistik, Callon, dan burst dari `self.papers`.
    fn refresh_analysis(&mut self) {
        let token = CancellationToken::new();
        self.stats = Some(bridge::corpus_stats(&self.papers));
        match bridge::callon_and_bursts(&self.papers, &token) {
            Ok((themes, bursts)) => {
                self.themes = themes;
                self.bursts = bursts;
            }
            Err(_) => {
                self.themes.clear();
                self.bursts.clear();
            }
        }
        self.trends = bridge::trend_topics_for(&self.papers, &token).unwrap_or_default();
    }

    /// Layar Projects (W-01): simpan, buka, duplikat, hapus, dan mulai cepat OQL.
    fn projects_screen(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        self.busy_banner(ui);
        ui.heading(t(lang, "nav.projects"));
        let dir = bridge::project_dir(&self.location.data_dir);
        ui.horizontal(|ui| {
            if ui.button(t(lang, "projects.refresh")).clicked() {
                self.refresh_projects();
            }
            if ui.button(t(lang, "projects.quick_start")).clicked() {
                self.oa_query = "title.search:bibliometrics".to_string();
                self.screen = Screen::Import;
            }
            if ui.button(t(lang, "projects.sample")).clicked() && self.job.is_none() {
                let label = t(lang, "projects.sample_label").to_string();
                self.screen = Screen::Import;
                self.start_job(label, move |token| {
                    let files = [(SAMPLE_CSV, PaperImportFormat::Csv)];
                    match bridge::import_and_dedup_many(&files, &token) {
                        Ok(summary) => JobOutput::Imported(summary),
                        Err(_) if token.is_cancelled() => JobOutput::Cancelled,
                        Err(e) => JobOutput::Failed(e),
                    }
                });
            }
        });
        ui.add_space(8.0);
        ui.label(egui::RichText::new(t(lang, "projects.save_title")).strong());
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.project_name)
                    .hint_text(t(lang, "projects.name")),
            );
            let can_save = !self.papers.is_empty() && self.job.is_none();
            if ui
                .add_enabled(
                    can_save,
                    egui::Button::new(t(lang, "projects.save_current")),
                )
                .clicked()
            {
                let name = self.project_name.clone();
                match bridge::save_project(&dir, &name, &self.papers) {
                    Ok(path) => {
                        let shown = path.display().to_string();
                        self.status = fill(t(lang, "projects.saved"), &[("path", &shown)]);
                        self.refresh_projects();
                    }
                    Err(e) => {
                        self.status = fill(t(lang, "projects.failed"), &[("reason", &e)]);
                    }
                }
            }
        });
        ui.add_space(8.0);
        if self.projects.is_empty() {
            ui.label(t(lang, "projects.empty"));
            return;
        }
        let entries = self.projects.clone();
        let idle = self.job.is_none();
        for entry in entries {
            ui.horizontal(|ui| {
                ui.label(entry.stem.as_str());
                ui.label(format!("{} KB", entry.bytes / 1024));
                if ui
                    .add_enabled(idle, egui::Button::new(t(lang, "action.open")))
                    .clicked()
                {
                    self.open_project(&entry.path);
                }
                if ui
                    .add_enabled(idle, egui::Button::new(t(lang, "projects.duplicate")))
                    .clicked()
                {
                    self.duplicate_project(&entry.path, &entry.stem);
                }
                let confirming = self.pending_delete.as_deref() == Some(entry.path.as_path());
                let label = if confirming {
                    t(lang, "projects.confirm_delete")
                } else {
                    t(lang, "projects.delete")
                };
                if ui.add_enabled(idle, egui::Button::new(label)).clicked() {
                    if confirming {
                        self.pending_delete = None;
                        match bridge::delete_project(&entry.path) {
                            Ok(()) => {
                                self.status =
                                    fill(t(lang, "projects.deleted"), &[("name", &entry.stem)]);
                                self.refresh_projects();
                            }
                            Err(e) => {
                                self.status = fill(t(lang, "projects.failed"), &[("reason", &e)]);
                            }
                        }
                    } else {
                        self.pending_delete = Some(entry.path.clone());
                    }
                }
            });
        }
    }

    fn refresh_projects(&mut self) {
        let lang = self.lang;
        let dir = bridge::project_dir(&self.location.data_dir);
        match bridge::list_projects(&dir) {
            Ok(list) => self.projects = list,
            Err(e) => {
                self.projects.clear();
                self.status = fill(t(lang, "projects.failed"), &[("reason", &e)]);
            }
        }
    }

    /// Buka proyek: makalah dimuat dan statistik dihitung ulang.
    fn open_project(&mut self, path: &std::path::Path) {
        let lang = self.lang;
        match bridge::load_project(path) {
            Ok(file) => {
                let token = CancellationToken::new();
                self.stats = Some(bridge::corpus_stats(&file.papers));
                match bridge::callon_and_bursts(&file.papers, &token) {
                    Ok((themes, bursts)) => {
                        self.themes = themes;
                        self.bursts = bursts;
                    }
                    Err(_) => {
                        self.themes.clear();
                        self.bursts.clear();
                    }
                }
                self.trends = bridge::trend_topics_for(&file.papers, &token).unwrap_or_default();
                self.papers = file.papers;
                self.graph = None;
                self.status = fill(t(lang, "projects.opened"), &[("name", &file.name)]);
                self.screen = Screen::Stats;
            }
            Err(e) if e == bridge::PROJECT_NOT_FOUND => {
                self.status = t(lang, "projects.not_found").to_string();
                self.refresh_projects();
            }
            Err(e) => {
                self.status = fill(t(lang, "projects.failed"), &[("reason", &e)]);
            }
        }
    }

    fn duplicate_project(&mut self, path: &std::path::Path, stem: &str) {
        let lang = self.lang;
        let dir = bridge::project_dir(&self.location.data_dir);
        let result = bridge::load_project(path)
            .and_then(|file| bridge::save_project(&dir, &format!("{stem} copy"), &file.papers));
        match result {
            Ok(_) => {
                self.status = fill(t(lang, "projects.duplicated"), &[("name", stem)]);
                self.refresh_projects();
            }
            Err(e) if e == bridge::PROJECT_NOT_FOUND => {
                self.status = t(lang, "projects.not_found").to_string();
                self.refresh_projects();
            }
            Err(e) => {
                self.status = fill(t(lang, "projects.failed"), &[("reason", &e)]);
            }
        }
    }

    /// Tema Callon (peta tematik) dan burst kata kunci (W-07).
    fn theme_burst_sections(&self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.add_space(12.0);
        ui.label(egui::RichText::new(t(lang, "stats.thematic_map")).strong());
        if self.themes.is_empty() {
            ui.label(t(lang, "stats.not_enough_data"));
        } else {
            egui::Grid::new("callon_grid").striped(true).show(ui, |ui| {
                ui.label(t(lang, "stats.cluster"));
                ui.label(t(lang, "stats.quadrant"));
                ui.label(t(lang, "stats.centrality"));
                ui.label(t(lang, "stats.density"));
                ui.label(t(lang, "stats.terms"));
                ui.end_row();
                for theme in &self.themes {
                    ui.label(theme.cluster.to_string());
                    ui.label(quadrant_label(lang, theme.quadrant));
                    ui.label(format!("{:.2}", theme.centrality));
                    ui.label(format!("{:.2}", theme.density));
                    let shown: Vec<&str> = theme.terms.iter().take(6).map(|s| s.as_str()).collect();
                    ui.label(shown.join(", "));
                    ui.end_row();
                }
            });
        }

        ui.add_space(12.0);
        ui.label(egui::RichText::new(t(lang, "stats.burst")).strong());
        if self.bursts.is_empty() {
            ui.label(t(lang, "stats.not_enough_data"));
        } else {
            egui::Grid::new("burst_grid").striped(true).show(ui, |ui| {
                ui.label(t(lang, "stats.keyword"));
                ui.label(t(lang, "stats.years"));
                ui.label(t(lang, "stats.docs"));
                ui.label(t(lang, "stats.weight"));
                ui.end_row();
                for row in &self.bursts {
                    ui.label(row.term.as_str());
                    ui.label(format!("{}–{}", row.burst.start_year, row.burst.end_year));
                    ui.label(row.burst.total_events.to_string());
                    ui.label(format!("{:.2}", row.burst.weight));
                    ui.end_row();
                }
            });
        }

        ui.add_space(12.0);
        ui.label(egui::RichText::new(t(lang, "stats.trends")).strong());
        if self.trends.is_empty() {
            ui.label(t(lang, "stats.not_enough_data"));
        } else {
            egui::Grid::new("trend_grid").striped(true).show(ui, |ui| {
                ui.label(t(lang, "stats.keyword"));
                ui.label(t(lang, "stats.docs"));
                ui.label(t(lang, "stats.recent"));
                ui.label(t(lang, "stats.years"));
                ui.label(t(lang, "stats.weight"));
                ui.end_row();
                for topic in &self.trends {
                    ui.label(topic.term.as_str());
                    ui.label(topic.total.to_string());
                    ui.label(topic.recent_count.to_string());
                    ui.label(format!("{}–{}", topic.first_year, topic.last_year));
                    ui.label(format!("{:.2}", topic.score));
                    ui.end_row();
                }
            });
        }
    }

    fn settings_screen(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.heading(t(lang, "nav.settings"));
        ui.add_space(8.0);
        self.shortcut_help(ui);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(t(lang, "settings.language"));
            ui.selectable_value(&mut self.lang, Lang::En, "English");
            ui.selectable_value(&mut self.lang, Lang::Id, "Bahasa Indonesia");
        });
        ui.horizontal(|ui| {
            ui.label(t(lang, "settings.threads"));
            if ui
                .add(egui::Slider::new(
                    &mut self.threads,
                    bibsna_core::MIN_RAYON_THREADS..=bibsna_core::MAX_RAYON_THREADS,
                ))
                .changed()
            {
                self.threads = bridge::set_threads(self.threads);
            }
        });
        ui.horizontal(|ui| {
            ui.label(t(lang, "settings.theme"));
            ui.selectable_value(&mut self.mode, ThemeMode::Light, t(lang, "settings.light"));
            ui.selectable_value(&mut self.mode, ThemeMode::Dark, t(lang, "settings.dark"));
        });
        ui.add_space(8.0);
        ui.label(format!(
            "{}: {}",
            t(lang, "settings.data_dir"),
            self.location.data_dir.display()
        ));
        ui.label(format!(
            "Biblionexa {} · engine {}",
            env!("CARGO_PKG_VERSION"),
            bridge::engine_version()
        ));
        ui.add_space(8.0);
        if ui.button(t(lang, "settings.self_check")).clicked() {
            let report = bridge::self_check();
            self.self_check_lines = report
                .checks
                .iter()
                .map(|c| {
                    format!(
                        "[{}] {}: {}",
                        if c.passed { "PASS" } else { "FAIL" },
                        c.name,
                        c.detail
                    )
                })
                .collect();
        }
        for line in &self.self_check_lines {
            ui.monospace(line.as_str());
        }
        ui.add_space(12.0);
        ui.checkbox(&mut self.diagnostics, t(lang, "settings.diagnostics"));
        ui.add_space(12.0);
        ui.label(t(lang, "settings.api_key"));
        ui.add(egui::TextEdit::singleline(&mut self.api_key).password(true));
        ui.label(egui::RichText::new(t(lang, "settings.api_key_note")).weak());
        ui.add_space(12.0);
        ui.collapsing(t(lang, "settings.about"), |ui| {
            ui.label(format!("Biblionexa {}", env!("CARGO_PKG_VERSION")));
            ui.label(t(lang, "settings.about_body"));
        });
    }
}

impl eframe::App for App {
    // egui/eframe 0.38: `ui` menggantikan `update`; `logic` untuk state.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        theme::apply(&ctx, self.mode);
        self.poll_job(&ctx);
        self.accept_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);

        self.data_problem_dialog(&ctx);

        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading(t(self.lang, "app.title"));
                ui.label(t(self.lang, "app.tagline"));
            });
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            self.status_bar(ui);
        });
        egui::Panel::left("nav")
            .exact_size(180.0)
            .resizable(false)
            .show(ui, |ui| self.nav(ui));
        if self.screen == Screen::Canvas {
            egui::Panel::right("inspector")
                .default_size(260.0)
                .show(ui, |ui| self.inspector(ui));
        }
        egui::CentralPanel::default().show(ui, |ui| match self.screen {
            Screen::Import => self.import_screen(ui),
            Screen::Builder => self.builder_screen(ui),
            Screen::Canvas => self.canvas_screen(ui),
            Screen::Table => self.table_screen(ui),
            Screen::Export => self.export_screen(ui),
            Screen::Inspector => self.inspector_screen(ui),
            Screen::Stats => self.stats_screen(ui),
            Screen::Settings => self.settings_screen(ui),
            Screen::Projects => self.projects_screen(ui),
        });
    }
}

/// Langkah yang dilakukan Esc (master §5.16). Urutan: picker jalur, sorotan,
/// seleksi, lalu job (Esc pertama mengaktifkan konfirmasi, Esc kedua membatalkan).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscStep {
    ClearPath,
    ClearHighlight,
    ClearSelection,
    ArmCancel,
    CancelJob,
    Nothing,
}

/// Keputusan Esc sebagai fungsi murni agar urutannya bisa diuji.
pub fn esc_step(
    has_path: bool,
    has_highlight: bool,
    has_selection: bool,
    has_job: bool,
    armed: bool,
) -> EscStep {
    if has_path {
        EscStep::ClearPath
    } else if has_highlight {
        EscStep::ClearHighlight
    } else if has_selection {
        EscStep::ClearSelection
    } else if has_job {
        if armed {
            EscStep::CancelJob
        } else {
            EscStep::ArmCancel
        }
    } else {
        EscStep::Nothing
    }
}

/// Judul job untuk tampilan. Label internal (`job.label`) tetap dipakai untuk
/// routing hasil; fungsi ini hanya memetakan ke teks i18n. Label dinamis
/// (mis. nama berkas ekspor) ditampilkan apa adanya.
fn job_title(lang: Lang, label: &str) -> &str {
    match label {
        "keyword map" => t(lang, "job.keyword_map"),
        "anonymized map" => t(lang, "job.anonymized_map"),
        "map builder" => t(lang, "job.map_builder"),
        "ego network" => t(lang, "job.ego"),
        "shortest path" => t(lang, "job.path"),
        "analysis" => t(lang, "job.analysis"),
        "OpenAlex validate" => t(lang, "job.oa_validate"),
        "OpenAlex fetch" => t(lang, "job.oa_fetch"),
        other => other,
    }
}

/// Label kuadran Callon dalam bahasa aktif.
fn quadrant_label(lang: Lang, quadrant: Quadrant) -> &'static str {
    match quadrant {
        Quadrant::Motor => t(lang, "stats.q_motor"),
        Quadrant::Basic => t(lang, "stats.q_basic"),
        Quadrant::Niche => t(lang, "stats.q_niche"),
        Quadrant::EmergingOrDeclining => t(lang, "stats.q_emerging"),
    }
}

/// Kunci i18n untuk judul kolom tabel.
fn col_key(field: Field) -> &'static str {
    match field {
        Field::Title => "table.col.title",
        Field::Authors => "table.col.authors",
        Field::Year => "table.col.year",
        Field::Source => "table.col.source",
        Field::Citations => "table.col.citations",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esc_clears_in_order_before_job() {
        // Picker jalur lebih dulu dari sorotan, sorotan dari seleksi.
        assert_eq!(esc_step(true, true, true, true, true), EscStep::ClearPath);
        assert_eq!(
            esc_step(false, true, true, true, true),
            EscStep::ClearHighlight
        );
        assert_eq!(
            esc_step(false, false, true, true, true),
            EscStep::ClearSelection
        );
    }

    #[test]
    fn esc_cancels_job_only_on_second_press() {
        assert_eq!(
            esc_step(false, false, false, true, false),
            EscStep::ArmCancel
        );
        assert_eq!(
            esc_step(false, false, false, true, true),
            EscStep::CancelJob
        );
    }

    #[test]
    fn esc_without_anything_does_nothing() {
        assert_eq!(
            esc_step(false, false, false, false, false),
            EscStep::Nothing
        );
        assert_eq!(esc_step(false, false, false, false, true), EscStep::Nothing);
    }

    #[test]
    fn job_titles_are_translated_in_both_languages() {
        for label in [
            "keyword map",
            "anonymized map",
            "map builder",
            "ego network",
            "shortest path",
            "analysis",
            "OpenAlex validate",
            "OpenAlex fetch",
        ] {
            for lang in [Lang::En, Lang::Id] {
                assert_ne!(
                    job_title(lang, label),
                    label,
                    "{lang:?} {label} belum diterjemahkan"
                );
            }
        }
        // Label dinamis (mis. nama berkas) ditampilkan apa adanya.
        assert_eq!(job_title(Lang::Id, "/tmp/x.csv"), "/tmp/x.csv");
    }

    #[test]
    fn quadrant_labels_exist_in_both_languages() {
        for lang in [Lang::En, Lang::Id] {
            for q in [
                Quadrant::Motor,
                Quadrant::Basic,
                Quadrant::Niche,
                Quadrant::EmergingOrDeclining,
            ] {
                let label = quadrant_label(lang, q);
                assert_ne!(label, "", "{lang:?} {q:?}");
                assert!(!label.starts_with("stats."), "tak terterjemahkan: {label}");
            }
        }
    }

    #[test]
    fn column_titles_exist_in_both_languages() {
        for lang in [Lang::En, Lang::Id] {
            for field in Field::ALL {
                let key = col_key(field);
                assert_ne!(t(lang, key), key, "{lang:?} {key} tidak ada");
            }
        }
    }
}
