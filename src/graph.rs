//! The wiki links between notes, and the town the Graph screen raises from
//! them.
//!
//! Notes that link closely stand together as one building, of at most
//! [`ROOMS`] notes. A group of linked notes that small is one building; a
//! larger web is parted where its links are thinnest, so it becomes a
//! quarter of buildings with roads between them. Every note is one piece of
//! its building, chosen by how many links it has: a portal for the note most
//! linked in its building, windows for notes that link onward, a statue in a
//! niche for a note at the end of a path. The shape of the links within a
//! building sets its style: gathered round one hub it is built Baroque, wide
//! and symmetrical under a dome; strung out in chains it is built Gothic,
//! tall, with a spire; anything between is Romanesque. These are the
//! European names: a theme may raise the same shapes in another
//! [`Architecture`]. A note with no links is no building but a figure in the
//! streets: a townsman, a tree, a lamp.
//!
//! The buildings are scattered over a plan of the town: the largest in the
//! middle, those whose notes link set near each other with a road between
//! them. The figures stand in the open ground between the buildings, each
//! folder's together in a quarter of its own.

use std::{cmp::Reverse, collections::BTreeMap};

use crate::vault::Vault;

mod links;
mod placement;
#[cfg(test)]
mod tests;
mod topology;

pub use links::LinkIndex;
#[cfg(test)]
pub use links::directed_links;
#[cfg(test)]
use links::link_key;
#[cfg(test)]
use placement::distance;
pub use placement::footprint;
use placement::{jitter, lay_out, stand_figures};
use topology::{components, from_hub, part};

/// Cells across one bay of a building.
pub const BAY: i32 = 8;
/// Cells across one lone column.
pub const COLUMN: i32 = 5;
/// The most notes one building holds, so that its front fits on a screen.
pub const ROOMS: usize = 30;
/// Cells across and rows down one plot of the town's grid; a building stands
/// somewhere within its plot, so the town does not look laid out in rows.
pub const PLOT: (i32, i32) = (26, 10);
/// Cells kept clear for a building's name beneath it.
pub const NAME: i32 = 16;

/// Cells across a building's miniature on the town plan, by how many notes
/// it holds.
pub fn breadth(notes: usize) -> i32 {
    match notes {
        0 | 1 => 3,
        2 => 4,
        3..=7 => 6,
        8..=16 => 9,
        _ => 13,
    }
}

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

/// How the town is built, as its theme chooses. The same links raise a
/// building of the same shape in either, and give each note the same
/// place in it; what the building looks like and what its parts are
/// called differ. [`Style`] and [`Ornament`] are named for the European.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Architecture {
    /// Gothic, Baroque and Romanesque, with portals, windows and statues
    /// in their niches, and lone columns.
    European,
    /// Japanese style architecture: castles, halls and houses under wide
    /// roofs with eaves that turn up at the ends, with gates, lattice
    /// windows and hanging lanterns, and lone pillars.
    Japanese,
}

impl Architecture {
    /// What a building of `style` is called.
    pub fn style(self, style: Style) -> &'static str {
        match (self, style) {
            (Self::European, _) => style.name(),
            (Self::Japanese, Style::Gothic) => "Castle",
            (Self::Japanese, Style::Baroque) => "Hall",
            (Self::Japanese, Style::Romanesque) => "House",
        }
    }

    /// What a note standing as `ornament` is called.
    pub fn ornament(self, ornament: Ornament) -> &'static str {
        match (self, ornament) {
            (Self::European, _) => ornament.name(),
            (Self::Japanese, Ornament::Portal) => "Gate",
            (Self::Japanese, Ornament::GreatWindow) => "Lattice window",
            (Self::Japanese, Ornament::Window) => "Window",
            (Self::Japanese, Ornament::Statue) => "Lantern",
            (Self::Japanese, Ornament::Column) => "Pillar",
        }
    }
}

/// A building, or (with no style) a figure: a note with no links, standing
/// alone in the streets.
pub struct Building {
    /// `None` for a figure.
    pub style: Option<Style>,
    /// Cells across its front.
    pub width: i32,
    /// Storeys of each bay, left to right; empty for a figure.
    pub heights: Vec<usize>,
    /// The notes in it, its hub first; a figure's one note.
    pub notes: Vec<usize>,
    /// Its most linked note, which names it.
    pub hub: usize,
    /// Where it stands on the town plan, in cells: the middle of its front
    /// and the row it stands on. A building's miniature rises four rows to
    /// that row, its name beneath; a figure stands in the cell left of `at`
    /// and in `at`.
    pub at: (i32, i32),
    /// For a figure, the folder its note is in (`None` for the top of the
    /// vault), and which of the vault's folders that is, the fullest first.
    pub quarter: Option<String>,
    pub kind: usize,
    /// For an annex, the building it stands beside: its notes each link into
    /// that building, which had no room left for them.
    pub annex_of: Option<usize>,
}

/// A road between two buildings, `a` before `b`, and how many links between
/// their notes it carries.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Road {
    pub a: usize,
    pub b: usize,
    pub links: usize,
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
    /// The largest first, the figures last.
    pub buildings: Vec<Building>,
    /// By note index.
    pub places: Vec<Place>,
    pub roads: Vec<Road>,
    /// The top left and bottom right cells of everything on the plan.
    pub bounds: ((i32, i32), (i32, i32)),
}

impl Town {
    /// Raises the town for the vault's notes joined by `links`, no building
    /// more than `storeys` high, the notes without links standing as
    /// figures by folder.
    pub fn raise(vault: &Vault, links: &[(usize, usize)], storeys: usize) -> Self {
        let quarters: Vec<Option<String>> =
            vault.notes.iter().map(|note| note.collection()).collect();
        Self::build_in(&quarters, links, storeys)
    }

    /// Raises the town for `notes` notes joined by `links`, no building more
    /// than `storeys` high.
    #[cfg(test)]
    pub fn build(notes: usize, links: &[(usize, usize)], storeys: usize) -> Self {
        Self::build_in(&vec![None; notes], links, storeys)
    }

    /// Raises the town for notes in the folders `quarters`, one to a note.
    fn build_in(quarters: &[Option<String>], links: &[(usize, usize)], storeys: usize) -> Self {
        let notes = quarters.len();
        let storeys = storeys.max(1);
        let mut neighbours: Vec<Vec<usize>> = vec![Vec::new(); notes];
        for &(from, to) in links {
            if from < notes && to < notes && from != to && !neighbours[from].contains(&to) {
                neighbours[from].push(to);
                neighbours[to].push(from);
            }
        }
        let degree = |note: usize| neighbours[note].len();

        // The groups of notes that make buildings, and the notes alone.
        let mut groups: Vec<(Vec<usize>, bool)> = Vec::new();
        let mut alone = Vec::new();
        for component in components(&neighbours) {
            match component.len() {
                1 => alone.push(component[0]),
                size if size <= ROOMS => groups.push((component, false)),
                _ => groups.extend(part(&component, &neighbours)),
            }
        }
        let mut groups: Vec<(Vec<usize>, usize, usize, bool)> = groups
            .into_iter()
            .map(|(members, annex)| {
                let (order, reach, spokes) = from_hub(&members, &neighbours);
                (order, reach, spokes, annex)
            })
            .collect();
        groups.sort_by_key(|(order, ..)| (Reverse(order.len()), order[0]));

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
        let mut annexes = Vec::new();
        for (order, reach, spokes, annex) in groups {
            let hub = order[0];
            let style = if spokes >= 3 && 2 * reach <= spokes {
                Style::Baroque
            } else if reach >= 2 && reach >= spokes {
                Style::Gothic
            } else {
                Style::Romanesque
            };
            let heights = shape(style, order.len(), storeys);
            let at = buildings.len();
            if annex {
                annexes.push(at);
            }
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
            buildings.push(Building {
                style: Some(style),
                width: heights.len() as i32 * BAY,
                heights,
                notes: order,
                hub,
                at: (0, 0),
                quarter: None,
                kind: 0,
                annex_of: None,
            });
        }

        // Notes without links, each a figure, grouped by folder: the fullest
        // folder's first.
        let mut folders: Vec<(&Option<String>, usize)> = Vec::new();
        for &note in &alone {
            match folders
                .iter_mut()
                .find(|(quarter, _)| **quarter == quarters[note])
            {
                Some((_, count)) => *count += 1,
                None => folders.push((&quarters[note], 1)),
            }
        }
        let mut fullest: Vec<usize> = (0..folders.len()).collect();
        fullest.sort_by_key(|&f| (Reverse(folders[f].1), f));
        let mut kind_of = vec![0; folders.len()];
        for (kind, &f) in fullest.iter().enumerate() {
            kind_of[f] = kind;
        }
        let linked = buildings.len();
        for note in alone {
            let folder = folders
                .iter()
                .position(|(quarter, _)| **quarter == quarters[note])
                .expect("every folder was counted");
            places[note] = Place {
                building: buildings.len(),
                bay: 0,
                storey: 0,
                ornament: Ornament::Column,
            };
            buildings.push(Building {
                style: None,
                width: COLUMN,
                heights: Vec::new(),
                notes: vec![note],
                hub: note,
                at: (0, 0),
                quarter: quarters[note].clone(),
                kind: kind_of[folder],
                annex_of: None,
            });
        }

        // A road wherever notes in two buildings link.
        let mut between: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for (from, near) in neighbours.iter().enumerate() {
            for &to in near.iter().filter(|&&to| from < to) {
                let (a, b) = (places[from].building, places[to].building);
                if a != b {
                    *between.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
        }
        let roads: Vec<Road> = between
            .into_iter()
            .map(|((a, b), links)| Road { a, b, links })
            .collect();
        for at in annexes {
            buildings[at].annex_of = roads
                .iter()
                .filter_map(|road| match (road.a == at, road.b == at) {
                    (true, _) => Some((road.links, Reverse(road.b))),
                    (_, true) => Some((road.links, Reverse(road.a))),
                    _ => None,
                })
                .max()
                .map(|(_, Reverse(other))| other);
        }

        // The buildings scattered over the plan, then the figures in the
        // ground left between them.
        let plots = lay_out(linked, &roads);
        for (building, plot) in buildings.iter_mut().zip(plots) {
            let breadth = breadth(building.notes.len());
            let room = ((PLOT.0 - breadth.max(NAME)) / 2 - 1).max(0);
            let grain = building.hub as u64;
            let stagger = if plot.1 % 2 != 0 { PLOT.0 / 2 } else { 0 };
            building.at = (
                plot.0 * PLOT.0 + stagger + PLOT.0 / 2 + jitter(grain, room),
                plot.1 * PLOT.1 + 5 + jitter(grain ^ 0x5eed, 2),
            );
        }
        stand_figures(&mut buildings, linked, &roads);
        let mut bounds = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
        for building in &buildings {
            let (x0, y0, x1, y1) = footprint(building);
            bounds = (
                (bounds.0.0.min(x0), bounds.0.1.min(y0)),
                (bounds.1.0.max(x1), bounds.1.1.max(y1)),
            );
        }
        if buildings.is_empty() {
            bounds = ((0, 0), (0, 0));
        }
        Self {
            buildings,
            places,
            roads,
            bounds,
        }
    }

    /// The cell across its building at the middle of a note's piece, and
    /// its storey.
    pub fn spot(&self, note: usize) -> (i32, usize) {
        let place = self.places[note];
        let across = if self.buildings[place.building].style.is_some() {
            BAY
        } else {
            COLUMN
        };
        (place.bay as i32 * across + across / 2, place.storey)
    }

    /// The note beside `from` in its building, in a direction: `across` −1
    /// or 1 for left and right, `up` −1 or 1 for down and up. `None` at the
    /// edge.
    pub fn step(&self, from: usize, across: i32, up: i32) -> Option<usize> {
        let (x0, s0) = self.spot(from);
        let building = &self.buildings[self.places[from].building];
        building
            .notes
            .iter()
            .copied()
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

    /// A building's notes left to right, and upward within each bay.
    pub fn along(&self, building: usize) -> Vec<usize> {
        let mut order = self.buildings[building].notes.clone();
        order.sort_by_key(|&note| self.spot(note));
        order
    }

    /// The building or figure nearest `from` on the plan in a direction:
    /// `across` −1 or 1 for left and right, `down` −1 or 1 for up and down;
    /// only buildings, passing figures by, if `buildings`. `None` when none
    /// lies that way.
    pub fn toward(&self, from: usize, across: i32, down: i32, buildings: bool) -> Option<usize> {
        let (x0, y0) = self.buildings[from].at;
        self.buildings
            .iter()
            .enumerate()
            .filter(|&(index, building)| index != from && (!buildings || building.style.is_some()))
            .filter_map(|(index, building)| {
                // A row is about as tall as two cells are wide.
                let (dx, dy) = (building.at.0 - x0, 2 * (building.at.1 - y0));
                let (ahead, aside) = if across != 0 {
                    (dx * across, dy)
                } else {
                    (dy * down, dx)
                };
                (ahead > 0).then_some((ahead + 2 * aside.abs(), index))
            })
            .min()
            .map(|(_, index)| index)
    }

    /// The buildings a building's roads lead to, and the links each carries,
    /// the busiest first.
    pub fn roads_from(&self, building: usize) -> Vec<(usize, usize)> {
        let mut ends: Vec<(usize, usize)> = self
            .roads
            .iter()
            .filter_map(|road| match (road.a == building, road.b == building) {
                (true, _) => Some((road.b, road.links)),
                (_, true) => Some((road.a, road.links)),
                _ => None,
            })
            .collect();
        ends.sort_by_key(|&(other, links)| (Reverse(links), other));
        ends
    }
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
