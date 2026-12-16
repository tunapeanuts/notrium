//! Key dispatch for Normal, Insert, Visual and Command modes.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::{Editor, EditorAction, Mode, char_len, first_nonblank, list};

impl Editor {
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
                    self.retree_near(self.row);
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
                if self.open_branch(true) {
                    return None;
                }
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
                if self.open_branch(false) {
                    return None;
                }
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
                if !self.backspace_branch() && !self.backspace_mark() {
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
            KeyCode::Enter => {
                if !self.enter_branch() {
                    self.enter();
                }
            }
            KeyCode::Tab => {
                if !self.shift_branch(true)
                    && (list::in_code(&self.lines, self.row) || !self.shift_item(true))
                {
                    self.insert_text("    ");
                }
            }
            KeyCode::BackTab => {
                if !self.shift_branch(false) && !list::in_code(&self.lines, self.row) {
                    self.shift_item(false);
                }
            }
            // A space after `|--` starts a branch of a tree.
            KeyCode::Char(' ')
                if !key.modifiers.contains(KeyModifiers::ALT) && self.start_branch() => {}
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
                    value if value == "table" || value.starts_with("table ") => {
                        self.table_command(&value["table".len()..])
                    }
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
