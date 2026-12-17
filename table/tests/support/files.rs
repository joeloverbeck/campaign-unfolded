//! The one walk of a folder that the tests' checks read: it fails naming what it cannot
//! read, where a walk that skipped it would pass on input it never saw (#133).

use std::path::{Path, PathBuf};

/// Every file under `root`, with what it holds, sorted by path. A link is not followed:
/// it is held by where it points. Fails naming the path of a folder it cannot list, `root`
/// included, of an entry whose kind it cannot read, and of a file it cannot read.
pub fn walk(root: &Path) -> Vec<(PathBuf, Held)> {
    let mut held = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for found in read_at(&folder, std::fs::read_dir(&folder)) {
            let found = read_at(&folder, found);
            let path = found.path();
            match Held::of(&path, found.file_type()) {
                Some(file) => held.push((path, file)),
                None => folders.push(path),
            }
        }
    }
    held.sort();
    held
}

/// What one file found by `walk` holds.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub enum Held {
    /// A regular file, by its bytes.
    Bytes(Vec<u8>),
    /// A symbolic link, by where it points.
    Link(PathBuf),
    /// A socket, such as the table's.
    Socket,
    /// A named pipe.
    Fifo,
    /// A block or character device.
    Device,
}

/// A regular file shows its size, a hash of its bytes and the start of its text: a failed
/// comparison of what a folder holds would otherwise print a whole store, byte by byte.
impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use std::hash::{Hash, Hasher};
        match self {
            Self::Bytes(bytes) => {
                let mut hash = std::hash::DefaultHasher::new();
                bytes.hash(&mut hash);
                let start = String::from_utf8_lossy(&bytes[..bytes.len().min(60)]);
                write!(
                    f,
                    "Bytes({} bytes, hash {:016x}, starting {start:?})",
                    bytes.len(),
                    hash.finish()
                )
            }
            Self::Link(target) => f.debug_tuple("Link").field(target).finish(),
            Self::Socket => f.write_str("Socket"),
            Self::Fifo => f.write_str("Fifo"),
            Self::Device => f.write_str("Device"),
        }
    }
}

impl Held {
    /// What the entry at `path` holds, by `kind` as `walk` read it: `None` for a folder.
    /// Fails naming `path` when its kind, or what it holds, cannot be read.
    pub fn of(path: &Path, kind: std::io::Result<std::fs::FileType>) -> Option<Self> {
        use std::os::unix::fs::FileTypeExt;
        let kind = read_at(path, kind);
        if kind.is_dir() {
            None
        } else if kind.is_file() {
            Some(Self::Bytes(read_at(path, std::fs::read(path))))
        } else if kind.is_symlink() {
            Some(Self::Link(read_at(path, std::fs::read_link(path))))
        } else if kind.is_socket() {
            Some(Self::Socket)
        } else if kind.is_fifo() {
            Some(Self::Fifo)
        } else {
            Some(Self::Device)
        }
    }
}

/// What `read` of `path` gave, or a failure that names `path`.
pub fn read_at<T>(path: &Path, read: std::io::Result<T>) -> T {
    read.unwrap_or_else(|error| panic!("Cannot read {}: {error}", path.display()))
}

/// With `path` closed to everyone, `reads` fails and names `path`. `path` gets `mode` back
/// afterwards, so its scratch folder can be removed. Fails too when this user can open
/// `path` at mode 0, as root can, since the check would then show nothing.
pub fn fails_naming<T: std::fmt::Debug>(path: &Path, mode: u32, reads: impl FnOnce() -> T) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let opened = std::fs::File::open(path);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(reads));
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    assert!(
        opened.is_err(),
        "This user can open {} with no permissions, so the test shows nothing",
        path.display()
    );
    failure_names(failed, path);
}

/// `failed` is a failure that names `path`.
pub fn failure_names<T: std::fmt::Debug>(failed: std::thread::Result<T>, path: &Path) {
    let Err(failure) = failed else {
        panic!("{} was passed over as {failed:?}", path.display());
    };
    let said = failure
        .downcast_ref::<String>()
        .expect("The read failed without saying why");
    assert!(
        said.contains(&path.display().to_string()),
        "The failure does not name {}: {said:?}",
        path.display()
    );
}
