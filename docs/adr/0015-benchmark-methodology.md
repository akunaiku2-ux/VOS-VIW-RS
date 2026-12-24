# ADR-0015 — Benchmark methodology

- Status: Accepted
- Date: 2026-12-24

## Context
Master §26 menargetkan 10k–50k node desktop, viewport 50k node/200k edge, import puluhan ribu record — sebagai target engineering yang harus dibuktikan, bukan diklaim (CORE-HC-11).

## Decision
- Benchmark yang dapat diulang tersedia sebagai test `#[ignore]` pada crate terkait (jalankan eksplisit di CI bila diperlukan) yang mengukur waktu untuk graf sintetis berparameter (V/E/komponen) dengan seed tetap, dan mencetak hasil.
- Estimator memori (`bibsna_core::estimate_memory`) memakai checked arithmetic dan menjadi bagian kontrak facade.
- Laporan milestone hanya mengklaim angka dari run aktual yang tertera; target yang belum dijalankan ditulis sebagai target, bukan hasil.
- Tidak ada unsafe tanpa benchmark + audit keselamatan terpisah (tidak ada unsafe pada v1 sejauh audit kode).

## Alternatives considered
- criterion sebagai gate CI wajib (ditolak v1: menambah waktu CI & dependensi; test ignored cukup untuk baseline awal, dapat ditingkatkan).

## Consequences
Baseline dapat direproduksi siapa pun dengan satu perintah; angka release notes harus lahir dari run nyata.

## Risks / Validation
Variabilitas runner CI tinggi → benchmark CI bersifat informasional, bukan gate merah/hijau pada angka absolut.
