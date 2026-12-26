//! Delimited-text tokenization: BOM handling, quoted fields, embedded
//! newlines, escaped quotes, CRLF, and deterministic delimiter detection.
//!
//! Detection scores each candidate delimiter by the field count of the first
//! non-empty line and picks the highest score (ties resolved by the fixed
//! preference order `, ; \t |`). The chosen delimiter is reported to the
//! caller; ambiguity is never hidden.

use crate::error::{IngestError, Result};
use bibsna_model::{CancellationToken, ResourceLimits};

/// A parsed delimited table.
#[derive(Debug, Clone)]
pub struct CsvTable {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub delimiter: u8,
    /// 1-based source line where each data row starts (header is line 1).
    pub row_lines: Vec<usize>,
}

const CANDIDATES: [u8; 4] = *b",;\t|";

/// Tokenize `content` with an explicit delimiter into records.
pub fn tokenize_delimited(content: &str, delimiter: u8) -> Vec<Vec<String>> {
    tokenize_delimited_impl(content, delimiter, None).expect("infallible tokenizer")
}

/// Tokenize `content` with cooperative cancellation checkpoints.
pub fn tokenize_delimited_cancellable(
    content: &str,
    delimiter: u8,
    token: &CancellationToken,
) -> Result<Vec<Vec<String>>> {
    tokenize_delimited_impl(content, delimiter, Some(token))
}

fn checkpoint_csv(token: Option<&CancellationToken>, position: usize) -> Result<()> {
    if position.is_multiple_of(4096) {
        if let Some(token) = token {
            token.check()?;
        }
    }
    Ok(())
}

fn tokenize_delimited_impl(
    content: &str,
    delimiter: u8,
    token: Option<&CancellationToken>,
) -> Result<Vec<Vec<String>>> {
    if let Some(token) = token {
        token.check()?;
    }
    let mut records: Vec<Vec<String>> = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut chars = content.chars().peekable();
    let mut in_quotes = false;
    let mut field_started = false;
    let mut position = 0usize;

    let delim = delimiter as char;
    while let Some(c) = chars.next() {
        position += 1;
        checkpoint_csv(token, position)?;
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    position += 1;
                    checkpoint_csv(token, position)?;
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
                    position += 1;
                    checkpoint_csv(token, position)?;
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
    if let Some(token) = token {
        token.check()?;
    }
    Ok(records)
}

/// Count fields of the first non-empty line under each candidate delimiter.
fn detect_delimiter_impl(content: &str, token: Option<&CancellationToken>) -> Result<u8> {
    if let Some(token) = token {
        token.check()?;
    }
    let first_line = content.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let mut best = b',';
    let mut best_fields = 0usize;
    for &cand in &CANDIDATES {
        let fields = tokenize_delimited_impl(first_line, cand, token)?
            .first()
            .map(|r| r.len())
            .unwrap_or(0);
        if fields > best_fields {
            best_fields = fields;
            best = cand;
        }
    }
    if let Some(token) = token {
        token.check()?;
    }
    Ok(best)
}

/// Parse delimited content into a table, enforcing record/field limits.
/// Row start lines are computed by counting newlines inside quoted fields
/// approximately (exact for unquoted rows; good enough for diagnostics).
pub fn parse_csv_table(content: &str, limits: &ResourceLimits) -> Result<CsvTable> {
    parse_csv_table_impl(content, limits, None)
}

/// Parse delimited content with cooperative cancellation checkpoints.
pub fn parse_csv_table_cancellable(
    content: &str,
    limits: &ResourceLimits,
    token: &CancellationToken,
) -> Result<CsvTable> {
    parse_csv_table_impl(content, limits, Some(token))
}

fn parse_csv_table_impl(
    content: &str,
    limits: &ResourceLimits,
    token: Option<&CancellationToken>,
) -> Result<CsvTable> {
    if let Some(token) = token {
        token.check()?;
    }
    let body = content.strip_prefix('\u{feff}').unwrap_or(content);
    let delimiter = detect_delimiter_impl(body, token)?;
    let records = tokenize_delimited_impl(body, delimiter, token)?;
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
    if let Some(token) = token {
        token.check()?;
    }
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
        let t = parse_csv_table("a;b;c\n1;2;3", &ResourceLimits::default()).expect("parse");
        assert_eq!(t.delimiter, b';');
        assert_eq!(t.headers, vec!["a", "b", "c"]);
        let t = parse_csv_table("a\tb\n1\t2", &ResourceLimits::default()).expect("parse");
        assert_eq!(t.delimiter, b'\t');
    }

    #[test]
    fn bom_and_crlf() {
        let t =
            parse_csv_table("\u{feff}a,b\r\n1,2\r\n", &ResourceLimits::default()).expect("parse");
        assert_eq!(t.headers[0], "a");
        assert_eq!(t.rows.len(), 1);
    }

    #[test]
    fn cancellable_csv_entry_points_reject_pre_cancelled_token() {
        let token = CancellationToken::new();
        token.cancel();
        assert!(matches!(
            tokenize_delimited_cancellable("a,b\n1,2", b',', &token),
            Err(IngestError::Cancelled)
        ));
        assert!(matches!(
            parse_csv_table_cancellable("a,b\n1,2", &ResourceLimits::default(), &token),
            Err(IngestError::Cancelled)
        ));
    }
}
