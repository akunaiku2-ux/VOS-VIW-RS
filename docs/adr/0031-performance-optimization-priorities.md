# ADR-0031 — Prioritas optimasi performa (master §26.5)

- Status: Accepted
- Date: 2026-12-27

## Context

Master §26.5 menetapkan urutan prioritas optimasi yang harus diikuti AGENT-CORE,
dan melarang unsafe untuk keuntungan minor tanpa audit. Master §26 juga menuntut
benchmark correctness-first: optimasi yang merusak correctness tidak boleh, dan
setiap klaim performa harus lahir dari run aktual (CORE-HC-11).

Prioritas yang ditetapkan master:

1. Algorithmic complexity (reduce asymptotic complexity first)
2. Memory locality
3. Data representation
4. Avoid repeated allocations
5. Parallelization
6. Cache-friendly traversal
7. Serialization overhead
8. FFI transfer overhead

## Decision

Semua optimasi performa pada kode CORE harus mengikuti urutan berikut, dicocokkan
dengan bukti di repository per 2026-12-27:

| # | Prioritas | Bukti implementasi/audit aktual | Status |
|---|---|---|---|
| 1 | Algorithmic complexity | Barnes–Hut quadtree untuk ForceAtlas2 (O(V log V) tipikal, dengan fallback pairwise exact untuk cell coincident dan depth cap 12); CSR/`IndexedGraph` untuk traversal Louvain/centrality; blocking/indexing dedup; LOD viewport query; checked iterative expansion | Implemented |
| 2 | Memory locality | CSR adjacency (`IndexedGraph`) sebagai representasi traversal utama; flat `viewport_query` buffer (SoA: `node_indices`, `positions` f32); fixture 50k/200k grid | Implemented; profiling menyeluruh belum |
| 3 | Data representation | `Graph`/`GraphBuilder`, `IndexedGraph`, `AttrValue`, flat viewport buffer, compact `ImportReport`/`DedupAuditEntry` | Implemented |
| 4 | Avoid repeated allocations | Layout dan viewport paths direkayasa bebas alokasi per-iterasi pada hot path yang diaudit; `CountingAllocator` test-only membuktikan alokasi per-operasi untuk import/dedup (`resource_operation_matrix`) dan graf/viewport/render/analysis/export/network-build (`resource_graph_matrix`, dispatch `53039003634` 66/22 incl. document export/KDE/projection; sebelumnya `52250960578` 45/15, `52180584439` 39/13, `52173639358` 33/11, `52128595542` 24/8); belum ada audit alokasi per-lope untuk seluruh workload; `ego_network` 3-hop pada ring 50k membuktikan `IndexedGraph` dibangun ulang per panggilan (250.054 allocation events / ~20,3 MB untuk 7 node terpilih; dispatch `52250960578`) — kandidat optimasi berbagi/caching index (prioritas #1/#2/#4), bukan klaim optimalitas; **hardening cancellable build kini diimplementasikan** pada head `912fe55` (`IndexedGraph::build_cancellable` dengan checkpoint validate/index_map/edge-fill; facade `ego_network` — commit `c70b4e3`, fmt/clippy diperbaiki di `71f20db`/`912fe55`), diverifikasi ulang pada dispatch `52751765838` (ubuntu, gate 18/6) dan `52752518689` (windows, 18/6 verbatim); **jalur `shortest_path` kini dihardening dengan pola identik** pada head `a654333` dan memiliki matrix opt-in sendiri yang diperluas ke jalur BFS + Dijkstra weighted pada head `6260225` (dispatch `53033488768` ubuntu / `53033491652` windows, 36/12; unweighted awal 18/6); **`bibliographic_coupling` memperoleh checkpoint cancellation pada head `0b671fa`** (1.024 eligible papers pada ref-list build, 1.024 dokumen + 8.192 langkah pada inverted-index postings, 8.192 pair expansions pada `pair_shared`), diverifikasi matrix opt-in sendiri (dispatch `53035798039` ubuntu / `53035801139` windows, 18/6): exact Brandes mencatat 400.481.673 allocation events / 48,9 GB bytes pada 20k ring — deterministik persis dan menjadi baseline jujur, bukan klaim optimal | Implemented + observable |
| 5 | Parallelization | Instance-local Rayon pool 1–64 worker (Android 1–4, ADR-0025); betweenness exact memakai pool; output deterministik dipertahankan | Implemented |
| 6 | Cache-friendly traversal | Indexed CSR traversal; spatial filter viewport; Barnes–Hut recursive traversal dengan aggregate cell | Implemented |
| 7 | Serialization overhead | Fingerprint/serialisasi berada di luar region timing semua matrix; `papers_json` dst. diukur tidak termasuk; import matrix mengukur facade call termasuk produksi `ImportReport` | Implemented/observasi |
| 8 | FFI transfer overhead | Large-payload `scale_ffi_transfer_matrix` (dispatch `52141760797`, head `0eccccd`): viewport query / VOSviewer export / edge-list import pada grid 50k/200k, boundary vs typed internal, byte-equal output; delta mean 0.848/0.573/1.069 s; marshalling UniFFI asli ke/dari Kotlin-Android tetap tidak terukur dari Rust | **Measured (in-process JSON)** |

Aturan yang mengikat:

- Optimasi prioritas lebih rendah tidak dilakukan bila prioritas lebih tinggi
  belum diperiksa untuk operasi yang sama (mis. tidak menambah paralelisasi
  pada algoritma yang masih O(V²) yang bisa dibuat O(V log V)).
- Optimasi yang mengubah algoritma (bukan sekadar konstanta) wajib diikuti
  benchmark observasional dari matrix yang relevan; tidak ada klaim "lebih
  cepat" tanpa run aktual.
- Correctness/determinism gates pada matrix opt-in harus tetap hijau; optimasi
  tidak boleh dikorbankan untuk kecepatan.
- **Tidak ada unsafe production** yang ditambahkan pada implementasi prioritas
  ini. Satu-satunya unsafe adalah test-only `CountingAllocator`
  (`resource_operation_matrix.rs`, `resource_graph_matrix.rs`), yang diaudit di
  `docs/benchmarks/resource-usage.md` dan
  `docs/benchmarks/resource-graph-matrix.md`. Setiap unsafe baru (sekalipun
  untuk keuntungan minor) wajib melalui audit eksplisit dan ADR.
- Unsafe untuk menghindari bounds-check pada hot path hanya boleh dipertimbangkan
  dengan benchmark sebelum/sesudah dan audit; saat ini tidak ada yang diterima.

## Alternatives considered
- Mengoptimalkan secara lokal tanpa urutan global (ditolak: master §26.5
  mengikat; tanpa urutan, hasil mudah tidak konsisten antar subsistem).
- Profiling-guided optimization otomatis (PGO) di CI (ditolak v1: menambah
  kerumitan pipeline dan baseline tidak cukup stabil; tidak menutup FFI gap).
- Mengizinkan unsafe "kecil" untuk menghindari clone di jalur viewport
  (ditolak saat ini: belum ada bukti benchmark bahwa itu material; aturan
  audit tetap).

## Consequences

- Engineers memilih titik masuk optimasi berdasarkan tabel di atas dan
  mendokumentasikan prioritas yang disentuh di PR.
- Klaim performa rilis harus menyebut matrix/run yang mendukungnya.
- FFI transfer overhead (#8) kini **measured** secara in-process pada
  `docs/benchmarks/ffi-transfer-matrix.md` (dispatch `52141760797`); yang
  belum ada adalah pengukuran marshalling UniFFI asli ke/dari Kotlin-Android
  dan konsumsi UI di perangkat. Harness khusus Kotlin/Swift diperlukan bila
  boundary FFI menjadi bagian dari release gate end-to-end.

## Risks / Validation

- Urutan prioritas bisa diperdebatkan untuk konteks Android (memori ketat);
  ADR-0025 tetap berlaku dan Android performance belum diverifikasi
  (lihat `docs/benchmarks/section26-coverage.md`).
- Ablation/atribusi bottleneck per level belum dilakukan untuk seluruh
  operasi; tabel status adalah titik awal yang jujur, bukan bukti optimalitas.
