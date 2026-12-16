//! The tree of the vault's folders and notes, in a bay beside the page.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{HighlightSpacing, List, ListItem, ListState, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use super::truncate;
use crate::{
    App,
    app::files::Entry,
    theme::{APSE, GOLD, GRANITE, IVORY, MORTAR, TAWNY, mix},
};

/// Draws the tree in `area`, the chosen row kept in sight: folders open or
/// folded with how many notes they hold, and the note on the page marked.
pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let entries = app.file_entries();
    if entries.is_empty() {
        frame.render_widget(Paragraph::new("No notes yet.".fg(GRANITE)), area);
        return;
    }
    let chosen = app.view.files.chosen.min(entries.len() - 1);
    let visible = usize::from(area.height).max(1);
    let start = chosen
        .saturating_sub(visible / 2)
        .min(entries.len().saturating_sub(visible));
    let width = usize::from(area.width).saturating_sub(2);
    let items: Vec<ListItem> = entries[start..(start + visible).min(entries.len())]
        .iter()
        .map(|entry| {
            let indent = "  ".repeat(entry.depth());
            let room = width.saturating_sub(indent.width() + 2);
            ListItem::new(Line::from(match entry {
                Entry::Folder { path, notes, .. } => {
                    let open = app.view.files.unfolded.contains(path);
                    let count = notes.to_string();
                    let name = path.rsplit('/').next().unwrap_or(path);
                    let name = truncate(name, room.saturating_sub(count.len() + 1));
                    let gap = room.saturating_sub(name.width() + count.len());
                    vec![
                        Span::raw(indent),
                        Span::styled(if open { "▾ " } else { "▸ " }, Style::new().fg(TAWNY)),
                        Span::styled(name, Style::new().fg(mix(GRANITE, IVORY, 0.45))),
                        Span::raw(" ".repeat(gap)),
                        Span::styled(count, Style::new().fg(MORTAR)),
                    ]
                }
                Entry::Note { index, .. } => {
                    let writing = *index == app.view.writing;
                    let title = truncate(&app.vault.notes[*index].title, room);
                    vec![
                        Span::raw(indent),
                        if writing {
                            Span::styled("◆ ", Style::new().fg(GOLD))
                        } else {
                            Span::styled("◇ ", Style::new().fg(MORTAR))
                        },
                        Span::styled(title, Style::new().fg(if writing { GOLD } else { IVORY })),
                    ]
                }
            }))
        })
        .collect();
    let mut state = ListState::default().with_selected(Some(chosen - start));
    frame.render_stateful_widget(
        List::new(items)
            .highlight_symbol(Line::from(Span::styled("▌ ", Style::new().fg(TAWNY))))
            .highlight_spacing(HighlightSpacing::Always)
            .highlight_style(Style::new().bg(APSE).add_modifier(Modifier::BOLD)),
        area,
        &mut state,
    );
}
