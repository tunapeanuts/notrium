//! Mermaid diagrams drawn in the terminal, for ```` ```mermaid ```` blocks in
//! the preview. Flowcharts, state, class and entity relationship diagrams
//! are set as boxes in layers, the lines between them routed through the
//! gaps on tracks of their own; sequence diagrams as lifelines with the
//! messages between them; pie charts as bars. Other kinds stay as code.

mod canvas;
mod classes;
mod flowchart;
mod layered;
mod sequence;
#[cfg(test)]
mod tests;

pub use canvas::Ink;
use canvas::{Canvas, row_width, width};

/// A drawn diagram: its rows, each in runs of one ink.
pub struct Figure {
    pub rows: Vec<Vec<(String, Ink)>>,
    pub width: usize,
}

/// Why a diagram was left as code.
#[derive(Debug, PartialEq, Eq)]
pub enum Undrawn {
    /// A kind of diagram this does not draw, by its Mermaid name.
    Kind(String),
    /// Nothing in it to draw.
    Empty,
    /// Too wide for the room even at its narrowest, which is this wide.
    Wide(usize),
}

/// The diagram `source` describes, in at most `room` columns.
pub fn draw(source: &str, room: usize) -> Result<Figure, Undrawn> {
    let lines = statements(source);
    let Some(first) = lines.first() else {
        return Err(Undrawn::Empty);
    };
    let kind = first.split_whitespace().next().unwrap_or_default();
    let canvas = match kind {
        "graph" | "flowchart" | "flowchart-elk" => {
            layered::fit(&flowchart::flowchart(&lines), room)?
        }
        "stateDiagram" | "stateDiagram-v2" => layered::fit(&flowchart::states(&lines), room)?,
        "classDiagram" | "classDiagram-v2" => layered::fit(&classes::classes(&lines), room)?,
        "erDiagram" => layered::fit(&classes::entities(&lines), room)?,
        "sequenceDiagram" => sequence::draw(&lines, room)?,
        "pie" => pie(&lines, room)?,
        other => return Err(Undrawn::Kind(other.to_owned())),
    };
    let rows = canvas.rows();
    let width = rows.iter().map(|row| row_width(row)).max().unwrap_or(0);
    if rows.is_empty() {
        return Err(Undrawn::Empty);
    }
    Ok(Figure { rows, width })
}

/// The lines of a diagram that say something: no blank lines, comments,
/// directives or front matter.
fn statements(source: &str) -> Vec<String> {
    let mut lines = source.lines().peekable();
    // Front matter, between `---` lines, sets a title and the look.
    if lines.peek().is_some_and(|line| line.trim() == "---") {
        lines.next();
        for line in lines.by_ref() {
            if line.trim() == "---" {
                break;
            }
        }
    }
    lines
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"))
        .map(str::to_owned)
        .collect()
}

/// The words of a box or a line as Mermaid writes them: quotes taken off,
/// `<br>` as a new line, entities and Markdown marks read.
fn clean(text: &str) -> String {
    let mut text = text.trim();
    for (open, close) in [("\"", "\""), ("`", "`")] {
        if text.len() >= 2 && text.starts_with(open) && text.ends_with(close) {
            text = &text[1..text.len() - 1];
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let tag = &rest[at..];
        let lower = tag.to_ascii_lowercase();
        if let Some(len) = ["<br>", "<br/>", "<br />"]
            .iter()
            .find(|br| lower.starts_with(**br))
            .map(|br| br.len())
        {
            out.push('\n');
            rest = &tag[len..];
        } else {
            out.push('<');
            rest = &tag[1..];
        }
    }
    out.push_str(rest);
    let out = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("#quot;", "\"")
        .replace("&nbsp;", " ")
        .replace("**", "");
    // Font Awesome icons have no glyph here.
    out.split(' ')
        .filter(|word| !word.starts_with("fa:fa-"))
        .collect::<Vec<_>>()
        .join(" ")
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `text` in lines at most `at` cells wide, broken at spaces, between wide
/// characters, or inside a word too long for a line.
fn wrap(text: &str, at: usize) -> Vec<String> {
    let at = at.max(1);
    let wide = |c: char| unicode_width::UnicodeWidthChar::width(c).unwrap_or(0) == 2;
    let mut out = Vec::new();
    for line in text.split('\n') {
        // What may not be broken, and whether a space goes before it: a
        // word, or one wide character.
        let mut pieces: Vec<(bool, String)> = Vec::new();
        let mut space = false;
        for c in line.chars() {
            if c.is_whitespace() {
                space = true;
                continue;
            }
            match pieces.last_mut() {
                Some((_, word)) if !space && !wide(c) && !word.chars().last().is_some_and(wide) => {
                    word.push(c);
                }
                _ => pieces.push((space, c.to_string())),
            }
            space = false;
        }
        let mut row = String::new();
        let mut used = 0;
        for (space, piece) in pieces {
            let gap = usize::from(space && !row.is_empty());
            if used + gap + width(&piece) > at && !row.is_empty() {
                out.push(std::mem::take(&mut row));
                used = 0;
            } else if gap == 1 {
                row.push(' ');
                used += 1;
            }
            for c in piece.chars() {
                let cw = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
                if used + cw > at && !row.is_empty() {
                    out.push(std::mem::take(&mut row));
                    used = 0;
                }
                row.push(c);
                used += cw;
            }
        }
        out.push(row);
    }
    out
}

/// `text` on one line of at most `at` cells, an ellipsis where it was cut.
fn cut(text: &str, at: usize) -> String {
    let text = text.replace('\n', " ");
    if width(&text) <= at {
        return text;
    }
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let cw = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if used + cw + 1 > at {
            break;
        }
        out.push(c);
        used += cw;
    }
    out + "…"
}

/// A pie chart as bars, each as long for its slice as the largest is for
/// its own, with the slice's share of the whole.
fn pie(lines: &[String], room: usize) -> Result<Canvas, Undrawn> {
    let head = lines[0].trim_start_matches("pie").trim();
    let show = head.contains("showData");
    let mut title = head
        .split_once("title")
        .map(|(_, title)| title.trim().to_owned());
    let mut slices: Vec<(String, f64)> = Vec::new();
    for line in &lines[1..] {
        if let Some(rest) = line.strip_prefix("title") {
            title = Some(rest.trim().to_owned());
            continue;
        }
        if line.starts_with("showData") {
            continue;
        }
        let Some((label, value)) = line.rsplit_once(':') else {
            continue;
        };
        if let Ok(value) = value.trim().parse::<f64>()
            && value.is_finite()
            && value >= 0.0
        {
            slices.push((clean(label), value));
        }
    }
    let total: f64 = slices.iter().map(|(_, value)| value).sum();
    if slices.is_empty() || total <= 0.0 {
        return Err(Undrawn::Empty);
    }
    let figures: Vec<String> = slices
        .iter()
        .map(|(_, value)| {
            let share = format!("{:.1}%", value / total * 100.0);
            if show {
                format!("{share} ({value})")
            } else {
                share
            }
        })
        .collect();
    let names = slices
        .iter()
        .map(|(label, _)| width(label))
        .max()
        .unwrap_or(0);
    let numbers = figures.iter().map(|f| width(f)).max().unwrap_or(0);
    let fixed = names + 2 + 1 + numbers;
    if fixed + 8 > room {
        return Err(Undrawn::Wide(fixed + 8));
    }
    let bar = (room - fixed).min(36);
    let mut canvas = Canvas::default();
    let mut y = 0;
    if let Some(title) = title.filter(|title| !title.is_empty()) {
        canvas.text(0, 0, &cut(&clean(&title), room), Ink::Text);
        y = 2;
    }
    let largest = slices.iter().map(|(_, v)| *v).fold(0.0, f64::max);
    for ((label, value), figure) in slices.iter().zip(&figures) {
        canvas.text(0, y, label, Ink::Text);
        // Eighths of a cell, so small differences show.
        let eighths = (value / largest * (bar * 8) as f64).round() as usize;
        let mut drawn = "█".repeat(eighths / 8);
        if !eighths.is_multiple_of(8) {
            drawn.push(['▏', '▎', '▍', '▌', '▋', '▊', '▉'][eighths % 8 - 1]);
        }
        let x = (names + 2) as i32;
        let after = canvas.text(x, y, &drawn, Ink::Accent);
        canvas.text(after.max(x) + 1, y, figure, Ink::Label);
        y += 1;
    }
    Ok(canvas)
}
