//! The library notrium builds a ui file into. This is not part of notrium:
//! notrium writes it as the `src/lib.rs` of a small crate whose `src/ui.rs`
//! is the ui file with `tail.rs` after it, and builds that with Cargo (see
//! `src/graph_ui/plugin.rs` in notrium).
//!
//! What notrium asks of the ui crosses in plain C: numbers, text, and the
//! dots and colours of cells. The library and notrium so need not be built
//! by the same compiler, nor with the same Ratatui or yozakura-gallery.

use std::{
    cell::RefCell,
    panic::{self, AssertUnwindSafe},
    slice,
    sync::Once,
};

use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};
use yozakura_gallery::{
    Braille,
    town::{Ink, Kind, Part, Pen, Piece},
};

#[allow(dead_code)]
mod ui;

use ui::__notrium as file;

/// A colour as it crosses, `0xRRGGBB`, or this for one left as it was; a
/// kind or a part that is none.
const NONE: u32 = u32::MAX;

/// Where notrium draws a building close up: its canvas, in cells, and the
/// building's left edge and the ground it stands on, in dots.
#[repr(C)]
pub struct Canvas {
    pub width: u16,
    pub height: u16,
    pub x: i32,
    pub ground: i32,
}

/// What notrium asks to be drawn close up: a building of `kind`, or, if
/// that is [`NONE`], the notes alone in `alone`.
#[repr(C)]
pub struct Asked {
    pub kind: u32,
    pub heights: *const usize,
    pub bays: usize,
    pub frame: u32,
    pub faint: u32,
    pub pieces: *const Bay,
    pub count: usize,
    pub alone: *const Alone,
    pub notes: usize,
}

/// One bay of one storey, and the part that stands there, [`NONE`] where no
/// note does.
#[repr(C)]
pub struct Bay {
    pub bay: usize,
    pub storey: usize,
    pub part: u32,
    pub color: u32,
    pub depth: u32,
}

/// A note alone, at its place along the row.
#[repr(C)]
pub struct Alone {
    pub index: usize,
    pub seed: usize,
    pub color: u32,
}

/// A cell as it crosses to notrium: its Braille dots, the colour they are
/// in, and its shade, [`NONE`] where it has none.
#[repr(C)]
pub struct Dotted {
    pub dots: u32,
    pub fg: u32,
    pub bg: u32,
}

/// The version of what crosses between notrium and this library.
#[unsafe(no_mangle)]
pub extern "C" fn notrium_ui_abi() -> u32 {
    1
}

/// The names of the kinds (`which` 0) or of the parts (1), joined by
/// newlines.
///
/// # Safety
///
/// `out` holds `capacity` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notrium_ui_names(which: u32, out: *mut u8, capacity: usize) -> usize {
    let names = match which {
        0 => file::kinds().join("\n"),
        _ => file::parts().join("\n"),
    };
    unsafe { copy_out(names.as_bytes(), out, capacity) }
}

/// How many figures are in the streets.
#[unsafe(no_mangle)]
pub extern "C" fn notrium_ui_street_length() -> usize {
    file::street().len()
}

/// The figure at `index` in the streets, at full size or, if `small` is 1,
/// in one cell: its rows joined by newlines.
///
/// # Safety
///
/// `out` holds `capacity` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notrium_ui_street(
    index: usize,
    small: u32,
    out: *mut u8,
    capacity: usize,
) -> usize {
    let Some(&(full, cell)) = file::street().get(index) else {
        return 0;
    };
    let rows = if small == 1 { cell } else { full };
    unsafe { copy_out(rows.join("\n").as_bytes(), out, capacity) }
}

/// The miniature of a building of `notes` notes of the kind `kind`, or of a
/// note alone if it is [`NONE`], at the size `tier`: its rows joined by
/// newlines, giving their length; or, if the ui panics, what it said,
/// giving minus its length.
///
/// # Safety
///
/// `out` holds `capacity` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notrium_ui_miniature(
    kind: u32,
    notes: usize,
    tier: usize,
    out: *mut u8,
    capacity: usize,
) -> isize {
    match caught(|| file::miniature(kind_of(kind), notes, tier).join("\n")) {
        Ok(rows) => unsafe { copy_out(rows.as_bytes(), out, capacity) as isize },
        Err(said) => -(unsafe { copy_out(said.as_bytes(), out, capacity) }.max(1) as isize),
    }
}

/// Draws what is `asked` on a canvas the size of notrium's, with the pen
/// where notrium's is, and copies each of its cells into `out`, giving 0;
/// or, if the ui panics, gives the length of what it said and copies that
/// into `message`.
///
/// # Safety
///
/// `canvas` and `asked` point to what they say, the arrays in `asked` hold
/// as many as it says, `out` holds `width * height` cells and `message`
/// `capacity` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notrium_ui_front(
    canvas: *const Canvas,
    asked: *const Asked,
    out: *mut Dotted,
    message: *mut u8,
    capacity: usize,
) -> usize {
    let (canvas, asked) = unsafe { (&*canvas, &*asked) };
    let (heights, pieces, alone) = unsafe {
        (
            many(asked.heights, asked.bays),
            many(asked.pieces, asked.count),
            many(asked.alone, asked.notes),
        )
    };
    let area = Rect::new(0, 0, canvas.width, canvas.height);
    let drawn = caught(|| {
        let mut dots = Braille::new(canvas.width, canvas.height);
        let mut pen = Pen::new(&mut dots, canvas.x, canvas.ground);
        match kind_of(asked.kind) {
            None => {
                for note in alone {
                    file::alone(&mut pen, note.index, note.seed, color(note.color));
                }
            }
            Some(kind) => {
                let ink = Ink {
                    frame: color(asked.frame),
                    faint: color(asked.faint),
                };
                file::frame(&mut pen, kind, heights, &ink);
                for bay in pieces {
                    let piece = Part::ALL.get(bay.part as usize).map(|&part| Piece {
                        part,
                        color: color(bay.color),
                        depth: color(bay.depth),
                    });
                    file::piece(&mut pen, kind, (bay.bay, bay.storey), piece.as_ref(), &ink);
                }
            }
        }
        let mut buffer = Buffer::empty(area);
        dots.render(area, &mut buffer);
        buffer
    });
    match drawn {
        Ok(buffer) => {
            let cells = usize::from(canvas.width) * usize::from(canvas.height);
            for (i, cell) in buffer.content.iter().take(cells).enumerate() {
                let symbol = cell.symbol().chars().next().map_or(0, u32::from);
                let dots = match symbol {
                    0x2801..=0x28ff => symbol - 0x2800,
                    _ => 0,
                };
                let cell = Dotted {
                    dots,
                    fg: if dots == 0 { NONE } else { packed(cell.fg) },
                    bg: packed(cell.bg),
                };
                unsafe { out.add(i).write(cell) };
            }
            0
        }
        Err(said) => unsafe { copy_out(said.as_bytes(), message, capacity) }.max(1),
    }
}

/// The `length` things at `at`.
unsafe fn many<'a, T>(at: *const T, length: usize) -> &'a [T] {
    if at.is_null() || length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(at, length) }
    }
}

fn kind_of(kind: u32) -> Option<Kind> {
    Kind::ALL.get(kind as usize).copied()
}

fn color(color: u32) -> Color {
    let [_, r, g, b] = color.to_be_bytes();
    if color == NONE {
        Color::Reset
    } else {
        Color::Rgb(r, g, b)
    }
}

thread_local! {
    /// What the ui said when it last panicked.
    static PANIC: RefCell<Option<String>> = const { RefCell::new(None) };
}

static QUIET: Once = Once::new();

/// What `run` gives, or, if the ui panics, what it said.
fn caught<T>(run: impl FnOnce() -> T) -> Result<T, String> {
    // A panic is told to notrium rather than printed over its screen.
    QUIET.call_once(|| {
        panic::set_hook(Box::new(|info| {
            PANIC.with_borrow_mut(|last| *last = Some(info.to_string()));
        }));
    });
    panic::catch_unwind(AssertUnwindSafe(run)).map_err(|_| {
        PANIC
            .with_borrow_mut(Option::take)
            .unwrap_or_else(|| "the ui panicked".into())
    })
}

/// Copies as much of `text` into `out` as `capacity` holds, and gives its
/// whole length.
unsafe fn copy_out(text: &[u8], out: *mut u8, capacity: usize) -> usize {
    let length = text.len().min(capacity);
    if length > 0 && !out.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), out, length) };
    }
    text.len()
}

fn packed(color: Color) -> u32 {
    let (r, g, b) = match color {
        Color::Reset => return NONE,
        Color::Rgb(r, g, b) => (r, g, b),
        Color::Indexed(i) => indexed(i),
        Color::Black => indexed(0),
        Color::Red => indexed(1),
        Color::Green => indexed(2),
        Color::Yellow => indexed(3),
        Color::Blue => indexed(4),
        Color::Magenta => indexed(5),
        Color::Cyan => indexed(6),
        Color::Gray => indexed(7),
        Color::DarkGray => indexed(8),
        Color::LightRed => indexed(9),
        Color::LightGreen => indexed(10),
        Color::LightYellow => indexed(11),
        Color::LightBlue => indexed(12),
        Color::LightMagenta => indexed(13),
        Color::LightCyan => indexed(14),
        Color::White => indexed(15),
    };
    (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

/// The colour xterm shows for one of its 256.
fn indexed(i: u8) -> (u8, u8, u8) {
    const SYSTEM: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (205, 0, 0),
        (0, 205, 0),
        (205, 205, 0),
        (0, 0, 238),
        (205, 0, 205),
        (0, 205, 205),
        (229, 229, 229),
        (127, 127, 127),
        (255, 0, 0),
        (0, 255, 0),
        (255, 255, 0),
        (92, 92, 255),
        (255, 0, 255),
        (0, 255, 255),
        (255, 255, 255),
    ];
    match i {
        0..=15 => SYSTEM[usize::from(i)],
        16..=231 => {
            let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            let i = i - 16;
            (level(i / 36), level(i / 6 % 6), level(i % 6))
        }
        _ => {
            let v = 8 + 10 * (i - 232);
            (v, v, v)
        }
    }
}
