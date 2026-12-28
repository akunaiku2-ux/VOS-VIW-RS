//! Matematika kamera kanvas (master §5.23) sebagai fungsi murni. Kamera belum
//! mendukung rotasi (θ = 0); `R` belum dipetakan.
//!
//! Layar = pusat_layar + (dunia − pusat_dunia) · skala + geser, dengan
//! skala = skala_dasar · zoom. Zoom di kursor menjaga titik dunia di bawah kursor.

use egui::{Pos2, Vec2};

/// Batas zoom kamera (sama dengan keyboard dan roda mouse).
pub const ZOOM_MIN: f32 = 0.2;
pub const ZOOM_MAX: f32 = 20.0;

/// Margin fit: graf mengisi 90% viewport.
const FIT_MARGIN: f64 = 0.9;

/// Pusat kotak pembatas dalam koordinat dunia.
pub fn bounds_center(bounds: (f64, f64, f64, f64)) -> (f64, f64) {
    let (min_x, max_x, min_y, max_y) = bounds;
    ((min_x + max_x) / 2.0, (min_y + max_y) / 2.0)
}

/// Skala dasar agar kotak pembatas muat di viewport (zoom = 1). Lebar atau tinggi
/// nol (satu node, atau semua node segaris) memakai 1.0 agar tidak membagi nol.
pub fn base_scale(bounds: (f64, f64, f64, f64), viewport: Vec2) -> f64 {
    let (min_x, max_x, min_y, max_y) = bounds;
    let w = if max_x - min_x > 1.0e-12 {
        max_x - min_x
    } else {
        1.0
    };
    let h = if max_y - min_y > 1.0e-12 {
        max_y - min_y
    } else {
        1.0
    };
    let s = (f64::from(viewport.x) / w).min(f64::from(viewport.y) / h) * FIT_MARGIN;
    if s.is_finite() && s > 0.0 {
        s
    } else {
        1.0
    }
}

/// Dunia → layar.
pub fn to_screen(
    world: (f64, f64),
    center_w: (f64, f64),
    base: f64,
    zoom: f32,
    pan: Vec2,
    center_s: Pos2,
) -> Pos2 {
    let k = base * f64::from(zoom);
    Pos2::new(
        center_s.x + ((world.0 - center_w.0) * k) as f32 + pan.x,
        center_s.y + ((world.1 - center_w.1) * k) as f32 + pan.y,
    )
}

/// Layar → dunia (invers `to_screen`).
pub fn to_world(
    screen: Pos2,
    center_w: (f64, f64),
    base: f64,
    zoom: f32,
    pan: Vec2,
    center_s: Pos2,
) -> (f64, f64) {
    let k = base * f64::from(zoom);
    if k <= 0.0 || !k.is_finite() {
        return center_w;
    }
    (
        f64::from(screen.x - center_s.x - pan.x) / k + center_w.0,
        f64::from(screen.y - center_s.y - pan.y) / k + center_w.1,
    )
}

/// Zoom dengan faktor `factor` di titik kursor `pointer`. Mengembalikan zoom dan
/// geser baru; titik dunia di bawah kursor tidak berpindah.
pub fn zoom_about(
    pointer: Pos2,
    center_s: Pos2,
    pan: Vec2,
    center_w: (f64, f64),
    base: f64,
    zoom: f32,
    factor: f32,
) -> (f32, Vec2) {
    let zoom_new = (zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
    let w = to_world(pointer, center_w, base, zoom, pan, center_s);
    let k_new = base * f64::from(zoom_new);
    let pan_new = Vec2::new(
        pointer.x - center_s.x - ((w.0 - center_w.0) * k_new) as f32,
        pointer.y - center_s.y - ((w.1 - center_w.1) * k_new) as f32,
    );
    (zoom_new, pan_new)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: (f64, f64, f64, f64) = (0.0, 10.0, 0.0, 4.0);
    const VIEW: Vec2 = Vec2::new(800.0, 600.0);

    fn setup() -> ((f64, f64), f64, Pos2, Vec2) {
        let cw = bounds_center(BOUNDS);
        let base = base_scale(BOUNDS, VIEW);
        (cw, base, Pos2::new(400.0, 300.0), Vec2::new(13.0, -7.0))
    }

    #[test]
    fn world_screen_round_trip() {
        let (cw, base, cs, pan) = setup();
        for &x in &[0.0, 2.5, 7.0, 10.0] {
            for &y in &[0.0, 1.25, 4.0] {
                let s = to_screen((x, y), cw, base, 1.7, pan, cs);
                let (wx, wy) = to_world(s, cw, base, 1.7, pan, cs);
                let ok = (wx - x).abs() < 1e-4 && (wy - y).abs() < 1e-4;
                assert!(ok, "({x},{y}) -> ({wx},{wy})");
            }
        }
    }

    #[test]
    fn zoom_at_cursor_keeps_point_under_pointer() {
        let (cw, base, cs, pan) = setup();
        let zoom = 1.3;
        let pointer = Pos2::new(612.0, 150.0);
        let before = to_world(pointer, cw, base, zoom, pan, cs);
        let (z2, pan2) = zoom_about(pointer, cs, pan, cw, base, zoom, 1.1);
        assert!((z2 - zoom * 1.1).abs() < 1e-5);
        let after = to_world(pointer, cw, base, z2, pan2, cs);
        assert!((after.0 - before.0).abs() < 1e-4 && (after.1 - before.1).abs() < 1e-4);
    }

    #[test]
    fn zoom_is_clamped_to_camera_range() {
        let (cw, base, cs, pan) = setup();
        let p = Pos2::new(500.0, 320.0);
        let (hi, _) = zoom_about(p, cs, pan, cw, base, 10.0, 1000.0);
        let (lo, _) = zoom_about(p, cs, pan, cw, base, 1.0, 1e-6);
        assert_eq!(hi, ZOOM_MAX);
        assert_eq!(lo, ZOOM_MIN);
    }

    #[test]
    fn fit_is_finite_for_degenerate_graphs() {
        let cases = [
            (0.0, 0.0, 0.0, 0.0),
            (5.0, 5.0, 5.0, 5.0),
            (0.0, 10.0, 3.0, 3.0),
        ];
        for bounds in cases {
            let s = base_scale(bounds, VIEW);
            assert!(s.is_finite() && s > 0.0, "{bounds:?} -> {s}");
        }
    }

    #[test]
    fn single_node_sits_at_viewport_center() {
        let bounds = (5.0, 5.0, 5.0, 5.0);
        let cw = bounds_center(bounds);
        let base = base_scale(bounds, VIEW);
        let cs = Pos2::new(400.0, 300.0);
        let s = to_screen((5.0, 5.0), cw, base, 1.0, Vec2::ZERO, cs);
        assert!((s.x - cs.x).abs() < 1e-4 && (s.y - cs.y).abs() < 1e-4);
    }
}
