//! Builds in the themes and the Graph's uis notrium comes with. Each is a
//! file from yozakura-gallery, the same file its gallery has: the gallery's
//! build script says where its `themes/` and `ui/` folders are, and
//! `themes.rs` and `uis.rs` here declare each file there as a module of
//! `theme::builtin` and of `graph_ui`.

use std::{env, fs, path::PathBuf};

/// The themes notrium comes with, by the names of their files.
const THEMES: [&str; 7] = [
    "mont-saint-michel",
    "edinburgh",
    "venice",
    "dubrovnik",
    "midnight-tokyo",
    "mount-fuji",
    "yozakura",
];

/// The uis notrium comes with, by the names of their files.
const UIS: [&str; 2] = ["european", "japanese"];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    for (folder, names, list) in [
        ("themes", &THEMES[..], "themes.rs"),
        ("ui", &UIS[..], "uis.rs"),
    ] {
        let variable = format!("DEP_YOZAKURA_GALLERY_{}", folder.to_ascii_uppercase());
        println!("cargo::rerun-if-env-changed={variable}");
        let path = PathBuf::from(env::var_os(&variable).unwrap_or_else(|| {
            panic!(
                "yozakura-gallery did not say where its {folder}/ is; \
                 `cargo update -p yozakura-gallery` brings a version that does"
            )
        }));
        let mut declared =
            format!("// Written by build.rs: the files in {folder}/ notrium comes with.\n\n");
        for name in names {
            let file = path.join(format!("{name}.rs"));
            assert!(
                file.is_file(),
                "yozakura-gallery has no {folder}/{name}.rs, in {}",
                path.display()
            );
            declared.push_str(&format!(
                "#[path = {:?}]\npub(crate) mod {};\n",
                file.display().to_string(),
                name.replace('-', "_")
            ));
        }
        fs::write(out.join(list), declared).expect("the list of files is written");
    }
}
