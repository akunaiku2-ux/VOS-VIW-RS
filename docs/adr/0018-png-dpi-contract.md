# ADR-0018 — PNG DPI contract extension

- Status: Accepted
- Date: 2026-12-24

## Context

Master §17 dan §26 mensyaratkan export resolusi tinggi hingga 300–600 DPI,
sedangkan API PNG yang ada hanya menerima dimensi pixel dan tidak menulis
metadata resolusi. Mengubah field publik `PngOptions` akan memecahkan struct
literal milik konsumen. Kontrak bersama sebelum perubahan ini adalah 1.0.0;
pada branch ini dinaikkan menjadi 1.1.0 melalui ADR dan handoff sebelum API
baru dikonsumsi UI.

## Decision

- Pertahankan `render_png` dan signature `PngOptions` lama tanpa perubahan.
- Tambahkan `render_png_with_dpi(..., options, dpi)` sebagai API aditif pada
  `bibsna-render` dan `BibSnaEngine::render_map_with_dpi` pada facade core.
- `options.width`/`height` ditafsirkan sebagai logical pixel pada 96 DPI.
  Dimensi keluaran diskalakan dengan `dpi / 96`, dibulatkan, dan divalidasi.
  Chunk PNG `pHYs` ditulis dalam pixels-per-metre; legacy output tidak memiliki
  chunk tersebut.
- DPI hanya didukung untuk PNG. SVG dan PDF tetap vektor; facade menolak DPI
  untuk format tersebut daripada mengklaim perilaku yang tidak ada.
- Naikkan `CONTRACT_VERSION` bersama menjadi **1.1.0** pada branch ini. Tag
  `core-ready-v1.0.0` tidak diubah atau diklaim sebagai tag 1.1.0.
- Handoff `core-to-ui` harus mencatat API aditif dan versi kontrak sebelum
  konsumsi UI diverifikasi. Tidak ada perubahan file milik AGENT-UI.

## Consequences

Konsumen lama tetap dapat memakai `render_png`; konsumen baru dapat meminta
300/600 DPI dengan validasi dimensi dan metadata yang dapat diuji. Batas aman
100.000.000 pixel mencegah alokasi dimensi yang tidak wajar. Benchmark DPI
harus dicatat sebagai bukti aktual, bukan inferred dari signature API.

## Validation

Unit test memeriksa signature PNG, dimensi 300 DPI, nilai `pHYs`, determinisme
legacy, dan penolakan DPI nol/NaN/infinite. Implementasi DPI pada commit
`ac9a15b` diverifikasi melalui `ci-rust` run `51630802938` dan
`ci-ffi-check` run `51630802975`; run lanjutan pada `7f52a48` juga hijau pada
`51630917342`/`51630917369`. Benchmark renderer 300/600 DPI telah diverifikasi
pada dispatch `51653982372` (head `4da2f349`) dengan 6 sampel/2 cases; mean
`0.263376547 s` pada 300 DPI dan `1.029252566 s` pada 600 DPI. Detail dan batas
satu-runner ada di `docs/benchmarks/dpi-matrix.md`. Benchmark ini tidak mengklaim
SLO atau konsumsi facade oleh UI. Pada increment ADR-0018 belum ada method FFI
DPI; boundary FFI byte payload aditif kemudian ditambahkan melalui ADR-0021.
Konsumsi API oleh UI tetap `not-started`.
