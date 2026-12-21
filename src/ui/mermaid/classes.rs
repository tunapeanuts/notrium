//! Class diagrams and entity relationship diagrams, read into the boxes
//! and lines a flowchart has: a class with its members under its name, an
//! entity with its attributes, the ends of the lines marked as UML marks
//! them, and crow's feet written out as how many.

use super::canvas::Weight;
use super::clean;
use super::flowchart::{Dir, Edge, Graph, Head, Shape};

/// A `classDiagram`.
pub fn classes(lines: &[String]) -> Graph {
    let mut graph = Graph::new(Dir::Down);
    // The class whose `{ … }` is open.
    let mut open: Option<usize> = None;
    for line in &lines[1..] {
        let line = line.trim();
        if let Some(at) = open {
            if line.starts_with('}') {
                open = None;
            } else if line.starts_with("<<") {
                annotate(&mut graph, at, line);
            } else {
                graph.nodes[at].members.push(member(line));
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("direction ") {
            if let Some(dir) = Dir::parse(rest.trim()) {
                graph.dir = dir;
            }
            continue;
        }
        if [
            "note",
            "classDef",
            "cssClass",
            "style",
            "click",
            "link",
            "callback",
            "namespace",
            "}",
        ]
        .iter()
        .any(|word| line.starts_with(word))
        {
            continue;
        }
        if let Some(rest) = line.strip_prefix("class ") {
            let (name, block) = match rest.trim().strip_suffix('{') {
                Some(name) => (name, true),
                None => (rest, false),
            };
            let at = class(&mut graph, name);
            if block {
                open = Some(at);
            }
            continue;
        }
        // `<<interface>> Shape`
        if let Some(rest) = line.strip_prefix("<<")
            && let Some((kind, name)) = rest.split_once(">>")
        {
            let at = class(&mut graph, name);
            annotate(&mut graph, at, &format!("<<{kind}>>"));
            continue;
        }
        if let Some(edge) = relation(&mut graph, line) {
            graph.edges.push(edge);
            continue;
        }
        // `Name : member`
        if let Some((name, text)) = line.split_once(':') {
            let name = name.trim();
            if !name.is_empty() && !name.contains(char::is_whitespace) {
                let at = class(&mut graph, name);
                graph.nodes[at].members.push(member(text));
            }
            continue;
        }
        if !line.contains(char::is_whitespace) {
            class(&mut graph, line);
        }
    }
    graph
}

/// Generic types as Mermaid writes them, `List~int~`, as `List<int>`.
fn generic(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut opening = true;
    for c in text.chars() {
        if c == '~' {
            out.push(if opening { '<' } else { '>' });
            opening = !opening;
        } else {
            out.push(c);
        }
    }
    out
}

/// A class by its name, `Name`, `Name~T~` or `Name["Label"]`.
fn class(graph: &mut Graph, name: &str) -> usize {
    let name = name.trim();
    let (id, label) = match name.split_once('[') {
        Some((id, label)) => (id.trim(), Some(clean(label.trim_end_matches(']')))),
        None => (name.split('~').next().unwrap_or(name), None),
    };
    let at = graph.node(id, Shape::Rect);
    let text = label.unwrap_or_else(|| generic(name));
    if graph.nodes[at].text == graph.nodes[at].id || text != id {
        graph.nodes[at].text = text;
    }
    at
}

/// `<<interface>>` set over a class's name, in guillemets.
fn annotate(graph: &mut Graph, at: usize, line: &str) {
    let kind = line.trim().trim_start_matches("<<").trim_end_matches(">>");
    let node = &mut graph.nodes[at];
    node.text = format!("«{}»\n{}", kind.trim(), node.text);
}

fn member(text: &str) -> String {
    generic(&clean(text)).replace('\n', " ")
}

/// A line between classes: `A <|-- B`, `A "1" *-- "many" B : has`,
/// `A ..|> B` and the rest.
fn relation(graph: &mut Graph, line: &str) -> Option<Edge> {
    let (body, label) = line
        .split_once(':')
        .map_or((line, ""), |(body, label)| (body, label.trim()));
    let chars: Vec<char> = body.chars().collect();
    let start = (0..chars.len().saturating_sub(1))
        .find(|&i| matches!((chars[i], chars[i + 1]), ('-', '-') | ('.', '.')))?;
    let mark = chars[start];
    let mut end = start;
    while chars.get(end) == Some(&mark) {
        end += 1;
    }
    // The marks at each end: `<|`, `*`, `o`, `<` before; `|>`, `*`, `o`,
    // `>` after. An `o` counts only standing apart from a name.
    let mut from = start;
    while from > 0 && matches!(chars[from - 1], '<' | '|' | '*' | 'o' | '(' | ')') {
        if chars[from - 1] == 'o' && from >= 2 && !chars[from - 2].is_whitespace() {
            break;
        }
        from -= 1;
    }
    let mut to = end;
    while to < chars.len() && matches!(chars[to], '>' | '|' | '*' | 'o' | '(' | ')') {
        if chars[to] == 'o' && chars.get(to + 1).is_some_and(|c| !c.is_whitespace()) {
            break;
        }
        to += 1;
    }
    let before: String = chars[from..start].iter().collect();
    let after: String = chars[end..to].iter().collect();
    let left: String = chars[..from].iter().collect();
    let right: String = chars[to..].iter().collect();
    let (left, left_count) = counted(left.trim(), true);
    let (right, right_count) = counted(right.trim(), false);
    if left.is_empty() || right.is_empty() {
        return None;
    }
    let mark_of = |marks: &str| match marks {
        "<|" | "|>" => Head::Triangle,
        "*" => Head::Diamond,
        "o" => Head::Hollow,
        "<" | ">" => Head::Arrow,
        "()" => Head::Circle,
        _ => Head::None,
    };
    let from = class(graph, &left);
    let to = class(graph, &right);
    Some(Edge {
        from,
        to,
        label: labelled(&clean(label), &left_count, &right_count),
        weight: if mark == '.' {
            Weight::Dotted
        } else {
            Weight::Light
        },
        head: mark_of(&after),
        tail: mark_of(&before),
        hidden: false,
    })
}

/// A name and the count written in quotes beside it: `A "1"` before a
/// line, `"*" B` after one.
fn counted(text: &str, before: bool) -> (String, String) {
    let quoted = if before {
        text.strip_suffix('"')
            .and_then(|rest| rest.rsplit_once('"'))
    } else {
        text.strip_prefix('"')
            .and_then(|rest| rest.split_once('"'))
            .map(|(count, name)| (name, count))
    };
    match quoted {
        Some((name, count)) => (name.trim().to_owned(), count.trim().to_owned()),
        None => (text.to_owned(), String::new()),
    }
}

/// A line's words with how many are at each end: `buys (1:*)`.
fn labelled(label: &str, left: &str, right: &str) -> String {
    let counts = if left.is_empty() && right.is_empty() {
        String::new()
    } else {
        format!(
            "{}:{}",
            if left.is_empty() { "?" } else { left },
            if right.is_empty() { "?" } else { right }
        )
    };
    match (label.is_empty(), counts.is_empty()) {
        (_, true) => label.to_owned(),
        (true, false) => counts,
        (false, false) => format!("{label} ({counts})"),
    }
}

/// An `erDiagram`.
pub fn entities(lines: &[String]) -> Graph {
    let mut graph = Graph::new(Dir::Down);
    let mut open: Option<usize> = None;
    for line in &lines[1..] {
        let line = line.trim();
        if let Some(at) = open {
            if line.starts_with('}') {
                open = None;
            } else {
                graph.nodes[at].members.push(attribute(line));
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("direction ") {
            if let Some(dir) = Dir::parse(rest.trim()) {
                graph.dir = dir;
            }
            continue;
        }
        if let Some(name) = line.strip_suffix('{') {
            open = Some(entity(&mut graph, name));
            continue;
        }
        if let Some(edge) = relationship(&mut graph, line) {
            graph.edges.push(edge);
            continue;
        }
        if !line.contains(char::is_whitespace) && !line.starts_with('}') {
            entity(&mut graph, line);
        }
    }
    graph
}

/// An entity by its name, `NAME` or `NAME["Label"]`.
fn entity(graph: &mut Graph, name: &str) -> usize {
    let name = name.trim();
    let (id, label) = match name.split_once('[') {
        Some((id, label)) => (id.trim(), Some(clean(label.trim_end_matches(']')))),
        None => (name, None),
    };
    let at = graph.node(id, Shape::Rect);
    if let Some(label) = label {
        graph.nodes[at].text = label;
    }
    at
}

/// An attribute, `type name PK "comment"`, without its comment.
fn attribute(line: &str) -> String {
    let line = match line.find('"') {
        Some(at) => &line[..at],
        None => line,
    };
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `A ||--o{ B : places`: the feet at each end written out.
fn relationship(graph: &mut Graph, line: &str) -> Option<Edge> {
    let (body, label) = line.split_once(':')?;
    let words: Vec<&str> = body.split_whitespace().collect();
    let [left, link, right] = words.as_slice() else {
        return None;
    };
    let chars: Vec<char> = link.chars().collect();
    if chars.len() < 6 {
        return None;
    }
    let feet = |a: char, b: char| -> Option<&'static str> {
        Some(match (a, b) {
            ('|', '|') => "1",
            ('|', 'o') | ('o', '|') => "0..1",
            ('}', 'o') | ('o', '{') => "0..*",
            ('}', '|') | ('|', '{') => "1..*",
            _ => return None,
        })
    };
    let near = feet(chars[0], chars[1])?;
    let far = feet(chars[chars.len() - 2], chars[chars.len() - 1])?;
    let weight = match chars[2] {
        '-' => Weight::Light,
        '.' => Weight::Dotted,
        _ => return None,
    };
    let from = entity(graph, left);
    let to = entity(graph, right);
    Some(Edge {
        from,
        to,
        label: labelled(&clean(label), near, far),
        weight,
        head: Head::None,
        tail: Head::None,
        hidden: false,
    })
}
