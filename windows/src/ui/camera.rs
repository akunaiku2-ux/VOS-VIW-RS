//! Matematika kamera kanvas (master §5.23) sebagai fungsi murni.
//!
//! Layar = pusat_layar + geser + R(θ) · (dunia − pusat_dunia) · skala
//! dengan skala = skala_dasar · zoom dan θ = rotasi kamera (radian).
//! Zoom di kursor menjaga titik dunia di bawah kursor tetap.

use egui::{Pos2, Vec2};

/// Batas zoom kamera (sama dengan keyboard dan roda mouse).
pub const ZOOM_MIN: f32 = 0.2;
pub const ZOOM_MAX: f32 = 20.0;

/// Margin fit: graf mengisi 90% viewport.
const FIT_MARGIN: f64 = 0.9;
/// Langkah rotasi per tekan `R` (90° searah jarum jam).
pub const ROTATE_STEP: f32 = std::f32::consts::FRAC_PI_2;

/// Pusat kotak pembatas dalam koordinat dunia.
pub fn bounds_center(bounds: (f64, f64, f64, f64)) -> (f64, f64) {
    let (min_x, max_x, min_y, max_y) = bounds;
    ((min_x + max_x) / 2.0, (min_y + max_y) / 2.0)
}

/// Skala dasar agar semua titik setelah rotasi θ muat di viewport (zoom = 1).
///
/// Dihitung dari titik sebenarnya: setiap titik diputar terhadap `center`, lalu
/// setengah lebar dan tinggi kotak hasil dipakai. Sumbu tanpa jarak (satu node,
/// atau graf segaris) tidak membatasi skala, sehingga tidak ada pembagian nol.
pub fn fit_scale(points: &[(f64, f64)], center: (f64, f64), rot: f32, viewport: Vec2) -> f64 {
    let (sin, cos) = (f64::from(rot).sin(), f64::from(rot).cos());
    let (mut hx, mut hy) = (0.0_f64, 0.0_f64);
    for &(x, y) in points {
        let (dx, dy) = (x - center.0, y - center.1);
        let rx = (dx * cos - dy * sin).abs();
        let ry = (dx * sin + dy * cos).abs();
        hx = hx.max(rx);
        hy = hy.max(ry);
    }
    const EPS: f64 = 1.0e-12;
    let sx = if hx > EPS {
        f64::from(viewport.x) / (2.0 * hx)
    } else {
        f64::INFINITY
    };
    let sy = if hy > EPS {
        f64::from(viewport.y) / (2.0 * hy)
    } else {
        f64::INFINITY
    };
    let s = sx.min(sy) * FIT_MARGIN;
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
    rot: f32,
    pan: Vec2,
    center_s: Pos2,
) -> Pos2 {
    let k = base * f64::from(zoom);
    let (sin, cos) = (f64::from(rot).sin(), f64::from(rot).cos());
    let (dx, dy) = ((world.0 - center_w.0) * k, (world.1 - center_w.1) * k);
    let rx = dx * cos - dy * sin;
    let ry = dx * sin + dy * cos;
    Pos2::new(
        center_s.x + rx as f32 + pan.x,
        center_s.y + ry as f32 + pan.y,
    )
}

/// Layar → dunia (invers `to_screen`).
pub fn to_world(
    screen: Pos2,
    center_w: (f64, f64),
    base: f64,
    zoom: f32,
    rot: f32,
    pan: Vec2,
    center_s: Pos2,
) -> (f64, f64) {
    let k = base * f64::from(zoom);
    if k <= 0.0 || !k.is_finite() {
        return center_w;
    }
    let (sin, cos) = (f64::from(rot).sin(), f64::from(rot).cos());
    let rx = f64::from(screen.x - center_s.x - pan.x);
    let ry = f64::from(screen.y - center_s.y - pan.y);
    // R(−θ): kebalikan rotasi.
    let dx = rx * cos + ry * sin;
    let dy = -rx * sin + ry * cos;
    (dx / k + center_w.0, dy / k + center_w.1)
}

/// Zoom dengan faktor `factor` di titik kursor `pointer`. Mengembalikan zoom dan
/// geser baru; titik dunia di bawah kursor tidak berpindah.
#[allow(clippy::too_many_arguments)]
pub fn zoom_about(
    pointer: Pos2,
    center_s: Pos2,
    pan: Vec2,
    center_w: (f64, f64),
    base: f64,
    zoom: f32,
    rot: f32,
    factor: f32,
) -> (f32, Vec2) {
    let zoom_new = (zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
    let w = to_world(pointer, center_w, base, zoom, rot, pan, center_s);
    let k_new = base * f64::from(zoom_new);
    let (sin, cos) = (f64::from(rot).sin(), f64::from(rot).cos());
    let (dx, dy) = ((w.0 - center_w.0) * k_new, (w.1 - center_w.1) * k_new);
    let ox = dx * cos - dy * sin;
    let oy = dx * sin + dy * cos;
    let pan_new = Vec2::new(
        pointer.x - center_s.x - ox as f32,
        pointer.y - center_s.y - oy as f32,
    );
    (zoom_new, pan_new)
}

/// Rotasi baru setelah satu langkah `R` (`clockwise`) atau `Shift+R`.
/// Hasil dinormalisasi ke [0, 2π) agar tidak tumbuh tanpa batas.
pub fn step_rotation(rot: f32, clockwise: bool) -> f32 {
    let next = if clockwise {
        rot + ROTATE_STEP
    } else {
        rot - ROTATE_STEP
    };
    next.rem_euclid(std::f32::consts::TAU)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Vec2 = Vec2::new(800.0, 600.0);
    const PTS: [(f64, f64); 4] = [(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (0.0, 4.0)];

    fn setup(rot: f32) -> ((f64, f64), f64, Pos2, Vec2) {
        let cw = bounds_center((0.0, 10.0, 0.0, 4.0));
        let base = fit_scale(&PTS, cw, rot, VIEW);
        (cw, base, Pos2::new(400.0, 300.0), Vec2::new(13.0, -7.0))
    }

    fn close(a: Pos2, b: Pos2) -> bool {
        (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3
    }

    #[test]
    fn world_screen_round_trip_with_rotation() {
        for rot in [0.0_f32, 0.7, std::f32::consts::PI, 4.9] {
            let (cw, base, cs, pan) = setup(rot);
            for &x in &[0.0, 2.5, 7.0, 10.0] {
                for &y in &[0.0, 1.25, 4.0] {
                    let s = to_screen((x, y), cw, base, 1.7, rot, pan, cs);
                    let (wx, wy) = to_world(s, cw, base, 1.7, rot, pan, cs);
                    assert!((wx - x).abs() < 1e-4 && (wy - y).abs() < 1e-4, "rot {rot}");
                }
            }
        }
    }

    #[test]
    fn quarter_turn_moves_point_by_rotation_matrix() {
        let (cw, base, cs, _) = setup(0.0);
        let a = to_screen((10.0, 2.0), cw, base, 1.0, 0.0, Vec2::ZERO, cs);
        let b = to_screen(
            (10.0, 2.0),
            cw,
            base,
            1.0,
            std::f32::consts::FRAC_PI_2,
            Vec2::ZERO,
            cs,
        );
        // Rotasi 90° memetakan (dx, dy) → (−dy, dx) pada layar.
        let (dx, dy) = (a.x - cs.x, a.y - cs.y);
        assert!(close(b, Pos2::new(cs.x - dy, cs.y + dx)), "{a:?} {b:?}");
    }

    #[test]
    fn zoom_at_cursor_keeps_point_under_pointer_with_rotation() {
        let rot = 0.9;
        let (cw, base, cs, pan) = setup(rot);
        let zoom = 1.3;
        let pointer = Pos2::new(612.0, 150.0);
        let before = to_world(pointer, cw, base, zoom, rot, pan, cs);
        let (z2, pan2) = zoom_about(pointer, cs, pan, cw, base, zoom, rot, 1.1);
        assert!((z2 - zoom * 1.1).abs() < 1e-5);
        let after = to_world(pointer, cw, base, z2, rot, pan2, cs);
        assert!((after.0 - before.0).abs() < 1e-4 && (after.1 - before.1).abs() < 1e-4);
    }

    #[test]
    fn zoom_is_clamped_to_camera_range() {
        let (cw, base, cs, pan) = setup(0.0);
        let p = Pos2::new(500.0, 320.0);
        let (hi, _) = zoom_about(p, cs, pan, cw, base, 10.0, 0.0, 1000.0);
        let (lo, _) = zoom_about(p, cs, pan, cw, base, 1.0, 0.0, 1e-6);
        assert_eq!(hi, ZOOM_MAX);
        assert_eq!(lo, ZOOM_MIN);
    }

    #[test]
    fn fit_is_finite_for_degenerate_graphs() {
        let cases: [&[(f64, f64)]; 3] = [
            &[(0.0, 0.0)],
            &[(5.0, 5.0), (5.0, 5.0)],
            &[(0.0, 3.0), (10.0, 3.0)],
        ];
        for pts in cases {
            let c = (pts[0].0, pts[0].1);
            for rot in [0.0_f32, 1.0] {
                let s = fit_scale(pts, c, rot, VIEW);
                assert!(s.is_finite() && s > 0.0, "{pts:?} rot {rot} -> {s}");
            }
        }
    }

    #[test]
    fn single_node_sits_at_viewport_center() {
        let pts = [(5.0, 5.0)];
        let base = fit_scale(&pts, (5.0, 5.0), 0.4, VIEW);
        let cs = Pos2::new(400.0, 300.0);
        let s = to_screen((5.0, 5.0), (5.0, 5.0), base, 1.0, 0.4, Vec2::ZERO, cs);
        assert!(close(s, cs));
    }

    #[test]
    fn rotation_steps_wrap_and_reverse() {
        let r = step_rotation(0.0, true);
        assert!((r - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        let back = step_rotation(r, false);
        assert!(back.abs() < 1e-6);
        let wrapped = step_rotation(0.0, false);
        assert!((wrapped - (std::f32::consts::TAU - std::f32::consts::FRAC_PI_2)).abs() < 1e-5);
        assert!(wrapped >= 0.0 && wrapped < std::f32::consts::TAU);
    }
}
