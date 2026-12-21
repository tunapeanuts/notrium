//! Palette and small colour/easing helpers shared by every screen.
//!
//! The colours of an abbey on a tidal island, at night: dark granite in
//! shadow, mortar lines, parchment pages, slate roofs, the grey-green bay and
//! its sand. Everything that stands still is stone; gold is kept for light
//! that moves (a passing sun, a save, fresh ink), like the gilded archangel
//! on the spire catching the evening. The ground is near black, the greys
//! only faintly warm (neither blue nor brown), and nothing is paper white.

use std::{cell::RefCell, collections::HashMap, fs, io, path::Path};

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

/// Visual identity. More themes can supply their own palette and backdrop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeId {
    /// Mont-Saint-Michel across its bay: dark granite, slate roofs and the
    /// grey-green water over the sand.
    #[default]
    MontSaintMichel,
    /// Edinburgh at the end of a summer evening: honey sandstone, the black
    /// crag under the castle, slate roofs and the blue of the saltire.
    Edinburgh,
    /// Venice on a fair day under thin cloud: the green of the canal, white
    /// Istrian stone, terracotta and ochre plaster under a soft blue sky.
    Venice,
    /// Dubrovnik seen from the hill above it on a summer afternoon: pale
    /// limestone walls, red roofs, the deep blue Adriatic and the turquoise
    /// of its harbour.
    Dubrovnik,
    /// Tokyo at midnight from high above it: the indigo night, Tokyo
    /// Tower's orange lights, lit windows, and the red lights on the roofs.
    MidnightTokyo,
    /// Mount Fuji on a spring morning over cherry trees in bloom and a
    /// five-storied pagoda: the blue sky, Fuji's snow, the pink of the
    /// blossom and the pagoda's vermilion.
    MountFuji,
    /// Cherry blossom at night along a moat in Tokyo: the violet night,
    /// blossom pale in the lights, paper lanterns, and Tokyo Tower's
    /// orange far off.
    Yozakura,
}

impl ThemeId {
    /// Every theme, in the order switching goes through them.
    pub const ALL: [Self; 7] = [
        Self::MontSaintMichel,
        Self::Edinburgh,
        Self::Venice,
        Self::Dubrovnik,
        Self::MidnightTokyo,
        Self::MountFuji,
        Self::Yozakura,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::MontSaintMichel => "mont-saint-michel",
            Self::Edinburgh => "edinburgh",
            Self::Venice => "venice",
            Self::Dubrovnik => "dubrovnik",
            Self::MidnightTokyo => "midnight-tokyo",
            Self::MountFuji => "mount-fuji",
            Self::Yozakura => "yozakura",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            // "stone" is what the theme was called before it was named for its place.
            "mont-saint-michel" | "stone" => Some(Self::MontSaintMichel),
            "edinburgh" => Some(Self::Edinburgh),
            "venice" => Some(Self::Venice),
            "dubrovnik" => Some(Self::Dubrovnik),
            "midnight-tokyo" => Some(Self::MidnightTokyo),
            "mount-fuji" => Some(Self::MountFuji),
            "yozakura" => Some(Self::Yozakura),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        let at = Self::ALL
            .iter()
            .position(|&theme| theme == self)
            .unwrap_or(0);
        Self::ALL[(at + 1) % Self::ALL.len()]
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
    /// rendering. The geometry is shared; the backdrop is selected separately,
    /// and a backdrop painted in its own colours keeps them.
    pub fn colorize(self, buffer: &mut Buffer, area: Rect) {
        let painted = PAINTED.with_borrow_mut(std::mem::take);
        let palette = match self {
            Self::MontSaintMichel => return,
            Self::Edinburgh => &EDINBURGH,
            Self::Venice => &VENICE,
            Self::Dubrovnik => &DUBROVNIK,
            Self::MidnightTokyo => &MIDNIGHT_TOKYO,
            Self::MountFuji => &MOUNT_FUJI,
            Self::Yozakura => &YOZAKURA,
        };
        let mut mapped = HashMap::new();
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                if let Some(cell) = buffer.cell_mut((x, y)) {
                    if painted.get(&(x, y)) == Some(&(cell.fg, cell.bg)) {
                        continue;
                    }
                    cell.fg = *mapped
                        .entry(cell.fg)
                        .or_insert_with(|| recolor(palette, cell.fg));
                    cell.bg = *mapped
                        .entry(cell.bg)
                        .or_insert_with(|| recolor(palette, cell.bg));
                }
            }
        }
    }
}

thread_local! {
    /// Cells a backdrop has painted in their final colours for this frame,
    /// with those colours.
    static PAINTED: RefCell<HashMap<(u16, u16), (Color, Color)>> = RefCell::new(HashMap::new());
}

/// Marks the cells of `area` as painted by a backdrop in their final
/// colours: the palette leaves them as they are, unless something is drawn
/// over them before the frame is done.
pub fn keep_painted(buffer: &Buffer, area: Rect) {
    PAINTED.with_borrow_mut(|painted| {
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                if let Some(cell) = buffer.cell((x, y)) {
                    painted.insert((x, y), (cell.fg, cell.bg));
                }
            }
        }
    });
}

/// The stone palette as Edinburgh has it: a dark ground with the blue of
/// the late evening in it, honey sandstone for the accents, the low sun for
/// gold, the saltire's blue and the green of the gardens, muted.
const EDINBURGH: [(Color, Color); 13] = [
    (SHADOW, Color::Rgb(15, 17, 21)),
    (NAVE, Color::Rgb(21, 24, 30)),
    (APSE, Color::Rgb(34, 38, 46)),
    (MORTAR, Color::Rgb(74, 80, 92)),
    (GRANITE, Color::Rgb(158, 151, 140)),
    (IVORY, Color::Rgb(232, 224, 206)),
    (TAWNY, Color::Rgb(204, 168, 116)),
    (GOLD, Color::Rgb(230, 184, 104)),
    (SLATE, Color::Rgb(116, 144, 180)),
    (SEA, Color::Rgb(118, 160, 118)),
    (SAND, Color::Rgb(198, 168, 126)),
    (RUST, Color::Rgb(184, 88, 74)),
    (RUBRIC, Color::Rgb(202, 114, 98)),
];

/// The stone palette as Venice has it: a dark ground with the green of the
/// lagoon in it, terracotta for the accents, gilding for gold, the sky's
/// blue, the canal's green and Venetian red, a little softened.
const VENICE: [(Color, Color); 13] = [
    (SHADOW, Color::Rgb(14, 19, 22)),
    (NAVE, Color::Rgb(19, 26, 30)),
    (APSE, Color::Rgb(31, 41, 46)),
    (MORTAR, Color::Rgb(68, 84, 90)),
    (GRANITE, Color::Rgb(152, 156, 150)),
    (IVORY, Color::Rgb(236, 228, 212)),
    (TAWNY, Color::Rgb(214, 164, 118)),
    (GOLD, Color::Rgb(230, 186, 98)),
    (SLATE, Color::Rgb(110, 152, 184)),
    (SEA, Color::Rgb(96, 172, 160)),
    (SAND, Color::Rgb(214, 182, 136)),
    (RUST, Color::Rgb(190, 86, 66)),
    (RUBRIC, Color::Rgb(204, 112, 90)),
];

/// The stone palette as Dubrovnik has it: a dark ground with the deep blue
/// of the Adriatic in it, terracotta for the accents, the low sun for gold,
/// the sea's blue, the turquoise over its rocks and the red of the roofs.
const DUBROVNIK: [(Color, Color); 13] = [
    (SHADOW, Color::Rgb(12, 18, 26)),
    (NAVE, Color::Rgb(17, 25, 35)),
    (APSE, Color::Rgb(29, 41, 55)),
    (MORTAR, Color::Rgb(68, 82, 98)),
    (GRANITE, Color::Rgb(160, 158, 150)),
    (IVORY, Color::Rgb(240, 232, 216)),
    (TAWNY, Color::Rgb(220, 150, 106)),
    (GOLD, Color::Rgb(236, 190, 102)),
    (SLATE, Color::Rgb(98, 148, 200)),
    (SEA, Color::Rgb(84, 170, 172)),
    (SAND, Color::Rgb(222, 192, 146)),
    (RUST, Color::Rgb(198, 90, 62)),
    (RUBRIC, Color::Rgb(214, 116, 84)),
];

/// The stone palette as Tokyo has it at midnight: a dark ground with the
/// indigo of the night sky in it, the orange of Tokyo Tower's lights for
/// the accents, lamplight for gold, cold office light for the blues and
/// the red of the lights on the roofs, a little toward pink.
const MIDNIGHT_TOKYO: [(Color, Color); 13] = [
    (SHADOW, Color::Rgb(10, 11, 20)),
    (NAVE, Color::Rgb(14, 16, 28)),
    (APSE, Color::Rgb(27, 29, 48)),
    (MORTAR, Color::Rgb(64, 66, 98)),
    (GRANITE, Color::Rgb(156, 154, 174)),
    (IVORY, Color::Rgb(236, 232, 242)),
    (TAWNY, Color::Rgb(240, 144, 78)),
    (GOLD, Color::Rgb(248, 198, 112)),
    (SLATE, Color::Rgb(122, 150, 226)),
    (SEA, Color::Rgb(98, 192, 206)),
    (SAND, Color::Rgb(222, 192, 162)),
    (RUST, Color::Rgb(214, 72, 88)),
    (RUBRIC, Color::Rgb(236, 110, 134)),
];

/// The stone palette as Fuji has it on a spring morning: a dark ground with
/// the blue of the sky in it, the pink of the blossom for the accents, the
/// morning sun for gold, the sky's blue, the green of the copper roofs and
/// the pagoda's vermilion.
const MOUNT_FUJI: [(Color, Color); 13] = [
    (SHADOW, Color::Rgb(15, 17, 28)),
    (NAVE, Color::Rgb(21, 23, 37)),
    (APSE, Color::Rgb(35, 38, 58)),
    (MORTAR, Color::Rgb(74, 78, 104)),
    (GRANITE, Color::Rgb(160, 160, 174)),
    (IVORY, Color::Rgb(244, 240, 242)),
    (TAWNY, Color::Rgb(238, 164, 186)),
    (GOLD, Color::Rgb(246, 204, 122)),
    (SLATE, Color::Rgb(112, 162, 232)),
    (SEA, Color::Rgb(112, 180, 162)),
    (SAND, Color::Rgb(228, 204, 180)),
    (RUST, Color::Rgb(222, 84, 64)),
    (RUBRIC, Color::Rgb(238, 126, 140)),
];

/// The stone palette as the cherry trees have it at night: a dark ground
/// with the violet of the night sky in it, the pink of the blossom in the
/// lights for the accents, Tokyo Tower's orange for gold, a violet blue,
/// the green of the grass under the lamps and the red of the lanterns.
const YOZAKURA: [(Color, Color); 13] = [
    (SHADOW, Color::Rgb(13, 11, 26)),
    (NAVE, Color::Rgb(19, 16, 36)),
    (APSE, Color::Rgb(33, 28, 58)),
    (MORTAR, Color::Rgb(72, 62, 104)),
    (GRANITE, Color::Rgb(164, 154, 186)),
    (IVORY, Color::Rgb(246, 238, 248)),
    (TAWNY, Color::Rgb(240, 168, 206)),
    (GOLD, Color::Rgb(250, 176, 92)),
    (SLATE, Color::Rgb(136, 140, 236)),
    (SEA, Color::Rgb(112, 206, 150)),
    (SAND, Color::Rgb(232, 206, 196)),
    (RUST, Color::Rgb(232, 86, 100)),
    (RUBRIC, Color::Rgb(244, 132, 172)),
];

/// A colour moved from the stone palette to `palette`: by its nearest
/// colour there, keeping most of how far it lies from it.
fn recolor(palette: &[(Color, Color)], color: Color) -> Color {
    let Color::Rgb(r, g, b) = color else {
        return color;
    };
    let mut best = None;
    for &(source, target) in palette {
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
        ThemeId::Edinburgh.colorize(&mut buffer, Rect::new(0, 0, 2, 1));
        assert_eq!(buffer[(0, 0)].fg, Color::Rgb(15, 17, 21));
        assert_eq!(buffer[(1, 0)].fg, Color::Rgb(118, 160, 118));
        let path = std::env::temp_dir().join(format!("notrium-theme-test-{}", std::process::id()));
        ThemeId::Edinburgh.save(&path).unwrap();
        assert_eq!(ThemeId::load(&path), ThemeId::Edinburgh);
        ThemeId::Venice.save(&path).unwrap();
        assert_eq!(ThemeId::load(&path), ThemeId::Venice);
        // A vault left on the theme that was retired opens at Mont-Saint-Michel.
        std::fs::write(path.join(".notrium/theme"), "chapelle").unwrap();
        assert_eq!(ThemeId::load(&path), ThemeId::MontSaintMichel);
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn switching_goes_through_every_theme_and_back() {
        let mut theme = ThemeId::MontSaintMichel;
        let mut seen = Vec::new();
        for _ in 0..ThemeId::ALL.len() {
            seen.push(theme);
            assert_eq!(ThemeId::parse(theme.name()), Some(theme));
            theme = theme.next();
        }
        assert_eq!(theme, ThemeId::MontSaintMichel);
        assert_eq!(seen, ThemeId::ALL);
        assert_eq!(ThemeId::parse("Dubrovnik"), Some(ThemeId::Dubrovnik));
        assert_eq!(
            ThemeId::parse("Midnight-Tokyo"),
            Some(ThemeId::MidnightTokyo)
        );
        assert_eq!(ThemeId::parse("Mount-Fuji"), Some(ThemeId::MountFuji));
        assert_eq!(ThemeId::parse("Yozakura"), Some(ThemeId::Yozakura));
        assert_eq!(ThemeId::parse("stone"), Some(ThemeId::MontSaintMichel));
        let mut buffer = Buffer::empty(Rect::new(0, 0, 1, 1));
        buffer[(0, 0)].set_bg(SEA);
        ThemeId::Venice.colorize(&mut buffer, Rect::new(0, 0, 1, 1));
        assert_eq!(buffer[(0, 0)].bg, Color::Rgb(96, 172, 160));
    }

    #[test]
    fn a_painted_backdrop_keeps_its_own_colours() {
        let area = Rect::new(0, 0, 2, 1);
        let mut buffer = Buffer::empty(area);
        buffer[(0, 0)].set_bg(Color::Rgb(46, 74, 114));
        buffer[(1, 0)].set_bg(Color::Rgb(46, 74, 114));
        keep_painted(&buffer, area);
        // Drawn over after: the palette takes it.
        buffer[(1, 0)].set_bg(NAVE);
        ThemeId::Edinburgh.colorize(&mut buffer, area);
        assert_eq!(buffer[(0, 0)].bg, Color::Rgb(46, 74, 114));
        assert_eq!(buffer[(1, 0)].bg, Color::Rgb(21, 24, 30));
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
