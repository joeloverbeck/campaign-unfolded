//! The headless table: the one authority over the scene's audiences, its open work and
//! the consequences it has accepted. The owner's console and every seat's tools reach it
//! through the same entry points.
//!
//! **Who decides.** A PC's player chooses what the PC does. The GM poses each decision in
//! its own words and narrates what follows; which outcome follows a choice is the scene's,
//! and the GM tells it. While nobody holds the GM's seat, the scene's authored words stand
//! in for the GM, at once.
//!
//! **Waiting.** A seat's session may wait for the table. Its wait is held, without an
//! answer, until something reaches that seat: anything it sees or hears, or work of its
//! own. Then the table answers it with what is new. Nothing is asked of a model while it
//! waits, and time passing changes nothing.
//!
//! **The floor.** While a decision is open, one seat holds the floor, set by the open
//! work: the GM until it poses the decision, and again from the choice until it narrates
//! what follows; the step's PC until it chooses. The holder speaks and acts freely. Every
//! other seat says one line, aloud or to one companion, and then has had its say until its
//! line is given back: other seats' words do not wake it, and words it sends anyway are
//! answered, unsaid, with what gives its line back ([`Again`]). An act moves the open work
//! and gives every seat its line again. A line of the deciding PC's gives one to the seats
//! that heard it alone, so a confidence shows no other PC that it was said. Every seat is
//! paced alike, whoever controls it, and nothing a seat is told names a controller.
//!
//! The GM's narration while it holds the floor gives the PCs no further line: only its
//! pose and its narration of what follows a choice do. A GM played by an agent answers
//! the lines it hears, and PCs played by agents answer each of its lines, so narration
//! that gave them another line would let those seats talk on among themselves faster than
//! a person at the table can read, as the mixed exchange of 2026-12-14 did. A conversation
//! with the world's people stays possible: while a PC decides, each of its lines gives the
//! GM one more, so the GM answers it line for line, at the pace of the PC whose decision
//! it is.
//!
//! This is a local rule for the trial's prepared scenes (owner, 2026-12-14), kept in the
//! running table's memory alone: a table that starts again gives every seat its line
//! again. Conversation while no decision is open belongs to a later spec (`EVID-5`).

// The owner's window, beside the console's `/window` command: a child of this module, so
// that it reaches the table's own state.
#[path = "window.rs"]
mod window;

pub use window::{Presence, SeatPresence};

use crate::admission::Client;
use crate::beats::{
    Attempt, Awaited, Beat, BeatView, InPlace, Next, Part, Questions, Reply, Said, Say, Stage,
    Unanswered,
};
use crate::check::{Check, Dice};
use crate::clock::Clock;
use crate::places::{Noticed, Places, opening};
use crate::scene::{Briefing, GM, GM_NAME, ORIGINAL, Pc, Scene, Step};
use crate::store::{Change, Control, Event, HandedOver, Moved, Open, Phase, Store, StoreError};
use crate::waits::{Asked, Cause, Log, Op};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc;
use unfolded_agent_players::seats::{
    ClaimRefused, Event as Told, Game, Heard, Holder, Joining, Pending, Refusal, Seats, Submitted,
    Waiting,
};

const STOPPED: &str = "The party stops here.";
/// What a request of a prepared scene is told in a scene of free play.
const IN_BEATS: &str = "This scene moves in beats, not by prepared decisions.";
/// What a request of free play is told in a prepared scene.
const BY_DECISIONS: &str = "This scene moves by prepared decisions; it has no beats.";
/// What the owner is told on asking to play the GM at the console in free play.
const NO_GM_HERE: &str = "In free play the console plays PCs, not the GM. Hand the GM's seat \
     over: /hand-over gm=claude or gm=codex, or /hand-over gm for a stand-in you drive by hand.";
/// What the table tells every seat once the scene has ended, in its view, in the answer
/// that ends it and in a refusal after it: no wait will be answered with anything new.
pub(crate) const SCENE_ENDED: &str = "The scene has ended. There is nothing more to wait for.";
const UNSEATED: &str = "This session holds no seat. Join again.";
pub(crate) const SUPERSEDED: &str = "This session no longer controls its seat.";
pub(crate) const LEFT: &str = "This session left its seat.";
pub(crate) const CLOSED: &str = "The table has closed.";
/// What the owner's window alone is told when the sitting stops after a failed inspection.
/// It names no seat and no passage: the report is the terminal's.
const SITTING_STOPPED: &str = "The sitting has stopped.";
/// What a session that sends a request of the owner's window alone is told. It says only
/// that a seat does not make it, and names no one who does.
const NOT_A_SEATS: &str = "The table takes that request from no seat.";
/// The status of the table's answer to words a seat sent after it had had its say.
pub(crate) const LATER: &str = "later";

/// What gives a seat that has had its say its line back, by who holds the floor. What it
/// is told is the same for every seat in that phase and names no controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Again {
    /// The GM holds the floor: only its pose of a decision, or its narration of what
    /// follows a choice.
    GmActs,
    /// A PC decides: each of that PC's lines, to the seats that hear it, and its choice.
    PcSpeaksOrChooses,
}

impl Again {
    /// When the seat may speak again, in words.
    fn when(self) -> &'static str {
        match self {
            Self::GmActs => {
                "once the GM poses a decision or tells what follows a choice, not when it \
                 narrates otherwise"
            }
            Self::PcSpeaksOrChooses => {
                "once the PC whose decision it is speaks in your hearing or chooses"
            }
        }
    }

    /// What the seat's status says.
    pub fn status(self) -> String {
        format!(
            "You have had your say: you may speak again {}.",
            self.when()
        )
    }

    /// What the table answers words the seat sends anyway.
    pub fn not_said(self) -> String {
        format!(
            "Not said: you have had your say for now. You may speak again {}.",
            self.when()
        )
    }
}

/// Why words a seat sent were not said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotSaid {
    Refused(Refused),
    /// The seat has had its say. Not a refusal: every seat's words wait for their moment.
    Later(Again),
}

impl From<Refused> for NotSaid {
    fn from(refused: Refused) -> Self {
        Self::Refused(refused)
    }
}

/// What the caller is told, as any refusal is.
impl From<NotSaid> for Refused {
    fn from(not_said: NotSaid) -> Self {
        match not_said {
            NotSaid::Refused(refused) => refused,
            NotSaid::Later(again) => Self(again.not_said()),
        }
    }
}

/// Where the answer to one request goes. The table answers most requests at once, and
/// holds a wait's until something reaches its seat.
pub trait Answer: Send {
    fn send(self: Box<Self>, line: String);

    /// Whether whoever asked has gone, so no answer can arrive.
    fn hung_up(&self) -> bool {
        false
    }
}

/// An answer within this process.
impl Answer for mpsc::Sender<String> {
    fn send(self: Box<Self>, line: String) {
        let _ = mpsc::Sender::send(&self, line);
    }
}

/// An answer over the table's socket.
impl Answer for unfolded_agent_transport::Reply {
    fn send(self: Box<Self>, line: String) {
        unfolded_agent_transport::Reply::send(*self, line);
    }

    fn hung_up(&self) -> bool {
        unfolded_agent_transport::Reply::hung_up(self)
    }
}

/// Who sent a request, as the table knows it.
#[derive(Clone, Copy, Debug)]
pub enum Caller<'a> {
    /// The owner, at the console, acting for a seat that is still theirs.
    Owner { seat: &'a str },
    /// The agent session the shared seat registry knows by `identity`.
    Session { identity: &'a str },
    /// The owner, in the window that joined as `identity` to play the seat the console
    /// plays.
    Window { identity: &'a str },
}

/// Why the table did nothing, in words its caller may see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub String);

/// What one seat may see now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    pub scene: String,
    /// The PC this seat plays, or the GM.
    pub pc: String,
    pub gm: bool,
    /// Who hears what this seat says.
    pub hearers: Vec<String>,
    /// What this seat has seen or heard, in order.
    pub history: Vec<Entry>,
    /// What this seat must answer, if anything.
    pub pending: Option<Decision>,
    pub ended: bool,
    /// What the seat alone was given to know when the scene began: a PC's confidence, or
    /// the GM's own facts. What others tell it stays in its history, as their words.
    #[serde(default)]
    pub knows: Vec<String>,
    /// Whether the seat has had its say: it said its line while another seat held the
    /// floor. If it has, what gives its line back.
    #[serde(default)]
    pub had_its_say: Option<Again>,
    /// The GM's preparation for the work in hand. A PC has none.
    pub notes: Vec<String>,
    /// What is written for this seat beyond the scene. The original scene has none.
    #[serde(default)]
    pub briefing: Briefing,
    /// In a scene of free play, the beat as this seat may see it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<BeatView>,
    /// In a scene of free play, the questions to the GM as this seat alone may see them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub questions: Option<Questions>,
}

/// What a seat was told of an attempt as it was declared, for what it is told of it later.
#[derive(Default)]
struct Declared {
    /// Its hidden part.
    hidden: Option<String>,
    /// Where its visible part began, and who was shown it.
    visible: Option<(Option<String>, Vec<String>)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The PC who spoke, the non-player character whose speech it is, or `None` for
    /// narration and what the table marks.
    pub speaker: Option<String>,
    /// Whom it was said, whispered or told to, when not to everyone at the table: `you` for
    /// the seat that sees it. Where the table marks that two whisper, the one whispered to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    pub text: String,
    /// What kind of thing it is.
    #[serde(default, skip_serializing_if = "Kind::said")]
    pub kind: Kind,
    /// In free play, the beat it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<u64>,
    /// For an outcome, a clarification, a check or a roll, the PC whose attempt it
    /// concerns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolves: Option<String>,
    /// For an answer, the PC whose question it answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asker: Option<String>,
    /// For a question and its answer, which of those in the seat's own history it is, counted
    /// from 1: a seat may ask again before it is answered. How many others asked, it never says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<u64>,
    /// For an answer, which of its three kinds it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<Reply>,
    /// For a check, the check as the GM called it; for a roll, with its dice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<Check>,
    /// For a withdrawal, the hidden part of the attempt, if it had one: `text` is the visible
    /// part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<String>,
    /// For a withdrawal, in the GM's history alone, the other PCs who saw the attempt begin
    /// and are not told that it was withdrawn: the GM tells them what they see of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saw_it_begin: Vec<String>,
    /// Where the table marks that two whisper, in the GM's history alone, the PCs beside them,
    /// who are told that they do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seen_by: Vec<String>,
    /// For where a beat opens, the place the seat's PC was in as it opened. In the GM's
    /// history, the place whose PCs received the entry, or the place a PC goes to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// For where a beat opens, that it brought the seat's PC nothing new: they are told nothing,
    /// and are where they knew, with the companions they knew of.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unchanged: bool,
    /// For where a beat opens, in the GM's history alone: each place, and who was in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<InPlace>,
    /// For a passage of the GM's that is heard or seen from another place, where from, in the
    /// GM's words. When a PC is its speaker, it gives that PC's own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard_from: Option<String>,
    /// For a passage told to the seat's PC and not to every companion beside it, the
    /// companions beside it who notice it too: an empty list when the PC alone does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noticed_with: Option<Vec<String>>,
    /// In place of `noticed_with` while the seat's PC hides, that not everyone there notices
    /// the passage. It is the same whoever else does: more would say who has noticed the PC.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_noticed_by_all: bool,
    /// For a PC who goes to a place or hides, in the GM's history alone, the PCs who do not
    /// notice it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unnoticed_by: Vec<String>,
    /// For an attempt, in the GM's history alone, the PCs who are there and are not shown it:
    /// they do not know that its PC is there, or its PC does not know that they are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missed_by: Vec<String>,
    /// For a whisper, in the GM's history alone, that the companion it is for is not there,
    /// and does not hear it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unheard: bool,
}

impl Entry {
    /// Whether it is a passage of what the GM tells in free play.
    pub(crate) fn passage(&self) -> bool {
        self.kind.passage()
    }
}

/// What kind of thing an entry is. A prepared scene's are all [`Kind::Said`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Words or narration at a prepared scene's table.
    #[default]
    Said,
    /// The table marks where a beat opens.
    Opening,
    /// The GM's narration.
    Narration,
    /// A non-player character's speech, which the GM gives.
    Speech,
    /// A PC's words in its say, aloud. One recorded before a whisper had a kind of its own may
    /// be to one companion.
    Words,
    /// A PC's words in its say, whispered to one companion.
    Whisper,
    /// The table marks that a PC whispers to a companion, for whoever else is there: who
    /// whispers to whom, with no words.
    Whispering,
    /// The visible part of what a PC attempts in its say.
    Attempt,
    /// The hidden part of what a PC attempts in its say. Its player and the GM alone are told
    /// it.
    Hidden,
    /// A PC's pass in its say.
    Pass,
    /// The table marks where the GM tells what follows an attempt.
    Outcome,
    /// A PC's question to the GM, out of character.
    Question,
    /// The GM's answer to a question.
    Answer,
    /// The GM's clarification of the attempt in hand.
    Clarification,
    /// A PC's answer to the GM's clarification of its attempt.
    Clarified,
    /// A PC withdraws its attempt: it is not made.
    Withdrawal,
    /// The GM calls a check on the attempt in hand: how hard it is, and what is at risk.
    Check,
    /// The table rolls the dice for a check, as the attempt's player chose.
    Roll,
    /// A PC goes to a place, as the GM says. Only the GM's history holds it.
    Goes,
    /// A PC hides where they are, as the GM says. Only the GM's history holds it.
    Hides,
    /// A PC notices that a companion is there, or is gone, as the GM says. Only the GM's
    /// history holds it.
    Notices,
}

impl Kind {
    const ALL: [Self; 21] = [
        Self::Said,
        Self::Opening,
        Self::Narration,
        Self::Speech,
        Self::Words,
        Self::Whisper,
        Self::Whispering,
        Self::Attempt,
        Self::Hidden,
        Self::Pass,
        Self::Outcome,
        Self::Question,
        Self::Answer,
        Self::Clarification,
        Self::Clarified,
        Self::Withdrawal,
        Self::Check,
        Self::Roll,
        Self::Goes,
        Self::Hides,
        Self::Notices,
    ];

    fn said(&self) -> bool {
        *self == Self::Said
    }

    /// Whether it is a passage of what the GM tells in free play.
    pub fn passage(self) -> bool {
        matches!(self, Self::Narration | Self::Speech)
    }

    /// Whether it is a part of a PC's say, or the table's mark of one.
    pub fn of_a_say(self) -> bool {
        matches!(
            self,
            Self::Words
                | Self::Whisper
                | Self::Whispering
                | Self::Attempt
                | Self::Hidden
                | Self::Pass
        )
    }

    /// Whether it stays between one player and the GM, whichever of the two it is from.
    pub fn between(self) -> bool {
        matches!(
            self,
            Self::Hidden
                | Self::Pass
                | Self::Question
                | Self::Answer
                | Self::Clarification
                | Self::Clarified
                | Self::Withdrawal
                | Self::Check
                | Self::Roll
        )
    }

    /// The name the store, a seat's view and a kept note have for it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Said => "said",
            Self::Opening => "opening",
            Self::Narration => "narration",
            Self::Speech => "speech",
            Self::Words => "words",
            Self::Whisper => "whisper",
            Self::Whispering => "whispering",
            Self::Attempt => "attempt",
            Self::Hidden => "hidden",
            Self::Pass => "pass",
            Self::Outcome => "outcome",
            Self::Question => "question",
            Self::Answer => "answer",
            Self::Clarification => "clarification",
            Self::Clarified => "clarified",
            Self::Withdrawal => "withdrawal",
            Self::Check => "check",
            Self::Roll => "roll",
            Self::Goes => "goes",
            Self::Hides => "hides",
            Self::Notices => "notices",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    /// The revision a response must name: the decision's number as a seat sees it.
    pub revision: u64,
    pub question: String,
    /// The numbered options a PC chooses from. The GM answers in its own words.
    pub options: Vec<String>,
}

/// A seat's response to its open work, and the request's key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub key: String,
    pub act: Act,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// A PC's option, counted from 1.
    Option(usize),
    /// The GM poses the decision to its PC with this question.
    Pose(String),
    /// The GM narrates what follows the PC's choice.
    Narrate(String),
}

/// How a seat's session stopped listening to the table, or stalled its seat, for the
/// owner's eyes only. Its seat and open work stay as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lapse {
    /// Its client broke its held wait, so nothing will wake it.
    StoppedWaiting,
    /// Its client ended, and its MCP server left the seat.
    Ended,
    /// In free play, its client ended after the scene had ended, as one is expected to:
    /// nothing at the table waits for it.
    EndedAfterTheScene,
}

/// Who controls a seat, for the owner's eyes only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatControl {
    pub seat: &'static str,
    pub pc: &'static str,
    pub controller: Controller,
}

impl SeatControl {
    /// The seat's name for the owner: its PC's, or the GM.
    pub fn name(&self) -> String {
        capitalized(self.pc)
    }
}

impl HandedOver {
    /// The seat's name for the owner: its PC's, or the GM.
    pub fn name(&self) -> String {
        capitalized(self.pc)
    }
}

/// The owner's lists of the seats' controls, [`Table::controls`] and
/// [`Table::handed_over`], each read by seat.
pub trait Controls {
    type Control;

    /// The control of `seat`, if the list holds it.
    fn of(&self, seat: &str) -> Option<&Self::Control>;
}

impl Controls for [SeatControl] {
    type Control = SeatControl;

    fn of(&self, seat: &str) -> Option<&SeatControl> {
        self.iter().find(|control| control.seat == seat)
    }
}

impl Controls for [HandedOver] {
    type Control = HandedOver;

    fn of(&self, seat: &str) -> Option<&HandedOver> {
        self.iter().find(|control| control.seat == seat)
    }
}

/// Who controls a seat: an owner's matter, never shown to a seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Controller {
    /// The owner, at the console.
    Console,
    /// The owner, in the window the console opened.
    Window,
    /// The scene's authored words, for a GM nobody holds.
    StandIn,
    /// The owner, though not at this console now.
    Owner,
    /// Handed over, and no session holds it.
    Unclaimed { client: Option<Client> },
    /// Held by an agent session.
    Session {
        client: Option<Client>,
        waiting: bool,
        /// In free play, its PC owes its say and has asked the GM a question it waits to
        /// hear answered, so a wait it holds is for that answer.
        for_its_answer: bool,
        /// In free play, it waited for the table while its seat owed the response it owes
        /// now, and had been told of: the table answered that wait at once with it.
        waited_owing: bool,
        silent_seconds: Option<u64>,
    },
}

/// The scene as it stands, and its store.
struct Play {
    scene: &'static Scene,
    store: Store,
    flow: Flow,
    /// Where the stand-in check's dice get their seeds.
    dice: Dice,
}

/// How the scene moves now.
enum Flow {
    /// A prepared scene's open decision, and its floor.
    Prepared(Floor),
    /// Free play's beat.
    Beats(Beat),
}

/// A prepared scene's open work, and the floor while a decision is open.
struct Floor {
    /// The open work's revision, which moves with every change of it.
    revision: u64,
    /// The open step, `None` once the scene has ended.
    step: Option<&'static Step>,
    phase: Phase,
    /// Whether the scene's authored words play the GM: nobody holds its seat.
    stand_in: bool,
    /// The seats that have had their say since the open work last moved.
    said: HashSet<&'static str>,
}

impl Play {
    fn floor(&self) -> Option<&Floor> {
        match &self.flow {
            Flow::Prepared(floor) => Some(floor),
            Flow::Beats(_) => None,
        }
    }

    fn floor_mut(&mut self) -> Option<&mut Floor> {
        match &mut self.flow {
            Flow::Prepared(floor) => Some(floor),
            Flow::Beats(_) => None,
        }
    }

    /// The revision of the table's open work, which moves with every change of it.
    fn revision(&self) -> u64 {
        match &self.flow {
            Flow::Prepared(floor) => floor.revision,
            Flow::Beats(beat) => beat.revision,
        }
    }

    /// Whether the scene moves in beats of free play, which no prepared words play.
    fn in_beats(&self) -> bool {
        matches!(self.flow, Flow::Beats(_))
    }

    /// Whether the scene has ended: its history is closed, and later play is a new scene.
    fn ended(&self) -> bool {
        match &self.flow {
            Flow::Prepared(floor) => floor.step.is_none(),
            Flow::Beats(beat) => beat.stage == Stage::Ended,
        }
    }

    /// Whether the scene's authored words play the GM now.
    fn stands_in(&self) -> bool {
        self.floor().is_some_and(|floor| floor.stand_in)
    }

    /// Let the scene's authored words play the GM, or stop them: only a prepared scene
    /// has words to stand in with.
    fn stand_in_for_gm(&mut self, stand_in: bool) {
        if let Some(floor) = self.floor_mut() {
            floor.stand_in = stand_in;
        }
    }

    /// Whether, in free play, the PC `seat` owes its say and waits for the GM's answer to a
    /// question of its own: a wait of its is for that answer, not for the say it knows of.
    fn asks_before_its_say(&self, seat: &str) -> bool {
        matches!(&self.flow, Flow::Beats(beat) if beat.asks_before_its_say(self.scene, seat))
    }

    /// Whether, in free play, the PC `seat` owes a response and waits for the GM's answer to
    /// a question of its own: a wait of its is for that answer, not for what it knows it owes.
    fn waits_for_its_answer(&self, seat: &str) -> bool {
        matches!(&self.flow, Flow::Beats(beat) if beat.waits_for_its_answer(self.scene, seat))
    }

    /// The number the open work of `seat` is told by, if it has open work of its own.
    fn pending(&self, seat: &str) -> Option<u64> {
        match &self.flow {
            Flow::Prepared(floor) => (self.worker() == Some(seat)).then_some(floor.revision),
            Flow::Beats(beat) => beat.pending(self.scene, seat),
        }
    }

    fn everyone(&self) -> Vec<String> {
        std::iter::once(GM)
            .chain(self.scene.pcs.iter().map(|pc| pc.id))
            .map(str::to_owned)
            .collect()
    }

    /// The seat `id`, as the scene names it.
    fn seat(&self, id: &str) -> Option<&'static str> {
        self.scene.seat(id).map(|seat| seat.id)
    }

    fn name(&self, seat: &str) -> &'static str {
        self.scene.seat(seat).map_or("someone", |seat| seat.name)
    }

    /// The names of those who hear what `seat` says aloud: everyone else at the table, or in
    /// free play, for a PC, everyone else it believes is in its place.
    fn hearers(&self, seat: &str) -> Vec<String> {
        let others = match &self.flow {
            Flow::Beats(beat) if seat != GM => beat.places.beside(self.scene, seat),
            _ => self.scene.pcs.iter().filter(|pc| pc.id != seat).collect(),
        };
        let mut hearers: Vec<String> = others.iter().map(|pc| pc.name.to_owned()).collect();
        if seat != GM {
            hearers.push(GM_NAME.to_owned());
        }
        hearers
    }

    /// The companion of the PC `seat` that `name` names, by full or first name.
    fn companion(&self, seat: &str, name: &str) -> Result<&'static str, Refused> {
        let companions: Vec<&'static Pc> = match seat {
            GM => Vec::new(),
            _ => self.scene.pcs.iter().filter(|pc| pc.id != seat).collect(),
        };
        if companions.is_empty() {
            return Err(Refused(
                "Only a PC tells a companion something privately.".to_owned(),
            ));
        }
        let name = name.trim().to_lowercase();
        companions
            .iter()
            .find(|pc| {
                let full = pc.name.to_lowercase();
                full == name || full.split_whitespace().next() == Some(name.as_str())
            })
            .map(|pc| pc.id)
            .ok_or_else(|| {
                let names: Vec<String> = companions.iter().map(|pc| pc.name.to_owned()).collect();
                Refused(format!(
                    "Name one of your companions: {}.",
                    crate::render::either(&names)
                ))
            })
    }

    /// The seat whose response a prepared scene's open work waits for.
    fn worker(&self) -> Option<&'static str> {
        let floor = self.floor()?;
        let step = floor.step?;
        Some(match floor.phase {
            Phase::Decide { .. } => step.seat,
            Phase::Pose | Phase::Narrate { .. } => GM,
        })
    }

    /// Whether `seat` has had its say: it said a line while another seat held the floor,
    /// and nothing has given its line back since. If it has, what will.
    fn had_its_say(&self, seat: &str) -> Option<Again> {
        let holder = self.worker().filter(|holder| *holder != seat)?;
        self.floor()?
            .said
            .contains(seat)
            .then_some(if holder == GM {
                Again::GmActs
            } else {
                Again::PcSpeaksOrChooses
            })
    }

    /// `seat` said a line, which `audience` heard.
    fn spoke(&mut self, seat: &'static str, audience: &[String]) {
        let worker = self.worker();
        let Some(floor) = self.floor_mut() else {
            return;
        };
        match worker {
            // The deciding PC's line gives each seat that heard it one more. The GM's own
            // narration gives none: see the module's note on the floor.
            Some(holder) if holder == seat => {
                if matches!(floor.phase, Phase::Decide { .. }) {
                    floor
                        .said
                        .retain(|other| !audience.iter().any(|heard| heard == other));
                }
            }
            Some(_) => {
                floor.said.insert(seat);
            }
            None => {}
        }
    }

    /// Whether `seat` may make `choice` now, and if not, why.
    fn check(&self, seat: &str, choice: &Choice) -> Result<(), String> {
        let Some(floor) = self.floor() else {
            return Err(IN_BEATS.to_owned());
        };
        let Some(step) = floor.step.filter(|_| self.worker() == Some(seat)) else {
            return Err(format!("Nothing needs {}'s response now.", self.name(seat)));
        };
        let pc = self.name(step.seat);
        match (&floor.phase, &choice.act) {
            (Phase::Decide { .. }, Act::Option(option)) => {
                if *option == 0 || *option > step.options.len() {
                    return Err(format!(
                        "There is no option {option}. Choose from 1 to {}.",
                        step.options.len()
                    ));
                }
            }
            (Phase::Pose, Act::Pose(words)) | (Phase::Narrate { .. }, Act::Narrate(words)) => {
                if words.trim().is_empty() {
                    return Err("There were no words to say.".to_owned());
                }
            }
            (Phase::Decide { .. }, _) => {
                return Err("Answer with one of the numbered options.".to_owned());
            }
            (Phase::Pose, _) => return Err(format!("Pose the decision to {pc} first.")),
            (Phase::Narrate { .. }, _) => {
                return Err(format!("Narrate what follows {pc}'s choice first."));
            }
        }
        Ok(())
    }

    fn narration(&self, text: &str) -> Event {
        Event::said(None, self.everyone(), text.trim())
    }

    /// The GM's work the scene's authored words do while they stand in: from `step` and
    /// `phase` on, until a PC must decide or the scene ends.
    fn stand_in(
        &self,
        events: &mut Vec<Event>,
        mut step: Option<&'static Step>,
        mut phase: Phase,
    ) -> (Option<&'static Step>, Phase) {
        if !self.stands_in() {
            return (step, phase);
        }
        loop {
            match (step, &phase) {
                (Some(open), Phase::Pose) => {
                    if Some(open.id) == self.scene.first() {
                        events.push(self.narration(self.scene.framing));
                    }
                    return (step, Phase::Decide { question: None });
                }
                (Some(open), Phase::Narrate { option }) => {
                    let outcome = &open.options[*option];
                    events.push(self.narration(outcome.consequence));
                    step = outcome.next.and_then(|next| self.scene.step(next));
                    phase = Phase::Pose;
                }
                _ => return (step, phase),
            }
        }
    }

    /// Record `seat`'s `choice`, what follows it and the work it opens: the answer a
    /// retry gets.
    fn commit(&mut self, seat: &str, choice: &Choice) -> Result<String, String> {
        self.check(seat, choice)?;
        let floor = self.floor().expect("Checked");
        let step = floor.step.expect("Checked");
        let mut events = Vec::new();
        let (next, phase, answer) = match (&floor.phase, &choice.act) {
            (Phase::Decide { .. }, Act::Option(option)) => {
                let action = step.options[option - 1].action;
                events.push(self.narration(&format!("{} acts: {action}", self.name(seat))));
                (Some(step), Phase::Narrate { option: option - 1 }, None)
            }
            (Phase::Pose, Act::Pose(question)) => (
                Some(step),
                Phase::Decide {
                    question: Some(question.trim().to_owned()),
                },
                Some(format!("Posed to {}.", self.name(step.seat))),
            ),
            (Phase::Narrate { option }, Act::Narrate(words)) => {
                events.push(self.narration(words));
                let next = step.options[*option]
                    .next
                    .and_then(|next| self.scene.step(next));
                let heard = format!("Heard by {}.", crate::render::list(&self.hearers(GM)));
                (next, Phase::Pose, Some(heard))
            }
            _ => unreachable!("Checked"),
        };
        let (next, phase) = self.stand_in(&mut events, next, phase);
        let mut answer = answer.unwrap_or_else(|| {
            events
                .iter()
                .map(|event| event.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        });
        // The response that ends the scene tells its seat so, as every other seat's view
        // does.
        if next.is_none() {
            answer.push_str(&format!("\n{SCENE_ENDED}"));
        }
        self.record(seat, &choice.key, &answer, events, next, phase)
            .map_err(|error| format!("The table cannot record that now: {error}"))?;
        Ok(answer)
    }

    /// The scene's authored words do the GM's open work, if they stand in for it.
    fn stand_in_now(&mut self) -> Result<(), StoreError> {
        let Some(floor) = self.floor() else {
            return Ok(());
        };
        if !floor.stand_in || self.worker() != Some(GM) {
            return Ok(());
        }
        let (step, phase, revision) = (floor.step, floor.phase.clone(), floor.revision);
        let mut events = Vec::new();
        let (next, phase) = self.stand_in(&mut events, step, phase);
        let key = format!("stand-in/{revision}");
        self.record(GM, &key, "", events, next, phase)
    }

    /// Commit one change: its events, and the work it opens at the next revision.
    fn record(
        &mut self,
        seat: &str,
        key: &str,
        answer: &str,
        events: Vec<Event>,
        step: Option<&'static Step>,
        phase: Phase,
    ) -> Result<(), StoreError> {
        let revision = self.revision() + 1;
        self.store.commit(&Change {
            seat,
            key,
            answer,
            events,
            open: Some(Open {
                revision,
                step: step.map(|step| step.id.to_owned()),
                phase: phase.clone(),
            }),
            beat: None,
        })?;
        if let Some(floor) = self.floor_mut() {
            floor.revision = revision;
            floor.step = step;
            floor.phase = phase;
            // An act of the floor's holder: every seat has its line again.
            floor.said.clear();
        }
        Ok(())
    }

    /// Commit `next`, a change in free play that `seat` made with the request `key`.
    fn moves(&mut self, seat: &str, key: &str, next: Next) -> Result<(), StoreError> {
        self.store.commit(&Change {
            seat,
            key,
            answer: &next.answer,
            events: next.events,
            open: None,
            beat: Some(Moved {
                beat: &next.beat,
                says: next.says.iter().map(|(beat, said)| (*beat, said)).collect(),
                questions: next.questions.iter().collect(),
            }),
        })?;
        self.flow = Flow::Beats(next.beat);
        Ok(())
    }

    /// The party elects to stop: the scene ends with its open work unanswered.
    fn stop(&mut self, seat: &str, key: &str) -> Result<(), StoreError> {
        let events = vec![self.narration(STOPPED)];
        match &self.flow {
            Flow::Prepared(_) => self.record(seat, key, STOPPED, events, None, Phase::Pose),
            Flow::Beats(beat) => {
                let ended = Beat {
                    revision: beat.revision + 1,
                    stage: Stage::Ended,
                    ..beat.clone()
                };
                self.store.commit(&Change {
                    seat,
                    key,
                    answer: STOPPED,
                    events,
                    open: None,
                    beat: Some(Moved {
                        beat: &ended,
                        says: Vec::new(),
                        questions: Vec::new(),
                    }),
                })?;
                self.flow = Flow::Beats(ended);
                Ok(())
            }
        }
    }

    /// Every entry `seat` received, in order, as the PCs stood when each was told.
    fn received(&self, seat: &'static str) -> Result<Vec<Received>, StoreError> {
        let events = self.store.events()?;
        let reaches = |event: &Event| event.audience.iter().any(|member| member == seat);
        let tells = |list: &[Event]| list.iter().any(|it| it.kind.passage() && reaches(it));
        let mut places = Places::default();
        // What the seat's PC knew of who is where when something last reached them. A beat that
        // opens is held against it: so somebody who went in an outcome of which the PC was told
        // nothing is new to them as the next beat opens.
        let mut known = None;
        let mut received = Vec::new();
        for (index, event) in events.iter().enumerate() {
            let rest = &events[index + 1..];
            let mut opened = None;
            let mut unchanged = false;
            match event.kind {
                Kind::Opening => {
                    let list = opening(rest);
                    let as_it_opens = places.after(self.scene, list);
                    let now = as_it_opens.known_to(self.scene, seat);
                    unchanged = now.0.is_some() && known.as_ref() == Some(&now) && !tells(list);
                    known = Some(now);
                    opened = Some(as_it_opens);
                }
                Kind::Outcome => {
                    let told = |it: &&Event| it.resolves == event.resolves;
                    let list = &rest[..rest.iter().take_while(told).count()];
                    if tells(list) {
                        known = Some(places.after(self.scene, list).known_to(self.scene, seat));
                    }
                }
                _ => {}
            }
            let by_name = event.kind.passage() && event.place.is_none() && seat != GM;
            let noticed = if by_name && reaches(event) {
                places.noticed(self.scene, seat, &event.audience)
            } else {
                None
            };
            let missed_by = if seat == GM && event.kind == Kind::Attempt {
                places.missed_by(self.scene, event)
            } else {
                Vec::new()
            };
            places.follows(self.scene, event);
            if !reaches(event) {
                continue;
            }
            // Words are the one thing besides the GM's lists that shows who is there.
            if matches!(event.kind, Kind::Words | Kind::Whisper) {
                known = Some(places.known_to(self.scene, seat));
            }
            received.push(Received {
                event: event.clone(),
                noticed,
                missed_by,
                opened,
                unchanged: unchanged && seat != GM,
            });
        }
        Ok(received)
    }

    /// What `seat` may see now.
    fn view(&self, seat: &'static str) -> Result<View, StoreError> {
        let everyone = self.everyone();
        let checks = match self.flow {
            Flow::Beats(_) => self.store.checks()?,
            Flow::Prepared(_) => HashMap::new(),
        };
        // Who asked each question the seat saw asked, and which of those it was, for the
        // answers it sees: a question and its answer reach the same seats.
        let mut askers: HashMap<u64, (u64, String)> = HashMap::new();
        // What the seat was told of each attempt, by its beat and the PC whose it is.
        let mut attempts: HashMap<(Option<u64>, Option<String>), Declared> = HashMap::new();
        let mut history: Vec<Entry> = self
            .received(seat)?
            .into_iter()
            .map(|received| {
                let Received {
                    event,
                    noticed,
                    missed_by,
                    opened,
                    unchanged,
                } = received;
                let (noticed_with, not_noticed_by_all) = match noticed {
                    None => (None, false),
                    Some(Noticed::With(others)) => (Some(others), false),
                    Some(Noticed::NotByAll) => (None, true),
                };
                let called = |member: &str| {
                    if member == seat {
                        "you".to_owned()
                    } else {
                        self.name(member).to_owned()
                    }
                };
                // What everyone in a place received is private to nobody, whoever was
                // elsewhere; and only the GM is told whom a passage was for.
                let to_whoever_was_there = event.place.is_some()
                    || match event.kind {
                        Kind::Outcome => true,
                        kind => kind.passage() && seat != GM,
                    };
                let to = (!to_whoever_was_there
                    && everyone
                        .iter()
                        .any(|member| !event.audience.contains(member)))
                .then(|| {
                    // The GM hears every PC's private words as the table's referee, so
                    // they are named for the PC they were said to. What stays between a
                    // player and the GM is named for whichever of the two it went to.
                    let named: Vec<String> = event
                        .audience
                        .iter()
                        .filter(|member| Some(member.as_str()) != event.speaker.as_deref())
                        .filter(|member| {
                            let from_a_pc = event.speaker.is_some();
                            let names_the_gm = match event.kind {
                                kind if kind.between() => from_a_pc,
                                kind if kind.passage() => false,
                                _ => !from_a_pc,
                            };
                            names_the_gm || member.as_str() != GM
                        })
                        .map(|member| called(member))
                        .collect();
                    crate::render::list(&named)
                });
                // A whisper, and the mark of one, name the companion it is to, and who notices
                // somebody names them.
                let to = event.whispers_to.as_deref().map(called).or(to);
                let names = |seats: &[String]| -> Vec<String> {
                    seats.iter().map(|it| self.name(it).to_owned()).collect()
                };
                let (to, unnoticed_by) = match event.kind {
                    Kind::Notices => (Some(crate::render::list(&names(&event.others))), vec![]),
                    _ => (to, names(&event.others)),
                };
                let unheard = event.kind == Kind::Whisper
                    && seat == GM
                    && !event
                        .audience
                        .iter()
                        .any(|told| Some(told) == event.whispers_to.as_ref());
                let seen_by = match event.kind {
                    Kind::Whispering if seat == GM => {
                        let others = event.audience.iter().filter(|member| *member != GM);
                        others.map(|member| self.name(member).to_owned()).collect()
                    }
                    _ => Vec::new(),
                };
                let speaker = match event.kind {
                    Kind::Speech if event.npc.is_some() => event.npc.clone(),
                    _ => event
                        .speaker
                        .as_deref()
                        .map(|seat| self.name(seat).to_owned()),
                };
                let (question, asker) = match (event.kind, event.question, &speaker) {
                    (Kind::Question, Some(number), Some(speaker)) => {
                        let own = askers.len() as u64 + 1;
                        askers.insert(number, (own, speaker.clone()));
                        (Some(own), None)
                    }
                    (Kind::Answer, Some(number), _) => askers.get(&number).cloned().unzip(),
                    _ => (None, None),
                };
                let declared = (event.beat, event.speaker.clone());
                let hidden = match event.kind {
                    Kind::Hidden => {
                        let attempt = attempts.entry(declared.clone()).or_default();
                        attempt.hidden = Some(event.text.clone());
                        None
                    }
                    Kind::Withdrawal => attempts
                        .get(&declared)
                        .and_then(|attempt| attempt.hidden.clone()),
                    _ => None,
                };
                let saw_it_begin = match event.kind {
                    Kind::Attempt => {
                        attempts.entry(declared).or_default().visible =
                            Some((event.place.clone(), event.audience.clone()));
                        Vec::new()
                    }
                    Kind::Withdrawal if seat == GM => attempts
                        .get(&declared)
                        .and_then(|attempt| attempt.visible.as_ref())
                        .into_iter()
                        .flat_map(|(_, saw_it)| saw_it)
                        .filter(|member| !event.audience.contains(member))
                        .map(|member| self.name(member).to_owned())
                        .collect(),
                    _ => Vec::new(),
                };
                // A check's entry tells it as the GM called it, and a roll's with its dice.
                let called = event.beat.zip(event.resolves.clone());
                let check = match event.kind {
                    Kind::Check => {
                        called
                            .and_then(|called| checks.get(&called))
                            .map(|check| Check {
                                roll: None,
                                ..check.clone()
                            })
                    }
                    Kind::Roll => called.and_then(|called| checks.get(&called)).cloned(),
                    _ => None,
                };
                // What the GM tells in an outcome says whose attempt it follows to its player,
                // and to whoever saw it begin where it is told.
                let resolves = event.resolves.as_deref().filter(|by| {
                    let passage = event.kind.passage();
                    let there = || {
                        let attempt = attempts.get(&(event.beat, event.resolves.clone()));
                        attempt.and_then(|attempt| attempt.visible.as_ref())
                    };
                    !passage
                        || seat == GM
                        || seat == *by
                        || there().is_some_and(|(began, _)| {
                            Places::told_where_it_began(self.scene, began.as_deref(), &event)
                        })
                });
                let resolves = resolves.map(|seat| self.name(seat).to_owned());
                let (place, places) = match opened {
                    Some(opened) if seat == GM => (None, opened.each(self.scene)),
                    Some(opened) => (opened.of(seat).map(str::to_owned), Vec::new()),
                    None => (event.place.filter(|_| seat == GM), Vec::new()),
                };
                Entry {
                    speaker,
                    to,
                    text: event.text,
                    kind: event.kind,
                    beat: event.beat,
                    resolves,
                    asker,
                    question,
                    reply: event.reply,
                    check,
                    hidden,
                    saw_it_begin,
                    seen_by,
                    place,
                    unchanged,
                    places,
                    heard_from: event.heard_from,
                    noticed_with,
                    not_noticed_by_all,
                    unnoticed_by,
                    missed_by,
                    unheard,
                }
            })
            .collect();
        heads_what_follows(&mut history);
        let pending = match &self.flow {
            Flow::Prepared(floor) => self.decision(floor, seat),
            Flow::Beats(beat) => beat.pending(self.scene, seat).map(|revision| Decision {
                revision,
                question: self.work(beat, seat),
                options: Vec::new(),
            }),
        };
        Ok(View {
            scene: self.scene.title.to_owned(),
            pc: self.name(seat).to_owned(),
            gm: seat == GM,
            hearers: self.hearers(seat),
            history,
            pending,
            ended: self.ended(),
            knows: self.scene.secrets_of(seat).map(str::to_owned).collect(),
            had_its_say: self.had_its_say(seat),
            notes: if seat == GM { self.notes() } else { Vec::new() },
            briefing: self.scene.briefing(seat),
            beat: self.beat_view(seat),
            questions: self.questions(seat),
        })
    }

    /// The questions to the GM as `seat` may see them, in a scene of free play: a PC's
    /// count in the beat and its own that wait, or every question that waits, for the GM.
    fn questions(&self, seat: &str) -> Option<Questions> {
        let Flow::Beats(beat) = &self.flow else {
            return None;
        };
        let gm = seat == GM;
        Some(Questions {
            beat: beat.asks_in().filter(|_| !gm),
            asked: if gm { 0 } else { beat.asked_by(seat) },
            waiting: beat
                .waiting()
                .filter(|question| gm || question.seat == seat)
                .map(|question| Unanswered {
                    number: gm.then_some(question.number),
                    by: self.name(question.seat).to_owned(),
                    words: question.words.clone(),
                })
                .collect(),
        })
    }

    /// The prepared scene's open decision, when it is `seat`'s.
    fn decision(&self, floor: &Floor, seat: &str) -> Option<Decision> {
        let open = floor.step.filter(|_| self.worker() == Some(seat));
        open.map(|step| {
            let pc = self.name(step.seat);
            let (question, options) = match &floor.phase {
                Phase::Decide { question } => (
                    question.clone().unwrap_or_else(|| step.question.to_owned()),
                    step.options
                        .iter()
                        .map(|option| option.action.to_owned())
                        .collect(),
                ),
                Phase::Pose => (format!("Pose the decision to {pc}."), Vec::new()),
                Phase::Narrate { .. } => {
                    (format!("Narrate what follows {pc}'s choice."), Vec::new())
                }
            };
            Decision {
                revision: floor.revision,
                question,
                options,
            }
        })
    }

    /// The beat as `seat` may see it, in a scene of free play.
    fn beat_view(&self, seat: &str) -> Option<BeatView> {
        match &self.flow {
            Flow::Beats(beat) => Some(beat.shown_to(self.scene, seat)),
            Flow::Prepared(_) => None,
        }
    }

    /// What `seat` must do now in free play, in words. The GM answers each question that
    /// waits before anything else.
    fn work(&self, beat: &Beat, seat: &str) -> String {
        if let Some(question) = beat.waiting().next().filter(|_| seat == GM) {
            return format!(
                "Answer question {} from {}: {}",
                question.number,
                self.name(question.seat),
                question.words
            );
        }
        let attempt = |said: &Said| {
            let attempt = said.attempt.as_ref();
            attempt.map(Attempt::in_words).unwrap_or_default()
        };
        match beat.stage {
            Stage::Open => format!(
                "Your say in beat {}: your words, if any, then an attempt or a pass.",
                beat.number
            ),
            Stage::Opening => format!("Open beat {}.", beat.number),
            Stage::Resolving => match beat.in_hand() {
                Some(said) => match (said.awaits(), &said.clarification, &said.check) {
                    (Some(Awaited::Clarification), Some(clarification), _) => format!(
                        "Answer the GM about your attempt in beat {}, or withdraw it. The GM \
                         asks: {}",
                        beat.number, clarification.asked
                    ),
                    (Some(Awaited::Check), _, Some(check)) => format!(
                        "Roll the dice for your attempt in beat {}, or withdraw it. The GM calls \
                         a check: {}. At risk: {}",
                        beat.number,
                        check.stakes(),
                        check.risk
                    ),
                    (None, _, Some(check)) if check.roll.is_some() => format!(
                        "Resolve {}'s attempt in beat {} from its roll. It rolled {}. The \
                         attempt: {}",
                        self.name(said.seat),
                        beat.number,
                        check.outcome(),
                        attempt(said)
                    ),
                    _ => format!(
                        "Resolve {}'s attempt in beat {}: {}",
                        self.name(said.seat),
                        beat.number,
                        attempt(said)
                    ),
                },
                None => format!("Open beat {}.", beat.number + 1),
            },
            Stage::Ended => String::new(),
        }
    }

    /// A section of `seat`'s own dossier, or the titles of its sections when `section` is
    /// `None`.
    fn dossier(&self, seat: &str, section: Option<&str>) -> Result<String, Refused> {
        if seat == GM {
            return Err(Refused("The GM has no dossier at this table.".to_owned()));
        }
        let name = self.name(seat);
        let Some(dossier) = self.scene.dossier(seat) else {
            return Ok(format!("Nothing more is written about {name}."));
        };
        let titles: Vec<String> = dossier
            .titles()
            .iter()
            .map(|title| format!("  - {title}"))
            .collect();
        let titles = titles.join("\n");
        let Some(section) = section.map(str::trim).filter(|section| !section.is_empty()) else {
            return Ok(format!("The sections of {name}'s dossier:\n{titles}"));
        };
        let parts = dossier.read(section);
        if parts.is_empty() {
            return Err(Refused(format!(
                "{name}'s dossier has no section by that name. Its sections:\n{titles}"
            )));
        }
        let texts: Vec<String> = parts
            .iter()
            .map(|part| crate::render::dossier_part(name, part))
            .collect();
        Ok(texts.join("\n\n"))
    }

    /// The GM's preparation for the work in hand: in free play, the whole of it.
    fn notes(&self) -> Vec<String> {
        let Some(floor) = self.floor() else {
            let situation = format!("The situation: {}", self.scene.framing);
            let preparation = self
                .scene
                .preparation()
                .iter()
                .map(|note| (*note).to_owned());
            return std::iter::once(situation)
                .chain(preparation)
                .chain(self.scene.told_of_senses())
                .collect();
        };
        let Some(step) = floor.step else {
            return Vec::new();
        };
        let pc = self.name(step.seat);
        let mut notes = Vec::new();
        match &floor.phase {
            Phase::Pose => {
                if Some(step.id) == self.scene.first() {
                    notes.push(format!("The situation: {}", self.scene.framing));
                }
                notes.push(format!("A question for {pc}: {}", step.question));
                for (number, option) in step.options.iter().enumerate() {
                    notes.push(format!("{pc}'s option {}: {}", number + 1, option.action));
                }
            }
            Phase::Decide { .. } => {
                notes.push(format!("{pc} is deciding."));
            }
            Phase::Narrate { option } => {
                let outcome = &step.options[*option];
                notes.push(format!("{pc} chose: {}", outcome.action));
                notes.push(format!("What follows: {}", outcome.consequence));
                notes.push(match outcome.next.and_then(|next| self.scene.step(next)) {
                    Some(next) => format!("Then {} decides again.", self.name(next.seat)),
                    None => "Then the scene ends.".to_owned(),
                });
            }
        }
        notes
    }
}

impl Game for Play {
    type Seat = &'static str;
    type Choice = Choice;

    fn revision(&self) -> u64 {
        Play::revision(self)
    }

    /// Nothing at this table is in motion between requests: a response applies at once.
    fn settled(&self) -> bool {
        true
    }

    fn check(&self, seat: &&'static str, choice: &Choice) -> Result<(), String> {
        Play::check(self, seat, choice)
    }

    fn commit(&mut self, seat: &&'static str, choice: &Choice) -> Result<(), String> {
        Play::commit(self, seat, choice).map(|_| ())
    }
}

/// A request line from a seat's tools.
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Join {
        credential: String,
        session: Option<String>,
        /// How much of its seat's history the session was shown before the table started
        /// again, when it joins again.
        #[serde(default)]
        shown: Option<usize>,
    },
    Context {
        identity: String,
    },
    Dossier {
        identity: String,
        #[serde(default)]
        section: Option<String>,
    },
    Wait {
        identity: String,
    },
    /// The owner's window asks to be told of every change to its seat's view.
    Follow {
        identity: String,
    },
    Leave {
        identity: String,
    },
    Speak {
        identity: String,
        key: String,
        heard: usize,
        words: String,
    },
    Confide {
        identity: String,
        key: String,
        heard: usize,
        to: String,
        words: String,
    },
    Choose {
        identity: String,
        key: String,
        decision: u64,
        option: usize,
    },
    Pose {
        identity: String,
        key: String,
        decision: u64,
        question: String,
    },
    Outcome {
        identity: String,
        key: String,
        decision: u64,
        words: String,
    },
    Say {
        identity: String,
        key: String,
        beat: u64,
        #[serde(default)]
        words: Option<String>,
        #[serde(default)]
        to: Option<String>,
        #[serde(default)]
        attempt: Option<String>,
        #[serde(default)]
        hidden: Option<String>,
        #[serde(default)]
        pass: bool,
    },
    OpenBeat {
        identity: String,
        key: String,
        beat: u64,
        parts: Vec<Part>,
    },
    Resolve {
        identity: String,
        key: String,
        beat: u64,
        pc: String,
        parts: Vec<Part>,
    },
    Ask {
        identity: String,
        key: String,
        beat: u64,
        words: String,
    },
    AnswerQuestion {
        identity: String,
        key: String,
        question: u64,
        kind: Reply,
        words: String,
    },
    AskAboutAttempt {
        identity: String,
        key: String,
        beat: u64,
        pc: String,
        words: String,
    },
    AnswerGm {
        identity: String,
        key: String,
        beat: u64,
        words: String,
    },
    WithdrawAttempt {
        identity: String,
        key: String,
        beat: u64,
    },
    CallCheck {
        identity: String,
        key: String,
        beat: u64,
        pc: String,
        #[serde(default)]
        difficulty: Option<String>,
        #[serde(default)]
        risk: Option<String>,
    },
    RollDice {
        identity: String,
        key: String,
        beat: u64,
    },
    /// The owner, in the window, ends the scene for the party, as the console's `/stop`
    /// does. It is the owner's window's alone: no seat's tools send it, and the table
    /// refuses it from every session.
    EndScene {
        identity: String,
        key: String,
    },
    /// The owner, in a sitting's window, asks for the missing seat its view names `seat`
    /// to be brought back. It is the owner's window's alone, as `EndScene` is.
    BringBack {
        identity: String,
        seat: String,
    },
}

impl Request {
    /// The session a request comes from, once it has joined.
    fn identity(&self) -> Option<&str> {
        match self {
            Self::Join { .. } => None,
            Self::Context { identity }
            | Self::Dossier { identity, .. }
            | Self::Wait { identity }
            | Self::Follow { identity }
            | Self::Leave { identity }
            | Self::Speak { identity, .. }
            | Self::Confide { identity, .. }
            | Self::Choose { identity, .. }
            | Self::Pose { identity, .. }
            | Self::Outcome { identity, .. }
            | Self::Say { identity, .. }
            | Self::OpenBeat { identity, .. }
            | Self::Resolve { identity, .. }
            | Self::Ask { identity, .. }
            | Self::AnswerQuestion { identity, .. } => Some(identity),
            Self::AskAboutAttempt { identity, .. }
            | Self::AnswerGm { identity, .. }
            | Self::WithdrawAttempt { identity, .. }
            | Self::CallCheck { identity, .. }
            | Self::RollDice { identity, .. }
            | Self::EndScene { identity, .. }
            | Self::BringBack { identity, .. } => Some(identity),
        }
    }

    /// The request, as the owner's diagnostics name it, once its session has joined.
    fn op(&self) -> Option<Op> {
        Some(match self {
            // Only the owner's window follows and ends the scene, and the owner's
            // diagnostics are of the seats.
            Self::Join { .. }
            | Self::Follow { .. }
            | Self::EndScene { .. }
            | Self::BringBack { .. } => return None,
            Self::Context { .. } => Op::Context,
            Self::Dossier { .. } => Op::Dossier,
            Self::Wait { .. } => Op::Wait,
            Self::Leave { .. } => Op::Leave,
            Self::Speak { .. } => Op::Speak,
            Self::Confide { .. } => Op::Confide,
            Self::Choose { .. } => Op::Choose,
            Self::Pose { .. } => Op::Pose,
            Self::Outcome { .. } => Op::Outcome,
            Self::Say { .. } => Op::Say,
            Self::OpenBeat { .. } => Op::OpenBeat,
            Self::Resolve { .. } => Op::Resolve,
            Self::Ask { .. } => Op::Ask,
            Self::AnswerQuestion { .. } => Op::AnswerQuestion,
            Self::AskAboutAttempt { .. } => Op::AskAboutAttempt,
            Self::AnswerGm { .. } => Op::AnswerGm,
            Self::WithdrawAttempt { .. } => Op::WithdrawAttempt,
            Self::CallCheck { .. } => Op::CallCheck,
            Self::RollDice { .. } => Op::RollDice,
        })
    }
}

/// The seats' runtime holders, and the waits their sessions hold.
type Holders = Seats<&'static str, Choice, Box<dyn Answer>>;

pub struct Table {
    play: Play,
    seats: Holders,
    /// How much of its seat's history each session has been shown.
    shown: HashMap<String, usize>,
    /// The seat the owner plays at the console.
    console: Option<&'static str>,
    /// The client chosen for each handed-over seat.
    clients: HashMap<&'static str, Option<Client>>,
    /// The control each session that joined this running table was granted. A session's
    /// authority is its control while that is still its seat's current one.
    granted: Vec<(String, Control)>,
    clock: Clock,
    /// The owner's diagnostics of the seats' waits and calls.
    log: Log,
    /// Sessions that stopped listening since the owner was last told.
    lapses: Vec<(&'static str, Lapse)>,
    /// In free play, the number of the open work each seat last owed while its session
    /// waited, which the owner is shown when they ask who holds the beat.
    waited_owing: HashMap<&'static str, u64>,
    /// The owner's window for the seat they play: [`window`].
    windows: window::Windows,
    /// The sessions whose waits were answered with the end of the scene.
    told_the_end: HashSet<String>,
    /// The sessions whose clients stopped waiting and have not called since.
    stopped_waiting: HashSet<String>,
}

impl Table {
    /// Open the table stored at `path`, starting the original scene when it is new.
    /// Nothing happens at it until the owner sits or a seat's session asks.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self::open_with_clock(path, Clock::system())
    }

    /// Open the table stored at `path`, telling the time by `clock`.
    pub fn open_with_clock(path: &Path, clock: Clock) -> Result<Self, StoreError> {
        Self::open_scene(path, &ORIGINAL, clock)
    }

    /// Open the table stored at `path` for `scene`, starting it when the store is new. A
    /// store that holds another scene is refused. A program that changes the store claims
    /// the table's socket first, with `Running::open`, so that a table already running on
    /// the store keeps it and the program stops before touching the store.
    pub fn open_scene(
        path: &Path,
        scene: &'static Scene,
        clock: Clock,
    ) -> Result<Self, StoreError> {
        let store = Store::open(path, scene)?;
        let flow = if scene.free() {
            Flow::Beats(store.beat()?)
        } else {
            let open = store.open_work()?;
            let step = match open.step {
                Some(id) => Some(scene.step(&id).ok_or_else(|| {
                    StoreError(format!("the store's open step {id} is not in the scene"))
                })?),
                None => None,
            };
            Flow::Prepared(Floor {
                revision: open.revision,
                step,
                phase: open.phase,
                stand_in: false,
                said: HashSet::new(),
            })
        };
        let mut seats = Holders::new(std::iter::once(GM).chain(scene.pcs.iter().map(|pc| pc.id)));
        let mut clients = HashMap::new();
        let mut play = Play {
            scene,
            store,
            flow,
            dice: Dice::system(),
        };
        for handed in play.store.handed_over()? {
            seats.hand_over(&handed.seat);
            clients.insert(handed.seat, handed.client);
        }
        play.stand_in_for_gm(seats.holder(&GM) == Holder::Human);
        Ok(Self {
            play,
            seats,
            shown: HashMap::new(),
            console: None,
            clients,
            granted: Vec::new(),
            clock,
            log: Log::default(),
            lapses: Vec::new(),
            waited_owing: HashMap::new(),
            windows: window::Windows::default(),
            told_the_end: HashSet::new(),
            stopped_waiting: HashSet::new(),
        })
    }

    /// The same table, rolling the stand-in check's dice from `dice`: named seeds, which
    /// only the repository's tests give, as they give a manual clock.
    pub fn with_dice(mut self, dice: Dice) -> Self {
        self.play.dice = dice;
        self
    }

    /// The owner sits at the console as `seat`, one that is still theirs. While the owner
    /// is not the GM and nobody holds the GM's seat, the scene's words stand in for it.
    pub fn sit(&mut self, seat: &str) {
        self.console = self.owners(seat).ok();
        self.sat_at_the_console();
        self.tend();
    }

    /// The owner hands `seat` over: a new controller epoch begins, and its credential is
    /// what an agent session presents to claim the seat.
    pub fn hand_over(&mut self, seat: &str) -> Result<String, Refused> {
        self.hand_over_to(seat, None)
    }

    /// Hand `seat` over to be played by `client`. A seat already handed over gets a new
    /// controller: the outgoing one's credential and session no longer hold it, and its
    /// open work and recorded consequences stay with the seat.
    pub fn hand_over_to(&mut self, seat: &str, client: Option<Client>) -> Result<String, Refused> {
        let seat = self.play.seat(seat).ok_or_else(|| no_seat(seat))?;
        let credential = crate::key::fresh(32);
        self.play
            .store
            .hand_over(seat, &credential, client)
            .map_err(unavailable)?;
        self.handed_over_from_the_window(seat);
        // The registry frees the seat for the incoming session to claim.
        self.release(seat);
        self.seats.hand_over(&seat);
        self.clients.insert(seat, client);
        if self.console == Some(seat) {
            self.console = None;
        }
        self.play.stand_in_for_gm(self.stand_in());
        Ok(credential)
    }

    /// The owner takes back `seat`, which they handed over: a new controller epoch begins,
    /// the owner's. The outgoing session no longer holds the seat, and its credential
    /// claims nothing. The seat's open work and recorded consequences stay with it.
    pub fn take_back(&mut self, seat: &str) -> Result<(), Refused> {
        let seat = self.play.seat(seat).ok_or_else(|| no_seat(seat))?;
        if self.seats.holder(&seat) == Holder::Human {
            return Err(Refused(format!(
                "{} is not handed over.",
                capitalized(self.play.name(seat))
            )));
        }
        self.play.store.take_back(seat).map_err(unavailable)?;
        self.release(seat);
        self.clients.remove(seat);
        self.play.stand_in_for_gm(self.stand_in());
        Ok(())
    }

    /// The shared registry ends the session that holds `seat`, if one does, and the seat
    /// is the owner's there until it is handed over again. A wait the session held is
    /// refused, in words that name nobody.
    fn release(&mut self, seat: &'static str) {
        if let Some(ended) = self.seats.take_back(&seat, SUPERSEDED)
            && let Some(wait) = ended.wait
        {
            wait.send(refused(SUPERSEDED).to_string());
        }
    }

    /// The seats the owner has handed over, each with the credential of its current
    /// controller epoch: what an agent session's bridge is launched with.
    pub fn handed_over(&self) -> Result<Vec<HandedOver>, Refused> {
        self.play.store.handed_over().map_err(unavailable)
    }

    /// Who controls each seat: for the owner's diagnostics, never for a seat.
    pub fn controls(&self) -> Vec<SeatControl> {
        let now = self.clock.now();
        std::iter::once(GM)
            .chain(self.play.scene.pcs.iter().map(|pc| pc.id))
            .map(|seat| {
                let client = self.clients.get(seat).copied().flatten();
                let controller = match self.seats.holder(&seat) {
                    Holder::Human if self.in_window() == Some(seat) => Controller::Window,
                    Holder::Human if self.console == Some(seat) => Controller::Console,
                    Holder::Human if seat == GM && self.play.stands_in() => Controller::StandIn,
                    Holder::Human => Controller::Owner,
                    Holder::Unclaimed => Controller::Unclaimed { client },
                    Holder::Session(identity) => Controller::Session {
                        client,
                        waiting: self.seats.waits(&identity),
                        for_its_answer: self.play.asks_before_its_say(seat),
                        waited_owing: self
                            .waited_owing
                            .get(seat)
                            .is_some_and(|owed| self.pending_revision(seat) == Some(*owed)),
                        silent_seconds: self
                            .seats
                            .silence(&seat, self.pending_revision(seat), now)
                            .map(|silence| silence.as_secs()),
                    },
                };
                SeatControl {
                    seat,
                    pc: self.play.name(seat),
                    controller,
                }
            })
            .collect()
    }

    /// The scene's PCs the owner holds, none of them handed over, in the party's order.
    pub fn owners_pcs(&self) -> Vec<&'static str> {
        self.controls()
            .into_iter()
            .filter(|control| control.seat != GM)
            .filter(|control| {
                matches!(
                    control.controller,
                    Controller::Window | Controller::Console | Controller::Owner
                )
            })
            .map(|control| control.seat)
            .collect()
    }

    fn pending_revision(&self, seat: &str) -> Option<u64> {
        self.play.pending(seat)
    }

    /// Whether the scene's authored words are to play the GM: nobody holds its seat, and
    /// the scene has words for it.
    fn stand_in(&self) -> bool {
        self.seats.holder(&GM) == Holder::Human && self.console != Some(GM) && !self.play.in_beats()
    }

    /// The seat `seat`, while it is still the owner's.
    fn owners(&self, seat: &str) -> Result<&'static str, Refused> {
        let found = self.play.seat(seat).ok_or_else(|| no_seat(seat))?;
        if found == GM && self.play.in_beats() {
            return Err(Refused(NO_GM_HERE.to_owned()));
        }
        match self.seats.holder(&found) {
            Holder::Human => Ok(found),
            _ => Err(Refused(format!(
                "{} is handed over.",
                capitalized(self.play.name(found))
            ))),
        }
    }

    /// Bring the table up to date: let the scene's words do any GM work they stand in for,
    /// end the waits of sessions that have gone, and answer every wait that something has
    /// reached.
    pub fn tend(&mut self) {
        let now = self.clock.now();
        let stand_in = self.stand_in();
        self.play.stand_in_for_gm(stand_in);
        if stand_in && self.play.worker() == Some(GM) {
            self.log.cause(Cause::of(GM, "stand-in", None));
        }
        // A store that cannot be written leaves the work open, for the next request.
        let _ = self.play.stand_in_now();
        // Every change comes here before anything is answered, so the owner's diagnostics know
        // where the beat stands when a seat is answered, which no player's answer shows.
        if let Flow::Beats(beat) = &self.play.flow {
            self.log.stands(beat.last, beat.owed(self.play.scene));
        }
        let mut views = HashMap::new();
        let frame = self.seats.frame(
            |reply| reply.hung_up(),
            |identity, &seat| {
                let Ok(view) = self.play.view(seat) else {
                    return Vec::new();
                };
                let shown = self.shown.get(identity).copied().unwrap_or(0);
                let mut events = Vec::new();
                // A seat that has had its say is not woken by other seats' words; the
                // owner's diagnostics count what reached its wait without waking it. In
                // free play, nothing others say wakes a seat: only its own work, the
                // answer to its own question, and the end of the scene.
                let unseen = view.history.len().saturating_sub(shown);
                if unseen > 0 && view.had_its_say.is_some() {
                    self.log.withheld(identity, unseen);
                } else if (unseen > 0 && (view.beat.is_none() || view.ended))
                    || answered(&view, shown)
                {
                    events.push(Told::News(()));
                }
                if let Some(pending) = &view.pending {
                    events.push(Told::Decision(pending.revision));
                }
                views.insert(identity.to_owned(), (view, shown));
                events
            },
            now,
        );
        for (identity, seat) in frame.hung_up {
            self.stopped_waiting.insert(identity);
            self.lapses.push((seat, Lapse::StoppedWaiting));
        }
        for woken in frame.answers {
            if let Some((view, shown)) = views.remove(&woken.identity) {
                woken
                    .reply
                    .send(self.woken(&woken.identity, view, shown).to_string());
            }
        }
        self.tell_window();
    }

    /// The answer to a wait: what is new to the session since it last looked, and its
    /// seat as it stands.
    fn woken(&mut self, identity: &str, view: View, shown: usize) -> serde_json::Value {
        if view.ended {
            self.told_the_end.insert(identity.to_owned());
        }
        let new = view.history[shown.min(view.history.len())..].to_vec();
        let shown = self.shows(identity, view.history.len());
        json!({"status": "woken", "new": new, "view": view, "shown": shown})
    }

    /// The session `identity` has been shown the first `shown` entries of its seat's
    /// history: the count, which its answer carries. A bridge that must join the table again
    /// after it starts again says how much its session had been shown, so that what the
    /// session saw before wakes no wait of its after.
    fn shows(&mut self, identity: &str, shown: usize) -> usize {
        self.shown.insert(identity.to_owned(), shown);
        shown
    }

    /// Answer one request line from a seat's tools. A wait's answer is held until
    /// something reaches its seat; every other request is answered at once.
    pub fn receive(&mut self, line: &str, reply: impl Answer + 'static) {
        let reply: Box<dyn Answer> = Box::new(reply);
        self.tend();
        let Ok(request) = serde_json::from_str::<Request>(line) else {
            reply.send(refused("The table did not understand that request.").to_string());
            return;
        };
        let seat = match request.identity() {
            // The owner's window plays the seat the console plays, as the owner; one that no
            // longer plays it is told why, whatever it asks, and one yet to be told that the
            // sitting stopped may only read, follow and leave.
            Some(identity) if self.windows.knows(identity) => {
                match self.window_seat(identity, &request) {
                    Ok(seat) => Some(seat),
                    Err(reason) => return reply.send(refused(&reason).to_string()),
                }
            }
            Some(identity) => {
                if self.grant(identity).is_none() {
                    // Sessions are the running table's alone: after a restart it knows none,
                    // and the bridge joins again with its seat's credential.
                    reply.send(json!({"status": "unseated", "reason": UNSEATED}).to_string());
                    return;
                }
                // A session heard from again is at the table again.
                self.stopped_waiting.remove(identity);
                match self.seats.hear(identity, self.clock.now()) {
                    Heard::Seated(&seat) => Some(seat),
                    Heard::Ended(_) | Heard::Unknown => None,
                }
            }
            None => None,
        };
        let reply = match (request.identity(), request.op()) {
            (Some(identity), Some(op)) => self.noting(identity, op, reply),
            _ => reply,
        };
        match request {
            Request::Wait { identity } if self.windows.holds(&identity) => {
                Self::window_waits(reply)
            }
            Request::Wait { identity } => self.wait(&identity, reply),
            Request::Follow { identity } => self.follow(&identity, reply),
            request => {
                let acting = request.identity().map(str::to_owned);
                let before = acting
                    .as_deref()
                    .zip(seat)
                    .and_then(|(identity, seat)| self.seen(identity, seat));
                let says = matches!(request, Request::Say { .. });
                let heard = seat
                    .and_then(|seat| self.play.view(seat).ok())
                    .map_or(0, |view| view.history.len());
                let mut answer = self.answer(request, seat);
                if let (Some(identity), Some(seat)) = (&acting, seat)
                    && answer["status"] == "accepted"
                    && let Ok(view) = self.play.view(seat)
                {
                    // A say's answer carries what its seat had not seen before it: the
                    // say is accepted whatever arrived since the seat last looked.
                    if says {
                        let shown = self.shown.get(identity).copied().unwrap_or(0);
                        let new = &view.history[shown.min(heard)..heard.min(view.history.len())];
                        answer["new"] = json!(new);
                        answer["shown"] = json!(self.shows(identity, view.history.len()));
                    }
                    // What a session's own request did, its answer told it: no news to it.
                    // Nothing in it answers the session's question, so a bridge that has not
                    // heard of it wakes for none of it after the table starts again.
                    if before == Some(true) {
                        self.shows(identity, view.history.len());
                    }
                }
                reply.send(answer.to_string());
            }
        }
        self.tend();
        self.log.received();
    }

    /// The seats whose sessions stopped listening since this was last asked, and how.
    pub fn lapses(&mut self) -> Vec<(&'static str, Lapse)> {
        std::mem::take(&mut self.lapses)
    }

    /// The table closes: every session's held wait is answered so. The seats stay handed
    /// over, and their open work stays open.
    pub fn close(&mut self) {
        self.end_sessions();
        self.end_window(Some(json!({"status": "closed", "reason": CLOSED})));
    }

    /// The sitting stopped, as it does when a seat's inspection fails: every session ends
    /// and its held wait is answered as when the table closes, so no seat learns why. The
    /// owner's window alone is told that the sitting has stopped, and it reads on: nothing
    /// more reaches it. One that has not joined yet, or is between two requests, may still
    /// read the scene, and is told so then. The seats stay handed over, and their open work
    /// stays open.
    pub fn stop_sitting(&mut self) {
        self.end_sessions();
        self.stop_window();
    }

    /// End every session, answering its held wait as when the table closes.
    fn end_sessions(&mut self) {
        for ended in self.seats.close(CLOSED) {
            if let Some(wait) = ended.wait {
                wait.send(json!({"status": "closed", "reason": CLOSED}).to_string());
            }
        }
    }

    /// Keep the owner's diagnostics of the seats' waits and calls at `path`.
    pub fn record_waits(&mut self, path: &Path) -> Result<(), String> {
        self.log = Log::open(path)?;
        Ok(())
    }

    /// `reply` to the request `op` from the session `identity`, noted in the owner's
    /// diagnostics with what its seat had in hand as it arrived.
    fn noting(&self, identity: &str, op: Op, reply: Box<dyn Answer>) -> Box<dyn Answer> {
        let Some(control) = self.grant(identity).filter(|_| self.log.keeping()) else {
            return reply;
        };
        let seat = control.seat;
        let shown = self.shown.get(identity).copied();
        let heard = self.play.view(seat).map_or(0, |view| view.history.len());
        self.log.cause(Cause::of(seat, "session", Some(op)));
        let asked = Asked {
            seat,
            client: control.client,
            epoch: control.epoch,
            identity: identity.to_owned(),
            op,
            looked: shown.is_some(),
            owed: self.play.pending(seat).is_some(),
            for_its_answer: op == Op::Wait && self.play.asks_before_its_say(seat),
            unseen: heard.saturating_sub(shown.unwrap_or(0)),
            ended: self.play.ended(),
        };
        self.log.note(asked, reply, &self.clock)
    }

    /// Whether the session `identity` has been shown everything its seat has seen.
    fn seen(&self, identity: &str, seat: &'static str) -> Option<bool> {
        let view = self.play.view(seat).ok()?;
        Some(self.shown.get(identity).copied().unwrap_or(0) >= view.history.len())
    }

    fn answer(&mut self, request: Request, seat: Option<&'static str>) -> serde_json::Value {
        // A request from the owner's window is the owner's.
        let session = self.windows.callers();
        match request {
            Request::Join {
                credential,
                session,
                shown,
            } => self.join(&credential, session.as_deref(), shown),
            Request::Context { identity } => match self.view(session(&identity)) {
                Ok(view) => {
                    self.window_read(&identity, &view);
                    let shown = self.shows(&identity, view.history.len());
                    let _ = self.seats.read(
                        &identity,
                        view.pending.as_ref().map(|pending| pending.revision),
                    );
                    json!({"status": "context", "view": view, "shown": shown})
                }
                Err(Refused(reason)) => refused(&reason),
            },
            Request::Dossier { identity, section } => {
                match self.dossier(session(&identity), section.as_deref()) {
                    Ok(text) => json!({"status": "dossier", "text": text}),
                    Err(Refused(reason)) => refused(&reason),
                }
            }
            Request::Wait { .. } | Request::Follow { .. } => unreachable!("A wait is held"),
            Request::Leave { identity } if self.windows.holds(&identity) => self.window_leaves(),
            Request::Leave { identity } => {
                if let Some(seat) = seat {
                    // In free play the seats' windows are closed once the scene has ended,
                    // so a client that ends then does what is expected of it, and the owner
                    // is told so plainly. Before the end, or in a prepared scene, the owner
                    // is told how to bring the seat's session back.
                    let lapse = if self.play.in_beats() && self.play.ended() {
                        Lapse::EndedAfterTheScene
                    } else {
                        Lapse::Ended
                    };
                    self.lapses.push((seat, lapse));
                }
                if let Some(ended) = self.seats.leave(&identity)
                    && let Some(wait) = ended.wait
                {
                    wait.send(refused(LEFT).to_string());
                }
                self.shown.remove(&identity);
                self.granted.retain(|(granted, _)| *granted != identity);
                json!({"status": "left"})
            }
            Request::Speak {
                identity,
                key,
                heard,
                words,
            } => accepted(self.speak(session(&identity), &key, heard, &words)),
            Request::Confide {
                identity,
                key,
                heard,
                to,
                words,
            } => accepted(self.confide(session(&identity), &key, heard, &to, &words)),
            Request::Choose {
                identity,
                key,
                decision,
                option,
            } => accepted(self.choose(session(&identity), &key, decision, option)),
            Request::Pose {
                identity,
                key,
                decision,
                question,
            } => accepted(self.pose(session(&identity), &key, decision, &question)),
            Request::Outcome {
                identity,
                key,
                decision,
                words,
            } => accepted(self.narrate_outcome(session(&identity), &key, decision, &words)),
            Request::Say {
                identity,
                key,
                beat,
                words,
                to,
                attempt,
                hidden,
                pass,
            } => {
                let say = Say {
                    words,
                    to,
                    attempt,
                    hidden,
                    pass,
                };
                accepted(self.have_say(session(&identity), &key, beat, &say))
            }
            Request::OpenBeat {
                identity,
                key,
                beat,
                parts,
            } => accepted(self.open_beat(session(&identity), &key, beat, &parts)),
            Request::Resolve {
                identity,
                key,
                beat,
                pc,
                parts,
            } => accepted(self.resolve(session(&identity), &key, beat, &pc, &parts)),
            Request::Ask {
                identity,
                key,
                beat,
                words,
            } => accepted(self.ask_gm(session(&identity), &key, beat, &words)),
            Request::AnswerQuestion {
                identity,
                key,
                question,
                kind,
                words,
            } => accepted(self.answer_question(session(&identity), &key, question, kind, &words)),
            Request::AskAboutAttempt {
                identity,
                key,
                beat,
                pc,
                words,
            } => accepted(self.ask_about_attempt(session(&identity), &key, beat, &pc, &words)),
            Request::AnswerGm {
                identity,
                key,
                beat,
                words,
            } => accepted(self.answer_gm(session(&identity), &key, beat, &words)),
            Request::WithdrawAttempt {
                identity,
                key,
                beat,
            } => accepted(self.withdraw_attempt(session(&identity), &key, beat)),
            Request::CallCheck {
                identity,
                key,
                beat,
                pc,
                difficulty,
                risk,
            } => accepted(self.call_check(
                session(&identity),
                &key,
                beat,
                &pc,
                difficulty.as_deref(),
                risk.as_deref(),
            )),
            Request::RollDice {
                identity,
                key,
                beat,
            } => accepted(self.roll_dice(session(&identity), &key, beat)),
            Request::EndScene { identity, key } => match session(&identity) {
                caller @ Caller::Window { .. } => accepted(self.stop(caller, &key)),
                _ => refused(NOT_A_SEATS),
            },
            Request::BringBack { identity, seat } => match session(&identity) {
                Caller::Window { .. } => accepted(self.bring_back(&seat)),
                _ => refused(NOT_A_SEATS),
            },
        }
    }

    /// Hold the wait of the session `identity` until something reaches its seat. One
    /// that something has reached already is answered at once.
    fn wait(&mut self, identity: &str, reply: Box<dyn Answer>) {
        let seat = match self.seat_of(session(identity)) {
            Ok(seat) => seat,
            Err(Refused(reason)) => return reply.send(refused(&reason).to_string()),
        };
        let view = match self.play.view(seat) {
            Ok(view) => view,
            Err(error) => return reply.send(refused(&unavailable(error).0).to_string()),
        };
        let shown = self.shown.get(identity).copied().unwrap_or(0);
        // What reached a seat that has had its say waits until it may answer. In free
        // play, what others say waits for the seat's own work, or for the end.
        let news = (view.history.len() > shown
            && view.had_its_say.is_none()
            && (view.beat.is_none() || view.ended))
            || answered(&view, shown);
        if view.ended && !news {
            self.told_the_end.insert(identity.to_owned());
            reply.send(json!({"status": "ended", "view": view}).to_string());
            return;
        }
        // In free play, a PC that asked the GM a question while it owes its say, or an answer
        // or a roll for its attempt, waits for the answer: the wait is for everything but
        // what it owes, which it knows of.
        let pending = match &view.pending {
            _ if news => Pending::Other,
            Some(pending) if self.play.waits_for_its_answer(seat) => {
                Pending::Before(pending.revision)
            }
            Some(pending) => Pending::Decision(pending.revision),
            None => Pending::Nothing,
        };
        match self
            .seats
            .wait(identity, reply, None, pending, self.clock.now())
        {
            Waiting::Held { replaced } => {
                if let Some(older) = replaced {
                    older.send(
                        json!({"status": "replaced", "reason": "A newer wait replaced this one."})
                            .to_string(),
                    );
                }
            }
            // It would wait for nothing but the response it owes. In free play the owner is
            // shown so when they ask who holds the beat, for a seat that waits while it owes
            // its work may be stuck; the diagnostics count every such wait.
            Waiting::Refused(reply) => {
                if let (Flow::Beats(_), Some(owed)) = (&self.play.flow, &view.pending) {
                    self.waited_owing.insert(seat, owed.revision);
                }
                let _ = self.seats.read(identity, None);
                let shown = self.shows(identity, view.history.len());
                reply.send(json!({"status": "yours", "view": view, "shown": shown}).to_string());
            }
        }
    }

    /// A session presents `credential` and is granted the control it carries, while that
    /// is its seat's current control. A session joining again after the table started again
    /// says how much of its seat's history it had been `shown`, so that what it saw before
    /// wakes no wait of its: the table knows no session from before it started.
    fn join(
        &mut self,
        credential: &str,
        session: Option<&str>,
        shown: Option<usize>,
    ) -> serde_json::Value {
        // The owner's window joins with the credential the console offered it.
        if let Some(joined) = self.join_window(credential) {
            return joined;
        }
        let control = match self.play.store.control(credential) {
            Ok(Some(control)) => control,
            Ok(None) => return refused("That credential holds no seat at this table."),
            Err(error) => return refused(&unavailable(error).0),
        };
        let joining = Joining {
            identity: None,
            session,
        };
        let identity = match self.seats.claim(&control.seat, joining, self.clock.now()) {
            Ok(identity) => identity,
            Err(ClaimRefused::Held) => return refused("Another session holds this seat."),
            // The registry recognised the session that holds this very seat: its bridge
            // started again and lost the identity, which it gets back.
            Err(ClaimRefused::SameSession(seat)) if seat == control.seat => {
                match self.seats.holder(&control.seat) {
                    Holder::Session(identity) => identity,
                    _ => return refused("This session already holds a seat."),
                }
            }
            Err(ClaimRefused::Holds(_) | ClaimRefused::SameSession(_)) => {
                return refused("This session already holds a seat.");
            }
            Err(_) => return refused("That seat is not handed over."),
        };
        if let (Some(shown), Ok(view)) = (shown, self.play.view(control.seat)) {
            self.shown
                .insert(identity.clone(), shown.min(view.history.len()));
        }
        self.granted.retain(|(granted, _)| *granted != identity);
        self.granted.push((identity.clone(), control));
        json!({"status": "joined", "identity": identity})
    }

    /// The control granted to the session `identity`, if it joined this running table.
    fn grant(&self, identity: &str) -> Option<&Control> {
        self.granted
            .iter()
            .find(|(granted, _)| granted == identity)
            .map(|(_, control)| control)
    }

    /// The seat `caller` acts for. A session acts for its seat only while the control it
    /// was granted, seat, role, client and epoch, is the seat's current one.
    fn seat_of(&self, caller: Caller) -> Result<&'static str, Refused> {
        match caller {
            // While a window plays the owner's seat, the console does not.
            Caller::Owner { seat } => self.console_plays(seat),
            Caller::Window { identity } => self.window_plays(identity),
            Caller::Session { identity } => {
                let granted = self
                    .grant(identity)
                    .ok_or_else(|| Refused(UNSEATED.to_owned()))?;
                let current = self
                    .play
                    .store
                    .control_of(granted.seat)
                    .map_err(unavailable)?;
                if *granted != current {
                    return Err(Refused(SUPERSEDED.to_owned()));
                }
                Ok(granted.seat)
            }
        }
    }

    /// What `caller`'s seat may see now.
    pub fn view(&self, caller: Caller) -> Result<View, Refused> {
        let seat = self.seat_beside_the_window(caller)?;
        self.play.view(seat).map_err(unavailable)
    }

    /// The whole scene as the table recorded it, for the owner's report alone: the GM's
    /// seat's view, which every word, attempt, question and roll reaches.
    pub fn whole_scene(&self) -> Result<View, Refused> {
        self.play.view(GM).map_err(unavailable)
    }

    /// The section `section` of the dossier of `caller`'s own PC, or the titles of its
    /// sections when `section` is `None`. No request names whose dossier: a seat reads its
    /// own PC's alone.
    pub fn dossier(&self, caller: Caller, section: Option<&str>) -> Result<String, Refused> {
        let seat = self.seat_of(caller)?;
        self.play.dossier(seat, section)
    }

    /// `caller`'s PC answers the decision at revision `decision` with `option`, counted
    /// from 1. The same `key` again gets the same answer and records nothing more.
    pub fn choose(
        &mut self,
        caller: Caller,
        key: &str,
        decision: u64,
        option: usize,
    ) -> Result<String, Refused> {
        self.respond(caller, key, decision, Act::Option(option))
    }

    /// The GM poses the open decision to its PC with `question`.
    pub fn pose(
        &mut self,
        caller: Caller,
        key: &str,
        decision: u64,
        question: &str,
    ) -> Result<String, Refused> {
        self.respond(caller, key, decision, Act::Pose(question.to_owned()))
    }

    /// The GM narrates, in `words`, what follows the choice it was told.
    pub fn narrate_outcome(
        &mut self,
        caller: Caller,
        key: &str,
        decision: u64,
        words: &str,
    ) -> Result<String, Refused> {
        self.respond(caller, key, decision, Act::Narrate(words.to_owned()))
    }

    /// `caller`'s seat responds to the open work at `revision` with `act`.
    fn respond(
        &mut self,
        caller: Caller,
        key: &str,
        revision: u64,
        act: Act,
    ) -> Result<String, Refused> {
        self.once(caller, key, |table, seat| {
            if table.play.in_beats() {
                return Err(Refused(IN_BEATS.to_owned()));
            }
            let choice = Choice {
                key: key.to_owned(),
                act,
            };
            match caller {
                Caller::Owner { .. } | Caller::Window { .. } => {
                    if revision != table.play.revision() {
                        return Err(stale());
                    }
                    table
                        .play
                        .commit(seat, &choice)
                        .map(|_| ())
                        .map_err(Refused)
                }
                Caller::Session { identity } => {
                    match table
                        .seats
                        .submit(identity, revision, choice, &mut table.play, |_| ())
                    {
                        Submitted::Applied(()) => Ok(()),
                        Submitted::Held(()) => {
                            Err(Refused("The table could not apply that now.".to_owned()))
                        }
                        Submitted::Refused(Refusal::Stale { .. }) => Err(stale()),
                        Submitted::Refused(Refusal::Game(reason)) => Err(Refused(reason)),
                        Submitted::Refused(Refusal::Unseated) => {
                            Err(Refused("This session holds no seat.".to_owned()))
                        }
                    }
                }
            }
        })
    }

    /// `caller` says `words` to everyone who hears it, following the first `heard` lines
    /// of what the seat has heard: a PC in character, the GM as narration. Who heard is
    /// the answer. The same `key` again gets the same answer and says nothing more.
    pub fn speak(
        &mut self,
        caller: Caller,
        key: &str,
        heard: usize,
        words: &str,
    ) -> Result<String, NotSaid> {
        self.say(caller, key, heard, None, words)
    }

    /// `caller`'s PC says `words` privately to the companion named `to`, following the
    /// first `heard` lines the seat has heard. The companion learns them as the PC's words.
    /// The GM's seat hears them too, as the table's referee, so later narration stays
    /// consistent; no other PC's seat hears them (owner decision, 2026-12-12, in
    /// docs/foundation/characters-and-knowledge.md). The same `key` again says nothing more.
    pub fn confide(
        &mut self,
        caller: Caller,
        key: &str,
        heard: usize,
        to: &str,
        words: &str,
    ) -> Result<String, NotSaid> {
        self.say(caller, key, heard, Some(to), words)
    }

    /// `caller` says `words` to the companion `to`, or to everyone who hears it.
    fn say(
        &mut self,
        caller: Caller,
        key: &str,
        heard: usize,
        to: Option<&str>,
        words: &str,
    ) -> Result<String, NotSaid> {
        self.once(caller, key, |table, seat| {
            // Nothing is said at the table once the scene has ended; the refusal goes to
            // the seat that spoke alone.
            if table.play.ended() {
                return Err(Refused(SCENE_ENDED.to_owned()).into());
            }
            if table.play.in_beats() {
                return Err(Refused(format!(
                    "{IN_BEATS} Words are said in a say, with an attempt or a pass."
                ))
                .into());
            }
            let words = words.trim();
            if words.is_empty() {
                return Err(Refused("There were no words to say.".to_owned()).into());
            }
            if let Some(again) = table.play.had_its_say(seat) {
                return Err(NotSaid::Later(again));
            }
            let lines = table
                .play
                .store
                .events_for(seat)
                .map_err(unavailable)?
                .len();
            if heard > lines {
                return Err(Refused(format!(
                    "You have heard {}. Look at the table again.",
                    crate::render::count(lines, "line")
                ))
                .into());
            }
            let (audience, answer) = match to {
                Some(to) => {
                    let companion = table.play.companion(seat, to)?;
                    (
                        vec![seat.to_owned(), companion.to_owned(), GM.to_owned()],
                        format!(
                            "Heard privately by {} and {}.",
                            table.play.name(companion),
                            table.play.name(GM)
                        ),
                    )
                }
                None => {
                    let hearers = table.play.hearers(seat);
                    let answer = if hearers.is_empty() {
                        "Nobody heard you.".to_owned()
                    } else {
                        format!("Heard by {}.", crate::render::list(&hearers))
                    };
                    (table.play.everyone(), answer)
                }
            };
            table
                .play
                .store
                .commit(&Change {
                    seat,
                    key,
                    answer: &answer,
                    events: vec![Event::said(
                        (seat != GM).then(|| seat.to_owned()),
                        audience.clone(),
                        words,
                    )],
                    open: None,
                    beat: None,
                })
                .map_err(unavailable)?;
            table.play.spoke(seat, &audience);
            Ok(())
        })
    }

    /// Whether the scene has ended: nothing more happens in it.
    pub fn ended(&self) -> bool {
        self.play.ended()
    }

    /// The seats whose sessions have yet to read that the scene has ended: each seat whose
    /// session is at the table and has not had a wait answered with the end. A seat with no
    /// session, or whose session stopped waiting and has not called since, is missing, and
    /// is not among them. None before the scene ends.
    pub fn yet_to_read_the_end(&self) -> Vec<&'static str> {
        if !self.play.ended() {
            return Vec::new();
        }
        self.play
            .scene
            .seats()
            .map(|seat| seat.id)
            .filter(|seat| match self.seats.holder(seat) {
                Holder::Session(identity) => {
                    !self.told_the_end.contains(&identity)
                        && !self.stopped_waiting.contains(&identity)
                }
                _ => false,
            })
            .collect()
    }

    /// The seats whose sessions, at the table, have had a wait answered with the end of the
    /// scene. None before the scene ends.
    pub fn read_the_end(&self) -> Vec<&'static str> {
        if !self.play.ended() {
            return Vec::new();
        }
        self.play
            .scene
            .seats()
            .map(|seat| seat.id)
            .filter(|seat| match self.seats.holder(seat) {
                Holder::Session(identity) => self.told_the_end.contains(&identity),
                _ => false,
            })
            .collect()
    }

    /// Whether the scene waits for a GM: it moves in beats, which nothing plays the GM
    /// in, and the GM's seat is not handed over. For the owner's eyes only.
    pub fn waits_for_gm(&self) -> bool {
        self.play.in_beats() && self.seats.holder(&GM) == Holder::Human
    }

    /// In free play, where the beat stands and which seats hold it, in words for the
    /// owner's eyes only.
    pub fn held_beat(&self) -> Option<String> {
        match &self.play.flow {
            Flow::Beats(beat) => Some(beat.held(self.play.scene)),
            Flow::Prepared(_) => None,
        }
    }

    /// In free play, what the PC the owner plays owes the table, in words for them: nothing
    /// of any other seat's, and nothing when it owes nothing.
    pub fn owed_by_the_owner(&self) -> Option<String> {
        let Flow::Beats(beat) = &self.play.flow else {
            return None;
        };
        self.owners_pcs()
            .into_iter()
            .find_map(|pc| beat.owed_by(self.play.scene, pc))
    }

    /// `caller`'s PC has its say, `say`, in beat `beat`. The table accepts it while that
    /// beat is open and the PC has not had its say, whatever arrived since its seat last
    /// looked. The same `key` again gets the same answer and says nothing more.
    pub fn have_say(
        &mut self,
        caller: Caller,
        key: &str,
        beat: u64,
        say: &Say,
    ) -> Result<String, Refused> {
        self.in_beats(caller, key, |play, seat, open| {
            open.say(play.scene, seat, beat, say, |to| {
                play.companion(seat, to).map_err(|refused| refused.0)
            })
        })
    }

    /// The GM opens beat `beat` with `parts`, in order: narration, what named non-player
    /// characters say, and who goes where. The same `key` again opens nothing more.
    pub fn open_beat(
        &mut self,
        caller: Caller,
        key: &str,
        beat: u64,
        parts: &[Part],
    ) -> Result<String, Refused> {
        self.in_beats(caller, key, |play, seat, open| {
            if seat != GM {
                return Err("Only the GM opens a beat.".to_owned());
            }
            open.open(play.scene, beat, parts)
        })
    }

    /// The GM resolves the attempt of the PC named `pc` in beat `beat`, telling what
    /// follows, and who goes where, in `parts`. The same `key` again resolves nothing more.
    pub fn resolve(
        &mut self,
        caller: Caller,
        key: &str,
        beat: u64,
        pc: &str,
        parts: &[Part],
    ) -> Result<String, Refused> {
        self.in_beats(caller, key, |play, seat, open| {
            if seat != GM {
                return Err("Only the GM resolves an attempt.".to_owned());
            }
            open.resolve(play.scene, beat, pc, parts)
        })
    }

    /// `caller`'s PC asks the GM `words` in beat `beat`, out of character: only that seat and
    /// the GM's see the question and its answer. The table accepts it from that beat's opening
    /// until the next one opens, up to [`QUESTIONS`](crate::beats::QUESTIONS) from each PC in a
    /// beat, and it does not use the PC's say. The same `key` again asks nothing more.
    pub fn ask_gm(
        &mut self,
        caller: Caller,
        key: &str,
        beat: u64,
        words: &str,
    ) -> Result<String, Refused> {
        self.in_beats(caller, key, |play, seat, open| {
            open.ask(play.scene, seat, beat, words)
        })
    }

    /// The GM answers question `question` with `reply`, its kind, and `words`, to the PC who
    /// asked it. The same `key` again answers nothing more.
    pub fn answer_question(
        &mut self,
        caller: Caller,
        key: &str,
        question: u64,
        reply: Reply,
        words: &str,
    ) -> Result<String, Refused> {
        self.in_beats(caller, key, |play, seat, open| {
            if seat != GM {
                return Err("Only the GM answers a question.".to_owned());
            }
            open.answer_question(play.scene, question, reply, words)
        })
    }

    /// The GM asks the player of the attempt in hand in beat `beat`, the PC named `pc`, its
    /// one clarification, `words`. The same `key` again asks nothing more.
    pub fn ask_about_attempt(
        &mut self,
        caller: Caller,
        key: &str,
        beat: u64,
        pc: &str,
        words: &str,
    ) -> Result<String, Refused> {
        self.in_beats(caller, key, |play, seat, open| {
            if seat != GM {
                return Err("Only the GM asks about an attempt.".to_owned());
            }
            open.clarify(play.scene, beat, pc, words)
        })
    }

    /// `caller`'s PC answers, in `words`, the GM's clarification of its attempt in beat
    /// `beat`. The same `key` again answers nothing more.
    pub fn answer_gm(
        &mut self,
        caller: Caller,
        key: &str,
        beat: u64,
        words: &str,
    ) -> Result<String, Refused> {
        self.in_beats(caller, key, |play, seat, open| {
            open.answer(play.scene, seat, beat, words)
        })
    }

    /// `caller`'s PC withdraws its attempt in beat `beat`, while what the GM asked of it
    /// waits for them. The same `key` again withdraws nothing more.
    pub fn withdraw_attempt(
        &mut self,
        caller: Caller,
        key: &str,
        beat: u64,
    ) -> Result<String, Refused> {
        self.in_beats(caller, key, |play, seat, open| {
            open.withdraw(play.scene, seat, beat)
        })
    }

    /// The GM calls a check on the attempt in hand in beat `beat`, the PC named `pc`'s: how
    /// hard it is, `difficulty`, and what the character can tell is at risk, `risk`. The
    /// same `key` again calls nothing more.
    pub fn call_check(
        &mut self,
        caller: Caller,
        key: &str,
        beat: u64,
        pc: &str,
        difficulty: Option<&str>,
        risk: Option<&str>,
    ) -> Result<String, Refused> {
        self.in_beats(caller, key, |play, seat, open| {
            if seat != GM {
                return Err("Only the GM calls a check.".to_owned());
            }
            open.call_check(play.scene, beat, pc, difficulty, risk)
        })
    }

    /// `caller`'s PC chooses to roll for the check called on its attempt in beat `beat`.
    /// The table rolls two dice and records them before any seat is told. The same request
    /// again, by its `key` or not, tells the same dice.
    pub fn roll_dice(&mut self, caller: Caller, key: &str, beat: u64) -> Result<String, Refused> {
        self.in_beats(caller, key, |play, seat, open| {
            open.roll(play.scene, seat, beat, || play.dice.roll(seat))
        })
    }

    /// Carry out `caller`'s request `key` in free play once: `change` says, from the beat
    /// as it stands, what the request changes, or why the table refuses it.
    fn in_beats(
        &mut self,
        caller: Caller,
        key: &str,
        change: impl FnOnce(&Play, &'static str, &Beat) -> Result<Next, String>,
    ) -> Result<String, Refused> {
        self.once(caller, key, |table, seat| {
            let Flow::Beats(open) = &table.play.flow else {
                return Err(Refused(BY_DECISIONS.to_owned()));
            };
            let next = change(&table.play, seat, open).map_err(Refused)?;
            table.play.moves(seat, key, next).map_err(unavailable)
        })
    }

    /// The party elects to stop: the scene ends with its open work unanswered. Only the
    /// owner, for the party, ends the scene.
    pub fn stop(&mut self, caller: Caller, key: &str) -> Result<String, Refused> {
        let seat = self.seat_beside_the_window(caller);
        self.once_as(seat, caller, key, |table, seat| {
            if table.play.ended() {
                return Err(Refused(SCENE_ENDED.to_owned()));
            }
            table.play.stop(seat, key).map_err(unavailable)
        })
    }

    /// Carry out `caller`'s request `key` once, through `act`, which records it: the
    /// answer the table recorded. A request the table accepted before gets that answer
    /// again, and `act` does not run. Whatever it reached is told to the seats waiting.
    fn once<E: From<Refused>>(
        &mut self,
        caller: Caller,
        key: &str,
        act: impl FnOnce(&mut Self, &'static str) -> Result<(), E>,
    ) -> Result<String, E> {
        let seat = self.seat_of(caller);
        self.once_as(seat, caller, key, act)
    }

    /// [`Table::once`], for `caller` acting for `seat`.
    fn once_as<E: From<Refused>>(
        &mut self,
        seat: Result<&'static str, Refused>,
        caller: Caller,
        key: &str,
        act: impl FnOnce(&mut Self, &'static str) -> Result<(), E>,
    ) -> Result<String, E> {
        let seat = seat?;
        if let Caller::Owner { .. } | Caller::Window { .. } = caller {
            self.log.cause(Cause::of(seat, "owner", None));
        }
        if let Some(answer) = self.play.store.recorded(seat, key).map_err(unavailable)? {
            return Ok(answer);
        }
        act(self, seat)?;
        self.tend();
        let recorded = self.play.store.recorded(seat, key).map_err(unavailable)?;
        Ok(recorded
            .ok_or_else(|| Refused("The table lost its answer to that request.".to_owned()))?)
    }
}

/// An entry a seat received. For a passage told to its PC by name, how it is marked
/// ([`Places::noticed`]); for an attempt the GM is told, who there is not shown it
/// ([`Places::missed_by`]); and for where a beat opens, where everyone is as it does, and
/// whether that is nothing new to the seat's PC.
struct Received {
    event: Event,
    noticed: Option<Noticed>,
    missed_by: Vec<String>,
    opened: Option<Places>,
    unchanged: bool,
}

/// Have each mark of an outcome in `history` stand right before the first passage that is
/// shown as following that attempt. A passage told before it to the same seat, which is not,
/// would read as the outcome where it stood under the mark. What the GM tells in one outcome
/// is recorded at once, so no entry a seat has been shown changes its place.
fn heads_what_follows(history: &mut [Entry]) {
    for mark in 0..history.len() {
        if history[mark].kind != Kind::Outcome {
            continue;
        }
        let mut told = history[mark + 1..]
            .iter()
            .take_while(|entry| entry.passage());
        if let Some(before) = told.position(|entry| entry.resolves.is_some()) {
            history[mark..=mark + before].rotate_left(1);
        }
    }
}

/// Whether what `view` holds beyond the first `shown` entries answers a question its
/// seat's PC asked.
fn answered(view: &View, shown: usize) -> bool {
    let unseen = view.history.get(shown..).unwrap_or_default();
    !view.gm
        && unseen
            .iter()
            .any(|entry| entry.kind == Kind::Answer && entry.asker.as_deref() == Some(&view.pc))
}

fn session(identity: &str) -> Caller<'_> {
    Caller::Session { identity }
}

/// `words` with a capital first letter.
pub fn capitalized(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn stale() -> Refused {
    Refused("That decision is no longer open. Look at the table again.".to_owned())
}

fn refused(reason: &str) -> serde_json::Value {
    json!({"status": "refused", "reason": reason})
}

fn accepted(answer: Result<String, impl Into<NotSaid>>) -> serde_json::Value {
    match answer.map_err(Into::into) {
        Ok(text) => json!({"status": "accepted", "text": text}),
        // Not a refusal: the seat's words wait for their moment, as every seat's do.
        Err(NotSaid::Later(again)) => json!({"status": LATER, "reason": again.not_said()}),
        Err(NotSaid::Refused(Refused(reason))) => refused(&reason),
    }
}

fn unavailable(error: StoreError) -> Refused {
    Refused(format!("The table cannot answer now: {error}"))
}

fn no_seat(seat: &str) -> Refused {
    Refused(format!("This scene has no seat {seat}."))
}
