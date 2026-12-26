# Benchmark import RIS skala besar — master §26 increment

Status: **verified from one actual GitHub Actions dispatch**. Angka berikut dibaca
from annotation CI aktual, bukan estimasi atau durasi job. Bukti ini bersifat
observasional untuk runner tersebut, bukan SLO atau baseline lintas perangkat.

## Scope dan fixture

- Test ignored `scale_import_matrix` berada di
  `rust/crates/bibsna-core/tests/import_matrix.rs` dan memanggil publik
  `BibSnaEngine::import_papers` dengan `PaperImportFormat::Ris`.
- Fixture sintetis deterministik berisi **20.000 record RIS** dengan title,
  author, tahun, dan DOI unik. Tidak ada deduplication, network access, atau
  fixture bibliographic nyata yang diklaim.
- Konstruksi fixture, validasi hasil, dan serialisasi untuk pemeriksaan
  determinisme berada di luar region timing; yang diukur adalah panggilan facade
  import RIS. Setiap kasus mempunyai satu warm-up dan tiga measured samples.
- Correctness memeriksa jumlah paper/report, rejection count, serta DOI pertama
  dan terakhir. Serialisasi paper dibandingkan lintas run untuk determinism.

## Bukti aktual

Dispatch [`51658588958`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51658588958)
on head `0d0e5a903a35547a0969395a4baf5d4a48078f7f`, job
`159681963749` (`Scale, PNG DPI, and import benchmarks (opt-in)`), berstatus
**SUCCESS**. Gate CI melaporkan
`large RIS import matrix completeness passed: 3 samples, 1 case`.

| Records | Input bytes | Runs | Warm-up | Min (s) | Mean (s) | Max (s) | Range (s) | Mean records/s |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 20.000 | 2.086.670 | 3 | 1 | 0.190660124 | 0.194294952 | 0.199256087 | 0.008595963 | 102936.282 |

Summary melaporkan `correctness=passed` dan `deterministic=true`. Ringkasan di
atas diambil dari annotation check-run GitHub; artifact
`benchmark-import-matrix-log` diunggah oleh workflow, tetapi isi artifact tidak
diklaim telah diperiksa secara terpisah.

## Reproduksi

Commit sumber run: `0d0e5a903a35547a0969395a4baf5d4a48078f7f`.

```text
cargo test -p bibsna-core --locked --test import_matrix -- --ignored scale_import_matrix --nocapture
```

Dispatch menggunakan input `benchmark=true` pada workflow `ci-rust`.

## Batas klaim

- Fixture hanya sintetis RIS; deduplication, fixture nyata berskala, dan performa
  lintas runner belum dibuktikan oleh matrix RIS ini. Matrix throughput sintetis
  untuk ketujuh format import dicatat terpisah di
  [`import-throughput-matrix.md`](import-throughput-matrix.md).
- Satu dispatch/runner dan tiga sampel tidak membentuk interval kepercayaan,
  SLO, atau baseline regresi lintas runner.
- Peak memory, CPU utilization, dan allocation count yang diisolasi per operasi
  tetap **not-started**. Resource usage process-level untuk benchmark RIS yang
  sama telah diverifikasi pada dispatch `51936955870`; detail dan batas cakupannya
  ada di [`resource-usage.md`](resource-usage.md). Cancellation latency untuk RIS
  telah diverifikasi bersama matrix sintetis tujuh format (PubMed XML, EndNote
  XML, CSV, RIS, BibTeX, MEDLINE NBIB, dan EndNote Tagged) pada dispatch
  `52000771685` dengan 63 sampel/21 case-delay (lihat
  [`import-cancellation-matrix.md`](import-cancellation-matrix.md)). Fixture
  bibliographic nyata dan cakupan penuh performance gate master §26 tetap
  **not-started**; bukti non-cancellation ini hanya menutup import RIS sintetis
  20.000 record.
- Benchmark ini tidak menguji method FFI DPI atau memverifikasi konsumsi UI;
  boundary aditif dicatat di ADR-0021.
