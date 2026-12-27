# Events and Errors Contract

## 1. Progress events

```rust
pub struct ProgressEvent {
    pub job_id: String,
    pub stage: String,
    pub fraction: f64,          // 0.0..=1.0
    pub message: String,
    pub processed: Option<u64>,
    pub total: Option<u64>,
    pub sequence: u64,          // monoton per job
}
```

Aturan:

- `fraction` monoton naik dalam satu stage; stage baru boleh me-reset
  fraction (konsumen membedakan lewat `stage`).
- Reporter adalah `Arc<dyn Fn(ProgressEvent) + Send + Sync>` (model).
  Callback tidak boleh memblokir lama; error callback diabaikan oleh desain
  (fire-and-forget) agar job tidak gagal karena UI.
- Job lifecycle: Created → Queued → Running → Cancelling → Cancelled /
  Completed / Failed (`JobState` di bibsna-model). Transisi terminal tidak
  dapat diubah.

## 2. Cancellation

- `CancellationToken` (`Arc<AtomicBool>`): `cancel()` idempoten, aman setelah
  job selesai, dapat dipakai ulang di banyak job (disarankan token baru per job).
- Pemeriksaan dilakukan pada batas kerja wajar: per record (import),
  per iterasi (layout/clustering), per halaman (OpenAlex), per sumber BFS
  (betweenness), per node BFS/Dijkstra dan local-moving Leiden, per baris grid
  (KDE), per elemen (export besar). Statistik Callon/Burst/trend pada wrapper
  facade memeriksa token di boundary primitive dan tidak mengklaim checkpoint
  di dalam loop synchronous tersebut.
- Pada kontrak `1.5.0`, facade `build_network_with_progress`,
  `term_network_with_progress`, dan `relevant_terms_with_progress` menerbitkan
  boundary progress `0.0` sebelum primitive dan `1.0` setelah hasil berhasil.
  Primitive netgen/NLP synchronous tidak mengklaim checkpoint per dokumen.
  Boundary UniFFI sinkron belum men-retain UI listener; API #17 dan varian
  cancellable meneruskan token `cancel` dan memeriksanya sebelum/sesudah operasi.
  Facade network/NLP juga memeriksa token di awal dan sebelum hasil berhasil
  dikembalikan. Co-occurrence memiliki checkpoint setiap 1.024 dokumen dan
  1.024 pasangan; relevansi memiliki checkpoint setiap 256 dokumen/istilah dan
  1.024 pasangan. Pemeriksaan awal berlaku untuk input kosong.
- Kontrak `1.6.0` menambahkan checkpoint per record untuk CSV mapped/preview
  (melalui parser yang sama), structural paper pseudonymization, restoration,
  dan sanitasi sharing. Varian FFI baru memeriksa token sebelum/sesudah operasi.
  Facade Rust memiliki `*_with_progress` untuk anonymization, restoration, dan
  sharing yang menerbitkan progress boundary `0.0`/`1.0`; boundary FFI sinkron
  tidak men-retain UI progress listener.
- Kontrak `1.8.0` menambahkan checkpoint pada agregasi, pembentukan node, dan
  perbandingan pasangan proyeksi bipartit (stride 1.024 untuk agregasi/key dan
  256 untuk pasangan). Facade memeriksa token sebelum/sesudah operasi, termasuk
  input kosong; varian `*_with_progress` menerbitkan boundary `0.0`/`1.0` dan
  memeriksa cancellation setelah callback akhir. Boundary FFI sinkron tidak
  men-retain UI progress listener.
- Kontrak `1.9.0` menambahkan checkpoint VOSviewer `.map` sebelum validasi,
  setiap 256 node/edge, setelah callback progres akhir, dan sebelum hasil
  dikembalikan. Facade aditif juga memeriksa limit engine dan menerbitkan
  progress boundary `export`/`vos-map`; varian FFI meneruskan token dan memetakan
  `RenderError::Cancelled` ke `FfiError::Cancelled`.
- Kontrak `1.10.0` menambahkan checkpoint pada review dedup per pasangan sebelum
  parsing/validasi, selama kandidat/grup, setelah progress akhir, dan sebelum
  hasil dikembalikan. Varian FFI meneruskan token dan memetakan cancellation ke
  `FfiError::Cancelled`.
- Kontrak `1.11.0` menambahkan checkpoint kandidat dedup FFI sebelum parsing,
  selama pencocikan CORE, dan sebelum hasil JSON dikembalikan. Varian
  `deduplicate_candidates_json_cancellable` meneruskan token dan memetakan
  cancellation ke `FfiError::Cancelled` tanpa memublikasikan hasil parsial.
- Kontrak `1.12.0` menambahkan checkpoint awal, per node BFS/positioning,
  setelah callback, dan sebelum hasil layout JSON dikembalikan. Progress BFS
  radial memakai processed/total aktual; `max_hops` atau node disconnected
  dapat membuat stage BFS berhenti di bawah 100%, sedangkan positioning
  mencakup seluruh node hingga 100%. Varian
  `layout_graph_json_cancellable` meneruskan token; invalid request/parameter
  dan resource limit dipetakan ke `InvalidInput`, cancellation ke
  `FfiError::Cancelled`. Tidak ada hasil parsial yang dipublikasikan.
- Hasil batal adalah error khusus `Cancelled`, dapat dibedakan dari Failed.
  Hasil parsial tidak pernah dipublikasikan sebagai hasil final; khusus
  OpenAlex, hasil parsial server ditandai eksplisit `partial = true`.

## 3. Error taxonomy

Setiap crate mendefinisikan error enum sendiri dengan `thiserror`, lalu
facade memetakannya. Pola:

| Crate | Error utama |
|---|---|
| bibsna-model | `ModelError::{Cancelled, InvalidInput, LimitExceeded, Serialization}` |
| bibsna-ingest | `IngestError::{Cancelled, LimitExceeded, Parse{line,message}, Io, Network{kind}, InvalidUrl, HttpStatus(u16), ResponseTooLarge, Json}` |
| bibsna-nlp | `NlpError::{Cancelled, InvalidInput, CircularThesaurus, ConflictingThesaurus}` |
| bibsna-netgen | `NetgenError::{Cancelled, InvalidInput, LimitExceeded}` |
| bibsna-algo | `AlgoError::{Cancelled, InvalidGraph, InvalidWeight, InvalidParameter, LimitExceeded, NotConverged}` |
| bibsna-stats | `StatsError::{Cancelled, InvalidInput, InsufficientData}` |
| bibsna-render | `RenderError::{Cancelled, InvalidInput, ExportFailed}` |
| bibsna-db | `DbError::{Cancelled, Sqlite(rusqlite::Error), Migration{found, required}, LimitExceeded}` |
| bibsna-core | `CoreError` memetakan semua di atas + `Cancelled`; `EngineConfigError::{InvalidThreadCount, ThreadCountExceeded, PoolBuild}` untuk konfigurasi pool |
| bibsna-ffi | `FfiError` (aman UI; panic → `Panic`) |

Aturan keras:

- Pesan error tidak pernah memuat API key, konten abstrak penuh, atau daftar
  penulis. URL pada error OpenAlex tidak memuat kredensial (key dikirim via
  header, bukan query). Error input/limit OpenAlex di FFI dipetakan ke
  `InvalidInput`; transport, HTTP status, dan response parse dipetakan ke
  `Internal`; cancellation tetap `Cancelled`.
- Baris/record yang gagal pada parser format baris dilaporkan dalam
  `ImportReport.failed_rows` / warnings — bukan panic dan bukan pengabaian diam-diam.
- API network/NLP aditif 1.5.0 memetakan invalid input, thesaurus invalid, dan
  resource limit relevan ke `InvalidInput` di FFI. `NetgenError::Cancelled`
  dipetakan ke `Cancelled`; mapping error method legacy tidak diubah.
- API CSV mapping/anonymization aditif 1.6.0 memetakan `InvalidInput` dan limit
  input ke `InvalidInput`, sedangkan cancellation tetap `Cancelled`. Error
  legacy `import_papers_summary_json` dan method lain tidak diubah.
- Kontrak `1.7.0` memetakan `EngineConfigError::InvalidThreadCount` dan
  `ThreadCountExceeded` ke `FfiError::InvalidInput`; kegagalan build pool
  (`PoolBuild`) ke `FfiError::Internal`. Constructor UniFFI `new` mengembalikan
  error tersebut sebelum engine digunakan. API Rust legacy yang infallible
  menyimpan error inisialisasi dan mengembalikannya pada operasi berikutnya,
  bukan panic. Tidak ada fallback ke global pool yang menyembunyikan error.
- Kontrak `1.8.0` memetakan invalid bipartite JSON/mode/weight dan limit resource
  ke `FfiError::InvalidInput`; cancellation tetap `FfiError::Cancelled`. Error
  tidak mengembalikan Graph parsial sebagai hasil final.
- Kontrak `1.9.0` memetakan invalid `.map` JSON/layout/nilai/header dan limit
  resource ke `FfiError::InvalidInput`; `RenderError::Cancelled` dan token
  cancellation tetap `FfiError::Cancelled`. Ekspor node-only tidak mengklaim
  edge atau atribut yang tidak didukung sebagai hasil lossless.
- Kontrak `1.10.0` memetakan JSON review yang malformed, ID/kandidat/keputusan
  yang tidak valid, kontradiksi transitive, dan limit resource ke
  `FfiError::InvalidInput`; cancellation tetap `FfiError::Cancelled`. Tidak ada
  hasil parsial yang dipublikasikan sebagai keputusan final.
- Kontrak `1.11.0` memetakan papers/config JSON kandidat yang malformed serta
  invalid input dan limit dedup CORE ke `FfiError::InvalidInput`; cancellation
  tetap `FfiError::Cancelled`. Envelope kandidat tidak mengubah error method
  legacy review atau automatic dedup.
- Kontrak `1.12.0` memetakan layout request JSON/parameter dan limit graph ke
  `FfiError::InvalidInput`; cancellation tetap `FfiError::Cancelled`. Error
  method analyze legacy tidak diubah.
- Metrik yang tidak terdefinisi dikembalikan sebagai `None` + status
  (`MetricResult.status`), bukan `0.0` palsu dan bukan error kecuali input
  memang tidak valid.

## 4. Logging

Core tidak menginisialisasi logger global. Bila UI menyediakan logger,
kontraknya: level tersedia, redaction wajib untuk secret, tidak mencetak
abstrak penuh secara default. Core sendiri bebas logging produksi.
