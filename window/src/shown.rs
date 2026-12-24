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
    Line(Box<Line>),
}

/// An entry: who, what kind of thing in words, and what was said.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub speaker: String,
    pub who: Who,
    pub kind: Kind,
    /// The kind of entry in words.
    pub words: String,
    /// The table's own label for it, when the kind has one.
    pub label: Option<String>,
    pub text: String,
    /// For words only some seats see, who sees them.
    pub sees: Option<Vec<String>>,
    /// For a roll, its dice and total, what it needed and whether it succeeded.
    pub roll: Option<Rolled>,
    /// How it stands in the stream.
    pub stands: Stands,
}

/// How an entry stands in the stream, as the third round's studies draw it
/// (`art/rounds/03-perspective`): what is in its margin, and what sets its words apart. An entry
/// from before places stands as it did then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stands {
    /// The name in the margin.
    pub name: String,
    /// What stands under the name, if anything does.
    pub under: Option<String>,
    /// Whether it goes on what the entry before it began, and stands under that without a name
    /// of its own: the rest of a say, or the answer to the question.
    pub joins: bool,
    /// What the broken outline round it says, for what does not reach everyone there.
    pub frame: Option<String>,
    /// Whether it passes between the owner and the GM, in the frame of a question.
    pub between: bool,
    /// Whether the table's label stands with its words there: not over a question, or over an
    /// answer that says what the PC can tell.
    pub labelled: bool,
    /// The mark before its words.
    pub sign: Option<Sign>,
    /// What stands above it, for a passage that follows another.
    pub above: Option<Above>,
}

/// A mark before what the window's PC does not perceive as the others' words and deeds beside
/// them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// Heard from another place.
    Heard,
    /// A whisper whose words are not made out.
    Whisper,
}

/// What stands above a passage of the GM's, where an outcome and what is not part of it meet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Above {
    /// A break: it is not part of the outcome told before it.
    Break,
    /// The outcome goes on after such a passage: whose attempt it follows, again.
    Follows(String),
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

    /// Whom the window shows `speaker` as, who said an entry of `kind`, as its report names it.
    pub fn whose_words(&self, speaker: &str, kind: &str) -> Who {
        let kind = if kind == kind_name(Kind::Speech) {
            Kind::Speech
        } else {
            Kind::Words
        };
        self.who(&self.pcs(), Some(speaker), kind).1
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
        // The place the last beat to open names: nothing for one from before places.
        let mut place = None;
        view.history
            .iter()
            .enumerate()
            .map(|(index, entry)| match entry.kind {
                Kind::Opening => {
                    place = entry.place.as_ref();
                    Item::Beat {
                        number: entry.beat.unwrap_or_default(),
                        place: entry.place.clone(),
                        quiet: opens_quietly(&view.pc, &view.history, index),
                    }
                }
                _ => Item::Line(Box::new(self.line(
                    &pcs,
                    &view.history,
                    index,
                    place.is_some(),
                ))),
            })
            .collect()
    }

    /// The entry at `index` of `history`, in a beat that names a place if it is `placed`.
    fn line(&self, pcs: &[String], history: &[Entry], index: usize, placed: bool) -> Line {
        let entry = &history[index];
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
                "They whisper together. You can\u{2019}t make out the words.".to_owned(),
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
                Some(what_follows(resolves)),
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
        // Everyone beside the two is told that they whisper.
        let sees = entry
            .to
            .as_deref()
            .filter(|_| entry.kind != Kind::Whispering)
            .map(|to| self.sees(&speaker, entry.kind, to));
        // What came with the perspectives has one form, whichever beat it stands in.
        let perceived = entry.heard_from.is_some()
            || entry.noticed_with.is_some()
            || matches!(entry.kind, Kind::Whisper | Kind::Whispering | Kind::Hidden);
        let stands = if placed || perceived {
            stands(
                self.plays(),
                history,
                index,
                (&speaker, who),
                &words,
                sees.as_deref(),
            )
        } else {
            Stands {
                name: if who == Who::Pc(0) {
                    format!("{speaker} \u{b7} you")
                } else {
                    speaker.clone()
                },
                under: Some(match &sees {
                    Some(_) => format!("{words}, privately"),
                    None => words.clone(),
                }),
                joins: false,
                frame: sees.as_deref().map(only_these_see),
                between: false,
                labelled: true,
                sign: None,
                above: above(history, index),
            }
        };
        Line {
            sees,
            stands,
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

    /// What stands at the stream's end of what the table waits for. Whose say is owed is not
    /// there while the owner's is: the rail says it, and the composer asks for theirs.
    pub fn waits_at_the_end(&self) -> Vec<String> {
        let beats = usize::from(self.owes_say());
        self.waiting().into_iter().skip(beats).collect()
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
                    "stands": line.stands.report(&shown),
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

impl Stands {
    /// How the entry stands, as the window's report says it.
    fn report(&self, shown: &impl Fn(&str) -> String) -> Value {
        json!({
            "name": shown(&self.name),
            "under": self.under.as_deref().map(shown),
            "joins": self.joins,
            "frame": self.frame.as_deref().map(shown),
            "sign": self.sign.map(|sign| match sign {
                Sign::Heard => "heard",
                Sign::Whisper => "whisper",
            }),
            "above": self.above.as_ref().map(|above| match above {
                Above::Break => "a break".to_owned(),
                Above::Follows(label) => shown(label),
            }),
        })
    }
}

/// Whether an entry of `kind` is a part of a PC's say.
fn part_of_a_say(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Words | Kind::Whisper | Kind::Whispering | Kind::Attempt | Kind::Hidden | Kind::Pass
    )
}

/// How the entry at `index` of `history` stands, which `speaker` said, shown as `who`, whose kind
/// `words` say and which `sees` alone see, for the PC `pc`: as the third round's studies draw it.
fn stands(
    pc: &str,
    history: &[Entry],
    index: usize,
    (speaker, who): (&str, Who),
    words: &str,
    sees: Option<&[String]>,
) -> Stands {
    let entry = &history[index];
    let own = entry.speaker.as_deref() == Some(pc);
    let before = index.checked_sub(1).map(|before| &history[before]);
    // The parts of one say stand next to each other, and so do a question and its answer unless
    // something reached the PC between them.
    let joins = before.is_some_and(|before| {
        before.beat == entry.beat
            && match entry.kind {
                Kind::Answer => {
                    before.kind == Kind::Question
                        && before.speaker == entry.asker
                        && entry.asker.as_deref() == Some(pc)
                }
                kind => {
                    part_of_a_say(kind)
                        && part_of_a_say(before.kind)
                        && before.speaker == entry.speaker
                }
            }
    });
    let to = entry.to.as_deref().unwrap_or("someone");
    let under = match entry.kind {
        Kind::Speech if who == Who::Npc => {
            let mut under = "voiced by the GM".to_owned();
            if let Some(from) = &entry.heard_from {
                under = format!("heard from {from}, {under}");
            }
            if entry.noticed_with.is_some() {
                under.push_str(", to you");
            }
            Some(under)
        }
        Kind::Question if own => Some("a question, not a say".to_owned()),
        Kind::Answer if entry.asker.as_deref() == Some(pc) => Some("answers you".to_owned()),
        Kind::Whispering => Some(format!("whispers to {}", first_name(to))),
        Kind::Whisper if !own => Some(words.to_owned()),
        kind if part_of_a_say(kind) => own.then(|| "you".to_owned()),
        Kind::Outcome => None,
        _ => Some(words.to_owned()),
    };
    let private = sees.is_some_and(|sees| sees == ["you", "the GM"]);
    let between = private && BETWEEN.contains(&entry.kind);
    let frame = match entry.kind {
        _ if entry.noticed_with.is_some() => noticed(entry),
        Kind::Whisper if own => Some(format!("Whispered to {}", first_name(to))),
        Kind::Whisper => Some("Only you hear this".to_owned()),
        // A visible part before it says that it is an attempt.
        Kind::Hidden if joins && before.is_some_and(|it| it.kind == Kind::Attempt) => {
            Some(TOLD_THE_GM.to_owned())
        }
        Kind::Hidden => Some(format!("Attempts \u{b7} {}", decapitalized(TOLD_THE_GM))),
        // It says so itself.
        Kind::Pass if private => None,
        _ if between => Some(BETWEEN_YOU.to_owned()),
        _ => sees.map(only_these_see),
    };
    Stands {
        name: if entry.kind == Kind::Question {
            format!("{} asks the GM", first_name(speaker))
        } else {
            speaker.to_owned()
        },
        under,
        joins,
        frame,
        between,
        labelled: entry.kind != Kind::Question && entry.reply != Some(Reply::CanTell),
        sign: if entry.kind == Kind::Whispering {
            Some(Sign::Whisper)
        } else {
            entry.heard_from.as_ref().map(|_| Sign::Heard)
        },
        above: above(history, index),
    }
}

/// What stands above the entry at `index` of `history`. The table's mark stands over the first
/// passage of an outcome. A passage that the table does not show as following the attempt is
/// told apart from those before it that are, and one after it that does follow it says so again.
fn above(history: &[Entry], index: usize) -> Option<Above> {
    let passage = |entry: &&Entry| matches!(entry.kind, Kind::Narration | Kind::Speech);
    let entry = history.get(index).filter(passage)?;
    let before = history.get(index.checked_sub(1)?).filter(passage)?;
    match (&before.resolves, &entry.resolves) {
        (Some(_), None) => Some(Above::Break),
        (None, Some(pc)) => Some(Above::Follows(what_follows(pc))),
        _ => None,
    }
}

/// The table's mark over the outcome of the attempt of the PC `pc`.
fn what_follows(pc: &str) -> String {
    format!("What follows {pc}\u{2019}s attempt")
}

/// What stands round what goes from the window's PC to the GM and to nobody else.
pub(crate) const TOLD_THE_GM: &str = "Only the GM is told";

/// What passes between a player and the GM about what their character does and knows, and the
/// words round it.
pub(crate) const BETWEEN: [Kind; 4] = [
    Kind::Question,
    Kind::Answer,
    Kind::Clarification,
    Kind::Clarified,
];
pub(crate) const BETWEEN_YOU: &str = "Between you and the GM";

/// The words round what `sees` alone see.
fn only_these_see(sees: &[String]) -> String {
    format!("Only {} see this", listed(sees))
}

/// `words` with a small first letter, as they stand after others.
pub(crate) fn decapitalized(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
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
    entry.noticed_with.as_deref().map(only_these_notice)
}

/// The words round what the window's PC notices and, beside them, `others` alone.
pub(crate) fn only_these_notice(others: &[String]) -> String {
    let who = [&["you".to_owned()], others].concat();
    format!("Only {} notice this", listed(&who))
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
    use crate::table::Heard;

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

    /// How each entry of `history`, each its fields but for the beat it belongs to, stands in
    /// Ilse's stream: the name, what stands under it, whether it joins the entry before it, its
    /// frame, its mark and what is above it. A beat's rule is not among them.
    fn standing(history: &[Value]) -> Vec<Value> {
        let mut beat = 0;
        let entries: Vec<Value> = history
            .iter()
            .map(|entry| {
                let mut entry = entry.clone();
                beat += u64::from(entry["kind"] == "opening");
                entry["beat"] = json!(beat);
                for field in ["speaker", "text"] {
                    if entry[field].is_null() {
                        entry[field] = json!((field == "text").then_some(""));
                    }
                }
                entry
            })
            .collect();
        let party = ["Ilse Varrow", "Garrow Teague", "Maren Esk"];
        let party = party.map(|name| json!({"name": name, "said": false}));
        let view = json!({
            "scene": "The Night at Sallow Mill", "pc": "Ilse Varrow", "gm": false,
            "hearers": ["Garrow Teague", "Maren Esk", "the GM"], "history": entries,
            "pending": null, "ended": false, "notes": [],
            "beat": {"number": beat, "party": party},
        });
        let mut shown = Shown::default();
        shown.hear(Heard::Seat(Box::new(serde_json::from_value(view).unwrap())));
        let report = shown.report(str::to_owned);
        let stream = report["stream"].as_array().unwrap().iter();
        stream
            .filter(|item| item["rule"].is_null())
            .map(|item| {
                let stands = &item["stands"];
                let fields = ["name", "under", "joins", "frame", "sign", "above"];
                json!(fields.map(|field| &stands[field]))
            })
            .collect()
    }

    const ILSE: &str = "Ilse Varrow";
    const GARROW: &str = "Garrow Teague";
    const MAREN: &str = "Maren Esk";

    #[test]
    fn each_entry_stands_as_the_studies_draw_it() {
        let own_whisper = json!({"kind": "whisper", "speaker": ILSE, "to": MAREN});
        let own_hidden = json!({"kind": "hidden", "speaker": ILSE, "to": "the GM"});
        let question = json!({"kind": "question", "speaker": ILSE, "to": "the GM"});
        let answer = json!({"kind": "answer", "asker": ILSE, "to": "you", "reply": "can_tell"});
        let history = [
            json!({"kind": "opening", "place": "At the landing"}),
            json!({"kind": "narration"}),
            json!({"kind": "narration", "noticed_with": []}),
            json!({"kind": "narration", "noticed_with": [MAREN], "heard_from": "the road"}),
            json!({"kind": "speech", "speaker": GARROW, "heard_from": "up the bank"}),
            json!({"kind": "speech", "speaker": "The ferryman"}),
            json!({"kind": "narration", "heard_from": "the landing"}),
            // A whisper to Ilse, and one beside her, each with what she sees of the attempt.
            json!({"kind": "whisper", "speaker": GARROW, "to": "you"}),
            json!({"kind": "attempt", "speaker": GARROW}),
            json!({"kind": "whispering", "speaker": MAREN, "to": GARROW}),
            json!({"kind": "attempt", "speaker": MAREN}),
            question.clone(),
            answer.clone(),
            question,
            // Something reaches her before the answer.
            json!({"kind": "narration"}),
            answer,
            // Her says: one of all its parts, one with a hidden part alone, and one that passes.
            own_whisper,
            json!({"kind": "attempt", "speaker": ILSE}),
            own_hidden.clone(),
            json!({"kind": "opening", "place": "At the landing"}),
            own_hidden,
            json!({"kind": "opening", "place": "At the landing"}),
            json!({"kind": "words", "speaker": ILSE}),
            json!({"kind": "pass", "speaker": ILSE, "to": "the GM"}),
            json!({"kind": "words", "speaker": GARROW}),
        ];
        let gm = "The GM";
        let between = "Between you and the GM";
        let asks = "Ilse asks the GM";
        let not_a_say = "a question, not a say";
        assert_eq!(
            json!(standing(&history)),
            json!([
                [gm, "narrates", false, null, null, null],
                [
                    gm,
                    "narrates, to you",
                    false,
                    "Only you notice this",
                    null,
                    null
                ],
                [
                    gm,
                    "you hear, from the road",
                    false,
                    "Only you and Maren Esk notice this",
                    "heard",
                    null
                ],
                [GARROW, "heard from up the bank", false, null, "heard", null],
                ["The ferryman", "voiced by the GM", false, null, null, null],
                [gm, "you hear, from the landing", false, null, "heard", null],
                [
                    GARROW,
                    "whispers to you",
                    false,
                    "Only you hear this",
                    null,
                    null
                ],
                [GARROW, null, true, null, null, null],
                [MAREN, "whispers to Garrow", false, null, "whisper", null],
                [MAREN, null, true, null, null, null],
                [asks, not_a_say, false, between, null, null],
                [gm, "answers you", true, between, null, null],
                [asks, not_a_say, false, between, null, null],
                [gm, "narrates", false, null, null, null],
                [gm, "answers you", false, between, null, null],
                [ILSE, "you", false, "Whispered to Maren", null, null],
                [ILSE, "you", true, null, null, null],
                [ILSE, "you", true, "Only the GM is told", null, null],
                [
                    ILSE,
                    "you",
                    false,
                    "Attempts \u{b7} only the GM is told",
                    null,
                    null
                ],
                [ILSE, "you", false, null, null, null],
                [ILSE, "you", true, null, null, null],
                [GARROW, null, false, null, null, null],
            ])
        );
    }

    #[test]
    fn an_entry_from_before_places_stands_as_it_did() {
        let history = [
            json!({"kind": "opening"}),
            json!({"kind": "words", "speaker": ILSE, "to": MAREN}),
            json!({"kind": "attempt", "speaker": ILSE, "to": MAREN}),
            json!({"kind": "pass", "speaker": ILSE, "to": "the GM"}),
            json!({"kind": "question", "speaker": ILSE}),
            json!({"kind": "answer", "asker": ILSE, "reply": "can_tell"}),
            json!({"kind": "outcome", "resolves": MAREN}),
            json!({"kind": "narration"}),
        ];
        let you = "Ilse Varrow \u{b7} you";
        let two = "Only you, Maren Esk and the GM see this";
        let gm = "The GM";
        assert_eq!(
            json!(standing(&history)),
            json!([
                [you, "says, privately", false, two, null, null],
                [you, "attempts, privately", false, two, null, null],
                [
                    you,
                    "passes, privately",
                    false,
                    "Only you and the GM see this",
                    null,
                    null
                ],
                [you, "asks the GM, not a say", false, null, null, null],
                [gm, "answers Ilse Varrow", false, null, null, null],
                [gm, "tells what follows", false, null, null, null],
                [gm, "narrates", false, null, null, null],
            ])
        );
    }

    #[test]
    fn a_passage_that_is_no_part_of_an_outcome_is_told_apart_from_it_and_the_outcome_goes_on_under_its_mark()
     {
        let follows = json!({"kind": "narration", "resolves": GARROW});
        let plain = json!({"kind": "narration"});
        let history = [
            json!({"kind": "opening", "place": "At the landing"}),
            json!({"kind": "attempt", "speaker": GARROW}),
            json!({"kind": "outcome", "resolves": GARROW}),
            follows.clone(),
            follows.clone(),
            plain.clone(),
            plain.clone(),
            follows,
            // The next beat's passage stands under the beat's rule.
            json!({"kind": "opening", "place": "At the landing"}),
            plain,
        ];
        let above: Vec<Value> = standing(&history)
            .into_iter()
            .map(|entry| entry[5].clone())
            .collect();
        let again = "What follows Garrow Teague\u{2019}s attempt";
        assert_eq!(
            json!(above),
            json!([null, null, null, null, "a break", null, again, null])
        );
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
