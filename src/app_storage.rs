//! Persistence actions on the active note.

use std::{io, time::Instant};

use crate::App;

impl App {
    pub(crate) fn cycle_theme(&mut self) {
        self.theme = self.theme.next();
        match self.theme.save(&self.vault.root) {
            Ok(()) => self.set_status(format!("Theme: {}", self.theme.name())),
            Err(error) => self.set_status(format!(
                "Theme: {} (could not save: {error})",
                self.theme.name()
            )),
        }
    }

    pub(crate) fn save_current(&mut self) -> io::Result<()> {
        if self.editor.modified && self.writing < self.vault.notes.len() {
            self.vault.save_note(self.writing, self.editor.body())?;
            self.editor.modified = false;
            self.last_edit = None;
            self.anim.saved_at = Some(Instant::now());
            self.set_status(format!(
                "Saved {}",
                self.vault.notes[self.writing].path.display()
            ));
        }
        Ok(())
    }
}
