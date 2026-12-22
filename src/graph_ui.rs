//! The Graph's uis: how the town the Graph screen raises from the notes is
//! drawn, and what its buildings and their parts are called. A ui is one
//! Rust file, as a theme is: those notrium comes with are files from
//! yozakura-gallery's `ui/`, built in by `build.rs`. The town is drawn in
//! the ui the vault chose, kept in its `.notrium/ui`, or else in the one
//! its theme names.

use std::{fs, io, path::Path};

use ratatui::style::Color;
use yozakura_gallery::town::{Ink, Kind, Part, Pen, Piece};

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

/// Everything a ui brings, taken from its file.
pub struct Ui {
    /// What `--ui` and the vault's `.notrium/ui` call it.
    pub name: &'static str,
    /// What each kind of building is called, in the order of [`Kind`].
    pub kinds: [&'static str; 3],
    /// What each part is called, in the order of [`Part`].
    pub parts: [&'static str; 5],
    /// A building's walls, storeys and crown, its bays so many storeys high.
    pub frame: fn(&mut Pen, Kind, &[usize], &Ink),
    /// What stands in one bay of one storey, `None` where no note stands.
    pub piece: fn(&mut Pen, Kind, (usize, usize), Option<&Piece>, &Ink),
    /// A note alone at its place along the row, by a number the same for the
    /// same note each time.
    pub alone: fn(&mut Pen, usize, usize, Color),
    /// A building of so many notes on the town plan at a size from 0 to 3,
    /// in Braille dots; with no kind, a note alone.
    pub miniature: fn(Option<Kind>, usize, usize) -> &'static [&'static str],
    /// The figures in the streets, each at full size and in one cell.
    pub street: &'static [(&'static [&'static str], &'static [&'static str])],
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
}

/// A ui from its file: the name, then the module `build.rs` gave it.
macro_rules! built_in {
    ($name:literal, $file:ident) => {
        Ui {
            name: $name,
            kinds: files::$file::KINDS,
            parts: files::$file::PARTS,
            frame: files::$file::frame,
            piece: files::$file::piece,
            alone: files::$file::alone,
            miniature: files::$file::miniature,
            street: files::$file::STREET,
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
}

impl UiId {
    /// Every ui notrium comes with, in the order switching goes through
    /// them.
    pub const ALL: [Self; 2] = [Self::European, Self::Japanese];

    /// What the ui brings, from its file.
    pub fn ui(self) -> &'static Ui {
        match self {
            Self::European => &EUROPEAN,
            Self::Japanese => &JAPANESE,
        }
    }

    pub fn name(self) -> &'static str {
        self.ui().name
    }

    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|ui| ui.name() == value)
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
        match self {
            Self::Theme => Self::Chosen(UiId::ALL[0]),
            Self::Chosen(ui) => UiId::ALL
                .iter()
                .position(|&each| each == ui)
                .and_then(|at| UiId::ALL.get(at + 1))
                .map_or(Self::Theme, |&next| Self::Chosen(next)),
        }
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
