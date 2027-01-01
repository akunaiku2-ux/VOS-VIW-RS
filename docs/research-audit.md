# AGENT-RESEARCH — Audit M0 (Agent Skills, standar metodologis, status 36 modul)

Dokumen ini adalah keluaran M0 (`research-contract-v0.1.0`) dan diperbarui pada M1. Setiap klaim status
dibedakan secara jujur: **scaffold** (kompilabel, belum berfungsi),
**implemented**, **tested**, **verified** (bukti CI), atau **not-started**.

## 1. Agent Skills yang ditelaah

| Sumber | Yang diadopsi (metodologi, bukan kode) | Dampak pada proyek |
| --- | --- | --- |
| `obra/superpowers` | Alur desain → rencana → implementasi; TDD merah-hijau; YAGNI; DRY; debugging sistematis | Setiap modul dimulai dari test matematis (lihat `docs/research-algorithms.md` §4). |
| `addyosmani/agent-skills` | Gerbang kualitas (quality gates), review lima sumbu (*five-axis review*), verifikasi sebelum merge | CI wajib hijau sebelum tag; review PR mengikuti checklist `AGENTS-RESEARCH.md`. |

Kedua repositori dibaca sebagai sumber metodologi. Tidak ada kode dari keduanya yang disalin.

## 2. Standar metodologis ilmiah yang dijadikan acuan

| Area | Standar | Dipakai di |
| --- | --- | --- |
| SLR | PRISMA 2020 (Page et al., *BMJ* 2021) — kotak & panah resmi | `T2-06` |
| Risk of bias | RoB 2 (Sterne et al., 2019), ROBINS-I, CASP, JBI | `T2-09` |
| Meta-analisis | Borenstein et al., Hedges' *g*, DerSimonian & Laird (1986), REML (Viechtbauer), Egger et al. (1997), Begg & Mazumdar (1994) | `T3-09`, `T3-10` |
| Bibliometrik | Egghe *g*-index, Zhang *e*-index, Harzing *hI,norm*/*hI,annual*/*AWCR*, Cobo et al. (2011) Inclusion Index, Marx et al. (2014) RPYS, Chen & Leydesdorff (2014) Dual-Map, Garfield Historiograph | `T1-07`, `T3-04..T3-07` |
| OpenAlex | API & OQL Des 2026; `api_key` opsional; batas 10 req/s tanpa key, 30 req/s dengan key | `T3-14`, `T1-08` |
| Peta dunia | Natural Earth 110m (Public Domain / CC0) | `T3-02` (ADR-0204) |

## 3. Keputusan M0 yang dicatat

- Workspace mandiri `research/` (ADR-0200) dengan DTO netral dan tanpa `workspace = true`.
- Toolchain: `research/rust-toolchain.toml` disalin byte-for-byte dari
  `rust/rust-toolchain.toml` (channel `1.100.1`, komponen `rustfmt`, `clippy`).
- Dependensi inti dikunci ke versi yang sudah lulus CI di core: `rusqlite 0.43.0`,
  `uniffi 0.32.2`, `serde 1.0`, `serde_json 1.0`, `thiserror 2`.
- Penyesuaian terhadap master prompt (dicatat, bukan diam-diam):
  1. `dtolnay/rust-toolchain@master` mewajibkan input `toolchain`; ditambahkan `"1.100.1"`
     pada `ci-research.yml` dan `ci-research-ffi.yml` (isi lain verbatim).
  2. Lockfile `research/Cargo.lock` dibootstrap oleh workflow sementara
     `ci-research-bootstrap.yml` dengan identitas `github-actions[bot]`. Workflow ini
     **dihapus sebelum merge** sesuai master prompt §13.1.
  3. Pada `ci-research-ffi.yml`, langkah `android-actions/setup-android@v3` + `sdkmanager`
     digantikan `nttld/setup-ndk@v1` dengan `ndk-version: r27c` (= `ndk;27.2.12479018`),
     pola yang sama dengan `ci-ffi-check` milik core yang sudah hijau. Alasan: langkah
     setup-android gagal pada runner (log unduhan tidak tersedia dari sandbox).
  4. Branch kerja memakai branch sesi Arena `arena/7f33a1df-vos-viw-rs`, bukan
     `research/init-prompt`, karena aturan sesi tidak mengizinkan branch lain.

## 4. Status 36 modul (per M1)

Legenda: **algoritma** = rumus inti deterministik + uji nilai acuan (CI hijau);
**belum** = tidak ada di M1 dan tidak diklaim.

| ID | Modul | Crate | Status M1 |
| --- | --- | --- | --- |
| T1-01 | Seed-paper similarity | `res-discovery` | algoritma: BC/CC Salton, kombinasi α, ranking top-N (10..=150); layout force deterministik (`layout::force_layout`, seed eksplisit, 200 iterasi); palet Viridis; SVG (`svg::similarity_svg`: ukuran node = sitasi, warna = tahun, cincin oranye = seed). **belum (di luar crate)**: pengambilan kandidat OpenAlex (dilakukan caller, RES-HC-11). Uji: layout deterministik/terbatas, SVG. |
| T1-02 | Prior & derivative works | `res-discovery` | algoritma prior works (frekuensi referensi dalam seed, urut lokal → global); derivative works (`derivative::derivative_works`: overlap ≥ min, urut overlap→sitasi→tahun→id); filter `cites:` dibatch 50 (`cites_filters`, validasi ID `W…`); flag `in_local_corpus`, `oa_url`, `is_retracted`, `seed_overlap_count` ada di `CitingCandidate`. **belum (di luar crate)**: panggilan HTTP OpenAlex (caller). |
| T1-03 | Citation timeline | `res-discovery` | algoritma: normalisasi `log10(c+1)`, jitter deterministik; SVG (`svg::citation_timeline_svg`) dengan kurva Quadratic/Bezier dari karya lama ke baru, overlay kelompok warna. **belum (di luar crate)**: konversi PDF/PNG 300–600 DPI (caller). |
| T1-04 | Bridge & shortest path | `res-discovery` | algoritma: rata-rata geometrik (`bridge_score`), BFS jalur terpendek hingga k=5 (`shortest_paths`, tak berbobot, terarah/tak terarah via `symmetric_closure`), Dijkstra berbobot invers-kemiripan (`shortest::weighted_shortest_path`, bobot wajib > 0). Jalur alternatif = k terpendek tak berbobot (opsional di §7.4). |
| T1-05 | Citation DAG & core | `res-discovery` | algoritma: DAG (self-loop + anomali kronologi + pemutusan siklus, `cycle_broken_count`), k-core peeling, expand_neighbors; state drill-down/collapse (`tree::DrillState`, `visible_nodes`); SVG vertikal kronologis (`tree::vertical_svg`, batas 500 node dan rentang 300 tahun). Uji: tangan pada DAG A→B→C, A→D. |
| T1-06 | Topic bubble map | `res-discovery` | algoritma: tokenisasi, TF-IDF L2, cosine, radius gelembung; klasterisasi k-means cosine deterministik (`bubble::kmeans_cosine`, seed eksplisit, farthest-first init, ≤50 putaran); kata kunci teratas per klaster (`cluster_keywords`); circle packing deterministik tanpa tumpang tindih (`bubble::circle_pack`). **belum (di luar crate)**: pengambilan OpenAlex dengan rate limiter (caller); render SVG interaktif gelembung belum ada. |
| T1-07 | Impact profiler | `res-discovery` | **algoritma lengkap**: h, g, m, e, hI,norm, hI,annual, AWCR, AW, dan statistik dasar; diuji dengan nilai hitung manual. |
| T1-08 | Update tracker | `res-discovery`, `res-db` | diff lokal item baru (`new_watch_items`); persistensi `watched_seeds`/`watched_alerts` di `res-db::watch` (idempotent add, transaksi `record_check`, `record_error`, `unread_alerts`, UNIQUE per watch); event `ResearchEvent::NewAlertsDetected` via `watch_event`. **belum (di luar crate)**: panggilan OpenAlex untuk `check_watch_updates` (caller, RES-HC-11) dan penjadwal lokal. |
| T2-01..T2-10 | SLR / PRISMA / active learning | `res-slr` | **terimplementasi** (lihat §5). |
| T3-09, T3-10, T3-17 | Meta-analysis & statistik | `res-meta` | **terimplementasi dengan tes**: efek (MD, SMD, log OR/RR, Fisher z), fixed, Mantel-Haenszel, heterogenitas, DL, REML, prediction interval, forest/funnel (data + SVG), Egger, Begg, subgroup, leave-one-out, statistik deskriptif, Pearson/Spearman, chi-square, regresi. |
| T3-01..T3-08, T3-13, T3-15 | Visualisasi lanjut | `res-viz-adv` | **sebagian**: T3-01, T3-02 (poligon Natural Earth 110m tertanam, SCP/MCP), T3-03 (CA, Ward, PCA, MDS klasik dengan stress-1, MCA), T3-04, T3-05, T3-06, T3-07, T3-08, T3-13, T3-15 terimplementasi. Setiap SVG `res-viz-adv` memiliki legenda (helper `legend` di `lib.rs`); skala warna peta dunia memakai fungsi `shade` yang sama dengan legendanya. Batas metode: semua layout di `res-viz-adv` deterministik (tidak ada langkah acak, sehingga tidak ada seed yang perlu diteruskan); posisi legenda belum diverifikasi secara visual karena tidak ada kompilasi/render lokal. Aset `research/assets/world_110m_cc0.json` diambil dari paket npm `world-atlas@2.0.2` (Natural Earth 4.1.0, data domain publik; paket pembungkus ISC). Setiap geometri membawa `iso_a2` dan `iso_a3` (ADR-0204, dari `i18n-iso-countries@7.14.0`, MIT); pengecualian N. Cyprus, Somaliland, Kosovo bernilai `null` dan diuji. |
| T3-11 | Topic model NMF, LDA (Gibbs), UMass | `res-corpus` | **algoritma terimplementasi**: NMF multiplicative update (objektif tidak naik), LDA Gibbs `alpha=50/K`, `beta=0.01`, seed eksplisit, koherensi UMass, proporsi per tahun. **belum**: SVG area bertumpuk. |
| T3-12 | Coding kualitatif & memo | `res-corpus` | **terimplementasi**: rentang span dalam skalar Unicode (bukan byte), tabel frekuensi Kode × kolom, ko-okurensi, ekspor Markdown/CSV/JSON dengan escape formula. |
| T3-16 | Disambiguasi penulis | `res-corpus` | **terimplementasi**: blocking (nama belakang, inisial), ORCID 1.0 (konflik ORCID tidak pernah kandidat), Jaccard & Jaro–Winkler; penggabungan hanya setelah `approve`. |
| T3-14, T3-18 | Enrichment OA/retraksi, laporan | `res-corpus` | **sebagian**: T3-18 (laporan Markdown/HTML deterministik) terimplementasi. T3-14: perencanaan batch, URL OpenAlex, back-off 429, peringatan retraksi, dan parser respons (`enrich::parse_openalex_works`) terimplementasi; pengambilan HTTP terimplementasi (`enrich::fetch_openalex_works` melalui `fetch::TlsTransport`, ADR-0206). |

Infrastruktur M1 yang diuji:
- `res-db`: skema **V001 verbatim** dari master prompt §6 (19 tabel termasuk
  `schema_migrations` dan `res_cache_kv`; prompt menulis "16 tabel", dicatat sebagai
  perbedaan wording), migrasi idempoten dengan checksum SHA-256, pragma
  `foreign_keys`/`busy_timeout`/`secure_delete`/`synchronous`, WAL untuk file DB,
  uji CASCADE dan CHECK.
- `res-model`, `res-svg`, `res-core`, `res-ffi`: sama seperti M0.

Bukti CI untuk M1: lihat PR #6 dan komentar Status Board. Modul yang berstatus
"belum" **tidak** dinyatakan selesai.

Catatan uji dengan nilai hitung tangan (M1, dapat diperiksa di kode):
- T1-01: `salton_matches_manual_value` (kosinus Salton dihitung manual).
- T1-02: `prior_works_counts_seed_references` (frekuensi referensi seed).
- T1-04: `bridge_is_geometric_mean`, `shortest_paths_finds_all_shortest_routes`; Dijkstra berbobot: `picks_the_cheaper_route_not_the_shorter_one`, `unreachable_target_returns_none_and_same_node_is_zero`, `rejects_invalid_or_missing_weights` (bobot wajib hingga dan > 0).
- T1-05: `citation_dag_removes_self_loops_and_cycles`, `citation_dag_drops_chronology_anomalies` (DAG A→B→C, A→D, dihitung tangan).
- T1-07: `h_and_g_match_manual_computation`, `impact_rejects_bad_input`.

## 5. Status M2 (Tier 2, `res-slr`)

Status ditulis sebelum CI M2 hijau; bukti CI diisi setelah run GitHub Actions selesai.

| Modul | Status | Catatan |
|---|---|---|
| T2-01 | diimplementasikan | State machine keputusan + audit transaksional (`set_screening_decision`), validasi alasan eksklusi. |
| T2-02 | diimplementasikan | Highlight literal (word-boundary, case-insensitive) dan regex `regex` (linear-time), offset karakter Unicode. |
| T2-03 | diimplementasikan | TF-IDF sublinear L2, Multinomial NB (Laplace α=1), regresi logistik balanced SGD, seed eksplisit, cancellation, progress, kurva recall dan stopping rule. |
| T2-04 | diimplementasikan | Cohen's kappa (kasus P_e=1 tanpa NaN), Landis & Koch, confusion matrix, konflik Hard/Soft, gerbang blind reveal, antrean blind per reviewer. |
| T2-05 | diimplementasikan | Tahap full-text: hanya untuk paper `include` di title/abstract, `not_retrieved` dan alasan khusus tahap. |
| T2-06 | diimplementasikan | PRISMA 2020: invarian RES-HC-09 (ditegakkan saat `compute` dan diulang saat ekspor), mode `draft_incomplete`, layout SVG 1200×980, PDF vektor (`svg2pdf` 0.13), PNG (`resvg` 0.51, 72–600 DPI, metadata `pHYs`, latar putih, batas 64 M piksel). Ekspor menerima `CancellationToken` dan progres 0..=1. Font dimuat dari sistem; bila tidak ada font, teks tidak tampil. |
| T2-07 | diimplementasikan | Lexer + parser recursive-descent (batas kedalaman 32), AST, terjemahan Scopus, WoS, PubMed, Dimensions, OpenAlex, peringatan portabilitas. Terjemahan bersifat sintaksis dan harus diuji di tiap database. |
| T2-08 | diimplementasikan | Validasi tipe (number, date, single/multi select, bool), CSV dengan escape formula injection, JSON. |
| T2-09 | diimplementasikan | Template RoB 2 (5 domain), ROBINS-I (7 domain), CASP (10 item) dan JBI (cross-sectional 8 / cohort 11 / qualitative 10). Traffic-light SVG dan ringkasan bar SVG. Aturan overall sederhana hanya untuk RoB; untuk CASP/JBI, overall ditetapkan reviewer. Teks resmi CASP (10 pertanyaan) dan JBI (cross-sectional 8 / cohort 11 / qualitative 10) tertanam sejak Bagian 9 PR #89 dengan skala jawaban per instrumen; label item memakai teks pertanyaan resmi, bukan posisional. |
| T2-10 | diimplementasikan | Paket ZIP (`zip` 9, entri stored): manifest SHA-256, impor dengan anti-`../`, batas jumlah entri (64) dan ukuran (64 MiB), verifikasi checksum. Daftar 9 file wajib didefinisikan; isi file dirakit dari DB proyek oleh `ResearchEngine::build_project_package` (PR #89 Bagian 9) termasuk ringkasan PRISMA terderivasi dan matriks ekstraksi CSV. Varian `build_package_observed` menerima token dan progres (RES-HC-10); `build_package` tetap sebagai pembungkus tanpa token. |

Deviasi tercatat:
- `NEAR/n` dan `W/n` di T2-07 didekati dengan `AND` dan diberi peringatan, karena tidak semua database mendukung operator jarak.
- Escape formula CSV menambahkan `'` di depan nilai negatif (trade-off yang disengaja, didokumentasikan di kode).
- Pada T2-07, AST menyimpan `Term` (Phrase/Word/Wildcard) di dalam `Expr::Term` dan `Expr::FieldClause` (`field`, `term`), sesuai nama node spesifikasi §8.6.

Catatan: setelah `d52aaad`, bot `github-actions[bot]` menerapkan rustfmt dan mengunci `Cargo.lock` (`dc1617f`). Commit ini memicu ulang CI pada HEAD.

Catatan M2 terbaru: `zip` dinaikkan ke 9 karena advisory RUSTSEC-2026-0545..0548, 0367..0369, dan 0429 berlaku untuk seri 2.x (diperbaiki di >= 9.0.0). Status M2: T2-01..T2-10 terimplementasi. Tersisa untuk verifikasi reviewer: aturan overall RoB dan teks resmi CASP/JBI.

Catatan M3 (`res-corpus`): T3-11 memakai `SeededRng` (RES-HC-08); tidak ada dependensi baru, sehingga `Cargo.lock` tidak berubah. T3-14 (pengambilan HTTP) kemudian diimplementasikan lewat transport TLS `fetch::TlsTransport` (ADR-0206).

Catatan handoff core (Issue #9): `core_adapter` sekarang menyelesaikan referensi mentah **hanya** melalui DOI yang cocok dengan tepat satu paper dalam batch impor. Referensi lain (tanpa DOI, DOI tidak ditemukan, DOI ambigu) dihitung di `unresolved_references` dan tidak pernah menjadi ID lokal.


## 6. Status M4 (Corpus, Core, FFI)

Bukti: CI hijau pada head `979e312` (`CI — Research Extensions Workspace` termasuk rustfmt, clippy `-D warnings`, dan seluruh tes; `CI — Research FFI Check`; `CI — Research audits` termasuk `cargo deny` dan perf budget; `ci-rust`; `ci-ffi-check`).

| Butir (§42.5) | Status | Catatan |
| --- | --- | --- |
| 1. Tokenizer dan TF-IDF bersama | **terimplementasi** | `res-corpus::topics::{tokenize, build_corpus, tfidf}` |
| 2. LDA | **terimplementasi** | Gibbs terkolaps; `lda_observed` menerima token dan progres per sweep; uji tangan dan determinisme seed |
| 3. NMF | **terimplementasi** | `nmf_observed` menerima token dan progres per iterasi; objektif tidak naik |
| 4. Qualitative coding | **terimplementasi** | `res-corpus::qualcoding` (tanpa facade: fungsi murni data) |
| 5. Memoing | **terimplementasi** | memo per kode dan per kutipan (`qualcoding`) |
| 6. OA / retraction / funder enrichment | **terimplementasi** | parsing, perencanaan batch, URL, back-off 429, peringatan retraksi, `openalex_request_plan`, dan `openalex_fetch` di facade. `openalex_batch_url` memvalidasi URL dengan `netguard::validate_url` (https, allowlist, tanpa userinfo, port default, tanpa IP literal). Modul `netguard` (IP publik IPv4/IPv6, DNS pin, batas redirect 3) dan pipeline `res-corpus::fetch` (urutan §22.3, transport diinjeksi lewat trait, pin ulang pada setiap redirect, batas ukuran) diuji offline. Transport TLS nyata `fetch::TlsTransport` (rustls + ring + webpki-roots, ADR-0206; hanya ke alamat ter-pin, SNI + verifikasi sertifikat untuk host asli, HTTP/1.1 minimal, batas header/body saat membaca, tanpa proxy env) dipasang pada `enrich::fetch_openalex_works` dan retry 429/5xx (`fetch_validated_retry`); hanya dipanggil eksplisit lewat `res-core::openalex_fetch`. Uji langsung terhadap OpenAlex dijalankan CI (`CI — Research OpenAlex live contract`). |
| 7. Author disambiguation | **terimplementasi** | `candidates`, `approve`, `clusters`; facade `author_merge_candidates` |
| 8. Affiliation normalization | **terimplementasi** | `res-corpus::affiliation::normalise_affiliation` (huruf kecil, tanda baca, sinonim Indonesia/Inggris, stopword); facade `normalise_affiliation`; uji tangan |
| 9. Report builder | **terimplementasi** | `report::{to_markdown, to_html}`; facade `report_html` |
| 10. ResearchEngine facade | **terimplementasi** | `res-core`: versi, SQLite, token root, job, topic model NMF/LDA, affiliation, disambiguasi, report, perencanaan OpenAlex, self-check; CA/PCA/MDS/MCA sebagai job dengan progres dan pembatalan (`correspondence`, `pca`, `mds`, `mca`) |
| 11. Job registry | **terimplementasi** | `res-core::jobs::JobRegistry`: token milik pemanggil (`start_with`), progres terakhir per job, throttle 150–250 ms |
| 12. Progress event | **terimplementasi** | `ResearchEngine::topic_model_*` meneruskan progres ke callback (throttle; nilai akhir `1.0` selalu dikirim); job dihapus dari registry setelah selesai atau dibatalkan |
| 13. Cancellation | **terimplementasi** | token pemanggil dicek di setiap iterasi (NMF, LDA), sweep Jacobi (CA, PCA, MDS, MCA), dan omit studi (leave-one-out); uji `cancelled_topic_model_leaves_no_job_behind`, `cancelled_correspondence_reports_cancelled`, `cancelled_leave_one_out_reports_cancelled` |
| 14. Self-check | **terimplementasi** | 12 item: `sqlite_version_gate`, `seeded_rng_reproducible`, `svg_smoke_render`, `resvg_png_render`, `hedges_g_reference`, `contract_version`, `cancellation_checkpoint`, `world_110m_load`, `prisma_balance`, `job_registry`, `corpus_cancel_propagates`, `affiliation_normalise`. Item `resvg_png_render` dan `hedges_g_reference` terverifikasi ada di kode (koreksi evaluasi ulang 2026-12-27, lihat `docs/research-master-prompt-evaluation.md`). |
| 15. UniFFI interface | **terimplementasi** | 6 ekspor bebas sinkron berbasis JSON (`res_core_version`, `res_contract_version`, `res_self_check_json`, `res_normalise_affiliation`, `res_topic_model_json`, `res_topic_model_with_progress`) **dan** objek stateful `ResearchEngineHandle` (kontrak v0.3.0, Bagian 11): konstruktor `new_in_memory`/`open`, metode `self_check_json`, `normalise_affiliation`, `topic_model_json`, `topic_model_with_progress`, `openalex_request_plan_json`, `meta_leave_one_out_json`, `cancel_running_work()`, dan `shutdown()` idempoten dengan listener berumur per panggilan (§12). Progres FFI kini tersedia untuk topic model pada ekspor bebas dan handle. |
| 16. Bindgen binary | **terverifikasi CI** | `res-uniffi-bindgen`; `ci-research-ffi` menghasilkan binding Kotlin |
| 17. Android artifact | **terverifikasi CI** | arm64 16 KB; `llvm-readelf` memeriksa segmen LOAD |
| 18. Windows check | **terverifikasi CI** | `cargo check -p res-core --locked` untuk `x86_64-pc-windows-msvc` |

Dampak lintas-crate: `res-core` kini bergantung pada `res-corpus` (`research/Cargo.lock` diperbarui). `res-viz-adv` dan `res-meta` menambah varian error `Model(ModelError)` agar pembatalan terlihat sebagai `Cancelled`.

Batas (dinyatakan, bukan diklaim selesai):
- Tidak ada kompilasi lokal; sandbox tidak memiliki `cargo`/`rustfmt`. Setiap perubahan Rust divalidasi CI.
- Progres CA, PCA, MDS, dan MCA dilaporkan per sweep Jacobi (maks. 100) dan sudah diekspos ke facade sebagai job (`ResearchEngine::correspondence/pca/mds/mca`); yang belum di facade adalah leave-one-out (tersedia di `res-meta::bias::leave_one_out_observed`). Koreksi evaluasi ulang 2026-12-27.
- Event progres belum sampai ke UI (kontrak v0.2.0).

## 7. Status M5 (Integrasi dan Audit)

Audit dilakukan pada head `979e312` dengan CI hijau sebagai bukti utama. Tanpa kompilasi lokal.

| Audit | Status | Bukti / batas |
| --- | --- | --- |
| Stub | **lulus** | pencarian `todo!`, `unimplemented!`, `unreachable!()` di `research/crates`: nihil |
| Lisensi | **lulus** | `NOTICE-RESEARCH.md` memuat Natural Earth (CC0), world-atlas (ISC), i18n-iso-countries (MIT); ADR-0204 dipenuhi; `cargo deny` memeriksa lisensi dependensi (CI) |
| Keamanan | **lulus untuk cakupan crate** | `cargo deny --locked check` (advisories, bans, licenses, sources) hijau di CI; advisory `zip` ditangani (`zip` 9); anti-zip-bomb di `res-slr::package` (64 entri, 64 MiB); CSV escape formula; panic guard di FFI. **Belum:** guard `xmlguard` (ukuran 16 MiB, UTF-8, tolak DOCTYPE/ENTITY, kedalaman 64) tersedia dan diuji, belum dipanggil karena belum ada importer XML; `netguard` terpasang pada pipeline `fetch` yang dipakai transport TLS nyata sejak ADR-0206 (koreksi evaluasi ulang 2026-12-27) |
| Migrasi database | **lulus (uji)** | `res-db`: migrasi idempoten, checksum SHA-256, pragma, CASCADE, CHECK; `res-db::watch` idempotensi |
| Resource limits | **lulus** | konstanta dipakai di kode: `MAX_TREE_NODES` 500, `MAX_YEAR_SPAN` 300, `CITES_BATCH` 50, `MAX_RESPONSE_BYTES` 16 MiB, `MAX_BATCH` 50, `MAX_ATTEMPTS` 5, ZIP 64 entri / 64 MiB, PNG 64 M piksel, JSON payload FFI 16 MiB |
| Reproducibility | **lulus** | RNG bersegel (`SeededRng`) di NMF, LDA, k-means, active learning; layout dan SVG deterministik; uji determinisme per seed |
| Provenance | **lulus** | aset peta dicatat di `NOTICE-RESEARCH.md` dan ADR-0204; data OpenAlex yang diuji langsung diambil oleh CI (`ci-research-openalex-fixture`), bukan sandbox |
| Performance | **lulus terhadap budget uji** | `res-discovery/tests/perf_budget.rs` (release, data sintetis: 2 000 paper k-means, 20 000 paper impact, grafik besar) dengan budget 30 detik; job `performance` hijau di CI. Budget ini batas kasar untuk mendeteksi regresi besar, bukan benchmark resmi. Angka waktu tidak tercatat di dokumen karena log CI tidak dapat diambil dari sandbox. |
| End-to-end | **lulus** | `research/crates/res-core/tests/e2e_pipeline.rs`: grafik sitasi → jalur terpendek → SVG vertikal, derivative works, klaster TF-IDF + circle packing, watch (alert, event, dedup). Tanpa pengambilan OpenAlex. |
| Dokumentasi | **lulus** | audit ini; ADR-0204; ADR-0205 (facade, job, FFI); kontrak `docs/contracts/research-*.md` diselaraskan dengan kode; catatan rilis |
| Handoff | **sebagian** | Issue #7 (UI→research) ditutup dengan bukti CI pada `472c7be`. Issue #9 (core→research): konsumsi `papers.json` kini nyata di sisi research. `ResearchEngine::import_core_papers` memanggil `res_model::core_adapter` dan menulis ke `res_papers` dalam satu transaksi. Uji: `core_papers_json_is_stored_with_adapter_rules`, `core_import_resolves_doi_references_into_stored_local_ids`, `core_import_is_atomic_on_duplicate_id`, `malformed_core_document_is_an_error`. Fixture uji awal dibuat tangan dari struct `PaperRecord` core; verifikasi terhadap keluaran exporter core aktual kini ada di `core_exporter_fixture_imports_and_resolves` memakai `tests/fixtures/core_exporter_papers.json` (salinan verbatim fixture `bibsna-core` dari PR #77 core). Core mengonfirmasi bagiannya di Issue #9 (PR #77 merged `8d230e9`, seluruh workflow hijau pada head tersebut); research menutup #9 dengan bukti itu setelah PR verifikasi ini merge dan CI hijau. |

Pemeriksaan 36 modul (§42.6): setiap modul di §4 dan §5 ditinjau. Modul "sebagian" atau "belum" dinyatakan secara eksplisit di tabel-tabel tersebut; tidak ada yang diklaim selesai tanpa bukti.

## 8. Gerbang Rilis M6 (§42.7 dan §44.3)

Tag `research-ready-v1.0.0` dibuat pada merge commit PR verifikasi ini setelah seluruh CI dan uji live TLS hijau. Status gerbang pada saat penulisan:

| Butir §44.3 | Status | Catatan |
| --- | --- | --- |
| 36 modul dinilai satu per satu | ✅ | §4, §5, dan §6 |
| Tidak ada stub | ✅ | audit M5 |
| Seluruh tes wajib lulus | ✅ | CI `Extensions` (317 fungsi `#[test]` di `research/crates`, termasuk 3 `#[ignore]` yang dijalankan terpisah) |
| Seluruh workflow wajib hijau | ✅ | head `979e312` |
| Audit lisensi selesai | ✅ | M5 |
| Audit keamanan selesai | ✅ untuk cakupan crate | M5; guard HTTP berlaku pada transport nyata sejak ADR-0206 (PR #84) |
| SQLite version terverifikasi | ✅ | `sqlite_version_gate` |
| Database migration teruji | ✅ | M5 |
| PRISMA invariants teruji | ✅ | `prisma_balance`, uji `res-slr` |
| Statistik meta-analisis teruji | ✅ | uji `res-meta` |
| Visualisasi diekspor dan diverifikasi | ✅ sebagian | SVG/PNG/PDF diekspor dan diuji; tampilan legenda belum diverifikasi secara visual |
| Determinisme teruji | ✅ | M5 |
| Cancellation teruji | ✅ | M4 butir 13 |
| Progress event teruji | ✅ | `topic_model_runs_as_job_with_progress_and_final_event`, uji `jobs` |
| FFI panic boundary teruji | ✅ | `guard` di setiap ekspor; uji panic `guard` ada (`guard_turns_a_panic_into_the_panic_code`, lolos di CI) |
| Android 16 KB alignment terbukti | ✅ | CI `ci-research-ffi` |
| Windows check terbukti | ✅ | CI `ci-research-ffi` |
| Kontrak integrasi disepakati | ✅ | Issue #7 (UI) ditutup dengan bukti CI pada `472c7be`; Issue #9 (core): konfirmasi core terverifikasi dari repo (PR #77 merged `8d230e9`, fixture exporter di `main` terverifikasi oleh tes sisi-core) dan adapter research terverifikasi terhadap fixture aktual yang sama (`core_exporter_fixture_imports_and_resolves`) |
| Dokumentasi final tersedia | ✅ | M5 |
| Release notes tersedia | ✅ | `docs/research-release-notes.md` |
| Laporan akhir jujur tersedia | ✅ | dokumen ini dan catatan rilis |
| Tidak ada merge branch sesi aktif oleh agen | ⚠️ | PR #29 digabung atas instruksi pengguna setelah CI hijau; rilis ini mengikuti pola yang sama setelah seluruh verifikasi hijau |

Keputusan: tag `research-ready-v1.0.0` dibuat pada merge commit PR ini. Butir "kontrak integrasi disepakati" kini dapat diverifikasi dari repo, bukan dari komentar semata: fixture core ada di `main` sejak PR #77 dan terverifikasi oleh tes sisi-core, dan adapter research terverifikasi terhadap fixture yang sama. Issue #9 ditutup dengan bukti tersebut dan Status Board #2 diperbarui dengan komentar yang sama.

## 9. Addendum v1.1 — Studio + Fitur Penguat (Bagian 14–24, PR #89)

Addendum `docs/prompts/ADDENDUM-V1.1-STUDIO-AND-EXTRAS.md` Bagian A selesai pada
milestone R2: crate `res-tabular` (T4-01/02), `res-studio` (T4-03..06), `res-qualviz`
(T4-07..10), `res-quality` (X-01..07, X-09, X-11, X-12), `res-export-xlsx` (X-10),
`res-cli` (X-08), migrasi `V002` (10 tabel; total 29), dan facade `ResearchEngine`
baru. Kontrak dibekukan pada tag `research-contract-v1.1.0` (`0487118`);
`research-ready-v1.1.0` menandai `7c91c10`. Dokumen kontrak:
`docs/contracts/research-v1.1-api-spec.md` dan `research-v1.1-uniffi-contract.md`
(subset mobile tanpa ekspor baru; reader `.dta` hanya di crate `res-tabular`, bukan FFI).

Deviasi tercatat terhadap addendum: ADR-0208 (renderer studio sendiri, bukan
`ggplot-rs`); p-value Shapiro–Francia Monte-Carlo presisi tinggi sejak Bagian 29
(5rb–200rb sims seeded; tabel Royston tetap tidak dipakai by design); `.dta`
format 118 dibaca native sejak Bagian 29 sedangkan `.sav` masih ditolak presisi
(feature `readstat` placeholder telah dihapus); sheet `Clusters`/`SNA_Metrics`
pada facade ekspor Excel header-only (keputusan desain facade `res-core`); nama
metode §10 dipetakan jujur ke permukaan aktual pada §10 kontrak API.

Bukti tes: matriks traceability `docs/research-traceability-matrix.md` kini
**77 ✅ · 0 🟡 · 0 ❌** (§36) dan **23 ✅ · 0 🟡 · 0 ❌** (pengujian wajib §14 v1.1),
total 553 `#[test]` workspace. Bagian 23–24 menutup seluruh micro-test parsial yang
tersisa, termasuk dua perbaikan perilaku kecil (skewness varians-nol menjadi `None`;
`pooled_from` menolak estimasi/CI non-finite). Bagian 25 menambahkan tes konten legenda
`res-studio` dan gerbang CI sinkronisasi klaim jumlah tes; Bagian 26 menambahkan
mutation-smoke boundary JSON FFI `res-ffi`; Bagian 27 menambahkan varian timeout
khusus `ModelError::Timeout` dan mencatat waiver pengguna untuk pengujian perangkat asli; Bagian 28 adalah
audit kode total branch (9 bug overflow/panic/validasi diperbaiki + 11 tes regresi
dalam dua putaran; rincian di `docs/research-master-prompt-audit-total.md` addendum Bagian 28). Tersisa di luar lingkup audit ini:
verifikasi visual legenda oleh manusia dan milestone U1 (AGENT-UI).
