//! Post-processing effects applied to the rendered buffer.
//!
//! Widgets draw a still frame; these functions then light or darken the cells
//! already in the buffer. Keeping effects separate means every screen gets the
//! same transitions without knowing about them.

use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    style::Color,
};

use crate::theme::{GOLD, SHADOW, mix};

const DEEP: Color = Color::Rgb(7, 7, 6);

fn each_cell(
    buf: &mut Buffer,
    area: Rect,
    mut f: impl FnMut(u16, u16, &mut ratatui::buffer::Cell),
) {
    let area = area.intersection(buf.area);
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buf.cell_mut(Position { x, y }) {
                f(x, y, cell);
            }
        }
    }
}

fn fg_of(color: Color) -> Color {
    if color == Color::Reset { SHADOW } else { color }
}

/// Pull every cell toward deep shadow. `amount = 0` leaves it unchanged.
pub fn dim(buf: &mut Buffer, area: Rect, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    each_cell(buf, area, |_, _, cell| {
        cell.fg = mix(fg_of(cell.fg), DEEP, amount);
        cell.bg = mix(fg_of(cell.bg), DEEP, amount);
    });
}

/// Light spreading from the centre of `area`, as when a door opens onto a lit
/// hall. Cells beyond the light's edge are hidden; the edge itself glows.
pub fn reveal(buf: &mut Buffer, area: Rect, progress: f32) {
    if progress >= 1.0 || area.is_empty() {
        return;
    }
    let cx = f32::from(area.x) + f32::from(area.width) / 2.0;
    let cy = f32::from(area.y) + f32::from(area.height) / 2.0;
    let rx = (f32::from(area.width) / 2.0).max(1.0);
    let ry = (f32::from(area.height) / 2.0).max(1.0);
    let front = progress * 1.6;
    each_cell(buf, area, |x, y, cell| {
        let dx = (f32::from(x) + 0.5 - cx) / rx;
        let dy = (f32::from(y) + 0.5 - cy) / ry;
        let distance = (dx * dx + dy * dy).sqrt();
        let hidden = ((distance - front + 0.3) / 0.3).clamp(0.0, 1.0);
        let edge = (1.0 - ((distance - front + 0.15).abs() / 0.15)).clamp(0.0, 1.0);
        cell.fg = mix(mix(fg_of(cell.fg), GOLD, edge * 0.25), SHADOW, hidden);
        cell.bg = mix(fg_of(cell.bg), SHADOW, hidden);
    });
}

/// A soft band of `color` passing along `area` at `position` (0..1, left to right).
pub fn sweep(buf: &mut Buffer, area: Rect, position: f32, color: Color, strength: f32) {
    if area.is_empty() {
        return;
    }
    let head = f32::from(area.x) + position * f32::from(area.width);
    each_cell(buf, area, |x, _, cell| {
        let distance = (f32::from(x) - head) / 6.0;
        let glow = (-distance * distance).exp() * strength;
        if glow > 0.02 {
            cell.bg = mix(fg_of(cell.bg), color, glow * 0.55);
            cell.fg = mix(fg_of(cell.fg), SHADOW, glow * 0.6);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Style;

    #[test]
    fn effects_stay_inside_the_buffer() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 10, 4));
        buf.set_style(buf.area, Style::default().fg(GOLD).bg(SHADOW));
        let outside = Rect::new(5, 2, 20, 20);
        dim(&mut buf, outside, 0.5);
        reveal(&mut buf, outside, 0.3);
        sweep(&mut buf, outside, 0.5, GOLD, 1.0);
        assert_eq!(buf[(0, 0)].fg, GOLD);
        assert_ne!(buf[(9, 3)].fg, GOLD);
    }
}
