//! X-08 — headless reproducible-pipeline CLI (`pipeline.toml`).
//!
//! Subcommands (v1.1 spec §9):
//! - `res-cli validate pipeline.toml` — schema + path-safety check, no writes.
//! - `res-cli run pipeline.toml [--out-dir DIR] [--date YYYY-MM-DD]` — import
//!   tabular inputs into a fresh SQLite project, apply cleaning (Data
//!   Doctor, optional mojibake repair, DOI + fuzzy-title dedupe, thesaurus,
//!   venue watchlist), run the topic model and optional sensitivity sweep,
//!   then emit the requested exports (xlsx / prisma svg+pdf / report md+html
//!   / reproducibility zip).
//! - `res-cli doctor <project.db> [--out report.json] [--project ID] [--year YYYY]`
//! - `res-cli chart <recipe.json> [--data FILE] [--sheet NAME] --out chart.svg [--dpi N] [--pdf]`
//! - `res-cli export-xlsx <project.db> --out workbook.xlsx [--project ID] [--seed N] [--date DATE]`
//! - `res-cli prisma <project.db> --out prisma.svg [--project ID]`
//!
//! Determinism: the pipeline `seed` is mandatory and threaded into every
//! engine; report dates come from `--date` or the current UTC date (the CLI
//! is an operator tool, so reading the clock here is intentional — engine
//! facades themselves stay clock-free).
//!
//! Input formats for `run`: tabular files readable by `res-tabular`
//! (CSV / TSV / XLSX / XLS / XLSB / ODS). Columns are mapped by
//! case-insensitive header substrings (`title`, `doi`, `year`, `venue` /
//! `journal` / `source`, `abstract`, `author`, `citation`, `keyword`).
//! `escape_csv_formulas` is validated and honoured by the spreadsheet-bound
//! exporters (workbook cells are literal strings; TSV helpers escape), the
//! database itself always stores values verbatim.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Errors produced by the CLI layer.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// Filesystem failure while reading inputs or writing outputs.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// `pipeline.toml` could not be parsed.
    #[error("pipeline parse error: {0}")]
    Toml(#[from] toml::de::Error),
    /// `serde_json` failure (recipe editing, JSON reports).
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    /// SQLite failure through the CLI's own connection.
    #[error("sqlite error: {0}")]
    Rusqlite(#[from] rusqlite::Error),
    /// Store layer failure.
    #[error(transparent)]
    Db(#[from] res_db::DbError),
    /// Engine facade failure.
    #[error(transparent)]
    Core(#[from] res_core::CoreError),
    /// Shared-model failure.
    #[error(transparent)]
    Model(#[from] res_model::ModelError),
    /// Tabular import failure.
    #[error(transparent)]
    Tabular(#[from] res_tabular::TabularError),
    /// Quality-gate failure (doctor / watchlist / sweep).
    #[error(transparent)]
    Quality(#[from] res_quality::QualityError),
    /// Discovery failure (TF-IDF / k-means sweep).
    #[error(transparent)]
    Discovery(#[from] res_discovery::DiscoveryError),
    /// SVG/PDF rendering failure.
    #[error(transparent)]
    Svg(#[from] res_svg::SvgError),
    /// Invalid pipeline config or CLI input values.
    #[error("invalid config: {0}")]
    Config(String),
    /// Malformed command line.
    #[error("usage error: {0}")]
    Usage(String),
}

/// Convenience alias for CLI results.
pub type CliResult<T> = Result<T, CliError>;

/// Export formats understood by `pipeline.toml` `[exports] formats`.
pub const KNOWN_FORMATS: [&str; 6] = [
    "xlsx",
    "prisma_svg",
    "prisma_pdf",
    "report_md",
    "report_html",
    "repro_zip",
];

const SUPPORTED_SCHEMA_VERSION: u32 = 1;
/// Fuzzy dedupe is O(n^2); above this canonical-paper count it is skipped
/// (with a note in the run report) instead of running for hours.
const MAX_FUZZY_PAPERS: usize = 5_000;
/// Topic-model iterations used by `run` (deterministic given the seed).
const TOPIC_ITERATIONS: usize = 100;
const TOPIC_TERMS: usize = 10;

// ---------------------------------------------------------------------------
// pipeline.toml schema (spec §9)
// ---------------------------------------------------------------------------

/// Root `pipeline.toml` document.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct PipelineConfig {
    /// Schema version; only `1` is supported.
    pub schema_version: u32,
    /// Project title; doubles as the project id and output file stem.
    pub project_title: String,
    /// Mandatory explicit RNG / analysis seed.
    pub seed: u64,
    /// Input file declarations.
    #[serde(default)]
    pub inputs: Inputs,
    /// Cleaning toggles.
    #[serde(default)]
    pub cleaning: Cleaning,
    /// Analysis settings.
    #[serde(default)]
    pub analysis: Analysis,
    /// Export settings.
    #[serde(default)]
    pub exports: Exports,
}

/// `[inputs]` section.
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
pub struct Inputs {
    /// Tabular source files (relative, escape-free paths).
    #[serde(default)]
    pub files: Vec<String>,
    /// Optional venue-watchlist CSV (relative path).
    #[serde(default)]
    pub venue_watchlist: Option<String>,
}

/// `[cleaning]` section.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Cleaning {
    /// Run the Data Doctor and surface warnings in exports.
    #[serde(default)]
    pub run_data_doctor: bool,
    /// Repair mojibake-corrupted stored titles/abstracts.
    #[serde(default)]
    pub repair_mojibake: bool,
    /// Title-token Jaccard threshold for fuzzy dedupe (`0.0..=1.0`).
    #[serde(default = "default_threshold")]
    pub dedupe_fuzzy_threshold: f64,
    /// Optional thesaurus file (`label<TAB>replace by` per line).
    #[serde(default)]
    pub thesaurus: Option<String>,
    /// Stopword languages for the sweep tokenizer (`en`, `id`).
    #[serde(default)]
    pub stopwords_langs: Vec<String>,
}

impl Default for Cleaning {
    fn default() -> Self {
        Self {
            run_data_doctor: false,
            repair_mojibake: false,
            dedupe_fuzzy_threshold: default_threshold(),
            thesaurus: None,
            stopwords_langs: Vec::new(),
        }
    }
}

fn default_threshold() -> f64 {
    0.92
}

/// `[analysis]` section.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Analysis {
    /// Topic model engine: `lda` or `nmf`.
    #[serde(default = "default_topic_model")]
    pub topic_model: String,
    /// Number of topics `K`.
    #[serde(default = "default_topics_k")]
    pub topics_k: usize,
    /// Run the K sensitivity sweep after the topic model.
    #[serde(default)]
    pub run_sensitivity_sweep: bool,
    /// Cluster counts `K` to sweep.
    #[serde(default)]
    pub sweep_thresholds: Vec<usize>,
}

impl Default for Analysis {
    fn default() -> Self {
        Self {
            topic_model: default_topic_model(),
            topics_k: default_topics_k(),
            run_sensitivity_sweep: false,
            sweep_thresholds: Vec::new(),
        }
    }
}

fn default_topic_model() -> String {
    "lda".to_string()
}

fn default_topics_k() -> usize {
    8
}

/// `[exports]` section.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Exports {
    /// Output directory (relative path, created on `run`).
    #[serde(default = "default_out_dir")]
    pub out_dir: String,
    /// Requested export formats (subset of [`KNOWN_FORMATS`]).
    #[serde(default)]
    pub formats: Vec<String>,
    /// Journal column width used by preflight-aware exports (mm).
    #[serde(default)]
    pub preflight_width_mm: f64,
    /// Rasterisation DPI recorded for figure exports.
    #[serde(default)]
    pub png_dpi: u32,
    /// Escape spreadsheet-formula prefixes in text exports.
    #[serde(default)]
    pub escape_csv_formulas: bool,
}

impl Default for Exports {
    fn default() -> Self {
        Self {
            out_dir: default_out_dir(),
            formats: Vec::new(),
            preflight_width_mm: 0.0,
            png_dpi: 0,
            escape_csv_formulas: false,
        }
    }
}

fn default_out_dir() -> String {
    "outputs".to_string()
}

/// A pipeline path is safe when it is relative and contains no `..`
/// component, so joining it under the pipeline directory cannot escape.
pub fn is_safe_relative_path(path: &str) -> bool {
    if path.trim().is_empty() {
        return false;
    }
    let parsed = Path::new(path);
    if parsed.is_absolute() {
        return false;
    }
    parsed.components().all(|c| match c {
        Component::ParentDir | Component::RootDir | Component::Prefix(_) => false,
        Component::Normal(_) | Component::CurDir => true,
    })
}

fn invalid(message: impl Into<String>) -> CliError {
    CliError::Config(message.into())
}

/// Validate a parsed pipeline config (schema version, ranges, safe paths).
/// Pure: touches no filesystem.
pub fn validate_config(cfg: &PipelineConfig) -> CliResult<()> {
    if cfg.schema_version != SUPPORTED_SCHEMA_VERSION {
        return Err(invalid(format!(
            "unsupported schema_version {} (expected {SUPPORTED_SCHEMA_VERSION})",
            cfg.schema_version
        )));
    }
    let title = cfg.project_title.trim();
    if title.is_empty()
        || title.len() > 64
        || !title
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(invalid(
            "project_title must be 1..=64 chars of [A-Za-z0-9_-] (it is also the project id)",
        ));
    }
    if cfg.inputs.files.is_empty() {
        return Err(invalid("inputs.files must list at least one file"));
    }
    for file in &cfg.inputs.files {
        if !is_safe_relative_path(file) {
            return Err(invalid(format!(
                "input path {file:?} must be relative and contain no '..'"
            )));
        }
    }
    if let Some(watchlist) = &cfg.inputs.venue_watchlist
        && !is_safe_relative_path(watchlist)
    {
        return Err(invalid(format!(
            "venue_watchlist path {watchlist:?} must be relative and contain no '..'"
        )));
    }
    if let Some(thesaurus) = &cfg.cleaning.thesaurus
        && !is_safe_relative_path(thesaurus)
    {
        return Err(invalid(format!(
            "thesaurus path {thesaurus:?} must be relative and contain no '..'"
        )));
    }
    if !(0.0..=1.0).contains(&cfg.cleaning.dedupe_fuzzy_threshold) {
        return Err(invalid(format!(
            "dedupe_fuzzy_threshold {} is outside 0.0..=1.0",
            cfg.cleaning.dedupe_fuzzy_threshold
        )));
    }
    for lang in &cfg.cleaning.stopwords_langs {
        if lang != "en" && lang != "id" {
            return Err(invalid(format!(
                "stopwords_langs entry {lang:?} is not supported (expected 'en' or 'id')"
            )));
        }
    }
    let model = cfg.analysis.topic_model.to_lowercase();
    if model != "lda" && model != "nmf" {
        return Err(invalid(format!(
            "analysis.topic_model {:?} is not supported (expected 'lda' or 'nmf')",
            cfg.analysis.topic_model
        )));
    }
    if cfg.analysis.topics_k == 0 {
        return Err(invalid("analysis.topics_k must be >= 1"));
    }
    if cfg.analysis.run_sensitivity_sweep {
        if cfg.analysis.sweep_thresholds.is_empty() {
            return Err(invalid(
                "analysis.sweep_thresholds must be non-empty when run_sensitivity_sweep is true",
            ));
        }
        if cfg.analysis.sweep_thresholds.contains(&0) {
            return Err(invalid("analysis.sweep_thresholds entries must be >= 1"));
        }
    }
    if !is_safe_relative_path(&cfg.exports.out_dir) {
        return Err(invalid(format!(
            "exports.out_dir {:?} must be relative and contain no '..'",
            cfg.exports.out_dir
        )));
    }
    for format in &cfg.exports.formats {
        if !KNOWN_FORMATS.contains(&format.as_str()) {
            return Err(invalid(format!(
                "exports.formats entry {format:?} is unknown (expected one of {})",
                KNOWN_FORMATS.join(", ")
            )));
        }
    }
    if cfg.exports.preflight_width_mm <= 0.0 || !cfg.exports.preflight_width_mm.is_finite() {
        return Err(invalid(
            "exports.preflight_width_mm must be a positive finite number",
        ));
    }
    if cfg.exports.png_dpi == 0 || cfg.exports.png_dpi > 2400 {
        return Err(invalid("exports.png_dpi must be within 1..=2400"));
    }
    Ok(())
}

/// Parse and validate a `pipeline.toml` file; returns the config and the
/// directory the pipeline file lives in (base for relative paths).
pub fn load_config(path: &Path) -> CliResult<(PipelineConfig, PathBuf)> {
    let text = std::fs::read_to_string(path)?;
    let cfg: PipelineConfig = toml::from_str(&text)?;
    validate_config(&cfg)?;
    let base = path
        .parent()
        .map(Path::to_path_buf)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| PathBuf::from("."));
    Ok((cfg, base))
}

// ---------------------------------------------------------------------------
// small shared helpers
// ---------------------------------------------------------------------------

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Civil date (proleptic Gregorian) from days since 1970-01-01
/// (Howard Hinnant's algorithm); used for `--date` defaults.
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

/// Today in UTC as `YYYY-MM-DD` (CLI operator clock).
pub fn utc_today() -> String {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Year extracted from a `YYYY-MM-DD...` date text, when plausible.
fn year_of_date(date: &str) -> Option<i64> {
    date.get(..4)
        .and_then(|prefix| prefix.parse::<i64>().ok())
        .filter(|year| (1900..=2100).contains(year))
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

fn discover_project(conn: &rusqlite::Connection, requested: Option<&str>) -> CliResult<String> {
    let mut stmt = conn.prepare("SELECT id FROM res_projects ORDER BY id")?;
    let ids: Vec<String> = stmt
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    match requested {
        Some(id) => {
            if ids.iter().any(|existing| existing == id) {
                Ok(id.to_string())
            } else {
                Err(invalid(format!(
                    "project {id:?} not found (available: {})",
                    ids.join(", ")
                )))
            }
        }
        None if ids.len() == 1 => Ok(ids.into_iter().next().expect("len checked")),
        None if ids.is_empty() => Err(invalid("database contains no project")),
        None => Err(invalid(format!(
            "database holds several projects ({}); pass --project",
            ids.join(", ")
        ))),
    }
}

fn open_database(path: &Path) -> CliResult<res_db::SqliteConnection> {
    let mut conn = res_db::SqliteConnection::open(path)?;
    res_db::migrate(&mut conn, now_ms())?;
    Ok(conn)
}

/// Minimal author view parsed from stored `authors_json`.
struct StoredAuthor {
    name: String,
    has_affiliation: bool,
    country_iso: Option<String>,
}

fn parse_authors(authors_json: &str) -> Vec<StoredAuthor> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(authors_json) else {
        return Vec::new();
    };
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            Some(StoredAuthor {
                name,
                has_affiliation: item
                    .get("affiliation")
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| !s.trim().is_empty()),
                country_iso: item
                    .get("country_iso")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
            })
        })
        .collect()
}

/// Load Data-Doctor input rows for one project straight from the store.
fn load_health_papers(
    conn: &rusqlite::Connection,
    project_id: &str,
) -> CliResult<Vec<res_quality::doctor::HealthPaper>> {
    let mut stmt = conn.prepare(
        "SELECT id, title, doi, year, abstract_text, references_json, authors_json, \
         is_retracted FROM res_papers WHERE project_id = ?1 ORDER BY id",
    )?;
    let rows = stmt.query_map(rusqlite::params![project_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, Option<i64>>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, i64>(7)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, title, doi, year, abstract_text, references_json, authors_json, retracted) = row?;
        let authors = parse_authors(&authors_json);
        let has_references = serde_json::from_str::<serde_json::Value>(&references_json)
            .ok()
            .and_then(|v| v.as_array().map(|items| !items.is_empty()))
            .unwrap_or(false);
        out.push(res_quality::doctor::HealthPaper {
            id,
            title,
            doi,
            year_raw: year.map(|y| y.to_string()),
            has_abstract: abstract_text
                .as_deref()
                .is_some_and(|text| !text.trim().is_empty()),
            has_references,
            has_affiliations: authors.iter().any(|a| a.has_affiliation),
            has_countries: authors.iter().any(|a| a.country_iso.is_some()),
            is_retracted: retracted != 0,
            authors: authors.into_iter().map(|a| a.name).collect(),
        });
    }
    Ok(out)
}

fn doctor_warnings(report: &res_quality::doctor::HealthReport) -> Vec<String> {
    let mut lines = vec![format!(
        "Data Doctor score {}/100 over {} papers",
        report.score, report.total
    )];
    for finding in &report.findings {
        lines.push(format!(
            "{}: {} papers (sample: {})",
            finding.kind,
            finding.count,
            finding.sample_ids.join(", ")
        ));
    }
    lines
}

// ---------------------------------------------------------------------------
// PRISMA flow chart (standalone renderer for the `prisma` subcommand)
// ---------------------------------------------------------------------------

/// PRISMA 2020 counts assembled from the store.
#[derive(Debug, Clone, PartialEq)]
pub struct PrismaCounts {
    /// Records identified (stored, duplicates included).
    pub identified: i64,
    /// Duplicate records removed.
    pub duplicates: i64,
    /// Records screened at title/abstract.
    pub screened: i64,
    /// Excluded at title/abstract.
    pub ta_excluded: i64,
    /// Reports sought for retrieval.
    pub sought: i64,
    /// Reports not retrieved at full text.
    pub not_retrieved: i64,
    /// Full-text exclusions by reason code.
    pub ft_reasons: Vec<(String, i64)>,
    /// Studies included.
    pub included: i64,
}

fn load_prisma_counts(conn: &rusqlite::Connection, project_id: &str) -> CliResult<PrismaCounts> {
    let identified = res_db::papers::count_papers(conn, project_id)?;
    let duplicates = res_db::papers::duplicate_count(conn, project_id)?;
    let prisma = res_db::papers::prisma_screening_counts(conn, project_id)?;
    Ok(PrismaCounts {
        identified,
        duplicates,
        screened: (identified - duplicates).max(0),
        ta_excluded: prisma.ta_excluded,
        sought: prisma.ta_included,
        not_retrieved: prisma.ft_not_retrieved,
        ft_reasons: prisma.ft_excluded_reasons,
        included: prisma.ft_included,
    })
}

fn svg_box(x: f64, y: f64, w: f64, h: f64, text: &str, fill: &str) -> String {
    format!(
        "<rect x=\"{x:.0}\" y=\"{y:.0}\" width=\"{w:.0}\" height=\"{h:.0}\" rx=\"6\" \
         fill=\"{fill}\" stroke=\"#475569\" stroke-width=\"1\"/>\
         <text x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"middle\" font-size=\"13\" \
         fill=\"#1e293b\">{}</text>",
        x + w / 2.0,
        y + h / 2.0 + 4.5,
        xml_escape(text)
    )
}

/// Render a compact vertical PRISMA 2020 flow diagram as SVG.
pub fn prisma_svg(title: &str, counts: &PrismaCounts) -> String {
    let box_w = 270.0;
    let box_h = 38.0;
    let gap = 30.0;
    let x_main = 40.0;
    let x_side = 340.0;
    let top = 56.0;
    let total_h = top + 4.0 * (box_h + gap) + 30.0;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"640\" height=\"{total_h:.0}\" \
         viewBox=\"0 0 640 {total_h:.0}\" font-family=\"sans-serif\">\
         <text x=\"40\" y=\"30\" font-size=\"17\" font-weight=\"bold\" fill=\"#0f172a\">{}</text>",
        xml_escape(title)
    );
    let rows: [(String, Option<String>); 4] = [
        (
            format!("Records identified (n = {})", counts.identified),
            Some(format!("Duplicates removed (n = {})", counts.duplicates)),
        ),
        (
            format!("Records screened (n = {})", counts.screened),
            Some(format!(
                "Excluded, title/abstract (n = {})",
                counts.ta_excluded
            )),
        ),
        (
            format!("Reports sought (n = {})", counts.sought),
            Some(format!("Not retrieved (n = {})", counts.not_retrieved)),
        ),
        (format!("Studies included (n = {})", counts.included), {
            let reason_text = counts
                .ft_reasons
                .iter()
                .map(|(reason, n)| format!("Excluded full text ({reason}, n = {n})"))
                .collect::<Vec<_>>()
                .join("; ");
            if reason_text.is_empty() {
                None
            } else {
                Some(reason_text)
            }
        }),
    ];
    for (i, (label, side)) in rows.iter().enumerate() {
        let y = top + i as f64 * (box_h + gap);
        out.push_str(&svg_box(x_main, y, box_w, box_h, label, "#e2e8f0"));
        if i > 0 {
            let prev_bottom = y - gap;
            out.push_str(&format!(
                "<line x1=\"{:.0}\" y1=\"{prev_bottom:.0}\" x2=\"{:.0}\" y2=\"{y:.0}\" \
                 stroke=\"#475569\" stroke-width=\"1.5\"/>\
                 <polygon points=\"{:.0},{y:.0} {:.0},{:.0} {:.0},{:.0}\" fill=\"#475569\"/>",
                x_main + box_w / 2.0,
                x_main + box_w / 2.0,
                x_main + box_w / 2.0 - 5.0,
                x_main + box_w / 2.0 + 5.0,
                y - 8.0,
                x_main + box_w / 2.0,
                y - 8.0,
            ));
        }
        if let Some(side_text) = side {
            out.push_str(&format!(
                "<line x1=\"{:.0}\" y1=\"{:.0}\" x2=\"{x_side:.0}\" y2=\"{:.0}\" \
                 stroke=\"#94a3b8\" stroke-width=\"1\" stroke-dasharray=\"4 3\"/>",
                x_main + box_w,
                y + box_h / 2.0,
                y + box_h / 2.0,
            ));
            out.push_str(&svg_box(x_side, y, 270.0, box_h, side_text, "#fef3c7"));
        }
    }
    out.push_str("</svg>");
    out
}

// ---------------------------------------------------------------------------
// subcommand implementations
// ---------------------------------------------------------------------------

/// `validate`: parse + validate only; reports the output plan.
pub fn cmd_validate(pipeline_path: &Path) -> CliResult<String> {
    let (cfg, _base) = load_config(pipeline_path)?;
    Ok(format!(
        "pipeline OK: project={} seed={} inputs={} formats=[{}] out_dir={}",
        cfg.project_title,
        cfg.seed,
        cfg.inputs.files.len(),
        cfg.exports.formats.join(", "),
        cfg.exports.out_dir
    ))
}

fn cell_text(cell: &res_tabular::Cell) -> String {
    use res_tabular::Cell;
    match cell {
        Cell::Missing => String::new(),
        Cell::Integer(value) => value.to_string(),
        Cell::Numeric(value) => {
            if value.is_finite() && value.fract() == 0.0 && value.abs() < 9.0e15 {
                (*value as i64).to_string()
            } else {
                value.to_string()
            }
        }
        Cell::Date(text) | Cell::Text(text) => text.clone(),
        Cell::Boolean(value) => value.to_string(),
    }
}

fn find_column(table: &res_tabular::Table, needles: &[&str]) -> Option<usize> {
    table.columns.iter().position(|column| {
        let name = column.name.to_lowercase();
        needles.iter().any(|needle| name.contains(needle))
    })
}

fn row_text(row: &[res_tabular::Cell], col: Option<usize>) -> String {
    col.and_then(|c| row.get(c))
        .map_or_else(String::new, cell_text)
}

fn normalized_doi(raw: &str) -> Option<String> {
    let mut doi = raw.trim().to_lowercase();
    for prefix in ["https://doi.org/", "http://doi.org/", "doi:"] {
        if let Some(rest) = doi.strip_prefix(prefix) {
            doi = rest.trim().to_string();
            break;
        }
    }
    if doi.is_empty() { None } else { Some(doi) }
}

fn parse_year(text: &str) -> Option<i32> {
    let head = text.trim().split(['-', '/']).next()?.trim();
    head.parse::<i32>().ok()
}

fn parse_citations(text: &str) -> i64 {
    let cleaned = text.trim().replace(',', "");
    cleaned
        .parse::<i64>()
        .ok()
        .or_else(|| cleaned.parse::<f64>().ok().map(|v| v as i64))
        .unwrap_or(0)
        .max(0)
}

fn title_tokens(title: &str) -> BTreeSet<String> {
    title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| token.len() > 1)
        .map(str::to_string)
        .collect()
}

fn token_jaccard(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    let union = a.union(b).count();
    if union == 0 {
        return 0.0;
    }
    a.intersection(b).count() as f64 / union as f64
}

enum FuzzyOutcome {
    Done(usize),
    SkippedTooLarge(usize),
}

/// O(n^2) title-token fuzzy dedupe over canonical papers (bounded n).
fn fuzzy_dedupe(
    conn: &rusqlite::Connection,
    project_id: &str,
    threshold: f64,
) -> CliResult<FuzzyOutcome> {
    let mut stmt = conn.prepare(
        "SELECT id, title FROM res_papers \
         WHERE project_id = ?1 AND is_duplicate_of IS NULL ORDER BY id",
    )?;
    let rows: Vec<(String, String)> = stmt
        .query_map(rusqlite::params![project_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<(String, String)>>>()?;
    if rows.len() > MAX_FUZZY_PAPERS {
        return Ok(FuzzyOutcome::SkippedTooLarge(rows.len()));
    }
    let tokens: Vec<BTreeSet<String>> = rows.iter().map(|(_, title)| title_tokens(title)).collect();
    let mut merged: BTreeSet<&str> = BTreeSet::new();
    let mut count = 0usize;
    for j in 0..rows.len() {
        if merged.contains(rows[j].0.as_str()) {
            continue;
        }
        for i in 0..j {
            if merged.contains(rows[i].0.as_str()) {
                continue;
            }
            if token_jaccard(&tokens[i], &tokens[j]) >= threshold {
                conn.execute(
                    "UPDATE res_papers SET is_duplicate_of = ?1 WHERE id = ?2",
                    rusqlite::params![rows[i].0, rows[j].0],
                )?;
                merged.insert(rows[j].0.as_str());
                count += 1;
                break;
            }
        }
    }
    Ok(FuzzyOutcome::Done(count))
}

fn parse_thesaurus(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((label, replacement)) = line.split_once('\t') else {
            continue;
        };
        let (label, replacement) = (label.trim(), replacement.trim());
        if !label.is_empty() && !replacement.is_empty() {
            map.insert(label.to_string(), replacement.to_string());
        }
    }
    map
}

fn apply_thesaurus(
    conn: &rusqlite::Connection,
    project_id: &str,
    thesaurus: &BTreeMap<String, String>,
) -> CliResult<usize> {
    let mut stmt =
        conn.prepare("SELECT id, keywords_json FROM res_papers WHERE project_id = ?1 ORDER BY id")?;
    let rows: Vec<(String, String)> = stmt
        .query_map(rusqlite::params![project_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<(String, String)>>>()?;
    let mut changed = 0usize;
    for (id, keywords_json) in rows {
        let Ok(keywords) = serde_json::from_str::<Vec<String>>(&keywords_json) else {
            continue;
        };
        let mapped: Vec<String> = keywords
            .iter()
            .map(|kw| {
                thesaurus
                    .get(kw.trim())
                    .cloned()
                    .unwrap_or_else(|| kw.clone())
            })
            .collect();
        if mapped != keywords {
            conn.execute(
                "UPDATE res_papers SET keywords_json = ?1 WHERE id = ?2",
                rusqlite::params![serde_json::to_string(&mapped)?, id],
            )?;
            changed += 1;
        }
    }
    Ok(changed)
}

fn repair_mojibake(conn: &rusqlite::Connection, project_id: &str) -> CliResult<usize> {
    let mut stmt = conn.prepare(
        "SELECT id, title, abstract_text FROM res_papers WHERE project_id = ?1 ORDER BY id",
    )?;
    let rows: Vec<(String, String, Option<String>)> = stmt
        .query_map(rusqlite::params![project_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<(String, String, Option<String>)>>>()?;
    let mut changed = 0usize;
    for (id, title, abstract_text) in rows {
        let new_title =
            res_quality::doctor::repair_mojibake(&title).unwrap_or_else(|| title.clone());
        let new_abstract = abstract_text
            .as_ref()
            .and_then(|text| res_quality::doctor::repair_mojibake(text));
        if new_title != title || new_abstract.is_some() {
            conn.execute(
                "UPDATE res_papers SET title = ?1, abstract_text = ?2 WHERE id = ?3",
                rusqlite::params![new_title, new_abstract.or(abstract_text), id],
            )?;
            changed += 1;
        }
    }
    Ok(changed)
}

fn stopword_set(langs: &[String]) -> BTreeSet<String> {
    const EN: [&str; 24] = [
        "the", "a", "an", "and", "or", "of", "in", "on", "for", "to", "with", "by", "at", "from",
        "as", "is", "are", "was", "were", "this", "that", "these", "those", "it",
    ];
    const ID: [&str; 16] = [
        "dan", "atau", "di", "dari", "untuk", "dengan", "adalah", "yang", "ini", "itu", "dalam",
        "ke", "pada", "oleh", "sebagai", "juga",
    ];
    let mut set = BTreeSet::new();
    if langs.iter().any(|l| l == "en") {
        set.extend(EN.iter().map(|s| s.to_string()));
    }
    if langs.iter().any(|l| l == "id") {
        set.extend(ID.iter().map(|s| s.to_string()));
    }
    set
}

fn sweep_tokens(text: &str, stopwords: &BTreeSet<String>) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| token.chars().count() >= 3 && !stopwords.contains(*token))
        .map(str::to_string)
        .collect()
}

/// `run`: the full reproducible pipeline (spec §9).
pub fn cmd_run(
    pipeline_path: &Path,
    out_dir_override: Option<&Path>,
    date_override: Option<&str>,
) -> CliResult<String> {
    let (cfg, base) = load_config(pipeline_path)?;
    let project_id = cfg.project_title.clone();
    let generated_on = date_override.map(str::to_string).unwrap_or_else(utc_today);
    let current_year = year_of_date(&generated_on).unwrap_or(2000);
    let out_dir =
        out_dir_override.map_or_else(|| base.join(&cfg.exports.out_dir), Path::to_path_buf);
    std::fs::create_dir_all(&out_dir)?;
    let db_path = out_dir.join(format!("{project_id}.db"));

    let mut notes: Vec<String> = Vec::new();
    let mut conn = res_db::SqliteConnection::open(&db_path)?;
    res_db::migrate(&mut conn, now_ms())?;
    res_db::papers::ensure_project(&conn, &project_id, &project_id, now_ms())?;

    // ---- import tabular inputs -------------------------------------------
    let mut imported = 0usize;
    let mut merged = 0usize;
    let mut skipped_rows = 0usize;
    let mut counter = 0usize;
    for relative in &cfg.inputs.files {
        let file_path = base.join(relative);
        let bytes = std::fs::read(&file_path).map_err(|e| {
            CliError::Config(format!("cannot read input {}: {e}", file_path.display()))
        })?;
        let options = res_tabular::ImportOptions {
            format: None,
            sheet: None,
            delimiter: None,
            has_header: None,
        };
        let table = res_tabular::import_bytes(&bytes, &options).map_err(|e| {
            CliError::Config(format!(
                "tabular import of {} failed ({e}); supported: csv/tsv/xlsx/xls/xlsb/ods",
                file_path.display()
            ))
        })?;
        let title_col = find_column(&table, &["title"]).ok_or_else(|| {
            CliError::Config(format!(
                "{} has no title column (looked for a header containing 'title')",
                file_path.display()
            ))
        })?;
        let doi_col = find_column(&table, &["doi"]);
        let year_col = find_column(&table, &["year"]);
        let venue_col = find_column(&table, &["venue", "journal", "source"]);
        let abstract_col = find_column(&table, &["abstract"]);
        let authors_col = find_column(&table, &["author"]);
        let citations_col = find_column(&table, &["citation", "cited"]);
        let keywords_col = find_column(&table, &["keyword"]);
        for row in &table.rows {
            let title = row_text(row, Some(title_col)).trim().to_string();
            if title.is_empty() {
                skipped_rows += 1;
                continue;
            }
            counter += 1;
            let id = format!("cli-{counter}");
            let doi = normalized_doi(&row_text(row, doi_col));
            let year = parse_year(&row_text(row, year_col));
            let venue_text = row_text(row, venue_col);
            let venue = if venue_text.trim().is_empty() {
                None
            } else {
                Some(venue_text.trim().to_string())
            };
            let abstract_text = row_text(row, abstract_col);
            let abstract_owned = if abstract_text.trim().is_empty() {
                None
            } else {
                Some(abstract_text)
            };
            let author_names: Vec<String> = row_text(row, authors_col)
                .split(';')
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
                .collect();
            let authors_json = serde_json::to_string(
                &author_names
                    .iter()
                    .map(|name| serde_json::json!({ "name": name }))
                    .collect::<Vec<_>>(),
            )?;
            let keywords_text = row_text(row, keywords_col);
            let keywords: Vec<String> = keywords_text
                .split(';')
                .map(|kw| kw.trim().to_string())
                .filter(|kw| !kw.is_empty())
                .collect();
            let keywords_json = serde_json::to_string(&keywords)?;
            res_db::papers::insert_paper(
                &conn,
                &res_db::papers::PaperRow {
                    id: &id,
                    project_id: &project_id,
                    doi: doi.as_deref(),
                    source_db: "cli",
                    title: &title,
                    abstract_text: abstract_owned.as_deref(),
                    authors_json: &authors_json,
                    year,
                    venue: venue.as_deref(),
                    references_json: "[]",
                    imported_at_ms: now_ms(),
                },
            )?;
            if !keywords.is_empty() {
                conn.execute(
                    "UPDATE res_papers SET keywords_json = ?1 WHERE id = ?2",
                    rusqlite::params![keywords_json, id],
                )?;
            }
            let citations = parse_citations(&row_text(row, citations_col));
            if citations > 0 {
                conn.execute(
                    "UPDATE res_papers SET cited_by_count = ?1 WHERE id = ?2",
                    rusqlite::params![citations, id],
                )?;
            }
            if let Some(doi_value) = &doi {
                let canonical: Option<String> = conn
                    .query_row(
                        "SELECT id FROM res_papers \
                         WHERE project_id = ?1 AND doi = ?2 AND id != ?3 \
                         ORDER BY id LIMIT 1",
                        rusqlite::params![project_id, doi_value, id],
                        |row| row.get(0),
                    )
                    .ok();
                if let Some(kept_id) = canonical {
                    conn.execute(
                        "UPDATE res_papers SET is_duplicate_of = ?1 WHERE id = ?2",
                        rusqlite::params![kept_id, id],
                    )?;
                    merged += 1;
                }
            }
            imported += 1;
        }
    }
    notes.push(format!(
        "imported {imported} papers ({merged} DOI-duplicates merged, {skipped_rows} blank-title rows skipped)"
    ));

    // ---- cleaning ---------------------------------------------------------
    if cfg.cleaning.repair_mojibake {
        let fixed = repair_mojibake(&conn, &project_id)?;
        notes.push(format!("mojibake repair updated {fixed} papers"));
    }
    match fuzzy_dedupe(&conn, &project_id, cfg.cleaning.dedupe_fuzzy_threshold)? {
        FuzzyOutcome::Done(count) => {
            notes.push(format!("fuzzy dedupe merged {count} title-similar papers"));
        }
        FuzzyOutcome::SkippedTooLarge(total) => {
            notes.push(format!(
                "fuzzy dedupe skipped: {total} canonical papers exceed the {MAX_FUZZY_PAPERS}-paper bound"
            ));
        }
    }
    if let Some(thesaurus_rel) = &cfg.cleaning.thesaurus {
        let text = std::fs::read_to_string(base.join(thesaurus_rel))?;
        let thesaurus = parse_thesaurus(&text);
        let changed = apply_thesaurus(&conn, &project_id, &thesaurus)?;
        notes.push(format!(
            "thesaurus ({} pairs) updated keywords on {changed} papers",
            thesaurus.len()
        ));
    }
    if let Some(watchlist_rel) = &cfg.inputs.venue_watchlist {
        let bytes = std::fs::read(base.join(watchlist_rel))?;
        let entries = res_quality::watchlist::import_watchlist_csv(&bytes)?;
        let watchlist_id = format!("{project_id}-watchlist");
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM venue_watchlists WHERE id = ?1",
            rusqlite::params![watchlist_id],
            |row| row.get(0),
        )?;
        if exists == 0 {
            res_db::studio::create_watchlist(
                &conn,
                &watchlist_id,
                &format!("{project_id} venue watchlist"),
                "custom",
                Some("imported by res-cli"),
                now_ms(),
            )?;
        }
        struct OwnedEntry {
            issn: Option<String>,
            name: String,
            badge: String,
            year: Option<i32>,
            note: String,
        }
        let owned: Vec<OwnedEntry> = entries
            .iter()
            .map(|entry| {
                let issn = entry
                    .issn
                    .as_deref()
                    .or(entry.eissn.as_deref())
                    .and_then(res_quality::watchlist::normalize_issn);
                OwnedEntry {
                    issn,
                    name: res_quality::watchlist::normalize_title(&entry.title),
                    badge: entry.category_badge.clone(),
                    year: entry.effective_year.map(|y| y as i32),
                    note: entry.note.clone(),
                }
            })
            .collect();
        let studio_entries: Vec<res_db::studio::WatchlistEntry<'_>> = owned
            .iter()
            .map(|entry| res_db::studio::WatchlistEntry {
                issn_norm: entry.issn.as_deref(),
                venue_name_norm: &entry.name,
                category_badge: &entry.badge,
                effective_year: entry.year,
                note: if entry.note.is_empty() {
                    None
                } else {
                    Some(entry.note.as_str())
                },
            })
            .collect();
        let inserted =
            res_db::studio::import_watchlist_entries(&mut conn, &watchlist_id, &studio_entries)?;
        notes.push(format!("venue watchlist imported {inserted} entries"));
    }

    // documents for topic modelling (before the facade takes its own conn)
    let mut topic_docs: Vec<(String, Option<i32>, String)> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, year, title, COALESCE(abstract_text, '') FROM res_papers \
             WHERE project_id = ?1 AND is_duplicate_of IS NULL ORDER BY id",
        )?;
        let rows = stmt.query_map(rusqlite::params![project_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<i32>>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (id, year, title, abstract_text) = row?;
            topic_docs.push((id, year, format!("{title} {abstract_text}")));
        }
    }
    let prisma_counts = load_prisma_counts(&conn, &project_id)?;
    let health = if cfg.cleaning.run_data_doctor {
        let papers = load_health_papers(&conn, &project_id)?;
        let report = res_quality::doctor::doctor(&papers, current_year);
        notes.push(format!(
            "Data Doctor score {}/100 ({} papers)",
            report.score, report.total
        ));
        Some(report)
    } else {
        None
    };
    drop(conn);

    // ---- engine-backed analysis + exports --------------------------------
    let mut engine = res_core::ResearchEngine::open(&db_path)?;
    let token = engine.cancellation_token();
    let model_name = cfg.analysis.topic_model.to_lowercase();

    if topic_docs.len() >= 2 {
        let k = cfg.analysis.topics_k.min(topic_docs.len());
        let params = res_core::TopicParams {
            k,
            iterations: TOPIC_ITERATIONS,
            seed: cfg.seed,
            n_terms: TOPIC_TERMS,
        };
        let outcome = if model_name == "nmf" {
            engine.topic_model_nmf(&topic_docs, params, &token, &mut |_| {})
        } else {
            engine.topic_model_lda(&topic_docs, params, &token, &mut |_| {})
        };
        match outcome {
            Ok(output) => {
                let topics_json: Vec<serde_json::Value> = output
                    .topics
                    .iter()
                    .map(|topic| {
                        serde_json::json!(
                            topic
                                .terms
                                .iter()
                                .map(|(term, weight)| serde_json::json!([term, weight]))
                                .collect::<Vec<_>>()
                        )
                    })
                    .collect();
                let payload = serde_json::json!({
                    "model": model_name,
                    "k": k,
                    "seed": cfg.seed,
                    "documents": output.doc_ids.len(),
                    "topics": topics_json,
                });
                std::fs::write(
                    out_dir.join("topics.json"),
                    serde_json::to_string_pretty(&payload)?,
                )?;
                notes.push(format!(
                    "topic model {model_name} (k={k}) wrote topics.json"
                ));
            }
            Err(error) => {
                notes.push(format!("topic model skipped: {error}"));
            }
        }
    } else {
        notes.push("topic model skipped: fewer than 2 canonical papers".to_string());
    }

    if cfg.analysis.run_sensitivity_sweep && topic_docs.len() >= 2 {
        let stopwords = stopword_set(&cfg.cleaning.stopwords_langs);
        let docs_tokens: Vec<(String, Vec<String>)> = topic_docs
            .iter()
            .map(|(id, _, text)| (id.clone(), sweep_tokens(text, &stopwords)))
            .collect();
        let vectors = res_discovery::tfidf_vectors(&docs_tokens);
        let order: Vec<String> = docs_tokens.iter().map(|(id, _)| id.clone()).collect();
        let seed = cfg.seed;
        let label_map = |k: usize| -> Vec<usize> {
            let clamped = k.clamp(1, vectors.len().max(1));
            match res_discovery::bubble::kmeans_cosine(&vectors, clamped, seed) {
                Ok(map) => order
                    .iter()
                    .map(|id| map.get(id).copied().unwrap_or(0))
                    .collect(),
                Err(_) => vec![0; order.len()],
            }
        };
        let reference = label_map(cfg.analysis.topics_k);
        let thresholds: Vec<f64> = cfg
            .analysis
            .sweep_thresholds
            .iter()
            .map(|k| *k as f64)
            .collect();
        let points = res_quality::clusters::sweep(&thresholds, &reference, |p| {
            (label_map(p.round() as usize), 0.0)
        });
        let payload: Vec<serde_json::Value> = points
            .iter()
            .map(|point| {
                serde_json::json!({
                    "k": point.param,
                    "ari_vs_reference": point.ari_vs_reference,
                    "n_clusters": point.n_clusters,
                })
            })
            .collect();
        std::fs::write(
            out_dir.join("sweep.json"),
            serde_json::to_string_pretty(&payload)?,
        )?;
        notes.push(format!(
            "sensitivity sweep ({} thresholds) wrote sweep.json",
            thresholds.len()
        ));
    }

    let stem = project_id.clone();
    let warnings: Vec<String> = health.as_ref().map_or_else(Vec::new, doctor_warnings);
    let appendix: Vec<(String, String)> = vec![
        ("res-cli seed".to_string(), cfg.seed.to_string()),
        ("topic model".to_string(), model_name.clone()),
        ("generated".to_string(), generated_on.clone()),
    ];
    for format in &cfg.exports.formats {
        match format.as_str() {
            "xlsx" => {
                let out_path = out_dir.join(format!("{stem}.xlsx"));
                engine.export_xlsx_workbook(
                    &project_id,
                    &out_path,
                    Some(cfg.seed),
                    &generated_on,
                    &warnings,
                )?;
                notes.push(format!("exported {}", out_path.display()));
            }
            "prisma_svg" => {
                let out_path = out_dir.join(format!("{stem}_prisma.svg"));
                std::fs::write(&out_path, prisma_svg(&stem, &prisma_counts))?;
                notes.push(format!("exported {}", out_path.display()));
            }
            "prisma_pdf" => {
                let out_path = out_dir.join(format!("{stem}_prisma.pdf"));
                let svg = prisma_svg(&stem, &prisma_counts);
                let pdf = res_svg::render::svg_to_pdf(&svg, &token, &mut |_| {})?;
                std::fs::write(&out_path, pdf)?;
                notes.push(format!("exported {}", out_path.display()));
            }
            "report_md" => {
                let report = engine.build_report(
                    &project_id,
                    &appendix,
                    Some(cfg.seed),
                    Some(generated_on.clone()),
                )?;
                let out_path = out_dir.join(format!("{stem}_report.md"));
                std::fs::write(&out_path, res_corpus::report::to_markdown(&report)?)?;
                notes.push(format!("exported {}", out_path.display()));
            }
            "report_html" => {
                let report = engine.build_report(
                    &project_id,
                    &appendix,
                    Some(cfg.seed),
                    Some(generated_on.clone()),
                )?;
                let out_path = out_dir.join(format!("{stem}_report.html"));
                std::fs::write(&out_path, engine.report_html(&report)?)?;
                notes.push(format!("exported {}", out_path.display()));
            }
            "repro_zip" => {
                let out_path = out_dir.join(format!("{stem}_repro.zip"));
                let bytes = engine.build_project_package(
                    &project_id,
                    Some(cfg.seed),
                    &token,
                    &mut |_| {},
                )?;
                std::fs::write(&out_path, bytes)?;
                notes.push(format!("exported {}", out_path.display()));
            }
            other => {
                return Err(invalid(format!(
                    "unknown export format {other:?} (validated earlier; this is a bug)"
                )));
            }
        }
    }

    let mut summary = format!(
        "run complete: project={project_id} db={}",
        db_path.display()
    );
    for note in &notes {
        summary.push_str(&format!("\n  {note}"));
    }
    Ok(summary)
}

/// `doctor`: Data Doctor report as JSON (stdout or `--out`).
pub fn cmd_doctor(
    db_path: &Path,
    project: Option<&str>,
    year: Option<i64>,
    out: Option<&Path>,
    date: Option<&str>,
) -> CliResult<String> {
    let conn = open_database(db_path)?;
    let project_id = discover_project(&conn, project)?;
    let papers = load_health_papers(&conn, &project_id)?;
    let current_year = year
        .or_else(|| date.and_then(year_of_date))
        .unwrap_or_else(|| year_of_date(&utc_today()).unwrap_or(2000));
    let report = res_quality::doctor::doctor(&papers, current_year);
    let payload = serde_json::json!({
        "project_id": project_id,
        "current_year": current_year,
        "score": report.score,
        "total": report.total,
        "findings": report
            .findings
            .iter()
            .map(|finding| serde_json::json!({
                "kind": finding.kind,
                "count": finding.count,
                "sample_ids": finding.sample_ids,
            }))
            .collect::<Vec<_>>(),
        "mojibake_ids": report.mojibake_ids,
    });
    let text = serde_json::to_string_pretty(&payload)?;
    match out {
        Some(path) => {
            std::fs::write(path, format!("{text}\n"))?;
            Ok(format!("doctor report written to {}", path.display()))
        }
        None => Ok(text),
    }
}

/// `chart`: render a ChartRecipe JSON against a tabular dataset file.
pub fn cmd_chart(
    recipe_path: &Path,
    data: Option<&Path>,
    sheet: Option<&str>,
    out: Option<&Path>,
    dpi: Option<u32>,
    pdf: bool,
) -> CliResult<String> {
    let recipe_text = std::fs::read_to_string(recipe_path)?;
    let mut value: serde_json::Value = serde_json::from_str(&recipe_text)?;
    if let Some(dpi_value) = dpi {
        let Some(export) = value.pointer_mut("/export").and_then(|v| v.as_object_mut()) else {
            return Err(invalid("recipe has no /export object to override dpi on"));
        };
        export.insert(
            "dpi".to_string(),
            serde_json::Value::Number(dpi_value.into()),
        );
    }
    let recipe_json = value.to_string();
    let recipe_dir = recipe_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let data_path: PathBuf = match data {
        Some(path) => path.to_path_buf(),
        None => {
            let dataset_id = value
                .get("dataset_id")
                .and_then(|field| field.as_str())
                .unwrap_or("")
                .to_string();
            let mut found = None;
            if !dataset_id.is_empty() {
                for ext in ["csv", "tsv", "xlsx", "xls", "xlsb", "ods"] {
                    let candidate = recipe_dir.join(format!("{dataset_id}.{ext}"));
                    if candidate.is_file() {
                        found = Some(candidate);
                        break;
                    }
                }
            }
            found.ok_or_else(|| {
                invalid(
                    "no dataset file given and none found beside the recipe \
                     (pass --data FILE or name dataset_id after a sibling csv/tsv/xlsx)",
                )
            })?
        }
    };
    let bytes = std::fs::read(&data_path)?;
    let format_hint = data_path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_lowercase())
        .filter(|ext| {
            matches!(
                ext.as_str(),
                "csv" | "tsv" | "xlsx" | "xls" | "xlsb" | "ods" | "dta" | "sav" | "por"
            )
        });
    let engine = res_core::ResearchEngine::new()?;
    let svg = engine.render_chart_svg(&bytes, format_hint.as_deref(), sheet, &recipe_json)?;
    let out_path = out.map_or_else(
        || recipe_path.with_extension(if pdf { "pdf" } else { "svg" }),
        Path::to_path_buf,
    );
    if pdf {
        let token = res_model::CancellationToken::new();
        let pdf_bytes = res_svg::render::svg_to_pdf(&svg, &token, &mut |_| {})?;
        std::fs::write(&out_path, pdf_bytes)?;
    } else {
        std::fs::write(&out_path, svg)?;
    }
    Ok(format!("chart written to {}", out_path.display()))
}

/// `export-xlsx`: nine-sheet workbook for a stored project.
pub fn cmd_export_xlsx(
    db_path: &Path,
    project: Option<&str>,
    out: &Path,
    seed: Option<u64>,
    date: Option<&str>,
) -> CliResult<String> {
    let generated_on = date.map(str::to_string).unwrap_or_else(utc_today);
    let warnings = {
        let conn = open_database(db_path)?;
        let project_id = discover_project(&conn, project)?;
        let papers = load_health_papers(&conn, &project_id)?;
        let current_year = year_of_date(&generated_on).unwrap_or(2000);
        let report = res_quality::doctor::doctor(&papers, current_year);
        (project_id, doctor_warnings(&report))
    };
    let (project_id, warnings) = warnings;
    let engine = res_core::ResearchEngine::open(db_path)?;
    engine.export_xlsx_workbook(&project_id, out, seed, &generated_on, &warnings)?;
    Ok(format!(
        "workbook written to {} (project {project_id}, {} doctor warnings)",
        out.display(),
        warnings.len()
    ))
}

/// `prisma`: PRISMA 2020 flow diagram (SVG) for a stored project.
pub fn cmd_prisma(db_path: &Path, project: Option<&str>, out: &Path) -> CliResult<String> {
    let conn = open_database(db_path)?;
    let project_id = discover_project(&conn, project)?;
    let title =
        res_db::papers::project_title(&conn, &project_id)?.unwrap_or_else(|| project_id.clone());
    let counts = load_prisma_counts(&conn, &project_id)?;
    std::fs::write(out, prisma_svg(&title, &counts))?;
    Ok(format!(
        "prisma diagram written to {} (included n = {})",
        out.display(),
        counts.included
    ))
}

// ---------------------------------------------------------------------------
// argument parsing / dispatch
// ---------------------------------------------------------------------------

fn usage() -> String {
    "res-cli — reproducible research pipeline (headless)\n\
     \n\
     USAGE:\n\
     \x20 res-cli validate <pipeline.toml>\n\
     \x20 res-cli run <pipeline.toml> [--out-dir DIR] [--date YYYY-MM-DD]\n\
     \x20 res-cli doctor <project.db> [--out report.json] [--project ID] [--year YYYY] [--date YYYY-MM-DD]\n\
     \x20 res-cli chart <recipe.json> [--data FILE] [--sheet NAME] [--out chart.svg] [--dpi N] [--pdf]\n\
     \x20 res-cli export-xlsx <project.db> --out workbook.xlsx [--project ID] [--seed N] [--date YYYY-MM-DD]\n\
     \x20 res-cli prisma <project.db> --out prisma.svg [--project ID]"
        .to_string()
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].clone())
}

fn flag_present(args: &[String], name: &str) -> bool {
    args.iter().any(|arg| arg == name)
}

fn positional(args: &[String]) -> CliResult<String> {
    args.get(2)
        .filter(|arg| !arg.starts_with("--"))
        .cloned()
        .ok_or_else(|| CliError::Usage(format!("missing positional argument\n{}", usage())))
}

fn parse_u64_flag(args: &[String], name: &str) -> CliResult<Option<u64>> {
    match flag_value(args, name) {
        Some(raw) => raw.parse::<u64>().map(Some).map_err(|_| {
            CliError::Usage(format!("{name} expects an unsigned integer, got {raw:?}"))
        }),
        None => Ok(None),
    }
}

fn parse_i64_flag(args: &[String], name: &str) -> CliResult<Option<i64>> {
    match flag_value(args, name) {
        Some(raw) => raw
            .parse::<i64>()
            .map(Some)
            .map_err(|_| CliError::Usage(format!("{name} expects an integer, got {raw:?}"))),
        None => Ok(None),
    }
}

/// Dispatch one CLI invocation (`args[0]` is the program name).
pub fn run_cli(args: &[String]) -> CliResult<String> {
    let Some(command) = args.get(1) else {
        return Err(CliError::Usage(usage()));
    };
    match command.as_str() {
        "validate" => cmd_validate(Path::new(&positional(args)?)),
        "run" => {
            let pipeline = positional(args)?;
            let out_dir = flag_value(args, "--out-dir").map(PathBuf::from);
            let date = flag_value(args, "--date");
            cmd_run(Path::new(&pipeline), out_dir.as_deref(), date.as_deref())
        }
        "doctor" => {
            let db = positional(args)?;
            let out = flag_value(args, "--out").map(PathBuf::from);
            let project = flag_value(args, "--project");
            let year = parse_i64_flag(args, "--year")?;
            let date = flag_value(args, "--date");
            cmd_doctor(
                Path::new(&db),
                project.as_deref(),
                year,
                out.as_deref(),
                date.as_deref(),
            )
        }
        "chart" => {
            let recipe = positional(args)?;
            let data = flag_value(args, "--data").map(PathBuf::from);
            let sheet = flag_value(args, "--sheet");
            let out = flag_value(args, "--out").map(PathBuf::from);
            let dpi = parse_u64_flag(args, "--dpi")?.map(|v| v as u32);
            cmd_chart(
                Path::new(&recipe),
                data.as_deref(),
                sheet.as_deref(),
                out.as_deref(),
                dpi,
                flag_present(args, "--pdf"),
            )
        }
        "export-xlsx" => {
            let db = positional(args)?;
            let out = flag_value(args, "--out").ok_or_else(|| {
                CliError::Usage(format!("export-xlsx requires --out FILE\n{}", usage()))
            })?;
            let project = flag_value(args, "--project");
            let seed = parse_u64_flag(args, "--seed")?;
            let date = flag_value(args, "--date");
            cmd_export_xlsx(
                Path::new(&db),
                project.as_deref(),
                Path::new(&out),
                seed,
                date.as_deref(),
            )
        }
        "prisma" => {
            let db = positional(args)?;
            let out = flag_value(args, "--out").ok_or_else(|| {
                CliError::Usage(format!("prisma requires --out FILE\n{}", usage()))
            })?;
            let project = flag_value(args, "--project");
            cmd_prisma(Path::new(&db), project.as_deref(), Path::new(&out))
        }
        "--help" | "-h" | "help" => Ok(usage()),
        other => Err(CliError::Usage(format!(
            "unknown subcommand {other:?}\n{}",
            usage()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_SEQ: AtomicUsize = AtomicUsize::new(0);

    fn test_dir(name: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("res-cli-test-{name}-{}-{seq}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("test dir");
        dir
    }

    const SPEC_SAMPLE: &str = r#"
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
"#;

    const MINIMAL_PIPELINE: &str = r#"
schema_version = 1
project_title = "Test_SL"
seed = 7

[inputs]
files = ["data/scopus.csv"]

[cleaning]
run_data_doctor = true
dedupe_fuzzy_threshold = 0.92
stopwords_langs = ["en"]

[analysis]
topic_model = "lda"
topics_k = 2
run_sensitivity_sweep = true
sweep_thresholds = [1, 2]

[exports]
out_dir = "outputs"
formats = ["xlsx", "prisma_svg", "report_md"]
preflight_width_mm = 174.0
png_dpi = 300
escape_csv_formulas = true
"#;

    const SAMPLE_CSV: &str = "\
Title,DOI,Year,Source title,Authors,Cited by,Abstract,Keywords\n\
\"Deep learning for education\",10.1/alpha,2024,Journal of Tests,\"Doe, Jane; Smith, John\",17,\"Neural networks improve tutoring outcomes substantially.\",\"deep learning; tutoring\"\n\
\"Gamification in classrooms\",10.1/beta,2023,Journal of Tests,\"Lee, Kai\",5,\"Points and badges raise engagement in school classes.\",gamification\n\
\"Feedback effects on writing\",10.1/gamma,2022,Other Journal,\"Doe, Jane\",9,\"Automated feedback improves student essay quality metrics.\",feedback\n";

    fn write_sample_project(dir: &Path) -> PathBuf {
        std::fs::create_dir_all(dir.join("data")).expect("data dir");
        std::fs::write(dir.join("data/scopus.csv"), SAMPLE_CSV).expect("csv");
        let pipeline = dir.join("pipeline.toml");
        std::fs::write(&pipeline, MINIMAL_PIPELINE).expect("pipeline");
        pipeline
    }

    #[test]
    fn spec_sample_parses_and_validates() {
        let dir = test_dir("spec-sample");
        let path = dir.join("pipeline.toml");
        std::fs::write(&path, SPEC_SAMPLE).expect("write sample");
        let message = cmd_validate(&path).expect("validate spec sample");
        assert!(message.contains("AI_Education_SLR_2026"), "msg={message}");
        assert!(message.contains("seed=42"), "msg={message}");
    }

    #[test]
    fn validate_rejects_bad_configs() {
        let dir = test_dir("bad-configs");
        // Direct mutations of individual lines:
        let mutations: Vec<String> = vec![
            MINIMAL_PIPELINE.replace("schema_version = 1", "schema_version = 2"),
            MINIMAL_PIPELINE.replace(
                "dedupe_fuzzy_threshold = 0.92",
                "dedupe_fuzzy_threshold = 1.5",
            ),
            MINIMAL_PIPELINE.replace(
                "files = [\"data/scopus.csv\"]",
                "files = [\"../escape.csv\"]",
            ),
            MINIMAL_PIPELINE.replace(
                "files = [\"data/scopus.csv\"]",
                "files = [\"/abs/path.csv\"]",
            ),
            MINIMAL_PIPELINE.replace("topic_model = \"lda\"", "topic_model = \"svm\""),
            MINIMAL_PIPELINE.replace(
                "formats = [\"xlsx\", \"prisma_svg\", \"report_md\"]",
                "formats = [\"bogus\"]",
            ),
            MINIMAL_PIPELINE.replace("stopwords_langs = [\"en\"]", "stopwords_langs = [\"fr\"]"),
            MINIMAL_PIPELINE.replace("topics_k = 2", "topics_k = 0"),
        ];
        for (i, text) in mutations.iter().enumerate() {
            let path = dir.join(format!("bad{i}.toml"));
            std::fs::write(&path, text).expect("write mutation");
            assert!(
                cmd_validate(&path).is_err(),
                "mutation {i} must be rejected"
            );
        }
        // Missing seed (explicit-seed rule) must fail at parse time.
        let no_seed = MINIMAL_PIPELINE.replace("seed = 7\n", "");
        let path = dir.join("noseed.toml");
        std::fs::write(&path, no_seed).expect("write noseed");
        assert!(
            cmd_validate(&path).is_err(),
            "missing seed must be rejected"
        );
    }

    #[test]
    fn safe_relative_paths() {
        assert!(is_safe_relative_path("data/scopus.csv"));
        assert!(is_safe_relative_path("outputs/"));
        assert!(is_safe_relative_path("./data/x.csv"));
        assert!(!is_safe_relative_path("../escape.csv"));
        assert!(!is_safe_relative_path("data/../../etc/passwd"));
        assert!(!is_safe_relative_path("/abs/path.csv"));
        assert!(!is_safe_relative_path(""));
    }

    #[test]
    fn civil_dates_are_correct() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(20_815), (2026, 12, 28));
        assert_eq!(civil_from_days(20_089), (2025, 1, 1));
    }

    fn seed_db(dir: &Path) -> PathBuf {
        let db_path = dir.join("project.db");
        let mut conn = res_db::SqliteConnection::open(&db_path).expect("open db");
        res_db::migrate(&mut conn, 1).expect("migrate");
        res_db::papers::ensure_project(&conn, "proj", "Seeded Project", 1).expect("project");
        res_db::papers::insert_paper(
            &conn,
            &res_db::papers::PaperRow {
                id: "p1",
                project_id: "proj",
                doi: None,
                source_db: "test",
                title: "Bare bones paper",
                abstract_text: None,
                authors_json: "[]",
                year: Some(2024),
                venue: Some("Journal of Tests"),
                references_json: "[]",
                imported_at_ms: 1,
            },
        )
        .expect("insert paper");
        db_path
    }

    #[test]
    fn doctor_subcommand_reports_defects() {
        let dir = test_dir("doctor");
        let db_path = seed_db(&dir);
        let out = dir.join("report.json");
        let message =
            cmd_doctor(&db_path, None, Some(2026), Some(&out), None).expect("doctor runs");
        assert!(message.contains("written"), "msg={message}");
        let text = std::fs::read_to_string(&out).expect("report json");
        let value: serde_json::Value = serde_json::from_str(&text).expect("valid json");
        assert_eq!(value["total"], 1);
        assert_eq!(value["project_id"], "proj");
        let score = value["score"].as_u64().expect("score");
        assert!(score < 100, "bare paper must score below 100, got {score}");
    }

    #[test]
    fn prisma_subcommand_renders_flow() {
        let dir = test_dir("prisma");
        let db_path = seed_db(&dir);
        let out = dir.join("prisma.svg");
        let message = cmd_prisma(&db_path, None, &out).expect("prisma runs");
        assert!(message.contains("written"), "msg={message}");
        let svg = std::fs::read_to_string(&out).expect("svg");
        assert!(svg.contains("Seeded Project"), "svg={svg}");
        assert!(svg.contains("Records identified (n = 1)"), "svg={svg}");
        assert!(svg.contains("Studies included (n = 0)"), "svg={svg}");
    }

    #[test]
    fn chart_subcommand_renders_svg_and_pdf() {
        let dir = test_dir("chart");
        std::fs::write(dir.join("data.csv"), "x,y\n1,2\n2,5\n3,4\n").expect("csv");
        let recipe = dir.join("recipe.json");
        std::fs::write(
            &recipe,
            r#"{"schema_version":1,"dataset_id":"data","chart_kind":"scatter","title":"Demo","subtitle":null,"caption":null,"mapping":{"x":"x","y":"y","color":null,"fill":null,"size":null,"shape":null,"facet":null,"label":null},"export":{"width_mm":174.0,"height_mm":120.0,"dpi":300,"font_base_pt":9.0}}"#,
        )
        .expect("recipe");
        let out_svg = dir.join("chart.svg");
        let message =
            cmd_chart(&recipe, None, None, Some(&out_svg), Some(600), false).expect("chart svg");
        assert!(message.contains("chart.svg"), "msg={message}");
        let svg = std::fs::read_to_string(&out_svg).expect("svg file");
        assert!(svg.contains("<svg"), "svg={svg}");
        // 600 dpi at 174mm -> 4110 px wide.
        assert!(svg.contains("4110"), "dpi override missing: {svg}");
        let out_pdf = dir.join("chart.pdf");
        cmd_chart(&recipe, None, None, Some(&out_pdf), None, true).expect("chart pdf");
        let pdf = std::fs::read(&out_pdf).expect("pdf file");
        assert!(pdf.starts_with(b"%PDF"), "pdf header missing");
    }

    #[test]
    fn run_pipeline_end_to_end() {
        let dir = test_dir("run-e2e");
        let pipeline = write_sample_project(&dir);
        let message = cmd_run(&pipeline, None, Some("2026-12-28")).expect("run pipeline");
        assert!(message.contains("imported 3 papers"), "msg={message}");
        let out_dir = dir.join("outputs");
        assert!(out_dir.join("Test_SL.db").is_file(), "db missing");
        let xlsx = out_dir.join("Test_SL.xlsx");
        assert!(xlsx.is_file(), "xlsx missing");
        assert!(
            std::fs::metadata(&xlsx).expect("xlsx meta").len() > 2000,
            "xlsx too small"
        );
        let svg = std::fs::read_to_string(out_dir.join("Test_SL_prisma.svg")).expect("prisma");
        assert!(svg.contains("Records identified (n = 3)"), "svg={svg}");
        let md = std::fs::read_to_string(out_dir.join("Test_SL_report.md")).expect("md");
        assert!(md.contains("Test_SL"), "md={md}");
        assert!(out_dir.join("topics.json").is_file(), "topics.json missing");
        assert!(out_dir.join("sweep.json").is_file(), "sweep.json missing");
    }

    #[test]
    fn run_cli_dispatches_validate_and_help() {
        let dir = test_dir("dispatch");
        let pipeline = write_sample_project(&dir);
        let args = vec![
            "res-cli".to_string(),
            "validate".to_string(),
            pipeline.to_string_lossy().into_owned(),
        ];
        let message = run_cli(&args).expect("validate dispatch");
        assert!(message.contains("pipeline OK"), "msg={message}");
        let help = run_cli(&["res-cli".to_string(), "--help".to_string()]).expect("help");
        assert!(help.contains("res-cli run"), "help={help}");
        assert!(run_cli(&["res-cli".to_string()]).is_err());
        assert!(run_cli(&["res-cli".to_string(), "bogus".to_string()]).is_err());
    }
}
