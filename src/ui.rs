//! Rendering. Each screen draws a still frame with Ratatui widgets; `fx` then
//! animates the frame (transitions, glows) from the timestamps in `App::anim`.

mod bay;
mod braille;
mod cloister;
mod dubrovnik;
mod edinburgh;
mod facade;
mod files;
mod fuji;
mod home;
pub(crate) mod markdown;
mod math;
mod mermaid;
mod ornament;
mod overlay;
mod plan;
mod tokyo;
mod venice;
pub(crate) mod write;
mod yozakura;

use std::{
    path::{MAIN_SEPARATOR, Path, PathBuf},
    rc::Rc,
    time::{Instant, SystemTime},
};

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Tabs},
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
    pub editor_width: Option<usize>,
    pub graph_storeys: Option<usize>,
    /// Rows of the help that did not fit, while it is open.
    pub help_hidden: Option<usize>,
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
    let background = Style::new().bg(SHADOW).fg(IVORY);
    frame.render_widget(Block::new().style(background), area);
    if app.view.scenery && area.width >= 24 && area.height >= 6 {
        home::draw_panorama(frame, app);
        app.view.theme.colorize(frame.buffer_mut(), area);
        return ViewMetrics::default();
    }
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        draw_small(frame, area, app.view.theme);
        app.view.theme.colorize(frame.buffer_mut(), area);
        return ViewMetrics::default();
    }
    let [header, body, status] = area.layout(&Layout::vertical([
        Constraint::Length(header_height(area, app)),
        Constraint::Min(4),
        Constraint::Length(1),
    ]));
    if app.view.screen == Screen::Vestibule {
        // Home uses the very same full-terminal panorama as scenery mode.
        // Its navigation and status bar sit on top of that view.
        home::draw_panorama(frame, app);
        for bar in [header, status] {
            frame.render_widget(Clear, bar);
            frame.render_widget(Block::new().style(background), bar);
        }
    }
    let scene = Scene::new(app);
    draw_header(frame, header, app);
    let metrics = match app.view.screen {
        Screen::Vestibule => {
            home::draw(frame, body, app, &scene);
            ViewMetrics::default()
        }
        Screen::Scriptorium => {
            let (rows, width) = write::draw(frame, body, app);
            ViewMetrics {
                editor_rows: Some(rows),
                editor_width: Some(width),
                ..ViewMetrics::default()
            }
        }
        Screen::Cloister => ViewMetrics {
            graph_storeys: Some(cloister::draw(frame, body, app, &scene)),
            ..ViewMetrics::default()
        },
    };
    let entering = app.progress(app.view.anim.screen_at, SCREEN_MS);
    if entering < 1.0 {
        fx::reveal(frame.buffer_mut(), body, ease_out_cubic(entering));
    }
    draw_status(frame, status, app, &scene);
    let mut metrics = metrics;
    if let Some(overlay) = &app.view.overlay {
        metrics.help_hidden = overlay::draw(frame, area, app, overlay);
    }
    app.view.theme.colorize(frame.buffer_mut(), area);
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

/// Dubrovnik the same way: the round Minčeta tower with its turret, high
/// on the town walls, which run on crenellated to the right.
const MINCETA: [&str; 4] = [
    "..#.#.......",
    "..###.......",
    ".#####.#.#..",
    "############",
];

/// Tokyo the same way: Tokyo Tower's antenna and deck on the left, above
/// the office towers of the city around it.
const TOKYO: [&str; 4] = [
    "..#.........",
    "..#......#..",
    ".###..##.##.",
    "############",
];

/// Fuji the same way: its flat summit and long slopes, and the pagoda on
/// the right, its spire over a roof.
const FUJI: [&str; 4] = [
    "....##....#.",
    "...####..###",
    "..######..#.",
    "############",
];

/// The cherry trees at night the same way: Tokyo Tower in the middle, and
/// the trees on either bank leaning toward it.
const YOZAKURA: [&str; 4] = [
    "#....#.....#",
    "##...#....##",
    "###.###..###",
    "############",
];

/// The theme's mark as one row of Braille cells.
pub fn mark(theme: ThemeId) -> String {
    let rows = match theme {
        ThemeId::MontSaintMichel => MONT,
        ThemeId::Edinburgh => CASTLE,
        ThemeId::Venice => DOME,
        ThemeId::Dubrovnik => MINCETA,
        ThemeId::MidnightTokyo => TOKYO,
        ThemeId::MountFuji => FUJI,
        ThemeId::Yozakura => YOZAKURA,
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

fn header_widths(theme: ThemeId) -> (u16, u16) {
    let brand = brand_line(theme).width() as u16 + 3;
    let tabs = TABS.iter().map(|title| title.width() as u16 + 3).sum();
    (brand, tabs)
}

/// The vault's name followed by the path of the note being edited.
fn header_path(app: &App) -> PathBuf {
    let root = &app.vault.root;
    let mut path = root.file_name().map_or_else(|| root.clone(), PathBuf::from);
    if app.view.screen == Screen::Scriptorium
        && let Some(note) = app.vault.notes.get(app.view.writing)
    {
        path.push(&note.path);
    }
    path
}

/// Give the path its own row when it will not fit beside the tabs.
fn header_height(area: Rect, app: &App) -> u16 {
    let (brand, tabs) = header_widths(app.view.theme);
    let available = usize::from(area.width.saturating_sub(brand + tabs));
    let path_width = header_path(app).to_string_lossy().width() + 4;
    if path_width <= available { 2 } else { 3 }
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

/// Brand, tabs with a sliding underline, and the vault-relative path.
fn draw_header(frame: &mut Frame, area: Rect, app: &App) {
    let [top, path_row, rule] = area.layout(&Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ]));
    let brand = brand_line(app.view.theme);
    let (brand_width, tabs_width) = header_widths(app.view.theme);
    frame.render_widget(
        brand,
        Rect::new(top.x + 1, top.y, brand_width.saturating_sub(2), 1),
    );

    let [_, tabs_area, remaining] = top.layout(&Layout::horizontal([
        Constraint::Length(brand_width),
        Constraint::Length(tabs_width),
        Constraint::Min(0),
    ]));
    let place_area = if path_row.height > 0 {
        path_row
    } else {
        remaining
    };
    let path = header_path(app);
    let place = Line::from(vec![
        Span::styled("▣ ", Style::new().fg(MORTAR)),
        Span::styled(
            truncate_path(
                &path.to_string_lossy(),
                usize::from(place_area.width).saturating_sub(4),
            ),
            Style::new().fg(GRANITE),
        ),
        Span::raw(" "),
    ]);
    let titles = TABS;
    let selected = screen_index(app.view.screen);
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
    let from = positions[screen_index(app.view.anim.prev_screen)];
    let to = positions[selected];
    let t = ease_in_out(app.progress(app.view.anim.screen_at, SCREEN_MS));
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
    let t = ease_in_out(app.progress(app.view.anim.mode_at, MODE_MS));
    mix(
        mode_color(app.view.anim.prev_mode),
        mode_color(app.editor.mode),
        t,
    )
}

fn draw_status(frame: &mut Frame, area: Rect, app: &App, scene: &Scene) {
    frame.render_widget(Block::new().style(Style::new().bg(NAVE)), area);
    let writing = app.view.screen == Screen::Scriptorium;
    let (label, pill) = match app.view.screen {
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
            if let Some(edited) = app.view.last_edit {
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
            let fresh = 1.0 - app.progress(app.view.anim.saved_at, SAVE_MS * 2);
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
    } else if let Some(until) = app.view.status_until.filter(|until| *until > now) {
        let remaining = (until - now).as_secs_f32() / 2.0;
        left.push(Span::styled(
            "✦ ",
            Style::new().fg(mix(GRANITE, TAWNY, remaining)),
        ));
        left.push(Span::styled(
            short_status(&app.view.status),
            Style::new().fg(mix(GRANITE, IVORY, remaining.min(1.0))),
        ));
    } else {
        let editor = editor_hints(app, area.width < 70);
        let editor: Vec<(&str, &str)> = editor
            .iter()
            .map(|(key, what)| (key.as_str(), *what))
            .collect();
        let hints: &[(&str, &str)] = match (app.view.screen, area.width < 70) {
            (Screen::Vestibule, true) => &[
                ("f", "scenery"),
                ("n", "new"),
                ("Tab", "folders"),
                ("?", "help"),
            ],
            (Screen::Vestibule, false) => &[
                ("f", "scenery"),
                ("n", "new"),
                ("/", "search"),
                ("j/k", "choose"),
                ("h/l", "folders · notes"),
                ("↵", "open"),
                ("d", "delete"),
                ("g", "graph"),
                ("?", "help"),
            ],
            (Screen::Scriptorium, true) if app.view.files.open => {
                &[("j/k", "choose"), ("↵", "open"), ("Tab", "close")]
            }
            (Screen::Scriptorium, false) if app.view.files.open => &[
                ("j/k", "choose"),
                ("↵", "open a note · a folder"),
                ("h/l", "fold · unfold"),
                ("Tab", "close"),
            ],
            (Screen::Scriptorium, _) => &editor,
            (Screen::Cloister, true) if app.view.in_building => {
                &[("hjkl", "move"), ("Esc", "plan")]
            }
            (Screen::Cloister, false) if app.view.in_building => &[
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
    let saved = app.progress(app.view.anim.saved_at, SAVE_MS);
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

/// The page's hints, each with whatever key the keymap gives it now.
fn editor_hints(app: &App, narrow: bool) -> Vec<(String, &'static str)> {
    use crate::keymap::Action::*;
    let wanted: &[(crate::keymap::Action, &str)] = if narrow {
        &[(Insert, "write"), (Home, "home"), (Help, "help")]
    } else {
        &[
            (Insert, "write"),
            (Files, "files"),
            (Save, "save"),
            (TogglePreview, "preview"),
            (Graph, "graph"),
            (Building, "building"),
            (Home, "home"),
            (Help, "help"),
        ]
    };
    wanted
        .iter()
        .filter_map(|&(action, what)| {
            // Home is shown as the command, which no key setting moves.
            let key = if action == Home {
                Some(":q".into())
            } else {
                app.keys.label(crate::editor::Mode::Normal, action)
            };
            key.map(|key| (key, what))
        })
        .collect()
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

/// Keep the vault name and the end of the note path visible when possible.
fn truncate_path(value: &str, max: usize) -> String {
    if value.width() <= max {
        return value.to_string();
    }
    let Some((root, relative)) = value.split_once(MAIN_SEPARATOR) else {
        return truncate(value, max);
    };
    let available = max.saturating_sub(root.width() + 1);
    if available < 2 {
        return truncate(value, max);
    }
    let mut start = relative.len();
    let mut width = 1;
    for (index, ch) in relative.char_indices().rev() {
        width += display_width(ch);
        if width > available {
            break;
        }
        start = index;
    }
    format!("{root}{MAIN_SEPARATOR}…{}", &relative[start..])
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
mod tests;
