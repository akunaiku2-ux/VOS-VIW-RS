# Netgen network-build cancellation latency matrix — master §26 increment

Status: **verified for actual CI dispatches on each of two runners**
(ubuntu-latest dan windows-latest) — dispatch `53035798039` (head
`0b671fa`, ubuntu-latest, job `164223559215`) dan `53035801139` (head
`0b671fa`, windows-latest, job `164223029175`; job `Build, test,
package` masih berjalan saat penulisan — matrix opt-in sendiri
**SUCCESS**). Angka per kasus **tidak diklaim verbatim**: annotation
check-run dibatasi cap notice (annotation windows menampilkan
shortest-path 36/12 tetapi bukan garis netgen); artifact tidak
retrievable dari sandbox (EOF). Keberadaan dan kelulusan seluruh
ringkasan dijamin gate kelengkapan (18 sampel/6 kasus) pada job hijau —
ubuntu menegakkan gate lewat step `Check netgen cancellation latency
completeness`; windows menegakkan gate yang sama (`check
benchmark-netgen-cancellation-windows.log ... 18 6`). PR evidence rule
berlaku: tidak ada angka yang direkayasa.

## Hardening menyertai matrix ini

`bibliographic_coupling` (`bibsna-netgen`) membangun inverted index
reference → eligible papers lalu memperluas posting secara pasangan;
perulangan tersebut sebelumnya **tidak memiliki checkpointt cancellation
internal**. Head `0b671fa` menambahkan:

- checkpointt per dokumen (setiap 1.024 eligible papers) pada pembangunan
  `ref_lists`;
- checkpointt per dokumen (setiap 1.024) dan per 8.192 langkah pada
  pembangunan inverted index `postings`;
- checkpointt per posting list sebelum ekspansi dan per 8.192 pasangan
  (`pair_shared`) di dalam ekspansi kuadratik `for x / for y`.

`build_pairwise` (mesin `cooccurrence_network`, `term_cooccurrence_network`,
`coauthorship_network`, `cocitation_network`) sudah men-checkpointt setiap
1.024 dokumen dan setiap 1.024 pair steps dan tidak diubah. Error variant
tidak berubah: `NetgenError::Cancelled`. Tidak ada public API, envelope,
`CONTRACT_VERSION`, atau UI change.

## Cakupan dan definisi metrik

Test `scale_netgen_cancellation_latency` di `bibsna-netgen` (file
`tests/netgen_cancellation_matrix.rs`) mengukur cooperative cancellation
untuk dua entry point network-build yang membawa klaim skala master §26
(fixture identik dengan `resource_graph_matrix`):

- `netgen_keyword_cooccurrence_20k` — 20.000 papers, lima author keywords
  masing-masing dari vocabulary 1.000 term (`term-{(i*137 + j*269) % 1000}`),
  via `cooccurrence_network` (`KeywordField::Author`);
- `netgen_bibliographic_coupling_5k` — 5.000 papers, enam cited references
  masing-masing dari pool 1.500 string referensi sintetis (dipakai ulang
  dari resource matrix), via `bibliographic_coupling`.

Kedua kasus: delay `1 ms`, `5 ms`, `20 ms`; satu warm-up; tiga sampel
terukur per delay/kasus (18 sampel/6 kasus). Thread canceller tidur
sesuai delay, mengambil timestamp tepat sebelum `token.cancel()`;
`cancel_latency_secs` mengukur timestamp tersebut sampai job kembali
dengan error terstruktur. Correctness: hasil adalah
`Err(NetgenError::Cancelled)` dan token berada dalam state cancelled.
Timing bersifat informasional; scheduling cancellation tidak diklaim
deterministik.

## Batas

- Dua runner per head, satu dispatch per lingkungan; bukan confidence
  interval, bukan SLO, bukan baseline regresi.
- Corpus sintetis deterministik; bukan distribusi referensi/keyword
  corpus nyata; tidak boleh digeneralisasi ke karakteristik data produksi.
- Per-case latency **tidak** retrievable dari sandbox (cap annotation;
  artifact/logs EOF); klaim yang disokong data adalah gate kelulusan +
  correctness terjaga. Responsiveness dijamin desain.
- Jalur `citation_network`/`cocitation_network`/`coauthorship_network`
  belum memiliki case terukur (semuanya melalui `build_pairwise` yang
  sudah men-checkpoint secara internal, tetapi belum terukur di sini).
- `normalize_edge_weights` dan `apply_graph_filters` (linear, tanpa token)
  tidak diberi checkpointt; tidak diklaim cancellable secara internal.
- OQL penuh melalui jaringan **tidak** diukur di mana pun — CI sengaja
  tidak memanggil OpenAlex live.
- Timing tidak deterministik; tidak diklaim sebagai bukti performance
  gate §26 penuh.

## Actual evidence

- Dispatch `53035798039` (head `0b671fa`, ubuntu-latest, job
  `164223559215` — `Cancellation latency benchmark (opt-in)`)
  **SUCCESS**; gate kelengkapan netgen **18 sampel/6 kasus** lulus
  (step `Check netgen cancellation latency completeness`);
  `fmt/clippy/test/deny/audit` pada dispatch yang sama juga **SUCCESS**.
- Dispatch `53035801139` (head `0b671fa`, windows-latest, job
  `164223029175` — `Cancellation latency cross-runner benchmark
  (windows-latest, opt-in)`) **SUCCESS**; seluruh gate termasuk netgen
  18/6 dan shortest-path 36/12 (annotation verbatim
  `windows-latest benchmark-shortest-path-cancellation-windows.log
  completeness passed: 36 samples, 12 cases`); garis completeness netgen
  tidak terlihat di annotation (cap), tetapi job hijau hanya mungkin bila
  `check ... 18 6` lulus.

## Reproduksi

```
cargo test -p bibsna-netgen --locked --test netgen_cancellation_matrix -- \
  --ignored scale_netgen_cancellation_latency --nocapture
```

## Artefak dan audit

- Artifact `benchmark-netgen-cancellation-latency-log` diunggah pada
  dispatch ubuntu (langkah upload disertakan sejak awal). Dispatch
  windows mengunggah glob `benchmark-*-windows.log` termasuk netgen:
  artifact `benchmark-cancellation-windows-latency-logs`. ID artifact
  tidak terverifikasi dari sandbox (endpoint artifacts EOF); ZIP tidak
  dapat diunduh — gate + annotation adalah bukti.
