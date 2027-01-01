<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/hero-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/hero-light.svg">
    <img alt="Biblionexa, peta jaringan sitasi di atas selembar folio bergaris, simpul berwarna menurut cluster sitasi inti, metode, terapan, dan rujukan jauh, di bawahnya wordmark BIBLIONEXA dan satu baris kalimat" src=".github/assets/hero-light.svg" width="520">
  </picture>
</p>

<p align="center">
  <a href="LICENSE"><img alt="Lisensi Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-blue?style=flat-square"></a>
  <a href=".github/workflows/ci-rust.yml"><img alt="Status CI rust" src="https://img.shields.io/github/actions/workflow/status/akunaiku2-ux/VOS-VIW-RS/ci-rust.yml?branch=main&style=flat-square"></a>
  <a href="https://github.com/akunaiku2-ux/VOS-VIW-RS/releases"><img alt="Rilis terbaru di GitHub" src="https://img.shields.io/github/v/release/akunaiku2-ux/VOS-VIW-RS?style=flat-square"></a>
  <img alt="Platform Windows x64 dan Android ARM64" src="https://img.shields.io/badge/platform-Windows%20x64%20%7C%20Android%20ARM64-lightgrey?style=flat-square">
</p>

<p align="center"><small><strong><a href="#fitur">Fitur</a> · <a href="#arsitektur">Arsitektur</a> · <a href="#pipeline-riset">Pipeline riset</a> · <a href="#mulai-cepat">Mulai cepat</a> · <a href="#batasan">Batasan</a> · <a href="#lisensi">Lisensi</a></strong></small></p>

# Biblionexa

Mesin bibliometrik dan analisis jaringan sosial untuk peneliti yang bekerja malam, di mesin sendiri.

Jam dua pagi. Daftar pustaka masih berantakan dan satu sitasi lagi nyaris hilang di antara tumpukan berkas.

Biblionexa tidak ikut menyelesaikan risetmu. Ia cuma menjaga satu hal supaya tidak hilang diam-diam, yaitu keputusan-keputusan kecil yang biasanya lenyap tanpa nama. Setiap tahap screening punya nama yang tercatat. Sumber yang datang dua kali disapa sekali. Dan karya-karya yang tidak pernah bertemu di rak ternyata bisa saling menyapa di satu peta.

Datamu tetap di komputermu. Selalu.

> [!IMPORTANT]
> Biblionexa adalah proyek independen dan tidak berafiliasi dengan VOSviewer, Gephi, CiteSpace, Bibliometrix, maupun UCINET, sehingga nama-nama itu hanya dipakai deskriptif demi kompatibilitas format. Kontrak API research 1.1.0 sudah dibekukan pada tag `research-contract-v1.1.0` tanpa ekspor UniFFI baru, dan uraiannya ada di [docs/contracts/research-v1.1-api-spec.md](docs/contracts/research-v1.1-api-spec.md).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/divider-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/divider-light.svg">
    <img alt="Garis rambut tipis dengan dua titik cahaya pastel yang bergerak pelan dan sebuah permata kecil di tengah" src=".github/assets/divider-light.svg" width="440">
  </picture>
</p>

## Fitur

Yang dijaga Biblionexa punya rumah kode sendiri, dan daftar di bawah ini hanya berisi apa yang sudah benar-benar berjalan di repo ini.

| Lapisan | Yang dikerjakan | Rumah kode |
| --- | --- | --- |
| Impor bibliografis | RIS, BibTeX/BibLaTeX, MEDLINE `.nbib`, PubMed XML, EndNote (Tagged dan XML), serta CSV multi-database dengan diagnostics terstruktur | `bibsna-ingest` |
| Penemuan & metadata | Kueri OpenAlex REST/OQL dengan pagination dan cancellation, discovery Crossref, normalisasi afiliasi | `bibsna-ingest`, `res-discovery`, `res-meta`, `res-corpus` |
| Deduplikasi | DOI eksak, judul dan tahun eksak, judul fuzzy, dengan audit log per pasangan | `bibsna-core`, `res-quality` |
| Teks & statistik | Tokenisasi EN/ID, stopwords, n-gram, thesaurus, relevansi KL, indeks h/g/m, Bradford, Lotka, Callon thematic map, burst Kleinberg | `bibsna-nlp`, `bibsna-stats` |
| Jaringan & komunitas | Co-authorship, co-occurrence, citation, coupling, co-citation dengan fractional counting; betweenness, PageRank, k-core, transitivity, diameter; Louvain dan Leiden | `bibsna-netgen`, `bibsna-algo` |
| Layout & render | VOS, ForceAtlas2, heatmap KDE, penempatan label quadtree, peta SVG/PDF/PNG sampai 600 DPI | `bibsna-algo`, `bibsna-render`, `res-svg` |
| Ekspor netral | GEXF, GraphML, GML, Pajek, CSV, JSON VOSviewer, penulis peta `.map` | `bibsna-render` |
| SLR | Screening dengan keputusan tercatat, active learning, kappa, PRISMA 2020, ekstraksi kualitas CASP dan JBI, skema V002 berisi 29 tabel | `res-slr`, `res-quality`, `res-db` |
| Analisis & ekspor riset | Bibliometrik, SNA, meta-analisis, statistik corpus, tabel XLSX sembilan sheet, bagan SVG dari Chart Studio | `res-core`, `res-meta`, `res-export-xlsx`, `res-studio` |
| Mutu | 913 tes `#[test]` (299 workspace inti, 553 research, 61 Windows), `cargo fmt --check`, clippy `-D warnings`, `cargo audit`, `cargo deny`, fuzz terjadwal mingguan | ketiga workspace |

## Arsitektur

Dua wajah, satu ingatan.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/arch-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/arch-light.svg">
    <img alt="Diagram arsitektur Biblionexa, antarmuka Windows dan aplikasi Android turun ke satu bridge UniFFI yang membagi kerja ke engine inti dan facade riset, keduanya berbagi lapisan penyimpanan SQLite dan jalur ekspor" src=".github/assets/arch-light.svg" width="440">
  </picture>
</p>

Antarmuka Windows (`egui`) dan aplikasi Android (Kotlin) bertemu di satu bridge UniFFI, dan binding-nya dibangkitkan dari definisi Rust, bukan ditulis tangan. Di bawah bridge itu ada dua kepala, `bibsna-core` dan `res-core`, yang menunduk ke lapisan penyimpanan yang sama, SQLite lewat `bibsna-db` dan `res-db`. Kontrak antarmuka inti berada di versi 1.12.0 dan sifatnya aditif terhadap baseline `core-ready-v1.0.0`.

## Pipeline riset

Enam tahap yang berjalan berurutan, dan tidak satu pun keputusan boleh jatuh ke lantai.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/flow-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/flow-light.svg">
    <img alt="Diagram pipeline riset SLR Biblionexa, temukan, impor dan dedup, screening, ekstraksi, sintesis, lalu laporan" src=".github/assets/flow-light.svg" width="440">
  </picture>
</p>

Screening adalah tahap yang paling sering bikin peneliti gelisah, sebab keputusannya diambil cepat, beratus kali, dan hampir selalu di ujung hari. Di sini tiap keputusan masuk sebagai audit dan bisa ditarik kembali ketika penguji bertanya.

## Format

Berkas masuk dari Scopus sampai OpenAlex JSON, berkas keluar dari XLSX sampai Pajek `.net`. Kolom yang tidak dikenal diusulkan lewat `ColumnMappingSuggestion`, bukan dibuang diam-diam, dan delimiter yang ambigu dilaporkan pada `ImportReport`.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/formats-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/formats-light.svg">
    <img alt="Diagram tiga pita format berkas Biblionexa, impor bibliografis dengan CSV dan TSV, RIS, BibTeX, MEDLINE, lalu impor jaringan dengan edge list, GML, Pajek, GEXF, dan bagian ekspor ke XLSX, CSV audit, SVG, PDF, PNG, serta berkas graf" src=".github/assets/formats-light.svg" width="440">
  </picture>
</p>

## Tata letak

Enam cara menaruh titik di kertas, dan satu `seed` yang membuat hasilnya bisa diulang pada mesin yang sama.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/layout-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/layout-light.svg">
    <img alt="Enam jendela tata letak jaringan Biblionexa, VOS Mapping, ForceAtlas2, Fruchterman-Reingold, circular ego, Louvain, dan k-core, masing-masing membawa gambar kecilnya sendiri" src=".github/assets/layout-light.svg" width="440">
  </picture>
</p>

## Spesifikasi

Angkanya diambil dari berkas di repo ini, bukan dari ingatan.

| Aspek | Nilai terverifikasi |
| --- | --- |
| Workspace | `rust/` (11 crate inti), `research/` (17 crate), `windows/`, `app-android/` |
| Toolchain Rust | 1.100.1, dipatok di `rust-toolchain.toml` tiap workspace |
| Kontrak API | inti 1.12.0 (aditif), research 1.1.0 (dibekukan) |
| Batas FFI | `bibsna-ffi` untuk inti, `res-ffi` di UniFFI 0.32.2 |
| Target Windows | x64, Windows 10/11, C runtime di-link statis |
| Target Android | `io.biblionexa.android`, minSdk 26, targetSdk 35, compileSdk 37.1, ABI `arm64-v8a` |
| Penyimpanan | SQLite lewat `rusqlite` bundled (SQLite >= 3.54.1), FTS5, migrasi, pemeriksaan integritas |
| Skema riset | migrasi V001 dan V002, total 29 tabel |
| Jaringan | allowlist tetap `https://api.openalex.org`, tanpa fetch URL dari isi file impor |
| Telemetri | tidak ada, tanpa iklan, tanpa akun |
| Lisensi | Apache-2.0, pengembangan clean-room, tanpa kode AGPL atau copyleft |

## Mulai cepat

Kalau ingin menjalankannya sendiri malam ini juga, mulai dari salinan berikut.

```bash
git clone https://github.com/akunaiku2-ux/VOS-VIW-RS.git
cd VOS-VIW-RS
```

Pengujian workspace inti.

```bash
cd rust
cargo test --workspace
```

Pengujian workspace research.

```bash
cd ../research
cargo test --workspace
```

Build aplikasi Windows dan Android mengikuti workflow CI di [`.github/workflows/ci-windows.yml`](.github/workflows/ci-windows.yml) dan [`.github/workflows/ci-android-arm64.yml`](.github/workflows/ci-android-arm64.yml). Persyaratan build portabel Windows tertulis di [windows/README-PORTABLE.txt](windows/README-PORTABLE.txt).

## Privasi

Bagian ini pendek karena memang tidak banyak yang terjadi.

- Build portabel Windows menaruh proyek dan pengaturan di folder `data` di samping biner selama `portable.mode` ada, tanpa menyentuh registry atau `%APPDATA%`.
- Akses jaringan hanya untuk kueri OpenAlex yang kamu mulai sendiri.
- Unduhan hanya dari halaman rilis GitHub resmi, dan hash SHA-256 sebaiknya diperiksa sebelum biner dijalankan.

Empat batas dipegang serentak, berkas yang masuk, jaringan yang keluar, penyimpanan lokal, dan jembatan FFI. Jalur keluar tetap satu, `https://api.openalex.org`, dan tidak ada fetch dari isi berkas impor.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/trust-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/trust-light.svg">
    <img alt="Diagram empat batas kepercayaan Biblionexa mengelilingi satu kartu proses inti, berkas masuk yang tidak tepercaya, jaringan ke satu host allowlist, penyimpanan SQLite lokal, dan jembatan FFI Android, dengan tiga pil mitigasi di bawahnya" src=".github/assets/trust-light.svg" width="440">
  </picture>
</p>

## Batasan

Ada yang belum bisa, dan itu lebih baik dibaca sekarang daripada ditemukan sendiri tengah malam.

- Kompanion API Crossref, Europe PMC, dan Semantic Scholar di lapisan inti belum dimulai, dan UniFFI async masih ditunda. Discovery di workspace research tetap memakai OpenAlex dan Crossref.
- Runtime aplikasi Windows dan Android belum diverifikasi di perangkat fisik. Yang CI verifikasi adalah build Windows x64 dan Android arm64-v8a, termasuk alignment ELF 16 KB.
- Berkas SPSS `.sav` dan `.por` ditolak dengan pesan error terstruktur, bukan ditebak oleh parser.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/divider-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/divider-light.svg">
    <img alt="Garis rambut tipis dengan dua titik cahaya pastel yang bergerak pelan dan sebuah permata kecil di tengah" src=".github/assets/divider-light.svg" width="440">
  </picture>
</p>

## Dokumentasi

Sisanya tinggal dibaca pelan-pelan.

- [CHANGELOG.md](CHANGELOG.md) memuat catatan perubahan per rilis.
- [docs/design-system.md](docs/design-system.md) memuat token desain dan palet yang dipakai aplikasi sekaligus aset README ini.
- [docs/contracts/core-api-spec.md](docs/contracts/core-api-spec.md) dan [docs/contracts/research-v1.1-api-spec.md](docs/contracts/research-v1.1-api-spec.md) memuat kontrak inti dan riset.
- [docs/algorithms.md](docs/algorithms.md), [docs/formats.md](docs/formats.md), dan [docs/security.md](docs/security.md) memuat algoritma, format, serta model ancaman.
- [docs/core-audit.md](docs/core-audit.md) memuat audit dan bukti engine inti.
- [AGENTS.md](AGENTS.md) memuat indeks instruksi kerja agen, dan [docs/adr/](docs/adr/) memuat seluruh keputusan arsitektur.

<details>
<summary>Peta crate per workspace</summary>
| Workspace | Crate |
| --- | --- |
| `rust/` inti | `bibsna-algo`, `bibsna-core`, `bibsna-db`, `bibsna-ffi`, `bibsna-ingest`, `bibsna-model`, `bibsna-netgen`, `bibsna-nlp`, `bibsna-render`, `bibsna-stats`, `bibsna-uniffi-bindgen` |
| `research/` | `res-cli`, `res-core`, `res-corpus`, `res-db`, `res-discovery`, `res-export-xlsx`, `res-ffi`, `res-meta`, `res-model`, `res-quality`, `res-qualviz`, `res-slr`, `res-studio`, `res-svg`, `res-tabular`, `res-uniffi-bindgen`, `res-viz-adv` |
| `windows/` | satu biner egui portabel, tanpa JVM dan tanpa WebView |
| `app-android/` | satu modul Compose di atas `libres_ffi.so` |

</details>

<details>
<summary>Format impor tabular dan batasnya</summary>

| Format | Cara baca | Catatan |
| --- | --- | --- |
| CSV, TSV | Native, delimiter di-sniff dari skor baris header | delimiter yang dipakai dilaporkan di `ImportReport`, kolom tak dikenal tidak dibuang |
| XLSX, XLSM, XLSB, XLTX, XLS, ODS | Reader spreadsheet, deteksi dari magic bytes | daftar sheet bisa dibaca tanpa mengimpor seluruh berkas |
| Stata `.dta` format 118 | Native | termasuk missing values dan value labels |
| SPSS `.sav`, `.por` | Ditolak | pesan error terstruktur, tanpa parser tebakan |

Batas impor berkas tabular adalah 50 MiB, 200.000 baris, dan 500 kolom. Baris yang melewati batas dilaporkan terpotong, bukan gagal diam-diam.

</details>

<details>
<summary>Pemeriksaan sebelum kontribusi</summary>

Perintah berikut sama persis dengan yang dijalankan CI repo ini.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo audit
cargo deny check
```

README dan aset SVG di `.github/assets/` ikut diperbarui pada PR yang sama bila perubahannya terlihat dari luar, atau dicatat `README: N/A (<alasan>)` di ringkasan PR. Aturannya tinggal di [`.agents/skills/repo-readme/SKILL.md`](.agents/skills/repo-readme/SKILL.md).

</details>

<details>
<summary>Atribusi pihak ketiga dan catatan legal</summary>

- `LICENSE` adalah Apache License 2.0 dan berlaku untuk seluruh workspace.
- `NOTICE-CORE.md`, `NOTICE-UI.md`, dan `NOTICE-RESEARCH.md` memuat pemberitahuan pihak ketiga dan wajib disertakan pada redistribusi.
- Pengembangan inti dan riset dinyatakan clean-room. Metodologi (PRISMA 2020, RoB 2, DerSimonian-Laird, REML, Egger, Begg & Mazumdar, RPYS, Dual-Map Overlay, Historiograph, VOS, ForceAtlas2, Louvain, Leiden) diimplementasikan dari deskripsi matematis publik, bukan dari salinan perangkat lunak pihak ketiga.
- Peta dunia `research/assets/world_110m_cc0.json` berasal dari Natural Earth 110m countries (Natural Earth 4.1.0, Public Domain / CC0-1.0) lewat paket `world-atlas@2.0.2` (pembungkus ISC), dengan teks lisensi disalin di `research/assets/world_110m_cc0.LICENSE.txt`. Kode negara diisi dari `i18n-iso-countries@7.14.0` (MIT).
- UniFFI berlisensi MPL-2.0, dan `rusqlite` memaketkan SQLite yang berstatus public domain. Daftar lengkap hasil audit ada pada `Cargo.lock` serta laporan `cargo-deny` dan `cargo-audit` di CI.
- VOSviewer, Gephi, CiteSpace, Bibliometrix, dan UCINET adalah merek atau produk pihak ketiga dan hanya disebut deskriptif.

</details>

## Rilis

Rilis GitHub resmi saat ini adalah `core-ready-v1.0.0`. Tag lain menandai milestone per bagian, yaitu `research-ready-v1.0.0`, `research-ready-v1.1.0`, `research-contract-v1.1.0`, `ui-windows-ready-v1.0.0`, dan `ui-android-ready-v1.0.0`. Daftar lengkapnya ada di halaman [releases](https://github.com/akunaiku2-ux/VOS-VIW-RS/releases).

## Lisensi

Biblionexa dilisensikan di bawah Apache License 2.0. Teks lengkap ada di [LICENSE](LICENSE), dan atribusi pihak ketiga di [NOTICE-CORE.md](NOTICE-CORE.md), [NOTICE-UI.md](NOTICE-UI.md), serta [NOTICE-RESEARCH.md](NOTICE-RESEARCH.md). Pengembangan inti dan riset dinyatakan clean-room, tanpa kode AGPL atau copyleft.

---

Sitasi-sitasi itu akhirnya bisa saling menyapa. Selamat begadang, dan semoga yang sudah kamu centang masih ada besok pagi.
