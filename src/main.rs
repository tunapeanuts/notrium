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
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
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
        assert_eq!(app.theme, ThemeId::Edinburgh);
        assert_eq!(ThemeId::load(&path), ThemeId::Edinburgh);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn source_cache_and_view_metrics_follow_edits_without_render_side_effects() {
        use ratatui::{Terminal, backend::TestBackend};
        let path = env::temp_dir().join(format!("notrium-view-test-{}", std::process::id()));
        let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
        let index = app.vault.create_note("Page").unwrap();
        app.open_note(index).unwrap();
        let first = app.source_visible_line(0, 0, 20);
        assert!(Rc::ptr_eq(&first, &app.source_visible_line(0, 0, 20)));
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let mut metrics = ui::ViewMetrics::default();
        terminal
            .draw(|frame| metrics = ui::draw_with_metrics(frame, &app))
            .unwrap();
        assert!(metrics.editor_rows.unwrap() > app.view_rows);
        assert_eq!(app.view_rows, 12);
        app.handle_key(key(KeyCode::Char('i'))).unwrap();
        app.handle_key(key(KeyCode::Char('x'))).unwrap();
        assert!(!Rc::ptr_eq(&first, &app.source_visible_line(0, 0, 20)));
        assert_eq!(app.editor_words(), vault::word_count(&app.editor.body()));
        app.theme = ThemeId::Edinburgh;
        let themed = app.source_visible_line(0, 0, 20);
        assert!(Rc::ptr_eq(&themed, &app.source_visible_line(0, 0, 20)));
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn input_and_autosave_work_without_a_terminal() {
        let path = env::temp_dir().join(format!("notrium-timer-test-{}", std::process::id()));
        let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
        let index = app.vault.create_note("Page").unwrap();
        app.open_note(index).unwrap();
        app.handle_key(key(KeyCode::Char('i'))).unwrap();
        app.handle_key(key(KeyCode::Char('x'))).unwrap();
        assert!(app.editor.modified);
        app.last_edit = Some(Instant::now() - Duration::from_millis(AUTOSAVE_MS + 1));
        assert!(app.service_timers(Instant::now()).unwrap());
        assert!(!app.editor.modified);
        assert!(
            fs::read_to_string(path.join("Page.md"))
                .unwrap()
                .contains('x')
        );
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn daily_folder_switches_between_calendar_and_notes() {
        let path = env::temp_dir().join(format!(
            "notrium-calendar-test-{}-{}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(path.join("Daily")).unwrap();
        fs::write(path.join("Daily/2025-06-15.md"), "# Sunday\n").unwrap();
        let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
        app.handle_key(key(KeyCode::Char('h'))).unwrap();
        app.handle_key(key(KeyCode::Char('j'))).unwrap();
        assert_eq!(
            app.vault.folders()[app.home_folder].0,
            vault::Folder::Named("Daily".into())
        );
        app.handle_key(key(KeyCode::Char('c'))).unwrap();
        assert_eq!(calendar::date_label(app.calendar_date), "2025-06-15");
        assert!(
            Settings::load(&path)
                .unwrap()
                .calendar_folders
                .contains("Daily")
        );
        app.handle_key(key(KeyCode::Enter)).unwrap();
        for (width, height) in [(43, 14), (100, 30)] {
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| ui::draw(frame, &app)).unwrap();
            let painted: String = terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|cell| cell.symbol())
                .collect();
            assert!(painted.contains("2025 / 06"));
        }
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert_eq!(
            app.vault.notes[app.writing].path,
            PathBuf::from("Daily/2025-06-15.md")
        );
        app.handle_key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::CONTROL))
            .unwrap();
        app.handle_key(key(KeyCode::Char('l'))).unwrap();
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert!(path.join("Daily/2025-06-16.md").exists());
        app.handle_key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::CONTROL))
            .unwrap();
        app.handle_key(key(KeyCode::Char('c'))).unwrap();
        assert!(
            !Settings::load(&path)
                .unwrap()
                .calendar_folders
                .contains("Daily")
        );
        assert_eq!(app.screen, Screen::Vestibule);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn git_backup_interval_is_saved_and_timer_commits_the_note() {
        let path = env::temp_dir().join(format!(
            "notrium-backup-test-{}-{}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
        let start = app.vault.create_note("Start").unwrap();
        app.open_note(start).unwrap();
        for character in ":backup on".chars() {
            app.handle_key(key(KeyCode::Char(character))).unwrap();
        }
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert!(app.settings.backup.enabled);
        assert!(path.join(".git").exists());
        for character in ":backup interval 10s".chars() {
            app.handle_key(key(KeyCode::Char(character))).unwrap();
        }
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert_eq!(Settings::load(&path).unwrap().backup.interval_seconds, 10);
        let index = app.vault.create_note("Page").unwrap();
        app.record_backup(app.vault.notes[index].path.clone());
        assert_eq!(app.backup.count(), 1);
        app.service_timers(Instant::now() + Duration::from_secs(11))
            .unwrap();
        assert_eq!(app.backup.count(), 0);
        let output = std::process::Command::new("git")
            .args([
                "-C",
                path.to_str().unwrap(),
                "show",
                "--format=",
                "--name-only",
                "HEAD",
            ])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "Page.md");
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
        let each_kb = env::var("NOTRIUM_BENCH_EACH_KB")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let long_line_kb = env::var("NOTRIUM_BENCH_LONG_LINE_KB")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let benchmark_preview = env::var("NOTRIUM_BENCH_PREVIEW").as_deref() != Ok("0");
        let link_shape = env::var("NOTRIUM_BENCH_LINKS").unwrap_or_else(|_| "cycle".into());
        let path = loop {
            let path = env::temp_dir().join(format!(
                "notrium-perf-{}-{}",
                std::process::id(),
                NEXT_TEST.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create benchmark vault: {error}"),
            }
        };
        for index in 0..count {
            let link = match link_shape.as_str() {
                "none" => None,
                "chain" => (index + 1 < count).then_some(index + 1),
                "hub" => (index != 0).then_some(0),
                "cycle" => Some(if index % 20 == 19 {
                    index - 19
                } else {
                    index + 1
                }),
                _ => panic!("NOTRIUM_BENCH_LINKS must be cycle, none, chain, or hub"),
            };
            let mut body = format!("# Note {index:04}\n\nA local thought");
            if let Some(link) = link {
                body.push_str(&format!(" about [[Note {link:04}]]"));
            }
            body.push_str(".\n");
            if index == 0 && body_kb > 0 {
                body.push_str(
                    &"A long paragraph about an arch and its light.\n".repeat(body_kb * 1024 / 47),
                );
            }
            if each_kb > 0 {
                body.push_str(
                    &"A vault note with a searchable middle.\n".repeat(each_kb * 1024 / 39),
                );
            }
            if index == 0 && long_line_kb > 0 {
                body.push_str(&"x".repeat(long_line_kb * 1024));
            }
            fs::write(path.join(format!("Note {index:04}.md")), body).unwrap();
        }
        let start = Instant::now();
        let vault = Vault::open(path.clone()).unwrap();
        let open = start.elapsed();
        let cached_body_bytes = vault.cached_body_bytes();
        let resident_kb = fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|status| {
                status
                    .lines()
                    .find(|line| line.starts_with("VmRSS:"))
                    .map(str::to_string)
            });
        let start = Instant::now();
        let links = graph::directed_links(&vault);
        let link_index = start.elapsed();
        let start = Instant::now();
        let town = graph::Town::raise(&vault, &links, 3);
        let town_build = start.elapsed();
        std::hint::black_box(&town);
        let mut app = App::new(vault, false);
        if env::var("NOTRIUM_BENCH_THEME").as_deref() == Ok("edinburgh") {
            app.theme = ThemeId::Edinburgh;
        }
        let start = Instant::now();
        for _ in 0..30 {
            std::hint::black_box(app.vault.search("local thought"));
        }
        let search = start.elapsed() / 30;
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let mut frames = Vec::new();
        for (screen, inside) in [
            (Screen::Vestibule, false),
            (Screen::Scriptorium, false),
            (Screen::Cloister, false),
            (Screen::Cloister, true),
        ] {
            app.screen = screen;
            app.in_building = inside;
            app.preview = screen == Screen::Scriptorium && benchmark_preview;
            let start = Instant::now();
            terminal.draw(|frame| ui::draw(frame, &app)).unwrap();
            let first = start.elapsed();
            let start = Instant::now();
            for _ in 0..9 {
                terminal.draw(|frame| ui::draw(frame, &app)).unwrap();
            }
            frames.push((screen, inside, first, start.elapsed() / 9));
        }
        eprintln!(
            "notes={count} links={link_shape} body_kb={body_kb} each_kb={each_kb} long_line_kb={long_line_kb} preview={benchmark_preview} cached_body_bytes={cached_body_bytes} resident={resident_kb:?} open={open:?} link_index={link_index:?} town_build={town_build:?} search={search:?} frames={frames:?}"
        );
        fs::remove_dir_all(path).unwrap();
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn graph_test_vault() -> PathBuf {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
        let path = env::temp_dir().join(format!(
            "notrium-graph-test-{}-{}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        migration::import_vault(&source, &path).unwrap();
        fs::write(path.join("Unlinked fixture.md"), "# Unlinked fixture\n").unwrap();
        path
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

        // Choose another note on the town plan, then Esc: back on the same
        // page, same place.
        app.handle_key(ctrl_g).unwrap();
        app.handle_key(key(KeyCode::Tab)).unwrap();
        assert_ne!(app.selected, first);
        assert_eq!(app.screen, Screen::Cloister);
        app.handle_key(key(KeyCode::Esc)).unwrap();
        assert_eq!(app.screen, Screen::Scriptorium);
        assert_eq!((app.selected, app.writing), (first, first));
        assert_eq!((app.editor.row, app.editor.col), (row, col));

        // Via the hall, `2` returns to it as well.
        app.handle_key(ctrl_g).unwrap();
        app.handle_key(key(KeyCode::Tab)).unwrap();
        app.handle_key(key(KeyCode::Char('1'))).unwrap();
        assert_eq!(app.screen, Screen::Vestibule);
        app.handle_key(key(KeyCode::Char('2'))).unwrap();
        assert_eq!((app.screen, app.selected), (Screen::Scriptorium, first));

        // Enter opens the note chosen in the cloister instead: these notes
        // have no links, so they stand alone and open at once.
        app.handle_key(ctrl_g).unwrap();
        app.handle_key(key(KeyCode::Tab)).unwrap();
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
        let root = graph_test_vault();
        let mut app = App::new(Vault::open(root.clone()).unwrap(), false);
        app.handle_key(key(KeyCode::Char('g'))).unwrap();
        assert_eq!(app.screen, Screen::Cloister);
        assert!(!app.in_building, "the Graph screen opens on the town plan");
        let town = app.town();
        let first = town.buildings[0].hub;
        app.selected = first;
        // On the plan, Tab chooses the next building, hjkl whatever stands
        // beside and HJKL the building beside; none leaves the plan.
        app.handle_key(key(KeyCode::Tab)).unwrap();
        assert_eq!(app.selected, town.buildings[1].hub);
        app.handle_key(key(KeyCode::BackTab)).unwrap();
        assert_eq!(app.selected, first);
        for (shift, buildings) in [(false, false), (true, true)] {
            app.selected = first;
            let (right, left) = if shift { ('L', 'H') } else { ('l', 'h') };
            let beside = town.toward(0, 1, 0, buildings);
            let beside = beside.or(town.toward(0, -1, 0, buildings));
            app.handle_key(key(KeyCode::Char(right))).unwrap();
            if town.toward(0, 1, 0, buildings).is_none() {
                app.handle_key(key(KeyCode::Char(left))).unwrap();
            }
            assert_eq!(Some(town.places[app.selected].building), beside);
            assert!(!app.in_building);
        }
        // Enter on a note that stands alone opens it at once.
        let alone = town.buildings.iter().position(|b| b.style.is_none());
        let alone = town.buildings[alone.expect("the demo has notes alone")].hub;
        app.selected = alone;
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert_eq!((app.screen, app.writing), (Screen::Scriptorium, alone));
        app.screen = Screen::Cloister;
        app.in_building = false;
        // Enter goes into the chosen building; up from its portal is a piece
        // above it, g and G its ends, and Esc back out to the plan.
        app.selected = first;
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert!(app.in_building);
        app.handle_key(key(KeyCode::Char('k'))).unwrap();
        assert_ne!(app.selected, first);
        assert_eq!(town.places[app.selected].building, 0);
        assert!(town.places[app.selected].storey > 0);
        app.handle_key(key(KeyCode::Char('G'))).unwrap();
        assert_eq!(Some(&app.selected), town.along(0).last());
        app.handle_key(key(KeyCode::Char('g'))).unwrap();
        assert_eq!(Some(&app.selected), town.along(0).first());
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert_eq!(app.screen, Screen::Scriptorium);
        // Back to the graph, and out of the building to the plan.
        app.screen = Screen::Cloister;
        app.in_building = true;
        app.handle_key(key(KeyCode::Esc)).unwrap();
        assert_eq!(app.screen, Screen::Cloister);
        assert!(!app.in_building);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_page_goes_back_into_its_building() {
        let root = graph_test_vault();
        let mut app = App::new(Vault::open(root.clone()).unwrap(), false);
        let town = app.town();
        let note = *town.buildings[0].notes.last().unwrap();
        app.open_note(note).unwrap();
        // Ctrl+B: into the building the note stands in, the note chosen;
        // the page goes back into it rather than the Graph opening anew.
        let ctrl_b = KeyEvent::new(KeyCode::Char('b'), KeyModifiers::CONTROL);
        app.handle_key(ctrl_b).unwrap();
        assert_eq!(
            (app.screen, app.in_building, app.selected),
            (Screen::Cloister, true, note)
        );
        assert!(app.anim.back_at.is_some() && app.anim.enter_at.is_none());
        // Esc comes out of it onto the plan.
        app.handle_key(key(KeyCode::Esc)).unwrap();
        assert!(!app.in_building && app.anim.leave_at.is_some());
        // `:b` does the same; a note with no links goes to its figure.
        let alone = town.buildings.iter().find(|b| b.style.is_none());
        let alone = alone.unwrap().hub;
        app.open_note(alone).unwrap();
        for ch in ":b".chars() {
            app.handle_key(key(KeyCode::Char(ch))).unwrap();
        }
        app.handle_key(key(KeyCode::Enter)).unwrap();
        assert_eq!(
            (app.screen, app.in_building, app.selected),
            (Screen::Cloister, false, alone)
        );
        fs::remove_dir_all(root).unwrap();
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
