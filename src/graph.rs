//! The Rose Window: a small, live view of the vault's wiki-link graph.
//!
//! The selected note sits at the centre. Linked notes get the first places on
//! the ring; remaining places show other notes from the vault. Every line is a
//! real wiki link, including links between two notes on the ring.

use std::collections::{HashMap, HashSet};
use std::f64::consts::{FRAC_PI_2, TAU};

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Alignment, Rect},
    style::{Color, Style},
    widgets::{Paragraph, Widget},
};

use crate::vault::Vault;

const NIGHT: Color = Color::Rgb(16, 16, 28);
const IVORY: Color = Color::Rgb(244, 236, 216);
const GOLD: Color = Color::Rgb(242, 198, 109);
const SAPPHIRE: Color = Color::Rgb(65, 105, 225);
const MUTED: Color = Color::Rgb(90, 93, 125);
const JEWELS: [Color; 5] = [
    Color::Rgb(230, 57, 104),
    Color::Rgb(53, 201, 154),
    Color::Rgb(167, 139, 250),
    Color::Rgb(65, 105, 225),
    Color::Rgb(242, 198, 109),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Point {
    x: i32,
    y: i32,
}

/// Draw the graph in `area`. Safe to call with an empty vault or a tiny pane.
pub fn draw(
    frame: &mut Frame,
    area: Rect,
    vault: &Vault,
    selected: usize,
    tick: u64,
    motion: bool,
) {
    frame.render_widget(
        RoseWindow {
            vault,
            selected,
            tick,
            motion,
        },
        area,
    );
}

struct RoseWindow<'a> {
    vault: &'a Vault,
    selected: usize,
    tick: u64,
    motion: bool,
}

impl Widget for RoseWindow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        buf.set_style(area, Style::default().bg(NIGHT).fg(IVORY));
        paragraph(
            "N O T R I U M   /   R O S E   W I N D O W",
            area,
            0,
            GOLD,
            buf,
        );

        let notes = &self.vault.notes;
        if notes.is_empty() {
            paragraph("✥", area, area.height / 2, GOLD, buf);
            paragraph(
                "No notes yet · press n to make the first one",
                area,
                area.height / 2 + 1,
                IVORY,
                buf,
            );
            return;
        }

        let selected = self.selected.min(notes.len() - 1);
        let (edges, adjacent) = links_for_vault(self.vault, selected);
        if area.height > 2 {
            paragraph(
                &format!("{}  ·  {} links", notes[selected].title, adjacent.len()),
                area,
                2,
                IVORY,
                buf,
            );
        }
        if area.height > 1 {
            paragraph(
                &format!(
                    "{} notes  ·  {} links   ◇  h/l select   Enter open   Esc return",
                    notes.len(),
                    edges.len()
                ),
                area,
                area.height - 1,
                MUTED,
                buf,
            );
        }

        if area.width < 32 || area.height < 10 {
            if area.height > 5 {
                paragraph("✥", area, area.height / 2, GOLD, buf);
            }
            return;
        }

        // Reserve breathing room for the title, note name, and footer.
        let centre = Point {
            x: i32::from(area.x) + i32::from(area.width) / 2,
            y: i32::from(area.y) + i32::from(area.height) / 2,
        };
        let label_width = i32::from(area.width.min(14));
        let radius_x = (i32::from(area.width) / 2 - label_width / 2 - 2).max(1);
        let radius_y = (i32::from(area.height) / 2 - 4).max(1);
        let slots = usize::from(area.width / 10)
            .min(usize::from(area.height.saturating_sub(6) / 2))
            .min(10)
            .min(notes.len().saturating_sub(1));

        let mut visible = Vec::with_capacity(slots + 1);
        visible.push(selected);
        // Real neighbours appear first. Other notes fill out the window so an
        // unlinked vault still has a useful, navigable shape.
        for index in 0..notes.len() {
            if index != selected && adjacent.contains(&index) && visible.len() <= slots {
                visible.push(index);
            }
        }
        for index in 0..notes.len() {
            if index != selected && !adjacent.contains(&index) && visible.len() <= slots {
                visible.push(index);
            }
        }

        let mut positions = HashMap::with_capacity(visible.len());
        positions.insert(selected, centre);
        let ring_order = spread_order(slots);
        for (ring_index, &note_index) in visible.iter().skip(1).enumerate() {
            let angle = -FRAC_PI_2 + TAU * ring_order[ring_index] as f64 / slots as f64;
            let point = Point {
                x: centre.x + (f64::from(radius_x) * angle.cos()).round() as i32,
                y: centre.y + (f64::from(radius_y) * angle.sin()).round() as i32,
            };
            positions.insert(note_index, point);
        }

        // Underpainting first, selected connections second, then opaque nodes.
        for &(from, to) in &edges {
            if from == selected || to == selected {
                continue;
            }
            if let (Some(&a), Some(&b)) = (positions.get(&from), positions.get(&to)) {
                line(buf, area, a, b, MUTED, false, self.tick);
            }
        }
        for &(from, to) in &edges {
            if from != selected && to != selected {
                continue;
            }
            if let (Some(&a), Some(&b)) = (positions.get(&from), positions.get(&to)) {
                line(buf, area, a, b, SAPPHIRE, self.motion, self.tick);
            }
        }

        // A quiet pointed-arch tracery around the centre recalls the window's
        // architecture without putting decoration in the writing surface.
        for (dx, dy, glyph) in [
            (-2, -1, "╱"),
            (-1, -2, "╱"),
            (0, -2, "│"),
            (1, -2, "╲"),
            (2, -1, "╲"),
            (-2, 1, "╲"),
            (-1, 2, "╲"),
            (0, 2, "│"),
            (1, 2, "╱"),
            (2, 1, "╱"),
        ] {
            cell(buf, area, centre.x + dx, centre.y + dy, glyph, MUTED);
        }
        let centre_color = if self.motion && self.tick % 16 < 4 {
            IVORY
        } else {
            GOLD
        };
        cell(buf, area, centre.x, centre.y, "✥", centre_color);
        node_label(buf, area, centre, &notes[selected].title, 24, GOLD, 3);

        for (ring_index, &note_index) in visible.iter().skip(1).enumerate() {
            let point = positions[&note_index];
            let linked = adjacent.contains(&note_index);
            let color = if linked {
                JEWELS[ring_index % JEWELS.len()]
            } else {
                MUTED
            };
            cell(
                buf,
                area,
                point.x,
                point.y,
                if linked { "◆" } else { "◇" },
                color,
            );
            node_label(
                buf,
                area,
                point,
                &notes[note_index].title,
                label_width as u16,
                color,
                1,
            );
        }
    }
}

/// Place early (usually linked) notes as far apart as possible around the ring.
fn spread_order(count: usize) -> Vec<usize> {
    if count == 0 {
        return Vec::new();
    }
    let mut order = Vec::with_capacity(count);
    order.push(0);
    while order.len() < count {
        let next = (0..count)
            .filter(|candidate| !order.contains(candidate))
            .max_by_key(|&candidate| {
                order
                    .iter()
                    .map(|&placed| {
                        let distance = candidate.abs_diff(placed);
                        distance.min(count - distance)
                    })
                    .min()
                    .unwrap_or(count)
            })
            .unwrap();
        order.push(next);
    }
    order
}

fn paragraph(text: &str, area: Rect, row: u16, color: Color, buf: &mut Buffer) {
    if row >= area.height {
        return;
    }
    Paragraph::new(text)
        .alignment(Alignment::Center)
        .style(Style::default().fg(color).bg(NIGHT))
        .render(Rect::new(area.x, area.y + row, area.width, 1), buf);
}

fn node_label(
    buf: &mut Buffer,
    area: Rect,
    point: Point,
    title: &str,
    width: u16,
    color: Color,
    offset: i32,
) {
    let y = point.y + offset;
    if y < i32::from(area.y) || y >= i32::from(area.bottom()) {
        return;
    }
    let x = (point.x - i32::from(width) / 2)
        .max(i32::from(area.x))
        .min(i32::from(area.right().saturating_sub(width)));
    let width = width.min(area.width);
    Paragraph::new(title)
        .alignment(Alignment::Center)
        .style(Style::default().fg(color).bg(NIGHT))
        .render(Rect::new(x as u16, y as u16, width, 1), buf);
}

fn cell(buf: &mut Buffer, area: Rect, x: i32, y: i32, symbol: &str, color: Color) {
    if x < i32::from(area.x)
        || y < i32::from(area.y)
        || x >= i32::from(area.right())
        || y >= i32::from(area.bottom())
    {
        return;
    }
    if let Some(cell) = buf.cell_mut((x as u16, y as u16)) {
        cell.set_symbol(symbol)
            .set_style(Style::default().fg(color).bg(NIGHT));
    }
}

fn line(
    buf: &mut Buffer,
    area: Rect,
    from: Point,
    to: Point,
    color: Color,
    motion: bool,
    tick: u64,
) {
    let dx = (to.x - from.x).abs();
    let dy = (to.y - from.y).abs();
    let sx = if from.x < to.x { 1 } else { -1 };
    let sy = if from.y < to.y { 1 } else { -1 };
    let glyph = if dx > dy * 2 {
        "─"
    } else if dy > dx * 2 {
        "│"
    } else if sx == sy {
        "╲"
    } else {
        "╱"
    };
    let mut error = dx - dy;
    let mut x = from.x;
    let mut y = from.y;
    let len = (dx.max(dy) + 1) as u64;
    let sparkle = if motion {
        tick.wrapping_div(2) % len
    } else {
        u64::MAX
    };
    let mut step = 0;
    loop {
        if step != 0 && step + 1 != len {
            cell(
                buf,
                area,
                x,
                y,
                if step == sparkle { "✦" } else { glyph },
                if step == sparkle { GOLD } else { color },
            );
        }
        if x == to.x && y == to.y {
            break;
        }
        let twice = 2 * error;
        if twice > -dy {
            error -= dy;
            x += sx;
        }
        if twice < dx {
            error += dx;
            y += sy;
        }
        step += 1;
    }
}

fn links_for_vault(vault: &Vault, selected: usize) -> (Vec<(usize, usize)>, HashSet<usize>) {
    let mut index = HashMap::new();
    for (i, note) in vault.notes.iter().enumerate() {
        index.entry(link_key(&note.title)).or_insert(i);
        let path = note
            .path
            .with_extension("")
            .to_string_lossy()
            .replace('\\', "/");
        index.entry(link_key(&path)).or_insert(i);
        if let Some(stem) = note.path.file_stem() {
            index.entry(link_key(&stem.to_string_lossy())).or_insert(i);
        }
    }

    let mut edges = HashSet::new();
    let mut adjacent = HashSet::new();
    for (from, note) in vault.notes.iter().enumerate() {
        for link in &note.links {
            let key = link_key(link);
            let target = index.get(&key).copied().or_else(|| {
                key.rsplit('/')
                    .next()
                    .and_then(|basename| index.get(basename).copied())
            });
            if let Some(to) = target.filter(|&to| to != from) {
                edges.insert((from.min(to), from.max(to)));
                if from == selected {
                    adjacent.insert(to);
                } else if to == selected {
                    adjacent.insert(from);
                }
            }
        }
    }
    let mut edges: Vec<_> = edges.into_iter().collect();
    edges.sort_unstable();
    (edges, adjacent)
}

fn link_key(link: &str) -> String {
    link.split('|')
        .next()
        .unwrap_or(link)
        .split('#')
        .next()
        .unwrap_or(link)
        .trim()
        .trim_end_matches(".md")
        .replace('\\', "/")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{link_key, spread_order};

    #[test]
    fn wiki_links_resolve_aliases_headings_and_extensions() {
        assert_eq!(
            link_key("  Research/Consensus.md#Definition|See here  "),
            "research/consensus"
        );
        assert_eq!(link_key("日本語ノート|表示名"), "日本語ノート");
    }

    #[test]
    fn early_ring_nodes_are_spaced_apart() {
        let order = spread_order(8);
        assert_eq!(order[0], 0);
        assert_eq!((order[0] as i32 - order[1] as i32).abs(), 4);
        let mut sorted = order;
        sorted.sort_unstable();
        assert_eq!(sorted, (0..8).collect::<Vec<_>>());
    }
}
