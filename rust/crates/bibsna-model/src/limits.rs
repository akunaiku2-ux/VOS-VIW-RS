//! Explicit resource limits enforced by every parser/job (master §23.2).
//!
//! Defaults are conservative but sized for the documented target workloads
//! (tens of thousands of records, up to ~50k-node graphs). Limits travel in
//! [`crate::PaperRecord`] import options and engine configuration; exceeding
//! a limit is a structured error, never a panic or a silent truncation.

use crate::error::{ModelError, Result};
use serde::{Deserialize, Serialize};

/// Configurable ceilings for untrusted-input processing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ResourceLimits {
    /// Maximum accepted input file size in bytes.
    pub max_file_bytes: u64,
    /// Maximum number of records accepted in one import.
    pub max_records: usize,
    /// Maximum characters in any single field value.
    pub max_field_chars: usize,
    /// Maximum nodes in a constructed/imported graph.
    pub max_nodes: usize,
    /// Maximum edges in a constructed/imported graph.
    pub max_edges: usize,
    /// Maximum XML element nesting depth.
    pub max_xml_depth: usize,
    /// Maximum XML elements in one document.
    pub max_xml_elements: usize,
    /// Maximum HTTP response body bytes (OpenAlex).
    pub max_http_response_bytes: u64,
    /// Maximum pagination pages followed by the OpenAlex client.
    pub max_pagination_pages: usize,
    /// Maximum output dimension (pixels) for raster export.
    pub max_export_dimension_px: u32,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            max_file_bytes: 256 * 1024 * 1024,
            max_records: 1_000_000,
            max_field_chars: 100_000,
            max_nodes: 2_000_000,
            max_edges: 20_000_000,
            max_xml_depth: 64,
            max_xml_elements: 5_000_000,
            max_http_response_bytes: 64 * 1024 * 1024,
            max_pagination_pages: 10_000,
            max_export_dimension_px: 8192,
        }
    }
}

impl ResourceLimits {
    /// Reject inputs larger than `max_file_bytes`.
    pub fn ensure_file_size(&self, bytes: u64) -> Result<()> {
        if bytes > self.max_file_bytes {
            return Err(ModelError::LimitExceeded(format!(
                "file size {bytes} exceeds limit {}",
                self.max_file_bytes
            )));
        }
        Ok(())
    }

    /// Reject collections larger than `max_records`.
    pub fn ensure_record_count(&self, count: usize) -> Result<()> {
        if count > self.max_records {
            return Err(ModelError::LimitExceeded(format!(
                "record count {count} exceeds limit {}",
                self.max_records
            )));
        }
        Ok(())
    }

    /// Reject a field value longer than `max_field_chars` characters.
    pub fn ensure_field_len(&self, value: &str, field: &str) -> Result<()> {
        let len = value.chars().count();
        if len > self.max_field_chars {
            return Err(ModelError::LimitExceeded(format!(
                "field {field} has {len} chars, limit {}",
                self.max_field_chars
            )));
        }
        Ok(())
    }

    /// Reject graphs beyond node/edge ceilings.
    pub fn ensure_graph_size(&self, nodes: usize, edges: usize) -> Result<()> {
        if nodes > self.max_nodes {
            return Err(ModelError::LimitExceeded(format!(
                "node count {nodes} exceeds limit {}",
                self.max_nodes
            )));
        }
        if edges > self.max_edges {
            return Err(ModelError::LimitExceeded(format!(
                "edge count {edges} exceeds limit {}",
                self.max_edges
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_enforce() {
        let limits = ResourceLimits::default();
        assert!(limits.ensure_file_size(10).is_ok());
        assert!(limits.ensure_file_size(u64::MAX).is_err());
        assert!(limits.ensure_field_len("short", "title").is_ok());
        let long = "x".repeat(limits.max_field_chars + 1);
        assert!(limits.ensure_field_len(&long, "title").is_err());
        assert!(limits.ensure_graph_size(3, 4).is_ok());
        assert!(limits.ensure_graph_size(limits.max_nodes + 1, 0).is_err());
    }
}
