# ADR-0012 — FFI boundary dan UniFFI API

- Status: Accepted
- Date: 2026-12-24

## Context
Android companion `arm64-v8a` via UniFFI 0.32.2 (terverifikasi). Permukaan harus minimal, error aman-UI, panic-safe, dan tidak menahan objek UI (master §20).

## Decision
- `bibsna-ffi` cdylib/staticlib/rlib dengan `uniffi::setup_scaffolding!()`; generator lokal `bibsna-uniffi-bindgen` (feature `cli`).
- Permukaan v1 sinkron & kecil: object `FfiEngine`, object `FfiCancellationToken`, record laporan, enum `FfiError`. Input data batch melewati JSON string v1; output owned-byte untuk PNG DPI aditif diatur secara terpisah pada ADR-0021.
- Seluruh entry point dibungkus `std::panic::catch_unwind` (AssertUnwindSafe) yang memetakan panic ke `FfiError::Panic` generik; input divalidasi dengan ResourceLimits sebelum menyentuh core.
- Android build di CI memakai cargo-ndk + linker flags 16 KB dan verifikasi `llvm-readelf` per LOAD segment; binding Kotlin dihasilkan CI dari .so yang baru dibangun.
- Import file v1 menerima teks dari lapisan Kotlin; read_file_fd ditunda.

## Alternatives considered
- Async UniFFI penuh pada v1 (ditunda: kompleksitas scheduler/listeners; token cancellation sinkron memenuhi kontrak fungsional).
- JNI manual (ditolak: UniFFI adalah keputusan master).

## Consequences
Permukaan stabil dan dapat diuji di CI tanpa emulator. Keterbatasan (async/fd) dinyatakan — bukan disembunyikan.

## Risks / Validation
Validasi: cargo check windows untuk bibsna-core, Android build + readelf + bindgen output check di ci-ffi-check.
