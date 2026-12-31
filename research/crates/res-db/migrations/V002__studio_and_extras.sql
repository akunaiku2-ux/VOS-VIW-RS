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
