//! Screen selection, navigation and animation state.

use crate::{calendar, editor::Mode, graph_ui::UiChoice, theme::ThemeId};
use std::time::Instant;
use time::Date;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Screen {
    Vestibule,
    Scriptorium,
    Cloister,
}

pub(crate) enum Overlay {
    Search {
        query: String,
        results: Vec<usize>,
        selected: usize,
    },
    NewNote {
        title: String,
    },
    /// Asks before note `index` is removed.
    DeleteConfirm {
        index: usize,
    },
    Help,
}

/// When things changed, so the renderer can animate from the old state to the new.
pub(crate) struct Anim {
    /// Seconds of ambient motion, from the time of day notrium started at
    /// (see `seconds_since_midnight` in `main.rs`). It only advances while
    /// ambient motion runs, so a paused scene resumes where it stopped
    /// instead of jumping.
    pub clock: f64,
    pub screen_at: Option<Instant>,
    pub prev_screen: Screen,
    pub overlay_at: Option<Instant>,
    pub mode_at: Option<Instant>,
    pub prev_mode: Mode,
    pub select_at: Option<Instant>,
    pub prev_selected: usize,
    pub saved_at: Option<Instant>,
    /// When the Graph screen last went into a building from the town plan,
    /// and last came out of one onto it.
    pub enter_at: Option<Instant>,
    pub leave_at: Option<Instant>,
    /// When the page being written last went back into its building.
    pub back_at: Option<Instant>,
    /// Recently typed characters `(row, col, when)`; they glow while the ink dries.
    pub ink: Vec<(usize, usize, Instant)>,
}

pub(crate) const SCREEN_MS: u64 = 420;
pub(crate) const OVERLAY_MS: u64 = 220;
pub(crate) const MODE_MS: u64 = 260;
pub(crate) const SELECT_MS: u64 = 520;
pub(crate) const SAVE_MS: u64 = 900;
pub(crate) const ENTER_MS: u64 = 640;
pub(crate) const BACK_MS: u64 = 560;
pub(crate) const INK_MS: u64 = 700;
pub(crate) const AUTOSAVE_MS: u64 = 650;

pub(crate) struct ViewState {
    /// The note shown or chosen on the current screen.
    pub selected: usize,
    /// The note whose text the editor holds. The Cloister can browse other
    /// notes without disturbing it, and `2` returns to it.
    pub writing: usize,
    /// The note chosen in the home screen's list, counted within the
    /// chosen folder.
    pub home_selected: usize,
    /// The folder chosen on the home screen, as an index into `Vault::folders`.
    pub home_folder: usize,
    /// Whether the home screen's keys move through the folders rather than
    /// the notes.
    pub home_on_folders: bool,
    pub calendar_date: Date,
    pub screen: Screen,
    /// Show the Home panorama across the entire terminal without its panes.
    pub scenery: bool,
    pub overlay: Option<Overlay>,
    pub preview: bool,
    pub theme: ThemeId,
    /// The ui the Graph's town is drawn in: the theme's, or the vault's own.
    pub ui: UiChoice,
    pub motion: bool,
    pub anim: Anim,
    pub status: String,
    pub status_until: Option<Instant>,
    pub should_quit: bool,
    pub last_edit: Option<Instant>,
    /// Text rows of the editor pane at the last draw, for scrolling.
    pub view_rows: usize,
    /// Cells across the editor's text at the last draw, where its lines wrap.
    pub view_width: usize,
    /// How many storeys the Graph screen's buildings could rise to at the
    /// last draw, so its keys move through the town that was drawn.
    pub graph_storeys: usize,
    /// Rows of the help scrolled past, and how many did not fit at the
    /// last draw, so it scrolls no further than its end.
    pub help_scroll: usize,
    pub help_hidden: usize,
    /// Whether the Graph screen shows the chosen note's building close up,
    /// rather than the plan of the whole town.
    pub in_building: bool,
    /// The tree of folders and notes beside the page.
    pub files: super::files::Files,
}

impl ViewState {
    pub fn new(status: String, theme: ThemeId, motion: bool) -> Self {
        Self {
            selected: 0,
            writing: 0,
            home_selected: 0,
            home_folder: 0,
            home_on_folders: false,
            calendar_date: calendar::today(),
            screen: Screen::Vestibule,
            scenery: false,
            overlay: None,
            preview: false,
            theme,
            ui: UiChoice::default(),
            motion,
            anim: Anim {
                clock: 0.0,
                screen_at: None,
                prev_screen: Screen::Vestibule,
                overlay_at: None,
                mode_at: None,
                prev_mode: Mode::Normal,
                select_at: None,
                prev_selected: 0,
                saved_at: None,
                enter_at: None,
                leave_at: None,
                back_at: None,
                ink: Vec::new(),
            },
            status,
            status_until: None,
            should_quit: false,
            last_edit: None,
            view_rows: 12,
            view_width: 80,
            graph_storeys: 3,
            help_scroll: 0,
            help_hidden: 0,
            in_building: false,
            files: Default::default(),
        }
    }
}
