//! The wiki links between notes, and the town the Graph screen raises from
//! them.
//!
//! Every note is one piece of architecture, chosen by how many links it has:
//! a portal for the note most linked in its group, windows for notes that
//! link onward, a statue in a niche for a note at the end of a path, and a
//! lone column for a note with no links at all. Notes joined by links stand
//! together as one building, and the shape of their links sets its style: a
//! group gathered round one hub is built Baroque, wide and symmetrical under
//! a dome; a group strung out in chains is built Gothic, tall, with a spire;
//! anything between is Romanesque. The buildings stand side by side along a
//! street, the largest first, and the lone columns stand at its end.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::vault::Vault;

/// Every resolved wiki link in the vault as `(from, to)`, without self-links.
pub fn directed_links(vault: &Vault) -> Vec<(usize, usize)> {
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

    let mut links = HashSet::new();
    for (from, note) in vault.notes.iter().enumerate() {
        for link in &note.links {
            let key = link_key(link);
            let target = index.get(&key).copied().or_else(|| {
                key.rsplit('/')
                    .next()
                    .and_then(|basename| index.get(basename).copied())
            });
            if let Some(to) = target.filter(|&to| to != from) {
                links.insert((from, to));
            }
        }
    }
    let mut links: Vec<_> = links.into_iter().collect();
    links.sort_unstable();
    links
}

/// Whether the wiki link text `link` resolves to a note in the vault.
pub fn resolves(vault: &Vault, link: &str) -> bool {
    let key = link_key(link);
    let basename = key.rsplit('/').next().unwrap_or(&key).to_string();
    vault.notes.iter().any(|note| {
        let path = link_key(&note.path.with_extension("").to_string_lossy());
        let title = link_key(&note.title);
        title == key || path == key || title == basename
    })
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

/// Cells across one bay of a building.
pub const BAY: i32 = 8;
/// Cells across one lone column.
pub const COLUMN: i32 = 5;
/// Cells of street between buildings.
pub const GAP: i32 = 4;

/// How a building is built, read from the shape of the links within it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// Gathered round one hub: wide, symmetrical, under a dome.
    Baroque,
    /// Strung out in chains: tall and stepped, with a spire.
    Gothic,
    /// Small or in between: low and plain, under a gable.
    Romanesque,
}

impl Style {
    pub fn name(self) -> &'static str {
        match self {
            Style::Baroque => "Baroque",
            Style::Gothic => "Gothic",
            Style::Romanesque => "Romanesque",
        }
    }
}

/// What a note becomes, by how many links it has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ornament {
    /// The most linked note of its building.
    Portal,
    /// Three links or more.
    GreatWindow,
    /// Two links.
    Window,
    /// One link: the end of a path.
    Statue,
    /// No links.
    Column,
}

impl Ornament {
    pub fn name(self) -> &'static str {
        match self {
            Ornament::Portal => "Portal",
            Ornament::GreatWindow => "Great window",
            Ornament::Window => "Window",
            Ornament::Statue => "Statue",
            Ornament::Column => "Column",
        }
    }
}

pub struct Building {
    /// `None` for the row of lone columns.
    pub style: Option<Style>,
    /// Cells from the start of the street to its left edge.
    pub x: i32,
    /// Cells across.
    pub width: i32,
    /// Storeys of each bay, left to right; empty for the lone columns.
    pub heights: Vec<usize>,
    /// The notes in it.
    pub notes: Vec<usize>,
    /// Its most linked note, which names it.
    pub hub: usize,
}

/// Where a note stands: its building, the bay (or column) across it, the
/// storey up it, and what it is there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub building: usize,
    pub bay: usize,
    pub storey: usize,
    pub ornament: Ornament,
}

pub struct Town {
    pub buildings: Vec<Building>,
    /// By note index.
    pub places: Vec<Place>,
    /// Cells across the whole street.
    pub width: i32,
}

impl Town {
    /// Raises the town for `notes` notes joined by `links`, no building more
    /// than `storeys` high.
    pub fn build(notes: usize, links: &[(usize, usize)], storeys: usize) -> Self {
        let storeys = storeys.max(1);
        let mut neighbours: Vec<Vec<usize>> = vec![Vec::new(); notes];
        for &(from, to) in links {
            if from < notes && to < notes && from != to && !neighbours[from].contains(&to) {
                neighbours[from].push(to);
                neighbours[to].push(from);
            }
        }
        let degree = |note: usize| neighbours[note].len();

        // Groups of linked notes, each listed from its hub outward.
        let mut seen = vec![false; notes];
        let mut groups: Vec<(Vec<usize>, usize)> = Vec::new();
        let mut alone = Vec::new();
        for start in 0..notes {
            if seen[start] {
                continue;
            }
            let mut members = vec![start];
            seen[start] = true;
            let mut at = 0;
            while at < members.len() {
                for &next in &neighbours[members[at]] {
                    if !seen[next] {
                        seen[next] = true;
                        members.push(next);
                    }
                }
                at += 1;
            }
            if members.len() == 1 {
                alone.push(start);
                continue;
            }
            // The hub is the best linked note, and of those the one nearest
            // the middle of the group.
            let most = members.iter().map(|&note| degree(note)).max().unwrap_or(0);
            let (order, reach) = members
                .iter()
                .copied()
                .filter(|&note| degree(note) == most)
                .take(32)
                .map(|hub| outward(&neighbours, hub))
                .min_by_key(|(order, reach)| (*reach, order[0]))
                .expect("a group has a best linked note");
            groups.push((order, reach));
        }
        groups.sort_by_key(|(order, _)| (std::cmp::Reverse(order.len()), order[0]));

        let mut buildings = Vec::new();
        let mut places = vec![
            Place {
                building: 0,
                bay: 0,
                storey: 0,
                ornament: Ornament::Column,
            };
            notes
        ];
        let mut x = 0;
        for (order, reach) in groups {
            let hub = order[0];
            let spokes = degree(hub);
            let style = if spokes >= 3 && 2 * reach <= spokes {
                Style::Baroque
            } else if reach >= 2 && reach >= spokes {
                Style::Gothic
            } else {
                Style::Romanesque
            };
            let heights = shape(style, order.len(), storeys);
            let at = buildings.len();
            for (&note, (bay, storey)) in order.iter().zip(slots(style, &heights)) {
                places[note] = Place {
                    building: at,
                    bay,
                    storey,
                    ornament: match degree(note) {
                        _ if note == hub => Ornament::Portal,
                        0 => Ornament::Column,
                        1 => Ornament::Statue,
                        2 => Ornament::Window,
                        _ => Ornament::GreatWindow,
                    },
                };
            }
            let width = heights.len() as i32 * BAY;
            buildings.push(Building {
                style: Some(style),
                x,
                width,
                heights,
                notes: order,
                hub,
            });
            x += width + GAP;
        }
        if !alone.is_empty() {
            let at = buildings.len();
            for (i, &note) in alone.iter().enumerate() {
                places[note] = Place {
                    building: at,
                    bay: i,
                    storey: 0,
                    ornament: Ornament::Column,
                };
            }
            let width = alone.len() as i32 * COLUMN;
            buildings.push(Building {
                style: None,
                x,
                width,
                heights: Vec::new(),
                hub: alone[0],
                notes: alone,
            });
            x += width + GAP;
        }
        Self {
            buildings,
            places,
            width: (x - GAP).max(0),
        }
    }

    /// The cell across the street at the middle of a note's piece, and its
    /// storey.
    pub fn spot(&self, note: usize) -> (i32, usize) {
        let place = self.places[note];
        let building = &self.buildings[place.building];
        let across = if building.style.is_some() {
            BAY
        } else {
            COLUMN
        };
        (
            building.x + place.bay as i32 * across + across / 2,
            place.storey,
        )
    }

    /// The note beside `from` in a direction: `across` −1 or 1 for left and
    /// right, `up` −1 or 1 for down and up. `None` at the edge.
    pub fn step(&self, from: usize, across: i32, up: i32) -> Option<usize> {
        let (x0, s0) = self.spot(from);
        (0..self.places.len())
            .filter(|&note| note != from)
            .filter_map(|note| {
                let (x, s) = self.spot(note);
                let (dx, ds) = (x - x0, s as i32 - s0 as i32);
                let ahead = if across != 0 {
                    dx * across > 0
                } else {
                    ds * up > 0 && dx.abs() <= BAY
                };
                ahead.then_some((dx.abs() + 3 * BAY * ds.abs() / 2, note))
            })
            .min()
            .map(|(_, note)| note)
    }

    /// Notes along the street, left to right and then upward.
    pub fn along(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.places.len()).collect();
        order.sort_by_key(|&note| {
            let (x, s) = self.spot(note);
            (x, s)
        });
        order
    }
}

/// A group's notes outward from `hub`, the better linked first at each step,
/// so the notes nearest the hub in links stand nearest its portal; and how
/// many links away the farthest is.
fn outward(neighbours: &[Vec<usize>], hub: usize) -> (Vec<usize>, usize) {
    let mut order = vec![hub];
    let mut depth = HashMap::from([(hub, 0)]);
    let mut queue = VecDeque::from([hub]);
    while let Some(note) = queue.pop_front() {
        let mut next: Vec<usize> = neighbours[note]
            .iter()
            .copied()
            .filter(|n| !depth.contains_key(n))
            .collect();
        next.sort_by_key(|&n| (std::cmp::Reverse(neighbours[n].len()), n));
        for n in next {
            depth.insert(n, depth[&note] + 1);
            order.push(n);
            queue.push_back(n);
        }
    }
    let reach = depth.values().copied().max().unwrap_or(0);
    (order, reach)
}

/// Storeys of each bay of a building of `notes` notes, at most `storeys`.
fn shape(style: Style, notes: usize, storeys: usize) -> Vec<usize> {
    let n = notes as f64;
    match style {
        // A tower in the middle and lower bays stepping down either side,
        // no lower than half its height.
        Style::Gothic => {
            let top = ((2.0 * n).sqrt().ceil() as usize).max(2).min(storeys);
            let floor = top.div_ceil(2);
            let mut half: usize = 0;
            loop {
                let heights: Vec<usize> = (0..=2 * half)
                    .map(|bay| top.saturating_sub(bay.abs_diff(half)).max(floor))
                    .collect();
                if heights.iter().sum::<usize>() >= notes {
                    return heights;
                }
                half += 1;
            }
        }
        // Long and even, the middle bay a storey higher under its dome
        // where there is room.
        Style::Baroque | Style::Romanesque => {
            let rows = if style == Style::Baroque {
                (n / 3.0).sqrt().ceil()
            } else {
                (n / 2.0).sqrt().round()
            };
            let rows = (rows as usize).clamp(1, storeys);
            let raised = style == Style::Baroque && rows < storeys;
            let mut bays = (notes.saturating_sub(usize::from(raised)))
                .div_ceil(rows)
                .max(3);
            if bays % 2 == 0 {
                bays += 1;
            }
            (0..bays)
                .map(|bay| rows + usize::from(raised && bay == bays / 2))
                .collect()
        }
    }
}

/// The order a building's places are given out, its hub first: up the
/// middle and then outward for a Gothic tower or a Baroque centre, along the
/// ground floor and then upward for a Romanesque front. Bays either side of
/// the middle take turns, so the front stays balanced.
fn slots(style: Style, heights: &[usize]) -> Vec<(usize, usize)> {
    let middle = heights.len() / 2;
    let mut slots: Vec<(usize, usize)> = heights
        .iter()
        .enumerate()
        .flat_map(|(bay, &height)| (0..height).map(move |storey| (bay, storey)))
        .collect();
    slots.sort_by_key(|&(bay, storey)| {
        let off = bay.abs_diff(middle);
        let side = bay > middle;
        match style {
            Style::Gothic => (off, storey, side),
            Style::Baroque if off == 0 => (0, storey, side),
            Style::Baroque | Style::Romanesque => (storey + 1, off, side),
        }
    });
    slots
}

#[cfg(test)]
mod tests {
    use super::{Ornament, Style, Town, directed_links, link_key};
    use crate::vault::Vault;
    use std::path::PathBuf;

    #[test]
    fn wiki_links_resolve_aliases_headings_and_extensions() {
        assert_eq!(
            link_key("  Research/Consensus.md#Definition|See here  "),
            "research/consensus"
        );
        assert_eq!(link_key("日本語ノート|表示名"), "日本語ノート");
    }

    #[test]
    fn links_join_distinct_notes_once() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
        let vault = Vault::open(root).unwrap();
        let links = directed_links(&vault);
        let cloisters = vault
            .notes
            .iter()
            .position(|note| note.title == "Cloisters")
            .unwrap();
        assert!(links.iter().any(|&(_, to)| to == cloisters));
        assert!(links.iter().all(|&(from, to)| from != to));
        let mut unique = links.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), links.len());
    }

    #[test]
    fn hubs_build_baroque_and_chains_build_gothic() {
        // A star: one note linked to four others.
        let star = Town::build(5, &[(0, 1), (0, 2), (0, 3), (0, 4)], 4);
        assert_eq!(star.buildings[0].style, Some(Style::Baroque));
        assert_eq!(star.places[0].ornament, Ornament::Portal);
        assert_eq!(star.places[1].ornament, Ornament::Statue);
        // A chain of five.
        let chain = Town::build(5, &[(0, 1), (1, 2), (2, 3), (3, 4)], 4);
        let building = &chain.buildings[0];
        assert_eq!(building.style, Some(Style::Gothic));
        // Tallest in the middle, and the portal at its foot.
        let middle = building.heights.len() / 2;
        assert_eq!(
            building.heights.iter().max(),
            Some(&building.heights[middle])
        );
        let portal = chain.places[2];
        assert_eq!(
            (portal.ornament, portal.bay, portal.storey),
            (Ornament::Portal, middle, 0)
        );
        // A pair is a small Romanesque chapel; a note alone is a column.
        let pair = Town::build(3, &[(0, 1)], 4);
        assert_eq!(pair.buildings[0].style, Some(Style::Romanesque));
        assert_eq!(pair.buildings[1].style, None);
        assert_eq!(pair.places[2].ornament, Ornament::Column);
    }

    #[test]
    fn every_note_has_its_own_place_within_its_building() {
        let links: Vec<(usize, usize)> = (1..30).map(|i| (i / 3, i)).collect();
        for storeys in 1..6 {
            let town = Town::build(34, &links, storeys);
            let mut taken = std::collections::HashSet::new();
            for (note, place) in town.places.iter().enumerate() {
                let building = &town.buildings[place.building];
                assert!(building.notes.contains(&note));
                if building.style.is_some() {
                    assert!(place.storey < building.heights[place.bay]);
                    assert!(building.heights.iter().all(|&h| h <= storeys.max(2)));
                }
                assert!(taken.insert((place.building, place.bay, place.storey)));
            }
            // Fronts are symmetrical about their middle bay.
            for building in &town.buildings {
                let mut mirror = building.heights.clone();
                mirror.reverse();
                assert_eq!(mirror, building.heights);
            }
        }
    }

    #[test]
    fn steps_move_across_the_street_and_up_a_building() {
        let town = Town::build(6, &[(0, 1), (1, 2), (2, 3), (3, 4)], 4);
        let portal = 2;
        let up = town.step(portal, 0, 1).unwrap();
        assert!(town.places[up].storey > 0);
        assert_eq!(town.step(up, 0, -1), Some(portal));
        // The lone column stands to the right of the building.
        let mut at = portal;
        while let Some(next) = town.step(at, 1, 0) {
            at = next;
        }
        assert_eq!(at, 5);
        assert_eq!(town.along().last(), Some(&5));
    }
}
