# ADR-0016 — FFI cancellation compatibility

- Status: Accepted
- Date: 2026-12-24

## Context

ADR-0012 dan draf `uniffi-contract.md` menyebutkan objek
`FfiCancellationToken`, tetapi implementasi `bibsna-ffi` v1 saat itu tidak
mengekspor objek tersebut. Entry point analisis dan impor membuat
`CancellationToken::new()` internal sehingga pemanggil Android tidak dapat
membatalkan pekerjaan. Mengubah signature method yang sudah ada akan
mengganggu konsumen dan melanggar stabilitas kontrak.

## Decision

- Tambahkan objek `FfiCancellationToken` dengan `new()`, `cancel()`, dan
  `is_cancelled()`; state memakai `CancellationToken` inti yang thread-safe.
- Tambahkan `analyze_graph_json_cancellable` dan
  `import_papers_summary_json_cancellable` sebagai API aditif. Token diteruskan
  ke facade core pada boundary kerja yang sudah didefinisikan.
- Pertahankan signature, perilaku, dan envelope JSON dari method legacy.
  Method legacy memakai token segar; varian cancellable memakai token pemanggil.
- Dokumentasikan permukaan aktual secara terpisah dari target awal UniFFI.
  Tidak ada version bump karena ekstensi ini aditif dan tidak mengubah wire
  format yang sudah dibekukan.
- Tidak ada klaim bahwa AGENT-UI telah mengonsumsi API ini. Verifikasi
  integrasi UI tetap M4 dan melalui handoff yang ada.

## Consequences

Konsumen Android dapat memilih cancellation tanpa memigrasi method legacy.
Test FFI membuktikan kesetaraan JSON, state token yang dibagikan, dan error
`Cancelled` untuk token yang sudah dibatalkan. Async UniFFI, `read_file_fd`,
serta pembersihan target-only API pada draf kontrak tetap memerlukan keputusan
kontrak terpisah.
