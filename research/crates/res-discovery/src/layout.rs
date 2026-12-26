//! T1-01 layout primitives: deterministic seed-centred force layout and the
//! Viridis colour ramp used for the year gradient.

use crate::{DiscoveryError, DiscoveryResult};
use res_model::SeededRng;

/// Viridis anchor colours (nine evenly spaced stops), linearly interpolated.
const VIRIDIS: [(u8, u8, u8); 9] = [
    (68, 1, 84),
    (72, 40, 120),
    (62, 74, 137),
    (49, 104, 142),
    (38, 130, 142),
    (31, 158, 137),
    (53, 183, 121),
    (109, 205, 89),
    (253, 231, 37),
];

/// Viridis colour for `t` in `0..=1` as `#rrggbb`. Non-finite input maps to `t = 0`.
pub fn viridis(t: f64) -> String {
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let scaled = t * (VIRIDIS.len() - 1) as f64;
    let i = (scaled.floor() as usize).min(VIRIDIS.len() - 2);
    let f = scaled - i as f64;
    let (a, b) = (VIRIDIS[i], VIRIDIS[i + 1]);
    let mix = |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * f).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        mix(a.0, b.0),
        mix(a.1, b.1),
        mix(a.2, b.2)
    )
}

/// Fruchterman–Reingold style layout in the unit square.
///
/// * `n` nodes; `edges` are `(a, b, weight)` with weight `>= 0` (stronger edges
///   pull harder); `pinned` nodes (the seeds) are attracted to the centre.
/// * Deterministic: the initial placement comes from `SeededRng::new(seed)` and
///   the iteration count and cooling schedule are fixed (RES-HC-08).
pub fn force_layout(
    n: usize,
    edges: &[(usize, usize, f64)],
    pinned: &[usize],
    seed: u64,
) -> DiscoveryResult<Vec<(f64, f64)>> {
    if n == 0 {
        return Ok(Vec::new());
    }
    for &(a, b, w) in edges {
        if a >= n || b >= n {
            return Err(DiscoveryError::InvalidInput(
                "edge index out of range".into(),
            ));
        }
        if !w.is_finite() || w < 0.0 {
            return Err(DiscoveryError::InvalidInput(
                "edge weight must be finite and >= 0".into(),
            ));
        }
    }
    if pinned.iter().any(|&p| p >= n) {
        return Err(DiscoveryError::InvalidInput(
            "pinned index out of range".into(),
        ));
    }

    let mut rng = SeededRng::new(seed);
    let mut pos: Vec<(f64, f64)> = (0..n)
        .map(|_| {
            (
                rng.next_unit_f64() * 2.0 - 1.0,
                rng.next_unit_f64() * 2.0 - 1.0,
            )
        })
        .collect();
    let k = (4.0 / n as f64).sqrt().max(0.05);
    let mut temperature = 0.1_f64;
    for _ in 0..200 {
        let mut disp = vec![(0.0_f64, 0.0_f64); n];
        for i in 0..n {
            for j in (i + 1)..n {
                let dx = pos[i].0 - pos[j].0;
                let dy = pos[i].1 - pos[j].1;
                let d = (dx * dx + dy * dy).sqrt().max(1e-6);
                let rep = k * k / d;
                let (fx, fy) = (dx / d * rep, dy / d * rep);
                disp[i].0 += fx;
                disp[i].1 += fy;
                disp[j].0 -= fx;
                disp[j].1 -= fy;
            }
        }
        for &(a, b, w) in edges {
            if a == b {
                continue;
            }
            let dx = pos[a].0 - pos[b].0;
            let dy = pos[a].1 - pos[b].1;
            let d = (dx * dx + dy * dy).sqrt().max(1e-6);
            let att = d * d / k * (1.0 + w);
            let (fx, fy) = (dx / d * att, dy / d * att);
            disp[a].0 -= fx;
            disp[a].1 -= fy;
            disp[b].0 += fx;
            disp[b].1 += fy;
        }
        for &p in pinned {
            disp[p].0 -= pos[p].0 * k;
            disp[p].1 -= pos[p].1 * k;
        }
        for (p, d) in pos.iter_mut().zip(disp.iter()) {
            let len = (d.0 * d.0 + d.1 * d.1).sqrt().max(1e-9);
            let step = len.min(temperature);
            p.0 = (p.0 + d.0 / len * step).clamp(-1.0, 1.0);
            p.1 = (p.1 + d.1 / len * step).clamp(-1.0, 1.0);
        }
        temperature *= 0.98;
    }
    Ok(pos
        .into_iter()
        .map(|(x, y)| ((x + 1.0) / 2.0, (y + 1.0) / 2.0))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viridis_hits_its_endpoints() {
        assert_eq!(viridis(0.0), "#440154");
        assert_eq!(viridis(1.0), "#fde725");
        assert_eq!(viridis(f64::NAN), "#440154");
        assert_eq!(viridis(7.0), "#fde725");
    }

    #[test]
    fn layout_is_deterministic_and_bounded() -> DiscoveryResult<()> {
        let edges = [(0, 1, 1.0), (1, 2, 0.5), (2, 3, 0.0)];
        let a = force_layout(4, &edges, &[0], 42)?;
        let b = force_layout(4, &edges, &[0], 42)?;
        assert_eq!(a, b);
        assert_eq!(a.len(), 4);
        assert!(
            a.iter()
                .all(|&(x, y)| (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y))
        );
        let c = force_layout(4, &edges, &[0], 43)?;
        assert_ne!(a, c);
        Ok(())
    }

    #[test]
    fn layout_rejects_bad_input() {
        assert!(force_layout(2, &[(0, 5, 1.0)], &[], 1).is_err());
        assert!(force_layout(2, &[(0, 1, -1.0)], &[], 1).is_err());
        assert!(force_layout(2, &[], &[9], 1).is_err());
        assert_eq!(force_layout(0, &[], &[], 1).map(|v| v.len()), Ok(0));
    }
}
