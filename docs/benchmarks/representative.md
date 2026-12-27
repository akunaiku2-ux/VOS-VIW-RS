# Benchmark representatif §31.1.9 — `res-discovery` + `res-meta`

Status: **verified from actual CI runs**. Angka di bawah berasal dari output
`BENCH` aktual pada job `performance` CI (`ci-research-audit.yml`), bukan
estimasi atau target. Benchmark memakai harness std-only (`harness = false`,
tanpa dependensi baru): satu warmup + n iterasi, dilaporkan median/min/max
wall-clock.

## Konteks dan parameter

- Benchmark: `research/crates/res-discovery/benches/representative.rs` dan
  `research/crates/res-meta/benches/representative.rs` (Bagian 13b PR #89).
- Cara menjalankan: `cargo bench -p res-discovery -p res-meta --bench representative`.
- Fixture deterministik terseeded (`SeededRng(42)` untuk graf; rumus sinus
  deterministik untuk efek meta) — beban yang sama pada setiap run.
- Runner: GitHub Actions `ubuntu-latest`; spesifikasi CPU/memory runner tidak
  diklaim karena tidak diukur pada run ini.
- Run terekam: workflow run `52127565886` (job `performance`), commit
  `0582346` (PR #89, Bagian 13b).

## Hasil aktual (run 52127565886)

| Kasus | Beban | Median | Min | Max | n |
|---|---|---:|---:|---:|---:|
| `k_core_5000` | graf 5.000 node, ~4 edge/node, k-core k=3 | 6.39 ms | 6.38 ms | 6.65 ms | 5 |
| `tfidf_2000_docs` | tokenize+TF-IDF 2.000 dokumen | 1.65 ms | 1.60 ms | 2.37 ms | 5 |
| `kmeans_cosine_2000_k8` | k-means cosine, 2.000 vektor, k=8, seed 7 | 27.30 ms | 26.89 ms | 27.61 ms | 5 |
| `impact_profile_20000` | profil dampak 20.000 paper | 0.74 ms | 0.72 ms | 0.84 ms | 10 |
| `bubble_map_svg_120_docs` | render SVG bubble map, 12 klaster × 10 dokumen | 0.10 ms | 0.10 ms | 0.15 ms | 20 |
| `leave_one_out_200` | leave-one-out, 200 studi | 1.41 ms | 1.40 ms | 1.65 ms | 10 |
| `pool_and_heterogeneity_200` | DL random-effects + heterogenitas, 200 efek | 0.01 ms | 0.01 ms | 0.01 ms | 20 |
| `forest_svg_50` | render forest plot, 50 studi | 0.12 ms | 0.11 ms | 0.15 ms | 20 |

## Catatan

- Ini adalah angka dasar (baseline) pertama; perbandingan antar-run hanya
  bermakna pada runner yang sama. Tambahkan baris run baru ke tabel di atas
  (jangan menimpa angka lama) bila ada run terverifikasi berikutnya.
- Payload pada prompt §31.1.9 ("beban representatif") dipenuhi untuk jalur
  Tier 1 (`res-discovery`) dan jalur meta (`res-meta`); jalur lain tetap
  tercakup oleh perf-budget `#[ignore]` yang sudah ada
  (`res-discovery/tests/perf_budget.rs`, budget 30 s) dan matriks khusus di
  folder ini (Louvain 50k, DPI, viewport, impor).
- Golden-file test untuk keluaran SVG deterministik ada sejak Bagian 13a:
  `res-discovery/tests/golden/bubble_map.svg`,
  `res-meta/tests/golden/forest.svg`,
  `res-corpus/tests/golden/stacked_area.svg` (segarkan dengan
  `GOLDEN_UPDATE=1 cargo test` bila render berubah secara disengaja).
