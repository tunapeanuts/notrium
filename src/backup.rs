//! Local Git snapshots for one vault. Git always runs with an explicit vault root.

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Component, Path, PathBuf},
    process::{Command, Output},
    time::{Duration, Instant},
};

const PENDING_FILE: &str = ".notrium/backup-pending.json";

#[derive(Default)]
pub struct GitBackup {
    pending: BTreeSet<PathBuf>,
    last_change: Option<Instant>,
}

impl GitBackup {
    pub fn load(root: &Path) -> io::Result<Self> {
        let pending = match fs::read(root.join(PENDING_FILE)) {
            Ok(data) => serde_json::from_slice::<Vec<PathBuf>>(&data)
                .map_err(io::Error::other)?
                .into_iter()
                .filter(|path| valid_note_path(path))
                .collect(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => BTreeSet::new(),
            Err(error) => return Err(error),
        };
        Ok(Self {
            pending,
            last_change: None,
        })
    }

    pub fn count(&self) -> usize {
        self.pending.len()
    }

    pub fn record(&mut self, root: &Path, path: &Path, now: Instant) -> io::Result<()> {
        if !valid_note_path(path) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid note path",
            ));
        }
        self.pending.insert(path.to_path_buf());
        self.last_change = Some(now);
        self.persist(root)
    }

    pub fn due(&self, now: Instant, interval_seconds: u64) -> bool {
        !self.pending.is_empty()
            && self.last_change.is_none_or(|last| {
                now.checked_duration_since(last)
                    .is_some_and(|elapsed| elapsed >= Duration::from_secs(interval_seconds))
            })
    }

    pub fn postpone(&mut self, now: Instant) {
        self.last_change = Some(now);
    }

    pub fn clear(&mut self, root: &Path) -> io::Result<()> {
        self.pending.clear();
        self.last_change = None;
        self.persist(root)
    }

    pub fn commit_pending(&mut self, root: &Path) -> io::Result<usize> {
        if self.pending.is_empty() {
            return Ok(0);
        }
        verify_vault_repository(root)?;
        let paths: Vec<PathBuf> = self.pending.iter().cloned().collect();
        let staged = git_with_paths(root, &["diff", "--cached", "--name-only"], &paths)?;
        if !staged.stdout.is_empty() {
            return Err(io::Error::other(
                "one of these notes has manually staged changes; Git backup is pending",
            ));
        }
        let mut intent_paths = Vec::new();
        let mut commit_paths = Vec::new();
        for path in &paths {
            let tracked = git_with_paths(
                root,
                &["ls-files", "--error-unmatch"],
                std::slice::from_ref(path),
            )?
            .status
            .success();
            if !tracked {
                if !root.join(path).is_file() {
                    continue;
                }
                git_with_paths_checked(root, &["add", "-N"], std::slice::from_ref(path))?;
                intent_paths.push(path.clone());
            }
            commit_paths.push(path.clone());
        }
        if commit_paths.is_empty() {
            self.clear(root)?;
            return Ok(0);
        }
        let changed = git_with_paths(root, &["diff", "--quiet", "HEAD"], &commit_paths)?;
        if changed.status.success() {
            if !intent_paths.is_empty() {
                git_with_paths_checked(root, &["reset", "--quiet"], &intent_paths)?;
            }
            self.clear(root)?;
            return Ok(0);
        }
        let message = format!("notrium: backup {} note(s)", commit_paths.len());
        let result = git_commit_paths(root, &message, &commit_paths);
        if result.is_err() && !intent_paths.is_empty() {
            let _ = git_with_paths(root, &["reset", "--quiet"], &intent_paths);
        }
        result?;
        let count = commit_paths.len();
        self.clear(root)?;
        Ok(count)
    }

    fn persist(&self, root: &Path) -> io::Result<()> {
        let path = root.join(PENDING_FILE);
        fs::create_dir_all(path.parent().unwrap())?;
        let data = serde_json::to_vec(&self.pending).map_err(io::Error::other)?;
        let staging = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&staging, data)?;
        fs::rename(staging, path)
    }
}

/// Existing repositories must be rooted at the vault. Without Git, a new
/// repository and its first snapshot are created only outside another repo.
pub fn ensure_repository(root: &Path) -> io::Result<bool> {
    let root = fs::canonicalize(root)?;
    let detected = git(&root, &["rev-parse", "--show-toplevel"])?;
    if detected.status.success() {
        verify_vault_repository(&root)?;
        return Ok(false);
    }
    checked(git(&root, &["init", "--quiet"])?)?;
    checked(git(&root, &["add", "-A", "--", ".", ":(exclude).notrium"])?)?;
    git_commit(
        &root,
        &[
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "notrium: initial vault snapshot",
        ],
    )?;
    verify_vault_repository(&root)?;
    Ok(true)
}

pub fn verify_vault_repository(root: &Path) -> io::Result<()> {
    let root = fs::canonicalize(root)?;
    let detected = checked(git(&root, &["rev-parse", "--show-toplevel"])?)?;
    let text = String::from_utf8(detected.stdout).map_err(io::Error::other)?;
    let git_root = fs::canonicalize(text.trim())?;
    if git_root != root || !root.join(".git").exists() {
        return Err(io::Error::other(
            "Git repository must be rooted at this vault; the app repository is never used",
        ));
    }
    Ok(())
}

fn valid_note_path(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
        && path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

fn git(root: &Path, args: &[&str]) -> io::Result<Output> {
    Command::new("git").arg("-C").arg(root).args(args).output()
}

fn git_with_paths(root: &Path, args: &[&str], paths: &[PathBuf]) -> io::Result<Output> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .arg("--")
        .args(paths)
        .output()
}

fn git_with_paths_checked(root: &Path, args: &[&str], paths: &[PathBuf]) -> io::Result<()> {
    checked(git_with_paths(root, args, paths)?)?;
    Ok(())
}

fn git_commit(root: &Path, args: &[&str]) -> io::Result<()> {
    checked(
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "-c",
                "user.name=Notrium Backup",
                "-c",
                "user.email=notrium@local",
            ])
            .args(args)
            .output()?,
    )?;
    Ok(())
}

fn git_commit_paths(root: &Path, message: &str, paths: &[PathBuf]) -> io::Result<()> {
    checked(
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "-c",
                "user.name=Notrium Backup",
                "-c",
                "user.email=notrium@local",
            ])
            .args(["commit", "--quiet", "--only", "-m", message, "--"])
            .args(paths)
            .output()?,
    )?;
    Ok(())
}

fn checked(output: Output) -> io::Result<Output> {
    if output.status.success() {
        Ok(output)
    } else {
        let message = String::from_utf8_lossy(&output.stderr);
        Err(io::Error::other(message.trim().to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commits_only_saved_notes_and_preserves_other_staged_work() {
        let root = std::env::temp_dir().join(format!("notrium-git-backup-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(root.join(".notrium")).unwrap();
        fs::write(root.join(".notrium/theme"), "stone").unwrap();
        fs::write(root.join("note.md"), "first").unwrap();
        fs::write(root.join("other.md"), "other").unwrap();
        assert!(ensure_repository(&root).unwrap());
        assert!(
            !git_with_paths(
                &root,
                &["ls-files", "--error-unmatch"],
                &[PathBuf::from(".notrium/theme")]
            )
            .unwrap()
            .status
            .success()
        );
        fs::write(root.join("note.md"), "second").unwrap();
        fs::write(root.join("other.md"), "staged").unwrap();
        checked(git_with_paths(&root, &["add"], &[PathBuf::from("other.md")]).unwrap()).unwrap();
        let mut backup = GitBackup::default();
        backup
            .record(&root, Path::new("note.md"), Instant::now())
            .unwrap();
        let mut backup = GitBackup::load(&root).unwrap();
        assert_eq!(backup.count(), 1);
        assert!(backup.due(Instant::now(), 120));
        assert_eq!(backup.commit_pending(&root).unwrap(), 1);
        let changed =
            checked(git(&root, &["show", "--format=", "--name-only", "HEAD"]).unwrap()).unwrap();
        assert_eq!(String::from_utf8_lossy(&changed.stdout).trim(), "note.md");
        let staged = checked(git(&root, &["diff", "--cached", "--name-only"]).unwrap()).unwrap();
        assert_eq!(String::from_utf8_lossy(&staged.stdout).trim(), "other.md");
        assert_eq!(backup.count(), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parent_app_repository_is_not_a_vault_repository() {
        let root = std::env::temp_dir().join(format!("notrium-git-parent-{}", std::process::id()));
        let child = root.join("vault");
        fs::create_dir_all(&child).unwrap();
        checked(git(&root, &["init", "--quiet"]).unwrap()).unwrap();
        assert!(ensure_repository(&child).is_err());
        assert!(!child.join(".git").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
