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
//! tall, with a spire; anything between is Romanesque. A note with no links
//! is no building but a figure in the streets: a townsman, a tree, a lamp.
//!
//! The buildings are scattered over a plan of the town: the largest in the
//! middle, those whose notes link set near each other with a road between
//! them. The figures stand in the open ground between the buildings, each
//! folder's together in a quarter of its own.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    f64::consts::{PI, TAU},
};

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

/// The groups of notes joined by links, each in the order it was reached.
fn components(neighbours: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut seen = vec![false; neighbours.len()];
    let mut groups = Vec::new();
    for start in 0..neighbours.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut members = vec![start];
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
        groups.push(members);
    }
    groups
}

/// The parts of `members` joined by links among themselves.
fn joined(members: &[usize], neighbours: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let inside: HashSet<usize> = members.iter().copied().collect();
    let mut seen = HashSet::new();
    let mut parts = Vec::new();
    for &start in members {
        if !seen.insert(start) {
            continue;
        }
        let mut part = vec![start];
        let mut at = 0;
        while at < part.len() {
            for &next in &neighbours[part[at]] {
                if inside.contains(&next) && seen.insert(next) {
                    part.push(next);
                }
            }
            at += 1;
        }
        parts.push(part);
    }
    parts
}

/// Parts a web of linked notes too large for one building into groups of
/// at most `ROOMS` notes that link closely. Notes move between groups while
/// that gathers more of their links within them, and then the groups are
/// grouped the same way (the Louvain method), no group growing past
/// `ROOMS`. A group of one or two left over joins the group it links into
/// most if there is room; if not, it is gathered with the others that link
/// there into an annex beside it, marked `true`.
fn part(members: &[usize], neighbours: &[Vec<usize>]) -> Vec<(Vec<usize>, bool)> {
    let local: HashMap<usize, usize> = members
        .iter()
        .enumerate()
        .map(|(index, &note)| (note, index))
        .collect();
    // The graph being grouped: each node a group from the round before, with
    // the notes and the weight of links within it.
    let mut size = vec![1; members.len()];
    let mut within = vec![0.0; members.len()];
    let mut edges: Vec<Vec<(usize, f64)>> = members
        .iter()
        .map(|&note| {
            neighbours[note]
                .iter()
                .map(|next| (local[next], 1.0))
                .collect()
        })
        .collect();
    let mut node_of: Vec<usize> = (0..members.len()).collect();
    loop {
        let community = gather(&size, &within, &edges);
        let mut number = HashMap::new();
        let renamed: Vec<usize> = community
            .iter()
            .map(|&c| {
                let next = number.len();
                *number.entry(c).or_insert(next)
            })
            .collect();
        let count = number.len();
        if count == size.len() {
            break;
        }
        let mut next_size = vec![0; count];
        let mut next_within = vec![0.0; count];
        let mut next_edges: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); count];
        for node in 0..size.len() {
            let c = renamed[node];
            next_size[c] += size[node];
            next_within[c] += within[node];
            for &(other, weight) in &edges[node] {
                let d = renamed[other];
                if d == c {
                    next_within[c] += weight / 2.0;
                } else {
                    *next_edges[c].entry(d).or_default() += weight;
                }
            }
        }
        for node in &mut node_of {
            *node = renamed[*node];
        }
        size = next_size;
        within = next_within;
        edges = next_edges
            .into_iter()
            .map(|edges| edges.into_iter().collect())
            .collect();
    }

    let mut grouped: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, &note) in members.iter().enumerate() {
        grouped.entry(node_of[index]).or_default().push(note);
    }
    let mut groups: Vec<Vec<usize>> = grouped
        .into_values()
        .flat_map(|group| joined(&group, neighbours))
        .collect();
    let mut group_of: HashMap<usize, usize> = HashMap::new();
    for (index, group) in groups.iter().enumerate() {
        for &note in group {
            group_of.insert(note, index);
        }
    }
    // Links from group `g` into each other group, the most first, the
    // larger group first among equals.
    let ties = |groups: &[Vec<usize>], group_of: &HashMap<usize, usize>, g: usize| {
        let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
        for &note in &groups[g] {
            for next in &neighbours[note] {
                let other = group_of[next];
                if other != g {
                    *counts.entry(other).or_default() += 1;
                }
            }
        }
        let mut ties: Vec<(usize, usize)> = counts.into_iter().collect();
        ties.sort_by_key(|&(other, links)| (Reverse(links), Reverse(groups[other].len()), other));
        ties
    };
    let mut small: Vec<usize> = (0..groups.len()).filter(|&g| groups[g].len() < 3).collect();
    small.sort_by_key(|&g| (groups[g].len(), g));
    let mut stranded = Vec::new();
    for g in small {
        if groups[g].is_empty() {
            continue;
        }
        let room = ties(&groups, &group_of, g)
            .into_iter()
            .find(|&(other, _)| groups[other].len() + groups[g].len() <= ROOMS);
        match room {
            Some((other, _)) => {
                let moving = std::mem::take(&mut groups[g]);
                for &note in &moving {
                    group_of.insert(note, other);
                }
                groups[other].extend(moving);
            }
            None => stranded.push(g),
        }
    }
    stranded.retain(|&g| !groups[g].is_empty() && groups[g].len() < 3);
    let stranded_set: HashSet<usize> = stranded.iter().copied().collect();
    let mut annexes: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &g in &stranded {
        let ties = ties(&groups, &group_of, g);
        let anchor = ties
            .iter()
            .find(|(other, _)| !stranded_set.contains(other))
            .or(ties.first())
            .map_or(g, |&(other, _)| other);
        annexes
            .entry(anchor)
            .or_default()
            .extend(std::mem::take(&mut groups[g]));
    }
    let mut parts: Vec<(Vec<usize>, bool)> = groups
        .into_iter()
        .filter(|group| !group.is_empty())
        .map(|group| (group, false))
        .collect();
    for notes in annexes.into_values() {
        let each = notes.len().div_ceil(notes.len().div_ceil(ROOMS));
        parts.extend(notes.chunks(each).map(|chunk| (chunk.to_vec(), true)));
    }
    parts
}

/// One round of the Louvain method over a graph of `size.len()` nodes: each
/// node, the best linked first, moves into the neighbouring group that most
/// raises the share of links falling within groups, while the group has
/// room. The group of every node, by the index of one of its nodes.
fn gather(size: &[usize], within: &[f64], edges: &[Vec<(usize, f64)>]) -> Vec<usize> {
    let count = size.len();
    let degree: Vec<f64> = (0..count)
        .map(|node| edges[node].iter().map(|&(_, w)| w).sum::<f64>() + 2.0 * within[node])
        .collect();
    let total: f64 = degree.iter().sum();
    let mut community: Vec<usize> = (0..count).collect();
    if total == 0.0 {
        return community;
    }
    let mut weight = degree.clone();
    let mut held = size.to_vec();
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by(|&a, &b| degree[b].total_cmp(&degree[a]).then(a.cmp(&b)));
    for _ in 0..32 {
        let mut moved = false;
        for &node in &order {
            let home = community[node];
            weight[home] -= degree[node];
            held[home] -= size[node];
            let mut toward: BTreeMap<usize, f64> = BTreeMap::new();
            for &(other, w) in &edges[node] {
                *toward.entry(community[other]).or_default() += w;
            }
            let gain = |c: usize, w: f64| w - degree[node] * weight[c] / total;
            let mut best = (home, gain(home, toward.get(&home).copied().unwrap_or(0.0)));
            for (&c, &w) in &toward {
                if c != home && held[c] + size[node] <= ROOMS {
                    let g = gain(c, w);
                    if g > best.1 + 1e-9 {
                        best = (c, g);
                    }
                }
            }
            community[node] = best.0;
            weight[best.0] += degree[node];
            held[best.0] += size[node];
            moved |= best.0 != home;
        }
        if !moved {
            break;
        }
    }
    community
}

/// A group's notes from its hub outward, how many links away the farthest
/// is, and how many links the hub has within the group. The hub is the note
/// with the most links within the group (then the most in all), and of
/// those the one nearest its middle.
fn from_hub(members: &[usize], neighbours: &[Vec<usize>]) -> (Vec<usize>, usize, usize) {
    let inside: HashSet<usize> = members.iter().copied().collect();
    let within = |note: usize| {
        neighbours[note]
            .iter()
            .filter(|next| inside.contains(next))
            .count()
    };
    let rank = |note: usize| (within(note), neighbours[note].len());
    let most = members
        .iter()
        .map(|&note| rank(note))
        .max()
        .unwrap_or((0, 0));
    let (order, reach) = members
        .iter()
        .copied()
        .filter(|&note| rank(note) == most)
        .take(32)
        .map(|hub| outward(neighbours, &inside, hub))
        .min_by_key(|(order, reach)| (*reach, order[0]))
        .expect("a group has a best linked note");
    (order, reach, most.0)
}

/// A group's notes outward from `hub` along links within it, the better
/// linked first at each step, so the notes nearest the hub in links stand
/// nearest its portal; and how many links away the farthest is. Notes the
/// hub does not reach (in an annex, whose notes need not link each other)
/// follow, the best linked first.
fn outward(neighbours: &[Vec<usize>], inside: &HashSet<usize>, hub: usize) -> (Vec<usize>, usize) {
    let mut order = vec![hub];
    let mut depth = HashMap::from([(hub, 0)]);
    let mut queue = VecDeque::from([hub]);
    loop {
        while let Some(note) = queue.pop_front() {
            let mut next: Vec<usize> = neighbours[note]
                .iter()
                .copied()
                .filter(|n| inside.contains(n) && !depth.contains_key(n))
                .collect();
            next.sort_by_key(|&n| (Reverse(neighbours[n].len()), n));
            for n in next {
                depth.insert(n, depth[&note] + 1);
                order.push(n);
                queue.push_back(n);
            }
        }
        let Some(rest) = inside
            .iter()
            .copied()
            .filter(|n| !depth.contains_key(n))
            .min_by_key(|&n| (Reverse(neighbours[n].len()), n))
        else {
            break;
        };
        depth.insert(rest, 0);
        order.push(rest);
        queue.push_back(rest);
    }
    let reach = depth.values().copied().max().unwrap_or(0);
    (order, reach)
}

/// Rows count for more than columns on the plan, so it spreads wide like
/// the screen it is drawn on.
const ASPECT: f64 = 1.4;

/// Plots for the first `count` buildings, by column and row. The first
/// building stands in the middle; each next is the one with the most links
/// to those already standing, set on the free plot beside them nearest the
/// buildings it links with. Buildings with no roads take the free plots
/// nearest the middle.
fn lay_out(count: usize, roads: &[Road]) -> Vec<(i32, i32)> {
    let mut ties: Vec<Vec<(usize, f64)>> = vec![Vec::new(); count];
    for road in roads.iter().filter(|road| road.b < count) {
        ties[road.a].push((road.b, road.links as f64));
        ties[road.b].push((road.a, road.links as f64));
    }
    let mut plots: Vec<Option<(i32, i32)>> = vec![None; count];
    let mut taken: HashSet<(i32, i32)> = HashSet::new();
    let mut pull: Vec<f64> = vec![0.0; count];
    for _ in 0..count {
        let next = (0..count)
            .filter(|&b| plots[b].is_none())
            .max_by(|&a, &b| pull[a].total_cmp(&pull[b]).then(b.cmp(&a)))
            .expect("a building still to place");
        let spot = if taken.is_empty() {
            (0, 0)
        } else {
            let mut free: Vec<(i32, i32)> = taken
                .iter()
                .flat_map(|&(x, y)| {
                    (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
                })
                .filter(|plot| !taken.contains(plot))
                .collect();
            free.sort_unstable_by_key(|&(x, y)| (y, x));
            free.dedup();
            let standing: Vec<((i32, i32), f64)> = ties[next]
                .iter()
                .filter_map(|&(other, w)| plots[other].map(|plot| (plot, w)))
                .collect();
            let weight: f64 = standing.iter().map(|&(_, w)| w).sum();
            let cost = |plot: (i32, i32)| {
                let middle = distance(plot, (0, 0));
                if weight > 0.0 {
                    standing
                        .iter()
                        .map(|&(other, w)| w * distance(plot, other))
                        .sum::<f64>()
                        / weight
                        + PULL * middle
                } else {
                    middle
                }
            };
            free.into_iter()
                .min_by(|&a, &b| cost(a).total_cmp(&cost(b)))
                .expect("a free plot beside a taken one")
        };
        plots[next] = Some(spot);
        taken.insert(spot);
        for &(other, w) in &ties[next] {
            pull[other] += w;
        }
    }
    let mut plots: Vec<(i32, i32)> = plots.into_iter().flatten().collect();
    settle(&mut plots, &ties);
    let left = plots.iter().map(|p| p.0).min().unwrap_or(0);
    let top = plots.iter().map(|p| p.1).min().unwrap_or(0);
    plots.iter().map(|&(x, y)| (x - left, y - top)).collect()
}

/// How strongly a linked building is drawn toward the middle of the plan,
/// against the length of its roads.
const PULL: f64 = 0.8;

/// How far apart two plots look, rows counting for more than columns.
fn distance((x0, y0): (i32, i32), (x1, y1): (i32, i32)) -> f64 {
    f64::from(x1 - x0).hypot(f64::from(y1 - y0) * ASPECT)
}

/// Improves a plan laid out one building at a time: swaps two buildings
/// standing near each other, or moves one to a free plot beside a building
/// it is tied to, while that shortens the roads (each counted by the links
/// it carries) or draws the linked buildings in toward the middle, so a ring
/// of buildings closes on itself instead of running out in a line.
fn settle(plots: &mut [(i32, i32)], ties: &[Vec<(usize, f64)>]) {
    let count = plots.len();
    let cost = |plots: &[(i32, i32)], b: usize| {
        let roads: f64 = ties[b]
            .iter()
            .map(|&(other, w)| w * distance(plots[b], plots[other]))
            .sum();
        roads + PULL * distance(plots[b], (0, 0))
    };
    let near = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().max((a.1 - b.1).abs()) <= 3;
    for _ in 0..8 {
        let mut better = false;
        for b in 0..count {
            for c in b + 1..count {
                if !near(plots[b], plots[c]) || (ties[b].is_empty() && ties[c].is_empty()) {
                    continue;
                }
                let before = cost(plots, b) + cost(plots, c);
                plots.swap(b, c);
                if cost(plots, b) + cost(plots, c) < before - 1e-9 {
                    better = true;
                } else {
                    plots.swap(b, c);
                }
            }
            if ties[b].is_empty() {
                continue;
            }
            let taken: HashSet<(i32, i32)> = plots.iter().copied().collect();
            let mut free: Vec<(i32, i32)> = ties[b]
                .iter()
                .map(|&(other, _)| plots[other])
                .flat_map(|(x, y)| {
                    (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
                })
                .filter(|plot| !taken.contains(plot))
                .collect();
            free.sort_unstable_by_key(|&(x, y)| (y, x));
            free.dedup();
            let home = plots[b];
            let mut best = (cost(plots, b), home);
            for spot in free {
                plots[b] = spot;
                let moved = cost(plots, b);
                if moved < best.0 - 1e-9 {
                    best = (moved, spot);
                }
            }
            plots[b] = best.1;
            better |= best.1 != home;
        }
        if !better {
            break;
        }
    }
}

/// What a building or figure covers on the plan, as its left, top, right
/// and bottom cells: a building's miniature, the name beneath it and its
/// door under that; a figure's two cells.
pub fn footprint(building: &Building) -> (i32, i32, i32, i32) {
    let (x, y) = building.at;
    if building.style.is_none() {
        return (x - 1, y - 1, x, y);
    }
    let half = breadth(building.notes.len()).max(NAME) / 2;
    (x - half, y - 3, x + half, y + 2)
}

/// The cell under a building's name where its roads begin.
pub fn door(building: &Building) -> (i32, i32) {
    (building.at.0, building.at.1 + 2)
}

/// Sets the figures (the buildings from `linked` on) in the open ground
/// between the buildings, clear of them and of their roads, on a staggered
/// lattice. Each kind (each folder) has a quarter of its own round the
/// middle of the town; the quarters fill in turn, each from its own centre
/// outward, so the figures of a folder stand together.
fn stand_figures(buildings: &mut [Building], linked: usize, roads: &[Road]) {
    let figures = buildings.len() - linked;
    if figures == 0 {
        return;
    }
    let mut blocked: HashSet<(i32, i32)> = HashSet::new();
    let mut bounds: Option<((i32, i32), (i32, i32))> = None;
    for building in &buildings[..linked] {
        let (x0, y0, x1, y1) = footprint(building);
        bounds = Some(match bounds {
            None => ((x0, y0), (x1, y1)),
            Some(((l, t), (r, b))) => ((l.min(x0), t.min(y0)), (r.max(x1), b.max(y1))),
        });
        for y in y0 - 1..=y1 {
            for x in x0 - 1..=x1 + 1 {
                blocked.insert((x, y));
            }
        }
    }
    for road in roads {
        let (a, b) = (door(&buildings[road.a]), door(&buildings[road.b]));
        for (x, y) in cells_between(a, b) {
            for dx in -1..=1 {
                blocked.insert((x + dx, y));
            }
        }
    }
    let ((left, top), (right, bottom)) = bounds.unwrap_or(((0, 0), (0, 0)));
    let mut margin = 2;
    let spots = loop {
        // A figure is two cells across and two rows high, and keeps a cell
        // clear on either side of it; every spot is clear of every other,
        // since any of them may be taken.
        let mut spots = Vec::new();
        let mut stood = blocked.clone();
        for (row, y) in (top - margin..=bottom + margin).step_by(3).enumerate() {
            let shift = 3 * (row % 2) as i32;
            for x in (left - 2 * margin + shift..=right + 2 * margin).step_by(6) {
                let seed = ((x as u64) << 32) ^ (y as u64 & 0xffff_ffff);
                let (x, y) = (x + jitter(seed, 2), y + jitter(seed ^ 0xf1, 1));
                let cells = || (y - 1..=y).flat_map(move |y| (x - 2..=x + 1).map(move |x| (x, y)));
                if cells().all(|cell| !stood.contains(&cell)) {
                    stood.extend(cells());
                    spots.push((x, y));
                }
            }
        }
        if spots.len() >= figures + figures / 4 {
            break spots;
        }
        margin += 3;
    };

    let kinds = buildings[linked..]
        .iter()
        .map(|b| b.kind)
        .max()
        .unwrap_or(0)
        + 1;
    let centre = (f64::from(left + right) / 2.0, f64::from(top + bottom) / 2.0);
    let reach = (
        (f64::from(right - left) / 2.0 + f64::from(2 * margin)) * 0.55,
        (f64::from(bottom - top) / 2.0 + f64::from(margin)) * 0.55,
    );
    let nearest: Vec<Vec<usize>> = (0..kinds)
        .map(|kind| {
            let (sx, sy) = if kinds == 1 {
                centre
            } else {
                let angle = -PI / 2.0 + TAU * kind as f64 / kinds as f64;
                (
                    centre.0 + reach.0 * angle.cos(),
                    centre.1 + reach.1 * angle.sin(),
                )
            };
            let far =
                |spot: (i32, i32)| (f64::from(spot.0) - sx).hypot(2.0 * (f64::from(spot.1) - sy));
            let mut order: Vec<usize> = (0..spots.len()).collect();
            order.sort_by(|&a, &b| far(spots[a]).total_cmp(&far(spots[b])).then(a.cmp(&b)));
            order
        })
        .collect();
    let mut waiting: Vec<VecDeque<usize>> = vec![VecDeque::new(); kinds];
    for (index, building) in buildings.iter().enumerate().skip(linked) {
        waiting[building.kind].push_back(index);
    }
    let mut taken = vec![false; spots.len()];
    let mut cursor = vec![0; kinds];
    while waiting.iter().any(|queue| !queue.is_empty()) {
        for kind in 0..kinds {
            let Some(figure) = waiting[kind].pop_front() else {
                continue;
            };
            while taken[nearest[kind][cursor[kind]]] {
                cursor[kind] += 1;
            }
            let spot = nearest[kind][cursor[kind]];
            taken[spot] = true;
            buildings[figure].at = spots[spot];
        }
    }
}

/// The cells a straight line from `a` to `b` passes through.
fn cells_between((x0, y0): (i32, i32), (x1, y1): (i32, i32)) -> Vec<(i32, i32)> {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = ((x1 - x0).signum(), (y1 - y0).signum());
    let (mut x, mut y, mut error) = (x0, y0, dx + dy);
    let mut cells = vec![(x, y)];
    while (x, y) != (x1, y1) {
        let twice = 2 * error;
        if twice >= dy {
            error += dy;
            x += sx;
        }
        if twice <= dx {
            error += dx;
            y += sy;
        }
        cells.push((x, y));
    }
    cells
}

/// A number in `-span..=span` that stays the same for the same `seed`.
fn jitter(seed: u64, span: i32) -> i32 {
    if span <= 0 {
        return 0;
    }
    // SplitMix64, to scatter neighbouring seeds.
    let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z % (2 * span as u64 + 1)) as i32 - span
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
    use super::{
        Ornament, PLOT, ROOMS, Style, Town, directed_links, distance, footprint, link_key,
    };
    use crate::vault::Vault;
    use std::{collections::HashSet, path::PathBuf};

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

    /// Every note in exactly one building, in a place of its own, and no
    /// building over `ROOMS`; nothing on the plan standing on anything else,
    /// and everything within its bounds.
    fn holds_together(town: &Town, notes: usize) {
        let mut taken = HashSet::new();
        let mut ground = HashSet::new();
        let ((left, top), (right, bottom)) = town.bounds;
        for (index, building) in town.buildings.iter().enumerate() {
            let (x0, y0, x1, y1) = footprint(building);
            assert!(left <= x0 && x1 <= right && top <= y0 && y1 <= bottom);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    assert!(ground.insert((x, y)), "two things stand on {x},{y}");
                }
            }
            assert!(building.notes.len() <= ROOMS);
            for &note in &building.notes {
                assert_eq!(town.places[note].building, index);
            }
        }
        assert_eq!(
            town.buildings.iter().map(|b| b.notes.len()).sum::<usize>(),
            notes
        );
        for (note, place) in town.places.iter().enumerate() {
            let building = &town.buildings[place.building];
            assert!(building.notes.contains(&note));
            if building.style.is_some() {
                assert!(place.storey < building.heights[place.bay]);
            }
            assert!(taken.insert((place.building, place.bay, place.storey)));
        }
    }

    #[test]
    fn every_note_has_its_own_place_within_its_building() {
        let links: Vec<(usize, usize)> = (1..30).map(|i| (i / 3, i)).collect();
        for storeys in 1..6 {
            let town = Town::build(34, &links, storeys);
            holds_together(&town, 34);
            for building in town.buildings.iter().filter(|b| b.style.is_some()) {
                assert!(building.heights.iter().all(|&h| h <= storeys.max(2)));
                // Fronts are symmetrical about their middle bay.
                let mut mirror = building.heights.clone();
                mirror.reverse();
                assert_eq!(mirror, building.heights);
            }
        }
    }

    #[test]
    fn a_large_web_is_parted_where_its_links_are_thin() {
        // Two close knots of twenty notes, every note in each linked to
        // every other, and one link between the knots.
        let mut links = Vec::new();
        for knot in [0, 20] {
            for i in 0..20 {
                for j in i + 1..20 {
                    links.push((knot + i, knot + j));
                }
            }
        }
        links.push((5, 25));
        let town = Town::build(40, &links, 3);
        holds_together(&town, 40);
        assert_eq!(town.buildings.len(), 2);
        for building in &town.buildings {
            let first = building.notes[0] / 20;
            assert!(building.notes.iter().all(|&note| note / 20 == first));
        }
        assert_eq!(town.roads.len(), 1);
        assert_eq!(town.roads[0].links, 1);
    }

    #[test]
    fn a_crowded_hub_spills_into_annexes_beside_it() {
        // One index note linked to eighty others that link nowhere else.
        let links: Vec<(usize, usize)> = (1..=80).map(|i| (0, i)).collect();
        let town = Town::build(81, &links, 3);
        holds_together(&town, 81);
        let main = town.places[0].building;
        assert_eq!(town.buildings[main].notes.len(), ROOMS);
        assert_eq!(town.buildings[main].annex_of, None);
        let annexes: Vec<usize> = (0..town.buildings.len()).filter(|&b| b != main).collect();
        assert!(annexes.len() >= 2);
        for &annex in &annexes {
            assert_eq!(town.buildings[annex].annex_of, Some(main));
            assert!(
                town.roads_from(main)
                    .iter()
                    .any(|&(other, _)| other == annex)
            );
        }
    }

    #[test]
    fn notes_without_links_stand_as_figures_by_folder() {
        let quarters: Vec<Option<String>> = (0..90)
            .map(|i| match i {
                0..=2 => None,
                3..=17 => Some("Daily".to_string()),
                _ => Some("Archive".to_string()),
            })
            .collect();
        let links: Vec<(usize, usize)> = (1..12).map(|i| (0, i)).collect();
        let town = Town::build_in(&quarters, &links, 3);
        holds_together(&town, 90);
        let figures: Vec<_> = town
            .buildings
            .iter()
            .filter(|building| building.style.is_none())
            .collect();
        assert_eq!(figures.len(), 90 - 12);
        assert!(figures.iter().all(|figure| figure.notes.len() == 1));
        // A kind to a folder, the fullest folder's first.
        let kind = |name: &str| {
            figures
                .iter()
                .find(|f| f.quarter.as_deref() == Some(name))
                .unwrap()
                .kind
        };
        assert_eq!((kind("Archive"), kind("Daily")), (0, 1));
        // Each folder's figures stand nearer their own than the others'.
        let centre = |kind: usize| {
            let own: Vec<_> = figures.iter().filter(|f| f.kind == kind).collect();
            let sum = own
                .iter()
                .fold((0, 0), |(x, y), f| (x + f.at.0, y + f.at.1));
            (sum.0 / own.len() as i32, sum.1 / own.len() as i32)
        };
        let (archive, daily) = (centre(0), centre(1));
        let near = |at: (i32, i32), to: (i32, i32)| distance(at, to);
        let dailies: Vec<_> = figures.iter().filter(|f| f.kind == 1).collect();
        let closer = dailies
            .iter()
            .filter(|f| near(f.at, daily) < near(f.at, archive))
            .count();
        assert_eq!(dailies.len(), 6, "Daily 12 to 17 have no links");
        assert!(
            closer * 4 >= dailies.len() * 3,
            "{closer} of {} Daily figures by their own",
            dailies.len()
        );
    }

    #[test]
    fn linked_buildings_stand_near_each_other_on_the_plan() {
        // A ring of eight knots of five, each knot joined to the next.
        let mut links = Vec::new();
        for knot in 0..8 {
            let base = knot * 5;
            for i in 0..5 {
                for j in i + 1..5 {
                    links.push((base + i, base + j));
                }
            }
            links.push((base, (base + 5) % 40));
        }
        // And a dozen notes alone.
        let town = Town::build(52, &links, 3);
        holds_together(&town, 52);
        assert!(town.roads.len() >= 3);
        let plot = |at: (i32, i32)| (at.0 / PLOT.0, at.1 / PLOT.1);
        for road in &town.roads {
            let (a, b) = (town.buildings[road.a].at, town.buildings[road.b].at);
            assert!(
                distance(plot(a), plot(b)) < 3.0,
                "{a:?} and {b:?} stand far apart"
            );
        }
    }

    #[test]
    fn keys_move_within_a_building_and_across_the_plan() {
        let town = Town::build(6, &[(0, 1), (1, 2), (2, 3), (3, 4)], 4);
        let portal = 2;
        let up = town.step(portal, 0, 1).unwrap();
        assert!(town.places[up].storey > 0);
        assert_eq!(town.step(up, 0, -1), Some(portal));
        // Steps stay within the building: the lone note is not reached.
        let mut at = portal;
        while let Some(next) = town.step(at, 1, 0) {
            at = next;
        }
        assert_ne!(at, 5);
        assert_eq!(town.along(0).len(), 5);
        // On the plan, the figure lies one way from the building, and back
        // the other; going by buildings alone passes it by.
        let figure = town.places[5].building;
        let (dx, dy) = (
            town.buildings[figure].at.0 - town.buildings[0].at.0,
            town.buildings[figure].at.1 - town.buildings[0].at.1,
        );
        let (across, down) = if dx != 0 {
            (dx.signum(), 0)
        } else {
            (0, dy.signum())
        };
        assert_eq!(town.toward(0, across, down, false), Some(figure));
        assert_eq!(town.toward(figure, -across, -down, false), Some(0));
        assert_eq!(town.toward(0, -across, -down, false), None);
        assert_eq!(town.toward(0, across, down, true), None);
    }
}
