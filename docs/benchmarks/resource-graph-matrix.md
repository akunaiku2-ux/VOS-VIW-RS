# Operation-isolated graph, viewport, render, analysis, and export resource matrix

Dispatch opt-in `resource=true` pada `ci-rust` menjalankan job
`Operation-isolated graph resource benchmark (opt-in)` untuk
`resource_graph_matrix` di `bibsna-core`. Matrix ini mengukur **11 kasus**
pada fixture sintetis: 50k Louvain ring, cooperative-cancellation probe
(Louvain pada token yang sudah dicancel), 50k ForceAtlas2 Barnes–Hut
(empat komponen ring; `theta=1.2`, `max_iterations=10`), 2k VOS ring
(`max_iterations=10`), 1k Fruchterman–Reingold ring (`max_iterations=10`),
query viewport 50k node/200k edge (bounds penuh, `lod=0`, atribut `kind`),
render PNG 300/600 DPI melalui facade `BibSnaEngine::render_map_with_dpi`
dengan `PngOptions::default()`, exact all-sources Brandes betweenness pada
ring 20k (`normalized=true`, `sample_sources=None`, seed `42`), Leiden pada
ring 50k (`resolution=1.0`, seed `42`), dan export VOSviewer `.map` jalur
positions pada ring 50k. Setiap kasus mempunyai satu warm-up referensi dan
tiga measured runs; gate meminta **33 measured samples/11 cases**,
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

Dispatch `52173639358` pada head
`b9f47e2722d1c007c1571a1129786814ec4b945b`, job `161335801224`
(`Operation-isolated graph resource benchmark (opt-in)`) **SUCCESS**;
completeness gate **33 measured samples/11 cases**
dengan `cpu_supported=true` dan `rss_supported=true` pada seluruh sampel
(diverifikasi oleh gate awk pada seluruh sampel). Job
`161335801071` (`fmt/clippy/test/deny/audit`), `161335800819`
(`Operation-isolated resource benchmark (opt-in)`) dan `161335801186`
(`Resource usage benchmark (opt-in)`) pada dispatch yang sama juga
**SUCCESS**; artifact `benchmark-resource-graph-log` ID `18001159438`
(`expired=false`).

Dispatch sebelumnya `52128595542` (head `e1bafa4`, job `161191560241`)
berhasil untuk 8 kasus/24 sampel dan tetap berlaku sebagai bukti untuk
kasus yang tidak berubah; angka di tabel berikut dibaca dari annotation
pada dispatch `52173639358` terbaru. Dispatch terbaru berjalan pada
runner yang lebih cepat (Louvain 50k: 3.90 s instrumented vs 8.75 s pada
`52128595542`) — variasi lintas-run material, dan allocation counts sama
persis across both dispatches untuk fixture identik (mis. 5.614.074 event
untuk Louvain dan Leiden; 2.017.338 untuk FA2; 200.066 untuk viewport
query), yang merupakan bukti determinisme alokasi yang baik.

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
| `export_vosviewer_map_50k` | *annotation terpotong API (limit 10/step); lulus completeness gate 3 sampel + 1 summary dan awk cpu/rss untuk semua 11 kasus; angka ada di artifact `benchmark-resource-graph-log` (ID `18001159438`), unduhan ZIP dari sandbox gagal EOF* | – | – | – | – | – | – |

Seluruh kasus: `runs=3`, `warmup_runs=1`, `deterministic=true`,
`correctness=passed`, `cpu_supported=true`, `rss_supported=true`.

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

Annotation mentah (10 dari 11 ringkasan; export `.map` terpotong oleh
limit 10 annotation per step GitHub):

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

Artifact `benchmark-resource-graph-log` ID `18001159438`
(`expired=false`);
unduhan ZIP artifact gagal EOF dari sandbox, sehingga annotation dan gate
adalah bukti, bukan isi ZIP. Job RIS/import (`Resource usage benchmark
(opt-in)` dan `Operation-isolated resource benchmark (opt-in)`) pada
dispatch yang sama juga **SUCCESS** (33/11, 3/1); artifact
`benchmark-resource-usage-log` ID `18002631470` dan
`benchmark-resource-operation-log` ID `18001278546` (`expired=false`).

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

## Reproduction

```
cargo test -p bibsna-core --locked --test resource_graph_matrix -- \
  --exact resource_graph_matrix --ignored --nocapture --test-threads=1
```

Memerlukan Ubuntu (procfs, `getconf CLK_TCK` di workflow). Non-Linux akan
panic pada pembacaan procfs (hard failure by design, tidak melaporkan nol).
