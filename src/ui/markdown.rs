//! Markdown styling in two forms.
//!
//! `source_line` colours the raw text for the editor and keeps every character,
//! so cursor columns still line up. `typeset` sets the page for the preview
//! as GitHub does, in this app's colours: the syntax hidden, the text
//! wrapped, headings ruled, code and tables set apart, math typeset and
//! alerts (`> [!NOTE]`) called out.

use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use super::math;
use super::mermaid::{self, Ink, Undrawn};
use crate::theme::{GOLD, GRANITE, IVORY, MORTAR, NAVE, RUBRIC, SAND, SEA, SLATE, TAWNY, mix};

/// Terracotta, for code.
const CODE: Color = SAND;

/// For each line, whether it is inside (or fences) a ``` code block.
pub fn code_flags(lines: &[String]) -> Vec<bool> {
    let mut inside = false;
    lines
        .iter()
        .map(|line| {
            if line.trim_start().starts_with("```") {
                inside = !inside;
                true
            } else {
                inside
            }
        })
        .collect()
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&level) {
        let rest = &line[level..];
        if rest.is_empty() || rest.starts_with(' ') {
            return Some((level, rest.trim_start()));
        }
    }
    None
}

/// The title is written in rubric, as scribes wrote theirs; the headings
/// under it are cut in stone: weathered stone, then slate.
pub fn heading_color(level: usize) -> Color {
    match level {
        1 => RUBRIC,
        2 => TAWNY,
        _ => SLATE,
    }
}

/// `(indent, marker, rest)` for `- `, `* `, `+ ` and `1. ` list items.
fn list_item(line: &str) -> Option<(&str, &str, &str)> {
    let indent_len = line.len() - line.trim_start().len();
    let (indent, body) = line.split_at(indent_len);
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = body.strip_prefix(marker) {
            return Some((indent, &body[..marker.len()], rest));
        }
    }
    let digits = body.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && body[digits..].starts_with(". ") {
        return Some((indent, &body[..digits + 2], &body[digits + 2..]));
    }
    None
}

fn checkbox(rest: &str) -> Option<(bool, &str)> {
    if let Some(after) = rest.strip_prefix("[ ] ") {
        Some((false, after))
    } else {
        rest.strip_prefix("[x] ")
            .or_else(|| rest.strip_prefix("[X] "))
            .map(|after| (true, after))
    }
}

/// Math, a cool pale grey-blue apart from the text.
fn math_style() -> Style {
    Style::new().fg(mix(IVORY, SLATE, 0.35))
}

/// Math at the start of `text`: `$…$`, `$$…$$` or GitHub's `` $`…`$ ``.
/// Gives the length of the opening, the TeX, and the length of the closing.
/// A `$` opens only before something other than a space, and closes only
/// after something other than a space and not before a digit, so prices
/// such as `$5 and $10` stay text.
fn math_span(text: &str) -> Option<(usize, &str, usize)> {
    if let Some(after) = text.strip_prefix("$`")
        && let Some(end) = after.find("`$")
        && end > 0
    {
        return Some((2, &after[..end], 2));
    }
    if let Some(after) = text.strip_prefix("$$") {
        let end = after.find("$$")?;
        return (!after[..end].trim().is_empty()).then_some((2, &after[..end], 2));
    }
    let after = text.strip_prefix('$')?;
    if after.is_empty() || after.starts_with(|c: char| c.is_whitespace() || c == '$') {
        return None;
    }
    let mut previous = None;
    for (i, c) in after.char_indices() {
        if c == '$'
            && i > 0
            && !previous.is_some_and(|p: char| p.is_whitespace() || p == '\\')
            && !after[i + 1..].starts_with(|d: char| d.is_ascii_digit())
        {
            return Some((1, &after[..i], 1));
        }
        previous = Some(c);
    }
    None
}

/// GitHub's alerts: a quotation that opens with `[!NOTE]` and the like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Alert {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl Alert {
    fn parse(text: &str) -> Option<Self> {
        let kind = text.trim().strip_prefix("[!")?.strip_suffix(']')?;
        Some(match kind.to_ascii_uppercase().as_str() {
            "NOTE" => Alert::Note,
            "TIP" => Alert::Tip,
            "IMPORTANT" => Alert::Important,
            "WARNING" => Alert::Warning,
            "CAUTION" => Alert::Caution,
            _ => return None,
        })
    }

    /// The mark, the title and the colour, GitHub's in this app's palette:
    /// slate for a note, sea green for a tip, a muted violet for what is
    /// important, gold for a warning and rubric for a caution.
    fn look(self) -> (&'static str, &'static str, Color) {
        match self {
            Alert::Note => ("✎", "Note", mix(SLATE, IVORY, 0.2)),
            Alert::Tip => ("✧", "Tip", mix(SEA, IVORY, 0.1)),
            Alert::Important => ("❢", "Important", Color::Rgb(158, 138, 176)),
            Alert::Warning => ("△", "Warning", GOLD),
            Alert::Caution => ("⊘", "Caution", RUBRIC),
        }
    }
}

/// The info string of a fence line: `rust` in ```` ```rust ````.
pub fn fence_info(line: &str) -> &str {
    line.trim_start().trim_start_matches('`').trim()
}

fn is_rule(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.len() >= 3
        && (trimmed.chars().all(|c| c == '-')
            || trimmed.chars().all(|c| c == '*')
            || trimmed.chars().all(|c| c == '_'))
}

/// Editor colouring: every character of `line` appears exactly once, in order.
pub fn source_line(line: &str, in_code: bool) -> Line<'static> {
    let quiet = Style::new().fg(GRANITE);
    if in_code {
        let style = if line.trim_start().starts_with("```") {
            Style::new().fg(GRANITE)
        } else {
            Style::new().fg(CODE)
        };
        return Line::from(Span::styled(line.to_string(), style));
    }
    if let Some((level, _)) = heading(line) {
        let hashes = line.chars().take_while(|c| *c == '#').count();
        let color = heading_color(level);
        return Line::from(vec![
            Span::styled(line[..hashes].to_string(), quiet),
            Span::styled(
                line[hashes..].to_string(),
                Style::new().fg(color).add_modifier(Modifier::BOLD),
            ),
        ]);
    }
    if is_rule(line) {
        return Line::from(Span::styled(line.to_string(), Style::new().fg(MORTAR)));
    }
    if let Some(rest) = line.strip_prefix('>') {
        let mut spans = vec![Span::styled(
            ">",
            Style::new().fg(SLATE).add_modifier(Modifier::BOLD),
        )];
        if let Some(alert) = Alert::parse(rest) {
            spans.push(Span::styled(
                rest.to_string(),
                Style::new().fg(alert.look().2).add_modifier(Modifier::BOLD),
            ));
            return Line::from(spans);
        }
        spans.extend(inline(
            rest,
            Style::new()
                .fg(mix(GRANITE, IVORY, 0.45))
                .add_modifier(Modifier::ITALIC),
            false,
        ));
        return Line::from(spans);
    }
    if let Some((indent, marker, rest)) = list_item(line) {
        let mut spans = vec![
            Span::raw(indent.to_string()),
            Span::styled(
                marker.to_string(),
                Style::new().fg(GRANITE).add_modifier(Modifier::BOLD),
            ),
        ];
        if let Some((done, after)) = checkbox(rest) {
            spans.push(Span::styled(rest[..4].to_string(), Style::new().fg(TAWNY)));
            let base = if done {
                Style::new().fg(GRANITE).add_modifier(Modifier::CROSSED_OUT)
            } else {
                Style::new().fg(IVORY)
            };
            spans.extend(inline(after, base, false));
        } else {
            spans.extend(inline(rest, Style::new().fg(IVORY), false));
        }
        return Line::from(spans);
    }
    Line::from(inline(line, Style::new().fg(IVORY), false))
}

/// Inline Markdown: wiki links, links, images, code, bold, italic and
/// strikethrough. With `hide`, the syntax characters are dropped (preview);
/// otherwise kept quiet.
fn inline(text: &str, base: Style, hide: bool) -> Vec<Span<'static>> {
    let quiet = Style::new().fg(GRANITE);
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    let flush = |plain: &mut String, spans: &mut Vec<Span<'static>>| {
        if !plain.is_empty() {
            spans.push(Span::styled(std::mem::take(plain), base));
        }
    };
    let wrapped =
        |spans: &mut Vec<Span<'static>>, open: &str, inner: String, close: &str, style: Style| {
            if !hide {
                spans.push(Span::styled(open.to_string(), quiet));
            }
            spans.push(Span::styled(inner, style));
            if !hide {
                spans.push(Span::styled(close.to_string(), quiet));
            }
        };
    while let Some(ch) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("[[")
            && let Some(end) = after.find("]]")
        {
            flush(&mut plain, &mut spans);
            let target = &after[..end];
            let shown = if hide {
                target.rsplit('|').next().unwrap_or(target).to_string()
            } else {
                target.to_string()
            };
            let style = if hide {
                link()
            } else {
                Style::new()
                    .fg(SLATE)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
            };
            wrapped(&mut spans, "[[", shown, "]]", style);
            rest = &after[end + 2..];
            continue;
        }
        if let Some(after) = rest.strip_prefix('`')
            && let Some(end) = after.find('`')
        {
            flush(&mut plain, &mut spans);
            if hide {
                // Set on its own ground, with half a cell of room either
                // side, the way GitHub sets code within a line.
                let cap = Style::new().fg(CODE_GROUND);
                spans.push(Span::styled("▐", cap));
                spans.push(Span::styled(
                    after[..end].to_string(),
                    Style::new().fg(CODE).bg(CODE_GROUND),
                ));
                spans.push(Span::styled("▌", cap));
            } else {
                wrapped(
                    &mut spans,
                    "`",
                    after[..end].to_string(),
                    "`",
                    Style::new().fg(CODE),
                );
            }
            rest = &after[end + 1..];
            continue;
        }
        if hide && let Some(after) = rest.strip_prefix("\\$") {
            plain.push('$');
            rest = after;
            continue;
        }
        if let Some((open, tex, close)) = math_span(rest) {
            flush(&mut plain, &mut spans);
            if hide {
                // Kept whole when the line wraps, like code.
                let set = math::inline(tex).replace(' ', "\u{a0}");
                spans.push(Span::styled(set, math_style()));
            } else {
                wrapped(
                    &mut spans,
                    &rest[..open],
                    tex.to_string(),
                    &rest[open + tex.len()..open + tex.len() + close],
                    math_style(),
                );
            }
            rest = &rest[open + tex.len() + close..];
            continue;
        }
        if hide
            && let Some(after) = rest.strip_prefix("![")
            && let Some(close) = after.find("](")
            && let Some(end) = after[close + 2..].find(')')
        {
            flush(&mut plain, &mut spans);
            spans.push(Span::styled(
                format!("▣ {}", &after[..close]),
                Style::new().fg(GRANITE),
            ));
            rest = &after[close + 2 + end + 1..];
            continue;
        }
        if let Some(mark) = ["**", "__", "~~"]
            .into_iter()
            .find(|mark| rest.starts_with(mark))
            && let Some(end) = rest[2..].find(mark)
            && end > 0
        {
            flush(&mut plain, &mut spans);
            let style = if mark == "~~" {
                base.add_modifier(Modifier::CROSSED_OUT).fg(GRANITE)
            } else {
                base.add_modifier(Modifier::BOLD).fg(IVORY)
            };
            wrapped(&mut spans, mark, rest[2..2 + end].to_string(), mark, style);
            rest = &rest[2 + end + 2..];
            continue;
        }
        // `*` anywhere; `_` only at the edges of words, so snake_case stays.
        let previous = plain
            .chars()
            .last()
            .or_else(|| spans.last().and_then(|span| span.content.chars().last()));
        let at_word_start = !previous.is_some_and(char::is_alphanumeric);
        if let Some(mark) = ['*', '_']
            .into_iter()
            .find(|&mark| rest.starts_with(mark) && (mark == '*' || at_word_start))
            && let Some(after) = rest.strip_prefix(mark)
            && !after.starts_with([' ', mark])
            && let Some(end) = after.find(mark)
            && end > 0
            && (mark == '*'
                || !after[end + 1..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphanumeric))
        {
            flush(&mut plain, &mut spans);
            let mark = mark.to_string();
            wrapped(
                &mut spans,
                &mark,
                after[..end].to_string(),
                &mark,
                base.add_modifier(Modifier::ITALIC),
            );
            rest = &after[end + 1..];
            continue;
        }
        if let Some(after) = rest.strip_prefix('[')
            && let Some(close) = after.find("](")
            && let Some(end) = after[close + 2..].find(')')
        {
            flush(&mut plain, &mut spans);
            let label = after[..close].to_string();
            let url = &after[close + 2..close + 2 + end];
            let style = if hide {
                link()
            } else {
                Style::new().fg(SLATE).add_modifier(Modifier::UNDERLINED)
            };
            if hide {
                spans.push(Span::styled(label, style));
            } else {
                spans.push(Span::styled("[", quiet));
                spans.push(Span::styled(label, style));
                spans.push(Span::styled(format!("]({url})"), quiet));
            }
            rest = &after[close + 2 + end + 1..];
            continue;
        }
        plain.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    flush(&mut plain, &mut spans);
    spans
}

/// Body text in the preview: parchment, a shade softer than the brightest
/// ink so long passages rest the eye.
fn body() -> Style {
    Style::new().fg(mix(IVORY, GRANITE, 0.08))
}

/// Links in the preview: coloured, not underlined, as GitHub sets them.
fn link() -> Style {
    Style::new().fg(mix(SLATE, IVORY, 0.3))
}

/// Cells of padding left of the text.
const MARGIN: usize = 1;
/// The longest line the preview sets.
const MEASURE: usize = 88;
/// The ground under code, a shade lighter than the page.
const CODE_GROUND: Color = Color::Rgb(36, 34, 31);
/// The ground of every other row of a table.
const ZEBRA: Color = Color::Rgb(26, 25, 23);

/// The preview, set the way GitHub sets Markdown, in this app's colours.
pub struct Page {
    pub lines: Vec<Line<'static>>,
    /// For each source line, the display row where it begins.
    pub starts: Vec<usize>,
}

/// A run of text that is never broken: a word (perhaps in several styles), a
/// space, or one wide character, after which a line may always break.
struct Piece {
    parts: Vec<(String, Style)>,
    width: usize,
    space: bool,
    /// One wide character, such as a kanji: a line may break either side.
    wide: bool,
    /// Closing punctuation, allowed to hang past the measure rather than
    /// begin a line.
    hangs: bool,
}

fn pieces(spans: &[Span<'static>]) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for span in spans {
        for ch in span.content.chars() {
            let width = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
            // A space within code does not break the line.
            let space = ch == ' ' && span.style.bg != Some(CODE_GROUND);
            let wide = width > 1;
            let joins = !space && !wide && out.last().is_some_and(|last| !last.space && !last.wide);
            if joins {
                let last = out.last_mut().expect("checked above");
                match last.parts.last_mut() {
                    Some((text, style)) if *style == span.style => text.push(ch),
                    _ => last.parts.push((ch.to_string(), span.style)),
                }
                last.width += width;
            } else {
                out.push(Piece {
                    parts: vec![(ch.to_string(), span.style)],
                    width,
                    space,
                    wide,
                    hangs: "、。，．）」』】！？：；…".contains(ch),
                });
            }
        }
    }
    out
}

/// Sets `spans` in lines `measure` cells wide, each starting with `first`
/// or, after the first, `rest` (both the same width). Spaces collapse to one
/// and never begin a line; a word too long for a line is cut.
fn wrap(
    spans: &[Span<'static>],
    measure: usize,
    first: Vec<Span<'static>>,
    rest: Vec<Span<'static>>,
) -> Vec<Line<'static>> {
    let indent = Line::from(first.clone()).width();
    let room = measure.saturating_sub(indent).max(8);
    let mut lines = Vec::new();
    let mut current = first;
    let mut used = 0;
    let mut space: Option<Style> = None;
    let push =
        |current: &mut Vec<Span<'static>>, text: String, style: Style| match current.last_mut() {
            Some(last) if last.style == style && !last.content.is_empty() => {
                last.content = format!("{}{}", last.content, text).into();
            }
            _ => current.push(Span::styled(text, style)),
        };
    for piece in pieces(spans) {
        if piece.space {
            if used > 0 {
                space = Some(piece.parts[0].1);
            }
            continue;
        }
        let gap = usize::from(space.is_some());
        let fits = used + gap + piece.width <= room
            || (piece.hangs && used > 0 && used + gap + piece.width <= room + 2);
        if used > 0 && !fits {
            lines.push(Line::from(std::mem::replace(&mut current, rest.clone())));
            used = 0;
            space = None;
        }
        if let Some(style) = space.take() {
            push(&mut current, " ".to_string(), style);
            used += 1;
        }
        for (text, style) in piece.parts {
            for ch in text.chars() {
                let width = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
                if used + width > room && used > 0 && piece.width > room {
                    lines.push(Line::from(std::mem::replace(&mut current, rest.clone())));
                    used = 0;
                }
                push(&mut current, ch.to_string(), style);
                used += width;
            }
        }
    }
    lines.push(Line::from(current));
    lines
}

fn pad() -> Span<'static> {
    Span::raw(" ".repeat(MARGIN))
}

/// Thin lines: under headings and round tables.
fn hairline() -> Style {
    Style::new().fg(mix(MORTAR, NAVE, 0.2))
}

/// Spans cut to `width` cells, with an ellipsis where they were cut.
fn fit(spans: &[Span<'static>], width: usize) -> (Vec<Span<'static>>, usize) {
    let total: usize = spans.iter().map(Span::width).sum();
    if total <= width {
        return (spans.to_vec(), total);
    }
    let mut out = Vec::new();
    let mut used = 0;
    for span in spans {
        let mut text = String::new();
        for ch in span.content.chars() {
            let w = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
            if used + w + 1 > width {
                break;
            }
            text.push(ch);
            used += w;
        }
        let cut = text.chars().count() < span.content.chars().count();
        out.push(Span::styled(text, span.style));
        if cut {
            break;
        }
    }
    out.push(Span::styled("…", Style::new().fg(GRANITE)));
    (out, used + 1)
}

/// A line of a code block on its ground, as wide as the measure.
fn code_line(text: &str, measure: usize) -> Line<'static> {
    let room = measure.saturating_sub(MARGIN + 2);
    let spans = [Span::styled(
        text.replace('\t', "    "),
        Style::new().fg(CODE),
    )];
    let (mut spans, used) = fit(&spans, room);
    for span in &mut spans {
        span.style = span.style.bg(CODE_GROUND);
    }
    let mut line = vec![pad(), Span::styled(" ", Style::new().bg(CODE_GROUND))];
    line.extend(spans);
    line.push(Span::styled(
        " ".repeat(room.saturating_sub(used) + 1),
        Style::new().bg(CODE_GROUND),
    ));
    Line::from(line)
}

/// A line of code too long for the block goes on over as many rows as it
/// needs, cut between characters, rather than off the edge.
fn code_lines(text: &str, measure: usize) -> Vec<Line<'static>> {
    let room = measure.saturating_sub(MARGIN + 2).max(1);
    let text = text.replace('\t', "    ");
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let width = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + width > room && used > 0 {
            rows.push(code_line(&std::mem::take(&mut row), measure));
            used = 0;
        }
        row.push(ch);
        used += width;
    }
    rows.push(code_line(&row, measure));
    rows
}

/// The top of a code block, as GitHub sets one: the language on the left
/// and the copy mark on the right, brighter with its key on the block `yc`
/// copies.
fn code_header(language: &str, measure: usize, copy: bool) -> Line<'static> {
    let ground = Style::new().bg(CODE_GROUND);
    let room = measure.saturating_sub(MARGIN);
    let hint = if copy { "❐ yc copy " } else { "❐ " };
    let hint = if hint.chars().count() + 2 <= room {
        hint
    } else {
        ""
    };
    let label = [Span::styled(format!(" {language}"), ground.fg(GRANITE))];
    let (label, used) = fit(&label, room.saturating_sub(hint.chars().count()));
    let mut line = vec![pad()];
    line.extend(label.into_iter().map(|span| {
        let style = span.style.bg(CODE_GROUND);
        span.style(style)
    }));
    line.push(Span::styled(
        " ".repeat(room.saturating_sub(used + hint.chars().count())),
        ground,
    ));
    line.push(Span::styled(
        hint,
        ground.fg(if copy { TAWNY } else { MORTAR }),
    ));
    Line::from(line)
}

/// A blank line before a block, unless there is one already.
fn gap(out: &mut Vec<Line<'static>>) {
    if out.last().is_some_and(|line| line.width() > 0) {
        out.push(Line::default());
    }
}

/// Math on its own lines, centred in the measure, a blank line after.
fn display_math(tex: &str, measure: usize, out: &mut Vec<Line<'static>>) {
    let rows = math::display(tex);
    let room = measure.saturating_sub(MARGIN);
    let width = rows
        .iter()
        .map(|row| unicode_width::UnicodeWidthStr::width(row.as_str()))
        .max()
        .unwrap_or(0);
    let before = room.saturating_sub(width) / 2;
    for row in rows {
        let (spans, _) = fit(&[Span::styled(row, math_style())], room - before);
        let mut line = vec![pad(), Span::raw(" ".repeat(before))];
        line.extend(spans);
        out.push(Line::from(line));
    }
    out.push(Line::default());
}

/// A Mermaid diagram in its colours: in the middle of the measure if it
/// fits there, from the margin if it needs more. A blank line after.
fn diagram(figure: &mermaid::Figure, measure: usize, out: &mut Vec<Line<'static>>) {
    let before = measure.saturating_sub(MARGIN).saturating_sub(figure.width) / 2;
    for row in &figure.rows {
        let mut line = vec![pad(), Span::raw(" ".repeat(before))];
        line.extend(
            row.iter()
                .map(|(text, ink)| Span::styled(text.clone(), ink_style(*ink))),
        );
        out.push(Line::from(line));
    }
    out.push(Line::default());
}

/// How each part of a diagram is coloured: boxes in a cool grey-blue round
/// words in the body's ink, the lines between them quieter, the words on
/// the lines in sand, and marks in gold.
fn ink_style(ink: Ink) -> Style {
    match ink {
        Ink::Blank => Style::new(),
        Ink::Frame => Style::new().fg(mix(SLATE, IVORY, 0.25)),
        Ink::Text => body(),
        Ink::Line => Style::new().fg(GRANITE),
        Ink::Label => Style::new().fg(SAND),
        Ink::Accent => Style::new().fg(GOLD),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Align {
    /// No colon in the delimiter: the header centred, the cells to the left.
    Default,
    Left,
    Centre,
    Right,
}

/// The cells of a table row: split on `|` outside code, the outer pipes
/// dropped.
fn row_cells(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let trimmed = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let trimmed = trimmed
        .strip_suffix('|')
        .filter(|rest| !rest.ends_with('\\'))
        .unwrap_or(trimmed);
    let mut cells = vec![String::new()];
    let mut in_code = false;
    let mut escaped = false;
    for ch in trimmed.chars() {
        match ch {
            '|' if !in_code && !escaped => cells.push(String::new()),
            _ => {
                if ch == '`' {
                    in_code = !in_code;
                }
                if escaped && ch == '|' {
                    cells.last_mut().expect("never empty").pop();
                }
                cells.last_mut().expect("never empty").push(ch);
            }
        }
        escaped = ch == '\\';
    }
    cells
        .into_iter()
        .map(|cell| cell.trim().to_string())
        .collect()
}

/// The alignments of a table's delimiter row, such as `|:--|:-:|--:|`.
fn delimiters(line: &str) -> Option<Vec<Align>> {
    if !line.contains('-') {
        return None;
    }
    row_cells(line)
        .iter()
        .map(|cell| {
            let left = cell.starts_with(':');
            let right = cell.ends_with(':');
            let dashes = cell.trim_matches(':');
            (!dashes.is_empty() && dashes.chars().all(|c| c == '-')).then_some(
                match (left, right) {
                    (true, true) => Align::Centre,
                    (false, true) => Align::Right,
                    (true, false) => Align::Left,
                    (false, false) => Align::Default,
                },
            )
        })
        .collect()
}

/// A table as GitHub draws one: every cell in a thin border, the header in
/// bold, and every other row on a faint ground.
fn table(
    header: &[String],
    aligns: &[Align],
    rows: &[Vec<String>],
    measure: usize,
) -> Vec<Line<'static>> {
    let columns = aligns.len();
    let cell = |row: &[String], c: usize, style: Style| {
        inline(row.get(c).map_or("", String::as_str), style, true)
    };
    let bold = body().add_modifier(Modifier::BOLD).fg(IVORY);
    let mut widths: Vec<usize> = (0..columns)
        .map(|c| {
            std::iter::once(cell(header, c, bold))
                .chain(rows.iter().map(|row| cell(row, c, body())))
                .map(|spans| spans.iter().map(Span::width).sum::<usize>())
                .max()
                .unwrap_or(0)
                .max(3)
        })
        .collect();
    let room = measure.saturating_sub(MARGIN + 1 + 3 * columns);
    while widths.iter().sum::<usize>() > room {
        let Some(widest) = (0..columns)
            .filter(|&c| widths[c] > 3)
            .max_by_key(|&c| widths[c])
        else {
            break;
        };
        widths[widest] -= 1;
    }
    let border = |left: &str, join: &str, right: &str| {
        let mut text = left.to_string();
        for (c, width) in widths.iter().enumerate() {
            if c > 0 {
                text.push_str(join);
            }
            text.push_str(&"─".repeat(width + 2));
        }
        text.push_str(right);
        Line::from(vec![pad(), Span::styled(text, hairline())])
    };
    let row_line = |row: &[String], style: Style, ground: Option<Color>, head: bool| {
        let mut spans = vec![pad(), Span::styled("│", hairline())];
        let fill = |text: String| {
            let style = Style::new();
            Span::styled(text, ground.map_or(style, |g| style.bg(g)))
        };
        for (c, &width) in widths.iter().enumerate() {
            let (mut content, used) = fit(&cell(row, c, style), width);
            if let Some(g) = ground {
                for span in &mut content {
                    span.style = span.style.bg(g);
                }
            }
            let spare = width.saturating_sub(used);
            let (before, after) = match aligns[c] {
                Align::Default if head => (spare / 2, spare - spare / 2),
                Align::Default | Align::Left => (0, spare),
                Align::Right => (spare, 0),
                Align::Centre => (spare / 2, spare - spare / 2),
            };
            spans.push(fill(" ".repeat(before + 1)));
            spans.extend(content);
            spans.push(fill(" ".repeat(after + 1)));
            spans.push(Span::styled("│", hairline()));
        }
        Line::from(spans)
    };
    let mut out = vec![border("┌", "┬", "┐"), row_line(header, bold, None, true)];
    for (i, row) in rows.iter().enumerate() {
        out.push(border("├", "┼", "┤"));
        out.push(row_line(row, body(), (i % 2 == 1).then_some(ZEBRA), false));
    }
    out.push(border("└", "┴", "┘"));
    out
}

/// The preview of a note, set the way GitHub sets Markdown: the title
/// ruled off, the levels below it in bold, code on its own ground under its
/// language and copy mark, quotations behind a bar and alerts under their
/// title, lists that hang their following lines under their text, tables
/// in a border, math typeset, and a heavy rule for `---`; all in this app's
/// colours. `copy` is the opening fence of the code block `yc` would copy.
pub fn typeset(lines: &[String], width: u16, copy: Option<usize>) -> Page {
    let flags = code_flags(lines);
    let measure = usize::from(width)
        .saturating_sub(1)
        .clamp(MARGIN + 8, MEASURE);
    let full = measure - MARGIN;
    let mut out: Vec<Line<'static>> = Vec::with_capacity(lines.len() + 8);
    let mut starts = vec![0; lines.len()];
    let mut in_block = false;
    let mut alert: Option<Alert> = None;
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        starts[i] = out.len();
        if !line.starts_with('>') {
            alert = None;
        }
        if flags[i] {
            if line.trim_start().starts_with("```") {
                // A ```math block is set as math, not code.
                if !in_block && fence_info(line) == "math" {
                    let end = (i + 1..lines.len())
                        .find(|&j| lines[j].trim_start().starts_with("```"))
                        .unwrap_or(lines.len());
                    gap(&mut out);
                    for start in &mut starts[i..(end + 1).min(lines.len())] {
                        *start = out.len();
                    }
                    display_math(&lines[i + 1..end].join("\n"), measure, &mut out);
                    i = end + 1;
                    continue;
                }
                // A ```mermaid block is drawn, as wide as the pane allows;
                // one that cannot be stays code, its header saying why.
                let mut language = fence_info(line).to_owned();
                if !in_block && language == "mermaid" {
                    let end = (i + 1..lines.len())
                        .find(|&j| lines[j].trim_start().starts_with("```"))
                        .unwrap_or(lines.len());
                    let room = usize::from(width).saturating_sub(1 + MARGIN);
                    match mermaid::draw(&lines[i + 1..end].join("\n"), room) {
                        Ok(figure) => {
                            gap(&mut out);
                            for start in &mut starts[i..(end + 1).min(lines.len())] {
                                *start = out.len();
                            }
                            diagram(&figure, measure, &mut out);
                            i = end + 1;
                            continue;
                        }
                        Err(Undrawn::Kind(kind)) => {
                            language = format!("mermaid · {kind} is not drawn")
                        }
                        Err(Undrawn::Wide(wide)) => {
                            language =
                                format!("mermaid · needs {} columns to draw", wide + 1 + MARGIN);
                        }
                        Err(Undrawn::Empty) => {}
                    }
                }
                in_block = !in_block;
                if in_block {
                    gap(&mut out);
                    starts[i] = out.len();
                    out.push(code_header(&language, measure, copy == Some(i)));
                } else {
                    out.push(code_line("", measure));
                }
            } else {
                out.extend(code_lines(line, measure));
            }
            i += 1;
            continue;
        }
        if line.trim().is_empty() {
            gap(&mut out);
            i += 1;
            continue;
        }
        // Math on its own lines, between `$$` and `$$`.
        if let Some(after) = line.trim().strip_prefix("$$") {
            let block = if after.len() >= 2 && after.ends_with("$$") {
                Some((after[..after.len() - 2].to_owned(), i))
            } else {
                (i + 1..lines.len())
                    .take_while(|&j| !flags[j] && !lines[j].trim().is_empty())
                    .find(|&j| lines[j].trim().ends_with("$$"))
                    .map(|j| {
                        let last = lines[j].trim();
                        let mut tex = vec![after];
                        tex.extend(lines[i + 1..j].iter().map(String::as_str));
                        tex.push(&last[..last.len() - 2]);
                        (tex.join("\n"), j)
                    })
            };
            if let Some((tex, end)) = block {
                gap(&mut out);
                for start in &mut starts[i..=end] {
                    *start = out.len();
                }
                display_math(&tex, measure, &mut out);
                i = end + 1;
                continue;
            }
        }
        if let Some((level, text)) = heading(line) {
            gap(&mut out);
            starts[i] = out.len();
            let style = Style::new()
                .fg(match level {
                    6 => GRANITE,
                    _ => heading_color(level),
                })
                .add_modifier(Modifier::BOLD);
            let spans = inline(text, style, true);
            out.extend(wrap(&spans, measure, vec![pad()], vec![pad()]));
            // As on GitHub: a rule under the title; the levels below it in
            // bold alone.
            if level == 1 {
                out.push(Line::from(vec![
                    pad(),
                    Span::styled("─".repeat(full), hairline()),
                ]));
            }
            out.push(Line::default());
            i += 1;
            continue;
        }
        if let Some(aligns) = lines.get(i + 1).and_then(|next| delimiters(next))
            && line.contains('|')
            && row_cells(line).len() == aligns.len()
        {
            gap(&mut out);
            starts[i] = out.len();
            let header = row_cells(line);
            starts[i + 1] = out.len() + 2;
            let mut rows = Vec::new();
            let mut j = i + 2;
            while j < lines.len()
                && !flags[j]
                && lines[j].contains('|')
                && !lines[j].trim().is_empty()
            {
                starts[j] = out.len() + 3 + 2 * rows.len();
                rows.push(row_cells(&lines[j]));
                j += 1;
            }
            out.extend(table(&header, &aligns, &rows, measure));
            i = j;
            continue;
        }
        if is_rule(line) {
            gap(&mut out);
            starts[i] = out.len();
            out.push(Line::from(vec![
                pad(),
                Span::styled("━".repeat(full), Style::new().fg(mix(MORTAR, NAVE, 0.1))),
            ]));
            out.push(Line::default());
            i += 1;
            continue;
        }
        if let Some(rest) = line.strip_prefix('>') {
            // An alert: its first line names it, behind a bar in its colour.
            let first = i == 0 || !lines[i - 1].starts_with('>');
            if first && let Some(kind) = Alert::parse(rest) {
                let (mark, title, color) = kind.look();
                alert = Some(kind);
                out.push(Line::from(vec![
                    pad(),
                    Span::styled("▎ ", Style::new().fg(color)),
                    Span::styled(
                        format!("{mark} {title}"),
                        Style::new().fg(color).add_modifier(Modifier::BOLD),
                    ),
                ]));
                i += 1;
                continue;
            }
            let (bar, text) = match alert {
                Some(kind) => (Style::new().fg(kind.look().2), body()),
                None => (
                    Style::new().fg(mix(SLATE, NAVE, 0.35)),
                    Style::new().fg(mix(GRANITE, IVORY, 0.55)),
                ),
            };
            let bar = Span::styled("▎ ", bar);
            let spans = inline(rest.trim_start(), text, true);
            out.extend(wrap(
                &spans,
                measure,
                vec![pad(), bar.clone()],
                vec![pad(), bar],
            ));
            i += 1;
            continue;
        }
        if let Some((indent, marker, rest)) = list_item(line) {
            let ordered = marker.starts_with(|c: char| c.is_ascii_digit());
            let depth = indent.replace('\t', "  ").len() / 2;
            let lead = " ".repeat(1 + depth * 2);
            let (mark, text): (Span<'static>, Vec<Span<'static>>) =
                if let Some((done, after)) = checkbox(rest) {
                    let base = body();
                    (
                        Span::styled(
                            if done { "☑ " } else { "☐ " },
                            Style::new().fg(if done { SEA } else { TAWNY }),
                        ),
                        inline(after, base, true),
                    )
                } else {
                    let bullet = if ordered {
                        format!("{} ", marker.trim_end())
                    } else {
                        ["• ", "◦ ", "▪ "][depth % 3].to_string()
                    };
                    (
                        Span::styled(bullet, Style::new().fg(TAWNY)),
                        inline(rest, body(), true),
                    )
                };
            let hang = " ".repeat(mark.width());
            out.extend(wrap(
                &text,
                measure,
                vec![pad(), Span::raw(lead.clone()), mark],
                vec![pad(), Span::raw(lead + &hang)],
            ));
            i += 1;
            continue;
        }
        let spans = inline(line.trim_start(), body(), true);
        out.extend(wrap(&spans, measure, vec![pad()], vec![pad()]));
        i += 1;
    }
    while out.last().is_some_and(|line| line.width() == 0) {
        out.pop();
    }
    Page { lines: out, starts }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(line: &Line) -> String {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect()
    }

    #[test]
    fn source_highlighting_keeps_every_character() {
        for line in [
            "# Title",
            "## Sub **bold** and `code`",
            "- [x] done [[Link|alias]]",
            "  12. twelve *it* [site](https://example.com)",
            "> quote with [[日本語]]",
            "plain ** unmatched * stars [ and ` tick",
            "---",
        ] {
            assert_eq!(text(&source_line(line, false)), line);
        }
        assert_eq!(text(&source_line("let x = 1;", true)), "let x = 1;");
    }

    fn rows(lines: &[&str], width: u16) -> (Vec<String>, Page) {
        let lines: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
        let page = typeset(&lines, width, None);
        (page.lines.iter().map(text).collect(), page)
    }

    #[test]
    fn preview_hides_syntax() {
        let (out, page) = rows(
            &[
                "# Title",
                "See [[Rose Windows|the rose]] and **this**",
                "- [ ] task",
            ],
            40,
        );
        // The title is ruled off, as on GitHub.
        assert_eq!(out[0].trim(), "Title");
        assert!(out[1].trim_start().starts_with('─'));
        assert!(page.lines.iter().all(|line| line.alignment.is_none()));
        assert_eq!(out[3].trim(), "See the rose and this");
        assert_eq!(out[4].trim(), "☐ task");
        assert_eq!(page.starts, vec![0, 3, 4]);
    }

    #[test]
    fn heading_levels_look_different() {
        let (out, page) = rows(&["# One", "## Two", "### Three", "body"], 40);
        let at = |text: &str| out.iter().position(|row| row.trim() == text).unwrap();
        // The title over a rule; the next levels in bold alone, each in its
        // own colour.
        assert!(out[at("One") + 1].trim_start().starts_with('─'));
        assert_eq!(out[at("Two") + 1], "");
        assert_eq!(out[at("Three") + 1], "");
        let color = |text: &str| page.lines[at(text)].spans[1].style;
        assert_eq!(color("Two").fg, Some(TAWNY));
        assert_eq!(color("Three").fg, Some(SLATE));
        assert!(color("Two").add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn code_in_a_line_stays_whole_on_its_ground() {
        let (out, _) = rows(&["wrap `let x = 1` across a narrow page"], 20);
        let row = out.iter().find(|row| row.contains("let")).unwrap();
        assert!(row.contains("▐let x = 1▌"), "{out:#?}");
    }

    #[test]
    fn preview_wraps_with_hanging_indents() {
        let (rows, page) = rows(
            &[
                "- a list item long enough that it has to wrap onto another line",
                "> a quotation long enough that it also has to wrap onto another",
                "これは句読点で終わる日本語の文章です。折り返しても読みやすいはずです。",
            ],
            30,
        );
        let width = |row: &String| unicode_width::UnicodeWidthStr::width(row.as_str());
        // Every row keeps to the pane; a list item's later lines start under
        // its text, and a quotation keeps its bar.
        assert!(rows.iter().all(|row| width(row) <= 30), "{rows:#?}");
        assert!(rows[0].starts_with("  • a list"), "{rows:#?}");
        assert!(rows[1].starts_with("    ") && !rows[1].trim().is_empty());
        let quote = page.starts[1];
        assert!(
            rows[quote..page.starts[2]]
                .iter()
                .all(|row| row.starts_with(" ▎ ")),
            "{rows:#?}"
        );
        // No line begins with closing punctuation.
        assert!(
            rows.iter()
                .all(|row| !row.trim_start().starts_with(['。', '、']))
        );
    }

    #[test]
    fn code_sits_on_its_own_ground() {
        let (rows, page) = rows(&["text", "```rust", "let x = 1;", "```"], 30);
        // A blank line, then the block: its language and copy mark, the
        // code, a padding row, every row the same width and on the code
        // ground.
        assert_eq!(rows[1], "");
        let block = &page.lines[2..5];
        assert!(rows[2].contains("rust") && rows[2].trim_end().ends_with('❐'));
        assert!(rows[3].contains("let x = 1;"));
        assert!(!rows.iter().any(|row| row.contains("```")));
        let widths: Vec<usize> = block.iter().map(Line::width).collect();
        assert!(widths.iter().all(|&w| w == widths[0]), "{widths:?}");
        assert!(block.iter().all(|line| {
            line.spans[1..]
                .iter()
                .all(|span| span.style.bg == Some(CODE_GROUND))
        }));
    }

    #[test]
    fn tables_are_drawn_in_a_border() {
        let (rows, page) = rows(
            &[
                "| Name | Count | Note |",
                "|:-----|------:|------|",
                "| arch | 3 | longer text |",
                "| `a|b` | 12 | x |",
                "after",
            ],
            60,
        );
        // Every row in its own border, as GitHub draws a table.
        assert!(rows[0].trim_start().starts_with('┌'), "{rows:#?}");
        assert!(rows[1].contains("Name") && rows[1].contains("Count"));
        assert!(rows[2].trim_start().starts_with('├'));
        assert!(rows[4].trim_start().starts_with('├'));
        assert!(rows[6].trim_start().starts_with('└'));
        // A header with no alignment is centred; counts line up on the
        // right; a pipe inside code stays in its cell.
        assert!(rows[1].contains("│    Note     │"), "{rows:#?}");
        assert!(rows[3].contains("arch") && rows[3].contains(" 3 │ longer"));
        assert!(rows[5].contains("a|b") && rows[5].contains(" 12 │ x "));
        assert_eq!(page.starts[..4], [0, 2, 3, 5]);
        assert_eq!(rows[page.starts[4]].trim(), "after");
        let width = |row: &String| unicode_width::UnicodeWidthStr::width(row.as_str());
        assert!(rows[..7].iter().all(|row| width(row) == width(&rows[0])));
    }

    #[test]
    fn the_block_yc_copies_says_so() {
        let lines: Vec<String> = ["```sh", "ls", "```", "```", "pwd", "```"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let page = typeset(&lines, 40, Some(3));
        let rows: Vec<String> = page.lines.iter().map(text).collect();
        assert!(rows[page.starts[0]].trim_end().ends_with('❐'), "{rows:#?}");
        assert!(rows[page.starts[3]].contains("❐ yc copy"), "{rows:#?}");
    }

    #[test]
    fn math_is_typeset() {
        let (out, page) = rows(
            &[
                "Energy is $E = mc^2$, which costs $5 and $10.",
                "",
                "$$",
                "\\frac{a}{b}",
                "$$",
                "```math",
                "x^2",
                "```",
                "after",
            ],
            60,
        );
        assert!(out[0].contains("𝐸\u{a0}=\u{a0}𝑚𝑐²"), "{out:#?}");
        assert!(out[0].contains("costs $5 and $10."), "{out:#?}");
        // The fraction stacked and centred, the source lines mapped to it.
        let bar = page.starts[2];
        assert_eq!(page.starts[2..5], [bar, bar, bar]);
        assert_eq!(out[bar].trim(), "𝑎");
        assert_eq!(out[bar + 1].trim(), "───");
        assert_eq!(out[bar + 2].trim(), "𝑏");
        assert!(out[bar].starts_with("    "), "{out:#?}");
        assert_eq!(out[page.starts[5]].trim(), "𝑥²");
        assert_eq!(out[page.starts[8]].trim(), "after");
        // In the editor every character stays.
        let source = "a $x^2$ b";
        assert_eq!(text(&source_line(source, false)), source);
    }

    #[test]
    fn mermaid_is_drawn() {
        let (out, page) = rows(
            &[
                "```mermaid",
                "graph TD",
                "  A --> B",
                "```",
                "after",
                "",
                "```mermaid",
                "gantt",
                "```",
            ],
            60,
        );
        // The diagram in place of the block, every source line mapped to it.
        let top = page.starts[0];
        assert_eq!(page.starts[0..4], [top; 4]);
        assert_eq!(out[top].trim(), "┌───┐", "{out:#?}");
        assert_eq!(out[top + 4].trim(), "▼", "{out:#?}");
        assert_eq!(out[page.starts[4]].trim(), "after");
        // What it cannot draw stays code, its header saying so.
        assert!(
            out[page.starts[6]].contains("mermaid · gantt is not drawn"),
            "{out:#?}"
        );
        assert_eq!(out[page.starts[7]].trim(), "gantt");
    }

    #[test]
    fn alerts_are_called_out() {
        let (out, page) = rows(
            &[
                "> [!WARNING]",
                "> Mind the step.",
                "",
                "> [!note]",
                "> Plain.",
                "> just a quote",
            ],
            40,
        );
        assert_eq!(out[0].trim(), "▎ △ Warning", "{out:#?}");
        assert_eq!(out[1].trim(), "▎ Mind the step.");
        assert_eq!(page.lines[1].spans[1].style.fg, Some(GOLD));
        assert_eq!(out[page.starts[3]].trim(), "▎ ✎ Note");
        let quote = Line::from(text(&page.lines[page.starts[5]]));
        assert_eq!(quote.to_string().trim(), "▎ just a quote");
    }

    #[test]
    fn code_fences_are_tracked() {
        let lines: Vec<String> = ["a", "```", "# not a heading", "```", "b"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(code_flags(&lines), vec![false, true, true, true, false]);
    }
}
