# ADR-0021 — FFI PNG DPI byte payload

- Status: Accepted
- Date: 2026-12-24

## Context

Core `BibSnaEngine::render_map_with_dpi` mengembalikan PNG sebagai `Vec<u8>`,
sedangkan permukaan FFI v1 sebelumnya hanya memiliki input/output JSON string.
Konsumen Android membutuhkan byte payload agar tidak menangani base64 atau path
file. UniFFI `0.32.2` mendukung owned `Vec<u8>`; fixture upstream Kotlin untuk
versi yang sama memetakan owned bytes ke `ByteArray`.

## Decision

- Tambahkan method aditif sinkron:
  `FfiEngine::render_png_with_dpi(graph_json, positions_json, clusters_json,
  weights_json, dpi) -> Result<Vec<u8>, FfiError>`.
- `graph_json` dan `positions_json` adalah JSON. `clusters_json` dan
  `weights_json` adalah `Option<String>`; `None` berarti array tidak diberikan,
  sedangkan string berisi array JSON yang harus selaras dengan `graph.nodes`.
  Malformed JSON dan input renderer yang invalid dikembalikan sebagai
  `FfiError::InvalidInput` untuk method baru ini.
- Method mendelegasikan ke `BibSnaEngine::render_map_with_dpi` dengan
  `MapFormat::Png`; `PngOptions` default facade tetap dipakai: 960×720 logical
  pixel pada 96 DPI dengan background putih. DPI eksplisit hanya untuk PNG;
  SVG/PDF tidak diubah atau disamarkan sebagai raster.
- Output adalah owned PNG byte buffer, bukan base64 dan bukan path. Pada
  binding Kotlin UniFFI `0.32.2`, owned bytes dipetakan ke `ByteArray`.
- Signature, perilaku, dan envelope method legacy tetap dipertahankan.
  `contract_version()` tetap `1.2.0` pada increment ini karena tidak ada
  envelope legacy yang berubah; method baru dicatat sebagai ekstensi aditif.
  Ini bukan approval release atau tag baru.
- Method ini sinkron. Tidak ada klaim token cancellation, progress callback,
  atau batas byte FFI baru. Batas safe pixel renderer yang sudah ada
  (100.000.000 pixel) tetap berlaku; pemanggil bertanggung jawab atas memory
  payload dan konsumsi UI/device runtime masih diverifikasi melalui M4.

## Alternatives considered

- Base64 dalam JSON dan path file ditolak sesuai pilihan byte payload.
- Mengubah method legacy untuk menerima token atau opsi baru ditolak karena
  akan mengubah kontrak yang sudah ada.
- Menambah cancellation/progress atau batas byte khusus FFI tanpa keputusan
  kontrak terpisah ditunda, bukan diasumsikan tersedia.

## Consequences

Konsumen Android baru dapat menerima PNG langsung sebagai byte array tanpa
mengubah konsumen JSON lama. Biaya alokasi dan transfer byte tetap nyata; API
ini bukan benchmark transport, bukan bukti konsumsi UI, dan bukan SLO.

## Risks / Validation

Unit test FFI memeriksa signature PNG, dimensi 300 DPI, chunk `pHYs`, optional
cluster/weight JSON, malformed input, DPI nol, dan panjang array yang tidak
selaras. CI `ci-rust`, `ci-ffi-check`, `ci-windows`, dan `ci-android-arm64`
serta bindgen Kotlin harus lulus pada head final; run ID dicatat pada PR #13
dan Status Board #2. Tidak ada klaim emulator/perangkat sebelum verifikasi
runtime tersebut.
