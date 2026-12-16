//! A small Braille canvas: dots over a rectangle of cells, one colour to a
//! cell, with a ground colour for cells in shadow. The home screen draws its
//! cathedral on it and the Graph screen its town.

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

/// The dots of a Braille cell, by column and then row within it.
const BITS: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];

/// Braille dots over a rectangle of cells, one colour to a cell, written to
/// the buffer in one go. Dots are counted from the top left; they are as
/// tall as they are wide, two across and four down in each cell.
pub struct Braille {
    area: Rect,
    bits: Vec<u8>,
    fg: Vec<Option<Color>>,
    bg: Vec<Option<Color>>,
}

impl Braille {
    pub fn new(area: Rect) -> Self {
        let cells = usize::from(area.width) * usize::from(area.height);
        Self {
            area,
            bits: vec![0; cells],
            fg: vec![None; cells],
            bg: vec![None; cells],
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (w, h) = (i32::from(self.area.width), i32::from(self.area.height));
        ((0..w).contains(&x) && (0..h).contains(&y)).then(|| (y * w + x) as usize)
    }

    /// Lights the dot at `(x, y)`.
    pub fn dot(&mut self, x: i32, y: i32, color: Color) {
        if let Some(i) = self.index(x.div_euclid(2), y.div_euclid(4)) {
            self.bits[i] |= BITS[x.rem_euclid(2) as usize][y.rem_euclid(4) as usize];
            self.fg[i] = Some(color);
        }
    }

    /// A straight line of dots between two dots, both ends included.
    pub fn line(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), color: Color) {
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = ((x1 - x0).signum(), (y1 - y0).signum());
        let (mut x, mut y, mut error) = (x0, y0, dx + dy);
        loop {
            self.dot(x, y, color);
            if x == x1 && y == y1 {
                break;
            }
            let twice = 2 * error;
            if twice >= dy {
                error += dy;
                x += sx;
            }
            if twice <= dx {
                error += dx;
                y += sy;
            }
        }
    }

    /// The outline of a shape within the box of dots from `top_left` to
    /// `bottom_right`: each dot inside it with a dot outside beside it, in
    /// the colour `at` gives for the dot. A dot `at` marks as filled is lit
    /// wherever it lies, edge or not.
    pub fn outline(
        &mut self,
        (left, top): (f64, f64),
        (right, bottom): (f64, f64),
        at: impl Fn(i32, i32) -> Option<(Color, bool)>,
    ) {
        let width = 2 * i32::from(self.area.width);
        let height = 4 * i32::from(self.area.height);
        let (x0, x1) = (left.floor() as i32, right.ceil() as i32);
        let (y0, y1) = (top.floor() as i32, bottom.ceil() as i32);
        for y in y0.max(0)..y1.min(height) {
            for x in x0.max(0)..x1.min(width) {
                let Some((color, filled)) = at(x, y) else {
                    continue;
                };
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(dx, dy)| at(x + dx, y + dy).is_none());
                if filled || edge {
                    self.dot(x, y, color);
                }
            }
        }
    }

    /// Darkens a cell's ground, as for the depth of an opening.
    pub fn shade(&mut self, x: i32, y: i32, color: Color) {
        if let Some(i) = self.index(x, y) {
            self.bg[i] = Some(color);
        }
    }

    pub fn render(&self, buf: &mut Buffer) {
        for (i, (&bits, (&fg, &bg))) in self
            .bits
            .iter()
            .zip(self.fg.iter().zip(&self.bg))
            .enumerate()
        {
            if bits == 0 && bg.is_none() {
                continue;
            }
            let x = self.area.x + (i % usize::from(self.area.width)) as u16;
            let y = self.area.y + (i / usize::from(self.area.width)) as u16;
            let cell = &mut buf[(x, y)];
            if bits != 0 {
                cell.set_char(char::from_u32(0x2800 + u32::from(bits)).unwrap_or(' '));
                if let Some(fg) = fg {
                    cell.set_fg(fg);
                }
            } else {
                cell.set_char(' ');
            }
            if let Some(bg) = bg {
                cell.set_bg(bg);
            }
        }
    }
}
