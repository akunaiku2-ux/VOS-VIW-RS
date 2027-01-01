<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/hero-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/hero-light.svg">
    <img alt="Biblionexa: monogram jaringan node terhubung di samping teks Bibliometrik dan analisis jaringan, lokal di perangkat Anda" src=".github/assets/hero-light.svg">
  </picture>
</p>

<p align="center">
  <a href="LICENSE"><img alt="Lisensi: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-blue?style=flat-square"></a>
  <a href=".github/workflows/ci-rust.yml"><img alt="CI: workflow ci-rust" src="https://img.shields.io/github/actions/workflow/status/akunaiku2-ux/VOS-VIW-RS/ci-rust.yml?branch=main&style=flat-square"></a>
  <a href="https://github.com/akunaiku2-ux/VOS-VIW-RS/releases"><img alt="Rilis terbaru di GitHub" src="https://img.shields.io/github/v/release/akunaiku2-ux/VOS-VIW-RS?style=flat-square"></a>
  <img alt="Platform: Windows x64 dan Android ARM64" src="https://img.shields.io/badge/platform-Windows%20x64%20%7C%20Android%20ARM64-lightgrey?style=flat-square">
</p>

# Biblionexa — Bibliometrics & Social Network Analysis Engine

Biblionexa adalah mesin bibliometrik dan analisis jaringan sosial yang berjalan
di Windows x64 dan Android ARM64. Basisnya 11 crate Rust inti (`rust/`),
aplikasi desktop egui (`windows/`), aplikasi Android Kotlin (`app-android/`),
dan 17 crate research (`research/`) untuk systematic literature review (SLR)
dengan kontrak API 1.1.0 yang dibekukan. Engine intinya murni Rust,
berjalan in-process, dan deterministik.

> [!NOTE]
> Kontrak API research 1.1.0 dibekukan: tidak ada ekspor UniFFI baru.
> Rincian kontrak: [docs/contracts/research-v1.1-api-spec.md](docs/contracts/research-v1.1-api-spec.md).

## Fitur

- **Impor bibliografis (inti).** Parsing RIS, BibTeX, MEDLINE, PubMed XML,
  EndNote (Tagged/XML), dan CSV multi-database dengan diagnostics
  terstruktur. Impor OpenAlex REST/OQL dengan pagination dan cancellation.
  Deduplikasi berlapis (DOI eksak, judul dan tahun eksak, judul fuzzy)
  dengan audit log.
- **NLP, jaringan, dan statistik (inti).** Tokenisasi EN/ID dan stopwords,
  thesaurus, relevansi KL. Jaringan co-authorship, co-occurrence,
  citation, coupling, dan co-citation dengan fractional counting. Metrik
  SNA: betweenness, PageRank, k-core, transitivity, diameter. Komunitas
  Louvain dan Leiden; layout VOS dan ForceAtlas2. Indeks h/g/m, hukum
  Bradford dan Lotka, Callon thematic map, burst Kleinberg, trend topics.
- **Render dan ekspor jaringan (inti).** Heatmap KDE, label quadtree,
  peta SVG/PDF/PNG hingga 600 DPI, serta ekspor GEXF, GraphML, GML,
  Pajek, CSV, dan VOSviewer JSON.
- **Meta dan impor.** Discovery metadata lewat OpenAlex dan Crossref. Impor
  CSV/TSV, spreadsheet XLSX/ODS beserta variannya (xlsm, xlsb, xltx, xls), dan
  Stata `.dta` format 118 yang dibaca native. File SPSS `.sav` dan `.por`
  ditolak dengan pesan error terstruktur, bukan tebakan parser. Impor tabel
  dibatasi 50 MiB, 200.000 baris, dan 500 kolom.
- **SLR.** Screening dengan keputusan tercatat sebagai audit, ekstraksi
  kualitas studi memakai CASP dan JBI, disimpan dalam skema V002 berisi
  29 tabel.
- **Analisis.** Bibliometrik, analisis jaringan sosial (jaringan dan
  klaster), meta-analisis, dan statistik untuk corpus research.
- **Ekspor research.** Tabel XLSX dan bagan SVG dari workspace research.
- **Mutu.** 913 tes `#[test]` (299 workspace inti, 553 research, 61 Windows).
  CI menjalankan `cargo fmt --check`, clippy dengan `-D warnings`, pengujian,
  `cargo audit`, dan `cargo deny`. Fuzz untuk crate research berjalan
  terjadwal mingguan dan tidak memblokir PR.

### Batasan yang dinyatakan

- Kompanion API Crossref, Europe PMC, dan Semantic Scholar di lapisan inti
  belum dimulai; UniFFI async ditunda. Discovery di workspace research
  tetap memakai OpenAlex dan Crossref seperti disebut di atas.
- Runtime aplikasi Windows dan Android belum diverifikasi di perangkat
  fisik. Verifikasi yang dilakukan CI: build Windows x64 dan Android
  arm64-v8a, termasuk alignment ELF 16 KB.

## Arsitektur

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/arch-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/arch-light.svg">
    <img alt="Diagram arsitektur Biblionexa: antarmuka Windows dan Android terhubung lewat bridge UniFFI ke engine dan facade, basis data SQLite, mesin analisis, metadata eksternal OpenAlex dan Crossref, serta ekspor" src=".github/assets/arch-light.svg">
  </picture>
</p>

Antarmuka Windows dan Android berbicara dengan engine melalui bridge UniFFI
yang binding-nya di-generate dari definisi Rust. Engine inti (`bibsna-core`)
dan facade research (`res-core`) memakai lapisan penyimpanan yang sama:
SQLite melalui `bibsna-db` dan `res-db`. Metadata eksternal hanya dipanggil
saat pengguna memintanya. Kontrak antarmuka inti (UniFFI) saat ini
berada di versi 1.12.0 yang aditif.

## Pipeline riset

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/flow-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/flow-light.svg">
    <img alt="Diagram pipeline riset SLR Biblionexa: temukan sumber, impor dan dedup, screening, ekstraksi, sintesis, lalu laporan dan ekspor" src=".github/assets/flow-light.svg">
  </picture>
</p>

Enam tahap SLR berjalan berurutan: penemuan sumber, impor dan dedup,
screening, ekstraksi, sintesis (meta-analisis dan jaringan), lalu laporan.
Keputusan screening tercatat sebagai audit.

## Mulai cepat

```bash
git clone https://github.com/akunaiku2-ux/VOS-VIW-RS.git
cd VOS-VIW-RS
```

Jalankan pengujian workspace inti:

```bash
cd rust
cargo test --workspace
```

Jalankan pengujian workspace research:

```bash
cd ../research
cargo test --workspace
```

Build aplikasi Windows dan Android mengikuti workflow CI di
`.github/workflows/ci-windows.yml` dan `.github/workflows/ci-android-arm64.yml`.
Persyaratan build portabel Windows tertulis di
[windows/README-PORTABLE.txt](windows/README-PORTABLE.txt).

## Privasi dan jaringan

Build portabel Windows tidak memakai telemetri, iklan, atau akun. Akses
jaringan hanya untuk kueri OpenAlex yang dimulai pengguna sendiri. Unduhan
hanya dari rilis GitHub resmi, dan hash SHA-256 diverifikasi terlebih dahulu
sebelum biner dijalankan.

## Dokumentasi

- [CHANGELOG.md](CHANGELOG.md): catatan perubahan per rilis.
- [docs/design-system.md](docs/design-system.md): token desain, palet warna,
  dan aturan visual yang dipakai aplikasi dan aset README ini.
- [docs/contracts/research-v1.1-api-spec.md](docs/contracts/research-v1.1-api-spec.md):
  spesifikasi kontrak API research 1.1.0.
- [windows/README-PORTABLE.txt](windows/README-PORTABLE.txt): catatan build
  portabel Windows.
- [AGENTS.md](AGENTS.md): indeks instruksi kerja agen (CORE/RESEARCH/UI).
- [docs/contracts/core-api-spec.md](docs/contracts/core-api-spec.md):
  kontrak API inti 1.12.0.
- [docs/algorithms.md](docs/algorithms.md), [docs/formats.md](docs/formats.md),
  [docs/security.md](docs/security.md): algoritma, format, keamanan.
- [docs/core-audit.md](docs/core-audit.md): audit dan bukti engine inti.

<details>
<summary>Format impor dan batasnya</summary>

| Format | Cara baca | Catatan |
| --- | --- | --- |
| CSV, TSV | Native, delimiter di-sniff otomatis | Baris pertama adalah header bila dinyatakan |
| XLSX, XLSM, XLSB, XLSX template, ODS, XLS | Reader spreadsheet, deteksi dari magic bytes | Daftar sheet bisa dibaca tanpa mengimpor seluruh file |
| Stata `.dta` (format 118) | Native | Termasuk missing values dan value labels |
| SPSS `.sav`, `.por` | Ditolak | Pesan error terstruktur; tidak ada parser tebakan |

Batas impor: berkas sumber maks. 50 MiB, 200.000 baris, 500 kolom. Baris yang
melewati batas baris dilaporkan terpotong, bukan gagal diam-diam.

</details>

<details>
<summary>Pemeriksaan sebelum kontribusi</summary>

Perintah berikut sama dengan yang dijalankan CI:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo audit
cargo deny check
```

</details>

## Rilis

Rilis GitHub resmi saat ini adalah `core-ready-v1.0.0`. Tag lain menandai
milestone per bagian: `research-ready-v1.0.0`, `research-ready-v1.1.0`,
`research-contract-v1.1.0`, `ui-windows-ready-v1.0.0`, dan
`ui-android-ready-v1.0.0`. Daftar lengkap tersedia di halaman
[releases](https://github.com/akunaiku2-ux/VOS-VIW-RS/releases).

## Lisensi

Biblionexa dilisensikan di bawah Apache License 2.0.
Teks lengkap: [LICENSE](LICENSE). Atribusi:
[NOTICE-CORE.md](NOTICE-CORE.md), [NOTICE-UI.md](NOTICE-UI.md),
[NOTICE-RESEARCH.md](NOTICE-RESEARCH.md). Pengembangan inti dinyatakan
clean-room: tidak memakai kode AGPL/copyleft.
