//! Derived data reused across frames and invalidated by source revisions.

use super::App;
use crate::{calendar, graph, ui, vault};
use std::{cell::RefCell, collections::HashMap, io, path::PathBuf, rc::Rc, time::Duration};

#[derive(Default)]
struct GraphCache {
    initialized: bool,
    revision: u64,
    links: Rc<Vec<(usize, usize)>>,
    lookup: Rc<graph::LinkIndex>,
    towns: HashMap<usize, Rc<graph::Town>>,
}

struct PreviewCache {
    writing: usize,
    revision: u64,
    width: u16,
    copy: Option<usize>,
    page: Rc<ui::markdown::Page>,
}

struct NoteBodyCache {
    index: usize,
    modified: Option<std::time::SystemTime>,
    path: PathBuf,
    body: Rc<String>,
}

#[derive(Default)]
pub(super) struct AppCaches {
    calendar_cache: calendar::Cache,
    graph_cache: RefCell<GraphCache>,
    preview_cache: RefCell<Option<PreviewCache>>,
    note_body_cache: RefCell<Option<NoteBodyCache>>,
    source_cache: RefCell<ui::write::SourceCache>,
    word_count_cache: RefCell<Option<(usize, u64, usize)>>,
}

impl App {
    pub(crate) fn graph_links(&self) -> Rc<Vec<(usize, usize)>> {
        let mut cache = self.caches.graph_cache.borrow_mut();
        if !cache.initialized || cache.revision != self.vault.link_revision {
            cache.lookup = Rc::new(graph::LinkIndex::new(&self.vault));
            cache.links = Rc::clone(&cache.lookup.links);
            cache.towns.clear();
            cache.revision = self.vault.link_revision;
            cache.initialized = true;
        }
        Rc::clone(&cache.links)
    }

    pub(crate) fn graph_lookup(&self) -> Rc<graph::LinkIndex> {
        self.graph_links();
        Rc::clone(&self.caches.graph_cache.borrow().lookup)
    }

    pub(crate) fn town_for(&self, storeys: usize) -> Rc<graph::Town> {
        let links = self.graph_links();
        let mut cache = self.caches.graph_cache.borrow_mut();
        Rc::clone(
            cache
                .towns
                .entry(storeys)
                .or_insert_with(|| Rc::new(graph::Town::raise(&self.vault, &links, storeys))),
        )
    }

    pub(crate) fn preview_page(&self, width: u16, copy: Option<usize>) -> Rc<ui::markdown::Page> {
        let cache = self.caches.preview_cache.borrow();
        if let Some(previous) = cache.as_ref()
            && previous.writing == self.view.writing
            && previous.width == width
            && previous.copy == copy
            && (previous.revision == self.editor.revision
                || self
                    .view
                    .last_edit
                    .is_some_and(|at| at.elapsed() < Duration::from_millis(180)))
        {
            return Rc::clone(&previous.page);
        }
        drop(cache);
        let page = Rc::new(ui::markdown::typeset(&self.editor.lines, width, copy));
        *self.caches.preview_cache.borrow_mut() = Some(PreviewCache {
            writing: self.view.writing,
            revision: self.editor.revision,
            width,
            copy,
            page: Rc::clone(&page),
        });
        page
    }

    pub(crate) fn note_body(&self, index: usize) -> io::Result<Rc<String>> {
        let note = self.vault.notes.get(index).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "note index is out of range")
        })?;
        let cached = self.caches.note_body_cache.borrow();
        if let Some(cached) = cached.as_ref()
            && cached.index == index
            && cached.modified == note.modified
            && cached.path == note.path
        {
            return Ok(Rc::clone(&cached.body));
        }
        drop(cached);
        let body = Rc::new(self.vault.read_body(index)?);
        *self.caches.note_body_cache.borrow_mut() = Some(NoteBodyCache {
            index,
            modified: note.modified,
            path: note.path.clone(),
            body: Rc::clone(&body),
        });
        Ok(body)
    }

    pub(crate) fn editor_words(&self) -> usize {
        if let Some((writing, revision, words)) = *self.caches.word_count_cache.borrow()
            && writing == self.view.writing
            && revision == self.editor.revision
        {
            return words;
        }
        let words = self
            .editor
            .lines
            .iter()
            .map(|line| vault::word_count(line))
            .sum();
        *self.caches.word_count_cache.borrow_mut() =
            Some((self.view.writing, self.editor.revision, words));
        words
    }

    pub(crate) fn source_visible_line(
        &self,
        row: usize,
        horizontal: usize,
        width: usize,
    ) -> Rc<ratatui::text::Line<'static>> {
        self.caches.source_cache.borrow_mut().get(
            &self.editor,
            self.view.writing,
            self.view.theme,
            row,
            horizontal,
            width,
        )
    }

    pub(crate) fn calendar_dates(
        &self,
        folder: &vault::Folder,
    ) -> Rc<std::collections::BTreeMap<time::Date, Vec<usize>>> {
        self.caches.calendar_cache.get(&self.vault, folder)
    }

    pub(super) fn clear_editor_caches(&self) {
        self.caches.preview_cache.borrow_mut().take();
        self.caches.source_cache.borrow_mut().clear();
        self.caches.word_count_cache.borrow_mut().take();
    }
}
