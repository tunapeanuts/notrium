//! `:table`: an empty Markdown table to fill in, put below the cursor.

use super::{Editor, EditorAction};

/// Columns and rows when `:table` is given no size.
const DEFAULT: (usize, usize) = (3, 2);
/// The most columns and rows `:table` makes.
const MOST: (usize, usize) = (20, 100);

/// The size after `:table`: nothing, `4` columns, or columns by rows as
/// `3x4`, `3×4` or `3 4`. None for anything else.
pub fn size(args: &str) -> Option<(usize, usize)> {
    let args = args.trim();
    if args.is_empty() {
        return Some(DEFAULT);
    }
    let (columns, rows) = match args
        .split_once(['x', 'X', '×'])
        .or_else(|| args.split_once(' '))
    {
        Some((columns, rows)) => (columns.trim(), Some(rows.trim())),
        None => (args, None),
    };
    let columns = columns.parse().ok()?;
    let rows = match rows {
        Some(rows) => rows.parse().ok()?,
        None => DEFAULT.1,
    };
    ((1..=MOST.0).contains(&columns) && (1..=MOST.1).contains(&rows)).then_some((columns, rows))
}

/// The lines of an empty table: a header, the line under it, and `rows`
/// rows, every cell three spaces wide.
pub fn lines(columns: usize, rows: usize) -> Vec<String> {
    let row = |cell: &str| format!("|{}", format!(" {cell} |").repeat(columns));
    let mut table = vec![row("   "), row("---")];
    table.extend((0..rows).map(|_| row("   ")));
    table
}

impl Editor {
    /// `:table` with what followed it: an empty table under the cursor's
    /// line, set apart from text above and below by a blank line, and the
    /// cursor in its first heading cell in Insert mode. Undo takes the
    /// table away with whatever is typed into it before Esc.
    pub(super) fn table_command(&mut self, args: &str) -> Option<EditorAction> {
        let Some((columns, rows)) = size(args) else {
            return Some(EditorAction::Notice(
                "Use :table COLUMNSxROWS, e.g. :table 3x4".into(),
            ));
        };
        self.checkpoint();
        let mut table = lines(columns, rows);
        // On a blank line the table takes its place; else it goes below.
        let at = if self.lines[self.row].trim().is_empty() {
            self.lines.remove(self.row);
            self.row
        } else {
            self.row + 1
        };
        let filled = |line: Option<&String>| line.is_some_and(|line| !line.trim().is_empty());
        if filled(at.checked_sub(1).and_then(|above| self.lines.get(above))) {
            table.insert(0, String::new());
        }
        if filled(self.lines.get(at)) {
            table.push(String::new());
        }
        let header = at + usize::from(table[0].is_empty());
        self.lines.splice(at..at, table);
        self.row = header;
        self.col = 2;
        self.mark_changed();
        self.enter_insert_after_change();
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Mode;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn command(editor: &mut Editor, text: &str) -> Option<EditorAction> {
        let mut last = None;
        for ch in text.chars() {
            last = editor.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
        }
        last.or_else(|| editor.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)))
    }

    #[test]
    fn sizes_are_columns_by_rows() {
        assert_eq!(size(""), Some((3, 2)));
        assert_eq!(size("4"), Some((4, 2)));
        for args in ["3x4", " 3X4 ", "3×4", "3 4"] {
            assert_eq!(size(args), Some((3, 4)), "{args:?}");
        }
        for args in ["0", "3x0", "21x1", "x4", "3x4x5", "three"] {
            assert_eq!(size(args), None, "{args:?}");
        }
    }

    #[test]
    fn a_table_goes_under_the_line_set_apart() {
        let mut editor = Editor::new("Prices\nnext");
        assert_eq!(command(&mut editor, ":table 2x1"), None);
        assert_eq!(
            editor.lines,
            [
                "Prices",
                "",
                "|     |     |",
                "| --- | --- |",
                "|     |     |",
                "",
                "next",
            ]
        );
        assert_eq!((editor.mode, editor.row, editor.col), (Mode::Insert, 2, 2));
        // Typing fills the first heading cell; one undo takes all of it away.
        editor.handle_key(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::NONE));
        assert_eq!(editor.lines[2], "| A    |     |");
        editor.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        editor.handle_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        assert_eq!(editor.lines, ["Prices", "next"]);

        // On a blank line the table takes its place.
        let mut editor = Editor::new("");
        command(&mut editor, ":table");
        assert_eq!(editor.lines.len(), 4);
        assert_eq!(editor.lines[0], "|     |     |     |");
        assert_eq!(editor.row, 0);

        // A size it cannot make is explained, and nothing changes.
        let mut editor = Editor::new("text");
        assert!(matches!(
            command(&mut editor, ":table 0x9"),
            Some(EditorAction::Notice(_))
        ));
        assert_eq!(editor.lines, ["text"]);
    }
}
