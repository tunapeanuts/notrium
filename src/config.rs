//! The writer's own preferences, the same for every vault, in
//! `~/.config/notrium/config.toml` (under `$XDG_CONFIG_HOME` if it is set,
//! and `%APPDATA%\notrium\config.toml` on Windows). For now they are the
//! editor's keys; see [`crate::keymap`].

use std::{env, fs, io, path::PathBuf};

use serde::Deserialize;

use crate::keymap::{KeyTables, Keymap};

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    keys: KeyTables,
}

/// Where the config is read from, if there is a home folder to find it in.
pub fn path() -> Option<PathBuf> {
    let dir = if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    }?;
    Some(dir.join("notrium").join("config.toml"))
}

/// The keys the config gives, and a sentence for each thing in it that
/// could not be used. Without a config the standard keys are used.
pub fn load() -> (Keymap, Vec<String>) {
    let text = match path().map(fs::read_to_string) {
        Some(Ok(text)) => text,
        Some(Err(error)) if error.kind() != io::ErrorKind::NotFound => {
            return standard(format!("config.toml could not be read: {error}"));
        }
        _ => return (Keymap::with_user(&KeyTables::default()).0, Vec::new()),
    };
    read(&text)
}

fn read(text: &str) -> (Keymap, Vec<String>) {
    match toml::from_str::<Config>(text) {
        Ok(config) => {
            let (keymap, warnings) = Keymap::with_user(&config.keys);
            let warnings = warnings
                .into_iter()
                .map(|warning| format!("config.toml {warning}"))
                .collect();
            (keymap, warnings)
        }
        Err(error) => {
            let line = error
                .span()
                .map(|span| format!(" line {}", text[..span.start].matches('\n').count() + 1))
                .unwrap_or_default();
            standard(format!(
                "config.toml{line}: {}; using the standard keys",
                error.message().trim()
            ))
        }
    }
}

fn standard(warning: String) -> (Keymap, Vec<String>) {
    (Keymap::with_user(&KeyTables::default()).0, vec![warning])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Mode;
    use crate::keymap::{Action, Key, Lookup};

    fn press(keymap: &Keymap, mode: Mode, key: &str) -> Lookup {
        keymap.lookup(mode, &mut Vec::new(), Key::parse(key).unwrap())
    }

    #[test]
    fn the_config_binds_keys_by_table() {
        let (keymap, warnings) = read(
            r#"
# Emacs-style moves while writing.
[keys.insert]
"C-a" = "first_nonblank"
"C-f" = "move_right"

[keys.normal]
"H" = "line_start"
"#,
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            press(&keymap, Mode::Insert, "C-a"),
            Lookup::Bound(Action::FirstNonblank)
        );
        assert_eq!(
            press(&keymap, Mode::Insert, "C-f"),
            Lookup::Bound(Action::MoveRight)
        );
        assert_eq!(
            press(&keymap, Mode::Normal, "H"),
            Lookup::Bound(Action::LineStart)
        );
    }

    #[test]
    fn a_config_that_cannot_be_read_says_where() {
        let (keymap, warnings) = read("[keys.insert]\n\"C-a\" = \n");
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0].starts_with("config.toml line 2:"),
            "{warnings:?}"
        );
        assert_eq!(
            press(&keymap, Mode::Insert, "C-a"),
            Lookup::Bound(Action::LineStart)
        );
        let (_, warnings) = read("[key.insert]\n");
        assert!(warnings[0].contains("unknown field"), "{warnings:?}");
        let (_, warnings) = read("[keys.insert]\n\"C-a\" = \"nowhere\"\n");
        assert_eq!(
            warnings,
            ["config.toml [keys.insert] \"C-a\": unknown action \"nowhere\""]
        );
    }
}
