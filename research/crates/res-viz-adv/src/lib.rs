//! `res-viz-adv` — advanced scientometric visualisations (AGENT-RESEARCH M3).
//!
//! Each module returns structured data first and renders SVG second, so the
//! numbers can be tested without parsing graphics.
//!
//! Implemented: T3-01, T3-02 (Natural Earth 110m polygons, SCP/MCP), T3-03 (CA +
//! Ward; PCA, classical MDS and MCA in `ordination`), T3-04, T3-05, T3-06, T3-07, T3-08, T3-13, T3-15.

pub mod conceptual;
pub mod dualmap;
pub mod historiograph;
pub mod keywords;
pub mod linalg;
pub mod ordination;
pub mod rpys;
pub mod sankey;
pub mod temporal;
pub mod thematic;
pub mod timeline;
pub mod world;

use res_model::CONTRACT_VERSION;
use res_svg::SvgError;
use thiserror::Error;

/// Feature identifiers owned by this crate.
pub const MODULE_IDS: [&str; 10] = [
    "T3-01", "T3-02", "T3-03", "T3-04", "T3-05", "T3-06", "T3-07", "T3-08", "T3-13", "T3-15",
];

/// Okabe-Ito colour-blind-safe palette used for all categorical colours.
pub const OKABE_ITO: [&str; 8] = [
    "#E69F00", "#56B4E9", "#009E73", "#F0E442", "#0072B2", "#D55E00", "#CC79A7", "#000000",
];

/// Titled legend: one colour swatch and label per entry, laid out downward from `(x, y)`.
pub(crate) fn legend(
    doc: &mut res_svg::SvgDoc,
    x: f64,
    y: f64,
    title: &str,
    entries: &[(&str, String)],
) -> VizResult<()> {
    doc.text(x, y, title)?;
    for (i, (colour, label)) in entries.iter().enumerate() {
        let row = y + 16.0 + i as f64 * 16.0;
        doc.rect(x, row - 10.0, 12.0, 12.0, colour)?;
        doc.text(x + 18.0, row, label)?;
    }
    Ok(())
}

/// Palette colour for index `i` (wraps around).
pub fn palette(i: usize) -> &'static str {
    OKABE_ITO
        .get(i % OKABE_ITO.len())
        .copied()
        .unwrap_or("#000000")
}

/// Errors for visualisation data preparation and rendering.
#[derive(Debug, Error, PartialEq)]
pub enum VizError {
    /// Input violates a documented precondition.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// A numerical routine failed.
    #[error("numeric failure: {0}")]
    Numeric(String),
    /// SVG construction failed.
    #[error(transparent)]
    Svg(#[from] SvgError),
    /// Shared model failure (cancellation).
    #[error(transparent)]
    Model(#[from] res_model::ModelError),
}

/// Result alias for this crate.
pub type VizResult<T> = Result<T, VizError>;

/// Contract version this crate is built against.
pub fn contract_version() -> &'static str {
    CONTRACT_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_unique() {
        let mut sorted = MODULE_IDS.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), MODULE_IDS.len());
    }

    #[test]
    fn palette_wraps() {
        assert_eq!(palette(0), palette(8));
    }
}
