//! The themes notrium comes with. Each is a theme file from yozakura-gallery,
//! the same file its gallery shows, built in by `build.rs` when notrium is
//! built, and drawn as the writer's own themes are: its views are widgets
//! in their own final colours, which the palette leaves as they are.

use std::sync::LazyLock;

use ratatui::{Frame, buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

use super::{STONE, Theme, keep_painted, keep_painted_colors};
use crate::graph::Architecture;

/// The theme files, as `build.rs` declares them. What only the gallery
/// reads, such as their tags, goes unused here.
#[allow(dead_code)]
mod files {
    include!(concat!(env!("OUT_DIR"), "/themes.rs"));
}

/// A theme from its file: the name, then the module `build.rs` gave it.
macro_rules! built_in {
    ($name:literal, $file:ident) => {
        LazyLock::new(|| {
            fn panorama(frame: &mut Frame, area: Rect, horizon: u16, clock: f64) {
                // Two pixels to a row, so twice as many rows, and the
                // horizon twice as far down.
                let (rows, horizon) = (area.height.saturating_mul(2), horizon.saturating_mul(2));
                let view = files::$file::panorama(area.width, rows, horizon, clock);
                paint_panorama(frame, area, view);
            }
            fn page(frame: &mut Frame, area: Rect, clock: f64) {
                let lines = files::$file::page(area.width, area.height, clock);
                paint_page(frame, area, lines);
            }
            Theme {
                name: $name,
                mark: files::$file::MARK,
                palette: palette(&files::$file::PALETTE),
                architecture: architecture(files::$file::ARCHITECTURE),
                panorama: &panorama,
                page: &page,
            }
        })
    };
}

pub(crate) static MONT_SAINT_MICHEL: LazyLock<Theme> =
    built_in!("mont-saint-michel", mont_saint_michel);
pub(crate) static EDINBURGH: LazyLock<Theme> = built_in!("edinburgh", edinburgh);
pub(crate) static VENICE: LazyLock<Theme> = built_in!("venice", venice);
pub(crate) static DUBROVNIK: LazyLock<Theme> = built_in!("dubrovnik", dubrovnik);
pub(crate) static MIDNIGHT_TOKYO: LazyLock<Theme> = built_in!("midnight-tokyo", midnight_tokyo);
pub(crate) static MOUNT_FUJI: LazyLock<Theme> = built_in!("mount-fuji", mount_fuji);
pub(crate) static YOZAKURA: LazyLock<Theme> = built_in!("yozakura", yozakura);

/// What each stone colour becomes, as [`Theme::palette`] has it: nothing at
/// all when the theme keeps the stone as it is.
fn palette(colors: &[Color; 13]) -> &'static [(Color, Color)] {
    if *colors == STONE {
        return &[];
    }
    Box::leak(STONE.iter().copied().zip(colors.iter().copied()).collect())
}

fn architecture(name: &str) -> Architecture {
    match name {
        "japanese" => Architecture::Japanese,
        _ => Architecture::European,
    }
}

/// Draws a theme's view over the whole area, in colours the palette leaves
/// as they are.
fn paint_panorama(frame: &mut Frame, area: Rect, view: impl Widget) {
    let buf = frame.buffer_mut();
    let area = area.intersection(buf.area);
    if area.is_empty() {
        return;
    }
    view.render(area, buf);
    keep_painted(buf, area);
}

/// Draws the lines a theme puts behind the page: only the cells with dots
/// in them, in the theme's own colours, over a ground that still takes its
/// palette.
fn paint_page(frame: &mut Frame, area: Rect, lines: impl Widget) {
    let buf = frame.buffer_mut();
    let area = area.intersection(buf.area);
    if area.is_empty() {
        return;
    }
    let mut drawn = Buffer::empty(area);
    lines.render(area, &mut drawn);
    for position in area.positions() {
        let dot = &drawn[position];
        if dot.symbol() == " " {
            continue;
        }
        let fg = (dot.fg != Color::Reset).then_some(dot.fg);
        let bg = (dot.bg != Color::Reset).then_some(dot.bg);
        let cell = &mut buf[position];
        cell.set_symbol(dot.symbol());
        if let Some(fg) = fg {
            cell.set_fg(fg);
        }
        if let Some(bg) = bg {
            cell.set_bg(bg);
        }
        keep_painted_colors((position.x, position.y), fg, bg);
    }
}
