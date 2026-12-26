# AGENT-RESEARCH — Kontrak UniFFI `res-ffi` (v0.1.0)

**Status:** Draft kontrak v0.1.0. **Owner:** AGENT-RESEARCH.
Library: `libres_ffi.so` (ABI `arm64-v8a`, 16 KB page alignment). Terpisah total dari
`libbibsna_ffi.so` milik AGENT-CORE (tidak ada simbol bersama).

## Ekspor (v0.1.0)

| Fungsi | Parameter | Hasil | Catatan |
| --- | --- | --- | --- |
| `res_core_version` | — | `String` | Versi `res-core`. |
| `res_contract_version` | — | `String` | `"0.1.0"`. |
| `res_self_check_json` | — | `Result<String, FfiError>` | JSON `{"items":[{name, ok, detail}...]}`, 10 item. |
| `res_normalise_affiliation` | `raw: String` | `Result<String, FfiError>` | Kunci pencocokan afiliasi (M4 butir 8). |
| `res_topic_model_json` | `method: String` (`"nmf"` \| `"lda"`), `docs_json: String`, `k: u32`, `iterations: u32`, `seed: u64`, `n_terms: u32` | `Result<String, FfiError>` | `docs_json` = JSON array `[{"id": str, "year": int\|null, "text": str}]`, maks. 16 MiB. Hasil JSON `{"doc_ids":[..],"topics":[[[term,weight],..],..],"doc_topic":[[..],..]}`. Nilai NaN ditulis `null`. |

Tanda tangan `FfiError` tidak berubah: `Panic | Internal(String)`. Pesan kesalahan
input (JSON tidak valid, metode tidak dikenal, tahun bukan bilangan bulat) dikirim
sebagai `Internal` dengan teks yang menyebut field yang salah.

## Progres dan pembatalan (v0.1.0)

- Setiap ekspor bersifat sinkron. Ekspor topic model memakai token root engine; tidak ada
  pembatalan dari thread lain melalui FFI di v0.1.0.
- Progres **tidak** diekspos ke Kotlin di v0.1.0 (tidak ada listener). Di dalam Rust,
  `ResearchEngine::topic_model_*` meneruskan progres ke callback dengan throttle 150–250 ms
  dan selalu mengirim nilai akhir `1.0` saat sukses. Listener untuk UI masuk rancangan v0.2.0.

## Aturan boundary

1. Sinkron (ADR-0012 pola core). Payload kompleks lintas batas sebagai JSON `String`.
2. Setiap ekspor dibungkus panic guard `catch_unwind` → `FfiError::Panic` (RES-HC-12).
3. `FfiError` = `Panic | Internal(String)`. Pesan tidak memuat secret.
4. Tidak ada listener event di v0.1.0; progres hanya tersedia di Rust (lihat bagian di atas).
5. Binding Kotlin dibangkitkan di CI dengan `res-uniffi-bindgen generate --library ... --language kotlin`.

## Verifikasi CI (`ci-research-ffi.yml`)

- Build `res-ffi` untuk `aarch64-linux-android` (cargo-ndk, API 26).
- `llvm-readelf -l` — setiap segmen LOAD align ≥ 0x4000.
- Generasi binding Kotlin menghasilkan minimal satu `.kt`.
- Windows `x86_64-pc-windows-msvc`: `cargo check -p res-core --locked`.
