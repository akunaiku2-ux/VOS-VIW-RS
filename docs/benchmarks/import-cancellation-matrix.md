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
  (6.366.705 byte), RIS 20.000 record (2.086.670 byte), BibTeX 50.000 record
  (5.805.560 byte), MEDLINE NBIB 50.000 record (5.305.560 byte), dan EndNote
  Tagged 50.000 record (4.766.670 byte). Tidak ada network access,
  deduplication, atau fixture bibliographic nyata yang diklaim.
- Setiap format mempunyai delay `1 ms`, `5 ms`, dan `20 ms`, dengan satu
  warm-up dan tiga measured samples. Total terdapat **63 measured samples dan
  21 case-delay combinations**, ditambah **21 warm-up runs**.
- RIS menggunakan checkpoint kooperatif setiap 256 baris. BibTeX memeriksa
  token setiap 4096 karakter, termasuk selama koleksi karakter awal sebelum
  scanning; MEDLINE NBIB dan EndNote Tagged memeriksa token setiap 512 baris.
  Progress intermediate memakai processed/total input dan event akhir memakai
  fraction `1.0` dengan pesan `done`. Pemindaian blok MEDLINE memakai stage
  `scan`, sedangkan parsing record/final memakai stage `import`, sehingga
  fraction tetap monoton dalam setiap stage.
- Test unit menutup pre-cancelled token, cancellation yang diminta oleh
  intermediate progress event, cancellation oleh final progress callback, dan
  monotonicitas progress MEDLINE per stage. Signature publik, envelope JSON,
  dan `CONTRACT_VERSION` tidak berubah.
- Thread canceller mengambil timestamp segera sebelum
  `CancellationToken::cancel()`. `total_secs` mengukur panggilan facade import
  sampai kembali; `cancel_latency_secs` mengukur timestamp request cancellation
  sampai import kembali dengan error terstruktur `Cancelled`. Fixture generation
  berada di luar region timing. Scheduling runner menentukan checkpoint yang
  tercapai; timing tidak diklaim deterministik.

## Reproduksi

```text
cargo test -p bibsna-core --locked --test import_cancellation_matrix -- --ignored scale_import_cancellation_latency --nocapture
```

Dispatch CI menggunakan input `cancellation=true`; job benchmark Louvain,
layout, dan paper-import tetap berjalan pada job yang sama, tetapi gate log-nya
terpisah. Recording RIS dan tiga format teks mempunyai step annotation
tersendiri agar summary tidak terpotong oleh batas annotation GitHub per step.

## Bukti aktual

Dispatch [`52000771685`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52000771685)
on head `e1f30e95627cca1479af76a463a2199396aae5f6`, job
`160780762913` (`Cancellation latency benchmark (opt-in)`), berstatus
**SUCCESS**. Gate CI melaporkan:

```text
paper-import cancellation matrix completeness passed: 63 samples, 21 cases
paper-import bibtex completeness passed: 9 samples, 3 cases
paper-import medline completeness passed: 9 samples, 3 cases
paper-import endnote_tagged completeness passed: 9 samples, 3 cases
paper-import ris completeness passed: 9 samples, 3 cases
paper-import csv completeness passed: 9 samples, 3 cases
paper-import endnote_xml completeness passed: 9 samples, 3 cases
paper-import pubmed_xml completeness passed: 9 samples, 3 cases
layout cancellation matrix completeness passed: 36 samples, 12 cases
cancellation matrix completeness passed: 9 samples, 3 cases
```

Seluruh 21 summary unik melaporkan `correctness=passed` dan `cancelled=true`.
Nilai berikut dalam detik dan dihitung dari tiga measured samples pada
case-delay yang sama. Table mendeduplikasi summary RIS yang sengaja direkam
dua kali oleh step ringkasan umum dan step RIS khusus.

| Format | Delay | Total min–max (s) | Total mean (s) | Cancel min–max (s) | Cancel mean (s) |
|---|---|---:|---:|---:|---:|
| pubmed_xml | 1 ms | 0.127021978–0.132233479 | 0.129093657 | 0.125601613–0.131132759 | 0.127878025 |
| pubmed_xml | 5 ms | 0.125756063–0.126594789 | 0.126117932 | 0.119055252–0.121461670 | 0.120391035 |
| pubmed_xml | 20 ms | 0.125005809–0.126658603 | 0.125586553 | 0.104869679–0.106533966 | 0.105457598 |
| endnote_xml | 1 ms | 0.063221622–0.068912351 | 0.065258245 | 0.062114860–0.067788109 | 0.064140429 |
| endnote_xml | 5 ms | 0.063174714–0.063250951 | 0.063202694 | 0.057754090–0.058146717 | 0.057991912 |
| endnote_xml | 20 ms | 0.063198205–0.063417016 | 0.063342804 | 0.043081118–0.043296519 | 0.043170455 |
| csv | 1 ms | 0.001188152–0.001278734 | 0.001228025 | 0.000118931–0.000186950 | 0.000156457 |
| csv | 5 ms | 0.005463325–0.005495598 | 0.005482293 | 0.000386181–0.000412695 | 0.000401396 |
| csv | 20 ms | 0.021291905–0.021434222 | 0.021340772 | 0.001192804–0.001269430 | 0.001224018 |
| ris | 1 ms | 0.001123830–0.001351336 | 0.001274373 | 0.000053385–0.000285099 | 0.000196728 |
| ris | 5 ms | 0.005356646–0.005567016 | 0.005442237 | 0.000271922–0.000489372 | 0.000361733 |
| ris | 20 ms | 0.021104189–0.021184250 | 0.021150775 | 0.001012213–0.001075114 | 0.001047221 |
| bibtex | 1 ms | 0.001075711–0.001123276 | 0.001097368 | 0.000014096–0.000026068 | 0.000021028 |
| bibtex | 5 ms | 0.005103810–0.005116770 | 0.005111650 | 0.000024856–0.000038743 | 0.000029724 |
| bibtex | 20 ms | 0.020123982–0.020305713 | 0.020209670 | 0.000034565–0.000062499 | 0.000051102 |
| medline | 1 ms | 0.001129048–0.001202700 | 0.001158271 | 0.000066920–0.000101683 | 0.000081503 |
| medline | 5 ms | 0.005251882–0.005284053 | 0.005266424 | 0.000167372–0.000210534 | 0.000186814 |
| medline | 20 ms | 0.020716895–0.020996855 | 0.020812063 | 0.000624289–0.000628820 | 0.000625804 |
| endnote_tagged | 1 ms | 0.001381488–0.001396810 | 0.001388954 | 0.000288569–0.000326662 | 0.000311208 |
| endnote_tagged | 5 ms | 0.005602647–0.005696295 | 0.005643558 | 0.000523663–0.000609203 | 0.000559873 |
| endnote_tagged | 20 ms | 0.021230377–0.021631816 | 0.021374260 | 0.001124536–0.001446989 | 0.001243082 |

Raw log diunggah sebagai artifact `benchmark-import-cancellation-latency-log`
(artifact ID `17932941488`); ringkasan di atas diambil dari annotation
check-run GitHub. Matrix Louvain dan layout pada dispatch yang sama juga lulus
gate masing-masing **9 sampel/3 case** dan **36 sampel/12 case**.

Bukti empat format sebelumnya pada dispatch `51930122092` (36 sampel/12 case)
tetap merupakan histori increment RIS; tabel di atas adalah bukti aktual untuk
matrix tujuh format pada head yang disebut.

## Batas klaim

- Satu runner dan fixture sintetis tidak menjadi baseline, interval kepercayaan,
  atau SLO. Variasi scheduling dan beban runner dapat material; XML dan tahap
  awal parser dapat menghabiskan waktu sebelum checkpoint berikutnya.
- Peak memory, CPU utilization, dan allocation count yang diisolasi
  per operasi/cancellation, fixture bibliographic nyata, dan variasi lintas
  beberapa run/runner tetap `not-started`. Resource usage process-level untuk
  import RIS non-cancellation tersedia di
  [`resource-usage.md`](resource-usage.md).
- Cakupan penuh performance gate master §26 tetap `not-started`; matrix ini
  hanya menutup increment cooperative cancellation untuk tujuh format paper
  import yang disebut di atas. Cancellation untuk operasi lain dan konsumsi
  UI/device tidak diklaim oleh bukti ini.
