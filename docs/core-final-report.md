# AGENT-CORE — Laporan Akhir (§30.2)

> Status: laporan akhir berbasis bukti untuk `core-ready-v1.0.0` dan
> pekerjaan lanjutan yang berjalan di atasnya. Setiap pernyataan dapat
> ditelusuri ke commit, workflow, test, atau dokumen yang disebutkan.
> Yang **tidak** tersedia dinyatakan eksplisit sebagai `not-started` /
> `blocked` / `deferred`, bukan disembunyikan (CORE-HC-11).

## Identitas repository

- Repository: `akunaiku2-ux/VOS-VIW-RS`
- Lisensi: Apache-2.0 (`LICENSE`); atribusi inti: `NOTICE-CORE.md`
- Kode sumber inti: `rust/` (workspace), kontrak: `docs/contracts/**`
- Master prompt sumber: `PROMPT-AGENT-CORE.md` (root), verbatim di
  `docs/prompts/PROMPT-AGENT-CORE.md`; 3968 baris, 100922 byte,
  SHA-256 `d3e1bc3981339aa6d9aa86d967b65f474434a046eb8573c27ca0b0d2ef973ac1`
  (verifikasi ulang di `docs/core-audit.md` §Step 0).
- Ownership: AGENT-CORE tidak mengubah path milik AGENT-UI
  (`windows/**`, `app-android/**`) maupun AGENT-RESEARCH (`research/**`);
  audit territorial per increment dicatat di `docs/core-audit.md`.

## Commit SHA dan release tag

- Tag `core-contract-v0.1.0` → `93f990a55cdc2d11907cc4c84c3091a0852c24cf`
- Tag `core-ready-v1.0.0` → `93f990a55cdc2d11907cc4c84c3091a0852c24cf`
  (GitHub Release `Biblionexa Core core-ready-v1.0.0`, published
  2026-12-24T14:35:35Z; release notes memuat keterbatasan yang
  dinyatakan).
- Perkembangan sesudah tag (aditif, tanpa tag baru — master prompt hanya
  menyetujui dua tag core) tercatat di `CHANGELOG.md` bagian
  `[Unreleased]` dan di `docs/core-audit.md`. Kontrak aditif saat ini
  **1.12.0** (`CONTRACT_VERSION` di `rust/crates/bibsna-core/src/lib.rs`;
  `docs/contracts/uniffi-contract.md` mencatat hal yang sama).
- HEAD `main` yang diverifikasi untuk audit ini: `cd700b7`
  (merge PR #120). CI hijau pada commit yang sama (lihat bawah).

## Rust toolchain

- Toolchain dipatok: **1.100.1** (`rust/rust-toolchain.toml`,
  `rust-version = "1.100.1"` di manifest workspace).
- SQLite runtime ≥ 3.54.1 digerbang di CI (RUSTSEC-2026-0459);
  `rusqlite 0.43.0` dengan bundled SQLite.

## Contract version

- **1.12.0** (aditif terhadap 1.0.0; tidak ada breaking change;
  breaking change setelah baseline wajib issue `handoff:core-to-ui` +
  ADR + bump versi sesuai `docs/contracts/core-api-spec.md` §12).
- Riwayat aditif tercatat di `CHANGELOG.md` dan ADR 0001–0031+
  (lihat `docs/adr/`, 0001–0999 adalah teritori AGENT-CORE).

## Crate inventory (11)

`bibsna-model`, `bibsna-ingest`, `bibsna-nlp`, `bibsna-netgen`,
`bibsna-algo`, `bibsna-stats`, `bibsna-render`, `bibsna-db`,
`bibsna-core` (facade `BibSnaEngine`), `bibsna-ffi` (UniFFI),
`bibsna-uniffi-bindgen`. Ditambah `rust/fuzz` (harness libFuzzer,
opt-in) dan `rust/benches` di dalam crate masing-masing.

## Feature inventory (ringkas)

- Domain model: record bibliografik, graph (CSR), RNG deterministik, jobs.
- Ingestion: RIS/BibTeX/MEDLINE NBIB/EndNote Tagged/EndNote XML/PubMed
  XML/multi-DB CSV dengan diagnostics terstruktur; OpenAlex REST/OQL
  client (Bearer opsional, header `Authorization`, tanpa key untuk
  halaman pertama, `meta.timed_out` → partial); deduplication berlapis
  (exact DOI, exact title+year, fuzzy title) + audit log.
- NLP: tokenisasi EN/ID + stopwords, thesaurus, KL relevance.
- Netgen: co-authorship/co-occurrence/citation/coupling/co-citation,
  full+fractional, fuzzy reference matching, proyeksi bipartit
  Raw/Cosine, association strength; cancellation-hardened.
- Algo: SNA metrics (betweenness exact/approx, PageRank, k-core, …),
  Louvain + simplified Leiden (clean-room), VOS / ForceAtlas2
  (exact + Barnes–Hut) / Fruchterman–Reingold; ego network & shortest
  path cancellable; `estimate_memory` checked-arithmetic.
- Stats: h/g/m, Bradford, Lotka, Callon themes, Kleinberg bursts,
  trend topics, anonymizer.
- Render: label quadtree, KDE heatmap, SVG/PDF/PNG (600 DPI), eksporter
  GEXF/GraphML/GML/Pajek/CSV/VOS-JSON + ekspor JSON netral
  (`papers.json`, `network_snapshot.json`).
- Facade `BibSnaEngine` + `self_check()`; UniFFI boundary dengan panic
  guard, `FfiCancellationToken`, `ProgressCallback`, JSON envelope
  aditif, byte-payload PNG (`render_map_png_dpi[_cancellable]`,
  batas 64 MiB).

## Test summary

- 293 fungsi `#[test]` di `rust/**` (dihitung ulang pada audit ini);
  fixture Zachary Karate Club (34 node / 78 edge, Q ∈ [0.35, 0.50]),
  fixture analitik K5/C5/star/path, round-trip exporter, signature
  render, anonymizer leakage, cancellation, redaction, determinisme.
- Fuzz: fuzz-lite deterministik (stable) + libFuzzer coverage-guided
  di `rust/fuzz` (`fuzz_biblio`, `fuzz_xml`, `fuzz_sna`);
  smoke 45 s × 3 target **verified** pada dispatch `51621041221`
  (`1c311cf`); perluasan cakupan parser **verified** pada dispatch
  `52008754175`. Fuzzing **kontinu**: `not-started`.
- Stub scan pada audit ini: **0** `todo!`/`unimplemented!` di `rust/**`.

## CI status

- Pada tag `core-ready-v1.0.0` (`93f990a`): `ci-rust` **success**
  (run `51605555645`) — fmt, clippy `-D warnings`, `cargo test
  --workspace`, gate versi SQLite bundled ≥ 3.54.1, `cargo deny check`
  (skema cargo-deny ≥ 0.19, allowlist permissive), `cargo audit`,
  stub scan, secret scan. `ci-ffi-check` **success** (run
  `51605555512`).
- Audit ini pada HEAD `main` `cd700b7`: `ci-rust` **success**
  (run `53043975044`), `ci-ffi-check` **success** (run `53043974997`);
  `ci-windows` pada merge `346ec99` juga **success** (run
  `53042554202`); `ci-windows` bersifat observasional.
- Merge core terakhir (#109, #111, #113, #115, #117, #119, #120,
  #121) masing-masing melewati check hijau sebelum merge; lihat
  `CHANGELOG.md` `[Unreleased]` dan `docs/core-audit.md`.
  PR #108/#110/#112/#114/#116/#118 adalah teritori UI (AGENT-UI)
  dan tidak diklaim di sini.

## Android FFI status

- `ci-ffi-check` (pull_request dan push): build Android `arm64-v8a`
  + pembuatan binding Kotlin UniFFI; **lulus**.
- 16 KB ELF alignment: **verified** di `ci-ffi-check` (pemeriksaan
  `llvm-readelf` 16 KB page alignment).
- Dispatch Android `ci-android-arm64` hijau pada head PR terkait
  (mis. head `6f5233b`/`8a06bd4` era PR #13:
  `51663188134`/`51672162533`). Verifikasi konsumsi nyata di
  emulator/perangkat: **not-started** (di luar lingkup; lihat
  §Keterbatasan dan arahan pengguna tertanggal 2026-12-24).

## Windows target status

- `ci-ffi-check`: `x86_64-pc-windows-msvc` core check **lulus**.
- `ci-windows` (observasional): build + test shell Windows pada PR
  terkait **success**. Shell Windows adalah teritori AGENT-UI;
  AGENT-CORE tidak mengubahnya.

## License audit evidence

- `cargo deny check`: advisory (scope `deny` ≥ 0.19), bans, sources,
  dan **lisensi allowlist-only permissive** (MIT/Apache-2.0/BSD/ISC/
  Zlib/CDLA-Permissive-2.0 untuk data root store) — hijau di CI.
- Dependensi yang dievaluasi dan **tidak** dipakai (dengan alasan):
  `biblib`, `leiden-rs`, `petgraph`, `resvg`/`svg2pdf` — ADR-0002,
  0003, 0004, 0007. `biblib`/`leiden-rs` tidak terverifikasi API-nya
  pada audit Fase 0; implementasi clean-room dipilih dan deviasi
  dinyatakan, tidak disembunyikan.
- Fixture Karate Club & kandidat real-graph:
  `docs/core-audit/license-and-attribution.md` — tidak ada kandidat
  yang melewati full clearance review; data nyata tetap `not-started`.

## Security audit evidence

- `docs/security.md` lengkap (trust boundaries, redaction, resource
  limits, XML hardening, SSRF review, CSV formula injection review,
  anonymization review).
- CI gates: secret scan, stub scan, `cargo audit` — hijau.
- Resource limits + cancellation untuk pekerjaan berat (CORE-HC-07);
  panic guard FFI (CORE-HC-08); tidak ada path panic runtime yang
  diketahui di permukaan publik.
- Tidak ada data leakage yang diketahui pada ekspor anonimized
  (anonymizer + leakage test).
- SSRF: OpenAlex client hanya mengakses host OpenAlex; tidak ada
  redirect-following ke host arbitrary; key tidak pernah dicatat.

## Benchmark summary (bukti run aktual; bukan SLO)

Angka hanya dari run CI aktual; tidak ada extrapolasi lintas runner
sebagai SLO. Detail per item di `docs/benchmarks/**` (29 dokumen) dan
`docs/core-audit.md`. Representatif:

- Ring 50k Louvain baseline `8.898350809 s` / `6.961186382 s`;
  gate relatif awal 2.0× lulus (run `51623072924`).
- Six-dataset Louvain matrix run `51625827104`/`51626056955`
  (`c51dcba`): rasio mean lintas-run 1.306233–1.417997 — variasi
  runner material; observasional.
- Import RIS sintetis 20k record: `51658588958` (0.194294952 s mean,
  102936 records/s), re-verified `52125964389` (137005 records/s).
- Seven-format import throughput: `52006080266` — 21 sampel/7 format.
- Resource matrix 22 cases/66 samples: dispatch `53039003634`
  (head `658cfa3`, job `164234011459`) — completeness gate 66/22
  (verbatim); metodologi benchmark di `docs/adr/0015-benchmark-methodology.md`,
  worked example Student-t n=3 di `docs/benchmarks/confidence-interval-methodology.md`.
- Cancellation matrices (Louvain 9/3 `51629036032`; layout 36/12
  `51942021308`; netgen 18/6 `53035798039`; shortest-path 36/12
  `53033488768`; antara lain) — semuanya hasil `Cancelled` sesuai
  kontrak.
- **Cakupan penuh master §26 belum tercapai** (lihat §Keterbatasan);
  methodology-only increments tidak menambah cakupan.

## Known limitations (yang dinyatakan)

1. **Cakupan penuh master §26 `not-started`**: fixture bibliographic
   nyata, pengukuran jaringan OpenAlex live, performa Android
   (perangkat/emulator), dan baseline lintas-runner — tidak diklaim.
2. Fuzzing kontinu `not-started` (hanya fuzz-lite + smoke coverage-guided).
3. M4 (UI consumption): sebagian dilaporkan AGENT-UI; verifikasi
   runtime emulator/perangkat dan layar tersisa **not-started**;
   sejak 2026-12-24 arahan pengguna menyatakan pengujian perangkat
   nyata di luar lingkup (`lewati`).
4. Companion API (Crossref/Europe PMC/Semantic Scholar): `not-started`.
5. UniFFI async & `read_file_fd`: `deferred`; GEXF dynamic attributes,
   GraphML nested graph: diagnostik eksplisit; PDF memakai font standar.
6. Benchmark angka hanya berlaku untuk runner/commit yang diukur;
   tidak ada SLO lintas platform; Windows matrix observasional.
7. Desktop Windows x64 portable distribution adalah artefak AGENT-UI
   (`app-windows-x64-portable.zip`), bukan bagian dari core; Android
   APK dan keystore juga milik AGENT-UI. Keystore rilis **tidak**
   dimiliki/dikelola AGENT-CORE.
8. `core-ready-v1.0.0` menunjuk `93f990a`; perkembangan aditif
   setelahnya (kontrak 1.12.0) belum diberi tag baru — tag baru di luar
   mandat master prompt.

## Release checklist

- `docs/release-checklist.md` (master §27.6/§27.7) mencatat setiap
  butir M5/M6 dengan bukti aktual (deny/audit/SQLite gate hijau;
  fuzz smoke verified; gate regresi 2.0× ring 50k; tag `93f990a`;
  release notes; Status Board; laporan §30.2) atau status terbuka
  (§26 penuh, konsumsi UI, fuzzing kontinu, perangkat di-skip).

## Open issues (pada audit ini)

- `#4` — `[HANDOFF:core-to-ui]` Konsumsi kontrak core-ready oleh
  AGENT-UI; tetap **OPEN** (kepemilikan UI).
- `#12` — `[HANDOFF:ui-to-core]` FFI render PNG DPI; sisi CORE selesai
  (ADR-0021/0022; `render_map_png_dpi[_cancellable]` di `main`, batas
  64 MiB, token sebelum/sesudah render); ditutup pada increment audit
  ini atas permintaan AGENT-UI ("Mohon AGENT-CORE menutup issue ini
  bila setuju").
- `#14` — `[HANDOFF:ui-to-core]` Facade ego/path, Callon, Burst,
  Leiden, OpenAlex; sisi CORE selesai (kontrak aditif 1.4.0 → 1.12.0);
  ditutup pada increment audit ini atas permintaan yang sama.
- Tidak ada PR terbuka milik increment audit ini pada saat penulisan;
  handoff `handoff:research-to-core` tidak ada yang terbuka.

## Handoff status

- core → ui (`#4`): kontrak tersedia dan dikonsumsi sebagian;
  acceptance akhir milik AGENT-UI.
- ui → core (`#12`, `#14`): sisi core selesai & terverifikasi CI;
  ditutup dengan bukti 2026-12-24.
- research: konsumsi netral exporter `papers.json`/`network_snapshot.json`
  telah diverifikasi melalui PR #86 (AGENT-RESEARCH); CORE tidak mengubah
  teritori research.
- Status Board `#2` diperbarui pada increment ini (kontrak 1.12.0,
  HEAD `cd700b7`, release, run CI terbaru, blocker pengujian perangkat
  yang di-skip atas arahan pengguna).

## Kesimpulan

`core-ready-v1.0.0` diterbitkan dari bukti CI pada `93f990a` dengan
keterbatasan yang dinyatakan; pekerjaan setelahnya bersifat aditif dan
terlacak di `CHANGELOG.md` `[Unreleased]` serta `docs/core-audit.md`.
Item terbuka yang tersisa berada di luar kendali AGENT-CORE (konsumsi
UI, pengujian perangkat nyata — di-skip atas arahan pengguna
2026-12-24, fixture nyata, §26 menyeluruh, fuzzing kontinu) dan
 dinyatakan terbuka, bukan selesai.
