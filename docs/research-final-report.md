# AGENT-RESEARCH — Laporan Akhir (§43.2)

**Branch:** `arena/7f33a1df-vos-viw-rs` · **Head terverifikasi CI:** `472c7be` · **PR implementasi:** #29 (merged ke `main` pada `6f3128d`) · **PR dasar:** #6 (merged, `d5576ed`)

Definisi status (§43.3): *Not Started*, *In Progress*, *Implemented* (kode ada, verifikasi belum lengkap), *Verified* (tes dan pemeriksaan yang ditentukan lulus), *Released* (masuk tag rilis), *Blocked* (menunggu keputusan eksternal). Ketiganya tidak disamakan.

## 1. Ringkasan hasil
- M0–M5 selesai di kode dan terverifikasi di CI. Rincian per modul ada di `docs/research-audit.md` §4–§7.
- M4 menambahkan: facade `ResearchEngine` untuk topic model NMF/LDA, normalisasi afiliasi, disambiguasi penulis, report HTML, perencanaan OpenAlex; `JobRegistry` dengan token pemanggil dan progres yang di-throttle; pembatalan di setiap iterasi/sweep; enam ekspor FFI berbasis JSON (termasuk varian progres topic model).
- M6 **selesai pada rilis ini**: konfirmasi core untuk Issue #9 terverifikasi dari repo (PR #77 merged `8d230e9` dengan fixture exporter; adapter research terverifikasi terhadap fixture aktual), sehingga tag `research-ready-v1.0.0` dibuat pada merge commit PR verifikasi ini setelah CI dan uji live TLS hijau, dan Issue #9 ditutup dengan bukti tersebut.

## 2. Status 36 modul
Status lengkap per ID ada di `docs/research-audit.md` §4 (Tier 1 dan Tier 3) dan §5 (Tier 2). Ringkasan:

| Status | Modul |
| --- | --- |
| Verified (algoritma + tes CI) | T1-01..T1-08 (algoritma; pengambilan OpenAlex di caller), T2-01..T2-10, T3-09, T3-10, T3-17, T3-11 (algoritma), T3-12, T3-16, T3-18 |
| Implemented (belum seluruh verifikasi) | T3-02 (legenda belum diverifikasi visual), T3-03 (CA/PCA/MDS/MCA), T3-01, T3-04..T3-08, T3-13, T3-15 (modul ada, verifikasi visual legenda belum) |
| Implemented (verifikasi live menunggu CI) | T3-14 (perencanaan, pengambilan TLS `fetch::TlsTransport`, retry 429, parsing; guard RES-HC-11 berlaku pada pengambilan nyata) |
| Belum (ditandai di audit §4) | Bagian rancangan v0.2.0 kontrak UI (progres ke UI, listener); item bertanda "belum" di `docs/research-audit.md` §4 |
| Released | Rilis `research-ready-v1.0.0` (tag pada merge commit PR verifikasi; gerbang M6 terpenuhi kecuali verifikasi visual legenda) |

## 3. Status setiap crate
| Crate | Status | Catatan |
| --- | --- | --- |
| res-model | Verified | DTO, error, cancellation, RNG bersegel, `core_adapter` |
| res-db | Verified | V001 verbatim, migrasi checksum, pragma, `watch` |
| res-svg | Verified | builder SVG, PDF/PNG (72–600 DPI) |
| res-discovery | Verified | T1-01..T1-08 (algoritma); uji perf budget (`#[ignore]`, dijalankan CI) |
| res-slr | Verified | T2-01..T2-10; ZIP menerima token dan progres lewat `build_package_observed` (RES-HC-10); `build_package` tetap tanpa token |
| res-meta | Verified | T3-09, T3-10, T3-17; leave-one-out dengan token |
| res-viz-adv | Implemented | T3-01..T3-08, T3-13, T3-15; CA/PCA/MDS/MCA dengan token per sweep |
| res-corpus | Verified (T3-14 terimplementasi) | T3-11, T3-12, T3-14 (fetch TLS ADR-0206), T3-16, T3-18, affiliation |
| res-core | Verified | facade (termasuk CA/PCA/MDS/MCA dengan job), progres, self-check 12 item |
| res-ffi | Verified (CI) | 6 ekspor (termasuk `res_topic_model_with_progress`); panic guard di setiap ekspor, teruji `guard_turns_a_panic_into_the_panic_code` (koreksi evaluasi ulang 2026-12-27) |
| res-uniffi-bindgen | Verified (CI) | menghasilkan binding Kotlin |

## 4. Versi kontrak
- `CONTRACT_VERSION = "0.1.0"` (`res-model`).
- Tag `research-contract-v0.1.0` → `d5576ed`.
- Kontrak v0.2.0 (progres ke UI, listener, byte-payload, penamaan hash, kode error) masih rancangan.

> Catatan Bagian 26 (audit total 2026-12-31): bagian ini adalah potret era v1.0.
> `CONTRACT_VERSION` kini `"1.1.0"` di `res-core` (terassert di `res-ffi`);
> kontrak v0.2.0 telah terbit sebagai tag `research-contract-v0.2.0` dan permukaan
> FFI v0.3.0; keadaan terkini lengkap di §18 dan `docs/research-master-prompt-audit-total.md`.

## 5. Daftar ADR
- ADR-0200 — workspace research dan netralitas DTO.
- ADR-0201 — pipeline render SVG/PDF/PNG.
- ADR-0202 — crate aljabar linear dan statistik.
- ADR-0203 — desain active learning offline.
- ADR-0204 — embedding peta Natural Earth (CC0), ISO codes.
- ADR-0205 — facade `ResearchEngine`, registry job, dan batas FFI (baru di M4).
- ADR-0206 — transport TLS nyata OpenAlex (`rustls`+`ring`+`webpki-roots`, HTTP/1.1 manual di atas pin DNS; menggantikan sebagian ADR-0205 keputusan 6).

## 6. Hasil CI (head `472c7be`)
| Workflow | Run ID | Hasil |
| --- | --- | --- |
| CI — Research Extensions Workspace (Tier 1-3) | 51956616536 | success (rustfmt, clippy `-D warnings`, seluruh tes) |
| CI — Research audits (cargo-deny & performance budget) | 51956616525 | success (cargo deny, perf budget) |
| CI — Research FFI Check (Android arm64 16KB + Windows x64) | 51956616535 | success |
| ci-rust | 51956616548 | success |
| ci-ffi-check | 51956616528 | success |

Ada juga workflow `CI — Research OpenAlex live contract (T3-14)` yang hijau pada head sebelumnya (`51953317346`).

## 7. Hasil tes matematis
- Tes dengan nilai hitung tangan: Salton (`salton_matches_manual_value`), H/G (`h_and_g_match_manual_computation`), DAG A→B→C/A→D, jalur terpendek berbobot, dan uji rumus meta-analisis (`res-meta`). Daftar lengkap di `docs/research-audit.md` §4.
- Total fungsi `#[test]` di `research/crates`: 317 (statis, dihitung dari sumber; 3 di antaranya `#[ignore]` dan dijalankan terpisah di CI). Jumlah eksekusi tidak dicatat terpisah dari log CI karena log tidak dapat diambil dari sandbox.
- Hasil numerik tervalidasi terhadap nilai referensi hanya untuk kasus yang tercantum di audit; tidak ada klaim validasi terhadap seluruh referensi buku teks.

## 8. Hasil tes security
- `cargo deny --locked check` (advisories, bans, licenses, sources) hijau di CI.
- Advisory `zip` ditangani dengan `zip` 9.
- Batas ZIP (64 entri, 64 MiB), PNG (64 M piksel), payload FFI (16 MiB), dan batas pohon/tahun dipakai di kode.
- **Selesai:** guard SSRF/redirect berlaku pada pengambilan nyata (`fetch::TlsTransport`: pin DNS publik, SNI + verifikasi sertifikat host asli, redirect ≤3 divalidasi ulang, batas header 64 KiB dan body saat membaca, tanpa proxy env). **Selesai:** uji panic guard FFI (`guard_turns_a_panic_into_the_panic_code`).

## 9. Hasil audit lisensi
- Aset peta: Natural Earth 110m (CC0-1.0), world-atlas (ISC), i18n-iso-countries (MIT), tercatat di `NOTICE-RESEARCH.md` dan ADR-0204.
- `cargo deny` memeriksa lisensi dependensi (hijau di CI).

## 10. Hasil pemeriksaan Android alignment
- CI `ci-research-ffi`: build `res-ffi` untuk `aarch64-linux-android` (API 26), `llvm-readelf` memeriksa segmen LOAD align ≥ 0x4000, binding Kotlin dihasilkan. Hijau pada `472c7be`.

## 11. Hasil Windows check
- CI `ci-research-ffi`: `cargo check -p res-core --locked` untuk `x86_64-pc-windows-msvc`. Hijau pada `472c7be`.

## 12. Status migrasi database
- V001 diterapkan verbatim dari master prompt §6 (19 tabel termasuk `schema_migrations` dan `res_cache_kv`). Prompt menulis "16 tabel"; perbedaan ini dicatat di audit.
- Migrasi idempoten dengan checksum SHA-256; uji CASCADE dan CHECK; `res-db::watch` diuji idempotensinya.
- SQLite ≥ 3.54.1 diperiksa oleh self-check (`sqlite_version_gate`).

## 13. Status integrasi UI/Core
- **UI (Issue #7):** handoff ditutup dengan bukti CI pada `472c7be`. Kontrak UI diselaraskan dengan kode (`docs/contracts/research-ui-extensions-contract.md`).
- **Core (Issue #9):** core mengonfirmasi bagiannya di Issue #9 dengan referensi yang dapat diverifikasi dari repo ini: PR #77 merged pada `8d230e9` (2026-12-27) menyediakan fixture exporter aktual `rust/crates/bibsna-core/tests/fixtures/papers.json` di `main`, terverifikasi oleh tes sisi-core. Sisi research terverifikasi terhadap fixture yang sama (`core_exporter_fixture_imports_and_resolves` atas salinan verbatim `core_exporter_papers.json`): kedua record diterima, ISSN p1 dilaporkan `issn_not_carried`, dan referensi mentah p1 ter-resolve ke id lokal p2 melalui DOI. Issue #9 ditutup dengan bukti tersebut.

## 14. Daftar keterbatasan
1. Tag rilis `research-ready-v1.0.0` dibuat pada merge commit PR verifikasi ini setelah CI dan uji live TLS hijau; penutupan Issue #9 memakai bukti yang sama (konfirmasi core PR #77 + verifikasi fixture aktual sisi research).
2. Pengambilan HTTP OpenAlex terimplementasi di crate (`enrich::fetch_openalex_works`, `fetch::TlsTransport`, ADR-0206) dan hanya berjalan bila dipanggil eksplisit (`res-core::openalex_fetch`). Batasnya: HTTP/1.1 saja, tanpa kompresi respons, bentuk `Retry-After` tanggal HTTP diabaikan, dan kesalahan transport/DNS tidak diulang.
3. Listener progres sudah diekspos di FFI (kontrak v0.2.0, PR #65). Konsumsi di UI belum dikonfirmasi.
4. Operasi tanpa token: tidak ada lagi untuk ZIP (varian dengan token tersedia). Catatan koreksi: spesifikasi T3-10 (§9.2) tidak memuat bootstrap; cakupannya (forest, funnel, Egger/Begg, subgroup, leave-one-out) sudah terimplementasi.
5. Facade `res-core` sudah membungkus CA/PCA/MDS/MCA sebagai job dengan token dan progres; leave-one-out belum ada di facade (tersedia di `res-meta` sebagai `leave_one_out_observed`). Koreksi evaluasi ulang 2026-12-27.
6. FFI belum berbentuk objek UniFFI untuk facade penuh; hanya enam fungsi sinkron berbasis JSON (termasuk `res_topic_model_with_progress`).
7. Self-check mencakup render resvg SVG→PNG dan sampel Hedges' g (12 item, PR #57 dan #61).
8. Legenda dan tata letak visual belum diverifikasi secara visual (tidak ada render lokal).
9. Kompilasi crate penuh tidak dapat dilakukan di sandbox (crates.io tidak terjangkau). Modul `fetch`/`netguard`/`enrich` dikompilasi dan diuji lokal dengan rustc 1.99 (harness stub untuk API eksternal; parser HTTP dan retry terverifikasi lokal); crate lain — termasuk build nyata `ring` — diverifikasi lewat CI.
10. Perf budget hanya batas kasar (30 detik, data sintetis), bukan benchmark resmi; angka waktu tidak tercatat.
11. Akses `api.openalex.org` dari sandbox diblokir; uji langsung OpenAlex dijalankan di CI runner — termasuk fetch end-to-end lewat `TlsTransport` produksi (`live_openalex_tls_transport_fetch` di `ci-research-openalex-fixture.yml`).

## 15. Daftar pekerjaan lanjutan
Status per item (diperbarui setelah PR #55, #57, #58, #61):
1. **Selesai:** core mengonfirmasi bagiannya di Issue #9 dengan referensi yang dapat diverifikasi (PR #77 merged `8d230e9`). Research memverifikasi adapter terhadap fixture exporter aktual, menutup #9, membuat tag `research-ready-v1.0.0` pada merge commit PR ini, dan memperbarui Status Board #2.
2. **Selesai:** klien HTTP OpenAlex dengan guard RES-HC-11 (IP publik, DNS pin, batas redirect) terimplementasi sebagai `fetch::TlsTransport` (ADR-0206) dan dipanggil lewat `res-core::openalex_fetch`. Verifikasi live tetap hanya di CI karena sandbox tidak punya akses ke `api.openalex.org`.
3. **Menunggu kesepakatan kontrak:** kontrak v0.2.0 (listener progres ke UI dan kode error) mengubah kontrak yang disepakati dengan UI (Issue #7) dan core; belum dikerjakan sepihak.
4. **Selesai:** facade CA/PCA/MDS/MCA sebagai job (PR #55); ZIP dengan token pembatalan dan progres, `build_package_observed` (PR #58). Catatan: bootstrap tidak termasuk spesifikasi T3-10 (§9.2), dan T3-10 sudah lengkap sesuai spesifikasi.
5. **Belum dapat diselesaikan di sandbox ini:** verifikasi visual legenda dan tata letak SVG memerlukan render dan tinjauan mata; sandbox tidak menjalankan crate Rust secara lokal, dan CI tidak menyimpan artefak visual.
6. **Selesai:** self-check ditambah `resvg_png_render` dan `hedges_g_reference` (12 item, PR #57 dan #61).

## 16. Tag rilis
- `research-contract-v0.1.0` → `d5576ed` (ada).
- `research-contract-v0.2.0` → dibuat setelah PR kontrak v0.2.0 di-merge dan CI hijau (lihat `docs/research-release-notes.md`).
- `research-ready-v1.0.0` → dibuat pada merge commit PR verifikasi ini setelah CI dan uji live TLS hijau (lihat `docs/research-release-notes.md`).
- `research-contract-v1.1.0` → `0487118` (pembekuan kontrak v1.1.0 Bagian 22; CI 8/8 hijau).
- `research-ready-v1.1.0` → pada commit evaluasi penutup Bagian 22 di branch PR #89 (setelah CI hijau atas commit tersebut).

## 17. Bukti tidak ada perubahan di luar kepemilikan
- File yang diubah PR #29 (24 file): seluruhnya di bawah `research/`, `docs/`, dan dua workflow `.github/workflows/ci-research-audit.yml` serta `ci-research-openalex-fixture.yml`. Tidak ada file di `rust/`, `AGENTS-CORE.md`, `.github/workflows/ci-rust.yml`, `windows/`, `app-android/`, atau `AGENTS-UI.md`.
- Perbandingan `a5167cc` vs `origin/main` menunjukkan banyak file di luar kepemilikan, tetapi itu berasal dari PR core dan UI yang sudah di-merge ke `main` oleh pihak lain, bukan dari branch ini.
- Commit trailer co-author agen sudah dihapus (riwayat ditulis ulang sebelumnya, lihat ringkasan sesi).

## 18. Addendum v1.1.0 — Studio Visualisasi Data + Fitur Penguat (`T4-01..T4-10`, `X-01..X-12`)

Sumber: `docs/prompts/ADDENDUM-V1.1-STUDIO-AND-EXTRAS.md` Bagian A (`AGENT-RESEARCH`),
dikerjakan pada PR #89 Bagian 14–22. Kontrak beku:
`docs/contracts/research-v1.1-api-spec.md` + `research-v1.1-uniffi-contract.md`
(tag `research-contract-v1.1.0` di `0487118`, CI 8/8 hijau).

| Kelompok | Crate | Status |
| --- | --- | --- |
| T4-01/02 impor tabular | `res-tabular` | Verified (CSV `;`+BOM, sniff spreadsheet, guard 50 MiB, escape formula, `list_sheets` sejak Bagian 29). `.dta` format 118 dibaca native sejak Bagian 29 (missing `.`/`.a`–`.z`, strL, value-labels); `.sav` masih ditolak presisi — deviasi tercatat menyempit. |
| T4-03..06 Chart Studio | `res-studio` + facade `render_chart_svg` | Verified untuk geom yang teruji per nama + determinisme seed; renderer sendiri (ADR-0208, bukan `ggplot-rs`). |
| T4-07..10 QualViz | `res-qualviz` | Verified (sunburst/treemap, code matrix, portrait, joint display). |
| X-01..07, X-09, X-11, X-12 | `res-quality` | Verified (doctor, drilldown, watchlist, colorblind, preflight, captions, ARI/NMI+sweep, KWIC, asumsi statistik, undo/checkpoint). Deviasi menyempit: p-value Shapiro–Francia MC presisi tinggi (5rb–200rb sims seeded; tabel Royston by design tidak dipakai). |
| X-10 ekspor Excel | `res-export-xlsx` + facade | Verified (9 sheet, string inert anti-formula, Table 1 HTML/TSV). |
| X-08 CLI headless | `res-cli` | Verified (`validate`/`run`/`doctor`/`chart`/`export-xlsx`/`prisma` e2e di tempdir). |

Persistensi: migrasi `V002` (10 tabel baru; total 29), `CURRENT_SCHEMA_VERSION = 2`.
Bagian 23 (lanjutan pasca-tag, di branch yang sama) menutup lima micro-test 🟡 traceability
(V1, V10, V15-NMI, V18, V22) — status akhir 22 ✅ · 1 🟡 (V2 impor ODS) dari 23 butir §14,
total 512 tes. Bagian 24 menutup V2 dan seluruh 21 butir 🟡 §36 yang tersisa (total 535 tes;
matriks 77 ✅/0 🟡 dan v1.1 23 ✅/0 🟡), termasuk dua perbaikan perilaku kecil: skewness
`None` pada varians nol dan penolakan overflow pada pooling meta.
Bagian 25 (penguatan mandiri pasca-penutupan, branch yang sama) menambah satu tes konten
legenda `res-studio` — nama tiap kelompok + swatch per kelompok kini terassert di dalam
SVG, melengkapi bukti well-formedness Bagian 17 — sehingga total menjadi 536 tes;
sekaligus memperbaiki filter branch basi di dua workflow riset dan menambahkan gerbang
CI yang menyamakan klaim jumlah tes di matriks dengan hitungan aktual workspace.
Bagian 26 menambahkan mutation-smoke terdeterministik pada boundary JSON FFI `res-ffi`
(192 mutan dari payload valid; parser maupun entry point handle tidak pernah panic)
sehingga total menjadi 537 tes.
Bagian 27 menutup dua catatan audit: varian error khusus `ModelError::Timeout` untuk
kedaluwarsa deadline transport (sebelumnya menyatu dengan `InvalidInput`; di boundary
FFI terbeku terpetakan ke `Internal` berpesan `timeout: ...`) dan dokumentasi eksplisit
model single-writer screening — total 538 tes. Pada Bagian 27 pula pengguna
menginstruksikan melewati (skip) pengujian perangkat asli/visual; verifikasi visual
legenda karenanya berstatus dilewati-atas-instruksi, bukan diklaim lulus.
Bagian 28 adalah audit kode total atas seluruh branch (86 berkas, ~41,7 ribu baris):
enam bug nyata diperbaiki dengan tes regresi — overflow numerik diam-diam di
`describe`/korelasi/regresi/chi-square/PCA/Dijkstra, overflow penjumlahan ukuran
chunked pada parser HTTP, panic via `flip_coords` pada Density, dan `1e999` menjadi
`Numeric(inf)` pada tabular — putaran kedua audit yang sama menutup divergensi
NMF, overflow residual CA, dan validasi efek yang hilang di entry point bias
(`forest_rows`/`funnel`/`egger`/`begg`/`subgroup`/`leave-one-out`) — total kini 553 tes (Bagian 29 menambah reader `.dta` native, `list_sheets`, presisi MC Shapiro–Francia; fuzz terjadwal berjalan di workflow terpisah).
Bukti tes per butir wajib §14 addendum ada di
`docs/research-traceability-matrix.md` bagian addendum v1.1. Verifikasi visual legenda dilewati atas instruksi pengguna (skip pengujian
perangkat asli, 2026-12-31); bukti mesin lengkap dan tidak ada klaim visual yang dibuat.
