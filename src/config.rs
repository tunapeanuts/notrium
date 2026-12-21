//! The writer's own preferences, the same for every vault, in
//! `~/.config/notrium/config.toml` (under `$XDG_CONFIG_HOME` if it is set,
//! and `%APPDATA%\notrium\config.toml` on Windows).

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::keymap::{KeyTables, Keymap};

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    default_vault: Option<PathBuf>,
    keys: KeyTables,
}

const TEMPLATE: &str = "# notrium configuration\n\
    # Uncomment and change this path to open your vault with just `notrium`.\n\
    # default_vault = \"~/notes\"\n\n\
    # [keys.normal]\n\
    # \"H\" = \"first_nonblank\"\n";

pub struct Preferences {
    pub default_vault: Option<PathBuf>,
    pub keys: Keymap,
    pub warnings: Vec<String>,
}

/// Where the config is read from, if there is a home folder to find it in.
pub fn path() -> Option<PathBuf> {
    Some(directory()?.join("config.toml"))
}

/// The folder the config is in, beside the writer's own themes.
pub fn directory() -> Option<PathBuf> {
    let dir = if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    }?;
    Some(dir.join("notrium"))
}

/// Create a starter config on first use, then load the user's preferences.
pub fn load() -> Preferences {
    match path() {
        Some(path) => load_at(&path),
        None => standard(None),
    }
}

fn load_at(path: &Path) -> Preferences {
    match read_or_create(path) {
        Ok(text) => read(&text, path.parent().expect("config directory")),
        Err(error) => standard(Some(format!("config.toml could not be loaded: {error}"))),
    }
}

fn read_or_create(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(path.parent().expect("config directory"))?;
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
            {
                Ok(mut file) => {
                    file.write_all(TEMPLATE.as_bytes())?;
                    Ok(TEMPLATE.into())
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    fs::read_to_string(path)
                }
                Err(error) => Err(error),
            }
        }
        result => result,
    }
}

fn read(text: &str, directory: &Path) -> Preferences {
    match toml::from_str::<Config>(text) {
        Ok(config) => {
            let (keymap, warnings) = Keymap::with_user(&config.keys);
            let mut warnings: Vec<_> = warnings
                .into_iter()
                .map(|warning| format!("config.toml {warning}"))
                .collect();
            let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .filter(|path| !path.is_empty())
                .map(PathBuf::from);
            let default_vault = config.default_vault.and_then(|vault| {
                match resolve_vault(vault, directory, home.as_deref()) {
                    Ok(path) => Some(path),
                    Err(error) => {
                        warnings.push(format!("config.toml default_vault: {error}"));
                        None
                    }
                }
            });
            Preferences {
                default_vault,
                keys: keymap,
                warnings,
            }
        }
        Err(error) => {
            let line = error
                .span()
                .map(|span| format!(" line {}", text[..span.start].matches('\n').count() + 1))
                .unwrap_or_default();
            standard(Some(format!(
                "config.toml{line}: {}; using defaults",
                error.message().trim()
            )))
        }
    }
}

fn resolve_vault(
    vault: PathBuf,
    directory: &Path,
    home: Option<&Path>,
) -> Result<PathBuf, &'static str> {
    if vault.as_os_str().is_empty() {
        return Err("set a non-empty directory path");
    }
    if let Ok(rest) = vault.strip_prefix("~") {
        return home
            .map(|home| home.join(rest))
            .ok_or("cannot find the home directory");
    }
    Ok(directory.join(vault))
}

fn standard(warning: Option<String>) -> Preferences {
    Preferences {
        default_vault: None,
        keys: Keymap::with_user(&KeyTables::default()).0,
        warnings: warning.into_iter().collect(),
    }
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
        let Preferences {
            keys: keymap,
            warnings,
            default_vault,
        } = read(
            r#"
default_vault = "My notes"

# Emacs-style moves while writing.
[keys.insert]
"C-a" = "first_nonblank"
"C-f" = "move_right"

[keys.normal]
"H" = "line_start"
"#,
            Path::new("config"),
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(default_vault, Some(Path::new("config").join("My notes")));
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
        let directory = Path::new("config");
        let Preferences {
            keys: keymap,
            warnings,
            ..
        } = read("[keys.insert]\n\"C-a\" = \n", directory);
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0].starts_with("config.toml line 2:"),
            "{warnings:?}"
        );
        assert_eq!(
            press(&keymap, Mode::Insert, "C-a"),
            Lookup::Bound(Action::LineStart)
        );
        let warnings = read("[key.insert]\n", directory).warnings;
        assert!(warnings[0].contains("unknown field"), "{warnings:?}");
        let warnings = read("[keys.insert]\n\"C-a\" = \"nowhere\"\n", directory).warnings;
        assert_eq!(
            warnings,
            ["config.toml [keys.insert] \"C-a\": unknown action \"nowhere\""]
        );
    }

    #[test]
    fn a_missing_config_is_created_without_overwriting_existing_preferences() {
        let root = env::temp_dir().join(format!("notrium-config-{}", std::process::id()));
        let path = root.join("notrium/config.toml");
        let first = load_at(&path);
        assert!(first.warnings.is_empty());
        assert!(first.default_vault.is_none());
        assert_eq!(fs::read_to_string(&path).unwrap(), TEMPLATE);
        let custom = "default_vault = \"日本語のノート\"\n[keys.normal]\n\"H\" = \"line_start\"\n";
        fs::write(&path, custom).unwrap();
        let loaded = load_at(&path);
        assert!(loaded.warnings.is_empty());
        assert_eq!(
            loaded.default_vault,
            Some(root.join("notrium").join("日本語のノート"))
        );
        assert_eq!(
            press(&loaded.keys, Mode::Normal, "H"),
            Lookup::Bound(Action::LineStart)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), custom);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn vault_paths_can_be_absolute_relative_or_home_relative() {
        let home = env::temp_dir();
        let directory = home.join("config");
        let absolute = home.join("My notes");
        assert_eq!(
            resolve_vault(absolute.clone(), &directory, Some(&home)),
            Ok(absolute.clone())
        );
        assert_eq!(
            resolve_vault(PathBuf::from("~/My notes"), &directory, Some(&home)),
            Ok(absolute)
        );
        assert_eq!(
            resolve_vault(PathBuf::from("notes"), &directory, None),
            Ok(directory.join("notes"))
        );
        assert!(resolve_vault(PathBuf::from("~/notes"), &directory, None).is_err());
        let empty = read("default_vault = \"\"", &directory);
        assert!(empty.default_vault.is_none());
        assert_eq!(empty.warnings.len(), 1);
    }
}
