//! Application state and operations around a local vault.

mod cache;
pub(crate) mod files;
mod input;
mod runtime;
mod state;
mod storage;
#[cfg(test)]
mod tests;

use crate::{
    backup,
    editor::Editor,
    graph_ui::{Ui, UiChoice},
    keymap::{KeyTables, Keymap},
    settings::Settings,
    theme::ThemeId,
    vault::{self, Vault},
};
use cache::AppCaches;
pub(crate) use state::{
    AUTOSAVE_MS, BACK_MS, ENTER_MS, INK_MS, MODE_MS, OVERLAY_MS, Overlay, SAVE_MS, SCREEN_MS,
    SELECT_MS, Screen, ViewState,
};
use std::time::{Duration, Instant};

pub(crate) struct App {
    pub vault: Vault,
    pub editor: Editor,
    pub settings: Settings,
    pub backup: backup::GitBackup,
    pub view: ViewState,
    /// What each key does in the editor.
    pub keys: Keymap,
    caches: AppCaches,
}

impl App {
    pub(crate) fn new(vault: Vault, motion: bool) -> Self {
        let theme = ThemeId::load(&vault.root);
        let settings = Settings::load(&vault.root);
        let backup = backup::GitBackup::load(&vault.root);
        let editor = vault
            .notes
            .first()
            .map(|_| Editor::new(&vault.read_body(0).unwrap_or_default()))
            .unwrap_or_else(|| Editor::new(""));
        let status = if let Err(error) = &settings {
            format!("Settings could not be read: {error}")
        } else if let Err(error) = &backup {
            format!("Git backup queue could not be read: {error}")
        } else {
            format!("{} Markdown notes  ·  local vault", vault.notes.len())
        };
        let mut view = ViewState::new(status, theme, motion);
        view.ui = UiChoice::load(&vault.root);
        Self {
            vault,
            editor,
            settings: settings.unwrap_or_default(),
            backup: backup.unwrap_or_default(),
            view,
            keys: Keymap::with_user(&KeyTables::default()).0,
            caches: AppCaches::default(),
        }
    }

    /// The ui the Graph's town is drawn in.
    pub(crate) fn graph_ui(&self) -> &'static Ui {
        self.view.ui.ui(self.view.theme).ui()
    }

    pub(crate) fn set_status(&mut self, status: String) {
        self.view.status = status;
        self.view.status_until = Some(Instant::now() + Duration::from_secs(2));
    }

    /// A message that needs longer to read than a status, such as what in
    /// the config could not be used.
    pub(crate) fn warn(&mut self, warning: String) {
        self.view.status = warning;
        self.view.status_until = Some(Instant::now() + Duration::from_secs(10));
    }

    pub(crate) fn calendar_for(&self, folder: &vault::Folder) -> bool {
        matches!(folder, vault::Folder::Named(name) if self.settings.calendar_folders.contains(name))
    }
}
