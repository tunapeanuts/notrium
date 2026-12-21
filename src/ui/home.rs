//! The home screen: the folders and their notes in the middle, ready to
//! open, over the whole bay of Mont-Saint-Michel: the Mount on the horizon
//! above them and the sea spreading out around them.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Clear, HighlightSpacing, List, ListItem, ListState, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use super::{
    Scene, bay, chips, dubrovnik, edinburgh, fuji, pane, relative_time, tokyo, truncate, venice,
    yozakura,
};
use crate::{
    App, calendar,
    theme::{APSE, GRANITE, IVORY, MORTAR, NAVE, TAWNY, ThemeId, mix},
    vault::Folder,
};

pub fn draw(frame: &mut Frame, area: Rect, app: &App, scene: &Scene) {
    // Folders on the left, the chosen folder's notes on the right, as tall
    // as they need; on a narrow screen, whichever of the two has the keys.
    let folders = app.vault.folders();
    let folder = &chosen_folder(app, &folders).0;
    let shown = chosen_folder(app, &folders).1;
    let wanted = u16::try_from(
        shown
            .max(folders.len() + 3)
            .max(if app.calendar_for(folder) { 12 } else { 0 }),
    )
    .unwrap_or(u16::MAX)
    .saturating_add(2);
    // On the bay the lists keep to about half the height, leaving the sky
    // above them and the water around them; they scroll when longer.
    let spacious = area.height >= 20 && area.width >= 60;
    let limit = if spacious {
        (area.height * 11 / 20).max(8)
    } else {
        area.height.saturating_sub(2)
    };
    let height = wanted.max(8).min(limit).max(area.height.min(5));
    let width = if area.width >= 84 {
        30 + 2 + if area.width >= 100 { 58 } else { 50 }
    } else {
        area.width.saturating_sub(4).min(50)
    };

    // Leave most of the free space above the lists for the panorama.
    let panels = if spacious {
        let free = area.height - height;
        Rect::new(
            area.x + (area.width - width) / 2,
            area.y + free * 17 / 20,
            width,
            height,
        )
    } else {
        area.centered(Constraint::Length(width), Constraint::Length(height))
    };

    if area.width >= 84 {
        let [left, right] = panels
            .layout(&Layout::horizontal([Constraint::Length(30), Constraint::Fill(1)]).spacing(2));
        // The panes are solid: the bay does not show through them.
        frame.render_widget(Clear, left);
        frame.render_widget(Clear, right);
        draw_folders(frame, left, app, scene, &folders);
        draw_content(frame, right, app, &folders);
    } else if app.view.home_on_folders {
        frame.render_widget(Clear, panels);
        draw_folders(frame, panels, app, scene, &folders);
    } else {
        frame.render_widget(Clear, panels);
        draw_content(frame, panels, app, &folders);
    }
}

/// The landscape's geometry follows the terminal, independently of the panes.
pub(super) fn draw_panorama(frame: &mut Frame, app: &App) {
    let area = frame.area();
    // The original Home composition left roughly a quarter of the screen
    // above the horizon when its lists filled about half the body. Keep
    // that framing in both modes, with enough sky for small landmarks.
    let horizon = (area.height / 4).max(5);
    let clock = app.view.anim.clock;
    match app.view.theme {
        ThemeId::MontSaintMichel => bay::panorama(frame, area, horizon, clock),
        ThemeId::Edinburgh => edinburgh::panorama(frame, area, horizon, clock),
        ThemeId::Venice => venice::panorama(frame, area, horizon, clock),
        ThemeId::Dubrovnik => dubrovnik::panorama(frame, area, horizon, clock),
        ThemeId::MidnightTokyo => tokyo::panorama(frame, area, horizon, clock),
        ThemeId::MountFuji => fuji::panorama(frame, area, horizon, clock),
        ThemeId::Yozakura => yozakura::panorama(frame, area, horizon, clock),
    }
}

fn draw_content(frame: &mut Frame, area: Rect, app: &App, folders: &[(Folder, usize)]) {
    if app.calendar_for(&chosen_folder(app, folders).0) {
        draw_calendar(frame, area, app, folders);
    } else {
        draw_notes(frame, area, app, folders);
    }
}

fn draw_calendar(frame: &mut Frame, area: Rect, app: &App, folders: &[(Folder, usize)]) {
    let folder = &chosen_folder(app, folders).0;
    let block = home_pane(folder.label(), "▦", !app.view.home_on_folders);
    let inner = block.inner(area);
    let dates = app.calendar_dates(folder);
    let selected = app.view.calendar_date;
    let first = calendar::grid_start(selected);
    let today = calendar::today();
    let mut lines = vec![
        Line::from(format!(
            "{} / {:02}",
            selected.year(),
            u8::from(selected.month())
        ))
        .centered()
        .style(Style::new().fg(IVORY).bold()),
        Line::from(" Mo   Tu   We   Th   Fr   Sa   Su")
            .centered()
            .style(Style::new().fg(GRANITE)),
    ];
    for week in 0..6 {
        let mut spans = Vec::with_capacity(7);
        for day in 0..7 {
            let date = calendar::move_days(first, week * 7 + day);
            let has_note = dates.contains_key(&date);
            let label = format!("{:>2}{}  ", date.day(), if has_note { "•" } else { " " });
            let color = if date == selected {
                TAWNY
            } else if date == today {
                IVORY
            } else if date.month() != selected.month() {
                MORTAR
            } else if has_note {
                IVORY
            } else {
                GRANITE
            };
            let mut style = Style::new().fg(color);
            if date == selected {
                style = style.bg(APSE).bold();
            }
            spans.push(Span::styled(label, style));
        }
        lines.push(Line::from(spans).centered());
    }
    let selected_notes = dates.get(&selected);
    let detail = selected_notes
        .and_then(|notes| notes.first())
        .map(|&index| app.vault.notes[index].title.as_str())
        .unwrap_or("Enter to write this day");
    lines.push(
        Line::from(format!(
            " {}  {}",
            calendar::date_label(selected),
            truncate(detail, usize::from(inner.width).saturating_sub(14))
        ))
        .style(Style::new().fg(IVORY)),
    );
    lines
        .push(Line::from(" h/l day  j/k week  [/] month  c notes").style(Style::new().fg(GRANITE)));
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// The folder chosen on the home screen, kept in range.
fn chosen_folder<'a>(app: &App, folders: &'a [(Folder, usize)]) -> &'a (Folder, usize) {
    &folders[app.view.home_folder.min(folders.len() - 1)]
}

/// A pane on the home screen, its border brighter while it has the keys.
fn home_pane<'a>(title: &'a str, glyph: &'a str, focused: bool) -> Block<'a> {
    pane(title, glyph, TAWNY).border_style(Style::new().fg(if focused {
        mix(MORTAR, TAWNY, 0.55)
    } else {
        MORTAR
    }))
}

/// The highlight for a list: a bar of stone colour while it has the keys,
/// a faint mark of where it stands otherwise.
fn chosen_style(focused: bool) -> (Line<'static>, Style) {
    if focused {
        (
            Line::from("▌ ".fg(TAWNY)),
            Style::new().bg(APSE).add_modifier(Modifier::BOLD),
        )
    } else {
        (
            Line::from("▏ ".fg(MORTAR)),
            Style::new().bg(mix(APSE, NAVE, 0.5)),
        )
    }
}

/// The chosen folder's notes, most recent first.
fn draw_notes(frame: &mut Frame, area: Rect, app: &App, folders: &[(Folder, usize)]) {
    let folder = &chosen_folder(app, folders).0;
    let focused = !app.view.home_on_folders;
    let block = home_pane(folder.label(), "✦", focused);
    let inner_width = usize::from(block.inner(area).width).saturating_sub(2);
    let notes = app.vault.notes_in(folder);
    if notes.is_empty() {
        frame.render_widget(
            Paragraph::new(vec![
                Line::default(),
                Line::from("No notes yet.".fg(GRANITE)),
                Line::from(chips(&[("n", "write the first note")])),
            ])
            .centered()
            .block(block),
            area,
        );
        return;
    }
    let selected = app.view.home_selected.min(notes.len() - 1);
    let visible = usize::from(block.inner(area).height).max(1);
    let start = selected
        .saturating_sub(visible / 2)
        .min(notes.len().saturating_sub(visible));
    let items: Vec<ListItem> = notes[start..(start + visible).min(notes.len())]
        .iter()
        .copied()
        .map(|index| {
            let note = &app.vault.notes[index];
            let when = relative_time(note.modified);
            let title = truncate(&note.title, inner_width.saturating_sub(when.width() + 4));
            let gap = inner_width.saturating_sub(title.width() + when.width() + 2);
            ListItem::new(Line::from(vec![
                Span::styled("◇ ", Style::new().fg(MORTAR)),
                Span::styled(title, Style::new().fg(IVORY)),
                Span::raw(" ".repeat(gap)),
                Span::styled(when, Style::new().fg(GRANITE)),
            ]))
        })
        .collect();
    let (symbol, style) = chosen_style(focused);
    let mut state = ListState::default().with_selected(Some(selected - start));
    frame.render_stateful_widget(
        List::new(items)
            .block(block)
            .highlight_symbol(symbol)
            .highlight_spacing(HighlightSpacing::Always)
            .highlight_style(style),
        area,
        &mut state,
    );
}

/// Every note, each top-level folder, and the unfiled notes, with how many
/// each holds; the vault's words and links beneath.
fn draw_folders(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    scene: &Scene,
    folders: &[(Folder, usize)],
) {
    let focused = app.view.home_on_folders;
    let block = home_pane("Folders", "◈", focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [list_area, _, stats_area] = inner.layout(&Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(u16::from(inner.height > folders.len() as u16 + 1)),
        Constraint::Length(1),
    ]));
    let width = usize::from(list_area.width).saturating_sub(2);
    let items: Vec<ListItem> = folders
        .iter()
        .map(|(folder, count)| {
            let count = count.to_string();
            let calendar_mark = if app.calendar_for(folder) { " ▦" } else { "" };
            let name = truncate(
                folder.label(),
                width.saturating_sub(count.len() + calendar_mark.len() + 1),
            );
            let gap = width.saturating_sub(name.width() + count.len() + calendar_mark.width());
            let tone = if *folder == Folder::All {
                IVORY
            } else {
                mix(GRANITE, IVORY, 0.45)
            };
            ListItem::new(Line::from(vec![
                Span::styled(name, Style::new().fg(tone)),
                Span::styled(calendar_mark, Style::new().fg(TAWNY)),
                Span::raw(" ".repeat(gap)),
                Span::styled(count, Style::new().fg(GRANITE)),
            ]))
        })
        .collect();
    let (symbol, style) = chosen_style(focused);
    let mut state =
        ListState::default().with_selected(Some(app.view.home_folder.min(folders.len() - 1)));
    frame.render_stateful_widget(
        List::new(items)
            .highlight_symbol(symbol)
            .highlight_spacing(HighlightSpacing::Always)
            .highlight_style(style),
        list_area,
        &mut state,
    );
    let words = app.vault.total_words();
    frame.render_widget(
        Line::from(vec![
            Span::styled(format!("{words}"), Style::new().fg(IVORY).bold()),
            Span::styled(" words · ", Style::new().fg(GRANITE)),
            Span::styled(
                format!("{}", scene.links.len()),
                Style::new().fg(IVORY).bold(),
            ),
            Span::styled(" links", Style::new().fg(GRANITE)),
        ])
        .centered(),
        stats_area,
    );
}
