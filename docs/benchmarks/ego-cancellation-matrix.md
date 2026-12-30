# Ego-network cancellation latency matrix — master §26 increment

Status: **verified for actual CI dispatches on each of two runners**
(ubuntu-latest dan windows-latest) — ubuntu: `52253262295` (head
`3fa4199`) dan `52255317648` (head `bb360b4`, artifact ego tersedia);
windows: `52253266332` (head `3fa4199`); setelah hardening ADR-0031:
ubuntu `52751765838` (head `912fe55`, check-run `163270258418`) dan
windows `52752518689` (head `912fe55`, check-run `163272774118`).
Angka per kasus **tidak diklaim verbatim**:
annotation check-run menampilkan ~10 notice per step dan notice ego tidak
bertahan pada check-run dispatch ubuntu; artifact tidak retrievable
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

## Hardening ADR-0031 (head `912fe55`)

Sebelum hardening, cancel yang mendarat selama pembangunan `IndexedGraph`
dihormati baru pada checkpoint BFS pertama setelah build penuh — latency
didominasi waktu build (lihat Temuan di bawah). Head `912fe55` menutup lubang
itu tanpa mengubah public API:

- `IndexedGraph::build_cancellable` (baru di `bibsna-algo`) adalah varian
  `build()` yang memeriksa token setiap 4.096 item pada fase validate
  (`Graph::validate_cancellable`) dan fase id-index (`Graph::index_map_cancellable`
  — keduanya varian cancellable yang ditambahkan di `bibsna-model`) dan
  setiap 8.192 edge pada loop pengisian adjacency.
- `BibSnaEngine::ego_network` kini membangun `IndexedGraph` melalui
  `build_cancellable`; pembatalan kini dihormati di dalam build (dalam
  ~4–8k item pertama), bukan setelah build penuh.
- Variant error tidak berubah: `ModelError::Cancelled` →
  `AlgoError::Cancelled` → `CoreError::Algo(AlgoError::Cancelled)`; suite
  unit/FFI yang menggerbang `FfiError::Cancelled` untuk token pre-cancelled
  tetap hijau pada `912fe55`.
- `IndexedGraph::build()` polos tidak berubah; `shortest_path` memakai
  pola identik yang **belum** dihardening (belum ada matrix cancellation
  khusus; kandidat lanjutan).
- Dispatch aktual pada `912fe55`: ubuntu `52751765838`
  (check-run `163270258418` — **SUCCESS**, gate ego 18/6 lulus) dan windows
  `52752518689` (check-run `163272774118` — **SUCCESS**, sembilan matrix
  termasuk ego 18/6, annotation verbatim). Push head yang sama:
  `fmt/clippy/test/deny/audit`, `Territory and purity guards`,
  `Windows x86_64-msvc core check`, `Android arm64-v8a + 16KB alignment`,
  dan `Build, test, package (windows-latest)` **SUCCESS**
  (check-run `163244887231`/`163244949348`/`163244887944`/`163244887551`/
  `163245716297`).
- **Honest reading**: perbaikan latency per kasus tetap **tidak**
  retrievable dari sandbox (cap annotation + artifact EOF), sehingga
  klaim yang disokong data adalah *gate kelulusan + correctness
  terjaga*, bukan angka speedup. Responsiveness dijamin desain
  (checkpoint di seluruh fase build).
- Catatan proses pada head ini: dispatch pendahulu `52740895234`
  (head `c70b4e3`) **gagal** `cargo fmt --check`; `52741936687`
  (head `577d4af`) **gagal** `cargo fmt --check` (setelah koreksi chain
  `chain_width`/`fn_call_width`); `52742684329` (head `71f20db`) **gagal**
  `cargo clippy -D warnings` (`manual_is_multiple_of`). Semuanya tidak
  dipakai sebagai bukti; diperbaiki bertahap sampai `912fe55` hijau.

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
mendominasi). Temuan ini mendorong hardening di atas (diimplementasikan
di `912fe55`) — **bukan** klaim bahwa ego "tidak bisa dicancel"; hasil
terukur selalu `cancelled=true` dengan correctness=passed.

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
  dispatch `52751765838` (head `912fe55`) juga menjalankan langkah upload
  yang sama; ID artifact dispatch itu tidak terverifikasi dari sandbox
  (endpoint artifacts tidak dapat diakses saat penulisan). Dipakai sebagai
  artefak historis saja.
  langkah upload ditambahkan di `bb360b4`; dispatch `52253262295`
  (`3fa4199`) berjalan sebelum langkah itu ada sehingga tidak membawa
  artifact ego. Dispatch `52253266332` (windows) mengunggah glob
  `benchmark-*-windows.log` termasuk ego: artifact
  `benchmark-cancellation-windows-latency-logs` ID `18031084377`
  (`expired=false`). ZIP tidak dapat diunduh dari sandbox (EOF), sehingga
  gate + annotation adalah bukti.
