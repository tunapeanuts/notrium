//! Plain Markdown notes stored directly in a local directory.

use std::cell::{Ref, RefCell};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);
/// Keep ordinary notes hot while bounding Vault's copy of large collections.
const BODY_CACHE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug)]
struct BodyFilter([u64; 32]);

impl BodyFilter {
    fn from_text(text: &str) -> Self {
        let mut bits = [0; 32];
        let lower = text.to_lowercase();
        for width in 1..=3 {
            for gram in lower.as_bytes().windows(width) {
                for bit in filter_bits(gram) {
                    bits[bit / 64] |= 1 << (bit % 64);
                }
            }
        }
        Self(bits)
    }

    fn might_contain(&self, query: &str) -> bool {
        let bytes = query.as_bytes();
        if bytes.is_empty() {
            return true;
        }
        bytes.windows(bytes.len().min(3)).all(|gram| {
            filter_bits(gram)
                .into_iter()
                .all(|bit| self.0[bit / 64] & (1 << (bit % 64)) != 0)
        })
    }
}

fn filter_bits(bytes: &[u8]) -> [usize; 2] {
    let mut a = 0x811c9dc5_u64;
    let mut b = 0x9e3779b97f4a7c15_u64;
    for byte in bytes {
        a = (a ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
        b = (b ^ u64::from(*byte)).wrapping_mul(0xbf58476d1ce4e5b9);
    }
    [(a as usize) % 2048, (b as usize) % 2048]
}

#[derive(Clone, Debug)]
pub struct Note {
    /// Path relative to the vault root, including the `.md` extension.
    pub path: PathBuf,
    pub title: String,
    /// Some small bodies are kept hot; larger collections are read when needed.
    pub body: Option<String>,
    pub links: Vec<String>,
    search_filter: Option<BodyFilter>,
    words: usize,
    pub excerpt: Option<String>,
    /// Last time the file changed on disk, when the filesystem reports it.
    pub modified: Option<SystemTime>,
}

impl Note {
    /// The top-level folder that holds this note, if it is not at the vault root.
    pub fn collection(&self) -> Option<String> {
        let mut parts = self.path.components();
        let first = parts.next()?;
        parts
            .next()
            .is_some()
            .then(|| first.as_os_str().to_string_lossy().into_owned())
    }

    pub fn words(&self) -> usize {
        self.words
    }
}

/// Words for Latin text, plus one per CJK character so Japanese prose counts sensibly.
pub fn word_count(text: &str) -> usize {
    let mut count = 0;
    let mut in_word = false;
    for character in text.chars() {
        if is_cjk(character) {
            count += 1;
            in_word = false;
        } else if character.is_alphanumeric() {
            if !in_word {
                count += 1;
            }
            in_word = true;
        } else {
            in_word = false;
        }
    }
    count
}

fn is_cjk(character: char) -> bool {
    matches!(character as u32,
        0x3040..=0x30ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0xac00..=0xd7af)
}

/// A folder offered on the home screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Folder {
    /// Every note in the vault.
    All,
    /// A top-level folder, by name.
    Named(String),
    /// The notes at the top of the vault, in no folder.
    Unfiled,
}

impl Folder {
    pub fn label(&self) -> &str {
        match self {
            Folder::All => "All notes",
            Folder::Named(name) => name,
            Folder::Unfiled => "Unfiled",
        }
    }
}

#[derive(Debug)]
pub struct Vault {
    pub root: PathBuf,
    pub notes: Vec<Note>,
    /// Changes when a note is added, removed, or its WikiLinks change.
    pub link_revision: u64,
    /// Changes whenever saved note metadata can affect Home or Calendar.
    pub notes_revision: u64,
    cached_body_bytes: usize,
    total_words: usize,
    recent_cache: RefCell<Option<Vec<usize>>>,
    folders_cache: RefCell<Option<Vec<(Folder, usize)>>>,
}

impl Vault {
    pub fn open(root: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        let root = fs::canonicalize(root)?;
        let mut notes = Vec::new();
        let mut cached_body_bytes = 0;
        scan_directory(&root, &root, &mut notes, &mut cached_body_bytes)?;
        notes.sort_by(|a, b| a.path.cmp(&b.path));
        let total_words = notes.iter().map(Note::words).sum();
        Ok(Self {
            root,
            notes,
            link_revision: 0,
            notes_revision: 0,
            cached_body_bytes,
            total_words,
            recent_cache: RefCell::new(None),
            folders_cache: RefCell::new(None),
        })
    }

    /// Read a note without keeping an extra permanent copy of a large body.
    pub fn read_body(&self, index: usize) -> io::Result<String> {
        let note = self.notes.get(index).ok_or_else(invalid_note_index)?;
        if let Some(body) = &note.body {
            return Ok(body.clone());
        }
        fs::read_to_string(self.checked_path(&note.path)?)
    }

    #[cfg(test)]
    pub fn cached_body_bytes(&self) -> usize {
        self.cached_body_bytes
    }

    pub fn total_words(&self) -> usize {
        self.total_words
    }

    /// Top-level folders and how many notes each holds, sorted by name.
    pub fn collections(&self) -> Vec<(String, usize)> {
        let mut counts = std::collections::BTreeMap::new();
        for note in &self.notes {
            if let Some(name) = note.collection() {
                *counts.entry(name).or_insert(0) += 1;
            }
        }
        counts.into_iter().collect()
    }

    /// The folders the home screen offers, with how many notes each holds:
    /// every note, each top-level folder, then the unfiled notes if any.
    pub fn folders(&self) -> Vec<(Folder, usize)> {
        if let Some(folders) = self.folders_cache.borrow().as_ref() {
            return folders.clone();
        }
        let mut folders = vec![(Folder::All, self.notes.len())];
        folders.extend(
            self.collections()
                .into_iter()
                .map(|(name, count)| (Folder::Named(name), count)),
        );
        let unfiled = self
            .notes
            .iter()
            .filter(|note| note.collection().is_none())
            .count();
        if unfiled > 0 && unfiled < self.notes.len() {
            folders.push((Folder::Unfiled, unfiled));
        }
        *self.folders_cache.borrow_mut() = Some(folders.clone());
        folders
    }

    /// The notes in `folder`, most recently modified first.
    pub fn notes_in(&self, folder: &Folder) -> Vec<usize> {
        self.recent_order()
            .iter()
            .copied()
            .filter(|&index| match folder {
                Folder::All => true,
                Folder::Named(name) => self.notes[index].collection().as_deref() == Some(name),
                Folder::Unfiled => self.notes[index].collection().is_none(),
            })
            .collect()
    }

    /// Note indices, most recently modified first.
    pub fn recent(&self) -> Vec<usize> {
        self.recent_order().clone()
    }

    fn recent_order(&self) -> Ref<'_, Vec<usize>> {
        if self.recent_cache.borrow().is_none() {
            let mut order: Vec<usize> = (0..self.notes.len()).collect();
            order.sort_by(|&a, &b| {
                self.notes[b]
                    .modified
                    .cmp(&self.notes[a].modified)
                    .then(a.cmp(&b))
            });
            *self.recent_cache.borrow_mut() = Some(order);
        }
        Ref::map(self.recent_cache.borrow(), |cache| cache.as_ref().unwrap())
    }

    /// Creates a note at the vault root and returns its index in `notes`.
    pub fn create_note(&mut self, title: &str) -> io::Result<usize> {
        self.create_note_at(None, title)
    }

    /// Creates a note in an existing top-level collection.
    pub fn create_note_in(&mut self, folder: &str, title: &str) -> io::Result<usize> {
        let relative = Path::new(folder);
        if relative.components().count() != 1
            || !relative
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
            || fs::symlink_metadata(self.root.join(relative))?
                .file_type()
                .is_symlink()
            || fs::canonicalize(self.root.join(relative))?.parent() != Some(self.root.as_path())
        {
            return Err(invalid_note_path());
        }
        self.create_note_at(Some(relative), title)
    }

    fn create_note_at(&mut self, folder: Option<&Path>, title: &str) -> io::Result<usize> {
        let base = safe_filename(title);
        let mut suffix = 1;

        loop {
            let name = if suffix == 1 {
                base.clone()
            } else {
                format!("{base} {suffix}")
            };
            let filename = format!("{name}.md");
            let relative =
                folder.map_or_else(|| PathBuf::from(&filename), |folder| folder.join(&filename));
            let collision = self.notes.iter().any(|note| {
                note.path.parent() == relative.parent()
                    && note
                        .path
                        .file_name()
                        .is_some_and(|part| part.to_string_lossy().eq_ignore_ascii_case(&filename))
            });
            if collision {
                suffix += 1;
                continue;
            }

            let path = self.root.join(&relative);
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
            let body_len = body.len();
            let cache = self.cached_body_bytes + body_len <= BODY_CACHE_BYTES;
            self.notes.push(Note {
                path: relative,
                title: name,
                search_filter: (!cache).then(|| BodyFilter::from_text(&body)),
                words: word_count(&body),
                excerpt: first_prose_line(&body),
                body: cache.then_some(body),
                links: Vec::new(),
                modified: Some(SystemTime::now()),
            });
            if cache {
                self.cached_body_bytes += body_len;
            }
            self.total_words += self.notes.last().unwrap().words();
            self.notes_revision = self.notes_revision.wrapping_add(1);
            self.recent_cache.get_mut().take();
            self.folders_cache.get_mut().take();
            self.link_revision = self.link_revision.wrapping_add(1);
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

        let folder = self.notes[index].path.parent().unwrap_or(Path::new(""));
        let links = note_links(&body, folder);
        let note = &mut self.notes[index];
        self.total_words -= note.words();
        if note.links != links {
            self.link_revision = self.link_revision.wrapping_add(1);
        }
        note.links = links;
        self.cached_body_bytes -= note.body.as_ref().map_or(0, String::len);
        note.words = word_count(&body);
        self.total_words += note.words();
        note.excerpt = first_prose_line(&body);
        note.body = if self.cached_body_bytes + body.len() <= BODY_CACHE_BYTES {
            note.search_filter = None;
            self.cached_body_bytes += body.len();
            Some(body)
        } else {
            note.search_filter = Some(BodyFilter::from_text(&body));
            None
        };
        note.modified = Some(SystemTime::now());
        self.notes_revision = self.notes_revision.wrapping_add(1);
        self.recent_cache.get_mut().take();
        Ok(())
    }

    pub fn delete_note(&mut self, index: usize) -> io::Result<()> {
        let note = self.notes.get(index).ok_or_else(invalid_note_index)?;
        let path = self.checked_path(&note.path)?;
        fs::remove_file(path)?;
        self.cached_body_bytes -= self.notes[index].body.as_ref().map_or(0, String::len);
        self.total_words -= self.notes[index].words();
        self.notes.remove(index);
        self.notes_revision = self.notes_revision.wrapping_add(1);
        self.recent_cache.get_mut().take();
        self.folders_cache.get_mut().take();
        self.link_revision = self.link_revision.wrapping_add(1);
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
                } else if self.body_matches(index, &query) {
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

    fn body_matches(&self, index: usize, query: &str) -> bool {
        let note = &self.notes[index];
        if let Some(body) = &note.body {
            return body.to_lowercase().contains(query);
        }
        note.search_filter
            .as_ref()
            .is_some_and(|filter| filter.might_contain(query))
            && self
                .read_body(index)
                .is_ok_and(|body| body.to_lowercase().contains(query))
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

/// The notes a body links to, each once, in the order they first appear:
/// Obsidian-style `[[note]]` targets, and the `.md` files that Markdown
/// links such as `[text](note.md)` point to. `folder` is the note's own
/// folder in the vault, which a Markdown link's path starts from. Aliases,
/// headings and the `.md` are left off the targets.
pub fn note_links(body: &str, folder: &Path) -> Vec<String> {
    let mut found = wiki_targets(body);
    found.extend(markdown_targets(body, folder));
    found.sort_by_key(|&(at, _)| at);
    let mut seen = HashSet::new();
    found
        .into_iter()
        .map(|(_, target)| target)
        .filter(|target| seen.insert(target.to_lowercase()))
        .collect()
}

/// `[[note]]` targets, with where each starts in the body.
fn wiki_targets(body: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(open) = body[at..].find("[[") {
        let start = at + open + 2;
        let Some(close) = body[start..].find("]]") else {
            break;
        };
        let raw = &body[start..start + close];
        let target = raw.split(['|', '#', '^']).next().unwrap_or("").trim();
        if !target.is_empty() {
            found.push((start, target.to_string()));
        }
        at = start + close + 2;
    }
    found
}

/// The notes Markdown links point to, with where each starts in the body.
/// Links in code, fenced or inline, are only examples and are passed over.
fn markdown_targets(body: &str, folder: &Path) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut fence: Option<&str> = None;
    let mut line_start = 0;
    for line in body.split_inclusive('\n') {
        let start = line_start;
        line_start += line.len();
        let trimmed = line.trim_start();
        if let Some(open) = fence {
            if trimmed.starts_with(open) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = ["```", "~~~"]
            .into_iter()
            .find(|open| trimmed.starts_with(open))
        {
            fence = Some(open);
            continue;
        }
        // Between backticks is inline code: every other part.
        let mut part_start = start;
        for (i, part) in line.split('`').enumerate() {
            if i % 2 == 0 {
                let mut at = 0;
                while let Some(open) = part[at..].find("](") {
                    at += open + 2;
                    if let Some(target) =
                        link_destination(&part[at..]).and_then(|path| local_note(path, folder))
                    {
                        found.push((part_start + at, target));
                    }
                }
            }
            part_start += part.len() + 1;
        }
    }
    found
}

/// A link's destination, read from just after its `(`: `<written so>`, or
/// up to a space before a title or the `)` that closes the link.
fn link_destination(rest: &str) -> Option<&str> {
    let rest = rest.trim_start_matches(' ');
    if let Some(inner) = rest.strip_prefix('<') {
        let end = inner.find(['>', '\n'])?;
        return inner[end..].starts_with('>').then(|| &inner[..end]);
    }
    let mut depth = 0usize;
    for (i, ch) in rest.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(&rest[..i]),
            ')' => depth -= 1,
            ' ' | '\t' | '\n' if depth == 0 => return Some(&rest[..i]),
            '\n' => return None,
            _ => {}
        }
    }
    None
}

/// The note a link's destination names, if it is a `.md` file rather than
/// a web address: by name alone, as `[[note]]` would be, when no folder is
/// written, and otherwise as a path from `folder` (or from the vault, if
/// it begins with `/`).
fn local_note(destination: &str, folder: &Path) -> Option<String> {
    let path = destination.split(['#', '?']).next()?;
    // A scheme such as `https:` comes before any slash.
    if path.split('/').next()?.contains(':') {
        return None;
    }
    let path = percent_decode(path).replace('\\', "/");
    let cut = path.len().checked_sub(3)?;
    if !path.is_char_boundary(cut) || !path[cut..].eq_ignore_ascii_case(".md") {
        return None;
    }
    let stem = &path[..cut];
    let name = stem.rsplit('/').next()?;
    if matches!(name, "" | "." | "..") {
        return None;
    }
    if !stem.contains('/') {
        return Some(stem.to_owned());
    }
    let mut parts: Vec<String> = if stem.starts_with('/') {
        Vec::new()
    } else {
        folder
            .components()
            .filter_map(|part| match part {
                Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect()
    };
    for part in stem.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part.to_owned()),
        }
    }
    Some(parts.join("/"))
}

/// `%20` and the like back to the characters they stand for.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let byte = text
            .get(i + 1..i + 3)
            .filter(|hex| bytes[i] == b'%' && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match byte {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn scan_directory(
    root: &Path,
    directory: &Path,
    notes: &mut Vec<Note>,
    cached_body_bytes: &mut usize,
) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            if !entry.file_name().to_string_lossy().starts_with('.') {
                scan_directory(root, &path, notes, cached_body_bytes)?;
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
            let modified = entry.metadata().ok().and_then(|meta| meta.modified().ok());
            let body_len = body.len();
            let cache = *cached_body_bytes + body_len <= BODY_CACHE_BYTES;
            notes.push(Note {
                path: relative.to_path_buf(),
                title,
                links: note_links(&body, relative.parent().unwrap_or(Path::new(""))),
                search_filter: (!cache).then(|| BodyFilter::from_text(&body)),
                words: word_count(&body),
                excerpt: first_prose_line(&body),
                body: cache.then_some(body),
                modified,
            });
            if cache {
                *cached_body_bytes += body_len;
            }
        }
    }
    Ok(())
}

fn first_prose_line(body: &str) -> Option<String> {
    body.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with("```"))
        .map(|line| {
            line.chars()
                .take(160)
                .collect::<String>()
                .replace("[[", "")
                .replace("]]", "")
        })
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

    #[test]
    fn large_vault_loads_bodies_on_demand_and_keeps_search_exact() {
        let path = std::env::temp_dir().join(format!("notrium-lazy-test-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        for index in 0..3 {
            let body = format!(
                "# Note {index}\n\nFirst prose line\n{}\nneedle-{index} {}\n",
                "ordinary text\n".repeat(4 * 1024 * 1024 / 14),
                if index == 2 { "日本語" } else { "" }
            );
            fs::write(path.join(format!("Note {index}.md")), body).unwrap();
        }
        let mut vault = Vault::open(path.clone()).unwrap();
        assert!(vault.cached_body_bytes() <= BODY_CACHE_BYTES);
        let lazy = vault
            .notes
            .iter()
            .position(|note| note.body.is_none())
            .unwrap();
        let needle = format!("needle-{lazy}");
        assert!(vault.read_body(lazy).unwrap().contains(&needle));
        assert_eq!(vault.search(&needle), vec![lazy]);
        assert_eq!(vault.search("日本語"), vec![2]);
        assert_eq!(
            vault.notes[lazy].excerpt.as_deref(),
            Some("First prose line")
        );
        vault
            .save_note(lazy, "# Changed\n\nOnly new text".into())
            .unwrap();
        assert_eq!(vault.search(&needle), Vec::<usize>::new());
        assert_eq!(vault.search("new text"), vec![lazy]);
        assert_eq!(vault.read_body(lazy).unwrap(), "# Changed\n\nOnly new text");
        fs::remove_dir_all(path).unwrap();
    }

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
    fn counts_latin_words_and_cjk_characters() {
        assert_eq!(word_count("A nave, and arch."), 4);
        assert_eq!(word_count("余白は空白 not empty"), 7);
    }

    #[test]
    fn navigation_indexes_follow_saves_additions_and_deletions() {
        let root = TestVault::new();
        fs::create_dir(root.0.join("Daily")).unwrap();
        let mut vault = Vault::open(root.0.clone()).unwrap();
        let first = vault.create_note("First").unwrap();
        let second = vault.create_note("Second").unwrap();
        assert_eq!(vault.recent().len(), 2);
        assert_eq!(vault.folders()[0], (Folder::All, 2));
        let revision = vault.notes_revision;
        vault
            .save_note(first, "# First\n\nA longer thought here".into())
            .unwrap();
        assert!(vault.notes_revision > revision);
        assert_eq!(vault.recent()[0], first);
        assert_eq!(
            vault.total_words(),
            vault.notes.iter().map(Note::words).sum::<usize>()
        );
        vault.create_note_in("Daily", "2025-06-15").unwrap();
        assert!(
            vault
                .folders()
                .iter()
                .any(|item| *item == (Folder::Named("Daily".into()), 1))
        );
        vault.delete_note(second).unwrap();
        assert_eq!(vault.folders()[0], (Folder::All, 2));
        assert_eq!(vault.recent().len(), 2);
        assert_eq!(
            vault.total_words(),
            vault.notes.iter().map(Note::words).sum::<usize>()
        );
    }

    #[test]
    fn extracts_wiki_targets_without_aliases_or_headings() {
        assert_eq!(
            note_links(
                "[[Rose Window|glass]] [[Rose Window#Design]] [[Gothic/Arch#Shape|arch]] [[#Local]]",
                Path::new("")
            ),
            vec!["Rose Window", "Gothic/Arch"]
        );
    }

    #[test]
    fn reads_markdown_links_to_notes_as_markdown_does() {
        let body = "\
- [Actix周辺知識まとめ](Actix周辺知識まとめ.md) — Promise と Future
- [ESMとCJS](<ESMとCJS.md>) and [[Rose Window]]
- [Arch](../Gothic/Arch.md#Shape \"the arch\") [Nave](./Nave%20Plan.md)
- [Vault root](/Index.md) [Note (1)](Note%20(1).md)
- [Web](https://example.com/page.md) [Image](plan.png) [Mail](mailto:a@b.md)
- `[In code](Code.md)` and the [same note](actix周辺知識まとめ.md)

```markdown
[In a block](Block.md)
```
";
        assert_eq!(
            note_links(body, Path::new("Architecture/Notes")),
            vec![
                "Actix周辺知識まとめ",
                "ESMとCJS",
                "Rose Window",
                "Architecture/Gothic/Arch",
                "Architecture/Notes/Nave Plan",
                "Index",
                "Note (1)",
            ]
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
        assert_eq!(
            vault.notes[first].body.as_deref(),
            Some("# Rose- Window\n\n")
        );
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
    fn opens_nested_markdown_and_skips_hidden_directories() {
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
        assert_eq!(
            vault.notes[target].path,
            PathBuf::from("Architecture/Gothic.md")
        );
        assert_eq!(vault.notes[source].links, vec!["Architecture/Gothic"]);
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
