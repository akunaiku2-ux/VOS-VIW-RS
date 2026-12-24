# ADR-0008 — Determinism and floating-point policy

- Status: Accepted
- Date: 2026-12-24

## Context
CORE-HC-06 mewajibkan seed eksplisit dan hasil yang dapat direproduksi, tetapi janji bitwise-identical FP lintas semua CPU/compiler tidak dapat dibuat secara jujur.

## Decision
- RNG deterministik sendiri (SplitMix64 seed expansion → xoshiro256**); tidak ada RNG thread/global.
- Fase yang sensitif urutan (local moving clustering, akumulasi Brandes) dilakukan seri/deterministik; paralelisme Rayon hanya pada reduksi yang urutannya terkendali (chunk terurut digabung berurutan) atau pada komputasi per-sumber yang independen.
- Tie-breaking selalu eksplisit (indeks internal, lalu ID); tidak ada iterasi HashMap yang memengaruhi hasil akhir (kunci selalu diurutkan sebelum keputusan).
- Jaminan: identik pada build & runtime yang sama. Lintas arsitektur/compiler, toleransi numerik dipakai pada test; perbedaannya didiskusikan pada algorithms.md.

## Alternatives considered
- HashMap iteration apa adanya (ditolak: nondeterminisme senyap).
- Menjanjikan bitwise lintas platform (ditolak: tidak jujur).

## Risks / Validation
Test determinism menjalankan algoritma dua kali dengan seed sama dan membandingkan persis pada lingkungan CI yang sama.
