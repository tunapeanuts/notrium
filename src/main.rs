mod clipboard;
mod editor;
mod fx;
mod graph;
mod theme;
mod ui;
mod vault;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    env, io,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use editor::{Editor, EditorAction, Mode};
use theme::ThemeId;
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
    /// Recently typed characters `(row, col, when)`; they glow while the ink dries.
    pub ink: Vec<(usize, usize, Instant)>,
}

pub(crate) const SCREEN_MS: u64 = 420;
pub(crate) const OVERLAY_MS: u64 = 220;
pub(crate) const MODE_MS: u64 = 260;
pub(crate) const SELECT_MS: u64 = 520;
pub(crate) const SAVE_MS: u64 = 900;
pub(crate) const INK_MS: u64 = 700;
pub(crate) const AUTOSAVE_MS: u64 = 650;

#[derive(Default)]
struct GraphCache {
    initialized: bool,
    revision: u64,
    links: Rc<Vec<(usize, usize)>>,
    towns: HashMap<usize, Rc<graph::Town>>,
}

struct PreviewCache {
    writing: usize,
    revision: u64,
    width: u16,
    copy: Option<usize>,
    page: Rc<ui::markdown::Page>,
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
    pub view_rows: Cell<usize>,
    /// How many storeys the Graph screen's buildings could rise to at the
    /// last draw, so its keys move through the town that was drawn.
    pub graph_storeys: Cell<usize>,
    graph_cache: RefCell<GraphCache>,
    preview_cache: RefCell<Option<PreviewCache>>,
}

impl App {
    /// Slow, continuous decoration: the light on the arcade, the walkers in the
    /// cloister, and the water behind the page. Paused under a pop-up.
    pub(crate) fn ambient_motion(&self) -> bool {
        self.motion
            && self.overlay.is_none()
            && (self.screen != Screen::Scriptorium || self.editor.mode != Mode::Insert)
    }

    /// 0..=1 progress of an animation that started at `at`; 1 when motion is off.
    pub(crate) fn progress(&self, at: Option<Instant>, duration_ms: u64) -> f32 {
        match at {
            Some(at) if self.motion => {
                (at.elapsed().as_secs_f32() * 1000.0 / duration_ms as f32).min(1.0)
            }
            _ => 1.0,
        }
    }

    fn transitioning(&self) -> bool {
        let anim = &self.anim;
        self.motion
            && (self.progress(anim.screen_at, SCREEN_MS) < 1.0
                || self.progress(anim.overlay_at, OVERLAY_MS) < 1.0
                || self.progress(anim.mode_at, MODE_MS) < 1.0
                || self.progress(anim.select_at, SELECT_MS) < 1.0
                || self.progress(anim.saved_at, SAVE_MS) < 1.0)
    }

    fn frame_interval(&self) -> Duration {
        let waiting = self.last_edit.is_some() && self.editor.modified
            || self
                .status_until
                .is_some_and(|until| until > Instant::now());
        Duration::from_millis(if self.transitioning() {
            16
        } else if self.ambient_motion() || (self.motion && waiting) {
            45
        } else {
            250
        })
    }

    fn new(vault: Vault, motion: bool) -> Self {
        let theme = ThemeId::load(&vault.root);
        let editor = vault
            .notes
            .first()
            .map(|note| Editor::new(&note.body))
            .unwrap_or_else(|| Editor::new(""));
        let status = format!("{} Markdown notes  ·  local vault", vault.notes.len());
        Self {
            vault,
            editor,
            selected: 0,
            writing: 0,
            home_selected: 0,
            home_folder: 0,
            home_on_folders: false,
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
                ink: Vec::new(),
            },
            status,
            status_until: None,
            should_quit: false,
            last_edit: None,
            view_rows: Cell::new(12),
            graph_storeys: Cell::new(3),
            graph_cache: RefCell::new(GraphCache::default()),
            preview_cache: RefCell::new(None),
        }
    }

    fn graph_links(&self) -> Rc<Vec<(usize, usize)>> {
        let mut cache = self.graph_cache.borrow_mut();
        if !cache.initialized || cache.revision != self.vault.link_revision {
            cache.links = Rc::new(graph::directed_links(&self.vault));
            cache.towns.clear();
            cache.revision = self.vault.link_revision;
            cache.initialized = true;
        }
        Rc::clone(&cache.links)
    }

    fn town_for(&self, storeys: usize) -> Rc<graph::Town> {
        let links = self.graph_links();
        let mut cache = self.graph_cache.borrow_mut();
        Rc::clone(cache.towns.entry(storeys).or_insert_with(|| {
            Rc::new(graph::Town::build(self.vault.notes.len(), &links, storeys))
        }))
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

    fn set_status(&mut self, status: String) {
        self.status = status;
        self.status_until = Some(Instant::now() + Duration::from_secs(2));
    }

    fn cycle_theme(&mut self) {
        self.theme = self.theme.next();
        match self.theme.save(&self.vault.root) {
            Ok(()) => self.set_status(format!("Theme: {}", self.theme.name())),
            Err(error) => self.set_status(format!(
                "Theme: {} (could not save: {error})",
                self.theme.name()
            )),
        }
    }

    fn run(&mut self, terminal: &mut ratatui::DefaultTerminal) -> io::Result<()> {
        let mut last_frame = Instant::now();
        let mut cursor_mode = None;
        let mut needs_draw = true;
        while !self.should_quit {
            let now = Instant::now();
            if self.ambient_motion() {
                self.anim.clock += (now - last_frame).as_secs_f64().min(0.1);
            }
            last_frame = now;
            let mode = (self.screen == Screen::Scriptorium && self.overlay.is_none())
                .then_some(self.editor.mode);
            if cursor_mode != Some(mode) {
                cursor_mode = Some(mode);
                set_cursor_shape(mode);
            }
            if needs_draw {
                terminal.draw(|frame| ui::draw(frame, self))?;
                needs_draw = false;
            }
            if event::poll(self.frame_interval())? {
                match event::read()? {
                    Event::Key(key)
                        if key.kind == KeyEventKind::Press || key.kind == KeyEventKind::Repeat =>
                    {
                        self.handle_key(key)?;
                        needs_draw = true;
                    }
                    Event::Resize(_, _) => needs_draw = true,
                    _ => {}
                }
            }
            if self.editor.modified
                && self
                    .last_edit
                    .is_some_and(|when| when.elapsed() >= Duration::from_millis(AUTOSAVE_MS))
            {
                self.save_current()?;
                needs_draw = true;
            }
            if self
                .status_until
                .is_some_and(|until| until <= Instant::now())
            {
                self.status_until = None;
                needs_draw = true;
            }
            needs_draw |= self.transitioning()
                || self.ambient_motion()
                || self.last_edit.is_some() && self.editor.modified
                || self
                    .status_until
                    .is_some_and(|until| until > Instant::now());
        }
        let _ = crossterm::execute!(
            io::stdout(),
            crossterm::cursor::SetCursorStyle::DefaultUserShape
        );
        self.save_current()
    }

    /// Handle one key, then note what changed so the next frames can animate it.
    fn handle_key(&mut self, key: KeyEvent) -> io::Result<()> {
        let screen = self.screen;
        let had_overlay = self.overlay.is_some();
        let mode = self.editor.mode;
        let selected = self.selected;
        let typing = screen == Screen::Scriptorium
            && !had_overlay
            && mode == Mode::Insert
            && matches!(key.code, KeyCode::Char(_))
            && !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        let result = self.dispatch_key(key);
        let now = Instant::now();
        if self.screen != screen {
            self.anim.prev_screen = screen;
            self.anim.screen_at = Some(now);
        }
        if self.overlay.is_some() && !had_overlay {
            self.anim.overlay_at = Some(now);
        }
        if self.editor.mode != mode {
            self.anim.prev_mode = mode;
            self.anim.mode_at = Some(now);
        }
        if self.selected != selected {
            self.anim.prev_selected = selected;
            self.anim.select_at = Some(now);
        }
        self.anim
            .ink
            .retain(|&(_, _, at)| at.elapsed() < Duration::from_millis(INK_MS));
        if typing && self.editor.mode == Mode::Insert && self.editor.col > 0 && self.motion {
            if self.anim.ink.len() >= 48 {
                self.anim.ink.remove(0);
            }
            self.anim
                .ink
                .push((self.editor.row, self.editor.col - 1, now));
        }
        result
    }

    fn dispatch_key(&mut self, key: KeyEvent) -> io::Result<()> {
        if let Some(overlay) = self.overlay.take() {
            return self.handle_overlay(overlay, key);
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.save_current()?;
            self.should_quit = true;
            return Ok(());
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('t') {
            self.cycle_theme();
            return Ok(());
        }
        match self.screen {
            Screen::Vestibule => self.handle_home(key),
            Screen::Scriptorium => self.handle_editor(key),
            Screen::Cloister => self.handle_cloister(key),
        }
    }

    fn handle_home(&mut self, key: KeyEvent) -> io::Result<()> {
        match key.code {
            KeyCode::Char('n') => {
                self.overlay = Some(Overlay::NewNote {
                    title: String::new(),
                })
            }
            KeyCode::Char('/') => self.start_search(),
            KeyCode::Char('j') | KeyCode::Down => self.home_step(1),
            KeyCode::Char('k') | KeyCode::Up => self.home_step(-1),
            KeyCode::Char('h') | KeyCode::Left => self.home_on_folders = true,
            KeyCode::Char('l') | KeyCode::Right => self.home_on_folders = false,
            KeyCode::Tab | KeyCode::BackTab => self.home_on_folders = !self.home_on_folders,
            KeyCode::Enter if self.home_on_folders => {
                self.home_on_folders = false;
                self.home_selected = 0;
            }
            KeyCode::Enter => {
                let notes = self.vault.notes_in(&self.home_folder().0);
                if let Some(&index) = notes.get(self.home_selected) {
                    self.open_note(index)?;
                } else {
                    self.set_status("No notes here yet. Press n to create one.".into());
                }
            }
            KeyCode::Char('r') => {
                let recent = self.vault.recent().first().copied().unwrap_or(0);
                self.open_note(recent)?;
            }
            KeyCode::Char('t') => self.cycle_theme(),
            KeyCode::Char('g') | KeyCode::Char('3') => self.screen = Screen::Cloister,
            KeyCode::Char('2') => self.return_to_note(),
            KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            _ => {}
        }
        Ok(())
    }

    fn handle_editor(&mut self, key: KeyEvent) -> io::Result<()> {
        let normal = self.editor.mode == Mode::Normal;
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('s') => return self.save_current(),
                KeyCode::Char('g') => {
                    self.save_current()?;
                    self.screen = Screen::Cloister;
                    return Ok(());
                }
                KeyCode::Char('p') => {
                    self.preview = !self.preview;
                    return Ok(());
                }
                KeyCode::Char('n') => {
                    self.overlay = Some(Overlay::NewNote {
                        title: String::new(),
                    });
                    return Ok(());
                }
                KeyCode::Char('h') => {
                    self.save_current()?;
                    self.screen = Screen::Vestibule;
                    return Ok(());
                }
                _ => {}
            }
        }
        if normal {
            match key.code {
                KeyCode::Char('?') => {
                    self.overlay = Some(Overlay::Help);
                    return Ok(());
                }
                KeyCode::Char('/') => {
                    self.save_current()?;
                    self.start_search();
                    return Ok(());
                }
                _ => {}
            }
        }
        let revision = self.editor.revision;
        let action = self.editor.handle_key(key);
        if self.editor.revision != revision {
            self.last_edit = Some(Instant::now());
        }
        self.keep_cursor_visible();
        if let Some(action) = action {
            self.handle_editor_action(action)?;
        }
        Ok(())
    }

    fn handle_editor_action(&mut self, action: EditorAction) -> io::Result<()> {
        match action {
            EditorAction::Save => self.save_current()?,
            EditorAction::Quit => {
                self.save_current()?;
                self.screen = Screen::Vestibule;
            }
            EditorAction::ForceQuit => {
                self.editor = self
                    .vault
                    .notes
                    .get(self.writing)
                    .map(|note| Editor::new(&note.body))
                    .unwrap_or_else(|| Editor::new(""));
                *self.preview_cache.borrow_mut() = None;
                self.last_edit = None;
                self.screen = Screen::Vestibule;
                self.set_status("Unsaved changes discarded".into());
            }
            EditorAction::SaveQuit => {
                self.save_current()?;
                self.should_quit = true;
            }
            EditorAction::Search(query) => {
                self.save_current()?;
                let results = self.vault.search(&query);
                self.overlay = Some(Overlay::Search {
                    query,
                    results,
                    selected: 0,
                });
            }
            EditorAction::Graph => {
                self.save_current()?;
                self.screen = Screen::Cloister;
            }
            EditorAction::Home => {
                self.save_current()?;
                self.screen = Screen::Vestibule;
            }
            EditorAction::TogglePreview => self.preview = !self.preview,
            EditorAction::NewNote => {
                self.overlay = Some(Overlay::NewNote {
                    title: String::new(),
                })
            }
            EditorAction::DeleteNote => self.overlay = Some(Overlay::DeleteConfirm),
            EditorAction::Copy { text, what } => {
                clipboard::copy(&text);
                self.set_status(format!("Copied {what}"));
            }
            EditorAction::Notice(notice) => self.set_status(notice),
        }
        Ok(())
    }

    fn handle_cloister(&mut self, key: KeyEvent) -> io::Result<()> {
        match key.code {
            KeyCode::Char('h') | KeyCode::Left => self.walk(-1, 0),
            KeyCode::Char('l') | KeyCode::Right => self.walk(1, 0),
            KeyCode::Char('k') | KeyCode::Up => self.walk(0, 1),
            KeyCode::Char('j') | KeyCode::Down => self.walk(0, -1),
            KeyCode::Tab => self.next_building(1),
            KeyCode::BackTab => self.next_building(-1),
            KeyCode::Home | KeyCode::Char('g') => {
                if let Some(&first) = self.town().along().first() {
                    self.selected = first;
                }
            }
            KeyCode::End | KeyCode::Char('G') => {
                if let Some(&last) = self.town().along().last() {
                    self.selected = last;
                }
            }
            KeyCode::Enter => self.open_note(self.selected)?,
            KeyCode::Char('2') => self.return_to_note(),
            KeyCode::Char('t') => self.cycle_theme(),
            KeyCode::Char('1') => self.screen = Screen::Vestibule,
            KeyCode::Char('/') => self.start_search(),
            KeyCode::Char('n') => {
                self.overlay = Some(Overlay::NewNote {
                    title: String::new(),
                })
            }
            KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
            // Back to wherever the cloister was entered from.
            KeyCode::Esc | KeyCode::Char('q') => {
                if self.anim.prev_screen == Screen::Scriptorium {
                    self.return_to_note();
                } else {
                    self.screen = Screen::Vestibule;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The town the Graph screen draws, as it was last drawn.
    fn town(&self) -> Rc<graph::Town> {
        self.town_for(self.graph_storeys.get())
    }

    /// Choose the piece beside the chosen one: across the street, or up or
    /// down its building.
    fn walk(&mut self, across: i32, up: i32) {
        if self.selected < self.vault.notes.len()
            && let Some(next) = self.town().step(self.selected, across, up)
        {
            self.selected = next;
        }
    }

    /// Choose the portal of the next building along the street, or the one
    /// before, wrapping round.
    fn next_building(&mut self, by: isize) {
        let town = self.town();
        let Some(place) = town.places.get(self.selected) else {
            return;
        };
        let count = town.buildings.len() as isize;
        let next = (place.building as isize + by).rem_euclid(count) as usize;
        self.selected = town.buildings[next].hub;
    }

    /// The folder chosen on the home screen, kept in range as folders come
    /// and go.
    fn home_folder(&self) -> (vault::Folder, usize) {
        let mut folders = self.vault.folders();
        let at = self.home_folder.min(folders.len() - 1);
        folders.swap_remove(at)
    }

    /// Moves the home screen's choice by `by` within whichever list has the
    /// keys. Choosing another folder starts its notes from the top.
    fn home_step(&mut self, by: isize) {
        let step =
            |at: usize, len: usize| (at as isize + by).rem_euclid(len.max(1) as isize) as usize;
        if self.home_on_folders {
            let folders = self.vault.folders().len();
            self.home_folder = step(self.home_folder.min(folders - 1), folders);
            self.home_selected = 0;
        } else {
            let notes = self.vault.notes_in(&self.home_folder().0).len();
            self.home_selected = step(self.home_selected.min(notes.saturating_sub(1)), notes);
        }
    }

    /// Back to the note being written, exactly as it was left (cursor,
    /// scroll and mode included), whatever was browsed in the meantime.
    fn return_to_note(&mut self) {
        if self.vault.notes.is_empty() {
            self.set_status("No notes yet. Press n to create one.".into());
            return;
        }
        self.selected = self.writing.min(self.vault.notes.len() - 1);
        self.screen = Screen::Scriptorium;
    }

    fn handle_overlay(&mut self, overlay: Overlay, key: KeyEvent) -> io::Result<()> {
        match overlay {
            Overlay::Search {
                mut query,
                mut results,
                mut selected,
            } => {
                match key.code {
                    KeyCode::Esc => return Ok(()),
                    KeyCode::Enter => {
                        if let Some(index) = results.get(selected).copied() {
                            self.open_note(index)?;
                        }
                        return Ok(());
                    }
                    KeyCode::Up => selected = selected.saturating_sub(1),
                    KeyCode::Down => selected = (selected + 1).min(results.len().saturating_sub(1)),
                    KeyCode::Backspace => {
                        query.pop();
                        results = self.vault.search(&query);
                        selected = 0;
                    }
                    KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                        query.push(c);
                        results = self.vault.search(&query);
                        selected = 0;
                    }
                    _ => {}
                }
                self.overlay = Some(Overlay::Search {
                    query,
                    results,
                    selected,
                });
            }
            Overlay::NewNote { mut title } => {
                match key.code {
                    KeyCode::Esc => return Ok(()),
                    KeyCode::Enter => {
                        let title = if title.trim().is_empty() {
                            "Untitled"
                        } else {
                            title.trim()
                        };
                        let index = self.vault.create_note(title)?;
                        self.open_note(index)?;
                        self.editor.mode = Mode::Insert;
                        self.editor.row = 2.min(self.editor.lines.len().saturating_sub(1));
                        self.editor.col = 0;
                        self.anim.saved_at = Some(Instant::now());
                        self.set_status(format!("Created {title}"));
                        return Ok(());
                    }
                    KeyCode::Backspace => {
                        title.pop();
                    }
                    KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                        title.push(c)
                    }
                    _ => {}
                }
                self.overlay = Some(Overlay::NewNote { title });
            }
            Overlay::DeleteConfirm => {
                if matches!(key.code, KeyCode::Char('y') | KeyCode::Enter)
                    && !self.vault.notes.is_empty()
                {
                    // The note on the page is the one removed.
                    let title = self.vault.notes[self.writing].title.clone();
                    self.vault.delete_note(self.writing)?;
                    self.selected = self.writing.min(self.vault.notes.len().saturating_sub(1));
                    self.writing = self.selected;
                    self.home_selected = self
                        .home_selected
                        .min(self.vault.notes.len().saturating_sub(1));
                    self.editor = self
                        .vault
                        .notes
                        .get(self.selected)
                        .map(|note| Editor::new(&note.body))
                        .unwrap_or_else(|| Editor::new(""));
                    *self.preview_cache.borrow_mut() = None;
                    if self.vault.notes.is_empty() {
                        self.screen = Screen::Vestibule;
                    }
                    self.set_status(format!("Deleted {title}"));
                }
            }
            Overlay::Help => {}
        }
        Ok(())
    }

    fn start_search(&mut self) {
        self.overlay = Some(Overlay::Search {
            query: String::new(),
            results: self.vault.search(""),
            selected: 0,
        });
    }

    fn open_note(&mut self, index: usize) -> io::Result<()> {
        if index >= self.vault.notes.len() {
            self.set_status("No notes yet. Press n to create one.".into());
            return Ok(());
        }
        self.save_current()?;
        self.selected = index;
        self.writing = index;
        self.editor = Editor::new(&self.vault.notes[index].body);
        *self.preview_cache.borrow_mut() = None;
        self.screen = Screen::Scriptorium;
        self.set_status(format!("Opened {}", self.vault.notes[index].path.display()));
        Ok(())
    }

    fn save_current(&mut self) -> io::Result<()> {
        if self.editor.modified && self.writing < self.vault.notes.len() {
            self.vault.save_note(self.writing, self.editor.body())?;
            self.editor.modified = false;
            self.last_edit = None;
            self.anim.saved_at = Some(Instant::now());
            self.set_status(format!(
                "Saved {}",
                self.vault.notes[self.writing].path.display()
            ));
        }
        Ok(())
    }

    fn keep_cursor_visible(&mut self) {
        let available = self.view_rows.get().max(1);
        if self.editor.row < self.editor.scroll {
            self.editor.scroll = self.editor.row;
        }
        if self.editor.row >= self.editor.scroll + available {
            self.editor.scroll = self.editor.row + 1 - available;
        }
    }
}

/// A block in Normal mode, a thin bar while writing, an underline on the command line.
fn set_cursor_shape(mode: Option<Mode>) {
    use crossterm::cursor::SetCursorStyle;
    let style = match mode {
        Some(Mode::Insert) => SetCursorStyle::SteadyBar,
        Some(Mode::Command) => SetCursorStyle::SteadyUnderScore,
        Some(Mode::Normal | Mode::Visual) => SetCursorStyle::SteadyBlock,
        None => SetCursorStyle::DefaultUserShape,
    };
    let _ = crossterm::execute!(io::stdout(), style);
}

fn main() -> io::Result<()> {
    let mut motion = true;
    let mut vault_path = None;
    let mut theme_override = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            println!(
                "notrium 0.1.0\n\nUsage: notrium [VAULT_DIR] [--no-motion] [--theme stone|chapelle]\n\nOpen a local folder of Markdown notes. Without a path, the included demo vault opens. Ctrl+T switches themes."
            );
            return Ok(());
        } else if arg == "--no-motion" {
            motion = false;
        } else if arg == "--theme" {
            let value = args.next().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "--theme needs stone or chapelle",
                )
            })?;
            theme_override = ThemeId::parse(&value.to_string_lossy());
            if theme_override.is_none() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Unknown theme; use stone or chapelle",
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
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_TEST: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn graph_cache_rebuilds_only_when_links_change() {
        let path = env::temp_dir().join(format!("notrium-cache-test-{}", std::process::id()));
        let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
        let first = app.vault.create_note("First").unwrap();
        let second = app.vault.create_note("Second").unwrap();
        let initial = app.town_for(3);
        assert!(Rc::ptr_eq(&initial, &app.town_for(3)));
        app.vault
            .save_note(first, "# First\nNo link".into())
            .unwrap();
        assert!(Rc::ptr_eq(&initial, &app.town_for(3)));
        app.vault
            .save_note(first, "# First\n[[Second]]".into())
            .unwrap();
        assert!(!Rc::ptr_eq(&initial, &app.town_for(3)));
        assert_eq!(app.graph_links().as_ref(), &vec![(first, second)]);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn preview_cache_refreshes_after_edit_and_theme_choice_is_saved() {
        let path = env::temp_dir().join(format!("notrium-preview-test-{}", std::process::id()));
        let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
        let index = app.vault.create_note("Page").unwrap();
        app.open_note(index).unwrap();
        let first = app.preview_page(60, None);
        assert!(Rc::ptr_eq(&first, &app.preview_page(60, None)));
        app.handle_key(key(KeyCode::Char('i'))).unwrap();
        app.handle_key(key(KeyCode::Char('x'))).unwrap();
        assert!(Rc::ptr_eq(&first, &app.preview_page(60, None)));
        app.last_edit = Some(Instant::now() - Duration::from_millis(250));
        app.handle_key(key(KeyCode::Esc)).unwrap();
        app.handle_key(key(KeyCode::Char('h'))).unwrap();
        assert!(app.last_edit.unwrap().elapsed() >= Duration::from_millis(180));
        assert!(!Rc::ptr_eq(&first, &app.preview_page(60, None)));
        app.handle_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL))
            .unwrap();
        assert_eq!(app.theme, ThemeId::SainteChapelle);
        assert_eq!(ThemeId::load(&path), ThemeId::SainteChapelle);
        fs::remove_dir_all(path).unwrap();
    }

    /// Run explicitly with `cargo test --release -- --ignored --nocapture`.
    /// This is a repeatable smoke benchmark, not a CI timing assertion.
    #[test]
    #[ignore]
    fn perf_smoke_thousand_notes() {
        use ratatui::{Terminal, backend::TestBackend};
        let count = env::var("NOTRIUM_BENCH_NOTES")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(1000);
        let body_kb = env::var("NOTRIUM_BENCH_BODY_KB")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let path = env::temp_dir().join(format!(
            "notrium-perf-{}-{}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        for index in 0..count {
            let link = if index % 20 == 19 {
                index - 19
            } else {
                index + 1
            };
            let mut body =
                format!("# Note {index:04}\n\nA local thought about [[Note {link:04}]].\n");
            if index == 0 && body_kb > 0 {
                body.push_str(
                    &"A long paragraph about an arch and its light.\n".repeat(body_kb * 1024 / 47),
                );
            }
            fs::write(path.join(format!("Note {index:04}.md")), body).unwrap();
        }
        let start = Instant::now();
        let vault = Vault::open(path.clone()).unwrap();
        let open = start.elapsed();
        let mut app = App::new(vault, false);
        if env::var("NOTRIUM_BENCH_THEME").as_deref() == Ok("chapelle") {
            app.theme = ThemeId::SainteChapelle;
        }
        let start = Instant::now();
        for _ in 0..30 {
            std::hint::black_box(app.vault.search("local thought"));
        }
        let search = start.elapsed() / 30;
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let mut frames = Vec::new();
        for screen in [Screen::Vestibule, Screen::Scriptorium, Screen::Cloister] {
            app.screen = screen;
            app.preview = screen == Screen::Scriptorium;
            let start = Instant::now();
            for _ in 0..10 {
                terminal.draw(|frame| ui::draw(frame, &app)).unwrap();
            }
            frames.push((screen, start.elapsed() / 10));
        }
        eprintln!(
            "notes={count} body_kb={body_kb} open={open:?} search={search:?} frames={frames:?}"
        );
        fs::remove_dir_all(path).unwrap();
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn create_edit_search_and_delete_persist_to_markdown() {
        let path = env::temp_dir().join(format!(
            "notrium-app-test-{}-{}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
        app.handle_key(key(KeyCode::Char('n'))).unwrap();
        for ch in "日本語".chars() {
            app.handle_key(key(KeyCode::Char(ch))).unwrap();
        }
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert_eq!(app.screen, Screen::Scriptorium);
        assert_eq!(app.editor.mode, Mode::Insert);
        for ch in "本文 [[日本語]]".chars() {
            app.handle_key(key(KeyCode::Char(ch))).unwrap();
        }
        app.handle_key(key(KeyCode::Esc)).unwrap();
        app.handle_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL))
            .unwrap();
        assert!(
            fs::read_to_string(path.join("日本語.md"))
                .unwrap()
                .contains("本文 [[日本語]]")
        );
        app.handle_key(key(KeyCode::Char('/'))).unwrap();
        for ch in "本文".chars() {
            app.handle_key(key(KeyCode::Char(ch))).unwrap();
        }
        assert!(matches!(&app.overlay, Some(Overlay::Search { results, .. }) if results == &[0]));
        app.handle_key(key(KeyCode::Esc)).unwrap();
        for ch in ":delete".chars() {
            app.handle_key(key(KeyCode::Char(ch))).unwrap();
        }
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert!(matches!(app.overlay, Some(Overlay::DeleteConfirm)));
        app.handle_key(key(KeyCode::Char('y'))).unwrap();
        assert!(!path.join("日本語.md").exists());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn the_cloister_leads_back_to_the_note_being_written() {
        let path = env::temp_dir().join(format!(
            "notrium-app-test-{}-{}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
        let first = app.vault.create_note("First").unwrap();
        app.vault.create_note("Second").unwrap();
        app.open_note(first).unwrap();
        app.handle_key(key(KeyCode::Char('j'))).unwrap();
        let (row, col) = (app.editor.row, app.editor.col);
        let ctrl_g = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL);

        // Browse to another note, then Esc: back on the same page, same place.
        app.handle_key(ctrl_g).unwrap();
        app.handle_key(key(KeyCode::Char('l'))).unwrap();
        assert_ne!(app.selected, first);
        app.handle_key(key(KeyCode::Esc)).unwrap();
        assert_eq!(app.screen, Screen::Scriptorium);
        assert_eq!((app.selected, app.writing), (first, first));
        assert_eq!((app.editor.row, app.editor.col), (row, col));

        // Via the hall, `2` returns to it as well.
        app.handle_key(ctrl_g).unwrap();
        app.handle_key(key(KeyCode::Char('l'))).unwrap();
        app.handle_key(key(KeyCode::Char('1'))).unwrap();
        assert_eq!(app.screen, Screen::Vestibule);
        app.handle_key(key(KeyCode::Char('2'))).unwrap();
        assert_eq!((app.screen, app.selected), (Screen::Scriptorium, first));

        // Enter opens the note chosen in the cloister instead.
        app.handle_key(ctrl_g).unwrap();
        app.handle_key(key(KeyCode::Char('l'))).unwrap();
        let chosen = app.selected;
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert_eq!((app.screen, app.writing), (Screen::Scriptorium, chosen));
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn home_chooses_a_folder_then_a_note_in_it() {
        let path = env::temp_dir().join(format!(
            "notrium-app-test-{}-{}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(path.join("Ideas")).unwrap();
        fs::write(path.join("Ideas/Light.md"), "# Light").unwrap();
        fs::write(path.join("Loose.md"), "# Loose").unwrap();
        let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
        app.screen = Screen::Vestibule;
        let folders: Vec<_> = app.vault.folders().into_iter().map(|(f, _)| f).collect();
        assert_eq!(
            folders,
            [
                vault::Folder::All,
                vault::Folder::Named("Ideas".into()),
                vault::Folder::Unfiled
            ]
        );

        // h moves to the folders, j picks "Ideas", Enter moves to its notes.
        app.handle_key(key(KeyCode::Char('h'))).unwrap();
        assert!(app.home_on_folders);
        app.handle_key(key(KeyCode::Char('j'))).unwrap();
        assert_eq!(app.home_folder, 1);
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert!(!app.home_on_folders);
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert_eq!(app.screen, Screen::Scriptorium);
        assert_eq!(app.vault.notes[app.writing].title, "Light");

        // The unfiled folder holds only the note at the top of the vault.
        app.screen = Screen::Vestibule;
        app.handle_key(key(KeyCode::Tab)).unwrap();
        app.handle_key(key(KeyCode::Char('j'))).unwrap();
        app.handle_key(key(KeyCode::Tab)).unwrap();
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert_eq!(app.vault.notes[app.writing].title, "Loose");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn graph_keys_walk_the_town() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
        let mut app = App::new(Vault::open(root).unwrap(), false);
        app.screen = Screen::Cloister;
        let town = app.town();
        let first = town.buildings[0].hub;
        app.selected = first;
        // Up from the portal is a piece above it in the same building.
        app.handle_key(key(KeyCode::Char('k'))).unwrap();
        assert_ne!(app.selected, first);
        assert_eq!(town.places[app.selected].building, 0);
        assert!(town.places[app.selected].storey > 0);
        // Tab goes to the next building's portal; g and G to the ends.
        app.handle_key(key(KeyCode::Tab)).unwrap();
        assert_eq!(app.selected, town.buildings[1].hub);
        app.handle_key(key(KeyCode::Char('G'))).unwrap();
        assert_eq!(Some(&app.selected), town.along().last());
        app.handle_key(key(KeyCode::Char('g'))).unwrap();
        assert_eq!(Some(&app.selected), town.along().first());
    }

    #[test]
    fn force_quit_discards_changes_since_last_save() {
        let path = env::temp_dir().join(format!(
            "notrium-app-test-{}-{}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
        let index = app.vault.create_note("Draft").unwrap();
        let saved = fs::read_to_string(path.join("Draft.md")).unwrap();
        app.open_note(index).unwrap();
        app.handle_key(key(KeyCode::Char('i'))).unwrap();
        app.handle_key(key(KeyCode::Char('x'))).unwrap();
        app.handle_key(key(KeyCode::Esc)).unwrap();
        for ch in ":q!".chars() {
            app.handle_key(key(KeyCode::Char(ch))).unwrap();
        }
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert_eq!(app.screen, Screen::Vestibule);
        assert_eq!(fs::read_to_string(path.join("Draft.md")).unwrap(), saved);
        assert!(!app.editor.modified);
        fs::remove_dir_all(path).unwrap();
    }
}
