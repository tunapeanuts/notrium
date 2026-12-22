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
