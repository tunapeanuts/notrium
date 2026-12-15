use std::{collections::BTreeSet, path::Path, time::Instant};

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::{App, Overlay, Screen, editor::Mode, graph};

const NIGHT: Color = Color::Rgb(16, 16, 28);
const PANEL: Color = Color::Rgb(22, 24, 43);
const IVORY: Color = Color::Rgb(244, 236, 216);
const MUTED: Color = Color::Rgb(113, 118, 148);
const GOLD: Color = Color::Rgb(242, 198, 109);
const SAPPHIRE: Color = Color::Rgb(65, 105, 225);
const RUBY: Color = Color::Rgb(230, 57, 104);
const EMERALD: Color = Color::Rgb(53, 201, 154);
const AMETHYST: Color = Color::Rgb(167, 139, 250);
const JEWELS: [Color; 5] = [SAPPHIRE, RUBY, EMERALD, AMETHYST, GOLD];

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(
        Block::default().style(Style::default().bg(NIGHT).fg(IVORY)),
        area,
    );
    if area.width < 43 || area.height < 14 {
        draw_small(frame, area);
        return;
    }
    let parts = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(4),
        Constraint::Length(2),
    ])
    .split(area);
    draw_header(frame, parts[0], app);
    match app.screen {
        Screen::Vestibule => draw_home(frame, parts[1], app),
        Screen::Scriptorium => draw_scriptorium(frame, parts[1], app),
        Screen::RoseWindow => draw_rose(frame, parts[1], app),
    }
    draw_status(frame, parts[2], app);
    if let Some(overlay) = &app.overlay {
        draw_overlay(frame, area, app, overlay);
    }
}

fn draw_small(frame: &mut Frame, area: Rect) {
    let message = "✥  notrium\n\nPlease enlarge the terminal to 43 × 14 or more.";
    frame.render_widget(
        Paragraph::new(message)
            .alignment(Alignment::Center)
            .style(Style::default().fg(GOLD)),
        area,
    );
}

fn draw_header(frame: &mut Frame, area: Rect, app: &App) {
    let title = "✥  N O T R I U M";
    put(
        frame,
        area.x + 2,
        area.y,
        title,
        GOLD,
        area.width.saturating_sub(4),
    );
    let vault_name = app
        .vault
        .root
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_else(|| app.vault.root.to_string_lossy());
    let location = format!("{vault_name} · {} notes", app.vault.notes.len());
    let title_end = area.x + 2 + UnicodeWidthStr::width(title) as u16;
    let available = area.right().saturating_sub(title_end + 4) as usize;
    let location = tail(&location, available);
    let x = area
        .right()
        .saturating_sub(2 + UnicodeWidthStr::width(location.as_str()) as u16);
    if x >= title_end + 2 {
        put(frame, x, area.y, &location, MUTED, area.right() - x);
    }

    let subtitle = match app.screen {
        Screen::Vestibule => "THE ARCHITECTURE OF THOUGHT",
        Screen::Scriptorium => "SCRIPTORIUM  /  THE WRITING ROOM",
        Screen::RoseWindow => "ROSE WINDOW  /  THE SHAPE OF IDEAS",
    };
    put(
        frame,
        area.x + 2,
        area.y + 1,
        subtitle,
        MUTED,
        area.width.saturating_sub(4),
    );
    let moving = app.ambient_motion();
    for x in area.x + 1..area.right().saturating_sub(1) {
        let color = if moving
            && usize::from(x - area.x)
                == (app.tick as usize / 2) % usize::from(area.width.saturating_sub(2).max(1))
        {
            GOLD
        } else {
            Color::Rgb(60, 68, 102)
        };
        put(frame, x, area.y + 2, "─", color, 1);
    }
}

fn draw_home(frame: &mut Frame, area: Rect, app: &App) {
    if area.height < 13 {
        center(frame, area, area.y + 1, "N O T R I U M", IVORY);
        center(
            frame,
            area,
            area.y + 2,
            "The architecture of thought",
            MUTED,
        );
        center(frame, area, area.y + 4, "╱╲", GOLD);
        center(frame, area, area.y + 5, "╱  ◆  ✧  ◇  ╲", EMERALD);
        center(frame, area, area.y + 6, "╧══════════════╧", GOLD);
        center(
            frame,
            area,
            area.y + 8,
            "n new   / search   r read   g graph",
            GOLD,
        );
        return;
    }
    center(frame, area, area.y + 1, "N O T R I U M", IVORY);
    center(
        frame,
        area,
        area.y + 2,
        "The architecture of thought",
        MUTED,
    );
    let arch_height = area.height.saturating_sub(9).clamp(5, 11);
    let arch_y = area.y + 4;
    draw_arch(frame, area, arch_y, arch_height, app);
    let collections = app
        .vault
        .notes
        .iter()
        .filter_map(|note| note.path.components().next())
        .map(|part| part.as_os_str().to_string_lossy().to_string())
        .filter(|part| !part.ends_with(".md"))
        .collect::<BTreeSet<_>>()
        .len();
    let info_y = (arch_y + arch_height + 1).min(area.bottom().saturating_sub(4));
    center(
        frame,
        area,
        info_y,
        &format!(
            "{} notes  ·  {} collections  ·  all yours, all local",
            app.vault.notes.len(),
            collections
        ),
        MUTED,
    );
    let menu_y = (info_y + 2).min(area.bottom().saturating_sub(2));
    center(
        frame,
        area,
        menu_y,
        "n  NEW NOTE     /  SEARCH     r  READ     g  EXPLORE",
        GOLD,
    );
    if menu_y + 1 < area.bottom() {
        center(frame, area, menu_y + 1, "──  ✥  ──", SAPPHIRE);
    }
}

fn draw_arch(frame: &mut Frame, area: Rect, y: u16, height: u16, app: &App) {
    let center_x = area.x + area.width / 2;
    let max_half = (area.width.saturating_sub(6) / 2).min(28);
    let rise = height.min(4);
    let seed = app.vault.notes.len() as u64 * 17 + 11;
    for row in 0..height {
        let half = if row < rise {
            3 + (row * max_half.saturating_sub(3)) / rise.max(1)
        } else {
            max_half
        };
        let left = center_x.saturating_sub(half);
        let right = (center_x + half).min(area.right().saturating_sub(1));
        let yy = y + row;
        if yy >= area.bottom() {
            break;
        }
        if row == height - 1 {
            put(frame, left, yy, "╚", GOLD, 1);
            for x in left + 1..right {
                put(frame, x, yy, "═", Color::Rgb(109, 89, 100), 1);
            }
            put(frame, right, yy, "╝", GOLD, 1);
            continue;
        }
        put(frame, left, yy, if row < rise { "╱" } else { "║" }, GOLD, 1);
        put(
            frame,
            right,
            yy,
            if row < rise { "╲" } else { "║" },
            GOLD,
            1,
        );
        if row >= 2 {
            let mid_color =
                if app.ambient_motion() && (app.tick / 3 + u64::from(row)).is_multiple_of(7) {
                    GOLD
                } else {
                    Color::Rgb(65, 69, 106)
                };
            put(frame, center_x, yy, "│", mid_color, 1);
            let mut x = left.saturating_add(3);
            while x + 2 < right {
                if x != center_x && x.abs_diff(center_x) > 1 {
                    let hash = (u64::from(x) * 31 + u64::from(row) * 73 + seed) % 11;
                    if hash < 7 {
                        let glyph = match hash % 4 {
                            0 => "◇",
                            1 => "✧",
                            2 => "◆",
                            _ => "✦",
                        };
                        let phase = if app.ambient_motion() {
                            app.tick / 8
                        } else {
                            0
                        };
                        let color = JEWELS[((hash + phase) % JEWELS.len() as u64) as usize];
                        put(frame, x, yy, glyph, color, 1);
                    }
                }
                x = x.saturating_add(4);
            }
        }
    }
}

fn draw_scriptorium(frame: &mut Frame, area: Rect, app: &App) {
    let show_sidebar = app.sidebar && area.width >= 72;
    let show_preview = app.preview && area.width >= if show_sidebar { 105 } else { 78 };
    let sidebar_width = if show_sidebar { 23 } else { 0 };
    let editor_width = if show_preview {
        (area.width - sidebar_width) * 58 / 100
    } else {
        area.width - sidebar_width
    };
    if show_sidebar {
        let side = Rect::new(area.x, area.y, sidebar_width, area.height);
        draw_sidebar(frame, side, app);
    }
    let pane = Rect::new(area.x + sidebar_width, area.y, editor_width, area.height);
    draw_editor_pane(frame, pane, app);
    if show_preview {
        let preview = Rect::new(
            pane.right(),
            area.y,
            area.right().saturating_sub(pane.right()),
            area.height,
        );
        draw_preview(frame, preview, app);
    }
}

fn draw_sidebar(frame: &mut Frame, area: Rect, app: &App) {
    frame.render_widget(
        Block::bordered()
            .title("  COLONNADE  ")
            .border_style(Style::default().fg(Color::Rgb(64, 75, 107)))
            .style(Style::default().bg(PANEL)),
        area,
    );
    if area.height < 5 {
        return;
    }
    let mut y = area.y + 2;
    put(
        frame,
        area.x + 2,
        y,
        "COLLECTIONS",
        GOLD,
        area.width.saturating_sub(4),
    );
    y += 2;
    let mut groups = BTreeSet::new();
    for note in &app.vault.notes {
        if let Some(first) = note.path.components().next() {
            let text = first.as_os_str().to_string_lossy();
            if !text.ends_with(".md") {
                groups.insert(text.to_string());
            }
        }
    }
    if groups.is_empty() {
        groups.insert("Loose leaves".into());
    }
    for (i, group) in groups.iter().enumerate() {
        if y + 3 >= area.bottom() {
            break;
        }
        let text = format!("{} {}", if i == 0 { "◈" } else { "◇" }, group);
        put(
            frame,
            area.x + 2,
            y,
            &text,
            if i == 0 { SAPPHIRE } else { IVORY },
            area.width.saturating_sub(4),
        );
        y += 1;
    }
    y = (y + 2).min(area.bottom().saturating_sub(2));
    put(
        frame,
        area.x + 2,
        y,
        "NOTES",
        GOLD,
        area.width.saturating_sub(4),
    );
    y += 2;
    for (i, note) in app.vault.notes.iter().enumerate() {
        if y >= area.bottom().saturating_sub(1) {
            break;
        }
        let text = format!(
            "{} {}",
            if i == app.selected { "›" } else { " " },
            note.title
        );
        put(
            frame,
            area.x + 2,
            y,
            &text,
            if i == app.selected { EMERALD } else { MUTED },
            area.width.saturating_sub(4),
        );
        y += 1;
    }
}

fn draw_editor_pane(frame: &mut Frame, area: Rect, app: &App) {
    let Some(note) = app.vault.notes.get(app.selected) else {
        frame.render_widget(
            Block::bordered()
                .title("  SCRIPTORIUM  ")
                .border_style(Style::default().fg(SAPPHIRE)),
            area,
        );
        center(
            frame,
            area,
            area.y + area.height / 2,
            "Press Ctrl+N to make the first note",
            GOLD,
        );
        return;
    };
    let title = format!(
        "  {}  {}  ",
        note.title,
        if app.editor.modified { "✧" } else { "" }
    );
    frame.render_widget(
        Block::bordered()
            .title(title)
            .border_style(Style::default().fg(Color::Rgb(72, 83, 118)))
            .style(Style::default().bg(NIGHT)),
        area,
    );
    if area.width < 10 || area.height < 4 {
        return;
    }
    let text = Rect::new(area.x + 1, area.y + 2, area.width - 2, area.height - 3);
    let content_width = usize::from(text.width.saturating_sub(5));
    let horizontal_scroll = app
        .editor
        .lines
        .get(app.editor.row)
        .map(|line| horizontal_scroll(line, app.editor.col, content_width))
        .unwrap_or(0);
    let selected_rows = app.editor.selection();
    for visual_row in 0..usize::from(text.height) {
        let row = app.editor.scroll + visual_row;
        if row >= app.editor.lines.len() {
            break;
        }
        let yy = text.y + visual_row as u16;
        let active = row == app.editor.row;
        let number = format!("{:>3} │", row + 1);
        put(
            frame,
            text.x,
            yy,
            &number,
            if active {
                GOLD
            } else {
                Color::Rgb(76, 80, 111)
            },
            text.width.min(5),
        );
        let line_area = Rect::new(text.x + 5, yy, text.width.saturating_sub(5), 1);
        if let Some(((first, _), (last, _))) = selected_rows
            && row >= first
            && row <= last
        {
            frame.render_widget(
                Block::default().style(Style::default().bg(Color::Rgb(47, 37, 71))),
                line_area,
            );
        }
        frame.render_widget(
            Paragraph::new(visible_line(
                markdown_line(&app.editor.lines[row]),
                horizontal_scroll,
                content_width,
            )),
            line_area,
        );
    }
    if app.editor.mode != Mode::Command
        && app.editor.row >= app.editor.scroll
        && app.editor.row < app.editor.scroll + usize::from(text.height)
    {
        let line = &app.editor.lines[app.editor.row];
        let prefix = line
            .chars()
            .take(app.editor.col)
            .map(display_width)
            .sum::<usize>();
        let x = text.x + 5 + prefix.saturating_sub(horizontal_scroll) as u16;
        let y = text.y + (app.editor.row - app.editor.scroll) as u16;
        if x < text.right() && y < text.bottom() {
            frame.set_cursor_position((x, y));
        }
    }
}

fn display_width(ch: char) -> usize {
    if ch == '\t' {
        4
    } else {
        UnicodeWidthChar::width(ch).unwrap_or(0)
    }
}

/// Cell offset that keeps the character under the cursor fully on screen.
fn horizontal_scroll(line: &str, cursor_col: usize, viewport_width: usize) -> usize {
    if viewport_width == 0 {
        return 0;
    }
    let chars: Vec<char> = line.chars().collect();
    let cursor = cursor_col.min(chars.len());
    let cursor_width = chars
        .get(cursor)
        .map(|&ch| display_width(ch).max(1))
        .unwrap_or(1)
        .min(viewport_width);
    let budget = viewport_width - cursor_width;
    let mut start = cursor;
    let mut visible_prefix = 0;
    while start > 0 {
        let width = display_width(chars[start - 1]);
        if visible_prefix + width > budget {
            break;
        }
        start -= 1;
        visible_prefix += width;
    }
    chars[..start].iter().copied().map(display_width).sum()
}

/// Clip styled Markdown spans by terminal cells, preserving colors and CJK alignment.
fn visible_line(line: Line<'static>, scroll: usize, width: usize) -> Line<'static> {
    let mut cell_position = 0;
    let end = scroll.saturating_add(width);
    let style = line.style;
    let mut visible = Vec::new();
    for span in line.spans {
        let mut content = String::new();
        for ch in span.content.chars() {
            let ch_width = display_width(ch);
            if ch_width == 0 {
                if cell_position > scroll && cell_position <= end {
                    content.push(ch);
                }
                continue;
            }
            let next = cell_position.saturating_add(ch_width);
            if next <= scroll || cell_position >= end {
                cell_position = next;
                continue;
            }
            if cell_position < scroll {
                content.extend(std::iter::repeat_n(' ', next.min(end) - scroll));
            } else if next > end || ch == '\t' {
                content.extend(std::iter::repeat_n(' ', end.min(next) - cell_position));
            } else {
                content.push(ch);
            }
            cell_position = next;
        }
        if !content.is_empty() {
            visible.push(Span::styled(content, span.style));
        }
    }
    Line::from(visible).style(style)
}

fn markdown_line(line: &str) -> Line<'static> {
    if line.starts_with('#') {
        let level = line.chars().take_while(|c| *c == '#').count();
        return Line::from(vec![Span::styled(
            line.to_string(),
            Style::default()
                .fg(if level == 1 { GOLD } else { SAPPHIRE })
                .add_modifier(Modifier::BOLD),
        )]);
    }
    if line.starts_with('>') {
        return Line::from(Span::styled(
            line.to_string(),
            Style::default().fg(AMETHYST),
        ));
    }
    if line.starts_with("- ") || line.starts_with("* ") {
        return Line::from(Span::styled(line.to_string(), Style::default().fg(EMERALD)));
    }
    if line.starts_with("```") {
        return Line::from(Span::styled(line.to_string(), Style::default().fg(RUBY)));
    }
    let mut spans = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find("[[") {
        if let Some(end) = rest[start + 2..].find("]]") {
            let end = start + 2 + end + 2;
            if start > 0 {
                spans.push(Span::styled(
                    rest[..start].to_string(),
                    Style::default().fg(IVORY),
                ));
            }
            spans.push(Span::styled(
                rest[start..end].to_string(),
                Style::default().fg(SAPPHIRE).add_modifier(Modifier::BOLD),
            ));
            rest = &rest[end..];
        } else {
            break;
        }
    }
    spans.push(Span::styled(rest.to_string(), Style::default().fg(IVORY)));
    Line::from(spans)
}

fn draw_preview(frame: &mut Frame, area: Rect, app: &App) {
    frame.render_widget(
        Block::bordered()
            .title("  ILLUMINATED PAGE  ")
            .border_style(Style::default().fg(Color::Rgb(78, 84, 125)))
            .style(Style::default().bg(PANEL)),
        area,
    );
    if area.width < 5 || area.height < 4 {
        return;
    }
    let mut lines = Vec::new();
    for line in &app.editor.lines {
        if let Some(rest) = line.strip_prefix("# ") {
            lines.push(Line::from(Span::styled(
                rest.to_string(),
                Style::default().fg(GOLD).add_modifier(Modifier::BOLD),
            )));
        } else if let Some(rest) = line.strip_prefix("## ") {
            lines.push(Line::from(Span::styled(
                rest.to_string(),
                Style::default().fg(SAPPHIRE).add_modifier(Modifier::BOLD),
            )));
        } else if let Some(rest) = line.strip_prefix("- ") {
            lines.push(Line::from(Span::styled(
                format!("◇  {rest}"),
                Style::default().fg(EMERALD),
            )));
        } else {
            lines.push(markdown_line(line));
        }
    }
    let inner = Rect::new(
        area.x + 2,
        area.y + 2,
        area.width.saturating_sub(4),
        area.height.saturating_sub(3),
    );
    frame.render_widget(
        Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: false }),
        inner,
    );
}

fn draw_rose(frame: &mut Frame, area: Rect, app: &App) {
    if area.height < 10 {
        draw_compact_rose(frame, area, app);
        return;
    }
    let detail_width = if area.width >= 90 { 29 } else { 0 };
    let canvas = Rect::new(area.x, area.y, area.width - detail_width, area.height);
    graph::draw(
        frame,
        canvas,
        &app.vault,
        app.selected,
        app.tick,
        app.ambient_motion(),
    );
    if detail_width == 0 {
        return;
    }
    let detail = Rect::new(canvas.right(), area.y, detail_width, area.height);
    frame.render_widget(
        Block::bordered()
            .title("  CHAMBER  ")
            .border_style(Style::default().fg(Color::Rgb(72, 83, 118)))
            .style(Style::default().bg(PANEL)),
        detail,
    );
    let Some(note) = app.vault.notes.get(app.selected) else {
        return;
    };
    let x = detail.x + 2;
    let width = detail.width.saturating_sub(4);
    let mut y = detail.y + 2;
    put(frame, x, y, &note.title, GOLD, width);
    y += 2;
    put(frame, x, y, &note.path.display().to_string(), MUTED, width);
    y += 3;
    put(frame, x, y, "OUTGOING", SAPPHIRE, width);
    y += 1;
    for link in note.links.iter().take(5) {
        if y >= detail.bottom().saturating_sub(6) {
            break;
        }
        put(frame, x, y, &format!("◇ {link}"), IVORY, width);
        y += 1;
    }
    y = (y + 2).min(detail.bottom().saturating_sub(5));
    put(frame, x, y, "BACKLINKS", EMERALD, width);
    y += 1;
    for index in app.vault.backlinks(app.selected).into_iter().take(4) {
        if y >= detail.bottom().saturating_sub(2) {
            break;
        }
        put(
            frame,
            x,
            y,
            &format!("◈ {}", app.vault.notes[index].title),
            IVORY,
            width,
        );
        y += 1;
    }
}

fn draw_compact_rose(frame: &mut Frame, area: Rect, app: &App) {
    frame.render_widget(
        Block::bordered()
            .title("  ROSE WINDOW  ")
            .border_style(Style::default().fg(SAPPHIRE)),
        area,
    );
    let inner = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(2),
        area.height,
    );
    let Some(note) = app.vault.notes.get(app.selected) else {
        center(
            frame,
            inner,
            area.y + 3,
            "✥  Press n to create a note",
            GOLD,
        );
        return;
    };
    center(
        frame,
        inner,
        area.y + 2,
        &format!("✥  {}", note.title),
        GOLD,
    );
    center(frame, inner, area.y + 3, "╱   ◇   ◆   ◇   ╲", AMETHYST);
    let outgoing = if note.links.is_empty() {
        "no outgoing links".to_string()
    } else {
        format!(
            "→ {}",
            note.links
                .iter()
                .take(2)
                .cloned()
                .collect::<Vec<_>>()
                .join(" · ")
        )
    };
    center(frame, inner, area.y + 5, &outgoing, IVORY);
    let backlinks = app.vault.backlinks(app.selected);
    let incoming = if backlinks.is_empty() {
        "no backlinks".to_string()
    } else {
        format!(
            "← {}",
            backlinks
                .iter()
                .take(2)
                .map(|&index| app.vault.notes[index].title.as_str())
                .collect::<Vec<_>>()
                .join(" · ")
        )
    };
    center(frame, inner, area.y + 6, &incoming, MUTED);
    center(
        frame,
        inner,
        area.y + 7,
        "h/l select  ·  Enter open  ·  Esc",
        GOLD,
    );
}

fn draw_status(frame: &mut Frame, area: Rect, app: &App) {
    let glow = app.motion && app.flash_until.is_some_and(|until| until > Instant::now());
    let mode = if app.screen == Screen::Scriptorium {
        app.editor.mode
    } else {
        Mode::Normal
    };
    let (name, color) = match mode {
        Mode::Normal => (" NORMAL ", SAPPHIRE),
        Mode::Insert => (" INSERT ", EMERALD),
        Mode::Visual => (" VISUAL ", AMETHYST),
        Mode::Command => (" COMMAND ", GOLD),
    };
    for x in area.x..area.right() {
        put(
            frame,
            x,
            area.y,
            "─",
            if glow { GOLD } else { Color::Rgb(58, 66, 95) },
            1,
        );
    }
    put_styled(
        frame,
        area.x + 1,
        area.y + 1,
        name,
        Style::default()
            .bg(color)
            .fg(NIGHT)
            .add_modifier(Modifier::BOLD),
        area.width.saturating_sub(2),
    );
    let guide = match (app.screen, area.width < 65) {
        (Screen::Vestibule, true) => "n new  / search  ? help",
        (Screen::Scriptorium, true) => "Ctrl+S save  ? help",
        (Screen::RoseWindow, true) => "h/l select  Enter open",
        (Screen::Vestibule, false) => "n new   / search   r read   g explore   ? help",
        (Screen::Scriptorium, false) => {
            "Ctrl+S save   Ctrl+P preview   Ctrl+G graph   Tab sidebar   ? help"
        }
        (Screen::RoseWindow, false) => "h/l select   Enter open   / search   Esc return",
    };
    let feedback = app
        .status_until
        .filter(|until| *until > Instant::now())
        .map(|_| short_status(&app.status));
    let guide = if app.screen == Screen::Scriptorium && app.editor.mode == Mode::Command {
        app.editor.command_text().to_string()
    } else if let Some(feedback) = feedback {
        feedback
    } else {
        guide.to_string()
    };
    let cursor = if app.screen == Screen::Scriptorium {
        Some(format!("{}:{}", app.editor.row + 1, app.editor.col + 1))
    } else {
        None
    };
    let guide_width = area
        .width
        .saturating_sub(13 + cursor.as_ref().map_or(0, |value| value.len() as u16 + 2));
    put(
        frame,
        area.x + 11,
        area.y + 1,
        &guide,
        if app.editor.mode == Mode::Command {
            GOLD
        } else {
            MUTED
        },
        guide_width,
    );
    if let Some(cursor) = cursor {
        let x = area.right().saturating_sub(cursor.len() as u16 + 2);
        if x > area.x + 20 {
            put(frame, x, area.y + 1, &cursor, GOLD, area.right() - x);
        }
    }
}

fn draw_overlay(frame: &mut Frame, area: Rect, app: &App, overlay: &Overlay) {
    let width = area.width.saturating_sub(6).min(76);
    let height = match overlay {
        Overlay::Search { .. } => 13,
        Overlay::NewNote { .. } => 7,
        Overlay::DeleteConfirm => 7,
        Overlay::Help => 17,
    }
    .min(area.height.saturating_sub(2));
    let pop = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, pop);
    let title = match overlay {
        Overlay::Search { .. } => "  SEARCH THE VAULT  ",
        Overlay::NewNote { .. } => "  A NEW LEAF  ",
        Overlay::DeleteConfirm => "  REMOVE NOTE  ",
        Overlay::Help => "  KEYSTONE  /  HELP  ",
    };
    frame.render_widget(
        Block::bordered()
            .title(title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(GOLD))
            .style(Style::default().bg(PANEL)),
        pop,
    );
    let x = pop.x + 2;
    let width = pop.width.saturating_sub(4);
    match overlay {
        Overlay::Search {
            query,
            results,
            selected,
        } => {
            put(frame, x, pop.y + 2, &format!("/ {query}▌"), IVORY, width);
            if pop.y + 4 < pop.bottom() {
                put(
                    frame,
                    x,
                    pop.y + 4,
                    &format!("{} matches  ·  title and full text", results.len()),
                    MUTED,
                    width,
                );
            }
            let start = selected.saturating_sub(5);
            for (offset, &index) in results.iter().enumerate().skip(start).take(6) {
                let yy = pop.y + 6 + (offset - start) as u16;
                if yy >= pop.bottom().saturating_sub(1) {
                    break;
                }
                let note = &app.vault.notes[index];
                let name = format!(
                    "{} {:<24}  {}",
                    if offset == *selected { "›" } else { " " },
                    note.title,
                    note.path.display()
                );
                put(
                    frame,
                    x,
                    yy,
                    &name,
                    if offset == *selected { EMERALD } else { IVORY },
                    width,
                );
            }
        }
        Overlay::NewNote { title } => {
            put(frame, x, pop.y + 2, "Give this page a title", MUTED, width);
            put(frame, x, pop.y + 4, &format!("✧  {title}▌"), IVORY, width);
        }
        Overlay::DeleteConfirm => {
            let name = app
                .vault
                .notes
                .get(app.selected)
                .map(|note| note.title.as_str())
                .unwrap_or("this note");
            put(frame, x, pop.y + 2, &format!("Delete {name}?"), RUBY, width);
            put(
                frame,
                x,
                pop.y + 4,
                "y / Enter confirm     Esc cancel",
                MUTED,
                width,
            );
        }
        Overlay::Help => {
            let lines = [
                "VESTIBULE     n new  / search  r read  g explore",
                "EDITOR         i insert  Esc normal  h j k l move",
                "               a append  o new line  x delete char",
                "               dd delete line  v select  u undo",
                "               gg / G first / last line  0 / $ line ends",
                "COMMAND        :w save  :q home  :wq save & quit",
                "               :new  :delete  :graph  :preview",
                "GLOBAL         Ctrl+S save  Ctrl+N new  Ctrl+G graph",
                "               Ctrl+P preview  Tab sidebar  ? help",
                "ROSE WINDOW    h / l select  Enter open  Esc home",
                "",
                "Everything is a local Markdown file. Esc closes this panel.",
            ];
            for (i, line) in lines.iter().enumerate() {
                let yy = pop.y + 2 + i as u16;
                if yy >= pop.bottom().saturating_sub(1) {
                    break;
                }
                put(
                    frame,
                    x,
                    yy,
                    line,
                    if i == 11 { GOLD } else { IVORY },
                    width,
                );
            }
        }
    }
}

fn put(frame: &mut Frame, x: u16, y: u16, value: &str, color: Color, max_width: u16) {
    put_styled(frame, x, y, value, Style::default().fg(color), max_width);
}

fn put_styled(frame: &mut Frame, x: u16, y: u16, value: &str, style: Style, max_width: u16) {
    if max_width > 0 {
        frame
            .buffer_mut()
            .set_stringn(x, y, value, usize::from(max_width), style);
    }
}

fn center(frame: &mut Frame, area: Rect, y: u16, value: &str, color: Color) {
    if y >= area.bottom() {
        return;
    }
    let width = UnicodeWidthStr::width(value).min(usize::from(area.width));
    let x = area.x + (area.width.saturating_sub(width as u16)) / 2;
    put(frame, x, y, value, color, area.right() - x);
}

fn tail(value: &str, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }
    if UnicodeWidthStr::width(value) <= max_width {
        return value.to_string();
    }
    let mut suffix = Vec::new();
    let mut width = 1; // ellipsis
    for ch in value.chars().rev() {
        let next = display_width(ch);
        if width + next > max_width {
            break;
        }
        suffix.push(ch);
        width += next;
    }
    suffix.reverse();
    format!("…{}", suffix.into_iter().collect::<String>())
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
    fn all_three_screens_render_at_the_minimum_and_typical_sizes() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
        let mut app = App::new(Vault::open(root).unwrap(), false);
        for (width, height) in [(43, 14), (80, 24), (105, 30)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            for screen in [Screen::Vestibule, Screen::Scriptorium, Screen::RoseWindow] {
                app.screen = screen;
                terminal.draw(|frame| draw(frame, &app)).unwrap();
                let buffer = terminal.backend().buffer();
                let snapshot = (0..height)
                    .map(|y| {
                        (0..width)
                            .map(|x| buffer.cell((x, y)).unwrap().symbol())
                            .collect::<String>()
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                assert!(snapshot.contains("N O T R I U M"));
                if std::env::var_os("NOTRIUM_SNAPSHOT").is_some() && width == 80 && height == 24 {
                    println!("{screen:?}\n{snapshot}\n");
                }
            }
        }
    }

    #[test]
    fn long_unicode_line_scrolls_with_the_cursor() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
        let mut app = App::new(Vault::open(root).unwrap(), false);
        app.screen = Screen::Scriptorium;
        app.sidebar = false;
        app.editor.lines[0] = format!("{}終", "a".repeat(50));
        app.editor.col = 50;

        let mut terminal = Terminal::new(TestBackend::new(43, 14)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        assert_eq!(terminal.backend().buffer()[(40, 5)].symbol(), "終");
        assert_eq!(terminal.backend().cursor_position(), (40, 5).into());

        app.editor.col = 0;
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        assert_eq!(terminal.backend().buffer()[(6, 5)].symbol(), "a");
        assert_eq!(terminal.backend().cursor_position(), (6, 5).into());
    }
}
