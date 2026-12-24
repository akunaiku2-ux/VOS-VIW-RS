# UniFFI Contract — Android FFI (bibsna-ffi)

Versi UniFFI yang dipatok: **0.32.2** (terverifikasi ada di crates.io,
lisensi MPL-2.0). Scaffolding via `uniffi::setup_scaffolding!()` di
`bibsna-ffi/src/lib.rs`; binary generator lokal
`bibsna-uniffi-bindgen` memanggil `uniffi::uniffi_bindgen_main()`
(dep `uniffi` feature `cli`). Crate type: `cdylib`, `staticlib`, `rlib`.

## Prinsip permukaan

- Hanya tipe/fungsi yang dibutuhkan Android. Tidak mengekspos struct internal
  Rust yang belum stabil, generics, borrowed reference ber-lifetime rumit,
  atau pohon objek graf raksasa (data besar melewati JSON string / file).
- Semua panggilan dibungkus panic boundary: panic di Rust diterjemahkan
  menjadi `FfiError::Panic` (pesan generik, tanpa payload sensitif), bukan
  menjatuhkan proses aplikasi. Validasi input tetap memakai `Result` di core.
- Error diterjemahkan ke enum `FfiError` yang aman untuk UI:
  `Cancelled`, `InvalidInput(String)`, `LimitExceeded(String)`,
  `Io(String)`, `Parse(String)`, `Network(String)`, `Database(String)`,
  `Internal(String)`, `Panic`.
- V1 sinkron. Pekerjaan berat tetap dapat dibatalkan melalui objek token;
  operasi async UniFFI tidak diekspos pada v1 (keputusan ADR-0012; dapat
  ditambah non-breaking pada kontrak berikutnya).

## Tipe

Records (`#[derive(uniffi::Record)]`): `FfiSelfCheck`, `FfiViewport`,
`FfiImportReport` (ringkasan: valid/rejected/warnings). Enums:
`FfiError` (`#[derive(uniffi::Error)]`).

Objects (`#[derive(uniffi::Object)]`):

- `FfiEngine` — facade atas `BibSnaEngine`.
  Constructor: `FfiEngine::new(rayon_threads: u32, android_mode: bool)`.
  Android membatasi thread ≤ 4 bila `android_mode`.
- `FfiCancellationToken` — `cancel()`, `is_cancelled()`; dapat dipanggil
  berulang dan aman setelah selesai.

## Fungsi target awal (bukan daftar implementasi aktual)

| Fungsi | Perilaku |
|---|---|
| `core_version() -> String` | versi crate core |
| `contract_version() -> String` | versi kontrak bersama (1.2.0 pada branch ini) |
| `self_check() -> Result<FfiSelfCheck, FfiError>` | tanpa mengubah data proyek |
| `parse_ris_sample(text: String) -> Result<String, FfiError>` | JSON `PaperRecord[]` (batas ukuran) |
| `build_coauthor_network_json(papers_json: String, seed: u64, token: Arc<FfiCancellationToken>) -> Result<String, FfiError>` | JSON Graph; cancellation diteruskan |
| `louvain_labels_json(graph_json: String, seed: u64) -> Result<String, FfiError>` | JSON assignment cluster |
| `viewport_json(graph_json: String, layout_json: String, min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Result<String, FfiError>` | JSON buffer viewport |

JSON di batas FFI adalah keputusan sadar v1: menghindari pohon objek raksasa
dan perubahan breaking saat internal berubah; buffer numerik biner adalah
pekerjaan kontrak berikutnya bila benchmark FFI membuktikan kebutuhan.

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
rendering core aditif (ADR-0018). Tidak ada method FFI DPI baru pada increment
ini; `contract_version()` tetap meneruskan nilai dari `bibsna-core`. Export JSON
netral pada ADR-0020 kemudian menaikkan kontrak secara aditif ke **1.2.0**.
Method `papers_json` dan `network_snapshot_json` baru; seluruh method legacy dan
envelope-nya tetap dipertahankan.

Bagian target di atas tidak boleh dibaca sebagai klaim bahwa setiap API
tersebut sudah diekspor. Permukaan yang benar-benar tersedia pada
`bibsna-ffi` saat ini adalah:

| API | Catatan |
|---|---|
| `FfiEngine::new(rayon_threads: u32)` | constructor aktual, satu argumen |
| `core_version`, `contract_version`, `rayon_threads`, `sqlite_version` | metadata versi/thread/SQLite |
| `self_check_json() -> Result<String, FfiError>` | JSON `SelfCheckReport` |
| `analyze_graph_json(...)` | envelope analisis legacy; signature tidak berubah |
| `analyze_graph_json_cancellable(..., token: Arc<FfiCancellationToken>)` | analisis dengan cancellation kooperatif |
| `import_graph_json(...)` | impor graph JSON + warnings |
| `import_papers_summary_json(...)` | paper-list legacy; signature tidak berubah |
| `import_papers_summary_json_cancellable(..., token: Arc<FfiCancellationToken>)` | impor dengan cancellation kooperatif |
| `export_graph_text(...)`, `viewport_nodes_json(...)`, `viewport_query_json(...)`, `corpus_statistics_json(...)` | export, viewport nodes/flat buffer, statistik |
| `papers_json(papers_json)` | export aditif `PaperRecord[]` menjadi file netral `papers.json`; envelope import legacy tidak berubah |
| `network_snapshot_json(graph_json, positions_json, clusters_json, parameters_json)` | build/validasi file netral `network_snapshot.json`; panjang array dan metadata diverifikasi |

Input `papers_json` adalah array `PaperRecord[]`, bukan envelope paper-list.
Input snapshot positions/clusters mengikuti urutan `graph.nodes`; skema output
lengkap dan aturan error terdapat pada `core-api-spec.md` §9.1. Kedua method
baru memakai panic boundary yang sama dengan method FFI lainnya.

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
