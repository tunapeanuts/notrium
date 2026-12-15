//! The elevation the working screens are drawn as, instead of a set of boxed
//! panels: a cornice along the top that carries each bay's name, slim columns
//! standing between the bays, and a plinth underneath.

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Margin, Rect},
    style::{Color, Style},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use super::spaced;
use crate::theme::{GRANITE, IVORY, MORTAR, mix};

pub struct Facade {
    area: Rect,
    cornice: u16,
    plinth: u16,
    /// The rows between cornice and plinth, across the whole front.
    pub bays: Rect,
    airy: bool,
}

impl Facade {
    pub fn new(area: Rect) -> Self {
        let airy = area.height >= 18;
        let [_, cornice, bays, plinth] = area.layout(&Layout::vertical([
            Constraint::Length(u16::from(airy)),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ]));
        Self {
            area,
            cornice: cornice.y,
            plinth: plinth.y,
            bays,
            airy,
        }
    }

    /// Lays cornice and plinth across the front (in `tint` over the bay given
    /// with it) and raises a column at each x in `columns`.
    pub fn build(&self, buf: &mut Buffer, columns: &[u16], lit: Option<(Rect, Color)>) {
        for x in self.area.left()..self.area.right() {
            let color = match lit {
                Some((bay, tint)) if x >= bay.left() && x < bay.right() => tint,
                _ => MORTAR,
            };
            buf[(x, self.cornice)].set_symbol("─").set_fg(color);
            buf[(x, self.plinth)].set_symbol("─").set_fg(color);
        }
        for &x in columns {
            buf[(x, self.cornice)].set_symbol("╥").set_fg(MORTAR);
            buf[(x, self.plinth)].set_symbol("╨").set_fg(MORTAR);
            for y in self.bays.top()..self.bays.bottom() {
                buf[(x, y)].set_symbol("║").set_fg(MORTAR);
            }
        }
    }

    /// A bay's name, cut in spaced capitals into the cornice when it fits.
    pub fn name(&self, buf: &mut Buffer, bay: Rect, name: &str) {
        let cut = spaced(name);
        let text = if cut.width() + 2 <= usize::from(bay.width) {
            cut
        } else {
            name.to_string()
        };
        let style = Style::new().fg(mix(GRANITE, IVORY, 0.25));
        inscribe(buf, bay, self.cornice, vec![Span::styled(text, style)]);
    }

    /// Any text set into the cornice over `bay`.
    pub fn title(&self, buf: &mut Buffer, bay: Rect, spans: Vec<Span<'_>>) {
        inscribe(buf, bay, self.cornice, spans);
    }

    /// Text set into the plinth under `bay`.
    pub fn foot(&self, buf: &mut Buffer, bay: Rect, spans: Vec<Span<'_>>) {
        inscribe(buf, bay, self.plinth, spans);
    }

    /// The usable part of a bay: side margins, and a row of air under the
    /// cornice when there is height to spare.
    pub fn inner(&self, bay: Rect, side: u16) -> Rect {
        let inner = bay.inner(Margin::new(side, 0));
        let top = u16::from(self.airy).min(inner.height);
        Rect::new(inner.x, inner.y + top, inner.width, inner.height - top)
    }
}

/// Text set into a horizontal rule, centred over `bay`, with a space each side.
fn inscribe(buf: &mut Buffer, bay: Rect, y: u16, spans: Vec<Span<'_>>) {
    let line = Line::from(spans);
    let width = (line.width() as u16 + 2).min(bay.width);
    if width < 4 {
        return;
    }
    let x = bay.x + (bay.width - width) / 2;
    buf.set_line(x, y, &Line::from(" "), 1);
    buf.set_line(x + 1, y, &line, width - 2);
    buf.set_line(x + width - 1, y, &Line::from(" "), 1);
}
