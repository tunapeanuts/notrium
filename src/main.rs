mod editor;
mod graph;
mod ui;
mod vault;

use std::{
    env, io,
    path::PathBuf,
    time::{Duration, Instant},
};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use editor::{Editor, EditorAction, Mode};
use vault::Vault;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Screen {
    Vestibule,
    Scriptorium,
    RoseWindow,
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

pub(crate) struct App {
    pub vault: Vault,
    pub editor: Editor,
    pub selected: usize,
    pub screen: Screen,
    pub overlay: Option<Overlay>,
    pub sidebar: bool,
    pub preview: bool,
    pub motion: bool,
    pub tick: u64,
    pub flash_until: Option<Instant>,
    pub status: String,
    pub status_until: Option<Instant>,
    pub should_quit: bool,
    last_edit: Option<Instant>,
}

impl App {
    pub(crate) fn ambient_motion(&self) -> bool {
        self.motion
            && self.overlay.is_none()
            && (self.screen != Screen::Scriptorium || self.editor.mode != Mode::Insert)
    }

    fn new(vault: Vault, motion: bool) -> Self {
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
            screen: Screen::Vestibule,
            overlay: None,
            sidebar: true,
            preview: false,
            motion,
            tick: 0,
            flash_until: None,
            status,
            status_until: None,
            should_quit: false,
            last_edit: None,
        }
    }

    fn set_status(&mut self, status: String) {
        self.status = status;
        self.status_until = Some(Instant::now() + Duration::from_secs(2));
    }

    fn run(&mut self, terminal: &mut ratatui::DefaultTerminal) -> io::Result<()> {
        while !self.should_quit {
            terminal.draw(|frame| ui::draw(frame, self))?;
            if event::poll(Duration::from_millis(if self.ambient_motion() {
                60
            } else {
                250
            }))? && let Event::Key(key) = event::read()?
                && (key.kind == KeyEventKind::Press || key.kind == KeyEventKind::Repeat)
            {
                self.handle_key(key)?;
            }
            self.tick = self.tick.wrapping_add(1);
            if self.editor.modified
                && self
                    .last_edit
                    .is_some_and(|when| when.elapsed() >= Duration::from_millis(650))
            {
                self.save_current()?;
            }
        }
        self.save_current()
    }

    fn handle_key(&mut self, key: KeyEvent) -> io::Result<()> {
        if let Some(overlay) = self.overlay.take() {
            return self.handle_overlay(overlay, key);
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.save_current()?;
            self.should_quit = true;
            return Ok(());
        }
        match self.screen {
            Screen::Vestibule => self.handle_home(key),
            Screen::Scriptorium => self.handle_editor(key),
            Screen::RoseWindow => self.handle_rose(key),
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
            KeyCode::Char('r') | KeyCode::Enter => {
                let recent = self
                    .vault
                    .notes
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, note)| {
                        std::fs::metadata(self.vault.root.join(&note.path))
                            .and_then(|metadata| metadata.modified())
                            .ok()
                    })
                    .map(|(index, _)| index)
                    .unwrap_or(0);
                self.open_note(recent)?;
            }
            KeyCode::Char('g') => self.screen = Screen::RoseWindow,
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
                    self.screen = Screen::RoseWindow;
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
                KeyCode::Tab => {
                    self.sidebar = !self.sidebar;
                    return Ok(());
                }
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
        let action = self.editor.handle_key(key);
        if self.editor.modified {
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
                    .get(self.selected)
                    .map(|note| Editor::new(&note.body))
                    .unwrap_or_else(|| Editor::new(""));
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
                self.screen = Screen::RoseWindow;
            }
            EditorAction::Home => {
                self.save_current()?;
                self.screen = Screen::Vestibule;
            }
            EditorAction::TogglePreview => self.preview = !self.preview,
            EditorAction::ToggleSidebar => self.sidebar = !self.sidebar,
            EditorAction::NewNote => {
                self.overlay = Some(Overlay::NewNote {
                    title: String::new(),
                })
            }
            EditorAction::DeleteNote => self.overlay = Some(Overlay::DeleteConfirm),
        }
        Ok(())
    }

    fn handle_rose(&mut self, key: KeyEvent) -> io::Result<()> {
        match key.code {
            KeyCode::Char('h') | KeyCode::Char('k') | KeyCode::Left | KeyCode::Up => {
                if !self.vault.notes.is_empty() {
                    self.selected =
                        (self.selected + self.vault.notes.len() - 1) % self.vault.notes.len();
                }
            }
            KeyCode::Char('l') | KeyCode::Char('j') | KeyCode::Right | KeyCode::Down => {
                if !self.vault.notes.is_empty() {
                    self.selected = (self.selected + 1) % self.vault.notes.len();
                }
            }
            KeyCode::Enter => self.open_note(self.selected)?,
            KeyCode::Char('/') => self.start_search(),
            KeyCode::Char('n') => {
                self.overlay = Some(Overlay::NewNote {
                    title: String::new(),
                })
            }
            KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
            KeyCode::Esc | KeyCode::Char('q') => self.screen = Screen::Vestibule,
            _ => {}
        }
        Ok(())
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
                        self.flash_until = Some(Instant::now() + Duration::from_millis(600));
                        self.set_status(format!("A new leaf: {title}"));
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
                    let title = self.vault.notes[self.selected].title.clone();
                    self.vault.delete_note(self.selected)?;
                    self.selected = self.selected.min(self.vault.notes.len().saturating_sub(1));
                    self.editor = self
                        .vault
                        .notes
                        .get(self.selected)
                        .map(|note| Editor::new(&note.body))
                        .unwrap_or_else(|| Editor::new(""));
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
        self.editor = Editor::new(&self.vault.notes[index].body);
        self.screen = Screen::Scriptorium;
        self.set_status(format!("Opened {}", self.vault.notes[index].path.display()));
        Ok(())
    }

    fn save_current(&mut self) -> io::Result<()> {
        if self.editor.modified && self.selected < self.vault.notes.len() {
            self.vault.save_note(self.selected, self.editor.body())?;
            self.editor.modified = false;
            self.last_edit = None;
            self.flash_until = Some(Instant::now() + Duration::from_millis(550));
            self.set_status(format!(
                "Saved {}",
                self.vault.notes[self.selected].path.display()
            ));
        }
        Ok(())
    }

    fn keep_cursor_visible(&mut self) {
        let available = crossterm::terminal::size()
            .map(|(_, height)| height.saturating_sub(9) as usize)
            .unwrap_or(12)
            .max(1);
        if self.editor.row < self.editor.scroll {
            self.editor.scroll = self.editor.row;
        }
        if self.editor.row >= self.editor.scroll + available {
            self.editor.scroll = self.editor.row + 1 - available;
        }
    }
}

fn main() -> io::Result<()> {
    let mut motion = true;
    let mut vault_path = None;
    for arg in env::args_os().skip(1) {
        if arg == "--help" || arg == "-h" {
            println!(
                "notrium 0.1.0\n\nUsage: notrium [VAULT_DIR] [--no-motion]\n\nOpen a local folder of Markdown notes. Without a path, the included demo vault opens."
            );
            return Ok(());
        } else if arg == "--no-motion" {
            motion = false;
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
    ratatui::run(|terminal| app.run(terminal))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_TEST: AtomicUsize = AtomicUsize::new(0);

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
