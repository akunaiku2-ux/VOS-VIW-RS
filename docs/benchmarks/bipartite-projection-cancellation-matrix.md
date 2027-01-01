# Bipartite projection cancellation latency matrix — master §26 increment

Status: **verified for one actual CI dispatch**. Angka berikut dibaca dari
annotation CI job `161519065934` pada dispatch
[`52231112628`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52231112628)
(head `6e403fe`, input `cancellation=true`), bukan dari estimasi atau durasi
job. Matrix ini melengkapi
[`cancellation-latency.md`](cancellation-latency.md) (Louvain),
[`layout-cancellation-matrix.md`](layout-cancellation-matrix.md) (empat
layout), [`import-cancellation-matrix.md`](import-cancellation-matrix.md)
(tujuh format import), [`analysis-cancellation-matrix.md`](analysis-cancellation-matrix.md)
(betweenness & Leiden), dan [`export-cancellation-matrix.md`](export-cancellation-matrix.md)
(export `.map` dua jalur) dengan permukaan netgen `bipartite_projection_cancellable`
(ADR-0026).

## Cakupan dan definisi metrik

Test opt-in `scale_bipartite_projection_cancellation_latency` di `bibsna-netgen`
(`rust/crates/bibsna-netgen/tests/bipartite_projection_cancellation_matrix.rs`)
menjalankan dua kasus, masing-masing dengan satu warm-up dan tiga sampel
terukur pada delay `1 ms`, `5 ms`, dan `20 ms` (total 18 sampel/6 kombinasi
case-delay):

| Kasus | Fixture | Mode |
|---|---|---|
| `projection_raw_2k` | 2.000 entitas kiri (`term-NNNN`), 25.000 edge terbobot ke pool 8.000 dokumen (`doc-NNNNN`), index arithmetic deterministik, tanpa duplikat elimination | `ProjectionMode::Raw` |
| `projection_cosine_2k` | korpus yang sama | `ProjectionMode::Cosine` |

Keduanya memakai `bipartite_projection_cancellable` end-to-end: token
diperiksa di entry, per 1.024 edge pada fase agregasi, per 1.024 node pada
fase pembuatan node/atribut, per 1.024 offset pada fase enumerasi & inner
product/Jaccard loop, dan per pasangan kiri (`token.check()?` di loop
luar pasangan). Fixture dibangun deterministik sebelum region terukur;
thread canceller mengambil timestamp segera sebelum
`CancellationToken::cancel()`. `total_secs` mengukur panggilan publik sampai
kembali; `cancel_latency_secs` mengukur timestamp request cancellation sampai
job kembali dengan `NetgenError::Cancelled`. Correctness berarti error
terstruktur `Cancelled` dan token memang berada dalam state cancelled;
timing tidak diklaim deterministik.

Catatan pembacaan: fixture hanya ~2.000 left entities sehingga total waktu
panggilan pra-cancel hanya ~2–25 ms — justru berguna untuk membuktikan
kontrak cancellation pada operasi netgen yang relatif singkat. Operasi
**tidak pernah selesai** pada kasus terukur (selalu `Cancelled` karena delay
≥ 1 ms jatuh di dalam fase pasangan), sehingga angka ini mengukur reaksi
token pada operasi singkat, bukan batas bawah runtime produksi.

## Reproduksi

```text
cargo test -p bibsna-netgen --locked --test bipartite_projection_cancellation_matrix -- \
  --ignored scale_bipartite_projection_cancellation_latency --nocapture --test-threads=1
```

Dispatch CI menggunakan input `cancellation=true`; job opt-in
`Cancellation latency benchmark` menjalankan matrix Louvain, layout,
paper-import, analysis, export, dan projection, lalu gate kelengkapan
(18 sampel/6 kasus) dan mengunggah artifact
`benchmark-bipartite-projection-cancellation-latency-log`.

## Hasil aktual

Semua nilai dalam detik. `Cancel min–max` dan `Cancel mean` mencakup tiga
sampel terukur; `build_elapsed_secs` = 0.006027928.

| Kasus | delay | Total min–max | Total mean | Cancel min–max | Cancel mean | Cancel range |
|---|---|---|---|---|---|---|
| `projection_raw_2k` | 1 ms | 0.002192383–0.003090030 | 0.002660036 | 0.001103731–0.001616006 | 0.001309643 | 0.000512275 |
| `projection_raw_2k` | 5 ms | 0.006137184–0.006942589 | 0.006672244 | 0.001050012–0.001859425 | 0.001586408 | 0.000809413 |
| `projection_raw_2k` | 20 ms | 0.023408761–0.024167898 | 0.023685908 | 0.003298452–0.004061305 | 0.003578718 | 0.000762853 |
| `projection_cosine_2k` | 1 ms | 0.002193425–0.002256534 | 0.002233658 | 0.001099926–0.001180868 | 0.001148340 | 0.000080942 |
| `projection_cosine_2k` | 5 ms | 0.006159375–0.006951495 | 0.006447450 | 0.001068667–0.001867750 | 0.001359959 | 0.000799083 |
| `projection_cosine_2k` | 20 ms | 0.023560436–0.024857394 | 0.024038247 | 0.003451179–0.004433626 | 0.003824374 | 0.000982447 |

Seluruh kasus: `runs=3`, `warmup_runs=1`, `correctness=passed cancelled=true`.
Completeness gate CI lulus dengan **18 samples, 6 cases**.
Job `fmt/clippy/test/deny/audit` pada head yang sama juga **SUCCESS**.
Artifact `benchmark-bipartite-projection-cancellation-latency-log` ID
`18023559203` (`expired=false`).

## Annotasi mentah

```
scale_bipartite_projection_cancellation_latency_summary: case=projection_raw_2k left_entities=2000 edges=25000 delay=delay_1ms runs=3 warmup_runs=1 min_total_secs=0.002192383 max_total_secs=0.003090030 mean_total_secs=0.002660036 min_cancel_latency_secs=0.001103731 max_cancel_latency_secs=0.001616006 mean_cancel_latency_secs=0.001309643 range_cancel_latency_secs=0.000512275 build_elapsed_secs=0.006027928 correctness=passed cancelled=true
scale_bipartite_projection_cancellation_latency_summary: case=projection_raw_2k left_entities=2000 edges=25000 delay=delay_5ms runs=3 warmup_runs=1 min_total_secs=0.006137184 max_total_secs=0.006942589 mean_total_secs=0.006672244 min_cancel_latency_secs=0.001050012 max_cancel_latency_secs=0.001859425 mean_cancel_latency_secs=0.001586408 range_cancel_latency_secs=0.000809413 build_elapsed_secs=0.006027928 correctness=passed cancelled=true
scale_bipartite_projection_cancellation_latency_summary: case=projection_raw_2k left_entities=2000 edges=25000 delay=delay_20ms runs=3 warmup_runs=1 min_total_secs=0.023408761 max_total_secs=0.024167898 mean_total_secs=0.023685908 min_cancel_latency_secs=0.003298452 max_cancel_latency_secs=0.004061305 mean_cancel_latency_secs=0.003578718 range_cancel_latency_secs=0.000762853 build_elapsed_secs=0.006027928 correctness=passed cancelled=true
scale_bipartite_projection_cancellation_latency_summary: case=projection_cosine_2k left_entities=2000 edges=25000 delay=delay_1ms runs=3 warmup_runs=1 min_total_secs=0.002193425 max_total_secs=0.002256534 mean_total_secs=0.002233658 min_cancel_latency_secs=0.001099926 max_cancel_latency_secs=0.001180868 mean_cancel_latency_secs=0.001148340 range_cancel_latency_secs=0.000080942 build_elapsed_secs=0.006027928 correctness=passed cancelled=true
scale_bipartite_projection_cancellation_latency_summary: case=projection_cosine_2k left_entities=2000 edges=25000 delay=delay_5ms runs=3 warmup_runs=1 min_total_secs=0.006159375 max_total_secs=0.006951495 mean_total_secs=0.006447450 min_cancel_latency_secs=0.001068667 max_cancel_latency_secs=0.001867750 mean_cancel_latency_secs=0.001359959 range_cancel_latency_secs=0.000799083 build_elapsed_secs=0.006027928 correctness=passed cancelled=true
scale_bipartite_projection_cancellation_latency_summary: case=projection_cosine_2k left_entities=2000 edges=25000 delay=delay_20ms runs=3 warmup_runs=1 min_total_secs=0.023560436 max_total_secs=0.024857394 mean_total_secs=0.024038247 min_cancel_latency_secs=0.003451179 max_cancel_latency_secs=0.004433626 mean_cancel_latency_secs=0.003824374 range_cancel_latency_secs=0.000982447 build_elapsed_secs=0.006027928 correctness=passed cancelled=true
```

## Batas

- Satu runner (ubuntu-latest), satu commit; bukan SLO dan bukan baseline
  lintas-runner; scheduling cancellation tidak diklaim deterministik.
- Korpus sintetis; bukan fixture bibliographic nyata (license review).
- `cancel_latency_secs` mencakup waktu sampai pemeriksaan token pertama di
  dalam fase berjalan; gap antar-check di loop pasangan adalah 256
  iterasi-dalam (masing-masing iterasi = iterasi atas map co-occurrence sisi
  kiri, ukurannya tergantung degree), jadi angka milidetik pada delay
  20 ms mencerminkan beban iterasi 256 elemen, bukan waktu reaksi token murni.
- `bipartite_projection` (tanpa token) sengaja tetap ada; matrix ini hanya
  mengukur jalur `_cancellable`.
- `match_cited_references` (fuzzy reference matching) juga cancellable per
  referensi, tetapi belum memiliki matrix terukur; belum direncanakan karena
  pekerjaan per referensi sangat kecil (latency ≈ gap satu referensi).
- KDE heatmap dan render dokumen SVG/PDF/PNG kini memiliki matrix
  (`52239169873`, lihat
  [`kde-cancellation-matrix.md`](kde-cancellation-matrix.md), dan
  `52242508545`, lihat
  [`document-export-cancellation-matrix.md`](document-export-cancellation-matrix.md));
  ego network kini tercakup (matrix cancellation dispatch
  `52253262295`, 18/6; resource dispatch `52250960578`, 45/15); OQL penuh
  melalui jaringan tetap gap — lihat daftar gap di
  [`section26-coverage.md`](section26-coverage.md).
