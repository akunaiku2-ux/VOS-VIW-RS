# Benchmark dataset variation map (master §26.2)

Status per 2026-12-27. Fixture dan parameter di bawah diverifikasi pada code
head `ba81f14` (dispatch `52180584439`; sebelumnya `b9f47e2`/`52173639358`,
`c6af6c8`/`52170829691`, `0eccccd`/`52141760797`,
`e1bafa4`/`52128595542`).
Dokumen ini memetakan setiap dimensi variasi dataset yang dipersyaratkan
master §26.2 ke fixture sintetis yang benar-benar ada di repository, beserta
parameter dan matrix yang menjalankannya. Ini bukan klaim cakupan fixture
nyata; fixture bibliographic/graph nyata diblokir oleh review
`docs/core-audit/license-and-attribution.md`.

Semua fixture berikut dibangun deterministik di dalam test opt-in
(`--ignored`) dengan seed tetap; tidak ada randomness yang tidak di-seed.

## Matriks variasi

| Dimensi §26.2 | Fixture (file) | Parameter kunci | Matrix / bukti |
|---|---|---|---|
| Node count | `ring` 1k/10k/50k Louvain ring; FA2 `ring_10k`; FA2 `components_50k`; resource `louvain_ring_50k`; viewport grid 50k; render grid 256 | nodes=1k/2k/3k/4k/10k/50k | `scale_matrix.rs`, `viewport_query_matrix.rs`, `resource_graph_matrix.rs` |
| Edge count | `ring` N nodes/N edges; `random_sparse` 2k/4k; `hub` 3k/9k; `directed_weighted` 2.5k/5k; `attributes_long_labels` 4k/8k; FA2 `random_sparse_20k` 20k/40k; viewport 50k/200k; FFI transfer grid 50k/200k | edges=N … 200k | sama seperti di atas; `ffi_transfer_matrix.rs` |
| Density | `random_sparse` (E=2N), `hub` (E=3N), `directed_weighted` (E=2N, weighted), FA2 `random_sparse_20k` (E=2N) | E/N ratio 1–3 | `scale_matrix.rs`, `forceatlas2-barnes-hut-matrix.md` |
| Degree distribution | `hub` (hub-dominated: setiap keempat edge menuju node 0, sisanya deterministik tersebar), `directed_weighted` (37·i+11 penyebaran), ring (uniform 2) | seeded | `scale_matrix.rs` (`hub`, `directed_weighted`) |
| Connected components | `components` Louvain (4 komponen: 4× ring + penyebaran acak; 2k nodes/2k edges), FA2 `components_50k` (4 komponen ring 12.5k; 50k nodes/50k edges), resource `forceatlas2_components_50k` | 4 komponen | `scale_matrix.rs`, `forceatlas2-barnes-hut-matrix.md`, `resource_graph_matrix.rs` |
| Directedness | `directed_weighted` (directed, weighted); viewport fixture (`GraphBuilder::new(true)`); import/dedup tidak berarah (bukan graf) | directed=true | `scale_matrix.rs`, `viewport_*_matrix.rs` |
| Weight distribution | `directed_weighted` (weight = 1 + (i mod 17)×0.25, monoton linear modulo 17); FA2 fixtures weight 1.0 (unweighted); viewport edges 1.0 | uniform/linear-mod-17 | `scale_matrix.rs` (`directed_weighted`), `layouts` tests |
| Attribute count / attribute types | `attributes_long_labels`: 3 attrs/node dengan siklus tipe `Number((i+a) mod …)`, `Text("value-a")`, `Bool((i+a) % 2 == 0)`; viewport grid: `kind` = `even`/`odd` Text; export `.map` 50k: `x`/`y`/`cluster`/`weight` Number (dispatch `52170829691`) | 3 attrs/node; 1 attr viewport; 4 Number attrs export | `scale_matrix.rs` (`attributes_long_labels`), `viewport_query_matrix.rs`, `export_cancellation_matrix.rs` |
| Label length | `attributes_long_labels`: label 96 karakter (`n{i}-` + padding `x`); seluruh fixture lain: label 16 karakter | 16 vs 96 karakter | `scale_matrix.rs` |
| Skema berat/edge weighting import | import fixtures memakai 7 format: DOI unik, duplikat exact-DOI (10k pasangan), exact title+year, fuzzy title (1-edit-distance) | lihat `resource_operation_matrix.rs`, `dedup_matrix.rs` | `import-matrix.md`, `dedup-matrix.md`, `import-dedup-matrix.md` |
| Resolution / hyperparameter | Louvain resolution 0.8 (`directed_weighted`), 1.0 (ring/random/hub/components), 1.2 (`attributes_long_labels`); FA2 `theta=1.2`, `max_iterations=10`; VOS/FR resource probes `max_iterations=10`, seed masing-masing dicatat | tercatat per kasus | `scale_matrix.rs`, `forceatlas2-barnes-hut-matrix.md`, `resource_graph_matrix.rs` |
| Korpus papers sintetis netgen (cooccurrence & coupling) | `build_keyword_papers` (20.000 papers; lima author keywords dari vocabulary 1.000 term; dedup per paper); `build_coupling_papers` (5.000 papers; enam references dari pool 1.500 string; `reference_key` fallback `ref:{title_key(raw)}`) | 5–20k papers; vocab 1.000; pool 1.500 | `resource_graph_matrix.rs`, dispatch `52180584439` |
| Skala besar satu-graf | ring 50k Louvain + gate regresi relatif 2.0× vs `50k-louvain-baseline.json`; FFI transfer grid berarah 50k/200k (payload multi-MB; dispatch `52141760797`); export `.map` cancellation ring 50k (jalur positions/atribut; dispatch `52170829691`) | 50k/50k … 50k/200k | `50k-louvain.md`, `docs/benchmarks/50k-louvain-baseline.json`, `ffi-transfer-matrix.md`, `export-cancellation-matrix.md` |

## Dimensi yang belum tercakup fixture nyata

- **Derajat berat berdistribusi real-world (power-law) dari korpus nyata:**
  tidak ada. Fixture sintetis mencakup hub-dominated dan directed_weighted
  saja; distribusi nyata (mis. sitasi) menunggu fixture yang lolos review
  lisensi.
- **Label panjang corpus nyata / multibahasa:** tidak ada; `attributes_long_labels`
  memakai padding sintetis.
- **Graf berbobot non-negatif dengan distribusi berat sitasi nyata:** tidak
  ada; `directed_weighted` memakai weight deterministik periodik.
- **Seed-derivation lintas platform:** seed tetap (`42`–`103`) dipakai di
  semua matrix, tetapi tidak ada jaminan bitwise lintas-arsitektur yang
  diklaim; hanya determinism pada platform CI (Ubuntu x86_64) yang
  diverifikasi.

## Aturan pemakaian

1. Sebuah dimensi diberi tanda "tercatat" hanya jika ada matrix yang benar-benar
   menjalankan nilai tersebut di CI dispatch aktual (lihat `docs/benchmarks/`).
2. Menambah dimensi baru berarti menambah fixture berparameter tetap + entry
   di tabel ini + matrix yang menjalankannya; klaim tanpa run tidak boleh.
3. Fixture nyata baru hanya boleh masuk setelah lolos review
   `docs/core-audit/license-and-attribution.md` dan atribusi tercatat.
