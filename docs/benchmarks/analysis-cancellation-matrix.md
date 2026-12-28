# Analysis cancellation latency matrix — master §26 increment

Status: **verified for one actual CI dispatch**. Angka berikut dibaca dari
annotation CI job `161204295591` pada dispatch
[`52132673197`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52132673197)
(head `29bfad7cb594b32b69489ad40db8f40aacd2785b`, input `cancellation=true`),
bukan dari estimasi atau durasi job. Matrix ini melengkapi
[`cancellation-latency.md`](cancellation-latency.md) (Louvain),
[`layout-cancellation-matrix.md`](layout-cancellation-matrix.md) (empat
layout), dan [`import-cancellation-matrix.md`](import-cancellation-matrix.md)
(tujuh format import) dengan permukaan analisis non-import/non-layout/non-Louvain
 yang kooperatif dibatalkan.

## Cakupan dan definisi metrik

Test opt-in `scale_analysis_cancellation_latency` di `bibsna-algo`
(`rust/crates/bibsna-algo/tests/analysis_cancellation_matrix.rs`) menjalankan
dua kasus, masing-masing dengan satu warm-up dan tiga sampel terukur pada
delay `1 ms`, `5 ms`, dan `20 ms` (total 18 sampel/6 kombinasi case-delay):

| Kasus | Fixture | Operasi |
|---|---|---|
| `betweenness_exact` | Ring tak berarah 20.000 node/20.000 edge, seed `42`, `normalized=true`, `sample_sources=None` (exact all-sources Brandes) | `bibsna_algo::betweenness` |
| `leiden` | Ring tak berarah 50.000 node/50.000 edge, resolution `1.0`, seed `42` | `bibsna_algo::leiden` |

Fixture ring 20k dipilih untuk betweenness agar kasus delay 20 ms tetap
superseded wall-clock-nya di atas delay pembatalan bahkan pada runner yang
lebih cepat (run pertama dengan ring 10k selesai dalam ~18–21 ms, hanya ~1 ms
di atas delay 20 ms; ring 20k memberi margin ~4×). Leiden memakai ring 50k
untuk sejajar dengan fixture Louvain.

Thread canceller mengambil timestamp segera sebelum
`CancellationToken::cancel()`. `total_secs` mengukur panggilan publik sampai
kembali; `cancel_latency_secs` mengukur timestamp request cancellation sampai
job kembali dengan `AlgoError::Cancelled`. Graph construction dan join thread
tidak termasuk dalam kedua metrik tersebut. Correctness berarti error
terstruktur `Cancelled` dan token memang berada dalam state cancelled; timing
tidak diklaim deterministik. Fixture dan index internal dibangun sebelum region
terukur (catatan: index `IndexedGraph` betweenness adalah bagian dari
panggilan, sesuai matrix import/layout).

Catatan struktural: token antara lain diperiksa per-node di dalam sweep
local-moving Leiden dan per blok 50 source di dalam sweep betweenness; waktu
sebelum pemeriksaan pertama (misalnya konstruksi struktur internal sebelum
pass pertama) ikut terhitung dalam `cancel_latency_secs`. Karena itu latency
pada run ini cukup besar relatif terhadap delay: yang diukur adalah waktu
sampai job menemukan token yang sudah dicancel, bukan waktu reaksi token.

## Reproduksi

```text
cargo test -p bibsna-algo --locked --test analysis_cancellation_matrix -- \
  --ignored scale_analysis_cancellation_latency --nocapture --test-threads=1
```

Dispatch CI menggunakan input `cancellation=true`; job opt-in
`Cancellation latency benchmark` menjalankan matrix Louvain, layout,
paper-import, dan analysis, lalu gate kelengkapan (18 sampel/6 kasus) dan
mengunggah artifact `benchmark-analysis-cancellation-latency-log`.

## Hasil aktual

Semua nilai dalam detik. `Cancel min–max` dan `Cancel mean` mencakup tiga
sampel terukur; `build_elapsed_secs` = 0.078951101.

| Kasus | delay | Total min–max | Total mean | Cancel min–max | Cancel mean | Cancel range |
|---|---|---|---|---|---|---|
| `betweenness_exact` | 1 ms | 0.025133598–0.026865666 | 0.026197678 | 0.024048553–0.025774956 | 0.025084038 | 0.001726403 |
| `betweenness_exact` | 5 ms | 0.031024041–0.042106592 | 0.038140282 | 0.025905263–0.036939861 | 0.032953553 | 0.011034598 |
| `betweenness_exact` | 20 ms | 0.025777280–0.026712488 | 0.026114574 | 0.005681891–0.006617385 | 0.006018953 | 0.000935494 |
| `leiden` | 1 ms | 0.091546243–0.095108649 | 0.093105776 | 0.090419483–0.093982630 | 0.091977297 | 0.003563147 |
| `leiden` | 5 ms | 0.091758298–0.092642263 | 0.092210893 | 0.086625751–0.087519172 | 0.087080533 | 0.000893421 |
| `leiden` | 20 ms | 0.092879293–0.094160034 | 0.093465115 | 0.072739346–0.074013716 | 0.073319984 | 0.001274370 |

Seluruh kasus: `runs=3`, `warmup_runs=1`, `correctness=passed cancelled=true`.
Completeness gate CI lulus dengan **18 samples, 6 cases**. Artifact
`benchmark-analysis-cancellation-latency-log` ID `17985995443`
(`expired=false`).

## Annotasi mentah

```
scale_analysis_cancellation_latency_summary: case=betweenness_exact nodes=20000 edges=20000 delay=delay_1ms runs=3 warmup_runs=1 min_total_secs=0.025133598 max_total_secs=0.026865666 mean_total_secs=0.026197678 min_cancel_latency_secs=0.024048553 max_cancel_latency_secs=0.025774956 mean_cancel_latency_secs=0.025084038 range_cancel_latency_secs=0.001726403 build_elapsed_secs=0.078951101 correctness=passed cancelled=true
scale_analysis_cancellation_latency_summary: case=betweenness_exact nodes=20000 edges=20000 delay=delay_5ms runs=3 warmup_runs=1 min_total_secs=0.031024041 max_total_secs=0.042106592 mean_total_secs=0.038140282 min_cancel_latency_secs=0.025905263 max_cancel_latency_secs=0.036939861 mean_cancel_latency_secs=0.032953553 range_cancel_latency_secs=0.011034598 build_elapsed_secs=0.078951101 correctness=passed cancelled=true
scale_analysis_cancellation_latency_summary: case=betweenness_exact nodes=20000 edges=20000 delay=delay_20ms runs=3 warmup_runs=1 min_total_secs=0.025777280 max_total_secs=0.026712488 mean_total_secs=0.026114574 min_cancel_latency_secs=0.005681891 max_cancel_latency_secs=0.006617385 mean_cancel_latency_secs=0.006018953 range_cancel_latency_secs=0.000935494 build_elapsed_secs=0.078951101 correctness=passed cancelled=true
scale_analysis_cancellation_latency_summary: case=leiden nodes=50000 edges=50000 delay=delay_1ms runs=3 warmup_runs=1 min_total_secs=0.091546243 max_total_secs=0.095108649 mean_total_secs=0.093105776 min_cancel_latency_secs=0.090419483 max_cancel_latency_secs=0.093982630 mean_cancel_latency_secs=0.091977297 range_cancel_latency_secs=0.003563147 build_elapsed_secs=0.078951101 correctness=passed cancelled=true
scale_analysis_cancellation_latency_summary: case=leiden nodes=50000 edges=50000 delay=delay_5ms runs=3 warmup_runs=1 min_total_secs=0.091758298 max_total_secs=0.092642263 mean_total_secs=0.092210893 min_cancel_latency_secs=0.086625751 max_cancel_latency_secs=0.087519172 mean_cancel_latency_secs=0.087080533 range_cancel_latency_secs=0.000893421 build_elapsed_secs=0.078951101 correctness=passed cancelled=true
scale_analysis_cancellation_latency_summary: case=leiden nodes=50000 edges=50000 delay=delay_20ms runs=3 warmup_runs=1 min_total_secs=0.092879293 max_total_secs=0.094160034 mean_total_secs=0.093465115 min_cancel_latency_secs=0.072739346 max_cancel_latency_secs=0.074013716 mean_cancel_latency_secs=0.073319984 range_cancel_latency_secs=0.001274370 build_elapsed_secs=0.078951101 correctness=passed cancelled=true
```

## Batas

- Satu runner (ubuntu-latest), satu commit; bukan SLO dan bukan baseline
  lintas-runner; scheduling cancellation tidak diklaim deterministik.
- Ring sintetis; bukan fixture bibliographic nyata (license review).
- `cancel_latency_secs` mencakup waktu sampai pemeriksaan token pertama di
  dalam operasi, bukan hanya waktu reaksi `token.check()`; perbandingan
  lintas operasi harus membaca kedua metrik.
- Export besar `.map` 50k kini diukur cancellation-nya pada dispatch
  `52170829691` (dua jalur, 18/6); lihat
  [`export-cancellation-matrix.md`](export-cancellation-matrix.md). Export
  dokumen SVG/PDF/PNG kini tercakup di dispatch `52242508545` — lihat [`document-export-cancellation-matrix.md`](document-export-cancellation-matrix.md); KDE kini tercakup di dispatch `52239169873` — lihat [`kde-cancellation-matrix.md`](kde-cancellation-matrix.md).
