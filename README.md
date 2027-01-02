<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/hero-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/hero-light.svg">
    <img alt="Biblionexa, peta jaringan sitasi di atas folio bergaris, simpul berwarna menurut cluster sitasi inti, metode, terapan, dan rujukan jauh, di bawahnya wordmark BIBLIONEXA, tagline, dan baris platform" src=".github/assets/hero-light.svg" width="520">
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

Woi bujang, cak lah ko tengok ini dulu. Ref dari Scopus, WoS, sama OpenAlex kolomnya beda-beda terus, satu artikel bisa masuk tiga kali, gada yang reti.

Keputusan screening yang ko ambil pagi, sore dah ilang bareng riwayat browser. Malah bagian itu yang bikin palak, bukan hitung-hitungannya.

Biblionexa ni jalan di mesin ko sendiri, server orang tak sentuh. Desain riset tetap urusan ko, Biblionexa tak ikut campur. Yang diurus bagian yang bikin hasil tak bisa dipercaya lagi, keputusan screening dicatat satu-satu, sumber kembar ketahuan sebelum masuk grafik, karya yang tak pernah saling kutip tetap bisa naik ke satu peta. Semua jalur dah kena tes di CI, jadi besok hasilnya bisa dibuka balik, bukan cuma keliatan benar hari ini.

Ungah-mengunggah? Gada. Datanya ya di situ-situ, tak numpang di server orang.

> [!IMPORTANT]
> Biblionexa proyek independen, gada sangkut paut dengan VOSviewer, Gephi, CiteSpace, Bibliometrix, maupun UCINET. Nama-nama itu disebut buat kompatibilitas format aja. Kontrak API research 1.1.0 dah dikunci di tag `research-contract-v1.1.0`, tanpa ekspor UniFFI baru. Uraiannya di [docs/contracts/research-v1.1-api-spec.md](docs/contracts/research-v1.1-api-spec.md).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/divider-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/divider-light.svg">
    <img alt="Garis rambut tipis dengan dua titik cahaya pastel yang bergerak pelan dan sebuah permata kecil di tengah" src=".github/assets/divider-light.svg" width="440">
  </picture>
</p>

## Fitur

Isi tabel ni cuma yang kodenya dah ada di repo, bukan daftar rencana. Yang belom ada ya tak ditulis, kalok ko cari-cari gada nanti. Crate di kolom terakhir? Di situ kerja ko jalan.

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
| Mutu | 920 tes `#[test]` (306 workspace inti, 553 research, 61 Windows), `cargo fmt --check`, clippy `-D warnings`, `cargo audit`, `cargo deny`, fuzz terjadwal mingguan | ketiga workspace |

## Arsitektur

Pangkalan datanya satu, ko pakai dari Windows maupun Android, bukan dua salinan.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/arch-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/arch-light.svg">
    <img alt="Diagram arsitektur Biblionexa, antarmuka Windows dan aplikasi Android turun ke satu bridge UniFFI yang membagi kerja ke engine inti dan facade riset, keduanya berbagi lapisan penyimpanan SQLite dan jalur ekspor" src=".github/assets/arch-light.svg" width="440">
  </picture>
</p>

Windows pakai `egui`, Android pakai Kotlin, dua-duanya turun ke satu bridge UniFFI. Binding-nya keluar dari definisi Rust, gada yang ngetik tangan, soalnya sinkron manual dua bahasa begini paling gampang bikin kaco. Di bawah bridge ada dua engine, `bibsna-core` sama `res-core`, sama-sama nulis ke satu lapisan penyimpanan, SQLite lewat `bibsna-db` dan `res-db`. Kontrak antarmuka inti ada di versi 1.12.0, sifatnya aditif terhadap baseline `core-ready-v1.0.0`.

## Pipeline riset

Enam tahap, jalannya urut. Hasil tiap tahap masuk ke pangkalan, tak numpang di memori, jadi kalok laptop ko mati tengah jalan, hasil tak ilang.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/flow-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/flow-light.svg">
    <img alt="Diagram pipeline riset SLR Biblionexa, temukan, impor dan dedup, screening, ekstraksi, sintesis, lalu laporan" src=".github/assets/flow-light.svg" width="440">
  </picture>
</p>

Screening tu yang paling bikin pening. Keputusannya diambil cepet, bisa beratus kali, biasanya pas hari dah mau habis. Di mari setiap keputusan masuk ke audit, jadi kalok penguji bertanya bisa ditarik balik. Tak perlu ko ngarang alasan di depan sidang.

## Format

Berkas masuk dari Scopus sampai OpenAlex JSON, keluarnya dari XLSX sampai Pajek `.net`. Kolom yang tak dikenal tak langsung dibuang, diusulkan dulu lewat `ColumnMappingSuggestion`. Delimiter ambigu pun dilaporkan ke `ImportReport`, soalnya kolom hilang tanpa laporan tu yang paling bikin gerah waktu sidang.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/formats-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/formats-light.svg">
    <img alt="Diagram tiga pita format berkas Biblionexa, impor bibliografis dengan CSV dan TSV, RIS, BibTeX, MEDLINE, lalu impor jaringan dengan edge list, GML, Pajek, GEXF, dan bagian ekspor ke XLSX, CSV audit, SVG, PDF, PNG, serta berkas graf" src=".github/assets/formats-light.svg" width="440">
  </picture>
</p>

## Tata letak

Enam cara naruh titik, plus satu `seed`. Kalok `seed`-nya sama, hasilnya sama di mesin mana pun, ko pindah laptop tak jadi ribet. Kelihatannya sepele, makannya bagian ni paling sering kelewat, terus angka ko tak cocok lagi di mesin orang.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/layout-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/layout-light.svg">
    <img alt="Enam jendela tata letak jaringan Biblionexa, VOS Mapping, ForceAtlas2, Fruchterman-Reingold, circular ego, Louvain, dan k-core, masing-masing membawa gambar kecilnya sendiri" src=".github/assets/layout-light.svg" width="440">
  </picture>
</p>

## Spesifikasi

Angka di tabel ni dibaca ulang dari berkas di repo, bukan dari ingatan, jadi gada karangan.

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

Mau dicoba malam ni? Sikat, bang. Tinggal ko salin perintahnya di bawah, gada ritual konfigurasi, repo ni dah siap jalan.

```bash
git clone https://github.com/akunaiku2-ux/VOS-VIW-RS.git
cd VOS-VIW-RS
```

Tes workspace inti dulu, kalok dah hijau baru lanjut.

```bash
cd rust
cargo test --workspace
```

Lanjut tes workspace research, di mari jalur risetnya ko jalanin.

```bash
cd ../research
cargo test --workspace
```

Build Windows sama Android ikut workflow CI di [`.github/workflows/ci-windows.yml`](.github/workflows/ci-windows.yml) dan [`.github/workflows/ci-android-arm64.yml`](.github/workflows/ci-android-arm64.yml), gada perlu ko bongkar sendiri. Syarat build portabel Windows ada di [windows/README-PORTABLE.txt](windows/README-PORTABLE.txt).

## Privasi

Bagian ni pendek memang, gada banyak yang perlu dilaporkan.

- Build portabel Windows naruh proyek dan pengaturan di folder `data` di samping biner, selama `portable.mode` ada. Registry sama `%APPDATA%` tak ko sentuh.
- Jaringan keluar cuma buat kueri OpenAlex yang ko jalankan sendiri.
- Unduh dari halaman rilis GitHub resmi aja, hash SHA-256 dicek dulu sebelum biner ko jalanin. Yang minta data dikirim ke tempat lain, itu bukan dari sini.

Empat batas dijaga barengan, berkas masuk, jaringan keluar, penyimpanan lokal, jembatan FFI. Jalur keluar cuma satu, `https://api.openalex.org`, tak ado yang kedua. Fetch dari isi berkas impor? Tak pernah.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/trust-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/trust-light.svg">
    <img alt="Diagram empat batas kepercayaan Biblionexa mengelilingi satu kartu proses inti, berkas masuk yang tidak tepercaya, jaringan ke satu host allowlist, penyimpanan SQLite lokal, dan jembatan FFI Android, dengan tiga pil mitigasi di bawahnya" src=".github/assets/trust-light.svg" width="440">
  </picture>
</p>

## Batasan

Tak semua hal dah bisa. Baca aja daftar ni sekarang, kalok baru ketahuan di tengah proyek capang kali.

- Kompanion API Crossref, Europe PMC, sama Semantic Scholar di lapisan inti belom dimulai, UniFFI async pun ditunda.
- Discovery tetap jalan di workspace research, pakai OpenAlex sama Crossref.
- Runtime Windows sama Android belom dipegang perangkat fisik, jan anggap dah beres dulu. Yang CI cek cuma build Windows x64 sama Android arm64-v8a, termasuk alignment ELF 16 KB.
- SPSS `.sav` sama `.por` ditolak, pesannya terstruktur. Parsernya tak ditebak-tebak.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/divider-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/divider-light.svg">
    <img alt="Garis rambut tipis dengan dua titik cahaya pastel yang bergerak pelan dan sebuah permata kecil di tengah" src=".github/assets/divider-light.svg" width="440">
  </picture>
</p>

## Dokumentasi

Sisanya tak ditaruh di halaman ni, biar bacaan tak kepanjangan.

- [CHANGELOG.md](CHANGELOG.md) isinya catatan perubahan tiap rilis.
- [docs/design-system.md](docs/design-system.md) isinya token desain dan palet yang dipakai aplikasi, sekaligus palet aset README ini.
- [docs/contracts/core-api-spec.md](docs/contracts/core-api-spec.md) dan [docs/contracts/research-v1.1-api-spec.md](docs/contracts/research-v1.1-api-spec.md) isinya kontrak inti dan kontrak riset.
- [docs/algorithms.md](docs/algorithms.md), [docs/formats.md](docs/formats.md), sama [docs/security.md](docs/security.md) isinya algoritma, format, dan model ancaman.
- [docs/core-audit.md](docs/core-audit.md) isinya audit dan bukti engine inti.
- [AGENTS.md](AGENTS.md) isinya indeks instruksi kerja agen. [docs/adr/](docs/adr/) menyimpan semua keputusan arsitektur.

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

Batas impor berkas tabular 50 MiB, 200.000 baris, sama 500 kolom. Baris yang lewat batas dilaporkan terpotong, tak ado hilang diam-diam.

</details>

<details>
<summary>Periksa dulu sebelum kontribusi</summary>

Perintah di bawah sama persis dengan yang CI repo jalankan, ko pakai ini dulu sebelum push.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo audit
cargo deny check
```

README sama aset SVG di `.github/assets/` ikut diperbarui di PR yang sama kalok perubahannya kelihatan dari luar, atau dicatat `README: N/A (<alasan>)` di ringkasan PR. Aturannya di [`.agents/skills/repo-readme/SKILL.md`](.agents/skills/repo-readme/SKILL.md).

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

Rilis GitHub resmi sekarang `core-ready-v1.0.0`. Tag lain menandai milestone per bagian, ada `research-ready-v1.0.0`, `research-ready-v1.1.0`, `research-contract-v1.1.0`, `ui-windows-ready-v1.0.0`, sama `ui-android-ready-v1.0.0`. Daftar lengkapnya ada di halaman [releases](https://github.com/akunaiku2-ux/VOS-VIW-RS/releases) kalok ko mau tengok satu-satu.

## Lisensi

Biblionexa dilisensikan di bawah Apache License 2.0. Teks lengkapnya ada di [LICENSE](LICENSE). Atribusi pihak ketiga di [NOTICE-CORE.md](NOTICE-CORE.md), [NOTICE-UI.md](NOTICE-UI.md), sama [NOTICE-RESEARCH.md](NOTICE-RESEARCH.md). Pengembangan inti dan riset dinyatakan clean-room, tanpa kode AGPL atau copyleft.

---

Hasil di mesin ko tak cocok dengan angka di tabel ni? Buka issue, sertakan berkasnya sama versinya. Yang tak bisa diulang tu paling butuh laporan, jadi jan dipendam sendiri, bang.
