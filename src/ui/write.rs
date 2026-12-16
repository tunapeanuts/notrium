//! The Scriptorium, drawn as one elevation rather than a set of panels: a
//! cornice along the top carries each bay's name, slim columns stand between
//! the bays, and a plinth runs underneath. The preview is the side aisle,
//! left in shadow; the page is the nave, a shade lighter, where the writing
//! happens over a faint view of the bay. Notes are chosen on the home
//! screen, so the page and the preview have the whole width between them.

use std::{collections::HashMap, rc::Rc};

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState},
};

use super::{
    bay, chips, display_width, edinburgh, facade::Facade, files, live_mode_color, markdown,
    truncate, venice,
};
use crate::{
    App, INK_MS,
    editor::{Editor, Mode},
    theme::{GOLD, GRANITE, IVORY, MORTAR, NAVE, TAWNY, ThemeId, ease_out_cubic, mix},
};

const GUTTER: u16 = 5;
/// The widest line the nave sets before it leaves equal margins either side.
const MEASURE: u16 = 100;
/// Sand, laid thin under selected text.
const SELECTION: Color = Color::Rgb(64, 60, 53);
const LINE_NUMBER: Color = Color::Rgb(84, 80, 75);

/// Styled, clipped source rows for the current editor revision and palette.
#[derive(Default)]
pub(crate) struct SourceCache {
    revision: u64,
    theme: Option<ThemeId>,
    writing: usize,
    flags: Vec<bool>,
    rows: HashMap<(usize, usize, usize), Rc<Line<'static>>>,
}

impl SourceCache {
    pub(crate) fn clear(&mut self) {
        self.theme = None;
        self.flags.clear();
        self.rows.clear();
    }
    pub(crate) fn get(
        &mut self,
        editor: &Editor,
        writing: usize,
        theme: ThemeId,
        row: usize,
        horizontal: usize,
        width: usize,
    ) -> Rc<Line<'static>> {
        if self.revision != editor.revision
            || self.theme != Some(theme)
            || self.writing != writing
            || self.flags.len() != editor.lines.len()
        {
            self.revision = editor.revision;
            self.theme = Some(theme);
            self.writing = writing;
            self.flags = markdown::code_flags(&editor.lines);
            self.rows.clear();
        }
        let key = (row, horizontal, width);
        if let Some(line) = self.rows.get(&key) {
            return Rc::clone(line);
        }
        let line = Rc::new(visible_line(
            markdown::source_line(&editor.lines[row], self.flags[row]),
            horizontal,
            width,
        ));
        if self.rows.len() >= 256 {
            self.rows.clear();
        }
        self.rows.insert(key, Rc::clone(&line));
        line
    }
}

pub fn draw(frame: &mut Frame, area: Rect, app: &App) -> usize {
    let front = Facade::new(area);
    // The tree of notes, when it is open, has a bay of its own on the left.
    let (tree, bays) = if app.view.files.open {
        let width = (front.bays.width / 4)
            .clamp(22, 34)
            .min(front.bays.width / 2);
        let [tree, column, rest] = front.bays.layout(&Layout::horizontal([
            Constraint::Length(width),
            Constraint::Length(1),
            Constraint::Fill(1),
        ]));
        (Some((tree, column.x)), rest)
    } else {
        (None, front.bays)
    };
    let show_preview = app.view.preview && bays.width >= 76;
    let (nave, column, preview) = if show_preview {
        let [nave, column, preview] = bays.layout(&Layout::horizontal([
            Constraint::Fill(56),
            Constraint::Length(1),
            Constraint::Fill(44),
        ]));
        (nave, Some(column.x), Some(preview))
    } else {
        (bays, None, None)
    };
    frame.render_widget(Block::new().style(Style::new().bg(NAVE)), nave);
    match app.view.theme {
        ThemeId::MontSaintMichel => bay::draw(frame, nave, app.view.anim.clock),
        ThemeId::Edinburgh => edinburgh::draw(frame, nave, app.view.anim.clock),
        ThemeId::Venice => venice::draw(frame, nave, app.view.anim.clock),
    }

    // Cornice and plinth take on the colour of the current mode over the page.
    let columns: Vec<u16> = tree.map(|(_, x)| x).into_iter().chain(column).collect();
    let lit = mix(MORTAR, live_mode_color(app), 0.55);
    front.build(frame.buffer_mut(), &columns, Some((nave, lit)));
    if let Some((tree, _)) = tree {
        frame.render_widget(Block::new().style(Style::new().bg(NAVE)), tree);
        let vault = app
            .vault
            .root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        front.name(frame.buffer_mut(), tree, &vault);
        files::draw(frame, front.inner(tree, 1), app);
    }
    if let Some(preview) = preview {
        front.name(frame.buffer_mut(), preview, "Preview");
        draw_preview(frame, front.inner(preview, 2), app);
    }
    draw_page(frame, nave, &front, app)
}

/// Only the thumb: the column beside it already draws the line.
fn thin_scrollbar(color: Color) -> Scrollbar<'static> {
    Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(None)
        .end_symbol(None)
        .track_symbol(None)
        .thumb_symbol("┃")
        .thumb_style(Style::new().fg(color))
}

fn draw_page(frame: &mut Frame, nave: Rect, front: &Facade, app: &App) -> usize {
    let accent = live_mode_color(app);
    let Some(note) = app.vault.notes.get(app.view.writing) else {
        frame.render_widget(
            Paragraph::new(vec![
                Line::default(),
                Line::from("The page is blank.".fg(GRANITE)),
                Line::from(chips(&[("^N", "begin a note")])),
            ])
            .centered(),
            front.inner(nave, 1),
        );
        return 0;
    };

    let words = app.editor_words();
    let mut title = vec![Span::styled(
        truncate(&note.title, usize::from(nave.width.saturating_sub(8))),
        Style::new().fg(IVORY).bold(),
    )];
    if app.editor.modified {
        title.push(Span::styled(" ●", Style::new().fg(TAWNY)));
    }
    let buf = frame.buffer_mut();
    front.title(buf, nave, title);
    front.foot(
        buf,
        nave,
        vec![
            Span::styled(words.to_string(), Style::new().fg(mix(GRANITE, IVORY, 0.4))),
            Span::styled(" words", Style::new().fg(GRANITE)),
        ],
    );

    // The text column keeps a readable measure and stands centred in the nave.
    let inner = front.inner(nave, 1);
    let span = inner.width.min(GUTTER + MEASURE + 1);
    let left = inner.x + (inner.width - span) / 2;
    if span < 8 || inner.height == 0 {
        return 0;
    }
    let view_rows = usize::from(inner.height);
    let text = Rect::new(left + GUTTER, inner.y, span - GUTTER - 1, inner.height);
    let content_width = usize::from(text.width);
    let horizontal = app
        .editor
        .lines
        .get(app.editor.row)
        .map(|line| horizontal_scroll(line, app.editor.col, content_width))
        .unwrap_or(0);
    let selection = app.editor.selection();
    for visual_row in 0..usize::from(text.height) {
        let row = app.editor.scroll + visual_row;
        if row >= app.editor.lines.len() {
            break;
        }
        let y = text.y + visual_row as u16;
        let active = row == app.editor.row;
        if active && app.editor.mode != Mode::Visual {
            buf.set_style(
                Rect::new(nave.x, y, nave.width, 1),
                Style::new().bg(mix(NAVE, accent, 0.08)),
            );
        }
        let number = Line::from(vec![
            Span::styled(
                format!("{:>3} ", row + 1),
                Style::new().fg(if active { IVORY } else { LINE_NUMBER }),
            ),
            Span::styled(if active { "▎" } else { " " }, Style::new().fg(accent)),
        ]);
        buf.set_line(left, y, &number, GUTTER);
        let line = app.source_visible_line(row, horizontal, content_width);
        buf.set_line(text.x, y, &line, text.width);
        // A little calm water after each line, so ripples never touch the text.
        let end = text.x + (line.width() as u16).min(text.width);
        for x in end..(end + 2).min(text.right()) {
            buf[(x, y)].set_symbol(" ");
        }

        if let Some(((start_row, start_col), (end_row, end_col))) = selection
            && row >= start_row
            && row <= end_row
        {
            let chars: Vec<char> = app.editor.lines[row].chars().collect();
            let from = if row == start_row { start_col } else { 0 };
            let to = if row == end_row {
                end_col + 1
            } else {
                chars.len() + 1
            };
            let mut x = 0;
            for (col, ch) in chars.iter().chain([&' ']).enumerate() {
                let width = display_width(*ch).max(1);
                if col >= from
                    && col < to
                    && x + width > horizontal
                    && x < horizontal + content_width
                {
                    let cell_x = text.x + (x.saturating_sub(horizontal)) as u16;
                    buf.set_style(
                        Rect::new(cell_x, y, width as u16, 1).intersection(text),
                        Style::new().bg(SELECTION),
                    );
                }
                x += width;
            }
        }
    }

    // Fresh ink catches the light for a moment, then dries to the page.
    for &(row, col, at) in &app.view.anim.ink {
        let t = app.progress(Some(at), INK_MS);
        if t >= 1.0
            || row < app.editor.scroll
            || row >= app.editor.scroll + usize::from(text.height)
        {
            continue;
        }
        let Some(line) = app.editor.lines.get(row) else {
            continue;
        };
        let x: usize = line.chars().take(col).map(display_width).sum();
        if x < horizontal || x >= horizontal + content_width {
            continue;
        }
        let position = Position::new(
            text.x + (x - horizontal) as u16,
            text.y + (row - app.editor.scroll) as u16,
        );
        if let Some(cell) = buf.cell_mut(position) {
            let glow = 1.0 - ease_out_cubic(t);
            cell.fg = mix(cell.fg, GOLD, glow);
            cell.bg = mix(cell.bg, Color::Rgb(66, 55, 38), glow * 0.7);
            if glow > 0.5 {
                cell.modifier.insert(Modifier::BOLD);
            }
        }
    }

    if app.editor.mode != Mode::Command
        && !app.view.files.open
        && app.editor.row >= app.editor.scroll
        && app.editor.row < app.editor.scroll + usize::from(text.height)
    {
        let line = &app.editor.lines[app.editor.row];
        let prefix: usize = line.chars().take(app.editor.col).map(display_width).sum();
        let x = text.x + prefix.saturating_sub(horizontal) as u16;
        let y = text.y + (app.editor.row - app.editor.scroll) as u16;
        if x < text.right() && y < text.bottom() {
            frame.set_cursor_position((x, y));
        }
    }

    let total = app.editor.lines.len();
    if total > usize::from(text.height) {
        let mut scroll = ScrollbarState::new(total.saturating_sub(usize::from(text.height)))
            .position(app.editor.scroll);
        let track = Rect::new(nave.right().saturating_sub(1), inner.y, 1, inner.height);
        frame.render_stateful_widget(thin_scrollbar(accent), track, &mut scroll);
    }
    view_rows
}

fn draw_preview(frame: &mut Frame, area: Rect, app: &App) {
    // The code block `yc` would copy shows its key.
    let copy = crate::editor::code_block(&app.editor.lines, app.editor.row).map(|(open, _)| open);
    let page = app.preview_page(area.width, copy);
    // Keep the preview level with the editor: its top shows what the
    // editor's top line became.
    let offset = page
        .starts
        .get(app.editor.scroll)
        .copied()
        .unwrap_or(0)
        .min(page.lines.len().saturating_sub(1)) as u16;
    let visible = page
        .lines
        .iter()
        .skip(usize::from(offset))
        .take(usize::from(area.height))
        .cloned()
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(visible), area);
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

/// Clip styled Markdown spans by terminal cells, preserving colours and CJK alignment.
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
