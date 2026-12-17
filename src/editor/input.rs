//! Key dispatch for Normal, Insert, Visual and Command modes. Which key
//! does what comes from the [`Keymap`]; here the actions are carried out.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::{Editor, EditorAction, Mode, char_len, first_nonblank, list};
use crate::keymap::{Action, Key, Keymap, Lookup};

impl Editor {
    /// Answers a key as the standard keys have it.
    #[cfg(test)]
    pub fn handle_key(&mut self, key: KeyEvent) -> Option<EditorAction> {
        self.handle_key_with(key, Keymap::standard())
    }

    pub fn handle_key_with(&mut self, key: KeyEvent, keymap: &Keymap) -> Option<EditorAction> {
        if key.kind == KeyEventKind::Release {
            return None;
        }
        let pressed = Key::from_event(key);
        if self.mode == Mode::Command {
            return match keymap.app_action(pressed) {
                Some(action) => action.app(),
                None => self.handle_command(key),
            };
        }
        match keymap.lookup(self.mode, &mut self.pending, pressed) {
            Lookup::Bound(action) => self.run(action),
            Lookup::Waiting => None,
            Lookup::Unbound => {
                if self.mode == Mode::Insert
                    && let KeyCode::Char(ch) = key.code
                    && !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                {
                    self.insert_text(&ch.to_string());
                }
                None
            }
        }
    }

    /// Carries out `action` in the current mode. The keymap binds each
    /// action only in the modes it suits; the app's own are handed back.
    fn run(&mut self, action: Action) -> Option<EditorAction> {
        let insert = self.mode == Mode::Insert;
        // In Insert mode the cursor may stand after the last character.
        let last_col = |editor: &Self| {
            if insert {
                char_len(&editor.lines[editor.row])
            } else {
                editor.normal_max_col()
            }
        };
        match action {
            Action::MoveLeft => self.col = self.col.saturating_sub(1),
            Action::MoveRight => self.col = (self.col + 1).min(last_col(self)),
            Action::MoveUp | Action::MoveDown | Action::FirstLine | Action::LastLine => {
                self.row = match action {
                    Action::MoveUp => self.row.saturating_sub(1),
                    Action::MoveDown => (self.row + 1).min(self.lines.len() - 1),
                    Action::FirstLine => 0,
                    _ => self.lines.len() - 1,
                };
                self.col = self.col.min(last_col(self));
            }
            Action::LineStart => self.col = 0,
            Action::FirstNonblank => self.col = first_nonblank(&self.lines[self.row]),
            Action::LineEnd => self.col = last_col(self),
            Action::WordForward => self.move_word_forward(),
            Action::WordBackward => self.move_word_backward(),
            Action::WordEnd => self.move_word_end(),
            Action::SearchNext => self.search_next(false),
            Action::SearchPrevious => self.search_next(true),
            Action::Insert => self.enter_insert(),
            Action::InsertLineStart => {
                self.col = first_nonblank(&self.lines[self.row]);
                self.enter_insert();
            }
            Action::Append => {
                self.col = (self.col + 1).min(char_len(&self.lines[self.row]));
                self.enter_insert();
            }
            Action::AppendLineEnd => {
                self.col = char_len(&self.lines[self.row]);
                self.enter_insert();
            }
            Action::OpenBelow => {
                self.checkpoint();
                let opening = self.opening(self.row, true);
                self.col = opening.len();
                self.lines.insert(self.row + 1, opening);
                self.row += 1;
                self.mark_changed();
                self.renumber_after(self.row);
                self.enter_insert_after_change();
            }
            Action::OpenAbove => {
                self.checkpoint();
                let opening = self.opening(self.row, false);
                self.col = opening.len();
                self.lines.insert(self.row, opening);
                self.mark_changed();
                self.renumber_after(self.row);
                self.enter_insert_after_change();
            }
            Action::DeleteChar if insert => self.delete_in_insert(),
            Action::DeleteChar => self.delete_current_char(),
            Action::DeleteLine => self.delete_line(),
            Action::DeleteToLineEnd => self.delete_to_end(false),
            Action::ChangeToLineEnd => self.delete_to_end(true),
            Action::JoinLines => self.join_next_line(),
            Action::Undo => self.undo(),
            Action::CopyLine => {
                return Some(EditorAction::Copy {
                    text: self.lines[self.row].clone(),
                    what: "the line".into(),
                });
            }
            Action::CopyCodeBlock => return Some(self.copy_code()),
            Action::CommandLine => {
                self.mode = Mode::Command;
                self.command = ":".into();
            }
            Action::Find => {
                self.mode = Mode::Command;
                self.command = "/".into();
            }
            Action::Visual if self.mode == Mode::Visual => {
                self.mode = Mode::Normal;
                self.visual_anchor = None;
            }
            Action::Visual => {
                self.mode = Mode::Visual;
                self.visual_anchor = Some((self.row, self.col));
            }
            Action::NormalMode if insert => {
                self.mode = Mode::Normal;
                self.col = self.col.saturating_sub(1).min(self.normal_max_col());
                self.insert_checkpointed = false;
            }
            Action::NormalMode => {
                self.mode = Mode::Normal;
                self.visual_anchor = None;
            }
            Action::DeleteSelection => self.delete_selection(),
            Action::CopySelection => {
                let text = self.selected_text();
                self.mode = Mode::Normal;
                self.visual_anchor = None;
                return text.map(|text| EditorAction::Copy {
                    text,
                    what: "the selection".into(),
                });
            }
            Action::Backspace => {
                if !self.backspace_mark() {
                    self.backspace();
                }
            }
            Action::Newline => self.enter(),
            Action::BreakLine => self.insert_newline(),
            Action::Indent => {
                if list::in_code(&self.lines, self.row) || !self.shift_item(true) {
                    self.insert_text("    ");
                }
            }
            Action::Outdent => {
                if !list::in_code(&self.lines, self.row) {
                    self.shift_item(false);
                }
            }
            app => return app.app(),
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
            KeyCode::Char(ch)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.command.push(ch);
                None
            }
            _ => None,
        }
    }
}
