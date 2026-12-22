//! The Graph's uis: how the town the Graph screen raises from the notes is
//! drawn, and what its buildings and their parts are called. A ui is one
//! Rust file, as a theme is: those notrium comes with are files from
//! yozakura-gallery's `ui/`, built in by `build.rs`, and the writer's own
//! are files in the `ui` folder beside `config.toml`, built and loaded by
//! `plugin`. The town is drawn in the ui the vault chose, kept in its
//! `.notrium/ui`, or else in the one its theme names.

pub mod plugin;

use std::{fs, io, path::Path};

use ratatui::style::Color;
use yozakura_gallery::{
    Braille,
    town::{Ink, Kind, Part, Pen, Piece},
};

use crate::{
    graph::{Ornament, Style},
    theme::ThemeId,
};

/// The ui files, as `build.rs` declares them. What only the gallery reads,
/// such as their tags, goes unused here.
#[allow(dead_code)]
mod files {
    include!(concat!(env!("OUT_DIR"), "/uis.rs"));
}

/// A figure in the streets of the town plan: at full size, and in one
/// cell.
pub type Figure = (&'static [&'static str], &'static [&'static str]);

/// Everything a ui brings, taken from its file.
pub struct Ui {
    /// What `--ui` and the vault's `.notrium/ui` call it.
    pub name: &'static str,
    /// What each kind of building is called, in the order of [`Kind`].
    pub kinds: [&'static str; 3],
    /// What each part is called, in the order of [`Part`].
    pub parts: [&'static str; 5],
    /// The figures in the streets.
    pub street: &'static [Figure],
    look: Look,
}

/// How a ui draws.
enum Look {
    /// With its file's functions, built into notrium.
    Built(Drawing),
    /// Through the library built from the writer's own file.
    Own(&'static plugin::Library),
}

/// A ui file's drawing functions.
struct Drawing {
    /// A building's walls, storeys and crown, its bays so many storeys
    /// high.
    frame: fn(&mut Pen, Kind, &[usize], &Ink),
    /// What stands in one bay of one storey, `None` where no note stands.
    piece: fn(&mut Pen, Kind, (usize, usize), Option<&Piece>, &Ink),
    /// A note alone at its place along the row, by a number the same for
    /// the same note each time.
    alone: fn(&mut Pen, usize, usize, Color),
    /// A building of so many notes on the town plan at a size from 0 to 3,
    /// in Braille dots; with no kind, a note alone.
    miniature: fn(Option<Kind>, usize, usize) -> &'static [&'static str],
}

/// What a ui draws of one building close up, in the order it is drawn.
#[derive(Clone, Copy, Debug)]
pub enum Front<'a> {
    /// Notes alone, in a row: each its place along the row, a number the
    /// same for the same note each time, and its colour.
    Alone(&'a [(usize, usize, Color)]),
    /// A building of `kind`, its bays so many storeys high, in `ink`, and
    /// what stands in each bay of each storey, bay by bay from the left and
    /// storey by storey up, `None` where no note stands.
    Building {
        kind: Kind,
        heights: &'a [usize],
        ink: Ink,
        pieces: &'a [((usize, usize), Option<Piece>)],
    },
}

impl Drawing {
    fn draw(&self, canvas: &mut Braille, (x, ground): (i32, i32), front: Front) {
        let mut pen = Pen::new(canvas, x, ground);
        match front {
            Front::Alone(notes) => {
                for &(index, seed, color) in notes {
                    (self.alone)(&mut pen, index, seed, color);
                }
            }
            Front::Building {
                kind,
                heights,
                ink,
                pieces,
            } => {
                (self.frame)(&mut pen, kind, heights, &ink);
                for (at, piece) in pieces {
                    (self.piece)(&mut pen, kind, *at, piece.as_ref(), &ink);
                }
            }
        }
    }
}

impl Ui {
    /// What a building of `style` is called.
    pub fn kind_name(&self, style: Style) -> &'static str {
        self.kinds[kind(style) as usize]
    }

    /// What a note standing as `ornament` is called.
    pub fn part_name(&self, ornament: Ornament) -> &'static str {
        self.parts[part(ornament) as usize]
    }

    /// Draws `front` on `canvas`, `size` cells across and down, with a pen
    /// whose building's left edge is the dot `x` across it, standing on the
    /// row of dots `ground` down it. A ui of the writer's own that has
    /// stopped draws as the European.
    pub fn draw(
        &self,
        (canvas, size): (&mut Braille, (u16, u16)),
        origin: (i32, i32),
        front: Front,
    ) {
        match &self.look {
            Look::Built(drawing) => drawing.draw(canvas, origin, front),
            Look::Own(library) => {
                if !library.draw((&mut *canvas, size), origin, front) {
                    EUROPEAN.draw((canvas, size), origin, front);
                }
            }
        }
    }

    /// A building of `notes` notes of `kind` on the town plan at the size
    /// `tier`, from 0 to 3, in rows of Braille dots, `#` for a dot; with no
    /// kind, a note alone. What a ui of the writer's own cannot give is the
    /// European's.
    pub fn miniature(
        &self,
        kind: Option<Kind>,
        notes: usize,
        tier: usize,
    ) -> &'static [&'static str] {
        match &self.look {
            Look::Built(drawing) => (drawing.miniature)(kind, notes, tier),
            Look::Own(library) => library
                .miniature(kind, notes, tier)
                .unwrap_or_else(|| EUROPEAN.miniature(kind, notes, tier)),
        }
    }
}

/// A ui from its file: the name, then the module `build.rs` gave it.
macro_rules! built_in {
    ($name:literal, $file:ident) => {
        Ui {
            name: $name,
            kinds: files::$file::KINDS,
            parts: files::$file::PARTS,
            street: files::$file::STREET,
            look: Look::Built(Drawing {
                frame: files::$file::frame,
                piece: files::$file::piece,
                alone: files::$file::alone,
                miniature: files::$file::miniature,
            }),
        }
    };
}

static EUROPEAN: Ui = built_in!("european", european);
static JAPANESE: Ui = built_in!("japanese", japanese);

/// The kind of building a style raises, as a ui knows it.
pub fn kind(style: Style) -> Kind {
    match style {
        Style::Baroque => Kind::Hub,
        Style::Gothic => Kind::Chain,
        Style::Romanesque => Kind::Other,
    }
}

/// The part a note standing as `ornament` is, as a ui knows it.
pub fn part(ornament: Ornament) -> Part {
    match ornament {
        Ornament::Portal => Part::Main,
        Ornament::GreatWindow => Part::Many,
        Ornament::Window => Part::Two,
        Ornament::Statue => Part::One,
        Ornament::Column => Part::Alone,
    }
}

/// One of the uis notrium has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiId {
    /// Gothic, Baroque and Romanesque buildings of stone.
    #[default]
    European,
    /// Castles, halls and houses in Japanese style architecture.
    Japanese,
    /// A ui of the writer's own, built from a file in the `ui` folder
    /// beside the config: the one at this place among them.
    Plugin(u16),
}

impl UiId {
    /// Every ui notrium comes with, in the order switching goes through
    /// them; the writer's own come after them, by their names.
    pub const ALL: [Self; 2] = [Self::European, Self::Japanese];

    /// What the ui brings, from its file.
    pub fn ui(self) -> &'static Ui {
        match self {
            Self::European => &EUROPEAN,
            Self::Japanese => &JAPANESE,
            Self::Plugin(at) => plugin::installed()
                .get(usize::from(at))
                .unwrap_or(&EUROPEAN),
        }
    }

    /// Every ui there is: those notrium comes with, then the writer's own.
    pub fn every() -> impl Iterator<Item = Self> {
        let own = plugin::installed().len().min(usize::from(u16::MAX));
        Self::ALL
            .into_iter()
            .chain((0..own as u16).map(Self::Plugin))
    }

    pub fn name(self) -> &'static str {
        self.ui().name
    }

    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim().to_ascii_lowercase();
        Self::every().find(|ui| ui.name() == value)
    }
}

/// Which ui draws a vault's town: the one its theme names, or one chosen
/// for the vault.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiChoice {
    #[default]
    Theme,
    Chosen(UiId),
}

impl UiChoice {
    /// What `--ui` and `.notrium/ui` say: a ui's name, or `theme` for the
    /// theme's.
    pub fn parse(value: &str) -> Option<Self> {
        if value.trim().eq_ignore_ascii_case("theme") {
            return Some(Self::Theme);
        }
        UiId::parse(value).map(Self::Chosen)
    }

    /// The ui the town is drawn in under `theme`: a theme that names no ui
    /// notrium has is drawn European.
    pub fn ui(self, theme: ThemeId) -> UiId {
        match self {
            Self::Chosen(ui) => ui,
            Self::Theme => UiId::parse(theme.theme().ui).unwrap_or_default(),
        }
    }

    /// The choice after this one: the theme's, then each ui in turn.
    pub fn next(self) -> Self {
        let mut every = UiId::every();
        if let Self::Chosen(ui) = self {
            every.find(|&each| each == ui);
        }
        every.next().map_or(Self::Theme, Self::Chosen)
    }

    /// The vault's choice; the theme's when it has made none.
    pub fn load(root: &Path) -> Self {
        fs::read_to_string(root.join(".notrium/ui"))
            .ok()
            .and_then(|value| Self::parse(&value))
            .unwrap_or_default()
    }

    /// Keeps the choice in the vault: no file at all for the theme's.
    pub fn save(self, root: &Path) -> io::Result<()> {
        let file = root.join(".notrium/ui");
        match self {
            Self::Theme => match fs::remove_file(file) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            },
            Self::Chosen(ui) => {
                fs::create_dir_all(root.join(".notrium"))?;
                fs::write(file, ui.name())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_ui_is_found_by_its_name() {
        for ui in UiId::ALL {
            assert_eq!(UiId::parse(ui.name()), Some(ui));
            assert_eq!(UiChoice::parse(ui.name()), Some(UiChoice::Chosen(ui)));
        }
        assert_eq!(UiId::parse(" Japanese\n"), Some(UiId::Japanese));
        assert_eq!(UiChoice::parse("Theme"), Some(UiChoice::Theme));
        assert_eq!(UiChoice::parse("gothic"), None);
    }

    #[test]
    fn the_town_follows_the_theme_until_a_ui_is_chosen() {
        let theme = UiChoice::Theme;
        assert_eq!(theme.ui(ThemeId::MontSaintMichel), UiId::European);
        assert_eq!(theme.ui(ThemeId::MountFuji), UiId::Japanese);
        let chosen = UiChoice::Chosen(UiId::Japanese);
        assert_eq!(chosen.ui(ThemeId::Venice), UiId::Japanese);
        // Switching goes through every ui and comes back to the theme's.
        let mut choice = UiChoice::Theme;
        let mut seen = Vec::new();
        for _ in 0..=UiId::ALL.len() {
            seen.push(choice);
            choice = choice.next();
        }
        assert_eq!(choice, UiChoice::Theme);
        assert_eq!(
            seen,
            [
                UiChoice::Theme,
                UiChoice::Chosen(UiId::European),
                UiChoice::Chosen(UiId::Japanese)
            ]
        );
    }

    #[test]
    fn the_choice_is_kept_in_the_vault() {
        let root = std::env::temp_dir().join(format!("notrium-ui-test-{}", std::process::id()));
        assert_eq!(UiChoice::load(&root), UiChoice::Theme);
        UiChoice::Chosen(UiId::Japanese).save(&root).unwrap();
        assert_eq!(
            fs::read_to_string(root.join(".notrium/ui")).unwrap(),
            "japanese"
        );
        assert_eq!(UiChoice::load(&root), UiChoice::Chosen(UiId::Japanese));
        UiChoice::Theme.save(&root).unwrap();
        assert!(!root.join(".notrium/ui").exists());
        assert_eq!(UiChoice::load(&root), UiChoice::Theme);
        UiChoice::Theme.save(&root).unwrap();
        // A ui notrium does not have falls back to the theme's.
        fs::write(root.join(".notrium/ui"), "gothic").unwrap();
        assert_eq!(UiChoice::load(&root), UiChoice::Theme);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn each_ui_names_every_kind_and_part() {
        for id in UiId::ALL {
            let ui = id.ui();
            for style in [Style::Baroque, Style::Gothic, Style::Romanesque] {
                assert!(!ui.kind_name(style).is_empty(), "{id:?} {style:?}");
            }
            assert_eq!(ui.part_name(Ornament::Portal), ui.parts[0], "{id:?}");
            assert_eq!(ui.part_name(Ornament::Column), ui.parts[4], "{id:?}");
        }
        assert_eq!(UiId::European.ui().kind_name(Style::Gothic), "Gothic");
        assert_eq!(UiId::Japanese.ui().kind_name(Style::Gothic), "Castle");
        assert_eq!(UiId::Japanese.ui().part_name(Ornament::Statue), "Lantern");
    }
}
