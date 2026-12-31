# AGENT-RESEARCH — Kontrak UniFFI `res-ffi` (v0.3.0)

**Status:** Kontrak v0.3.0. **Owner:** AGENT-RESEARCH.
Library: `libres_ffi.so` (ABI `arm64-v8a`, 16 KB page alignment). Terpisah total dari
`libbibsna_ffi.so` milik AGENT-CORE (tidak ada simbol bersama).

Perubahan dari v0.2.0: objek stateful `ResearchEngineHandle` (§12 prompt) dengan
semantik `shutdown()` dan pembatalan dari thread mana pun; ekspor bebas tetap ada untuk
pemanggilan sekali pakai. Perubahan dari v0.1.0: listener progres (`ProgressListener`,
`res_topic_model_with_progress`), `FfiError` memiliki varian `InvalidInput` dan `Cancelled`,
dan `res_contract_version` = `"0.2.0"`.

> Catatan versi: rantai `PR #89` masih memuat `res_contract_version() == "0.2.0"` di kode.
> Bump string versi ke `"0.3.0"` dilakukan bersamaan dengan rilis berikutnya agar tag lama
> tetap dapat direproduksi terhadap kontrak ini.

## Ekspor bebas (v0.3.0)

| Fungsi | Parameter | Hasil | Catatan |
| --- | --- | --- | --- |
| `res_core_version` | — | `String` | Versi `res-core`. |
| `res_contract_version` | — | `String` | `"0.2.0"` (lihat catatan versi di atas). |
| `res_self_check_json` | — | `Result<String, FfiError>` | JSON `{"items":[{name, ok, detail}...]}`, 12 item. |
| `res_normalise_affiliation` | `raw: String` | `Result<String, FfiError>` | Kunci pencocokan afiliasi (M4 butir 8). |
| `res_topic_model_json` | `method`, `docs_json`, `k: u32`, `iterations: u32`, `seed: u64`, `n_terms: u32` | `Result<String, FfiError>` | Tanpa progres. Membuka engine in-memory baru per panggilan. |
| `res_topic_model_with_progress` | sama dengan di atas, ditambah `listener: ProgressListener` | `Result<String, FfiError>` | Sama, plus progres ke listener (lihat di bawah). |

## Objek `ResearchEngineHandle` (v0.3.0, §12)

Objek UniFFI stateful: memiliki satu `ResearchEngine`, satu **token root bersama** untuk
semua job yang dimulai lewat handle, dan flag shutdown.

| Metode | Parameter | Hasil | Catatan |
| --- | --- | --- | --- |
| `ResearchEngineHandle.new_in_memory()` | — | `Result<Self, FfiError>` | Konstruktor. DB in-memory baru. |
| `ResearchEngineHandle.open(db_path)` | `db_path: String` | `Result<Self, FfiError>` | Konstruktor. Kosong = in-memory; selainnya dibuka/dimigrasi. |
| `version()` / `contract_version()` | — | `String` | Tetap tersedia setelah shutdown. |
| `is_shutdown()` / `running_jobs()` | — | `bool` / `u32` | Status handle. |
| `cancel_running_work()` | — | `Result<u32, FfiError>` | Membatalkan token root (satu arah). Mengembalikan jumlah job berjalan. Handle tetap terbuka untuk panggilan non-job. |
| `shutdown()` | — | `()` | Idempoten. Membatalkan token root dan menolak panggilan berikutnya (`InvalidInput`). Listener per panggilan dilepas saat panggilan unwind, sehingga tidak ada callback yang dapat menyala setelah `shutdown()` kembali. |
| `self_check_json()` | — | `Result<String, FfiError>` | Sama dengan ekspor bebas pada engine handle. |
| `normalise_affiliation(raw)` | `raw: String` | `Result<String, FfiError>` | Sama dengan ekspor bebas. |
| `topic_model_json(...)` | sama dengan ekspor bebas | `Result<String, FfiError>` | Job memakai token root handle; dapat dibatalkan dari thread mana pun. |
| `topic_model_with_progress(..., listener)` | sama, ditambah listener | `Result<String, FfiError>` | Listener boleh memanggil `cancel_running_work()`/`shutdown()` dari dalam callback. |
| `openalex_request_plan_json(dois_json, batch_size)` | `dois_json: String` (array JSON string DOI), `batch_size: u32` | `Result<String, FfiError>` | Perencanaan URL murni (tanpa jaringan), JSON array string. |
| `meta_leave_one_out_json(labels_json, effects_json)` | `labels_json`: array JSON string; `effects_json`: `[[estimate, variance], ...]` | `Result<String, FfiError>` | Leave-one-out T3-10. Hasil: array `{"omitted","estimate","ci_low","ci_high","i2"}`. Job memakai token root handle. |

`docs_json` = JSON array `[{"id": str, "year": int|null, "text": str}]`, maks. 16 MiB.
Hasil JSON `{"doc_ids":[..],"topics":[[[term,weight],..],..],"doc_topic":[[..],..]}`. Nilai NaN ditulis `null`.

## Galat (`FfiError`)

| Varian | Kode kontrak | Makna |
| --- | --- | --- |
| `Panic` | — | Panic ditangkap di batas (RES-HC-12). |
| `Internal(String)` | — | Kegagalan internal (basis data, dan sejenisnya) dengan pesan diagnostik. |
| `InvalidInput(String)` | `invalid_input` | Input melanggar prasyarat: JSON tidak valid, metode tidak dikenal, field dokumen salah tipe. Pesan menyebut field. |
| `Cancelled` | `cancelled` | Dibatalkan lewat token. |

Pesan tidak memuat secret. Kode dari rancangan (`prisma_balance`, `boolean_syntax`, `numeric`,
`render`, `invalid_dpi`, `too_large`) **belum** dapat dijangkau dari FFI v0.2.0, karena tidak ada
ekspor yang memanggil crate terkait; kode itu akan ditambahkan bersama ekspornya.

## Progres dan pembatalan

- `ProgressListener` adalah callback interface UniFFI: `fn on_progress(&self, fraction: f64)`.
  Nilai berada di `0.0..=1.0`, dibatasi oleh throttle facade (sekitar 250 ms), dan run yang
  sukses selalu diakhiri `1.0`.
- Listener dipanggil dari thread komputasi. Callback harus singkat dan tidak memblokir lama.
- Pembatalan dari thread lain/unaman kini tersedia melalui handle: `cancel_running_work()`
  membatalkan token root yang dipakai semua job handle (satu arah; job berikutnya langsung
  `Cancelled`), dan `shutdown()` menutup handle. Umur listener adalah per panggilan —
  objek `Box<dyn ProgressListener>` dimiliki ekspor selama panggilan berjalan dan dilepas
  ketika panggilan kembali, sehingga tidak ada callback yang dapat menyala setelah
  `shutdown()` atau setelah panggilan selesai (persyaratan §12).

## Aturan boundary

1. Sinkron (ADR-0012 pola core). Payload kompleks lintas batas sebagai JSON `String`.
2. Setiap ekspor dan metode handle dibungkus panic guard `catch_unwind` → `FfiError::Panic` (RES-HC-12).
3. Pesan tidak memuat secret.
4. Listener hanya satu jenis (`ProgressListener`), berumur per panggilan. Tidak ada event bus.
5. Binding Kotlin dibangkitkan di CI dengan `res-uniffi-bindgen generate --library ... --language kotlin`.

## Verifikasi CI (`ci-research-ffi.yml`)

- Build `res-ffi` untuk `aarch64-linux-android` (cargo-ndk, API 26).
- `llvm-readelf -l` — setiap segmen LOAD align ≥ 0x4000.
- Generasi binding Kotlin menghasilkan minimal satu `.kt`.
- Windows `x86_64-pc-windows-msvc`: `cargo check -p res-core --locked`.
- Uji unit `res-ffi`: listener menerima progres monoton yang berakhir `1.0`; metode dan JSON salah menjadi `InvalidInput`; pemetaan `CoreError` ke kode kontrak; `res_contract_version() == "0.2.0"`.
- Uji unit handle: siklus hidup `new_in_memory` → job → `cancel_running_work` (job berikut `Cancelled`, panggilan non-job tetap bekerja) → `shutdown()` (panggilan berikut `InvalidInput`, idempoten); listener yang membatalkan job dari dalam callback; `openalex_request_plan_json` dan `meta_leave_one_out_json` berbentuk JSON yang benar.
