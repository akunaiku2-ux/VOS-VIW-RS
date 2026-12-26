# Benchmark throughput import tujuh format — master §26 increment

Status: **verified from one actual GitHub Actions dispatch**. Angka berikut dibaca
from annotation CI aktual, bukan estimasi. Bukti ini bersifat observasional untuk
runner tersebut, bukan SLO atau baseline lintas perangkat.

## Scope dan fixture

- Test ignored `scale_import_throughput_matrix` berada di
  `rust/crates/bibsna-core/tests/import_throughput_matrix.rs` dan memanggil publik
  `BibSnaEngine::import_papers` untuk PubMed XML, EndNote XML, CSV, RIS, BibTeX,
  MEDLINE NBIB, dan EndNote Tagged.
- Fixture sintetis deterministik memakai **20.000 record** untuk PubMed XML,
  EndNote XML, CSV, dan RIS, serta **50.000 record** untuk BibTeX, MEDLINE NBIB,
  dan EndNote Tagged. Setiap record mempunyai title, author, tahun, dan DOI unik.
  Tidak ada network access, deduplication, atau fixture bibliographic nyata yang
  diklaim.
- Setiap kasus mempunyai satu warm-up dan tiga measured samples. Konstruksi
  fixture, validasi hasil, dan serialisasi untuk pemeriksaan determinisme berada
  di luar region timing; yang diukur adalah panggilan facade import.
- Correctness memeriksa jumlah paper/report, rejection count, title dan DOI
  pertama/terakhir. Serialisasi paper dibandingkan lintas run untuk determinism.

## Bukti aktual

Dispatch [`52006080266`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52006080266)
on head `88181ef4b6330d9af9f8d2c89967a3b8f826399d`, job
[`160797761624`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52006080266/job/160797761624)
(`Scale, PNG DPI, and import benchmarks (opt-in)`), berstatus **SUCCESS**. Push CI
`52006080969` pada head yang sama juga **SUCCESS**. Gate CI melaporkan
`seven-format import throughput matrix completeness passed: 21 samples, 7 formats`.

Semua nilai waktu dalam detik; satu warm-up tidak dihitung sebagai measured sample.
`stddev` adalah population standard deviation dari tiga measured samples.

| Format | Records | Input bytes | Runs | Min (s) | Mean (s) | Max (s) | Range (s) | Stddev (s) | Mean records/s |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| PubMed XML | 20.000 | 10.146.707 | 3 | 2.343591403 | 2.355992568 | 2.378231798 | 0.034640395 | 0.015760285 | 8488.991 |
| EndNote XML | 20.000 | 5.366.700 | 3 | 1.241044387 | 1.243765157 | 1.247984074 | 0.006939687 | 0.003024692 | 16080.206 |
| CSV | 20.000 | 1.246.705 | 3 | 0.124092761 | 0.124596585 | 0.125246400 | 0.001153639 | 0.000482152 | 160518.044 |
| RIS | 20.000 | 2.086.670 | 3 | 0.163821008 | 0.164563049 | 0.165676325 | 0.001855317 | 0.000801628 | 121533.966 |
| BibTeX | 50.000 | 5.805.560 | 3 | 0.988407209 | 0.990394353 | 0.992985542 | 0.004578333 | 0.001917279 | 50484.941 |
| MEDLINE NBIB | 50.000 | 5.305.560 | 3 | 0.427639365 | 0.437419331 | 0.445346840 | 0.017707475 | 0.007346762 | 114306.791 |
| EndNote Tagged | 50.000 | 4.766.670 | 3 | 0.362539304 | 0.363294959 | 0.363918192 | 0.001378888 | 0.000570663 | 137629.215 |

Summary melaporkan `correctness=passed` dan `deterministic=true` untuk ketujuh
format. Nilai tabel memakai titik desimal seperti summary CI; pemisah ribuan hanya
digunakan pada kolom records dan input bytes.

## Reproduksi

Commit sumber run: `88181ef4b6330d9af9f8d2c89967a3b8f826399d`.

```text
cargo test -p bibsna-core --locked --test import_throughput_matrix -- --ignored scale_import_throughput_matrix --nocapture
```

Dispatch menggunakan input `benchmark=true` pada workflow `ci-rust`.

## Batas klaim

- Fixture hanya sintetis; fixture bibliographic nyata berskala, deduplication,
  network access, dan performa lintas runner belum dibuktikan oleh matrix ini.
- Satu dispatch/runner dan tiga sampel per format tidak membentuk interval
  kepercayaan, SLO, atau baseline regresi lintas runner.
- Peak memory, CPU utilization, dan allocation count yang diisolasi per operasi
  tetap **not-started**. Resource usage process-level untuk RIS yang terpisah
  dicatat di [`resource-usage.md`](resource-usage.md); metrik itu tidak dipakai
  sebagai pengukuran isolated untuk ketujuh format.
- Cancellation latency tujuh format dicatat terpisah di
  [`import-cancellation-matrix.md`](import-cancellation-matrix.md). Matrix ini
  hanya mengukur import tanpa cancellation.
- Cakupan penuh performance gate master §26 tetap **not-started**; bukti ini
  menutup synthetic cross-format wall-clock/throughput untuk ukuran fixture di
  atas, bukan seluruh workload, dataset nyata, atau resource metric.
