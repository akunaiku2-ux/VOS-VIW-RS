# Document export (SVG/PDF/PNG) cancellation latency matrix — master §26 increment

Status: **verified for one actual CI dispatch**. Status ini didasarkan pada
job `Cancellation latency benchmark (opt-in)` yang **SUCCESS** pada dispatch
[`52242508545`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52242508545)
(head `6e43b46`, input `cancellation=true`) dan pada gate kelengkapan CI
(27 sampel/9 kasus) yang menggerbang matrix ini di job yang sama. Angka
ringkasan per kasus **tidak** diklaim di dokumen ini: annotation check-run
`161555700040` (cap 10 notice) hanya memperlihatkan ringkasan KDE, dan
artifact log tidak dapat diunduh dari sandbox (EOF pada host blob storage).
Job hijau dengan gate `set -euo pipefail` (`test "$samples" -eq 27`,
`test "$summaries" -eq 9`) menjamin seluruh 9 ringkasan tercatat
`correctness=passed cancelled=true`; angka spesifik per kasus retrievable
hanya dari artifact CI.

Matrix ini melengkapi
[`cancellation-latency.md`](cancellation-latency.md) (Louvain),
[`layout-cancellation-matrix.md`](layout-cancellation-matrix.md) (empat
layout), [`import-cancellation-matrix.md`](import-cancellation-matrix.md)
(tujuh format import), [`analysis-cancellation-matrix.md`](analysis-cancellation-matrix.md)
(betweenness & Leiden), [`export-cancellation-matrix.md`](export-cancellation-matrix.md)
(export `.map` dua jalur),
[`bipartite-projection-cancellation-matrix.md`](bipartite-projection-cancellation-matrix.md),
dan [`kde-cancellation-matrix.md`](kde-cancellation-matrix.md) dengan
permukaan export dokumen: `render_svg_cancellable`, `render_pdf_cancellable`,
dan `render_png_cancellable` (`docs/algorithms.md` §17).

## Cakupan dan definisi metrik

Test opt-in `scale_document_export_cancellation_latency` di `bibsna-render`
(`rust/crates/bibsna-render/tests/document_export_cancellation_matrix.rs`)
menjalankan tiga kasus, masing-masing dengan satu warm-up dan tiga sampel
terukur pada delay `1 ms`, `5 ms`, dan `20 ms` (total 27 sampel/9 kombinasi
case-delay):

| Kasus | Fixture | Opsi produksi default |
|---|---|---|
| `render_svg_50k` | ring 50.000 node/50.000 edge, posisi golden-angle spiral deterministik di `[-100, 100]²` | `SvgOptions::default()` (labels on, heatmap off, 960×720) |
| `render_pdf_50k` | korpus yang sama | `PdfOptions::default()` (labels on, Helvetica 9pt, 612×792pt) |
| `render_png_50k` | korpus yang sama | `PngOptions::default()` (960×720, 96 DPI ekuivalen) |

Ketiganya memakai varian `_cancellable` end-to-end: token diperiksa di entry,
per 256 edge, per 256 node (dan per 256 label untuk SVG/PDF; SVG labels memakai
`place_labels_cancellable` dengan check per 256 placements), plus check per
1.024 titik di bounds scan, dan — untuk PNG — check per 64 baris raw assembly,
per stored DEFLATE block, dan per 64 KiB di Adler-32/CRC-32. Fixture dibangun
sebelum region terukur; thread canceller mengambil timestamp segera sebelum
`CancellationToken::cancel()`. `total_secs` mengukur panggilan publik sampai
kembali; `cancel_latency_secs` mengukur timestamp request cancellation sampai
job kembali dengan `RenderError::Cancelled`. Correctness berarti error
terstruktur `Cancelled` dan token memang berada dalam state cancelled;
timing tidak diklaim deterministik.

Catatan pembacaan: `total_secs` ≈ delay yang diminta karena operasi
**tidak pernah selesai** pada kasus terukur (selalu `Cancelled`); matrix ini
mengukur seberapa cepat safepoint berikutnya terjangkau di sepanjang jalur
render dokumen, bukan throughput produksi penuh.

## Reproduksi

```text
cargo test -p bibsna-render --locked --test document_export_cancellation_matrix -- \
  --ignored scale_document_export_cancellation_latency --nocapture --test-threads=1
```

Dispatch CI menggunakan input `cancellation=true`; job opt-in
`Cancellation latency benchmark` menjalankan matrix Louvain, layout,
paper-import, analysis, export, projection, KDE, dan document export, lalu
gate kelengkapan (27 sampel/9 kasus) dan mengunggah artifact
`benchmark-document-export-cancellation-latency-log`.

## Status gate dan artefak

- `Cancellation latency benchmark (opt-in)` dispatch `52242508545`
  (check-run `161555700040`): **SUCCESS**.
- `fmt/clippy/test/deny/audit` pada head `6e43b46`: **SUCCESS**.
- Completeness gate document export lulus (`27 samples, 9 cases`);
  completeness gate KDE (18/6) dan matrix lain pada job yang sama juga
  SUCCESS.
- Artifact `benchmark-document-export-cancellation-latency-log` ID
  `18029225865` (`expired=false`).

## Batas

- Satu runner (ubuntu-latest), satu commit; bukan SLO dan bukan baseline
  lintas-runner; scheduling cancellation tidak diklaim deterministik.
- Korpus sintetis (ring + spiral deterministik); bukan fixture bibliographic
  nyata (license review).
- Tidak ada angka ringkasan per kasus yang diklaim verbatim di dokumen ini
  (annotation cap 10/check-run; artifact tidak retrievable dari sandbox).
  Jika angka dibutuhkan, unduh artifact dari halaman run CI.
- API legacy (`render_svg`, `render_pdf`, `render_png`, `render_png_with_dpi`)
  dipertahankan dan mendelegasikan ke varian `_cancellable` dengan token
  fresh. Varian `_cancellable` belum terhubung ke FFI/facade; integrasi ke
  alur export UI belum diklaim.
- ego network kini tercakup (matrix cancellation dispatch
  `52253262295`, 18/6; resource dispatch `52250960578`, 45/15); OQL penuh
  melalui jaringan tetap gap — lihat daftar gap di
  [`section26-coverage.md`](section26-coverage.md).
