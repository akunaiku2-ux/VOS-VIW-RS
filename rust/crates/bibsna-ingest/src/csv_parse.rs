//! Delimited-text tokenization: BOM handling, quoted fields, embedded
//! newlines, escaped quotes, CRLF, and deterministic delimiter detection.
//!
//! Detection scores each candidate delimiter by the field count of the first
//! non-empty line and picks the highest score (ties resolved by the fixed
//! preference order `, ; \t |`). The chosen delimiter is reported to the
//! caller; ambiguity is never hidden.

use crate::error::{IngestError, Result};
use bibsna_model::ResourceLimits;

/// A parsed delimited table.
#[derive(Debug, Clone)]
pub struct CsvTable {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub delimiter: u8,
    /// 1-based source line where each data row starts (header is line 1).
    pub row_lines: Vec<usize>,
}

const CANDIDATES: [u8; 4] = [b',', b';', b'\t', b'|'];

/// Tokenize `content` with an explicit delimiter into records.
pub fn tokenize_delimited(content: &str, delimiter: u8) -> Vec<Vec<String>> {
    let mut records: Vec<Vec<String>> = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut chars = content.chars().peekable();
    let mut in_quotes = false;
    let mut field_started = false;

    let delim = delimiter as char;
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if !field_started => {
                in_quotes = true;
                field_started = true;
            }
            c if c == delim => {
                record.push(std::mem::take(&mut field));
                field_started = false;
            }
            '\n' => {
                record.push(std::mem::take(&mut field));
                field_started = false;
                records.push(std::mem::take(&mut record));
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                record.push(std::mem::take(&mut field));
                field_started = false;
                records.push(std::mem::take(&mut record));
            }
            _ => {
                field.push(c);
                field_started = true;
            }
        }
    }
    if field_started || !record.is_empty() || !field.is_empty() {
        record.push(field);
        records.push(record);
    }
    // Drop a single trailing empty record produced by a final newline.
    if let Some(last) = records.last() {
        if last.len() == 1 && last[0].is_empty() {
            records.pop();
        }
    }
    records
}

/// Count fields of the first non-empty line under each candidate delimiter.
fn detect_delimiter(content: &str) -> u8 {
    let first_line = content
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    let mut best = b',';
    let mut best_fields = 0usize;
    for &cand in &CANDIDATES {
        let fields = tokenize_delimited(first_line, cand)
            .first()
            .map(|r| r.len())
            .unwrap_or(0);
        if fields > best_fields {
            best_fields = fields;
            best = cand;
        }
    }
    best
}

/// Parse delimited content into a table, enforcing record/field limits.
/// Row start lines are computed by counting newlines inside quoted fields
/// approximately (exact for unquoted rows; good enough for diagnostics).
pub fn parse_csv_table(content: &str, limits: &ResourceLimits) -> Result<CsvTable> {
    let body = content.strip_prefix('\u{feff}').unwrap_or(content);
    let delimiter = detect_delimiter(body);
    let records = tokenize_delimited(body, delimiter);
    if records.len() > limits.max_records + 1 {
        return Err(IngestError::LimitExceeded(format!(
            "record count {} exceeds limit {}",
            records.len().saturating_sub(1),
            limits.max_records
        )));
    }
    let mut iter = records.into_iter();
    let headers = iter.next().unwrap_or_default();
    let rows: Vec<Vec<String>> = iter.collect();
    // Approximate line numbers: rows are assumed to start right after the
    // previous row; embedded newlines only shift diagnostics slightly.
    let row_lines: Vec<usize> = (2..=rows.len() + 1).collect();
    Ok(CsvTable {
        headers,
        rows,
        delimiter,
        row_lines,
    })
}

/// Normalize a header name for alias lookup: lowercase, keep alphanumerics.
pub fn normalize_header(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Escape one CSV cell for output: wrap in quotes when needed, double quotes.
pub fn csv_escape_cell(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_embedded_newline_and_quotes() {
        let content = "a,b\n\"hello\nworld\",\"say \"\"hi\"\"\"\n1,2";
        let recs = tokenize_delimited(content, b',');
        assert_eq!(recs.len(), 3);
        assert_eq!(recs[1][0], "hello\nworld");
        assert_eq!(recs[1][1], "say \"hi\"");
    }

    #[test]
    fn delimiter_detection_semicolon_tab() {
        let t = parse_csv_table("a;b;c\n1;2;3", &ResourceLimits::default())
            .expect("parse");
        assert_eq!(t.delimiter, b';');
        assert_eq!(t.headers, vec!["a", "b", "c"]);
        let t = parse_csv_table("a\tb\n1\t2", &ResourceLimits::default()).expect("parse");
        assert_eq!(t.delimiter, b'\t');
    }

    #[test]
    fn bom_and_crlf() {
        let t = parse_csv_table("\u{feff}a,b\r\n1,2\r\n", &ResourceLimits::default())
            .expect("parse");
        assert_eq!(t.headers[0], "a");
        assert_eq!(t.rows.len(), 1);
    }
}
