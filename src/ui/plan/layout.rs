//! Viewport geometry for the town plan.

use crate::graph::Town;

/// Cells and rows between the town and its wall.
const WALL: (i32, i32) = (3, 1);
/// When the town is drawn smaller to fit the screen, the cells kept beside
/// a building, and the rows above and below it: room for its miniature and
/// its name.
pub(super) const MARGIN: (i32, i32, i32) = (6, 3, 2);
/// The smallest the town is drawn, as a share of its full size. A town too
/// large for the screen even then is followed by the camera instead.
const FLOOR: f64 = 0.2;

/// How the town lies on the screen: where each building and figure stands,
/// the corners of the wall, and the share of its full size it is drawn at.
pub(super) struct Laid {
    pub at: Vec<(i32, i32)>,
    pub first: (i32, i32),
    pub last: (i32, i32),
    pub scale: f64,
}

/// Lays the town out at full size if it fits in `view`, or else drawn
/// closer together, each way by as little as lets it fit.
pub(super) fn lay(town: &Town, view: (i32, i32)) -> Laid {
    let ((left, top), (right, bottom)) = town.bounds;
    let full = (right - left + 1 + 2 * WALL.0, bottom - top + 1 + 2 * WALL.1);
    if full.0 <= view.0 && full.1 <= view.1 {
        return Laid {
            at: town.buildings.iter().map(|b| b.at).collect(),
            first: (left - WALL.0, top - WALL.1),
            last: (right + WALL.0, bottom + WALL.1),
            scale: 1.0,
        };
    }
    let origin = town
        .buildings
        .iter()
        .fold((i32::MAX, i32::MAX), |(x, y), b| {
            (x.min(b.at.0), y.min(b.at.1))
        });
    // Rounding is monotone for positive scales. Each class therefore needs
    // only its coordinate extremes when checking whether the plan fits.
    // The previous fit check walked every building forty times per frame.
    let mut extremes = [[(i32::MAX, i32::MIN); 2]; 2];
    for building in &town.buildings {
        let kind = usize::from(building.style.is_none());
        for (axis, coordinate) in [building.at.0, building.at.1].into_iter().enumerate() {
            let (low, high) = &mut extremes[axis][kind];
            *low = (*low).min(coordinate);
            *high = (*high).max(coordinate);
        }
    }
    let squeeze = |from: i32, by: f64| (f64::from(from) * by).round() as i32;
    // The first and last cell the town covers one way when drawn at `by`
    // of its size: buildings with room for their names, figures for
    // themselves.
    let reach = |by: f64, across: bool| {
        let axis = usize::from(!across);
        let origin = if across { origin.0 } else { origin.1 };
        let mut span = (i32::MAX, i32::MIN);
        for (kind, (before, after)) in [
            if across {
                (MARGIN.0, MARGIN.0)
            } else {
                (MARGIN.1, MARGIN.2)
            },
            if across { (1, 1) } else { (1, 0) },
        ]
        .into_iter()
        .enumerate()
        {
            let (low, high) = extremes[axis][kind];
            if low <= high {
                span.0 = span.0.min(squeeze(low - origin, by) - before);
                span.1 = span.1.max(squeeze(high - origin, by) + after);
            }
        }
        span
    };
    let fit = |across: bool, room: i32| {
        let fits = |by: f64| {
            let (low, high) = reach(by, across);
            high - low < room
        };
        let (mut low, mut high) = (FLOOR, 1.0);
        if fits(high) {
            return high;
        }
        for _ in 0..20 {
            let mid = (low + high) / 2.0;
            if fits(mid) {
                low = mid;
            } else {
                high = mid;
            }
        }
        low
    };
    let across = fit(true, view.0 - 2 * WALL.0);
    let down = fit(false, view.1 - 2 * WALL.1);
    let (x, y) = (reach(across, true), reach(down, false));
    Laid {
        at: town
            .buildings
            .iter()
            .map(|b| {
                (
                    origin.0 + squeeze(b.at.0 - origin.0, across),
                    origin.1 + squeeze(b.at.1 - origin.1, down),
                )
            })
            .collect(),
        first: (origin.0 + x.0 - WALL.0, origin.1 + y.0 - WALL.1),
        last: (origin.0 + x.1 + WALL.0, origin.1 + y.1 + WALL.1),
        scale: across.min(down),
    }
}
