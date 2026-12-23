//! Themes, and the palette and small colour/easing helpers shared by every
//! screen. A theme is one Rust file: those notrium comes with are files
//! from yozakura-gallery, built in by [`builtin`], and the writer's own come
//! from files beside the config, built and loaded by [`plugin`].
//! [`ThemeId::theme`] finds what each brings.
//!
//! The colours of an abbey on a tidal island, at night: dark granite in
//! shadow, mortar lines, parchment pages, slate roofs, the grey-green bay and
//! its sand. Everything that stands still is stone; gold is kept for light
//! that moves (a passing sun, a save, fresh ink), like the gilded archangel
//! on the spire catching the evening. The ground is near black, the greys
//! only faintly warm (neither blue nor brown), and nothing is paper white.

pub mod builtin;
pub mod plugin;

use std::{cell::RefCell, collections::HashMap, fs, io, path::Path};

use ratatui::{Frame, buffer::Buffer, layout::Rect, style::Color};

/// Everything a theme brings, taken from its file.
pub struct Theme {
    /// What `--theme` and the vault's `.notrium/theme` call it.
    pub name: &'static str,
    /// The mark beside the name in the header: four rows of Braille dots,
    /// `#` for a dot, one character tall so it stands on the header's rule
    /// without crossing it.
    pub mark: [&'static str; 4],
    /// What each of the stone colours the screens are drawn in becomes;
    /// a colour between them moves with the nearest. Empty keeps the stone.
    pub palette: &'static [(Color, Color)],
    /// The ui the Graph's town is drawn in unless the vault chooses one:
    /// the name of one of the uis in `graph_ui`.
    pub ui: &'static str,
    /// The scene behind the Home screen, its horizon at the given row,
    /// moving with the clock.
    pub panorama: &'static Panorama,
    /// The faint lines behind the page in the Editor.
    pub page: &'static Page,
}

/// How a theme draws the scene behind the Home screen: a function, or for
/// a theme of the writer's own, the library that draws it.
pub type Panorama = dyn Fn(&mut Frame, Rect, u16, f64) + Sync;

/// How a theme draws the faint lines behind the page.
pub type Page = dyn Fn(&mut Frame, Rect, f64) + Sync;

/// Which theme the vault is drawn in.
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
    /// The wooden stage of Kiyomizu in Kyoto over maples in autumn, lit up
    /// at night: the violet night, the gold of the lit hall, and the red
    /// and orange of the maples.
    Kiyomizu,
    /// A theme of the writer's own, built from a file in the `themes`
    /// folder beside the config: the one at this place among them.
    Plugin(u16),
}

impl ThemeId {
    /// Every theme notrium comes with, in the order switching goes through
    /// them; the writer's own come after them, by their names.
    pub const ALL: [Self; 8] = [
        Self::MontSaintMichel,
        Self::Edinburgh,
        Self::Venice,
        Self::Dubrovnik,
        Self::MidnightTokyo,
        Self::MountFuji,
        Self::Yozakura,
        Self::Kiyomizu,
    ];

    /// What the theme brings, from its file.
    pub fn theme(self) -> &'static Theme {
        match self {
            Self::MontSaintMichel => &builtin::MONT_SAINT_MICHEL,
            Self::Edinburgh => &builtin::EDINBURGH,
            Self::Venice => &builtin::VENICE,
            Self::Dubrovnik => &builtin::DUBROVNIK,
            Self::MidnightTokyo => &builtin::MIDNIGHT_TOKYO,
            Self::MountFuji => &builtin::MOUNT_FUJI,
            Self::Yozakura => &builtin::YOZAKURA,
            Self::Kiyomizu => &builtin::KIYOMIZU,
            Self::Plugin(at) => plugin::installed()
                .get(usize::from(at))
                .unwrap_or(&builtin::MONT_SAINT_MICHEL),
        }
    }

    /// Every theme there is: those notrium comes with, then the writer's
    /// own.
    pub fn every() -> impl Iterator<Item = Self> {
        let own = plugin::installed().len().min(usize::from(u16::MAX));
        Self::ALL
            .into_iter()
            .chain((0..own as u16).map(Self::Plugin))
    }

    pub fn name(self) -> &'static str {
        self.theme().name
    }

    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim().to_ascii_lowercase();
        // "stone" is what the theme was called before it was named for its place.
        if value == "stone" {
            return Some(Self::MontSaintMichel);
        }
        Self::every().find(|theme| theme.name() == value)
    }

    pub fn next(self) -> Self {
        let mut every = Self::every();
        every.find(|&theme| theme == self);
        every.next().unwrap_or_default()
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
        colorize_with(self.theme().palette, buffer, area);
    }
}

/// What [`ThemeId::colorize`] does, with the palette given.
fn colorize_with(palette: &[(Color, Color)], buffer: &mut Buffer, area: Rect) {
    let painted = PAINTED.with_borrow_mut(std::mem::take);
    if palette.is_empty() {
        return;
    }
    let mut mapped = HashMap::new();
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buffer.cell_mut((x, y)) {
                // A painted colour is kept while nothing has been drawn
                // over the cell since.
                let kept = painted.get(&(x, y)).filter(|&&(fg, bg)| {
                    fg.is_none_or(|fg| fg == cell.fg) && bg.is_none_or(|bg| bg == cell.bg)
                });
                let (keep_fg, keep_bg) =
                    kept.map_or((false, false), |(fg, bg)| (fg.is_some(), bg.is_some()));
                if !keep_fg {
                    cell.fg = *mapped
                        .entry(cell.fg)
                        .or_insert_with(|| recolor(palette, cell.fg));
                }
                if !keep_bg {
                    cell.bg = *mapped
                        .entry(cell.bg)
                        .or_insert_with(|| recolor(palette, cell.bg));
                }
            }
        }
    }
}

/// The colours of a cell a backdrop painted in their final colours: the
/// foreground, the background, or both.
type Kept = (Option<Color>, Option<Color>);

thread_local! {
    /// Cells a backdrop has painted in their final colours for this frame,
    /// with those colours.
    static PAINTED: RefCell<HashMap<(u16, u16), Kept>> = RefCell::new(HashMap::new());
}

/// Marks the cells of `area` as painted by a backdrop in their final
/// colours: the palette leaves them as they are, unless something is drawn
/// over them before the frame is done.
pub fn keep_painted(buffer: &Buffer, area: Rect) {
    PAINTED.with_borrow_mut(|painted| {
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                if let Some(cell) = buffer.cell((x, y)) {
                    painted.insert((x, y), (Some(cell.fg), Some(cell.bg)));
                }
            }
        }
    });
}

/// Marks one cell's colours as painted in their final colours, the
/// foreground, the background or both, as [`keep_painted`] does a whole
/// area's: lines drawn over a page whose ground still takes the palette.
pub fn keep_painted_colors(position: (u16, u16), fg: Option<Color>, bg: Option<Color>) {
    PAINTED.with_borrow_mut(|painted| {
        painted.insert(position, (fg, bg));
    });
}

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

/// The stone colours, in the order a palette gives what each becomes.
pub const STONE: [Color; 13] = [
    SHADOW, NAVE, APSE, MORTAR, GRANITE, IVORY, TAWNY, GOLD, SLATE, SEA, SAND, RUST, RUBRIC,
];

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
        assert_eq!(ThemeId::parse("Kiyomizu"), Some(ThemeId::Kiyomizu));
        assert_eq!(ThemeId::parse("stone"), Some(ThemeId::MontSaintMichel));
        let mut buffer = Buffer::empty(Rect::new(0, 0, 1, 1));
        buffer[(0, 0)].set_bg(SEA);
        ThemeId::Venice.colorize(&mut buffer, Rect::new(0, 0, 1, 1));
        assert_eq!(buffer[(0, 0)].bg, Color::Rgb(96, 172, 160));
    }

    #[test]
    fn every_theme_declares_its_mark_palette_and_ui() {
        for id in ThemeId::ALL {
            let theme = id.theme();
            let width = theme.mark[0].len();
            assert!(width > 0 && width % 2 == 0, "{id:?}");
            assert!(theme.mark.iter().all(|row| row.len() == width), "{id:?}");
            // Each stone colour once, or none at all.
            if !theme.palette.is_empty() {
                let mut sources: Vec<Color> = theme.palette.iter().map(|&(from, _)| from).collect();
                sources.dedup();
                assert_eq!(sources, STONE, "{id:?}");
            }
            let japan = matches!(
                id,
                ThemeId::MidnightTokyo | ThemeId::MountFuji | ThemeId::Yozakura | ThemeId::Kiyomizu
            );
            assert_eq!(theme.ui == "japanese", japan, "{id:?}");
            assert!(crate::graph_ui::UiId::parse(theme.ui).is_some(), "{id:?}");
        }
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
