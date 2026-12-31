# Cross-runner cancellation latency — windows-latest (master §26.4)

Status: **verified for actual dispatches on a second runner environment.**

**Update 2026-12-30 (sebelas matrix incl. netgen).** Dispatch
`53035801139` (head `0b671fa`, job `164223029175`) menjalankan
**sebelas** matrix cancellation; seluruh gate lulus (9/3, 36/12, 63/21,
18/6, 18/6, 18/6, 18/6, 27/9, 18/6, 36/12, **18/6**); gate netgen
18/6 — annotation netgen tidak terlihat (cap), job hijau hanya mungkin
bila `check ... 18 6` lulus; annotation shortest-path
`36 samples, 12 cases` terlihat verbatim.

**Update 2026-12-30 (weighted shortest path, 36/12).** Dispatch
`53033491652` (head `6260225`, job `164215456295`) menjalankan sepuluh
matrix cancellation dengan shortest path diperluas mencakup jalur
Dijkstra weighted; seluruh gate lulus (9/3, 36/12, 63/21, 18/6, 18/6,
18/6, 18/6, 27/9, 18/6, **36/12**); annotation verbatim: `windows-latest
benchmark-shortest-path-cancellation-windows.log completeness passed: 36
samples, 12 cases`. `fmt/clippy/test/deny/audit` juga **SUCCESS**.

**Update 2026-12-30 (sepuluh matrix).** Dispatch `53029359120` (head
`a654333`, check-run `164201807966`) menjalankan **sepuluh** matrix
cancellation (termasuk `scale_shortest_path_cancellation_latency`) dan
lulus seluruh gate (9/3, 36/12, 63/21, 18/6, 18/6, 18/6, 18/6, 27/9,
18/6, **18/6**); annotation verbatim: `windows-latest
benchmark-shortest-path-cancellation-windows.log completeness passed: 18
samples, 6 cases`.

**Update 2026-12-30 (hardening ADR-0031).** Dispatch `52752518689`
(head `912fe55`, check-run `163272774118`) menjalankan kembali sembilan
matrix pada kode hardened (`IndexedGraph::build_cancellable`) dan lulus
seluruhnya, termasuk ego `18 samples, 6 cases` (annotation verbatim).
Build/test/package windows pada push head yang sama juga SUCCESS
(check-run `163245716297`).

**Update 2026-12-28 (sembilan matrix).** Dispatch `52253266332` (head
`3fa4199`, job `161589409324` — job opt-in yang sama) menjalankan sembilan
matrix cancellation termasuk `scale_ego_cancellation_latency` (18/6) dan
lulus seluruh gate: `9/3, 36/12, 63/21, 18/6, 18/6, 18/6, 18/6, 27/9,
18/6`. Annotation check-run (terlihat verbatim): `windows-latest
benchmark-ego-cancellation-windows.log completeness passed: 18 samples, 6
cases`; demikian pula delapan notice completeness lainnya. `Territory and
purity guards` dan `Build, test, package (windows-latest)` juga SUCCESS.
Artifact `benchmark-cancellation-windows-latency-logs` ID `18031084377`
(`expired=false`). Isi di bawah (delapan matrix, dispatch `52245018838`)
tetap valid sebagai bukti historis untuk head `f7c2af7`.

Dispatch [`52245018838`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52245018838)
pada head `f7c2af7` menjalankan seluruh delapan matrix cancellation yang
terbukti di `ubuntu-latest` pada job opt-in baru `ci-windows.yml`
(`Cancellation latency cross-runner benchmark (windows-latest, opt-in)`;
check-run `161562990959`) — **SUCCESS**. Seluruh gate kelengkapan windows
lulus (lihat annotation di bawah).

Catatan: ini adalah observasi dua runner per head, **bukan** SLO dan
**bukan** confidence interval. windows-latest dan ubuntu-latest berbeda
arsitektur/OS dan keduanya GH-hosted; tetap satu proyek runner per
lingkungan, dan scheduling cancellation tidak diklaim deterministik.

## Apa yang diukur

Job `cancellation-windows-benchmark` di `.github/workflows/ci-windows.yml`
(opt-in, `workflow_dispatch` input `cancellation=true`) menjalankan test
`--ignored` yang sama dengan job ubuntu (`ci-rust.yml`): cancellation
Louvain, layout (VOS/FA2 exact/FA2 BH/FR), paper-import (tujuh format),
analysis (betweenness exact 20k + Leiden 50k), export `.map` (dua jalur),
bipartite projection (Raw/Cosine), KDE heatmap, dan document export
(SVG/PDF/PNG) — dengan fixture, delay (1/5/20 ms), warm-up (1), dan sampel
terukur (3) yang sama persis.

## Annotation yang terlihat (verbatim)

```
windows-latest benchmark-document-export-cancellation-windows.log completeness passed: 27 samples, 9 cases
windows-latest benchmark-kde-cancellation-windows.log completeness passed: 18 samples, 6 cases
windows-latest benchmark-bipartite-projection-cancellation-windows.log completeness passed: 18 samples, 6 cases
windows-latest benchmark-export-cancellation-windows.log completeness passed: 18 samples, 6 cases
windows-latest benchmark-analysis-cancellation-windows.log completeness passed: 18 samples, 6 cases
windows-latest benchmark-import-cancellation-windows.log completeness passed: 63 samples, 21 cases
windows-latest benchmark-layout-cancellation-windows.log completeness passed: 36 samples, 12 cases
windows-latest benchmark-cancellation-windows.log completeness passed: 9 samples, 3 cases
scale_bipartite_projection_cancellation_latency_summary: case=projection_cosine_2k left_entities=2000 edges=25000 delay=delay_1ms runs=3 warmup_runs=1 min_total_secs=0.003002600 max_total_secs=0.003922300 mean_total_secs=0.003319133 min_cancel_latency_secs=0.001333000 max_cancel_latency_secs=0.002204700 mean_cancel_latency_secs=0.001804133 range_cancel_latency_secs=0.000871700 build_elapsed_secs=0.007398400 correctness=passed cancelled=true
scale_bipartite_projection_cancellation_latency_summary: case=projection_raw_2k left_entities=2000 edges=25000 delay=delay_20ms runs=3 warmup_runs=1 min_total_secs=0.024065700 max_total_secs=0.024284900 mean_total_secs=0.024174567 min_cancel_latency_secs=0.003538500 max_cancel_latency_secs=0.003843900 mean_cancel_latency_secs=0.003681900 range_cancel_latency_secs=0.000305400 build_elapsed_secs=0.007398400 correctness=passed cancelled=true
scale_bipartite_projection_cancellation_latency_summary: case=projection_raw_2k left_entities=2000 edges=25000 delay=delay_5ms runs=3 warmup_runs=1 min_total_secs=0.006543600 max_total_secs=0.006817700 mean_total_secs=0.006663600 min_cancel_latency_secs=0.001326000 max_cancel_latency_secs=0.001655700 mean_cancel_latency_secs=0.001475200 range_cancel_latency_secs=0.000329700 build_elapsed_secs=0.007398400 correctness=passed cancelled=true
scale_bipartite_projection_cancellation_latency_summary: case=projection_raw_2k left_entities=2000 edges=25000 delay=delay_1ms runs=3 warmup_runs=1 min_total_secs=0.003060500 max_total_secs=0.003108900 mean_total_secs=0.003092400 min_cancel_latency_secs=0.001435300 max_cancel_latency_secs=0.001874700 mean_cancel_latency_secs=0.001582733 range_cancel_latency_secs=0.000439400 build_elapsed_secs=0.007398400 correctness=passed cancelled=true
scale_analysis_cancellation_latency_summary: case=leiden nodes=50000 edges=50000 delay=delay_20ms runs=3 warmup_runs=1 min_total_secs=0.174566100 max_total_secs=0.177304700 mean_total_secs=0.176368867 min_cancel_latency_secs=0.154077800 max_cancel_latency_secs=0.157086600 mean_cancel_latency_secs=0.156057767 range_cancel_latency_secs=0.003008800 build_elapsed_secs=0.141810300 correctness=passed cancelled=true
scale_analysis_cancellation_latency_summary: case=leiden nodes=50000 edges=50000 delay=delay_5ms runs=3 warmup_runs=1 min_total_secs=0.178825900 max_total_secs=0.189725800 mean_total_secs=0.182601767 min_cancel_latency_secs=0.173593500 max_cancel_latency_secs=0.184527200 mean_cancel_latency_secs=0.177379200 range_cancel_latency_secs=0.010933700 build_elapsed_secs=0.141810300 correctness=passed cancelled=true
scale_analysis_cancellation_latency_summary: case=leiden nodes=50000 edges=50000 delay=delay_1ms runs=3 warmup_runs=1 min_total_secs=0.176442900 max_total_secs=0.180597000 mean_total_secs=0.178825167 min_cancel_latency_secs=0.175222200 max_cancel_latency_secs=0.178904900 mean_cancel_latency_secs=0.177454767 range_cancel_latency_secs=0.003682700 build_elapsed_secs=0.141810300 correctness=passed cancelled=true
scale_analysis_cancellation_latency_summary: case=betweenness_exact nodes=20000 edges=20000 delay=delay_20ms runs=3 warmup_runs=1 min_total_secs=0.049480200 max_total_secs=0.050164000 mean_total_secs=0.049727000 min_cancel_latency_secs=0.029018600 max_cancel_latency_secs=0.029532700 mean_cancel_latency_secs=0.029260300 range_cancel_latency_secs=0.000514100 build_elapsed_secs=0.141810300 correctness=passed cancelled=true
scale_analysis_cancellation_latency_summary: case=betweenness_exact nodes=20000 edges=20000 delay=delay_5ms runs=3 warmup_runs=1 min_total_secs=0.051812000 max_total_secs=0.055321100 mean_total_secs=0.053241700 min_cancel_latency_secs=0.046382600 max_cancel_latency_secs=0.049601900 mean_cancel_latency_secs=0.047784000 range_cancel_latency_secs=0.003219300 build_elapsed_secs=0.141810300 correctness=passed cancelled=true
scale_analysis_cancellation_latency_summary: case=betweenness_exact nodes=20000 edges=20000 delay=delay_1ms runs=3 warmup_runs=1 min_total_secs=0.049581400 max_total_secs=0.050611800 mean_total_secs=0.050078333 min_cancel_latency_secs=0.048407700 max_cancel_latency_secs=0.049424700 mean_cancel_latency_secs=0.048893800 range_cancel_latency_secs=0.001017000 build_elapsed_secs=0.141810300 correctness=passed cancelled=true
```

Sisa ringkasan (Louvain, layout, import, export `.map`, KDE, document
export) tidak terlihat pada annotation check-run (cap 10) dan tidak
retrievable dari sandbox (artifact tidak dapat diunduh — EOF); kelulusan
 seluruh ringkasan tiap matrix dijamin gate kelengkapan pada job hijau
(9/3, 36/12, 63/21, 18/6, 18/6, 18/6, 18/6, 27/9).

## Observasi lintas-runner (indikatif, bukan SLO)

| Kasus (windows-latest) | ubuntu-latest sebelumnya | Catatan |
|---|---|---|
| `leiden` mean cancel 0.156058 / 0.177379 / 0.177455 s (20/5/1 ms) | 0.073320 / 0.087081 / 0.091977 s (dispatch `52132673197`) | ~1.9–2.2× lebih lambat di windows-latest |
| `betweenness_exact` mean cancel 0.029260 / 0.047784 / 0.048894 s | 0.006019 / 0.032954 / 0.025084 s | windows lebih lambat pada delay kecil |
| `projection_raw_2k` mean cancel 0.003682 / 0.001475 / 0.001583 s | 0.003579 / 0.001586 / 0.001310 s (dispatch `52231112628`) | sebanding |

Perbedaan material antar lingkungan ini konsisten dengan catatan
`section26-coverage.md` bahwa variasi runner bersifat material (1.3–1.5×+
pada workload tertentu) dan karena itu satu runner tidak cukup untuk SLO;
kedua lingkungan sekalipun tetap belum cukup untuk confidence interval.

## Artefak dan audit

- Run: [`52245018838`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52245018838) — `Cancellation latency cross-runner benchmark (windows-latest, opt-in)`, `Territory and purity guards`, dan `Build, test, package (windows-latest)` semuanya **SUCCESS** (push `f7c2af7`; tidak ada perubahan pada `windows/**` runtime).
- Check-run: `161562990959`; `fmt/clippy/test/deny/audit` pada head yang sama juga SUCCESS; `Android arm64-v8a + 16KB alignment + Kotlin bindings` SUCCESS.
- Artifact `benchmark-cancellation-windows-latency-logs` ID `18028969015` (`expired=false`).

## Batas

- Dua runner per dispatch, satu head; masih bukan confidence interval dan
  bukan baseline untuk SLO maupun threshold pemulihan regresi.
- Gh-hosted runner; VM berbeda antar-run; hasil timing tidak deterministik.
- Job opt-in; pada push/PR job ini di-skip (`if: workflow_dispatch && inputs.cancellation`).
- Windows tidak menjalankan matrix resource (procfs-only) — hanya
  cancellation timing yang diverifikasi lintas-runner di sini.
