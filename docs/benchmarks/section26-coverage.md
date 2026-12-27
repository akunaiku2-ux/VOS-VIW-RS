# Master §26 — Performance engineering & benchmark coverage

Status per 2026-12-27 pada head `29bfad7cb594b32b69489ad40db8f40aacd2785b`
(dispatch `52132673197`; sebelumnya `e1bafa4`/`52128595542`). Dokumen ini adalah audit cakupan, bukan SLO atau
klaim bahwa performance gate penuh telah lulus. "Verified" hanya merujuk pada
run/dispatch CI aktual yang bisa ditautkan.

## Ringkasan eksekutif

- **Program benchmark sintetis §26:** hampir seluruh workload yang tersedia di
  CORE kini memiliki test opt-in, parameter tercatat, correctness/determinism,
  dan bukti CI aktual.
- **Gate regresi 50k ring relatif:** tersedia dan lulus pada run terbaru.
- **Full master §26 performance gate:** **not-started/partial, bukan verified**.
  Kekurangan yang tersisa bukan sekadar kurang menulis dokumentasi: tidak ada
  fixture bibliographic/graph nyata yang lolos clearance, tidak ada baseline
  lintas-runner/runner-variance yang memadai, dan boundary FFI transfer belum
  di-benchmark. Resource metrics kini **verified** untuk seluruh workload yang
  membawa klaim skala (Louvain 50k, FA2/VOS/FR, viewport query 50k/200k,
  render 300/600 DPI, cancellation path precancelled) pada dispatch
  `52128595542`; operasi lain (betweenness/OQL/export/network build) belum.
- **Fixture nyata:** diblokir oleh `docs/core-audit/license-and-attribution.md`
  sampai rights chain dan atribusi tercatat; tidak boleh diganti dengan dataset
  yang belum jelas lisensinya.
- Tidak ada public API, envelope, `CONTRACT_VERSION`, UI, atau research change
  yang diperlukan oleh audit ini.

## 26.1 Target performa

| Target master | Status evidence | Run/dokumentasi |
|---|---|---|
| 10.000–50.000+ node desktop sesuai jenis algoritma | **Verified secara sintetis, observasional; belum gate performa absolut.** Ring Louvain 50k pada dispatch `52125964389` mencatat 6.028188070 s dan lulus baseline relatif 2.0×. Matrix enam dataset Louvain lebih kecil dan observasional. ForceAtlas2 Barnes–Hut 50k components mencatat mean 2.697228346 s pada benchmark run yang sama. | `docs/benchmarks/50k-louvain.md`, `docs/benchmarks/louvain-matrix.md`, `docs/benchmarks/forceatlas2-barnes-hut-matrix.md`; run `52125964389` |
| 200.000 edge sebagai target viewport awal | **Verified secara sintetis.** Fixture 50k node/200k edge; node-filter matrix 15 samples/5 cases dan visible-edge/LOD matrix 36 samples/12 cases lulus correctness/determinism. | `docs/benchmarks/viewport-matrix.md`, `docs/benchmarks/viewport-query-evidence.md` |
| Import puluhan ribu record | **Verified secara sintetis.** RIS 20k, tujuh format 20k/50k, dedup import/dedup 20k; semua lulus completeness pada dispatch `52125964389` kecuali cancellation yang berada di job `cancellation=true` terpisah dan resource pada job `resource=true`. | `docs/benchmarks/import-*.md`, `docs/benchmarks/import-dedup-matrix.md`, `docs/benchmarks/resource-usage.md` |
| Export 300–600 DPI | **Verified secara sintetis.** 300 DPI mean 0.210447611 s; 600 DPI mean 0.808384954 s; output dimensions/pHYs dan determinism diperiksa. | `docs/benchmarks/dpi-matrix.md`; run `52125964389` |
| Cancellation responsif | **Verified secara sintetis untuk Louvain, empat layout, tujuh format import, exact betweenness 20k dan Leiden 50k (dispatch `52132673197`).** Job `cancellation=true` terpisah; bukan SLO dan belum mencakup seluruh operasi CORE (KDE/export besar belum). | `docs/benchmarks/cancellation-latency.md`, `layout-cancellation-matrix.md`, `import-cancellation-matrix.md`, `analysis-cancellation-matrix.md` |
| Android batas thread/memori adaptif | **Partially implemented, not performance-verified.** Engine membatasi Android pool 1–4 worker dan test `job_pool_size()` memvalidasi; tidak ada benchmark latency/memory Android di emulator/device dalam increment ini. | ADR-0025, core-audit M4; gap eksplisit |

**26.1 status:** target synthetic engineering terverifikasi untuk sebagian
besar workload; target Android performance dan fixture nyata belum selesai,
sehingga master §26 secara keseluruhan belum lengkap.

## 26.2 Benchmark datasets

Master mensyaratkan variasi node count, edge count, density, degree
distribution, connected components, directedness, weight distribution,
attributes, dan label length.

| Variasi | Fixture yang tersedia | Status |
|---|---|---|
| Node/edge count | Louvain 1k–4k; ForceAtlas2 10k/20k/50k; ring 50k; import 20k/50k; viewport 50k/200k; DPI 256 nodes/512 edges | Verified synthetic |
| Density / random sparse | `random_sparse` 2k/4k; `hub` 3k/9k; random sparse FA2 20k/40k | Verified synthetic |
| Degree distribution | `hub`, `directed_weighted`, skewed import fixtures | Verified synthetic |
| Connected components | `components` 2k/2k Louvain; `components_50k` ForceAtlas2; empat komponen | Verified synthetic |
| Directedness | `directed_weighted` graph; directed viewport fixture; directed contract tests | Verified synthetic |
| Weight distribution | `directed_weighted`; layout non-negative weights; import/dedup exact fixtures | Verified synthetic |
| Attribute count / label length | `attributes_long_labels` 3 attrs/node + 96-character label; viewport `kind` attribute | Verified synthetic |
| Real bibliographic/graph fixture | Tidak ada yang approved | **Blocked** oleh license/provenance review |

Peta fixture→matrix yang lengkap (termasuk parameter dan seed per kasus) ada di
[`benchmark-dataset-variation-map.md`](benchmark-dataset-variation-map.md).

**26.2 status:** variasi sintetis cukup untuk benchmark observability, tetapi
belum mencakup seluruh kombinasi real-world dan belum ada fixture nyata yang
lolos review. Tidak boleh diklaim sebagai real-scale coverage.

## 26.3 Benchmark metrics

| Metrik | Cakupan aktual | Status |
|---|---|---|
| Wall-clock time | Semua benchmark matrix (Louvain, FA2, viewport, DPI, import, dedup, import+dedup, cancellation) | Verified synthetic |
| CPU utilization | GNU time process-level RIS; procfs operation-isolated import/dedup (11 cases); procfs operation-isolated graph/viewport/render (8 cases, dispatch `52128595542`) | Verified untuk RIS/import/dedup dan workload graf/viewport/render; **not-started** untuk antara lain betweenness/OQL/export/network build/ego |
| Peak memory | GNU time process-level RIS; procfs current/HWM/delta operation-isolated import/dedup; procfs operation-isolated graph/viewport/render (8 cases, dispatch `52128595542`) | Verified untuk RIS/import/dedup dan workload graf/viewport/render; **not-started** untuk operasi lain |
| Allocation count | Valgrind Memcheck process-level RIS; test-only CountingAllocator operation-isolated import/dedup dan graph/viewport/render (dispatch `52128595542`) | Verified untuk RIS/import/dedup dan workload graf/viewport/render; **not-started** untuk operasi lain |
| Throughput | Import records/s, FA2 node-iterations/s, viewport nodes/edges per s | Verified synthetic |
| Cancellation latency | Louvain 50k, VOS/FA2 exact/FA2 BH/FR, tujuh format import, exact betweenness 20k, Leiden 50k; 1/5/20 ms delay; analysis completeness 18/6 (dispatch `52132673197`, job `161204295591`) | Verified synthetic untuk operasi tersebut; KDE/export besar belum |
| Output correctness | Assertions di semua matrix: record/count/fingerprint/modularity/bounds/LOD/PNG chunks | Verified synthetic |
| Variance antar-run | Ring 50k baseline/confirmation runs; Louvain cross-run ratios 1.306233–1.520147; range/stddev di semua summary terbaru | Verified observasional untuk beberapa workload; tidak cukup untuk SLO |

Dispatch `52125964389` memberikan bukti konsisten untuk 18 Louvain samples,
9 ForceAtlas2 samples, 15 viewport node samples, 36 viewport query samples,
6 DPI samples, 3 RIS samples, 21 throughput samples, 12 dedup samples, dan
6 import+dedup samples. Resource dispatch `52117962431` mencatat 33
operation-isolated samples/11 cases dan 3 process-level RIS samples; dispatch
`52128595542` (head `e1bafa4`, job `161191560241`) menambahkan **24 measured
samples/8 cases** dengan `cpu_supported=true`/`rss_supported=true` pada
seluruh sampel untuk graf/viewport/render (detail:
[`resource-graph-matrix.md`](resource-graph-matrix.md)). Job RIS/dedup
(`161191560225`) dan process-level RIS (`161191560362`) pada dispatch yang
sama juga SUCCESS kembali.

**26.3 status:** wall-clock/correctness/determinism hampir menyeluruh; resource
metrics kini tersedia untuk seluruh workload yang membawa klaim skala master
§26; operasi tersisa (betweenness/OQL/export/network build/ego/Leiden) belum
memiliki resource isolation dan dicatat eksplisit sebagai gap.

## 26.4 Benchmark policy

| Persyaratan §26.4 | Status evidence |
|---|---|
| Jangan benchmark hanya pada satu graf | **Terpenuhi secara sintetis** untuk Louvain (enam graf), FA2 (tiga graf), import (tujuh format), dedup (empat strategi/kontrol), viewport (empat bounds/ tiga LOD), DPI. |
| Seed dan parameter dicatat | **Terpenuhi**: seed, resolution, theta, DPI, LOD, input bytes, runs, warm-up, Node/Edge counts dicatat; peta fixture→matrix ada di `docs/benchmarks/benchmark-dataset-variation-map.md`. |
| Warm-up dijelaskan dan dipisahkan | **Terpenuhi**: satu warm-up per kasus; measured samples dipisahkan. |
| Bandingkan hasil ilmiah yang sama | **Terpenuhi untuk determinism/fingerprint**; grafik konfigurasi tidak dicampur. |
| Correctness tidak dikorbankan | **Terpenuhi**: semua matrix menegakkan correctness/determinism; benchmark gagal bila salah. |
| Baseline lintas-runner / confidence interval | **Not-started/partial.** Variasi runner 1.3–1.5× material; satu environment per dispatch. |
| Artifact retention | Sebagian tersedia (`expired=false`); download ZIP API/sandbox berulang gagal EOF; annotation dipakai sebagai bukti dan artifact ID dicatat. |

**26.4 status:** metodologi dan reproducibility cukup untuk observational
smoke/regression gate, belum cukup untuk klaim performa universal atau SLO.

## 26.5 Optimization priorities

| Prioritas | Bukti/implementasi terkait | Status |
|---|---|---|
| 1. Algorithmic complexity | Barnes–Hut path exact/BH; CSR/IndexedGraph; blocking dedup; LOD viewport; checked iterative algorithms | Implemented; profiling belum menyeluruh |
| 2. Memory locality | CSR adjacency, 50k ring fixture, indexed graph, BTree determinism | Implemented; belum ada profile memory across all ops |
| 3. Data representation | `Graph`, CSR, `AttrValue`, flat viewport positions, compact import reports | Implemented |
| 4. Avoid repeated allocations | Layout/viewport paths engineered; CountingAllocator membuktikan alokasi per-op untuk import/dedup (11 cases) dan graf/viewport/render/precancelled (8 cases, dispatch `52128595542`); operasi lain belum | Verified untuk workload skala; partial untuk operasi lain |
| 5. Parallelization | Instance-local Rayon 1–64/Android 1–4; pool used by betweenness; deterministic outputs | Implemented |
| 6. Cache-friendly traversal | Indexed CSR traversal, viewport spatial filtering, exact/BH repulsion | Implemented |
| 7. Serialization overhead | Fingerprint/serialisasi berada di luar region timing semua matrix; import matrix mengukur facade call (termasuk produksi `ImportReport`); setup fixture dan validasi dikecualikan dari measured region | Implemented/observed |
| 8. FFI transfer overhead | UniFFI JSON boundary exists; no large-payload benchmark dedicated to FFI transfer | Not-started |

Tidak ada unsafe production yang ditambahkan. Unsafe hanya di test-only
`CountingAllocator` (`resource_operation_matrix.rs`,
`resource_graph_matrix.rs`) dan telah diaudit di `resource-usage.md` serta
`resource-graph-matrix.md`. Prioritas optimasi dijadikan aturan mengikat di
ADR-0031.

**26.5 status:** prioritas diterapkan secara selektif; ADR-0031 mengunci
urutan dan aturan unsafe; FFI transfer benchmark dan audit profiling lintas
seluruh workload masih terbuka.

## Evidence index: dispatch terbaru

Dispatch [`52125964389`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52125964389)
pada head `91fdc04be9f2ae84738a4bfd7e01f53b6e2571e7`, job
`161182170572` (`Scale, PNG DPI, and import benchmarks (opt-in)`) **SUCCESS**:

- 50k ring Louvain: 6.028188070 s; relative 2.0× regression check passed.
- Louvain matrix: 18 samples/6 datasets, correctness/determinism passed.
- ForceAtlas2 Barnes–Hut: 9 samples/3 cases, correctness/determinism passed.
- Viewport node filter: 15 samples/5 cases; viewport query: 36 samples/12 cases.
- PNG DPI: 6 samples/2 cases.
- RIS import: 3 samples/1 case; mean 0.145979228 s; 137005.794 records/s.
- Seven-format throughput: 21 samples/7 formats, correctness/determinism passed.
- Dedup wall-clock: 12 samples/4 cases, correctness/determinism passed.
- RIS import+dedup combined facade benchmark: 6 samples/2 cases; detail di
  [`import-dedup-matrix.md`](import-dedup-matrix.md).

Artifact IDs: `17983310449` (50k), `17983117395` (Louvain matrix),
`17981944862` (FA2), `17983057448` (viewport), `17983395855` (viewport query),
`17983057456` (DPI), `17983336063` (RIS import), `17983510300` (throughput),
`17982737208` (dedup), dan `17982218918` (import+dedup). Semua tercatat
`expired=false` pada query `gh run ... artifacts`.

### Dispatch terbaru: `52128595542` (head `e1bafa4f98d22d10088d45a60cc75da31b82e189`, job `161191560241`)

`Operation-isolated graph resource benchmark (opt-in)` **SUCCESS** — completeness
gate **24 measured samples/8 cases**, seluruh sampel `cpu_supported=true` dan
`rss_supported=true`, correctness/determinism lulus. Artifact
`benchmark-resource-graph-log` ID `17983348471` (4.485 byte, `expired=false`).
Detail per kasus ada di [`resource-graph-matrix.md`](resource-graph-matrix.md).
Ringkasan hasil: Louvain 50k mean 8.747478252 s terinstrumentasi; precancelled
cancellation path mean 0.000018 s dengan 2 alokasi (40 byte); FA2 components
50k mean 3.556778006 s; viewport query 50k/200k mean 0.311046191 s;
render 300/600 DPI mean 2.011288/8.016587 s; job RIS/dedup dan process-level
RIS pada dispatch yang sama juga SUCCESS kembali. Job `fmt/clippy/test/deny/audit`
pada head yang sama **SUCCESS**. Angka terinstrumentasi bukan baseline
uninstrumented.

### Dispatch `52132673197` (head `29bfad7cb594b32b69489ad40db8f40aacd2785b`, job `161204295591`)

`Cancellation latency benchmark (opt-in)` **SUCCESS** — matrix analysis baru
(`scale_analysis_cancellation_latency`; exact Brandes betweenness 20k ring
`normalized` seed `42`; Leiden 50k ring `resolution=1.0` seed `42`; delay
1/5/20 ms × 3 sampel + 1 warm-up) lulus completeness gate **18 sampel/6
kasus** dengan seluruh hasil `correctness=passed cancelled=true`. Mean cancel
latency: betweenness 0.025084/0.032954/0.006019 s pada delay 1/5/20 ms;
Leiden 0.091977/0.087081/0.073320 s. Matrix Louvain/layout/import pada job
yang sama juga SUCCESS kembali (9/3, 36/12, 63/21). Artifact
`benchmark-analysis-cancellation-latency-log` ID `17985995443`
(`expired=false`). Detail di
[`analysis-cancellation-matrix.md`](analysis-cancellation-matrix.md).

## Definisi “selesai 100%” untuk master §26

Master §26 baru dapat disebut **verified/complete** bila seluruh butir berikut
lulus dari commit yang sama dan dapat ditautkan:

1. Fixture bibliographic/graph nyata yang terdistribusi telah lolos
   license/provenance review dan dijalankan, atau keputusan tertulis eksplisit
   ditetapkan bahwa real fixture tidak masuk rilis ini.
2. Resource metrics (`CPU`, `RSS/HWM`, allocation count/bytes`) tersedia untuk
   minimal 50k Louvain, ForceAtlas2/VOS/FR layout, viewport query 50k/200k,
   render 300/600 DPI, dan cancellation path material. **Terpenuhi** pada
   dispatch `52128595542` (24/8; lihat `resource-graph-matrix.md`); operasi
   lain di luar daftar ini (betweenness/OQL/export/network build/ego/Leiden)
   tetap gap tercatat, bukan bagian dari klaim skala master §26.
3. Cancellation latency mencakup operasi non-import/layout/Louvain yang masuk
   surface CORE, atau surface/document membatasi operasi yang disupport.
   Sebagian terpenuhi: exact betweenness 20k dan Leiden 50k diverifikasi pada
   dispatch `52132673197` (18/6); KDE/export besar belum tercakup.
4. Baseline lintas-runner atau confidence/variance claim yang cukup untuk
   threshold pemulihan regresi; satu runner tidak cukup untuk SLO.
5. FFI transfer overhead/large payload benchmark bila boundary UniFFI diklaim
   sebagai part of performance gate.
6. Semua hasil dari commit yang sama (atau tercatat sebagai observational
   terpisah) dengan CI hijau penuh dan artifact/annotation yang dapat diaudit.

**Saat ini butir 2 terpenuhi untuk workload yang membawa klaim skala; butir
1, 3, 4, dan 5 belum terpenuhi; karena itu full master §26 tetap
`not-started`/`partial`, bukan verified.** Butir 1 (fixture nyata) diblokir
license clearance; butir 3 kini tercakup untuk
Louvain/layout/import/exact betweenness/Leiden — KDE dan export besar belum;
butir 4 butuh lebih dari satu runner; butir 5 butuh boundary harness FFI
yang belum ada.
