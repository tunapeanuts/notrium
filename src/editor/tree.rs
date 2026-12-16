//! Trees drawn in box lines, the way `tree` prints a folder, kept right as
//! they are typed. `|-- ` and a space start a branch; on a branch, Enter
//! grows the next one beside it, Tab takes a branch one level in and
//! Shift+Tab brings it out. Whatever changes, every line of the tree is
//! drawn again: `├──` for a branch with more after it at its level, `└──`
//! for the last, and `│` down every level that goes on below.
//!
//! Outside a code block a Markdown reader would run a tree's lines into one
//! paragraph and close up its columns, so a new tree begun there is fenced
//! with its root; and ending a tree that closes its code block steps out
//! below the fence.

use super::{Editor, byte_index, char_len, list};

/// A level that goes on below this line.
const PIPE: &str = "│   ";
/// A level that has ended above this line.
const GAP: &str = "    ";
/// A branch with more after it.
const TEE: &str = "├── ";
/// The last branch at its level.
const ELBOW: &str = "└── ";
/// What can be typed, followed by a space, to start a branch.
const STARTS: [&str; 3] = ["|--", "`--", "+--"];
/// The fence put round a tree begun outside a code block.
const FENCE: &str = "```";

/// How deep a tree line's branch stands: how many columns of `│` or blank
/// come before its `├──` or `└──`. Each column and the branch are four
/// characters, so its text begins at `4 * (depth + 1)`. `tree` puts no-break
/// spaces in its columns, and those are read as spaces. None for a line that
/// is not a branch.
pub fn depth(line: &str) -> Option<usize> {
    let blank = |c: char| c == ' ' || c == '\u{a0}';
    let chars: Vec<char> = line.chars().take(4 * 32).collect();
    for (depth, unit) in chars.chunks(4).enumerate() {
        match *unit {
            ['├' | '└', '─', '─', last] if blank(last) => return Some(depth),
            [first, a, b, c]
                if (first == '│' || blank(first)) && blank(a) && blank(b) && blank(c) => {}
            _ => return None,
        }
    }
    None
}

/// Whether `line` could be the root a tree hangs from, such as `notes/`:
/// text with no Markdown of its own at its start.
fn root(line: &str) -> bool {
    let lead = list::lead(line);
    !line.trim().is_empty()
        && lead.len == 0
        && depth(line).is_none()
        && !line.starts_with(['#', '|', '`', '~'])
}

/// The first and last row of the tree that `row` is a branch of: the run of
/// branch lines around it.
fn extent(lines: &[String], row: usize) -> Option<(usize, usize)> {
    depth(lines.get(row)?)?;
    let first = (0..row)
        .rev()
        .take_while(|&i| depth(&lines[i]).is_some())
        .last()
        .unwrap_or(row);
    let last = (row + 1..lines.len())
        .take_while(|&i| depth(&lines[i]).is_some())
        .last()
        .unwrap_or(row);
    Some((first, last))
}

/// The tree's lines drawn again from their depths, each branch no more than
/// one level in from the one above it, and the text after each branch kept.
pub fn redraw(tree: &[String]) -> Vec<String> {
    let mut depths: Vec<usize> = tree.iter().map(|line| depth(line).unwrap_or(0)).collect();
    for i in 1..depths.len() {
        depths[i] = depths[i].min(depths[i - 1] + 1);
    }
    // Whether the level `level` goes on below line `i`: a later branch
    // stands at it before any stands further out.
    let goes_on = |i: usize, level: usize| {
        depths[i + 1..]
            .iter()
            .take_while(|&&d| d >= level)
            .any(|&d| d == level)
    };
    tree.iter()
        .enumerate()
        .map(|(i, line)| {
            let old = depth(line).unwrap_or(0);
            let text: String = line.chars().skip(4 * (old + 1)).collect();
            let mut drawn: String = (0..depths[i])
                .map(|level| if goes_on(i, level) { PIPE } else { GAP })
                .collect();
            drawn += if goes_on(i, depths[i]) { TEE } else { ELBOW };
            drawn + &text
        })
        .collect()
}

impl Editor {
    /// Draws the tree around `row` again, if it is in one, keeping the
    /// cursor on the same character of its text.
    fn retree(&mut self, row: usize) {
        let Some((first, last)) = extent(&self.lines, row) else {
            return;
        };
        let drawn = redraw(&self.lines[first..=last]);
        for (i, line) in (first..=last).zip(drawn) {
            if i == self.row {
                let (old, new) = (
                    depth(&self.lines[i]).unwrap_or(0),
                    depth(&line).unwrap_or(0),
                );
                if self.col >= 4 * (old + 1) {
                    self.col = self.col + 4 * new - 4 * old;
                }
            }
            self.lines[i] = line;
        }
    }

    /// Puts the branch on `row` at `depth`, its text kept; [`Self::retree`]
    /// then draws its columns.
    fn set_depth(&mut self, row: usize, depth: usize) {
        let old = self::depth(&self.lines[row]).unwrap_or(0);
        let text: String = self.lines[row].chars().skip(4 * (old + 1)).collect();
        self.lines[row] = GAP.repeat(depth) + ELBOW + &text;
        if row == self.row && self.col >= 4 * (old + 1) {
            self.col = self.col + 4 * depth - 4 * old;
        }
    }

    /// Typing a space after `|--` (or `` `-- `` or `+--`), with nothing but
    /// the columns of a tree before it, starts a branch there.
    pub(super) fn start_branch(&mut self) -> bool {
        let before: String = self.lines[self.row].chars().take(self.col).collect();
        let Some(columns) = STARTS.iter().find_map(|start| before.strip_suffix(start)) else {
            return false;
        };
        let depth = char_len(columns) / 4;
        if !char_len(columns).is_multiple_of(4)
            || self::depth(&format!("{columns}{ELBOW}")) != Some(depth)
        {
            return false;
        }
        self.checkpoint_insert();
        let end = byte_index(&self.lines[self.row], self.col);
        self.lines[self.row].replace_range(columns.len()..end, ELBOW);
        self.col = 4 * (depth + 1);
        self.fence();
        self.retree(self.row);
        self.mark_changed();
        true
    }

    /// Fences the branch just begun on the cursor's line, and the root on
    /// the line above it if there is one, when it starts a tree outside a
    /// code block.
    fn fence(&mut self) {
        let row = self.row;
        let branch = |i: Option<usize>| i.and_then(|i| self.lines.get(i)).and_then(|l| depth(l));
        if list::in_code(&self.lines, row)
            || branch(row.checked_sub(1)).is_some()
            || branch(Some(row + 1)).is_some()
        {
            return;
        }
        let first = match row.checked_sub(1) {
            Some(above) if root(&self.lines[above]) => above,
            _ => row,
        };
        self.lines.insert(row + 1, FENCE.into());
        self.lines.insert(first, FENCE.into());
        self.row += 1;
    }

    /// After a tree ends on the empty line at the cursor: if that line is
    /// the last in its code block, the cursor steps out below the fence,
    /// and a fence left round no branch, its root at most, is taken away.
    fn leave_fence(&mut self) {
        let row = self.row;
        let code = |lines: &[String], i: usize| list::in_code(lines, i);
        let closes =
            row + 1 < self.lines.len() && code(&self.lines, row + 1) && !code(&self.lines, row + 2);
        if !closes || !self.lines[row].is_empty() {
            return;
        }
        self.lines.remove(row);
        // The closing fence is on `row` now, its opening the nearest line
        // above that is not inside the block.
        let open = (0..row).rev().find(|&i| !code(&self.lines, i)).unwrap_or(0);
        let mut after = row + 1;
        let inside = open + 1..row;
        if inside.len() <= 1 && inside.into_iter().all(|i| depth(&self.lines[i]).is_none()) {
            // No branch is left, only a root if that: the fence goes too.
            self.lines.remove(row);
            self.lines.remove(open);
            after = row - 1;
        }
        if self
            .lines
            .get(after)
            .is_none_or(|line| !line.trim().is_empty())
        {
            self.lines.insert(after, String::new());
        }
        self.row = after;
        self.col = 0;
    }

    /// Enter on a branch, after its `├── `: the text after the cursor goes
    /// to a new branch beside it. On a branch with no text, Enter steps it
    /// out one level, or at the top level ends the tree there.
    pub(super) fn enter_branch(&mut self) -> bool {
        let Some(depth) = depth(&self.lines[self.row]) else {
            return false;
        };
        let lead = 4 * (depth + 1);
        if self.col < lead {
            return false;
        }
        self.checkpoint_insert();
        let line = &self.lines[self.row];
        if line.chars().skip(lead).all(char::is_whitespace) {
            if depth > 0 {
                self.set_depth(self.row, depth - 1);
                self.retree(self.row);
            } else {
                self.lines[self.row].clear();
                self.col = 0;
                if self.row > 0 {
                    self.retree(self.row - 1);
                }
                self.retree(self.row + 1);
                self.leave_fence();
            }
            self.mark_changed();
            return true;
        }
        let byte = byte_index(line, self.col);
        let tail = self.lines[self.row].split_off(byte);
        let tail = tail.trim_start_matches([' ', '\u{a0}']);
        self.lines
            .insert(self.row + 1, GAP.repeat(depth) + ELBOW + tail);
        self.row += 1;
        self.col = lead;
        self.retree(self.row);
        self.mark_changed();
        true
    }

    /// Tab or Shift+Tab on a branch: one level in, under the branch above,
    /// or one level out. A branch with nowhere to go stays, and the key
    /// does nothing else.
    pub(super) fn shift_branch(&mut self, deeper: bool) -> bool {
        let Some(depth) = depth(&self.lines[self.row]) else {
            return false;
        };
        let above = self
            .row
            .checked_sub(1)
            .and_then(|row| self::depth(&self.lines[row]));
        let to = match (deeper, above) {
            (true, Some(above)) if depth <= above => depth + 1,
            (false, _) if depth > 0 => depth - 1,
            _ => return true,
        };
        self.checkpoint_insert();
        self.set_depth(self.row, to);
        self.retree(self.row);
        self.mark_changed();
        true
    }

    /// Backspace right after a branch's `├── `: steps it out one level, or
    /// at the top level takes the branch off and leaves its text.
    pub(super) fn backspace_branch(&mut self) -> bool {
        let Some(depth) = depth(&self.lines[self.row]) else {
            return false;
        };
        if self.col != 4 * (depth + 1) {
            return false;
        }
        if depth > 0 {
            return self.shift_branch(false);
        }
        self.checkpoint_insert();
        let end = byte_index(&self.lines[self.row], 4);
        self.lines[self.row].replace_range(..end, "");
        self.col = 0;
        if self.row > 0 {
            self.retree(self.row - 1);
        }
        self.retree(self.row + 1);
        self.mark_changed();
        true
    }

    /// `o` or `O` on a branch opens a new branch beside it, after it or
    /// before it.
    pub(super) fn open_branch(&mut self, after: bool) -> bool {
        let Some(depth) = depth(&self.lines[self.row]) else {
            return false;
        };
        self.checkpoint();
        if after {
            self.row += 1;
        }
        self.lines.insert(self.row, GAP.repeat(depth) + ELBOW);
        self.col = 4 * (depth + 1);
        self.retree(self.row);
        self.mark_changed();
        self.enter_insert_after_change();
        true
    }

    /// After lines are taken out above `row`, the tree they were in is drawn
    /// again around where they were.
    pub(super) fn retree_near(&mut self, row: usize) {
        if row > 0 {
            self.retree(row - 1);
        }
        self.retree(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Mode;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    /// An editor on `body` in Insert mode, the cursor at the end of `row`.
    fn typing(body: &str, row: usize) -> Editor {
        let mut editor = Editor::new(body);
        editor.row = row;
        editor.col = char_len(&editor.lines[row]);
        editor.mode = Mode::Insert;
        editor
    }

    /// Types `text`: a newline is Enter, a tab Tab, `\u{1}` Shift+Tab and
    /// a backspace Backspace.
    fn type_in(editor: &mut Editor, text: &str) {
        for ch in text.chars() {
            editor.handle_key(match ch {
                '\n' => KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
                '\t' => KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
                '\u{1}' => KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT),
                '\u{8}' => KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE),
                ch => KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE),
            });
        }
    }

    #[test]
    fn branches_are_read_with_their_columns() {
        assert_eq!(depth("├── a"), Some(0));
        assert_eq!(depth("└── "), Some(0));
        assert_eq!(depth("│   ├── b"), Some(1));
        assert_eq!(depth("    │   └── c"), Some(2));
        // As `tree` prints it, with no-break spaces.
        assert_eq!(depth("│\u{a0}\u{a0} └──\u{a0}d"), Some(1));
        for not_a_branch in [
            "",
            "├──",
            "│   ",
            "- item",
            "|-- ascii",
            "   ├── off by one",
        ] {
            assert_eq!(depth(not_a_branch), None, "{not_a_branch:?}");
        }
    }

    #[test]
    fn a_tree_grows_as_it_is_typed() {
        let mut editor = typing("notes/", 0);
        type_in(
            &mut editor,
            "\n|-- Kitchen/\n\tRecipes.md\nPesto.md\n\u{1}Inbox.md",
        );
        // Begun outside a code block, the tree is fenced with its root.
        assert_eq!(
            editor.lines,
            [
                "```",
                "notes/",
                "├── Kitchen/",
                "│   ├── Recipes.md",
                "│   └── Pesto.md",
                "└── Inbox.md",
                "```",
            ]
        );
        assert_eq!((editor.row, editor.col), (5, 12));
        // Ending it steps out below the fence.
        type_in(&mut editor, "\n\nnext");
        assert_eq!(editor.lines[5..], ["└── Inbox.md", "```", "next"]);
        // Enter on an empty branch steps it out, then ends the tree, and
        // the branches above are drawn again as the last at their levels.
        let mut editor = typing("└── a\n    └── b", 1);
        type_in(&mut editor, "\n");
        assert_eq!(editor.lines, ["└── a", "    ├── b", "    └── "]);
        type_in(&mut editor, "\n");
        assert_eq!(editor.lines, ["├── a", "│   └── b", "└── "]);
        type_in(&mut editor, "\n");
        assert_eq!(editor.lines, ["└── a", "    └── b", ""]);
        // The whole of it is one undo.
        editor.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        editor.handle_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        assert_eq!(editor.lines, ["└── a", "    └── b"]);
    }

    #[test]
    fn branches_step_in_and_out_and_come_off() {
        // Tab goes no deeper than one level under the branch above.
        let mut editor = typing("└── a\n└── b", 1);
        type_in(&mut editor, "\t\t");
        assert_eq!(editor.lines, ["└── a", "    └── b"]);
        assert_eq!(editor.col, 9);
        type_in(&mut editor, "\u{1}");
        assert_eq!(editor.lines, ["├── a", "└── b"]);
        assert_eq!(editor.col, 5);
        // The first branch has nowhere to go, and Tab adds no spaces.
        let mut editor = typing("└── a", 0);
        type_in(&mut editor, "\t\u{1}");
        assert_eq!(editor.lines, ["└── a"]);
        // Backspace after the branch steps out, then takes the branch off.
        let mut editor = typing("├── a\n│   └── b\n└── c", 1);
        editor.col = 8;
        type_in(&mut editor, "\u{8}");
        assert_eq!(editor.lines, ["├── a", "├── b", "└── c"]);
        type_in(&mut editor, "\u{8}");
        assert_eq!(editor.lines, ["└── a", "b", "└── c"]);
        assert_eq!(editor.col, 0);
        // Inside the text, Backspace is only Backspace.
        let mut editor = typing("└── ab", 0);
        type_in(&mut editor, "\u{8}");
        assert_eq!(editor.lines, ["└── a"]);
    }

    #[test]
    fn a_tree_starts_only_where_one_can() {
        for start in ["|-- a", "`-- a", "+-- a"] {
            let mut editor = typing("", 0);
            type_in(&mut editor, start);
            assert_eq!(editor.lines, ["```", "└── a", "```"], "{start:?}");
        }
        for not_a_start in ["x |-- a", "|--- a", "| -- a"] {
            let mut editor = typing("", 0);
            type_in(&mut editor, not_a_start);
            assert_eq!(editor.lines, [not_a_start]);
        }
        // Under a branch, a start typed after its columns joins the tree.
        let mut editor = typing("└── a\n", 1);
        type_in(&mut editor, "    |-- b");
        assert_eq!(editor.lines, ["└── a", "    └── b"]);
        // Inside a code block, as anywhere.
        let mut editor = typing("```\nsrc/\n```", 1);
        type_in(&mut editor, "\n|-- main.rs\nlib.rs");
        assert_eq!(
            editor.lines,
            ["```", "src/", "├── main.rs", "└── lib.rs", "```"]
        );
    }

    #[test]
    fn a_tree_is_fenced_only_where_it_begins_outside_code() {
        // Text with Markdown of its own, or set apart by a blank line, is
        // not taken in as the root.
        for (body, row, result) in [
            ("## Layout\n", 1, vec!["## Layout", "```", "└── a", "```"]),
            ("- item\n", 1, vec!["- item", "```", "└── a", "```"]),
            ("notes/\n\n", 2, vec!["notes/", "", "```", "└── a", "```"]),
        ] {
            let mut editor = typing(body, row);
            type_in(&mut editor, "|-- a");
            assert_eq!(editor.lines, result, "{body:?}");
        }
        // A tree begun and ended at once leaves no empty fence behind.
        let mut editor = typing("text\n", 1);
        type_in(&mut editor, "|-- \n");
        assert_eq!(editor.lines, ["text", ""]);
        assert_eq!((editor.row, editor.col), (1, 0));
        // Ending a tree with more of its code block below stays inside.
        let mut editor = typing("```\n└── a\nmore\n```", 1);
        type_in(&mut editor, "\n\n");
        assert_eq!(editor.lines, ["```", "└── a", "", "more", "```"]);
    }

    #[test]
    fn opening_and_deleting_lines_keep_the_tree_drawn() {
        let mut editor = Editor::new("├── a\n│   └── b\n└── c");
        editor.row = 1;
        editor.handle_key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE));
        assert_eq!(editor.lines, ["├── a", "│   ├── b", "│   └── ", "└── c"]);
        assert_eq!((editor.mode, editor.row, editor.col), (Mode::Insert, 2, 8));
        editor.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        editor.row = 3;
        for ch in ['d', 'd'] {
            editor.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
        }
        assert_eq!(editor.lines, ["└── a", "    ├── b", "    └── "]);
    }
}
