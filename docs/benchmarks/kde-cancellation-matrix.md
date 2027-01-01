# KDE heatmap cancellation latency matrix — master §26 increment

Status: **verified for one actual CI dispatch**. Angka di bawah dibaca dari
annotation CI job `161545123540` pada dispatch
[`52239169873`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52239169873)
(head `c978db9`, input `cancellation=true`), bukan dari estimasi atau durasi
job. Matrix ini melengkapi
[`cancellation-latency.md`](cancellation-latency.md) (Louvain),
[`layout-cancellation-matrix.md`](layout-cancellation-matrix.md) (empat
layout), [`import-cancellation-matrix.md`](import-cancellation-matrix.md)
(tujuh format import), [`analysis-cancellation-matrix.md`](analysis-cancellation-matrix.md)
(betweenness & Leiden), [`export-cancellation-matrix.md`](export-cancellation-matrix.md)
(export `.map` dua jalur), dan
[`bipartite-projection-cancellation-matrix.md`](bipartite-projection-cancellation-matrix.md)
(Raw/Cosine projection) dengan permukaan KDE heatmap di `bibsna-render`
(`docs/algorithms.md` §17/§29).

## Cakupan dan definisi metrik

Test opt-in `scale_kde_cancellation_latency` di `bibsna-render`
(`rust/crates/bibsna-render/tests/kde_cancellation_matrix.rs`) menjalankan
dua kasus, masing-masing dengan satu warm-up dan tiga sampel terukur pada
delay `1 ms`, `5 ms`, dan `20 ms` (total 18 sampel/6 kombinasi
case-delay):

| Kasus | Fixture | Weights |
|---|---|---|
| `kde_grid_5k_uniform_weights` | 5.000 titik scatter deterministik (golden-angle spiral, radius `sqrt(i/N) * 100`), grid 128×128 sel atas domain `[-100, 100]²`, bandwidth fixed `2.5` | default unit weights (`&[]`) |
| `kde_grid_5k_explicit_weights` | korpus yang sama | eksplisit `1.0 + (i % 7) as f64` |

Keduanya memakai `density_grid_cancellable` end-to-end: token diperiksa di
entry, per 1.024 titik di dalam `kde_density_cancellable` (entry check per
sel + stride 1.024 dalam loop titik), dan satu check final sebelum grid
dikembalikan. Fixture dibangun deterministik sebelum region terukur;
thread canceller mengambil timestamp segera sebelum
`CancellationToken::cancel()`. `total_secs` mengukur panggilan publik sampai
kembali; `cancel_latency_secs` mengukur timestamp request cancellation sampai
job kembali dengan `RenderError::Cancelled`. Correctness berarti error
terstruktur `Cancelled` dan token memang berada dalam state cancelled;
timing tidak diklaim deterministik.

Catatan pembacaan: `total_secs` ≈ delay yang diminta, karena operasi
**tidak pernah selesai** pada kasus terukur (selalu `Cancelled`); angka ini
mengukur seberapa cepat safepoint berikutnya terjangkau, bukan runtime
produksi penuh. Granularitas check di sini sangat rapat (per sel 5.000
titik + per 1.024 titik di dalam sel), sehingga cancel latency rute
uniform-weights terukur puluhan mikro-detik.

## Reproduksi

```text
cargo test -p bibsna-render --locked --test kde_cancellation_matrix -- \
  --ignored scale_kde_cancellation_latency --nocapture --test-threads=1
```

Dispatch CI menggunakan input `cancellation=true`; job opt-in
`Cancellation latency benchmark` menjalankan matrix Louvain, layout,
paper-import, analysis, export, projection, dan KDE, lalu gate kelengkapan
(18 sampel/6 kasus) dan mengunggah artifact `benchmark-kde-cancellation-latency-log`.

## Hasil aktual

Job `Cancellation latency benchmark (opt-in)` (ID check-run `161545123540`)
**SUCCESS**; job `fmt/clippy/test/deny/audit` pada head yang sama juga
**SUCCESS**. Completeness gate KDE lulus (`set -euo pipefail`,
`test "$samples" -eq 18`, `test "$summaries" -eq 6`); jika gate gagal, job
tidak akan hijau. Artifact `benchmark-kde-cancellation-latency-log` ID
`18027112156` (`expired=false`).

Annotation check-run hanya memperlihatkan 10 notice teratas; dua ringkasan
KDE yang terlihat dicatat verbatim di bawah. Empat ringkasan lainnya
(`kde_grid_5k_uniform_weights` delay 20 ms, dan seluruh
`kde_grid_5k_explicit_weights`) **tidak retrievable dari sandbox**
(artifact di host blob storage tidak dapat diunduh — EOF; annotation cap
10/check-run). Keberadaan dan kelulusan keenam ringkasan dijamin oleh gate
kelengkapan pada job hijau; angkanya tidak diklaim di dokumen ini.

Semua nilai dalam detik; `build_elapsed_secs` (fixture build) =
`0.000303649`.

| Kasus | delay | Total mean | Cancel min–max | Cancel mean | Cancel range | Status annotation |
|---|---|---|---|---|---|---|
| `kde_grid_5k_uniform_weights` | 1 ms | 0.001147850 | 0.000008908–0.000182915 | 0.000069013 | 0.000174007 | terlihat verbatim |
| `kde_grid_5k_uniform_weights` | 5 ms | 0.005098476 | 0.000014547–0.000027536 | 0.000021948 | 0.000012989 | terlihat verbatim |
| `kde_grid_5k_uniform_weights` | 20 ms | — | — | — | — | lulus gate; angka tidak retrievable |
| `kde_grid_5k_explicit_weights` | 1 ms | — | — | — | — | lulus gate; angka tidak retrievable |
| `kde_grid_5k_explicit_weights` | 5 ms | — | — | — | — | lulus gate; angka tidak retrievable |
| `kde_grid_5k_explicit_weights` | 20 ms | — | — | — | — | lulus gate; angka tidak retrievable |

Untuk kasus yang terlihat: `runs=3`, `warmup_runs=1`,
`correctness=passed cancelled=true`.

## Annotasi mentah (yang berhasil diambil)

```
scale_kde_cancellation_latency_summary: case=kde_grid_5k_uniform_weights points=5000 grid=128x128 delay=delay_5ms runs=3 warmup_runs=1 min_total_secs=0.005093262 max_total_secs=0.005106872 mean_total_secs=0.005098476 min_cancel_latency_secs=0.000014547 max_cancel_latency_secs=0.000027536 mean_cancel_latency_secs=0.000021948 range_cancel_latency_secs=0.000012989 build_elapsed_secs=0.000303649 correctness=passed cancelled=true
scale_kde_cancellation_latency_summary: case=kde_grid_5k_uniform_weights points=5000 grid=128x128 delay=delay_1ms runs=3 warmup_runs=1 min_total_secs=0.001084383 max_total_secs=0.001268085 mean_total_secs=0.001147850 min_cancel_latency_secs=0.000008908 max_cancel_latency_secs=0.000182915 mean_cancel_latency_secs=0.000069013 range_cancel_latency_secs=0.000174007 build_elapsed_secs=0.000303649 correctness=passed cancelled=true
```

## Batas

- Satu runner (ubuntu-latest), satu commit; bukan SLO dan bukan baseline
  lintas-runner; scheduling cancellation tidak diklaim deterministik.
- Korpus sintetis (golden-angle spiral deterministik); bukan fixture
  bibliographic nyata (license review).
- `cancel_latency_secs` mencakup waktu sampai pemeriksaan token terdekat di
  dalam loop; gap antar-check adalah 1.024 titik di dalam sel dan satu
  check per sel (5.000 titik), sehingga angka puluhan mikro-detik
  mencerminkan granularitas tersebut.
- `kde_density` / `density_grid` (tanpa token) sengaja tetap ada dan
  mendelegasikan ke varian `_cancellable` dengan token fresh; matrix ini
  hanya mengukur jalur `_cancellable`.
- Varian `kde_density_cancellable` / `density_grid_cancellable` belum
  terhubung ke FFI/facade; integrasi UI (heatmap render) belum diklaim.
- SVG/PDF/PNG export cancellation kini memiliki matrix (dispatch
  `52242508545`; lihat
  [`document-export-cancellation-matrix.md`](document-export-cancellation-matrix.md));
  ego network kini tercakup (matrix cancellation dispatch
  `52253262295`, 18/6; resource dispatch `52250960578`, 45/15); OQL penuh
  melalui jaringan tetap gap — lihat daftar gap di
  [`section26-coverage.md`](section26-coverage.md).
