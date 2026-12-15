//! Free play's beats, as the table holds them: one beat at a time, at one stage
//! (docs/foundation/time-and-recovery.md, PACE-10 to PACE-13, in the glossary's words).
//!
//! **The beat.** The GM opens a beat, with narration and any non-player character's
//! speech in order. The first beat needs narration, and so does one after a beat in which
//! an attempt stood. The beat is then open until its last say: each PC present has one,
//! in any order. Then the GM resolves the beat's attempts one at a time, in the order
//! they were declared, and when none is left it opens the next beat.
//!
//! **The say.** One request: the PC's words, if any, heard by everyone present or by one
//! named companion and the GM, then an attempt or a pass, which everyone present sees.
//! It names the beat it belongs to, and the table accepts it while that beat is open and
//! the PC has not had their say, whatever arrived since its seat last looked.
//!
//! **Waking.** A PC is woken when a beat opens; the GM when the last say arrives and
//! while it has work: nobody is woken only because another seat spoke. A seat's open work
//! carries the number its wake is told by ([`Beat::pending`]), which other seats' says do
//! not move.
//!
//! Everything here is recorded in the table's store, so a table that starts again finds
//! the beat where it was. Questions, clarifications, withdrawals and checks have their own
//! places in later work: a beat being resolved is where they will stand.

use crate::scene::{GM, Scene};
use serde::{Deserialize, Serialize};

/// Where the beat stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// The beat waits for the GM to open it.
    Opening,
    /// The beat is open: the PCs present have their say.
    Open,
    /// Every PC has had their say, and the GM resolves the attempts.
    Resolving,
    /// The scene has ended.
    Ended,
}

impl Stage {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Open => "open",
            Self::Resolving => "resolving",
            Self::Ended => "ended",
        }
    }

    pub(crate) fn named(name: &str) -> Option<Self> {
        [Self::Opening, Self::Open, Self::Resolving, Self::Ended]
            .into_iter()
            .find(|stage| stage.name() == name)
    }
}

/// One PC's say in a beat, as the table keeps it: the words are events of their own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub seat: &'static str,
    /// Its place in the beat, from 1: the order its attempt is resolved in.
    pub declared: u64,
    /// What the PC attempts, or `None` for a pass.
    pub attempt: Option<String>,
    /// Whether the GM has resolved its attempt.
    pub resolved: bool,
}

/// The beat the table holds, and the says given in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Beat {
    /// Moves with every change the table accepts in free play.
    pub revision: u64,
    /// The beat that waits to open, is open, or is being resolved, from 1.
    pub number: u64,
    pub stage: Stage,
    /// The revision at which the beat opened: what an owed say is told by.
    pub opened: u64,
    /// The says given in this beat, in the order they were declared.
    pub says: Vec<Said>,
}

impl Beat {
    /// A scene of free play before anything has happened: its first beat waits for the GM.
    pub fn first() -> Self {
        Self {
            revision: 0,
            number: 1,
            stage: Stage::Opening,
            opened: 0,
            says: Vec::new(),
        }
    }

    pub fn said(&self, seat: &str) -> Option<&Said> {
        self.says.iter().find(|said| said.seat == seat)
    }

    /// Whether the PC `seat` owes its say now.
    pub fn owes(&self, scene: &Scene, seat: &str) -> bool {
        self.stage == Stage::Open && scene.pc(seat).is_some() && self.said(seat).is_none()
    }

    /// The attempt the GM resolves next: the first unresolved one, in declared order.
    pub fn in_hand(&self) -> Option<&Said> {
        self.says
            .iter()
            .find(|said| said.attempt.is_some() && !said.resolved)
    }

    /// The number the open work of `seat` is told by, if it has any. An owed say is told
    /// by the revision at which its beat opened, so another seat's say does not tell it
    /// again; the GM's work by the revision that gave it.
    pub fn pending(&self, scene: &Scene, seat: &str) -> Option<u64> {
        match self.stage {
            Stage::Open if self.owes(scene, seat) => Some(self.opened),
            Stage::Opening | Stage::Resolving if seat == GM => Some(self.revision),
            _ => None,
        }
    }
}

/// One part of what the GM tells: narration, or what a named non-player character says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// The non-player character who says `words`, or `None` for narration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    pub words: String,
}

/// A PC's say, as its seat gives it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Say {
    /// What the PC says, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// The one companion the words are said to privately, by full or first name; the GM
    /// hears them too. `None` for everyone present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// What the PC attempts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<String>,
    /// Whether the PC passes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pass: bool,
}

/// The beat as every seat may see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeatView {
    pub number: u64,
    pub stage: Stage,
    /// The PCs who have had their say in this beat, in the order they had it.
    pub said: Vec<String>,
    /// The PCs whose say the beat still waits for.
    pub owed: Vec<String>,
    /// The beat's attempts, in the order they were declared.
    pub attempts: Vec<Attempted>,
}

/// One attempt of the beat, as everyone present saw it declared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attempted {
    /// The PC who attempts it.
    pub by: String,
    pub attempt: String,
    pub resolved: bool,
}
