//! Tema visual: token warna (`palette`), LUT colormap (`colormaps`),
//! dan penerapan ke `egui::Visuals`.

pub mod colormaps;
pub mod palette;

use palette::{to_color32, ThemeMode};

/// Terapkan palet mode aktif ke konteks egui (dipanggil tiap frame;
/// biayanya kecil).
pub fn apply(ctx: &egui::Context, mode: ThemeMode) {
    let p = mode.palette();
    let mut visuals = match mode {
        ThemeMode::Light => egui::Visuals::light(),
        ThemeMode::Dark => egui::Visuals::dark(),
    };
    visuals.panel_fill = to_color32(p.bg_surface);
    visuals.window_fill = to_color32(p.bg_raised);
    visuals.override_text_color = Some(to_color32(p.text_primary));
    visuals.selection.bg_fill = to_color32(p.accent);
    visuals.hyperlink_color = to_color32(p.accent);
    ctx.set_visuals(visuals);
}

/// Teks angka dengan font monospace: setiap digit memakai lebar yang sama
/// sehingga kolom angka sejajar (pengganti `tabular-nums`, yang belum didukung
/// egui 0.38 melalui API publik).
pub fn numeric(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).monospace()
}
