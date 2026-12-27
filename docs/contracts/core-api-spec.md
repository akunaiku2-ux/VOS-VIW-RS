# Core API Specification — baseline v0.1.0 / rilis v1.0.0 → kontrak branch v1.12.0

Versi kontrak pada branch ini: **1.12.0**. Tag `core-ready-v1.0.0` tetap menjadi
baseline rilis sebelumnya; ekstensi DPI (ADR-0018), viewport (ADR-0019),
export JSON netral (ADR-0020), OpenAlex facade/FFI (ADR-0011), paper-network
FFI (ADR-0022), manual CSV mapping (ADR-0023), paper anonymization (ADR-0024),
konfigurasi Rayon instance-local (ADR-0025), proyeksi bipartit facade/FFI
(ADR-0026), penulis VOSviewer `.map` facade/FFI (ADR-0027), review dedup
per pasangan (ADR-0028), kandidat audit dedup FFI (ADR-0029), dan layout
geometri/preset (ADR-0030) bersifat aditif dan belum merupakan tag rilis baru.
Baseline awal `core-contract-v0.1.0` tidak diubah semantiknya secara breaking;
perubahan dicatat di `CHANGELOG.md`.

## 1. Prinsip

- Bahasa: Rust, library in-process. AGENT-UI mengonsumsi core melalui facade
  `bibsna_core::BibSnaEngine` (desktop) atau `bibsna-ffi` (Android/UniFFI).
- Semua fungsi yang dapat gagal mengembalikan `Result<T, E>`; tidak ada panic
  pada jalur runtime.
- ID internal stabil (`String`) terpisah dari label tampilan.
- Pekerjaan berat menerima `CancellationToken` (model) + reporter progress
  `ProgressCallback`; hasil dibatalkan dibedakan (`CoreError::Cancelled` /
  `ModelError::Cancelled`) dari error lain.
- Algoritma stokastik menerima `seed: u64` eksplisit dan mencatatnya pada hasil.

## 2. Facade `BibSnaEngine` (bibsna-core)

```rust
pub struct EngineConfig {
    pub rayon_threads: Option<usize>,
    pub limits: ResourceLimits,
    pub android_mode: bool,
}

pub struct BibSnaEngine { /* effective config + optional instance pool */ }
impl BibSnaEngine {
    pub fn new() -> Self;                         // legacy global Rayon
    pub fn with_limits(limits: ResourceLimits) -> Self;
    pub fn with_config(config: EngineConfig) -> Result<Self, EngineConfigError>;
    pub fn config(&self) -> &EngineConfig;
    pub fn limits(&self) -> &ResourceLimits;
    pub fn version(&self) -> &'static str;
    pub fn contract_version(&self) -> &'static str;
    pub fn job_pool_size(&self) -> usize;
    pub fn run_in_pool<F, T>(&self, f: F) -> T;
    pub fn self_check(&self) -> SelfCheckReport;
    pub fn estimate_memory(&self, estimate: MemoryEstimateInput) -> MemoryEstimate;
}
```

`rayon_threads: None` mempertahankan behavior global Rayon legacy, kecuali
`android_mode = true` yang selalu membuat pool dedicated. Nilai eksplisit
diterima mulai dari 1; desktop dibatasi sampai 64 dan ditolak dengan
`EngineConfigError::ThreadCountExceeded` bila lebih. Android mode membatasi
pool sampai 4 worker; permintaan di atas batas tersebut di-cap, sedangkan
nol tetap ditolak. `job_pool_size()` melaporkan jumlah pool aktual, bukan
sekadar echo konfigurasi. `run_in_pool` menjalankan closure dan nested Rayon
operations dalam pool instance; betweenness yang memakai `par_iter` telah
dibungkus dengannya. Konstruksi pool tidak pernah memanggil `build_global`,
jadi engine lain tidak mengubah pool proses secara diam-diam.

## 3. Model (bibsna-model)

- `PaperRecord` — §7 master prompt: title, abstract, year, authors,
  affiliations, source, identifiers (doi/pmid/pmcid/openalex/scopus/wos/
  dimensions/lens + extra map), keywords (author/index), references mentah,
  citation count, language, countries, funding, url, source_database,
  import_timestamp, raw_metadata (JSON), corresponding_author.
  ID internal: `id: String` stabil, tidak diturunkan dari label baris.
- `Graph { nodes: Vec<GraphNode>, edges: Vec<GraphEdge>, directed: bool,
  name: Option<String>, metadata: Value }`
  - `GraphNode { id, label, attributes: BTreeMap<String, AttrValue> }`
  - `GraphEdge { source, target, weight, sign: Option<f64>, relation_type,
    directed: Option<bool>, timestamp: Option<String>, attributes }`
  - `AttrValue::{Text, Number, Bool}` — tipe dipertahankan, tidak dipaksa string.
- `Project`, `LayoutSnapshot` (posisi per node id + cluster opsional + seed),
  `ClusterResult` (assignment terurut + modularity), `MetricResult`
  (`value: Option<f64>` + status Defined/Undefined/Approximate/
  FailedToConverge — metrik tak terdefinisi tidak pernah menjadi angka palsu).
- `CancellationToken` (`Arc<AtomicBool>`; `cancel()`, `is_cancelled()`,
  `check() -> Result`).
- `ProgressEvent { job_id, stage, fraction (0.0..=1.0), message, processed,
  total, sequence }`.
- `ResourceLimits` — batas file/record/field/node/edge/XML/HTTP/pagination.

## 4. Ingestion (bibsna-ingest)

- Bibliografis: `parse_csv_bibliographic`, `parse_ris`, `parse_bibtex`,
  `parse_medline_nbib`, `parse_pubmed_xml`, `parse_endnote_xml`,
  `parse_endnote_tagged`, `parse_openalex_work` (JSON satu work),
  `parse_openalex_page` (halaman API). Semua mengembalikan
  `(Vec<PaperRecord>, ImportReport)` atau `IngestError` terstruktur.
- Parser BibTeX memeriksa token setiap 4096 karakter, termasuk selama
  koleksi karakter awal sebelum scanning; MEDLINE NBIB dan EndNote Tagged
  setiap 512 baris, sedangkan RIS setiap 256 baris. Progress
  intermediate memakai job `import-bibtex`, `import-medline`,
  `import-endnote-tagged`, atau `import-ris`, fraction `0.0..=1.0`, serta
  processed/total input. Pemindaian blok MEDLINE memakai stage `scan`; parsing
  record dan event akhir tetap stage `import`, sehingga fraction monoton dalam
  setiap stage. Event akhir memakai fraction `1.0` dan pesan `done`.
  Token diperiksa sebelum dan sesudah progress callback, sehingga callback
  dapat meminta cancellation pada batas intermediate maupun akhir. Signature
  parser/facade/FFI dan envelope legacy tetap tidak berubah.
- `ImportReport { rows_read, records_valid, records_rejected,
  records_with_warnings, unknown_fields (ColumnMappingSuggestion[]),
  failed_rows, encoding, delimiter, duration_ms, file_size_bytes, errors }`.
- CSV: registry alias Scopus/WoS/Dimensions/Lens/OpenAlex; deteksi delimiter
  (`,` `;` `\t` `|`); UTF-8 + BOM; field dikutip/embedded newline. Kolom tak
  dikenal → `ColumnMappingSuggestion { raw_column, candidate_field, score }`,
  tidak dibuang diam-diam.
- Kontrak aditif `1.6.0` (ADR-0023) menambahkan
  `CsvColumnMapping { column, field }`,
  `parse_csv_bibliographic_with_mapping`,
  `BibSnaEngine::import_papers_with_mapping`, dan
  `BibSnaEngine::preview_csv_import`. Kolom yang tidak disebut tetap memakai
  alias otomatis; `field = null` sengaja mengabaikan kolom. Mapping JSON dapat
  disimpan konsumen sebagai preset untuk impor berikutnya, tetapi penyimpanan
  preset dalam project database belum diklaim.
- FFI aditif `preview_csv_import_json` dan `import_papers_mapped_json` beserta
  varian `*_cancellable` menerima array
  `[{"column":"Raw","field":"title"}]` atau object `{"Raw":"title"}`.
  `null`/mapping hilang pada preview berarti alias otomatis. Preview
  mengembalikan `headers`, resolved `mapping`, `papers`, `report`, dan
  `preview_count`; maksimal 1000 record preview, sedangkan `report`
  mendeskripsikan impor lengkap. Import mapped memakai envelope legacy
  `paper_count`/`papers`/`report`. Source/target unknown, duplikat, header
  ambigu, dan target kanonik ganda ditolak dengan error terstruktur.
- Normalisasi ID: DOI lowercase tanpa prefix URL; PMID digit; PMCID prefix;
  OpenAlex ID tanpa `https://openalex.org/`. Judul asli disimpan; kunci
  perbandingan ternormalisasi terpisah.
- Dedup: `deduplicate(records, &DedupConfig, token, progress)` — tahap
  DOI → PMID/PMCID/OpenAlex → judul+taun persis → fuzzy Jaro-Winkler
  (default 0.92, dapat dikonfigurasi) + sinyal author/year; blocking per
  surname+year±1 & token judul. `RecordFusion` + `DedupAuditEntry`
  (id A/B, skor, strategi, konflik, keputusan) + export CSV audit.
- Kontrak aditif `1.10.0` (ADR-0028) menambahkan `DedupDecision`,
  `DedupPairDecision`, `DedupReviewedAuditEntry`, `DedupReviewOutcome`,
  `deduplicate_with_decisions`, dan facade
  `deduplicate_papers_with_decisions`. Input adalah records asli, candidate
  audit, `DedupConfig`, dan keputusan per pasangan (`merge`/`split`/`defer`).
  Candidate direkonstruksi dengan config yang sama agar indeks record tetap
  tersedia walau ID stabil berulang; `audit_index` opsional dipakai untuk
  mengatasi ambiguitas tersebut. Hanya `merge` yang digabung; keputusan yang
  hilang menjadi `defer`; kontradiksi transitive ditolak. Tipe dan envelope
  legacy tidak berubah.
- Kontrak aditif `1.11.0` (ADR-0029) menambahkan FFI
  `deduplicate_candidates_json(papers_json, config_json?)` dan varian
  `*_cancellable`. Method menjalankan kandidat dedup CORE dengan parser dan
  `DedupConfig` yang sama dengan review, lalu mengembalikan envelope aditif
  `{"audit": [DedupAuditEntry...]}` tanpa `papers` atau envelope legacy baru.
  Urutan array adalah urutan kandidat yang dipakai review; indeks array dapat
  dipakai sebagai `audit_index` ketika stable ID berulang. API dan schema
  legacy tetap tidak berubah.
- OpenAlex: `OpenAlexClient::new(config)` (base `https://api.openalex.org`
  allowlist tetap; SSRF: hanya host itu, HTTPS, redirect tidak diikuti ke
  host lain, batas ukuran respons). Metode:
  `search_works` (cursor pagination, `per_page ≤ 100`, batas record,
  retry/backoff 429 terbatas, cancellation antarhalaman),
  `validate_oql` (GET `/query/oql/{q}`), `execute_oql` (POST `/` body
  `{"oql": ...}`), `fetch_work_by_id`. API key opsional via header
  `Authorization: Bearer` (tidak pernah di URL/log/export). Hasil parsial
  (`meta.timed_out`) ditandai `partial=true`, bukan sukses penuh.
  Rekonstruksi abstrak dari `abstract_inverted_index` berdasarkan posisi.
- Facade aditif kontrak `1.4.0` menyediakan `BibSnaEngine::validate_oql`,
  `execute_oql`, dan `search_works`. Kunci API opsional diterima eksplisit per
  panggilan sebagai `api_key: Option<&str>` dari UI; client bersifat short-lived,
  engine tidak menyimpan key, dan key hanya dikirim melalui header
  `Authorization`. `execute_oql` memancarkan progress pada boundary request;
  `search_works` memancarkan progress setelah setiap halaman dan memeriksa
  cancellation antarhalaman. Batas record, halaman, dan byte respons memakai
  `ResourceLimits` engine.
- SNA: `parse_edge_list_csv`, `parse_node_list_csv` (mapping kolom manual
  opsional), `parse_gml`, `parse_pajek_net`, `parse_gexf`, `parse_graphml`,
  `parse_vosviewer_json`, `parse_vosviewer_map`. Parser XML internal aman
  (tanpa XXE/entity expansion; batas kedalaman/elemen/ukuran).
- Semua parser memeriksa `ResourceLimits` sebelum alokasi besar.

## 5. NLP (bibsna-nlp)

- `tokenize` (Unicode, hyphen & apostrophe policy terdokumentasi),
  stopwords bawaan EN/ID + custom, `extract_ngrams` (1–4, binary/full),
  `extract_terms` dari title+abstract.
- Relevansi: skor divergensi KL distribusi ko-okurensi (normalisasi &
  tie-break terdokumentasi di algorithms.md); fallback TF-IDF untuk korpus
  < 20 dokumen; fraksi terpilih default 0.6 (konfigurabel).
- Thesaurus: `parse_thesaurus` (TSV/CSV `label \t replace by`), deteksi
  duplikat/konflik/sirkular, `apply_thesaurus` dengan preview (mapping
  diterapkan pada salinan, tidak mengubah input).

## 6. Network generation (bibsna-netgen)

`NetworkGenerator` membangun dari `&[PaperRecord]`:

- Co-authorship (authors/organizations/countries), co-occurrence
  (author/index/all keywords, NLP terms), citation, bibliographic coupling,
  co-citation (references/sources/authors).
- `CountingMethod::{Full, Fractional}` per unit analisis (rumus di
  algorithms.md). Normalisasi: `WeightNormalization::{None,
  AssociationStrength, Fractionalization}`.
- Fuzzy cited-reference matching: parsing komponen referensi (author pertama,
  tahun, source, volume, first page, DOI, title prefix), blocking, skor,
  kandidat terurut, laporan konflik.
- Proyeksi bipartit: raw / Jaccard / cosine.
- Filter berurutan terdokumentasi: min occurrences/documents/citations,
  top-k, largest component only, remove isolated. Parameter tersimpan pada
  hasil (`BuiltNetwork { graph, parameters, diagnostics }`).

### Proyeksi bipartit facade/FFI (kontrak 1.8.0)

`BibSnaEngine::bipartite_projection(edges, mode, token)` menerima
`&[BipartiteEdge]` dan `ProjectionMode::{Raw, Jaccard, Cosine}`, lalu
mengembalikan `Graph` undirected. Varian
`bipartite_projection_with_progress` menambahkan `&Option<ProgressCallback>`
dan menerbitkan progress boundary `0.0`/`1.0` pada job `network`, stage
`bipartite-projection`; tidak ada klaim event per pasangan node.

Untuk setiap entity sisi-left `a`, input direduksi menjadi map `M_a` dari
entity sisi-right ke bobot `w_a(r)`. Duplikat pasangan `(left,right)` dijumlahkan.
Node output hanya entity left, diurutkan berdasarkan ID (`BTreeMap`), dan setiap
node memiliki atribut numerik `bipartite_degree` berupa jumlah kunci right
distinct. Untuk pasangan `a,b`:

- `Raw`: \(w_{ab}=\sum_{r\in M_a\cap M_b} w_a(r)w_b(r)\).
- `Jaccard`: \(w_{ab}=|M_a\cap M_b|/|M_a\cup M_b|\); bobot tidak ikut
  menentukan similaritas, tetapi input tetap harus finite. Union kosong
  menghasilkan `0`.
- `Cosine`: \(w_{ab}=\frac{\sum_r w_a(r)w_b(r)}
  {\sqrt{\sum_r w_a(r)^2}\sqrt{\sum_r w_b(r)^2}}\). Jika salah satu norm
  nol, hasilnya `0`.

Hanya pasangan dengan bobot akhir **lebih dari nol** yang menjadi edge output;
edge dengan bobot nol/negatif tidak ditambahkan. Bobot input NaN/infinite
ditolak sebagai error terstruktur. Graph kosong menghasilkan `Graph` tanpa
node/edge; token yang sudah cancelled tetap menghasilkan `Cancelled`, termasuk
untuk input kosong. `bipartite_projection` legacy di `bibsna-netgen` tetap ada
sebagai wrapper fresh-token; varian cancellable menambahkan checkpoint selama
agregasi dan perhitungan pasangan.

Facade memeriksa `max_records` untuk jumlah edge input, `max_nodes` untuk
entity left unik sebelum projection, `max_field_chars` untuk setiap ID
left/right, dan `max_edges` untuk jumlah edge pada graph hasil setelah
projection. Batas ini tidak mengubah atau memotong input/hasil secara diam-diam;
duplikat edge input tetap dapat menghasilkan graph yang lebih kecil.

## 7. Algoritma (bibsna-algo) — ringkasan kontrak

Layout: `vos_layout`, `force_atlas2` (Barnes-Hut opsional), `fruchterman_reingold`,
`circular_layout`, `radial_layout` (ego), transformasi `rotate/flip/normalize`.
Semua: seed eksplisit, cancellation, progress, deterministik pada lingkungan
yang sama (batas lintas-platform di algorithms.md).

Komunitas: `louvain` (modularity/CPM), `leiden` (local-move + refinement
pemutusan cluster + agregasi; post-processing dinyatakan eksplisit),
`modularity`, kualitas cluster. Small-cluster merge adalah post-processing
terpisah yang tidak disebut hasil Leiden murni.

Metrik: graph-level (density, avg degree/strength, WCC/SCC, diameter &
APL exact/sampling berlabel, transitivity, reciprocity, assortativity),
node-level (degree/strength, closeness WF, harmonic, betweenness exact
Brandes + approximate sampling deterministik, PageRank, eigenvector,
k-core, clustering lokal, structural holes Burt), `ego_network`,
`shortest_path` (BFS/Dijkstra; konversi strength→distance hanya eksplisit).

Facade aditif kontrak `1.3.0` menyediakan `BibSnaEngine::ego_network` dan
`BibSnaEngine::shortest_path`. Ego network adalah induced subgraph dalam radius
`max_hops`; directed graph mengikuti edge outgoing, sedangkan undirected graph
mengikuti kedua arah. Shortest path memakai BFS untuk hop dan Dijkstra untuk
cost non-negatif, dengan predecessor indeks terkecil sebagai tie-break. Target
yang disconnected dikembalikan sebagai `reachable=false`, path kosong, dan distance
`null`; unknown node adalah `CoreError::InvalidInput`. Traversal memeriksa token
per node dan mengeluarkan progress melalui `ProgressCallback`.

### Layout geometri dan preset aditif kontrak `1.12.0` (ADR-0030)

`BibSnaEngine::layout_graph` menerima `LayoutRequest` adjacently tagged JSON,
misalnya `{"layout":"circular","parameters":{...}}`,
`{"layout":"radial","parameters":{...}}`, atau
`{"layout":"auto","parameters":{...}}`. Request eksplisit juga tersedia untuk
VOS, ForceAtlas2, dan Fruchterman–Reingold. Parameter yang hilang memakai
default serde; parameter yang diberikan divalidasi. Request `{}` ditolak karena
field `layout` wajib; gunakan `{"layout":"auto","parameters":{}}` untuk semua
default. `LayoutOutcome` memuat
`selected_preset`, `selection_reason` (hanya untuk auto), `layout`, dan
`alter_alter_edges`. API `AnalyzeOptions`/`LayoutKind` legacy dan envelope
analisis tidak berubah.

Circular mendukung index/degree/label/custom-attribute ordering dan
cluster grouping. Radial mendukung selected center, max hops, cluster-aware
ordering, collision spacing, dan display-only alter–alter edges. Node
disconnected/terpotong tidak dihilangkan. Progress BFS melaporkan node yang
benar-benar diproses; pada `max_hops` atau komponen disconnected, stage BFS
boleh berhenti di bawah 100%, sedangkan stage positioning mencakup seluruh node
hingga 100%. Transformasi rotate/flip/normalize tersedia di `bibsna-algo`
beserta varian cancellable. Auto-select memberikan
alasan dan dapat dioverride; preset bukan jaminan kualitas universal.

FFI aditif `layout_graph_json(graph_json, request_json)` dan varian
`layout_graph_json_cancellable` mengembalikan `LayoutOutcome` sebagai JSON.
Invalid request/parameter/limit dipetakan ke `InvalidInput`; cancellation tetap
`Cancelled`. Konsumsi Android/UI dan verifikasi perangkat tidak diklaim oleh
perubahan CORE ini.

## 8. Statistik (bibsna-stats)

`overview`, `annual_production`, `growth_rate`, `average_citations_per_year`,
`top_entities`, `h_index/g_index/m_index` (dengan status bila tahun aktif
tidak diketahui), `bradford_zones`, `lotka_law` (eksponen + KS diagnostic),
`thematic_map` (centrality/density + kuadran), `time_slices`,
`kleinberg_bursts` (model 2-state terdokumentasi), dan structural
pseudonymization untuk author/affiliation (`Author_001…`,
`Affiliation_001…`). Mapping asli→pseudonim adalah data privat untuk restorasi
dan tidak boleh ikut dalam export publik.

Kontrak aditif `1.6.0` (ADR-0024) mengekspos
`BibSnaEngine::anonymize_papers`, `restore_papers`, dan
`anonymized_papers_for_sharing` beserta varian FFI JSON/cancellable. Facade
Rust juga menyediakan `anonymize_papers_with_progress`,
`restore_papers_with_progress`, dan
`anonymized_papers_for_sharing_with_progress`; varian tersebut menerbitkan
progress boundary `0.0`/`1.0`, sementara primitive memeriksa cancellation per
record. Boundary FFI sinkron tidak men-retain UI progress listener.
`anonymize_papers_json` mengembalikan `papers`, `author_map`, dan
`affiliation_map`; dua map terakhir bersifat privat. `restore_papers_json`
mengembalikan `{"papers": [...]}` dan hanya memulihkan field yang ditangani
structural pseudonymizer. `anonymized_papers_for_sharing_json` adalah export
lossy yang hanya mengembalikan `{"papers": [...]}` tanpa map privat; restorasi
memeriksa token per record. ID menjadi
`Paper_001…`, author/affiliation di-pseudonimkan (affiliation dihapus bila tidak
diminta), sedangkan title, abstract, identifier sumber, raw metadata, URL,
referensi, keyword, country, funding, dan metadata lain yang berpotensi
mengidentifikasi dihapus. Year, language, citation count, dan source-database
label dapat tetap untuk penggunaan bibliometrik. Struktur korpus dan metadata
residual tetap dapat mengidentifikasi aktor; tidak ada klaim anonymization
sempurna. Field yang dihapus oleh kebijakan sharing tidak dapat dipulihkan.

Facade aditif kontrak `1.3.0` juga mengekspos `callon_themes`, `detect_bursts`,
`trend_topics`, dan `leiden`. Ketiga operasi statistik memeriksa token sebelum
dan sesudah primitive serta memancarkan progress boundary; primitive statistik
yang synchronous tidak diklaim memiliki checkpoint di dalam loop. Leiden
memeriksa token pada setiap node local-moving dan pass, dengan progress per
level/pass melalui `ProgressCallback`. Signature `leiden` lama tetap tersedia;
`leiden_with_progress` adalah entry point aditif pada `bibsna-algo`.

## 9. Rendering & export (bibsna-render)

- `place_labels` (collision bbox + spatial hash; melaporkan ditempatkan vs
  disembunyikan — tidak mengklaim nol overlap untuk label tersembunyi).
- `density_heatmap` (KDE Gaussian separable, grid parameter).
- Palettes: Viridis/Plasma/Turbo/GreenYellowRed/Okabe-Ito (interpolasi stop
  warna terdokumentasi).
- Export graf: `export_graph` untuk GEXF/GraphML/GML/Pajek/edge CSV/VOS JSON,
  serta API aditif `export_vosviewer_map`,
  `export_vosviewer_map_with_layout`, dan `export_vosviewer_map_cancellable`
  untuk VOSviewer `.map`. Rendering tersedia melalui `export_svg`, `export_pdf`
  (vektor mandiri), dan `export_png` (rasterizer perangkat lunak + encoder PNG
  mandiri; DPI mengubah dimensi piksel). Ekspor CSV lainnya memakai escaping
  formula-injection eksplisit.
- Kontrak `.map` (ADR-0027) menulis header `id`, `label`, `x`, `y`, `cluster`,
  `weight`, lalu atribut custom terurut. Posisi/klaster opsional harus selaras
  dengan `graph.nodes`; bobot yang hilang dihitung dari kekuatan insiden.
  Format ini menyimpan **item, bukan link**: edge tetap memerlukan VOS JSON atau
  Pajek `.net`. Nilai non-finite, array layout tidak selaras, ID kosong, header
  ambigu, dan tab/newline pada teks ditolak sebagai error terstruktur, bukan
  diubah diam-diam. API facade aditif memeriksa limit engine, cancellation,
  dan progress boundary; konsumsi UI tetap terpisah.
- `render_png_with_dpi(..., options, dpi)` adalah API aditif untuk export PNG
  beresolusi eksplisit. `options.width` dan `options.height` adalah logical
  pixel pada 96 DPI; keluaran diskalakan dengan `dpi / 96` dan chunk PNG
  `pHYs` mencatat resolusi dalam pixels-per-metre. `render_png` legacy tetap
  mempertahankan signature, dimensi, dan tanpa chunk `pHYs`.
- `BibSnaEngine::render_map_with_dpi(..., format, dpi)` menyediakan akses
  aditif melalui facade; saat ini hanya `MapFormat::Png` yang menerima DPI.
  SVG/PDF tetap vektor dan tidak disamarkan sebagai raster DPI.
- FFI aditif `FfiEngine::render_map_png_dpi(graph_json, positions_json,
  clusters_json, dpi)` dan varian `render_map_png_dpi_cancellable` mengembalikan
  owned `Vec<u8>` PNG (Kotlin `ByteArray` pada UniFFI 0.32.2). Cluster bersifat
  optional JSON array; `None` berarti semua node memakai cluster default yang
  sama. Method memakai default `PngOptions`, output maksimal 64 MiB, dan varian
  cancellable memeriksa token sebelum/sesudah render. API legacy dan envelope
  tidak berubah. Detail dan batas ada di ADR-0021.

### 9.1 Format JSON netral untuk konsumen eksternal (termasuk AGENT-RESEARCH)

Konsumen netral (termasuk workspace `research/` milik AGENT-RESEARCH)
membaca export core **tanpa dependensi ke crate Rust core**. Semua dokumen
di bawah adalah JSON UTF-8; nama kunci persis nama field Rust (`snake_case`
serde), kecuali alias netral yang secara eksplisit didokumentasikan
(`raw_references`); urutan array objek mengikuti urutan node/record sumber;
map selalu berurutan kunci menaik. Versi kontrak dibaca dari `contract_version()`
(`"1.12.0"` pada branch ini) — dokumen JSON tidak membawa field versi sendiri,
jadi pin konsumen adalah pasangan (format, contract_version). Skema JSON legacy
tetap kompatibel dengan baseline `core-ready-v1.0.0`; ekstensi DPI dan export
netral tidak mengubah envelope yang sudah dibekukan. Test pengunci skema
(`paper_json_schema_is_stable` di `bibsna-core`, `analysis_json_schema_is_stable`
dan `corpus_statistics_json_schema_is_stable` di `bibsna-ffi`), beserta test
export aditif pada ADR-0020, mengunci nama/bentuk kunci utamanya.

**Paper-list** — envelope FFI `import_papers_summary_json`:
`{"paper_count": int, "papers": [paper, ...], "report": {...}}`.
Setiap `paper` selalu memuat **semua** field `PaperRecord` berikut —
field tak dikenal bernilai `null`, vektor `[]`, map `{}`:

`id` (string), `title`, `abstract_text`, `publication_year` (int|null),
`publication_date`, `document_type`, `authors` [string], `affiliations`
[string], `corresponding_author`, `source`, `publisher`, `volume`, `issue`,
`pages`, `doi`, `issn`, `isbn`, `pmid`, `pmcid`, `openalex_id`, `scopus_eid`,
`wos_id`, `dimensions_id`, `lens_id`, `extra_identifiers` {string: string},
`author_keywords` [string], `index_keywords` [string], `references`
[string mentah apa adanya], `cited_by_count` (int|null), `language`,
`countries` [string], `funding` [string], `url`, `source_database`
(string, bisa `""`), `import_timestamp`, `raw_metadata` (JSON arbitrer|null).
`report`: `rows_read`, `records_valid`, `records_rejected`,
`records_with_warnings`, `unknown_fields`, `failed_rows`, `encoding`,
`delimiter` (string|null), `duration_ms`, `file_size_bytes`, `errors`
[string], `warnings` [string].

**`papers.json` — file netral aditif (ADR-0020)** —
`BibSnaEngine::export_papers_json` dan `FfiEngine::papers_json` menerima
`PaperRecord[]` dan mengembalikan array JSON UTF-8 yang siap ditulis sebagai
`papers.json`. Ini **bukan** envelope paper-list: tidak ada `paper_count` atau
`report`. Urutan record sama dengan input. Setiap objek memuat semua field
`PaperRecord` pada daftar di atas, termasuk `issn`, ditambah
`raw_references`. `raw_references` adalah array string yang identik dengan
`references`; keduanya menyimpan string mentah dari sumber, bukan ID paper
lokal yang sudah diresolusi. Envelope legacy `import_papers_summary_json` dan
varian cancellable-nya tetap memakai serialisasi `PaperRecord` asli dan tidak
menambahkan `raw_references`. Contoh dua record yang diverifikasi terhadap
exporter core dan FFI tersedia di
`rust/crates/bibsna-core/tests/fixtures/papers.json`.

Pemetaan ke DTO netral research adalah tanggung jawab adapter, bukan perubahan
schema core:

| `papers.json` core | DTO research | Catatan |
|---|---|---|
| `id`, `doi`, `authors`, `source` | field dengan nama sama | Nilai `null` tetap `null` bila tidak diketahui. |
| `publication_year` | `year` | Adapter membaca field core, bukan mengubah field core. |
| `abstract_text` | `abstract` | Field Rust DTO research adalah `abstract_text`, tetapi serialisasi JSON DTO memakai kunci `abstract`; core tidak menambahkan alias `abstract`. |
| `title` | `title` | `ResearchPaper.title` wajib non-null; record dengan title `null` harus ditolak atau ditangani eksplisit, bukan diganti string kosong. |
| `references` / `raw_references` | `ResearchPaper.references` | String mentah tidak dapat langsung dianggap ID lokal. Adapter harus menyelesaikan/memetakan referensi; tanpa resolusi, field research tetap kosong dan kehilangan data harus dilaporkan. |

Tidak ada perubahan pada `research/**`; konsumsi aktual oleh AGENT-RESEARCH
belum diklaim sampai adapter dan test integrasi diverifikasi pada sisi research.

**`network_snapshot.json` — file netral aditif (ADR-0020)** —
`BibSnaEngine::network_snapshot` membuat snapshot dari graph, `AnalysisBundle`,
`AnalyzeOptions`, dan konfigurasi jaringan opsional.
`BibSnaEngine::export_network_snapshot_json` serta
`FfiEngine::network_snapshot_json(graph_json, positions_json, clusters_json,
parameters_json)` memvalidasi dan mengembalikan dokumen lengkap. Input FFI
`positions_json` adalah `[[x, y], ...]` dan `clusters_json` adalah `[cluster,
...]`; keduanya dalam urutan `graph.nodes`. `parameters_json` menggunakan skema
`SnapshotParameters` di bawah. Output adalah satu dokumen JSON, bukan envelope
analisis legacy.

Contoh lengkap berikut valid dan dapat dibaca dengan
`NetworkSnapshot::from_json`:

```json
{
  "graph": {
    "nodes": [
      {"id": "a", "label": "A"},
      {"id": "b", "label": "B"}
    ],
    "edges": [
      {"source": "a", "target": "b", "weight": 1.0}
    ],
    "directed": false
  },
  "layout": {
    "algorithm": "vos",
    "seed": 42,
    "nodes": [
      {"id": "a", "x": 0.0, "y": 1.0},
      {"id": "b", "x": 2.0, "y": 3.0}
    ],
    "clusters": [
      {"id": "a", "cluster": 0},
      {"id": "b", "cluster": 0}
    ]
  },
  "node_id_to_cluster_id": {"a": 0, "b": 0},
  "parameters": {
    "seed": 42,
    "layout": "vos",
    "resolution": 1.0,
    "betweenness_exact": true,
    "network": null
  },
  "seed": 42
}
```

Kunci dan aturan dokumen:

- `graph` adalah serialisasi `Graph` (bukan VOSviewer JSON). `layout` adalah
  serialisasi `LayoutSnapshot`; `layout.nodes` berisi `{id,x,y}` dan
  `layout.clusters` berisi `{id,cluster}`. Keduanya wajib memiliki panjang yang
  sama dengan `graph.nodes` dan urutan ID yang sama persis dengan graph.
- `node_id_to_cluster_id` adalah map `BTreeMap` dengan kunci node ID terurut
  menaik. Isi map harus sama dengan `layout.clusters` dan mencakup setiap node
  tepat satu kali. Nama kunci yang dibekukan adalah
  `node_id_to_cluster_id` (bukan `node_id_to_cluster`).
- `seed` di level dokumen, `layout.seed`, dan `parameters.seed` harus sama.
  `parameters.layout` hanya `vos`, `force_atlas2`, atau
  `fruchterman_reingold` dan harus sama dengan `layout.algorithm`.
  `parameters.resolution` harus finite dan lebih besar dari nol;
  `betweenness_exact` adalah boolean.
- `parameters.network` adalah `null` bila graph tidak dibangun melalui
  `bibsna-netgen`; bila ada, berisi `NetworkBuildConfig` dengan field
  `counting`, `normalization`, `min_occurrences`, `min_documents`,
  `min_citations`, `top_k_nodes`, `largest_component_only`,
  `remove_isolated_nodes`, dan `seed`. Enum memakai spelling serde yang sudah
  ada (`Full`, `Fractional`, `None`, `AssociationStrength`,
  `Fractionalization`). `network.seed` untuk konstruksi graph boleh berbeda dari
  seed analisis; keduanya tidak disamakan secara diam-diam.
- Posisi harus finite. Graph, ID node, endpoint edge, weight, duplikasi,
  konsistensi map, dan semua panjang array divalidasi sebelum export. ID node
  snapshot harus non-empty; string yang hanya berisi whitespace juga ditolak.
  Pemeriksaan ini hanya menginspeksi ID dan tidak mengubah atau mem-trim nilai;
  aturan `Graph::validate` dan API legacy tetap dipertahankan. Dokumen tidak
  membawa field versi; pin pada (`network_snapshot.json`,
  `contract_version() == "1.4.0"`).

Pada FFI, JSON malformed atau panjang array yang tidak cocok mengembalikan
`FfiError::InvalidInput` dengan konteks field/panjang. Metadata snapshot yang
tidak konsisten juga `InvalidInput`; kegagalan serialisasi internal memakai
`Internal`, dan panic pada boundary memakai `Panic`. Error bukan dokumen JSON.
`NetworkSnapshot::from_json` pada Rust memvalidasi kembali semantik dokumen
setelah deserialisasi.

**Analysis bundle** — `analyze_graph_json`:
`{"metrics": {...}, "communities": {...}, "layout": {...},
"degree": [int], "pagerank": [float], "betweenness": [float],
"closeness": [float]}` — array per-node sejajar urutan node graf input.

- `metrics`: `node_count`, `edge_count`, `directed` (bool),
  `weakly_connected_components`, `strongly_connected_components` (int),
  `path_metrics_approximate` (bool), dan objek `MetricResult` untuk
  `density`, `average_degree`, `average_strength`, `largest_wcc_ratio`,
  `diameter`, `average_path_length`, `transitivity`, `reciprocity`,
  `degree_assortativity`. Pada wire JSON FFI setiap metrik berbentuk
  `{"value": float|null, "status": str, "note": str|null}` — tanpa kunci
  `name`, dan `note` selalu hadir (`null` bila kosong) — dengan `status`
  persis salah satu dari `"defined"`, `"undefined"`, `"approximate"`,
  `"failedtoconverge"`. Ejaan lowercase ini adalah skema JSON v1.0.0 yang
  dibekukan. `value` adalah `null` bila undefined — jangan pernah membaca
  null sebagai 0. (Serialisasi langsung struct Rust `MetricResult` di
  dalam crate memakai tambahan kunci `name` dan status PascalCase;
  konsumen JSON membaca envelope FFI di subsection ini, bukan itu.)
- `communities`: `{"assignment": [int sejajar node], "count": int,
  "modularity": float}` (envelope FFI tidak memuat `iterations`).
- `layout`: `{"positions": [[x, y], ...], "iterations_run": int,
  "energy": float, "converged": bool}`.

**Corpus statistics** — `corpus_statistics_json`:
`{"indices": {"publications", "total_citations", "h_index", "g_index",
"m_index", "first_year", "last_year", "years_active"},
"bradford": {...}|null, "lotka": {...}|null, "author_count": int,
"source_count": int, "year_range": [min, max]|null}`.
`bradford`: `ranked_sources`, `zones`, `core_sources`,
`multiplier` (float|null), `unknown_source_articles`. `lotka`:
`exponent`, `entries`, `author_count`. Null berarti tidak terdefinisi
untuk korpus tersebut, bukan nol.

**Ego/path FFI** — `ego_network_json(graph_json, seed_id, max_hops)` mengembalikan
`{"nodes": [{"index", "id", "label", "hops"}], "edges": [{"source", "target"}],
"directed": bool}`. `shortest_path_json(graph_json, source_id, target_id, weighted)`
mengembalikan `source`, `target`, `reachable`, `weighted`, `distance`, `hops`,
`path` (indeks), dan `node_ids`. Varian `*_cancellable` menerima token di akhir
signature dan memiliki envelope yang sama.

**Statistics/Leiden FFI** — `callon_themes_json(graph_json, assignment_json)`
mengembalikan array `ThemeMetrics` (`cluster`, `terms`, `centrality`, `density`,
`quadrant`). `detect_bursts_json(years_json, counts_json, scale, gamma)`
mengembalikan array `Burst`; `trend_topics_json(term_years_json, corpus_end_year,
top_n, min_total)` mengembalikan array `TrendTopic`. Input term years berbentuk
`[[term, [year, ...]], ...]`. `leiden_json(graph_json, resolution, seed)`
mengembalikan `{"assignment": [int], "count": int, "modularity": float,
"iterations": int}`. Semua method memiliki varian `*_cancellable`; error tetap
`FfiError`, bukan dokumen JSON error. Boundary sinkron FFI tidak memiliki
retained UI progress listener.

**OpenAlex FFI** — `validate_oql_json(query, api_key)` mengembalikan verdict
sebagai JSON string. `execute_oql_json(query, per_page, cursor, api_key)` dan
`search_works_json(search, filter, per_page, max_records, api_key)` mengembalikan
`{"records": [paper, ...], "partial": bool, "pages_fetched": int,
"total_count": int|null}`. Setiap method memiliki varian `*_cancellable` dengan
token di akhir signature dan envelope yang sama. `api_key` adalah `string|null`
yang dikirim eksplisit oleh UI per panggilan; core/FFI tidak menyimpannya di
engine, tidak menuliskannya ke URL/log/export, dan hanya memakainya sebagai
header `Authorization: Bearer`. Boundary sinkron tidak memiliki retained UI
progress listener; `ProgressCallback` tetap tersedia pada facade Rust.

**Manual CSV mapping FFI (kontrak `1.6.0`)** —
`preview_csv_import_json(content, source_database, mapping_json?, max_preview_rows)`
mengembalikan objek `CsvImportPreview`:
`{"headers": [string], "mapping": [{"column", "field"}], "papers": [paper],
"report": {...}, "preview_count": int}`. `mapping_json` berbentuk array entry
atau object source-column; `null` berarti alias otomatis. Field mapping `null`
berarti kolom diabaikan. Preview maksimal 1000 record; `report.records_valid`
mengacu pada impor lengkap. `import_papers_mapped_json(content, source_database,
mapping_json)` mengembalikan envelope `paper_count`/`papers`/`report` yang sama
dengan method impor legacy. Kedua method memiliki varian `*_cancellable` dengan
token di akhir signature. Mapping preset adalah JSON yang dapat disimpan lokal;
tidak ada klaim preset tersimpan otomatis di database.

**Paper anonymization FFI (kontrak `1.6.0`)** —
`anonymize_papers_json(papers_json, anonymize_affiliations)` mengembalikan
`{"papers": [paper], "author_map": {original: pseudonym},
"affiliation_map": {original: pseudonym}}`. Map tersebut privat dan tidak boleh
dicantumkan pada export publik. `restore_papers_json(papers_json, author_map_json,
affiliation_map_json)` mengembalikan `{"papers": [...]}`. Kebijakan sharing
`anonymized_papers_for_sharing_json(papers_json, anonymize_affiliations)`
mengembalikan hanya `{"papers": [...]}` tanpa map dan dengan metadata langsung
yang dihapus sesuai ADR-0024. Ketiga method memiliki varian `*_cancellable`;
token diperiksa pada boundary dan record structural pseudonymization. Pseudonym
bukan jaminan anonymization sempurna.

**VOSviewer JSON** — `export_graph_text(..., "vos_json")` /
`GraphExportFormat::VosJson`:
`{"network": {"items": [...], "links": [...]}}`.

- Item: `{"id": str, "label": str, "x"?: num, "y"?: num, "cluster"?: num,
  "weights": {"weight": num, ...}}`. `x`/`y`/`cluster` hanya hadir bila
  atribut node numerik bernama sama ada; `weights` selalu hadir dan selalu
  memuat `weight` (kuat insiden rata-rata terhitung bila atribut numerik
  `weight` tidak ada pada node).
- Link: `{"source": str, "target": str, "weight": num}` — selalu lengkap.

**VOSviewer `.map` FFI (kontrak `1.9.0`, ADR-0027)** —
`export_vosviewer_map_json(graph_json, positions_json?, clusters_json?)`
mengembalikan teks UTF-8 tab-separated, bukan envelope JSON. Array posisi dan
klaster opsional harus selaras dengan `graph.nodes`; nilai yang tidak diberikan
memakai atribut node. Varian `export_vosviewer_map_json_cancellable` menerima
token di akhir signature. `export_graph_text(..., "vos_map")` tetap tersedia
sebagai bentuk aditif untuk ekspor berbasis atribut tanpa mengubah signature
legacy. Header standar adalah `id`, `label`, `x`, `y`, `cluster`, `weight`, diikuti
atribut custom terurut. Format ini hanya menyimpan item, bukan edge; gunakan VOS
JSON atau Pajek `.net` untuk hubungan. Detail lossiness dan error ada di ADR-0027.

Format teks lain (`gexf`, `graphml`, `gml`, `pajek`, `edge_csv`) mengikuti
`docs/formats.md`. Kebalikannya, **graph JSON input** untuk FFI
(`analyze_graph_json`/`export_graph_text`) adalah serialisasi `Graph`:
`{"nodes": [{"id", "label", "attributes": {...}}], "edges": [{"source",
"target", "weight", ...}], "directed": bool, "name": str|null,
"metadata": ...}` dengan nilai atribut **untagged** — string JSON berarti
teks, boolean berarti bool, number berarti number (tulis bertipe eksplisit;
jangan mengandalkan coercion). Error FFI bukan dokumen JSON: dilempar
sebagai error UniFFI terstruktur (`FfiError`), sehingga konsumen tidak
perlu parser JSON untuk jalur error.

## 10. Database (bibsna-db)

`BibSnaDb::open(path)` / `open_in_memory()`; migrasi `user_version`;
pragmas WAL/FK/busy_timeout/synchronous per koneksi; tabel projects,
sources_imported, papers, papers_fts (FTS5 + trigger), dedup_audit_log,
thesaurus_entries, stopwords_custom, networks, openalex_query_cache,
anonymize_map, app_settings. `integrity_check()` melaporkan temuan tanpa
memperbaiki diam-diam. Tidak menyimpan secret.

## 11. Viewport query & self-check (bibsna-core)

Target awal adalah `viewport_query(graph, layout, bounds, lod)` → buffer datar.
Implementasi aktual pada branch ini adalah aditif
`BibSnaEngine::viewport_query(graph, positions, &ViewportQueryOptions)` dan
free function `viewport_query`, dengan `ViewportBuffer` yang memuat
`node_indices`/`node_ids`, `positions: Vec<f32>`, `sizes`, `colors_rgb`,
`edge_indices`, `edge_endpoints`, seleksi atribut, dan `lod`. Edge hanya
termasuk jika kedua endpoint lolos query; LOD memakai sampling graph-order
deterministik (`2^lod`-th visible node). Mapping tetap mengacu pada urutan
insert graph. `self_check()` memverifikasi versi SQLite, FTS5, smoke render
SVG→PNG 16×16, Leiden mini, parse RIS sampel — tanpa mengubah data proyek.
FFI core-side menambahkan `viewport_query_json(graph_json, positions_json,
options_json)`; konsumsi shell UI masih diverifikasi melalui handoff.

## 12. Perubahan kontrak

Non-breaking mengikuti SemVer yang disepakati; breaking wajib issue
`handoff:core-to-ui` + `contract-change` dengan migrasi & contoh sebelum/sesudah.

- **1.12.0**: aditif layout geometri/preset melalui `LayoutRequest` dan
  `layout_graph_json` beserta varian cancellable; API analyze legacy tetap
  kompatibel. Detail: [`docs/adr/0030-geometric-layouts-and-presets.md`](../adr/0030-geometric-layouts-and-presets.md).
- **1.11.0**: aditif FFI kandidat audit dedup melalui
  `deduplicate_candidates_json` dan varian `*_cancellable`, dengan envelope
  `audit` saja, config yang sama dengan review, dan cancellation kooperatif.
  Method, tipe, envelope, dan schema legacy tetap kompatibel. Detail:
  [`docs/adr/0029-dedup-candidate-audit-ffi.md`](../adr/0029-dedup-candidate-audit-ffi.md).
- **1.10.0**: aditif review dedup per pasangan melalui ingest, facade, dan FFI
  dengan keputusan `merge`/`split`/`defer`, validasi kontradiksi, cancellation,
  dan envelope review `papers` + `audit`. API dan schema legacy tetap
  kompatibel. Detail:
  [`docs/adr/0028-pairwise-dedup-review.md`](../adr/0028-pairwise-dedup-review.md).
- **1.9.0**: aditif penulis VOSviewer `.map` melalui renderer, facade, dan FFI,
  termasuk layout/klaster opsional, cancellation, progress boundary Rust, dan
  alias format `"vos_map"` pada `export_graph_text`. Format menyimpan item saja;
  API dan enum export legacy tetap kompatibel. Detail:
  [`docs/adr/0027-vosviewer-map-export-facade-ffi.md`](../adr/0027-vosviewer-map-export-facade-ffi.md).
- **1.8.0**: aditif facade `bipartite_projection` /
  `bipartite_projection_with_progress` serta FFI
  `bipartite_projection_json` dan varian `*_cancellable` untuk Raw, Jaccard,
  dan Cosine. Output FFI adalah serialisasi `Graph` langsung, bukan envelope
  `BuiltNetwork`; API legacy netgen dan envelope method lama tetap ada. Detail:
  [`docs/adr/0026-bipartite-projection-facade-ffi.md`](../adr/0026-bipartite-projection-facade-ffi.md).
- **1.7.0**: aditif `EngineConfig`, dedicated instance-local Rayon pool,
  `with_config`, `job_pool_size`, dan `run_in_pool`; FFI menambahkan
  `new_with_mode` dan melaporkan worker aktual. Constructor UniFFI `new`
  tetap bernama sama secara foreign, tetapi mengembalikan `Result` sehingga
  invalid count/allocation failure menjadi `FfiError`. API Rust legacy
  `FfiEngine::new(u32) -> Self` dan envelope method lama tetap ada. Detail:
  [`docs/adr/0025-rayon-engine-thread-pool.md`](../adr/0025-rayon-engine-thread-pool.md).
- **1.6.0**: aditif manual CSV mapping/preview dan paper anonymization melalui
  facade serta FFI, termasuk cancellation, preset mapping JSON yang dapat
  digunakan ulang, pemisahan mapping privat, restorasi label, dan export sharing
  lossy. Signature dan envelope legacy tetap dipertahankan. Detail:
  [`docs/adr/0023-manual-csv-column-mapping.md`](../adr/0023-manual-csv-column-mapping.md)
  dan [`docs/adr/0024-paper-anonymization-ffi.md`](../adr/0024-paper-anonymization-ffi.md).
- **1.5.0**: aditif JSON FFI `build_network_json(papers_json, kind, config_json, cancel)`,
  `term_network_json(papers_json, config_json, nlp_config_json, thesaurus_json?, cancel)`,
  dan `relevant_terms_json(papers_json, nlp_config_json, cancel)`, beserta alias
  `_cancellable` dan convenience `_sync`. Facade Rust mendapatkan `*_with_progress`
  aditif tanpa mengubah signature lama. `build_network_json` menerima kind
  `NetworkKind` (nama friendly atau JSON serde) dan mengembalikan objek `BuiltNetwork`
  (`graph`, `parameters`, `diagnostics`) sebagai payload JSON string;
  `term_network_json` memakai envelope yang sama dan `relevant_terms_json` mengembalikan
  array `TermRelevance`. Konfigurasi parsial `{}`, thesaurus, error, cancellation,
  dan boundary progress didokumentasikan di
  [`docs/adr/0022-paper-network-ffi.md`](../adr/0022-paper-network-ffi.md).
  Schema ini aditif dan tidak menutup `papers.json` atau envelope legacy.
- **1.4.0**: aditif OpenAlex `validate_oql`, `execute_oql`, dan `search_works`
  pada facade/FFI dengan API key opsional eksplisit per panggilan, cancellation,
  progress, dan batas `ResourceLimits`. API legacy dan envelope lama tidak berubah.
- **1.3.0**: aditif ego network, shortest path, Callon themes, burst detection,
  trend topics, dan Leiden pada facade/FFI. API legacy dan envelope lama tidak
  berubah. OpenAlex tidak termasuk increment ini dan menyusul pada `1.4.0`.
- **1.2.0**: export JSON netral dan viewport aditif sebelumnya; **1.1.0**: PNG
  DPI aditif sebelumnya. Riwayat tersebut tidak mengubah baseline rilis.
