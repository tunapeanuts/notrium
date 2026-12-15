//! TeX math set in the terminal, for `$…$` and `$$…$$` in the preview.
//!
//! Math within a line is set on that line in Unicode: Greek letters and
//! operators as their own characters, simple scripts as superscript and
//! subscript characters, fractions with a slash. Math on its own lines is
//! laid out in two dimensions: fractions stacked over a rule, limits above
//! and below sums, roots under a bar, tall brackets round tall contents, and
//! matrices, cases and aligned equations in columns.

use unicode_width::UnicodeWidthStr;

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
            | "mathit" | "mathsf" | "mathtt" => Node::Group(restyle(name, self.argument())),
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

/// A relation struck through.
fn negate(text: &str) -> String {
    match text {
        "=" => "≠",
        "∈" => "∉",
        "<" => "≮",
        ">" => "≯",
        "≤" => "≰",
        "≥" => "≱",
        "⊂" => "⊄",
        "⊆" => "⊈",
        "≡" => "≢",
        "∼" => "≁",
        "≈" => "≉",
        "∃" => "∄",
        _ => return format!("{text}\u{338}"),
    }
    .to_owned()
}

/// Letters in the faces Unicode has whole: blackboard bold, script and
/// fraktur capitals. Other faces keep the letters as they are.
fn restyle(face: &str, nodes: Vec<Node>) -> Vec<Node> {
    let swap = |c: char| -> char {
        let table: &[(char, char)] = match face {
            "mathbb" => &[
                ('C', 'ℂ'),
                ('H', 'ℍ'),
                ('N', 'ℕ'),
                ('P', 'ℙ'),
                ('Q', 'ℚ'),
                ('R', 'ℝ'),
                ('Z', 'ℤ'),
            ],
            "mathcal" | "mathscr" => &[
                ('B', 'ℬ'),
                ('E', 'ℰ'),
                ('F', 'ℱ'),
                ('H', 'ℋ'),
                ('I', 'ℐ'),
                ('L', 'ℒ'),
                ('M', 'ℳ'),
                ('R', 'ℛ'),
            ],
            "mathfrak" => &[('C', 'ℭ'), ('H', 'ℌ'), ('I', 'ℑ'), ('R', 'ℜ'), ('Z', 'ℨ')],
            _ => &[],
        };
        table
            .iter()
            .find(|(from, _)| *from == c)
            .map_or(c, |(_, to)| *to)
    };
    nodes
        .into_iter()
        .map(|node| match node {
            Node::Atom(text, class) => Node::Atom(text.chars().map(swap).collect(), class),
            Node::Group(inner) => Node::Group(restyle(face, inner)),
            other => other,
        })
        .collect()
}

fn symbol(name: &str) -> Option<(&'static str, Class)> {
    use Class::*;
    Some(match name {
        // Greek.
        "alpha" => ("α", Ord),
        "beta" => ("β", Ord),
        "gamma" => ("γ", Ord),
        "delta" => ("δ", Ord),
        "epsilon" => ("ϵ", Ord),
        "varepsilon" => ("ε", Ord),
        "zeta" => ("ζ", Ord),
        "eta" => ("η", Ord),
        "theta" => ("θ", Ord),
        "vartheta" => ("ϑ", Ord),
        "iota" => ("ι", Ord),
        "kappa" => ("κ", Ord),
        "lambda" => ("λ", Ord),
        "mu" => ("μ", Ord),
        "nu" => ("ν", Ord),
        "xi" => ("ξ", Ord),
        "omicron" => ("ο", Ord),
        "pi" => ("π", Ord),
        "varpi" => ("ϖ", Ord),
        "rho" => ("ρ", Ord),
        "varrho" => ("ϱ", Ord),
        "sigma" => ("σ", Ord),
        "varsigma" => ("ς", Ord),
        "tau" => ("τ", Ord),
        "upsilon" => ("υ", Ord),
        "phi" => ("ϕ", Ord),
        "varphi" => ("φ", Ord),
        "chi" => ("χ", Ord),
        "psi" => ("ψ", Ord),
        "omega" => ("ω", Ord),
        "Gamma" => ("Γ", Ord),
        "Delta" => ("Δ", Ord),
        "Theta" => ("Θ", Ord),
        "Lambda" => ("Λ", Ord),
        "Xi" => ("Ξ", Ord),
        "Pi" => ("Π", Ord),
        "Sigma" => ("Σ", Ord),
        "Upsilon" => ("Υ", Ord),
        "Phi" => ("Φ", Ord),
        "Psi" => ("Ψ", Ord),
        "Omega" => ("Ω", Ord),
        // Large operators.
        "sum" => ("∑", Op),
        "prod" => ("∏", Op),
        "coprod" => ("∐", Op),
        "bigcup" => ("⋃", Op),
        "bigcap" => ("⋂", Op),
        "bigoplus" => ("⨁", Op),
        "bigotimes" => ("⨂", Op),
        "bigvee" => ("⋁", Op),
        "bigwedge" => ("⋀", Op),
        "bigsqcup" => ("⨆", Op),
        "int" => ("∫", Int),
        "iint" => ("∬", Int),
        "iiint" => ("∭", Int),
        "oint" => ("∮", Int),
        // Functions.
        "sin" => ("sin", Fn),
        "cos" => ("cos", Fn),
        "tan" => ("tan", Fn),
        "cot" => ("cot", Fn),
        "sec" => ("sec", Fn),
        "csc" => ("csc", Fn),
        "arcsin" => ("arcsin", Fn),
        "arccos" => ("arccos", Fn),
        "arctan" => ("arctan", Fn),
        "sinh" => ("sinh", Fn),
        "cosh" => ("cosh", Fn),
        "tanh" => ("tanh", Fn),
        "coth" => ("coth", Fn),
        "log" => ("log", Fn),
        "ln" => ("ln", Fn),
        "lg" => ("lg", Fn),
        "exp" => ("exp", Fn),
        "det" => ("det", Fn),
        "dim" => ("dim", Fn),
        "ker" => ("ker", Fn),
        "hom" => ("hom", Fn),
        "arg" => ("arg", Fn),
        "deg" => ("deg", Fn),
        "gcd" => ("gcd", Fn),
        "Pr" => ("Pr", Fn),
        "lim" => ("lim", Lim),
        "limsup" => ("lim sup", Lim),
        "liminf" => ("lim inf", Lim),
        "max" => ("max", Lim),
        "min" => ("min", Lim),
        "sup" => ("sup", Lim),
        "inf" => ("inf", Lim),
        "argmax" => ("argmax", Lim),
        "argmin" => ("argmin", Lim),
        "mod" | "bmod" => ("mod", Bin),
        // Relations.
        "leq" | "le" => ("≤", Rel),
        "geq" | "ge" => ("≥", Rel),
        "leqq" => ("≦", Rel),
        "geqq" => ("≧", Rel),
        "neq" | "ne" => ("≠", Rel),
        "approx" => ("≈", Rel),
        "equiv" => ("≡", Rel),
        "sim" => ("∼", Rel),
        "simeq" => ("≃", Rel),
        "cong" => ("≅", Rel),
        "propto" => ("∝", Rel),
        "ll" => ("≪", Rel),
        "gg" => ("≫", Rel),
        "in" => ("∈", Rel),
        "notin" => ("∉", Rel),
        "ni" => ("∋", Rel),
        "subset" => ("⊂", Rel),
        "subseteq" => ("⊆", Rel),
        "supset" => ("⊃", Rel),
        "supseteq" => ("⊇", Rel),
        "sqsubseteq" => ("⊑", Rel),
        "to" | "rightarrow" => ("→", Rel),
        "leftarrow" | "gets" => ("←", Rel),
        "Rightarrow" => ("⇒", Rel),
        "Leftarrow" => ("⇐", Rel),
        "leftrightarrow" => ("↔", Rel),
        "Leftrightarrow" => ("⇔", Rel),
        "iff" | "Longleftrightarrow" => ("⟺", Rel),
        "implies" | "Longrightarrow" => ("⟹", Rel),
        "impliedby" | "Longleftarrow" => ("⟸", Rel),
        "longrightarrow" => ("⟶", Rel),
        "longleftarrow" => ("⟵", Rel),
        "mapsto" => ("↦", Rel),
        "hookrightarrow" => ("↪", Rel),
        "uparrow" => ("↑", Rel),
        "downarrow" => ("↓", Rel),
        "nearrow" => ("↗", Rel),
        "searrow" => ("↘", Rel),
        "rightleftharpoons" => ("⇌", Rel),
        "perp" => ("⊥", Rel),
        "parallel" => ("∥", Rel),
        "mid" => ("∣", Rel),
        "models" => ("⊨", Rel),
        "vdash" => ("⊢", Rel),
        "coloneqq" => ("≔", Rel),
        "doteq" => ("≐", Rel),
        "triangleq" => ("≜", Rel),
        "asymp" => ("≍", Rel),
        "prec" => ("≺", Rel),
        "succ" => ("≻", Rel),
        "preceq" => ("⪯", Rel),
        "succeq" => ("⪰", Rel),
        // Binary operators.
        "pm" => ("±", Bin),
        "mp" => ("∓", Bin),
        "times" => ("×", Bin),
        "div" => ("÷", Bin),
        "cdot" => ("·", Bin),
        "ast" => ("∗", Bin),
        "star" => ("⋆", Bin),
        "circ" => ("∘", Bin),
        "bullet" => ("•", Bin),
        "cap" => ("∩", Bin),
        "cup" => ("∪", Bin),
        "setminus" => ("∖", Bin),
        "wedge" | "land" => ("∧", Bin),
        "vee" | "lor" => ("∨", Bin),
        "oplus" => ("⊕", Bin),
        "ominus" => ("⊖", Bin),
        "otimes" => ("⊗", Bin),
        "odot" => ("⊙", Bin),
        "sqcup" => ("⊔", Bin),
        "sqcap" => ("⊓", Bin),
        "uplus" => ("⊎", Bin),
        "diamond" => ("⋄", Bin),
        "triangleleft" => ("◁", Bin),
        "triangleright" => ("▷", Bin),
        // Delimiters.
        "langle" => ("⟨", Open),
        "rangle" => ("⟩", Close),
        "lceil" => ("⌈", Open),
        "rceil" => ("⌉", Close),
        "lfloor" => ("⌊", Open),
        "rfloor" => ("⌋", Close),
        "lvert" => ("|", Open),
        "rvert" => ("|", Close),
        "lVert" => ("‖", Open),
        "rVert" => ("‖", Close),
        "vert" => ("|", Ord),
        "Vert" => ("‖", Ord),
        "lbrack" => ("[", Open),
        "rbrack" => ("]", Close),
        "colon" => (":", Punct),
        // Everything else.
        "infty" => ("∞", Ord),
        "partial" => ("∂", Ord),
        "nabla" => ("∇", Ord),
        "forall" => ("∀", Ord),
        "exists" => ("∃", Ord),
        "nexists" => ("∄", Ord),
        "emptyset" | "varnothing" => ("∅", Ord),
        "neg" | "lnot" => ("¬", Ord),
        "hbar" => ("ℏ", Ord),
        "ell" => ("ℓ", Ord),
        "Re" => ("ℜ", Ord),
        "Im" => ("ℑ", Ord),
        "aleph" => ("ℵ", Ord),
        "wp" => ("℘", Ord),
        "prime" => ("′", Ord),
        "angle" => ("∠", Ord),
        "triangle" => ("△", Ord),
        "square" | "Box" => ("□", Ord),
        "therefore" => ("∴", Ord),
        "because" => ("∵", Ord),
        "ldots" | "dots" | "dotsc" | "dotsb" => ("…", Ord),
        "cdots" => ("⋯", Ord),
        "vdots" => ("⋮", Ord),
        "ddots" => ("⋱", Ord),
        "top" => ("⊤", Ord),
        "bot" => ("⊥", Ord),
        "degree" => ("°", Ord),
        "dagger" => ("†", Ord),
        "ddagger" => ("‡", Ord),
        "checkmark" => ("✓", Ord),
        "imath" => ("ı", Ord),
        "jmath" => ("ȷ", Ord),
        "surd" => ("√", Ord),
        "backslash" => ("\\", Ord),
        "S" => ("§", Ord),
        "clubsuit" => ("♣", Ord),
        "diamondsuit" => ("♢", Ord),
        "heartsuit" => ("♡", Ord),
        "spadesuit" => ("♠", Ord),
        _ => return None,
    })
}

fn superscript(c: char) -> Option<char> {
    Some(match c {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '−' | '-' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'a' => 'ᵃ',
        'b' => 'ᵇ',
        'c' => 'ᶜ',
        'd' => 'ᵈ',
        'e' => 'ᵉ',
        'f' => 'ᶠ',
        'g' => 'ᵍ',
        'h' => 'ʰ',
        'i' => 'ⁱ',
        'j' => 'ʲ',
        'k' => 'ᵏ',
        'l' => 'ˡ',
        'm' => 'ᵐ',
        'n' => 'ⁿ',
        'o' => 'ᵒ',
        'p' => 'ᵖ',
        'r' => 'ʳ',
        's' => 'ˢ',
        't' => 'ᵗ',
        'u' => 'ᵘ',
        'v' => 'ᵛ',
        'w' => 'ʷ',
        'x' => 'ˣ',
        'y' => 'ʸ',
        'z' => 'ᶻ',
        'A' => 'ᴬ',
        'B' => 'ᴮ',
        'D' => 'ᴰ',
        'E' => 'ᴱ',
        'G' => 'ᴳ',
        'H' => 'ᴴ',
        'I' => 'ᴵ',
        'J' => 'ᴶ',
        'K' => 'ᴷ',
        'L' => 'ᴸ',
        'M' => 'ᴹ',
        'N' => 'ᴺ',
        'O' => 'ᴼ',
        'P' => 'ᴾ',
        'R' => 'ᴿ',
        'T' => 'ᵀ',
        'U' => 'ᵁ',
        'V' => 'ⱽ',
        'W' => 'ᵂ',
        'α' => 'ᵅ',
        'β' => 'ᵝ',
        'γ' => 'ᵞ',
        'δ' => 'ᵟ',
        'ε' | 'ϵ' => 'ᵋ',
        'θ' => 'ᶿ',
        'φ' | 'ϕ' => 'ᵠ',
        'χ' => 'ᵡ',
        '′' => '′',
        '∗' => '*',
        ',' => ',',
        _ => return None,
    })
}

fn subscript(c: char) -> Option<char> {
    Some(match c {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '−' | '-' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'h' => 'ₕ',
        'i' => 'ᵢ',
        'j' => 'ⱼ',
        'k' => 'ₖ',
        'l' => 'ₗ',
        'm' => 'ₘ',
        'n' => 'ₙ',
        'o' => 'ₒ',
        'p' => 'ₚ',
        'r' => 'ᵣ',
        's' => 'ₛ',
        't' => 'ₜ',
        'u' => 'ᵤ',
        'v' => 'ᵥ',
        'x' => 'ₓ',
        'β' => 'ᵦ',
        'γ' => 'ᵧ',
        'ρ' => 'ᵨ',
        'φ' | 'ϕ' => 'ᵩ',
        'χ' => 'ᵪ',
        ',' => ',',
        _ => return None,
    })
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

/// Lines of math, all as wide as each other, and the line the rest of a
/// formula lines up with.
#[derive(Clone, Debug)]
struct Block {
    rows: Vec<String>,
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
fn layout(nodes: &[Node], tight: bool) -> Block {
    if has_rows(nodes) {
        let rows = split_rows(nodes);
        let aligned = rows.iter().any(|row| row.len() > 1);
        return grid(if aligned { "aligned" } else { "gather" }, &rows);
    }
    let classes = classes(nodes);
    let mut blocks = Vec::new();
    let mut last: Option<Class> = None;
    for (node, &class) in nodes.iter().zip(&classes) {
        let block = layout_node(node, tight);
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
        Node::Sqrt(index, inner) => {
            let inner = layout(inner, tight);
            let root = match index.as_deref().map(|index| linear(index, true)).as_deref() {
                None | Some("2") => "√".to_owned(),
                Some("3") => "∛".to_owned(),
                Some("4") => "∜".to_owned(),
                Some(_) => {
                    let index = index.as_deref().unwrap_or_default();
                    scripted(index, superscript).unwrap_or_else(|| linear(index, true)) + "√"
                }
            };
            let lead = width(&root);
            let mut rows = vec![format!("{}{}", " ".repeat(lead), "_".repeat(inner.width))];
            let last = inner.height() - 1;
            for (r, row) in inner.rows.iter().enumerate() {
                let edge = if r == last {
                    root.clone()
                } else {
                    format!("{}│", " ".repeat(lead - 1))
                };
                rows.push(format!("{edge}{}", padded(row, 0, inner.width)));
            }
            Block {
                rows,
                base: inner.base + 1,
                width: lead + inner.width,
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn math_in_a_line_is_set_in_unicode() {
        let cases = [
            ("E = mc^2", "E = mc²"),
            ("a^2+b^2=c^2", "a² + b² = c²"),
            ("x_i", "xᵢ"),
            ("x_{n+1}", "xₙ₊₁"),
            ("\\alpha+\\beta\\leq\\gamma", "α + β ≤ γ"),
            ("\\frac{1}{2}", "½"),
            ("\\frac{a+b}{c}", "(a + b)/c"),
            ("\\sqrt{2}", "√2"),
            ("\\sqrt{x+1}", "√(x + 1)"),
            ("e^{i\\pi}", "e^(iπ)"),
            ("-x", "−x"),
            ("f(x) = -1", "f(x) = −1"),
            ("\\sum_{i=1}^{n} i", "∑ᵢ₌₁ⁿ i"),
            ("\\mathbb{R}^n", "ℝⁿ"),
            ("\\sin x", "sin x"),
            ("x \\in A", "x ∈ A"),
            ("\\text{if } x > 0", "if x > 0"),
            ("\\vec{v}", "v\u{20D7}"),
            ("A^T", "Aᵀ"),
            ("\\binom{n}{k}", "ₙCₖ"),
            ("\\lim_{x \\to 0}", "lim_(x→0)"),
            ("\\unknown", "\\unknown"),
            ("a \\not= b", "a ≠ b"),
        ];
        for (tex, set) in cases {
            assert_eq!(inline(tex), set, "{tex}");
        }
    }

    #[test]
    fn display_math_stacks_fractions_and_limits() {
        assert_eq!(display("\\frac{a+b}{2}"), [" a + b", "───────", "   2"]);
        assert_eq!(display("x = \\frac{1}{2}"), ["     1", "x = ───", "     2"]);
        assert_eq!(
            display("\\sum_{i=1}^{n} i"),
            [" n", " ∑  i", "i=1"].map(str::trim_end)
        );
        assert_eq!(display("\\sqrt{x}"), [" _", "√x"]);
        assert_eq!(display("e^{i\\pi}"), [" iπ", "e"]);
        // Tall brackets grow round tall contents.
        assert_eq!(
            display("\\left(\\frac{a}{b}\\right)"),
            ["⎛ a ⎞", "⎜───⎟", "⎝ b ⎠"]
        );
    }

    #[test]
    fn environments_set_their_cells_in_columns() {
        assert_eq!(
            display("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}"),
            ["⎛ a  b ⎞", "⎝ c  d ⎠"]
        );
        assert_eq!(
            display("\\begin{aligned} x &= 1 \\\\ yy &= 22 \\end{aligned}"),
            [" x = 1", "yy = 22"]
        );
        assert_eq!(
            display("|x| = \\begin{cases} x & x \\ge 0 \\\\ -x & x < 0 \\end{cases}"),
            ["|x| = ⎧ x   x ≥ 0", "      ⎩ −x  x < 0"]
        );
        // Rows at the top level line up like `aligned`.
        assert_eq!(display("a &= b \\\\ cc &= d"), [" a = b", "cc = d"]);
    }

    #[test]
    fn broken_input_still_sets_something() {
        for tex in [
            "",
            "}",
            "\\frac{",
            "x^",
            "\\left(",
            "\\begin{matrix} a &",
            "\\sqrt[",
            "{{{",
        ] {
            let _ = inline(tex);
            let _ = display(tex);
        }
    }
}
