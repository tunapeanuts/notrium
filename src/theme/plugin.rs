//! Themes of the writer's own: each a Rust file in the `themes` folder
//! beside `config.toml`, built and loaded as `crate::plugin` says.
//!
//! A theme file draws with Ratatui and yozakura-gallery. notrium puts what
//! the file leaves out after it (`plugin/tail.rs`) and builds it into a
//! library of its own (`plugin/glue.rs`), which hands notrium plain C:
//! numbers, text, and cells of a character and two colours.

use std::{
    path::Path,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use libloading::Library;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
};
use unicode_width::UnicodeWidthChar;

use super::{Page, Panorama, STONE, Theme, ThemeId, keep_painted, keep_painted_colors};
use crate::{
    config,
    graph_ui::UiId,
    plugin::{self, NONE, Recipe, export, rgb},
};

/// The version of what crosses between notrium and a theme's library, as
/// the glue gives it.
const ABI: u32 = 1;
const GLUE: &str = include_str!("plugin/glue.rs");
const TAIL: &str = include_str!("plugin/tail.rs");

const RECIPE: Recipe = Recipe {
    noun: "theme",
    folder: "themes",
    example: "moonlit-bay.rs",
    abi: ABI,
    glue: GLUE,
    tail: TAIL,
    lacking: |text| {
        (!text.contains("fn panorama"))
            .then(|| "draws no panorama; a theme needs a `fn panorama`".into())
    },
};

/// The mark of a theme that gives none or one that cannot be drawn, as the
/// glue gives it.
const DEFAULT_MARK: [&str; 4] = [
    ".........#..",
    "...##...###.",
    ".######..#..",
    "############",
];

static INSTALLED: OnceLock<Vec<Theme>> = OnceLock::new();

/// What went wrong while a theme drew, for the status line.
static TROUBLE: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The writer's own themes, once loaded.
pub fn installed() -> &'static [Theme] {
    INSTALLED.get().map_or(&[], Vec::as_slice)
}

/// Builds what needs building and loads the writer's own themes, once,
/// before the screen opens. Gives a line for each theme that could not be
/// had, or that could only in part.
pub fn load() -> Vec<String> {
    let (Some(config), Some(cache)) = (config::directory(), plugin::cache_directory(RECIPE.folder))
    else {
        return Vec::new();
    };
    let (themes, warnings) = load_from(&config.join(RECIPE.folder), &cache);
    let _ = INSTALLED.set(themes);
    warnings
}

/// What went wrong drawing a theme since this was last asked.
pub fn trouble() -> Option<String> {
    TROUBLE.lock().ok()?.pop()
}

fn load_from(folder: &Path, cache: &Path) -> (Vec<Theme>, Vec<String>) {
    plugin::load_all(
        &RECIPE,
        (folder, cache),
        theme_name,
        |name, file, library| Ok(theme(name, file, exports(library)?)),
    )
}

/// Lists the themes in yozakura-gallery, or puts the ones `names` names in
/// the `themes` folder and builds them: `notrium --add-theme [NAME...]`.
pub fn add(names: &[String]) -> Result<(), String> {
    plugin::gallery::add(&RECIPE, names, built_in)
}

/// Whether notrium comes with a theme of this name.
fn built_in(name: &str) -> bool {
    name == "stone" || ThemeId::ALL.iter().any(|theme| theme.name() == name)
}

/// What a theme is called: its file's name, without `.rs`.
fn theme_name(path: &Path) -> Result<String, String> {
    let name = plugin::name(&RECIPE, path)?;
    if built_in(&name) {
        return Err(format!(
            "{name} is the name of a theme notrium comes with; rename the file"
        ));
    }
    Ok(name)
}

type Text = unsafe extern "C" fn(*mut u8, usize) -> usize;
type Colors = unsafe extern "C" fn(*mut u32, usize) -> usize;
type DrawPanorama = unsafe extern "C" fn(u16, u16, u16, f64, *mut Drawn, *mut u8, usize) -> usize;
type DrawPage = unsafe extern "C" fn(u16, u16, f64, *mut Drawn, *mut u8, usize) -> usize;

/// What a theme's library hands notrium.
struct Exports {
    mark: Text,
    palette: Colors,
    architecture: Text,
    panorama: DrawPanorama,
    page: DrawPage,
}

/// A cell as it crosses from a theme's library: its character, and its
/// colours as `0xRRGGBB`, or [`NONE`] for a colour left as it was.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Drawn {
    symbol: u32,
    fg: u32,
    bg: u32,
}

fn exports(library: &'static Library) -> Result<Exports, String> {
    unsafe {
        Ok(Exports {
            mark: export(library, "notrium_theme_mark")?,
            palette: export(library, "notrium_theme_palette")?,
            architecture: export(library, "notrium_theme_architecture")?,
            panorama: export(library, "notrium_theme_panorama")?,
            page: export(library, "notrium_theme_page")?,
        })
    }
}

/// Text from the library, as long as it is.
fn text(get: Text) -> String {
    plugin::text(|out, capacity| unsafe { get(out, capacity) })
}

/// The theme a library draws, called `name`, from the file `file`, and what
/// in it could not be used.
fn theme(name: &str, file: &str, exports: Exports) -> (Theme, Vec<String>) {
    let mut notes = Vec::new();

    let mark = text(exports.mark);
    let rows: Vec<&str> = mark.split('\n').collect();
    let width = rows[0].len();
    let fits = rows.len() == 4
        && width > 0
        && width.is_multiple_of(2)
        && rows.iter().all(|row| row.len() == width && row.is_ascii());
    let mark = if fits {
        [0, 1, 2, 3].map(|row| &*Box::leak(rows[row].to_owned().into_boxed_str()))
    } else {
        notes.push("MARK needs four rows of the same even width; the default mark is shown".into());
        DEFAULT_MARK
    };

    let mut colors = [NONE; 13];
    let given = unsafe { (exports.palette)(colors.as_mut_ptr(), colors.len()) };
    let palette: &'static [(Color, Color)] = match given {
        0 => &[],
        13 => Box::leak(
            STONE
                .iter()
                .zip(colors)
                .map(|(&stone, color)| (stone, rgb(color).unwrap_or(stone)))
                .collect(),
        ),
        _ => {
            notes.push(format!(
                "PALETTE gives {given} colours, not one for each of the 13 stone colours; the stone is kept"
            ));
            &[]
        }
    };

    let named = text(exports.architecture);
    let ui = match UiId::parse(&named) {
        Some(ui) => ui.name(),
        None => {
            notes.push(format!(
                "ARCHITECTURE names a ui notrium has, european, japanese or one in the ui folder, not {named:?}; the town is European"
            ));
            UiId::European.name()
        }
    };

    let scenes: &'static Scenes = Box::leak(Box::new(Scenes {
        file: file.to_owned(),
        panorama: exports.panorama,
        page: exports.page,
        stopped: AtomicBool::new(false),
    }));
    let panorama: Box<Panorama> = Box::new(move |frame, area, horizon, clock| {
        scenes.panorama(frame, area, horizon, clock);
    });
    let page: Box<Page> = Box::new(move |frame, area, clock| scenes.page(frame, area, clock));
    let theme = Theme {
        name: Box::leak(name.to_owned().into_boxed_str()),
        mark,
        palette,
        ui,
        panorama: Box::leak(panorama),
        page: Box::leak(page),
    };
    (theme, notes)
}

/// The scenes of one theme, drawn by its library.
struct Scenes {
    file: String,
    panorama: DrawPanorama,
    page: DrawPage,
    /// Set once the theme has panicked: it is not asked to draw again.
    stopped: AtomicBool,
}

impl Scenes {
    fn panorama(&self, frame: &mut Frame, area: Rect, horizon: u16, clock: f64) {
        let drawn = self.ask(area, |out, message, capacity| unsafe {
            (self.panorama)(
                area.width,
                area.height,
                horizon,
                clock,
                out,
                message,
                capacity,
            )
        });
        let Some(cells) = drawn else {
            return;
        };
        let buf = frame.buffer_mut();
        for (drawn, position) in cells.iter().zip(area.positions()) {
            if let Some(cell) = buf.cell_mut(position) {
                cell.set_style(Style::reset())
                    .set_char(symbol(drawn.symbol))
                    .set_fg(rgb(drawn.fg).unwrap_or(Color::Reset))
                    .set_bg(rgb(drawn.bg).unwrap_or(Color::Reset));
            }
        }
        keep_painted(buf, area);
    }

    /// The lines behind the page are drawn in the theme's own colours, over
    /// a ground that still takes its palette.
    fn page(&self, frame: &mut Frame, area: Rect, clock: f64) {
        let drawn = self.ask(area, |out, message, capacity| unsafe {
            (self.page)(area.width, area.height, clock, out, message, capacity)
        });
        let Some(cells) = drawn else {
            return;
        };
        let buf = frame.buffer_mut();
        for (drawn, position) in cells.iter().zip(area.positions()) {
            let symbol = symbol(drawn.symbol);
            let (fg, bg) = (rgb(drawn.fg), rgb(drawn.bg));
            let Some(cell) = buf.cell_mut(position).filter(|_| symbol != ' ') else {
                continue;
            };
            cell.set_char(symbol);
            if let Some(fg) = fg {
                cell.set_fg(fg);
            }
            if let Some(bg) = bg {
                cell.set_bg(bg);
            }
            keep_painted_colors((position.x, position.y), fg, bg);
        }
    }

    /// The cells `draw` gives over `area`; or, once the theme has panicked,
    /// nothing, and what it said for the status line.
    fn ask(
        &self,
        area: Rect,
        draw: impl FnOnce(*mut Drawn, *mut u8, usize) -> usize,
    ) -> Option<Vec<Drawn>> {
        if area.is_empty() || self.stopped.load(Ordering::Relaxed) {
            return None;
        }
        let blank = Drawn {
            symbol: u32::from(' '),
            fg: NONE,
            bg: NONE,
        };
        let mut cells = vec![blank; usize::from(area.width) * usize::from(area.height)];
        let mut message = vec![0; 1024];
        let said = draw(cells.as_mut_ptr(), message.as_mut_ptr(), message.len());
        if said == 0 {
            return Some(cells);
        }
        self.stopped.store(true, Ordering::Relaxed);
        let message = plugin::said(&RECIPE, message, said, &self.file);
        if let Ok(mut trouble) = TROUBLE.lock() {
            trouble.push(format!("themes/{} stopped drawing: {message}", self.file));
        }
        None
    }
}

/// A character that takes one cell, or a space.
fn symbol(code: u32) -> char {
    char::from_u32(code)
        .filter(|c| c.width() == Some(1))
        .unwrap_or(' ')
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf};

    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};

    use super::*;
    use crate::theme::{NAVE, SEA};

    #[test]
    fn a_theme_is_named_for_its_file() {
        let name = |file: &str| theme_name(Path::new(file));
        assert_eq!(name("themes/moonlit-bay.rs"), Ok("moonlit-bay".into()));
        assert_eq!(
            name("themes/Harbour_Lights.rs"),
            Ok("harbour_lights".into())
        );
        assert!(name("themes/my theme.rs").is_err());
        assert!(name("themes/夜桜.rs").is_err());
        // The themes notrium comes with keep their names.
        assert!(name("themes/yozakura.rs").is_err());
        assert!(name("themes/stone.rs").is_err());
    }

    #[test]
    fn the_glue_knows_the_stone_and_the_default_mark() {
        let stone = GLUE.split("const STONE").nth(1).unwrap();
        let mut rest = stone;
        for color in STONE {
            let Color::Rgb(r, g, b) = color else {
                unreachable!()
            };
            let written = format!("Color::Rgb({r}, {g}, {b})");
            let at = rest.find(&written).unwrap_or_else(|| panic!("{written}"));
            rest = &rest[at + written.len()..];
        }
        let mut rest = GLUE.split("pub const MARK").nth(1).unwrap();
        for row in DEFAULT_MARK {
            let at = rest
                .find(&format!("\"{row}\""))
                .unwrap_or_else(|| panic!("{row}"));
            rest = &rest[at..];
        }
        assert!(GLUE.contains(&format!(
            "pub extern \"C\" fn notrium_theme_abi() -> u32 {{\n    {ABI}\n}}"
        )));
    }

    #[test]
    fn a_file_that_is_no_theme_is_named_and_left_out() {
        let root = env::temp_dir().join(format!("notrium-plugins-{}", std::process::id()));
        let folder = root.join("themes");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("still-life.rs"),
            "pub const MARK: [&str; 4] = [\"##\"; 4];\n",
        )
        .unwrap();
        fs::write(folder.join("venice.rs"), "pub fn panorama() {}\n").unwrap();
        fs::write(folder.join("notes.txt"), "not a theme").unwrap();
        let (themes, warnings) = load_from(&folder, &root.join("cache"));
        assert!(themes.is_empty());
        assert_eq!(
            warnings,
            [
                "themes/still-life.rs: draws no panorama; a theme needs a `fn panorama`",
                "themes/venice.rs: venice is the name of a theme notrium comes with; rename the file",
            ]
        );
        // Nothing was built, so nothing is kept.
        assert!(!root.join("cache/lib").exists());
        assert_eq!(
            load_from(&root.join("missing"), &root.join("cache"))
                .0
                .len(),
            0
        );
        fs::remove_dir_all(root).unwrap();
    }

    /// A library as the glue builds it, for a theme that gives everything:
    /// a sea under a sky, and a line of dots along the page.
    mod full {
        use super::*;

        pub unsafe extern "C" fn mark(out: *mut u8, capacity: usize) -> usize {
            put(b"..##\n.###\n####\n####", out, capacity)
        }

        pub unsafe extern "C" fn palette(out: *mut u32, capacity: usize) -> usize {
            for i in 0..capacity.min(13) {
                unsafe { out.add(i).write(0x10_20_30 + i as u32) };
            }
            13
        }

        pub unsafe extern "C" fn architecture(out: *mut u8, capacity: usize) -> usize {
            put(b"Japanese", out, capacity)
        }

        pub unsafe extern "C" fn panorama(
            width: u16,
            height: u16,
            horizon: u16,
            _: f64,
            out: *mut Drawn,
            _: *mut u8,
            _: usize,
        ) -> usize {
            for y in 0..height {
                for x in 0..width {
                    let (symbol, fg, bg) = if y < horizon {
                        ('▀', 0x0a_0b_0c, 0x0d_0e_0f)
                    } else {
                        (' ', NONE, 0x11_22_33)
                    };
                    let at = usize::from(y) * usize::from(width) + usize::from(x);
                    let cell = Drawn {
                        symbol: u32::from(symbol),
                        fg,
                        bg,
                    };
                    unsafe { out.add(at).write(cell) };
                }
            }
            0
        }

        pub unsafe extern "C" fn page(
            width: u16,
            height: u16,
            _: f64,
            out: *mut Drawn,
            _: *mut u8,
            _: usize,
        ) -> usize {
            let last = usize::from(height - 1) * usize::from(width);
            for x in 0..usize::from(width) {
                let cell = Drawn {
                    symbol: u32::from('⣀'),
                    fg: 0x40_50_60,
                    bg: NONE,
                };
                unsafe { out.add(last + x).write(cell) };
            }
            0
        }

        fn put(text: &[u8], out: *mut u8, capacity: usize) -> usize {
            let length = text.len().min(capacity);
            if length > 0 {
                unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), out, length) };
            }
            text.len()
        }

        pub fn exports() -> Exports {
            Exports {
                mark,
                palette,
                architecture,
                panorama,
                page,
            }
        }
    }

    fn drawn(draw: impl FnOnce(&mut Frame)) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(6, 4)).unwrap();
        terminal.draw(draw).unwrap();
        terminal.backend().buffer().clone()
    }

    #[test]
    fn a_library_gives_its_mark_palette_architecture_and_scenes() {
        let (theme, notes) = theme("harbour", "harbour.rs", full::exports());
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(theme.name, "harbour");
        assert_eq!(theme.mark, ["..##", ".###", "####", "####"]);
        assert_eq!(theme.ui, "japanese");
        assert_eq!(theme.palette.len(), 13);
        assert_eq!(theme.palette[0], (STONE[0], Color::Rgb(0x10, 0x20, 0x30)));
        assert_eq!(theme.palette[12].1, Color::Rgb(0x10, 0x20, 0x3c));

        // The scene keeps its own colours through the palette.
        let palette = theme.palette;
        let mut buffer = drawn(|frame| (theme.panorama)(frame, frame.area(), 1, 0.0));
        assert_eq!(buffer[(0, 0)].symbol(), "▀");
        assert_eq!(buffer[(0, 0)].fg, Color::Rgb(10, 11, 12));
        assert_eq!(buffer[(5, 3)].bg, Color::Rgb(0x11, 0x22, 0x33));
        let area = buffer.area;
        recolored(&mut buffer, area, palette);
        assert_eq!(buffer[(5, 3)].bg, Color::Rgb(0x11, 0x22, 0x33));

        // The page's dots keep theirs, and its ground takes the palette.
        let mut buffer = drawn(|frame| {
            let area = frame.area();
            frame
                .buffer_mut()
                .set_style(area, Style::new().fg(SEA).bg(NAVE));
            (theme.page)(frame, area, 0.0);
        });
        assert_eq!(buffer[(2, 3)].symbol(), "⣀");
        assert_eq!(buffer[(2, 2)].symbol(), " ");
        recolored(&mut buffer, area, palette);
        assert_eq!(buffer[(2, 3)].fg, Color::Rgb(0x40, 0x50, 0x60));
        assert_eq!(buffer[(2, 3)].bg, Color::Rgb(0x10, 0x20, 0x31));
        assert_eq!(buffer[(2, 2)].bg, Color::Rgb(0x10, 0x20, 0x31));
        assert_eq!(buffer[(2, 2)].fg, Color::Rgb(0x10, 0x20, 0x39));
    }

    /// The palette applied as a frame ends, as `ThemeId::colorize` does.
    fn recolored(buffer: &mut Buffer, area: Rect, palette: &[(Color, Color)]) {
        super::super::colorize_with(palette, buffer, area);
    }

    mod broken {
        use super::*;

        pub unsafe extern "C" fn mark(out: *mut u8, capacity: usize) -> usize {
            let text = b"#\n##";
            let length = text.len().min(capacity);
            if length > 0 {
                unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), out, length) };
            }
            text.len()
        }

        pub unsafe extern "C" fn palette(_: *mut u32, _: usize) -> usize {
            3
        }

        pub unsafe extern "C" fn architecture(_: *mut u8, _: usize) -> usize {
            0
        }

        pub unsafe extern "C" fn panorama(
            _: u16,
            _: u16,
            _: u16,
            _: f64,
            _: *mut Drawn,
            message: *mut u8,
            capacity: usize,
        ) -> usize {
            let said = b"panicked at src/theme.rs:12:5:\nindex out of bounds";
            let length = said.len().min(capacity);
            unsafe { std::ptr::copy_nonoverlapping(said.as_ptr(), message, length) };
            said.len()
        }

        pub unsafe extern "C" fn page(
            _: u16,
            _: u16,
            _: f64,
            _: *mut Drawn,
            _: *mut u8,
            _: usize,
        ) -> usize {
            0
        }
    }

    #[test]
    fn what_cannot_be_used_is_told_and_a_panic_stops_the_theme() {
        let exports = Exports {
            mark: broken::mark,
            palette: broken::palette,
            architecture: broken::architecture,
            panorama: broken::panorama,
            page: broken::page,
        };
        let (theme, notes) = theme("tide", "tide.rs", exports);
        assert_eq!(theme.mark, DEFAULT_MARK);
        assert!(theme.palette.is_empty());
        assert_eq!(theme.ui, "european");
        assert_eq!(notes.len(), 3, "{notes:?}");
        let buffer = drawn(|frame| (theme.panorama)(frame, frame.area(), 1, 0.0));
        assert_eq!(buffer[(0, 0)].symbol(), " ");
        let told = trouble().unwrap();
        assert_eq!(
            told,
            "themes/tide.rs stopped drawing: panicked at tide.rs:12:5: index out of bounds"
        );
        // It is not asked again, so it is told once.
        drawn(|frame| (theme.panorama)(frame, frame.area(), 1, 0.0));
        assert!(trouble().is_none());
    }

    /// Builds the sample theme in `docs/themes` with Cargo, as a writer's
    /// own theme is built, and draws it. It needs Cargo and the network the
    /// first time, so it runs only when asked:
    /// `cargo test --release builds_the_sample_theme -- --ignored`.
    #[test]
    #[ignore]
    fn builds_the_sample_theme() {
        let root = env::temp_dir().join(format!("notrium-sample-theme-{}", std::process::id()));
        let folder = root.join("themes");
        fs::create_dir_all(&folder).unwrap();
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/themes/moonlit-bay.rs");
        fs::copy(sample, folder.join("moonlit-bay.rs")).unwrap();
        let cache = env::var_os("NOTRIUM_THEME_CACHE")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("cache"));
        let (themes, warnings) = load_from(&folder, &cache);
        assert!(warnings.is_empty(), "{warnings:?}");
        let theme = &themes[0];
        assert_eq!(theme.name, "moonlit-bay");
        assert_eq!(theme.palette.len(), 13);
        let buffer = drawn(|frame| (theme.panorama)(frame, frame.area(), 1, 0.0));
        assert!(buffer.content.iter().all(|cell| cell.bg != Color::Reset));
        assert!(trouble().is_none());
        // Built once: the second start finds the library it built.
        let built = fs::read_dir(cache.join("lib")).unwrap().count();
        assert_eq!(load_from(&folder, &cache).0.len(), 1);
        assert_eq!(fs::read_dir(cache.join("lib")).unwrap().count(), built);
        fs::remove_dir_all(root).unwrap();
    }
}
