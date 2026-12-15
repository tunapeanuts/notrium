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

use super::{Scene, bay, chips, glass, pane, relative_time, truncate};
use crate::{
    App,
    theme::{APSE, GRANITE, IVORY, MORTAR, NAVE, TAWNY, ThemeId, mix},
    vault::Folder,
};

pub fn draw(frame: &mut Frame, area: Rect, app: &App, scene: &Scene) {
    // Folders on the left, the chosen folder's notes on the right, as tall
    // as they need; on a narrow screen, whichever of the two has the keys.
    let folders = app.vault.folders();
    let shown = app.vault.notes_in(&chosen_folder(app, &folders).0).len();
    let wanted = u16::try_from(shown.max(folders.len() + 3))
        .unwrap_or(u16::MAX)
        .saturating_add(2);
    // On the bay the lists keep to about half the height, leaving the sky
    // above them and the water around them; they scroll when longer.
    let scenic = area.height >= 20 && area.width >= 60;
    let limit = if scenic {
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

    // The bay fills the screen: the Mount stands in the sky, and the lists
    // lie on the water a few rows below the horizon, so its reflection
    // shows above them.
    let panels = if scenic {
        let free = area.height - height;
        let horizon = free * 11 / 20;
        if app.theme == ThemeId::Stone {
            bay::panorama(frame, area, horizon, app.anim.clock);
        } else {
            glass::draw(frame, area, app.anim.clock, true);
        }
        Rect::new(
            area.x + (area.width - width) / 2,
            area.y + horizon + free * 6 / 20,
            width,
            height,
        )
    } else {
        if app.theme == ThemeId::SainteChapelle {
            glass::draw(frame, area, app.anim.clock, true);
        }
        area.centered(Constraint::Length(width), Constraint::Length(height))
    };

    if area.width >= 84 {
        let [left, right] = panels
            .layout(&Layout::horizontal([Constraint::Length(30), Constraint::Fill(1)]).spacing(2));
        // The panes are solid: the bay does not show through them.
        frame.render_widget(Clear, left);
        frame.render_widget(Clear, right);
        draw_folders(frame, left, app, scene, &folders);
        draw_notes(frame, right, app, &folders);
    } else if app.home_on_folders {
        frame.render_widget(Clear, panels);
        draw_folders(frame, panels, app, scene, &folders);
    } else {
        frame.render_widget(Clear, panels);
        draw_notes(frame, panels, app, &folders);
    }
}

/// The folder chosen on the home screen, kept in range.
fn chosen_folder<'a>(app: &App, folders: &'a [(Folder, usize)]) -> &'a (Folder, usize) {
    &folders[app.home_folder.min(folders.len() - 1)]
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
    let focused = !app.home_on_folders;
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
    let selected = app.home_selected.min(notes.len() - 1);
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
    let focused = app.home_on_folders;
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
            let name = truncate(folder.label(), width.saturating_sub(count.len() + 1));
            let gap = width.saturating_sub(name.width() + count.len());
            let tone = if *folder == Folder::All {
                IVORY
            } else {
                mix(GRANITE, IVORY, 0.45)
            };
            ListItem::new(Line::from(vec![
                Span::styled(name, Style::new().fg(tone)),
                Span::raw(" ".repeat(gap)),
                Span::styled(count, Style::new().fg(GRANITE)),
            ]))
        })
        .collect();
    let (symbol, style) = chosen_style(focused);
    let mut state =
        ListState::default().with_selected(Some(app.home_folder.min(folders.len() - 1)));
    frame.render_stateful_widget(
        List::new(items)
            .highlight_symbol(symbol)
            .highlight_spacing(HighlightSpacing::Always)
            .highlight_style(style),
        list_area,
        &mut state,
    );
    let words: usize = app.vault.notes.iter().map(|note| note.words()).sum();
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
