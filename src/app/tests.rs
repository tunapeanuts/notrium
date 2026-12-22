use super::*;
use crate::{Mode, calendar, graph, migration, ui};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, io, path::PathBuf, rc::Rc};

static NEXT_TEST: AtomicUsize = AtomicUsize::new(0);

#[test]
fn scenery_mode_keeps_home_navigation_and_allows_theme_changes() {
    let path = env::temp_dir().join(format!("notrium-scenery-test-{}", std::process::id()));
    let mut app = App::new(Vault::open(path.clone()).unwrap(), true);
    app.vault.create_note("First").unwrap();
    app.vault.create_note("Second").unwrap();
    app.handle_key(key(KeyCode::Char('j'))).unwrap();
    let selected = app.view.home_selected;
    let theme = app.view.theme;
    app.handle_key(key(KeyCode::Char('f'))).unwrap();
    assert!(app.view.scenery);
    assert!(app.ambient_motion());
    for code in [
        KeyCode::Char('n'),
        KeyCode::Char('d'),
        KeyCode::Char('k'),
        KeyCode::Enter,
    ] {
        app.handle_key(key(code)).unwrap();
    }
    assert!(app.view.overlay.is_none());
    assert_eq!(app.view.screen, Screen::Vestibule);
    assert_eq!(app.view.home_selected, selected);
    app.handle_key(key(KeyCode::Char('t'))).unwrap();
    assert_eq!(app.view.theme, theme.next());
    assert!(app.view.scenery);
    app.view.motion = false;
    assert!(!app.ambient_motion());
    app.handle_key(key(KeyCode::Esc)).unwrap();
    assert!(!app.view.scenery);
    assert!(!app.view.should_quit);
    app.handle_key(key(KeyCode::Char('f'))).unwrap();
    app.handle_key(key(KeyCode::Char('f'))).unwrap();
    assert!(!app.view.scenery);
    assert_eq!(app.view.home_selected, selected);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn graph_cache_rebuilds_only_when_links_change() {
    let path = env::temp_dir().join(format!("notrium-cache-test-{}", std::process::id()));
    let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
    let first = app.vault.create_note("First").unwrap();
    let second = app.vault.create_note("Second").unwrap();
    let initial = app.town_for(3);
    assert!(Rc::ptr_eq(&initial, &app.town_for(3)));
    assert!(app.graph_lookup().incoming(second).is_empty());
    app.vault
        .save_note(first, "# First\nNo link".into())
        .unwrap();
    assert!(Rc::ptr_eq(&initial, &app.town_for(3)));
    app.vault
        .save_note(first, "# First\n[[Second]]".into())
        .unwrap();
    assert!(!Rc::ptr_eq(&initial, &app.town_for(3)));
    assert_eq!(app.graph_links().as_ref(), &vec![(first, second)]);
    assert_eq!(app.graph_lookup().incoming(second), &[first]);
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
    app.view.last_edit = Some(Instant::now() - Duration::from_millis(250));
    app.handle_key(key(KeyCode::Esc)).unwrap();
    app.handle_key(key(KeyCode::Char('h'))).unwrap();
    assert!(app.view.last_edit.unwrap().elapsed() >= Duration::from_millis(180));
    assert!(!Rc::ptr_eq(&first, &app.preview_page(60, None)));
    app.handle_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL))
        .unwrap();
    assert_eq!(app.view.theme, ThemeId::Edinburgh);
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
    let first = app.source_rows(0, 20);
    assert!(Rc::ptr_eq(&first, &app.source_rows(0, 20)));
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    let mut metrics = ui::ViewMetrics::default();
    terminal
        .draw(|frame| metrics = ui::draw_with_metrics(frame, &app))
        .unwrap();
    assert!(metrics.editor_rows.unwrap() > app.view.view_rows);
    assert_eq!(app.view.view_rows, 12);
    app.handle_key(key(KeyCode::Char('i'))).unwrap();
    app.handle_key(key(KeyCode::Char('x'))).unwrap();
    assert!(!Rc::ptr_eq(&first, &app.source_rows(0, 20)));
    assert_eq!(app.editor_words(), vault::word_count(&app.editor.body()));
    app.view.theme = ThemeId::Edinburgh;
    let themed = app.source_rows(0, 20);
    assert!(Rc::ptr_eq(&themed, &app.source_rows(0, 20)));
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
    app.view.last_edit = Some(Instant::now() - Duration::from_millis(AUTOSAVE_MS + 1));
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
fn a_paste_goes_whole_to_the_page_or_the_search() {
    let path = env::temp_dir().join(format!("notrium-paste-test-{}", std::process::id()));
    let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
    let index = app.vault.create_note("Page").unwrap();
    app.open_note(index).unwrap();
    app.handle_key(key(KeyCode::Char('G'))).unwrap();
    app.handle_key(key(KeyCode::Char('o'))).unwrap();
    app.handle_paste("- one\r- two");
    assert!(app.editor.body().ends_with("- one\n- two"));
    assert!(app.view.last_edit.is_some());
    app.handle_key(key(KeyCode::Esc)).unwrap();
    app.handle_key(key(KeyCode::Char('/'))).unwrap();
    app.handle_paste("Pa\nignored");
    assert!(matches!(&app.view.overlay, Some(Overlay::Search { query, .. }) if query == "Pa"));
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
        app.vault.folders()[app.view.home_folder].0,
        vault::Folder::Named("Daily".into())
    );
    app.handle_key(key(KeyCode::Char('c'))).unwrap();
    assert_eq!(calendar::date_label(app.view.calendar_date), "2025-06-15");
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
        app.vault.notes[app.view.writing].path,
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
    assert_eq!(app.view.screen, Screen::Vestibule);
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
            body.push_str(&"A vault note with a searchable middle.\n".repeat(each_kb * 1024 / 39));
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
        app.view.theme = ThemeId::Edinburgh;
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
        app.view.screen = screen;
        app.view.in_building = inside;
        app.view.preview = screen == Screen::Scriptorium && benchmark_preview;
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

#[test]
fn a_search_opens_the_note_where_the_word_is() {
    let path = vault_of(&["Alpha", "Beta"]);
    let mut body: Vec<String> = (1..=40).map(|n| format!("line {n}")).collect();
    body[29] = "the Needle is here".into();
    fs::write(path.join("Alpha.md"), body.join("\n")).unwrap();
    fs::write(path.join("Beta.md"), "nothing to find\n").unwrap();
    let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
    let search = |app: &mut App, query: &str| {
        app.handle_key(key(KeyCode::Char('/'))).unwrap();
        for ch in query.chars() {
            app.handle_key(key(KeyCode::Char(ch))).unwrap();
        }
        app.handle_key(key(KeyCode::Enter)).unwrap();
    };
    search(&mut app, "needle");
    assert_eq!(app.view.screen, Screen::Scriptorium);
    assert_eq!((app.editor.row, app.editor.col), (29, 4));
    // The line stands a third of the way down a page of twelve rows.
    assert_eq!(app.editor.scroll, 25);
    // `n` goes on with the same word; there is only the one.
    app.handle_key(key(KeyCode::Char('n'))).unwrap();
    assert_eq!((app.editor.row, app.editor.col), (29, 4));
    // A note found by its title alone opens at the top.
    search(&mut app, "Beta");
    assert_eq!(app.vault.notes[app.view.writing].title, "Beta");
    assert_eq!(
        (app.editor.row, app.editor.col, app.editor.scroll),
        (0, 0, 0)
    );
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn the_page_scrolls_by_the_rows_long_lines_wrap_onto() {
    let path = env::temp_dir().join(format!("notrium-wrap-test-{}", std::process::id()));
    let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
    let index = app.vault.create_note("Page").unwrap();
    app.open_note(index).unwrap();
    // Ten lines of 25 cells, each set in three rows of a page 10 cells wide.
    app.editor.lines = vec!["a".repeat(25); 10];
    app.view.view_rows = 5;
    app.view.view_width = 10;
    app.handle_key(key(KeyCode::Char('G'))).unwrap();
    // The last line's first row is at the foot of the page, under the line before.
    assert_eq!(app.editor.scroll, 8);
    app.handle_key(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT))
        .unwrap();
    assert_eq!(app.editor.mode, Mode::Insert);
    assert_eq!(app.editor.col, 25);
    // The end of the line is on its third row, so the line before goes up.
    assert_eq!(app.editor.scroll, 9);
    app.handle_key(key(KeyCode::Esc)).unwrap();
    app.handle_key(key(KeyCode::Char('g'))).unwrap();
    app.handle_key(key(KeyCode::Char('g'))).unwrap();
    assert_eq!(app.editor.scroll, 0);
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
    assert_eq!(app.view.screen, Screen::Scriptorium);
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
    assert!(matches!(&app.view.overlay, Some(Overlay::Search { results, .. }) if results == &[0]));
    app.handle_key(key(KeyCode::Esc)).unwrap();
    for ch in ":delete".chars() {
        app.handle_key(key(KeyCode::Char(ch))).unwrap();
    }
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert!(matches!(
        app.view.overlay,
        Some(Overlay::DeleteConfirm { .. })
    ));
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
    assert_ne!(app.view.selected, first);
    assert_eq!(app.view.screen, Screen::Cloister);
    app.handle_key(key(KeyCode::Esc)).unwrap();
    assert_eq!(app.view.screen, Screen::Scriptorium);
    assert_eq!((app.view.selected, app.view.writing), (first, first));
    assert_eq!((app.editor.row, app.editor.col), (row, col));

    // Via the hall, `2` returns to it as well.
    app.handle_key(ctrl_g).unwrap();
    app.handle_key(key(KeyCode::Tab)).unwrap();
    app.handle_key(key(KeyCode::Char('1'))).unwrap();
    assert_eq!(app.view.screen, Screen::Vestibule);
    app.handle_key(key(KeyCode::Char('2'))).unwrap();
    assert_eq!(
        (app.view.screen, app.view.selected),
        (Screen::Scriptorium, first)
    );

    // Enter opens the note chosen in the cloister instead: these notes
    // have no links, so they stand alone and open at once.
    app.handle_key(ctrl_g).unwrap();
    app.handle_key(key(KeyCode::Tab)).unwrap();
    let chosen = app.view.selected;
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert_eq!(
        (app.view.screen, app.view.writing),
        (Screen::Scriptorium, chosen)
    );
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
    app.view.screen = Screen::Vestibule;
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
    assert!(app.view.home_on_folders);
    app.handle_key(key(KeyCode::Char('j'))).unwrap();
    assert_eq!(app.view.home_folder, 1);
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert!(!app.view.home_on_folders);
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert_eq!(app.view.screen, Screen::Scriptorium);
    assert_eq!(app.vault.notes[app.view.writing].title, "Light");

    // The unfiled folder holds only the note at the top of the vault.
    app.view.screen = Screen::Vestibule;
    app.handle_key(key(KeyCode::Tab)).unwrap();
    app.handle_key(key(KeyCode::Char('j'))).unwrap();
    app.handle_key(key(KeyCode::Tab)).unwrap();
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert_eq!(app.vault.notes[app.view.writing].title, "Loose");
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn graph_keys_walk_the_town() {
    let root = graph_test_vault();
    let mut app = App::new(Vault::open(root.clone()).unwrap(), false);
    app.handle_key(key(KeyCode::Char('g'))).unwrap();
    assert_eq!(app.view.screen, Screen::Cloister);
    assert!(
        !app.view.in_building,
        "the Graph screen opens on the town plan"
    );
    let town = app.town();
    let first = town.buildings[0].hub;
    app.view.selected = first;
    // On the plan, Tab chooses the next building, hjkl whatever stands
    // beside and HJKL the building beside; none leaves the plan.
    app.handle_key(key(KeyCode::Tab)).unwrap();
    assert_eq!(app.view.selected, town.buildings[1].hub);
    app.handle_key(key(KeyCode::BackTab)).unwrap();
    assert_eq!(app.view.selected, first);
    for (shift, buildings) in [(false, false), (true, true)] {
        app.view.selected = first;
        let (right, left) = if shift { ('L', 'H') } else { ('l', 'h') };
        let beside = town.toward(0, 1, 0, buildings);
        let beside = beside.or(town.toward(0, -1, 0, buildings));
        app.handle_key(key(KeyCode::Char(right))).unwrap();
        if town.toward(0, 1, 0, buildings).is_none() {
            app.handle_key(key(KeyCode::Char(left))).unwrap();
        }
        assert_eq!(Some(town.places[app.view.selected].building), beside);
        assert!(!app.view.in_building);
    }
    // Enter on a note that stands alone opens it at once.
    let alone = town.buildings.iter().position(|b| b.style.is_none());
    let alone = town.buildings[alone.expect("the demo has notes alone")].hub;
    app.view.selected = alone;
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert_eq!(
        (app.view.screen, app.view.writing),
        (Screen::Scriptorium, alone)
    );
    app.view.screen = Screen::Cloister;
    app.view.in_building = false;
    // Enter goes into the chosen building; up from its portal is a piece
    // above it, g and G its ends, and Esc back out to the plan.
    app.view.selected = first;
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert!(app.view.in_building);
    app.handle_key(key(KeyCode::Char('k'))).unwrap();
    assert_ne!(app.view.selected, first);
    assert_eq!(town.places[app.view.selected].building, 0);
    assert!(town.places[app.view.selected].storey > 0);
    app.handle_key(key(KeyCode::Char('G'))).unwrap();
    assert_eq!(Some(&app.view.selected), town.along(0).last());
    app.handle_key(key(KeyCode::Char('g'))).unwrap();
    assert_eq!(Some(&app.view.selected), town.along(0).first());
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert_eq!(app.view.screen, Screen::Scriptorium);
    // Back to the graph, and out of the building to the plan.
    app.view.screen = Screen::Cloister;
    app.view.in_building = true;
    app.handle_key(key(KeyCode::Esc)).unwrap();
    assert_eq!(app.view.screen, Screen::Cloister);
    assert!(!app.view.in_building);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn u_on_the_graph_switches_its_ui_and_the_vault_keeps_it() {
    use crate::graph_ui::{UiChoice, UiId};
    let root = graph_test_vault();
    let mut app = App::new(Vault::open(root.clone()).unwrap(), false);
    app.view.theme = ThemeId::MountFuji;
    app.handle_key(key(KeyCode::Char('g'))).unwrap();
    assert_eq!(app.view.ui, UiChoice::Theme);
    assert_eq!(app.graph_ui().name, "japanese");
    app.handle_key(key(KeyCode::Char('u'))).unwrap();
    assert_eq!(app.view.ui, UiChoice::Chosen(UiId::European));
    assert_eq!(app.graph_ui().name, "european");
    assert_eq!(app.view.status, "Graph ui: european");
    // Another session in the same vault opens on the vault's choice.
    let again = App::new(Vault::open(root.clone()).unwrap(), false);
    assert_eq!(again.view.ui, UiChoice::Chosen(UiId::European));
    app.handle_key(key(KeyCode::Char('u'))).unwrap();
    assert_eq!(app.view.ui, UiChoice::Chosen(UiId::Japanese));
    app.handle_key(key(KeyCode::Char('u'))).unwrap();
    assert_eq!(app.view.ui, UiChoice::Theme);
    assert_eq!(app.view.status, "Graph ui: as the theme (japanese)");
    assert!(!root.join(".notrium/ui").exists());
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
        (app.view.screen, app.view.in_building, app.view.selected),
        (Screen::Cloister, true, note)
    );
    assert!(app.view.anim.back_at.is_some() && app.view.anim.enter_at.is_none());
    // Esc comes out of it onto the plan.
    app.handle_key(key(KeyCode::Esc)).unwrap();
    assert!(!app.view.in_building && app.view.anim.leave_at.is_some());
    // `:b` does the same; a note with no links goes to its figure.
    let alone = town.buildings.iter().find(|b| b.style.is_none());
    let alone = alone.unwrap().hub;
    app.open_note(alone).unwrap();
    for ch in ":b".chars() {
        app.handle_key(key(KeyCode::Char(ch))).unwrap();
    }
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert_eq!(
        (app.view.screen, app.view.in_building, app.view.selected),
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
    assert_eq!(app.view.screen, Screen::Vestibule);
    assert_eq!(fs::read_to_string(path.join("Draft.md")).unwrap(), saved);
    assert!(!app.editor.modified);
    fs::remove_dir_all(path).unwrap();
}

fn ctrl(ch: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL)
}

fn vault_of(titles: &[&str]) -> PathBuf {
    let path = env::temp_dir().join(format!(
        "notrium-app-test-{}-{}",
        std::process::id(),
        NEXT_TEST.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&path).unwrap();
    for title in titles {
        fs::write(
            path.join(format!("{title}.md")),
            format!("  {title} line\n"),
        )
        .unwrap();
    }
    path
}

#[test]
fn home_deletes_the_chosen_note_after_asking() {
    let path = vault_of(&["Alpha", "Beta", "Gamma"]);
    let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
    let title = |app: &App, index: usize| app.vault.notes[index].title.clone();
    let gamma = (0..3).find(|&index| title(&app, index) == "Gamma").unwrap();
    app.open_note(gamma).unwrap();
    app.handle_key(ctrl('o')).unwrap();
    assert_eq!(app.view.screen, Screen::Vestibule);
    app.view.home_on_folders = false;
    let listed = app.vault.notes_in(&vault::Folder::All);
    let chosen = listed
        .iter()
        .position(|&index| title(&app, index) != "Gamma")
        .unwrap();
    app.view.home_selected = chosen;
    let doomed = path.join(format!("{}.md", title(&app, listed[chosen])));

    app.handle_key(key(KeyCode::Char('d'))).unwrap();
    assert!(matches!(
        app.view.overlay,
        Some(Overlay::DeleteConfirm { index }) if index == listed[chosen]
    ));
    // Esc keeps the note.
    app.handle_key(key(KeyCode::Esc)).unwrap();
    assert!(app.view.overlay.is_none());
    assert!(doomed.exists());

    app.handle_key(key(KeyCode::Char('d'))).unwrap();
    app.handle_key(key(KeyCode::Char('y'))).unwrap();
    assert!(!doomed.exists());
    assert_eq!(app.vault.notes.len(), 2);
    // The note being written is still the one on the page.
    assert_eq!(title(&app, app.view.writing), "Gamma");
    assert_eq!(app.editor.body(), "  Gamma line\n");
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn the_users_keys_reach_the_editor() {
    let path = vault_of(&["Alpha"]);
    let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
    let (keys, warnings) = crate::keymap::Keymap::with_user(&crate::keymap::KeyTables {
        global: [("C-w".into(), "save".into())].into(),
        insert: [("C-a".into(), "first_nonblank".into())].into(),
        ..Default::default()
    });
    assert!(warnings.is_empty(), "{warnings:?}");
    app.keys = keys;
    app.open_note(0).unwrap();
    app.handle_key(key(KeyCode::Char('A'))).unwrap();
    app.handle_key(ctrl('a')).unwrap();
    assert_eq!((app.editor.mode, app.editor.col), (Mode::Insert, 2));
    app.handle_key(key(KeyCode::Char('>'))).unwrap();
    app.handle_key(ctrl('w')).unwrap();
    assert_eq!(
        fs::read_to_string(path.join("Alpha.md")).unwrap(),
        "  >Alpha line\n"
    );
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn the_help_scrolls_as_far_as_its_end() {
    let path = vault_of(&["Alpha"]);
    let mut app = App::new(Vault::open(path.clone()).unwrap(), false);
    app.handle_key(key(KeyCode::Char('?'))).unwrap();
    assert!(matches!(app.view.overlay, Some(Overlay::Help)));
    // As the last draw found it: five rows below the bottom.
    app.view.help_hidden = 5;
    for _ in 0..7 {
        app.handle_key(key(KeyCode::Char('j'))).unwrap();
    }
    assert_eq!(app.view.help_scroll, 5);
    app.handle_key(key(KeyCode::Up)).unwrap();
    assert_eq!(app.view.help_scroll, 4);
    assert!(matches!(app.view.overlay, Some(Overlay::Help)));
    app.handle_key(key(KeyCode::Esc)).unwrap();
    assert!(app.view.overlay.is_none());
    assert_eq!(app.view.help_scroll, 0);
    fs::remove_dir_all(path).unwrap();
}
