//! `bibsna-render` — visualization support for Biblionexa.
//!
//! Greedy label placement, Gaussian KDE heatmaps, dependency-free
//! SVG/PDF/PNG network-map export, and graph-format exporters
//! (GEXF/GraphML/GML/Pajek/edge-CSV/VOSviewer JSON and `.map`). See
//! `docs/algorithms.md` §17 and `docs/formats.md`.

pub mod error;
pub mod export;
pub mod kde;
pub mod labels;
pub mod pdf;
pub mod png;
pub mod svg;

pub use error::{RenderError, Result};
pub use export::{
    export_graph, export_vosviewer_map, export_vosviewer_map_cancellable,
    export_vosviewer_map_with_layout, GraphExportFormat,
};
pub use kde::{
    auto_bandwidth, density_grid, density_grid_cancellable, kde_density, kde_density_cancellable,
};
pub use labels::{place_labels, LabelAnchor, LabelRequest, PlacedLabel};
pub use pdf::{render_pdf, render_pdf_cancellable, PdfOptions};
pub use png::{
    render_png, render_png_cancellable, render_png_with_dpi, render_png_with_dpi_cancellable,
    PngOptions,
};

/// Default logical resolution used by [`render_png_with_dpi`].
pub const DEFAULT_PNG_DPI: f64 = 96.0;
pub use svg::{render_svg, render_svg_cancellable, SvgOptions};

/// Crate version (matches workspace release version).
pub const VERSION: &str = "1.0.0";
