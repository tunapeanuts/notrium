//! Edinburgh behind the page, for the Edinburgh theme. The home screen has
//! the whole view at the end of a summer evening: the castle on its black
//! crag a little left of the middle, the trees of the gardens at its foot
//! with a Gothic spire rising out of them, the clock tower of the station
//! hotel standing in front on the right, the low sun warming every sandstone
//! face, and the roofs of the town below in the shade, where the lists lie.
//! The page has the castle on its rock along the foot on the left and the
//! clock tower on the right, in faint lines.
//!
//! The home view is laid half a cell at a time in its own colours, which the
//! palette leaves as they are. Nothing blinks: the clouds drift too slowly
//! to see them move, the flag stirs, and the clock keeps the time.

use std::f64::consts::TAU;

use ratatui::{Frame, layout::Rect, style::Color};
use time::OffsetDateTime;

use super::braille::Braille;
use crate::theme::{self, GOLD, GRANITE, NAVE, SAND, SLATE, mix};

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

// The evening sky, from overhead down to the glow on the horizon, and its
// clouds, blue-grey with their undersides lit.
const ZENITH: Color = rgb(46, 74, 114);
const HIGH: Color = rgb(88, 124, 162);
const LOW: Color = rgb(178, 170, 160);
const GLOW: Color = rgb(228, 190, 140);
const CLOUD: Color = rgb(104, 116, 140);
const CLOUD_LIT: Color = rgb(236, 202, 156);
/// The air between here and the far side of the town.
const HAZE: Color = rgb(190, 176, 160);
const HILLS: Color = rgb(112, 120, 138);
/// The ground where nothing else stands: the gardens in shade.
const GARDEN: Color = rgb(40, 56, 44);
const LEAF: (Color, Color) = (rgb(44, 70, 50), rgb(122, 150, 80));

/// What stands at a point of the castle, the crag, the spire or the tower,
/// with how much of the evening light falls on it, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Crag(f64),
    Grass(f64),
    Stone(f64),
    /// Sandstone gone black with soot, as the spire's.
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
    /// Its colour in the evening view.
    fn paint(self) -> Color {
        match self {
            Part::Crag(l) => mix(rgb(54, 52, 56), rgb(124, 110, 98), l as f32),
            Part::Grass(l) => mix(rgb(66, 94, 56), rgb(140, 158, 86), l as f32),
            Part::Stone(l) => mix(rgb(84, 78, 76), rgb(186, 160, 126), l as f32),
            Part::Soot(l) => mix(rgb(52, 48, 48), rgb(118, 104, 92), l as f32),
            Part::Roof(l) => mix(rgb(64, 70, 82), rgb(124, 126, 132), l as f32),
            Part::Window(false) => rgb(66, 62, 64),
            Part::Window(true) => rgb(240, 200, 128),
            Part::Pole => rgb(72, 72, 78),
            Part::Flag(false) => rgb(54, 90, 164),
            Part::Flag(true) => rgb(228, 230, 238),
            Part::Face => rgb(238, 230, 206),
            Part::Hand => rgb(44, 40, 42),
        }
    }

    /// Its colour in the faint lines behind the page.
    fn faint(self) -> Color {
        match self {
            Part::Crag(_) | Part::Grass(_) => mix(NAVE, GRANITE, 0.2),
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

/// The height of a profile of `(across, up)` points at `x`, joined straight.
fn profile(points: &[(f64, f64)], x: f64) -> f64 {
    points
        .windows(2)
        .find(|pair| x >= pair[0].0 && x <= pair[1].0)
        .map_or(0.0, |pair| {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            y0 + (y1 - y0) * (x - x0) / (x1 - x0)
        })
}

/// The castle's crag from its west foot to its east, in units of the
/// castle's height: low and long on the left, sheer on the right.
const CRAG: [(f64, f64); 12] = [
    (0.00, 0.00),
    (0.20, 0.09),
    (0.45, 0.22),
    (0.75, 0.34),
    (1.05, 0.43),
    (1.40, 0.48),
    (1.80, 0.51),
    (2.20, 0.53),
    (2.42, 0.51),
    (2.55, 0.37),
    (2.66, 0.16),
    (2.80, 0.00),
];
/// How many times wider than it is tall the castle on its crag stands.
const CASTLE_WIDE: f64 = 2.8;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A curtain wall, crenellated.
    Wall,
    /// A long range under a pitched slate roof.
    Hall,
    /// A tall block, crenellated, with rows of windows.
    Keep,
    /// The half-moon battery: a wall rounded at its east end.
    Battery,
    /// A slender tower with a pointed cap.
    Turret,
}

/// The buildings on the crag, west to east, as `(from, to, top, kind)` in
/// units of the castle's height; turrets last, as they stand in front.
const BLOCKS: [(f64, f64, f64, Kind); 10] = [
    (0.55, 0.95, 0.44, Kind::Wall),
    (0.90, 1.38, 0.64, Kind::Hall),
    (1.38, 1.60, 0.60, Kind::Wall),
    (1.60, 1.96, 0.72, Kind::Hall),
    (1.96, 2.34, 0.76, Kind::Keep),
    (2.34, 2.62, 0.62, Kind::Battery),
    (1.74, 1.80, 0.80, Kind::Turret),
    (2.02, 2.08, 0.84, Kind::Turret),
    (2.26, 2.32, 0.87, Kind::Turret),
    (2.47, 2.53, 0.70, Kind::Turret),
];
/// Where the flagpole stands, and how high it reaches.
const FLAGPOLE: (f64, f64) = (2.16, 0.95);

/// The castle on its crag: its west foot `left` pixels across, `size`
/// pixels high to the tip of its flagpole's lower part.
struct Castle {
    left: f64,
    size: f64,
}

impl Castle {
    fn right(&self) -> f64 {
        self.left + CASTLE_WIDE * self.size
    }

    /// What stands `x` pixels across and `up` pixels above the crag's foot.
    fn at(&self, x: f64, up: f64, clock: f64) -> Option<Part> {
        let size = self.size;
        let (lx, ly) = ((x - self.left) / size, up / size);
        if !(0.0..=CASTLE_WIDE).contains(&lx) || up < 0.0 {
            return None;
        }
        if let Some(part) = flag(
            self.left + FLAGPOLE.0 * size,
            0.76 * size,
            FLAGPOLE.1 * size,
        )
        .at(x, up, clock)
        {
            return Some(part);
        }
        let pixel = (x.floor() as i64, up.floor() as i64);
        let facet = hash((lx * 14.0).floor() as i64, 0, 9);
        let rock = profile(&CRAG, lx) + 0.025 * (facet - 0.5) * smoothstep(0.6, 1.2, lx);
        for &(from, to, top, kind) in BLOCKS.iter().rev() {
            // At least a pixel across, however small the castle.
            let middle = (from + to) / 2.0 * size + self.left;
            let half = ((to - from) / 2.0 * size).max(0.6);
            let (x0, x1) = (middle - half, middle + half);
            if x < x0 || x >= x1 || ly < rock - 0.04 {
                continue;
            }
            let along = (x - x0) / (x1 - x0);
            let light = if along > 0.68 {
                0.85
            } else if along < 0.12 {
                0.3
            } else {
                0.55
            };
            let column = (x - x0).floor() as i64;
            match kind {
                Kind::Hall => {
                    let eave = top - 0.13;
                    if ly > eave {
                        let ridge = eave + (top - eave) * (1.0 - (2.0 * along - 1.0).abs());
                        if ly <= ridge {
                            return Some(Part::Roof(if along > 0.5 { 0.7 } else { 0.25 }));
                        }
                        continue;
                    }
                    let row = ((eave * size - up).floor() as i64).max(0);
                    if column % 3 == 1 && row % 3 == 1 && ly > rock + 0.06 {
                        return Some(Part::Window(hash(pixel.0, pixel.1, 3) < 0.18));
                    }
                    return Some(Part::Stone(light));
                }
                Kind::Turret => {
                    let cap = top - 0.1;
                    if ly > top {
                        continue;
                    }
                    if ly > cap {
                        let narrow = 1.0 - (ly - cap) / 0.1;
                        if (x - middle).abs() > half * narrow + 0.2 {
                            continue;
                        }
                        return Some(Part::Roof(0.4));
                    }
                    return Some(Part::Stone(light));
                }
                Kind::Wall | Kind::Keep | Kind::Battery => {
                    let mut top = top;
                    if kind == Kind::Battery && along > 0.75 {
                        top -= 0.12 * ((along - 0.75) / 0.25).powi(2);
                    }
                    if ly > top {
                        continue;
                    }
                    // Crenellations along the top pixel.
                    if (top * size - up) < 1.0 && column % 2 == 1 {
                        continue;
                    }
                    if kind == Kind::Keep {
                        let row = ((top * size - up).floor() as i64).max(0);
                        if column % 3 == 1 && row % 3 == 2 && ly > rock + 0.06 {
                            return Some(Part::Window(hash(pixel.0, pixel.1, 5) < 0.22));
                        }
                    }
                    return Some(Part::Stone(light));
                }
            }
        }
        if ly > rock {
            return None;
        }
        // The crag: lit where it faces the evening sun in the west, darker
        // as it goes down into shadow, streaked; grass where it lies gentle.
        let slope = (profile(&CRAG, lx + 0.03) - profile(&CRAG, lx - 0.03)) / 0.06;
        let depth = (rock - ly) * size;
        let streak = hash(pixel.0, pixel.1 / 3, 7) - 0.5;
        if lx < 1.3 && (depth < 1.3 && slope.abs() < 0.9 || depth < 0.12 * size) {
            return Some(Part::Grass(0.45 + 0.4 * streak));
        }
        let facing = if slope < -0.4 {
            0.6
        } else {
            0.22 + 0.28 * facet
        };
        let ledge = if depth < 1.0 { 0.25 } else { 0.0 };
        let light = facing * (1.0 - 0.6 * (depth / (rock * size).max(1.0))) + 0.14 * streak + ledge;
        Some(Part::Crag(light.clamp(0.0, 1.0)))
    }
}

/// A flagpole `x` pixels across, from `from` to `to` pixels up, flying a
/// saltire that stirs in the wind.
struct Flagpole {
    x: f64,
    from: f64,
    to: f64,
}

fn flag(x: f64, from: f64, to: f64) -> Flagpole {
    Flagpole { x, from, to }
}

impl Flagpole {
    fn at(&self, x: f64, up: f64, clock: f64) -> Option<Part> {
        let reach = (self.to - self.from).max(2.0);
        let (wide, high) = ((reach * 0.75).max(2.0), (reach * 0.45).max(1.5));
        let across = x - self.x - 0.5;
        if across.abs() < 0.5 && up >= self.from && up <= self.to {
            return Some(Part::Pole);
        }
        if across < 0.5 || across > 0.5 + wide {
            return None;
        }
        let fx = (across - 0.5) / wide;
        let wave = 0.45 * (clock * 0.9 - fx * 4.0).sin() * fx;
        let fy = (self.to - up - wave) / high;
        if !(0.0..1.0).contains(&fy) {
            return None;
        }
        let cross = (fx - fy).abs() < 0.22 || (fx + fy - 1.0).abs() < 0.22;
        // Too small a flag to show its cross flies plain blue.
        Some(Part::Flag(cross && wide >= 5.0))
    }
}

/// The hotel's clock tower, `middle` pixels across and `size` pixels high
/// from the street to the top of its cupola; its foot runs on down out of
/// sight behind the roofs.
struct Tower {
    middle: f64,
    size: f64,
    /// The hour and minute its clock shows.
    time: (u8, u8),
}

impl Tower {
    fn at(&self, x: f64, up: f64) -> Option<Part> {
        let size = self.size;
        let (dx, ly) = (x - self.middle, up / size);
        let half = (0.12 * size).max(2.5);
        if ly > 1.0 {
            // A finial on the dome.
            return (dx.abs() < 0.5 && ly < 1.05).then_some(Part::Pole);
        }
        let light = if dx > half * 0.35 {
            0.66
        } else if dx < -half * 0.6 {
            0.2
        } else {
            0.42
        };
        if ly > 0.9 {
            // The cupola, a dome of slate.
            let t = (ly - 0.9) / 0.1;
            let reach = half * 0.7 * (1.0 - t * t).max(0.0).sqrt();
            let lit = if dx > 0.0 { 0.7 } else { 0.3 };
            return (dx.abs() <= reach.max(0.5)).then_some(Part::Roof(lit));
        }
        if ly > 0.84 {
            // The stage below it, narrower, with a pinnacle at each corner.
            if dx.abs() <= half * 0.78 {
                return Some(Part::Stone(light));
            }
            let pinnacle = (dx.abs() - half + 0.3).abs() < 0.55 && ly < 0.94;
            return pinnacle.then_some(Part::Stone(light));
        }
        if dx.abs() > half * if ly > 0.7 { 1.1 } else { 1.0 } {
            return None;
        }
        // Cornices between the stages.
        let band = |at: f64| (up - at * size).abs() < 0.5;
        if band(0.7) || band(0.84) || band(0.36) {
            return Some(Part::Stone(light * 0.5));
        }
        if ly > 0.7 {
            // The clock, keeping the time.
            let radius = (0.065 * size).max(2.2);
            let (cx, cy) = (dx, up - 0.77 * size);
            let distance = cx.hypot(cy);
            if distance <= radius {
                let (hour, minute) = self.time;
                let minutes = f64::from(minute) / 60.0;
                let hours = (f64::from(hour % 12) + minutes) / 12.0;
                let near = |turn: f64, reach: f64| {
                    let (sin, cos) = (turn * TAU).sin_cos();
                    let along = cx * sin + cy * cos;
                    (0.0..=reach * radius).contains(&along) && (cx * cos - cy * sin).abs() < 0.55
                };
                let hand = near(minutes, 0.9) || near(hours, 0.6);
                let rim = distance > radius - 0.7;
                return Some(match (hand, rim) {
                    (true, _) => Part::Hand,
                    (false, true) => Part::Stone(0.2),
                    _ => Part::Face,
                });
            }
            return Some(Part::Stone(light));
        }
        // Narrow windows in two columns, a storey apart.
        let storey = ((0.68 * size - up).floor() as i64).rem_euclid(4);
        if ly < 0.66 && (dx.abs() - half * 0.45).abs() < 0.5 && storey == 1 {
            let lit = hash(x.floor() as i64, up.floor() as i64, 11) < 0.12;
            return Some(Part::Window(lit));
        }
        Some(Part::Stone(light))
    }
}

/// The Gothic spire among the trees of the gardens, black with soot,
/// `middle` pixels across and `size` pixels high.
struct Spire {
    middle: f64,
    size: f64,
}

impl Spire {
    fn at(&self, x: f64, up: f64) -> Option<Part> {
        let (dx, ly) = (x - self.middle, up / self.size);
        if !(0.0..=1.0).contains(&ly) {
            return None;
        }
        let size = self.size;
        // Stages narrowing upward, the last drawn out into the needle, with
        // a pinnacle at the corners of each and crockets up its edges.
        const STAGES: [(f64, f64); 4] = [(0.0, 0.11), (0.3, 0.08), (0.5, 0.06), (0.66, 0.045)];
        let (index, &(from, wide)) = STAGES
            .iter()
            .enumerate()
            .rev()
            .find(|(_, stage)| ly >= stage.0)
            .unwrap_or((0, &STAGES[0]));
        let width = if index + 1 == STAGES.len() {
            wide * (1.0 - (ly - from) / (1.0 - from))
        } else {
            wide
        } * size;
        let crocket = (up.floor() as i64).rem_euclid(3) == 0 && ly > 0.3 && width >= 2.5;
        let light = if dx > 0.0 { 0.62 } else { 0.3 };
        if dx.abs() <= width.max(0.5) + if crocket { 0.6 } else { 0.0 } {
            // The open arch of the canopy at its foot, in shadow.
            if ly > 0.04 && ly < 0.2 && dx.abs() < width * 0.45 {
                return Some(Part::Soot(0.05));
            }
            return Some(Part::Soot(light));
        }
        let pinnacle = index > 0
            && index + 1 < STAGES.len()
            && ly < from + 0.07
            && (dx.abs() - STAGES[index - 1].1 * size).abs() < 0.6;
        pinnacle.then_some(Part::Soot(light))
    }
}

/// A row of town houses, `base` pixel rows down, as `(from, to, eave,
/// ridge, pitched, tone, chimney, salt)`.
struct House {
    from: f64,
    to: f64,
    eave: f64,
    ridge: f64,
    pitched: bool,
    tone: Color,
    chimney: f64,
    salt: u64,
}

impl House {
    /// The row where its roof starts at `x`.
    fn top(&self, x: f64) -> f64 {
        if self.pitched {
            let along = (x - self.from) / (self.to - self.from);
            self.ridge + (self.eave - self.ridge) * (2.0 * along - 1.0).abs()
        } else {
            self.ridge
        }
    }

    /// Its colour at `x` across and `row` down, and whether that is a
    /// lit window, which keeps its glow in the shade of the street.
    fn at(&self, x: f64, row: f64, scale: f64) -> Option<(Color, bool)> {
        let top = self.top(x);
        let stack = (x - self.chimney).abs() < 0.5 * scale.max(1.0);
        if stack && row >= top - 2.0 * scale && row < top {
            let pot = row < top - 1.6 * scale;
            return Some((
                if pot {
                    rgb(156, 96, 76)
                } else {
                    rgb(120, 104, 92)
                },
                false,
            ));
        }
        if row < top {
            return None;
        }
        let along = (x - self.from) / (self.to - self.from);
        // The last of the sun along the ridges.
        let rim = row < top + 1.0;
        if row < self.eave {
            let roof = Part::Roof(if along > 0.5 { 0.55 } else { 0.2 }).paint();
            return Some((if rim { mix(roof, GLOW, 0.5) } else { roof }, false));
        }
        let (column, storey) = (
            (x - self.from).floor() as i64,
            (row - self.eave).floor() as i64,
        );
        if column % 3 == 1 && storey % 4 == 1 && x < self.to - 1.0 {
            if hash(x.floor() as i64, row.floor() as i64, self.salt) < 0.12 {
                return Some((Part::Window(true).paint(), true));
            }
            return Some((mix(self.tone, rgb(24, 22, 26), 0.3), false));
        }
        Some((mix(self.tone, GLOW, if rim { 0.4 } else { 0.0 }), false))
    }
}

/// A row of houses across `width` pixels with their eaves about `base`
/// rows down, `scale` times the size of the farthest.
fn street(width: f64, base: f64, scale: f64, salt: u64) -> Vec<House> {
    const TONES: [Color; 5] = [
        rgb(168, 146, 116),
        rgb(184, 160, 124),
        rgb(150, 132, 110),
        rgb(194, 172, 138),
        rgb(160, 140, 120),
    ];
    let mut houses = Vec::new();
    let mut x = -hash(0, 0, salt) * 4.0 * scale;
    let mut i = 0;
    while x < width {
        let roll = |n: u64| hash(i, n as i64, salt);
        let wide = scale * (4.5 + 5.0 * roll(1));
        let eave = base - scale * (0.5 + 2.0 * roll(2));
        let pitched = roll(3) < 0.6;
        let ridge = eave - scale * if pitched { 1.2 + 1.2 * roll(4) } else { 1.0 };
        houses.push(House {
            from: x,
            to: x + wide,
            eave,
            ridge,
            pitched,
            tone: TONES[(roll(5) * TONES.len() as f64) as usize % TONES.len()],
            chimney: x + wide * (0.2 + 0.6 * roll(6)),
            salt: salt ^ i as u64,
        });
        x += wide;
        i += 1;
    }
    houses
}

/// Everything in the evening view, laid out for a screen `width` cells
/// across and `rows` rows down, `horizon` rows of it sky.
struct View {
    width: f64,
    /// Pixel rows: two to a row of the screen.
    pixels: f64,
    horizon: f64,
    clock: f64,
    /// The pixel row of the crag's foot and the tower's, behind the roofs
    /// a little above the lists, and of the spire's among the trees.
    foot: f64,
    garden: f64,
    castle: Castle,
    tower: Tower,
    spire: Option<Spire>,
    /// Trees as `(across, row, radius)`, the far ones first.
    trees: Vec<(f64, f64, f64)>,
    /// Rows of houses, the nearest first, with how hazy each is.
    streets: Vec<(Vec<House>, f64, f32)>,
}

impl View {
    fn new(width: u16, rows: u16, horizon: u16, clock: f64) -> Self {
        let width = f64::from(width);
        let pixels = 2.0 * f64::from(rows);
        let horizon = 2.0 * f64::from(horizon);
        // The lists begin about half as far again below the top as the
        // horizon; the crag stands on ground just above them, its foot
        // hidden behind the roofs, so the castle can stand tall.
        let foot = (horizon * 1.45).min(pixels - 2.0);
        let garden = horizon + (foot - horizon) * 0.5;
        let size = ((foot - horizon * 0.2) / 1.05)
            .min(width * 0.5 / CASTLE_WIDE)
            .max(6.0);
        let castle = Castle {
            left: width * 0.36 - size * CASTLE_WIDE / 2.0,
            size,
        };
        let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
        let tower = Tower {
            // On a pixel's middle, so that it stands even.
            middle: (width * 0.85).max(castle.right() + 6.0).floor() + 0.5,
            size: (foot - horizon * 0.32).min(size * 1.4),
            time: (now.hour(), now.minute()),
        };
        let spire = (castle.left > 10.0).then(|| Spire {
            middle: (castle.left * 0.5).floor() + 0.5,
            size: (garden - horizon * 0.25).min(size * 0.9),
        });
        let grow = (horizon / 30.0).clamp(0.8, 2.4);
        let mut trees = Vec::new();
        let gardens = castle.right() + size * 0.15;
        for (row, at) in [-0.5, 0.5].into_iter().enumerate() {
            let mut x = -grow;
            let mut i = 0;
            while x < gardens {
                let radius = grow * (1.3 + 1.8 * hash(i, row as i64, 21).powi(2));
                let centre = foot + radius * at + grow * 2.0 * hash(i, row as i64, 25);
                trees.push((x, centre, radius));
                x += radius * (1.1 + 0.9 * hash(i, row as i64, 22));
                i += 1;
            }
        }
        let land = (pixels - foot).max(2.0);
        let scale = (land / 16.0).clamp(0.7, 2.0);
        // The far roofs stand off the crag: beside it, and in the gardens.
        let (crag_from, crag_to) = (castle.left + size * 0.3, castle.right() - size * 0.1);
        let mut far = street(width, horizon + (foot - horizon) * 0.6, scale, 33);
        far.retain(|house| house.to < crag_from || house.from > crag_to);
        let streets = vec![
            (street(width, foot + land * 0.7, scale * 1.7, 31), 0.0, 0.6),
            (
                street(width, foot + land * 0.35, scale * 1.3, 32),
                0.05,
                0.5,
            ),
            (far, 0.2, 0.5),
        ];
        Self {
            width,
            pixels,
            horizon,
            clock,
            foot,
            garden,
            castle,
            tower,
            spire,
            trees,
            streets,
        }
    }

    /// The sky at `x` pixels across and `row` pixel rows down: deep blue
    /// overhead, warming to the glow along the horizon, with long clouds
    /// drifting east, lit from below.
    fn sky(&self, x: f64, row: f64) -> Color {
        let t = (row / self.horizon).clamp(0.0, 1.0);
        let mut color = if t < 0.5 {
            mix(ZENITH, HIGH, (t / 0.5) as f32)
        } else if t < 0.84 {
            mix(HIGH, LOW, ((t - 0.5) / 0.34) as f32)
        } else {
            mix(LOW, GLOW, ((t - 0.84) / 0.16) as f32)
        };
        let span = self.width * 1.6;
        let mut density: f64 = 0.0;
        let mut underside: f64 = 0.0;
        for (cx, cy, reach, thick) in [
            (0.70, 0.42, 0.22, 0.09),
            (0.18, 0.24, 0.15, 0.07),
            (0.94, 0.16, 0.10, 0.06),
            (0.42, 0.62, 0.12, 0.05),
        ] {
            let centre = (cx * self.width + self.clock * 0.015 + self.width * 0.3).rem_euclid(span)
                - self.width * 0.3;
            let along = (x - centre) / (reach * self.width);
            let across = (row - cy * self.horizon) / (thick * self.horizon).max(1.5);
            let here = smoothstep(1.0, 0.25, (along * along + across * across).sqrt());
            if here > density {
                density = here;
                underside = smoothstep(-0.6, 1.0, across);
            }
        }
        if density > 0.0 {
            let lit = (underside * (0.4 + 0.6 * t)).clamp(0.0, 1.0);
            color = mix(
                color,
                mix(CLOUD, CLOUD_LIT, lit as f32),
                (0.85 * density) as f32,
            );
        }
        color
    }

    /// The colour of the pixel `x` across and `row` down: the nearest
    /// thing standing there.
    fn pixel(&self, x: f64, row: f64) -> Color {
        let (x, row) = (x + 0.5, row + 0.5);
        let scale = |i: usize| [1.7, 1.3, 1.0][i];
        let house = |i: usize| {
            let (houses, haze, shade) = &self.streets[i];
            houses
                .iter()
                .find(|house| x >= house.from && x < house.to)
                .and_then(|house| house.at(x, row, scale(i)))
                .map(|(color, lit)| {
                    let shaded = if lit { color } else { mix(color, NAVE, *shade) };
                    mix(shaded, HAZE, *haze as f32)
                })
        };
        if let Some(color) = house(0) {
            return color;
        }
        if let Some(part) = self.tower.at(x, self.foot - row) {
            return mix(part.paint(), HAZE, 0.04);
        }
        if let Some(color) = house(1) {
            return color;
        }
        for &(cx, cy, radius) in self.trees.iter().rev() {
            let (dx, dy) = (x - cx, cy - row);
            let reach = (dx * dx + dy * dy * 1.3).sqrt() / radius;
            let ragged = 0.18 * (hash(x.floor() as i64, row.floor() as i64, 23) - 0.5);
            if reach < 1.0 + ragged {
                let light = (0.5
                    + 0.35 * dx / radius
                    + 0.45 * dy / radius
                    + 0.3 * (hash(x.floor() as i64, row.floor() as i64, 24) - 0.5))
                    .clamp(0.0, 1.0);
                return mix(mix(LEAF.0, LEAF.1, light as f32), HAZE, 0.06);
            }
        }
        if let Some(part) = self.spire.as_ref().and_then(|s| s.at(x, self.garden - row)) {
            return mix(part.paint(), HAZE, 0.08);
        }
        if let Some(color) = house(2) {
            return color;
        }
        if let Some(part) = self.castle.at(x, self.foot - row, self.clock) {
            return mix(part.paint(), HAZE, 0.1);
        }
        let up = self.horizon - row;
        if up >= 0.0 {
            let t = x / self.width;
            let hills = self.horizon
                * (0.05 + 0.035 * (t * 7.0 + 1.0).sin() + 0.02 * (t * 17.0).sin())
                * smoothstep(0.45, 0.6, t);
            if up < hills {
                return mix(self.sky(x, self.horizon), HILLS, 0.6);
            }
            return self.sky(x, row);
        }
        let deeper = ((row - self.horizon) / (self.pixels - self.horizon).max(1.0)) as f32;
        mix(GARDEN, NAVE, deeper * 0.6)
    }
}

/// Paints the evening view over the whole of `area`, `horizon` rows of it
/// sky, in its own colours.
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
    let _ = view.pixels;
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
    let size = (high * 0.3).min(wide * 0.4 / CASTLE_WIDE);
    let castle = Castle {
        left: wide * 0.06,
        size,
    };
    let foot = high + 2.0;
    let tower = Tower {
        middle: wide - 11.5,
        size: high * 0.45,
        time: {
            let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
            (now.hour(), now.minute())
        },
    };
    let mut canvas = Braille::new(area);
    // Each shape's dots within its box, then the outline: a dot that is
    // inside with something outside beside it. Clock and flags are filled.
    let mut outline =
        |x0: f64, x1: f64, top: f64, bottom: f64, at: &dyn Fn(f64, f64) -> Option<Part>| {
            let (x0, x1) = (x0.floor().max(0.0) as i32, x1.ceil().min(wide) as i32);
            let (y0, y1) = (top.floor().max(0.0) as i32, bottom.ceil().min(high) as i32);
            let inside = |x: i32, y: i32| at(f64::from(x), f64::from(y));
            for y in y0..y1 {
                for x in x0..x1 {
                    let Some(part) = inside(x, y) else {
                        continue;
                    };
                    let filled = matches!(part, Part::Face | Part::Flag(_));
                    let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .any(|&(dx, dy)| inside(x + dx, y + dy).is_none());
                    if filled || edge || part == Part::Hand {
                        canvas.dot(x, y, part.faint());
                    }
                }
            }
        };
    outline(
        castle.left,
        castle.right() + 2.0,
        foot - size * 1.2,
        foot,
        &|x, y| castle.at(x + 0.5, foot - y - 0.5, clock),
    );
    let base = high;
    outline(
        tower.middle - 0.2 * tower.size,
        tower.middle + 0.25 * tower.size,
        base - tower.size * 1.15,
        base,
        &|x, y| tower.at(x + 0.5, base - y - 0.5),
    );
    canvas.render(frame.buffer_mut());
}
