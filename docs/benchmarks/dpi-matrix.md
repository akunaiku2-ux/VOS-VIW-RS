# Benchmark PNG DPI — 300/600 DPI

Status: **verified from one actual GitHub Actions dispatch**. Angka bersifat
observasional untuk runner tersebut, bukan SLO atau baseline lintas perangkat.

## Scope dan fixture

- Test ignored `scale_dpi_matrix` berada di
  `rust/crates/bibsna-render/tests/dpi_matrix.rs` dan memanggil API publik
  `bibsna_render::render_png_with_dpi`.
- Fixture sintetis deterministik mempunyai 256 node dan 512 edge, posisi grid
  16×16, cluster, dan weight per node. Konstruksi graph tidak dimasukkan ke
  region timing; rasterisasi dan encoding PNG dimasukkan.
- Logical size adalah 320×240 pixel pada 96 DPI. Setiap kasus mempunyai satu
  warm-up dan tiga measured samples. Output dan chunk `pHYs` diperiksa secara
  independen, serta byte output dibandingkan lintas run untuk determinisme.
- Benchmark ini menyasar renderer, bukan method FFI DPI atau konsumsi UI.

## Bukti aktual

Dispatch [`51653982372`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51653982372)
on head `4da2f349dfa5b78b7ad55d229e8ef8be872c865a`, job
`159666672529` (`Scale and PNG DPI benchmarks (opt-in)`), berstatus **SUCCESS**.
Gate CI melaporkan `PNG DPI matrix completeness passed: 6 samples, 2 cases`.

| Case | DPI | Output pixel | pHYs (ppm) | Runs | Min (s) | Mean (s) | Max (s) | Range (s) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 300dpi | 300 | 1000×750 | 11811 | 3 | 0.257538141 | 0.263376547 | 0.270150955 | 0.012612814 |
| 600dpi | 600 | 2000×1500 | 23622 | 3 | 1.021531615 | 1.029252566 | 1.044495493 | 0.022963878 |

Setiap summary melaporkan `correctness=passed` dan `deterministic=true`.
Raw log diunggah sebagai artifact `benchmark-dpi-matrix-log` (artifact ID
`17796550305`); ringkasan di atas diambil dari annotation check-run GitHub.
Artifact tidak di-download pada lingkungan ini, sehingga tidak diklaim bahwa
isi artifact telah diperiksa secara terpisah.

## Batas klaim

- Satu dispatch/runner dan tiga sampel per kasus tidak membentuk interval
  kepercayaan, SLO, atau baseline regresi lintas runner.
- Fixture sintetis kecil bukan fixture nyata berskala. Import RIS sintetis
  20.000 record diverifikasi terpisah pada dispatch `51658588958`; detail di
  `docs/benchmarks/import-matrix.md`. Export besar tetap di luar bukti ini.
- Boundary FFI DPI byte payload aditif ditambahkan melalui ADR-0021; benchmark
  ini tetap hanya mengukur renderer. Konsumsi facade/API oleh AGENT-UI tetap
  `not-started` pada handoff #4.
- Cakupan penuh performance gate master §26 tetap `not-started`; bukti ini
  hanya menutup benchmark renderer 300/600 DPI pada fixture yang disebutkan.
