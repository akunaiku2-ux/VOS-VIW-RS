# ADR-0015 — Benchmark methodology

- Status: Accepted
- Date: 2026-12-24

## Context
Master §26 menargetkan 10k–50k node desktop, viewport 50k node/200k edge, import puluhan ribu record — sebagai target engineering yang harus dibuktikan, bukan diklaim (CORE-HC-11).

## Decision
- Benchmark yang dapat diulang tersedia sebagai test `#[ignore]` pada crate terkait (jalankan eksplisit di CI bila diperlukan) yang mengukur waktu untuk graf sintetis berparameter (V/E/komponen) dengan seed tetap, dan mencetak hasil.
- Test `scale_ring_50k_louvain` mencatat nodes, edges, communities, modularity, iterations, elapsed Debug, dan `elapsed_secs` agar hasil dapat diperiksa mesin tanpa mengubah algoritma atau kontrak publik.
- Baseline awal disimpan di `docs/benchmarks/50k-louvain-baseline.json` dari run `51622451747` dan `51622827476` pada commit `30912e2`. Job dispatch opt-in membandingkan run berikutnya secara relatif dengan baseline dan threshold awal `2.0×`; angka absolut tetap informasional, bukan SLO universal atau gate mandatory pada setiap PR.
- Laporan milestone hanya mengklaim angka dari run aktual yang tertera; target yang belum dijalankan ditulis sebagai target, bukan hasil. Bukti 50k ring dan gate terdapat di `docs/benchmarks/50k-louvain.md`.
- Estimator memori (`bibsna_core::estimate_memory`) memakai checked arithmetic dan menjadi bagian kontrak facade.
- Tidak ada unsafe tanpa benchmark + audit keselamatan terpisah (tidak ada unsafe pada v1 sejauh audit kode).

## Alternatives considered
- criterion sebagai gate CI wajib (ditolak v1: menambah waktu CI & dependensi; test ignored cukup untuk baseline awal, dapat ditingkatkan).
- Gate pada angka absolut di setiap PR: ditolak karena variabilitas runner. Gate relatif opt-in terhadap baseline yang sama dipertahankan sebagai pemeriksaan regresi awal.

## Consequences
Baseline dapat direproduksi siapa pun dengan satu perintah; angka release notes harus lahir dari run nyata. Job benchmark hanya aktif pada `workflow_dispatch` dengan `benchmark=true`, sehingga push/PR stable tidak terbebani benchmark 50k.

## Risks / Validation
Variabilitas runner CI tinggi → angka absolut bersifat informasional. Dua run baseline pada commit `30912e2` mencatat 8.898350809 s dan 6.961186382 s; run gate `51623072924` pada `ee178da` mencatat 5.716614290 s dan lulus threshold relatif. Ketiga run memiliki nodes/edges, communities, modularity, dan iterations yang sama serta assertion correctness yang lulus.

Dataset random/degree/components/directedness/weights, viewport 50k node/200k edge, peak memory/CPU/allocation/cancellation latency, import skala besar, dan export DPI masih **not-started**. Dua run baseline bukan interval kepercayaan statistik; threshold perlu ditinjau setelah lebih banyak runner dan dataset.
