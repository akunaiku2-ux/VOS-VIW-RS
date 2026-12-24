//! `bibsna-render` — visualization support for Biblionexa.
//!
//! Greedy label placement, Gaussian KDE heatmaps, dependency-free
//! SVG/PDF/PNG network-map export, and graph-format exporters
//! (GEXF/GraphML/GML/Pajek/edge-CSV/VOSviewer JSON). See
//! `docs/algorithms.md` §17 and `docs/formats.md`.

pub mod error;
pub mod export;
pub mod kde;
pub mod labels;
pub mod pdf;
pub mod png;
pub mod svg;

pub use error::{RenderError, Result};
pub use export::{export_graph, GraphExportFormat};
pub use kde::{auto_bandwidth, density_grid, kde_density};
pub use labels::{place_labels, LabelAnchor, LabelRequest, PlacedLabel};
pub use pdf::{render_pdf, PdfOptions};
pub use png::{render_png, PngOptions};
pub use svg::{render_svg, SvgOptions};

/// Crate version (matches workspace release version).
pub const VERSION: &str = "1.0.0";
