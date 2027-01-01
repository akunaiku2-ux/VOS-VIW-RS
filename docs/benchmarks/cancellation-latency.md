# Cancellation latency matrix — master §26 increment

Status: **verified for one actual CI run**. Angka berikut dibaca dari annotation
CI job `159583477742` pada run [`51629036032`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51629036032),
bukan dari estimasi atau durasi job. Job CI inti `159583477366` pada run yang
sama juga sukses pada commit `5503d67713865023128ccc3bde3f67b61ae3d273`.

## Cakupan dan definisi metrik

Test `scale_cancellation_latency` di `bibsna-algo` memakai ring undirected
50.000 node/50.000 edge, seed `42`, dan resolution `1.0`. Graph dibangun sekali;
waktu konstruksi dicatat terpisah. Setiap delay (`1 ms`, `5 ms`, `20 ms`) memiliki
satu warm-up dan tiga sampel terukur.

Thread canceller mengambil timestamp segera sebelum `CancellationToken::cancel()`.
`total_secs` mengukur panggilan `louvain` sampai kembali; `cancel_latency_secs`
mengukur timestamp request cancellation sampai job kembali dengan
`AlgoError::Cancelled`. Graph construction dan join thread tidak termasuk dalam
kedua metrik tersebut. Correctness berarti error terstruktur dan token memang
berada dalam state cancelled; timing tidak diklaim deterministik.

## Reproduksi

```text
cargo test -p bibsna-algo --locked --test cancellation_matrix -- --ignored scale_cancellation_latency --nocapture
```

Dispatch CI menggunakan input `cancellation=true`; job scale/viewport lama
dilewati, sedangkan job cancellation menjalankan matrix Louvain, layout, dan
paper-import.

## Hasil aktual

Semua nilai dalam detik. `Total min–max` dan `Cancel min–max` mencakup tiga
sampel terukur; mean dan range dihitung dari sampel yang sama.

| Case | Total min–max | Total mean | Cancel min–max | Cancel mean | Cancel range |
|---|---|---:|---|---:|---:|
| `delay_1ms` | 0.107916175–0.111114845 | 0.109366922 | 0.106763464–0.109971973 | 0.108229809 | 0.003208509 |
| `delay_5ms` | 0.113265421–0.113584927 | 0.113379639 | 0.108046741–0.108463851 | 0.108217733 | 0.000417110 |
| `delay_20ms` | 0.108882282–0.110306527 | 0.109571503 | 0.088746906–0.090176745 | 0.089388493 | 0.001429839 |

`build_elapsed_secs` pada ketiga ringkasan adalah `0.064456982` s. Completeness
gate CI lulus dengan **9 samples, 3 cases**. Latency yang teramati dipengaruhi
batas pemeriksaan token kooperatif dan scheduling runner; satu run tidak cukup
untuk SLO, interval kepercayaan, atau baseline regresi.

## Paper-import increment

Job opt-in yang sama kini juga menjalankan `scale_import_cancellation_latency`
untuk facade paper import PubMed XML, EndNote XML, CSV, RIS, BibTeX, MEDLINE
NBIB, dan EndNote Tagged. Dispatch aktual `52000771685` pada head `e1f30e9`
lulus **63 sampel/21 case-delay combinations**; semua hasil berupa `Cancelled`,
dengan gate **9 sampel/3 case** untuk setiap format. Checkpoint kooperatif,
progress, dan test pre/intermediate/final cancellation didokumentasikan pada
[`import-cancellation-matrix.md`](import-cancellation-matrix.md). Bukti ini
masih satu runner dengan fixture sintetis, bukan SLO atau cakupan §26 penuh.

## Analysis increment

Job opt-in yang sama kini juga menjalankan `scale_analysis_cancellation_latency`
untuk permukaan analisis non-import/non-layout/non-Louvain: exact all-sources
Brandes betweenness pada ring 20.000 node (`normalized=true`, seed `42`) dan
Leiden pada ring 50.000 node (`resolution=1.0`, seed `42`), dengan delay
`1/5/20 ms`. Dispatch aktual `52132673197` pada head `29bfad7` lulus completeness
gate **18 sampel/6 kasus**; semua hasil berupa `Cancelled`. Angka, definisi
metrik, reproduksi, dan batas satu-runner ada di
[`analysis-cancellation-matrix.md`](analysis-cancellation-matrix.md).

## Bipartite projection increment

Job opt-in yang sama kini juga menjalankan `scale_bipartite_projection_cancellation_latency`
untuk permukaan netgen: `bipartite_projection_cancellable` (ADR-0026) pada
korpus sintetis 2.000 entitas kiri / 25.000 edge, mode Raw dan Cosine,
dengan delay `1/5/20 ms`. Dispatch aktual `52231112628` pada head
`6e403fe` lulus completeness gate **18 sampel/6 kasus**; semua hasil berupa
`NetgenError::Cancelled` (mean cancel latency 0.0011–0.0038 s; operasi
tidak pernah selesai pada kasus terukur). Angka, definisi metrik,
reproduksi, dan batas satu-runner ada di
[`bipartite-projection-cancellation-matrix.md`](bipartite-projection-cancellation-matrix.md).

## KDE heatmap increment

Job opt-in yang sama kini juga menjalankan `scale_kde_cancellation_latency`
untuk permukaan KDE heatmap di `bibsna-render`: `density_grid_cancellable`
pada korpus sintetis 5.000 titik (golden-angle spiral deterministik), grid
128×128, bandwidth 2.5, jalur unit-weights dan explicit-weights, dengan
delay `1/5/20 ms`. Dispatch aktual `52239169873` pada head `c978db9` lulus
completeness gate **18 sampel/6 kasus**; semua hasil berupa
`RenderError::Cancelled`. Angka yang terlihat verbatim (uniform weights):
delay 1 ms → mean total 0.001148 s, mean cancel 0.000069 s; delay 5 ms →
mean total 0.005098 s, mean cancel 0.000022 s; empat ringkasan lain tidak
retrievable dari sandbox (annotation cap 10; artifact tidak dapat diunduh);
keberadaannya dijamin gate kelengkapan dan job hijau. Detail di
[`kde-cancellation-matrix.md`](kde-cancellation-matrix.md).

## Document export increment (SVG/PDF/PNG)

Job opt-in yang sama kini juga menjalankan
`scale_document_export_cancellation_latency` untuk permukaan render dokumen
di `bibsna-render`: `render_svg_cancellable`, `render_pdf_cancellable`, dan
`render_png_cancellable` pada korpus sintetis ring 50.000 node/50.000 edge
(posisi golden-angle spiral deterministik), dengan delay `1/5/20 ms`.
Dispatch aktual `52242508545` pada head `6e43b46` lulus completeness gate
**27 sampel/9 kasus**; semua hasil berupa `RenderError::Cancelled`. Angka
ringkasan per kasus tidak diklaim verbatim (annotation cap 10; artifact
tidak retrievable dari sandbox); keberadaan dan kelulusan seluruh ringkasan
dijamin gate dan job hijau. Detail di
[`document-export-cancellation-matrix.md`](document-export-cancellation-matrix.md).

## Export increment

Job yang sama juga menjalankan `scale_export_cancellation_latency` untuk
export dokumen besar: VOSviewer `.map` pada ring 50.000 node/50.000 edge,
dua jalur nyata (positions eksplisit dan jalur atribut Number
`x`/`y`/`cluster`/`weight`), dengan delay `1/5/20 ms`. Dispatch aktual
`52170829691` pada head `c6af6c8` lulus completeness gate **18 sampel/6
kasus**; semua hasil berupa `RenderError::Cancelled`. Angka, definisi metrik,
reproduksi, dan batas satu-runner ada di
[`export-cancellation-matrix.md`](export-cancellation-matrix.md).

Job opt-in yang sama kini juga menjalankan `scale_analysis_cancellation_latency`
untuk permukaan analisis non-import/non-layout/non-Louvain: exact all-sources
Brandes betweenness pada ring 20.000 node (`normalized=true`, seed `42`) dan
Leiden pada ring 50.000 node (`resolution=1.0`, seed `42`), dengan delay
`1/5/20 ms`. Dispatch aktual `52132673197` pada head `29bfad7` lulus completeness
gate **18 sampel/6 kasus**; semua hasil berupa `Cancelled`. Angka, definisi
metrik, reproduksi, dan batas satu-runner ada di
[`analysis-cancellation-matrix.md`](analysis-cancellation-matrix.md).

## Layout increment

Job dispatch aktual `51942021308` pada head `ff83f28` lulus completeness gate
**36 sampel/12 case-delay combinations** untuk VOS, ForceAtlas2 exact,
ForceAtlas2 Barnes–Hut (`theta = 1.2`), dan Fruchterman–Reingold, dengan seluruh
hasil `AlgoError::Cancelled`. Ring sintetis 10.000 node/10.000 edge, satu
warm-up dan tiga sampel per algorithm/delay. Definisi metrik, tabel angka, setup
timing, reproduksi, artifact, dan batas satu-runner ada di
[`layout-cancellation-matrix.md`](layout-cancellation-matrix.md). Setup indeks
termasuk dalam `total_secs` dan cancellation latency panggilan publik; angka ini
bukan SLO atau bukti performance gate §26 penuh.

## Netgen network-build increment

Job opt-in yang sama kini juga menjalankan
`scale_netgen_cancellation_latency` untuk dua entry point `bibsna-netgen`:
`cooccurrence_network` (keyword co-occurrence 20k; fixture identik resource
matrix) dan `bibliographic_coupling` (5k papers × 6 refs dari pool 1.500).
Head `0b671fa` sekaligus mengeraskan `bibliographic_coupling` dengan
checkpoint per 1.024 eligible papers (ref-list build), per 1.024 dokumen +
8.192 langkah (inverted-index postings), dan per 8.192 pair expansions —
error variant tetap `NetgenError::Cancelled`. Delay 1/5/20 ms; 18
sampel/6 kasus. Dispatch aktual `53035798039` pada head `0b671fa` lulus
completeness gate **18 sampel/6 kasus**; cross-runner windows pada
dispatch `53035801139` (18/6; sebelas matrix). Angka per kasus tidak
diklaim (cap annotation; artifact EOF). Detail di
[`netgen-cancellation-matrix.md`](netgen-cancellation-matrix.md).

## Shortest path increment

Job opt-in yang sama kini juga menjalankan
`scale_shortest_path_cancellation_latency` untuk facade
`BibSnaEngine::shortest_path` pada **kedua jalur**: BFS unweighted
(`weighted=false`) dan Dijkstra non-negatif (`weighted=true`). Fixture
sama (ring 50k seed `0`→`25000`, grid directed 50k/200k seed
`12500`→`49999`; weights deterministik non-uniform), delay 1/5/20 ms; 2
fixture × 2 weighting; **36 sampel/12 kasus**. Dispatch aktual
`53033488768` pada head `6260225` lulus completeness gate
**36 sampel/12 kasus**; cross-runner windows pada dispatch
`53033491652` (36/12; sepuluh matrix) — annotation verbatim. Dispatch
historis (unweighted saja, 18/6) pada head `a654333`: `53029355868`
ubuntu / `53029359120` windows, keduanya **SUCCESS**. Head `a654333`
sekaligus memindahkan `shortest_path` ke `IndexedGraph::build_cancellable`
(hardening ADR-0031 yang sama dengan ego). Angka per kasus tidak
diklaim (cap annotation; artifact EOF). Detail di
[`shortest-path-cancellation-matrix.md`](shortest-path-cancellation-matrix.md).

## Ego network increment

Job opt-in yang sama kini juga menjalankan `scale_ego_cancellation_latency`
untuk facade `BibSnaEngine::ego_network` (query ego 1–3 hop yang dipakai
produk; ring 50k seed `0` dan grid directed 50k/200k seed `12500`,
`max_hops=3`), dengan delay `1/5/20 ms`. Dispatch aktual `52253262295`
pada head `3fa4199` lulus completeness gate **18 sampel/6 kasus**; seluruh
hasil terukur `correctness=passed cancelled=true`. Annotation check-run
tidak menampilkan ringkasan ego (annotation cap); angka per kasus tidak
diklaim. Temuan jujur dari matrix ini: `IndexedGraph` penuh dibangun
sebelum token diperiksa, sehingga cancellation dihormati pada checkpoint
BFS pertama — latency didominasi sisa pembangunan indeks, bukan
granularitas per node (lihat `ego-cancellation-matrix.md` dan
`resource-graph-matrix.md`; kandidat hardening/optimasi ADR-0031).
Cross-runner windows untuk matrix ini juga lulus pada dispatch
`52253266332` (18/6). Temuan tersebut dihardening pada head `912fe55`
(`IndexedGraph::build_cancellable` — cancellation dihormati di dalam
build, bukan setelah build penuh; varian `validate_cancellable`/
`index_map_cancellable` di `bibsna-model` memeriksa tiap 4.096 item dan
loop adjacency setiap 8.192 edge) dan diverifikasi ulang pada dispatch
ubuntu `52751765838` (gate 18/6) dan windows `52752518689` (18/6);
perbaikan latency per kasus tetap tidak retrievable dari sandbox. Detail,
definisi metrik, dan batas ada di
[`ego-cancellation-matrix.md`](ego-cancellation-matrix.md).

## Cross-runner increment (windows-latest)

Job opt-in `Cancellation latency cross-runner benchmark (windows-latest,
opt-in)` pada `ci-windows.yml` (input `cancellation=true`) menjalankan seluruh
delapan (kini sembilan, termasuk ego) matrix cancellation pada `windows-latest` dengan fixture,
delay, warm-up, dan sampel yang sama. Dispatch aktual `52245018838` pada head
`f7c2af7` lulus seluruh gate kelengkapan **9/3, 36/12, 63/21, 18/6, 18/6,
18/6, 18/6, 27/9**; semua hasil terukur `correctness=passed cancelled=true`.
Perbandingan awal (Leiden ~1.9–2.2× lebih lambat di windows; projection raw
sebanding), batas observasi dua-runner (bukan confidence interval, bukan SLO),
artifact, dan detail ada di
[`windows-cancellation-matrix.md`](windows-cancellation-matrix.md). Windows
menjalankan matrix cancellation saja; satu runner per dispatch tetap bukan
baseline untuk SLO.

## Yang masih belum diukur

- Cakupan cancellation core kini meliputi seluruh permukaan yang memiliki
  varian cancellable; cross-runner windows untuk seluruh sebelas matrix
  tersedia (lihat bagian di atas).
  Betweenness exact (ring 20k) dan Leiden (ring 50k) kini tercakup pada
  dispatch `52132673197`; export VOSviewer `.map` 50k (dua jalur) kini
  tercakup pada dispatch `52170829691`; bipartite projection (Raw/Cosine)
  tercakup pada dispatch `52231112628`; KDE heatmap kini tercakup pada
  dispatch `52239169873`; detail di
  [`analysis-cancellation-matrix.md`](analysis-cancellation-matrix.md),
  [`export-cancellation-matrix.md`](export-cancellation-matrix.md),
  [`bipartite-projection-cancellation-matrix.md`](bipartite-projection-cancellation-matrix.md) dan
  [`kde-cancellation-matrix.md`](kde-cancellation-matrix.md); render dokumen
  SVG/PDF/PNG kini tercakup pada dispatch `52242508545`; ego network kini
  tercakup pada dispatch `52253262295` (18/6; windows `52253266332`, 18/6);
  detail di
  [`document-export-cancellation-matrix.md`](document-export-cancellation-matrix.md)
  dan [`ego-cancellation-matrix.md`](ego-cancellation-matrix.md).
- Cancellation latency untuk fixture import bibliographic nyata tetap
  `not-started`. Matrix sintetis tujuh format (termasuk BibTeX, MEDLINE NBIB,
  dan EndNote Tagged) telah diverifikasi pada dispatch `52000771685`; detail
  ada di [`import-cancellation-matrix.md`](import-cancellation-matrix.md).
- Peak memory, CPU utilization, allocation count untuk cancellation, dan variasi
  statistik lintas beberapa run/runner tetap `not-started` (dua-runner
  observasional windows-latest tersedia; lihat di atas — bukan variasi
  statistik). Resource usage
  process-level untuk import RIS non-cancellation dicatat di
  [`resource-usage.md`](resource-usage.md).
- Fixture nyata berskala tetap `not-started`. Import RIS sintetis 20.000 record
  telah diverifikasi pada dispatch aktual `51658588958` (head `0d0e5a9`) dengan
  3 sampel/1 case; detail di `docs/benchmarks/import-matrix.md`. Ini bukan bukti
  cancellation latency import. Benchmark renderer export 300–600 DPI pada fixture
  sintetis telah diverifikasi pada dispatch aktual `51653982372` (head
  `4da2f349`) dengan 6 sampel/2 cases; detail di `docs/benchmarks/dpi-matrix.md`.
  Konsumsi API oleh UI tetap belum diverifikasi; boundary FFI DPI byte payload
  aditif ditambahkan melalui ADR-0021.

Log mentah Louvain, layout, dan import diunggah masing-masing sebagai artifact
`benchmark-cancellation-latency-log`,
`benchmark-layout-cancellation-latency-log`, dan
`benchmark-import-cancellation-latency-log`. Ringkasan juga tersedia sebagai
annotation CI agar dapat diaudit melalui API.
