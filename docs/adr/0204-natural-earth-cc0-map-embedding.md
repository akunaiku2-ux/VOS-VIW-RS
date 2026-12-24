# ADR-0204 — Embedding peta dunia Natural Earth (CC0)

**Status:** Accepted (M0 — keputusan lisensi; asset dibuat di M4) · **Owner:** AGENT-RESEARCH

## Keputusan
1. Sumber geometri: **Natural Earth 110m countries** — Public Domain / CC0-1.0 (RES-HC-06).
2. Disederhanakan menjadi `research/assets/world_110m_cc0.json` dengan ukuran **< 150 KB**,
   setiap negara dikunci ISO 3166-1 alpha-2 dan alpha-3.
3. Di-embed ke biner melalui `include_str!` pada `res-viz-adv`; tidak ada akses jaringan saat runtime.
4. Normalisasi nama negara ke ISO (`USA`, `UK`, `Indonesia`, `Peoples R China`) dilakukan
   pada `res-viz-adv`, dengan tabel alias yang diuji.

## Status
Belum ada asset pada M0. Perubahan asset memerlukan ADR baru atau revisi ADR ini.
