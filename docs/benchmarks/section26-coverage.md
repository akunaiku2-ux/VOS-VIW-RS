# Master §26 — Performance engineering & benchmark coverage

Status per 2026-12-30 pada head `0b671fa`
(dispatch `53035798039` ubuntu cancellation (sebelas matrix incl. netgen 18/6) + `53035801139` windows cancellation (sebelas matrix incl. netgen 18/6) + `53033488768` ubuntu cancellation (shortest path 36/12) + `53033491652` windows cancellation (shortest path 36/12) + `53029355868` ubuntu cancellation (shortest path unweighted, 18/6) + `53029359120` windows cancellation (historis, 18/6) + `52255317648` ubuntu cancellation (termasuk ego + artifact) + `52253262295` ubuntu + `52253266332` windows 9-matrix + `52250960578` resource graph + `52245018838` windows 8-matrix (historis); sebelumnya `ba81f14`/`52180584439`, `b9f47e2`/`52173639358`, `c6af6c8`/`52170829691`, `c978db9`/`52239169873`, `6e403fe`/`52231112628`,
`0eccccd`/`52141760797`, `29bfad7`/`52132673197`, `e1bafa4`/`52128595542`).
Dokumen ini adalah audit cakupan, bukan SLO atau
klaim bahwa performance gate penuh telah lulus. "Verified" hanya merujuk pada
run/dispatch CI aktual yang bisa ditautkan.

## Ringkasan eksekutif

- **Program benchmark sintetis §26:** hampir seluruh workload yang tersedia di
  CORE kini memiliki test opt-in, parameter tercatat, correctness/determinism,
  dan bukti CI aktual.
- **Gate regresi 50k ring relatif:** tersedia dan lulus pada run terbaru.
- **Full master §26 performance gate:** **not-started/partial, bukan verified**.
  Kekurangan yang tersisa bukan sekadar kurang menulis dokumentasi: tidak ada
  fixture bibliographic/graph nyata yang lolos clearance dan tidak ada baseline
  lintas-runner/runner-variance yang memadai. Boundary FFI JSON untuk payload
  besar kini **measured** pada dispatch `52141760797` (9/3); marshalling
  UniFFI asli ke/dari Kotlin-Android tetap tidak terukur dari Rust. Resource
  metrics kini **verified** untuk seluruh workload yang membawa klaim skala
  (Louvain/Leiden 50k, FA2/VOS/FR, viewport query 50k/200k, render 300/600
  DPI, betweenness exact 20k, export `.map` 50k, netgen network-build,
  cancellation path precancelled, ego network 3-hop ring 50k via facade
  engine, boundary cancellation OpenAlex OQL) pada dispatch `53039003634`
  (66/22, termasuk document export SVG/PDF/PNG 50k, KDE grid 5k, dan
  bipartite projection Raw/Cosine 2k) dan sebelumnya `52250960578`
  (45/15), `52180584439` (39/13), `52173639358`
  (33/11)/`52128595542` (24/8); eksekusi OQL penuh melalui jaringan tetap
  `not-started`.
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
| Cancellation responsif | **Verified secara sintetis untuk Louvain, empat layout, tujuh format import, exact betweenness 20k, Leiden 50k (dispatch `52132673197`), export VOSviewer `.map` 50k jalur positions/atribut (dispatch `52170829691`), bipartite projection Raw/Cosine (dispatch `52231112628`), KDE heatmap (dispatch `52239169873`), dan render dokumen SVG/PDF/PNG (dispatch `52242508545`), ego network (dispatch `52253262295`), shortest path (unweighted + Dijkstra weighted; dispatch `53033488768`), dan netgen network-build (cooccurrence 20k, bibliographic coupling 5k; dispatch `53035798039`).** Job `cancellation=true` terpisah; bukan SLO dan tetap bukan cakupan seluruh operasi CORE (OQL penuh melalui jaringan belum; ego, shortest path, dan netgen kini tercakup). Bukti lintas-runner (ubuntu + windows-latest) untuk seluruh **sebelas** matrix ini tersedia pada dispatch `53035801139` (netgen 18/6, shortest-path 36/12). | `docs/benchmarks/cancellation-latency.md`, `layout-cancellation-matrix.md`, `import-cancellation-matrix.md`, `analysis-cancellation-matrix.md`, `export-cancellation-matrix.md`, `bipartite-projection-cancellation-matrix.md`, `kde-cancellation-matrix.md`, `document-export-cancellation-matrix.md`, `ego-cancellation-matrix.md`, `shortest-path-cancellation-matrix.md`, `netgen-cancellation-matrix.md`, `windows-cancellation-matrix.md` |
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
| CPU utilization | GNU time process-level RIS; procfs operation-isolated import/dedup (11 cases); procfs operation-isolated graph/viewport/render/analysis/export/network-build/ego-network/OQL-boundary/document-export/KDE/projection (22 cases, dispatch `53039003634`; sebelumnya `52250960578` 15 kasus, `52180584439` 13 kasus, `52173639358` 11 kasus, `52128595542` 8 kasus) | Verified untuk RIS/import/dedup dan workload graf/viewport/render/analysis/export/network-build/ego-network/OQL-boundary/document-export/KDE/projection; eksekusi OQL live **not-started** |
| Peak memory | GNU time process-level RIS; procfs current/HWM/delta operation-isolated import/dedup; procfs operation-isolated graph/viewport/render/analysis/export/network-build/ego-network/OQL-boundary/document-export/KDE/projection (22 cases, dispatch `53039003634`; sebelumnya `52250960578` 15 kasus, `52180584439` 13 kasus, `52173639358` 11 kasus, `52128595542` 8 kasus) | Verified untuk RIS/import/dedup dan workload graf/viewport/render/analysis/export/network-build/ego-network/OQL-boundary/document-export/KDE/projection; eksekusi OQL live **not-started** |
| Allocation count | Valgrind Memcheck process-level RIS; test-only CountingAllocator operation-isolated import/dedup dan graph/viewport/render/analysis/export/network-build/ego-network/OQL-boundary/document-export/KDE/projection (dispatch `53039003634`; sebelumnya `52250960578`, `52180584439`, `52173639358`, `52128595542`) | Verified untuk RIS/import/dedup dan workload graf/viewport/render/analysis/export/network-build/ego-network/OQL-boundary/document-export/KDE/projection; eksekusi OQL live **not-started** |
| Throughput | Import records/s, FA2 node-iterations/s, viewport nodes/edges per s | Verified synthetic |
| Cancellation latency | Louvain 50k, VOS/FA2 exact/FA2 BH/FR, tujuh format import, exact betweenness 20k, Leiden 50k; export `.map` 50k; bipartite projection Raw/Cosine; KDE heatmap; render dokumen SVG/PDF/PNG; ego network (dispatch `52253262295`/`52253266332`, 18/6); shortest path BFS/Dijkstra (dispatch `53033488768`/`53033491652`, 36/12; unweighted awal 18/6 pada `53029355868`/`53029359120`); 1/5/20 ms delay; document-export completeness 27/9 (dispatch `52242508545`, job `161555700040`); KDE completeness 18/6 (dispatch `52239169873`, job `161545123540`); projection completeness 18/6 (dispatch `52231112628`, job `161519065934`); export completeness 18/6 (dispatch `52170829691`, job `161325527146`); analysis completeness 18/6 (dispatch `52132673197`, job `161204295591`); ego completeness 18/6 (dispatch `52253262295`, job `161589299958`); shortest path completeness 36/12 (dispatch `53033488768`, job `164216271924`); netgen completeness 18/6 (dispatch `53035798039`, job `164223559215`) | Verified synthetic untuk operasi tersebut; ego, shortest path, dan netgen kini tercakup; OQL penuh (jaringan) belum |
| Output correctness | Assertions di semua matrix: record/count/fingerprint/modularity/bounds/LOD/PNG chunks | Verified synthetic |
| Variance antar-run | Ring 50k baseline/confirmation runs; Louvain cross-run ratios 1.306233–1.520147; range/stddev di semua summary terbaru; worked example Student-t n=3 di [`confidence-interval-methodology.md`](confidence-interval-methodology.md) | Verified observasional untuk beberapa workload; tidak cukup untuk SLO |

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
sama juga SUCCESS kembali. Dispatch `52173639358` (head
`b9f47e2722d1c007c1571a1129786814ec4b945b`, job `161335801224`)
memperluas matrix yang sama menjadi **33 measured samples/11 cases**
(penambahan `betweenness_exact_20k`, `leiden_ring_50k`, dan
`export_vosviewer_map_50k`; seluruh gate termasuk awk `cpu/rss_supported`
lulus; seluruh jobs pada dispatch itu SUCCESS; annotation export `.map`
terpotong oleh limit 10 annotation per step GitHub, lihat
`resource-graph-matrix.md`). Dispatch `52180584439` (head `ba81f14`,
job `161356826110`) memperluas lagi menjadi **39 measured samples/13
cases** (penambahan `netgen_keyword_cooccurrence_20k` dan
`netgen_bibliographic_coupling_5k` — jaringan network-build; keyword
co-occurrence mean 0.293330 s instrumented, 796.907 alloc events/20,9 MB
bytes; bibliographic coupling mean 0.691932 s, 795.882 alloc
events/72,7 MB bytes; seluruh gate lulus, seluruh jobs SUCCESS;
annotation netgen: cooccurrence 0.293330 s, coupling 0.691932 s).

**26.3 status:** wall-clock/correctness/determinism hampir menyeluruh; resource
metrics kini tersedia untuk seluruh workload yang membawa klaim skala master
§26, termasuk analysis (betweenness exact 20k, Leiden 50k), export `.map`
50k, dan network-build (netgen cooccurrence/coupling); operasi tersisa
Ego network kini terukur operation-isolated (`ego_network_3hop_ring_50k`;
dispatch `52250960578` pada `2ec191c`); diperluas lagi menjadi **22 cases**
(66 measured samples) pada dispatch `53039003634` (head `658cfa3`, job
`164234011459`) dengan penambahan document export SVG/PDF/PNG 50k,
KDE grid 5k (uniform/explicit weights), dan bipartite projection Raw/Cosine
2k; netgen allocation counts identik sebelum/sesudah hardening `0b671fa`.
Eksekusi OQL penuh tetap gap tercatat (CI tidak
pernah memanggil OpenAlex live); boundary cancellation OQL terukur
(`openalex_execute_oql_precancelled`).

## 26.4 Benchmark policy

| Persyaratan §26.4 | Status evidence |
|---|---|
| Jangan benchmark hanya pada satu graf | **Terpenuhi secara sintetis** untuk Louvain (enam graf), FA2 (tiga graf), import (tujuh format), dedup (empat strategi/kontrol), viewport (empat bounds/ tiga LOD), DPI. |
| Seed dan parameter dicatat | **Terpenuhi**: seed, resolution, theta, DPI, LOD, input bytes, runs, warm-up, Node/Edge counts dicatat; peta fixture→matrix ada di `docs/benchmarks/benchmark-dataset-variation-map.md`. |
| Warm-up dijelaskan dan dipisahkan | **Terpenuhi**: satu warm-up per kasus; measured samples dipisahkan. |
| Bandingkan hasil ilmiah yang sama | **Terpenuhi untuk determinism/fingerprint**; grafik konfigurasi tidak dicampur. |
| Correctness tidak dikorbankan | **Terpenuhi**: semua matrix menegakkan correctness/determinism; benchmark gagal bila salah. |
| Baseline lintas-runner / confidence interval | **Partial; work-example tersedia.** Metodologi CI didokumentasikan di [`confidence-interval-methodology.md`](confidence-interval-methodology.md) (Student-t, n=3, worked example verbatim dari empat summary dispatch `53039003634`: coupling [0.687838, 0.698725], cooccurrence [0.295454, 0.299479], ego [0.124608, 0.146685], OQL precancelled [0.000010, 0.000014]); belum menjadi estimasi statistik bermakna (n=3) dan bukan SLO. **Partial (asli).** Dua runner (ubuntu-latest + windows-latest) pada head yang sama (`3fa4199`): job opt-in `Cancellation latency cross-runner benchmark` di `ci-windows.yml` (dispatch `52253266332`) menjalankan seluruh **sembilan** matrix cancellation dan seluruh gate lulus (9/3, 36/12, 63/21, 18/6, 18/6, 18/6, 18/6, 27/9, 18/6). Observasi awal (dual-runner untuk delapan matrix pada `f7c2af7`): Leiden cancel latency ~1.9–2.2× lebih lambat di windows; projection sebanding. Masih bukan confidence interval dan bukan SLO. | `docs/benchmarks/windows-cancellation-matrix.md` |
| Artifact retention | Sebagian tersedia (`expired=false`); download ZIP API/sandbox berulang gagal EOF; annotation dipakai sebagai bukti dan artifact ID dicatat. |

**26.4 status:** metodologi dan reproducibility cukup untuk observational
smoke/regression gate, belum cukup untuk klaim performa universal atau SLO.

## 26.5 Optimization priorities

| Prioritas | Bukti/implementasi terkait | Status |
|---|---|---|
| 1. Algorithmic complexity | Barnes–Hut path exact/BH; CSR/IndexedGraph; blocking dedup; LOD viewport; checked iterative algorithms | Implemented; profiling belum menyeluruh |
| 2. Memory locality | CSR adjacency, 50k ring fixture, indexed graph, BTree determinism | Implemented; belum ada profile memory across all ops |
| 3. Data representation | `Graph`, CSR, `AttrValue`, flat viewport positions, compact import reports | Implemented |
| 4. Avoid repeated allocations | Layout/viewport paths engineered; CountingAllocator membuktikan alokasi per-op untuk import/dedup (11 cases) dan graf/viewport/render/precancelled/analysis/export/network-build/ego-network/OQL-boundary (15 cases, dispatch `52250960578`; sebelumnya `52180584439`, `52173639358`, `52128595542`); `ego_network` membuktikan `IndexedGraph` dibangun ulang per panggilan (250.054 events / ~20,3 MB) — kandidat optimasi (ADR-0031); eksekusi OQL live belum | Verified untuk workload skala (OQL live gap) |
| 5. Parallelization | Instance-local Rayon 1–64/Android 1–4; pool used by betweenness; deterministic outputs | Implemented |
| 6. Cache-friendly traversal | Indexed CSR traversal, viewport spatial filtering, exact/BH repulsion | Implemented |
| 7. Serialization overhead | Fingerprint/serialisasi berada di luar region timing semua matrix; import matrix mengukur facade call (termasuk produksi `ImportReport`); setup fixture dan validasi dikecualikan dari measured region | Implemented/observed |
| 8. FFI transfer overhead | Large-payload benchmark `scale_ffi_transfer_matrix` (viewport query / VOSviewer export / edge-list import, grid 50k/200k): boundary vs typed internal, byte-equal outputs; JSON boundary overshoot 0.83–1.07 s mean per call | **Measured (in-process JSON)**; marshalling UniFFI asli ke/dari Kotlin tidak terukur dari Rust |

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

### Dispatch terbaru: `53035798039` (ubuntu, head `0b671fa`, job `164223559215`) + windows `53035801139` (job `164223029175`) — netgen cancellation matrix (hardening coupling)

`Cancellation latency benchmark (opt-in)` **SUCCESS** — matrix terakhir
kini **sebelas**: `scale_netgen_cancellation_latency` di
`bibsna-netgen` (`cooccurrence_network` 20k keyword co-occurrence dan
`bibliographic_coupling` 5k; fixture identik resource matrix; delay
1/5/20 ms; 18 sampel/6 kasus) lulus completeness gate **18/6** di
ubuntu-latest. Head `0b671fa` sekaligus mengeraskan
`bibliographic_coupling`: checkpoint per 1.024 eligible papers (ref-list
build), per 1.024 dokumen + 8.192 langkah (inverted-index postings), dan
per 8.192 pair expansions (`pair_shared`); error variant tidak berubah
(`NetgenError::Cancelled`). Cross-runner windows-latest (`53035801139`,
`Cancellation latency cross-runner benchmark`) juga lulus seluruh gate
(9/3, 36/12, 63/21, 18/6, 18/6, 18/6, 18/6, 27/9, 18/6, 36/12, **18/6**)
— annotation windows menampilkan shortest-path `36 samples, 12 cases`
secara verbatim; garis netgen tidak terlihat karena cap annotation,
tetapi job hijau hanya mungkin bila `check ... 18 6` lulus.
`fmt/clippy/test/deny/audit` pada dispatch yang sama juga **SUCCESS**.
Detail di
[`netgen-cancellation-matrix.md`](netgen-cancellation-matrix.md).

### Dispatch `53033488768` (ubuntu, head `6260225`, job `164216271924`) + windows `53033491652` (job `164215456295`) — shortest path weighted extension

`Cancellation latency benchmark (opt-in)` **SUCCESS** — matrix shortest
path diperluas dari jalur BFS unweighted menjadi **kedua jalur**
`BibSnaEngine::shortest_path`: BFS (`weighted=false`) dan Dijkstra
non-negatif (`weighted=true`, `IndexedGraph::dijkstra_cancellable`).
Fixture sama (ring 50k seed `0`→`25000`; grid directed 50k/200k seed
`12500`→`49999`; weights deterministik non-uniform: ring `1.0 + (i % 7)
* 0.25`, grid `1.0 + (i % 5) * 0.5`); 2 fixture × 2 weighting × 3 delay
× 3 sampel → **36 sampel/12 kasus**. Gate kelengkapan
**36 sampel/12 kasus** lulus di ubuntu-latest; cross-runner windows-latest
(`53033491652`, `Cancellation latency cross-runner benchmark`) juga
lulus seluruh gate (9/3, 36/12, 63/21, 18/6, 18/6, 18/6, 18/6, 27/9,
18/6, **36/12**) — annotation verbatim `windows-latest
benchmark-shortest-path-cancellation-windows.log completeness passed:
36 samples, 12 cases`. `fmt/clippy/test/deny/audit` pada dispatch yang
sama juga **SUCCESS**. Detail di
[`shortest-path-cancellation-matrix.md`](shortest-path-cancellation-matrix.md).

### Dispatch `53029355868` (ubuntu, head `a654333`, check-run `164201703176`) + windows `53029359120` (check-run `164201807966`) — shortest path matrix

`Cancellation latency benchmark (opt-in)` **SUCCESS** — matrix cancellation
kini **sepuluh**: `scale_shortest_path_cancellation_latency` di
`bibsna-core` (`BibSnaEngine::shortest_path`, jalur BFS unweighted; ring
50k `0`→`25000` dan grid directed 50k/200k seed `12500`→`49999`;
delay 1/5/20 ms; 18 sampel/6 kasus) lulus completeness gate **18/6** di
ubuntu-latest; cross-runner windows-latest (`53029359120`) juga lulus
sepuluh gate (9/3, 36/12, 63/21, 18/6, 18/6, 18/6, 18/6, 27/9, 18/6,
**18/6**) — annotation verbatim `windows-latest
benchmark-shortest-path-cancellation-windows.log completeness passed:
18 samples, 6 cases`. Head `a654333` juga mengeraskan `shortest_path`
ke `IndexedGraph::build_cancellable` (pola ADR-0031; error variant tidak
berubah). `fmt/clippy/test/deny/audit` pada head yang sama **SUCCESS**
(check-run `164200259775`); `Territory and purity guards` **SUCCESS**
(`164200259300`). Job opt-in; tidak berjalan pada push/PR. Detail di
[`shortest-path-cancellation-matrix.md`](shortest-path-cancellation-matrix.md).

### Dispatch `52751765838` (ubuntu, head `912fe55`, check-run `163270258418`) + windows `52752518689` (check-run `163272774118`) — hardening ADR-0031

`Cancellation latency benchmark (opt-in)` **SUCCESS** pada head yang sama:
`fmt/clippy/test/deny/audit`, `Territory and purity guards`, `Windows
x86_64-msvc core check`, `Android arm64-v8a`, dan `Build, test, package
(windows-latest)` semua **SUCCESS** (check-run `163244887231`/
`163244949348`/`163244887944`/`163244887551`/`163245716297`). Head
`912fe55` mengimplementasikan hardening ADR-0031 untuk temuan ego:
`BibSnaEngine::ego_network` kini membangun `IndexedGraph` melalui
`IndexedGraph::build_cancellable` (checkpoint setiap 4.096 item di validate
dan id-index, setiap 8.192 edge di loop adjacency; varian cancellable
baru di `bibsna-model`/`bibsna-algo`; error variant tidak berubah —
`CoreError::Algo(AlgoError::Cancelled)`). Gate ego **18/6** lulus di
ubuntu (`163270258418`) dan windows (`163272774118`, sembilan matrix,
annotation ego verbatim `18 samples, 6 cases`). Perbaikan latency per
kasus tetap tidak retrievable dari sandbox (cap annotation; artifact EOF);
yang disokong data adalah gate + correctness. Pendahulu gagal:
`52740895234`/`52741936687` (fmt), `52742684329` (clippy
`manual_is_multiple_of`) — tidak dipakai sebagai bukti. Detail di
[`ego-cancellation-matrix.md`](ego-cancellation-matrix.md).

### Dispatch `52253262295` (head `3fa4199`, job `161589299958`) + windows `52253266332` (check-run `161589409324`)

`Cancellation latency benchmark (opt-in)` **SUCCESS** — matrix cancellation
kini **sembilan**: `scale_ego_cancellation_latency` di `bibsna-core`
(`BibSnaEngine::ego_network`; ring 50k seed `0` dan grid directed 50k/200k
seed `12500`; `max_hops=3`; delay 1/5/20 ms; 18 sampel/6 kasus) lulus
completeness gate **18/6** di ubuntu-latest; cross-runner windows-latest
(`52253266332`) juga lulus sembilan gate termasuk ego (18/6; terlihat
verbatim pada annotation windows). Temuan: `IndexedGraph` penuh dibangun
sebelum token diperiksa; latency ego didominasi sisa pembangunan indeks
(lihat [`ego-cancellation-matrix.md`](ego-cancellation-matrix.md)).
Ringkasan per kasus ego tidak retrievable dari sandbox (annotation cap);
kelulusan dijamin gate pada job hijau. `fmt/clippy/test/deny/audit` pada
head yang sama juga SUCCESS. Job opt-in; tidak berjalan pada push/PR.
Catatan proses: dispatch `52252501025` (head `a46a872`) gagal compile
(`RING_NODES` tidak terdefinisi; diperbaiki di `3fa4199`); artifact ego
ubuntu pada dispatch ini tidak tersedia (langkah upload belum ada;
ditambahkan setelahnya; dispatch `52255317648` head `bb360b4` (job
`161596608137`) **SUCCESS** dengan artifact `benchmark-ego-cancellation-latency-log`
ID `18033567207`, `expired=false`).

### Dispatch `52250960578` (head `2ec191c`, job `161581895544`)

`Operation-isolated graph resource benchmark (opt-in)` **SUCCESS** — matrix
graph resource kini **15 kasus/45 sampel**: dua kasus baru adalah
`ego_network_3hop_ring_50k` (facade `BibSnaEngine::ego_network`, seed `0`,
`max_hops=3`, ring 50k; `IndexedGraph` penuh dibangun di dalam operasi
terukur — 250.054 allocation events / ~20,3 MB; wall mean 0.132660 s; peak
RSS process mean 44.575 KiB; delta mean 16.357 KiB) dan
`openalex_execute_oql_precancelled` (token dicancel sebelum HTTP; CI tidak
pernah memanggil OpenAlex live; wall mean 0.000010091 s; 2 allocation
events/40 byte; peak RSS process mean 6.527 KiB; delta mean 640 KiB).
Netgen pada dispatch ini: cooccurrence wall mean 0.246929 s (coupling
0.604655 s) dengan allocation counts identik (796907/795882). Gate
45/15 lulus; annotation check-run menampilkan empat notice untuk kasus
baru/netgen; `fmt/clippy/test/deny/audit` (`161581895171`),
`Operation-isolated resource benchmark` (`161581895329`) dan
`Resource usage benchmark` (`161581894885`) pada dispatch yang sama juga
SUCCESS. Detail di
[`resource-graph-matrix.md`](resource-graph-matrix.md). Job opt-in;
tidak berjalan pada push/PR.

### Dispatch `52253266332` (windows-latest, head `3fa4199`, check-run `161589409324`)

`ci-windows.yml` job opt-in `Cancellation latency cross-runner benchmark
(windows-latest, opt-in)` **SUCCESS** — matrix cancellation kini
**sembilan**: seluruh delapan matrix sebelumnya lulus gate (9/3, 36/12,
63/21, 18/6, 18/6, 18/6, 18/6, 27/9) dan `scale_ego_cancellation_latency`
baru juga lulus gate **18/6**; annotation check-run menampilkan verbatim
`windows-latest benchmark-ego-cancellation-windows.log completeness
passed: 18 samples, 6 cases`. Artifact
`benchmark-cancellation-windows-latency-logs` ID `18031084377`
(`expired=false`). `Territory and purity guards` dan `Build, test,
package (windows-latest)` juga SUCCESS pada dispatch yang sama. Job
opt-in; tidak berjalan pada push/PR. Ringkasan per kasus per operasi
 tetap retrievable hanya sebagian (cap annotation 10/check-run); tidak
 dideklarasikan sebagai confidence interval ataupun SLO.

### Dispatch `52245018838` (head `f7c2af7`, job `161562990959`)

`ci-windows.yml` job opt-in `Cancellation latency cross-runner benchmark
(windows-latest, opt-in)` **SUCCESS** — seluruh delapan matrix cancellation
berjalan di `windows-latest` dengan gate kelengkapan yang sama (9/3, 36/12,
63/21, 18/6, 18/6, 18/6, 18/6, 27/9). Annotation check-run: delapan notice
completeness lulus; ringkasan yang terlihat verbatim: projection raw delay
1/5/20 ms mean cancel 0.001583/0.001475/0.003682 s (build_elapsed
0.007398400) dan cosine delay 1 ms 0.001804 s; analysis Leiden delay
1/5/20 ms mean cancel 0.177455/0.177379/0.156058 s; betweenness delay
1/5/20 ms 0.048894/0.047784/0.029260 s; `correctness=passed cancelled=true`
di mana pun terlihat. Ringkasan lain tidak retrievable dari sandbox
(cap 10/check-run; artifact EOF). Artifact
`benchmark-cancellation-windows-latency-logs` ID `18028969015`
(`expired=false`). `fmt/clippy/test/deny/audit` pada head yang sama juga
SUCCESS. Detail di
[`windows-cancellation-matrix.md`](windows-cancellation-matrix.md).
Windows menjalankan matrix cancellation saja (resource procfs-only); job
opt-in dan tidak berjalan pada push/PR.

### Dispatch `52242508545` (head `6e43b46`, job `161555700040`)

`Cancellation latency benchmark (opt-in)` **SUCCESS** — matrix render dokumen
baru (`scale_document_export_cancellation_latency` di `bibsna-render`;
`render_svg_cancellable`/`render_pdf_cancellable`/`render_png_cancellable`
pada korpus sintetis ring 50.000 node/50.000 edge, posisi golden-angle
spiral deterministik; opsi produksi default; delay 1/5/20 ms × 3 sampel +
1 warm-up) lulus completeness gate **27 sampel/9 kasus**. Annotation
check-run hanya menampilkan 10 notice teratas (KDE); ringkasan document
export tidak retrievable dari sandbox (artifact tidak dapat diunduh —
EOF); keberadaan dan kelulusan seluruh 9 ringkasan dijamin gate dan job
hijau. Artifact `benchmark-document-export-cancellation-latency-log` ID
`18029225865` (`expired=false`). Detail di
[`document-export-cancellation-matrix.md`](document-export-cancellation-matrix.md).
`fmt/clippy/test/deny/audit` pada head yang sama juga SUCCESS. Catatan:
dispatch pendahulu `52241894141` pada head `36f8b1b` gagal pada
`cargo test --workspace` (empat wrapper `render_*` mengembalikan
`Result` tetapi memakai `.expect(...)`); diperbaiki di `6e43b46`
(wrapper kini mengembalikan `Result` langsung) dan diverifikasi ulang.

### Dispatch `52239169873` (head `c978db9`, job `161545123540`)

`Cancellation latency benchmark (opt-in)` **SUCCESS** — matrix KDE heatmap
baru (`scale_kde_cancellation_latency` di `bibsna-render`;
`density_grid_cancellable` pada korpus sintetis 5.000 titik golden-angle
spiral deterministik, grid 128×128, bandwidth 2.5; jalur unit-weights dan
explicit-weights; delay 1/5/20 ms × 3 sampel + 1 warm-up) lulus
completeness gate **18 sampel/6 kasus**. Annotation check-run hanya
menampilkan 10 notice teratas; dua ringkasan terlihat verbatim (uniform
weights delay 1 ms: mean total 0.001148 s, mean cancel 0.000069 s; delay
5 ms: mean total 0.005098 s, mean cancel 0.000022 s;
`build_elapsed_secs=0.000303649`); empat ringkasan lain tidak retrievable
dari sandbox (artifact tidak dapat diunduh — EOF); keberadaan dan
kelulusan keenamnya dijamin gate dan job hijau. Artifact
`benchmark-kde-cancellation-latency-log` ID `18027112156`
(`expired=false`). Detail di
[`kde-cancellation-matrix.md`](kde-cancellation-matrix.md).
`fmt/clippy/test/deny/audit` pada head yang sama juga SUCCESS.

### Dispatch `52231112628` (head `6e403fe`, job `161519065934`)

`Cancellation latency benchmark (opt-in)` **SUCCESS** — matrix projection
baru (`scale_bipartite_projection_cancellation_latency` di `bibsna-netgen`;
`bipartite_projection_cancellable` pada korpus sintetis 2.000 left
entities/25.000 edge, mode Raw dan Cosine; delay 1/5/20 ms × 3 sampel + 1
warm-up) lulus completeness gate **18 sampel/6 kasus** dengan seluruh hasil
`correctness=passed cancelled=true`. Mean cancel latency: raw 0.001310/0.001586/
0.003579 s; cosine 0.001148/0.001360/0.003824 s pada delay 1/5/20 ms
(operasi tidak pernah selesai pada kasus terukur; latency = waktu sampai
safepoint antar-check 256 iterasi). Matrix Louvain/layout/import/analysis/
export pada job yang sama juga SUCCESS kembali (9/3, 36/12, 63/21, 18/6,
18/6). Artifact `benchmark-bipartite-projection-cancellation-latency-log`
ID `18023559203` (`expired=false`). Detail di
[`bipartite-projection-cancellation-matrix.md`](bipartite-projection-cancellation-matrix.md).
`fmt/clippy/test/deny/audit` pada head yang sama juga SUCCESS.

### Dispatch `52180584439` (head `ba81f14`, job `161356826110`)

`Operation-isolated graph resource benchmark (opt-in)` **SUCCESS** — matrix
diperluas menjadi **39 measured samples/13 cases** dengan dua kasus
network-build baru (`netgen_keyword_cooccurrence_20k`, 20k papers sintetis
lima author keywords dari vocabulary 1.000 term; `netgen_bibliographic_coupling_5k`,
5k papers enam references dari pool 1.500 string sintetis). Seluruh gate
lulus; seluruh jobs SUCCESS (`fmt/clippy/test/deny/audit` `161356826209`).
Annotation netgen: cooccurrence wall mean 0.293330 s, cpu user 0.29 s,
peak RSS delta 8.613 KiB, 796.907 alloc events / 20.916.912 byte,
deterministic, correctness passed; coupling wall mean 0.691932 s, cpu user
0.67 s, peak RSS delta 29.593 KiB, 795.882 alloc events / 72.682.232 byte,
deterministic, correctness passed. Artifact `benchmark-resource-graph-log`
ID `18003538424` (`expired=false`). Detail di
[`resource-graph-matrix.md`](resource-graph-matrix.md). Dispatch `52179602969`
pada head `075f0cf` (netgen awal) dibatalkan; head itu gagal
`fmt/clippy/test/deny/audit` (`52179483140`; inline format args invalid)
dan tidak dipakai sebagai bukti; perbaikan ada pada `ba81f14`
(`52180090475` SUCCESS sebelum dispatch). Angka 13 kasus pada run ini
digate 39/13; angka 11 kasus lama dibaca dari dispatch sebelumnya.

### Dispatch `52173639358` (head `b9f47e2722d1c007c1571a1129786814ec4b945b`, job `161335801224`)

`Operation-isolated graph resource benchmark (opt-in)` **SUCCESS** — matrix
diperluas menjadi **33 measured samples/11 cases** dengan tiga kasus baru
(`betweenness_exact_20k` exact all-sources Brandes `normalized=true` seed
`42`; `leiden_ring_50k` `resolution=1.0` seed `42`; `export_vosviewer_map_50k`
jalur positions). Seluruh gate termasuk awk `cpu/rss_supported` lulus
(dispatch pertama dengan 11 kasus; seluruh jobs dispatch itu SUCCESS; job
`fmt/clippy/test/deny/audit` pada head yang sama juga SUCCESS). Annotation
10 dari 11 ringkasan terlihat; annotation export `.map` terpotong oleh
limit 10 annotation per step GitHub dan hanya gate + artifact yang menjadi
bukti untuk kasus itu. Ringkasan: betweenness 20k mean 31.608967 s
terinstrumentasi (cpu user 111.68 s, alloc events 400.481.673 / 48,9 GB
bytes — deterministic persis); Leiden 50k mean 3.889961 s; Louvain 50k mean
3.902552 s; viewport query mean 0.161714 s. Artifact
`benchmark-resource-graph-log` ID `18001159438` (`expired=false`). Detail
ada di [`resource-graph-matrix.md`](resource-graph-matrix.md). Job resource
operation-isolated (33/11) dan process-level RIS pada dispatch yang sama
juga SUCCESS (artifact `18001278546`, `18002631470`). Angka terinstrumentasi
bukan baseline uninstrumented.

### Dispatch `52128595542` (head `e1bafa4f98d22d10088d45a60cc75da31b82e189`, job `161191560241`)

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

### Dispatch `52141760797` (head `0eccccd1c2f362f4c0c189039a5c598bf55407cb`, job `161232133360`)

`Scale, PNG DPI, and import benchmarks (opt-in)` **SUCCESS** — matrix FFI
transfer baru (`scale_ffi_transfer_matrix`; grid 50k/200k; viewport query
`lod=0` bounds penuh atribut `kind`; VOSviewer `.map` export dengan positions
eksplisit; import `edge_list_csv` 200k baris) lulus completeness gate **9
samples/3 cases** dengan seluruh hasil `correctness=passed` dan output
boundary == output internal. Mean delta boundary−internal: viewport query
0.848133 s, export 0.573405 s, import 1.069478 s (input fixture 16.425.711
byte; response 5,75/1,30/11,24 MB). Matrix scale lain pada job yang sama juga
SUCCESS (18 Louvain samples/6 datasets; FA2 BH 9/3; viewport 15/5; viewport
query 36/12; DPI 6/2; import RIS 3/1; throughput 21/7; dedup 12/4;
import+dedup 6/2), dan regression check 50k ring lulus. Artifact
`benchmark-ffi-transfer-log` ID `17989396049` (`expired=false`). Detail di
[`ffi-transfer-matrix.md`](ffi-transfer-matrix.md). Push `07be4d9` gagal
`fmt/clippy/test` (E0382 use-after-move pada per-sample annotation) dan
perbaikan `0eccccd` hijau; dispatch pertama `52140604841` gagal pada kompilasi,
bukan correctness.

### Dispatch `52170829691` (head `c6af6c8`, job `161325527146`)

`Cancellation latency benchmark (opt-in)` **SUCCESS** — matrix export baru
(`scale_export_cancellation_latency` di `bibsna-render`; VOSviewer `.map`
50k ring, jalur positions eksplisit dan jalur atribut Number; delay
1/5/20 ms × 3 sampel + 1 warm-up) lulus completeness gate **18 sampel/6
kasus** dengan seluruh hasil `correctness=passed cancelled=true`. Mean cancel
latency jalur positions: 0.037627/0.034130/0.018424 s pada delay 1/5/20 ms;
jalur atribut: 0.065053/0.060520/0.045641 s. Matrix Louvain/layout/import/
analysis pada job yang sama juga SUCCESS kembali (9/3, 36/12, 63/21, 18/6).
Artifact `benchmark-export-cancellation-latency-log` ID `18000436241`
(`expired=false`). Detail di
[`export-cancellation-matrix.md`](export-cancellation-matrix.md).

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
   dispatch `52128595542` (24/8), diperluas pada dispatch `52173639358`
   (33/11, termasuk betweenness exact 20k, Leiden 50k, dan export `.map`
   50k), dan pada dispatch `52180584439` (39/13, termasuk netgen
   network-build cooccurrence/coupling); lihat `resource-graph-matrix.md`;
   eksekusi OQL penuh (jaringan) tetap gap tercatat, bukan bagian dari klaim skala; ego network dan boundary cancellation OQL kini terukur
   master §26.
3. Cancellation latency mencakup operasi non-import/layout/Louvain yang masuk
   surface CORE, atau surface/document membatasi operasi yang disupport.
   Sebagian terpenuhi: exact betweenness 20k dan Leiden 50k diverifikasi pada
   dispatch `52132673197` (18/6); export VOSviewer `.map` 50k (jalur
   positions/atribut) diverifikasi pada dispatch `52170829691` (18/6);
   bipartite projection Raw/Cosine diverifikasi pada dispatch
   `52231112628` (18/6); KDE heatmap diverifikasi pada dispatch
   `52239169873` (18/6); render dokumen SVG/PDF/PNG diverifikasi pada
   dispatch `52242508545` (27/9); OQL live belum tercakup (ego network dan boundary cancellation OQL terukur pada dispatch `52250960578`).
4. Baseline lintas-runner atau confidence/variance claim yang cukup untuk
   threshold pemulihan regresi; satu runner tidak cukup untuk SLO.
5. FFI transfer overhead/large payload benchmark bila boundary UniFFI diklaim
   sebagai part of performance gate. **Terpenuhi secara in-process** pada
   dispatch `52141760797` (head `0eccccd`, job `161232133360`): 3 kasus × 3
   sampel, boundary vs typed internal, correctness per sampel (byte equality
   viewport/export; graph Value equality import), artifact
   `benchmark-ffi-transfer-log` id `17989396049`; marshalling UniFFI asli
   ke/dari Kotlin dan konsumsi UI tetap tidak terukur dari Rust.
6. Semua hasil dari commit yang sama (atau tercatat sebagai observational
   terpisah) dengan CI hijau penuh dan artifact/annotation yang dapat diaudit.

**Saat ini butir 2 dan 5 terpenuhi untuk workload/batas yang disebutkan
masing-masing; butir 1, 3, dan 4 belum terpenuhi; karena itu full master §26
tetap `not-started`/`partial`, bukan verified.** Butir 1 (fixture nyata)
diblokir license clearance; butir 3 kini tercakup untuk
Louvain/layout/import/exact betweenness/Leiden/export `.map` besar/
bipartite projection/KDE heatmap/render dokumen SVG/PDF/PNG/ego network —
OQL penuh (jaringan) belum; butir 4 kini dua runner (ubuntu + windows; lihat
`windows-cancellation-matrix.md` dan dispatch `52253266332` untuk sembilan
matrix) namun tetap bukan confidence interval; butir 5 terpenuhi sebagai
benchmark
in-process JSON, bukan sebagai pengukuran marshalling UniFFI ke/dari Kotlin.
