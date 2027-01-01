# FFI transfer overhead matrix (large payload) — master §26 increment

Status: **verified for one actual CI dispatch**. Angka berikut dibaca dari
annotation CI job `161232133360` pada dispatch
[`52141760797`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52141760797)
(head `0eccccd1c2f362f4c0c189039a5c598bf55407cb`, input `benchmark=true`),
bukan dari estimasi atau durasi job. Matrix ini menutup gap observasi §26.5
prioritas 8 (FFI transfer overhead) untuk payload besar pada boundary UniFFI
JSON, sesuai coverage audit di [`section26-coverage.md`](section26-coverage.md).

## Cakupan dan definisi metrik

Test opt-in `scale_ffi_transfer_matrix` di `bibsna-ffi`
(`rust/crates/bibsna-ffi/tests/ffi_transfer_matrix.rs`) menjalankan tiga kasus
pada fixture deterministik yang sama (grid berarah 250×200, **50.000
node/200.000 edge**, atribut `kind` bergantian `even`/`odd`; fixture identik
dengan `resource_graph_matrix` agar ukuran payload sebanding lintas matrix):

| Kasus | Boundary (UniFFI JSON) | Internal (typed) |
|---|---|---|
| `viewport_query_50k_200k` | `FfiEngine::viewport_query_json` (graph JSON + positions JSON + options JSON → response buffer JSON) | `BibSnaEngine::viewport_query` |
| `export_vosviewer_map_50k_200k` | `FfiEngine::export_vosviewer_map_json` (graph JSON + positions JSON → teks `.map`) | `BibSnaEngine::export_vosviewer_map_with_layout` |
| `import_edge_list_csv_50k_200k` | `FfiEngine::import_graph_json(content, "edge_list_csv")` (CSV 200k baris → response JSON memuat graph penuh) | `BibSnaEngine::import_graph(..., GraphImportFormat::EdgeListCsv)` |

`options_json` memakai `lod=0` dengan bounds penuh grid dan atribut `kind`.

**Yang bisa dan tidak bisa diukur matrix ini.** Dari dalam Rust kita tidak bisa
mengamati marshalling Kotlin/Swift, internals UniFFI, atau konsumsi UI di
perangkat. Yang diukur jujur adalah jalur boundary lengkap yang dilalui payload
besar lewat facade JSON: parsing JSON input, operasi core tertyped, dan
serialisasi JSON response — versus pemanggilan typed langsung dari operasi yang
sama pada fixture yang sama. `delta_secs` yang dianotasi adalah overhead JSON
boundary di bawah definisi itu (termasuk overhead facade/validasi), **bukan**
atribusi bottleneck per-level yang ketat. Semua angka bersifat observasional,
satu runner, bukan SLO, dan bukan baseline uninstrumented.

Per kasus: satu warm-up dan tiga sampel terukur; setiap sampel memanggil
boundary **dan** internal back-to-back; konstruksi fixture (builder, serialisasi
input sekali, alokasi engine) berada di luar region terukur. `input_bytes`
(16.425.711) adalah jumlah byte seluruh string fixture (graph JSON + positions
JSON + options JSON + CSV import); payload per kasus lebih kecil. Response
size deterministik dan ditegakkan sama di seluruh sampel.

**Correctness (per sampel, bukan hanya summary):**

- viewport: response boundary == `serde_json::to_string(&buffer)` dari operasi
  internal (byte equality); `lod=0`; 50.000 node buffer / 200.000 edge;
  atribut `kind` ikut terpilih.
- export: response boundary == output internal (byte equality), non-kosong.
- import: response parse sebagai JSON; `graph.nodes` 50.000; `graph.edges`
  200.000; `warnings` array; `graph` Value boundary == Value outcome internal.

## Reproduksi

```text
cargo test -p bibsna-ffi --locked --test ffi_transfer_matrix -- \
  --ignored scale_ffi_transfer_matrix --nocapture --test-threads=1
```

Dispatch CI menggunakan input `benchmark=true`; job opt-in
`Scale, PNG DPI, and import benchmarks` kini menjalankan matrix ini (step
setelah RIS import+dedup), mencatat `::notice::` per summary, menggerbang
**9 samples/3 cases** (3 kasus × 3 sampel), dan mengunggah artifact
`benchmark-ffi-transfer-log`.

## Hasil aktual

Semua nilai dalam detik. `delta` = boundary − internal.

| Kasus | Boundary min–max | Boundary mean | Internal mean | Delta min–max | Delta mean | Response (bytes) |
|---|---|---|---|---|---|---:|
| `viewport_query_50k_200k` | 1.109789085–1.135182157 | 1.123381293 | 0.275248560 | 0.835368907–0.858764992 | 0.848132733 | 5.753.428 |
| `export_vosviewer_map_50k_200k` | 1.149438022–1.155987327 | 1.152757974 | 0.579352784 | 0.564687209–0.584473724 | 0.573405190 | 1.303.313 |
| `import_edge_list_csv_50k_200k` | 1.941614794–1.999959331 | 1.978540047 | 0.909062301 | 1.049796679–1.094724506 | 1.069477746 | 11.239.024 |

Seluruh kasus: `runs=3`, `warmup_runs=1`, `correctness=passed`. Completeness
gate CI lulus dengan **9 samples, 3 cases**. Artifact
`benchmark-ffi-transfer-log` ID `17989396049` (`expired=false`).

Pembacaan: overhead boundary mendominasi wall-clock facade (viewport
76% dari boundary mean; export 50%; import 54%), didominasi parsing payload
input multi-MB (graph JSON ~9 MB) dan serialisasi response (5,7/1,3/11,2 MB).
Angka ini adalah titik awal atribusi untuk §26.5 prioritas 7 (serialization)
dan 8 (FFI transfer), bukan bukti optimasi sudah optimal.

## Annotasi mentah

```
ffi_transfer_matrix_summary: case=viewport_query_50k_200k nodes=50000 edges=200000 runs=3 warmup_runs=1 boundary_min_secs=1.109789085 boundary_mean_secs=1.123381293 boundary_max_secs=1.135182157 boundary_range_secs=0.025393072 internal_mean_secs=0.275248560 delta_min_secs=0.835368907 delta_mean_secs=0.848132733 delta_max_secs=0.858764992 input_bytes=16425711 response_bytes=5753428 correctness=passed
ffi_transfer_matrix_summary: case=export_vosviewer_map_50k_200k nodes=50000 edges=200000 runs=3 warmup_runs=1 boundary_min_secs=1.149438022 boundary_mean_secs=1.152757974 boundary_max_secs=1.155987327 boundary_range_secs=0.006549305 internal_mean_secs=0.579352784 delta_min_secs=0.564687209 delta_mean_secs=0.573405190 delta_max_secs=0.584473724 input_bytes=16425711 response_bytes=1303313 correctness=passed
ffi_transfer_matrix_summary: case=import_edge_list_csv_50k_200k nodes=50000 edges=200000 runs=3 warmup_runs=1 boundary_min_secs=1.941614794 boundary_mean_secs=1.978540047 boundary_max_secs=1.999959331 boundary_range_secs=0.058344537 internal_mean_secs=0.909062301 delta_min_secs=1.049796679 delta_mean_secs=1.069477746 delta_max_secs=1.094724506 input_bytes=16425711 response_bytes=11239024 correctness=passed
```

## Batas

- Satu runner (ubuntu-latest), satu commit; bukan SLO dan bukan baseline
  lintas-runner.
- Yang diukur adalah jalur JSON in-process, bukan marshalling UniFFI yang
  sebenarnya ke/dari Kotlin-Android; angka Android/perangkat tidak ada di sini.
- `benchmark-ffi-transfer-log` adalah artifact observasional; isolasi resource
  (CPU/RSS/alokasi) untuk boundary FFI belum ada (lihat
  [`section26-coverage.md`](section26-coverage.md)).
- Fixture sintetis; bukan fixture bibliographic nyata (license review).
- Perbaikan pertama (use-after-move pada per-sample annotation) ditemukan CI
  `fmt/clippy/test` pada push `07be4d9` dan diperbaiki pada `0eccccd`;
  dispatch pertama (`52140604841`) gagal pada tahap kompilasi, bukan pada
  assertion correctness.
