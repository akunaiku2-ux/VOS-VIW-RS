//! X-10 — curated Excel workbook export for research projects.
//!
//! Produces ONE `.xlsx` workbook with exactly nine sheets, in this order:
//! `Summary`, `Papers`, `Authors`, `Sources`, `Countries`, `Clusters`,
//! `SNA_Metrics`, `Dedup_Audit`, `PRISMA_&_Meta`.
//!
//! Every data sheet gets a frozen header row (row 1), an autofilter over the
//! table, bounded auto column widths, and a bold white-on-slate header.
//! Soft conditional formatting highlights retracted papers, `closed` /
//! `unknown` open-access status, high betweenness centrality, and high / low
//! risk-of-bias judgements.
//!
//! Security (ADD-HC-10): every user-supplied string is written as a literal
//! string cell — this crate NEVER calls `write_formula`, so a title such as
//! `=2+5+cmd|' /C calc'!A0` stays inert text. Numbers are written as real
//! `i64` / `f64` values with Excel number formats (`#,##0`, `0.000`, `0.0%`)
//! so they remain computable inside Excel.
//!
//! Determinism: the workbook embeds no timestamps of its own — the caller
//! supplies the `generated_on` text and the `seed` shown on the Summary
//! sheet, mirroring the explicit-seed rule of the other research crates.
//!
//! The crate is deliberately decoupled from the store: callers (facades)
//! assemble [`WorkbookData`] rows from their own engines and pass them in.
//! In addition, [`export_table1_html`] / [`export_table1_tsv`] render the
//! descriptive "Table 1" (study characteristics) ready to paste into Word.

use rust_xlsxwriter::{
    Color, ConditionalFormatCell, ConditionalFormatCellRule, Format, Workbook, Worksheet, XlsxError,
};
use std::path::Path;

/// Errors produced by workbook / Table 1 export.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// Underlying `rust_xlsxwriter` failure (invalid sheet name, row limit…).
    #[error("xlsx writer error: {0}")]
    Xlsx(#[from] XlsxError),
    /// Writing the finished workbook to disk failed.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// Caller-supplied data violates a documented range invariant.
    #[error("invalid export input: {0}")]
    InvalidInput(String),
}

/// Convenience alias for export results.
pub type ExportResult<T> = Result<T, ExportError>;

/// The nine sheet names, in workbook order (frozen by the v1.1 spec §8).
pub const SHEET_NAMES: [&str; 9] = [
    "Summary",
    "Papers",
    "Authors",
    "Sources",
    "Countries",
    "Clusters",
    "SNA_Metrics",
    "Dedup_Audit",
    "PRISMA_&_Meta",
];

/// Summary-sheet metadata: project identity, corpus size, run parameters,
/// and any Data Doctor warnings carried over from the quality gate.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SummaryInfo {
    /// Human-readable project title.
    pub project_title: String,
    /// Stable project identifier.
    pub project_id: String,
    /// Caller-supplied generation date text (e.g. `2026-12-28`); the crate
    /// never reads a clock, keeping output reproducible.
    pub generated_on: String,
    /// Explicit analysis seed, shown verbatim (`None` renders as `not set`).
    pub seed: Option<u64>,
    /// Total records in the corpus at export time.
    pub total_records: i64,
    /// Extra `(label, value)` run parameters appended to the Summary sheet.
    pub parameters: Vec<(String, String)>,
    /// Data Doctor warning lines (one Summary row each).
    pub doctor_warnings: Vec<String>,
}

/// One row of the `Papers` sheet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaperExportRow {
    /// Paper title (written as a literal string cell).
    pub title: String,
    /// DOI without resolver prefix, when known.
    pub doi: Option<String>,
    /// Publication year, when known.
    pub year: Option<i32>,
    /// Journal / venue display name, when known.
    pub venue: Option<String>,
    /// Citation count (`cited_by_count`).
    pub citations: i64,
    /// Open-access status (`gold|green|hybrid|bronze|closed|unknown`).
    pub oa_status: String,
    /// Retraction flag (soft-red conditional formatting when true).
    pub is_retracted: bool,
    /// Effective title/abstract screening decision (`unscreened` if none).
    pub screening_ta: String,
    /// Effective full-text screening decision (`unscreened` if none).
    pub screening_ft: String,
    /// Effective exclusion reason code, when any.
    pub reason: String,
}

/// One row of the `Authors` sheet (bibliometric impact profile).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AuthorExportRow {
    /// Author display name.
    pub author: String,
    /// Number of papers attributed to the author.
    pub documents: i64,
    /// Total citations across those papers.
    pub citations: i64,
    /// Hirsch h-index.
    pub h: i64,
    /// Egghe g-index.
    pub g: i64,
    /// m-index (`h / span`).
    pub m: f64,
    /// Zhang e-index.
    pub e: f64,
    /// h-index of author-normalised citations (`hI,norm`).
    pub hi_norm: i64,
    /// Age-weighted citation rate (AWCR).
    pub awcr: f64,
}

/// One row of the `Sources` sheet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourceExportRow {
    /// Source (journal / venue) display name.
    pub source: String,
    /// Documents from this source.
    pub documents: i64,
    /// Total citations received by those documents.
    pub citations: i64,
    /// Bradford zone (1 = core, 2, 3 = dispersed tail).
    pub bradford_zone: i64,
    /// Venue-watchlist badge text (empty when the source is not flagged).
    pub watchlist_badge: String,
}

/// One row of the `Countries` sheet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CountryExportRow {
    /// ISO country code of the corresponding author affiliation.
    pub country_iso: String,
    /// Documents attributed to the country (once per paper).
    pub documents: i64,
    /// Total citations of those documents.
    pub citations: i64,
    /// Single-country publications (SCP).
    pub scp: i64,
    /// Multi-country publications (MCP).
    pub mcp: i64,
    /// `% MCP` as a fraction in `0.0..=1.0` with a `0.0%` number format.
    pub pct_mcp: f64,
}

/// One row of the `Clusters` sheet (thematic-map / Callon metrics).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClusterExportRow {
    /// Cluster identifier.
    pub cluster_id: String,
    /// Number of members (documents or keywords, per caller).
    pub size: i64,
    /// Top terms, pre-joined by the caller (e.g. `ai; ethics`).
    pub top_terms: String,
    /// Callon centrality.
    pub centrality: f64,
    /// Callon density.
    pub density: f64,
    /// Thematic quadrant label (`motor`, `basic`, `niche`, `emerging`…).
    pub quadrant: String,
}

/// One row of the `SNA_Metrics` sheet (social-network-analysis node table).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SnaExportRow {
    /// Node label.
    pub node: String,
    /// Community / cluster label of the node.
    pub cluster: String,
    /// Unweighted degree.
    pub degree: i64,
    /// Sum of incident edge weights.
    pub strength: f64,
    /// Betweenness centrality (soft-amber conditional formatting above 0.05).
    pub betweenness: f64,
    /// Closeness centrality.
    pub closeness: f64,
    /// PageRank score.
    pub pagerank: f64,
    /// k-core number.
    pub k_core: i64,
    /// Burt constraint.
    pub constraint: f64,
}

/// One row of the `Dedup_Audit` sheet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DedupExportRow {
    /// Identifier of the merged-away duplicate record.
    pub merged_id: String,
    /// Identifier of the record that was kept.
    pub kept_id: String,
    /// Similarity score in `0.0..=1.0` (`1.0` for an exact DOI match).
    pub similarity: f64,
    /// Match basis: `DOI` or `Title`.
    pub reason: String,
}

/// One meta-analysis study row on the `PRISMA_&_Meta` sheet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetaStudyRow {
    /// Study label.
    pub study: String,
    /// Effect size (e.g. pooled log odds ratio), when present.
    pub effect: Option<f64>,
    /// Confidence-interval lower bound, when present.
    pub ci_low: Option<f64>,
    /// Confidence-interval upper bound, when present.
    pub ci_high: Option<f64>,
    /// Risk-of-bias judgement (`High` / `Low` / `Some concerns`…);
    /// `High` and `Low` receive soft conditional formatting.
    pub rob: String,
}

/// All caller-supplied content for one workbook. Empty vectors still yield
/// their sheet with only the header row, so the nine-sheet shape is stable.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkbookData {
    /// Summary metadata block.
    pub summary: SummaryInfo,
    /// `Papers` rows.
    pub papers: Vec<PaperExportRow>,
    /// `Authors` rows.
    pub authors: Vec<AuthorExportRow>,
    /// `Sources` rows.
    pub sources: Vec<SourceExportRow>,
    /// `Countries` rows.
    pub countries: Vec<CountryExportRow>,
    /// `Clusters` rows.
    pub clusters: Vec<ClusterExportRow>,
    /// `SNA_Metrics` rows.
    pub sna: Vec<SnaExportRow>,
    /// `Dedup_Audit` rows.
    pub dedup: Vec<DedupExportRow>,
    /// PRISMA 2020 flow stages as `(stage label, count)` in display order.
    pub prisma_stages: Vec<(String, i64)>,
    /// Optional meta-analysis study rows (rendered only when non-empty).
    pub meta_studies: Vec<MetaStudyRow>,
}

/// One row of the manuscript "Table 1" (characteristics of included studies).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Table1Row {
    /// Study label (first author + year, caller-formatted).
    pub study: String,
    /// Publication year, when known.
    pub year: Option<i32>,
    /// Study country.
    pub country: String,
    /// Sample description (e.g. `n = 120 students`).
    pub sample: String,
    /// Method / design label.
    pub method: String,
    /// Quality-appraisal summary (e.g. `CASP 8/10`).
    pub quality: String,
}

const INT_FORMAT: &str = "#,##0";
const FLOAT_FORMAT: &str = "0.000";
const PCT_FORMAT: &str = "0.0%";

/// Bounded auto-width limits, in Excel character units.
const MIN_WIDTH: usize = 10;
const MAX_WIDTH: usize = 48;

/// Cell payload kinds understood by the generic table writer.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cell {
    Empty,
    /// Literal text — always a string cell, never a formula (ADD-HC-10).
    Text,
    Int(i64),
    Float(f64),
    Bool(bool),
}

/// Per-column number format applied by the generic table writer.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ColKind {
    Text,
    Int,
    Float3,
    Pct,
    Bool,
}

impl Cell {
    /// Rendered text used only for auto-width estimation.
    fn display_len(&self, kind: ColKind) -> usize {
        match self {
            Cell::Empty => 0,
            Cell::Text => 0, // replaced by the payload length in `write_table`
            Cell::Int(value) => value.to_string().len(),
            Cell::Float(value) => match kind {
                ColKind::Pct => format!("{:.1}%", value * 100.0).len(),
                _ => format!("{value:.3}").len(),
            },
            Cell::Bool(value) => {
                if *value {
                    4
                } else {
                    5
                }
            }
        }
    }
}

fn header_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_color(Color::RGB(0xFF_FFFF))
        .set_background_color(Color::RGB(0x47_5569))
}

fn soft_red_format() -> Format {
    Format::new()
        .set_font_color(Color::RGB(0x7F_1D1D))
        .set_background_color(Color::RGB(0xFC_E8E9))
}

fn soft_gray_format() -> Format {
    Format::new()
        .set_font_color(Color::RGB(0x37_4151))
        .set_background_color(Color::RGB(0xF3_F4F6))
}

fn soft_amber_format() -> Format {
    Format::new()
        .set_font_color(Color::RGB(0x92_400E))
        .set_background_color(Color::RGB(0xFE_F3C7))
}

fn soft_green_format() -> Format {
    Format::new()
        .set_font_color(Color::RGB(0x16_6534))
        .set_background_color(Color::RGB(0xDC_FCE7))
}

fn int_format() -> Format {
    Format::new().set_num_format(INT_FORMAT)
}

fn float_format() -> Format {
    Format::new().set_num_format(FLOAT_FORMAT)
}

fn pct_format() -> Format {
    Format::new().set_num_format(PCT_FORMAT)
}

/// Write a uniform table: styled header row, formatted data rows, frozen
/// pane under row 1, autofilter, and bounded auto widths. Returns the last
/// used row index (0 when there are no data rows) for CF range building.
fn write_table(
    ws: &mut Worksheet,
    headers: &[&str],
    kinds: &[ColKind],
    rows: &[Vec<String>],
    cells: &[Vec<Cell>],
) -> ExportResult<u32> {
    let header_fmt = header_format();
    let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
    for (col, header) in headers.iter().enumerate() {
        ws.write_string_with_format(0, col as u16, *header, &header_fmt)?;
    }
    for (r, row) in rows.iter().enumerate() {
        let row_num = (r + 1) as u32;
        for (c, text) in row.iter().enumerate() {
            let kind = kinds[c];
            let cell = &cells[r][c];
            match (kind, cell) {
                (_, Cell::Empty) => {}
                (ColKind::Text, _) => {
                    ws.write_string(row_num, c as u16, text.as_str())?;
                }
                (ColKind::Int, Cell::Int(value)) => {
                    ws.write_number_with_format(row_num, c as u16, *value as f64, &int_format())?;
                }
                (ColKind::Float3, Cell::Float(value)) => {
                    ws.write_number_with_format(row_num, c as u16, *value, &float_format())?;
                }
                (ColKind::Pct, Cell::Float(value)) => {
                    ws.write_number_with_format(row_num, c as u16, *value, &pct_format())?;
                }
                (ColKind::Bool, Cell::Bool(value)) => {
                    ws.write_boolean(row_num, c as u16, *value)?;
                }
                // Kind/payload mismatch: fall back to the literal text cell
                // so data is never silently dropped.
                (_, _) => {
                    ws.write_string(row_num, c as u16, text.as_str())?;
                }
            }
            let len = match cell {
                Cell::Text => text.chars().count(),
                other => other.display_len(kind),
            };
            if len > widths[c] {
                widths[c] = len;
            }
        }
    }
    let last_row = rows.len() as u32;
    let last_col = headers.len().saturating_sub(1) as u16;
    for (c, width) in widths.iter().enumerate() {
        let bounded = (*width + 2).clamp(MIN_WIDTH, MAX_WIDTH);
        ws.set_column_width(c as u16, bounded as f64)?;
    }
    ws.set_freeze_panes(1, 0)?;
    ws.autofilter(0, 0, last_row, last_col)?;
    Ok(last_row)
}

fn add_rule<T>(
    ws: &mut Worksheet,
    first_row: u32,
    col: u16,
    last_row: u32,
    rule: ConditionalFormatCellRule<T>,
    format: &Format,
) -> ExportResult<()>
where
    T: rust_xlsxwriter::conditional_format::IntoConditionalFormatValue,
{
    if last_row == 0 {
        return Ok(());
    }
    let cf = ConditionalFormatCell::new()
        .set_rule(rule)
        .set_format(format);
    ws.add_conditional_format(first_row, col, last_row, col, &cf)?;
    Ok(())
}

fn opt_text(value: &Option<String>) -> String {
    value.clone().unwrap_or_default()
}

fn opt_year_text(value: Option<i32>) -> String {
    value.map_or_else(String::new, |y| y.to_string())
}

fn write_summary(ws: &mut Worksheet, info: &SummaryInfo) -> ExportResult<()> {
    let seed_text = info
        .seed
        .map_or_else(|| "not set".to_string(), |s| s.to_string());
    let mut pairs: Vec<(String, String)> = vec![
        ("Project title".to_string(), info.project_title.clone()),
        ("Project ID".to_string(), info.project_id.clone()),
        ("Generated".to_string(), info.generated_on.clone()),
        ("Seed".to_string(), seed_text),
        ("Total records".to_string(), info.total_records.to_string()),
    ];
    for (label, value) in &info.parameters {
        pairs.push((label.clone(), value.clone()));
    }
    if info.doctor_warnings.is_empty() {
        pairs.push(("Data Doctor warnings".to_string(), "none".to_string()));
    } else {
        pairs.push((
            "Data Doctor warnings".to_string(),
            info.doctor_warnings.len().to_string(),
        ));
        for warning in &info.doctor_warnings {
            pairs.push(("Data Doctor warning".to_string(), warning.clone()));
        }
    }
    let rows: Vec<Vec<String>> = pairs
        .iter()
        .map(|(a, b)| vec![a.clone(), b.clone()])
        .collect();
    let cells: Vec<Vec<Cell>> = rows.iter().map(|_| vec![Cell::Text, Cell::Text]).collect();
    write_table(
        ws,
        &["Item", "Value"],
        &[ColKind::Text, ColKind::Text],
        &rows,
        &cells,
    )?;
    Ok(())
}

fn write_papers(ws: &mut Worksheet, papers: &[PaperExportRow]) -> ExportResult<()> {
    let rows: Vec<Vec<String>> = papers
        .iter()
        .map(|p| {
            vec![
                p.title.clone(),
                opt_text(&p.doi),
                opt_year_text(p.year),
                opt_text(&p.venue),
                p.citations.to_string(),
                p.oa_status.clone(),
                p.is_retracted.to_string(),
                p.screening_ta.clone(),
                p.screening_ft.clone(),
                p.reason.clone(),
            ]
        })
        .collect();
    let cells: Vec<Vec<Cell>> = papers
        .iter()
        .map(|p| {
            vec![
                Cell::Text,
                text_or_empty(&p.doi),
                year_or_empty(p.year),
                text_or_empty(&p.venue),
                Cell::Int(p.citations),
                Cell::Text,
                Cell::Bool(p.is_retracted),
                Cell::Text,
                Cell::Text,
                Cell::Text,
            ]
        })
        .collect();
    let last_row = write_table(
        ws,
        &[
            "title",
            "doi",
            "year",
            "venue",
            "citations",
            "oa_status",
            "is_retracted",
            "screening_ta",
            "screening_ft",
            "reason",
        ],
        &[
            ColKind::Text,
            ColKind::Text,
            ColKind::Int,
            ColKind::Text,
            ColKind::Int,
            ColKind::Text,
            ColKind::Bool,
            ColKind::Text,
            ColKind::Text,
            ColKind::Text,
        ],
        &rows,
        &cells,
    )?;
    // Soft highlights: retracted papers, and no-OA statuses.
    add_rule(
        ws,
        1,
        6,
        last_row,
        ConditionalFormatCellRule::EqualTo(true),
        &soft_red_format(),
    )?;
    add_rule(
        ws,
        1,
        5,
        last_row,
        ConditionalFormatCellRule::EqualTo("closed"),
        &soft_gray_format(),
    )?;
    add_rule(
        ws,
        1,
        5,
        last_row,
        ConditionalFormatCellRule::EqualTo("unknown"),
        &soft_gray_format(),
    )?;
    Ok(())
}

fn text_or_empty(value: &Option<String>) -> Cell {
    if value.is_some() {
        Cell::Text
    } else {
        Cell::Empty
    }
}

fn year_or_empty(value: Option<i32>) -> Cell {
    value.map_or(Cell::Empty, |y| Cell::Int(i64::from(y)))
}

fn write_authors(ws: &mut Worksheet, authors: &[AuthorExportRow]) -> ExportResult<()> {
    let rows: Vec<Vec<String>> = authors
        .iter()
        .map(|a| {
            vec![
                a.author.clone(),
                a.documents.to_string(),
                a.citations.to_string(),
                a.h.to_string(),
                a.g.to_string(),
                format!("{:.3}", a.m),
                format!("{:.3}", a.e),
                a.hi_norm.to_string(),
                format!("{:.3}", a.awcr),
            ]
        })
        .collect();
    let cells: Vec<Vec<Cell>> = authors
        .iter()
        .map(|a| {
            vec![
                Cell::Text,
                Cell::Int(a.documents),
                Cell::Int(a.citations),
                Cell::Int(a.h),
                Cell::Int(a.g),
                Cell::Float(a.m),
                Cell::Float(a.e),
                Cell::Int(a.hi_norm),
                Cell::Float(a.awcr),
            ]
        })
        .collect();
    write_table(
        ws,
        &[
            "author",
            "documents",
            "citations",
            "h",
            "g",
            "m",
            "e",
            "hI_norm",
            "AWCR",
        ],
        &[
            ColKind::Text,
            ColKind::Int,
            ColKind::Int,
            ColKind::Int,
            ColKind::Int,
            ColKind::Float3,
            ColKind::Float3,
            ColKind::Int,
            ColKind::Float3,
        ],
        &rows,
        &cells,
    )?;
    Ok(())
}

fn write_sources(ws: &mut Worksheet, sources: &[SourceExportRow]) -> ExportResult<()> {
    let rows: Vec<Vec<String>> = sources
        .iter()
        .map(|s| {
            vec![
                s.source.clone(),
                s.documents.to_string(),
                s.citations.to_string(),
                s.bradford_zone.to_string(),
                s.watchlist_badge.clone(),
            ]
        })
        .collect();
    let cells: Vec<Vec<Cell>> = sources
        .iter()
        .map(|s| {
            vec![
                Cell::Text,
                Cell::Int(s.documents),
                Cell::Int(s.citations),
                Cell::Int(s.bradford_zone),
                Cell::Text,
            ]
        })
        .collect();
    write_table(
        ws,
        &[
            "source",
            "documents",
            "citations",
            "bradford_zone",
            "watchlist_badge",
        ],
        &[
            ColKind::Text,
            ColKind::Int,
            ColKind::Int,
            ColKind::Int,
            ColKind::Text,
        ],
        &rows,
        &cells,
    )?;
    Ok(())
}

fn write_countries(ws: &mut Worksheet, countries: &[CountryExportRow]) -> ExportResult<()> {
    let rows: Vec<Vec<String>> = countries
        .iter()
        .map(|c| {
            vec![
                c.country_iso.clone(),
                c.documents.to_string(),
                c.citations.to_string(),
                c.scp.to_string(),
                c.mcp.to_string(),
                format!("{:.1}%", c.pct_mcp * 100.0),
            ]
        })
        .collect();
    let cells: Vec<Vec<Cell>> = countries
        .iter()
        .map(|c| {
            vec![
                Cell::Text,
                Cell::Int(c.documents),
                Cell::Int(c.citations),
                Cell::Int(c.scp),
                Cell::Int(c.mcp),
                Cell::Float(c.pct_mcp),
            ]
        })
        .collect();
    write_table(
        ws,
        &[
            "country_iso",
            "documents",
            "citations",
            "scp",
            "mcp",
            "pct_mcp",
        ],
        &[
            ColKind::Text,
            ColKind::Int,
            ColKind::Int,
            ColKind::Int,
            ColKind::Int,
            ColKind::Pct,
        ],
        &rows,
        &cells,
    )?;
    Ok(())
}

fn write_clusters(ws: &mut Worksheet, clusters: &[ClusterExportRow]) -> ExportResult<()> {
    let rows: Vec<Vec<String>> = clusters
        .iter()
        .map(|c| {
            vec![
                c.cluster_id.clone(),
                c.size.to_string(),
                c.top_terms.clone(),
                format!("{:.3}", c.centrality),
                format!("{:.3}", c.density),
                c.quadrant.clone(),
            ]
        })
        .collect();
    let cells: Vec<Vec<Cell>> = clusters
        .iter()
        .map(|c| {
            vec![
                Cell::Text,
                Cell::Int(c.size),
                Cell::Text,
                Cell::Float(c.centrality),
                Cell::Float(c.density),
                Cell::Text,
            ]
        })
        .collect();
    write_table(
        ws,
        &[
            "cluster_id",
            "size",
            "top_terms",
            "callon_centrality",
            "callon_density",
            "quadrant",
        ],
        &[
            ColKind::Text,
            ColKind::Int,
            ColKind::Text,
            ColKind::Float3,
            ColKind::Float3,
            ColKind::Text,
        ],
        &rows,
        &cells,
    )?;
    Ok(())
}

fn write_sna(ws: &mut Worksheet, sna: &[SnaExportRow]) -> ExportResult<()> {
    let rows: Vec<Vec<String>> = sna
        .iter()
        .map(|n| {
            vec![
                n.node.clone(),
                n.cluster.clone(),
                n.degree.to_string(),
                format!("{:.3}", n.strength),
                format!("{:.3}", n.betweenness),
                format!("{:.3}", n.closeness),
                format!("{:.3}", n.pagerank),
                n.k_core.to_string(),
                format!("{:.3}", n.constraint),
            ]
        })
        .collect();
    let cells: Vec<Vec<Cell>> = sna
        .iter()
        .map(|n| {
            vec![
                Cell::Text,
                Cell::Text,
                Cell::Int(n.degree),
                Cell::Float(n.strength),
                Cell::Float(n.betweenness),
                Cell::Float(n.closeness),
                Cell::Float(n.pagerank),
                Cell::Int(n.k_core),
                Cell::Float(n.constraint),
            ]
        })
        .collect();
    let last_row = write_table(
        ws,
        &[
            "node",
            "cluster",
            "degree",
            "strength",
            "betweenness",
            "closeness",
            "pagerank",
            "k_core",
            "constraint",
        ],
        &[
            ColKind::Text,
            ColKind::Text,
            ColKind::Int,
            ColKind::Float3,
            ColKind::Float3,
            ColKind::Float3,
            ColKind::Float3,
            ColKind::Int,
            ColKind::Float3,
        ],
        &rows,
        &cells,
    )?;
    // Soft amber for influential brokers (betweenness above 0.05).
    add_rule(
        ws,
        1,
        4,
        last_row,
        ConditionalFormatCellRule::GreaterThan(0.05),
        &soft_amber_format(),
    )?;
    Ok(())
}

fn write_dedup(ws: &mut Worksheet, dedup: &[DedupExportRow]) -> ExportResult<()> {
    let rows: Vec<Vec<String>> = dedup
        .iter()
        .map(|d| {
            vec![
                d.merged_id.clone(),
                d.kept_id.clone(),
                format!("{:.3}", d.similarity),
                d.reason.clone(),
            ]
        })
        .collect();
    let cells: Vec<Vec<Cell>> = dedup
        .iter()
        .map(|d| {
            vec![
                Cell::Text,
                Cell::Text,
                Cell::Float(d.similarity),
                Cell::Text,
            ]
        })
        .collect();
    write_table(
        ws,
        &["merged_id", "kept_id", "similarity", "reason"],
        &[ColKind::Text, ColKind::Text, ColKind::Float3, ColKind::Text],
        &rows,
        &cells,
    )?;
    Ok(())
}

fn write_prisma(
    ws: &mut Worksheet,
    stages: &[(String, i64)],
    meta: &[MetaStudyRow],
) -> ExportResult<()> {
    let header_fmt = header_format();
    let mut widths: Vec<usize> = vec![6, 12, 12, 12, 14];
    let mut note_width = |ws_col: usize, text: &str| {
        let len = text.chars().count();
        if len > widths[ws_col] {
            widths[ws_col] = len;
        }
    };
    note_width(0, "stage");
    note_width(1, "n");
    ws.write_string_with_format(0, 0, "stage", &header_fmt)?;
    ws.write_string_with_format(0, 1, "n", &header_fmt)?;
    for (i, (label, n)) in stages.iter().enumerate() {
        let row = (i + 1) as u32;
        ws.write_string(row, 0, label.as_str())?;
        ws.write_number_with_format(row, 1, *n as f64, &int_format())?;
        note_width(0, label);
        note_width(1, &n.to_string());
    }
    let stage_last = stages.len() as u32;
    ws.set_freeze_panes(1, 0)?;
    ws.autofilter(0, 0, stage_last, 1)?;

    if !meta.is_empty() {
        let head_row = stage_last + 2;
        for (c, header) in ["study", "effect", "ci_low", "ci_high", "rob"]
            .iter()
            .enumerate()
        {
            ws.write_string_with_format(head_row, c as u16, *header, &header_fmt)?;
            note_width(c, header);
        }
        for (i, study) in meta.iter().enumerate() {
            let row = head_row + 1 + i as u32;
            ws.write_string(row, 0, study.study.as_str())?;
            note_width(0, &study.study);
            for (c, value) in [
                (1u16, study.effect),
                (2u16, study.ci_low),
                (3u16, study.ci_high),
            ] {
                if let Some(v) = value {
                    ws.write_number_with_format(row, c, v, &float_format())?;
                    note_width(usize::from(c), &format!("{v:.3}"));
                }
            }
            if !study.rob.is_empty() {
                ws.write_string(row, 4, study.rob.as_str())?;
                note_width(4, &study.rob);
            }
        }
        let first = head_row + 1;
        let last = head_row + meta.len() as u32;
        add_rule(
            ws,
            first,
            4,
            last,
            ConditionalFormatCellRule::EqualTo("High"),
            &soft_red_format(),
        )?;
        add_rule(
            ws,
            first,
            4,
            last,
            ConditionalFormatCellRule::EqualTo("Low"),
            &soft_green_format(),
        )?;
    }
    for (c, width) in widths.iter().enumerate() {
        let bounded = (*width + 2).clamp(MIN_WIDTH, MAX_WIDTH);
        ws.set_column_width(c as u16, bounded as f64)?;
    }
    Ok(())
}

fn validate(data: &WorkbookData) -> ExportResult<()> {
    for country in &data.countries {
        if !(0.0..=1.0).contains(&country.pct_mcp) {
            return Err(ExportError::InvalidInput(format!(
                "pct_mcp {} for {} is outside 0.0..=1.0",
                country.pct_mcp, country.country_iso
            )));
        }
    }
    for row in &data.dedup {
        if !(0.0..=1.0).contains(&row.similarity) {
            return Err(ExportError::InvalidInput(format!(
                "similarity {} for {} is outside 0.0..=1.0",
                row.similarity, row.merged_id
            )));
        }
    }
    Ok(())
}

/// Build the nine-sheet workbook and return its `.xlsx` bytes.
///
/// The caller controls determinism: `summary.generated_on` and
/// `summary.seed` are written verbatim; no clock is read here.
pub fn build_workbook(data: &WorkbookData) -> ExportResult<Vec<u8>> {
    validate(data)?;
    let mut workbook = Workbook::new();
    {
        let ws = workbook.add_worksheet();
        ws.set_name(SHEET_NAMES[0])?;
        write_summary(ws, &data.summary)?;
    }
    {
        let ws = workbook.add_worksheet();
        ws.set_name(SHEET_NAMES[1])?;
        write_papers(ws, &data.papers)?;
    }
    {
        let ws = workbook.add_worksheet();
        ws.set_name(SHEET_NAMES[2])?;
        write_authors(ws, &data.authors)?;
    }
    {
        let ws = workbook.add_worksheet();
        ws.set_name(SHEET_NAMES[3])?;
        write_sources(ws, &data.sources)?;
    }
    {
        let ws = workbook.add_worksheet();
        ws.set_name(SHEET_NAMES[4])?;
        write_countries(ws, &data.countries)?;
    }
    {
        let ws = workbook.add_worksheet();
        ws.set_name(SHEET_NAMES[5])?;
        write_clusters(ws, &data.clusters)?;
    }
    {
        let ws = workbook.add_worksheet();
        ws.set_name(SHEET_NAMES[6])?;
        write_sna(ws, &data.sna)?;
    }
    {
        let ws = workbook.add_worksheet();
        ws.set_name(SHEET_NAMES[7])?;
        write_dedup(ws, &data.dedup)?;
    }
    {
        let ws = workbook.add_worksheet();
        ws.set_name(SHEET_NAMES[8])?;
        write_prisma(ws, &data.prisma_stages, &data.meta_studies)?;
    }
    Ok(workbook.save_to_buffer()?)
}

/// Build the workbook and write it to `path` (parent must exist).
pub fn write_workbook(data: &WorkbookData, path: &Path) -> ExportResult<()> {
    let bytes = build_workbook(data)?;
    std::fs::write(path, bytes)?;
    Ok(())
}

/// Escape a string for HTML text/attribute content.
fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Render Table 1 as a self-contained HTML `<table>` fragment (no external
/// assets), ready to paste into MS Word / LibreOffice Writer.
pub fn export_table1_html(rows: &[Table1Row]) -> String {
    let mut out = String::from(
        "<table>\n<thead><tr><th>Study</th><th>Year</th><th>Country</th>\
         <th>Sample</th><th>Method</th><th>Quality</th></tr></thead>\n<tbody>\n",
    );
    for row in rows {
        let year = row.year.map_or_else(String::new, |y| y.to_string());
        out.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            html_escape(&row.study),
            html_escape(&year),
            html_escape(&row.country),
            html_escape(&row.sample),
            html_escape(&row.method),
            html_escape(&row.quality),
        ));
    }
    out.push_str("</tbody>\n</table>\n");
    out
}

/// Sanitise one TSV cell: collapse tabs/newlines to spaces and neutralise a
/// leading formula trigger (`=`, `+`, `-`, `@`) for spreadsheet pasting.
fn tsv_cell(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| {
            if matches!(c, '\t' | '\n' | '\r') {
                ' '
            } else {
                c
            }
        })
        .collect();
    if matches!(cleaned.chars().next(), Some('=' | '+' | '-' | '@')) {
        format!("'{cleaned}")
    } else {
        cleaned
    }
}

/// Render Table 1 as tab-separated text with a header row, ready to paste
/// into Word / LibreOffice Writer (cells are space-collapsed and
/// formula-escaped so a pasted `=cmd` stays inert).
pub fn export_table1_tsv(rows: &[Table1Row]) -> String {
    let mut out = String::from("Study\tYear\tCountry\tSample\tMethod\tQuality\n");
    for row in rows {
        let year = row.year.map_or_else(String::new, |y| y.to_string());
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\n",
            tsv_cell(&row.study),
            tsv_cell(&year),
            tsv_cell(&row.country),
            tsv_cell(&row.sample),
            tsv_cell(&row.method),
            tsv_cell(&row.quality),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use calamine::{Data, Reader, Xlsx};

    fn sample_data() -> WorkbookData {
        WorkbookData {
            summary: SummaryInfo {
                project_title: "AI Education SLR".to_string(),
                project_id: "ai-edu-2026".to_string(),
                generated_on: "2026-12-28".to_string(),
                seed: Some(42),
                total_records: 3,
                parameters: vec![("topics_k".to_string(), "8".to_string())],
                doctor_warnings: vec!["2 records without DOI".to_string()],
            },
            papers: vec![
                PaperExportRow {
                    title: "=2+5+cmd|' /C calc'!A0".to_string(),
                    doi: Some("10.1000/evil".to_string()),
                    year: Some(2024),
                    venue: Some("Journal of Tests".to_string()),
                    citations: 17,
                    oa_status: "closed".to_string(),
                    is_retracted: true,
                    screening_ta: "include".to_string(),
                    screening_ft: "exclude".to_string(),
                    reason: "wrong population".to_string(),
                },
                PaperExportRow {
                    title: "Normal paper <b>&amp;</b>".to_string(),
                    doi: None,
                    year: None,
                    venue: None,
                    citations: 0,
                    oa_status: "gold".to_string(),
                    is_retracted: false,
                    screening_ta: "unscreened".to_string(),
                    screening_ft: "unscreened".to_string(),
                    reason: String::new(),
                },
            ],
            authors: vec![AuthorExportRow {
                author: "Doe, Jane".to_string(),
                documents: 2,
                citations: 17,
                h: 2,
                g: 2,
                m: 0.667,
                e: 1.414,
                hi_norm: 1,
                awcr: 5.25,
            }],
            sources: vec![SourceExportRow {
                source: "Journal of Tests".to_string(),
                documents: 2,
                citations: 17,
                bradford_zone: 1,
                watchlist_badge: String::new(),
            }],
            countries: vec![CountryExportRow {
                country_iso: "ID".to_string(),
                documents: 2,
                citations: 17,
                scp: 1,
                mcp: 1,
                pct_mcp: 0.5,
            }],
            clusters: vec![ClusterExportRow {
                cluster_id: "C1".to_string(),
                size: 4,
                top_terms: "ai; ethics".to_string(),
                centrality: 0.75,
                density: 0.5,
                quadrant: "motor".to_string(),
            }],
            sna: vec![SnaExportRow {
                node: "Doe, Jane".to_string(),
                cluster: "C1".to_string(),
                degree: 3,
                strength: 4.5,
                betweenness: 0.25,
                closeness: 0.6,
                pagerank: 0.11,
                k_core: 2,
                constraint: 0.4,
            }],
            dedup: vec![DedupExportRow {
                merged_id: "p2".to_string(),
                kept_id: "p1".to_string(),
                similarity: 1.0,
                reason: "DOI".to_string(),
            }],
            prisma_stages: vec![
                ("Records identified".to_string(), 120),
                ("Records after duplicates removed".to_string(), 98),
                ("Studies included".to_string(), 12),
            ],
            meta_studies: vec![MetaStudyRow {
                study: "Doe 2024".to_string(),
                effect: Some(0.42),
                ci_low: Some(0.1),
                ci_high: Some(0.74),
                rob: "High".to_string(),
            }],
        }
    }

    fn read(bytes: &[u8]) -> Xlsx<std::io::Cursor<&[u8]>> {
        Xlsx::new(std::io::Cursor::new(bytes)).expect("read back workbook")
    }

    fn cell_text(range: &calamine::Range<Data>, row: usize, col: usize) -> String {
        match range.get((row, col)) {
            Some(Data::String(s)) => s.clone(),
            Some(Data::Int(i)) => i.to_string(),
            Some(Data::Float(f)) => f.to_string(),
            Some(Data::Bool(b)) => b.to_string(),
            _ => String::new(),
        }
    }

    #[test]
    fn data_sheets_freeze_the_header_row() {
        use std::io::Read as _;
        let bytes = build_workbook(&sample_data()).expect("build");
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("open zip");
        // Papers is the second worksheet written (Summary is first); its XML
        // must carry the frozen row-1 pane and an autofilter.
        let mut xml = String::new();
        archive
            .by_name("xl/worksheets/sheet2.xml")
            .expect("papers sheet xml")
            .read_to_string(&mut xml)
            .expect("read sheet xml");
        assert!(
            xml.contains("state=\"frozen\""),
            "papers sheet lacks frozen pane"
        );
        assert!(xml.contains("ySplit=\"1\""), "papers sheet lacks ySplit=1");
        assert!(
            xml.contains("topLeftCell=\"A2\""),
            "papers sheet lacks topLeftCell A2"
        );
        assert!(xml.contains("<autoFilter"), "papers sheet lacks autofilter");
    }

    #[test]
    fn workbook_has_nine_sheets_in_spec_order() {
        let bytes = build_workbook(&sample_data()).expect("build");
        let wb = read(&bytes);
        let names: Vec<String> = wb.sheet_names().iter().map(|s| s.to_string()).collect();
        let expected: Vec<String> = SHEET_NAMES.iter().map(|s| s.to_string()).collect();
        assert_eq!(names, expected);
    }

    #[test]
    fn formula_like_title_stays_an_inert_string() {
        let bytes = build_workbook(&sample_data()).expect("build");
        let mut wb = read(&bytes);
        let papers = wb.worksheet_range("Papers").expect("papers sheet");
        // Header row.
        assert_eq!(cell_text(&papers, 0, 0), "title");
        assert_eq!(cell_text(&papers, 0, 6), "is_retracted");
        // The hostile title must come back as a string, never a formula.
        match papers.get((1, 0)) {
            Some(Data::String(s)) => assert!(s.starts_with('='), "title={s}"),
            other => panic!("expected string cell, got {other:?}"),
        }
        // Typed cells: year/citations numeric, retraction boolean.
        assert_eq!(papers.get((1, 2)), Some(&Data::Float(2024.0)));
        assert_eq!(papers.get((1, 4)), Some(&Data::Float(17.0)));
        assert_eq!(papers.get((1, 6)), Some(&Data::Bool(true)));
        assert_eq!(papers.get((2, 6)), Some(&Data::Bool(false)));
        // Missing optionals stay empty.
        assert_eq!(cell_text(&papers, 2, 1), "");
        assert_eq!(cell_text(&papers, 2, 2), "");
    }

    #[test]
    fn summary_carries_seed_warnings_and_params() {
        let bytes = build_workbook(&sample_data()).expect("build");
        let mut wb = read(&bytes);
        let summary = wb.worksheet_range("Summary").expect("summary sheet");
        assert_eq!(cell_text(&summary, 0, 0), "Item");
        // Rows: 1 title, 2 id, 3 generated, 4 seed, 5 total, 6 parameter,
        // 7 warning count, 8 warning text (0-based, header is row 0).
        assert_eq!(cell_text(&summary, 4, 0), "Seed");
        assert_eq!(cell_text(&summary, 4, 1), "42");
        assert_eq!(cell_text(&summary, 5, 0), "Total records");
        assert_eq!(cell_text(&summary, 6, 0), "topics_k");
        assert_eq!(cell_text(&summary, 6, 1), "8");
        assert_eq!(cell_text(&summary, 7, 0), "Data Doctor warnings");
        assert_eq!(cell_text(&summary, 7, 1), "1");
        assert_eq!(cell_text(&summary, 8, 0), "Data Doctor warning");
        assert_eq!(cell_text(&summary, 8, 1), "2 records without DOI");
    }

    #[test]
    fn prisma_and_meta_sections_render() {
        let bytes = build_workbook(&sample_data()).expect("build");
        let mut wb = read(&bytes);
        let prisma = wb.worksheet_range("PRISMA_&_Meta").expect("prisma sheet");
        assert_eq!(cell_text(&prisma, 0, 0), "stage");
        assert_eq!(cell_text(&prisma, 1, 0), "Records identified");
        assert_eq!(prisma.get((1, 1)), Some(&Data::Float(120.0)));
        // Meta header after the blank separator row (stage_last=3 -> row 5).
        assert_eq!(cell_text(&prisma, 5, 0), "study");
        assert_eq!(cell_text(&prisma, 5, 4), "rob");
        assert_eq!(cell_text(&prisma, 6, 0), "Doe 2024");
        assert_eq!(cell_text(&prisma, 6, 4), "High");
    }

    #[test]
    fn empty_workbook_still_has_nine_sheets() {
        let data = WorkbookData {
            summary: SummaryInfo {
                project_title: "Empty".to_string(),
                project_id: "empty".to_string(),
                generated_on: "2026-12-28".to_string(),
                ..Default::default()
            },
            ..Default::default()
        };
        let bytes = build_workbook(&data).expect("build empty");
        let mut wb = read(&bytes);
        assert_eq!(wb.sheet_names().len(), 9);
        let papers = wb.worksheet_range("Papers").expect("papers");
        assert_eq!(papers.height(), 1); // header only
        let summary = wb.worksheet_range("Summary").expect("summary");
        assert_eq!(cell_text(&summary, 4, 1), "not set");
    }

    #[test]
    fn out_of_range_fractions_are_rejected() {
        let mut data = sample_data();
        data.countries[0].pct_mcp = 1.5;
        assert!(matches!(
            build_workbook(&data),
            Err(ExportError::InvalidInput(_))
        ));
        let mut data = sample_data();
        data.dedup[0].similarity = -0.1;
        assert!(matches!(
            build_workbook(&data),
            Err(ExportError::InvalidInput(_))
        ));
    }

    #[test]
    fn table1_html_escapes_cells() {
        let rows = vec![Table1Row {
            study: "Doe <2024> & 'Co'".to_string(),
            year: Some(2024),
            country: "ID".to_string(),
            sample: "n = 120".to_string(),
            method: "RCT".to_string(),
            quality: "CASP 8/10".to_string(),
        }];
        let html = export_table1_html(&rows);
        assert!(html.contains("<table>"), "html={html}");
        assert!(
            html.contains("Doe &lt;2024&gt; &amp; &#39;Co&#39;"),
            "html={html}"
        );
        assert!(html.contains("<td>2024</td>"), "html={html}");
        assert!(html.contains("<th>Quality</th>"), "html={html}");
    }

    #[test]
    fn table1_tsv_sanitizes_and_escapes_formulas() {
        let rows = vec![
            Table1Row {
                study: "=cmd|' /C calc'!A0".to_string(),
                year: Some(2023),
                country: "ID\t<evil>".to_string(),
                sample: "line1\nline2".to_string(),
                method: "Survey".to_string(),
                quality: String::new(),
            },
            Table1Row {
                study: "Plain 2024".to_string(),
                ..Default::default()
            },
        ];
        let tsv = export_table1_tsv(&rows);
        let lines: Vec<&str> = tsv.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "Study\tYear\tCountry\tSample\tMethod\tQuality");
        assert!(lines[1].starts_with("'="), "line={}", lines[1]);
        assert!(!lines[1].contains('\n'), "embedded newline survived");
        assert_eq!(lines[1].split('\t').count(), 6);
        assert!(lines[2].starts_with("Plain 2024\t"), "line={}", lines[2]);
    }
}
