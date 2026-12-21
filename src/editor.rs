//! A small, character-indexed Vim-style editor for the note body. In
//! Insert mode it keeps Markdown lists going as they are typed, see
//! [`list`].

mod input;
mod list;
mod paste;
mod table;
#[cfg(test)]
mod tests;
use list::Mark;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Normal,
    Insert,
    Visual,
    Command,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EditorAction {
    Save,
    Quit,
    ForceQuit,
    SaveQuit,
    Search(String),
    Graph,
    /// Back to the Graph, into the building the note stands in.
    Building,
    Home,
    TogglePreview,
    NewNote,
    DeleteNote,
    /// The tree of folders and notes beside the page.
    Files,
    Help,
    /// The search across every note.
    SearchNotes,
    Backup(String),
    /// Text for the clipboard, and what it is, for the status line.
    Copy {
        text: String,
        what: String,
    },
    /// Something to tell the writer on the status line.
    Notice(String),
}

#[derive(Clone)]
struct Snapshot {
    lines: Vec<String>,
    row: usize,
    col: usize,
    bytes: usize,
}

const MAX_UNDO_BYTES: usize = 16 * 1024 * 1024;

/// `col` is a Unicode scalar value index, never a byte offset.
pub struct Editor {
    pub lines: Vec<String>,
    pub row: usize,
    pub col: usize,
    pub scroll: usize,
    pub mode: Mode,
    pub modified: bool,
    /// Increments whenever the buffer text changes; render caches use it.
    pub revision: u64,
    command: String,
    /// Keys pressed so far toward a binding of several, such as `g g`.
    pending: Vec<crate::keymap::Key>,
    visual_anchor: Option<(usize, usize)>,
    search_query: String,
    history: Vec<Snapshot>,
    history_bytes: usize,
    insert_checkpointed: bool,
}

impl Editor {
    pub fn new(body: &str) -> Self {
        Self {
            lines: body.split('\n').map(str::to_owned).collect(),
            row: 0,
            col: 0,
            scroll: 0,
            mode: Mode::Normal,
            modified: false,
            revision: 0,
            command: String::new(),
            pending: Vec::new(),
            visual_anchor: None,
            search_query: String::new(),
            history: Vec::new(),
            history_bytes: 0,
            insert_checkpointed: false,
        }
    }

    pub fn body(&self) -> String {
        self.lines.join("\n")
    }

    fn mark_changed(&mut self) {
        self.modified = true;
        self.revision = self.revision.wrapping_add(1);
    }

    /// Includes the leading `:` or `/` while the command line is open.
    pub fn command_text(&self) -> &str {
        &self.command
    }

    /// Inclusive character coordinates of the active visual selection.
    pub fn selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let anchor = self.visual_anchor?;
        let cursor = (self.row, self.col);
        Some(if anchor <= cursor {
            (anchor, cursor)
        } else {
            (cursor, anchor)
        })
    }

    fn enter_insert(&mut self) {
        self.mode = Mode::Insert;
        self.insert_checkpointed = false;
    }

    fn enter_insert_after_change(&mut self) {
        self.mode = Mode::Insert;
        self.insert_checkpointed = true;
    }

    fn checkpoint(&mut self) {
        if self.history.len() == 128 {
            self.history_bytes -= self.history.remove(0).bytes;
        }
        let bytes = self.lines.iter().map(String::len).sum();
        self.history.push(Snapshot {
            lines: self.lines.clone(),
            row: self.row,
            col: self.col,
            bytes,
        });
        self.history_bytes += bytes;
        while self.history_bytes > MAX_UNDO_BYTES && self.history.len() > 1 {
            self.history_bytes -= self.history.remove(0).bytes;
        }
    }

    fn checkpoint_insert(&mut self) {
        if !self.insert_checkpointed {
            self.checkpoint();
            self.insert_checkpointed = true;
        }
    }

    fn undo(&mut self) {
        if let Some(previous) = self.history.pop() {
            self.history_bytes -= previous.bytes;
            self.lines = previous.lines;
            self.row = previous.row;
            self.col = previous.col;
            // An undo can restore a snapshot from before the most recent save.
            // Its text then differs from the on-disk note and must be saved.
            self.mark_changed();
            self.scroll = self.scroll.min(self.row);
            self.clamp_col();
        }
    }

    fn insert_text(&mut self, text: &str) {
        self.checkpoint_insert();
        let byte = byte_index(&self.lines[self.row], self.col);
        self.lines[self.row].insert_str(byte, text);
        self.col += char_len(text);
        self.mark_changed();
    }

    fn insert_newline(&mut self) {
        self.checkpoint_insert();
        let byte = byte_index(&self.lines[self.row], self.col);
        let tail = self.lines[self.row].split_off(byte);
        self.row += 1;
        self.lines.insert(self.row, tail);
        self.col = 0;
        self.mark_changed();
    }

    /// Enter in Insert mode, as a Markdown editor does it. On a list item
    /// the next line begins with a marker of its own: the next number, an
    /// empty task box, the same quote. Enter on an item with nothing in it
    /// ends the list instead, or steps a nested item out one level; on an
    /// empty quote line it leaves the quote. Other lines keep their indent,
    /// and inside a code block only the indent carries on.
    fn enter(&mut self) {
        let code = list::in_code(&self.lines, self.row);
        let line = &self.lines[self.row];
        let lead = list::lead(line);
        let listed = !code && (lead.mark.is_some() || !lead.quote.is_empty());
        let reach = if code {
            list::leading_space(line).len()
        } else {
            lead.len
        };
        let empty = listed && self.col >= lead.len && line[lead.len..].trim().is_empty();
        self.checkpoint_insert();
        if empty {
            self.end_item(&lead);
            return;
        }
        let opening = if self.col >= reach {
            self.opening(self.row, true)
        } else {
            String::new()
        };
        let byte = byte_index(&self.lines[self.row], self.col);
        let mut tail = self.lines[self.row].split_off(byte);
        if listed && !opening.is_empty() {
            tail = tail.trim_start_matches([' ', '\t']).to_owned();
        }
        self.row += 1;
        self.col = opening.len();
        self.lines.insert(self.row, opening + &tail);
        self.mark_changed();
        if listed {
            self.renumber_after(self.row);
        }
    }

    /// What a new line beside `row` begins with: its quote and indent, and
    /// on a list item a fresh marker, numbered on from it if the new line
    /// comes `after`, the same number if before. Inside a code block, only
    /// the indent.
    fn opening(&self, row: usize, after: bool) -> String {
        let line = &self.lines[row];
        if list::in_code(&self.lines, row) {
            return list::leading_space(line).to_owned();
        }
        let lead = list::lead(line);
        let mut opening = lead.quote + &lead.indent;
        if let Some(mark) = lead.mark {
            opening += &if after { mark.next() } else { mark }.text();
            if !lead.task.is_empty() {
                opening += "[ ] ";
            }
        }
        opening
    }

    /// Enter on a list item with nothing in it, or on an empty quote line.
    fn end_item(&mut self, lead: &list::Lead) {
        if lead.mark.is_some() && !lead.indent.is_empty() && self.shift_item(false) {
            return;
        }
        self.lines[self.row] = if lead.mark.is_some() {
            lead.quote.clone()
        } else {
            list::unquote(&lead.quote)
        };
        self.col = self.lines[self.row].len();
        self.mark_changed();
    }

    /// Backspace right after a list marker or a quote mark: takes off the
    /// task box, steps a nested item out one level, or removes the marker
    /// (or one level of quote) whole. False anywhere else.
    fn backspace_mark(&mut self) -> bool {
        let lead = list::lead(&self.lines[self.row]);
        if self.col != lead.len || lead.len == 0 || list::in_code(&self.lines, self.row) {
            return false;
        }
        if lead.mark.is_none() {
            if lead.quote.is_empty() || !lead.indent.is_empty() {
                return false;
            }
            self.checkpoint_insert();
            let kept = list::unquote(&lead.quote);
            self.col = kept.len();
            self.lines[self.row].replace_range(..lead.len, &kept);
        } else if !lead.task.is_empty() {
            self.checkpoint_insert();
            self.lines[self.row].replace_range(lead.mark_end()..lead.len, "");
            self.col = lead.mark_end();
        } else if !lead.indent.is_empty() {
            return self.shift_item(false);
        } else {
            self.checkpoint_insert();
            self.lines[self.row].replace_range(..lead.len, &lead.quote);
            self.col = lead.quote.len();
        }
        self.mark_changed();
        true
    }

    /// Moves the list item on the cursor's line one level in, under the item
    /// above and lined up with its text, or one level out, beside the item
    /// it sat under. Numbers in the lists on either side follow. False, and
    /// nothing changed, off a list item or with nowhere to go.
    fn shift_item(&mut self, deeper: bool) -> bool {
        let lead = list::lead(&self.lines[self.row]);
        let Some(mark) = lead.mark else {
            return false;
        };
        if list::in_code(&self.lines, self.row) || (!deeper && lead.indent.is_empty()) {
            return false;
        }
        let level = lead.level();
        let (indent, new_mark, before) = if deeper {
            // The item above at this level takes it in.
            let parent = list::items_above(&self.lines, self.row, &lead.quote)
                .take_while(|(_, above)| above.level() >= level)
                .find(|(_, above)| above.level() == level);
            let step = parent
                .as_ref()
                .and_then(|(_, above)| above.mark)
                .unwrap_or(mark)
                .text()
                .len();
            let indent = if lead.indent.contains('\t') {
                format!("{}\t", lead.indent)
            } else {
                format!("{}{}", lead.indent, " ".repeat(step))
            };
            // Numbered on from an earlier item at the new level, or from one.
            let deep = list::width(&indent);
            let sibling = list::items_above(&self.lines, self.row, &lead.quote)
                .take_while(|(_, above)| above.level() >= deep)
                .find(|(_, above)| above.level() == deep)
                .and_then(|(_, above)| above.mark);
            let new_mark = match (sibling, mark) {
                (Some(above), _) => above.next(),
                (None, Mark::Number(_, delimiter)) => Mark::Number(1, delimiter),
                (None, bullet) => bullet,
            };
            (indent, new_mark, parent.map(|(row, _)| row))
        } else {
            // Out beside the item it sat under, marked as that item's lists are.
            match list::items_above(&self.lines, self.row, &lead.quote)
                .find(|(_, above)| above.level() < level)
            {
                Some((_, parent)) => (
                    parent.indent.clone(),
                    parent.mark.map_or(mark, Mark::next),
                    None,
                ),
                None => (String::new(), mark, None),
            }
        };
        self.checkpoint_insert();
        self.remark(self.row, &lead, &indent, new_mark);
        self.mark_changed();
        if deeper {
            if let Some(parent) = before {
                self.renumber_after(parent);
            }
        } else {
            self.restart_below(self.row, level);
        }
        self.renumber_after(self.row);
        true
    }

    /// Rewrites the marker of the list item on `row`, which begins as
    /// `lead`, keeping the cursor on the same character.
    fn remark(&mut self, row: usize, lead: &list::Lead, indent: &str, mark: Mark) {
        let old = lead.mark_end();
        let head = format!("{}{indent}{}", lead.quote, mark.text());
        let new = head.len();
        self.lines[row].replace_range(..old, &head);
        if row == self.row {
            self.col = if self.col >= old {
                self.col - old + new
            } else {
                self.col.min(new)
            };
        }
    }

    /// Numbers the items after `row` in its list on from it, as far as the
    /// list goes. Does nothing unless `row` is a numbered item.
    fn renumber_after(&mut self, row: usize) {
        let lead = list::lead(&self.lines[row]);
        let Some(Mark::Number(mut n, delimiter)) = lead.mark else {
            return;
        };
        let level = lead.level();
        for i in row + 1..self.lines.len() {
            if self.lines[i].trim().is_empty() {
                continue;
            }
            let next = list::lead(&self.lines[i]);
            if next.quote != lead.quote {
                break;
            }
            match next.mark {
                _ if next.level() > level => continue,
                Some(Mark::Number(m, d)) if next.level() == level && d == delimiter => {
                    n += 1;
                    if m != n {
                        let indent = next.indent.clone();
                        self.remark(i, &next, &indent, Mark::Number(n, d));
                    }
                }
                _ => break,
            }
        }
    }

    /// After the item on `row` stepped out from `level`, the items that
    /// stood after it at that level are now its own: their numbers start
    /// again from one.
    fn restart_below(&mut self, row: usize, level: usize) {
        let quote = list::lead(&self.lines[row]).quote;
        for i in row + 1..self.lines.len() {
            if self.lines[i].trim().is_empty() {
                continue;
            }
            let next = list::lead(&self.lines[i]);
            if next.quote != quote || next.level() < level {
                return;
            }
            if next.level() == level {
                if let Some(Mark::Number(_, delimiter)) = next.mark {
                    let indent = next.indent.clone();
                    self.remark(i, &next, &indent, Mark::Number(1, delimiter));
                    self.renumber_after(i);
                }
                return;
            }
        }
    }

    /// `yc`: the code block the cursor is in, or the nearest one, for the
    /// clipboard.
    fn copy_code(&self) -> EditorAction {
        let Some((open, close)) = code_block(&self.lines, self.row) else {
            return EditorAction::Notice("No code block to copy".into());
        };
        let code = &self.lines[open + 1..close.min(self.lines.len())];
        let language = fence_info(&self.lines[open]);
        let count = code.len();
        EditorAction::Copy {
            text: code.join("\n"),
            what: format!(
                "{count} line{} of {}",
                if count == 1 { "" } else { "s" },
                if language.is_empty() {
                    "code"
                } else {
                    language
                }
            ),
        }
    }

    /// The text of the visual selection, both ends included.
    fn selected_text(&self) -> Option<String> {
        let ((start_row, start_col), (end_row, end_col)) = self.selection()?;
        let take = |row: usize, from: usize, to: Option<usize>| -> String {
            let chars = self.lines[row].chars().skip(from);
            match to {
                Some(to) => chars.take((to + 1).saturating_sub(from)).collect(),
                None => chars.collect(),
            }
        };
        if start_row == end_row {
            return Some(take(start_row, start_col, Some(end_col)));
        }
        let mut parts = vec![take(start_row, start_col, None)];
        parts.extend(self.lines[start_row + 1..end_row].iter().cloned());
        parts.push(take(end_row, 0, Some(end_col)));
        Some(parts.join("\n"))
    }

    fn backspace(&mut self) {
        if self.col > 0 {
            self.checkpoint_insert();
            let end = byte_index(&self.lines[self.row], self.col);
            let start = byte_index(&self.lines[self.row], self.col - 1);
            self.lines[self.row].replace_range(start..end, "");
            self.col -= 1;
            self.mark_changed();
        } else if self.row > 0 {
            self.checkpoint_insert();
            let current = self.lines.remove(self.row);
            self.row -= 1;
            self.col = char_len(&self.lines[self.row]);
            self.lines[self.row].push_str(&current);
            self.mark_changed();
        }
    }

    fn delete_in_insert(&mut self) {
        if self.col < char_len(&self.lines[self.row]) {
            self.checkpoint_insert();
            let start = byte_index(&self.lines[self.row], self.col);
            let end = byte_index(&self.lines[self.row], self.col + 1);
            self.lines[self.row].replace_range(start..end, "");
            self.mark_changed();
        } else if self.row + 1 < self.lines.len() {
            self.checkpoint_insert();
            let next = self.lines.remove(self.row + 1);
            self.lines[self.row].push_str(&next);
            self.mark_changed();
        }
    }

    fn delete_current_char(&mut self) {
        if self.lines[self.row].is_empty() {
            return;
        }
        self.checkpoint();
        let start = byte_index(&self.lines[self.row], self.col);
        let end = byte_index(&self.lines[self.row], self.col + 1);
        self.lines[self.row].replace_range(start..end, "");
        self.clamp_col();
        self.mark_changed();
    }

    fn delete_to_end(&mut self, change: bool) {
        let end = char_len(&self.lines[self.row]);
        let deleted = self.col < end;
        if deleted {
            self.checkpoint();
            let byte = byte_index(&self.lines[self.row], self.col);
            self.lines[self.row].truncate(byte);
            self.mark_changed();
        }
        if change {
            self.col = char_len(&self.lines[self.row]);
            if deleted {
                self.enter_insert_after_change();
            } else {
                self.enter_insert();
            }
        } else {
            self.clamp_col();
        }
    }

    fn join_next_line(&mut self) {
        if self.row + 1 >= self.lines.len() {
            return;
        }
        self.checkpoint();
        let right = self.lines.remove(self.row + 1);
        let left = self.lines[self.row].trim_end().to_owned();
        let right = right.trim_start();
        self.col = char_len(&left);
        self.lines[self.row] = if left.is_empty() || right.is_empty() {
            format!("{left}{right}")
        } else {
            format!("{left} {right}")
        };
        self.clamp_col();
        self.mark_changed();
    }

    fn delete_line(&mut self) {
        self.checkpoint();
        if self.lines.len() == 1 {
            self.lines[0].clear();
        } else {
            self.lines.remove(self.row);
            self.row = self.row.min(self.lines.len() - 1);
        }
        self.clamp_col();
        self.mark_changed();
    }

    fn delete_selection(&mut self) {
        if let Some(((start_row, start_col), (end_row, end_col))) = self.selection() {
            self.checkpoint();
            if start_row == end_row {
                let line = &mut self.lines[start_row];
                let start = byte_index(line, start_col);
                let end = byte_index(line, end_col + 1);
                line.replace_range(start..end, "");
            } else {
                let start = byte_index(&self.lines[start_row], start_col);
                let end = byte_index(&self.lines[end_row], end_col + 1);
                let prefix = self.lines[start_row][..start].to_owned();
                let suffix = self.lines[end_row][end..].to_owned();
                self.lines[start_row] = prefix + &suffix;
                self.lines.drain(start_row + 1..=end_row);
            }
            self.row = start_row;
            self.col = start_col;
            self.clamp_col();
            self.mark_changed();
        }
        self.mode = Mode::Normal;
        self.visual_anchor = None;
    }

    /// Puts the cursor where `query` first appears, case ignored, and keeps
    /// the query for `n` and `N`. Says whether the note holds it at all.
    pub fn find(&mut self, query: &str) -> bool {
        if query.is_empty() {
            return false;
        }
        self.search_query = query.to_owned();
        match self.matches().first() {
            Some(&(row, col)) => {
                self.row = row;
                self.col = col;
                true
            }
            None => false,
        }
    }

    /// Where the search query begins, as (row, char column), in the order
    /// the text runs. Case is ignored, as the search of every note ignores it.
    fn matches(&self) -> Vec<(usize, usize)> {
        let needle: String = self
            .search_query
            .chars()
            .flat_map(char::to_lowercase)
            .collect();
        let mut matches = Vec::new();
        let mut lower = String::new();
        // The char of the line each byte of `lower` was lowered from.
        let mut owner = Vec::new();
        for (row, line) in self.lines.iter().enumerate() {
            lower.clear();
            owner.clear();
            for (col, c) in line.chars().enumerate() {
                lower.extend(c.to_lowercase());
                owner.resize(lower.len(), col);
            }
            matches.extend(
                lower
                    .match_indices(&needle)
                    .map(|(byte, _)| (row, owner[byte])),
            );
        }
        matches
    }

    fn search_next(&mut self, backwards: bool) {
        if self.search_query.is_empty() {
            return;
        }
        let matches = self.matches();
        let current = (self.row, self.col);
        let found = if backwards {
            matches
                .iter()
                .rev()
                .find(|&&position| position < current)
                .or_else(|| matches.last())
        } else {
            matches
                .iter()
                .find(|&&position| position > current)
                .or_else(|| matches.first())
        };
        if let Some(&(row, col)) = found {
            self.row = row;
            self.col = col;
        }
    }

    fn move_word_forward(&mut self) {
        let mut row = self.row;
        let mut col = self.col;
        loop {
            let chars: Vec<char> = self.lines[row].chars().collect();
            if col < chars.len() {
                let kind = word_kind(chars[col]);
                if kind != 0 {
                    while col < chars.len() && word_kind(chars[col]) == kind {
                        col += 1;
                    }
                }
                while col < chars.len() && word_kind(chars[col]) == 0 {
                    col += 1;
                }
                if col < chars.len() {
                    self.row = row;
                    self.col = col;
                    return;
                }
            }
            if row + 1 == self.lines.len() {
                self.row = row;
                self.col = chars.len().saturating_sub(1);
                return;
            }
            row += 1;
            col = 0;
        }
    }

    fn move_word_backward(&mut self) {
        let mut row = self.row;
        let mut col = self.col;
        loop {
            let chars: Vec<char> = self.lines[row].chars().collect();
            if col > 0 {
                col = col.min(chars.len()) - 1;
                while col > 0 && word_kind(chars[col]) == 0 {
                    col -= 1;
                }
                if word_kind(chars[col]) != 0 {
                    let kind = word_kind(chars[col]);
                    while col > 0 && word_kind(chars[col - 1]) == kind {
                        col -= 1;
                    }
                    self.row = row;
                    self.col = col;
                    return;
                }
            }
            if row == 0 {
                self.row = 0;
                self.col = 0;
                return;
            }
            row -= 1;
            col = char_len(&self.lines[row]);
        }
    }

    fn move_word_end(&mut self) {
        let mut row = self.row;
        let mut col = self.col;
        let start: Vec<char> = self.lines[row].chars().collect();
        if col < start.len() {
            let kind = word_kind(start[col]);
            if kind != 0 && col + 1 < start.len() && word_kind(start[col + 1]) == kind {
                while col + 1 < start.len() && word_kind(start[col + 1]) == kind {
                    col += 1;
                }
                self.col = col;
                return;
            }
        }
        col += 1;
        while row < self.lines.len() {
            let chars: Vec<char> = self.lines[row].chars().collect();
            while col < chars.len() && word_kind(chars[col]) == 0 {
                col += 1;
            }
            if col < chars.len() {
                let kind = word_kind(chars[col]);
                while col + 1 < chars.len() && word_kind(chars[col + 1]) == kind {
                    col += 1;
                }
                self.row = row;
                self.col = col;
                return;
            }
            row += 1;
            col = 0;
        }
    }

    fn normal_max_col(&self) -> usize {
        char_len(&self.lines[self.row]).saturating_sub(1)
    }

    fn clamp_col(&mut self) {
        self.col = self.col.min(self.normal_max_col());
    }
}

/// The info string of a fence line: `rust` in ```` ```rust ````.
fn fence_info(line: &str) -> &str {
    line.trim_start().trim_start_matches('`').trim()
}

/// The fenced code block `yc` copies from `row`: the one it is in, else the
/// next one below, else the last one above. Gives its fence rows, the
/// closing one past the end if the block is never closed. Math blocks are
/// left out: the preview sets them as math.
pub fn code_block(lines: &[String], row: usize) -> Option<(usize, usize)> {
    let mut blocks = Vec::new();
    let mut open: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("```") {
            match open.take() {
                None => open = Some(i),
                Some(start) => blocks.push((start, i)),
            }
        }
    }
    if let Some(start) = open {
        blocks.push((start, lines.len()));
    }
    blocks.retain(|&(start, _)| fence_info(&lines[start]) != "math");
    blocks
        .iter()
        .find(|&&(start, end)| start <= row && row <= end)
        .or_else(|| blocks.iter().find(|&&(start, _)| start > row))
        .or_else(|| blocks.last())
        .copied()
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn first_nonblank(s: &str) -> usize {
    s.chars().position(|ch| !ch.is_whitespace()).unwrap_or(0)
}

/// Whitespace, word characters, and punctuation form separate motions.
fn word_kind(ch: char) -> u8 {
    if ch.is_whitespace() {
        0
    } else if ch.is_alphanumeric() || ch == '_' {
        1
    } else {
        2
    }
}

fn byte_index(s: &str, char_index: usize) -> usize {
    s.char_indices()
        .nth(char_index)
        .map_or(s.len(), |(byte, _)| byte)
}
