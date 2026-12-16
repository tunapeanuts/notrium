//! Placement of buildings, roads, and solitary figures on the town plan.

use std::{
    cmp::Ordering,
    collections::{BTreeSet, BinaryHeap, HashSet, VecDeque},
    f64::consts::{PI, TAU},
};

use super::{Building, NAME, Road, breadth};

/// Rows count for more than columns on the plan, so it spreads wide like
/// the screen it is drawn on.
const ASPECT: f64 = 1.4;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Candidate {
    pull: f64,
    index: usize,
}

impl Eq for Candidate {}

impl Ord for Candidate {
    fn cmp(&self, other: &Self) -> Ordering {
        self.pull
            .total_cmp(&other.pull)
            .then_with(|| other.index.cmp(&self.index))
    }
}

impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Plots for the first `count` buildings, by column and row. The first
/// building stands in the middle; each next is the one with the most links
/// to those already standing, set on the free plot beside them nearest the
/// buildings it links with. Buildings with no roads take the free plots
/// nearest the middle.
pub(super) fn lay_out(count: usize, roads: &[Road]) -> Vec<(i32, i32)> {
    let mut ties: Vec<Vec<(usize, f64)>> = vec![Vec::new(); count];
    for road in roads.iter().filter(|road| road.b < count) {
        ties[road.a].push((road.b, road.links as f64));
        ties[road.b].push((road.a, road.links as f64));
    }
    let mut plots: Vec<Option<(i32, i32)>> = vec![None; count];
    let mut taken: HashSet<(i32, i32)> = HashSet::new();
    let mut frontier: BTreeSet<(i32, i32)> = BTreeSet::new();
    let mut pull: Vec<f64> = vec![0.0; count];
    let mut candidates: BinaryHeap<Candidate> = (0..count)
        .map(|index| Candidate { pull: 0.0, index })
        .collect();
    for _ in 0..count {
        let next = loop {
            let candidate = candidates.pop().expect("a building still to place");
            if plots[candidate.index].is_none()
                && candidate.pull.total_cmp(&pull[candidate.index]) == Ordering::Equal
            {
                break candidate.index;
            }
        };
        let spot = if taken.is_empty() {
            (0, 0)
        } else {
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
            frontier
                .iter()
                .map(|&(y, x)| (x, y))
                .min_by(|&a, &b| cost(a).total_cmp(&cost(b)))
                .expect("a free plot beside a taken one")
        };
        plots[next] = Some(spot);
        taken.insert(spot);
        frontier.remove(&(spot.1, spot.0));
        for dy in -1..=1 {
            for dx in -1..=1 {
                let neighbour = (spot.0 + dx, spot.1 + dy);
                if !taken.contains(&neighbour) {
                    frontier.insert((neighbour.1, neighbour.0));
                }
            }
        }
        for &(other, w) in &ties[next] {
            pull[other] += w;
            if plots[other].is_none() {
                candidates.push(Candidate {
                    pull: pull[other],
                    index: other,
                });
            }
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
pub(super) fn distance((x0, y0): (i32, i32), (x1, y1): (i32, i32)) -> f64 {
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
        // Swaps preserve the occupied plots. Update this set only when a
        // building actually moves instead of rebuilding it for every one.
        let mut taken: HashSet<(i32, i32)> = plots.iter().copied().collect();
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
            if best.1 != home {
                taken.remove(&home);
                taken.insert(best.1);
            }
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
fn door(building: &Building) -> (i32, i32) {
    (building.at.0, building.at.1 + 2)
}

/// Sets the figures (the buildings from `linked` on) in the open ground
/// between the buildings, clear of them and of their roads, on a staggered
/// lattice. Each kind (each folder) has a quarter of its own round the
/// middle of the town; the quarters fill in turn, each from its own centre
/// outward, so the figures of a folder stand together.
pub(super) fn stand_figures(buildings: &mut [Building], linked: usize, roads: &[Road]) {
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
        // The candidate lattice must hold every figure plus its spare
        // places. Count it before cloning the blocked cells and visiting
        // every candidate; this skips most of the growing search for large
        // vaults while choosing the same final margin and positions.
        let capacity: usize = (top - margin..=bottom + margin)
            .step_by(3)
            .enumerate()
            .map(|(row, _)| {
                let start = left - 2 * margin + 3 * (row % 2) as i32;
                let end = right + 2 * margin;
                usize::try_from((end - start) / 6 + 1).unwrap_or(0)
            })
            .sum();
        if capacity < figures + figures / 4 {
            margin += 3;
            continue;
        }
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
pub(super) fn jitter(seed: u64, span: i32) -> i32 {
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
