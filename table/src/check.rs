//! The stand-in check of spec #40: how an uncertain attempt settles in free play until the
//! first rules adapter replaces it, and it is removed when that adapter's first check works
//! in free play. Nothing in an adventure or a rules adapter rests on its dice or numbers.
//!
//! The GM names how hard the attempt is, one of three difficulties, and what the character
//! can tell is at risk. The check is two six-sided dice added together: *likely* needs 6 or
//! more, *uncertain* 8 or more and *unlikely* 10 or more, about seven chances in ten, four
//! in ten and one in six. It uses no character values.
//!
//! The dice come from the shared `unfolded-random`: one generator for each roll, seeded
//! afresh from the operating system, and two dice drawn from it in order. Campaign keeps who
//! may roll, the record of the dice before anyone sees them and the retry, in the table.
//! If the operating system gives no seed, nothing is rolled.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io;
use std::sync::{Arc, Mutex};
use unfolded_random::{SeededRandom, fresh_seed};

/// How hard the GM judges an attempt it calls a check on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Likely,
    Uncertain,
    Unlikely,
}

impl Difficulty {
    const ALL: [Self; 3] = [Self::Likely, Self::Uncertain, Self::Unlikely];

    /// The total of two six-sided dice an attempt of this difficulty needs.
    pub fn needs(self) -> u8 {
        match self {
            Self::Likely => 6,
            Self::Uncertain => 8,
            Self::Unlikely => 10,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Likely => "likely",
            Self::Uncertain => "uncertain",
            Self::Unlikely => "unlikely",
        }
    }

    /// The difficulty `name` names, in any case.
    pub(crate) fn named(name: &str) -> Option<Self> {
        let name = name.trim().to_lowercase();
        Self::ALL
            .into_iter()
            .find(|difficulty| difficulty.name() == name)
    }

    /// The three difficulties and what each needs, in words.
    pub(crate) const CHOICES: &str =
        "likely, 6 or more on two dice; uncertain, 8 or more; or unlikely, 10 or more";
}

/// A check the GM called on an attempt: how hard it is, what is at risk, and the roll once
/// its player chose to roll.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub difficulty: Difficulty,
    /// The total the dice need, which the difficulty sets.
    pub needs: u8,
    /// What the character can tell is at risk, in the GM's words.
    pub risk: String,
    /// The dice, once rolled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roll: Option<Roll>,
}

impl Check {
    /// The check the GM calls: nothing is rolled yet.
    pub(crate) fn called(difficulty: Difficulty, risk: String) -> Self {
        Self {
            difficulty,
            needs: difficulty.needs(),
            risk,
            roll: None,
        }
    }

    /// The check, with `dice` rolled for it.
    pub(crate) fn rolled(self, dice: [u8; 2]) -> Self {
        let total = dice[0] + dice[1];
        Self {
            roll: Some(Roll {
                dice,
                total,
                success: total >= self.needs,
            }),
            ..self
        }
    }

    /// How hard the attempt is, in words: `uncertain, 8 or more on two dice`.
    pub(crate) fn stakes(&self) -> String {
        format!(
            "{}, {} or more on two dice",
            self.difficulty.name(),
            self.needs
        )
    }

    /// The roll, in words: `3 and 5, 8 against 8 or more: a success`. Empty while nothing
    /// is rolled.
    pub(crate) fn outcome(&self) -> String {
        self.roll.as_ref().map_or_else(String::new, |roll| {
            format!(
                "{} and {}, {} against {} or more: {}",
                roll.dice[0],
                roll.dice[1],
                roll.total,
                self.needs,
                if roll.success {
                    "a success"
                } else {
                    "a failure"
                }
            )
        })
    }
}

/// The two dice rolled for a check, their total, and whether it reached the number needed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roll {
    pub dice: [u8; 2],
    pub total: u8,
    pub success: bool,
}

/// Where the table's dice get their seeds.
#[derive(Clone, Debug, Default)]
pub struct Dice(Option<Arc<Mutex<SeedsOfEach>>>);

/// The seeds named for each PC's rolls, by its seat.
type SeedsOfEach = HashMap<&'static str, VecDeque<u64>>;

impl Dice {
    /// A fresh seed from the operating system for each roll: the owner's table.
    pub fn system() -> Self {
        Self(None)
    }

    /// Seeds named in advance, for the repository's tests alone, as a manual clock is: `seeds`
    /// holds a list for each PC's seat, and each roll for a PC takes the next of its own, so
    /// that nobody else's roll changes it. When none is left, a roll finds no seed, as when the
    /// operating system gives none.
    pub fn named<Seeds: IntoIterator<Item = u64>>(
        seeds: impl IntoIterator<Item = (&'static str, Seeds)>,
    ) -> Self {
        let seeds = seeds.into_iter();
        let seeds = seeds.map(|(seat, seeds)| (seat, seeds.into_iter().collect()));
        Self(Some(Arc::new(Mutex::new(seeds.collect()))))
    }

    /// Two six-sided dice for the PC `seat` from one fresh seed, drawn in order from one
    /// generator, or why there was no seed to draw them from.
    pub(crate) fn roll(&self, seat: &str) -> io::Result<[u8; 2]> {
        let seed = match &self.0 {
            None => fresh_seed()?,
            Some(named) => named
                .lock()
                .expect("Not poisoned")
                .get_mut(seat)
                .and_then(VecDeque::pop_front)
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no named seed is left"))?,
        };
        let mut random = SeededRandom::new(seed);
        let mut die = || u8::try_from(random.index(6) + 1).expect("A die shows 1 to 6");
        Ok([die(), die()])
    }
}
