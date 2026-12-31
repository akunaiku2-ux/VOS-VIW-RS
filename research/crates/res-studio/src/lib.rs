//! `res-studio` — Chart Studio (T4-03 .. T4-06): reproducible
//! `ChartRecipe` JSON rendered to deterministic SVG over imported
//! tables (`res-tabular`).
//!
//! The recipe schema follows addendum v1.1 §5.2 verbatim so recipes
//! authored against the spec (including by the Windows UI) render
//! identically here. Rendering uses native pure-Rust geoms on top of
//! `res-svg` instead of the `ggplot-rs` crate named in the spec; see
//! `docs/adr/0208-chart-studio-engine.md` for the deviation rationale
//! (determinism, no unsafe, small audited dependency tree).
//!
//! Determinism contract: the same table + recipe always produces the
//! same SVG bytes. Jittered geoms draw from `options.seed` only.

pub mod geoms;
pub mod stats;
pub mod theme;

use geoms::{cell_text, col_is_numeric, distinct_in_order, group_rows, text_values};
use res_svg::SvgDoc;
use res_tabular::Table;
use serde::Deserialize;
use thiserror::Error;

/// Feature identifiers owned by this crate.
pub const MODULE_IDS: [&str; 4] = ["T4-03", "T4-04", "T4-05", "T4-06"];

/// Errors for recipe parsing, validation and rendering.
#[derive(Debug, Error, PartialEq)]
pub enum StudioError {
    /// Input violates a documented precondition.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// Recipe JSON could not be decoded.
    #[error("parse error: {0}")]
    Parse(String),
    /// SVG construction failed.
    #[error("render error: {0}")]
    Render(String),
}

/// Chart kinds understood by the renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartKind {
    Scatter,
    Jitter,
    Line,
    Smooth,
    Histogram,
    Density,
    Bar,
    Boxplot,
    Violin,
    Tile,
    Raincloud,
    Ridgeline,
    Likert,
    Corr,
    CorrSpearman,
    Lollipop,
    Dumbbell,
    Slopegraph,
    Bump,
    Errorbar,
    Ecdf,
    Qq,
}

impl ChartKind {
    /// Parse a `chart_kind` string (aliases accepted).
    pub fn parse(name: &str) -> Result<ChartKind, StudioError> {
        Ok(match name.trim().to_ascii_lowercase().as_str() {
            "scatter" | "point" | "geom_point" => ChartKind::Scatter,
            "jitter" | "geom_jitter" => ChartKind::Jitter,
            "line" | "geom_line" => ChartKind::Line,
            "smooth" | "geom_smooth" => ChartKind::Smooth,
            "histogram" | "hist" | "geom_histogram" => ChartKind::Histogram,
            "density" | "geom_density" => ChartKind::Density,
            "bar" | "geom_bar" | "col" => ChartKind::Bar,
            "boxplot" | "geom_boxplot" | "box" => ChartKind::Boxplot,
            "violin" | "geom_violin" => ChartKind::Violin,
            "tile" | "heatmap" | "geom_tile" => ChartKind::Tile,
            "raincloud" => ChartKind::Raincloud,
            "ridgeline" | "joyplot" => ChartKind::Ridgeline,
            "likert" | "diverging_bar" => ChartKind::Likert,
            "corr" | "correlation" | "corr_matrix" => ChartKind::Corr,
            "corr_spearman" | "spearman" => ChartKind::CorrSpearman,
            "lollipop" => ChartKind::Lollipop,
            "dumbbell" => ChartKind::Dumbbell,
            "slopegraph" | "slope" => ChartKind::Slopegraph,
            "bump" | "bump_chart" => ChartKind::Bump,
            "errorbar" | "coef" | "coefficient" => ChartKind::Errorbar,
            "ecdf" | "stat_ecdf" => ChartKind::Ecdf,
            "qq" | "geom_qq" => ChartKind::Qq,
            other => {
                return Err(StudioError::InvalidInput(format!(
                    "unknown chart_kind '{other}'"
                )));
            }
        })
    }
}

/// Column-name mapping (values are table column names).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Mapping {
    pub x: Option<String>,
    pub y: Option<String>,
    pub color: Option<String>,
    pub fill: Option<String>,
    pub size: Option<String>,
    pub shape: Option<String>,
    pub facet: Option<String>,
    pub label: Option<String>,
}

/// Axis scales.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Scales {
    #[serde(default = "default_identity")]
    pub x_transform: String,
    #[serde(default = "default_identity")]
    pub y_transform: String,
    pub y_min: Option<f64>,
    pub y_max: Option<f64>,
    #[serde(default = "default_palette")]
    pub palette: String,
    #[serde(default)]
    pub flip_coords: bool,
}

fn default_identity() -> String {
    "identity".to_string()
}
fn default_palette() -> String {
    "okabe_ito".to_string()
}

impl Default for Scales {
    fn default() -> Self {
        Scales {
            x_transform: default_identity(),
            y_transform: default_identity(),
            y_min: None,
            y_max: None,
            palette: default_palette(),
            flip_coords: false,
        }
    }
}

/// Geom options.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Options {
    #[serde(default = "default_bins")]
    pub bins: usize,
    #[serde(default = "default_smooth")]
    pub smooth_method: String,
    #[serde(default = "default_true")]
    pub show_ci_ribbon: bool,
    #[serde(default)]
    pub show_values: bool,
    #[serde(default = "default_likert")]
    pub likert_levels: usize,
    #[serde(default)]
    pub seed: u64,
}

fn default_bins() -> usize {
    30
}
fn default_smooth() -> String {
    "loess".to_string()
}
fn default_true() -> bool {
    true
}
fn default_likert() -> usize {
    5
}

impl Default for Options {
    fn default() -> Self {
        Options {
            bins: default_bins(),
            smooth_method: default_smooth(),
            show_ci_ribbon: true,
            show_values: false,
            likert_levels: default_likert(),
            seed: 0,
        }
    }
}

/// One annotation (hline / vline / text).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Annotation {
    pub kind: String,
    pub value: f64,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default = "default_solid")]
    pub style: String,
}

fn default_solid() -> String {
    "solid".to_string()
}

/// Print-export geometry (journal precision: px = mm / 25.4 * dpi).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct ExportSpec {
    pub width_mm: f64,
    pub height_mm: f64,
    pub dpi: u32,
    pub font_base_pt: f64,
    #[serde(default)]
    pub transparent_bg: bool,
}

impl Default for ExportSpec {
    fn default() -> Self {
        ExportSpec {
            width_mm: 174.0,
            height_mm: 110.0,
            dpi: 300,
            font_base_pt: 9.0,
            transparent_bg: false,
        }
    }
}

impl ExportSpec {
    /// Canvas width in pixels.
    pub fn width_px(&self) -> f64 {
        (self.width_mm / 25.4 * self.dpi as f64).round()
    }
    /// Canvas height in pixels.
    pub fn height_px(&self) -> f64 {
        (self.height_mm / 25.4 * self.dpi as f64).round()
    }
    /// Base font size in pixels.
    pub fn font_px(&self) -> f64 {
        (self.font_base_pt * self.dpi as f64 / 72.0).max(1.0)
    }
}

/// A reproducible chart recipe (§5.2 schema).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ChartRecipe {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub dataset_id: String,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub caption: Option<String>,
    pub chart_kind: String,
    #[serde(default)]
    pub mapping: Mapping,
    #[serde(default)]
    pub scales: Scales,
    #[serde(default)]
    pub options: Options,
    #[serde(default)]
    pub annotations: Vec<Annotation>,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub export: ExportSpec,
}

fn default_theme() -> String {
    "classic_apa".to_string()
}

impl Default for ChartRecipe {
    fn default() -> Self {
        ChartRecipe {
            schema_version: 1,
            dataset_id: String::new(),
            title: None,
            subtitle: None,
            caption: None,
            chart_kind: "scatter".to_string(),
            mapping: Mapping::default(),
            scales: Scales::default(),
            options: Options::default(),
            annotations: Vec::new(),
            theme: default_theme(),
            export: ExportSpec::default(),
        }
    }
}

/// Parse and validate a recipe JSON document.
pub fn parse_recipe(json: &str) -> Result<ChartRecipe, StudioError> {
    let recipe: ChartRecipe =
        serde_json::from_str(json).map_err(|e| StudioError::Parse(e.to_string()))?;
    if recipe.schema_version != 1 {
        return Err(StudioError::InvalidInput(format!(
            "unsupported schema_version {} (expected 1)",
            recipe.schema_version
        )));
    }
    ChartKind::parse(&recipe.chart_kind)?;
    transform_code(&recipe.scales.x_transform)?;
    transform_code(&recipe.scales.y_transform)?;
    if !(recipe.export.width_mm > 0.0
        && recipe.export.height_mm > 0.0
        && recipe.export.dpi > 0
        && recipe.export.font_base_pt > 0.0)
    {
        return Err(StudioError::InvalidInput(
            "export dimensions/dpi/font must be positive".to_string(),
        ));
    }
    Ok(recipe)
}

/// Scale transform code (0 identity, 1 log10, 2 sqrt).
fn transform_code(name: &str) -> Result<u8, StudioError> {
    Ok(match name.trim().to_ascii_lowercase().as_str() {
        "identity" | "" => 0,
        "log10" | "log" => 1,
        "sqrt" => 2,
        other => {
            return Err(StudioError::InvalidInput(format!(
                "unknown axis transform '{other}'"
            )));
        }
    })
}

/// Resolved column indices for a recipe against a table.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cols {
    pub x: Option<usize>,
    pub y: Option<usize>,
    pub color: Option<usize>,
    pub fill: Option<usize>,
    pub size: Option<usize>,
    pub shape: Option<usize>,
    pub facet: Option<usize>,
    pub label: Option<usize>,
}

/// Render context shared by geoms.
pub struct Ctx<'a> {
    pub table: &'a Table,
    pub recipe: &'a ChartRecipe,
    pub theme: theme::ThemeSpec,
    pub palette: theme::Palette,
    pub font: f64,
    /// Slot categories of the categorical axis (global, first-appearance).
    pub categories: Vec<String>,
    pub x_categories: Vec<String>,
    pub y_categories: Vec<String>,
}

/// Pixel plot rectangle plus axis transform codes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plot {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub tx: u8,
    pub ty: u8,
}

#[derive(Debug, Clone)]
enum Axis {
    Numeric(Vec<(f64, String)>),
    Categorical(Vec<String>),
    None,
}

fn resolve_col(
    table: &Table,
    name: &Option<String>,
    field: &str,
) -> Result<Option<usize>, StudioError> {
    match name {
        None => Ok(None),
        Some(n) => table.column_index(n).map(Some).ok_or_else(|| {
            StudioError::InvalidInput(format!("mapping.{field} column '{n}' not found"))
        }),
    }
}

fn expand(mut lo: f64, mut hi: f64) -> (f64, f64) {
    if !lo.is_finite() || !hi.is_finite() {
        return (0.0, 1.0);
    }
    if hi <= lo {
        lo -= 0.5;
        hi += 0.5;
    } else {
        let pad = (hi - lo) * 0.05;
        lo -= pad;
        hi += pad;
    }
    (lo, hi)
}

fn numeric_domain(values: &[f64], code: u8) -> (f64, f64) {
    let transformed: Vec<f64> = values
        .iter()
        .map(|v| geoms::tf(code, *v))
        .filter(|v| v.is_finite())
        .collect();
    if transformed.is_empty() {
        return (0.0, 1.0);
    }
    let lo = transformed.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = transformed
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    expand(lo, hi)
}

fn fmt_tick(v: f64, code: u8) -> String {
    let data = match code {
        1 => 10f64.powf(v),
        2 => v * v,
        _ => v,
    };
    crate::geoms::format_num(data)
}

fn numeric_axis(dom: (f64, f64), code: u8) -> Axis {
    let ticks = theme::nice_ticks(dom.0, dom.1, 5);
    Axis::Numeric(ticks.into_iter().map(|t| (t, fmt_tick(t, code))).collect())
}

/// Render a chart from a recipe + imported table to an SVG document.
pub fn render(table: &Table, recipe: &ChartRecipe) -> Result<String, StudioError> {
    if recipe.schema_version != 1 {
        return Err(StudioError::InvalidInput(format!(
            "unsupported schema_version {} (expected 1)",
            recipe.schema_version
        )));
    }
    let kind = ChartKind::parse(&recipe.chart_kind)?;
    let mut cols = Cols {
        x: resolve_col(table, &recipe.mapping.x, "x")?,
        y: resolve_col(table, &recipe.mapping.y, "y")?,
        color: resolve_col(table, &recipe.mapping.color, "color")?,
        fill: resolve_col(table, &recipe.mapping.fill, "fill")?,
        size: resolve_col(table, &recipe.mapping.size, "size")?,
        shape: resolve_col(table, &recipe.mapping.shape, "shape")?,
        facet: resolve_col(table, &recipe.mapping.facet, "facet")?,
        label: resolve_col(table, &recipe.mapping.label, "label")?,
    };
    let needs: &[&str] = match kind {
        ChartKind::Scatter
        | ChartKind::Line
        | ChartKind::Smooth
        | ChartKind::Jitter
        | ChartKind::Boxplot
        | ChartKind::Violin
        | ChartKind::Raincloud
        | ChartKind::Tile
        | ChartKind::Ridgeline
        | ChartKind::Lollipop
        | ChartKind::Errorbar
        | ChartKind::Dumbbell
        | ChartKind::Slopegraph
        | ChartKind::Bump => &["x", "y"],
        ChartKind::Histogram | ChartKind::Density | ChartKind::Ecdf | ChartKind::Qq => &["x"],
        ChartKind::Bar => &["x"],
        ChartKind::Likert => &["y"],
        ChartKind::Corr | ChartKind::CorrSpearman => &[],
    };
    geoms::require_cols(table, &cols, needs)?;
    if matches!(
        kind,
        ChartKind::Dumbbell | ChartKind::Slopegraph | ChartKind::Bump
    ) && cols.facet.is_none()
    {
        return Err(StudioError::InvalidInput(
            "chart kind requires mapping.facet (period column)".to_string(),
        ));
    }
    let flip = recipe.scales.flip_coords
        && !matches!(
            kind,
            ChartKind::Corr
                | ChartKind::CorrSpearman
                | ChartKind::Likert
                | ChartKind::Tile
                | ChartKind::Dumbbell
                | ChartKind::Slopegraph
                | ChartKind::Bump
                | ChartKind::Ridgeline
        );
    if flip {
        std::mem::swap(&mut cols.x, &mut cols.y);
        // The swap can move a required column out of the axis a geom reads
        // (e.g. Density needs `x`, which flip just moved to `y`): re-check
        // presence instead of letting compute_axes panic (Bagian 28).
        geoms::require_cols(table, &cols, needs)?;
    }
    let tx = transform_code(&recipe.scales.x_transform)?;
    let ty = transform_code(&recipe.scales.y_transform)?;
    let font = recipe.export.font_px();
    let all_rows: Vec<usize> = (0..table.rows.len()).collect();

    // Categorical slot sets (global across facets for stable scales).
    let x_categories = match cols.x {
        Some(c) if !col_is_numeric(table, c) => {
            distinct_in_order(&text_values(table, &all_rows, c))
        }
        _ => Vec::new(),
    };
    let y_categories = match cols.y {
        Some(c) if !col_is_numeric(table, c) => {
            distinct_in_order(&text_values(table, &all_rows, c))
        }
        _ => Vec::new(),
    };
    let categories = if !x_categories.is_empty() {
        x_categories.clone()
    } else {
        y_categories.clone()
    };
    let ctx = Ctx {
        table,
        recipe,
        theme: theme::theme_by_name(&recipe.theme),
        palette: theme::Palette::parse(&recipe.scales.palette),
        font,
        categories: categories.clone(),
        x_categories: x_categories.clone(),
        y_categories: y_categories.clone(),
    };

    // Domains and axes per kind.
    let (xdom, ydom, x_axis, y_axis) =
        compute_axes(kind, table, &cols, &all_rows, tx, ty, recipe, &ctx)?;

    // Facet panels.
    let facet_values: Vec<String> = match cols.facet {
        Some(fc) => distinct_in_order(&text_values(table, &all_rows, fc)),
        None => vec![String::new()],
    };
    let n_panels = facet_values.len().max(1);
    let panel_cols = (n_panels as f64).sqrt().ceil() as usize;
    let panel_cols = panel_cols.clamp(1, 4);
    let panel_rows = n_panels.div_ceil(panel_cols);

    let width = recipe.export.width_px();
    let height = recipe.export.height_px();
    let legend_groups: Vec<(String, Vec<usize>)> = legend_groups_for(kind, table, &cols, &all_rows);
    let has_legend = legend_groups.len() > 1;
    let margin_l = font * 7.0;
    let margin_r = if has_legend { font * 13.0 } else { font * 3.0 };
    let title_block = if recipe.title.is_some() {
        font * 3.6
    } else {
        font * 0.8
    } + if recipe.subtitle.is_some() {
        font * 1.5
    } else {
        0.0
    };
    let caption_block = if recipe.caption.is_some() {
        font * 2.4
    } else {
        font * 0.8
    };
    let margin_t = title_block + font * 0.6;
    let margin_b = caption_block + font * 2.6;
    let area_x0 = margin_l;
    let area_y0 = margin_t;
    let area_x1 = (width - margin_r).max(area_x0 + font * 4.0);
    let area_y1 = (height - margin_b).max(area_y0 + font * 4.0);
    let panel_w = (area_x1 - area_x0) / panel_cols as f64;
    let panel_h = (area_y1 - area_y0) / panel_rows as f64;

    let mut svg = SvgDoc::new(width, height).map_err(|e| StudioError::Render(e.to_string()))?;
    if !recipe.export.transparent_bg {
        svg.rect(0.0, 0.0, width, height, &ctx.theme.bg)
            .map_err(|e| StudioError::Render(e.to_string()))?;
    }
    if let Some(title) = &recipe.title {
        let _ = svg.text_sized(area_x0, margin_t - font * 1.7, font * 1.35, title);
    }
    if let Some(sub) = &recipe.subtitle {
        let _ = svg.text_sized(area_x0, margin_t - font * 0.45, font * 0.85, sub);
    }

    for (pi, facet_value) in facet_values.iter().enumerate() {
        let pc = pi % panel_cols;
        let pr = pi / panel_cols;
        let rows: Vec<usize> = match cols.facet {
            Some(fc) => all_rows
                .iter()
                .copied()
                .filter(|&r| cell_text(table, r, fc) == *facet_value)
                .collect(),
            None => all_rows.clone(),
        };
        let strip_h = if n_panels > 1 { font * 1.3 } else { 0.0 };
        let plot = Plot {
            x0: area_x0 + pc as f64 * panel_w + font * 0.9,
            y0: area_y0 + pr as f64 * panel_h + strip_h + font * 0.7,
            x1: area_x0 + (pc + 1) as f64 * panel_w - font * 0.9,
            y1: area_y0 + (pr + 1) as f64 * panel_h - font * 1.6,
            tx: if x_axis_is_numeric(&x_axis) { tx } else { 0 },
            ty: if y_axis_is_numeric(&y_axis) { ty } else { 0 },
        };
        draw_frame(
            &mut svg,
            &ctx,
            plot,
            xdom,
            ydom,
            &x_axis,
            &y_axis,
            cols.x
                .and_then(|c| table.columns.get(c))
                .map(|c| c.name.as_str()),
            cols.y
                .and_then(|c| table.columns.get(c))
                .map(|c| c.name.as_str()),
        );
        if n_panels > 1
            && let Some(fc) = cols.facet
        {
            let label = format!("{} = {}", table.columns[fc].name, facet_value);
            let _ = svg.text_centered(
                (plot.x0 + plot.x1) / 2.0,
                plot.y0 - font * 0.75,
                font * 0.85,
                &label,
            );
        }
        dispatch_geom(&mut svg, &ctx, kind, &cols, &rows, plot, xdom, ydom)?;
        draw_annotations(&mut svg, &ctx, recipe, plot, xdom, ydom)?;
    }

    if has_legend {
        let lx = area_x1 + font * 0.8;
        let mut ly = area_y0 + font;
        for (gi, (name, _)) in legend_groups.iter().enumerate() {
            let colour = ctx.palette.color(gi);
            let _ = svg.rect(lx, ly - font * 0.75, font * 0.9, font * 0.9, &colour);
            let _ = svg.text_sized(lx + font * 1.15, ly, font * 0.8, name);
            ly += font * 1.25;
        }
    }
    if let Some(caption) = &recipe.caption {
        let _ = svg.text_sized(area_x0, height - font * 0.7, font * 0.75, caption);
    }
    Ok(svg.finish())
}

fn x_axis_is_numeric(axis: &Axis) -> bool {
    matches!(axis, Axis::Numeric(_))
}
fn y_axis_is_numeric(axis: &Axis) -> bool {
    matches!(axis, Axis::Numeric(_))
}

fn legend_groups_for(
    kind: ChartKind,
    table: &Table,
    cols: &Cols,
    rows: &[usize],
) -> Vec<(String, Vec<usize>)> {
    if !matches!(
        kind,
        ChartKind::Scatter
            | ChartKind::Jitter
            | ChartKind::Line
            | ChartKind::Density
            | ChartKind::Ecdf
    ) {
        return Vec::new();
    }
    group_rows(table, rows, cols.color.or(cols.fill))
}

type AxesResult = Result<((f64, f64), (f64, f64), Axis, Axis), StudioError>;

#[allow(clippy::too_many_arguments)]
fn compute_axes(
    kind: ChartKind,
    table: &Table,
    cols: &Cols,
    all_rows: &[usize],
    tx: u8,
    ty: u8,
    recipe: &ChartRecipe,
    ctx: &Ctx,
) -> AxesResult {
    let num_vals = |col: Option<usize>| -> Vec<f64> {
        match col {
            Some(c) => geoms::num_values(table, all_rows, c),
            None => Vec::new(),
        }
    };
    let x_is_num = cols.x.is_some_and(|c| col_is_numeric(table, c));
    let y_is_num = cols.y.is_some_and(|c| col_is_numeric(table, c));
    let slot_dom = |n: usize| (-0.5, (n as f64 - 0.5).max(0.5));
    let cat_axis = |cats: &[String]| Axis::Categorical(cats.to_vec());

    let (xdom, mut ydom) = match kind {
        ChartKind::Scatter
        | ChartKind::Line
        | ChartKind::Smooth
        | ChartKind::Jitter
        | ChartKind::Boxplot
        | ChartKind::Violin
        | ChartKind::Raincloud
        | ChartKind::Bar
        | ChartKind::Errorbar => {
            if x_is_num && y_is_num {
                (
                    numeric_domain(&num_vals(cols.x), tx),
                    numeric_domain(&num_vals(cols.y), ty),
                )
            } else if !x_is_num && y_is_num {
                (
                    slot_dom(ctx.categories.len()),
                    numeric_domain(&num_vals(cols.y), ty),
                )
            } else if x_is_num && !y_is_num {
                (
                    numeric_domain(&num_vals(cols.x), tx),
                    slot_dom(ctx.categories.len()),
                )
            } else {
                (
                    slot_dom(ctx.categories.len()),
                    numeric_domain(&num_vals(cols.y), ty),
                )
            }
        }
        ChartKind::Histogram => {
            let dom = numeric_domain(&num_vals(cols.x), tx);
            let bins = recipe.options.bins.max(1);
            let values = num_vals(cols.x);
            let mut counts = vec![0usize; bins];
            let width = (dom.1 - dom.0) / bins as f64;
            for &v in &values {
                let tv = geoms::tf(tx, v);
                if tv.is_finite() && width > 0.0 {
                    let idx = (((tv - dom.0) / width) as usize).min(bins - 1);
                    counts[idx] += 1;
                }
            }
            let ymax = counts.iter().copied().max().unwrap_or(1) as f64;
            (dom, (0.0, ymax * 1.05))
        }
        ChartKind::Density | ChartKind::Ridgeline => {
            let dom = numeric_domain(&num_vals(cols.x), tx);
            let mut ymax = 0.0f64;
            let groups = group_rows(
                table,
                all_rows,
                cols.color
                    .or(cols.fill)
                    .or(if matches!(kind, ChartKind::Ridgeline) {
                        cols.y
                    } else {
                        None
                    }),
            );
            for (_, members) in &groups {
                let gvals = geoms::num_values(table, members, cols.x.expect("required"));
                if gvals.len() >= 2 {
                    let bw = stats::kde_bandwidth(&gvals);
                    let grid: Vec<f64> = (0..=32)
                        .map(|i| dom.0 + (dom.1 - dom.0) * i as f64 / 32.0)
                        .collect();
                    let dens = stats::kde_eval(&gvals, &grid, bw);
                    ymax = ymax.max(dens.iter().copied().fold(0.0, f64::max));
                }
            }
            let ydom = if matches!(kind, ChartKind::Ridgeline) {
                (0.0, 1.15)
            } else {
                (0.0, (ymax * 1.05).max(1e-9))
            };
            (dom, ydom)
        }
        ChartKind::Ecdf => (numeric_domain(&num_vals(cols.x), tx), (0.0, 1.0)),
        ChartKind::Qq => {
            let y = numeric_domain(&num_vals(cols.x), ty);
            let x = (-3.2, 3.2);
            (x, y)
        }
        ChartKind::Tile => (
            slot_dom(ctx.x_categories.len()),
            slot_dom(ctx.y_categories.len()),
        ),
        ChartKind::Likert => ((-100.0, 100.0), slot_dom(ctx.categories.len())),
        ChartKind::Corr | ChartKind::CorrSpearman => ((0.0, 1.0), (0.0, 1.0)),
        ChartKind::Lollipop => {
            // x = value domain, y = rank slots (drawn by the geom).
            let mut means: Vec<f64> = Vec::new();
            for cat in &ctx.categories {
                let members: Vec<usize> = all_rows
                    .iter()
                    .copied()
                    .filter(|&r| cols.x.is_some_and(|c| cell_text(table, r, c) == *cat))
                    .collect();
                let vals = geoms::num_values(table, &members, cols.y.expect("required"));
                if !vals.is_empty() {
                    means.push(stats::mean(&vals));
                }
            }
            (
                expand(
                    means.iter().copied().fold(f64::INFINITY, f64::min).min(0.0),
                    means.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                ),
                slot_dom(ctx.categories.len()),
            )
        }
        ChartKind::Dumbbell | ChartKind::Slopegraph => {
            let periods = match cols.facet {
                Some(fc) => distinct_in_order(&text_values(table, all_rows, fc)).len(),
                None => 0,
            };
            (slot_dom(periods), numeric_domain(&num_vals(cols.y), ty))
        }
        ChartKind::Bump => {
            let periods = match cols.facet {
                Some(fc) => distinct_in_order(&text_values(table, all_rows, fc)).len(),
                None => 0,
            };
            let n = ctx.categories.len().max(1) as f64;
            // Inverted: rank 1 at the top.
            (slot_dom(periods), (n + 0.5, 0.5))
        }
    };
    // y overrides (transformed space).
    if let Some(lo) = recipe.scales.y_min {
        ydom.0 = geoms::tf(ty, lo);
    }
    if let Some(hi) = recipe.scales.y_max {
        ydom.1 = geoms::tf(ty, hi);
    }
    if ydom.1 < ydom.0 && !matches!(kind, ChartKind::Bump) {
        return Err(StudioError::InvalidInput(
            "scales.y_min must be <= scales.y_max".to_string(),
        ));
    }

    let x_axis = match kind {
        ChartKind::Corr | ChartKind::CorrSpearman | ChartKind::Ridgeline | ChartKind::Lollipop => {
            if matches!(kind, ChartKind::Ridgeline) {
                numeric_axis(xdom, tx)
            } else {
                Axis::None
            }
        }
        ChartKind::Likert => Axis::Numeric(
            [-100.0, -50.0, 0.0, 50.0, 100.0]
                .into_iter()
                .map(|v| (v, format!("{v:.0}%")))
                .collect(),
        ),
        ChartKind::Tile => cat_axis(&ctx.x_categories),
        ChartKind::Dumbbell | ChartKind::Slopegraph | ChartKind::Bump => {
            let periods = match cols.facet {
                Some(fc) => distinct_in_order(&text_values(table, all_rows, fc)),
                None => Vec::new(),
            };
            cat_axis(&periods)
        }
        _ => {
            if x_is_num {
                numeric_axis(xdom, tx)
            } else {
                cat_axis(&ctx.categories)
            }
        }
    };
    let y_axis = match kind {
        ChartKind::Corr | ChartKind::CorrSpearman | ChartKind::Ridgeline | ChartKind::Lollipop => {
            Axis::None
        }
        ChartKind::Likert => cat_axis(&ctx.categories),
        ChartKind::Tile => cat_axis(&ctx.y_categories),
        ChartKind::Bump => Axis::Numeric(
            (1..=ctx.categories.len())
                .map(|i| (i as f64, i.to_string()))
                .collect(),
        ),
        ChartKind::Ecdf => Axis::Numeric(
            [0.0, 0.25, 0.5, 0.75, 1.0]
                .into_iter()
                .map(|v| (v, fmt_tick(v, ty)))
                .collect(),
        ),
        _ => {
            if y_is_num {
                numeric_axis(ydom, ty)
            } else {
                cat_axis(&ctx.categories)
            }
        }
    };
    // Lollipop x axis is the value axis.
    let x_axis = if matches!(kind, ChartKind::Lollipop) {
        numeric_axis(xdom, tx)
    } else {
        x_axis
    };
    Ok((xdom, ydom, x_axis, y_axis))
}

#[allow(clippy::too_many_arguments)]
fn dispatch_geom(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    kind: ChartKind,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Result<(), StudioError> {
    match kind {
        ChartKind::Scatter => geoms::geom_scatter(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Jitter => geoms::geom_jitter(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Line => geoms::geom_line(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Smooth => geoms::geom_smooth(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Histogram => geoms::geom_histogram(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Density => geoms::geom_density(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Bar => geoms::geom_bar(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Boxplot => geoms::geom_boxplot(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Violin => geoms::geom_violin(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Tile => geoms::geom_tile(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Raincloud => geoms::geom_raincloud(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Ridgeline => geoms::geom_ridgeline(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Likert => geoms::geom_likert(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Corr => geoms::geom_corr(svg, ctx, cols, rows, plot, false),
        ChartKind::CorrSpearman => geoms::geom_corr(svg, ctx, cols, rows, plot, true),
        ChartKind::Lollipop => geoms::geom_lollipop(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Dumbbell | ChartKind::Slopegraph => {
            geoms::geom_dumbbell(svg, ctx, cols, rows, plot, xdom, ydom)
        }
        ChartKind::Bump => geoms::geom_bump(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Errorbar => geoms::geom_errorbar(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Ecdf => geoms::geom_ecdf(svg, ctx, cols, rows, plot, xdom, ydom),
        ChartKind::Qq => geoms::geom_qq(svg, ctx, cols, rows, plot, xdom, ydom),
    }
}

fn axis_fractions(axis: &Axis, dom: (f64, f64)) -> Vec<(f64, String)> {
    match axis {
        Axis::Numeric(ticks) => {
            let span = dom.1 - dom.0;
            ticks
                .iter()
                .map(|(v, label)| {
                    let frac = if span != 0.0 { (v - dom.0) / span } else { 0.5 };
                    (frac, label.clone())
                })
                .collect()
        }
        Axis::Categorical(labels) => labels
            .iter()
            .enumerate()
            .map(|(i, label)| {
                let frac = if labels.is_empty() {
                    0.5
                } else {
                    (i as f64 + 0.5) / labels.len() as f64
                };
                (frac, label.clone())
            })
            .collect(),
        Axis::None => Vec::new(),
    }
}

fn truncate_label(label: &str, max_chars: usize) -> String {
    if label.chars().count() <= max_chars {
        label.to_string()
    } else {
        let head: String = label.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_frame(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
    x_axis: &Axis,
    y_axis: &Axis,
    x_title: Option<&str>,
    y_title: Option<&str>,
) {
    let font = ctx.font;
    let _ = svg.rect_stroked(
        plot.x0,
        plot.y0,
        (plot.x1 - plot.x0).max(0.0),
        (plot.y1 - plot.y0).max(0.0),
        &ctx.theme.panel,
        &ctx.theme.fg,
    );
    let xs = axis_fractions(x_axis, xdom);
    let ys = axis_fractions(y_axis, ydom);
    for (frac, _) in &xs {
        let px = plot.x0 + frac * (plot.x1 - plot.x0);
        let d = format!("M{px:.2} {:.2}L{px:.2} {:.2}", plot.y0, plot.y1);
        let _ = svg.path(&d, "none", &ctx.theme.grid, 0.6);
    }
    for (frac, _) in &ys {
        let py = plot.y1 - frac * (plot.y1 - plot.y0);
        let d = format!("M{:.2} {py:.2}L{:.2} {py:.2}", plot.x0, plot.x1);
        let _ = svg.path(&d, "none", &ctx.theme.grid, 0.6);
    }
    for (frac, label) in &xs {
        let px = plot.x0 + frac * (plot.x1 - plot.x0);
        let _ = svg.text_centered(
            px,
            plot.y1 + font * 0.95,
            font * 0.8,
            &truncate_label(label, 14),
        );
    }
    for (frac, label) in &ys {
        let py = plot.y1 - frac * (plot.y1 - plot.y0);
        let _ = svg.text_centered(
            plot.x0 - font * 0.7,
            py + font * 0.3,
            font * 0.8,
            &truncate_label(label, 12),
        );
    }
    if let Some(title) = x_title
        && !matches!(x_axis, Axis::None)
    {
        let _ = svg.text_centered(
            (plot.x0 + plot.x1) / 2.0,
            plot.y1 + font * 2.1,
            font * 0.95,
            title,
        );
    }
    if let Some(title) = y_title
        && !matches!(y_axis, Axis::None)
    {
        let _ = svg.text_sized(plot.x0, plot.y0 - font * 0.55, font * 0.95, title);
    }
}

fn draw_annotations(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    recipe: &ChartRecipe,
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Result<(), StudioError> {
    let font = ctx.font;
    let line = |svg: &mut SvgDoc,
                x0: f64,
                y0: f64,
                x1: f64,
                y1: f64,
                dashed: bool|
     -> Result<(), StudioError> {
        if dashed {
            let steps = 28;
            for s in 0..steps {
                if s % 2 == 1 {
                    continue;
                }
                let t0 = s as f64 / steps as f64;
                let t1 = (s + 1) as f64 / steps as f64;
                svg.line(
                    x0 + (x1 - x0) * t0,
                    y0 + (y1 - y0) * t0,
                    x0 + (x1 - x0) * t1,
                    y0 + (y1 - y0) * t1,
                    &ctx.theme.fg,
                )
                .map_err(|e| StudioError::Render(e.to_string()))?;
            }
        } else {
            svg.line(x0, y0, x1, y1, &ctx.theme.fg)
                .map_err(|e| StudioError::Render(e.to_string()))?;
        }
        Ok(())
    };
    for ann in &recipe.annotations {
        let dashed = ann.style.eq_ignore_ascii_case("dashed");
        match ann.kind.to_ascii_lowercase().as_str() {
            "hline" => {
                let (_, py) = geoms::pt(plot, xdom, ydom, xdom.0, ann.value);
                line(svg, plot.x0, py, plot.x1, py, dashed)?;
                if let Some(label) = &ann.label {
                    let _ =
                        svg.text_sized(plot.x0 + font * 0.3, py - font * 0.25, font * 0.8, label);
                }
            }
            "vline" => {
                let (px, _) = geoms::pt(plot, xdom, ydom, ann.value, ydom.0);
                line(svg, px, plot.y0, px, plot.y1, dashed)?;
                if let Some(label) = &ann.label {
                    let _ =
                        svg.text_sized(px + font * 0.3, plot.y0 + font * 0.9, font * 0.8, label);
                }
            }
            "text" => {
                if let Some(label) = &ann.label {
                    let (px, _) = geoms::pt(plot, xdom, ydom, ann.value, ydom.0);
                    let _ = svg.text_sized(px, plot.y0 + font * 0.9, font * 0.85, label);
                }
            }
            other => {
                return Err(StudioError::InvalidInput(format!(
                    "unknown annotation kind '{other}'"
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use res_tabular::{Cell, Column, ColumnType};

    fn demo_table() -> Table {
        let col = |name: &str, ty: ColumnType| Column {
            name: name.to_string(),
            column_type: ty,
            missing_count: 0,
            distinct_count: 0,
        };
        Table {
            source_format: "csv".to_string(),
            sheet_name: None,
            columns: vec![
                col("group", ColumnType::Categorical),
                col("score", ColumnType::Numeric),
                col("x", ColumnType::Numeric),
                col("y", ColumnType::Numeric),
            ],
            rows: vec![
                vec![
                    Cell::Text("A".into()),
                    Cell::Numeric(1.0),
                    Cell::Numeric(1.0),
                    Cell::Numeric(2.0),
                ],
                vec![
                    Cell::Text("A".into()),
                    Cell::Numeric(2.0),
                    Cell::Numeric(2.0),
                    Cell::Numeric(4.0),
                ],
                vec![
                    Cell::Text("A".into()),
                    Cell::Numeric(3.0),
                    Cell::Numeric(3.0),
                    Cell::Numeric(6.0),
                ],
                vec![
                    Cell::Text("B".into()),
                    Cell::Numeric(5.0),
                    Cell::Numeric(4.0),
                    Cell::Numeric(5.0),
                ],
                vec![
                    Cell::Text("B".into()),
                    Cell::Numeric(6.0),
                    Cell::Numeric(5.0),
                    Cell::Numeric(5.5),
                ],
                vec![
                    Cell::Text("B".into()),
                    Cell::Numeric(7.0),
                    Cell::Numeric(6.0),
                    Cell::Numeric(7.0),
                ],
            ],
            truncated: false,
            variable_labels: Default::default(),
        }
    }

    fn recipe(kind: &str, mapping_json: &str) -> ChartRecipe {
        parse_recipe(&format!(
            r#"{{"schema_version":1,"chart_kind":"{kind}","mapping":{mapping_json}}}"#
        ))
        .expect("recipe")
    }

    #[test]
    fn module_ids_match_spec() {
        assert_eq!(MODULE_IDS, ["T4-03", "T4-04", "T4-05", "T4-06"]);
    }

    #[test]
    fn export_px_math_matches_spec_example() {
        let spec = ExportSpec::default();
        assert_eq!(spec.width_px(), 2055.0);
        assert_eq!(spec.height_px(), 1299.0);
        let s600 = ExportSpec { dpi: 600, ..spec };
        assert_eq!(s600.width_px(), 4110.0);
    }

    #[test]
    fn recipe_defaults_fill_in() {
        let r = recipe("scatter", r#"{"x":"x","y":"y"}"#);
        assert_eq!(r.options.bins, 30);
        assert_eq!(r.options.smooth_method, "loess");
        assert!(r.options.show_ci_ribbon);
        assert_eq!(r.scales.palette, "okabe_ito");
        assert_eq!(r.export.width_mm, 174.0);
        assert_eq!(r.theme, "classic_apa");
    }

    #[test]
    fn recipe_validation_errors() {
        assert!(matches!(
            parse_recipe(r#"{"schema_version":2,"chart_kind":"scatter"}"#),
            Err(StudioError::InvalidInput(_))
        ));
        assert!(matches!(
            parse_recipe(r#"{"schema_version":1,"chart_kind":"nope"}"#),
            Err(StudioError::InvalidInput(_))
        ));
        assert!(matches!(
            parse_recipe("{not json"),
            Err(StudioError::Parse(_))
        ));
        let table = demo_table();
        let r = recipe("scatter", r#"{"x":"missing_col","y":"y"}"#);
        assert!(matches!(
            render(&table, &r),
            Err(StudioError::InvalidInput(_))
        ));
    }

    #[test]
    fn scatter_is_deterministic() {
        let table = demo_table();
        let r = recipe("scatter", r#"{"x":"x","y":"y","color":"group"}"#);
        let a = render(&table, &r).expect("render a");
        let b = render(&table, &r).expect("render b");
        assert_eq!(a, b);
        assert!(a.contains("<circle"), "expected points");
        assert!(a.contains(r#"width="2055.00""#), "canvas px: {a:.120}");
    }

    #[test]
    fn scatter_legend_lists_each_group_with_a_swatch() {
        // Bagian 25 (lanjutan butir legenda Bagian 17): konten legenda, bukan
        // sekadar SVG yang well-formed — scatter dengan pemetaan warna atas
        // dua kelompok menampilkan nama kedua kelompok + satu rect swatch
        // per kelompok; scatter yang sama tanpa pemetaan warna tidak
        // menampilkan legenda sama sekali.
        let table = demo_table();
        let coloured = recipe("scatter", r#"{"x":"x","y":"y","color":"group"}"#);
        let plain = recipe("scatter", r#"{"x":"x","y":"y"}"#);
        let svg = render(&table, &coloured).expect("render coloured");
        let bare = render(&table, &plain).expect("render plain");
        assert!(svg.contains(">A<"), "legend lists group A");
        assert!(svg.contains(">B<"), "legend lists group B");
        assert!(!bare.contains(">A<"), "no colour mapping, no legend");
        let rects = |s: &str| s.matches("<rect").count();
        assert_eq!(rects(&svg), rects(&bare) + 2, "one swatch per group");
    }

    #[test]
    fn jitter_seed_reproducible() {
        let table = demo_table();
        let mk = |seed: u64| {
            parse_recipe(&format!(
                r#"{{"schema_version":1,"chart_kind":"jitter","mapping":{{"x":"group","y":"score"}},"options":{{"seed":{seed}}}}}"#
            ))
            .expect("recipe")
        };
        let a = render(&table, &mk(42)).expect("r42a");
        let b = render(&table, &mk(42)).expect("r42b");
        let c = render(&table, &mk(7)).expect("r7");
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn density_with_flip_and_no_y_is_an_error_not_a_panic() {
        // Bagian 28 regression: flip_coords swaps x/y after the presence
        // check; Density (needs x) with only x mapped must come back as
        // InvalidInput, not panic inside compute_axes.
        let table = demo_table();
        let r = parse_recipe(
            r#"{"schema_version":1,"chart_kind":"density","mapping":{"x":"score"},"scales":{"flip_coords":true}}"#,
        )
        .expect("recipe");
        assert!(matches!(
            render(&table, &r),
            Err(StudioError::InvalidInput(_))
        ));
    }

    #[test]
    fn boxplot_bar_raincloud_render() {
        let table = demo_table();
        for kind in [
            "boxplot",
            "bar",
            "raincloud",
            "violin",
            "density",
            "histogram",
            "line",
            "smooth",
            "ecdf",
            "qq",
            "errorbar",
            "lollipop",
        ] {
            let mapping =
                if kind == "histogram" || kind == "density" || kind == "ecdf" || kind == "qq" {
                    r#"{"x":"score"}"#
                } else if kind == "line" || kind == "smooth" {
                    r#"{"x":"x","y":"y"}"#
                } else {
                    r#"{"x":"group","y":"score"}"#
                };
            let r = recipe(kind, mapping);
            let svg = render(&table, &r).unwrap_or_else(|e| panic!("{kind}: {e}"));
            assert!(svg.contains("<svg"), "{kind} produced svg");
            assert!(svg.len() > 200, "{kind} not empty");
        }
    }

    #[test]
    fn corr_matrix_marks_perfect_correlation() {
        let table = demo_table();
        let r = recipe("corr", "{}");
        let svg = render(&table, &r).expect("corr");
        assert!(
            svg.contains("***"),
            "perfect correlation should be starred: {svg:.200}"
        );
        assert!(svg.contains(">1.00<") || svg.contains("1.00"));
    }

    #[test]
    fn likert_diverging_renders() {
        let col = |name: &str, ty: ColumnType| Column {
            name: name.to_string(),
            column_type: ty,
            missing_count: 0,
            distinct_count: 0,
        };
        let mut rows = Vec::new();
        for v in [1, 1, 2, 3, 4, 5, 5, 4, 3, 2] {
            rows.push(vec![Cell::Text("Q1".into()), Cell::Integer(v)]);
        }
        let table = Table {
            source_format: "csv".to_string(),
            sheet_name: None,
            columns: vec![
                col("item", ColumnType::Text),
                col("resp", ColumnType::Integer),
            ],
            rows,
            truncated: false,
            variable_labels: Default::default(),
        };
        let r = parse_recipe(
            r#"{"schema_version":1,"chart_kind":"likert","mapping":{"x":"item","y":"resp"},"options":{"likert_levels":5,"show_values":true}}"#,
        )
        .expect("recipe");
        let svg = render(&table, &r).expect("likert");
        assert!(svg.contains('%'), "expected percent labels");
        assert!(svg.contains("<rect"), "expected bars");
    }

    #[test]
    fn facet_and_annotations_render() {
        let table = demo_table();
        let r = parse_recipe(
            r#"{"schema_version":1,"chart_kind":"scatter","mapping":{"x":"x","y":"y","facet":"group"},"annotations":[{"kind":"hline","value":4.0,"label":"mean","style":"dashed"}]}"#,
        )
        .expect("recipe");
        let svg = render(&table, &r).expect("facet");
        assert!(svg.contains("group = A"));
        assert!(svg.contains("group = B"));
        assert!(svg.contains("mean"));
    }

    #[test]
    fn themes_and_palettes_apply() {
        let table = demo_table();
        let r = parse_recipe(
            r#"{"schema_version":1,"chart_kind":"scatter","mapping":{"x":"x","y":"y"},"theme":"dark","scales":{"palette":"viridis"}}"#,
        )
        .expect("recipe");
        let svg = render(&table, &r).expect("dark");
        assert!(svg.contains("#1E1E1E"), "dark bg");
        assert!(svg.contains("#440154"), "viridis first colour");
    }
}
