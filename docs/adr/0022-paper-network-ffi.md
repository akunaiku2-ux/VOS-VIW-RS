# ADR-0022 — Paper-network FFI JSON boundary

- Status: Accepted
- Date: 2026-12-24
- Terkait: handoff #17

## Context

`BibSnaEngine` sudah menyediakan `build_network`, `term_network`, dan
`relevant_terms`, tetapi `bibsna-ffi` belum mengeksposnya. Android karena itu
tidak dapat membangun graf dari `PaperRecord` yang sudah diimpor untuk A-03,
A-04, dan ekspor PNG. Permintaan UI meminta API aditif dengan cancellation,
progress, dan envelope JSON yang konsisten tanpa mengubah API legacy.

## Decision

Kontrak bersama dinaikkan secara aditif dari **1.4.0 menjadi 1.5.0**. Tag
`core-ready-v1.0.0` dan semua signature/envelope legacy tetap tidak berubah.
Tidak ada file UI atau research yang diubah oleh CORE.

### FFI surface

`FfiEngine` mengekspos API yang diminta issue #17 dengan token di parameter
`cancel`, beserta alias `_cancellable` dan convenience `_sync`:

- `build_network_json(papers_json, kind, config_json, cancel)` dan
  `build_network_json_cancellable(..., token)`; `build_network_json_sync` memakai
  token segar untuk panggilan non-cancellable.
- `term_network_json(papers_json, config_json, nlp_config_json, thesaurus_json?, cancel)`
  dan varian cancellable dengan token di akhir signature; `term_network_json_sync`
  memakai token segar.
- `relevant_terms_json(papers_json, nlp_config_json, cancel)` dan varian cancellable
  dengan token di akhir signature; `relevant_terms_json_sync` memakai token segar.

`papers_json` adalah array `PaperRecord[]`, bukan envelope paper-list legacy.
Pemanggil dapat mengambil array dari envelope impor atau dari `papers.json`.
Semua method mengembalikan `Result<String, FfiError>` dan dibungkus panic
boundary yang sama dengan method FFI lainnya.

### Network kind dan configuration

`kind` menerima nama ramah UI secara case-insensitive dengan `-`, spasi, atau
`/` sebagai pemisah. Nama kanonik antara lain:

| Input | `NetworkKind` |
|---|---|
| `co-authorship` | co-authorship oleh authors |
| `co-authorship/organizations` | co-authorship oleh affiliations |
| `co-authorship/countries` | co-authorship oleh countries |
| `keyword` | co-occurrence semua keyword |
| `keyword/author`, `keyword/index` | co-occurrence keyword penulis/index |
| `citation` | citation network |
| `bibliographic-coupling` | bibliographic coupling |
| `co-citation` | co-citation berdasarkan references |
| `co-citation/sources`, `co-citation/authors` | co-citation berdasarkan source/author |

Representasi JSON serde `NetworkKind` juga diterima, misalnya
`{"KeywordCooccurrence":"All"}`. Nama yang tidak dikenal menghasilkan
`FfiError::InvalidInput`.

`config_json` adalah objek `NetworkBuildConfig`; `{}` memakai default. Field
dan ejaan enum serde yang sudah ada tetap dipakai (`Full`, `Fractional`,
`None`, `AssociationStrength`, `Fractionalization`). Parameter yang tidak
diberikan tidak difabrikasi secara diam-diam: default yang diterapkan adalah
default `NetworkBuildConfig` yang terdokumentasi.

`nlp_config_json` adalah objek aditif dengan field `max_ngram`,
`min_frequency`, `counting`, `stopwords`, `top_fraction`, `min_docs_for_kl`,
dan `limits`; `{}` memakai default `TermExtractionConfig`. `stopwords` dapat
berupa array string atau objek dengan `language` (`en`/`id`), `words`,
`custom_added`, dan `custom_removed`. Array `words` eksplisit menggantikan
base list; tanpa `words`, bahasa defaults ke Inggris. Penambahan/penghapusan
custom tetap dicatat oleh `StopwordSet`.

`thesaurus_json` opsional berupa array entry atau object `{entries: [...]}`.
Setiap entry memakai `label` dan `replace_by`; alias `replace by` dan
`replaceBy` juga diterima. Replacement kosong berarti term diabaikan.
Konflik/siklus divalidasi melalui `Thesaurus::from_entries` dan dilaporkan
sebagai `InvalidInput`; issue non-fatal ditambahkan ke `BuiltNetwork.diagnostics`.

### Output, cancellation, and progress

`build_network_json` dan `term_network_json` mengembalikan serialisasi
`BuiltNetwork` dengan kunci `graph`, `parameters`, dan `diagnostics`.
`relevant_terms_json` mengembalikan array objek `TermRelevance` dengan
`term`, `score`, dan `method`. Varian `_sync` dan `_cancellable` memakai envelope
yang sama. Ini adalah payload aditif; envelope transport
JSON-string dan error FFI mengikuti konvensi yang sama dengan method FFI
lainnya, termasuk `analyze_graph_json`, tanpa mengubah payload analysis legacy.

Token diperiksa sebelum dan sesudah operasi serta diteruskan ke facade.
`build_network_with_progress`, `term_network_with_progress`, dan
`relevant_terms_with_progress` menambahkan boundary progress `0.0` dan `1.0`
untuk pemanggil Rust tanpa mengubah signature method lama. Primitive netgen/NLP
sinkron tidak diklaim memiliki checkpoint per dokumen. Boundary UniFFI v1 yang
sinkron tidak mempertahankan UI progress listener; listener UI/async tetap
merupakan keputusan kontrak terpisah, bukan klaim implementasi pada increment
ini.

Malformed JSON, kind/config/thesaurus invalid, dan limit input yang relevan
memakai `InvalidInput`; cancellation memakai `Cancelled`; kegagalan serialisasi
internal memakai `Internal`; panic boundary memakai `Panic`.

## Validation

Test core mencakup round-trip `BuiltNetwork`, boundary progress, dan
cancellation. Test FFI mencakup envelope sinkron sama dengan cancellable,
`NetworkKind` friendly/JSON, term network, relevant terms, thesaurus alias,
invalid kind, dan pre-cancelled token untuk ketiga operasi. Validasi build,
clippy, test, deny/audit, Android arm64, 16 KB alignment, dan Kotlin bindgen
dilakukan hanya melalui GitHub Actions.

## Consequences

Setelah merge, AGENT-UI dapat mengonsumsi ketiga API dan memverifikasi A-03,
A-04, serta ekspor PNG pada emulator/perangkat. Konsumsi UI dan verifikasi
runtime tetap acceptance terpisah dan tidak diklaim oleh CORE.
