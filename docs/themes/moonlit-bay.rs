//! A theme of your own for notrium: a bay under the moon, with hills
//! beyond, a village on the headland and the moon's path on the water. The
//! clouds drift and the water shimmers; nothing blinks. It is the theme
//! `moonlit-bay` of yozakura-gallery.
//!
//! Put this file in `~/.config/notrium/themes/` and start notrium: it is
//! built once, and `Ctrl+T` comes to it after the themes notrium comes
//! with. The file's name, without `.rs`, is the theme's name.

use ratatui::style::Color;
use yozakura_gallery::{
    Braille, Pixels,
    color::{mix, rgb},
    noise::{hash, noise, noise2},
    shape::{profile, smoothstep},
};

/// The mark beside the name in the header: four rows of Braille dots, `#`
/// for a dot, as wide as you like, two dots to a character.
pub const MARK: [&str; 4] = [
    ".........##.",
    "........#...",
    "###.....##..",
    "############",
];

/// What each of the stone colours notrium draws its screens in becomes:
/// shadow, nave, apse, mortar, granite, ivory, tawny, gold, slate, sea,
/// sand, rust and rubric.
pub const PALETTE: [Color; 13] = [
    rgb(8, 10, 24),
    rgb(14, 16, 36),
    rgb(28, 28, 58),
    rgb(60, 58, 96),
    rgb(140, 138, 170),
    rgb(232, 228, 214),
    rgb(206, 190, 150),
    WINDOW,
    rgb(110, 124, 170),
    rgb(96, 130, 160),
    rgb(180, 170, 150),
    rgb(176, 104, 110),
    rgb(214, 140, 130),
];

/// The ui the Graph's town is drawn in, unless the vault chooses one:
/// `"european"` or `"japanese"`.
pub const ARCHITECTURE: &str = "european";

const ZENITH: Color = rgb(8, 10, 34);
const LOW_SKY: Color = rgb(58, 46, 92);
const MOONLIGHT: Color = rgb(250, 242, 216);
const CLOUD: Color = rgb(70, 64, 104);
const HILLS: Color = rgb(30, 30, 58);
const LAND: Color = rgb(12, 12, 24);
const WINDOW: Color = rgb(250, 190, 110);
const SEA: Color = rgb(14, 18, 42);

/// The headland on the left: how far across the picture, and how high
/// above the horizon as a share of the sky.
const HEADLAND: [(f64, f64); 5] = [
    (0.0, 0.32),
    (0.16, 0.27),
    (0.27, 0.16),
    (0.33, 0.03),
    (0.37, 0.0),
];

/// The scene behind the Home screen: `width` pixels across and `rows`
/// down, two to a row of the screen, its horizon `horizon` pixels down, at
/// `seconds` on the clock.
pub fn panorama(width: u16, rows: u16, horizon: u16, seconds: f64) -> Pixels {
    let bay = Bay::new(width, rows, horizon, seconds);
    Pixels::from_fn(width, rows, |x, row| {
        // The middle of the pixel, so that shapes sit evenly on it.
        bay.pixel(f64::from(x) + 0.5, f64::from(row) + 0.5)
    })
}

/// Faint lines behind the page: the moon and the line of the water, in
/// Braille dots over `width` cells across and `height` down.
pub fn page(width: u16, height: u16, _seconds: f64) -> Braille {
    let mut lines = Braille::new(width, height);
    let (wide, high) = (2.0 * f64::from(width), 4.0 * f64::from(height));
    // Faint: the page's ground, a little toward the moonlight.
    let faint = mix(PALETTE[1], MOONLIGHT, 0.22);
    let (middle, radius) = ((wide - 0.12 * high).floor() + 0.5, 0.08 * high);
    lines.outline(
        (middle - radius, 0.1 * high),
        (middle + radius, 0.1 * high + 2.0 * radius),
        |x, y| {
            let (dx, dy) = (
                f64::from(x) + 0.5 - middle,
                f64::from(y) + 0.5 - 0.1 * high - radius,
            );
            (dx.hypot(dy) <= radius).then_some((faint, false))
        },
    );
    let water = (high - 3.0) as i32;
    for x in 0..wide as i32 {
        if hash(i64::from(x / 3), 0, 9) < 0.55 {
            lines.dot(x, water, faint);
        }
    }
    lines
}

/// The bay in a picture `wide` pixels across and `high` down. Everything
/// is placed as a share of the sky or of the picture, so that it keeps its
/// look at any size.
struct Bay {
    wide: f64,
    high: f64,
    horizon: f64,
    moon: (f64, f64),
    radius: f64,
    seconds: f64,
}

impl Bay {
    fn new(width: u16, rows: u16, horizon: u16, seconds: f64) -> Self {
        let (wide, high) = (f64::from(width), f64::from(rows));
        let horizon = f64::from(horizon).clamp(1.0, (high - 1.0).max(1.0));
        Self {
            wide,
            high,
            horizon,
            // The moon's middle on the middle of a pixel, so that it is
            // round however small.
            moon: ((0.72 * wide).floor() + 0.5, (0.45 * horizon).floor() + 0.5),
            radius: (0.08 * horizon).max(2.5),
            seconds,
        }
    }

    fn pixel(&self, x: f64, y: f64) -> Color {
        let headland = self.headland(x);
        if (headland..self.horizon).contains(&y) {
            return if self.window(x, y, headland) {
                WINDOW
            } else {
                LAND
            };
        }
        if y >= self.horizon {
            return self.water(x, y);
        }
        let ridge = self.horizon
            - self.horizon * (0.065 + 0.1 * noise(x / 18.0, 1) + 0.03 * noise(x / 5.0, 2));
        if y >= ridge {
            // The hills fade into the haze along the horizon.
            let haze = smoothstep(ridge, self.horizon, y);
            return mix(HILLS, LOW_SKY, (0.5 * haze) as f32);
        }
        self.sky(x, y)
    }

    /// How far down the top of the headland lies at `x`.
    fn headland(&self, x: f64) -> f64 {
        self.horizon - self.horizon * profile(&HEADLAND, x / self.wide)
    }

    /// Whether a window is lit at `(x, y)` on the headland: a few, near
    /// its top, always the same ones.
    fn window(&self, x: f64, y: f64, headland: f64) -> bool {
        (headland + 1.0..headland + 6.0).contains(&y) && hash(x as i64, y as i64, 5) < 0.06
    }

    /// The sky: deep overhead and paler low down, with stars, the moon and
    /// its glow, and thin cloud drifting across it.
    fn sky(&self, x: f64, y: f64) -> Color {
        let mut color = mix(ZENITH, LOW_SKY, (y / self.horizon).powf(1.6) as f32);
        let distance = (x - self.moon.0).hypot(y - self.moon.1);
        if distance < self.radius {
            return MOONLIGHT;
        }
        // Stars only where the sky is dark: high up and away from the moon.
        let dark = smoothstep(0.7 * self.horizon, 0.2 * self.horizon, y)
            * smoothstep(3.0 * self.radius, 6.0 * self.radius, distance);
        let (column, row) = (x as i64, y as i64);
        if hash(column, row, 3) < 0.006 * dark {
            let bright = 0.4 + 0.4 * hash(column, row, 4);
            color = mix(color, MOONLIGHT, bright as f32);
        }
        let glow = 1.0 - smoothstep(self.radius, 7.0 * self.radius, distance);
        color = mix(color, MOONLIGHT, (0.35 * glow * glow) as f32);
        // Cloud in a band across the sky, drifting slowly to the right,
        // lit where it passes near the moon.
        let (sky, t) = (self.horizon, self.seconds);
        let band = smoothstep(0.24 * sky, 0.48 * sky, y) * smoothstep(0.89 * sky, 0.65 * sky, y);
        let cloud = smoothstep(0.55, 0.8, noise2(x / 16.0 - t * 0.04, y / 3.0, 7)) * band;
        let lit = mix(CLOUD, MOONLIGHT, (0.6 * glow) as f32);
        mix(color, lit, (0.8 * cloud) as f32)
    }

    /// The water: darkening toward the shore, with the headland mirrored in
    /// it and the moon's path on it, both broken by ripples that run with
    /// the clock.
    fn water(&self, x: f64, y: f64) -> Color {
        let near = (y - self.horizon) / (self.high - self.horizon).max(1.0);
        let mut color = mix(mix(LOW_SKY, SEA, 0.5), SEA, near.sqrt() as f32);
        let row = y.floor();
        let t = self.seconds;
        // The headland upside down, shaken a little from side to side.
        let (shaken, mirrored) = (
            x + 0.8 * (row * 1.3 + t * 0.8).sin(),
            2.0 * self.horizon - y,
        );
        let headland = self.headland(shaken);
        if mirrored >= headland {
            color = mix(color, LAND, 0.7);
            if self.window(shaken, mirrored, headland) {
                color = mix(color, WINDOW, 0.35);
            }
        }
        // The path is narrow far off and widens toward the shore.
        let half = 0.01 * self.wide + 0.06 * self.wide * near;
        let path = smoothstep(half, 0.3 * half, (x - self.moon.0).abs());
        // Ripples: short streaks along each row, sliding to and fro.
        let slide = (t * 0.7 + row * 1.7).sin() + row * 3.1;
        let ripple = noise(x / (2.0 + 6.0 * near) + slide, row as u64);
        let glint = smoothstep(0.55, 0.85, ripple) * path;
        mix(color, MOONLIGHT, (0.85 * glint + 0.08 * path) as f32)
    }
}
