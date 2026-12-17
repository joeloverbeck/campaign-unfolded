//! The tables the owner has set up for a sitting at the window, as `campaign` remembers
//! them: one file in the private data folder, readable by the owner alone, with each
//! table's name, its store, its scene and the character the owner plays there, and which
//! table was opened last. It holds no credential and nothing of the fiction. The store
//! stays the authority for the scene and for who controls each seat: when the store and
//! this file disagree about a seat, the store is right.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file's name in the private data folder.
pub const FILE: &str = "tables.json";

/// Every table set up for a sitting.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrangement {
    /// The table opened last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// Each table, by its name.
    #[serde(default)]
    pub tables: BTreeMap<String, Arranged>,
}

/// One table set up for a sitting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arranged {
    /// Where the table is kept.
    pub store: PathBuf,
    /// What it plays.
    pub scene: Played,
    /// The seat of the character the owner plays there.
    pub character: String,
}

/// The scene a table plays: free play only, which the window shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Played {
    /// The public scene of free play.
    FreePlay,
    /// The situation of a private rehearsal prepared at the table's store.
    Rehearsal(PathBuf),
}

impl Arrangement {
    /// The file in the private data folder `data`.
    pub fn path(data: &Path) -> PathBuf {
        data.join(FILE)
    }

    /// The tables set up in `data`: none before the first. A file that cannot be read is
    /// left as it is.
    pub fn read(data: &Path) -> Result<Self, String> {
        let path = Self::path(data);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parsed(&path, &text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(format!(
                "cannot read the tables you set up, {}: {error}",
                path.display()
            )),
        }
    }

    fn parsed(path: &Path, text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| {
            format!(
                "The tables you set up, {}, cannot be read ({error}). It is left as it is: \
                 mend it or move it aside, then start again.",
                path.display()
            )
        })
    }

    /// Change the tables set up in `data` by `change`, holding the file from the reading
    /// to the replacing. A file that cannot be read is left as it is.
    pub fn change(data: &Path, change: impl FnOnce(&mut Self)) -> Result<(), String> {
        let path = Self::path(data);
        crate::private::update(&path, |text| {
            let mut arrangement = match text {
                Some(text) => Self::parsed(&path, &text)?,
                None => Self::default(),
            };
            change(&mut arrangement);
            Ok(format!(
                "{}\n",
                serde_json::to_string_pretty(&arrangement).expect("The arrangement is JSON")
            ))
        })
    }
}

/// Whether `name` can name a table: letters, digits, `-` and `_`, starting with a letter or
/// a digit.
pub fn nameable(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}
