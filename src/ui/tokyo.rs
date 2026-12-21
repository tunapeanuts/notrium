//! Tokyo at midnight behind the page, for the Midnight Tokyo theme. The
//! home screen looks out from high in a tower in Roppongi: Tokyo Tower in
//! its orange lights on the left, its top above the horizon and its foot
//! among the dark trees of the park, the city spread out below in rows of
//! office towers with their windows lit here and there and red lights on
//! their roofs, an elevated expressway running in from the right with its
//! streams of headlights and tail lights, the bay beyond with the
//! suspension bridge strung in white lights, the Skytree far off on the
//! right, and a crescent moon over the glow the city throws on the haze.
//! The page has Tokyo Tower on the right and a row of office towers on the
//! left, in faint lines.
//!
//! The city is laid out in metres from the eye, which stands 250 m up,
//! with depth counted in the tower's distance, and seen in perspective: the
//! buildings stand in rows across the view, each pixel is tested against
//! the rows from the nearest back, and the first face it meets, front,
//! side or roof, gives its colour. Like Venice's, the home view is laid
//! half a cell at a time in its own colours, which the palette leaves as
//! they are. The cars run along the expressway, the clouds drift, the water
//! shimmers, and the red lights on the roofs swell and fade together,
//! slowly. What holds still is worked out once for each size of the screen
//! and kept; only what moves is worked out again each frame.

use std::{cell::RefCell, f64::consts::PI};

use ratatui::{Frame, layout::Rect, style::Color};

use super::braille::Braille;
use crate::{
    graph::Architecture,
    theme::{self, GRANITE, NAVE, TAWNY, Theme, mix},
};

/// Everything this theme brings: its name, the mark beside it, the
/// colours the screens take on, the buildings the Graph raises, the
/// scene on the Home screen and the faint lines behind the page.
pub const THEME: Theme = Theme {
    name: "midnight-tokyo",
    mark: MARK,
    palette: &PALETTE,
    architecture: Architecture::Japanese,
    panorama: &panorama,
    page: &draw,
};

/// The mark beside the name: Tokyo in Braille dots, Tokyo Tower's antenna
/// and deck on the left, above the office towers of the city around it.
const MARK: [&str; 4] = [
    "..#.........",
    "..#......#..",
    ".###..##.##.",
    "############",
];

/// The stone palette as Tokyo has it at midnight: a dark ground with the
/// indigo of the night sky in it, the orange of Tokyo Tower's lights for
/// the accents, lamplight for gold, cold office light for the blues and
/// the red of the lights on the roofs, a little toward pink.
const PALETTE: [(Color, Color); 13] = [
    (theme::SHADOW, Color::Rgb(10, 11, 20)),
    (theme::NAVE, Color::Rgb(14, 16, 28)),
    (theme::APSE, Color::Rgb(27, 29, 48)),
    (theme::MORTAR, Color::Rgb(64, 66, 98)),
    (theme::GRANITE, Color::Rgb(156, 154, 174)),
    (theme::IVORY, Color::Rgb(236, 232, 242)),
    (theme::TAWNY, Color::Rgb(240, 144, 78)),
    (theme::GOLD, Color::Rgb(248, 198, 112)),
    (theme::SLATE, Color::Rgb(122, 150, 226)),
    (theme::SEA, Color::Rgb(98, 192, 206)),
    (theme::SAND, Color::Rgb(222, 192, 162)),
    (theme::RUST, Color::Rgb(214, 72, 88)),
    (theme::RUBRIC, Color::Rgb(236, 110, 134)),
];

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

/// The night sky: near black overhead, indigo lower down, and the dull
/// rose the city's light throws on the haze along the horizon.
const ZENITH: Color = rgb(6, 8, 22);
const SKY: Color = rgb(28, 26, 58);
const GLOW: Color = rgb(100, 58, 80);
const CLOUD: Color = rgb(84, 62, 92);
const STAR: Color = rgb(206, 208, 236);
const MOON: Color = rgb(244, 238, 214);
/// What distance fades the city toward.
const HAZE: Color = rgb(50, 38, 64);
/// Tokyo Tower in its lights: the steel deep in the lattice, where the
/// lamps catch it, and where they catch it brightest, low down.
const EMBER: Color = rgb(120, 40, 22);
const FLAME: Color = rgb(255, 140, 56);
const GILT: Color = rgb(255, 202, 122);
/// Lit windows: lamps at home, office lights, and the colder light of
/// screens.
const WARM: Color = rgb(255, 204, 138);
const WHITE: Color = rgb(222, 228, 240);
const COOL: Color = rgb(150, 186, 250);
/// Street lamps, headlights, and the red of tail lights and of the lights
/// that warn aircraft off the roofs.
const SODIUM: Color = rgb(255, 162, 74);
const HEADLIGHT: Color = rgb(255, 244, 214);
const RED: Color = rgb(255, 48, 44);
/// The walls of the buildings at night, and their roofs.
const WALLS: [Color; 4] = [
    rgb(19, 21, 34),
    rgb(23, 25, 40),
    rgb(16, 18, 29),
    rgb(19, 24, 40),
];
const ROOF: Color = rgb(36, 36, 52);
/// The ground between them, the trees of the park, and the bay.
const STREET: Color = rgb(13, 13, 21);
const PARK: Color = rgb(8, 17, 15);
const WATER: Color = rgb(6, 10, 25);
/// The expressway's road and its parapets.
const ASPHALT: Color = rgb(30, 29, 38);
const PARAPET: Color = rgb(124, 124, 146);
/// The Skytree in its pale blue light.
const SKYTREE: Color = rgb(112, 138, 214);

/// The eye's height, Tokyo Tower's, and the expressway's, in metres.
const EYE: f64 = 250.0;
const TOWER: f64 = 333.0;
const DECK: f64 = 14.0;
/// Metres to the tower's distance, which depth is counted in.
const METRES: f64 = 1500.0;
/// The nearest row of buildings, how much farther each row is than the
/// one before, and how far the rows go before the city is only lights.
const NEAR: f64 = 0.3;
const STEP: f64 = 1.16;
const FAR: f64 = 14.0;
/// The width of a building's lot, the height of a storey and the width of
/// a window bay, in metres.
const LOT: f64 = 46.0;
const STOREY: f64 = 4.0;
const BAY: f64 = 3.6;
/// How far off the Skytree and the bridge stand.
const SKYTREE_AT: f64 = 6.0;
const BRIDGE_AT: f64 = 5.4;

/// 64 bits that stay the same for the same arguments.
fn bits(x: i64, y: i64, salt: u64) -> u64 {
    let mut h = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
        ^ salt.wrapping_mul(0x1656_67b1_9e37_79f9);
    h ^= h >> 29;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 32;
    h
}

/// The `n`th quarter of `bits` as a number from 0 to 1.
fn part(bits: u64, n: u32) -> f64 {
    ((bits >> (n * 16)) & 0xffff) as f64 / 65536.0
}

/// A number from 0 to 1 that stays the same for the same arguments.
fn hash(x: i64, y: i64, salt: u64) -> f64 {
    (bits(x, y, salt) >> 11) as f64 / (1u64 << 53) as f64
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

/// How far Tokyo Tower reaches to either side of its middle at `v` of its
/// height up, as a fraction of its height: the splayed legs and the
/// trunk, the main deck, the top deck and the antenna.
pub(super) fn reach(v: f64) -> Option<f64> {
    if !(0.0..=1.0).contains(&v) {
        return None;
    }
    Some(if v > 0.765 {
        0.009 * (1.0 - v) / 0.235
    } else if v >= 0.735 {
        0.026
    } else if (0.425..=0.48).contains(&v) {
        0.062
    } else {
        0.122 * (1.0 - v / 0.985).powf(1.75)
    })
}

/// Whether `u`, `v` of the tower falls in the arch between its legs.
pub(super) fn arch(u: f64, v: f64) -> bool {
    v < 0.15 * (1.0 - (u / 0.094).powi(2)).max(0.0).sqrt()
}

/// One building: its front's left and right edges, in metres across the
/// view, its height in metres, how far back it runs in the tower's
/// distance, its walls, and its windows' light and how many are lit.
struct Building {
    left: f64,
    right: f64,
    high: f64,
    deep: f64,
    wall: Color,
    light: Color,
    lit: f64,
    crown: bool,
    beacon: bool,
    salt: u64,
}

/// What a point of the view shows: a colour that holds still, or
/// something that moves and is worked out afresh each frame.
#[derive(Clone, Copy)]
enum Paint {
    Still(Color),
    /// The sky, whose clouds drift.
    Sky,
    /// The bay at a depth, which shimmers.
    Water(f64),
    /// The expressway at a depth, with its cars.
    Road(f64),
    /// A red light over a colour, which swells and fades, and how much the
    /// haze hides it.
    Beacon(Color, f32),
}

/// A view laid out: the size and horizon it was laid out for, and what
/// each pixel of it shows.
type Laid = ((u16, u16, u16), Vec<Paint>);

thread_local! {
    /// The view as last laid out: what holds still in it is worked out
    /// only once.
    static LAID: RefCell<Option<Laid>> = const { RefCell::new(None) };
}

/// Everything in the view, laid out for a screen `width` cells across with
/// the horizon `horizon` rows down.
struct View {
    width: f64,
    /// Straight ahead, across the screen in pixels.
    middle: f64,
    /// The horizon, down the screen in pixels.
    horizon: f64,
    /// Pixels to a metre at the tower's distance.
    scale: f64,
    /// Tokyo Tower's middle across the screen and its height, in pixels.
    tower: f64,
    height: f64,
    clock: f64,
    /// How far off each row of buildings stands.
    rows: Vec<f64>,
}

impl View {
    fn new(width: u16, horizon: u16, clock: f64) -> Self {
        let width = f64::from(width);
        let horizon = 2.0 * f64::from(horizon);
        // The tower's tip a little below the top of the screen, and the
        // horizon across it at the height of the eye.
        let height = (0.88 * horizon * TOWER / (TOWER - EYE))
            .min(width * 1.1)
            .max(8.0);
        let mut rows = Vec::new();
        let mut z = NEAR;
        while z < FAR {
            rows.push(z);
            z *= STEP;
        }
        Self {
            width,
            middle: width / 2.0,
            horizon,
            scale: height / TOWER,
            tower: (width * 0.17).floor() + 0.5,
            height,
            clock,
            rows,
        }
    }

    /// How far down the screen a point `high` metres up at depth `z` is.
    fn down(&self, high: f64, z: f64) -> f64 {
        self.horizon + (EYE - high) * self.scale / z
    }

    /// How far across the view, in metres from straight ahead, the point
    /// at `x` on the screen is at depth `z`.
    fn across(&self, x: f64, z: f64) -> f64 {
        (x - self.middle) * z / self.scale
    }

    /// Where a point `across` metres from straight ahead at depth `z` falls
    /// on the screen, as a fraction of its width from the middle.
    fn bearing(&self, across: f64, z: f64) -> f64 {
        across * self.scale / (z * self.width)
    }

    /// The middle of the expressway, in metres across, at depth `z`.
    fn road(&self, z: f64) -> f64 {
        self.width * (0.08 * z + 0.3) / self.scale
    }

    /// Whether a point is in the park around the tower's foot.
    fn park(&self, across: f64, z: f64) -> bool {
        let foot = (self.tower - self.middle) / self.scale;
        (across - foot).abs() < 140.0 + 60.0 * noise(z * 9.0, 24) && (0.8..1.25).contains(&z)
    }

    /// Whether a point is on the bay.
    fn bay(&self, bearing: f64, z: f64) -> bool {
        let near = 4.1 + 0.6 * noise(bearing * 14.0, 21);
        let far = 8.6 + 0.9 * noise(bearing * 9.0, 22);
        bearing > -0.03 + 0.06 * noise(z * 1.5, 23) && z > near && z < far
    }

    /// How much the haze hides at depth `z`.
    fn fog(z: f64) -> f32 {
        (smoothstep(0.9, 13.0, z) * 0.7) as f32
    }

    /// How brightly the red lights on the roofs burn just now: they swell
    /// and fade together, slowly.
    fn beacon(&self) -> f32 {
        (0.55 + 0.45 * (0.5 + 0.5 * (self.clock * 2.0 * PI / 3.4).sin())) as f32
    }

    /// The building on `lot` of row `row`, if one stands there.
    fn building(&self, row: usize, lot: i64) -> Option<Building> {
        let z = self.rows[row];
        let j = row as i64;
        let (a, b) = (bits(lot, j, 1), bits(lot, j, 2));
        let start = lot as f64 * LOT - LOT * hash(j, 0, 9);
        let left = start + LOT * (0.06 + 0.22 * part(a, 0));
        let right = start + LOT * (0.94 - 0.22 * part(a, 1));
        let middle = (left + right) / 2.0;
        let bearing = self.bearing(middle, z);
        if self.park(middle, z)
            || self.bay(bearing, z)
            || z < 4.6 && (middle - self.road(z)).abs() < 34.0
        {
            return None;
        }
        let (roll, size) = (part(a, 2), part(a, 3));
        // The few towers taller than the eye stand clear of Tokyo Tower,
        // and those in front of it leave it in view down to its legs.
        let clear = (bearing - (self.tower - self.middle) / self.width).abs() > 0.09
            && (bearing - 0.38).abs() > 0.07;
        let ceiling = if !clear && z < 1.0 {
            (EYE - 222.0 * z).max(6.0)
        } else if z > 0.9 && bearing > 0.0 && bearing < 0.34 {
            // Toward the bay the buildings, and the warehouses and piers
            // along it, stay low enough to see the water over them.
            (EYE * (1.0 - z / 4.2)).max(12.0)
        } else {
            f64::INFINITY
        };
        // Nor do those in front of the expressway hide it, judged by the
        // edge nearest it.
        let edge = self.bearing(right, z);
        let behind = if edge > 0.09 {
            0.3 / (edge - 0.08)
        } else {
            f64::INFINITY
        };
        let ceiling = if z < behind && behind < 4.6 {
            ceiling.min((EYE - (EYE - DECK) * z / behind).max(10.0))
        } else {
            ceiling
        };
        let high = ceiling.min(if (1.5..4.5).contains(&z) && roll < 0.014 && clear {
            262.0 + 56.0 * size
        } else if roll < 0.06 {
            140.0 + 90.0 * size
        } else if roll < 0.2 {
            80.0 + 60.0 * size
        } else if roll < 0.62 {
            30.0 + 50.0 * size
        } else {
            9.0 + 20.0 * size
        });
        let hue = part(b, 1);
        let light = if high < 30.0 || hue > 0.75 {
            WARM
        } else if hue < 0.45 {
            WHITE
        } else {
            COOL
        };
        let lit = if high < 30.0 { 0.12 } else { 0.03 } + 0.2 * part(b, 2) * part(b, 2);
        Some(Building {
            left,
            right,
            high,
            deep: z * (STEP - 1.0) * (0.3 + 0.35 * part(b, 0)),
            wall: WALLS[(part(b, 3) * 4.0) as usize % 4],
            light,
            lit,
            crown: high > 120.0 && hue < 0.3,
            beacon: high > 110.0 && part(b, 2) < 0.6,
            salt: (j as u64) << 32 ^ lot as u64,
        })
    }

    /// The colour a paint gives the point at `x`, `y` just now.
    fn resolve(&self, paint: Paint, x: f64, y: f64) -> Color {
        match paint {
            Paint::Still(color) => color,
            Paint::Sky => self.sky(x, y),
            Paint::Water(z) => self.water(x, y, z),
            Paint::Road(z) => self.expressway(x, z).unwrap_or(STREET),
            Paint::Beacon(under, fog) => mix(mix(under, RED, self.beacon()), HAZE, fog),
        }
    }

    /// What the point at `x`, `y` on the screen, in pixels, shows.
    fn scene(&self, x: f64, y: f64) -> Paint {
        let below = y - self.horizon;
        let (ground, road) = if below > 0.0 {
            (EYE * self.scale / below, (EYE - DECK) * self.scale / below)
        } else {
            (f64::INFINITY, f64::INFINITY)
        };
        // Tokyo Tower's lattice lets what is behind it show through, held
        // still.
        let mut veil: Option<(Color, f32)> = None;
        let through = |veil: Option<(Color, f32)>, paint: Paint| match veil {
            Some((over, alpha)) => Paint::Still(mix(self.resolve(paint, x, y), over, alpha)),
            None => paint,
        };
        let marks = [1.0, SKYTREE_AT, BRIDGE_AT];
        let mut passed = 0;
        let mut road_seen = false;
        for (row, &z) in self.rows.iter().enumerate() {
            while passed < marks.len() && marks[passed] < z {
                match passed {
                    0 => match self.tokyo_tower(x, y) {
                        Some((paint, alpha)) if alpha >= 1.0 => return paint,
                        Some((paint, alpha)) => veil = Some((self.resolve(paint, x, y), alpha)),
                        None => {}
                    },
                    1 => {
                        if let Some(color) = self.skytree(x, y) {
                            return through(veil, color);
                        }
                    }
                    _ => {
                        if let Some(color) = self.bridge(x, y) {
                            return through(veil, color);
                        }
                    }
                }
                passed += 1;
            }
            if !road_seen && road < z {
                road_seen = true;
                if self.expressway(x, road).is_some() {
                    return through(veil, Paint::Road(road));
                }
            }
            if ground < z {
                return through(veil, self.ground(x, y, ground));
            }
            if let Some(color) = self.buildings(row, z, x, y) {
                return through(veil, color);
            }
        }
        if below > 0.0 {
            through(veil, self.ground(x, y, ground))
        } else {
            through(veil, Paint::Sky)
        }
    }

    /// The buildings of one row at the point, if any covers it: the front
    /// of the one on its lot, or the side or roof of that one or of its
    /// neighbour on the far side from the middle.
    fn buildings(&self, row: usize, z: f64, x: f64, y: f64) -> Option<Paint> {
        // Nothing in the row reaches this high.
        if y < self.down(320.0, z) {
            return None;
        }
        let across = self.across(x, z);
        let shift = LOT * hash(row as i64, 0, 9);
        let lot = ((across + shift) / LOT).floor() as i64;
        let outward = if across < 0.0 { -1 } else { 1 };
        for lot in [lot, lot + outward] {
            if let Some(building) = self.building(row, lot)
                && let Some(paint) = self.face(&building, z, x, y, across)
            {
                return Some(paint);
            }
        }
        None
    }

    /// The face of `building`, standing at depth `z`, that the point meets.
    fn face(&self, building: &Building, z: f64, x: f64, y: f64, across: f64) -> Option<Paint> {
        let top = self.down(building.high, z);
        if (building.left..=building.right).contains(&across) && y >= top && y < self.down(0.0, z) {
            let per = z / self.scale;
            let along = across - building.left;
            let edge = along < per * 1.2 || building.right - across < per * 1.2;
            if building.beacon && y - top < 1.0 && edge {
                return Some(Paint::Beacon(building.wall, 0.0));
            }
            return Some(Paint::Still(self.facade(building, z, y, along, false)));
        }
        // The side that faces the middle of the view.
        let side = if building.right < 0.0 {
            Some(building.right)
        } else if building.left > 0.0 {
            Some(building.left)
        } else {
            None
        };
        let offset = x - self.middle;
        if let Some(side) = side
            && offset * side > 0.0
        {
            let depth = side * self.scale / offset;
            if depth > z
                && depth <= z + building.deep
                && y >= self.down(building.high, depth)
                && y < self.down(0.0, depth)
            {
                return Some(Paint::Still(self.facade(
                    building,
                    depth,
                    y,
                    (depth - z) * METRES,
                    true,
                )));
            }
        }
        let below = y - self.horizon;
        if building.high < EYE && below > 0.0 {
            let depth = (EYE - building.high) * self.scale / below;
            if depth > z && depth <= z + building.deep {
                let across = self.across(x, depth);
                if (building.left..=building.right).contains(&across) {
                    let grain = 0.06 * (hash(x as i64, y as i64, 13) - 0.5);
                    let roof = mix(ROOF, rgb(0, 0, 0), grain.max(0.0) as f32 * 4.0);
                    return Some(Paint::Still(mix(roof, HAZE, Self::fog(depth))));
                }
            }
        }
        None
    }

    /// A wall of `building` at depth `z`, `along` metres from its corner,
    /// with its windows.
    fn facade(&self, building: &Building, z: f64, y: f64, along: f64, side: bool) -> Color {
        let per = z / self.scale;
        let high = EYE - (y - self.horizon) * per;
        let storey = (high / STOREY).floor() as i64;
        let column = (along / BAY).floor() as i64;
        let mut wall = building.wall;
        if side {
            wall = mix(wall, rgb(0, 0, 0), 0.35);
        }
        // The street lamps light the lowest storeys a little.
        wall = mix(wall, SODIUM, (0.12 * (1.0 - high / 24.0)).max(0.0) as f32);
        // Near to, the floors between the storeys show, and nearer still
        // the frames between the panes.
        let (fy, fx) = ((high / STOREY).fract(), (along / BAY).fract());
        let glass = per > 3.2 || fy > 0.4 && (per > 1.6 || (0.15..0.85).contains(&fx));
        let lit = hash(storey, column, building.salt) < building.lit
            || hash(storey, 0, building.salt ^ 0x5555) < 0.05;
        let crown = building.crown && high > building.high - STOREY.max(per);
        let fog = Self::fog(z);
        if crown {
            mix(mix(wall, building.light, 0.5), HAZE, fog * 0.5)
        } else if glass && lit {
            let strength = (2.0 / per).clamp(0.62, 0.88) * if side { 0.7 } else { 1.0 };
            mix(mix(wall, building.light, strength as f32), HAZE, fog * 0.5)
        } else {
            mix(wall, HAZE, fog)
        }
    }

    /// The ground at depth `z`: streets with their lamps, the park, or the
    /// bay.
    fn ground(&self, x: f64, y: f64, z: f64) -> Paint {
        let across = self.across(x, z);
        if self.bay((x - self.middle) / self.width, z) {
            return Paint::Water(z);
        }
        let per = z / self.scale;
        let park = self.park(across, z);
        let (cell, deep) = (
            (across / 22.0).floor() as i64,
            (z * METRES / 22.0).floor() as i64,
        );
        let density = if park {
            0.08
        } else if z > FAR {
            0.42
        } else {
            0.24
        };
        let roll = hash(cell, deep, 31);
        // A lamp is a point, not the whole cell, where a cell spans pixels.
        let spot = (across / 22.0).rem_euclid(1.0) < (per / 22.0).max(0.05);
        let mut base = if park {
            mix(PARK, rgb(18, 30, 24), noise2(x / 2.0, y / 1.5, 25) as f32)
        } else {
            STREET
        };
        if park {
            // The tower's light on the trees at its foot.
            let distance = (x - self.tower).abs() / self.height;
            base = mix(base, EMBER, (0.5 * (-distance / 0.12).exp()) as f32);
        }
        if roll < density && spot {
            let lamp = match (hash(cell, deep, 32) * 3.0) as u8 {
                0 => SODIUM,
                1 => WHITE,
                _ => WARM,
            };
            let lamp = mix(base, lamp, (2.5 / per).clamp(0.35, 0.8) as f32);
            Paint::Still(mix(lamp, HAZE, Self::fog(z) * 0.45))
        } else {
            Paint::Still(mix(base, HAZE, Self::fog(z)))
        }
    }

    /// The bay, dark, with the lights of the far shore and of the bridge
    /// shimmering on it.
    fn water(&self, x: f64, y: f64, z: f64) -> Color {
        let column = x.floor() as i64;
        let water = mix(WATER, HAZE, Self::fog(z) * 0.5);
        let bearing = (x - self.middle) / self.width;
        let under = (0.03..0.25).contains(&bearing);
        if hash(column, 0, 41) < if under { 0.7 } else { 0.35 } {
            let shimmer = noise2(x * 0.8, y * 1.4 - self.clock * 0.7, 42);
            if shimmer > 0.6 {
                let lamp = if under || hash(column, 1, 41) < 0.4 {
                    WHITE
                } else {
                    SODIUM
                };
                return mix(water, lamp, ((shimmer - 0.6) * 1.2) as f32);
            }
        }
        water
    }

    /// Tokyo Tower at the point, with how much it hides of what is behind:
    /// its edges, girders and decks hide it all, and between the girders
    /// the lit lattice lets it show through.
    fn tokyo_tower(&self, x: f64, y: f64) -> Option<(Paint, f32)> {
        let foot = self.down(0.0, 1.0);
        let (u, v) = ((x - self.tower) / self.height, (foot - y) / self.height);
        let reach = reach(v)?;
        let pixel = 1.0 / self.height;
        if u.abs() > reach + 0.5 * pixel {
            return None;
        }
        let glow = mix(GILT, FLAME, v.powf(0.6) as f32);
        if v > 0.765 {
            if v > 0.985 {
                return Some((Paint::Beacon(glow, 0.0), 1.0));
            }
            let band = ((v - 0.765) / 0.035).floor() as i64 % 2 == 0;
            let color = if band { glow } else { rgb(255, 228, 196) };
            return Some((Paint::Still(color), 1.0));
        }
        if v >= 0.735 {
            let windows = (0.743..0.757).contains(&v);
            let color = if windows { rgb(250, 246, 230) } else { glow };
            return Some((Paint::Still(color), 1.0));
        }
        if (0.425..=0.48).contains(&v) {
            let windows = (0.436..0.47).contains(&v) && ((v - 0.436) / 0.017).fract() < 0.75;
            let color = if windows {
                rgb(250, 244, 226)
            } else {
                mix(glow, EMBER, 0.3)
            };
            return Some((Paint::Still(color), 1.0));
        }
        if arch(u, v) {
            return None;
        }
        let rim = u.abs() > reach - pixel || arch(u, v - 1.2 * pixel);
        let (dx, dy) = ((x - self.tower).round() as i64, y.floor() as i64);
        let pitch = ((0.035 * self.height).round() as i64).max(3);
        let girder = (v / 0.055).fract() < pixel / 0.055;
        let member =
            rim || girder || (dx + dy).rem_euclid(pitch) == 0 || (dx - dy).rem_euclid(pitch) == 0;
        Some(if member {
            (Paint::Still(glow), 1.0)
        } else {
            (Paint::Still(mix(EMBER, glow, 0.3)), 0.62)
        })
    }

    /// The Skytree far off on the right, slender, with its two decks lit.
    fn skytree(&self, x: f64, y: f64) -> Option<Paint> {
        let z = SKYTREE_AT;
        let middle = (self.middle + 0.38 * self.width).floor() + 0.5;
        let per = z / self.scale;
        let high = EYE - (y - self.horizon) * per;
        if !(0.0..=634.0).contains(&high) {
            return None;
        }
        let deck = (340.0..356.0).contains(&high) || (444.0..453.0).contains(&high);
        let half = if high > 497.0 {
            2.0
        } else if (340.0..356.0).contains(&high) {
            22.0
        } else if (444.0..453.0).contains(&high) {
            14.0
        } else {
            34.0 * (1.0 - high / 640.0).powf(0.9) + 4.0
        };
        if (x - middle).abs() >= half / per + 0.5 {
            return None;
        }
        let fog = Self::fog(z) * 0.4;
        if high > 620.0 {
            return Some(Paint::Beacon(SKYTREE, fog));
        }
        let color = if deck {
            rgb(226, 234, 255)
        } else {
            mix(SKYTREE, rgb(60, 70, 130), (high / 634.0) as f32 * 0.4)
        };
        Some(Paint::Still(mix(color, HAZE, fog)))
    }

    /// The suspension bridge across the bay: its two towers, its cables
    /// strung with white lights, and its deck.
    fn bridge(&self, x: f64, y: f64) -> Option<Paint> {
        let z = BRIDGE_AT;
        let span = 0.22 * self.width;
        let t = ((x - self.middle) / self.width - 0.03) / 0.22;
        if !(0.0..=1.0).contains(&t) {
            return None;
        }
        let fog = Self::fog(z) * 0.45;
        let cable = |t: f64| {
            let high = if t < 0.3 {
                52.0 + 74.0 * (t / 0.3).powi(2)
            } else if t > 0.7 {
                52.0 + 74.0 * ((1.0 - t) / 0.3).powi(2)
            } else {
                62.0 + 64.0 * ((t - 0.5) / 0.2).powi(2)
            };
            self.down(high, z)
        };
        let tower = [0.3, 0.7].iter().any(|&at| ((t - at) * span).abs() < 0.5);
        let top = self.down(126.0, z);
        if tower && y >= top - 0.5 && y < self.down(0.0, z) {
            if y < top + 0.5 {
                return Some(Paint::Beacon(rgb(196, 204, 224), fog));
            }
            return Some(Paint::Still(mix(rgb(170, 178, 204), HAZE, fog)));
        }
        let slope = (cable(t + 1.0 / span) - cable(t)).abs();
        if (y - cable(t)).abs() < 0.55 * (1.0 + slope) {
            let bead = (x.floor() as i64) % 2 == 0;
            let color = if bead { WHITE } else { rgb(150, 156, 180) };
            return Some(Paint::Still(mix(color, HAZE, fog)));
        }
        if (y - self.down(52.0, z)).abs() < 0.55 {
            return Some(Paint::Still(mix(rgb(220, 206, 170), HAZE, fog)));
        }
        None
    }

    /// The expressway at depth `z`, if the point is on it: parapets, the
    /// road lit by its lamps, and the cars, coming in with their
    /// headlights on the right and going out with their tail lights on the
    /// left.
    fn expressway(&self, x: f64, z: f64) -> Option<Color> {
        if z > 4.6 {
            return None;
        }
        let off = self.across(x, z) - self.road(z);
        if off.abs() > 12.0 {
            return None;
        }
        let per = z / self.scale;
        let fog = Self::fog(z);
        if off.abs() > 12.0 - per.max(1.5) {
            return Some(mix(PARAPET, HAZE, fog));
        }
        // Metres of road along one pixel down the screen.
        let s = z * METRES;
        let span = METRES * z * z / ((EYE - DECK) * self.scale);
        if off.abs() < per * 0.5 {
            let lamp = (s / 40.0).rem_euclid(1.0) < (span / 40.0).max(0.1);
            let color = if lamp {
                mix(ASPHALT, SODIUM, 0.7)
            } else {
                ASPHALT
            };
            return Some(mix(color, HAZE, fog));
        }
        let inbound = off > 0.0;
        let lane = i64::from(inbound) + if off.abs() > 6.0 { 2 } else { 0 };
        let (speed, spacing) = (13.0 + 3.0 * lane as f64, 24.0 + 5.0 * lane as f64);
        let q = s + if inbound { speed } else { -speed } * self.clock;
        let (from, to) = (
            ((q - span / 2.0 - 2.0) / spacing).floor() as i64,
            ((q + span / 2.0 + 2.0) / spacing).floor() as i64,
        );
        let car = to - from > 6
            || (from..=to).any(|slot| {
                let at = (slot as f64 + 0.6 * hash(slot, lane, 71)) * spacing;
                hash(slot, lane, 72) < 0.75 && (at - q).abs() < span / 2.0 + 2.0
            });
        let color = if car {
            let light = if inbound { HEADLIGHT } else { RED };
            return Some(mix(light, HAZE, fog * 0.4));
        } else {
            mix(ASPHALT, SODIUM, 0.15)
        };
        Some(mix(color, HAZE, fog))
    }

    /// The sky: stars overhead, the moon, the clouds the city lights from
    /// below, and the glow around Tokyo Tower.
    fn sky(&self, x: f64, y: f64) -> Color {
        let t = (y / self.horizon).clamp(0.0, 1.0);
        let mut color = mix(ZENITH, SKY, t.powf(1.3) as f32);
        color = mix(
            color,
            GLOW,
            (smoothstep(0.45, 1.0, t).powf(1.6) * 0.9) as f32,
        );
        if t < 0.65 && hash(x as i64, y as i64, 61) < 0.005 {
            color = mix(color, STAR, (0.55 * (1.0 - t / 0.65)) as f32);
        }
        let radius = (0.12 * self.horizon).max(2.8);
        let (mx, my) = (self.width * 0.68, self.horizon * 0.3);
        let distance = (x - mx).hypot(y - my);
        let shadow = (x - mx - 0.45 * radius).hypot(y - my + 0.25 * radius);
        if distance < radius {
            if shadow > 0.9 * radius {
                color = MOON;
            }
        } else {
            let halo = 0.3 * (-(distance - radius) / (1.6 * radius)).exp();
            color = mix(color, rgb(80, 80, 120), halo as f32);
        }
        let band = smoothstep(0.25, 0.5, t) * smoothstep(1.0, 0.75, t);
        let cloud = smoothstep(
            0.55,
            0.85,
            noise2((x + self.clock * 0.5) / 24.0, y / 3.0, 51),
        ) * band;
        color = mix(color, CLOUD, (cloud * 0.6) as f32);
        let v = (self.down(0.0, 1.0) - y) / self.height;
        if let Some(reach) = reach(v.min(1.0)) {
            let gap = ((x - self.tower).abs() / self.height - reach).max(0.0);
            let glow = 0.4 * (-gap / 0.05).exp() * smoothstep(1.08, 0.9, v);
            color = mix(color, FLAME, glow as f32);
        }
        color
    }
}

pub fn panorama(frame: &mut Frame, area: Rect, horizon: u16, clock: f64) {
    if area.width < 24 || area.height < 6 {
        return;
    }
    let horizon = horizon.min(area.height - 1);
    let view = View::new(area.width, horizon, clock);
    let key = (area.width, area.height, horizon);
    let buf = frame.buffer_mut();
    LAID.with_borrow_mut(|laid| {
        if laid.as_ref().is_none_or(|(at, _)| *at != key) {
            let paints = (0..2 * area.height)
                .flat_map(|row| (0..area.width).map(move |x| (x, row)))
                .map(|(x, row)| view.scene(f64::from(x) + 0.5, f64::from(row) + 0.5))
                .collect();
            *laid = Some((key, paints));
        }
        let Some((_, paints)) = laid.as_ref() else {
            return;
        };
        let at = |x: u16, row: u16| {
            let paint = paints[usize::from(row) * usize::from(area.width) + usize::from(x)];
            view.resolve(paint, f64::from(x) + 0.5, f64::from(row) + 0.5)
        };
        for y in 0..area.height {
            for x in 0..area.width {
                let (top, bottom) = (at(x, 2 * y), at(x, 2 * y + 1));
                let cell = &mut buf[(area.x + x, area.y + y)];
                cell.set_style(ratatui::style::Style::reset());
                if top == bottom {
                    cell.set_symbol(" ").set_bg(bottom);
                } else {
                    cell.set_symbol("▀").set_fg(top).set_bg(bottom);
                }
            }
        }
    });
    theme::keep_painted(buf, area);
}

/// Faint lines behind the page: Tokyo Tower on the right and a row of
/// office towers on the left with a few windows lit, standing on a line of
/// street lamps along the foot, each drawn as its outline in Braille dots.
pub fn draw(frame: &mut Frame, area: Rect, _clock: f64) {
    if area.width < 24 || area.height < 8 {
        return;
    }
    let (wide, high) = (2.0 * f64::from(area.width), 4.0 * f64::from(area.height));
    let ground = high - 3.0;
    let size = (high * 0.8).min(wide * 0.62);
    let middle = (wide - size * 0.13 - 4.0).floor() + 0.5;
    let mut canvas = Braille::new(area);
    let steel = mix(NAVE, TAWNY, 0.3);
    canvas.outline(
        (middle - size * 0.13, ground - size - 1.0),
        (middle + size * 0.13, ground),
        |x, y| {
            let (u, v) = (
                (f64::from(x) + 0.5 - middle) / size,
                (ground - f64::from(y) - 0.5) / size,
            );
            let reach = reach(v)?;
            (u.abs() <= reach.max(0.5 / size) && !arch(u, v)).then_some((steel, false))
        },
    );
    // Office towers, as fractions of the width and of the tower's height.
    let block = mix(NAVE, GRANITE, 0.24);
    let window = mix(NAVE, GRANITE, 0.34);
    for (from, to, tall) in [
        (0.03, 0.11, 0.42),
        (0.12, 0.18, 0.28),
        (0.19, 0.27, 0.56),
        (0.28, 0.33, 0.34),
    ] {
        let (left, right) = ((wide * from).floor(), (wide * to).floor());
        let top = (ground - size * tall).floor();
        canvas.outline((left, top), (right, ground), |x, y| {
            let (px, py) = (f64::from(x), f64::from(y));
            if px < left || px >= right || py < top || py >= ground {
                return None;
            }
            let pane = (x - left as i32) % 3 == 1 && (y - top as i32) % 4 == 2;
            let lit = pane && hash(i64::from(x), i64::from(y), 81) < 0.3;
            Some((if lit { window } else { block }, lit))
        });
    }
    // The street: a broken line of lamps along the foot.
    let line = mix(NAVE, TAWNY, 0.22);
    let y = ground.ceil() as i32 + 1;
    for x in 0..wide as i32 {
        if hash(i64::from(x / 3), 0, 91) < 0.55 {
            canvas.dot(x, y, line);
        }
    }
    canvas.render(frame.buffer_mut());
}
