# Core Audit — Bukti Milestone & Keputusan Verifikasi

Dokumen ini memisahkan status `implemented` / `tested` / `verified` /
`blocked` / `not-started` (master CORE-HC-11). "Verified" hanya bila ada run
CI hijau yang dapat ditautkan.

## Verifikasi prompt verbatim (Step 0)

- Sumber: `AGEN-1-CORE-EXPANDED.md` terlampir pengguna.
- Tujuan: `docs/prompts/PROMPT-AGENT-CORE.md` (master §2.1) dan salinan
  identik `PROMPT-AGENT-CORE.md` di root sesuai tautan pesan pengguna.
- Hasil: `wc -l` = 3968 baris; ukuran = 100922 byte; SHA-256 =
  `d3e1bc3981339aa6d9aa86d967b65f474434a046eb8573c27ca0b0d2ef973ac1`
  untuk sumber dan kedua salinan; `cmp` byte-for-byte bersih.

## Verifikasi versi (Fase 0, 2026-12-24)

| Item | Klaim spesifikasi awal | Hasil verifikasi sumber resmi | Keputusan |
|---|---|---|---|
| Rust toolchain `1.100.1+` | dipatok | **Tersedia**: stable 1.100.1 rilis 27 Nov 2026 (version.rs / Rust blog); 1.101.0 stable 24 Des 2026 | Dipakai `1.100.1` di `rust/rust-toolchain.toml` |
| `rusqlite >= 0.43.0`, SQLite ≥ 3.54.1 | wajib | rusqlite 0.43.0 ada (15 Nov 2026, MSRV 1.89); RUSTSEC-2026-0459 patched di libsqlite3-sys ≥0.39.0/SQLite 3.54.0, 3.54.1 di 0.39.1 | `rusqlite 0.43.0` bundled; test menegaskan runtime ≥ 3.54.1 |
| `uniffi 0.32.2` | target | Ada di crates.io (23 Sep 2026), MPL-2.0; `setup_scaffolding!` + `uniffi_bindgen_main` (feature `cli`) sesuai dokumentasi resmi | Dipakai 0.32.2 |
| `biblib 0.10.0` | parser | Dievaluasi: API tidak diverifikasi memadai untuk variasi ekspor nyata (CSV alias, MEDLINE, EndNote) pada audit ini | **Tidak dipakai**; parser ditulis sendiri dengan diagnostics lebih kaya (ADR-0002). Deviasi dinyatakan, bukan diam-diam. |
| `leiden-rs 0.8.1` | clustering | Dievaluasi: API & jaminan konektivitas tidak terverifikasi pada audit | **Tidak dipakai**; Louvain + Leiden-sederhana clean-room (ADR-0004), definisi deviasi di algorithms.md |
| `petgraph 0.8.3` | graf | Tidak dibutuhkan; representasi sendiri (adjacency + CSR lokal) memberi kontrol determinisme/policy yang dibutuhkan | Tidak dipakai (ADR-0007) |
| `resvg 0.51.0`, `svg2pdf 0.13.0` | rendering | Risiko versi `usvg` yang diperingatkan master §17.6; PDF/PNG mandiri memenuhi signature/dimensi teruji dengan dependensi nol | **Tidak dipakai** (ADR-0003) dengan keterbatasan dinyatakan |
| OpenAlex kuota/key | angka awal | Diverifikasi docs resmi Des 2026: key gratis via query `api_key` **atau** header `Authorization: Bearer`; cursor paging: halaman pertama tanpa key, halaman berikut wajib key; per_page maks 100 | Header Bearer; tanpa key tetap berfungsi halaman pertama; tidak muncul angka kuota harga di UI/dokumen sebagai klaim |
| OpenAlex OQL | endpoint | Diverifikasi: validasi `GET /query/oql/{q}` gratis; eksekusi `POST /` body `{"oql": "..."}`; batas waktu server ~5 dtk, jawaban parsial dikembalikan | Diimplementasikan sesuai itu; `meta.timed_out` → partial |

## Audit referensi

- `CWTSLeiden/networkanalysis` (MIT): konsep energi VOS, attachment/
  repulsion, random starts, parameter step — dibaca sebagai referensi konsep;
  implementasi VOS kami adalah gradien clean-room dengan kendala skala
  (algorithms.md §4). Tidak ada kode yang disalin.
- `neesjanvaneck/VOSviewer-Online`: skema JSON `network.items/links`,
  `config`, `info`, field item (id, label, x, y, cluster, weights, scores,
  description, url) dipakai untuk kompatibilitas format (§10.7/format.md).
- Skills agen (`obra/superpowers`, `addyosmani/agent-skills`): prinsip
  TDD/debugging sistematis/release discipline disarikan ke `AGENTS-CORE.md`
  tanpa menyalin instruksi yang bertentangan dengan hard constraints.
- Repositori referensi tidak dikloning ke dalam repo ini (audit berbasis
  dokumentasi/struktur publik yang terverifikasi; folder `refs/` di-gitignore).

## Status milestone

| Milestone | implemented | tested | verified (CI) |
|---|---|---|---|
| M0 foundation + kontrak v0.1.0 | ya | CI scaffold | ya — `ci-rust` + `ci-ffi-check` hijau; tag `core-contract-v0.1.0` |
| M1 model/db/ingestion | ya, termasuk `bibsna-db` (schema v1, migrasi `user_version`, FTS5+trigger, `integrity_check`, audit dedup) | ya — parser fixtures, dedup, migrasi+FTS5+integrity test DB | ya — run CI hijau (tautan run terbaru di Status Board/PR) |
| M2 NLP/netgen/algo | ya | ya — fixture Zachary Karate Club terverifikasi (34 node/78 edge, Q dalam [0.35, 0.50]) + K5/C5/star/path analitik, determinisme | ya |
| M3 stats/render/core/ffi | ya, termasuk `estimate_memory` checked-arithmetic dan pemeriksaan FTS5 di `self_check()` | ya — round-trip exporter, signature render, anonymizer | ya — Android arm64-v8a+16KB (ELF) dan Windows check ikut hijau di `ci-ffi-check` |
| M4 handoff UI | Core-side cancellation/progress, viewport, PNG DPI byte payload, graph/NLP/OpenAlex facade dan FFI telah diimplementasikan melalui PR #3/#13/#18; kontrak aditif saat ini `1.11.0`, termasuk konfigurasi Rayon instance-local melalui ADR-0025, review dedup per pasangan melalui ADR-0028, dan kandidat audit dedup FFI melalui ADR-0029. Konsumsi UI sebagian telah dilaporkan AGENT-UI; acceptance perangkat/emulator dan layar tersisa tetap terbuka di issue #4/#12/#14 | test token/cancellation/viewport/DPI/network/OpenAlex + CI Rust/FFI/Windows/Android pada head final masing-masing PR | core-side implemented dan CI-verified; konsumsi UI sebagian, verifikasi device/emulator dan layar tersisa belum selesai |
| M5 hardening | `cargo deny` (skema ≥0.19, allowlist permissive) + `cargo audit` + stub/secret scan di CI; hardening XML/SSRF/CSV-injection di kode+test; fuzz-lite deterministik; harness cargo-fuzz/libFuzzer coverage-guided di `rust/fuzz` dengan job dispatch opt-in; benchmark opt-in ring 50k + baseline relatif + matrix enam dataset + viewport node-filter dan visible-edge/LOD 50k/200k + matrix cancellation Louvain + layout VOS/ForceAtlas2 exact/Barnes–Hut/Fruchterman–Reingold + ForceAtlas2 Barnes–Hut scale + paper-import cancellation matrix (tujuh format sintetis) + seven-format import throughput matrix + deduplication matrix + PNG DPI 300/600 matrix + import RIS 20k matrix + process resource usage matrix + operation-isolated resource matrix + analysis cancellation matrix (betweenness/Leiden) + FFI transfer large-payload matrix (opt-in) + cancellation matrix KDE heatmap (dispatch `52239169873`, 18/6) + document export cancellation matrix (SVG/PDF/PNG) (dispatch `52242508545`, 27/9) | fuzz-lite tested; cargo-fuzz build + tiga target smoke tested; ring, dua run matrix, run viewport node-filter, dua run viewport query, satu run matrix cancellation, satu run layout cancellation, serta run PNG DPI, import RIS, dan deduplication matrix aktual | gate CI hijau; coverage-guided fuzz **verified** pada run `51621041221` (`1c311cf`); parser coverage expansion CSV/EndNote Tagged/PubMed XML/EndNote XML **verified** pada dispatch `52008754175` (`18c1b4e`); gate regresi ring 50k awal **verified** pada run `51623072924` (`ee178da`); matrix variasi + variasi lintas-run **verified** pada run `51625827104`/`51626056955` (`c51dcba`); viewport node-filter **verified** pada run `51627690723` (`d7d5bb5`); viewport visible-edge/LOD **verified** pada run `51631880946`/`51632524346` (`b23cb4b`); matrix cancellation Louvain **verified** pada run `51629036032` (`5503d67`); layout cancellation **verified** pada dispatch `51942021308` (`ff83f28`) dengan 36 sampel/12 cases; ForceAtlas2 Barnes–Hut scale **verified** pada dispatch `51942021308` (`ff83f28`) dengan 9 sampel/3 cases; paper-import cancellation tujuh format **verified** pada dispatch `52000771685` (`e1f30e9`) dengan 63 sampel/21 cases; seven-format import throughput **verified** pada dispatch `52006080266` (`88181ef`) dengan 21 measured samples/7 formats; deduplication matrix **verified** pada dispatch `52058925187` (`9d1f17e`) dengan 12 measured samples/4 cases; PNG DPI **verified** pada run `51653982372` (`4da2f349`) dengan 6 sampel/2 cases; import RIS **verified** pada run `51658588958` (`0d0e5a9`) dengan 3 sampel/1 case; resource usage process-level **verified** pada dispatch `51936955870` (`c52006e`) dengan 3 measured samples/1 deterministic case; operation-isolated resource matrix **verified** pada dispatch `52074137417` (`6980c47`) dengan 9 measured samples/3 cases; matriks 11 kasus **verified** pada dispatch `52117962431` (`1f37b1b`, job `161157141192`) dengan 33 measured samples/11 cases; RIS import+dedup **verified** pada dispatch `52125964389` (`91fdc04`, job `161182170572`) dengan 6 measured samples/2 cases; resource terinstrumentasi graf/viewport/render/precancelled **verified** pada dispatch `52128595542` (`e1bafa4`, job `161191560241`) dengan 24 measured samples/8 cases; analysis cancellation betweenness/Leiden **verified** pada dispatch `52132673197` (`29bfad7`, job `161204295591`) dengan 18 measured samples/6 cases; FFI transfer large-payload (JSON boundary vs typed internal) **measured** pada dispatch `52141760797` (`0eccccd`, job `161232133360`) dengan 9 measured samples/3 cases; export cancellation matrix (VOSviewer `.map` 50k, dua jalur) **verified** pada dispatch `52170829691` (`c6af6c8`, job `161325527146`) dengan 18 measured samples/6 cases; resource matrix graf/viewport/render diperluas (betweenness exact 20k, Leiden 50k, export `.map` 50k) **verified** pada dispatch `52173639358` (`b9f47e2`, job `161335801224`) dengan 33 measured samples/11 cases, dan diperluas lagi (netgen keyword cooccurrence 20k, bibliographic coupling 5k) **verified** pada dispatch `52180584439` (`ba81f14`, job `161356826110`) dengan 39 measured samples/13 cases; bipartite projection cancellation matrix (Raw/Cosine) **verified** pada dispatch `52231112628` (`6e403fe`, job `161519065934`) dengan 18 measured samples/6 cases; KDE heatmap cancellation matrix (unit/explicit weights) **verified** pada dispatch `52239169873` (`c978db9`, job `161545123540`) dengan 18 measured samples/6 cases; document export cancellation matrix (SVG/PDF/PNG) **verified** pada dispatch `52242508545` (`6e43b46`, job `161555700040`) dengan 27 measured samples/9 cases; cakupan penuh master §26 **not-started** |
| M6 release | CHANGELOG + audit ini; tag `core-ready-v1.0.0` hanya dari commit yang run CI-nya hijau penuh | — | bukti per run pada commit yang sama (Status Board) |

## Update verifikasi 2026-12-27

- Kontrak aditif saat ini `1.11.0` melalui ADR-0029 untuk kandidat audit FFI;
  kontrak `1.10.0` melalui PR #76/ADR-0028 untuk review dedup per pasangan.
  PR #77 menambahkan fixture actual exporter
  `rust/crates/bibsna-core/tests/fixtures/papers.json` dan telah di-merge sebagai
  `8d230e982d8b1611315a0b6805cda67d4e0c32b1`.
- CI PR #77 pada head `12a9e5c` hijau: Rust `52090052643`, FFI `52090052633`,
  Android `52090052628`, dan Windows `52090052634`.
- Integrasi `main` `f92706d` hijau: Rust `52094346036`, FFI `52094345980`, dan
  Windows `52094345966` (termasuk release build, smoke, CRT check, dan packaging).
- PR #85 di-merge sebagai `f854b3e6b575ba77347b5a82317ddc8702f584f0`.
  Integrasi `main` pada commit tersebut hijau untuk Rust `52099836649`, FFI
  `52099836763`, Android `52099836734`, dan Windows `52099836771`.
- API kandidat audit FFI melalui ADR-0029 telah menutup handoff CORE #83;
  konsumsi Android tetap belum diklaim sampai #69 diverifikasi.
- PR research #86 di-merge sebagai `ecf806287863ea3a794bc8e796b677ed8a63019e`.
  Salinan `core_exporter_papers.json` byte-identical dengan fixture CORE
  (SHA-256 `8de6e4c61fa436143fff99823267cc4e0ba8e8d99086854d63a0368db63de69d`).
  Test non-ignored `core_exporter_fixture_imports_and_resolves` termasuk dalam
  `cargo test --workspace --locked` pada run Research Extensions `52100942331`
  yang **SUCCESS**: dua record diimpor, referensi p1 ter-resolve ke p2 melalui
  DOI, dan `issn_not_carried=1` dilaporkan eksplisit. Pemetaan unit tetap
  `publication_year` → `year` dan `abstract_text` → `abstract_text` (JSON
  `abstract`); raw reference hanya menjadi ID lokal melalui DOI yang unik.
  Issue #9 ditutup dengan batas bahwa DTO research belum menyimpan ISSN. CORE
  tidak mengedit `research/**`.
- Increment `section26-ffi-transfer` menambahkan
  `scale_ffi_transfer_matrix` di `bibsna-ffi` yang mengukur overhead boundary
  UniFFI JSON untuk payload besar (master §26.5 prioritas 8) versus operasi
  typed internal pada fixture yang sama (grid berarah 250×200, 50.000
  node/200.000 edge, atribut `kind` bergantian): `viewport_query_50k_200k`
  (`lod=0`, bounds penuh, atribut `kind`; response buffer JSON), export
  `.map` VOSviewer dengan positions eksplisit, dan `import_edge_list_csv_50k_200k`
  (response memuat graph JSON penuh). Satu warm-up + 3 sampel terukur per
  kasus; correctness per sampel: response boundary byte-equal dengan hasil
  internal terserialisasi (viewport/export); import membandingkan `graph`
  Value, jumlah node/edge, dan array `warnings`. Dispatch aktual
  `52141760797` (head `0eccccd`, job `161232133360`) **SUCCESS** pada job opt-in
  `Scale, PNG DPI, and import benchmarks`; completeness gate **9 measured
  samples/3 cases**; mean delta boundary−internal: viewport query 0.848133 s,
  export 0.573405 s, import 1.069478 s; artifact
  `benchmark-ffi-transfer-log` ID `17989396049` (`expired=false`). Dari dalam
  Rust ini hanya mengukur overhead JSON in-process, bukan marshalling UniFFI
  ke/dari Kotlin-Android atau konsumsi UI. Push `07be4d9` gagal
  `fmt/clippy/test` (E0382 use-after-move pada per-sample annotation);
  diperbaiki pada `0eccccd` dan hijau. Perubahan hanya harness/test, CI opt-in,
  dan dokumentasi; tidak ada public API, envelope, `CONTRACT_VERSION`, UI, atau
  research change. Detail di `docs/benchmarks/ffi-transfer-matrix.md`.
- Increment `section26-analysis-cancellation` menambahkan
  `scale_analysis_cancellation_latency` di `bibsna-algo` (file test baru
  `analysis_cancellation_matrix.rs`) yang mengukur cancellation latency untuk
  permukaan analisis non-import/non-layout/non-Louvain: exact all-sources
  Brandes betweenness pada ring tak berarah 20.000 node/20.000 edge
  (`normalized=true`, `sample_sources=None`, seed `42`) dan Leiden pada ring
  50.000 node (`resolution=1.0`, seed `42`), delay 1/5/20 ms dengan 1 warm-up
  dan 3 sampel terukur. Sweep betweenness diproses blok melalui Rayon dengan
  pemeriksaan token per blok; Leiden memakai pemeriksaan token per node yang
  sama dengan Louvain pada entry point publik Leiden. Fixture betweenness
  diperlebar dari 10k ke 20k (commit `29bfad7`) karena ring 10k selesai dalam
  ~18–21 ms, hanya ~1 ms di atas delay 20 ms. Job CI opt-in
  `cancellation=true` menjalankan matrix ini dan menggerbang kelengkapannya
  (**18 samples/6 cases**). Dispatch aktual `52132673197` (head `29bfad7`,
  job `161204295591`) **SUCCESS**; angka mean per kasus (annotation GitHub)
  dan batas satu-runner ada di
  `docs/benchmarks/analysis-cancellation-matrix.md`; artifact
  `benchmark-analysis-cancellation-latency-log` ID `17985995443`
  (`expired=false`). Push `52132671077` pada head yang sama (fmt/clippy/test/
  deny/audit) berjalan pada commit yang sama. Perubahan hanya harness/test, CI
  opt-in, dan dokumentasi; tidak ada public API, envelope, `CONTRACT_VERSION`,
  UI, atau research change. KDE belum tercakup saat increment ini (export
  besar kini tercakup; lihat increment `section26-export-cancellation` dan
  `section26-kde-cancellation`); full master §26 gate tetap
  `not-started`.
- Increment `section26-export-cancellation` menambahkan
  `scale_export_cancellation_latency` di `bibsna-render`: VOSviewer `.map`
  export (master §26) pada ring 50.000 node/50.000 edge — jalur positions
  eksplisit dan jalur atribut Number `x`/`y`/`cluster`/`weight` — dengan delay
  1/5/20 ms, 1 warm-up, 3 sampel terukur per delay (loop kooperatif nyata:
  token check per 256 node plus stride terbatas di incident strength; error
  terstruktur `RenderError::Cancelled`). Job CI opt-in `cancellation=true`
  menjalankan matrix ini dan menggerbang kelengkapannya (**18 samples/6
  cases**). Dispatch aktual `52170829691` (head `c6af6c8`, job
  `161325527146`) **SUCCESS**; mean cancel latency jalur positions
  0.037627/0.034130/0.018424 s pada delay 1/5/20 ms; jalur atribut
  0.065053/0.060520/0.045641 s; artifact
  `benchmark-export-cancellation-latency-log` ID `18000436241`
  (`expired=false`). Detail di
  `docs/benchmarks/export-cancellation-matrix.md`. Perubahan hanya
  harness/test, CI opt-in, dan dokumentasi; tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change. KDE belum tercakup saat
  increment ini (kini tercakup; lihat increment `section26-kde-cancellation`);
  full master §26 gate tetap `not-started`.
- Increment `section26-ci-methodology` mendokumentasikan
  confidence-interval methodology untuk summary §26 di
  `docs/benchmarks/confidence-interval-methodology.md`: Student-t dua
  sisi (n=3 → t=4.303), dihitung **hanya** dari mean/stddev yang
  tercatat verbatim di annotation dispatch — tidak ada angka baru, tidak
  ada dispatch baru. Worked example (dispatch `53039003634`, job
  `164234011459` verbatim): coupling 0.693281540 ± 0.005443
  [0.687838, 0.698725]; cooccurrence 0.297466908 ± 0.002012
  [0.295454, 0.299479]; ego 0.135646678 ± 0.011038 [0.124608, 0.146685];
  OQL precancelled 0.000012089 ± 0.0000017 [0.000010, 0.000014].
  n=3 dinyatakan sebagai demonstrasi metodologi (t-factor df=2), bukan
  estimasi statistik; CI tidak menggantikan gate completeness;
  lintas-runner tidak digabung. Pekerjaan lanjutan (n lebih besar,
  rekonsiliasi divisor stddev harness, CI untuk matrix cancellation)
  dicatat di dokumen tersebut. Perubahan hanya dokumentasi; tidak ada
  public API, envelope, `CONTRACT_VERSION`, UI, atau research change.
- Increment `section26-resource-render-kde-projection` memperluas
  operation-isolated resource matrix (`resource_graph_matrix`) dari 15
  menjadi **22 cases / 66 samples**: `document_export_svg_50k`,
  `document_export_pdf_50k`, `document_export_png_50k` (ring 50k, spiral
  positions, `SvgOptions::default()`/`PdfOptions::default()`/
  `PngOptions::default()`), `kde_grid_5k_uniform_weights` dan
  `kde_grid_5k_explicit_weights` (128×128 grid, bandwidth 2.5, 5k spiral;
  explicit = `1.0 + (i % 5) * 0.5`), dan `bipartite_projection_raw_2k` /
  `bipartite_projection_cosine_2k` (25k edges, `ProjectionMode::Raw`/
  `Cosine`, fixture identik projection cancellation matrix; return type
  `Graph` — diperbaiki dari &BuiltNetwork pada head `658cfa3`). Fresh
  child per measured run; `CountingAllocator` test-only; procfs CPU/RSS.
  Dispatch aktual `53039003634` (head `658cfa3`, job `164234011459`)
  **SUCCESS** — `operation-isolated graph resource benchmark completeness
  passed: 66 measured samples, 22 cases` (verbatim); annotation empat
  kasus netgen/ego/OQL tersedia (netgen coupling 0.693281540 s mean /
  795.882 alloc events / 72.682.232 bytes — identik dengan sebelum
  hardening `0b671fa`; OQL precancelled 2 alloc events). Tujuh kasus
  baru tidak terlihat di annotation (cap) — klaim terbatas pada gate
  66/22 + correctness/determinism. `fmt/clippy/test/deny/audit` pada
  dispatch gagal hanya pada assertion expected-cases (15→22) yang sudah
  diperbaiki di head `5e66311`; push CI `5e66311` harus diverifikasi
  hijau sebelum merge. Perubahan hanya harness/test dan CI gate; tidak
  ada public API, envelope, `CONTRACT_VERSION`, UI, atau research change.
- Increment `section26-netgen-coupling-cancellable` mengeraskan
  `bibliographic_coupling` di `bibsna-netgen` dengan checkpoint
  cancellation yang sebelumnya tidak ada: per 1.024 eligible papers pada
  pembangunan `ref_lists`, per 1.024 dokumen + 8.192 langkah pada
  pembangunan inverted-index `postings`, dan per 8.192 pair expansions
  pada ekspansi kuadratik `pair_shared`. `build_pairwise` (mesin
  cooccurrence/coauthorship/co-citation) sudah men-checkpoint dan tidak
  diubah; error variant tetap `NetgenError::Cancelled`.
  `scale_netgen_cancellation_latency` menambahkan matrix opt-in:
  `netgen_keyword_cooccurrence_20k` (20k papers × 5 author keywords,
  vocabulary 1.000; `cooccurrence_network`) dan
  `netgen_bibliographic_coupling_5k` (5k papers × 6 refs, pool 1.500;
  fixture identik resource matrix); delay 1/5/20 ms; 18 sampel/6 kasus;
  completeness gate + artifact upload di `ci-rust.yml` dan
  `ci-windows.yml`. Dispatch aktual pada head `0b671fa`: ubuntu
  `53035798039` (job `164223559215`) **SUCCESS** — gate **18 sampel/6
  kasus** lulus; windows `53035801139` (job `164223029175`)
  **SUCCESS** — sebelas matrix lulus (annotation shortest-path `36
  samples, 12 cases` verbatim; garis netgen tidak terlihat karena cap
  annotation tetapi `check ... 18 6` wajib lulus untuk job hijau);
  `fmt/clippy/test/deny/audit` pada dispatch yang sama juga **SUCCESS**.
  Perubahan hanya hardening internal, harness/test, CI opt-in, dan
  dokumentasi; tidak ada public API, envelope, `CONTRACT_VERSION`, UI,
  atau research change. Jalur `citation_network`/`cocitation_network`
  belum terukur; OQL penuh tetap `not-started`.
- Increment `section26-shortest-path-weighted-cancellation` memperluas
  `scale_shortest_path_cancellation_latency` ke **kedua jalur**
  `BibSnaEngine::shortest_path`: BFS unweighted (`weighted=false`) dan
  Dijkstra non-negatif (`weighted=true`,
  `IndexedGraph::dijkstra_cancellable`). Fixture tidak berubah (ring 50k
  `0`→`25000`; grid directed 50k/200k `12500`→`49999`); weights kini
  non-uniform deterministik non-negatif (ring `1.0 + (i % 7) * 0.25`,
  grid `1.0 + (i % 5) * 0.5`; diabaikan jalur BFS). **36 sampel/12
  kasus** (2 fixture × 2 weighting × 3 delay × 3 sampel); completeness
  gate dinaikkan menjadi 36/12 di `ci-rust.yml` dan `ci-windows.yml`.
  Dispatch aktual pada head `6260225`: ubuntu `53033488768` (job
  `164216271924`) **SUCCESS** — gate 36/12 lulus; windows
  `53033491652` (job `164215456295`) **SUCCESS** — sepuluh matrix
  lulus, annotation verbatim `windows-latest
  benchmark-shortest-path-cancellation-windows.log completeness passed:
  36 samples, 12 cases`; `fmt/clippy/test/deny/audit` pada dispatch yang
  sama juga **SUCCESS**. Angka per kasus tidak retrievable (cap
  annotation; artifact/logs EOF); klaim terbatas pada gate + correctness.
  Perubahan hanya harness/test, CI opt-in, dan dokumentasi; tidak ada
  public API, envelope, `CONTRACT_VERSION`, UI, atau research change.
  Full master §26 gate tetap `not-started`.
- Increment `section26-shortest-path-cancellation` menambahkan
  `scale_shortest_path_cancellation_latency` di `bibsna-core` (file
  `tests/shortest_path_cancellation_matrix.rs`) dan mengeraskan
  `BibSnaEngine::shortest_path` ke `IndexedGraph::build_cancellable`
  (pola ADR-0031 yang sama dengan ego; error variant tidak berubah —
  `CoreError::Algo(AlgoError::Cancelled)`; jalur `weighted=true` belum
  terukur). Fixture: ring undirected 50k seed `0`→`25000` dan grid
  directed 50k/200k seed `12500`→`49999` (identik resource/ego matrix);
  delay 1/5/20 ms; 18 sampel/6 kasus. Dispatch aktual pada head
  `a654333`: ubuntu `53029355868` (check-run `164201703176`)
  **SUCCESS** — gate **18 sampel/6 kasus** lulus; windows
  `53029359120` (check-run `164201807966`) **SUCCESS** — sepuluh matrix
  termasuk shortest path lulus gate; annotation windows verbatim
  `windows-latest benchmark-shortest-path-cancellation-windows.log
  completeness passed: 18 samples, 6 cases`. `fmt/clippy/test/deny/audit`
  pada head yang sama **SUCCESS** (check-run `164200259775`);
  `Territory and purity guards` **SUCCESS** (`164200259300`). Artifact
  `benchmark-shortest-path-cancellation-latency-log` diunggah (ID tidak
  terverifikasi dari sandbox; ZIP tidak dapat diunduh — EOF); per-case
  latency tidak retrievable (cap annotation) — klaim terbatas pada gate
  + correctness. CI: job opt-in `cancellation=true` di `ci-rust.yml`
  kini menjalankan, mencatat, menggerbang (18/6) dan mengunggah artifact
  matrix ini; `ci-windows.yml` menjalankannya dengan gate yang sama.
  Perubahan hanya harness/test, algoritma inti (satu pemanggilan
  `build_cancellable`), CI opt-in, dan dokumentasi; tidak ada public
  API, envelope, `CONTRACT_VERSION`, UI, atau research change. Full
  master §26 gate tetap `not-started`.
- Increment `section26-ego-build-cancellable` mengimplementasikan temuan
  hardening ADR-0031 dari matrix ego: `IndexedGraph::build_cancellable`
  (baru di `bibsna-algo`) — varian `build()` dengan cooperative
  cancellation di ketiga fase build: validate dan id-index melalui varian
  baru `Graph::validate_cancellable`/`Graph::index_map_cancellable`
  (checkpoint setiap 4.096 item) dan loop pengisian adjacency setiap
  8.192 edge. `BibSnaEngine::ego_network` kini membangun `IndexedGraph`
  melalui `build_cancellable`; pembatalan dihormati di dalam build
  (dalam ~4–8k item pertama) alih-alih setelah build penuh. Variant
  error tidak berubah (`ModelError::Cancelled` → `AlgoError::Cancelled`
  → `CoreError::Algo(AlgoError::Cancelled)`); `IndexedGraph::build()`
  dan semua pemanggil lain tidak berubah; `shortest_path` sengaja tidak
  diubah (belum ada matrix khusus; kandidat lanjutan). Unit test baru
  untuk path pre-cancelled dan paritas build polos. Dispatch aktual
  pada head `912fe55` (commit `c70b4e3` + fmt/clippy fixes `71f20db`/
  `912fe55`): `fmt/clippy/test/deny/audit`, `Territory and purity
  guards`, `Windows x86_64-msvc core check`, Android arm64-v8a, dan
  `Build, test, package (windows-latest)` semua **SUCCESS**
  (check-run `163244887231`/`163244949348`/`163244887944`/`163244887551`/
  `163245716297`); dispatch ubuntu `52751765838` (check-run
  `163270258418`) **SUCCESS** — gate ego 18/6 lulus; dispatch windows
  `52752518689` (check-run `163272774118`) **SUCCESS** — sembilan matrix
  termasuk ego 18/6 (annotation verbatim). Dispatch pendahulu
  `52740895234`/`52741936687` (`cargo fmt --check`) dan `52742684329`
  (`cargo clippy -D warnings`, `manual_is_multiple_of`) **gagal** dan
  tidak dipakai sebagai bukti. Perbaikan latency per kasus tidak
  retrievable dari sandbox (cap annotation; artifact EOF) — yang
  disokong data adalah gate kelulusan + correctness terjaga, bukan angka
  speedup. Detail di `docs/benchmarks/ego-cancellation-matrix.md`.
  Perubahan hanya harness/algoritma inti + test + CI opt-in + dokumentasi;
  tidak ada public API, envelope, `CONTRACT_VERSION`, UI, atau research
  change. Full master §26 gate tetap `not-started`.
- Increment `section26-ego-cancellation` menambahkan
  `scale_ego_cancellation_latency` di `bibsna-core`: facade
  `BibSnaEngine::ego_network` (query ego 1–3 hop yang dipakai produk;
  ring undirected 50k/50k seed `0` dan grid directed 50k/200k seed
  `12500`, `max_hops=3`), delay 1/5/20 ms, satu warm-up, tiga sampel
  terukur per delay/kasus (18 sampel/6 kasus). Token diperiksa per node
  yang dikunjungi di dalam `bfs_tree_cancellable` dan sekali setelah BFS;
  `IndexedGraph` penuh dibangun sebelum token diperiksa — cancel yang
  diminta mendarat pada checkpoint BFS pertama, sehingga latency
  didominasi sisa pembangunan indeks (bukan granularitas per node);
  temuan ini didokumentasikan eksplisit di
  `docs/benchmarks/ego-cancellation-matrix.md` dan menjadi kandidat
  hardening/optimasi ADR-0031. Dispatch aktual `52253262295`
  (head `3fa4199`, job `161589299958`) **SUCCESS**; completeness gate
  **18 sampel/6 kasus** lulus; `fmt/clippy/test/deny/audit` pada head
  yang sama juga SUCCESS. Cross-runner windows-latest (dispatch
  `52253266332`, check-run `161589409324`) **SUCCESS**; dispatch lanjutan
  `52255317648` (head `bb360b4`, job `161596608137`) **SUCCESS** dengan
  artifact ego `benchmark-ego-cancellation-latency-log` ID `18033567207`
  (`expired=false`; hanya menambah langkah upload + docs) — sembilan matrix
  termasuk ego lulus gate; `Territory and purity guards` dan `Build,
  test, package (windows-latest)` juga SUCCESS; artifact
  `benchmark-cancellation-windows-latency-logs` ID `18031084377`
  (`expired=false`); artifact ego ubuntu pada dispatch `52253262295`
  tidak tersedia (langkah upload belum ada — ditambahkan setelahnya).
  Dispatch pendahulu `52252501025`/`52252504043` (head `a46a872`) gagal
  compile (`RING_NODES` tidak terdefinisi); dispatch `b0b5463`..`db0b412`
  gagal `cargo fmt --check` — tidak dipakai sebagai bukti. Detail di
  `docs/benchmarks/ego-cancellation-matrix.md`. Perubahan hanya
  harness/test, CI opt-in, dan dokumentasi; tidak ada public API,
  envelope, `CONTRACT_VERSION`, UI, atau research change. Full master
  §26 gate tetap `not-started`; OQL penuh melalui jaringan tetap
  `not-started`.
- Increment `section26-ego-oql-resource` memperluas
  `resource_graph_matrix` di `bibsna-core` menjadi **15 kasus/45 sampel**:
  `ego_network_3hop_ring_50k` (facade `BibSnaEngine::ego_network`, seed
  `0`, `max_hops=3`, ring 50k; `IndexedGraph` penuh 50k node/50k edge
  dibangun di dalam operasi terukur sesuai perilaku panggilan publik;
  tujuh node terpilih `0`, `1–3`, `49997–49999`; induced edges
  dipertahankan; `output_items=7`) dan `openalex_execute_oql_precancelled`
  (token sudah dicancel; `execute_oql` memeriksa token sebelum HTTP — CI
  tidak pernah memanggil OpenAlex live; kasus ini hanya membuktikan
  footprint boundary cancellation ~nol, bukan eksekusi OQL penuh).
  Dispatch aktual `52250960578` (head `2ec191c`, job `161581895544`)
  **SUCCESS**; completeness gate **45 measured samples/15 cases** dengan
  `cpu_supported=true`/`rss_supported=true` pada seluruh sampel (gate
  awk); `fmt/clippy/test/deny/audit` (`161581895171`), `Operation-isolated
  resource benchmark` (`161581895329`) dan `Resource usage benchmark`
  (`161581894885`) pada dispatch yang sama juga SUCCESS. Annotation
  check-run: netgen cooccurrence wall mean 0.246929 s (alloc 796.907,
  byte 20.916.912), coupling wall mean 0.604655 s (alloc 795.882, byte
  72.682.232), ego wall mean 0.132660 s (alloc 250.054, byte 20.330.188;
  peak RSS process mean 44.575 KiB; delta mean 16.357 KiB), OQL boundary
  wall mean 0.000010091 s (2 alloc events / 40 byte; peak RSS process
  mean 6.527 KiB; delta mean 640 KiB); seluruh `deterministic=true
  correctness=passed`. Ringkasan 11 kasus lain tidak retrievable dari
  sandbox (annotation cap; notice kini dibatasi ke 4 kasus; artifact
  EOF); kelulusan dijamin gate 45/15. Increment ini menutup ego network
  pada klaim resource §26 dan memberi bukti boundary untuk OQL;
  **eksekusi OQL penuh melalui jaringan tetap `not-started`** — CI
  sengaja tidak pernah memanggil OpenAlex live dan tidak boleh. Finding:
  `IndexedGraph` dibangun ulang per panggilan `ego_network` (250.054
  allocation events / ~20,3 MB untuk 7 node terpilih) — kandidat
  optimasi untuk ADR-0031, bukan klaim performa. Dispatch pendahulu
  `52248765202`/`52248761966` (head `b0b5463`) gagal `cargo fmt --check`
  (dua blok di helper/test OQL); diperbaiki di `640dd3d`/`db0b412`/
  `2ec191c` (format-only). Detail di
  `docs/benchmarks/resource-graph-matrix.md`. Perubahan hanya
  harness/test, CI opt-in, dan dokumentasi; tidak ada public API,
  envelope, `CONTRACT_VERSION`, UI, atau research change. Full master
  §26 gate tetap `not-started`.
- Increment `section26-windows-cancellation` menambahkan job opt-in
  `cancellation-windows-benchmark` di `ci-windows.yml` yang menjalankan
  seluruh delapan matrix cancellation (Louvain, layout, paper-import tujuh
  format, analysis betweenness/Leiden, export `.map`, bipartite projection,
  KDE heatmap, document export SVG/PDF/PNG) pada `windows-latest` dengan
  fixture, delay, warm-up, dan sampel yang sama dengan job ubuntu
  (`ci-rust.yml`). Dispatch aktual `52245018838` (head `f7c2af7`, job
  `161562990959`) **SUCCESS**; seluruh gate kelengkapan lulus (9/3, 36/12,
  63/21, 18/6, 18/6, 18/6, 18/6, 27/9); `fmt/clippy/test/deny/audit` dan
  `Android arm64-v8a + 16KB alignment + Kotlin bindings` pada head yang sama
  juga SUCCESS. Observation dua-runner: Leiden mean cancel latency
  0.156058/0.177379/0.177455 s (delay 20/5/1 ms) ~1.9–2.2× lebih tinggi
  dibanding ubuntu; `betweenness_exact` lebih lambat pada delay kecil;
  `projection_raw_2k` sebanding. Ringkasan selain itu tidak retrievable
  dari sandbox (annotation cap; artifact `benchmark-cancellation-windows-latency-logs`
  ID `18028969015`, `expired=false`). Detail di
  `docs/benchmarks/windows-cancellation-matrix.md`. Windows menjalankan
  matrix cancellation saja; resource measurement procfs tidak tersedia di
  Windows; job opt-in; tidak berjalan pada push/PR. Timing dua runner tetap
  bukan confidence interval, SLO, atau baseline regresi. Perubahan hanya
  workflow CI opt-in dan dokumentasi; tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change. Full master §26 gate
  tetap `not-started`.
- Increment `section26-document-export-cancellation` menambahkan
  `scale_document_export_cancellation_latency` di `bibsna-render`:
  `render_svg_cancellable`/`render_pdf_cancellable`/`render_png_cancellable`
  (baru; varian aditif — API legacy dipertahankan dan mendelegasikan dengan
  token fresh; `place_labels_cancellable` crate-internal; PNG encoder
  (raw assembly, stored DEFLATE blocks, Adler-32/CRC-32) kini cancellable
  per 64 baris/block/64 KiB) pada korpus sintetis deterministik ring
  50.000 node/50.000 edge (posisi golden-angle spiral), opsi produksi
  default, delay 1/5/20 ms × 3 sampel + 1 warm-up; token check di entry,
  per 1.024 titik (bounds scan), per 256 edge/node/label placement, plus
  check final. Dispatch aktual `52242508545` (head `6e43b46`, job
  `161555700040`) **SUCCESS**; completeness gate **27 samples/9 cases**;
  ringkasan per kasus tidak retrievable dari sandbox; artifact
  `benchmark-document-export-cancellation-latency-log` ID `18029225865`
  (`expired=false`). Dispatch pendahulu `52241894141` (`36f8b1b`) gagal
  `cargo test --workspace` (empat wrapper `render_*` memakai
  `.expect(...)` pada `Result`); diperbaiki di `6e43b46`. Detail di
  `docs/benchmarks/document-export-cancellation-matrix.md`. Perubahan
  aditif; tidak ada envelope, `CONTRACT_VERSION`, UI, atau research
  change. Full master §26 gate tetap `not-started`.
- Increment `section26-kde-cancellation` menambahkan
  `scale_kde_cancellation_latency` di `bibsna-render`:
  `density_grid_cancellable` (baru; varian aditif dari surface KDE §17/§29)
  pada korpus sintetis deterministik 5.000 titik golden-angle spiral,
  grid 128×128, bandwidth 2.5, jalur unit/explicit weights, delay
  1/5/20 ms × 3 sampel + 1 warm-up; token check di entry, per sel, dan
  per 1.024 titik di dalam `kde_density_cancellable`; satu check final
  sebelum grid dikembalikan. API legacy `kde_density`/`density_grid`
  dipertahankan dan mendelegasikan dengan token fresh. Dispatch aktual
  `52239169873` (head `c978db9`, job `161545123540`) **SUCCESS**;
  completeness gate **18 samples/6 cases**; annotation yang terlihat
  verbatim: uniform weights delay 1 ms → mean total 0.001148 s, mean
  cancel 0.000069 s; delay 5 ms → mean total 0.005098 s, mean cancel
  0.000022 s (`build_elapsed_secs=0.000303649`); empat ringkasan lain
  tidak retrievable dari sandbox; artifact
  `benchmark-kde-cancellation-latency-log` ID `18027112156`
  (`expired=false`). Detail di
  `docs/benchmarks/kde-cancellation-matrix.md`. Perubahan aditif pada
  module KDE; tidak ada public API envelope, `CONTRACT_VERSION`, UI,
  atau research change. Full master §26 gate tetap `not-started`.
- Increment `section26-bipartite-projection-cancellation` menambahkan
  `scale_bipartite_projection_cancellation_latency` di `bibsna-netgen`:
  `bipartite_projection_cancellable` (ADR-0026) pada korpus sintetis
  deterministik (2.000 left entities `term-NNNN`, 25.000 edge terbobot ke
  pool 8.000 dokumen), mode `Raw` dan `Cosine`, delay 1/5/20 ms dengan
  1 warm-up dan 3 sampel terukur per delay; token check di entry, per
  1.024 edge/node/offset, dan per loop pasangan `i`. Dispatch aktual
  `52231112628` (head `6e403fe`, job `161519065934`) **SUCCESS**; seluruh
  jobs dispatch itu SUCCESS; completeness gate **18 samples/6 cases**;
  mean cancel latency raw 0.001310/0.001586/0.003579 s dan cosine
  0.001148/0.001360/0.003824 s pada delay 1/5/20 ms (operasi tidak
  pernah selesai pada kasus terukur). Artifact
  `benchmark-bipartite-projection-cancellation-latency-log` ID
  `18023559203` (`expired=false`). Detail di
  `docs/benchmarks/bipartite-projection-cancellation-matrix.md`.
  Perubahan hanya harness/test, CI opt-in, dan dokumentasi; tidak ada
  public API, envelope, `CONTRACT_VERSION`, UI, atau research change.
  KDE belum tercakup saat increment ini (kini tercakup; lihat increment
  `section26-kde-cancellation`); full master §26 gate tetap `not-started`.
- Increment `section26-netgen-resource` memperluas lagi
  `resource_graph_matrix` di `bibsna-core` menjadi tiga belas kasus:
  `netgen_keyword_cooccurrence_20k` (pairwise builder via
  `build_pairwise`, 20k papers sintetis — lima author keywords dari
  vocabulary 1.000 term, `KeywordField::Author`,
  `NetworkBuildConfig::default()`) dan `netgen_bibliographic_coupling_5k`
  (inverted-index builder, 5k papers, enam references dari pool 1.500
  string sintetis). Korpus deterministik index-arithmetic; bukan data
  nyata. Gate CI `resource=true` kini **39 measured samples/13 cases**.
  Dispatch aktual `52180584439` (head `ba81f14`, job `161356826110`)
  **SUCCESS**; seluruh jobs dispatch itu SUCCESS (`fmt/clippy/test/deny/audit`
  `161356826209`); annotation netgen: cooccurrence wall mean 0.293330 s
  (cpu user 0.29 s; 796.907 alloc events / 20.916.912 byte), coupling
  wall mean 0.691932 s (cpu user 0.67 s; 795.882 alloc events /
  72.682.232 byte); `output_items` diverifikasi >= 1.000 dan determinisme
  via fingerprint warm-up/measured. Artifact `benchmark-resource-graph-log`
  ID `18003538424` (`expired=false`). Dispatch `52179602969` pada head
  `075f0cf` (fixture netgen awal) dibatalkan karena head itu gagal
  `fmt/clippy/test` (`52179483140`; inline format args invalid) dan tidak
  dipakai sebagai bukti; perbaikan ada pada `ba81f14`. Detail di
  `docs/benchmarks/resource-graph-matrix.md`. Perubahan hanya
  harness/test, CI opt-in, dan dokumentasi; tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change. Master §26 gate tetap
  `not-started`; OQL (membutuhkan jaringan) dan ego (belum ada operasi
  publik) tetap gap yang tercatat.
- Increment `section26-graph-resource-analysis` memperluas
  `resource_graph_matrix` di `bibsna-core` menjadi sebelas kasus:
  `betweenness_exact_20k` (exact all-sources Brandes, ring tak berarah
  20.000 node, `normalized=true`, `sample_sources=None`, seed `42`),
  `leiden_ring_50k` (`resolution=1.0`, seed `42`), dan
  `export_vosviewer_map_50k` (jalur positions eksplisit dari
  `export_vosviewer_map_cancellable`, ring 50k/50k). Fixture positions
  dibangun sebelum measurement boundary; counter alokasi test-only tidak
  berubah. Gate CI `resource=true` kini **33 measured samples/11 cases**
  termasuk awk `cpu/rss_supported` pada seluruh sampel. Dispatch aktual
  `52173639358` (head `b9f47e2`, job `161335801224`) **SUCCESS**; seluruh
  jobs dispatch itu SUCCESS; betweenness mean 31.608967 s terinstrumentasi
  (cpu user 111.68 s; 400.481.673 allocation events / 48,9 GB bytes,
  deterministik persis), Leiden 50k mean 3.889961 s, Louvain 50k mean
  3.902552 s; annotation export `.map` terpotong oleh limit 10 annotation
  per step GitHub (hanya gate + artifact yang menjadi bukti; artifact
  `benchmark-resource-graph-log` ID `18001159438`, `expired=false`). Detail
  di `docs/benchmarks/resource-graph-matrix.md`. Perubahan hanya
  harness/test, CI opt-in, dan dokumentasi; tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change. Master §26 gate tetap
  `not-started`; OQL/ego belum memiliki resource isolation (network-build
  netgen kini tercakup; lihat increment `section26-netgen-resource`).
- Increment `section26-graph-resource` menambahkan `resource_graph_matrix`
  di `bibsna-core` (delapan kasus: Louvain ring 50k, probe cooperative
  cancellation `louvain_ring_50k_precancelled`, ForceAtlas2 Barnes–Hut
  components 50k `theta=1.2`/`max_iterations=10`, VOS ring 2k dan
  Fruchterman–Reingold ring 1k (`max_iterations=10`), query viewport 50k
  node/200k edge `lod=0`, render PNG 300/600 DPI via facade
  `render_map_with_dpi` dengan `PngOptions::default()`). Job CI opt-in
  `resource-graph-benchmark` (dispatch `resource=true`) dengan gate **24
  measured samples/8 cases**, `cpu_supported=true` dan `rss_supported=true`
  wajib pada seluruh sampel. Dispatch aktual `52128595542` (head `e1bafa4`):
  job `161191560241` **SUCCESS** (24/8, correctness/determinism), job
  `161191560225` (RIS/dedup) dan `161191560362` (process-level RIS) juga
  SUCCESS kembali, dan job `fmt/clippy/test/deny/audit` **SUCCESS**. Angka
  mean (annotation GitHub) ada di `docs/benchmarks/resource-graph-matrix.md`;
  wall terinstrumentasi bukan baseline uninstrumented. Increment yang sama
  menambahkan ADR-0031 (urutan prioritas optimasi master §26.5), peta
  variasi dataset §26.2 (`docs/benchmarks/benchmark-dataset-variation-map.md`),
  audit keselamatan allocator graf-matrix, dan revisi
  `docs/benchmarks/section26-coverage.md` (resource metrics kini verified
  untuk workload yang membawa klaim skala). Perubahan hanya harness/test,
  CI opt-in, dan dokumentasi; tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change. Full master §26 performance
  gate tetap `not-started` (real fixture blocked license review, baseline
  lintas-runner, FFI transfer).
- Increment `section26-benchmark-coverage` mendokumentasikan benchmark
  `scale_import_dedup_matrix` yang sebelumnya belum memiliki evidence doc dan
  menambahkan audit cakupan menyeluruh master §26
  (`docs/benchmarks/section26-coverage.md`). Dispatch aktual
  `52125964389` (head `91fdc04`, job `161182170572`) **SUCCESS**; gate
  `import_dedup_matrix` menemukan **6 measured samples/2 cases** dengan
  correctness/determinism, dan seluruh benchmark opt-in pada job tersebut
  lulus completeness. Audit §26 secara eksplisit menyatakan bahwa full master
  §26 gate belum selesai: fixture nyata diblokir license/provenance, resource
  metrics belum mencakup workload graf/render/cancellation, dan baseline
  lintas-runner belum ada. Tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change.
- Increment `resource-benchmark` memperluas harness operation-isolated menjadi
  11 kasus (tujuh format import dan empat kasus dedup) dengan gate **33 measured
  samples/11 cases**, serta memperbarui test coverage cakupan dan dokumentasi.
  Perubahan ini hanya harness/test, CI gate, dan dokumentasi. Dispatch aktual
  `52117962431` (head `1f37b1b`, job `161157141192`) **SUCCESS**: gate
  completeness menemukan **33 measured samples/11 cases** dengan correctness,
  determinism, `cpu_supported=true`, dan `rss_supported=true` untuk semua
  sampel; angka mean per kasus (annotation GitHub) ada di
  `docs/benchmarks/resource-usage.md`. Anotasi summary dibatasi 10 per step,
  sehingga angka numerik `dedup_fuzzy_title_ris` tidak tampil; kasus tersebut
  tetap gate-verified, artifact `benchmark-resource-operation-log` ID
  `17980212054` tercatat (`expired=false`) tetapi unduhan sandbox gagal EOF.
  Job process-level `161157141072` pada dispatch yang sama re-verified dengan
  **3 measured samples/1 deterministic case**. Full master §26 performance
  gate tetap `not-started`.
- Acceptance UI/device pada #4/#12/#14/#69 dan full master §26 performance gate
  serta fuzzing kontinu tetap terbuka/`not-started`.

## Keterbatasan yang dinyatakan (bukan stub)

- Konfigurasi Rayon instance-local (`1.7.0`, ADR-0025) telah diimplementasikan
  dengan test validasi dan pengukuran worker aktual. Verifikasi final tetap
  harus merujuk run CI pada PR #36; konsumsi UI/device dan tuning adaptif
  Android tidak diklaim oleh increment CORE ini.
- Companion API (Crossref/Europe PMC/Semantic Scholar): not-started, tidak diklaim.
- UniFFI async & `read_file_fd`: deferred ke kontrak berikutnya; permukaan v1 sinkron. Target-only record/API pada draf `uniffi-contract.md` tidak diklaim tersedia; permukaan aktual dicatat di bagian implementasi aktual dokumen tersebut (ADR-0016).
- GEXF dynamic attributes, GraphML nested graph, EndNote XML subset: diagnostics eksplisit.
- PDF memakai font standar; tidak ada embedding.
- Benchmark skala 50k node: metodologi di ADR-0015; tersedia test `#[ignore]`
  (`scale_ring_50k_louvain`) dan estimator memori checked-arithmetic
  (`bibsna_core::estimate_memory`). Enam run aktual pada ring 50k telah dicatat;
  baseline asli tetap dua run pertama (`8.898350809 s` / `6.961186382 s`) dan
  gate relatif awal `2.0×` telah lulus. Detail dan run konfirmasi ada di
  `docs/benchmarks/50k-louvain.md`.
- Matrix `scale_louvain_matrix` telah diverifikasi pada dua run aktual
  (`51625827104` / `51626056955`, commit `c51dcba`) untuk ring, random sparse,
  hub, empat komponen, directed weighted, dan attribute/long-label. Setiap case
  memiliki satu warm-up dan tiga sampel; correctness/determinism lulus. Rasio
  mean lintas-run `1.306233–1.417997` menunjukkan variasi runner masih material.
  Matrix bersifat observasional, bukan gate absolut atau gate penuh master §26;
  detail di `docs/benchmarks/louvain-matrix.md`.
- Viewport node-filter `scale_viewport_matrix` telah diverifikasi pada satu run
  aktual `51627690723` (commit `d7d5bb5`) untuk fixture 50k node/200k edge dan
  lima bounds; 15 sampel, correctness, dan determinism lulus. Visible-edge/LOD
  `scale_viewport_query_matrix` telah diverifikasi pada dispatch
  `51631880946`/`51632524346` (head `b23cb4b`) dengan 36 samples/12 cases;
  konsumsi buffer oleh UI tetap `not-started`. Detail di
  `docs/benchmarks/viewport-matrix.md` dan
  `docs/benchmarks/viewport-query-evidence.md`.
- API PNG DPI (`render_png_with_dpi` dan `BibSnaEngine::render_map_with_dpi`)
  telah diimplementasikan dan diuji unit pada increment kontrak `1.1.0`.
  Benchmark renderer 300/600 DPI telah diverifikasi pada dispatch aktual
  `51653982372` (head `4da2f349`) dengan 6 sampel/2 cases; detail dan batas
  satu-runner ada di `docs/benchmarks/dpi-matrix.md`. Boundary FFI aditif
  `render_map_png_dpi` dan `render_map_png_dpi_cancellable` ditambahkan melalui
  ADR-0021: owned byte, optional cluster (`None` = satu komunitas), batas output
  64 MiB, dan pemeriksaan token sebelum/sesudah render tanpa progress per tile.
  Core tidak menulis file; konsumsi facade/API oleh UI tetap `not-started`;
  detail di ADR-0018 dan ADR-0021.
- Import RIS sintetis 20.000 record (`scale_import_matrix`) telah diverifikasi
  pada dispatch aktual `51658588958` (head `0d0e5a9`) dengan satu warm-up dan
  tiga sampel: min/mean/max `0.190660124/0.194294952/0.199256087 s`, throughput
  mean `102936.282 records/s`; re-verified pada dispatch `52125964389`
  (`91fdc04`) dengan mean `0.145979228 s` dan throughput `137005.794 records/s`.
  Import+dedup terpisah **verified** pada dispatch `52125964389` dengan
  **6 measured samples/2 cases**; detail ada di
  `docs/benchmarks/import-dedup-matrix.md`. Fixture nyata tetap `not-started`.
  Resource usage process-level untuk RIS import telah diverifikasi pada dispatch
  `51936955870` (`c52006e`) dan re-verified pada dispatch `52117962431`
  (`1f37b1b`, job `161157141072`) dengan **3 measured samples/1 deterministic
  case**; detail dan batas cakupannya ada di
  `docs/benchmarks/resource-usage.md`. Matrix operation-isolated untuk RIS
  import dan dua kasus deduplikasi exact-DOI juga diverifikasi pada dispatch
  `52074137417` (head `6980c47`, job `161015953268`) dengan **9 measured
  samples/3 cases**, correctness, dan determinism; matriks 11 kasus
  **verified** pada dispatch `52117962431` (job `161157141192`) dengan
  **33 measured samples/11 cases**; metodologi, safety audit,
  angka, dan batas cold-start/instrumentation ada di dokumen yang sama.
  Cancellation latency RIS kini dicakup
  matrix sintetis tujuh format pada dispatch `52000771685`; detail di
  `docs/benchmarks/import-matrix.md` dan
  `docs/benchmarks/import-cancellation-matrix.md`.
- Matrix throughput sintetis tujuh format (`scale_import_throughput_matrix`) telah
  diverifikasi pada dispatch aktual `52006080266` (head `88181ef`) dengan
  **21 measured samples/7 formats**, satu warm-up dan tiga measured samples per
  format. Correctness dan determinism lulus untuk PubMed XML, EndNote XML, CSV,
  RIS, BibTeX, MEDLINE NBIB, dan EndNote Tagged; detail, fixture ukuran, dan batas
  satu-runner ada di `docs/benchmarks/import-throughput-matrix.md`. Fixture nyata
  tetap `not-started`; pengukuran resource aktual untuk ketujuh format ada di
  `docs/benchmarks/resource-usage.md` (dispatch `52117962431`).
- Matrix deduplication facade (`scale_dedup_matrix`) telah diverifikasi pada
  dispatch aktual `52058925187` (head `9d1f17e`) dengan **12 measured samples/4
  cases**: unique negative control, exact DOI, exact title+year, dan fuzzy title.
  Setiap kasus memakai 20.000 input record, satu warm-up, dan tiga measured
  samples; correctness output/audit serta determinism lulus. Angka aktual, metode,
  dan batas satu-runner ada di `docs/benchmarks/dedup-matrix.md`. Fixture nyata
  dan baseline lintas-runner tetap `not-started`; pengukuran resource aktual
  untuk keempat strategi dedup ada di `docs/benchmarks/resource-usage.md`
  (dispatch `52117962431`; `dedup_fuzzy_title_ris` gate-verified tanpa
  annotation numerik). Matrix ini tidak menutup cakupan penuh master §26.
- Cooperative cancellation untuk paper import di luar Louvain telah ditambahkan
  melalui varian aditif untuk parser PubMed XML/EndNote XML dan checkpoint CSV,
  RIS, BibTeX, MEDLINE NBIB, serta EndNote Tagged; signature legacy, envelope
  JSON, dan `CONTRACT_VERSION` tetap tidak berubah (kontrak pada increment
  tersebut `1.9.0`). RIS mempunyai checkpoint 256 baris; BibTeX setiap 4096
  karakter
  termasuk koleksi awal; MEDLINE/EndNote Tagged setiap 512 baris. Matrix
  sintetis tujuh format diverifikasi pada dispatch aktual `52000771685`
  (head `e1f30e9`) dengan **63 sampel/21 case-delay combinations**, gate
  **9 sampel/3 case** per format, dan seluruh hasil `Cancelled`. Test unit
  menutup pre-cancelled, intermediate/final callback cancellation, dan
  monotonicitas progress MEDLINE per stage. Bukti satu runner ini bukan SLO
  atau cakupan penuh master §26; detail di
  `docs/benchmarks/import-cancellation-matrix.md`.
- Matrix cancellation layout `scale_layout_cancellation_latency` telah diverifikasi pada
  dispatch aktual `51942021308` (head `ff83f28`) untuk ring sintetis 10k/10k dengan
  delay 1/5/20 ms pada VOS, ForceAtlas2 exact, ForceAtlas2 Barnes–Hut (`theta = 1.2`),
  dan Fruchterman–Reingold. Completeness **36 sampel/12 cases**, seluruh hasil
  `AlgoError::Cancelled`, dan gate import serta Louvain lulus. Setup indeks termasuk
  dalam timing panggilan publik; detail dan batas satu-runner ada di
  `docs/benchmarks/layout-cancellation-matrix.md`. Peak memory/CPU/allocation,
  fixture bibliographic nyata, dan baseline lintas-runner tetap `not-started`.
- Matrix scale ForceAtlas2 Barnes–Hut `scale_force_atlas2_barnes_hut` telah
  diverifikasi pada dispatch aktual `51942021308` (head `ff83f28`) untuk ring
  10k/10k, random sparse 20k/40k, dan komponen 50k/50k dengan `theta = 1.2`
  dan maksimal 10 iterasi. Completeness **9 sampel/3 cases**, correctness dan
  determinism lulus; satu warm-up dan tiga measured samples per case. Dispatch
  scale dan cancellation tersebut berasal dari head yang sama. Detail dan batas
  satu-runner ada di `docs/benchmarks/forceatlas2-barnes-hut-matrix.md`; baseline
  lintas-runner dan cakupan penuh master §26 tetap `not-started`.
- Export JSON netral aditif `papers.json` dan `network_snapshot.json` telah
  diimplementasikan dengan dokumentasi ADR-0020 serta test unit/FFI untuk
  preservasi envelope legacy, mapping, parameter/seed, dan validasi error.
  Kontrak saat increment export tersebut `1.5.0`; kontrak aditif saat ini
  `1.11.0`. Implementasi export netral telah di-merge melalui PR #3, dan fixture
  actual exporter ditambahkan melalui PR #77. Konsumsi actual exporter oleh
  AGENT-RESEARCH telah diverifikasi melalui PR #86; batas ISSN yang tidak
  disimpan DTO research dicatat pada update verifikasi di atas.
- Lisensi/atribusi fixture Karate dan kandidat real-graph telah diaudit tanpa
  menyetujui atau mengganti dataset. Tidak ada kandidat yang telah melewati
  full clearance review; detail dan sumber ada di
  `docs/core-audit/license-and-attribution.md`.
- Matrix cancellation Louvain `scale_cancellation_latency` telah diverifikasi pada satu
  run aktual `51629036032` (commit `5503d67`) untuk ring 50k dengan delay 1/5/20 ms;
  completeness 9 sampel/3 cases dan hasil `AlgoError::Cancelled` lulus. Angka latency
  informasional untuk satu runner, bukan SLO atau baseline regresi; detail di
  `docs/benchmarks/cancellation-latency.md`. Cancellation untuk operasi lain
  tetap `not-started`, kecuali matrix import sintetis tujuh format (PubMed XML,
  EndNote XML, CSV, RIS, BibTeX, MEDLINE NBIB, dan EndNote Tagged) yang dicatat
  di atas.
- Cargo-fuzz/libFuzzer coverage-guided: harness untuk parser biblio/XML/SNA
  di `rust/fuzz` telah diverifikasi melalui build dan smoke 45 detik untuk ketiga
  target pada run `51621041221` (`1c311cf`). Cakupan bibliographic diperluas ke
  CSV dan EndNote Tagged pada `fuzz_biblio`, serta PubMed XML dan EndNote XML pada
  `fuzz_xml`, dengan seed baru; dispatch `52008754175` (head `18c1b4e`, job
  `160806329692`) lulus formatting, build, deny/audit, smoke ketiga target, dan
  lockfile unchanged. Fuzz-lite deterministik tetap merupakan smoke test stable,
  bukan pengganti fuzzing kontinu. Fuzzing kontinu tetap `not-started`. Gate regresi relatif
  awal untuk ring 50k telah diverifikasi, tetapi cakupan penuh performance
  regression master §26 tetap `not-started`. Permukaan parser tetap dibatasi
  `ResourceLimits` dan diagnostics terstruktur.
- Konsumsi kontrak oleh AGENT-UI (M4): sebagian telah dilaporkan AGENT-UI
  (shell Windows/Android, impor, dan beberapa facade). Issue #4/#12/#14 tetap
  terbuka untuk acceptance layar tersisa serta verifikasi device/emulator;
  verifikasi runtime tersebut tetap `not-started`.

## Audit total 2026-12-24 (master prompt AGENT-CORE, §4/§27/§28/§30)

Arahan pengguna (2026-12-24): lewati seluruh pengujian perangkat
nyata/hardware/keystore; selesaikan tugas sesuai master prompt; audit
total pekerjaan yang sudah dilakukan; lalu lanjutkan secara total dan
mandiri. Audit ini dijalankan terhadap `PROMPT-AGENT-CORE.md` (3968
baris) dan kondisi repo per HEAD `cd700b7` (merge PR #120).

### Ruang lingkup dan metode

- Baca ulang master prompt §0–§32 (mandat, hard constraints §4, Fase
  0–6 M0–M6 §27, Definition of Done §28, laporan §30, urutan §32).
- Verifikasi status remote/branch/tag/release/issue lewat `git`/`gh`.
- Verifikasi klaim yang dapat diverifikasi teks secara repo-lokal:
  stub scan (`todo!`/`unimplemented!` = **0** di `rust/**`), jumlah
  `#[test]` (**293**), inventaris crate (11), teritori (diff branch
  ini terhadap base tidak menyentuh `windows/**`, `app-android/**`,
  `research/**`, maupun ADR 0100+/0200+), keberadaan dokumen wajib
  (`docs/security.md`, `docs/algorithms.md`, `docs/formats.md`,
  `docs/contracts/*`, `docs/adr/0001–0099` — ada; `docs/audit-m6.md`
  adalah teritori UI, tidak diubah).
- Status CI pada HEAD `main` `cd700b7`: `ci-rust` 53043975044 dan
  `ci-ffi-check` 53043974997 — **SUCCESS** (GitHub API). `ci-windows`
  pada merge `346ec99`: 53042554202 — **SUCCESS** (observasional).

### Temuan per area

1. **M0–M3** — criteria §27.1–27.4 terpenuhi di dokumen/tag/CI:
   prompt verbatim (SHA-256 cocok), kontrak v0.1.0 → tag
   `core-contract-v0.1.0` (`93f990a`), workspace + CI + gates,
   fixture Karate terverifikasi, SQLite ≥ 3.54.1 gate, 16 KB ELF
   alignment di `ci-ffi-check`, Windows target check. Tidak
   ditemukan pelanggaran hard constraints yang baru teridentifikasi
   pada audit ini.
2. **M4** — core-side selesai (cancellation token, viewport, PNG DPI
   byte payload, facade/FFI ego/path/Callon/Burst/Leiden/OpenAlex,
   kontrak aditif 1.12.0). Konsumsi UI **sebagian**; verifikasi
   emulator/perangkat **not-started** dan sejak 2026-12-24 **di-skip
   atas arahan pengguna** (bukan ditemukan cacat oleh CORE).
   Handoff `#12` dan `#14` ditutup pada increment ini (permintaan
   eksplisit AGENT-UI). `#4` tetap terbuka (kepemilikan UI).
3. **M5** — gates CI hijau (deny ≥0.19 allowlist permissive, audit,
   stub/secret scan), hardening XML/SSRF/CSV-injection, fuzz-lite +
   smoke coverage-guided **verified** (51621041221, 52008754175),
   dokumentasi keamanan lengkap. **Belum selesai**: fuzzing kontinu
   (`not-started`), cakupan penuh master §26 (`not-started`),
   fixture nyata (`not-started`), review dependensi menyeluruh per
   rilis (dilakukan per increment, tidak ada temuan kritis terbuka
   yang diketahui).
4. **M6** — tag `core-ready-v1.0.0` dan GitHub Release diterbitkan
   2026-12-24 dari `93f990a` dengan release notes yang menyatakan
   keterbatasan secara jujur. HEAD `main` kini jauh di depan tag
   (kontrak 1.12.0); tag tidak dipindah (immutability). **Gap yang
   ditutup increment ini**: laporan akhir §30.2 belum ada sebagai
   dokumen → dibuat `docs/core-final-report.md`; Status Board `#2`
   usang (masih era PR #13/kontrak 1.2.0) → diperbarui increment ini
   (DoD §28 butir 17).
5. **M5 release checklist** — `docs/release-checklist.md` (PR #124)
   mencatat butir-butir M5/M6 dengan bukti (deny/audit/SQLite gate
   hijau; fuzz smoke verified; gate regresi 2.0x ring 50k) atau status
   terbuka (§26 penuh, konsumsi UI, fuzzing kontinu, perangkat
   di-skip atas arahan pengguna).
6. **Definition of Done (§28)** — butir 1–16: terpenuhi untuk seluruh
   item yang diklaim `done`/`verified` per `docs/core-audit.md`;
   butir 17 terpenuhi dengan pembaruan Status Board pada increment
   ini. Tidak ada item yang dipromosikan menjadi `done` tanpa bukti
   CI.
7. **Hard constraints (§4)** — tidak ada temuan baru; CORE-HC-01
   (tidak ada build lokal sebagai klaim sukses — semua verifikasi
   via GitHub Actions), CORE-HC-05 (tanpa stub), CORE-HC-10/11
   (tanpa klaim palsu) tetap berlaku; klaim angka benchmark hanya
   dari dispatch aktual dan diberi label observasional/satu-runner.
8. **Teritori** — seluruh increment AGENT-CORE (termasuk §26 resource
   matrix, netgen hardening, shortest-path/ego/OQL increments, docs
   increments #110–#120) tidak mengubah path AGENT-UI/RESEARCH; diff
   terhadap base branch ini bersih untuk teritori tersebut.

### Keterbatasan yang tersisa (dinyatakan, bukan disembunyikan)

- Cakupan penuh master §26 `not-started` (fixture nyata, OpenAlex
  live network measurement, performa perangkat Android, baseline
  lintas-runner). Pengujian perangkat nyata di-skip atas arahan
  pengguna 2026-12-24.
- Fuzzing kontinu `not-started`.
- Konsumsi UI aktual & verifikasi runtime (AGENT-UI) — terbuka.
- Angka benchmark hanya valid untuk runner/commit yang diukur;
  tidak ada SLO universal.

### Disposisi increment ini

- Baru: `docs/core-final-report.md` (§30.2), bagian audit ini.
- `CHANGELOG.md`: entri `[Unreleased]` mencatat dokumen audit/laporan.
- Status Board `#2`: diperbarui (kontrak 1.12.0, HEAD `cd700b7`,
  release, run CI HEAD, blocker perangkat di-skip).
- Issue `#12`, `#14`: ditutup dengan bukti. Issue `#4`: tetap terbuka.
- Tidak ada perubahan kode, API publik, envelope, `CONTRACT_VERSION`,
  atau kontrak; tidak ada tag/release baru.

## Validasi analitik §22 — increment 2027-01-01

Arahan pengguna: lanjut total dan mandiri. Increment ini menutup jurang
unit test analitik pada master §22.2/§22.3/§22.4 di `bibsna-algo`
(tanpa menyentuh kontrak/API):

- Fixture baru (dengan nilai bentuk tertutup): directed path
  `a→b→c→d` (degree Out/In/Total, betweenness 2.0 → 1/3 ternormalisasi,
  harmonic 11/6, SCC = 4, WCC = 1, reciprocity 0.0, `largest_wcc_ratio`
  = 1.0); branching DAG `a→{b,c}→d` (betweenness b = c = 0.5; harmonic
  source 2.5); directed 3-cycle (betweenness 1.0, harmonic 1.5,
  SCC = 1); reciprocity 1.0/2/3-undefined (empty arc set →
  `MetricStatus::Undefined`); dua komponen `{a-b}`+`{c-d}` (closeness
  WF 1/3, harmonic 1.0, WCC = 2, ratio 0.5).
- Approximate vs exact betweenness (§22.4): path N = 60, exact =
  `i*(N-1-i)`; sampling 10/20/40 sumber seed 42; bitwise deterministik
  lintas-panggilan; Spearman rank correlation fixture ini ≥ 0.5
  (smoke bound fixture-spesifik, bukan ambang universal — master
  melarang satu nilai korelasi sebagai keberhasilan universal).
  Pencatatan metodologis di `docs/algorithms.md` §32.
- Gap tersisa (dinyatakan): **Florentine Families** tidak ditanamkan
  — tidak ada nilai referensi tepercaya offline untuk validasi;
  **graf signed** tidak didukung; fixture parser tetap berbasis unit
  test deterministis (bukan perbandingan ke sistem referensi eksternal
  secara langsung).
- Tidak ada public API, envelope, `CONTRACT_VERSION`, UI, atau
  research change; validasi berjalan di CI (`ci-rust`).


## Validasi analitik §22 (lanjutan) — increment 2027-01-01

Lanjutan increment §22 di `bibsna-algo` (tests only; tanpa
public API, envelope, atau `CONTRACT_VERSION`):

- Fixture bentuk tertutup tambahan: star K_{1,5} (degree 5/1;
  betweenness 10 → 1.0 ternormalisasi; harmonic 5/3; closeness WF
  1.0/5/9; diameter 2; transitivity 0.0; density 1/3; 2-core kosong;
  PageRank titik tetap eksak pusat ≈ 0.4730 / daun ≈ 0.1054; Burt
  constraint 1/5 vs 1.0; effective size 5 vs 1), K_5 (degree 4;
  betweenness 0; harmonic 4.0; closeness 1.0; density 1.0;
  transitivity 1.0; diameter 1; k-core 4; PageRank/eigenvector
  seragam; constraint 49/64), C_5 (degree 2; betweenness 1.0;
  harmonic 3.0; closeness WF 2/3; k-core 2; PageRank/eigenvector
  seragam), dan graf tertimbang (segitiga a-b 1.0, b-c 1.0, a-c 3.0:
  betweenness tertimbang b = 1.0 vs 0.0 jalur tak tertimbang; PageRank
  path tertimbang titik tetap eksak a ≈ 0.3257, b ≈ 0.4865, c ≈ 0.1878;
  bobot negatif → `AlgoError::InvalidWeight`).
- Determinism master §22.5 ditutup untuk Leiden
  (`leiden_determinism_same_seed`, assignment identik lintas run) dan
  VOS layout (`vos_mapping_is_deterministic_same_seed`, koordinat
  identik lintas run).
- Nilai betweenness diverifikasi terhadap oracle Brandes independen
  (Python, sesi ini) sebelum fixture ditulis; PageRank dihitung dari
  fixed point iterasi yang identik dengan implementasi (diverifikasi
  numerik), eigenvector hanya untuk graf non-bipartite yang konvergen.
- Tidak ada public API, envelope, `CONTRACT_VERSION`, UI, atau
  research change; validasi berjalan di CI (`ci-rust`).
- Gap tersisa tetap berlaku dari increment sebelumnya (Florentine
  Families — tidak ada nilai referensi offline; graf signed tidak
  didukung; §26 gate menyeluruh tetap `not-started`).
## Catatan identitas bot

Bootstrap `Cargo.lock` dan auto-format dalam workflow memakai
`github-actions[bot]` / `41898282+github-actions[bot]@users.noreply.github.com`
(master §2.3). Commit sesi ini juga memakai identitas yang sama sesuai mandat pengguna.
