//! Markdown lists and quotes as they are typed, the way a Markdown extension
//! for VS Code handles them: how a line begins, what the next line should
//! begin with, and where a list ends.

/// A list item's marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// `-`, `*` or `+`.
    Bullet(char),
    /// A number and the `.` or `)` after it.
    Number(u64, char),
}

impl Mark {
    /// The marker as written, with the space after it.
    pub fn text(self) -> String {
        match self {
            Mark::Bullet(bullet) => format!("{bullet} "),
            Mark::Number(n, delimiter) => format!("{n}{delimiter} "),
        }
    }

    /// The marker of the item after this one.
    pub fn next(self) -> Self {
        match self {
            Mark::Number(n, delimiter) => Mark::Number(n + 1, delimiter),
            bullet => bullet,
        }
    }
}

/// How a line begins. All of it is ASCII, so its lengths count characters
/// as well as bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lead {
    /// Quote marks and the spaces around them: `> `, `> > `.
    pub quote: String,
    /// Spaces or tabs after the quote marks: before the list marker, or
    /// before the text on a line that is not a list item.
    pub indent: String,
    pub mark: Option<Mark>,
    /// The task box after the marker as written, `[ ] ` or `[x] `.
    pub task: String,
    /// Where the text begins.
    pub len: usize,
}

impl Lead {
    /// Where the list marker ends and the task box, if any, begins.
    pub fn mark_end(&self) -> usize {
        self.len - self.task.len()
    }

    /// How far in the list marker stands.
    pub fn level(&self) -> usize {
        width(&self.indent)
    }
}

pub fn lead(line: &str) -> Lead {
    let bytes = line.as_bytes();
    let blank = |i: usize| matches!(bytes.get(i), Some(b' ' | b'\t'));
    let mut quote_end = 0;
    loop {
        let mut i = quote_end;
        while blank(i) {
            i += 1;
        }
        if bytes.get(i) != Some(&b'>') {
            break;
        }
        i += 1;
        if bytes.get(i) == Some(&b' ') {
            i += 1;
        }
        quote_end = i;
    }
    let mut indent_end = quote_end;
    while blank(indent_end) {
        indent_end += 1;
    }
    let (mark, mark_end) = match marker(&line[indent_end..]) {
        Some((mark, len)) => (Some(mark), indent_end + len),
        None => (None, indent_end),
    };
    let mut task = "";
    if mark.is_some() {
        let rest = &line[mark_end..];
        if let Some(after) = ["[ ]", "[x]", "[X]"]
            .iter()
            .find_map(|task| rest.strip_prefix(task))
        {
            if after.is_empty() {
                task = &rest[..3];
            } else if after.starts_with(' ') {
                task = &rest[..4];
            }
        }
    }
    Lead {
        quote: line[..quote_end].to_owned(),
        indent: line[quote_end..indent_end].to_owned(),
        mark,
        task: task.to_owned(),
        len: mark_end + task.len(),
    }
}

/// The list marker at the start of `text`, and its length with the space
/// after it.
fn marker(text: &str) -> Option<(Mark, usize)> {
    let bytes = text.as_bytes();
    match *bytes.first()? {
        bullet @ (b'-' | b'*' | b'+') => {
            // `- - -` and `* * *` are rules, not lists.
            let marks = text.chars().filter(|&c| c == char::from(bullet)).count();
            let rule = bullet != b'+'
                && marks >= 3
                && text
                    .chars()
                    .all(|c| c == char::from(bullet) || c == ' ' || c == '\t');
            (bytes.get(1) == Some(&b' ') && !rule).then_some((Mark::Bullet(char::from(bullet)), 2))
        }
        b'0'..=b'9' => {
            let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
            let delimiter = *bytes.get(digits)?;
            let number = text[..digits].parse().ok()?;
            (digits <= 9
                && matches!(delimiter, b'.' | b')')
                && bytes.get(digits + 1) == Some(&b' '))
            .then_some((Mark::Number(number, char::from(delimiter)), digits + 2))
        }
        _ => None,
    }
}

/// How far in an indent reaches, a tab counting as four spaces.
pub fn width(indent: &str) -> usize {
    indent.chars().map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

/// The spaces and tabs a line begins with.
pub fn leading_space(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// One quote level fewer: `> > ` becomes `> `, and `> ` nothing.
pub fn unquote(quote: &str) -> String {
    match quote.rfind('>') {
        Some(at) if quote[..at].contains('>') => quote[..at].to_owned(),
        _ => String::new(),
    }
}

/// Whether `row` lies inside a fenced code block, where nothing is a list.
pub fn in_code(lines: &[String], row: usize) -> bool {
    let mut open: Option<(u8, usize)> = None;
    for line in &lines[..row.min(lines.len())] {
        let text = line.trim_start();
        let Some(&fence @ (b'`' | b'~')) = text.as_bytes().first() else {
            continue;
        };
        let run = text.bytes().take_while(|&b| b == fence).count();
        if run < 3 {
            continue;
        }
        match open {
            None => open = Some((fence, run)),
            Some((kind, len)) if kind == fence && run >= len && text[run..].trim().is_empty() => {
                open = None;
            }
            _ => {}
        }
    }
    open.is_some()
}

/// The list items above `row`, nearest first, as long as the list goes on:
/// blank lines and the text under an item are passed over, and the walk
/// ends at a line outside the quote or at text that is not part of a list.
pub fn items_above<'a>(
    lines: &'a [String],
    row: usize,
    quote: &'a str,
) -> impl Iterator<Item = (usize, Lead)> + 'a {
    (0..row)
        .rev()
        .filter(|&i| !lines[i].trim().is_empty())
        .map(|i| (i, lead(&lines[i])))
        .take_while(move |(_, lead)| {
            lead.quote == quote && (lead.mark.is_some() || !lead.indent.is_empty())
        })
        .filter(|(_, lead)| lead.mark.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leads_are_read_as_markdown_reads_them() {
        let item = lead("- hoge");
        assert_eq!(
            (item.mark, item.len, item.indent.as_str()),
            (Some(Mark::Bullet('-')), 2, "")
        );
        let nested = lead("    12) twelve");
        assert_eq!(nested.mark, Some(Mark::Number(12, ')')));
        assert_eq!((nested.level(), nested.len), (4, 8));
        let task = lead("* [x] done");
        assert_eq!(
            (task.task.as_str(), task.len, task.mark_end()),
            ("[x] ", 6, 2)
        );
        let quoted = lead("> > - deep");
        assert_eq!((quoted.quote.as_str(), quoted.len), ("> > ", 6));
        assert_eq!(lead("> just a quote").mark, None);
        for not_a_list in [
            "-hoge",
            "---",
            "- - -",
            "* * *",
            "**bold**",
            "1.5 litres",
            "#1. no",
        ] {
            assert_eq!(lead(not_a_list).mark, None, "{not_a_list}");
        }
        assert_eq!(unquote("> > "), "> ");
        assert_eq!(unquote("> "), "");
    }

    #[test]
    fn code_fences_hold_no_lists() {
        // A fence closes only on one at least as long as itself.
        let lines: Vec<String> = ["- a", "````", "- b", "```", "````", "- c"]
            .into_iter()
            .map(String::from)
            .collect();
        assert!(!in_code(&lines, 0));
        assert!(in_code(&lines, 2));
        assert!(in_code(&lines, 4));
        assert!(!in_code(&lines, 5));
    }
}
