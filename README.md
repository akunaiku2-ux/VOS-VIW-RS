# Biblionexa — Bibliometrics & Social Network Analysis Engine (Core)

Engine desktop-first **pure Rust, in-process** yang menyatukan kapabilitas
bibliometrik (kelas VOSviewer/Bibliometrix/CiteSpace) dan Social Network
Analysis (kelas Gephi/UCINET) dalam satu core yang dapat dibenamkan
(in-process) di aplikasi desktop Windows x64 dan — melalui UniFFI — aplikasi
pendamping Android `arm64-v8a`. Tidak membutuhkan Python, R, Java, atau
server aplikasi eksternal saat analisis lokal berjalan.

> Nama produk: **Biblionexa** (`io.biblionexa.desktop`; Android
> `io.biblionexa.android`). Lihat `docs/adr/0001-brand-and-application-id.md`.
> Biblionexa adalah proyek independen, bukan produk resmi VOSviewer, Gephi,
> CiteSpace, maupun Bibliometrix.

## Status pengembangan

Status per milestone (jujur, berbasis bukti CI — lihat `docs/core-audit.md`
dan Status Board di GitHub Issues):

| Milestone | Isi | Status |
|---|---|---|
| M0 | Bootstrap, audit, ADR, kontrak `core-contract-v0.1.0`, scaffold + CI | implemented (diverifikasi CI) |
| M1 | Model, database SQLite FTS5, ingestion, dedup, OpenAlex, importer SNA | implemented |
| M2 | NLP, network generation, algoritma graf & layout | implemented |
| M3 | Statistik, rendering/export, facade core, FFI UniFFI | implemented |
| M4 | Resolusi handoff AGENT-UI | no blocker pada saat rilis (tidak ada issue `handoff:ui-to-core` terbuka) |
| M5 | Hardening keamanan/lisensi/performa | implemented |
| M6 | Release `core-ready-v1.0.0` | tag diterbitkan dari commit PR yang CI-nya hijau; merge dilakukan pemilik repo |

Fitur yang **belum** tersedia dan tidak diklaim tersedia didokumentasikan
sebagai keterbatasan di `docs/algorithms.md` dan `docs/formats.md`
(contoh: companion API Crossref/Europe PMC/Semantic Scholar, dynamic
attributes GEXF penuh, async UniFFI — permukaan FFI v1 sinkron dengan token
cancellation; fuzzing dan angka benchmark skala 50k belum diterbitkan —
metodologi di `docs/adr/0015-benchmark-methodology.md`).

## Arsitektur

Workspace Rust di `rust/` (virtual workspace; crate di `rust/crates/*`
menulis versi dependensi secara eksplisit — tanpa `workspace = true`):

| Crate | Tanggung jawab |
|---|---|
| `bibsna-model` | Domain model, graf, record bibliografis, RNG deterministik, token cancellation, limits |
| `bibsna-ingest` | Parser RIS/BibTeX/MEDLINE/PubMed XML/EndNote/CSV multi-database, dedup & fusion, importer SNA (GEXF/GraphML/GML/Pajek/VOSviewer/CSV), klien OpenAlex REST+OQL |
| `bibsna-nlp` | Normalisasi teks, stopwords EN/ID, n-gram, relevansi istilah, thesaurus |
| `bibsna-netgen` | Pembuatan jaringan (co-authorship, co-occurrence, citation, coupling, co-citation), counting full/fractional, normalisasi, proyeksi bipartit, fuzzy reference matching |
| `bibsna-algo` | VOS mapping, ForceAtlas2 (+Barnes-Hut), Fruchterman-Reingold, layout radial/circular, Louvain/Leiden, seluruh metrik SNA (Brandes, PageRank, k-core, structural holes, dst.) |
| `bibsna-stats` | Indikator bibliometrik, h/g/m-index, Bradford, Lotka, thematic map, time slicing, Kleinberg burst, anonymizer label |
| `bibsna-render` | Label placement, KDE heatmap, palette, exporter SVG/PDF/PNG & format jaringan, proteksi formula CSV |
| `bibsna-db` | SQLite (rusqlite bundled) — schema v1 + migrasi `user_version`, FTS5 + trigger, integrity check, audit dedup, settings |
| `bibsna-core` | Facade `BibSnaEngine`, sistem job/cancellation/progress, Rayon pool, viewport query, `self_check()` |
| `bibsna-ffi` | Ekspor UniFFI untuk Android (cdylib), batas panic, terjemahan error |
| `bibsna-uniffi-bindgen` | Binary lokal pembangkit binding Kotlin |

Prinsip: deterministik dengan `seed: u64` eksplisit, pekerjaan berat dapat
dibatalkan, tanpa panic pada jalur runtime, data lokal privat (nol telemetry),
tanpa kunci lisensi copyleft (AGPL/GPL ditolak `cargo-deny`).

## Target platform

- **Utama**: Windows x64 (core diperiksa dengan target
  `x86_64-pc-windows-msvc` di CI).
- **Pendamping**: Android `arm64-v8a` via UniFFI dengan verifikasi alignment
  16 KB (`llvm-readelf`) di CI.
- CI utama: `ubuntu-latest`. Toolchain dipatok di `rust/rust-toolchain.toml`
  (Rust **1.100.1**, terverifikasi tersedia — stable 27 Nov 2026).

## Build & test

Seluruh kompilasi/verifikasi Rust dilakukan di **GitHub Actions**
(`.github/workflows/ci-rust.yml` & `ci-ffi-check.yml`) — tidak ada build
lokal. Di CI, dari direktori `rust/`:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check   # lisensi & kebijakan dependensi (rust/deny.toml)
cargo audit        # advisory RustSec
```

`Cargo.lock` dikomit dan dipakai dengan `--locked` setelah bootstrap CI
pertama (identitas bot `github-actions[bot]`, lihat `AGENTS-CORE.md`).

## Lisensi

Apache-2.0 (clean-room). Lihat `LICENSE` dan `NOTICE-CORE.md`.
Atribusi paper/referensi ada di `NOTICE-CORE.md`; kebijakan lisensi di
`docs/security.md` dan ADR-0003/0004.

## Dokumentasi

- `AGENTS-CORE.md` — instruksi agen core
- `docs/contracts/` — spesifikasi API core, kontrak UniFFI, events & errors
- `docs/algorithms.md` — definisi, rumus, kompleksitas, oracle test
- `docs/formats.md` — format impor/ekspor & lossiness
- `docs/security.md` — threat model & batas sumber daya
- `docs/core-audit.md` — audit referensi & bukti milestone
- `docs/adr/` — architecture decision records
- `docs/prompts/PROMPT-AGENT-CORE.md` — master prompt verbatim
