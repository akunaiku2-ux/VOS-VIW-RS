# AGENT-RESEARCH — Spesifikasi API v1.1.0 (`Chart Studio` + Fitur Penguat `X-01..X-12`)

**Status:** Kontrak **v1.1.0**, dibekukan pada tag **`research-contract-v1.1.0`**.
**Owner:** AGENT-RESEARCH. Dibaca oleh AGENT-UI dan AGENT-CORE; perubahan breaking
memerlukan kenaikan SemVer + issue `handoff:research-to-ui`. Dokumen ini adalah
pelengkap addendum `docs/prompts/ADDENDUM-V1.1-STUDIO-AND-EXTRAS.md` §10 untuk
**Bagian A** (crate di `research/`). Kontrak FFI mobile terpisah:
`docs/contracts/research-v1.1-uniffi-contract.md`.

Cakupan v1.1.0: Tier 4 (`T4-01..T4-10`) dan fitur penguat (`X-01..X-12`, termasuk
`X-08` CLI dan `X-10` ekspor Excel). `res_contract_version()` / `ResearchEngine::
contract_version()` kini mengembalikan `"1.1.0"` (sebelumnya `"0.2.0"` di kode sejak
v0.2.0; string versi sengaja tidak diubah pada kontrak FFI v0.3.0 agar tag lama tetap
dapat direproduksi — bump dilakukan pada pembekuan ini).

## 1. Facade `ResearchEngine` — metode baru v1.1.0 (`res-core`)

Metode lama (v0.1.0–v1.0.0) tidak berubah tanda tangannya. Penambahan v1.1.0:

| Metode | Tanda tangan (Rust) | Kontrak |
| --- | --- | --- |
| `import_dataset` | `fn import_dataset(&self, bytes: &[u8], format: Option<&str>, sheet: Option<&str>) -> Result<String, CoreError>` | Impor dataset tabular (`T4-01`/`T4-02`) dari byte; hasil JSON tabel (`Table::to_json`). `format` kosong = deteksi dari magic byte. |
| `render_chart_svg` | `fn render_chart_svg(&self, bytes: &[u8], format: Option<&str>, sheet: Option<&str>, recipe_json: &str) -> Result<String, CoreError>` | Impor + parse `ChartRecipe` JSON (§3) + render SVG deterministik (`T4-03..06`). |
| `export_xlsx_workbook` | `fn export_xlsx_workbook(&self, project_id: &str, out_path: &Path, seed: Option<u64>, generated_on: &str, doctor_warnings: &[String]) -> Result<(), CoreError>` | Workbook Excel 9-sheet (§6, `X-10`) untuk satu proyek; menulis langsung ke `out_path`. |
| `export_table1_html` | `fn export_table1_html(&self, project_id: &str) -> Result<String, CoreError>` | Table 1 deskriptif HTML dari kertas + matriks ekstraksi proyek (siap tempel ke Word). |
| `export_table1_tsv` | `fn export_table1_tsv(&self, project_id: &str) -> Result<String, CoreError>` | Varian TSV Table 1. |

Catatan facade ekspor Excel: sheet `Clusters` dan `SNA_Metrics` **header-only** pada
facade ini (tidak ada run jaringan tersimpan yang dibaca); sheet tersebut dapat
diisi pemanggil yang memiliki hasil analisis jaringan lewat `res-export-xlsx`
langsung (§6). Baris kertas yang sudah digabung sebagai duplikat
(`is_duplicate_of`) **tetap** muncul di sheet `Papers` dan `Dedup_Audit`, tetapi
dikecualikan dari agregat Authors/Countries/Sources.

## 2. Crate `res-tabular` (`T4-01`, `T4-02`)

Entry point publik: `import_bytes(bytes, &ImportOptions) -> Result<Table, TabularError>`,
`sniff_spreadsheet(bytes) -> Option<&'static str>`, `to_csv(&Table) -> String`,
`escape_csv_field(&str) -> String`.

- Format: CSV/TSV (deteksi delimiter `,`/`;`/tab, BOM ditangani), XLSX/ODS/XLSB/XLS
  via `calamine` (dispatch eksplisit per format; tidak ada konstruktor auto-detect).
- `ImportOptions { format: Option<String>, sheet: Option<String>, delimiter: Option<char>, has_header: bool }`.
- Batas keras: berkas ≤ 50 MiB, ≤ 200.000 baris, ≤ 500 kolom; pratinjau sel dibatasi
  100 baris. Pelanggaran ditolak dengan `TabularError::InvalidInput`.
- Tipe sel: `Cell::{Missing, Integer, Numeric, Date, Boolean, Text}` dengan inferensi
  per kolom; header duplikat otomatis di-deduplikasi (`name`, `name_2`, …).
- Ekspor CSV meng-escape formula: nilai berawalan `= + - @ \t \r` ditulis dengan
  awalan `'` (sel tidak dapat menjadi formula saat dibuka di spreadsheet).
- **`.dta` (T4-02) dibaca native sejak Bagian 29** (reader Stata format 118 tanpa
  dependensi, mengikuti spesifikasi StataCorp §4–§5; missing `.`/`.a`–`.z` →
  `Cell::Missing`, label variabel/nilai → `Table::variable_labels`). **`.sav`**
  native belum diimplementasikan dan **`.por`** tidak didukung: keduanya ditolak
  dengan `TabularError` presisi. Tidak ada ekspor UniFFI baru (kontrak FFI beku).
  Lihat deviasi di §10.

## 3. Crate `res-studio` (`T4-03..T4-06`)

Entry point: `render(table: &Table, recipe: &ChartRecipe) -> Result<String, StudioError>`
dan `parse_recipe(json: &str)`. Skema `ChartRecipe` mengikuti addendum §5.2 verbatim
(field wajib termasuk `title`, `subtitle`, `caption`, seluruh kunci `mapping`
(`x/y/color/fill/size/shape/facet/label`, nilai `null` bila tak dipakai), dan
`export { width_mm, height_mm, dpi, font_base_pt }`).

- Geometri ekspor presisi jurnal: `px = mm / 25.4 * dpi` (174 mm @300 dpi = 2055 px);
  `font_base_pt` wajib `> 0`.
- Deterministik: keluaran identik untuk input + `options.seed` yang sama (jitter
  memakai RNG bersubur dari `seed`).
- **Deviasi tercatat (ADR-0208):** renderer ditulis sendiri di dalam `res-studio`
  (22 jenis geom) **tanpa** `ggplot-rs`; permukaan publik selaras §5.2, tetapi
  mekanisme internal berbeda dari addendum.

## 4. Crate `res-qualviz` (`T4-07..T4-10`)

Entry point: `build_tree` → `sunburst_svg` / `treemap_svg`; `code_matrix_svg`
(sel sel membawa `data-cell-key="{row}|{code}"`, hitungan sel = jumlah segmen
termasuk); `document_portrait_svg` (sel tumpang-tindih dibagi dua); joint display:
`build_joint_display` → `joint_display_rows` / `joint_display_html` /
`joint_display_svg` (maks. 3 kutipan per grup). Warna teks kontras dari luminansi
relatif (`contrast_text`, rasio WCAG).

## 5. Crate `res-quality` (`X-01..X-07`, `X-09`, `X-11`, `X-12`)

| Modul | Entry point publik | Catatan kontrak |
| --- | --- | --- |
| `doctor` (X-01) | `doctor(&[HealthPaper], current_year) -> HealthReport`; `detect_mojibake`, `repair_mojibake` | Skor 0–100; bobot: abstrak 20, DOI/referensi/mojibake 12, tahun/afilliasi/negara 8, penalti konflik DOI/retracted/homonim terbatas. `mojibake_ids` terpisah untuk perbaikan. |
| `drilldown` (X-02) | `drill_down(...)`, `find_offsets` | Offset berbasis karakter Unicode (bukan byte). |
| `watchlist` (X-03) | `import_watchlist_csv(bytes)`, `match_watchlist`, `normalize_issn`, `normalize_title` | Jenis daftar `doaj \| sinta \| discontinued \| custom` disimpan di `res-db::studio`. |
| `colorblind` (X-04) | `simulate_pixel`, `simulate_buffer_rgba`, `to_lab`, `delta_e76` | Matriks Viénot; `Grayscale` memakai bobot Rec.709 dan menjaga alfa. |
| `preflight` (X-04) | `preflight(...)`, `check_svg_fonts`, `check_export_dpi`, `effective_font_pt`, `colour_clash_warnings` | Preset jurnal 84/130/174/180/338 mm; font efektif `< 6 pt` dan DPI `< 300` (line art) dilaporkan sebagai temuan. |
| `captions` (X-05) | `prisma_caption`, `methods_snippet`, `chart_alt_text` | Bilingual EN/ID (`Lang`). |
| `clusters` (X-06/X-07) | `adjusted_rand_index`, `normalized_mutual_info`, `sweep`, `sweep_svg` | ARI eksak via kombinasi (partisi identik = 1.0; ortogonal 4×4 = −0.25); NMI = 2I/(H(U)+H(V)) ∈ [0,1]. |
| `kwic` (X-09) | `kwic_search(docs, phrase, window)` | Jendela konteks di-clamp 5–12 kata. |
| `assumptions` (X-11) | `check_columns`, `recommend`, `shapiro_francia`, `lilliefors`, `brown_forsythe` | Shapiro–Francia + p-value Monte-Carlo bersubin (deviasi dari tabel Royston addendum); Lilliefors untuk n > 5000. |
| `checkpoints` (X-12) | `ensure_checkpoint`, `verify_checkpoint`, `UndoStack` | Checkpoint `VACUUM INTO`; retensi 5 checkpoint terakhir di DB. |

## 6. Crate `res-export-xlsx` (`X-10`, `rust_xlsxwriter 0.106.0`)

Entry point: `build_workbook(&WorkbookData) -> ExportResult<Vec<u8>>`,
`write_workbook(&WorkbookData, &Path)`, `export_table1_html(&[Table1Row]) -> String`,
`export_table1_tsv(&[Table1Row]) -> String`.

- Tepat 9 sheet berurutan: `Summary, Papers, Authors, Sources, Countries, Clusters,
  SNA_Metrics, Dedup_Audit, PRISMA_&_Meta`. Header beku (freeze row 1) +
  autofilter; format angka `#,##0`, `0.000`, `0.0%`.
- **ADD-HC-10:** semua string pemanggil ditulis sebagai string literal
  (`write_string`), tidak pernah sebagai formula — judul `=cmd|…` tetap inert.
  Validator menolak `pct_mcp` dan `similarity` di luar 0.0..=1.0.
- Table 1 HTML meng-escape `& < > " '`; varian TSV menekan tab/newline dan
  mengawali nilai berformula dengan `'`.

## 7. Crate `res-cli` (`X-08`)

Biner `res-cli` atas `run_cli(args, stdout)`. Subperintah: `validate <pipeline.toml>`,
`run <pipeline.toml>`, `doctor <project.db> [--repair]`, `chart <recipe.json>
[--data FILE] [--pdf]`, `export-xlsx <project.db> --out FILE`, `prisma <project.db>
--out FILE [--pdf]`.

- `pipeline.toml` `schema_version = 1`. Validasi menolak: path absolut/`..`,
  `project_title` di luar `[A-Za-z0-9_-]{1,64}`, ambang dedup di luar 0..=1,
  bahasa stopwords di luar `en`/`id`, model topik di luar `lda`/`nmf`, format
  ekspor di luar `[xlsx, prisma_svg, prisma_pdf, report_md, report_html, repro_zip]`,
  lebar preflight ≤ 0/non-finite, DPI di luar 1..=2400.
- `run` menghasilkan secara deterministik: basis data proyek (SQLite), workbook
  `.xlsx`, PRISMA SVG (+PDF opsional), laporan Markdown, `topics.json`, dan
  `sweep.json` (bila sensitivity sweep aktif). Impor menerima CSV/TSV/XLSX/ODS
  dengan pemetaan header longgar (substring tak-peka-huruf: title/doi/year/
  venue|journal|source/abstract/author/citation|keyword) dan dedup DOI lalu
  kesamaan judul (Jaccard token), dilewati untuk kanonis > 5000 kertas.

## 8. Persistensi V002 (`res-db`)

`CURRENT_SCHEMA_VERSION = 2`. Migrasi `V002__studio_and_extras.sql` menambah 10
tabel (total 29): `studio_datasets`, `chart_recipes`, `venue_watchlists`,
`venue_watchlist_entries`, `data_health_reports`, `analysis_snapshots`,
`pipeline_recipes`, `bilingual_aliases`, `qual_joint_displays`, `undo_checkpoints`.
Akses typed lewat `res_db::studio` (dataset, recipe, watchlist, health report,
snapshot, pipeline recipe, alias bilingual, joint display, checkpoint record/list).

## 9. Galat

`CoreError = Db | Model | Svg | Viz | Tabular | Studio | Xlsx` — varian
`Tabular` (T4-01), `Studio` (T4-03..06), dan `Xlsx` (X-10) adalah penambahan
v1.1.0 yang kompatibel (tidak mengubah varian lama). Pesan galat tidak memuat
secret. Kode kontrak FFI (`invalid_input`, `cancelled`) tidak berubah; lihat
`research-v1.1-uniffi-contract.md`.

## 10. Peta nama §10 addendum → permukaan aktual

Addendum §10 menamai 27 metode `ResearchEngine`. Pembekuan ini mencatat dengan
jujur nama dan lokasi aktualnya — sebagian sebagai facade, sebagian entry point
crate (facade penuh untuk seluruhnya tidak dibangun pada v1.1.0):

| Nama §10 | Implementasi v1.1.0 | Bentuk |
| --- | --- | --- |
| `import_tabular_file` | `ResearchEngine::import_dataset` | Facade |
| `list_sheets` | `res-tabular::list_sheets` (sejak Bagian 29) | Crate |
| `render_chart_recipe` | `ResearchEngine::render_chart_svg` | Facade |
| `list_chart_recipes` | `res_db::studio::list_chart_recipes` | Crate |
| `save_chart_recipe` | `res_db::studio::save_chart_recipe` | Crate |
| `run_data_doctor` | `res_quality::doctor::doctor` (+ subperintah `doctor` CLI) | Crate/CLI |
| `apply_data_doctor_fix` | `res_quality::doctor::repair_mojibake` (dipakai CLI `--repair`) | Crate/CLI |
| `drill_down_evidence` | `res_quality::drilldown::drill_down` | Crate |
| `import_venue_watchlist` | `res_quality::watchlist::import_watchlist_csv` + `res_db::studio::import_watchlist_entries` | Crate |
| `simulate_colorblind` | `res_quality::colorblind::simulate_pixel` / `simulate_buffer_rgba` | Crate |
| `run_journal_preflight` | `res_quality::preflight::preflight` | Crate |
| `generate_caption_and_methods` | `res_quality::captions::{prisma_caption, methods_snippet, chart_alt_text}` | Crate |
| `compare_snapshots_diff` | `res_quality::clusters::{adjusted_rand_index, normalized_mutual_info}` + snapshot `res_db::studio` | Crate |
| `run_sensitivity_sweep` | `res_quality::clusters::sweep` (+ `sweep.json` CLI) | Crate/CLI |
| `save_and_run_pipeline_toml` | `res-cli run` (+ tabel `pipeline_recipes`) | CLI |
| `kwic_search` | `res_quality::kwic::kwic_search` | Crate |
| `upsert_bilingual_alias` | `res_db::studio::upsert_bilingual_alias` | Crate |
| `export_bilingual_thesaurus` | `res_db::studio::list_bilingual_aliases` (+ penulisan ulang kata kunci CLI dari thesaurus TSV `label<TAB>replace by`) | Crate/CLI |
| `check_statistical_assumptions` | `res_quality::assumptions::check_columns` | Crate |
| `export_xlsx_workbook` | `ResearchEngine::export_xlsx_workbook` | Facade |
| `export_table1` | `ResearchEngine::export_table1_html` / `export_table1_tsv` | Facade |
| `list_checkpoints` | `res_db::studio::list_checkpoints` | Crate |
| `restore_checkpoint` | `res_quality::checkpoints::verify_checkpoint` + `res_db::backup::restore_database` | Crate |
| `render_qual_sunburst` | `res_qualviz::sunburst_svg` | Crate |
| `render_code_matrix` | `res_qualviz::code_matrix_svg` | Crate |
| `render_document_portrait` | `res_qualviz::document_portrait_svg` | Crate |
| `render_joint_display` | `res_qualviz::joint_display_svg` / `joint_display_html` | Crate |

Deviasi lain yang dibekukan bersama kontrak ini: (a) ADR-0208 — tidak ada
`ggplot-rs`; (b) p-value Shapiro–Francia via Monte-Carlo seeded presisi tinggi
(5rb–200rb sims sejak Bagian 29), bukan tabel Royston; (c) `.dta` format 118
native sejak Bagian 29, `.sav` masih ditolak presisi, `.por` tidak didukung (§2);
(d) verifikasi visual legenda peta tetap proses manusia di luar kontrak ini.
