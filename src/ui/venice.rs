//! Venice behind the page, for the Venice theme. The home screen looks down
//! the Grand Canal on a fair day under thin high cloud: the palaces of both banks drawing
//! together toward its mouth, where the great dome of the Salute rises white
//! against the sky with its lesser dome and two bell towers, the customs
//! house's tower and golden ball on the point beside it, and the green water
//! between, with a water taxi drawing its wake, a vaporetto, a gondola and
//! the striped mooring poles. The page has the Salute on the right and a
//! gondola on the left, standing on the water, in faint lines.
//!
//! The banks are seen in perspective: a palace's front at a given depth
//! down the canal lies along a line from the point where the banks meet, so
//! each pixel of it is found from its depth and height directly. Like
//! Edinburgh's, the home view is laid half a cell at a time in its own
//! colours, which the palette leaves as they are. Nothing blinks: the clouds
//! drift too slowly to see them move, the light on the water slides slowly,
//! and the flag stirs.

use std::f64::consts::PI;

use ratatui::{Frame, layout::Rect, style::Color};

use super::braille::Braille;
use crate::{
    graph::Architecture,
    theme::{self, GOLD, GRANITE, IVORY, NAVE, SEA, SLATE, Theme, mix},
};

/// Everything this theme brings: its name, the mark beside it, the
/// colours the screens take on, the buildings the Graph raises, the
/// scene on the Home screen and the faint lines behind the page.
pub const THEME: Theme = Theme {
    name: "venice",
    mark: MARK,
    palette: &PALETTE,
    architecture: Architecture::European,
    panorama: &panorama,
    page: &draw,
};

/// The mark beside the name: the Salute in Braille dots, the lantern on
/// its great dome, and the lesser dome with a bell tower on the right.
const MARK: [&str; 4] = [
    "....#.......",
    "...###...#..",
    "..#####.###.",
    "############",
];

/// The stone palette as Venice has it: a dark ground with the green of the
/// lagoon in it, terracotta for the accents, gilding for gold, the sky's
/// blue, the canal's green and Venetian red, a little softened.
const PALETTE: [(Color, Color); 13] = [
    (theme::SHADOW, Color::Rgb(14, 19, 22)),
    (theme::NAVE, Color::Rgb(19, 26, 30)),
    (theme::APSE, Color::Rgb(31, 41, 46)),
    (theme::MORTAR, Color::Rgb(68, 84, 90)),
    (theme::GRANITE, Color::Rgb(152, 156, 150)),
    (theme::IVORY, Color::Rgb(236, 228, 212)),
    (theme::TAWNY, Color::Rgb(214, 164, 118)),
    (theme::GOLD, Color::Rgb(230, 186, 98)),
    (theme::SLATE, Color::Rgb(110, 152, 184)),
    (theme::SEA, Color::Rgb(96, 172, 160)),
    (theme::SAND, Color::Rgb(214, 182, 136)),
    (theme::RUST, Color::Rgb(190, 86, 66)),
    (theme::RUBRIC, Color::Rgb(204, 112, 90)),
];

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

// The sky of a fair day with high thin cloud in it: a soft blue overhead,
// pale grey along the water, and heaped clouds, white going grey beneath.
const ZENITH: Color = rgb(80, 114, 154);
const HORIZON: Color = rgb(178, 188, 196);
const CLOUD: Color = rgb(230, 230, 228);
const CLOUD_SHADE: Color = rgb(150, 158, 170);
/// The air down the canal, which pales whatever is far.
const HAZE: Color = rgb(184, 192, 198);
/// The canal, pale where it meets the sky and deep green at the foot.
const WATER_FAR: Color = rgb(120, 162, 154);
const WATER: Color = rgb(66, 134, 126);
const WATER_NEAR: Color = rgb(38, 98, 96);
const FOAM: Color = rgb(214, 222, 218);
/// The light of the day over everything: a sun through thin cloud, which
/// holds the whites down and greys the colours a little.
const VEIL: Color = rgb(140, 146, 150);
/// The plaster of the palaces: terracotta, ochre, cream, faded rose,
/// Venetian red and sand.
const PLASTER: [Color; 6] = [
    rgb(192, 118, 88),
    rgb(206, 164, 108),
    rgb(226, 208, 174),
    rgb(196, 142, 124),
    rgb(172, 96, 78),
    rgb(216, 194, 154),
];

/// What stands at a point of the church, the customs house or a gondola.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    /// White Istrian stone, with how much sun falls on it from 0 to 1.
    Stone(f64),
    /// The lead of a dome.
    Lead(f64),
    /// A door or window, in shade.
    Opening,
    /// The golden ball and its figure.
    Gilt,
    /// A gondola's black lacquer.
    Lacquer,
    /// The iron at its prow.
    Iron,
    /// The gondolier's oar.
    Oar,
    /// The gondolier's striped shirt, white or blue, straw hat and face.
    Shirt(bool),
    Straw,
    Skin,
}

impl Part {
    /// Its colour in the view.
    fn paint(self) -> Color {
        match self {
            Part::Stone(l) => mix(rgb(132, 138, 150), rgb(242, 238, 226), l as f32),
            Part::Lead(l) => mix(rgb(118, 126, 138), rgb(206, 210, 212), l as f32),
            Part::Opening => rgb(70, 74, 84),
            Part::Gilt => rgb(222, 180, 88),
            Part::Lacquer => rgb(26, 26, 30),
            Part::Iron => rgb(206, 206, 200),
            Part::Oar => rgb(150, 120, 82),
            Part::Shirt(true) => rgb(236, 234, 228),
            Part::Shirt(false) => rgb(40, 52, 84),
            Part::Straw => rgb(224, 202, 150),
            Part::Skin => rgb(204, 160, 128),
        }
    }

    /// Its colour in the faint lines behind the page.
    fn faint(self) -> Color {
        match self {
            Part::Stone(_) | Part::Opening => mix(NAVE, IVORY, 0.22),
            Part::Lead(_) => mix(NAVE, SLATE, 0.32),
            Part::Gilt => mix(NAVE, GOLD, 0.4),
            Part::Lacquer | Part::Iron | Part::Oar | Part::Shirt(_) | Part::Straw | Part::Skin => {
                mix(NAVE, GRANITE, 0.24)
            }
        }
    }
}

/// A number from 0 to 1 that stays the same for the same arguments.
fn hash(x: i64, y: i64, salt: u64) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
        ^ salt.wrapping_mul(0x1656_67b1_9e37_79f9);
    h ^= h >> 29;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 32;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

fn smoothstep(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Santa Maria della Salute, `middle` pixels across, its foot on the row
/// `foot` and `size` pixels high to the tip of its lantern.
struct Salute {
    middle: f64,
    foot: f64,
    size: f64,
}

/// How far the church reaches either side of its middle, in its heights:
/// the low wing on the left, the bell towers on the right.
const SALUTE_REACH: (f64, f64) = (-0.44, 0.6);

impl Salute {
    fn covers(&self, x: f64) -> bool {
        let u = (x - self.middle) / self.size;
        (SALUTE_REACH.0..=SALUTE_REACH.1).contains(&u)
    }

    /// What stands at `x` pixels across and `up` pixels above its foot. The
    /// sun comes from the left.
    fn at(&self, x: f64, up: f64) -> Option<Part> {
        let s = self.size;
        let (u, v) = ((x - self.middle) / s, up / s);
        if !(0.0..=1.0).contains(&v) {
            return None;
        }
        // Half a pixel, in heights of the church: the least anything is.
        let least = 0.5 / s;
        let within = |half: f64, centre: f64| (u - centre).abs() <= half.max(least);
        let lit = |centre: f64, half: f64| (0.6 - 0.4 * (u - centre) / half).clamp(0.1, 1.0);
        // The lantern on the dome, its cap and the cross.
        if v > 0.95 {
            return within(0.006, 0.0).then_some(Part::Opening);
        }
        if v > 0.9 {
            let t = (v - 0.9) / 0.05;
            let half = 0.035 * (1.0 - t * t).max(0.0).sqrt();
            return within(half, 0.0).then_some(Part::Lead(lit(0.0, 0.04)));
        }
        if v > 0.83 {
            if !within(0.045, 0.0) {
                return None;
            }
            let opening = s > 40.0 && u.abs() < 0.018 && v < 0.88;
            return Some(if opening {
                Part::Opening
            } else {
                Part::Stone(lit(0.0, 0.045))
            });
        }
        // The great dome, ribbed, on a ring of stone.
        if v > 0.58 {
            let t = (v - 0.58) / 0.25;
            let half = 0.215 * (1.0 - t * t).max(0.0).sqrt();
            if within(half, 0.0) {
                let across = (u / half.max(least)).clamp(-1.0, 1.0);
                let rib = s > 30.0 && ((across.asin() / PI * 14.0).rem_euclid(1.0) < 0.14);
                let light = 0.62 - 0.42 * across + 0.15 * t + if rib { 0.18 } else { 0.0 };
                return Some(Part::Lead(light.clamp(0.0, 1.0)));
            }
        }
        if v > 0.555 && v <= 0.58 && within(0.225, 0.0) {
            return Some(Part::Stone(lit(0.0, 0.225)));
        }
        // The drum, with its arched windows.
        if (0.4..=0.58).contains(&v) && within(0.2, 0.0) {
            let window = (u / 0.08).round();
            let near = (u - window * 0.08).abs();
            let shows = s * 0.036 >= 1.0;
            let arch = 0.5 + 0.02 * (1.0 - (near / 0.018).powi(2)).max(0.0).sqrt();
            if shows && window.abs() <= 2.0 && near < 0.018 && v > 0.43 && v < arch {
                return Some(Part::Opening);
            }
            return Some(Part::Stone(
                lit(0.0, 0.2) * if near > 0.03 { 0.92 } else { 1.0 },
            ));
        }
        // The great scrolls between the drum and the walls below.
        for side in [-1.0, 1.0] {
            let (dx, dy) = (u - side * 0.235, v - 0.37);
            let r = dx.hypot(dy);
            if r < 0.055_f64.max(least * 1.5) {
                let curl = s > 40.0 && (0.022..0.032).contains(&r);
                return Some(if curl {
                    Part::Stone(0.15)
                } else {
                    Part::Stone(lit(side * 0.235, 0.06))
                });
            }
        }
        if (0.32..=0.4).contains(&v) && within(0.2, 0.0) {
            return Some(Part::Stone(lit(0.0, 0.2) * 0.9));
        }
        // The temple front: its pediment, and statues along the cornice.
        if v > 0.32 && v < 0.39 && within(0.1 * (1.0 - (v - 0.32) / 0.07), 0.0) {
            return Some(Part::Stone(0.85));
        }
        for statue in [-0.29, -0.2, -0.1, 0.1, 0.2, 0.29] {
            if v > 0.32 && v < 0.365 && within(0.007, statue) {
                return Some(Part::Stone(0.4));
            }
        }
        if v <= 0.32 && within(0.3, 0.0) {
            // The great door between columns, and the niches on the sides.
            let door = 0.17 + 0.035 * (1.0 - (u / 0.035).powi(2)).max(0.0).sqrt();
            if u.abs() < 0.035 && v < door {
                return Some(Part::Opening);
            }
            let shows = s * 0.03 >= 1.0;
            for niche in [-0.24, -0.17, 0.17, 0.24] {
                if shows && (u - niche).abs() < 0.015 && v > 0.1 && v < 0.2 {
                    return Some(Part::Opening);
                }
            }
            if v > 0.3 {
                return Some(Part::Stone(0.9));
            }
            // The octagon's faces turn from the sun.
            let face = if u < -0.12 {
                0.85
            } else if u < 0.12 {
                0.7
            } else {
                0.35
            };
            let column = u.abs() < 0.1
                && ((u.abs() - 0.03).abs() < 0.008 || (u.abs() - 0.075).abs() < 0.008);
            return Some(Part::Stone(if column { face + 0.15 } else { face }));
        }
        // The low wing on the left.
        if v < 0.2 && u < -0.3 && u > SALUTE_REACH.0 {
            return Some(Part::Stone(0.7));
        }
        // Behind, on the right: the lesser dome and its two bell towers.
        for tower in [0.31, 0.57] {
            if v < 0.56 && within(0.024, tower) {
                return Some(Part::Stone(lit(tower, 0.024) * 0.8));
            }
            if (0.56..0.64).contains(&v) && within(0.024 * (1.0 - (v - 0.56) / 0.08), tower) {
                return Some(Part::Lead(0.5));
            }
        }
        if v < 0.54 {
            if v > 0.48 {
                return within(0.016, 0.44).then_some(Part::Stone(0.7));
            }
            if v > 0.36 {
                let t = (v - 0.36) / 0.12;
                let half = 0.08 * (1.0 - t * t).max(0.0).sqrt();
                return within(half, 0.44).then_some(Part::Lead(lit(0.44, 0.08)));
            }
            if v > 0.28 {
                return within(0.075, 0.44).then_some(Part::Stone(lit(0.44, 0.075) * 0.85));
            }
            return within(0.13, 0.44).then_some(Part::Stone(0.55));
        }
        None
    }
}

/// The customs house on the point: a low range and a square tower with the
/// golden ball, `middle` pixels across, its foot on the row `foot`, `scale`
/// pixels to an eye height.
struct Dogana {
    middle: f64,
    foot: f64,
    scale: f64,
}

impl Dogana {
    fn covers(&self, x: f64) -> bool {
        let u = (x - self.middle) / self.scale;
        (-2.2..=0.4).contains(&u)
    }

    fn at(&self, x: f64, up: f64) -> Option<Part> {
        let (u, v) = ((x - self.middle) / self.scale, up / self.scale);
        let least = 0.5 / self.scale;
        if v < 0.0 {
            return None;
        }
        if v < 1.3 && (-2.2..=0.4).contains(&u) {
            return Some(Part::Stone(if u < -0.3 { 0.75 } else { 0.5 }));
        }
        if v < 3.0 && u.abs() <= 0.35_f64.max(least) {
            return Some(Part::Stone(if u < 0.0 { 0.85 } else { 0.55 }));
        }
        let ball = u.hypot(v - 3.25) <= 0.22_f64.max(least * 1.4);
        let figure = (3.4..3.8).contains(&v) && u.abs() <= 0.05_f64.max(least);
        (ball || figure).then_some(Part::Gilt)
    }
}

/// A palace's front on the canal.
struct Palace {
    /// Its near and far ends, in eye heights down the canal.
    near: f64,
    far: f64,
    /// Its cornice, in eye heights above the water.
    high: f64,
    tone: Color,
    /// Pointed Gothic windows framed in white stone over a balcony, or
    /// plain ones between green shutters.
    gothic: bool,
    salt: u64,
}

/// How far apart a palace's windows stand along it, and its storeys, in
/// eye heights.
const BAY: f64 = 0.42;
const STOREY: f64 = 0.45;

impl Palace {
    /// Its front at `along` eye heights down the canal and `up` above the
    /// water, where a pixel spans `wide` eye heights along and `tall` up.
    fn at(&self, along: f64, up: f64, wide: f64, tall: f64) -> Option<Color> {
        if up > self.high {
            // A chimney of the old kind, a funnel wider at the top.
            let at =
                self.near + (self.far - self.near) * (0.2 + 0.6 * hash(self.salt as i64, 1, 41));
            let reach: f64 = if up > self.high + 0.2 { 0.1 } else { 0.05 };
            let stands = hash(self.salt as i64, 2, 42) < 0.7 && up < self.high + 0.3;
            return (stands && (along - at).abs() < reach.max(wide * 0.6)).then_some(mix(
                self.tone,
                rgb(120, 70, 56),
                0.5,
            ));
        }
        let wall = mix(
            self.tone,
            rgb(60, 52, 50),
            (0.2 * (1.0 - up / self.high)) as f32,
        );
        // Where one palace meets the next, a shadow.
        if along - self.near < wide.max(0.04) {
            return Some(mix(wall, rgb(40, 36, 36), 0.4));
        }
        if up > self.high - 0.07_f64.max(tall) {
            return Some(rgb(232, 226, 212));
        }
        // Weed and stone where the water laps.
        if up < 0.08_f64.max(tall * 0.8) {
            return Some(rgb(84, 98, 82));
        }
        let bay = (along - self.near) / BAY;
        let (column, which) = (bay.rem_euclid(1.0), bay.floor() as i64);
        let floor = (up - 0.1) / STOREY;
        let (row, level) = (floor.rem_euclid(1.0), floor.floor() as i64);
        let inside = along - self.near > 0.2 && self.far - along > 0.2 && up < self.high - 0.15;
        let dark = rgb(56, 50, 52);
        if BAY / wide >= 2.5 && STOREY / tall >= 2.5 && inside {
            if level == 0 {
                // A water gate every third bay.
                let gate = which.rem_euclid(3) == 1;
                let arch = 0.75 + 0.2 * (1.0 - ((column - 0.5) / 0.3).powi(2)).max(0.0).sqrt();
                return Some(if gate && (column - 0.5).abs() < 0.3 && row < arch {
                    rgb(40, 40, 44)
                } else {
                    wall
                });
            }
            let glass = (column - 0.5).abs() < 0.2 && (0.2..0.8).contains(&row);
            if self.gothic {
                // Pointed heads, white frames, and a balcony under the
                // windows of the first floor.
                let point = row < 0.62 || (column - 0.5).abs() < 0.2 * (1.0 - (row - 0.62) / 0.18);
                let frame = (column - 0.5).abs() < 0.27 && (0.14..0.86).contains(&row);
                if glass && point {
                    return Some(dark);
                }
                if level == 1 && (0.06..0.16).contains(&row) && (column - 0.5).abs() < 0.4 {
                    return Some(rgb(226, 222, 210));
                }
                if frame {
                    return Some(rgb(226, 220, 206));
                }
            } else {
                if glass {
                    return Some(dark);
                }
                let shutter =
                    (0.2..0.29).contains(&(column - 0.5).abs()) && (0.2..0.8).contains(&row);
                if shutter {
                    return Some(rgb(82, 110, 90));
                }
            }
            return Some(wall);
        }
        // Too far for windows to show: a hint of their rows.
        if STOREY / tall >= 1.5 && inside && level > 0 && (0.25..0.75).contains(&row) {
            let gap = BAY / wide < 1.5 || (column - 0.5).abs() < 0.25;
            if gap {
                return Some(mix(wall, dark, 0.3));
            }
        }
        Some(wall)
    }
}

/// One bank's palaces, seen along the canal.
struct Bank {
    /// -1 for the left bank, 1 for the right.
    side: f64,
    /// How many rows its waterline falls for each pixel out from where the
    /// banks meet.
    slope: f64,
    /// How much of the sun its fronts catch.
    sun: f32,
    /// From the nearest, in order down the canal to where the bank ends.
    palaces: Vec<Palace>,
}

fn palaces(from: f64, to: f64, salt: u64) -> Vec<Palace> {
    let mut list = Vec::new();
    let (mut along, mut i) = (from, 0);
    while along < to {
        let roll = |n: i64| hash(i, n, salt);
        let wide = 1.3 + 1.7 * roll(1);
        list.push(Palace {
            near: along,
            far: (along + wide).min(to),
            high: 1.35 + 0.75 * roll(2),
            tone: PLASTER[(roll(3) * PLASTER.len() as f64) as usize % PLASTER.len()],
            gothic: roll(4) < 0.4,
            salt: salt.wrapping_mul(31).wrapping_add(i as u64),
        });
        along += wide;
        i += 1;
    }
    list
}

#[derive(Clone, Copy, PartialEq)]
enum Craft {
    /// A varnished water taxi, seen from behind as it goes off down the
    /// canal, drawing a wake.
    Taxi,
    /// A water bus, side on.
    Vaporetto,
    /// A gondola, side on, its gondolier at the stern.
    Gondola,
}

/// A boat on the water, the middle of its waterline `x` pixels across on
/// the row `row`.
struct Boat {
    craft: Craft,
    x: f64,
    row: f64,
}

/// A mooring pole, its foot `x` pixels across on the row `row`: striped red
/// and white, or of plain wood.
struct Pole {
    x: f64,
    row: f64,
    striped: bool,
}

/// Everything in the view, laid out for a screen `width` cells across and
/// `rows` rows down, `horizon` rows of it above the water down the canal.
struct View {
    width: f64,
    pixels: f64,
    /// The pixel row at the eye's level, where the water meets the sky far
    /// down the canal.
    horizon: f64,
    clock: f64,
    /// Where the banks would meet, pixels across.
    vanish: f64,
    /// Pixels to an eye height, one eye height away.
    focal: f64,
    banks: [Bank; 2],
    salute: Salute,
    /// How far down the canal the church stands, in eye heights.
    salute_depth: f64,
    dogana: Dogana,
    boats: Vec<Boat>,
    poles: Vec<Pole>,
    /// Where the flag's staff leaves the nearest palace on the left, and
    /// pixels to an eye height there.
    flag: (f64, f64, f64),
}

/// The height of the church, in eye heights.
const SALUTE_HIGH: f64 = 8.5;

impl View {
    fn new(width: u16, rows: u16, horizon: u16, clock: f64) -> Self {
        let width = f64::from(width);
        let pixels = 2.0 * f64::from(rows);
        let horizon = (2.0 * f64::from(horizon)).clamp(2.0, pixels - 2.0);
        let water = pixels - horizon;
        let vanish = (width * 0.44).floor();
        let focal = width * 0.5;
        // The left bank's waterline leaves the screen at its foot near the
        // left edge, the right bank's at the right edge, a little higher.
        let left = water / (vanish - width * 0.03);
        let right = water * 0.75 / (width - vanish);
        // The left bank ends short of the canal's mouth; the right runs on.
        let depth = |slope: f64, out: f64| focal / (slope * out.max(0.5));
        let banks = [
            Bank {
                side: -1.0,
                slope: left,
                sun: 0.8,
                palaces: palaces(0.5 * depth(left, vanish), depth(left, width * 0.1), 61),
            },
            Bank {
                side: 1.0,
                slope: right,
                sun: 0.92,
                palaces: palaces(
                    0.5 * depth(right, width - vanish),
                    depth(right, width * 0.012),
                    62,
                ),
            },
        ];
        // The church stands across the mouth, as tall as the sky above it
        // allows: its foot lies `focal / depth` rows below the horizon and
        // it stands SALUTE_HIGH times that.
        let salute_depth = focal * (SALUTE_HIGH - 0.92) / (0.92 * horizon);
        let scale = focal / salute_depth;
        let foot = horizon + scale;
        let salute = Salute {
            middle: (vanish + width * 0.05).floor() + 0.5,
            foot,
            size: SALUTE_HIGH * scale,
        };
        let dogana = Dogana {
            middle: salute.middle + (SALUTE_REACH.0 - 0.14) * salute.size,
            foot,
            scale,
        };
        // Boats and poles stand on the water: `reach` eye heights out from
        // the middle of the canal, on the row `row`, where an eye height is
        // `row - horizon` pixels.
        let on_water = |reach: f64, row: f64| (vanish + reach * (row - horizon), row);
        let mut boats = Vec::new();
        for (craft, reach, down) in [
            (Craft::Taxi, -0.88 / left, horizon + water * 0.72),
            (Craft::Gondola, -0.3 / left, horizon * 1.42),
            (Craft::Vaporetto, 0.55 / right, horizon * 1.28),
        ] {
            let (x, row) = on_water(reach, down);
            boats.push(Boat { craft, x, row });
        }
        let mut poles = Vec::new();
        for (reach, near, striped) in [
            (0.86 / right, [0.62, 0.66, 0.7, 0.9, 0.95].as_slice(), true),
            (0.86 / right, [0.17, 0.185, 0.2].as_slice(), true),
            (-0.9 / left, [0.66, 0.72, 0.84].as_slice(), false),
            (-0.9 / left, [0.2, 0.22].as_slice(), false),
        ] {
            for &at in near {
                let (x, row) = on_water(reach, horizon + water * at);
                poles.push(Pole {
                    x: x.floor() + 0.5,
                    row,
                    striped,
                });
            }
        }
        // The flag hangs from the first floor of a near palace on the left.
        let flag_scale = water * 0.36;
        let flag = (
            vanish - flag_scale / left,
            horizon - 0.2 * flag_scale,
            flag_scale,
        );
        Self {
            width,
            pixels,
            horizon,
            clock,
            vanish,
            focal,
            banks,
            salute,
            salute_depth,
            dogana,
            boats,
            poles,
            flag,
        }
    }

    /// The bank whose fronts `x` pixels across face the canal, with how far
    /// out from where the banks meet it lies and how deep down the canal.
    fn bank(&self, x: f64) -> Option<(&Bank, f64, f64)> {
        let bank = &self.banks[usize::from(x >= self.vanish)];
        let out = (x - self.vanish) * bank.side;
        if out <= 0.0 {
            return None;
        }
        let depth = self.focal / (bank.slope * out);
        let last = bank.palaces.last().map_or(0.0, |palace| palace.far);
        (depth <= last).then_some((bank, out, depth))
    }

    /// The front of a palace at `x`, `row`, with its depth.
    fn front(&self, x: f64, row: f64) -> Option<(f64, Color)> {
        let (bank, out, depth) = self.bank(x)?;
        let tall = 1.0 / (bank.slope * out);
        let up = 1.0 + (self.horizon - row) * tall;
        if up < 0.0 {
            return None;
        }
        let wide = bank.slope * depth * depth / self.focal;
        let palace = bank
            .palaces
            .iter()
            .find(|palace| depth >= palace.near && depth < palace.far)?;
        let color = palace.at(depth, up, wide, tall)?;
        let sunned = mix(rgb(44, 42, 46), color, 0.3 + 0.7 * bank.sun);
        let far = smoothstep(2.0, 40.0, depth) * 0.55;
        Some((depth, mix(sunned, HAZE, far as f32)))
    }

    /// The sky at `x`, `row`: deep blue overhead paling to the water, with
    /// heaped clouds drifting east.
    fn sky(&self, x: f64, row: f64) -> Color {
        let t = (row / self.horizon).clamp(0.0, 1.0);
        let mut color = mix(ZENITH, HORIZON, t.powf(1.4) as f32);
        let span = self.width * 1.5;
        let size = self.horizon;
        for (cx, cy, reach) in [
            (0.1, 0.42, 0.22),
            (0.6, 0.3, 0.16),
            (0.88, 0.62, 0.14),
            (0.32, 0.78, 0.1),
            (0.42, 0.36, 0.18),
            (0.78, 0.44, 0.18),
            (0.98, 0.3, 0.14),
            (0.24, 0.28, 0.12),
        ] {
            let centre = (cx * self.width + self.clock * 0.02 + self.width * 0.25).rem_euclid(span)
                - self.width * 0.25;
            let (wide, base) = (reach * self.width, cy * size);
            if row > base + 1.0 || (x - centre).abs() > wide {
                continue;
            }
            // A heap of round billows on a flat base, soft at the edges.
            let mut nearest = f64::MAX;
            for (i, (dx, r)) in [
                (-0.4, 0.5),
                (-0.18, 0.75),
                (0.05, 1.0),
                (0.28, 0.7),
                (0.45, 0.45),
            ]
            .into_iter()
            .enumerate()
            {
                let radius =
                    (r * wide * 0.16).min(size * 0.3 * r) * (0.9 + 0.2 * hash(i as i64, 0, 71));
                let (bx, by) = (centre + dx * wide, base - radius * 0.55);
                nearest = nearest.min((x - bx).hypot(row - by) / radius.max(1.0));
            }
            let density = smoothstep(1.0, 0.75, nearest) * smoothstep(base + 0.8, base - 0.8, row);
            if density > 0.0 {
                let shade = smoothstep(base - size * 0.25, base, row);
                let cloud = mix(CLOUD, CLOUD_SHADE, (shade * 0.8) as f32);
                color = mix(color, cloud, (density * 0.95) as f32);
            }
        }
        color
    }

    /// Whatever stands above the water at `x`, `row`, or the sky; `None`
    /// on the water.
    fn above(&self, x: f64, row: f64) -> Option<Color> {
        let front = self.front(x, row);
        if front.is_none_or(|(depth, _)| depth > self.salute_depth) {
            if let Some(part) = self.salute.at(x, self.salute.foot - row) {
                return Some(mix(part.paint(), HAZE, 0.1));
            }
            if let Some(part) = self.dogana.at(x, self.dogana.foot - row) {
                return Some(mix(part.paint(), HAZE, 0.14));
            }
        }
        if let Some((_, color)) = front {
            return Some(color);
        }
        if row >= self.horizon {
            return None;
        }
        // The far shore across the lagoon, low and pale.
        let shore = 1.0 + 1.4 * hash((x / 3.0).floor() as i64, 0, 73);
        if self.horizon - row < shore && (x - self.vanish).abs() < self.width * 0.2 {
            return Some(mix(rgb(176, 168, 156), HAZE, 0.55));
        }
        Some(self.sky(x, row))
    }

    /// The row where what is mirrored in the water at `x`, `row` meets it:
    /// the nearest foot beyond that point of the water.
    fn waterline(&self, x: f64, row: f64) -> f64 {
        let mut line = self.horizon;
        let mut nearer = |foot: f64| {
            if foot < row && foot > line {
                line = foot;
            }
        };
        if let Some((bank, out, _)) = self.bank(x) {
            nearer(self.horizon + bank.slope * out);
        }
        if self.salute.covers(x) {
            nearer(self.salute.foot);
        }
        if self.dogana.covers(x) {
            nearer(self.dogana.foot);
        }
        line
    }

    /// The canal at `x`, `row`: green, with what stands beyond it mirrored
    /// faintly and a little broken, light sliding slowly over it, and the
    /// taxi's wake.
    fn water(&self, x: f64, row: f64) -> Color {
        let t = ((row - self.horizon) / (self.pixels - self.horizon)).clamp(0.0, 1.0);
        let base = if t < 0.3 {
            mix(WATER_FAR, WATER, (t / 0.3) as f32)
        } else {
            mix(WATER, WATER_NEAR, ((t - 0.3) / 0.7) as f32)
        };
        let near = (row - self.horizon).max(0.5);
        let wobble = (row * 1.3 + self.clock * 0.1).sin() * (0.2 + 0.03 * near).min(1.2);
        let mirror = 2.0 * self.waterline(x, row) - row;
        let reflected = self.above(x + wobble, mirror).unwrap_or(HORIZON);
        let mut color = mix(base, reflected, (0.3 * (1.0 - 0.5 * t)) as f32);
        let length = 1.5 + near * 0.08;
        let dash = ((x + self.clock * 0.15 * (1.0 + t)) / length).floor() as i64;
        let roll = hash(dash, row.floor() as i64, 51);
        if roll < 0.035 {
            color = mix(color, FOAM, 0.22);
        } else if roll < 0.07 {
            color = mix(color, WATER_NEAR, 0.25);
        }
        for boat in &self.boats {
            if let Some(foam) = self.wake(boat, x, row) {
                color = mix(color, FOAM, foam as f32);
            }
        }
        color
    }

    /// How much foam the boat's wake leaves at `x`, `row`: two lines
    /// spreading back from its stern, and the churn between them.
    fn wake(&self, boat: &Boat, x: f64, row: f64) -> Option<f64> {
        if boat.craft != Craft::Taxi || row <= boat.row {
            return None;
        }
        let (near, far) = (row - self.horizon, boat.row - self.horizon);
        let back = self.focal / far - self.focal / near;
        let apart = ((x - self.vanish) / near - (boat.x - self.vanish) / far).abs();
        let broken = 0.6 + 0.4 * hash(x.floor() as i64, row.floor() as i64, 81);
        let spread = 0.12 + 0.3 * back;
        if (apart - spread).abs() < 0.04 + 0.03 * back {
            return Some((0.75 * (1.0 - back / 3.0)).max(0.0) * broken);
        }
        (apart < spread - 0.04 && back < 1.2).then(|| 0.5 * (1.0 - back / 1.2) * broken)
    }

    /// A boat's colour at `x`, `row`, if it is there.
    fn craft(&self, boat: &Boat, x: f64, row: f64) -> Option<Color> {
        let scale = (boat.row - self.horizon).max(1.0);
        let (u, v) = ((x - boat.x) / scale, (boat.row - row) / scale);
        let least = 0.5 / scale;
        match boat.craft {
            Craft::Taxi => {
                if (-0.04..0.1).contains(&v) && u.abs() <= 0.12 {
                    return Some(if v > 0.075 {
                        rgb(196, 150, 100)
                    } else {
                        rgb(138, 82, 48)
                    });
                }
                if (0.1..0.18).contains(&v) && u.abs() <= 0.08 {
                    let window = (0.12..0.16).contains(&v) && u.abs() < 0.06;
                    return Some(if window {
                        rgb(64, 74, 84)
                    } else {
                        rgb(226, 220, 204)
                    });
                }
                let splash = (-0.04..0.0).contains(&v) && (0.12..0.17).contains(&u.abs());
                splash.then_some(FOAM)
            }
            Craft::Vaporetto => {
                if u.abs() > 1.5 || !(-0.03..0.45).contains(&v) {
                    return None;
                }
                // Its bow on the left, rounded off.
                if u < -1.3 && v > 0.1 + (-u - 1.3) * 0.8 {
                    return None;
                }
                if v < 0.08 {
                    return Some(rgb(70, 78, 90));
                }
                if v < 0.28 {
                    let window = (0.14..0.23).contains(&v)
                        && ((u + 1.5) / 0.25).rem_euclid(1.0) > 0.25
                        && u > -1.2
                        && u < 1.3;
                    return Some(if window {
                        rgb(58, 66, 78)
                    } else {
                        rgb(232, 230, 222)
                    });
                }
                if v < 0.32 && u.abs() < 1.35 {
                    return Some(rgb(206, 196, 170));
                }
                (u > -1.3 && u < -0.9).then_some(rgb(224, 222, 214))
            }
            Craft::Gondola => gondola(u, v, least).map(Part::paint),
        }
    }

    /// The flag of Venice, red with the golden lion, on a staff leaning out
    /// from a palace on the left, stirring.
    fn flag(&self, x: f64, row: f64) -> Option<Color> {
        let (root, top, scale) = self.flag;
        let (u, v) = ((x - root) / scale, (top - row) / scale);
        // The staff rises out over the water.
        if (0.0..0.55).contains(&u) && (v - u * 0.45).abs() < (0.6 / scale).max(0.02) {
            return Some(rgb(96, 84, 70));
        }
        if !(0.2..0.52).contains(&u) {
            return None;
        }
        let along = (u - 0.2) / 0.32;
        let hang = u * 0.45;
        let length = 0.42 * (1.0 + 0.06 * (along * 5.0 - self.clock * 0.9).sin());
        let down = hang - v;
        if !(0.0..length).contains(&down) {
            return None;
        }
        let fall = down / length;
        let lion = (along - 0.5).hypot((fall - 0.45) * 0.8) < 0.18;
        let fold = 0.88 + 0.12 * (along * 7.0 - self.clock * 1.1).sin();
        let red = mix(rgb(70, 30, 28), rgb(160, 60, 50), fold as f32);
        Some(if lion {
            mix(red, rgb(222, 178, 86), 0.85)
        } else {
            red
        })
    }

    /// The colour of the pixel `x` across and `row` down: the nearest
    /// thing there, in the day's soft light.
    fn pixel(&self, x: f64, row: f64) -> Color {
        mix(mix(self.scene(x, row), VEIL, 0.14), rgb(0, 0, 0), 0.06)
    }

    /// The nearest thing at the pixel `x` across and `row` down, before the
    /// day's light falls on it.
    fn scene(&self, x: f64, row: f64) -> Color {
        let (x, row) = (x + 0.5, row + 0.5);
        for boat in &self.boats {
            if let Some(color) = self.craft(boat, x, row) {
                return color;
            }
        }
        for pole in &self.poles {
            let scale = (pole.row - self.horizon).max(1.0);
            let (dx, up) = (x - pole.x, (pole.row - row) / scale);
            if dx.abs() <= (0.035 * scale).max(0.5) && (0.0..0.5).contains(&up) {
                let band = (up / 0.07).floor() as i64;
                return if up > 0.45 {
                    rgb(44, 58, 96)
                } else if pole.striped {
                    if band % 2 == 0 {
                        rgb(178, 62, 54)
                    } else {
                        rgb(232, 228, 220)
                    }
                } else {
                    rgb(120, 96, 74)
                };
            }
        }
        if let Some(color) = self.flag(x, row) {
            return color;
        }
        self.above(x, row).unwrap_or_else(|| self.water(x, row))
    }
}

/// The gondola and its gondolier, `u` eye heights along from its middle
/// and `v` up from the water, `least` being half a pixel: long and black,
/// its ends curving up, the iron at its prow on the left, the gondolier
/// standing at the stern with the oar.
fn gondola(u: f64, v: f64, least: f64) -> Option<Part> {
    if u.abs() > 0.82 {
        return None;
    }
    let lift = (u.abs() - 0.5).max(0.0);
    let (bottom, top) = (-0.02 + 0.5 * lift * lift, 0.05 + 1.0 * lift * lift);
    if v >= bottom && v <= top.max(bottom + least * 2.0) {
        return Some(Part::Lacquer);
    }
    if u < -0.7 && (u + 0.76).abs() < 0.03_f64.max(least) && v > top && v < top + 0.1 {
        return Some(Part::Iron);
    }
    // The gondolier: straw hat, face, striped shirt, dark legs.
    let body = (u - 0.52).abs() <= 0.03_f64.max(least);
    if body && v > top {
        if v > 0.42 {
            return (v < 0.45).then_some(Part::Straw);
        }
        if v > 0.37 {
            return Some(Part::Skin);
        }
        if v > 0.2 {
            return Some(Part::Shirt(((v / 0.03).floor() as i64) % 2 == 0));
        }
        return Some(Part::Shirt(false));
    }
    // The oar, from the gondolier's hands down into the water astern.
    let (ax, ay, bx, by) = (0.5, 0.3, 0.76, -0.02);
    let (dx, dy) = (bx - ax, by - ay);
    let along = ((u - ax) * dx + (v - ay) * dy) / (dx * dx + dy * dy);
    let off = ((u - ax) * dy - (v - ay) * dx).abs() / dx.hypot(dy);
    ((0.0..=1.0).contains(&along) && off < 0.012_f64.max(least)).then_some(Part::Oar)
}

/// Paints the view down the canal over the whole of `area`, `horizon` rows
/// of it above the water far off, in its own colours.
pub fn panorama(frame: &mut Frame, area: Rect, horizon: u16, clock: f64) {
    if area.width < 24 || area.height < 6 {
        return;
    }
    let view = View::new(area.width, area.height, horizon.min(area.height - 1), clock);
    let buf = frame.buffer_mut();
    for y in 0..area.height {
        for x in 0..area.width {
            let (column, row) = (f64::from(x), 2.0 * f64::from(y));
            let (top, bottom) = (view.pixel(column, row), view.pixel(column, row + 1.0));
            let cell = &mut buf[(area.x + x, area.y + y)];
            cell.set_style(ratatui::style::Style::reset());
            if top == bottom {
                cell.set_symbol(" ").set_bg(bottom);
            } else {
                cell.set_symbol("▀").set_fg(top).set_bg(bottom);
            }
        }
    }
    theme::keep_painted(buf, area);
}

/// Faint lines behind the page: the Salute on the right and a gondola on
/// the left, standing on a line of water along the foot, each drawn as its
/// outline in Braille dots.
pub fn draw(frame: &mut Frame, area: Rect, _clock: f64) {
    if area.width < 24 || area.height < 8 {
        return;
    }
    let (wide, high) = (2.0 * f64::from(area.width), 4.0 * f64::from(area.height));
    let water = high - 3.0;
    let size = (high * 0.5).min(wide * 0.36);
    let salute = Salute {
        middle: (wide - size * SALUTE_REACH.1 - 4.0).floor() + 0.5,
        foot: water,
        size,
    };
    let mut canvas = Braille::new(area);
    let faint = |part: Option<Part>| {
        part.map(|part| {
            let thin = !matches!(part, Part::Stone(_) | Part::Lead(_) | Part::Opening);
            (part.faint(), thin)
        })
    };
    canvas.outline(
        (
            salute.middle + SALUTE_REACH.0 * size - 1.0,
            water - size - 1.0,
        ),
        (salute.middle + SALUTE_REACH.1 * size + 1.0, water),
        |x, y| faint(salute.at(f64::from(x) + 0.5, water - f64::from(y) - 0.5)),
    );
    let scale = (wide * 0.14).max(30.0).min(high * 0.5);
    let middle = wide * 0.08 + 0.82 * scale;
    canvas.outline(
        (middle - scale, water - scale * 0.5),
        (middle + scale, water + scale * 0.1),
        |x, y| {
            let (u, v) = (
                (f64::from(x) + 0.5 - middle) / scale,
                (water - f64::from(y) - 0.5) / scale,
            );
            faint(gondola(u, v, 0.5 / scale))
        },
    );
    // The water: a broken line of dots along the foot.
    let line = mix(NAVE, SEA, 0.3);
    let y = water.ceil() as i32 + 1;
    for x in 0..wide as i32 {
        if hash(i64::from(x / 3), 0, 91) < 0.55 {
            canvas.dot(x, y, line);
        }
    }
    canvas.render(frame.buffer_mut());
}
