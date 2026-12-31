# Security — Threat Model, Trust Boundaries, Mitigations

## Aset

- Data penelitian pengguna (record bibliografis, proyek, mapping anonimitas).
- Integritas hasil ilmiah (overwrite senyap = kerusakan aset).
- Kredensial pengguna (API key OpenAlex opsional).
- Ketersediaan aplikasi (DoS dari file/URL berbahaya).

## Batas kepercayaan

1. **Semua file impor tidak tepercaya** — CSV/TSV/RIS/BibTeX/XML/JSON/GML/
   Pajek/thesaurus/stopwords, apa pun ekstensinya. Isi diperiksa, ukuran dibatasi.
2. **Jaringan hanya ke OpenAlex** — host allowlist tetap
   `https://api.openalex.org`. Tidak ada fetch URL dari metadata impor.
3. **Database lokal** — file SQLite di disk pengguna; pembuka hanya path dari UI.
4. **FFI boundary** — input Kotlin/String/JSON dari Android diperlakukan sama
   tidak tepercayanya; panic boundary di `bibsna-ffi`.

## Aktor & abuse case → mitigasi → test

| Ancaman | Mitigasi | Test |
|---|---|---|
| XXE / XML bomb (GEXF, GraphML, PubMed XML) | Parser XML tertulis sendiri: tanpa resolusi entitas eksternal, entitas hanya 5 bawaan + numerik, tolak DOCTYPE, batas kedalaman/elemen/panjang teks dari `ResourceLimits` | `bibsna-ingest` security tests |
| SSRF | Base URL tetap allowlist; skema HTTPS wajib; redirect ke host lain ditolak (ureq agent tanpa follow lintas-host — konfigurasi `max_redirects` dengan validasi host tujuan di wrapper); tolak kredensial pada URL; batas ukuran & waktu respons | unit test validasi URL + loopback ditolak |
| CSV formula injection saat export | Sel `= + - @` (setelah spasi/tab pemicu Excel) di-escape prefix `'`; kebijakan pada `bibsna-render::csv_escape_cell` | render tests |
| Path traversal / penulisan sewenang | API tulis file mengambil path dari pemanggil UI; core tidak menerima path dari isi file impor; nama file export tidak diturunkan dari label node tanpa sanitasi pemanggil | code review + test nama |
| Secret leakage | API key hanya di header `Authorization: Bearer`; tidak di URL/cache/log/project export; pesan error menyensor; cache query menyimpan query kanonik tanpa key | grep CI secret scan; unit test cache key |
| Decompression / alokasi tak terbatas | Batas eksplisit setiap parser (file/record/field/node/edge/pagination/dimensi export), `checked_mul` pada estimasi memori facade | limits tests |
| Anonymization leakage | `Anonymizer` mengganti semua label; exporter menerima graph yang sudah dianonimkan; test memindaian seluruh output (label, description, atribut, url) untuk label asli | stats/render tests |
| Panic dari input | Tanpa `unwrap/expect` di jalur runtime; fuzz-smoke deterministik plus harness cargo-fuzz/libFuzzer coverage-guided pada workspace fuzz independen | ingest tests; `rust/fuzz` melalui job dispatch opt-in |
| Supply chain | `cargo-deny` menolak GPL/AGPL & crate terlarang (forceatlas2/openssl-sys/iced/gpui/egui/slint); `cargo-audit` di CI; versi eksplisit + `--locked` | CI gates |

## Paper pseudonymization and sharing boundary (kontrak 1.6.0)

`anonymize_papers_json` hanya melakukan structural pseudonymization pada author,
corresponding author, dan (opsional) affiliation. `author_map` serta
`affiliation_map` adalah private restoration data dan tidak boleh dimasukkan ke
export publik. `restore_papers_json` memakai map tersebut secara lokal; pseudonym
unknown tetap dipertahankan agar tidak terjadi kehilangan data diam-diam.

`anonymized_papers_for_sharing_json` adalah kebijakan lossy terpisah. Selain
pseudonymisasi, ia mengganti ID record dan menghapus title, abstract, identifier
sumber, raw metadata, URL, referensi, keyword, country, funding, dan metadata
lain yang berpotensi mengidentifikasi. Affiliation dihapus bila pseudonymisasi
affiliation tidak diminta. Year, language, citation count, dan source-database
label dapat tetap. Tidak ada private map dalam response sharing. Struktur korpus
dan metadata residual tetap dapat mengidentifikasi aktor, sehingga output tidak
perlu disebut anonymization sempurna; field yang dihapus tidak dapat dipulihkan.
Test FFI memeriksa absent-nya label asli dan map privat pada output sharing.

## RUSTSEC-2026-0459 (terverifikasi 2026-12-24)

Advisory resmi: `libsqlite3-sys` via C SQLite CVE-2026-119375 — SQLite
< 3.54.0 dapat mengembalikan memori page-cache tak terinisialisasi saat
membuka DB bersama sibling `-wal` dengan page size berbeda. Patched:
libsqlite3-sys ≥ 0.39.0 (SQLite 3.54.0) / 0.39.1 (3.54.1, bersama rusqlite
0.41). Proyek mematok **rusqlite 0.43.0** (libsqlite3-sys 0.40.x, SQLite
bundled ≥ 3.54.1) dan test `bibsna-db` menegaskan versi runtime ≥ 3.54.1;
CI `cargo audit` menjadi gate. Sumber: RustSec advisory database.

## TLS

ureq dengan feature `rustls` (ring, webpki-roots) — TLS berbasis Rust,
tanpa `openssl-sys` (Native TLS tidak diaktifkan). Root: webpki-roots.

## Privasi (privacy by default)

Nol telemetry, nol upload otomatis, nol remote logging, nol API key
hardcoded. OpenAlex hanya dipanggil atas tindakan eksplisit pengguna
(query/fetch). Cache lokal dapat dihapus pengguna via API DB
(`delete_project`, cache query terpisah dari secret).

## Risiko residual (dinyatakan jujur)

- Parser subset (GML/EndNote XML/dsb.) dapat menolak konstruksi sah tertentu
  dengan diagnostics — aman, tetapi cakupan bukan 100% spesifikasi ekor panjang.
- Rasterizer/PDF mandiri memakai font standar — tipografi terbatas.
- Anonimisasi label tidak menganonimkan struktur graf itu sendiri; aktor
  dapat teridentifikasi dari struktur (dinyatakan pada API anonymizer).
- Harness coverage-guided di `rust/fuzz` telah lulus build dan smoke 45 detik
  untuk ketiga target pada run `51621041221` (`1c311cf`). Ekspansi CSV,
  EndNote Tagged, PubMed XML, dan EndNote XML lulus pada dispatch
  `52008754175` (`18c1b4e`), dengan lockfile fuzz tidak berubah; job hanya
  berjalan pada dispatch opt-in. Fuzzing berkelanjutan tetap di luar cakupan v1.
- Benchmark ring 50k dan matrix enam dataset pada ADR-0015 mengukur wall-clock
  Louvain, bukan ketahanan parser atau pemakaian memori. Ring memiliki gate
  relatif awal; dua run matrix (`51625827104` / `51626056955`) serta dispatch
  `52125964389` mencatat correctness/determinism dan variasi lintas-run,
  tetapi bukan gate performa penuh. Viewport node-filter 50k/200k telah
  diverifikasi pada satu run `51627690723` (commit `d7d5bb5`), dan visible-edge/LOD pada dispatch
  `51631880946`/`51632524346` (head `b23cb4b`) dengan 36 samples/12 cases.
  Resource terinstrumentasi untuk workload graf/viewport/render/analysis/export/
  network-build serta cancellation path tersedia pada dispatch `52180584439`
  (39 measured samples/13 cases; sebelumnya `52173639358` 33/11,
  `52128595542` 24/8; lihat `docs/benchmarks/resource-graph-matrix.md`);
  operasi lain di luar
  workload skala, fixture nyata berskala, dan cakupan §26 lainnya tetap
  `not-started`; peta lengkap gap ada di
  `docs/benchmarks/section26-coverage.md`. Cancellation untuk permukaan
  analisis non-import/non-layout/non-Louvain (exact Brandes betweenness ring
  20k dan Leiden ring 50k) diverifikasi pada dispatch `52132673197`
  (head `29bfad7`, job `161204295591`) dengan 18 measured samples/6 cases;
  detail di `docs/benchmarks/analysis-cancellation-matrix.md`. Overhead
  boundary UniFFI JSON untuk payload besar terukur pada dispatch
  `52141760797` (head `0eccccd`, job `161232133360`) — 9 measured
  samples/3 cases, output boundary == output internal, tanpa perubahan
  kontrak/envelope; detail di `docs/benchmarks/ffi-transfer-matrix.md`.
  Cancellation untuk export besar VOSviewer `.map` 50k (jalur positions
  eksplisit dan jalur atribut `x`/`y`/`cluster`/`weight`) diverifikasi pada
  dispatch `52170829691` (head `c6af6c8`, job `161325527146`) dengan 18
  measured samples/6 cases; detail di
  `docs/benchmarks/export-cancellation-matrix.md`. Cancellation untuk
  bipartite projection (Raw/Cosine) diverifikasi pada dispatch
  `52231112628` (head `6e403fe`, job `161519065934`) dengan 18
  measured samples/6 cases; detail di
  `docs/benchmarks/bipartite-projection-cancellation-matrix.md`. Cancellation
  untuk KDE heatmap (jalur unit/explicit weights) diverifikasi pada
  dispatch `52239169873` (head `c978db9`, job `161545123540`) dengan
  18 measured samples/6 cases; detail di
  `docs/benchmarks/kde-cancellation-matrix.md`. Cancellation untuk render
  dokumen (SVG/PDF/PNG) diverifikasi pada dispatch `52242508545`
  (head `6e43b46`, job `161555700040`) dengan 27 measured samples/9 cases;
  detail di `docs/benchmarks/document-export-cancellation-matrix.md`. Bukti
  cancellation lintas-runner (ubuntu + windows-latest; delapan matrix pada
  dispatch `52245018838`, sembilan matrix termasuk ego pada dispatch
  `52253266332`, sepuluh matrix termasuk shortest path pada dispatch
  `53029359120`; diperluas 36/12 pada `53033491652`; sebelas matrix termasuk netgen pada `53035801139`) ada di
  `docs/benchmarks/windows-cancellation-matrix.md`. Resource usage
  process-level RIS import dicatat di `docs/benchmarks/resource-usage.md`;
  resource terinstrumentasi untuk ego network dan boundary cancellation
  OpenAlex OQL dicatat di `docs/benchmarks/resource-graph-matrix.md`
  (dispatch `52250960578`; CI tidak pernah memanggil OpenAlex live).
  Audit lisensi/atribusi fixture dan dataset real-graph tidak menyetujui atau
  mengganti dataset; lihat `docs/core-audit/license-and-attribution.md`.
