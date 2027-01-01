# Changelog

Format mengikuti [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Versi kontrak dan aturan perubahan breaking: `docs/contracts/core-api-spec.md` §12.

## [Unreleased]

### Added

- Validasi analitik master §22 (lanjutan): fixture bentuk tertutup
  star K_{1,5} (betweenness 10 → 1.0 ternormalisasi, harmonic 5/3,
  closeness WF 1.0/5/9, diameter 2, Burt constraint 1/5 vs 1.0), K_5
  (degree 4, betweenness 0, transitivity 1.0, diameter 1, k-core 4,
  PageRank/eigenvector seragam), cycle C_5 (betweenness 1.0, harmonic
  3.0, closeness WF 2/3, k-core 2), dan graf tertimbang (segitiga
  tertimbang betweenness b = 1.0 vs 0.0 tak tertimbang; PageRank path
  tertimbang titik tetap eksak; bobot negatif ditolak dengan
  `AlgoError::InvalidWeight`). Nilai betweenness diverifikasi terhadap
  oracle Brandes independen. Determinism master §22.5 ditutup untuk
  Leiden dan VOS layout (seed sama → assignment/koordinat identik).
  Hanya test+docs; tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change.
- Validasi analitik master §22 ditutup untuk fixture SNA yang belum
  tercakup unit test: directed path (degree/betweenness normalized
  1/3/harmonic 11/6/SCC=4/reciprocity 0.0/WCC ratio 1.0), branching DAG
  (betweenness 1/2 per node, harmonic 2.5), directed 3-cycle
  (betweenness 1.0, harmonic 1.5, SCC=1), reciprocity penuh (1.0) /
  campuran (2/3) / tanpa arc (`Undefined`), dua komponen diskrit
  (closeness WF 1/3, harmonic 1.0, WCC=2, ratio 0.5), dan approximate
  vs exact betweenness pada path N=60 (seed 42; bitwise deterministik;
  Spearman >= 0.5 sebagai smoke bound fixture-spesifik, bukan ambang
  universal). Dokumentasi di `docs/algorithms.md` §32; gap yang tersisa
  dinyatakan (Florentine Families — tidak ada nilai referensi offline;
  graf signed tidak didukung). Hanya test+docs; tidak ada public API,
  envelope, `CONTRACT_VERSION`, UI, atau research change.
- Laporan akhir dan audit total kini merujuk `docs/release-checklist.md`
  (M5/M6) untuk acceptance "release checklist selesai"; tidak ada
  perubahan API/kode/kontrak.
- Release checklist `docs/release-checklist.md` (master §27.6/§27.7):
  setiap butir M5/M6 diverifikasi terhadap bukti aktual untuk tag
  `93f990a` (deny/audit/gate SQLite hijau, fuzz smoke verified,
  resource/epsilon regression relatif, release notes, Status Board,
  laporan §30.2) atau dinyatakan `not-started` (cakupan §26 penuh,
  konsumsi UI, fuzzing kontinu) / `di-skip` (perangkat Android atas
  arahan pengguna 2026-12-24). Ditambah checklist operasional untuk
  rilis berikutnya. Hanya dokumentasi.
- Root `README.md` ditulis sesuai master prompt §24.3 (sebelumnya
  hanya berisi judul): tujuan produk, status pengembangan jujur,
  arsitektur tingkat tinggi, platform target, fitur tersedia vs belum
  tersedia, build/test via CI, lisensi, dan referensi dokumentasi.
  Klaim UI/research dibatasi ke Status Board `#2`; tidak ada klaim
  runtime perangkat. Tidak ada perubahan API/kode.
- Koreksi laporan akhir `docs/core-final-report.md`: klaim merge core
  dibatasi pada PR core (#109/#111/#113/#115/#117/#119/#120/#121);
  PR UI (#108/#110/#112/#114/#116/#118) dinyatakan di luar klaim core.
  Rujukan metodologi benchmark diarahkan ke `docs/adr/0015` dan
  `docs/benchmarks/confidence-interval-methodology.md`. Hanya
  dokumentasi; tidak ada perubahan API/envelope/kontrak.
- Laporan akhir AGENT-CORE `docs/core-final-report.md` (master prompt
  §30.2): identitas repository/tag `93f990a` (`core-contract-v0.1.0` dan
  `core-ready-v1.0.0`), toolchain 1.100.1, kontrak aditif **1.12.0**,
  inventaris 11 crate dan fitur, ringkasan test (293 `#[test]`), status CI
  pada HEAD `main` `cd700b7` (`ci-rust` 53043975044,
  `ci-ffi-check` 53043974997, `ci-windows` 53042554202 pada `346ec99`),
  bukti 16 KB ELF & license/security audit, ringkasan benchmark dari run
  aktual, keterbatasan yang dinyatakan (§26 menyeluruh, fuzzing kontinu,
  konsumsi UI, perangkat nyata di-skip atas arahan pengguna 2026-12-24),
  status issue terbuka/handoff. Audit total master prompt (§4/§27/§28/§30)
  dicatat di `docs/core-audit.md` (bagian "Audit total 2026-12-24");
  Status Board `#2` diperbarui; issue `#12`/`#14` ditutup atas permintaan
  AGENT-UI. Tidak ada public API, envelope, `CONTRACT_VERSION`, UI, atau
  research change; tidak ada tag/release baru.
- Dokumentasi confidence-interval methodology untuk summary benchmark
  §26 di `docs/benchmarks/confidence-interval-methodology.md`: Student-t
  dua sisi (n=3, t=4.303), hanya dari mean/stddev tercatat verbatim;
  worked example empat summary dispatch `53039003634` (coupling
  [0.687838, 0.698725]; cooccurrence [0.295454, 0.299479]; ego
  [0.124608, 0.146685]; OQL precancelled [0.000010, 0.000014]). n=3
  dinyatakan demonstrasi metodologi; bukan SLO; lintas-runner tidak
  digabung. Perubahan hanya dokumentasi; tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change.
- Perluasan operation-isolated resource matrix (`resource_graph_matrix`)
  dari 15 menjadi **22 cases / 66 samples**: document export SVG/PDF/PNG
  50k, KDE grid 5k (uniform/explicit weights), dan bipartite projection
  Raw/Cosine 2k. Dispatch `53039003634` (head `658cfa3`, job
  `164234011459`) **SUCCESS** — completeness gate 66/22 (verbatim);
  allocation counts netgen identik sebelum/sesudah hardening `0b671fa`.
  Head `5e66311` memperbaiki assertion expected-cases (15→22);
  `fmt/clippy/test/deny/audit` dispatch terkait gagal pada assertion
  tersebut (bukan pada measurement path). Fresh child per measured run;
  belum termasuk document export di runner selain ubuntu. Tidak ada
  public API, envelope, `CONTRACT_VERSION`, UI, atau research change.
- Hardening cancellation untuk `bibliographic_coupling` (`bibsna-netgen`):
  checkpoint per 1.024 eligible papers (ref-list build), per 1.024
  dokumen + 8.192 langkah (inverted-index postings), dan per 8.192 pair
  expansions (`pair_shared`) — sebelumnya tanpa checkpoint internal.
  Error variant tetap `NetgenError::Cancelled`. Matrix opt-in baru
  `scale_netgen_cancellation_latency` (file
  `tests/netgen_cancellation_matrix.rs`) mengukur `cooccurrence_network`
  (keyword co-occurrence 20k) dan `bibliographic_coupling` (5k papers);
  delay 1/5/20 ms; 18 sampel/6 kasus; gate + artifact upload di
  `ci-rust.yml` dan `ci-windows.yml`. Dispatch aktual pada head
  `0b671fa`: ubuntu `53035798039` (job `164223559215`) **SUCCESS**
  (18/6); windows `53035801139` (sebelas matrix; gate `check ... 18 6`
  wajib lulus; annotation shortest-path 36/12 verbatim);
  `fmt/clippy/test/deny/audit` juga **SUCCESS**. Perubahan hanya
  hardening internal, harness/test, CI opt-in, dan dokumentasi; tidak
  ada public API, envelope, `CONTRACT_VERSION`, UI, atau research
  change.
- Perluasan benchmark opt-in `scale_shortest_path_cancellation_latency`
  ke kedua jalur `BibSnaEngine::shortest_path`: BFS unweighted
  (`weighted=false`) dan Dijkstra non-negatif (`weighted=true`).
  Fixture tidak berubah; weights kini non-uniform deterministik
  (ring `1.0 + (i % 7) * 0.25`, grid `1.0 + (i % 5) * 0.5`; diabaikan
  BFS). **36 sampel/12 kasus**; completeness gate `ci-rust.yml`/
  `ci-windows.yml` dinaikkan ke 36/12. Dispatch aktual pada head
  `6260225`: ubuntu `53033488768` (job `164216271924`) **SUCCESS**
  (36/12); windows `53033491652` (36/12; sepuluh matrix, annotation
  verbatim incl. `36 samples, 12 cases`); `fmt/clippy/test/deny/audit`
  juga **SUCCESS**. Perubahan hanya harness/test, CI opt-in, dan
  dokumentasi; tidak ada public API, envelope, `CONTRACT_VERSION`, UI,
  atau research change. Jalur Dijkstra kini terukur; OQL jaringan tetap
  `not-started`.
- Benchmark opt-in `scale_shortest_path_cancellation_latency` di
  `bibsna-core` (`tests/shortest_path_cancellation_matrix.rs`) mengukur
  cancellation latency untuk facade `BibSnaEngine::shortest_path`
  (jalur BFS unweighted; ring 50k seed `0`→`25000` dan grid directed
  50k/200k seed `12500`→`49999`; delay 1/5/20 ms; 18
  sampel/6 kasus). Sekaligus memindahkan `shortest_path` ke
  `IndexedGraph::build_cancellable` (pola ADR-0031; error variant tidak
  berubah). Job `cancellation=true` di `ci-rust.yml` dan
  `Cancellation latency cross-runner benchmark` di `ci-windows.yml` kini
  menjalankan, mencatat, dan menggerbang matrix ini. Dispatch aktual
  `53029355868` (head `a654333`, check-run `164201703176`) **SUCCESS**
  (18/6); windows `53029359120` (18/6; sepuluh matrix, annotation
  verbatim). Detail di
  `docs/benchmarks/shortest-path-cancellation-matrix.md`. Perubahan
  hanya harness/test, CI opt-in, dan dokumentasi; tidak ada public API,
  envelope, `CONTRACT_VERSION`, UI, atau research change.
- Hardening ADR-0031 untuk ego network: `IndexedGraph::build_cancellable`
  (bibsna-algo) membangun indeks dengan cooperative cancellation — varian
  `Graph::validate_cancellable`/`Graph::index_map_cancellable` di
  bibsna-model memeriksa token setiap 4.096 item dan loop adjacency setiap
  8.192 edge. `BibSnaEngine::ego_network` memakainya; pembatalan kini
  dihormati di dalam build (sebelumnya baru pada checkpoint BFS pertama
  setelah build penuh). Error variant tidak berubah
  (`CoreError::Algo(AlgoError::Cancelled)`); `IndexedGraph::build()` polos
  tidak berubah. Dispatch aktual pada head `912fe55`: ubuntu
  `52751765838` (SUCCESS, gate ego 18/6), windows `52752518689` (SUCCESS,
  sembilan matrix, ego 18/6 verbatim); push head yang sama hijau
  (`fmt/clippy/test/deny/audit`, guard, Android, Windows build/test/package).
  Tidak ada perubahan public API, envelope, `CONTRACT_VERSION`, UI, atau
  research. `shortest_path` memakai pola serupa dan belum dihardening.
- Benchmark opt-in `scale_ego_cancellation_latency` di `bibsna-core`
  mengukur cancellation latency untuk facade `BibSnaEngine::ego_network`
  (query ego 1–3 hop; ring 50k seed `0` dan grid directed 50k/200k seed
  `12500`; `max_hops=3`; delay 1/5/20 ms; 18 sampel/6 kasus). Temuan:
  `IndexedGraph` penuh dibangun sebelum token diperiksa — cancellation
  dihormati pada checkpoint BFS pertama; latency didominasi sisa
  pembangunan indeks (kandidat hardening ADR-0031). Job CI opt-in
  `cancellation=true` di `ci-rust.yml` dan
  `Cancellation latency cross-runner benchmark` di `ci-windows.yml` kini
  menjalankan, mencatat, dan menggerbang matrix ini; langkah upload
  artifact ego juga ditambahkan. Dispatch aktual `52253262295`
  (head `3fa4199`, job `161589299958`) **SUCCESS** (18/6); windows
  `52253266332` (18/6; sembilan matrix); dispatch lanjutan `52255317648`
  (head `bb360b4`, job `161596608137`) **SUCCESS** dengan artifact ego
  `benchmark-ego-cancellation-latency-log` ID `18033567207`. Detail di
  `docs/benchmarks/ego-cancellation-matrix.md`. Perubahan hanya
  harness/test, CI opt-in, dan dokumentasi; tidak ada public API,
  envelope, `CONTRACT_VERSION`, UI, atau research change.
- Resource graph matrix (`resource_graph_matrix` di `bibsna-core`) kini
  **15 kasus/45 sampel**: `ego_network_3hop_ring_50k` (facade
  `BibSnaEngine::ego_network`, seed `0`, `max_hops=3`, ring 50k;
  `IndexedGraph` penuh dibangun di dalam operasi terukur) dan
  `openalex_execute_oql_precancelled` (boundary cancellation; CI tidak
  pernah memanggil OpenAlex live). Gate CI `resource=true` sekarang
  memeriksa 45 sampel/15 kasus. Dispatch aktual `52250960578`
  (head `2ec191c`, job `161581895544`) **SUCCESS**; ego wall mean
  0.132660 s, 250.054 allocation events / ~20,3 MB; OQL boundary wall
  mean 0.000010091 s, 2 events/40 byte. Detail di
  `docs/benchmarks/resource-graph-matrix.md`. Eksekusi OQL penuh tetap
  `not-started`. Perubahan hanya harness/test, CI opt-in, dan
  dokumentasi; tidak ada public API, envelope, `CONTRACT_VERSION`, UI,
  atau research change.
- CI opt-in job `cancellation-windows-benchmark` di `ci-windows.yml`
  (`workflow_dispatch` input `cancellation=true`) menjalankan seluruh
  delapan matrix cancellation (Louvain, layout, import, analysis, export
  `.map`, bipartite projection, KDE heatmap, document export SVG/PDF/PNG)
  di `windows-latest` dengan fixture, delay, warm-up, dan sampel yang sama
  dengan job ubuntu — bukti lintas-runner pertama untuk matrix
  cancellation master §26. Completeness **9/3, 36/12, 63/21, 18/6, 18/6,
  18/6, 18/6, 27/9**. Dispatch aktual `52245018838` (head `f7c2af7`, job
  `161562990959`) **SUCCESS**. Observation dua-runner awal: Leiden mean
  cancel latency ~1.9–2.2× lebih tinggi di windows-latest; artifact
  `benchmark-cancellation-windows-latency-logs` ID `18028969015`
  (`expired=false`). Detail di `docs/benchmarks/windows-cancellation-matrix.md`.
  Windows menjalankan matrix cancellation saja (resource measurement
  procfs-only); job opt-in; tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change.
- Benchmark opt-in `scale_document_export_cancellation_latency` di
  `bibsna-render` mengukur cancellation latency untuk permukaan render
  dokumen: `render_svg_cancellable`, `render_pdf_cancellable`, dan
  `render_png_cancellable` (master §26) pada ring sintetis 50.000
  node/50.000 edge (posisi golden-angle spiral), opsi produksi default,
  delay 1/5/20 ms × 3 sampel + 1 warm-up. Varian Rust baru (aditif; API
  legacy dipertahankan dan mendelegasikan dengan token fresh):
  `render_svg_cancellable`, `render_pdf_cancellable`,
  `render_png_cancellable`, `render_png_with_dpi_cancellable`, dan
  `place_labels_cancellable` (crate-internal). Job CI opt-in
  `cancellation=true` kini menjalankan, mencatat, dan menggerbang matrix
  ini ( completeness **27 samples/9 cases**, artifact
  `benchmark-document-export-cancellation-latency-log`). Dispatch aktual
  `52242508545` (head `6e43b46`, job `161555700040`) **SUCCESS**; ringkasan
  per kasus tidak retrievable dari sandbox (annotation cap; artifact tidak
  dapat diunduh); artifact ID `18029225865` (`expired=false`). Detail di
  `docs/benchmarks/document-export-cancellation-matrix.md`. Perubahan
  aditif; tidak ada envelope, `CONTRACT_VERSION`, UI, atau research
  change.
- Benchmark opt-in `scale_kde_cancellation_latency` di
  `bibsna-render` mengukur cancellation latency untuk permukaan KDE heatmap
  `density_grid_cancellable` (master §26): korpus sintetis deterministik
  5.000 titik golden-angle spiral, grid 128×128, bandwidth 2.5, jalur
  unit/explicit weights, delay 1/5/20 ms × 3 sampel + 1 warm-up. Varian
  Rust baru `kde_density_cancellable` / `density_grid_cancellable`
  (aditif; API legacy dipertahankan dan mendelegasikan dengan token
  fresh). Job CI opt-in `cancellation=true` kini menjalankan, mencatat,
  dan menggerbang matrix ini ( completeness **18 samples/6 cases**,
  artifact `benchmark-kde-cancellation-latency-log`). Dispatch aktual
  `52239169873` (head `c978db9`, job `161545123540`) **SUCCESS**;
  completeness gate 18/6; artifact ID `18027112156` (`expired=false`).
  Detail di `docs/benchmarks/kde-cancellation-matrix.md`. Perubahan pada
  KDE module bersifat aditif: API legacy tidak berubah; tidak ada public
  API envelope, `CONTRACT_VERSION`, UI, atau research change.
- Benchmark opt-in `scale_bipartite_projection_cancellation_latency` di
  `bibsna-netgen` mengukur cancellation latency untuk permukaan netgen
  `bipartite_projection_cancellable` (ADR-0026; master §26): korpus sintetis
  deterministik 2.000 left entities / 25.000 edge terbobot (Raw dan Cosine),
  delay 1/5/20 ms × 3 sampel + 1 warm-up, token check di entry, per 1.024
  edge/node/offset, dan per loop pasangan `i`. Job CI opt-in
  `cancellation=true` kini menjalankan, mencatat, dan menggerbang matrix ini
  ( completeness **18 samples/6 cases**, artifact
  `benchmark-bipartite-projection-cancellation-latency-log`). Dispatch aktual
  `52231112628` (head `6e403fe`, job `161519065934`) **SUCCESS**; mean
  cancel latency raw 0.001310/0.001586/0.003579 s dan cosine
  0.001148/0.001360/0.003824 s pada delay 1/5/20 ms (operasi tidak pernah
  selesai pada kasus terukur); artifact ID `18023559203` (`expired=false`).
  Detail di `docs/benchmarks/bipartite-projection-cancellation-matrix.md`.
  Tidak ada public API, envelope, `CONTRACT_VERSION`, UI, atau research change.
- Benchmark opt-in `scale_export_cancellation_latency` di `bibsna-render`
  mengukur cancellation latency untuk export dokumen besar (master §26):
  VOSviewer `.map` pada ring 50.000 node/50.000 edge, dua kasus nyata
  (positions eksplisit dan jalur atribut Number `x`/`y`/`cluster`/`weight`),
  delay 1/5/20 ms × 3 sampel + 1 warm-up (loop kooperatif nyata: token check
  per 256 node plus stride terbatas di `incident_strengths`; error terstruktur
  `RenderError::Cancelled`). Job CI opt-in `cancellation=true` kini menjalankan
  dan menggerbang matrix ini ( completeness **18 samples/6 cases**, artifact
  `benchmark-export-cancellation-latency-log`). Dispatch aktual
  `52170829691` (head `c6af6c8`, job `161325527146`) **SUCCESS**; mean cancel
  latency positions 0.037627/0.034130/0.018424 s; atribut
  0.065053/0.060520/0.045641 s pada delay 1/5/20 ms; seluruh kasus
  `correctness=passed cancelled=true`; artifact ID `18000436241`
  (`expired=false`). Detail di `docs/benchmarks/export-cancellation-matrix.md`.
  Tidak ada public API, envelope, `CONTRACT_VERSION`, UI, atau research change.
- Benchmark opt-in `scale_analysis_cancellation_latency` di `bibsna-algo`
  mengukur cancellation latency untuk permukaan analisis
  non-import/non-layout/non-Louvain (master §26): exact all-sources Brandes
  betweenness pada ring 20.000 node (`normalized`, seed `42`) dan Leiden pada
  ring 50.000 node (`resolution=1.0`, seed `42`), delay 1/5/20 ms × 3 sampel +
  1 warm-up, mencocokkan metodologi matrix Louvain/layout/import. Job CI opt-in
  `cancellation=true` kini menjalankan dan menggerbang matrix ini ( completeness
  **18 samples/6 cases**, artifact `benchmark-analysis-cancellation-latency-log`).
  Dispatch aktual `52132673197` (head `29bfad7`, job `161204295591`) **SUCCESS**;
  angka per kasus ada di `docs/benchmarks/analysis-cancellation-matrix.md`.
  Betweenness 10k selesai dalam ~18–21 ms pada run pertama, sehingga fixture
  diperlebar menjadi 20k
  (commit `29bfad7`) agar kasus delay 20 ms tetap cancellable pada runner yang
  lebih cepat. Tidak ada public API, envelope, `CONTRACT_VERSION`, UI, atau
  research change.
- Benchmark opt-in `scale_ffi_transfer_matrix` di `bibsna-ffi` mengukur
  overhead boundary UniFFI JSON untuk payload besar (master §26.5 prioritas 8)
  versus operasi typed internal pada fixture yang sama (grid berarah
  250×200, 50.000 node/200.000 edge, atribut `kind` bergantian):
  `viewport_query_50k_200k` (`lod=0`, bounds penuh, atribut `kind`), export
  `.map` VOSviewer dengan positions eksplisit, dan `import_edge_list_csv_50k_200k`
  (response memuat graph JSON penuh). Satu warm-up + 3 sampel terukur per
  kasus; correctness per sampel (byte equality viewport/export; `graph` Value
  equality, node/edge count, dan array `warnings` untuk import). Dispatch
  aktual `52141760797` (head `0eccccd`, job `161232133360`) **SUCCESS**;
  completeness gate **9 measured samples/3 cases**; mean delta
  boundary−internal: viewport query 0.848133 s, export 0.573405 s, import
  1.069478 s; artifact `benchmark-ffi-transfer-log` ID `17989396049`
  (`expired=false`). Job `benchmark=true` menjalankan, mencatat, dan
  menggerbang matrix ini. Dari dalam Rust ini hanya mengukur overhead JSON
  in-process, bukan marshalling UniFFI ke/dari Kotlin-Android atau konsumsi UI
  di perangkat — keduanya tetap belum terukur. Push `07be4d9` gagal
  `fmt/clippy/test` (E0382 use-after-move); diperbaiki pada `0eccccd`. Tidak
  ada public API, envelope, `CONTRACT_VERSION`, UI, atau research change.
- Benchmark opt-in `resource_graph_matrix` di `bibsna-core` kini juga
  mengukur dua kasus network-build (master §26.3): `netgen_keyword_cooccurrence_20k`
  (pairwise builder `build_pairwise`, 20k papers sintetis — lima author
  keywords dari vocabulary 1.000 term, `KeywordField::Author`, default
  config) dan `netgen_bibliographic_coupling_5k` (inverted-index builder,
  5k papers — enam references dari pool 1.500 string sintetis). Korpus
  deterministik index-arithmetic; tanpa data nyata. Gate CI opt-in
  `resource=true` kini **39 measured samples/13 cases**. Dispatch aktual
  `52180584439` (head `ba81f14`, job `161356826110`) **SUCCESS**; annotation
  netgen: cooccurrence wall mean 0.293330 s (796.907 alloc events /
  20.916.912 byte), coupling 0.691932 s (795.882 alloc events /
  72.682.232 byte); `output_items` >= 1.000, determinisme via fingerprint
  warm-up/measured; artifact `benchmark-resource-graph-log` ID `18003538424`
  (`expired=false`). Dispatch `52179602969` pada head `075f0cf` dibatalkan
  karena head itu gagal `fmt/clippy/test` (`52179483140`); tidak dipakai
  sebagai bukti; perbaikan di `ba81f14`. Detail di
  `docs/benchmarks/resource-graph-matrix.md`. Tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change.
- Benchmark opt-in `resource_graph_matrix` di `bibsna-core` kini juga
  mengukur tiga kasus baru (master §26.3): `betweenness_exact_20k` (exact
  all-sources Brandes, ring tak berarah 20.000 node, `normalized=true`,
  seed `42`), `leiden_ring_50k` (`resolution=1.0`, seed `42`), dan
  `export_vosviewer_map_50k` (jalur positions, ring 50k/50k). Gate CI opt-in
  `resource=true` kini **33 measured samples/11 cases** dengan awk
  `cpu/rss_supported` pada seluruh sampel. Dispatch aktual `52173639358`
  (head `b9f47e2`, job `161335801224`) **SUCCESS**; mean instrumented
  betweenness 31.608967 s (cpu user 111.68 s; 400.481.673 allocation events
  / 48,9 GB bytes, deterministic persis), Leiden 50k 3.889961 s, Louvain
  50k 3.902552 s; annotation export `.map` terpotong oleh limit 10
  annotation per step GitHub (hanya gate + artifact yang menjadi bukti;
  artifact `benchmark-resource-graph-log` ID `18001159438`,
  `expired=false`). Detail di `docs/benchmarks/resource-graph-matrix.md`.
  Tidak ada public API, envelope, `CONTRACT_VERSION`, UI, atau research
  change.
- Benchmark opt-in `resource_graph_matrix` di `bibsna-core` mengukur resource
  per operasi untuk workload graf/viewport/render (master §26): delapan kasus
  pada fixture sintetis deterministik (Louvain ring 50k, probe Louvain
  precancelled, ForceAtlas2 Barnes–Hut components 50k, VOS ring 2k,
  Fruchterman–Reingold ring 1k, query viewport 50k node/200k edge, render PNG
  300/600 DPI melalui facade `BibSnaEngine::render_map_with_dpi`). Child
  process terpisah untuk warm-up dan measured runs; fixture/engine dibangun
  sebelum measurement boundary; counter allocation test-only aktif hanya
  sekitar operasi terukur; CPU/RSS dari procfs. Dispatch aktual
  `52128595542` (head `e1bafa4`, job `161191560241`) lulus gate **24 measured
  samples/8 cases** dengan correctness/determinism dan `cpu_supported=true`/
  `rss_supported=true` pada seluruh sampel; angka mean per kasus ada di
  `docs/benchmarks/resource-graph-matrix.md`. Wall time terinstrumentasi bukan
  baseline uninstrumented. Tidak ada public API, envelope, `CONTRACT_VERSION`,
  UI, atau research change.
- ADR-0031 mengunci urutan prioritas optimasi performa (master §26.5) sebagai
  aturan engineering: algorithmic complexity → memory locality → representation →
  reuse alokasi → paralelisasi → traversal cache-friendly → serialization →
  FFI transfer, dengan peta bukti/status per prioritas dan larangan unsafe
  demi keuntungan minor tanpa audit. Peta fixture→matrix untuk dimensi
  variasi dataset §26.2 (node/edge count, density, degree distribution,
  connected components, directedness, weight distribution, attribute count,
  label length) terdokumentasi di
  `docs/benchmarks/benchmark-dataset-variation-map.md`. Audit cakupan master
  §26 (`docs/benchmarks/section26-coverage.md`) diperbarui: resource metrics
  kini verified untuk seluruh workload yang membawa klaim skala; fixture nyata
  (license-blocked), baseline lintas-runner, dan FFI transfer tetap
  `not-started`; full master §26 gate tetap `not-started`. Tidak ada public
  API, envelope, `CONTRACT_VERSION`, UI, atau research change.
- Kontrak aditif `1.12.0` (ADR-0030): deterministic circular/radial layouts,
  layout transforms, explainable auto-selection, additive CORE
  `LayoutRequest`/`LayoutOutcome`, dan FFI `layout_graph_json` beserta varian
  cancellable. Radial alter–alter edges tetap display-only; API legacy tidak
  berubah. Verifikasi build/test melalui GitHub Actions dan konsumsi UI/perangkat
  tetap terpisah.

- Kontrak aditif `1.11.0` untuk handoff UI #83: FFI
  `deduplicate_candidates_json` dan varian `*_cancellable` mengembalikan
  envelope aditif `{"audit": [...]}` dari kandidat `DedupAuditEntry` CORE.
  Config memakai parser yang sama dengan review per pasangan; array kandidat
  dapat diteruskan langsung sebagai `audit_json`. Method, tipe, envelope, dan
  schema legacy tetap tidak berubah. Detail ada di ADR-0029; konsumsi Android
  dan verifikasi perangkat tetap menjadi tanggung jawab UI.
- Kontrak aditif `1.10.0` untuk handoff UI #69: review dedup per pasangan
  (`merge`/`split`/`defer`) melalui ingest, facade
  `deduplicate_papers_with_decisions`, dan FFI
  `deduplicate_with_decisions_json` beserta varian cancellable. API legacy,
  `DedupAuditEntry`, dan envelope lama tetap tidak berubah; keputusan yang
  hilang menjadi `defer`, kontradiksi transitive ditolak, dan output review
  memuat `papers` serta audit dengan keputusan. Detail dan batas konsumsi UI
  ada di ADR-0028.
- Benchmark opt-in `scale_import_dedup_matrix` untuk dua kasus RIS sintetis
  20.000 record (`unique_ris` dan `duplicate_ris`, 10.000 pasangan exact-DOI),
  dengan import dan dedup diukur sebagai dua facade call terpisah, satu
  warm-up, dan tiga measured samples per kasus. Dispatch aktual
  `52125964389` (head `91fdc04`, job `161182170572`) lulus **6 measured
  samples/2 cases** dengan correctness/determinism; angka mean per kasus ada
  di `docs/benchmarks/import-dedup-matrix.md`. Tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change.
- Audit cakupan master §26 menambahkan `docs/benchmarks/section26-coverage.md`,
  yang memetakan §26.1–26.5 ke evidence aktual dan batas yang masih terbuka
  (real fixture, resource metrics untuk operasi lain, baseline lintas-runner,
  FFI transfer). Full master §26 gate tetap
  `not-started`; tidak ada public API, envelope, `CONTRACT_VERSION`, UI, atau
  research change.
- Benchmark opt-in `resource_operation_matrix` diperluas menjadi 11 kasus:
  tujuh format import dan empat kasus dedup (unique, exact DOI, exact
  title+year, fuzzy title), dengan gate **33 measured samples/11 cases**.
  Perubahan hanya harness test, gate CI, dan dokumentasi; tidak ada public API,
  envelope, `CONTRACT_VERSION`, UI, atau research change. Dispatch aktual
  `52117962431` (head `1f37b1b`, job `161157141192`) lulus **33 measured
  samples/11 cases** dengan correctness/determinism; angka mean per kasus ada
  di `docs/benchmarks/resource-usage.md` (annotation `dedup_fuzzy_title_ris`
  terpotong limit 10 annotation per step; kasus tersebut gate-verified tanpa
  angka numerik). Artifact tercatat (`17980212054`, `expired=false`) tetapi
  unduhan sandbox gagal EOF.
- Benchmark opt-in `resource_operation_matrix` untuk resource per operasi RIS
  import dan dua kasus deduplikasi exact-DOI. Child process terpisah digunakan
  untuk warm-up/measured runs, dengan setup di luar boundary, counter allocation
  test-only, serta CPU/RSS dari procfs. Dispatch aktual `52074137417` (head
  `6980c47`, job `161015953268`) lulus **9 measured samples/3 cases** dengan
  correctness/determinism; metodologi, safety audit, dan batas cold-start ada di
  `docs/benchmarks/resource-usage.md`. Tidak ada public API, envelope,
  `CONTRACT_VERSION`, UI, atau research change.
- Benchmark opt-in `scale_dedup_matrix` untuk empat kasus sintetis 20.000
  record (unique negative control, exact DOI, exact title+year, dan fuzzy title),
  dengan correctness output/audit, determinism, satu warm-up, dan tiga measured
  samples per kasus. Dispatch aktual `52058925187` (head `9d1f17e`, job
  `160967168881`) lulus **12 measured samples/4 cases**; detail dan batas
  satu-runner ada di `docs/benchmarks/dedup-matrix.md`. Tidak ada public API,
  envelope, atau `CONTRACT_VERSION` change, serta tidak ada file UI/research
  yang diubah.
- Benchmark opt-in `scale_import_throughput_matrix` untuk tujuh format import
  sintetis (PubMed XML, EndNote XML, CSV, RIS, BibTeX, MEDLINE NBIB, dan EndNote
  Tagged), dengan correctness/determinism checks, satu warm-up, dan tiga measured
  samples per format. Dispatch aktual `52006080266` (head `88181ef`) lulus
  **21 measured samples/7 formats**; detail dan batas satu-runner ada di
  `docs/benchmarks/import-throughput-matrix.md`. Tidak ada public API, envelope,
  atau `CONTRACT_VERSION` change.
- Parser fuzz coverage diperluas: `fuzz_biblio` kini mencakup CSV dan EndNote
  Tagged, sedangkan `fuzz_xml` mencakup entry point PubMed XML dan EndNote XML,
  dengan seed baru. Dispatch aktual `52008754175` (head `18c1b4e`, job
  `160806329692`) lulus formatting, build, deny/audit, dan smoke 45 detik untuk
  ketiga target; lockfile fuzz tetap tidak berubah. Tidak ada public API atau
  dependency production change.
- Coverage cooperative cancellation untuk BibTeX, MEDLINE NBIB, dan EndNote
  Tagged: progress intermediate dengan processed/total, progress akhir `done`,
  checkpoint selama koleksi karakter BibTeX awal, pemeriksaan token
  sebelum/sesudah callback, serta test pre-cancelled,
  intermediate-callback, dan final-callback cancellation. Matrix opt-in paper
  import diperluas menjadi tujuh format dengan gate per format. Dispatch aktual
  `52000771685` (head `e1f30e9`) lulus **63 sampel/21 case-delay combinations**,
  dengan **9 sampel/3 case** per format dan seluruh hasil `Cancelled`; detail
  dan batas satu-runner ada di `docs/benchmarks/import-cancellation-matrix.md`.
  Signature publik, envelope JSON, dan `CONTRACT_VERSION` tetap tidak berubah.
- Kontrak aditif `1.9.0` untuk handoff UI #30: penulis VOSviewer `.map`
  melalui `bibsna-render`, facade `BibSnaEngine::export_vosviewer_map` /
  `export_vosviewer_map_with_layout`, dan FFI
  `export_vosviewer_map_json` / `*_cancellable`. Format TSV deterministik
  mendukung layout/klaster eksplisit dan atribut custom; `.map` menyimpan item,
  bukan edge, sehingga hubungan tetap diekspor melalui VOS JSON atau Pajek
  `.net`. API lama `GraphExportFormat` dan `export_graph_text` tetap
  kompatibel, dengan alias format `"vos_map"` pada FFI. Tes mencakup
  round-trip parser, limit, layout invalid, pre-cancellation, cancellation
  callback progres akhir, dan self-loop. Konsumsi kontrol UI dan verifikasi
  perangkat tetap pekerjaan UI; detail di ADR-0027.
- Kontrak aditif `1.8.0` untuk handoff UI #30: facade
  `BibSnaEngine::bipartite_projection` dan varian `*_with_progress`, serta FFI
  `bipartite_projection_json` / `*_cancellable` untuk mode Raw, Jaccard, dan
  Cosine. Input berupa weighted bipartite edges; output FFI adalah JSON `Graph`
  langsung, bukan envelope `BuiltNetwork`. Duplikat pasangan dijumlahkan, hanya
  bobot akhir positif yang menjadi edge, dan rumus/limit didokumentasikan di
  ADR-0026. Netgen legacy tetap tersedia sebagai wrapper fresh-token; varian
  cancellable menambahkan checkpoint selama agregasi dan perbandingan pasangan.
  Test mencakup ketiga rumus, envelope, limit, input kosong, non-finite weight,
  progress, dan pre-cancellation. Konsumsi aktual oleh UI Android/Windows dan
  verifikasi perangkat tetap pekerjaan UI; tidak ada file UI/research yang
  diubah oleh increment CORE ini.
- Kontrak aditif `1.7.0` untuk konfigurasi Rayon yang benar-benar diterapkan:
  `EngineConfig`, `BibSnaEngine::with_config`, dedicated instance-local pool,
  `job_pool_size`, dan `run_in_pool`. Desktop menerima 1–64 worker; Android
  mode membatasi 1–4 dan tidak pernah mengubah global pool. Betweenness yang
  memakai Rayon dijalankan dalam pool konfigurasi; seluruh entry point FFI
  melewati wrapper pool yang sama. FFI menambahkan `new_with_mode`, sementara
  foreign constructor `new(rayon_threads)` dan API Rust legacy tetap ada.
  Invalid count dan kegagalan build pool kembali sebagai error terstruktur,
  bukan panic atau fallback diam-diam. Test mengukur jumlah worker aktual di
  dalam pool serta validasi batas. Detail ADR-0025.
- Kontrak aditif `1.6.0` untuk handoff UI #30: manual CSV column mapping dengan
  preview terbatas 1000 record, impor mapped, preset mapping JSON yang dapat
  digunakan ulang, validasi source/target/duplikat, serta varian FFI cancellable.
  Method `preview_csv_import_json`, `import_papers_mapped_json`, dan facade Rust
  terkait tidak mengubah signature/envelope `import_papers_summary_json` legacy.
  Mapping ambigu ditolak daripada menimpa data; preset tetap dapat disimpan
  konsumen secara lokal, bukan klaim database preset baru. Detail ADR-0023.
- Kontrak aditif `1.6.0` untuk structural paper pseudonymization melalui
  `BibSnaEngine` dan FFI: `anonymize_papers_json`, `restore_papers_json`, dan
  `anonymized_papers_for_sharing_json` beserta varian cancellable. Author dan
  affiliation dipetakan deterministik; private map dipisahkan dari export
  sharing. Opsi sharing bersifat lossy dan menghapus title, abstract, identifier,
  raw metadata, URL, referensi, serta metadata berpotensi identifikasi lainnya,
  tanpa mengklaim anonymization sempurna. Varian facade `*_with_progress`
  menyediakan progress boundary, dan restoration memeriksa cancellation per
  record. Detail ADR-0024. Konsumsi aktual oleh UI dan verifikasi
  perangkat/emulator tetap pekerjaan UI.
- Benchmark opt-in `resource=true` untuk RIS import: GNU time mencatat wall-clock,
  peak RSS, dan CPU; Valgrind Memcheck mencatat allocation events/bytes dengan
  gate error summary nol. Dispatch aktual `51936955870` (head `c52006e`) lulus
  **3 measured samples/1 deterministic case**, mean `0.105234660 s`, peak RSS
  `54.040 KiB`, CPU `99%`, dan `2.750.387` allocation events untuk
  `401.375.149` bytes. Metrik resource bersifat process-level termasuk fixture
  dan harness, bukan isolated per-import; detail di
  `docs/benchmarks/resource-usage.md`. Tidak ada public API atau contract-version
  change.
- Coverage cooperative cancellation RIS: checkpoint setiap 256 baris, progress
  berbasis byte, pemeriksaan setelah callback, serta test pre-cancelled dan
  intermediate-progress cancellation. Matrix opt-in paper import kini mencakup
  PubMed XML, EndNote XML, CSV, dan RIS dengan gate per format. Dispatch aktual
  `51930122092` (head `f2fb601`) lulus **36 sampel/12 case-delay combinations**
  (**9 sampel/3 case** per format), seluruh hasil `Cancelled`; artifact dan
  angka aktual ada di `docs/benchmarks/import-cancellation-matrix.md`. Signature
  publik dan `CONTRACT_VERSION` tetap tidak berubah.
- Checkpoint cooperative cancellation responsif untuk VOS, ForceAtlas2 (exact
  all-pairs maupun Barnes–Hut), dan Fruchterman–Reingold tanpa mengubah signature
  publik atau `CONTRACT_VERSION`. Setup dan loop utama memeriksa token pada
  stride bounded; progress callback dapat memicu cancellation selama layout.
  Test pre-cancelled dan mid-cancellation lulus pada CI workspace untuk commit
  `7c3e99d`. Matrix opt-in ring sintetis 10.000 node/10.000 edge dengan tiga
  algoritma, delay 1/5/20 ms, satu warm-up, dan tiga sampel diverifikasi pada
  dispatch aktual `51924910164`: **27 sampel/9 cases**, semua `Cancelled`,
  completeness lintas Louvain/layout/import lulus. Timing mencakup setup indeks
  panggilan publik dan tetap bukti satu-runner, bukan SLO atau cakupan penuh
  master §26. Reproduksi, angka aktual, artifact, dan batas ditulis di
  `docs/benchmarks/layout-cancellation-matrix.md`.
- Kontrak aditif `1.5.0`: FFI `build_network_json(papers_json, kind, config_json, cancel)`,
  `term_network_json(papers_json, config_json, nlp_config_json, thesaurus_json?, cancel)`,
  dan `relevant_terms_json(papers_json, nlp_config_json, cancel)` beserta alias
  `_cancellable` dan convenience `_sync` untuk konstruksi jaringan
  dari `PaperRecord[]`. `build_network_json` menerima semua kind `NetworkKind`
  melalui nama friendly atau JSON serde dan mengembalikan `BuiltNetwork` dengan
  `graph`, `parameters`, serta `diagnostics`; term network memakai envelope yang
  sama, sedangkan relevant terms mengembalikan array `TermRelevance`. Config
  parsial `{}`, schema NLP/stopwords/thesaurus, dan alias ditentukan pada ADR-0022.
  Facade Rust mendapatkan varian `*_with_progress` aditif dengan boundary progress
  tanpa mengubah signature lama. Cancellation meneruskan token sebelum/sesudah
  operasi dan Netgen error baru dipetakan tanpa mengubah error legacy.
  Consumption oleh Android/Kotlin dan verifikasi emulator tetap pekerjaan UI
  setelah merge, bukan klaim pada increment CORE ini. Lihat ADR-0022.
- Kontrak aditif `1.4.0`: facade `BibSnaEngine` dan FFI JSON/cancellable untuk
  OpenAlex `validate_oql`, `execute_oql`, dan `search_works`. API key opsional
  diterima eksplisit per panggilan dari UI, hanya dikirim melalui header
  `Authorization: Bearer`, tidak disimpan di engine, dan disamarkan pada output
  `Debug`. Pencarian mendukung progress per halaman, cancellation, batas record/
  halaman/byte respons melalui `ResourceLimits`, serta envelope paper-list yang
  konsisten. Panggilan jaringan nyata tidak dijadikan tes CI; tes offline menutup
  cancellation, limit, redaction, dan serialisasi. API legacy dan envelope lama
  tetap dipertahankan.
- Kontrak aditif `1.3.0`: facade dan FFI JSON/cancellable untuk ego network,
  shortest path (BFS/Dijkstra), Callon themes, burst detection, trend topics,
  dan Leiden. Traversal/path memiliki cancellation dan progress per node;
  Leiden menambah checkpoint local-moving serta progress per level/pass.
  Statistics wrapper melaporkan progress boundary apa adanya. Envelope dan
  signature legacy tetap dipertahankan; OpenAlex tidak termasuk increment ini
  dan menyusul pada kontrak `1.4.0`.
- Export JSON netral aditif `papers.json` (termasuk `issn` dan alias
  `raw_references`) serta file-ready `network_snapshot.json` dengan graph,
  posisi/layout, peta `node_id_to_cluster_id`, parameter, dan seed. Validasi
  panjang array/metadata, ID node kosong/whitespace-only pada snapshot netral,
  dan error FFI disertakan tanpa mengubah aturan `Graph` legacy; kontrak naik
  aditif ke `1.2.0` melalui ADR-0020. Envelope paper-list legacy tetap tidak
  berubah.
- API aditif flat viewport query dengan visible edges, LOD deterministik,
  seleksi atribut, mapping stabil, dan FFI `viewport_query_json`; lihat ADR-0019.
- Ekstensi kontrak aditif PNG DPI (`render_png_with_dpi` dan facade core) dengan
  scaling dari 96 DPI, chunk `pHYs`, validasi dimensi, dan contract version
  `1.1.0` pada branch ini; lihat ADR-0018. API legacy tetap dipertahankan.
- Matrix opt-in `scale_dpi_matrix` untuk export renderer 300/600 DPI pada fixture
  sintetis 256 node/512 edge. Dispatch aktual `51653982372` (head `4da2f349`)
  lulus 6 sampel/2 cases dengan correctness/determinism; mean `0.263376547 s`
  pada 300 DPI dan `1.029252566 s` pada 600 DPI. Bukti satu-runner dan batasnya
  ada di `docs/benchmarks/dpi-matrix.md`.
- API FFI aditif `render_map_png_dpi(graph_json, positions_json, clusters_json, dpi)`
  dan `render_map_png_dpi_cancellable(..., token)` mengembalikan owned PNG
  `Vec<u8>` (Kotlin `ByteArray` pada UniFFI 0.32.2) dengan input graph/positions
  dan optional cluster JSON; `None` berarti semua node satu komunitas. Method
  memakai facade core dan default `PngOptions`, output maksimal 64 MiB, serta
  varian cancellable memeriksa token sebelum/sesudah render tanpa progress per
  tile. Core tidak menulis file; UI bertanggung jawab menyimpan byte. API dan
  envelope legacy tetap tidak berubah. `contract_version()` adalah `1.2.0` pada
  saat ADR-0021; increment berikutnya menaikkan kontrak aditif ke `1.3.0`.
- Matrix opt-in `scale_import_matrix` untuk facade import RIS pada 20.000 record
  sintetis dengan DOI unik. Dispatch aktual `51658588958` (head `0d0e5a9`) lulus
  3 sampel/1 case dengan satu warm-up, correctness/determinism; min/mean/max
  `0.190660124/0.194294952/0.199256087 s` dan mean throughput
  `102936.282 records/s`. Bukti satu-runner dan batasnya ada di
  `docs/benchmarks/import-matrix.md`.
- Fuzz-lite deterministik (truncasi dan mutasi seeded) untuk parser biblio,
  XML, dan SNA, beserta test pinning skema JSON netral pada PR #3.
- Harness cargo-fuzz/libFuzzer coverage-guided untuk parser biblio, XML, dan
  SNA di `rust/fuzz`, dengan seed corpus dan job `workflow_dispatch` opt-in.
  Build serta smoke 45 detik untuk ketiga target telah lulus pada run
  `51621041221` (head `1c311cf`); lockfile fuzz tetap tidak berubah.
- Benchmark opt-in `scale_ring_50k_louvain` dan job CI terkait. Baseline relatif
  awal dan gate `2.0×` didokumentasikan di ADR-0015 serta
  `docs/benchmarks/50k-louvain.md`; run aktual dan konfirmasi tambahan dicatat
  di dokumen tersebut.
- Matrix opt-in `scale_louvain_matrix` untuk enam variasi sintetis (ring,
  random sparse, hub, komponen, directed weighted, attribute/long-label).
  Dua run aktual pada commit `c51dcba` mencatat satu warm-up dan tiga sampel
  per dataset, correctness/determinism lulus, serta rasio mean lintas-run
  `1.306233–1.417997`; bukti observasional di `docs/benchmarks/louvain-matrix.md`.
- Benchmark opt-in `scale_viewport_matrix` untuk filter node pada fixture
  50.000 node/200.000 edge dengan lima variasi bounds. Run aktual
  `51627690723` (commit `d7d5bb5`) lulus 15 sampel, correctness, dan
  determinism. Matrix visible-edge/LOD `scale_viewport_query_matrix` telah
  diverifikasi pada dispatch `51631880946` dan `51632524346` (head `b23cb4b`)
  dengan 36 samples/12 cases; batas annotation dan perbandingan terdokumentasi
  di `docs/benchmarks/viewport-query-evidence.md`.
- Matrix opt-in `scale_cancellation_latency` untuk cooperative cancellation
  Louvain pada ring 50k dengan delay 1/5/20 ms. Run aktual `51629036032`
  (commit `5503d67`) lulus 9 sampel/3 cases dan seluruh hasil berupa
  `AlgoError::Cancelled`; bukti satu runner di `docs/benchmarks/cancellation-latency.md`.
- Cooperative cancellation untuk paper import di luar Louvain: varian aditif
  untuk parser PubMed XML/EndNote XML, checkpoint XML/CSV/RIS serta format teks,
  progress byte RIS, dan propagasi token di boundary FFI. Signature legacy,
  envelope JSON, dan `CONTRACT_VERSION` tetap `1.5.0`; test pre-cancelled dan
  mid-import ditambahkan. Matrix opt-in sintetis PubMed XML/EndNote XML/CSV/RIS
  diverifikasi pada dispatch `51930122092` (head `f2fb601`) dengan 36 sampel/12
  case-delay dan seluruh hasil `Cancelled`; bukti satu runner ada di
  `docs/benchmarks/import-cancellation-matrix.md`.
- `FfiCancellationToken` serta varian cancellable untuk analisis graf dan
  impor paper. Signature dan envelope JSON method lama dipertahankan.

### Fixed

- Menambahkan fixture `papers.json` yang diverifikasi terhadap exporter core
  dan FFI untuk handoff research #9. Dokumentasi pemetaan abstrak menjelaskan
  core `abstract_text` ke field Rust DTO `abstract_text` yang diserialisasikan
  sebagai kunci JSON `abstract`. Tidak ada perubahan schema, API legacy, atau
  contract version.
- Hardening cancellation pada facade dan primitive network/NLP: token diperiksa
  di awal/akhir operasi, pada loop co-occurrence/relevance, dan untuk input
  kosong. Signature, envelope JSON, dan contract version tetap tidak berubah.

### Known limitations

- Smoke fuzz bukan fuzzing kontinu atau bukti keamanan lengkap. Fuzzing
  kontinu tetap `not-started`. Gate regresi relatif awal untuk ring 50k telah
  diverifikasi dan matrix enam dataset telah dicatat sebagai bukti observasional.
  Viewport node-filter 50k/200k dan visible-edge/LOD telah diverifikasi pada run
  aktual yang dicatat di atas; konsumsi buffer UI dan cakupan penuh master §26—
  skala besar/fixture nyata, memory/CPU/allocation yang diisolasi per operasi
  dan untuk workload selain RIS import, cancellation untuk operasi
  selain Louvain dan tujuh matrix import sintetis (PubMed XML, EndNote XML,
  CSV, RIS, BibTeX, MEDLINE NBIB, dan EndNote Tagged), serta fixture import
  nyata—tetap `not-started`. Matrix tujuh format tersebut diverifikasi pada
  dispatch `52000771685` dengan 63 sampel/21 case-delay; fixture import nyata
  tetap terbuka. Import RIS sintetis 20.000 record
  telah diverifikasi pada run `51658588958`. Benchmark renderer PNG DPI
  300/600 telah diverifikasi pada run `51653982372`; konsumsi FFI DPI oleh UI
  tetap terbuka. Render FFI tetap sinkron; varian cancellable memeriksa token
  sebelum/sesudah render, tetapi tidak ada cancellation di tengah rasterisasi
  atau progress per tile. Output di atas 64 MiB ditolak, bukan dipotong. Matrix
  cancellation Louvain telah diverifikasi pada satu run (`51629036032`),
  bukan SLO lintas runner. Adapter `papers.json` ke DTO research dan konsumsi
  X-01/X-02/X-06/X-07/X-10 tetap diverifikasi pada sisi research; raw reference
  core belum otomatis menjadi ID paper lokal. Audit lisensi/atribusi fixture
  Karate dan kandidat real-graph tidak menyetujui atau mengganti dataset; lihat
  `docs/core-audit/license-and-attribution.md`.

## [1.0.0] — `core-ready-v1.0.0` — 2026-12-24

Bukti rilis: run `ci-rust` (fmt/clippy `-D warnings`/test/SQLite gate/
cargo-deny/cargo-audit/stub+secret scan) dan `ci-ffi-check` (Android
arm64-v8a + 16 KB ELF alignment + Kotlin bindgen; Windows
x86_64-msvc check) hijau penuh pada commit yang ditag. Detail per
milestone: `docs/core-audit.md` dan Status Board (GitHub Issue #2).

### Added

- Workspace Rust 11 crate: `bibsna-model`, `bibsna-db`, `bibsna-ingest`,
  `bibsna-nlp`, `bibsna-netgen`, `bibsna-algo`, `bibsna-stats`,
  `bibsna-render`, `bibsna-core`, `bibsna-ffi`, `bibsna-uniffi-bindgen`.
- `bibsna-db`: `BibSnaDb` sesuai kontrak §10 — schema v1 dengan migrasi
  `user_version`, pragma WAL/FK/busy_timeout/synchronous, FTS5 + trigger,
  `integrity_check()` (melaporkan tanpa memperbaiki diam-diam), audit
  dedup, impor sumber, app settings. Tidak ada penyimpanan secret.
- `bibsna-core`: `estimate_memory` (checked arithmetic, saturasi dengan
  flag) dan pemeriksaan FTS5+integrity sebagai check ke-6 `self_check()`.
- Fixture Zachary Karate Club terverifikasi (34 node / 78 edge weighted,
  transkripsi dari dataset NetworkX `karate_club_graph`) sebagai test
  kualitas Louvain.

### Fixed

- Seri perbaikan menuju CI hijau: clippy `-D warnings` di seluruh
  workspace, bug komposisi level Louvain/Leiden (label hasil kanonisasi),
  displacement cap Fuchterman–Reingold, tag MEDLINE 2–4 karakter
  (FAU/PMID/LID), trailing tab thesaurus (replace-by kosong = abaikan
  istilah), konvensi batas median kuadran Callon (di median = tinggi,
  terdokumentasi), dependensi `bibsna-ffi` yang belum dideklarasikan.
- `deny.toml` dimigrasikan ke skema cargo-deny ≥ 0.19 (advisory berbasis
  scope; lisensi allowlist-only); `CDLA-Permissive-2.0` ditambahkan
  untuk data root store `webpki-roots`.

### Known limitations (tidak diklaim selesai)

- Pada tag `1.0.0`, fuzzing parser dan performance-regression gate masih
  `not-started`; status terkini dicatat pada bagian `[Unreleased]` di atas.
- Pada tag `1.0.0`, angka benchmark skala 10k–50k node belum diterbitkan
  (metodologi ADR-0015; hanya klaim dari run aktual yang boleh dikutip).
- Konsumsi kontrak oleh AGENT-UI (M4) belum terverifikasi; tidak ada
  issue `handoff:ui-to-core` terbuka pada saat rilis.
- Companion API (Crossref/Europe PMC/Semantic Scholar), GEXF dynamic
  attributes penuh, dan UniFFI async: deferred, didiagnosis eksplisit.

## [0.1.0] — `core-contract-v0.1.0` — 2026-12-24

Baseline kontrak M0: `docs/contracts/{core-api-spec,uniffi-contract,
events-and-errors}.md` v1.0.0, ADR 0001–0015, scaffold workspace +
workflow CI. Perubahan breaking setelah baseline ini wajib issue
`handoff:core-to-ui` + `contract-change` (kontrak §12).
