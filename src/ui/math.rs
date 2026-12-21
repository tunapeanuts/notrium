//! TeX math set in the terminal, for `$…$` and `$$…$$` in the preview.
//!
//! Math within a line is set on that line in Unicode: letters in
//! mathematical italic as TeX sets them, `\mathbf`, `\mathbb` and the other
//! faces in Unicode's mathematical letters, Greek letters and operators as
//! their own characters, simple scripts as superscript and subscript
//! characters, fractions with a slash. Math on its own lines is laid out in
//! two dimensions: fractions stacked over a rule, limits above and below
//! sums, integral signs as tall as what they integrate, roots under a bar
//! drawn from the radical, tall brackets round tall contents, and matrices,
//! cases and aligned equations in columns.

mod block;
mod symbols;
#[cfg(test)]
mod tests;

use block::layout;
use symbols::{italic, negate, restyle, subscript, superscript, symbol};

/// Math within a line, on one line.
pub fn inline(tex: &str) -> String {
    linear(&parse(tex), false)
}

/// Math on its own lines, laid out in rows of text.
pub fn display(tex: &str) -> Vec<String> {
    layout(&parse(tex), false)
        .rows
        .into_iter()
        .map(|row| row.trim_end().to_owned())
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Command(String),
    /// `\text{…}` and the like: the command and what it holds, as written.
    Raw(String, String),
    Open,
    Close,
    Sup,
    Sub,
    Amp,
    Newline,
    Char(char),
}

/// Commands whose argument is text, not math.
const RAW: [&str; 10] = [
    "text",
    "textrm",
    "textit",
    "textbf",
    "textsf",
    "texttt",
    "mbox",
    "mathrm",
    "operatorname",
    "mathop",
];

fn tokenize(tex: &str) -> Vec<Token> {
    let chars: Vec<char> = tex.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            '\\' => {
                let Some(&next) = chars.get(i) else {
                    out.push(Token::Char('\\'));
                    break;
                };
                if !next.is_ascii_alphabetic() {
                    i += 1;
                    out.push(if next == '\\' {
                        Token::Newline
                    } else {
                        Token::Command(next.to_string())
                    });
                    continue;
                }
                let start = i;
                while chars.get(i).is_some_and(char::is_ascii_alphabetic) {
                    i += 1;
                }
                let name: String = chars[start..i].iter().collect();
                if RAW.contains(&name.as_str()) {
                    let mut j = i;
                    while chars.get(j).is_some_and(|c| c.is_whitespace()) {
                        j += 1;
                    }
                    if chars.get(j) == Some(&'{') {
                        let mut depth = 0;
                        let mut end = j;
                        while end < chars.len() {
                            match chars[end] {
                                '{' => depth += 1,
                                '}' => {
                                    depth -= 1;
                                    if depth == 0 {
                                        break;
                                    }
                                }
                                _ => {}
                            }
                            end += 1;
                        }
                        let content: String = chars[j + 1..end.min(chars.len())]
                            .iter()
                            .filter(|&&c| c != '{' && c != '}')
                            .collect();
                        out.push(Token::Raw(name, content));
                        i = (end + 1).min(chars.len());
                        continue;
                    }
                }
                out.push(Token::Command(name));
            }
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close),
            '^' => out.push(Token::Sup),
            '_' => out.push(Token::Sub),
            '&' => out.push(Token::Amp),
            '\'' => out.push(Token::Char('′')),
            c if c.is_whitespace() => {}
            c => out.push(Token::Char(c)),
        }
    }
    out
}

/// How an atom sits among its neighbours, which decides the space round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Ord,
    /// A binary operator: `+`, `×`.
    Bin,
    /// A relation: `=`, `≤`, `→`.
    Rel,
    Open,
    Close,
    Punct,
    /// A large operator with limits above and below: `∑`, `∏`.
    Op,
    /// An integral, its limits beside it.
    Int,
    /// A function name: `sin`, `log`.
    Fn,
    /// A function name with limits below: `lim`, `max`.
    Lim,
    /// Space written out, with none added round it.
    Space,
}

#[derive(Clone, Debug)]
enum Node {
    Atom(String, Class),
    Group(Vec<Node>),
    Frac(Vec<Node>, Vec<Node>),
    Binom(Vec<Node>, Vec<Node>),
    Sqrt(Option<Vec<Node>>, Vec<Node>),
    Scripts(Box<Node>, Option<Vec<Node>>, Option<Vec<Node>>),
    /// `\left( … \right)`.
    Fenced(String, Vec<Node>, String),
    /// An environment: its name and its rows of cells.
    Grid(String, Vec<Vec<Vec<Node>>>),
    /// `\overset{over}{base}`.
    Over(Vec<Node>, Vec<Node>),
    /// `\underset{under}{base}`.
    Under(Vec<Node>, Vec<Node>),
    Boxed(Vec<Node>),
    /// A combining accent over the argument.
    Accent(char, Vec<Node>),
    /// `\\` outside an environment: a new row.
    Newline,
    /// `&` outside an environment: a point to line the rows up on.
    Amp,
}

impl Node {
    fn class(&self) -> Class {
        match self {
            Node::Atom(_, class) => *class,
            Node::Scripts(base, ..) => base.class(),
            Node::Over(_, base) | Node::Under(_, base) => match base.as_slice() {
                [only] => only.class(),
                _ => Class::Ord,
            },
            _ => Class::Ord,
        }
    }
}

fn atom(text: &str, class: Class) -> Node {
    Node::Atom(text.to_owned(), class)
}

fn space(n: usize) -> Node {
    Node::Atom(" ".repeat(n), Class::Space)
}

fn parse(tex: &str) -> Vec<Node> {
    let mut parser = Parser {
        tokens: tokenize(tex),
        at: 0,
    };
    let mut nodes = Vec::new();
    loop {
        nodes.extend(parser.list(false, false));
        if parser.peek().is_none() {
            break;
        }
        // A stray `}`, `\right` or `\end`: pass over it.
        parser.at += 1;
    }
    nodes
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn peek_command(&self, name: &str) -> bool {
        matches!(self.peek(), Some(Token::Command(n)) if n == name)
    }

    /// Nodes up to the end of the group: a `}` (left for the caller),
    /// `\right` or `\end`; also `]` when reading an optional argument, and
    /// `&` or `\\` when reading a cell.
    fn list(&mut self, bracket: bool, cell: bool) -> Vec<Node> {
        let mut nodes = Vec::new();
        while let Some(token) = self.peek() {
            match token {
                Token::Close => break,
                Token::Command(name) if name == "right" || name == "end" => break,
                Token::Char(']') if bracket => break,
                Token::Amp | Token::Newline if cell => break,
                Token::Sup | Token::Sub => {
                    let base = nodes.pop().unwrap_or_else(|| atom("", Class::Ord));
                    nodes.push(self.scripts(base));
                }
                _ => {
                    if let Some(node) = self.atom() {
                        let node = if matches!(self.peek(), Some(Token::Sup | Token::Sub)) {
                            self.scripts(node)
                        } else {
                            node
                        };
                        nodes.push(node);
                    }
                }
            }
        }
        nodes
    }

    fn scripts(&mut self, base: Node) -> Node {
        let (mut sub, mut sup): (Option<Vec<Node>>, Option<Vec<Node>>) = (None, None);
        loop {
            let slot = match self.peek() {
                Some(Token::Sup) => &mut sup,
                Some(Token::Sub) => &mut sub,
                Some(Token::Char('′')) if sub.is_none() => {
                    self.at += 1;
                    sup.get_or_insert_with(Vec::new).push(atom("′", Class::Ord));
                    continue;
                }
                _ => break,
            };
            self.at += 1;
            let argument = self.argument();
            slot.get_or_insert_with(Vec::new).extend(argument);
        }
        Node::Scripts(Box::new(base), sub, sup)
    }

    /// A braced group, or the one atom that follows.
    fn argument(&mut self) -> Vec<Node> {
        if matches!(self.peek(), Some(Token::Open)) {
            self.at += 1;
            let inner = self.list(false, false);
            self.close();
            inner
        } else {
            self.atom().into_iter().collect()
        }
    }

    fn close(&mut self) {
        if matches!(self.peek(), Some(Token::Close)) {
            self.at += 1;
        }
    }

    /// The letters of a `{name}` argument.
    fn word(&mut self) -> String {
        let mut word = String::new();
        if !matches!(self.peek(), Some(Token::Open)) {
            return word;
        }
        self.at += 1;
        while let Some(token) = self.peek() {
            match token {
                Token::Close => {
                    self.at += 1;
                    break;
                }
                Token::Char(c) => word.push(*c),
                Token::Command(name) => word.push_str(name),
                _ => {}
            }
            self.at += 1;
        }
        word
    }

    /// One atom, or None for a token that adds nothing. Leaves `}`,
    /// `\right` and `\end` for the caller.
    fn atom(&mut self) -> Option<Node> {
        let token = self.peek()?.clone();
        match &token {
            Token::Close => return None,
            Token::Command(name) if name == "right" || name == "end" => return None,
            _ => {}
        }
        self.at += 1;
        match token {
            Token::Open => {
                let inner = self.list(false, false);
                self.close();
                Some(Node::Group(inner))
            }
            Token::Newline => Some(Node::Newline),
            Token::Amp => Some(Node::Amp),
            Token::Char(c) => Some(char_atom(c)),
            Token::Raw(name, content) => Some(raw(&name, &content)),
            Token::Command(name) => self.command(&name),
            Token::Sup | Token::Sub | Token::Close => None,
        }
    }

    fn delimiter(&mut self) -> String {
        let Some(token) = self.peek().cloned() else {
            return String::new();
        };
        self.at += 1;
        match token {
            Token::Char('.') => String::new(),
            Token::Char('<') => "⟨".into(),
            Token::Char('>') => "⟩".into(),
            Token::Char(c) => c.to_string(),
            Token::Command(name) => match name.as_str() {
                "{" | "lbrace" => "{".into(),
                "}" | "rbrace" => "}".into(),
                "|" | "Vert" | "lVert" | "rVert" => "‖".into(),
                "vert" | "lvert" | "rvert" => "|".into(),
                other => symbol(other).map_or_else(String::new, |(text, _)| text.to_owned()),
            },
            _ => String::new(),
        }
    }

    fn command(&mut self, name: &str) -> Option<Node> {
        let accent = |c: char| Some(c);
        let mark = match name {
            "hat" | "widehat" => accent('\u{302}'),
            "bar" => accent('\u{304}'),
            "overline" => accent('\u{305}'),
            "vec" | "overrightarrow" => accent('\u{20D7}'),
            "dot" => accent('\u{307}'),
            "ddot" => accent('\u{308}'),
            "tilde" | "widetilde" => accent('\u{303}'),
            "underline" => accent('\u{332}'),
            "check" => accent('\u{30C}'),
            "breve" => accent('\u{306}'),
            "acute" => accent('\u{301}'),
            "grave" => accent('\u{300}'),
            _ => None,
        };
        if let Some(mark) = mark {
            return Some(Node::Accent(mark, self.argument()));
        }
        Some(match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let over = self.argument();
                Node::Frac(over, self.argument())
            }
            "binom" | "dbinom" | "tbinom" => {
                let n = self.argument();
                Node::Binom(n, self.argument())
            }
            "sqrt" => {
                let index = matches!(self.peek(), Some(Token::Char('['))).then(|| {
                    self.at += 1;
                    let index = self.list(true, false);
                    if matches!(self.peek(), Some(Token::Char(']'))) {
                        self.at += 1;
                    }
                    index
                });
                Node::Sqrt(index, self.argument())
            }
            "left" => {
                let open = self.delimiter();
                let inner = self.list(false, false);
                let close = if self.peek_command("right") {
                    self.at += 1;
                    self.delimiter()
                } else {
                    String::new()
                };
                Node::Fenced(open, inner, close)
            }
            "begin" => {
                let env = self.word();
                if env == "array" {
                    self.word();
                }
                let mut rows = vec![Vec::new()];
                loop {
                    let cell = self.list(false, true);
                    rows.last_mut().expect("never empty").push(cell);
                    match self.peek() {
                        Some(Token::Amp) => self.at += 1,
                        Some(Token::Newline) => {
                            self.at += 1;
                            rows.push(Vec::new());
                        }
                        Some(Token::Command(n)) if n == "end" => {
                            self.at += 1;
                            self.word();
                            break;
                        }
                        _ => break,
                    }
                }
                // A `\\` before `\end` leaves an empty last row.
                if rows.len() > 1 && rows.last().is_some_and(|row| row.iter().all(Vec::is_empty)) {
                    rows.pop();
                }
                Node::Grid(env, rows)
            }
            "mathbb" | "mathcal" | "mathscr" | "mathfrak" | "mathbf" | "boldsymbol" | "bm"
            | "mathit" | "mathnormal" | "mathsf" | "mathtt" => {
                Node::Group(restyle(name, self.argument()))
            }
            "overset" | "stackrel" => {
                let over = self.argument();
                Node::Over(over, self.argument())
            }
            "underset" => {
                let under = self.argument();
                Node::Under(under, self.argument())
            }
            "boxed" | "fbox" => Node::Boxed(self.argument()),
            "overbrace" | "underbrace" | "mathstrut" | "smash" => Node::Group(self.argument()),
            "textcolor" | "colorbox" => {
                self.word();
                Node::Group(self.argument())
            }
            "color" | "label" => {
                self.word();
                return None;
            }
            "phantom" | "hphantom" | "vphantom" => {
                self.argument();
                return None;
            }
            "tag" => {
                let tag = self.argument();
                let mut nodes = vec![space(4), atom("(", Class::Open)];
                nodes.extend(tag);
                nodes.push(atom(")", Class::Close));
                Node::Group(nodes)
            }
            "pmod" => {
                let n = self.argument();
                let mut nodes = vec![space(1), atom("(", Class::Open), atom("mod", Class::Fn)];
                nodes.extend(n);
                nodes.push(atom(")", Class::Close));
                Node::Group(nodes)
            }
            "not" => {
                let next = self.atom()?;
                match next {
                    Node::Atom(text, class) => Node::Atom(negate(&text), class),
                    other => other,
                }
            }
            "displaystyle" | "textstyle" | "scriptstyle" | "scriptscriptstyle" | "limits"
            | "nolimits" | "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr"
            | "biggl" | "biggr" | "Biggl" | "Biggr" | "middle" | "nonumber" | "notag" | "!"
            | "negthinspace" | "allowbreak" => return None,
            " " | "," | ":" | ";" | ">" | "thinspace" | "medspace" | "thickspace" => space(1),
            "quad" => space(2),
            "qquad" => space(4),
            "{" | "lbrace" => atom("{", Class::Open),
            "}" | "rbrace" => atom("}", Class::Close),
            "|" => atom("‖", Class::Ord),
            "%" | "$" | "&" | "#" | "_" => atom(name, Class::Ord),
            _ => match symbol(name) {
                // Small Greek letters are italic, as TeX sets them; capitals
                // stand upright.
                Some((text, Class::Ord))
                    if text
                        .chars()
                        .all(|c| matches!(c, 'α'..='ω' | 'ϵ' | 'ϑ' | 'ϰ' | 'ϕ' | 'ϱ' | 'ϖ')) =>
                {
                    atom(&text.chars().map(italic).collect::<String>(), Class::Ord)
                }
                Some((text, class)) => atom(text, class),
                None => atom(&format!("\\{name}"), Class::Ord),
            },
        })
    }
}

fn raw(name: &str, content: &str) -> Node {
    match name {
        "operatorname" | "mathop" => atom(content.trim(), Class::Fn),
        "mathrm" => atom(&content.split_whitespace().collect::<String>(), Class::Ord),
        _ => atom(content, Class::Ord),
    }
}

fn char_atom(c: char) -> Node {
    let class = match c {
        '+' | '*' | '±' | '∓' | '×' | '÷' | '·' | '∘' | '∪' | '∩' | '⊕' | '⊗' | '∧' | '∨' => {
            Class::Bin
        }
        '-' => return atom("−", Class::Bin),
        '=' | '<' | '>' | ':' | '≤' | '≥' | '≠' | '≈' | '≡' | '→' | '←' | '⇒' | '⇔' | '∈' | '∉'
        | '⊂' | '⊆' | '⊃' | '⊇' | '∼' | '≃' | '≅' | '∝' => Class::Rel,
        ',' | ';' => Class::Punct,
        '(' | '[' => Class::Open,
        ')' | ']' | '!' => Class::Close,
        '~' => return space(1),
        // Letters stand for quantities, set in italic as TeX sets them.
        c if c.is_ascii_alphabetic() => return atom(&italic(c).to_string(), Class::Ord),
        _ => Class::Ord,
    };
    Node::Atom(
        if c == '*' {
            "∗".into()
        } else {
            c.to_string()
        },
        class,
    )
}

/// `nodes` set tight in script characters, if Unicode has them all.
fn scripted(nodes: &[Node], map: fn(char) -> Option<char>) -> Option<String> {
    let text = linear(nodes, true);
    if text.is_empty() {
        return None;
    }
    text.chars().map(map).collect()
}

/// Whether a run of nodes reads as one thing without brackets round it:
/// a number, a letter, a word.
fn simple(nodes: &[Node]) -> bool {
    match nodes {
        [Node::Group(inner)] => simple(inner),
        [Node::Scripts(base, ..)] => simple(std::slice::from_ref(base)),
        [Node::Fenced(..) | Node::Sqrt(..) | Node::Accent(..)] => true,
        _ => {
            !nodes.is_empty()
                && nodes
                    .iter()
                    .all(|node| matches!(node, Node::Atom(text, Class::Ord) if !text.contains(' ')))
        }
    }
}

/// The space due between neighbours of these classes, `binary` saying
/// whether the right one is a binary operator rather than a sign.
fn gap(left: Class, right: Class) -> bool {
    use Class::*;
    match (left, right) {
        (Space, _) | (_, Space) => false,
        (Rel, _) | (_, Rel) => !matches!(left, Open) && !matches!(right, Close | Punct),
        (Bin, _) | (_, Bin) => true,
        (Punct, _) => true,
        (Fn | Lim, Ord | Fn | Op | Int) => true,
        (Op | Int, Ord | Fn | Lim | Op | Int | Open) => true,
        _ => false,
    }
}

/// The classes of `nodes`, a `+` or `-` with nothing to its left (or an
/// operator, relation, opening or comma) read as a sign.
fn classes(nodes: &[Node]) -> Vec<Class> {
    let mut out: Vec<Class> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let mut class = node.class();
        if class == Class::Bin {
            let before = out.iter().rev().find(|&&c| c != Class::Space);
            if before.is_none_or(|&c| {
                matches!(
                    c,
                    Class::Bin
                        | Class::Rel
                        | Class::Open
                        | Class::Punct
                        | Class::Op
                        | Class::Lim
                        | Class::Fn
                )
            }) {
                class = Class::Ord;
            }
        }
        out.push(class);
    }
    out
}

fn delimiters(env: &str) -> (&'static str, &'static str) {
    match env {
        "pmatrix" | "pmatrix*" => ("(", ")"),
        "bmatrix" | "bmatrix*" => ("[", "]"),
        "Bmatrix" => ("{", "}"),
        "vmatrix" => ("|", "|"),
        "Vmatrix" => ("‖", "‖"),
        "cases" | "dcases" => ("{", ""),
        "rcases" => ("", "}"),
        _ => ("", ""),
    }
}

/// Rows of `nodes` split at `\\`, and the cells of each at `&`.
fn split_rows(nodes: &[Node]) -> Vec<Vec<Vec<Node>>> {
    let mut rows = vec![vec![Vec::new()]];
    for node in nodes {
        match node {
            Node::Newline => rows.push(vec![Vec::new()]),
            Node::Amp => rows.last_mut().expect("never empty").push(Vec::new()),
            other => rows
                .last_mut()
                .expect("never empty")
                .last_mut()
                .expect("never empty")
                .push(other.clone()),
        }
    }
    if rows.len() > 1 && rows.last().is_some_and(|row| row.iter().all(Vec::is_empty)) {
        rows.pop();
    }
    rows
}

fn has_rows(nodes: &[Node]) -> bool {
    nodes
        .iter()
        .any(|node| matches!(node, Node::Newline | Node::Amp))
}

/// Math on one line. `tight` leaves out the spaces round operators, for
/// scripts.
fn linear(nodes: &[Node], tight: bool) -> String {
    if has_rows(nodes) {
        return split_rows(nodes)
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| linear(cell, tight))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("; ");
    }
    let classes = classes(nodes);
    let mut out = String::new();
    for (i, node) in nodes.iter().enumerate() {
        let text = linear_node(node);
        if text.is_empty() {
            continue;
        }
        if !tight
            && i > 0
            && !out.is_empty()
            && !out.ends_with(' ')
            && gap(classes[i - 1], classes[i])
        {
            out.push(' ');
        }
        out.push_str(&text);
    }
    out
}

fn bracketed(nodes: &[Node]) -> String {
    let text = linear(nodes, false);
    if simple(nodes) {
        text
    } else {
        format!("({text})")
    }
}

fn linear_node(node: &Node) -> String {
    match node {
        Node::Atom(text, _) => text.clone(),
        Node::Group(inner) => linear(inner, false),
        Node::Frac(over, under) => {
            let (n, d) = (linear(over, true), linear(under, true));
            let vulgar = match (n.as_str(), d.as_str()) {
                ("1", "2") => "½",
                ("1", "3") => "⅓",
                ("2", "3") => "⅔",
                ("1", "4") => "¼",
                ("3", "4") => "¾",
                ("1", "5") => "⅕",
                ("1", "6") => "⅙",
                ("1", "8") => "⅛",
                _ => "",
            };
            if vulgar.is_empty() {
                format!("{}/{}", bracketed(over), bracketed(under))
            } else {
                vulgar.to_owned()
            }
        }
        Node::Binom(n, k) => match (scripted(n, subscript), scripted(k, subscript)) {
            (Some(n), Some(k)) => format!("{n}C{k}"),
            _ => format!("C({}, {})", linear(n, false), linear(k, false)),
        },
        Node::Sqrt(index, inner) => {
            let root = match index.as_deref().map(|index| linear(index, true)).as_deref() {
                None | Some("2") => "√".to_owned(),
                Some("3") => "∛".to_owned(),
                Some("4") => "∜".to_owned(),
                Some(_) => {
                    let index = index.as_deref().unwrap_or_default();
                    scripted(index, superscript).unwrap_or_else(|| linear(index, true)) + "√"
                }
            };
            root + &bracketed(inner)
        }
        Node::Scripts(base, sub, sup) => {
            // A script Unicode cannot write goes after `_` or `^`, in
            // brackets unless it is one character.
            let written = |script: &[Node]| {
                let text = linear(script, true);
                if text.chars().count() == 1 {
                    text
                } else {
                    format!("({text})")
                }
            };
            let mut text = linear_node(base);
            if let Some(sub) = sub {
                text += &scripted(sub, subscript).unwrap_or_else(|| format!("_{}", written(sub)));
            }
            if let Some(sup) = sup {
                text += &scripted(sup, superscript).unwrap_or_else(|| format!("^{}", written(sup)));
            }
            text
        }
        Node::Fenced(open, inner, close) => format!("{open}{}{close}", linear(inner, false)),
        Node::Grid(env, rows) => {
            let (open, close) = delimiters(env);
            let body = rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|cell| linear(cell, false))
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect::<Vec<_>>()
                .join("; ");
            format!("{open}{body}{close}")
        }
        Node::Over(_, base) | Node::Under(_, base) => linear(base, false),
        Node::Boxed(inner) => linear(inner, false),
        Node::Accent(mark, inner) => {
            let text = linear(inner, true);
            if *mark == '\u{305}' || *mark == '\u{332}' {
                text.chars().flat_map(|c| [c, *mark]).collect()
            } else {
                format!("{text}{mark}")
            }
        }
        Node::Newline => "; ".into(),
        Node::Amp => String::new(),
    }
}
