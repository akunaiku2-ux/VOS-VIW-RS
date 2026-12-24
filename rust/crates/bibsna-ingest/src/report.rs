//! Import diagnostics (master §8.5): counts, unknown columns with mapping
//! suggestions, failed rows, encoding/delimiter actually used.

use serde::{Deserialize, Serialize};

/// A data row that could not be turned into a record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailedRow {
    /// 1-based line number in the source (header is line 1 for CSV).
    pub line: usize,
    pub reason: String,
}

/// Suggestion for mapping an unrecognized column to a canonical field
/// (master §8.3). The column is never silently discarded.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColumnMappingSuggestion {
    pub raw_column: String,
    pub candidate_field: String,
    /// Heuristic match score in `0.0..=1.0`.
    pub score: f64,
}

/// Full report of one import operation.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ImportReport {
    pub rows_read: usize,
    pub records_valid: usize,
    pub records_rejected: usize,
    pub records_with_warnings: usize,
    #[serde(default)]
    pub unknown_fields: Vec<ColumnMappingSuggestion>,
    #[serde(default)]
    pub failed_rows: Vec<FailedRow>,
    /// Encoding actually used (`utf-8` here; UTF-16 input is diagnosed, not guessed).
    pub encoding: String,
    /// Delimiter actually selected for delimited formats.
    pub delimiter: Option<String>,
    pub duration_ms: u64,
    pub file_size_bytes: u64,
    #[serde(default)]
    pub errors: Vec<String>,
    /// Format-specific free-form warnings (counts of ignored tags, etc.).
    #[serde(default)]
    pub warnings: Vec<String>,
}

impl ImportReport {
    /// Start a report for `content` sized input.
    pub fn new(file_size_bytes: u64) -> Self {
        Self {
            encoding: "utf-8".to_string(),
            file_size_bytes,
            ..Self::default()
        }
    }

    /// Record a rejected row.
    pub fn reject(&mut self, line: usize, reason: impl Into<String>) {
        self.records_rejected += 1;
        self.failed_rows.push(FailedRow {
            line,
            reason: reason.into(),
        });
    }
}
