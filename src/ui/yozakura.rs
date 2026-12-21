//! Cherry blossom at night in Tokyo behind the page, for the Yozakura
//! theme. The home screen looks along a moat from a bridge on a spring
//! night: cherry trees in full bloom crowd both banks and lean out over the
//! water, lit from below, pale where the lights catch them and violet
//! higher up, their lowest boughs hanging down toward the water; under
//! them, along the top of the bank on either side, festival stalls stand in
//! a row with their lights on and people stroll between them and the paper
//! lanterns hung along the railings; the dark water holds the blossom and
//! the lights; and far off beyond the end of the moat, Tokyo Tower glows
//! orange among office towers with their windows lit. The page has Tokyo
//! Tower on the right and a branch of blossom hanging in from the top left
//! in faint lines, over a line of water along the foot.
//!
//! The view is drawn in perspective from an eye `EYE` metres over the
//! water, looking along the moat to where it vanishes, just above the
//! lists. The cherry trees are crowns of blossom, each a ball set along
//! the banks and seen as a disc, and the lanterns and the people are set
//! among them the same way, nearer ones in front. Behind and below them,
//! the wall of the moat and the trees behind stand along each bank as
//! upright planes, each a fixed distance to the side, and the stalls stand
//! between as boxes, so a ray through a pixel meets them in turn, nearest
//! first, unless a crown, a lantern or a person comes before them; where
//! it comes down on the water it shows what the ray mirrored in it meets.
//! What holds still is worked out once for each size of the screen, and
//! each frame only the shimmer on the water and the falling petals are
//! drawn afresh. Nothing blinks.

use std::cell::RefCell;

use ratatui::{Frame, layout::Rect, style::Color};

use super::{braille::Braille, tokyo};
use crate::{
    graph::Architecture,
    theme::{self, GOLD, GRANITE, NAVE, RUBRIC, SLATE, Theme, mix},
};

/// Everything this theme brings: its name, the mark beside it, the
/// colours the screens take on, the buildings the Graph raises, the
/// scene on the Home screen and the faint lines behind the page.
pub const THEME: Theme = Theme {
    name: "yozakura",
    mark: MARK,
    palette: &PALETTE,
    architecture: Architecture::Japanese,
    panorama: &panorama,
    page: &draw,
};

/// The mark beside the name: the cherry trees at night in Braille dots,
/// Tokyo Tower in the middle, and the trees on either bank leaning
/// toward it.
const MARK: [&str; 4] = [
    "#....#.....#",
    "##...#....##",
    "###.###..###",
    "############",
];

/// The stone palette as the cherry trees have it at night: a dark ground
/// with the violet of the night sky in it, the pink of the blossom in the
/// lights for the accents, Tokyo Tower's orange for gold, a violet blue,
/// the green of the grass under the lamps and the red of the lanterns.
const PALETTE: [(Color, Color); 13] = [
    (theme::SHADOW, Color::Rgb(13, 11, 26)),
    (theme::NAVE, Color::Rgb(19, 16, 36)),
    (theme::APSE, Color::Rgb(33, 28, 58)),
    (theme::MORTAR, Color::Rgb(72, 62, 104)),
    (theme::GRANITE, Color::Rgb(164, 154, 186)),
    (theme::IVORY, Color::Rgb(246, 238, 248)),
    (theme::TAWNY, Color::Rgb(240, 168, 206)),
    (theme::GOLD, Color::Rgb(250, 176, 92)),
    (theme::SLATE, Color::Rgb(136, 140, 236)),
    (theme::SEA, Color::Rgb(112, 206, 150)),
    (theme::SAND, Color::Rgb(232, 206, 196)),
    (theme::RUST, Color::Rgb(232, 86, 100)),
    (theme::RUBRIC, Color::Rgb(244, 132, 172)),
];

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

/// The night sky: deep violet overhead, paler where the city's light lies
/// on the haze along the horizon, and a few stars.
const ZENITH: Color = rgb(14, 10, 38);
const GLOW: Color = rgb(74, 50, 110);
const STAR: Color = rgb(196, 192, 230);
/// What distance fades everything toward.
const HAZE: Color = rgb(56, 40, 90);
/// Blossom in the lights: deep in the trees, in shade, lit, and where the
/// lights catch it brightest.
const BLOSSOM: [Color; 4] = [
    rgb(40, 24, 64),
    rgb(140, 92, 168),
    rgb(236, 184, 222),
    rgb(255, 242, 250),
];
/// Dark wood, the stone of the moat's wall, and the path along the bank.
const BARK: Color = rgb(30, 20, 34);
const STONE: Color = rgb(50, 44, 70);
const PATH: Color = rgb(34, 26, 48);
/// The water in the dark.
const WATER: Color = rgb(8, 8, 28);
/// The festival stalls: their cloth, red, white, yellow, blue and orange;
/// the light inside them, under the bulbs and down by the counter; and the
/// bulbs strung under their awnings.
const CLOTH: [Color; 5] = [
    rgb(214, 52, 70),
    rgb(238, 232, 226),
    rgb(246, 190, 70),
    rgb(70, 104, 184),
    rgb(238, 124, 52),
];
const WARM: Color = rgb(255, 210, 150);
const EMBER_LIGHT: Color = rgb(188, 96, 52);
const BULB: Color = rgb(255, 242, 206);
/// People strolling under the trees: dark against the lights, in coats of
/// a few muted colours.
const FIGURE: Color = rgb(22, 16, 32);
const COATS: [Color; 4] = [
    rgb(64, 54, 86),
    rgb(96, 44, 66),
    rgb(44, 62, 96),
    rgb(86, 74, 64),
];
/// A lantern's paper, lit from inside: pink, white, and now and then red.
const PAPER: [Color; 3] = [rgb(255, 206, 222), rgb(255, 246, 236), rgb(255, 98, 112)];
/// The deeper red toward a lantern's edge.
const RUBRIC_DEEP: Color = rgb(206, 52, 84);
/// Tokyo Tower in its lights: the steel deep in the lattice, where the
/// lamps catch it, and where they catch it brightest, low down.
const EMBER: Color = rgb(120, 40, 22);
const FLAME: Color = rgb(255, 140, 56);
const GILT: Color = rgb(255, 202, 122);
/// Offices at night: their walls, and their windows lit, warm and cold.
const OFFICE: Color = rgb(22, 22, 46);
const WINDOWS: [Color; 2] = [rgb(255, 222, 168), rgb(214, 224, 248)];
const PETAL: Color = rgb(255, 214, 234);

/// The eye's height over the water, in metres: on a low bridge over the
/// moat.
const EYE: f64 = 6.0;
/// How far to the side of the middle of the moat, in metres, the moat's
/// wall stands, the string of lanterns hangs along the railing on top of
/// it, and the trees behind stand.
const WALL: f64 = 12.0;
const STRING: f64 = 12.4;
const BEHIND: f64 = 19.0;
/// The stalls along the top of the bank: how far to the side their fronts
/// and backs stand, how tall and how long each is and how far apart they
/// start, and how far ahead the first and last of them stand, in metres.
const FRONT: f64 = 15.5;
const BACK: f64 = 17.8;
const STALL: f64 = 2.5;
const LENGTH: f64 = 3.0;
const STALL_APART: f64 = 4.0;
const STALLS: (f64, f64) = (6.0, 260.0);
/// How far to the side people stroll along the bank, in metres.
const STROLL: (f64, f64) = (12.9, 15.0);
/// How high over the water the bank stands, the lanterns hang and the
/// trees behind reach, in metres.
const BANK: f64 = 1.5;
const HANG: f64 = 2.6;
const HIGH: f64 = 16.0;
/// How far ahead the moat runs, and the lanterns hang apart along it, in
/// metres.
const END: f64 = 600.0;
const LANTERN_APART: f64 = 2.4;
/// How far ahead Tokyo Tower stands, and its height, in metres.
const CITY: f64 = 1900.0;
const TOWER: f64 = 333.0;
/// Office towers beyond the moat, nearest first: how far across and ahead
/// they stand, how wide and how tall they are, in metres.
const OFFICES: [(f64, f64, f64, f64); 6] = [
    (-110.0, 1600.0, 45.0, 110.0),
    (150.0, 1650.0, 50.0, 140.0),
    (240.0, 1700.0, 65.0, 170.0),
    (-190.0, 1750.0, 60.0, 160.0),
    (90.0, 1800.0, 40.0, 90.0),
    (-300.0, 1850.0, 65.0, 200.0),
];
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

/// A blossom colour, from deep in the trees at 0 to where the lights
/// catch it brightest at 1.
fn blossom(light: f64) -> Color {
    let at = light.clamp(0.0, 1.0) * 3.0;
    let step = (at.floor() as usize).min(2);
    mix(BLOSSOM[step], BLOSSOM[step + 1], (at - step as f64) as f32)
}

/// A colour faded toward the haze by how far off it is, `z` metres ahead.
fn far(color: Color, z: f64, most: f64) -> Color {
    mix(color, HAZE, (most * smoothstep(30.0, END, z)) as f32)
}

/// A lantern of `paper` at `u`, `w` across and down from its middle:
/// brightest in the middle and deeper toward the edge, with dark caps top
/// and bottom where it is big enough to show them.
fn lantern(disc: &Disc, paper: Color, u: f64, w: f64) -> Color {
    let color = if disc.tall >= 2.5 && w.abs() > 0.8 {
        BARK
    } else {
        mix(
            paper,
            mix(paper, RUBRIC_DEEP, 0.5),
            (0.7 * (u * u + w * w)) as f32,
        )
    };
    far(color, disc.ahead, 0.5)
}

/// Whether a point `u`, `w` across and down from the middle of a person
/// `stature` metres tall, as fractions of half their width and height,
/// falls on them: a head over shoulders, narrower at the legs. A person
/// too small on the screen to show that is a block.
fn figure(u: f64, w: f64, stature: f64, tall: f64) -> bool {
    if u.abs() > 1.0 || w.abs() > 1.0 {
        return false;
    }
    if tall < 2.5 {
        return true;
    }
    // Across from the middle and up from the feet, in metres.
    let (across, up) = (u * 0.25, (1.0 - w) / 2.0 * stature);
    let head = across.powi(2) + (up - (stature - 0.13)).powi(2) <= 0.13 * 0.13;
    let body = up <= stature - 0.24 && across.abs() <= if up > 0.8 { 0.22 } else { 0.13 };
    head || body
}

/// A person in a `coat`, dark against the lights, lit along the edge
/// toward the stalls, where `inward` runs from the stalls' side at -1 to
/// the water's at 1.
fn person(disc: &Disc, coat: Color, inward: f64) -> Color {
    let rim = smoothstep(-0.2, -0.8, inward);
    far(
        mix(mix(FIGURE, coat, 0.45), WARM, (0.4 * rim) as f32),
        disc.ahead,
        0.6,
    )
}

/// The stall `k` along a bank, if there is one there, given the `salt` of
/// that bank: some places along the row stand empty.
fn stall(k: i64, salt: u64) -> bool {
    k >= 0 && hash(k, 0, salt) >= 0.15 && STALLS.0 + k as f64 * STALL_APART <= STALLS.1
}

/// How the crowns of blossom are spread along each bank: how far to the
/// side and how high their middles come and how big they are, in metres,
/// how many of the places along the bank have one, and how far ahead they
/// go. The lowest hang over the water and over the stalls, then come the
/// body of the trees and their tops, and last the boughs that lean in over
/// the moat.
type Tier = ((f64, f64), (f64, f64), (f64, f64), f64, f64);
const TIERS: [Tier; 5] = [
    ((8.5, 12.0), (4.9, 6.4), (0.9, 1.3), 0.45, END),
    ((13.0, 18.0), (5.2, 6.4), (1.0, 1.5), 0.7, END),
    ((10.0, 15.0), (6.0, 11.0), (1.8, 2.8), 1.0, 450.0),
    ((8.0, 13.0), (11.0, 16.0), (2.0, 3.0), 0.9, 350.0),
    ((3.0, 8.0), (14.0, 18.5), (2.0, 3.0), 0.5, 120.0),
];
/// How many pixels wide the squares are that the things along the banks
/// are sorted into.
const BUCKET: f64 = 6.0;

/// What stands along the banks and is drawn as a shape on the screen
/// rather than a plane: a crown of blossom, a lantern with its paper, or a
/// person, so tall, in a coat.
#[derive(Clone, Copy)]
enum Kind {
    Crown,
    Lantern(Color),
    Person(f64, Color),
}

/// A thing along a bank as the screen shows it: its middle across and
/// down and half its width and height, in pixels, and how far ahead and
/// how high it is, in metres.
struct Disc {
    x: f64,
    y: f64,
    radius: f64,
    tall: f64,
    ahead: f64,
    height: f64,
    kind: Kind,
}

/// The crowns of blossom, the lanterns and the people along both banks as
/// the screen shows them, seen straight or mirrored in the water, sorted
/// into squares of the screen, nearest first in each.
struct Grove {
    discs: Vec<Disc>,
    /// 1 when seen straight, -1 when mirrored, which turns people upside
    /// down.
    flip: f64,
    columns: usize,
    buckets: Vec<Vec<u32>>,
}

impl Grove {
    fn new(view: &View, width: usize, rows: usize, mirrored: bool) -> Self {
        let mut discs = Vec::new();
        // A thing `lateral` metres to the side and `z` ahead, its middle
        // `height` metres up, `size` metres wide and tall.
        let mut place = |side: f64, lateral: f64, z: f64, height: f64, size: (f64, f64), kind| {
            let up = if mirrored { -height } else { height };
            discs.push(Disc {
                x: view.middle + side * view.focal * lateral / z,
                y: view.horizon + view.focal * (EYE - up) / z,
                radius: (view.focal * size.0 / 2.0 / z).max(0.6),
                tall: (view.focal * size.1 / 2.0 / z).max(0.6),
                ahead: z,
                height,
                kind,
            });
        };
        for side in [-1.0, 1.0] {
            // The lanterns, pink and white by turns and now and then red.
            let mut z = 4.0;
            let mut which = 0;
            while z < END {
                let paper = match which % 7 {
                    3 => PAPER[2],
                    k => PAPER[k % 2],
                };
                place(side, STRING, z, HANG, (0.5, 0.66), Kind::Lantern(paper));
                z += LANTERN_APART;
                which += 1;
            }
        }
        for (side, salt) in [(-1.0, 161), (1.0, 162)] {
            // People, alone and in twos and threes.
            let mut z = 6.0;
            let mut k = 0;
            while z < 220.0 {
                let roll = |n: i64| hash(k, n, salt);
                if roll(0) < 0.7 {
                    let stature = 1.5 + 0.25 * roll(1);
                    let lateral = STROLL.0 + (STROLL.1 - STROLL.0) * roll(2);
                    let coat = COATS[(roll(3) * 4.0) as usize % 4];
                    let kind = Kind::Person(stature, coat);
                    place(side, lateral, z, BANK + stature / 2.0, (0.5, stature), kind);
                }
                z += 0.6 + 1.6 * roll(4);
                k += 1;
            }
        }
        for (side, salt) in [(-1.0, 151), (1.0, 152)] {
            let mut ahead: f64 = 9.0;
            let mut spot = 0;
            while ahead < END {
                for (tier, &((near, far), (low, high), (least, most), share, reach)) in
                    TIERS.iter().enumerate()
                {
                    let roll = |n: i64| hash(spot, tier as i64 * 8 + n, salt);
                    if ahead > reach || roll(0) > share {
                        continue;
                    }
                    let z = ahead + 1.2 * roll(1);
                    let lateral = near + (far - near) * roll(2);
                    let height = low + (high - low) * roll(3);
                    let size = 2.0 * (least + (most - least) * roll(4));
                    place(side, lateral, z, height, (size, size), Kind::Crown);
                }
                ahead += 1.1 + 0.5 * hash(spot, 99, salt);
                spot += 1;
            }
        }
        discs.sort_by(|a, b| a.ahead.total_cmp(&b.ahead));
        let columns = (width as f64 / BUCKET).ceil() as usize + 1;
        let lines = (rows as f64 / BUCKET).ceil() as usize + 1;
        let mut buckets = vec![Vec::new(); columns * lines];
        for (index, disc) in discs.iter().enumerate() {
            let reach = disc.radius.max(disc.tall) + 1.0;
            let (left, right) = ((disc.x - reach) / BUCKET, (disc.x + reach) / BUCKET);
            let (top, foot) = ((disc.y - reach) / BUCKET, (disc.y + reach) / BUCKET);
            if right < 0.0 || foot < 0.0 || left >= columns as f64 || top >= lines as f64 {
                continue;
            }
            for line in top.max(0.0) as usize..=(foot as usize).min(lines - 1) {
                for column in left.max(0.0) as usize..=(right as usize).min(columns - 1) {
                    buckets[line * columns + column].push(index as u32);
                }
            }
        }
        Self {
            discs,
            flip: if mirrored { -1.0 } else { 1.0 },
            columns,
            buckets,
        }
    }

    /// The nearest thing that takes in `x`, `y`, and where in it the point
    /// falls, across and down from its middle as fractions of half its
    /// width and height.
    fn at(&self, x: f64, y: f64) -> Option<(&Disc, f64, f64)> {
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let at = (y / BUCKET) as usize * self.columns + (x / BUCKET) as usize;
        let bucket = self.buckets.get(at)?;
        // The blossom grows in clusters, ragged at the edge of a crown.
        let ragged = 0.8 + 0.2 * noise2(x / 1.3, y / 1.3, 153);
        bucket
            .iter()
            .map(|&i| &self.discs[i as usize])
            .find_map(|disc| {
                let (u, w) = ((x - disc.x) / disc.radius, (y - disc.y) / disc.tall);
                let edge = match disc.kind {
                    Kind::Crown => ragged,
                    Kind::Lantern(_) => 1.0,
                    Kind::Person(stature, _) => {
                        return figure(u, w * self.flip, stature, disc.tall)
                            .then_some((disc, u, w));
                    }
                };
                (u * u + w * w <= edge * edge).then_some((disc, u / edge, w / edge))
            })
    }
}

/// What a pixel of the view shows: a colour that holds still, or the
/// water at a distance ahead, with what it mirrors there.
#[derive(Clone, Copy)]
enum Paint {
    Still(Color),
    Water(f64, Color),
}

/// A view laid out: the size and horizon it was laid out for, and what
/// each pixel of it shows.
type Laid = ((u16, u16, u16), Vec<Paint>);

thread_local! {
    /// The view as last laid out: what holds still in it is worked out
    /// only once.
    static LAID: RefCell<Option<Laid>> = const { RefCell::new(None) };
}

/// Everything in the view, laid out for a screen `width` cells across and
/// `rows` pixels down, with the lists beginning a little below `horizon`
/// rows down.
struct View {
    /// Where the moat vanishes, across and down the screen in pixels.
    middle: f64,
    horizon: f64,
    /// Pixels to a metre a metre ahead.
    focal: f64,
    clock: f64,
}

impl View {
    fn new(width: u16, height: u16, horizon: u16, clock: f64) -> Self {
        // The home screen sets its lists 17/11 of `horizon` down.
        let lists = 2.0 * f64::from(horizon) * 17.0 / 11.0;
        let rows = 2.0 * f64::from(height);
        let horizon = (lists * 0.8).clamp(6.0, (rows - 4.0).max(6.0));
        Self {
            middle: f64::from(width) / 2.0,
            horizon,
            focal: horizon * 5.2,
            clock,
        }
    }

    /// What the ray through the pixel `x` across and `row` down meets, with
    /// the crowns of blossom seen straight and mirrored.
    fn lay(&self, groves: &(Grove, Grove), x: f64, row: f64) -> Paint {
        let (x, y) = (x + 0.5, row + 0.5);
        match self.look(&groves.0, x, y, None) {
            Some(color) => Paint::Still(color),
            None => {
                let ahead = self.focal * EYE / (y - self.horizon);
                let across = (x - self.middle).abs() * ahead / self.focal;
                // The ripples draw what the water mirrors out into
                // streaks up and down.
                let [above, here, below] = [-0.6, 0.0, 0.6].map(|shift| {
                    self.look(&groves.1, x, y + shift, Some(across))
                        .unwrap_or(WATER)
                });
                Paint::Water(ahead, mix(mix(above, below, 0.5), here, 0.34))
            }
        }
    }

    /// What the ray through `x`, `y` meets, nearest first, or `None` where
    /// it comes down on the water. A ray `mirror`ed in the water rises
    /// from it that far to the side, and `grove` has the crowns as the ray
    /// sees them.
    fn look(&self, grove: &Grove, x: f64, y: f64, mirror: Option<f64>) -> Option<Color> {
        let crown = grove.at(x, y);
        // How far ahead the crown is, if the ray passes through one: what
        // stands farther off than that is behind it.
        let first = crown.map_or(f64::INFINITY, |(disc, _, _)| disc.ahead);
        let bloom = || {
            crown.map(|(disc, u, w)| {
                let w = if mirror.is_some() { -w } else { w };
                match disc.kind {
                    Kind::Crown => self.bloom(disc, u, w, x, y),
                    Kind::Lantern(paper) => lantern(disc, paper, u, w),
                    Kind::Person(_, coat) => {
                        person(disc, coat, if disc.x < self.middle { u } else { -u })
                    }
                }
            })
        };
        let (dx, dy) = (x - self.middle, y - self.horizon);
        let focal = self.focal;
        // How high the ray is `z` metres ahead.
        let rise = |z: f64| {
            let height = EYE - dy * z / focal;
            if mirror.is_some() { -height } else { height }
        };
        let side = dx.abs();
        let left = dx < 0.0;
        let from = mirror.unwrap_or(0.0);
        // How far ahead the ray passes `lateral` metres to the side, if it
        // gets that far out before the end of the moat.
        let ahead = |lateral: f64| {
            (side > 0.0 && lateral > from)
                .then(|| focal * lateral / side)
                .filter(|&z| z < END)
        };
        if mirror.is_none() && dy > 0.0 {
            let z = focal * EYE / dy;
            if z < END && side * z / focal < WALL {
                return if first < z { bloom() } else { None };
            }
        }
        if let Some(z) = ahead(WALL) {
            let height = rise(z);
            if z < first && (0.0..BANK).contains(&height) {
                return Some(self.wall(z, height, left));
            }
        }
        if let Some((z, color)) = self.stalls(side, left, &rise) {
            return if first < z { bloom() } else { Some(color) };
        }
        if let Some(z) = ahead(BEHIND) {
            let height = rise(z);
            if mirror.is_none() && height < BANK {
                // The ray came down on the bank before it got this far.
                let z = focal * (EYE - BANK) / dy;
                return if first < z {
                    bloom()
                } else {
                    Some(self.bank(z, side * z / focal, left))
                };
            }
            if z < first
                && let Some(color) = self.behind(z, height)
            {
                return Some(color);
            }
        }
        if crown.is_some() {
            return bloom();
        }
        // The trees across the end of the moat.
        let height = rise(END);
        if side * END / focal < BEHIND && (-1.0..8.0).contains(&height) {
            let leaf = noise2(x / 2.0, y / 1.5, 61);
            let lit = if height < 1.0 {
                0.08
            } else {
                0.22 + 0.2 * leaf
            };
            return Some(mix(blossom(lit), HAZE, 0.35));
        }
        let rising = if mirror.is_some() { dy } else { -dy } / focal;
        Some(
            self.city(x, y, dx, &rise)
                .unwrap_or_else(|| self.sky(x, y, dx, rising, mirror.is_none())),
        )
    }

    /// A crown of blossom at `u`, `w` across and down from its middle:
    /// lit from below and on the side toward the moat, brightest low down,
    /// in clusters where it is near enough to show them.
    fn bloom(&self, disc: &Disc, u: f64, w: f64, x: f64, y: f64) -> Color {
        let out = (1.0 - u * u - w * w).max(0.0).sqrt();
        let inward = if disc.x < self.middle { u } else { -u };
        let detail = smoothstep(0.8, 4.0, disc.radius);
        let fine = noise2(x / 1.2, y / 1.2, 154) - 0.5;
        let light = 0.3
            + 0.3 * w
            + 0.25 * out
            + 0.1 * inward
            + 0.15 * smoothstep(12.0, 4.0, disc.height)
            + 0.3 * detail * fine;
        far(blossom(light), disc.ahead, 0.75)
    }

    /// The moat's wall of stone, in courses, the lanterns' light faint on
    /// it, most near the top.
    fn wall(&self, z: f64, height: f64, left: bool) -> Color {
        let pixel = z / self.focal;
        let course = (height / 0.6).fract() < (pixel / 0.6).min(0.4);
        let salt = if left { 81 } else { 82 };
        let block = hash(
            (z / 1.4).floor() as i64,
            (height / 0.6).floor() as i64,
            salt,
        );
        let stone = mix(STONE, BARK, (0.1 + 0.25 * block) as f32);
        let lit = 0.18 * (height / BANK).powi(2);
        let color = if course {
            mix(stone, BARK, 0.3)
        } else {
            mix(stone, BLOSSOM[2], lit as f32)
        };
        far(color, z, 0.7)
    }

    /// The path along the top of the bank, `z` metres ahead and `lateral`
    /// to the side, in the lanterns' glow along the railing and the warm
    /// light spilling out of the stalls.
    fn bank(&self, z: f64, lateral: f64, left: bool) -> Color {
        let grain = noise2(z / 0.8, lateral / 0.8, 83);
        let near = (-(lateral - STRING).powi(2) / 1.5).exp();
        let glow = mix(PATH, PAPER[0], (0.06 + 0.22 * near + 0.05 * grain) as f32);
        let salt = if left { 171 } else { 172 };
        let k = ((z - STALLS.0) / STALL_APART).floor();
        let open = stall(k as i64, salt) && z - (STALLS.0 + k * STALL_APART) <= LENGTH;
        let spill = smoothstep(12.5, FRONT, lateral) * if open { 0.4 } else { 0.12 };
        far(mix(glow, WARM, spill as f32), z, 0.7)
    }

    /// Where a ray `side` pixels out from the middle meets the first of
    /// the stalls on its bank, `rise` giving its height ahead, and what it
    /// sees there: the lit front, the end toward the eye, or the roof.
    fn stalls(&self, side: f64, left: bool, rise: &impl Fn(f64) -> f64) -> Option<(f64, Color)> {
        if side <= 0.0 {
            return None;
        }
        let (front, back) = (self.focal * FRONT / side, self.focal * BACK / side);
        if front > STALLS.1 + LENGTH {
            return None;
        }
        // Where along its way past the row the ray is no lower than the
        // bank and no higher than the roofs.
        let (low, high) = (rise(front), rise(back));
        let slope = (high - low) / (back - front);
        let (mut from, mut to) = (front, back);
        if slope.abs() < 1e-9 {
            if !(BANK..=BANK + STALL).contains(&low) {
                return None;
            }
        } else {
            let (a, b) = (
                front + (BANK - low) / slope,
                front + (BANK + STALL - low) / slope,
            );
            from = from.max(a.min(b));
            to = to.min(a.max(b));
        }
        if from > to {
            return None;
        }
        let salt = if left { 171 } else { 172 };
        let mut k = ((from - STALLS.0 - LENGTH) / STALL_APART).ceil().max(0.0) as i64;
        loop {
            let start = STALLS.0 + k as f64 * STALL_APART;
            if start > to || start > STALLS.1 {
                return None;
            }
            if stall(k, salt) && start + LENGTH >= from {
                let z = from.max(start);
                let lateral = side * z / self.focal;
                let height = rise(z);
                let face = if start >= from {
                    1
                } else if (z - front).abs() < 1e-9 {
                    0
                } else {
                    2
                };
                return Some((z, self.stall(k, salt, face, z - start, lateral, height)));
            }
            k += 1;
        }
    }

    /// The stall `k` along a bank of the given `salt`, `face` 0 its front,
    /// lit inside under an awning with a string of bulbs, 1 its end toward
    /// the eye, and 2 its roof, at `along` metres from its near end,
    /// `lateral` to the side and `height` over the water.
    fn stall(&self, k: i64, salt: u64, face: u8, along: f64, lateral: f64, height: f64) -> Color {
        let cloth = CLOTH[(hash(k, 1, salt) * 5.0) as usize % 5];
        let striped = hash(k, 2, salt) < 0.5;
        let up = (height - BANK) / STALL;
        let z = STALLS.0 + k as f64 * STALL_APART + along;
        let stripe = |at: f64| striped && (at.floor() as i64).rem_euclid(2) == 0;
        let color = match face {
            0 if up > 0.82 => {
                if stripe(along / LENGTH * 6.0) && self.along(z, FRONT) < 0.5 {
                    CLOTH[1]
                } else {
                    cloth
                }
            }
            0 if up > 0.76 => BULB,
            0 if up > 0.32 => {
                // Brightest under the bulbs, deeper toward the counter,
                // and the goods on the shelves dark against the light.
                let light = mix(EMBER_LIGHT, WARM, smoothstep(0.32, 0.76, up) as f32);
                let goods = smoothstep(0.45, 0.7, noise2(along * 3.0, up * 8.0, k as u64 ^ salt));
                mix(light, mix(cloth, FIGURE, 0.5), (0.6 * goods) as f32)
            }
            0 => mix(cloth, FIGURE, 0.3),
            1 if up > 0.82 => cloth,
            1 if up > 0.76 => {
                let bulb = ((lateral - FRONT) / (BACK - FRONT) * 6.0).fract() < 0.5;
                if bulb { BULB } else { mix(cloth, FIGURE, 0.6) }
            }
            1 if stripe((lateral - FRONT) / (BACK - FRONT) * 5.0) => mix(CLOTH[1], FIGURE, 0.55),
            1 => mix(cloth, FIGURE, 0.68),
            _ => mix(cloth, FIGURE, 0.75),
        };
        far(color, z, 0.6)
    }

    /// How many metres along a plane `lateral` metres to the side a pixel
    /// spans, `z` metres ahead.
    fn along(&self, z: f64, lateral: f64) -> f64 {
        z * z / (lateral * self.focal)
    }

    /// The trees behind, along the far side of the bank: blossom in the
    /// shadow of the trees in front, a little light low down.
    fn behind(&self, z: f64, height: f64) -> Option<Color> {
        if height > HIGH - 1.0 {
            return None;
        }
        let cluster = noise2(z / 2.5, height / 1.5, 95);
        let low = smoothstep(BANK + 4.0, BANK, height);
        Some(far(blossom(0.1 + 0.25 * cluster + 0.2 * low), z, 0.8))
    }

    /// The city beyond the moat: office towers with their windows lit, and
    /// Tokyo Tower in its lights. `rise` gives the ray's height ahead.
    fn city(&self, x: f64, y: f64, dx: f64, rise: &impl Fn(f64) -> f64) -> Option<Color> {
        for (index, &(across, ahead, wide, tall)) in OFFICES.iter().enumerate() {
            let lateral = dx * ahead / self.focal;
            let height = rise(ahead);
            if (lateral - across).abs() > wide / 2.0 || !(0.0..tall).contains(&height) {
                continue;
            }
            let (column, row) = (x.floor() as i64, y.floor() as i64);
            let window = column.rem_euclid(2) == 0 && row.rem_euclid(2) == 1;
            let roll = hash(column, row, 101 + index as u64);
            return Some(if window && roll < 0.6 {
                mix(WINDOWS[usize::from(roll < 0.15)], HAZE, 0.25)
            } else {
                mix(OFFICE, HAZE, 0.2)
            });
        }
        self.tower(x, y, dx, rise(CITY))
    }

    /// Tokyo Tower, its lattice glowing orange, brightest low down, its
    /// two decks white with light and its antenna banded.
    fn tower(&self, x: f64, y: f64, dx: f64, height: f64) -> Option<Color> {
        let (u, v) = (dx * CITY / self.focal / TOWER, height / TOWER);
        let reach = tokyo::reach(v)?;
        let pixel = CITY / self.focal / TOWER;
        if u.abs() > reach + 0.5 * pixel || tokyo::arch(u, v) {
            return None;
        }
        let glow = mix(GILT, FLAME, v.powf(0.6) as f32);
        if v > 0.765 {
            let band = ((v - 0.765) / 0.035).floor() as i64 % 2 == 0;
            return Some(if band { glow } else { rgb(255, 228, 196) });
        }
        if v >= 0.735 || (0.425..=0.48).contains(&v) {
            return Some(mix(glow, rgb(255, 246, 230), 0.6));
        }
        // The lattice shows only where the tower is tall enough on the
        // screen to have room for it.
        let (column, row) = (x.floor() as i64, y.floor() as i64);
        let open = pixel < 0.02 && (column + row).rem_euclid(3) == 0 && u.abs() < reach - pixel;
        Some(if open { mix(EMBER, glow, 0.4) } else { glow })
    }

    /// The sky, `rising` how far above level the ray looks: violet, paler
    /// low down, warm round Tokyo Tower, and a few faint stars where the
    /// ray is not `direct`ly from the eye.
    fn sky(&self, x: f64, y: f64, dx: f64, rising: f64, direct: bool) -> Color {
        let mut color = mix(GLOW, ZENITH, smoothstep(0.0, 0.3, rising).powf(0.8) as f32);
        let tower = (TOWER * 0.4 - EYE) / CITY;
        let off = (dx / self.focal).hypot(rising - tower) / (TOWER / CITY);
        color = mix(color, rgb(150, 76, 70), (0.4 * (-2.2 * off).exp()) as f32);
        if direct && rising > 0.06 && hash(x.floor() as i64, y.floor() as i64, 111) < 0.0015 {
            color = mix(color, STAR, 0.6);
        }
        color
    }

    /// The water at `z` metres ahead, mirroring `mirrored`, which the
    /// ripples break and shake a little from side to side; `beside` gives
    /// what the water mirrors at another pixel in the same row.
    fn water(&self, x: f64, row: f64, z: f64, beside: impl Fn(i64) -> Option<Color>) -> Color {
        let t = self.clock;
        let shake = (row * 1.7 + t * 0.9).sin() + 0.5 * (row * 0.6 - t * 1.3).sin();
        let mirrored = beside((shake * (1.0 + 30.0 / z.max(10.0))).round() as i64)
            .or_else(|| beside(0))
            .unwrap_or(WATER);
        let ripple = noise(
            x / (3.0 + 150.0 / z.max(5.0)) + t * 0.25 + row * 3.7,
            row as u64,
        );
        // The lights show in the water more than the dark between them.
        let Color::Rgb(r, g, b) = mirrored else {
            return WATER;
        };
        let light = (0.3 * f64::from(r) + 0.59 * f64::from(g) + 0.11 * f64::from(b)) / 255.0;
        let still = (0.25 + 0.75 * light) * (0.75 + 0.25 * smoothstep(10.0, 200.0, z));
        let color = mix(
            WATER,
            mirrored,
            (still * (0.35 + 0.9 * ripple)).min(0.95) as f32,
        );
        mix(color, HAZE, (0.3 * smoothstep(100.0, END, z)) as f32)
    }

    /// Petals drifting down on the air, a pixel each, over `pixels`,
    /// `width` across and `rows` down.
    fn petals(&self, pixels: &mut [Color], width: usize, rows: usize) {
        let (wide, high) = (width as f64, rows as f64);
        let count = (wide * high / 450.0).ceil() as i64;
        let t = self.clock;
        for i in 0..count {
            let roll = |k: i64| hash(i, k, 121);
            let down = 0.6 + 0.6 * roll(0);
            let wind = 0.3 + 0.6 * roll(1);
            let y = (roll(2) * high + t * down).rem_euclid(high);
            let sway = 1.5 * (t * (0.5 + 0.4 * roll(4)) + roll(5) * 6.3).sin();
            let x = (roll(3) * (wide + 24.0) + t * wind).rem_euclid(wide + 24.0) - 12.0 + sway;
            if x < 0.0 || x >= wide {
                continue;
            }
            let at = y.floor() as usize * width + x.floor() as usize;
            if let Some(pixel) = pixels.get_mut(at) {
                *pixel = mix(*pixel, PETAL, 0.6);
            }
        }
    }
}

/// Paints the view along the moat over the whole of `area`, the lists
/// beginning a little below `horizon` rows down, in its own colours.
pub fn panorama(frame: &mut Frame, area: Rect, horizon: u16, clock: f64) {
    if area.width < 24 || area.height < 6 {
        return;
    }
    let horizon = horizon.min(area.height - 1);
    let view = View::new(area.width, area.height, horizon, clock);
    let (width, rows) = (usize::from(area.width), 2 * usize::from(area.height));
    let key = (area.width, area.height, horizon);
    let place = |i: usize| ((i % width) as f64, (i / width) as f64);
    let painted = LAID.with_borrow_mut(|laid| {
        if laid.as_ref().is_none_or(|(at, _)| *at != key) {
            let groves = (
                Grove::new(&view, width, rows, false),
                Grove::new(&view, width, rows, true),
            );
            let paints = (0..rows * width)
                .map(|i| {
                    let (x, row) = place(i);
                    view.lay(&groves, x, row)
                })
                .collect();
            *laid = Some((key, paints));
        }
        let (_, paints) = laid.as_ref()?;
        let pixels: Vec<Color> = paints
            .iter()
            .enumerate()
            .map(|(i, paint)| match *paint {
                Paint::Still(color) => color,
                Paint::Water(z, _) => {
                    let (x, row) = place(i);
                    let beside = |shift: i64| {
                        let column = (i % width) as i64 + shift;
                        if column < 0 || column >= width as i64 {
                            return None;
                        }
                        match paints.get((i as i64 + shift) as usize) {
                            Some(&Paint::Water(_, mirrored)) => Some(mirrored),
                            _ => None,
                        }
                    };
                    view.water(x, row, z, beside)
                }
            })
            .collect();
        Some(pixels)
    });
    let Some(mut pixels) = painted else {
        return;
    };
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

/// Faint lines behind the page: Tokyo Tower on the right, a branch of
/// blossom hanging in from the top left, and a line of water along the
/// foot, drawn in Braille dots.
pub fn draw(frame: &mut Frame, area: Rect, _clock: f64) {
    if area.width < 24 || area.height < 8 {
        return;
    }
    let (wide, high) = (2.0 * f64::from(area.width), 4.0 * f64::from(area.height));
    let water = high - 3.0;
    let mut canvas = Braille::new(area);
    let size = (high * 0.72).min(wide * 0.6);
    let middle = (wide - size * 0.13 - 6.0).floor() + 0.5;
    let steel = mix(NAVE, GOLD, 0.3);
    canvas.outline(
        (middle - size * 0.13, water - size - 1.0),
        (middle + size * 0.13, water),
        |x, y| {
            let (u, v) = (
                (f64::from(x) + 0.5 - middle) / size,
                (water - f64::from(y) - 0.5) / size,
            );
            let reach = tokyo::reach(v)?;
            (u.abs() <= reach.max(0.5 / size) && !tokyo::arch(u, v)).then_some((steel, false))
        },
    );
    // The branch, and the twigs off it, as fractions of the page.
    let bark = mix(NAVE, GRANITE, 0.22);
    let pink = mix(NAVE, RUBRIC, 0.36);
    let point = |(a, b): (f64, f64)| ((a * wide) as i32, (b * high.min(wide * 0.5)) as i32);
    let branch = [
        (0.0, 0.05),
        (0.12, 0.12),
        (0.24, 0.15),
        (0.34, 0.24),
        (0.42, 0.36),
        (0.46, 0.5),
    ];
    for pair in branch.windows(2) {
        canvas.line(point(pair[0]), point(pair[1]), bark);
    }
    let twigs = [
        ((0.05, 0.08), (0.06, 0.22)),
        ((0.12, 0.12), (0.15, 0.3)),
        ((0.18, 0.135), (0.22, 0.05)),
        ((0.24, 0.15), (0.26, 0.36)),
        ((0.3, 0.2), (0.36, 0.1)),
        ((0.34, 0.24), (0.33, 0.44)),
        ((0.42, 0.36), (0.5, 0.3)),
    ];
    for &(from, to) in &twigs {
        canvas.line(point(from), point(to), bark);
    }
    // Clusters of blossom along the branch and at the ends of the twigs.
    let radius = (high.min(wide * 0.5) * 0.055).max(2.5);
    let clusters = twigs
        .iter()
        .map(|&(_, to)| to)
        .chain(branch.iter().skip(1).copied());
    for (k, at) in clusters.enumerate() {
        let (cx, cy) = point(at);
        let r = radius as i32 + 1;
        for dy in -r..=r {
            for dx in -r..=r {
                let inside = f64::from(dx * dx + dy * dy) <= radius * radius;
                if inside && hash(i64::from(dx), i64::from(dy), 131 + k as u64) < 0.5 {
                    canvas.dot(cx + dx, cy + dy, pink);
                }
            }
        }
    }
    // The water: a broken line of dots along the foot.
    let line = mix(NAVE, SLATE, 0.3);
    let y = water.ceil() as i32 + 1;
    for x in 0..wide as i32 {
        if hash(i64::from(x / 3), 0, 141) < 0.55 {
            canvas.dot(x, y, line);
        }
    }
    canvas.render(frame.buffer_mut());
}
