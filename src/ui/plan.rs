//! The Graph screen's town plan: the vault seen from above, as old town
//! plans drew a town, every building a small elevation standing where it
//! stands. Each is a miniature of the building its notes raise (spire and
//! gables for Gothic, dome and wings for Baroque, low gable and squat tower
//! for Romanesque), larger the more notes it holds, its name beneath it.
//! Where notes in two buildings link, a footpath of dots runs between their
//! doors. Notes with no links are the figures in the open ground between:
//! townsfolk mostly, and trees, lamps, stalls, benches, wells, each folder's
//! standing together, drawn faint and nameless so the buildings stand out.
//! The chosen building or figure is gilded and named; the paths from a
//! chosen building, and the buildings they reach, are lit.

use std::collections::HashSet;

use ratatui::{Frame, layout::Rect, style::Style};
use unicode_width::UnicodeWidthStr;

use super::{braille::Braille, truncate};
use crate::{
    graph::{self, Building, NAME, Style as Manner, Town},
    theme::{GOLD, GRANITE, IVORY, MORTAR, NAVE, SAND, TAWNY, mix},
};

/// Cells and rows between the town and its wall.
const WALL: (i32, i32) = (3, 1);

/// Draws the plan in `inner`, the camera on the chosen building or figure,
/// gliding over from `from` while `glide` runs to 1, and the chosen one
/// gilding as it does.
pub fn draw(
    frame: &mut Frame,
    inner: Rect,
    town: &Town,
    names: &[String],
    chosen: usize,
    from: Option<usize>,
    glide: f32,
) {
    let gilding = glide;
    let ((left, top), (right, bottom)) = town.bounds;
    let first = (left - WALL.0, top - WALL.1);
    let last = (right + WALL.0, bottom + WALL.1);
    let view = (i32::from(inner.width), i32::from(inner.height));
    let camera = |index: usize| -> (f64, f64) {
        let (x, y) = town.buildings[index].at;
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
    let mut covered = HashSet::new();
    for building in town.buildings.iter().filter(|b| b.style.is_some()) {
        let (x0, y0, x1, y1) = graph::footprint(building);
        for y in y0..y1 {
            for x in x0 + 1..x1 {
                covered.insert((x + offset.0, y + offset.1));
            }
        }
    }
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
        let dot = |(x, y): (i32, i32)| (2 * (x + offset.0) + 1, 4 * (y + offset.1) + 1);
        let (a, b) = (
            dot(graph::door(&town.buildings[road.a])),
            dot(graph::door(&town.buildings[road.b])),
        );
        footpath(&mut paths, a, b, color, &covered);
    }
    paths.render(buf);

    // The buildings, and the figures between them.
    let mut canvas = Braille::new(inner);
    for (index, building) in town.buildings.iter().enumerate() {
        let figure = building.style.is_none();
        let color = if index == chosen {
            mix(mix(GRANITE, IVORY, 0.8), GOLD, gilding)
        } else if near.contains(&index) {
            mix(GRANITE, IVORY, 0.75)
        } else if figure {
            mix(GRANITE, NAVE, 0.4)
        } else {
            mix(GRANITE, IVORY, 0.3)
        };
        let art = if figure {
            figure_art(building)
        } else {
            icon(building)
        };
        let (x, y) = building.at;
        let (x, y) = (x + offset.0, y + offset.1);
        let left = if figure {
            2 * (x - 1)
        } else {
            2 * x + 1 - art[0].len() as i32 / 2
        };
        let top = 4 * (y + 1) - art.len() as i32;
        for (dy, row) in art.iter().enumerate() {
            for (dx, dot) in row.bytes().enumerate() {
                if dot == b'#' {
                    canvas.dot(left + dx as i32, top + dy as i32, color);
                }
            }
        }
    }
    canvas.render(frame.buffer_mut());

    // Each building's name beneath it, and the chosen figure's.
    let buf = frame.buffer_mut();
    for (index, building) in town.buildings.iter().enumerate() {
        let figure = building.style.is_none();
        if figure && index != chosen {
            continue;
        }
        let style = if index == chosen {
            Style::new().fg(GOLD).bold()
        } else if near.contains(&index) {
            Style::new().fg(mix(GRANITE, IVORY, 0.6))
        } else {
            Style::new().fg(mix(GRANITE, NAVE, 0.1))
        };
        let room = if figure { 24 } else { NAME - 1 };
        let text = truncate(&names[index], room as usize);
        let width = text.width() as i32;
        let (x, y) = building.at;
        let x = x - width / 2 + offset.0;
        let y = y + 1 + offset.1;
        // A name cut off by the edge is left out rather than pushed onto
        // its neighbours, except the chosen one's.
        let fits = x >= 0 && x + width <= view.0;
        if (0..view.1).contains(&y) && (fits || index == chosen) {
            let x = x.clamp(0, (view.0 - width).max(0));
            buf.set_string(inner.x + x as u16, inner.y + y as u16, text, style);
        }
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

/// The figure a note with no links is drawn as: townsfolk mostly, and the
/// trees and furniture of a street, the same for the same note each time.
fn figure_art(building: &Building) -> &'static [&'static str] {
    const STREET: [&[&str]; 17] = [
        PERSON, PERSON, PERSON, PERSON, WALKER, WALKER, WALKER, TREE, TREE, TREE, CYPRESS, LAMP,
        STALL, BENCH, WELL, FOUNTAIN, FLAG,
    ];
    let mixed = (building.hub as u64 ^ 0x5eed).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
    STREET[mixed as usize % STREET.len()]
}

// The figures, in Braille dots: two cells across, two rows down.
const PERSON: &[&str] = &[
    ".##.", ".##.", "#..#", "####", ".##.", ".##.", "#..#", "#..#",
];
const WALKER: &[&str] = &[
    "..##", "..##", ".##.", "####", ".##.", ".##.", ".#.#", "#..#",
];
const TREE: &[&str] = &[
    ".##.", "####", "####", "####", ".##.", ".##.", ".##.", ".##.",
];
const LAMP: &[&str] = &[
    ".##.", "####", "####", ".##.", ".##.", ".##.", ".##.", "####",
];
const STALL: &[&str] = &[
    "####", "####", "#..#", "#..#", "####", "####", "#..#", "#..#",
];
const FLAG: &[&str] = &[
    "####", "###.", "##..", "#...", "#...", "#...", "#...", "#...",
];
const WELL: &[&str] = &[
    ".##.", "####", "#..#", "#..#", "####", "####", "####", "....",
];
const BENCH: &[&str] = &[
    "....", "....", "....", "####", "#..#", "####", "#..#", "#..#",
];
const FOUNTAIN: &[&str] = &[
    ".##.", "#..#", ".##.", ".##.", "####", "####", ".##.", "####",
];
const CYPRESS: &[&str] = &[
    ".##.", ".##.", "####", "####", "####", "####", ".##.", ".##.",
];

/// The miniature a building is drawn as on the plan, by its style and how
/// many notes it holds.
fn icon(building: &Building) -> &'static [&'static str] {
    let notes = building.notes.len();
    let Some(manner) = building.style else {
        return PERSON;
    };
    if notes == 1 {
        return MONUMENT;
    }
    let tier = match notes {
        0..=2 => 0,
        3..=7 => 1,
        8..=16 => 2,
        _ => 3,
    };
    match (manner, tier) {
        (Manner::Gothic, 0) => GOTHIC0,
        (Manner::Gothic, 1) => GOTHIC1,
        (Manner::Gothic, 2) => GOTHIC2,
        (Manner::Gothic, _) => GOTHIC3,
        (Manner::Baroque, 0) => BAROQUE0,
        (Manner::Baroque, 1) => BAROQUE1,
        (Manner::Baroque, 2) => BAROQUE2,
        (Manner::Baroque, _) => BAROQUE3,
        (Manner::Romanesque, 0) => ROMAN0,
        (Manner::Romanesque, 1) => ROMAN1,
        (Manner::Romanesque, 2) => ROMAN2,
        (Manner::Romanesque, _) => ROMAN3,
    }
}

// The miniatures, in Braille dots: `#` a dot, rows from the top, every one
// standing on its bottom row.

const GOTHIC3: &[&str] = &[
    ".....#..............#.....",
    ".....##.............##....",
    "....#.#.....##.....#.#....",
    "....#..#....##.....#..#...",
    "...#...#....##....#...#...",
    "...#....#...##....#....#..",
    "..#######..#..#..#######..",
    "..#.....#.#....#.#.....#..",
    "..#..#..##......##..#..#..",
    "..#..#..#........#..#..#..",
    "..#..#..#...##...#..#..#..",
    "..#.....#..#..#..#.....#..",
    "..#..#..#.#....#.#..#..#..",
    "..#..#..#.#....#.#..#..#..",
    "..#.....#.#....#.#.....#..",
    "##########################",
];

const GOTHIC2: &[&str] = &[
    "........##........",
    "........##........",
    ".......#..#.......",
    ".......#..#.......",
    ".......#..#.......",
    "......#....#......",
    "......######......",
    "......#....#......",
    ".....##.##.##.....",
    "...##.#.##.#.##...",
    ".##...#....#...##.",
    ".#....#....#....#.",
    ".#.#..#.##.#..#.#.",
    ".#.#..##..##..#.#.",
    ".#....##..##....#.",
    "##################",
];

const GOTHIC1: &[&str] = &[
    ".....##.....",
    ".....##.....",
    ".....##.....",
    "....#..#....",
    "...#....#...",
    "..#......#..",
    ".#........#.",
    ".#...##...#.",
    ".#..#..#..#.",
    ".#..#..#..#.",
    ".#..#..#..#.",
    "############",
];

const GOTHIC0: &[&str] = &[
    "...##...", "...##...", "..#..#..", "..#..#..", ".#....#.", ".#....#.", ".#....#.", "########",
];

const BAROQUE3: &[&str] = &[
    "............##............",
    "............##............",
    "............##............",
    "...........####...........",
    "..........#....#..........",
    ".........#......#.........",
    "........#........#........",
    "........#........#........",
    "#......############......#",
    "..#.#.#.#..####..#.#.#.#..",
    "###########....###########",
    "#.......#...##...#.......#",
    "#..#.#..#..#..#..#..#.#..#",
    "#..#.#..#..#..#..#..#.#..#",
    "#.......#..#..#..#.......#",
    "##########################",
];

const BAROQUE2: &[&str] = &[
    "..................",
    "........##........",
    "........##........",
    ".......####.......",
    "......#....#......",
    ".....#......#.....",
    "....#........#....",
    "....#........#....",
    "...############...",
    "....#..####..#....",
    "#...###....###...#",
    "#####........#####",
    "#...#...##...#...#",
    "#.#.#..#..#..#.#.#",
    "#.#.#..#..#..#.#.#",
    "##################",
];

const BAROQUE1: &[&str] = &[
    ".....##.....",
    "............",
    "....####....",
    "...#....#...",
    "..#......#..",
    "..#......#..",
    ".##########.",
    ".#........#.",
    ".#...##...#.",
    ".#..#..#..#.",
    ".#..#..#..#.",
    "############",
];

const BAROQUE0: &[&str] = &[
    "...##...", "..####..", "..#..#..", ".#....#.", "########", ".#....#.", ".#....#.", "########",
];

const ROMAN3: &[&str] = &[
    "..........................",
    "............##............",
    "...........#..#...........",
    "..........#....#..........",
    "..........#.##.#..........",
    "..........#.##.#..........",
    "........##########........",
    "....####..........####....",
    ".###..................###.",
    ".#......................#.",
    ".#..#..#...####...#..#..#.",
    ".#.#.##.#.#....#.#.##.#.#.",
    ".#.#.##.#.#....#.#.##.#.#.",
    ".#........#....#........#.",
    ".#........#....#........#.",
    "##########################",
];

const ROMAN2: &[&str] = &[
    "..................",
    "........##........",
    ".......#..#.......",
    "......#....#......",
    "......#.##.#......",
    "......#.##.#......",
    "......#....#......",
    ".....########.....",
    "...##........##...",
    ".##............##.",
    ".#..............#.",
    ".#..#..####..#..#.",
    ".#.#..#....#..#.#.",
    ".#.#..#....#..#.#.",
    ".#....#....#....#.",
    "##################",
];

const ROMAN1: &[&str] = &[
    ".....##.....",
    ".....##.....",
    ".....##.....",
    "...##..#....",
    "..#.....##..",
    ".#........#.",
    ".#........#.",
    ".#...##...#.",
    ".#..#..#..#.",
    ".#..#..#..#.",
    ".#..#..#..#.",
    "############",
];

const ROMAN0: &[&str] = &[
    "........", "...##...", "..#..#..", ".#....#.", ".#....#.", ".#....#.", ".#....#.", "########",
];

const MONUMENT: &[&str] = &[
    "..##..", "..##..", "..##..", "..##..", "..##..", "..##..", ".####.", "######",
];
