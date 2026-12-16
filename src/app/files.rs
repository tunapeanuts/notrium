//! The vault's folders and notes as a tree beside the page. `Tab` in
//! Normal mode opens it on the note being written, with the folders down
//! to that note open. `j` `k` choose, `Enter` opens a note or opens and
//! folds a folder, `l` and `h` open and fold one (`h` on anything else goes
//! up to its folder), and `Tab` or `Esc` closes the tree.

use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

use crossterm::event::{KeyCode, KeyEvent};

use crate::{App, vault::Vault};

/// Whether the tree is open, which of its rows is chosen, and which
/// folders are open, by their paths in the vault.
#[derive(Debug, Default)]
pub(crate) struct Files {
    pub open: bool,
    pub chosen: usize,
    pub unfolded: BTreeSet<String>,
}

/// One row of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    /// A folder, by its path in the vault with `/` between its parts, and
    /// how many notes are in it and the folders under it.
    Folder {
        path: String,
        depth: usize,
        notes: usize,
    },
    /// A note, by its index in the vault.
    Note { index: usize, depth: usize },
}

impl Entry {
    pub fn depth(&self) -> usize {
        match self {
            Entry::Folder { depth, .. } | Entry::Note { depth, .. } => *depth,
        }
    }
}

/// The tree's rows from the top of the vault: in every folder its folders
/// first, then its notes, each in order of name, and nothing shown inside a
/// folder that is not in `unfolded`.
pub(crate) fn entries(vault: &Vault, unfolded: &BTreeSet<String>) -> Vec<Entry> {
    #[derive(Default)]
    struct Dir {
        dirs: BTreeMap<String, Dir>,
        notes: Vec<usize>,
        count: usize,
    }
    let mut top = Dir::default();
    for (index, note) in vault.notes.iter().enumerate() {
        let mut dir = &mut top;
        for part in note
            .path
            .parent()
            .into_iter()
            .flat_map(|parent| parent.iter())
        {
            dir = dir
                .dirs
                .entry(part.to_string_lossy().into_owned())
                .or_default();
            dir.count += 1;
        }
        dir.notes.push(index);
    }
    fn walk(
        dir: &Dir,
        at: &str,
        depth: usize,
        vault: &Vault,
        unfolded: &BTreeSet<String>,
        out: &mut Vec<Entry>,
    ) {
        let mut dirs: Vec<_> = dir.dirs.iter().collect();
        dirs.sort_by_key(|(name, _)| name.to_lowercase());
        for (name, inner) in dirs {
            let path = if at.is_empty() {
                name.clone()
            } else {
                format!("{at}/{name}")
            };
            out.push(Entry::Folder {
                path: path.clone(),
                depth,
                notes: inner.count,
            });
            if unfolded.contains(&path) {
                walk(inner, &path, depth + 1, vault, unfolded, out);
            }
        }
        let mut notes = dir.notes.clone();
        notes.sort_by_key(|&index| vault.notes[index].title.to_lowercase());
        out.extend(notes.into_iter().map(|index| Entry::Note { index, depth }));
    }
    let mut out = Vec::new();
    walk(&top, "", 0, vault, unfolded, &mut out);
    out
}

/// The folders a note is in, from the top of the vault down, as paths.
fn folders_of(vault: &Vault, index: usize) -> Vec<String> {
    let mut path = String::new();
    let mut folders = Vec::new();
    if let Some(parent) = vault.notes.get(index).and_then(|note| note.path.parent()) {
        for part in parent.iter() {
            if !path.is_empty() {
                path.push('/');
            }
            path += &part.to_string_lossy();
            folders.push(path.clone());
        }
    }
    folders
}

impl App {
    /// The tree's rows as they stand.
    pub(crate) fn file_entries(&self) -> Vec<Entry> {
        entries(&self.vault, &self.view.files.unfolded)
    }

    /// Opens the tree on the note being written.
    pub(crate) fn open_files(&mut self) {
        let writing = self.view.writing;
        self.view
            .files
            .unfolded
            .extend(folders_of(&self.vault, writing));
        self.view.files.chosen = self
            .file_entries()
            .iter()
            .position(|entry| {
                *entry
                    == Entry::Note {
                        index: writing,
                        depth: entry.depth(),
                    }
            })
            .unwrap_or(0);
        self.view.files.open = true;
    }

    /// A key while the tree is open.
    pub(crate) fn handle_files(&mut self, key: KeyEvent) -> io::Result<()> {
        let entries = self.file_entries();
        let files = &mut self.view.files;
        let last = entries.len().saturating_sub(1);
        files.chosen = files.chosen.min(last);
        let chosen = entries.get(files.chosen).cloned();
        match (key.code, chosen) {
            (KeyCode::Tab | KeyCode::Esc | KeyCode::Char('q'), _) => files.open = false,
            (KeyCode::Char('j') | KeyCode::Down, _) => files.chosen = (files.chosen + 1).min(last),
            (KeyCode::Char('k') | KeyCode::Up, _) => files.chosen = files.chosen.saturating_sub(1),
            (KeyCode::Char('g') | KeyCode::Home, _) => files.chosen = 0,
            (KeyCode::Char('G') | KeyCode::End, _) => files.chosen = last,
            (
                KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right,
                Some(Entry::Note { index, .. }),
            ) => {
                files.open = false;
                if index != self.view.writing {
                    self.open_note(index)?;
                }
            }
            (KeyCode::Enter, Some(Entry::Folder { path, .. })) => {
                if !files.unfolded.remove(&path) {
                    files.unfolded.insert(path);
                }
            }
            (KeyCode::Char('l') | KeyCode::Right, Some(Entry::Folder { path, .. })) => {
                files.unfolded.insert(path);
            }
            (KeyCode::Char('h') | KeyCode::Left, Some(entry)) => match entry {
                Entry::Folder { path, .. } if files.unfolded.contains(&path) => {
                    files.unfolded.remove(&path);
                }
                // Up to the folder it is in.
                entry => {
                    if let Some(up) = entries[..files.chosen]
                        .iter()
                        .rposition(|above| above.depth() < entry.depth())
                    {
                        files.chosen = up;
                    }
                }
            },
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;
    use std::{env, fs};

    fn press(app: &mut App, code: KeyCode) {
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
            .unwrap();
    }

    #[test]
    fn the_tree_opens_on_the_page_and_opens_other_notes() {
        let root = env::temp_dir().join(format!("notrium-files-test-{}", std::process::id()));
        for (path, text) in [
            ("Inbox.md", "inbox"),
            ("Kitchen/Recipes.md", "recipes"),
            ("Kitchen/Soups/Miso.md", "miso"),
            ("archive/Old.md", "old"),
        ] {
            fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            fs::write(root.join(path), text).unwrap();
        }
        let mut app = App::new(Vault::open(root.clone()).unwrap(), false);
        let index = |app: &App, title: &str| {
            app.vault
                .notes
                .iter()
                .position(|note| note.title == title)
                .unwrap()
        };
        let miso = index(&app, "Miso");
        app.open_note(miso).unwrap();

        // Folders before notes, by name; the folders down to the page open.
        press(&mut app, KeyCode::Tab);
        assert!(app.view.files.open);
        let rows: Vec<(usize, String)> = app
            .file_entries()
            .iter()
            .map(|entry| match entry {
                Entry::Folder { path, depth, .. } => (*depth, format!("{path}/")),
                Entry::Note { index, depth } => (*depth, app.vault.notes[*index].title.clone()),
            })
            .collect();
        let expected = [
            (0, "archive/"),
            (0, "Kitchen/"),
            (1, "Kitchen/Soups/"),
            (2, "Miso"),
            (1, "Recipes"),
            (0, "Inbox"),
        ];
        assert_eq!(
            rows,
            expected.map(|(depth, name)| (depth, name.to_string()))
        );
        assert_eq!(app.view.files.chosen, 3);

        // `h` goes up to the folder, then folds it; `Enter` opens it again.
        press(&mut app, KeyCode::Char('h'));
        assert_eq!(app.view.files.chosen, 2);
        press(&mut app, KeyCode::Char('h'));
        assert_eq!(app.file_entries().len(), 5);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.file_entries().len(), 6);

        // Choosing a note opens it and closes the tree; Tab brings it back,
        // and Tab closes it without opening anything.
        press(&mut app, KeyCode::Char('G'));
        press(&mut app, KeyCode::Enter);
        assert!(!app.view.files.open);
        assert_eq!(app.view.writing, index(&app, "Inbox"));
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.view.files.chosen, 5);
        press(&mut app, KeyCode::Tab);
        assert!(!app.view.files.open);
        assert_eq!(app.editor.mode, crate::Mode::Normal);
        fs::remove_dir_all(root).unwrap();
    }
}
