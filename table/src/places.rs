//! Where each PC of a scene of free play is, and who is told each entry of its history: the
//! one place at which an audience is decided (docs/foundation/playing.md, "Each character's
//! perspective").
//!
//! **A place** is a name the GM gives, such as "At the landing". Every PC is in exactly one
//! once the first beat has opened, and a new name makes a new place. A place is there while
//! somebody is in it. In a table from before places, everyone is together in no named place
//! until the GM opens the next beat.
//!
//! **Who is told.** The table records with each entry the seats that receive it, and no seat's
//! history, count or wake holds anything else. [`Places::told`] works those seats out for each
//! kind of entry ([`Told`]). The GM receives everything. The scene's end, which free play
//! shares with prepared scenes, is told to everyone.

use crate::beats::InPlace;
use crate::render::{in_each, list};
use crate::scene::{GM, Pc, Scene};
use crate::store::Event;
use std::collections::BTreeMap;

/// Where each PC is, by its seat. One that is missing is in no named place, together with
/// every other that is missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Places(BTreeMap<&'static str, String>);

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
    /// anybody went.
    Goes(&'a str),
    /// A passage of the GM's: narration, or what a non-player character says.
    Passage(&'a Readers),
    /// A PC's words aloud.
    Aloud(&'a str),
    /// A PC's words to one companion.
    Whisper { by: &'a str, to: &'a str },
    /// The table marks that a PC whispers to a companion, with none of the words: it is for
    /// whoever else is there.
    Whispering { by: &'a str, to: &'a str },
    /// The visible part of what a PC attempts: what the companions there see them start to do.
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

/// A PC went to a place, as the record keeps it.
#[derive(Clone, Debug)]
pub(crate) struct Went {
    pub seat: &'static str,
    pub place: String,
    /// The beat whose opening said so, or in which an outcome did.
    pub beat: u64,
    pub as_it_opened: bool,
}

impl Places {
    /// Where the PCs are after all of `went`, in the record's order.
    pub fn after<'a>(went: impl IntoIterator<Item = &'a Went>) -> Self {
        let went = went.into_iter();
        Self(went.map(|went| (went.seat, went.place.clone())).collect())
    }

    /// Where the PCs were once beat `beat` had opened, by `went`, everything the record holds.
    pub fn as_opened(went: &[Went], beat: u64) -> Self {
        Self::after(
            went.iter()
                .filter(|went| went.beat < beat || (went.beat == beat && went.as_it_opened)),
        )
    }

    /// The seats that receive the entry `told`, the GM's first.
    pub fn told(&self, scene: &Scene, told: Told) -> Vec<String> {
        let holds = |seats: &[String], pc: &str| seats.iter().any(|seat| seat == pc);
        let receives = |pc: &str| match told {
            Told::Opening => true,
            Told::Goes(_) => false,
            Told::Passage(Readers::Place(place)) => self.of(pc) == Some(place),
            Told::Passage(Readers::Named(pcs)) => pcs.contains(&pc),
            Told::Aloud(by) | Told::Attempt(by) => self.together(by, pc),
            Told::Whisper { by, to } => pc == by || (pc == to && self.together(by, to)),
            Told::Whispering { by, to } => pc != by && pc != to && self.together(by, pc),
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

    /// Whom a passage for the PCs `readers` by name is marked as noticed with, as the PC `pc`,
    /// one of them, is shown it: the others of them that are beside it. None when nobody
    /// beside it misses the passage, so that nothing marks it.
    pub fn noticed_with(&self, scene: &Scene, pc: &str, readers: &[String]) -> Option<Vec<String>> {
        let beside = self.beside(scene, pc).into_iter();
        let (notice, miss): (Vec<&Pc>, Vec<&Pc>) =
            beside.partition(|with| readers.iter().any(|reader| reader == with.id));
        let names = notice.iter().map(|with| with.name.to_owned()).collect();
        (!miss.is_empty()).then_some(names)
    }

    /// The place the PC `seat` is in, if it is in a named one.
    pub fn of(&self, seat: &str) -> Option<&str> {
        self.0.get(seat).map(String::as_str)
    }

    /// Whether two PCs are in the same place.
    fn together(&self, one: &str, other: &str) -> bool {
        self.of(one) == self.of(other)
    }

    /// The other PCs that are with the PC `seat`, in the party's order.
    pub fn beside(&self, scene: &Scene, seat: &str) -> Vec<&'static Pc> {
        let others = scene.pcs.iter().filter(|pc| pc.id != seat);
        others.filter(|pc| self.together(seat, pc.id)).collect()
    }

    /// The PC `seat` is in `place` from now on.
    pub fn puts(&mut self, seat: &'static str, place: String) {
        self.0.insert(seat, place);
    }

    /// The place somebody is in that `name` names, in any case, as the GM first wrote it.
    pub fn named(&self, name: &str) -> Option<&str> {
        let name = name.to_lowercase();
        let mut places = self.0.values().map(String::as_str);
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
