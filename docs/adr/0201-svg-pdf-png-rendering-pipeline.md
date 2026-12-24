# ADR-0201 — Pipeline rendering SVG / PDF / PNG

**Status:** Accepted (M0 — dokumen keputusan; implementasi PDF/PNG di M1–M3) · **Owner:** AGENT-RESEARCH

## Keputusan
1. Setiap plot dibangun sebagai **SVG terstruktur** oleh `res-svg` (builder deterministik,
   output byte-stable untuk input yang sama).
2. Teks dari input pengguna **selalu** di-escape XML; warna hanya `#rrggbb`.
3. PDF vektor: `svg2pdf 0.13.0`. PNG 300/600 DPI: `resvg 0.51.0`. Keduanya pure-Rust, permisif.
4. Palet: Okabe-Ito untuk kategori, Viridis untuk kontinu; mengikuti `docs/design-system.md`
   milik AGENT-UI bila tersedia (dibaca saja, tidak diubah).
5. Hasil render ditulis sebagai file oleh `res-core`; AGENT-UI cukup menampilkan atau mengekspor.

## Status
`res-svg` (SVG builder + escape + validasi) sudah diuji pada M0. `svg2pdf` dan `resvg`
belum ditambahkan ke `Cargo.lock`; masuk saat M1–M3 bersama uji `%PDF-` dan `\x89PNG`.
