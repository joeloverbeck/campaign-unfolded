//! What the owner has typed in the window and not yet sent: each seat's drafts, kept in one
//! file in the table's private data folder that only the owner can read. A draft is the
//! window's alone and reaches the table only when it is sent, so no seat's view ever holds
//! one. It is kept with its seat, so a draft written as one PC is never offered as another.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The say's draft: the words, for everyone present or for one companion, and the attempt
/// or the pass.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Say {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// Whether the words are for one companion alone, with the GM.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    /// The companion the words are for, once chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Whether the say ends with an attempt or a pass, once chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<Choice>,
    /// What the PC attempts, as typed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attempt: String,
}

impl Say {
    /// Whether nothing has been typed or chosen.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// How a say ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Attempt,
    Pass,
}

/// One seat's drafts, as the file keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Seat {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    say: Option<Say>,
}

/// The drafts of the seat the window plays, in the file at `path`.
pub struct Drafts {
    path: PathBuf,
    /// The PC the window plays, whose drafts these are.
    seat: String,
}

impl Drafts {
    pub fn new(path: &Path, seat: &str) -> Self {
        Self {
            path: path.to_owned(),
            seat: seat.to_owned(),
        }
    }

    /// The seat's say as it was kept, or an empty one when none was.
    pub fn say(&self) -> Result<Say, String> {
        let kept = match std::fs::read_to_string(&self.path) {
            Ok(text) => self.parsed(&text)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(error) => {
                return Err(format!("cannot read {}: {error}", self.path.display()));
            }
        };
        Ok(kept
            .get(&self.seat)
            .and_then(|seat| seat.say.clone())
            .unwrap_or_default())
    }

    /// Keep `say` as the seat's draft, leaving every other seat's as it was. An empty say
    /// keeps none.
    pub fn keep(&self, say: &Say) -> Result<(), String> {
        campaign_table::private::update(&self.path, |text| {
            let mut kept = match text {
                Some(text) => self.parsed(&text)?,
                None => BTreeMap::new(),
            };
            let seat = kept.entry(self.seat.clone()).or_default();
            seat.say = (!say.is_empty()).then(|| say.clone());
            if *seat == Seat::default() {
                kept.remove(&self.seat);
            }
            serde_json::to_string_pretty(&kept)
                .map(|text| text + "\n")
                .map_err(|error| format!("cannot write the drafts: {error}"))
        })
    }

    fn parsed(&self, text: &str) -> Result<BTreeMap<String, Seat>, String> {
        serde_json::from_str(text).map_err(|error| {
            format!(
                "{} holds no drafts the window can read: {error}",
                self.path.display()
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn ilse() -> Say {
        Say {
            words: "Who else is awake under this roof?\nAnswer me.".to_owned(),
            private: true,
            to: Some("Garrow Teague".to_owned()),
            choice: Some(Choice::Attempt),
            attempt: "Watches her face while she answers.".to_owned(),
        }
    }

    #[test]
    fn a_draft_is_kept_with_its_seat_and_never_offered_as_another_pc_s() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("free-play.drafts");
        let as_ilse = Drafts::new(&path, "Ilse Varrow");
        let as_garrow = Drafts::new(&path, "Garrow Teague");
        assert_eq!(as_ilse.say(), Ok(Say::default()), "Nothing is kept yet");

        as_ilse.keep(&ilse()).unwrap();
        assert_eq!(as_ilse.say(), Ok(ilse()), "Ilse's draft comes back whole");
        assert_eq!(
            as_garrow.say(),
            Ok(Say::default()),
            "Ilse's draft is not offered as Garrow's"
        );

        let garrow = Say {
            choice: Some(Choice::Pass),
            ..Say::default()
        };
        as_garrow.keep(&garrow).unwrap();
        assert_eq!(as_garrow.say(), Ok(garrow));
        assert_eq!(as_ilse.say(), Ok(ilse()), "Garrow's draft leaves Ilse's");

        // Sent, Ilse's draft is kept as none, and Garrow's stays.
        as_ilse.keep(&Say::default()).unwrap();
        assert_eq!(as_ilse.say(), Ok(Say::default()));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("Ilse Varrow"),
            "No empty draft is kept: {text}"
        );
        assert!(text.contains("Garrow Teague"), "{text}");
    }

    #[test]
    fn only_the_owner_can_read_the_drafts_and_a_file_the_window_cannot_read_is_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("free-play.drafts");
        let drafts = Drafts::new(&path, "Ilse Varrow");
        drafts.keep(&ilse()).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "Only the owner reads or writes the drafts");

        std::fs::write(&path, "not drafts").unwrap();
        assert!(drafts.say().is_err(), "An unreadable file is said to be so");
        assert!(
            drafts.keep(&ilse()).is_err(),
            "An unreadable file is not replaced"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not drafts");
    }
}
