//! Copy an Obsidian vault into a new Notrium vault without rewriting notes.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use crate::vault::Vault;

static NEXT_IMPORT: AtomicU64 = AtomicU64::new(0);

pub struct ImportReport {
    pub files: usize,
    pub notes: usize,
    pub destination: PathBuf,
}

/// Copy all ordinary files, including attachments and `.obsidian`, into a new directory.
/// The source is never changed. A staging directory keeps a failed copy out of the destination.
pub fn import_vault(source: &Path, destination: &Path) -> io::Result<ImportReport> {
    let source = fs::canonicalize(source)?;
    if !source.is_dir() {
        return Err(invalid("source must be a directory"));
    }
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let parent = fs::canonicalize(parent)?;
    let name = destination
        .file_name()
        .ok_or_else(|| invalid("destination must name a new directory"))?;
    let destination = parent.join(name);
    if destination.starts_with(&source) {
        return Err(invalid("destination must be outside the source vault"));
    }
    match fs::symlink_metadata(&destination) {
        Ok(_) => return Err(invalid("destination already exists")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    let mut directories = Vec::new();
    let mut files = Vec::new();
    collect(&source, &source, &mut directories, &mut files)?;
    let staging = loop {
        let nonce = NEXT_IMPORT.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!(".notrium-import-{}-{nonce}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => break path,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let result = (|| {
        for directory in directories {
            fs::create_dir_all(staging.join(directory))?;
        }
        for file in &files {
            fs::copy(source.join(file), staging.join(file))?;
        }
        let notes = Vault::open(staging.clone())?.notes.len();
        // A destination created while copying must never be replaced.
        if fs::symlink_metadata(&destination).is_ok() {
            return Err(invalid("destination appeared during import"));
        }
        fs::rename(&staging, &destination)?;
        Ok(ImportReport {
            files: files.len(),
            notes,
            destination,
        })
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(staging);
    }
    result
}

fn collect(
    root: &Path,
    directory: &Path,
    directories: &mut Vec<PathBuf>,
    files: &mut Vec<PathBuf>,
) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        let relative = path
            .strip_prefix(root)
            .map_err(|_| invalid("path leaves source vault"))?;
        if kind.is_symlink() {
            return Err(invalid(
                "source contains a symbolic link; import was cancelled",
            ));
        }
        if kind.is_dir() {
            directories.push(relative.to_path_buf());
            collect(root, &path, directories, files)?;
        } else if kind.is_file() {
            files.push(relative.to_path_buf());
        } else {
            return Err(invalid(
                "source contains a special file; import was cancelled",
            ));
        }
    }
    Ok(())
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_preserves_markdown_assets_and_obsidian_settings() {
        let root = std::env::temp_dir().join(format!("notrium-import-test-{}", std::process::id()));
        let source = root.join("Obsidian Vault");
        let destination = root.join("New Notrium Vault");
        fs::create_dir_all(source.join("Notes")).unwrap();
        fs::create_dir_all(source.join("Assets")).unwrap();
        fs::create_dir_all(source.join("Empty Folder")).unwrap();
        fs::create_dir_all(source.join(".obsidian")).unwrap();
        let note = "---\ntags: [research]\n---\n# メモ\n[[Notes/Next|次]]\n![[Assets/図.png]]\n";
        fs::write(source.join("Notes/メモ.md"), note).unwrap();
        fs::write(source.join("Notes/Next.md"), "# Next\n").unwrap();
        fs::write(source.join("Assets/図.png"), [0, 1, 2, 255]).unwrap();
        fs::write(source.join(".obsidian/app.json"), "{}\n").unwrap();
        let report = import_vault(&source, &destination).unwrap();
        assert_eq!((report.files, report.notes), (4, 2));
        assert_eq!(
            fs::read_to_string(destination.join("Notes/メモ.md")).unwrap(),
            note
        );
        assert_eq!(
            fs::read(destination.join("Assets/図.png")).unwrap(),
            [0, 1, 2, 255]
        );
        assert_eq!(
            fs::read_to_string(destination.join(".obsidian/app.json")).unwrap(),
            "{}\n"
        );
        assert!(destination.join("Empty Folder").is_dir());
        assert_eq!(
            fs::read_to_string(source.join("Notes/メモ.md")).unwrap(),
            note
        );
        assert!(import_vault(&source, &destination).is_err());
        assert!(import_vault(&source, &source.join("nested")).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn symbolic_links_abort_without_creating_a_destination() {
        let root =
            std::env::temp_dir().join(format!("notrium-import-link-test-{}", std::process::id()));
        let source = root.join("source");
        let destination = root.join("destination");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("note.md"), "# note").unwrap();
        std::os::unix::fs::symlink(source.join("note.md"), source.join("alias.md")).unwrap();
        assert!(import_vault(&source, &destination).is_err());
        assert!(!destination.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
