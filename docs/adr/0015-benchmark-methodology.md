# ADR-0015 — Benchmark methodology

- Status: Accepted
- Date: 2026-12-24

## Context
Master §26 menargetkan 10k–50k node desktop, viewport 50k node/200k edge, import puluhan ribu record — sebagai target engineering yang harus dibuktikan, bukan diklaim (CORE-HC-11).

## Decision
- Benchmark yang dapat diulang tersedia sebagai test `#[ignore]` pada crate terkait (jalankan eksplisit di CI bila diperlukan) yang mengukur waktu untuk graf sintetis berparameter (V/E/komponen) dengan seed tetap, dan mencetak hasil.
- Test `scale_ring_50k_louvain` mencatat nodes, edges, communities, modularity, iterations, elapsed Debug, dan `elapsed_secs` agar hasil dapat diperiksa mesin tanpa mengubah algoritma atau kontrak publik.
- Test opt-in `scale_louvain_matrix` mencakup ring, random sparse, hub, empat komponen, directed weighted, serta attribute/label variation. Setiap case mencatat seed, resolution, nodes/edges, directedness, attribute count, label length, warm-up, tiga sampel terukur, correctness, determinism, dan ringkasan min/max/mean/range. Dua run pada commit yang sama didokumentasikan di `docs/benchmarks/louvain-matrix.md` sebagai bukti observasional, bukan baseline gate baru.
- Test opt-in `scale_viewport_matrix` di `bibsna-core` mengukur filter node pada fixture 50.000 node/200.000 edge dengan lima bounds (full, quadrant, center, vertical strip, outside), satu warm-up dan tiga sampel. Run aktual `51627690723` pada commit `d7d5bb5` lulus completeness, correctness, dan determinism; hasilnya dicatat di `docs/benchmarks/viewport-matrix.md`. Benchmark ini tidak mengukur query edge/LOD dan tidak menjadi gate absolut.
- Test opt-in `scale_viewport_query_matrix` mengukur visible node/edge buffer pada empat bounds dan tiga LOD (12 cases) pada fixture yang sama. Dispatch `51631880946` dan `51632524346` pada head `b23cb4b` lulus gate raw log **36 samples, 12 cases**; hasil terbatas annotation dan batas buktinya dicatat di `docs/benchmarks/viewport-query-evidence.md`.
- Test opt-in `scale_import_matrix` di `bibsna-core` mengukur facade
  `import_papers` untuk 20.000 record RIS sintetis dengan DOI unik; satu warm-up
  dan tiga sampel terukur, dengan konstruksi fixture, validasi, dan serialisasi
  di luar region timing. Dispatch `51658588958` pada head `0d0e5a9` lulus
  **3 samples, 1 case**, correctness/determinism; mean `0.194294952 s` dan
  throughput `102936.282 records/s`. Detail dan batas ada di
  `docs/benchmarks/import-matrix.md`.
- Test opt-in `scale_import_throughput_matrix` di `bibsna-core` mengukur facade
  `import_papers` untuk tujuh format sintetis: PubMed XML, EndNote XML, CSV, RIS,
  BibTeX, MEDLINE NBIB, dan EndNote Tagged. Ukuran fixture adalah 20.000 record
  untuk XML/CSV/RIS dan 50.000 record untuk format teks, dengan satu warm-up dan
  tiga measured samples per format. Correctness memeriksa paper/report, title/DOI
  boundary, dan determinisme serialisasi; summary mencatat min/max/mean/range,
  population standard deviation, dan throughput. Dispatch `52006080266` pada head
  `88181ef` lulus **21 measured samples/7 formats**; detail dan batas ada di
  `docs/benchmarks/import-throughput-matrix.md`. Matrix ini tidak menggantikan
  resource measurement process-level RIS atau fixture nyata.
- Test opt-in `scale_dedup_matrix` di `bibsna-core` mengukur facade
  `deduplicate_papers` pada empat kasus sintetis 20.000 record: unique negative
  control, exact DOI, exact title+year, dan fuzzy title. Setiap kasus mempunyai
  satu warm-up dan tiga measured samples; cloning input, validasi, dan
  serialisasi berada di luar region timing. Dispatch `52058925187` pada head
  `9d1f17e` lulus **12 measured samples/4 cases** dengan correctness dan
  determinism; angka aktual dan batas satu-runner ada di
  `docs/benchmarks/dedup-matrix.md`. Matrix ini tidak mengklaim resource
  measurement atau fixture nyata.
- Test opt-in `scale_cancellation_latency` di `bibsna-algo` mengukur cooperative cancellation Louvain pada ring 50.000 node/50.000 edge untuk delay `1 ms`, `5 ms`, dan `20 ms`, dengan satu warm-up dan tiga sampel terukur per delay. Run aktual `51629036032` pada commit `5503d67` lulus completeness **9 samples, 3 cases** serta mengembalikan `AlgoError::Cancelled`; hasil dan definisi metrik ada di `docs/benchmarks/cancellation-latency.md`.
- Test opt-in `scale_import_cancellation_latency` di `bibsna-core` mengukur cooperative cancellation facade paper import untuk PubMed XML, EndNote XML, CSV, RIS, BibTeX, MEDLINE NBIB, dan EndNote Tagged sintetis dengan delay `1 ms`, `5 ms`, dan `20 ms`, satu warm-up, dan tiga sampel terukur per case. Dispatch `52000771685` pada head `e1f30e9` lulus **63 samples, 21 cases**, dengan gate **9 samples, 3 cases** per format serta seluruh hasil `Cancelled`. RIS memakai checkpoint 256 baris; BibTeX memeriksa token setiap 4096 karakter termasuk koleksi awal; MEDLINE/EndNote Tagged setiap 512 baris. Detail dan batas satu-runner ada di `docs/benchmarks/import-cancellation-matrix.md`.
- Dispatch opt-in `resource=true` pada `ci-rust` menjalankan `scale_import_matrix` dalam test binary terpisah di bawah GNU time dan Valgrind Memcheck. Wall-clock measured import tetap dicatat oleh test; peak RSS dan CPU dicatat untuk proses GNU time, sedangkan allocation events/bytes dicatat untuk proses Valgrind. Kedua metrik resource bersifat process-level dan mencakup fixture/test harness, bukan measurement isolated per-import. Dispatch `51936955870` pada head `c52006e` lulus completeness **3 measured samples/1 deterministic case** dan memublikasikan bukti di `docs/benchmarks/resource-usage.md`.
- Test opt-in `scale_import_dedup_matrix` di `bibsna-core` mengukur RIS import
  diikuti `deduplicate_papers` pada dua kasus sintetis 20.000 record:
  `unique_ris` dan `duplicate_ris` (10.000 pasangan exact-DOI). Import dan
  dedup diukur sebagai dua facade call terpisah; validasi/serialisasi berada
  di luar region timing. Satu warm-up dan tiga measured samples per kasus.
  Dispatch `52125964389` pada head `91fdc04` lulus gate lengkap
  **6 measured samples/2 cases** dengan correctness/determinism; angka mean
  dan batas satu-runner ada di `docs/benchmarks/import-dedup-matrix.md`.
  Matrix ini tidak menggantikan resource measurement operation-isolated dan
  tidak menutup full master §26 performance gate.
- Test opt-in `resource_operation_matrix` di `bibsna-core` mengukur resource per operasi facade untuk RIS import dan dua kasus deduplikasi. Parent menyiapkan fixture, sedangkan child process terpisah digunakan untuk warm-up dan setiap measured run; setup import dedup dan cloning input berada sebelum boundary. Counter allocation test-only diaktifkan hanya selama facade call, sedangkan CPU/RSS dibaca dari procfs. Tiga kasus mempunyai satu warm-up referensi dan tiga measured runs dengan gate **9 samples/3 cases**. Fresh-process/cold-start dan overhead instrumentation dinyatakan; wall time matrix ini tidak menggantikan matrix timing yang tidak diinstrumentasi. Dispatch `52074137417` pada head `6980c47` lulus gate tersebut dengan correctness/determinism; metodologi, safety audit, angka, dan batas bukti ada di `docs/benchmarks/resource-usage.md`. Matrix yang sama kemudian diperluas menjadi **11 kasus** (tujuh format import dan empat kasus/kontrol dedup) dengan gate **33 measured samples/11 cases**; dispatch `52117962431` pada head `1f37b1b` lulus gate tersebut. Bukti numerik disimpan di `docs/benchmarks/resource-usage.md`; angka numerik `dedup_fuzzy_title_ris` tidak tampil karena batas 10 annotation per step dan tetap gate-verified.
- Test opt-in `resource_graph_matrix` di `bibsna-core` mengukur resource per operasi untuk graf/viewport/render: Louvain ring 50k, probe cancellation `louvain_ring_50k_precancelled` (token sudah dicancel; `detect` memeriksa token sebagai operasi pertama), ForceAtlas2 Barnes–Hut components 50k (`theta=1.2`, `max_iterations=10`), VOS ring 2k (`max_iterations=10`), Fruchterman–Reingold ring 1k (`max_iterations=10`), query viewport 50k node/200k edge (bounds penuh, `lod=0`, atribut `kind`), dan render PNG 300/600 DPI melalui facade `BibSnaEngine::render_map_with_dpi` (`PngOptions::default()`). Child process terpisah untuk warm-up dan measured runs; fixture dan engine dibangun sebelum measurement boundary; counter allocation test-only aktif hanya sekitar operasi terukur; CPU/RSS dari procfs. Dispatch `52128595542` pada head `e1bafa4` lulus **24 measured samples/8 cases** dengan `cpu_supported=true`/`rss_supported=true` pada seluruh sampel dan correctness/determinism; angka mean dan audit keselamatan allocator ada di `docs/benchmarks/resource-graph-matrix.md`. Job `resource-graph-benchmark` diaktifkan dengan `resource=true`. Matrix ini tidak menggantikan matrix `scale_*` yang tidak diinstrumentasi; instrumented wall Louvain 8.747 s vs 6.028 s uninstrumented adalah bukti overshoot instrumentasi, bukan regresi.
- Baseline awal disimpan di `docs/benchmarks/50k-louvain-baseline.json` dari run `51622451747` dan `51622827476` pada commit `30912e2`. Job dispatch opt-in membandingkan run berikutnya secara relatif dengan baseline dan threshold awal `2.0×`; angka absolut tetap informasional, bukan SLO universal atau gate mandatory pada setiap PR.
- Laporan milestone hanya mengklaim angka dari run aktual yang tertera; target yang belum dijalankan ditulis sebagai target, bukan hasil. Bukti 50k ring dan gate terdapat di `docs/benchmarks/50k-louvain.md`.
- Estimator memori (`bibsna_core::estimate_memory`) memakai checked arithmetic dan menjadi bagian kontrak facade.
- Production tetap tanpa unsafe. Unsafe hanya terdapat pada test-only `CountingAllocator` untuk resource matrix: delegasi langsung ke `System`, pointer/layout/ownership tidak diubah, counter atomik diaktifkan hanya selama facade call, dan safety audit didokumentasikan di `docs/benchmarks/resource-usage.md`.

## Alternatives considered
- criterion sebagai gate CI wajib (ditolak v1: menambah waktu CI & dependensi; test ignored cukup untuk baseline awal, dapat ditingkatkan).
- Gate pada angka absolut di setiap PR: ditolak karena variabilitas runner. Gate relatif opt-in terhadap baseline yang sama dipertahankan sebagai pemeriksaan regresi awal.

## Consequences
Baseline dapat direproduksi siapa pun dengan satu perintah; angka release notes harus lahir dari run nyata. Job benchmark Louvain hanya aktif pada `workflow_dispatch` dengan `benchmark=true`; job cancellation latency terpisah aktif dengan `cancellation=true`, sehingga push/PR stable tidak terbebani benchmark 50k.

## Risks / Validation
Variabilitas runner CI tinggi → angka absolut bersifat informasional. Dua run baseline pada commit `30912e2` mencatat 8.898350809 s dan 6.961186382 s; run gate `51623072924` pada `ee178da` mencatat 5.716614290 s dan lulus threshold relatif. Ketiga run memiliki nodes/edges, communities, modularity, dan iterations yang sama serta assertion correctness yang lulus.

Matrix enam dataset telah diverifikasi pada dua run CI (`51625827104` dan `51626056955`) pada commit `c51dcba`. Setiap dataset memiliki satu warm-up dan tiga sampel terukur; correctness dan determinism lulus. Rasio mean lintas-run berkisar `1.306233–1.417997`, sehingga variasi runner masih material dan matrix tidak diberi gate absolut. Bukti dan perhitungan ada di `docs/benchmarks/louvain-matrix.md`.

Viewport node-filter 50k node/200k edge telah diverifikasi pada satu run aktual (`51627690723`, commit `d7d5bb5`), dan visible-edge/LOD telah diverifikasi pada dua dispatch (`51631880946`/`51632524346`, head `b23cb4b`) dengan 36 samples/12 cases. Resource terinstrumentasi untuk workload graf/viewport/render pada dispatch `52128595542`; resource untuk operasi lain (antara lain betweenness/OQL/export/network build/ego/Leiden) masih not-started; latency cancellation untuk operasi selain Louvain dan tujuh matrix import sintetis (PubMed XML, EndNote XML, CSV, RIS, BibTeX, MEDLINE NBIB, dan EndNote Tagged) yang diverifikasi di bawah, fixture nyata berskala, resource measurement untuk format import selain RIS, serta konsumsi buffer UI masih **not-started**. Throughput sintetis tujuh format telah diverifikasi pada dispatch `52006080266` (head `88181ef`) dengan 21 measured samples/7 formats; detail di `docs/benchmarks/import-throughput-matrix.md`. Bukti process-level RIS import tersedia di `docs/benchmarks/resource-usage.md`. Import RIS sintetis 20.000 record telah diverifikasi pada dispatch `51658588958` (head `0d0e5a9`) dengan 3 sampel/1 case; detail di `docs/benchmarks/import-matrix.md`. Matrix cancellation sintetis tujuh format telah diverifikasi pada dispatch `52000771685` (head `e1f30e9`) dengan 63 sampel/21 case-delay; detail di `docs/benchmarks/import-cancellation-matrix.md`. Benchmark renderer export DPI 300/600 pada fixture sintetis telah diverifikasi pada dispatch `51653982372` (head `4da2f349`) dengan 6 sampel/2 cases; detail di `docs/benchmarks/dpi-matrix.md`. API PNG DPI telah diimplementasikan dan diuji unit; boundary FFI byte payload aditif kemudian ditambahkan melalui ADR-0021, dengan konsumsi UI belum diverifikasi. Matrix cancellation Louvain telah diverifikasi pada satu run aktual `51629036032` (commit `5503d67`) dengan 9 sampel/3 cases; angka tersebut bukan baseline atau SLO. Matrix skala kecil juga belum menggantikan variasi skala besar. Run-viewport, run cancellation, run matrix, run DPI, dan run baseline bukan interval kepercayaan statistik; threshold perlu ditinjau setelah lebih banyak runner, run, dan dataset. Matrix deduplication pada dispatch `52058925187` juga bersifat observasional satu-runner; dispatch `52125964389` memberikan bukti import+dedup terpisah pada head `91fdc04`. Resource isolation untuk workload graf/viewport/render kini tersedia pada dispatch `52128595542` (head `e1bafa4`), termasuk cancellation path precancelled; baseline lintas-runner dan real fixture tetap **not-started**.
