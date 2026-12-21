//! The town's pieces in Japanese style architecture, for the themes that
//! choose it. The frame of bays and storeys is the same as the European,
//! and every note stands in the same place in it; only the drawing
//! differs. Chains of links raise a castle: storeys stepping up in tiers,
//! each under eaves that turn up at the ends, the walls leaning out at the
//! foot onto their stone base, and the keep in the middle under a roof
//! with an ornament at either end of its ridge. Links gathered round a hub
//! raise a hall of posts and beams under a long roof, its middle under a
//! great roof with a curved gable. Anything between raises a house under
//! one long, low roof. In each bay stands a gate, a lattice window, a
//! window or a hanging lantern, or where no note stands a blank in the
//! wall; a note with no links is a pillar on its foundation stone.

use ratatui::style::Color;

use super::{Ink, Pen, Piece, Point, SHAFT, SPAN, curve, ellipse};
use crate::graph::{Ornament, Style};

/// The frame of a building: its walls, the eaves and roofs over its
/// storeys, and its posts and beams.
pub(super) fn frame(pen: &mut Pen, style: Style, heights: &[usize], ink: &Ink) {
    let bays = heights.len();
    let span = f64::from(SPAN);
    let width = bays as f64 * span;
    let top = |bay: usize| heights[bay] as f64 * span;
    let middle = bays / 2;

    // The outer walls, and the steps between bays of different heights.
    pen.line((0.0, 0.0), (0.0, top(0)), ink.frame);
    pen.line((width, 0.0), (width, top(bays - 1)), ink.frame);
    for bay in 1..bays {
        let x = bay as f64 * span;
        if heights[bay] != heights[bay - 1] {
            pen.line((x, top(bay - 1)), (x, top(bay)), ink.frame);
        }
    }
    // How high the bays beside a bay stand, nothing beyond the ends.
    let beside = |bay: usize| {
        (
            bay.checked_sub(1).map_or(0.0, top),
            if bay + 1 < bays { top(bay + 1) } else { 0.0 },
        )
    };

    match style {
        Style::Gothic => {
            // The stone base: the foot of each outer wall leans out.
            for (x, out) in [(0.0, -1.0), (width, 1.0)] {
                pen.path(&curve((x, 7.0), (x, 2.0), (x + 3.0 * out, 0.0)), ink.frame);
            }
            for (bay, &height) in heights.iter().enumerate() {
                let x = bay as f64 * span;
                let (left, right) = beside(bay);
                // Eaves over each storey but the top, turned up where the
                // bay stands clear of the next.
                for storey in 1..height {
                    let y = storey as f64 * span;
                    roof(
                        pen,
                        (x, x + span),
                        y - 2.0,
                        None,
                        (left < y, right < y),
                        ink.frame,
                    );
                    pen.line((x, y), (x + span, y), ink.faint);
                }
                let y = top(bay);
                if bay == middle {
                    // The keep: a roof with an ornament at either end of
                    // its ridge and a small gable on its face.
                    roof(
                        pen,
                        (x - 1.0, x + span + 1.0),
                        y - 2.0,
                        Some((7.0, 4.0)),
                        (true, true),
                        ink.frame,
                    );
                    let (ridge, low, high) = (y + 5.0, x + 3.0, x + span - 3.0);
                    pen.path(
                        &[
                            (low, ridge),
                            (low - 0.5, ridge + 2.0),
                            (low + 1.0, ridge + 3.0),
                        ],
                        ink.frame,
                    );
                    pen.path(
                        &[
                            (high, ridge),
                            (high + 0.5, ridge + 2.0),
                            (high - 1.0, ridge + 3.0),
                        ],
                        ink.frame,
                    );
                    pen.path(
                        &[(x + 5.0, y), (x + 8.0, y + 3.0), (x + 11.0, y)],
                        ink.faint,
                    );
                } else {
                    roof(
                        pen,
                        (x, x + span),
                        y - 2.0,
                        Some((5.0, 4.0)),
                        (left < y, right < y),
                        ink.frame,
                    );
                }
            }
        }
        Style::Baroque => {
            posts(pen, heights, 0..=bays, ink);
            // A long roof over the wings, and over the middle a great roof
            // with a curved gable rising from its eave.
            let x = middle as f64 * span;
            let wing = top(0);
            if bays > 1 {
                roof(
                    pen,
                    (0.0, x),
                    wing - 1.0,
                    Some((7.0, 5.0)),
                    (true, false),
                    ink.frame,
                );
                roof(
                    pen,
                    (x + span, width),
                    wing - 1.0,
                    Some((7.0, 5.0)),
                    (false, true),
                    ink.frame,
                );
            }
            let y = top(middle) - 1.0;
            let (left, right) = (x - 6.0, x + span + 6.0);
            pen.line((left, y), (x + 1.0, y), ink.frame);
            pen.line((x + span - 1.0, y), (right, y), ink.frame);
            pen.path(
                &curve((left, y), (left - 1.5, y), (left - 2.5, y + 1.5)),
                ink.frame,
            );
            pen.path(
                &curve((right, y), (right + 1.5, y), (right + 2.5, y + 1.5)),
                ink.frame,
            );
            pen.path(&gable(x + 1.0, x + span - 1.0, y, 5.0), ink.frame);
            let ridge = y + 10.0;
            let (low, high) = (x, x + span);
            pen.line((left - 2.5, y + 1.5), (low, ridge), ink.frame);
            pen.line((right + 2.5, y + 1.5), (high, ridge), ink.frame);
            pen.line((low, ridge), (high, ridge), ink.frame);
            pen.line((low, ridge), (low - 1.0, ridge + 2.0), ink.frame);
            pen.line((high, ridge), (high + 1.0, ridge + 2.0), ink.frame);
        }
        Style::Romanesque => {
            posts(pen, heights, 1..=bays.saturating_sub(1), ink);
            // One long, low roof over the whole front; a long one has a
            // small raised roof over the middle of its ridge.
            let y = top(middle) - 1.0;
            let rise = (width * 0.15).clamp(5.0, 9.0);
            roof(
                pen,
                (-1.0, width + 1.0),
                y,
                Some((rise, rise + 2.0)),
                (true, true),
                ink.frame,
            );
            if bays > 3 {
                let (centre, ridge) = (width / 2.0, y + rise);
                pen.line(
                    (centre - 4.0, ridge),
                    (centre - 4.0, ridge + 1.5),
                    ink.frame,
                );
                pen.line(
                    (centre + 4.0, ridge),
                    (centre + 4.0, ridge + 1.5),
                    ink.frame,
                );
                roof(
                    pen,
                    (centre - 5.0, centre + 5.0),
                    ridge + 1.5,
                    Some((3.0, 3.0)),
                    (true, true),
                    ink.frame,
                );
            }
        }
    }
}

/// Posts at the divisions `along`, as high as the bays beside them, and a
/// beam along each storey line.
fn posts(pen: &mut Pen, heights: &[usize], along: std::ops::RangeInclusive<usize>, ink: &Ink) {
    let span = f64::from(SPAN);
    let bays = heights.len();
    for division in along {
        let left = division.checked_sub(1).map_or(0, |bay| heights[bay]);
        let right = heights.get(division).copied().unwrap_or(0);
        let h = if division == 0 || division == bays {
            left.max(right)
        } else {
            left.min(right)
        };
        let x = division as f64 * span;
        pen.line((x, 0.0), (x, h as f64 * span), ink.frame);
    }
    for (bay, &height) in heights.iter().enumerate() {
        let x = bay as f64 * span;
        for storey in 1..height {
            let y = storey as f64 * span;
            pen.line((x, y), (x + span, y), ink.faint);
        }
    }
}

/// A roof over `left..right`: its eave along `y`, running on two dots and
/// turning up at each end that `open` leaves clear, and closed at an end
/// against the wall of a taller bay. With `top` (its rise and how far its
/// ridge stands in from each open end), the roof rises to a ridge;
/// without, it is but the eave.
fn roof(
    pen: &mut Pen,
    (left, right): (f64, f64),
    y: f64,
    top: Option<(f64, f64)>,
    open: (bool, bool),
    color: Color,
) {
    let left = if open.0 { left - 2.0 } else { left };
    let right = if open.1 { right + 2.0 } else { right };
    pen.line((left, y), (right, y), color);
    if open.0 {
        pen.path(
            &curve((left, y), (left - 1.5, y), (left - 2.5, y + 1.5)),
            color,
        );
    }
    if open.1 {
        pen.path(
            &curve((right, y), (right + 1.5, y), (right + 2.5, y + 1.5)),
            color,
        );
    }
    let Some((rise, inset)) = top else {
        return;
    };
    let ridge = y + rise;
    let low = if open.0 {
        pen.line((left - 2.5, y + 1.5), (left + inset, ridge), color);
        left + inset
    } else {
        left
    };
    let high = if open.1 {
        pen.line((right + 2.5, y + 1.5), (right - inset, ridge), color);
        right - inset
    } else {
        right
    };
    pen.line((low, ridge), (high, ridge), color);
}

/// A curved gable rising `rise` from an eave along `y`, over
/// `left..right`: hollow where it leaves the eave, rounded at the top.
fn gable(left: f64, right: f64, y: f64, rise: f64) -> Vec<Point> {
    let middle = (left + right) / 2.0;
    let quarter = (right - left) / 4.0;
    let mut points = curve(
        (left, y),
        (left + quarter, y),
        (left + quarter, y + rise / 2.0),
    );
    points.extend(curve(
        (left + quarter, y + rise / 2.0),
        (middle, y + rise * 1.5),
        (right - quarter, y + rise / 2.0),
    ));
    points.extend(curve(
        (right - quarter, y + rise / 2.0),
        (right - quarter, y),
        (right, y),
    ));
    points
}

/// One piece in the bay `bay`, storey `storey` of a building; `None` is a
/// blank in the wall where no note stands.
pub(super) fn piece(
    pen: &mut Pen,
    style: Style,
    (bay, storey): (usize, usize),
    piece: Option<&Piece>,
    faint: Color,
) {
    let (ox, oy) = (
        bay as f64 * f64::from(SPAN),
        storey as f64 * f64::from(SPAN),
    );
    let p = |x: f64, y: f64| (ox + x, oy + y);
    let rectangle = |pen: &mut Pen, (x0, y0): Point, (x1, y1): Point, color: Color| {
        pen.path(
            &[p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1), p(x0, y0)],
            color,
        );
    };
    let Some(piece) = piece else {
        match style {
            // A loophole in the castle wall.
            Style::Gothic => pen.path(&[p(6.5, 6.0), p(8.0, 8.5), p(9.5, 6.0), p(6.5, 6.0)], faint),
            Style::Baroque | Style::Romanesque => rectangle(pen, (6.0, 5.0), (10.0, 9.0), faint),
        }
        return;
    };
    let (color, depth) = (piece.color, piece.depth);
    match (style, piece.ornament) {
        (_, Ornament::Column) => {}
        (Style::Gothic, Ornament::Portal) => {
            // A gate of two leaves, studded, under a small roof.
            pen.shade(p(4.0, 0.0), p(12.0, 8.5), depth);
            pen.line(p(3.5, 0.0), p(3.5, 9.0), color);
            pen.line(p(12.5, 0.0), p(12.5, 9.0), color);
            pen.line(p(2.5, 9.0), p(13.5, 9.0), color);
            pen.line(p(8.0, 0.0), p(8.0, 9.0), color);
            for (x, y) in [(5.5, 3.0), (5.5, 6.0), (10.5, 3.0), (10.5, 6.0)] {
                pen.dot(p(x, y), color);
            }
            let (left, right) = (ox + 2.5, ox + 13.5);
            roof(
                pen,
                (left, right),
                oy + 11.0,
                Some((2.5, 3.0)),
                (true, true),
                color,
            );
        }
        (Style::Baroque, Ornament::Portal) => {
            // Doors of upright bars under a curved gable.
            pen.shade(p(4.5, 0.0), p(11.5, 8.0), depth);
            pen.line(p(4.0, 0.0), p(4.0, 9.0), color);
            pen.line(p(12.0, 0.0), p(12.0, 9.0), color);
            for x in [6.0, 8.0, 10.0] {
                pen.line(p(x, 0.0), p(x, 7.0), color);
            }
            pen.line(p(4.0, 7.5), p(12.0, 7.5), color);
            pen.path(&gable(ox + 2.0, ox + 14.0, oy + 9.0, 3.0), color);
        }
        (Style::Romanesque, Ornament::Portal) => {
            // A doorway with a split curtain hung across its top, under
            // a small eave.
            pen.shade(p(4.5, 0.0), p(11.5, 5.0), depth);
            pen.line(p(4.0, 0.0), p(4.0, 10.0), color);
            pen.line(p(12.0, 0.0), p(12.0, 10.0), color);
            pen.line(p(3.0, 10.0), p(13.0, 10.0), color);
            for (from, to) in [(4.0, 6.5), (7.0, 9.0), (9.5, 12.0)] {
                pen.line(p(from, 5.5), p(to, 5.5), color);
            }
            for x in [6.75, 9.25] {
                pen.line(p(x, 5.5), p(x, 8.5), color);
            }
            roof(
                pen,
                (ox + 3.0, ox + 13.0),
                oy + 12.0,
                None,
                (true, true),
                color,
            );
        }
        (_, Ornament::GreatWindow) => {
            // A wide window barred close with a lattice.
            pen.shade(p(3.5, 3.5), p(12.5, 9.5), depth);
            rectangle(pen, (3.0, 3.0), (13.0, 10.0), color);
            for x in [5.0, 7.0, 9.0, 11.0] {
                pen.line(p(x, 3.0), p(x, 10.0), color);
            }
            pen.line(p(2.0, 2.0), p(14.0, 2.0), color);
        }
        (_, Ornament::Window) => {
            pen.shade(p(5.5, 4.5), p(10.5, 9.5), depth);
            rectangle(pen, (5.0, 4.0), (11.0, 10.0), color);
            if style == Style::Baroque {
                // A paper screen in its frame.
                pen.line(p(8.0, 4.0), p(8.0, 10.0), color);
                pen.line(p(5.0, 7.0), p(11.0, 7.0), color);
            } else {
                pen.line(p(7.0, 4.0), p(7.0, 10.0), color);
                pen.line(p(9.0, 4.0), p(9.0, 10.0), color);
            }
        }
        (_, Ornament::Statue) => {
            // A paper lantern hung from the beam above.
            pen.shade(p(5.5, 4.5), p(10.5, 10.5), depth);
            pen.line(p(8.0, 13.5), p(8.0, 11.5), color);
            pen.line(p(6.5, 11.0), p(9.5, 11.0), color);
            pen.path(&ellipse(p(8.0, 7.5), 3.0, 3.5), color);
            pen.line(p(5.5, 6.0), p(10.5, 6.0), color);
            pen.line(p(5.5, 9.0), p(10.5, 9.0), color);
            pen.line(p(6.5, 4.0), p(9.5, 4.0), color);
        }
    }
}

/// A lone pillar at `index` along the row of pillars, on its foundation
/// stone: whole under a bracket, or cut off at a height of its own.
pub(super) fn pillar(pen: &mut Pen, index: usize, note: usize, color: Color) {
    let x = index as f64 * f64::from(SHAFT);
    let p = |dx: f64, y: f64| (x + dx, y);
    let grain = note.wrapping_mul(2_654_435_761) % 4;
    let height = 10.0 + 2.0 * grain as f64;
    pen.path(&[p(1.0, 0.0), p(2.0, 1.5), p(8.0, 1.5), p(9.0, 0.0)], color);
    pen.line(p(3.5, 1.5), p(3.5, height), color);
    if grain == 3 {
        pen.line(p(6.5, 1.5), p(6.5, height), color);
        pen.line(p(2.5, height + 1.0), p(7.5, height + 1.0), color);
        pen.line(p(1.0, height + 2.0), p(9.0, height + 2.0), color);
    } else {
        pen.line(p(6.5, 1.5), p(6.5, height - 2.5), color);
        pen.line(p(3.5, height), p(6.5, height - 2.5), color);
    }
}
