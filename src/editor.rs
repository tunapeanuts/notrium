//! A small, character-indexed Vim-style editor for the note body.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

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
    Home,
    TogglePreview,
    ToggleSidebar,
    NewNote,
    DeleteNote,
}

#[derive(Clone)]
struct Snapshot {
    lines: Vec<String>,
    row: usize,
    col: usize,
}

/// `col` is a Unicode scalar value index, never a byte offset.
pub struct Editor {
    pub lines: Vec<String>,
    pub row: usize,
    pub col: usize,
    pub scroll: usize,
    pub mode: Mode,
    pub modified: bool,
    command: String,
    pending: Option<char>,
    visual_anchor: Option<(usize, usize)>,
    search_query: String,
    history: Vec<Snapshot>,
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
            command: String::new(),
            pending: None,
            visual_anchor: None,
            search_query: String::new(),
            history: Vec::new(),
            insert_checkpointed: false,
        }
    }

    pub fn body(&self) -> String {
        self.lines.join("\n")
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
                KeyCode::Char('b') => Some(EditorAction::ToggleSidebar),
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
        let visual = self.mode == Mode::Visual;
        if key.code == KeyCode::Esc {
            self.mode = Mode::Normal;
            self.visual_anchor = None;
            self.pending = None;
            return None;
        }
        if key.code == KeyCode::Char('v') {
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
        if visual && matches!(key.code, KeyCode::Char('d' | 'x')) {
            self.delete_selection();
            return None;
        }

        if !visual {
            match (self.pending.take(), key.code) {
                (Some('g'), KeyCode::Char('g')) => {
                    self.row = 0;
                    self.clamp_col();
                    return None;
                }
                (Some('d'), KeyCode::Char('d')) => {
                    self.delete_line();
                    return None;
                }
                _ => {}
            }
        }

        match key.code {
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
            KeyCode::Char('$') | KeyCode::End => self.col = self.normal_max_col(),
            KeyCode::Char('G') => {
                self.row = self.lines.len() - 1;
                self.clamp_col();
            }
            KeyCode::Char('g') if !visual => self.pending = Some('g'),
            KeyCode::Char('d') if !visual => self.pending = Some('d'),
            KeyCode::Char('i') if !visual => self.enter_insert(),
            KeyCode::Char('a') if !visual => {
                self.col = (self.col + 1).min(char_len(&self.lines[self.row]));
                self.enter_insert();
            }
            KeyCode::Char('o') if !visual => {
                self.checkpoint();
                self.lines.insert(self.row + 1, String::new());
                self.row += 1;
                self.col = 0;
                self.modified = true;
                self.enter_insert_after_change();
            }
            KeyCode::Char('O') if !visual => {
                self.checkpoint();
                self.lines.insert(self.row, String::new());
                self.col = 0;
                self.modified = true;
                self.enter_insert_after_change();
            }
            KeyCode::Char('x') if !visual => self.delete_current_char(),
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
            KeyCode::Backspace => self.backspace(),
            KeyCode::Delete => self.delete_in_insert(),
            KeyCode::Enter => self.insert_newline(),
            KeyCode::Tab => self.insert_text("    "),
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
                    "home" => Some(EditorAction::Home),
                    "preview" => Some(EditorAction::TogglePreview),
                    "sidebar" => Some(EditorAction::ToggleSidebar),
                    "new" => Some(EditorAction::NewNote),
                    "delete" | "rm" => Some(EditorAction::DeleteNote),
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
            self.history.remove(0);
        }
        self.history.push(Snapshot {
            lines: self.lines.clone(),
            row: self.row,
            col: self.col,
        });
    }

    fn checkpoint_insert(&mut self) {
        if !self.insert_checkpointed {
            self.checkpoint();
            self.insert_checkpointed = true;
        }
    }

    fn undo(&mut self) {
        if let Some(previous) = self.history.pop() {
            self.lines = previous.lines;
            self.row = previous.row;
            self.col = previous.col;
            // An undo can restore a snapshot from before the most recent save.
            // Its text then differs from the on-disk note and must be saved.
            self.modified = true;
            self.scroll = self.scroll.min(self.row);
            self.clamp_col();
        }
    }

    fn insert_text(&mut self, text: &str) {
        self.checkpoint_insert();
        let byte = byte_index(&self.lines[self.row], self.col);
        self.lines[self.row].insert_str(byte, text);
        self.col += char_len(text);
        self.modified = true;
    }

    fn insert_newline(&mut self) {
        self.checkpoint_insert();
        let byte = byte_index(&self.lines[self.row], self.col);
        let tail = self.lines[self.row].split_off(byte);
        self.row += 1;
        self.lines.insert(self.row, tail);
        self.col = 0;
        self.modified = true;
    }

    fn backspace(&mut self) {
        if self.col > 0 {
            self.checkpoint_insert();
            let end = byte_index(&self.lines[self.row], self.col);
            let start = byte_index(&self.lines[self.row], self.col - 1);
            self.lines[self.row].replace_range(start..end, "");
            self.col -= 1;
            self.modified = true;
        } else if self.row > 0 {
            self.checkpoint_insert();
            let current = self.lines.remove(self.row);
            self.row -= 1;
            self.col = char_len(&self.lines[self.row]);
            self.lines[self.row].push_str(&current);
            self.modified = true;
        }
    }

    fn delete_in_insert(&mut self) {
        if self.col < char_len(&self.lines[self.row]) {
            self.checkpoint_insert();
            let start = byte_index(&self.lines[self.row], self.col);
            let end = byte_index(&self.lines[self.row], self.col + 1);
            self.lines[self.row].replace_range(start..end, "");
            self.modified = true;
        } else if self.row + 1 < self.lines.len() {
            self.checkpoint_insert();
            let next = self.lines.remove(self.row + 1);
            self.lines[self.row].push_str(&next);
            self.modified = true;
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
        self.modified = true;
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
        self.modified = true;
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
            self.modified = true;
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

    fn normal_max_col(&self) -> usize {
        char_len(&self.lines[self.row]).saturating_sub(1)
    }

    fn clamp_col(&mut self) {
        self.col = self.col.min(self.normal_max_col());
    }
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn byte_index(s: &str, char_index: usize) -> usize {
    s.char_indices()
        .nth(char_index)
        .map_or(s.len(), |(byte, _)| byte)
}

#[cfg(test)]
mod tests {
    use super::*;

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
