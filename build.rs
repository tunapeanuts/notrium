//! Builds in the themes notrium comes with. Each is a theme file from
//! yozakura-gallery, the same file its gallery shows: the gallery's build
//! script says where its `themes/` folder is, and `themes.rs` here declares
//! each file there as a module of `theme::builtin`.

use std::{env, fs, path::PathBuf};

/// The themes notrium comes with, by the names of their files.
const BUILT_IN: [&str; 7] = [
    "mont-saint-michel",
    "edinburgh",
    "venice",
    "dubrovnik",
    "midnight-tokyo",
    "mount-fuji",
    "yozakura",
];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=DEP_YOZAKURA_GALLERY_THEMES");
    let folder = PathBuf::from(env::var_os("DEP_YOZAKURA_GALLERY_THEMES").expect(
        "yozakura-gallery did not say where its themes are; \
             `cargo update -p yozakura-gallery` brings a version that does",
    ));
    let mut declared =
        String::from("// Written by build.rs: the theme files notrium comes with.\n\n");
    for name in BUILT_IN {
        let file = folder.join(format!("{name}.rs"));
        assert!(
            file.is_file(),
            "yozakura-gallery has no themes/{name}.rs, in {}",
            folder.display()
        );
        declared.push_str(&format!(
            "#[path = {:?}]\npub(crate) mod {};\n",
            file.display().to_string(),
            name.replace('-', "_")
        ));
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    fs::write(out.join("themes.rs"), declared).expect("themes.rs is written");
}
