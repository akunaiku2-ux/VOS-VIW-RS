# Operation-isolated graph, viewport, and render resource matrix

Dispatch opt-in `resource=true` pada `ci-rust` menjalankan job
`Operation-isolated graph resource benchmark (opt-in)` untuk
`resource_graph_matrix` di `bibsna-core`. Matrix ini mengukur **8 kasus**
pada fixture sintetis: 50k Louvain ring, cooperative-cancellation probe
(Louvain pada token yang sudah dicancel), 50k ForceAtlas2 Barnes–Hut
(empat komponen ring; `theta=1.2`, `max_iterations=10`), 2k VOS ring
(`max_iterations=10`), 1k Fruchterman–Reingold ring (`max_iterations=10`),
query viewport 50k node/200k edge (bounds penuh, `lod=0`, atribut `kind`),
dan render PNG 300/600 DPI melalui facade `BibSnaEngine::render_map_with_dpi`
dengan `PngOptions::default()`. Setiap kasus mempunyai satu warm-up referensi
dan tiga measured runs; gate meminta **24 measured samples/8 cases**,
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
  `import-cancellation-matrix.md`), bukan kasus ini.
- VOS dan Fruchterman–Reingold memakai ring 2k/1k dengan
  `max_iterations=10` sebagai probe resource yang dibatasi parameter,
  **bukan** bukti konvergensi atau runtime produksi.
- Kasus render mengukur facade `render_map_with_dpi` (jalur yang dipakai
  pemanggil yang merender pada DPI eksplisit) dengan `PngOptions::default()`,
  bukan jalur `dpi_matrix` pada crate render.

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

Dispatch `52128595542` pada head
`e1bafa4f98d22d10088d45a60cc75da31b82e189`, job `161191560241` (`Operation-isolated graph resource benchmark (opt-in)`) **SUCCESS**; completeness gate **24 measured samples/8 cases**
dengan `cpu_supported=true` dan `rss_supported=true` pada seluruh sampel.

Angka per kasus (annotation GitHub; limit 10 annotation per step):

| Kasus | wall mean (s) | range (s) | cpu user (s) | peak RSS proc. (KiB) | peak RSS delta (KiB) | alloc events | allocated bytes |
|---|---|---|---|---|---|---|---|
| `louvain_ring_50k` | 8.747478252 | 0.518049 | 8.713333 | 51328 | 25224 | 5614074 | 665831673 |
| `louvain_ring_50k_precancelled` | 0.000018 | 0.000003 | 0.000000 | 26092 | 0 | 2 | 40 |
| `forceatlas2_components_50k` | 3.556778006 | 0.200020 | 3.520000 | 68861 | 42796 | 2017338 | 161470294 |
| `vos_ring_2k` | 0.356592 | 0.001680 | 0.353333 | 6192 | 1541 | 16042 | 2747310 |
| `fruchterman_reingold_ring_1k` | 0.261502 | 0.000254 | 0.260000 | 4780 | 472 | 6030 | 853599 |
| `viewport_query_50k_200k` | 0.311046 | 0.013033 | 0.303333 | 97780 | 13909 | 200066 | 15633422 |
| `render_png_300dpi` | 2.011288 | 0.015401 | 1.963333 | 102581 | 98577 | 545 | 188604544 |
| `render_png_600dpi` | 8.016587 | 0.021642 | 7.846667 | 399353 | 395340 | 547 | 754479358 |

Seluruh kasus: `runs=3`, `warmup_runs=1`, `deterministic=true`,
`correctness=passed`, `cpu_supported=true`, `rss_supported=true` (diverifikasi
oleh gate awk pada seluruh sampel). Annotation mentah:

```
resource_graph_matrix_summary: case=louvain_ring_50k operation=louvain nodes=50000 edges=50000 runs=3 warmup_runs=1 wall_min_secs=8.413786380 wall_mean_secs=8.747478252 wall_max_secs=8.931835335 wall_range_secs=0.518048955 wall_stddev_secs=0.236388577 cpu_user_mean_secs=8.713333333 cpu_system_mean_secs=0.033333333 peak_rss_process_mean_kib=51328 peak_rss_delta_min_kib=25208 peak_rss_delta_mean_kib=25224 peak_rss_delta_max_kib=25252 allocation_events_min=5614074 allocation_events_mean=5614074.000 allocation_events_max=5614074 allocated_bytes_mean=665831673 deterministic=true correctness=passed
resource_graph_matrix_summary: case=louvain_ring_50k_precancelled operation=louvain_precancelled nodes=50000 edges=50000 runs=3 warmup_runs=1 wall_min_secs=0.000015794 wall_mean_secs=0.000017507 wall_max_secs=0.000018408 wall_range_secs=0.000002614 wall_stddev_secs=0.000001212 cpu_user_mean_secs=0.000000000 cpu_system_mean_secs=0.000000000 peak_rss_process_mean_kib=26092 peak_rss_delta_min_kib=0 peak_rss_delta_mean_kib=0 peak_rss_delta_max_kib=0 allocation_events_min=2 allocation_events_mean=2.000 allocation_events_max=2 allocated_bytes_mean=40 deterministic=true correctness=passed
resource_graph_matrix_summary: case=forceatlas2_components_50k operation=forceatlas2 nodes=50000 edges=50000 runs=3 warmup_runs=1 wall_min_secs=3.440516872 wall_mean_secs=3.556778006 wall_max_secs=3.640536777 wall_range_secs=0.200019905 wall_stddev_secs=0.084830393 cpu_user_mean_secs=3.520000000 cpu_system_mean_secs=0.033333333 peak_rss_process_mean_kib=68861 peak_rss_delta_min_kib=42736 peak_rss_delta_mean_kib=42796 peak_rss_delta_max_kib=42848 allocation_events_min=2017338 allocation_events_mean=2017338.000 allocation_events_max=2017338 allocated_bytes_mean=161470294 deterministic=true correctness=passed
resource_graph_matrix_summary: case=vos_ring_2k operation=vos nodes=2000 edges=2000 runs=3 warmup_runs=1 wall_min_secs=0.355985020 wall_mean_secs=0.356591678 wall_max_secs=0.357665173 wall_range_secs=0.001680153 wall_stddev_secs=0.000761219 cpu_user_mean_secs=0.353333333 cpu_system_mean_secs=0.000000000 peak_rss_process_mean_kib=6192 peak_rss_delta_min_kib=1464 peak_rss_delta_mean_kib=1541 peak_rss_delta_max_kib=1584 allocation_events_min=16042 allocation_events_mean=16042.000 allocation_events_max=16042 allocated_bytes_mean=2747310 deterministic=true correctness=passed
resource_graph_matrix_summary: case=fruchterman_reingold_ring_1k operation=fruchterman_reingold nodes=1000 edges=1000 runs=3 warmup_runs=1 wall_min_secs=0.261407396 wall_mean_secs=0.261501999 wall_max_secs=0.261661539 wall_range_secs=0.000254143 wall_stddev_secs=0.000113460 cpu_user_mean_secs=0.260000000 cpu_system_mean_secs=0.000000000 peak_rss_process_mean_kib=4780 peak_rss_delta_min_kib=412 peak_rss_delta_mean_kib=472 peak_rss_delta_max_kib=532 allocation_events_min=6030 allocation_events_mean=6030.000 allocation_events_max=6030 allocated_bytes_mean=853599 deterministic=true correctness=passed
resource_graph_matrix_summary: case=viewport_query_50k_200k operation=viewport_query nodes=50000 edges=200000 runs=3 warmup_runs=1 wall_min_secs=0.306047459 wall_mean_secs=0.311046191 wall_max_secs=0.319080586 wall_range_secs=0.013033127 wall_stddev_secs=0.005737423 cpu_user_mean_secs=0.303333333 cpu_system_mean_secs=0.006666667 peak_rss_process_mean_kib=97780 peak_rss_delta_min_kib=13796 peak_rss_delta_mean_kib=13909 peak_rss_delta_max_kib=13988 allocation_events_min=200066 allocation_events_mean=200066.000 allocation_events_max=200066 allocated_bytes_mean=15633422 deterministic=true correctness=passed
resource_graph_matrix_summary: case=render_png_300dpi operation=render_png nodes=256 edges=512 runs=3 warmup_runs=1 wall_min_secs=2.006009178 wall_mean_secs=2.011287837 wall_max_secs=2.021410220 wall_range_secs=0.015401042 wall_stddev_secs=0.007159808 cpu_user_mean_secs=1.963333333 cpu_system_mean_secs=0.040000000 peak_rss_process_mean_kib=102581 peak_rss_delta_min_kib=98544 peak_rss_delta_mean_kib=98577 peak_rss_delta_max_kib=98616 allocation_events_min=545 allocation_events_mean=545.000 allocation_events_max=545 allocated_bytes_mean=188604544 deterministic=true correctness=passed
resource_graph_matrix_summary: case=render_png_600dpi operation=render_png nodes=256 edges=512 runs=3 warmup_runs=1 wall_min_secs=8.008432994 wall_mean_secs=8.016586754 wall_max_secs=8.030074851 wall_range_secs=0.021641857 wall_stddev_secs=0.009606729 cpu_user_mean_secs=7.846666667 cpu_system_mean_secs=0.163333333 peak_rss_process_mean_kib=399353 peak_rss_delta_min_kib=395276 peak_rss_delta_mean_kib=395340 peak_rss_delta_max_kib=395436 allocation_events_min=547 allocation_events_mean=547.000 allocation_events_max=547 allocated_bytes_mean=754479358 deterministic=true correctness=passed
```

Catatan pembacaan: overshoot instrumentasi paling terlihat pada Louvain 50k
(8.747 s instrumented vs 6.028 s uninstrumented pada dispatch `52125964389`)
dan render (2.0/8.0 s instrumented vs 0.210/0.808 s uninstrumented pada
`dpi_matrix`) karena counter atomik per alokasi; pada operasi yang
hemat alokasi (precancelled, FR, VOS) overshoot praktis tidak terlihat.
Job `161191560225` (operation-isolated RIS/dedup) dan job `161191560362`
(process-level RIS) pada dispatch yang sama juga **SUCCESS** kembali
(33/11 dan 3/1), artifact masing-masing `17984186138` / `17984012954`
(`expired=false`).

Artifact `benchmark-resource-graph-log` ID `17983348471` (4.485 byte,
`expired=false`);
unduhan ZIP artifact gagal EOF dari sandbox, sehingga annotation dan gate
adalah bukti, bukan isi ZIP.

## Limits

- Satu runner (ubuntu-latest), satu commit; bukan baseline lintas-runner dan
  bukan SLO. Variasi runner 1.3–1.5× material (lihat
  `docs/benchmarks/louvain-matrix.md`).
- Wall-clock terinstrumentasi bukan baseline absolut; untuk angka
  uninstrumented lihat matrix `scale_*`.
- VOS/FR hanya 2k/1k dengan 10 iterasi; Louvain ring 50k adalah kasus skala
  produksi, FA2 memakai 10 iterasi Barnes–Hut seperti matrix FA2.
- Fresh-child cold-start memasukkan startup proses dan page-in fixture;
  `peak_rss_delta_kib` melaporkan kenaikan HWM selama operasi saja.
- Angka tidak berlaku untuk Android; Android throttling/limits di ADR-0025.
- Fixture nyata tetap `not-started` (license review); kasus ini sintetis.

## Reproduction

```
cargo test -p bibsna-core --locked --test resource_graph_matrix -- \
  --exact resource_graph_matrix --ignored --nocapture --test-threads=1
```

Memerlukan Ubuntu (procfs, `getconf CLK_TCK` di workflow). Non-Linux akan
panic pada pembacaan procfs (hard failure by design, tidak melaporkan nol).
