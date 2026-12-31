# AGENT-RESEARCH — Evaluasi Ulang Menyeluruh terhadap Master Prompt (2026-12-27)

**Pertanyaan yang dievaluasi:** "Apakah seluruh fitur yang ada di dalam master prompt telah
diselesaikan? Baca kembali master prompt dan evaluasi ulang pekerjaan Anda."

**Metode:** `docs/prompts/PROMPT-AGENT-RESEARCH.md` dibaca ulang (§1.4, §3 `RES-HC-01..15`,
§§7–12 spesifikasi modul, §14 matriks pengujian wajib, §16.4 definisi selesai, §16.5 larangan
klaim tak didukung, §20.4, §21, §22, §28, §31, §35, §37.3–37.4, §44.3), lalu setiap klaim
dicocokkan dengan kode pada `origin/main` `9bb58b7` (tag `research-ready-v1.0.0` = `7b3449b`,
terverifikasi `refs/tags/research-ready-v1.0.0` di remote) dan dengan pencarian langsung
(`bash`/`grep`) pada kode aktual, bukan hanya dengan `docs/research-audit.md` yang ada.

**Pembaruan pasca-evaluasi (hari yang sama, PR #89 `arena/e6dfb0f9-vos-viw-rs`):** atas
instruksi pengguna, kesepuluh modul "sebagian" dan celah §20.4/§22/§28 dikerjakan
bagian demi bagian (Bagian 1–9) pada branch PR #89; seluruh CI hijau pada
`77d110b` (semua job wajib lulus, termasuk `lint-test-audit`). Dokumen ini
diperbarui pada §1–§3 dan §5–§6; teks evaluasi awal dipertahankan sebagai catatan
historis pada §4.

## 1. Jawaban singkat

**Tidak — belum seluruhnya.**

- Terhadap **master prompt v1.0 (36 modul `T1-01..T3-18`)**: **36 modul selesai** di
  kode pada PR #89 (CI hijau penuh), setelah Bagian 1–9 menuntaskan kesepuluh modul
  yang semula "sebagian". Bagian 10 (tes properti/metamorfik deterministik §31) dan
  Bagian 11 (objek UniFFI `ResearchEngineHandle` + `shutdown()` §35.4/§12) menutup dua
  butir lintas-modul terakhir yang bersifat kode, Bagian 12 menerbitkan matriks
  traceability §36 (`docs/research-traceability-matrix.md`: 77 butir, 56 teruji langsung,
  21 parsial, 0 belum), dan Bagian 13 menambahkan golden-file test + benchmark
  representatif terukur §31. Yang tersisa bersifat proses, bukan modul: verifikasi
  visual legenda oleh manusia, dan — sebagai proyek terpisah — addendum v1.1.
- Terhadap **`ADDENDUM-V1.1-STUDIO-AND-EXTRAS.md` (`T4-01..T4-10` + `X-01..X-12`, crate
  `res-tabular`, `res-studio`, `res-qualviz`, `res-quality`, `res-export-xlsx`, `res-cli`)**:
  **0 dari 22 modul dikerjakan** — tidak ada satu pun crate/binding tersebut di workspace.
  Addendum itu adalah fase v1.1 terpisah (tag sasaran `research-ready-v1.1.0`), tetapi bila
  "master prompt" dihitung termasuk addendum, maka jawabannya jelas _belum_.

Tag `research-ready-v1.0.0` tetap sah untuk klaim yang sempit: *kontrak + engine analitik inti
terverifikasi CI hijau dan live terhadap OpenAlex*. Tag itu **tidak** membuktikan klaim
"semua fitur master prompt selesai" — §44.3 sendiri menuntut penilaian jujur per butir, dan
penilaian ulang ini menemukan butir yang harus tetap ⚠️/parsial (lihat §5).

## 2. Status per modul (v1.0, 36 modul)

Legenda: **Selesai** = deliverable spesifikasi §7–§11 ada di kode dan teruji di CI.
**Sebagian** = inti algoritma ada, tetapi deliverable eksplisit spesifikasi hilang.

### Tier 1 (`res-discovery`, `res-db::watch`)

| ID | Status | Bukti / batas nyata |
| --- | --- | --- |
| T1-01 | Selesai | BC/CC Salton, α kombinasi, ranking, layout force deterministik, `similarity_svg` ada; facade `seed_similarity_live` (Bagian 6) mengambil kandidat OpenAlex (`referenced_works`+`cited_by`, §7.1) melalui pipeline tervalidasi + rate limiter + cache. |
| T1-02 | Selesai | Prior works, derivative works, builder filter `cites:` batch-50, flag lengkap ada; facade `derivative_works_live` (Bagian 6) mengeksekusi HTTP OpenAlex (§7.2). |
| T1-03 | Selesai | Normalisasi `log10(c+1)`, jitter deterministik, `citation_timeline_svg` ok; PDF/PNG lewat pipeline `res-svg` generik (pola yang sama untuk semua visualisasi). |
| T1-04 | Selesai | Bridge geometrik, BFS k≤5, Dijkstra berbobot invers-kemiripan teruji manual. |
| T1-05 | Selesai | DAG (self-loop, anomali kronologi, `cycle_broken_count`), k-core, drill/collapse, SVG vertikal 500 node. |
| T1-06 | Selesai | TF-IDF, k-means cosine seeded, kata kunci klaster, `circle_pack` deterministik ada; `bubble_map_svg` interaktif (tooltip + tautan https-only) ditambahkan pada Bagian 2, dan facade `topic_bubble_map_live` mengambil OpenAlex dengan polite rate limiter (Bagian 6). |
| T1-07 | Selesai | h, g, m, e, hI,norm, hI,annual, AWCR/AW + statistik dasar; cocok hitung manual. |
| T1-08 | Selesai | Diff item baru, persistensi `watched_*` idempoten, event `NewAlertsDetected` ada; facade `check_watch_updates_live` (Bagian 6) melakukan penarikan OpenAlex (§7.8). Penjadwal periodik tetap tanggung jawab UI/JobRegistry sesuai arsitektur, bukan modul ini. |

### Tier 2 (`res-slr`)

| ID | Status | Bukti / batas nyata |
| --- | --- | --- |
| T2-01 | Selesai | State machine + `set_screening_decision` transaksional SQLite (audit log atomik). |
| T2-02 | Selesai | Highlight literal/regex linear-time Unicode; taksonomi alasan + audit trail. |
| T2-03 | Selesai | TF-IDF sublinear L2, Multinomial NB, LogReg SGD balanced, seed, recall curve + stopping rule. |
| T2-04 | Selesai | Kappa (kasus `P_e=1` tanpa NaN), Landis–Koch, confusion matrix, blind queue + reveal. |
| T2-05 | Selesai | Tahap full-text hanya dari `include` TA; `not_retrieved` + alasan tahap khusus. |
| T2-06 | Selesai | Invarian RES-HC-09 ditegakkan; SVG 1200×980, PDF vektor, PNG 72–600 DPI. |
| T2-07 | Selesai (dengan caveat terdokumentasi) | Lexer/parser AST, target Scopus/WoS/PubMed/Dimensions/OpenAlex + peringatan portabilitas. Terjemahan bersifat sintaksis (diakui di audit); `NEAR/n`/`W/n` didekati `AND` + peringatan. §8.6 sendiri mensyaratkan peringatan itu, jadi ini sesuai spesifikasi, bukan kegagalan. |
| T2-08 | Selesai | Validasi tipe field, CSV anti-injection, JSON. |
| T2-09 | Selesai | Template RoB 2 (5) + ROBINS-I (7), traffic-light + summary-bar SVG ada; teks resmi CASP (10 pertanyaan) dan JBI (cross-sectional 8 / cohort 11 / qualitative 10) tertanam pada Bagian 7 dengan skala jawaban per instrumen; overall CASP/JBI tetap judgement reviewer sesuai pedoman resminya. |
| T2-10 | Selesai | ZIP stored + `manifest.json` SHA-256 + `EXPECTED_FILES` 9 nama §8.7 + guard anti-zip-bomb/`../` + varian ber-token. Bagian 9 menambahkan perakitan isi dari DB: `ResearchEngine::build_project_package` menyusun kesembilan berkas (termasuk ringkasan PRISMA yang diturunkan dari tabel proyek dan matriks ekstraksi CSV) sebagai job bertoken+progres. |

### Tier 3

| ID | Status | Bukti / batas nyata |
| --- | --- | --- |
| T3-01 | Selesai | Sankey 3-kolom `res-viz-adv::sankey`. |
| T3-02 | Selesai | Aset Natural Earth 110m CC0 tertanam, normalisasi ISO + alias, SCP/MCP + %MCP, busur antar-centroid ada; proyeksi diganti Equal Earth pada Bagian 3 (Jacobian ≡ cos φ teruji numerik, bingkai pita terpotong pas). **Catatan proses:** verifikasi visual legenda oleh manusia masih proses terbuka (tidak bisa dilakukan sandbox). |
| T3-03 | Selesai | CA, PCA, MDS klasik (stress-1), MCA, Ward + dendrogram SVG; facade job dengan token+progres ada di `res-core`. |
| T3-04 | Selesai | Inclusion Index (opsi Jaccard/cosine) + alluvial SVG. |
| T3-05 | Selesai | LCS/GCS historiograph SVG. |
| T3-06 | Selesai | RPYS deviasi median-5-tahun (Marx 2014) + SVG; teruji pada puncak sintetis. |
| T3-07 | Selesai | Dual-map overlay + z-score jalur dominan. |
| T3-08 | Selesai | Timeline horizontal + timezone SVG. |
| T3-09 | Selesai | MD/SMD-Hedges-g/logOR/logRR/Fisher-z, FE/MH/DL/REML, Q/I²/τ², prediction interval; teruji nilai referensi. |
| T3-10 | Selesai | Forest/funnel SVG, Egger/Begg + peringatan `k<10`, subgroup, leave-one-out (`res-meta::bias::leave_one_out_observed`). **Batas kecil:** LOO belum dibungkus facade `res-core` (crate-level selesai). |
| T3-11 | Selesai | NMF (objektif tak naik), LDA Gibbs `α=50/K, β=0.01`, UMass, `proportions_by_year` ada; stacked-area chart SVG tren topik per tahun (`stacked_area_svg`/`topic_trends_svg`) ditambahkan pada Bagian 1. |
| T3-12 | Selesai | Span karakter Unicode, matriks Code×kolom, ko-okurensi, memo, ekspor MD/CSV/JSON. |
| T3-13 | Selesai | Word growth, trend topics, word cloud spiral ASCII-grid bebas tabrakan. |
| T3-14 | Selesai | OpenAlex: batch ≤50 DOI, TLS nyata (ADR-0206), retry 429/5xx, parser OA/retraksi/`funders`+`awards`, `funders_json`. Bagian 5 menambahkan provider **Crossref** (JSON) & **Unpaywall**, dukungan `mailto`/`api_key`, **cache `res_cache_kv`** (envelope terverifikasi integritas), polite **rate limiter** (§22.2), dan **graf Funder × Keyword** (node+XML); Bagian 9b menambahkan intake **XML Crossref unixref** lewat penjaga RES-HC-11. |
| T3-15 | Selesai | Metrik temporal (density, avg degree, modularity, betweenness), Δ centrality, structural-variation edges, frame SVG bernomor (PNG via konversi `res-svg` generik). |
| T3-16 | Selesai | Blocking, ORCID 1.0 tak-auto-merge, Jaccard/Jaro–Winkler, `approve` eksplisit, normalisasi afiliasi. |
| T3-17 | Selesai | Deskriptif, Pearson/Spearman (p-value), χ² + Cramér's V warning, regresi linier. |
| T3-18 | Selesai | MD/HTML self-contained deterministik tanpa `<script>` ada (`report::{to_markdown,to_html}`); Bagian 4 menambahkan `report_svg`/`report_pdf` (PDF vektor dari layout yang sama) dan `build_report` yang merakit laporan otomatis dari DB proyek; manifest hash paket kini mencakup artefak proyek lewat paket T2-10 (Bagian 9, §28.5). |

**Hitungan v1.0 setelah Bagian 1–9 (PR #89): 36 selesai, 0 sebagian, 0 belum
dimulai** — dengan catatan proses pada T3-02 (verifikasi visual manusia) dan
butir lintas-modul §3 di bawah.

## 3. Standar lintas-modul (di luar 36 modul)

| Standar prompt | Hasil evaluasi ulang |
| --- | --- |
| `RES-HC-01..15` (§3) | Terpenuhi secara terverifikasi hari ini: CI-only (HC-01), tanpa sentuh `rust/**` (HC-02), tanpa `workspace = true` (HC-03, grep bersih), nol reference manager (HC-04), pure Rust (HC-05), lisensi permisif via `cargo deny` (HC-06), `rusqlite` 0.43 bundled + rustls/webpki-roots (HC-07), seed eksplisit (HC-08), invarian PRISMA (HC-09), token+progres pada pekerjaan berat utama termasuk varian `_observed` (HC-10; wrapper tanpa token masih ada sebagai kenyamanan, facade memakai varian bertoken), guard SSRF/redirect/ZIP/CSV (HC-11), **nol `unwrap()`/`expect()` di kode produksi** (HC-12 — dihitung ulang hari ini: **0** di luar modul tes), nol secret tertanam (HC-13; dukungan mailto/api_key kini ada sebagai identitas pemanggil (Bagian 5), tanpa secret tertanam), nol `todo!`/`unimplemented!`/`NotImplementedYet` (HC-14, grep bersih). HC-15 menyimpang secara historis dan sudah diakui ⚠️ di audit §8 (merge PR sesi dilakukan atas instruksi pengguna setelah CI hijau). |
| §20.4 Backup & pemulihan | **Selesai (Bagian 8).** `res-db::backup`: `backup_to` (VACUUM INTO, menolak path yang sudah ada), `verify_backup` (integritas + versi skema + SHA-256), `restore_from` (menolak integritas gagal/versi tak cocok, satu transaksi, tidak menimpa `schema_migrations`), `checkpoint_wal` (0 untuk DB non-WAL), `export_project_neutral` (JSON netral per tabel). Dokumentasi: `docs/research-backup-restore.md` + ADR-0207. |
| §21 Impor & dedup | Sebagian di research: adapter hanya JSON netral core (`core_adapter`, DOI-only resolution terbukti vs fixture PR #77) + parser OpenAlex untuk enrichment + paket ZIP SLR. Adapter berkas RIS/BibTeX/Scopus CSV/WoS/VOSviewer JSON (§1.2, §21.1) **ada di `AGENT-CORE`** (`bibsna-ingest::parse_ris/parse_bibtex`, parser VOSviewer) dan dikonsumsi research sebagai JSON netral — dapat diterima di tingkat sistem, menyimpang dari bunyi §1.2 bila dibaca per-crate. Pipeline dedup §21.3 (kandidat `is_duplicate_of` yang dapat diaudit) juga berada di sisi core; di research hanya ada penolakan ID duplikat saat insert. |
| §22 Provider eksternal | **Selesai (Bagian 5 + 9b).** OpenAlex lengkap untuk jalur DOI (transport TLS, pin DNS, SNI, retry 429/5xx dengan `Retry-After` delta-seconds, batas ukuran saat membaca, User-Agent statis); adapter Crossref (JSON + XML unixref) dan Unpaywall, `mailto`/`api_key` opsional (RES-HC-13), polite rate limiter §22.2, cache `res_cache_kv` §22.4 (TTL 30 hari, envelope berintegritas). `xmlguard` kini **terpasang**: intake XML Crossref unixref memeriksa payload dengan `check_xml` (RES-HC-11) sebelum parsing `roxmltree` (Bagian 9b). |
| §28 Report & reproducibility | HTML laporan memenuhi §28.4 (tanpa JS/eksternal, escape pengguna); PDF vektor tersedia (Bagian 4). Manifest SHA-256 §28.5 kini juga mencakup paket proyek T2-10 yang dirakit dari DB (Bagian 9): sembilan berkas + `manifest.json` ber-hash per berkas. |
| §31 Lapisan pengujian | Unit (**397** `#[test]`), integrasi (`e2e_pipeline.rs`, tanpa OpenAlex hidup), security regression, database, provider-mock, FFI (termasuk uji panic guard), perf-budget `#[ignore]`, dan kini **17 tes properti/metamorfik deterministik terseed** (Bagian 10: cosine/Salton, invarian rank/seed, determinisme k-means, distribusi LDA/NMF, invarians skala TF-IDF, batas kappa, 300 aliran PRISMA seimbang, round-trip paket, preservasi-data saat cancellation, ekuivalensi backup/restore) — tanpa dependensi baru (`proptest` tidak dipakai; invarian §31.3–§31.7 diuji sebagai unit deterministik yang dapat direproduksi). "Performance benchmark untuk beban representatif" §31.1.9 kini terukur: harness std-only `benches/representative` (res-discovery + res-meta) berjalan di job CI `performance` dengan angka terekam di `docs/benchmarks/representative.md` (Bagian 13b), di samping budget kasar `perf_budget`. Golden-file test formal juga selesai (Bagian 13a): tiga keluaran SVG deterministik dibandingkan byte-for-byte terhadap berkas di `tests/golden/` pada res-discovery/res-meta/res-corpus. |
| §35.4 Integrasi & FFI | **Selesai (Bagian 11).** Facade `res-core` mencakup jalur Tier 1 live (Bagian 6), laporan+PDF (Bagian 4), provider Crossref/Unpaywall/XML (Bagian 5/9b), backup (Bagian 8), perakitan paket (Bagian 9), topic model, CA/PCA/MDS/MCA, afiliasi, disambiguasi, OpenAlex, dan kini `meta_leave_one_out` (T3-10) sebagai facade bertoken+progres. Objek UniFFI stateful `ResearchEngineHandle` (kontrak v0.3.0) memiliki `new_in_memory`/`open`, token root bersama, `cancel_running_work()` dari thread mana pun, dan `shutdown()` idempoten yang menolak panggilan berikut (`InvalidInput`) — listener berumur per panggilan sehingga tidak ada callback yang menyala setelah shutdown (§12). Ekspor bebas lama tetap ada. Binding Kotlin ter-generate dan Android 16 KB + Windows check terbukti CI. |
| §36 Matriks edge case | **Selesai (Bagian 12).** `docs/research-traceability-matrix.md` memetakan seluruh 77 butir §36.1–§36.5 ke nama tes persis: 56 teruji langsung, 21 parsial (jalur terkait teruji, kasus eksplisit belum), 0 belum. Tiga micro-test penutup ditambahkan untuk celah nyata (satu dokumen, bobot sangat kecil, matriks hampir singular); butir parsial yang tersisa didokumentasikan eksplisit beserta jalur buktinya. |
| §37.4 `self_check()` | 12 item sesuai §12/§37.4: termasuk `resvg_png_render` dan `hedges_g_reference` (keduanya nyata di kode — lihat koreksi dokumen di §4). |

## 4. Kontradiksi dokumen lama yang ditemukan dan diperbaiki pada evaluasi ini

Pencocokan kode menemukan dokumen rilis saling bertentangan — sebagian _meremehkan_ kode
(dokumen basi tertinggal di belakang kode), sebagian _melebihkan_ cakupan terhadap spesifikasi:

**Kode lebih maju daripada dokumen (dokumen diperbaiki):**
1. `research-audit.md` §6 butir 14 menyebut render resvg + sampel Hedges' g "belum/tidak
   diklaim" — kode `self_check` memiliki keduanya (`resvg_png_render`, `hedges_g_reference`).
2. `research-audit.md` §6 "Batas" dan `research-final-report.md` §14.5 menyebut progres
   CA/PCA/MDS/MCA "belum diekspos ke facade" — `res-core` memiliki job
   `correspondence/pca/mds/mca` bertoken+progres (yang memang belum di facade adalah
   leave-one-out).
3. `research-audit.md` §6 butir 15, §7 Keamanan, dan `research-release-notes.md` batas 6
   menyebut progres FFI "belum ke Kotlin" dan `netguard` "belum dipasang (klien belum ada)" —
   `ProgressListener` + `res_topic_model_with_progress` ada, dan `TlsTransport` produksi
   terpasang lewat `res-core::openalex_fetch` (ADR-0206, live CI hijau run `52102819690`).
4. `research-final-report.md` §3/§8 menyebut uji panic FFI "belum ada" — tes
   `guard_turns_a_panic_into_the_panic_code` ada. Hitungan ekspor FFI adalah **6**, bukan 5;
   self-check **12** item, bukan 10 (catatan rilis lama).

**Dokumen/spec lebih maju daripada kode (tetap dinyatakan terbuka):** butir "Sebagian" di §2
dan §3 di atas — terutama SVG T1-06 dan T3-11, PDF T3-18, proyeksi T3-02, cache/provider/
rate-limiter T3-14, backup §20.4, dan objek FFI penuh. Koreksi dokumen pada PR ini tidak
mengubah status butir-butir itu; hanya meluruskan teks agar tidak mengklaim lebih dari kode.

### 4.4 Pembaruan Bagian 13 (PR #89)

Bagian 13a menambahkan golden-file test (§31): harness tanpa dependensi baru
(`assert_golden`, segarkan via `GOLDEN_UPDATE=1`) untuk bubble map, forest plot, dan
stacked area; berkas golden di-bootstrap dari output CI aktual dan terverifikasi
byte-for-byte pada run berikutnya. Bagian 13b menambahkan benchmark representatif
std-only (`harness=false`) untuk jalur Tier 1 dan meta, dijalankan job CI
`performance` setiap PR dengan angka terekam di
`docs/benchmarks/representative.md`. Dengan ini seluruh lapisan pengujian §31
(unit + properti + golden + benchmark representatif) terpenuhi; yang tersisa pada
evaluasi ini hanyalah verifikasi visual oleh manusia dan addendum v1.1.

### 4.3 Pembaruan Bagian 12 (PR #89)

Bagian 12 menerbitkan matriks traceability §36 dan menambahkan tiga micro-test penutup
(`single_document_corpus_is_accepted`, `tiny_positive_weights_are_accepted`,
`pca_handles_nearly_singular_data`); hitungan tes naik 391 → 394. Yang tersisa setelah
Bagian 12 ditutup oleh Bagian 13: golden-file test formal + benchmark sungguhan §31.

### 4.2 Pembaruan Bagian 10–11 (PR #89)

Bagian 10 menambahkan 17 tes properti/metamorfik deterministik terseed (tanpa dependensi
baru) untuk invarian §31.3–§31.7, dan sekaligus memperbaiki propagasi error laten:
`slr_to_model` kini meneruskan `SlrError::Model` apa adanya (sebelumnya kegagalan model
disamarkan sebagai input tidak valid). Bagian 11 menambahkan objek UniFFI
`ResearchEngineHandle` dengan semantik `shutdown()` §12, ekspor `openalex_request_plan_json`
dan `meta_leave_one_out_json`, serta facade `meta_leave_one_out` di `res-core`; kontrak
`docs/contracts/research-uniffi-contract.md` naik ke v0.3.0 (string
`res_contract_version()` tetap `"0.2.0"` hingga rilis berikutnya, dicatat eksplisit di
kontrak). Yang tetap tidak berubah oleh Bagian 10–11: golden-file test formal, benchmark
sungguhan §31.1.9, matriks traceability §36, verifikasi visual manusia, dan addendum v1.1.

### 4.1 Pembaruan Bagian 1–9 (PR #89)

Bagian 1–9 menutup butir modul §2 dan §20.4/§22/§28 §3 (lihat tabel yang diperbarui).
Dua perbaikan laten terungkap oleh CI selama pengerjaan dan diperbaiki di tempat:
tooltip peta gelembung tidak lagi menampilkan URL non-https mentah (Bagian 2), dan
tanda `centre_y` pada proyeksi Equal Earth diperbaiki sehingga pita terpotong pas di
dalam bingkai (Bagian 3). Yang secara sadar **tidak** diubah oleh Bagian 1–9: framework
property-based test §31 (invarian kini diuji sebagai unit deterministik yang lebih
luas), objek FFI penuh + `shutdown()` §35.4, matriks traceability §36, verifikasi
visual manusia, dan addendum v1.1.

## 5. Penilaian ulang checklist rilis §44.3

Versi jujur hari ini (dibanding tabel ✅ di audit §8):

- ✅ Benar-benar terpenuhi: 36/36 modul v1.0 selesai di kode (PR #89, Bagian 1–9),
  lapisan properti §31 (Bagian 10), dan objek FFI penuh + `shutdown()` §35.4 (Bagian 11);
  tidak ada stub, seluruh tes wajib lulus (397), seluruh CI hijau pada `0582346`
  (termasuk `lint-test-audit`, `deny`, Android 16 KB, Windows check), audit lisensi,
  versi SQLite, migrasi teruji, invarian PRISMA, statistik meta, determinisme,
  cancellation, progress event (facade + FFI topic model + handle), panic boundary FFI,
  backup/restore §20.4, cache §22.4, kontrak integrasi Issue #7/#9 (ditutup dengan
  bukti repo), dokumentasi & release notes tersedia.
- ⚠️ Parsial (lintas-modul): "Audit keamanan selesai" (cakupan crate lulus; diagnostic
  tooling belum), "Visualisasi diekspor dan diverifikasi" (ekspor+tes+golden ✅,
  verifikasi visual legenda oleh manusia belum — proses manusia).
- ⚠️ Proses: "Tidak ada merge branch sesi aktif oleh agen" — dilanggar historis atas
  instruksi pengguna (diakui di audit §8); rilis ini tidak mengubah fakta itu.

## 6. Kesimpulan dan urutan perbaikan yang disarankan

*(Daftar berikut adalah rencana pada evaluasi awal; status pengerjaannya ada di
paragraf penutup bagian ini.)*

1. **T1-06 bubble-map SVG interaktif** dan **T3-11 stacked-area SVG** — deliverable visual
   eksplisit yang hilang; keduanya kecil dan berpola sama dengan SVG yang sudah ada.
2. **T3-18 PDF + perakitan dari DB** — spesifikasi menyebut MD/HTML/PDF; pipeline `res-svg`
   sudah punya PDF/PNG, tinggal membungkus report.
3. **T3-14 lengkapi §22** — cache `res_cache_kv`, rate limiter, mailto/api_key opsional,
   adapter Crossref/Unpaywall, graf funder.
4. **T3-02 proyeksi Equal Earth/Robinson** (atau amendemen spesifikasi via ADR bila
   equirectangular dipertahankan dengan alasan), dan verifikasi visual legenda oleh manusia.
5. **§20.4 backup/restore** `res-db` + dokumentasi WAL/SHM.
6. **§31** — tambah property-based test untuk invarian §31.3 dan benchmark sungguhan;
   matriks traceability §36.
7. **FFI fase berikut** — objek UniFFI facade penuh + `shutdown()` (§12), leave-one-out facade.
8. **T2-09** — teks resmi CASP/JBI memerlukan input reviewer (ketergantungan eksternal);
   **T2-10** — perakitan isi paket dari DB bila diinginkan spesifikasi dipenuhi harfiah.
9. **Addendum v1.1** (`T4-*`, `X-*`) adalah proyek tersendiri ber-tag v1.1.0 — belum dimulai
   sama sekali dan tidak boleh diklaim masuk `research-ready-v1.0.0`.

Butir 1–6 di atas telah dikerjakan pada PR #89 (Bagian 1–9), Bagian 10–11 menutup
(a) lapisan properti §31 dan (b) objek FFI penuh §35.4, Bagian 12 menutup
(c) matriks traceability §36, dan Bagian 13 menutup (d) golden files + benchmark
representatif §31. Tersisa: (e) verifikasi visual legenda oleh manusia;
(f) addendum v1.1 sebagai proyek terpisah ber-tag `research-ready-v1.1.0`.

Jawaban jujur terkini atas pertanyaan pengguna: **seluruh 36 modul master prompt v1.0
telah selesai di kode dan terverifikasi CI hijau (PR #89), termasuk seluruh lapisan
pengujian §31 (unit + properti + golden + benchmark), siklus hidup FFI §35.4, dan
matriks traceability §36; yang belum adalah verifikasi visual manusia dan seluruh
addendum v1.1 (0/22) — sehingga klaim "semua yang tertulis di master prompt termasuk
addendum selesai" tetap belum benar.**

## Addendum Bagian 14–26 (status terkini, menggantikan jawaban di atas)

Addendum v1.1 yang pada evaluasi awal berstatus 0/22 kemudian dikerjakan utuh:
Bagian 14–21 mengimplementasikan T4-01..T4-10 + X-01..X-12 (enam crate baru,
migrasi V002, facade ekspor, `res-cli`), Bagian 22 membekukan kontrak
(`research-contract-v1.1.0` @ `0487118`) dan menutupnya dengan evaluasi
(`research-ready-v1.1.0` @ `7c91c10`); Bagian 23–24 menutup seluruh micro-test
parsial (matriks traceability **77 ✅/0 🟡** dan v1.1 **23 ✅/0 🟡**); Bagian 25–26
adalah penguatan mandiri pasca-penutupan (tes konten legenda, gerbang CI
sinkronisasi jumlah tes, mutation-smoke deterministik boundary JSON FFI).
Jawaban jujur terkini: **seluruh 36 modul v1.0 selesai; addendum v1.1 selesai
dengan kontrak terbeku 1.1.0; seluruh 100 butir matriks (77 §36 + 23 §14) memiliki
tes bernama yang hijau di CI (537 `#[test]`). Yang tersisa hanya verifikasi visual
legenda oleh manusia dan milestone UI (U1).** Klaim "seluruh master prompt termasuk
addendum selesai" kini benar untuk pekerjaan dalam mandat AGENT-RESEARCH.
