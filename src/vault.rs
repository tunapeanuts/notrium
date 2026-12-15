//! Plain Markdown notes stored directly in a local directory.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
pub struct Note {
    /// Path relative to the vault root, including the `.md` extension.
    pub path: PathBuf,
    pub title: String,
    pub body: String,
    pub links: Vec<String>,
}

#[derive(Debug)]
pub struct Vault {
    pub root: PathBuf,
    pub notes: Vec<Note>,
}

impl Vault {
    pub fn open(root: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        let root = fs::canonicalize(root)?;
        let mut notes = Vec::new();
        scan_directory(&root, &root, &mut notes)?;
        notes.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Self { root, notes })
    }

    /// Creates a note at the vault root and returns its index in `notes`.
    pub fn create_note(&mut self, title: &str) -> io::Result<usize> {
        let base = safe_filename(title);
        let mut suffix = 1;

        loop {
            let name = if suffix == 1 {
                base.clone()
            } else {
                format!("{base} {suffix}")
            };
            let filename = format!("{name}.md");
            let collision = self.notes.iter().any(|note| {
                note.path
                    .file_name()
                    .is_some_and(|part| part.to_string_lossy().eq_ignore_ascii_case(&filename))
            });
            if collision {
                suffix += 1;
                continue;
            }

            let path = self.root.join(&filename);
            let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    suffix += 1;
                    continue;
                }
                Err(error) => return Err(error),
            };
            let body = format!("# {name}\n\n");
            if let Err(error) = file.write_all(body.as_bytes()) {
                drop(file);
                let _ = fs::remove_file(path);
                return Err(error);
            }
            self.notes.push(Note {
                path: PathBuf::from(filename),
                title: name,
                body,
                links: Vec::new(),
            });
            return Ok(self.notes.len() - 1);
        }
    }

    /// Replaces the on-disk note atomically before updating the in-memory copy.
    pub fn save_note(&mut self, index: usize, body: String) -> io::Result<()> {
        let note = self.notes.get(index).ok_or_else(invalid_note_index)?;
        let path = self.checked_path(&note.path)?;
        let parent = path.parent().ok_or_else(invalid_note_path)?;
        let permissions = fs::metadata(&path)?.permissions();

        let (temporary_path, mut temporary_file) = loop {
            let nonce = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
            let temporary_path =
                parent.join(format!(".notrium-{}-{nonce}.tmp", std::process::id()));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary_path)
            {
                Ok(file) => break (temporary_path, file),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        };

        let result = temporary_file
            .write_all(body.as_bytes())
            .and_then(|_| temporary_file.flush())
            .and_then(|_| temporary_file.set_permissions(permissions));
        drop(temporary_file);
        if let Err(error) = result.and_then(|_| fs::rename(&temporary_path, &path)) {
            let _ = fs::remove_file(temporary_path);
            return Err(error);
        }

        let note = &mut self.notes[index];
        note.links = wiki_links(&body);
        note.body = body;
        Ok(())
    }

    pub fn delete_note(&mut self, index: usize) -> io::Result<()> {
        let note = self.notes.get(index).ok_or_else(invalid_note_index)?;
        let path = self.checked_path(&note.path)?;
        fs::remove_file(path)?;
        self.notes.remove(index);
        Ok(())
    }

    /// Search titles by exact, prefix, substring, and subsequence match, then bodies by substring.
    pub fn search(&self, query: &str) -> Vec<usize> {
        let query = query.trim().to_lowercase();
        let mut matches: Vec<(u8, usize, usize)> = self
            .notes
            .iter()
            .enumerate()
            .filter_map(|(index, note)| {
                if query.is_empty() {
                    return Some((0, 0, index));
                }
                let title = note.title.to_lowercase();
                let (rank, distance) = if title == query {
                    (0, 0)
                } else if title.starts_with(&query) {
                    (1, 0)
                } else if title.contains(&query) {
                    (2, 0)
                } else if let Some(distance) = fuzzy_distance(&title, &query) {
                    (3, distance)
                } else if note.body.to_lowercase().contains(&query) {
                    (4, 0)
                } else {
                    return None;
                };
                Some((rank, distance, index))
            })
            .collect();
        matches.sort_unstable();
        matches.into_iter().map(|(_, _, index)| index).collect()
    }

    pub fn backlinks(&self, index: usize) -> Vec<usize> {
        let Some(target) = self.notes.get(index) else {
            return Vec::new();
        };
        let path_without_extension = target.path.with_extension("");
        let path_key = path_without_extension
            .to_string_lossy()
            .replace('\\', "/")
            .to_lowercase();
        let title_key = target.title.to_lowercase();
        self.notes
            .iter()
            .enumerate()
            .filter_map(|(source_index, source)| {
                (source_index != index
                    && source.links.iter().any(|link| {
                        let link = link
                            .trim_end_matches(".md")
                            .replace('\\', "/")
                            .to_lowercase();
                        if link.contains('/') {
                            link == path_key
                        } else {
                            link == title_key
                        }
                    }))
                .then_some(source_index)
            })
            .collect()
    }

    fn checked_path(&self, relative: &Path) -> io::Result<PathBuf> {
        if relative.as_os_str().is_empty()
            || relative
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
            || !relative
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
        {
            return Err(invalid_note_path());
        }
        let path = self.root.join(relative);
        let parent = path.parent().ok_or_else(invalid_note_path)?;
        if !fs::canonicalize(parent)?.starts_with(&self.root) {
            return Err(invalid_note_path());
        }
        if let Ok(metadata) = fs::symlink_metadata(&path)
            && (metadata.file_type().is_symlink() || !metadata.is_file())
        {
            return Err(invalid_note_path());
        }
        Ok(path)
    }
}

/// The number of skipped title characters in a subsequence match.
fn fuzzy_distance(title: &str, query: &str) -> Option<usize> {
    if query.chars().count() < 2 {
        return None;
    }
    let title = title.chars().collect::<Vec<_>>();
    let mut cursor = 0;
    let mut distance = 0;
    for character in query.chars() {
        let gap = title
            .get(cursor..)?
            .iter()
            .position(|candidate| *candidate == character)?;
        cursor += gap + 1;
        distance += gap;
    }
    Some(distance)
}

/// Extracts unique Obsidian-style `[[note]]` targets. Aliases and headings are omitted.
pub fn wiki_links(body: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut seen = HashSet::new();
    let mut remaining = body;
    while let Some(open) = remaining.find("[[") {
        remaining = &remaining[open + 2..];
        let Some(close) = remaining.find("]]") else {
            break;
        };
        let raw = &remaining[..close];
        let target = raw.split(['|', '#', '^']).next().unwrap_or("").trim();
        if !target.is_empty() && seen.insert(target.to_lowercase()) {
            links.push(target.to_string());
        }
        remaining = &remaining[close + 2..];
    }
    links
}

fn scan_directory(root: &Path, directory: &Path, notes: &mut Vec<Note>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            if !entry.file_name().to_string_lossy().starts_with('.') {
                scan_directory(root, &path, notes)?;
            }
        } else if file_type.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
        {
            let relative = path.strip_prefix(root).map_err(|_| invalid_note_path())?;
            let title = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            let body = fs::read_to_string(&path)?;
            notes.push(Note {
                path: relative.to_path_buf(),
                title,
                links: wiki_links(&body),
                body,
            });
        }
    }
    Ok(())
}

fn safe_filename(title: &str) -> String {
    let mut result = String::new();
    for character in title.trim().chars() {
        let replacement = if character.is_control() || "/\\<>:\"|?*".contains(character) {
            '-'
        } else {
            character
        };
        if result.len() + replacement.len_utf8() > 180 {
            break;
        }
        result.push(replacement);
    }
    let result = result.trim_matches(|character: char| {
        character.is_whitespace() || character == '.' || character == '-'
    });
    if result.is_empty() {
        "Untitled".to_string()
    } else {
        result.to_string()
    }
}

fn invalid_note_index() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "note index is out of range")
}

fn invalid_note_path() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "note path leaves the vault")
}

#[cfg(test)]
mod tests {
    use super::*;

    static NEXT_TEST_VAULT: AtomicU64 = AtomicU64::new(0);

    struct TestVault(PathBuf);

    impl TestVault {
        fn new() -> Self {
            let id = NEXT_TEST_VAULT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("notrium-vault-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestVault {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn extracts_wiki_targets_without_aliases_or_headings() {
        assert_eq!(
            wiki_links(
                "[[Rose Window|glass]] [[Rose Window#Design]] [[Gothic/Arch#Shape|arch]] [[#Local]]"
            ),
            vec!["Rose Window", "Gothic/Arch"]
        );
    }

    #[test]
    fn creates_safe_unique_filenames_and_searches_titles_before_bodies() {
        let root = TestVault::new();
        let mut vault = Vault::open(root.0.clone()).unwrap();
        let first = vault.create_note("../Rose: Window").unwrap();
        let second = vault.create_note("../Rose: Window").unwrap();
        assert_eq!(vault.notes[first].title, "Rose- Window");
        assert_eq!(vault.notes[second].title, "Rose- Window 2");
        assert_eq!(vault.notes[first].body, "# Rose- Window\n\n");
        vault
            .save_note(first, "# Rose- Window\n\nA nave and arch.".into())
            .unwrap();
        assert_eq!(vault.search("rose"), vec![first, second]);
        assert_eq!(vault.search("nave"), vec![first]);
        assert_eq!(vault.search("rsw"), vec![first, second]);
        assert!(
            vault.notes[first]
                .path
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
        );
    }

    #[test]
    fn opens_nested_markdown_and_resolves_backlinks() {
        let root = TestVault::new();
        fs::create_dir_all(root.0.join("Architecture")).unwrap();
        fs::create_dir_all(root.0.join(".obsidian")).unwrap();
        fs::write(root.0.join("Architecture/Gothic.md"), "# Gothic").unwrap();
        fs::write(
            root.0.join("Index.md"),
            "See [[Architecture/Gothic|Gothic]]",
        )
        .unwrap();
        fs::write(root.0.join(".obsidian/ignored.md"), "# Hidden").unwrap();
        let vault = Vault::open(root.0.clone()).unwrap();
        assert_eq!(vault.notes.len(), 2);
        let target = vault
            .notes
            .iter()
            .position(|note| note.title == "Gothic")
            .unwrap();
        let source = vault
            .notes
            .iter()
            .position(|note| note.title == "Index")
            .unwrap();
        assert_eq!(vault.backlinks(target), vec![source]);
    }

    #[cfg(unix)]
    #[test]
    fn atomic_save_preserves_private_note_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let root = TestVault::new();
        let mut vault = Vault::open(root.0.clone()).unwrap();
        let index = vault.create_note("Private").unwrap();
        let path = root.0.join(&vault.notes[index].path);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();

        vault
            .save_note(index, "# Private\n\nA thought.".into())
            .unwrap();

        let mode = fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}
