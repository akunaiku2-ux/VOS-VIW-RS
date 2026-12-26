//! i18n EN/ID (master Lampiran B, UI-HC-09): parity 100%.
//!
//! Kunci berpola `area.komponen.makna`. Kalimat tidak disusun dari
//! potongan; placeholder bernama `{nama}`. Istilah metrik (PageRank,
//! Betweenness, Leiden) tidak diterjemahkan paksa. Data pengguna
//! tidak diterjemahkan.
//!
//! Test `i18n_parity_en_id` menegaskan himpunan kunci EN == ID dan
//! placeholder sama (master §8.1). String tampil dilarang ditulis
//! langsung di `ui/` — semua lewat `t()`.

/// Bahasa UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Id,
}

impl Lang {
    /// Kode singkat (`en`/`id`).
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Id => "id",
        }
    }
}

/// Tabel EN: (kunci, teks).
pub const EN: &[(&str, &str)] = &[
    ("app.title", "Biblionexa"),
    ("app.tagline", "Bibliometrics & SNA workstation"),
    ("nav.projects", "Projects"),
    ("nav.import", "Import"),
    ("nav.openalex", "OpenAlex"),
    ("nav.build", "Map Builder"),
    ("nav.canvas", "Canvas"),
    ("nav.table", "Data Table"),
    ("nav.stats", "Stats"),
    ("nav.export", "Export"),
    ("nav.settings", "Settings"),
    ("action.cancel", "Cancel"),
    ("action.rerun", "Re-run"),
    ("action.validate", "Validate"),
    ("action.fetch", "Fetch"),
    ("action.export", "Export"),
    ("action.fit", "Fit to screen"),
    ("action.build", "Build map"),
    ("action.open", "Open"),
    ("action.save", "Save"),
    ("action.delete", "Delete"),
    ("action.duplicate", "Duplicate"),
    ("action.undo", "Undo"),
    ("action.merge", "Merge"),
    ("action.split", "Split"),
    ("action.defer", "Defer"),
    ("action.run_layout", "Run layout"),
    ("action.ego", "Ego network"),
    ("action.path", "Shortest path"),
    ("action.search", "Search"),
    ("action.new_project", "New project"),
    ("action.import", "Import"),
    ("action.close", "Close"),
    ("action.apply", "Apply"),
    ("action.reset_default", "Reset to default"),
    ("drop.hint", "Drop files here to import"),
    (
        "drop.formats",
        "Scopus · WoS · RIS · BibTeX · PubMed · GEXF · Edge CSV",
    ),
    ("badge.exact", "Exact"),
    ("badge.approx", "Approx. ({k} sources)"),
    ("badge.sample", "Sample data"),
    ("badge.portable", "Portable"),
    ("canvas.edges_shown", "Showing {shown} of {total} edges"),
    ("canvas.nodes_shown", "Showing {shown} of {total} nodes"),
    (
        "canvas.empty",
        "No map yet. Import data and build a map to explore.",
    ),
    ("canvas.mode_network", "Network"),
    ("canvas.mode_overlay", "Overlay"),
    ("canvas.mode_density", "Density"),
    ("canvas.mode_themes", "Themes"),
    ("path.none", "These nodes are not connected"),
    ("path.length", "Path length: {n} hops"),
    ("threshold.passing", "{count} items meet the threshold"),
    ("coverage.field", "{field} available in {pct}% of documents"),
    ("quota.exhausted", "Daily quota used up. Resets in {time}."),
    (
        "anonymize.warning",
        "Network structure may still reveal identities",
    ),
    ("anonymize.on", "Anonymize actor IDs"),
    ("inspector.layout", "Layout"),
    ("inspector.clustering", "Clustering"),
    ("inspector.appearance", "Appearance"),
    ("inspector.seed", "Seed"),
    ("inspector.resolution", "Resolution"),
    ("inspector.min_cluster", "Min cluster size"),
    ("inspector.size_by", "Size by"),
    ("inspector.color_by", "Color by"),
    ("inspector.palette", "Palette"),
    ("inspector.labels", "Labels"),
    ("inspector.clusters", "{count} clusters · Q = {q}"),
    ("stats.documents", "Documents"),
    ("stats.authors", "Authors"),
    ("stats.sources", "Sources"),
    ("stats.years", "Years"),
    ("stats.citations_per_doc", "Citations/doc"),
    ("stats.annual_growth", "Annual growth"),
    ("stats.top_authors", "Top authors"),
    ("stats.top_sources", "Top sources"),
    ("stats.bradford", "Bradford"),
    ("stats.lotka", "Lotka"),
    ("stats.thematic_map", "Thematic map"),
    ("stats.burst", "Burst"),
    ("stats.kpi", "Indicators"),
    ("stats.cluster", "Cluster"),
    ("stats.quadrant", "Quadrant"),
    ("stats.centrality", "Centrality"),
    ("stats.density", "Density"),
    ("stats.terms", "Terms"),
    ("stats.keyword", "Keyword"),
    ("stats.docs", "Documents"),
    ("stats.weight", "Weight"),
    ("stats.q_motor", "Motor"),
    ("stats.q_basic", "Basic"),
    ("stats.q_niche", "Niche"),
    ("stats.q_emerging", "Emerging or declining"),
    ("stats.total_citations", "Total citations"),
    ("stats.years_active", "Years active"),
    ("stats.first_last_year", "First–last year"),
    (
        "stats.not_enough_data",
        "Not enough data for this analysis.",
    ),
    ("stats.core_sources", "Core sources (zone 1): {count}"),
    ("stats.multiplier", "Bradford multiplier: {value}"),
    (
        "stats.not_enough_zones",
        "Multiplier needs at least 2 zones.",
    ),
    ("stats.zone", "Zone"),
    ("stats.articles", "Articles"),
    ("stats.cumulative", "Cumulative"),
    ("stats.unknown_source", "Articles without source: {count}"),
    ("stats.exponent", "Lotka exponent n: {value}"),
    ("stats.papers_per_author", "Papers per author"),
    ("stats.observed_authors", "Observed authors"),
    ("stats.expected_authors", "Expected authors"),
    ("stats.empty", "Import data to see statistics."),
    ("import.step_file", "File"),
    ("import.step_mapping", "Column mapping"),
    ("import.step_preview", "Preview"),
    ("import.step_dedup", "Dedup review"),
    ("import.step_summary", "Summary"),
    ("import.candidate", "Candidate {i} of {n}"),
    ("import.reason", "Reason: {reason}"),
    (
        "import.summary_flow",
        "In: {input} · parse failed: {failed} · merged: {merged} · final: {final}",
    ),
    ("export.format", "Format"),
    ("export.preset", "Preset"),
    ("export.dpi", "DPI"),
    ("export.preview", "Preview"),
    ("export.smallest_label", "Smallest label: {pt} pt"),
    ("export.hidden_labels", "Hidden: {n}"),
    ("settings.theme", "Theme"),
    ("settings.language", "Language"),
    ("settings.threads", "Worker threads"),
    ("settings.api_key", "OpenAlex API key (optional)"),
    ("settings.about", "About & licenses"),
    ("settings.diagnostics", "Show frame diagnostics"),
    ("diag.frame", "Last frame interval: {ms} ms ({fps} fps)"),
    ("status.nodes_edges", "{nodes} nodes · {edges} edges"),
    ("status.selected", "Selected: {label}"),
    ("status.job_running", "Running: {job} ({pct}%)"),
    ("status.job_cancelled", "Cancelled: {job}"),
    ("status.job_failed", "Failed: {job} — {detail}"),
    ("status.job_done", "Done: {job}"),
    (
        "error.unknown_format",
        "Unknown format. Choose a format manually.",
    ),
    ("error.partial_rows", "Some rows failed. {n} rows reported."),
    (
        "error.empty_map",
        "Map is empty at this threshold. {n} items pass; lower the threshold.",
    ),
    (
        "error.offline",
        "Offline. Local features still work; OpenAlex is disabled.",
    ),
    (
        "error.newer_version",
        "Project file is from a newer version. It was not overwritten.",
    ),
    (
        "error.disk_full",
        "Disk full during export. Previous file kept.",
    ),
    (
        "error.gpu",
        "GPU not compatible. Showing a clear message; try software rendering.",
    ),
    (
        "error.crash_recovery",
        "Previous launch crashed. Restore autosave?",
    ),
    (
        "error.memory",
        "Not enough memory. Raise the threshold or use the largest component.",
    ),
    (
        "oql.hint",
        "Write an OQL query, then Validate (free) before Fetch.",
    ),
    (
        "oql.corpus_all",
        "Include all corpus (more results, mixed metadata quality)",
    ),
    (
        "oql.estimate",
        "Estimated results: {n} · requests: {r} · cost: {c}",
    ),
    ("oql.partial", "Partial results (server timeout)"),
    ("builder.mode_bibliometric", "Bibliometric"),
    ("builder.mode_sna", "SNA"),
    ("builder.unit", "Unit of analysis"),
    ("builder.counting", "Counting"),
    ("builder.counting_full", "Full"),
    ("builder.counting_fractional", "Fractional"),
    ("builder.threshold", "Minimum occurrences"),
    ("builder.thesaurus", "Thesaurus editor"),
    ("builder.rebuild_hint", "Map needs rebuild"),
    ("table.search", "Search (FTS5)"),
    ("table.empty", "No rows."),
    ("table.filter", "Filter title, author, or source"),
    ("table.rows", "{shown} of {total} rows"),
    ("table.col.title", "Title"),
    ("table.col.authors", "Authors"),
    ("table.col.year", "Year"),
    ("table.col.source", "Source"),
    ("table.col.citations", "Citations"),
    ("projects.recent", "Recent projects"),
    ("projects.quick_start", "OpenAlex OQL quick start"),
    ("projects.not_found", "Not found — locate again"),
    ("projects.refresh", "Refresh list"),
    (
        "projects.save_title",
        "Save the current import as a project",
    ),
    ("projects.name", "Project name"),
    ("projects.save_current", "Save project"),
    ("projects.saved", "Project saved: {path}"),
    ("projects.failed", "Project action failed: {reason}"),
    (
        "projects.empty",
        "No projects yet. Import papers, then save them here.",
    ),
    ("projects.duplicate", "Duplicate"),
    ("projects.delete", "Delete"),
    ("projects.confirm_delete", "Confirm delete"),
    ("projects.deleted", "Project deleted: {name}"),
    ("projects.duplicated", "Project duplicated: {name}"),
    ("projects.opened", "Project opened: {name}"),
    ("projects.sample", "Sample project (open data)"),
    ("common.loading", "Loading…"),
    ("common.error", "Error"),
    ("common.empty", "Nothing here yet."),
    ("common.next_step", "Next step: {step}"),
    ("tooltip.degree", "Number of direct neighbours"),
    (
        "tooltip.betweenness",
        "How often a node lies on shortest paths",
    ),
    (
        "tooltip.pagerank",
        "Importance derived from important neighbours",
    ),
    ("tooltip.closeness", "How near a node is to others"),
    (
        "tooltip.kcore",
        "Core layer where each node has at least k neighbours",
    ),
    ("tooltip.modularity", "Strength of community separation"),
    ("tooltip.density", "Share of possible links that exist"),
    ("tooltip.burst", "Sudden rise of a term in a period"),
    (
        "tooltip.bradford",
        "Articles concentrate in a few core sources",
    ),
    (
        "tooltip.lotka",
        "Few authors are prolific, many publish once",
    ),
    ("tooltip.link_strength", "Sum of the node's link weights"),
    (
        "tooltip.counting",
        "Each item counts fully / is split among contributors",
    ),
    ("settings.light", "Light"),
    ("settings.dark", "Dark"),
    ("settings.self_check", "Run self-check"),
    ("settings.data_dir", "Data folder"),
    ("status.job_busy", "Working: {job}"),
    ("import.pending_file", "File ready: {name}"),
    ("error.read", "Could not read file: {detail}"),
    (
        "exp.empty",
        "Build a map on the Canvas first, then export it.",
    ),
    ("exp.save", "Save…"),
    ("exp.done", "Exported to {path}"),
    ("nav.inspector", "Inspector"),
    ("inspector.empty", "Build a map on the Canvas first."),
    ("inspector.exact", "Exact betweenness (slower)"),
    (
        "inspector.leiden",
        "Leiden communities (instead of Louvain)",
    ),
    ("wizard.title", "Import review"),
    ("wizard.step_file", "1 File"),
    ("wizard.step_mapping", "2 Mapping"),
    ("wizard.step_preview", "3 Preview"),
    ("wizard.step_dedup", "4 Dedup"),
    ("wizard.step_summary", "5 Summary"),
    ("wizard.file", "Source: {source} · rows read: {rows} · rejected: {rejected}"),
    ("wizard.mapping_auto", "Column mapping is automatic for each format. Manual mapping is not available yet."),
    ("wizard.col_title", "Title"),
    ("wizard.col_year", "Year"),
    ("wizard.col_authors", "Authors"),
    ("wizard.col_pair_a", "Record A"),
    ("wizard.col_pair_b", "Record B"),
    ("wizard.col_similarity", "Similarity"),
    ("wizard.col_strategy", "Strategy"),
    ("wizard.no_duplicates", "No duplicates found."),
    ("wizard.dedup_count", "Showing {shown} of {total} duplicate pairs."),
    ("wizard.decisions_note", "Per-pair split is not available: the engine merges duplicates in one pass. Use Undo to restore all records."),
    ("wizard.summary", "Parsed: {parsed} · after dedup: {final} · merged: {merged}"),
    ("wizard.undo", "Undo deduplication"),
    ("wizard.undone", "Deduplication undone: all parsed records restored."),
    ("oa.title", "OpenAlex query (OQL)"),
    ("oa.hint", "e.g. title.search:bibliometrics"),
    ("oa.validate", "Validate (free)"),
    ("oa.fetch", "Fetch first page (25 records)"),
    ("oa.validated", "OpenAlex validation: {verdict}"),
    (
        "oa.partial",
        "OpenAlex returned a partial page (server timeout); records may be missing.",
    ),
    ("inspector.recompute", "Recompute"),
    ("inspector.node", "Selected node"),
    ("inspector.label_col", "Label"),
    ("inspector.degree", "Degree"),
    ("inspector.cluster", "Cluster"),
    (
        "inspector.no_selection",
        "Click a node on the Canvas to see its details.",
    ),
    ("exp.graph", "Graph"),
    (
        "settings.api_key_note",
        "Kept in memory for this session only. Never written to disk.",
    ),
    (
        "settings.about_body",
        "Clean-room Apache-2.0. No telemetry. This screen makes no network calls.",
    ),
    ("canvas.hops", "Hops"),
    ("canvas.ego", "Ego network"),
    ("canvas.path_start", "Set path start"),
    ("canvas.path_to", "Path to selected"),
    ("canvas.clear", "Clear highlight"),
    ("canvas.ego_done", "Ego network highlighted."),
    ("canvas.path_done", "Path highlighted: {hops} hops."),
    (
        "canvas.start_set",
        "Path start set. Select a second node and press Path to selected.",
    ),
    (
        "canvas.unreachable",
        "No path: the nodes are not connected.",
    ),
    ("canvas.failed", "Failed: {reason}"),
];

/// Tabel ID: (kunci, teks).
pub const ID: &[(&str, &str)] = &[
    ("app.title", "Biblionexa"),
    ("app.tagline", "Workstation bibliometrik & SNA"),
    ("nav.projects", "Proyek"),
    ("nav.import", "Impor"),
    ("nav.openalex", "OpenAlex"),
    ("nav.build", "Pembuat Peta"),
    ("nav.canvas", "Kanvas"),
    ("nav.table", "Tabel Data"),
    ("nav.stats", "Statistik"),
    ("nav.export", "Ekspor"),
    ("nav.settings", "Pengaturan"),
    ("action.cancel", "Batalkan"),
    ("action.rerun", "Jalankan ulang"),
    ("action.validate", "Validasi"),
    ("action.fetch", "Ambil data"),
    ("action.export", "Ekspor"),
    ("action.fit", "Paskan ke layar"),
    ("action.build", "Bangun peta"),
    ("action.open", "Buka"),
    ("action.save", "Simpan"),
    ("action.delete", "Hapus"),
    ("action.duplicate", "Duplikat"),
    ("action.undo", "Urungkan"),
    ("action.merge", "Gabung"),
    ("action.split", "Pisah"),
    ("action.defer", "Tunda"),
    ("action.run_layout", "Jalankan Layout"),
    ("action.ego", "Jaringan Ego"),
    ("action.path", "Jalur terpendek"),
    ("action.search", "Cari"),
    ("action.new_project", "Proyek baru"),
    ("action.import", "Impor"),
    ("action.close", "Tutup"),
    ("action.apply", "Terapkan"),
    ("action.reset_default", "Kembali ke default"),
    ("drop.hint", "Letakkan file di sini untuk mengimpor"),
    (
        "drop.formats",
        "Scopus · WoS · RIS · BibTeX · PubMed · GEXF · Edge CSV",
    ),
    ("badge.exact", "Eksak"),
    ("badge.approx", "Perkiraan ({k} sumber)"),
    ("badge.sample", "Data contoh"),
    ("badge.portable", "Portabel"),
    (
        "canvas.edges_shown",
        "Menampilkan {shown} dari {total} hubungan",
    ),
    (
        "canvas.nodes_shown",
        "Menampilkan {shown} dari {total} node",
    ),
    (
        "canvas.empty",
        "Belum ada peta. Impor data dan bangun peta untuk menjelajah.",
    ),
    ("canvas.mode_network", "Jaringan"),
    ("canvas.mode_overlay", "Overlay"),
    ("canvas.mode_density", "Kepadatan"),
    ("canvas.mode_themes", "Tema"),
    ("path.none", "Kedua node tidak terhubung"),
    ("path.length", "Panjang jalur: {n} lompatan"),
    ("threshold.passing", "{count} item memenuhi ambang"),
    ("coverage.field", "{field} tersedia pada {pct}% dokumen"),
    ("quota.exhausted", "Kuota harian habis. Pulih dalam {time}."),
    (
        "anonymize.warning",
        "Struktur jaringan masih bisa mengungkap identitas",
    ),
    ("anonymize.on", "Anonimkan ID aktor"),
    ("inspector.layout", "Layout"),
    ("inspector.clustering", "Klaster"),
    ("inspector.appearance", "Tampilan"),
    ("inspector.seed", "Seed"),
    ("inspector.resolution", "Resolusi"),
    ("inspector.min_cluster", "Ukuran klaster min."),
    ("inspector.size_by", "Ukuran menurut"),
    ("inspector.color_by", "Warna menurut"),
    ("inspector.palette", "Palet"),
    ("inspector.labels", "Label"),
    ("inspector.clusters", "{count} klaster · Q = {q}"),
    ("stats.documents", "Dokumen"),
    ("stats.authors", "Penulis"),
    ("stats.sources", "Sumber"),
    ("stats.years", "Tahun"),
    ("stats.citations_per_doc", "Sitasi/dok"),
    ("stats.annual_growth", "Pertumbuhan tahunan"),
    ("stats.top_authors", "Penulis teratas"),
    ("stats.top_sources", "Sumber teratas"),
    ("stats.bradford", "Bradford"),
    ("stats.lotka", "Lotka"),
    ("stats.thematic_map", "Peta tematik"),
    ("stats.burst", "Burst"),
    ("stats.kpi", "Indikator"),
    ("stats.cluster", "Klaster"),
    ("stats.quadrant", "Kuadran"),
    ("stats.centrality", "Sentralitas"),
    ("stats.density", "Kepadatan"),
    ("stats.terms", "Istilah"),
    ("stats.keyword", "Kata kunci"),
    ("stats.docs", "Dokumen"),
    ("stats.weight", "Bobot"),
    ("stats.q_motor", "Motor"),
    ("stats.q_basic", "Dasar"),
    ("stats.q_niche", "Niche"),
    ("stats.q_emerging", "Muncul atau menurun"),
    ("stats.total_citations", "Total sitasi"),
    ("stats.years_active", "Tahun aktif"),
    ("stats.first_last_year", "Tahun awal–akhir"),
    (
        "stats.not_enough_data",
        "Data belum cukup untuk analisis ini.",
    ),
    ("stats.core_sources", "Sumber inti (zona 1): {count}"),
    ("stats.multiplier", "Pengganda Bradford: {value}"),
    (
        "stats.not_enough_zones",
        "Pengganda membutuhkan minimal 2 zona.",
    ),
    ("stats.zone", "Zona"),
    ("stats.articles", "Artikel"),
    ("stats.cumulative", "Kumulatif"),
    ("stats.unknown_source", "Artikel tanpa sumber: {count}"),
    ("stats.exponent", "Eksponen Lotka n: {value}"),
    ("stats.papers_per_author", "Makalah per penulis"),
    ("stats.observed_authors", "Penulis teramati"),
    ("stats.expected_authors", "Penulis teoretis"),
    ("stats.empty", "Impor data untuk melihat statistik."),
    ("import.step_file", "File"),
    ("import.step_mapping", "Pemetaan kolom"),
    ("import.step_preview", "Pratinjau"),
    ("import.step_dedup", "Tinjauan dedup"),
    ("import.step_summary", "Ringkasan"),
    ("import.candidate", "Kandidat {i} dari {n}"),
    ("import.reason", "Alasan: {reason}"),
    (
        "import.summary_flow",
        "Masuk: {input} · gagal parse: {failed} · digabung: {merged} · akhir: {final}",
    ),
    ("export.format", "Format"),
    ("export.preset", "Preset"),
    ("export.dpi", "DPI"),
    ("export.preview", "Pratinjau"),
    ("export.smallest_label", "Label terkecil: {pt} pt"),
    ("export.hidden_labels", "Tersembunyi: {n}"),
    ("settings.theme", "Tema"),
    ("settings.language", "Bahasa"),
    ("settings.threads", "Thread pekerja"),
    ("settings.api_key", "Kunci API OpenAlex (opsional)"),
    ("settings.about", "Tentang & lisensi"),
    ("settings.diagnostics", "Tampilkan diagnostik frame"),
    ("diag.frame", "Interval frame terakhir: {ms} md ({fps} fps)"),
    ("status.nodes_edges", "{nodes} node · {edges} hubungan"),
    ("status.selected", "Terpilih: {label}"),
    ("status.job_running", "Berjalan: {job} ({pct}%)"),
    ("status.job_cancelled", "Dibatalkan: {job}"),
    ("status.job_failed", "Gagal: {job} — {detail}"),
    ("status.job_done", "Selesai: {job}"),
    (
        "error.unknown_format",
        "Format tak dikenali. Pilih format secara manual.",
    ),
    (
        "error.partial_rows",
        "Sebagian baris rusak. {n} baris dilaporkan.",
    ),
    (
        "error.empty_map",
        "Peta kosong pada ambang ini. {n} item lolos; turunkan ambang.",
    ),
    (
        "error.offline",
        "Offline. Fitur lokal tetap jalan; OpenAlex dinonaktifkan.",
    ),
    (
        "error.newer_version",
        "File proyek dari versi lebih baru. Tidak ditimpa.",
    ),
    (
        "error.disk_full",
        "Disk penuh saat ekspor. File lama dipertahankan.",
    ),
    (
        "error.gpu",
        "GPU tidak kompatibel. Menampilkan pesan jelas; coba rendering perangkat lunak.",
    ),
    (
        "error.crash_recovery",
        "Peluncuran sebelumnya crash. Pulihkan autosave?",
    ),
    (
        "error.memory",
        "Memori tidak cukup. Naikkan ambang atau pakai komponen terbesar.",
    ),
    (
        "oql.hint",
        "Tulis query OQL, lalu Validasi (gratis) sebelum Ambil data.",
    ),
    (
        "oql.corpus_all",
        "Sertakan semua korpus (hasil lebih banyak, mutu metadata beragam)",
    ),
    (
        "oql.estimate",
        "Perkiraan hasil: {n} · permintaan: {r} · biaya: {c}",
    ),
    ("oql.partial", "Hasil parsial (timeout server)"),
    ("builder.mode_bibliometric", "Bibliometrik"),
    ("builder.mode_sna", "SNA"),
    ("builder.unit", "Unit analisis"),
    ("builder.counting", "Counting"),
    ("builder.counting_full", "Full"),
    ("builder.counting_fractional", "Fractional"),
    ("builder.threshold", "Kemunculan minimum"),
    ("builder.thesaurus", "Editor thesaurus"),
    ("builder.rebuild_hint", "Peta perlu dibangun ulang"),
    ("table.search", "Cari (FTS5)"),
    ("table.empty", "Tidak ada baris."),
    ("table.filter", "Saring judul, penulis, atau sumber"),
    ("table.rows", "{shown} dari {total} baris"),
    ("table.col.title", "Judul"),
    ("table.col.authors", "Penulis"),
    ("table.col.year", "Tahun"),
    ("table.col.source", "Sumber"),
    ("table.col.citations", "Sitasi"),
    ("projects.recent", "Proyek terakhir"),
    ("projects.quick_start", "Mulai cepat OQL OpenAlex"),
    ("projects.not_found", "Tidak ditemukan — cari ulang"),
    ("projects.refresh", "Muat ulang daftar"),
    (
        "projects.save_title",
        "Simpan impor saat ini sebagai proyek",
    ),
    ("projects.name", "Nama proyek"),
    ("projects.save_current", "Simpan proyek"),
    ("projects.saved", "Proyek tersimpan: {path}"),
    ("projects.failed", "Aksi proyek gagal: {reason}"),
    (
        "projects.empty",
        "Belum ada proyek. Impor makalah, lalu simpan di sini.",
    ),
    ("projects.duplicate", "Duplikat"),
    ("projects.delete", "Hapus"),
    ("projects.confirm_delete", "Konfirmasi hapus"),
    ("projects.deleted", "Proyek dihapus: {name}"),
    ("projects.duplicated", "Proyek diduplikasi: {name}"),
    ("projects.opened", "Proyek dibuka: {name}"),
    ("projects.sample", "Proyek contoh (data terbuka)"),
    ("common.loading", "Memuat…"),
    ("common.error", "Error"),
    ("common.empty", "Belum ada di sini."),
    ("common.next_step", "Langkah berikutnya: {step}"),
    ("tooltip.degree", "Jumlah tetangga langsung sebuah node"),
    (
        "tooltip.betweenness",
        "Seberapa sering node berada di jalur terpendek",
    ),
    (
        "tooltip.pagerank",
        "Pentingnya node berdasarkan pentingnya tetangga",
    ),
    ("tooltip.closeness", "Seberapa dekat node ke node lain"),
    (
        "tooltip.kcore",
        "Lapisan inti tempat setiap node punya minimal k tetangga",
    ),
    (
        "tooltip.modularity",
        "Kekuatan pemisahan jaringan menjadi komunitas",
    ),
    (
        "tooltip.density",
        "Proporsi hubungan yang ada dari yang mungkin",
    ),
    (
        "tooltip.burst",
        "Lonjakan pemakaian istilah pada periode tertentu",
    ),
    (
        "tooltip.bradford",
        "Sebaran artikel terpusat pada sedikit sumber inti",
    ),
    (
        "tooltip.lotka",
        "Sedikit penulis sangat produktif, banyak penulis sekali terbit",
    ),
    ("tooltip.link_strength", "Jumlah bobot semua hubungan node"),
    (
        "tooltip.counting",
        "Tiap item dihitung penuh / dibagi antar kontributor",
    ),
    ("settings.light", "Terang"),
    ("settings.dark", "Gelap"),
    ("settings.self_check", "Jalankan self-check"),
    ("settings.data_dir", "Folder data"),
    ("status.job_busy", "Bekerja: {job}"),
    ("import.pending_file", "File siap: {name}"),
    ("error.read", "Gagal membaca file: {detail}"),
    ("exp.empty", "Bangun peta di Canvas dulu, lalu ekspor."),
    ("exp.save", "Simpan…"),
    ("exp.done", "Diekspor ke {path}"),
    ("nav.inspector", "Inspector"),
    ("inspector.empty", "Bangun peta di Canvas dulu."),
    ("inspector.exact", "Betweenness eksak (lebih lambat)"),
    ("inspector.leiden", "Komunitas Leiden (pengganti Louvain)"),
    ("wizard.title", "Tinjau impor"),
    ("wizard.step_file", "1 Berkas"),
    ("wizard.step_mapping", "2 Pemetaan"),
    ("wizard.step_preview", "3 Pratinjau"),
    ("wizard.step_dedup", "4 Dedup"),
    ("wizard.step_summary", "5 Ringkasan"),
    ("wizard.file", "Sumber: {source} · baris dibaca: {rows} · ditolak: {rejected}"),
    ("wizard.mapping_auto", "Pemetaan kolom otomatis untuk setiap format. Pemetaan manual belum tersedia."),
    ("wizard.col_title", "Judul"),
    ("wizard.col_year", "Tahun"),
    ("wizard.col_authors", "Penulis"),
    ("wizard.col_pair_a", "Rekaman A"),
    ("wizard.col_pair_b", "Rekaman B"),
    ("wizard.col_similarity", "Kemiripan"),
    ("wizard.col_strategy", "Strategi"),
    ("wizard.no_duplicates", "Tidak ada duplikat."),
    ("wizard.dedup_count", "Menampilkan {shown} dari {total} pasangan duplikat."),
    ("wizard.decisions_note", "Pisah per pasangan belum tersedia: engine menggabung duplikat dalam satu proses. Gunakan Undo untuk memulihkan semua rekaman."),
    ("wizard.summary", "Terurai: {parsed} · setelah dedup: {final} · digabung: {merged}"),
    ("wizard.undo", "Batalkan deduplikasi"),
    ("wizard.undone", "Deduplikasi dibatalkan: semua rekaman terurai dipulihkan."),
    ("oa.title", "Kueri OpenAlex (OQL)"),
    ("oa.hint", "contoh: title.search:bibliometrics"),
    ("oa.validate", "Validasi (gratis)"),
    ("oa.fetch", "Ambil halaman pertama (25 rekaman)"),
    ("oa.validated", "Validasi OpenAlex: {verdict}"),
    (
        "oa.partial",
        "OpenAlex mengembalikan halaman parsial (timeout server); rekaman mungkin hilang.",
    ),
    ("inspector.recompute", "Hitung ulang"),
    ("inspector.node", "Node terpilih"),
    ("inspector.label_col", "Label"),
    ("inspector.degree", "Derajat"),
    ("inspector.cluster", "Klaster"),
    (
        "inspector.no_selection",
        "Klik node di Canvas untuk melihat detailnya.",
    ),
    ("exp.graph", "Graf"),
    (
        "settings.api_key_note",
        "Hanya disimpan di memori selama sesi ini. Tidak pernah ditulis ke disk.",
    ),
    (
        "settings.about_body",
        "Clean-room Apache-2.0. Tanpa telemetri. Layar ini tidak melakukan panggilan jaringan.",
    ),
    ("canvas.hops", "Lompatan"),
    ("canvas.ego", "Jaringan ego"),
    ("canvas.path_start", "Atur awal jalur"),
    ("canvas.path_to", "Jalur ke terpilih"),
    ("canvas.clear", "Hapus sorotan"),
    ("canvas.ego_done", "Jaringan ego disorot."),
    ("canvas.path_done", "Jalur disorot: {hops} lompatan."),
    (
        "canvas.start_set",
        "Awal jalur ditetapkan. Pilih node kedua lalu tekan Jalur ke terpilih.",
    ),
    (
        "canvas.unreachable",
        "Tidak ada jalur: node tidak terhubung.",
    ),
    ("canvas.failed", "Gagal: {reason}"),
];

/// Cari teks untuk kunci pada bahasa; kunci tak dikenal → kunci itu
/// sendiri (tidak pernah string kosong diam-diam).
pub fn t(lang: Lang, key: &'static str) -> &'static str {
    let table = match lang {
        Lang::En => EN,
        Lang::Id => ID,
    };
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
        .unwrap_or(key)
}

/// Ganti placeholder `{nama}` dengan nilai.
pub fn fill(template: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (name, value) in pairs {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// Himpunan placeholder dalam template (untuk uji parity).
fn placeholders(template: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        if let Some(end) = after.find('}') {
            out.push(after[..end].to_string());
            rest = &after[end + 1..];
        } else {
            break;
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn i18n_parity_en_id() {
        let en_keys: BTreeSet<&str> = EN.iter().map(|(k, _)| *k).collect();
        let id_keys: BTreeSet<&str> = ID.iter().map(|(k, _)| *k).collect();
        assert_eq!(en_keys, id_keys, "EN and ID key sets must match");
        for (key, en_text) in EN {
            let id_text = ID.iter().find(|(k, _)| k == key).map(|(_, v)| *v).unwrap();
            assert_eq!(
                placeholders(en_text),
                placeholders(id_text),
                "placeholders must match for {key}"
            );
            assert!(!en_text.trim().is_empty(), "EN text empty for {key}");
            assert!(!id_text.trim().is_empty(), "ID text empty for {key}");
        }
    }

    #[test]
    fn fill_replaces_named_placeholders() {
        assert_eq!(
            fill(
                "Showing {shown} of {total} edges",
                &[("shown", "3"), ("total", "10")]
            ),
            "Showing 3 of 10 edges"
        );
    }
}
