# Operation-isolated graph, viewport, render, analysis, export, and network-build resource matrix

Dispatch opt-in `resource=true` pada `ci-rust` menjalankan job
`Operation-isolated graph resource benchmark (opt-in)` untuk
`resource_graph_matrix` di `bibsna-core`. Matrix ini mengukur **15 kasus**
pada fixture sintetis: ego network 3-hop pada ring 50k lewat facade engine
(`ego_network`, seed `0`; `IndexedGraph` dibangun di dalam operasi
terukur), boundary cancellation OpenAlex OQL (`execute_oql` pada token
sudah dicancel; engine memeriksa token sebelum HTTP — CI tidak pernah
menjalankan request OpenAlex hidup), 50k Louvain ring,
cooperative-cancellation probe (Louvain pada token yang sudah dicancel),
50k ForceAtlas2 Barnes–Hut (empat komponen ring; `theta=1.2`,
`max_iterations=10`), 2k VOS ring (`max_iterations=10`), 1k
Fruchterman–Reingold ring (`max_iterations=10`), query viewport 50k
node/200k edge (bounds penuh, `lod=0`, atribut `kind`), render PNG 300/600
DPI melalui facade `BibSnaEngine::render_map_with_dpi` dengan
`PngOptions::default()`, exact all-sources Brandes betweenness pada ring
20k (`normalized=true`, `sample_sources=None`, seed `42`), Leiden pada
ring 50k (`resolution=1.0`, seed `42`), dan export VOSviewer `.map` jalur
positions pada ring 50k, dan dua kasus network-build (`netgen_keyword_cooccurrence_20k`
pairwise keyword co-occurrence pada 20k papers sintetis, five author
keywords each from a 1.000-term vocabulary; `netgen_bibliographic_coupling_5k`
inverted-index coupling pada 5k papers, six references from a
1.500-reference synthetic pool). Setiap kasus mempunyai satu warm-up
referensi dan tiga measured runs; gate meminta **66 measured samples/22
cases** (sejak head `658cfa3`; sebelumnya 45/15 pada head `2ec191c`),
correctness, dan determinism.

Metode isolasi (identik dengan `resource_operation_matrix`, lihat
`docs/benchmarks/resource-usage.md`):

- Fixture (graf + positions + input render + engine) dibangun di dalam
  child process **sebelum** measurement boundary; metrik tidak memuat
  konstruksi fixture atau pembuatan engine.
- Child process terpisah digunakan untuk warm-up dan setiap measured run;
  fresh child berarti measured run adalah cold-start setelah setup. Satu
  warm-up child per kasus hanya menjadi referensi fingerprint.
- Test-only `CountingAllocator` mendelegasikan allocation ke `System` dan
  mengaktifkan counter atomik hanya sekitar operasi terukur. Counter bersifat
  process-wide dan dapat mencakup worker Rayon yang aktif selama operasi;
  tidak diklaim sebagai counter thread-isolated.
- CPU user/system dibaca dari `/proc/self/stat` (CLK_TCK dari job); RSS
  current dan high-water mark dari `/proc/self/status`.
  `peak_rss_delta_kib` adalah kenaikan high-water mark selama operasi.
- Instrumented wall time (termasuk overhead counter allocator) **bukan**
  pengganti matrix `scale_*` yang tidak diinstrumentasi.
- Probe `louvain_ring_50k_precancelled` mengukur footprint path
  cooperative-cancellation: `detect` memeriksa token sebagai operasi
  pertama, sehingga kasus ini mengembalikan `AlgoError::Cancelled` dengan
  footprint ~nol. Latency cancellation yang sebenarnya diukur matrix
  cancellation (`cancellation-latency.md`, `layout-cancellation-matrix.md`,
  `import-cancellation-matrix.md`, `analysis-cancellation-matrix.md`,
  `export-cancellation-matrix.md`), bukan kasus ini.
- VOS dan Fruchterman–Reingold memakai ring 2k/1k dengan
  `max_iterations=10` sebagai probe resource yang dibatasi parameter,
  **bukan** bukti konvergensi atau runtime produksi.
- Kasus render mengukur facade `render_map_with_dpi` (jalur yang dipakai
  pemanggil yang merender pada DPI eksplisit) dengan `PngOptions::default()`,
  bukan jalur `dpi_matrix` pada crate render.
- Betweenness memakai exact all-sources Brandes (fixture identik dengan
  matrix analysis-cancellation: ring tak berarah 20k, `normalized=true`,
  seed `42`); index `IndexedGraph` dibangun di dalam operasi terukur sesuai
  perilaku panggilan publik. Leiden memakai fixture ring 50k yang sama
  dengan Louvain (`resolution=1.0`, seed `42`). Export `.map` mengukur
  jalur positions eksplisit dari
  `export_vosviewer_map_cancellable` end-to-end termasuk alokasi string
  dokumen; output_items = jumlah baris (header + 50.000 baris node).
- Kasus netgen memakai korpus sintetis deterministik (index arithmetic,
  tanpa randomness dan tanpa data nyata): keyword co-occurrence memakai
  `KeywordField::Author` dengan `NetworkBuildConfig::default()`; bibliographic
  coupling memakai `NetworkBuildConfig::default()` dengan enam references
  per paper dari pool 1.500 string sintetis (coupling tidak bergantung pada
  parsing reference karena `reference_key` fallback ke `ref:{title_key(raw)}`
  untuk string apa pun). Korpus dibangun sebelum measurement boundary;
  `nodes=`/`edges=` pada log melaporkan ukuran korpus, `output_items`
  melaporkan jumlah edge graf yang dibangun (diverifikasi >= 1.000 dan via
  fingerprint warm-up/measured, bukan konstanta yang di-hardcode).
- Kasus ego mengukur facade `BibSnaEngine::ego_network` pada ring 50k
  (seed `0`, `max_hops=3`): tujuh node terpilih (`0`, `1–3`, `49997–49999`),
  induced edges dipertahankan; `IndexedGraph` penuh (50k node/50k edge)
  dibangun **di dalam** operasi terukur sesuai perilaku panggilan publik —
  biaya re-index ini mendominasi (250.054 allocation events / ~20,3 MB).
  Output adalah 7 node; fingerprint mencakup id, hop distance, dan induced
  edges.
- Kasus OpenAlex OQL (`openalex_execute_oql_precancelled`) memakai token
  yang sudah dicancel; `BibSnaEngine::execute_oql` memeriksa token sebagai
  operasi pertama sehingga **tidak ada HTTP request yang dibuat** (CI
  sengaja tidak pernah memanggil OpenAlex live). Kasus ini membuktikan
  footprint boundary ~nol (2 allocation events / 40 byte) dan BUKAN
  pengukuran eksekusi OQL penuh — eksekusi OQL melalui jaringan tetap
  `not-started`.

## Safety audit (test-only `CountingAllocator`)

Duplikasi yang disengaja dari `resource_operation_matrix.rs` agar kedua
matrix tetap self-contained. Sifatnya identik dengan yang diaudit di
`docs/benchmarks/resource-usage.md`:

1. `alloc`/`realloc`/`dealloc` mendelegasikan langsung ke `System`;
   pointer yang dikembalikan `System` tidak diubah. `layout.size()` hanya
   dibaca untuk counter.
2. Counter atomik hanya aktif saat `MEASURE_ACTIVE`; di luar operasi
   terukur counter tidak bergerak.
3. `#[global_allocator]` hanya berlaku untuk binary test ini; library
   produksi tidak berubah dan tidak pernah memuat unsafe ini.
4. Tidak ada `unsafe` produksi; satu-satunya unsafe berada di test ini dan
   `resource_operation_matrix.rs`.

## Actual evidence

Dispatch terbaru `53039003634` pada head `658cfa3` (`[CORE] Fix projection
resource case return type (Graph vs BuiltNetwork)`; head intermediate
`1fb7a11` gagal compile — annotation `expected &BuiltNetwork, found &Graph`
— diperbaiki di `658cfa3`; head lanjutan `5e66311` memperbaiki assertion
`resource_graph_matrix_covers_expected_cases` 15→22 dan tidak mengubah
measurement path), job `164234011459` (`Operation-isolated graph resource
benchmark (opt-in)`) **SUCCESS**; completeness gate **66 measured
samples/22 cases** dengan `cpu_supported=true` dan `rss_supported=true`
pada seluruh sampel (diverifikasi oleh gate awk). Dua dispatch intermediate
(`53038264555` pada `1fb7a11` gagal compile; `53038960969` dibatalkan
concurrency group) tidak diklaim. Job `fmt/clippy/test/deny/audit` pada
dispatch yang sama gagal hanya pada assertion expected-cases yang sudah
diperbaiki di `5e66311` (push CI head `5e66311` harus diverifikasi hijau);
`Operation-isolated resource benchmark (opt-in)` dan `Resource usage
benchmark (opt-in)` pada dispatch yang sama **SUCCESS**. Artifact
`benchmark-resource-graph-log` (ID tidak terverifikasi; ZIP EOF).

Annotation empat kasus dari dispatch `53039003634`:

```
resource_graph_matrix_summary: case=netgen_keyword_cooccurrence_20k operation=netgen_keyword_cooccurrence nodes=20000 edges=0 runs=3 warmup_runs=1 wall_min_secs=0.296430002 wall_mean_secs=0.297466908 wall_max_secs=0.298407120 wall_range_secs=0.001977118 wall_stddev_secs=0.000810046 cpu_user_mean_secs=0.293333333 cpu_system_mean_secs=0.003333333 peak_rss_process_mean_kib=40928 peak_rss_delta_min_kib=9192 peak_rss_delta_mean_kib=9215 peak_rss_delta_max_kib=9260 allocation_events_min=796907 allocation_events_mean=796907.000 allocation_events_max=796907 allocated_bytes_mean=20916912 deterministic=true correctness=passed
resource_graph_matrix_summary: case=netgen_bibliographic_coupling_5k operation=netgen_bibliographic_coupling nodes=5000 edges=0 runs=3 warmup_runs=1 wall_min_secs=0.691522459 wall_mean_secs=0.693281540 wall_max_secs=0.696370223 wall_range_secs=0.004847764 wall_stddev_secs=0.002191055 cpu_user_mean_secs=0.670000000 cpu_system_mean_secs=0.026666667 peak_rss_process_mean_kib=43792 peak_rss_delta_min_kib=29904 peak_rss_delta_mean_kib=30104 peak_rss_delta_max_kib=30272 allocation_events_min=795882 allocation_events_mean=795882.000 allocation_events_max=795882 allocated_bytes_mean=72682232 deterministic=true correctness=passed
resource_graph_matrix_summary: case=ego_network_3hop_ring_50k operation=ego_network nodes=50000 edges=50000 runs=3 warmup_runs=1 wall_min_secs=0.131116990 wall_mean_secs=0.135646678 wall_max_secs=0.141683047 wall_range_secs=0.010566057 wall_stddev_secs=0.004443194 cpu_user_mean_secs=0.123333333 cpu_system_mean_secs=0.013333333 peak_rss_process_mean_kib=44883 peak_rss_delta_min_kib=16156 peak_rss_delta_mean_kib=16209 peak_rss_delta_max_kib=16248 allocation_events_min=250054 allocation_events_mean=250054.000 allocation_events_max=250054 allocated_bytes_mean=20330188 deterministic=true correctness=passed
resource_graph_matrix_summary: case=openalex_execute_oql_precancelled operation=openalex_execute_oql_precancelled nodes=0 edges=0 runs=3 warmup_runs=1 wall_min_secs=0.000011441 wall_mean_secs=0.000012089 wall_max_secs=0.000013014 wall_range_secs=0.000001573 wall_stddev_secs=0.000000671 cpu_user_mean_secs=0.000000000 cpu_system_mean_secs=0.000000000 peak_rss_process_mean_kib=6869 peak_rss_delta_min_kib=600 peak_rss_delta_mean_kib=609 peak_rss_delta_max_kib=628 allocation_events_min=2 allocation_events_mean=2.000 allocation_events_max=2 allocated_bytes_mean=40 deterministic=true correctness=passed
```

Catatan jujur pasca-hardening: jumlah allocation events netgen identik
(coupling 795.882; cooccurrence 796.907) dengan dispatch `52250960578`
sebelum hardening `0b671fa` — checkpoint baru tidak menambah alokasi;
wall mean coupling 0.693281540 s vs 0.604654515 s sebelumnya (variasi
antar-run, bukan klaim regresi; bukan controlled comparison).

Tujuh kasus baru (document_export_svg_50k, document_export_pdf_50k,
document_export_png_50k, kde_grid_5k_uniform_weights,
kde_grid_5k_explicit_weights, bipartite_projection_raw_2k,
bipartite_projection_cosine_2k) lulus gate 66/22 pada job hijau;
ringkasan per kasus berada di step summary/artifact (annotation dibatasi
4 kasus di atas) dan tidak retrievable dari sandbox (EOF).

Dispatch `52250960578` pada head `2ec191c` (historis — matrix saat itu
15 kasus) , job
`161581895544` (`Operation-isolated graph resource benchmark (opt-in)`)
**SUCCESS**; completeness gate **45 measured samples/15 cases** dengan
`cpu_supported=true` dan `rss_supported=true` pada seluruh sampel
(diverifikasi oleh gate awk). Seluruh 45/15 sampel baru untuk dua kasus
baru dan sebelas kasus lama di-run ulang pada dispatch ini; annotation
`::notice::` kini dipancarkan untuk empat kasus yang belum punya bukti
numerik (netgen ×2, ego, OQL boundary). Job `fmt/clippy/test/deny/audit`
(`161581895171`), `Operation-isolated resource benchmark (opt-in)`
(`161581895329`) dan `Resource usage benchmark (opt-in)`
(`161581894885`) pada dispatch yang sama juga **SUCCESS**. Artifact
`benchmark-resource-graph-log` (dispatch `52250960578`).

Annotation empat kasus dari dispatch `52250960578`:

```
resource_graph_matrix_summary: case=netgen_keyword_cooccurrence_20k operation=netgen_keyword_cooccurrence nodes=20000 edges=0 runs=3 warmup_runs=1 wall_min_secs=0.246673532 wall_mean_secs=0.246929104 wall_max_secs=0.247179115 wall_range_secs=0.000505583 wall_stddev_secs=0.000206441 cpu_user_mean_secs=0.240000000 cpu_system_mean_secs=0.010000000 peak_rss_process_mean_kib=40615 peak_rss_delta_min_kib=9008 peak_rss_delta_mean_kib=9067 peak_rss_delta_max_kib=9176 allocation_events_min=796907 allocation_events_mean=796907.000 allocation_events_max=796907 allocated_bytes_mean=20916912 deterministic=true correctness=passed
resource_graph_matrix_summary: case=netgen_bibliographic_coupling_5k operation=netgen_bibliographic_coupling nodes=5000 edges=0 runs=3 warmup_runs=1 wall_min_secs=0.602005143 wall_mean_secs=0.604654515 wall_max_secs=0.608643031 wall_range_secs=0.006637888 wall_stddev_secs=0.002870583 cpu_user_mean_secs=0.586666667 cpu_system_mean_secs=0.020000000 peak_rss_process_mean_kib=43611 peak_rss_delta_min_kib=30028 peak_rss_delta_mean_kib=30084 peak_rss_delta_max_kib=30132 allocation_events_min=795882 allocation_events_mean=795882.000 allocation_events_max=795882 allocated_bytes_mean=72682232 deterministic=true correctness=passed
resource_graph_matrix_summary: case=ego_network_3hop_ring_50k operation=ego_network nodes=50000 edges=50000 runs=3 warmup_runs=1 wall_min_secs=0.120016771 wall_mean_secs=0.132660123 wall_max_secs=0.146955790 wall_range_secs=0.026939019 wall_stddev_secs=0.011059695 cpu_user_mean_secs=0.120000000 cpu_system_mean_secs=0.010000000 peak_rss_process_mean_kib=44575 peak_rss_delta_min_kib=16300 peak_rss_delta_mean_kib=16357 peak_rss_delta_max_kib=16428 allocation_events_min=250054 allocation_events_mean=250054.000 allocation_events_max=250054 allocated_bytes_mean=20330188 deterministic=true correctness=passed
resource_graph_matrix_summary: case=openalex_execute_oql_precancelled operation=openalex_execute_oql_precancelled nodes=0 edges=0 runs=3 warmup_runs=1 wall_min_secs=0.000008913 wall_mean_secs=0.000010091 wall_max_secs=0.000011487 wall_range_secs=0.000002574 wall_stddev_secs=0.000001062 cpu_user_mean_secs=0.000000000 cpu_system_mean_secs=0.000000000 peak_rss_process_mean_kib=6527 peak_rss_delta_min_kib=576 peak_rss_delta_mean_kib=640 peak_rss_delta_max_kib=676 allocation_events_min=2 allocation_events_mean=2.000 allocation_events_max=2 allocated_bytes_mean=40 deterministic=true correctness=passed
```

Ringkasan sebelas kasus lain (Louvain, precancelled, FA2, VOS, FR,
viewport, render ×2, betweenness, Leiden, export) tidak terlihat pada
annotation check-run (limit 10/step; notice kini dibatasi ke 4 kasus di
atas) dan tidak retrievable dari sandbox (artifact EOF); keberadaan dan
kelulusan seluruh ringkasan dijamin gate 45/15 pada job hijau.

Annotation di bawah ini dari dispatch lama `52180584439` dan tetap valid
sebagai bukti historis (fixture kasus lama tidak berubah); angka netgen
pada dispatch terbaru berada di atas.

Dispatch `52180584439` pada head
`ba81f14` (`[CORE] Fix inline format args in netgen resource fixtures`), job
`161356826110` (`Operation-isolated graph resource benchmark (opt-in)`)
**SUCCESS**; completeness gate **39 measured samples/13 cases** dengan
`cpu_supported=true` dan `rss_supported=true` pada seluruh sampel
(diverifikasi oleh gate awk). Job `fmt/clippy/test/deny/audit`
(`161356826209`), `Operation-isolated resource benchmark (opt-in)`
(`161356826134`) dan `Resource usage benchmark (opt-in)`
(`161356825814`) pada dispatch yang sama juga **SUCCESS**; artifact
`benchmark-resource-graph-log` ID `18003538424`
(`expired=false`). Dispatch ini menjalankan ulang seluruh 13 kasus;
annotation `::notice::` dibatasi untuk dua kasus netgen yang baru (agar
tetap di bawah limit 10 annotation per step), sehingga angka 11 kasus lama
pada tabel di bawah dibaca dari dispatch `52173639358` (head `b9f47e2`,
job `161335801224`, gate 33/11, seluruh jobs SUCCESS) dan tetap berlaku —
fixture dan kode untuk kasus-kasus itu tidak berubah pada commit netgen
(hanya fixture paparan baru yang ditambahkan).

Catatan kejujuran proses: dispatch `52179602969` pada head `075f0cf`
(commit netgen awal) **dibatalkan** oleh operator karena head itu gagal
`fmt/clippy/test/deny/audit` (`52179483140`; invalid inline format args
dengan ekspresi `{(index % 997):03}` — rustc menolak); head `075f0cf` tidak
dipakai sebagai bukti apa pun. Perbaikan ada pada `ba81f14`; run
`52180090475` (fmt/clippy/test) SUCCESS sebelum dispatch benchmark.

Dispatch sebelumnya `52128595542` (head `e1bafa4`, job `161191560241`)
berhasil untuk 8 kasus/24 sampel dan tetap berlaku sebagai bukti historis;
angka di tabel berikut dibaca dari annotation dispatch `52173639358`.
Variasi lintas-run material: Louvain 50k 3.90 s instrumented vs 8.75 s pada
`52128595542`, sementara allocation counts sama persis across dispatches
untuk fixture identik (mis. 5.614.074 event untuk Louvain dan Leiden;
2.017.338 untuk FA2; 200.066 untuk viewport query) — bukti determinisme
alokasi yang baik.

Angka per kasus (annotation GitHub; limit 10 annotation per step, sehingga
baris export `.map` tidak termuat di annotation dan dicatat di bawah):

| Kasus | wall mean (s) | range (s) | cpu user (s) | peak RSS proc. (KiB) | peak RSS delta (KiB) | alloc events | allocated bytes |
|---|---|---|---|---|---|---|---|
| `louvain_ring_50k` | 3.902552 | 0.009485 | 3.876667 | 51584 | 25320 | 5614074 | 665831673 |
| `louvain_ring_50k_precancelled` | 0.000014 | 0.000001 | 0.000000 | 26360 | 0 | 2 | 40 |
| `forceatlas2_components_50k` | 1.655434 | 0.048356 | 1.626667 | 69247 | 42849 | 2017338 | 161470294 |
| `vos_ring_2k` | 0.194404 | 0.000360 | 0.190000 | 6453 | 1651 | 16042 | 2747310 |
| `fruchterman_reingold_ring_1k` | 0.177084 | 0.007772 | 0.173333 | 5072 | 563 | 6030 | 853599 |
| `viewport_query_50k_200k` | 0.161714 | 0.004919 | 0.156667 | 98107 | 14084 | 200066 | 15633422 |
| `render_png_300dpi` | 1.391062 | 0.044232 | 1.356667 | 103013 | 98781 | 545 | 188604544 |
| `render_png_600dpi` | 5.513980 | 0.017755 | 5.376667 | 399764 | 395511 | 547 | 754479358 |
| `betweenness_exact_20k` | 31.608967 | 0.264251 | 111.683333 | 37005 | 24089 | 400481673 | 48893975617 |
| `leiden_ring_50k` | 3.889961 | 0.009609 | 3.863333 | 51780 | 25460 | 5614074 | 665831673 |
| `export_vosviewer_map_50k` | *annotation terpotong API (limit 10/step); lulus completeness gate 3 sampel + 1 summary dan awk cpu/rss untuk semua 11 kasus pada dispatch `52173639358`; angka ada di artifact `benchmark-resource-graph-log` (ID `18001159438`), unduhan ZIP dari sandbox gagal EOF* | – | – | – | – | – | – |
| `netgen_keyword_cooccurrence_20k` | 0.246929 | 0.000506 | 0.240000 | 40615 | 9067 | 796907 | 20916912 |
| `netgen_bibliographic_coupling_5k` | 0.604655 | 0.006638 | 0.586667 | 43611 | 30084 | 795882 | 72682232 |
| `ego_network_3hop_ring_50k` | 0.132660 | 0.026939 | 0.120000 | 44575 | 16357 | 250054 | 20330188 |
| `openalex_execute_oql_precancelled` | 0.000010 | 0.000003 | 0.000000 | 6527 | 640 | 2 | 40 |

Seluruh kasus: `runs=3`, `warmup_runs=1`, `deterministic=true`,
`correctness=passed`, `cpu_supported=true`, `rss_supported=true`. Empat
baris terakhir (dua netgen, `ego_network_3hop_ring_50k`,
`openalex_execute_oql_precancelled`) dibaca dari annotation dispatch
`52250960578`; baris sisanya dari dispatch `52173639358`. Perbandingan
netgen lintas-dispatch: allocation counts persis sama (796907 / 795882);
wall berbeda (cooccurrence 0.293330 → 0.246929 s; coupling 0.691932 →
0.604655 s) — variasi runner material, konsisten dengan catatan
`louvain-matrix.md`; bukan regresi/percepatan. `ego_network` membuka
fingerprint temuan: `IndexedGraph` penuh dibangun ulang per panggilan
(250.054 allocation events / ~20,3 MB untuk 7 node terpilih) — kandidat
optimasi (mis. cache `IndexedGraph` di engine, lihat ADR-0031), bukan
klaim performa.

Catatan pembacaan: overshoot instrumentasi paling terlihat pada Louvain
50k, Leiden 50k, dan betweenness 20k (alokasi per node/per source sangat
banyak; counter atomik per alokasi). Exact all-sources Brandes mencatat
**400.481.673 allocation events / 48,9 GB bytes** selama panggilan —
perilaku alokasi yang besar namun deterministik persis (identik across
samples); tidak diklaim optimal dan bukan dasar klaim performa, hanya
baseline pengukuran yang jujur. Catatan koreksi: `betweenness_exact_20k`
pada runner ini memakan waktu wall ~31,6 s instrumented (cpu user
~111,7 s, Rayon paralel); ini jauh lebih lambat daripada estimasi
`analysis-cancellation-matrix.md` (0,026 s) — perbedaan itu wajar karena
instrumented count mencakup counter allocator per alokasi pada operasi
yang sangat alokasi-intensif, dan bukan perbandingan langsung lintas
matrix.

Annotation mentah (11 dari 13 ringkasan; export `.map` tetap terpotong
limit 10 annotation per step pada dispatch `52173639358`; mulai
dispatch `52180584439` notices sengaja dibatasi ke 2 kasus netgen):

```
resource_graph_matrix_summary: case=leiden_ring_50k operation=leiden nodes=50000 edges=50000 runs=3 warmup_runs=1 wall_min_secs=3.884901005 wall_mean_secs=3.889960727 wall_max_secs=3.894509728 wall_range_secs=0.009608723 wall_stddev_secs=0.003939333 cpu_user_mean_secs=3.863333333 cpu_system_mean_secs=0.020000000 peak_rss_process_mean_kib=51780 peak_rss_delta_min_kib=25424 peak_rss_delta_mean_kib=25460 peak_rss_delta_max_kib=25480 allocation_events_min=5614074 allocation_events_mean=5614074.000 allocation_events_max=5614074 allocated_bytes_mean=665831673 deterministic=true correctness=passed
resource_graph_matrix_summary: case=betweenness_exact_20k operation=betweenness nodes=20000 edges=20000 runs=3 warmup_runs=1 wall_min_secs=31.434315516 wall_mean_secs=31.608967227 wall_max_secs=31.698566052 wall_range_secs=0.264250536 wall_stddev_secs=0.123511353 cpu_user_mean_secs=111.683333333 cpu_system_mean_secs=1.666666667 peak_rss_process_mean_kib=37005 peak_rss_delta_min_kib=23664 peak_rss_delta_mean_kib=24089 peak_rss_delta_max_kib=24504 allocation_events_min=400481673 allocation_events_mean=400481673.000 allocation_events_max=400481673 allocated_bytes_mean=48893975617 deterministic=true correctness=passed
resource_graph_matrix_summary: case=louvain_ring_50k operation=louvain nodes=50000 edges=50000 runs=3 warmup_runs=1 wall_min_secs=3.898472420 wall_mean_secs=3.902551521 wall_max_secs=3.907957711 wall_range_secs=0.009485291 wall_stddev_secs=0.003984433 cpu_user_mean_secs=3.876666667 cpu_system_mean_secs=0.016666667 peak_rss_process_mean_kib=51584 peak_rss_delta_min_kib=25212 peak_rss_delta_mean_kib=25320 peak_rss_delta_max_kib=25380 allocation_events_min=5614074 allocation_events_mean=5614074.000 allocation_events_max=5614074 allocated_bytes_mean=665831673 deterministic=true correctness=passed
resource_graph_matrix_summary: case=louvain_ring_50k_precancelled operation=louvain_precancelled nodes=50000 edges=50000 runs=3 warmup_runs=1 wall_min_secs=0.000013210 wall_mean_secs=0.000013821 wall_max_secs=0.000014652 wall_range_secs=0.000001442 wall_stddev_secs=0.000000609 cpu_user_mean_secs=0.000000000 cpu_system_mean_secs=0.000000000 peak_rss_process_mean_kib=26360 peak_rss_delta_min_kib=0 peak_rss_delta_mean_kib=0 peak_rss_delta_max_kib=0 allocation_events_min=2 allocation_events_mean=2.000 allocation_events_max=2 allocated_bytes_mean=40 deterministic=true correctness=passed
resource_graph_matrix_summary: case=forceatlas2_components_50k operation=forceatlas2 nodes=50000 edges=50000 runs=3 warmup_runs=1 wall_min_secs=1.636175086 wall_mean_secs=1.655434003 wall_max_secs=1.684530673 wall_range_secs=0.048355587 wall_stddev_secs=0.020930866 cpu_user_mean_secs=1.626666667 cpu_system_mean_secs=0.033333333 peak_rss_process_mean_kib=69247 peak_rss_delta_min_kib=42812 peak_rss_delta_mean_kib=42849 peak_rss_delta_max_kib=42912 allocation_events_min=2017338 allocation_events_mean=2017338.000 allocation_events_max=2017338 allocated_bytes_mean=161470294 deterministic=true correctness=passed
resource_graph_matrix_summary: case=vos_ring_2k operation=vos nodes=2000 edges=2000 runs=3 warmup_runs=1 wall_min_secs=0.194254606 wall_mean_secs=0.194403676 wall_max_secs=0.194614765 wall_range_secs=0.000360159 wall_stddev_secs=0.000153435 cpu_user_mean_secs=0.190000000 cpu_system_mean_secs=0.000000000 peak_rss_process_mean_kib=6453 peak_rss_delta_min_kib=1580 peak_rss_delta_mean_kib=1651 peak_rss_delta_max_kib=1708 allocation_events_min=16042 allocation_events_mean=16042.000 allocation_events_max=16042 allocated_bytes_mean=2747310 deterministic=true correctness=passed
resource_graph_matrix_summary: case=fruchterman_reingold_ring_1k operation=fruchterman_reingold nodes=1000 edges=1000 runs=3 warmup_runs=1 wall_min_secs=0.174099576 wall_mean_secs=0.177083855 wall_max_secs=0.181871661 wall_range_secs=0.007772085 wall_stddev_secs=0.003419635 cpu_user_mean_secs=0.173333333 cpu_system_mean_secs=0.000000000 peak_rss_process_mean_kib=5072 peak_rss_delta_min_kib=524 peak_rss_delta_mean_kib=563 peak_rss_delta_max_kib=600 allocation_events_min=6030 allocation_events_mean=6030.000 allocation_events_max=6030 allocated_bytes_mean=853599 deterministic=true correctness=passed
resource_graph_matrix_summary: case=viewport_query_50k_200k operation=viewport_query nodes=50000 edges=200000 runs=3 warmup_runs=1 wall_min_secs=0.159967319 wall_mean_secs=0.161714049 wall_max_secs=0.164886700 wall_range_secs=0.004919381 wall_stddev_secs=0.002247223 cpu_user_mean_secs=0.156666667 cpu_system_mean_secs=0.010000000 peak_rss_process_mean_kib=98107 peak_rss_delta_min_kib=14028 peak_rss_delta_mean_kib=14084 peak_rss_delta_max_kib=14168 allocation_events_min=200066 allocation_events_mean=200066.000 allocation_events_max=200066 allocated_bytes_mean=15633422 deterministic=true correctness=passed
resource_graph_matrix_summary: case=render_png_300dpi operation=render_png nodes=256 edges=512 runs=3 warmup_runs=1 wall_min_secs=1.374187993 wall_mean_secs=1.391061886 wall_max_secs=1.418419621 wall_range_secs=0.044231628 wall_stddev_secs=0.019519946 cpu_user_mean_secs=1.356666667 cpu_system_mean_secs=0.026666667 peak_rss_process_mean_kib=103013 peak_rss_delta_min_kib=98744 peak_rss_delta_mean_kib=98781 peak_rss_delta_max_kib=98840 allocation_events_min=545 allocation_events_mean=545.000 allocation_events_max=545 allocated_bytes_mean=188604544 deterministic=true correctness=passed
resource_graph_matrix_summary: case=render_png_600dpi operation=render_png nodes=256 edges=512 runs=3 warmup_runs=1 wall_min_secs=5.502906118 wall_mean_secs=5.513980385 wall_max_secs=5.520660707 wall_range_secs=0.017754589 wall_stddev_secs=0.007886124 cpu_user_mean_secs=5.376666667 cpu_system_mean_secs=0.126666667 peak_rss_process_mean_kib=399764 peak_rss_delta_min_kib=395480 peak_rss_delta_mean_kib=395511 peak_rss_delta_max_kib=395572 allocation_events_min=547 allocation_events_mean=547.000 allocation_events_max=547 allocated_bytes_mean=754479358 deterministic=true correctness=passed
```

Annotation empat kasus dari dispatch `52250960578` ada di bagian
"Actual evidence" di atas. Annotation dua kasus netgen dari dispatch
lama `52180584439` (head `ba81f14`, job `161356826110`), disimpan sebagai
bukti historis:

```
resource_graph_matrix_summary: case=netgen_keyword_cooccurrence_20k operation=netgen_keyword_cooccurrence nodes=20000 edges=0 runs=3 warmup_runs=1 wall_min_secs=0.292785340 wall_mean_secs=0.293330461 wall_max_secs=0.293651658 wall_range_secs=0.000866318 wall_stddev_secs=0.000387499 cpu_user_mean_secs=0.290000000 cpu_system_mean_secs=0.010000000 peak_rss_process_mean_kib=38093 peak_rss_delta_min_kib=8612 peak_rss_delta_mean_kib=8613 peak_rss_delta_max_kib=8616 allocation_events_min=796907 allocation_events_mean=796907.000 allocation_events_max=796907 allocated_bytes_mean=20916912 deterministic=true correctness=passed
resource_graph_matrix_summary: case=netgen_bibliographic_coupling_5k operation=netgen_bibliographic_coupling nodes=5000 edges=0 runs=3 warmup_runs=1 wall_min_secs=0.687419884 wall_mean_secs=0.691932006 wall_max_secs=0.698922663 wall_range_secs=0.011502779 wall_stddev_secs=0.005012373 cpu_user_mean_secs=0.670000000 cpu_system_mean_secs=0.020000000 peak_rss_process_mean_kib=41060 peak_rss_delta_min_kib=29552 peak_rss_delta_mean_kib=29593 peak_rss_delta_max_kib=29616 allocation_events_min=795882 allocation_events_mean=795882.000 allocation_events_max=795882 allocated_bytes_mean=72682232 deterministic=true correctness=passed
```
(Pada baris netgen, `nodes=`/`edges=` melaporkan ukuran korpus sesuai desain; `output_items` melaporkan edge graf yang dibangun dan diverifikasi >= 1.000 oleh `run_child`; count persis dan full dokumen tersedia di artifact.)

Artifact `benchmark-resource-graph-log` ID `18003538424`
(`expired=false`, dispatch `52180584439`); artifact dispatch sebelumnya
`52173639358` ID `18001159438`. Unduhan ZIP artifact gagal EOF dari
sandbox, sehingga annotation dan gate adalah bukti, bukan isi ZIP.
Job RIS/import (`Resource usage benchmark (opt-in)` dan
`Operation-isolated resource benchmark (opt-in)`) pada dispatch
`52180584439` juga **SUCCESS**; artifact
`benchmark-resource-usage-log` ID `18004861809` dan
`benchmark-resource-operation-log` ID `18003537949` (`expired=false`).
Pada dispatch `52173639358` artifact masing-masing ID `18002631470` /
`18001278546` (`expired=false`).

## Limits

- Satu runner (ubuntu-latest), satu commit; bukan baseline lintas-runner dan
  bukan SLO. Variasi runner 1.3–1.5× material (lihat
  `docs/benchmarks/louvain-matrix.md`) — dan dispatch `52173639358` vs
  `52128595542` menunjukkan perbedaan wall time >2× pada fixture identik
  untuk Louvain/FA2/viewport/render, meski allocation counts persis sama.
- Wall-clock terinstrumentasi bukan baseline absolut; untuk angka
  uninstrumented lihat matrix `scale_*`.
- VOS/FR hanya 2k/1k dengan 10 iterasi; Louvain/Leiden ring 50k adalah
  kasus skala produksi, FA2 memakai 10 iterasi Barnes–Hut seperti matrix
  FA2; betweenness adalah exact (bukan sampling) pada 20k.
- Fresh-child cold-start memasukkan startup proses dan page-in fixture;
  `peak_rss_delta_kib` melaporkan kenaikan HWM selama operasi saja.
- Angka tidak berlaku untuk Android; Android throttling/limits di ADR-0025.
- Fixture nyata tetap `not-started` (license review); kasus ini sintetis.
- Counter allocator mencakup worker Rayon; betweenness mencatat alokasi
  paralel besar yang deterministik, bukan bug.
- Export `.map` hanya jalur positions; jalur atribut belum memiliki case
  resource terisolasi; annotation untuk case export terpotong oleh limit
  GitHub 10 annotation per step dan hanya gate completeness + artifact
  yang menjadi bukti.
- Kasus netgen hanya dua jalur (pairwise cooccurrence via
  `build_pairwise` dan bibliographic coupling via inverted index);
  jalur co-citation/coauthorship/citation-network memakai kode yang
  sama atau serupa namun belum memiliki case resource terisolasi.
  Korpus sintetis bukan data bibliographic nyata; count graf yang
  dibangun tidak di-hardcode dan hanya dibatasi >= 1.000 edge plus
  determinisme fingerprint.
- Kasus ego hanya jalur 3 hop pada ring 50k (jalur produk W-05/A-03 1–3
  hop); `IndexedGraph` dibangun ulang per panggilan sesuai perilaku
  publik saat ini — footprint ini terukur (250.054 allocation events),
  bukan sifat wajib desain.
- OQL hanya boundary cancellation (token dicancel sebelum HTTP; CI
  tidak pernah memanggil OpenAlex live). Eksekusi OQL penuh melalui
  jaringan — termasuk latency, parse, dan alokasi record nyata — tetap
  `not-started`; ini batas tegas, bukan pengukuran sebagian yang
  dibesar-besarkan.

## Reproduction

```
cargo test -p bibsna-core --locked --test resource_graph_matrix -- \
  --exact resource_graph_matrix --ignored --nocapture --test-threads=1
```

Memerlukan Ubuntu (procfs, `getconf CLK_TCK` di workflow). Non-Linux akan
panic pada pembacaan procfs (hard failure by design, tidak melaporkan nol).
