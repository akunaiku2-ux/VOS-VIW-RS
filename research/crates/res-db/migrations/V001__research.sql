-- ============================================================================
-- V001__research.sql — Academic Extensions Ledger (Tier 1, Tier 2 & Tier 3)
-- Target: SQLite >= 3.54.1 (rusqlite >= 0.43.0 bundled)
-- ============================================================================

CREATE TABLE IF NOT EXISTS schema_migrations (
    version         INTEGER PRIMARY KEY,
    name            TEXT    NOT NULL,
    checksum_sha256 TEXT    NOT NULL,
    applied_at_ms   INTEGER NOT NULL
) STRICT;

-- 1. Proyek riset lokal (dapat mengimpor ID/snapshot dari bibsna-core secara netral)
CREATE TABLE IF NOT EXISTS res_projects (
    id              TEXT    PRIMARY KEY,
    title           TEXT    NOT NULL,
    external_ref_id TEXT,                                 -- opsional ID proyek di AGENT-CORE
    description     TEXT,
    created_at_ms   INTEGER NOT NULL,
    updated_at_ms   INTEGER NOT NULL
) STRICT;

-- 2. Korpus paper proyek (cermin netral agar research/ bisa bekerja 100% mandiri!)
CREATE TABLE IF NOT EXISTS res_papers (
    id                  TEXT    PRIMARY KEY,
    project_id          TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    doi                 TEXT,
    openalex_id         TEXT,
    pmid                TEXT,
    source_db           TEXT    NOT NULL,                 -- 'scopus'|'wos'|'openalex'|'pubmed'|'dimensions'|'lens'|'ris'|'bibtex'|'manual'
    title               TEXT    NOT NULL,
    abstract_text       TEXT,
    authors_json        TEXT    NOT NULL DEFAULT '[]',    -- array {name, orcid, affiliation, country_iso}
    year                INTEGER,
    pub_date            TEXT,
    venue               TEXT,
    volume              TEXT,
    issue               TEXT,
    pages               TEXT,
    keywords_json       TEXT    NOT NULL DEFAULT '[]',
    references_json     TEXT    NOT NULL DEFAULT '[]',    -- list DOI/ID/raw ref
    cited_by_count      INTEGER NOT NULL DEFAULT 0,
    language            TEXT,
    doc_type            TEXT,
    -- Enrichment T3-14
    oa_status           TEXT    CHECK (oa_status IN ('gold','green','hybrid','bronze','closed','unknown')) DEFAULT 'unknown',
    oa_url              TEXT,
    is_retracted        INTEGER NOT NULL DEFAULT 0 CHECK (is_retracted IN (0, 1)),
    retraction_note     TEXT,
    funders_json        TEXT    NOT NULL DEFAULT '[]',
    is_duplicate_of     TEXT    REFERENCES res_papers(id) ON DELETE SET NULL,
    imported_at_ms      INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_res_papers_proj ON res_papers(project_id);
CREATE INDEX IF NOT EXISTS idx_res_papers_doi ON res_papers(project_id, doi);
CREATE INDEX IF NOT EXISTS idx_res_papers_year ON res_papers(project_id, year);

-- 3. Tier 1: Seed monitoring & local alert tracker (T1-08)
CREATE TABLE IF NOT EXISTS watched_seeds (
    id                  TEXT    PRIMARY KEY,
    project_id          TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    kind                TEXT    NOT NULL CHECK (kind IN ('paper', 'author', 'query_oql')),
    identifier          TEXT    NOT NULL,                 -- DOI / OpenAlex ID / OQL
    label               TEXT    NOT NULL,
    last_known_count    INTEGER NOT NULL DEFAULT 0,
    last_checked_at_ms  INTEGER,
    last_error          TEXT,
    created_at_ms       INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS watched_alerts (
    id                  TEXT    PRIMARY KEY,
    watch_id            TEXT    NOT NULL REFERENCES watched_seeds(id) ON DELETE CASCADE,
    new_openalex_id     TEXT    NOT NULL,
    title               TEXT    NOT NULL,
    pub_date            TEXT,
    authors_summary     TEXT,
    is_read             INTEGER NOT NULL DEFAULT 0 CHECK (is_read IN (0, 1)),
    detected_at_ms      INTEGER NOT NULL,
    UNIQUE (watch_id, new_openalex_id)
) STRICT;

-- 4. Tier 2: Exclusion Taxonomy (T2-02)
CREATE TABLE IF NOT EXISTS exclusion_reasons (
    id          TEXT    PRIMARY KEY,
    project_id  TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    stage       TEXT    NOT NULL CHECK (stage IN ('title_abstract', 'full_text', 'both')),
    code        TEXT    NOT NULL,
    label       TEXT    NOT NULL,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    UNIQUE (project_id, stage, code)
) STRICT;

-- 5. Tier 2: Keyword highlight rules (T2-01)
CREATE TABLE IF NOT EXISTS screening_highlights (
    id          TEXT    PRIMARY KEY,
    project_id  TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    polarity    TEXT    NOT NULL CHECK (polarity IN ('include', 'exclude')),
    term        TEXT    NOT NULL,
    is_regex    INTEGER NOT NULL DEFAULT 0 CHECK (is_regex IN (0, 1)),
    UNIQUE (project_id, polarity, term)
) STRICT;

-- 6. Tier 2: Multi-reviewer & Screening decisions (T2-01, T2-04, T2-05)
CREATE TABLE IF NOT EXISTS screening_decisions (
    project_id          TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    paper_id            TEXT    NOT NULL REFERENCES res_papers(id) ON DELETE CASCADE,
    reviewer_id         TEXT    NOT NULL DEFAULT 'primary',
    stage               TEXT    NOT NULL CHECK (stage IN ('title_abstract', 'full_text')),
    decision            TEXT    NOT NULL CHECK (decision IN ('unscreened', 'include', 'maybe', 'exclude', 'not_retrieved')),
    reason_code         TEXT,
    note                TEXT,
    active_score        REAL,                             -- skor ranking T2-03 Active Learning
    decided_at_ms       INTEGER NOT NULL,
    PRIMARY KEY (project_id, paper_id, reviewer_id, stage)
) STRICT;

CREATE TABLE IF NOT EXISTS screening_audit_log (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    paper_id        TEXT    NOT NULL,
    reviewer_id     TEXT    NOT NULL,
    stage           TEXT    NOT NULL,
    old_decision    TEXT,
    new_decision    TEXT    NOT NULL,
    reason_code     TEXT,
    note            TEXT,
    changed_at_ms   INTEGER NOT NULL
) STRICT;

-- 7. Tier 2: PRISMA 2020 manual/auto extra counts (T2-06)
CREATE TABLE IF NOT EXISTS prisma_overrides (
    project_id                  TEXT    PRIMARY KEY REFERENCES res_projects(id) ON DELETE CASCADE,
    other_sources_json          TEXT    NOT NULL DEFAULT '{}', -- { "registers": 0, "websites": 0, "citation_searching": 0 }
    removed_automation_count    INTEGER NOT NULL DEFAULT 0,
    removed_other_count         INTEGER NOT NULL DEFAULT 0,
    reports_sought_override     INTEGER,
    reports_not_retrieved_note  TEXT
) STRICT;

-- 8. Tier 2: Structured Data Extraction Matrix (T2-08)
CREATE TABLE IF NOT EXISTS extraction_schema (
    id          TEXT    PRIMARY KEY,
    project_id  TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    field_key   TEXT    NOT NULL,
    label       TEXT    NOT NULL,
    field_type  TEXT    NOT NULL CHECK (field_type IN ('text', 'number', 'date', 'single_select', 'multi_select', 'bool')),
    options_json TEXT   NOT NULL DEFAULT '[]',
    sort_order  INTEGER NOT NULL DEFAULT 0,
    UNIQUE (project_id, field_key)
) STRICT;

CREATE TABLE IF NOT EXISTS extraction_values (
    project_id  TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    paper_id    TEXT    NOT NULL REFERENCES res_papers(id) ON DELETE CASCADE,
    field_key   TEXT    NOT NULL,
    value_json  TEXT    NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    PRIMARY KEY (project_id, paper_id, field_key)
) STRICT;

-- 9. Tier 2: Quality Appraisal / Risk of Bias (T2-09)
CREATE TABLE IF NOT EXISTS appraisal_assessments (
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    paper_id        TEXT    NOT NULL REFERENCES res_papers(id) ON DELETE CASCADE,
    instrument      TEXT    NOT NULL CHECK (instrument IN ('rob2', 'robins_i', 'casp', 'jbi', 'custom')),
    domains_json    TEXT    NOT NULL,                     -- [{domain_id, label, judgement, rationale}]
    overall_judgement TEXT  NOT NULL,
    updated_at_ms   INTEGER NOT NULL,
    PRIMARY KEY (project_id, paper_id, instrument)
) STRICT;

-- 10. Tier 3: Meta-Analysis Datasets (T3-09, T3-10)
CREATE TABLE IF NOT EXISTS meta_datasets (
    id              TEXT    PRIMARY KEY,
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    name            TEXT    NOT NULL,
    effect_measure  TEXT    NOT NULL CHECK (effect_measure IN ('md', 'smd_hedges_g', 'or', 'rr', 'corr_r')),
    model_kind      TEXT    NOT NULL CHECK (model_kind IN ('fixed_iv', 'fixed_mh', 'random_dl', 'random_reml')),
    studies_json    TEXT    NOT NULL,                     -- array baris studi + subgroup label + paper_id opsional
    updated_at_ms   INTEGER NOT NULL
) STRICT;

-- 11. Tier 3: Qualitative Text Coding & Memoing (T3-12)
CREATE TABLE IF NOT EXISTS qual_codes (
    id          TEXT    PRIMARY KEY,
    project_id  TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    parent_id   TEXT    REFERENCES qual_codes(id) ON DELETE SET NULL,
    name        TEXT    NOT NULL,
    color_hex   TEXT    NOT NULL,
    description TEXT,
    memo        TEXT,
    UNIQUE (project_id, parent_id, name)
) STRICT;

CREATE TABLE IF NOT EXISTS qual_segments (
    id              TEXT    PRIMARY KEY,
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    paper_id        TEXT    NOT NULL REFERENCES res_papers(id) ON DELETE CASCADE,
    code_id         TEXT    NOT NULL REFERENCES qual_codes(id) ON DELETE CASCADE,
    source_field    TEXT    NOT NULL CHECK (source_field IN ('title', 'abstract', 'note')),
    char_start      INTEGER NOT NULL,                     -- indeks karakter Unicode (BUKAN byte raw!)
    char_end        INTEGER NOT NULL,
    excerpt_text    TEXT    NOT NULL,
    memo            TEXT,
    created_at_ms   INTEGER NOT NULL
) STRICT;

-- 12. Tier 3: Author Disambiguation & Affiliation Canonical Maps (T3-16)
CREATE TABLE IF NOT EXISTS disambiguation_rules (
    id              TEXT    PRIMARY KEY,
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    kind            TEXT    NOT NULL CHECK (kind IN ('author', 'affiliation')),
    canonical_name  TEXT    NOT NULL,
    orcid           TEXT,
    variants_json   TEXT    NOT NULL,                     -- array string variasi yang digabung
    approved        INTEGER NOT NULL DEFAULT 0 CHECK (approved IN (0, 1)),
    updated_at_ms   INTEGER NOT NULL
) STRICT;

-- 13. Saved Search Strings & Topic Model Cache
CREATE TABLE IF NOT EXISTS saved_search_queries (
    id              TEXT    PRIMARY KEY,
    project_id      TEXT    NOT NULL REFERENCES res_projects(id) ON DELETE CASCADE,
    label           TEXT    NOT NULL,
    source_query    TEXT    NOT NULL,
    translations_json TEXT  NOT NULL,
    created_at_ms   INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS res_cache_kv (
    key             TEXT    PRIMARY KEY,
    value_json      TEXT    NOT NULL,
    expires_at_ms   INTEGER
) STRICT;
