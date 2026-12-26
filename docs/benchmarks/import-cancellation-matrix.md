# Paper-import cancellation latency matrix — master §26 increment

Status: **verified from one actual GitHub Actions dispatch**. Angka berikut
dibaca dari annotation CI, bukan dari estimasi atau durasi job. Bukti ini
bersifat observasional untuk runner tersebut, bukan SLO atau baseline lintas
perangkat.

## Scope dan fixture

- Test ignored `scale_import_cancellation_latency` berada di
  `rust/crates/bibsna-core/tests/import_cancellation_matrix.rs` dan memanggil
  publik `BibSnaEngine::import_papers`.
- Fixture sintetis deterministik: PubMed XML 20.000 record (10.146.707 byte),
  EndNote XML 20.000 record (5.366.700 byte), CSV 100.000 record
  (6.366.705 byte), dan RIS 20.000 record (2.086.670 byte). Tidak ada network
  access, deduplication, atau fixture bibliographic nyata yang diklaim.
- Setiap format mempunyai delay `1 ms`, `5 ms`, dan `20 ms`, dengan satu
  warm-up dan tiga measured samples. Total terdapat **36 measured samples dan
  12 case-delay combinations**, ditambah **12 warm-up runs**.
- RIS menggunakan checkpoint kooperatif setiap 256 baris, progress berbasis
  byte, dan pemeriksaan token setelah progress callback. Test unit menutup
  pre-cancelled token serta cancellation yang diminta oleh intermediate
  progress event. Signature publik dan `CONTRACT_VERSION` tidak berubah.
- Thread canceller mengambil timestamp segera sebelum `CancellationToken::cancel()`.
  `total_secs` mengukur panggilan facade import sampai kembali;
  `cancel_latency_secs` mengukur timestamp request cancellation sampai import
  kembali dengan error terstruktur `Cancelled`. Fixture generation berada di
  luar region timing. Scheduling runner menentukan checkpoint yang tercapai;
  timing tidak diklaim deterministik.

## Reproduksi

```text
cargo test -p bibsna-core --locked --test import_cancellation_matrix -- --ignored scale_import_cancellation_latency --nocapture
```

Dispatch CI menggunakan input `cancellation=true`; job benchmark Louvain,
layout, dan paper-import tetap berjalan pada job yang sama, tetapi gate log-nya
terpisah. Recording RIS mempunyai step annotation tersendiri agar seluruh
tiga summary RIS tidak terpotong oleh batas annotation GitHub per step.

## Bukti aktual

Dispatch [`51930122092`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51930122092)
on head `f2fb601779c206ead6497edb124772bad8415a53`, job
`160557485119` (`Cancellation latency benchmark (opt-in)`), berstatus
**SUCCESS**. Gate CI melaporkan:

```text
paper-import cancellation matrix completeness passed: 36 samples, 12 cases
paper-import ris completeness passed: 9 samples, 3 cases
paper-import csv completeness passed: 9 samples, 3 cases
paper-import endnote_xml completeness passed: 9 samples, 3 cases
paper-import pubmed_xml completeness passed: 9 samples, 3 cases
layout cancellation matrix completeness passed: 27 samples, 9 cases
cancellation matrix completeness passed: 9 samples, 3 cases
```

Seluruh dua belas summary import melaporkan `correctness=passed` dan
`cancelled=true`. Nilai berikut dalam detik dan dihitung dari tiga measured
samples pada case-delay yang sama; `Cancel range` adalah `max − min`
cancellation latency.

| Format | Delay | Total min–max | Total mean | Cancel min–max | Cancel mean | Cancel range |
|---|---|---:|---:|---:|---:|---:|
| PubMed XML | 1 ms | 0.180595578–0.181147719 | 0.180779692 | 0.179431053–0.179985741 | 0.179632109 | 0.000554688 |
| PubMed XML | 5 ms | 0.180178520–0.180693411 | 0.180514740 | 0.175039449–0.175579677 | 0.175364964 | 0.000540228 |
| PubMed XML | 20 ms | 0.179979707–0.180771180 | 0.180254779 | 0.159794698–0.160624970 | 0.160095252 | 0.000830272 |
| EndNote XML | 1 ms | 0.090077723–0.098317582 | 0.093000337 | 0.088929639–0.097154450 | 0.091851378 | 0.008224811 |
| EndNote XML | 5 ms | 0.090134911–0.090853243 | 0.090405203 | 0.084973313–0.085700692 | 0.085239278 | 0.000727379 |
| EndNote XML | 20 ms | 0.089501679–0.090546606 | 0.090125741 | 0.069346340–0.070343582 | 0.069951491 | 0.000997242 |
| CSV | 1 ms | 0.001176294–0.001287072 | 0.001221392 | 0.000081491–0.000163737 | 0.000117225 | 0.000082246 |
| CSV | 5 ms | 0.005335582–0.005402128 | 0.005377418 | 0.000245133–0.000302256 | 0.000282544 | 0.000057123 |
| CSV | 20 ms | 0.021085306–0.021235409 | 0.021174551 | 0.000971488–0.001119574 | 0.001052519 | 0.000148086 |
| RIS | 1 ms | 0.001261885–0.001351454 | 0.001312491 | 0.000169751–0.000251721 | 0.000216980 | 0.000081970 |
| RIS | 5 ms | 0.005372352–0.005488360 | 0.005438276 | 0.000283205–0.000391404 | 0.000343409 | 0.000108199 |
| RIS | 20 ms | 0.021004765–0.021214770 | 0.021090736 | 0.000869644–0.001104641 | 0.000960339 | 0.000234997 |

Raw log diunggah sebagai artifact `benchmark-import-cancellation-latency-log`
(artifact ID `17905261310`); ringkasan di atas diambil dari annotation
check-run GitHub. Artifact tidak di-download secara terpisah pada lingkungan
ini. Matrix Louvain dan layout pada dispatch yang sama juga lulus gate masing-masing
**9 sampel/3 case** dan **27 sampel/9 case**.

## Batas klaim

- Satu runner dan fixture sintetis tidak menjadi baseline, interval kepercayaan,
  atau SLO. Variasi scheduling dan beban runner dapat material; XML juga dapat
  menghabiskan waktu pada allocation/traversal awal sebelum checkpoint berikutnya.
- Peak memory, CPU utilization, dan allocation count yang diisolasi per
  operasi/cancellation, fixture bibliographic nyata, cancellation untuk
  BibTeX/MEDLINE NBIB/EndNote Tagged, serta variasi lintas beberapa run/runner
  tetap `not-started`. Resource usage process-level untuk import RIS non-cancellation
  tersedia di [`resource-usage.md`](resource-usage.md).
- Cakupan penuh performance gate master §26 tetap `not-started`; matrix ini
  hanya menutup increment cooperative cancellation untuk empat format paper
  import yang disebut di atas.
