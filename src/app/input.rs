//! Input dispatch and state transitions, independent of the terminal loop.

use std::{
    io,
    rc::Rc,
    time::{Duration, Instant},
};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::{
    App, Editor, INK_MS, Mode, Overlay, Screen, calendar, clipboard,
    editor::EditorAction,
    graph,
    keymap::{Action, Key},
    vault,
};

impl App {
    /// Handle one key, then note what changed so the next frames can animate it.
    pub(crate) fn handle_key(&mut self, key: KeyEvent) -> io::Result<()> {
        let screen = self.view.screen;
        let had_overlay = self.view.overlay.is_some();
        let mode = self.editor.mode;
        let selected = self.view.selected;
        let inside = self.view.in_building;
        let back_at = self.view.anim.back_at;
        let typing = screen == Screen::Scriptorium
            && !had_overlay
            && mode == Mode::Insert
            && matches!(key.code, KeyCode::Char(_))
            && !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        let result = self.dispatch_key(key);
        let now = Instant::now();
        if self.view.screen != screen {
            self.view.anim.prev_screen = screen;
            self.view.anim.screen_at = Some(now);
            // The Graph screen opens on the plan of the town, unless the
            // page went back into its building.
            if self.view.screen == Screen::Cloister && self.view.anim.back_at == back_at {
                self.view.in_building = false;
            }
        }
        if self.view.anim.back_at != back_at {
            // The page going back is its own way onto the screen.
            self.view.anim.screen_at = None;
        }
        if self.view.overlay.is_some() && !had_overlay {
            self.view.anim.overlay_at = Some(now);
        }
        if self.editor.mode != mode {
            self.view.anim.prev_mode = mode;
            self.view.anim.mode_at = Some(now);
        }
        if self.view.selected != selected {
            self.view.anim.prev_selected = selected;
            self.view.anim.select_at = Some(now);
        }
        if self.view.in_building && !inside && self.view.anim.back_at == back_at {
            self.view.anim.enter_at = Some(now);
        }
        if inside
            && !self.view.in_building
            && screen == Screen::Cloister
            && self.view.screen == screen
        {
            self.view.anim.leave_at = Some(now);
        }
        self.view
            .anim
            .ink
            .retain(|&(_, _, at)| at.elapsed() < Duration::from_millis(INK_MS));
        if typing && self.editor.mode == Mode::Insert && self.editor.col > 0 && self.view.motion {
            if self.view.anim.ink.len() >= 48 {
                self.view.anim.ink.remove(0);
            }
            self.view
                .anim
                .ink
                .push((self.editor.row, self.editor.col - 1, now));
        }
        result
    }

    /// Text pasted into the terminal: into the note on the page, or the
    /// first line of it into the search or the new note's title.
    pub(crate) fn handle_paste(&mut self, text: &str) {
        let line = text.lines().next().unwrap_or_default();
        match &mut self.view.overlay {
            Some(Overlay::Search {
                query,
                results,
                selected,
            }) => {
                query.push_str(line);
                *results = self.vault.search(query);
                *selected = 0;
            }
            Some(Overlay::NewNote { title }) => title.push_str(line),
            Some(_) => {}
            None if self.view.screen == Screen::Scriptorium => {
                let revision = self.editor.revision;
                self.editor.paste(text);
                if self.editor.revision != revision {
                    self.view.last_edit = Some(Instant::now());
                }
                self.keep_cursor_visible();
            }
            None => {}
        }
    }

    fn dispatch_key(&mut self, key: KeyEvent) -> io::Result<()> {
        if let Some(overlay) = self.view.overlay.take() {
            return self.handle_overlay(overlay, key);
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.save_current()?;
            self.view.should_quit = true;
            return Ok(());
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('t') {
            self.cycle_theme();
            return Ok(());
        }
        if self.view.scenery {
            if key.kind == KeyEventKind::Press {
                match key.code {
                    KeyCode::Esc | KeyCode::Char('f') => self.view.scenery = false,
                    KeyCode::Char('t') => self.cycle_theme(),
                    _ => {}
                }
            }
            return Ok(());
        }
        match self.view.screen {
            Screen::Vestibule => self.handle_home(key),
            Screen::Scriptorium => self.handle_editor(key),
            Screen::Cloister => self.handle_cloister(key),
        }
    }

    fn handle_home(&mut self, key: KeyEvent) -> io::Result<()> {
        let folder = self.home_folder().0;
        let calendar = self.calendar_for(&folder) && !self.view.home_on_folders;
        match key.code {
            KeyCode::Char('f') if key.kind == KeyEventKind::Press && key.modifiers.is_empty() => {
                self.view.scenery = true;
            }
            KeyCode::Char('n') => {
                self.view.overlay = Some(Overlay::NewNote {
                    title: String::new(),
                })
            }
            KeyCode::Char('/') => self.start_search(),
            KeyCode::Char('j') | KeyCode::Down if calendar => {
                self.view.calendar_date = calendar::move_days(self.view.calendar_date, 7)
            }
            KeyCode::Char('k') | KeyCode::Up if calendar => {
                self.view.calendar_date = calendar::move_days(self.view.calendar_date, -7)
            }
            KeyCode::Char('j') | KeyCode::Down => self.home_step(1),
            KeyCode::Char('k') | KeyCode::Up => self.home_step(-1),
            KeyCode::Char('h') | KeyCode::Left if calendar => {
                self.view.calendar_date = calendar::move_days(self.view.calendar_date, -1)
            }
            KeyCode::Char('l') | KeyCode::Right if calendar => {
                self.view.calendar_date = calendar::move_days(self.view.calendar_date, 1)
            }
            KeyCode::Char('h') | KeyCode::Left => self.view.home_on_folders = true,
            KeyCode::Char('l') | KeyCode::Right => self.view.home_on_folders = false,
            KeyCode::Tab | KeyCode::BackTab => {
                self.view.home_on_folders = !self.view.home_on_folders
            }
            KeyCode::Char('c') => self.toggle_calendar(&folder),
            KeyCode::Char('d') => self.ask_to_delete(&folder, calendar),
            KeyCode::Char('[') if calendar => {
                self.view.calendar_date = calendar::move_month(self.view.calendar_date, -1)
            }
            KeyCode::Char(']') if calendar => {
                self.view.calendar_date = calendar::move_month(self.view.calendar_date, 1)
            }
            KeyCode::Char('T') if calendar => self.view.calendar_date = calendar::today(),
            KeyCode::Enter if self.view.home_on_folders => {
                self.view.home_on_folders = false;
                self.view.home_selected = 0;
            }
            KeyCode::Enter if calendar => self.open_calendar_date(&folder)?,
            KeyCode::Enter => {
                let notes = self.vault.notes_in(&self.home_folder().0);
                if let Some(&index) = notes.get(self.view.home_selected) {
                    self.open_note(index)?;
                } else {
                    self.set_status("No notes here yet. Press n to create one.".into());
                }
            }
            KeyCode::Char('r') => {
                let recent = self.vault.recent().first().copied().unwrap_or(0);
                self.open_note(recent)?;
            }
            KeyCode::Char('t') => self.cycle_theme(),
            KeyCode::Char('g') | KeyCode::Char('3') => self.view.screen = Screen::Cloister,
            KeyCode::Char('2') => self.return_to_note(),
            KeyCode::Char('?') => self.view.overlay = Some(Overlay::Help),
            KeyCode::Char('q') | KeyCode::Esc => self.view.should_quit = true,
            _ => {}
        }
        Ok(())
    }

    fn toggle_calendar(&mut self, folder: &vault::Folder) {
        let vault::Folder::Named(name) = folder else {
            self.set_status("Select a folder before choosing Calendar view".into());
            return;
        };
        let mut settings = self.settings.clone();
        let calendar = if settings.calendar_folders.contains(name) {
            settings.calendar_folders.remove(name);
            false
        } else {
            settings.calendar_folders.insert(name.clone());
            true
        };
        match settings.save(&self.vault.root) {
            Ok(()) => {
                self.settings = settings;
                if calendar {
                    self.view.calendar_date = self
                        .calendar_dates(folder)
                        .keys()
                        .next_back()
                        .copied()
                        .unwrap_or_else(calendar::today);
                }
                self.set_status(format!(
                    "{name}: {} view",
                    if calendar { "Calendar" } else { "Notes" }
                ));
            }
            Err(error) => self.set_status(format!("Could not save view: {error}")),
        }
    }

    fn open_calendar_date(&mut self, folder: &vault::Folder) -> io::Result<()> {
        let vault::Folder::Named(name) = folder else {
            return Ok(());
        };
        if let Some(&index) = self
            .calendar_dates(folder)
            .get(&self.view.calendar_date)
            .and_then(|notes| notes.first())
        {
            return self.open_note(index);
        }
        let title = calendar::date_label(self.view.calendar_date);
        let index = self.vault.create_note_in(name, &title)?;
        self.record_backup(self.vault.notes[index].path.clone());
        self.open_note(index)?;
        self.editor.mode = Mode::Insert;
        self.editor.row = 2.min(self.editor.lines.len().saturating_sub(1));
        self.editor.col = 0;
        Ok(())
    }

    fn handle_editor(&mut self, key: KeyEvent) -> io::Result<()> {
        if self.view.files.open {
            // Over the tree of notes, its own keys come first; the app's
            // Ctrl keys, such as save, still work.
            if let Some(action) = self
                .keys
                .app_action(Key::from_event(key))
                .and_then(Action::app)
            {
                return self.handle_editor_action(action);
            }
            return self.handle_files(key);
        }
        let revision = self.editor.revision;
        let action = self.editor.handle_key_with(key, &self.keys);
        if self.editor.revision != revision {
            self.view.last_edit = Some(Instant::now());
        }
        self.keep_cursor_visible();
        if let Some(action) = action {
            self.handle_editor_action(action)?;
        }
        Ok(())
    }

    fn handle_editor_action(&mut self, action: EditorAction) -> io::Result<()> {
        match action {
            EditorAction::Save => self.save_current()?,
            EditorAction::Quit => {
                self.save_current()?;
                self.view.screen = Screen::Vestibule;
            }
            EditorAction::ForceQuit => {
                self.editor = self
                    .vault
                    .notes
                    .get(self.view.writing)
                    .map(|_| {
                        Editor::new(&self.vault.read_body(self.view.writing).unwrap_or_default())
                    })
                    .unwrap_or_else(|| Editor::new(""));
                self.clear_editor_caches();
                self.view.last_edit = None;
                self.view.screen = Screen::Vestibule;
                self.set_status("Unsaved changes discarded".into());
            }
            EditorAction::SaveQuit => {
                self.save_current()?;
                self.view.should_quit = true;
            }
            EditorAction::Search(query) => {
                self.save_current()?;
                let results = self.vault.search(&query);
                self.view.overlay = Some(Overlay::Search {
                    query,
                    results,
                    selected: 0,
                });
            }
            EditorAction::Graph => {
                self.save_current()?;
                self.view.screen = Screen::Cloister;
            }
            EditorAction::Building => self.back_to_building()?,
            EditorAction::Home => {
                self.save_current()?;
                self.view.screen = Screen::Vestibule;
            }
            EditorAction::TogglePreview => self.view.preview = !self.view.preview,
            EditorAction::NewNote => {
                self.view.overlay = Some(Overlay::NewNote {
                    title: String::new(),
                })
            }
            EditorAction::DeleteNote => {
                self.view.overlay = Some(Overlay::DeleteConfirm {
                    index: self.view.writing,
                })
            }
            EditorAction::Files => self.open_files(),
            EditorAction::Help => self.view.overlay = Some(Overlay::Help),
            EditorAction::SearchNotes => {
                self.save_current()?;
                self.start_search();
            }
            EditorAction::Backup(command) => self.handle_backup_command(&command),
            EditorAction::Copy { text, what } => {
                clipboard::copy(&text);
                self.set_status(format!("Copied {what}"));
            }
            EditorAction::Notice(notice) => self.set_status(notice),
        }
        Ok(())
    }

    fn handle_cloister(&mut self, key: KeyEvent) -> io::Result<()> {
        let inside = self.view.in_building;
        match key.code {
            KeyCode::Char('h') | KeyCode::Left if inside => self.walk(-1, 0),
            KeyCode::Char('l') | KeyCode::Right if inside => self.walk(1, 0),
            KeyCode::Char('k') | KeyCode::Up if inside => self.walk(0, 1),
            KeyCode::Char('j') | KeyCode::Down if inside => self.walk(0, -1),
            KeyCode::Char('h') | KeyCode::Left => self.tour(-1, 0, false),
            KeyCode::Char('l') | KeyCode::Right => self.tour(1, 0, false),
            KeyCode::Char('k') | KeyCode::Up => self.tour(0, -1, false),
            KeyCode::Char('j') | KeyCode::Down => self.tour(0, 1, false),
            KeyCode::Char('H') => self.tour(-1, 0, true),
            KeyCode::Char('L') => self.tour(1, 0, true),
            KeyCode::Char('K') => self.tour(0, -1, true),
            KeyCode::Char('J') => self.tour(0, 1, true),
            KeyCode::Tab => self.next_building(1),
            KeyCode::BackTab => self.next_building(-1),
            KeyCode::Home | KeyCode::Char('g') => self.end_of(true),
            KeyCode::End | KeyCode::Char('G') => self.end_of(false),
            KeyCode::Enter if inside => self.open_note(self.view.selected)?,
            // Into the chosen building; a figure has no inside, so its note
            // opens straight away.
            KeyCode::Enter => {
                let town = self.town();
                match town.places.get(self.view.selected) {
                    Some(place) if town.buildings[place.building].style.is_some() => {
                        self.view.in_building = true
                    }
                    Some(_) => self.open_note(self.view.selected)?,
                    None => {}
                }
            }
            KeyCode::Esc | KeyCode::Char('q') if inside => self.view.in_building = false,
            KeyCode::Char('2') => self.return_to_note(),
            KeyCode::Char('t') => self.cycle_theme(),
            KeyCode::Char('u') => self.cycle_ui(),
            KeyCode::Char('1') => self.view.screen = Screen::Vestibule,
            KeyCode::Char('/') => self.start_search(),
            KeyCode::Char('n') => {
                self.view.overlay = Some(Overlay::NewNote {
                    title: String::new(),
                })
            }
            KeyCode::Char('?') => self.view.overlay = Some(Overlay::Help),
            // Back to wherever the cloister was entered from.
            KeyCode::Esc | KeyCode::Char('q') => {
                if self.view.anim.prev_screen == Screen::Scriptorium {
                    self.return_to_note();
                } else {
                    self.view.screen = Screen::Vestibule;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The town the Graph screen draws, as it was last drawn.
    pub(crate) fn town(&self) -> Rc<graph::Town> {
        self.town_for(self.view.graph_storeys)
    }

    /// Choose the piece beside the chosen one in its building: across it, or
    /// up or down it.
    fn walk(&mut self, across: i32, up: i32) {
        if self.view.selected < self.vault.notes.len()
            && let Some(next) = self.town().step(self.view.selected, across, up)
        {
            self.view.selected = next;
        }
    }

    /// Choose the building or figure beside the chosen one on the town
    /// plan (a building's portal): `across` −1 or 1 for left and right,
    /// `down` −1 or 1 for up and down; passing figures by if `buildings`.
    fn tour(&mut self, across: i32, down: i32, buildings: bool) {
        let town = self.town();
        if let Some(place) = town.places.get(self.view.selected)
            && let Some(next) = town.toward(place.building, across, down, buildings)
        {
            self.view.selected = town.buildings[next].hub;
        }
    }

    /// Choose the first piece of the chosen building, or its last; on the
    /// plan, the first building's portal or the last's.
    fn end_of(&mut self, first: bool) {
        let town = self.town();
        let Some(place) = town.places.get(self.view.selected) else {
            return;
        };
        let chosen = if self.view.in_building {
            let along = town.along(place.building);
            if first { along.first() } else { along.last() }.copied()
        } else {
            let at = if first { 0 } else { built(&town) - 1 };
            town.buildings.get(at).map(|building| building.hub)
        };
        if let Some(note) = chosen {
            self.view.selected = note;
        }
    }

    /// Choose the portal of the next building, the largest first, or the
    /// one before, wrapping round; figures are passed by unless the town is
    /// nothing else.
    fn next_building(&mut self, by: isize) {
        let town = self.town();
        let Some(place) = town.places.get(self.view.selected) else {
            return;
        };
        let count = built(&town);
        let next = if place.building < count {
            (place.building as isize + by).rem_euclid(count as isize) as usize
        } else if by > 0 {
            0
        } else {
            count - 1
        };
        self.view.selected = town.buildings[next].hub;
    }

    /// The folder chosen on the home screen, kept in range as folders come
    /// and go.
    fn home_folder(&self) -> (vault::Folder, usize) {
        let mut folders = self.vault.folders();
        let at = self.view.home_folder.min(folders.len() - 1);
        folders.swap_remove(at)
    }

    /// Moves the home screen's choice by `by` within whichever list has the
    /// keys. Choosing another folder starts its notes from the top.
    fn home_step(&mut self, by: isize) {
        let step =
            |at: usize, len: usize| (at as isize + by).rem_euclid(len.max(1) as isize) as usize;
        if self.view.home_on_folders {
            let folders = self.vault.folders().len();
            self.view.home_folder = step(self.view.home_folder.min(folders - 1), folders);
            self.view.home_selected = 0;
            let folder = self.home_folder().0;
            if self.calendar_for(&folder) {
                self.view.calendar_date = self
                    .calendar_dates(&folder)
                    .keys()
                    .next_back()
                    .copied()
                    .unwrap_or_else(calendar::today);
            }
        } else {
            let notes = self.vault.notes_in(&self.home_folder().0).len();
            self.view.home_selected =
                step(self.view.home_selected.min(notes.saturating_sub(1)), notes);
        }
    }

    /// Home's `d`: asks before removing the note chosen in the list, or in
    /// a calendar the chosen day's note.
    fn ask_to_delete(&mut self, folder: &vault::Folder, calendar: bool) {
        let index = if self.view.home_on_folders {
            None
        } else if calendar {
            self.calendar_dates(folder)
                .get(&self.view.calendar_date)
                .and_then(|notes| notes.first())
                .copied()
        } else {
            self.vault
                .notes_in(folder)
                .get(self.view.home_selected)
                .copied()
        };
        match index {
            Some(index) => self.view.overlay = Some(Overlay::DeleteConfirm { index }),
            None => self.set_status("Choose a note, then press d to delete it".into()),
        }
    }

    /// Removes note `index` from disk. The notes after it move up a place,
    /// and if it was the one being written the page takes the next.
    fn delete_note(&mut self, index: usize) -> io::Result<()> {
        let title = self.vault.notes[index].title.clone();
        let path = self.vault.notes[index].path.clone();
        self.vault.delete_note(index)?;
        self.record_backup(path);
        let last = self.vault.notes.len().saturating_sub(1);
        let moved = |at: usize| (if at > index { at - 1 } else { at }).min(last);
        let was_writing = self.view.writing == index;
        self.view.writing = moved(self.view.writing);
        self.view.selected = moved(self.view.selected);
        let shown = self.vault.notes_in(&self.home_folder().0).len();
        self.view.home_selected = self.view.home_selected.min(shown.saturating_sub(1));
        if was_writing {
            self.editor = self
                .vault
                .notes
                .get(self.view.writing)
                .map(|_| Editor::new(&self.vault.read_body(self.view.writing).unwrap_or_default()))
                .unwrap_or_else(|| Editor::new(""));
            self.clear_editor_caches();
        }
        if self.vault.notes.is_empty() {
            self.view.screen = Screen::Vestibule;
        }
        self.set_status(format!("Deleted {title}"));
        Ok(())
    }

    /// Back to the note being written, exactly as it was left (cursor,
    /// scroll and mode included), whatever was browsed in the meantime.
    fn return_to_note(&mut self) {
        if self.vault.notes.is_empty() {
            self.set_status("No notes yet. Press n to create one.".into());
            return;
        }
        self.view.selected = self.view.writing.min(self.vault.notes.len() - 1);
        self.view.screen = Screen::Scriptorium;
    }

    fn handle_overlay(&mut self, overlay: Overlay, key: KeyEvent) -> io::Result<()> {
        match overlay {
            Overlay::Search {
                mut query,
                mut results,
                mut selected,
            } => {
                match key.code {
                    KeyCode::Esc => return Ok(()),
                    KeyCode::Enter => {
                        if let Some(index) = results.get(selected).copied() {
                            self.open_found(index, &query)?;
                        }
                        return Ok(());
                    }
                    KeyCode::Up => selected = selected.saturating_sub(1),
                    KeyCode::Down => selected = (selected + 1).min(results.len().saturating_sub(1)),
                    KeyCode::Backspace => {
                        query.pop();
                        results = self.vault.search(&query);
                        selected = 0;
                    }
                    KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                        query.push(c);
                        results = self.vault.search(&query);
                        selected = 0;
                    }
                    _ => {}
                }
                self.view.overlay = Some(Overlay::Search {
                    query,
                    results,
                    selected,
                });
            }
            Overlay::NewNote { mut title } => {
                match key.code {
                    KeyCode::Esc => return Ok(()),
                    KeyCode::Enter => {
                        let title = if title.trim().is_empty() {
                            "Untitled"
                        } else {
                            title.trim()
                        };
                        let index = self.vault.create_note(title)?;
                        let path = self.vault.notes[index].path.clone();
                        self.record_backup(path);
                        self.open_note(index)?;
                        self.editor.mode = Mode::Insert;
                        self.editor.row = 2.min(self.editor.lines.len().saturating_sub(1));
                        self.editor.col = 0;
                        self.view.anim.saved_at = Some(Instant::now());
                        self.set_status(format!("Created {title}"));
                        return Ok(());
                    }
                    KeyCode::Backspace => {
                        title.pop();
                    }
                    KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                        title.push(c)
                    }
                    _ => {}
                }
                self.view.overlay = Some(Overlay::NewNote { title });
            }
            Overlay::DeleteConfirm { index } => {
                if matches!(key.code, KeyCode::Char('y') | KeyCode::Enter)
                    && index < self.vault.notes.len()
                {
                    self.delete_note(index)?;
                }
            }
            // The help scrolls with j and k; any other key closes it.
            Overlay::Help => match key.code {
                KeyCode::Char('j') | KeyCode::Down => {
                    self.view.help_scroll = (self.view.help_scroll + 1).min(self.view.help_hidden);
                    self.view.overlay = Some(Overlay::Help);
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    self.view.help_scroll = self.view.help_scroll.saturating_sub(1);
                    self.view.overlay = Some(Overlay::Help);
                }
                _ => self.view.help_scroll = 0,
            },
        }
        Ok(())
    }

    fn start_search(&mut self) {
        self.view.overlay = Some(Overlay::Search {
            query: String::new(),
            results: self.vault.search(""),
            selected: 0,
        });
    }

    /// From the page back to the Graph: into the building the note being
    /// written stands in, its piece chosen, or onto the town plan with its
    /// figure chosen if it has no links.
    fn back_to_building(&mut self) -> io::Result<()> {
        self.save_current()?;
        if self.view.writing >= self.vault.notes.len() {
            return Ok(());
        }
        self.view.selected = self.view.writing;
        self.view.screen = Screen::Cloister;
        let town = self.town();
        self.view.in_building = town
            .places
            .get(self.view.selected)
            .is_some_and(|place| town.buildings[place.building].style.is_some());
        self.view.anim.back_at = Some(Instant::now());
        Ok(())
    }

    pub(crate) fn open_note(&mut self, index: usize) -> io::Result<()> {
        if index >= self.vault.notes.len() {
            self.set_status("No notes yet. Press n to create one.".into());
            return Ok(());
        }
        self.save_current()?;
        self.view.selected = index;
        self.view.writing = index;
        self.editor = Editor::new(&self.vault.read_body(index)?);
        self.clear_editor_caches();
        self.view.screen = Screen::Scriptorium;
        self.set_status(format!("Opened {}", self.vault.notes[index].path.display()));
        Ok(())
    }

    /// Opens a note the search found, with the cursor where its text first
    /// holds `query` and that line a third of the way down the page, or at
    /// the top if only its title matched.
    fn open_found(&mut self, index: usize, query: &str) -> io::Result<()> {
        self.open_note(index)?;
        if index >= self.vault.notes.len() || !self.editor.find(query.trim()) {
            return Ok(());
        }
        let width = self.view.view_width;
        let mut room = self.view.view_rows / 3;
        let mut top = self.editor.row;
        while top > 0 {
            let rows = self.source_rows(top - 1, width).starts.len();
            if rows > room {
                break;
            }
            room -= rows;
            top -= 1;
        }
        self.editor.scroll = top;
        self.keep_cursor_visible();
        Ok(())
    }

    fn keep_cursor_visible(&mut self) {
        let (top, _) = crate::ui::write::fit_scroll(
            self,
            self.editor.scroll,
            self.view.view_rows,
            self.view.view_width,
        );
        self.editor.scroll = top;
    }
}

/// How many of the town's buildings come before its figures, or every one
/// of them if it has nothing but figures.
fn built(town: &graph::Town) -> usize {
    match town.buildings.iter().filter(|b| b.style.is_some()).count() {
        0 => town.buildings.len(),
        count => count,
    }
}
