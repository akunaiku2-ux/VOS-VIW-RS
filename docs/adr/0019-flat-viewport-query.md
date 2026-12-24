# ADR-0019 — Flat viewport query and LOD

- Status: Accepted
- Date: 2026-12-24

## Context

Master §19.7 mensyaratkan viewport bounds, zoom/LOD, visible node/edge query,
seleksi atribut, dan mapping stabil pada skala 50.000 node/200.000 edge.
Implementasi lama hanya `viewport_nodes` dan tidak menyediakan buffer edge/LOD.
Kontrak bersama sudah dinaikkan ke 1.1.0 pada branch ini untuk ekstensi aditif.

## Decision

- Tambahkan `ViewportQueryOptions` dan `ViewportBuffer` serta
  `BibSnaEngine::viewport_query`/free function `viewport_query`.
- Buffer datar memuat source node IDs/indices, flattened positions, sizes,
  packed colors, source edge indices, flattened buffer edge endpoints, selected
  attributes, dan LOD. Missing attributes tetap `None`.
- Hanya edge dengan kedua endpoint yang lolos node query yang dikembalikan.
  LOD deterministik memakai sampling setiap `2^lod`-th visible node dalam urutan
  graph; ini adalah simplifikasi engineering, bukan klaim optimasi visual.
- Tambahkan FFI core-side `viewport_query_json` dengan payload JSON. Signature
  legacy `viewport_nodes_json` tetap dipertahankan.
- Handoff UI diperlukan untuk konsumsi shell; tidak ada klaim bahwa AGENT-UI
  sudah menggunakan API ini.

## Consequences

Konsumen dapat merender viewport tanpa membangun object graph JSON besar dan
mempertahankan mapping ke graph sumber. Biaya pembuatan index dan alokasi buffer
ditutup sebagai metrik benchmark, bukan diasumsikan gratis.

## Validation

Unit test memeriksa mapping stabil, filtering edge, LOD, atribut missing, input
invalid, determinisme, dan envelope FFI. Matrix opt-in pada fixture 50k/200k
memeriksa visible nodes/edges, determinisme, correctness, throughput, serta
min/max/mean/range melalui GitHub Actions.

Dispatch `51631880946` dan `51632524346` pada head `b23cb4b` sama-sama lulus
gate raw log **36 samples, 12 cases**, dengan correctness dan determinism
lulus. Dua run lama hanya menyimpan 10 dari 12 summary sebagai annotation
karena batas GitHub Actions; perbandingan dan batas buktinya ada di
`docs/benchmarks/viewport-query-evidence.md`. Workflow kini membagi 12 summary
menjadi dua langkah agar setiap langkah di bawah batas 10 notice. Konsumsi
buffer oleh UI tetap belum diverifikasi.
