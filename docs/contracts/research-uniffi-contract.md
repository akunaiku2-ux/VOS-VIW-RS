# AGENT-RESEARCH — Kontrak UniFFI `res-ffi` (v0.2.0)

**Status:** Kontrak v0.2.0 (`research-contract-v0.2.0`). **Owner:** AGENT-RESEARCH.
Library: `libres_ffi.so` (ABI `arm64-v8a`, 16 KB page alignment). Terpisah total dari
`libbibsna_ffi.so` milik AGENT-CORE (tidak ada simbol bersama).

Perubahan dari v0.1.0: listener progres (`ProgressListener`, `res_topic_model_with_progress`),
`FfiError` memiliki varian `InvalidInput` dan `Cancelled`, dan `res_contract_version` = `"0.2.0"`.

## Ekspor (v0.2.0)

| Fungsi | Parameter | Hasil | Catatan |
| --- | --- | --- | --- |
| `res_core_version` | — | `String` | Versi `res-core`. |
| `res_contract_version` | — | `String` | `"0.2.0"`. |
| `res_self_check_json` | — | `Result<String, FfiError>` | JSON `{"items":[{name, ok, detail}...]}`, 12 item. |
| `res_normalise_affiliation` | `raw: String` | `Result<String, FfiError>` | Kunci pencocokan afiliasi (M4 butir 8). |
| `res_topic_model_json` | `method`, `docs_json`, `k: u32`, `iterations: u32`, `seed: u64`, `n_terms: u32` | `Result<String, FfiError>` | Tanpa progres. Format `docs_json` dan hasil sama dengan v0.1.0. |
| `res_topic_model_with_progress` | sama dengan di atas, ditambah `listener: ProgressListener` | `Result<String, FfiError>` | Sama, plus progres ke listener (lihat di bawah). |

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
- Pembatalan dari thread lain belum diekspos. Ekspor topic model memakai token root engine,
  sehingga pembatalan dari UI belum tersedia di v0.2.0.

## Aturan boundary

1. Sinkron (ADR-0012 pola core). Payload kompleks lintas batas sebagai JSON `String`.
2. Setiap ekspor dibungkus panic guard `catch_unwind` → `FfiError::Panic` (RES-HC-12).
3. Pesan tidak memuat secret.
4. Listener hanya satu jenis (`ProgressListener`). Tidak ada event bus.
5. Binding Kotlin dibangkitkan di CI dengan `res-uniffi-bindgen generate --library ... --language kotlin`.

## Verifikasi CI (`ci-research-ffi.yml`)

- Build `res-ffi` untuk `aarch64-linux-android` (cargo-ndk, API 26).
- `llvm-readelf -l` — setiap segmen LOAD align ≥ 0x4000.
- Generasi binding Kotlin menghasilkan minimal satu `.kt`.
- Windows `x86_64-pc-windows-msvc`: `cargo check -p res-core --locked`.
- Uji unit `res-ffi`: listener menerima progres monoton yang berakhir `1.0`; metode dan JSON salah menjadi `InvalidInput`; pemetaan `CoreError` ke kode kontrak; `res_contract_version() == "0.2.0"`.
