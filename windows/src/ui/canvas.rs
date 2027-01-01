//! Kanvas peta jaringan (master §4.7, ADR-0101).
//!
//! - Buffer datar: posisi, klaster, PageRank, derajat disimpan sebagai
//!   vektor lurus, bukan objek per node.
//! - Culling viewport: node di luar layar dilewati; edge dilewati bila
//!   kedua ujungnya di luar layar (pendekatan konservatif untuk garis
//!   yang melintas layar — dicatat di ADR-0101).
//! - LOD sederhana: label hanya untuk 25 node berderajat tertinggi dan
//!   hanya saat zoom ≥ 0.8.
//! - Warna: Okabe-Ito untuk klaster (+ bentuk untuk klaster ke-9+),
//!   atau colormap Viridis/Plasma/VOS Classic untuk overlay PageRank.

use crate::theme::colormaps::{self, Rgb};
use crate::theme::palette::{self, NodeShape, Palette};
use crate::ui::camera;
use bibsna_core::engine::AnalysisBundle;
use bibsna_model::Graph;
use std::collections::HashMap;

/// Mode warna node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Clusters,
    Viridis,
    Plasma,
    VosClassic,
}

impl Overlay {
    /// Semua pilihan untuk combo box.
    pub const ALL: [Overlay; 4] = [
        Overlay::Clusters,
        Overlay::Viridis,
        Overlay::Plasma,
        Overlay::VosClassic,
    ];

    /// Nama palet (nama produk/standar, tidak diterjemahkan).
    pub fn label(self) -> &'static str {
        match self {
            Overlay::Clusters => "Okabe-Ito (clusters)",
            Overlay::Viridis => "Viridis (PageRank)",
            Overlay::Plasma => "Plasma (PageRank)",
            Overlay::VosClassic => "VOS Classic (PageRank)",
        }
    }
}

/// Tampilan kanvas dari panel Inspector (W-06): skala node, opasitas edge,
/// dan tampil/sembunyi label.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Appearance {
    pub node_scale: f32,
    pub edge_opacity: f32,
    pub show_labels: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            node_scale: 1.0,
            edge_opacity: 0.35,
            show_labels: true,
        }
    }
}

/// Keadaan kamera: geser dan zoom.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub pan: egui::Vec2,
    pub zoom: f32,
    /// Rotasi kamera dalam radian (tombol `R` / `Shift+R`, §5.16).
    pub rotation: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            pan: egui::Vec2::ZERO,
            zoom: 1.0,
            rotation: 0.0,
        }
    }
}

/// Data peta yang sudah berbentuk buffer datar.
pub struct Scene {
    pub positions: Vec<(f64, f64)>,
    pub clusters: Vec<u32>,
    pub pagerank: Vec<f64>,
    pub degree: Vec<usize>,
    pub labels: Vec<String>,
    /// (indeks sumber, indeks target, bobot).
    pub edges: Vec<(usize, usize, f32)>,
    /// Urutan node menurun berdasarkan derajat (untuk label).
    pub label_order: Vec<usize>,
    /// (min_x, max_x, min_y, max_y) dari posisi yang finit.
    pub bounds: (f64, f64, f64, f64),
    pub modularity: f64,
    pub community_count: usize,
}

impl Scene {
    /// Susun buffer dari graf + hasil analisis. `None` bila ukuran
    /// data tidak sejajar (indeks node tidak konsisten).
    pub fn from_analysis(graph: &Graph, analysis: &AnalysisBundle) -> Option<Self> {
        let n = graph.nodes.len();
        if analysis.layout.positions.len() != n
            || analysis.communities.assignment.len() != n
            || analysis.pagerank.len() != n
            || analysis.degree.len() != n
        {
            return None;
        }
        let index: HashMap<&str, usize> = graph
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.as_str(), i))
            .collect();
        let edges: Vec<(usize, usize, f32)> = graph
            .edges
            .iter()
            .filter_map(|e| {
                let a = *index.get(e.source.as_str())?;
                let b = *index.get(e.target.as_str())?;
                Some((a, b, e.weight as f32))
            })
            .collect();
        let positions = analysis.layout.positions.clone();
        let mut bounds = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for &(x, y) in &positions {
            if x.is_finite() && y.is_finite() {
                bounds.0 = bounds.0.min(x);
                bounds.1 = bounds.1.max(x);
                bounds.2 = bounds.2.min(y);
                bounds.3 = bounds.3.max(y);
            }
        }
        if bounds.0 > bounds.1 || bounds.2 > bounds.3 {
            bounds = (0.0, 1.0, 0.0, 1.0);
        }
        let degree = analysis.degree.clone();
        let mut label_order: Vec<usize> = (0..n).collect();
        label_order.sort_by(|&a, &b| degree[b].cmp(&degree[a]).then(a.cmp(&b)));
        Some(Self {
            positions,
            clusters: analysis.communities.assignment.clone(),
            pagerank: analysis.pagerank.clone(),
            degree,
            labels: graph.nodes.iter().map(|node| node.label.clone()).collect(),
            edges,
            label_order,
            bounds,
            modularity: analysis.communities.modularity,
            community_count: analysis.communities.count,
        })
    }
}

/// LUT untuk overlay; `None` berarti mode klaster Okabe-Ito.
fn lut_for(overlay: Overlay) -> Option<[Rgb; 256]> {
    match overlay {
        Overlay::Clusters => None,
        Overlay::Viridis => Some(colormaps::viridis_lut()),
        Overlay::Plasma => Some(colormaps::plasma_lut()),
        Overlay::VosClassic => Some(colormaps::vos_classic_lut()),
    }
}

fn polygon(points: Vec<egui::Pos2>, fill: egui::Color32) -> egui::Shape {
    egui::Shape::convex_polygon(points, fill, egui::Stroke::NONE)
}

/// Gambar kanvas dan proses interaksi (geser, zoom, pilih node).
#[allow(clippy::too_many_arguments)] // Semua argumen diperlukan oleh kanvas (kamera, pilihan, sorotan, tampilan).
pub fn draw(
    ui: &mut egui::Ui,
    scene: &Scene,
    view: &mut View,
    overlay: Overlay,
    pal: &Palette,
    selected: &mut Option<usize>,
    highlight: Option<&[bool]>,
    look: &Appearance,
) {
    let size = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(
        rect,
        egui::CornerRadius::ZERO,
        palette::to_color32(pal.canvas_bg),
    );

    if response.dragged() {
        view.pan += response.drag_delta();
    }
    let center_w = camera::bounds_center(scene.bounds);
    let base = camera::fit_scale(&scene.positions, center_w, view.rotation, rect.size());
    let center_s = rect.center();
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            let factor = 1.0 + scroll * 0.002;
            match ui.input(|i| i.pointer.hover_pos()) {
                // Zoom di kursor (master §5.23): titik di bawah kursor tetap.
                Some(p) => {
                    let (zoom, pan) = camera::zoom_about(
                        p,
                        center_s,
                        view.pan,
                        center_w,
                        base,
                        view.zoom,
                        view.rotation,
                        factor,
                    );
                    view.zoom = zoom;
                    view.pan = pan;
                }
                None => {
                    view.zoom = (view.zoom * factor).clamp(camera::ZOOM_MIN, camera::ZOOM_MAX);
                }
            }
        }
    }

    let pan = view.pan;
    let screen: Vec<egui::Pos2> = scene
        .positions
        .iter()
        .map(|&w| camera::to_screen(w, center_w, base, view.zoom, view.rotation, pan, center_s))
        .collect();

    if response.clicked() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let mut best: Option<(usize, f32)> = None;
            for (i, s) in screen.iter().enumerate() {
                let d = s.distance(pointer);
                if d <= 8.0 && best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((i, d));
                }
            }
            *selected = best.map(|(i, _)| i);
        }
    }

    // Hover (W-05): label dan derajat node terdekat di bawah kursor.
    if let Some(pointer) = response.hover_pos() {
        let mut best: Option<(usize, f32)> = None;
        for (i, s) in screen.iter().enumerate() {
            let d = s.distance(pointer);
            if d <= 8.0 && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((i, d));
            }
        }
        if let Some((i, _)) = best {
            let text = format!("{} · {}", scene.labels[i], scene.degree[i]);
            let at = pointer + egui::vec2(12.0, 12.0);
            let font = egui::FontId::proportional(12.0);
            let painter = ui.painter();
            // Bayangan tipis agar tetap terbaca di atas edge.
            painter.text(
                at + egui::vec2(1.0, 1.0),
                egui::Align2::LEFT_TOP,
                &text,
                font.clone(),
                egui::Color32::from_black_alpha(220),
            );
            painter.text(
                at,
                egui::Align2::LEFT_TOP,
                &text,
                font,
                egui::Color32::from_white_alpha(245),
            );
        }
    }

    let cull = rect.expand(8.0);
    let sel: Option<usize> = *selected;

    // Edge.
    let edge_alpha = (look.edge_opacity.clamp(0.0, 1.0) * 255.0) as u8;
    let edge_color = palette::to_color32_a(pal.canvas_edge, edge_alpha);
    let hi_color = palette::to_color32_a(pal.canvas_edge_highlight, 200);
    for &(a, b, w) in &scene.edges {
        let (pa, pb) = (screen[a], screen[b]);
        if !(cull.contains(pa) || cull.contains(pb)) {
            continue;
        }
        let touches_selection = sel.is_some_and(|s| s == a || s == b);
        let stroke = if touches_selection {
            egui::Stroke::new(1.5, hi_color)
        } else {
            egui::Stroke::new(0.4 + w.min(4.0) * 0.15, edge_color)
        };
        painter.line_segment([pa, pb], stroke);
    }

    // Node (dengan bentuk per klaster untuk klaster ke-9+).
    let lut = lut_for(overlay);
    let (pr_min, pr_max) = scene
        .pagerank
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let pr_span = (pr_max - pr_min).max(1e-12);
    for (i, &p) in screen.iter().enumerate() {
        if !cull.contains(p) {
            continue;
        }
        let cluster = scene.clusters[i] as usize;
        let color = match &lut {
            None => palette::to_color32(palette::cluster_color(cluster)),
            Some(table) => {
                let t = (scene.pagerank[i] - pr_min) / pr_span;
                palette::to_color32(colormaps::sample(table, t))
            }
        };
        // Sorotan (ego/path): node di luar sorotan dipudarkan.
        let color = match highlight {
            Some(h) if !h.get(i).copied().unwrap_or(false) => {
                egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 40)
            }
            _ => color,
        };
        let r = (3.0 + (scene.degree[i] as f32).sqrt() * 1.2).min(14.0) * look.node_scale;
        match palette::shape_for_cluster(cluster) {
            NodeShape::Circle => {
                painter.circle_filled(p, r, color);
            }
            NodeShape::Square => {
                painter.rect_filled(
                    egui::Rect::from_center_size(p, egui::Vec2::splat(r * 2.0)),
                    egui::CornerRadius::ZERO,
                    color,
                );
            }
            NodeShape::Triangle => {
                painter.add(polygon(
                    vec![
                        p + egui::vec2(0.0, -r),
                        p + egui::vec2(r, r),
                        p + egui::vec2(-r, r),
                    ],
                    color,
                ));
            }
            NodeShape::Diamond => {
                painter.add(polygon(
                    vec![
                        p + egui::vec2(0.0, -r),
                        p + egui::vec2(r, 0.0),
                        p + egui::vec2(0.0, r),
                        p + egui::vec2(-r, 0.0),
                    ],
                    color,
                ));
            }
        }
        if sel == Some(i) {
            painter.circle_stroke(
                p,
                r + 3.0,
                egui::Stroke::new(2.0, palette::to_color32(pal.canvas_selection)),
            );
        }
    }

    // Label (LOD: hanya zoom cukup, hanya node teratas).
    if view.zoom >= 0.8 && look.show_labels {
        for &i in scene.label_order.iter().take(25) {
            let p = screen[i];
            if !cull.contains(p) {
                continue;
            }
            painter.text(
                p + egui::vec2(6.0, 0.0),
                egui::Align2::LEFT_CENTER,
                scene.labels[i].as_str(),
                egui::FontId::proportional(11.0),
                palette::to_color32(pal.canvas_label),
            );
        }
    }
}
