//! A quiet stained-glass backdrop for the Sainte-Chapelle theme.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
};

use crate::theme::{MORTAR, RUST, SAND, SEA, SLATE, TAWNY};

const GLASS: [Color; 5] = [SLATE, RUST, SEA, TAWNY, SAND];

pub fn draw(frame: &mut Frame, area: Rect, clock: f64, broad: bool) {
    if area.width < 24 || area.height < 8 {
        return;
    }
    let width = area
        .width
        .min(if broad { 43 } else { 33 })
        .saturating_sub(4);
    let height = area.height.saturating_sub(3).min(20);
    let left = area.right().saturating_sub(width + 2);
    let top = area.y + 1;
    let centre = left + width / 2;
    let rise = (height / 4).max(2);
    let phase = (clock * 1.5) as usize;
    for row in 0..height {
        let span = if row < rise {
            2 + (width.saturating_sub(4) * row) / rise
        } else {
            width.saturating_sub(2)
        } / 2;
        let x0 = centre.saturating_sub(span);
        let x1 = (centre + span).min(area.right().saturating_sub(1));
        let y = top + row;
        if y >= area.bottom() {
            break;
        }
        let edge = if row < rise {
            ("╱", "╲")
        } else {
            ("│", "│")
        };
        cell(frame, x0, y, edge.0, MORTAR);
        cell(frame, x1, y, edge.1, MORTAR);
        if row == height - 1 {
            for x in x0..=x1 {
                cell(frame, x, y, "─", MORTAR);
            }
        } else if row > 1 {
            for x in (x0 + 3..x1.saturating_sub(2)).step_by(5) {
                let index = (usize::from(x) * 7 + usize::from(row) * 11) % GLASS.len();
                if (usize::from(x) + usize::from(row)) % 3 == 0 {
                    let color = GLASS[(index + phase / 6) % GLASS.len()];
                    cell(
                        frame,
                        x,
                        y,
                        if index.is_multiple_of(2) {
                            "◇"
                        } else {
                            "✧"
                        },
                        color,
                    );
                }
            }
        }
    }
}

fn cell(frame: &mut Frame, x: u16, y: u16, symbol: &str, color: Color) {
    if let Some(cell) = frame.buffer_mut().cell_mut((x, y)) {
        cell.set_symbol(symbol).set_style(Style::new().fg(color));
    }
}
