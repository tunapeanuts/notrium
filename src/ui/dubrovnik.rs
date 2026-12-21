//! Dubrovnik behind the page, for the Dubrovnik theme. The home screen
//! looks down on the old town from the hillside to the east on a clear
//! summer afternoon: the town on its rock with the deep blue Adriatic
//! beyond it and on the left, red roofs packed inside pale walls, the
//! cathedral's dome and the bell towers among them, St John's fortress and
//! its round tower over the mouth of the old harbour, boats moored inside
//! the breakwater and the water turquoise over the shallows, the fortress
//! of Lovrijenac on its cliff at the far end with Minčeta beside it, the
//! walls running up the hill on the right past the houses of Ploče, and
//! pines and cypresses on the slope below. The page has Minčeta on its wall
//! on the right and a yacht on the left, in faint lines.
//!
//! The view is laid out as a picture twice as wide as it is tall, `a`
//! across it from 0 at the left to 1 at the right and `b` down it from 0 at
//! the top to 1 at the foot, scaled so that the harbour's quay falls just
//! above the lists. Like Venice's, it is laid half a cell at a time in its
//! own colours, which the palette leaves as they are. Nothing blinks: the
//! glints slide slowly over the water and the flag stirs.

use std::f64::consts::PI;

use ratatui::{Frame, layout::Rect, style::Color};

use super::braille::Braille;
use crate::{
    graph::Architecture,
    theme::{self, GRANITE, IVORY, NAVE, SLATE, Theme, mix},
};

/// Everything this theme brings: its name, the mark beside it, the
/// colours the screens take on, the buildings the Graph raises, the
/// scene on the Home screen and the faint lines behind the page.
pub const THEME: Theme = Theme {
    name: "dubrovnik",
    mark: MARK,
    palette: &PALETTE,
    architecture: Architecture::European,
    panorama: &panorama,
    page: &draw,
};

/// The mark beside the name: Dubrovnik in Braille dots, the round Minčeta
/// tower with its turret, high on the town walls, which run on
/// crenellated to the right.
const MARK: [&str; 4] = [
    "..#.#.......",
    "..###.......",
    ".#####.#.#..",
    "############",
];

/// The stone palette as Dubrovnik has it: a dark ground with the deep blue
/// of the Adriatic in it, terracotta for the accents, the low sun for gold,
/// the sea's blue, the turquoise over its rocks and the red of the roofs.
const PALETTE: [(Color, Color); 13] = [
    (theme::SHADOW, Color::Rgb(12, 18, 26)),
    (theme::NAVE, Color::Rgb(17, 25, 35)),
    (theme::APSE, Color::Rgb(29, 41, 55)),
    (theme::MORTAR, Color::Rgb(68, 82, 98)),
    (theme::GRANITE, Color::Rgb(160, 158, 150)),
    (theme::IVORY, Color::Rgb(240, 232, 216)),
    (theme::TAWNY, Color::Rgb(220, 150, 106)),
    (theme::GOLD, Color::Rgb(236, 190, 102)),
    (theme::SLATE, Color::Rgb(98, 148, 200)),
    (theme::SEA, Color::Rgb(84, 170, 172)),
    (theme::SAND, Color::Rgb(222, 192, 146)),
    (theme::RUST, Color::Rgb(198, 90, 62)),
    (theme::RUBRIC, Color::Rgb(214, 116, 84)),
];

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

/// The open Adriatic, blue far out and deeper below, and the water over
/// the shallows, turquoise, bright where it is shallowest, and dark where
/// weed grows on the bottom.
const DEEP_FAR: Color = rgb(26, 84, 166);
const DEEP: Color = rgb(12, 44, 112);
const SHALLOW: Color = rgb(34, 156, 178);
const BRIGHT: Color = rgb(84, 200, 196);
const WEED: Color = rgb(22, 82, 108);
const FOAM: Color = rgb(244, 244, 236);
/// The light of the afternoon over everything, which holds the whites
/// down a little.
const VEIL: Color = rgb(150, 142, 132);
/// Pines and holm oaks, in shade and in the sun.
const PINE: (Color, Color) = (rgb(22, 46, 30), rgb(104, 132, 58));
/// Roof tiles, old and new.
const TILES: [Color; 5] = [
    rgb(232, 120, 58),
    rgb(240, 140, 72),
    rgb(216, 104, 52),
    rgb(244, 154, 88),
    rgb(206, 116, 72),
];
/// The fronts of the houses: limestone and pale plaster.
const FRONTS: [Color; 4] = [
    rgb(236, 222, 196),
    rgb(224, 208, 178),
    rgb(240, 232, 214),
    rgb(214, 196, 168),
];

/// What stands at a point of Minčeta or the yacht behind the page.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    /// Limestone, with how much sun falls on it, from 0 to 1.
    Stone(f64),
    /// A window, a door or an embrasure, in shade.
    Opening,
    /// A mast.
    Pole,
    /// A sail, with how much sun it catches.
    Sail(f64),
    /// A white hull.
    Hull,
}

impl Part {
    /// Its colour in the faint lines behind the page.
    fn faint(self) -> Color {
        match self {
            Part::Stone(_) | Part::Opening => mix(NAVE, IVORY, 0.22),
            Part::Pole | Part::Sail(_) | Part::Hull => mix(NAVE, GRANITE, 0.24),
        }
    }
}

/// Limestone with `light` of the sun on it, from 0 to 1.
fn stone(light: f64) -> Color {
    mix(
        rgb(124, 118, 114),
        rgb(246, 236, 216),
        light.clamp(0.0, 1.0) as f32,
    )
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

/// A number from 0 to 1 that wanders smoothly along `x`.
fn noise(x: f64, salt: u64) -> f64 {
    let cell = x.floor();
    let (a, b) = (hash(cell as i64, 0, salt), hash(cell as i64 + 1, 0, salt));
    a + (b - a) * smoothstep(0.0, 1.0, x - cell)
}

/// A number from 0 to 1 that wanders smoothly over `x`, `y`.
fn noise2(x: f64, y: f64, salt: u64) -> f64 {
    let (cx, cy) = (x.floor(), y.floor());
    let (tx, ty) = (smoothstep(0.0, 1.0, x - cx), smoothstep(0.0, 1.0, y - cy));
    let at = |dx: i64, dy: i64| hash(cx as i64 + dx, cy as i64 + dy, salt);
    let upper = at(0, 0) + (at(1, 0) - at(0, 0)) * tx;
    let lower = at(0, 1) + (at(1, 1) - at(0, 1)) * tx;
    upper + (lower - upper) * ty
}

/// Whether `p` lies in the triangle `a`, `b`, `c`.
fn triangle(p: (f64, f64), a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> bool {
    let side = |(x0, y0): (f64, f64), (x1, y1): (f64, f64)| {
        (x1 - x0) * (p.1 - y0) - (y1 - y0) * (p.0 - x0)
    };
    let (d0, d1, d2) = (side(a, b), side(b, c), side(c, a));
    !((d0 < 0.0 || d1 < 0.0 || d2 < 0.0) && (d0 > 0.0 || d1 > 0.0 || d2 > 0.0))
}

/// Whether `p` lies inside the polygon `points`.
fn inside(points: &[(f64, f64)], p: (f64, f64)) -> bool {
    let mut within = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let ((xi, yi), (xj, yj)) = (points[i], points[j]);
        if (yi > p.1) != (yj > p.1) && p.0 < (xj - xi) * (p.1 - yi) / (yj - yi) + xi {
            within = !within;
        }
        j = i;
    }
    within
}

/// How far `p` lies from the segment `from`–`to`, and how far along it it
/// falls, from 0 to 1.
fn segment(p: (f64, f64), from: (f64, f64), to: (f64, f64)) -> (f64, f64) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((p.0 - from.0) * dx + (p.1 - from.1) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((p.0 - from.0 - t * dx).hypot(p.1 - from.1 - t * dy), t)
}

/// The height of a profile of `(across, down)` points at `x`, joined
/// straight, level beyond its ends.
fn profile(points: &[(f64, f64)], x: f64) -> f64 {
    let (first, last) = (points[0], points[points.len() - 1]);
    if x <= first.0 {
        return first.1;
    }
    if x >= last.0 {
        return last.1;
    }
    points
        .windows(2)
        .find(|pair| x >= pair[0].0 && x <= pair[1].0)
        .map_or(last.1, |pair| {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            y0 + (y1 - y0) * (x - x0) / (x1 - x0)
        })
}

/// How much of the sun from the west falls on a round tower `across` its
/// width, from -1 on the left to 1 on the right.
fn rounded(across: f64) -> f64 {
    (0.62 - 0.45 * across).clamp(0.08, 1.0)
}

/// Whether a round parapet has a merlon `across` its width, with `teeth`
/// of them from one side to the other.
fn merlon(across: f64, teeth: f64) -> bool {
    (across.clamp(-1.0, 1.0).asin() / PI * teeth + 0.5).rem_euclid(1.0) < 0.55
}

/// The Minčeta tower, `u` across from its middle and `v` up from where it
/// rises off the walls, in its heights, `least` being half a pixel: a great
/// round tower, a crenellated parapet standing out on corbels at its top,
/// and a slender round turret above with a crown of its own.
fn mincheta(u: f64, v: f64, least: f64) -> Option<Part> {
    if !(0.0..=1.0).contains(&v) {
        return None;
    }
    let across = |half: f64| {
        let half = half.max(least);
        (u.abs() <= half).then(|| u / half)
    };
    // Crenels only where they are at least a pixel apart.
    let crenels = least < 0.025;
    if v > 0.76 {
        let crown = v > 0.93;
        let across = across(if crown { 0.17 } else { 0.15 })?;
        if crown && v > 0.97 && crenels && !merlon(across, 5.0) {
            return None;
        }
        return Some(Part::Stone(
            rounded(across) * if crown { 1.0 } else { 0.92 },
        ));
    }
    if v > 0.62 {
        let across = across(0.37)?;
        if v > 0.72 && crenels && !merlon(across, 9.0) {
            return None;
        }
        // The corbels throw a shadow under the parapet.
        let corbel = v < 0.66;
        return Some(Part::Stone(
            rounded(across) * if corbel { 0.66 } else { 1.0 },
        ));
    }
    let across = across(0.36 - 0.03 * v / 0.62)?;
    let slit =
        least < 0.012 && across.abs() < 0.08 && ((v - 0.3).abs() < 0.035 || (v - 0.5).abs() < 0.03);
    if slit {
        return Some(Part::Opening);
    }
    Some(Part::Stone(rounded(across) * (0.86 + 0.14 * v / 0.62)))
}

/// A yacht, `u` along from its middle and `v` up from the water in its
/// heights to the masthead, `least` being half a pixel: a low white hull
/// with its bow on the right, a mainsail and a jib.
fn yacht(u: f64, v: f64, least: f64) -> Option<Part> {
    if u.abs() > 0.56 || !(-0.03..=1.0).contains(&v) {
        return None;
    }
    let bow = 0.38 + (v + 0.03) / 0.1 * 0.14;
    if (-0.03..=0.07).contains(&v) && u >= -0.45 && u <= bow {
        return Some(if v < 0.0 { Part::Opening } else { Part::Hull });
    }
    if v > 0.07 && v <= 0.115 && (-0.22..=0.05 - (v - 0.07)).contains(&u) {
        let window = least < 0.01 && (0.085..0.1).contains(&v) && u > -0.18;
        return Some(if window { Part::Opening } else { Part::Hull });
    }
    if u.abs() <= 0.008_f64.max(least) && v > 0.07 && v < 0.98 {
        return Some(Part::Pole);
    }
    if (0.14..0.95).contains(&v) && u < 0.0 && u > -0.42 * (1.0 - (v - 0.14) / 0.81) {
        return Some(Part::Sail(0.85));
    }
    triangle((u, v), (0.012, 0.86), (0.48, 0.1), (0.04, 0.12)).then_some(Part::Sail(0.55))
}

/// How many times wider than it is tall the picture is.
const ASPECT: f64 = 1.98;
/// How far down the picture the lists begin: the harbour's quay lies just
/// above them.
const LISTS: f64 = 0.58;

/// The old town's outline: from the foot of St John's fortress at the
/// harbour mouth up the sea walls to the west end, past Minčeta and down
/// the north walls to Revelin, and back along the quay.
const TOWN: [(f64, f64); 27] = [
    (0.175, 0.45),
    (0.175, 0.4),
    (0.19, 0.33),
    (0.215, 0.27),
    (0.245, 0.215),
    (0.285, 0.17),
    (0.33, 0.145),
    (0.4, 0.13),
    (0.48, 0.12),
    (0.55, 0.13),
    (0.6, 0.155),
    (0.632, 0.215),
    (0.72, 0.212),
    (0.775, 0.17),
    (0.82, 0.22),
    (0.86, 0.32),
    (0.87, 0.42),
    (0.84, 0.5),
    (0.75, 0.52),
    (0.7, 0.5),
    (0.62, 0.48),
    (0.5, 0.465),
    (0.4, 0.47),
    (0.39, 0.553),
    (0.31, 0.553),
    (0.25, 0.525),
    (0.21, 0.485),
];

/// What runs along each edge of the outline, from the vertex of the same
/// number to the next.
fn rampart(edge: usize) -> Rampart {
    match edge {
        0..10 | 23.. => Rampart::Sea,
        10..16 => Rampart::Hill,
        _ => Rampart::Quay,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Rampart {
    /// The pale walls standing in the sea.
    Sea,
    /// The grey walls up the hill on the north side.
    Hill,
    /// The quay along the harbour.
    Quay,
}

/// The top of the trees on the slope below, across the picture.
const CANOPY: [(f64, f64); 15] = [
    (0.47, 1.1),
    (0.5, 0.98),
    (0.53, 0.9),
    (0.56, 0.94),
    (0.6, 0.9),
    (0.62, 0.86),
    (0.66, 0.84),
    (0.7, 0.8),
    (0.73, 0.74),
    (0.77, 0.7),
    (0.8, 0.68),
    (0.84, 0.69),
    (0.88, 0.65),
    (0.93, 0.64),
    (1.0, 0.62),
];
/// Cypresses standing up out of the trees, and how high they reach.
const CYPRESSES: [(f64, f64); 4] = [(0.545, 0.79), (0.64, 0.78), (0.672, 0.75), (0.705, 0.72)];

/// Boats out on the water, as where they are, half their length across
/// the picture, and whether they are the yellow water taxis.
const BOATS: [(f64, f64, f64, bool); 7] = [
    (0.085, 0.171, 0.009, false),
    (0.335, 0.591, 0.018, false),
    (0.4, 0.607, 0.006, true),
    (0.404, 0.655, 0.006, true),
    (0.428, 0.686, 0.012, false),
    (0.456, 0.736, 0.007, false),
    (0.9, 0.022, 0.008, false),
];
/// A wake: where it starts, which way it runs, and how far across the
/// picture.
type Wake = ((f64, f64), (f64, f64), f64);
/// The wakes the boats draw.
const WAKES: [Wake; 3] = [
    ((0.094, 0.172), (1.0, 0.03), 0.16),
    ((0.354, 0.588), (0.9, -0.4), 0.07),
    ((0.891, 0.023), (-1.0, 0.04), 0.09),
];

/// Everything in the view, laid out for a screen `width` cells across
/// with the lists beginning a little below `horizon` rows down.
struct View {
    /// Pixels to the picture's height and to its width, and where its left
    /// edge is.
    tall: f64,
    wide: f64,
    left: f64,
    clock: f64,
    /// The town's outline, in pixels.
    town: Vec<(f64, f64)>,
}

impl View {
    fn new(width: u16, horizon: u16, clock: f64) -> Self {
        let width = f64::from(width);
        // The home screen sets its lists 17/11 of `horizon` down.
        let lists = 2.0 * f64::from(horizon) * 17.0 / 11.0;
        let tall = (lists / LISTS).min(width * 1.08 / ASPECT).max(8.0);
        let wide = tall * ASPECT;
        let left = (width - wide) / 2.0;
        let town = TOWN
            .iter()
            .map(|&(a, b)| (left + a * wide, b * tall))
            .collect();
        Self {
            tall,
            wide,
            left,
            clock,
            town,
        }
    }

    /// A point of the picture, in pixels.
    fn point(&self, (a, b): (f64, f64)) -> (f64, f64) {
        (self.left + a * self.wide, b * self.tall)
    }

    /// The colour of the pixel `x` across and `row` down, in the afternoon
    /// light.
    fn pixel(&self, x: f64, row: f64) -> Color {
        mix(
            mix(self.scene(x + 0.5, row + 0.5), VEIL, 0.08),
            rgb(0, 0, 0),
            0.06,
        )
    }

    /// The nearest thing at `x`, `y` in pixels.
    fn scene(&self, x: f64, y: f64) -> Color {
        let (a, b) = ((x - self.left) / self.wide, y / self.tall);
        let town = inside(&self.town, (x, y));
        self.trees(a, b, x, y)
            .or_else(|| self.lazareti(a, b, x, y))
            .or_else(|| self.ploce(a, b, x, y, town))
            .or_else(|| self.piers(x, y))
            .or_else(|| self.boats(a, b, x, y))
            .or_else(|| self.landmark(a, b, x, y))
            .or_else(|| town.then(|| self.town(x, y)))
            .or_else(|| self.lovrijenac(a, b, x, y))
            .or_else(|| self.hill(a, b, x, y))
            .unwrap_or_else(|| self.sea(a, b, x, y))
    }

    /// Roofs on a grid of plots, the fronts of some of the houses below
    /// them, lanes in shade between them, and trees in the plots left empty,
    /// `built` of them being houses.
    fn houses(&self, x: f64, y: f64, built: f64, salt: u64) -> Color {
        let high = (0.028 * self.tall).max(2.0);
        let wide = (0.018 * self.wide).max(2.5);
        let gy = (y / high).floor();
        let shift = hash(gy as i64, 0, salt) * wide;
        let gx = ((x + shift) / wide).floor();
        let (fx, fy) = (((x + shift) / wide).fract(), (y / high).fract());
        let roll = hash(gx as i64, gy as i64, salt + 1);
        if roll >= built {
            let leaf = noise2(x / 1.8, y / 1.8, salt + 2);
            return mix(PINE.0, PINE.1, (0.25 + 0.5 * leaf) as f32);
        }
        // The lanes between the houses, in shade.
        if fx > 0.8 && hash(gx as i64, gy as i64, salt + 5) < 0.35 {
            return rgb(118, 76, 58);
        }
        let tile = TILES[(roll * 97.0) as usize % TILES.len()];
        let front = roll < built * 0.45 && fy >= 0.62;
        if !front {
            // The roof, its western slope in the sun.
            let lit = if fx < 0.5 { 0.92 } else { 0.74 };
            let grain = 0.12 * hash(x.floor() as i64, y.floor() as i64, salt + 3);
            return mix(rgb(110, 46, 30), tile, (lit + grain - 0.06) as f32);
        }
        let window = high >= 3.0 && (0.3..0.6).contains(&fx);
        if window {
            rgb(84, 74, 70)
        } else {
            FRONTS[(roll * 31.0) as usize % FRONTS.len()]
        }
    }

    /// Pines and cypresses on the slope below, nearest of all, filling the
    /// foot of the picture on the right.
    fn trees(&self, a: f64, b: f64, x: f64, y: f64) -> Option<Color> {
        if a < 0.47 {
            return None;
        }
        for &(at, peak) in &CYPRESSES {
            let base = profile(&CANOPY, at);
            if b > peak && b < base + 0.03 {
                let t = ((b - peak) / (base - peak)).clamp(0.0, 1.0);
                let half = (0.007 * t.sqrt()).max(0.5 / self.wide);
                if (a - at).abs() <= half {
                    let lit = if a < at { 0.35 } else { 0.1 };
                    return Some(mix(PINE.0, PINE.1, lit));
                }
            }
        }
        // Each crown rounds the top of the trees.
        let crown = (a * 34.0).rem_euclid(1.0);
        let round = (1.0 - (2.0 * crown - 1.0).powi(2)).max(0.0).sqrt();
        let top = profile(&CANOPY, a) - 0.022 * round * (0.5 + noise(a * 34.0, 61));
        if b < top {
            return None;
        }
        let clump = noise2(x / 5.0, y / 4.0, 63);
        let leaf = noise2(x / 1.6, y / 1.6, 62);
        let lit = smoothstep(0.08, 0.0, b - top);
        let light = (0.05 + 0.4 * clump + 0.3 * leaf + 0.25 * lit).clamp(0.0, 1.0);
        Some(mix(PINE.0, PINE.1, light as f32))
    }

    /// The Lazareti, the old quarantine houses, in a long low row along the
    /// shore below the walls: red roofs at the near end and flat ones
    /// beyond, a pale parapet on the harbour side.
    fn lazareti(&self, a: f64, b: f64, x: f64, y: f64) -> Option<Color> {
        if !(0.55..0.78).contains(&a) || !(0.57..0.84).contains(&b) {
            return None;
        }
        let (from, to) = (self.point((0.578, 0.775)), self.point((0.752, 0.612)));
        let (distance, along) = segment((x, y), from, to);
        let thick = (0.03 * self.tall).max(1.5);
        if distance > thick || along <= 0.0 || along >= 1.0 {
            return None;
        }
        let line = from.1 + (x - from.0) / (to.0 - from.0) * (to.1 - from.1);
        if y < line && distance > thick - 1.0 {
            return Some(stone(0.95));
        }
        if along < 0.42 {
            let grain = 0.12 * hash(x.floor() as i64, y.floor() as i64, 64);
            return Some(mix(rgb(110, 46, 30), TILES[1], (0.8 + grain) as f32));
        }
        let court = (along * 9.0).rem_euclid(1.0) < 0.12;
        Some(if court {
            rgb(150, 138, 120)
        } else {
            rgb(210, 196, 170)
        })
    }

    /// Ploče on the right: Revelin's bastion over the harbour, the walls
    /// running up the hill, a hotel, and houses with red roofs among trees.
    fn ploce(&self, a: f64, b: f64, x: f64, y: f64, town: bool) -> Option<Color> {
        if a < 0.76 {
            return None;
        }
        if (0.79..0.875).contains(&a) && (0.395..0.5).contains(&b) {
            return Some(if b < 0.418 {
                rgb(172, 164, 148)
            } else {
                stone(if a < 0.8 { 0.95 } else { 0.72 })
            });
        }
        let (from, to) = (self.point((0.83, 0.375)), self.point((1.1, 0.19)));
        let (distance, along) = segment((x, y), from, to);
        let thick = (0.016 * self.tall).max(1.0);
        let tower = (along * 7.0).rem_euclid(1.0) < 0.22;
        if along > 0.0 && along < 1.0 && distance < thick * if tower { 1.4 } else { 1.0 } {
            let line = from.1 + (x - from.0) / (to.0 - from.0) * (to.1 - from.1);
            return Some(if y < line - thick * 0.4 {
                rgb(196, 190, 176)
            } else {
                stone(0.72)
            });
        }
        if town || !(0.15..0.72).contains(&b) {
            return None;
        }
        if (0.82..0.93).contains(&a) && (0.53..0.61).contains(&b) {
            if b < 0.555 {
                return Some(mix(rgb(110, 46, 30), TILES[0], 0.85));
            }
            let window = (x.floor() as i64) % 2 == 0 && (y.floor() as i64) % 2 == 0;
            return Some(if window { rgb(110, 100, 92) } else { FRONTS[2] });
        }
        Some(self.houses(x, y, 0.55, 71))
    }

    /// The breakwater across the harbour, and the pier running out from
    /// St John's fortress.
    fn piers(&self, x: f64, y: f64) -> Option<Color> {
        for (from, to, thick) in [
            ((0.44, 0.577), (0.618, 0.628), 0.012),
            ((0.212, 0.6), (0.3, 0.548), 0.007),
        ] {
            let (from, to) = (self.point(from), self.point(to));
            let (distance, along) = segment((x, y), from, to);
            let thick = (thick * self.tall).max(0.7);
            if distance < thick && along > 0.0 && along < 1.0 {
                let line = from.1 + (x - from.0) / (to.0 - from.0) * (to.1 - from.1);
                return Some(if y < line { stone(0.8) } else { stone(0.45) });
            }
        }
        None
    }

    /// The boats: rows of them moored inside the breakwater, and others
    /// out on the water.
    fn boats(&self, a: f64, b: f64, x: f64, y: f64) -> Option<Color> {
        for &(at, down, half, taxi) in &BOATS {
            let (dx, dy) = ((a - at) * self.wide, (b - down) * self.tall);
            let (long, high) = ((half * self.wide).max(0.8), (0.006 * self.tall).max(0.6));
            if dx.abs() <= long && dy.abs() <= high {
                return Some(match (taxi, dy > 0.0 && high > 1.0) {
                    (true, _) => rgb(232, 200, 64),
                    (false, true) => rgb(150, 156, 166),
                    (false, false) => FOAM,
                });
            }
        }
        if !(0.47..0.735).contains(&a) {
            return None;
        }
        let breakwater = 0.577 + (a - 0.44) / 0.178 * 0.051 - 0.014;
        for (k, row) in [0.495, 0.52, 0.545, 0.57, 0.595].into_iter().enumerate() {
            if row > breakwater || a < 0.47 + 0.02 * k as f64 {
                continue;
            }
            if (y - row * self.tall).abs() < 0.55 {
                let roll = hash((x / 1.7).floor() as i64, k as i64, 66);
                if roll < 0.55 {
                    return Some(if roll < 0.08 { rgb(70, 110, 168) } else { FOAM });
                }
            }
        }
        None
    }

    /// The great buildings of the town and its towers: St John's fortress
    /// and its round tower, the Jesuits' church on its hill, the cathedral's
    /// dome, the Rector's palace, St Blaise's dome, the clock tower and the
    /// bell towers, and Minčeta, round, at the top of the walls.
    fn landmark(&self, a: f64, b: f64, x: f64, y: f64) -> Option<Color> {
        if !(0.17..0.84).contains(&a) || !(0.1..0.56).contains(&b) {
            return None;
        }
        let least = 0.5 / self.wide;
        // A round tower, `half` wide, from `top` down to `foot`, its top a
        // ring round a darker floor.
        let round = |middle: f64, half: f64, top: f64, foot: f64| {
            let across = (a - middle) / half.max(least);
            if across.abs() > 1.0 || b > foot {
                return None;
            }
            let rim = (0.36 * half * ASPECT) * (1.0 - across * across).sqrt();
            if b < top - rim {
                return None;
            }
            if b < top + rim {
                let inner = ((b - top) / rim.max(1e-6)).powi(2) + across * across < 0.5;
                return Some(if inner {
                    rgb(150, 144, 136)
                } else {
                    stone(0.9)
                });
            }
            let corbels = (b - top - rim) * self.tall < 1.0 && half * self.wide > 6.0;
            Some(stone(rounded(across) * if corbels { 0.7 } else { 1.0 }))
        };
        // A block seen from above and the side: its top, then its front.
        let block = |(left, right): (f64, f64), (top, roof, foot): (f64, f64, f64), tiled: bool| {
            // Fortresses have bare walls; churches and palaces, windows.
            if !(left..right).contains(&a) || !(top..foot).contains(&b) {
                return None;
            }
            if b < roof {
                return Some(if tiled {
                    mix(rgb(110, 46, 30), TILES[2], 0.8)
                } else {
                    rgb(176, 168, 152)
                });
            }
            let window = (x.floor() as i64) % 3 == 1 && (y.floor() as i64) % 2 == 0;
            if tiled && window && (right - left) * self.wide > 8.0 {
                return Some(rgb(96, 88, 82));
            }
            if !tiled && (b - roof) * self.tall < 1.0 && (x.floor() as i64) % 2 == 0 {
                return Some(stone(0.5));
            }
            let course = 0.08 * (hash(x.floor() as i64 / 2, y.floor() as i64, 69) - 0.5);
            let side = if a < left + 0.006 { 0.95 } else { 0.76 };
            let foot = 0.12 * ((b - roof) / (foot - roof));
            Some(stone(side + course - foot))
        };
        // A dome, `radius` across the picture.
        let dome = |middle: (f64, f64), radius: f64| {
            let (dx, dy) = ((a - middle.0) * self.wide, (b - middle.1) * self.tall);
            let r = (radius * self.wide).max(0.8);
            (dx.hypot(dy) <= r).then(|| {
                mix(
                    rgb(84, 100, 98),
                    rgb(190, 198, 186),
                    (0.6 - 0.4 * dx / r) as f32,
                )
            })
        };
        // A slender tower from `top` down to `foot`.
        let tower = |middle: f64, top: f64, foot: f64| {
            let half = (0.005_f64).max(least);
            ((a - middle).abs() <= half && (top..foot).contains(&b)).then(|| {
                if b < top + 0.008 {
                    rgb(120, 126, 122)
                } else {
                    stone(if a < middle { 0.95 } else { 0.7 })
                }
            })
        };
        round(0.352, 0.043, 0.445, 0.553)
            .or_else(|| round(0.79, 0.01, 0.1, 0.125))
            .or_else(|| round(0.79, 0.024, 0.125, 0.19))
            .or_else(|| block((0.235, 0.315), (0.4, 0.425, 0.53), false))
            .or_else(|| block((0.18, 0.24), (0.37, 0.392, 0.48), false))
            .or_else(|| tower(0.598, 0.33, 0.4))
            .or_else(|| tower(0.775, 0.32, 0.4))
            .or_else(|| tower(0.615, 0.155, 0.215))
            .or_else(|| dome((0.392, 0.32), 0.012))
            .or_else(|| dome((0.572, 0.388), 0.009))
            .or_else(|| block((0.335, 0.41), (0.2, 0.238, 0.275), true))
            .or_else(|| block((0.37, 0.415), (0.31, 0.33, 0.365), true))
            .or_else(|| block((0.42, 0.47), (0.345, 0.36, 0.39), true))
    }

    /// The town inside its walls: the walls along its edges, the main
    /// street, and the roofs.
    fn town(&self, x: f64, y: f64) -> Color {
        let thick = (0.02 * self.tall).max(1.2);
        let n = self.town.len();
        let mut nearest = (f64::MAX, Rampart::Sea);
        for i in 0..n {
            let (distance, _) = segment((x, y), self.town[i], self.town[(i + 1) % n]);
            if distance < nearest.0 {
                nearest = (distance, rampart(i));
            }
        }
        let (distance, kind) = nearest;
        match kind {
            Rampart::Sea if distance < thick => {
                return stone(if distance < 0.8 { 0.95 } else { 0.78 });
            }
            Rampart::Hill if distance < thick => return stone(0.55),
            Rampart::Quay if distance < thick * 0.5 => return stone(0.85),
            _ => {}
        }
        let (from, to) = (self.point((0.598, 0.405)), self.point((0.64, 0.2)));
        if segment((x, y), from, to).0 < 0.6 {
            return rgb(216, 206, 184);
        }
        self.houses(x, y, 0.985, 81)
    }

    /// Lovrijenac at the far end: its fortress, its top open to the sky,
    /// on a pale cliff with tufts of green, a white flag stirring over it.
    fn lovrijenac(&self, a: f64, b: f64, x: f64, y: f64) -> Option<Color> {
        if !(0.62..0.73).contains(&a) || !(0.07..0.24).contains(&b) {
            return None;
        }
        let staff = self.point((0.705, 0.0)).0.floor() + 0.5;
        let (top, foot) = (0.085 * self.tall, 0.108 * self.tall);
        if (x - staff).abs() < 0.5 && y >= top && y < foot {
            return Some(rgb(96, 86, 76));
        }
        let flag = (x - staff - 0.5) / (0.012 * self.wide).max(2.0);
        let wave = 0.4 * (self.clock * 0.9 - flag * 4.0).sin() * flag;
        let fall = (y - top - wave) / (0.012 * self.tall).max(1.0);
        if (0.0..1.0).contains(&flag) && (0.0..1.0).contains(&fall) {
            return Some(
                if (0.35..0.65).contains(&fall) && flag > 0.2 && self.wide > 400.0 {
                    rgb(184, 48, 44)
                } else {
                    rgb(240, 236, 226)
                },
            );
        }
        if (0.648..0.712).contains(&a) && (0.108..0.162).contains(&b) {
            if b < 0.128 {
                let rim = (a - 0.648) * self.wide < 1.0
                    || (0.712 - a) * self.wide < 1.0
                    || (b - 0.108) * self.tall < 1.0;
                return Some(if rim { stone(0.92) } else { rgb(132, 126, 118) });
            }
            return Some(stone(if a < 0.662 {
                0.95
            } else if a < 0.69 {
                0.8
            } else {
                0.58
            }));
        }
        const ROCK: [(f64, f64); 7] = [
            (0.628, 0.212),
            (0.627, 0.185),
            (0.634, 0.155),
            (0.648, 0.14),
            (0.716, 0.14),
            (0.728, 0.17),
            (0.724, 0.212),
        ];
        if !inside(&ROCK, (a, b)) {
            return None;
        }
        if noise2(x / 2.0, y / 2.0, 67) > 0.72 {
            return Some(mix(PINE.0, PINE.1, 0.5));
        }
        let streak = hash(x.floor() as i64, (y / 2.0).floor() as i64, 68);
        let light = if a < 0.66 { 0.82 } else { 0.55 } + 0.15 * (streak - 0.5);
        Some(mix(rgb(120, 112, 100), rgb(222, 212, 190), light as f32))
    }

    /// The wooded hill beyond Lovrijenac at the top right, with houses on
    /// its lower slopes.
    fn hill(&self, a: f64, b: f64, x: f64, y: f64) -> Option<Color> {
        if a < 0.715 || b > 0.22 {
            return None;
        }
        let top = (0.135 - (a - 0.715) * 1.15)
            .max(0.055 - (a - 0.8) * 0.25)
            .max(0.0)
            + 0.012 * noise(a * 40.0, 91);
        if b < top {
            return None;
        }
        if b > 0.1 && a > 0.83 {
            return Some(self.houses(x, y, 0.4, 92));
        }
        let leaf = noise2(x / 2.0, y / 2.0, 93);
        let lit = smoothstep(0.05, 0.0, b - top);
        Some(mix(
            PINE.0,
            PINE.1,
            (0.12 + 0.45 * leaf + 0.25 * lit) as f32,
        ))
    }

    /// How shallow the water is at `a`, `b`, from 0 out at sea to 1 over
    /// the rocks: along the town's walls, in the harbour, in the cove below
    /// the pines and round Lovrijenac's rock.
    fn shallow(&self, a: f64, b: f64, distance: f64) -> f64 {
        let ellipse = |(ca, cb): (f64, f64), (ra, rb): (f64, f64)| {
            ((a - ca) / ra).powi(2) + ((b - cb) / rb).powi(2)
        };
        (smoothstep((0.035 * self.tall).max(1.5), 0.0, distance) * 0.75)
            .max(smoothstep(1.0, 0.35, ellipse((0.57, 0.62), (0.2, 0.15))) * 0.95)
            .max(smoothstep(1.0, 0.2, ellipse((0.5, 0.97), (0.13, 0.2))))
            .max(smoothstep(1.0, 0.4, ellipse((0.675, 0.225), (0.07, 0.03))) * 0.8)
    }

    /// The sea at `a`, `b`: deep blue out in the open, turquoise over the
    /// shallows with dark weed on the bottom, glints of the sun sliding
    /// slowly over it, and the wakes of the boats.
    fn sea(&self, a: f64, b: f64, x: f64, y: f64) -> Color {
        let out = ((b / 1.2).clamp(0.0, 1.0) * 0.6 + (0.5 - a).clamp(0.0, 0.5) * 0.8) as f32;
        let deep = mix(DEEP_FAR, DEEP, out);
        // How far the nearest of the town's walls is.
        let n = self.town.len();
        let (distance, kind) = (0..n)
            .map(|i| {
                let (distance, _) = segment((x, y), self.town[i], self.town[(i + 1) % n]);
                (distance, rampart(i))
            })
            .fold((f64::MAX, Rampart::Sea), |near, edge| {
                if edge.0 < near.0 { edge } else { near }
            });
        if kind == Rampart::Sea && distance < 0.9 {
            let grain = hash(x.floor() as i64, y.floor() as i64, 96);
            return mix(rgb(150, 142, 128), rgb(214, 206, 188), grain as f32);
        }
        let shallow = self.shallow(a, b, distance);
        let weed = smoothstep(0.42, 0.28, noise2(x / 4.0, y / 3.0, 95)) * 0.7;
        let shoal = mix(
            mix(SHALLOW, BRIGHT, smoothstep(0.75, 1.0, shallow) as f32),
            WEED,
            weed as f32,
        );
        let mut color = mix(deep, shoal, shallow as f32);
        let dash = ((x + self.clock * 0.2) / 1.8).floor() as i64;
        let roll = hash(dash, y.floor() as i64, 53);
        if roll < 0.005 {
            color = mix(color, FOAM, 0.35);
        } else if roll < 0.05 {
            color = mix(color, DEEP, 0.15);
        }
        for &(start, (da, db), length) in &WAKES {
            let stern = self.point(start);
            let (dx, dy) = (da * self.wide, db * self.tall);
            let norm = dx.hypot(dy);
            let (ux, uy) = (dx / norm, dy / norm);
            let (px, py) = (x - stern.0, y - stern.1);
            let along = px * ux + py * uy;
            let across = (px * uy - py * ux).abs();
            let reach = length * self.wide;
            if along > 0.0 && along < reach {
                let spread = 0.6 + along * 0.1;
                if across < spread {
                    let edge = across > spread - 0.9;
                    let fade = 1.0 - along / reach;
                    color = mix(color, FOAM, (fade * if edge { 0.8 } else { 0.35 }) as f32);
                }
            }
        }
        color
    }
}

/// Paints the view down over the town over the whole of `area`, the lists
/// beginning a little below `horizon` rows down, in its own colours.
pub fn panorama(frame: &mut Frame, area: Rect, horizon: u16, clock: f64) {
    if area.width < 24 || area.height < 6 {
        return;
    }
    let view = View::new(area.width, horizon.min(area.height - 1), clock);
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

/// Faint lines behind the page: Minčeta on its wall on the right and a
/// yacht on the left, standing on a line of water along the foot, each
/// drawn as its outline in Braille dots.
pub fn draw(frame: &mut Frame, area: Rect, _clock: f64) {
    if area.width < 24 || area.height < 8 {
        return;
    }
    let (wide, high) = (2.0 * f64::from(area.width), 4.0 * f64::from(area.height));
    let water = high - 3.0;
    let size = (high * 0.55).min(wide * 0.3);
    let tower = size * 0.72;
    let middle = (wide - tower * 0.37 - 6.0).floor() + 0.5;
    let wall = water - size * 0.28;
    let left = middle - size * 0.9;
    let mut canvas = Braille::new(area);
    canvas.outline((left - 1.0, wall - tower - 1.0), (wide, water), |x, y| {
        let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
        if let Some(part) = mincheta((px - middle) / tower, (wall - py) / tower, 0.5 / tower) {
            return Some((part.faint(), false));
        }
        if px < left || py < wall || py > water {
            return None;
        }
        // The wall's crenels, three dots wide.
        if py < wall + 2.0 && ((px - left) / 3.0).floor() as i64 % 2 == 1 {
            return None;
        }
        Some((Part::Stone(0.6).faint(), false))
    });
    let scale = (high * 0.42).min(wide * 0.22);
    let centre = wide * 0.08 + 0.5 * scale;
    canvas.outline(
        (centre - 0.6 * scale, water - scale),
        (centre + 0.6 * scale, water + 0.1 * scale),
        |x, y| {
            let (u, v) = (
                (f64::from(x) + 0.5 - centre) / scale,
                (water - f64::from(y) - 0.5) / scale,
            );
            yacht(u, v, 0.5 / scale).map(|part| (part.faint(), false))
        },
    );
    // The water: a broken line of dots along the foot.
    let line = mix(NAVE, SLATE, 0.3);
    let y = water.ceil() as i32 + 1;
    for x in 0..wide as i32 {
        if hash(i64::from(x / 3), 0, 91) < 0.55 {
            canvas.dot(x, y, line);
        }
    }
    canvas.render(frame.buffer_mut());
}
