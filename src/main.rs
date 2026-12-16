mod app_input;
mod app_runtime;
mod app_storage;
mod backup;
mod calendar;
mod clipboard;
mod editor;
mod fx;
mod graph;
mod migration;
mod settings;
mod theme;
mod ui;
mod vault;

use std::{
    cell::RefCell,
    collections::HashMap,
    env, io,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

use editor::{Editor, Mode};
use settings::Settings;
use theme::ThemeId;
use time::Date;
use vault::Vault;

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
    DeleteConfirm,
    Help,
}

/// When things changed, so the renderer can animate from the old state to the new.
pub(crate) struct Anim {
    /// Seconds of ambient motion. It only advances while ambient motion runs,
    /// so a paused scene resumes where it stopped instead of jumping.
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

#[derive(Default)]
struct GraphCache {
    initialized: bool,
    revision: u64,
    links: Rc<Vec<(usize, usize)>>,
    lookup: Rc<graph::LinkIndex>,
    towns: HashMap<usize, Rc<graph::Town>>,
}

struct PreviewCache {
    writing: usize,
    revision: u64,
    width: u16,
    copy: Option<usize>,
    page: Rc<ui::markdown::Page>,
}

struct NoteBodyCache {
    index: usize,
    modified: Option<std::time::SystemTime>,
    path: PathBuf,
    body: Rc<String>,
}

pub(crate) struct App {
    pub vault: Vault,
    pub editor: Editor,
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
    pub calendar_cache: calendar::Cache,
    pub settings: Settings,
    pub backup: backup::GitBackup,
    pub screen: Screen,
    pub overlay: Option<Overlay>,
    pub preview: bool,
    pub theme: ThemeId,
    pub motion: bool,
    pub anim: Anim,
    pub status: String,
    pub status_until: Option<Instant>,
    pub should_quit: bool,
    pub last_edit: Option<Instant>,
    /// Text rows of the editor pane at the last draw, for scrolling.
    pub view_rows: usize,
    /// How many storeys the Graph screen's buildings could rise to at the
    /// last draw, so its keys move through the town that was drawn.
    pub graph_storeys: usize,
    /// Whether the Graph screen shows the chosen note's building close up,
    /// rather than the plan of the whole town.
    pub in_building: bool,
    graph_cache: RefCell<GraphCache>,
    preview_cache: RefCell<Option<PreviewCache>>,
    note_body_cache: RefCell<Option<NoteBodyCache>>,
    source_cache: RefCell<ui::write::SourceCache>,
    word_count_cache: RefCell<Option<(usize, u64, usize)>>,
}

impl App {
    fn new(vault: Vault, motion: bool) -> Self {
        let theme = ThemeId::load(&vault.root);
        let settings = Settings::load(&vault.root);
        let backup = backup::GitBackup::load(&vault.root);
        let editor = vault
            .notes
            .first()
            .map(|_| Editor::new(&vault.read_body(0).unwrap_or_default()))
            .unwrap_or_else(|| Editor::new(""));
        let status = if let Err(error) = &settings {
            format!("Settings could not be read: {error}")
        } else if let Err(error) = &backup {
            format!("Git backup queue could not be read: {error}")
        } else {
            format!("{} Markdown notes  ·  local vault", vault.notes.len())
        };
        Self {
            vault,
            editor,
            selected: 0,
            writing: 0,
            home_selected: 0,
            home_folder: 0,
            home_on_folders: false,
            calendar_date: calendar::today(),
            calendar_cache: calendar::Cache::default(),
            settings: settings.unwrap_or_default(),
            backup: backup.unwrap_or_default(),
            screen: Screen::Vestibule,
            overlay: None,
            preview: false,
            theme,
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
            graph_storeys: 3,
            in_building: false,
            graph_cache: RefCell::new(GraphCache::default()),
            preview_cache: RefCell::new(None),
            note_body_cache: RefCell::new(None),
            source_cache: RefCell::new(ui::write::SourceCache::default()),
            word_count_cache: RefCell::new(None),
        }
    }

    fn graph_links(&self) -> Rc<Vec<(usize, usize)>> {
        let mut cache = self.graph_cache.borrow_mut();
        if !cache.initialized || cache.revision != self.vault.link_revision {
            cache.lookup = Rc::new(graph::LinkIndex::new(&self.vault));
            cache.links = Rc::clone(&cache.lookup.links);
            cache.towns.clear();
            cache.revision = self.vault.link_revision;
            cache.initialized = true;
        }
        Rc::clone(&cache.links)
    }

    fn graph_lookup(&self) -> Rc<graph::LinkIndex> {
        self.graph_links();
        Rc::clone(&self.graph_cache.borrow().lookup)
    }

    fn town_for(&self, storeys: usize) -> Rc<graph::Town> {
        let links = self.graph_links();
        let mut cache = self.graph_cache.borrow_mut();
        Rc::clone(
            cache
                .towns
                .entry(storeys)
                .or_insert_with(|| Rc::new(graph::Town::raise(&self.vault, &links, storeys))),
        )
    }

    fn preview_page(&self, width: u16, copy: Option<usize>) -> Rc<ui::markdown::Page> {
        let cache = self.preview_cache.borrow();
        if let Some(previous) = cache.as_ref()
            && previous.writing == self.writing
            && previous.width == width
            && previous.copy == copy
            && (previous.revision == self.editor.revision
                || self
                    .last_edit
                    .is_some_and(|at| at.elapsed() < Duration::from_millis(180)))
        {
            return Rc::clone(&previous.page);
        }
        drop(cache);
        let page = Rc::new(ui::markdown::typeset(&self.editor.lines, width, copy));
        *self.preview_cache.borrow_mut() = Some(PreviewCache {
            writing: self.writing,
            revision: self.editor.revision,
            width,
            copy,
            page: Rc::clone(&page),
        });
        page
    }

    fn note_body(&self, index: usize) -> io::Result<Rc<String>> {
        let note = self.vault.notes.get(index).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "note index is out of range")
        })?;
        let cached = self.note_body_cache.borrow();
        if let Some(cached) = cached.as_ref()
            && cached.index == index
            && cached.modified == note.modified
            && cached.path == note.path
        {
            return Ok(Rc::clone(&cached.body));
        }
        drop(cached);
        let body = Rc::new(self.vault.read_body(index)?);
        *self.note_body_cache.borrow_mut() = Some(NoteBodyCache {
            index,
            modified: note.modified,
            path: note.path.clone(),
            body: Rc::clone(&body),
        });
        Ok(body)
    }

    fn editor_words(&self) -> usize {
        if let Some((writing, revision, words)) = *self.word_count_cache.borrow()
            && writing == self.writing
            && revision == self.editor.revision
        {
            return words;
        }
        let words = self
            .editor
            .lines
            .iter()
            .map(|line| vault::word_count(line))
            .sum();
        *self.word_count_cache.borrow_mut() = Some((self.writing, self.editor.revision, words));
        words
    }

    fn source_visible_line(
        &self,
        row: usize,
        horizontal: usize,
        width: usize,
    ) -> Rc<ratatui::text::Line<'static>> {
        self.source_cache.borrow_mut().get(
            &self.editor,
            self.writing,
            self.theme,
            row,
            horizontal,
            width,
        )
    }

    fn set_status(&mut self, status: String) {
        self.status = status;
        self.status_until = Some(Instant::now() + Duration::from_secs(2));
    }

    fn calendar_for(&self, folder: &vault::Folder) -> bool {
        matches!(folder, vault::Folder::Named(name) if self.settings.calendar_folders.contains(name))
    }
}

fn main() -> io::Result<()> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    if arguments.first().is_some_and(|arg| arg == "--import") {
        if arguments.len() != 3 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Usage: notrium --import SOURCE_VAULT NEW_DESTINATION",
            ));
        }
        let report = migration::import_vault(
            std::path::Path::new(&arguments[1]),
            std::path::Path::new(&arguments[2]),
        )?;
        println!(
            "Imported {} notes and {} files into {}",
            report.notes,
            report.files,
            report.destination.display()
        );
        return Ok(());
    }
    let mut motion = true;
    let mut vault_path = None;
    let mut theme_override = None;
    let mut args = arguments.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            println!(
                "notrium 0.1.0\n\nUsage: notrium [VAULT_DIR] [--no-motion] [--theme stone|edinburgh|venice]\n       notrium --import SOURCE_VAULT NEW_DESTINATION\n\nOpen a local folder of Markdown notes. Import copies an Obsidian vault into a new directory while preserving its files. Ctrl+T switches themes."
            );
            return Ok(());
        } else if arg == "--no-motion" {
            motion = false;
        } else if arg == "--theme" {
            let value = args.next().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "--theme needs stone, edinburgh or venice",
                )
            })?;
            theme_override = ThemeId::parse(&value.to_string_lossy());
            if theme_override.is_none() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Unknown theme; use stone, edinburgh or venice",
                ));
            }
        } else if arg.to_string_lossy().starts_with('-') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Unknown option: {}", arg.to_string_lossy()),
            ));
        } else if vault_path.replace(PathBuf::from(arg)).is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Pass one vault directory",
            ));
        }
    }
    let vault_path =
        vault_path.unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault"));
    let vault = Vault::open(vault_path)?;
    let mut app = App::new(vault, motion);
    if let Some(theme) = theme_override {
        app.theme = theme;
    }
    ratatui::run(|terminal| app.run(terminal))
}

#[cfg(test)]
mod tests;
