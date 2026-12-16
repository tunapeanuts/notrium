//! A small, character-indexed Vim-style editor for the note body. In
//! Insert mode it keeps Markdown lists going as they are typed, see
//! [`list`].

mod list;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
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
    pending: Option<char>,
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
            pending: None,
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

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<EditorAction> {
        if key.kind == KeyEventKind::Release {
            return None;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return match key.code {
                KeyCode::Char('s') => Some(EditorAction::Save),
                KeyCode::Char('q') => Some(EditorAction::Quit),
                KeyCode::Char('g') => Some(EditorAction::Graph),
                KeyCode::Char('o') => Some(EditorAction::Home),
                KeyCode::Char('p') => Some(EditorAction::TogglePreview),
                KeyCode::Char('n') => Some(EditorAction::NewNote),
                _ => None,
            };
        }

        match self.mode {
            Mode::Normal | Mode::Visual => self.handle_normal(key),
            Mode::Insert => self.handle_insert(key),
            Mode::Command => self.handle_command(key),
        }
    }

    fn handle_normal(&mut self, key: KeyEvent) -> Option<EditorAction> {
        let code = normal_key_code(key);
        let visual = self.mode == Mode::Visual;
        if code == KeyCode::Esc {
            self.mode = Mode::Normal;
            self.visual_anchor = None;
            self.pending = None;
            return None;
        }
        if code == KeyCode::Char('v') {
            if visual {
                self.mode = Mode::Normal;
                self.visual_anchor = None;
            } else {
                self.mode = Mode::Visual;
                self.visual_anchor = Some((self.row, self.col));
            }
            self.pending = None;
            return None;
        }
        if visual && matches!(code, KeyCode::Char('d' | 'x')) {
            self.delete_selection();
            return None;
        }
        if visual && code == KeyCode::Char('y') {
            let text = self.selected_text();
            self.mode = Mode::Normal;
            self.visual_anchor = None;
            return text.map(|text| EditorAction::Copy {
                text,
                what: "the selection".into(),
            });
        }

        if !visual {
            match (self.pending.take(), code) {
                (Some('g'), KeyCode::Char('g')) => {
                    self.row = 0;
                    self.clamp_col();
                    return None;
                }
                (Some('d'), KeyCode::Char('d')) => {
                    self.delete_line();
                    return None;
                }
                (Some('y'), KeyCode::Char('y')) => {
                    return Some(EditorAction::Copy {
                        text: self.lines[self.row].clone(),
                        what: "the line".into(),
                    });
                }
                (Some('y'), KeyCode::Char('c')) => return Some(self.copy_code()),
                _ => {}
            }
        }

        match code {
            KeyCode::Char('h') | KeyCode::Left => self.col = self.col.saturating_sub(1),
            KeyCode::Char('l') | KeyCode::Right => {
                self.col = (self.col + 1).min(self.normal_max_col());
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.row = (self.row + 1).min(self.lines.len() - 1);
                self.clamp_col();
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.row = self.row.saturating_sub(1);
                self.clamp_col();
            }
            KeyCode::Char('0') | KeyCode::Home => self.col = 0,
            KeyCode::Char('^') => self.col = first_nonblank(&self.lines[self.row]),
            KeyCode::Char('$') | KeyCode::End => self.col = self.normal_max_col(),
            KeyCode::Char('w') => self.move_word_forward(),
            KeyCode::Char('b') => self.move_word_backward(),
            KeyCode::Char('e') => self.move_word_end(),
            KeyCode::Char('G') => {
                self.row = self.lines.len() - 1;
                self.clamp_col();
            }
            KeyCode::Char('g') if !visual => self.pending = Some('g'),
            KeyCode::Char('d') if !visual => self.pending = Some('d'),
            KeyCode::Char('y') if !visual => self.pending = Some('y'),
            KeyCode::Char('i') if !visual => self.enter_insert(),
            KeyCode::Char('I') if !visual => {
                self.col = first_nonblank(&self.lines[self.row]);
                self.enter_insert();
            }
            KeyCode::Char('a') if !visual => {
                self.col = (self.col + 1).min(char_len(&self.lines[self.row]));
                self.enter_insert();
            }
            KeyCode::Char('A') if !visual => {
                self.col = char_len(&self.lines[self.row]);
                self.enter_insert();
            }
            KeyCode::Char('o') if !visual => {
                self.checkpoint();
                let opening = self.opening(self.row, true);
                self.col = opening.len();
                self.lines.insert(self.row + 1, opening);
                self.row += 1;
                self.mark_changed();
                self.renumber_after(self.row);
                self.enter_insert_after_change();
            }
            KeyCode::Char('O') if !visual => {
                self.checkpoint();
                let opening = self.opening(self.row, false);
                self.col = opening.len();
                self.lines.insert(self.row, opening);
                self.mark_changed();
                self.renumber_after(self.row);
                self.enter_insert_after_change();
            }
            KeyCode::Char('x') if !visual => self.delete_current_char(),
            KeyCode::Char('D') if !visual => self.delete_to_end(false),
            KeyCode::Char('C') if !visual => self.delete_to_end(true),
            KeyCode::Char('J') if !visual => self.join_next_line(),
            KeyCode::Char('u') if !visual => self.undo(),
            KeyCode::Char('n') => self.search_next(false),
            KeyCode::Char('N') => self.search_next(true),
            KeyCode::Char(':') if !visual => {
                self.mode = Mode::Command;
                self.command = ":".into();
            }
            KeyCode::Char('/') if !visual => {
                self.mode = Mode::Command;
                self.command = "/".into();
            }
            _ => {}
        }
        None
    }

    fn handle_insert(&mut self, key: KeyEvent) -> Option<EditorAction> {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.col = self.col.saturating_sub(1).min(self.normal_max_col());
                self.insert_checkpointed = false;
            }
            KeyCode::Left => self.col = self.col.saturating_sub(1),
            KeyCode::Right => self.col = (self.col + 1).min(char_len(&self.lines[self.row])),
            KeyCode::Up => {
                self.row = self.row.saturating_sub(1);
                self.col = self.col.min(char_len(&self.lines[self.row]));
            }
            KeyCode::Down => {
                self.row = (self.row + 1).min(self.lines.len() - 1);
                self.col = self.col.min(char_len(&self.lines[self.row]));
            }
            KeyCode::Home => self.col = 0,
            KeyCode::End => self.col = char_len(&self.lines[self.row]),
            KeyCode::Backspace => {
                if !self.backspace_mark() {
                    self.backspace();
                }
            }
            KeyCode::Delete => self.delete_in_insert(),
            // Shift or Alt with Enter breaks the line and nothing more.
            KeyCode::Enter
                if key
                    .modifiers
                    .intersects(KeyModifiers::SHIFT | KeyModifiers::ALT) =>
            {
                self.insert_newline();
            }
            KeyCode::Enter => self.enter(),
            KeyCode::Tab => {
                if list::in_code(&self.lines, self.row) || !self.shift_item(true) {
                    self.insert_text("    ");
                }
            }
            KeyCode::BackTab => {
                if !list::in_code(&self.lines, self.row) {
                    self.shift_item(false);
                }
            }
            KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::ALT) => {
                self.insert_text(&ch.to_string());
            }
            _ => {}
        }
        None
    }

    fn handle_command(&mut self, key: KeyEvent) -> Option<EditorAction> {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.command.clear();
                None
            }
            KeyCode::Backspace => {
                if self.command.len() <= 1 {
                    self.mode = Mode::Normal;
                    self.command.clear();
                } else {
                    self.command.pop();
                }
                None
            }
            KeyCode::Enter => {
                self.mode = Mode::Normal;
                let command = std::mem::take(&mut self.command);
                if let Some(query) = command.strip_prefix('/') {
                    if !query.is_empty() {
                        self.search_query = query.to_owned();
                        self.search_next(false);
                        return Some(EditorAction::Search(query.to_owned()));
                    }
                    return None;
                }
                match command.trim_start_matches(':').trim() {
                    "w" | "write" => Some(EditorAction::Save),
                    "q" | "quit" => Some(EditorAction::Quit),
                    "q!" => Some(EditorAction::ForceQuit),
                    "wq" | "x" => Some(EditorAction::SaveQuit),
                    "graph" | "g" => Some(EditorAction::Graph),
                    "building" | "b" => Some(EditorAction::Building),
                    "home" => Some(EditorAction::Home),
                    "preview" => Some(EditorAction::TogglePreview),
                    "new" => Some(EditorAction::NewNote),
                    "delete" | "rm" => Some(EditorAction::DeleteNote),
                    "backup" => Some(EditorAction::Backup(String::new())),
                    value if value.starts_with("backup ") => Some(EditorAction::Backup(
                        value.trim_start_matches("backup ").to_owned(),
                    )),
                    _ => None,
                }
            }
            KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::ALT) => {
                self.command.push(ch);
                None
            }
            _ => None,
        }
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

    fn search_next(&mut self, backwards: bool) {
        if self.search_query.is_empty() {
            return;
        }
        let mut matches = Vec::new();
        for (row, line) in self.lines.iter().enumerate() {
            for (byte, _) in line.match_indices(&self.search_query) {
                matches.push((row, line[..byte].chars().count()));
            }
        }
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

fn normal_key_code(key: KeyEvent) -> KeyCode {
    if !key.modifiers.contains(KeyModifiers::SHIFT) {
        return key.code;
    }
    match key.code {
        KeyCode::Char('a') => KeyCode::Char('A'),
        KeyCode::Char('i') => KeyCode::Char('I'),
        KeyCode::Char('o') => KeyCode::Char('O'),
        KeyCode::Char('g') => KeyCode::Char('G'),
        KeyCode::Char('n') => KeyCode::Char('N'),
        KeyCode::Char('c') => KeyCode::Char('C'),
        KeyCode::Char('d') => KeyCode::Char('D'),
        KeyCode::Char('j') => KeyCode::Char('J'),
        KeyCode::Char('4') => KeyCode::Char('$'),
        KeyCode::Char('6') => KeyCode::Char('^'),
        _ => key.code,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vim_insert_motions_and_line_changes_work_with_unicode() {
        let mut editor = Editor::new("  古い note\nnext 行");
        editor.handle_key(key('A'));
        assert_eq!((editor.mode, editor.row, editor.col), (Mode::Insert, 0, 9));
        editor.handle_key(key('!'));
        editor.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(editor.lines[0], "  古い note!");
        editor.handle_key(key('I'));
        assert_eq!((editor.mode, editor.col), (Mode::Insert, 2));
        editor.handle_key(key('新'));
        editor.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(editor.lines[0], "  新古い note!");
        editor.handle_key(key('J'));
        assert_eq!(editor.lines, vec!["  新古い note! next 行"]);
        editor.handle_key(key('u'));
        assert_eq!(editor.lines, vec!["  新古い note!", "next 行"]);
        editor.handle_key(key('^'));
        assert_eq!(editor.col, 2);
        editor.handle_key(key('w'));
        assert_eq!(editor.col, 6);
        editor.handle_key(key('e'));
        assert_eq!(editor.col, 9);
        editor.handle_key(key('b'));
        assert_eq!(editor.col, 6);
        editor.handle_key(key('D'));
        assert_eq!(editor.lines[0], "  新古い ");
        editor.handle_key(key('C'));
        assert_eq!(editor.mode, Mode::Insert);
    }

    #[test]
    fn change_on_empty_line_still_has_an_undo_checkpoint() {
        let mut editor = Editor::new("");
        editor.handle_key(key('C'));
        editor.handle_key(key('x'));
        editor.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        editor.handle_key(key('u'));
        assert_eq!(editor.body(), "");
    }

    #[test]
    fn shift_modifier_can_start_append_at_line_end() {
        let mut editor = Editor::new("abc");
        editor.handle_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::SHIFT));
        assert_eq!((editor.mode, editor.col), (Mode::Insert, 3));
    }

    #[test]
    fn undo_history_has_a_memory_budget() {
        let mut editor = Editor::new(&"x".repeat(1024 * 1024));
        for _ in 0..32 {
            editor.checkpoint();
        }
        assert!(editor.history_bytes <= MAX_UNDO_BYTES);
        assert!(editor.history.len() <= 16);
    }

    fn key(ch: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE)
    }

    fn code(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn unicode_insert_delete_and_undo() {
        let mut editor = Editor::new("a界🙂b");
        editor.handle_key(key('l'));
        editor.handle_key(key('x'));
        assert_eq!(editor.body(), "a🙂b");
        editor.handle_key(key('u'));
        assert_eq!(editor.body(), "a界🙂b");

        editor.handle_key(key('a'));
        editor.handle_key(key('猫'));
        editor.handle_key(code(KeyCode::Backspace));
        editor.handle_key(key('葉'));
        editor.handle_key(code(KeyCode::Esc));
        assert_eq!(editor.body(), "a界葉🙂b");
        editor.handle_key(key('u'));
        assert_eq!(editor.body(), "a界🙂b");
    }

    #[test]
    fn multiline_edit_and_visual_delete() {
        let mut editor = Editor::new("abc\ndef\nghi");
        editor.handle_key(key('l'));
        editor.handle_key(key('v'));
        editor.handle_key(key('j'));
        assert_eq!(editor.selection(), Some(((0, 1), (1, 1))));
        editor.handle_key(key('d'));
        assert_eq!(editor.body(), "af\nghi");
        editor.handle_key(key('u'));
        assert_eq!(editor.body(), "abc\ndef\nghi");
    }

    #[test]
    fn line_commands_and_search() {
        let mut editor = Editor::new("alpha\nbeta\nalpha");
        editor.handle_key(key('g'));
        editor.handle_key(key('g'));
        assert_eq!(editor.row, 0);
        editor.handle_key(key('d'));
        editor.handle_key(key('d'));
        assert_eq!(editor.body(), "beta\nalpha");
        editor.handle_key(key('/'));
        for ch in "alpha".chars() {
            editor.handle_key(key(ch));
        }
        assert_eq!(
            editor.handle_key(code(KeyCode::Enter)),
            Some(EditorAction::Search("alpha".into()))
        );
        assert_eq!((editor.row, editor.col), (1, 0));
        editor.handle_key(key(':'));
        for ch in "wq".chars() {
            editor.handle_key(key(ch));
        }
        assert_eq!(
            editor.handle_key(code(KeyCode::Enter)),
            Some(EditorAction::SaveQuit)
        );
    }

    /// An editor on `body` in Insert mode, the cursor at the end of `row`.
    fn typing(body: &str, row: usize) -> Editor {
        let mut editor = Editor::new(body);
        editor.row = row;
        editor.col = char_len(&editor.lines[row]);
        editor.mode = Mode::Insert;
        editor
    }

    /// Types `text`: a newline is Enter, a tab is Tab, a backspace is
    /// Backspace.
    fn type_in(editor: &mut Editor, text: &str) {
        for ch in text.chars() {
            editor.handle_key(match ch {
                '\n' => code(KeyCode::Enter),
                '\t' => code(KeyCode::Tab),
                '\u{8}' => code(KeyCode::Backspace),
                ch => key(ch),
            });
        }
    }

    #[test]
    fn enter_carries_a_list_on_and_ends_it_on_an_empty_item() {
        let mut editor = typing("- hoge", 0);
        type_in(&mut editor, "\nfuga");
        assert_eq!(editor.body(), "- hoge\n- fuga");
        type_in(&mut editor, "\n");
        assert_eq!(
            (editor.body().as_str(), editor.col),
            ("- hoge\n- fuga\n- ", 2)
        );
        // Enter again on the empty item ends the list.
        type_in(&mut editor, "\n");
        assert_eq!(
            (editor.body().as_str(), editor.col),
            ("- hoge\n- fuga\n", 0)
        );
        // The whole step is one undo.
        editor.handle_key(code(KeyCode::Esc));
        editor.handle_key(key('u'));
        assert_eq!(editor.body(), "- hoge");

        let cases = [
            // body, row, col (None: end of line), keys, result
            ("1. a\n2. b", 0, None, "\n", "1. a\n2. \n3. b"),
            ("9) nine", 0, None, "\nten", "9) nine\n10) ten"),
            ("- [x] done", 0, None, "\n", "- [x] done\n- [ ] "),
            ("* star", 0, None, "\n", "* star\n* "),
            ("> said", 0, None, "\n\n", "> said\n"),
            ("> > - deep", 0, None, "\n", "> > - deep\n> > - "),
            ("- hoge", 0, Some(4), "\n", "- ho\n- ge"),
            ("- hoge", 0, Some(0), "\n", "\n- hoge"),
            ("  text", 0, None, "\n", "  text\n  "),
            ("```\n- in code", 1, None, "\n", "```\n- in code\n"),
            ("---", 0, None, "\n", "---\n"),
        ];
        for (body, row, col, keys, result) in cases {
            let mut editor = typing(body, row);
            if let Some(col) = col {
                editor.col = col;
            }
            type_in(&mut editor, keys);
            assert_eq!(editor.body(), result, "{body:?} + {keys:?}");
        }

        // Shift+Enter only breaks the line.
        let mut editor = typing("- a", 0);
        editor.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT));
        assert_eq!(editor.body(), "- a\n");
    }

    #[test]
    fn nested_items_step_in_and_out() {
        let shift_tab = KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT);

        // Tab takes the item under the one above, lined up with its text;
        // Shift+Tab brings it back. The cursor stays on its character.
        let mut editor = typing("- a\n- b", 1);
        type_in(&mut editor, "\t");
        assert_eq!((editor.body().as_str(), editor.col), ("- a\n  - b", 5));
        editor.handle_key(shift_tab);
        assert_eq!((editor.body().as_str(), editor.col), ("- a\n- b", 3));

        // Enter on an empty nested item steps out a level first.
        let mut editor = typing("- a\n  - b", 1);
        type_in(&mut editor, "\n");
        assert_eq!(editor.body(), "- a\n  - b\n  - ");
        type_in(&mut editor, "\n");
        assert_eq!(editor.body(), "- a\n  - b\n- ");
        type_in(&mut editor, "\n");
        assert_eq!(editor.body(), "- a\n  - b\n");

        // Numbers follow: a new sublist starts at one, the rest close up.
        let mut editor = typing("1. a\n2. b\n3. c", 1);
        type_in(&mut editor, "\t");
        assert_eq!(editor.body(), "1. a\n   1. b\n2. c");
        // Stepping out takes the parent's next number, and the items that
        // followed at the old level become its own, from one.
        let mut editor = typing("1. a\n   1. b\n   2. c\n   3. d", 2);
        editor.handle_key(shift_tab);
        assert_eq!(editor.body(), "1. a\n   1. b\n2. c\n   1. d");

        // Tab off a list still indents the text.
        let mut editor = typing("plain", 0);
        type_in(&mut editor, "\t");
        assert_eq!(editor.body(), "plain    ");
    }

    #[test]
    fn backspace_takes_a_marker_off_whole() {
        let cases = [
            ("- [ ] ", "- "),
            ("- ", ""),
            ("  - ", "- "),
            ("> ", ""),
            ("> - ", "> "),
            ("12. ", ""),
            ("-", ""),
        ];
        for (body, result) in cases {
            let mut editor = typing(body, 0);
            type_in(&mut editor, "\u{8}");
            assert_eq!(editor.body(), result, "{body:?}");
        }
        // Just after the marker of an item with text: the marker goes.
        let mut editor = typing("- hoge", 0);
        editor.col = 2;
        type_in(&mut editor, "\u{8}");
        assert_eq!((editor.body().as_str(), editor.col), ("hoge", 0));
    }

    #[test]
    fn opening_a_line_continues_the_list() {
        let mut editor = Editor::new("1. a\n2. b");
        editor.handle_key(key('o'));
        assert_eq!(editor.mode, Mode::Insert);
        assert_eq!((editor.body().as_str(), editor.col), ("1. a\n2. \n3. b", 3));
        let mut editor = Editor::new("- a");
        editor.handle_key(key('O'));
        assert_eq!((editor.body().as_str(), editor.row), ("- \n- a", 0));
    }

    #[test]
    fn yanks_go_to_the_clipboard() {
        let body = "intro\n```rust\nfn main() {}\nlet x = 1;\n```\n```math\nx^2\n```";
        let mut editor = Editor::new(body);
        // From above the block, `yc` takes the next one down, without fences.
        editor.handle_key(key('y'));
        assert_eq!(
            editor.handle_key(key('c')),
            Some(EditorAction::Copy {
                text: "fn main() {}\nlet x = 1;".into(),
                what: "2 lines of rust".into(),
            })
        );
        // Below the last code block, the math block is passed over for it.
        editor.handle_key(key('G'));
        editor.handle_key(key('y'));
        assert!(matches!(
            editor.handle_key(key('c')),
            Some(EditorAction::Copy { what, .. }) if what == "2 lines of rust"
        ));
        assert_eq!(
            Editor::new("no code").handle_key(key('y')).or_else(|| {
                let mut editor = Editor::new("no code");
                editor.handle_key(key('y'));
                editor.handle_key(key('c'))
            }),
            Some(EditorAction::Notice("No code block to copy".into()))
        );
        // `yy` the line, `v…y` the selection.
        let mut editor = Editor::new("alpha\nbeta");
        editor.handle_key(key('y'));
        assert!(matches!(
            editor.handle_key(key('y')),
            Some(EditorAction::Copy { text, .. }) if text == "alpha"
        ));
        editor.handle_key(key('l'));
        editor.handle_key(key('v'));
        editor.handle_key(key('j'));
        assert!(matches!(
            editor.handle_key(key('y')),
            Some(EditorAction::Copy { text, .. }) if text == "lpha\nbe"
        ));
        assert_eq!(editor.mode, Mode::Normal);
        assert_eq!(editor.body(), "alpha\nbeta");
    }

    #[test]
    fn preserves_trailing_newline() {
        let mut editor = Editor::new("one\n");
        assert_eq!(editor.body(), "one\n");
        editor.handle_key(key('G'));
        editor.handle_key(key('i'));
        editor.handle_key(key('二'));
        editor.handle_key(code(KeyCode::Esc));
        assert_eq!(editor.body(), "one\n二");
    }
}
