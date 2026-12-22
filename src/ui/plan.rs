//! The Graph screen's town plan: the vault seen from above, as old town
//! plans drew a town, every building a small elevation standing where it
//! stands. Each is a miniature of the building its notes raise, as the ui
//! draws it (spire and gables for Gothic, dome and wings for Baroque, low
//! gable and squat tower for Romanesque; or in Japanese style architecture,
//! a castle in tiers on its stone base, a hall under a great roof, a house
//! under a long one), larger the more notes it holds, its name beneath it.
//! Where notes in two buildings link, a footpath of dots runs between their
//! doors. Notes with no links are the figures in the open ground between:
//! townsfolk mostly, and trees, lamps, stalls, benches, wells, each folder's
//! standing together, drawn faint and nameless so the buildings stand out.
//! The chosen building or figure is gilded and named; the paths from a
//! chosen building, and the buildings they reach, are lit.

use std::collections::HashSet;

mod layout;

use layout::{Laid, MARGIN, lay};

use ratatui::{Frame, layout::Rect, style::Style};
use unicode_width::UnicodeWidthStr;

use super::{braille::Braille, truncate};
use crate::{
    graph::{self, Building, NAME, Town},
    graph_ui::{self, Ui},
    theme::{GOLD, GRANITE, IVORY, MORTAR, NAVE, SAND, TAWNY, mix},
};

/// Draws the plan in `inner`, in the ui `ui`: the whole town if
/// it fits there, drawn smaller as it must, or else the camera on the
/// chosen building or figure, gliding over from `from` while `glide` runs
/// to 1. The chosen one gilds as it does. Returns where the chosen one's
/// miniature stands on the screen.
pub fn draw(
    frame: &mut Frame,
    inner: Rect,
    (town, ui): (&Town, &Ui),
    names: &[String],
    chosen: usize,
    from: Option<usize>,
    glide: f32,
) -> Rect {
    let gilding = glide;
    let view = (i32::from(inner.width), i32::from(inner.height));
    let Laid {
        at,
        first,
        last,
        scale,
    } = lay(town, view);
    let camera = |index: usize| -> (f64, f64) {
        let (x, y) = at[index];
        let axis = |first: i32, last: i32, view: i32, centre: i32| {
            let size = last - first + 1;
            if size <= view {
                f64::from((view - size) / 2 - first)
            } else {
                f64::from((view / 2 - centre).clamp(view - 1 - last, -first))
            }
        };
        (
            axis(first.0, last.0, view.0, x),
            axis(first.1, last.1, view.1, y - 1),
        )
    };
    let to = camera(chosen);
    let start = from.map_or(to, camera);
    let t = f64::from(glide);
    let offset = (
        (start.0 + (to.0 - start.0) * t).round() as i32,
        (start.1 + (to.1 - start.1) * t).round() as i32,
    );
    let near: HashSet<usize> = town
        .roads_from(chosen)
        .into_iter()
        .map(|(other, _)| other)
        .collect();
    let on_screen = |(x, y): (i32, i32)| {
        let (x, y) = (x + offset.0, y + offset.1);
        ((0..view.0).contains(&x) && (0..view.1).contains(&y))
            .then(|| (inner.x + x as u16, inner.y + y as u16))
    };
    // The smaller the town is drawn, the smaller the miniatures, the
    // figures down to a cell each, and the shorter the names.
    let largest = match scale {
        s if s >= 0.75 => 3,
        s if s >= 0.55 => 2,
        s if s >= 0.35 => 1,
        _ => 0,
    };
    let small = (scale < 0.7).then_some(scale < 0.4);
    let room = if scale < 1.0 {
        ((f64::from(graph::PLOT.0) * scale) as i32 - 2).clamp(6, 2 * MARGIN.0)
    } else {
        NAME - 1
    };

    // Where each miniature stands, in dots on the screen, and what it is.
    let arts: Vec<(&[&str], i32, i32)> = town
        .buildings
        .iter()
        .zip(&at)
        .map(|(building, &(x, y))| {
            let (x, y) = (x + offset.0, y + offset.1);
            let art = if building.style.is_none() {
                figure_art(building, small, ui)
            } else {
                icon(building, largest, ui)
            };
            let left = if building.style.is_none() {
                2 * x + 1 - art[0].len() as i32 / 2 - i32::from(small.is_none())
            } else {
                2 * x + 1 - art[0].len() as i32 / 2
            };
            (art, left, 4 * (y + 1) - art.len() as i32)
        })
        .collect();
    let cells_of = |&(art, left, top): &(&[&str], i32, i32)| {
        let (x0, y0) = (left.div_euclid(2), top.div_euclid(4));
        let x1 = (left + art[0].len() as i32 - 1).div_euclid(2);
        let y1 = (top + art.len() as i32 - 1).div_euclid(4);
        (x0, y0, x1, y1)
    };

    // The names: the chosen one's first, then those its roads reach, then
    // the largest buildings', each where it does not run into a miniature
    // or a name already set.
    let mut taken: HashSet<(i32, i32)> = HashSet::new();
    for (building, art) in town.buildings.iter().zip(&arts) {
        if building.style.is_some() {
            let (x0, y0, x1, y1) = cells_of(art);
            taken.extend((y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))));
        }
    }
    let mut order: Vec<usize> = (0..town.buildings.len())
        .filter(|&index| index == chosen || town.buildings[index].style.is_some())
        .collect();
    order.sort_by_key(|&index| (index != chosen, !near.contains(&index), index));
    let mut labels = Vec::new();
    for index in order {
        let figure = town.buildings[index].style.is_none();
        let text = truncate(
            &names[index],
            if figure || index == chosen {
                24
            } else {
                room as usize
            },
        );
        let width = text.width() as i32;
        let (x, y) = (
            at[index].0 + offset.0 - width / 2,
            at[index].1 + 1 + offset.1,
        );
        let fits = x >= 0 && x + width <= view.0 && (0..view.1).contains(&y);
        let clear = (x - 1..=x + width).all(|x| !taken.contains(&(x, y)));
        if index == chosen || fits && clear {
            let x = x.clamp(0, (view.0 - width).max(0));
            taken.extend((x - 1..=x + width).map(|x| (x, y)));
            labels.push((index, x, y, text));
        }
    }

    // The wall round the town, with a gate in the middle of each side.
    let buf = frame.buffer_mut();
    let wall = Style::new().fg(mix(MORTAR, NAVE, 0.15));
    let gate = ((first.0 + last.0) / 2, (first.1 + last.1) / 2);
    for x in first.0..=last.0 {
        for (y, corner) in [(first.1, ("╔", "╗")), (last.1, ("╚", "╝"))] {
            let symbol = match x {
                _ if x == first.0 => corner.0,
                _ if x == last.0 => corner.1,
                _ if (x - gate.0).abs() == 2 => "╬",
                _ if (x - gate.0).abs() < 2 => " ",
                _ => "═",
            };
            if let Some(cell) = on_screen((x, y)) {
                buf[cell].set_symbol(symbol).set_style(wall);
            }
        }
    }
    for y in first.1 + 1..last.1 {
        for x in [first.0, last.0] {
            let symbol = match y {
                _ if y == gate.1 => " ",
                _ if (y - gate.1).abs() == 1 => "╬",
                _ => "║",
            };
            if let Some(cell) = on_screen((x, y)) {
                buf[cell].set_symbol(symbol).set_style(wall);
            }
        }
    }

    // The footpaths between buildings whose notes link, from door to door,
    // passing behind the buildings and their names; those from the chosen
    // building last, so they lie on top.
    let mut paths = Braille::new(inner);
    let quiet = mix(MORTAR, GRANITE, 0.3);
    let lit = mix(mix(SAND, TAWNY, 0.4), IVORY, 0.2);
    let mut roads: Vec<_> = town.roads.iter().collect();
    roads.sort_by_key(|road| road.a == chosen || road.b == chosen);
    for road in roads {
        let color = if road.a == chosen || road.b == chosen {
            lit
        } else {
            quiet
        };
        let door = |index: usize| {
            let (x, y) = at[index];
            (2 * (x + offset.0) + 1, 4 * (y + 2 + offset.1) + 1)
        };
        footpath(&mut paths, door(road.a), door(road.b), color, &taken);
    }
    paths.render(buf);

    // The buildings, and the figures between them.
    let mut canvas = Braille::new(inner);
    for (index, (building, &(art, left, top))) in town.buildings.iter().zip(&arts).enumerate() {
        let color = if index == chosen {
            mix(mix(GRANITE, IVORY, 0.8), GOLD, gilding)
        } else if near.contains(&index) {
            mix(GRANITE, IVORY, 0.75)
        } else if building.style.is_none() {
            mix(GRANITE, NAVE, 0.4)
        } else {
            mix(GRANITE, IVORY, 0.3)
        };
        for (dy, row) in art.iter().enumerate() {
            for (dx, dot) in row.bytes().enumerate() {
                if dot == b'#' {
                    canvas.dot(left + dx as i32, top + dy as i32, color);
                }
            }
        }
    }
    canvas.render(frame.buffer_mut());

    // The names, set over whatever figures stand behind them.
    let buf = frame.buffer_mut();
    for (index, x, y, text) in labels {
        let style = if index == chosen {
            Style::new().fg(GOLD).bold()
        } else if near.contains(&index) {
            Style::new().fg(mix(GRANITE, IVORY, 0.6))
        } else {
            Style::new().fg(mix(GRANITE, NAVE, 0.1))
        };
        buf.set_string(inner.x + x as u16, inner.y + y as u16, text, style);
    }

    // Where more of the town lies beyond the edges, a mark at each.
    let mark = Style::new().fg(mix(MORTAR, GRANITE, 0.4));
    let (mid_x, mid_y) = (inner.x + inner.width / 2, inner.y + inner.height / 2);
    let beyond = [
        (offset.0 + first.0 < 0, (inner.x, mid_y), "◂"),
        (offset.0 + last.0 >= view.0, (inner.right() - 1, mid_y), "▸"),
        (offset.1 + first.1 < 0, (mid_x, inner.y), "▴"),
        (
            offset.1 + last.1 >= view.1,
            (mid_x, inner.bottom() - 1),
            "▾",
        ),
    ];
    for (more, (x, y), symbol) in beyond {
        // Not over a name: neither on a letter nor on the right half of a
        // wide one.
        let open = |x: u16| {
            let here = buf[(x, y)].symbol();
            here == " " || here.chars().all(|c| ('\u{2800}'..='\u{28ff}').contains(&c))
        };
        let halved = x > inner.x && buf[(x - 1, y)].symbol().width() > 1;
        if more && open(x) && !halved {
            buf[(x, y)].set_symbol(symbol).set_style(mark);
        }
    }

    // Where the chosen miniature stands, clipped to the plan.
    let (x0, y0, x1, y1) = cells_of(&arts[chosen]);
    let (x0, y0) = (x0.clamp(0, view.0 - 1), y0.clamp(0, view.1 - 1));
    let (x1, y1) = (x1.clamp(x0, view.0 - 1), y1.clamp(y0, view.1 - 1));
    Rect::new(
        inner.x + x0 as u16,
        inner.y + y0 as u16,
        (x1 - x0 + 1) as u16,
        (y1 - y0 + 1) as u16,
    )
}

/// The chosen building's miniature grown from `from`, where it stands on
/// the plan, toward `to`, the cells its front fills close up: `t` of the
/// way there, drawn in fine lines however large it grows.
pub fn approach(
    frame: &mut Frame,
    inner: Rect,
    (building, ui): (&Building, &Ui),
    (from, to): (Rect, Rect),
    t: f32,
    color: ratatui::style::Color,
) {
    let art = icon(building, 3, ui);
    let (w, h) = (art[0].len() as f64, art.len() as f64);
    let t = f64::from(t.clamp(0.0, 1.0));
    let lerp = |a: f64, b: f64| a + (b - a) * t;
    // Each box's breadth and its middle and foot, in dots within `inner`.
    let measure = |rect: Rect| {
        let left = 2.0 * f64::from(rect.x.saturating_sub(inner.x));
        let width = 2.0 * f64::from(rect.width);
        let foot = 4.0 * f64::from(rect.bottom().saturating_sub(inner.y));
        (
            width,
            4.0 * f64::from(rect.height),
            left + width / 2.0,
            foot,
        )
    };
    let (w0, _, x0, y0) = measure(from);
    let (w1, h1, x1, y1) = measure(to);
    let (start, end) = (w0 / w, (w1 / w).min(h1 / h));
    let scale = start * (end / start).powf(t);
    let (middle, foot) = (lerp(x0, x1), lerp(y0, y1));
    let place = |x: usize, y: usize| {
        (
            (middle + (x as f64 + 0.5 - w / 2.0) * scale).round() as i32,
            (foot - (h - y as f64 - 0.5) * scale).round() as i32,
        )
    };
    let lit = |x: isize, y: isize| {
        y >= 0
            && x >= 0
            && art
                .get(y as usize)
                .is_some_and(|row| row.as_bytes().get(x as usize) == Some(&b'#'))
    };
    let mut canvas = Braille::new(inner);
    for (y, row) in art.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|&(_, dot)| dot == b'#') {
            let (sx, sy) = (x as isize, y as isize);
            let mut alone = true;
            // To the right and below, and across a corner only where no
            // dot beside already turns it.
            for (dx, dy) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
                let corner = dx != 0 && dy != 0;
                if lit(sx + dx, sy + dy) && !(corner && (lit(sx + dx, sy) || lit(sx, sy + dy))) {
                    let (nx, ny) = ((sx + dx) as usize, (sy + dy) as usize);
                    canvas.line(place(x, y), place(nx, ny), color);
                    alone = false;
                }
            }
            if alone {
                let (px, py) = place(x, y);
                canvas.dot(px, py, color);
            }
        }
    }
    canvas.render(frame.buffer_mut());
}

/// The figure a note with no links is drawn as, from the ui's street: the
/// same for the same note each time, a cell's worth of it if `small`, and
/// but a stroke if very small.
fn figure_art(building: &Building, small: Option<bool>, ui: &Ui) -> &'static [&'static str] {
    let mixed = (building.hub as u64 ^ 0x5eed).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
    let street = ui.street;
    let Some(&(full, cell)) = street.get(mixed as usize % street.len().max(1)) else {
        return &["#", "#"];
    };
    match small {
        None => full,
        Some(false) => cell,
        Some(true) => &["#", "#"],
    }
}

/// The miniature a building is drawn as on the plan, by its style and how
/// many notes it holds, no larger than the `largest` of the four sizes; a
/// figure's, as it grows into its column.
fn icon(building: &Building, largest: usize, ui: &Ui) -> &'static [&'static str] {
    let notes = building.notes.len();
    let tier = match notes {
        0..=2 => 0,
        3..=7 => 1,
        8..=16 => 2,
        _ => 3,
    }
    .min(largest);
    (ui.miniature)(building.style.map(graph_ui::kind), notes, tier)
}

/// A footpath of every other dot from dot `a` to dot `b`, leaving out the
/// cells in `covered`.
fn footpath(
    canvas: &mut Braille,
    (x0, y0): (i32, i32),
    (x1, y1): (i32, i32),
    color: ratatui::style::Color,
    covered: &HashSet<(i32, i32)>,
) {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = ((x1 - x0).signum(), (y1 - y0).signum());
    let (mut x, mut y, mut error) = (x0, y0, dx + dy);
    let mut step = 0;
    loop {
        if step % 2 == 0 && !covered.contains(&(x.div_euclid(2), y.div_euclid(4))) {
            canvas.dot(x, y, color);
        }
        if (x, y) == (x1, y1) {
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
        step += 1;
    }
}
