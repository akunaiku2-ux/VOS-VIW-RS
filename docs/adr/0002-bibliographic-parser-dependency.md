# ADR-0002 — Bibliographic parser dan dependency selection

- Status: Accepted
- Date: 2026-12-24

## Context
Master §5.3 menyebut `biblib 0.10.0` sebagai target pemeriksaan, bukan mandat mutlak. Kebutuhan nyata mencakup registry alias CSV multi-database, diagnostics "no silent data loss", MEDLINE .nbib, EndNote XML/Tagged, dan PubMed XML — lebih spesifik daripada parser generik.

## Decision
Tidak mengadopsi biblib pada v1. Parser bibliografis ditulis sendiri di `bibsna-ingest` di atas model bersama, termasuk parser XML internal aman (dipakai juga GEXF/GraphML) dan normalisasi/dedup terpadu. Evaluasi ulang diizinkan pada kontrak berikutnya bila biblib terbukti menutup celah ini dengan diagnostics setara.

## Alternatives considered
- biblib apa adanya (ditolak untuk v1: permukaan diagnostics & varian ekspor belum terverifikasi memadai pada audit Fase 0).
- Menulis parser per format terpisah tanpa model bersama (ditolak: duplikasi normalisasi).

## Consequences
Lingkup kode ingestion lebih besar, tetapi perilaku (alias, suggestions, report) sepenuhnya sesuai kontrak §8 master. Cakupan subset dinyatakan di formats.md.

## Risks / Validation
Risiko bug parser ekor-panjang; validasi melalui fixture per format di tests/ crates. Governing: formats.md.
