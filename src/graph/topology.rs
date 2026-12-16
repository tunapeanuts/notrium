//! Connected components and size-bounded building communities.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
};

use super::ROOMS;

/// The groups of notes joined by links, each in the order it was reached.
pub(super) fn components(neighbours: &[Vec<usize>]) -> Vec<Vec<usize>> {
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
pub(super) fn part(members: &[usize], neighbours: &[Vec<usize>]) -> Vec<(Vec<usize>, bool)> {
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
pub(super) fn from_hub(members: &[usize], neighbours: &[Vec<usize>]) -> (Vec<usize>, usize, usize) {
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
