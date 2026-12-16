//! WikiLink resolution for the town.

use std::collections::{HashMap, HashSet};

use crate::vault::Vault;

/// Every resolved wiki link in the vault as `(from, to)`, without self-links.
pub fn directed_links(vault: &Vault) -> Vec<(usize, usize)> {
    let mut index = HashMap::new();
    for (i, note) in vault.notes.iter().enumerate() {
        index.entry(link_key(&note.title)).or_insert(i);
        let path = note
            .path
            .with_extension("")
            .to_string_lossy()
            .replace('\\', "/");
        index.entry(link_key(&path)).or_insert(i);
        if let Some(stem) = note.path.file_stem() {
            index.entry(link_key(&stem.to_string_lossy())).or_insert(i);
        }
    }

    let mut links = HashSet::new();
    for (from, note) in vault.notes.iter().enumerate() {
        for link in &note.links {
            let key = link_key(link);
            let target = index.get(&key).copied().or_else(|| {
                key.rsplit('/')
                    .next()
                    .and_then(|basename| index.get(basename).copied())
            });
            if let Some(to) = target.filter(|&to| to != from) {
                links.insert((from, to));
            }
        }
    }
    let mut links: Vec<_> = links.into_iter().collect();
    links.sort_unstable();
    links
}

/// Whether the wiki link text `link` resolves to a note in the vault.
pub fn resolves(vault: &Vault, link: &str) -> bool {
    let key = link_key(link);
    let basename = key.rsplit('/').next().unwrap_or(&key).to_string();
    vault.notes.iter().any(|note| {
        let path = link_key(&note.path.with_extension("").to_string_lossy());
        let title = link_key(&note.title);
        title == key || path == key || title == basename
    })
}

pub(super) fn link_key(link: &str) -> String {
    link.split('|')
        .next()
        .unwrap_or(link)
        .split('#')
        .next()
        .unwrap_or(link)
        .trim()
        .trim_end_matches(".md")
        .replace('\\', "/")
        .to_lowercase()
}
