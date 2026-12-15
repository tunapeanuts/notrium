//! Palette and small colour/easing helpers shared by every screen.
//!
//! The colours of an abbey on a tidal island, at night: dark granite in
//! shadow, mortar lines, parchment pages, slate roofs, the grey-green bay and
//! its sand. Everything that stands still is stone; gold is kept for light
//! that moves (a passing sun, a save, fresh ink), like the gilded archangel
//! on the spire catching the evening. The ground is near black, the greys
//! only faintly warm (neither blue nor brown), and nothing is paper white.

use std::{collections::HashMap, fs, io, path::Path};

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

/// Visual identity. More themes can supply their own palette and backdrop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeId {
    #[default]
    Stone,
    SainteChapelle,
}

impl ThemeId {
    pub fn name(self) -> &'static str {
        match self {
            Self::Stone => "stone",
            Self::SainteChapelle => "chapelle",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "stone" => Some(Self::Stone),
            "chapelle" | "sainte-chapelle" => Some(Self::SainteChapelle),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Stone => Self::SainteChapelle,
            Self::SainteChapelle => Self::Stone,
        }
    }

    pub fn load(root: &Path) -> Self {
        fs::read_to_string(root.join(".notrium/theme"))
            .ok()
            .and_then(|value| Self::parse(&value))
            .unwrap_or_default()
    }

    pub fn save(self, root: &Path) -> io::Result<()> {
        let directory = root.join(".notrium");
        fs::create_dir_all(&directory)?;
        fs::write(directory.join("theme"), self.name())
    }

    /// Map the existing semantic stone colours to the chosen palette after
    /// rendering. The geometry is shared; the backdrop is selected separately.
    pub fn colorize(self, buffer: &mut Buffer, area: Rect) {
        if self == Self::Stone {
            return;
        }
        let mut mapped = HashMap::new();
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                if let Some(cell) = buffer.cell_mut((x, y)) {
                    cell.fg = *mapped
                        .entry(cell.fg)
                        .or_insert_with(|| chapel_color(cell.fg));
                    cell.bg = *mapped
                        .entry(cell.bg)
                        .or_insert_with(|| chapel_color(cell.bg));
                }
            }
        }
    }
}

const CHAPELLE: [(Color, Color); 13] = [
    (SHADOW, Color::Rgb(16, 16, 28)),
    (NAVE, Color::Rgb(22, 22, 40)),
    (APSE, Color::Rgb(34, 35, 59)),
    (MORTAR, Color::Rgb(72, 78, 116)),
    (GRANITE, Color::Rgb(150, 155, 188)),
    (IVORY, Color::Rgb(244, 236, 216)),
    (TAWNY, Color::Rgb(167, 139, 250)),
    (GOLD, Color::Rgb(242, 198, 109)),
    (SLATE, Color::Rgb(65, 105, 225)),
    (SEA, Color::Rgb(53, 201, 154)),
    (SAND, Color::Rgb(196, 169, 119)),
    (RUST, Color::Rgb(230, 57, 104)),
    (RUBRIC, Color::Rgb(230, 93, 135)),
];

fn chapel_color(color: Color) -> Color {
    let Color::Rgb(r, g, b) = color else {
        return color;
    };
    let mut best = None;
    for (source, target) in CHAPELLE {
        let Color::Rgb(sr, sg, sb) = source else {
            continue;
        };
        let distance = i32::from(r.abs_diff(sr)).pow(2)
            + i32::from(g.abs_diff(sg)).pow(2)
            + i32::from(b.abs_diff(sb)).pow(2);
        if best.is_none_or(|(prior, _, _)| distance < prior) {
            best = Some((distance, source, target));
        }
    }
    let Some((_, Color::Rgb(sr, sg, sb), Color::Rgb(tr, tg, tb))) = best else {
        return color;
    };
    let shift = |value: u8, base: u8, target: u8| -> u8 {
        (i16::from(target) + (i16::from(value) - i16::from(base)) * 3 / 4).clamp(0, 255) as u8
    };
    Color::Rgb(shift(r, sr, tr), shift(g, sg, tg), shift(b, sb, tb))
}

// Structure: the wall, panels, highlighted rows, mortar lines, granite, the page.
pub const SHADOW: Color = Color::Rgb(18, 17, 16);
pub const NAVE: Color = Color::Rgb(26, 25, 23);
pub const APSE: Color = Color::Rgb(40, 38, 35);
pub const MORTAR: Color = Color::Rgb(72, 69, 65);
pub const GRANITE: Color = Color::Rgb(146, 141, 133);
pub const IVORY: Color = Color::Rgb(214, 207, 195);
/// Weathered stone: the accent for anything that does not move.
pub const TAWNY: Color = Color::Rgb(178, 165, 146);

// Light: gold where it falls.
pub const GOLD: Color = Color::Rgb(198, 162, 108);

// Quiet colours from the bay: slate roofs, sea, sand, and weathered iron.
pub const SLATE: Color = Color::Rgb(124, 136, 150);
pub const SEA: Color = Color::Rgb(124, 146, 136);
pub const SAND: Color = Color::Rgb(172, 158, 134);
pub const RUST: Color = Color::Rgb(168, 98, 86);
/// Rubric: the faded red ink scribes kept for titles.
pub const RUBRIC: Color = Color::Rgb(192, 124, 104);

fn channels(color: Color) -> (f32, f32, f32) {
    match color {
        Color::Rgb(r, g, b) => (f32::from(r), f32::from(g), f32::from(b)),
        Color::Black => (0.0, 0.0, 0.0),
        Color::White => (255.0, 255.0, 255.0),
        Color::Gray => (190.0, 190.0, 190.0),
        Color::DarkGray => (100.0, 100.0, 100.0),
        _ => channels(IVORY),
    }
}

/// Linear blend in RGB space. `t = 0` is `a`, `t = 1` is `b`.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let (ar, ag, ab) = channels(a);
    let (br, bg, bb) = channels(b);
    Color::Rgb(
        (ar + (br - ar) * t).round() as u8,
        (ag + (bg - ag) * t).round() as u8,
        (ab + (bb - ab) * t).round() as u8,
    )
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = 1.0 - t.clamp(0.0, 1.0);
    1.0 - t * t * t
}

pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_switch_changes_colours_and_loads_per_vault() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 2, 1));
        buffer.cell_mut((0, 0)).unwrap().set_fg(SHADOW);
        buffer.cell_mut((1, 0)).unwrap().set_fg(SEA);
        ThemeId::SainteChapelle.colorize(&mut buffer, Rect::new(0, 0, 2, 1));
        assert_eq!(buffer[(0, 0)].fg, Color::Rgb(16, 16, 28));
        assert_eq!(buffer[(1, 0)].fg, Color::Rgb(53, 201, 154));
        let path = std::env::temp_dir().join(format!("notrium-theme-test-{}", std::process::id()));
        ThemeId::SainteChapelle.save(&path).unwrap();
        assert_eq!(ThemeId::load(&path), ThemeId::SainteChapelle);
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn mixing_reaches_both_ends() {
        assert_eq!(mix(SHADOW, GOLD, 0.0), SHADOW);
        assert_eq!(mix(SHADOW, GOLD, 1.0), GOLD);
    }

    #[test]
    fn easing_is_bounded() {
        for f in [ease_out_cubic, ease_in_out] {
            assert!(f(0.0).abs() < 1e-6);
            assert!((f(1.0) - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn text_colours_stay_readable_on_the_wall() {
        let luminance = |c: Color| {
            let (r, g, b) = channels(c);
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        for color in [GRANITE, IVORY, TAWNY, GOLD, SLATE, SEA, SAND, RUST, RUBRIC] {
            assert!(luminance(color) - luminance(SHADOW) > 70.0, "{color:?}");
        }
    }

    #[test]
    fn accents_stay_muted() {
        // Saturation as (max - min) / max: nothing as loud as a jewel tone.
        for color in [TAWNY, GOLD, SLATE, SEA, SAND, RUST, RUBRIC] {
            let (r, g, b) = channels(color);
            let (max, min) = (r.max(g).max(b), r.min(g).min(b));
            assert!((max - min) / max < 0.5, "{color:?}");
        }
    }
}
