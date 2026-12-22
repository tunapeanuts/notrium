//! Panels that open over the current screen: search, new note, delete, help.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Margin, Offset, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{
        Block, BorderType, Cell, Clear, HighlightSpacing, List, ListItem, ListState, Paragraph,
        Row, Shadow, Table, Wrap,
    },
};
use unicode_width::UnicodeWidthStr;

use super::{chips, truncate};
use crate::{
    App, OVERLAY_MS, Overlay,
    editor::Mode,
    fx,
    keymap::{Action, Keymap},
    theme::{APSE, GRANITE, IVORY, MORTAR, NAVE, RUST, SAND, SHADOW, TAWNY, ease_out_cubic, mix},
};

/// Draws `overlay` over the screen. For the help, returns how many of its
/// rows did not fit, so keys can scroll it no further than that.
pub fn draw(frame: &mut Frame, area: Rect, app: &App, overlay: &Overlay) -> Option<usize> {
    let t = app.progress(app.view.anim.overlay_at, OVERLAY_MS);
    fx::dim(frame.buffer_mut(), area, 0.6 * ease_out_cubic(t));

    let (width, height, accent, title) = match overlay {
        Overlay::Search { .. } => (100, 20, TAWNY, "Search the vault"),
        Overlay::NewNote { .. } => (60, 10, TAWNY, "New note"),
        Overlay::DeleteConfirm { .. } => (56, 9, RUST, "Remove note"),
        Overlay::Help => (84, help_height(app), TAWNY, "Help"),
    };
    let width = width.min(area.width.saturating_sub(4));
    let height = height.min(area.height.saturating_sub(2));
    let grow = ease_out_cubic(t);
    let scaled_width = (f32::from(width) * (0.86 + 0.14 * grow)).round() as u16;
    let scaled_height = (f32::from(height) * (0.7 + 0.3 * grow)).round().max(3.0) as u16;
    let pop = area.centered(
        Constraint::Length(scaled_width.min(area.width)),
        Constraint::Length(scaled_height.min(area.height)),
    );
    frame.render_widget(Clear, pop);
    // Square-cut like the rest of the stonework, its name centred over it.
    let block = Block::bordered()
        .border_type(BorderType::Plain)
        .border_style(Style::new().fg(mix(MORTAR, accent, 0.4 + 0.6 * t)))
        .title(
            Line::from(Span::styled(
                format!(" {title} "),
                Style::new().fg(IVORY).bold(),
            ))
            .centered(),
        )
        .style(Style::new().bg(NAVE).fg(IVORY))
        .shadow(
            Shadow::overlay()
                .style(
                    Style::new()
                        .bg(Color::Rgb(8, 8, 7))
                        .fg(Color::Rgb(36, 34, 32)),
                )
                .offset(Offset::new(2, 1)),
        );
    let inner = block.inner(pop).inner(Margin::new(1, 0));
    frame.render_widget(block, pop);
    if inner.height == 0 || inner.width < 4 {
        return None;
    }
    match overlay {
        Overlay::Search {
            query,
            results,
            selected,
        } => draw_search(frame, inner, app, query, results, *selected),
        Overlay::NewNote { title } => draw_new(frame, inner, app, title),
        Overlay::DeleteConfirm { index } => draw_delete(frame, inner, app, *index),
        Overlay::Help => return Some(draw_help(frame, inner, app)),
    }
    None
}

fn caret(color: Color) -> Span<'static> {
    Span::styled("▏", Style::new().fg(color))
}

/// `text` split into spans with every case-insensitive occurrence of `query` lit.
fn highlight(text: &str, query: &str, base: Style, lit: Style) -> Vec<Span<'static>> {
    let query = query.trim();
    if query.is_empty() {
        return vec![Span::styled(text.to_string(), base)];
    }
    let lower = text.to_lowercase();
    let needle = query.to_lowercase();
    // Lower-casing can change byte lengths; only highlight when it does not.
    if lower.len() != text.len() {
        return vec![Span::styled(text.to_string(), base)];
    }
    let mut spans = Vec::new();
    let mut cursor = 0;
    while let Some(found) = lower[cursor..].find(&needle) {
        let start = cursor + found;
        let end = start + needle.len();
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            break;
        }
        if start > cursor {
            spans.push(Span::styled(text[cursor..start].to_string(), base));
        }
        spans.push(Span::styled(text[start..end].to_string(), lit));
        cursor = end;
    }
    if cursor < text.len() {
        spans.push(Span::styled(text[cursor..].to_string(), base));
    }
    spans
}

fn draw_search(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    query: &str,
    results: &[usize],
    selected: usize,
) {
    let [input, rule, body] = area.layout(&Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ]));
    let count = Line::from(vec![
        Span::styled(format!("{}", results.len()), Style::new().fg(IVORY).bold()),
        Span::styled(
            format!(" / {} notes", app.vault.notes.len()),
            Style::new().fg(GRANITE),
        ),
    ]);
    let count_width = count.width() as u16;
    let [field, counter] = input.layout(&Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(count_width),
    ]));
    let mut typed = vec![Span::styled("⌕ ", Style::new().fg(TAWNY))];
    if query.is_empty() {
        typed.push(caret(TAWNY));
        typed.push(Span::styled(
            "title or text…",
            Style::new().fg(GRANITE).italic(),
        ));
    } else {
        typed.push(Span::styled(
            query.to_string(),
            Style::new().fg(IVORY).bold(),
        ));
        typed.push(caret(TAWNY));
    }
    frame.render_widget(Line::from(typed), field);
    frame.render_widget(count, counter);
    frame.render_widget(
        Line::from("─".repeat(usize::from(rule.width)).fg(MORTAR)),
        rule,
    );

    if results.is_empty() {
        frame.render_widget(
            Paragraph::new(vec![
                Line::default(),
                Line::from("Nothing in the vault matches.".fg(GRANITE)),
                Line::from(chips(&[("Esc", "close"), ("n", "on Home: new note")])),
            ])
            .centered(),
            body,
        );
        return;
    }

    let with_preview = body.width >= 64;
    let [list_area, _, preview_area] = body.layout(&Layout::horizontal([
        Constraint::Percentage(if with_preview { 44 } else { 100 }),
        Constraint::Length(u16::from(with_preview)),
        Constraint::Min(0),
    ]));
    let width = usize::from(list_area.width).saturating_sub(4);
    let lit = Style::new()
        .fg(IVORY)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    let items: Vec<ListItem> = results
        .iter()
        .map(|&index| {
            let note = &app.vault.notes[index];
            let place = note.collection().unwrap_or_default();
            let title = truncate(&note.title, width.saturating_sub(place.width().min(12) + 3));
            let mut spans = vec![Span::styled("◆ ", Style::new().fg(MORTAR))];
            spans.extend(highlight(&title, query, Style::new().fg(IVORY), lit));
            spans.push(Span::styled(
                format!("  {}", truncate(&place, 12)),
                Style::new().fg(GRANITE),
            ));
            ListItem::new(Line::from(spans))
        })
        .collect();
    let mut state = ListState::default().with_selected(Some(selected));
    frame.render_stateful_widget(
        List::new(items)
            .highlight_symbol(Line::from("▌".fg(TAWNY)))
            .highlight_spacing(HighlightSpacing::Always)
            .highlight_style(Style::new().bg(APSE).bold()),
        list_area,
        &mut state,
    );

    if with_preview
        && let Some(&index) = results.get(selected)
        && let Ok(body) = app.note_body(index)
    {
        let note = &app.vault.notes[index];
        let block = Block::new()
            .borders(ratatui::widgets::Borders::LEFT)
            .border_style(Style::new().fg(MORTAR))
            .style(Style::new().bg(NAVE));
        let inner = block.inner(preview_area).inner(Margin::new(1, 0));
        frame.render_widget(block, preview_area);
        let lines: Vec<&str> = body.lines().collect();
        let needle = query.trim().to_lowercase();
        let hit = if needle.is_empty() {
            0
        } else {
            lines
                .iter()
                .position(|line| line.to_lowercase().contains(&needle))
                .unwrap_or(0)
        };
        let start = hit.saturating_sub(2);
        let mut text = vec![
            Line::from(Span::styled(
                note.title.clone(),
                Style::new().fg(IVORY).bold(),
            )),
            Line::from(Span::styled(
                note.path.display().to_string(),
                Style::new().fg(GRANITE),
            )),
            Line::default(),
        ];
        let mark = Style::new().fg(IVORY).bg(mix(SHADOW, SAND, 0.38)).bold();
        for (offset, line) in lines
            .iter()
            .enumerate()
            .skip(start)
            .take(usize::from(inner.height))
        {
            let base = if offset == hit && !needle.is_empty() {
                Style::new().fg(IVORY)
            } else {
                Style::new().fg(mix(GRANITE, IVORY, 0.4))
            };
            text.push(Line::from(highlight(line, query, base, mark)));
        }
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), inner);
    }
}

fn draw_new(frame: &mut Frame, area: Rect, app: &App, title: &str) {
    let [hint, _, field, place, _, keys] = area.layout(&Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(3),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ]));
    frame.render_widget(Line::from("Give this page a title.".fg(GRANITE)), hint);
    let input = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(TAWNY))
        .style(Style::new().bg(SHADOW));
    let mut spans = vec![Span::styled("✧ ", Style::new().fg(TAWNY))];
    if title.is_empty() {
        spans.push(caret(TAWNY));
        spans.push(Span::styled("Untitled", Style::new().fg(GRANITE).italic()));
    } else {
        spans.push(Span::styled(
            title.to_string(),
            Style::new().fg(IVORY).bold(),
        ));
        spans.push(caret(TAWNY));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).block(input), field);
    let vault = app
        .vault
        .root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = if title.trim().is_empty() {
        "Untitled"
    } else {
        title.trim()
    };
    frame.render_widget(
        Line::from(vec![
            Span::styled("→ ", Style::new().fg(MORTAR)),
            Span::styled(
                truncate(
                    &format!("{vault}/{name}.md"),
                    usize::from(place.width).saturating_sub(2),
                ),
                Style::new().fg(GRANITE),
            ),
        ]),
        place,
    );
    frame.render_widget(
        Line::from(chips(&[("↵", "create"), ("Esc", "cancel")])).right_aligned(),
        keys,
    );
}

fn draw_delete(frame: &mut Frame, area: Rect, app: &App, index: usize) {
    let name = app
        .vault
        .notes
        .get(index)
        .map(|note| note.title.as_str())
        .unwrap_or("this note");
    let [_, question, detail, _, buttons] = area.layout(&Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ]));
    frame.render_widget(
        Line::from(vec![
            Span::styled("Remove ", Style::new().fg(IVORY)),
            Span::styled(
                truncate(name, usize::from(question.width).saturating_sub(10)),
                Style::new().fg(RUST).bold(),
            ),
            Span::styled("?", Style::new().fg(IVORY)),
        ])
        .centered(),
        question,
    );
    frame.render_widget(
        Line::from("The Markdown file is deleted from disk.".fg(GRANITE)).centered(),
        detail,
    );
    frame.render_widget(
        Line::from(vec![
            Span::styled(" y ", Style::new().fg(SHADOW).bg(RUST).bold()),
            Span::styled(" Delete ", Style::new().fg(IVORY).bg(mix(RUST, NAVE, 0.6))),
            Span::raw("    "),
            Span::styled(" Esc ", Style::new().fg(SHADOW).bg(GRANITE).bold()),
            Span::styled(" Keep ", Style::new().fg(IVORY).bg(APSE)),
        ])
        .centered(),
        buttons,
    );
}

/// The help's rows: a section's name on its first row, the keys, what
/// they do; and an empty row between sections.
fn help_rows(app: &App) -> Vec<(&'static str, String, &'static str)> {
    let fixed = |rows: &[(&str, &'static str)]| -> Vec<(String, &'static str)> {
        rows.iter()
            .map(|&(keys, meaning)| (keys.to_owned(), meaning))
            .collect()
    };
    let sections: Vec<(&str, Vec<(String, &str)>)> = vec![
        (
            "HOME",
            fixed(&[
                ("n", "new note"),
                ("/", "search titles and text"),
                ("j k  ↵", "choose a folder or note · open it"),
                ("d", "delete the chosen note, after asking"),
                ("h l  Tab", "move between folders and notes"),
                ("c", "toggle Calendar / Notes for this folder"),
                ("h l  j k", "in Calendar: day / week"),
                ("[ ]  T  ↵", "month / today / open or create day"),
                ("r", "resume the latest note"),
                ("g  1 2 3", "graph · switch screens"),
                ("2", "back to the note being written"),
                ("t  ^T", "switch theme (Ctrl+T works everywhere)"),
                (
                    "f",
                    "full-screen scenery · f or Esc to return · t for theme",
                ),
            ]),
        ),
        (
            "COMMAND",
            fixed(&[
                (":w :q :wq", "save · home · save and quit"),
                (":new :delete", "create · remove this note"),
                (":graph :preview", "graph · preview"),
                (":table 3x4", "an empty table · columns x rows"),
                (":backup on/off", "local Git snapshots for this vault"),
                (":backup now", "commit saved notes now"),
                (":backup interval", "e.g. 5m; also :backup status"),
            ]),
        ),
        ("EDITOR", editor_help(&app.keys)),
        (
            "GRAPH",
            fixed(&[
                ("h j k l", "plan: what stands beside · inside: the piece"),
                ("H J K L", "plan: the building beside, past the figures"),
                ("↵", "into the building · open a figure or a piece"),
                ("Tab", "the next building, the largest first"),
                ("g  G", "the first building · the last (inside: piece)"),
                ("Esc", "out to the town plan · back where you came from"),
                ("u", "switch the town's ui · the theme's, then each"),
                ("2  1", "back to the note being written · home"),
            ]),
        ),
    ];
    let mut rows = Vec::new();
    for (name, keys) in sections {
        if !rows.is_empty() {
            rows.push(("", String::new(), ""));
        }
        for (i, (key, meaning)) in keys.into_iter().enumerate() {
            rows.push((if i == 0 { name } else { "" }, key, meaning));
        }
    }
    rows
}

/// The rows of the help, with the footer and the border.
fn help_height(app: &App) -> u16 {
    u16::try_from(help_rows(app).len() + 3).unwrap_or(u16::MAX)
}

/// Draws the help scrolled down by the view's `help_scroll`, and returns
/// how many of its rows did not fit.
fn draw_help(frame: &mut Frame, area: Rect, app: &App) -> usize {
    let rows = help_rows(app);
    let [table_area, footer] = area.layout(&Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
    ]));
    let hidden = rows.len().saturating_sub(usize::from(table_area.height));
    let scroll = app.view.help_scroll.min(hidden);
    let rows = rows.into_iter().skip(scroll).map(|(name, key, meaning)| {
        Row::new(vec![
            Cell::from(name).style(Style::new().fg(TAWNY).bold()),
            Cell::from(Line::from(Span::styled(key, Style::new().fg(IVORY).bold()))),
            Cell::from(Span::styled(
                meaning,
                Style::new().fg(mix(GRANITE, IVORY, 0.35)),
            )),
        ])
    });
    frame.render_widget(
        Table::new(
            rows,
            [
                Constraint::Length(8),
                Constraint::Length(17),
                Constraint::Min(10),
            ],
        )
        .column_spacing(1),
        table_area,
    );
    let mut keys = Vec::new();
    if hidden > 0 {
        keys.push(Span::styled("j k", Style::new().fg(TAWNY).bold()));
        keys.push(Span::styled(" scroll  ", Style::new().fg(GRANITE)));
    }
    keys.push(Span::styled("Esc", Style::new().fg(TAWNY).bold()));
    keys.push(Span::styled(" closes", Style::new().fg(GRANITE)));
    // Where the keys can be changed, shortened before the keys are.
    let room = usize::from(footer.width).saturating_sub(Line::from(keys.clone()).width() + 2);
    let config = truncate(&format!("Your own keys: {}", config_path()), room);
    keys.insert(
        0,
        Span::styled(format!("{config}  "), Style::new().fg(GRANITE)),
    );
    frame.render_widget(Line::from(keys).centered(), footer);
    hidden
}

/// The editor's part of the help, each row with whatever keys the keymap
/// gives its actions now.
fn editor_help(keys: &Keymap) -> Vec<(String, &'static str)> {
    use Action::*;
    let (n, i, v) = (Mode::Normal, Mode::Insert, Mode::Visual);
    let join = |actions: &[(Mode, Action)]| {
        actions
            .iter()
            .filter_map(|&(mode, action)| keys.label(mode, action))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let rows = [
        (
            join(&[
                (n, Insert),
                (n, Append),
                (n, AppendLineEnd),
                (n, InsertLineStart),
                (n, OpenBelow),
                (n, OpenAbove),
            ]),
            "insert · append at cursor/end · start · below/above",
        ),
        (join(&[(i, NormalMode)]), "back to Normal"),
        (
            format!(
                "{}  {}",
                join(&[(n, MoveLeft), (n, MoveDown), (n, MoveUp), (n, MoveRight)]),
                join(&[(n, WordForward), (n, WordBackward), (n, WordEnd)])
            ),
            "move by character, line, or word",
        ),
        (
            format!(
                "{}  {}",
                join(&[(n, LineStart), (n, FirstNonblank), (n, LineEnd)]),
                join(&[(n, FirstLine), (n, LastLine)])
            ),
            "line start/first text/end · file ends",
        ),
        (
            join(&[(i, LineStart), (i, LineEnd)]),
            "Insert too: line start · end",
        ),
        (
            join(&[
                (n, DeleteChar),
                (n, DeleteLine),
                (n, DeleteToLineEnd),
                (n, ChangeToLineEnd),
                (n, JoinLines),
                (n, Undo),
            ]),
            "delete · change to end · join · undo",
        ),
        (
            join(&[(n, Visual), (v, DeleteSelection), (v, CopySelection)]),
            "select · delete or copy the selection",
        ),
        (
            join(&[(n, CopyCodeBlock), (n, CopyLine)]),
            "copy the code block · the line",
        ),
        (
            join(&[(n, Save), (n, TogglePreview), (n, Graph)]),
            "save · preview · graph",
        ),
        (
            format!(":q  {}", join(&[(n, Home)])),
            "back to Home to choose another note",
        ),
        (
            format!(":b  {}", join(&[(n, Building)])),
            "back into this note's building in the Graph",
        ),
        (
            join(&[(i, Newline)]),
            "lists and quotes carry on · twice ends the list",
        ),
        (
            join(&[(i, Indent), (i, Outdent)]),
            "nest a list item · bring it back out",
        ),
        (join(&[(n, Files)]), "Normal: the tree of folders and notes"),
    ];
    rows.into_iter()
        .filter(|(keys, _)| !keys.trim().is_empty())
        .map(|(keys, meaning)| (keys.trim().to_owned(), meaning))
        .collect()
}

/// Where the config is, written short.
fn config_path() -> String {
    let Some(path) = crate::config::path() else {
        return "config.toml".into();
    };
    match std::env::var_os("HOME")
        .and_then(|home| path.strip_prefix(home).ok().map(|rest| rest.to_owned()))
    {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}
