//! The themes and uis in yozakura-gallery, which `--add-theme` and
//! `--add-ui` list, and copy into the folders beside `config.toml`.
//!
//! Cargo fetches the gallery, as it does to build a file: a crate of
//! notrium's own in the cache depends on it, Cargo moves that on to the
//! gallery's latest, and `cargo metadata` says where it keeps the
//! gallery's files. The gallery keeps its themes in `themes/` and its uis
//! in `ui/`, as the folders beside `config.toml` are named.

use std::{
    fmt::Write as _,
    fs, io,
    path::{Path, PathBuf},
    process::Stdio,
};

use serde::Deserialize;

use super::{Recipe, YOZAKURA, build, cache_directory, cargo, files, short};
use crate::config;

/// A file in the gallery.
struct Entry {
    name: String,
    /// What it shows, in a sentence.
    about: String,
    text: String,
}

/// What became of a file put in the folder.
#[derive(Debug, PartialEq)]
enum Put {
    /// No file of its name was there.
    New,
    /// The same file was there.
    Same,
    /// Another file of its name was there, and is kept beside it.
    Replaced,
}

/// With no `names`, lists the gallery's files of `recipe`'s kind; with
/// some, puts each in the folder beside `config.toml` and builds it.
/// `built_in` says whether notrium comes with one of a name.
pub fn add(recipe: &Recipe, names: &[String], built_in: fn(&str) -> bool) -> Result<(), String> {
    let missing = || "cannot find the folders of notrium's settings and cache".to_owned();
    let folder = config::directory().ok_or_else(missing)?.join(recipe.folder);
    let cache = cache_directory(recipe.folder).ok_or_else(missing)?;
    let gallery = cache_directory("gallery").ok_or_else(missing)?;
    let entries = entries(&fetch(&gallery)?.join(recipe.folder))?;
    if names.is_empty() {
        print!("{}", listing(recipe, &entries, &folder, built_in));
        return Ok(());
    }
    let mut failed = Vec::new();
    for name in names {
        let name = name.to_ascii_lowercase();
        match add_one(recipe, &name, &entries, (&folder, &cache), built_in) {
            Ok(said) => println!("{said}"),
            Err(error) => failed.push(error),
        }
    }
    // Told one to a line, each after the `notrium: ` that the first has.
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("\nnotrium: "))
    }
}

fn add_one(
    recipe: &Recipe,
    name: &str,
    entries: &[Entry],
    (folder, cache): (&Path, &Path),
    built_in: fn(&str) -> bool,
) -> Result<String, String> {
    let noun = recipe.noun;
    let see = format!("start notrium with --{noun} {name} to see it");
    if built_in(name) {
        return Err(format!("notrium comes with the {noun} {name}; {see}"));
    }
    let entry = entries
        .iter()
        .find(|entry| entry.name == name)
        .ok_or_else(|| {
            format!("yozakura-gallery has no {noun} {name}; notrium --add-{noun} lists its {noun}s")
        })?;
    let place = shown(folder);
    let put = put(entry, folder).map_err(|error| format!("cannot write in {place}: {error}"))?;
    let kept = match put {
        Put::Replaced => format!(", and kept the file that was there as {name}.rs.old"),
        Put::New | Put::Same => String::new(),
    };
    let path = folder.join(format!("{name}.rs"));
    build(recipe, name, &path, cache)
        .map_err(|error| format!("put the {noun} {name} in {place}{kept}, but it {error}"))?;
    Ok(match put {
        Put::Same => format!("The {noun} {name} in {place} is the gallery's already; {see}."),
        Put::New | Put::Replaced => format!("Added the {noun} {name} to {place}{kept}; {see}."),
    })
}

/// Puts `entry` in `folder` as `NAME.rs`, keeping another file of the name
/// as `NAME.rs.old`, which notrium leaves alone.
fn put(entry: &Entry, folder: &Path) -> io::Result<Put> {
    let path = folder.join(format!("{}.rs", entry.name));
    let put = match fs::read_to_string(&path) {
        Ok(text) if text == entry.text => return Ok(Put::Same),
        Ok(_) => {
            fs::rename(&path, folder.join(format!("{}.rs.old", entry.name)))?;
            Put::Replaced
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Put::New,
        Err(error) => return Err(error),
    };
    fs::create_dir_all(folder)?;
    fs::write(&path, &entry.text)?;
    Ok(put)
}

/// The gallery's files, one to a line: each with whether notrium comes
/// with it or it is in `folder`, and what it shows.
fn listing(
    recipe: &Recipe,
    entries: &[Entry],
    folder: &Path,
    built_in: fn(&str) -> bool,
) -> String {
    let noun = recipe.noun;
    let mut listing = format!(
        "The {noun}s in yozakura-gallery; notrium --add-{noun} NAME adds one to {}.\n\n",
        shown(folder)
    );
    let width = entries
        .iter()
        .map(|entry| entry.name.len())
        .max()
        .unwrap_or(0);
    let mut differs = false;
    for entry in entries {
        let there = fs::read_to_string(folder.join(format!("{}.rs", entry.name)));
        let state = match there {
            _ if built_in(&entry.name) => "built in",
            Ok(text) if text == entry.text => "added",
            Ok(_) => {
                differs = true;
                "differs"
            }
            Err(_) => "",
        };
        let _ = writeln!(
            listing,
            "  {:width$}  {state:8}  {}",
            entry.name, entry.about
        );
    }
    if differs {
        let _ = writeln!(
            listing,
            "\ndiffers: the file in {} is not the gallery's; adding it takes the gallery's, and keeps the other as NAME.rs.old.",
            shown(folder)
        );
    }
    listing
}

/// The files on one shelf of the gallery, by name.
fn entries(shelf: &Path) -> Result<Vec<Entry>, String> {
    if !shelf.is_dir() {
        return Err(format!("yozakura-gallery has no {}", shown(shelf)));
    }
    files(shelf)
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(&path)
                .map_err(|error| format!("cannot read {}: {error}", short(&path)))?;
            Ok(Entry {
                name: name_of(&path),
                about: about(&text),
                text,
            })
        })
        .collect()
}

/// A folder as it is shortest to read, ended with a `/`.
fn shown(folder: &Path) -> String {
    format!("{}/", short(folder))
}

fn name_of(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// What a file says it shows: the first sentence of its `//!` lines.
fn about(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map_while(|line| line.trim_start().strip_prefix("//!"))
        .map(str::trim)
        .skip_while(|said| said.is_empty())
        .take_while(|said| !said.is_empty())
        .collect();
    let said = lines.join(" ");
    match said.find(". ") {
        Some(end) => said[..=end].to_owned(),
        None => said,
    }
}

/// The folder Cargo keeps the latest yozakura-gallery in, fetched with the
/// crate notrium keeps in `dir` for it.
fn fetch(dir: &Path) -> Result<PathBuf, String> {
    let manifest = dir.join("Cargo.toml");
    let prepared = (|| -> io::Result<()> {
        fs::create_dir_all(dir.join("src"))?;
        fs::write(&manifest, MANIFEST.replace("{YOZAKURA}", YOZAKURA))?;
        fs::write(dir.join("src/lib.rs"), "")
    })();
    prepared
        .map_err(|error| format!("cannot fetch yozakura-gallery in {}: {error}", short(dir)))?;
    // Without a Cargo.lock, `cargo metadata` takes the latest itself.
    if dir.join("Cargo.lock").is_file() {
        run(cargo()
            .args([
                "update",
                "--package",
                "yozakura-gallery",
                "--color",
                "never",
            ])
            .arg("--manifest-path")
            .arg(&manifest))?;
    }
    let metadata = run(cargo()
        .args(["metadata", "--format-version", "1", "--color", "never"])
        .arg("--manifest-path")
        .arg(&manifest))?;
    checkout(&metadata)
}

const MANIFEST: &str = r#"# Written by notrium to fetch yozakura-gallery, whose themes and uis
# notrium --add-theme and notrium --add-ui copy.
[package]
name = "notrium-gallery"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
yozakura-gallery = { git = "{YOZAKURA}", default-features = false }

# A crate of its own, whatever folder it is in.
[workspace]
"#;

/// What Cargo prints when it runs as `command`, or what it said if it
/// failed.
fn run(command: &mut std::process::Command) -> Result<Vec<u8>, String> {
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot fetch yozakura-gallery, as Cargo did not run: {error}"))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let said = String::from_utf8_lossy(&output.stderr);
    // From Cargo's error on, without what it did and tried before it.
    let lines: Vec<&str> = said.lines().collect();
    let from = lines
        .iter()
        .position(|line| line.starts_with("error"))
        .unwrap_or(0);
    Err(format!(
        "Cargo cannot fetch yozakura-gallery:\n{}",
        lines[from..].join("\n").trim()
    ))
}

/// What `cargo metadata` says of the packages, as far as it is read.
#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
}

/// The folder of yozakura-gallery, as `cargo metadata` gives it.
fn checkout(metadata: &[u8]) -> Result<PathBuf, String> {
    let metadata: Metadata = serde_json::from_slice(metadata)
        .map_err(|error| format!("cannot read what Cargo said of yozakura-gallery: {error}"))?;
    metadata
        .packages
        .into_iter()
        .find(|package| package.name == "yozakura-gallery")
        .and_then(|package| package.manifest_path.parent().map(Path::to_path_buf))
        .ok_or_else(|| "Cargo said nothing of yozakura-gallery".into())
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    const RECIPE: Recipe = Recipe {
        noun: "theme",
        folder: "themes",
        example: "moonlit-bay.rs",
        abi: 1,
        glue: "",
        tail: "",
        lacking: |_| None,
    };

    fn built_in(name: &str) -> bool {
        name == "kiyomizu"
    }

    fn entry(name: &str, text: &str) -> Entry {
        Entry {
            name: name.into(),
            about: about(text),
            text: text.into(),
        }
    }

    fn folder(test: &str) -> PathBuf {
        let folder = env::temp_dir()
            .join(format!("notrium-gallery-{test}-{}", std::process::id()))
            .join("themes");
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_file_says_what_it_shows_in_its_first_sentence() {
        let text = "//!\n//! A bay under the moon, with a village\n//! on the headland. Hills lie beyond.\n//!\n//! More.\n\npub const TAGS: [&str; 0] = [];\n";
        assert_eq!(
            about(text),
            "A bay under the moon, with a village on the headland."
        );
        assert_eq!(about("//! One sentence only\n"), "One sentence only");
        assert_eq!(about("pub fn panorama() {}\n"), "");
    }

    #[test]
    fn cargo_metadata_says_where_the_gallery_is() {
        let metadata = br#"{"packages":[
            {"name":"notrium-gallery","manifest_path":"/cache/notrium/gallery/Cargo.toml","dependencies":[{"name":"yozakura-gallery"}]},
            {"name":"yozakura-gallery","manifest_path":"/cargo/git/checkouts/yozakura-gallery-1/dfa0253/Cargo.toml"}
        ],"version":1}"#;
        assert_eq!(
            checkout(metadata),
            Ok(PathBuf::from(
                "/cargo/git/checkouts/yozakura-gallery-1/dfa0253"
            ))
        );
        assert!(checkout(br#"{"packages":[]}"#).is_err());
        assert!(checkout(b"not json").is_err());
    }

    #[test]
    fn a_file_put_keeps_another_of_its_name() {
        let folder = folder("put");
        let bay = entry("moonlit-bay", "//! A bay.\npub fn panorama() {}\n");
        assert_eq!(put(&bay, &folder).unwrap(), Put::New);
        assert_eq!(put(&bay, &folder).unwrap(), Put::Same);
        let path = folder.join("moonlit-bay.rs");
        fs::write(&path, "// mine\n").unwrap();
        assert_eq!(put(&bay, &folder).unwrap(), Put::Replaced);
        assert_eq!(fs::read_to_string(&path).unwrap(), bay.text);
        assert_eq!(
            fs::read_to_string(folder.join("moonlit-bay.rs.old")).unwrap(),
            "// mine\n"
        );
        // The old file is no theme of notrium's.
        assert_eq!(files(&folder), vec![path]);
        let _ = fs::remove_dir_all(folder.parent().unwrap());
    }

    #[test]
    fn the_listing_says_what_is_built_in_added_or_differs() {
        let folder = folder("listing");
        let entries = [
            entry("harbour", "//! A harbour.\n"),
            entry("kiyomizu", "//! Kiyomizu.\n"),
            entry("moonlit-bay", "//! A bay. Hills.\n"),
            entry("venice", "//! Venice.\n"),
        ];
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("moonlit-bay.rs"), &entries[2].text).unwrap();
        fs::write(folder.join("harbour.rs"), "// mine\n").unwrap();
        let listing = listing(&RECIPE, &entries, &folder, built_in);
        let lines: Vec<&str> = listing.lines().collect();
        assert!(lines[0].starts_with("The themes in yozakura-gallery; notrium --add-theme NAME"));
        assert_eq!(
            &lines[2..6],
            [
                "  harbour      differs   A harbour.",
                "  kiyomizu     built in  Kiyomizu.",
                "  moonlit-bay  added     A bay.",
                "  venice                 Venice.",
            ]
        );
        assert!(lines[7].starts_with("differs: "));
        let _ = fs::remove_dir_all(folder.parent().unwrap());
    }

    #[test]
    fn a_theme_built_in_or_not_in_the_gallery_is_not_added() {
        let folder = folder("refused");
        let cache = folder.with_file_name("cache");
        let entries = [entry("moonlit-bay", "//! A bay.\n")];
        let refused = |name| add_one(&RECIPE, name, &entries, (&folder, &cache), built_in);
        assert_eq!(
            refused("kiyomizu"),
            Err("notrium comes with the theme kiyomizu; start notrium with --theme kiyomizu to see it".into())
        );
        assert_eq!(
            refused("kinkakuji"),
            Err(
                "yozakura-gallery has no theme kinkakuji; notrium --add-theme lists its themes"
                    .into()
            )
        );
        assert!(!folder.exists() && !cache.exists());
    }

    /// Fetches yozakura-gallery with Cargo, so it needs the network and is
    /// run only when asked: `cargo test fetches_the_gallery -- --ignored`.
    #[test]
    #[ignore]
    fn fetches_the_gallery() {
        let dir = env::temp_dir().join(format!("notrium-gallery-fetch-{}", std::process::id()));
        let gallery = fetch(&dir).unwrap();
        let themes = entries(&gallery.join("themes")).unwrap();
        let bay = themes
            .iter()
            .find(|entry| entry.name == "moonlit-bay")
            .unwrap();
        assert!(bay.text.contains("fn panorama"));
        assert!(!bay.about.is_empty());
        let uis = entries(&gallery.join("ui")).unwrap();
        assert!(uis.iter().any(|entry| entry.name == "japanese"));
        // Fetched again, it is moved on to the latest.
        assert!(dir.join("Cargo.lock").is_file());
        assert_eq!(fetch(&dir).unwrap().join("themes"), gallery.join("themes"));
        let _ = fs::remove_dir_all(dir);
    }
}
