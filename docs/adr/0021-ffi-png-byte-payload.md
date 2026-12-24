# ADR-0021 — FFI PNG DPI byte payload

- Status: Accepted
- Date: 2026-12-24

## Context

Core `BibSnaEngine::render_map_with_dpi` mengembalikan PNG sebagai `Vec<u8>`,
sedangkan permukaan FFI v1 sebelumnya hanya memiliki input/output JSON string.
Handoff UI memilih owned byte payload agar Android dapat menerima `ByteArray`
tanpa base64 atau path file. Kontrak UI juga mensyaratkan varian cancellable
serta batas output 64 MiB. Core hanya mengembalikan byte; UI bertanggung jawab
menulis output melalui SAF di Android atau penulisan atomik di Windows.

## Decision

- Tambahkan dua method aditif:
  `render_map_png_dpi(graph_json, positions_json, clusters_json, dpi)` dan
  `render_map_png_dpi_cancellable(..., token: Arc<FfiCancellationToken>)`.
  Keduanya mengembalikan `Result<Vec<u8>, FfiError>` pada boundary Rust.
- `graph_json` dan `positions_json` adalah JSON. `clusters_json` adalah
  `Option<String>` berisi JSON array yang harus selaras dengan `graph.nodes`.
  `None` berarti semua node memakai cluster default renderer yang sama (satu
  komunitas). Tidak ada parameter weight baru pada kontrak ini.
- Method mendelegasikan ke `BibSnaEngine::render_map_with_dpi` dengan
  `MapFormat::Png` dan `weights=None`; `PngOptions` default facade tetap dipakai:
  960×720 logical pixel pada 96 DPI dengan background putih. DPI eksplisit hanya
  untuk PNG; SVG/PDF tidak diubah.
- Varian cancellable memeriksa token sebelum render dan lagi sesudah render.
  Tidak ada progress per tile; renderer tidak diklaim dapat dihentikan di tengah
  rasterisasi. Method non-cancellable memakai token segar.
- Output adalah owned PNG byte buffer, bukan base64 dan bukan path. Pada binding
  Kotlin UniFFI `0.32.2`, owned bytes dipetakan ke `ByteArray`.
- Output maksimal **64 MiB** (`64 * 1024 * 1024` byte). Jika panjang melebihi
  batas, boundary FFI mengembalikan `FfiError::InvalidInput` sebelum byte
  dikembalikan; output tidak dipotong diam-diam. Tepat 64 MiB tetap diizinkan.
  Batas safe-pixel renderer yang sudah ada tetap berlaku: maksimal 100.000.000
  pixel sebelum alokasi canvas.
- Signature, perilaku, dan envelope method legacy tetap dipertahankan.
  `contract_version()` tetap **1.2.0** sesuai keputusan sesi ini; tidak ada bump
  versi, release, atau tag baru yang diklaim.

## Alternatives considered

- Base64 dalam JSON dan path file ditolak sesuai pilihan byte payload.
- Mengubah method legacy untuk menambah parameter weight, token, atau batas
  ditolak; semua perubahan berada pada method aditif baru.
- Progress per tile dan cancellation di tengah rasterisasi ditunda karena tidak
  disediakan oleh renderer saat ini.

## Consequences

Konsumen Android baru dapat menerima PNG langsung sebagai byte array dan memilih
varian cancellable tanpa mengubah konsumen JSON lama. Biaya alokasi, transfer
byte, dan kemungkinan render yang melebihi 64 MiB tetap nyata; API ini bukan
benchmark transport, bukan bukti konsumsi UI, dan bukan SLO.

## Risks / Validation

Unit test FFI memeriksa signature PNG, dimensi 300 DPI, chunk `pHYs`, equivalensi
`None` cluster dengan cluster nol, kesetaraan varian cancellable, token yang sudah
dibatalkan, malformed input, DPI nol, panjang array yang tidak selaras, dan batas
64 MiB pada helper validasi. CI `ci-rust`, `ci-ffi-check`, `ci-windows`, dan
`ci-android-arm64` serta bindgen Kotlin harus lulus pada head final; run ID
dicatat pada PR #13 dan Status Board #2. Tidak ada klaim emulator/perangkat
sebelum verifikasi runtime tersebut.
