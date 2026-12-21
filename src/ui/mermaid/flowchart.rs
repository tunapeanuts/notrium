//! Flowcharts and state diagrams read into boxes and the lines between
//! them.

use super::canvas::Weight;
use super::clean;

/// Which way a graph flows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Down,
    Up,
    Right,
    Left,
}

impl Dir {
    pub fn parse(word: &str) -> Option<Self> {
        Some(
            match word.trim_end_matches(';').to_ascii_uppercase().as_str() {
                "TB" | "TD" => Self::Down,
                "BT" => Self::Up,
                "LR" => Self::Right,
                "RL" => Self::Left,
                _ => return None,
            },
        )
    }

    pub fn vertical(self) -> bool {
        matches!(self, Self::Down | Self::Up)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Rect,
    Round,
    /// A decision: `{…}` and `{{…}}`.
    Diamond,
    /// `[[…]]`.
    Subroutine,
    /// Where a state diagram starts and ends.
    Start,
    End,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: String,
    pub text: String,
    pub shape: Shape,
    /// Lines under a rule in the box: a class's members, an entity's
    /// attributes.
    pub members: Vec<String>,
}

/// What a line ends in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    None,
    Arrow,
    Circle,
    Cross,
    /// A hollow triangle: what a class inherits from or realizes.
    Triangle,
    /// A filled diamond: the whole a part is composed into.
    Diamond,
    /// A hollow diamond: the whole a part is gathered into.
    Hollow,
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub label: String,
    pub weight: Weight,
    /// The end at `to`.
    pub head: Head,
    /// The end at `from`.
    pub tail: Head,
    /// `~~~`: it places the boxes but is not drawn.
    pub hidden: bool,
}

#[derive(Clone, Debug)]
pub struct Graph {
    pub dir: Dir,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

impl Graph {
    pub fn new(dir: Dir) -> Self {
        Self {
            dir,
            nodes: Vec::new(),
            edges: Vec::new(),
        }
    }

    /// The node with this id, made if it is new.
    pub fn node(&mut self, id: &str, shape: Shape) -> usize {
        if let Some(at) = self.nodes.iter().position(|node| node.id == id) {
            return at;
        }
        self.nodes.push(Node {
            id: id.to_owned(),
            text: id.to_owned(),
            shape,
            members: Vec::new(),
        });
        self.nodes.len() - 1
    }
}

/// A `graph` or `flowchart`.
pub fn flowchart(lines: &[String]) -> Graph {
    let dir = lines[0]
        .split_whitespace()
        .nth(1)
        .and_then(Dir::parse)
        .unwrap_or(Dir::Down);
    let mut graph = Graph::new(dir);
    // Subgraphs are drawn as their boxes alone; one named in a link stands
    // as a box of its own, under its title.
    let mut titles: Vec<(String, String)> = Vec::new();
    for line in &lines[1..] {
        for statement in split(line) {
            let statement = statement.trim();
            let word = statement.split_whitespace().next().unwrap_or_default();
            match word {
                "subgraph" => {
                    let rest = statement["subgraph".len()..].trim();
                    let (id, title) = match rest.find('[') {
                        Some(at) => (
                            rest[..at].trim(),
                            rest[at + 1..].trim_end_matches(']').trim(),
                        ),
                        None => (rest, rest),
                    };
                    titles.push((id.to_owned(), clean(title)));
                    continue;
                }
                "end" | "direction" | "classDef" | "class" | "style" | "linkStyle" | "click"
                | "" => continue,
                _ if word.starts_with("accTitle") || word.starts_with("accDescr") => continue,
                _ => {}
            }
            chain(statement, &mut graph);
        }
    }
    for node in &mut graph.nodes {
        if node.text == node.id
            && let Some((_, title)) = titles.iter().find(|(id, _)| *id == node.id)
        {
            node.text.clone_from(title);
        }
    }
    graph
}

/// The statements of a line: split at `;`, but not inside quotes or
/// brackets.
fn split(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut quoted, mut start) = (0, false, 0);
    for (at, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '[' | '(' | '{' if !quoted => depth += 1,
            ']' | ')' | '}' if !quoted => depth -= 1,
            ';' if !quoted && depth <= 0 => {
                out.push(&line[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    out.push(&line[start..]);
    out
}

struct Reader {
    chars: Vec<char>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn peek_at(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn starts(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(i, c)| self.peek_at(i) == Some(c))
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    /// How many of `mark` in a row, passed over.
    fn count(&mut self, mark: char) -> usize {
        let start = self.at;
        while self.peek() == Some(mark) {
            self.at += 1;
        }
        self.at - start
    }

    fn text(&self, from: usize, to: usize) -> String {
        self.chars[from..to.min(self.chars.len())].iter().collect()
    }

    /// The end of a line: `>`, or `o` or `x` standing alone.
    fn head(&mut self) -> Option<Head> {
        let head = match self.peek()? {
            '>' => Head::Arrow,
            'o' => Head::Circle,
            'x' => Head::Cross,
            _ => return None,
        };
        if head != Head::Arrow
            && !self
                .peek_at(1)
                .is_none_or(|c| c.is_whitespace() || c == '|')
        {
            return None;
        }
        self.at += 1;
        Some(head)
    }
}

/// Boxes linked one after another: `A --> B & C -.-> D`.
fn chain(statement: &str, graph: &mut Graph) {
    let mut reader = Reader {
        chars: statement.chars().collect(),
        at: 0,
    };
    let mut left = group(&mut reader, graph);
    if left.is_empty() {
        return;
    }
    loop {
        reader.skip_space();
        let Some(link) = link(&mut reader) else { break };
        reader.skip_space();
        let right = group(&mut reader, graph);
        if right.is_empty() {
            break;
        }
        for &from in &left {
            for &to in &right {
                graph.edges.push(Edge {
                    from,
                    to,
                    ..link.clone()
                });
            }
        }
        left = right;
    }
}

/// Boxes joined by `&`.
fn group(reader: &mut Reader, graph: &mut Graph) -> Vec<usize> {
    let mut out = Vec::new();
    loop {
        reader.skip_space();
        let Some(node) = node(reader, graph) else {
            break;
        };
        out.push(node);
        reader.skip_space();
        if reader.peek() == Some('&') {
            reader.at += 1;
        } else {
            break;
        }
    }
    out
}

/// The shapes, by how they open and close.
const SHAPES: [(&str, &[&str], Shape); 13] = [
    ("(((", &[")))"], Shape::Round),
    ("((", &["))"], Shape::Round),
    ("([", &["])"], Shape::Round),
    ("[[", &["]]"], Shape::Subroutine),
    ("[(", &[")]"], Shape::Round),
    ("[/", &["/]", "\\]"], Shape::Rect),
    ("[\\", &["\\]", "/]"], Shape::Rect),
    ("{{", &["}}"], Shape::Diamond),
    ("(", &[")"], Shape::Round),
    ("[", &["]"], Shape::Rect),
    ("{", &["}"], Shape::Diamond),
    (">", &["]"], Shape::Rect),
    ("@{", &["}"], Shape::Rect),
];

/// One box: its id and, if given, its shape and words.
fn node(reader: &mut Reader, graph: &mut Graph) -> Option<usize> {
    let start = reader.at;
    while let Some(c) = reader.peek() {
        let stop = c.is_whitespace()
            || "[({&;|\"".contains(c)
            || (c == '>' && reader.at > start)
            || ["--", "==", "-.", "~~", "<-", "<=", ":::", "@{"]
                .iter()
                .any(|mark| reader.starts(mark));
        if stop {
            break;
        }
        reader.at += 1;
    }
    if reader.at == start {
        return None;
    }
    let id = reader.text(start, reader.at);
    let shaped = SHAPES.iter().find(|(open, ..)| reader.starts(open));
    let index = graph.node(&id, Shape::Rect);
    if let Some(&(open, closes, shape)) = shaped {
        reader.at += open.chars().count();
        let from = reader.at;
        let to = closing(reader, closes);
        let inner = reader.text(from, to);
        let (text, shape) = if open == "@{" {
            fields(&inner, shape)
        } else {
            (clean(&inner), shape)
        };
        let node = &mut graph.nodes[index];
        if !text.is_empty() {
            node.text = text;
        }
        node.shape = shape;
    }
    // A class put on with `:::`.
    if reader.starts(":::") {
        while reader
            .peek()
            .is_some_and(|c| !c.is_whitespace() && c != '&' && c != ';')
            && !["--", "==", "-.", "~~"].iter().any(|m| reader.starts(m))
        {
            reader.at += 1;
        }
    }
    Some(index)
}

/// Passes over the words of a shape to one of `closes`, outside quotes and
/// brackets opened inside; gives where the words end.
fn closing(reader: &mut Reader, closes: &[&str]) -> usize {
    let mut depth = 0;
    let mut quoted = false;
    while let Some(c) = reader.peek() {
        if !quoted
            && depth == 0
            && let Some(close) = closes.iter().find(|close| reader.starts(close))
        {
            let end = reader.at;
            reader.at += close.chars().count();
            return end;
        }
        match c {
            '"' => quoted = !quoted,
            '(' | '[' | '{' if !quoted => depth += 1,
            ')' | ']' | '}' if !quoted && depth > 0 => depth -= 1,
            _ => {}
        }
        reader.at += 1;
    }
    reader.at
}

/// The words and shape in `@{ shape: …, label: "…" }`.
fn fields(inner: &str, shape: Shape) -> (String, Shape) {
    let mut text = String::new();
    let mut shape = shape;
    for field in inner.split(',') {
        let Some((key, value)) = field.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "label" => text = clean(value),
            "shape" => {
                shape = match value {
                    "rounded" | "stadium" | "circle" | "circ" | "dbl-circ" | "cyl" | "db"
                    | "database" | "pill" | "terminal" | "event" | "start" | "stop" => Shape::Round,
                    "diamond" | "diam" | "decision" | "question" | "hex" | "hexagon"
                    | "prepare" => Shape::Diamond,
                    "subroutine" | "subproc" | "fr-rect" => Shape::Subroutine,
                    _ => Shape::Rect,
                }
            }
            _ => {}
        }
    }
    (text, shape)
}

/// A line between boxes, with its words: `-->`, `-- words -->`,
/// `-.->|words|`, `==>`, `<-->`, `--o`, `~~~` and the rest.
fn link(reader: &mut Reader) -> Option<Edge> {
    let start = reader.at;
    let tail = if reader.peek() == Some('<') {
        reader.at += 1;
        Head::Arrow
    } else {
        Head::None
    };
    let found = match reader.peek() {
        Some('-') if reader.peek_at(1) == Some('.') => dotted(reader),
        Some('-') => marks(reader, '-'),
        Some('=') => marks(reader, '='),
        Some('~') if reader.count('~') >= 3 => Some((Head::None, String::new(), true)),
        _ => None,
    };
    let Some((head, mut label, hidden)) = found else {
        reader.at = start;
        return None;
    };
    let weight = match reader.chars.get(start + usize::from(tail != Head::None)) {
        Some('=') => Weight::Heavy,
        Some('-')
            if reader
                .chars
                .get(start + usize::from(tail != Head::None) + 1)
                == Some(&'.') =>
        {
            Weight::Dotted
        }
        _ => Weight::Light,
    };
    reader.skip_space();
    if reader.peek() == Some('|') {
        reader.at += 1;
        let from = reader.at;
        while reader.peek().is_some_and(|c| c != '|') {
            reader.at += 1;
        }
        label = clean(&reader.text(from, reader.at));
        reader.at += 1;
    }
    Some(Edge {
        from: 0,
        to: 0,
        label,
        weight,
        head,
        tail,
        hidden,
    })
}

/// A line of `-` or `=`: `-->`, `---`, or `-- words -->`.
fn marks(reader: &mut Reader, mark: char) -> Option<(Head, String, bool)> {
    let count = reader.count(mark);
    if count < 2 {
        return None;
    }
    if let Some(head) = reader.head() {
        return Some((head, String::new(), false));
    }
    if count >= 3 {
        return Some((Head::None, String::new(), false));
    }
    // Words in the line, up to where it goes on.
    let from = reader.at;
    let mut at = from;
    while at + 1 < reader.chars.len() {
        if reader.chars[at] == mark && reader.chars[at + 1] == mark {
            let label = clean(&reader.text(from, at));
            reader.at = at;
            let count = reader.count(mark);
            let head = reader.head().unwrap_or(Head::None);
            if head == Head::None && count < 3 {
                break;
            }
            return Some((head, label, false));
        }
        at += 1;
    }
    reader.at = from;
    Some((Head::None, String::new(), false))
}

/// A dotted line: `-.->`, `-..-`, or `-. words .->`.
fn dotted(reader: &mut Reader) -> Option<(Head, String, bool)> {
    reader.at += 1;
    reader.count('.');
    if reader.peek() == Some('-') {
        reader.at += 1;
        let head = reader.head().unwrap_or(Head::None);
        return Some((head, String::new(), false));
    }
    let from = reader.at;
    let mut at = from;
    while at + 1 < reader.chars.len() {
        if reader.chars[at] == '.' && reader.chars[at + 1] == '-' {
            let label = clean(&reader.text(from, at));
            reader.at = at;
            reader.count('.');
            reader.at += 1;
            let head = reader.head().unwrap_or(Head::None);
            return Some((head, label, false));
        }
        at += 1;
    }
    None
}

/// A `stateDiagram`: states as rounded boxes, `[*]` as where it starts
/// and ends, transitions as arrows. Composite states are drawn as their
/// states; notes are left out.
pub fn states(lines: &[String]) -> Graph {
    let mut graph = Graph::new(Dir::Down);
    let mut in_note = false;
    for line in &lines[1..] {
        let line = line.trim();
        let lower = line.to_ascii_lowercase();
        if in_note {
            in_note = !lower.starts_with("end note");
            continue;
        }
        if lower.starts_with("note ") {
            in_note = !line.contains(':');
            continue;
        }
        if let Some(rest) = line.strip_prefix("direction ") {
            if let Some(dir) = Dir::parse(rest.trim()) {
                graph.dir = dir;
            }
            continue;
        }
        if line == "--"
            || line.starts_with('}')
            || ["classDef ", "class ", "style "]
                .iter()
                .any(|word| line.starts_with(word))
        {
            continue;
        }
        if let Some(rest) = line.strip_prefix("state ") {
            let rest = rest.trim().trim_end_matches('{').trim();
            if let Some(quoted) = rest.strip_prefix('"') {
                if let Some((text, after)) = quoted.split_once('"')
                    && let Some(id) = after.trim().strip_prefix("as ")
                {
                    let id = id.trim();
                    let at = graph.node(id, Shape::Round);
                    graph.nodes[at].text = clean(text);
                }
                continue;
            }
            let (id, kind) = rest.split_once("<<").unwrap_or((rest, ""));
            let at = graph.node(id.trim(), Shape::Round);
            if kind.starts_with("choice") {
                graph.nodes[at].shape = Shape::Diamond;
            }
            continue;
        }
        if let Some(at) = line.find("-->") {
            let from = &line[..at];
            let (to, label) = line[at + 3..]
                .split_once(':')
                .unwrap_or((&line[at + 3..], ""));
            let from = state(&mut graph, from, true);
            let to = state(&mut graph, to, false);
            graph.edges.push(Edge {
                from,
                to,
                label: clean(label),
                weight: Weight::Light,
                head: Head::Arrow,
                tail: Head::None,
                hidden: false,
            });
            continue;
        }
        // `Id : what it is`, under its name.
        if let Some((id, description)) = line.split_once(':') {
            let id = id.trim();
            if !id.is_empty() && !id.contains(' ') {
                let at = graph.node(id, Shape::Round);
                let node = &mut graph.nodes[at];
                node.text.push('\n');
                node.text.push_str(&clean(description));
            }
            continue;
        }
        if !line.contains(' ') {
            graph.node(line, Shape::Round);
        }
    }
    graph
}

/// A state named in a transition; `[*]` is where the diagram starts when
/// a transition leaves it, and where it ends when one arrives.
fn state(graph: &mut Graph, name: &str, from: bool) -> usize {
    let name = name.trim();
    let name = name.split(":::").next().unwrap_or(name).trim();
    if name == "[*]" {
        let (id, shape, mark) = if from {
            ("[*] start", Shape::Start, "●")
        } else {
            ("[*] end", Shape::End, "◉")
        };
        let at = graph.node(id, shape);
        graph.nodes[at].text = mark.to_owned();
        return at;
    }
    graph.node(name, Shape::Round)
}
