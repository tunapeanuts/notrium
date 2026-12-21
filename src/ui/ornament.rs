//! The pieces of the Graph screen's town, in fine lines of Braille.
//!
//! A building is a frame of walls, cornices and storeys with a crown on top,
//! and in each bay of each storey one piece: a portal, a window, a statue in
//! its niche, or, where no note stands, a blind arch. Each style draws its
//! own: Gothic in pointed arches under gables and a spire, Baroque in round
//! arches and pediments under a dome, Romanesque in plain round arches under
//! a low gable. A note with no links stands apart as a column. The themes
//! that build in Japanese style architecture draw the same frame and pieces
//! their own way, in `japanese`.
//!
//! Everything is drawn in dots, `x` across from a building's left edge and
//! `y` up from the ground; a bay is sixteen dots square.

use std::f64::consts::PI;

use ratatui::style::Color;

use super::braille::Braille;
use crate::graph::{Architecture, BAY, COLUMN, Ornament, Style};

mod japanese;

/// Dots across a bay and up a storey.
pub const SPAN: i32 = 2 * BAY;
/// Dots across a lone column.
pub const SHAFT: i32 = 2 * COLUMN;
/// Rows above the top storey for gables, spires and domes.
pub const CROWN_ROWS: i32 = 4;

type Point = (f64, f64);

/// Draws on a canvas with `y` upward from the ground, from an origin set at
/// a building's left edge.
pub struct Pen<'a> {
    canvas: &'a mut Braille,
    x: i32,
    ground: i32,
}

impl<'a> Pen<'a> {
    /// `x` is the canvas dot of the building's left edge; `ground` the
    /// canvas dot row the building stands on.
    pub fn new(canvas: &'a mut Braille, x: i32, ground: i32) -> Self {
        Self { canvas, x, ground }
    }

    fn at(&self, (x, y): Point) -> (i32, i32) {
        (self.x + x.round() as i32, self.ground - y.round() as i32)
    }

    fn dot(&mut self, point: Point, color: Color) {
        let (x, y) = self.at(point);
        self.canvas.dot(x, y, color);
    }

    fn line(&mut self, a: Point, b: Point, color: Color) {
        let (a, b) = (self.at(a), self.at(b));
        self.canvas.line(a, b, color);
    }

    fn path(&mut self, points: &[Point], color: Color) {
        for pair in points.windows(2) {
            self.line(pair[0], pair[1], color);
        }
    }

    /// Darkens the ground of every cell holding a dot of the rectangle.
    fn shade(&mut self, (x0, y0): Point, (x1, y1): Point, color: Color) {
        let (left, bottom) = self.at((x0, y0));
        let (right, top) = self.at((x1, y1));
        for y in top.min(bottom)..=top.max(bottom) {
            for x in left.min(right)..=left.max(right) {
                self.canvas.shade(x.div_euclid(2), y.div_euclid(4), color);
            }
        }
    }
}

/// A pointed arch over `left..right` springing at `spring`, `rise` high:
/// two arcs, each struck from a centre on the springing line.
fn pointed(left: f64, right: f64, spring: f64, rise: f64) -> Vec<Point> {
    let span = right - left;
    let radius = (span * span / 4.0 + rise * rise) / span;
    let steps = 12;
    let half: Vec<Point> = (0..=steps)
        .map(|i| {
            let y = rise * f64::from(i) / f64::from(steps);
            (
                left + radius - (radius * radius - y * y).max(0.0).sqrt(),
                spring + y,
            )
        })
        .collect();
    let mut points = half.clone();
    points.extend(half.iter().rev().map(|&(x, y)| (left + right - x, y)));
    points
}

/// A round arch over `left..right` springing at `spring`.
fn round(left: f64, right: f64, spring: f64) -> Vec<Point> {
    let (middle, radius) = ((left + right) / 2.0, (right - left) / 2.0);
    (0..=16)
        .map(|i| {
            let angle = PI - PI * f64::from(i) / 16.0;
            (middle + radius * angle.cos(), spring + radius * angle.sin())
        })
        .collect()
}

/// A curve from `a` to `c`, drawn toward `b`.
fn curve(a: Point, b: Point, c: Point) -> Vec<Point> {
    (0..=12)
        .map(|i| {
            let t = f64::from(i) / 12.0;
            let u = 1.0 - t;
            (
                u * u * a.0 + 2.0 * u * t * b.0 + t * t * c.0,
                u * u * a.1 + 2.0 * u * t * b.1 + t * t * c.1,
            )
        })
        .collect()
}

fn ellipse(centre: Point, rx: f64, ry: f64) -> Vec<Point> {
    (0..=24)
        .map(|i| {
            let angle = 2.0 * PI * f64::from(i) / 24.0;
            (centre.0 + rx * angle.cos(), centre.1 + ry * angle.sin())
        })
        .collect()
}

/// The colours of one building.
pub struct Ink {
    /// Walls, cornices, buttresses and the crown.
    pub frame: Color,
    /// Storey lines and blind arches.
    pub faint: Color,
}

/// One piece of a building, in its colour, with the colour of the shadow
/// within its openings.
pub struct Piece {
    pub ornament: Ornament,
    pub color: Color,
    pub depth: Color,
}

/// The frame of a building: walls, storeys, its buttresses or pilasters,
/// and its crown.
pub fn frame(
    pen: &mut Pen,
    architecture: Architecture,
    style: Style,
    heights: &[usize],
    ink: &Ink,
) {
    if architecture == Architecture::Japanese {
        return japanese::frame(pen, style, heights, ink);
    }
    let bays = heights.len();
    let span = f64::from(SPAN);
    let width = bays as f64 * span;
    let top = |bay: usize| heights[bay] as f64 * span;
    let middle = bays / 2;

    // Silhouette: the outer walls, the top of each bay, and the steps
    // between bays of different heights.
    pen.line((0.0, 0.0), (0.0, top(0)), ink.frame);
    pen.line((width, 0.0), (width, top(bays - 1)), ink.frame);
    for bay in 0..bays {
        let x = bay as f64 * span;
        pen.line((x, top(bay)), (x + span, top(bay)), ink.frame);
        if bay > 0 && heights[bay] != heights[bay - 1] {
            pen.line((x, top(bay - 1)), (x, top(bay)), ink.frame);
        }
        for storey in 1..heights[bay] {
            let y = storey as f64 * span;
            pen.line((x, y), (x + span, y), ink.faint);
        }
    }
    // The height up to which the bays either side of a division stand.
    let shared = |division: usize| {
        let left = division.checked_sub(1).map_or(0.0, top);
        let right = if division < bays { top(division) } else { 0.0 };
        if division == 0 || division == bays {
            left.max(right)
        } else {
            left.min(right)
        }
    };

    match style {
        Style::Gothic => {
            // Buttresses between the bays, each carrying a pinnacle.
            for division in 0..=bays {
                let (x, h) = (division as f64 * span, shared(division));
                pen.line((x, 0.0), (x, h), ink.frame);
                pen.path(&[(x - 1.5, h), (x, h + 6.0), (x + 1.5, h)], ink.frame);
            }
            for bay in 0..bays {
                let (x, y) = (bay as f64 * span, top(bay));
                if bay == middle {
                    // The spire, with crockets up its edges and a cross.
                    let peak = y + 13.0;
                    pen.path(&[(x + 2.0, y), (x + 8.0, peak), (x + 14.0, y)], ink.frame);
                    pen.line((x + 8.0, y), (x + 8.0, peak), ink.faint);
                    for step in [3.0, 6.0, 9.0] {
                        let reach = 6.0 * (1.0 - step / 13.0) + 1.0;
                        pen.dot((x + 8.0 - reach - 0.5, y + step), ink.frame);
                        pen.dot((x + 8.0 + reach + 0.5, y + step), ink.frame);
                    }
                    pen.line((x + 8.0, peak), (x + 8.0, peak + 3.0), ink.frame);
                    pen.line((x + 7.0, peak + 2.0), (x + 9.0, peak + 2.0), ink.frame);
                } else {
                    pen.path(
                        &[(x + 1.5, y), (x + 8.0, y + 7.0), (x + 14.5, y)],
                        ink.frame,
                    );
                    pen.dot((x + 8.0, y + 9.0), ink.frame);
                }
            }
        }
        Style::Baroque => {
            // Paired pilasters at every division, with a capital under each
            // storey's cornice.
            for division in 0..=bays {
                let (x, h) = (division as f64 * span, shared(division));
                pen.line((x - 1.0, 0.0), (x - 1.0, h - 1.0), ink.frame);
                pen.line((x + 1.0, 0.0), (x + 1.0, h - 1.0), ink.frame);
                for storey in 1..=(h / span).round() as usize {
                    let y = storey as f64 * span - 1.0;
                    pen.line((x - 2.0, y), (x + 2.0, y), ink.frame);
                }
            }
            for bay in 0..bays {
                let (x, y) = (bay as f64 * span, top(bay));
                pen.line((x - 1.0, y + 1.0), (x + span + 1.0, y + 1.0), ink.frame);
                if bay == middle {
                    // The dome, its lantern and finial; scrolls ease the
                    // raised middle down to the wings.
                    let dome: Vec<Point> = (0..=16)
                        .map(|i| {
                            let angle = PI - PI * f64::from(i) / 16.0;
                            (x + 8.0 + 7.0 * angle.cos(), y + 1.0 + 8.0 * angle.sin())
                        })
                        .collect();
                    pen.path(&dome, ink.frame);
                    pen.line((x + 8.0, y + 2.0), (x + 8.0, y + 8.0), ink.faint);
                    pen.line((x + 7.0, y + 9.0), (x + 7.0, y + 11.0), ink.frame);
                    pen.line((x + 9.0, y + 9.0), (x + 9.0, y + 11.0), ink.frame);
                    pen.line((x + 6.0, y + 12.0), (x + 10.0, y + 12.0), ink.frame);
                    pen.line((x + 8.0, y + 12.0), (x + 8.0, y + 15.0), ink.frame);
                    for (side, edge) in [(-1.0, x), (1.0, x + span)] {
                        let wing = if side < 0.0 {
                            bay.checked_sub(1).map(top)
                        } else {
                            (bay + 1 < bays).then(|| top(bay + 1))
                        };
                        if let Some(wing) = wing.filter(|&wing| wing < y) {
                            pen.path(
                                &curve(
                                    (edge + side * 6.0, wing + 2.0),
                                    (edge + side * 0.5, wing + 2.0),
                                    (edge, wing + 9.0),
                                ),
                                ink.frame,
                            );
                            pen.dot((edge + side * 6.0, wing + 3.5), ink.frame);
                        }
                    }
                } else {
                    // A balustrade along the roof, an urn over each pilaster.
                    pen.line((x, y + 4.0), (x + span, y + 4.0), ink.frame);
                    for post in (1..16).step_by(2) {
                        let px = x + f64::from(post);
                        pen.line((px, y + 2.0), (px, y + 3.0), ink.faint);
                    }
                    for urn in [x, x + span] {
                        pen.line((urn, y + 5.0), (urn, y + 7.0), ink.frame);
                        pen.dot((urn - 1.0, y + 6.0), ink.frame);
                        pen.dot((urn + 1.0, y + 6.0), ink.frame);
                    }
                }
            }
        }
        Style::Romanesque => {
            // Flat pilaster strips between the bays and a frieze of small
            // arches under the eaves.
            for division in 1..bays {
                let x = division as f64 * span;
                pen.line((x, 0.0), (x, shared(division)), ink.frame);
            }
            for bay in 0..bays {
                let (x, y) = (bay as f64 * span, top(bay));
                for k in 0..4 {
                    let left = x + f64::from(k) * 4.0;
                    pen.path(&round(left, left + 4.0, y - 3.0), ink.faint);
                }
            }
            // A low gable over the whole front, or over its middle when it
            // is long; a cross at the apex.
            let (from, to, y) = if bays <= 3 {
                (0.0, width, top(middle))
            } else {
                let x = middle as f64 * span;
                (x - 2.0, x + span + 2.0, top(middle))
            };
            let apex = ((to - from) * 0.25).min(12.0);
            let centre = (from + to) / 2.0;
            pen.path(&[(from, y), (centre, y + apex), (to, y)], ink.frame);
            pen.line((centre, y + apex), (centre, y + apex + 3.0), ink.frame);
            pen.line(
                (centre - 1.0, y + apex + 2.0),
                (centre + 1.0, y + apex + 2.0),
                ink.frame,
            );
        }
    }
}

/// One piece in the bay `bay`, storey `storey` of a building; `None` is a
/// blind arch where no note stands.
pub fn piece(
    pen: &mut Pen,
    architecture: Architecture,
    style: Style,
    (bay, storey): (usize, usize),
    piece: Option<&Piece>,
    faint: Color,
) {
    if architecture == Architecture::Japanese {
        return japanese::piece(pen, style, (bay, storey), piece, faint);
    }
    let (ox, oy) = (
        bay as f64 * f64::from(SPAN),
        storey as f64 * f64::from(SPAN),
    );
    let p = |x: f64, y: f64| (ox + x, oy + y);
    let Some(piece) = piece else {
        match style {
            Style::Gothic => {
                let mut arch = vec![p(6.0, 4.0)];
                arch.extend(pointed(ox + 6.0, ox + 10.0, oy + 9.0, 3.0));
                arch.push(p(10.0, 4.0));
                pen.path(&arch, faint);
            }
            Style::Baroque => pen.path(
                &[
                    p(6.0, 5.0),
                    p(10.0, 5.0),
                    p(10.0, 11.0),
                    p(6.0, 11.0),
                    p(6.0, 5.0),
                ],
                faint,
            ),
            Style::Romanesque => {
                let mut arch = vec![p(6.0, 5.0)];
                arch.extend(round(ox + 6.0, ox + 10.0, oy + 8.0));
                arch.push(p(10.0, 5.0));
                pen.path(&arch, faint);
            }
        }
        return;
    };
    let (color, depth) = (piece.color, piece.depth);
    // An opening: straight jambs up from `foot` to the ends of its arch.
    let opening = |pen: &mut Pen, left: f64, right: f64, foot: f64, arch: Vec<Point>| {
        let mut outline = vec![p(left, foot)];
        outline.extend(arch);
        outline.push(p(right, foot));
        pen.path(&outline, color);
    };
    // A figure standing on a pedestal.
    let figure = |pen: &mut Pen, foot: f64| {
        pen.line(p(6.5, foot - 1.0), p(9.5, foot - 1.0), color);
        pen.line(p(7.0, foot), p(9.0, foot), color);
        pen.line(p(8.0, foot), p(8.0, foot + 4.0), color);
        pen.line(p(7.0, foot + 4.0), p(9.0, foot + 4.0), color);
        pen.dot(p(8.0, foot + 5.5), color);
    };
    match (style, piece.ornament) {
        (_, Ornament::Column) => {}
        (Style::Gothic, Ornament::Portal) => {
            pen.shade(p(5.5, 0.0), p(10.5, 9.0), depth);
            opening(
                pen,
                5.0,
                11.0,
                0.0,
                pointed(ox + 5.0, ox + 11.0, oy + 7.0, 5.5),
            );
            opening(
                pen,
                3.0,
                13.0,
                0.0,
                pointed(ox + 3.0, ox + 13.0, oy + 7.0, 7.5),
            );
            pen.line(p(8.0, 0.0), p(8.0, 6.0), color);
        }
        (Style::Gothic, Ornament::GreatWindow) => {
            pen.shade(p(4.5, 2.0), p(11.5, 9.0), depth);
            opening(
                pen,
                4.0,
                12.0,
                2.0,
                pointed(ox + 4.0, ox + 12.0, oy + 8.0, 6.5),
            );
            pen.line(p(8.0, 2.0), p(8.0, 10.0), color);
            pen.path(&pointed(ox + 4.0, ox + 8.0, oy + 8.0, 3.0), color);
            pen.path(&pointed(ox + 8.0, ox + 12.0, oy + 8.0, 3.0), color);
            pen.line(p(3.0, 1.0), p(13.0, 1.0), color);
        }
        (Style::Gothic, Ornament::Window) => {
            pen.shade(p(6.5, 3.0), p(9.5, 10.0), depth);
            opening(
                pen,
                6.0,
                10.0,
                3.0,
                pointed(ox + 6.0, ox + 10.0, oy + 9.0, 3.5),
            );
            pen.path(&pointed(ox + 4.5, ox + 11.5, oy + 9.0, 5.5), color);
            pen.line(p(5.0, 2.0), p(11.0, 2.0), color);
        }
        (Style::Gothic, Ornament::Statue) => {
            pen.shade(p(5.5, 2.0), p(10.5, 9.0), depth);
            opening(
                pen,
                5.0,
                11.0,
                2.0,
                pointed(ox + 5.0, ox + 11.0, oy + 9.0, 3.0),
            );
            pen.path(&[p(4.0, 12.5), p(8.0, 15.5), p(12.0, 12.5)], color);
            figure(pen, 3.0);
        }
        (Style::Baroque, Ornament::Portal) => {
            pen.shade(p(5.5, 0.0), p(10.5, 8.0), depth);
            opening(pen, 5.0, 11.0, 0.0, round(ox + 5.0, ox + 11.0, oy + 7.5));
            for x in [3.0, 13.0] {
                pen.line(p(x, 0.0), p(x, 10.0), color);
                pen.line(p(x - 1.0, 10.0), p(x + 1.0, 10.0), color);
            }
            pen.line(p(2.0, 11.0), p(14.0, 11.0), color);
            // A broken pediment, its two halves curling back from the gap.
            pen.path(&curve(p(2.0, 12.0), p(3.0, 15.5), p(6.5, 14.5)), color);
            pen.path(&curve(p(14.0, 12.0), p(13.0, 15.5), p(9.5, 14.5)), color);
            pen.line(p(8.0, 12.0), p(8.0, 15.0), color);
        }
        (Style::Baroque, Ornament::GreatWindow) => {
            pen.shade(p(5.5, 2.0), p(10.5, 10.0), depth);
            opening(pen, 5.0, 11.0, 2.0, round(ox + 5.0, ox + 11.0, oy + 9.0));
            pen.path(
                &[p(3.5, 13.0), p(8.0, 15.5), p(12.5, 13.0), p(3.5, 13.0)],
                color,
            );
            pen.line(p(4.0, 1.0), p(12.0, 1.0), color);
        }
        (Style::Baroque, Ornament::Window) => {
            pen.shade(p(5.5, 3.5), p(10.5, 10.5), depth);
            pen.path(
                &[
                    p(5.0, 3.0),
                    p(11.0, 3.0),
                    p(11.0, 11.0),
                    p(5.0, 11.0),
                    p(5.0, 3.0),
                ],
                color,
            );
            pen.path(&curve(p(4.0, 12.0), p(8.0, 16.0), p(12.0, 12.0)), color);
            pen.line(p(4.0, 2.0), p(12.0, 2.0), color);
            for x in [5.0, 7.0, 9.0, 11.0] {
                pen.dot(p(x, 1.0), color);
            }
        }
        (Style::Baroque, Ornament::Statue) => {
            pen.shade(p(6.0, 4.0), p(10.0, 11.0), depth);
            pen.path(&ellipse(p(8.0, 8.0), 3.5, 5.5), color);
            pen.path(&curve(p(6.5, 11.0), p(8.0, 12.5), p(9.5, 11.0)), color);
            figure(pen, 4.0);
        }
        (Style::Romanesque, Ornament::Portal) => {
            pen.shade(p(5.5, 0.0), p(10.5, 6.5), depth);
            opening(pen, 5.0, 11.0, 0.0, round(ox + 5.0, ox + 11.0, oy + 7.0));
            pen.line(p(5.0, 7.0), p(11.0, 7.0), color);
            opening(pen, 3.0, 13.0, 0.0, round(ox + 3.0, ox + 13.0, oy + 7.0));
        }
        (Style::Romanesque, Ornament::GreatWindow) => {
            pen.shade(p(5.0, 4.0), p(11.0, 9.0), depth);
            opening(pen, 4.0, 12.0, 4.0, round(ox + 4.0, ox + 12.0, oy + 9.0));
            pen.line(p(8.0, 4.0), p(8.0, 9.0), color);
            pen.path(&round(ox + 5.0, ox + 8.0, oy + 8.0), color);
            pen.path(&round(ox + 8.0, ox + 11.0, oy + 8.0), color);
        }
        (Style::Romanesque, Ornament::Window) => {
            pen.shade(p(7.0, 5.0), p(9.0, 10.0), depth);
            opening(pen, 7.0, 9.0, 5.0, round(ox + 7.0, ox + 9.0, oy + 9.0));
            opening(pen, 5.0, 11.0, 4.0, round(ox + 5.0, ox + 11.0, oy + 9.0));
        }
        (Style::Romanesque, Ornament::Statue) => {
            pen.shade(p(5.5, 2.0), p(10.5, 8.0), depth);
            opening(pen, 5.0, 11.0, 2.0, round(ox + 5.0, ox + 11.0, oy + 8.0));
            figure(pen, 3.0);
        }
    }
}

/// A lone column at `index` along the row of columns: whole, or broken off
/// at a height of its own.
pub fn column(pen: &mut Pen, architecture: Architecture, index: usize, note: usize, color: Color) {
    if architecture == Architecture::Japanese {
        return japanese::pillar(pen, index, note, color);
    }
    let x = index as f64 * f64::from(SHAFT);
    let p = |dx: f64, y: f64| (x + dx, y);
    let grain = note.wrapping_mul(2_654_435_761) % 4;
    let height = 10.0 + 2.0 * grain as f64;
    pen.line(p(1.0, 0.0), p(9.0, 0.0), color);
    pen.line(p(2.0, 1.0), p(8.0, 1.0), color);
    if grain == 3 {
        pen.line(p(3.0, 2.0), p(3.0, height), color);
        pen.line(p(7.0, 2.0), p(7.0, height), color);
        pen.line(p(2.0, height + 1.0), p(8.0, height + 1.0), color);
        pen.line(p(1.0, height + 2.0), p(9.0, height + 2.0), color);
        pen.dot(p(1.0, height + 1.0), color);
        pen.dot(p(9.0, height + 1.0), color);
    } else {
        // Broken: one side standing taller, the break running across.
        pen.line(p(3.0, 2.0), p(3.0, height), color);
        pen.line(p(7.0, 2.0), p(7.0, height - 3.0), color);
        pen.path(
            &[p(3.0, height), p(5.0, height - 2.0), p(7.0, height - 3.0)],
            color,
        );
    }
}
