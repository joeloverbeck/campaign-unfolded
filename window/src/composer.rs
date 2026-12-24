//! The composer, under the stream: where the owner has their say from the window, asks the
//! GM and answers the GM. It has one form for each thing the seat can do now, from what the
//! table asks of the seat. While the say is owed it takes the words, aloud or whispered to one
//! companion who is there, and then an attempt or a pass. It names who will hear the words, as
//! the PC believes it. An attempt has a field for what the companions there see and one for what
//! only the GM is told, and needs one of them; with nobody there it has one field, for the GM
//! alone. The say cannot be sent until an attempt or a pass is chosen.
//!
//! When a companion comes or goes, the draft is fitted to who is there ([`Say::fit`]): nothing
//! written is lost, nothing written for the GM alone becomes visible to others, and a whisper
//! whose companion has gone is held until the owner chooses again who it is for.
//!
//! For as long as the table takes a question, from a
//! beat's opening until the next one opens, the owner can turn it to one, from every form,
//! which only they and the GM will see. It shows how many of the seat's three questions in the
//! beat it has asked. Ctrl+G turns it either way. When the GM asks about the seat's attempt, it
//! takes the answer, with the withdrawal beside it. Neither that form nor the next beat's say
//! takes the place of a question the owner is writing: they turn back to it.
//! Enter makes a new line; Ctrl+Enter or the send control sends, as the same request a
//! seat's tool sends, and the table decides. Once the seat has had its say, the composer
//! says so and what the table waits for.
//!
//! The drafts are the window's alone: they reach the table only when sent, and are kept
//! with their seat in the table's private data folder as they are typed, so arriving
//! entries, turning to the other form, closing the window and opening it again leave each
//! as it was. Only what the composer asks for is drawn again: entries redraw the stream, and the
//! fields typed into only when they change who is there. A field drawn again keeps its caret.
//! Keys typed in the frame it is drawn again are typed into the field that has focus once it is:
//! after Ctrl+G, the form it turned to; once nobody is there to see an attempt, the field for
//! the GM alone. Each field is as tall as its text, up to a few lines. A note
//! being written in the journal keeps its focus and its keys while it is drawn again. What is
//! typed after a question while it is on its way starts the next question once the table
//! accepts it. Once an answer or a withdrawal is sent, the answer's field takes no keys
//! until the table refuses it or the view moves the form on.

use crate::chords::Chords;
use crate::drafts::{Answer, Choice, Drafts, Question, Say, Seat};
use crate::draw::{Drawn, MEASURE, Marks};
use crate::faces::{Faces, NAMES, Set, TABLE};
use crate::look::Look;
use crate::shown::{Shown, State, Who, first_name, is_gm, listed};
use crate::table::Table;
use crate::theme::Palette;
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{AcquireFocus, FocusCause, InputFocus};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::text::{EditableText, LineHeight, TextCursorStyle, TextEdit, TextReadWriteMode};
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Activate, Button as Pressable, TextInput};
use bevy::window::RequestRedraw;
use campaign_table::beats::QUESTIONS;
use serde_json::{Value, json};
use std::time::Duration;

/// The names the composer's controls go by, to an agent seat as in the report.
pub const WORDS: &str = "composer:words";
pub const ALOUD: &str = "composer:aloud";
pub const WHISPER: &str = "composer:whisper";
pub const ATTEMPT: &str = "composer:attempt";
pub const PASS: &str = "composer:pass";
/// What the companions who are there see of the attempt.
pub const ATTEMPT_WORDS: &str = "composer:attempt-words";
/// What only the GM is told of it: with nobody there, the attempt's one field.
pub const HIDDEN_WORDS: &str = "composer:hidden-words";
/// The send control of whichever form shows: the say, the question or the answer.
pub const SEND: &str = "composer:send";
/// Turns the composer to a question, from any other form.
pub const ASK: &str = "composer:ask";
/// Turns the question back to the form it was turned from.
pub const BACK: &str = "composer:back";
pub const QUESTION: &str = "composer:question";
pub const ANSWER: &str = "composer:answer";
pub const WITHDRAW: &str = "composer:withdraw";

/// What the composer says while words are to be whispered and nobody is chosen for them.
const CHOOSE_WHOM: &str = "Choose whom you whisper to.";

/// The most lines a field shows before its text scrolls in it.
const LINES: f32 = 4.0;

/// The name of the control that whispers the words to `companion`.
pub fn to(companion: &str) -> String {
    format!("composer:to:{companion}")
}

/// What the composer's text says while nothing stops the say being sent.
const SENDS: &str = "Enter makes a new line. Ctrl+Enter or \u{201c}Have your say\u{201d} sends.";
/// The same, for the question and for the answer.
const ASKS: &str =
    "A question does not use your say. Ctrl+Enter or \u{201c}Ask the GM\u{201d} sends.";
const ANSWERS: &str = "Your answer makes the attempt exact and adds no second attempt. \
                       Ctrl+Enter or \u{201c}Answer\u{201d} sends.";
/// What the question's field says it is, and who will see it.
const QUESTION_LABEL: &str = "Your question \u{b7} only you and the GM will see it";
/// The chord that turns the composer to a question and back, as the window shows it.
pub const SWITCH_KEY: &str = "Ctrl+G";
/// The words of the controls that turn it.
const TO_QUESTION: &str = "Ask the GM a question";
const TO_SAY: &str = "Back to your say";
const TO_ANSWER: &str = "Back to your answer";
const TO_CHECK: &str = "Back to your check";

/// A control or field the owner, or an agent seat, can reach by name.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Named(pub String);

/// Where the composer stands, under the stream.
#[derive(Component)]
pub struct Dock;

/// The form the composer shows, from what the table asks of the window's seat.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// Nothing to compose: the window has not heard from the table, the scene has ended,
    /// or the window no longer plays its seat. The stream's notice says which.
    Closed,
    Say(SayForm),
    Had(Had),
    /// A question for the GM, while the table takes one and the owner turned the composer to it.
    Question(QuestionForm),
    /// The answer to the GM's clarification of the seat's attempt, or its withdrawal.
    Clarification(ClarificationForm),
    /// The GM has called a check on the seat's attempt: the choice is made at the tray, and
    /// the composer says so.
    Check(Had),
    /// The table asks something of the seat that the window does not take yet.
    Asked(Asked),
}

/// What the seat's own attempt asks of the owner, which the composer shows in place of what
/// it otherwise would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfAttempt {
    Nothing,
    /// The answer to the GM's clarification, or the withdrawal.
    Clarification,
    /// The roll or the withdrawal, at the tray.
    Check,
}

impl OfAttempt {
    fn now(shown: &Shown) -> Self {
        if shown.clarification().is_some() {
            Self::Clarification
        } else if shown.awaits_roll() {
            Self::Check
        } else {
            Self::Nothing
        }
    }

    /// The words of the control that turns a question back.
    fn back(self) -> &'static str {
        match self {
            Self::Nothing => TO_SAY,
            Self::Clarification => TO_ANSWER,
            Self::Check => TO_CHECK,
        }
    }
}

/// The beat in which the table takes the seat's question now, if it takes one.
fn asks_in(shown: &Shown) -> Option<u64> {
    shown.view()?.questions.as_ref()?.beat
}

/// The owner turned the composer to a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asking {
    /// The beat it is asked in: once the next one opens, the composer shows the say again,
    /// unless the owner is writing the question.
    beat: u64,
    /// What the attempt asked of the owner as they turned to the question or wrote it. When it
    /// asks something else, that takes the question's place.
    over: OfAttempt,
}

#[derive(Clone, Debug, PartialEq)]
pub struct QuestionForm {
    pub pc: String,
    /// The beat the question belongs to: the last to open.
    pub beat: u64,
    /// How many questions the seat has asked in the beat, of the three it may.
    pub asked: u64,
    /// What the table waits for once the seat has had its say, as the say had shows it;
    /// while the say or an answer to the GM is owed, the stream shows it.
    pub waits: Vec<String>,
    /// The words of the control that turns back to the form the question was turned from.
    pub back: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClarificationForm {
    pub pc: String,
    pub beat: u64,
    /// What the GM asks about the attempt.
    pub asks: String,
    pub attempt: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SayForm {
    pub pc: String,
    pub beat: u64,
    /// Who hears the PC's words when they are said aloud.
    pub hearers: Vec<String>,
    /// The companions who are there, as the PC believes: the words can be whispered to one of
    /// them, and they see the attempt.
    pub companions: Vec<String>,
    /// Whether the PC hides: who there sees what they do is then not theirs to know.
    pub in_secret: bool,
}

impl SayForm {
    /// Whether nobody is there but the GM's people: the attempt then has one field.
    fn alone(&self) -> bool {
        self.companions.is_empty()
    }

    /// The label of the field for what the companions there see, when somebody is there. It
    /// names nobody while the PC hides.
    fn seen_label(&self) -> Option<String> {
        if self.in_secret && !self.alone() {
            return Some("What can be seen of it".to_owned());
        }
        let first: Vec<String> = self
            .companions
            .iter()
            .map(|companion| first_name(companion).to_owned())
            .collect();
        match first.as_slice() {
            [] => None,
            [one] => Some(format!("What {one} sees you do")),
            [_, _] => Some(format!("What {} see you do", listed(&first))),
            _ => Some("What your companions here see you do".to_owned()),
        }
    }

    /// The label of the field that only the GM is told.
    fn told_label(&self) -> &'static str {
        if self.alone() {
            "What you attempt \u{b7} only the GM is told"
        } else {
            "Only the GM is told"
        }
    }
}

/// The companions who are there, as the PC the window plays believes, once the table has said:
/// what a draft of its say is fitted to.
fn companions(shown: &Shown) -> Option<Vec<String>> {
    if shown.state() != State::Playing {
        return None;
    }
    let hearers = &shown.view()?.hearers;
    Some(hearers.iter().filter(|who| !is_gm(who)).cloned().collect())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Had {
    pub pc: String,
    pub beat: Option<u64>,
    pub title: String,
    pub line: Option<String>,
    /// What the table waits for, as far as the seat is told.
    pub waits: Vec<String>,
    /// The beat in which the seat can still ask the GM a question, if it can.
    pub ask: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub pc: String,
    pub beat: u64,
    pub text: String,
}

impl Form {
    /// The form for what `shown` asks of the seat, or a question when the owner turned the
    /// composer to one, as `asking` says.
    pub fn of(shown: &Shown, asking: Option<Asking>) -> Self {
        let (State::Playing, Some(view)) = (shown.state(), shown.view()) else {
            return Self::Closed;
        };
        let pc = view.pc.clone();
        let Some(number) = shown.beat() else {
            return Self::Had(Had {
                pc,
                beat: None,
                title: "Waiting for the table".to_owned(),
                line: None,
                waits: shown.waiting(),
                ask: None,
            });
        };
        let of_attempt = OfAttempt::now(shown);
        let asks_in = asks_in(shown);
        let turned = asking.filter(|asking| {
            Some(asking.beat) == asks_in
                && (of_attempt == OfAttempt::Nothing || asking.over == of_attempt)
        });
        if let Some(asking) = turned.filter(|_| shown.asked().is_none()) {
            let in_stream = shown.owes_say() || of_attempt == OfAttempt::Clarification;
            return Self::Question(QuestionForm {
                pc,
                beat: asking.beat,
                asked: view
                    .questions
                    .as_ref()
                    .map_or(0, |questions| questions.asked),
                waits: if in_stream {
                    Vec::new()
                } else {
                    shown.waiting()
                },
                back: of_attempt.back(),
            });
        }
        if let Some((asks, attempt)) = shown.clarification() {
            return Self::Clarification(ClarificationForm {
                pc,
                beat: number,
                asks,
                attempt,
            });
        }
        if let Some(text) = shown.asked() {
            return Self::Asked(Asked {
                pc,
                beat: number,
                text,
            });
        }
        if shown.owes_say() {
            return Self::Say(SayForm {
                pc,
                beat: number,
                hearers: view.hearers.clone(),
                companions: companions(shown).unwrap_or_default(),
                in_secret: shown.in_secret(),
            });
        }
        if shown.awaits_roll() {
            return Self::Check(Had {
                pc,
                beat: Some(number),
                title: "You have had your say".to_owned(),
                line: Some(
                    "The GM has called a check on your attempt: roll the dice or withdraw the \
                     attempt at the tray."
                        .to_owned(),
                ),
                waits: Vec::new(),
                ask: asks_in,
            });
        }
        // The owner's say is had, or no beat has opened. What stands here from the say on is the
        // same until something reaches their PC or the next beat opens.
        let opened = asks_in.is_some();
        let (title, line) = if opened {
            (
                "You have had your say".to_owned(),
                Some(format!(
                    "One say each beat: your next is in beat {}.",
                    number + 1
                )),
            )
        } else {
            (format!("Beat {number} opens next"), None)
        };
        Self::Had(Had {
            pc,
            beat: Some(number),
            title,
            line,
            waits: shown.waiting(),
            ask: asks_in,
        })
    }

    /// The question the composer can turn to from this form, if it can.
    fn turns_to(&self) -> Option<Asking> {
        let (beat, over) = match self {
            Self::Say(say) => (say.beat, OfAttempt::Nothing),
            Self::Had(had) => (had.ask?, OfAttempt::Nothing),
            Self::Clarification(form) => (form.beat, OfAttempt::Clarification),
            Self::Check(had) => (had.ask?, OfAttempt::Check),
            Self::Closed | Self::Question(_) | Self::Asked(_) => return None,
        };
        Some(Asking { beat, over })
    }
}

/// What the window sends the table from the composer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Say,
    Ask,
    Answer,
    Withdraw,
}

impl Act {
    /// The line the composer shows while it is on its way.
    fn on_its_way(self) -> &'static str {
        match self {
            Self::Say => "Your say is on its way to the table.",
            Self::Ask => "Your question is on its way to the table.",
            Self::Answer => "Your answer is on its way to the table.",
            Self::Withdraw => "Your withdrawal is on its way to the table.",
        }
    }

    /// Whether the form `form` is where it is sent from, and its refusal shown.
    fn of(self, form: &Form) -> bool {
        matches!(
            (self, form),
            (Self::Say, Form::Say(_))
                | (Self::Ask, Form::Question(_))
                | (Self::Answer | Self::Withdraw, Form::Clarification(_))
        )
    }
}

/// Where something the window sent in beat `beat` stands: until the table answers, and
/// once it accepted a say, an answer or a withdrawal, until its view shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sending {
    act: Act,
    beat: u64,
    accepted: bool,
}

/// The composer: the seat's drafts, as typed and kept, the form the owner turned it to,
/// and what came of sending.
#[derive(Resource)]
pub struct Composer {
    drafts: Drafts,
    /// The say's draft.
    pub draft: Say,
    pub question: Question,
    /// The draft of the answer to the GM's clarification, for its beat.
    pub answer: Option<Answer>,
    /// The drafts as they were last kept.
    kept: Seat,
    /// Whether the owner turned the composer to a question, and where.
    asking: Option<Asking>,
    sending: Option<Sending>,
    /// The question's draft as it was last sent: once the table accepts it, these words are
    /// taken off the front of the draft, and what was typed after them stays.
    question_sent: String,
    /// The say's draft as it was last sent: once the table accepts it, the sent words and both
    /// parts of the attempt are taken off the front of the draft's, and what was typed after
    /// them stays.
    say_sent: Say,
    /// The table's words for why it refused what the window sent.
    refusal: Option<(Act, String)>,
    /// Why the drafts could not be read or kept.
    trouble: Option<String>,
    /// The control to give focus in the next frame, whether that draws the composer again or not.
    focus_next: Option<String>,
    /// How often a draft has changed other than by typing, as when the table takes one, so a
    /// form that stays is drawn again with what the draft now holds.
    changed: u64,
    /// Whether a field is still being made as tall as its text.
    fitting: bool,
}

impl Composer {
    /// The composer of the seat whose drafts `drafts` keeps, with its drafts as they were
    /// kept.
    pub fn new(drafts: Drafts) -> Self {
        let (kept, trouble) = match drafts.seat() {
            Ok(kept) => (kept, None),
            Err(trouble) => (Seat::default(), Some(trouble)),
        };
        Self {
            drafts,
            draft: kept.say.clone(),
            question: kept.question.clone(),
            answer: kept.answer.clone(),
            kept,
            asking: None,
            sending: None,
            question_sent: String::new(),
            say_sent: Say::default(),
            refusal: None,
            trouble,
            focus_next: None,
            changed: 0,
            fitting: false,
        }
    }

    pub fn add(app: &mut App, drafts: Drafts) {
        app.insert_resource(Self::new(drafts))
            .add_observer(pressed)
            .add_systems(
                Update,
                (compose, refresh)
                    .chain()
                    // After what the table told the window and the owner's keys of the look,
                    // so the composer is drawn in the frame that changes them.
                    .after(crate::draw::hear)
                    .after(crate::look::keys),
            )
            // The chords act on the drafts once the fields hold what the frame typed: a key
            // typed in the frame of the chord is sent, or kept, with the rest.
            .add_systems(
                Last,
                (
                    collect,
                    sends_on_ctrl_enter,
                    switches_on_ctrl_g,
                    holds_answer,
                    fit_fields,
                )
                    .chain(),
            );
    }

    /// The form the composer shows for what `shown` asks of the seat.
    pub fn form(&self, shown: &Shown) -> Form {
        Form::of(shown, self.asking)
    }

    /// Whether the window waits for the table's answer to what it sent, or for its view to
    /// show what the table accepted.
    pub fn sending(&self) -> bool {
        self.sending.is_some()
    }

    /// Whether the composer still makes a field as tall as its text.
    pub fn fitting(&self) -> bool {
        self.fitting
    }

    /// Fit the say's draft to who is there now, as `shown` has it, whichever form shows. A say
    /// on its way stays as it was sent until the table has answered and its view shows it.
    fn fit(&mut self, shown: &Shown) {
        let on_its_way = |sending: &Sending| sending.act == Act::Say;
        if let Some(there) = companions(shown)
            && !self.sending.as_ref().is_some_and(on_its_way)
            && self.draft.fit(&there)
        {
            self.changed += 1;
            self.keep();
        }
    }

    /// Whether an answer or a withdrawal is on its way, or accepted and not yet shown: the
    /// answer's field then takes no keys, and its draft is not taken from it.
    fn answer_held(&self) -> bool {
        self.sending
            .is_some_and(|sending| matches!(sending.act, Act::Answer | Act::Withdraw))
    }

    /// What the window sent and waits for, in words.
    pub fn on_its_way(&self) -> Option<&'static str> {
        self.sending.map(|sending| sending.act.on_its_way())
    }

    /// Turn the composer from `form` to a question while the table takes one, or from a
    /// question back to the form it was turned from. Each form keeps its draft. While an answer
    /// or a withdrawal is on its way no field takes keys, so the composer stays as it is.
    pub fn switch(&mut self, form: &Form) {
        if let Form::Question(_) = form {
            let over = self.asking.take().map(|asking| asking.over);
            let field = match over {
                Some(OfAttempt::Clarification) => ANSWER,
                _ => WORDS,
            };
            self.focus_next = Some(field.to_owned());
        } else if let Some(asking) = form.turns_to().filter(|_| !self.answer_held()) {
            self.asking = Some(asking);
            self.focus_next = Some(QUESTION.to_owned());
        }
    }

    /// Keep the question the owner is writing where it is when `shown` asks something of their
    /// attempt, or the next beat opens: the form for that would take the keys meant for the
    /// question, which might then be sent in a say for everyone to hear.
    fn keep_asking(&mut self, shown: &Shown) {
        if let (Some(asking), Some(beat)) = (&mut self.asking, asks_in(shown))
            && !self.question.words.trim().is_empty()
        {
            let over = OfAttempt::now(shown);
            *asking = Asking { beat, over };
        }
    }

    /// Why the say cannot be sent now, if anything stops it.
    pub fn unready(&self, form: &SayForm) -> Option<String> {
        if let Some(sending) = self.sending {
            return Some(sending.act.on_its_way().to_owned());
        }
        let first = first_name(&form.pc);
        match self.draft.choice {
            None => return Some("Choose an attempt or a pass.".to_owned()),
            Some(Choice::Attempt) if self.draft.whole().trim().is_empty() => {
                return Some(format!("Say what {first} attempts."));
            }
            _ => {}
        }
        if self.nobody_to_whisper_to(form) {
            return Some(self.lost(form).unwrap_or_else(|| CHOOSE_WHOM.to_owned()));
        }
        None
    }

    /// Whether there are words to whisper and nobody who is there is chosen for them.
    fn nobody_to_whisper_to(&self, form: &SayForm) -> bool {
        !self.draft.words.trim().is_empty() && self.draft.whisper && self.to(form).is_none()
    }

    /// What the composer says of a whisper whose companion went, until the owner chooses again
    /// who the words are for.
    fn lost(&self, form: &SayForm) -> Option<String> {
        let lost = self.draft.lost.as_ref().filter(|_| self.draft.whisper)?;
        Some(if form.companions.contains(lost) {
            format!("{lost} went and is back. Choose again who hears your words.")
        } else {
            format!("{lost} is no longer with you. Choose again who hears your words.")
        })
    }

    /// The companion the words are whispered to, when one of `form`'s is chosen.
    fn to<'a>(&self, form: &'a SayForm) -> Option<&'a String> {
        let to = self.draft.to.as_ref()?;
        form.companions.iter().find(|companion| *companion == to)
    }

    /// Who hears the words, as the composer's head says it before they are sent.
    pub fn hears(&self, form: &SayForm) -> String {
        if !self.draft.whisper {
            return format!("heard by {}", listed(&form.hearers));
        }
        match self.to(form) {
            Some(to) => format!("heard by {to} and the GM alone"),
            None if form.alone() => "Nobody is with you to whisper to.".to_owned(),
            None => CHOOSE_WHOM.to_owned(),
        }
    }

    /// The two parts of the attempt as they are sent in `form`: with nobody there, the whole of
    /// it for the GM alone, also if somebody unseen is there or has come since.
    fn parts(&self, form: &SayForm) -> (Option<String>, Option<String>) {
        let draft = &self.draft;
        match draft.choice {
            Some(Choice::Attempt) if form.alone() => (None, filled(&draft.whole())),
            Some(Choice::Attempt) => (filled(&draft.attempt), filled(&draft.hidden)),
            _ => (None, None),
        }
    }

    /// The request that has the say in `form`'s beat: the one a seat's `say` tool sends,
    /// keyed the same way, so the table takes a repeat as the same say.
    pub fn request(&self, form: &SayForm) -> Value {
        let words = filled(&self.draft.words);
        let to = words
            .as_ref()
            .and_then(|_| self.draft.whisper.then(|| self.to(form)).flatten())
            .cloned();
        let (attempt, hidden) = self.parts(form);
        let pass = self.draft.choice == Some(Choice::Pass);
        let mut arguments = serde_json::Map::new();
        arguments.insert("beat".to_owned(), json!(form.beat));
        for (name, value) in [
            ("words", &words),
            ("to", &to),
            ("attempt", &attempt),
            ("hidden", &hidden),
        ] {
            if let Some(value) = value {
                arguments.insert(name.to_owned(), json!(value));
            }
        }
        if pass {
            arguments.insert("pass".to_owned(), json!(true));
        }
        json!({
            "op": "say",
            "key": format!("say/{}", Value::Object(arguments)),
            "beat": form.beat,
            "words": words,
            "to": to,
            "attempt": attempt,
            "hidden": hidden,
            "pass": pass,
        })
    }

    /// The question in `form`'s beat: the request a seat's `ask_gm` tool sends, keyed the
    /// same way.
    pub fn ask_request(&self, form: &QuestionForm) -> Value {
        let arguments = json!({"beat": form.beat, "words": self.question.words});
        json!({
            "op": "ask",
            "key": format!("ask_gm/{arguments}"),
            "beat": form.beat,
            "words": self.question.words.trim(),
        })
    }

    /// The answer typed for the clarification in `form`: none from another beat's.
    pub fn answer_words(&self, form: &ClarificationForm) -> &str {
        self.answer
            .as_ref()
            .filter(|answer| answer.beat == form.beat)
            .map_or("", |answer| answer.words.as_str())
    }

    /// The answer to the clarification in `form`: the request a seat's `answer_gm` tool
    /// sends, keyed the same way.
    pub fn answer_request(&self, form: &ClarificationForm) -> Value {
        let words = self.answer_words(form);
        let arguments = json!({"beat": form.beat, "words": words});
        json!({
            "op": "answer_gm",
            "key": format!("answer_gm/{arguments}"),
            "beat": form.beat,
            "words": words.trim(),
        })
    }

    /// The withdrawal of the attempt the clarification in `form` asks about: the request a
    /// seat's `withdraw_attempt` tool sends, keyed the same way.
    pub fn withdraw_request(form: &ClarificationForm) -> Value {
        let arguments = json!({"beat": form.beat});
        json!({
            "op": "withdraw_attempt",
            "key": format!("withdraw_attempt/{arguments}"),
            "beat": form.beat,
        })
    }

    /// Why the question cannot be sent now, if anything stops it. Its count does not: the
    /// table refuses a fourth question in a beat, in its own words.
    pub fn question_unready(&self) -> Option<String> {
        if let Some(sending) = self.sending {
            return Some(sending.act.on_its_way().to_owned());
        }
        self.question
            .words
            .trim()
            .is_empty()
            .then(|| "Write your question for the GM.".to_owned())
    }

    /// Why the answer in `form` cannot be sent now, if anything stops it.
    pub fn answer_unready(&self, form: &ClarificationForm) -> Option<String> {
        if let Some(sending) = self.sending {
            return Some(sending.act.on_its_way().to_owned());
        }
        self.answer_words(form)
            .trim()
            .is_empty()
            .then(|| "Answer the GM in words, or withdraw the attempt.".to_owned())
    }

    /// Send what `form` composes, when nothing stops it.
    fn send(&mut self, form: &Form, table: &Table) {
        let (act, beat, request) = match form {
            Form::Say(say) if self.unready(say).is_none() => {
                self.say_sent.clone_from(&self.draft);
                (Act::Say, say.beat, self.request(say))
            }
            Form::Question(question) if self.question_unready().is_none() => {
                self.question_sent.clone_from(&self.question.words);
                (Act::Ask, question.beat, self.ask_request(question))
            }
            Form::Clarification(clarification) if self.answer_unready(clarification).is_none() => (
                Act::Answer,
                clarification.beat,
                self.answer_request(clarification),
            ),
            _ => return,
        };
        self.dispatch(act, beat, request, table);
    }

    /// Withdraw the attempt the clarification in `form` asks about, unless something the
    /// window sent is on its way.
    fn withdraw(&mut self, form: &ClarificationForm, table: &Table) {
        if self.sending.is_none() {
            self.dispatch(
                Act::Withdraw,
                form.beat,
                Self::withdraw_request(form),
                table,
            );
        }
    }

    fn dispatch(&mut self, act: Act, beat: u64, request: Value, table: &Table) {
        table.send(request);
        self.sending = Some(Sending {
            act,
            beat,
            accepted: false,
        });
        self.refusal = None;
    }

    /// What the table answered to what the window sent. Accepted, its draft is spent, and
    /// what was typed after a say or a question while it was on its way is the next one's;
    /// refused, the draft stays, with the table's words for why.
    pub fn answered(&mut self, answer: Result<String, String>) {
        let Some(sending) = self.sending.take() else {
            return;
        };
        match answer {
            Ok(_) => {
                match sending.act {
                    // Its choices stay while the form shows it on its way: see `say_left`.
                    Act::Say => {
                        self.draft.words = after(&self.draft.words, &self.say_sent.words);
                        self.draft.attempt = after(&self.draft.attempt, &self.say_sent.attempt);
                        self.draft.hidden = after(&self.draft.hidden, &self.say_sent.hidden);
                    }
                    Act::Ask => {
                        self.question.words = after(&self.question.words, &self.question_sent);
                    }
                    Act::Answer | Act::Withdraw => self.answer = None,
                }
                self.refusal = None;
                self.changed += 1;
                // A question leaves the form where it was, for the next. A say, an answer or
                // a withdrawal stays on its way until the table's view moves the form on.
                self.sending = (sending.act != Act::Ask).then_some(Sending {
                    accepted: true,
                    ..sending
                });
                self.keep();
            }
            Err(reason) => self.refusal = Some((sending.act, reason)),
        }
    }

    /// What the table accepted is no longer on its way once the form it was sent from has
    /// moved on.
    fn settle(&mut self, form: &Form) {
        if let Some(sending) = self.sending
            && sending.accepted
        {
            let stays = match form {
                Form::Say(say) => say.beat == sending.beat,
                Form::Clarification(clarification) => clarification.beat == sending.beat,
                _ => false,
            };
            if !(stays && sending.act.of(form)) {
                self.sending = None;
                if sending.act == Act::Say {
                    self.draft = self.say_left();
                    self.keep();
                }
            }
        }
    }

    /// The say's draft once the say the table accepted has gone: what was typed after it,
    /// with the choices that typing needs. Words keep whom they are for, so they are not
    /// sent aloud that were typed as a whisper, and an attempt keeps its two parts. A pass, and
    /// every choice with nothing typed after it, was spent with the say.
    fn say_left(&self) -> Say {
        let draft = &self.draft;
        let words_typed = !draft.words.is_empty();
        let attempts = draft.choice == Some(Choice::Attempt);
        let (attempt, hidden) = if attempts {
            (draft.attempt.clone(), draft.hidden.clone())
        } else {
            Default::default()
        };
        let attempt_typed = !(attempt.is_empty() && hidden.is_empty());
        Say {
            words: draft.words.clone(),
            whisper: words_typed && draft.whisper,
            to: draft.to.clone().filter(|_| words_typed),
            lost: draft.lost.clone().filter(|_| words_typed),
            choice: attempt_typed.then_some(Choice::Attempt),
            attempt,
            hidden,
        }
    }

    /// The seat's drafts as they now stand.
    fn seat(&self) -> Seat {
        // A say the table accepted is kept as what it leaves for the next.
        let say = match self.sending {
            Some(Sending {
                act: Act::Say,
                accepted: true,
                ..
            }) => self.say_left(),
            _ => self.draft.clone(),
        };
        Seat {
            say,
            question: self.question.clone(),
            answer: self
                .answer
                .clone()
                .filter(|answer| !answer.words.is_empty()),
        }
    }

    /// Keep the drafts as they now stand, if they changed.
    fn keep(&mut self) {
        let now = self.seat();
        if now == self.kept {
            return;
        }
        match self.drafts.keep(&now) {
            Ok(()) => {
                self.kept = now;
                self.trouble = None;
            }
            Err(trouble) => self.trouble = Some(trouble),
        }
    }

    /// What the owner pressed, of the controls that change a draft.
    fn press(&mut self, press: &Press) {
        let draft = &mut self.draft;
        match press {
            Press::Aloud => {
                draft.whisper = false;
                draft.lost = None;
            }
            Press::Whisper => draft.whisper = true,
            Press::To(companion) => {
                draft.whisper = true;
                draft.to = Some(companion.clone());
                draft.lost = None;
            }
            Press::Attempt => {
                draft.choice = Some(Choice::Attempt);
                self.focus_next = Some(ATTEMPT_WORDS.to_owned());
            }
            Press::Pass => draft.choice = Some(Choice::Pass),
            Press::Send | Press::Turn | Press::Withdraw => {}
        }
        self.keep();
    }

    /// The table's refusal of what was sent from `form`, while it shows.
    fn refusal_in(&self, form: &Form) -> Option<&str> {
        self.refusal
            .as_ref()
            .filter(|(act, _)| act.of(form))
            .map(|(_, reason)| reason.as_str())
    }

    /// The composer as the window's report gives it: what it shows, in words.
    pub fn report(&self, form: &Form, focus: Option<&str>) -> Value {
        let foot = self.foot(form);
        let (send, ready, status) = match &foot {
            Some(foot) => (
                Some(foot.send),
                Some(foot.ready),
                Some(foot.status.as_str()),
            ),
            None => (None, None, None),
        };
        let attempts = self.draft.choice == Some(Choice::Attempt);
        match form {
            Form::Closed => Value::Null,
            Form::Say(say) => json!({
                "form": "say",
                "title": "Your say",
                "plays": say.pc,
                "beat": say.beat,
                "for": if self.draft.whisper { "whisper" } else { "aloud" },
                "companions": say.companions,
                "to": self.draft.whisper.then(|| self.to(say)).flatten(),
                "lost": self.lost(say).and(self.draft.lost.as_ref()),
                "words": self.draft.words,
                "hears": self.hears(say),
                "choice": self.draft.choice,
                // Each part of the attempt with its field's label, where the form has that field.
                "attempt": (attempts && !say.alone()).then_some(&self.draft.attempt),
                "sees": say.seen_label().filter(|_| attempts),
                "hidden": attempts.then_some(&self.draft.hidden),
                "told": attempts.then(|| say.told_label()),
                "ask": TO_QUESTION,
                "switch": SWITCH_KEY,
                "send": send,
                "ready": ready,
                "status": status,
                "refusal": self.refusal_in(form),
                "trouble": self.trouble,
                "focus": focus,
            }),
            Form::Question(question) => json!({
                "form": "question",
                "title": "Ask the GM",
                "plays": question.pc,
                "beat": question.beat,
                "label": QUESTION_LABEL,
                "words": self.question.words,
                "count": count(question.asked),
                "waits": question.waits,
                "back": question.back,
                "switch": SWITCH_KEY,
                "send": send,
                "ready": ready,
                "status": status,
                "refusal": self.refusal_in(form),
                "trouble": self.trouble,
                "focus": focus,
            }),
            Form::Clarification(clarification) => json!({
                "form": "clarification",
                "title": "The GM asks about your attempt",
                "plays": clarification.pc,
                "beat": clarification.beat,
                "asks": clarification.asks,
                "attempt": clarification.attempt,
                "words": self.answer_words(clarification),
                "withdraw": "Withdraw the attempt",
                "ask": TO_QUESTION,
                "switch": SWITCH_KEY,
                "send": send,
                "ready": ready,
                "status": status,
                "refusal": self.refusal_in(form),
                "trouble": self.trouble,
                "focus": focus,
            }),
            Form::Had(had) | Form::Check(had) => json!({
                "form": if matches!(form, Form::Check(_)) { "check" } else { "had" },
                "title": had.title,
                "plays": had.pc,
                "beat": had.beat,
                "line": had.line,
                "waits": had.waits,
                "ask": had.ask.map(|_| TO_QUESTION),
                "switch": had.ask.map(|_| SWITCH_KEY),
            }),
            Form::Asked(asked) => json!({
                "form": "asked",
                "plays": asked.pc,
                "beat": asked.beat,
                "text": asked.text,
            }),
        }
    }

    /// The foot of a form that sends: its send control's words and whether it sends, and
    /// the line beside it: the table's refusal, else what stops the form being sent, else
    /// how to send it.
    fn foot(&self, form: &Form) -> Option<Foot> {
        let (unready, send, sends) = match form {
            Form::Say(say) => (self.unready(say), "Have your say", SENDS),
            Form::Question(_) => (self.question_unready(), "Ask the GM", ASKS),
            Form::Clarification(clarification) => {
                (self.answer_unready(clarification), "Answer", ANSWERS)
            }
            _ => return None,
        };
        let refusal = self.refusal_in(form);
        let status = match (&self.trouble, refusal, &unready) {
            (Some(trouble), _, _) => format!("The draft cannot be kept: {trouble}"),
            (None, Some(refusal), _) => refusal.to_owned(),
            (None, None, Some(unready)) => unready.clone(),
            (None, None, None) => sends.to_owned(),
        };
        Some(Foot {
            ready: unready.is_none(),
            send: if self.sending.is_some() {
                "Sending\u{2026}"
            } else {
                send
            },
            // A whisper whose companion went waits for the owner, who may not have seen it go.
            warns: self.trouble.is_some()
                || refusal.is_some()
                || matches!(form, Form::Say(say)
                    if self.nobody_to_whisper_to(say) && self.lost(say).as_ref() == Some(&status)),
            status,
        })
    }
}

/// A form's send control and the line beside it.
struct Foot {
    ready: bool,
    send: &'static str,
    status: String,
    /// Whether the line is the table's refusal, a trouble with the drafts or a whisper that
    /// lost its companion.
    warns: bool,
}

/// How many of its questions the seat has asked in the beat, as the form shows it.
fn count(asked: u64) -> String {
    format!("{asked} of {QUESTIONS} asked this beat")
}

/// What a control of the composer does when pressed.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
enum Press {
    Aloud,
    Whisper,
    To(String),
    Attempt,
    Pass,
    /// Turns the composer to a question, or back from it.
    Turn,
    Withdraw,
    Send,
}

/// A field, the box it stands in, the line under the form and the send control, which the
/// composer changes in place as the draft does.
#[derive(Component)]
struct FieldBox(&'static str);
/// The broken outline of the field with this name, in place of its box's edge.
#[derive(Component)]
struct BrokenEdge(&'static str);
/// Where a field's text is typed: as tall as its text, up to [`LINES`].
#[derive(Component)]
pub struct Typed;
#[derive(Component)]
struct Status;
#[derive(Component)]
struct SendButton;
#[derive(Component)]
struct SendLabel;

/// A control of the composer was pressed.
fn pressed(
    activate: On<Activate>,
    presses: Query<&Press>,
    mut composer: ResMut<Composer>,
    table: Res<Table>,
    shown: Res<Shown>,
) {
    let Ok(press) = presses.get(activate.entity) else {
        return;
    };
    let form = composer.form(&shown);
    match (press, &form) {
        (Press::Send, form) => composer.send(form, &table),
        (Press::Turn, form) => composer.switch(form),
        (Press::Withdraw, Form::Clarification(clarification)) => {
            composer.withdraw(clarification, &table);
        }
        (Press::Withdraw, _) => {}
        (press, _) => composer.press(press),
    }
}

/// Ctrl+Enter sends the form that shows, wherever focus is. Enter alone makes a new line in
/// a field. The composer shows it from the next frame.
fn sends_on_ctrl_enter(
    mut chords: Chords,
    mut composer: ResMut<Composer>,
    table: Res<Table>,
    shown: Res<Shown>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    for code in chords.pressed() {
        if matches!(code, KeyCode::Enter | KeyCode::NumpadEnter) {
            let form = composer.form(&shown);
            composer.send(&form, &table);
            redraw.write(RequestRedraw);
        }
    }
}

/// Ctrl+G turns the composer to a question while the table takes one, and back.
/// The composer shows it from the next frame.
fn switches_on_ctrl_g(
    mut chords: Chords,
    mut composer: ResMut<Composer>,
    shown: Res<Shown>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    for code in chords.pressed() {
        if code == KeyCode::KeyG {
            let form = composer.form(&shown);
            composer.switch(&form);
            redraw.write(RequestRedraw);
        }
    }
}

/// Once an answer or a withdrawal is sent, the answer's field takes no keys until the table
/// refuses it or the view moves the form on: the table allows the attempt one clarification,
/// so there is no next answer for them to start, and nothing typed shows that would then
/// vanish. Set after the chords that send, so the next frame's keys find it.
fn holds_answer(composer: Res<Composer>, mut fields: Query<(&Named, &mut TextReadWriteMode)>) {
    let mode = if composer.answer_held() {
        TextReadWriteMode::ReadOnly
    } else {
        TextReadWriteMode::Editable
    };
    for (named, mut field) in &mut fields {
        if named.0 == ANSWER {
            field.set_if_neq(mode);
        }
    }
}

/// The text in each field, as the owner typed it, into the drafts, which are kept. Nothing
/// is taken while an answer or a withdrawal is on its way: the answer's field takes no keys
/// then (see `holds_answer`). A say's or a question's fields are taken, so that what is
/// typed after it while it is on its way starts the next one.
fn collect(
    fields: Query<(&Named, &EditableText)>,
    shown: Res<Shown>,
    mut composer: ResMut<Composer>,
) {
    if composer.answer_held() {
        return;
    }
    let answering = match composer.form(&shown) {
        Form::Clarification(clarification) => Some(clarification.beat),
        _ => None,
    };
    for (named, text) in &fields {
        let value = text.value().to_string();
        let composer = &mut *composer;
        let typed = match (named.0.as_str(), answering) {
            (WORDS, _) => &mut composer.draft.words,
            (ATTEMPT_WORDS, _) => &mut composer.draft.attempt,
            (HIDDEN_WORDS, _) => &mut composer.draft.hidden,
            (QUESTION, _) => &mut composer.question.words,
            (ANSWER, Some(beat)) => {
                let answer = composer.answer.get_or_insert_with(|| Answer {
                    beat,
                    words: String::new(),
                });
                if answer.beat != beat {
                    *answer = Answer {
                        beat,
                        words: String::new(),
                    };
                }
                &mut answer.words
            }
            _ => continue,
        };
        if *typed != value {
            *typed = value;
        }
    }
    composer.keep();
}

/// Make each field as tall as its text takes, once that is laid out, from one line to
/// [`LINES`]. The window draws on until each is.
fn fit_fields(
    mut fields: Query<&mut EditableText, With<Typed>>,
    mut composer: ResMut<Composer>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let mut fitting = false;
    for mut text in &mut fields {
        let lines = text
            .editor
            .try_layout()
            .map(|layout| (layout.len() as f32).clamp(1.0, LINES));
        fitting |= lines.is_none() || text.visible_lines != lines;
        if lines.is_some() && text.visible_lines != lines {
            text.visible_lines = lines;
        }
    }
    if fitting {
        redraw.write(RequestRedraw);
    }
    if composer.fitting != fitting {
        composer.fitting = fitting;
    }
}

/// `text` as it is sent: nothing for one with no words in it.
fn filled(text: &str) -> Option<String> {
    (!text.trim().is_empty()).then(|| text.to_owned())
}

/// What is typed in `typed` after `sent`, the words the table took from its front. Words
/// typed into what was sent, not after it, are kept whole: nothing typed is lost.
fn after(typed: &str, sent: &str) -> String {
    typed.strip_prefix(sent).unwrap_or(typed).to_owned()
}

/// What the composer was last drawn for: its form, what of the drafts changes its shape,
/// how often they changed other than by typing, and the window's look. The text typed does not:
/// it stays in its fields, and a form drawn again takes it from the drafts.
#[derive(PartialEq)]
pub struct Shape {
    form: Form,
    whisper: bool,
    to: Option<String>,
    choice: Option<Choice>,
    changed: u64,
    look: Look,
}

/// Draw the composer again when its form, its shape or the window's look changes, keeping
/// focus on the control that had it. Focus in the journal stays there, with the keys that wait
/// in its field, unless the owner asked for the composer: what the table does never takes a
/// note from the owner's hand. The control they asked for has focus in the same frame, whether
/// the composer is drawn again or not, so what they asked for never takes it later.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
pub fn compose(
    mut commands: Commands,
    shown: Res<Shown>,
    look: Res<Look>,
    mut composer: ResMut<Composer>,
    marks: Res<Marks>,
    faces: Res<Faces>,
    dock: Single<(Entity, &mut Node), With<Dock>>,
    named: Query<(Entity, &Named)>,
    own: Query<(Entity, &Named), With<Typed>>,
    mut typed: Query<&mut EditableText, With<Named>>,
    in_page: crate::journal::InPage,
    mut focus: ResMut<InputFocus>,
    mut drawn: Local<Option<Shape>>,
) {
    composer.keep_asking(&shown);
    let form = composer.form(&shown);
    composer.settle(&form);
    composer.fit(&shown);
    let now = Shape {
        form: form.clone(),
        whisper: composer.draft.whisper,
        to: composer.draft.to.clone(),
        choice: composer.draft.choice,
        changed: composer.changed,
        look: *look,
    };
    // With nobody there to see an attempt, the keys meant for what they would have seen go to
    // its one field, never to the words.
    let alone = matches!(&form, Form::Say(say) if say.alone());
    let in_form = |name: String| match name.as_str() {
        ATTEMPT_WORDS if alone => HIDDEN_WORDS.to_owned(),
        _ => name,
    };
    let asked = composer.focus_next.take().map(in_form);
    // The keys of this frame wait in the field with focus until the frame ends: they are
    // typed into the field that has focus once the composer is drawn.
    let mut waiting = |focus: &InputFocus| {
        focus
            .get()
            .and_then(|entity| typed.get_mut(entity).ok())
            .map(|mut text| std::mem::take(&mut text.pending_edits))
            .unwrap_or_default()
    };
    if drawn.as_ref() == Some(&now) {
        let stands = asked.and_then(|name| named.iter().find(|(_, named)| named.0 == name));
        if let Some((entity, _)) = stands {
            let waiting = waiting(&focus);
            give_focus(entity, waiting, &mut focus, &mut commands);
        }
        return;
    }
    *drawn = Some(now);
    let (dock, mut node) = dock.into_inner();
    let display = if form == Form::Closed {
        Display::None
    } else {
        Display::Flex
    };
    let scale = look.scale();
    let padding = UiRect {
        left: Val::Px(24.0 * scale),
        right: Val::Px(24.0 * scale),
        top: Val::Px(6.0 * scale),
        bottom: Val::Px(14.0 * scale),
    };
    if node.display != display || node.padding != padding {
        node.display = display;
        node.padding = padding;
    }
    let journal_keeps_focus = asked.is_none() && in_page.holds(&focus);
    let focused = asked.or_else(|| {
        focus
            .get()
            .and_then(|entity| named.get(entity).ok())
            .map(|(_, named)| in_form(named.0.clone()))
    });
    // The keys of this frame, and each field as it was, with its caret.
    let waiting = if journal_keeps_focus {
        Vec::new()
    } else {
        waiting(&focus)
    };
    let written: Vec<(String, EditableText)> = own
        .iter()
        .filter_map(|(entity, named)| {
            let mut text = typed.get_mut(entity).ok()?;
            Some((named.0.clone(), std::mem::take(&mut *text)))
        })
        .collect();
    commands.entity(dock).despawn_related::<Children>();
    let mut controls = Vec::new();
    let drawing = Drawing {
        faces: &faces,
        marks: marks.of(look.theme),
        palette: look.theme.palette(),
        scale,
        composer: &composer,
    };
    commands.entity(dock).with_children(|dock| match &form {
        Form::Closed => {}
        Form::Say(say) => drawing.say(dock, say, &mut controls),
        Form::Had(had) => drawing.had(dock, had, drawing.palette.line, &mut controls),
        // Edged as what asks for the owner, while the check waits for the choice.
        Form::Check(had) => drawing.had(dock, had, drawing.palette.open, &mut controls),
        Form::Question(question) => drawing.question(dock, question, &mut controls),
        Form::Clarification(clarification) => {
            drawing.clarification(dock, clarification, &mut controls);
        }
        Form::Asked(asked) => drawing.asked(dock, asked),
    });
    for (name, was) in written {
        if let Some((_, entity)) = controls.iter().find(|(control, _)| *control == name) {
            write_on(*entity, was, &mut commands);
        }
    }
    if journal_keeps_focus {
        return;
    }
    // A form's field has focus when it is drawn, unless a control of it had focus.
    let field = match form {
        Form::Say(_) => Some(WORDS),
        Form::Question(_) => Some(QUESTION),
        Form::Clarification(_) => Some(ANSWER),
        _ => None,
    };
    let wanted = focused
        .filter(|name| controls.iter().any(|(control, _)| control == name))
        .or_else(|| field.map(str::to_owned));
    match controls
        .iter()
        .find(|(name, _)| Some(name) == wanted.as_ref())
    {
        Some((_, entity)) => give_focus(*entity, waiting, &mut focus, &mut commands),
        // What had focus is drawn no more.
        None => focus.clear(),
    }
}

/// Go on in the field `entity`, just drawn, with the caret and the selection it had as `was`,
/// when it holds the same text.
fn write_on(entity: Entity, mut was: EditableText, commands: &mut Commands) {
    // Its lines were laid out for the field before.
    was.editor.set_width(None);
    commands
        .entity(entity)
        .queue(move |mut field: EntityWorldMut| {
            if let Some(mut text) = field.get_mut::<EditableText>()
                && text.value().to_string() == was.value().to_string()
            {
                text.editor = was.editor;
                // Not to the end, where a field that starts with a text has its caret.
                text.pending_edits.clear();
                text.pending_paste = was.pending_paste;
            }
        });
}

/// Give focus to the control `entity`, with the keys `waiting` for it when it is a field.
fn give_focus(
    entity: Entity,
    waiting: Vec<TextEdit>,
    focus: &mut InputFocus,
    commands: &mut Commands,
) {
    focus.set(entity, FocusCause::Navigated);
    if waiting.is_empty() {
        return;
    }
    commands
        .entity(entity)
        .queue(move |mut field: EntityWorldMut| {
            if let Some(mut text) = field.get_mut::<EditableText>() {
                text.pending_edits.extend(waiting);
            }
        });
}

/// The words of the composer marked `Of`, and their colour, which it changes in place.
type Words<'w, 's, Of, Not> =
    Query<'w, 's, (&'static mut Text, &'static mut TextColor), (With<Of>, Without<Not>)>;

/// Change in place what follows the drafts as they are typed: whether the form can be
/// sent, the line under it and which field has focus.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
fn refresh(
    composer: Res<Composer>,
    shown: Res<Shown>,
    look: Res<Look>,
    faces: Res<Faces>,
    focus: Res<InputFocus>,
    named: Query<&Named>,
    mut commands: Commands,
    mut send: Query<(Entity, &mut BackgroundColor, Has<InteractionDisabled>), With<SendButton>>,
    mut label: Words<SendLabel, Status>,
    mut status: Words<Status, SendLabel>,
    mut boxes: Query<(&FieldBox, &mut BorderColor)>,
    mut broken: Query<(&BrokenEdge, &mut ImageNode)>,
) {
    let Some(foot) = composer.foot(&composer.form(&shown)) else {
        return;
    };
    let palette = look.theme.palette();
    for (entity, mut fill, disabled) in &mut send {
        let colour = if foot.ready {
            palette.accent
        } else {
            palette.line
        };
        if fill.0 != colour {
            fill.0 = colour;
        }
        match (foot.ready, disabled) {
            (false, false) => {
                commands.entity(entity).insert(InteractionDisabled);
            }
            (true, true) => {
                commands.entity(entity).remove::<InteractionDisabled>();
            }
            _ => {}
        }
    }
    let words = foot.send;
    let ink = if foot.ready {
        palette.on_accent
    } else {
        palette.soft
    };
    for (mut text, mut colour) in &mut label {
        // Only words that changed are shown in the faces again, not every frame's.
        if text.0 != words && text.0 != faces.shown(words) {
            text.0 = faces.shown(words);
        }
        if colour.0 != ink {
            colour.0 = ink;
        }
    }
    let line = foot.status;
    let tone = if foot.warns {
        palette.accent
    } else {
        palette.soft
    };
    for (mut text, mut colour) in &mut status {
        if text.0 != line && text.0 != faces.shown(&line) {
            text.0 = faces.shown(&line);
        }
        if colour.0 != tone {
            colour.0 = tone;
        }
    }
    let focused = focus
        .get()
        .and_then(|entity| named.get(entity).ok())
        .map(|named| named.0.as_str());
    for (field, mut border) in &mut boxes {
        let edge = if focused == Some(field.0) {
            palette.accent
        } else {
            palette.line
        };
        if border.top != edge {
            *border = BorderColor::all(edge);
        }
    }
    for (field, mut outline) in &mut broken {
        let edge = if focused == Some(field.0) {
            palette.accent
        } else {
            palette.soft
        };
        if outline.color != edge {
            outline.color = edge;
        }
    }
}

/// The faces' sizes and weights in the composer.
const HEAD: Set = Set::new(NAMES, 16.0, 600);
const META: Set = Set::new(TABLE, 11.5, 400);
const CAPS: Set = Set::new(TABLE, 9.5, 700);
const OPTION: Set = Set::new(TABLE, 12.0, 400);
const CHOSEN: Set = Set::new(TABLE, 12.0, 700);
const TYPED: Set = Set::new(TABLE, 14.0, 400);
const NOTE: Set = Set::new(TABLE, 11.5, 400);
const BUTTON: Set = Set::new(TABLE, 13.0, 700);

/// What the composer is drawn with: the theme's marks and colours, the scale of the text
/// size, and the draft.
struct Drawing<'a> {
    /// The shipped faces: every word the composer draws shows in them.
    faces: &'a Faces,
    marks: &'a Drawn,
    palette: &'static Palette,
    scale: f32,
    composer: &'a Composer,
}

impl Drawing<'_> {
    /// `size` logical pixels at the text size.
    fn px(&self, size: impl Into<f64>) -> Val {
        Val::Px((size.into() as f32) * self.scale)
    }

    fn text(&self, parent: &mut ChildSpawnerCommands, set: Set, colour: Color, words: &str) {
        parent.spawn((
            Text::new(self.faces.shown(words)),
            set.scaled(self.scale).font(),
            TextColor(colour),
            LineHeight::RelativeToFont(1.35),
            Pickable::IGNORE,
        ));
    }

    fn caps(&self, parent: &mut ChildSpawnerCommands, words: &str) {
        parent.spawn((
            Text::new(self.faces.shown(&words.to_uppercase())),
            CAPS.scaled(self.scale).font(),
            TextColor(self.palette.soft),
            bevy::text::LetterSpacing::Px(0.8 * self.scale),
            Pickable::IGNORE,
        ));
    }

    fn image(&self, parent: &mut ChildSpawnerCommands, image: Handle<Image>, size: f32) {
        parent.spawn((
            ImageNode::new(image),
            Node {
                width: self.px(size),
                height: self.px(size),
                flex_shrink: 0.0,
                ..default()
            },
            Pickable::IGNORE,
        ));
    }

    /// The card the composer's form stands on, edged in `edge`.
    fn card<'a>(&self, dock: &'a mut ChildSpawnerCommands, edge: Color) -> EntityCommands<'a> {
        let palette = self.palette;
        dock.spawn((
            Node {
                width: percent(100),
                max_width: self.px(MEASURE),
                flex_direction: FlexDirection::Column,
                row_gap: self.px(7),
                padding: UiRect::axes(self.px(12), self.px(9)),
                border: UiRect::all(self.px(1.5)),
                border_radius: BorderRadius::all(self.px(10)),
                ..default()
            },
            BackgroundColor(palette.card),
            BorderColor::all(edge),
            TabGroup::default(),
        ))
    }

    /// The form's head: its mark, the title, the PC the window plays and the beat, for a say who
    /// `hears` it, and what stands at its `right`.
    #[allow(clippy::too_many_arguments)]
    fn head(
        &self,
        card: &mut ChildSpawnerCommands,
        mark: Handle<Image>,
        title: &str,
        pc: &str,
        beat: Option<u64>,
        hears: Option<&str>,
        right: impl FnOnce(&mut ChildSpawnerCommands),
    ) {
        let palette = self.palette;
        card.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: self.px(10),
            ..default()
        })
        .with_children(|head| {
            self.image(head, mark, 20.0);
            self.text(head, HEAD, palette.ink, title);
            let meta = match beat {
                Some(beat) => format!("{pc} \u{b7} beat {beat}"),
                None => pc.to_owned(),
            };
            self.text(head, META, palette.soft, &meta);
            // Beside it, who will hear the words; it takes a second line where it has no room.
            head.spawn(Node {
                flex_grow: 1.0,
                flex_basis: self.px(0),
                ..default()
            })
            .with_children(|room| {
                if let Some(hears) = hears {
                    self.text(room, META, palette.soft, hears);
                }
            });
            right(head);
        });
    }

    /// A row of options, one of them chosen.
    fn segments(
        &self,
        parent: &mut ChildSpawnerCommands,
        options: &[(String, &str, Press, bool)],
        tab: i32,
        controls: &mut Vec<(String, Entity)>,
    ) {
        let palette = self.palette;
        parent
            .spawn((
                Node {
                    column_gap: self.px(2),
                    padding: UiRect::all(self.px(2)),
                    border: UiRect::all(self.px(1)),
                    border_radius: BorderRadius::all(self.px(8)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(palette.field),
                BorderColor::all(palette.line),
            ))
            .with_children(|row| {
                for (index, (name, words, press, chosen)) in options.iter().enumerate() {
                    let (fill, set, ink) = if *chosen {
                        (palette.accent, CHOSEN, palette.on_accent)
                    } else {
                        (Color::NONE, OPTION, palette.soft)
                    };
                    let id = row
                        .spawn((
                            Named(name.clone()),
                            press.clone(),
                            Pressable,
                            TabIndex(tab + index as i32),
                            Node {
                                padding: UiRect::axes(self.px(10), self.px(4)),
                                border_radius: BorderRadius::all(self.px(6)),
                                ..default()
                            },
                            BackgroundColor(fill),
                        ))
                        .with_children(|option| self.text(option, set, ink, words))
                        .id();
                    controls.push((name.clone(), id));
                }
            });
    }

    /// A field to type into, under its label, with what was typed so far. One that only the GM
    /// is told has a broken outline.
    fn field(
        &self,
        parent: &mut ChildSpawnerCommands,
        name: &'static str,
        label: &str,
        typed: &str,
        tab: i32,
        controls: &mut Vec<(String, Entity)>,
    ) {
        let palette = self.palette;
        let broken = name == HIDDEN_WORDS;
        let mut field = parent.spawn((
            Node {
                flex_grow: 1.0,
                flex_basis: self.px(0),
                min_width: self.px(0),
                flex_direction: FlexDirection::Column,
                row_gap: self.px(3),
                padding: UiRect::axes(self.px(10), self.px(6)),
                border: UiRect::all(self.px(1)),
                border_radius: BorderRadius::all(self.px(7)),
                ..default()
            },
            BackgroundColor(palette.field),
        ));
        if !broken {
            field.insert((FieldBox(name), BorderColor::all(palette.line)));
        }
        field.with_children(|field| {
            if broken {
                self.broken_edge(field, name);
            }
            self.caps(field, label);
            let id = field
                .spawn((
                    Named(name.to_owned()),
                    Typed,
                    TextInput,
                    TabIndex(tab),
                    EditableText {
                        allow_newlines: true,
                        visible_lines: Some(1.0),
                        // The window sleeps between events, so a blinking caret would
                        // change only when something else woke it: it stays lit.
                        cursor_blink_period: Duration::MAX,
                        ..EditableText::new(typed)
                    },
                    TYPED.scaled(self.scale).font(),
                    TextColor(palette.ink),
                    TextCursorStyle {
                        color: palette.accent,
                        selection_color: palette.line,
                        ..default()
                    },
                    LineHeight::RelativeToFont(1.35),
                    Node {
                        width: percent(100),
                        ..default()
                    },
                ))
                .id();
            controls.push((name.to_owned(), id));
        });
    }

    /// The broken outline of the field `name`, over the edge of its box.
    fn broken_edge(&self, field: &mut ChildSpawnerCommands, name: &'static str) {
        field.spawn((
            BrokenEdge(name),
            crate::draw::dashes(self.marks.outline.clone(), self.palette.soft),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                bottom: px(0),
                ..default()
            },
            Pickable::IGNORE,
        ));
    }

    /// A line of the composer's own words, with a mark before it.
    fn note(&self, parent: &mut ChildSpawnerCommands, mark: Handle<Image>, words: &str) {
        let palette = self.palette;
        parent
            .spawn(Node {
                align_items: AlignItems::Center,
                column_gap: self.px(6),
                ..default()
            })
            .with_children(|row| {
                self.image(row, mark, 11.0);
                self.text(row, NOTE, palette.soft, words);
            });
    }

    fn say(
        &self,
        dock: &mut ChildSpawnerCommands,
        form: &SayForm,
        controls: &mut Vec<(String, Entity)>,
    ) {
        let palette = self.palette;
        let draft = &self.composer.draft;
        let first = first_name(&form.pc);
        // Edged as what asks for the owner, while the say is theirs to have.
        self.card(dock, palette.open).with_children(|card| {
            let token = self.marks.token(Who::Pc(0));
            let hears = self.composer.hears(form);
            let beat = Some(form.beat);
            self.head(
                card,
                token,
                "Your say",
                &form.pc,
                beat,
                Some(&hears),
                |head| {
                    // With nobody there, only a whisper that lost its companion is offered the
                    // choice, which it waits for.
                    if form.alone() && !draft.whisper {
                        return;
                    }
                    let options = [
                        (ALOUD.to_owned(), "Aloud", Press::Aloud, !draft.whisper),
                        (
                            WHISPER.to_owned(),
                            "Whisper to\u{2026}",
                            Press::Whisper,
                            draft.whisper,
                        ),
                    ];
                    self.segments(head, &options, 1, controls);
                },
            );
            if draft.whisper && !form.alone() {
                card.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(10),
                    ..default()
                })
                .with_children(|row| {
                    self.caps(row, "Whisper to");
                    let options: Vec<(String, &str, Press, bool)> = form
                        .companions
                        .iter()
                        .map(|companion| {
                            (
                                to(companion),
                                companion.as_str(),
                                Press::To(companion.clone()),
                                draft.to.as_ref() == Some(companion),
                            )
                        })
                        .collect();
                    self.segments(row, &options, 3, controls);
                });
            }
            let label = "Words \u{b7} optional";
            // In a row of its own: a field takes the width its row leaves it.
            card.spawn(Node::default()).with_children(|row| {
                self.field(row, WORDS, label, &draft.words, 10, controls);
            });
            card.spawn(Node {
                column_gap: self.px(8),
                align_items: if draft.choice == Some(Choice::Attempt) {
                    AlignItems::FlexStart
                } else {
                    AlignItems::Center
                },
                ..default()
            })
            .with_children(|row| {
                let chosen = |choice| draft.choice == Some(choice);
                let options = [
                    (
                        ATTEMPT.to_owned(),
                        "Attempt",
                        Press::Attempt,
                        chosen(Choice::Attempt),
                    ),
                    (PASS.to_owned(), "Pass", Press::Pass, chosen(Choice::Pass)),
                ];
                self.segments(row, &options, 20, controls);
                match draft.choice {
                    Some(Choice::Attempt) => {
                        if let Some(label) = form.seen_label() {
                            let seen = &draft.attempt;
                            self.field(row, ATTEMPT_WORDS, &label, seen, 22, controls);
                        }
                        let (label, told) = (form.told_label(), &draft.hidden);
                        self.field(row, HIDDEN_WORDS, label, told, 23, controls);
                    }
                    Some(Choice::Pass) => self.text(
                        row,
                        OPTION,
                        palette.ink,
                        &format!("{first} attempts nothing this beat. Only the GM is told."),
                    ),
                    None => self.text(
                        row,
                        OPTION,
                        palette.soft,
                        "A say ends with an attempt or a pass.",
                    ),
                }
            });
            self.foot(
                card,
                &Form::Say(form.clone()),
                |left, controls| self.to_question(left, controls),
                None,
                controls,
            );
        });
    }

    /// The control that turns the composer to a question, with its chord.
    fn to_question(&self, parent: &mut ChildSpawnerCommands, controls: &mut Vec<(String, Entity)>) {
        let question = self.marks.question.clone();
        let colour = self.palette.question;
        self.outlined(
            parent,
            ASK,
            Press::Turn,
            colour,
            Some(question),
            TO_QUESTION,
            controls,
        );
    }

    /// A control outlined in `colour`, with `mark` before its words, and the chord that turns
    /// the composer after them when it turns it.
    #[allow(clippy::too_many_arguments)]
    fn outlined(
        &self,
        parent: &mut ChildSpawnerCommands,
        name: &str,
        press: Press,
        colour: Color,
        mark: Option<Handle<Image>>,
        words: &str,
        controls: &mut Vec<(String, Entity)>,
    ) {
        let palette = self.palette;
        let turns = press == Press::Turn;
        let id = parent
            .spawn((
                Named(name.to_owned()),
                press,
                Pressable,
                Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(6),
                    // One length, which grows by the text size's factor. A height added up from
                    // the text, the padding and the outline, each laid on whole pixels, does not.
                    height: self.px(29),
                    padding: UiRect::horizontal(self.px(10)),
                    border: UiRect::all(self.px(1.5)),
                    border_radius: BorderRadius::all(self.px(7)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BorderColor::all(colour),
            ))
            // Pressing it leaves focus where it was, until the form it turns to takes it.
            .observe(|mut acquire: On<AcquireFocus>| acquire.propagate(false))
            .with_children(|button| {
                if let Some(mark) = mark {
                    self.image(button, mark, 12.0);
                }
                self.text(button, CHOSEN, colour, words);
                if turns {
                    self.text(button, META, palette.soft, SWITCH_KEY);
                }
            })
            .id();
        controls.push((name.to_owned(), id));
    }

    /// The foot of `form`, which sends: `left`'s control, the line beside it, `count` when
    /// given, and the send control.
    fn foot(
        &self,
        card: &mut ChildSpawnerCommands,
        form: &Form,
        left: impl FnOnce(&mut ChildSpawnerCommands, &mut Vec<(String, Entity)>),
        count: Option<String>,
        controls: &mut Vec<(String, Entity)>,
    ) {
        let palette = self.palette;
        let Some(foot) = self.composer.foot(form) else {
            return;
        };
        card.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: self.px(12),
            ..default()
        })
        .with_children(|row| {
            left(row, controls);
            row.spawn((
                Status,
                Text::new(self.faces.shown(&foot.status)),
                NOTE.scaled(self.scale).font(),
                TextColor(palette.soft),
                LineHeight::RelativeToFont(1.35),
                Node {
                    flex_grow: 1.0,
                    flex_basis: self.px(0),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            if let Some(count) = count {
                row.spawn((
                    Text::new(self.faces.shown(&count)),
                    NOTE.scaled(self.scale).font(),
                    TextColor(palette.soft),
                    Node {
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            }
            let id = row
                .spawn((
                    Named(SEND.to_owned()),
                    Press::Send,
                    SendButton,
                    Pressable,
                    InteractionDisabled,
                    Node {
                        padding: UiRect::axes(self.px(14), self.px(7)),
                        border_radius: BorderRadius::all(self.px(7)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BackgroundColor(palette.line),
                ))
                // Pressing it sends; it leaves focus where it was, so the owner types on
                // after a refusal.
                .observe(|mut acquire: On<AcquireFocus>| acquire.propagate(false))
                .with_children(|button| {
                    button.spawn((
                        SendLabel,
                        Text::new(self.faces.shown(foot.send)),
                        BUTTON.scaled(self.scale).font(),
                        TextColor(palette.soft),
                        Pickable::IGNORE,
                    ));
                })
                .id();
            controls.push((SEND.to_owned(), id));
        });
    }

    /// A question for the GM: its words, the count of the seat's questions in the beat and the
    /// way back to the form it was turned from.
    fn question(
        &self,
        dock: &mut ChildSpawnerCommands,
        form: &QuestionForm,
        controls: &mut Vec<(String, Entity)>,
    ) {
        let palette = self.palette;
        self.card(dock, palette.question).with_children(|card| {
            let mark = self.marks.question.clone();
            let beat = Some(form.beat);
            self.head(card, mark, "Ask the GM", &form.pc, beat, None, |_| {});
            for wait in &form.waits {
                self.note(card, self.marks.waiting.clone(), wait);
            }
            self.field(
                card,
                QUESTION,
                QUESTION_LABEL,
                &self.composer.question.words,
                10,
                controls,
            );
            self.foot(
                card,
                &Form::Question(form.clone()),
                |left, controls| {
                    self.outlined(
                        left,
                        BACK,
                        Press::Turn,
                        palette.soft,
                        None,
                        form.back,
                        controls,
                    );
                },
                Some(count(form.asked)),
                controls,
            );
        });
    }

    /// The answer to the GM's clarification of the seat's attempt, with its withdrawal.
    fn clarification(
        &self,
        dock: &mut ChildSpawnerCommands,
        form: &ClarificationForm,
        controls: &mut Vec<(String, Entity)>,
    ) {
        let palette = self.palette;
        // Edged as what asks for the owner.
        self.card(dock, palette.open).with_children(|card| {
            let token = self.marks.token(Who::Pc(0));
            let title = "The GM asks about your attempt";
            let beat = Some(form.beat);
            self.head(card, token, title, &form.pc, beat, None, |head| {
                self.to_question(head, controls);
            });
            card.spawn(Node {
                align_items: AlignItems::FlexStart,
                column_gap: self.px(6),
                ..default()
            })
            .with_children(|row| {
                self.image(row, self.marks.question.clone(), 11.0);
                row.spawn((
                    Text::new(
                        self.faces
                            .shown(&format!("The GM asks: \u{201c}{}\u{201d}", form.asks)),
                    ),
                    NOTE.scaled(self.scale).font(),
                    TextColor(palette.ink),
                    LineHeight::RelativeToFont(1.35),
                    Node {
                        flex_grow: 1.0,
                        flex_basis: self.px(0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            });
            let answer = self.composer.answer_words(form);
            self.field(card, ANSWER, "Your answer", answer, 10, controls);
            self.foot(
                card,
                &Form::Clarification(form.clone()),
                |left, controls| {
                    let mark = Some(self.marks.withdrawal.clone());
                    let words = "Withdraw the attempt";
                    self.outlined(
                        left,
                        WITHDRAW,
                        Press::Withdraw,
                        palette.soft,
                        mark,
                        words,
                        controls,
                    );
                },
                None,
                controls,
            );
        });
    }

    fn had(
        &self,
        dock: &mut ChildSpawnerCommands,
        had: &Had,
        edge: Color,
        controls: &mut Vec<(String, Entity)>,
    ) {
        let palette = self.palette;
        self.card(dock, edge).with_children(|card| {
            let token = self.marks.token(Who::Pc(0));
            self.head(card, token, &had.title, &had.pc, had.beat, None, |head| {
                if had.ask.is_some() {
                    self.to_question(head, controls);
                }
            });
            // What the table waits for stands first and strongest, with what follows for the
            // owner beside it, as the board draws them.
            let mut waits = had.waits.iter();
            card.spawn(Node {
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                column_gap: self.px(8),
                row_gap: self.px(4),
                ..default()
            })
            .with_children(|row| {
                if let Some(first) = waits.next() {
                    row.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: self.px(6),
                        ..default()
                    })
                    .with_children(|first_wait| {
                        self.image(first_wait, self.marks.waiting.clone(), 11.0);
                        self.text(first_wait, CHOSEN, palette.ink, first);
                    });
                }
                if let Some(line) = &had.line {
                    self.text(row, NOTE, palette.soft, line);
                }
            });
            for wait in waits {
                self.note(card, self.marks.waiting.clone(), wait);
            }
        });
    }

    fn asked(&self, dock: &mut ChildSpawnerCommands, asked: &Asked) {
        let palette = self.palette;
        self.card(dock, palette.open).with_children(|card| {
            let token = self.marks.token(Who::Pc(0));
            self.head(
                card,
                token,
                "Asked of you",
                &asked.pc,
                Some(asked.beat),
                None,
                |_| {},
            );
            self.text(card, NOTE, palette.ink, &asked.text);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::Heard;
    use bevy::input::keyboard::KeyboardInput;

    /// The window's seat, Ilse, as the table shows it in beat 4 with `said` having had their
    /// say, her attempt `ilse` in it, if any, and something of hers owed when `pending`.
    fn shown(said: &[&str], ilse: Value, pending: bool) -> Shown {
        shown_of(view(said, ilse, pending))
    }

    /// What Ilse is shown of beat `number` with `said` having had their say.
    fn beat(number: u64, said: &[&str]) -> Value {
        let party = ["Ilse Varrow", "Garrow Teague", "Maren Esk"]
            .map(|pc| json!({"name": pc, "said": said.contains(&pc)}));
        json!({"number": number, "party": party})
    }

    /// Ilse's say owed in beat 4, with the companions `there`.
    fn beside(there: &[&str]) -> Shown {
        let mut view = view(&[], Value::Null, true);
        let mut hearers = there.to_vec();
        hearers.push("the GM");
        view["hearers"] = json!(hearers);
        for shown in view["beat"]["party"].as_array_mut().unwrap() {
            let name = shown["name"].as_str().unwrap();
            if name != "Ilse Varrow" && !there.contains(&name) {
                shown.as_object_mut().unwrap().remove("said");
            }
        }
        shown_of(view)
    }

    /// What `view` shows the window.
    fn shown_of(view: Value) -> Shown {
        let mut shown = Shown::default();
        shown.hear(Heard::Seat(Box::new(serde_json::from_value(view).unwrap())));
        shown
    }

    /// The view `shown` gives the window.
    fn view(said: &[&str], ilse: Value, pending: bool) -> Value {
        let mut beat = beat(4, said);
        if !ilse.is_null() {
            beat["attempt"] = ilse;
        }
        json!({
            "scene": "The Night at Sallow Mill",
            "pc": "Ilse Varrow",
            "gm": false,
            "hearers": ["Garrow Teague", "Maren Esk", "the GM"],
            "history": [],
            "pending": pending.then(|| json!({"revision": 7, "question": "Your say in beat 4: your words, if any, then an attempt or a pass.", "options": []})),
            "ended": false,
            "notes": [],
            "beat": beat,
            "questions": {"beat": 4, "asked": 0, "waiting": []},
        })
    }

    fn composer(folder: &std::path::Path) -> Composer {
        Composer::new(Drafts::new(&folder.join("free-play.drafts"), "Ilse Varrow"))
    }

    fn say_form(shown: &Shown) -> SayForm {
        match Form::of(shown, None) {
            Form::Say(form) => form,
            other => panic!("Not the say's form: {other:?}"),
        }
    }

    #[test]
    fn a_character_alone_is_told_that_the_gm_alone_hears_and_sees_them() {
        let folder = tempfile::tempdir().unwrap();
        let mut view = view(&[], Value::Null, true);
        view["hearers"] = json!(["the GM"]);
        let form = say_form(&shown_of(view));
        let mut composer = composer(folder.path());
        composer.press(&Press::Attempt);
        assert_eq!(form.companions, Vec::<String>::new());
        assert_eq!(composer.hears(&form), "heard by the GM");
        let report = composer.report(&Form::Say(form), None);
        assert_eq!(report["attempt"], Value::Null, "One field");
        assert_eq!(
            report["told"],
            "What you attempt \u{b7} only the GM is told"
        );
    }

    #[test]
    fn the_say_cannot_be_sent_until_an_attempt_or_a_pass_is_chosen_and_says_who_hears_the_words() {
        let folder = tempfile::tempdir().unwrap();
        let shown = shown(&["Maren Esk"], Value::Null, true);
        let form = say_form(&shown);
        assert_eq!(form.companions, ["Garrow Teague", "Maren Esk"]);
        let mut composer = composer(folder.path());
        composer.draft.words = "Who else is awake?".to_owned();
        assert_eq!(
            composer.unready(&form).as_deref(),
            Some("Choose an attempt or a pass.")
        );
        assert_eq!(
            composer.hears(&form),
            "heard by Garrow Teague, Maren Esk and the GM"
        );

        composer.press(&Press::Attempt);
        assert_eq!(
            composer.unready(&form).as_deref(),
            Some("Say what Ilse attempts.")
        );
        composer.draft.attempt = "   ".to_owned();
        assert_eq!(
            composer.unready(&form).as_deref(),
            Some("Say what Ilse attempts.")
        );
        composer.draft.attempt = "Watches her face.".to_owned();
        assert_eq!(composer.unready(&form), None);

        composer.press(&Press::Whisper);
        assert_eq!(
            composer.unready(&form).as_deref(),
            Some("Choose whom you whisper to."),
            "A whisper waits for the companion it is for"
        );
        assert_eq!(composer.hears(&form), "Choose whom you whisper to.");
        composer.press(&Press::To("Garrow Teague".to_owned()));
        assert_eq!(composer.unready(&form), None);
        assert_eq!(
            composer.hears(&form),
            "heard by Garrow Teague and the GM alone"
        );

        // A companion kept with an earlier draft who is not here is not chosen.
        composer.draft.to = Some("Odile Fenn".to_owned());
        assert_eq!(
            composer.unready(&form).as_deref(),
            Some("Choose whom you whisper to.")
        );
        composer.press(&Press::Pass);
        composer.press(&Press::To("Garrow Teague".to_owned()));
        assert_eq!(composer.unready(&form), None, "A pass needs no attempt");
    }

    #[test]
    fn an_attempt_needs_one_of_its_two_parts_and_is_sent_in_those_it_has() {
        let folder = tempfile::tempdir().unwrap();
        let form = say_form(&beside(&["Garrow Teague", "Maren Esk"]));
        let mut composer = composer(folder.path());
        composer.press(&Press::Attempt);
        let sent = |composer: &Composer, form: &SayForm| {
            let request = composer.request(form);
            [request["attempt"].clone(), request["hidden"].clone()]
        };
        for (attempt, hidden) in [
            ("Walks up to him.", ""),
            ("", "Reaches for the coil."),
            ("Walks up to him.", "Reaches for the coil."),
        ] {
            composer.draft.attempt = attempt.to_owned();
            composer.draft.hidden = hidden.to_owned();
            assert_eq!(composer.unready(&form), None, "{attempt:?} {hidden:?}");
            let parts = [attempt, hidden].map(|part| json!(filled(part)));
            assert_eq!(sent(&composer, &form), parts);
        }
        // Blank, neither is one.
        composer.draft.attempt = " \n".to_owned();
        composer.draft.hidden = " ".to_owned();
        assert_eq!(
            composer.unready(&form).as_deref(),
            Some("Say what Ilse attempts.")
        );
        // Passed, the parts stay in the draft, and none is sent.
        composer.draft.hidden = "Reaches for the coil.".to_owned();
        composer.press(&Press::Pass);
        assert_eq!(sent(&composer, &form), [Value::Null, Value::Null]);
        assert_eq!(composer.draft.hidden, "Reaches for the coil.");

        // The field for what they see names them, and more than two together.
        let label = |there: &[&str]| say_form(&beside(there)).seen_label();
        assert_eq!(
            label(&["Maren Esk"]).as_deref(),
            Some("What Maren sees you do")
        );
        assert_eq!(
            label(&["Garrow Teague", "Maren Esk"]).as_deref(),
            Some("What Garrow and Maren see you do")
        );
        assert_eq!(
            label(&["Garrow Teague", "Maren Esk", "Odile Fenn"]).as_deref(),
            Some("What your companions here see you do")
        );
        assert_eq!(label(&[]), None);

        // While she hides, it says nothing of who sees her, whoever is there.
        let hiding = |there: &[&str]| {
            let mut form = say_form(&beside(there));
            form.in_secret = true;
            form.seen_label()
        };
        for there in [&["Maren Esk"][..], &["Garrow Teague", "Maren Esk"]] {
            assert_eq!(hiding(there).as_deref(), Some("What can be seen of it"));
        }
        assert_eq!(hiding(&[]), None);
    }

    #[test]
    fn the_window_sends_the_request_a_seat_s_say_tool_sends() {
        let folder = tempfile::tempdir().unwrap();
        let shown = shown(&["Garrow Teague", "Maren Esk"], Value::Null, true);
        let form = say_form(&shown);
        let mut composer = composer(folder.path());
        composer.draft = Say {
            words: "Line one\nline two".to_owned(),
            whisper: true,
            to: Some("Garrow Teague".to_owned()),
            choice: Some(Choice::Attempt),
            attempt: "Climbs.".to_owned(),
            hidden: "Looks for the lamp.".to_owned(),
            ..Say::default()
        };
        // The bridge keys a say by its tool's arguments (`table/src/bridge.rs`).
        let arguments = json!({"beat": 4, "words": "Line one\nline two", "to": "Garrow Teague", "attempt": "Climbs.", "hidden": "Looks for the lamp."});
        assert_eq!(
            composer.request(&form),
            json!({"op": "say", "key": format!("say/{arguments}"), "beat": 4,
                   "words": "Line one\nline two", "to": "Garrow Teague", "attempt": "Climbs.",
                   "hidden": "Looks for the lamp.", "pass": false})
        );
        // A pass sends no attempt, and words left empty go to nobody.
        composer.draft.choice = Some(Choice::Pass);
        composer.draft.words = " \n".to_owned();
        let arguments = json!({"beat": 4, "pass": true});
        assert_eq!(
            composer.request(&form),
            json!({"op": "say", "key": format!("say/{arguments}"), "beat": 4,
                   "words": null, "to": null, "attempt": null, "hidden": null, "pass": true})
        );
    }

    #[test]
    fn a_refusal_is_shown_in_the_table_s_words_and_keeps_the_draft_and_an_accepted_say_spends_it() {
        let folder = tempfile::tempdir().unwrap();
        let shown = shown(&["Garrow Teague", "Maren Esk"], Value::Null, true);
        let form = say_form(&shown);
        let mut composer = composer(folder.path());
        composer.draft = Say {
            words: "Who else is awake?".to_owned(),
            choice: Some(Choice::Pass),
            ..Say::default()
        };
        composer.keep();
        composer.sending = Some(sent(Act::Say));
        assert!(
            composer.unready(&form).is_some(),
            "A say on its way is not sent again"
        );
        let refused = "Beat 4 has closed. Beat 5 is open: have your say in it.";
        composer.answered(Err(refused.to_owned()));
        let report = composer.report(&Form::Say(form.clone()), None);
        assert_eq!(report["refusal"], refused);
        assert_eq!(
            report["status"], refused,
            "The refusal stands under the form"
        );
        assert_eq!(report["words"], "Who else is awake?", "The draft stays");
        assert_eq!(report["ready"], true, "It can be sent again");
        let kept = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
        assert_eq!(kept.seat().unwrap().say, composer.draft);

        composer.sending = Some(sent(Act::Say));
        composer.say_sent = composer.draft.clone();
        composer.answered(Ok("Said in beat 4.".to_owned()));
        assert_eq!(kept.seat().unwrap(), Seat::default(), "Nothing is kept");
        assert!(composer.sending(), "Until the view shows the say");
        composer.settle(&Form::Say(form));
        assert!(composer.sending());
        composer.settle(&Form::of(&shown_had(), None));
        assert!(!composer.sending());
        assert_eq!(composer.draft, Say::default(), "The say is spent");
    }

    #[test]
    fn an_accepted_private_attempt_with_nothing_typed_after_it_is_spent_whole() {
        let folder = tempfile::tempdir().unwrap();
        let mut composer = composer(folder.path());
        composer.draft = Say {
            words: "Keep watch.".to_owned(),
            whisper: true,
            to: Some("Maren Esk".to_owned()),
            choice: Some(Choice::Attempt),
            attempt: "Reads the ferryman.".to_owned(),
            hidden: "Keeps a hand on the silver.".to_owned(),
            ..Say::default()
        };
        composer.sending = Some(sent(Act::Say));
        composer.say_sent = composer.draft.clone();
        composer.answered(Ok("Said in beat 4.".to_owned()));
        let kept = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
        assert_eq!(kept.seat().unwrap(), Seat::default(), "Nothing is kept");
        composer.settle(&Form::of(&shown_had(), None));
        assert_eq!(composer.draft, Say::default(), "Not whom, nor the attempt");
    }

    /// What the window sent in beat 4, before the table answered.
    fn sent(act: Act) -> Sending {
        Sending {
            act,
            beat: 4,
            accepted: false,
        }
    }

    fn shown_had() -> Shown {
        shown(&["Ilse Varrow", "Maren Esk"], Value::Null, false)
    }

    #[test]
    fn from_the_say_until_the_next_beat_opens_the_composer_says_that_the_table_waits_for_the_others()
     {
        let folder = tempfile::tempdir().unwrap();
        let had = match Form::of(&shown_had(), None) {
            Form::Had(had) => had,
            other => panic!("{other:?}"),
        };
        assert_eq!(had.title, "You have had your say");
        assert_eq!(had.waits, ["Waiting for the others."]);
        assert_eq!(
            had.line.as_deref(),
            Some("One say each beat: your next is in beat 5.")
        );
        // The same once every companion has had theirs, while her attempt waits for the GM and
        // once it is resolved or withdrawn: nothing of it tells how far the others have come.
        let everyone = &["Garrow Teague", "Ilse Varrow", "Maren Esk"];
        for later in [
            shown(everyone, Value::Null, false),
            resolving(),
            resolved(),
            shown(everyone, withdrawn(), false),
        ] {
            assert_eq!(Form::of(&later, None), Form::Had(had.clone()));
        }
        let report = composer(folder.path()).report(&Form::Had(had), None);
        assert_eq!(
            report,
            json!({"form": "had", "title": "You have had your say", "plays": "Ilse Varrow",
                "beat": 4, "line": "One say each beat: your next is in beat 5.",
                "waits": ["Waiting for the others."], "ask": "Ask the GM a question",
                "switch": "Ctrl+G"}),
            "No list of the beat's attempts"
        );
    }

    /// The open beat 4, in which Ilse owes her say and has asked `asked` questions.
    fn asking_shown(asked: u64) -> Shown {
        let mut view = view(&["Maren Esk"], Value::Null, true);
        view["questions"] = json!({"beat": 4, "asked": asked, "waiting": []});
        shown_of(view)
    }

    fn question_form(form: Form) -> QuestionForm {
        match form {
            Form::Question(question) => question,
            other => panic!("Not the question's form: {other:?}"),
        }
    }

    fn clarification_form(form: Form) -> ClarificationForm {
        match form {
            Form::Clarification(clarification) => clarification,
            other => panic!("Not the clarification's form: {other:?}"),
        }
    }

    #[test]
    fn the_composer_turns_to_a_question_and_back_and_each_form_keeps_its_draft() {
        let folder = tempfile::tempdir().unwrap();
        let shown = asking_shown(1);
        let mut composer = composer(folder.path());
        composer.draft = Say {
            words: "Who else is awake?".to_owned(),
            choice: Some(Choice::Pass),
            ..Say::default()
        };
        let say = composer.form(&shown);
        assert!(matches!(say, Form::Say(_)), "{say:?}");
        composer.switch(&say);
        let question = question_form(composer.form(&shown));
        assert_eq!(question.asked, 1);
        let report = composer.report(&Form::Question(question.clone()), None);
        assert_eq!(report["title"], "Ask the GM");
        assert_eq!(
            report["label"],
            "Your question \u{b7} only you and the GM will see it"
        );
        assert_eq!(
            report["for"],
            Value::Null,
            "Nobody chooses who sees a question"
        );
        assert_eq!(report["count"], "1 of 3 asked this beat");
        assert_eq!(report["back"], "Back to your say");
        assert_eq!(report["switch"], "Ctrl+G");
        assert_eq!(report["ready"], false);
        assert_eq!(report["status"], "Write your question for the GM.");
        assert_eq!(
            report["waits"],
            json!([]),
            "The stream shows them while the say is owed"
        );

        composer.question.words = "Is her sleeve wet from the race?".to_owned();
        composer.keep();
        let report = composer.report(&Form::Question(question.clone()), None);
        assert_eq!(report["ready"], true);
        assert_eq!(report["status"], ASKS);
        assert_eq!(report["send"], "Ask the GM");

        // Back to the say, as it was; then to the question, as it was.
        composer.switch(&Form::Question(question));
        assert_eq!(composer.form(&shown), say, "Back to the say");
        assert_eq!(composer.draft.words, "Who else is awake?");
        assert_eq!(composer.draft.choice, Some(Choice::Pass));
        composer.switch(&say);
        assert_eq!(
            composer.question,
            Question {
                words: "Is her sleeve wet from the race?".to_owned(),
            }
        );
        let kept = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
        let kept = kept.seat().unwrap();
        assert_eq!(
            kept.say, composer.draft,
            "The say is kept beside the question"
        );
        assert_eq!(kept.question, composer.question);

        // The next beat opens on the say, unless a question is being written as it opens.
        let mut next = view(&[], Value::Null, true);
        next["beat"] = beat(5, &[]);
        next["questions"]["beat"] = json!(5);
        let next = shown_of(next);
        assert!(matches!(composer.form(&next), Form::Say(say) if say.beat == 5));
    }

    #[test]
    fn a_fourth_question_is_sent_for_the_table_to_refuse_and_its_refusal_stands_under_the_question()
    {
        let folder = tempfile::tempdir().unwrap();
        let shown = asking_shown(3);
        let mut composer = composer(folder.path());
        let say = composer.form(&shown);
        composer.switch(&say);
        composer.question.words = "And the miller?".to_owned();
        let form = composer.form(&shown);
        let report = composer.report(&form, None);
        assert_eq!(report["count"], "3 of 3 asked this beat");
        assert_eq!(
            report["ready"], true,
            "The count does not stop the question"
        );

        composer.sending = Some(sent(Act::Ask));
        assert_eq!(
            composer.report(&form, None)["status"],
            "Your question is on its way to the table."
        );
        let refused = "You have asked the GM 3 questions in beat 4, as many as a PC may ask in \
                       a beat. Ask again once beat 5 opens.";
        composer.answered(Err(refused.to_owned()));
        let report = composer.report(&form, None);
        assert_eq!(report["refusal"], refused);
        assert_eq!(report["status"], refused, "In the table's words");
        assert_eq!(report["words"], "And the miller?", "The draft stays");
        assert_eq!(
            composer.report(&say, None)["refusal"],
            Value::Null,
            "The question's refusal is not the say's"
        );

        // Accepted, the question's draft is spent and the form stays for the next.
        composer.sending = Some(sent(Act::Ask));
        composer.question_sent = "And the miller?".to_owned();
        composer.answered(Ok("Asked the GM.".to_owned()));
        assert_eq!(composer.question.words, "");
        assert!(!composer.sending(), "The next question can follow at once");
        assert!(matches!(composer.form(&shown), Form::Question(_)));
    }

    #[test]
    fn the_window_sends_the_requests_a_seat_s_ask_answer_and_withdraw_tools_send() {
        let folder = tempfile::tempdir().unwrap();
        let mut composer = composer(folder.path());
        // The bridge keys each by its tool's name and arguments (`table/src/bridge.rs`).
        composer.question = Question {
            words: "Is the far bank in reach? ".to_owned(),
        };
        let question = QuestionForm {
            pc: "Ilse Varrow".to_owned(),
            beat: 4,
            asked: 0,
            waits: Vec::new(),
            back: TO_SAY,
        };
        let arguments = json!({"beat": 4, "words": "Is the far bank in reach? "});
        assert_eq!(
            composer.ask_request(&question),
            json!({"op": "ask", "key": format!("ask_gm/{arguments}"), "beat": 4,
                   "words": "Is the far bank in reach?"})
        );

        let clarification = ClarificationForm {
            pc: "Ilse Varrow".to_owned(),
            beat: 3,
            asks: "Do you mean to break it?".to_owned(),
            attempt: "Tests the bar.".to_owned(),
        };
        composer.answer = Some(Answer {
            beat: 3,
            words: "Only to test it.".to_owned(),
        });
        let arguments = json!({"beat": 3, "words": "Only to test it."});
        assert_eq!(
            composer.answer_request(&clarification),
            json!({"op": "answer_gm", "key": format!("answer_gm/{arguments}"), "beat": 3,
                   "words": "Only to test it."})
        );
        let arguments = json!({"beat": 3});
        assert_eq!(
            Composer::withdraw_request(&clarification),
            json!({"op": "withdraw_attempt", "key": format!("withdraw_attempt/{arguments}"),
                   "beat": 3})
        );
        // An answer typed for another beat's clarification is not offered for this one.
        composer.answer = Some(Answer {
            beat: 2,
            words: "Only to test it.".to_owned(),
        });
        assert_eq!(composer.answer_words(&clarification), "");
        assert_eq!(
            composer.answer_unready(&clarification).as_deref(),
            Some("Answer the GM in words, or withdraw the attempt.")
        );
    }

    /// Beat 4 once everyone has had their say, with Ilse's attempt `ilse`, which waits for her
    /// when `pending`.
    fn after_the_says(ilse: Value, pending: bool) -> Shown {
        shown(
            &["Garrow Teague", "Ilse Varrow", "Maren Esk"],
            ilse,
            pending,
        )
    }

    /// Ilse's attempt while the GM's clarification of it waits for her.
    fn clarified() -> Shown {
        let ilse = json!({"by": "Ilse Varrow", "attempt": "Reads the ferryman.", "resolved": false,
            "clarification": {"asked": "Whether he lies?"}});
        after_the_says(ilse, true)
    }

    /// Ilse's attempt while a check on it waits for her.
    fn checking() -> Shown {
        let ilse = json!({"by": "Ilse Varrow", "attempt": "Reads the ferryman.", "resolved": false,
            "check": {"difficulty": "uncertain", "needs": 8, "risk": "He sees you."}});
        after_the_says(ilse, true)
    }

    /// Ilse's attempt while the GM resolves it.
    fn resolving() -> Shown {
        let ilse =
            json!({"by": "Ilse Varrow", "attempt": "Reads the ferryman.", "resolved": false});
        after_the_says(ilse, false)
    }

    /// Ilse's attempt once the GM has told what follows it, until the next beat opens.
    fn resolved() -> Shown {
        let ilse = json!({"by": "Ilse Varrow", "attempt": "Reads the ferryman.", "resolved": true});
        after_the_says(ilse, false)
    }

    /// Ilse's attempt withdrawn.
    fn withdrawn() -> Value {
        json!({"by": "Ilse Varrow", "attempt": "Reads the ferryman.", "resolved": false,
               "withdrawn": true})
    }

    #[test]
    fn every_form_offers_a_question_until_the_next_beat_opens() {
        let folder = tempfile::tempdir().unwrap();
        let mut composer = composer(folder.path());
        for (seat, form, back) in [
            (asking_shown(0), "say", "Back to your say"),
            (shown_had(), "had", "Back to your say"),
            (resolving(), "had", "Back to your say"),
            (clarified(), "clarification", "Back to your answer"),
            (checking(), "check", "Back to your check"),
            (resolved(), "had", "Back to your say"),
        ] {
            let turns_from = composer.form(&seat);
            let report = composer.report(&turns_from, None);
            assert_eq!(report["form"], form);
            assert_eq!(report["ask"], "Ask the GM a question", "{form}");
            assert_eq!(report["switch"], "Ctrl+G", "{form}");
            composer.switch(&turns_from);
            let question = question_form(composer.form(&seat));
            assert_eq!(question.beat, 4, "{form}: the last beat to open");
            let question = Form::Question(question);
            let report = composer.report(&question, None);
            assert_eq!(report["back"], back, "{form}");
            composer.switch(&question);
            assert_eq!(composer.form(&seat), turns_from, "Back to the {form}");
        }

        // Before the first beat opens the table takes no question, and none is offered.
        let mut view = view(&[], Value::Null, false);
        view["beat"].as_object_mut().unwrap().remove("number");
        view["questions"] = json!({"asked": 0, "waiting": []});
        let waiting = shown_of(view);
        let form = composer.form(&waiting);
        assert_eq!(composer.report(&form, None)["ask"], Value::Null);
        composer.switch(&form);
        let Form::Had(had) = composer.form(&waiting) else {
            panic!("The first beat waits to open");
        };
        assert_eq!(had.title, "Beat 1 opens next");
        assert_eq!(had.waits, ["Waiting for the GM to open beat 1."]);
        assert_eq!(had.line, None);
    }

    #[test]
    fn a_question_once_the_say_is_had_shows_what_the_table_waits_for_and_stays_until_the_next_beat()
    {
        let folder = tempfile::tempdir().unwrap();
        let mut composer = composer(folder.path());
        let had = shown_had();
        composer.switch(&composer.form(&had));
        let question = composer.form(&had);
        assert_eq!(
            composer.report(&question, None)["waits"],
            json!(["Waiting for the others."]),
            "The question shows what the table waits for, as the say had did"
        );
        for later in [resolving(), resolved()] {
            let form = composer.form(&later);
            assert_eq!(question_form(form).beat, 4, "The question stays");
        }
        let mut next = view(&[], Value::Null, true);
        next["beat"] = beat(5, &[]);
        next["questions"] = json!({"beat": 5, "asked": 0, "waiting": []});
        let next = shown_of(next);
        composer.keep_asking(&next);
        assert!(matches!(composer.form(&next), Form::Say(_)));

        // One being written goes on in the beat that opened, and turns back to its say.
        composer.question.words = "Is he armed".to_owned();
        composer.keep_asking(&next);
        let question = composer.form(&next);
        assert_eq!(question_form(question.clone()).beat, 5);
        composer.switch(&question);
        assert!(matches!(composer.form(&next), Form::Say(_)));
    }

    #[test]
    fn what_the_gm_asks_of_the_attempt_takes_the_place_of_an_empty_question_and_of_none_being_written()
     {
        let folder = tempfile::tempdir().unwrap();
        for (asks, takes) in [(clarified(), "clarification"), (checking(), "check")] {
            let mut composer = composer(folder.path());
            composer.switch(&composer.form(&resolving()));
            composer.keep_asking(&asks);
            let form = composer.form(&asks);
            assert_eq!(composer.report(&form, None)["form"], takes);

            composer.question.words = "Is he armed".to_owned();
            composer.switch(&composer.form(&resolving()));
            composer.switch(&composer.form(&resolving()));
            composer.keep_asking(&asks);
            assert!(
                matches!(composer.form(&asks), Form::Question(_)),
                "The {takes} took the keys of a question being written"
            );
            // Sent, it leaves the form for the next; the owner turns back to what was asked.
            composer.question.words.clear();
            composer.keep_asking(&asks);
            let question = composer.form(&asks);
            assert!(matches!(question, Form::Question(_)));
            composer.switch(&question);
            assert_eq!(composer.report(&composer.form(&asks), None)["form"], takes);
        }
    }

    #[test]
    fn the_composer_does_not_turn_to_a_question_while_an_answer_is_on_its_way() {
        let folder = tempfile::tempdir().unwrap();
        let mut composer = composer(folder.path());
        let asks = clarified();
        let form = composer.form(&asks);
        for act in [Act::Answer, Act::Withdraw] {
            composer.sending = Some(sent(act));
            composer.switch(&form);
            assert_eq!(composer.form(&asks), form, "{act:?}");
        }
        composer.sending = None;
        composer.switch(&form);
        assert!(matches!(composer.form(&asks), Form::Question(_)));
    }

    #[test]
    fn the_gm_s_clarification_of_the_seat_s_attempt_takes_its_answer_beside_the_withdrawal() {
        let folder = tempfile::tempdir().unwrap();
        let mut composer = composer(folder.path());
        // The table asks Ilse for her answer while the clarification waits, and nothing once
        // it is answered.
        let clarified = after_the_says;
        let asks = "Whether he lies, or what he fears?";
        let asking = clarified(
            json!({"by": "Ilse Varrow", "attempt": "Reads the ferryman.",
                                      "resolved": false, "clarification": {"asked": asks}}),
            true,
        );
        let form = composer.form(&asking);
        let Form::Clarification(clarification) = &form else {
            panic!("{form:?}");
        };
        assert_eq!(clarification.asks, asks);
        assert_eq!(clarification.attempt, "Reads the ferryman.");
        assert_eq!(asking.asked(), None, "The window takes the clarification");
        let report = composer.report(&form, None);
        assert_eq!(report["title"], "The GM asks about your attempt");
        assert_eq!(report["withdraw"], "Withdraw the attempt");
        assert_eq!(report["send"], "Answer");
        assert_eq!(report["ready"], false);
        assert_eq!(
            report["status"],
            "Answer the GM in words, or withdraw the attempt."
        );
        composer.answer = Some(Answer {
            beat: 4,
            words: "Whether he lies.".to_owned(),
        });
        let report = composer.report(&form, None);
        assert_eq!(report["ready"], true);
        assert_eq!(report["status"], ANSWERS);

        // A withdrawal refused stands under the clarification; accepted, the form waits for
        // the table's view to move on, and the answer's draft is spent.
        composer.sending = Some(sent(Act::Withdraw));
        composer.answered(Err("Beat 4 has closed.".to_owned()));
        assert_eq!(
            composer.report(&form, None)["refusal"],
            "Beat 4 has closed."
        );
        composer.sending = Some(sent(Act::Answer));
        composer.answered(Ok("Your answer is recorded.".to_owned()));
        assert_eq!(composer.answer, None);
        composer.settle(&form);
        assert!(composer.sending(), "Until the view shows the answer");
        let answered = clarified(
            json!({"by": "Ilse Varrow", "attempt": "Reads the ferryman.",
            "resolved": false, "clarification": {"asked": asks, "answer": "Whether he lies."}}),
            false,
        );
        let moved = composer.form(&answered);
        assert!(matches!(moved, Form::Had(_)), "{moved:?}");
        composer.settle(&moved);
        assert!(!composer.sending());

        // A check called once it is answered waits for the dice.
        let checked = clarified(
            json!({"by": "Ilse Varrow", "attempt": "Reads the ferryman.",
            "resolved": false, "clarification": {"asked": asks, "answer": "Whether he lies."},
            "check": {"difficulty": "uncertain", "needs": 8, "risk": "He sees you."}}),
            true,
        );
        assert!(matches!(composer.form(&checked), Form::Check(_)));
    }

    /// The app of the composer's chord that turns it, with Ilse's say open in beat 4.
    fn turning(folder: &std::path::Path) -> App {
        let mut app = App::new();
        app.add_plugins(bevy::input::InputPlugin)
            .insert_resource(composer(folder))
            .insert_resource(asking_shown(0))
            .add_message::<RequestRedraw>()
            .add_systems(Update, switches_on_ctrl_g);
        app.update();
        app
    }

    /// The keys `keys`, each going down or coming up, in one frame.
    fn in_one_frame(app: &mut App, keys: &[(KeyCode, bool)]) {
        for (code, down) in keys {
            app.world_mut().write_message(KeyboardInput {
                key_code: *code,
                logical_key: bevy::input::keyboard::Key::Unidentified(
                    bevy::input::keyboard::NativeKey::Unidentified,
                ),
                state: if *down {
                    bevy::input::ButtonState::Pressed
                } else {
                    bevy::input::ButtonState::Released
                },
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
        }
        app.update();
    }

    fn shown_form(app: &App) -> Form {
        let world = app.world();
        world.resource::<Composer>().form(world.resource::<Shown>())
    }

    #[test]
    fn ctrl_g_turns_the_say_to_a_question_and_back_even_when_one_frame_takes_every_key() {
        use KeyCode::{ControlLeft, ControlRight, KeyG};
        let folder = tempfile::tempdir().unwrap();
        let mut app = turning(folder.path());
        app.world_mut().resource_mut::<Composer>().draft.words = "Who keeps the lamp?".to_owned();
        assert!(matches!(shown_form(&app), Form::Say(_)));
        // All four keys in one frame, as xdotool and a quick hand give them.
        let chord = [
            (ControlLeft, true),
            (KeyG, true),
            (KeyG, false),
            (ControlLeft, false),
        ];
        in_one_frame(&mut app, &chord);
        assert!(matches!(shown_form(&app), Form::Question(_)), "Ctrl+G asks");
        app.world_mut().resource_mut::<Composer>().question.words = "Who sleeps here?".to_owned();
        // Ctrl held over two frames.
        in_one_frame(&mut app, &[(ControlRight, true)]);
        in_one_frame(
            &mut app,
            &[(KeyG, true), (KeyG, false), (ControlRight, false)],
        );
        assert!(matches!(shown_form(&app), Form::Say(_)), "Ctrl+G goes back");
        // G alone types and turns nothing.
        in_one_frame(&mut app, &[(KeyG, true), (KeyG, false)]);
        assert!(matches!(shown_form(&app), Form::Say(_)), "G alone");
        let composer = app.world().resource::<Composer>();
        assert_eq!(composer.draft.words, "Who keeps the lamp?");
        assert_eq!(composer.question.words, "Who sleeps here?");
    }

    /// The composer as the window runs it between the keyboard and the drafts, with Ilse's
    /// say open in beat 4: each frame's keys go to the field with focus as Bevy's fields
    /// take them, after the window's chords have taken their text, and the composer is drawn
    /// again, collects its fields and acts on its chords. Its table is never reached. Bevy
    /// gives keys to the field with focus only while a `PrimaryWindow` exists: without one,
    /// the field silently gets none. What a test does to the world between frames, the
    /// window does during one: a press, or the table's answer heard, reaches the systems of
    /// the next frame's `Last` only after that frame's keys. Such an act takes a `frame` of
    /// its own before the keys that follow it, as `press` gives a press.
    fn keyboard(folder: &std::path::Path) -> App {
        use bevy::input_focus::{InputDispatchPlugin, InputFocusSystems};
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            bevy::text::TextPlugin,
            bevy::input::InputPlugin,
            InputDispatchPlugin,
            bevy::ui_widgets::TextInputPlugin,
        ))
        .init_asset::<Image>()
        .init_resource::<InputFocus>()
        .init_resource::<bevy::picking::events::PointerState>()
        .init_resource::<UiScale>()
        .add_message::<RequestRedraw>()
        .add_message::<bevy::window::Ime>()
        .add_message::<bevy::picking::events::PointerRelease>();
        Faces::add(&mut app);
        crate::draw::Marks::add(&mut app);
        let launch = crate::table::Launch {
            socket: folder.join("no-table.sock"),
            credential: String::new(),
            seat: "Ilse Varrow".to_owned(),
            folder: folder.to_owned(),
            drafts: folder.join("free-play.drafts"),
            reading: folder.join("free-play.reading"),
            journal: folder.join("free-play.journal"),
            sitting: false,
        };
        app.insert_resource(Look::default())
            .insert_resource(asking_shown(0))
            .insert_resource(Table::join(launch, None))
            .add_systems(
                PreUpdate,
                crate::chords::untyped
                    .after(bevy::input::InputSystems)
                    .before(InputFocusSystems::Dispatch),
            );
        Composer::add(
            &mut app,
            Drafts::new(&folder.join("free-play.drafts"), "Ilse Varrow"),
        );
        app.world_mut()
            .spawn((Window::default(), bevy::window::PrimaryWindow));
        app.world_mut().spawn((Dock, Node::default()));
        app.update();
        app
    }

    /// `text` typed key by key, each with its text going down and coming up.
    fn keys_typing(text: &str) -> Vec<KeyboardInput> {
        use bevy::input::keyboard::{Key, NativeKeyCode};
        text.chars()
            .flat_map(|typed| {
                let key = |down: bool| KeyboardInput {
                    key_code: KeyCode::Unidentified(NativeKeyCode::Unidentified),
                    logical_key: if typed == ' ' {
                        Key::Space
                    } else {
                        Key::Character(typed.to_string().into())
                    },
                    state: if down {
                        bevy::input::ButtonState::Pressed
                    } else {
                        bevy::input::ButtonState::Released
                    },
                    text: down.then(|| typed.to_string().into()),
                    repeat: false,
                    window: Entity::PLACEHOLDER,
                };
                [key(true), key(false)]
            })
            .collect()
    }

    /// Ctrl and `code`, which types `text` alone, all four keys going down and coming up.
    fn chord(code: KeyCode, logical: bevy::input::keyboard::Key, text: &str) -> Vec<KeyboardInput> {
        use bevy::input::ButtonState::{Pressed, Released};
        use bevy::input::keyboard::Key;
        let key = |code, logical: Key, state, text: Option<&str>| KeyboardInput {
            key_code: code,
            logical_key: logical,
            state,
            text: text.map(Into::into),
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        vec![
            key(KeyCode::ControlLeft, Key::Control, Pressed, None),
            key(code, logical.clone(), Pressed, Some(text)),
            key(code, logical, Released, None),
            key(KeyCode::ControlLeft, Key::Control, Released, None),
        ]
    }

    fn ctrl_g() -> Vec<KeyboardInput> {
        chord(
            KeyCode::KeyG,
            bevy::input::keyboard::Key::Character("g".into()),
            "g",
        )
    }

    fn ctrl_enter() -> Vec<KeyboardInput> {
        chord(KeyCode::Enter, bevy::input::keyboard::Key::Enter, "\r")
    }

    /// One frame of the window, which takes `keys`.
    fn frame(app: &mut App, keys: Vec<KeyboardInput>) {
        for key in keys {
            app.world_mut().write_message(key);
        }
        app.update();
    }

    /// A note's field in the journal's page in the keyboard's app, with focus and "she "
    /// typed in it.
    fn noting(app: &mut App) -> Entity {
        let world = app.world_mut();
        let page = world.spawn((crate::journal::Page, Node::default())).id();
        let note = world
            .spawn((
                Named("journal:note:0".to_owned()),
                TextInput,
                EditableText::default(),
                ChildOf(page),
            ))
            .id();
        world
            .resource_mut::<InputFocus>()
            .set(note, FocusCause::Navigated);
        frame(app, keys_typing("she "));
        note
    }

    #[test]
    fn keys_typed_in_a_note_in_the_frame_the_composer_is_drawn_again_stay_in_the_note() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = keyboard(folder.path());
        let note = noting(&mut app);
        let written = |app: &App| {
            let text = app.world().get::<EditableText>(note).unwrap();
            text.value().to_string()
        };
        let said = ["Garrow Teague", "Ilse Varrow", "Maren Esk"];
        let mut next = view(&[], Value::Null, true);
        next["beat"] = beat(5, &[]);
        let mut ended = view(&said, Value::Null, false);
        ended["ended"] = json!(true);
        let mut text = "she ".to_owned();
        let changes = [
            ("the say had", shown(&said, Value::Null, false)),
            ("the next beat's opening", shown_of(next)),
            ("the GM's question", clarified_shown(None)),
            ("its answer", clarified_shown(Some("Whether he lies."))),
            ("a check", checking()),
            ("the scene's end", shown_of(ended)),
        ];
        let mut before = std::mem::discriminant(&shown_form(&app));
        for (across, shown) in changes {
            app.insert_resource(shown);
            let form = std::mem::discriminant(&shown_form(&app));
            assert_ne!(form, before, "{across} changes the form");
            before = form;
            frame(&mut app, keys_typing("lied "));
            frame(&mut app, keys_typing("now "));
            text.push_str("lied now ");
            assert_eq!(written(&app), text, "Across {across}");
        }
        app.insert_resource(asking_shown(0));
        for control in [crate::look::Control::Larger, crate::look::Control::Light] {
            let look = app.world().resource::<Look>().pressed(control);
            app.insert_resource(look);
            frame(&mut app, keys_typing("lied "));
            text.push_str("lied ");
            assert_eq!(written(&app), text, "Across {control:?}");
        }
        let composer = app.world().resource::<Composer>();
        assert_eq!(composer.draft, Say::default(), "None reached the composer");

        // What the owner asks for takes the focus, and the keys that follow it.
        frame(&mut app, ctrl_g());
        frame(&mut app, keys_typing("Who?"));
        assert_eq!(written(&app), text);
        let composer = app.world().resource::<Composer>();
        assert_eq!(composer.question.words, "Who?");
    }

    /// The name of the control or field that has focus.
    fn focus_name(app: &App) -> Option<&str> {
        let focused = app.world().resource::<InputFocus>().get()?;
        Some(app.world().get::<Named>(focused)?.0.as_str())
    }

    #[test]
    fn asking_for_a_field_gives_it_focus_though_nothing_is_drawn_again_and_never_later() {
        let said = ["Garrow Teague", "Ilse Varrow", "Maren Esk"];
        let folder = tempfile::tempdir().unwrap();
        let mut app = keyboard(folder.path());
        press(&mut app, ATTEMPT);
        let note = noting(&mut app);
        // What it chooses is chosen: the composer is not drawn again.
        press(&mut app, ATTEMPT);
        assert_eq!(focus_name(&app), Some(ATTEMPT_WORDS));
        frame(&mut app, keys_typing("Who"));
        assert_eq!(field_text(&mut app, ATTEMPT_WORDS), "Who");

        // The owner goes to their note, and the table draws the composer again.
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(note, FocusCause::Navigated);
        app.insert_resource(shown(&said, Value::Null, false));
        frame(&mut app, keys_typing("lied "));
        frame(&mut app, keys_typing("now "));
        let written = app.world().get::<EditableText>(note).unwrap().value();
        assert_eq!(written.to_string(), "she lied now ");

        // Turned to a question and back within one frame, the say stands as it was drawn.
        let folder = tempfile::tempdir().unwrap();
        let mut app = keyboard(folder.path());
        let note = noting(&mut app);
        frame(&mut app, [ctrl_g(), ctrl_g()].concat());
        frame(&mut app, keys_typing("Who"));
        assert_eq!(focus_name(&app), Some(WORDS));
        assert_eq!(field_text(&mut app, WORDS), "Who", "The key of that frame");
        let written = app.world().get::<EditableText>(note).unwrap().value();
        assert_eq!(written.to_string(), "she ");
    }

    #[test]
    fn a_key_typed_in_the_frame_ctrl_g_turns_the_composer_reaches_the_form_it_turned_to() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = keyboard(folder.path());
        frame(&mut app, keys_typing("Who keeps the lamp"));
        frame(&mut app, ctrl_g());
        // The next frame draws the question, and takes its first letter.
        frame(&mut app, keys_typing("W"));
        frame(&mut app, keys_typing("ho sleeps here?"));
        assert!(matches!(shown_form(&app), Form::Question(_)));
        frame(&mut app, ctrl_g());
        // And back: the frame that draws the say again takes the say's next key.
        frame(&mut app, keys_typing("?"));
        assert!(matches!(shown_form(&app), Form::Say(_)));
        let composer = app.world().resource::<Composer>();
        assert_eq!(composer.draft.words, "Who keeps the lamp?");
        assert_eq!(composer.question.words, "Who sleeps here?");
    }

    #[test]
    fn the_keys_around_ctrl_g_in_one_frame_reach_the_say_before_it_and_the_question_after_it() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = keyboard(folder.path());
        frame(&mut app, keys_typing("Who keeps the "));
        // A quick hand, or a slow frame: the say's last word, Ctrl+G and the question's
        // first letter all in one frame.
        frame(
            &mut app,
            [keys_typing("lamp?"), ctrl_g(), keys_typing("W")].concat(),
        );
        frame(&mut app, keys_typing("ho sleeps here?"));
        assert!(matches!(shown_form(&app), Form::Question(_)));
        let composer = app.world().resource::<Composer>();
        assert_eq!(composer.draft.words, "Who keeps the lamp?");
        assert_eq!(composer.question.words, "Who sleeps here?");
    }

    /// The keyboard's composer turned to a question, which `asked` asks with Ctrl+Enter.
    fn asking(folder: &std::path::Path, asked: &str) -> App {
        let mut app = keyboard(folder);
        frame(&mut app, ctrl_g());
        // The question is drawn in a frame of its own.
        frame(&mut app, Vec::new());
        frame(&mut app, keys_typing(asked));
        frame(&mut app, ctrl_enter());
        assert!(app.world().resource::<Composer>().sending(), "On its way");
        app
    }

    /// The table accepts the say or the question on its way, in the frame that takes `keys`.
    fn accepted(app: &mut App, keys: Vec<KeyboardInput>) {
        app.world_mut()
            .resource_mut::<Composer>()
            .answered(Ok("accepted".to_owned()));
        frame(app, keys);
    }

    #[test]
    fn a_key_typed_in_the_frame_the_table_accepts_a_question_starts_the_next_question() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = asking(folder.path(), "Who sleeps here?");
        accepted(&mut app, keys_typing("A"));
        frame(&mut app, keys_typing("nd the mill?"));
        assert!(matches!(shown_form(&app), Form::Question(_)));
        let composer = app.world().resource::<Composer>();
        assert!(!composer.sending());
        assert_eq!(composer.question.words, "And the mill?");
    }

    #[test]
    fn keys_typed_while_a_question_is_on_its_way_start_the_next_question() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = asking(folder.path(), "Who sleeps here?");
        frame(&mut app, keys_typing(" And"));
        frame(&mut app, keys_typing(" the"));
        accepted(&mut app, keys_typing(" mill?"));
        assert!(matches!(shown_form(&app), Form::Question(_)));
        let composer = app.world().resource::<Composer>();
        assert_eq!(composer.question.words, " And the mill?");
    }

    /// The companions who are there change to `there`, in the frame that takes `keys`.
    fn meets(app: &mut App, there: &[&str], keys: Vec<KeyboardInput>) {
        app.insert_resource(beside(there));
        frame(app, keys);
        frame(app, Vec::new());
    }

    /// The window closes and opens again with the companions `there`: only the kept draft goes
    /// from one to the other.
    fn reopened(folder: &std::path::Path, there: &[&str]) -> App {
        let mut app = keyboard(folder);
        meets(&mut app, there, Vec::new());
        app
    }

    /// The owner goes to the field `name`.
    fn enters(app: &mut App, name: &str) {
        let world = app.world_mut();
        let mut fields = world.query::<(Entity, &Named)>();
        let field = fields.iter(world).find(|(_, named)| named.0 == name);
        let (field, _) = field.expect("the field is drawn");
        world
            .resource_mut::<InputFocus>()
            .set(field, FocusCause::Navigated);
    }

    /// The names of the attempt's fields that are drawn, and what each shows.
    fn attempt_fields(app: &mut App) -> Vec<(String, String)> {
        let world = app.world_mut();
        let mut fields = world.query::<(&Named, &EditableText)>();
        let mut fields: Vec<(String, String)> = fields
            .iter(world)
            .filter(|(named, _)| [ATTEMPT_WORDS, HIDDEN_WORDS].contains(&named.0.as_str()))
            .map(|(named, text)| (named.0.clone(), text.value().to_string()))
            .collect();
        fields.sort();
        fields
    }

    fn said_in(app: &App) -> Value {
        let world = app.world();
        let composer = world.resource::<Composer>();
        let Form::Say(form) = shown_form(app) else {
            panic!("the say's form");
        };
        composer.request(&form)
    }

    const GARROW: &str = "Garrow Teague";
    const MAREN: &str = "Maren Esk";
    const SEEN: &str = "Walks up to him.";
    const TOLD: &str = "Reaches for the coil.";

    /// Ilse's say in a window at `folder` with both companions there: words, and both parts of
    /// an attempt.
    fn drafted(folder: &std::path::Path) -> App {
        let mut app = keyboard(folder);
        frame(&mut app, keys_typing("Who waits?"));
        press(&mut app, ATTEMPT);
        frame(&mut app, Vec::new());
        frame(&mut app, keys_typing(SEEN));
        enters(&mut app, HIDDEN_WORDS);
        frame(&mut app, keys_typing(TOLD));
        app
    }

    /// Who is there, and what each of the attempt's fields then holds.
    type Change<'a> = (&'a [&'a str], &'a [(&'a str, &'a str)]);

    #[test]
    fn nothing_written_is_lost_or_becomes_visible_as_companions_come_and_go() {
        let both = [(ATTEMPT_WORDS, SEEN), (HIDDEN_WORDS, TOLD)];
        let whole = format!("{SEEN}\n{TOLD}");
        let alone = [(HIDDEN_WORDS, whole.as_str())];
        let back = [(ATTEMPT_WORDS, ""), (HIDDEN_WORDS, whole.as_str())];
        // One change after another.
        let changes: [Change; 6] = [
            (&[MAREN], &both),
            (&[GARROW, MAREN], &both),
            (&[GARROW], &both),
            (&[], &alone),
            (&[MAREN], &back),
            (&[], &alone),
        ];
        for closed in [false, true] {
            let folder = tempfile::tempdir().unwrap();
            let mut app = drafted(folder.path());
            for (there, fields) in changes {
                if closed {
                    drop(app);
                    app = reopened(folder.path(), there);
                } else {
                    meets(&mut app, there, Vec::new());
                }
                let at = format!("{there:?}, closed: {closed}");
                let expected: Vec<(String, String)> = fields
                    .iter()
                    .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
                    .collect();
                assert_eq!(attempt_fields(&mut app), expected, "{at}");
                assert_eq!(field_text(&mut app, WORDS), "Who waits?", "{at}");
                // What would be sent is what the fields show, each to whom its field names.
                let said = said_in(&app);
                let of = |name: &str| {
                    let field = fields.iter().find(|(field, _)| *field == name);
                    json!(field.map(|(_, text)| *text).filter(|text| !text.is_empty()))
                };
                assert_eq!(said["attempt"], of(ATTEMPT_WORDS), "{at}");
                assert_eq!(said["hidden"], of(HIDDEN_WORDS), "{at}");
                // And it is what is kept.
                let kept = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
                let composer = app.world().resource::<Composer>();
                assert_eq!(kept.seat().unwrap().say, composer.draft, "{at}");
            }
        }
    }

    #[test]
    fn a_draft_kept_from_before_opens_with_its_attempt_in_the_visible_part() {
        let folder = tempfile::tempdir().unwrap();
        // As the window kept it before an attempt had two parts and before whispers.
        std::fs::write(
            folder.path().join("free-play.drafts"),
            r#"{"Ilse Varrow": {"say": {"words": "Who waits?", "private": true,
                "to": "Maren Esk", "choice": "attempt", "attempt": "Walks up to him."}}}"#,
        )
        .unwrap();
        let mut app = reopened(folder.path(), &[GARROW, MAREN]);
        assert_eq!(
            attempt_fields(&mut app),
            [(ATTEMPT_WORDS, SEEN), (HIDDEN_WORDS, "")]
                .map(|(name, text)| (name.to_owned(), text.to_owned()))
        );
        let said = said_in(&app);
        assert_eq!([&said["words"], &said["to"]], ["Who waits?", MAREN]);
        assert_eq!(said["attempt"], SEEN);
        assert_eq!(said["hidden"], Value::Null);
    }

    #[test]
    fn what_is_written_with_nobody_there_stays_the_gm_s_when_somebody_comes() {
        for closed in [false, true] {
            let folder = tempfile::tempdir().unwrap();
            let mut app = keyboard(folder.path());
            meets(&mut app, &[], Vec::new());
            press(&mut app, ATTEMPT);
            frame(&mut app, Vec::new());
            assert_eq!(focus_name(&app), Some(HIDDEN_WORDS), "Its one field");
            frame(&mut app, keys_typing("Reaches for"));
            assert_eq!(said_in(&app)["attempt"], Value::Null);
            if closed {
                drop(app);
                app = reopened(folder.path(), &[GARROW]);
                enters(&mut app, HIDDEN_WORDS);
            } else {
                // The owner types on as he comes, and the keys stay where they were.
                meets(&mut app, &[GARROW], keys_typing(" the"));
                assert_eq!(focus_name(&app), Some(HIDDEN_WORDS));
            }
            frame(&mut app, keys_typing(" coil."));
            let expected = if closed {
                "Reaches for coil."
            } else {
                "Reaches for the coil."
            };
            let said = said_in(&app);
            assert_eq!(said["hidden"], expected, "closed: {closed}");
            assert_eq!(said["attempt"], Value::Null, "closed: {closed}");
            assert_eq!(field_text(&mut app, ATTEMPT_WORDS), "", "{closed}");
        }
    }

    #[test]
    fn keys_meant_for_an_attempt_never_reach_the_words_as_the_last_companion_goes() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = keyboard(folder.path());
        meets(&mut app, &[MAREN], Vec::new());
        press(&mut app, ATTEMPT);
        frame(&mut app, Vec::new());
        assert_eq!(focus_name(&app), Some(ATTEMPT_WORDS));
        frame(&mut app, keys_typing("Walks"));
        meets(&mut app, &[], keys_typing(" up"));
        assert_eq!(focus_name(&app), Some(HIDDEN_WORDS));
        frame(&mut app, keys_typing(" to him."));
        assert_eq!(field_text(&mut app, HIDDEN_WORDS), "Walks up to him.");
        assert_eq!(field_text(&mut app, WORDS), "");
    }

    #[test]
    fn a_field_drawn_again_as_somebody_comes_keeps_its_caret() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = keyboard(folder.path());
        meets(&mut app, &[MAREN], Vec::new());
        frame(&mut app, keys_typing("Who for?"));
        let words = app.world().resource::<InputFocus>().get().unwrap();
        let mut text = app.world_mut().get_mut::<EditableText>(words).unwrap();
        // A caret goes back over what is set in a face, which the interface does elsewhere.
        let face = parley::FontFamily::named(crate::faces::SPOKEN);
        text.editor.edit_styles().insert(face.into());
        for _ in 0.."for?".len() {
            text.queue_edit(TextEdit::Left(false));
        }
        frame(&mut app, Vec::new());
        meets(&mut app, &[GARROW, MAREN], keys_typing("are you "));
        frame(&mut app, keys_typing("here "));
        assert_eq!(field_text(&mut app, WORDS), "Who are you here for?");
    }

    /// Ilse's whisper to Maren in a window at `folder`, with a pass, ready to send.
    fn whispering(folder: &std::path::Path) -> App {
        let mut app = keyboard(folder);
        let mut composer = app.world_mut().resource_mut::<Composer>();
        composer.press(&Press::To(MAREN.to_owned()));
        composer.press(&Press::Pass);
        frame(&mut app, keys_typing("He is lying."));
        assert_eq!(said_in(&app)["to"], MAREN);
        app
    }

    #[test]
    fn a_whisper_whose_companion_went_sends_nothing_until_the_owner_chooses_again() {
        // Who is there after she has gone, one change after another: some with nobody there, and
        // some once she is back.
        let ways: [&[&[&str]]; 5] = [
            &[&[GARROW]],
            &[&[]],
            &[&[], &[GARROW]],
            &[&[GARROW], &[GARROW, MAREN]],
            &[&[], &[MAREN]],
        ];
        let choices = [
            Press::Aloud,
            Press::To(GARROW.to_owned()),
            Press::To(MAREN.to_owned()),
        ];
        for way in ways {
            for closed in [false, true] {
                for choice in &choices {
                    let there = *way.last().unwrap();
                    if matches!(choice, Press::To(to) if !there.contains(&to.as_str())) {
                        continue;
                    }
                    let at = format!("{way:?}, closed: {closed}, then {choice:?}");
                    let folder = tempfile::tempdir().unwrap();
                    let mut app = whispering(folder.path());
                    for there in way {
                        if closed {
                            drop(app);
                            app = reopened(folder.path(), there);
                        } else {
                            meets(&mut app, there, Vec::new());
                        }
                        frame(&mut app, ctrl_enter());
                        let composer = app.world().resource::<Composer>();
                        assert!(!composer.sending(), "{at}: with {there:?} nothing is sent");
                        let Form::Say(form) = shown_form(&app) else {
                            panic!("{at}: the say's form");
                        };
                        let report = composer.report(&Form::Say(form.clone()), None);
                        assert_eq!(report["for"], "whisper", "{at}: it stays a whisper");
                        assert_eq!(report["lost"], MAREN, "{at}");
                        assert_eq!(report["to"], Value::Null, "{at}");
                        assert_eq!(report["ready"], false, "{at}");
                        let status = report["status"].as_str().unwrap();
                        assert!(status.starts_with(MAREN), "{at}: {status}");
                        assert_eq!(report["words"], "He is lying.", "{at}");
                    }
                    // The chosen control is offered, and the owner's choice sends.
                    app.world_mut().resource_mut::<Composer>().press(choice);
                    frame(&mut app, Vec::new());
                    let said = said_in(&app);
                    let to = match choice {
                        Press::To(to) => json!(to),
                        _ => Value::Null,
                    };
                    assert_eq!(said["to"], to, "{at}");
                    assert_eq!(said["words"], "He is lying.", "{at}");
                    frame(&mut app, ctrl_enter());
                    let composer = app.world().resource::<Composer>();
                    assert!(composer.sending(), "{at}: chosen, it is sent");
                }
            }
        }
    }

    #[test]
    fn whom_the_words_can_be_whispered_to_is_offered_of_those_who_are_there() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = keyboard(folder.path());
        let controls = |app: &mut App| {
            let world = app.world_mut();
            let mut named = world.query::<(&Named, &Press)>();
            let mut names: Vec<String> = named
                .iter(world)
                .map(|(named, _)| named.0.clone())
                .filter(|name| {
                    [ALOUD, WHISPER].contains(&name.as_str()) || name.starts_with("composer:to:")
                })
                .collect();
            names.sort();
            names
        };
        meets(&mut app, &[], Vec::new());
        assert_eq!(controls(&mut app), Vec::<String>::new(), "Nobody is there");
        meets(&mut app, &[MAREN], Vec::new());
        press(&mut app, WHISPER);
        frame(&mut app, Vec::new());
        assert_eq!(controls(&mut app), [ALOUD, &to(MAREN), WHISPER]);
        // Gone, she is offered no more, and the whisper waits for a choice.
        frame(&mut app, Vec::new());
        press(&mut app, &to(MAREN));
        frame(&mut app, Vec::new());
        meets(&mut app, &[], Vec::new());
        assert_eq!(controls(&mut app), [ALOUD, WHISPER]);
        press(&mut app, ALOUD);
        frame(&mut app, Vec::new());
        assert_eq!(controls(&mut app), Vec::<String>::new());
    }

    #[test]
    fn a_say_on_its_way_as_the_last_companion_goes_is_kept_whole_or_spent_whole() {
        for refused in [true, false] {
            let folder = tempfile::tempdir().unwrap();
            let mut app = drafted(folder.path());
            frame(&mut app, ctrl_enter());
            assert!(app.world().resource::<Composer>().sending(), "On its way");
            meets(&mut app, &[], Vec::new());
            let answer = if refused {
                Err("Not now.".to_owned())
            } else {
                Ok("Said in beat 4.".to_owned())
            };
            app.world_mut().resource_mut::<Composer>().answered(answer);
            frame(&mut app, Vec::new());
            if refused {
                let whole = format!("{SEEN}\n{TOLD}");
                assert_eq!(attempt_fields(&mut app), [(HIDDEN_WORDS.to_owned(), whole)]);
            } else {
                had(&mut app);
                let composer = app.world().resource::<Composer>();
                assert_eq!(composer.draft, Say::default(), "Spent whole");
            }
        }
    }

    /// The keyboard's say, `said` with a pass, sent with Ctrl+Enter.
    fn saying(folder: &std::path::Path, said: &str) -> App {
        let mut app = keyboard(folder);
        app.world_mut().resource_mut::<Composer>().draft.choice = Some(Choice::Pass);
        frame(&mut app, keys_typing(said));
        frame(&mut app, ctrl_enter());
        assert!(app.world().resource::<Composer>().sending(), "On its way");
        app
    }

    /// The table's view shows the say had: the composer moves on from it.
    fn had(app: &mut App) {
        app.insert_resource(shown_had());
        frame(app, Vec::new());
        assert!(matches!(shown_form(app), Form::Had(_)));
        assert!(!app.world().resource::<Composer>().sending());
    }

    #[test]
    fn keys_typed_while_a_say_is_on_its_way_are_the_next_say_s_draft() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = saying(folder.path(), "Who else is awake?");
        frame(&mut app, keys_typing(" More"));
        accepted(&mut app, keys_typing(" still"));
        assert!(
            matches!(shown_form(&app), Form::Say(_)),
            "Until the view moves on"
        );
        frame(&mut app, keys_typing("!"));
        let next = Say {
            words: " More still!".to_owned(),
            ..Say::default()
        };
        // What is kept is what the say leaves, should the window close before the view
        // moves on: the pass was spent with it.
        let kept = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
        assert_eq!(
            kept.seat().unwrap().say,
            next,
            "Kept while it is on its way"
        );
        had(&mut app);
        assert_eq!(app.world().resource::<Composer>().draft, next);
        assert_eq!(kept.seat().unwrap().say, next, "And kept");
    }

    /// What the composer's field `name` shows.
    fn field_text(app: &mut App, name: &str) -> String {
        let world = app.world_mut();
        let mut fields = world.query::<(&Named, &EditableText)>();
        fields
            .iter(world)
            .find(|(named, _)| named.0 == name)
            .map(|(_, text)| text.value().to_string())
            .expect("the field is drawn")
    }

    #[test]
    fn a_refused_say_keeps_the_keys_typed_while_it_was_on_its_way() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = saying(folder.path(), "Who else is awake?");
        frame(&mut app, keys_typing(" More"));
        let kept = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
        assert_eq!(
            kept.seat().unwrap().say.words,
            "Who else is awake? More",
            "Kept while it is on its way"
        );
        app.world_mut()
            .resource_mut::<Composer>()
            .answered(Err("Beat 4 has closed.".to_owned()));
        frame(&mut app, keys_typing(" again"));
        let typed = "Who else is awake? More again";
        assert_eq!(field_text(&mut app, WORDS), typed, "The field keeps it all");
        let composer = app.world().resource::<Composer>();
        assert!(!composer.sending());
        assert_eq!(
            composer.draft,
            Say {
                words: typed.to_owned(),
                choice: Some(Choice::Pass),
                ..Say::default()
            },
            "And so does the draft"
        );
        assert_eq!(kept.seat().unwrap().say, composer.draft, "And it is kept");
    }

    #[test]
    fn words_typed_after_a_private_say_stay_private_to_whom_it_was_for() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = keyboard(folder.path());
        let mut composer = app.world_mut().resource_mut::<Composer>();
        composer.press(&Press::To("Maren Esk".to_owned()));
        composer.press(&Press::Pass);
        frame(&mut app, keys_typing("Meet me below."));
        frame(&mut app, ctrl_enter());
        assert!(app.world().resource::<Composer>().sending(), "On its way");
        accepted(&mut app, keys_typing(" Alone."));
        had(&mut app);
        let next = Say {
            words: " Alone.".to_owned(),
            whisper: true,
            to: Some("Maren Esk".to_owned()),
            ..Say::default()
        };
        assert_eq!(app.world().resource::<Composer>().draft, next);
        let kept = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
        assert_eq!(kept.seat().unwrap().say, next, "And kept");
    }

    #[test]
    fn keys_typed_into_the_attempt_as_the_table_accepts_the_say_are_the_next_attempt() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = keyboard(folder.path());
        app.world_mut()
            .resource_mut::<Composer>()
            .press(&Press::Attempt);
        // The attempt's field is drawn, with focus, in a frame of its own.
        frame(&mut app, Vec::new());
        frame(&mut app, keys_typing("Reads the ferryman."));
        frame(&mut app, ctrl_enter());
        assert!(app.world().resource::<Composer>().sending(), "On its way");
        accepted(&mut app, keys_typing(" Then"));
        frame(&mut app, keys_typing(" the rope."));
        had(&mut app);
        let next = Say {
            choice: Some(Choice::Attempt),
            attempt: " Then the rope.".to_owned(),
            ..Say::default()
        };
        assert_eq!(app.world().resource::<Composer>().draft, next);
        let kept = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
        assert_eq!(kept.seat().unwrap().say, next, "And kept");
    }

    /// Beat 4 resolving, with the GM asking Ilse about her attempt and the table waiting for
    /// her, until the view shows `answer`.
    fn clarified_shown(answer: Option<&str>) -> Shown {
        let mut clarification = json!({"asked": "Whether he lies, or what he fears?"});
        if let Some(answer) = answer {
            clarification["answer"] = json!(answer);
        }
        after_the_says(
            json!({"by": "Ilse Varrow", "attempt": "Reads the ferryman.", "resolved": false,
                   "clarification": clarification}),
            answer.is_none(),
        )
    }

    /// The keyboard's composer, with `typed` typed as the answer to the GM's clarification.
    fn clarifying(folder: &std::path::Path, typed: &str) -> App {
        let mut app = keyboard(folder);
        app.insert_resource(clarified_shown(None));
        // The answer's field is drawn, with focus, in a frame of its own.
        frame(&mut app, Vec::new());
        assert!(matches!(shown_form(&app), Form::Clarification(_)));
        frame(&mut app, keys_typing(typed));
        app
    }

    /// The keyboard's answer to the GM, `answered`, sent with Ctrl+Enter.
    fn answering(folder: &std::path::Path, answered: &str) -> App {
        let mut app = clarifying(folder, answered);
        frame(&mut app, ctrl_enter());
        assert!(app.world().resource::<Composer>().sending(), "On its way");
        app
    }

    /// The owner presses the composer's control `name`, and the frame of the press ends: as
    /// in the window, where a press arrives during a frame, that frame's `Last` sees what it
    /// did.
    fn press(app: &mut App, name: &str) {
        let world = app.world_mut();
        let mut controls = world.query::<(Entity, &Named)>();
        let control = controls
            .iter(world)
            .find(|(_, named)| named.0 == name)
            .map(|(entity, _)| entity)
            .expect("the control is drawn");
        world.trigger(Activate { entity: control });
        frame(app, Vec::new());
    }

    #[test]
    fn keys_typed_into_a_sent_answer_do_not_appear_until_the_view_moves_the_form_on() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = answering(folder.path(), "Whether he lies.");
        frame(&mut app, keys_typing(" More"));
        assert_eq!(field_text(&mut app, ANSWER), "Whether he lies.");
        assert_eq!(
            app.world()
                .resource::<Composer>()
                .answer_words(&clarification_form(shown_form(&app))),
            "Whether he lies."
        );
        accepted(&mut app, keys_typing(" still"));
        frame(&mut app, keys_typing("!"));
        assert!(
            app.world().resource::<Composer>().sending(),
            "Until the view moves on"
        );
        assert_eq!(field_text(&mut app, ANSWER), "", "The answer was spent");
        assert_eq!(app.world().resource::<Composer>().answer, None);
        app.insert_resource(clarified_shown(Some("Whether he lies.")));
        frame(&mut app, keys_typing("?"));
        assert!(matches!(shown_form(&app), Form::Had(_)));
        let composer = app.world().resource::<Composer>();
        assert!(!composer.sending());
        assert_eq!(composer.answer, None);
        let kept = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
        assert_eq!(kept.seat().unwrap().answer, None, "Nothing is kept");
    }

    #[test]
    fn keys_typed_into_the_answer_while_a_withdrawal_is_on_its_way_do_not_appear() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = clarifying(folder.path(), "Whether he");
        let form = clarification_form(shown_form(&app));
        press(&mut app, WITHDRAW);
        assert!(app.world().resource::<Composer>().sending(), "On its way");
        frame(&mut app, keys_typing(" lies"));
        assert_eq!(field_text(&mut app, ANSWER), "Whether he");
        assert_eq!(
            app.world().resource::<Composer>().answer_words(&form),
            "Whether he"
        );
        accepted(&mut app, keys_typing(" still"));
        frame(&mut app, keys_typing("!"));
        assert!(
            app.world().resource::<Composer>().sending(),
            "Until the view moves on"
        );
        assert_eq!(field_text(&mut app, ANSWER), "", "The answer was spent");
        assert_eq!(app.world().resource::<Composer>().answer, None);
    }

    #[test]
    fn a_refused_answer_keeps_its_words_and_its_field_takes_keys_again() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = answering(folder.path(), "Whether he lies.");
        frame(&mut app, keys_typing(" More"));
        app.world_mut()
            .resource_mut::<Composer>()
            .answered(Err("Beat 4 has closed.".to_owned()));
        // The frame in which the window hears the refusal.
        frame(&mut app, Vec::new());
        frame(&mut app, keys_typing(" Or fears."));
        let typed = "Whether he lies. Or fears.";
        assert_eq!(
            field_text(&mut app, ANSWER),
            typed,
            "The field keeps it all"
        );
        let form = shown_form(&app);
        let composer = app.world().resource::<Composer>();
        assert!(!composer.sending());
        let draft = composer.answer_words(&clarification_form(form.clone()));
        assert_eq!(draft, typed, "And so does the draft");
        let report = composer.report(&form, None);
        assert_eq!(report["refusal"], "Beat 4 has closed.");
        let kept = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
        assert_eq!(
            kept.seat().unwrap().answer,
            composer.answer,
            "And it is kept"
        );
    }
}
