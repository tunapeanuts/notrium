//! Rendering. Each screen draws a still frame with Ratatui widgets; `fx` then
//! animates the frame (transitions, glows) from the timestamps in `App::anim`.

mod bay;
mod braille;
mod cloister;
mod edinburgh;
mod facade;
mod home;
pub(crate) mod markdown;
mod math;
mod ornament;
mod overlay;
mod plan;
mod venice;
pub(crate) mod write;

use std::{
    path::Path,
    rc::Rc,
    time::{Instant, SystemTime},
};

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Paragraph, Tabs},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::{
    AUTOSAVE_MS, App, MODE_MS, SAVE_MS, SCREEN_MS, Screen,
    editor::Mode,
    fx,
    theme::{
        GOLD, GRANITE, IVORY, MORTAR, NAVE, RUBRIC, SAND, SEA, SHADOW, SLATE, TAWNY, ThemeId,
        ease_in_out, ease_out_cubic, mix,
    },
};

pub const MIN_WIDTH: u16 = 43;
pub const MIN_HEIGHT: u16 = 14;

const TABS: [&str; 3] = ["Home", "Editor", "Graph"];

/// Facts about the vault that several panes need, computed once per frame.
pub struct Scene {
    pub links: Rc<Vec<(usize, usize)>>,
}

/// Geometry needed by input after a frame has been drawn.
#[derive(Default)]
pub(crate) struct ViewMetrics {
    pub editor_rows: Option<usize>,
    pub graph_storeys: Option<usize>,
}

impl Scene {
    fn new(app: &App) -> Self {
        Self {
            links: app.graph_links(),
        }
    }
}

#[cfg(test)]
pub fn draw(frame: &mut Frame, app: &App) {
    let _ = draw_with_metrics(frame, app);
}

pub(crate) fn draw_with_metrics(frame: &mut Frame, app: &App) -> ViewMetrics {
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().bg(SHADOW).fg(IVORY)), area);
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        draw_small(frame, area, app.theme);
        app.theme.colorize(frame.buffer_mut(), area);
        return ViewMetrics::default();
    }
    let [header, body, status] = area.layout(&Layout::vertical([
        Constraint::Length(header_height(area)),
        Constraint::Min(4),
        Constraint::Length(1),
    ]));
    let scene = Scene::new(app);
    draw_header(frame, header, app);
    let metrics = match app.screen {
        Screen::Vestibule => {
            home::draw(frame, body, app, &scene);
            ViewMetrics::default()
        }
        Screen::Scriptorium => ViewMetrics {
            editor_rows: Some(write::draw(frame, body, app)),
            graph_storeys: None,
        },
        Screen::Cloister => ViewMetrics {
            editor_rows: None,
            graph_storeys: Some(cloister::draw(frame, body, app, &scene)),
        },
    };
    let entering = app.progress(app.anim.screen_at, SCREEN_MS);
    if entering < 1.0 {
        fx::reveal(frame.buffer_mut(), body, ease_out_cubic(entering));
    }
    draw_status(frame, status, app, &scene);
    if let Some(overlay) = &app.overlay {
        overlay::draw(frame, area, app, overlay);
    }
    app.theme.colorize(frame.buffer_mut(), area);
    metrics
}

/// Mont-Saint-Michel in Braille dots, one character tall so it stands on the
/// header's rule without crossing it: the spire on the abbey church, the
/// village climbing the gentle slope on the left, the sheer walls of the
/// Merveille on the right, and the shore beneath.
const MONT: [&str; 4] = [
    "........#...",
    ".......###..",
    "....#######.",
    "############",
];

/// Edinburgh Castle the same way: the flag over the palace, its turrets
/// and walls, and the crag beneath.
const CASTLE: [&str; 4] = [
    "......#.....",
    "..#.#####.#.",
    ".##########.",
    "############",
];

/// The Salute the same way: the lantern on its great dome, and the lesser
/// dome with a bell tower on the right.
const DOME: [&str; 4] = [
    "....#.......",
    "...###...#..",
    "..#####.###.",
    "############",
];

/// The theme's mark as one row of Braille cells.
pub fn mark(theme: ThemeId) -> String {
    let rows = match theme {
        ThemeId::Stone => MONT,
        ThemeId::Edinburgh => CASTLE,
        ThemeId::Venice => DOME,
    };
    // Dot bits of a Braille cell, by (column, row) within the cell.
    const BITS: [[u32; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];
    (0..rows[0].len() / 2)
        .map(|cell| {
            let mut bits = 0;
            for (dx, column) in BITS.iter().enumerate() {
                for (dy, bit) in column.iter().enumerate() {
                    if rows[dy].as_bytes()[cell * 2 + dx] == b'#' {
                        bits |= bit;
                    }
                }
            }
            char::from_u32(0x2800 + bits).unwrap_or(' ')
        })
        .collect()
}

/// The mark coloured like the Mount on the home screen at dusk: the walls
/// lit from the left in warm stone, the far side of the spire falling into
/// blue-grey shade. It holds still: no light passes over it.
fn mark_spans(theme: ThemeId) -> Vec<Span<'static>> {
    let lit = mix(mix(SAND, GOLD, 0.3), IVORY, 0.3);
    let shade = mix(mix(SLATE, GRANITE, 0.35), IVORY, 0.05);
    let cells: Vec<char> = mark(theme).chars().collect();
    let last = cells.len().saturating_sub(1).max(1) as f32;
    cells
        .into_iter()
        .enumerate()
        .map(|(i, cell)| {
            let t = (i as f32 / last).powf(1.6);
            Span::styled(cell.to_string(), Style::new().fg(mix(lit, shade, t)))
        })
        .collect()
}

pub fn mark_line(theme: ThemeId) -> Line<'static> {
    Line::from(mark_spans(theme))
}

/// The mount and the name in bold capitals, set close. The name is
/// coloured like the evening sky over the bay on the home screen: the
/// blue-grey overhead on the left, warming to the rose of the horizon on the
/// right. It holds still.
fn brand_line(theme: ThemeId) -> Line<'static> {
    let mut spans = mark_spans(theme);
    spans.push(Span::raw(" "));
    let sky = mix(mix(SLATE, SEA, 0.3), IVORY, 0.42);
    let glow = mix(mix(TAWNY, RUBRIC, 0.45), IVORY, 0.12);
    let name = "NOTRIUM";
    let last = (name.len() - 1) as f32;
    for (i, letter) in name.chars().enumerate() {
        let color = mix(sky, glow, i as f32 / last);
        spans.push(Span::styled(
            letter.to_string(),
            Style::new().fg(color).bold(),
        ));
    }
    Line::from(spans)
}

/// One row for the wordmark and tabs, one for the rule.
fn header_height(_area: Rect) -> u16 {
    2
}

fn draw_small(frame: &mut Frame, area: Rect, theme: ThemeId) {
    let text = vec![
        brand_line(theme),
        Line::default(),
        Line::from(format!("Enlarge to {MIN_WIDTH} × {MIN_HEIGHT}").fg(GRANITE)),
    ];
    let height = (text.len() as u16).min(area.height);
    frame.render_widget(
        Paragraph::new(text).centered(),
        area.centered_vertically(Constraint::Length(height)),
    );
}

fn screen_index(screen: Screen) -> usize {
    match screen {
        Screen::Vestibule => 0,
        Screen::Scriptorium => 1,
        Screen::Cloister => 2,
    }
}

/// Brand, tabs with a sliding underline, and the vault name.
fn draw_header(frame: &mut Frame, area: Rect, app: &App) {
    let [top, rule] = area.layout(&Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(1),
    ]));
    let brand = brand_line(app.theme);
    let brand_width = brand.width() as u16 + 3;
    frame.render_widget(
        brand,
        Rect::new(top.x + 1, top.y, brand_width.saturating_sub(2), 1),
    );

    let vault_name = app
        .vault
        .root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| app.vault.root.to_string_lossy().into_owned());
    let place = Line::from(vec![
        Span::styled("▣ ", Style::new().fg(MORTAR)),
        Span::styled(vault_name, Style::new().fg(GRANITE)),
        Span::raw(" "),
    ]);
    let titles = TABS;
    let tabs_width = titles
        .iter()
        .map(|title| title.width() as u16 + 3)
        .sum::<u16>();
    let place_width = if (place.width() as u16) + brand_width + tabs_width <= top.width {
        place.width() as u16
    } else {
        0
    };
    let [_, tabs_area, _, place_area] = top.layout(&Layout::horizontal([
        Constraint::Length(brand_width),
        Constraint::Length(tabs_width),
        Constraint::Min(0),
        Constraint::Length(place_width),
    ]));
    let selected = screen_index(app.screen);
    frame.render_widget(
        Tabs::new(titles.iter().map(|title| Line::from(*title)))
            .select(selected)
            .style(Style::new().fg(GRANITE))
            .highlight_style(Style::new().fg(IVORY).bold())
            .divider(Span::styled("·", Style::new().fg(MORTAR)))
            .padding(" ", " "),
        tabs_area,
    );
    frame.render_widget(place.right_aligned(), place_area);

    // Hairline with a lit segment that glides under the active tab.
    let positions: Vec<(f32, f32)> = {
        let mut x = f32::from(tabs_area.x);
        titles
            .iter()
            .map(|title| {
                let start = x + 1.0;
                let width = title.width() as f32;
                x += width + 3.0;
                (start, width)
            })
            .collect()
    };
    let from = positions[screen_index(app.anim.prev_screen)];
    let to = positions[selected];
    let t = ease_in_out(app.progress(app.anim.screen_at, SCREEN_MS));
    let start = from.0 + (to.0 - from.0) * t;
    let width = from.1 + (to.1 - from.1) * t;
    let buf = frame.buffer_mut();
    for x in rule.left()..rule.right() {
        let fx = f32::from(x) + 0.5;
        let lit = fx > start && fx < start + width;
        let edge = 1.0 - ((fx - (start + width / 2.0)).abs() / (width / 2.0 + 6.0)).min(1.0);
        let (symbol, color) = if lit {
            ("━", TAWNY)
        } else {
            ("─", mix(Color::Rgb(36, 34, 32), MORTAR, edge))
        };
        buf[(x, rule.y)].set_symbol(symbol).set_fg(color);
    }
}

pub fn mode_color(mode: Mode) -> Color {
    match mode {
        Mode::Normal => TAWNY,
        Mode::Insert => SEA,
        Mode::Visual => SLATE,
        Mode::Command => SAND,
    }
}

/// The current mode colour, blended from the previous one while it changes.
pub fn live_mode_color(app: &App) -> Color {
    let t = ease_in_out(app.progress(app.anim.mode_at, MODE_MS));
    mix(
        mode_color(app.anim.prev_mode),
        mode_color(app.editor.mode),
        t,
    )
}

fn draw_status(frame: &mut Frame, area: Rect, app: &App, scene: &Scene) {
    frame.render_widget(Block::new().style(Style::new().bg(NAVE)), area);
    let writing = app.screen == Screen::Scriptorium;
    let (label, pill) = match app.screen {
        Screen::Scriptorium => (
            match app.editor.mode {
                Mode::Normal => "NORMAL",
                Mode::Insert => "INSERT",
                Mode::Visual => "VISUAL",
                Mode::Command => "COMMAND",
            },
            live_mode_color(app),
        ),
        Screen::Vestibule => ("HOME", GRANITE),
        Screen::Cloister => ("GRAPH", GRANITE),
    };
    // A small stone plaque with its word cut in spaced capitals.
    let mut left = vec![
        Span::styled("▐", Style::new().fg(pill).bg(NAVE)),
        Span::styled(
            format!(" {} ", spaced(label)),
            Style::new().fg(SHADOW).bg(pill).bold(),
        ),
        Span::styled("▌ ", Style::new().fg(pill).bg(NAVE)),
    ];

    let mut right = Vec::new();
    if writing && !app.vault.notes.is_empty() {
        if app.editor.modified {
            if let Some(edited) = app.last_edit {
                let t = (edited.elapsed().as_millis() as f32 / AUTOSAVE_MS as f32).min(1.0);
                let filled = (t * 5.0).round() as usize;
                right.push(Span::styled(
                    format!("{}{}", "▰".repeat(filled), "▱".repeat(5 - filled)),
                    Style::new().fg(TAWNY),
                ));
                right.push(Span::styled(" saving  ", Style::new().fg(GRANITE)));
            } else {
                right.push(Span::styled("● unsaved  ", Style::new().fg(TAWNY)));
            }
        } else {
            let fresh = 1.0 - app.progress(app.anim.saved_at, SAVE_MS * 2);
            right.push(Span::styled(
                "✓ saved  ",
                Style::new().fg(mix(GRANITE, SEA, fresh.max(0.35))),
            ));
        }
        right.push(Span::styled(
            format!("{}:{} ", app.editor.row + 1, app.editor.col + 1),
            Style::new().fg(GRANITE),
        ));
    } else {
        let links = scene.links.len();
        right.push(Span::styled(
            format!("{} notes · {} links ", app.vault.notes.len(), links),
            Style::new().fg(GRANITE),
        ));
    }
    let now = Instant::now();
    if writing && app.editor.mode == Mode::Command {
        left.push(Span::styled(
            app.editor.command_text().to_string(),
            Style::new().fg(IVORY).bold(),
        ));
        left.push(Span::styled("▏", Style::new().fg(TAWNY)));
    } else if let Some(until) = app.status_until.filter(|until| *until > now) {
        let remaining = (until - now).as_secs_f32() / 2.0;
        left.push(Span::styled(
            "✦ ",
            Style::new().fg(mix(GRANITE, TAWNY, remaining)),
        ));
        left.push(Span::styled(
            short_status(&app.status),
            Style::new().fg(mix(GRANITE, IVORY, remaining.min(1.0))),
        ));
    } else {
        let hints: &[(&str, &str)] = match (app.screen, area.width < 70) {
            (Screen::Vestibule, true) => &[("n", "new"), ("Tab", "folders"), ("?", "help")],
            (Screen::Vestibule, false) => &[
                ("n", "new"),
                ("/", "search"),
                ("j/k", "choose"),
                ("h/l", "folders · notes"),
                ("↵", "open"),
                ("g", "graph"),
                ("?", "help"),
            ],
            (Screen::Scriptorium, true) => &[("i", "write"), (":q", "home"), ("?", "help")],
            (Screen::Scriptorium, false) => &[
                ("i", "write"),
                ("^S", "save"),
                ("^P", "preview"),
                ("^G", "graph"),
                ("^B", "building"),
                (":q", "home"),
                ("?", "help"),
            ],
            (Screen::Cloister, true) if app.in_building => &[("hjkl", "move"), ("Esc", "plan")],
            (Screen::Cloister, false) if app.in_building => &[
                ("h j k l", "move"),
                ("↵", "open"),
                ("Esc", "town plan"),
                ("Tab", "next building"),
                ("2", "editor"),
                ("?", "help"),
            ],
            (Screen::Cloister, true) => &[("hjkl", "choose"), ("↵", "enter")],
            (Screen::Cloister, false) => &[
                ("h j k l", "choose"),
                ("H J K L", "buildings only"),
                ("↵", "enter / open"),
                ("Tab", "next"),
                ("2", "back to editor"),
                ("1", "home"),
                ("?", "help"),
            ],
        };
        // Only as many hints as fit beside the right-hand readout.
        let room = usize::from(area.width).saturating_sub(
            Line::from(right.clone()).width() + Line::from(left.clone()).width() + 1,
        );
        let mut used = 0;
        let mut fitted = Vec::new();
        for hint in hints {
            let width = hint.0.width() + hint.1.width() + 3;
            if used + width > room {
                break;
            }
            used += width;
            fitted.push(*hint);
        }
        left.extend(
            chips(&fitted)
                .into_iter()
                .map(|span| Span::styled(span.content.into_owned(), span.style)),
        );
    }

    let right = Line::from(right);
    let right_width = (right.width() as u16).min(area.width / 2);
    let [left_area, right_area] = area.layout(&Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(right_width),
    ]));
    frame.render_widget(Line::from(left), left_area);
    frame.render_widget(right.right_aligned(), right_area);

    // A short gold light runs along the bar when a note is saved.
    let saved = app.progress(app.anim.saved_at, SAVE_MS);
    if saved < 1.0 {
        fx::sweep(
            frame.buffer_mut(),
            area,
            ease_out_cubic(saved) * 1.2 - 0.1,
            GOLD,
            1.0 - saved * 0.5,
        );
    }
}

/// Key hints: the key lit, its meaning quiet.
pub fn chips<'a>(hints: &[(&'a str, &'a str)]) -> Vec<Span<'a>> {
    let mut spans = Vec::new();
    for (i, (key, label)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ", Style::new()));
        }
        spans.push(Span::styled(*key, Style::new().fg(TAWNY).bold()));
        spans.push(Span::styled(format!(" {label}"), Style::new().fg(GRANITE)));
    }
    spans
}

/// Capitals cut with a space between letters, as in an inscription.
pub fn spaced(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for (i, ch) in text.chars().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.extend(ch.to_uppercase());
    }
    out
}

/// A rounded pane with its name set into the top border.
pub fn pane<'a>(title: &'a str, glyph: &'a str, accent: Color) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(MORTAR))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(glyph, Style::new().fg(accent)),
            Span::raw(" "),
            Span::styled(title, Style::new().fg(IVORY).add_modifier(Modifier::BOLD)),
            Span::raw(" "),
        ]))
        .style(Style::new().bg(NAVE))
}

pub fn display_width(ch: char) -> usize {
    if ch == '\t' {
        4
    } else {
        UnicodeWidthChar::width(ch).unwrap_or(0)
    }
}

/// Shorten to `max` terminal cells, ending with an ellipsis when cut.
pub fn truncate(value: &str, max: usize) -> String {
    if value.width() <= max {
        return value.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut width = 0;
    for ch in value.chars() {
        let w = display_width(ch);
        if width + w + 1 > max {
            break;
        }
        out.push(ch);
        width += w;
    }
    out.push('…');
    out
}

pub fn relative_time(when: Option<SystemTime>) -> String {
    let Some(seconds) = when
        .and_then(|when| SystemTime::now().duration_since(when).ok())
        .map(|age| age.as_secs())
    else {
        return String::new();
    };
    match seconds {
        0..60 => "now".into(),
        60..3600 => format!("{}m", seconds / 60),
        3600..86_400 => format!("{}h", seconds / 3600),
        86_400..2_592_000 => format!("{}d", seconds / 86_400),
        _ => format!("{}mo", seconds / 2_592_000),
    }
}

fn short_status(status: &str) -> String {
    for prefix in ["Opened ", "Saved "] {
        if let Some(path) = status.strip_prefix(prefix) {
            let name = Path::new(path)
                .file_stem()
                .map(|name| name.to_string_lossy())
                .unwrap_or_else(|| path.into());
            return format!("{prefix}{name}");
        }
    }
    status.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::Vault;
    use ratatui::{Terminal, backend::TestBackend};
    use std::path::PathBuf;

    #[test]
    fn theme_switch_changes_palette_and_backdrop() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
        let mut app = App::new(Vault::open(root).unwrap(), false);
        app.theme = crate::theme::ThemeId::Stone;
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let stone = terminal.backend().buffer().clone();
        app.theme = crate::theme::ThemeId::Edinburgh;
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let edinburgh = terminal.backend().buffer().clone();
        assert_ne!(stone, edinburgh);
        assert_eq!(edinburgh[(0, 0)].bg, Color::Rgb(15, 17, 21));
        if std::env::var_os("NOTRIUM_SNAPSHOT").is_some() {
            println!("edinburgh 100x30\n{}", snapshot(&terminal));
        }
        app.theme = crate::theme::ThemeId::Venice;
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let venice = terminal.backend().buffer();
        assert_ne!(edinburgh, *venice);
        assert_eq!(venice[(0, 0)].bg, Color::Rgb(14, 19, 22));
    }

    #[test]
    fn every_theme_draws_at_every_size() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
        let mut app = App::new(Vault::open(root).unwrap(), false);
        let mut theme = crate::theme::ThemeId::Stone;
        for _ in 0..3 {
            app.theme = theme;
            for (width, height) in [(24, 8), (43, 14), (60, 20), (100, 30), (240, 70)] {
                for screen in [Screen::Vestibule, Screen::Scriptorium, Screen::Cloister] {
                    app.screen = screen;
                    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                    terminal.draw(|frame| draw(frame, &app)).unwrap();
                }
            }
            theme = theme.next();
        }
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
        app.screen = Screen::Cloister;
        let buildings = app.town_for(3).buildings.len();
        for (width, height) in [(43, 14), (60, 18), (80, 24), (120, 30), (200, 50)] {
            for inside in [false, true] {
                app.in_building = inside;
                for building in 0..buildings {
                    app.selected = app.town_for(3).buildings[building].hub;
                    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                    terminal.draw(|frame| draw(frame, &app)).unwrap();
                    let snapshot = snapshot(&terminal);
                    // The chosen note's name shows: beneath its piece inside,
                    // and in the Building pane's list on the plan.
                    if inside && width >= 80 || width >= 120 {
                        let title = &app.vault.notes[app.selected].title;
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
        empty.screen = Screen::Cloister;
        for inside in [false, true] {
            empty.in_building = inside;
            let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
            terminal.draw(|frame| draw(frame, &empty)).unwrap();
            assert!(snapshot(&terminal).contains("nothing to build with"));
        }
        std::fs::remove_dir_all(path).unwrap();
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
        app.screen = Screen::Cloister;
        let town = app.town_for(3);
        let built = town.buildings.iter().filter(|b| b.style.is_some()).count();
        let last = town.buildings.len() - 1;
        for (name, building) in [("", 0), ("Far", built.max(1) - 1), ("Figure", last)] {
            app.selected = town.buildings[building].hub;
            app.anim.prev_selected = app.selected;
            for (width, height) in [(100, 30), (160, 40), (200, 50)] {
                for inside in [false, true] {
                    if inside && town.buildings[building].style.is_none() {
                        continue;
                    }
                    app.in_building = inside;
                    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                    terminal.draw(|frame| draw(frame, &app)).unwrap();
                    let view = if inside { "Building" } else { "Plan" };
                    dump(&terminal, &format!("Town{view}{name}-{width}x{height}"));
                }
            }
        }
        // Going into the first building, a frame at each stage of it.
        app.selected = town.buildings[0].hub;
        app.anim.prev_selected = app.selected;
        app.in_building = true;
        for step in [1, 3, 5, 7, 9] {
            let ago = std::time::Duration::from_millis(crate::ENTER_MS * step / 10);
            app.anim.enter_at = std::time::Instant::now().checked_sub(ago);
            let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
            terminal.draw(|frame| draw(frame, &app)).unwrap();
            dump(&terminal, &format!("TownEnter{step}-160x40"));
        }
        // Coming out of it again; and the page of its portal, opened, going
        // back into its place.
        app.anim.enter_at = None;
        app.writing = app.selected;
        app.editor = crate::editor::Editor::new(&app.vault.read_body(app.selected).unwrap());
        for (what, inside, ms) in [
            ("Leave", false, crate::ENTER_MS),
            ("Back", true, crate::BACK_MS),
        ] {
            app.in_building = inside;
            for step in [2, 5, 8] {
                let ago = std::time::Duration::from_millis(ms * step / 10);
                let at = std::time::Instant::now().checked_sub(ago);
                (app.anim.leave_at, app.anim.back_at) =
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
        app.anim.clock = 7.4;
        if let Some(theme) = std::env::var("NOTRIUM_DUMP_THEME")
            .ok()
            .and_then(|name| crate::theme::ThemeId::parse(&name))
        {
            app.theme = theme;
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
                app.screen = screen;
                app.selected = centre;
                app.writing = centre;
                app.anim.prev_selected = centre;
                app.preview = width >= 140;
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                terminal.draw(|frame| draw(frame, &app)).unwrap();
                dump(&terminal, &format!("{screen:?}-{width}x{height}"));
            }
        }
        // A short note, so the bay behind the page shows whole, through a
        // few moments of the boat's stroke.
        app.screen = Screen::Scriptorium;
        app.preview = false;
        app.editor = crate::editor::Editor::new("# Tide\n\nThe bay at dusk.");
        for clock in [7.4, 9.0, 10.2, 60.0] {
            app.anim.clock = clock;
            for (width, height) in [(100, 30), (180, 44)] {
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                terminal.draw(|frame| draw(frame, &app)).unwrap();
                dump(&terminal, &format!("Bay{clock}-{width}x{height}"));
            }
        }
        app.anim.clock = 7.4;
        app.editor = crate::editor::Editor::new(&app.vault.read_body(centre).unwrap());
        app.selected = centre;
        app.preview = true;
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
        app.preview = false;
        app.editor.mode = crate::editor::Mode::Insert;
        app.editor.row = 2;
        app.editor.col = 20;
        let now = Instant::now();
        for (i, col) in (14..20).enumerate() {
            app.anim.ink.push((
                2,
                col,
                now - std::time::Duration::from_millis(100 * (6 - i as u64)),
            ));
        }
        app.editor.modified = true;
        app.last_edit = Some(now - std::time::Duration::from_millis(300));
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
            ("Delete", crate::Overlay::DeleteConfirm),
            (
                "New",
                crate::Overlay::NewNote {
                    title: "Light".into(),
                },
            ),
        ] {
            app.overlay = Some(overlay);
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
                app.preview = preview;
                for screen in [Screen::Vestibule, Screen::Scriptorium, Screen::Cloister] {
                    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                    app.screen = screen;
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
        app.screen = Screen::Scriptorium;
        app.selected = app
            .vault
            .notes
            .iter()
            .position(|note| note.title == "Cloisters")
            .unwrap();
        app.writing = app.selected;
        app.editor = crate::editor::Editor::new(&app.vault.read_body(app.selected).unwrap());
        for width in MIN_WIDTH..=200 {
            for height in [MIN_HEIGHT, 17, 18, 30] {
                for preview in [false, true] {
                    app.preview = preview;
                    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                    terminal.draw(|frame| draw(frame, &app)).unwrap();
                    let snapshot = snapshot(&terminal);
                    // The page's name is set into the cornice above it.
                    let header = header_height(Rect::new(0, 0, width, height));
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
                crate::Overlay::DeleteConfirm,
                crate::Overlay::Help,
            ] {
                app.overlay = Some(overlay);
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
        app.anim.screen_at = Some(now);
        app.anim.select_at = Some(now);
        app.anim.prev_selected = 1;
        app.anim.saved_at = Some(now);
        app.anim.clock = 12.3;
        for screen in [Screen::Vestibule, Screen::Scriptorium, Screen::Cloister] {
            app.screen = screen;
            let mut terminal = Terminal::new(TestBackend::new(90, 28)).unwrap();
            terminal.draw(|frame| draw(frame, &app)).unwrap();
        }
    }

    #[test]
    fn long_unicode_line_scrolls_with_the_cursor() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
        let mut app = App::new(Vault::open(root).unwrap(), false);
        app.screen = Screen::Scriptorium;
        app.editor.lines[0] = format!("{}終", "a".repeat(50));
        app.editor.col = 50;

        let mut terminal = Terminal::new(TestBackend::new(43, 14)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let cursor = terminal.backend().cursor_position();
        assert_eq!(terminal.backend().buffer()[cursor].symbol(), "終");
        let text_right = cursor.x + 2;

        app.editor.col = 0;
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let start = terminal.backend().cursor_position();
        assert_eq!(start.y, cursor.y);
        assert_eq!(terminal.backend().buffer()[start].symbol(), "a");
        // The whole line scrolls back; the visible text spans the same pane.
        assert!(text_right > start.x + 30);
        assert_eq!(
            terminal.backend().buffer()[(text_right - 1, start.y)].symbol(),
            "a"
        );
    }
}
