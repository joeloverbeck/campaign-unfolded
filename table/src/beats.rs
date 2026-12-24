//! Free play's beats, as the table holds them: one beat at a time, at one stage
//! (docs/foundation/time-and-recovery.md, PACE-10 to PACE-13, in the glossary's words).
//!
//! **The beat.** The GM opens a beat with one list: what it tells and who goes where, in
//! order ([`Part`]). The first beat puts every PC in a place, needs narration and tells each
//! PC something. A later one may tell some PCs nothing, or nobody anything, when nothing
//! changed for them (PACE-10, PACE-18). The beat is then open until its last say: each PC in
//! the scene has one, wherever they are, in any order. Then the GM resolves the beat's
//! attempts one at a time, in the order they were declared, each with such a list, which
//! must reach the PC who made the attempt. When none is left it opens the next beat.
//!
//! **Places.** [`crate::places`] holds where each PC is, and decides who is told each entry.
//! A passage reaches whoever is in its place at that point of the list. A PC who attempts to
//! leave is there until the GM says in such a list where they go. The GM can say there too who
//! does not notice it, who hides from whom and who notices whom, and a player is shown who
//! their PC believes is there.
//!
//! **The say.** One request: the PC's words, if any, heard by everyone in the same place or
//! by one companion there, and by the GM, then an attempt, or a pass, which only the GM is
//! told. It names the beat it belongs to, and the table accepts it while that beat is open and
//! the PC has not had their say, whatever arrived since its seat last looked.
//!
//! **An attempt's two parts.** Everyone in the same place who knows that the PC is there sees
//! the visible part, and only the GM is told the hidden part ([`Attempt`], PACE-19). Either will
//! do alone. What a PC attempts while it believes that nobody is there is one attempt that the
//! GM alone is told, whichever part it was given as ([`Told::Alone`]). When somebody is there
//! after all, the GM is told so. A clarification, a check, a withdrawal and an outcome are of the
//! attempt whole.
//!
//! **Between a player and the GM.** The hidden part of an attempt, a question, its answer, a
//! clarification, its answer, a check, its roll, a withdrawal and a pass reach that player and
//! the GM alone ([`Told::Between`]), and nothing tells another seat that something was left out.
//!
//! **What a player can tell of the beat.** The GM's seat is shown the whole of it. A player's
//! is shown its place, the last beat to open, whether its PC and each companion there have had
//! their say in it, who is elsewhere, whether its PC hides, and its own attempt
//! ([`PlayersBeat`]). The beat stays so until the next one opens: whether others owe a say, the
//! GM resolves the attempts or the next beat waits to open cannot be told from it, nor from
//! what a request that comes too late, too early or for nothing is refused with. So the says of
//! the last beat to open are kept until the next one opens ([`Beat::says`]), and no refusal to
//! a player reads the stage.
//!
//! **Waking.** A PC is woken when a beat opens, and when the GM answers its question: one
//! that asked before its say waits for that answer, not for the say it knows it owes
//! ([`Beat::waits_for_its_answer`]), and so does one that owes the GM an answer or a roll.
//! The GM is woken when a question is asked, also while it waits for the player who has an
//! attempt in hand, when the last say arrives and while it has work. Nobody is woken only
//! because another seat spoke. A seat's open work carries the number its wake is told by
//! ([`Beat::pending`]): a PC's own, which nothing any other seat does moves.
//!
//! **Questions.** From a beat's opening until the next beat opens, before its say and after
//! it, a PC may ask the GM a question out of character, up to three in the beat (PACE-14 and
//! PACE-15). One asked while the next beat waits to open belongs to the beat before, the one
//! the PCs last saw open ([`Beat::asks_in`]). A question is not a say. While it waits, the PCs
//! have their say, answer the GM, roll or withdraw, and every act of the GM's but its answer
//! is refused. The table refuses a question in the same words at every stage of the beat, so
//! that a refusal does not tell the asker how far the others are. The GM's work, which sees
//! every question, is told by a number that counts them too ([`Beat::told`]).
//!
//! **Clarification and withdrawal.** Before resolving the attempt in hand, the GM may ask
//! its player one clarification: what they are after, or how they go about it. The player
//! answers, which stays with the attempt and adds none, or withdraws the attempt: it is not
//! made, the say's words stand, and that PC attempts nothing else in the beat. A player
//! withdraws only while what the GM asked of the attempt waits for them ([`Awaited`]); the
//! clarification wakes its player, and the answer or withdrawal wakes the GM (PACE-16,
//! PACE-17). The GM is told who saw a withdrawn attempt begin, and tells them what they see
//! of it.
//!
//! **The check.** Instead of narrating what follows the attempt in hand, the GM may call
//! a check on it, with how hard it is and what the character can tell is at risk ([the
//! stand-in check](crate::check)). Its player then rolls or withdraws: no dice exist before
//! that choice, and nothing is withdrawn after the roll. The check wakes its player, and the
//! roll or withdrawal wakes the GM, who tells what follows from the recorded roll. One
//! attempt has at most one check, and a clarification comes before it (PACE-17).
//!
//! Everything here is recorded in the table's store, so a table that starts again finds
//! the beat where it was.

use crate::check::{Check, Difficulty};
use crate::places::{Places, Readers, Told};
use crate::render::list;
use crate::scene::{GM, GM_NAME, Scene};
use crate::store::Event;
use crate::table::{Kind, SCENE_ENDED};
use serde::{Deserialize, Serialize};

/// Where the beat stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// The beat waits for the GM to open it.
    Opening,
    /// The beat is open: the PCs have their say.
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

/// One PC's say in a beat, as the table keeps it: the words are an event of their own too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub seat: &'static str,
    /// Its place in the beat, from 1: the order its attempt is resolved in.
    pub declared: u64,
    /// What the PC said in it, if anything, which the GM may quote.
    pub words: Option<String>,
    /// What the PC attempts, or `None` for a pass.
    pub attempt: Option<Attempt>,
    /// Where the attempt began, and who saw it begin.
    pub began: Began,
    /// Where its attempt stands.
    pub standing: Standing,
    /// The GM's one clarification of its attempt, with the player's answer once given.
    pub clarification: Option<Clarification>,
    /// The check the GM called on its attempt, with the roll once made.
    pub check: Option<Check>,
}

/// What a PC attempts, in its two parts (PACE-19). One of them at least is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Attempt {
    /// What whoever is there sees the PC start to do.
    pub visible: Option<String>,
    /// What only the GM is told: an aim, or something done on the sly.
    pub hidden: Option<String>,
}

impl Attempt {
    /// The attempt that has these parts, or `None` for a pass, which has neither.
    pub fn of(visible: Option<String>, hidden: Option<String>) -> Option<Self> {
        (visible.is_some() || hidden.is_some()).then_some(Self { visible, hidden })
    }

    /// What a PC attempts with nobody there to see it: one attempt, whichever part it was
    /// given as.
    fn alone(self) -> Self {
        let parts: Vec<String> = self.visible.into_iter().chain(self.hidden).collect();
        Self {
            visible: Some(parts.join("\n")),
            hidden: None,
        }
    }

    /// Both parts, as the GM is told them.
    pub fn in_words(&self) -> String {
        both_parts(self.visible.as_deref(), self.hidden.as_deref())
    }
}

/// The parts of an attempt in words, for its player and the GM alone.
pub fn both_parts(visible: Option<&str>, hidden: Option<&str>) -> String {
    let hidden = hidden.map(|hidden| format!("(hidden part: {hidden})"));
    let parts = visible.map(str::to_owned).into_iter().chain(hidden);
    parts.collect::<Vec<_>>().join(" ")
}

/// Where an attempt began and who saw it begin, as the entry of its visible part in the record
/// says: nowhere and nobody for one that has none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Began {
    /// The place, or `None` where the PCs were together in no named one.
    pub place: Option<String>,
    /// The seats that were told it.
    pub seen: Vec<String>,
}

/// Where a say's attempt stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    /// Declared, and not yet resolved.
    Declared,
    /// The GM has resolved it.
    Resolved,
    /// Its player withdrew it: it is not made.
    Withdrawn,
}

/// What the GM asked of the attempt in hand that waits for its player, who may then
/// withdraw the attempt instead (PACE-16, PACE-17).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Awaited {
    /// The GM's clarification, which the player answers.
    Clarification,
    /// A check the GM called, which the player rolls.
    Check,
}

impl Awaited {
    /// What the table waits for the PC `pc` to do, as the GM is told it.
    fn waits(self, pc: &str) -> String {
        match self {
            Self::Clarification => {
                format!(
                    "The table waits for {pc} to answer your clarification or withdraw the attempt."
                )
            }
            Self::Check => {
                format!("The table waits for {pc} to roll for your check or withdraw the attempt.")
            }
        }
    }
}

impl Said {
    /// What the GM asked of this attempt that waits for its player, if anything.
    pub fn awaits(&self) -> Option<Awaited> {
        if self.attempt.is_none() || self.standing != Standing::Declared {
            return None;
        }
        match (&self.clarification, &self.check) {
            (_, Some(Check { roll: None, .. })) => Some(Awaited::Check),
            (Some(Clarification { answer: None, .. }), _) => Some(Awaited::Clarification),
            _ => None,
        }
    }

    /// The check called on this attempt, once its dice are rolled.
    pub fn rolled(&self) -> Option<&Check> {
        self.check.as_ref().filter(|check| check.roll.is_some())
    }

    /// Its attempt, if it has one, as the GM and its own player are shown it.
    fn shown(&self, scene: &Scene) -> Option<Attempted> {
        let Attempt { visible, hidden } = self.attempt.clone()?;
        Some(Attempted {
            by: name(scene, self.seat).to_owned(),
            attempt: visible,
            hidden,
            resolved: self.standing == Standing::Resolved,
            withdrawn: self.standing == Standing::Withdrawn,
            clarification: self.clarification.clone(),
            check: self.check.clone(),
        })
    }

    /// What comes next for this attempt, the PC `named`'s, as the GM is told it.
    fn next_step(&self, named: &str) -> String {
        match (self.awaits(), self.rolled()) {
            (Some(awaited), _) => awaited.waits(named),
            (None, Some(_)) => format!("Resolve {named}'s attempt from its roll."),
            (None, None) => format!("Resolve {named}'s attempt now."),
        }
    }
}

/// How many questions each PC may ask the GM in a beat (PACE-14).
pub const QUESTIONS: u64 = 3;

/// Which of its three kinds the GM's answer to a question is (PACE-14).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    /// What the character can tell.
    CanTell,
    /// That the character would have to try it: an attempt, which belongs in a say.
    WouldHaveToTry,
    /// That it cannot be done.
    CannotBeDone,
}

impl Reply {
    const ALL: [Self; 3] = [Self::CanTell, Self::WouldHaveToTry, Self::CannotBeDone];

    /// The name the store and the seats' tools know it by.
    pub fn name(self) -> &'static str {
        match self {
            Self::CanTell => "can_tell",
            Self::WouldHaveToTry => "would_have_to_try",
            Self::CannotBeDone => "cannot_be_done",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reply| reply.name() == name)
    }
}

/// A question a PC asked the GM, as the table keeps it: its words and its answer are
/// events of their own too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Question {
    /// Its number in the scene, from 1, by which the GM answers it. No PC is told it.
    pub number: u64,
    /// The beat it was asked in: the one the PCs had last seen open.
    pub beat: u64,
    pub seat: &'static str,
    pub words: String,
    /// The number the GM's work of answering it is told by.
    pub told: u64,
    /// The kind of the GM's answer, once it has answered.
    pub reply: Option<Reply>,
}

/// The beat the table holds, and the says given in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Beat {
    /// Moves with every change the table accepts in free play but a question and its
    /// answer.
    pub revision: u64,
    /// The beat that waits to open, is open, or is being resolved, from 1.
    pub number: u64,
    pub stage: Stage,
    /// The last beat to open, which every player is told of: 0 before the first one does.
    pub last: u64,
    /// The says given in the last beat to open, in the order they were declared. They stay
    /// until the next one opens.
    pub says: Vec<Said>,
    /// The questions asked in the beat they are asked in now ([`Beat::asks_in`]), and any
    /// asked before it that still wait, in the order they were asked.
    pub questions: Vec<Question>,
    /// How many questions have been asked in the scene.
    pub asked: u64,
    /// Where each PC is.
    pub places: Places,
}

impl Beat {
    /// A scene of free play before anything has happened: its first beat waits for the GM.
    pub fn first() -> Self {
        Self {
            revision: 0,
            number: 1,
            stage: Stage::Opening,
            last: 0,
            says: Vec::new(),
            questions: Vec::new(),
            asked: 0,
            places: Places::default(),
        }
    }

    /// The number the GM's work is told by: it moves with every change, a question
    /// included, so the GM is told of each question it is asked.
    pub fn told(&self) -> u64 {
        self.revision + self.asked
    }

    /// The questions that wait for the GM's answer, in the order they were asked.
    pub fn waiting(&self) -> impl Iterator<Item = &Question> {
        self.questions
            .iter()
            .filter(|question| question.reply.is_none())
    }

    /// The beat a PC's question belongs to now: the one the PCs last saw open, until the next
    /// one opens. None before the first opens, and once the scene has ended.
    pub fn asks_in(&self) -> Option<u64> {
        (self.stage != Stage::Ended && self.last > 0).then_some(self.last)
    }

    /// How many questions the PC `seat` has asked in the beat they are asked in now.
    pub fn asked_by(&self, seat: &str) -> u64 {
        let asked = self.questions.iter();
        asked
            .filter(|question| Some(question.beat) == self.asks_in() && question.seat == seat)
            .count() as u64
    }

    /// The say of the PC `seat` in the last beat to open, once it has had it.
    pub fn said(&self, seat: &str) -> Option<&Said> {
        self.says.iter().find(|said| said.seat == seat)
    }

    /// Whether the PC `seat` owes its say now.
    pub fn owes(&self, scene: &Scene, seat: &str) -> bool {
        self.stage == Stage::Open && scene.pc(seat).is_some() && self.said(seat).is_none()
    }

    /// Whether the PC `seat` owes its say and waits for the GM's answer to a question of
    /// its own: its wait is for that answer, not for the say it already knows it owes.
    pub fn asks_before_its_say(&self, scene: &Scene, seat: &str) -> bool {
        self.owes(scene, seat) && self.waits_for_its_answer(scene, seat)
    }

    /// Whether the PC `seat` owes its say, or the GM an answer or a roll, and waits for the
    /// GM's answer to a question of its own: its wait is for that answer, not for what it
    /// already knows it owes.
    pub fn waits_for_its_answer(&self, scene: &Scene, seat: &str) -> bool {
        self.pending(scene, seat).is_some() && self.waiting().any(|question| question.seat == seat)
    }

    /// The attempt the GM resolves next: the first unresolved one, in declared order.
    pub fn in_hand(&self) -> Option<&Said> {
        self.says
            .iter()
            .find(|said| said.attempt.is_some() && said.standing == Standing::Declared)
    }

    /// The number the open work of `seat` is told by, if it has any. A PC's is its own: it
    /// follows from the last beat to open and which of the three things one asks of a player
    /// it is, so nothing another seat does moves it. The GM's counts what the GM is told: a
    /// question by the number it was told by when asked, and its other work by [`Beat::told`]
    /// as it stands.
    pub fn pending(&self, scene: &Scene, seat: &str) -> Option<u64> {
        // While its player has the attempt in hand, and while the beat is open, the GM's only
        // work is to answer what it is asked.
        let player = self.awaits();
        if seat != GM {
            let asked = if self.owes(scene, seat) {
                0
            } else {
                match player.filter(|(player, _)| *player == seat)?.1 {
                    Awaited::Clarification => 1,
                    Awaited::Check => 2,
                }
            };
            return Some(self.last * 3 + asked);
        }
        match self.stage {
            Stage::Opening => Some(self.told()),
            Stage::Resolving if player.is_none() => Some(self.told()),
            Stage::Open | Stage::Resolving => self.waiting().next().map(|question| question.told),
            Stage::Ended => None,
        }
    }

    /// The PC whose player has the attempt in hand, and what of the GM's waits for them.
    fn awaits(&self) -> Option<(&'static str, Awaited)> {
        let in_hand = self.in_hand().filter(|_| self.stage == Stage::Resolving)?;
        Some((in_hand.seat, in_hand.awaits()?))
    }

    /// What the PC `seat` owes the table, in words for the owner who plays it: nothing of any
    /// other seat's.
    pub fn owed_by(&self, scene: &Scene, seat: &str) -> Option<String> {
        let (pc, beat) = (name(scene, seat), self.last);
        if self.owes(scene, seat) {
            return Some(format!("{pc}'s say in beat {beat} is owed."));
        }
        let (_, awaited) = self.awaits().filter(|(player, _)| *player == seat)?;
        Some(match awaited {
            Awaited::Clarification => format!(
                "The GM's clarification of {pc}'s attempt in beat {beat} waits for your answer."
            ),
            Awaited::Check => {
                format!("The GM's check on {pc}'s attempt in beat {beat} waits for your roll.")
            }
        })
    }

    /// The names of the PCs whose say the open beat waits for.
    pub fn owed(&self, scene: &Scene) -> Vec<String> {
        scene
            .pcs
            .iter()
            .filter(|pc| self.owes(scene, pc.id))
            .map(|pc| pc.name.to_owned())
            .collect()
    }

    /// Where the beat stands and who holds it, in words for the owner alone: the seats
    /// whose response it waits for, and what each is to do. A question the GM is to answer
    /// is not named: it leaves no trace for anyone but its asker and the GM.
    pub fn held(&self, scene: &Scene) -> String {
        let number = self.number;
        match self.stage {
            Stage::Opening => format!("Beat {number} waits to open. Held by the GM, who opens it."),
            Stage::Open => format!(
                "Beat {number} is open. Held by {}, whose say is owed.",
                list(&self.owed(scene))
            ),
            Stage::Resolving => {
                let held = match self.in_hand() {
                    Some(said) => {
                        let pc = name(scene, said.seat);
                        match (said.awaits(), said.rolled()) {
                            (Some(Awaited::Clarification), _) => format!(
                                "{pc}, who answers the GM's clarification of the attempt or \
                                 withdraws it"
                            ),
                            (Some(Awaited::Check), _) => format!(
                                "{pc}, who rolls for the GM's check on the attempt or withdraws \
                                 it"
                            ),
                            (None, Some(_)) => format!(
                                "the GM, who tells what follows {pc}'s attempt from its roll"
                            ),
                            (None, None) => format!("the GM, who resolves {pc}'s attempt"),
                        }
                    }
                    None => "the GM".to_owned(),
                };
                format!("Beat {number} is being resolved. Held by {held}.")
            }
            Stage::Ended => "The scene has ended.".to_owned(),
        }
    }

    /// The same beat, at the next revision.
    fn moved(&self) -> Self {
        Self {
            revision: self.revision + 1,
            ..self.clone()
        }
    }

    /// The beat closed: the next one waits for the GM to open it, and for the answer to
    /// any question still waiting. Until it opens, this one is the last to open for the PCs,
    /// so its says and questions stay.
    fn closed(self) -> Self {
        Self {
            number: self.number + 1,
            stage: Stage::Opening,
            ..self
        }
    }

    /// Why the GM cannot `act` now, if a question waits for its answer.
    fn unanswered(&self, scene: &Scene, act: &str) -> Result<(), String> {
        match self.waiting().next() {
            Some(question) => Err(format!(
                "Question {} from {} waits for your answer. Answer every question before you \
                 {act}.",
                question.number,
                name(scene, question.seat)
            )),
            None => Ok(()),
        }
    }

    /// The GM opens beat `number` with `parts`: what it tells and who goes where, in order.
    pub fn open(&self, scene: &Scene, number: u64, parts: &[Part]) -> Result<Next, String> {
        match self.stage {
            Stage::Ended => return Err(SCENE_ENDED.to_owned()),
            Stage::Open => {
                return Err(format!(
                    "Beat {} is open: the table waits for the say of {}. Open the next beat \
                     once every PC has had their say and every attempt is resolved.",
                    self.number,
                    list(&self.owed(scene))
                ));
            }
            Stage::Opening | Stage::Resolving => self.unanswered(scene, "open the next beat")?,
        }
        if let (Stage::Resolving, Some(said)) = (self.stage, self.in_hand()) {
            return Err(format!(
                "{}'s attempt in beat {} is unresolved: resolve it before you open the next \
                 beat.",
                name(scene, said.seat),
                self.number
            ));
        }
        if number != self.number {
            return Err(format!("Beat {} is the one to open.", self.number));
        }
        let told = self.tell(scene, parts, None)?;
        let unplaced = told.places.unplaced(scene);
        if !unplaced.is_empty() {
            return Err(format!(
                "Say where each PC is as beat {number} opens: {} {} in no named place yet.",
                list(&unplaced),
                if unplaced.len() == 1 { "is" } else { "are" }
            ));
        }
        if self.number == 1 {
            if !told.events.iter().any(|told| told.kind == Kind::Narration) {
                return Err(
                    "The first beat opens with narration: tell the scene before anyone \
                            has their say."
                        .to_owned(),
                );
            }
            let left_out = scene.pcs.iter().filter(|pc| !told.reaches(pc.id));
            let left_out: Vec<String> = left_out.map(|pc| pc.name.to_owned()).collect();
            if !left_out.is_empty() {
                return Err(format!(
                    "The first beat's opening tells each PC something, and nothing in this one \
                     is for {}. {}",
                    list(&left_out),
                    told.places.in_words(scene)
                ));
            }
        }
        let opens = event(
            &told.places,
            scene,
            Told::Opening,
            Kind::Opening,
            self.number,
            "",
        );
        let mut events = vec![opens];
        events.extend(told.events);
        let mut beat = self.moved();
        beat.places = told.places;
        beat.stage = Stage::Open;
        beat.last = self.number;
        beat.says = Vec::new();
        // Every question is answered, and the last beat's says and questions no longer count.
        beat.questions = Vec::new();
        let pcs: Vec<String> = scene.pcs.iter().map(|pc| pc.name.to_owned()).collect();
        let answer = format!(
            "Beat {} is open. The table waits for the say of {}.",
            self.number,
            list(&pcs)
        );
        Ok(Next {
            beat,
            events,
            says: Vec::new(),
            questions: Vec::new(),
            answer,
        })
    }

    /// What the GM tells and who goes where, `parts`, worked out one after the other: each
    /// passage goes to whoever it is for at that point of the list. Or why the list cannot be
    /// told. `resolves` is the seat whose attempt it is the outcome of, if it is one.
    fn tell(
        &self,
        scene: &Scene,
        parts: &[Part],
        resolves: Option<&'static str>,
    ) -> Result<Telling, String> {
        let mut places = self.places.clone();
        let mut events = Vec::new();
        let of = |places: &Places, pc: &str, told: Told, kind: Kind| Event {
            speaker: Some(pc.to_owned()),
            resolves: resolves.map(str::to_owned),
            ..event(places, scene, told, kind, self.number, "")
        };
        let notices = |places: &Places, pc: &str, companion: &str| {
            let there = places.of(pc).filter(|_| places.together(pc, companion));
            Event {
                others: vec![companion.to_owned()],
                ..of(places, pc, Told::Notices(there), Kind::Notices)
            }
        };
        for part in parts {
            match part {
                Part::Goes(goes) => {
                    // Until the GM opens the next beat of a table from before places, saying
                    // where everyone is, nobody is apart from the others.
                    if resolves.is_some() && !places.unplaced(scene).is_empty() {
                        return Err(
                            "The PCs are in no named place yet: say who goes where when \
                                    you open the next beat."
                                .to_owned(),
                        );
                    }
                    let (pcs, place, unnoticed_by) = goes.read(scene, &places)?;
                    for &pc in &pcs {
                        let from = places.of(pc).map(str::to_owned);
                        if from.as_deref() == Some(place.as_str()) {
                            continue;
                        }
                        // Whoever is in neither place has nothing to notice.
                        let perceives = |other: &&&str| {
                            let at = places.of(other);
                            at == from.as_deref() || at == Some(place.as_str())
                        };
                        let others = unnoticed_by.iter().filter(perceives);
                        let went = Event {
                            place: Some(place.clone()),
                            others: others.map(|other| (*other).to_owned()).collect(),
                            ..of(&places, pc, Told::Goes(pc), Kind::Goes)
                        };
                        places.follows(scene, &went);
                        events.push(went);
                    }
                    // Those who go together see each other, whoever does not notice them.
                    for &pc in &pcs {
                        let companions = pcs.iter().filter(|other| **other != pc);
                        for &companion in companions {
                            if !places.believes_there(pc, companion) {
                                let noticed = notices(&places, pc, companion);
                                places.follows(scene, &noticed);
                                events.push(noticed);
                            }
                        }
                    }
                }
                Part::Hides(hides) => {
                    let (pcs, from) = hides.read(scene, &places)?;
                    for pc in pcs {
                        let there = from.iter().filter(|other| places.together(other, pc));
                        let hid = Event {
                            others: there.map(|other| (*other).to_owned()).collect(),
                            ..of(&places, pc, Told::Goes(pc), Kind::Hides)
                        };
                        places.follows(scene, &hid);
                        events.push(hid);
                    }
                }
                Part::Notices(part) => {
                    let (pcs, noticed) = part.read(scene, &places)?;
                    for pc in pcs {
                        for &companion in &noticed {
                            // Nothing changes for one who knew it.
                            let there = places.together(pc, companion);
                            if places.believes_there(pc, companion) != there {
                                let noticed = notices(&places, pc, companion);
                                places.follows(scene, &noticed);
                                events.push(noticed);
                            }
                        }
                    }
                }
                Part::Passage(passage) => {
                    let (words, voice) = passage.read(scene, self)?;
                    let readers = passage.readers(scene, &places)?;
                    let (kind, speaker, npc) = match voice {
                        None => (Kind::Narration, None, None),
                        Some(Voice::Npc(npc)) => (Kind::Speech, None, Some(npc)),
                        Some(Voice::Pc(pc)) => (Kind::Speech, Some(pc.to_owned()), None),
                    };
                    let told = Told::Passage(&readers);
                    events.push(Event {
                        speaker,
                        npc,
                        heard_from: passage.heard_from(),
                        resolves: resolves.map(str::to_owned),
                        ..event(&places, scene, told, kind, self.number, words)
                    });
                }
            }
        }
        Ok(Telling { events, places })
    }

    /// An entry of `kind` in beat `beat` that is told to whoever `told` says, as the PCs stand.
    fn event(&self, scene: &Scene, told: Told, kind: Kind, beat: u64, text: &str) -> Event {
        event(&self.places, scene, told, kind, beat, text)
    }

    /// The PC `seat` has `say` in beat `number`. `companion` finds the companion it whispers
    /// its words to, wherever that companion is.
    pub fn say(
        &self,
        scene: &Scene,
        seat: &'static str,
        number: u64,
        say: &Say,
        companion: impl Fn(&str) -> Result<&'static str, String>,
    ) -> Result<Next, String> {
        if self.stage == Stage::Ended {
            return Err(SCENE_ENDED.to_owned());
        }
        if scene.pc(seat).is_none() {
            return Err(
                "Only a PC has a say: the GM opens each beat and resolves what the \
                        PCs attempt."
                    .to_owned(),
            );
        }
        if number != self.last || !self.owes(scene, seat) {
            return Err(self.not_now(seat, number));
        }
        let pc = name(scene, seat);
        let words = filled(say.words.as_deref());
        let part = |part: &Option<String>| filled(part.as_deref()).map(str::to_owned);
        let attempt = Attempt::of(part(&say.attempt), part(&say.hidden));
        match (&attempt, say.pass) {
            (None, false) => {
                return Err(format!(
                    "A say ends with an attempt or a pass: say what {pc} attempts, or pass."
                ));
            }
            (Some(_), true) => return Err("A say has an attempt or a pass, not both.".to_owned()),
            _ => {}
        }
        let to = match (filled(say.to.as_deref()), words) {
            (Some(to), None) => {
                return Err(format!("There are no words to whisper to {to}."));
            }
            (Some(to), Some(_)) => Some(companion(to)?),
            (None, _) => None,
        };
        let beside: Vec<String> = self
            .places
            .beside(scene, seat)
            .iter()
            .map(|pc| pc.name.to_owned())
            .collect();
        if let Some(to) = to.map(|to| name(scene, to))
            && !beside.iter().any(|with| with == to)
        {
            let with = if beside.is_empty() {
                "nobody is with you".to_owned()
            } else {
                format!("with you: {}", list(&beside))
            };
            return Err(format!(
                "{to} is elsewhere. You whisper only to a companion who is with you, and {with}."
            ));
        }
        let alone = beside.is_empty();
        let attempt = attempt.map(|attempt| if alone { attempt.alone() } else { attempt });
        // Whoever hears words aloud and sees an attempt, as far as the PC can tell: those it
        // believes are there, and the GM. Who else is, and who is not, the answer never says.
        let companions = beside.clone();
        let there: Vec<String> = beside
            .into_iter()
            .chain(std::iter::once(GM_NAME.to_owned()))
            .collect();
        let mut places = self.places.clone();
        let mut events = Vec::new();
        let heard = match (words, to) {
            (Some(words), Some(to)) => {
                let whispers = |told: Told, kind: Kind, words: &str| Event {
                    speaker: Some(seat.to_owned()),
                    whispers_to: Some(to.to_owned()),
                    ..self.event(scene, told, kind, self.number, words)
                };
                let whisper = Told::Whisper { by: seat, to };
                events.push(whispers(whisper, Kind::Whisper, words));
                let heard = format!(
                    " Your whisper was heard by {} and {GM_NAME}.",
                    name(scene, to)
                );
                // Whoever else is there is told in an entry of its own, which has no words to
                // give away.
                let seen = whispers(Told::Whispering { by: seat, to }, Kind::Whispering, "");
                if seen.audience.iter().any(|other| other != GM) {
                    events.push(seen);
                }
                let others = companions.iter().filter(|with| *with != name(scene, to));
                let others: Vec<String> = others.cloned().collect();
                let who = if places.in_secret(seat) {
                    "Whoever else there knows that you are there".to_owned()
                } else {
                    list(&others)
                };
                if others.is_empty() {
                    heard
                } else {
                    format!(
                        "{heard} {who} can see that the two of you whisper, and cannot hear the \
                         words."
                    )
                }
            }
            (Some(words), None) => {
                events.push(Event {
                    speaker: Some(seat.to_owned()),
                    ..self.event(scene, Told::Aloud(seat), Kind::Words, self.number, words)
                });
                format!(" Your words were heard by {}.", list(&there))
            }
            (None, _) => String::new(),
        };
        // The words come first: who hears them knows that the PC is there when the attempt
        // begins.
        for said in &events {
            places.follows(scene, said);
        }
        let by_the_pc = |told: Told, kind: Kind, text: &str| Event {
            speaker: Some(seat.to_owned()),
            ..event(&places, scene, told, kind, self.number, text)
        };
        let mut seen = Vec::new();
        let mut began = Began::default();
        match &attempt {
            Some(attempt) => {
                if let Some(visible) = &attempt.visible {
                    let told = if alone {
                        seen.push(format!("Only {GM_NAME} sees your attempt."));
                        Told::Alone(seat)
                    } else if places.in_secret(seat) {
                        seen.push(format!(
                            "Your attempt is seen by {GM_NAME} and by whoever there knows that \
                             you are there."
                        ));
                        Told::Attempt(seat)
                    } else {
                        seen.push(format!("Your attempt is seen by {}.", list(&there)));
                        Told::Attempt(seat)
                    };
                    let told = by_the_pc(told, Kind::Attempt, visible);
                    began = Began {
                        place: told.place.clone(),
                        seen: told.audience.clone(),
                    };
                    events.push(told);
                }
                if let Some(hidden) = &attempt.hidden {
                    seen.push(if attempt.visible.is_some() {
                        "Only the GM is told its hidden part.".to_owned()
                    } else {
                        "Only the GM is told what you attempt.".to_owned()
                    });
                    events.push(by_the_pc(Told::Between(seat), Kind::Hidden, hidden));
                }
            }
            None => {
                seen.push("Only the GM is told that you pass.".to_owned());
                events.push(by_the_pc(Told::Between(seat), Kind::Pass, ""));
            }
        }
        let said = Said {
            seat,
            declared: self.says.len() as u64 + 1,
            words: words.map(str::to_owned),
            attempt,
            began,
            standing: Standing::Declared,
            clarification: None,
            check: None,
        };
        let mut beat = self.moved();
        beat.places = places;
        beat.says.push(said.clone());
        // The last say closes the beat: its attempts are the GM's to resolve, and with none
        // the next beat waits for the GM.
        if beat.owed(scene).is_empty() {
            if beat.in_hand().is_some() {
                beat.stage = Stage::Resolving;
            } else {
                beat = beat.closed();
            }
        }
        Ok(Next {
            beat,
            events,
            says: vec![(self.number, said)],
            questions: Vec::new(),
            answer: format!("Said in beat {}.{heard} {}", self.number, seen.join(" ")),
        })
    }

    /// Why a say for beat `number` from `seat` comes too late or too early, and what the
    /// seat can do now: the same words from its say until the next beat opens.
    fn not_now(&self, seat: &str, number: u64) -> String {
        let last = self.last;
        let said = self.said(seat).is_some();
        if number == last && said {
            return format!(
                "You have had your say in beat {number}. Each PC has one say in a beat: wait \
                 for the next."
            );
        }
        let now = if last == 0 {
            "Wait for the GM to open beat 1.".to_owned()
        } else if said {
            format!("You have had your say in beat {last}: wait for the next.")
        } else {
            format!("Beat {last} is open: have your say in it.")
        };
        format!("{} {now}", self.wrong_beat(number))
    }

    /// Why beat `number`, which is not the last to open, takes nothing from a player: only
    /// that it has closed, or that it is not open yet.
    fn wrong_beat(&self, number: u64) -> String {
        if number < self.last {
            format!("Beat {number} has closed.")
        } else {
            format!("Beat {number} is not open yet.")
        }
    }

    /// The PC `seat` asks the GM `words` in beat `number`, the one the PCs last saw open. It
    /// does not use the PC's say.
    pub fn ask(
        &self,
        scene: &Scene,
        seat: &'static str,
        number: u64,
        words: &str,
    ) -> Result<Next, String> {
        if self.stage == Stage::Ended {
            return Err(SCENE_ENDED.to_owned());
        }
        if scene.pc(seat).is_none() {
            return Err("Only a PC asks the GM a question.".to_owned());
        }
        let Some(beat) = self.asks_in().filter(|beat| *beat == number) else {
            return Err(self.not_asked_in(number));
        };
        let words = filled(Some(words)).ok_or(
            "A question needs words: ask what your PC perceives or knows, whether something \
             can be done and how hard it looks, or how a rule works.",
        )?;
        let asked = self.asked_by(seat);
        if asked >= QUESTIONS {
            return Err(format!(
                "You have asked the GM {QUESTIONS} questions in beat {beat}, as many as a PC \
                 may ask in a beat. Ask again once beat {} opens.",
                beat + 1
            ));
        }
        let question = Question {
            number: self.asked + 1,
            beat,
            seat,
            words: words.to_owned(),
            told: self.told() + 1,
            reply: None,
        };
        let events = vec![Event {
            speaker: Some(seat.to_owned()),
            question: Some(question.number),
            ..self.event(scene, Told::Between(seat), Kind::Question, beat, words)
        }];
        let mut next = self.clone();
        next.asked = question.number;
        next.questions.push(question.clone());
        let answer = format!(
            "Asked the GM. Only you and the GM see the question and its answer. You have asked \
             {} of your {QUESTIONS} questions in beat {beat}.",
            asked + 1
        );
        Ok(Next {
            beat: next,
            events,
            says: Vec::new(),
            questions: vec![question],
            answer,
        })
    }

    /// Why no question is asked in beat `number`, and where or when one is: the same words
    /// from a beat's opening until the next one opens.
    fn not_asked_in(&self, number: u64) -> String {
        let now = match self.asks_in() {
            None => "Wait for the GM to open beat 1, and ask then.".to_owned(),
            Some(beat) => format!("Ask in beat {beat}, the last to open."),
        };
        format!("{} {now}", self.wrong_beat(number))
    }

    /// The GM answers question `number` with `reply` and `words`, to the PC who asked it.
    pub fn answer_question(
        &self,
        scene: &Scene,
        number: u64,
        reply: Reply,
        words: &str,
    ) -> Result<Next, String> {
        if self.stage == Stage::Ended {
            return Err(SCENE_ENDED.to_owned());
        }
        let next = match self.waiting().next() {
            Some(question) => format!("Question {} waits for your answer.", question.number),
            None => "No question waits for your answer.".to_owned(),
        };
        let Some(question) = self
            .questions
            .iter()
            .find(|question| question.number == number)
        else {
            return Err(format!(
                "No question {number} waits for your answer. {next}"
            ));
        };
        if question.reply.is_some() {
            return Err(format!("Question {number} is answered already. {next}"));
        }
        let words = filled(Some(words)).ok_or(
            "An answer needs words: what the character can tell, what they would have to try, \
             or why it cannot be done.",
        )?;
        let answered = Question {
            reply: Some(reply),
            ..question.clone()
        };
        let events = vec![Event {
            question: Some(number),
            reply: Some(reply),
            ..self.event(
                scene,
                Told::Between(question.seat),
                Kind::Answer,
                question.beat,
                words,
            )
        }];
        let mut beat = self.clone();
        for asked in &mut beat.questions {
            if asked.number == number {
                asked.reply = Some(reply);
            }
        }
        let asker = name(scene, question.seat);
        let then = match (beat.waiting().next(), beat.stage, beat.in_hand()) {
            (Some(waiting), _, _) => format!(
                " Answer question {} from {} next.",
                waiting.number,
                name(scene, waiting.seat)
            ),
            (None, Stage::Resolving, Some(said)) => match said.awaits() {
                Some(awaited) => format!(" {}", awaited.waits(name(scene, said.seat))),
                None => format!(" Resolve {}'s attempt next.", name(scene, said.seat)),
            },
            (None, Stage::Opening, _) => format!(" Open beat {} next.", beat.number),
            _ => String::new(),
        };
        Ok(Next {
            beat,
            events,
            says: Vec::new(),
            questions: vec![answered],
            answer: format!(
                "Answered question {number}, from {asker}. Only {asker} and you see the \
                 answer.{then}"
            ),
        })
    }

    /// The attempt in hand in beat `number`, which the GM names as the PC `pc`'s, and that
    /// PC's name: what the GM acts on next, in the order the beat's attempts were declared,
    /// or why it cannot `act` on it. Resolving an attempt starts with it: any question still
    /// waiting is answered first.
    fn at_hand(
        &self,
        scene: &Scene,
        number: u64,
        pc: &str,
        act: &str,
    ) -> Result<(&Said, &'static str), String> {
        if matches!(self.stage, Stage::Opening | Stage::Resolving) {
            self.unanswered(scene, act)?;
        }
        match self.stage {
            Stage::Ended => return Err(SCENE_ENDED.to_owned()),
            Stage::Open => {
                return Err(format!(
                    "Beat {} is open: its attempts are resolved after its last say. The table \
                     waits for the say of {}.",
                    self.number,
                    list(&self.owed(scene))
                ));
            }
            Stage::Opening if self.number == 1 => {
                return Err("Nothing has been attempted yet. Open beat 1.".to_owned());
            }
            Stage::Opening => {
                return Err(format!(
                    "Every attempt of beat {} is resolved or withdrawn. Open beat {} next.",
                    self.number - 1,
                    self.number
                ));
            }
            Stage::Resolving => {}
        }
        if number != self.number {
            let when = if number < self.number {
                format!("Beat {number} has closed.")
            } else {
                format!("There is no beat {number} yet.")
            };
            return Err(format!(
                "{when} Resolve the attempts of beat {}.",
                self.number
            ));
        }
        let Some(in_hand) = self.in_hand() else {
            return Err(format!("Open beat {} next.", self.number + 1));
        };
        let first = name(scene, in_hand.seat);
        let seat = scene
            .pcs
            .iter()
            .find(|candidate| names(candidate.name, pc))
            .map(|candidate| candidate.id)
            .ok_or_else(|| format!("Name the PC whose attempt is in hand: {first}."))?;
        let named = name(scene, seat);
        match self.said(seat) {
            Some(Said { attempt: None, .. }) => {
                return Err(format!(
                    "{named} passed in beat {}: there is no attempt of theirs to resolve.",
                    self.number
                ));
            }
            Some(Said {
                standing: Standing::Resolved,
                ..
            }) => {
                return Err(format!(
                    "{named}'s attempt in beat {} is resolved already.",
                    self.number
                ));
            }
            Some(Said {
                standing: Standing::Withdrawn,
                ..
            }) => {
                return Err(format!(
                    "{named} withdrew their attempt in beat {}: it is not made.",
                    self.number
                ));
            }
            _ => {}
        }
        if seat != in_hand.seat {
            return Err(format!(
                "{named}'s attempt was declared after {first}'s. Resolve {first}'s attempt \
                 first: a beat's attempts are resolved in the order they were declared."
            ));
        }
        Ok((in_hand, named))
    }

    /// The GM asks the player of the attempt in hand in beat `number`, the PC named `pc`,
    /// its one clarification: `words`, on what they are after or how they go about it.
    pub fn clarify(
        &self,
        scene: &Scene,
        number: u64,
        pc: &str,
        words: &str,
    ) -> Result<Next, String> {
        let (in_hand, named) = self.at_hand(scene, number, pc, "ask about an attempt")?;
        if in_hand.check.is_some() {
            return Err(format!(
                "You have called a check on {named}'s attempt: a clarification comes before the \
                 check. {}",
                in_hand.next_step(named)
            ));
        }
        if in_hand.clarification.is_some() {
            return Err(format!(
                "You have asked about {named}'s attempt. Each attempt has one clarification. \
                 {}",
                in_hand.next_step(named)
            ));
        }
        let words = filled(Some(words))
            .ok_or("Ask something: a clarification has words.")?
            .to_owned();
        let seat = in_hand.seat;
        let events = vec![Event {
            resolves: Some(seat.to_owned()),
            ..self.event(
                scene,
                Told::Between(seat),
                Kind::Clarification,
                self.number,
                &words,
            )
        }];
        let asked = Said {
            clarification: Some(Clarification {
                asked: words,
                answer: None,
            }),
            ..in_hand.clone()
        };
        Ok(Next {
            beat: self.moved().with(&asked),
            events,
            says: vec![(self.number, asked)],
            questions: Vec::new(),
            answer: format!(
                "You asked {named} about the attempt. The table waits for {named} to answer, or \
                 to withdraw it."
            ),
        })
    }

    /// The GM calls a check on the attempt in hand in beat `number`, the PC named `pc`'s:
    /// how hard it is, `difficulty`, and what the character can tell is at risk, `risk`.
    /// Nothing is rolled until its player chooses to roll.
    pub fn call_check(
        &self,
        scene: &Scene,
        number: u64,
        pc: &str,
        difficulty: Option<&str>,
        risk: Option<&str>,
    ) -> Result<Next, String> {
        let (in_hand, named) = self.at_hand(scene, number, pc, "call a check")?;
        if in_hand.check.is_some() {
            return Err(format!(
                "You have called a check on {named}'s attempt. One attempt has at most one \
                 check. {}",
                in_hand.next_step(named)
            ));
        }
        if let Some(awaited) = in_hand.awaits() {
            return Err(format!("{} Call a check after that.", awaited.waits(named)));
        }
        let difficulty = filled(difficulty)
            .and_then(Difficulty::named)
            .ok_or_else(|| {
                format!(
                    "Name how hard {named}'s attempt is: {}.",
                    Difficulty::CHOICES
                )
            })?;
        let risk = filled(risk).ok_or_else(|| {
            format!(
                "Name what {named} can tell is at risk: a check names it before any die is \
                 rolled."
            )
        })?;
        let check = Check::called(difficulty, risk.to_owned());
        let seat = in_hand.seat;
        let events = vec![Event {
            resolves: Some(seat.to_owned()),
            ..self.event(scene, Told::Between(seat), Kind::Check, self.number, risk)
        }];
        let answer = format!(
            "You called a check on {named}'s attempt: {}. The table waits for {named} to roll \
             or to withdraw the attempt.",
            check.stakes()
        );
        let called = Said {
            check: Some(check),
            ..in_hand.clone()
        };
        Ok(Next {
            beat: self.moved().with(&called),
            events,
            says: vec![(self.number, called)],
            questions: Vec::new(),
            answer,
        })
    }

    /// The PC `seat` chooses to roll for the check called on its attempt in beat `number`.
    /// `dice` rolls two six-sided dice, or fails when there is no seed to roll them from:
    /// then nothing is rolled, and the check still waits. A roll made already is the roll:
    /// asked for again, it is told again, and nothing changes.
    pub fn roll(
        &self,
        scene: &Scene,
        seat: &'static str,
        number: u64,
        dice: impl FnOnce() -> std::io::Result<[u8; 2]>,
    ) -> Result<Next, String> {
        if scene.pc(seat).is_none() {
            return Err(
                "The GM does not roll: when a check is called, its attempt's player chooses \
                 to roll, and the table rolls the dice."
                    .to_owned(),
            );
        }
        let made = self
            .in_hand()
            .filter(|said| said.seat == seat && number == self.number)
            .and_then(Said::rolled);
        if let Some(check) = made {
            return Ok(Next {
                beat: self.clone(),
                events: Vec::new(),
                says: Vec::new(),
                questions: Vec::new(),
                answer: rolled(check),
            });
        }
        let waiting = self.awaited(seat, number);
        let called = waiting.and_then(|said| {
            let check = said.check.clone();
            check
                .filter(|_| said.awaits() == Some(Awaited::Check))
                .map(|check| (said, check))
        });
        let Some((said, check)) = called else {
            let why = match waiting {
                Some(_) => "The GM's clarification of your attempt waits for you: answer it or \
                            withdraw the attempt."
                    .to_owned(),
                None => self.nothing_awaits(seat, number),
            };
            return Err(format!(
                "{why} You roll only when the GM calls a check on your attempt."
            ));
        };
        let dice = dice().map_err(|_| {
            "The table could not roll: the operating system gave it no seed for the dice. \
             Nothing is rolled, and the check still waits for you: roll again, or withdraw the \
             attempt."
                .to_owned()
        })?;
        let check = check.rolled(dice);
        let answer = rolled(&check);
        let events = vec![Event {
            speaker: Some(seat.to_owned()),
            resolves: Some(seat.to_owned()),
            ..self.event(scene, Told::Between(seat), Kind::Roll, self.number, "")
        }];
        let made = Said {
            check: Some(check),
            ..said.clone()
        };
        Ok(Next {
            beat: self.moved().with(&made),
            events,
            says: vec![(self.number, made)],
            questions: Vec::new(),
            answer,
        })
    }

    /// The PC `seat` answers, in `words`, the GM's clarification of its attempt in beat
    /// `number`. The answer stays with the attempt, and adds none.
    pub fn answer(
        &self,
        scene: &Scene,
        seat: &'static str,
        number: u64,
        words: &str,
    ) -> Result<Next, String> {
        if scene.pc(seat).is_none() {
            return Err("Only a PC answers the GM about its attempt.".to_owned());
        }
        let Some(said) = self
            .awaited(seat, number)
            .filter(|said| said.awaits() == Some(Awaited::Clarification))
        else {
            return Err(format!(
                "{} You answer the GM only when it asks about your attempt.",
                self.nothing_awaits(seat, number)
            ));
        };
        let words = filled(Some(words))
            .ok_or("Answer the GM in words, or withdraw the attempt.")?
            .to_owned();
        let events = vec![Event {
            speaker: Some(seat.to_owned()),
            ..self.event(
                scene,
                Told::Between(seat),
                Kind::Clarified,
                self.number,
                &words,
            )
        }];
        let answered = Said {
            clarification: said
                .clarification
                .clone()
                .map(|clarification| Clarification {
                    answer: Some(words),
                    ..clarification
                }),
            ..said.clone()
        };
        Ok(Next {
            beat: self.moved().with(&answered),
            events,
            says: vec![(self.number, answered)],
            questions: Vec::new(),
            answer: format!(
                "Your answer is recorded with your attempt in beat {}. Only you and the GM see \
                 it, and the GM resolves the attempt.",
                self.number
            ),
        })
    }

    /// The PC `seat` withdraws its attempt in beat `number`, while what the GM asked of it
    /// waits for them. The attempt is not made, the say's words stand, and the PC attempts
    /// nothing else in the beat: the GM goes on to the next attempt.
    pub fn withdraw(&self, scene: &Scene, seat: &'static str, number: u64) -> Result<Next, String> {
        if scene.pc(seat).is_none() {
            return Err("Only a PC withdraws its attempt: the GM resolves it.".to_owned());
        }
        let Some(said) = self.awaited(seat, number) else {
            return Err(format!(
                "{} A player withdraws an attempt only while the GM's clarification of it, or a \
                 check called on it, waits for them.",
                self.nothing_awaits(seat, number)
            ));
        };
        // The seat's history gives the hidden part beside it.
        let visible = said.attempt.as_ref();
        let visible = visible.and_then(|attempt| attempt.visible.as_deref());
        let events = vec![Event {
            speaker: Some(seat.to_owned()),
            ..self.event(
                scene,
                Told::Between(seat),
                Kind::Withdrawal,
                self.number,
                visible.unwrap_or_default(),
            )
        }];
        let withdrawn = Said {
            standing: Standing::Withdrawn,
            ..said.clone()
        };
        let mut beat = self.moved().with(&withdrawn);
        if beat.in_hand().is_none() {
            beat = beat.closed();
        }
        Ok(Next {
            beat,
            events,
            says: vec![(self.number, withdrawn)],
            questions: Vec::new(),
            answer: format!(
                "You withdrew your attempt in beat {}. It is not made, and your words stand. Only \
                 you and the GM are told.",
                self.number
            ),
        })
    }

    /// The attempt of the PC `seat` in beat `number`, while what the GM asked of it waits
    /// for them.
    fn awaited(&self, seat: &str, number: u64) -> Option<&Said> {
        self.in_hand()
            .filter(|said| said.seat == seat && number == self.number && said.awaits().is_some())
    }

    /// Why nothing the GM asked of an attempt of the PC `seat` in beat `number` waits for
    /// them now, in words: what became of that attempt, as its player was told it.
    fn nothing_awaits(&self, seat: &str, number: u64) -> String {
        if self.stage == Stage::Ended {
            return SCENE_ENDED.to_owned();
        }
        if number != self.last || self.last == 0 {
            return self.wrong_beat(number);
        }
        match self.said(seat) {
            None => format!("You have no attempt in beat {number}."),
            Some(Said { attempt: None, .. }) => {
                format!("You passed in beat {number}: you have no attempt in it.")
            }
            Some(Said {
                standing: Standing::Resolved,
                ..
            }) => format!("Your attempt in beat {number} is resolved."),
            Some(Said {
                standing: Standing::Withdrawn,
                ..
            }) => format!("You have withdrawn your attempt in beat {number}."),
            Some(Said {
                check: Some(Check { roll: Some(_), .. }),
                ..
            }) => format!(
                "You have rolled for your attempt in beat {number}: nothing is withdrawn after \
                 the roll, and the GM tells what follows."
            ),
            Some(Said { check: Some(_), .. }) => format!(
                "The GM calls a check on your attempt in beat {number}: roll the dice or \
                 withdraw the attempt."
            ),
            Some(Said {
                clarification:
                    Some(Clarification {
                        answer: Some(_), ..
                    }),
                ..
            }) => format!(
                "You have answered the GM about your attempt in beat {number}, and it stands until \
                 the GM resolves it."
            ),
            Some(_) => format!("Your attempt in beat {number} stands until the GM resolves it."),
        }
    }

    /// The GM resolves the attempt of the PC named `pc` in beat `number`, telling what
    /// follows in `parts`.
    pub fn resolve(
        &self,
        scene: &Scene,
        number: u64,
        pc: &str,
        parts: &[Part],
    ) -> Result<Next, String> {
        let (in_hand, named) = self.at_hand(scene, number, pc, "resolve an attempt")?;
        if let Some(awaited) = in_hand.awaits() {
            return Err(format!("{} Resolve it after that.", awaited.waits(named)));
        }
        let seat = in_hand.seat;
        if parts.is_empty() {
            return Err(
                "Tell what follows the attempt: an outcome has at least one part.".to_owned(),
            );
        }
        let told = self.tell(scene, parts, Some(seat))?;
        if !told.reaches(seat) {
            return Err(format!(
                "Tell {named} what follows the attempt: nothing in this outcome is for them. {}",
                told.places.in_words(scene)
            ));
        }
        let began = &in_hand.began;
        // Whom the GM told what follows in the place where the attempt began.
        let there = told
            .events
            .iter()
            .filter(|passage| Places::told_where_it_began(scene, began.place.as_deref(), passage));
        let reached: Vec<String> = there.flat_map(|passage| passage.audience.clone()).collect();
        let outcome = Told::Outcome {
            by: seat,
            saw: &began.seen,
            reached: &reached,
        };
        let mut events = vec![Event {
            resolves: Some(seat.to_owned()),
            ..self.event(scene, outcome, Kind::Outcome, self.number, "")
        }];
        events.extend(told.events);
        let resolved = Said {
            standing: Standing::Resolved,
            ..in_hand.clone()
        };
        let mut beat = self.moved().with(&resolved);
        beat.places = told.places;
        let answer = match beat.in_hand() {
            Some(next) => format!(
                "{named}'s attempt is resolved. Resolve {}'s attempt next.",
                name(scene, next.seat)
            ),
            None => {
                let opening = self.number + 1;
                beat = beat.closed();
                format!(
                    "{named}'s attempt is resolved, and no attempt of beat {} is left to \
                     resolve. Open beat {opening} next.",
                    self.number
                )
            }
        };
        Ok(Next {
            beat,
            events,
            says: vec![(self.number, resolved)],
            questions: Vec::new(),
            answer,
        })
    }

    /// The beat as the seat `seat` may see it: the whole of it for the GM, and for a PC the
    /// last to open, as its player can tell where it stands.
    pub fn shown_to(&self, scene: &Scene, seat: &str) -> BeatView {
        if seat != GM {
            let beside = self.places.beside(scene, seat);
            let here = |pc: &str| pc == seat || beside.iter().any(|with| with.id == pc);
            return BeatView::Players(PlayersBeat {
                number: (self.last > 0).then_some(self.last),
                place: self.places.of(seat).map(str::to_owned),
                party: scene
                    .pcs
                    .iter()
                    .map(|pc| Companion {
                        name: pc.name.to_owned(),
                        said: here(pc.id).then(|| self.said(pc.id).is_some()),
                    })
                    .collect(),
                attempt: self.said(seat).and_then(|said| said.shown(scene)),
                in_secret: self.places.in_secret(seat),
            });
        }
        // The next beat, which waits to open or never did, has no says yet.
        let says = if self.last == self.number {
            &self.says[..]
        } else {
            &[]
        };
        BeatView::Whole(WholeBeat {
            number: self.number,
            stage: self.stage,
            said: says
                .iter()
                .map(|said| name(scene, said.seat).to_owned())
                .collect(),
            owed: self.owed(scene),
            attempts: says.iter().filter_map(|said| said.shown(scene)).collect(),
            places: self.places.each(scene),
            mistaken: self.places.mistaken(scene),
            hidden: self.places.hidden(scene),
        })
    }

    /// The beat with `said` in place of the say of its PC.
    fn with(mut self, said: &Said) -> Self {
        for given in &mut self.says {
            if given.seat == said.seat {
                given.clone_from(said);
            }
        }
        self
    }
}

/// What a list of the GM's tells, and where it leaves each PC.
struct Telling {
    /// Its passages and who goes where, in the list's order.
    events: Vec<Event>,
    places: Places,
}

impl Telling {
    /// Whether one of its passages is for the PC `seat`.
    fn reaches(&self, seat: &str) -> bool {
        let mut readers = self.events.iter().flat_map(|event| &event.audience);
        readers.any(|reader| reader == seat)
    }
}

/// What a change in free play leaves: the beat after it, what it tells, the says it gave
/// or changed with their beat, the questions it asked or answered, and what its seat is
/// answered.
pub(crate) struct Next {
    pub beat: Beat,
    pub events: Vec<Event>,
    pub says: Vec<(u64, Said)>,
    pub questions: Vec<Question>,
    pub answer: String,
}

/// What the player who rolled for `check` is told, the first time and every time after.
fn rolled(check: &Check) -> String {
    format!(
        "You rolled {}. Only you and the GM see the roll, and the GM tells what follows.",
        check.outcome()
    )
}

/// The name the scene gives the seat `seat`.
fn name(scene: &Scene, seat: &str) -> &'static str {
    scene.seat(seat).map_or("someone", |seat| seat.name)
}

/// Whether `named`, a full or first name in any case, names the PC called `full`.
fn names(full: &str, named: &str) -> bool {
    let (full, named) = (full.to_lowercase(), named.trim().to_lowercase());
    full == named || full.split_whitespace().next() == Some(named.as_str())
}

/// `text`, trimmed, unless nothing is left of it.
fn filled(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

/// An event of `kind` in beat `beat` that is told to whoever `told` says, while the PCs are in
/// `places`: the GM's, or the table's, unless a PC's `speaker` is set.
fn event(places: &Places, scene: &Scene, told: Told, kind: Kind, beat: u64, text: &str) -> Event {
    Event {
        speaker: None,
        audience: places.told(scene, told),
        text: text.trim().to_owned(),
        kind,
        beat: Some(beat),
        npc: None,
        resolves: None,
        question: None,
        reply: None,
        whispers_to: None,
        others: Vec::new(),
        place: places.at(told),
        heard_from: None,
    }
}

/// The seats of the PCs that `named` names, or why it names none.
fn pcs_named(
    scene: &Scene,
    named: &[String],
    places: &Places,
) -> Result<Vec<&'static str>, String> {
    let named = named.iter().filter_map(|named| filled(Some(named)));
    named
        .map(|named| {
            let pc = scene.pcs.iter().find(|pc| names(pc.name, named));
            pc.map(|pc| pc.id).ok_or_else(|| {
                format!(
                    "No PC of this scene is called {named}. {}",
                    places.in_words(scene)
                )
            })
        })
        .collect()
}

/// One part of the list the GM gives as it opens a beat or tells what follows an attempt: a
/// passage, who goes where, who hides from whom, or who notices whom.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Part {
    Goes(Goes),
    Hides(Hides),
    Notices(Notices),
    Passage(Passage),
}

/// Who goes to a place from this point of the list on: for the first time, or from another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goes {
    /// The PCs who go, by full or first name.
    pub who: Vec<String>,
    /// The place's name. A new one makes a new place.
    pub goes_to: String,
    /// The PCs who do not notice it, though `who` do not hide, by full or first name: those in
    /// the place left go on believing that `who` are there, and those in the place reached that
    /// they are not. Whoever comes there later sees `who`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unnoticed_by: Vec<String>,
}

/// Who hides where they are, and from whom, from this point of the list on. Whoever comes in
/// later does not see them either, unless somebody who does not hide was there and everyone there
/// noticed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hides {
    /// The PCs who hide, by full or first name.
    pub who: Vec<String>,
    /// The PCs there who do not notice where they are. The others there do, from then on.
    pub hides_from: Vec<String>,
}

/// Who notices whom from this point of the list on: that they are there, or that they are gone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notices {
    /// The PCs who notice, by full or first name.
    pub who: Vec<String>,
    /// The companions they notice.
    pub notice: Vec<String>,
}

/// Why a PC cannot do what `does` says to one of `others`, if it is one of them, as in "Ilse
/// Varrow does not hide from Ilse Varrow", or if one of `others` is in no named place yet.
fn between_others(
    scene: &Scene,
    pcs: &[&'static str],
    does: &str,
    others: &[&'static str],
    places: &Places,
) -> Result<(), String> {
    if let Some(pc) = pcs.iter().find(|pc| others.contains(pc)) {
        let pc = name(scene, pc);
        return Err(format!(
            "{pc} does not {does} {pc}. {}",
            places.in_words(scene)
        ));
    }
    all_placed(scene, others, places)
}

/// Why nothing is said yet of who notices one of `pcs`, or is noticed by them, if one of them
/// is in no named place yet.
fn all_placed(scene: &Scene, pcs: &[&'static str], places: &Places) -> Result<(), String> {
    match pcs.iter().find(|pc| places.of(pc).is_none()) {
        Some(pc) => Err(format!(
            "{} is in no named place yet: say first where each PC is, and then who does not \
             notice whom. {}",
            name(scene, pc),
            places.in_words(scene)
        )),
        None => Ok(()),
    }
}

impl Hides {
    /// Who hides, and from whom, or why they cannot.
    fn read(
        &self,
        scene: &Scene,
        places: &Places,
    ) -> Result<(Vec<&'static str>, Vec<&'static str>), String> {
        let pcs = pcs_named(scene, &self.who, places)?;
        if pcs.is_empty() {
            return Err(format!("Name the PCs who hide. {}", places.in_words(scene)));
        }
        let from = pcs_named(scene, &self.hides_from, places)?;
        all_placed(scene, &pcs, places)?;
        between_others(scene, &pcs, "hide from", &from, places)?;
        Ok((pcs, from))
    }
}

impl Notices {
    /// Who notices, and whom, or why they cannot.
    fn read(
        &self,
        scene: &Scene,
        places: &Places,
    ) -> Result<(Vec<&'static str>, Vec<&'static str>), String> {
        let pcs = pcs_named(scene, &self.who, places)?;
        let noticed = pcs_named(scene, &self.notice, places)?;
        let missing = match (pcs.is_empty(), noticed.is_empty()) {
            (true, _) => "Name the PCs who notice.",
            (false, true) => "Name whom they notice.",
            (false, false) => {
                all_placed(scene, &pcs, places)?;
                between_others(scene, &pcs, "notice", &noticed, places)?;
                return Ok((pcs, noticed));
            }
        };
        Err(format!("{missing} {}", places.in_words(scene)))
    }
}

impl Goes {
    /// Whom it puts in which place, and who does not notice, or why it cannot.
    fn read(
        &self,
        scene: &Scene,
        places: &Places,
    ) -> Result<(Vec<&'static str>, String, Vec<&'static str>), String> {
        let place = one_line(&self.goes_to);
        if place.is_empty() {
            return Err(format!(
                "Name the place the PCs go to. {}",
                places.in_words(scene)
            ));
        }
        let pcs = pcs_named(scene, &self.who, places)?;
        if pcs.is_empty() {
            return Err(format!(
                "Name the PCs who go to \"{place}\". {}",
                places.in_words(scene)
            ));
        }
        let place = places.named(&place).map_or(place.clone(), str::to_owned);
        let unnoticed_by = pcs_named(scene, &self.unnoticed_by, places)?;
        between_others(scene, &pcs, "go unnoticed by", &unnoticed_by, places)?;
        // Somebody who is there already goes nowhere, so nobody could fail to notice it.
        let already = pcs.iter().find(|pc| places.of(pc) == Some(place.as_str()));
        if let Some(pc) = already.filter(|_| !unnoticed_by.is_empty()) {
            return Err(format!(
                "{} is in \"{place}\" already. To have them hide there, say who they hide from \
                 in `hides_from`, without `goes_to`. {}",
                name(scene, pc),
                places.in_words(scene)
            ));
        }
        Ok((pcs, place, unnoticed_by))
    }
}

/// One passage of what the GM tells: narration, what a named non-player character says, or
/// what a PC said as it is heard from another place. It is for everyone in a place or for
/// named PCs, and it says which.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Passage {
    /// The non-player character who says `words`, the PC whose own words they are, or `None`
    /// for narration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    pub words: String,
    /// The place whose PCs it is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// The PCs it is for, by full or first name, wherever they are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub to: Vec<String>,
    /// Where it is heard or seen from, when that is another place than its readers', in words
    /// that fit what they know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

/// Whose words a passage gives, when they are not the GM's own.
enum Voice {
    /// A non-player character's, by the name the GM gives.
    Npc(String),
    /// The PC of this seat's, who said them.
    Pc(&'static str),
}

impl Passage {
    /// Its words, trimmed, and whose they are, or why it cannot be told. A passage needs
    /// words. A PC's are its player's alone: the GM may only quote what that PC said in the
    /// last beat to open, which is the one being resolved or, as the next opens, the one just
    /// closed, for those who hear it from another place. They are told as the PC said them.
    fn read<'a>(
        &'a self,
        scene: &Scene,
        beat: &'a Beat,
    ) -> Result<(&'a str, Option<Voice>), String> {
        let words = filled(Some(&self.words)).ok_or("A part of what you tell has no words.")?;
        let Some(speaker) = filled(self.speaker.as_deref()) else {
            return Ok((words, None));
        };
        let Some(pc) = scene.pcs.iter().find(|pc| names(pc.name, speaker)) else {
            return Ok((words, Some(Voice::Npc(speaker.to_owned()))));
        };
        let refused = |why: String| {
            let name = pc.name;
            Err(format!(
                "{name} is a PC: only their player says what they say. {why}"
            ))
        };
        let said = beat.said(pc.id).and_then(|said| said.words.as_deref());
        let Some(said) = said else {
            return refused(match beat.last {
                0 => "They have said nothing yet.".to_owned(),
                last => format!("They have said nothing in beat {last}."),
            });
        };
        let Some(quoted) = quoted_from(said, words) else {
            return refused(format!(
                "To let others hear them from another place, quote what they said, whole or \
                 one part of it. What they said in beat {}: \"{said}\"",
                beat.last
            ));
        };
        if self.heard_from().is_none() {
            return refused(
                "To let others hear their words from another place, say in `from` where they \
                 are heard from."
                    .to_owned(),
            );
        }
        Ok((quoted, Some(Voice::Pc(pc.id))))
    }

    /// Where it is heard or seen from, without a "from" that the marks put before it.
    fn heard_from(&self) -> Option<String> {
        let from = one_line(self.from.as_deref()?);
        let place = match from.split_once(' ') {
            Some((word, place)) if word.eq_ignore_ascii_case("from") => place.to_owned(),
            _ => from,
        };
        (!place.is_empty()).then_some(place)
    }

    /// Whom it is for while the PCs are in `places`, or why it is for nobody.
    fn readers(&self, scene: &Scene, places: &Places) -> Result<Readers, String> {
        let place = self.place.as_deref().map(one_line);
        let place = place.filter(|place| !place.is_empty());
        let pcs = pcs_named(scene, &self.to, places)?;
        let refused = match (place, pcs.is_empty()) {
            (Some(place), true) => match places.named(&place) {
                Some(place) => return Ok(Readers::Place(place.to_owned())),
                None => format!("Nobody is in \"{place}\" to be told a passage."),
            },
            (None, false) => return Ok(Readers::Named(pcs)),
            (None, true) => {
                "A passage does not say whom it is for: name a place, or one or more PCs."
                    .to_owned()
            }
            (Some(_), false) => {
                "A passage is for a place or for the PCs it names, not for both.".to_owned()
            }
        };
        Err(format!("{refused} {}", places.in_words(scene)))
    }
}

/// The part of `said` that `quote` quotes, as it was said: the same words in the same order,
/// with none left out between them. Case, punctuation and the kind of apostrophe may differ.
fn quoted_from<'a>(said: &'a str, quote: &str) -> Option<&'a str> {
    let (spoken, wanted) = (words_of(said), words_of(quote));
    if wanted.is_empty() {
        return None;
    }
    let plain = |word: &str| word.to_lowercase().replace('\u{2019}', "'");
    let same = |at: &&[(usize, &str)]| {
        let mut pairs = at.iter().zip(&wanted);
        pairs.all(|(one, other)| plain(one.1) == plain(other.1))
    };
    let found = spoken.windows(wanted.len()).find(same)?;
    let (first, last) = (found.first()?, found.last()?);
    // The marks that belong to its last word come with it, such as a full stop.
    let rest = &said[last.0 + last.1.len()..];
    let marks = rest.find(|c: char| c.is_whitespace() || c.is_alphanumeric());
    let end = said.len() - rest.len() + marks.unwrap_or(rest.len());
    let quotation = |c: char| matches!(c, '"' | '\u{201c}' | '\u{201d}');
    Some(said[first.0..end].trim_end_matches(quotation))
}

/// The words of `text`, each with where it starts. An apostrophe inside a word is part of it,
/// so that "can" is no word of "can't".
fn words_of(text: &str) -> Vec<(usize, &str)> {
    let mut words = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices() {
        let goes_on = || text[at + c.len_utf8()..].starts_with(char::is_alphanumeric);
        let apostrophe = matches!(c, '\'' | '\u{2019}');
        if c.is_alphanumeric() || (start.is_some() && apostrophe && goes_on()) {
            start.get_or_insert(at);
        } else if let Some(start) = start.take() {
            words.push((start, &text[start..at]));
        }
    }
    words.extend(start.map(|start| (start, &text[start..])));
    words
}

/// `text` with each run of spaces and line breaks in it as one space, and none at its ends.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A PC's say, as its seat gives it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Say {
    /// What the PC says, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// The one companion the words are whispered to, by full or first name; the GM hears them
    /// too. The PC believes that they are there. `None` for everyone in the same place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The visible part of what the PC attempts: what everyone in the same place sees them
    /// start to do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<String>,
    /// The hidden part of what the PC attempts, which only the GM is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<String>,
    /// Whether the PC passes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pass: bool,
}

/// The beat as one seat may see it: the two forms are told apart by what they hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BeatView {
    /// The GM's.
    Whole(WholeBeat),
    /// A player's.
    Players(PlayersBeat),
}

impl BeatView {
    /// The whole beat, for the GM's seat alone.
    pub fn whole(&self) -> Option<&WholeBeat> {
        match self {
            Self::Whole(beat) => Some(beat),
            Self::Players(_) => None,
        }
    }

    /// The beat as a player is shown it, for a PC's seat.
    pub fn players(&self) -> Option<&PlayersBeat> {
        match self {
            Self::Whole(_) => None,
            Self::Players(beat) => Some(beat),
        }
    }
}

/// The beat the table holds, as the GM sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WholeBeat {
    /// The beat that waits to open, is open, or is being resolved.
    pub number: u64,
    pub stage: Stage,
    /// The PCs who have had their say in this beat, in the order they had it.
    pub said: Vec<String>,
    /// The PCs whose say the beat still waits for.
    pub owed: Vec<String>,
    /// The beat's attempts, in the order they were declared.
    pub attempts: Vec<Attempted>,
    /// Each place, and who is in it: none until the GM has said where each PC is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<InPlace>,
    /// Each belief of a PC's about who is with them that is not so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mistaken: Vec<Mistaken>,
    /// The PCs whom nobody who comes to their place now sees until they notice: each who hides,
    /// and each whom somebody there has not noticed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
}

/// What a PC believes of a companion that is not so: that they are there, when they are
/// elsewhere, or that they are elsewhere.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mistaken {
    pub pc: String,
    pub companion: String,
    /// Whether the PC believes that the companion is with them.
    pub there: bool,
}

/// A place, and the names of the PCs in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InPlace {
    pub place: String,
    pub pcs: Vec<String>,
}

impl WholeBeat {
    /// The attempt in hand: the first that is neither resolved nor withdrawn.
    pub fn in_hand(&self) -> Option<&Attempted> {
        self.attempts.iter().find(|attempted| attempted.stands())
    }
}

/// The beat as a player can tell where it stands. From the player's own say until the next
/// beat opens, nothing here but who is with the PC and whether they have had their say follows
/// what others do: it holds no stage, no order of says and no other PC's attempt, which stands
/// in the seat's history alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayersBeat {
    /// The last beat to open, or none before the first one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u64>,
    /// The place the PC is in: none until the GM has said where each PC is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// The player's PC and its companions, in the party's order: who is there, with whether
    /// they have had their say in the beat, and who is elsewhere.
    pub party: Vec<Companion>,
    /// What the PC attempts in it, and what has become of that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<Attempted>,
    /// Whether the PC hides, as the GM said of them: whoever is there and has not noticed them
    /// sees nothing of what they do. Who has, or that somebody did not notice them come, it
    /// never says.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_secret: bool,
}

impl PlayersBeat {
    /// Whether the PC named `pc` has had its say in the beat: none before the first beat
    /// opens, and for a companion elsewhere.
    pub fn said(&self, pc: &str) -> Option<bool> {
        self.number?;
        self.party.iter().find(|shown| shown.name == pc)?.said
    }

    /// The names of those who are there and have had their say in the beat when `said`, or
    /// have not.
    pub fn those_who(&self, said: bool) -> Vec<String> {
        self.of_the_party(Some(said))
    }

    /// The names of the companions who are elsewhere.
    pub fn elsewhere(&self) -> Vec<String> {
        self.of_the_party(None)
    }

    fn of_the_party(&self, said: Option<bool>) -> Vec<String> {
        let those = self.party.iter().filter(|shown| shown.said == said);
        those.map(|shown| shown.name.clone()).collect()
    }
}

/// A PC's companion, or that PC itself, as its player is shown them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Companion {
    pub name: String,
    /// Whether they have had their say in the last beat to open: none for a companion
    /// elsewhere, of whom the player is shown nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<bool>,
}

/// One attempt of the beat, as the GM and its own player are shown it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attempted {
    /// The PC who attempts it.
    pub by: String,
    /// Its visible part, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<String>,
    /// Its hidden part, if it has one, which no other player is told of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<String>,
    pub resolved: bool,
    /// Whether its player withdrew it: it is not made.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub withdrawn: bool,
    /// The GM's clarification of it, with its player's answer once given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clarification: Option<Clarification>,
    /// The check the GM called on it, with the roll once made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<Check>,
}

impl Attempted {
    /// Both its parts, for the GM and its own player.
    pub fn in_words(&self) -> String {
        both_parts(self.attempt.as_deref(), self.hidden.as_deref())
    }

    /// Whether the GM's clarification of it waits for its player's answer or withdrawal.
    pub fn awaits_answer(&self) -> bool {
        let asked = self.clarification.as_ref();
        self.stands() && asked.is_some_and(|clarification| clarification.answer.is_none())
    }

    /// Whether the GM's check on it waits for its player's roll or withdrawal.
    pub fn awaits_roll(&self) -> bool {
        let called = self.check.as_ref();
        self.stands() && called.is_some_and(|check| check.roll.is_none())
    }

    /// Whether it is neither resolved nor withdrawn.
    fn stands(&self) -> bool {
        !self.resolved && !self.withdrawn
    }
}

/// The GM's one clarification of an attempt, and its player's answer once given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clarification {
    /// What the GM asked: what the PC is after, or how they go about it.
    pub asked: String,
    /// The player's answer; `None` while the clarification waits for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
}

/// The questions to the GM as one seat may see them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Questions {
    /// For a PC, the beat its question belongs to now: the one it last saw open, until the
    /// next one opens. None while it can ask none: before the first beat opens, and once the
    /// scene has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<u64>,
    /// For a PC, how many questions it has asked in that beat, of the [`QUESTIONS`] it may.
    pub asked: u64,
    /// The questions that wait for the GM's answer, in the order they were asked: every
    /// one for the GM, and a PC's own.
    pub waiting: Vec<Unanswered>,
}

/// A question that waits for the GM's answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unanswered {
    /// The number the GM answers it by. Only the GM is told it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u64>,
    /// The PC who asked it.
    pub by: String,
    pub words: String,
}
