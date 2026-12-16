//! Text pasted into the terminal, which arrives whole: it goes in as it
//! was copied, with none of what typing does at Enter or Tab (no list
//! markers carried on, no branches grown), and comes out with one undo.

use super::{Editor, Mode, byte_index, char_len};

impl Editor {
    /// Puts `text` in at the cursor. In Insert mode it joins what is being
    /// typed; in Normal or Visual mode it goes in before the cursor, which
    /// ends on its last character, as Vim's `P` leaves it. On the command
    /// line, only its first line is taken.
    pub fn paste(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if self.mode == Mode::Command {
            self.command += text.lines().next().unwrap_or_default();
            return;
        }
        if text.is_empty() {
            return;
        }
        let insert = self.mode == Mode::Insert;
        if insert {
            self.checkpoint_insert();
        } else {
            self.checkpoint();
            self.mode = Mode::Normal;
            self.visual_anchor = None;
            self.pending = None;
        }
        let byte = byte_index(&self.lines[self.row], self.col);
        let tail = self.lines[self.row].split_off(byte);
        let mut pieces = text.split('\n');
        self.lines[self.row] += pieces.next().unwrap_or_default();
        for piece in pieces {
            self.row += 1;
            self.lines.insert(self.row, piece.to_owned());
        }
        self.col = char_len(&self.lines[self.row]);
        self.lines[self.row] += &tail;
        if !insert {
            self.col = self.col.saturating_sub(1);
        }
        self.mark_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn a_paste_goes_in_as_it_was_copied() {
        // A list and a tree pasted while typing keep their own markers and
        // branches, where Enter would have added more.
        let mut editor = Editor::new("- first");
        editor.row = 0;
        editor.col = 7;
        editor.mode = Mode::Insert;
        editor.paste("\r\n- second\r\n- third");
        assert_eq!(editor.lines, ["- first", "- second", "- third"]);
        assert_eq!((editor.row, editor.col), (2, 7));
        let mut editor = Editor::new("notes/");
        editor.col = 6;
        editor.mode = Mode::Insert;
        editor.paste("\n├── a\n│   └── b\n└── c");
        assert_eq!(editor.lines, ["notes/", "├── a", "│   └── b", "└── c"]);
        // The text after the cursor follows the paste, and one undo takes
        // the paste and what was typed with it away.
        let mut editor = Editor::new("ab");
        editor.col = 1;
        editor.mode = Mode::Insert;
        editor.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        editor.paste("1\n2");
        assert_eq!(editor.lines, ["ax1", "2b"]);
        editor.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        editor.handle_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        assert_eq!(editor.lines, ["ab"]);
    }

    #[test]
    fn a_paste_in_normal_mode_is_no_string_of_commands() {
        let mut editor = Editor::new("ab");
        editor.col = 1;
        editor.paste("dd\nx");
        assert_eq!(editor.lines, ["add", "xb"]);
        assert_eq!((editor.mode, editor.row, editor.col), (Mode::Normal, 1, 0));
        editor.handle_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        assert_eq!(editor.lines, ["ab"]);
        // On the command line, the first line only.
        editor.handle_key(KeyEvent::new(KeyCode::Char(':'), KeyModifiers::NONE));
        editor.paste("table 2x2\nmore");
        assert_eq!(editor.command_text(), ":table 2x2");
    }
}
