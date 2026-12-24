# Viewport scale matrix — master §26 increment

Status: **verified for one actual CI run**. Angka berikut dibaca dari annotation
CI job benchmark `159578976943` pada run [`51627690723`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51627690723),
bukan dari estimasi atau durasi job. Run ini juga menjalankan job CI inti
`159578977348` dengan hasil sukses pada commit yang sama.

## Cakupan dan batas klaim

Test `scale_viewport_matrix` di `bibsna-core` mengukur
`BibSnaEngine::viewport_nodes` pada fixture deterministik dengan **50.000 node**
dan **200.000 edge directed**. Posisi membentuk grid 250×200 dengan koordinat
integer. Edge count dicatat sebagai konteks fixture; benchmark ini **tidak**
menjumlahkan traversal atau query edge. Test ini hanya memanggil
`viewport_nodes` dan tidak memiliki parameter LOD. API flat
`viewport_query` dengan visible-edge buffer dan LOD didokumentasikan terpisah
di ADR-0019 serta bukti matrix-nya di
`docs/benchmarks/viewport-query-evidence.md`.

Fixture dibangun sekali. Waktu konstruksi fixture dicatat terpisah dan tidak
termasuk dalam sampel query. Setiap kasus memiliki satu warm-up dan tiga sampel
terukur. Oracle indeks grid independen memeriksa count dan mapping exact;
ulangan juga dibandingkan untuk determinisme. Seluruh kasus melaporkan
`correctness=passed` dan `deterministic=true`.

## Reproduksi

Commit sumber run: `d7d5bb59ef3dccf46b0795f517615399d80ab2b2`.

```text
cargo test -p bibsna-core --locked --test viewport_matrix -- --ignored scale_viewport_matrix --nocapture
```

## Cases dan hasil aktual

Bounds bersifat inclusive. `min/max/mean/range` adalah statistik tiga sampel
terukur dalam detik; `build_elapsed_secs` adalah waktu konstruksi fixture yang
sama untuk seluruh kasus.

| Case | Bounds `(min_x, max_x, min_y, max_y)` | Visible nodes | Min (s) | Max (s) | Mean (s) | Range (s) |
|---|---|---:|---:|---:|---:|---:|
| `full` | `(0, 249, 0, 199)` | 50.000 | 0.000932746 | 0.001083963 | 0.000994799 | 0.000151217 |
| `quadrant` | `(0, 124, 0, 99)` | 12.500 | 0.000597510 | 0.000693916 | 0.000658923 | 0.000096406 |
| `center` | `(50, 199, 50, 149)` | 15.000 | 0.000616329 | 0.000701467 | 0.000668998 | 0.000085138 |
| `vertical_strip` | `(100, 149, 0, 199)` | 10.000 | 0.000564781 | 0.000649949 | 0.000617500 | 0.000085168 |
| `outside` | `(250, 300, 0, 199)` | 0 | 0.000468196 | 0.000538051 | 0.000512947 | 0.000069855 |

Nilai `build_elapsed_secs` pada kelima ringkasan adalah `0.117537759` s.
Completeness gate CI lulus dengan **15 samples, 5 cases**. Angka tersebut
bersifat informasional untuk satu runner; satu run dan tiga sampel tidak cukup
untuk interval kepercayaan, baseline regresi, atau klaim performa lintas
perangkat.

## Yang masih belum diukur

- Incremental update dan konsumsi buffer oleh AGENT-UI. Query visible edge,
  edge endpoint buffer, dan LOD/zoom telah diukur pada matrix terpisah
  `scale_viewport_query_matrix`; hasil dan batas annotation-nya ada di
  `docs/benchmarks/viewport-query-evidence.md`.
- Peak memory, CPU utilization, allocation count, cancellation latency untuk
  viewport, dan variasi statistik lintas beberapa run/runner. Cancellation
  latency Louvain pada ring 50k dicatat terpisah di
  `docs/benchmarks/cancellation-latency.md`.
- Fixture nyata berskala tetap `not-started`. Import RIS sintetis 20.000 record
  telah diverifikasi pada dispatch aktual `51658588958` (head `0d0e5a9`) dengan
  3 sampel/1 case; detail di `docs/benchmarks/import-matrix.md`. Benchmark
  renderer export 300–600 DPI pada fixture sintetis telah diverifikasi pada
  dispatch aktual `51653982372` (head `4da2f349`) dengan 6 sampel/2 cases; detail
  di `docs/benchmarks/dpi-matrix.md`. Konsumsi UI tetap terbuka.

Log mentah diunggah sebagai artifact `benchmark-viewport-matrix-log`; ringkasan
juga tersedia sebagai annotation CI agar dapat diaudit melalui API.
