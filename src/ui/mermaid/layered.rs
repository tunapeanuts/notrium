//! A graph laid out in layers, as Sugiyama's method lays one out: the
//! boxes ranked along the flow, a line that passes a layer broken there by
//! a point of its own, each layer ordered to cross as few lines as it can,
//! the boxes placed as near the middle of what they link to as room
//! allows, and each line that has to step sideways given its own track
//! across the gap, so no two run together.

use std::collections::VecDeque;

use super::canvas::{Canvas, Ink, Weight, width};
use super::flowchart::{Dir, Graph, Head, Shape};
use super::{Undrawn, cut, wrap};

/// The graph drawn in at most `room` columns: its words wrapped narrower
/// until it fits, and, failing that, a graph that flows sideways turned to
/// flow down.
pub fn fit(graph: &Graph, room: usize) -> Result<Canvas, Undrawn> {
    if graph.nodes.is_empty() {
        return Err(Undrawn::Empty);
    }
    let mut dirs = vec![graph.dir];
    match graph.dir {
        Dir::Right => dirs.push(Dir::Down),
        Dir::Left => dirs.push(Dir::Up),
        _ => {}
    }
    let mut narrowest = usize::MAX;
    for dir in dirs {
        for wrap in [24, 16, 10] {
            let canvas = lay(graph, dir, wrap);
            let width = canvas.width();
            if width <= room {
                return Ok(canvas);
            }
            narrowest = narrowest.min(width);
        }
    }
    Err(Undrawn::Wide(narrowest))
}

/// A box, or a point where a long line passes a layer.
struct Item {
    node: Option<usize>,
    layer: usize,
    /// Segments from the layer before, in the order their ports run.
    ins: Vec<usize>,
    /// Segments to the layer after.
    outs: Vec<usize>,
    /// Cells across the flow and along it.
    across: i32,
    along: i32,
    /// Where each port is, across, from the item's edge.
    in_at: Vec<i32>,
    out_at: Vec<i32>,
    /// Where the item's edge is, across.
    pos: f64,
}

impl Item {
    fn new(node: Option<usize>, layer: usize) -> Self {
        Self {
            node,
            layer,
            ins: Vec::new(),
            outs: Vec::new(),
            across: 1,
            along: 0,
            in_at: Vec::new(),
            out_at: Vec::new(),
            pos: 0.0,
        }
    }
}

/// A piece of a line, from an item in one layer to one in the next.
struct Seg {
    upper: usize,
    lower: usize,
    edge: usize,
    /// Whether it starts where the line starts, and ends where it ends.
    first: bool,
    last: bool,
    out_port: usize,
    in_port: usize,
}

/// Which way a sweep over the layers looks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Back,
    On,
    Both,
}

/// Cells of a label of `width` left of the point it is centred on.
fn left(width: i32) -> i32 {
    (width - 1).max(0) / 2
}

/// Cells of a label of `width` right of the point it is centred on.
fn right(width: i32) -> i32 {
    width / 2
}

fn lay(graph: &Graph, dir: Dir, wrap_at: usize) -> Canvas {
    let vertical = dir.vertical();
    let nodes = graph.nodes.len();
    // The words in each box, and a mark in it for a line that comes back
    // to where it started.
    let mut texts: Vec<Vec<String>> = graph
        .nodes
        .iter()
        .map(|node| wrap(&node.text, wrap_at))
        .collect();
    for edge in &graph.edges {
        if edge.from == edge.to && !edge.hidden {
            texts[edge.from].push(if edge.label.is_empty() {
                "↻".to_owned()
            } else {
                cut(&format!("↻ {}", edge.label), wrap_at)
            });
        }
    }
    // Members, under a rule, are cut rather than wrapped, each on its line.
    let members: Vec<Vec<String>> = graph
        .nodes
        .iter()
        .map(|node| {
            node.members
                .iter()
                .map(|member| cut(member, wrap_at * 2))
                .collect()
        })
        .collect();
    let labels: Vec<String> = graph
        .edges
        .iter()
        .map(|edge| cut(&edge.label, wrap_at))
        .collect();
    let reversed = acyclic(graph);
    let ranks = rank(graph, &reversed);
    // The ends of a line in the order it flows, and what each end is.
    let ends = |e: usize| {
        let edge = &graph.edges[e];
        if reversed[e] {
            (edge.to, edge.from)
        } else {
            (edge.from, edge.to)
        }
    };
    let upper_head = |e: usize| {
        let edge = &graph.edges[e];
        if reversed[e] { edge.head } else { edge.tail }
    };
    let lower_head = |e: usize| {
        let edge = &graph.edges[e];
        if reversed[e] { edge.tail } else { edge.head }
    };

    let mut items: Vec<Item> = (0..nodes).map(|i| Item::new(Some(i), ranks[i])).collect();
    let mut segs: Vec<Seg> = Vec::new();
    for (e, edge) in graph.edges.iter().enumerate() {
        if edge.hidden || edge.from == edge.to {
            continue;
        }
        let (upper, lower) = ends(e);
        let mut prev = upper;
        for layer in ranks[upper] + 1..=ranks[lower] {
            let next = if layer == ranks[lower] {
                lower
            } else {
                items.push(Item::new(None, layer));
                items.len() - 1
            };
            segs.push(Seg {
                upper: prev,
                lower: next,
                edge: e,
                first: prev == upper,
                last: next == lower,
                out_port: 0,
                in_port: 0,
            });
            let s = segs.len() - 1;
            items[prev].outs.push(s);
            items[next].ins.push(s);
            prev = next;
        }
    }
    let depth = items.iter().map(|item| item.layer).max().unwrap_or(0) + 1;
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); depth];
    for (i, item) in items.iter().enumerate() {
        layers[item.layer].push(i);
    }
    let place = order(&mut layers, &items, &segs);

    // Ports, in the order of what is at the other end, so lines between
    // two items do not cross each other.
    for item in &mut items {
        item.outs
            .sort_by_key(|&s| (place[segs[s].lower], segs[s].edge));
        item.ins
            .sort_by_key(|&s| (place[segs[s].upper], segs[s].edge));
        for (port, &s) in item.outs.iter().enumerate() {
            segs[s].out_port = port;
        }
        for (port, &s) in item.ins.iter().enumerate() {
            segs[s].in_port = port;
        }
    }
    let label_of = |s: usize| -> i32 {
        if segs[s].last {
            width(&labels[segs[s].edge]) as i32
        } else {
            0
        }
    };

    // Sizes. Ports stand two cells apart; across a flow that runs down,
    // the labels on lines arriving side by side need room besides.
    for item in &mut items {
        let Some(node) = item.node else {
            item.in_at = vec![0; item.ins.len()];
            item.out_at = vec![0; item.outs.len()];
            continue;
        };
        let lines = texts[node].iter().chain(&members[node]);
        let text = lines.map(|line| width(line)).max().unwrap_or(0) as i32;
        let below = members[node].len() as i32;
        let (mut w, mut h) = (
            text + 4,
            texts[node].len() as i32 + 2 + if below > 0 { below + 1 } else { 0 },
        );
        let out_gaps = vec![2; item.outs.len().saturating_sub(1)];
        let in_gaps: Vec<i32> = if vertical {
            item.ins
                .windows(2)
                .map(|pair| right(label_of(pair[0])).max(left(label_of(pair[1]))) + 2)
                .collect()
        } else {
            vec![2; item.ins.len().saturating_sub(1)]
        };
        let span = |gaps: &[i32]| gaps.iter().sum::<i32>() + 3;
        if vertical {
            w = w.max(span(&out_gaps)).max(span(&in_gaps));
        } else {
            h = h.max(span(&out_gaps)).max(span(&in_gaps));
        }
        (item.across, item.along) = if vertical { (w, h) } else { (h, w) };
        item.out_at = ports(item.across, item.outs.len(), &out_gaps);
        item.in_at = ports(item.across, item.ins.len(), &in_gaps);
    }

    // The least distance from one item's edge to the next one's.
    let sep = |a: &Item, b: &Item| -> i32 {
        let gap = match (a.node.is_some(), b.node.is_some(), vertical) {
            (true, true, true) => 3,
            (false, false, true) => 1,
            (_, _, true) => 2,
            (false, false, false) => 0,
            (_, _, false) => 1,
        };
        let mut sep = a.across + gap;
        if vertical
            && let (Some(&a_at), Some(&b_at), Some(&a_seg), Some(&b_seg)) =
                (a.in_at.last(), b.in_at.first(), a.ins.last(), b.ins.first())
        {
            let clear = right(label_of(a_seg)).max(left(label_of(b_seg))) + 2;
            sep = sep.max(a_at - b_at + clear);
        }
        sep
    };
    let seps: Vec<Vec<i32>> = layers
        .iter()
        .map(|layer| {
            layer
                .windows(2)
                .map(|pair| sep(&items[pair[0]], &items[pair[1]]))
                .collect()
        })
        .collect();
    for (layer, seps) in layers.iter().zip(&seps) {
        let mut at = 0.0;
        for (k, &i) in layer.iter().enumerate() {
            items[i].pos = at;
            at += f64::from(seps.get(k).copied().unwrap_or(0));
        }
    }
    let schedule = [
        Look::Back,
        Look::On,
        Look::Back,
        Look::On,
        Look::Back,
        Look::On,
        Look::Both,
        Look::Both,
        Look::Back,
    ];
    for look in schedule {
        let order: Vec<usize> = if look == Look::On {
            (0..depth).rev().collect()
        } else {
            (0..depth).collect()
        };
        for k in order {
            let targets: Vec<f64> = layers[k]
                .iter()
                .map(|&i| desired(&items, &segs, i, look).unwrap_or(items[i].pos))
                .collect();
            for (&i, pos) in layers[k].iter().zip(settle(&targets, &seps[k])) {
                items[i].pos = pos;
            }
        }
    }
    // Whole cells, the least distances kept: rounding what is left after
    // the distances are taken off keeps its order.
    for (layer, seps) in layers.iter().zip(&seps) {
        let mut before = 0.0;
        for (k, &i) in layer.iter().enumerate() {
            items[i].pos = (items[i].pos - before).round() + before;
            before += f64::from(seps.get(k).copied().unwrap_or(0));
        }
    }
    let at = |i: usize| items[i].pos as i32;
    // Nothing left of the first column, labels included.
    let mut least = i32::MAX;
    for (i, item) in items.iter().enumerate() {
        least = least.min(at(i));
        if vertical {
            for (port, &s) in item.ins.iter().enumerate() {
                least = least.min(at(i) + item.in_at[port] - left(label_of(s)));
            }
        }
    }
    let shift = -least;
    let cross_out =
        |s: usize| at(segs[s].upper) + shift + items[segs[s].upper].out_at[segs[s].out_port];
    let cross_in =
        |s: usize| at(segs[s].lower) + shift + items[segs[s].lower].in_at[segs[s].in_port];

    // Along the flow: each layer as deep as its deepest box, and the gap
    // after it as deep as its tracks and labels need.
    let band: Vec<i32> = layers
        .iter()
        .map(|layer| {
            layer
                .iter()
                .map(|&i| items[i].along)
                .max()
                .unwrap_or(0)
                .max(1)
        })
        .collect();
    let mut starts = vec![0; depth];
    let mut heads = vec![0; depth];
    let mut track_counts = vec![0; depth];
    let mut label_sizes = vec![0; depth];
    let mut track = vec![None; segs.len()];
    let mut label_row = vec![0; segs.len()];
    let mut along = 0;
    for k in 0..depth {
        starts[k] = along;
        along += band[k];
        if k + 1 == depth {
            break;
        }
        let here: Vec<usize> = (0..segs.len())
            .filter(|&s| items[segs[s].upper].layer == k)
            .collect();
        let lines: Vec<(i32, i32)> = here.iter().map(|&s| (cross_out(s), cross_in(s))).collect();
        let (tracks, count) = tracks(&lines);
        for (&s, t) in here.iter().zip(tracks) {
            track[s] = t;
        }
        heads[k] = i32::from(
            here.iter()
                .any(|&s| segs[s].first && upper_head(segs[s].edge) != Head::None),
        );
        track_counts[k] = count as i32;
        let mut labelled: Vec<usize> = here.iter().copied().filter(|&s| label_of(s) > 0).collect();
        label_sizes[k] = if vertical {
            labelled.sort_by_key(|&s| cross_in(s));
            let mut ends: Vec<i32> = Vec::new();
            for &s in &labelled {
                let w = label_of(s);
                let (from, to) = (cross_in(s) - left(w), cross_in(s) + right(w));
                let row = ends
                    .iter()
                    .position(|&end| end + 1 < from)
                    .unwrap_or(ends.len());
                if row == ends.len() {
                    ends.push(to);
                } else {
                    ends[row] = to;
                }
                label_row[s] = row as i32;
            }
            ends.len() as i32
        } else {
            // A run of line either side of the words, a space between.
            labelled.iter().map(|&s| label_of(s) + 4).max().unwrap_or(0)
        };
        let least = if vertical { 1 } else { 2 };
        along += heads[k] + track_counts[k] + label_sizes[k].max(least) + 1;
    }
    let total = along;
    let map = |a: i32, c: i32| -> (i32, i32) {
        match dir {
            Dir::Down => (c, a),
            Dir::Up => (c, total - 1 - a),
            Dir::Right => (a, c),
            Dir::Left => (total - 1 - a, c),
        }
    };
    // Where an item starts and ends along the flow: a box in the middle
    // of its layer, a passing point all through it.
    let a0 = |i: usize| {
        let k = items[i].layer;
        if items[i].node.is_some() {
            starts[k] + (band[k] - items[i].along) / 2
        } else {
            starts[k]
        }
    };
    let a1 = |i: usize| {
        let k = items[i].layer;
        if items[i].node.is_some() {
            a0(i) + items[i].along - 1
        } else {
            starts[k] + band[k] - 1
        }
    };

    let mut canvas = Canvas::default();
    for (i, item) in items.iter().enumerate() {
        if item.node.is_none()
            && let Some(&s) = item.ins.first()
        {
            let c = at(i) + shift;
            let weight = graph.edges[segs[s].edge].weight;
            canvas.path(&[map(a0(i), c), map(a1(i), c)], weight, Ink::Line);
        }
    }
    for (s, seg) in segs.iter().enumerate() {
        let (ce, cn) = (cross_out(s), cross_in(s));
        let (from, to) = ((a1(seg.upper), ce), (a0(seg.lower), cn));
        let k = items[seg.upper].layer;
        let points = match track[s] {
            Some(t) => {
                let row = starts[k] + band[k] + heads[k] + t as i32;
                vec![from, (row, ce), (row, cn), to]
            }
            None => vec![from, to],
        };
        let points: Vec<(i32, i32)> = points.into_iter().map(|(a, c)| map(a, c)).collect();
        canvas.path(&points, graph.edges[seg.edge].weight, Ink::Line);
    }
    for (i, item) in items.iter().enumerate() {
        let Some(node) = item.node else { continue };
        let c = at(i) + shift;
        let (x0, y0) = map(a0(i), c);
        let (x1, y1) = map(a1(i), c + item.across - 1);
        draw_box(
            &mut canvas,
            (x0.min(x1), y0.min(y1)),
            ((x1 - x0).abs() + 1, (y1 - y0).abs() + 1),
            graph.nodes[node].shape,
            (&texts[node], &members[node]),
        );
    }
    // Where a line meets a box with no head, the border opens to it; where
    // it has one, the head stands just outside.
    let (out_side, in_side) = match dir {
        Dir::Down => (Side::Bottom, Side::Top),
        Dir::Up => (Side::Top, Side::Bottom),
        Dir::Right => (Side::Right, Side::Left),
        Dir::Left => (Side::Left, Side::Right),
    };
    for (s, seg) in segs.iter().enumerate() {
        let edge = &graph.edges[seg.edge];
        let (ce, cn) = (cross_out(s), cross_in(s));
        if let Some(node) = items[seg.upper].node {
            let (x, y) = map(a1(seg.upper), ce);
            let head = upper_head(seg.edge);
            if head == Head::None {
                canvas.put(
                    x,
                    y,
                    port(out_side, edge.weight, graph.nodes[node].shape),
                    Ink::Frame,
                );
            } else {
                let (x, y) = map(a1(seg.upper) + 1, ce);
                canvas.put(x, y, tip(head, out_side), Ink::Line);
            }
        }
        if let Some(node) = items[seg.lower].node {
            let (x, y) = map(a0(seg.lower), cn);
            let head = lower_head(seg.edge);
            if head == Head::None {
                canvas.put(
                    x,
                    y,
                    port(in_side, edge.weight, graph.nodes[node].shape),
                    Ink::Frame,
                );
            } else {
                let (x, y) = map(a0(seg.lower) - 1, cn);
                canvas.put(x, y, tip(head, in_side), Ink::Line);
            }
        }
        let w = label_of(s);
        if w == 0 {
            continue;
        }
        let k = items[seg.upper].layer;
        let gap = starts[k] + band[k] + heads[k] + track_counts[k];
        let label = &labels[seg.edge];
        if vertical {
            let (x, y) = map(gap + label_row[s], cn);
            canvas.text(x - left(w), y, label, Ink::Label);
        } else {
            let from = gap + (label_sizes[k] - (w + 2)) / 2;
            let (x0, y) = map(from, cn);
            let (x1, _) = map(from + w + 1, cn);
            canvas.text(x0.min(x1), y, &format!(" {label} "), Ink::Label);
        }
    }
    canvas
}

/// `count` ports across an item `across` cells wide, `gaps` apart, in the
/// middle of it.
fn ports(across: i32, count: usize, gaps: &[i32]) -> Vec<i32> {
    if count == 0 {
        return Vec::new();
    }
    let span: i32 = gaps.iter().sum();
    let mut at = (across - 1 - span) / 2;
    let mut out = vec![at];
    for gap in gaps {
        at += gap;
        out.push(at);
    }
    out
}

/// Lines turned so the graph has no cycle: those that go back up a path
/// the search has come down.
fn acyclic(graph: &Graph) -> Vec<bool> {
    let n = graph.nodes.len();
    let mut out: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    let mut arriving = vec![0; n];
    for (e, edge) in graph.edges.iter().enumerate() {
        if edge.from != edge.to {
            out[edge.from].push((edge.to, e));
            arriving[edge.to] += 1;
        }
    }
    let mut reversed = vec![false; graph.edges.len()];
    // 0 not met, 1 on the path, 2 done.
    let mut state = vec![0u8; n];
    // From the boxes nothing leads to, in the order written, then the rest.
    let roots = (0..n).filter(|&v| arriving[v] == 0).chain(0..n);
    for root in roots.collect::<Vec<_>>() {
        if state[root] != 0 {
            continue;
        }
        let mut path = vec![(root, 0)];
        state[root] = 1;
        while let Some(&mut (v, ref mut next)) = path.last_mut() {
            if let Some(&(w, e)) = out[v].get(*next) {
                *next += 1;
                match state[w] {
                    0 => {
                        state[w] = 1;
                        path.push((w, 0));
                    }
                    1 => reversed[e] = true,
                    _ => {}
                }
            } else {
                state[v] = 2;
                path.pop();
            }
        }
    }
    reversed
}

/// Each box's layer: one after the deepest of those that lead to it, and
/// a box nothing leads to just before the nearest of those it leads to.
fn rank(graph: &Graph, reversed: &[bool]) -> Vec<usize> {
    let n = graph.nodes.len();
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut succs: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (e, edge) in graph.edges.iter().enumerate() {
        if edge.from == edge.to {
            continue;
        }
        let (u, v) = if reversed[e] {
            (edge.to, edge.from)
        } else {
            (edge.from, edge.to)
        };
        succs[u].push(v);
        preds[v].push(u);
    }
    let mut waiting: Vec<usize> = preds.iter().map(Vec::len).collect();
    let mut ready: VecDeque<usize> = (0..n).filter(|&v| waiting[v] == 0).collect();
    let mut sorted = Vec::with_capacity(n);
    while let Some(v) = ready.pop_front() {
        sorted.push(v);
        for &w in &succs[v] {
            waiting[w] -= 1;
            if waiting[w] == 0 {
                ready.push_back(w);
            }
        }
    }
    let mut rank: Vec<usize> = vec![0; n];
    for &v in &sorted {
        for &w in &succs[v] {
            rank[w] = rank[w].max(rank[v] + 1);
        }
    }
    for &v in sorted.iter().rev() {
        if preds[v].is_empty()
            && let Some(nearest) = succs[v].iter().map(|&w| rank[w]).min()
        {
            rank[v] = nearest.saturating_sub(1);
        }
    }
    rank
}

/// Each layer ordered by where what it links to stands, sweeping down and
/// up, keeping the order that crossed fewest lines. Gives each item's place
/// in its layer.
fn order(layers: &mut [Vec<usize>], items: &[Item], segs: &[Seg]) -> Vec<usize> {
    let mut place = vec![0; items.len()];
    let mark = |layers: &[Vec<usize>], place: &mut Vec<usize>| {
        for layer in layers {
            for (p, &i) in layer.iter().enumerate() {
                place[i] = p;
            }
        }
    };
    mark(layers, &mut place);
    let mut best = layers.to_vec();
    let mut fewest = crossings(layers, items, segs, &place);
    for round in 0..12 {
        let down = round % 2 == 0;
        let sweep: Vec<usize> = if down {
            (1..layers.len()).collect()
        } else {
            (0..layers.len().saturating_sub(1)).rev().collect()
        };
        for k in sweep {
            let mut keyed: Vec<(f64, usize)> = layers[k]
                .iter()
                .map(|&i| {
                    let others: Vec<usize> = if down {
                        items[i].ins.iter().map(|&s| place[segs[s].upper]).collect()
                    } else {
                        items[i]
                            .outs
                            .iter()
                            .map(|&s| place[segs[s].lower])
                            .collect()
                    };
                    let key = if others.is_empty() {
                        place[i] as f64
                    } else {
                        others.iter().sum::<usize>() as f64 / others.len() as f64
                    };
                    (key, i)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
            layers[k] = keyed.into_iter().map(|(_, i)| i).collect();
            for (p, &i) in layers[k].iter().enumerate() {
                place[i] = p;
            }
        }
        let count = crossings(layers, items, segs, &place);
        if count < fewest {
            fewest = count;
            best = layers.to_vec();
        }
    }
    layers.clone_from_slice(&best);
    mark(layers, &mut place);
    place
}

fn crossings(layers: &[Vec<usize>], items: &[Item], segs: &[Seg], place: &[usize]) -> usize {
    let mut total = 0;
    for layer in layers {
        let pairs: Vec<(usize, usize)> = layer
            .iter()
            .flat_map(|&i| items[i].outs.iter())
            .map(|&s| (place[segs[s].upper], place[segs[s].lower]))
            .collect();
        for (a, &p) in pairs.iter().enumerate() {
            for &q in &pairs[a + 1..] {
                if (p.0 < q.0 && p.1 > q.1) || (p.0 > q.0 && p.1 < q.1) {
                    total += 1;
                }
            }
        }
    }
    total
}

/// Where item `i` would stand to meet the lines it links by, straight.
fn desired(items: &[Item], segs: &[Seg], i: usize, look: Look) -> Option<f64> {
    let item = &items[i];
    let mut sum = 0.0;
    let mut count = 0.0;
    if look != Look::On {
        for (port, &s) in item.ins.iter().enumerate() {
            let other = &items[segs[s].upper];
            sum += other.pos + f64::from(other.out_at[segs[s].out_port] - item.in_at[port]);
            count += 1.0;
        }
    }
    if look != Look::Back {
        for (port, &s) in item.outs.iter().enumerate() {
            let other = &items[segs[s].lower];
            sum += other.pos + f64::from(other.in_at[segs[s].in_port] - item.out_at[port]);
            count += 1.0;
        }
    }
    (count > 0.0).then_some(sum / count)
}

/// Places as near `targets` as they can be, in order, at least `seps`
/// apart: the least squares answer, found by pooling neighbours that would
/// overlap.
fn settle(targets: &[f64], seps: &[i32]) -> Vec<f64> {
    let mut before = Vec::with_capacity(targets.len());
    let mut total = 0.0;
    for k in 0..targets.len() {
        before.push(total);
        total += f64::from(seps.get(k).copied().unwrap_or(0));
    }
    let mut pools: Vec<(f64, usize)> = Vec::new();
    for (target, before) in targets.iter().zip(&before) {
        pools.push((target - before, 1));
        while pools.len() >= 2 {
            let (s2, c2) = pools[pools.len() - 1];
            let (s1, c1) = pools[pools.len() - 2];
            if s1 / c1 as f64 > s2 / c2 as f64 {
                pools.pop();
                *pools.last_mut().expect("two") = (s1 + s2, c1 + c2);
            } else {
                break;
            }
        }
    }
    pools
        .into_iter()
        .flat_map(|(sum, count)| std::iter::repeat_n(sum / count as f64, count))
        .zip(&before)
        .map(|(at, before)| at + before)
        .collect()
}

/// The track across a gap for each line that steps sideways, and how many
/// tracks there are. Lines that do not overlap share one. A line leaving
/// from the column another arrives at goes above it, so the two never run
/// together; and lines that step the same way take tracks so the one
/// starting further on goes higher, which keeps them from crossing.
fn tracks(lines: &[(i32, i32)]) -> (Vec<Option<usize>>, usize) {
    let before = |a: usize, b: usize| a != b && lines[a].0 == lines[b].1;
    let mut waiting: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].0 != lines[i].1)
        .collect();
    waiting.sort_by_key(|&i| {
        let (from, to) = lines[i];
        if to > from { (0, -from) } else { (1, from) }
    });
    let mut track = vec![None; lines.len()];
    let mut rows: Vec<Vec<(i32, i32)>> = Vec::new();
    while !waiting.is_empty() {
        let pick = waiting
            .iter()
            .position(|&b| !waiting.iter().any(|&a| before(a, b)))
            .unwrap_or(0);
        let i = waiting.remove(pick);
        let least = (0..lines.len())
            .filter(|&a| before(a, i))
            .filter_map(|a| track[a])
            .map(|t| t + 1)
            .max()
            .unwrap_or(0);
        let (lo, hi) = (lines[i].0.min(lines[i].1), lines[i].0.max(lines[i].1));
        let row = (least..)
            .find(|&t| {
                rows.get(t)
                    .is_none_or(|row| row.iter().all(|&(a, b)| b < lo || hi < a))
            })
            .expect("a free track");
        if rows.len() <= row {
            rows.resize(row + 1, Vec::new());
        }
        rows[row].push((lo, hi));
        track[i] = Some(row);
    }
    let count = rows.len();
    (track, count)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// A box's border where a line meets it without a head, on `side`.
fn port(side: Side, weight: Weight, shape: Shape) -> char {
    let heavy = weight == Weight::Heavy;
    match side {
        Side::Top if heavy => '┻',
        Side::Top => '┴',
        Side::Bottom if heavy => '┳',
        Side::Bottom => '┬',
        Side::Left if shape == Shape::Subroutine => '╢',
        Side::Left if heavy => '┫',
        Side::Left => '┤',
        Side::Right if shape == Shape::Subroutine => '╟',
        Side::Right if heavy => '┣',
        Side::Right => '├',
    }
}

/// The head of a line arriving at a box's `side`.
fn tip(head: Head, side: Side) -> char {
    match head {
        Head::Circle => '●',
        Head::Cross => '×',
        Head::Diamond => '◆',
        Head::Hollow => '◇',
        Head::Triangle => match side {
            Side::Top => '▽',
            Side::Bottom => '△',
            Side::Left => '▷',
            Side::Right => '◁',
        },
        _ => match side {
            Side::Top => '▼',
            Side::Bottom => '▲',
            Side::Left => '►',
            Side::Right => '◄',
        },
    }
}

/// A box of `shape` with its words in the middle, or, with members, its
/// words at the top and the members under a rule, set to the left.
fn draw_box(
    canvas: &mut Canvas,
    (x, y): (i32, i32),
    (w, h): (i32, i32),
    shape: Shape,
    (lines, members): (&[String], &[String]),
) {
    let (tl, tr, bl, br, side) = match shape {
        Shape::Rect => ('┌', '┐', '└', '┘', '│'),
        Shape::Round | Shape::Start | Shape::End => ('╭', '╮', '╰', '╯', '│'),
        Shape::Diamond => ('╱', '╲', '╲', '╱', '│'),
        Shape::Subroutine => ('╓', '╖', '╙', '╜', '║'),
    };
    let rule = "─".repeat((w - 2).max(0) as usize);
    canvas.text(x, y, &format!("{tl}{rule}{tr}"), Ink::Frame);
    canvas.text(x, y + h - 1, &format!("{bl}{rule}{br}"), Ink::Frame);
    for row in y + 1..y + h - 1 {
        canvas.put(x, row, side, Ink::Frame);
        canvas.put(x + w - 1, row, side, Ink::Frame);
        for col in x + 1..x + w - 1 {
            canvas.put(col, row, ' ', Ink::Blank);
        }
    }
    let ink = if matches!(shape, Shape::Start | Shape::End) {
        Ink::Accent
    } else {
        Ink::Text
    };
    let top = if members.is_empty() {
        y + 1 + (h - 2 - lines.len() as i32) / 2
    } else {
        y + 1
    };
    for (k, line) in lines.iter().enumerate() {
        let lw = width(line) as i32;
        canvas.text(x + 1 + (w - 2 - lw) / 2, top + k as i32, line, ink);
    }
    if !members.is_empty() {
        let rule_at = top + lines.len() as i32;
        canvas.text(x, rule_at, &format!("├{rule}┤"), Ink::Frame);
        for (k, member) in members.iter().enumerate() {
            canvas.text(x + 2, rule_at + 1 + k as i32, member, Ink::Label);
        }
    }
}
