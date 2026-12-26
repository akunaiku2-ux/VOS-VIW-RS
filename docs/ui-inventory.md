# UI Inventory — Biblionexa (AGENT-UI)

Inventaris layar Biblionexa. Kolom: ID layar | Platform | Nama | Aksi
utama | Data yang dibutuhkan | Status kontrak | Kondisi
kosong/memuat/error | Milestone.

## Status Koordinasi (dari Status Board Issue #2, 2026-12-24)

| Item | Nilai | Sumber |
|---|---|---|
| Nama brand | **Biblionexa** | ADR-0001 |
| `applicationId` Android | `io.biblionexa.android` | ADR-0001 |
| Desktop application ID | `io.biblionexa.desktop` | ADR-0001 |
| Versi Rust persis | **1.100.1** (disalin ke `windows/rust-toolchain.toml`) | `rust/rust-toolchain.toml` |
| Tag kontrak | `core-contract-v0.1.0` (terbit) | Status Board |
| Tag engine siap | `core-ready-v1.0.0` (terbit, kontrak 1.0.0) | Status Board |
| FFI Android | `bibsna-ffi` UniFFI 0.32.2 (`FfiEngine`, JSON) | `docs/contracts/uniffi-contract.md` |

M4 (live integration) **boleh dimulai** karena `core-ready-v1.0.0`
sudah terbit. Tidak ada `preview-mock` pada build rilis (UI-HC-10).

## Layar Windows (`windows/`)

| ID | Platform | Nama | Aksi utama | Data yang dibutuhkan | Status kontrak | Kosong / Memuat / Error | Milestone |
|---|---|---|---|---|---|---|---|
| W-01 | Windows | Projects | Buka/duplikat/hapus proyek, drop multi-file, OQL quick start | Daftar proyek (`data/projects/*.json`), engine version | Tersedia (`BibSnaEngine::version/contract_version`) | Kosong: ajakan import / Memuat: — / Error: file hilang → "tidak ditemukan" + cari ulang | M2 | **Update:** simpan impor sebagai proyek (`data/projects/*.json`), buka (hitung ulang statistik), duplikat, hapus dengan konfirmasi dua langkah, berkas hilang → "Tidak ditemukan — cari ulang", mulai cepat OQL. Belum: seret banyak berkas ke layar Projects, dan tampilan "Sampel".
| W-02 | Windows | Import & Dedup Wizard | File → Pemetaan → Pratinjau → Dedup → Ringkasan; gabung/pisah/tunda + undo | `import_papers`, `deduplicate_papers`, `ImportReport`, `DedupAuditEntry` | Tersedia penuh | Kosong: drop zone / Memuat: progress + Cancel / Error: baris gagal dilaporkan per nomor baris | M2 |
| W-03 | Windows | OpenAlex OQL Query Builder | Edit OQL, Validate (gratis), Fetch, pratinjau biaya, corpus toggle | `OpenAlexClient::{validate_oql, execute_oql, search_works}` via `bibsna-ingest` (bridge) | Tersedia di `bibsna-ingest`; **tidak** di facade `BibSnaEngine` → handoff `ui-to-core` diminta untuk eksposur facade | Kosong: editor kosong / Memuat: progress per halaman + Cancel / Error: 429/403/5xx ditangani per master §5.7 | M2 | **Update:** validasi OQL (gratis) dan ambil satu halaman (25 rekaman) lewat facade `validate_oql`/`execute_oql`, kunci API opsional dari Settings (hanya per panggilan), peringatan halaman parsial. Belum diverifikasi terhadap OpenAlex nyata.
| W-04 | Windows | Map Builder & Thesaurus | Mode, unit analisis, counting, NLP EN/ID, thesaurus editor, ambang, bipartit | `build_network`, `term_network`, `relevant_terms`, `NetworkBuildConfig` | Tersedia penuh | Kosong: "bangun peta dulu" / Memuat: job / Error: <10 node diperingatkan | M2 | **Update (W-04):** layar Map Builder (`Screen::Builder`): mode Bibliometrik/SNA, unit (kata kunci semua/penulis/indeks, istilah NLP, kopling bibliografi, sitasi, ko-sitasi referensi, ko-penulisan), counting Full/Fractional, ambang kemunculan, NLP (stopword EN/ID, n-gram 1–3), editor thesaurus TSV dengan validasi, peringatan peta < 10 node, dan petunjuk "perlu dibangun ulang". Bangun lewat `term_network`/`build_network` lalu `analyze_graph` (`bridge::build_map`, pengaturan murni di `state/builder.rs`). **Belum:** bipartit (netgen ada, facade belum mengekspos; handoff `ui-to-core` #30) dan diverifikasi di perangkat/desktop. |
| W-05 | Windows | Canvas (Network/Overlay/Density) | Pan/zoom, hover, pilih, ego 1–3 hop, shortest path, search highlight | `analyze_graph` (`AnalysisBundle`), `viewport_nodes`, `IndexedGraph::{dijkstra,bfs_distances}` via bridge | Tersedia (path/ego via `bibsna-algo` di bridge; facade belum mengekspos → handoff diminta) | Kosong: "belum ada peta" / Memuat: job layout / Error: tidak terhubung → pesan jelas | M2 — sebagian: ego network 1–3 lompatan dan jalur terpendek (node awal → node terpilih) lewat facade `ego_network`/`shortest_path`, sorotan dengan node lain dipudarkan. Pan/zoom, hover, dan pencarian belum. Perhitungan berjalan di thread UI (belum job latar) |
| W-06 | Windows | Inspector | Layout (VOS/FA2/FR, seed), Leiden, appearance, anonymize, detail node/edge | `AnalyzeOptions`, `AnalysisBundle` (metrics/communities/layout/centralities) | Tersedia penuh | Kosong: kontrol global / Memuat: — / Error: metrik "—" + tombol hitung | M2 — sebagian: layout VOS/ForceAtlas2/Fruchterman–Reingold, seed, resolusi Louvain, betweenness eksak, analisis ulang, detail node terpilih. **Leiden, appearance, dan anonymize belum** (Leiden tidak ada di facade) | **Update:** opsi komunitas Leiden (pengganti Louvain) lewat facade `leiden`.
| W-07 | Windows | Stats (Bibliometrix & CiteSpace) | KPI, annual growth, top tables, h/g/m, Bradford, Lotka, Callon, Burst, time-slice | `corpus_statistics` (facade) + `bibsna-stats::{callon_themes, detect_bursts, trend_topics}` via bridge | Tersedia (Callon/Burst di luar facade → handoff diminta) | Kosong: "impor data dulu" / Memuat: job / Error: korpus kecil → fit `None` ditampilkan jujur | M2 — sebagian: KPI (h/g/m, sitasi), Bradford, Lotka, tema Callon (jaringan kata kunci + komunitas Louvain, `callon_themes`), dan Burst kata kunci (`detect_bursts`, s=2, γ=1) tampil lewat bridge. Trend topics belum. Belum diverifikasi di perangkat/CI Windows |
| W-08 | Windows | Data Table | Sort/filter/search FTS5, klik → fokus canvas | `PaperRecord[]`, `Graph` nodes/edges | Tersedia (FTS5 engine-side; UI menampilkan hasil) | Kosong: tabel kosong / Memuat: — / Error: — | M2 — **implemented** (filter & urut per kolom, tabel virtual, `egui_extras`; FTS5 belum: filter di sisi UI) |
| W-09 | Windows | Export Dialog | SVG/PDF/PNG 150–600 DPI, VOS JSON/.map/.net/GEXF/GraphML/GML/Pajek/CSV, anonymize | `export_graph`, `render_map` (facade) + `bibsna-render::{SvgOptions,PdfOptions,PngOptions}` via bridge untuk DPI kustom | Tersedia (opsi DPI kustom di luar facade → handoff diminta) | Kosong: — / Memuat: progress / Error: disk penuh → file lama utuh | M2 — sebagian: peta SVG/PDF/PNG 150/300/600 DPI (tulis atomik, job latar) dan graf GEXF/GraphML/GML/Pajek/Edge CSV/VOS JSON lewat facade `export_graph`. **Update (W-09):** anonimisasi untuk berbagi lewat facade `anonymized_papers_for_sharing` (penulis dipseudonimkan, pengenal langsung dihapus, pemetaan rahasia tidak diekspor); peta dan graf diekspor dari makalah yang dianonimkan dengan pengaturan Builder aktif. **Belum:** `.map` VOS (tidak ada penulis format di core; handoff `ui-to-core` #30) |
| W-10 | Windows | Settings | Tema, bahasa EN/ID, thread pool, API key, portable badge, About & Licenses | `EngineConfig`-setara (thread), `self_check` | Tersedia (`self_check`, `estimate_memory`) | Kosong: — / Memuat: — / Error: self-check gagal → daftar check | M2 — sebagian: bahasa, tema, self-check, folder data, kunci API (memori sesi saja), About & lisensi, diagnostik frame (interval frame terakhir di status bar, opsional di Settings). Thread pool belum: FFI menyimpan `rayon_threads` tetapi tidak menerapkannya (handoff `ui-to-core`, issue #30) |

## Layar Android (`app-android/`)

| ID | Platform | Nama | Aksi utama | Data yang dibutuhkan | Status kontrak | Kosong / Memuat / Error | Milestone |
|---|---|---|---|---|---|---|---|
| A-01 | Android | Projects | Buka proyek offline, import via SAF (`.json/.map/.net/.ris/.bib/.csv/.gexf`) | `import_graph_json`, `import_papers_summary_json` (FFI) | Tersedia | Kosong: ajakan buka file / Memuat: — / Error: format tak dikenal → pilih manual | M3 — sebagian: impor berkas (SAF, UTF-8 ketat, format manual, Batal via `FfiCancellationToken`, ringkasan `ImportReport`). **Update (A-01):** tab Projects menyimpan makalah impor sebagai `files/projects/<nama>.json` (`{name, papers}`, nama aman dan akhiran `(n)` seperti Windows), buka (Stats dihitung ulang), duplikat (`<nama> copy`), hapus dengan konfirmasi dua langkah, berkas hilang → "Tidak ditemukan", dan mulai cepat OQL membuka sub-tab OpenAlex. Belum: pemetaan kolom kustom (API FFI belum ada: handoff `ui-to-core`), dan belum diverifikasi di perangkat.
| A-02 | Android | OpenAlex | OQL + Validate + Fetch, bangun peta ringkas (cap ≤1000 node) | FFI belum mengekspos OpenAlex → **handoff `ui-to-core`**; M3 memakai `search` via FFI yang tersedia atau menampilkan status jujur | **Belum tersedia di FFI** (handoff terbuka) | Kosong: editor / Memuat: progress / Error: offline → dinonaktifkan + penjelasan | M3 — sebagian: Validasi dan ambil satu halaman (25 rekaman) lewat FFI `validate_oql_json`/`execute_oql_json`, kunci API memori-only (ADR-0104), izin INTERNET. Tab Impor memakai pilihan Berkas/OpenAlex. Bangun peta ringkas dan impor ke Statistik belum |
| A-03 | Android | Explore + Viewer Fullscreen | Pinch/pan/rotate, tap node → Bottom Sheet, ego/path, mode Network/Overlay/Density | `analyze_graph_json`, `viewport_nodes_json` (FFI) | Tersedia | Kosong: "buka proyek" / Memuat: job / Error: graf kosong | M3 — sebagian: graf kata kunci dari makalah impor lewat `build_network_json_sync` lalu tata letak VOS lewat `analyze_graph_json` (seed tetap 42), digambar di Canvas dengan pinch-zoom dan geser, warna klaster Okabe-Ito. Ekspor PNG 150/300/600 DPI lewat `render_map_png_dpi` (SAF, #12) juga sudah ada, belum diverifikasi di perangkat. Tap node → bottom sheet, ego/path, dan mode Overlay/Density belum |
| A-04 | Android | Stats | KPI, annual growth, top, Callon, cluster list, burst | `corpus_statistics_json` (FFI) | Tersedia (Callon/Burst tersedia di FFI sejak kontrak 1.4.0) | Kosong: ringkasan kosong / Memuat: — / Error: — | M3 — sebagian: KPI (dokumen, penulis, sumber, tahun, sitasi, h/g/m), zona Bradford, eksponen Lotka dari makalah impor (`corpus_statistics_json`, tahun 2026). Tema Callon dari jaringan kata kunci (`callon_themes_json`) dan Burst kata kunci (`detect_bursts_json`, s=2, γ=1) sudah dipasang, belum diverifikasi di perangkat |
| A-05 | Android | Settings | Tema, EN/ID, thread, API key, anonymize, share/export, About (16 KB Ready) | `self_check_json`, `export_graph_text` (FFI) | Tersedia | Kosong: — / Memuat: — / Error: — | M3 — sebagian: versi engine, hasil self-check, Tentang tampil; tema/bahasa/thread/API key/anonymize/export belum | **Update:** tema (sistem/terang/gelap), bahasa (sistem/EN/ID, konteks lokal), kunci API OpenAlex (memori sesi, sama dengan tab Impor), ekspor jaringan kata kunci (GEXF/GraphML/VOS JSON lewat SAF). **Thread engine: tidak ditampilkan.** FFI menyimpan `rayon_threads` tetapi tidak menerapkannya, jadi kontrol akan menipu pengguna; dikembalikan setelah CORE menerapkannya (handoff `ui-to-core`). **Belum:** anonimisasi (belum diekspos FFI; handoff `ui-to-core`), dan belum diverifikasi di perangkat.

## Handoff terbuka (AGENT-UI → AGENT-CORE)

1. `handoff:ui-to-core` — Eksposur facade: OpenAlex fetch/validate,
   shortest path + ego, Callon/Burst/trends, opsi render DPI kustom.
   UI memakai crate engine langsung via `bridge.rs` sebagai jembatan
   sementara; tidak ada algoritma yang ditulis ulang di UI.
2. `handoff:ui-to-core` — FFI Android: OpenAlex + Callon/Burst +
   `read_file_fd` (kepemilikan FD SAF) pada kontrak berikutnya.

Status jujur: layar W-01…W-10 dan A-01…A-05 **implemented** pada
branch ini; **tested/verified** hanya sejauh CI hijau (Run ID di PR);
uji fisik (Lampiran F master) **belum** dikerjakan (user).
