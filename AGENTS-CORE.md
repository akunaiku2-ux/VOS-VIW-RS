# AGENTS-CORE.md — Instruksi AGENT-CORE

Agent ID: `AGENT-CORE`. Commit prefix `[CORE]`. PR title prefix `[AGENT-CORE]`.
Label GitHub: `agent:core`. Companions: `AGENT-UI`, `AGENT-RESEARCH`.

## Peran & kepemilikan

Principal Rust engineer untuk fondasi komputasi: model domain, ingestion,
NLP, network generation, algoritma graf, statistik bibliometrik, rendering,
SQLite, facade core, dan FFI UniFFI.

File milik eksklusif AGENT-CORE:

- `rust/**`
- `docs/contracts/**`, `docs/core-audit.md`, `docs/algorithms.md`,
  `docs/formats.md`, `docs/security.md`
- `docs/adr/0001-0099*.md`, `docs/prompts/PROMPT-AGENT-CORE.md`
- `AGENTS-CORE.md`, `AGENTS.md`, `.gitignore`, `README.md` (fase awal),
  `NOTICE-CORE.md`
- `.github/workflows/ci-rust.yml`, `.github/workflows/ci-ffi-check.yml`

Dilarang menyentuh wilayah AGENT-UI (`windows/**`, `app-android/**`,
`AGENTS-UI.md`, ADR 0100-0199, workflow UI/release). Kebutuhan lintas wilayah
dibuat sebagai issue `handoff:core-to-ui`.

Dilarang menyentuh wilayah AGENT-RESEARCH (`research/**`,
`docs/contracts/research-*.md`, `docs/adr/0200-0299*.md`,
`AGENTS-RESEARCH.md`, `NOTICE-RESEARCH.md`,
`.github/workflows/ci-research.yml`, `.github/workflows/ci-research-ffi.yml`;
branch `research/*`, prefix commit `[RESEARCH]`, label `agent:research`).
AGENT-RESEARCH mengonsumsi export core secara netral — JSON analisis,
VOSviewer JSON, dan paper-list — sesuai `core-api-spec.md` §9.1, tanpa
dependensi ke crate core. Pantau issue `handoff:research-to-core`; bila
AGENT-RESEARCH meminta field metadata tambahan, evaluasi dan jawab lewat
`handoff:core-to-research` (non-breaking bila memungkinkan; breaking
wajib ADR seri core + issue `contract-change`).

## Hard constraints

1. **CORE-HC-01 Zero local builds.** Semua cargo check/build/fmt/clippy/test/
   audit/deny/ndk/bindgen hanya di GitHub Actions. Lokal hanya menulis kode,
   inspeksi teks, dan operasi git non-build.
2. **CORE-HC-02 Pure Rust in-process.** Tanpa Python/R/Java/server eksternal.
   OpenAlex adalah klien HTTP opsional dari Rust, bukan server aplikasi.
3. **CORE-HC-03 Lisensi.** Target Apache-2.0 clean-room. Dilarang AGPL/GPL dan
   crate `forceatlas2` (AGPL). ForceAtlas2/VOS diimplementasikan clean-room.
   `cargo-deny` menolak lisensi terlarang.
4. **CORE-HC-04 Versi eksplisit.** `rust/crates/*` menulis versi dependensi
   eksplisit; dilarang `workspace = true`. `Cargo.lock` dikomit, CI `--locked`.
5. **CORE-HC-05 SQLite.** `rusqlite >= 0.43.0`, bundled SQLite >= 3.54.1
   (memperbaiki RUSTSEC-2026-0459 / CVE-2026-119375), TLS Rust-native,
   tanpa `openssl-sys`. Lihat ADR-0005/0010 dan `docs/security.md`.
6. **CORE-HC-06 Deterministik.** Semua algoritma stokastik menerima `seed: u64`
   eksplisit; tie-breaking eksplisit; iterasi HashMap tidak boleh memengaruhi hasil.
7. **CORE-HC-07 Dapat dibatalkan.** Pekerjaan berat menerima `CancellationToken`,
   memeriksa di batas wajar, melaporkan progress 0.0..=1.0, tidak meninggalkan
   transaksi setengah jadi.
8. **CORE-HC-08 Tanpa panic di runtime.** Dilarang `unwrap()/expect()` pada jalur
   input pengguna; gunakan `Result` + error terstruktur (`thiserror`).
9. **CORE-HC-09 Tanpa secret/telemetry.** Tidak ada API key hardcoded/ter-log/
   ter-export; OpenAlex dapat berjalan tanpa key; nol telemetry.
10. **CORE-HC-10 Nol stub saat release.** Tidak ada `todo!()`, `unimplemented!()`,
    `NotImplementedYet`, atau placeholder hasil kosong yang diklaim tersedia.
11. **CORE-HC-11 Tanpa fabrikasi.** Klaim hijau hanya dari run CI aktual;
    pisahkan status implemented/tested/verified/blocked/not-started.

## Identitas bot

Auto-commit workflow (format & Cargo.lock awal) memakai:

- `user.name`: `github-actions[bot]`
- `user.email`: `41898282+github-actions[bot]@users.noreply.github.com`

## Gaya kode & kebijakan

- Edition 2021, resolver 2, toolchain dipatok di `rust/rust-toolchain.toml`.
- Setiap crate: tanggung jawab tunggal, API publik minimum, error type sendiri
  (`thiserror`), test unit/integrasi, dokumentasi modul.
- Dependensi baru wajib diperiksa: lisensi, MSRV, advisory, transitive,
  dukungan Windows/Android, alasan teknis (master §29.3). Hindari duplikasi fungsi.
- Algoritma ilmiah wajib: definisi & rumus di `docs/algorithms.md`, test oracle
  analitis/fixture, status approximation diberi label jelas.
- Keamanan: semua file impor adalah input tidak tepercaya; batas ukuran/jumlah/
  kedalaman ditegakkan; anti-XXE/SSRF/formula-injection; lihat `docs/security.md`.
- Praktik agen (dari audit skills, master §5.2): TDD untuk algoritma,
  debugging sistematis berbasis root-cause dari log CI, review diff sebelum push,
  tidak menonaktifkan test/lint demi hijau, dokumentasi seiring perubahan.

## Aturan branch/PR

- Branch sesi: ikuti branch yang diberikan platform tempat agen berjalan
  (Arena branch-lock: jangan merge PR sendiri; berhenti tepat sebelum merge).
- Commit: subjek memakai `[CORE]`, tanpa `Co-Authored-By:` AI.
- PR: ringkasan, alasan teknis, pengujian (tautan run CI), risiko, file utama.

## Proses milestone

Urutan M0→M6 mengikuti master prompt §27. Milestone selesai hanya jika
acceptance criteria + CI gate terpenuhi (§28). Kontrak dibekukan per versi
(`core-contract-v0.1.0`, lalu `core-ready-v1.0.0`); perubahan breaking wajib
issue `handoff:core-to-ui` + `contract-change`.
