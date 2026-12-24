# AGENT-RESEARCH — Kontrak UniFFI `res-ffi` (v0.1.0)

**Status:** Draft kontrak v0.1.0. **Owner:** AGENT-RESEARCH.
Library: `libres_ffi.so` (ABI `arm64-v8a`, 16 KB page alignment). Terpisah total dari
`libbibsna_ffi.so` milik AGENT-CORE (tidak ada simbol bersama).

## Ekspor (v0.1.0)

| Fungsi | Parameter | Hasil | Catatan |
| --- | --- | --- | --- |
| `res_core_version` | — | `String` | Versi `res-core`. |
| `res_contract_version` | — | `String` | `"0.1.0"`. |
| `res_self_check_json` | — | `Result<String, FfiError>` | JSON `{"items":[{name, ok, detail}...]}`. |

## Aturan boundary

1. Sinkron (ADR-0012 pola core). Payload kompleks lintas batas sebagai JSON `String`.
2. Setiap ekspor dibungkus panic guard `catch_unwind` → `FfiError::Panic` (RES-HC-12).
3. `FfiError` = `Panic | Internal(String)`. Pesan tidak memuat secret.
4. Tidak ada listener event di v0.1.0; event dan progres ditambahkan bersama API berat (M2+).
5. Binding Kotlin dibangkitkan di CI dengan `res-uniffi-bindgen generate --library ... --language kotlin`.

## Verifikasi CI (`ci-research-ffi.yml`)

- Build `res-ffi` untuk `aarch64-linux-android` (cargo-ndk, API 26).
- `llvm-readelf -l` — setiap segmen LOAD align ≥ 0x4000.
- Generasi binding Kotlin menghasilkan minimal satu `.kt`.
- Windows `x86_64-pc-windows-msvc`: `cargo check -p res-core --locked`.
