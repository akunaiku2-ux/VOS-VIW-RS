# Core Audit — Bukti Milestone & Keputusan Verifikasi

Dokumen ini memisahkan status `implemented` / `tested` / `verified` /
`blocked` / `not-started` (master CORE-HC-11). "Verified" hanya bila ada run
CI hijau yang dapat ditautkan.

## Verifikasi prompt verbatim (Step 0)

- Sumber: `AGEN-1-CORE-EXPANDED.md` terlampir pengguna.
- Tujuan: `docs/prompts/PROMPT-AGENT-CORE.md` (master §2.1) dan salinan
  identik `PROMPT-AGENT-CORE.md` di root sesuai tautan pesan pengguna.
- Hasil: `wc -l` = 3968 baris; ukuran = 100922 byte; SHA-256 =
  `d3e1bc3981339aa6d9aa86d967b65f474434a046eb8573c27ca0b0d2ef973ac1`
  untuk sumber dan kedua salinan; `cmp` byte-for-byte bersih.

## Verifikasi versi (Fase 0, 2026-12-24)

| Item | Klaim spesifikasi awal | Hasil verifikasi sumber resmi | Keputusan |
|---|---|---|---|
| Rust toolchain `1.100.1+` | dipatok | **Tersedia**: stable 1.100.1 rilis 27 Nov 2026 (version.rs / Rust blog); 1.101.0 stable 24 Des 2026 | Dipakai `1.100.1` di `rust/rust-toolchain.toml` |
| `rusqlite >= 0.43.0`, SQLite ≥ 3.54.1 | wajib | rusqlite 0.43.0 ada (15 Nov 2026, MSRV 1.89); RUSTSEC-2026-0459 patched di libsqlite3-sys ≥0.39.0/SQLite 3.54.0, 3.54.1 di 0.39.1 | `rusqlite 0.43.0` bundled; test menegaskan runtime ≥ 3.54.1 |
| `uniffi 0.32.2` | target | Ada di crates.io (23 Sep 2026), MPL-2.0; `setup_scaffolding!` + `uniffi_bindgen_main` (feature `cli`) sesuai dokumentasi resmi | Dipakai 0.32.2 |
| `biblib 0.10.0` | parser | Dievaluasi: API tidak diverifikasi memadai untuk variasi ekspor nyata (CSV alias, MEDLINE, EndNote) pada audit ini | **Tidak dipakai**; parser ditulis sendiri dengan diagnostics lebih kaya (ADR-0002). Deviasi dinyatakan, bukan diam-diam. |
| `leiden-rs 0.8.1` | clustering | Dievaluasi: API & jaminan konektivitas tidak terverifikasi pada audit | **Tidak dipakai**; Louvain + Leiden-sederhana clean-room (ADR-0004), definisi deviasi di algorithms.md |
| `petgraph 0.8.3` | graf | Tidak dibutuhkan; representasi sendiri (adjacency + CSR lokal) memberi kontrol determinisme/policy yang dibutuhkan | Tidak dipakai (ADR-0007) |
| `resvg 0.51.0`, `svg2pdf 0.13.0` | rendering | Risiko versi `usvg` yang diperingatkan master §17.6; PDF/PNG mandiri memenuhi signature/dimensi teruji dengan dependensi nol | **Tidak dipakai** (ADR-0003) dengan keterbatasan dinyatakan |
| OpenAlex kuota/key | angka awal | Diverifikasi docs resmi Des 2026: key gratis via query `api_key` **atau** header `Authorization: Bearer`; cursor paging: halaman pertama tanpa key, halaman berikut wajib key; per_page maks 100 | Header Bearer; tanpa key tetap berfungsi halaman pertama; tidak muncul angka kuota harga di UI/dokumen sebagai klaim |
| OpenAlex OQL | endpoint | Diverifikasi: validasi `GET /query/oql/{q}` gratis; eksekusi `POST /` body `{"oql": "..."}`; batas waktu server ~5 dtk, jawaban parsial dikembalikan | Diimplementasikan sesuai itu; `meta.timed_out` → partial |

## Audit referensi

- `CWTSLeiden/networkanalysis` (MIT): konsep energi VOS, attachment/
  repulsion, random starts, parameter step — dibaca sebagai referensi konsep;
  implementasi VOS kami adalah gradien clean-room dengan kendala skala
  (algorithms.md §4). Tidak ada kode yang disalin.
- `neesjanvaneck/VOSviewer-Online`: skema JSON `network.items/links`,
  `config`, `info`, field item (id, label, x, y, cluster, weights, scores,
  description, url) dipakai untuk kompatibilitas format (§10.7/format.md).
- Skills agen (`obra/superpowers`, `addyosmani/agent-skills`): prinsip
  TDD/debugging sistematis/release discipline disarikan ke `AGENTS-CORE.md`
  tanpa menyalin instruksi yang bertentangan dengan hard constraints.
- Repositori referensi tidak dikloning ke dalam repo ini (audit berbasis
  dokumentasi/struktur publik yang terverifikasi; folder `refs/` di-gitignore).

## Status milestone

| Milestone | implemented | tested | verified (CI) |
|---|---|---|---|
| M0 foundation + kontrak v0.1.0 | ya | CI scaffold | menunggu run CI PR ini |
| M1 model/db/ingestion | ya | unit+integration crates | menunggu run CI PR ini |
| M2 NLP/netgen/algo | ya | fixture klasik (Karate, bintang, K5, path) | menunggu run CI PR ini |
| M3 stats/render/core/ffi | ya | round-trip & signature tests | menunggu run CI PR ini (android/windows) |
| M4 handoff UI | tidak ada issue handoff:ui-to-core terbuka pada repo (repo baru) | — | — |
| M5 hardening | deny.toml + audit di CI, security tests | ya | menunggu run CI |
| M6 release | laporan ini; tag `core-ready-v1.0.0` dari head PR | — | tag hanya dibuat setelah CI hijau pada commit yang sama |

## Keterbatasan yang dinyatakan (bukan stub)

- Companion API (Crossref/Europe PMC/Semantic Scholar): not-started, tidak diklaim.
- UniFFI async & `read_file_fd`: deferred ke kontrak berikutnya; permukaan v1 sinkron.
- GEXF dynamic attributes, GraphML nested graph, EndNote XML subset: diagnostics eksplisit.
- PDF memakai font standar; tidak ada embedding.
- Benchmark skala 50k node: tersedia sebagai test `#[ignore]` + estimator memori;
  tidak diklaim telah dijalankan tanpa bukti run CI khusus.

## Catatan identitas bot

Bootstrap `Cargo.lock` dan auto-format dalam workflow memakai
`github-actions[bot]` / `41898282+github-actions[bot]@users.noreply.github.com`
(master §2.3). Commit sesi ini juga memakai identitas yang sama sesuai mandat pengguna.
