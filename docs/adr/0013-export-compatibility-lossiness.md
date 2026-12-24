# ADR-0013 — Export compatibility and lossiness

- Status: Accepted
- Date: 2026-12-24

## Context
Format pertukaran alami kehilangan sebagian atribut (master §10.7, §17.8, §22.10). Kegagalan diam-diam melanggar prinsip "no silent data loss".

## Decision
- Setiap exporter mengembalikan daftar warning lossiness secara eksplisit (atribut yang dibuang/ditruncasi).
- Urutan output stabil (nodes sesuai urutan graf, edges terurut sesuai urutan input), UTF-8.
- Semua CSV melalui escaping formula-injection yang terdokumentasi dan dilaporkan.
- Round-trip test membandingkan bidang yang memang dipertahankan format target; perbedaan yang diharapkan dicatat, bukan diabaikan.

## Alternatives considered
- Export senyap best-effort (ditolak).
- Satu format kanonik internal saja (ditolak: interoperabilitas adalah misi produk).

## Risks / Validation
Validasi test round-trip per format pada bibsna-render/bibsna-ingest.
