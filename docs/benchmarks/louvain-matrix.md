# Louvain dataset matrix — master §26 increment

Status: **verified for two actual CI runs on the same commit**. Angka berikut
dibaca dari annotation CI, bukan dari durasi job. Matrix ini adalah bukti
observasional untuk variasi dataset dan variasi run; bukan gate performa penuh.

## Reproduksi

Commit sumber kedua run: `c51dcba88f839e5d66a153e49e77b0e64ea47cb6`.

```text
cargo test -p bibsna-algo --locked --test scale_matrix -- --ignored scale_louvain_matrix --nocapture
```

Run CI:

- Run A: [`51625827104`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51625827104)
- Run B: [`51626056955`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51626056955)

Setiap dataset memiliki satu warm-up yang dicatat terpisah dan tiga sampel
terukur. Graph construction juga diukur terpisah. Assertion memeriksa jumlah
node/edge, panjang assignment, rentang label komunitas, modularity finite, dan
iterasi positif. Assignment dan modularity diperiksa identik antar-ulangan
dengan seed yang sama.

## Dataset dan parameter

Semua graph adalah sintetis dan deterministik. `components` dibangun dengan
empat komponen terputus; `hub` memiliki distribusi degree yang skew; case
`directed_weighted` memakai graph directed dan bobot positif bervariasi;
`attributes_long_labels` menambahkan tiga attribute per node dan label 96
karakter.

| Dataset | Nodes | Edges | Directed | Attributes/node | Label chars | Seed | Resolution |
|---|---:|---:|---|---:|---:|---:|---:|
| `ring` | 1.000 | 1.000 | false | 0 | 16 | 42 | 1.0 |
| `random_sparse` | 2.000 | 4.000 | false | 0 | 16 | 43 | 1.0 |
| `hub` | 3.000 | 9.000 | false | 0 | 16 | 44 | 1.0 |
| `components` | 2.000 | 2.000 | false | 0 | 16 | 45 | 1.0 |
| `directed_weighted` | 2.500 | 5.000 | true | 0 | 16 | 46 | 0.8 |
| `attributes_long_labels` | 4.000 | 8.000 | false | 3 | 96 | 47 | 1.2 |

## Hasil aktual dan variasi

`Mean A/B` adalah mean dari tiga sampel terukur pada Run A/B. `Cross-run ratio`
adalah `max(Mean A, Mean B) / min(Mean A, Mean B)`. `Overall min–max` mencakup
enam sampel terukur dari dua run; bukan interval kepercayaan statistik.

| Dataset | Communities | Modularity | Iterations | Mean A (s) | Mean B (s) | Cross-run ratio | Overall min–max (s) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `ring` | 456 | 0.541736000 | 2 | 0.093007770 | 0.128786012 | 1.384680 | 0.092118870–0.129039388 |
| `random_sparse` | 827 | 0.296137656 | 2 | 0.116167124 | 0.157621642 | 1.356852 | 0.115331275–0.158407673 |
| `hub` | 1.232 | 0.196892438 | 2 | 1.127390272 | 1.472634065 | 1.306233 | 1.105703408–1.473288832 |
| `components` | 918 | 0.539877000 | 2 | 0.183415560 | 0.260082678 | 1.417997 | 0.183195890–0.260604389 |
| `directed_weighted` | 755 | 0.471437178 | 2 | 0.068584964 | 0.091393985 | 1.332566 | 0.067419110–0.091846731 |
| `attributes_long_labels` | 1.590 | 0.301560359 | 2 | 0.254102684 | 0.351933796 | 1.385006 | 0.253745784–0.354630230 |

Kedua run melaporkan `deterministic=true` dan `correctness=passed` untuk keenam
dataset; parameter, communities, modularity, dan iterations sama antar-run.
Rasio mean lintas-run berkisar `1.306233–1.417997`, sehingga variasi runner
masih material. Dua run dan tiga sampel per run tidak cukup untuk interval
kepercayaan atau baseline regresi yang stabil.

## Pasangan run tambahan pada head `b23cb4b`

Run A `51631880946` dan Run B `51632524346` sama-sama pada head `b23cb4b`.
Setiap dataset memiliki satu warm-up dan tiga sampel terukur; correctness dan
determinism lulus. Nilai berikut adalah mean dari annotation, bukan durasi job.

| Dataset | Mean A (s) | Mean B (s) | Cross-run ratio |
|---|---:|---:|---:|
| `ring` | 0.125212717 | 0.085625740 | 1.462326 |
| `random_sparse` | 0.157252572 | 0.112822700 | 1.393803 |
| `hub` | 1.471692511 | 1.022995896 | 1.438610 |
| `components` | 0.254082842 | 0.167143546 | 1.520147 |
| `directed_weighted` | 0.091005917 | 0.062281092 | 1.461213 |
| `attributes_long_labels` | 0.345858520 | 0.232452170 | 1.487870 |

Rasio mean lintas-run pada pasangan ini adalah `1.393803–1.520147`. Pasangan
ini tetap observasional dan terpisah dari pasangan `c51dcba` di atas; keduanya
tidak digabungkan menjadi baseline tunggal.

## Regression policy untuk matrix

- Angka absolut matrix tetap informasional sesuai ADR-0015; tidak ada gate
  merah/hijau berbasis wall-clock absolut pada matrix ini.
- Gate relatif ring 50k yang sudah ada tetap berlaku secara terpisah. Matrix
  belum memiliki baseline regresi yang disetujui.
- Sebelum matrix diberi gate, kumpulkan minimal tiga run CI pada commit yang
  sama dan beberapa runner, simpan parameter/seed serta sampel mentah, lalu
  tetapkan threshold relatif setelah review variasi dan correctness.
- Viewport node-filter pada fixture 50k node/200k edge telah diverifikasi pada
  satu run aktual (`51627690723`, commit `d7d5bb5`). Visible-edge/LOD matrix
  telah diverifikasi pada dispatch `51631880946` dan `51632524346` (head
  `b23cb4b`) dengan 36 samples/12 cases; batas annotation dicatat di
  `docs/benchmarks/viewport-query-evidence.md`. Peak memory, CPU utilization,
  allocation count, latency cancellation untuk operasi selain Louvain (kecuali
  matrix import sintetis tujuh format (PubMed XML, EndNote XML, CSV, RIS,
  BibTeX, MEDLINE NBIB, dan EndNote Tagged) yang diverifikasi di bawah),
  throughput yang dipublikasikan,
  fixture nyata berskala, dan benchmark import format lain tetap `not-started`.
  Matrix import sintetis tersebut diverifikasi pada dispatch `52000771685`
  dengan 63 sampel/21 case-delay; detail di `docs/benchmarks/import-cancellation-matrix.md`.
  Import RIS sintetis 20.000 record telah diverifikasi pada dispatch aktual
  `51658588958` (head `0d0e5a9`); detail di `docs/benchmarks/import-matrix.md`.
  Benchmark renderer export 300–600 DPI telah diverifikasi pada dispatch aktual
  `51653982372` (head `4da2f349`) dengan 6 sampel/2 cases;
  detail di `docs/benchmarks/dpi-matrix.md`. Boundary FFI DPI byte payload aditif
  ditambahkan melalui ADR-0021; konsumsi UI tetap terbuka. Detail viewport node-filter ada di `docs/benchmarks/viewport-matrix.md`.
- Cancellation latency Louvain pada ring 50k telah diverifikasi pada satu run
  aktual `51629036032` (commit `5503d67`) dengan 9 sampel/3 cases; detail di
  `docs/benchmarks/cancellation-latency.md`. Satu runner tidak menjadi baseline
  atau SLO.

Log mentah diunggah sebagai artifact `benchmark-louvain-matrix-log`. Karena
download artifact dapat gagal di lingkungan ini, enam ringkasan per dataset
diterbitkan sebagai annotation CI agar bukti tetap dapat diaudit melalui API.
