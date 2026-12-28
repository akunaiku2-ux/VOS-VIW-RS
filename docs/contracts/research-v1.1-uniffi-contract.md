# AGENT-RESEARCH — Kontrak UniFFI v1.1.0 (subset mobile `libres_ffi.so`, TANPA `readstat`)

**Status:** Kontrak **v1.1.0**, dibekukan bersama `research-contract-v1.1.0`.
**Owner:** AGENT-RESEARCH. Library: `libres_ffi.so` (ABI `arm64-v8a`, 16 KB page
alignment), terpisah total dari `libbibsna_ffi.so` milik AGENT-CORE.
`res_contract_version()` kini `"1.1.0"` (bump dari `"0.2.0"` yang tertinggal di kode
sejak v0.2.0 — lihat catatan versi pada kontrak v0.3.0). Pasangan desktop:
`docs/contracts/research-v1.1-api-spec.md`.

## Keputusan subset mobile v1.1.0

Crate v1.1.0 (`res-tabular`, `res-studio`, `res-qualviz`, `res-quality`,
`res-export-xlsx`, `res-cli`) **tidak menambah ekspor UniFFI baru**. Alasan yang
dibekukan: payload dataset dan berkas biner (workbook, PDF) tidak efisien dan
tidak aman sebagai JSON `String` lintas batas mobile; permukaan FFI tetap subset
ringan berikut, yang cukup untuk companion Android. Fitur T4/X tersedia penuh di
facade desktop (`ResearchEngine`) dan CLI; penambahan ekspor FFI untuk capabilities
tertentu adalah pekerjaan rilis berikutnya, bukan diam-diam pada v1.1.0.

**TANPA `readstat`:** feature `readstat` pada `res-tabular` tidak diaktifkan di
build mana pun — termasuk `res-ffi` (yang tidak bergantung langsung pada
`res-tabular`). Impor `.dta`/`.sav` ditolak di semua permukaan v1.1.0.

## Ekspor bebas (tidak berubah sejak v0.3.0)

| Fungsi | Parameter | Hasil | Catatan |
| --- | --- | --- | --- |
| `res_core_version` | — | `String` | Versi `res-core`. |
| `res_contract_version` | — | `String` | `"1.1.0"` sejak pembekuan ini. |
| `res_self_check_json` | — | `Result<String, FfiError>` | JSON `{"items":[{name, ok, detail}...]}`, 12 item; item `contract_version` membandingkan konstanta terhadap `"1.1.0"`. |
| `res_normalise_affiliation` | `raw: String` | `Result<String, FfiError>` | Kunci pencocokan afiliasi. |
| `res_topic_model_json` | `method`, `docs_json`, `k: u32`, `iterations: u32`, `seed: u64`, `n_terms: u32` | `Result<String, FfiError>` | Tanpa progres; engine in-memory baru per panggilan. |
| `res_topic_model_with_progress` | sama + `listener: ProgressListener` | `Result<String, FfiError>` | Sama, plus progres. |

## Objek `ResearchEngineHandle` (tidak berubah sejak v0.3.0)

| Metode | Parameter | Hasil | Catatan |
| --- | --- | --- | --- |
| `ResearchEngineHandle.new_in_memory()` | — | `Result<Self, FfiError>` | DB in-memory baru. |
| `ResearchEngineHandle.open(db_path)` | `db_path: String` | `Result<Self, FfiError>` | Kosong = in-memory; selainnya dibuka/dimigrasi (termasuk V002 bila berkas baru). |
| `version()` / `contract_version()` | — | `String` | `contract_version()` = `"1.1.0"`; tetap tersedia setelah shutdown. |
| `is_shutdown()` / `running_jobs()` | — | `bool` / `u32` | Status handle. |
| `cancel_running_work()` | — | `Result<u32, FfiError>` | Membatalkan token root (satu arah). |
| `shutdown()` | — | `()` | Idempoten; menolak panggilan berikutnya (`InvalidInput`). |
| `self_check_json()` | — | `Result<String, FfiError>` | Sama dengan ekspor bebas pada engine handle. |
| `normalise_affiliation(raw)` | `raw: String` | `Result<String, FfiError>` | Sama dengan ekspor bebas. |
| `topic_model_json(...)` / `topic_model_with_progress(..., listener)` | seperti ekspor bebas | `Result<String, FfiError>` | Job memakai token root handle. |
| `openalex_request_plan_json(dois_json, batch_size)` | array JSON string DOI, `u32` | `Result<String, FfiError>` | Perencanaan URL murni (tanpa jaringan). |
| `meta_leave_one_out_json(labels_json, effects_json)` | array label; `[[estimate, variance], ...]` | `Result<String, FfiError>` | Leave-one-out; hasil `{"omitted","estimate","ci_low","ci_high","i2"}`. |

`docs_json` = JSON array `[{"id": str, "year": int|null, "text": str}]`, maks. 16 MiB.
Hasil topic model JSON `{"doc_ids":[..],"topics":[[[term,weight],..],..],"doc_topic":[[..],..]}`; NaN ditulis `null`.

## Galat (`FfiError`)

Tidak berubah: `Panic` (panic ditangkap di batas, RES-HC-12), `Internal(String)`,
`InvalidInput(String)` (kode `invalid_input`), `Cancelled` (kode `cancelled`).
Pesan tidak memuat secret. Varian `CoreError::{Tabular, Studio, Xlsx}` pada facade
desktop **tidak** diekspos lewat FFI pada v1.1.0 (tidak ada ekspor yang memicu
crate terkait), sehingga tidak ada kode kontrak baru.

## Progres dan pembatalan

Tidak berubah dari v0.3.0: `ProgressListener::on_progress(fraction: f64)` dipanggil
dari thread komputasi, nilai 0.0..=1.0 dengan throttle facade (~250 ms), run sukses
selalu diakhiri `1.0`; listener berumur per panggilan dan dilepas saat panggilan
kembali — tidak ada callback yang dapat menyala setelah `shutdown()`.

## Aturan boundary

1. Sinkron; payload kompleks lintas batas sebagai JSON `String`.
2. Setiap ekspor/métode dibungkus `catch_unwind` → `FfiError::Panic` (RES-HC-12).
3. Pesan tidak memuat secret.
4. Satu jenis listener (`ProgressListener`); tidak ada event bus.
5. Binding Kotlin dibangkitkan di CI
   (`res-uniffi-bindgen generate --library ... --language kotlin`); minimal satu
   `.kt` dihasilkan.

## Verifikasi CI

- `ci-research-ffi.yml`: build `aarch64-linux-android` (cargo-ndk, API 26),
  `llvm-readelf -l` setiap segmen LOAD align ≥ 0x4000, binding Kotlin ter-generate,
  Windows `cargo check -p res-core --locked`.
- Uji unit `res-ffi`: `res_contract_version() == "1.1.0"` (bebas dan handle),
  siklus hidup handle, listener progres monoton berakhir `1.0`, JSON/method salah
  menjadi `InvalidInput`, pemetaan `CoreError`.
- `rust-version`/MSRV tetap mengacu toolchain workspace; tidak ada dependensi baru
  pada v1.1.0 untuk `res-ffi` selain turunan tidak langsung yang sudah terkunci.
