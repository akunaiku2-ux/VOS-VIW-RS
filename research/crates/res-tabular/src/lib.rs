//! `res-tabular` — tabular import for Chart Studio and the Data Doctor
//! (addendum v1.1: T4-01, T4-02).
//!
//! Loads user research datasets (CSV/TSV, Excel/OpenDocument
//! spreadsheets, and Stata `.dta` files) into an in-memory typed
//! table with per-column type detection, a bounded preview, and
//! strict resource caps. Stata `.dta` format 118 is read by a
//! dependency-free native reader (missing codes `.`/`.a`-`.z` map
//! to `Cell::Missing`); SPSS `.sav` native reading is not yet
//! implemented and `.por` is unsupported — both fail with precise
//! typed errors.
//!
//! Safety posture for untrusted user files (ADD-HC-03, ADD-HC-08):
//!
//! * hard byte cap of 50 MiB on the source document, checked before any
//!   parsing (legacy `.xls` OLE2 parsing is the historically exposed
//!   surface, RUSTSEC-2026-0436);
//! * row [`MAX_ROWS`] and column [`MAX_COLS`] caps;
//! * no `unwrap`/`panic` on user-controlled data — every malformed file
//!   produces a typed [`TabularError`];
//! * formula cells evaluate to their cached values only; nothing is
//!   executed.

use std::collections::BTreeMap;
use thiserror::Error;

mod statistical;

/// Feature identifiers owned by this crate.
pub const MODULE_IDS: [&str; 2] = ["T4-01", "T4-02"];

/// Maximum accepted source size in bytes (50 MiB, ADD-HC-03).
pub const MAX_SOURCE_BYTES: usize = 50 * 1024 * 1024;

/// Maximum number of data rows kept after import.
pub const MAX_ROWS: usize = 200_000;

/// Maximum number of columns kept after import.
pub const MAX_COLS: usize = 500;

/// Rows returned by [`Table::preview`].
pub const PREVIEW_ROWS: usize = 100;

/// Errors for tabular import.
#[derive(Debug, Error)]
pub enum TabularError {
    /// Input violates a documented precondition (oversize, caps, …).
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The document could not be decoded as the detected format.
    #[error("parse error: {0}")]
    Parse(String),
}

/// Detected logical type of a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnType {
    /// Whole numbers (`42`, `-7`).
    Integer,
    /// Decimal numbers (`3.14`, `1e3`).
    Numeric,
    /// ISO dates or datetimes (`2024-01-31`, `2024-01-31T10:30:00`).
    Date,
    /// Booleans (`true`/`false`, `TRUE`/`FALSE`).
    Boolean,
    /// Few distinct text values (at most [`CATEGORICAL_MAX_DISTINCT`]).
    Categorical,
    /// Free text.
    Text,
    /// No non-missing values observed.
    Missing,
}

impl ColumnType {
    /// Stable lowercase key used in JSON metadata.
    pub fn as_str(self) -> &'static str {
        match self {
            ColumnType::Integer => "integer",
            ColumnType::Numeric => "numeric",
            ColumnType::Date => "date",
            ColumnType::Boolean => "boolean",
            ColumnType::Categorical => "categorical",
            ColumnType::Text => "text",
            ColumnType::Missing => "missing",
        }
    }
}

/// Distinct-value ceiling for [`ColumnType::Categorical`].
pub const CATEGORICAL_MAX_DISTINCT: usize = 32;

/// One cell of an imported table.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    /// Empty / not available.
    Missing,
    /// Whole number.
    Integer(i64),
    /// Decimal number.
    Numeric(f64),
    /// Calendar date or datetime, kept in ISO text form.
    Date(String),
    /// Boolean.
    Boolean(bool),
    /// Text.
    Text(String),
}

impl Cell {
    /// Display text for previews (missing renders empty).
    pub fn display(&self) -> String {
        match self {
            Cell::Missing => String::new(),
            Cell::Integer(value) => value.to_string(),
            Cell::Numeric(value) => format_float(*value),
            Cell::Date(text) | Cell::Text(text) => text.clone(),
            Cell::Boolean(value) => value.to_string(),
        }
    }

    /// Numeric coercion used by statistics (`None` for non-numbers).
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Cell::Integer(value) => Some(*value as f64),
            Cell::Numeric(value) => Some(*value),
            _ => None,
        }
    }
}

/// Format a finite float without exponent noise for preview text.
fn format_float(value: f64) -> String {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 1.0e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// Column descriptor produced during import.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// Header name (trimmed, deduplicated).
    pub name: String,
    /// Detected type.
    pub column_type: ColumnType,
    /// Number of missing cells in the kept rows.
    pub missing_count: usize,
    /// Distinct non-missing values, capped at [`DISTINCT_SAMPLE_CAP`].
    pub distinct_count: usize,
}

/// Cap for distinct-value counting per column.
pub const DISTINCT_SAMPLE_CAP: usize = 10_000;

/// A fully imported table.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// Source format label (`csv`, `tsv`, `xlsx`, `xls`, `ods`, …).
    pub source_format: String,
    /// Sheet name for spreadsheet sources.
    pub sheet_name: Option<String>,
    /// Column descriptors.
    pub columns: Vec<Column>,
    /// Data rows (row-major, each row aligned with `columns`).
    pub rows: Vec<Vec<Cell>>,
    /// True when rows beyond [`MAX_ROWS`] were dropped.
    pub truncated: bool,
    /// Variable/value labels carried by statistical-package sources.
    pub variable_labels: BTreeMap<String, String>,
}

impl Table {
    /// First [`PREVIEW_ROWS`] rows for a grid preview.
    pub fn preview(&self) -> &[Vec<Cell>] {
        let end = self.rows.len().min(PREVIEW_ROWS);
        &self.rows[..end]
    }

    /// Column index by exact (trimmed) header name.
    pub fn column_index(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|column| column.name == name)
    }

    /// JSON metadata block for persistence in `studio_datasets`.
    pub fn to_json(&self) -> String {
        let mut cols = String::from("[");
        for (index, column) in self.columns.iter().enumerate() {
            if index > 0 {
                cols.push(',');
            }
            cols.push_str(&format!(
                "{{\"name\":{},\"type\":\"{}\",\"missing\":{},\"distinct\":{}}}",
                json_str(&column.name),
                column.column_type.as_str(),
                column.missing_count,
                column.distinct_count
            ));
        }
        cols.push(']');
        let sheet = match &self.sheet_name {
            Some(name) => json_str(name),
            None => "null".to_string(),
        };
        format!(
            "{{\"source_format\":{},\"sheet\":{},\"rows\":{},\"truncated\":{},\"columns\":{}}}",
            json_str(&self.source_format),
            sheet,
            self.rows.len(),
            self.truncated,
            cols
        )
    }
}

/// Minimal JSON string escaping for metadata output.
fn json_str(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Detect the spreadsheet family from the leading magic bytes.
///
/// OpenXML (`.xlsx`) and OpenDocument (`.ods`) are both ZIP containers
/// (`PK\x03\x04`); `.xls` is an OLE2 compound file
/// (`D0 CF 11 E0 A1 B1 1A E1`). Returns `None` for anything else.
pub fn sniff_spreadsheet(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"PK\x03\x04") {
        Some("zip")
    } else if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        Some("xls")
    } else {
        None
    }
}

/// Detect a statistical-package source from its leading magic bytes
/// (`<stata_dta>` → `"dta"`, `$FL2` → `"sav"`); `None` otherwise.
pub fn sniff_statistical(bytes: &[u8]) -> Option<&'static str> {
    statistical::sniff(bytes)
}

/// List the sheet names of a spreadsheet source (xlsx/xlsm/xlsb/ods/
/// xls) without importing rows. The format comes from `format` when
/// it names a spreadsheet kind, otherwise it is sniffed from the
/// magic bytes (OLE2 → xls; ZIP containers use the OpenXML reader,
/// exactly as [`import_bytes`] dispatches). The same 50 MiB source
/// cap as import applies.
pub fn list_sheets(bytes: &[u8], format: Option<&str>) -> Result<Vec<String>, TabularError> {
    use calamine::Reader as _;
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err(TabularError::InvalidInput(format!(
            "source is {} bytes, exceeds the {} byte cap",
            bytes.len(),
            MAX_SOURCE_BYTES
        )));
    }
    if bytes.is_empty() {
        return Err(TabularError::InvalidInput("source is empty".to_string()));
    }
    let is_ole2 = bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    let hinted = format
        .map(str::trim)
        .filter(|value| !value.is_empty() && is_spreadsheet_hint(value));
    let key = match hinted {
        Some(value) => normalize_spreadsheet_hint(value),
        None => match sniff_spreadsheet(bytes) {
            Some(kind) => normalize_spreadsheet_hint(kind),
            None => {
                return Err(TabularError::InvalidInput(
                    "list_sheets requires a spreadsheet source (xlsx/xlsm/xlsb/ods/xls)"
                        .to_string(),
                ));
            }
        },
    };
    let cursor = std::io::Cursor::new(bytes);
    let names: Vec<String> = if is_ole2 {
        calamine::Xls::new(cursor)
            .map_err(|error| TabularError::Parse(format!("xls: {error}")))?
            .sheet_names()
            .to_vec()
    } else if key == "ods" {
        calamine::Ods::new(cursor)
            .map_err(|error| TabularError::Parse(format!("ods: {error}")))?
            .sheet_names()
            .to_vec()
    } else if key == "xlsb" {
        calamine::Xlsb::new(cursor)
            .map_err(|error| TabularError::Parse(format!("xlsb: {error}")))?
            .sheet_names()
            .to_vec()
    } else {
        calamine::Xlsx::new(cursor)
            .map_err(|error| TabularError::Parse(format!("xlsx: {error}")))?
            .sheet_names()
            .to_vec()
    };
    if names.is_empty() {
        return Err(TabularError::Parse(
            "spreadsheet contains no sheets".to_string(),
        ));
    }
    Ok(names)
}

/// Import options.
#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    /// Requested source format override (`csv`, `tsv`, `xlsx`, `xls`,
    /// `ods`, `dta`, `sav`, `por`); `None` auto-detects.
    pub format: Option<String>,
    /// Spreadsheet sheet to read; `None` reads the first sheet.
    pub sheet: Option<String>,
    /// CSV/TSV delimiter override (byte).
    pub delimiter: Option<u8>,
    /// CSV header mode: `Some(true)` = first row is the header.
    pub has_header: Option<bool>,
}

/// Import a table from raw bytes.
///
/// The format is auto-detected from magic bytes for spreadsheets and
/// statistical packages and from the [`ImportOptions::format`] hint
/// (or extension-like label) otherwise; CSV/TSV falls back with
/// delimiter sniffing. Stata `.dta` (format 118) is read natively;
/// `.sav` and `.por` produce precise typed errors.
pub fn import_bytes(bytes: &[u8], options: &ImportOptions) -> Result<Table, TabularError> {
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err(TabularError::InvalidInput(format!(
            "source is {} bytes, exceeds the {} byte cap",
            bytes.len(),
            MAX_SOURCE_BYTES
        )));
    }
    if bytes.is_empty() {
        return Err(TabularError::InvalidInput("source is empty".to_string()));
    }
    let hint = options
        .format
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match hint {
        Some("csv") => import_delimited(bytes, b',', options),
        Some("tsv") => import_delimited(bytes, b'\t', options),
        Some(f) if is_spreadsheet_hint(f) => {
            import_spreadsheet(bytes, options, Some(normalize_spreadsheet_hint(f)))
        }
        Some("dta") => statistical::import_dta(bytes),
        Some("sav") => Err(TabularError::InvalidInput(
            statistical::SAV_MESSAGE.to_string(),
        )),
        Some("por") => Err(TabularError::InvalidInput(
            statistical::POR_MESSAGE.to_string(),
        )),
        Some(other) => Err(TabularError::InvalidInput(format!(
            "unsupported source format '{other}'"
        ))),
        None => match sniff_statistical(bytes) {
            Some("dta") => statistical::import_dta(bytes),
            Some("sav") => Err(TabularError::InvalidInput(
                statistical::SAV_MESSAGE.to_string(),
            )),
            _ => {
                if let Some(kind) = sniff_spreadsheet(bytes) {
                    import_spreadsheet(bytes, options, Some(normalize_spreadsheet_hint(kind)))
                } else {
                    import_delimited_auto(bytes, options)
                }
            }
        },
    }
}

fn is_spreadsheet_hint(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "xlsx" | "xlsm" | "xlsb" | "xltx" | "ods" | "xls"
    )
}

fn normalize_spreadsheet_hint(value: &str) -> String {
    match value.to_ascii_lowercase().as_str() {
        "zip" => "xlsx".to_string(),
        other => other.to_string(),
    }
}

/// Import via a delimited-text reader (csv crate).
fn import_delimited(
    bytes: &[u8],
    delimiter: u8,
    options: &ImportOptions,
) -> Result<Table, TabularError> {
    let text = decode_text(bytes);
    let has_header = options.has_header.unwrap_or(true);
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut raw_rows: Vec<Vec<String>> = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|error| TabularError::Parse(error.to_string()))?;
        raw_rows.push(record.iter().map(str::to_string).collect());
        if raw_rows.len() > MAX_ROWS + 1 {
            break;
        }
    }
    let format = if delimiter == b'\t' { "tsv" } else { "csv" };
    build_table(raw_rows, has_header, format, None)
}

/// Auto-detect the delimiter from the first line, then parse as CSV.
fn import_delimited_auto(bytes: &[u8], options: &ImportOptions) -> Result<Table, TabularError> {
    let delimiter = options.delimiter.unwrap_or_else(|| sniff_delimiter(bytes));
    import_delimited(bytes, delimiter, options)
}

/// Pick the most frequent candidate delimiter outside quotes.
fn sniff_delimiter(bytes: &[u8]) -> u8 {
    let text = decode_text(bytes);
    let first_line = text.lines().next().unwrap_or("");
    let mut best = b',';
    let mut best_count = 0usize;
    for candidate in *b",;\t|" {
        let count = first_line.bytes().filter(|byte| *byte == candidate).count();
        if count > best_count {
            best_count = count;
            best = candidate;
        }
    }
    best
}

/// Decode bytes as UTF-8 (BOM aware), falling back to Windows-1252.
fn decode_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => {
            let (decoded, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
            decoded.into_owned()
        }
    }
}

/// Read (sheet names, selected sheet rows as text) from a calamine
/// workbook. `scratch` is unused; kept to satisfy the generic signature
/// shape without a trait-object allocation.
fn read_workbook<R, RS>(
    workbook: &mut R,
    options: &ImportOptions,
    _scratch: &mut Vec<String>,
) -> Result<(Vec<String>, Vec<Vec<String>>), TabularError>
where
    R: calamine::Reader<RS>,
    RS: std::io::Read + std::io::Seek,
{
    let sheet_names = workbook.sheet_names().to_vec();
    if sheet_names.is_empty() {
        return Err(TabularError::Parse(
            "spreadsheet contains no sheets".to_string(),
        ));
    }
    let sheet_name = match &options.sheet {
        Some(requested) => {
            if sheet_names.iter().any(|name| name == requested) {
                requested.clone()
            } else {
                return Err(TabularError::InvalidInput(format!(
                    "sheet '{requested}' not found (available: {})",
                    sheet_names.join(", ")
                )));
            }
        }
        None => sheet_names[0].clone(),
    };
    let range = workbook
        .worksheet_range(&sheet_name)
        .map_err(|error| TabularError::Parse(format!("sheet '{sheet_name}': {error:?}")))?;
    let raw_rows = range
        .rows()
        .take(MAX_ROWS + 1)
        .map(|row| row.iter().map(calamine_cell_text).collect::<Vec<String>>())
        .collect();
    Ok((sheet_names, raw_rows))
}

/// Import a spreadsheet (xlsx/xlsm/xlsb/ods/xls) through calamine.
fn import_spreadsheet(
    bytes: &[u8],
    options: &ImportOptions,
    hint: Option<String>,
) -> Result<Table, TabularError> {
    use calamine::Reader;
    let cursor = std::io::Cursor::new(bytes);
    // Calamine has no auto-detecting constructor: dispatch on the
    // container kind so the workbook type is concrete.
    let is_ole2 = bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    let format_key = hint.as_deref().unwrap_or("xlsx");
    // Each arm builds (sheet names, rows) for the chosen sheet.
    let (sheet_names, raw_rows): (Vec<String>, Vec<Vec<String>>) = if is_ole2 {
        let mut workbook = calamine::Xls::new(cursor)
            .map_err(|error| TabularError::Parse(format!("xls: {error}")))?;
        read_workbook(&mut workbook, options, &mut Vec::new())?
    } else if format_key == "ods" {
        let mut workbook = calamine::Ods::new(cursor)
            .map_err(|error| TabularError::Parse(format!("ods: {error}")))?;
        read_workbook(&mut workbook, options, &mut Vec::new())?
    } else if format_key == "xlsb" {
        let mut workbook = calamine::Xlsb::new(cursor)
            .map_err(|error| TabularError::Parse(format!("xlsb: {error}")))?;
        read_workbook(&mut workbook, options, &mut Vec::new())?
    } else {
        let mut workbook = calamine::Xlsx::new(cursor)
            .map_err(|error| TabularError::Parse(format!("xlsx: {error}")))?;
        read_workbook(&mut workbook, options, &mut Vec::new())?
    };
    let format = hint.unwrap_or_else(|| "xlsx".to_string());
    let sheet_name = match &options.sheet {
        Some(requested) if sheet_names.iter().any(|name| name == requested) => requested.clone(),
        Some(requested) => {
            return Err(TabularError::InvalidInput(format!(
                "sheet '{requested}' not found (available: {})",
                sheet_names.join(", ")
            )));
        }
        None => sheet_names[0].clone(),
    };
    build_table(raw_rows, true, &format, Some(sheet_name))
}

/// Render one calamine cell to its source text.
fn calamine_cell_text(cell: &calamine::Data) -> String {
    use calamine::Data;
    match cell {
        Data::Empty => String::new(),
        Data::String(value) => value.clone(),
        Data::Float(value) => format_float(*value),
        Data::Int(value) => value.to_string(),
        Data::Bool(value) => value.to_string(),
        Data::DateTime(value) => format!("{}", value),
        Data::DateTimeIso(value) => value.clone(),
        Data::DurationIso(value) => value.clone(),
        Data::Error(_) => String::new(),
    }
}

/// Assemble a typed table from raw string rows.
///
/// `raw_rows` may include the header row. Width is normalized to the
/// first row (padded with missing / truncated to [`MAX_COLS`]).
fn build_table(
    raw_rows: Vec<Vec<String>>,
    has_header: bool,
    source_format: &str,
    sheet_name: Option<String>,
) -> Result<Table, TabularError> {
    if raw_rows.is_empty() {
        return Err(TabularError::Parse("no rows found".to_string()));
    }
    let width = raw_rows[0].len().min(MAX_COLS);
    if width == 0 {
        return Err(TabularError::Parse("no columns found".to_string()));
    }
    let (header, data_rows): (Vec<String>, &[Vec<String>]) = if has_header {
        (raw_rows[0].clone(), &raw_rows[1.min(raw_rows.len())..])
    } else {
        (
            (1..=width).map(|index| format!("col_{index}")).collect(),
            &raw_rows[..],
        )
    };
    let names = dedupe_names(&header, width);
    let truncated = data_rows.len() > MAX_ROWS;
    let kept = &data_rows[..data_rows.len().min(MAX_ROWS)];

    // Per-cell classification pass.
    let mut kinds: Vec<Vec<Kind>> = Vec::with_capacity(kept.len());
    for row in kept {
        let mut row_kinds = Vec::with_capacity(width);
        for index in 0..width {
            let text = row.get(index).map(String::as_str).unwrap_or("").trim();
            row_kinds.push(classify(text));
        }
        kinds.push(row_kinds);
    }

    let mut rows: Vec<Vec<Cell>> = Vec::with_capacity(kept.len());
    let mut columns: Vec<Column> = Vec::with_capacity(width);
    for (index, name) in names.iter().enumerate() {
        let column_type = detect_type(&kinds, index);
        columns.push(Column {
            name: name.clone(),
            column_type,
            missing_count: 0,
            distinct_count: 0,
        });
    }
    for (row_index, row) in kept.iter().enumerate() {
        let mut cells = Vec::with_capacity(width);
        for index in 0..width {
            let text = row.get(index).map(String::as_str).unwrap_or("").trim();
            let cell = to_cell(text, kinds[row_index][index], columns[index].column_type);
            if cell == Cell::Missing {
                columns[index].missing_count += 1;
            }
            cells.push(cell);
        }
        rows.push(cells);
    }
    for index in 0..width {
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for row in &rows {
            if seen.len() >= DISTINCT_SAMPLE_CAP {
                break;
            }
            let cell = &row[index];
            if cell != &Cell::Missing {
                seen.insert(cell.display());
            }
        }
        columns[index].distinct_count = seen.len();
        // Text columns with few distinct values become categorical.
        if columns[index].column_type == ColumnType::Text
            && columns[index].distinct_count > 0
            && columns[index].distinct_count <= CATEGORICAL_MAX_DISTINCT
        {
            columns[index].column_type = ColumnType::Categorical;
        }
    }

    Ok(Table {
        source_format: source_format.to_string(),
        sheet_name,
        columns,
        rows,
        truncated,
        variable_labels: BTreeMap::new(),
    })
}

/// Deduplicate header names: trim, fall back to `col_N`, suffix repeats.
fn dedupe_names(header: &[String], width: usize) -> Vec<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut names = Vec::with_capacity(width);
    for index in 0..width {
        let raw = header.get(index).map(|value| value.trim().to_string());
        let base = match raw {
            Some(value) if !value.is_empty() => value,
            _ => format!("col_{}", index + 1),
        };
        let seen = counts.entry(base.clone()).or_insert(0);
        *seen += 1;
        if *seen > 1 {
            names.push(format!("{}_{}", base, *seen));
        } else {
            names.push(base);
        }
    }
    names
}

/// Per-cell syntactic kind during detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Missing,
    Integer,
    Numeric,
    Date,
    Boolean,
    Text,
}

/// Classify one trimmed cell text.
fn classify(text: &str) -> Kind {
    if text.is_empty() {
        return Kind::Missing;
    }
    let lower = text.to_ascii_lowercase();
    if lower == "true" || lower == "false" {
        return Kind::Boolean;
    }
    if is_integer(text) {
        return Kind::Integer;
    }
    if is_numeric(text) {
        return Kind::Numeric;
    }
    if is_iso_date(text) {
        return Kind::Date;
    }
    Kind::Text
}

fn is_integer(text: &str) -> bool {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_numeric(text: &str) -> bool {
    // Reject hex/inf/nan spellings from the float parser.
    let lower = text.to_ascii_lowercase();
    if lower.contains("inf") || lower.contains("nan") {
        return false;
    }
    text.parse::<f64>().is_ok_and(|value| value.is_finite())
}

/// Accept `YYYY-MM-DD` and `YYYY-MM-DDTHH:MM[:SS]` shapes.
fn is_iso_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() < 10 {
        return false;
    }
    let digit = |index: usize| bytes[index].is_ascii_digit();
    if !(digit(0)
        && digit(1)
        && digit(2)
        && digit(3)
        && bytes[4] == b'-'
        && digit(5)
        && digit(6)
        && bytes[7] == b'-'
        && digit(8)
        && digit(9))
    {
        return false;
    }
    if bytes.len() == 10 {
        return true;
    }
    bytes.len() >= 16
        && bytes[10] == b'T'
        && digit(11)
        && digit(12)
        && bytes[13] == b':'
        && digit(14)
        && digit(15)
}

/// Column type from the kind matrix.
fn detect_type(kinds: &[Vec<Kind>], column: usize) -> ColumnType {
    let mut saw_integer = false;
    let mut saw_numeric = false;
    let mut saw_date = false;
    let mut saw_boolean = false;
    let mut saw_text = false;
    let mut saw_any = false;
    for row in kinds {
        match row[column] {
            Kind::Missing => {}
            Kind::Integer => {
                saw_integer = true;
                saw_any = true;
            }
            Kind::Numeric => {
                saw_numeric = true;
                saw_any = true;
            }
            Kind::Date => {
                saw_date = true;
                saw_any = true;
            }
            Kind::Boolean => {
                saw_boolean = true;
                saw_any = true;
            }
            Kind::Text => {
                saw_text = true;
                saw_any = true;
            }
        }
    }
    if saw_text {
        // Categorical resolution completes in build_table once distinct
        // counts are known; provisional type is Text here.
        return ColumnType::Text;
    }
    let _ = saw_any;
    if saw_date {
        return ColumnType::Date;
    }
    if saw_numeric {
        return ColumnType::Numeric;
    }
    if saw_integer {
        return ColumnType::Integer;
    }
    if saw_boolean {
        return ColumnType::Boolean;
    }
    ColumnType::Missing
}

/// Convert one cell using the column type (dates/booleans stay textual
/// when the column was resolved to Text).
fn to_cell(text: &str, kind: Kind, column_type: ColumnType) -> Cell {
    if kind == Kind::Missing {
        return Cell::Missing;
    }
    match column_type {
        ColumnType::Integer => text
            .parse::<i64>()
            .map(Cell::Integer)
            .unwrap_or_else(|_| Cell::Missing),
        ColumnType::Numeric => match kind {
            Kind::Integer => text
                .parse::<i64>()
                .map(|value| Cell::Numeric(value as f64))
                .unwrap_or(Cell::Missing),
            _ => text
                .parse::<f64>()
                .map(Cell::Numeric)
                .unwrap_or(Cell::Missing),
        },
        ColumnType::Date => Cell::Date(text.to_string()),
        ColumnType::Boolean => {
            let lower = text.to_ascii_lowercase();
            if lower == "true" {
                Cell::Boolean(true)
            } else if lower == "false" {
                Cell::Boolean(false)
            } else {
                Cell::Missing
            }
        }
        ColumnType::Text | ColumnType::Categorical | ColumnType::Missing => {
            Cell::Text(text.to_string())
        }
    }
}

/// Escape one field for safe export (CSV formula-injection guard,
/// ADD-HC-10): a leading `=`, `+`, `-`, `@`, tab, or CR is neutralized
/// with a leading apostrophe, and the field is RFC-4180 quoted when it
/// contains a comma, quote, or newline.
pub fn escape_csv_field(value: &str) -> String {
    let needs_guard = value
        .chars()
        .next()
        .is_some_and(|ch| matches!(ch, '=' | '+' | '-' | '@' | '\t' | '\r'));
    let guarded;
    let effective = if needs_guard {
        guarded = format!("'{value}");
        &guarded
    } else {
        value
    };
    if effective.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", effective.replace('"', "\"\""))
    } else {
        effective.to_string()
    }
}

/// Render the table as CSV text (header row + data rows), with the
/// formula-injection guard applied to every field.
pub fn to_csv(table: &Table) -> String {
    let mut out = String::new();
    let header: Vec<String> = table
        .columns
        .iter()
        .map(|column| escape_csv_field(&column.name))
        .collect();
    out.push_str(&header.join(","));
    out.push('\n');
    for row in &table.rows {
        let fields: Vec<String> = row
            .iter()
            .map(|cell| escape_csv_field(&cell.display()))
            .collect();
        out.push_str(&fields.join(","));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> ImportOptions {
        ImportOptions::default()
    }

    #[test]
    fn module_ids_match_spec() {
        assert_eq!(MODULE_IDS, ["T4-01", "T4-02"]);
    }

    #[test]
    fn csv_import_detects_types() {
        let csv = "id,score,when,flag,label\n1,2.5,2024-01-31,true,alpha\n2,3,2024-02-01,false,beta\n,4.5,,true,\n";
        let table = import_bytes(csv.as_bytes(), &opts()).expect("import");
        assert_eq!(table.source_format, "csv");
        assert_eq!(table.columns.len(), 5);
        assert_eq!(table.columns[0].column_type, ColumnType::Integer);
        assert_eq!(table.columns[1].column_type, ColumnType::Numeric);
        assert_eq!(table.columns[2].column_type, ColumnType::Date);
        assert_eq!(table.columns[3].column_type, ColumnType::Boolean);
        assert_eq!(table.columns[4].column_type, ColumnType::Categorical);
        assert_eq!(table.rows.len(), 3);
        assert_eq!(table.rows[0][1], Cell::Numeric(2.5));
        assert_eq!(table.rows[2][0], Cell::Missing);
        assert_eq!(table.columns[0].missing_count, 1);
        assert_eq!(table.column_index("score"), Some(1));
    }

    #[test]
    fn overflow_number_stays_text_not_infinite_numeric() {
        // Bagian 28 (audit): "1e999" parses to f64 infinity; it must never
        // become a silent Cell::Numeric(inf). Finite-only classification
        // keeps the literal text (Text dominates the column type).
        let table = import_bytes(b"value\n1e999\n2.5\n", &opts()).expect("import");
        assert_eq!(table.rows[0][0], Cell::Text("1e999".to_string()));
        for row in &table.rows {
            if let Cell::Numeric(value) = row[0] {
                assert!(value.is_finite(), "non-finite numeric cell: {value}");
            }
        }
    }

    #[test]
    fn csv_semicolon_and_windows1252() {
        // "café" in Windows-1252: 0xE9 is invalid UTF-8 alone.
        let mut bytes = b"name;ville\ncaf".to_vec();
        bytes.push(0xE9);
        bytes.extend_from_slice(b";x\na;y\n");
        let table = import_bytes(&bytes, &opts()).expect("import");
        assert_eq!(table.rows[0][0], Cell::Text("caf\u{e9}".to_string()));
        assert_eq!(table.rows[0][1], Cell::Text("x".to_string()));
    }

    #[test]
    fn tsv_explicit_format() {
        let tsv = "a\tb\n1\tx\n2\ty\n";
        let options = ImportOptions {
            format: Some("tsv".to_string()),
            ..Default::default()
        };
        let table = import_bytes(tsv.as_bytes(), &options).expect("import");
        assert_eq!(table.source_format, "tsv");
        assert_eq!(table.rows[1][0], Cell::Integer(2));
    }

    #[test]
    fn oversize_and_empty_rejected() {
        let big = vec![b'a'; MAX_SOURCE_BYTES + 1];
        let error = import_bytes(&big, &opts()).expect_err("oversize");
        assert!(matches!(error, TabularError::InvalidInput(_)));
        let error = import_bytes(&[], &opts()).expect_err("empty");
        assert!(matches!(error, TabularError::InvalidInput(_)));
    }

    #[test]
    fn list_sheets_names_all_sheets_without_importing() {
        let mut wb = rust_xlsxwriter::Workbook::new();
        let alpha = wb.add_worksheet();
        alpha.set_name("Alpha").expect("name alpha");
        alpha.write_string(0, 0, "city").expect("h1");
        let beta = wb.add_worksheet();
        beta.set_name("Beta").expect("name beta");
        beta.write_string(0, 0, "code").expect("h2");
        let bytes = wb.save_to_buffer().expect("xlsx bytes");

        assert_eq!(
            list_sheets(&bytes, None).expect("sniffed list"),
            vec!["Alpha".to_string(), "Beta".to_string()]
        );
        assert_eq!(
            list_sheets(&bytes, Some("xlsx")).expect("hinted list"),
            vec!["Alpha".to_string(), "Beta".to_string()]
        );

        let error = list_sheets(b"plain text", None).expect_err("not a spreadsheet");
        assert!(
            matches!(error, TabularError::InvalidInput(ref m) if m.contains("spreadsheet")),
            "{error:?}"
        );
        let error = list_sheets(&[], None).expect_err("empty");
        assert!(matches!(error, TabularError::InvalidInput(_)));
    }

    #[test]
    fn duplicate_headers_are_deduped() {
        let csv = "a,a,,x\n1,2,3,4\n";
        let table = import_bytes(csv.as_bytes(), &opts()).expect("import");
        let names: Vec<&str> = table
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect();
        assert_eq!(names, ["a", "a_2", "col_3", "x"]);
    }

    #[test]
    fn csv_export_escapes_formulas() {
        let csv = "a,b\n=cmd,\"x,y\"\nnormal,ok\n";
        let table = import_bytes(csv.as_bytes(), &opts()).expect("import");
        let out = to_csv(&table);
        assert!(out.contains("'=cmd"), "got: {out}");
        assert!(out.contains("\"x,y\""), "got: {out}");
    }

    #[test]
    fn preview_is_capped() {
        let mut csv = String::from("n\n");
        for value in 0..150 {
            csv.push_str(&format!("{value}\n"));
        }
        let table = import_bytes(csv.as_bytes(), &opts()).expect("import");
        assert_eq!(table.preview().len(), PREVIEW_ROWS);
        assert_eq!(table.rows.len(), 150);
    }

    #[test]
    fn metadata_json_shape() {
        let csv = "id,name\n1,alpha\n";
        let table = import_bytes(csv.as_bytes(), &opts()).expect("import");
        let json = table.to_json();
        assert!(json.contains("\"source_format\":\"csv\""), "got: {json}");
        assert!(json.contains("\"type\":\"integer\""), "got: {json}");
        assert!(json.contains("\"name\":\"name\""), "got: {json}");
    }

    #[test]
    fn spreadsheet_sniffing() {
        assert_eq!(sniff_spreadsheet(b"PK\x03\x04rest"), Some("zip"));
        assert_eq!(
            sniff_spreadsheet(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, 0x00]),
            Some("xls")
        );
        assert_eq!(sniff_spreadsheet(b"plain text"), None);
    }

    #[test]
    fn xlsx_multisheet_selects_named_sheet() {
        let mut wb = rust_xlsxwriter::Workbook::new();
        let alpha = wb.add_worksheet();
        alpha.set_name("Alpha").expect("name alpha");
        alpha.write_string(0, 0, "city").expect("h1");
        alpha.write_string(0, 1, "pop").expect("h2");
        alpha.write_string(1, 0, "Medan").expect("v1");
        alpha.write_number(1, 1, 2_500_000.0).expect("v2");
        let beta = wb.add_worksheet();
        beta.set_name("Beta").expect("name beta");
        beta.write_string(0, 0, "code").expect("h3");
        beta.write_string(1, 0, "X-1").expect("v3");
        let bytes = wb.save_to_buffer().expect("xlsx bytes");

        let first = import_bytes(&bytes, &opts()).expect("first sheet import");
        assert_eq!(first.sheet_name.as_deref(), Some("Alpha"));
        assert_eq!(
            first.rows,
            vec![vec![Cell::Text("Medan".into()), Cell::Integer(2_500_000)]]
        );

        let mut named = opts();
        named.sheet = Some("Beta".to_string());
        let beta_table = import_bytes(&bytes, &named).expect("named sheet import");
        assert_eq!(beta_table.sheet_name.as_deref(), Some("Beta"));
        assert_eq!(beta_table.rows, vec![vec![Cell::Text("X-1".into())]]);

        let mut missing = opts();
        missing.sheet = Some("Gamma".to_string());
        assert!(
            import_bytes(&bytes, &missing).is_err(),
            "unknown sheet name must be rejected"
        );
    }

    #[test]
    fn ods_import_reads_cells_with_explicit_format() {
        // Addendum §14 V2: a minimal ODS container (stored mimetype +
        // content.xml) imports with an explicit `ods` format hint.
        use std::io::Write as _;
        let content = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" \
xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:version=\"1.2\">\
<office:body><office:spreadsheet><table:table table:name=\"Data\">\
<table:table-row><table:table-cell office:value-type=\"string\"><text:p>city</text:p></table:table-cell>\
<table:table-cell office:value-type=\"string\"><text:p>pop</text:p></table:table-cell></table:table-row>\
<table:table-row><table:table-cell office:value-type=\"string\"><text:p>Medan</text:p></table:table-cell>\
<table:table-cell office:value-type=\"float\" office:value=\"2500000\"><text:p>2500000</text:p></table:table-cell></table:table-row>\
</table:table></office:spreadsheet></office:body></office:document-content>";
        let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.2\">\
<manifest:file-entry manifest:full-path=\"/\" manifest:media-type=\"application/vnd.oasis.opendocument.spreadsheet\"/>\
<manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\
</manifest:manifest>";
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer
            .start_file("mimetype", stored)
            .expect("mimetype entry");
        writer
            .write_all(b"application/vnd.oasis.opendocument.spreadsheet")
            .expect("mimetype body");
        writer
            .start_file("content.xml", zip::write::SimpleFileOptions::default())
            .expect("content entry");
        writer.write_all(content.as_bytes()).expect("content body");
        writer
            .start_file(
                "META-INF/manifest.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .expect("manifest entry");
        writer
            .write_all(manifest.as_bytes())
            .expect("manifest body");
        let bytes = writer.finish().expect("finish zip").into_inner();

        let mut options = opts();
        options.format = Some("ods".to_string());
        let table = import_bytes(&bytes, &options).expect("ods import");
        assert_eq!(table.source_format, "ods");
        assert_eq!(table.sheet_name.as_deref(), Some("Data"));
        assert_eq!(table.rows.len(), 1);
        assert_eq!(table.rows[0].len(), 2);
        assert_eq!(table.rows[0][0], Cell::Text("Medan".into()));
    }
}
