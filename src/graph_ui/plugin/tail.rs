
// Added by notrium after the ui file, when it builds the file into a
// library: what notrium calls is reached from here, inside the file's own
// module, so that its items need not be `pub`.

#[doc(hidden)]
pub(crate) mod __notrium {
    use ratatui::style::Color;
    use yozakura_gallery::town::{Ink, Kind, Pen, Piece};

    pub(crate) fn kinds() -> [&'static str; 3] {
        super::KINDS
    }

    pub(crate) fn parts() -> [&'static str; 5] {
        super::PARTS
    }

    pub(crate) fn street() -> &'static [(&'static [&'static str], &'static [&'static str])] {
        super::STREET
    }

    pub(crate) fn frame(pen: &mut Pen, kind: Kind, heights: &[usize], ink: &Ink) {
        super::frame(pen, kind, heights, ink)
    }

    pub(crate) fn piece(
        pen: &mut Pen,
        kind: Kind,
        at: (usize, usize),
        piece: Option<&Piece>,
        ink: &Ink,
    ) {
        super::piece(pen, kind, at, piece, ink)
    }

    pub(crate) fn alone(pen: &mut Pen, index: usize, seed: usize, color: Color) {
        super::alone(pen, index, seed, color)
    }

    pub(crate) fn miniature(
        kind: Option<Kind>,
        notes: usize,
        tier: usize,
    ) -> &'static [&'static str] {
        super::miniature(kind, notes, tier)
    }
}
