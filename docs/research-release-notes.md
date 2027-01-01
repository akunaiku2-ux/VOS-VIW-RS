# AGENT-RESEARCH — Catatan rilis (kandidat merge PR #89)

## Kontrak v1.1.0 — Studio + Fitur Penguat (addendum `ADDENDUM-V1.1-STUDIO-AND-EXTRAS.md`)

- **Tag:** `research-contract-v1.1.0` pada `0487118` (pembekuan kontrak), diikuti
  `research-ready-v1.1.0` pada commit evaluasi penutup Bagian 22 di branch PR #89. `CONTRACT_VERSION` = `"1.1.0"` (bump dari `"0.2.0"`).
- **Dokumen kontrak:** `docs/contracts/research-v1.1-api-spec.md` (facade + enam crate
  baru + peta nama §10) dan `docs/contracts/research-v1.1-uniffi-contract.md`
  (subset mobile tetap ringan, **tanpa ekspor baru, tanpa `readstat`**).
- **Baru di `research/`:** `res-tabular` (T4-01/02), `res-studio` (T4-03..06),
  `res-qualviz` (T4-07..10), `res-quality` (X-01..07, X-09, X-11, X-12),
  `res-export-xlsx` (X-10), facade ekspor + `res-cli` (X-08); migrasi
  `V002__studio_and_extras.sql` (10 tabel baru, total 29); facade `ResearchEngine`:
  `import_dataset`, `render_chart_svg`, `export_xlsx_workbook`, `export_table1_html/tsv`.
- **Deviasi tercatat:** ADR-0208 (renderer studio sendiri, bukan `ggplot-rs`);
  Shapiro–Francia dengan p-value Monte-Carlo bersubin (bukan tabel Royston);
  feature `readstat` tidak aktif di build mana pun (`.dta`/`.sav` ditolak);
  sheet `Clusters`/`SNA_Metrics` pada facade ekspor Excel header-only.
- **Verifikasi:** CI 8/8 hijau pada head pembekuan `0487118` (run
  `52385599692`/`…99684`/`…99656`/`…99780`/`…99812` dan turunannya:
  fmt/clippy/test/deny/audit, lint-test-audit, performance, deny, Android arm64 +
  Kotlin, windows-res-core-check). Total `#[test]` workspace saat pembekuan: 507.
- **Bagian 23–28 (pasca-tag, branch PR #89 yang sama):** lima micro-test wajib v1.1
  (V1, V10, V15-NMI, V18, V22) lalu V2 impor ODS; seluruh 21 micro-test §36 yang
  tersisa ditutup dengan tes bernama (matriks **77 ✅/0 🟡** dan v1.1 **23 ✅/0 🟡**),
  termasuk perbaikan skewness varians-nol (`None`) dan guard overflow `pooled_from`;
  Bagian 25 menambah tes konten legenda `res-studio` dan gerbang CI sinkronisasi
  klaim jumlah tes; Bagian 26 menambahkan mutation-smoke terdeterministik boundary
  JSON FFI `res-ffi`; Bagian 27 menambahkan varian error timeout khusus
  (`ModelError::Timeout`, terpetakan ke `Internal` di boundary FFI terbeku) dan
  dokumentasi model single-writer screening; Bagian 28 audit kode total branch
  (9 perbaikan bug overflow/panic/validasi + 11 tes regresi, dua putaran audit).
  Total `#[test]` workspace kini **553**, CI hijau penuh (9/9
  termasuk live-contract OpenAlex).
- **Bagian 29 (utang deviasi §14):** reader Stata `.dta` format 118 native di
  `res-tabular` (missing `.`/`.a`–`.z`, strL/GSO, value-labels; `.sav` masih
  ditolak presisi, `.por` tidak didukung), facade `list_sheets`, Shapiro–Francia
  MC presisi tinggi (5rb–200rb sims), dan workflow fuzzing terjadwal mingguan
  (`ci-research-fuzz.yml`; target di luar workspace utama).
- **Batas yang diketahui:** verifikasi visual legenda peta tetap proses manusia;
  nama metode §10 addendum dipetakan jujur ke permukaan aktual pada §10 kontrak API
  (sebagian crate-level/CLI, bukan facade `ResearchEngine`).

## Kontrak v0.2.0 (FFI)
- `ProgressListener` (callback interface) dan `res_topic_model_with_progress`: progres ke UI.
- `FfiError` memiliki `InvalidInput` (`invalid_input`) dan `Cancelled` (`cancelled`). Dalam v0.1.0 keduanya dilaporkan sebagai `Internal`; konsumen yang mencocokkan varian harus menangani varian baru.
- `res_contract_version()` = `"0.2.0"`; self-check bertambah menjadi 12 item.
- Di luar cakupan rilis ini: skema parameter, tabel output, byte payload, dan penamaan hash dari rancangan v0.2.0 (`research-ui-extensions-contract.md`).

## Cakupan
- **Tier 1 (`res-discovery`, `res-db::watch`):** T1-01..T1-08 terimplementasi sebagai fungsi murni dan persistensi watch. Pengambilan data OpenAlex dilakukan caller.
- **Tier 2 (`res-slr`):** T2-01..T2-10 terimplementasi (lihat `docs/research-audit.md` §5).
- **Tier 3 (`res-corpus`, `res-meta`, `res-viz-adv`):** sebagian; status per modul di `docs/research-audit.md` §4.
- **Facade dan FFI (`res-core`, `res-ffi`):** facade (`ResearchEngine`) dengan topic model NMF/LDA, affiliation, disambiguasi, report, dan perencanaan OpenAlex; job registry dengan progres dan pembatalan; self-check (12 item); enam ekspor UniFFI berbasis JSON (ADR-0205 plus varian progres topic model).
- **M4 tambahan:** `res-corpus::affiliation` (normalisasi afiliasi); progres dan pembatalan untuk NMF, LDA, CA, PCA, MDS, MCA, dan leave-one-out.

## Verifikasi
- CI hijau pada head `979e312` (lihat `docs/research-audit.md` §6–§8). Head sebelumnya: `ci-rust`, `ci-ffi-check`, `CI — Research Extensions Workspace` (tes unit, clippy `-D warnings`, rustfmt, tes integrasi `res-core/tests/e2e_pipeline.rs`), `CI — Research FFI Check` (Android arm64 16 KB, binding Kotlin, Windows x64).

## Batas yang diketahui (tidak diklaim sebagai selesai)
1. **Pengambilan OpenAlex (T3-14, bagian T1):** `api.openalex.org` tidak ada di allowlist sandbox pengembangan. Parsing, perencanaan batch, logika retraksi, dan panggilan HTTP (transport TLS `fetch::TlsTransport`, ADR-0206) sudah terimplementasi dan diuji offline; panggilan live hanya terverifikasi di CI.
2. **Performa:** hanya budget uji (`perf_budget`, 30 detik, data sintetis, release) di CI; bukan benchmark resmi.
3. **Keamanan:** `cargo deny` hijau di CI untuk cakupan crate. Guard SSRF/redirect (RES-HC-11) berlaku pada pengambilan HTTP melalui `fetch::TlsTransport` (ADR-0206).
4. **Kontrak UI (Issue #7)** ditutup dengan bukti CI pada `472c7be`. **Konsumsi core atas `papers.json` (Issue #9):** core mengonfirmasi bagiannya lewat PR #77 (merged `8d230e9`; fixture exporter terverifikasi oleh tes sisi-core), dan sisi research terverifikasi terhadap fixture exporter aktual yang sama.
5. **Tag `research-ready-v1.0.0`** dibuat pada merge commit PR verifikasi ini setelah CI dan uji live TLS hijau. Gerbang §44.3 "kontrak integrasi disepakati" terpenuhi melalui Issue #7 (UI) dan #9 (core) sebagaimana butir 4.
6. **Progres di FFI:** `ProgressListener` tersedia untuk topic model (`res_topic_model_with_progress`, kontrak v0.2.0); facade penuh belum diekspos sebagai objek UniFFI. Koreksi evaluasi ulang 2026-12-27.
7. **Impor `papers.json` core:** tersedia lewat `ResearchEngine::import_core_papers` (sumber `core`) dan terverifikasi terhadap fixture exporter core aktual (`core_exporter_papers.json`, salinan verbatim fixture `bibsna-core` dari PR #77 core) selain fixture buatan tangan awal.
8. **T3-10** sesuai §9.2 sudah lengkap (bootstrap bukan bagian spesifikasi T3-10; koreksi atas catatan sebelumnya). ZIP export kini menerima token dan progres (`build_package_observed`).

## Guard keamanan tambahan (RES-HC-11)
- `res-corpus::netguard`: validasi URL keluar (https, allowlist OpenAlex/Crossref/Unpaywall), penolakan alamat non-publik IPv4/IPv6, DNS pin, dan batas redirect 3. `openalex_batch_url` kini memakai validasi ini.
- `res-corpus::xmlguard`: guard struktural untuk XML (16 MiB, UTF-8, tolak DOCTYPE/ENTITY, kedalaman 64). Belum dipakai karena belum ada importer XML.
- Uji panic langsung untuk `guard` di `res-ffi`.
- `res-corpus::fetch::TlsTransport`: pengambilan nyata di atas pipeline guard — koneksi hanya ke alamat publik ter-pin port 443, SNI + verifikasi sertifikat untuk host asli, validasi ulang tiap redirect, batas header 64 KiB dan body yang ditegakkan saat membaca, retry hanya 429/5xx. Batas: HTTP/1.1 saja, tanpa kompresi respons, tanpa retry kesalahan transport/DNS.

## Tag
- `research-contract-v0.1.0`: dibuat pada commit merge PR ini (kontrak `docs/contracts/research-*.md`, `CONTRACT_VERSION = 0.1.0`).
- `research-ready-v1.0.0`: dibuat pada merge commit PR verifikasi ini setelah seluruh CI dan uji live TLS hijau (gerbang M6 §44.3 terpenuhi; verifikasi visual legenda tetap pekerjaan lanjutan).
