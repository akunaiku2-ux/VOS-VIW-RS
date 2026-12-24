# AGENT-RESEARCH — Audit M0 (Agent Skills, standar metodologis, status 36 modul)

Dokumen ini adalah keluaran M0 (`research-contract-v0.1.0`). Setiap klaim status
dibedakan secara jujur: **scaffold** (kompilabel, belum berfungsi),
**implemented**, **tested**, **verified** (bukti CI), atau **not-started**.

## 1. Agent Skills yang ditelaah

| Sumber | Yang diadopsi (metodologi, bukan kode) | Dampak pada proyek |
| --- | --- | --- |
| `obra/superpowers` | Alur desain → rencana → implementasi; TDD merah-hijau; YAGNI; DRY; debugging sistematis | Setiap modul dimulai dari test matematis (lihat `docs/research-algorithms.md` §4). |
| `addyosmani/agent-skills` | Gerbang kualitas (quality gates), review lima sumbu (*five-axis review*), verifikasi sebelum merge | CI wajib hijau sebelum tag; review PR mengikuti checklist `AGENTS-RESEARCH.md`. |

Kedua repositori dibaca sebagai sumber metodologi. Tidak ada kode dari keduanya yang disalin.

## 2. Standar metodologis ilmiah yang dijadikan acuan

| Area | Standar | Dipakai di |
| --- | --- | --- |
| SLR | PRISMA 2020 (Page et al., *BMJ* 2021) — kotak & panah resmi | `T2-06` |
| Risk of bias | RoB 2 (Sterne et al., 2019), ROBINS-I, CASP, JBI | `T2-09` |
| Meta-analisis | Borenstein et al., Hedges' *g*, DerSimonian & Laird (1986), REML (Viechtbauer), Egger et al. (1997), Begg & Mazumdar (1994) | `T3-09`, `T3-10` |
| Bibliometrik | Egghe *g*-index, Zhang *e*-index, Harzing *hI,norm*/*hI,annual*/*AWCR*, Cobo et al. (2011) Inclusion Index, Marx et al. (2014) RPYS, Chen & Leydesdorff (2014) Dual-Map, Garfield Historiograph | `T1-07`, `T3-04..T3-07` |
| OpenAlex | API & OQL Des 2026; `api_key` opsional; batas 10 req/s tanpa key, 30 req/s dengan key | `T3-14`, `T1-08` |
| Peta dunia | Natural Earth 110m (Public Domain / CC0) | `T3-02` (ADR-0204) |

## 3. Keputusan M0 yang dicatat

- Workspace mandiri `research/` (ADR-0200) dengan DTO netral dan tanpa `workspace = true`.
- Toolchain: `research/rust-toolchain.toml` disalin byte-for-byte dari
  `rust/rust-toolchain.toml` (channel `1.100.1`, komponen `rustfmt`, `clippy`).
- Dependensi inti dikunci ke versi yang sudah lulus CI di core: `rusqlite 0.43.0`,
  `uniffi 0.32.2`, `serde 1.0`, `serde_json 1.0`, `thiserror 2`.
- Penyesuaian terhadap master prompt (dicatat, bukan diam-diam):
  1. `dtolnay/rust-toolchain@master` mewajibkan input `toolchain`; ditambahkan `"1.100.1"`
     pada `ci-research.yml` dan `ci-research-ffi.yml` (isi lain verbatim).
  2. Lockfile `research/Cargo.lock` dibootstrap oleh workflow sementara
     `ci-research-bootstrap.yml` dengan identitas `github-actions[bot]`. Workflow ini
     **dihapus sebelum merge** sesuai master prompt §13.1.
  3. Pada `ci-research-ffi.yml`, langkah `android-actions/setup-android@v3` + `sdkmanager`
     digantikan `nttld/setup-ndk@v1` dengan `ndk-version: r27c` (= `ndk;27.2.12479018`),
     pola yang sama dengan `ci-ffi-check` milik core yang sudah hijau. Alasan: langkah
     setup-android gagal pada runner (log unduhan tidak tersedia dari sandbox).
  4. Branch kerja memakai branch sesi Arena `arena/7f33a1df-vos-viw-rs`, bukan
     `research/init-prompt`, karena aturan sesi tidak mengizinkan branch lain.

## 4. Status 36 modul (per M0)

| ID | Modul | Crate | Status M0 |
| --- | --- | --- | --- |
| T1-01..T1-08 | Discovery & Impact | `res-discovery` | scaffold (registry ID) |
| T2-01..T2-10 | SLR / PRISMA / Active Learning | `res-slr` | scaffold (registry ID) |
| T3-09, T3-10, T3-17 | Meta-analysis & statistik | `res-meta` | scaffold (registry ID) |
| T3-01..T3-08, T3-13, T3-15 | Visualisasi lanjut | `res-viz-adv` | scaffold (registry ID) |
| T3-11, T3-12, T3-14, T3-16, T3-18 | Corpus, NLP, enrichment, report | `res-corpus` | scaffold (registry ID) |

Infrastruktur M0 yang sudah ada dan diuji unit: `res-model` (DTO, cancellation,
progress clamp, SplitMix64 seeded RNG), `res-db` (gerbang SQLite ≥ 3.54.1),
`res-svg` (builder SVG deterministik + escape XML + validasi warna), `res-core`
(`ResearchEngine` + `self_check()`), `res-ffi` (UniFFI, panic guard), `res-uniffi-bindgen`.

Bukti CI untuk M0 akan dicantumkan pada PR dan pada tag `research-contract-v0.1.0`.
Modul yang berstatus scaffold **belum** dinyatakan selesai.
