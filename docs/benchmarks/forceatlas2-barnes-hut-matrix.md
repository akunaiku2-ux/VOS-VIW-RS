# ForceAtlas2 Barnes–Hut scale matrix

Status: **verified from one actual GitHub Actions dispatch**. Angka berikut
dibaca dari annotation CI, bukan estimasi. Bukti ini observasional untuk runner
tersebut, bukan SLO, baseline lintas perangkat, atau gate performa §26 penuh.

## Scope dan fixture

Test ignored `scale_force_atlas2_barnes_hut` berada di
`rust/crates/bibsna-algo/tests/scale_matrix.rs` dan memanggil publik
`force_atlas2` dengan `theta = 1.2`, `max_iterations = 10`, serta parameter
lainnya dari default. Tiga fixture sintetis deterministik digunakan:

| Case | Nodes | Edges | Seed | Kind |
|---|---:|---:|---:|---|
| `ring_10k` | 10.000 | 10.000 | 101 | ring |
| `random_sparse_20k` | 20.000 | 40.000 | 102 | random sparse |
| `components_50k` | 50.000 | 50.000 | 103 | disconnected components |

Setiap case mempunyai satu warm-up dan tiga measured samples. Pembangunan graph
berada di luar region timing. Setiap run memeriksa posisi finite, jumlah
iterasi, dan kesamaan posisi dengan warm-up; summary melaporkan
`correctness=passed` dan `deterministic=true`. Total terdapat **9 measured
samples dan 3 cases**, ditambah **3 warm-up runs**.

## Reproduksi

```text
cargo test -p bibsna-algo --locked --test scale_matrix -- --ignored scale_force_atlas2_barnes_hut --nocapture
```

Dispatch CI menggunakan input `benchmark=true`. Job scale yang sama menjalankan
matrix Louvain, viewport, PNG DPI, dan import dengan log serta completeness
gate terpisah. Gate Barnes–Hut mensyaratkan 9 sampel dan 3 summary yang lulus
correctness/determinism.

## Bukti aktual

Dispatch [`51942021308`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51942021308)
on head `ff83f2812ec6d81d8dc4a49e09bfef918eda1670`, job
[`160594482352`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51942021308/job/160594482352)
(`Scale, PNG DPI, and import benchmarks (opt-in)`), berstatus **SUCCESS**. Dispatch
keseluruhan juga berstatus **SUCCESS**. Gate CI melaporkan:

```text
ForceAtlas2 Barnes-Hut matrix completeness passed: 9 samples, 3 cases
```

Nilai dalam detik; `Range` adalah `max − min` measured wall-clock. Throughput
adalah node per detik dan node-iterasi per detik dari mean, bukan benchmark
murni kompleksitas.

| Case | Min | Mean | Max | Range | Mean nodes/s | Mean node-iterations/s | Build elapsed |
|---|---:|---:|---:|---:|---:|---:|---:|
| `ring_10k` | 0.519051747 | 0.524687927 | 0.530130350 | 0.011078603 | 19058.948 | 190589.482 | 0.031655092 |
| `random_sparse_20k` | 1.146243372 | 1.150421363 | 1.156845816 | 0.010602444 | 17384.934 | 173849.345 | 0.087180849 |
| `components_50k` | 3.110009783 | 3.204350117 | 3.330440729 | 0.220430946 | 15603.788 | 156037.880 | 0.143086265 |

Raw log diunggah sebagai artifact `benchmark-layout-barnes-hut-log` pada
dispatch yang sama (SHA-256 artifact `f3029041c41bd6e4c66c148cbc6dca98d6677aa16a81dd33f7a0d10651e23982`).
Scale dan cancellation pada dokumen ini berasal dari dispatch `51942021308`;
tidak ada angka yang dicampur dengan run atau runner sebelumnya.

## Batas klaim

- Satu runner dan fixture sintetis tidak menjadi baseline, interval kepercayaan,
  atau SLO. Variasi scheduling, cache, dan beban runner dapat material.
- Barnes–Hut (`theta > 0`) adalah aproksimasi; angka ini tidak membuktikan
  kesamaan posisi dengan exact all-pairs. Test internal membandingkan traversal
  dengan `theta` sangat kecil terhadap pairwise exact, bukan mengklaim
  aproksimasi normal theta identik.
- Coincident nodes dan node pada depth cap memakai exact leaf fallback;
  `prevent_overlap` juga exact all-pairs. Karena itu worst case dapat tetap
  O(N²), meskipun Barnes–Hut tipikal mendekati O(N log N) pada distribusi yang
  sesuai.
- Peak memory, CPU utilization, allocation count, fixture bibliographic nyata,
  variasi lintas beberapa run/runner, dan cakupan penuh performance gate master
  §26 tetap `not-started`.
- Tidak ada perubahan signature publik, envelope JSON, atau `CONTRACT_VERSION`.
