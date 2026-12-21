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
    bay, chips, display_width, dubrovnik, edinburgh, facade::Facade, files, fuji, live_mode_color,
    markdown, tokyo, truncate, venice, yozakura,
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

/// One source line set in display rows: where each row begins, as a char
/// index into the line, and the styled text of each row.
pub(crate) struct Wrapped {
    pub starts: Vec<usize>,
    pub rows: Vec<Line<'static>>,
}

/// Styled, wrapped source lines for the current editor revision and palette.
#[derive(Default)]
pub(crate) struct SourceCache {
    revision: u64,
    theme: Option<ThemeId>,
    writing: usize,
    flags: Vec<bool>,
    rows: HashMap<(usize, usize), Rc<Wrapped>>,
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
        width: usize,
    ) -> Rc<Wrapped> {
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
        let key = (row, width);
        if let Some(wrapped) = self.rows.get(&key) {
            return Rc::clone(wrapped);
        }
        let text = &editor.lines[row];
        let styled = markdown::source_line(text, self.flags[row]);
        let starts = wrap_starts(text, width);
        let rows = starts
            .iter()
            .enumerate()
            .map(|(k, &from)| slice(&styled, from, starts.get(k + 1).copied()))
            .collect();
        let wrapped = Rc::new(Wrapped { starts, rows });
        if self.rows.len() >= 256 {
            self.rows.clear();
        }
        self.rows.insert(key, Rc::clone(&wrapped));
        wrapped
    }
}

/// Draws the editor screen and returns the page's text rows and width.
pub fn draw(frame: &mut Frame, area: Rect, app: &App) -> (usize, usize) {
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
        ThemeId::Dubrovnik => dubrovnik::draw(frame, nave, app.view.anim.clock),
        ThemeId::MidnightTokyo => tokyo::draw(frame, nave, app.view.anim.clock),
        ThemeId::MountFuji => fuji::draw(frame, nave, app.view.anim.clock),
        ThemeId::Yozakura => yozakura::draw(frame, nave, app.view.anim.clock),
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
    // The cursor stays on the page whatever width the page was given, and
    // the preview follows the line the page begins with.
    let page = Page::new(&front, nave);
    let (top, skip) = page.map_or((app.editor.scroll, 0), |page| {
        fit_scroll(
            app,
            app.editor.scroll,
            usize::from(page.text.height),
            usize::from(page.text.width),
        )
    });
    if let Some(preview) = preview {
        front.name(frame.buffer_mut(), preview, "Preview");
        draw_preview(frame, front.inner(preview, 2), app, top);
    }
    draw_page(frame, nave, &front, app, page, (top, skip))
}

/// Where the page sets its text: a readable measure, centred in the nave,
/// with the line numbers in a gutter to its left.
#[derive(Clone, Copy)]
struct Page {
    inner: Rect,
    left: u16,
    text: Rect,
}

impl Page {
    fn new(front: &Facade, nave: Rect) -> Option<Self> {
        let inner = front.inner(nave, 1);
        let span = inner.width.min(GUTTER + MEASURE + 1);
        if span < 8 || inner.height == 0 {
            return None;
        }
        let left = inner.x + (inner.width - span) / 2;
        // One cell is left after the text for the cursor at the end of a
        // full row.
        let text = Rect::new(left + GUTTER, inner.y, span - GUTTER - 1, inner.height);
        Some(Self { inner, left, text })
    }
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

fn draw_page(
    frame: &mut Frame,
    nave: Rect,
    front: &Facade,
    app: &App,
    page: Option<Page>,
    (top, skip): (usize, usize),
) -> (usize, usize) {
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
        return (0, 0);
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

    let Some(Page { inner, left, text }) = page else {
        return (0, 0);
    };
    let width = usize::from(text.width);
    let selection = app.editor.selection();
    // Each line on the page, with the screen row its first row falls on;
    // that is above the page when the top line's first rows are scrolled
    // away.
    let mut placed: Vec<(usize, i32, Rc<Wrapped>)> = Vec::new();
    let mut first = i32::from(text.y) - skip as i32;
    let mut row = top;
    while row < app.editor.lines.len() && first < i32::from(text.bottom()) {
        let wrapped = app.source_rows(row, width);
        let next = first + wrapped.rows.len() as i32;
        placed.push((row, first, wrapped));
        first = next;
        row += 1;
    }
    for (row, first, wrapped) in &placed {
        let (row, active) = (*row, *row == app.editor.row);
        let chars: Vec<char> = app.editor.lines[row].chars().collect();
        for (k, line) in wrapped.rows.iter().enumerate() {
            let Ok(y) = u16::try_from(first + k as i32) else {
                continue;
            };
            if y < text.y || y >= text.bottom() {
                continue;
            }
            if active && app.editor.mode != Mode::Visual {
                buf.set_style(
                    Rect::new(nave.x, y, nave.width, 1),
                    Style::new().bg(mix(NAVE, accent, 0.08)),
                );
            }
            // The number stands beside a line's first row only.
            let number = if k == 0 {
                format!("{:>3} ", row + 1)
            } else {
                " ".repeat(4)
            };
            let gutter = Line::from(vec![
                Span::styled(
                    number,
                    Style::new().fg(if active { IVORY } else { LINE_NUMBER }),
                ),
                Span::styled(if active { "▎" } else { " " }, Style::new().fg(accent)),
            ]);
            buf.set_line(left, y, &gutter, GUTTER);
            buf.set_line(text.x, y, line, text.width);
            // A little calm water after each row, so ripples never touch the text.
            let end = text.x + (line.width() as u16).min(text.width);
            for x in end..(end + 2).min(text.right()) {
                buf[(x, y)].set_symbol(" ");
            }

            if let Some(((start_row, start_col), (end_row, end_col))) = selection
                && row >= start_row
                && row <= end_row
            {
                let from = if row == start_row { start_col } else { 0 };
                let to = if row == end_row {
                    end_col + 1
                } else {
                    chars.len() + 1
                };
                // The row's characters, and on its last row the line's end.
                let begin = wrapped.starts[k];
                let stop = wrapped
                    .starts
                    .get(k + 1)
                    .copied()
                    .unwrap_or(chars.len() + 1);
                let mut x = 0;
                for col in begin..stop {
                    let ch = chars.get(col).copied().unwrap_or(' ');
                    let cells = display_width(ch).max(1);
                    if col >= from && col < to && x < width {
                        buf.set_style(
                            Rect::new(text.x + x as u16, y, cells as u16, 1).intersection(text),
                            Style::new().bg(SELECTION),
                        );
                    }
                    x += cells;
                }
            }
        }
    }
    // Where a character of a line on the page stands on the screen.
    let locate_on_screen = |row: usize, col: usize| -> Option<(usize, i32)> {
        let (_, first, wrapped) = placed.iter().find(|(placed, ..)| *placed == row)?;
        let k = row_of(&wrapped.starts, col);
        let x = app.editor.lines[row]
            .chars()
            .skip(wrapped.starts[k])
            .take(col - wrapped.starts[k])
            .map(display_width)
            .sum();
        Some((x, first + k as i32))
    };

    // Fresh ink catches the light for a moment, then dries to the page.
    for &(row, col, at) in &app.view.anim.ink {
        let t = app.progress(Some(at), INK_MS);
        if t >= 1.0 || row >= app.editor.lines.len() {
            continue;
        }
        let Some((x, y)) = locate_on_screen(row, col) else {
            continue;
        };
        let Ok(y) = u16::try_from(y) else {
            continue;
        };
        if x >= width || y < text.y || y >= text.bottom() {
            continue;
        }
        if let Some(cell) = buf.cell_mut(Position::new(text.x + x as u16, y)) {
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
        && let Some((x, y)) = locate_on_screen(app.editor.row, app.editor.col)
        && let Ok(y) = u16::try_from(y)
        && y >= text.y
        && y < text.bottom()
    {
        // Spaces may run past the edge of a row; the cursor waits at it.
        frame.set_cursor_position((text.x + x.min(width) as u16, y));
    }

    let total = app.editor.lines.len();
    if total > usize::from(text.height) {
        let mut scroll =
            ScrollbarState::new(total.saturating_sub(usize::from(text.height))).position(top);
        let track = Rect::new(nave.right().saturating_sub(1), inner.y, 1, inner.height);
        frame.render_stateful_widget(thin_scrollbar(accent), track, &mut scroll);
    }
    (usize::from(inner.height), width)
}

fn draw_preview(frame: &mut Frame, area: Rect, app: &App, top: usize) {
    // The code block `yc` would copy shows its key.
    let copy = crate::editor::code_block(&app.editor.lines, app.editor.row).map(|(open, _)| open);
    let page = app.preview_page(area.width, copy);
    let editor = &app.editor;
    let len = editor
        .lines
        .get(editor.row)
        .map_or(0, |line| line.chars().count());
    let offset = preview_offset(
        &page,
        usize::from(area.height),
        top,
        (editor.row, editor.col, len),
    );
    let visible = page
        .lines
        .iter()
        .skip(offset)
        .take(usize::from(area.height))
        .cloned()
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(visible), area);
}

/// The first row of the preview to show, on a preview `height` rows tall.
/// The preview keeps level with the editor, its top showing what the
/// editor's `top` line became; but set text can run longer than its source,
/// so it scrolls on as far as it must to show the cursor's line, given as
/// (row, col, chars in the line). That keeps the end of a note in view
/// while it is written.
fn preview_offset(
    page: &markdown::Page,
    height: usize,
    top: usize,
    (row, col, len): (usize, usize, usize),
) -> usize {
    let total = page.lines.len();
    let level = page.starts.get(top).copied().unwrap_or(0);
    let start = page.starts.get(row).copied().unwrap_or(total);
    // The lines of a math block all begin where the block does.
    let end = page
        .starts
        .iter()
        .skip(row + 1)
        .copied()
        .find(|&next| next > start)
        .unwrap_or(total)
        .max(start);
    // A line set taller than the preview shows as far as the cursor has
    // come along it, and a row more.
    let bottom = if end - start <= height {
        end
    } else {
        (start + (end - start) * col / len.max(1) + 2).min(end)
    };
    level
        .max(bottom.saturating_sub(height))
        .min(total.saturating_sub(1))
}

/// The line to show at the top of the page, and how many of its first rows
/// to leave above the page, so that the cursor's row is on a page `height`
/// rows tall and `width` cells wide. The page stays at `scroll` when the
/// cursor is in view from there, and otherwise moves as little as it must.
pub(crate) fn fit_scroll(app: &App, scroll: usize, height: usize, width: usize) -> (usize, usize) {
    let editor = &app.editor;
    if editor.lines.is_empty() {
        return (0, 0);
    }
    let height = height.max(1);
    let row = editor.row.min(editor.lines.len() - 1);
    let rows = |line: usize| app.source_rows(line, width).starts.len();
    let below = row_of(&app.source_rows(row, width).starts, editor.col) + 1;
    if row <= scroll {
        return (row, below.saturating_sub(height));
    }
    // Rows from the top down to the cursor's, counted no further than a page.
    let mut used = below;
    for line in scroll..row {
        used += rows(line);
        if used > height {
            break;
        }
    }
    if used <= height {
        return (scroll, 0);
    }
    if below > height {
        return (row, below - height);
    }
    let (mut top, mut used) = (row, below);
    while top > scroll && used + rows(top - 1) <= height {
        top -= 1;
        used += rows(top);
    }
    (top, 0)
}

/// Which display row of a wrapped line holds char `col`.
fn row_of(starts: &[usize], col: usize) -> usize {
    starts
        .partition_point(|&start| start <= col)
        .saturating_sub(1)
}

/// Where each display row of `line` begins, as char indices, when the line
/// is set `width` cells wide. A row breaks before a word, or beside a wide
/// character such as a kanji, keeping closing punctuation off the start of
/// a row; a word wider than a row is cut. Spaces may run past the edge
/// rather than begin a row.
pub(crate) fn wrap_starts(line: &str, width: usize) -> Vec<usize> {
    let width = width.max(2);
    let chars: Vec<char> = line.chars().collect();
    let mut starts = vec![0];
    let mut used = 0;
    let mut opening: Option<usize> = None;
    for (i, &ch) in chars.iter().enumerate() {
        if i > starts[starts.len() - 1] && breaks_before(chars[i - 1], ch) {
            opening = Some(i);
        }
        let cells = display_width(ch);
        while cells > 0
            && !ch.is_whitespace()
            && used + cells > width
            && i > starts[starts.len() - 1]
        {
            let start = starts[starts.len() - 1];
            let at = opening.filter(|&at| at > start).unwrap_or(i);
            starts.push(at);
            opening = None;
            used = chars[at..i].iter().copied().map(display_width).sum();
        }
        used += cells;
    }
    starts
}

/// Whether a row may begin with `ch` when `prev` ends the row before.
fn breaks_before(prev: char, ch: char) -> bool {
    if display_width(ch) == 0
        || "、。，．）」』】！？：；…".contains(ch)
        || "（「『【".contains(prev)
    {
        return false;
    }
    (prev.is_whitespace() && !ch.is_whitespace())
        || display_width(prev) > 1
        || display_width(ch) > 1
}

/// The chars of a styled source line from `from` up to `to` (the end when
/// `None`), keeping their styles; a tab is set as spaces.
fn slice(line: &Line<'static>, from: usize, to: Option<usize>) -> Line<'static> {
    let to = to.unwrap_or(usize::MAX);
    let mut spans = Vec::new();
    let mut index = 0;
    for span in &line.spans {
        let mut content = String::new();
        for ch in span.content.chars() {
            if index >= from && index < to {
                if ch == '\t' {
                    content.push_str(&" ".repeat(display_width('\t')));
                } else {
                    content.push(ch);
                }
            }
            index += 1;
        }
        if !content.is_empty() {
            spans.push(Span::styled(content, span.style));
        }
    }
    Line::from(spans).style(line.style)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_shows_where_the_cursor_is_along_a_long_line() {
        let line = (0..80)
            .map(|i| format!("word{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        let len = line.chars().count();
        let page = markdown::typeset(&[line], 40, None);
        let height = 4;
        assert!(page.lines.len() > height * 2);
        let shown = |offset: usize| {
            page.lines[offset..(offset + height).min(page.lines.len())]
                .iter()
                .flat_map(|row| row.spans.iter().map(|span| span.content.to_string()))
                .collect::<String>()
        };
        assert!(shown(preview_offset(&page, height, 0, (0, 0, len))).contains("word0 "));
        assert!(shown(preview_offset(&page, height, 0, (0, len, len))).contains("word79"));
    }

    #[test]
    fn rows_break_before_words_and_beside_kanji() {
        assert_eq!(wrap_starts("", 10), [0]);
        assert_eq!(wrap_starts("aaa bbb ccc", 6), [0, 4, 8]);
        assert_eq!(wrap_starts("aaa bbb ccc", 7), [0, 8]);
        // A word wider than a row is cut where the row ends.
        assert_eq!(wrap_starts("abcdefghij", 4), [0, 4, 8]);
        assert_eq!(wrap_starts("あいうえお", 4), [0, 2, 4]);
        // A full stop does not begin a row: the kanji before it comes down too.
        assert_eq!(wrap_starts("あいう。", 6), [0, 2]);
        // Spaces run on past the edge rather than begin the next row.
        assert_eq!(wrap_starts("ab    cd", 4), [0, 6]);
        assert_eq!(row_of(&[0, 4, 8], 0), 0);
        assert_eq!(row_of(&[0, 4, 8], 7), 1);
        assert_eq!(row_of(&[0, 4, 8], 11), 2);
    }

    #[test]
    fn styling_keeps_every_character_of_the_source() {
        // Rows are cut by char index, so the styled line must hold the
        // source's characters, in order, and nothing else.
        for line in [
            "# A heading",
            "- [ ] a task with **bold** and [[a link]]",
            "  1. a numbered item with `code` and ~~strike~~",
            "> [!NOTE] an alert",
            "> a quote with *italic* text",
            "a [link](https://example.com) and ![image](a.png)",
            "---",
            "日本語の\tタブ",
        ] {
            let styled = markdown::source_line(line, false);
            let text: String = styled.spans.iter().map(|span| &*span.content).collect();
            assert_eq!(text, line);
        }
        let row = slice(&markdown::source_line("a\tb", false), 0, None);
        assert_eq!(row.to_string(), "a    b");
    }
}
