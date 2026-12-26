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
  EndNote XML 20.000 record (5.366.700 byte), dan CSV 100.000 record
  (6.366.705 byte). Tidak ada network access, deduplication, atau fixture
  bibliographic nyata yang diklaim.
- Setiap format mempunyai delay `1 ms`, `5 ms`, dan `20 ms`, dengan satu
  warm-up dan tiga measured samples. Total terdapat **27 measured samples dan 9
  case-delay combinations**, ditambah **9 warm-up runs**.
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

Dispatch CI menggunakan input `cancellation=true`; job benchmark Louvain dan
import tetap berjalan pada job yang sama, tetapi gate log-nya terpisah.

## Bukti aktual

Dispatch [`51920601025`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51920601025)
on head `f28a58308ab0c31dd22d4c5e30e3c243c0933be7`, job
`160526687533` (`Cancellation latency benchmark (opt-in)`), berstatus
**SUCCESS**. Gate CI melaporkan:

```text
paper-import cancellation matrix completeness passed: 27 samples, 9 cases
cancellation matrix completeness passed: 9 samples, 3 cases
```

Semua sembilan summary import melaporkan `correctness=passed` dan
`cancelled=true`. Nilai berikut dalam detik dan dihitung dari tiga measured
samples pada case-delay yang sama; `Cancel range` adalah `max − min` cancellation
latency.

| Format | Delay | Total min–max | Total mean | Cancel min–max | Cancel mean | Cancel range |
|---|---|---:|---:|---:|---:|---:|
| PubMed XML | 1 ms | 0.162191225–0.162689916 | 0.162361602 | 0.161071267–0.161585652 | 0.161250900 | 0.000514385 |
| PubMed XML | 5 ms | 0.163281276–0.173214229 | 0.169688796 | 0.158159541–0.168096414 | 0.164563943 | 0.009936873 |
| PubMed XML | 20 ms | 0.163027835–0.172460493 | 0.166393268 | 0.142723560–0.152349163 | 0.146213087 | 0.009625603 |
| EndNote XML | 1 ms | 0.085830227–0.090268057 | 0.087653313 | 0.084723566–0.089155344 | 0.086544758 | 0.004431778 |
| EndNote XML | 5 ms | 0.086947956–0.087335776 | 0.087120594 | 0.081817607–0.082051400 | 0.081947006 | 0.000233793 |
| EndNote XML | 20 ms | 0.085569495–0.086433994 | 0.086049230 | 0.065433723–0.066318461 | 0.065922076 | 0.000884738 |
| CSV | 1 ms | 0.001186028–0.001273083 | 0.001230349 | 0.000103178–0.000199350 | 0.000153553 | 0.000096172 |
| CSV | 5 ms | 0.005503236–0.005524350 | 0.005516193 | 0.000414581–0.000430850 | 0.000422262 | 0.000016269 |
| CSV | 20 ms | 0.021424581–0.021493933 | 0.021468509 | 0.001325065–0.001390650 | 0.001367950 | 0.000065585 |

Raw log diunggah sebagai artifact `benchmark-import-cancellation-latency-log`
(artifact ID `17901557134`); ringkasan di atas diambil dari annotation
check-run GitHub. Artifact tidak di-download secara terpisah pada lingkungan
ini. Matrix Louvain pada dispatch yang sama juga lulus gate **9 sampel/3
case**.

## Batas klaim

- Satu runner dan fixture sintetis tidak menjadi baseline, interval kepercayaan,
  atau SLO. Variasi scheduling dan beban runner dapat material; XML juga dapat
  menghabiskan waktu pada allocation/traversal awal sebelum checkpoint berikutnya.
- Peak memory, CPU utilization, allocation count, fixture bibliographic nyata,
  cancellation RIS dan format import lain, serta variasi lintas beberapa
  run/runner tetap `not-started`.
- Cakupan penuh performance gate master §26 tetap `not-started`; matrix ini
  hanya menutup increment cooperative cancellation untuk paper import yang
  disebut di atas.
