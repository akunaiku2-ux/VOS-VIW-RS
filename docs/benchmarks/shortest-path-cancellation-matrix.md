# Shortest-path cancellation latency matrix — master §26 increment

Status: **verified for actual CI dispatches on each of two runners**
(ubuntu-latest dan windows-latest) — dispatch `53029355868` (head
`a654333`, ubuntu-latest, check-run `164201703176`) dan `53029359120`
(head `a654333`, windows-latest, check-run `164201807966`), keduanya
**SUCCESS**. Angka per kasus **tidak diklaim verbatim**: annotation
check-run ubuntu dibatasi cap notice dan summary shortest-path tidak
bertahan; artifact tidak retrievable dari sandbox (EOF). Keberadaan dan
kelulusan seluruh ringkasan dijamin gate kelengkapan (18 sampel/6 kasus)
pada job hijau — ubuntu menegakkan gate lewat step `Check shortest path
cancellation latency completeness`; windows menampilkan
`windows-latest benchmark-shortest-path-cancellation-windows.log
completeness passed: 18 samples, 6 cases` verbatim pada annotation
check-run. PR evidence rule berlaku: tidak ada angka yang direkayasa.

## Hardening menyertai matrix ini (ADR-0031)

`BibSnaEngine::shortest_path` memakai pola yang sama dengan ego sebelum
hardening `912fe55` (`IndexedGraph` penuh dibangun sebelum token
diperiksa). Head `a654333` mengubah satu pemanggilan menjadi
`IndexedGraph::build_cancellable` (checkpoint validate/id-index setiap
4.096 item dan loop adjacency setiap 8.192 edge — infrastruktur yang
lahir dari hardening ego di `912fe55`). Error variant tidak berubah:
`CoreError::Algo(AlgoError::Cancelled)`; pemanggil FFI
(`shortest_path_json_cancellable`) tetap menghasilkan
`FfiError::Cancelled` untuk token pre-cancelled (diverifikasi engine
test dan FFI test pada push a654333,
`fmt/clippy/test/deny/audit` **SUCCESS**, check-run `164200259775`).

## Cakupan dan definisi metrik

Test `scale_shortest_path_cancellation_latency` di `bibsna-core` (file
`tests/shortest_path_cancellation_matrix.rs`) mengukur cooperative
cancellation untuk facade `BibSnaEngine::shortest_path` pada jalur
unweighted (BFS; `weighted=false`):

- `shortest_path_unweighted_ring_50k` — ring undirected 50.000 node/
  50.000 edge, seed `"0"` → target `"25000"`.
- `shortest_path_unweighted_viewport_50k_200k` — grid directed 50.000
  node/200.000 edge (250×200; pita edge `(source + 1 + band * 1009) %
  50000`, band 0..3), seed `"12500"` → target `"49999"` (fixture identik
  dengan `resource_graph_matrix` dan ego matrix).

Kedua kasus: delay `1 ms`, `5 ms`, `20 ms`; satu warm-up; tiga sampel
terukur per delay/kasus (18 sampel/6 kasus). Thread canceller tidur
sesuai delay, mengambil timestamp tepat sebelum `token.cancel()`;
`cancel_latency_secs` mengukur timestamp tersebut sampai job kembali
dengan error terstruktur. Correctness: hasil adalah
`Err(CoreError::Algo(AlgoError::Cancelled))` dan token berada dalam state
cancelled. Timing bersifat informasional; scheduling cancellation tidak
diklaim deterministik.

## Batas

- Dua runner per head, satu dispatch per lingkungan; bukan confidence
  interval, bukan SLO, bukan baseline regresi.
- Latency pada head ini mencakup pembangunan `IndexedGraph` yang
  dihardening (checkpoint di dalam build); angka tidak boleh dibaca
  sebagai kemampuan cancellation murni BFS.
- Perbaikan latency per kasus **tidak** retrievable dari sandbox (cap
  annotation; artifact EOF); klaim yang disokong data adalah gate
  kelulusan + correctness terjaga. Responsiveness dijamin desain.
- Jalur `weighted=true` (Dijkstra cancellable) belum memiliki case
  terukur; hop/jalur lain belum diukur.
- OQL penuh melalui jaringan **tidak** diukur di mana pun — CI sengaja
  tidak memanggil OpenAlex live.
- Timing tidak deterministik; tidak diklaim sebagai bukti performance
  gate §26 penuh.

## Actual evidence

- Dispatch `53029355868` (head `a654333`, ubuntu-latest, job
  `164201703176` — `Cancellation latency benchmark (opt-in)`)
  **SUCCESS**;
  gate kelengkapan shortest-path **18 sampel/6 kasus** lulus (step
  `Check shortest path cancellation latency completeness`; job hijau).
- Dispatch `53029359120` (head `a654333`, windows-latest, job
  `164201807966` — `Cancellation latency cross-runner benchmark
  (windows-latest, opt-in)`) **SUCCESS**; sepuluh matrix cancellation
  termasuk shortest-path lulus gate (9/3, 36/12, 63/21, 18/6, 18/6, 18/6,
  18/6, 27/9, 18/6, **18/6**); annotation windows menampilkan verbatim
  `windows-latest benchmark-shortest-path-cancellation-windows.log
  completeness passed: 18 samples, 6 cases`.
- Push head `a654333`: `fmt/clippy/test/deny/audit` **SUCCESS**
  (check-run `164200259775`); `Territory and purity guards` **SUCCESS**
  (`164200259300`).

## Reproduksi

```
cargo test -p bibsna-core --locked --test shortest_path_cancellation_matrix -- \
  --ignored scale_shortest_path_cancellation_latency --nocapture
```

## Artefak dan audit

- Artifact `benchmark-shortest-path-cancellation-latency-log` diunggah
  pada dispatch `53029355868` (langkah upload disertakan sejak awal;
  ID artifact tidak terverifikasi dari sandbox — endpoint artifacts tidak
  dapat diakses saat penulisan; dipakai sebagai artefak historis saja).
  Dispatch `53029359120` (windows) mengunggah glob
  `benchmark-*-windows.log` termasuk shortest-path: artifact
  `benchmark-cancellation-windows-latency-logs` (ID tidak terverifikasi).
  ZIP tidak dapat diunduh dari sandbox (EOF), sehingga gate + annotation
  adalah bukti.
