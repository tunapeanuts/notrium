//! The bay behind the page: Mont-Saint-Michel far off in the upper left, and
//! a rowing boat in the lower right stirring the water around it. The home
//! screen has the whole bay instead, seen from the causeway at dusk, its
//! still water holding the Mount's reflection in colour alone.
//! The bay is seen from a little above, so the sea runs all the way up behind
//! the Mount. Everything is faint: the text written over it is always the
//! brightest thing in view, and the scene shows only where the page is blank.
//!
//! Nothing here blinks. The Mount stands still; around the boat a few ripples
//! swell slowly out of the dark and sink back into it.

use std::{
    cell::RefCell,
    f64::consts::{PI, TAU},
    rc::Rc,
};

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::Color,
    symbols::Marker,
    widgets::{
        Widget,
        canvas::{Canvas, Context, Line as Stroke, Points},
    },
};

use crate::{
    graph::Architecture,
    theme::{GOLD, GRANITE, IVORY, NAVE, RUBRIC, SAND, SEA, SHADOW, SLATE, TAWNY, Theme, mix},
};

/// Everything this theme brings: its name, the mark beside it, the
/// colours the screens take on, the buildings the Graph raises, the
/// scene on the Home screen and the faint lines behind the page.
pub const THEME: Theme = Theme {
    name: "mont-saint-michel",
    mark: MARK,
    // The stone colours the screens are drawn in are its own.
    palette: &[],
    architecture: Architecture::European,
    panorama: &panorama,
    page: &draw,
};

/// The mark beside the name: Mont-Saint-Michel in Braille dots, one
/// character tall so it stands on the header's rule without crossing it:
/// the spire on the abbey church, the village climbing the gentle slope on
/// the left, the sheer walls of the Merveille on the right, and the shore
/// beneath.
const MARK: [&str; 4] = [
    "........#...",
    ".......###..",
    "....#######.",
    "############",
];

/// The Mount is this many times wider than it is tall, spire included. Its
/// shapes below are given in units of its height: across 0..=WIDE, up 0..=1.
const WIDE: f64 = 1.9;
/// Where the spire's tip stands across the Mount.
const SPIRE: f64 = 1.03;
/// The rock's outline from shore to shore, rising to its summit under the
/// abbey church.
const ROCK: [(f64, f64); 16] = [
    (0.00, 0.00),
    (0.10, 0.04),
    (0.24, 0.11),
    (0.40, 0.19),
    (0.56, 0.27),
    (0.70, 0.34),
    (0.82, 0.39),
    (0.94, 0.43),
    (1.08, 0.45),
    (1.22, 0.44),
    (1.36, 0.39),
    (1.48, 0.30),
    (1.60, 0.19),
    (1.72, 0.10),
    (1.82, 0.04),
    (1.90, 0.00),
];
/// Seconds for one stroke of the oars.
const STROKE: f64 = 3.6;
/// Seconds to row across the bay and back.
const CROSSING: f64 = 160.0;
/// Seconds a ring left by an oar takes to spread and fade.
const RING: f64 = 4.0;

/// Colours of the scene, all close to the page so they stay in the background.
struct Palette {
    shade: Color,
    scree: Color,
    rock: Color,
    mid: Color,
    lit: Color,
    rim: Color,
    edge: Color,
    reflection: Color,
    water: Color,
    hull: Color,
    rower: Color,
    head: Color,
    oar: Color,
}

impl Palette {
    fn new() -> Self {
        Self::lit_by(1.0, 0.0)
    }

    /// The colours `strength` times as far from the page as usual, and
    /// warmed by `sun` toward the evening light.
    fn lit_by(strength: f32, sun: f32) -> Self {
        let toward = |color, t: f32| {
            mix(
                NAVE,
                mix(color, mix(SAND, GOLD, 0.4), sun),
                (t * strength).min(1.0),
            )
        };
        let wood = mix(GRANITE, SAND, 0.5);
        Self {
            shade: toward(mix(GRANITE, SLATE, 0.4), 0.26),
            scree: toward(mix(GRANITE, SLATE, 0.3), 0.24),
            rock: toward(mix(GRANITE, SAND, 0.2), 0.3),
            mid: toward(GRANITE, 0.33),
            lit: toward(mix(GRANITE, SAND, 0.35), 0.46),
            rim: toward(GRANITE, 0.36),
            edge: toward(mix(IVORY, SAND, 0.3), 0.52),
            reflection: toward(GRANITE, 0.16),
            water: mix(SLATE, SEA, 0.5),
            hull: toward(wood, 0.44),
            rower: toward(mix(GRANITE, SLATE, 0.5), 0.46),
            head: toward(SAND, 0.46),
            oar: toward(wood, 0.4),
        }
    }

    fn of(&self, tone: Tone) -> Color {
        match tone {
            Tone::Hollow | Tone::Shade => self.shade,
            Tone::Scree => self.scree,
            Tone::Rock => self.rock,
            Tone::Mid => self.mid,
            Tone::Lit | Tone::Arcade => self.lit,
            Tone::Rim => self.rim,
            Tone::Edge => self.edge,
        }
    }
}

/// Paints the bay over `area`. `clock` is the ambient clock in seconds; with
/// motion off it stays at zero and the scene is still.
pub fn draw(frame: &mut Frame, area: Rect, clock: f64) {
    if area.width < 24 || area.height < 6 {
        return;
    }
    let dots = Dots::new(area);
    let mount = Mount::cached(dots, Place::page(dots));
    let palette = Palette::new();
    frame.render_widget(
        Canvas::default()
            .marker(Marker::Braille)
            .background_color(NAVE)
            .x_bounds([0.0, dots.w])
            .y_bounds([0.0, dots.h])
            .paint(|ctx| {
                mount.draw_reflection(ctx, clock, &palette);
                mount.draw_stone(ctx, &palette);
                ctx.layer();
                boat(ctx, dots, clock, &palette);
            }),
        area,
    );
}

/// The whole bay behind the home screen, as it looks from the causeway at
/// dusk: the Mount on the horizon a little left of the middle, a sandy road
/// running from the near left up to its foot through the meadow, and on the
/// right of the road still water that mirrors the sky, a few long clouds
/// and the Mount. `horizon` is the number of rows of sky.
///
/// Nothing in the water moves dot by dot. The sky and the water are laid in
/// colour half a cell at a time; the Mount's reflection is its own dots
/// turned over and dimmed, broken by still lines where the water is
/// ruffled; and only faint streaks of light drift across, so slowly that no
/// cell jumps from one colour to another.
pub fn panorama(frame: &mut Frame, area: Rect, horizon: u16, clock: f64) {
    if area.width < 24 || area.height < 6 {
        return;
    }
    let horizon = horizon.min(area.height - 1);
    let dots = Dots::new(area);
    // Lit by the low sun, so the Mount stands out from the bright sky.
    let palette = Palette::lit_by(1.9, 0.3);
    let width = f64::from(area.width);
    let sky_rows = f64::from(horizon);
    let land_rows = f64::from(area.height - horizon).max(1.0);
    // Where the spire stands across the screen.
    let spire = width * 0.4;
    let mount = (horizon >= 5).then(|| {
        let height = (sky_rows * 2.0 - 3.0).min(dots.w * 0.45 / WIDE);
        let place = Place {
            left: spire - height * SPIRE,
            base: dots.y(i32::from(horizon) * 4 - 1),
            height,
        };
        Mount::cached(dots, place)
    });

    // Bright enough to read as a sky and water on any screen, while the
    // panes over them stay dark for the text.
    let sea = mix(SLATE, SEA, 0.5);
    let zenith = mix(SHADOW, mix(SLATE, SEA, 0.3), 0.45);
    let glow = mix(SHADOW, mix(TAWNY, RUBRIC, 0.3), 0.72);
    let cloud = mix(SHADOW, mix(GRANITE, SLATE, 0.4), 0.62);
    let lit_cloud = mix(SHADOW, mix(TAWNY, RUBRIC, 0.2), 0.8);
    let meadow_far = mix(SHADOW, mix(SAND, SEA, 0.45), 0.42);
    let meadow_near = mix(SHADOW, mix(SAND, GOLD, 0.35), 0.55);
    let bank = mix(SHADOW, mix(SAND, SEA, 0.55), 0.42);
    let road = mix(SHADOW, SAND, 0.62);
    // The Mount itself, a blue-grey mass against the evening sky as it is
    // seen from the causeway, its lit walls picked out in dots on top.
    let mass = mix(SHADOW, mix(SLATE, GRANITE, 0.35), 0.4);

    // The sky at `x` cells across and `y` rows down: darkest overhead and
    // warming toward the horizon, a whole row at a time so the Mount's dots
    // sit on it without a seam, with long low clouds drifting very slowly
    // east, lit from below near the horizon.
    let sky = |x: f64, y: f64| -> Color {
        let row = y.floor() + 0.5;
        let t = (row / sky_rows).clamp(0.0, 1.0);
        let mut color = mix(zenith, glow, t.powf(1.6) as f32);
        let span = width * 1.6;
        let mut density: f64 = 0.0;
        for (cx, cy, reach, thick) in [
            (0.79, 0.50, 0.19, 0.9),
            (0.95, 0.24, 0.10, 0.6),
            (0.13, 0.34, 0.11, 0.7),
        ] {
            let centre = (cx * width + clock * 0.015 + width * 0.3).rem_euclid(span) - width * 0.3;
            let along = (x - centre) / (reach * width);
            let across = (y - cy * sky_rows) / thick;
            let reach = (along * along + across * across).sqrt();
            density = density.max(smoothstep(1.0, 0.3, reach));
        }
        if density > 0.0 {
            let shade = mix(cloud, lit_cloud, (y / sky_rows).clamp(0.0, 1.0) as f32);
            color = mix(color, shade, (0.8 * density) as f32);
        }
        color
    };

    // The road's middle and half its width `s` of the way from the horizon
    // to the bottom of the screen: it narrows as it goes away.
    let foot = spire - mount.as_ref().map_or(4.0, |m| m.place.height * WIDE * 0.22);
    let road_at = |s: f64| {
        let middle = foot + (width * 0.18 - foot) * s.powf(0.85);
        (middle, 0.4 + 7.0 * s.powf(1.3))
    };
    // How much of the cell from `x` to `x + 1` lies between `from` and `to`.
    let share = |x: f64, from: f64, to: f64| (to.min(x + 1.0) - from.max(x)).max(0.0);

    // How much of the half cell in column `x` made of the dot rows `rows`
    // the Mount covers, windows and all: from 0 to 1.
    let covered = |x: i32, rows: [i32; 2]| -> f64 {
        let Some(mount) = &mount else {
            return 0.0;
        };
        let mut count = 0u8;
        for c in [2 * x, 2 * x + 1] {
            let Some(column) = usize::try_from(c - mount.first)
                .ok()
                .and_then(|i| mount.solid.get(i))
            else {
                continue;
            };
            for r in rows {
                let stone = usize::try_from(mount.base_row - r)
                    .ok()
                    .and_then(|k| column.get(k).copied());
                count += u8::from(stone == Some(true));
            }
        }
        f64::from(count) / 4.0
    };
    let waterline = i32::from(horizon) * 4 - 1;

    // The water, before the Mount's reflection: the sky turned over, a
    // little darker and cooler, with faint streaks of light drifting across.
    let water = |x: f64, below: f64| -> Color {
        let mut water = sky(x, (sky_rows - below).max(0.0));
        water = mix(mix(water, sea, 0.15), SHADOW, 0.1);
        let streak = (below * 2.6 - clock * 0.12 + 0.4 * (x * 0.045).sin())
            .sin()
            .max(0.0)
            .powi(14);
        mix(
            water,
            mix(sea, IVORY, 0.5),
            (0.08 * streak * smoothstep(0.0, 1.5, below)) as f32,
        )
    };

    // The water in column `x`, half row `half`, darkened where the Mount's
    // mass is mirrored in it, less and less with depth.
    let mirrored = |x: i32, half: i32, water: Color| -> Color {
        let (r0, r1) = (2 * half, 2 * half + 1);
        let mirror = |r: i32| 2 * waterline + 1 - r;
        let depth = f64::from(r0 - waterline) / f64::from(4 * horizon);
        let strength = covered(x, [mirror(r0), mirror(r1)]) * 0.6 * (1.0 - 0.6 * depth);
        mix(water, mass, strength.max(0.0) as f32)
    };

    // The ground half a cell high at column `x`, half row `half`: and how
    // much of it is open water.
    let ground = |x: i32, half: i32| -> (Color, f64) {
        let (xf, y) = (f64::from(x), f64::from(half) / 2.0 + 0.25);
        if y < sky_rows {
            let mass_here = covered(x, [2 * half, 2 * half + 1]);
            return (mix(sky(xf + 0.5, y), mass, mass_here as f32), 0.0);
        }
        let below = y - sky_rows;
        let s = below / land_rows;
        let (middle, half_width) = road_at(s);
        let (left, right) = (middle - half_width, middle + half_width);
        let shore = right + 0.4 + 1.5 * s;
        let meadow = mix(
            meadow_far,
            meadow_near,
            (s.powf(0.8) + 0.03 * (xf * 0.21 + below * 0.9).sin()).clamp(0.0, 1.0) as f32,
        );
        // A spit of grass out in the water on the far right.
        let spit = if below < 1.2 {
            width * (0.8 - 0.04 * below)
        } else {
            width + 1.0
        };
        let open = share(xf, shore, spit);
        let parts = [
            (meadow, share(xf, f64::NEG_INFINITY, left)),
            (road, share(xf, left, right)),
            (
                bank,
                share(xf, right, shore) + share(xf, spit, f64::INFINITY),
            ),
            (mirrored(x, half, water(xf + 0.5, below)), open),
        ];
        (blend(&parts), open)
    };

    let buf = frame.buffer_mut();
    for y in 0..area.height {
        for x in 0..area.width {
            let (top, _) = ground(i32::from(x), 2 * i32::from(y));
            let (bottom, _) = ground(i32::from(x), 2 * i32::from(y) + 1);
            let cell = &mut buf[(area.x + x, area.y + y)];
            cell.set_style(ratatui::style::Style::reset());
            if top == bottom {
                cell.set_symbol(" ").set_bg(bottom);
            } else {
                cell.set_symbol("▀").set_fg(top).set_bg(bottom);
            }
        }
    }

    // The Mount in the sky, and its reflection in the open water: its own
    // dots turned over, dimmed, thinning with depth and broken by still
    // lines of ruffled water. Only the dots are copied, so the colours
    // behind them stay.
    let Some(mount) = &mount else {
        return;
    };
    let reflection: Vec<(Color, Vec<(f64, f64)>)> = mount
        .stone
        .iter()
        .map(|(tone, coords)| {
            let mirrored = coords
                .iter()
                .filter_map(|&(x, y)| {
                    let (c, r) = (dots.col(x), dots.row(y));
                    let depth = waterline - r;
                    let shows = depth % 4 != 3
                        && hash(c.unsigned_abs() * 977 + depth.unsigned_abs(), 17)
                            > 0.1 + 0.6 * f64::from(depth) / f64::from(4 * horizon);
                    shows.then(|| (x, dots.y(waterline + 1 + depth)))
                })
                .collect();
            (mix(palette.of(*tone), SHADOW, 0.25), mirrored)
        })
        .collect();
    let mut drawn = Buffer::empty(area);
    Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([0.0, dots.w])
        .y_bounds([0.0, dots.h])
        .paint(|ctx| {
            mount.draw_stone(ctx, &palette);
            for (color, coords) in &reflection {
                ctx.draw(&Points {
                    coords,
                    color: *color,
                });
            }
        })
        .render(area, &mut drawn);
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let cell = &drawn[(x, y)];
            let symbol = cell.symbol();
            if symbol.trim().is_empty() || symbol == "\u{2800}" {
                continue;
            }
            let (column, half) = (i32::from(x - area.x), 2 * i32::from(y - area.y));
            let ((top, open_top), (bottom, open_bottom)) =
                (ground(column, half), ground(column, half + 1));
            // In the water, only where it is open: not over the road or grass.
            if y - area.y >= horizon && open_top.min(open_bottom) < 1.0 {
                continue;
            }
            let (symbol, fg) = (symbol.to_string(), cell.fg);
            buf[(x, y)]
                .set_symbol(&symbol)
                .set_fg(fg)
                .set_bg(blend(&[(top, 1.0), (bottom, 1.0)]));
        }
    }
}

/// The weighted mean of some colours.
fn blend(parts: &[(Color, f64)]) -> Color {
    let (mut sum, mut total) = ([0.0f64; 3], 0.0);
    for &(color, weight) in parts {
        if let Color::Rgb(r, g, b) = color
            && weight > 0.0
        {
            sum = [
                sum[0] + f64::from(r) * weight,
                sum[1] + f64::from(g) * weight,
                sum[2] + f64::from(b) * weight,
            ];
            total += weight;
        }
    }
    if total == 0.0 {
        return SHADOW;
    }
    let [r, g, b] = sum.map(|v| (v / total).round() as u8);
    Color::Rgb(r, g, b)
}

/// The canvas counted in Braille dots, so shapes can be filled dot by dot: a
/// point placed at `x(c)`, `y(r)` lands on exactly that dot.
#[derive(Clone, Copy, PartialEq)]
struct Dots {
    w: f64,
    h: f64,
    cols: f64,
    rows: f64,
}

impl Dots {
    fn new(area: Rect) -> Self {
        Self {
            w: f64::from(area.width - 1),
            h: f64::from(area.height - 1) * 2.0,
            cols: f64::from(area.width) * 2.0,
            rows: f64::from(area.height) * 4.0,
        }
    }

    /// Canvas x of dot column `c`.
    fn x(self, c: i32) -> f64 {
        f64::from(c) * self.w / (self.cols - 1.0)
    }

    /// Canvas y of dot row `r`, counted down from the top.
    fn y(self, r: i32) -> f64 {
        self.h - f64::from(r) * self.h / (self.rows - 1.0)
    }

    fn col(self, x: f64) -> i32 {
        (x * (self.cols - 1.0) / self.w).round() as i32
    }

    fn row(self, y: f64) -> i32 {
        ((self.h - y) * (self.rows - 1.0) / self.h).round() as i32
    }
}

/// How a face of stone takes the light. The brighter the face, the more of
/// its dots show; rock is broken up so it reads as rough beside dressed walls.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tone {
    /// An opening: a window or a gap in the battlements, left dark.
    Hollow,
    /// A wall turned away from the light.
    Shade,
    /// Rock in shadow.
    Scree,
    /// Rock in the light.
    Rock,
    /// Roofs and terraces, catching the light at a slant.
    Mid,
    /// A wall facing the light.
    Lit,
    /// A lit wall pierced by a row of windows.
    Arcade,
    /// The skyline on the shadowed side.
    Rim,
    /// The skyline on the lit side.
    Edge,
}

impl Tone {
    /// Drawn in this order, so where two tones share a character cell the
    /// brighter one gives it its colour.
    const ORDER: [Tone; 8] = [
        Tone::Shade,
        Tone::Scree,
        Tone::Rock,
        Tone::Mid,
        Tone::Arcade,
        Tone::Lit,
        Tone::Rim,
        Tone::Edge,
    ];

    fn shows(self, c: i32, r: i32) -> bool {
        let (odd_c, odd_r) = (c.rem_euclid(2) == 1, r.rem_euclid(2) == 1);
        let grain = || hash(c.unsigned_abs().wrapping_mul(7919) ^ r.unsigned_abs(), 9);
        match self {
            Tone::Hollow => false,
            Tone::Shade => !odd_c && !odd_r,
            Tone::Scree => odd_c == odd_r && grain() > 0.55,
            Tone::Rock => odd_c == odd_r && grain() > 0.2,
            Tone::Mid => odd_c == odd_r,
            Tone::Lit => !(odd_c && odd_r),
            Tone::Arcade => c.rem_euclid(3) == 0,
            Tone::Rim | Tone::Edge => true,
        }
    }
}

/// One flat face of the Mount, in mount units.
struct Face {
    tone: Tone,
    points: Vec<(f64, f64)>,
    low: (f64, f64),
    high: (f64, f64),
}

impl Face {
    fn new(tone: Tone, points: &[(f64, f64)]) -> Self {
        let fold = |pick: fn(f64, f64) -> f64, axis: fn(&(f64, f64)) -> f64, start| {
            points.iter().map(axis).fold(start, pick)
        };
        Self {
            tone,
            points: points.to_vec(),
            low: (
                fold(f64::min, |p| p.0, f64::INFINITY),
                fold(f64::min, |p| p.1, f64::INFINITY),
            ),
            high: (
                fold(f64::max, |p| p.0, f64::NEG_INFINITY),
                fold(f64::max, |p| p.1, f64::NEG_INFINITY),
            ),
        }
    }

    fn contains(&self, (x, y): (f64, f64)) -> bool {
        if x < self.low.0 || x > self.high.0 || y < self.low.1 || y > self.high.1 {
            return false;
        }
        let mut inside = false;
        let mut prev = self.points[self.points.len() - 1];
        for &(px, py) in &self.points {
            if (py > y) != (prev.1 > y) && x < px + (y - py) * (prev.0 - px) / (prev.1 - py) {
                inside = !inside;
            }
            prev = (px, py);
        }
        inside
    }
}

/// Collects the Mount's faces, back to front.
#[derive(Default)]
struct Masonry(Vec<Face>);

impl Masonry {
    fn face(&mut self, tone: Tone, points: &[(f64, f64)]) {
        self.0.push(Face::new(tone, points));
    }

    fn rect(&mut self, tone: Tone, (x0, y0): (f64, f64), (x1, y1): (f64, f64)) {
        self.face(tone, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
    }

    /// A block seen from the front and a little to the left: its right side
    /// runs back into shadow and its top shows above the front.
    fn block(
        &mut self,
        (x0, y0): (f64, f64),
        (x1, y1): (f64, f64),
        (dx, dy): (f64, f64),
        [front, side, top]: [Tone; 3],
    ) {
        self.face(
            side,
            &[(x1, y0), (x1 + dx, y0 + dy), (x1 + dx, y1 + dy), (x1, y1)],
        );
        self.face(
            top,
            &[(x0, y1), (x1, y1), (x1 + dx, y1 + dy), (x0 + dx, y1 + dy)],
        );
        self.rect(front, (x0, y0), (x1, y1));
    }

    /// A house with its gable to the front, roof running back.
    fn house(&mut self, (x0, y0): (f64, f64), (x1, y1): (f64, f64)) {
        let (dx, dy) = (0.03, 0.02);
        let ridge = ((x0 + x1) / 2.0, y1 + 0.03);
        self.face(
            Tone::Shade,
            &[(x1, y0), (x1 + dx, y0 + dy), (x1 + dx, y1 + dy), (x1, y1)],
        );
        self.face(
            Tone::Mid,
            &[
                ridge,
                (x1, y1),
                (x1 + dx, y1 + dy),
                (ridge.0 + dx, ridge.1 + dy),
            ],
        );
        self.face(Tone::Lit, &[(x0, y0), (x1, y0), (x1, y1), ridge, (x0, y1)]);
    }
}

/// Height of the rock at `x` across the Mount.
fn ground(x: f64) -> f64 {
    ROCK.windows(2)
        .find(|pair| x <= pair[1].0)
        .map(|pair| {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            y0 + (y1 - y0) * (x - x0) / (x1 - x0)
        })
        .unwrap_or(0.0)
}

/// The Mount's faces, back to front, lit from the left: walls facing the
/// viewer catch the light, sides turned away fall into shade, and roofs and
/// terraces sit between the two.
fn faces() -> Vec<Face> {
    use Tone::{Arcade, Hollow, Lit, Mid, Rock, Scree, Shade};
    let mut m = Masonry::default();

    // The rock: its flank toward the light, and the side falling away from it.
    let summit = 8;
    let mut lit = ROCK[..=summit].to_vec();
    lit.extend([(1.20, 0.22), (1.26, 0.0)]);
    m.face(Rock, &lit);
    let mut dark = ROCK[summit..].to_vec();
    dark.extend([(1.26, 0.0), (1.20, 0.22)]);
    m.face(Scree, &dark);

    // The Merveille on the north side: a sheer wall ribbed with buttresses,
    // tall windows high up between them, its top well below the church.
    m.block((1.22, 0.20), (1.38, 0.54), (0.06, 0.04), [Mid, Shade, Mid]);
    m.rect(Hollow, (1.23, 0.40), (1.37, 0.43));
    m.rect(Hollow, (1.23, 0.47), (1.37, 0.51));
    for k in 0..4 {
        let x = 1.222 + 0.045 * f64::from(k);
        m.rect(Lit, (x, 0.21), (x + 0.018, 0.54));
    }

    // The abbey rising in steps: its great lower walls, the terrace above
    // them, and the church on top.
    m.block((0.80, 0.36), (1.16, 0.49), (0.07, 0.05), [Lit, Shade, Mid]);
    m.rect(Arcade, (0.83, 0.41), (1.13, 0.44));
    m.block((0.86, 0.50), (1.13, 0.59), (0.06, 0.04), [Lit, Shade, Mid]);
    m.rect(Arcade, (0.89, 0.53), (1.10, 0.555));

    // The choir at the east end, pinnacles standing up from its buttresses.
    m.block((1.12, 0.56), (1.23, 0.65), (0.04, 0.03), [Mid, Shade, Mid]);
    for k in 0..3 {
        let x = 1.13 + 0.04 * f64::from(k);
        m.rect(Lit, (x, 0.56), (x + 0.014, 0.69));
    }

    // The church: the nave wall with its clerestory, the roof running back
    // from it, the gable end turned from the light.
    m.face(
        Shade,
        &[
            (1.12, 0.60),
            (1.16, 0.63),
            (1.16, 0.72),
            (1.14, 0.735),
            (1.12, 0.69),
        ],
    );
    m.face(
        Mid,
        &[(0.88, 0.69), (1.12, 0.69), (1.14, 0.735), (0.90, 0.735)],
    );
    m.rect(Lit, (0.88, 0.60), (1.12, 0.69));
    m.rect(Arcade, (0.90, 0.635), (1.10, 0.665));

    // The crossing tower with its belfry, and the spire above it.
    m.block((0.97, 0.69), (1.05, 0.80), (0.03, 0.02), [Lit, Shade, Mid]);
    m.rect(Hollow, (0.985, 0.75), (1.035, 0.775));
    m.face(Lit, &[(0.975, 0.805), (SPIRE, 0.815), (SPIRE, 1.0)]);
    m.face(Shade, &[(SPIRE, 0.815), (1.08, 0.82), (SPIRE, 1.0)]);

    // The village climbing the rock: the back row first, then the front.
    for (row, start, lift) in [(0u32, 0.15, 0.03), (1, 0.10, -0.02)] {
        for k in (0..8u32).rev() {
            let x0 = start + 0.085 * f64::from(k);
            let x1 = x0 + 0.05 + 0.02 * hash(k, 20 + row);
            if x1 > 0.76 {
                continue;
            }
            let y0 = ground((x0 + x1) / 2.0) + lift;
            let y1 = y0 + 0.05 + 0.025 * hash(k, 30 + row);
            m.house((x0, y0), (x1, y1));
        }
    }

    // The ramparts along the shore and their towers.
    m.block((0.02, 0.0), (1.24, 0.05), (0.03, 0.02), [Lit, Shade, Mid]);
    for (x, wide) in [(0.05, 0.07), (0.48, 0.06), (0.98, 0.07)] {
        m.block((x, 0.0), (x + wide, 0.11), (0.03, 0.02), [Lit, Shade, Mid]);
        m.rect(Hollow, (x + 0.02, 0.095), (x + wide - 0.02, 0.115));
    }
    m.0
}

/// Where the Mount stands on a canvas, in canvas units: the left end of its
/// shore, its waterline, and its height.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    left: f64,
    base: f64,
    height: f64,
}

impl Place {
    /// In the upper-left quarter of the page, standing on a waterline across
    /// the middle, its spire a few lines below the top so the title of a
    /// note does not cover it.
    fn page(dots: Dots) -> Self {
        let base = dots.h * 0.5;
        Self {
            left: dots.w * 0.05,
            base,
            height: (dots.h - base - 6.0).min(dots.w * 0.5 / WIDE).max(2.0),
        }
    }
}

thread_local! {
    /// The Mounts last drawn, one for each screen that shows one: they only
    /// change when the page does.
    static MOUNTS: RefCell<Vec<Rc<Mount>>> = const { RefCell::new(Vec::new()) };
}

/// The Mount laid out in dots for one size of page.
struct Mount {
    dots: Dots,
    place: Place,
    /// The waterline, as a dot row.
    base_row: i32,
    /// The first dot column the Mount covers.
    first: i32,
    /// For each column, which dots above the waterline are stone (from the
    /// waterline up), for the reflection.
    columns: Vec<Vec<bool>>,
    /// The same, counting the windows: the Mount's whole mass.
    solid: Vec<Vec<bool>>,
    /// The dots to draw, tone by tone.
    stone: Vec<(Tone, Vec<(f64, f64)>)>,
}

impl Mount {
    fn cached(dots: Dots, place: Place) -> Rc<Self> {
        MOUNTS.with_borrow_mut(|mounts| {
            if let Some(mount) = mounts
                .iter()
                .find(|mount| mount.dots == dots && mount.place == place)
            {
                return Rc::clone(mount);
            }
            let mount = Rc::new(Self::build(dots, place));
            if mounts.len() >= 2 {
                mounts.remove(0);
            }
            mounts.push(Rc::clone(&mount));
            mount
        })
    }

    /// The Mount laid out in dots where `place` stands it.
    fn build(dots: Dots, place: Place) -> Self {
        let Place { left, base, height } = place;
        let (first, last) = (dots.col(left), dots.col(left + height * WIDE));
        let (top_row, base_row) = (dots.row(base + height), dots.row(base));
        let faces = faces();

        let width = (last - first + 1).max(0) as usize;
        let mut grid = vec![Vec::new(); width];
        for (i, column) in grid.iter_mut().enumerate() {
            let c = first + i as i32;
            for r in (top_row..=base_row).rev() {
                let at = ((dots.x(c) - left) / height, (dots.y(r) - base) / height);
                column.push(faces.iter().rev().find(|f| f.contains(at)).map(|f| f.tone));
            }
            // The skyline catches the light on the side it comes from.
            if let Some(top) = column
                .iter_mut()
                .rev()
                .find(|tone| tone.is_some_and(|tone| tone != Tone::Hollow))
            {
                let across = (dots.x(c) - left) / height;
                *top = Some(if across < SPIRE {
                    Tone::Edge
                } else {
                    Tone::Rim
                });
            }
        }

        let stone = Tone::ORDER
            .iter()
            .map(|&tone| {
                let mut coords = Vec::new();
                for (i, column) in grid.iter().enumerate() {
                    let c = first + i as i32;
                    for (k, cell) in column.iter().enumerate() {
                        let r = base_row - k as i32;
                        if *cell == Some(tone) && tone.shows(c, r) {
                            coords.push((dots.x(c), dots.y(r)));
                        }
                    }
                }
                (tone, coords)
            })
            .collect();
        let columns: Vec<Vec<bool>> = grid
            .iter()
            .map(|column| {
                column
                    .iter()
                    .map(|cell| cell.is_some_and(|tone| tone != Tone::Hollow))
                    .collect()
            })
            .collect();
        let solid = grid
            .iter()
            .map(|column| column.iter().map(Option::is_some).collect())
            .collect();
        Self {
            dots,
            place,
            base_row,
            first,
            columns,
            solid,
            stone,
        }
    }

    fn draw_reflection(&self, ctx: &mut Context, clock: f64, palette: &Palette) {
        // The reflection: half as tall, in broken streaks that drift a dot
        // to either side as the water moves, never on and off.
        let depth = self.columns.first().map_or(0, Vec::len) / 2;
        let mut glass = Vec::new();
        for k in (1..=depth).step_by(2) {
            let shift = (0.75 * (k as f64 * 0.35 - clock * 0.1).sin()).round() as i32;
            let fade = k as f64 / depth.max(1) as f64;
            for (i, column) in self.columns.iter().enumerate() {
                let c = self.first + i as i32;
                if c.rem_euclid(2) == 0
                    && column.get(2 * k).copied().unwrap_or(false)
                    && hash(c.unsigned_abs() * 131 + k as u32, 11) > 0.15 + 0.7 * fade
                {
                    let r = self.base_row + k as i32;
                    glass.push((self.dots.x(c + shift), self.dots.y(r)));
                }
            }
        }
        ctx.draw(&Points {
            coords: &glass,
            color: palette.reflection,
        });
    }

    fn draw_stone(&self, ctx: &mut Context, palette: &Palette) {
        for (tone, coords) in &self.stone {
            ctx.draw(&Points {
                coords,
                color: palette.of(*tone),
            });
        }
    }
}

/// How far ripple `i` has risen out of the dark at `clock`: nothing for much
/// of its rhythm, then a slow swell up to full and back, so it never
/// appears or vanishes all at once.
fn swell(i: u32, clock: f64) -> f64 {
    let wave = (clock * (0.12 + 0.18 * hash(i, 2)) + hash(i, 3) * TAU).sin();
    smoothstep(0.45, 1.0, (wave + 1.0) / 2.0)
}

/// A few ripples on the water the boat is passing through. They lie still
/// where they are; each swells and fades on its own slow rhythm, and only
/// those near the boat show, so they gather around it as it rows and settle
/// behind it as it leaves.
fn stir(ctx: &mut Context, dots: Dots, clock: f64, boat: &Course, scale: f64, palette: &Palette) {
    let (w, h) = (dots.w, dots.h);
    let (left, top) = (w * 0.3, h * 0.4);
    let count = ((w - left) * top / 30.0).clamp(10.0, 70.0) as u32;
    let centre = (boat.x, boat.y - 1.2 * scale);
    let reach = (13.0 * scale, 4.0 * scale);
    for i in 0..count {
        let (x, y) = (left + hash(i, 4) * (w - left), hash(i, 1) * top);
        let distance = ((x - centre.0) / reach.0).hypot((y - centre.1) / reach.1);
        let strength = swell(i, clock) * (1.0 - smoothstep(0.5, 1.0, distance));
        if strength < 0.02 {
            continue;
        }
        let length = (0.9 + 1.3 * hash(i, 5)) * scale;
        ctx.draw(&Stroke::new(
            x - length / 2.0,
            y,
            x + length / 2.0,
            y,
            mix(NAVE, palette.water, 0.34 * strength as f32),
        ));
    }
}

/// The boat's hull from the side, bow to the right: the sheer rising to a
/// high stem and a transom, the bottom at the waterline.
const HULL: [(f64, f64); 10] = [
    (-5.0, 1.8),
    (-4.3, 1.35),
    (-1.5, 1.1),
    (1.5, 1.15),
    (4.0, 1.4),
    (5.4, 2.2),
    (4.8, 0.8),
    (3.4, 0.0),
    (-2.8, 0.0),
    (-4.6, 0.4),
];
/// Where the oars pivot on the gunwale, and how far the blades swing fore
/// and aft of it.
const OARLOCK: (f64, f64) = (0.0, 1.25);
const REACH: f64 = 3.2;
/// The bay is seen from a little above, so the near oar reaches toward the
/// viewer and its blade shows below the hull.
const BLADE_DEPTH: f64 = -1.4;

/// Where the boat is at a moment: rowing to and fro across the lower right
/// of the page, easing to a stop and turning at either end.
struct Course {
    x: f64,
    y: f64,
    heading: f64,
    /// How hard the oars are pulling, 0 at the turns and 1 in open water.
    way: f64,
}

fn course(dots: Dots, scale: f64, clock: f64) -> Course {
    let turn = clock * TAU / CROSSING;
    Course {
        x: dots.w * (0.76 + 0.11 * turn.sin()),
        y: dots.h * 0.12 + 1.6 * scale,
        heading: if turn.cos() >= 0.0 { 1.0 } else { -1.0 },
        way: smoothstep(0.04, 0.3, turn.cos().abs()),
    }
}

/// The oars through one stroke, `t` in 0..1: drawn aft through the water for
/// the first half, then lifted and carried forward through the air. Gives
/// the sweep (1 with the blades forward at the catch, -1 aft at the finish)
/// and how high the blades ride above the water.
fn stroke(t: f64) -> (f64, f64) {
    if t < 0.5 {
        (1.0 - 2.0 * smoothstep(0.0, 1.0, t / 0.5), 0.0)
    } else {
        let u = (t - 0.5) / 0.5;
        (-1.0 + 2.0 * smoothstep(0.0, 1.0, u), (u * PI).sin())
    }
}

/// A small rowing boat crossing the lower right of the page and back again:
/// the rower leans into each stroke, the oars dip and lift, and rings spread
/// where the blades left the water.
fn boat(ctx: &mut Context, dots: Dots, clock: f64, palette: &Palette) {
    let scale = (dots.w / 44.0).min(dots.h / 30.0).clamp(0.6, 2.0);
    let now = course(dots, scale, clock);
    let (sweep, lift) = stroke((clock / STROKE).rem_euclid(1.0));
    let (sweep, lift) = (sweep * now.way, lift * now.way);
    let origin = (now.x, now.y + 0.22 * (clock * 0.9).sin());
    let (sin, cos) = (0.03 * (clock * 0.7).sin()).sin_cos();
    let at = |(lx, ly): (f64, f64)| {
        let (dx, dy) = (lx * scale * now.heading, ly * scale);
        (
            origin.0 + dx * cos - dy * sin,
            origin.1 + dx * sin + dy * cos,
        )
    };
    let line = |ctx: &mut Context, a, b, color| {
        let (p, q) = (at(a), at(b));
        ctx.draw(&Stroke::new(p.0, p.1, q.0, q.1, color));
    };

    // The water around the boat first: the ripples it passes through, its
    // reflection, its wake, and the rings left by the last strokes, which
    // stay where the blades left them.
    stir(ctx, dots, clock, &now, scale, palette);
    for (dy, from, to) in [(-0.5, -4.6, 4.6), (-1.0, -3.2, 3.2)] {
        line(ctx, (from, dy), (to, dy), palette.reflection);
    }
    for k in 1..=4 {
        let k = f64::from(k);
        let fade = (0.4 * now.way * (1.0 - k / 5.0)) as f32;
        if fade > 0.02 {
            let (from, dy) = (-5.2 - 1.5 * k, 0.05 - 0.18 * k);
            line(
                ctx,
                (from, dy),
                (from + 1.0, dy),
                mix(NAVE, palette.water, fade),
            );
        }
    }
    let last = (clock / STROKE - 0.5).floor();
    for back in 0..2 {
        let exit = (last - f64::from(back) + 0.5) * STROKE;
        let age = clock - exit;
        if exit < 0.0 || age > RING {
            continue;
        }
        let then = course(dots, scale, exit);
        let strength = smoothstep(0.0, 0.5, age) * (1.0 - smoothstep(0.5, RING, age)) * then.way;
        if strength < 0.02 {
            continue;
        }
        let x = then.x + (OARLOCK.0 - REACH * then.way) * scale * then.heading;
        let y = then.y + BLADE_DEPTH * scale;
        let (rx, ry) = ((0.6 + 0.7 * age) * scale, (0.15 + 0.12 * age) * scale);
        let ring: Vec<(f64, f64)> = (0..20)
            .map(|k| {
                let a = f64::from(k) * TAU / 20.0;
                (x + rx * a.cos(), y + ry * a.sin())
            })
            .collect();
        ctx.draw(&Points {
            coords: &ring,
            color: mix(NAVE, palette.water, 0.5 * strength as f32),
        });
    }

    // The hull: its upper strakes solid, the planking below in shadow.
    let corners = HULL.map(at);
    let (mut low, mut high) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for (x, y) in corners {
        low = (low.0.min(x), low.1.min(y));
        high = (high.0.max(x), high.1.max(y));
    }
    let hull = Face::new(Tone::Lit, &HULL);
    let mut planks = Vec::new();
    for c in dots.col(low.0)..=dots.col(high.0) {
        for r in dots.row(high.1)..=dots.row(low.1) {
            let (dx, dy) = (dots.x(c) - origin.0, dots.y(r) - origin.1);
            let local = (
                (dx * cos + dy * sin) / (scale * now.heading),
                (dy * cos - dx * sin) / scale,
            );
            let shows = local.1 > 0.6 || (c + r).rem_euclid(2) == 0;
            if shows && hull.contains(local) {
                planks.push((dots.x(c), dots.y(r)));
            }
        }
    }
    ctx.draw(&Points {
        coords: &planks,
        color: palette.hull,
    });

    // The rower, facing the stern: leaning toward it to take the catch,
    // back toward the bow at the finish.
    let lean = -0.45 * sweep;
    let hips = (0.8, 1.0);
    let shoulders = (hips.0 + 1.7 * lean.sin(), hips.1 + 1.7 * lean.cos());
    let head = (
        shoulders.0 + 0.55 * lean.sin(),
        shoulders.1 + 0.55 * lean.cos(),
    );
    let hands = (
        OARLOCK.0 - 0.3 * REACH * sweep,
        OARLOCK.1 + 0.35 - 0.3 * lift,
    );
    line(ctx, hips, shoulders, palette.rower);
    line(
        ctx,
        (hips.0 + 0.25, hips.1),
        (shoulders.0 + 0.25, shoulders.1),
        palette.rower,
    );
    line(ctx, shoulders, hands, palette.rower);

    // The oar: from the handle through the oarlock to the blade.
    let blade = (OARLOCK.0 + REACH * sweep, BLADE_DEPTH + 0.9 * lift);
    let handle = (
        hands.0 + 0.2 * (hands.0 - OARLOCK.0),
        hands.1 + 0.2 * (hands.1 - OARLOCK.1),
    );
    line(ctx, handle, OARLOCK, palette.oar);
    line(ctx, OARLOCK, blade, palette.oar);
    let (bx, by) = (blade.0 - OARLOCK.0, blade.1 - OARLOCK.1);
    let length = bx.hypot(by).max(f64::EPSILON);
    let (ux, uy) = (bx / length, by / length);
    let root = (blade.0 - 0.9 * ux, blade.1 - 0.9 * uy);
    for side in [-0.2, 0.2] {
        let (nx, ny) = (-uy * side, ux * side);
        line(
            ctx,
            (root.0 + nx, root.1 + ny),
            (blade.0 + nx, blade.1 + ny),
            palette.oar,
        );
    }

    let head = at(head);
    let disc: Vec<(f64, f64)> = (0..12)
        .flat_map(|k| {
            let a = f64::from(k) * TAU / 12.0;
            [0.2, 0.4].map(|r| (head.0 + r * scale * a.cos(), head.1 + r * scale * a.sin()))
        })
        .collect();
    ctx.draw(&Points {
        coords: &disc,
        color: palette.head,
    });
}

fn smoothstep(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A well-mixed number in 0..=1 from `i` and `salt`: stable from frame to
/// frame, so each ripple keeps its own place and rhythm.
fn hash(i: u32, salt: u32) -> f64 {
    let mut x = i.wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    f64::from(x) / f64::from(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mount() -> Mount {
        let dots = Dots::new(Rect::new(0, 0, 90, 34));
        Mount::build(dots, Place::page(dots))
    }

    fn dots_of(mount: &Mount, tone: Tone) -> &[(f64, f64)] {
        &mount.stone.iter().find(|(t, _)| *t == tone).unwrap().1
    }

    #[test]
    fn the_mount_peaks_at_the_spire() {
        let mount = mount();
        let tops: Vec<Option<usize>> = mount
            .columns
            .iter()
            .map(|column| column.iter().rposition(|&solid| solid))
            .collect();
        let (peak, _) = tops
            .iter()
            .enumerate()
            .filter_map(|(i, top)| top.map(|top| (i, top)))
            .max_by_key(|&(_, top)| top)
            .unwrap();
        let across = peak as f64 / tops.len() as f64;
        assert!((0.5..0.6).contains(&across), "{across}");
        assert!(tops.iter().take(4).any(Option::is_some));
    }

    #[test]
    fn the_mount_is_lit_from_the_left() {
        let mount = mount();
        let mean = |tone| {
            let dots = dots_of(&mount, tone);
            assert!(!dots.is_empty(), "{tone:?}");
            dots.iter().map(|p| p.0).sum::<f64>() / dots.len() as f64
        };
        assert!(mean(Tone::Rock) < mean(Tone::Scree));
        assert!(mean(Tone::Edge) < mean(Tone::Rim));
        // Lit walls are denser than roofs, and roofs than shadowed walls.
        let density = |tone: Tone| (0..8).filter(|&k| tone.shows(k % 2, k / 2)).count();
        assert!(density(Tone::Lit) > density(Tone::Mid));
        assert!(density(Tone::Mid) > density(Tone::Shade));
    }

    #[test]
    fn ripples_rise_from_nothing_and_never_jump() {
        for i in 0..40 {
            let mut lowest = f64::MAX;
            let mut prev = swell(i, 0.0);
            for step in 1..4000 {
                let now = swell(i, f64::from(step) * 0.05);
                assert!((now - prev).abs() < 0.03, "ripple {i} jumped");
                lowest = lowest.min(now);
                prev = now;
            }
            assert!(lowest < 1e-9, "ripple {i} never fades out");
        }
    }

    #[test]
    fn the_oars_pull_through_the_water_and_return_through_the_air() {
        let (catch, _) = stroke(0.0);
        let (finish, _) = stroke(0.5);
        assert!((catch - 1.0).abs() < 1e-9 && (finish + 1.0).abs() < 1e-9);
        for k in 0..50 {
            let t = f64::from(k) / 100.0;
            assert_eq!(stroke(t).1, 0.0);
            assert!(stroke(t + 0.01).0 <= stroke(t).0);
            assert!(stroke(t + 0.5).1 >= 0.0);
        }
        assert!(stroke(0.75).1 > 0.9);
        // Each stroke ends where the next begins.
        assert!((stroke(0.9999).0 - stroke(0.0).0).abs() < 1e-3);
    }

    #[test]
    fn the_whole_bay_is_calm_and_the_mount_stands_on_the_horizon() {
        use ratatui::{Terminal, backend::TestBackend};
        let (width, height, horizon) = (120, 36, 14);
        let draw = |clock| {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| panorama(frame, Rect::new(0, 0, width, height), horizon, clock))
                .unwrap();
            terminal.backend().buffer().clone()
        };
        let dotted = |symbol: &str| {
            symbol
                .chars()
                .any(|c| ('\u{2801}'..='\u{28FF}').contains(&c))
        };
        let still = draw(0.0);
        // The Mount stands in the sky, and its reflection lies in the water
        // below it.
        assert!((0..horizon).any(|y| (0..width).any(|x| dotted(still[(x, y)].symbol()))));
        assert!((horizon..height).any(|y| (0..width).any(|x| dotted(still[(x, y)].symbol()))));
        let rgb = |color: Color| match color {
            Color::Rgb(r, g, b) => [r, g, b],
            _ => [0, 0, 0],
        };
        // The colours shown in a cell's top and bottom halves.
        let halves = |cell: &ratatui::buffer::Cell| {
            let top = if cell.symbol() == "▀" {
                cell.fg
            } else {
                cell.bg
            };
            [rgb(top), rgb(cell.bg)]
        };
        let (a, b, later) = (draw(10.0), draw(10.05), draw(40.0));
        for y in 0..height {
            for x in 0..width {
                // No dot in the reflection ever moves: the water's motion is
                // in its colours alone.
                assert_eq!(dotted(a[(x, y)].symbol()), dotted(later[(x, y)].symbol()));
                // From one frame to the next a colour shifts by a shade at
                // most, so nothing flickers.
                let (one, two) = (halves(&a[(x, y)]), halves(&b[(x, y)]));
                for (p, q) in one.iter().flatten().zip(two.iter().flatten()) {
                    assert!(p.abs_diff(*q) <= 2, "{x},{y}: {one:?} to {two:?}");
                }
            }
        }
    }

    #[test]
    fn ripples_are_stable_and_spread() {
        assert_eq!(hash(7, 3), hash(7, 3));
        let values: Vec<f64> = (0..200).map(|i| hash(i, 1)).collect();
        assert!(values.iter().all(|v| (0.0..=1.0).contains(v)));
        let low = values.iter().filter(|v| **v < 0.5).count();
        assert!((70..130).contains(&low), "{low}");
    }
}
