//! Two-dimensional layout of parsed math into terminal rows.

use unicode_width::UnicodeWidthStr;

use super::{
    Class, Node, classes, delimiters, gap, has_rows, linear, linear_node, scripted, split_rows,
    subscript, superscript,
};

/// Lines of math, all as wide as each other, and the line the rest of a
/// formula lines up with.
#[derive(Clone, Debug)]
pub(super) struct Block {
    pub rows: Vec<String>,
    base: usize,
    width: usize,
}

fn width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

/// `text` padded with spaces to `width` cells: `before` of them first.
fn padded(text: &str, before: usize, total: usize) -> String {
    let after = total.saturating_sub(before + width(text));
    format!("{}{text}{}", " ".repeat(before), " ".repeat(after))
}

impl Block {
    fn text(text: &str) -> Self {
        Self {
            rows: vec![text.to_owned()],
            base: 0,
            width: width(text),
        }
    }

    fn height(&self) -> usize {
        self.rows.len()
    }

    /// Blocks side by side, lined up on their bases.
    fn beside(blocks: &[Block]) -> Self {
        let above = blocks.iter().map(|b| b.base).max().unwrap_or(0);
        let below = blocks
            .iter()
            .map(|b| b.height() - 1 - b.base)
            .max()
            .unwrap_or(0);
        let rows = (0..above + below + 1)
            .map(|r| {
                blocks
                    .iter()
                    .map(|b| {
                        (r + b.base)
                            .checked_sub(above)
                            .and_then(|i| b.rows.get(i))
                            .map_or_else(|| " ".repeat(b.width), |row| padded(row, 0, b.width))
                    })
                    .collect::<String>()
            })
            .collect();
        Self {
            rows,
            base: above,
            width: blocks.iter().map(|b| b.width).sum(),
        }
    }

    /// Blocks one above another, centred, the base taken from block `at`.
    fn stack(blocks: &[Block], at: usize) -> Self {
        let width = blocks.iter().map(|b| b.width).max().unwrap_or(0);
        let mut rows = Vec::new();
        let mut base = 0;
        for (i, block) in blocks.iter().enumerate() {
            if i == at {
                base = rows.len() + block.base;
            }
            let before = (width - block.width) / 2;
            rows.extend(block.rows.iter().map(|row| padded(row, before, width)));
        }
        Self { rows, base, width }
    }

    /// A bracket as tall as `height` rows, its base at `base`.
    fn delimiter(delimiter: &str, height: usize, base: usize) -> Self {
        if delimiter.is_empty() {
            return Self {
                rows: vec![String::new(); height],
                base,
                width: 0,
            };
        }
        if height == 1 {
            return Self::text(delimiter);
        }
        let (top, middle, bottom, centre) = match delimiter {
            "(" => ("⎛", "⎜", "⎝", None),
            ")" => ("⎞", "⎟", "⎠", None),
            "[" => ("⎡", "⎢", "⎣", None),
            "]" => ("⎤", "⎥", "⎦", None),
            "{" => ("⎧", "⎪", "⎩", Some("⎨")),
            "}" => ("⎫", "⎪", "⎭", Some("⎬")),
            "⌈" => ("⎡", "⎢", "⎢", None),
            "⌉" => ("⎤", "⎥", "⎥", None),
            "⌊" => ("⎢", "⎢", "⎣", None),
            "⌋" => ("⎥", "⎥", "⎦", None),
            "⟨" => ("╱", "⟨", "╲", None),
            "⟩" => ("╲", "⟩", "╱", None),
            "|" | "∣" => ("│", "│", "│", None),
            other => (other, other, other, None),
        };
        let rows = (0..height)
            .map(|r| {
                if r == 0 {
                    top
                } else if r == height - 1 {
                    bottom
                } else if let Some(centre) = centre
                    && r == height / 2
                {
                    centre
                } else if delimiter == "⟨" || delimiter == "⟩" {
                    if r < height / 2 { top } else { bottom }
                } else {
                    middle
                }
            })
            .map(str::to_owned)
            .collect();
        Self {
            rows,
            base,
            width: width(delimiter).max(1),
        }
    }

    /// The block between brackets that grow to its height.
    fn fenced(self, open: &str, close: &str) -> Self {
        let (height, base) = (self.height(), self.base);
        Self::beside(&[
            Self::delimiter(open, height, base),
            self,
            Self::delimiter(close, height, base),
        ])
    }
}

/// Math laid out in rows. `tight` leaves out the spaces round operators,
/// for scripts and limits.
pub(super) fn layout(nodes: &[Node], tight: bool) -> Block {
    if has_rows(nodes) {
        let rows = split_rows(nodes);
        let aligned = rows.iter().any(|row| row.len() > 1);
        return grid(if aligned { "aligned" } else { "gather" }, &rows);
    }
    let classes = classes(nodes);
    let mut laid: Vec<Block> = nodes.iter().map(|node| layout_node(node, tight)).collect();
    // An integral sign grows to the height of what it integrates: what
    // follows it up to the next relation or integral.
    if !tight {
        for (i, node) in nodes.iter().enumerate() {
            if classes[i] != Class::Int {
                continue;
            }
            let end = (i + 1..nodes.len())
                .find(|&j| matches!(classes[j], Class::Rel | Class::Int))
                .unwrap_or(nodes.len());
            let integrand = &laid[i + 1..end];
            let above = integrand.iter().map(|b| b.base).max().unwrap_or(0);
            let below = integrand
                .iter()
                .map(|b| b.height() - 1 - b.base)
                .max()
                .unwrap_or(0);
            if let Some(tall) = integral(node, above, below) {
                laid[i] = tall;
            }
        }
    }
    let mut blocks = Vec::new();
    let mut last: Option<Class> = None;
    for (block, &class) in laid.into_iter().zip(&classes) {
        if block.width == 0 && block.height() == 1 {
            continue;
        }
        if let Some(last) = last
            && !tight
            && gap(last, class)
        {
            blocks.push(Block::text(" "));
        }
        blocks.push(block);
        last = Some(class);
    }
    if blocks.is_empty() {
        return Block::text("");
    }
    Block::beside(&blocks)
}

fn layout_node(node: &Node, tight: bool) -> Block {
    match node {
        Node::Atom(text, _) => Block::text(text),
        Node::Group(inner) => layout(inner, tight),
        Node::Frac(over, under) => {
            let (over, under) = (layout(over, tight), layout(under, tight));
            let rule = Block::text(&"─".repeat(over.width.max(under.width) + 2));
            Block::stack(&[over, rule, under], 1)
        }
        Node::Binom(n, k) => {
            Block::stack(&[layout(n, tight), Block::text(""), layout(k, tight)], 1).fenced("(", ")")
        }
        Node::Sqrt(index, inner) => radical(index.as_deref(), layout(inner, tight)),
        Node::Scripts(base, sub, sup) => {
            let limits = matches!(base.class(), Class::Op | Class::Lim);
            let base_block = layout_node(base, tight);
            if limits {
                let mut parts = Vec::new();
                if let Some(sup) = sup {
                    parts.push(layout(sup, true));
                }
                let at = parts.len();
                parts.push(base_block);
                if let Some(sub) = sub {
                    parts.push(layout(sub, true));
                }
                return Block::stack(&parts, at);
            }
            // Scripts Unicode can write stay on the line.
            let flat_sub = sub.as_ref().map(|sub| scripted(sub, subscript));
            let flat_sup = sup.as_ref().map(|sup| scripted(sup, superscript));
            if base_block.height() == 1
                && flat_sub.as_ref().is_none_or(Option::is_some)
                && flat_sup.as_ref().is_none_or(Option::is_some)
            {
                let text = format!(
                    "{}{}{}",
                    base_block.rows[0],
                    flat_sub.flatten().unwrap_or_default(),
                    flat_sup.flatten().unwrap_or_default()
                );
                return Block::text(&text);
            }
            // Others are raised and lowered beside the base: the
            // superscript ending just above the base line, the subscript
            // starting just below it.
            let sup = sup.as_ref().map(|sup| layout(sup, true));
            let sub = sub.as_ref().map(|sub| layout(sub, true));
            let width = sup
                .iter()
                .chain(sub.iter())
                .map(|b| b.width)
                .max()
                .unwrap_or(0);
            let above = sup.as_ref().map_or(0, Block::height);
            let mut rows = Vec::new();
            if let Some(sup) = &sup {
                rows.extend(sup.rows.iter().map(|row| padded(row, 0, width)));
            }
            rows.push(" ".repeat(width));
            if let Some(sub) = &sub {
                rows.extend(sub.rows.iter().map(|row| padded(row, 0, width)));
            }
            let column = Block {
                rows,
                base: above,
                width,
            };
            Block::beside(&[base_block, column])
        }
        Node::Fenced(open, inner, close) => layout(inner, tight).fenced(open, close),
        Node::Grid(env, rows) => grid(env, rows),
        Node::Over(over, base) => Block::stack(&[layout(over, true), layout(base, tight)], 1),
        Node::Under(under, base) => Block::stack(&[layout(base, tight), layout(under, true)], 0),
        Node::Boxed(inner) => {
            let inner = layout(inner, tight);
            let mut rows = vec![format!("┌{}┐", "─".repeat(inner.width + 2))];
            rows.extend(
                inner
                    .rows
                    .iter()
                    .map(|row| format!("│ {} │", padded(row, 0, inner.width))),
            );
            rows.push(format!("└{}┘", "─".repeat(inner.width + 2)));
            Block {
                rows,
                base: inner.base + 1,
                width: inner.width + 4,
            }
        }
        Node::Accent(..) => Block::text(&linear_node(node)),
        Node::Newline | Node::Amp => Block::text(""),
    }
}

/// A root: the radical drawn up from a hook to a bar over the whole of
/// what it holds, the index above the hook. A root of one character needs
/// no bar.
fn radical(index: Option<&[Node]>, inner: Block) -> Block {
    // The index is raised a row already, so it keeps its own size.
    let index = match index.map(|index| linear(index, true)) {
        Some(index) if index != "2" => index,
        _ => String::new(),
    };
    let h = inner.height();
    if index.is_empty() && h == 1 && inner.width == 1 {
        return Block::text(&format!("√{}", inner.rows[0]));
    }
    // The radical climbs one column for each row it rises, from the hook
    // on the bottom row to the bar on the row above the top.
    let lead = width(&index).saturating_sub(h);
    let bar = lead + h + 1;
    let total = bar + 1 + inner.width;
    let mut rows = vec![padded(&"_".repeat(inner.width + 1), bar, total)];
    for (r, row) in inner.rows.iter().enumerate() {
        let r = r + 1;
        let stroke = if r == h {
            format!("{}╲╱", " ".repeat(lead))
        } else {
            format!("{}╱", " ".repeat(lead + 1 + h - r))
        };
        rows.push(format!(
            "{}{}",
            padded(&stroke, 0, bar + 1),
            padded(row, 0, inner.width)
        ));
    }
    if !index.is_empty() {
        let at = h - 1;
        let row: Vec<char> = rows[at].chars().collect();
        let end = lead + h;
        let start = end - width(&index);
        rows[at] = row[..start].iter().collect::<String>()
            + &index
            + &row[end..].iter().collect::<String>();
    }
    Block {
        rows,
        base: inner.base + 1,
        width: total,
    }
}

/// An integral sign drawn from its pieces, `above` rows over the line the
/// formula stands on and `below` under it, its limits beside its top and
/// its foot. None for a sign that has no pieces, such as `∮`.
fn integral(node: &Node, above: usize, below: usize) -> Option<Block> {
    let (sign, sub, sup) = match node {
        Node::Scripts(base, sub, sup) => (&**base, sub.as_deref(), sup.as_deref()),
        other => (other, None, None),
    };
    let count = match sign {
        Node::Atom(text, Class::Int) => match text.as_str() {
            "∫" => 1,
            "∬" => 2,
            "∭" => 3,
            _ => return None,
        },
        _ => return None,
    };
    let sup = sup.map_or_else(|| Block::text(""), |sup| layout(sup, true));
    let sub = sub.map_or_else(|| Block::text(""), |sub| layout(sub, true));
    let above = above.max(1);
    let below = below
        .max(1)
        .max((sup.height() + sub.height() + 1).saturating_sub(above + 1));
    let height = above + below + 1;
    let limits = sup.width.max(sub.width);
    let foot = height - sub.height();
    let rows = (0..height)
        .map(|r| {
            let piece = if r == 0 {
                "⌠"
            } else if r == height - 1 {
                "⌡"
            } else {
                "⎮"
            };
            let limit = if r < sup.height() {
                sup.rows[r].as_str()
            } else if r >= foot {
                sub.rows[r - foot].as_str()
            } else {
                ""
            };
            format!("{}{}", piece.repeat(count), padded(limit, 0, limits))
        })
        .collect();
    Some(Block {
        rows,
        base: above,
        width: count + limits,
    })
}

/// An environment's cells in columns: matrices centred with room between
/// them, aligned equations lined up on their `&`, cases to the left, and
/// the brackets the environment asks for round the whole.
fn grid(env: &str, rows: &[Vec<Vec<Node>>]) -> Block {
    #[derive(Clone, Copy)]
    enum Side {
        Left,
        Centre,
        Right,
    }
    let cells: Vec<Vec<Block>> = rows
        .iter()
        .map(|row| row.iter().map(|cell| layout(cell, false)).collect())
        .collect();
    let columns = cells.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|c| {
            cells
                .iter()
                .filter_map(|row| row.get(c))
                .map(|b| b.width)
                .max()
                .unwrap_or(0)
        })
        .collect();
    let aligned = matches!(
        env,
        "aligned"
            | "align"
            | "align*"
            | "alignat"
            | "alignat*"
            | "split"
            | "eqnarray"
            | "eqnarray*"
    );
    let cases = matches!(env, "cases" | "dcases" | "rcases");
    let gather = matches!(
        env,
        "gather" | "gather*" | "gathered" | "multline" | "multline*"
    );
    let side = |c: usize| {
        if aligned {
            if c.is_multiple_of(2) {
                Side::Right
            } else {
                Side::Left
            }
        } else if cases {
            Side::Left
        } else {
            Side::Centre
        }
    };
    let gutter = if aligned || gather { " " } else { "  " };
    let tall = cells.iter().flatten().any(|b| b.height() > 1);
    let mut lines: Vec<String> = Vec::new();
    for (r, row) in cells.iter().enumerate() {
        if r > 0 && tall {
            lines.push(String::new());
        }
        let mut placed = Vec::new();
        for (c, &width) in widths.iter().enumerate() {
            if c > 0 && !(aligned && c % 2 == 1 && widths[c] == 0) {
                placed.push(Block::text(gutter));
            }
            let cell = row.get(c).cloned().unwrap_or_else(|| Block::text(""));
            let spare = width - cell.width;
            let before = match side(c) {
                Side::Left => 0,
                Side::Centre => spare / 2,
                Side::Right => spare,
            };
            placed.push(Block {
                rows: cell
                    .rows
                    .iter()
                    .map(|line| padded(line, before, width))
                    .collect(),
                base: cell.base,
                width,
            });
        }
        if placed.is_empty() {
            placed.push(Block::text(""));
        }
        lines.extend(Block::beside(&placed).rows);
    }
    let width = lines
        .iter()
        .map(|line| self::width(line))
        .max()
        .unwrap_or(0);
    let block = Block {
        base: lines.len().saturating_sub(1) / 2,
        rows: lines.iter().map(|line| padded(line, 0, width)).collect(),
        width,
    };
    let (open, close) = delimiters(env);
    if open.is_empty() && close.is_empty() {
        block
    } else {
        let padded_block = Block::beside(&[Block::text(" "), block, Block::text(" ")]);
        padded_block.fenced(open, close)
    }
}
