//! Persistence actions on the active note.

use std::{io, path::PathBuf, time::Instant};

use crate::{App, backup, graph_ui::UiChoice, settings};

impl App {
    pub(crate) fn cycle_theme(&mut self) {
        self.view.theme = self.view.theme.next();
        match self.view.theme.save(&self.vault.root) {
            Ok(()) => self.set_status(format!("Theme: {}", self.view.theme.name())),
            Err(error) => self.set_status(format!(
                "Theme: {} (could not save: {error})",
                self.view.theme.name()
            )),
        }
    }

    /// The Graph's next ui: the theme's, then each ui in turn.
    pub(crate) fn cycle_ui(&mut self) {
        self.view.ui = self.view.ui.next();
        let ui = self.graph_ui().name;
        let named = match self.view.ui {
            UiChoice::Theme => format!("Graph ui: as the theme ({ui})"),
            UiChoice::Chosen(_) => format!("Graph ui: {ui}"),
        };
        match self.view.ui.save(&self.vault.root) {
            Ok(()) => self.set_status(named),
            Err(error) => self.set_status(format!("{named} (could not save: {error})")),
        }
    }

    pub(crate) fn save_current(&mut self) -> io::Result<()> {
        if self.editor.modified && self.view.writing < self.vault.notes.len() {
            let path = self.vault.notes[self.view.writing].path.clone();
            self.vault
                .save_note(self.view.writing, self.editor.body())?;
            self.editor.modified = false;
            self.view.last_edit = None;
            self.view.anim.saved_at = Some(Instant::now());
            self.set_status(format!(
                "Saved {}",
                self.vault.notes[self.view.writing].path.display()
            ));
            self.record_backup(path);
        }
        Ok(())
    }

    pub(crate) fn record_backup(&mut self, path: PathBuf) {
        if self.settings.backup.enabled
            && let Err(error) = self.backup.record(&self.vault.root, &path, Instant::now())
        {
            self.set_status(format!("Note saved; Git backup queue error: {error}"));
        }
    }

    pub(crate) fn commit_backup(&mut self) -> io::Result<usize> {
        if !self.settings.backup.enabled {
            return Ok(0);
        }
        self.backup.commit_pending(&self.vault.root)
    }

    pub(crate) fn handle_backup_command(&mut self, command: &str) {
        let command = command.trim();
        let result = match command {
            "" | "status" => {
                let mode = if self.settings.backup.enabled {
                    "on"
                } else {
                    "off"
                };
                self.set_status(format!(
                    "Git backup {mode} · every {} · {} pending",
                    settings::display_interval(self.settings.backup.interval_seconds),
                    self.backup.count()
                ));
                return;
            }
            "on" => self.enable_backup(),
            "off" => self.disable_backup(),
            "now" => self
                .save_current()
                .and_then(|()| self.commit_backup())
                .map(|count| format!("Git backup: {count} note(s)")),
            _ if command.starts_with("interval ") => {
                let interval = command.trim_start_matches("interval ").trim();
                match settings::parse_interval(interval) {
                    Some(seconds) => self.set_backup_interval(seconds),
                    None => Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "use an interval from 10s to 24h, e.g. :backup interval 5m",
                    )),
                }
            }
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "use :backup on|off|now|status|interval 5m",
            )),
        };
        match result {
            Ok(status) => self.set_status(status),
            Err(error) => self.set_status(format!("Git backup: {error}")),
        }
    }

    fn enable_backup(&mut self) -> io::Result<String> {
        let created = backup::ensure_repository(&self.vault.root)?;
        let mut settings = self.settings.clone();
        settings.backup.enabled = true;
        settings.save(&self.vault.root)?;
        self.settings = settings;
        Ok(if created {
            "Git backup on · initial vault snapshot created".into()
        } else {
            "Git backup on · existing vault history kept".into()
        })
    }

    fn disable_backup(&mut self) -> io::Result<String> {
        let mut settings = self.settings.clone();
        settings.backup.enabled = false;
        settings.save(&self.vault.root)?;
        self.settings = settings;
        self.backup.clear(&self.vault.root)?;
        Ok("Git backup off".into())
    }

    fn set_backup_interval(&mut self, seconds: u64) -> io::Result<String> {
        let mut settings = self.settings.clone();
        settings.backup.interval_seconds = seconds;
        settings.save(&self.vault.root)?;
        self.settings = settings;
        Ok(format!(
            "Git backup interval: {}",
            settings::display_interval(seconds)
        ))
    }
}
