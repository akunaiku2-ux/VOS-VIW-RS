# Release Checklist — Biblionexa Core (`core-ready-v1.0.0` dan setelahnya)

> Dokumen ini mencatat checklist rilis AGENT-CORE terhadap master prompt
> §27.6 (M5) dan §27.7 (M6). Setiap butir diberi status jujur dengan
> bukti; butir yang belum dilakukan dinyatakan `not-started` /
> `di-skip (arahan pengguna 2026-12-24)`. Checklist ini mencerminkan
> apa yang **benar-benar** dilakukan untuk tag `93f990a`, bukan
> aspirasi.

Legenda status: `done` (terverifikasi CI/commit), `documented`
(selesai sebagai dokumen), `partial`, `not-started`, `di-skip`.

## Pra-rilis (M5 — security, license, release hardening)

- [x] **done** — Full `cargo deny check` (skema cargo-deny ≥ 0.19;
  advisory scope; license allowlist-only permissive termasuk
  CDLA-Permissive-2.0 untuk `webpki-roots`) — hijau di `ci-rust`.
- [x] **done** — `cargo audit` tanpa advisory kritis yang belum
  ditangani — hijau di `ci-rust`; gate versi SQLite bundled ≥ 3.54.1
  (RUSTSEC-2026-0459) — hijau.
- [x] **done** — Dependency tree review: terutama untuk rendering,
  network, parser; dependensi yang dievaluasi dan ditolak dicatat di
  `docs/core-audit.md` §Fase 0 (`biblib`, `leiden-rs`, `petgraph`,
  `resvg`/`svg2pdf`, `forceatlas2`) dengan alasan.
- [x] **done** — XML parser hardening (anti-XXE, anti-XML-bomb, depth
  limit) dikode+test; CSV formula injection; path traversal; secret
  redaction; anonymization leakage review — lihat `docs/security.md`
  dan test terkait.
- [x] **done** — SSRF review OpenAlex (host allowlist, header Bearer,
  tanpa fetch URL dari metadata impor, batas response size).
- [x] **done** — Fuzzing: fuzz-lite deterministik + smoke
  coverage-guided libFuzzer (3 target, 45 s) **verified** (dispatch
  `51621041221`; perluasan cakupan parser `52008754175`).
  **Catatan:** fuzzing **kontinu** `not-started`.
- [x] **done** — Resource-limit testing: `ResourceLimits`
  (file size, record count, nesting, nodes/edges, response size) +
  matriks pengukuran CPU/RSS/allocation (dispatch `51936955870`,
  `52117962431`, `52074137417`, `52128595542`, `52173639358`,
  `52180584439`, `53039003634` — lihat `docs/benchmarks/resource-usage.md`,
  `docs/benchmarks/resource-graph-matrix.md`).
- [x] **done** — Performance regression check (relatif): ring 50k
  Louvain, gate 2.0× — verified (dispatch `51623072924`). Cakupan
  penuh §26 tetap **not-started**.
- [x] **documented** — Dokumentasi keamanan lengkap:
  `docs/security.md` (assets, trust boundaries, threat actors,
  mitigations, residual risks, security-test mapping).
- [x] **done** — Stub scan & secret scan di CI — hijau; stub scan
  repo-lokal pada audit 2026-12-24: **0** `todo!`/`unimplemented!`.
- [x] **done** — `docs/security.md` acceptance terpenuhi; tidak ada
  data leakage yang diketahui pada ekspor anonimized.

## Rilis (M6 — core release)

- [x] **done** — Final CI hijau pada commit rilis `93f990a`:
  `ci-rust` 51605555645, `ci-ffi-check` 51605555512.
- [x] **done** — Final audit: `docs/core-audit.md` (milestone table +
  update verifikasi) dan audit total 2026-12-24.
- [x] **done** — Contracts documented (`docs/contracts/**`),
  `CHANGELOG.md` 0.1.0 → 1.0.0, ADR 0001–0031.
- [x] **done** — Changelog & release notes: `CHANGELOG.md`
  `[1.0.0]` + GitHub Release `Biblionexa Core core-ready-v1.0.0`
  (2026-12-24T14:35:35Z) dengan bagian keterbatasan yang dinyatakan.
- [x] **done** — Tag `core-ready-v1.0.0` diterbitkan dari bukti
  (`93f990a`); tidak dipindah setelahnya. Perkembangan aditif
  sesudahnya (kontrak → 1.12.0) tercatat di `[Unreleased]` tanpa
  tag baru (di luar mandat).
- [x] **done** — Status Board `#2` diperbarui (kontrak 1.12.0, HEAD
  terbaru, run CI terbaru, blocker).
- [x] **done** — Laporan akhir §30.2: `docs/core-final-report.md`.
- [x] **done** — Android FFI check (`ci-ffi-check`, arm64-v8a + 16 KB
  ELF alignment + binding Kotlin) dan Windows core check — hijau
  pada commit rilis dan setelahnya.
- [x] **done** — Benchmark & keterbatasan dipublikasikan:
  `docs/benchmarks/**`, release notes, `docs/adr/0015`.
- [ ] **not-started** — Cakupan penuh master §26 (fixture nyata,
  OpenAlex live measurement, baseline lintas-runner); pengukuran
  perangkat Android **di-skip** atas arahan pengguna 2026-12-24.
- [ ] **not-started** — Verifikasi konsumsi aktual oleh AGENT-UI
  (issue `#4`; kepemilikan UI).
- [x] **done** — Tidak ada file milik AGENT-UI/AGENT-RESEARCH yang
  diubah oleh increment CORE (audit territorial di `docs/core-audit.md`).

## Checklist operasional (untuk rilis berikutnya)

1. Verifikasi `git log` dan HEAD == commit yang akan ditag.
2. Pastikan `ci-rust` + `ci-ffi-check` hijau pada HEAD tersebut
   (periksa run push, bukan run PR).
3. Tanyakan ke pengguna apakah tag/release baru dimandatkan; master
   prompt hanya menyetujui `core-contract-v0.1.0` dan
   `core-ready-v1.0.0` — tag baru di luar mandat dilarang tanpa
   keputusan pengguna.
4. Perbarui `CHANGELOG.md` bagian `[Unreleased]` → versi rilis;
   perbarui `docs/core-final-report.md` dan Status Board `#2`.
5. Terbitkan release via `gh release create` hanya dengan bukti run
   CI; jangan pernah mencantumkan angka tanpa dispatch aktual.
6. Jangan memindahkan tag yang sudah ada.
