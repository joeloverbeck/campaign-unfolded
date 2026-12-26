//! Where each PC of a scene of free play is, and who is told each entry of its history: the
//! one place at which an audience is decided (docs/foundation/playing.md, "Each character's
//! perspective").
//!
//! **A place** is a name the GM gives, such as "At the landing". Every PC is in exactly one
//! once the first beat has opened, and a new name makes a new place. A place is there while
//! somebody is in it. In a table from before places, everyone is together in no named place
//! until the GM opens the next beat.
//!
//! **What each PC believes** of each companion is that they are there or that they are
//! elsewhere. It follows the truth unless the GM says that the PC does not notice somebody who
//! goes, comes or hides. [`Places`] keeps the beliefs that are mistaken, and [`Places::follows`]
//! is the one place at which one begins or ends:
//! - Who goes to a place sees who is there, but for whoever hides there. Each PC in the place
//!   left and in the place reached sees them go and come, but for those who do not notice. One
//!   who came openly and was missed is seen by whoever comes later.
//! - Who hides, as the GM says, is elsewhere for those there who do not notice them, and there
//!   for each of the others, who notices them from then on. Whoever comes in later does not see
//!   them, until they are found, speak aloud or go to another place. They are found once
//!   somebody who does not hide is there and everyone there has noticed them, whether as they
//!   hide or later ([`Places::finds`]). Who hides with nobody else there is not found, nor is
//!   one whose deceived companions have left. Nor is anyone found by a companion's words
//!   aloud: of two who hide together, the silent one hides on when the other speaks.
//! - Words aloud make their speaker known to everyone there, and a whisper to the one it is for.
//!
//! **What the one concerned can tell.** A PC knows that they hide, because the GM says so of
//! them. That somebody did not notice them come or go is not theirs to know, so nothing their
//! player is shown, asked, answered or told by a mark goes by it ([`Places::in_secret`]).
//!
//! What a player is shown, asked and answered goes by what their PC believes
//! ([`Places::beside`]); who receives an entry goes by who is there ([`Places::told`]).
//!
//! **Who is told.** The table records with each entry the seats that receive it, and no seat's
//! history, count or wake holds anything else. [`Places::told`] works those seats out for each
//! kind of entry ([`Told`]). The GM receives everything. The scene's end, which free play
//! shares with prepared scenes, is told to everyone.

use crate::beats::{InPlace, Mistaken};
use crate::render::{in_each, list};
use crate::scene::{GM, Pc, Scene};
use crate::store::Event;
use crate::table::Kind;
use std::collections::{BTreeMap, BTreeSet};

/// Where each PC is, and what each believes of who is there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Places {
    /// The place of each PC, by its seat. One that is missing is in no named place, together
    /// with every other that is missing.
    at: BTreeMap<&'static str, String>,
    /// Each PC and a companion of whom it believes what is not so: that they are elsewhere
    /// when they are there, or there when they are elsewhere.
    mistaken: BTreeSet<(&'static str, &'static str)>,
    /// The PCs that hid, as the GM said, and that whoever comes to their place later does not
    /// see: they have not been found since.
    hiding: BTreeSet<&'static str>,
    /// The PCs that hid, as the GM said, and have not spoken aloud or gone to another place
    /// since. Who has noticed them is not theirs to know, so it changes nothing here: what
    /// their player reads names nobody who may not have.
    in_secret: BTreeSet<&'static str>,
}

/// Whom a passage of the GM's is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Readers {
    /// Everyone in this place.
    Place(String),
    /// These PCs, wherever they are.
    Named(Vec<&'static str>),
}

/// An entry of free play, as far as who receives it goes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Told<'a> {
    /// The table marks where a beat opens: each player is told, with their own place.
    Opening,
    /// A PC goes to a place. Each player is shown their own place, and nothing says that
    /// anybody went, nor that anybody hides there.
    Goes(&'a str),
    /// A PC notices that a companion is in this place with them, or that they are gone. Each
    /// player is shown who their PC believes is there, and nothing says more.
    Notices(Option<&'a str>),
    /// A passage of the GM's: narration, or what a non-player character says.
    Passage(&'a Readers),
    /// A PC's words aloud.
    Aloud(&'a str),
    /// A PC's words to one companion.
    Whisper { by: &'a str, to: &'a str },
    /// The table marks that a PC whispers to a companion, with none of the words: it is for
    /// whoever else is there and believes that both are.
    Whispering { by: &'a str, to: &'a str },
    /// The visible part of what a PC attempts: what the companions there who know that the PC
    /// is there see them start to do.
    Attempt(&'a str),
    /// What a PC attempts while they believe that nobody is there: the GM alone is told it.
    Alone(&'a str),
    /// What stays between one player and the GM: the hidden part of an attempt, a pass, a
    /// question and its answer, a clarification and its answer, a check, its roll and a
    /// withdrawal.
    Between(&'a str),
    /// The table marks that what follows is the outcome of the attempt of the PC `by`. It is
    /// for that player, and for whoever `saw` the attempt begin and is `reached` by what the
    /// GM tells the place where it began. Anyone else would read whose attempt it followed.
    Outcome {
        by: &'a str,
        saw: &'a [String],
        reached: &'a [String],
    },
}

/// How a passage told to some PCs by name is marked for one of them, when not every companion
/// they believe to be beside them is told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Noticed {
    /// The companions beside them who are told it too, by name: nobody when they alone are.
    With(Vec<String>),
    /// They hide, and are told no more than that not everyone there notices it. To name a
    /// companion who does, or to say that nobody does, would say who has noticed them.
    NotByAll,
}

/// Of `events`, which follow the table's mark of a beat's opening in the record, those of the
/// list that the GM opened it with.
pub(crate) fn opening(events: &[Event]) -> &[Event] {
    use Kind::{Goes, Hides, Narration, Notices, Speech};
    let of_the_list = |event: &&Event| {
        event.resolves.is_none()
            && matches!(event.kind, Goes | Hides | Narration | Notices | Speech)
    };
    &events[..events.iter().take_while(of_the_list).count()]
}

impl Places {
    /// Where the PCs are, and what each believes, after all of `events`, the whole record.
    pub fn standing<'a>(scene: &Scene, events: impl IntoIterator<Item = &'a Event>) -> Self {
        Self::default().after(scene, events)
    }

    /// Where the PCs are, and what each believes, once `events`, the next in the record, have
    /// happened: for a beat's [`opening`], as the beat opens.
    pub fn after<'a>(&self, scene: &Scene, events: impl IntoIterator<Item = &'a Event>) -> Self {
        let mut places = self.clone();
        for event in events {
            places.follows(scene, event);
        }
        places
    }

    /// What `event`, the next in the record, changes: where a PC is, and who believes what.
    pub fn follows(&mut self, scene: &Scene, event: &Event) {
        let id = |seat: &str| scene.pc(seat).map(|pc| pc.id);
        let Some(pc) = event.speaker.as_deref().and_then(id) else {
            return;
        };
        let others: Vec<&'static str> = event.others.iter().filter_map(|pc| id(pc)).collect();
        // Who hides on, though everyone there knows of them: those they deceived have left, or
        // a companion who hid beside them has spoken.
        let hiding = self.hiding.iter().copied();
        let left_hidden: Vec<&'static str> = hiding.filter(|hid| self.found(scene, hid)).collect();
        match event.kind {
            Kind::Goes => {
                if let Some(place) = &event.place {
                    self.goes(scene, pc, place, &others);
                }
            }
            Kind::Hides => {
                // Whoever is there and is not said to miss them notices them from now on.
                let there = scene.pcs.iter().map(|other| other.id);
                for other in there.filter(|other| *other != pc) {
                    if self.together(other, pc) {
                        self.believes(other, pc, !others.contains(&other));
                    }
                }
                self.in_secret.insert(pc);
                // Two may hide together, one after the other in the record: the first is not
                // found by the second.
                for hid in scene.pcs.iter().map(|other| other.id) {
                    if self.in_secret(hid) && self.together(hid, pc) && !self.found(scene, hid) {
                        self.hiding.insert(hid);
                    }
                }
                self.finds(scene, pc, &[pc], &left_hidden);
            }
            Kind::Notices => {
                for companion in &others {
                    self.mistaken.remove(&(pc, *companion));
                }
                self.finds(scene, pc, &others, &left_hidden);
            }
            Kind::Words => {
                let known = |(holder, of): &(&str, &str)| *of == pc && self.together(holder, pc);
                let ends: Vec<_> = self.mistaken.iter().copied().filter(known).collect();
                for belief in ends {
                    self.mistaken.remove(&belief);
                }
                // Whoever hides beside them and is silent hides on.
                self.hiding.remove(pc);
                self.in_secret.remove(pc);
            }
            Kind::Whisper => {
                let to = event.whispers_to.as_deref().and_then(id);
                if let Some(to) = to.filter(|to| self.together(to, pc)) {
                    self.mistaken.remove(&(to, pc));
                }
                self.finds(scene, pc, &[], &left_hidden);
            }
            _ => {}
        }
    }

    /// The PC `pc` goes to `place`, which those of `unnoticed_by` do not notice, neither where
    /// it was nor there: each of them goes on believing what it did.
    fn goes(
        &mut self,
        scene: &Scene,
        pc: &'static str,
        place: &str,
        unnoticed_by: &[&'static str],
    ) {
        let others = || {
            scene
                .pcs
                .iter()
                .map(|pc| pc.id)
                .filter(|other| *other != pc)
        };
        let believed: Vec<(&'static str, bool)> = others()
            .map(|other| (other, self.believes_there(other, pc)))
            .collect();
        let left: Vec<&'static str> = others().filter(|it| self.together(it, pc)).collect();
        self.at.insert(pc, place.to_owned());
        self.hiding.remove(pc);
        self.in_secret.remove(pc);
        for (other, believed) in believed {
            let there = self.together(pc, other);
            let sees = there && !self.hiding.contains(other);
            self.believes(pc, other, sees);
            let perceives = there || left.contains(&other);
            let notices = perceives && !unnoticed_by.contains(&other);
            self.believes(other, pc, if notices { there } else { believed });
        }
    }

    /// The PC `holder` believes from now on that the PC `of` is there, or that they are not.
    fn believes(&mut self, holder: &'static str, of: &'static str, there: bool) {
        if there == self.together(holder, of) {
            self.mistaken.remove(&(holder, of));
        } else {
            self.mistaken.insert((holder, of));
        }
    }

    /// Whether the PC `holder` believes that the PC `of` is with them.
    pub fn believes_there(&self, holder: &str, of: &str) -> bool {
        let mut mistaken = self.mistaken.iter();
        let mistaken = mistaken.any(|(who, whom)| *who == holder && *whom == of);
        self.together(holder, of) != mistaken
    }

    /// What the PC `by` has just done, or is said to notice, may end the hiding of whoever
    /// hides in the same place: of each who is [`found`](Self::found) there now. One of
    /// `left_hidden`, of whom everyone there knew before, hides on, unless they are one of
    /// `named`, whom the GM has just spoken of. Nobody is found by somebody's leaving, which
    /// asks nothing here.
    fn finds(&mut self, scene: &Scene, by: &str, named: &[&str], left_hidden: &[&str]) {
        for hid in scene.pcs.iter().map(|pc| pc.id) {
            let asked = named.contains(&hid) || !left_hidden.contains(&hid);
            if asked && self.together(hid, by) && self.found(scene, hid) {
                self.hiding.remove(hid);
            }
        }
    }

    /// Whether everyone who is with the PC `pc` knows that they are there, and one of them at
    /// least does not hide.
    fn found(&self, scene: &Scene, pc: &str) -> bool {
        let others = || {
            let pcs = scene.pcs.iter().map(|other| other.id);
            pcs.filter(|other| *other != pc && self.together(other, pc))
        };
        others().all(|other| self.knows(other, pc)) && others().any(|other| !self.in_secret(other))
    }

    /// Whether the PC `pc` hides, as the GM said, and has neither spoken aloud nor gone to
    /// another place since: what their player can tell of being hidden. That somebody has not
    /// noticed one who came openly is the GM's alone to know.
    pub fn in_secret(&self, pc: &str) -> bool {
        self.in_secret.contains(pc)
    }

    /// Each belief that is not so, in the party's order, for the GM.
    pub fn mistaken(&self, scene: &Scene) -> Vec<Mistaken> {
        let pcs = || scene.pcs.iter();
        let pairs = pcs().flat_map(|holder| pcs().map(move |of| (holder, of)));
        pairs
            .filter(|(holder, of)| self.mistaken.contains(&(holder.id, of.id)))
            .map(|(holder, of)| Mistaken {
                pc: holder.name.to_owned(),
                companion: of.name.to_owned(),
                there: self.believes_there(holder.id, of.id),
            })
            .collect()
    }

    /// The names of the PCs that whoever comes to their place now does not see, for the GM.
    pub fn hidden(&self, scene: &Scene) -> Vec<String> {
        let hidden = scene.pcs.iter().filter(|pc| self.hiding.contains(pc.id));
        hidden.map(|pc| pc.name.to_owned()).collect()
    }

    /// The seats that receive the entry `told`, the GM's first.
    pub fn told(&self, scene: &Scene, told: Told) -> Vec<String> {
        let holds = |seats: &[String], pc: &str| seats.iter().any(|seat| seat == pc);
        let receives = |pc: &str| match told {
            Told::Opening => true,
            Told::Goes(_) | Told::Notices(_) => false,
            Told::Passage(Readers::Place(place)) => self.of(pc) == Some(place),
            Told::Passage(Readers::Named(pcs)) => pcs.contains(&pc),
            Told::Aloud(by) => self.together(by, pc),
            Told::Attempt(by) => self.knows(pc, by),
            Told::Whisper { by, to } => pc == by || (pc == to && self.together(by, to)),
            // Whom it is to may have slipped away, and look present to whoever sees it.
            Told::Whispering { by, to } => {
                pc != by && pc != to && self.knows(pc, by) && self.believes_there(pc, to)
            }
            Told::Alone(player) | Told::Between(player) => pc == player,
            Told::Outcome { by, saw, reached } => {
                pc == by || (holds(saw, pc) && holds(reached, pc))
            }
        };
        scene
            .seats()
            .map(|seat| seat.id)
            .filter(|seat| *seat == GM || receives(seat))
            .map(str::to_owned)
            .collect()
    }

    /// The place the entry `told` belongs to, when it is for whoever is there or whispered to
    /// somebody there: none for what goes to particular seats wherever they are.
    pub fn at(&self, told: Told) -> Option<String> {
        match told {
            Told::Passage(Readers::Place(place)) => Some(place.clone()),
            Told::Aloud(by)
            | Told::Attempt(by)
            | Told::Alone(by)
            | Told::Goes(by)
            | Told::Whisper { by, .. }
            | Told::Whispering { by, .. } => self.of(by).map(str::to_owned),
            Told::Notices(Some(place)) => Some(place.to_owned()),
            _ => None,
        }
    }

    /// Whether whoever saw an attempt begin in the place `began` may read `passage` as what
    /// became of it: only what is told to that place, and is not heard from another, is.
    /// Whoever is told it elsewhere or by name would learn whose attempt it followed. In a
    /// table from before places, everyone was told everything.
    pub fn told_where_it_began(scene: &Scene, began: Option<&str>, passage: &Event) -> bool {
        let place = passage.place.as_deref();
        let told = |seat: &str| passage.audience.iter().any(|reader| reader == seat);
        let everyone = || scene.seats().all(|seat| told(seat.id));
        passage.heard_from.is_none() && place == began && (place.is_some() || everyone())
    }

    /// How a passage for the PCs `readers` by name is marked for the PC `pc`, one of them: by
    /// which of the companions it believes are beside it are told it too. None when all of them
    /// are, so that nothing marks it.
    pub fn noticed(&self, scene: &Scene, pc: &str, readers: &[String]) -> Option<Noticed> {
        let beside = self.beside(scene, pc).into_iter();
        let (notice, miss): (Vec<&Pc>, Vec<&Pc>) =
            beside.partition(|with| readers.iter().any(|reader| reader == with.id));
        if miss.is_empty() {
            None
        } else if self.in_secret(pc) {
            Some(Noticed::NotByAll)
        } else {
            let names = notice.iter().map(|with| with.name.to_owned());
            Some(Noticed::With(names.collect()))
        }
    }

    /// What the PC `pc` knows of who is where: its own place, and who it believes is beside it.
    pub fn known_to(&self, scene: &Scene, pc: &str) -> (Option<String>, Vec<&'static str>) {
        let beside = self.beside(scene, pc).into_iter().map(|with| with.id);
        (self.of(pc).map(str::to_owned), beside.collect())
    }

    /// The place the PC `seat` is in, if it is in a named one.
    pub fn of(&self, seat: &str) -> Option<&str> {
        self.at.get(seat).map(String::as_str)
    }

    /// Whether two PCs are in the same place.
    pub fn together(&self, one: &str, other: &str) -> bool {
        self.of(one) == self.of(other)
    }

    /// Whether the PC `pc` is where the PC `other` is, and knows it.
    fn knows(&self, pc: &str, other: &str) -> bool {
        self.together(pc, other) && self.believes_there(pc, other)
    }

    /// The other PCs that the PC `seat` believes are with it, in the party's order.
    pub fn beside(&self, scene: &Scene, seat: &str) -> Vec<&'static Pc> {
        let others = scene.pcs.iter().filter(|pc| pc.id != seat);
        others
            .filter(|pc| self.believes_there(seat, pc.id))
            .collect()
    }

    /// The names of the PCs that are where `event`'s PC is and are not told it.
    pub fn missed_by(&self, scene: &Scene, event: &Event) -> Vec<String> {
        let Some(by) = event.speaker.as_deref() else {
            return Vec::new();
        };
        let there = scene.pcs.iter().filter(|pc| self.together(pc.id, by));
        let missed = there.filter(|pc| !event.audience.iter().any(|told| told == pc.id));
        missed.map(|pc| pc.name.to_owned()).collect()
    }

    /// The place somebody is in that `name` names, in any case, as the GM first wrote it.
    pub fn named(&self, name: &str) -> Option<&str> {
        let name = name.to_lowercase();
        let mut places = self.at.values().map(String::as_str);
        places.find(|place| place.to_lowercase() == name)
    }

    /// The PCs that are in no named place, in the party's order.
    pub fn unplaced(&self, scene: &Scene) -> Vec<String> {
        let unplaced = scene.pcs.iter().filter(|pc| self.of(pc.id).is_none());
        unplaced.map(|pc| pc.name.to_owned()).collect()
    }

    /// Each place and who is in it: the places in the order of the party's first there.
    pub fn each(&self, scene: &Scene) -> Vec<InPlace> {
        let mut each: Vec<InPlace> = Vec::new();
        for pc in scene.pcs {
            let Some(place) = self.of(pc.id) else {
                continue;
            };
            let name = pc.name.to_owned();
            match each.iter_mut().find(|there| there.place == place) {
                Some(there) => there.pcs.push(name),
                None => each.push(InPlace {
                    place: place.to_owned(),
                    pcs: vec![name],
                }),
            }
        }
        each
    }

    /// Which places there are and who is in each, in words for the GM.
    pub fn in_words(&self, scene: &Scene) -> String {
        let each = in_each(&self.each(scene));
        let unplaced = self.unplaced(scene);
        match (each.is_empty(), unplaced.as_slice()) {
            (true, _) => "The PCs are in no named place yet.".to_owned(),
            (false, []) => format!("The places now: {each}."),
            (false, unplaced) => format!(
                "The places now: {each}. In no named place yet: {}.",
                list(unplaced)
            ),
        }
    }
}
