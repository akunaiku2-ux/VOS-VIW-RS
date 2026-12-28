# Export cancellation latency matrix — master §26 increment

Status: **verified for one actual CI dispatch**. Angka berikut dibaca dari
annotation CI job `161325527146` pada dispatch
[`52170829691`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52170829691)
(head `c6af6c8`, input `cancellation=true`), bukan dari estimasi atau durasi
job. Matrix ini melengkapi
[`cancellation-latency.md`](cancellation-latency.md) (Louvain),
[`layout-cancellation-matrix.md`](layout-cancellation-matrix.md) (empat
layout), [`import-cancellation-matrix.md`](import-cancellation-matrix.md)
(tujuh format import), dan [`analysis-cancellation-matrix.md`](analysis-cancellation-matrix.md)
(betweenness & Leiden) dengan permukaan export dokumenter besar.

## Cakupan dan definisi metrik

Test opt-in `scale_export_cancellation_latency` di `bibsna-render`
(`rust/crates/bibsna-render/tests/export_cancellation_matrix.rs`) menjalankan
dua kasus, masing-masing dengan satu warm-up dan tiga sampel terukur pada
delay `1 ms`, `5 ms`, dan `20 ms` (total 18 sampel/6 kombinasi case-delay):

| Kasus | Fixture | Operasi |
|---|---|---|
| `export_vosviewer_map_positions_50k` | Ring tak berarah 50.000 node/50.000 edge, label angka, tanpa atribut | `export_vosviewer_map_cancellable` dengan positions eksplisit |
| `export_vosviewer_map_attributes_50k` | Ring tak berarah 50.000 node/50.000 edge, atribut Number `x` (index % 250), `y` (index / 250), `cluster` (index % 8), `weight` (1 + index % 5) | `export_vosviewer_map_cancellable` tanpa positions (jalur atribut) |

Keduanya adalah loop kooperatif nyata: token diperiksa per-node setiap 256
node di loop penulisan dokumen dan pada stride terbatas di dalam perhitungan
incident strength, sehingga kasus menguji permukaan export end-to-end
(dokumen `.map` VOSviewer), bukan probe token. Graph dan positions dibangun
sebelum region terukur; thread canceller mengambil timestamp segera sebelum
`CancellationToken::cancel()`. `total_secs` mengukur panggilan publik sampai
kembali; `cancel_latency_secs` mengukur timestamp request cancellation sampai
job kembali dengan `RenderError::Cancelled`. Correctness berarti error
terstruktur `Cancelled` dan token memang berada dalam state cancelled;
timing tidak diklaim deterministik.

## Reproduksi

```text
cargo test -p bibsna-render --locked --test export_cancellation_matrix -- \
  --ignored scale_export_cancellation_latency --nocapture --test-threads=1
```

Dispatch CI menggunakan input `cancellation=true`; job opt-in
`Cancellation latency benchmark` menjalankan matrix Louvain, layout,
paper-import, analysis, dan export, lalu gate kelengkapan (18 sampel/6 kasus)
dan mengunggah artifact `benchmark-export-cancellation-latency-log`.

## Hasil aktual

Semua nilai dalam detik. `Cancel min–max` dan `Cancel mean` mencakup tiga
sampel terukur; `build_elapsed_secs` = 0.257407743.

| Kasus | delay | Total min–max | Total mean | Cancel min–max | Cancel mean | Cancel range |
|---|---|---|---|---|---|---|
| `export_vosviewer_map_positions_50k` | 1 ms | 0.038139064–0.039287543 | 0.038748417 | 0.037026015–0.038168736 | 0.037627190 | 0.001142721 |
| `export_vosviewer_map_positions_50k` | 5 ms | 0.038819395–0.040022313 | 0.039268821 | 0.033685987–0.034861426 | 0.034130082 | 0.001175439 |
| `export_vosviewer_map_positions_50k` | 20 ms | 0.038289221–0.038870371 | 0.038568664 | 0.018139335–0.018729318 | 0.018423935 | 0.000589983 |
| `export_vosviewer_map_attributes_50k` | 1 ms | 0.065614190–0.066525691 | 0.066184888 | 0.064473231–0.065394957 | 0.065052925 | 0.000921726 |
| `export_vosviewer_map_attributes_50k` | 5 ms | 0.065336884–0.065893669 | 0.065663787 | 0.060200401–0.060724049 | 0.060520301 | 0.000523648 |
| `export_vosviewer_map_attributes_50k` | 20 ms | 0.065325257–0.066199714 | 0.065805333 | 0.045132702–0.046056893 | 0.045640846 | 0.000924191 |

Seluruh kasus: `runs=3`, `warmup_runs=1`, `correctness=passed cancelled=true`.
Completeness gate CI lulus dengan **18 samples, 6 cases**. Artifact
`benchmark-export-cancellation-latency-log` ID `18000436241`
(`expired=false`).

## Annotasi mentah

```
scale_export_cancellation_latency_summary: case=export_vosviewer_map_positions_50k nodes=50000 edges=50000 delay=delay_1ms runs=3 warmup_runs=1 min_total_secs=0.038139064 max_total_secs=0.039287543 mean_total_secs=0.038748417 min_cancel_latency_secs=0.037026015 max_cancel_latency_secs=0.038168736 mean_cancel_latency_secs=0.037627190 range_cancel_latency_secs=0.001142721 build_elapsed_secs=0.257407743 correctness=passed cancelled=true
scale_export_cancellation_latency_summary: case=export_vosviewer_map_positions_50k nodes=50000 edges=50000 delay=delay_5ms runs=3 warmup_runs=1 min_total_secs=0.038819395 max_total_secs=0.040022313 mean_total_secs=0.039268821 min_cancel_latency_secs=0.033685987 max_cancel_latency_secs=0.034861426 mean_cancel_latency_secs=0.034130082 range_cancel_latency_secs=0.001175439 build_elapsed_secs=0.257407743 correctness=passed cancelled=true
scale_export_cancellation_latency_summary: case=export_vosviewer_map_positions_50k nodes=50000 edges=50000 delay=delay_20ms runs=3 warmup_runs=1 min_total_secs=0.038289221 max_total_secs=0.038870371 mean_total_secs=0.038568664 min_cancel_latency_secs=0.018139335 max_cancel_latency_secs=0.018729318 mean_cancel_latency_secs=0.018423935 range_cancel_latency_secs=0.000589983 build_elapsed_secs=0.257407743 correctness=passed cancelled=true
scale_export_cancellation_latency_summary: case=export_vosviewer_map_attributes_50k nodes=50000 edges=50000 delay=delay_1ms runs=3 warmup_runs=1 min_total_secs=0.065614190 max_total_secs=0.066525691 mean_total_secs=0.066184888 min_cancel_latency_secs=0.064473231 max_cancel_latency_secs=0.065394957 mean_cancel_latency_secs=0.065052925 range_cancel_latency_secs=0.000921726 build_elapsed_secs=0.257407743 correctness=passed cancelled=true
scale_export_cancellation_latency_summary: case=export_vosviewer_map_attributes_50k nodes=50000 edges=50000 delay=delay_5ms runs=3 warmup_runs=1 min_total_secs=0.065336884 max_total_secs=0.065893669 mean_total_secs=0.065663787 min_cancel_latency_secs=0.060200401 max_cancel_latency_secs=0.060724049 mean_cancel_latency_secs=0.060520301 range_cancel_latency_secs=0.000523648 build_elapsed_secs=0.257407743 correctness=passed cancelled=true
scale_export_cancellation_latency_summary: case=export_vosviewer_map_attributes_50k nodes=50000 edges=50000 delay=delay_20ms runs=3 warmup_runs=1 min_total_secs=0.065325257 max_total_secs=0.066199714 mean_total_secs=0.065805333 min_cancel_latency_secs=0.045132702 max_cancel_latency_secs=0.046056893 mean_cancel_latency_secs=0.045640846 range_cancel_latency_secs=0.000924191 build_elapsed_secs=0.257407743 correctness=passed cancelled=true
```

## Batas

- Satu runner (ubuntu-latest), satu commit; bukan SLO dan bukan baseline
  lintas-runner; scheduling cancellation tidak diklaim deterministik.
- Ring sintetis; bukan fixture bibliographic nyata (license review).
- `cancel_latency_secs` mencakup waktu sampai pemeriksaan token pertama di
  dalam operasi, bukan hanya waktu reaksi `token.check()`; perbandingan
  lintas operasi harus membaca kedua metrik.
- `export_vosviewer_map_cancellable` mencakup incident strength dan penulisan
  dokumen; jalur export non-cancellable (`export_graph` GEXF/GraphML/GML/
  Pajek/edge-CSV/VOSviewer JSON belum diukur cancellation-nya); KDE kini
  tercakup di dispatch `52239169873` — lihat
  [`kde-cancellation-matrix.md`](kde-cancellation-matrix.md); render dokumen
  SVG/PDF/PNG kini tercakup di dispatch `52242508545` — lihat
  [`document-export-cancellation-matrix.md`](document-export-cancellation-matrix.md). PNG dirender oleh pipeline yang sama dengan
  `render_png_with_dpi` pada benchmark DPI opt-in; belum dipastikan
  cancellable.
- Jalur atribut lebih lambat daripada jalur positions karena biaya validasi
  dan konversi atribut Number per node; keduanya tetap dalam urutan puluhan
  milidetik untuk 50k node di runner ini.
