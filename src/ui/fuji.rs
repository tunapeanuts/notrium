//! Mount Fuji behind the page, for the Mount Fuji theme. The home screen
//! looks out from the hill of Arakurayama Sengen Park on a clear spring
//! morning: Fuji under its snow in the middle, a bank of cloud lying low on
//! the left, the town of Fujiyoshida spread pale over the plain at its foot
//! beyond a belt of woods, cherry trees in full bloom on the slope below,
//! and on the right the five-storied pagoda, vermilion and white under roofs
//! of copper gone green, with cedars dark behind it. The page has the
//! pagoda on the right and Fuji on the left in faint lines, over a drift of
//! blossom along the foot.
//!
//! The view is laid out as a picture `ASPECT` times wider than it is tall,
//! `a` across it from 0 at the left to 1 at the right and `b` down it from
//! 0 at the top to 1 at the foot, scaled so that the lists begin a little
//! below the plain at Fuji's foot, with Fuji's summit over the middle of
//! the screen. The pagoda has coordinates of its own, `s` across from its
//! middle and `v` down from the tip of its spire, both in the picture's
//! heights, so that it keeps near the right edge on a wide screen. Like
//! Dubrovnik's, the view is laid half a cell at a time in its own colours,
//! which the palette leaves as they are. What holds still is worked out
//! once for each size of the screen, and each frame only the cloud and the
//! petals are drawn afresh. Nothing blinks: petals drift down from the
//! trees and the cloud changes its shape slowly.

use std::cell::RefCell;

use ratatui::{Frame, layout::Rect, style::Color};

use super::braille::Braille;
use crate::{
    graph::Architecture,
    theme::{self, GRANITE, IVORY, NAVE, RUBRIC, RUST, Theme, mix},
};

/// Everything this theme brings: its name, the mark beside it, the
/// colours the screens take on, the buildings the Graph raises, the
/// scene on the Home screen and the faint lines behind the page.
pub const THEME: Theme = Theme {
    name: "mount-fuji",
    mark: MARK,
    palette: &PALETTE,
    architecture: Architecture::Japanese,
    panorama: &panorama,
    page: &draw,
};

/// The mark beside the name: Fuji in Braille dots, its flat summit and
/// long slopes, and the pagoda on the right, its spire over a roof.
const MARK: [&str; 4] = [
    "....##....#.",
    "...####..###",
    "..######..#.",
    "############",
];

/// The stone palette as Fuji has it on a spring morning: a dark ground with
/// the blue of the sky in it, the pink of the blossom for the accents, the
/// morning sun for gold, the sky's blue, the green of the copper roofs and
/// the pagoda's vermilion.
const PALETTE: [(Color, Color); 13] = [
    (theme::SHADOW, Color::Rgb(15, 17, 28)),
    (theme::NAVE, Color::Rgb(21, 23, 37)),
    (theme::APSE, Color::Rgb(35, 38, 58)),
    (theme::MORTAR, Color::Rgb(74, 78, 104)),
    (theme::GRANITE, Color::Rgb(160, 160, 174)),
    (theme::IVORY, Color::Rgb(244, 240, 242)),
    (theme::TAWNY, Color::Rgb(238, 164, 186)),
    (theme::GOLD, Color::Rgb(246, 204, 122)),
    (theme::SLATE, Color::Rgb(112, 162, 232)),
    (theme::SEA, Color::Rgb(112, 180, 162)),
    (theme::SAND, Color::Rgb(228, 204, 180)),
    (theme::RUST, Color::Rgb(222, 84, 64)),
    (theme::RUBRIC, Color::Rgb(238, 126, 140)),
];

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

/// The sky, deep blue overhead and paler down to the horizon.
const ZENITH: Color = rgb(24, 96, 196);
const HORIZON: Color = rgb(138, 188, 234);
/// The haze over everything far off.
const HAZE: Color = rgb(170, 192, 224);
/// The cloud in its own shade and in the sun.
const CLOUD: (Color, Color) = (rgb(176, 192, 222), rgb(250, 251, 253));
/// Fuji's snow and its rock, each in shade and in the sun.
const SNOW: (Color, Color) = (rgb(176, 192, 226), rgb(248, 250, 253));
const ROCK: (Color, Color) = (rgb(50, 56, 102), rgb(108, 114, 164));
/// Woods in shade and in the sun.
const WOODS: (Color, Color) = (rgb(20, 38, 28), rgb(74, 102, 58));
/// The roofs of the town, the palest the most common, and the lanes
/// between them.
const HOUSES: [Color; 6] = [
    rgb(242, 240, 238),
    rgb(224, 222, 220),
    rgb(222, 210, 192),
    rgb(188, 190, 196),
    rgb(128, 146, 174),
    rgb(158, 116, 98),
];
const LANE: Color = rgb(104, 106, 114);
/// Blossom deep in the trees, in shade and in the sun; the bark; a petal
/// on the wind.
const BLOSSOM: [Color; 3] = [rgb(170, 112, 144), rgb(232, 180, 200), rgb(253, 232, 240)];
const BARK: Color = rgb(62, 46, 50);
const PETAL: Color = rgb(255, 240, 246);
/// The pagoda: vermilion lacquer in shade and in the sun, white plaster,
/// the copper of its roofs gone green, the bronze of its spire, and the
/// gilt of the bells at the corners of its eaves.
const VERMILION: (Color, Color) = (rgb(124, 30, 30), rgb(222, 62, 42));
const PLASTER: Color = rgb(240, 236, 230);
const COPPER: (Color, Color) = (rgb(48, 70, 74), rgb(118, 144, 138));
const BRONZE: (Color, Color) = (rgb(40, 42, 48), rgb(132, 134, 140));
const GILT: Color = rgb(214, 178, 96);
/// The light of the morning over everything, which holds the whites down
/// a little.
const VEIL: Color = rgb(140, 146, 162);

/// What stands at a point of the pagoda.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    /// The bronze of the spire, with how much light it catches.
    Spire(f64),
    /// The copper of a roof, with how much light it catches.
    Roof(f64),
    /// The edge of a roof along its eaves, in the sun.
    Fascia,
    /// A bell at the corner of the eaves.
    Bell,
    /// The red brackets under the eaves, the ends of them catching the
    /// light.
    Bracket(bool),
    /// White plaster between the posts.
    Wall,
    /// A red post or beam.
    Post,
    /// A door, in shade.
    Door,
    /// The railing round a balcony, its top rail catching the light.
    Railing(bool),
}

impl Part {
    /// Its colour in the view.
    fn color(self, lit: bool) -> Color {
        let side = |color: Color| {
            if lit {
                color
            } else {
                mix(color, rgb(0, 0, 0), 0.14)
            }
        };
        match self {
            Part::Spire(light) => mix(BRONZE.0, BRONZE.1, light as f32),
            Part::Roof(light) => side(mix(COPPER.0, COPPER.1, light as f32)),
            Part::Fascia => side(rgb(178, 188, 180)),
            Part::Bell => GILT,
            Part::Bracket(true) => side(mix(VERMILION.0, VERMILION.1, 0.7)),
            Part::Bracket(false) => VERMILION.0,
            Part::Wall => side(PLASTER),
            Part::Post | Part::Railing(true) => side(VERMILION.1),
            Part::Railing(false) => side(mix(VERMILION.0, VERMILION.1, 0.55)),
            Part::Door => rgb(92, 38, 36),
        }
    }

    /// Which piece of the pagoda it belongs to, for the faint lines: the
    /// spire, the roofs, and the storeys between them.
    fn piece(self) -> u8 {
        match self {
            Part::Spire(_) => 0,
            Part::Roof(_) | Part::Fascia | Part::Bell => 1,
            _ => 2,
        }
    }

    /// Its colour in the faint lines behind the page.
    fn faint(self) -> Color {
        match self.piece() {
            2 => mix(NAVE, RUST, 0.3),
            _ => mix(NAVE, GRANITE, 0.26),
        }
    }
}

/// The pagoda's roofs from the top: where each rises from the storey above
/// it, how low its eaves come at the middle, how far they reach to either
/// side of it, and half the width of the storey above it, in the picture's
/// heights.
const ROOFS: [(f64, f64, f64, f64); 5] = [
    (0.168, 0.29, 0.34, 0.036),
    (0.357, 0.455, 0.355, 0.15),
    (0.548, 0.648, 0.375, 0.17),
    (0.722, 0.88, 0.405, 0.185),
    (0.99, 1.12, 0.43, 0.2),
];

/// The pagoda at `s` across from its middle and `v` down from the tip of
/// its spire, `pixel` being the size of a pixel: the jewel, the flame and
/// the nine rings of the spire over its dew basin, and five storeys of
/// white walls between red posts, each with a red railing round it, under
/// roofs whose eaves sweep up at the corners, red brackets beneath them
/// and a bell at each corner. The sun comes from the left.
fn pagoda(s: f64, v: f64, pixel: f64) -> Option<Part> {
    let across = s.abs();
    let least = pixel * 0.5;
    if !(0.0..ROOFS[4].1).contains(&v) || across > ROOFS[4].2 {
        return None;
    }
    let lit = if s < 0.0 { 1.0 } else { 0.6 };
    for &(top, eave, half, upper) in &ROOFS {
        // The roof falls steeply from the storey above it and runs out
        // flat to its corners, which its eaves sweep up to meet.
        let corner = top + (eave - top) * 0.62;
        let reach = ((across - upper) / (half - upper)).clamp(0.0, 1.0);
        let above = top + (corner - top) * (1.0 - (1.0 - reach).powi(2));
        let below = eave - (eave - corner) * (across / half).clamp(0.0, 1.0).powi(3);
        if across <= half && v >= above && v <= below {
            if below - v < pixel {
                return Some(Part::Fascia);
            }
            // The copper sheets run down the roof in seams.
            let seam = ((s / pixel).floor() as i64).rem_euclid(3) == 0;
            let light =
                lit * if seam { 0.55 } else { 0.75 } * (0.6 + 0.4 * (v - top) / (eave - top));
            return Some(Part::Roof(light));
        }
        if pixel < 0.02
            && (across - half * 0.98).abs() <= least
            && v > below
            && v < below + 2.0 * pixel
        {
            return Some(Part::Bell);
        }
        // The brackets under the eaves.
        let depth = (0.024_f64).max(pixel);
        if v > below && v <= below + depth && across < upper + (half - upper) * 0.7 {
            let end = ((s / pixel).floor() as i64).rem_euclid(2) == 0;
            return Some(Part::Bracket(end && v - below < depth * 0.6));
        }
    }
    let (basin, _, _, _) = ROOFS[0];
    if v < basin {
        let half: f64 = if v < 0.018 {
            0.011
        } else if v < 0.05 {
            0.017
        } else if v < basin - 0.026 {
            // The rings, one to every other pixel.
            if ((v / pixel).floor() as i64).rem_euclid(2) == 0 {
                0.024
            } else {
                0.008
            }
        } else {
            0.042
        };
        let half = half.max(least);
        return (across <= half).then(|| Part::Spire(0.25 + 0.6 * (0.5 - s / half * 0.5)));
    }
    for pair in ROOFS.windows(2) {
        let ((top, eave, ..), (foot, _, _, width)) = (pair[0], pair[1]);
        // The roof above hides the storey down to its corners.
        if v < top + (eave - top) * 0.62 || v >= foot {
            continue;
        }
        let rail = (0.034_f64).max(2.0 * pixel);
        if v >= foot - rail {
            if across > width + 0.024 {
                return None;
            }
            if v < foot - rail + pixel {
                return Some(Part::Railing(true));
            }
            let baluster = ((s / pixel).floor() as i64).rem_euclid(2) == 0;
            return Some(Part::Railing(baluster));
        }
        if across > width {
            return None;
        }
        // Posts at the corners and either side of the door.
        if width - across < pixel.max(0.012) || (across - width / 3.0).abs() < least.max(0.006) {
            return Some(Part::Post);
        }
        if across < width / 3.0 && v > top + (foot - rail - top) * 0.35 {
            return Some(Part::Door);
        }
        return Some(Part::Wall);
    }
    None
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

/// A blossom colour, from deep in the trees at 0 to in the sun at 1.
fn blossom(light: f64) -> Color {
    let light = light.clamp(0.0, 1.0);
    if light < 0.5 {
        mix(BLOSSOM[0], BLOSSOM[1], (light * 2.0) as f32)
    } else {
        mix(BLOSSOM[1], BLOSSOM[2], (light * 2.0 - 1.0) as f32)
    }
}

/// How many times wider than it is tall the picture is.
const ASPECT: f64 = 1.9;
/// How far down the picture the lists begin: a little of the town shows
/// above them.
const LISTS: f64 = 0.55;
/// Fuji's summit, in the picture.
const PEAK: (f64, f64) = (0.455, 0.2);
/// Where the plain at Fuji's foot begins.
const PLAIN: f64 = 0.468;
/// The top of the cherry trees on the slope below, across the picture, on
/// the left of the pagoda.
const TREES: [(f64, f64); 12] = [
    (-3.0, 0.45),
    (0.0, 0.46),
    (0.08, 0.48),
    (0.16, 0.52),
    (0.22, 0.56),
    (0.3, 0.58),
    (0.38, 0.61),
    (0.46, 0.64),
    (0.53, 0.69),
    (0.58, 0.76),
    (0.62, 0.9),
    (0.66, 1.05),
];
/// The top of the cherry trees round the pagoda, across from its middle in
/// the picture's heights: low in front of it, higher on either side.
const GROVE: [(f64, f64); 10] = [
    (-0.9, 1.05),
    (-0.62, 0.66),
    (-0.46, 0.72),
    (-0.34, 0.86),
    (-0.18, 0.92),
    (0.0, 0.94),
    (0.16, 0.86),
    (0.28, 0.72),
    (0.4, 0.66),
    (0.7, 0.6),
];

/// Where the tops of the cherry trees come at `a` across the picture and
/// `s` across from the pagoda's middle.
fn treetop(a: f64, s: f64) -> f64 {
    profile(&TREES, a).min(profile(&GROVE, s)).min(1.05)
}

/// A colour in the morning light, which holds the whites down a little.
fn morning(color: Color) -> Color {
    mix(mix(color, VEIL, 0.06), rgb(0, 0, 0), 0.05)
}

/// What a pixel of the view shows: a colour that holds still, or the open
/// sky, where the cloud drifts.
#[derive(Clone, Copy)]
enum Paint {
    Still(Color),
    Sky,
}

/// A view laid out: the size and horizon it was laid out for, and what
/// each pixel of it shows.
type Laid = ((u16, u16, u16), Vec<Paint>);

thread_local! {
    /// The view as last laid out: what holds still in it is worked out
    /// only once.
    static LAID: RefCell<Option<Laid>> = const { RefCell::new(None) };
}

/// Everything in the view, laid out for a screen `width` cells across
/// with the lists beginning a little below `horizon` rows down.
struct View {
    /// Pixels to the picture's height and to its width, where its left edge
    /// is, and where the pagoda's middle is.
    tall: f64,
    wide: f64,
    left: f64,
    axis: f64,
    clock: f64,
}

impl View {
    fn new(width: u16, horizon: u16, clock: f64) -> Self {
        let width = f64::from(width);
        // The home screen sets its lists 17/11 of `horizon` down.
        let lists = 2.0 * f64::from(horizon) * 17.0 / 11.0;
        let tall = (lists / LISTS).min(width * 1.08 / ASPECT).max(8.0);
        let wide = tall * ASPECT;
        let left = width / 2.0 - PEAK.0 * wide;
        // The pagoda keeps near the right edge, its eaves running off it,
        // but no nearer Fuji than eight tenths of the way across the picture.
        let axis = (width - 0.2 * wide).max(left + 0.8 * wide);
        Self {
            tall,
            wide,
            left,
            axis,
            clock,
        }
    }

    /// What the pixel `x` across and `row` down shows.
    fn lay(&self, x: f64, row: f64) -> Paint {
        match self.scene(x + 0.5, row + 0.5) {
            Paint::Still(color) => Paint::Still(morning(color)),
            Paint::Sky => Paint::Sky,
        }
    }

    /// The sky at the pixel `x` across and `row` down, with the cloud as it
    /// is now.
    fn air(&self, x: f64, row: f64) -> Color {
        let (x, y) = (x + 0.5, row + 0.5);
        let (a, b) = ((x - self.left) / self.wide, y / self.tall);
        morning(self.cloud(a, b, x, y).unwrap_or_else(|| self.sky(b)))
    }

    /// The nearest thing at `x`, `y` in pixels.
    fn scene(&self, x: f64, y: f64) -> Paint {
        let (a, b) = ((x - self.left) / self.wide, y / self.tall);
        let s = (x - self.axis) / self.tall;
        self.cherries(a, s, b, x, y)
            .or_else(|| pagoda(s, b, 1.0 / self.tall).map(|part| part.color(s < 0.0)))
            .or_else(|| self.cedars(s, b, x, y))
            .map_or_else(|| self.land(a, b, x, y), Paint::Still)
    }

    /// The cherry trees in bloom on the slope below, nearest of all: crowns
    /// of blossom, the nearer in front of the farther, each pale where the
    /// sun falls on it from up on the left and deeper pink in its own
    /// shade, and the branches dark in the gaps between them.
    fn cherries(&self, a: f64, s: f64, b: f64, x: f64, y: f64) -> Option<Color> {
        let top = treetop(a, s);
        let size = (0.075 * self.tall).max(2.5);
        if b < top - 1.3 * size / self.tall {
            return None;
        }
        // The crowns stand one to a square of a grid, each somewhere in its
        // square, and none reaches past the squares beside its own.
        let grid = size * 1.15;
        let (gx, gy) = ((x / grid).floor() as i64, (y / grid).floor() as i64);
        // The blossom grows in clusters, ragged at the edge of a crown.
        let ragged = 0.8 + 0.2 * noise2(x / 1.3, y / 1.3, 16);
        let mut nearest: Option<(f64, f64)> = None;
        for cy in gy - 1..=gy + 1 {
            for cx in gx - 1..=gx + 1 {
                let middle = (
                    (cx as f64 + 0.15 + 0.7 * hash(cx, cy, 13)) * grid,
                    (cy as f64 + 0.15 + 0.7 * hash(cx, cy, 14)) * grid,
                );
                if nearest.is_some_and(|(foot, _)| foot > middle.1) {
                    continue;
                }
                let down = middle.1 / self.tall;
                let across = (
                    (middle.0 - self.left) / self.wide,
                    (middle.0 - self.axis) / self.tall,
                );
                if down < treetop(across.0, across.1) {
                    continue;
                }
                let near = smoothstep(0.5, 1.1, down);
                let radius = size * (0.8 + 0.3 * hash(cx, cy, 15)) * (0.9 + 0.15 * near);
                let (u, w) = ((x - middle.0) / radius, (y - middle.1) / radius);
                let reach = u * u + w * w;
                if reach > ragged * ragged {
                    continue;
                }
                let out = (1.0 - reach).max(0.0).sqrt();
                nearest = Some((middle.1, -0.45 * u - 0.55 * w + 0.7 * out));
            }
        }
        let fine = noise2(x / 1.4, y / 1.4, 17);
        match nearest {
            Some((_, light)) => Some(blossom(0.3 + 0.5 * light + 0.2 * fine)),
            None if b > top + 0.02 => Some(mix(BARK, BLOSSOM[0], (0.2 + 0.3 * fine) as f32)),
            None => None,
        }
    }

    /// Cedars standing dark round the pagoda's foot, behind it, each rising
    /// to a point and lit on its left, the clumps of them falling away at
    /// their ends.
    fn cedars(&self, s: f64, b: f64, x: f64, y: f64) -> Option<Color> {
        let (from, to, foot) = if s < 0.0 {
            (-0.46, -0.1, 0.5)
        } else {
            (0.12, 0.7, 0.52)
        };
        if s < from - 0.2 || s > to + 0.2 || b < foot - 0.14 {
            return None;
        }
        let apart = 0.055;
        let near = (s / apart).floor() as i64;
        for tree in near - 2..=near + 2 {
            let middle = (tree as f64 + 0.3 + 0.4 * hash(tree, 0, 21)) * apart;
            let rise = smoothstep(from, from + 0.12, middle) * smoothstep(to, to - 0.12, middle);
            if rise <= 0.0 {
                continue;
            }
            let tip = foot - 0.02 - (0.03 + 0.08 * hash(tree, 1, 22)) * rise;
            let across = s - middle;
            if b >= tip && across.abs() <= (b - tip) * 0.42 {
                let leaf = noise2(x / 1.5, y / 1.5, 23);
                let light = if across < 0.0 { 0.28 } else { 0.06 };
                return Some(mix(WOODS.0, WOODS.1, (light + 0.25 * leaf) as f32));
            }
        }
        None
    }

    /// Everything beyond the trees and the pagoda: the town on the plain,
    /// the woods at Fuji's foot, Fuji and the far hills, or else the sky.
    fn land(&self, a: f64, b: f64, x: f64, y: f64) -> Paint {
        let plain = PLAIN + 0.005 * noise(a * 40.0, 31);
        if b >= plain {
            return Paint::Still(self.plain(a, b, x, y, plain));
        }
        self.fuji(a, b, x, y)
            .or_else(|| self.hills(a, b, x, y))
            .map_or(Paint::Sky, Paint::Still)
    }

    /// The plain: the woods at Fuji's foot, and the town beyond them,
    /// pale roofs packed close with groves among them, hazier the farther
    /// off they are.
    fn plain(&self, a: f64, b: f64, x: f64, y: f64, plain: f64) -> Color {
        let woods = 0.008 + 0.03 * smoothstep(0.12, 0.3, a) * smoothstep(0.9, 0.66, a);
        if b < plain + woods {
            let leaf = noise2(x / 2.0, y / 1.5, 32);
            return mix(
                mix(WOODS.0, WOODS.1, (0.15 + 0.4 * leaf) as f32),
                HAZE,
                0.35,
            );
        }
        let near = smoothstep(plain, 0.85, b);
        let grove = noise2(x / 4.0, y / 2.5, 33);
        let color = if grove > 0.7 - 0.06 * near {
            let leaf = noise2(x / 1.5, y / 1.5, 34);
            mix(WOODS.0, WOODS.1, (0.1 + 0.45 * leaf) as f32)
        } else {
            // Houses two or three pixels wide, each row set off from the
            // last, with a gap in shade here and there between them.
            let row = y.floor() as i64;
            let span = 2.0 + (hash(row, 1, 35) * 2.0).floor();
            let along = (x + hash(row, 0, 35) * span) / span;
            let house = along.floor() as i64;
            if along.fract() * span < 1.0 && hash(house, row, 37) < 0.4 {
                LANE
            } else {
                match hash(house, row, 36) {
                    roll if roll < 0.4 => HOUSES[0],
                    roll if roll < 0.6 => HOUSES[1],
                    roll if roll < 0.72 => HOUSES[2],
                    roll if roll < 0.82 => HOUSES[3],
                    roll if roll < 0.9 => HOUSES[4],
                    _ => HOUSES[5],
                }
            }
        };
        mix(color, HAZE, (0.4 - 0.3 * near) as f32)
    }

    /// Fuji: its snow down to a ragged line, deeper in the gullies that
    /// run down from the summit, bright on the side the sun is on and blue
    /// in the shade; the rock below it, and the haze over it all.
    fn fuji(&self, a: f64, b: f64, x: f64, y: f64) -> Option<Color> {
        let d = a - PEAK.0;
        let (half, foot) = if d < 0.0 { (0.4, PLAIN) } else { (0.3, 0.44) };
        if d.abs() > half + 0.04 {
            return None;
        }
        // The summit's crater is flat across; below it the slopes fall
        // steeply and run out gently.
        let crater = 0.02;
        let t = ((d.abs() - crater) / (half - crater)).clamp(0.0, 1.0);
        let rough = 0.004 * noise(a * 150.0, 41) * (1.0 - t);
        let top = PEAK.1 - rough + (foot - PEAK.1) * (1.0 - (1.0 - t).powf(1.6));
        if b < top {
            return None;
        }
        // The gullies, by their bearing from the summit.
        let bearing = (d * ASPECT).atan2(b - PEAK.1 + 0.04);
        let gully = noise(bearing * 12.0 + 4.0, 42);
        let streak = noise(bearing * 36.0, 43);
        let side = smoothstep(-0.03, 0.08, d);
        let snowline = PEAK.1 + 0.09 + 0.07 * gully * gully + 0.025 * streak - 0.02 * side;
        let shade = 0.55 * side + 0.3 * smoothstep(0.45, 0.2, streak);
        let color = if b < snowline {
            mix(SNOW.1, SNOW.0, shade as f32)
        } else {
            let low = smoothstep(snowline, foot, b);
            let rock = mix(ROCK.1, ROCK.0, (0.2 + 0.6 * shade) as f32);
            let grain = 0.15 * noise2(x / 2.0, y / 1.5, 44);
            mix(rock, WOODS.0, (0.55 * low + grain) as f32)
        };
        Some(mix(
            color,
            HAZE,
            (0.14 + 0.2 * smoothstep(PEAK.1, foot, b)) as f32,
        ))
    }

    /// The far hills: low on the left behind the plain, and higher on the
    /// right beyond Fuji's foot, blue in the haze.
    fn hills(&self, a: f64, b: f64, x: f64, y: f64) -> Option<Color> {
        let right = 0.425 + 0.018 * noise(a * 8.0, 51) + 0.006 * noise(a * 30.0, 52);
        let left = PLAIN - 0.008 - 0.008 * noise(a * 10.0, 53);
        let top = if a > PEAK.0 { right } else { left };
        if b < top {
            return None;
        }
        let shade = 0.25 * noise2(x / 3.0, y / 2.0, 54) + 0.4 * smoothstep(top, PLAIN, b);
        Some(mix(HAZE, rgb(70, 92, 132), (0.4 + shade) as f32))
    }

    /// The bank of cloud lying low on the left, behind Fuji, its heads lit
    /// and its foot in shade, changing its shape slowly.
    fn cloud(&self, a: f64, b: f64, x: f64, y: f64) -> Option<Color> {
        let fade = smoothstep(0.32, 0.12, a);
        if fade <= 0.0 {
            return None;
        }
        // Heads of cloud, each rounded, of many sizes, rising out of the
        // bank and drifting very slowly to the right.
        let drift = self.clock * 0.004;
        let mut height = 0.04 + 0.03 * noise(a * 6.0 - drift, 61);
        for (count, rise, salt) in [(9.0, 0.05, 62), (21.0, 0.03, 64)] {
            let at = a * count - drift * count / 6.0;
            let head = (1.0 - (2.0 * at.rem_euclid(1.0) - 1.0).powi(2))
                .max(0.0)
                .sqrt();
            height += rise * head * noise(at.floor() + 0.5, salt);
        }
        let top = PLAIN - 0.005 - fade * height;
        if b < top {
            return None;
        }
        let lit = smoothstep(top + 0.07, top + 0.005, b);
        let puff = noise2(x / 3.0 + self.clock * 0.02, y / 2.0, 63);
        Some(mix(CLOUD.0, CLOUD.1, (0.2 + 0.6 * lit + 0.2 * puff) as f32))
    }

    /// The sky, deep blue overhead and paler down to the horizon.
    fn sky(&self, b: f64) -> Color {
        mix(
            ZENITH,
            HORIZON,
            (b / PLAIN).clamp(0.0, 1.0).powf(1.5) as f32,
        )
    }

    /// Petals drifting down from the trees on the wind, a pixel each,
    /// over `pixels`, `width` across and `rows` down.
    fn petals(&self, pixels: &mut [Color], width: usize, rows: usize) {
        let (wide, high) = (width as f64, rows as f64);
        let from = 0.42 * self.tall;
        if from >= high {
            return;
        }
        let fall = high - from;
        let count = (wide * fall / 260.0).ceil() as i64;
        let t = self.clock;
        for i in 0..count {
            let roll = |k: i64| hash(i, k, 71);
            let down = 0.6 + 0.6 * roll(0);
            let wind = 0.8 + 0.8 * roll(1);
            let y = from + (roll(2) * fall + t * down).rem_euclid(fall);
            let sway = 1.5 * (t * (0.5 + 0.4 * roll(4)) + roll(5) * 6.3).sin();
            let x = (roll(3) * (wide + 24.0) + t * wind).rem_euclid(wide + 24.0) - 12.0 + sway;
            if x < 0.0 || x >= wide {
                continue;
            }
            let at = y.floor() as usize * width + x.floor() as usize;
            if let Some(pixel) = pixels.get_mut(at) {
                *pixel = mix(*pixel, PETAL, 0.85);
            }
        }
    }
}

/// Paints the view of Fuji over the whole of `area`, the lists beginning a
/// little below `horizon` rows down, in its own colours.
pub fn panorama(frame: &mut Frame, area: Rect, horizon: u16, clock: f64) {
    if area.width < 24 || area.height < 6 {
        return;
    }
    let horizon = horizon.min(area.height - 1);
    let view = View::new(area.width, horizon, clock);
    let (width, rows) = (usize::from(area.width), 2 * usize::from(area.height));
    let key = (area.width, area.height, horizon);
    let place = |i: usize| ((i % width) as f64, (i / width) as f64);
    let mut pixels: Vec<Color> = LAID.with_borrow_mut(|laid| {
        if laid.as_ref().is_none_or(|(at, _)| *at != key) {
            let paints = (0..rows * width)
                .map(|i| {
                    let (x, row) = place(i);
                    view.lay(x, row)
                })
                .collect();
            *laid = Some((key, paints));
        }
        let Some((_, paints)) = laid.as_ref() else {
            return Vec::new();
        };
        paints
            .iter()
            .enumerate()
            .map(|(i, paint)| match *paint {
                Paint::Still(color) => color,
                Paint::Sky => {
                    let (x, row) = place(i);
                    view.air(x, row)
                }
            })
            .collect()
    });
    if pixels.len() < rows * width {
        return;
    }
    view.petals(&mut pixels, width, rows);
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

/// Faint lines behind the page: the pagoda on the right and Fuji on the
/// left, its snow in dots, over a drift of blossom along the foot, each
/// drawn as its outline in Braille dots.
pub fn draw(frame: &mut Frame, area: Rect, _clock: f64) {
    if area.width < 24 || area.height < 8 {
        return;
    }
    let (wide, high) = (2.0 * f64::from(area.width), 4.0 * f64::from(area.height));
    let ground = high - 3.0;
    let mut canvas = Braille::new(area);
    // The pagoda, its lowest roof standing on the blossom.
    let size = (high * 0.8 / ROOFS[4].0).min(wide * 0.4 / ROOFS[4].2 / 2.0);
    let middle = (wide - size * ROOFS[4].2 - 4.0).floor() + 0.5;
    let top = ground - size * ROOFS[4].0;
    for piece in 0..3 {
        canvas.outline(
            (middle - size * ROOFS[4].2, top),
            (middle + size * ROOFS[4].2, ground),
            |x, y| {
                let (s, v) = (
                    (f64::from(x) + 0.5 - middle) / size,
                    (f64::from(y) + 0.5 - top) / size,
                );
                pagoda(s, v, 1.0 / size)
                    .filter(|part| part.piece() == piece)
                    .map(|part| (part.faint(), false))
            },
        );
    }
    // Fuji, its snow in every other dot.
    let height = (high * 0.36).min(wide * 0.12);
    let peak = (wide * 0.06 + height * 1.7, ground - height);
    let line = mix(NAVE, IVORY, 0.2);
    canvas.outline(
        (peak.0 - height * 1.9, peak.1),
        (peak.0 + height * 1.9, ground),
        |x, y| {
            let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            let t = (((px - peak.0).abs() - height * 0.1) / (height * 1.75)).clamp(0.0, 1.0);
            let slope = peak.1 + height * (1.0 - (1.0 - t).powf(1.6));
            if t >= 1.0 || py < slope || py > ground {
                return None;
            }
            let snow = py < peak.1 + height * 0.32 && (x + y) % 2 == 0;
            Some((line, snow))
        },
    );
    // The blossom: clumps of dots along the foot.
    let pink = mix(NAVE, RUBRIC, 0.32);
    let y = ground.ceil() as i32 + 1;
    for x in 0..wide as i32 {
        for dy in 0..2 {
            if noise(f64::from(x) / 5.0, 91 + dy as u64) > 0.5
                && hash(i64::from(x), i64::from(dy), 92) < 0.7
            {
                canvas.dot(x, y - dy, pink);
            }
        }
    }
    canvas.render(frame.buffer_mut());
}
