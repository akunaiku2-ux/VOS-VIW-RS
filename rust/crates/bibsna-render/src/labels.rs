//! Greedy label placement in pixel coordinates (y-axis pointing down).
//! See `docs/algorithms.md` §17.
//!
//! Requests are processed by descending priority (ties: label, then id).
//! Each label tries anchors Above, Right, Below, Left and takes the
//! first whose estimated rectangle overlaps no already-placed label.
//! If every anchor collides the label is still placed Above — labels
//! are never silently dropped.

use serde::{Deserialize, Serialize};

/// A label placement request in pixel coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LabelRequest {
    pub id: String,
    pub label: String,
    /// Anchor point (typically the node center), pixels, y down.
    pub x: f64,
    pub y: f64,
    /// Higher wins earlier placement.
    pub priority: f64,
    pub font_size: f64,
}

/// Which side of the anchor point the label sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LabelAnchor {
    Above,
    Below,
    Left,
    Right,
}

/// Placed label with its rectangle (center + size, pixels, y down).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedLabel {
    pub id: String,
    pub label: String,
    pub anchor: LabelAnchor,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn label_size(label: &str, font_size: f64) -> (f64, f64) {
    // Average glyph advance estimate for proportional fonts.
    let width = label.chars().count() as f64 * font_size * 0.58;
    let height = font_size * 1.25;
    (width.max(font_size), height)
}

fn candidate_rect(req: &LabelRequest, anchor: LabelAnchor, w: f64, h: f64) -> (f64, f64) {
    let gap = 3.0;
    match anchor {
        LabelAnchor::Above => (req.x, req.y - h / 2.0 - gap),
        LabelAnchor::Below => (req.x, req.y + h / 2.0 + gap),
        LabelAnchor::Right => (req.x + w / 2.0 + gap + 2.0, req.y),
        LabelAnchor::Left => (req.x - w / 2.0 - gap - 2.0, req.y),
    }
}

fn overlaps(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64), pad: f64) -> bool {
    // Rects stored as (center_x, center_y, w, h); AABB test with padding.
    let (ax, ay, aw, ah) = a;
    let (bx, by, bw, bh) = b;
    (ax - aw / 2.0 - pad) < (bx + bw / 2.0 + pad)
        && (bx - bw / 2.0 - pad) < (ax + aw / 2.0 + pad)
        && (ay - ah / 2.0 - pad) < (by + bh / 2.0 + pad)
        && (by - bh / 2.0 - pad) < (ay + ah / 2.0 + pad)
}

pub(crate) fn check_labels_cancellation(
    token: &bibsna_model::CancellationToken,
) -> crate::error::Result<()> {
    token.check().map_err(|error| match error {
        bibsna_model::ModelError::Cancelled => crate::error::RenderError::Cancelled,
        other => crate::error::RenderError::from(other),
    })
}

/// Place all labels greedily. Output preserves input order.
pub fn place_labels(requests: &[LabelRequest]) -> Vec<PlacedLabel> {
    place_labels_cancellable(requests, &bibsna_model::CancellationToken::new())
        .expect("fresh cancellation token cannot be cancelled")
}

/// Cancellable label placement: token checked per 256 placements.
pub(crate) fn place_labels_cancellable(
    requests: &[LabelRequest],
    token: &bibsna_model::CancellationToken,
) -> crate::error::Result<Vec<PlacedLabel>> {
    check_labels_cancellation(token)?;
    let mut order: Vec<usize> = (0..requests.len()).collect();
    order.sort_by(|&a, &b| {
        requests[b]
            .priority
            .total_cmp(&requests[a].priority)
            .then_with(|| requests[a].label.cmp(&requests[b].label))
            .then_with(|| requests[a].id.cmp(&requests[b].id))
    });
    let anchor_order = [
        LabelAnchor::Above,
        LabelAnchor::Right,
        LabelAnchor::Below,
        LabelAnchor::Left,
    ];
    let mut placed_rects: Vec<(f64, f64, f64, f64)> = Vec::new();
    let mut results: Vec<Option<PlacedLabel>> = (0..requests.len()).map(|_| None).collect();
    for (placement, &idx) in order.iter().enumerate() {
        if placement % 256 == 0 {
            check_labels_cancellation(token)?;
        }
        let req = &requests[idx];
        let (w, h) = label_size(&req.label, req.font_size.max(1.0));
        let mut chosen: Option<(LabelAnchor, f64, f64)> = None;
        for &anchor in &anchor_order {
            let (cx, cy) = candidate_rect(req, anchor, w, h);
            let rect = (cx, cy, w, h);
            if placed_rects.iter().all(|&r| !overlaps(rect, r, 2.0)) {
                chosen = Some((anchor, cx, cy));
                break;
            }
        }
        let (anchor, cx, cy) = chosen.unwrap_or_else(|| {
            let (cx, cy) = candidate_rect(req, LabelAnchor::Above, w, h);
            (LabelAnchor::Above, cx, cy)
        });
        placed_rects.push((cx, cy, w, h));
        results[idx] = Some(PlacedLabel {
            id: req.id.clone(),
            label: req.label.clone(),
            anchor,
            x: cx,
            y: cy,
            width: w,
            height: h,
        });
    }
    check_labels_cancellation(token)?;
    Ok(results.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(id: &str, x: f64, y: f64, priority: f64) -> LabelRequest {
        LabelRequest {
            id: id.to_string(),
            label: id.to_string(),
            x,
            y,
            priority,
            font_size: 12.0,
        }
    }

    #[test]
    fn separated_labels_both_above() {
        let placed = place_labels(&[req("a", 100.0, 100.0, 1.0), req("b", 300.0, 100.0, 0.5)]);
        assert_eq!(placed.len(), 2);
        assert!(placed.iter().all(|p| p.anchor == LabelAnchor::Above));
    }

    #[test]
    fn coincident_labels_take_different_anchors() {
        let placed = place_labels(&[req("a", 100.0, 100.0, 2.0), req("b", 100.0, 100.0, 1.0)]);
        assert_eq!(placed[0].anchor, LabelAnchor::Above);
        assert_ne!(placed[1].anchor, LabelAnchor::Above, "{placed:?}");
    }

    #[test]
    fn empty_input() {
        assert!(place_labels(&[]).is_empty());
    }

    #[test]
    fn deterministic_output() {
        let input = vec![req("b", 50.0, 50.0, 1.0), req("a", 55.0, 52.0, 1.0)];
        let first = place_labels(&input);
        let second = place_labels(&input);
        assert_eq!(first, second);
    }
}
