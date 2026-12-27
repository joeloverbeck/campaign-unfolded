//! Files and folders only the owner can read: the table's data folder, the seats' launch
//! files and folders, and what the table and its window keep beside a store. The clients'
//! homes, in the same data folder, are written by their launcher (`crate::admission`).
//!
//! A file is replaced whole, never rewritten in place: its new text goes to a file of its
//! own beside it, which then takes its name. Whoever reads it, such as a seat server
//! reading its launch file, sees the old text or the new. A change that reads the file
//! first holds the file's lock, beside it, until the file is replaced, so two programs
//! changing one file make both changes.

use std::fs::{DirBuilder, File, OpenOptions, Permissions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Campaign Unfolded's private data folder, where the tables' stores are kept unless one is
/// named elsewhere, and what the window keeps for every table.
pub fn data_folder() -> Result<PathBuf, String> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|data| !data.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .ok_or("neither XDG_DATA_HOME nor HOME is set; give --store PATH")?;
    Ok(data.join("campaign-unfolded"))
}

/// Make `folder` and any missing folder above it, each readable only by the owner. A
/// folder that already exists keeps its permissions.
pub fn make_folder(folder: &Path) -> Result<(), String> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .map_err(|error| format!("cannot make {}: {error}", folder.display()))
}

/// Make `folder`, one the table owns, and keep it readable only by the owner.
pub fn folder(folder: &Path) -> Result<(), String> {
    make_folder(folder)?;
    std::fs::set_permissions(folder, Permissions::from_mode(0o700))
        .map_err(|error| format!("cannot keep {} private: {error}", folder.display()))
}

/// Replace the file at `path` with `text`, readable only by the owner.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    static WRITTEN: AtomicU64 = AtomicU64::new(0);
    let failed = |error: std::io::Error| format!("cannot write {}: {error}", path.display());
    let new = beside(
        path,
        &format!(
            "{}.{}.new",
            std::process::id(),
            WRITTEN.fetch_add(1, Ordering::Relaxed)
        ),
    );
    let written = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&new)?;
        file.set_permissions(Permissions::from_mode(0o600))?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&new, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    written.map_err(failed)
}

/// Change the file at `path` by what `change` makes of its text, `None` when there is no
/// file yet, holding its lock from the reading to the replacing.
pub fn update(
    path: &Path,
    change: impl FnOnce(Option<String>) -> Result<String, String>,
) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("cannot change {}: {error}", path.display());
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(beside(path, "lock"))
        .map_err(failed)?;
    lock.lock().map_err(failed)?;
    let text = match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(failed(error)),
    };
    write(path, &change(text)?)
    // The lock is let go as its file closes.
}

/// A hidden file beside `path`, named for it with `suffix`.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    path.with_file_name(format!(".{name}.{suffix}"))
}

/// The file at `path`, readable only by the owner, opened to add lines at its end.
pub fn append(path: &Path) -> Result<File, String> {
    let failed = |error: std::io::Error| format!("cannot keep {}: {error}", path.display());
    let file = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(path)
        .map_err(failed)?;
    file.set_permissions(Permissions::from_mode(0o600))
        .map_err(failed)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn a_rewritten_file_is_whole_to_every_reader_and_only_the_owner_reads_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let texts = ["a".repeat(256 * 1024), "b".repeat(64 * 1024)];
        write(&path, &texts[0]).unwrap();
        let done = std::sync::atomic::AtomicBool::new(false);

        let seen = std::thread::scope(|scope| {
            let reader = scope.spawn(|| {
                let mut torn = Vec::new();
                while !done.load(std::sync::atomic::Ordering::SeqCst) {
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    if !texts.contains(&text) {
                        torn.push(text.len());
                    }
                }
                torn
            });
            for round in 0..200 {
                write(&path, &texts[round % 2]).unwrap();
            }
            done.store(true, std::sync::atomic::Ordering::SeqCst);
            reader.join().unwrap()
        });

        assert!(seen.is_empty(), "Readers saw {} partial files", seen.len());
        assert_eq!(mode(&path), 0o600);
        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .filter(|name| name != "settings.json")
            .collect();
        assert!(
            left.iter()
                .all(|name| name.to_string_lossy().ends_with(".lock")),
            "{left:?}"
        );
    }

    #[test]
    fn changes_that_read_the_file_first_are_made_one_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("count");

        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..25 {
                        update(&path, |text| {
                            let count: u64 = text.map_or(0, |text| text.trim().parse().unwrap());
                            Ok((count + 1).to_string())
                        })
                        .unwrap();
                    }
                });
            }
        });

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "200");
        assert_eq!(mode(&path), 0o600);
    }

    #[test]
    fn a_folder_the_table_owns_is_kept_private_and_one_above_it_keeps_its_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let above = dir.path().join("shared");
        std::fs::create_dir(&above).unwrap();
        std::fs::set_permissions(&above, Permissions::from_mode(0o755)).unwrap();
        let owned = above.join("clients/claude");
        std::fs::create_dir_all(&owned).unwrap();
        std::fs::set_permissions(&owned, Permissions::from_mode(0o755)).unwrap();

        folder(&owned).unwrap();
        make_folder(&above).unwrap();
        let file = append(&above.join("calls.jsonl")).unwrap();
        drop(file);

        assert_eq!(mode(&owned), 0o700);
        assert_eq!(mode(&above), 0o755);
        assert_eq!(mode(&above.join("calls.jsonl")), 0o600);
    }
}
