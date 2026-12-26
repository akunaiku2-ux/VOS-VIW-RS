# Formats — Dukungan Impor/Ekspor & Lossiness

Semua file impor diperlakukan sebagai input tidak tepercaya: batas ukuran
file/field/record kedalaman XML ditegakkan (`ResourceLimits`), parser XML
internal tidak menyelesaikan entitas eksternal (anti-XXE/expansion), tidak
pernah mengambil URL dari isi file.

## Impor bibliografis → `PaperRecord`

| Format | Parser | Bidang yang dipetakan | Lossiness / catatan |
|---|---|---|---|
| CSV/TSV Scopus, WoS, Dimensions, Lens, OpenAlex | `parse_csv_bibliographic` + alias registry (§8.2) | title, authors (pemisah `;`), affiliations, year, doi, abstract, keywords author/index, cited-by, source, volume/issue/pages, issn/isbn, language, countries | Kolom tak dikenal → `ColumnMappingSuggestion`, tidak dibuang. ISSN/ISBN tanpa hyphen dinormalisasi hanya untuk pencocokan. |
| RIS | `parse_ris` | TY→doc type, AU/A1 penulis, TI/TT judul, AB abstrak, PY/DA tahun, JO/JF sumber, DO/DI DOI, KW kata kunci, UR url, SN issn/isbn | Tag tak dikenal diabaikan dengan warning count di report. |
| BibTeX/BibLaTeX | `parse_bibtex` | entry type, author, title, year, journal/booktitle, doi, volume/number/pages, abstract/annotation, keywords | Brace stripping satu lapis; string `@string` tidak dievaluasi (dinyatakan). |
| PubMed/MEDLINE `.nbib` | `parse_medline_nbib` | TI, AB, AU, FAU, AD afiliasi, DP tahun, JT/TA sumber, VI/IP/PG, LID/AID DOI, MH kata kunci index, OT kata kunci lain | Baris lanjutan VA- dipotong aman (diagnostic). |
| PubMed XML | `parse_pubmed_xml` | ArticleTitle, AbstractText (semua bagian digabung " "), AuthorList (LastName+ForeName/Initials), Journal/TI, Year dari PubDate, ArticleId doi/pmid/pmcid, Pagination, KeywordList | XML internal aman; entitas numerik/nama standar didekode. |
| EndNote XML | `parse_endnote_xml` | Record/ReferenceType/Titles/Title, Authors/Author, Dates/Year, ElectronicResourceNum (DOI), SecondaryTitle, Abstract | Subset terdokumentasi; konstruksi lain → diagnostics. |
| EndNote Tagged `.enw` | `parse_endnote_tagged` | %A penulis, %T judul, %D/%8 tahun, %J jurnal, %R DOI, %X abstrak, %K kata kunci | — |
| OpenAlex JSON (work/page) | `parse_openalex_work/page` | id, doi, display_name/title, publication_year/date, authorships (+institutions), primary_location.source, abstract_inverted_index→teks, cited_by_count, keywords, referenced_works (sebagai string ID), language, type | `referenced_works` adalah ID OpenAlex, bukan string referensi — dibedakan di model (references mentah tidak diisi dari ID). |

Encoding: UTF-8 (BOM dibuang). UTF-16 tidak dikonversi otomatis: input tidak
valid UTF-8 menghasilkan diagnostic jelas (report encoding) — batasan yang
dinyatakan, bukan tebakan. Delimiter CSV dideteksi dari skor baris header
(`,` `;` `\t` `|`); bila ambigu, delimiter pertama dengan skor tertinggi
dipakai **dan dilaporkan** pada `ImportReport.delimiter`.

Kontrak `1.6.0` menambahkan override manual melalui
`parse_csv_bibliographic_with_mapping` / `import_papers_mapped_json` dan preview
melalui `preview_csv_import_json`. Kolom yang tidak disebut tetap memakai alias;
`field: null` mengabaikan kolom secara eksplisit. Mapping ambigu dan target
kanonik ganda ditolak. Preview membatasi record yang dikembalikan hingga 1000,
namun report tetap mendeskripsikan impor lengkap. JSON mapping dapat disimpan
konsumen sebagai preset lokal; penyimpanan preset di project database belum
merupakan bagian dari increment ini.

## Dedup & fusion

Strategi berurutan (master §8.7): DOI persis → PMID/PMCID/OpenAlex persis →
judul+taun persis → fuzzy (Jaro-Winkler ≥ ambang default 0.92, konfigurabel)
ditambah sinyal author surname & |Δyear| ≤ 1 (tidak pernah menggabung hanya
karena tahun berdekatan). Blocking: surname author pertama + tahun ±1 dan
token judul. Fusion: abstrak terpanjang dipertahankan, field kosong diisi
dari record lain, author order record dasar dipertahankan, DOI/taun
konflik dicatat (tidak diselesaikan diam-diam), keywords/references digabung
unik berurutan. Seluruh keputusan di `DedupAuditEntry` (dapat diexport CSV).

## Impor SNA → `Graph`

| Format | Yang didukung | Catatan |
|---|---|---|
| Edge list CSV/TSV | source, target, weight, directed, timestamp, sign, relation_type + mapping manual | Node baru dibuat otomatis dari endpoint (dilaporkan). Self-loop/parallel dipertahankan sesuai input (kebijakan graf). |
| Node list CSV/TSV | id, label, group/cluster/country/color/size + atribut custom bertipe (Number bila parse f64 berhasil) | Atribut tidak dipaksa string. |
| GML | graph/node/edge, id, label, source, target, weight, directed + atribut custom string | Subset terdokumentasi; konstruksi tak dikenal → diagnostics. |
| Pajek `.net` | *Vertices (id, "label", x y), *Arcs (directed), *Edges | Quoting dipertahankan; koordinat disimpan sebagai atribut Number `x`/`y`. |
| GEXF | node/edge, directedness dari graph/@defaultedgetype, label, weight, viz:position/color/size, attributes/attvalues statis | Dynamic attributes & interval tidak dipetakan penuh (dinyatakan); namespace dibedakan oleh nama lokal elemen. |
| GraphML | key declarations (id→name/type), node/edge data, directed | Nested graph tidak didukung → diagnostics eksplisit. |
| VOSviewer JSON | network.items (id,label,x,y,cluster,weights,scores,description,url), links (source,target,weight) | `config`/`info` dibaca toleran; weights/scores dipetakan sebagai atribut Number berprefix. |
| VOSviewer `.map` | header tab: id, label, x, y, cluster, weight… | Kolom dimetakan dari header. |
| VOSviewer `.net` | sama dengan Pajek `.net` | — |

## Ekspor

| Format | Catatan lossiness & peringatan |
|---|---|
| SVG | Vektor, viewBox, layer `heatmap/edges/nodes/labels/legend`, escape XML, tanpa resource eksternal. |
| PDF | Vektor mandiri (content stream langsung; bukan hasil raster SVG). Font standar PDF (Helvetica) — non-embedded, dinyatakan. |
| PNG | Rasterizer perangkat lunak; DPI 150/300/600 mengubah dimensi piksel; latar putih/gelap/transparan. |
| VOSviewer JSON | Mempertahankan id/label/x/y/cluster/weights dan links yang dipetakan. |
| VOSviewer `.map` (kontrak `1.9.0`, ADR-0027) | TSV deterministik dengan `id/label/x/y/cluster/weight` plus atribut custom terurut. Hanya item, bukan edge; layout/klaster eksplisit harus selaras. Nilai non-finite, header ambigu, dan tab/newline ditolak sebagai error. |
| VOSviewer `.net` | Pajek `.net` untuk vertices dan relationships. |
| GEXF/GraphML/GML/Pajek `.net` | Round-trip teruji untuk bidang yang dipetakan; atribut bertipe dipertahankan sebatas kemampuan format. |
| Node metrics CSV / edge CSV / dedup audit CSV / bibliometrix summary CSV | UTF-8, urutan stabil; formula-injection: nilai diawali `= + - @` (atau `\t`/`\r` sebelum) di-escape dengan prefix `'` dan dilaporkan lewat mode kebijakan. |

Keputusan rendering stack (ADR-0003): exporter SVG/PDF/PNG diimplementasikan
mandiri tanpa `resvg`/`svg2pdf`/`tiny-skia` untuk menghindari konflik versi
`usvg` yang diperingatkan master §17.6 dan menjaga tree dependensi minimal
dengan toolchain terbaru. Konsekuensinya font fallback terbatas pada font
standar PDF dan rasterizer sendiri (lingkaran/teks sederhana) — dinyatakan
sebagai keterbatasan, bukan disembunyikan. Bila kebutuhan tipografi audit
paper menuntut usvg, migrasi dilakukan melalui ADR baru + kontrak.

## Round-trip

Test integrasi menguji import → export → import untuk bidang yang memang
dapat dipertahankan. Untuk VOSviewer `.map` (kontrak `1.9.0`), round-trip
mencakup item, layout/klaster, bobot, dan atribut custom yang didukung; edge
tidak disimpan dalam `.map` dan harus diverifikasi melalui VOS JSON atau
Pajek `.net`. Bidang yang tidak didukung tidak diklaim sebagai round-trip
lossless; invalid input dikembalikan sebagai error terstruktur.
