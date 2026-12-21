//! A grid of terminal cells to draw a diagram on: lines that join where
//! they meet, and text that may be two cells wide.

use unicode_width::UnicodeWidthChar;

/// What a run of a drawn diagram is, for the preview to colour it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Blank,
    /// The borders of boxes and lifelines.
    Frame,
    /// The words in a box.
    Text,
    /// Lines between boxes and their arrowheads.
    Line,
    /// The words on a line.
    Label,
    /// Marks to stand out: bars of a chart, the dots of a start and an end.
    Accent,
}

/// How a line is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Light,
    Heavy,
    Dotted,
}

pub const UP: u8 = 1;
pub const DOWN: u8 = 2;
pub const LEFT: u8 = 4;
pub const RIGHT: u8 = 8;

#[derive(Clone, Copy, Debug)]
enum Cell {
    Empty,
    /// Lines leaving the cell's centre in these directions.
    Lines(u8, Weight, Ink),
    Glyph(char, Ink),
    /// The right half of a two-cell character.
    Rest,
}

#[derive(Default)]
pub struct Canvas {
    cells: Vec<Vec<Cell>>,
}

/// The character for lines leaving a cell in these directions.
fn joint(bits: u8, weight: Weight) -> char {
    let vertical = bits & !(UP | DOWN) == 0;
    let horizontal = bits & !(LEFT | RIGHT) == 0;
    match weight {
        Weight::Dotted if vertical => return '┆',
        Weight::Dotted if horizontal => return '┄',
        Weight::Heavy => {
            return match bits {
                _ if vertical => '┃',
                _ if horizontal => '━',
                b if b == DOWN | RIGHT => '┏',
                b if b == DOWN | LEFT => '┓',
                b if b == UP | RIGHT => '┗',
                b if b == UP | LEFT => '┛',
                b if b == UP | DOWN | RIGHT => '┣',
                b if b == UP | DOWN | LEFT => '┫',
                b if b == DOWN | LEFT | RIGHT => '┳',
                b if b == UP | LEFT | RIGHT => '┻',
                _ => '╋',
            };
        }
        _ => {}
    }
    match bits {
        _ if vertical => '│',
        _ if horizontal => '─',
        b if b == DOWN | RIGHT => '╭',
        b if b == DOWN | LEFT => '╮',
        b if b == UP | RIGHT => '╰',
        b if b == UP | LEFT => '╯',
        b if b == UP | DOWN | RIGHT => '├',
        b if b == UP | DOWN | LEFT => '┤',
        b if b == DOWN | LEFT | RIGHT => '┬',
        b if b == UP | LEFT | RIGHT => '┴',
        _ => '┼',
    }
}

impl Canvas {
    fn cell(&mut self, x: i32, y: i32) -> Option<&mut Cell> {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return None;
        };
        if self.cells.len() <= y {
            self.cells.resize_with(y + 1, Vec::new);
        }
        let row = &mut self.cells[y];
        if row.len() <= x {
            row.resize(x + 1, Cell::Empty);
        }
        Some(&mut row[x])
    }

    /// Lines out of the cell at `x`, `y`, joining any there already. Text
    /// stays over them.
    pub fn lines(&mut self, x: i32, y: i32, bits: u8, weight: Weight, ink: Ink) {
        let Some(cell) = self.cell(x, y) else { return };
        *cell = match *cell {
            Cell::Empty => Cell::Lines(bits, weight, ink),
            Cell::Lines(old, was, ink) => {
                let weight = if was == weight { weight } else { Weight::Light };
                Cell::Lines(old | bits, weight, ink)
            }
            other => other,
        };
    }

    /// A line through `points`, turning at each.
    pub fn path(&mut self, points: &[(i32, i32)], weight: Weight, ink: Ink) {
        for pair in points.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            if y0 == y1 {
                let (lo, hi) = (x0.min(x1), x0.max(x1));
                for x in lo..=hi {
                    let bits = if x > lo { LEFT } else { 0 } | if x < hi { RIGHT } else { 0 };
                    self.lines(x, y0, bits, weight, ink);
                }
            } else {
                let (lo, hi) = (y0.min(y1), y0.max(y1));
                for y in lo..=hi {
                    let bits = if y > lo { UP } else { 0 } | if y < hi { DOWN } else { 0 };
                    self.lines(x0, y, bits, weight, ink);
                }
            }
        }
    }

    /// One character at `x`, `y`, over whatever was there.
    pub fn put(&mut self, x: i32, y: i32, c: char, ink: Ink) {
        let wide = c.width().unwrap_or(0) == 2;
        // A wide character partly written over goes altogether.
        if matches!(self.row_cell(x, y), Some(Cell::Rest))
            && let Some(left) = self.cell(x - 1, y)
        {
            *left = Cell::Empty;
        }
        let covered = if wide { x + 2 } else { x + 1 };
        if matches!(self.row_cell(covered, y), Some(Cell::Rest))
            && let Some(rest) = self.cell(covered, y)
        {
            *rest = Cell::Empty;
        }
        if let Some(cell) = self.cell(x, y) {
            *cell = Cell::Glyph(c, ink);
        }
        if wide && let Some(cell) = self.cell(x + 1, y) {
            *cell = Cell::Rest;
        }
    }

    fn row_cell(&self, x: i32, y: i32) -> Option<Cell> {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return None;
        };
        self.cells.get(y).and_then(|row| row.get(x)).copied()
    }

    /// Text from `x` on row `y`; gives the column after it.
    pub fn text(&mut self, x: i32, y: i32, text: &str, ink: Ink) -> i32 {
        let mut at = x;
        for c in text.chars() {
            let width = c.width().unwrap_or(0);
            if width == 0 {
                continue;
            }
            self.put(at, y, c, ink);
            at += width as i32;
        }
        at
    }

    /// How wide the drawing is.
    pub fn width(&self) -> usize {
        self.rows()
            .iter()
            .map(|row| row_width(row))
            .max()
            .unwrap_or(0)
    }

    /// The drawing, row by row, in runs of one ink, without trailing blanks.
    pub fn rows(&self) -> Vec<Vec<(String, Ink)>> {
        let mut rows: Vec<Vec<(String, Ink)>> = self
            .cells
            .iter()
            .map(|row| {
                let mut runs: Vec<(String, Ink)> = Vec::new();
                for cell in row {
                    let (c, ink) = match *cell {
                        Cell::Empty => (' ', Ink::Blank),
                        Cell::Lines(bits, weight, ink) => (joint(bits, weight), ink),
                        Cell::Glyph(c, ink) => (c, ink),
                        Cell::Rest => continue,
                    };
                    match runs.last_mut() {
                        Some((text, last)) if *last == ink => text.push(c),
                        _ => runs.push((c.to_string(), ink)),
                    }
                }
                while runs.last().is_some_and(|(_, ink)| *ink == Ink::Blank) {
                    runs.pop();
                }
                runs
            })
            .collect();
        while rows.last().is_some_and(Vec::is_empty) {
            rows.pop();
        }
        rows
    }
}

/// How many cells `text` takes.
pub fn width(text: &str) -> usize {
    unicode_width::UnicodeWidthStr::width(text)
}

/// The cells of a drawn row.
pub fn row_width(row: &[(String, Ink)]) -> usize {
    row.iter().map(|(text, _)| width(text)).sum()
}
