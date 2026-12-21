//! The library notrium builds a theme file into. This is not part of
//! notrium: notrium writes it as the `src/lib.rs` of a small crate whose
//! `src/theme.rs` is the theme file with `tail.rs` after it, and builds
//! that with Cargo (see `src/theme/plugin.rs` in notrium).
//!
//! What notrium asks of the theme crosses in plain C: numbers, text, and
//! cells of a character and two colours. The library and notrium so need
//! not be built by the same compiler, nor with the same Ratatui.

use std::{
    cell::RefCell,
    panic::{self, AssertUnwindSafe},
    sync::Once,
};

use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

#[allow(dead_code)]
mod theme;

use theme::__notrium as file;

/// What a theme file may leave out.
pub(crate) mod defaults {
    use ratatui::style::Color;
    use yozakura_terminal::Braille;

    /// A hill under a star.
    pub const MARK: [&str; 4] = [
        ".........#..",
        "...##...###.",
        ".######..#..",
        "############",
    ];

    /// The stone colours as they are.
    pub const PALETTE: [Color; 13] = super::STONE;

    pub const ARCHITECTURE: &str = "european";

    /// Nothing behind the page.
    pub fn page(width: u16, height: u16, _seconds: f64) -> Braille {
        Braille::new(width, height)
    }
}

/// The stone colours notrium draws its screens in, in the order a palette
/// gives what each becomes: shadow, nave, apse, mortar, granite, ivory,
/// tawny, gold, slate, sea, sand, rust, rubric.
const STONE: [Color; 13] = [
    Color::Rgb(18, 17, 16),
    Color::Rgb(26, 25, 23),
    Color::Rgb(40, 38, 35),
    Color::Rgb(72, 69, 65),
    Color::Rgb(146, 141, 133),
    Color::Rgb(214, 207, 195),
    Color::Rgb(178, 165, 146),
    Color::Rgb(198, 162, 108),
    Color::Rgb(124, 136, 150),
    Color::Rgb(124, 146, 136),
    Color::Rgb(172, 158, 134),
    Color::Rgb(168, 98, 86),
    Color::Rgb(192, 124, 104),
];

/// A cell as it crosses to notrium: its character, and its colours as
/// `0xRRGGBB`, or [`NONE`] for a colour left as it was.
#[repr(C)]
pub struct Cell {
    pub symbol: u32,
    pub fg: u32,
    pub bg: u32,
}

const NONE: u32 = u32::MAX;

/// The version of what crosses between notrium and this library.
#[unsafe(no_mangle)]
pub extern "C" fn notrium_theme_abi() -> u32 {
    1
}

/// The mark's rows, joined by newlines.
///
/// # Safety
///
/// `out` holds `capacity` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notrium_theme_mark(out: *mut u8, capacity: usize) -> usize {
    unsafe { copy_out(file::mark().join("\n").as_bytes(), out, capacity) }
}

/// What each stone colour becomes, as many as the theme gives; none when
/// it keeps the stone.
///
/// # Safety
///
/// `out` holds `capacity` colours.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notrium_theme_palette(out: *mut u32, capacity: usize) -> usize {
    let palette = file::palette();
    if palette == STONE {
        return 0;
    }
    for (i, &color) in palette.iter().take(capacity).enumerate() {
        unsafe { out.add(i).write(packed(color)) };
    }
    palette.len()
}

/// The buildings the Graph raises, by name.
///
/// # Safety
///
/// `out` holds `capacity` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notrium_theme_architecture(out: *mut u8, capacity: usize) -> usize {
    unsafe { copy_out(file::architecture().as_bytes(), out, capacity) }
}

/// The scene behind the Home screen, `width` cells across and `height`
/// down, its horizon `horizon` rows down, at `seconds` on the clock. The
/// theme draws it two pixels to a cell, one above the other.
///
/// # Safety
///
/// `out` holds `width * height` cells and `message` `capacity` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notrium_theme_panorama(
    width: u16,
    height: u16,
    horizon: u16,
    seconds: f64,
    out: *mut Cell,
    message: *mut u8,
    capacity: usize,
) -> usize {
    let (rows, horizon) = (height.saturating_mul(2), horizon.saturating_mul(2));
    unsafe {
        draw((width, height), out, (message, capacity), || {
            file::panorama(width, rows, horizon, seconds)
        })
    }
}

/// The faint lines behind the page, `width` cells across and `height`
/// down, at `seconds` on the clock.
///
/// # Safety
///
/// As for [`notrium_theme_panorama`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notrium_theme_page(
    width: u16,
    height: u16,
    seconds: f64,
    out: *mut Cell,
    message: *mut u8,
    capacity: usize,
) -> usize {
    unsafe {
        draw((width, height), out, (message, capacity), || {
            file::page(width, height, seconds)
        })
    }
}

thread_local! {
    /// What the theme said when it last panicked.
    static PANIC: RefCell<Option<String>> = const { RefCell::new(None) };
}

static QUIET: Once = Once::new();

/// Draws what `widget` gives over `width` by `height` cells into `out`,
/// giving 0; or, if the theme panics, gives the length of what it said and
/// copies that into `message`.
unsafe fn draw<W: Widget>(
    (width, height): (u16, u16),
    out: *mut Cell,
    (message, capacity): (*mut u8, usize),
    widget: impl FnOnce() -> W,
) -> usize {
    // A panic is told to notrium rather than printed over its screen.
    QUIET.call_once(|| {
        panic::set_hook(Box::new(|info| {
            PANIC.with_borrow_mut(|last| *last = Some(info.to_string()));
        }));
    });
    let area = Rect::new(0, 0, width, height);
    let drawn = panic::catch_unwind(AssertUnwindSafe(|| {
        let mut buffer = Buffer::empty(area);
        widget().render(area, &mut buffer);
        buffer
    }));
    match drawn {
        Ok(buffer) => {
            let cells = usize::from(width) * usize::from(height);
            for (i, cell) in buffer.content.iter().take(cells).enumerate() {
                let symbol = cell.symbol().chars().next().unwrap_or(' ');
                let cell = Cell {
                    symbol: u32::from(symbol),
                    fg: packed(cell.fg),
                    bg: packed(cell.bg),
                };
                unsafe { out.add(i).write(cell) };
            }
            0
        }
        Err(_) => {
            let said = PANIC
                .with_borrow_mut(Option::take)
                .unwrap_or_else(|| "the theme panicked".into());
            unsafe { copy_out(said.as_bytes(), message, capacity) }.max(1)
        }
    }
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
