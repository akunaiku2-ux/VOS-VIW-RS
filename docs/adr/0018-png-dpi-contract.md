# ADR-0018 — PNG DPI contract extension

- Status: Accepted
- Date: 2026-12-24

## Context

Master §17 dan §26 mensyaratkan export resolusi tinggi hingga 300–600 DPI,
sedangkan API PNG yang ada hanya menerima dimensi pixel dan tidak menulis
metadata resolusi. Mengubah field publik `PngOptions` akan memecahkan struct
literal milik konsumen. Kontrak bersama saat ini adalah 1.0.0; perubahan ini
memerlukan ADR, version bump, dan handoff sebelum API baru digunakan.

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
legacy, dan penolakan DPI nol/NaN/infinite. Kompilasi, clippy, test workspace,
dan FFI/Android check diverifikasi melalui GitHub Actions; hasil run aktual
dicatat pada PR/Status Board setelah run selesai.
