# Core API Specification — `core-contract-v0.1.0` (baseline) → `core-ready-v1.0.0`

Versi kontrak: **1.0.0** (selaras tag `core-ready-v1.0.0`). Baseline awal
`core-contract-v0.1.0` diterbitkan pada M0 dan tidak diubah semantiknya secara
breaking setelahnya; perubahan dicatat di `CHANGELOG.md`.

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
pub struct BibSnaEngine { /* pool rayon, config */ }
impl BibSnaEngine {
    pub fn new(config: EngineConfig) -> Self;
    pub fn with_default_config() -> Self;
    pub fn config(&self) -> &EngineConfig;
    pub fn core_version(&self) -> &'static str;
    pub fn contract_version(&self) -> &'static str;
    pub fn job_pool_size(&self) -> usize;
    pub fn self_check(&self) -> SelfCheckReport;
    pub fn estimate_memory(&self, estimate: MemoryEstimateInput) -> MemoryEstimate;
}
```

`EngineConfig { rayon_threads: Option<usize>, limits: ResourceLimits,
android_mode: bool }`. Android mode membatasi pool ≤ 4 thread.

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
- `ImportReport { rows_read, records_valid, records_rejected,
  records_with_warnings, unknown_fields (ColumnMappingSuggestion[]),
  failed_rows, encoding, delimiter, duration_ms, file_size_bytes, errors }`.
- CSV: registry alias Scopus/WoS/Dimensions/Lens/OpenAlex; deteksi delimiter
  (`,` `;` `\t` `|`); UTF-8 + BOM; field dikutip/embedded newline. Kolom tak
  dikenal → `ColumnMappingSuggestion { raw_column, candidate_field, score }`,
  tidak dibuang diam-diam.
- Normalisasi ID: DOI lowercase tanpa prefix URL; PMID digit; PMCID prefix;
  OpenAlex ID tanpa `https://openalex.org/`. Judul asli disimpan; kunci
  perbandingan ternormalisasi terpisah.
- Dedup: `deduplicate(records, &DedupConfig, token, progress)` — tahap
  DOI → PMID/PMCID/OpenAlex → judul+taun persis → fuzzy Jaro-Winkler
  (default 0.92, dapat dikonfigurasi) + sinyal author/year; blocking per
  surname+year±1 & token judul. `RecordFusion` + `DedupAuditEntry`
  (id A/B, skor, strategi, konflik, keputusan) + export CSV audit.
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

## 8. Statistik (bibsna-stats)

`overview`, `annual_production`, `growth_rate`, `average_citations_per_year`,
`top_entities`, `h_index/g_index/m_index` (dengan status bila tahun aktif
tidak diketahui), `bradford_zones`, `lotka_law` (eksponen + KS diagnostic),
`thematic_map` (centrality/density + kuadran), `time_slices`,
`kleinberg_bursts` (model 2-state terdokumentasi), `Anonymizer`
(`Actor_001…`, mapping privat opsional terpisah dari export publik).

## 9. Rendering & export (bibsna-render)

- `place_labels` (collision bbox + spatial hash; melaporkan ditempatkan vs
  disembunyikan — tidak mengklaim nol overlap untuk label tersembunyi).
- `density_heatmap` (KDE Gaussian separable, grid parameter).
- Palettes: Viridis/Plasma/Turbo/GreenYellowRed/Okabe-Ito (interpolasi stop
  warna terdokumentasi).
- Export: `export_svg`, `export_pdf` (vektor mandiri), `export_png`
  (rasterizer perangkat lunak + encoder PNG mandiri; DPI mengubah dimensi piksel),
  `export_vosviewer_json/.map/.net`, `export_gexf/graphml/gml/pajek_net`,
  `export_nodes_csv`, `export_edges_csv`, `export_dedup_audit_csv`
  (formula-injection escaping eksplisit untuk semua CSV).
  Setiap exporter mengembalikan warnings lossiness.

## 10. Database (bibsna-db)

`BibSnaDb::open(path)` / `open_in_memory()`; migrasi `user_version`;
pragmas WAL/FK/busy_timeout/synchronous per koneksi; tabel projects,
sources_imported, papers, papers_fts (FTS5 + trigger), dedup_audit_log,
thesaurus_entries, stopwords_custom, networks, openalex_query_cache,
anonymize_map, app_settings. `integrity_check()` melaporkan temuan tanpa
memperbaiki diam-diam. Tidak menyimpan secret.

## 11. Viewport query & self-check (bibsna-core)

`viewport_query(graph, layout, bounds, lod)` → buffer datar
(`positions: Vec<f32>`, `sizes`, `colors_rgb: Vec<u32>`, `edge_endpoints:
Vec<u32>`, pemetaan id↔index stabil). `self_check()` memverifikasi versi
SQLite, FTS5, smoke render SVG→PNG 16×16, Leiden mini, parse RIS sampel —
tanpa mengubah data proyek.

## 12. Perubahan kontrak

Non-breaking mengikuti SemVer yang disepakati; breaking wajib issue
`handoff:core-to-ui` + `contract-change` dengan migrasi & contoh sebelum/sesudah.
