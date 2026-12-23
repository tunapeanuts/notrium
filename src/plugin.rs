//! What the writer's own themes and uis share: each is a Rust file in a
//! folder beside `config.toml`, built with the writer's own Cargo into a
//! library that notrium loads as it starts, and built again only when the
//! file changes (see `theme::plugin` and `graph_ui::plugin`).
//!
//! notrium puts a few lines after the file (its tail) and builds it into a
//! library of its own (its glue), which hands notrium plain C: numbers,
//! text and colours. The library and notrium so need not be built by the
//! same compiler, nor with the same Ratatui.
//!
//! A theme or a ui is a program, and runs with notrium's rights, as a Vim
//! plugin does.
//!
//! The themes and uis in yozakura-gallery are such files, and `gallery`
//! copies them into the folders.

pub mod gallery;

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use libloading::Library;
use ratatui::style::Color;

/// Where the drawing tools the files use come from.
const YOZAKURA: &str = "https://github.com/tunapeanuts/yozakura-gallery";

/// The writer's own Cargo.
fn cargo() -> Command {
    Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

/// A colour as it crosses, `0xRRGGBB`, or this for one left as it was.
pub const NONE: u32 = u32::MAX;

/// What notrium makes of the files in one folder.
pub struct Recipe {
    /// What a file is, in messages and in the names of what is built:
    /// `theme` or `ui`.
    pub noun: &'static str,
    /// The folder beside `config.toml`, and in the cache, the files are in.
    pub folder: &'static str,
    /// A file's name as it should be, for the message about one that is
    /// not.
    pub example: &'static str,
    /// The version of what crosses between notrium and a library, as the
    /// glue gives it.
    pub abi: u32,
    /// The library's `src/lib.rs`.
    pub glue: &'static str,
    /// What goes after the file in the library's `src/{noun}.rs`.
    pub tail: &'static str,
    /// What a file's text lacks to be built, before Cargo is asked.
    pub lacking: fn(&str) -> Option<String>,
}

/// Builds what needs building and loads each file in `folder`, in the
/// order of their names, as `make` makes it from the file's name, the file
/// and its library. Gives a line for each file that could not be had, or
/// that could only in part.
pub fn load_all<T>(
    recipe: &Recipe,
    (folder, cache): (&Path, &Path),
    name: impl Fn(&Path) -> Result<String, String>,
    mut make: impl FnMut(&str, &str, &'static Library) -> Result<(T, Vec<String>), String>,
) -> (Vec<T>, Vec<String>) {
    let mut made = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut warnings = Vec::new();
    for path in files(folder) {
        let file = file_name(&path);
        let loaded = name(&path).and_then(|name| {
            if names.contains(&name) {
                return Err(format!("{name} is the name of another {}", recipe.noun));
            }
            let library = build(recipe, &name, &path, cache)?;
            let library = open(recipe, &library)?;
            let (one, notes) = make(&name, &file, library)?;
            names.push(name);
            Ok((one, notes))
        });
        match loaded {
            Ok((one, notes)) => {
                let folder = recipe.folder;
                warnings.extend(
                    notes
                        .into_iter()
                        .map(|note| format!("{folder}/{file}: {note}")),
                );
                made.push(one);
            }
            Err(error) => warnings.push(format!("{}/{file}: {error}", recipe.folder)),
        }
    }
    (made, warnings)
}

/// Where what is built from the files in `folder` is kept:
/// `~/.cache/notrium/{folder}` (under `$XDG_CACHE_HOME` if it is set, and
/// `%LOCALAPPDATA%\notrium\{folder}` on Windows).
pub fn cache_directory(folder: &str) -> Option<PathBuf> {
    let dir = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_CACHE_HOME")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
    }?;
    Some(dir.join("notrium").join(folder))
}

/// The Rust files in `folder`, by name.
fn files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension().is_some_and(|extension| extension == "rs") && path.is_file()
        })
        .collect();
    files.sort();
    files
}

/// A path as it is shortest to read, from `~` when it is in the home folder.
fn short(path: &Path) -> String {
    let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|home| !home.is_empty())
        .map(PathBuf::from);
    match home.and_then(|home| path.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// What a file is called: its name, without `.rs`, if it is named in
/// letters, digits and hyphens.
pub fn name(recipe: &Recipe, path: &Path) -> Result<String, String> {
    let name = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let fit = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if name.is_empty() || !name.chars().all(fit) {
        return Err(format!(
            "name the file in letters, digits and hyphens, like {}",
            recipe.example
        ));
    }
    Ok(name)
}

/// A key for what a library is built from that stays the same from one
/// build of notrium to the next: FNV-1a over the parts, each ended by a
/// zero byte.
fn key(parts: &[&[u8]]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for part in parts {
        for &byte in part.iter().chain([0].iter()) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

fn manifest(recipe: &Recipe, name: &str) -> String {
    let noun = recipe.noun;
    format!(
        r#"# Written by notrium to build the {noun} {name}, and again at each build.
[package]
name = "notrium-{noun}-{name}"
version = "0.0.0"
edition = "2024"
publish = false

[lib]
path = "src/lib.rs"
crate-type = ["cdylib"]

[dependencies]
ratatui = {{ version = "0.30", default-features = false, features = ["std"] }}
yozakura-gallery = {{ git = "{YOZAKURA}", default-features = false }}

[profile.release]
panic = "unwind"

# A crate of its own, whatever folder it is in.
[workspace]
"#
    )
}

/// The library built from the file at `path`: the one already built from
/// the same text, or a new one.
fn build(recipe: &Recipe, name: &str, path: &Path, cache: &Path) -> Result<PathBuf, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("cannot be read: {error}"))?;
    let manifest = manifest(recipe, name);
    let key = key(&[
        &recipe.abi.to_le_bytes(),
        recipe.glue.as_bytes(),
        recipe.tail.as_bytes(),
        manifest.as_bytes(),
        text.as_bytes(),
    ]);
    let libraries = cache.join("lib");
    let library = libraries.join(format!("{name}-{key:016x}{}", env::consts::DLL_SUFFIX));
    if library.is_file() {
        return Ok(library);
    }
    if let Some(lacking) = (recipe.lacking)(&text) {
        return Err(lacking);
    }
    let noun = recipe.noun;
    let source = cache.join("crates").join(name);
    let prepared = (|| -> io::Result<()> {
        fs::create_dir_all(source.join("src"))?;
        fs::write(source.join("Cargo.toml"), &manifest)?;
        fs::write(source.join("src/lib.rs"), recipe.glue)?;
        fs::write(
            source.join(format!("src/{noun}.rs")),
            format!("{text}{}", recipe.tail),
        )?;
        fs::create_dir_all(&libraries)
    })();
    prepared.map_err(|error| format!("cannot be built in {}: {error}", cache.display()))?;
    eprintln!("notrium: building the {noun} {name} (the first one can take a minute)");
    refresh(&source);
    let output = cargo()
        .args(["build", "--release", "--color", "never", "--manifest-path"])
        .arg(source.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", cache.join("target"))
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot be built, as Cargo did not run: {error}"))?;
    let log = cache.join(format!("{name}.log"));
    if !output.status.success() {
        // Errors point into the copy; name the writer's file instead.
        let said = String::from_utf8_lossy(&output.stderr)
            .replace(&format!("src/{noun}.rs"), &path.display().to_string());
        let _ = fs::write(&log, said);
        return Err(format!("did not build; see {}", short(&log)));
    }
    let _ = fs::remove_file(&log);
    let built = cache.join("target").join("release").join(format!(
        "{}notrium_{noun}_{}{}",
        env::consts::DLL_PREFIX,
        name.replace('-', "_"),
        env::consts::DLL_SUFFIX
    ));
    // Copied whole under another name first, so that no notrium ever loads
    // half a library.
    let partial = library.with_extension("part");
    fs::copy(&built, &partial)
        .and_then(|_| fs::rename(&partial, &library))
        .map_err(|error| format!("was built, but cannot be kept: {error}"))?;
    forget_older(&libraries, name, &library);
    Ok(library)
}

/// Moves the crate at `source`, if it was built before, on to the latest
/// yozakura-gallery, so that a file built again can use what the gallery
/// has gained since: its `Cargo.lock` holds the gallery as it was at the
/// first build. Without the network the crate is built as it was.
fn refresh(source: &Path) {
    if !source.join("Cargo.lock").is_file() {
        return;
    }
    let _ = cargo()
        .args([
            "update",
            "--package",
            "yozakura-gallery",
            "--color",
            "never",
        ])
        .arg("--manifest-path")
        .arg(source.join("Cargo.toml"))
        // Tried once, so that it is soon told when there is no network.
        .env("CARGO_NET_RETRY", "0")
        .stdin(Stdio::null())
        .output();
}

/// Removes the libraries built for `name` from earlier texts of its file.
fn forget_older(libraries: &Path, name: &str, keep: &Path) {
    let Ok(entries) = fs::read_dir(libraries) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
        let file = file_name(&path);
        let older = file
            .strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('-'))
            .and_then(|rest| rest.strip_suffix(env::consts::DLL_SUFFIX))
            .is_some_and(|key| key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit()));
        if older && path != keep {
            let _ = fs::remove_file(path);
        }
    }
}

/// The library at `path`, kept for as long as notrium runs, if it was
/// built by the glue notrium has now.
fn open(recipe: &Recipe, path: &Path) -> Result<&'static Library, String> {
    // Loading a library runs what it was built to run as it loads: a theme
    // or a ui is trusted as a program is.
    let library = unsafe { Library::new(path) }
        .map_err(|error| format!("was built, but cannot be loaded: {error}"))?;
    // Kept for as long as notrium runs, as what it hands out is used.
    let library: &'static Library = Box::leak(Box::new(library));
    let symbol = format!("notrium_{}_abi", recipe.noun);
    let abi = unsafe { export::<extern "C" fn() -> u32>(library, &symbol) }?;
    if abi() != recipe.abi {
        return Err(format!(
            "was built for another notrium; delete {} to build it again",
            path.display()
        ));
    }
    Ok(library)
}

/// The function `symbol` in `library`.
///
/// # Safety
///
/// `T` is the type of the function the glue exports as `symbol`.
pub unsafe fn export<T: Copy>(library: &'static Library, symbol: &str) -> Result<T, String> {
    unsafe { library.get::<T>(symbol) }
        .map(|function| *function)
        .map_err(|_| format!("was built without {symbol}"))
}

/// Text from a library, as long as it is: `get` copies as much as fits
/// into the bytes it is given, and gives the whole length.
pub fn text(get: impl Fn(*mut u8, usize) -> usize) -> String {
    let length = get(std::ptr::null_mut(), 0);
    let mut bytes = vec![0; length];
    let length = get(bytes.as_mut_ptr(), bytes.len()).min(bytes.len());
    bytes.truncate(length);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// What a library said when the file in it panicked, on one line and
/// pointing into the writer's file, `file`, rather than the copy.
pub fn said(recipe: &Recipe, mut message: Vec<u8>, length: usize, file: &str) -> String {
    message.truncate(length.min(message.len()));
    String::from_utf8_lossy(&message)
        .replace(&format!("src/{}.rs", recipe.noun), file)
        .replace('\n', " ")
}

/// A colour as it crosses from a library.
pub fn rgb(color: u32) -> Option<Color> {
    let [_, r, g, b] = color.to_be_bytes();
    (color != NONE).then_some(Color::Rgb(r, g, b))
}

/// A colour as it crosses to a library: one of notrium's own, which are
/// all given as red, green and blue.
pub fn packed(color: Color) -> u32 {
    match color {
        Color::Rgb(r, g, b) => (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
        _ => NONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_follows_the_text() {
        let built = key(&[b"glue", b"fn panorama() {}"]);
        assert_eq!(built, key(&[b"glue", b"fn panorama() {}"]));
        assert_ne!(built, key(&[b"glue", b"fn panorama() { }"]));
        assert_ne!(built, key(&[b"gluefn", b" panorama() {}"]));
        // FNV-1a of a single zero byte.
        assert_eq!(key(&[b""]), 0xaf63_bd4c_8601_b7df);
    }

    #[test]
    fn colours_cross_as_red_green_and_blue() {
        let color = Color::Rgb(0x12, 0x34, 0x56);
        assert_eq!(packed(color), 0x12_34_56);
        assert_eq!(rgb(packed(color)), Some(color));
        assert_eq!(packed(Color::Reset), NONE);
        assert_eq!(rgb(NONE), None);
    }
}
