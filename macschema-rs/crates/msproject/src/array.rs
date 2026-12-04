//! "Reihe": the selection repeated in equal steps (copies in a row or column).
//!
//! Plan only: step vector and number of copies from the selection frame and
//! the cursor. The editor pastes the copies (new tags, terminal numbers).

use crate::geom::P;

/// Upper limit of copies in one go.
pub const MAX_COPIES: usize = 99;

/// Step and number of copies for a row.
///
/// * `bbox` frame of the selection `[x0, y0, x1, y1]` (page points),
/// * `d` cursor offset from the centre of the frame (already snapped),
/// * `grid` raster; the automatic step is the frame size plus one raster
///   step, rounded up to the raster,
/// * `count` typed number of copies (`None`: from the distance),
/// * `free`: the cursor offset itself is the step (any direction).
pub fn array_plan(bbox: [f64; 4], d: P, grid: f64, count: Option<usize>, free: bool) -> (P, usize) {
    let g = grid.max(1.0);
    if free {
        let n = count.unwrap_or(1).clamp(1, MAX_COPIES);
        if d[0].abs() < 1e-9 && d[1].abs() < 1e-9 {
            return ([0.0, 0.0], 0);
        }
        return (d, n);
    }
    let horizontal = d[0].abs() >= d[1].abs();
    let extent = if horizontal { bbox[2] - bbox[0] } else { bbox[3] - bbox[1] };
    let step = ((extent.max(0.0) + g) / g).ceil() * g;
    let along = if horizontal { d[0] } else { d[1] };
    let n = match count {
        Some(n) => n.clamp(1, MAX_COPIES),
        None => ((along.abs() / step).round() as usize).clamp(1, MAX_COPIES),
    };
    let s = if along < 0.0 { -step } else { step };
    (if horizontal { [s, 0.0] } else { [0.0, s] }, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_is_frame_plus_one_raster() {
        // 45 wide: 45 + 10 = 55 -> 60
        let (s, n) = array_plan([0.0, 0.0, 45.0, 100.0], [130.0, 10.0], 10.0, None, false);
        assert_eq!(s, [60.0, 0.0]);
        assert_eq!(n, 2);
    }

    #[test]
    fn direction_follows_the_cursor() {
        let (s, n) = array_plan([0.0, 0.0, 40.0, 40.0], [5.0, -160.0], 10.0, None, false);
        assert_eq!(s, [0.0, -50.0]);
        assert_eq!(n, 3);
        let (s, _) = array_plan([0.0, 0.0, 40.0, 40.0], [-60.0, 0.0], 10.0, None, false);
        assert_eq!(s, [-50.0, 0.0]);
    }

    #[test]
    fn typed_count_wins_and_is_limited() {
        let (_, n) = array_plan([0.0, 0.0, 40.0, 40.0], [500.0, 0.0], 10.0, Some(4), false);
        assert_eq!(n, 4);
        let (_, n) = array_plan([0.0, 0.0, 40.0, 40.0], [1.0, 0.0], 10.0, Some(500), false);
        assert_eq!(n, MAX_COPIES);
        // at least one copy near the selection
        let (_, n) = array_plan([0.0, 0.0, 40.0, 40.0], [0.0, 0.0], 10.0, None, false);
        assert_eq!(n, 1);
    }

    #[test]
    fn free_step_is_the_cursor_offset() {
        assert_eq!(array_plan([0.0, 0.0, 40.0, 40.0], [30.0, -20.0], 10.0, Some(3), true), ([30.0, -20.0], 3));
        assert_eq!(array_plan([0.0, 0.0, 40.0, 40.0], [0.0, 0.0], 10.0, None, true).1, 0);
    }
}
