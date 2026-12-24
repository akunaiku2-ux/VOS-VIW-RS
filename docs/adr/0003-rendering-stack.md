# ADR-0003 — Rendering stack (resvg dan svg2pdf)

- Status: Accepted
- Date: 2026-12-24

## Context
Master §5.3 menyebut resvg 0.51.0 dan svg2pdf 0.13.0 sebagai target pemeriksaan, dan §17.6 secara eksplisit memperingatkan konflik versi `usvg` antara resvg dan svg2pdf. Filosofi minimal-dependensi proyek juga menekan jumlah crate C/raster berat untuk target Android.

## Decision
Exporter SVG/PDF/PNG diimplementasikan mandiri di `bibsna-render`:
- SVG: penulis XML string dengan escape dan struktur layer.
- PDF: content stream vektor langsung (garis, lingkaran teraproksimasi segmen, teks Helvetica standar).
- PNG: rasterizer perangkat lunak kecil + encoder PNG mandiri (zlib stored blocks, CRC32, Adler-32).
Tidak ada dependensi resvg/svg2pdf/tiny-skia pada v1.

## Alternatives considered
- resvg+svg2pdf (ditunda: risiko mismatch usvg; tipografi penuh tidak wajib untuk correctness signature/dimensi).
- Memakai tiny-skia saja (ditolak: tetap butuh jalur parse SVG).

## Consequences
Keterbatasan dinyatakan jujur: font PDF tidak tertanam, teks PNG memakai raster sederhana sendiri, kurva berupa aproksimasi poligonal halus. Migrasi ke resvg/svg2pdf dapat dilakukan kelak melalui ADR superseding bila kebutuhan tipografi menjadi blocker.

## Risks / Validation
Validasi: test signature (%PDF-, PNG), dimensi piksel per DPI, well-formedness SVG; round-trip format data tidak bergantung pada pilihan ini.
