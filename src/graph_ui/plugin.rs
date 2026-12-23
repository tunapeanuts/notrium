//! Uis of the writer's own: each a Rust file in the `ui` folder beside
//! `config.toml`, built and loaded as the writer's own themes are (see
//! `crate::plugin`).
//!
//! notrium puts a few lines after the file (`plugin/tail.rs`) and builds it
//! into a library of its own (`plugin/glue.rs`). It reads the names and the
//! figures in the streets as it loads the library, and asks for each
//! miniature the first time it draws one. A building close up it asks for
//! in one go: the library draws it with the file on a canvas of its own,
//! the size of notrium's and with the pen in the same place, and hands back
//! each cell's dots and shade, which notrium lays on its own canvas. Each
//! cell so comes out as it would had notrium drawn with the file itself.

use std::{
    collections::HashMap,
    path::Path,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use ratatui::style::Color;
use yozakura_gallery::{
    Braille,
    town::{Kind, miniature_room},
};

use super::{Figure, Front, Look, Ui, UiId};
use crate::{
    config,
    plugin::{self, NONE, Recipe, export, packed, rgb},
};

/// The version of what crosses between notrium and a ui's library, as the
/// glue gives it.
const ABI: u32 = 1;
const GLUE: &str = include_str!("plugin/glue.rs");
const TAIL: &str = include_str!("plugin/tail.rs");

/// What a ui file holds, as it is written.
const NEEDS: [&str; 7] = [
    "KINDS",
    "PARTS",
    "STREET",
    "fn frame",
    "fn piece",
    "fn alone",
    "fn miniature",
];

const RECIPE: Recipe = Recipe {
    noun: "ui",
    folder: "ui",
    example: "harbour.rs",
    abi: ABI,
    glue: GLUE,
    tail: TAIL,
    lacking: |text| {
        let lacks: Vec<String> = NEEDS
            .into_iter()
            .filter(|item| !text.contains(item))
            .map(|item| format!("`{item}`"))
            .collect();
        (!lacks.is_empty()).then(|| format!("has no {}, which a ui needs", lacks.join(", ")))
    },
};

/// The most dots across and down a figure in the streets may take: at
/// full size, and in one cell.
const FIGURE: [(usize, usize); 2] = [(4, 8), (2, 4)];

static INSTALLED: OnceLock<Vec<Ui>> = OnceLock::new();

/// What went wrong while a ui drew, for the status line.
static TROUBLE: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The writer's own uis, once loaded.
pub fn installed() -> &'static [Ui] {
    INSTALLED.get().map_or(&[], Vec::as_slice)
}

/// Builds what needs building and loads the writer's own uis, once, before
/// the screen opens and before the themes, which may name them. Gives a line
/// for each ui that could not be had, or that could only in part.
pub fn load() -> Vec<String> {
    let (Some(config), Some(cache)) = (config::directory(), plugin::cache_directory(RECIPE.folder))
    else {
        return Vec::new();
    };
    let (uis, warnings) = load_from(&config.join(RECIPE.folder), &cache);
    let _ = INSTALLED.set(uis);
    warnings
}

/// What went wrong drawing with a ui since this was last asked.
pub fn trouble() -> Option<String> {
    TROUBLE.lock().ok()?.pop()
}

fn tell(line: String) {
    if let Ok(mut trouble) = TROUBLE.lock() {
        trouble.push(line);
    }
}

fn load_from(folder: &Path, cache: &Path) -> (Vec<Ui>, Vec<String>) {
    plugin::load_all(&RECIPE, (folder, cache), ui_name, |name, file, library| {
        let exports = unsafe {
            Exports {
                names: export(library, "notrium_ui_names")?,
                street_length: export(library, "notrium_ui_street_length")?,
                street: export(library, "notrium_ui_street")?,
                miniature: export(library, "notrium_ui_miniature")?,
                front: export(library, "notrium_ui_front")?,
            }
        };
        Ok(ui(name, file, exports))
    })
}

/// Lists the uis in yozakura-gallery, or puts the ones `names` names in
/// the `ui` folder and builds them: `notrium --add-ui [NAME...]`.
pub fn add(names: &[String]) -> Result<(), String> {
    plugin::gallery::add(&RECIPE, names, built_in)
}

/// Whether notrium comes with a ui of this name.
fn built_in(name: &str) -> bool {
    UiId::ALL.iter().any(|ui| ui.name() == name)
}

/// What a ui is called: its file's name, without `.rs`.
fn ui_name(path: &Path) -> Result<String, String> {
    let name = plugin::name(&RECIPE, path)?;
    if name == "theme" {
        return Err("`--ui theme` means the theme's own ui; rename the file".into());
    }
    if built_in(&name) {
        return Err(format!(
            "{name} is the name of a ui notrium comes with; rename the file"
        ));
    }
    Ok(name)
}

type Names = unsafe extern "C" fn(u32, *mut u8, usize) -> usize;
type StreetLength = unsafe extern "C" fn() -> usize;
type Street = unsafe extern "C" fn(usize, u32, *mut u8, usize) -> usize;
type Miniature = unsafe extern "C" fn(u32, usize, usize, *mut u8, usize) -> isize;
type DrawFront =
    unsafe extern "C" fn(*const Canvas, *const Asked, *mut Dotted, *mut u8, usize) -> usize;

/// What a ui's library hands notrium.
struct Exports {
    names: Names,
    street_length: StreetLength,
    street: Street,
    miniature: Miniature,
    front: DrawFront,
}

/// Where notrium draws a building close up, as it crosses: its canvas, in
/// cells, and the building's left edge and the ground it stands on, in
/// dots.
#[repr(C)]
struct Canvas {
    width: u16,
    height: u16,
    x: i32,
    ground: i32,
}

/// A [`Front`] as it crosses: a building of `kind`, or, if that is
/// [`NONE`], the notes alone in `alone`.
#[repr(C)]
struct Asked {
    kind: u32,
    heights: *const usize,
    bays: usize,
    frame: u32,
    faint: u32,
    pieces: *const Bay,
    count: usize,
    alone: *const Alone,
    notes: usize,
}

/// One bay of one storey as it crosses, and the part that stands there,
/// [`NONE`] where no note does.
#[repr(C)]
struct Bay {
    bay: usize,
    storey: usize,
    part: u32,
    color: u32,
    depth: u32,
}

/// A note alone as it crosses, at its place along the row.
#[repr(C)]
struct Alone {
    index: usize,
    seed: usize,
    color: u32,
}

/// A cell as it crosses from a ui's library: its Braille dots, the colour
/// they are in, and its shade, [`NONE`] where it has none.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Dotted {
    dots: u32,
    fg: u32,
    bg: u32,
}

/// Rows of Braille dots, `#` for a dot and `.` for none.
type Art = &'static [&'static str];

/// What a miniature is asked for by: the kind, the notes and the size.
type Asking = (Option<Kind>, usize, usize);

/// The dots of a Braille cell, by column and then row within it.
const BITS: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];

/// A ui of the writer's own, as its library draws it.
pub struct Library {
    file: String,
    miniature: Miniature,
    front: DrawFront,
    /// Set once the ui has panicked: the town is drawn European from then
    /// on.
    stopped: AtomicBool,
    /// Set once a miniature could not be used, so that it is told once.
    misdrawn: AtomicBool,
    /// The miniatures asked for so far, `None` for one that could not be
    /// used.
    miniatures: Mutex<HashMap<Asking, Option<Art>>>,
}

/// The ui a library draws, called `name`, from the file `file`, and what in
/// it could not be used.
fn ui(name: &str, file: &str, exports: Exports) -> (Ui, Vec<String>) {
    let mut notes = Vec::new();
    let european = UiId::European.ui();
    let named =
        |which| plugin::text(|out, capacity| unsafe { (exports.names)(which, out, capacity) });
    let kinds = names(&named(0)).unwrap_or_else(|| {
        notes
            .push("KINDS names each kind on a line of its own; the European names are used".into());
        european.kinds
    });
    let parts = names(&named(1)).unwrap_or_else(|| {
        notes
            .push("PARTS names each part on a line of its own; the European names are used".into());
        european.parts
    });

    let length = unsafe { (exports.street_length)() };
    let mut street: Vec<Figure> = Vec::new();
    for index in 0..length {
        let figure = |small: u32| {
            let rows = plugin::text(|out, capacity| unsafe {
                (exports.street)(index, small, out, capacity)
            });
            dots(&rows, FIGURE[small as usize])
        };
        if let (Some(full), Some(cell)) = (figure(0), figure(1)) {
            street.push((full, cell));
        }
    }
    if street.len() < length {
        notes.push(format!(
            "{} of the {length} figures in STREET are not rows of # and . of one width, within 4 × 8 dots and 2 × 4; they are left out",
            length - street.len()
        ));
    }

    let library = Library {
        file: file.to_owned(),
        miniature: exports.miniature,
        front: exports.front,
        stopped: AtomicBool::new(false),
        misdrawn: AtomicBool::new(false),
        miniatures: Mutex::new(HashMap::new()),
    };
    let ui = Ui {
        name: Box::leak(name.to_owned().into_boxed_str()),
        kinds,
        parts,
        street: Box::leak(street.into_boxed_slice()),
        look: Look::Own(Box::leak(Box::new(library))),
    };
    (ui, notes)
}

/// The names on the lines of `text`, if there are `N`.
fn names<const N: usize>(text: &str) -> Option<[&'static str; N]> {
    let names: Vec<&'static str> = text.split('\n').map(leak).collect();
    names.try_into().ok()
}

/// Rows of Braille dots from a library, `#` for a dot and `.` for none, if
/// that is what they are: every row as wide as the others, and no more than
/// `room` dots across and down.
fn dots(rows: &str, (across, down): (usize, usize)) -> Option<Art> {
    let rows: Vec<&str> = rows.split('\n').collect();
    let width = rows[0].len();
    let fits = width > 0
        && width <= across
        && rows.len() <= down
        && rows
            .iter()
            .all(|row| row.len() == width && row.bytes().all(|dot| dot == b'#' || dot == b'.'));
    fits.then(|| {
        &*Box::leak(
            rows.into_iter()
                .map(leak)
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        )
    })
}

fn leak(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

impl Library {
    /// Draws `front` as [`Ui::draw`] does on `canvas`, `width` by `height`
    /// cells; or gives `false`, once the ui has stopped.
    pub fn draw(
        &self,
        (canvas, (width, height)): (&mut Braille, (u16, u16)),
        (x, ground): (i32, i32),
        front: Front,
    ) -> bool {
        if self.stopped.load(Ordering::Relaxed) {
            return false;
        }
        let none = || (NONE, NONE);
        let (kind, heights, (frame, faint), pieces, alone) = match front {
            Front::Alone(notes) => {
                let alone: Vec<Alone> = notes
                    .iter()
                    .map(|&(index, seed, color)| Alone {
                        index,
                        seed,
                        color: packed(color),
                    })
                    .collect();
                (NONE, &[][..], none(), Vec::new(), alone)
            }
            Front::Building {
                kind,
                heights,
                ink,
                pieces,
            } => {
                let pieces: Vec<Bay> = pieces
                    .iter()
                    .map(|&((bay, storey), piece)| Bay {
                        bay,
                        storey,
                        part: piece.map_or(NONE, |piece| piece.part as u32),
                        color: piece.map_or(NONE, |piece| packed(piece.color)),
                        depth: piece.map_or(NONE, |piece| packed(piece.depth)),
                    })
                    .collect();
                let ink = (packed(ink.frame), packed(ink.faint));
                (kind as u32, heights, ink, pieces, Vec::new())
            }
        };
        let asked = Asked {
            kind,
            heights: heights.as_ptr(),
            bays: heights.len(),
            frame,
            faint,
            pieces: pieces.as_ptr(),
            count: pieces.len(),
            alone: alone.as_ptr(),
            notes: alone.len(),
        };
        let place = Canvas {
            width,
            height,
            x,
            ground,
        };
        let mut cells = vec![Dotted::default(); usize::from(width) * usize::from(height)];
        let mut message = vec![0; 1024];
        let said = unsafe {
            (self.front)(
                &place,
                &asked,
                cells.as_mut_ptr(),
                message.as_mut_ptr(),
                message.len(),
            )
        };
        if said != 0 {
            self.stop(message, said);
            return false;
        }
        lay(canvas, width, &cells);
        true
    }

    /// The miniature [`Ui::miniature`] gives, if the ui gives one that can
    /// be used.
    pub fn miniature(&self, kind: Option<Kind>, notes: usize, tier: usize) -> Option<Art> {
        if self.stopped.load(Ordering::Relaxed) {
            return None;
        }
        let mut asked = self.miniatures.lock().ok()?;
        if let Some(&art) = asked.get(&(kind, notes, tier)) {
            return art;
        }
        let code = kind.map_or(NONE, |kind| kind as u32);
        let ask = |bytes: &mut Vec<u8>| unsafe {
            (self.miniature)(code, notes, tier, bytes.as_mut_ptr(), bytes.len())
        };
        let mut bytes = vec![0; 1024];
        let mut given = ask(&mut bytes);
        if given.unsigned_abs() > bytes.len() {
            bytes = vec![0; given.unsigned_abs()];
            given = ask(&mut bytes);
        }
        if given < 0 {
            self.stop(bytes, given.unsigned_abs());
            return None;
        }
        bytes.truncate(given.unsigned_abs());
        let room = miniature_room(notes, tier);
        let art = dots(&String::from_utf8_lossy(&bytes), room);
        if art.is_none() && !self.misdrawn.swap(true, Ordering::Relaxed) {
            tell(format!(
                "ui/{}: miniature({kind:?}, {notes}, {tier}) is not rows of # and . of one width, within {} × {} dots; it is drawn European",
                self.file, room.0, room.1
            ));
        }
        asked.insert((kind, notes, tier), art);
        art
    }

    /// Stops the ui, which has panicked, and tells what it said.
    fn stop(&self, message: Vec<u8>, length: usize) {
        self.stopped.store(true, Ordering::Relaxed);
        let message = plugin::said(&RECIPE, message, length, &self.file);
        tell(format!(
            "ui/{} stopped drawing: {message}; the town is drawn European",
            self.file
        ));
    }
}

/// Lays the cells a library drew, `width` to a row, on `canvas`: each dot
/// in its cell's colour, and each shade.
fn lay(canvas: &mut Braille, width: u16, cells: &[Dotted]) {
    let width = usize::from(width).max(1);
    for (i, cell) in cells.iter().enumerate() {
        let (x, y) = ((i % width) as i32, (i / width) as i32);
        if cell.dots != 0 {
            let color = rgb(cell.fg).unwrap_or(Color::Reset);
            for (column, rows) in BITS.iter().enumerate() {
                for (row, &bit) in rows.iter().enumerate() {
                    if cell.dots & u32::from(bit) != 0 {
                        canvas.dot(2 * x + column as i32, 4 * y + row as i32, color);
                    }
                }
            }
        }
        if let Some(shade) = rgb(cell.bg) {
            canvas.shade(x, y, shade);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf};

    use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};
    use yozakura_gallery::town::{Ink, Part, Piece};

    use super::*;

    /// The tests that make a ui tell of trouble take turns, as the trouble
    /// is told to all of them.
    static TURN: Mutex<()> = Mutex::new(());

    #[test]
    fn a_ui_is_named_for_its_file() {
        let name = |file: &str| ui_name(Path::new(file));
        assert_eq!(name("ui/harbour.rs"), Ok("harbour".into()));
        assert_eq!(name("ui/Old_Town.rs"), Ok("old_town".into()));
        assert!(name("ui/my town.rs").is_err());
        // The uis notrium comes with, and the theme's, keep their names.
        assert!(name("ui/european.rs").is_err());
        assert!(name("ui/Japanese.rs").is_err());
        assert!(name("ui/theme.rs").is_err());
    }

    #[test]
    fn a_file_that_is_no_ui_is_named_and_left_out() {
        let root = env::temp_dir().join(format!("notrium-own-uis-{}", std::process::id()));
        let folder = root.join("ui");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("harbour.rs"),
            "pub const KINDS: [&str; 3] = [\"Quay\", \"Lighthouse\", \"Shed\"];\npub fn frame() {}\n",
        )
        .unwrap();
        fs::write(folder.join("european.rs"), "").unwrap();
        fs::write(folder.join("notes.txt"), "not a ui").unwrap();
        let (uis, warnings) = load_from(&folder, &root.join("cache"));
        assert!(uis.is_empty());
        assert_eq!(
            warnings,
            [
                "ui/european.rs: european is the name of a ui notrium comes with; rename the file",
                "ui/harbour.rs: has no `PARTS`, `STREET`, `fn piece`, `fn alone`, `fn miniature`, which a ui needs",
            ]
        );
        // Nothing was built, so nothing is kept.
        assert!(!root.join("cache/lib").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_uis_notrium_comes_with_pass_what_a_writers_own_must() {
        for id in UiId::ALL {
            let ui = id.ui();
            for &(full, cell) in ui.street {
                for (rows, room) in [(full, FIGURE[0]), (cell, FIGURE[1])] {
                    assert!(dots(&rows.join("\n"), room).is_some(), "{id:?} {rows:?}");
                }
            }
            let kinds = [None, Some(Kind::Hub), Some(Kind::Chain), Some(Kind::Other)];
            for kind in kinds {
                for notes in 1..40 {
                    for tier in 0..4 {
                        let rows = ui.miniature(kind, notes, tier).join("\n");
                        let room = miniature_room(notes, tier);
                        assert!(
                            dots(&rows, room).is_some(),
                            "{id:?} {kind:?} {notes} {tier}"
                        );
                    }
                }
            }
        }
    }

    /// What `front` was asked to draw: the canvas, the kind, and how many
    /// bays, pieces and notes alone.
    type Seen = (u16, u16, i32, i32, u32, usize, usize, usize);

    /// What `front` was last asked to draw.
    static ASKED: Mutex<Option<Seen>> = Mutex::new(None);

    /// A library as the glue builds it, for a ui that gives everything,
    /// though not all of it can be used.
    mod full {
        use super::*;

        pub unsafe extern "C" fn names(which: u32, out: *mut u8, capacity: usize) -> usize {
            let names: &[u8] = match which {
                0 => b"Hall\nTower\nCottage",
                _ => b"Gate\nLattice\nPane\nLamp\nStone",
            };
            put(names, out, capacity)
        }

        pub unsafe extern "C" fn street_length() -> usize {
            2
        }

        pub unsafe extern "C" fn street(
            index: usize,
            small: u32,
            out: *mut u8,
            capacity: usize,
        ) -> usize {
            let rows: &[u8] = match (index, small) {
                (0, 0) => b"#..#\n####",
                (0, _) => b"##",
                (_, 0) => b"#x",
                _ => b"#",
            };
            put(rows, out, capacity)
        }

        /// A square, but nothing for a building of thirty notes or more.
        pub unsafe extern "C" fn miniature(
            _: u32,
            notes: usize,
            _: usize,
            out: *mut u8,
            capacity: usize,
        ) -> isize {
            let rows: &[u8] = if notes < 30 { b"##\n##" } else { b"" };
            put(rows, out, capacity) as isize
        }

        /// The top two dots of the first cell in the frame's colour, and
        /// the second cell shaded in the first piece's depth.
        pub unsafe extern "C" fn front(
            canvas: *const Canvas,
            asked: *const Asked,
            out: *mut Dotted,
            _: *mut u8,
            _: usize,
        ) -> usize {
            let (canvas, asked) = unsafe { (&*canvas, &*asked) };
            *ASKED.lock().unwrap() = Some((
                canvas.width,
                canvas.height,
                canvas.x,
                canvas.ground,
                asked.kind,
                asked.bays,
                asked.count,
                asked.notes,
            ));
            let first = unsafe { &*asked.pieces };
            unsafe {
                out.write(Dotted {
                    dots: 0x03,
                    fg: asked.frame,
                    bg: NONE,
                });
                out.add(1).write(Dotted {
                    dots: 0,
                    fg: NONE,
                    bg: first.depth,
                });
                out.add(2).write(Dotted {
                    dots: 0,
                    fg: NONE,
                    bg: NONE,
                });
            }
            0
        }

        pub fn put(text: &[u8], out: *mut u8, capacity: usize) -> usize {
            let length = text.len().min(capacity);
            if length > 0 {
                unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), out, length) };
            }
            text.len()
        }

        pub fn exports() -> Exports {
            Exports {
                names,
                street_length,
                street,
                miniature,
                front,
            }
        }
    }

    /// A library whose ui panics as it draws.
    mod broken {
        use super::*;

        pub unsafe extern "C" fn names(_: u32, _: *mut u8, _: usize) -> usize {
            0
        }

        pub unsafe extern "C" fn front(
            _: *const Canvas,
            _: *const Asked,
            _: *mut Dotted,
            message: *mut u8,
            capacity: usize,
        ) -> usize {
            full::put(
                b"panicked at src/ui.rs:3:9:\nindex out of bounds",
                message,
                capacity,
            )
        }

        pub fn exports() -> Exports {
            Exports {
                names,
                front,
                ..full::exports()
            }
        }
    }

    fn rendered(canvas: &Braille, (width, height): (u16, u16)) -> Buffer {
        let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
        canvas.render(buffer.area, &mut buffer);
        buffer
    }

    #[test]
    fn a_library_gives_its_names_figures_miniatures_and_fronts() {
        let _turn = TURN.lock().unwrap();
        let (ui, notes) = ui("harbour", "harbour.rs", full::exports());
        assert_eq!(
            notes,
            [
                "1 of the 2 figures in STREET are not rows of # and . of one width, within 4 × 8 dots and 2 × 4; they are left out"
            ]
        );
        assert_eq!(ui.name, "harbour");
        assert_eq!(ui.kinds, ["Hall", "Tower", "Cottage"]);
        assert_eq!(ui.parts[3], "Lamp");
        assert_eq!(ui.street.len(), 1);
        assert_eq!(ui.street[0].0, ["#..#", "####"]);
        assert_eq!(ui.street[0].1, ["##"]);

        // A miniature it cannot give is the European's, and told once.
        assert_eq!(ui.miniature(Some(Kind::Hub), 3, 1), ["##", "##"]);
        let european = UiId::European.ui();
        for notes in [30, 31] {
            assert_eq!(
                ui.miniature(Some(Kind::Chain), notes, 3),
                european.miniature(Some(Kind::Chain), notes, 3)
            );
        }
        assert_eq!(
            trouble().unwrap(),
            "ui/harbour.rs: miniature(Some(Chain), 30, 3) is not rows of # and . of one width, within 26 × 16 dots; it is drawn European"
        );
        assert!(trouble().is_none());

        // The front's dots and shade are laid over what notrium drew
        // first, in the colours the library gave.
        let ground = Color::Rgb(1, 2, 3);
        let mut canvas = Braille::new(4, 2);
        canvas.dot(0, 3, ground);
        canvas.dot(3, 0, ground);
        let ink = Ink {
            frame: Color::Rgb(10, 20, 30),
            faint: Color::Rgb(4, 4, 4),
        };
        let piece = Piece {
            part: Part::Main,
            color: Color::Rgb(200, 200, 200),
            depth: Color::Rgb(7, 8, 9),
        };
        let pieces = [((0, 0), Some(piece)), ((1, 0), None), ((1, 1), None)];
        let front = Front::Building {
            kind: Kind::Chain,
            heights: &[1, 2],
            ink,
            pieces: &pieces,
        };
        ui.draw((&mut canvas, (4, 2)), (2, 7), front);
        assert_eq!(
            *ASKED.lock().unwrap(),
            Some((4, 2, 2, 7, Kind::Chain as u32, 2, 3, 0))
        );
        let buffer = rendered(&canvas, (4, 2));
        assert_eq!(buffer[(0, 0)].symbol(), "⡃");
        assert_eq!(buffer[(0, 0)].fg, ink.frame);
        assert_eq!(buffer[(1, 0)].symbol(), "⠈");
        assert_eq!(buffer[(1, 0)].fg, ground);
        assert_eq!(buffer[(1, 0)].bg, piece.depth);
        assert_eq!(buffer[(2, 0)].symbol(), " ");
    }

    #[test]
    fn a_ui_that_panics_stops_and_the_town_is_drawn_european() {
        let _turn = TURN.lock().unwrap();
        let (ui, notes) = ui("tide", "tide.rs", broken::exports());
        assert_eq!(ui.kinds, UiId::European.ui().kinds);
        assert_eq!(ui.parts, UiId::European.ui().parts);
        assert_eq!(notes.len(), 3, "{notes:?}");

        let colors = [(0, 11, Color::Rgb(9, 9, 9)), (1, 12, Color::Rgb(8, 8, 8))];
        let front = Front::Alone(&colors);
        let mut drawn = Braille::new(12, 6);
        ui.draw((&mut drawn, (12, 6)), (4, 19), front);
        let mut european = Braille::new(12, 6);
        UiId::European
            .ui()
            .draw((&mut european, (12, 6)), (4, 19), front);
        assert_eq!(drawn, european);
        assert_eq!(
            trouble().unwrap(),
            "ui/tide.rs stopped drawing: panicked at tide.rs:3:9: index out of bounds; the town is drawn European"
        );
        // It is not asked again, so it is told once, and its miniatures are
        // the European's.
        ui.draw((&mut drawn, (12, 6)), (4, 19), front);
        assert_eq!(
            ui.miniature(Some(Kind::Hub), 3, 1),
            UiId::European.ui().miniature(Some(Kind::Hub), 3, 1)
        );
        assert!(trouble().is_none());
    }

    /// Builds the gallery's European ui with Cargo as a writer's own, and
    /// checks that it draws the town as the one built in does, dot for dot.
    /// It needs Cargo and the network the first time, so it runs only when
    /// asked: `cargo test --release builds_a_ui_of_ones_own -- --ignored`.
    #[test]
    #[ignore]
    fn builds_a_ui_of_ones_own() {
        let _turn = TURN.lock().unwrap();
        let root = env::temp_dir().join(format!("notrium-own-ui-{}", std::process::id()));
        let folder = root.join("ui");
        fs::create_dir_all(&folder).unwrap();
        let (_, file) = super::super::files::PATHS
            .into_iter()
            .find(|&(name, _)| name == "european")
            .unwrap();
        fs::copy(file, folder.join("harbour.rs")).unwrap();
        let cache = env::var_os("NOTRIUM_UI_CACHE")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("cache"));
        let (uis, warnings) = load_from(&folder, &cache);
        assert!(warnings.is_empty(), "{warnings:?}");
        let (own, european) = (&uis[0], UiId::European.ui());
        assert_eq!(own.name, "harbour");
        assert_eq!(own.kinds, european.kinds);
        assert_eq!(own.parts, european.parts);
        assert_eq!(own.street, european.street);
        let kinds = [None, Some(Kind::Hub), Some(Kind::Chain), Some(Kind::Other)];
        for kind in kinds {
            for notes in 1..40 {
                for tier in 0..4 {
                    assert_eq!(
                        own.miniature(kind, notes, tier),
                        european.miniature(kind, notes, tier)
                    );
                }
            }
        }

        // Fronts of every kind, of many shapes, with every part and empty
        // bays, at the edges of the canvas and beyond them.
        let shapes: [&[usize]; 5] = [
            &[1],
            &[2, 3, 1],
            &[4, 4, 4, 4],
            &[1, 2, 3, 4, 5, 6],
            &[3; 9],
        ];
        let (mut fronts, mut seen) = (0, 0);
        for size in [(40, 14), (120, 40)] {
            let ground = 4 * (i32::from(size.1) - 2) - 1;
            for x in [-30, 0, 9, 60] {
                for kind in Kind::ALL {
                    for (n, heights) in shapes.iter().enumerate() {
                        let pieces: Vec<((usize, usize), Option<Piece>)> = heights
                            .iter()
                            .enumerate()
                            .flat_map(|(bay, &height)| (0..height).map(move |storey| (bay, storey)))
                            .enumerate()
                            .map(|(i, at)| {
                                let part = Part::ALL.get((i + n) % 7).copied();
                                let shade = (i * 37 % 256) as u8;
                                let piece = part.map(|part| Piece {
                                    part,
                                    color: Color::Rgb(shade, 200, 100),
                                    depth: Color::Rgb(10, shade, 20),
                                });
                                (at, piece)
                            })
                            .collect();
                        let ink = Ink {
                            frame: Color::Rgb(150, 120, 90),
                            faint: Color::Rgb(60, 55, 50),
                        };
                        let front = Front::Building {
                            kind,
                            heights,
                            ink,
                            pieces: &pieces,
                        };
                        seen += usize::from(assert_same(own, european, size, (x, ground), front));
                        fronts += 1;
                    }
                }
                let notes: Vec<(usize, usize, Color)> = (0..9)
                    .map(|i| (i, i * 7919 + 3, Color::Rgb(100 + i as u8, 90, 80)))
                    .collect();
                let front = Front::Alone(&notes);
                seen += usize::from(assert_same(own, european, size, (x, ground), front));
                fronts += 1;
            }
        }
        assert_eq!(fronts, 2 * 4 * (3 * 5 + 1));
        // Some stand wholly beyond the canvas, but most are seen.
        assert!(seen > fronts * 3 / 4, "{seen} of {fronts}");
        assert!(trouble().is_none());
        fs::remove_dir_all(root).unwrap();
    }

    /// Checks that `own` and `built` draw `front` the same, over a ground
    /// line notrium drew first, and gives whether they drew anything.
    fn assert_same(
        own: &Ui,
        built: &Ui,
        size: (u16, u16),
        origin: (i32, i32),
        front: Front,
    ) -> bool {
        let canvas = || {
            let mut canvas = Braille::new(size.0, size.1);
            let row = origin.1 + 1;
            canvas.line(
                (0, row),
                (2 * i32::from(size.0) - 1, row),
                Color::Rgb(5, 5, 5),
            );
            canvas
        };
        let (mut a, mut b) = (canvas(), canvas());
        own.draw((&mut a, size), origin, front);
        built.draw((&mut b, size), origin, front);
        assert!(a == b, "{size:?} {origin:?} {front:?}");
        a != canvas()
    }
}
