
// Added by notrium after the theme file, when it builds the file into a
// library: what the file leaves out comes from notrium's defaults (an item
// the file declares itself comes before one brought in with `*`), and what
// notrium calls is reached from here, inside the file's own module, so that
// its items need not be `pub`.

#[allow(unused_imports)]
pub(crate) use crate::defaults::*;

#[doc(hidden)]
pub(crate) mod __notrium {
    use ratatui::{style::Color, widgets::Widget};

    pub(crate) fn mark() -> Vec<String> {
        super::MARK.iter().map(|row| row.to_string()).collect()
    }

    pub(crate) fn palette() -> Vec<Color> {
        super::PALETTE.iter().copied().collect()
    }

    pub(crate) fn architecture() -> String {
        super::ARCHITECTURE.to_string()
    }

    pub(crate) fn panorama(width: u16, rows: u16, horizon: u16, seconds: f64) -> impl Widget {
        super::panorama(width, rows, horizon, seconds)
    }

    pub(crate) fn page(width: u16, height: u16, seconds: f64) -> impl Widget {
        super::page(width, height, seconds)
    }
}
