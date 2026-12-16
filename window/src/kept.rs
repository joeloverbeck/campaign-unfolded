//! What the window keeps on this machine: its look, how far each seat's conversation was
//! read and what the owner typed and has not sent, each in a JSON file of its own that only
//! the owner can read. Every such file is handled one way. A missing file keeps nothing yet.
//! A file the window cannot read is left as it is: the window says why and keeps nothing in
//! it, so nothing the owner kept is lost to a file the window misread.

use serde::Serialize;
use serde::de::DeserializeOwned;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

/// The file at `path`, which keeps a `T`.
pub struct Kept<T> {
    path: PathBuf,
    /// What the file keeps, in the words the window says it in.
    holds: &'static str,
    kept: PhantomData<fn() -> T>,
}

impl<T: Serialize + DeserializeOwned> Kept<T> {
    /// The file at `path`, which keeps what `holds` names.
    pub fn new(path: &Path, holds: &'static str) -> Self {
        Self {
            path: path.to_owned(),
            holds,
            kept: PhantomData,
        }
    }

    /// What the file keeps: `None` when there is no file yet, and why not when the window
    /// cannot read it.
    pub fn read(&self) -> Result<Option<T>, String> {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => self.parsed(&text).map(Some),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("cannot read {}: {error}", self.path.display())),
        }
    }

    /// Keep what `change` makes of what the file keeps, `None` when nothing is kept yet,
    /// readable by the owner alone. The file stays locked from the reading to the replacing.
    /// A file the window cannot read is left as it is, and the error says why.
    pub fn change(&self, change: impl FnOnce(Option<T>) -> T) -> Result<(), String> {
        campaign_table::private::update(&self.path, |text| {
            let kept = text.map(|text| self.parsed(&text)).transpose()?;
            let text = serde_json::to_string(&change(kept))
                .map_err(|error| format!("cannot write {}: {error}", self.path.display()))?;
            Ok(format!("{text}\n"))
        })
    }

    fn parsed(&self, text: &str) -> Result<T, String> {
        serde_json::from_str(text).map_err(|error| {
            format!(
                "{} holds no {} the window can read: {error}",
                self.path.display(),
                self.holds
            )
        })
    }
}
