# Ego-network cancellation latency matrix — master §26 increment

Status: **verified for actual CI dispatches on each of two runners**
(ubuntu-latest dan windows-latest) — ubuntu: `52253262295` (head
`3fa4199`) dan `52255317648` (head `bb360b4`, artifact ego tersedia);
windows: `52253266332` (head `3fa4199`). Angka per kasus **tidak diklaim verbatim**:
annotation check-run menampilkan ~10 notice per step dan notice ego tidak
bertahan pada check-run dispatch `52253262295`; artifact tidak retrievable
dari sandbox (EOF). Keberadaan dan kelulusan seluruh ringkasan dijamin gate
kelengkapan (18 sampel/6 kasus) pada job hijau. PR evidence rule berlaku:
tidak ada angka yang direkayasa.

## Cakupan dan definisi metrik

Test `scale_ego_cancellation_latency` di `bibsna-core` mengukur
cooperative cancellation untuk permukaan engine facade
`BibSnaEngine::ego_network` — query ego 1–3 hop yang dipakai produk
(W-05/A-03; master §5.16/§5.23):

- `ego_network_3hop_ring_50k` — ring undirected 50.000 node/50.000 edge,
  seed `"0"`, `max_hops = 3`.
- `ego_network_3hop_viewport_50k_200k` — grid directed 50.000 node/
  200.000 edge (250×200; pita edge `(source + 1 + band * 1009) % 50000`,
  band 0..3), seed `"12500"`, `max_hops = 3` (fixture identik dengan
  `resource_graph_matrix`).

Kedua kasus: delay `1 ms`, `5 ms`, `20 ms`; satu warm-up; tiga sampel
terukur per delay/kasus (18 sampel/6 kasus). Thread canceller tidur sesuai
delay, mengambil timestamp tepat sebelum `token.cancel()`;
`cancel_latency_secs` mengukur timestamp tersebut sampai job kembali dengan
error terstruktur. Correctness: hasil adalah
`Err(CoreError::Algo(AlgoError::Cancelled))` dan token berada dalam state
cancelled. Timing bersifat informasional; scheduling cancellation tidak
diklaim deterministik.

## Temuan (honest reading)

`ego_network` memeriksa token hanya selama BFS
(`IndexedGraph::bfs_tree_cancellable`, per node yang dikunjungi) dan sekali
setelah BFS; `IndexedGraph` penuh dibangun **sebelum** token diperiksa.
Konsekuensi terukur pada fixture ini: cancel yang diminta pada delay
1/5/20 ms mendarat saat pembangunan indeks masih berjalan, dan dihormati
pada checkpoint BFS pertama — sehingga `cancel_latency_secs` didominasi
waktu pembangunan `IndexedGraph` yang tersisa, bukan granularitas per node.
Ini konsisten dengan resource isolation di `resource-graph-matrix.md`
(250.054 allocation events / ~20,3 MB untuk 7 node terpilih; re-indexing
mendominasi). Temuan ini adalah kandidat optimasi/hardening (entry
`token.check()` sebelum pembangunan indeks; ADR-0031) — **bukan** klaim
bahwa ego "tidak bisa dicancel"; hasil terukur selalu `cancelled=true`
dengan correctness=passed.

## Actual evidence

- Dispatch `52253262295` (head `3fa4199`, ubuntu-latest, job
  `161589299958` — `Cancellation latency benchmark (opt-in)`) **SUCCESS**.
  Gate kelengkapan ego **18 sampel/6 kasus** lulus (diverifikasi oleh step
  `Check ego network cancellation latency completeness`; job hijau).
  `fmt/clippy/test/deny/audit` pada head yang sama juga SUCCESS.
  Ringkasan per kasus tidak retrievable dari sandbox (annotation cap; artifact
  EOF).
- Dispatch `52253266332` (head `3fa4199`, windows-latest, job
  `161589409324` — job opt-in
  `Cancellation latency cross-runner benchmark (windows-latest, opt-in)`)
  **SUCCESS**; seluruh sembilan matrix cancellation termasuk ego lulus gate
  (9/3, 36/12, 63/21, 18/6, 18/6, 18/6, 18/6, 27/9, **18/6**). Annotation
  windows: `windows-latest benchmark-ego-cancellation-windows.log
  completeness passed: 18 samples, 6 cases` (terlihat verbatim).
- Dispatch `52255317648` (head `bb360b4`, ubuntu-latest, job
  `161596608137` — `Cancellation latency benchmark (opt-in)`)
  **SUCCESS**; langkah upload artifact ego kini ada, sehingga artifact
  `benchmark-ego-cancellation-latency-log` ID `18033567207`
  (`expired=false`, 1.531 byte) tersedia; ZIP tidak dapat diunduh dari
  sandbox (EOF) — annotation ego tetap tidak muncul (cap 10/check-run),
  gate adalah bukti. Head `bb360b4` hanya menambah langkah upload + docs
  (tidak ada perubahan kode), sehingga observasi setara dengan `3fa4199`.
- `52252501025`/`52252504043` (head `a46a872`) **gagal** (error compile
  `RING_NODES` pada test; diperbaiki di `3fa4199`) dan
  `52248765202`/`52250387388`/`52250469108` (head `b0b5463`..`db0b412`)
  **gagal** pada `cargo fmt --check` — tidak dipakai sebagai bukti apa pun.

## Batas

- Dua runner per head (ubuntu + windows-latest), satu dispatch per
  lingkungan; bukan confidence interval, bukan SLO, bukan baseline regresi.
- Latency didominasi pembangunan `IndexedGraph` (lihat Temuan); angka
  tidak boleh dibaca sebagai kemampuan cancellation murni BFS.
- Kasus 3-hop adalah bentuk produk; jalur lain (hop lebih banyak) belum
  memiliki case terukur.
- OQL penuh melalui jaringan **tidak** diukur di mana pun — CI sengaja
  tidak memanggil OpenAlex live; `openalex_execute_oql_precancelled`
  (lihat `resource-graph-matrix.md`) hanya membuktikan boundary
  cancellation.
- Timing tidak deterministik; tidak diklaim sebagai bukti performance gate
  §26 penuh.

## Reproduksi

```
cargo test -p bibsna-core --locked --test ego_cancellation_matrix -- \
  --ignored scale_ego_cancellation_latency --nocapture
```

## Artefak dan audit

- Artifact `benchmark-ego-cancellation-latency-log` ID `18033567207`
  (dispatch `52255317648`, head `bb360b4`, `expired=false`, 1.531 byte) —
  langkah upload ditambahkan di `bb360b4`; dispatch `52253262295`
  (`3fa4199`) berjalan sebelum langkah itu ada sehingga tidak membawa
  artifact ego. Dispatch `52253266332` (windows) mengunggah glob
  `benchmark-*-windows.log` termasuk ego: artifact
  `benchmark-cancellation-windows-latency-logs` ID `18031084377`
  (`expired=false`). ZIP tidak dapat diunduh dari sandbox (EOF), sehingga
  gate + annotation adalah bukti.
