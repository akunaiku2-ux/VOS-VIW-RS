# UniFFI Contract — Android FFI (bibsna-ffi)

Versi UniFFI yang dipatok: **0.32.2** (terverifikasi ada di crates.io,
lisensi MPL-2.0). Scaffolding via `uniffi::setup_scaffolding!()` di
`bibsna-ffi/src/lib.rs`; binary generator lokal
`bibsna-uniffi-bindgen` memanggil `uniffi::uniffi_bindgen_main()`
(dep `uniffi` feature `cli`). Crate type: `cdylib`, `staticlib`, `rlib`.

## Prinsip permukaan

- Hanya tipe/fungsi yang dibutuhkan Android. Tidak mengekspos struct internal
  Rust yang belum stabil, generics, borrowed reference ber-lifetime rumit,
  atau pohon objek graf raksasa. Input data besar tetap melewati JSON string;
  PNG DPI aditif adalah pengecualian output owned-byte yang diatur ADR-0021.
- Semua panggilan dibungkus panic boundary: panic di Rust diterjemahkan
  menjadi `FfiError::Panic` (pesan generik, tanpa payload sensitif), bukan
  menjatuhkan proses aplikasi. Validasi input tetap memakai `Result` di core.
- Error diterjemahkan ke enum `FfiError` yang aman untuk UI:
  `Cancelled`, `InvalidInput(String)`, `LimitExceeded(String)`,
  `Io(String)`, `Parse(String)`, `Network(String)`, `Database(String)`,
  `Internal(String)`, `Panic`.
- V1 sinkron. Operasi yang menyediakan varian cancellable dapat dibatalkan
  melalui objek token; operasi async UniFFI tidak diekspos pada v1 (keputusan
  ADR-0012; dapat ditambah non-breaking pada kontrak berikutnya).

## Tipe

Records (`#[derive(uniffi::Record)]`): `FfiSelfCheck`, `FfiViewport`,
`FfiImportReport` (ringkasan: valid/rejected/warnings). Enums:
`FfiError` (`#[derive(uniffi::Error)]`).

Objects (`#[derive(uniffi::Object)]`):

- `FfiEngine` — facade atas `BibSnaEngine`.
  Foreign primary constructor: `FfiEngine(rayon_threads: u32)`, yang
  dikembalikan sebagai `Result` di boundary sehingga invalid count dan
  kegagalan alokasi pool menjadi `FfiError`. Constructor aditif
  `FfiEngine.new_with_mode(rayon_threads: u32, android_mode: bool)` menyediakan
  mode eksplisit; Android mode membatasi pool ≤ 4 worker. API Rust legacy
  `FfiEngine::new(u32) -> Self` tetap tersedia tanpa panic; error inisialisasi
  disimpan dan dikembalikan oleh operasi berikutnya.
- `FfiCancellationToken` — `cancel()`, `is_cancelled()`; dapat dipanggil
  berulang dan aman setelah selesai.

## Fungsi target awal (bukan daftar implementasi aktual)

| Fungsi | Perilaku |
|---|---|
| `core_version() -> String` | versi crate core |
| `contract_version() -> String` | versi kontrak bersama (1.12.0 pada branch ini) |
| `self_check() -> Result<FfiSelfCheck, FfiError>` | tanpa mengubah data proyek |
| `parse_ris_sample(text: String) -> Result<String, FfiError>` | JSON `PaperRecord[]` (batas ukuran) |
| `build_coauthor_network_json(papers_json: String, seed: u64, token: Arc<FfiCancellationToken>) -> Result<String, FfiError>` | JSON Graph; cancellation diteruskan |
| `louvain_labels_json(graph_json: String, seed: u64) -> Result<String, FfiError>` | JSON assignment cluster |
| `viewport_json(graph_json: String, layout_json: String, min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Result<String, FfiError>` | JSON buffer viewport |

JSON di batas FFI adalah keputusan sadar v1 untuk input: menghindari pohon
objek raksasa dan perubahan breaking saat internal berubah. Output owned-byte
hanya ditambahkan untuk `render_map_png_dpi` melalui ADR-0021; base64 dan path
file tidak dipakai untuk method tersebut.

## Lifecycle listener & event

Event progress pada v1 disampaikan sebagai nilai balik sinkron
(`FfiImportReport`/laporan) — tidak ada callback listener yang retain objek
UI, sehingga tidak ada retain cycle dan tidak ada kebutuhan unregister.
Bila event listener ditambahkan, wajib mengikuti pola weak listener +
register/unregister eksplisit (master §20.4) dan menaikkan versi kontrak.

## Import file Android

API v1 menerima teks ter-load oleh lapisan Kotlin (SAF/ContentResolver
membaca fd dan meneruskan byte/text) — core tidak menutup fd yang bukan
miliknya dan tidak melakukan seek. `read_file_fd` berbasis fd langsung
ditunda ke kontrak berikutnya karena kepemilikan/lifetime fd harus diuji
di perangkat (lihat keterbatasan jujur di README).

## Implementasi aktual & ekstensi aditif (2026-12-24)

Contract version bersama dinaikkan ke **1.1.0** pada branch ini untuk ekstensi
rendering core aditif (ADR-0018), lalu ke **1.2.0** melalui export JSON netral
(ADR-0020). `contract_version()` tetap meneruskan nilai dari `bibsna-core`.
Method `papers_json` dan `network_snapshot_json` baru; seluruh method legacy dan
envelope-nya tetap dipertahankan. ADR-0021 kemudian menambahkan
`render_map_png_dpi` dan varian `render_map_png_dpi_cancellable` sebagai API FFI
aditif dengan output owned bytes, pemeriksaan token sebelum/sesudah render, dan
batas 64 MiB; kontrak saat ADR-0021 tetap `1.2.0`. Increment ego/path dan
statistik/Leiden berikutnya menaikkan kontrak aditif ke `1.3.0`; eksposur
OpenAlex facade/FFI dengan API key eksplisit per panggilan menaikkannya ke
`1.4.0`. Exposur paper-to-network JSON dengan cancellation dan boundary progress
pada kontrak `1.5.0` dijelaskan di ADR-0022. Kontrak aditif `1.6.0` menambahkan
manual CSV mapping/preview serta paper anonymization, restoration, dan sharing
export melalui ADR-0023/ADR-0024; method legacy dan envelope-nya tidak berubah.
Kontrak aditif `1.7.0` (ADR-0025) menerapkan dedicated instance-local Rayon
pool, menambahkan `new_with_mode`, dan membuat constructor UniFFI `new`
fallible tanpa mengubah nama atau argumen foreign-nya. `rayon_threads()` kini
melaporkan jumlah worker pool aktual untuk engine valid; desktop menerima
1–64, sedangkan Android mode dibatasi 1–4. Method legacy dan envelope-nya
tetap dipertahankan. Kontrak aditif `1.8.0` (ADR-0026) menambahkan proyeksi
bipartit Raw/Jaccard/Cosine melalui facade dan FFI dengan Graph JSON,
cancellation checkpoint, resource limits, dan boundary progress untuk pemanggil
Rust; API legacy netgen tetap tersedia. Kontrak aditif `1.9.0` (ADR-0027)
menambahkan penulis VOSviewer `.map` melalui renderer/facade/FFI, dengan layout
dan klaster opsional, cancellation, serta alias format `"vos_map"` pada
`export_graph_text`. Enum `GraphExportFormat` lama tidak diubah supaya match
exhaustif konsumen tetap kompatibel. Kontrak aditif `1.10.0` (ADR-0028)
menambahkan review dedup per pasangan melalui
`deduplicate_with_decisions_json` dan varian `*_cancellable`; decision JSON
adalah `merge`, `split`, atau `defer`, sedangkan method dan schema legacy tetap
tidak berubah. Kontrak aditif `1.11.0` (ADR-0029) menambahkan
`deduplicate_candidates_json` dan varian `*_cancellable` untuk menghasilkan
kandidat `DedupAuditEntry` yang dapat diteruskan langsung sebagai `audit_json`
review. Envelope barunya hanya memuat `audit`; method dan schema legacy tidak
berubah. Kontrak aditif `1.12.0` (ADR-0030) menambahkan
`layout_graph_json(graph_json, request_json)` dan varian
`layout_graph_json_cancellable` untuk circular/radial/auto serta layout eksplisit.
Request memakai adjacent tags `layout`/`parameters`; output memuat selected
preset, positions, dan display-only radial edges. Method legacy tidak berubah.

Bagian target di atas tidak boleh dibaca sebagai klaim bahwa setiap API
tersebut sudah diekspor. Permukaan yang benar-benar tersedia pada
`bibsna-ffi` saat ini adalah:

| API | Catatan |
|---|---|
| `FfiEngine::new(rayon_threads: u32)` | foreign primary constructor; fallible di boundary, satu argumen; Rust legacy `new(u32) -> Self` tetap ada |
| `FfiEngine::new_with_mode(rayon_threads: u32, android_mode: bool)` | constructor aditif; Android mode cap 4 worker, desktop 1–64 |
| `core_version`, `contract_version`, `rayon_threads`, `sqlite_version` | metadata versi/thread aktual/SQLite |
| `self_check_json() -> Result<String, FfiError>` | JSON `SelfCheckReport` |
| `analyze_graph_json(...)` | envelope analisis legacy; signature tidak berubah |
| `analyze_graph_json_cancellable(..., token: Arc<FfiCancellationToken>)` | analisis dengan cancellation kooperatif |
| `layout_graph_json(graph_json, request_json)` | layout geometri/preset melalui LayoutRequest JSON; varian `*_cancellable`; ADR-0030 |
| `import_graph_json(...)` | impor graph JSON + warnings |
| `import_papers_summary_json(...)` | paper-list legacy; signature tidak berubah |
| `import_papers_summary_json_cancellable(..., token: Arc<FfiCancellationToken>)` | impor dengan cancellation kooperatif |
| `preview_csv_import_json(content, source_database, mapping_json?, max_preview_rows)` | preview header, resolved mapping, dan maksimal 1000 record; varian `*_cancellable`; ADR-0023 |
| `import_papers_mapped_json(content, source_database, mapping_json)` | impor CSV dengan preset mapping; envelope legacy `paper_count`/`papers`/`report`; varian `*_cancellable`; ADR-0023 |
| `deduplicate_candidates_json(papers_json, config_json?)` | kandidat dedup CORE dengan optional `DedupConfig` JSON; output hanya `audit` (`DedupAuditEntry[]`) untuk input review; varian `*_cancellable`; ADR-0029 |
| `deduplicate_with_decisions_json(papers_json, audit_json, decisions_json, config_json?)` | review dedup per pasangan; input tiga JSON array plus optional `DedupConfig` JSON dan output `papers` + reviewed `audit`; varian `*_cancellable`; ADR-0028 |
| `anonymize_papers_json(papers_json, anonymize_affiliations)` | structural pseudonymization; response memuat `papers` plus private `author_map`/`affiliation_map`; varian `*_cancellable`; ADR-0024 |
| `restore_papers_json(papers_json, author_map_json, affiliation_map_json)` | restorasi label dengan private map; varian `*_cancellable`; ADR-0024 |
| `anonymized_papers_for_sharing_json(papers_json, anonymize_affiliations)` | lossy sharing export `{"papers": [...]}`, tanpa private map/raw metadata; varian `*_cancellable`; ADR-0024 |
| `render_map_png_dpi(graph_json, positions_json, clusters_json, dpi)` | API aditif; output `Vec<u8>` PNG (Kotlin `ByteArray`), optional cluster JSON, default `PngOptions`, maksimal 64 MiB; ADR-0021 |
| `render_map_png_dpi_cancellable(..., token: Arc<FfiCancellationToken>)` | varian cancellable; token diperiksa sebelum dan sesudah render, tanpa progress per tile |
| `export_graph_text(...)` | export graf legacy; format `"vos_map"` menambahkan ekspor item berbasis atribut tanpa mengubah signature |
| `export_vosviewer_map_json(graph_json, positions_json?, clusters_json?)` | VOSviewer `.map` sebagai teks TSV; layout/klaster opsional; varian `*_cancellable`; ADR-0027 |
| `export_vosviewer_map_json_cancellable(..., token: Arc<FfiCancellationToken>)` | ekspor `.map` dengan cancellation kooperatif |
| `viewport_nodes_json(...)`, `viewport_query_json(...)`, `corpus_statistics_json(...)` | viewport nodes/flat buffer dan statistik |
| `papers_json(papers_json)` | export aditif `PaperRecord[]` menjadi file netral `papers.json`; envelope import legacy tidak berubah |
| `network_snapshot_json(graph_json, positions_json, clusters_json, parameters_json)` | build/validasi file netral `network_snapshot.json`; panjang array dan metadata diverifikasi |
| `ego_network_json(graph_json, seed_id, max_hops)` dan `shortest_path_json(...)` | induced ego network dan shortest path sebagai JSON; varian `*_cancellable` menerima token |
| `callon_themes_json(graph_json, assignment_json)` | array Callon `ThemeMetrics`; varian `*_cancellable` tersedia |
| `detect_bursts_json(years_json, counts_json, scale, gamma)` | array `Burst`; varian `*_cancellable` tersedia |
| `trend_topics_json(term_years_json, corpus_end_year, top_n, min_total)` | array `TrendTopic`; input term years `[[term, [year, ...]], ...]`; varian `*_cancellable` tersedia |
| `leiden_json(graph_json, resolution, seed)` | JSON `assignment`, `count`, `modularity`, `iterations`; varian `*_cancellable` tersedia |
| `build_network_json(papers_json, kind, config_json, cancel)` | `PaperRecord[]` + `NetworkKind` friendly/JSON + config parsial; output `BuiltNetwork` (`graph`, `parameters`, `diagnostics`); alias `*_cancellable` dan convenience `*_sync` tersedia |
| `bipartite_projection_json(edges_json, mode)` | array `{left,right,weight}` + mode case-insensitive `raw`/`jaccard`/`cosine`; output JSON `Graph` langsung; varian `*_cancellable` menerima `Arc<FfiCancellationToken>` |
| `term_network_json(papers_json, config_json, nlp_config_json, thesaurus_json?, cancel)` | term co-occurrence dengan config NLP parsial dan thesaurus opsional; envelope `BuiltNetwork` yang sama; alias `*_cancellable` dan convenience `*_sync` tersedia |
| `relevant_terms_json(papers_json, nlp_config_json, cancel)` | array `TermRelevance`; alias `*_cancellable` dan convenience `*_sync` tersedia |
| `validate_oql_json(query, api_key)` | verdict OQL sebagai JSON string; varian `*_cancellable` tersedia |
| `execute_oql_json(query, per_page, cursor, api_key)` | satu halaman paper-list OpenAlex; varian `*_cancellable` tersedia |
| `search_works_json(search, filter, per_page, max_records, api_key)` | cursor pagination paper-list; varian `*_cancellable` tersedia |

Method kontrak `1.3.0`–`1.12.0` di atas memakai JSON string untuk input/output dan
panic boundary yang sama. Pada kontrak `1.7.0`, entry point engine menjalankan
closure melalui pool instance yang dikonfigurasi; signature dan envelope JSON
tidak berubah. Ego/path mengembalikan indeks dan ID node; statistik
mengembalikan array serializable result; Leiden mengembalikan assignment dan
metrik komunitas. Varian cancellable memeriksa token sebelum/sesudah operasi
serta meneruskan checkpoint core. Tidak ada retained UI progress listener pada
boundary sinkron ini; `ProgressCallback` tetap tersedia bagi pemanggil Rust.
Error input algoritma/statistik baru dipetakan ke `FfiError::InvalidInput`, sedangkan
mapping error method legacy tidak diubah. Schema network/NLP 1.5.0, kind yang
diterima, alias thesaurus, mapping Netgen error, dan batas progress didokumentasikan
lengkap pada ADR-0022. Varian *with_progress* pada facade Rust tetap aditif; listener
UI pada boundary UniFFI sinkron tidak diklaim ada.

Pada kontrak `1.8.0`, `bipartite_projection_json` menerima array edge bipartit
(`left`, `right`, `weight`) dan mode case-insensitive `raw`, `jaccard`, atau
`cosine`; ejaan serde `Raw`/`Jaccard`/`Cosine` juga diterima. Output adalah
serialisasi `Graph` langsung (`nodes`, `edges`, `directed`, metadata Graph),
bukan `BuiltNetwork`. Duplikat pasangan dijumlahkan; hanya bobot akhir positif
yang menjadi edge. Varian cancellable menggunakan envelope yang sama dan token
yang sama sampai checkpoint agregasi/perbandingan. Invalid JSON, mode Unknown,
non-finite weight, dan limit resource dipetakan sebagai `InvalidInput`;
cancellation tetap `Cancelled`. Progress listener hanya tersedia pada facade
Rust melalui `bipartite_projection_with_progress`, bukan listener UI yang
ditetap pada boundary sinkron UniFFI.

Pada kontrak `1.9.0`, `export_vosviewer_map_json` menerima graph JSON serta
array posisi/klaster opsional yang selaras dengan urutan node. Output adalah
teks UTF-8 TSV dengan header `id`, `label`, `x`, `y`, `cluster`, `weight`, lalu
atribut custom terurut; `.map` hanya memuat item, bukan link. Varian cancellable
memeriksa token sebelum/sesudah export dan pada stride node. Invalid JSON,
layout tidak selaras, nilai non-finite, header ambigu, dan limit resource
memetakan ke `InvalidInput`; cancellation tetap `Cancelled`. Alias
`export_graph_text(..., "vos_map")` memakai atribut node tanpa mengubah format
legacy lainnya. Detail ada di ADR-0027.

Untuk `render_map_png_dpi` dan varian cancellable-nya, `clusters_json` bersifat
nullable; `None` berarti semua node memakai cluster default renderer yang sama
(satu komunitas). Method memakai default `PngOptions` (960×720 logical pixel pada
96 DPI, background putih) dan mengembalikan owned PNG bytes. Output maksimal
64 MiB; kelebihan ditolak dengan `FfiError::InvalidInput` sebelum byte
dikembalikan, bukan dipotong. Varian cancellable memeriksa token sebelum dan
sesudah render tanpa progress per tile. Batas safe pixel renderer yang sudah ada
tetap berlaku. Konsumsi UI dan runtime device tetap milestone M4.

Input `papers_json` adalah array `PaperRecord[]`, bukan envelope paper-list.
Input snapshot positions/clusters mengikuti urutan `graph.nodes`; skema output
lengkap dan aturan error terdapat pada `core-api-spec.md` §9.1. Method aditif
tersebut memakai panic boundary yang sama dengan method FFI lainnya.

Mapping CSV pada kontrak `1.6.0` menerima array
`[{"column":"Raw","field":"title"}]` atau object `{"Raw":"title"}`; `field:
null` mengabaikan kolom, sedangkan kolom yang tidak disebut tetap memakai alias
otomatis. Preview mengembalikan resolved mapping dan maksimal 1000 record,
sedangkan report tetap mendeskripsikan impor lengkap. Mapping JSON dapat
disimpan konsumen sebagai preset lokal; penyimpanan otomatis di project database
belum diklaim. Mapping yang ambigu ditolak, bukan menimpa nilai secara diam-diam.

`anonymize_papers_json` mengembalikan structural pseudonymization beserta private
`author_map` dan `affiliation_map`; map tersebut harus disimpan lokal dan tidak
boleh diekspor publik. `restore_papers_json` memulihkan label tersebut.
`anonymized_papers_for_sharing_json` adalah operasi lossy terpisah yang hanya
mengembalikan `{"papers": [...]}` tanpa map/raw metadata, dengan identifier,
title, abstract, URL, referensi, dan metadata berpotensi identifikasi lainnya
dihapus. Pseudonymisasi bukan jaminan anonymization sempurna; struktur korpus dan
metadata residual tetap dapat mengidentifikasi aktor. Semua varian baru memiliki
`*_cancellable` dan menggunakan panic boundary yang sama. Facade Rust juga
menyediakan varian `*_with_progress` untuk anonymization, restoration, dan
sharing dengan progress boundary; listener UI tidak disimpan pada boundary
sinkron UniFFI.

`FfiCancellationToken` diekspor dengan constructor `new()`, `cancel()`, dan
`is_cancelled()`. Token memakai `CancellationToken` inti yang thread-safe dan
idempotent. Method legacy tetap memakai token segar yang tidak dapat
dibatalkan oleh pemanggil; varian `*_cancellable` meneruskan token yang sama
ke seluruh boundary kerja core. Envelope JSON legacy dan varian cancellable
sama, sehingga konsumen yang belum menggunakan token tidak mengalami breaking
change.

Records `FfiSelfCheck`, `FfiViewport`, dan `FfiImportReport` pada bagian target
belum diekspor sebagai record UniFFI v1; hasil aktual melewati JSON string.
Varian error aktual adalah `Cancelled`, `InvalidInput(String)`, `Internal(String)`,
dan `Panic`. Async UniFFI dan `read_file_fd` tetap deferred. Perbedaan antara
target dan implementasi ini didokumentasikan supaya tidak menimbulkan klaim
konsumsi UI yang salah; konsumsi aktual oleh AGENT-UI tetap milestone M4.

OpenAlex `validate_oql`, `execute_oql`, dan `search_works` diekspos pada facade
dan FFI pada kontrak `1.4.0`. Setiap method FFI menerima `api_key: string|null`
eksplisit dari UI; core membuat client short-lived, tidak menyimpan key di
`BibSnaEngine`/`FfiEngine`, dan hanya mengirimnya melalui header
`Authorization: Bearer`. Key tidak ditulis ke URL, log, cache, atau export;
`Debug` konfigurasi client menyembunyikan nilainya sebagai `[redacted]`.
Hasil fetch memakai envelope `records`, `partial`, `pages_fetched`, dan
`total_count`; varian cancellable memakai token yang sama dan envelope yang
sama. Panggilan jaringan nyata tidak dijalankan sebagai tes CI; tes offline
menutup cancellation, batas resource, redaction, dan serialisasi envelope.

## Target & verifikasi

- Target: `aarch64-linux-android` (`arm64-v8a`), API minimum CI ditentukan
  di workflow.
- Linker 16 KB: `-C link-arg=-Wl,-z,max-page-size=16384` dan
  `common-page-size=16384`; CI menjalankan `llvm-readelf` dan menegaskan
  setiap LOAD segment alignment ≥ `0x4000`. Klaim alignment hanya dari
  bukti CI tersebut.
- Binding Kotlin dihasilkan di CI dari library yang baru dibangun dengan
  binary lokal `bibsna-uniffi-bindgen generate --library ... --language kotlin`
  dan keberadaan simbol utama diperiksa.
