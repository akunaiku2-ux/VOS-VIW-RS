# Biblionexa — Bibliometrics & Social Network Analysis Engine

Biblionexa adalah engine bibliometrik + analisis jaringan sosial (SNA)
kelas VOSviewer / Gephi / bibliometrix / CiteSpace, dibangun sebagai
**inti Rust murni in-process** (Rayon, deterministik) dengan binding
**UniFFI** untuk Android `arm64-v8a`, ditargetkan sebagai portable
desktop Windows x64. Lisensi **Apache-2.0**, clean-room (tidak ada kode
AGPL/copyleft yang dipakai).

## Status pengembangan (jujur)

- **Core engine (AGENT-CORE):** `core-ready-v1.0.0` diterbitkan
  2026-12-24 (tag → `93f990a`). Kontrak aditif saat ini **1.12.0**.
  Lihat `docs/core-final-report.md` dan `docs/core-audit.md`.
- **Windows/Android shell (AGENT-UI)** dan **ekstensi research
  (AGENT-RESEARCH):** di luar laporan ini; status terkini ada di
  Coordination Status Board
  ([issue #2](https://github.com/akunaiku2-ux/VOS-VIW-RS/issues/2))
  dan GitHub Release masing-masing.
- Detail per milestone M0–M6: `docs/core-audit.md`,
  `CHANGELOG.md`, Status Board `#2`.

## Arsitektur tingkat tinggi

```
shell Windows x64 / app Android arm64-v8a   (AGENT-UI)
        │  UniFFI JSON envelope (kontrak 1.12.0)
        ▼
bibsna-ffi ── boundary panic-guard, FfiCancellationToken, ProgressCallback
        ▼
bibsna-core ── BibSnaEngine (facade), self_check(), estimate_memory
        ▼
bibsna-model · bibsna-ingest · bibsna-nlp · bibsna-netgen · bibsna-algo
bibsna-stats · bibsna-render · bibsna-db (SQLite/FTS5, bundled)
```

Engine murni Rust, tanpa UI/renderer di dalamnya; UI tidak pernah
mengakses crate selain facade/FFI.

## Target platform

- Windows x64 (portable) — core terverifikasi via CI target
  `x86_64-pc-windows-msvc`.
- Android `arm64-v8a` — `ci-ffi-check` memverifikasi build, 16 KB ELF
  alignment, dan binding Kotlin UniFFI.
- Tidak ada verifikasi perangkat fisik yang diklaim; pengujian
  perangkat nyata di luar lingkup per arahan pemilik proyek
  (2026-12-24).

## Fitur yang tersedia (core, terverifikasi CI)

- Parsing RIS/BibTeX/MEDLINE/PubMed XML/EndNote (Tagged/XML)/multi-DB
  CSV dengan diagnostics terstruktur; import OpenAlex REST/OQL
  (Bearer opsional, pagination, cancellation).
- Deduplication berlapis (exact DOI, exact title+year, fuzzy title) +
  audit log.
- NLP: tokenisasi EN/ID + stopwords, thesaurus, KL relevance.
- Netgen: co-authorship/co-occurrence/citation/coupling/co-citation,
  fractional counting, association strength, fuzzy reference matching,
  proyeksi bipartit; hardening cancellation.
- Algo: SNA metrics (betweenness exact/approx, PageRank, k-core,
  constraint, transitivity, reciprocal, diameter), Louvain + Leiden
  (clean-room), layout VOS/ForceAtlas2 (exact/Barnes–Hut)/
  Fruchterman–Reingold; ego network & shortest path cancellable.
- Stats: h/g/m-index, Bradford, Lotka, Callon Thematic Map, Kleinberg
  bursts, trend topics, anonymizer.
- Render: KDE heatmap, label quadtree, SVG/PDF/PNG (600 DPI),
  ekspor GEXF/GraphML/GML/Pajek/CSV/VOS-JSON + ekspor JSON netral
  (`papers.json`, `network_snapshot.json`).
- FFI: byte-payload PNG (`render_map_png_dpi[_cancellable]`,
  batas 64 MiB), cancellation token, progress callback.

## Fitur yang belum tersedia (dinyatakan)

- Cakupan penuh master §26 (fixture bibliographic nyata, pengukuran
  jaringan OpenAlex live, performa perangkat Android, baseline
  lintas-runner): **not-started**.
- Fuzzing kontinu: **not-started** (tersedia fuzz-lite + smoke
  coverage-guided di CI).
- Kompanion API (Crossref/Europe PMC/Semantic Scholar):
  **not-started**. UniFFI async: **deferred**.
- Verifikasi runtime/integrasi UI (Windows/Android): tanggung jawab
  AGENT-UI; **belum diverifikasi**.

## Build & test melalui CI

Seluruh kompilasi/verifikasi Rust berjalan di GitHub Actions
(`ci-rust.yml`, `ci-ffi-check.yml`, `ci-windows.yml`), bukan lokal.
Gerbang: `cargo fmt --check`, `clippy -D warnings`,
`cargo test --workspace --locked`, gate SQLite ≥ 3.54.1,
`cargo deny` (allowlist permissive), `cargo audit`, stub scan,
secret scan, 16 KB ELF alignment (Android), dan x86_64-msvc core
check. Clone repo, push, dan biarkan CI yang membuktikan; lihat
`docs/contracts/**` untuk kontrak API.

## Lisensi

Apache-2.0 — lihat `LICENSE`. Atribusi: `NOTICE-CORE.md` (inti),
`NOTICE-UI.md`, `NOTICE-RESEARCH.md`. Fixture dan referensi di-audit di
`docs/core-audit/license-and-attribution.md`.

## Referensi dokumentasi

- Kontrak API: `docs/contracts/core-api-spec.md`,
  `docs/contracts/uniffi-contract.md`, `docs/contracts/events-and-errors.md`
- Algoritma: `docs/algorithms.md` · Format: `docs/formats.md` ·
  Keamanan: `docs/security.md`
- Audit & bukti: `docs/core-audit.md`, `docs/core-final-report.md`,
  `docs/benchmarks/**`
- ADR: `docs/adr/**` · Master prompt: `PROMPT-AGENT-CORE.md`
- Koordinasi: [Status Board issue #2](https://github.com/akunaiku2-ux/VOS-VIW-RS/issues/2)
