use super::*;
use crate::vault::Vault;
use ratatui::{Terminal, backend::TestBackend};
use std::path::PathBuf;

#[test]
fn header_shows_the_vault_relative_path_of_the_note_being_edited() {
    let directory = std::env::temp_dir().join(format!("notrium-header-{}", std::process::id()));
    let root = directory.join("Picture");
    let mut app = App::new(Vault::open(root.clone()).unwrap(), false);
    // The vault name is shown even if the Editor has no note yet.
    app.view.screen = Screen::Scriptorium;
    assert_eq!(header_path(&app), PathBuf::from("Picture"));

    let first = app.vault.create_note("picturelist").unwrap();
    let nested = PathBuf::from("日本語のノート");
    std::fs::create_dir_all(root.join(&nested)).unwrap();
    let second = app
        .vault
        .create_note_in(nested.to_str().unwrap(), "写真一覧")
        .unwrap();

    let check = |app: &App, path: &Path| {
        for (width, row) in [(120, 0), (MIN_WIDTH, 1)] {
            let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
            terminal.draw(|frame| draw(frame, app)).unwrap();
            let painted = snapshot(&terminal);
            let header = painted.lines().nth(row).unwrap();
            let (_, displayed) = header.split_once("▣ ").expect("vault path in header");
            assert_eq!(displayed.trim_end(), path.to_str().unwrap(), "{painted}");
            assert!(painted.lines().next().unwrap().contains("Graph"));
        }
    };
    app.view.screen = Screen::Vestibule;
    check(&app, Path::new("Picture"));
    app.open_note(first).unwrap();
    check(&app, &Path::new("Picture").join("picturelist.md"));
    app.open_note(second).unwrap();
    // The editor's note remains the source of the path even if the Graph
    // has selected another note.
    app.view.selected = first;
    check(&app, &Path::new("Picture").join(nested).join("写真一覧.md"));
    app.view.screen = Screen::Cloister;
    check(&app, Path::new("Picture"));

    let long = Path::new("Picture")
        .join("A very long folder name")
        .join("picturelist.md");
    let shortened = truncate_path(&long.to_string_lossy(), 24);
    assert_eq!(
        shortened,
        format!("Picture{MAIN_SEPARATOR}…{MAIN_SEPARATOR}picturelist.md")
    );
    assert!(shortened.width() <= 24);
    assert_eq!(truncate_path("日本語", 3), "日…");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn theme_switch_changes_palette_and_backdrop() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let mut app = App::new(Vault::open(root).unwrap(), false);
    app.view.theme = crate::theme::ThemeId::MontSaintMichel;
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    let mont = terminal.backend().buffer().clone();
    app.view.theme = crate::theme::ThemeId::Edinburgh;
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    let edinburgh = terminal.backend().buffer().clone();
    assert_ne!(mont, edinburgh);
    assert_eq!(edinburgh[(0, 0)].bg, Color::Rgb(15, 17, 21));
    if std::env::var_os("NOTRIUM_SNAPSHOT").is_some() {
        println!("edinburgh 100x30\n{}", snapshot(&terminal));
    }
    app.view.theme = crate::theme::ThemeId::Venice;
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    let venice = terminal.backend().buffer().clone();
    assert_ne!(edinburgh, venice);
    assert_eq!(venice[(0, 0)].bg, Color::Rgb(14, 19, 22));
    app.view.theme = crate::theme::ThemeId::Dubrovnik;
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    let dubrovnik = terminal.backend().buffer().clone();
    assert_ne!(venice, dubrovnik);
    assert_eq!(dubrovnik[(0, 0)].bg, Color::Rgb(12, 18, 26));
    app.view.theme = crate::theme::ThemeId::MidnightTokyo;
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    let tokyo = terminal.backend().buffer().clone();
    assert_ne!(dubrovnik, tokyo);
    assert_eq!(tokyo[(0, 0)].bg, Color::Rgb(10, 11, 20));
    app.view.theme = crate::theme::ThemeId::MountFuji;
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    let fuji = terminal.backend().buffer().clone();
    assert_ne!(tokyo, fuji);
    assert_eq!(fuji[(0, 0)].bg, Color::Rgb(15, 17, 28));
    app.view.theme = crate::theme::ThemeId::Yozakura;
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    let yozakura = terminal.backend().buffer();
    assert_ne!(fuji, *yozakura);
    assert_eq!(yozakura[(0, 0)].bg, Color::Rgb(13, 11, 26));
}

#[test]
fn every_theme_draws_at_every_size() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let mut app = App::new(Vault::open(root).unwrap(), false);
    for theme in crate::theme::ThemeId::ALL {
        app.view.theme = theme;
        for (width, height) in [(24, 8), (43, 14), (60, 20), (100, 30), (240, 70)] {
            for screen in [Screen::Vestibule, Screen::Scriptorium, Screen::Cloister] {
                app.view.screen = screen;
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                terminal.draw(|frame| draw(frame, &app)).unwrap();
            }
            // The page with the tree of notes open beside it, and the preview.
            app.view.screen = Screen::Scriptorium;
            app.open_files();
            for preview in [false, true] {
                app.view.preview = preview;
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                terminal.draw(|frame| draw(frame, &app)).unwrap();
            }
            app.view.files.open = false;
            app.view.preview = false;
        }
    }
}

#[test]
fn scenery_fills_the_terminal_in_every_theme() {
    let root = std::env::temp_dir().join(format!("notrium-scenery-ui-{}", std::process::id()));
    let mut app = App::new(Vault::open(root.clone()).unwrap(), false);
    app.vault.create_note("Hidden note").unwrap();
    app.view.scenery = true;
    for theme in ThemeId::ALL {
        app.view.theme = theme;
        for (width, height) in [(24, 8), (43, 14), (100, 30), (200, 50)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| draw(frame, &app)).unwrap();
            let painted = terminal.backend().buffer().clone();
            assert!(
                painted
                    .content()
                    .iter()
                    .all(|cell| { cell.symbol().chars().all(|ch| !ch.is_ascii_alphanumeric()) })
            );
            assert_ne!(painted[(0, 0)].bg, painted[(0, height - 1)].bg);
            // The entire frame is the theme's panorama, with no lists,
            // navigation, or status line drawn over it.
            terminal
                .draw(|frame| {
                    let area = frame.area();
                    frame
                        .render_widget(Block::new().style(Style::new().bg(SHADOW).fg(IVORY)), area);
                    home::draw_panorama(frame, &app);
                    theme.colorize(frame.buffer_mut(), area);
                })
                .unwrap();
            assert_eq!(painted, *terminal.backend().buffer());
        }
    }
    app.view.scenery = false;
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    assert!(snapshot(&terminal).contains("Hidden note"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn home_panorama_stays_fixed_as_the_lists_grow() {
    let root = std::env::temp_dir().join(format!("notrium-fixed-panorama-{}", std::process::id()));
    let mut sparse = App::new(Vault::open(root.join("Sparse")).unwrap(), false);
    sparse.vault.create_note("One note").unwrap();
    let crowded_root = root.join("Crowded");
    let mut crowded = App::new(Vault::open(crowded_root.clone()).unwrap(), false);
    for index in 0..20 {
        let folder = format!("Folder {index}");
        std::fs::create_dir_all(crowded_root.join(&folder)).unwrap();
        crowded.vault.create_note_in(&folder, "Note").unwrap();
    }

    for theme in ThemeId::ALL {
        sparse.view.theme = theme;
        crowded.view.theme = theme;
        for (width, height) in [(43, 14), (60, 20), (100, 30), (160, 45)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            sparse.view.scenery = true;
            terminal.draw(|frame| draw(frame, &sparse)).unwrap();
            let panorama = terminal.backend().buffer().clone();
            sparse.view.scenery = false;

            for app in [&sparse, &crowded] {
                terminal.draw(|frame| draw(frame, app)).unwrap();
                let home = terminal.backend().buffer();
                let body_top = header_height(Rect::new(0, 0, width, height), app);
                // The margins and the row above the lists are unobstructed
                // at these sizes, even when the lists grow. They must show
                // the exact same cells as full-screen scenery.
                for y in body_top..height - 1 {
                    for x in [0, width - 1] {
                        assert_eq!(
                            home[(x, y)],
                            panorama[(x, y)],
                            "{theme:?} {width}x{height} at {x},{y}"
                        );
                    }
                }
                for x in 0..width {
                    assert_eq!(
                        home[(x, body_top)],
                        panorama[(x, body_top)],
                        "{theme:?} {width}x{height} at {x},{body_top}"
                    );
                }
                // The navigation and the status bar remain solid over it.
                assert!(home[(0, 0)].symbol() == " ");
                assert!(
                    snapshot(&terminal)
                        .lines()
                        .next()
                        .unwrap()
                        .contains("NOTRIUM")
                );
            }
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn fixed_panorama_keeps_the_original_home_scale() {
    let root = std::env::temp_dir().join(format!("notrium-panorama-scale-{}", std::process::id()));
    let mut app = App::new(Vault::open(root.clone()).unwrap(), false);
    app.view.theme = ThemeId::MontSaintMichel;
    app.view.scenery = true;
    for (width, height, horizon) in [(100, 30, 7), (160, 44, 11), (43, 14, 5)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let panorama = terminal.backend().buffer().clone();
        terminal
            .draw(|frame| {
                let area = frame.area();
                frame.render_widget(Block::new().style(Style::new().bg(SHADOW).fg(IVORY)), area);
                (app.view.theme.theme().panorama)(frame, area, horizon, app.view.anim.clock);
                app.view.theme.colorize(frame.buffer_mut(), area);
            })
            .unwrap();
        assert_eq!(panorama, *terminal.backend().buffer());
    }
    std::fs::remove_dir_all(root).unwrap();
}

fn snapshot(terminal: &Terminal<TestBackend>) -> String {
    let buffer = terminal.backend().buffer();
    let area = buffer.area;
    (0..area.height)
        .map(|y| {
            let mut line = String::new();
            let mut skip = 0;
            for x in 0..area.width {
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                let symbol = buffer[(x, y)].symbol();
                skip = symbol.width().saturating_sub(1);
                line.push_str(symbol);
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// With `NOTRIUM_DUMP=<dir>`, write every cell (position, colours, symbol)
/// so frames can be rendered to images for design review.
fn dump(terminal: &Terminal<TestBackend>, name: &str) {
    let Some(dir) = std::env::var_os("NOTRIUM_DUMP") else {
        return;
    };
    let hex = |color: Color| match color {
        Color::Rgb(r, g, b) => format!("{r:02x}{g:02x}{b:02x}"),
        _ => "-".into(),
    };
    let buffer = terminal.backend().buffer();
    let mut out = format!("{} {}\n", buffer.area.width, buffer.area.height);
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            let cell = &buffer[(x, y)];
            out.push_str(&format!(
                "{x}\t{y}\t{}\t{}\t{}\t{}\n",
                hex(cell.fg),
                hex(cell.bg),
                cell.modifier.bits(),
                cell.symbol()
            ));
        }
    }
    std::fs::write(PathBuf::from(dir).join(format!("{name}.cells")), out).unwrap();
}

#[test]
fn the_town_renders_as_a_plan_and_close_up_at_every_size() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let mut app = App::new(Vault::open(root).unwrap(), false);
    app.view.screen = Screen::Cloister;
    let buildings = app.town_for(3).buildings.len();
    for (width, height) in [(43, 14), (60, 18), (80, 24), (120, 30), (200, 50)] {
        for inside in [false, true] {
            app.view.in_building = inside;
            for building in 0..buildings {
                app.view.selected = app.town_for(3).buildings[building].hub;
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                terminal.draw(|frame| draw(frame, &app)).unwrap();
                let snapshot = snapshot(&terminal);
                // The chosen note's name shows: beneath its piece inside,
                // and in the Building pane's list on the plan.
                if inside && width >= 80 || width >= 120 {
                    let title = &app.vault.notes[app.view.selected].title;
                    let name = truncate(title, 15);
                    assert!(
                        snapshot.contains(name.trim_end_matches('…')),
                        "{width}x{height} {inside}\n{snapshot}"
                    );
                }
            }
        }
    }
    // An empty vault has no town to draw.
    let path = std::env::temp_dir().join(format!("notrium-empty-town-{}", std::process::id()));
    let mut empty = App::new(Vault::open(path.clone()).unwrap(), false);
    empty.view.screen = Screen::Cloister;
    for inside in [false, true] {
        empty.view.in_building = inside;
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &empty)).unwrap();
        assert!(snapshot(&terminal).contains("nothing to build with"));
    }
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn the_town_is_named_in_the_ui_of_its_theme_or_the_vault() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let mut app = App::new(Vault::open(root).unwrap(), false);
    app.view.screen = Screen::Cloister;
    app.view.in_building = true;
    let town = app.town_for(3);
    let building = &town.buildings[0];
    let style = building.style.unwrap();
    app.view.selected = building.hub;
    app.view.anim.prev_selected = building.hub;
    use crate::{
        graph_ui::{UiChoice, UiId},
        theme::ThemeId,
    };
    for (theme, choice, drawn) in [
        (ThemeId::MontSaintMichel, UiChoice::Theme, UiId::European),
        (ThemeId::Yozakura, UiChoice::Theme, UiId::Japanese),
        (
            ThemeId::MontSaintMichel,
            UiChoice::Chosen(UiId::Japanese),
            UiId::Japanese,
        ),
        (
            ThemeId::Yozakura,
            UiChoice::Chosen(UiId::European),
            UiId::European,
        ),
    ] {
        app.view.theme = theme;
        app.view.ui = choice;
        let ui = drawn.ui();
        assert_eq!(app.graph_ui().name, ui.name);
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let snapshot = snapshot(&terminal);
        // The legend names the building, and the details the hub's piece.
        let kind = format!("{} · {} notes", ui.kind_name(style), building.notes.len());
        let piece = format!("{} in", ui.part_name(crate::graph::Ornament::Portal));
        assert!(snapshot.contains(&kind), "{theme:?} {choice:?}\n{snapshot}");
        assert!(
            snapshot.contains(&piece),
            "{theme:?} {choice:?}\n{snapshot}"
        );
    }
}

/// The Graph screen's town plan and a building close up, for the demo
/// vault or the vault at `NOTRIUM_DUMP_VAULT`.
#[test]
fn dump_town_for_review() {
    if std::env::var_os("NOTRIUM_DUMP").is_none() {
        return;
    }
    let root = std::env::var_os("NOTRIUM_DUMP_VAULT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault"));
    let mut app = App::new(Vault::open(root).unwrap(), true);
    app.view.screen = Screen::Cloister;
    let town = app.town_for(3);
    let built = town.buildings.iter().filter(|b| b.style.is_some()).count();
    let last = town.buildings.len() - 1;
    for (name, building) in [("", 0), ("Far", built.max(1) - 1), ("Figure", last)] {
        app.view.selected = town.buildings[building].hub;
        app.view.anim.prev_selected = app.view.selected;
        for (width, height) in [(100, 30), (160, 40), (200, 50)] {
            for inside in [false, true] {
                if inside && town.buildings[building].style.is_none() {
                    continue;
                }
                app.view.in_building = inside;
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                terminal.draw(|frame| draw(frame, &app)).unwrap();
                let view = if inside { "Building" } else { "Plan" };
                dump(&terminal, &format!("Town{view}{name}-{width}x{height}"));
            }
        }
    }
    // Going into the first building, a frame at each stage of it.
    app.view.selected = town.buildings[0].hub;
    app.view.anim.prev_selected = app.view.selected;
    app.view.in_building = true;
    for step in [1, 3, 5, 7, 9] {
        let ago = std::time::Duration::from_millis(crate::ENTER_MS * step / 10);
        app.view.anim.enter_at = std::time::Instant::now().checked_sub(ago);
        let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        dump(&terminal, &format!("TownEnter{step}-160x40"));
    }
    // Coming out of it again; and the page of its portal, opened, going
    // back into its place.
    app.view.anim.enter_at = None;
    app.view.writing = app.view.selected;
    app.editor = crate::editor::Editor::new(&app.vault.read_body(app.view.selected).unwrap());
    for (what, inside, ms) in [
        ("Leave", false, crate::ENTER_MS),
        ("Back", true, crate::BACK_MS),
    ] {
        app.view.in_building = inside;
        for step in [2, 5, 8] {
            let ago = std::time::Duration::from_millis(ms * step / 10);
            let at = std::time::Instant::now().checked_sub(ago);
            (app.view.anim.leave_at, app.view.anim.back_at) =
                if inside { (None, at) } else { (at, None) };
            let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
            terminal.draw(|frame| draw(frame, &app)).unwrap();
            dump(&terminal, &format!("Town{what}{step}-160x40"));
        }
    }
}

#[test]
fn dump_frames_for_review() {
    if std::env::var_os("NOTRIUM_DUMP").is_none() {
        return;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let mut app = App::new(Vault::open(root).unwrap(), true);
    app.view.anim.clock = 7.4;
    if let Some(theme) = std::env::var("NOTRIUM_DUMP_THEME")
        .ok()
        .and_then(|name| crate::theme::ThemeId::parse(&name))
    {
        app.view.theme = theme;
    }
    let centre = app
        .vault
        .notes
        .iter()
        .position(|note| note.title == "Cloisters")
        .unwrap();
    app.editor = crate::editor::Editor::new(&app.vault.read_body(centre).unwrap());
    for (width, height) in [(43, 14), (100, 30), (140, 40), (180, 44)] {
        for screen in [Screen::Vestibule, Screen::Scriptorium, Screen::Cloister] {
            app.view.screen = screen;
            app.view.selected = centre;
            app.view.writing = centre;
            app.view.anim.prev_selected = centre;
            app.view.preview = width >= 140;
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| draw(frame, &app)).unwrap();
            dump(&terminal, &format!("{screen:?}-{width}x{height}"));
        }
    }
    // A short note, so the bay behind the page shows whole, through a
    // few moments of the boat's stroke.
    app.view.screen = Screen::Scriptorium;
    app.view.preview = false;
    app.editor = crate::editor::Editor::new("# Tide\n\nThe bay at dusk.");
    for clock in [7.4, 9.0, 10.2, 60.0] {
        app.view.anim.clock = clock;
        for (width, height) in [(100, 30), (180, 44)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| draw(frame, &app)).unwrap();
            dump(&terminal, &format!("Bay{clock}-{width}x{height}"));
        }
    }
    app.view.anim.clock = 7.4;
    app.editor = crate::editor::Editor::new(&app.vault.read_body(centre).unwrap());
    app.view.selected = centre;
    app.view.preview = true;
    let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    dump(&terminal, "Preview-160x40");
    // A page with every kind of block, to see how the preview sets them.
    let saved = app.editor.lines.clone();
    app.editor = crate::editor::Editor::new(
        "# Notes on Light\n\nLight in a Gothic church is a building material: the walls are thinned so that glass can carry the weight of colour, and the [[Pointed Arches|pointed arch]] lets the vault rise. Count them with `bays * 2` as you go.\n\n## Three ideas\n\n- Repetition gives the eye a place to rest, even when the list item runs long enough to wrap.\n  - A nested point.\n- [ ] Draw the clerestory\n- [x] Measure the nave\n\n> The light is not on the wall; the wall is in the light.\n\n### 日本語\n\n光は壁を照らすのではなく、壁が光の中にある。ゴシックの聖堂では、石は光を運ぶための骨組みになった。\n\n| Style | Arch | Bays |\n|-------|:----:|-----:|\n| Gothic | pointed | 7 |\n| Romanesque | round | 5 |\n| Baroque | mixed | 3 |\n\n> [!NOTE]\n> Vaults push outward; buttresses push back.\n\n> [!WARNING]\n> Never remove the centring before the keystone is set.\n\nThe thrust grows as $T = \\frac{wL^2}{8h}$ for a span $L$ and rise $h$.\n\n$$\nT = \\frac{w L^2}{8 h}, \\quad \\sum_{i=1}^{n} F_i = 0\n$$\n\n$$\nA = \\begin{pmatrix} \\cos\\theta & -\\sin\\theta \\\\ \\sin\\theta & \\cos\\theta \\end{pmatrix}\n$$\n\n---\n\n```rust\nfn nave(bays: u32) -> u32 { bays * 2 }\n```\n",
    );
    let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    dump(&terminal, "PreviewRich-160x40");
    // Further down, the alerts, the math and the code.
    app.editor.scroll = app.editor.lines.len().saturating_sub(22);
    app.editor.row = app.editor.lines.len() - 3;
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    dump(&terminal, "PreviewLower-160x40");
    app.editor.scroll = 0;
    app.editor.row = 0;
    app.editor = crate::editor::Editor::new(&saved.join("\n"));
    app.view.preview = false;
    app.editor.mode = crate::editor::Mode::Insert;
    app.editor.row = 2;
    app.editor.col = 20;
    let now = Instant::now();
    for (i, col) in (14..20).enumerate() {
        app.view.anim.ink.push((
            2,
            col,
            now - std::time::Duration::from_millis(100 * (6 - i as u64)),
        ));
    }
    app.editor.modified = true;
    app.view.last_edit = Some(now - std::time::Duration::from_millis(300));
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    dump(&terminal, "Insert-100x30");
    app.editor.mode = crate::editor::Mode::Normal;
    app.editor.modified = false;
    for (name, overlay) in [
        (
            "Search",
            crate::Overlay::Search {
                query: "cloister".into(),
                results: app.vault.search("cloister"),
                selected: 0,
            },
        ),
        ("Help", crate::Overlay::Help),
        ("Delete", crate::Overlay::DeleteConfirm { index: 0 }),
        (
            "New",
            crate::Overlay::NewNote {
                title: "Light".into(),
            },
        ),
    ] {
        app.view.overlay = Some(overlay);
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        dump(&terminal, &format!("Overlay{name}-100x30"));
    }
}

#[test]
fn all_three_screens_render_at_the_minimum_and_typical_sizes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let mut app = App::new(Vault::open(root).unwrap(), false);
    for (width, height) in [(43, 14), (80, 24), (105, 30), (160, 45)] {
        for preview in [false, true] {
            app.view.preview = preview;
            for screen in [Screen::Vestibule, Screen::Scriptorium, Screen::Cloister] {
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                app.view.screen = screen;
                terminal.draw(|frame| draw(frame, &app)).unwrap();
                let snapshot = snapshot(&terminal);
                assert!(snapshot.contains("NOTRIUM"), "{snapshot}");
                if std::env::var_os("NOTRIUM_SNAPSHOT").is_some() && !preview {
                    println!("{screen:?} {width}x{height}\n{snapshot}\n");
                }
            }
        }
    }
}

#[test]
fn scriptorium_holds_together_at_every_width() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let mut app = App::new(Vault::open(root).unwrap(), false);
    app.view.screen = Screen::Scriptorium;
    app.view.selected = app
        .vault
        .notes
        .iter()
        .position(|note| note.title == "Cloisters")
        .unwrap();
    app.view.writing = app.view.selected;
    app.editor = crate::editor::Editor::new(&app.vault.read_body(app.view.selected).unwrap());
    for width in MIN_WIDTH..=200 {
        for height in [MIN_HEIGHT, 17, 18, 30] {
            for preview in [false, true] {
                app.view.preview = preview;
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                terminal.draw(|frame| draw(frame, &app)).unwrap();
                let snapshot = snapshot(&terminal);
                // The page's name is set into the cornice above it.
                let header = header_height(Rect::new(0, 0, width, height), &app);
                let body = height - header - 1;
                let cornice = snapshot
                    .lines()
                    .nth(usize::from(header + u16::from(body >= 18)))
                    .unwrap();
                assert!(
                    cornice.contains("Cloisters"),
                    "{width}x{height}\n{snapshot}"
                );
            }
        }
    }
}

#[test]
fn overlays_render_over_every_screen() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let mut app = App::new(Vault::open(root).unwrap(), false);
    for (width, height) in [(43, 14), (100, 30)] {
        for overlay in [
            crate::Overlay::Search {
                query: "cloister".into(),
                results: app.vault.search("cloister"),
                selected: 0,
            },
            crate::Overlay::NewNote {
                title: "新しい頁".into(),
            },
            crate::Overlay::DeleteConfirm { index: 0 },
            crate::Overlay::Help,
        ] {
            app.view.overlay = Some(overlay);
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| draw(frame, &app)).unwrap();
            if std::env::var_os("NOTRIUM_SNAPSHOT").is_some() && width == 100 {
                println!("{}\n", snapshot(&terminal));
            }
        }
    }
}

#[test]
fn animations_render_mid_flight() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let mut app = App::new(Vault::open(root).unwrap(), true);
    let now = Instant::now();
    app.view.anim.screen_at = Some(now);
    app.view.anim.select_at = Some(now);
    app.view.anim.prev_selected = 1;
    app.view.anim.saved_at = Some(now);
    app.view.anim.clock = 12.3;
    for screen in [Screen::Vestibule, Screen::Scriptorium, Screen::Cloister] {
        app.view.screen = screen;
        let mut terminal = Terminal::new(TestBackend::new(90, 28)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
    }
}

#[test]
fn a_long_line_wraps_onto_the_rows_below() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let mut app = App::new(Vault::open(root).unwrap(), false);
    app.view.screen = Screen::Scriptorium;
    app.editor.lines[0] = format!("{}終", "a".repeat(50));
    app.editor.col = 50;

    let mut terminal = Terminal::new(TestBackend::new(43, 14)).unwrap();
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    let end = terminal.backend().cursor_position();
    assert_eq!(terminal.backend().buffer()[end].symbol(), "終");

    app.editor.col = 0;
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    let start = terminal.backend().cursor_position();
    assert_eq!(terminal.backend().buffer()[start].symbol(), "a");
    // The line goes on below where it began, and none of it is cut off.
    assert!(end.y > start.y);
    let buffer = terminal.backend().buffer();
    let shown = (start.y..=end.y)
        .flat_map(|y| (0..buffer.area.width).map(move |x| (x, y)))
        .filter(|&cell| buffer[cell].symbol() == "a")
        .count();
    assert_eq!(shown, 50);
}

#[test]
fn the_preview_follows_the_cursor_to_the_end_of_a_note() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let mut app = App::new(Vault::open(root).unwrap(), false);
    app.view.screen = Screen::Scriptorium;
    app.view.preview = true;
    // Headings are set with room around them, so the preview of this note
    // runs longer than its source.
    let mut text = String::from("# Field notes\n");
    for i in 1..=12 {
        text += &format!("\n## Section {i}\nParagraph {i} about the harbour.\n");
    }
    text += "\nThe last line";
    app.editor = crate::editor::Editor::new(&text);
    app.editor.row = app.editor.lines.len() - 1;

    let mut terminal = Terminal::new(TestBackend::new(140, 30)).unwrap();
    terminal.draw(|frame| draw(frame, &app)).unwrap();
    let buffer = terminal.backend().buffer();
    let shown = (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .map(|row| row.matches("The last line").count())
        .sum::<usize>();
    // Once on the page, and once in the preview beside it.
    assert_eq!(shown, 2);
}

#[test]
fn the_hints_and_the_help_show_the_users_keys() {
    let root = std::env::temp_dir().join(format!("notrium-keys-test-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("Tide.md"), "# Tide\n").unwrap();
    let mut app = App::new(Vault::open(root.clone()).unwrap(), false);
    app.view.screen = Screen::Scriptorium;
    let (keys, _) = crate::keymap::Keymap::with_user(&crate::keymap::KeyTables {
        global: [("C-w".into(), "save".into()), ("C-s".into(), "none".into())].into(),
        ..Default::default()
    });
    app.keys = keys;
    let screen = |app: &App| {
        let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let page = screen(&app);
    assert!(page.contains("^W save"), "{page}");
    assert!(!page.contains("^S save"));
    app.view.overlay = Some(crate::Overlay::Help);
    let help = screen(&app);
    assert!(help.contains("^W ^P ^G"), "{help}");
    assert!(help.contains("Your own keys"), "{help}");
    std::fs::remove_dir_all(root).unwrap();
}
