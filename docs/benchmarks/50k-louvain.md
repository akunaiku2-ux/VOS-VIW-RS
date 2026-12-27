# Benchmark 50k — Louvain ring

Status: **verified from actual CI runs**. Angka berikut berasal dari annotation
CI aktual, bukan estimasi atau target. Baseline asli tetap dua run pertama;
run konfirmasi tambahan tidak dimasukkan ke statistik baseline.

## Konteks dan parameter

- Benchmark: `scale_ring_50k_louvain` di `bibsna-algo`.
- Graph sintetis: ring undirected, 50.000 node dan 50.000 edge, weight `1.0`.
- Seed: `42`; resolution Louvain: `1.0`.
- Toolchain: Rust `1.100.1` (sesuai `rust/rust-toolchain.toml`).
- Runner: GitHub Actions `ubuntu-latest`; spesifikasi CPU/memory runner tidak
  diklaim karena tidak diukur pada run ini.
- Baseline source commit: `30912e25f32d2935c208900cfd06722307a98d3f`.

## Hasil aktual

| Run CI | Commit | Nodes | Edges | Communities | Modularity | Iterations | Louvain wall-clock |
|---|---|---:|---:|---:|---:|---:|---:|
| [`51622451747`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51622451747) | `30912e2` | 50.000 | 50.000 | 22.910 | 0.541754984 | 2 | 8.898350809 s |
| [`51622827476`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51622827476) | `30912e2` | 50.000 | 50.000 | 22.910 | 0.541754984 | 2 | 6.961186382 s |
| [`51623072924`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51623072924) | `ee178da` | 50.000 | 50.000 | 22.910 | 0.541754984 | 2 | 5.716614290 s |

Ketiga run lulus assertion correctness yang sama: jumlah node/edge, minimal dua
komunitas, modularity finite, dan iterasi positif. Untuk dua run baseline,
rata-rata adalah approximately 7.929769 s, range 1.937164 s, dan rasio
slowest/fastest 1.2783. Ini adalah variasi dua runner run, bukan interval
kepercayaan statistik; run gate ketiga tidak dimasukkan ke statistik baseline.

## Konfirmasi tambahan

Empat run berikut juga berasal dari annotation CI aktual dan lulus gate relatif
yang sama. Nilainya tidak dimasukkan ke baseline dua run di atas:

| Run CI | Commit | Louvain wall-clock |
|---|---|---:|
| [`51625243268`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51625243268) | `10ebe4b` | 8.351490918 s |
| [`51625827104`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51625827104) | `c51dcba` | 5.313464528 s |
| [`51626056955`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51626056955) | `c51dcba` | 8.143811146 s |
| [`52125964389`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52125964389) | `91fdc04` | 6.028188070 s |

Matrix enam dataset dan analisis variasi lintas-run dicatat di
`docs/benchmarks/louvain-matrix.md`.

## Regression gate

`docs/benchmarks/50k-louvain-baseline.json` menyimpan baseline pertama
(8.898350809 s) dan threshold relatif awal `2.0×` (limit 17.796701618 s).
Job benchmark opt-in membandingkan run berikutnya dengan baseline yang sama,
memeriksa nodes/edges, dan gagal jika wall-clock melebihi limit. Run gate
`51623072924` mencatat 5.716614290 s dan annotation
`50k performance regression check passed`. Dispatch `52125964389` pada
`91fdc04` mencatat 6.028188070 s dan juga lulus check relatif yang sama.
Angka absolut tetap informasional
sesuai ADR-0015; threshold ini bukan SLO universal dan perlu ditinjau setelah
lebih banyak runner/dataset.

## Cakupan dan batas klaim

- Fixture nyata berskala: **not-started**. Viewport node-filter pada fixture
  50k node/200k edge telah diverifikasi pada run `51627690723` (commit
  `d7d5bb5`). Matrix visible-edge/LOD `scale_viewport_query_matrix` juga telah
  diverifikasi pada dispatch `51631880946` dan `51632524346` (head `b23cb4b`)
  dengan 36 samples/12 cases; detail dan batas annotation ada di
  `docs/benchmarks/viewport-query-evidence.md`.
- Peak memory, CPU utilization, allocation count untuk ring 50k Louvain, dan
  variance statistik yang lebih luas: **not-started**. Resource usage
  process-level untuk RIS import tersedia secara terpisah di
  [`resource-usage.md`](resource-usage.md).
- Cancellation latency Louvain pada ring 50k telah diverifikasi pada satu run
  aktual `51629036032` (commit `5503d67`) dengan 9 sampel/3 cases; detail di
  `docs/benchmarks/cancellation-latency.md`. Cancellation untuk operasi lain
  tetap **not-started**, kecuali matrix import sintetis tujuh format (PubMed
  XML, EndNote XML, CSV, RIS, BibTeX, MEDLINE NBIB, dan EndNote Tagged) pada
  dispatch `52000771685` yang didokumentasikan di
  `docs/benchmarks/import-cancellation-matrix.md`.
- Import RIS sintetis 20.000 record telah diverifikasi pada dispatch aktual
  `51658588958` (head `0d0e5a9`) dengan 3 sampel/1 case; detail di
  `docs/benchmarks/import-matrix.md`. Fixture nyata berskala dan benchmark import
  format lain tetap **not-started**. Benchmark renderer export 300–600 DPI pada fixture
  sintetis telah diverifikasi pada dispatch aktual `51653982372` (head
  `4da2f349`) dengan 6 sampel/2 cases; detail di `docs/benchmarks/dpi-matrix.md`.
  Boundary FFI DPI byte payload aditif ditambahkan melalui ADR-0021; konsumsi UI
  tetap terbuka.

Bukti mentah disimpan sebagai artifact `benchmark-50k-log` pada setiap run;
jika artifact tidak dapat di-download, annotation CI memuat baris metrik yang
sama.
