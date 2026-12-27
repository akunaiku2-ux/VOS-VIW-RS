# AGENT-RESEARCH — Evaluasi Ulang Menyeluruh terhadap Master Prompt (2026-12-27)

**Pertanyaan yang dievaluasi:** "Apakah seluruh fitur yang ada di dalam master prompt telah
diselesaikan? Baca kembali master prompt dan evaluasi ulang pekerjaan Anda."

**Metode:** `docs/prompts/PROMPT-AGENT-RESEARCH.md` dibaca ulang (§1.4, §3 `RES-HC-01..15`,
§§7–12 spesifikasi modul, §14 matriks pengujian wajib, §16.4 definisi selesai, §16.5 larangan
klaim tak didukung, §20.4, §21, §22, §28, §31, §35, §37.3–37.4, §44.3), lalu setiap klaim
dicocokkan dengan kode pada `origin/main` `9bb58b7` (tag `research-ready-v1.0.0` = `7b3449b`,
terverifikasi `refs/tags/research-ready-v1.0.0` di remote) dan dengan pencarian langsung
(`bash`/`grep`) pada kode aktual, bukan hanya dengan `docs/research-audit.md` yang ada.

## 1. Jawaban singkat

**Tidak — belum seluruhnya.**

- Terhadap **master prompt v1.0 (36 modul `T1-01..T3-18`)**: **26 modul selesai**,
  **10 modul sebagian** (algoritma inti ada dan teruji, tetapi satu deliverable eksplisit
  di spesifikasi belum ada), **0 modul yang tidak dimulai sama sekali**. Jadi klaim
  "seluruh fitur selesai" tidak benar, meskipun tidak ada modul yang kosong.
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
| T1-01 | Sebagian | BC/CC Salton, α kombinasi, ranking, layout force deterministik, `similarity_svg` ada. **Batas:** pengumpulan kandidat dari OpenAlex (`referenced_works`+`cited_by`, §7.1) dilakukan caller; crate hanya menerima korpus. |
| T1-02 | Sebagian | Prior works, derivative works, builder filter `cites:` batch-50, flag lengkap ada. **Batas:** eksekusi HTTP OpenAlex oleh caller (§7.2). |
| T1-03 | Selesai | Normalisasi `log10(c+1)`, jitter deterministik, `citation_timeline_svg` ok; PDF/PNG lewat pipeline `res-svg` generik (pola yang sama untuk semua visualisasi). |
| T1-04 | Selesai | Bridge geometrik, BFS k≤5, Dijkstra berbobot invers-kemiripan teruji manual. |
| T1-05 | Selesai | DAG (self-loop, anomali kronologi, `cycle_broken_count`), k-core, drill/collapse, SVG vertikal 500 node. |
| T1-06 | Sebagian | TF-IDF, k-means cosine seeded, kata kunci klaster, `circle_pack` deterministik ada. **Hilang (deliverable utama §7.6): render SVG gelembung interaktif — tidak ada fungsi SVG di `bubble.rs`/`svg.rs` untuk modul ini.** Pengambilan OpenAlex + polite rate limiter juga di caller. |
| T1-07 | Selesai | h, g, m, e, hI,norm, hI,annual, AWCR/AW + statistik dasar; cocok hitung manual. |
| T1-08 | Sebagian | Diff item baru, persistensi `watched_*` idempoten, event `NewAlertsDetected` ada. **Batas:** penarikan OpenAlex pada `check_watch_updates` (§7.8) + penjadwal dilakukan caller/UI. |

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
| T2-09 | Sebagian | Template RoB 2 (5) + ROBINS-I (7), traffic-light + summary-bar SVG ada. **Batas:** label item CASP/JBI masih posisional `Q1..Qn` menunggu teks resmi reviewer; overall CASP/JBI ditetapkan reviewer (masuk akal metodologis, tetapi teks resmi belum tertanam). |
| T2-10 | Sebagian | ZIP stored + `manifest.json` SHA-256 + `EXPECTED_FILES` 9 nama §8.7 + guard anti-zip-bomb/`../` + varian ber-token. **Batas:** isi 9 file tersebut diberikan pemanggil; crate tidak merakitnya dari DB (§8.7). |

### Tier 3

| ID | Status | Bukti / batas nyata |
| --- | --- | --- |
| T3-01 | Selesai | Sankey 3-kolom `res-viz-adv::sankey`. |
| T3-02 | Sebagian | Aset Natural Earth 110m CC0 tertanam, normalisasi ISO + alias, SCP/MCP + %MCP, busur antar-centroid ada. **Deviasi tak tercatat:** proyeksi yang dipakai adalah *equirectangular* (`world.rs project()`), sedangkan §10 mewajibkan *Equal Earth atau Robinson* "agar luas wilayah jujur". Legenda juga belum diverifikasi visual oleh manusia. |
| T3-03 | Selesai | CA, PCA, MDS klasik (stress-1), MCA, Ward + dendrogram SVG; facade job dengan token+progres ada di `res-core`. |
| T3-04 | Selesai | Inclusion Index (opsi Jaccard/cosine) + alluvial SVG. |
| T3-05 | Selesai | LCS/GCS historiograph SVG. |
| T3-06 | Selesai | RPYS deviasi median-5-tahun (Marx 2014) + SVG; teruji pada puncak sintetis. |
| T3-07 | Selesai | Dual-map overlay + z-score jalur dominan. |
| T3-08 | Selesai | Timeline horizontal + timezone SVG. |
| T3-09 | Selesai | MD/SMD-Hedges-g/logOR/logRR/Fisher-z, FE/MH/DL/REML, Q/I²/τ², prediction interval; teruji nilai referensi. |
| T3-10 | Selesai | Forest/funnel SVG, Egger/Begg + peringatan `k<10`, subgroup, leave-one-out (`res-meta::bias::leave_one_out_observed`). **Batas kecil:** LOO belum dibungkus facade `res-core` (crate-level selesai). |
| T3-11 | Sebagian | NMF (objektif tak naik), LDA Gibbs `α=50/K, β=0.01`, UMass, `proportions_by_year` ada. **Hilang (eksplisit di §11): stacked-area chart SVG tren topik per tahun.** |
| T3-12 | Selesai | Span karakter Unicode, matriks Code×kolom, ko-okurensi, memo, ekspor MD/CSV/JSON. |
| T3-13 | Selesai | Word growth, trend topics, word cloud spiral ASCII-grid bebas tabrakan. |
| T3-14 | Sebagian | OpenAlex: batch ≤50 DOI, TLS nyata (ADR-0206), retry 429/5xx, parser OA/retraksi/`funders`+`awards`, `funders_json`. **Hilang vs §11/§22:** provider **Crossref** & **Unpaywall** (hanya allowlist host-nya yang ada di tes `fetch`), dukungan `mailto`/`api_key`, **cache `res_cache_kv`** (§11: "Wajib … cache di `res_cache_kv`" — tabel ada, nol penggunaan di kode), polite **rate limiter** (§22.2; yang ada hanya backoff 429), dan **generator graf Funder × Keyword/Institution**. |
| T3-15 | Selesai | Metrik temporal (density, avg degree, modularity, betweenness), Δ centrality, structural-variation edges, frame SVG bernomor (PNG via konversi `res-svg` generik). |
| T3-16 | Selesai | Blocking, ORCID 1.0 tak-auto-merge, Jaccard/Jaro–Winkler, `approve` eksplisit, normalisasi afiliasi. |
| T3-17 | Selesai | Deskriptif, Pearson/Spearman (p-value), χ² + Cramér's V warning, regresi linier. |
| T3-18 | Sebagian | MD/HTML self-contained deterministik tanpa `<script>` ada (`report::{to_markdown,to_html}`). **Hilang vs §1.4/§11:** output **PDF** untuk report builder, perakitan otomatis dari DB (pemanggil menyusun `Report` manual), dan manifest hash paket laporan (§28.5; manifest SHA-256 baru ada untuk paket SLR T2-10). |

**Hitungan v1.0: 26 selesai, 10 sebagian, 0 belum dimulai.**

## 3. Standar lintas-modul (di luar 36 modul)

| Standar prompt | Hasil evaluasi ulang |
| --- | --- |
| `RES-HC-01..15` (§3) | Terpenuhi secara terverifikasi hari ini: CI-only (HC-01), tanpa sentuh `rust/**` (HC-02), tanpa `workspace = true` (HC-03, grep bersih), nol reference manager (HC-04), pure Rust (HC-05), lisensi permisif via `cargo deny` (HC-06), `rusqlite` 0.43 bundled + rustls/webpki-roots (HC-07), seed eksplisit (HC-08), invarian PRISMA (HC-09), token+progres pada pekerjaan berat utama termasuk varian `_observed` (HC-10; wrapper tanpa token masih ada sebagai kenyamanan, facade memakai varian bertoken), guard SSRF/redirect/ZIP/CSV (HC-11), **nol `unwrap()`/`expect()` di kode produksi** (HC-12 — dihitung ulang hari ini: **0** di luar modul tes), nol secret tertanam (HC-13; konsekuensinya dukungan mailto/api_key justru absen, lihat T3-14), nol `todo!`/`unimplemented!`/`NotImplementedYet` (HC-14, grep bersih). HC-15 menyimpang secara historis dan sudah diakui ⚠️ di audit §8 (merge PR sesi dilakukan atas instruksi pengguna setelah CI hijau). |
| §20.4 Backup & pemulihan | **Belum ada.** Tidak ada fungsi backup/restore/verifikasi di `res-db`, dan tidak ada dokumentasi cara backup konsisten, pemulihan WAL/SHM, atau deteksi migrasi tak lengkap di dokumen research. Ini celah nyata yang sebelumnya tidak tercatat di audit. |
| §21 Impor & dedup | Sebagian di research: adapter hanya JSON netral core (`core_adapter`, DOI-only resolution terbukti vs fixture PR #77) + parser OpenAlex untuk enrichment + paket ZIP SLR. Adapter berkas RIS/BibTeX/Scopus CSV/WoS/VOSviewer JSON (§1.2, §21.1) **ada di `AGENT-CORE`** (`bibsna-ingest::parse_ris/parse_bibtex`, parser VOSviewer) dan dikonsumsi research sebagai JSON netral — dapat diterima di tingkat sistem, menyimpang dari bunyi §1.2 bila dibaca per-crate. Pipeline dedup §21.3 (kandidat `is_duplicate_of` yang dapat diaudit) juga berada di sisi core; di research hanya ada penolakan ID duplikat saat insert. |
| §22 Provider eksternal | OpenAlex lengkap untuk jalur DOI (transport TLS, pin DNS, SNI, reretry 429/5xx dengan `Retry-After` delta-seconds, batas ukuran saat membaca, User-Agent statis). **Belum:** adapter Crossref/Unpaywall, mailto/api_key opsional, rate limiter §22.2, dan cache §22.4. `xmlguard` terimplementasi+teruji tetapi **tidak terpasang** karena research tidak punya importer XML (parser XML aman ada di sisi core) — risiko di research memang tidak terekspos, tetapi wiring-nya nol. |
| §28 Report & reproducibility | HTML laporan memenuhi §28.4 (tanpa JS/eksternal, escape pengguna). Manifest SHA-256 §28.5 hanya untuk ZIP SLR (T2-10). Paket laporan/hash laporan tidak ada. |
| §31 Lapisan pengujian | Unit (317 `#[test]`), integrasi (`e2e_pipeline.rs`, tanpa OpenAlex hidup), security regression, database, provider-mock, FFI (termasuk uji panic guard), dan perf-budget `#[ignore]` (bukan benchmark criterion) ada. **Belum:** framework property-based test (`proptest` tidak dipakai — invarian §31.3 diuji sebagai unit deterministik), golden-file test formal, dan benchmark benchmark ("Performance benchmark untuk beban representatif" §31.1.9 hanya terpenuhi sebagai budget kasar 30 detik). §16.4 mensyaratkan unit+integrasi+**properti**+regresi+benchmark — dua lapisan terakhir baru sebagian. |
| §35.4 Integrasi & FFI | Facade `res-core` konsisten untuk topic model, CA/PCA/MDS/MCA, afiliasi, disambiguasi, laporan, OpenAlex. **Belum:** objek UniFFI facade penuh (hanya **6** fungsi sinkron JSON, termasuk `res_topic_model_with_progress` + callback `ProgressListener` untuk topic model saja), `shutdown()`/cleanup listener §12, dan pembungkusan facade untuk modul Tier 1/2/3 lain (mayoritas hanya callable di crate masing-masing). Binding Kotlin ter-generate dan Android 16 KB + Windows check terbukti CI. |
| §36 Matriks edge case | Kategori utama (korpus kosong/satu dokumen, graf siklik/self-loop, semua-include/exclude, varians nol, Unicode) tercakup oleh 317 tes; tidak ada matriks traceability baris-per-baris §36 → nama tes, jadi cakupannya dinilai "luas tetapi tidak terbukti lengkap per baris". |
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

## 5. Penilaian ulang checklist rilis §44.3

Versi jujur hari ini (dibanding tabel ✅ di audit §8):

- ✅ Benar-benar terpenuhi: 36 modul dinilai satu per satu (dokumen ini), tidak ada stub,
  seluruh tes wajib lulus (317), workflow wajib hijau pada tag, audit lisensi, versi SQLite,
  migrasi teruji, invarian PRISMA, statistik meta, determinisme, cancellation, progress event
  (facade + FFI topic model), panic boundary FFI, Android 16 KB, Windows check, kontrak
  integrasi Issue #7/#9 (ditutup dengan bukti repo), dokumentasi & release notes tersedia.
- ⚠️ Parsial: "Audit keamanan selesai" (cakupan crate lulus; cache/backup/diagnostic belum),
  "Visualisasi diekspor dan diverifikasi" (ekspor+tes ✅, verifikasi visual legenda oleh
  manusia belum — sudah diakui), "Progress event teruji" (facade/FCC topic-model ✅; facade
  FFI penuh belum).
- ⚠️ Proses: "Tidak ada merge branch sesi aktif oleh agen" — dilanggar historis atas
  instruksi pengguna (diakui di audit §8); rilis ini tidak mengubah fakta itu.

## 6. Kesimpulan dan urutan perbaikan yang disarankan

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

Sampai butir 1–6 dikerjakan, jawaban jujur atas pertanyaan pengguna tetap: **belum semua
fitur master prompt selesai — 26/36 modul v1.0 tuntas, 10 sebagian, dan seluruh addendum
v1.1 belum dikerjakan.**
