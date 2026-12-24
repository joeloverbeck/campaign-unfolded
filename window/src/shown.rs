//! What the window shows, from the last view the table sent its seat: the rail, the
//! stream from top to bottom, the words for what the table waits for, and the notice of a
//! scene that has ended, a sitting that has stopped or a seat the window no longer plays.
//! In a sitting, the rail also shows each seat that is not at the table: arriving, empty,
//! or on its way back, as the table tells the owner's window alone. The card of a companion
//! elsewhere says that and nothing more, so the sitting panel alone names their seat. It is the window's
//! report to an agent seat as well as what it draws, so the two cannot
//! differ.

use crate::table::Heard;
use bevy::prelude::Resource;
use campaign_table::beats::{Attempted, PlayersBeat, Reply, both_parts};
use campaign_table::{Entry, Kind, Presence, SeatPresence, View};
use serde_json::{Value, json};

/// The GM, as the window names it.
pub const GM: &str = "The GM";

/// Whom an entry or a seat is: the GM, a non-player character the GM voices, or a PC,
/// numbered from the one the window plays, which is 0, then in the party's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Gm,
    Npc,
    Pc(usize),
}

impl Who {
    /// The shape of the token that stands for it.
    pub fn shape(self) -> &'static str {
        match self {
            Self::Gm => "hexagon",
            Self::Npc => "diamond",
            Self::Pc(0) => "circle",
            Self::Pc(1) => "rounded square",
            Self::Pc(2) => "triangle",
            Self::Pc(_) => "pentagon",
        }
    }
}

/// One thing the stream shows, from top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// The rule across the stream where a beat opens.
    Beat {
        number: u64,
        /// The place the window's PC was in, if the GM had named one.
        place: Option<String>,
        /// Whether it opened with nothing new for them, which [`QUIET`] says under the rule.
        quiet: bool,
    },
    Line(Line),
}

/// An entry: who, what kind of thing in words, and what was said.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub speaker: String,
    pub who: Who,
    pub kind: Kind,
    /// The kind of entry in words, in the margin under the speaker's name.
    pub words: String,
    /// The table's own label over the content, when the kind has one.
    pub label: Option<String>,
    pub text: String,
    /// For words only some seats see, who sees them.
    pub sees: Option<Vec<String>>,
    /// For a roll, its dice and total, what it needed and whether it succeeded.
    pub roll: Option<Rolled>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rolled {
    pub dice: [u8; 2],
    pub total: u8,
    pub needs: u8,
    pub success: bool,
}

/// A seat in the rail.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub name: String,
    pub who: Who,
    /// Whether the window plays it.
    pub you: bool,
    pub status: String,
    pub mark: Mark,
    /// Whether it is a companion who, as the window's PC believes, is elsewhere: the card says
    /// that and nothing more.
    pub elsewhere: bool,
    /// In a sitting, where the seat stands while it is not at the table: nothing for a
    /// companion elsewhere, whose seat the sitting panel alone names.
    pub away: Option<Presence>,
}

/// A seat that is not at the table, as the sitting panel names it, wherever its character is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwaySeat {
    pub name: String,
    pub who: Who,
    pub stands: Presence,
}

/// The words for where a seat stands while it is not at the table, the one source of the
/// rail's status beside its name and the sitting panel's notice of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Away {
    /// The rail's status, beside the seat's name.
    pub status: &'static str,
    /// The title of the panel's notice of the seat.
    pub title: String,
}

impl Away {
    /// The words for the seat named `name`, which stands as `presence` says.
    pub fn of(presence: Presence, name: &str) -> Self {
        let (status, title) = match presence {
            Presence::Arriving => ("taking their seat", format!("{name} is taking their seat")),
            Presence::Returning => ("on their way back", format!("{name} is on their way back")),
            Presence::Missing => ("seat is empty", format!("{name}\u{2019}s seat is empty")),
            Presence::NotBroughtBack => {
                ("seat is empty", format!("{name} could not be brought back"))
            }
        };
        Self { status, title }
    }
}

/// The mark beside a seat's status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Said,
    Owed,
    None,
}

/// Where the window stands with its seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// The window has not yet heard from the table.
    Joining,
    Playing,
    /// The scene has ended.
    Ended,
    /// The window no longer plays its seat, in the table's words.
    NotYours(String),
    /// The sitting stopped after a seat's inspection failed: the window reads on.
    Stopped,
}

/// The notice that stands at the stream's end once the window has nothing more to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub ended: bool,
    pub title: String,
    pub body: String,
}

/// What the window shows and the revision it is at.
///
/// The revision moves only when what the window's seat is asked to do changes, or the
/// window's hold of the seat ends: when the table's pending decision for the seat changes,
/// when the scene ends and when the seat is no longer the window's. An entry arriving does
/// not move it, and nothing the window shows for typing will, so a draft typed into the
/// window (#53) is not refused because another seat spoke meanwhile.
#[derive(Resource, Default)]
pub struct Shown {
    view: Option<View>,
    gone: Option<String>,
    /// The sitting stopped after a seat's inspection failed.
    stopped: bool,
    revision: u64,
    asks: Option<Asks>,
    /// How many times the table has told the window something.
    heard: u64,
    /// In a sitting, each seat that is not at the table and where it stands.
    standing: Vec<SeatPresence>,
}

/// What the seat is asked to do: the table's pending decision's revision, whether the
/// scene has ended and whether the window still plays the seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Asks {
    pending: Option<u64>,
    ended: bool,
    gone: bool,
}

impl Shown {
    pub fn hear(&mut self, heard: Heard) {
        match heard {
            Heard::Seat(view) => self.view = Some(*view),
            Heard::Gone(reason) => self.gone = Some(reason),
            Heard::SittingStopped(reason) => {
                self.gone = Some(reason);
                self.stopped = true;
            }
            // Where the seats stand asks nothing of the window's seat.
            Heard::Seats(standing) => {
                self.standing = standing;
                return;
            }
            // The table's answer to what the window sent is the composer's, the tray's or
            // the sitting panel's.
            Heard::Answered(_) | Heard::Chose(_) | Heard::Stopped(_) | Heard::BroughtBack(_) => {
                return;
            }
        }
        self.heard += 1;
        let asks = Asks {
            pending: self
                .view
                .as_ref()
                .and_then(|view| view.pending.as_ref().map(|decision| decision.revision)),
            ended: self.view.as_ref().is_some_and(|view| view.ended),
            gone: self.gone.is_some(),
        };
        if self.asks != Some(asks) {
            self.asks = Some(asks);
            self.revision += 1;
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether the table has told the window anything yet.
    pub fn heard(&self) -> bool {
        self.heard > 0
    }

    pub fn state(&self) -> State {
        match (&self.gone, &self.view) {
            (Some(_), _) if self.stopped => State::Stopped,
            (Some(reason), _) => State::NotYours(reason.clone()),
            (None, Some(view)) if view.ended => State::Ended,
            (None, Some(_)) => State::Playing,
            (None, None) => State::Joining,
        }
    }

    pub fn scene(&self) -> &str {
        self.view.as_ref().map_or("", |view| view.scene.as_str())
    }

    /// The last view the table sent the window's seat.
    pub fn view(&self) -> Option<&View> {
        self.view.as_ref()
    }

    /// The beat as the table shows it to the PC the window plays.
    fn players_beat(&self) -> Option<&PlayersBeat> {
        self.view.as_ref()?.beat.as_ref()?.players()
    }

    /// The attempt in the last beat to open of the PC the window plays, while the window plays
    /// it.
    fn own_attempt(&self) -> Option<&Attempted> {
        self.players_beat()
            .filter(|_| self.gone.is_none())?
            .attempt
            .as_ref()
    }

    /// Whether the open beat waits for the say of the PC the window plays.
    pub fn owes_say(&self) -> bool {
        let (Some(view), Some(beat)) = (&self.view, self.players_beat()) else {
            return false;
        };
        !view.ended && beat.said(&view.pc) == Some(false)
    }

    /// Whether the table asks the PC the window plays for something: their say, an answer to
    /// the GM about their attempt, or the choice at a check.
    pub fn asks_the_owner(&self) -> bool {
        self.gone.is_none()
            && self
                .view
                .as_ref()
                .is_some_and(|view| view.pending.is_some() && !view.ended)
    }

    /// The PC the window plays.
    pub fn plays(&self) -> &str {
        self.view.as_ref().map_or("", |view| view.pc.as_str())
    }

    /// In free play, the last beat to open, or the first while none has.
    pub fn beat(&self) -> Option<u64> {
        self.players_beat().map(|beat| beat.number.unwrap_or(1))
    }

    /// In free play, the place the PC the window plays is in, once the GM has named it.
    pub fn place(&self) -> Option<&str> {
        self.players_beat()?.place.as_deref()
    }

    /// How many entries the seat's history holds, once the table has sent its view: the
    /// stream shows one item for each.
    pub fn entries(&self) -> Option<usize> {
        self.view.as_ref().map(|view| view.history.len())
    }

    /// The PCs at the table: the window's own first, then the others in the party's order,
    /// wherever they are, so that each keeps its token when somebody goes elsewhere.
    fn pcs(&self) -> Vec<String> {
        let Some(view) = &self.view else {
            return Vec::new();
        };
        let others: Vec<&String> = match self.players_beat() {
            Some(beat) => beat.party.iter().map(|companion| &companion.name).collect(),
            None => view.hearers.iter().filter(|name| !is_gm(name)).collect(),
        };
        let mut pcs = vec![view.pc.clone()];
        for pc in others {
            if !pcs.contains(pc) {
                pcs.push(pc.clone());
            }
        }
        pcs
    }

    /// Whom the window shows the PC `pc` as.
    pub fn whose(&self, pc: &str) -> Who {
        self.who(&self.pcs(), Some(pc), Kind::Attempt).1
    }

    /// Whether the table waits for the PC the window plays to roll the dice or withdraw the
    /// attempt, at a check the GM called on it: the tray takes that choice.
    pub fn awaits_roll(&self) -> bool {
        self.view
            .as_ref()
            .is_some_and(|view| view.pending.is_some())
            && self.own_attempt().is_some_and(Attempted::awaits_roll)
    }

    fn who(&self, pcs: &[String], speaker: Option<&str>, kind: Kind) -> (String, Who) {
        match speaker {
            None => (GM.to_owned(), Who::Gm),
            // The table refuses a non-player character who has a PC's name: this is the PC's
            // own words, as they are heard from another place.
            Some(name) if kind == Kind::Speech && !pcs.iter().any(|pc| pc == name) => {
                (name.to_owned(), Who::Npc)
            }
            Some(name) if is_gm(name) => (GM.to_owned(), Who::Gm),
            Some(name) => {
                let index = pcs.iter().position(|pc| pc == name).unwrap_or(pcs.len());
                (name.to_owned(), Who::Pc(index))
            }
        }
    }

    /// Where the seat named `name` stands, while the sitting it plays in goes on and the
    /// seat is not at the table: [`Away::of`] says it in words.
    pub fn away(&self, name: &str) -> Option<Presence> {
        if self.state() != State::Playing {
            return None;
        }
        self.standing
            .iter()
            .find(|seat| seat.name.eq_ignore_ascii_case(name))
            .map(|seat| seat.standing)
    }

    /// The seats that are not at the table, in the rail's order, wherever their characters are.
    pub fn not_at_the_table(&self) -> Vec<AwaySeat> {
        let pcs = self.pcs().into_iter().enumerate();
        std::iter::once((GM.to_owned(), Who::Gm))
            .chain(pcs.map(|(index, pc)| (pc, Who::Pc(index))))
            .filter_map(|(name, who)| {
                let stands = self.seat_away(&name, who)?;
                Some(AwaySeat { name, who, stands })
            })
            .collect()
    }

    /// Where the seat of `who`, whom the window names `name`, stands while it is not at the
    /// table.
    fn seat_away(&self, name: &str, who: Who) -> Option<Presence> {
        self.away(if who == Who::Gm {
            campaign_table::scene::GM_NAME
        } else {
            name
        })
    }

    /// Whether a seat is missing, while the sitting goes on.
    pub fn missing(&self) -> bool {
        self.not_at_the_table()
            .iter()
            .any(|seat| seat.stands.missing())
    }

    /// The rail's seats: the GM, then each PC.
    pub fn rail(&self) -> Vec<Card> {
        if self.view.is_none() {
            return Vec::new();
        }
        let beat = self.players_beat();
        let over = self.state() == State::Ended;
        // The GM's card does not change from a beat's opening until the next one's: how far the
        // GM has come with the beat is not the player's to know.
        let first_waits = !over && beat.is_some_and(|beat| beat.number.is_none());
        let gm = Card {
            name: GM.to_owned(),
            who: Who::Gm,
            you: false,
            status: match beat {
                Some(_) if over => SCENE_ENDED.to_owned(),
                Some(beat) => beat.number.map_or_else(
                    || "to open beat 1".to_owned(),
                    |number| format!("opened beat {number}"),
                ),
                None => String::new(),
            },
            mark: if first_waits { Mark::Owed } else { Mark::None },
            elsewhere: false,
            away: None,
        };
        let pcs = self.pcs();
        let elsewhere = beat.map(PlayersBeat::elsewhere).unwrap_or_default();
        let mut cards = vec![gm];
        for (index, pc) in pcs.iter().enumerate() {
            // Once the window no longer plays its seat, it shows the seat as no longer its own.
            let gone = index == 0 && self.gone.is_some();
            let asked = !gone && !over;
            let had = beat.filter(|_| asked).and_then(|beat| beat.said(pc));
            let (said, owed) = (had == Some(true), had == Some(false));
            let elsewhere = index > 0 && elsewhere.contains(pc);
            cards.push(Card {
                name: pc.clone(),
                who: Who::Pc(index),
                you: index == 0 && !gone,
                status: if gone && self.stopped {
                    "the sitting has stopped".to_owned()
                } else if gone {
                    "no longer played here".to_owned()
                } else if owed {
                    "say owed".to_owned()
                } else if said {
                    "has had their say".to_owned()
                } else if elsewhere {
                    "elsewhere".to_owned()
                } else if over {
                    SCENE_ENDED.to_owned()
                } else {
                    String::new()
                },
                mark: if owed {
                    Mark::Owed
                } else if said {
                    Mark::Said
                } else {
                    Mark::None
                },
                elsewhere,
                away: None,
            });
        }
        // A seat that is not at the table shows where it stands in place of what it owes. That
        // of a companion elsewhere is the sitting panel's alone to name.
        for card in cards.iter_mut().filter(|card| !card.elsewhere) {
            let Some(away) = self.seat_away(&card.name, card.who) else {
                continue;
            };
            card.away = Some(away);
            card.status = Away::of(away, &card.name).status.to_owned();
            card.mark = if away.missing() {
                Mark::None
            } else {
                Mark::Owed
            };
        }
        cards
    }

    /// The stream from top to bottom: a rule where each beat opens, and each entry.
    pub fn stream(&self) -> Vec<Item> {
        let Some(view) = &self.view else {
            return Vec::new();
        };
        let pcs = self.pcs();
        view.history
            .iter()
            .enumerate()
            .map(|(index, entry)| match entry.kind {
                Kind::Opening => Item::Beat {
                    number: entry.beat.unwrap_or_default(),
                    place: entry.place.clone(),
                    quiet: opens_quietly(&view.pc, &view.history, index),
                },
                _ => Item::Line(self.line(&pcs, entry)),
            })
            .collect()
    }

    fn line(&self, pcs: &[String], entry: &Entry) -> Line {
        let (speaker, who) = self.who(pcs, entry.speaker.as_deref(), entry.kind);
        let resolves = entry.resolves.as_deref().unwrap_or("someone");
        let asker = entry.asker.as_deref().unwrap_or("someone");
        let check = entry.check.as_ref();
        let to = entry.to.as_deref().unwrap_or("someone");
        let (words, label, text) = match entry.kind {
            Kind::Said => ("narrates".to_owned(), None, entry.text.clone()),
            Kind::Narration => (
                match &entry.heard_from {
                    Some(from) => format!("you hear, from {from}"),
                    None if entry.noticed_with.is_some() => "narrates, to you".to_owned(),
                    None => "narrates".to_owned(),
                },
                noticed(entry),
                entry.text.clone(),
            ),
            Kind::Speech => (
                match (&entry.heard_from, who) {
                    (Some(from), Who::Npc) => format!("heard from {from}, voiced by the GM"),
                    (Some(from), _) => format!("heard from {from}"),
                    (None, _) => "speaks, voiced by the GM".to_owned(),
                },
                noticed(entry),
                quoted(&entry.text),
            ),
            Kind::Words => ("says".to_owned(), None, quoted(&entry.text)),
            Kind::Whisper => (format!("whispers to {to}"), None, quoted(&entry.text)),
            Kind::Whispering => (
                format!("whispers to {to}"),
                None,
                format!(
                    "{speaker} and {to} whisper together. You can\u{2019}t make out the words."
                ),
            ),
            Kind::Attempt => (
                "attempts".to_owned(),
                Some("Attempts".to_owned()),
                entry.text.clone(),
            ),
            Kind::Hidden => (
                "attempts".to_owned(),
                Some("The hidden part of the attempt".to_owned()),
                entry.text.clone(),
            ),
            Kind::Pass => (
                "passes".to_owned(),
                Some("Passes".to_owned()),
                String::new(),
            ),
            Kind::Withdrawal => (
                "withdraws the attempt".to_owned(),
                Some("Withdraws the attempt".to_owned()),
                both_parts(
                    Some(entry.text.as_str()).filter(|text| !text.is_empty()),
                    entry.hidden.as_deref(),
                ),
            ),
            Kind::Question => (
                "asks the GM, not a say".to_owned(),
                Some("A question for the GM".to_owned()),
                quoted(&entry.text),
            ),
            Kind::Answer => (
                format!("answers {asker}"),
                Some(match entry.reply {
                    Some(Reply::CanTell) => format!("What {asker} can tell"),
                    Some(Reply::WouldHaveToTry) => format!("{asker} would have to try"),
                    Some(Reply::CannotBeDone) => "It cannot be done".to_owned(),
                    None => "The answer".to_owned(),
                }),
                entry.text.clone(),
            ),
            Kind::Clarification => (
                format!("asks about {resolves}\u{2019}s attempt"),
                Some(format!("A question about {resolves}\u{2019}s attempt")),
                entry.text.clone(),
            ),
            Kind::Clarified => (
                "answers the GM".to_owned(),
                Some("What the attempt is".to_owned()),
                entry.text.clone(),
            ),
            Kind::Check => (
                "calls a check".to_owned(),
                Some(format!("Check on {resolves}\u{2019}s attempt")),
                check.map_or_else(String::new, |check| {
                    format!(
                        "{}: {} or more on two dice. At risk: {}",
                        difficulty(check.difficulty),
                        check.needs,
                        entry.text
                    )
                }),
            ),
            Kind::Roll => (
                "rolls the dice".to_owned(),
                Some(format!("Roll for {resolves}\u{2019}s attempt")),
                check
                    .and_then(|check| check.roll.as_ref().map(|roll| (check, roll)))
                    .map_or_else(String::new, |(check, roll)| {
                        format!(
                            "{} and {}, {} against {} or more: {}",
                            roll.dice[0],
                            roll.dice[1],
                            roll.total,
                            check.needs,
                            if roll.success {
                                "a success"
                            } else {
                                "a failure"
                            }
                        )
                    }),
            ),
            Kind::Outcome => (
                "tells what follows".to_owned(),
                Some(format!("What follows {resolves}\u{2019}s attempt")),
                String::new(),
            ),
            Kind::Opening => ("opens the beat".to_owned(), None, String::new()),
            // Only the GM's seat is told it, which no window plays in free play.
            Kind::Goes => (
                "goes to another place".to_owned(),
                None,
                entry.place.clone().unwrap_or_default(),
            ),
            Kind::Hides => ("hides".to_owned(), None, String::new()),
            Kind::Notices => (format!("notices {to}"), None, String::new()),
        };
        let roll = check.and_then(|check| {
            check.roll.as_ref().map(|roll| Rolled {
                dice: roll.dice,
                total: roll.total,
                needs: check.needs,
                success: roll.success,
            })
        });
        Line {
            // Everyone beside the two is told that they whisper.
            sees: entry
                .to
                .as_deref()
                .filter(|_| entry.kind != Kind::Whispering)
                .map(|to| self.sees(&speaker, entry.kind, to)),
            speaker,
            who,
            kind: entry.kind,
            words,
            label,
            text,
            roll: roll.filter(|_| entry.kind == Kind::Roll),
        }
    }

    /// Who sees an entry that only some seats see: its speaker and those it was said to,
    /// with the GM, who hears every PC's private words.
    fn sees(&self, speaker: &str, kind: Kind, to: &str) -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        let mut add = |name: &str| {
            let name = if name == self.plays() || name == "you" {
                "you"
            } else if is_gm(name) {
                "the GM"
            } else {
                name
            };
            if !seen.iter().any(|already| already == name) {
                seen.push(name.to_owned());
            }
        };
        add(speaker);
        for name in to.split(", ").flat_map(|part| part.split(" and ")) {
            add(name);
        }
        if matches!(
            kind,
            Kind::Words | Kind::Whisper | Kind::Attempt | Kind::Pass
        ) {
            add(GM);
        }
        // You first and the GM last, as the table names them.
        seen.sort_by_key(|name| match name.as_str() {
            "you" => 0,
            "the GM" => 2,
            _ => 1,
        });
        seen
    }

    /// What the table waits for, naming characters and the GM: the same words whoever
    /// holds the seat awaited. Nothing once the scene has ended, or once the window no
    /// longer hears what the table waits for.
    pub fn waiting(&self) -> Vec<String> {
        let Some(view) = &self.view else {
            return Vec::new();
        };
        if view.ended || self.gone.is_some() {
            return Vec::new();
        }
        let mut waiting = Vec::new();
        if let Some(beat) = self.players_beat() {
            waiting.push(self.beat_waits(view, beat));
        }
        if let Some(questions) = &view.questions {
            for question in &questions.waiting {
                waiting.push(format!(
                    "Waiting for the GM to answer {}\u{2019}s question.",
                    question.by
                ));
            }
        }
        waiting
    }

    /// What the beat waits for, as far as the PC the window plays can tell. From their say
    /// until something reaches them it is the others, in the same words whatever those do.
    fn beat_waits(&self, view: &View, beat: &PlayersBeat) -> String {
        let pc = &view.pc;
        if beat.number.is_none() {
            return "Waiting for the GM to open beat 1.".to_owned();
        }
        if beat.said(pc) == Some(false) {
            let owed = beat.those_who(false);
            return format!("Waiting for the say of {}.", listed(&owed));
        }
        if self.clarification().is_some() {
            return format!(
                "Waiting for {pc} to answer the GM\u{2019}s question about the attempt."
            );
        }
        if self.awaits_roll() {
            return format!("Waiting for {pc} to roll the dice or withdraw the attempt.");
        }
        "Waiting for the others.".to_owned()
    }

    /// What the GM asks about the attempt of the PC the window plays, while the answer or the
    /// withdrawal waits for the window's seat: the GM's words and the attempt. Nothing once it
    /// is answered.
    pub fn clarification(&self) -> Option<(String, String)> {
        // The table calls no check on an attempt while its clarification waits.
        let own = self.own_attempt().filter(|own| own.awaits_answer())?;
        let clarification = own.clarification.as_ref()?;
        Some((clarification.asked.clone(), own.in_words()))
    }

    /// What the table asks of the window's own seat, which the window does not take yet:
    /// anything but its say and its answer to the GM's clarification, which the composer
    /// takes, and the choice at a check, which the tray takes.
    pub fn asked(&self) -> Option<String> {
        let decision = self.view.as_ref()?.pending.as_ref()?;
        (self.gone.is_none()
            && !self.owes_say()
            && self.clarification().is_none()
            && !self.awaits_roll())
        .then(|| {
            format!(
                "{} This window does not take it: close the window to answer at the console.",
                decision.question
            )
        })
    }

    pub fn notice(&self) -> Option<Notice> {
        match self.state() {
            State::NotYours(reason) => Some(Notice {
                ended: false,
                title: reason,
                body: "Nothing more reaches this window. What it shows is the table as it \
                       stood. Close the window."
                    .to_owned(),
            }),
            State::Ended => Some(Notice {
                ended: true,
                title: "The scene has ended".to_owned(),
                body: "You can still read it, and keep notes from it.".to_owned(),
            }),
            // It names no seat and nothing any seat was given: the report is the terminal's.
            State::Stopped => Some(Notice {
                ended: false,
                title: "The sitting has stopped".to_owned(),
                body: "A seat was given what it should not have, so every seat's client was \
                       closed. The terminal holds the report. You can still read the scene, \
                       and keep notes from it."
                    .to_owned(),
            }),
            State::Joining | State::Playing => None,
        }
    }

    /// The report an agent seat reads: everything the window shows, in words.
    pub fn report(&self, shown: impl Fn(&str) -> String) -> Value {
        let state = match self.state() {
            State::Joining => "joining",
            State::Playing => "playing",
            State::Ended => "ended",
            State::NotYours(_) => "not yours",
            State::Stopped => "stopped",
        };
        let rail: Vec<Value> = self
            .rail()
            .into_iter()
            .map(|card| {
                json!({"name": shown(&card.name), "shape": card.who.shape(), "you": card.you,
                       "status": card.status})
            })
            .collect();
        let stream: Vec<Value> = self
            .stream()
            .into_iter()
            .map(|item| match item {
                Item::Beat {
                    number,
                    place,
                    quiet,
                } => {
                    let mut rule = json!({"rule": format!("Beat {number}")});
                    if let Some(place) = place {
                        rule["place"] = json!(shown(&place));
                    }
                    if quiet {
                        rule["quiet"] = json!(QUIET);
                    }
                    rule
                }
                Item::Line(line) => json!({
                    "speaker": shown(&line.speaker), "shape": line.who.shape(),
                    "kind": kind_name(line.kind), "words": line.words,
                    "label": line.label, "text": shown(&line.text),
                    "sees": line.sees,
                    "roll": line.roll.map(|roll| json!({"dice": roll.dice, "total": roll.total,
                        "needs": roll.needs, "success": roll.success})),
                }),
            })
            .collect();
        json!({
            "state": state,
            "scene": self.scene(),
            "plays": self.plays(),
            "beat": self.beat(),
            "place": self.place().map(&shown),
            "rail": rail,
            "stream": stream,
            "waiting": self.waiting(),
            "asked": self.asked(),
            "notice": self.notice().map(|notice| json!({"title": notice.title, "body": notice.body})),
        })
    }
}

/// The kind's name in the report.
pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Said => "said",
        Kind::Opening => "opening",
        Kind::Narration => "narration",
        Kind::Speech => "speech",
        Kind::Words => "words",
        Kind::Whisper => "whisper",
        Kind::Whispering => "whispering",
        Kind::Attempt => "attempt",
        Kind::Hidden => "hidden",
        Kind::Pass => "pass",
        Kind::Outcome => "outcome",
        Kind::Question => "question",
        Kind::Answer => "answer",
        Kind::Clarification => "clarification",
        Kind::Clarified => "clarified",
        Kind::Withdrawal => "withdrawal",
        Kind::Check => "check",
        Kind::Roll => "roll",
        Kind::Goes => "goes",
        Kind::Hides => "hides",
        Kind::Notices => "notices",
    }
}

pub(crate) fn is_gm(name: &str) -> bool {
    name.eq_ignore_ascii_case("the gm") || name == campaign_table::scene::GM
}

/// A PC's first name, as the composer and the tray call them.
pub(crate) fn first_name(pc: &str) -> &str {
    pc.split_whitespace().next().unwrap_or(pc)
}

/// The status of the seats once the scene has ended, as the study of that moment draws it, but
/// for a companion elsewhere, who stays so.
const SCENE_ENDED: &str = "scene ended";

/// What stands under the rule of a beat that opened with nothing new for the window's PC.
pub const QUIET: &str = "Nothing changes where you are.";

/// Whether the beat that opens at `opening` in `history` brought the PC `pc` nothing new. The
/// GM's passages for them, if there are any, follow the opening at once. One who finds
/// themselves in another place without a word of it since their say has something new: the
/// place. A beat with no named place is from before places, and reads as it did.
fn opens_quietly(pc: &str, history: &[Entry], opening: usize) -> bool {
    let told = |entry: &Entry| matches!(entry.kind, Kind::Narration | Kind::Speech);
    let Some(place) = &history[opening].place else {
        return false;
    };
    if history.get(opening + 1).is_some_and(told) {
        return false;
    }
    let before = || history[..opening].iter().rev();
    let last = before().find(|entry| entry.kind == Kind::Opening);
    let went = last
        .and_then(|last| last.place.as_ref())
        .is_some_and(|last| last != place);
    let own_say = |entry: &Entry| {
        entry.speaker.as_deref() == Some(pc)
            && matches!(
                entry.kind,
                Kind::Words | Kind::Whisper | Kind::Attempt | Kind::Hidden | Kind::Pass
            )
    };
    !went || before().take_while(|entry| !own_say(entry)).any(told)
}

/// Names in a list: `A`, `A and B`, `A, B and C`.
pub fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The table's label over a passage that not every companion beside the window's PC notices.
fn noticed(entry: &Entry) -> Option<String> {
    let others = entry.noticed_with.as_ref()?;
    let who = [&["you".to_owned()], others.as_slice()].concat();
    Some(format!("Only {} notice this", listed(&who)))
}

fn difficulty(difficulty: campaign_table::check::Difficulty) -> &'static str {
    use campaign_table::check::Difficulty;
    match difficulty {
        Difficulty::Likely => "Likely",
        Difficulty::Uncertain => "Uncertain",
        Difficulty::Unlikely => "Unlikely",
    }
}

/// Spoken words in curly quotation marks, unless they open or close with marks of their
/// own, as the console prints them.
fn quoted(words: &str) -> String {
    const MARKS: [char; 3] = ['"', '\u{201c}', '\u{201d}'];
    let trimmed = words.trim();
    if trimmed.starts_with(MARKS) || trimmed.ends_with(MARKS) {
        words.to_owned()
    } else {
        format!("\u{201c}{words}\u{201d}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A history of Ilse's: a beat's opening in a place, or in none, a passage of the GM's, or
    /// what somebody said or attempted.
    fn history(entries: &[(&str, &str)]) -> Vec<Entry> {
        let entry = |(what, of): &(&str, &str)| {
            serde_json::from_value(match *what {
                "opening" if of.is_empty() => json!({"text": "", "kind": "opening"}),
                "opening" => json!({"text": "", "kind": "opening", "place": of}),
                "narration" => json!({"text": of, "kind": "narration"}),
                kind => json!({"speaker": of, "text": "", "kind": kind}),
            })
            .unwrap()
        };
        entries.iter().map(entry).collect()
    }

    #[test]
    fn a_beat_opens_quietly_when_the_gm_tells_the_character_nothing_and_they_are_where_they_knew() {
        let (yard, loft) = (("opening", "Yard"), ("opening", "Loft"));
        let told = ("narration", "Straw falls.");
        let (own, others) = (("pass", "Ilse"), ("words", "Garrow"));
        for (entries, quiet) in [
            // Nothing follows, or only what somebody says.
            (vec![yard, told, own, yard], true),
            (vec![yard, told, own, yard, others], true),
            (vec![yard, told, own, yard, told], false),
            // They went, and were told of it after their say, or never were.
            (vec![yard, told, own, others, told, loft], true),
            (vec![yard, told, own, others, loft], false),
            // The beat before places does not say where they were.
            (vec![("opening", ""), told, own, yard], true),
            // A beat from before places reads as it did.
            (vec![yard, told, own, ("opening", "")], false),
            (vec![("opening", ""), told, own, ("opening", "")], false),
        ] {
            let history = history(&entries);
            let mut openings = history.iter().enumerate().rev();
            let (last, _) = openings
                .find(|(_, entry)| entry.kind == Kind::Opening)
                .unwrap();
            assert_eq!(opens_quietly("Ilse", &history, last), quiet, "{entries:?}");
        }
    }
}
