//! Resolved links, `[[WikiLinks]]` and Markdown links to notes, and the
//! reverse links, for the town and its details pane.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::vault::Vault;

#[derive(Default)]
pub struct LinkIndex {
    targets: HashMap<String, usize>,
    pub links: Rc<Vec<(usize, usize)>>,
    incoming: Vec<Vec<usize>>,
}

impl LinkIndex {
    pub fn new(vault: &Vault) -> Self {
        let mut targets = HashMap::new();
        let mut by_title: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_path: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, note) in vault.notes.iter().enumerate() {
            let title = link_key(&note.title);
            let path = link_key(&note.path.with_extension("").to_string_lossy());
            targets.entry(title.clone()).or_insert(index);
            targets.entry(path.clone()).or_insert(index);
            by_title.entry(title).or_default().push(index);
            by_path.entry(path).or_default().push(index);
        }

        let mut links = HashSet::new();
        let mut incoming = vec![Vec::new(); vault.notes.len()];
        for (from, note) in vault.notes.iter().enumerate() {
            for link in &note.links {
                let key = link_key(link);
                let target = targets.get(&key).copied().or_else(|| {
                    key.rsplit('/')
                        .next()
                        .and_then(|basename| targets.get(basename).copied())
                });
                if let Some(to) = target.filter(|&to| to != from) {
                    links.insert((from, to));
                }

                // A title can occur in more than one folder. Keep the
                // existing backlinks behaviour: each matching note lists
                // the source, even though a Graph edge chooses one target.
                let backlink_key = link
                    .trim_end_matches(".md")
                    .replace('\\', "/")
                    .to_lowercase();
                // A path that names no note falls back to its last part,
                // as the Graph's roads do.
                let candidates = if backlink_key.contains('/') {
                    by_path.get(&backlink_key).or_else(|| {
                        backlink_key
                            .rsplit('/')
                            .next()
                            .and_then(|name| by_title.get(name))
                    })
                } else {
                    by_title.get(&backlink_key)
                };
                if let Some(candidates) = candidates {
                    for &to in candidates {
                        if to != from {
                            incoming[to].push(from);
                        }
                    }
                }
            }
        }
        for sources in &mut incoming {
            sources.sort_unstable();
            sources.dedup();
        }
        let mut links: Vec<_> = links.into_iter().collect();
        links.sort_unstable();
        Self {
            targets,
            links: Rc::new(links),
            incoming,
        }
    }

    pub fn resolves(&self, link: &str) -> bool {
        let key = link_key(link);
        self.targets.contains_key(&key)
            || key
                .rsplit('/')
                .next()
                .is_some_and(|name| self.targets.contains_key(name))
    }

    pub fn incoming(&self, note: usize) -> &[usize] {
        self.incoming.get(note).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// Every resolved WikiLink as `(from, to)`, without self-links.
#[cfg(test)]
pub fn directed_links(vault: &Vault) -> Vec<(usize, usize)> {
    LinkIndex::new(vault).links.as_ref().clone()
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
