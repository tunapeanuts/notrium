use super::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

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
    // The app's `/` searches every note; searching the page is `find`.
    let (keys, _) = crate::keymap::Keymap::with_user(&crate::keymap::KeyTables {
        normal: [("/".into(), "find".into())].into(),
        ..Default::default()
    });
    editor.handle_key_with(key('/'), &keys);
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
fn find_goes_to_the_first_match_whatever_its_case() {
    let mut editor = Editor::new("# Notes\n\nÉtude de Rust\n本文の rust と RUST");
    assert!(editor.find("rust"));
    assert_eq!((editor.row, editor.col), (2, 9));
    editor.handle_key(key('n'));
    assert_eq!((editor.row, editor.col), (3, 4));
    editor.handle_key(key('n'));
    assert_eq!((editor.row, editor.col), (3, 11));
    editor.handle_key(key('N'));
    assert_eq!((editor.row, editor.col), (3, 4));
    assert!(editor.find("étude"));
    assert_eq!((editor.row, editor.col), (2, 0));
    // A match at the very start is found, not skipped for the next one.
    assert!(editor.find("# notes"));
    assert_eq!((editor.row, editor.col), (0, 0));
    assert!(!editor.find("python"));
    assert_eq!((editor.row, editor.col), (0, 0));
    // A letter that lowers to two chars keeps the columns after it right.
    let mut editor = Editor::new("İstanbul rust");
    assert!(editor.find("RUST"));
    assert_eq!((editor.row, editor.col), (0, 9));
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

#[test]
fn ctrl_a_and_ctrl_e_go_to_the_ends_of_the_line() {
    let ctrl = |ch| KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL);
    let mut editor = Editor::new("  some words");
    editor.handle_key(key('A'));
    assert_eq!(editor.mode, Mode::Insert);
    editor.handle_key(ctrl('a'));
    assert_eq!(editor.col, 0);
    // In Insert mode the cursor may stand after the last character.
    editor.handle_key(ctrl('e'));
    assert_eq!(editor.col, 12);
    editor.handle_key(code(KeyCode::Esc));
    editor.handle_key(ctrl('a'));
    assert_eq!(editor.col, 0);
    editor.handle_key(ctrl('e'));
    assert_eq!(editor.col, 11);
    assert_eq!(editor.body(), "  some words");
}
