//! A seat's runtime folder while its sessions run: each seat's sessions share one in the
//! machine's `/tmp` (see `docs/what-clients-do-at-a-seat.md`), and the launcher removes it
//! when the last of them ends.

use std::fs::File;
use std::path::{Path, PathBuf};

/// A launcher's hold on the runtime folder of the session it runs. Sessions of one seat
/// share that folder: when a hold is let go, on whatever path the launcher leaves by, the
/// folder is removed unless another launcher still holds it. Holds are `flock` locks on the
/// folder itself, shared while a session runs; removing takes the lock alone.
///
/// A session that starts while the seat's last one is removing the folder waits for the
/// removal, then is refused and told to start again: it never runs in a folder that is
/// being removed, and the next start makes the folder anew.
pub struct RuntimeHold {
    folder: PathBuf,
    open: File,
}

impl RuntimeHold {
    /// Hold `folder` for a session about to start in it.
    pub fn take(folder: &Path) -> Result<Self, String> {
        use std::os::unix::fs::MetadataExt;
        let removed = || {
            format!(
                "{} was removed as another session of this seat ended; start again.",
                folder.display()
            )
        };
        let open = match File::open(folder) {
            Ok(open) => open,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(removed()),
            Err(error) => return Err(format!("cannot open {}: {error}", folder.display())),
        };
        open.lock_shared()
            .map_err(|error| format!("cannot hold {}: {error}", folder.display()))?;
        // A session of the same seat that ended meanwhile may have removed the folder.
        let held = open.metadata().map_err(|error| error.to_string())?;
        let still = std::fs::symlink_metadata(folder)
            .is_ok_and(|now| now.ino() == held.ino() && now.dev() == held.dev());
        if !still {
            return Err(removed());
        }
        Ok(Self {
            folder: folder.to_owned(),
            open,
        })
    }
}

impl Drop for RuntimeHold {
    /// Let the folder go once its session has ended, or could not start: remove it,
    /// unless another session of the seat still holds it.
    fn drop(&mut self) {
        let _ = self.open.unlock();
        if self.open.try_lock().is_ok() {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }
}
