//! What the table told others and not a seat, looked for in everything that seat's sessions
//! were told: a part of the owner's inspection of a seat ([`crate::boundary::inspect`]).
//!
//! The table's record names, with each entry, the seats that received it. This search rests on
//! that alone and asks nothing of what kind of entry it is, so a kind added later is searched
//! for from its first day. The GM receives every entry, so for the GM's seat nothing is left to
//! look for.
//!
//! What the seat may read all the same is no finding: what the scene gives it, what the table
//! told it in another entry, its own words among them, and the table's stock words. A seat that
//! was told a passage twice, once by mistake, is therefore not caught.

use crate::boundary::{IDENTIFYING_WORDS, of_record, words};
use crate::bridge::Role;
use crate::scene::Scene;
use crate::store::Event;
use std::collections::HashMap;
use std::path::Path;

/// The words of one text, with where each of them stands.
struct Text {
    words: Vec<String>,
    at: HashMap<String, Vec<usize>>,
}

impl Text {
    fn new(text: &str) -> Self {
        let words = words(text);
        let mut at: HashMap<String, Vec<usize>> = HashMap::new();
        for (number, word) in words.iter().enumerate() {
            at.entry(word.clone()).or_default().push(number);
        }
        Self { words, at }
    }

    /// Whether the words `passage` stand in it together and in order.
    fn holds(&self, passage: &[String]) -> bool {
        let starts = passage.first().and_then(|first| self.at.get(first));
        starts
            .into_iter()
            .flatten()
            .any(|start| self.words[*start..].starts_with(passage))
    }
}

/// What a seat was told, and what of it is its own to know.
struct Seeking {
    /// Each text the seat was told, with its line in the seat's record.
    texts: Vec<(usize, Text)>,
    /// What the seat may read, whoever else was told it too.
    own: Vec<Text>,
}

impl Seeking {
    /// The lines of the seat's record that hold `passage`, when it is long enough to show where
    /// it came from and not the seat's own to know.
    fn seek(&self, passage: &str) -> Vec<usize> {
        let sought = words(passage);
        if sought.len() < IDENTIFYING_WORDS || self.own.iter().any(|own| own.holds(&sought)) {
            return Vec::new();
        }
        let found = self.texts.iter().filter(|(_, text)| text.holds(&sought));
        found.map(|(at, _)| *at).collect()
    }
}

/// Report, into `out`, each passage of eight words or more that the table `told` others and not
/// `seat`, found word for word in `texts`, what the seat was told: by its number in the table's
/// history and its lines of the seat's `record`, quoting none of it. A passage not found whole
/// is looked for by its sentences. Whether none was found.
pub fn reached(
    scene: &Scene,
    seat: &str,
    texts: &[(usize, String)],
    told: &[Event],
    record: &Path,
    out: &mut String,
) -> bool {
    let received = |event: &Event| event.audience.iter().any(|reader| reader == seat);
    // One text, for a passage told to others may be two that the seat was told in a row.
    let itself: Vec<&str> = told
        .iter()
        .filter(|event| received(event))
        .map(|event| event.text.as_str())
        .collect();
    let mut own = vec![Text::new(&itself.join("\n"))];
    own.extend(scene.given(seat).into_iter().map(Text::new));
    let stock = crate::bridge::stock(Role::of(seat, scene));
    own.extend(stock.iter().map(|text| Text::new(text)));
    // The table marks each beat's opening, so it has told no more beats than entries.
    own.extend((1..=told.len() as u64).map(|beat| Text::new(&crate::render::stock(beat))));
    let seeking = Seeking {
        texts: texts
            .iter()
            .map(|(at, text)| (*at, Text::new(text)))
            .collect(),
        own,
    };

    let (mut sought, mut short, mut passed) = (0, 0, true);
    for (number, event) in told.iter().enumerate() {
        // The table's own marks have no words.
        if received(event) || words(&event.text).is_empty() {
            continue;
        }
        if words(&event.text).len() < IDENTIFYING_WORDS {
            short += 1;
            continue;
        }
        sought += 1;
        let entry = format!("Entry {} of the table's history", number + 1);
        let whole = seeking.seek(&event.text);
        let found = if whole.is_empty() {
            crate::rehearsal::sentences(&event.text)
                .into_iter()
                .map(|(at, sentence)| (format!("{entry}, {at},"), seeking.seek(&sentence)))
                .collect()
        } else {
            vec![(entry, whole)]
        };
        for (position, at) in found {
            if at.is_empty() {
                continue;
            }
            passed = false;
            out.push_str(&format!(
                "  ! {position} was found word for word in what it was told, at {}, though the \
                 table told it to others and not to this seat.\n",
                of_record(at.into_iter(), record)
            ));
        }
    }
    out.push_str(&match (sought + short, sought) {
        (0, _) => "  The table told others nothing that it did not tell this seat.\n".to_owned(),
        (_, 0) => format!(
            "  No passage that the table told others and not this seat has {IDENTIFYING_WORDS} \
             words or more, so none was looked for.\n"
        ),
        _ if passed => "  No passage that the table told others and not this seat was found word \
                        for word in what it was told.\n"
            .to_owned(),
        _ => "  ! A passage that the table told others and not this seat was found word for word \
              in what it was told.\n"
            .to_owned(),
    });
    if sought + short > 0 {
        out.push_str(&format!(
            "  Passages that the table told others and not this seat: {sought} of \
             {IDENTIFYING_WORDS} words or more, each looked for whole and then by its sentences \
             of {IDENTIFYING_WORDS} words or more, and {short} shorter, too short to show where \
             they came from. Words that the scene gives this seat, that the table told it in \
             another entry, that it said itself or that are the table's stock words are not \
             counted as found. A passage retold in other words is not found.\n"
        ));
    }
    passed
}
