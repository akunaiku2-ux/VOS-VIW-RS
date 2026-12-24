# ADDENDUM MASTER PROMPT — v1.1: `STUDIO VISUALISASI DATA` (`ggplot2` / Stata-Style) + FITUR PENGUAT (`X-01..X-12`)
# NO NEW AGENT — Distributed Strictly Across Existing 3 Agents (`AGENT-RESEARCH`, `AGENT-UI`, `AGENT-CORE`)
# Exclusion Preserved: ZERO Reference Manager (NO Zotero/JabRef/Mendeley/APA/Word Plugin/PDF Annotator)

> **DOCUMENT PATH:** `docs/prompts/ADDENDUM-V1.1-STUDIO-AND-EXTRAS.md`
> **PARENT PROMPTS:**
>   - `docs/prompts/PROMPT-AGENT-CORE.md` (`AGENT-CORE`)
>   - `docs/prompts/PROMPT-AGENT-UI.md` (`AGENT-UI`)
>   - `docs/prompts/PROMPT-AGENT-RESEARCH.md` (`AGENT-RESEARCH`)
> **TARGET REPOSITORY:** `<URL_REPO_GITHUB_ANDA>`
> **BUILD RULE:** **100% REMOTE CI/CD IN GITHUB ACTIONS — ZERO LOCAL/SANDBOX COMPILATION**
> **LICENSE TARGET:** Apache-2.0 (Clean-room; ZERO GPL-3.0 / AGPL-3.0 code copy!)
> **TRIGGER TAGS BARU:**
>   - `research-contract-v1.1.0` & `research-ready-v1.1.0` (`AGENT-RESEARCH`)
>   - `ui-windows-ready-v1.1.0` & `ui-android-ready-v1.1.0` (`AGENT-UI`)
>   - Final combined release: **`v1.1.0`**

---

## DAFTAR ISI

- **STEP 0** — Penyimpanan Verbatim & Pembagian Tanggung Jawab 3 Agen (Tanpa Agen Baru!)
- **BAB 1** — Hard Constraints Tambahan (`ADD-HC-01` s.d. `ADD-HC-10` termasuk Advisory `RUSTSEC-2026-0436` & `0429`)
- **BAB 2** — Katalog Lengkap Modul Baru: **`T4-01..T4-10`** (Studio Visualisasi & Tabular) + **`X-01..X-12`** (Fitur Penguat)
- **BAB 3** — **BAGIAN A (`AGENT-RESEARCH`):** Arsitektur Crate Baru di `research/` + `V002__studio_and_extras.sql`
- **BAB 4** — Spesifikasi Teknis **`res-tabular`** (CSV, Excel `calamine`, Stata/SPSS/SAS `polars-readstat-rs` feature-gated!)
- **BAB 5** — Spesifikasi Teknis **`res-studio`** (`ggplot-rs v0.76.0` Grammar of Graphics, `ChartRecipe` JSON, & 20+ Tipe Grafik Modern)
- **BAB 6** — Spesifikasi Teknis **`res-qualviz`** (Visualisasi Kualitatif & *Mixed-Methods* Lanjutan)
- **BAB 7** — Spesifikasi Teknis **`res-quality`** (`X-01`, `X-02`, `X-03`, `X-04` + Matriks Simulasi Buta Warna, `X-05`, `X-06`, `X-07`, `X-09`, `X-11`, `X-12`)
- **BAB 8** — Spesifikasi Teknis **`res-export-xlsx`** (`X-10`: Workbook `.xlsx` 9-Sheet `rust_xlsxwriter v0.106.0` + Clean Table-1)
- **BAB 9** — Spesifikasi Teknis **`res-cli`** (`X-08`: Declarative `pipeline.toml` + Headless Runner)
- **BAB 10** — Kontrak API & UniFFI Tambahan (`docs/contracts/research-v1.1-*.md`)
- **BAB 11** — **BAGIAN B (`AGENT-UI`):** Layar Baru & Integrasi di Windows Pure Rust (`windows/`) + Companion Android (`app-android/`)
- **BAB 12** — **BAGIAN C (`AGENT-CORE`):** Penyesuaian Minimal & Zero Breaking Changes
- **BAB 13** — Pembaruan GitHub Actions CI (`ci-research.yml`, `ci-research-ffi.yml`, `ci-windows.yml`, `ci-android-arm64.yml`, `release.yml`)
- **BAB 14** — Matriks Pengujian Wajib, Security Audit, & Milestone Eksekusi (`R-v1.1` / `U-v1.1`)

---

## STEP 0 — PENYIMPANAN VERBATIM & ATURAN TANPA AGEN BARU

1. **Agen pertama yang menerima file ini** (prioritas: **`AGENT-RESEARCH`**) wajib menyalin file `.md` ini secara **100% verbatim byte-for-byte** (tanpa mengetik ulang, meringkas, atau memotong!) ke:
   - Workspace lokal: `docs/prompts/ADDENDUM-V1.1-STUDIO-AND-EXTRAS.md`
   - Repo GitHub `<URL_REPO_GITHUB_ANDA>`: path **`docs/prompts/ADDENDUM-V1.1-STUDIO-AND-EXTRAS.md`** (commit `docs(prompt): [RESEARCH] store verbatim v1.1 studio & extras addendum`, verifikasi `wc -l` & `sha256sum`!).
   - Agen lain cukup membaca file yang sudah ada di `origin/main` (jangan menimpa!).
2. **TIDAK ADA AGEN KE-4.** Seluruh beban kerja tetap dipisahkan secara ketat sesuai matriks kepemilikan lama:
   - **`AGENT-RESEARCH`** → **pemilik utama** seluruh backend baru di **`research/**`**, `docs/contracts/research-*.md`, `docs/adr/0205–0299`, `ci-research.yml`, `ci-research-ffi.yml`.
   - **`AGENT-UI`** → **pemilik utama** seluruh tampilan UI baru di **`windows/**`** & **`app-android/**`**, `docs/adr/0105–0199`, `ci-windows.yml`, `ci-android-arm64.yml`, `release.yml`.
   - **`AGENT-CORE`** → **hampir tidak berubah** (hanya merespons `handoff:research-to-core` bila dibutuhkan field snapshot ekstra pada ekspor `bibsna-core`!).
3. **Tetap patuhi seluruh aturan platform & hygiene dari prompt induk:**
   - **Zero local/sandbox builds** (100% GitHub Actions!).
   - **No `workspace = true`** pada `research/crates/*` (agar `windows/Cargo.lock` tetap 100% independen!).
   - **Official `github-actions[bot]`** (`41898282+github-actions[bot]@users.noreply.github.com`) bila ada auto-commit CI.
   - **No `Co-Authored-By:` AI trailers**.
   - **Arena anti-lock rule:** BERHENTI tepat sebelum merge PR *branch sesi aktif* Anda dan beri tahu user klik **`Continue`**!
   - **Urutan sehat:** Tuntaskan dulu stabilitas `v1.0` (`core-ready-v1.0.0` / `research-ready-v1.0.0` / `v1.0.0`) atau kerjakan secara berurutan pada milestone **`v1.1`** setelah kontrak dasar hijau — **jangan** meninggalkan `v1.0` setengah jadi!

---

## 1. HARD CONSTRAINTS TAMBAHAN (`ADD-HC-01` s.d. `ADD-HC-10`)

| ID | Aturan Mutlak |
| :--- | :--- |
| **ADD-HC-01** | **NO NEW AGENT / NO OWNERSHIP VIOLATION.** `AGENT-RESEARCH` dilarang menyentuh `rust/**`, `windows/**`, `app-android/**`. `AGENT-UI` dilarang menyentuh `rust/**`, `research/**`. |
| **ADD-HC-02** | **READSTAT (`polars-readstat-rs`) FEATURE-GATED WINDOWS ONLY!** Crate `polars-readstat-rs` (MIT) menarik `polars` yang besar. Wajib dipasang sebagai **optional Cargo feature `readstat`** di `res-tabular` & `res-core` (**aktif pada `windows/`**, **nonaktif default pada `res-ffi` Android `arm64-v8a`**!) agar APK Android tetap ramping dan waktu build NDK tidak meledak! |
| **ADD-HC-03** | **SECURITY ADVISORY `RUSTSEC-2026-0436` (`calamine` OLE2/CFB `.xls`).** Cek versi terbaru `calamine` di `crates.io` saat M1. Bila advisory belum ter-patch pada versi yang dipakai: **(a)** batasi ukuran file input (maks `50 MiB`), **(b)** jalankan parser di thread terisolasi dengan catch error aman, **(c)** fokuskan jalur default pada format OpenXML/ODS (`.xlsx`, `.xlsm`, `.ods`), dan **(d)** catat mitigasi/pengecualian sementara secara jujur di `research/deny.toml` & `docs/security-research.md`! |
| **ADD-HC-04** | **SECURITY ADVISORY `RUSTSEC-2026-0429` (`zip`).** **DILARANG** memanggil `ZipArchive::extract()` mentah! Selalu iterasi entry satu per satu, tolak entry symlink, tolak path `../`, dan terapkan batas total ukuran dekompresi (*anti-zip-bomb*). |
| **ADD-HC-05** | **100% PURE RUST — ZERO R / PYTHON / JAVA / C `ReadStat` / WEBVIEW.** `ggplot-rs` (MIT/Apache-2.0), `calamine` (MIT), `polars-readstat-rs` (MIT), `rust_xlsxwriter` (MIT/Apache-2.0), `resvg`, dan `svg2pdf` semuanya pure Rust. |
| **ADD-HC-06** | **ZERO REFERENCE MANAGER.** Tetap dilarang membuat koleksi PDF bacaan, anotator PDF, formatter sitasi APA/IEEE/Chicago, atau plugin Word/Docs. |
| **ADD-HC-07** | **NO `unwrap()` / `panic!()` ON USER FILES.** Seluruh parser `.xlsx`/`.dta`/`.sav`/`.sas7bdat`/`.csv`/`.toml` wajib mengembalikan `Result<T, E>` ramah pengguna (`ID`/`EN`). |
| **ADD-HC-08** | **DETERMINISTIC SEEDED CHARTS & SWEEPS.** `geom_jitter`, Raincloud jitter, sampling *outlier*/layout, dan *sensitivity sweep* wajib memakai **`seed: u64` eksplisit**! |
| **ADD-HC-09** | **NO HARDCODED JOURNAL BLACKLIST.** `X-03` (Venue Watchlist) hanya memuat daftar CSV/JSON lokal yang **diimpor sendiri oleh pengguna** (DOAJ, SINTA, daftar *discontinued* resmi milik kampus/user). |
| **ADD-HC-10** | **OFFLINE-FIRST & FORMULA-INJECTION SAFE.** Nol telemetri; seluruh ekspor CSV/TSV menyediakan opsi escape prefix formula (`=`, `+`, `-`, `@`, `\t`, `\r`), dan `rust_xlsxwriter` selalu menulis angka sebagai tipe numerik & teks user dengan `write_string` literal (bukan `write_formula`!). |

---

## 2. KATALOG LENGKAP MODUL BARU (`T4-01..T4-10` + `X-01..X-12`)

### 2.1 Tier 4 — Custom Chart Studio (`ggplot2` / Stata-Style) & Visualisasi Kualitatif/Mixed-Methods
| Kode | Fitur / Modul | Crate / Strategi Utama | Target Platform |
| :--- | :--- | :--- | :--- |
| **`T4-01`** | **Tabular Dataset Importer (Excel, CSV/TSV, ODS)** | `calamine` (MIT) + `csv`, deteksi tipe kolom (`Numeric`, `Integer`, `Date`, `Categorical`, `Boolean`, `Text`, `Missing`), preview 100 baris pertama, encoding UTF-8/Windows-1252 | Windows + Android |
| **`T4-02`** | **Statistical Format Importer (Stata `.dta`, SPSS `.sav`/`.zsav`/`.por`, SAS `.sas7bdat`/`.xpt`)** | `polars-readstat-rs` (MIT, pure Rust — feature **`readstat`**!) lengkap dengan pembacaan **variable labels & value labels** (penting untuk kuesioner skala Likert!) | **Windows Only** *(feature-gated)* |
| **`T4-03`** | **Grammar-of-Graphics Chart Studio (`ChartRecipe` Engine)** | **`ggplot-rs` (`v0.76.0`, MIT/Apache-2.0)** + ekstensi SVG sendiri: mapping `X`, `Y`, `Color/Fill`, `Shape`, `Size`, `Alpha`, `Facet Wrap` (*small multiples*), skala `Linear`/`Log10`/`Sqrt`/`Reverse`, batas manual, garis referensi/anotasi, judul/subjudul/caption, posisi legenda, **theme presets** (`Minimal`, `Classic/APA`, `Black-White`, `Stata-Clean`, `Dark Studio`, `Publication Crisp`) | Windows Full Editor + Android Preset Viewer |
| **`T4-04`** | **Distribution & Group Comparison Charts** | *Histogram* (+ bins/binwidth), *Kernel Density* (+ bandwidth), *Box Plot* (+ notch/outliers), *Violin Plot*, ***Raincloud Plot*** (*half-violin + boxplot + jitter deterministik*), *Ridgeline Plot*, *Q-Q Plot*, *ECDF Plot* | Windows + Android View |
| **`T4-05`** | **Relationship, Correlation & Spatial Density Charts** | *Scatter Plot* + **`OLS` / `LOESS` + 95% CI Ribbon**, *Hexbin*, *Filled 2D Contour*, *Annotated Correlation Matrix Heatmap* ($r$ + bintang signifikansi $p$: `*`, `**`, `***`, opsi segitiga bawah saja!) | Windows + Android View |
| **`T4-06`** | **Ranking, Change, Survey (Likert) & Regression Charts** | *Bar/Grouped/Stacked/100%*, ***Divergent Stacked Bar (Likert 3/5/7 poin!)***, *Lollipop*, *Dumbbell*, *Cleveland Dot*, *Slopegraph*, *Bump Chart*, *Error Bar (SD / SE / 95% CI)*, ***Coefficient / Regression Margins Plot*** | Windows + Android View |
| **`T4-07`** | **Code Hierarchy Sunburst / Treemap (Kualitatif)** | Visualisasi proporsi frekuensi pohon *codebook* hierarkis (`qual_codes` + `qual_segments`) sebagai *Sunburst* radial maupun *Squarified Treemap* SVG | Windows + Android View |
| **`T4-08`** | **Code Matrix Browser (Kualitatif)** | Grid `Dokumen/Sumber/Tahun × Kode` dengan ukuran titik/warna intensitas frekuensi segmen; klik sel memicu `X-02` Evidence Drill-Down! | Windows + Android View |
| **`T4-09`** | **Document Portrait / Code Sequence Strip** | Pita visual urutan warna segmen kode sepanjang posisi karakter `char_start..char_end` tiap dokumen/abstrak (gaya MAXQDA) untuk membaca pola narasi! | Windows + Android View |
| **`T4-10`** | **Mixed-Methods Joint Display Matrix** | Menggabungkan tema/kutipan kualitatif (`qual_segments`) berdampingan dengan skor/variabel kuantitatif (`res_papers` / `extraction_values` / `datasets` — mis. skor sitasi, tahun, klaster, atau skor kuesioner!) dalam satu tabel & SVG ringkas! | Windows + Android View |

### 2.2 Fitur Penguat Lintas Aplikasi (`X-01` s.d. `X-12`)
| Kode | Fitur | Implementasi Inti (`AGENT-RESEARCH` + `AGENT-UI`) |
| :--- | :--- | :--- |
| **`X-01`** | **Pre-Flight Data Health Check (*Data Doctor*)** | Deteksi missing DOI/abstract/refs, tahun anomali (`0`, `>current+1`, `"in press"`), *mojibake* (`Ã©`, `â€™`, `â€œ`, ``), DOI duplikat tahun bertentangan, homonim penulis ekstrem, artikel *retracted* — plus one-click safe fixes & laporan JSON/CSV/XLSX! |
| **`X-02`** | **Evidence Drill-Down** | Klik edge, klaster, puncak RPYS, sel heatmap, atau sel Code Matrix → mengembalikan daftar tepat dokumen bukti + *highlighted text snippets* (diurutkan sitasi/tahun). |
| **`X-03`** | **Local Venue Quality & Discontinued Watchlist** | Impor daftar CSV/JSON lokal milik user (ISSN/judul/status/kategori, mis. DOAJ/SINTA/discontinued), normalisasi ISSN (`XXXX-XXXX`), flag warning otomatis di tabel & PRISMA/screening. |
| **`X-04`** | **Journal Submission Preflight & Colorblind Simulator** | Validasi lebar fisik **`84 mm`** (1 kolom) / **`174 mm`** (2 kolom) / custom mm, cek font efektif `< 6 pt`, cek DPI `< 300`, dan **simulasi real-time SVG/PNG** untuk *Grayscale*, *Deuteranopia*, *Protanopia*, *Tritanopia*! |
| **`X-05`** | **Auto-Caption, Alt-Text & Methods Snippet** | Pembangkit teks deterministik (`EN` & `ID`, nol LLM!) untuk caption gambar, alt-text, dan paragraf metode lengkap (jumlah node/edge/dokumen, counting, normalisasi, seed, Q, software version, tanggal). |
| **`X-06`** | **Multi-Scenario Comparison & Diff (*What-If View*)** | Bandingkan 2 snapshot (node/edge delta, delta klaster, **ARI** & **NMI**, delta top-10 sentralitas) + tampilan berdampingan (*side-by-side*!). |
| **`X-07`** | **Sensitivity & Robustness Sweep** | Jalankan sweep parameter otomatis (threshold / resolution / drop top-1% outliers), cetak tabel stabilitas (`k clusters`, `Q`, `ARI`, `NMI`, Spearman rank correlation!) + grafik garis stabilitas SVG! |
| **`X-08`** | **Reproducible Pipeline Recipe (`.toml`) + `res-cli`** | File deklaratif `pipeline.toml` + binary CLI ringan **`res-cli`** (`validate`, `run`, `doctor`, `chart`, `export-xlsx`, `prisma`) untuk replikasi riset headless! |
| **`X-09`** | **KWIC Concordance & Bilingual Alias Helper (ID ↔ EN)** | Tampilan *Keyword-in-Context* (kiri `±N` kata \| **match** \| kanan `±N` kata) + kamus penyelarasan dwibahasa ID↔EN yang bisa disinkronkan ke file Thesaurus VOSviewer (`label\treplace by`)! |
| **`X-10`** | **Multi-Sheet Excel `.xlsx` Workbook & Clean Table-1** | **`rust_xlsxwriter v0.106.0`** (MIT/Apache-2.0): workbook 9-sheet berformat rapi (freeze panes, autofilter, conditional formatting, numeric cells) + Clean HTML/TSV Table-1 siap tempel ke Word/LibreOffice! |
| **`X-11`** | **Statistical Assumption & Missing-Data Checker** | Per kolom numerik/pasangan variabel: % missing, *outlier* (`1.5×IQR` & `|z| > 3`), skewness/kurtosis, uji normalitas (**Shapiro-Wilk** untuk `n <= 5000` / **Lilliefors-KS** untuk `n > 5000`), homogenitas variansi (**Levene / Brown-Forsythe**), dan peringatan saran parametrik vs non-parametrik (`Pearson` → `Spearman`, `t-test` → `Mann-Whitney`!). |
| **`X-12`** | **Undo/Redo Stack & Auto-Checkpoint Snapshot** | Command-based *Undo/Redo* (maks `20` langkah mutasi terakhir di proyek) + **auto-checkpoint snapshot SQLite** (`VACUUM INTO` / copy atomik terkelola, retensi maks `5` checkpoint terbaru!) sebelum setiap operasi destruktif/massal! |

---

## 3. BAGIAN A — `AGENT-RESEARCH`: ARSITEKTUR CRATE BARU DI `research/`

Tambahkan 6 crate berikut ke dalam `research/Cargo.toml` (**tetap explicit versions, NO `workspace = true`!**):

```text
research/crates/
├── res-tabular/       # T4-01 (calamine + csv) & T4-02 (feature = "readstat" -> polars-readstat-rs!)
├── res-studio/        # T4-03..T4-06 (ggplot-rs v0.76.0 + custom SVG geoms: Raincloud, Likert, Corr, Coeff, Slope, Bump, Ridgeline, Dumbbell!)
├── res-qualviz/       # T4-07..T4-10 (Sunburst/Treemap, Code Matrix Browser, Document Portrait Strip, Joint Display Matrix!)
├── res-quality/       # X-01..X-07, X-09, X-11, X-12 (Data Doctor, Drill-Down, Watchlist, Preflight + Colorblind, Caption/Methods, Diff ARI/NMI, Sweep, KWIC/Bilingual, Assumptions, Undo/Checkpoints!)
├── res-export-xlsx/   # X-10 (rust_xlsxwriter v0.106.0 9-sheet workbook + Table-1 HTML/TSV!)
└── res-cli/           # X-08 (binary headless `res-cli` mengeksekusi pipeline.toml!)
```

Perbarui pula:
- **`res-db`**: tambahkan migrasi **`V002__studio_and_extras.sql`** (di bawah).
- **`res-core`**: ekspos seluruh API baru pada `ResearchEngine` (dengan `#[cfg(feature = "readstat")]` untuk Stata/SPSS/SAS!).
- **`res-ffi`**: ekspos API **ringan mobile** (Chart preset preview SVG, Data Doctor summary, Evidence Drill-Down, Colorblind simulator, Journal Preflight, Auto-Caption, KWIC, Assumptions, `.xlsx` export bytes/path, Undo checkpoint — **TANPA** fitur `readstat`!).

### Migrasi DDL Baru: `research/crates/res-db/src/sql/V002__studio_and_extras.sql`
```sql
-- ============================================================================
-- V002__studio_and_extras.sql — Chart Studio (T4) & Research Extras (X-01..X-12)
-- ============================================================================

-- 1. Dataset tabular umum (Excel/CSV/ODS/Stata/SPSS/SAS) — T4-01, T4-02
CREATE TABLE IF NOT EXISTS studio_datasets (
    id                  TEXT    PRIMARY KEY,
    project_id          TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    name                TEXT    NOT NULL,
    source_format       TEXT    NOT NULL CHECK (source_format IN (
                            'csv', 'tsv', 'xlsx', 'xlsm', 'xls', 'ods',
                            'stata_dta', 'spss_sav', 'spss_por', 'sas7bdat', 'sas_xpt', 'project_export'
                        )),
    stored_parquet_or_json TEXT NOT NULL,                 -- salinan tabular terkompresi lokal
    row_count           INTEGER NOT NULL,
    col_count           INTEGER NOT NULL,
    columns_schema_json TEXT    NOT NULL,                 -- [{name, dtype, var_label, value_labels, missing_count}]
    created_at_ms       INTEGER NOT NULL
) STRICT;

-- 2. Resep grafik Grammar of Graphics (T4-03..T4-06)
CREATE TABLE IF NOT EXISTS chart_recipes (
    id              TEXT    PRIMARY KEY,
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    dataset_id      TEXT    REFERENCES studio_datasets(id) ON DELETE CASCADE,
    title           TEXT    NOT NULL,
    chart_kind      TEXT    NOT NULL,
    recipe_json     TEXT    NOT NULL,                     -- ChartRecipe JSON penuh (reproducible!)
    last_svg_hash   TEXT,
    updated_at_ms   INTEGER NOT NULL
) STRICT;

-- 3. Daftar pantau venue lokal milik user (X-03)
CREATE TABLE IF NOT EXISTS venue_watchlists (
    id              TEXT    PRIMARY KEY,
    list_name       TEXT    NOT NULL,
    list_kind       TEXT    NOT NULL CHECK (list_kind IN ('doaj', 'sinta', 'discontinued', 'custom')),
    source_note     TEXT,
    entry_count     INTEGER NOT NULL DEFAULT 0,
    imported_at_ms  INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS venue_watchlist_entries (
    watchlist_id    TEXT    NOT NULL REFERENCES venue_watchlists(id) ON DELETE CASCADE,
    issn_norm       TEXT,                                 -- format XXXX-XXXX uppercase
    venue_name_norm TEXT    NOT NULL,
    category_badge  TEXT    NOT NULL,                     -- mis. 'SINTA 1', 'DOAJ', 'Discontinued 2024'
    effective_year  INTEGER,
    note            TEXT
) STRICT;
CREATE INDEX IF NOT EXISTS idx_venue_watch_issn ON venue_watchlist_entries(issn_norm);
CREATE INDEX IF NOT EXISTS idx_venue_watch_name ON venue_watchlist_entries(venue_name_norm);

-- 4. Laporan Data Doctor tersimpan (X-01)
CREATE TABLE IF NOT EXISTS data_health_reports (
    id              TEXT    PRIMARY KEY,
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    summary_json    TEXT    NOT NULL,
    issues_json     TEXT    NOT NULL,
    created_at_ms   INTEGER NOT NULL
) STRICT;

-- 5. Snapshot skenario untuk Multi-Scenario Diff ARI/NMI & Sweep (X-06, X-07)
CREATE TABLE IF NOT EXISTS analysis_snapshots (
    id              TEXT    PRIMARY KEY,
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    label           TEXT    NOT NULL,
    kind            TEXT    NOT NULL CHECK (kind IN ('network', 'slr', 'sweep_run')),
    params_json     TEXT    NOT NULL,
    metrics_json    TEXT    NOT NULL,
    clusters_json   TEXT,                                 -- map node_id -> cluster_id untuk ARI/NMI!
    created_at_ms   INTEGER NOT NULL
) STRICT;

-- 6. Resep pipeline deklaratif (X-08)
CREATE TABLE IF NOT EXISTS pipeline_recipes (
    id              TEXT    PRIMARY KEY,
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    name            TEXT    NOT NULL,
    toml_content    TEXT    NOT NULL,
    last_run_at_ms  INTEGER,
    last_status     TEXT,
    updated_at_ms   INTEGER NOT NULL
) STRICT;

-- 7. Kamus penyelarasan istilah dwibahasa ID <-> EN (X-09)
CREATE TABLE IF NOT EXISTS bilingual_aliases (
    id              TEXT    PRIMARY KEY,
    project_id      TEXT    REFERENCES res_projects(id) ON DELETE CASCADE, -- NULL = kamus global
    term_id         TEXT    NOT NULL,                     -- Bahasa Indonesia
    term_en         TEXT    NOT NULL,                     -- Bahasa Inggris
    preferred       TEXT    NOT NULL CHECK (preferred IN ('en', 'id')),
    approved        INTEGER NOT NULL DEFAULT 1 CHECK (approved IN (0, 1)),
    UNIQUE (project_id, term_id, term_en)
) STRICT;

-- 8. Joint Display Matrix untuk Mixed-Methods (T4-10)
CREATE TABLE IF NOT EXISTS qual_joint_displays (
    id              TEXT    PRIMARY KEY,
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    title           TEXT    NOT NULL,
    quant_field     TEXT    NOT NULL,                     -- mis. 'cited_by_count' atau kolom dataset
    group_by_code   INTEGER NOT NULL DEFAULT 1 CHECK (group_by_code IN (0, 1)),
    config_json     TEXT    NOT NULL,
    updated_at_ms   INTEGER NOT NULL
) STRICT;

-- 9. Riwayat Auto-Checkpoint & Undo Metadata (X-12)
CREATE TABLE IF NOT EXISTS undo_checkpoints (
    id              TEXT    PRIMARY KEY,
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    action_label    TEXT    NOT NULL,                     -- mis. 'Before Dedup Merge (42 pairs)'
    snapshot_path   TEXT    NOT NULL,                     -- file DB checkpoint di folder checkpoints/
    size_bytes      INTEGER NOT NULL,
    created_at_ms   INTEGER NOT NULL
) STRICT;
```

---

## 4. SPESIFIKASI TEKNIS `res-tabular` (`T4-01` & `T4-02`)

- **Excel / ODS / CSV (`default`):**
  - `calamine` untuk `.xlsx`, `.xlsm`, `.ods` (dan `.xls` dengan peringatan keamanan **`RUSTSEC-2026-0436`** bila versi belum ter-patch — guard maks `50 MiB`!).
  - `csv` + `encoding_rs` untuk `.csv`/`.tsv` (auto-detect delimiter `,`, `;`, `\t` + UTF-8 BOM / Windows-1252).
  - *Sheet selector:* kembalikan daftar nama sheet untuk file Excel multi-sheet sebelum diimpor!
- **Stata `.dta` / SPSS `.sav`/`.zsav`/`.por` / SAS `.sas7bdat`/`.xpt` (`#[cfg(feature = "readstat")]`):**
  - Menggunakan **`polars-readstat-rs`** (MIT, pure Rust tanpa ReadStat C!).
  - **WAJIB** mengekstrak & menyimpan **`variable labels`** (label panjang pertanyaan kuesioner!) dan **`value labels`** (mis. `1 = "Sangat Tidak Setuju" .. 5 = "Sangat Setuju"`) ke `columns_schema_json` agar sumbu grafik *Likert*, *Boxplot*, dan *Facet* otomatis menampilkan label manusia yang rapi seperti di Stata/SPSS!
  - Tangani nilai *missing* khusus Stata (`.`, `.a`..`.z`), SPSS (*system/user missing*), dan SAS (`.`, `._`, `.A`..`.Z`) secara eksplisit sebagai `null` (bukan angka sampah!).
- **Tipe Kolom Otomatis:** `Numeric` (`f64`), `Integer` (`i64`), `Date` (`YYYY-MM-DD`), `Boolean`, `Categorical` (`unique <= 30 && ratio < 0.2`), `Text`.
- **Internal Storage Ringkas:** simpan dataset bersih di file JSONL/bincode terkompresi `zstd` (batas maks `200.000` baris / `500` kolom per dataset agar ramah RAM laptop!).

---

## 5. SPESIFIKASI TEKNIS `res-studio` (`T4-03` s.d. `T4-06` — `ggplot-rs v0.76.0`)

### 5.1 Arsitektur Ganda yang Bersih
1. **Jalur Utama — `ggplot-rs` (`v0.76.0`, MIT OR Apache-2.0):** gunakan untuk semua geom yang sudah tervalidasi terhadap **R `ggplot2 4.0.3`**:
   - `geom_point`, `geom_jitter`, `geom_smooth` (`lm` OLS & `loess` + 95% CI ribbon), `geom_line`, `geom_area`, `geom_ribbon`, `geom_histogram`, `geom_density`, `geom_bar`, `geom_boxplot`, `geom_violin`, `geom_tile` (heatmap!), `geom_hex`, `geom_contour_filled`, `geom_qq`, `stat_ecdf`, `facet_wrap`, `coord_polar`, skala `viridis`/`Okabe-Ito`!
2. **Ekstensi Pure-Rust SVG Sendiri (memakai `res-svg` untuk grafik modern yang belum lengkap di `ggplot-rs`):**
   - **Raincloud Plot** (setengah *KDE density* + *boxplot* ramping + *jitter* deterministik dengan `seed`!).
   - **Ridgeline Plot** (tumpukan kurva *density* per grup/tahun dengan *overlap* elegan!).
   - **Divergent Stacked Bar (Likert 3/5/7 poin):** sumbu `0%` tepat di tengah nilai netral (opsi netral terbelah dua atau dipisah rapi!), menampilkan `% Negatif` di kiri, `% Positif` di kanan, dan label persentase otomatis!
   - **Annotated Correlation Matrix Heatmap:** hitung $r$ (*Pearson*/*Spearman*) + *p-value* via `statrs`, tampilkan segitiga bawah/penuh, warna divergen *Blue–White–Coral* (`[-1, 0, +1]`), anotasi nilai & bintang (`* p<0.05`, `** p<0.01`, `*** p<0.001`).
   - **Lollipop, Dumbbell (Sebelum vs Sesudah!), Cleveland Dot, Slopegraph, Bump Chart (perubahan peringkat antar tahun!)**.
   - **Error Bar (SD / SE / 95% CI) & Regression Coefficient / Margins Plot** (titik estimasi + garis 95% CI + garis nol putus-putus!).

### 5.2 Skema JSON `ChartRecipe` (100% Reproducible!)
```json
{
  "schema_version": 1,
  "dataset_id": "ds_01",
  "title": "Distribusi Skor Berdasarkan Kelompok",
  "subtitle": "n = 412 observasi (24 missing dikecualikan)",
  "caption": "Sumber: Dataset Kuesioner 2026",
  "chart_kind": "raincloud",
  "mapping": {
    "x": "group",
    "y": "score",
    "color": "group",
    "fill": "group",
    "size": null,
    "shape": null,
    "facet": "region",
    "label": null
  },
  "scales": {
    "x_transform": "identity",
    "y_transform": "identity",
    "y_min": null,
    "y_max": null,
    "palette": "okabe_ito",
    "flip_coords": false
  },
  "options": {
    "bins": 30,
    "smooth_method": "loess",
    "show_ci_ribbon": true,
    "show_values": false,
    "likert_levels": 5,
    "seed": 42
  },
  "annotations": [
    { "kind": "hline", "value": 3.0, "label": "Batas Netral", "style": "dashed" }
  ],
  "theme": "classic_apa",
  "export": {
    "width_mm": 174.0,
    "height_mm": 110.0,
    "dpi": 300,
    "font_base_pt": 9.0,
    "transparent_bg": false
  }
}
```
*(Konversi ukuran cetak jurnal presisi: `pixels = width_mm / 25.4 * dpi`; contoh: 2-kolom `174 mm` pada `300 DPI` = **`2055 px`**, pada `600 DPI` = **`4110 px`**!)*

---

## 6. SPESIFIKASI TEKNIS `res-qualviz` (`T4-07` s.d. `T4-10`)

- **`T4-07` Code Hierarchy Sunburst & Squarified Treemap:** baca pohon `qual_codes` + hitung frekuensi `qual_segments` (propagasi ke *parent* atau *exclusive count*); render busur polar SVG (*Sunburst*) dan *Squarified Treemap* (Bruls et al., 2000) dengan kontras teks adaptif (hitam/putih berdasar luminansi relatif WCAG!).
- **`T4-08` Code Matrix Browser:** matriks `Row = Document | Source | Year` × `Col = Code`; sel menampilkan lingkaran/persegi proporsional terhadap jumlah segmen + atribut `data-cell-key` agar klik UI membuka `X-02` Evidence Drill-Down!
- **`T4-09` Document Portrait / Code Sequence Strip:** memetakan `char_start..char_end` tiap segmen kode ke kisi `100` kotak (atau pita proporsional `0%..100%`) berwarna sesuai `qual_codes.color_hex` — bila tumpang tindih dua kode, dibagi vertikal separuh!
- **`T4-10` Mixed-Methods Joint Display Matrix:** menyandingkan statistik kuantitatif per kelompok/kode (`n`, `mean`, `median`, `IQR`, atau `avg citations`) dengan `2–3` kutipan kualitatif representatif (`excerpt_text` + ID dokumen) → ekspor SVG, PDF, HTML bersih, & `.xlsx`!

---

## 7. SPESIFIKASI TEKNIS `res-quality` (`X-01..X-07`, `X-09`, `X-11`, `X-12`)

### 7.1 `X-01` — Pre-Flight Data Health Check (*Data Doctor*)
Periksa & skor kesehatan (`0–100`):
- `% missing abstract`, `% missing DOI`, `% missing references`, `% missing year`, `% missing affiliations/countries`.
- Tahun tak masuk akal (`< 1600`, `== 0`, `> current_year + 1`, teks `"in press"` / `"early access"`).
- **Deteksi *Mojibake*:** pola klasik `Ã[€-¿]`, `â€[™“”–—]`, `Â `, `\u{FFFD}` (tawarkan tombol *"Auto-Repair UTF-8/CP1252"* di dry-run preview!).
- DOI duplikat dengan judul/tahun bertentangan.
- Homonim penulis ekstrem (1 nama penulis muncul di `> 15%` korpus atau rentang aktif `> 60 tahun`).
- Artikel berstatus **`is_retracted == 1`**.

### 7.2 `X-02` — Evidence Drill-Down
API generik `drill_down_evidence(query: EvidenceQuery) -> Vec<EvidenceItem>`:
- Mendukung sumber klik: `NetworkEdge(term_a, term_b)`, `Cluster(cluster_id)`, `RpysPeak(year)`, `CodeMatrixCell(row_key, code_id)`, `BurstTerm(term, start_year, end_year)`, `VenueBadge(issn_or_name)`.
- Mengembalikan daftar dokumen sumber + *highlighted match offsets* (`char_start`, `char_end`) terurut sitasi/tahun.

### 7.3 `X-03` — Local Venue Watchlist
- Impor CSV/JSON milik user (kolom `issn`, `eissn`, `title`, `category_badge`, `effective_year`, `note`).
- Normalisasi ISSN (`12345678` → `1234-5678`) dan judul lowercase alfanumerik.
- Tandai record yang cocok pada `res_papers` (status peringatan di Data Doctor, Screening, & Table-1).

### 7.4 `X-04` — Journal Submission Preflight & Colorblind Simulator
- **Preflight Checks:**
  - Preset lebar kolom jurnal: `Single Column (84 mm)`, `1.5 Column (130 mm)`, `Double Column (174 mm)`, `Full Page (180×240 mm)`, `Slide 16:9 (338×190 mm)`.
  - Parse atribut `font-size` & `viewBox` pada SVG keluaran → **peringatkan jika teks efektif saat diskalakan ke `width_mm` berukuran `< 6.0 pt`**!
  - Peringatkan bila PNG export DPI `< 300` (atau `< 600` untuk *line art*).
  - Peringatkan bila ada 2 warna klaster berbeda dengan jarak persepsi terlalu dekat ($\Delta E$ rendah) di mode buta warna!
- **Colorblind Simulator (`colorblind.rs` — transformasi piksel 3×3 Viénot 1999 linear-RGB pada buffer PNG `tiny-skia`!):**
  - Mode: `Normal`, **`Grayscale`** ($0.2126 R + 0.7152 G + 0.0722 B$), **`Protanopia`**, **`Deuteranopia`**, **`Tritanopia`**!
  - Lakukan **konversi sRGB → linear RGB → matriks 3×3 Viénot → clamp `[0, 1]` → linear RGB → sRGB** (akurasi warna fisik benar!).

### 7.5 `X-05` — Auto-Caption, Alt-Text & Methods Snippet (`EN` & `ID`)
Template deterministik berbasis data aktual (nol LLM!):
- Contoh *Caption*: *"Gambar X. Diagram alir PRISMA 2020 untuk proses seleksi studi (n awal = 1.248; duplikat dihapus = 312; disaring = 936; disertakan akhir = 28)."*
- Contoh *Methods Snippet*: *"Pemetaan dibuat menggunakan <NamaApp> v1.1.0 (seed = 42, counting = fractional, normalisasi = Association Strength, klaster = Leiden CPM res = 1.00, Modularity Q = 0.614) pada korpus yang ditarik tanggal YYYY-MM-DD..."*

### 7.6 `X-06` — Multi-Scenario Diff (`ARI` & `NMI`) & `X-07` — Sensitivity Sweep
- Implementasi eksak **`Adjusted Rand Index (ARI)`** ($\frac{\text{Index} - \text{Expected}}{\text{Max} - \text{Expected}}$ memakai kombinasi $\binom{n}{2}$) dan **`Normalized Mutual Information (NMI)`** (geometrik/aritmetik entropy: $\frac{2 I(U;V)}{H(U)+H(V)}$) untuk membandingkan 2 partisi klaster `analysis_snapshots`!
- **`X-07` Sweep:** jalankan grid parameter otomatis (`min_occ` / `resolution` / *drop top-1%*), simpan tiap hasil ke `analysis_snapshots(kind='sweep_run')`, kembalikan tabel stabilitas + **line chart SVG** (`Q` & `ARI` terhadap nilai parameter!).

### 7.7 `X-09` — KWIC Concordance & Bilingual ID ↔ EN Alias Helper
- **KWIC:** cari kata/frasa di judul/abstrak/catatan → potong `window` (`5..=12` kata kiri & kanan) per kemunculan, utamakan kata utuh UTF-8 aman.
- **Bilingual Alias Helper:** kelola pasangan `term_id ↔ term_en` (contoh: *pembelajaran mesin* ↔ *machine learning*, *kecerdasan buatan* ↔ *artificial intelligence*), sediakan tombol *Export to VOSviewer Thesaurus (`label\treplace by`)* sesuai pilihan arah `preferred = 'en' | 'id'`!

### 7.8 `X-11` — Statistical Assumption & Missing-Data Checker
- Per kolom numerik: `n_valid`, `n_missing`, `pct_missing`, `outliers_iqr_count` (`< Q1 - 1.5*IQR` atau `> Q3 + 1.5*IQR`), `outliers_z3_count`, `skewness`, `excess_kurtosis`.
- **Uji Normalitas:**
  - `3 <= n <= 5000`: **Shapiro-Wilk** (aproksimasi koefisien Royston AS R94 yang akurat!) → `W`, `p_value`.
  - `n > 5000`: **Lilliefors / Kolmogorov-Smirnov** (*D-stat* + aproksimasi *p-value*) + catatan jujur bahwa *pada sampel sangat besar p-value mudah signifikan sehingga Q-Q Plot / skewness wajib dilihat!*
- **Homogenitas Variansi (bila ada kolom grup):** **Brown-Forsythe / Levene test** berbasis median (`F-stat`, `p_value`).
- **Rekomendasi Otomatis Deterministik:** contoh `"Distribusi miring (skew = 2.41, Shapiro-Wilk p < 0.001) → pertimbangkan Spearman / Median + IQR daripada Pearson / Mean + SD."`

### 7.9 `X-12` — Undo/Redo Stack & Auto-Checkpoint Snapshot
- Gunakan **`VACUUM INTO '<checkpoint_path>'`** SQLite (aman saat mode WAL aktif tanpa mengunci pembaca!) untuk membuat salinan konsisten atomik sebelum setiap aksi massal (*dedup merge*, *bulk screening*, *thesaurus apply*, *mojibake repair*, *anonymize*, *delete dataset*).
- Retensi otomatis maks `5` checkpoint per proyek (hapus terlama agar disk tetap bersih!).
- Sediakan API `list_checkpoints`, `restore_checkpoint(id)`, `undo_last_command`, `redo_last_command` (untuk aksi in-session seperti screening/coding/chart recipe!).

---

## 8. SPESIFIKASI TEKNIS `res-export-xlsx` (`X-10`: `rust_xlsxwriter v0.106.0`)

- Hasilkan **1 workbook `.xlsx` rapi** (9 sheet, *freeze row 1*, *autofilter*, *auto column width* terbatas, header tebal berwarna slate netral, *conditional formatting* lembut untuk `is_retracted`, `oa_status`, `RoB High/Low`, `Betweenness`!):
  1. `Summary` — ringkasan korpus, tanggal, seed, parameter, peringatan *Data Doctor*!
  2. `Papers` — semua record (`title`, `doi`, `year`, `venue`, `citations`, `oa_status`, `is_retracted`, `screening_ta`, `screening_ft`, `reason`).
  3. `Authors` — produktivitas, sitasi, `h/g/m/e/hI,norm/AWCR`.
  4. `Sources` — jurnal, docs, cites, `Bradford Zone`, badge *Venue Watchlist*.
  5. `Countries` — ISO, docs, cites, `SCP`, `MCP`, `% MCP`.
  6. `Clusters` — ID klaster, ukuran, top terms, Callon Centrality/Density, kuadran.
  7. `SNA_Metrics` — `node`, `cluster`, `degree`, `strength`, `betweenness`, `closeness`, `pagerank`, `k_core`, `constraint`.
  8. `Dedup_Audit` — record digabung, skor kemiripan, alasan (`DOI`/`Title`).
  9. `PRISMA_&_Meta` — ringkasan PRISMA 2020 + hasil meta-analysis (`if present`).
- **Keamanan (`ADD-HC-10`):** semua string ditulis lewat **`write_string` literal** (tidak pernah `write_formula` dari input user!), dan semua angka murni ditulis sebagai `f64`/`i64` dengan `Format` (`0.000`, `0.0%`, `#,##0`) agar langsung bisa dihitung di Excel!
- Tambahan **`export_table1_html()` / `export_table1_tsv()`**: tabel deskriptif karakteristik studi bersih (`Study | Year | Country | Sample | Method | Quality`) siap tempel langsung ke MS Word / LibreOffice Writer!

---

## 9. SPESIFIKASI TEKNIS `res-cli` (`X-08`: `pipeline.toml` + Headless CLI)

```toml
# Contoh pipeline.toml (reproducible research recipe!)
schema_version = 1
project_title = "AI_Education_SLR_2026"
seed = 42

[inputs]
files = ["data/scopus.csv", "data/wos.txt", "data/pubmed.nbib"]
venue_watchlist = "data/sinta_doaj.csv"

[cleaning]
run_data_doctor = true
repair_mojibake = false
dedupe_fuzzy_threshold = 0.92
thesaurus = "data/thesaurus.txt"
stopwords_langs = ["en", "id"]

[analysis]
topic_model = "lda"
topics_k = 8
run_sensitivity_sweep = true
sweep_thresholds = [3, 4, 5, 7]

[exports]
out_dir = "outputs/"
formats = ["xlsx", "prisma_svg", "prisma_pdf", "report_md", "report_html", "repro_zip"]
preflight_width_mm = 174.0
png_dpi = 300
escape_csv_formulas = true
```

Subcommand wajib `res-cli`:
- `res-cli validate pipeline.toml` (cek skema & path aman tanpa modifikasi!)
- `res-cli run pipeline.toml [--out-dir ...]`
- `res-cli doctor <project.db> --out report.json`
- `res-cli chart <recipe.json> --out chart.svg [--dpi 300 --pdf]`
- `res-cli export-xlsx <project.db> --out workbook.xlsx`
- `res-cli prisma <project.db> --out prisma.svg`

---

## 10. KONTRAK API & UNIFFI TAMBAHAN (`docs/contracts/research-v1.1-*.md`)

`AGENT-RESEARCH` wajib menambahkan & membekukan (tag **`research-contract-v1.1.0`**):
- `docs/contracts/research-v1.1-api-spec.md` — seluruh method baru di `ResearchEngine` (`import_tabular_file`, `list_sheets`, `render_chart_recipe`, `list_chart_recipes`, `save_chart_recipe`, `run_data_doctor`, `apply_data_doctor_fix`, `drill_down_evidence`, `import_venue_watchlist`, `simulate_colorblind`, `run_journal_preflight`, `generate_caption_and_methods`, `compare_snapshots_diff`, `run_sensitivity_sweep`, `save_and_run_pipeline_toml`, `kwic_search`, `upsert_bilingual_alias`, `export_bilingual_thesaurus`, `check_statistical_assumptions`, `export_xlsx_workbook`, `export_table1`, `list_checkpoints`, `restore_checkpoint`, `render_qual_sunburst`, `render_code_matrix`, `render_document_portrait`, `render_joint_display`).
- `docs/contracts/research-v1.1-uniffi-contract.md` — subset mobile ringan untuk `libres_ffi.so` (**TANPA `readstat`!**).

---

## 11. BAGIAN B — `AGENT-UI`: LAYAR BARU DI WINDOWS (`windows/`) & ANDROID (`app-android/`)

### 11.1 Windows 100% Pure Rust (`windows/` — Prioritas Penuh!)
1. **Aktifkan feature `readstat`** pada dep `res-core` di `windows/Cargo.toml` (`res-core = { path = "../research/crates/res-core", features = ["readstat"] }`) agar user Windows bisa langsung membuka **`.dta` (Stata), `.sav` (SPSS), `.sas7bdat` (SAS), `.xlsx` (Excel), `.ods`, dan `.csv`**!
2. **Tambahkan 5 Layar/Panel Baru (tetap harmonis dengan `docs/design-system.md`, anti-AI-slop!):**
   - **`Chart Studio` (`T4-01..T4-06`):** drag-and-drop dataset tabular (pemilih sheet Excel!), dropdown pemetaan variabel (`X`, `Y`, `Color`, `Size`, `Facet`) menampilkan *variable label* Stata/SPSS!, pemilih tipe grafik (tab *Distribution / Relation / Ranking & Likert / Regression*), kontrol skala/palette/theme/`seed`, live preview SVG, panel **`Assumptions (X-11)`**, **`Preflight (X-04)`**, **`Colorblind Simulator (Normal / Gray / Prot / Deut / Trit)`**, dan tombol **`Copy Caption & Methods (X-05)`**!
   - **`QualViz & Mixed-Methods` (`T4-07..T4-10`):** switcher *Sunburst / Treemap*, *Code Matrix Browser* (klik sel → drawer `X-02` Evidence Drill-Down!), *Document Portrait Strip*, dan *Joint Display Matrix*!
   - **`Data Doctor & Watchlist` (`X-01`, `X-03`, `X-09`):** skor kesehatan korpus `0–100`, tombol *Preview & Repair Mojibake*, uploader CSV *Venue Watchlist* (DOAJ/SINTA/discontinued), tab **KWIC Concordance** + editor kamus **ID ↔ EN Alias**!
   - **`Compare & Robustness` (`X-06`, `X-07`):** pilih Snapshot A vs Snapshot B → kartu **`ARI` / `NMI`**, delta metrik, tampilan *side-by-side*; tab *Sensitivity Sweep* → grafik stabilitas parameter!
   - **`Pipeline & Exports` (`X-08`, `X-10`, `X-12`):** editor/preview `pipeline.toml` + tombol *Run Pipeline*, tombol **`Export Excel Workbook (.xlsx 9-sheet)`** & *Copy Table-1 (HTML/TSV)*, serta tombol **`Undo` / `Redo` (`Ctrl+Z` / `Ctrl+Shift+Z`)** & drawer **Checkpoints** di toolbar atas!
3. **Interaksi `X-02` Evidence Drill-Down** di *seluruh* layar yang sudah ada: klik edge/klaster/puncak RPYS → buka drawer kanan berisi daftar paper bukti & kutipan tersorot!
4. **Sertakan `res-cli.exe`** *(opsional bila CI cepat!)* di dalam paket `app-windows-x64-portable.zip` (atau sebagai artifact terpisah) agar peneliti bisa menjalankan `pipeline.toml` dari terminal!

### 11.2 Android `arm64-v8a` Companion (`app-android/` — Kotlin Compose M3E `1.5.0`)
*(Fokus layar sentuh ringan — **TANPA** `readstat` / `polars`!)*
- Import `.xlsx`/`.csv`/`.ods` via SAF untuk **preset chart preview** (`Histogram`, `Boxplot`, `Scatter`, `Likert`, `Correlation`) + **Colorblind Simulator** + **Preflight (`84 mm` / `174 mm`)**!
- **Data Doctor** summary card + badge *retracted/watchlist* + **KWIC** search cepat.
- **Evidence Drill-Down Bottom Sheet** saat mengetuk klaster/edge/sel Code Matrix.
- **Auto-Caption / Methods Snippet** sekali ketuk *Copy* / *Share*.
- **Export `.xlsx` Workbook** & **Table-1** melalui `FileProvider`!

---

## 12. BAGIAN C — `AGENT-CORE`: PENYESUAIAN MINIMAL (ZERO BREAKING CHANGES)

- **Tidak ada perombakan arsitektur** di `rust/`!
- Hanya pastikan format ekspor netral (`papers.json`, `network_snapshot.json` termasuk peta `node_id -> cluster_id` + parameter + seed) stabil dan terdokumentasi di `docs/contracts/core-api-spec.md`, sehingga `AGENT-RESEARCH` dapat mengimpornya untuk **`X-01` Data Doctor**, **`X-02` Evidence Drill-Down**, **`X-06` Diff ARI/NMI**, **`X-07` Sweep**, dan **`X-10` Excel 9-Sheet**!
- Layani Issue **`handoff:research-to-core`** bila ada 1–2 field kecil (mis. `issn` atau `raw_references` di ekspor paper) yang belum ikut diekspor.

---

## 13. PEMBARUAN GITHUB ACTIONS CI

1. **`ci-research.yml` (`ubuntu-latest`):**
   - Uji **default features** (`cargo test --workspace --locked`) **DAN** uji kompilasi feature **`readstat`** (`cargo test -p res-tabular --features readstat --locked`) + cek binary **`res-cli --help`**!
   - Jalankan `cargo-audit` (pantau `RUSTSEC-2026-0436` & `RUSTSEC-2026-0429`!).
   - Pastikan **nol** `workspace = true` di `research/crates/*`.
2. **`ci-research-ffi.yml` (`ubuntu-latest`):**
   - Build **`res-ffi` TANPA feature `readstat`** untuk `aarch64-linux-android` + assert ELF **16 KB (`0x4000`)** → pastikan ukuran `libres_ffi.so` tetap ramping!
3. **`ci-windows.yml` (`windows-latest`):**
   - Build `windows/` **dengan** feature `readstat` aktif (uji di `windows-latest` apakah waktu build & ukuran EXE sehat; bila `polars` membuat compile terlalu lama/timeout di runner gratis, dokumentasikan di ADR-0105 dan jadikan `readstat` optional build flag!).
   - Tambah smoke test `--self-check` yang mencakup `ggplot-rs` mini SVG + `rust_xlsxwriter` mini `.xlsx`!
4. **`ci-android-arm64.yml`:** tetap `arm64-v8a` ONLY + 16 KB check + pastikan **tidak ada** simbol `polars` yang menyusup ke APK!

---

## 14. MATRIKS PENGUJIAN WAJIB & MILESTONE (`v1.1`)

### Pengujian Kunci Wajib
- **`res-tabular`:** `.xlsx` multi-sheet, `.ods`, `.csv` delimiter `;` + BOM, `.dta`/`.sav` (value labels + missing `.`/`.a` teruji dengan fixture sintetis atau round-trip!), `.xls` guard > 50 MiB ditolak!
- **`res-studio`:** semua jenis grafik (`raincloud`, `likert`, `corr_heatmap`, `loess`, `facet_wrap`, `dumbbell`, `slopegraph`, `ridgeline`, `qq`, `ecdf`, `coeff_plot`) menghasilkan SVG XML valid non-kosong & deterministik (`seed` sama = output identik!).
- **`res-qualviz`:** Sunburst/Treemap kontras warna valid, Code Matrix cell count == sum segmen, Document Portrait karakter UTF-8 multibahasa (ID/AR/JP) bebas panic, Joint Display Matrix!
- **`res-quality`:** Data Doctor mendeteksi mojibake/tahun `2099`/retracted/DOI konflik; Colorblind matrices akurat (`Grayscale` R=G=B, putih tetap putih, hitam tetap hitam!); Preflight menangkap font `< 6 pt` & DPI `< 300`; **`ARI` identik == `1.0`, acak ≈ `0.0`, `NMI` ∈ `[0, 1]`**; Shapiro-Wilk/Levene cocok terhadap nilai rujukan statistik!
- **`res-export-xlsx`:** hasil `.xlsx` adalah ZIP valid dengan tepat 9 sheet, header freeze, tidak ada formula `=` dari input jahat (string `"=cmd|..."` tersimpan sebagai tipe string literal!).
- **`res-cli`:** `validate` menolak `../` pada `out_dir`, `run` menghasilkan seluruh output deklaratif di tempdir secara deterministik!
- **`X-12`:** checkpoint `VACUUM INTO` memulihkan DB utuh setelah simulasi bulk delete!

### Urutan Milestone
1. **R1 (`AGENT-RESEARCH`):** Step 0 verbatim → `V002__studio_and_extras.sql` + `res-tabular` (`calamine` + optional `readstat`) + `res-studio` (`ggplot-rs` + extensions) → CI hijau.
2. **R2 (`AGENT-RESEARCH`):** `res-qualviz` (`T4-07..10`) + `res-quality` (`X-01..07`, `X-09`, `X-11`, `X-12`) + `res-export-xlsx` (`X-10`) + `res-cli` (`X-08`) → **tag `research-contract-v1.1.0`** → **`research-ready-v1.1.0`**.
3. **U1 (`AGENT-UI`):** Integrasi **`Chart Studio`**, **`QualViz`**, **`Data Doctor / Watchlist / KWIC`**, **`Compare / Sweep`**, **`Pipeline / Excel .xlsx / Table-1 / Undo Checkpoints`**, & **`Evidence Drill-Down`** di Windows (`readstat` aktif!) + companion ringan Android (`readstat` off!) → tag **`ui-windows-ready-v1.1.0`** & **`ui-android-ready-v1.1.0`** → rilis **`v1.1.0`**!

**ATURAN PENUTUP:** Laporkan bukti nyata Run ID GitHub Actions hijau, ukuran biner Windows EXE/ZIP (+ status `readstat`), ukuran APK Android `arm64-v8a` + `llvm-readelf` 16 KB, hasil `cargo-audit` (`RUSTSEC-2026-0436` & `0429`!), dan status jujur seluruh kode **`T4-01..T4-10`** serta **`X-01..X-12`**!