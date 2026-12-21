//! Edinburgh behind the page, for the Edinburgh theme. The home screen
//! looks west over the roofs of the town from a hill at dusk, in the blue
//! hour: the castle lit gold in the middle, its buildings stepping along
//! the top of its dark crag, the floodlights catching the rock below the
//! walls; the clock tower of the station hotel lit gold on the right, its
//! clock face glowing and, where there is room, showing the time; a Gothic
//! monument dark on the far right, and on the left a domed bank lit gold
//! and a slender spire; long thin clouds dark across a sky fading from
//! deep blue overhead to a warm glow along the hills; and the roofs of the
//! town crowding below, the slate catching the last of the sky, the
//! chimney stacks thick with pots, the windows lit and the streets between
//! glowing. The page has the castle on its rock along the foot on the left
//! and the clock tower on the right, in faint lines.
//!
//! The view is a picture laid out in units of its own height, its middle
//! across the middle of the screen, scaled so that the roofs in front of
//! the castle's crag meet the lists; the castle and its crag are drawn
//! bigger than the rest, so that they hold the middle of the view. What holds still is worked out once
//! for each size of the screen; each frame only the sky, the flag and the
//! clock are drawn afresh. Nothing blinks: the clouds drift too slowly to
//! see them move, the flag stirs, and the clock keeps the time.

use std::{cell::RefCell, f64::consts::TAU};

use ratatui::{Frame, layout::Rect, style::Color};
use time::OffsetDateTime;

use super::braille::Braille;
use crate::{
    graph::Architecture,
    theme::{self, GOLD, GRANITE, NAVE, SAND, SLATE, Theme, mix},
};

/// Everything this theme brings: its name, the mark beside it, the
/// colours the screens take on, the buildings the Graph raises, the
/// scene on the Home screen and the faint lines behind the page.
pub const THEME: Theme = Theme {
    name: "edinburgh",
    mark: MARK,
    palette: &PALETTE,
    architecture: Architecture::European,
    panorama: &panorama,
    page: &draw,
};

/// The mark beside the name: Edinburgh Castle in Braille dots, the flag
/// over the palace, its turrets and walls, and the crag beneath.
const MARK: [&str; 4] = [
    "......#.....",
    "..#.#####.#.",
    ".##########.",
    "############",
];

/// The stone palette as Edinburgh has it: a dark ground with the blue of
/// the late evening in it, honey sandstone for the accents, the low sun for
/// gold, the saltire's blue and the green of the gardens, muted.
const PALETTE: [(Color, Color); 13] = [
    (theme::SHADOW, Color::Rgb(15, 17, 21)),
    (theme::NAVE, Color::Rgb(21, 24, 30)),
    (theme::APSE, Color::Rgb(34, 38, 46)),
    (theme::MORTAR, Color::Rgb(74, 80, 92)),
    (theme::GRANITE, Color::Rgb(158, 151, 140)),
    (theme::IVORY, Color::Rgb(232, 224, 206)),
    (theme::TAWNY, Color::Rgb(204, 168, 116)),
    (theme::GOLD, Color::Rgb(230, 184, 104)),
    (theme::SLATE, Color::Rgb(116, 144, 180)),
    (theme::SEA, Color::Rgb(118, 160, 118)),
    (theme::SAND, Color::Rgb(198, 168, 126)),
    (theme::RUST, Color::Rgb(184, 88, 74)),
    (theme::RUBRIC, Color::Rgb(202, 114, 98)),
];

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

/// The sky at dusk, from overhead down to the glow along the hills, and
/// its clouds, dark, their undersides lit low down.
const ZENITH: Color = rgb(24, 40, 88);
const HIGH: Color = rgb(56, 94, 158);
const LOW: Color = rgb(150, 152, 192);
const GLOW: Color = rgb(250, 184, 130);
const CLOUD: Color = rgb(36, 48, 86);
const CLOUD_LIT: Color = rgb(150, 116, 136);
/// The hills along the horizon, and the blue air between here and them.
const HILLS: Color = rgb(82, 92, 138);
const HAZE: Color = rgb(100, 114, 162);
/// Floodlight on stone, from where it falls thinnest to where it falls
/// fullest.
const FLOOD: (Color, Color) = (rgb(150, 88, 48), rgb(255, 216, 142));
/// Stone in the dusk, of a few quarries; slate, dark and where the sky
/// shows in it near a ridge; glass; a lamp lit inside; chimney pots.
const STONES: [Color; 4] = [
    rgb(62, 60, 78),
    rgb(70, 66, 82),
    rgb(56, 56, 74),
    rgb(78, 72, 84),
];
const SLATES: (Color, Color) = (rgb(44, 52, 80), rgb(112, 128, 174));
const GLASS: Color = rgb(28, 34, 58);
const LAMP: (Color, Color) = (rgb(255, 206, 128), rgb(255, 156, 84));
const POT: Color = rgb(88, 60, 60);
/// The crag in the dark, and the trees on it.
const CRAG: Color = rgb(24, 28, 42);
const TREES: Color = rgb(22, 38, 44);

/// Where the hills meet the sky, down the picture.
const HORIZON: f64 = 0.47;
/// The castle's crag, its top edge as `(across, down)` points, west to
/// east: sheer on the left, highest on the right under the palace, then
/// falling away under the battery and down behind the clock tower.
const CRAG_TOP: [(f64, f64); 13] = [
    (-0.23, 0.64),
    (-0.215, 0.53),
    (-0.2, 0.49),
    (-0.17, 0.478),
    (-0.08, 0.472),
    (0.0, 0.462),
    (0.06, 0.455),
    (0.16, 0.452),
    (0.2, 0.458),
    (0.236, 0.476),
    (0.26, 0.5),
    (0.34, 0.53),
    (0.47, 0.58),
];
/// How far down the picture the crag's top lies at its highest.
const SUMMIT: f64 = 0.452;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// The curtain wall along the crag's edge, crenellated, following the
    /// rock up and down.
    Wall,
    /// A long range with rows of windows under a low roof.
    Range,
    /// A hall under a pitched slate roof.
    Hall,
    /// A tall block, crenellated, with rows of windows.
    Keep,
    /// The half-moon battery: a great wall down the rock, rounded at its
    /// east end.
    Battery,
    /// A slender tower with a pointed cap.
    Turret,
}

/// The castle's buildings, west to east, as `(from, to, top, kind)` in
/// picture units, each standing on the crag where it is; the battery, the
/// walls along the crag's edge and the turrets last, as they stand in
/// front of the rest.
const BLOCKS: [(f64, f64, f64, Kind); 9] = [
    (-0.19, -0.075, 0.42, Kind::Range),
    (-0.08, -0.025, 0.428, Kind::Hall),
    (-0.03, 0.03, 0.412, Kind::Range),
    (0.025, 0.085, 0.4, Kind::Hall),
    (0.08, 0.14, 0.396, Kind::Keep),
    (0.135, 0.19, 0.41, Kind::Range),
    (0.17, 0.25, 0.43, Kind::Battery),
    (-0.205, 0.175, 0.0, Kind::Wall),
    (0.112, 0.126, 0.372, Kind::Turret),
];
/// The castle's flagpole: how far across it stands, and where its foot
/// and top are down the picture.
const FLAGPOLE: (f64, f64, f64) = (0.119, 0.372, 0.33);
/// How much bigger than the rest the castle and its crag stand, scaled
/// about the crag's top, and how far across the middle of its picture
/// stands.
const KEEP: (f64, f64) = (1.45, -0.05);
/// Where the hotel's clock tower stands across, and its clock's middle
/// and radius.
const TOWER: f64 = 0.4;
const CLOCK: (f64, f64) = (0.413, 0.024);
/// The Gothic monument on the right and the spire on the left: how far
/// across each stands, and where its tip and foot are down the picture.
const MONUMENT: (f64, f64, f64) = (0.76, 0.31, 0.73);
const SPIRE: (f64, f64, f64) = (-0.74, 0.28, 0.52);
/// The domed bank on the left: the middle of its front across, and where
/// its cornice runs down the picture.
const BANK: (f64, f64) = (-0.5, 0.497);

/// What stands at a point of the castle, the crag, the spires or the
/// tower, with how much light falls on it, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Crag(f64),
    Trees(f64),
    /// Stone in the floodlights.
    Stone(f64),
    /// A spire's stone, dark against the sky.
    Soot(f64),
    Roof(f64),
    Window(bool),
    Pole,
    /// The saltire: blue, or its white cross.
    Flag(bool),
    Face,
    Hand,
}

impl Part {
    /// Its colour in the view at dusk.
    fn paint(self) -> Color {
        match self {
            Part::Crag(l) => mix(CRAG, rgb(118, 88, 66), l as f32),
            Part::Trees(l) => mix(TREES, rgb(96, 100, 74), l as f32),
            Part::Stone(l) => mix(FLOOD.0, FLOOD.1, l as f32),
            Part::Soot(l) => mix(rgb(20, 22, 36), rgb(120, 104, 108), l as f32),
            Part::Roof(l) => mix(rgb(50, 44, 54), rgb(176, 124, 80), l as f32),
            Part::Window(false) => rgb(116, 64, 36),
            Part::Window(true) => rgb(255, 238, 184),
            Part::Pole => rgb(70, 60, 60),
            Part::Flag(false) => rgb(38, 82, 170),
            Part::Flag(true) => rgb(236, 236, 246),
            Part::Face => rgb(252, 246, 224),
            Part::Hand => rgb(40, 34, 36),
        }
    }

    /// Its colour in the faint lines behind the page.
    fn faint(self) -> Color {
        match self {
            Part::Crag(_) | Part::Trees(_) => mix(NAVE, GRANITE, 0.2),
            Part::Stone(_) | Part::Soot(_) | Part::Roof(_) | Part::Window(_) | Part::Pole => {
                mix(NAVE, mix(GRANITE, SAND, 0.4), 0.3)
            }
            Part::Flag(_) => mix(NAVE, SLATE, 0.5),
            Part::Face | Part::Hand => mix(NAVE, GOLD, 0.4),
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

/// A number from 0 to 1 that wanders smoothly along `x`.
fn noise(x: f64, salt: u64) -> f64 {
    let cell = x.floor();
    let (a, b) = (hash(cell as i64, 0, salt), hash(cell as i64 + 1, 0, salt));
    a + (b - a) * smoothstep(0.0, 1.0, x - cell)
}

/// The height of a profile of `(across, down)` points at `x`, joined
/// straight.
fn profile(points: &[(f64, f64)], x: f64) -> f64 {
    points
        .windows(2)
        .find(|pair| x >= pair[0].0 && x <= pair[1].0)
        .map_or(f64::INFINITY, |pair| {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            y0 + (y1 - y0) * (x - x0) / (x1 - x0)
        })
}

/// Where the picture lies on the screen: the screen column of its middle,
/// how many pixels make one of its units, and the pixel row of its top.
struct Place {
    middle: f64,
    unit: f64,
    top: f64,
}

impl Place {
    /// The point of the picture at the pixel `x` across and `row` down.
    fn picture(&self, x: f64, row: f64) -> (f64, f64) {
        ((x - self.middle) / self.unit, (row - self.top) / self.unit)
    }

    /// The screen column, on a pixel's middle so that what stands there
    /// stands even, of the point `across` the picture.
    fn column(&self, across: f64) -> f64 {
        (self.middle + across * self.unit).floor() + 0.5
    }

    /// The pixel row of the point `down` the picture.
    fn row(&self, down: f64) -> f64 {
        self.top + down * self.unit
    }
}

/// What of the castle or its crag stands at the pixel `x` across and `row`
/// down, the flag stirring with the `clock`.
fn castle(place: &Place, x: f64, row: f64, clock: f64) -> Option<Part> {
    let (px, py) = place.picture(x, row);
    if !(-0.24..0.48).contains(&px) || !(0.3..0.65).contains(&py) {
        return None;
    }
    if let Some(part) = flag(place, x, row, clock) {
        return Some(part);
    }
    let dot = 1.0 / place.unit;
    let (column, line) = (x.floor() as i64, row.floor() as i64);
    let ground = profile(&CRAG_TOP, px);
    for (index, &(from, to, top, kind)) in BLOCKS.iter().enumerate().rev() {
        // At least a pixel across, however small the castle.
        let middle = (from + to) / 2.0;
        let half = ((to - from) / 2.0).max(0.6 * dot);
        if (px - middle).abs() > half {
            continue;
        }
        let along = (px - middle + half) / (2.0 * half);
        // The walls run down the rock, the battery furthest; the rest
        // stand on it.
        let (top, foot) = match kind {
            Kind::Wall => (ground - 0.009, ground + 0.014),
            Kind::Battery => (
                top + 0.03 * ((along - 0.5) / 0.5).max(0.0).powi(2),
                ground + 0.04,
            ),
            _ => (top, ground + 1.5 * dot),
        };
        if py > foot {
            continue;
        }
        // The floodlights stand below, so the stone is brightest low
        // down; the buildings behind stand a little dimmer, and the west
        // corner of each in shade.
        let low = smoothstep(top, foot, py);
        let back = if index % 2 == 0 { 0.0 } else { 0.08 };
        let corner = if (px - (middle - half)) < dot {
            0.14
        } else {
            0.0
        };
        let grain = 0.08 * (hash(column, line, 31) - 0.5);
        let light = (0.5 + 0.42 * low - back - corner + grain).clamp(0.0, 1.0);
        // Windows few and far between, in rows below the top.
        let window = |from: f64| {
            let down = ((py - from) / dot).floor() as i64;
            column.rem_euclid(3) == 1
                && down >= 2
                && down.rem_euclid(3) == 2
                && py < ground - 2.0 * dot
        };
        match kind {
            Kind::Turret => {
                let cap = top - 0.013;
                if py < cap {
                    continue;
                }
                if py < top {
                    let narrow = (py - cap) / (top - cap);
                    if (px - middle).abs() > half * narrow + 0.3 * dot {
                        continue;
                    }
                    return Some(Part::Roof(0.35));
                }
                return Some(Part::Stone(light));
            }
            Kind::Hall => {
                let eave = top + 0.014;
                if py < eave {
                    let ridge = top + (eave - top) * (2.0 * along - 1.0).abs();
                    if py < ridge {
                        continue;
                    }
                    return Some(Part::Roof(0.2 + 0.25 * (1.0 - along)));
                }
                if window(eave) {
                    return Some(Part::Window(hash(column, line, 3) < 0.45));
                }
                return Some(Part::Stone(light));
            }
            Kind::Range | Kind::Keep => {
                if py < top {
                    continue;
                }
                let crest = (py - top) < dot;
                if kind == Kind::Keep && crest && column.rem_euclid(2) == 1 {
                    continue;
                }
                if kind == Kind::Range && crest {
                    return Some(Part::Roof(0.3));
                }
                if window(top) {
                    return Some(Part::Window(hash(column, line, 5) < 0.45));
                }
                return Some(Part::Stone(light));
            }
            Kind::Wall | Kind::Battery => {
                if py < top || ((py - top) < dot && column.rem_euclid(2) == 1) {
                    continue;
                }
                let course = if line.rem_euclid(2) == 0 { 0.0 } else { 0.06 };
                return Some(Part::Stone(
                    (0.5 + 0.36 * low - course + grain).clamp(0.0, 1.0),
                ));
            }
        }
    }
    let edge = ground;
    if py < edge {
        return None;
    }
    // The crag: black rock in columns, trees clinging to it, the
    // floodlights catching it under the walls and up the columns that
    // stand out from the rest.
    let depth = (py - edge) / dot;
    let near = smoothstep(4.0, 0.0, depth) * smoothstep(0.26, 0.2, px);
    let clump = noise(px / 0.018 + (py / 0.014).floor() * 7.3, 13)
        > 0.72 - 1.5 * (py - edge - 0.04).max(0.0);
    let column = hash((px / 0.008).floor() as i64, 0, 9);
    let lit = smoothstep(0.55, 0.85, column)
        * smoothstep(0.12, 0.0, py - edge)
        * smoothstep(0.3, 0.18, px);
    if clump && depth > 1.0 {
        return Some(Part::Trees(0.06 + 0.08 * column + 0.2 * near));
    }
    Some(Part::Crag(
        (0.04 + 0.08 * column + 0.4 * near + 0.5 * lit).clamp(0.0, 1.0),
    ))
}

/// The flag on the castle's flagpole, a saltire stirring in the wind, or
/// the pole itself, at the pixel `x` across and `row` down.
fn flag(place: &Place, x: f64, row: f64, clock: f64) -> Option<Part> {
    let (at, foot, top) = FLAGPOLE;
    let pole = place.column(at);
    let (foot, top) = (place.row(foot), place.row(top));
    let across = x - pole;
    if across.abs() < 0.5 && row >= top && row <= foot {
        return Some(Part::Pole);
    }
    let (wide, high) = flag_size(place);
    if across < 0.5 || across > 0.5 + wide {
        return None;
    }
    let fx = (across - 0.5) / wide;
    let wave = 0.45 * (clock * 0.9 - fx * 4.0).sin() * fx;
    let fy = (row - top - wave) / high;
    if !(0.0..1.0).contains(&fy) {
        return None;
    }
    let cross = (fx - fy).abs() < 0.22 || (fx + fy - 1.0).abs() < 0.22;
    // Too small a flag to show its cross flies plain blue.
    Some(Part::Flag(cross && wide >= 4.0))
}

/// How many pixels wide and high the flag flies.
fn flag_size(place: &Place) -> (f64, f64) {
    ((0.03 * place.unit).max(2.0), (0.017 * place.unit).max(1.5))
}

/// What of the hotel's clock tower stands at the pixel `x` across and
/// `row` down, its clock showing `time`: lit gold from below, a clock
/// stage with turrets at its corners, a lantern stage and a dome with a
/// spike on top. Its foot runs on down out of sight behind the roofs.
fn tower(place: &Place, x: f64, row: f64, time: (u8, u8)) -> Option<Part> {
    let dot = 1.0 / place.unit;
    let dx = (x - place.column(TOWER)) / place.unit;
    let (_, py) = place.picture(x, row);
    let side = |half: f64| dx.abs() <= half.max(0.6 * dot);
    // The faces toward the lights are brighter, the edges darker.
    let edge = smoothstep(0.6, 1.0, dx.abs() / 0.038);
    if py < 0.28 {
        return None;
    }
    if py < 0.31 {
        return (dx.abs() < 0.6 * dot).then_some(Part::Stone(0.7));
    }
    if py < 0.345 {
        // The dome, narrow at the top and swelling to its foot.
        let t = (py - 0.31) / 0.035;
        let reach = 0.022 * t.powf(0.7);
        let rib = (dx.abs() / 0.009).fract() < 0.25 && reach > 3.0 * dot;
        return side(reach).then_some(Part::Roof(if rib { 0.75 } else { 0.5 - 0.2 * edge }));
    }
    if py < 0.378 {
        // The lantern stage, open in arches, with a turret at each corner.
        let turret = (dx.abs() - 0.03).abs() < 0.005_f64.max(0.6 * dot);
        if turret && py > 0.35 {
            let cap = py < 0.362;
            return Some(if cap {
                Part::Roof(0.4)
            } else {
                Part::Stone(0.6)
            });
        }
        if side(0.025) {
            let arch = dx.abs() < 0.01 && (0.353..0.372).contains(&py) && place.unit > 60.0;
            return Some(if arch {
                Part::Window(false)
            } else {
                Part::Stone(0.62 - 0.2 * edge)
            });
        }
        return None;
    }
    if py < 0.455 {
        // The clock stage, with a cornice above and below.
        if !side(0.038) {
            return None;
        }
        if py < 0.383 || py > 0.449 {
            return Some(Part::Stone(0.92));
        }
        let radius = clock_radius(place);
        let (cx, cy) = (x - place.column(TOWER), row - place.row(CLOCK.0));
        let distance = cx.hypot(cy);
        if distance <= radius {
            let (hour, minute) = time;
            let minutes = f64::from(minute) / 60.0;
            let hours = (f64::from(hour % 12) + minutes) / 12.0;
            let near = |turn: f64, reach: f64| {
                let (sin, cos) = (turn * TAU).sin_cos();
                let along = cx * sin - cy * cos;
                (0.0..=reach * radius).contains(&along) && (cx * cos + cy * sin).abs() < 0.55
            };
            // Too small a clock to show its hands is a plain face.
            let hand = radius >= 3.0 && (near(minutes, 0.9) || near(hours, 0.6));
            let rim = radius >= 4.0 && distance > radius - 0.7;
            return Some(match (hand, rim) {
                (true, _) => Part::Hand,
                (false, true) => Part::Stone(0.4),
                _ => Part::Face,
            });
        }
        return Some(Part::Stone(
            0.6 + 0.3 * smoothstep(0.383, 0.449, py) - 0.2 * edge,
        ));
    }
    // The shaft, with stones at its corners and pairs of windows.
    if !side(0.034) {
        return None;
    }
    let corner = dx.abs() > 0.034 - (0.005_f64).max(0.8 * dot);
    let course = (row.floor() as i64).rem_euclid(2) == 0;
    if corner {
        return Some(Part::Stone(if course { 0.95 } else { 0.7 }));
    }
    let pair = (dx.abs() - 0.014).abs() < 0.004_f64.max(0.5 * dot);
    let storey = ((py - 0.455) / 0.022).fract();
    if pair && (0.25..0.7).contains(&storey) {
        let lit = hash(x.floor() as i64, ((py - 0.455) / 0.022) as i64, 17) < 0.5;
        return Some(Part::Window(lit));
    }
    Some(Part::Stone(0.72 + 0.2 * smoothstep(0.455, 0.6, py)))
}

/// How many pixels the clock's radius is.
fn clock_radius(place: &Place) -> f64 {
    (CLOCK.1 * place.unit).max(1.3)
}

/// The hotel below the clock tower, lit gold, at the pixel `x` across and
/// `row` down: a long front in rows of arched windows under turreted roofs.
fn hotel(place: &Place, x: f64, row: f64) -> Option<Color> {
    let (px, py) = place.picture(x, row);
    let px = px - TOWER;
    let dot = 1.0 / place.unit;
    if !(-0.088..0.112).contains(&px) {
        return None;
    }
    // The roofline: higher pavilions at the ends and beside the tower.
    let pavilion = (px + 0.078).abs() < 0.012 || (px - 0.102).abs() < 0.012;
    let top = if pavilion { 0.536 } else { 0.548 };
    if py < top {
        return None;
    }
    let (column, line) = (x.floor() as i64, row.floor() as i64);
    if py < top + 1.5 * dot {
        return Some(Part::Roof(0.3).paint());
    }
    let low = smoothstep(top, 0.62, py);
    let window = column.rem_euclid(2) == 1 && (line - place.row(top) as i64).rem_euclid(3) != 0;
    if window && py > top + 2.0 * dot {
        let lit = hash(column, line, 19) < 0.45;
        return Some(Part::Window(lit).paint());
    }
    Some(Part::Stone(0.6 + 0.35 * low).paint())
}

/// What of the Gothic monument stands `dx` picture units across from its
/// middle and `py` down: dark against the sky, a needle on stage on stage
/// of arches, each wider than the one above, with pinnacles at their
/// corners rising free of them, the lights below catching its foot a
/// little. Through its arches what lies behind shows.
fn monument(dx: f64, py: f64, dot: f64) -> Option<Part> {
    let (_, tip, foot) = MONUMENT;
    let h = (py - tip) / (foot - tip);
    if !(0.0..=1.0).contains(&h) {
        return None;
    }
    // Stages as `(from, half width)`, the first the needle, the last open
    // in a great arch.
    const STAGES: [(f64, f64); 5] = [
        (0.0, 0.005),
        (0.14, 0.015),
        (0.34, 0.029),
        (0.54, 0.044),
        (0.74, 0.064),
    ];
    let x = dx.abs();
    let light = 0.12 + 0.3 * smoothstep(0.7, 1.0, h);
    let index = STAGES.iter().rposition(|stage| h >= stage.0).unwrap_or(0);
    let (from, wide) = STAGES[index];
    let next = STAGES.get(index + 1).map_or(1.0, |stage| stage.0);
    let half = if index == 0 { wide * h / next } else { wide };
    if x <= half.max(0.5 * dot) {
        // An arch through each stage, pointed, wide enough to show; the
        // great arch at the foot widest.
        let t = (h - from) / (next - from);
        let (open, start) = if index == 4 { (0.55, 0.35) } else { (0.3, 0.3) };
        let point = smoothstep(start, start + 0.25, t);
        let arch = index > 1 && half > 2.5 * dot && t > start && t < 0.9 && x < half * open * point;
        return (!arch).then_some(Part::Soot(light));
    }
    // A pinnacle at each corner of each stage, rising past its top
    // beside the narrower stage above, pointed.
    STAGES[2..].iter().find_map(|&(from, wide)| {
        let rise = 0.07;
        let narrow = ((h - (from - rise)) / rise).clamp(0.0, 1.0);
        let near = (x - wide + 0.5 * dot).abs() <= (0.004 * narrow).max(0.5 * dot);
        (near && h > from - rise && h < from).then_some(Part::Soot(light))
    })
}

/// What of the slender spire on the left stands `dx` picture units across
/// from its middle and `py` down: a square tower with louvred openings and
/// a pinnacle at each corner, and a needle above, dark against the glow.
fn spire(dx: f64, py: f64, dot: f64) -> Option<Part> {
    let (_, tip, foot) = SPIRE;
    if !(tip..foot).contains(&py) {
        return None;
    }
    let x = dx.abs();
    let soot = Some(Part::Soot(0.1));
    let base = 0.42;
    if py < base {
        let half = 0.013 * (py - tip) / (base - tip);
        if x <= half.max(0.5 * dot) {
            return soot;
        }
        // The pinnacles, pointed, rising from the tower's corners.
        let pinnacle = 0.4;
        let narrow = ((py - pinnacle) / (base - pinnacle)).clamp(0.0, 1.0);
        return ((x - 0.017).abs() <= (0.003 * narrow).max(0.5 * dot) && py >= pinnacle)
            .then_some(Part::Soot(0.1));
    }
    if x > 0.02_f64.max(dot) {
        return None;
    }
    // A louvred opening near the top of each face, darker still.
    let louvre = x < 0.007 && (0.432..0.458).contains(&py) && dot < 0.008;
    Some(Part::Soot(if louvre { 0.0 } else { 0.1 }))
}

/// What of the domed bank on the left stands at the pixel `x` across and
/// `row` down: a long front lit gold, a pavilion with a pediment in its
/// middle under a dome on a drum of columns, and small domes at its
/// corners.
fn bank(place: &Place, x: f64, row: f64) -> Option<Color> {
    let dot = 1.0 / place.unit;
    let (middle, cornice) = BANK;
    let dx = (x - place.column(middle)) / place.unit;
    let (_, py) = place.picture(x, row);
    let column = x.floor() as i64;
    let lit = |light: f64| Part::Stone(light).paint();
    if dx.abs() > 0.095 || !(0.42..0.64).contains(&py) {
        return None;
    }
    // The lantern on the dome, and the dome.
    if dx.abs() < 0.005_f64.max(0.6 * dot) && (0.428..0.442).contains(&py) {
        return Some(lit(0.8));
    }
    if (0.442..0.463).contains(&py) {
        let t = (0.463 - py) / 0.021;
        let reach = 0.028 * (1.0 - t * t).max(0.0).sqrt();
        return (dx.abs() <= reach.max(0.5 * dot)).then(|| lit(0.55 + 0.25 * (1.0 - t)));
    }
    // The drum, its columns light and the spaces between them dark.
    if (0.463..0.476).contains(&py) && dx.abs() <= 0.028 {
        return Some(if column.rem_euclid(2) == 0 {
            lit(0.85)
        } else {
            Part::Window(false).paint()
        });
    }
    // The corner pavilions' small domes.
    let corner = (dx.abs() - 0.08).abs() < 0.015;
    if (0.468..0.482).contains(&py) {
        let t = (0.482 - py) / 0.014;
        let reach = 0.013 * (1.0 - t * t).max(0.0).sqrt();
        return ((dx.abs() - 0.08).abs() <= reach.max(0.5 * dot)).then(|| lit(0.55));
    }
    // The pediment over the middle pavilion.
    let pavilion = dx.abs() < 0.03;
    let top = if pavilion {
        0.476 + 0.012 * (dx.abs() / 0.03)
    } else if corner {
        0.482
    } else {
        cornice
    };
    if py < top {
        return None;
    }
    if py < top + 1.2 * dot {
        return Some(lit(0.95));
    }
    let low = smoothstep(top, 0.6, py);
    let line = row.floor() as i64;
    let window = column.rem_euclid(2) == 1 && line.rem_euclid(3) != 0 && py > cornice + 2.0 * dot;
    if window {
        return Some(Part::Window(hash(column, line, 23) < 0.35).paint());
    }
    Some(lit(0.62 + 0.3 * low))
}

/// A building seen from the hill as the town is: a face of stone in storeys
/// of tall windows, the street below lighting its foot, under a slate roof
/// with dormers, hipped at its ends or running on to the next, or a gable
/// stepped like stairs, with chimney stacks crowded with pots; a few of
/// them lit gold by floodlights. Its measures are in pixels.
struct Building {
    from: f64,
    to: f64,
    /// The pixel row of the top of its face, and how many rows its roof
    /// or gable rises above that.
    eave: f64,
    roof: f64,
    gable: bool,
    hip: bool,
    /// How dark its slates are, from 0 to 1.
    tone: f32,
    /// The pixel row of the street below it.
    street: f64,
    /// Pixels to a storey and to a bay of windows.
    storey: f64,
    bay: f64,
    stone: Color,
    flood: bool,
    /// How many of its windows are lit, from 0 to 1.
    lamps: f64,
    /// How tall its chimney stacks stand above the roof, in pixels.
    stack: f64,
    salt: u64,
}

impl Building {
    fn ridge(&self) -> f64 {
        self.eave - self.roof
    }

    /// The pixel row where its roof or gable begins at `x`, a gable's
    /// edges in steps.
    fn top(&self, x: f64) -> f64 {
        if self.hip {
            let end = (x - self.from).min(self.to - 1.0 - x).floor();
            return self.ridge() + (self.roof - end).max(0.0);
        }
        if !self.gable {
            return self.ridge();
        }
        let along = (x - self.from) / (self.to - self.from);
        let rise = self.roof * (1.0 - (2.0 * along - 1.0).abs());
        let step = (self.storey * 0.4).max(1.0);
        self.eave - (rise / step).floor() * step
    }

    /// Its chimney stacks, as their middles and half widths: on the peak
    /// of a gable, along the ridge of a hipped roof, or on the party walls
    /// at either end of a roof.
    fn stacks(&self) -> [(f64, f64); 2] {
        let half = (self.storey * 0.6).max(1.0).round();
        if self.gable {
            let middle = ((self.from + self.to) / 2.0).floor();
            [(middle, half), (middle, half)]
        } else if self.hip {
            let inset = self.roof + half + 1.0;
            [(self.from + inset, half), (self.to - inset, half)]
        } else {
            [(self.from + half, half), (self.to - half, half)]
        }
    }

    /// The bay of windows `x` falls in, if it falls on one.
    fn bay_of(&self, x: f64) -> Option<i64> {
        let wide = (self.to - self.from).floor() as i64;
        let bay = (self.bay.round() as i64).max(2);
        let bays = ((wide - 2) / bay).max(1);
        let margin = (wide - bays * bay) / 2;
        let glass = ((self.bay * 0.45).round() as i64).clamp(1, bay - 1);
        let column = (x - self.from).floor() as i64 - margin;
        if column < 0 || column >= bays * bay {
            return None;
        }
        let within = column.rem_euclid(bay) - (bay - glass) / 2;
        (0..glass).contains(&within).then_some(column / bay)
    }

    /// The storey of windows `row` falls in, if it falls on one.
    fn storey_of(&self, row: f64) -> Option<i64> {
        let storey = (self.storey.round() as i64).max(2);
        let glass = (((self.storey - 1.0) * 0.6).round() as i64).clamp(1, storey - 1);
        let down = (row - self.eave).floor() as i64 - 1;
        if down < 0 {
            return None;
        }
        (1..=glass)
            .contains(&down.rem_euclid(storey))
            .then_some(down / storey)
    }

    /// A window in the dusk in a `wall`: lit inside, warm, or dark glass.
    fn window(&self, bay: i64, storey: i64, wall: Color) -> Color {
        let roll = hash(bay, storey, self.salt);
        if self.flood {
            return if roll < 0.3 {
                Part::Window(true).paint()
            } else {
                Part::Window(false).paint()
            };
        }
        if roll < self.lamps {
            return mix(
                LAMP.0,
                LAMP.1,
                (0.5 * hash(bay, storey, self.salt + 1)) as f32,
            );
        }
        mix(wall, GLASS, 0.6)
    }

    /// Its colour at `x` across and `row` down, if it stands there.
    fn at(&self, x: f64, row: f64) -> Option<Color> {
        if x < self.from || x >= self.to {
            return None;
        }
        for (middle, half) in self.stacks() {
            if (x - middle).abs() >= half {
                continue;
            }
            let base = self.top(middle);
            let top = base - self.stack;
            let pots = (self.storey * 0.3).max(1.0);
            let column = (x - (middle - half)).floor() as i64;
            if row >= top - pots && row < top && column.rem_euclid(2) == 0 {
                return Some(POT);
            }
            if row >= top && row < base + 0.5 {
                let cope = row < top + 1.0;
                return Some(mix(self.stone, LOW, if cope { 0.35 } else { 0.1 }));
            }
        }
        let top = self.top(x);
        if row < top {
            return None;
        }
        if !self.gable && row < self.eave {
            return Some(self.slates(x, row));
        }
        Some(self.face(x, row))
    }

    /// The slates of its roof, the sky showing in them near the ridge,
    /// with a dormer over every other bay.
    fn slates(&self, x: f64, row: f64) -> Color {
        let down = row - self.ridge();
        if self.roof >= 3.0
            && down > self.roof * 0.4
            && let Some(bay) = self.bay_of(x)
            && hash(bay, 0, self.salt + 7) < 0.5
        {
            return if down < self.roof * 0.4 + 1.0 {
                SLATES.0
            } else {
                self.window(bay, -1, SLATES.0)
            };
        }
        let t = (down / self.roof).clamp(0.0, 1.0);
        let light = mix(SLATES.1, SLATES.0, self.tone);
        let slate = mix(light, SLATES.0, t.powf(0.6) as f32);
        let course = (down.floor() as i64).rem_euclid(2) == 1 && self.roof >= 4.0;
        if course {
            mix(slate, SLATES.0, 0.2)
        } else {
            slate
        }
    }

    /// Its face of stone, a cornice along the eaves and rows of windows.
    fn face(&self, x: f64, row: f64) -> Color {
        let grain = hash(x.floor() as i64, row.floor() as i64, self.salt) - 0.5;
        let wall = if self.flood {
            let low = smoothstep(self.eave, self.eave + 4.0 * self.storey, row);
            Part::Stone(0.45 + 0.4 * low + 0.1 * grain).paint()
        } else {
            let street = smoothstep(self.street - 1.6 * self.storey, self.street, row);
            let wall = mix(self.stone, CRAG, (0.15 + 0.15 * grain) as f32);
            mix(wall, LAMP.1, (0.4 * street) as f32)
        };
        if row < self.eave {
            return wall;
        }
        if row < self.eave + 1.0 {
            return mix(wall, if self.flood { FLOOD.1 } else { LOW }, 0.2);
        }
        if let (Some(bay), Some(storey)) = (self.bay_of(x), self.storey_of(row)) {
            return self.window(bay, storey, wall);
        }
        wall
    }
}

/// How a row of buildings is laid along the picture: across what span,
/// with their eaves about how far down it, in storeys of what height, how
/// many storeys tall, how many with stepped gables and how many lit by
/// floodlights, and how many windows lit; and where along it there are
/// none, so that what stands behind shows.
struct Plan {
    span: (f64, f64),
    gaps: &'static [(f64, f64)],
    eave: f64,
    storey: f64,
    storeys: (f64, f64),
    gables: f64,
    flood: f64,
    lamps: f64,
    salt: u64,
}

/// The buildings of a row laid out on the screen by its `plan`.
fn street(place: &Place, plan: &Plan, width: f64) -> Vec<Building> {
    let storey = plan.storey * place.unit;
    let bay = (storey * 0.8).max(2.0);
    let from = (place.middle + plan.span.0 * place.unit).max(-bay * 8.0);
    let to = (place.middle + plan.span.1 * place.unit).min(width + bay * 8.0);
    let mut buildings = Vec::new();
    let mut x = from - hash(0, 0, plan.salt) * bay * 3.0;
    let mut i = 0;
    while x < to {
        let roll = |n: i64| hash(i, n, plan.salt);
        let bays = 3.0 + (roll(1) * 5.0).floor();
        let wide = bays * bay + 2.0;
        let across = (x + wide / 2.0 - place.middle) / place.unit;
        if plan.gaps.iter().any(|gap| (gap.0..gap.1).contains(&across)) {
            x += wide;
            i += 1;
            continue;
        }
        let storeys = plan.storeys.0 + (plan.storeys.1 - plan.storeys.0) * roll(2);
        let gable = roll(3) < plan.gables;
        let eave = place.row(plan.eave) - storey * (storeys - plan.storeys.0).round();
        let roof = (storey
            * if gable {
                1.3 + 0.6 * roll(4)
            } else {
                1.1 + 0.7 * roll(4)
            })
        .round();
        buildings.push(Building {
            from: x.round(),
            to: (x + wide).round(),
            eave: eave.round(),
            roof,
            gable,
            hip: !gable && roll(9) < 0.45 && wide > 3.0 * roof,
            tone: (0.5 * roll(10)) as f32,
            street: place.row(plan.eave) + 2.4 * storey,
            storey,
            bay,
            stone: STONES[(roll(5) * 4.0) as usize % 4],
            flood: roll(6) < plan.flood,
            lamps: plan.lamps * (0.6 + 0.8 * roll(7)),
            stack: (storey * (0.5 + 0.5 * roll(8))).max(1.0).round(),
            salt: plan.salt ^ (i as u64).wrapping_mul(0x9e37),
        });
        x += wide;
        i += 1;
    }
    buildings
}

/// What a pixel of the view shows: a colour that holds still, the sky,
/// whose clouds drift, or something that changes as the flag stirs and
/// the clock goes round.
#[derive(Clone, Copy)]
enum Paint {
    Still(Color),
    Sky,
    Live,
}

/// A view laid out: the size and horizon it was laid out for, and what
/// each pixel of it shows.
type Laid = ((u16, u16, u16), Vec<Paint>);

thread_local! {
    /// The view as last laid out: what holds still in it is worked out
    /// only once.
    static LAID: RefCell<Option<Laid>> = const { RefCell::new(None) };
}

/// Long thin clouds as `(across, down, half length, thickness)` in picture
/// units.
const CLOUDS: [(f64, f64, f64, f64); 8] = [
    (-0.22, 0.1, 0.32, 0.036),
    (0.28, 0.17, 0.27, 0.028),
    (0.04, 0.24, 0.24, 0.022),
    (0.62, 0.05, 0.24, 0.026),
    (-0.6, 0.2, 0.18, 0.02),
    (-0.26, 0.34, 0.16, 0.012),
    (0.56, 0.3, 0.17, 0.014),
    (-0.95, 0.07, 0.26, 0.03),
];

/// Everything in the view at dusk, laid out for a screen `width` pixels
/// across and `rows` down.
struct View {
    place: Place,
    /// Where the castle and its crag lie, bigger than the rest.
    keep: Place,
    clock: f64,
    time: (u8, u8),
    /// Rows of the town's buildings in front of the monument, the
    /// nearest first; then rows further off, in front of the clock tower,
    /// the bank, the castle, and the last beyond the castle on the left.
    near: Vec<Vec<Building>>,
    first: Vec<Building>,
    middle: Vec<Building>,
    beyond: Vec<Building>,
    west: Vec<Building>,
}

impl View {
    fn new(width: u16, height: u16, horizon: u16, clock: f64) -> Self {
        let (width, rows) = (f64::from(width), 2.0 * f64::from(height));
        // The home screen sets its lists 17/11 of `horizon` down.
        let lists = 2.0 * f64::from(horizon) * 17.0 / 11.0;
        let unit = (lists / 0.6).min(width / 1.3).max(20.0);
        let place = Place {
            middle: width / 2.0,
            unit,
            top: 0.0,
        };
        let keep = Place {
            middle: place.middle + KEEP.1 * unit,
            unit: unit * KEEP.0,
            top: place.row(SUMMIT) - SUMMIT * unit * KEEP.0,
        };
        let row = |eave: f64, storey: f64, salt: u64| Plan {
            span: (-2.0, 2.0),
            gaps: &[],
            eave,
            storey,
            storeys: (3.0, 5.0),
            gables: 0.3,
            flood: 0.0,
            lamps: 0.2,
            salt,
        };
        // Rows of roofs below, each nearer and bigger than the last, down
        // past the foot of the screen.
        let mut near = Vec::new();
        let (mut eave, mut storey) = (0.71, 0.024);
        let mut salt = 41;
        while place.row(eave - 0.08) < rows {
            near.push(street(&place, &row(eave, storey, salt), width));
            eave += storey * 3.6;
            storey *= 1.24;
            salt += 1;
        }
        near.reverse();
        let first = street(&place, &row(0.63, 0.019, 51), width);
        // The bank and the castle's crag stand clear of the rows beyond
        // the nearest.
        let middle = street(
            &place,
            &Plan {
                gaps: &[(-0.6, -0.4), (-0.3, 0.15)],
                flood: 0.08,
                lamps: 0.3,
                ..row(0.57, 0.015, 52)
            },
            width,
        );
        let beyond = street(
            &place,
            &Plan {
                gaps: &[(-0.6, -0.4), (-0.36, 0.5)],
                storeys: (3.0, 6.0),
                gables: 0.5,
                lamps: 0.35,
                ..row(0.53, 0.012, 53)
            },
            width,
        );
        let west = street(
            &place,
            &Plan {
                span: (-2.0, -0.26),
                storeys: (2.0, 4.0),
                gables: 0.4,
                flood: 0.0,
                ..row(0.5, 0.01, 54)
            },
            width,
        );
        let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
        Self {
            place,
            keep,
            clock,
            time: (now.hour(), now.minute()),
            near,
            first,
            middle,
            beyond,
            west,
        }
    }

    /// The sky at the pixel `x` across and `row` down: deep blue overhead,
    /// paling and then warming to the glow along the hills, with long thin
    /// clouds drifting east, dark, their undersides lit low down.
    fn sky(&self, x: f64, row: f64) -> Color {
        let (px, py) = self.place.picture(x, row);
        let t = (py / HORIZON).clamp(0.0, 1.0);
        let mut color = if t < 0.45 {
            mix(ZENITH, HIGH, (t / 0.45) as f32)
        } else if t < 0.82 {
            mix(HIGH, LOW, ((t - 0.45) / 0.37) as f32)
        } else {
            mix(LOW, GLOW, ((t - 0.82) / 0.18).powf(1.3) as f32)
        };
        let dot = 1.0 / self.place.unit;
        for (i, &(across, down, reach, thick)) in CLOUDS.iter().enumerate() {
            let centre = (across + self.clock * 0.0008 + 1.6).rem_euclid(3.2) - 1.6;
            let u = (px - centre) / reach;
            if u.abs() >= 1.0 {
                continue;
            }
            let wisp = noise(u * 3.0 + i as f64 * 3.1, 171 + i as u64);
            let body = thick * (1.0 - u * u).powf(0.6) * (0.6 + 0.4 * wisp);
            let off = (py - (down - 0.025 * u)) / body.max(0.6 * dot);
            if off.abs() >= 1.0 {
                continue;
            }
            let density = smoothstep(1.0, 0.35, off.abs());
            let lit = smoothstep(0.15, 0.36, down) * smoothstep(-0.3, 1.0, off);
            color = mix(
                color,
                mix(CLOUD, CLOUD_LIT, lit as f32),
                (0.92 * density) as f32,
            );
        }
        color
    }

    /// The colour of the pixel `x` across and `row` down, and whether it
    /// is sky: the nearest thing standing there.
    fn pixel(&self, x: f64, row: f64) -> (Color, bool) {
        let (x, row) = (x + 0.5, row + 0.5);
        let place = &self.place;
        let dot = 1.0 / place.unit;
        let (px, py) = place.picture(x, row);
        let built = |street: &[Building], haze: f32| {
            street
                .iter()
                .find(|b| x >= b.from && x < b.to)
                .and_then(|b| b.at(x, row))
                .map(|color| mix(color, HAZE, haze))
        };
        let found = |color: Color| (color, false);
        let near = self.near.len();
        for (i, street) in self.near.iter().enumerate() {
            if let Some(color) = built(street, 0.02 * (near - i) as f32) {
                return found(color);
            }
        }
        let dx = (x - place.column(MONUMENT.0)) / place.unit;
        if let Some(part) = monument(dx, py, dot) {
            return found(part.paint());
        }
        if let Some(color) = built(&self.first, 0.1) {
            return found(color);
        }
        if let Some(part) = tower(place, x, row, self.time) {
            return found(part.paint());
        }
        if let Some(color) = hotel(place, x, row) {
            return found(color);
        }
        if let Some(color) = built(&self.middle, 0.16) {
            return found(color);
        }
        if let Some(color) = bank(place, x, row) {
            return found(mix(color, HAZE, 0.06));
        }
        if let Some(color) = built(&self.beyond, 0.24) {
            return found(color);
        }
        if let Some(part) = castle(&self.keep, x, row, self.clock) {
            return found(mix(part.paint(), HAZE, 0.08));
        }
        let dx = (x - place.column(SPIRE.0)) / place.unit;
        if let Some(part) = spire(dx, py, dot) {
            return found(mix(part.paint(), HAZE, 0.2));
        }
        if let Some(color) = built(&self.west, 0.34) {
            return found(color);
        }
        // The hills, low along the horizon, highest away to the left.
        let hills = HORIZON
            - 0.016 * smoothstep(-0.2, -0.7, px) * (1.0 + 0.4 * (px * 9.0).sin())
            - 0.006 * smoothstep(0.35, 0.6, px) * (1.0 + (px * 14.0).sin());
        if py >= hills {
            let deep = smoothstep(hills, hills + 0.03, py);
            return found(mix(
                mix(HILLS, GLOW, 0.18),
                mix(HILLS, CRAG, 0.4),
                deep as f32,
            ));
        }
        (self.sky(x, row), true)
    }

    /// Whether the pixel `x` across and `row` down shows the flag or the
    /// clock, which change from frame to frame.
    fn live(&self, x: f64, row: f64) -> bool {
        let place = &self.place;
        let keep = &self.keep;
        let (wide, high) = flag_size(keep);
        let pole = keep.column(FLAGPOLE.0);
        let top = keep.row(FLAGPOLE.2);
        let flag = (pole - 1.0..pole + wide + 2.0).contains(&x)
            && (top - 2.0..top + high + 3.0).contains(&row);
        let radius = clock_radius(place) + 1.0;
        let clock = (x + 0.5 - place.column(TOWER)).abs() <= radius
            && (row + 0.5 - place.row(CLOCK.0)).abs() <= radius;
        flag || clock
    }
}

/// Paints the view over the whole of `area`, the lists beginning a little
/// below `horizon` rows down, in its own colours.
pub fn panorama(frame: &mut Frame, area: Rect, horizon: u16, clock: f64) {
    if area.width < 24 || area.height < 6 {
        return;
    }
    let horizon = horizon.min(area.height - 1);
    let view = View::new(area.width, area.height, horizon, clock);
    let (width, rows) = (usize::from(area.width), 2 * usize::from(area.height));
    let key = (area.width, area.height, horizon);
    let place = |i: usize| ((i % width) as f64, (i / width) as f64);
    let pixels: Vec<Color> = LAID.with_borrow_mut(|laid| {
        if laid.as_ref().is_none_or(|(at, _)| *at != key) {
            let paints = (0..rows * width)
                .map(|i| {
                    let (x, row) = place(i);
                    if view.live(x, row) {
                        return Paint::Live;
                    }
                    match view.pixel(x, row) {
                        (_, true) => Paint::Sky,
                        (color, false) => Paint::Still(color),
                    }
                })
                .collect();
            *laid = Some((key, paints));
        }
        let (_, paints) = laid.as_ref().expect("laid out just now");
        paints
            .iter()
            .enumerate()
            .map(|(i, paint)| match *paint {
                Paint::Still(color) => color,
                Paint::Sky => {
                    let (x, row) = place(i);
                    view.sky(x + 0.5, row + 0.5)
                }
                Paint::Live => {
                    let (x, row) = place(i);
                    view.pixel(x, row).0
                }
            })
            .collect()
    });
    let buf = frame.buffer_mut();
    for y in 0..area.height {
        for x in 0..area.width {
            let at = 2 * usize::from(y) * width + usize::from(x);
            let (top, bottom) = (pixels[at], pixels[at + width]);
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

/// Faint lines behind the page: the castle on its crag along the foot on
/// the left and the clock tower on the right, each drawn as its outline in
/// Braille dots, the flag stirring.
pub fn draw(frame: &mut Frame, area: Rect, clock: f64) {
    if area.width < 24 || area.height < 8 {
        return;
    }
    let (wide, high) = (2.0 * f64::from(area.width), 4.0 * f64::from(area.height));
    // The crag's foot just below the pane, where the writing seldom reaches.
    let foot = high + 2.0;
    let unit = (high * 1.6).min(wide * 0.4 / 0.46);
    let castle_place = Place {
        middle: wide * 0.06 + 0.215 * unit,
        unit,
        top: foot - 0.56 * unit,
    };
    let tower_unit = high * 0.5 / 0.3;
    let tower_place = Place {
        middle: wide - 11.5 - TOWER * tower_unit,
        unit: tower_unit,
        top: high - 0.58 * tower_unit,
    };
    let time = {
        let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
        (now.hour(), now.minute())
    };
    let mut canvas = Braille::new(area);
    // Clock and flag are filled; the rest is outlined.
    let faint = |part: Option<Part>| {
        part.map(|part| {
            let filled = matches!(part, Part::Face | Part::Hand | Part::Flag(_));
            (part.faint(), filled)
        })
    };
    canvas.outline(
        (castle_place.middle - 0.24 * unit, castle_place.row(0.32)),
        (castle_place.middle + 0.48 * unit, foot),
        |x, y| {
            faint(castle(
                &castle_place,
                f64::from(x) + 0.5,
                f64::from(y) + 0.5,
                clock,
            ))
        },
    );
    canvas.outline(
        (
            tower_place.column(TOWER) - 0.06 * tower_unit,
            tower_place.row(0.27),
        ),
        (tower_place.column(TOWER) + 0.06 * tower_unit, high),
        |x, y| {
            faint(tower(
                &tower_place,
                f64::from(x) + 0.5,
                f64::from(y) + 0.5,
                time,
            ))
        },
    );
    canvas.render(frame.buffer_mut());
}
