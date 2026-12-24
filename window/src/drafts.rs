//! What the owner has typed in the window and not yet sent: each seat's drafts, its say, its
//! question for the GM and its answer to the GM's clarification, kept in one file in the
//! table's private data folder that only the owner can read. A draft is the window's alone
//! and reaches the table only when it is sent, so no seat's view ever holds one. It is kept
//! with its seat, so a draft written as one PC is never offered as another.

use crate::kept::Kept;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The say's draft: the words, for everyone who is there or whispered to one companion, and the
/// attempt, in either part or both, or the pass.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Say {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// Whether the words are whispered to one companion. A draft kept before whispers calls it
    /// `private`.
    #[serde(default, alias = "private", skip_serializing_if = "std::ops::Not::not")]
    pub whisper: bool,
    /// The companion they are whispered to, once chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The companion they were to be whispered to, who is no longer there, until the owner
    /// chooses again who the words are for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<String>,
    /// Whether the say ends with an attempt or a pass, once chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<Choice>,
    /// What the companions who are there see of the PC's attempt, as typed. A draft kept before
    /// an attempt had two parts has the whole of it here.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attempt: String,
    /// What only the GM is told of it, as typed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hidden: String,
}

impl Say {
    /// Fit the draft to `companions`, those who are there now: whether that changed it.
    ///
    /// With nobody there the attempt has one field, for the GM alone, which takes what stood in
    /// both. It stays the GM's when somebody comes: only the owner makes any of it visible. A
    /// whisper to a companion who is not there is for nobody until the owner chooses again, also
    /// once that companion is back, and it stays a whisper.
    pub fn fit(&mut self, companions: &[String]) -> bool {
        let before = self.clone();
        if companions.is_empty() && !self.attempt.is_empty() {
            self.hidden = self.whole();
            self.attempt.clear();
        }
        if let Some(to) = self.to.take_if(|to| !companions.contains(to))
            && self.whisper
        {
            self.lost = Some(to);
        }
        *self != before
    }

    /// Both parts of the attempt as one, each on lines of its own, as the table joins them.
    pub fn whole(&self) -> String {
        let parts = [&self.attempt, &self.hidden];
        let parts: Vec<&str> = parts
            .into_iter()
            .map(String::as_str)
            .filter(|part| !part.trim().is_empty())
            .collect();
        parts.join("\n")
    }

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

/// The question's draft: its words. A draft kept from when a question could be for everyone
/// here may also say whom it was for, which is not read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
}

impl Question {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// The draft of an answer to the GM's clarification of the seat's attempt in `beat`: it is
/// offered for that beat's clarification alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub beat: u64,
    pub words: String,
}

/// One seat's drafts, as the file keeps them: nothing for what holds no draft.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    #[serde(default, skip_serializing_if = "Say::is_empty")]
    pub say: Say,
    #[serde(default, skip_serializing_if = "Question::is_empty")]
    pub question: Question,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answer>,
}

/// The drafts of the seat the window plays, in the file at `path`.
pub struct Drafts {
    kept: Kept<BTreeMap<String, Seat>>,
    /// The PC the window plays, whose drafts these are.
    seat: String,
}

impl Drafts {
    pub fn new(path: &Path, seat: &str) -> Self {
        Self {
            kept: Kept::new(path, "drafts"),
            seat: seat.to_owned(),
        }
    }

    /// The seat's drafts as they were kept, or none when none were.
    pub fn seat(&self) -> Result<Seat, String> {
        let kept = self.kept.read()?.unwrap_or_default();
        Ok(kept.get(&self.seat).cloned().unwrap_or_default())
    }

    /// Keep `drafts` as the seat's, leaving every other seat's as they were. A seat with no
    /// draft keeps nothing.
    pub fn keep(&self, drafts: &Seat) -> Result<(), String> {
        self.kept.change(|kept| {
            let mut kept = kept.unwrap_or_default();
            if *drafts == Seat::default() {
                kept.remove(&self.seat);
            } else {
                kept.insert(self.seat.clone(), drafts.clone());
            }
            kept
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn ilse() -> Seat {
        Seat {
            say: Say {
                words: "Who else is awake under this roof?\nAnswer me.".to_owned(),
                whisper: true,
                to: Some("Garrow Teague".to_owned()),
                choice: Some(Choice::Attempt),
                attempt: "Watches her face while she answers.".to_owned(),
                ..Say::default()
            },
            question: Question {
                words: "Is her sleeve wet from the rain?".to_owned(),
            },
            answer: Some(Answer {
                beat: 3,
                words: "Whether she is lying.".to_owned(),
            }),
        }
    }

    #[test]
    fn a_question_kept_when_the_window_asked_who_sees_it_opens_with_its_words() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("free-play.drafts");
        // Drafts as the window before #207 kept them: two seats', one with each choice.
        let kept = r#"{
          "Garrow Teague": {"say": {"words": "", "private": false, "to": null, "choice": null,
            "attempt": ""}, "question": {"words": "Is the bar new?", "alone": false},
            "answer": null},
          "Ilse Varrow": {"say": {"words": "Who else is awake under this roof?\nAnswer me.",
            "private": true, "to": "Garrow Teague", "choice": "attempt",
            "attempt": "Watches her face while she answers."},
            "question": {"words": "Is her sleeve wet from the rain?", "alone": true},
            "answer": {"beat": 3, "words": "Whether she is lying."}}
        }"#;
        std::fs::write(&path, kept).unwrap();

        let garrow = Drafts::new(&path, "Garrow Teague").seat().unwrap();
        assert_eq!(garrow.question.words, "Is the bar new?");
        assert_eq!(Drafts::new(&path, "Ilse Varrow").seat(), Ok(ilse()));
    }

    #[test]
    fn a_draft_keeps_both_parts_of_its_attempt_and_whom_its_whisper_lost() {
        let folder = tempfile::tempdir().unwrap();
        let drafts = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
        let mut seat = ilse();
        seat.say.hidden = "Looks for the lamp behind her.".to_owned();
        drafts.keep(&seat).unwrap();
        assert_eq!(drafts.seat(), Ok(seat.clone()));
        assert!(seat.say.fit(&["Maren Esk".to_owned()]));
        assert_eq!(seat.say.lost.as_deref(), Some("Garrow Teague"));
        drafts.keep(&seat).unwrap();
        assert_eq!(drafts.seat(), Ok(seat));
    }

    #[test]
    fn a_draft_is_kept_with_its_seat_and_never_offered_as_another_pc_s() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("free-play.drafts");
        let as_ilse = Drafts::new(&path, "Ilse Varrow");
        let as_garrow = Drafts::new(&path, "Garrow Teague");
        assert_eq!(as_ilse.seat(), Ok(Seat::default()), "Nothing is kept yet");

        as_ilse.keep(&ilse()).unwrap();
        assert_eq!(
            as_ilse.seat(),
            Ok(ilse()),
            "Ilse's say, question and answer come back whole"
        );
        assert_eq!(
            as_garrow.seat(),
            Ok(Seat::default()),
            "Ilse's drafts are not offered as Garrow's"
        );

        let garrow = Seat {
            say: Say {
                choice: Some(Choice::Pass),
                ..Say::default()
            },
            ..Seat::default()
        };
        as_garrow.keep(&garrow).unwrap();
        assert_eq!(as_garrow.seat(), Ok(garrow));
        assert_eq!(as_ilse.seat(), Ok(ilse()), "Garrow's draft leaves Ilse's");

        // The say sent, the question and the answer stay.
        let asking = Seat {
            say: Say::default(),
            ..ilse()
        };
        as_ilse.keep(&asking).unwrap();
        assert_eq!(as_ilse.seat(), Ok(asking));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("\"say\": {}"),
            "No empty say is kept: {text}"
        );

        // Every draft sent, Ilse's are kept as none, and Garrow's stay.
        as_ilse.keep(&Seat::default()).unwrap();
        assert_eq!(as_ilse.seat(), Ok(Seat::default()));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("Ilse Varrow"),
            "No empty draft is kept: {text}"
        );
        assert!(text.contains("Garrow Teague"), "{text}");
    }

    #[test]
    fn a_say_kept_before_the_question_had_its_draft_is_read_as_it_was() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("free-play.drafts");
        std::fs::write(
            &path,
            r#"{"Ilse Varrow": {"say": {"words": "Hold the lamp higher", "choice": "pass"}}}"#,
        )
        .unwrap();
        let kept = Drafts::new(&path, "Ilse Varrow").seat().unwrap();
        assert_eq!(kept.say.words, "Hold the lamp higher");
        assert_eq!(kept.say.choice, Some(Choice::Pass));
        assert_eq!(kept.question, Question::default());
        assert_eq!(kept.answer, None);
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
        assert!(
            drafts.seat().is_err(),
            "An unreadable file is said to be so"
        );
        assert!(
            drafts.keep(&ilse()).is_err(),
            "An unreadable file is not replaced"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not drafts");
    }
}
