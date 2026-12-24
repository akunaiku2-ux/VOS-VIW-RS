# ADR-0020 — Neutral JSON file exports

- Status: Accepted
- Date: 2026-12-24

## Context

Bagian C dari addendum V1.1 pada PR #6 meminta format ekspor netral
`papers.json` dan `network_snapshot.json` yang stabil dan terdokumentasi agar
AGENT-RESEARCH dapat menggunakannya untuk Data Doctor, Evidence Drill-Down,
Diff ARI/NMI, Sweep, dan Excel 9-Sheet. Addendum juga menyebut kemungkinan
field kecil seperti `issn` dan `raw_references`.

Model core sudah memiliki `PaperRecord.issn` dan `PaperRecord.references`,
serta `LayoutSnapshot` untuk posisi dan cluster. Namun tidak ada dokumen file
netral yang eksplisit untuk snapshot, dan `ResearchPaper` pada head PR #6
memakai `year`/`abstract` sedangkan `PaperRecord` memakai
`publication_year`/`abstract_text`. Perbedaan ini tidak boleh disembunyikan
dengan pemetaan diam-diam. Envelope paper-list legacy juga dibekukan pada
`core-api-spec.md` §9.1 dan tidak boleh berubah hanya untuk menambahkan alias.

## Decision

- Tambahkan modul aditif `bibsna-core::export` serta facade core dan method
  UniFFI baru. Tidak ada perombakan model domain atau dependensi penelitian.
- `papers.json` adalah array `PaperRecord` JSON dengan urutan record sumber.
  Semua field lama dipertahankan, termasuk `issn`; `raw_references` ditambahkan
  sebagai alias identik dari `references`. Alias ini sengaja hanya pada file
  netral baru, bukan pada serialisasi `PaperRecord` legacy.
- `import_papers_summary_json` dan varian cancellable tetap mengembalikan
  envelope `{paper_count, papers, report}` dengan serialisasi paper lama. Tidak
  ada perubahan signature atau envelope legacy.
- `network_snapshot.json` memuat `graph`, `layout`,
  `node_id_to_cluster_id`, `parameters`, dan `seed` di level dokumen. `layout`
  memakai bentuk `LayoutSnapshot`; posisi dan assignment cluster wajib
  sejajar dengan urutan `graph.nodes`.
- `NetworkSnapshot::from_parts` menolak panjang positions/clusters yang tidak
  sama dengan jumlah node. `validate` menegakkan ID node non-empty (termasuk
  whitespace-only), urutan ID, ID unik/known, posisi finite, graph dan edge yang
  valid, resolution finite positif, layout yang dikenal, serta konsistensi seed
  dan map cluster. Pemeriksaan ID hanya menginspeksi nilai dan tidak mengubah
  API atau aturan validasi `Graph` legacy. `from_json` memvalidasi kembali
  dokumen setelah deserialisasi.
- `parameters.network` bersifat nullable. Bila ada, memakai
  `NetworkBuildConfig` apa adanya; `network.seed` adalah seed konstruksi graph
  dan boleh berbeda dari seed analisis. Tidak ada parameter yang difabrikasi
  untuk graph eksternal.
- Kontrak bersama dinaikkan secara minor dari **1.1.0 menjadi 1.2.0** karena
  ada API publik dan skema file baru. Ini bukan breaking change. Tag
  `core-ready-v1.0.0` tidak diubah dan tag 1.2.0 belum diklaim.

## Research adapter boundary

`papers.json` tidak langsung identik dengan `ResearchPaper`: core memakai
`publication_year` dan `abstract_text`, sedangkan research memakai `year` dan
`abstract`. Adapter harus memetakan field tersebut. `ResearchPaper.title` wajib
non-null, sehingga record core dengan title `null` harus ditolak atau ditangani
eksplisit; core tidak menggantinya dengan string kosong.

`references`/`raw_references` core adalah string mentah dari sumber, bukan ID
paper lokal. Adapter research harus melakukan resolusi sebelum mengisi
`ResearchPaper.references`; jika tidak dapat menyelesaikan referensi, kehilangan
atau status unresolved harus dilaporkan. Tidak ada perubahan pada `research/**`
dan tidak ada klaim bahwa konsumsi research sudah diverifikasi.

## Consequences

Konsumen legacy tetap menerima JSON yang sama. Konsumen netral baru mendapat
file yang dapat ditulis langsung dan memiliki mapping cluster serta metadata
seed yang eksplisit. Duplikasi `references` dan `raw_references` pada file
`papers.json` adalah pilihan kompatibilitas yang disengaja; consumers core harus
memakai `references`, sedangkan consumers yang membutuhkan provenance mentah
dapat memakai alias tersebut.

Snapshot memuat parameter yang tersedia pada `AnalyzeOptions` dan konfigurasi
jaringan opsional. Ia tidak mengklaim merekonstruksi jaringan dari jenis network
yang tidak disimpan, atau menjamin reproduksi lintas versi algoritma tanpa pin
commit/contract. Konsumsi untuk X-01/X-02/X-06/X-07/X-10 tetap memerlukan
verifikasi pada sisi research.

## Validation

Unit test core mencakup alias paper, urutan record, round trip snapshot dengan
dan tanpa `NetworkBuildConfig`, panjang array, ID node kosong/whitespace-only,
posisi non-finite, urutan layout, map cluster, seed, resolution, dan layout tidak
dikenal. Test FFI mencakup preservasi envelope legacy, export paper netral,
snapshot file-ready, dan error `InvalidInput` untuk panjang array, ID kosong,
serta metadata invalid. Run pull-request pada
head formatting `98aeaa5` telah `SUCCESS`: `ci-rust` `51642345721`,
`ci-ffi-check` `51642345839`, `ci-windows` `51642345691`, dan
`ci-android-arm64` `51642345712`. Bukti dan head final dicatat juga pada komentar
PR/issue #9. Konsumsi adapter oleh AGENT-RESEARCH tetap belum diklaim.
