//! What one player can tell of what the others and the GM do, in free play: nothing that did
//! not reach their character (docs/foundation/playing.md, "Each character's perspective";
//! spec #205, "What a seat is shown"). Two scenes that differ only in what a seat is not told
//! are compared by every answer that seat gets, whole (`table/tests/scene`), at a table in
//! this process that answers it as the running table does. One of the seats compared is a
//! session's, and the other is the owner's at the window.
//!
//! [`apart`] plays a scene whose party is divided, in which everything that differs is done in
//! another place than the compared seats' characters are in.

mod scene;
mod support;

use campaign_table::Caller;
use campaign_table::bridge::{Role, tool_names};
use scene::{
    FAILS, SUCCEEDS, Scene, Step, Watched, kinds, once_said, probes, quietly, same, store,
};
use serde_json::{Value, json};
use std::path::Path;
use support::QUIT_AGAIN;
use support::free::{
    IN_THE_MILL as MILL, LANDING, YARD, acts, args, goes, hides, landing, narration, notices,
    opening, outcome, seated, told_in, told_to, unnoticed, waits,
};
use support::play::{Agent, Owner};

/// A point of [`played`] at which the others and the GM do something of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    /// The beat is open, and nobody has had their say.
    BeforeTheSays,
    /// Garrow alone has had his say.
    GarrowSaid,
    /// Everyone has had their say, and Garrow's attempt is in hand.
    InHand,
    /// The GM has told what follows Garrow's attempt, or he has withdrawn it.
    AfterHis,
    /// The beat's last attempt is resolved, and the next beat waits for the GM.
    NextWaits,
}

/// How a scene differs from the plain one: what is done at which point of it, all of it
/// between Garrow's player and the GM.
struct Difference {
    what: &'static str,
    steps: Vec<(At, Vec<Step>)>,
    seed: u64,
    /// Whether Garrow withdraws his attempt, so that the GM tells no outcome of it.
    withdrawn: bool,
    /// The kinds of entry it adds to the GM's history, and how many of each.
    adds: Vec<(&'static str, usize)>,
}

impl Difference {
    fn new(
        what: &'static str,
        steps: Vec<(At, Vec<Step>)>,
        adds: &[(&'static str, usize)],
    ) -> Self {
        Self {
            what,
            steps,
            seed: SUCCEEDS,
            withdrawn: false,
            adds: adds.to_vec(),
        }
    }

    fn withdraws(mut self) -> Self {
        self.withdrawn = true;
        self
    }

    /// The steps at the point `at`.
    fn at(&self, at: At) -> Vec<Step> {
        let steps = self.steps.iter().filter(|(when, _)| *when == at);
        steps.flat_map(|(_, steps)| steps.clone()).collect()
    }
}

/// A question of `seat`'s, and the GM's answer.
fn asks(seat: &'static str, words: &str) -> Vec<Step> {
    vec![
        (seat, "ask", json!({"beat": 1, "words": words})),
        (
            "gm",
            "answer_question",
            json!({"words": format!("{words} So it seems.")}),
        ),
    ]
}

fn clarifies() -> Step {
    let words = json!({"beat": 1, "pc": "Garrow", "words": "To break it, or to test it?"});
    ("gm", "ask_about_attempt", words)
}

fn clarified() -> Step {
    (
        "garrow",
        "answer_gm",
        json!({"beat": 1, "words": "To break it."}),
    )
}

fn calls_a_check() -> Step {
    let check =
        json!({"beat": 1, "pc": "Garrow", "difficulty": "uncertain", "risk": "The bar cracks."});
    ("gm", "call_check", check)
}

fn rolls() -> Step {
    ("garrow", "roll_dice", json!({"beat": 1}))
}

fn withdraws() -> Step {
    ("garrow", "withdraw_attempt", json!({"beat": 1}))
}

/// What the seats of Maren, a session's, and Ilse, the owner's at the window, were given
/// through one scene, and the kinds of entry in the GM's history.
struct Played {
    watched: [Watched; 2],
    happened: Vec<String>,
}

fn attempts(attempt: &str) -> Value {
    json!({"beat": 1, "attempt": attempt})
}

/// One beat with an attempt each from Garrow, Maren and Ilse and a question of Maren's, and
/// the opening of the next, then a new controller of Maren's seat and a table that starts
/// again. What `difference` adds is told to neither Maren nor Ilse at any step.
fn played(difference: &Difference) -> Played {
    let (_dir, store) = store();
    let mut scene = Scene::with_window(&store, difference.seed, "ilse");
    let mut watched = [Watched::new("maren"), Watched::new("ilse")];
    let notes = |scene: &mut Scene, watched: &mut [Watched; 2], at: &str, beat: u64| {
        for watched in watched {
            watched.notes(scene, at, beat);
        }
    };
    let quiet = |scene: &mut Scene, watched: &mut [Watched; 2], at: At| {
        quietly(scene, watched, 1, difference.at(at));
    };

    notes(&mut scene, &mut watched, "before the first beat", 0);
    for watched in &mut watched {
        watched.waits(&mut scene);
    }
    scene.opens(1, "Rain drums on the yard.");
    notes(&mut scene, &mut watched, "the beat opens", 1);
    quiet(&mut scene, &mut watched, At::BeforeTheSays);
    scene.does("garrow", "say", attempts("Shoulder the barred door."));
    notes(&mut scene, &mut watched, "Garrow's say", 1);
    quiet(&mut scene, &mut watched, At::GarrowSaid);
    watched[0].does(&mut scene, "say", attempts("Free the wheel."));
    watched[1].does(&mut scene, "say", attempts("Climb the mill wheel."));
    watched[0].waits(&mut scene);
    notes(&mut scene, &mut watched, "Garrow's attempt in hand", 1);
    quiet(&mut scene, &mut watched, At::InHand);
    // The number the GM answers a question by counts every question of the scene.
    watched[0].does(&mut scene, "ask", json!({"beat": 1, "words": "Is it oak?"}));
    scene.gm_answers("Old oak.");
    notes(&mut scene, &mut watched, "Maren's question", 1);
    watched[0].waits(&mut scene);
    if !difference.withdrawn {
        scene.resolves("Garrow Teague", "The door holds.");
    }
    notes(&mut scene, &mut watched, "after Garrow's attempt", 1);
    quiet(&mut scene, &mut watched, At::AfterHis);
    scene.does(
        "gm",
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Maren", "words": "Which wheel?"}),
    );
    notes(&mut scene, &mut watched, "the GM asks Maren", 1);
    watched[0].does(
        &mut scene,
        "answer_gm",
        json!({"beat": 1, "words": "The left."}),
    );
    watched[0].waits(&mut scene);
    scene.resolves("Maren Esk", "The wheel lifts.");
    notes(&mut scene, &mut watched, "after Maren's attempt", 1);
    scene.does(
        "gm",
        "call_check",
        json!({"beat": 1, "pc": "Ilse", "difficulty": "likely", "risk": "It turns."}),
    );
    notes(
        &mut scene,
        &mut watched,
        "the GM calls a check on Ilse's",
        1,
    );
    watched[1].does(&mut scene, "withdraw_attempt", json!({"beat": 1}));
    notes(&mut scene, &mut watched, "the next beat waits", 1);
    quiet(&mut scene, &mut watched, At::NextWaits);
    scene.opens(2, "The shutter bangs.");
    notes(&mut scene, &mut watched, "the next beat opens", 2);
    let happened = kinds(&scene.view("gm"));

    scene.hands_over("maren");
    notes(&mut scene, &mut watched, "a new controller", 2);
    drop(scene);
    let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
    notes(&mut scene, &mut watched, "a table that started again", 2);
    Played { watched, happened }
}

/// Check that Maren's and Ilse's seats were given the same in both scenes.
fn same_to_both(what: &str, one: &Played, other: &Played) {
    for (one, other) in one.watched.iter().zip(&other.watched) {
        same(what, one, other);
    }
}

fn count(played: &Played, kind: &str) -> usize {
    played.happened.iter().filter(|it| *it == kind).count()
}

#[test]
fn two_scenes_that_differ_only_in_what_passes_between_one_player_and_the_gm_are_the_same_to_every_other_player()
 {
    let plain = played(&Difference::new("plain", vec![], &[]));
    // Maren was woken by each beat, by the answer to her question and by the GM's. Ilse's
    // window was told of those beats, of each entry and card, and of what she was asked.
    assert_eq!(plain.watched[0].wakes, 4);
    for difference in [
        Difference::new(
            "Garrow asks before his say and after it",
            vec![
                (At::BeforeTheSays, asks("garrow", "Is the bar new?")),
                (At::GarrowSaid, asks("garrow", "Did it give?")),
            ],
            &[("question", 2), ("answer", 2)],
        ),
        Difference::new(
            "Garrow asks once everyone has had their say",
            vec![
                (At::InHand, asks("garrow", "Does the bar give?")),
                (At::AfterHis, asks("garrow", "Is it cracked?")),
                (At::NextWaits, asks("garrow", "Who is up there?")),
            ],
            &[("question", 3), ("answer", 3)],
        ),
        Difference::new(
            "Garrow answers a clarification",
            vec![(At::InHand, vec![clarifies(), clarified()])],
            &[("clarification", 1), ("clarified", 1)],
        ),
        Difference::new(
            "Garrow rolls, and succeeds",
            vec![(At::InHand, vec![calls_a_check(), rolls()])],
            &[("check", 1), ("roll", 1)],
        ),
        Difference {
            seed: FAILS,
            ..Difference::new(
                "Garrow rolls, and fails",
                vec![(
                    At::InHand,
                    vec![clarifies(), clarified(), calls_a_check(), rolls()],
                )],
                &[
                    ("clarification", 1),
                    ("clarified", 1),
                    ("check", 1),
                    ("roll", 1),
                ],
            )
        },
    ] {
        let differs = played(&difference);
        for (kind, more) in &difference.adds {
            let did = count(&differs, kind) - count(&plain, kind);
            assert_eq!(did, *more, "{}: {kind} did not happen", difference.what);
        }
        same_to_both(difference.what, &differs, &plain);
    }
    // An attempt withdrawn has no outcome, so its scene is another than the plain one. It is
    // the same whatever the GM had asked, and shows nothing until the GM tells what follows
    // the next attempt.
    let [asked, checked] = [
        vec![clarifies(), withdraws()],
        vec![calls_a_check(), withdraws()],
    ]
    .map(|steps| {
        let steps = vec![(At::InHand, steps)];
        played(&Difference::new("Garrow withdraws", steps, &[]).withdraws())
    });
    for withdrawn in [&asked, &checked] {
        assert_eq!(count(withdrawn, "withdrawal"), 2, "Garrow's, and Ilse's");
        for watched in &withdrawn.watched {
            let shown = |at: &str| {
                let context = format!("{}, {at}: context", watched.seat);
                let given = watched.given.iter().find(|(when, _)| *when == context);
                given.unwrap().1.clone()
            };
            assert_eq!(shown("after Garrow's attempt"), shown("Maren's question"));
        }
    }
    same_to_both("What the GM asked before a withdrawal", &asked, &checked);
}

/// Whose seats are compared, all in the mill, and who else there is, all at the landing.
struct Party {
    compared: &'static [&'static str],
    elsewhere: &'static [&'static str],
}

/// Maren alone, Ilse alone, the owner's at the window, and the two of them together.
const PARTIES: [Party; 3] = [
    Party {
        compared: &["maren"],
        elsewhere: &["garrow", "ilse"],
    },
    Party {
        compared: &["ilse"],
        elsewhere: &["garrow", "maren"],
    },
    Party {
        compared: &["maren", "ilse"],
        elsewhere: &["garrow"],
    },
];

/// What happens at the landing, where the compared seats' characters are not. Every step is
/// done there, and [`apart`] checks after each that it changed nothing in the mill.
#[derive(Clone)]
struct Elsewhere {
    what: &'static str,
    /// What the GM tells there as beat 1 opens, and as beat 2 does.
    opens: [Vec<Value>; 2],
    /// Before the compared seats' says, and after them.
    before: Vec<Step>,
    after: Vec<Step>,
    /// While the GM resolves: before the compared attempts, and after them.
    first: Vec<Step>,
    last: Vec<Step>,
    seed: u64,
    /// Words the GM's view holds, and the plain scene's does not.
    shows: Vec<&'static str>,
}

fn say(seat: &'static str, say: Value) -> Step {
    let mut say = say;
    say["beat"] = json!(1);
    (seat, "say", say)
}

fn passes(seat: &'static str) -> Step {
    say(seat, json!({"pass": true}))
}

fn told_garrow(parts: &[Value]) -> Step {
    ("gm", "resolve", outcome(1, "Garrow", parts))
}

/// The plain scene: the landing is told of the rain, and everyone there passes.
fn plain(party: &Party) -> Elsewhere {
    Elsewhere {
        what: "plain",
        opens: [vec![landing("Rain on the river.")], vec![]],
        before: party.elsewhere.iter().map(|seat| passes(seat)).collect(),
        after: vec![],
        first: vec![],
        last: vec![],
        seed: SUCCEEDS,
        shows: vec![],
    }
}

/// The scenes compared with the plain one, each with one thing more or another at the landing.
fn differences(party: &Party) -> Vec<Elsewhere> {
    let plain = plain(party);
    let other = party.elsewhere.get(1).copied();
    // What Garrow does, before anyone in the mill has their say or after it, and whoever is
    // with him passes.
    let garrow = |what, his: Step, late: bool| {
        let mut before: Vec<Step> = other.map(passes).into_iter().collect();
        let mut after = Vec::new();
        if late { &mut after } else { &mut before }.push(his);
        Elsewhere {
            what,
            before,
            after,
            ..plain.clone()
        }
    };
    let swims = || say("garrow", json!({"attempt": "Swim to the raft."}));
    let holds = || told_garrow(&[landing("He drags it in.")]);
    let mut all = vec![
        garrow("Garrow has his say last", passes("garrow"), true),
        Elsewhere {
            shows: vec!["Who has the rope?"],
            ..garrow(
                "Garrow speaks",
                say(
                    "garrow",
                    json!({"words": "Who has the rope?", "pass": true}),
                ),
                false,
            )
        },
        Elsewhere {
            last: vec![holds()],
            shows: vec!["Swim to the raft.", "He drags it in."],
            ..garrow("Garrow attempts something after their say", swims(), true)
        },
        Elsewhere {
            before: [
                vec![("garrow", "ask", json!({"beat": 1, "words": "Is it deep?"}))],
                vec![("gm", "answer_question", json!({"words": "Waist deep."}))],
                plain.before.clone(),
            ]
            .concat(),
            first: asks("garrow", "Is it cold?"),
            last: asks("garrow", "Is it far?"),
            shows: vec!["Is it deep?", "Is it cold?", "Is it far?"],
            what: "Garrow asks at each stage",
            ..plain.clone()
        },
        Elsewhere {
            first: vec![clarifies(), clarified(), calls_a_check(), rolls(), holds()],
            shows: vec!["To break it.", "The bar cracks."],
            ..garrow("Garrow clarifies, rolls and succeeds", swims(), false)
        },
        Elsewhere {
            first: vec![calls_a_check(), rolls(), holds()],
            seed: FAILS,
            shows: vec!["The bar cracks.", "\"success\":false"],
            ..garrow("Garrow rolls and fails", swims(), false)
        },
        Elsewhere {
            first: vec![clarifies(), withdraws()],
            shows: vec!["withdrawal"],
            ..garrow("Garrow withdraws", swims(), false)
        },
        Elsewhere {
            last: vec![holds()],
            shows: vec!["Swim to the raft.", "Cut it loose."],
            ..garrow(
                "Garrow attempts something with a hidden part",
                say(
                    "garrow",
                    json!({"attempt": "Swim to the raft.", "hidden": "Cut it loose."}),
                ),
                true,
            )
        },
        Elsewhere {
            first: vec![clarifies(), clarified(), calls_a_check(), rolls(), holds()],
            shows: vec!["Cut it loose.", "To break it.", "The bar cracks."],
            ..garrow(
                "Garrow attempts something hidden alone",
                say("garrow", json!({"hidden": "Cut it loose."})),
                false,
            )
        },
        Elsewhere {
            first: vec![told_garrow(&[
                landing("He goes under."),
                goes(&["Garrow"], "On the raft"),
                told_in("On the raft", narration("He climbs up.")),
            ])],
            shows: vec!["He goes under.", "On the raft", "He climbs up."],
            ..garrow("Garrow goes to a third place", swims(), false)
        },
        Elsewhere {
            what: "The landing is told something else as each beat opens",
            opens: [
                vec![landing("Fog on the river."), landing("A bell.")],
                vec![landing("The raft drifts.")],
            ],
            shows: vec!["Fog on the river.", "A bell.", "The raft drifts."],
            ..plain.clone()
        },
        Elsewhere {
            what: "Garrow goes to a third place as beat 2 opens",
            opens: [
                vec![landing("Rain on the river.")],
                vec![goes(&["Garrow"], "On the road")],
            ],
            shows: vec!["On the road"],
            ..plain.clone()
        },
    ];
    if let Some(other) = other {
        all.push(Elsewhere {
            what: "Garrow whispers",
            shows: vec!["She drinks."],
            before: vec![
                say(
                    "garrow",
                    json!({"words": "She drinks.", "to": scene_name(other), "pass": true}),
                ),
                passes(other),
            ],
            ..plain.clone()
        });
        all.push(Elsewhere {
            what: "Two at the landing attempt something, in the other order, one of them late",
            shows: vec!["Swim to the raft.", "Haul the rope."],
            before: vec![say(other, json!({"attempt": "Haul the rope."}))],
            after: vec![swims()],
            first: vec![(
                "gm",
                "resolve",
                outcome(1, scene_name(other), &[landing("It snaps.")]),
            )],
            last: vec![holds()],
            ..plain.clone()
        });
    }
    all
}

/// What the compared seats were given through one scene, and the GM's view as it ended.
struct Apart {
    watched: Vec<Watched>,
    gm: Value,
}

/// A beat in which each of the compared seats, in the mill, asks a question, attempts
/// something, is asked about it, rolls and is told what follows, and the opening of the next,
/// in which they pass; then a new controller of each and a table that starts again. What
/// `elsewhere` does changes nothing they are given at any step.
fn apart(store: &Path, party: &Party, elsewhere: &Elsewhere) -> Apart {
    let window = party.compared.contains(&"ilse");
    let seated = |store: &Path| {
        if window {
            Scene::with_window(store, elsewhere.seed, "ilse")
        } else {
            Scene::new(store, elsewhere.seed)
        }
    };
    let names =
        |seats: &[&str]| -> Vec<&'static str> { seats.iter().map(|it| scene_name(it)).collect() };
    let opens = |beat: usize, first: Vec<Value>, words: &str| {
        let theirs = vec![told_in(MILL, narration(words))];
        [first, elsewhere.opens[beat - 1].clone(), theirs].concat()
    };
    let mut scene = seated(store);
    let mut watched: Vec<Watched> = party
        .compared
        .iter()
        .map(|seat| Watched::new(seat))
        .collect();
    let notes = |scene: &mut Scene, watched: &mut [Watched], at: &str, beat: u64| {
        for watched in watched {
            watched.notes(scene, at, beat);
        }
    };

    notes(&mut scene, &mut watched, "before the first beat", 0);
    for watched in &mut watched {
        watched.waits(&mut scene);
    }
    let places = vec![
        goes(&names(party.elsewhere), LANDING),
        goes(&names(party.compared), MILL),
    ];
    scene.opens_with(1, &opens(1, places, "Dust in the mill."));
    notes(&mut scene, &mut watched, "the beat opens", 1);
    quietly(&mut scene, &mut watched, 1, elsewhere.before.clone());
    for watched in &mut watched {
        watched.does(&mut scene, "ask", json!({"beat": 1, "words": "Is it dry?"}));
        scene.gm_answers("Bone dry.");
        let own = json!({"beat": 1, "words": "Quiet.", "attempt": "Light a lamp."});
        watched.does(&mut scene, "say", own);
    }
    notes(&mut scene, &mut watched, "their says", 1);
    for watched in &mut watched {
        watched.waits(&mut scene);
    }
    quietly(&mut scene, &mut watched, 1, elsewhere.after.clone());
    quietly(&mut scene, &mut watched, 1, elsewhere.first.clone());
    for (index, seat) in party.compared.iter().enumerate() {
        let of = |mut more: Value| {
            more["beat"] = json!(1);
            more["pc"] = json!(scene_name(seat));
            more
        };
        scene.does(
            "gm",
            "ask_about_attempt",
            of(json!({"words": "With what?"})),
        );
        notes(&mut scene, &mut watched, "the GM asks", 1);
        watched[index].does(
            &mut scene,
            "answer_gm",
            json!({"beat": 1, "words": "A flint."}),
        );
        let check = json!({"difficulty": "uncertain", "risk": "Dust burns."});
        scene.does("gm", "call_check", of(check));
        notes(&mut scene, &mut watched, "the GM calls a check", 1);
        // The dice, too, are the same whatever was rolled elsewhere before.
        watched[index].does(&mut scene, "roll_dice", json!({"beat": 1}));
        let told = [told_in(MILL, narration("It catches."))];
        scene.does("gm", "resolve", outcome(1, scene_name(seat), &told));
        notes(&mut scene, &mut watched, "what follows", 1);
    }
    for watched in &mut watched {
        watched.waits(&mut scene);
    }
    quietly(&mut scene, &mut watched, 1, elsewhere.last.clone());
    scene.opens_with(2, &opens(2, vec![], "The lamp gutters."));
    notes(&mut scene, &mut watched, "the next beat opens", 2);
    for watched in &mut watched {
        watched.does(&mut scene, "say", json!({"beat": 2, "pass": true}));
    }
    notes(&mut scene, &mut watched, "their next says", 2);
    let gm = scene.view("gm");

    for seat in party.compared.iter().filter(|seat| **seat != "ilse") {
        scene.hands_over(seat);
    }
    notes(&mut scene, &mut watched, "a new controller", 2);
    drop(scene);
    let mut scene = seated(store);
    notes(&mut scene, &mut watched, "a table that started again", 2);
    Apart { watched, gm }
}

#[test]
fn two_scenes_that_differ_only_in_another_place_are_the_same_to_every_seat_that_is_not_there() {
    let compares = |party: &Party| {
        let played = |elsewhere: &Elsewhere| {
            let (_dir, store) = store();
            apart(&store, party, elsewhere)
        };
        let plain = played(&plain(party));
        for difference in differences(party) {
            let what = format!("{:?}: {}", party.compared, difference.what);
            let differs = played(&difference);
            let [with, without] = [&differs.gm, &plain.gm].map(Value::to_string);
            assert_ne!(with, without, "{what}: nothing happened elsewhere");
            for shows in &difference.shows {
                assert!(
                    with.contains(shows),
                    "{what}: the GM is not shown {shows:?}: {with}"
                );
                assert!(
                    !without.contains(shows),
                    "{what}: {shows:?} in the plain scene too"
                );
            }
            for (one, other) in differs.watched.iter().zip(&plain.watched) {
                same(&what, one, other);
            }
        }
    };
    std::thread::scope(|scope| {
        for party in &PARTIES {
            scope.spawn(move || compares(party));
        }
    });
}

/// A beat in which Garrow whispers `words` to the companion of `seat`, which watches from the
/// same place, then the opening of the next, a new controller and a table that starts again:
/// what `seat` was given throughout, and the GM's view.
fn beside_a_whisper(seat: &'static str, words: &str) -> (Watched, Value) {
    let (_dir, store) = store();
    let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
    let mut watched = Watched::new(seat);
    let to = if seat == "ilse" { "maren" } else { "ilse" };
    let whisper = json!({"beat": 1, "words": words, "to": scene_name(to),
        "attempt": "Shoulder the barred door."});
    scene.opens(1, "Rain drums on the yard.");
    watched.waits(&mut scene);
    watched.notes(&mut scene, "the beat opens", 1);
    scene.does("garrow", "say", whisper);
    watched.notes(&mut scene, "the whisper", 1);
    watched.does(&mut scene, "say", json!({"beat": 1, "pass": true}));
    watched.waits(&mut scene);
    scene.does(to, "say", json!({"beat": 1, "pass": true}));
    watched.notes(&mut scene, "the last say", 1);
    scene.resolves("Garrow", "The door holds.");
    scene.opens(2, "The shutter bangs.");
    watched.notes(&mut scene, "the next beat opens", 2);
    let gm = scene.view("gm");
    if seat != "ilse" {
        scene.hands_over(seat);
        watched.notes(&mut scene, "a new controller", 2);
    }
    drop(scene);
    let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
    watched.notes(&mut scene, "a table that started again", 2);
    (watched, gm)
}

#[test]
fn two_whispers_beside_a_character_that_differ_only_in_their_words_are_the_same_to_that_character()
{
    let short = "She drinks.";
    let long = "The one by the door is Teodric's man. Don't look at him, and don't\nrun.";
    for (seat, to) in [("ilse", "Maren Esk"), ("maren", "Ilse Varrow")] {
        let [one, other] = [short, long].map(|words| {
            let (watched, gm) = beside_a_whisper(seat, words);
            let history = gm["history"].as_array().unwrap();
            let whispered = history.iter().any(|entry| entry["text"] == words);
            assert!(whispered, "The GM hears {words:?}: {gm}");
            watched
        });
        same(&format!("A whisper beside {seat}"), &one, &other);
        // They see that the two whisper, and that is all.
        let (_, last) = one
            .given
            .iter()
            .rfind(|(at, _)| at.ends_with("context"))
            .unwrap();
        let history = last["view"]["history"].as_array().unwrap();
        let seen: Vec<&Value> = history
            .iter()
            .filter(|entry| entry["speaker"] == "Garrow Teague")
            .collect();
        assert_eq!(
            json!(seen),
            json!([
                {"speaker": "Garrow Teague", "to": to, "text": "", "kind": "whispering", "beat": 1},
                {"speaker": "Garrow Teague", "text": "Shoulder the barred door.",
                    "kind": "attempt", "beat": 1},
            ])
        );
    }
}

/// Garrow's say beside Maren and Ilse, and what passes between his player and the GM about it.
struct Beside {
    what: &'static str,
    his: Value,
    /// What follows it that the others are told nothing of.
    then: Vec<Step>,
    /// Whether the GM then tells the yard, where everyone is, what follows it.
    seen: bool,
    /// Words the GM's view holds, and that of the scene it is compared with does not.
    shows: Vec<&'static str>,
}

/// A beat in which Garrow has his say beside Maren and Ilse, both of whom hear and see him, and
/// the opening of the next, then a new controller of Maren's seat and a table that starts
/// again: what Maren and Ilse were given, and the GM's view as it ended.
fn beside(one: &Beside) -> ([Watched; 2], Value) {
    let (_dir, store) = store();
    let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
    let mut watched = [Watched::new("maren"), Watched::new("ilse")];
    let notes = |scene: &mut Scene, watched: &mut [Watched; 2], at: &str, beat: u64| {
        for watched in watched {
            watched.notes(scene, at, beat);
        }
    };
    for watched in &mut watched {
        watched.waits(&mut scene);
    }
    scene.opens(1, "Rain drums on the yard.");
    notes(&mut scene, &mut watched, "the beat opens", 1);
    let (seat, op, his) = say("garrow", one.his.clone());
    scene.does(seat, op, his);
    notes(&mut scene, &mut watched, "Garrow's say", 1);
    watched[0].does(&mut scene, "say", attempts("Free the wheel."));
    watched[0].waits(&mut scene);
    watched[1].does(&mut scene, "say", json!({"beat": 1, "pass": true}));
    notes(&mut scene, &mut watched, "the last say", 1);
    quietly(&mut scene, &mut watched, 1, one.then.clone());
    if one.seen {
        scene.resolves("Garrow Teague", "The door holds.");
    }
    notes(&mut scene, &mut watched, "after Garrow's say", 1);
    scene.resolves("Maren Esk", "The wheel lifts.");
    notes(&mut scene, &mut watched, "the next beat waits", 1);
    scene.opens(2, "The shutter bangs.");
    notes(&mut scene, &mut watched, "the next beat opens", 2);
    let gm = scene.view("gm");
    scene.hands_over("maren");
    notes(&mut scene, &mut watched, "a new controller", 2);
    drop(scene);
    let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
    notes(&mut scene, &mut watched, "a table that started again", 2);
    (watched, gm)
}

#[test]
fn a_hidden_part_beside_a_character_is_the_same_to_them_as_none_and_alone_the_same_as_a_pass() {
    let sly = || told_garrow(&[told_to(&["Garrow"], narration("It is loose."))]);
    let one = |what, his: Value, then: Vec<Step>, seen, shows: &[&'static str]| Beside {
        what,
        his,
        then,
        seen,
        shows: shows.to_vec(),
    };
    let hidden = || json!({"words": "Cold.", "hidden": "Work the hinge pin out."});
    let leans = || json!({"attempt": "Lean on the door."});
    let both = || json!({"attempt": "Lean on the door.", "hidden": "Work the hinge pin out."});
    let pin = "Work the hinge pin out.";
    for (plain, others) in [
        (
            one(
                "A pass",
                json!({"words": "Cold.", "pass": true}),
                vec![],
                false,
                &[],
            ),
            vec![
                one(
                    "Hidden alone",
                    hidden(),
                    vec![sly()],
                    false,
                    &[pin, "It is loose."],
                ),
                one(
                    "Hidden alone, clarified and rolled for",
                    hidden(),
                    vec![clarifies(), clarified(), calls_a_check(), rolls(), sly()],
                    false,
                    &[pin, "To break it.", "The bar cracks."],
                ),
                one(
                    "Hidden alone, withdrawn",
                    hidden(),
                    vec![clarifies(), withdraws()],
                    false,
                    &[pin, "withdrawal"],
                ),
            ],
        ),
        (
            one("The part they see", leans(), vec![], true, &[]),
            vec![
                one("Both parts", both(), vec![], true, &[pin]),
                one(
                    "Both parts, clarified and rolled for",
                    both(),
                    vec![clarifies(), clarified(), calls_a_check(), rolls()],
                    true,
                    &[pin, "To break it.", "The bar cracks."],
                ),
            ],
        ),
        (
            one(
                "The part they see, withdrawn",
                leans(),
                vec![clarifies(), withdraws()],
                false,
                &[],
            ),
            vec![one(
                "Both parts, withdrawn",
                both(),
                vec![calls_a_check(), withdraws()],
                false,
                &[pin],
            )],
        ),
    ] {
        let (without, gm) = beside(&plain);
        let gm = gm.to_string();
        for other in others {
            let (with, shown) = beside(&other);
            let shown = shown.to_string();
            for words in &other.shows {
                assert!(
                    shown.contains(words),
                    "{}: {words:?} in {shown}",
                    other.what
                );
                assert!(!gm.contains(words), "{}: {words:?} in {gm}", plain.what);
            }
            for (one, other_seat) in with.iter().zip(&without) {
                same(
                    &format!("{} and {}", other.what, plain.what),
                    one,
                    other_seat,
                );
            }
        }
    }
}

/// A beat in the yard with everyone in it, an attempt of Garrow's and one of Maren's, and the
/// opening of the next, as Maren's session and the owner as Ilse at the window are given it,
/// with the GM's view as it ended. With `details`, the GM tells Garrow alone something as each
/// beat opens, and before and after what follows each attempt.
fn beside_one_told(details: bool) -> ([Watched; 2], Value) {
    let (_dir, store) = store();
    let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
    let mut watched = [Watched::new("maren"), Watched::new("ilse")];
    let with = |detail: &str, told: Value| {
        let detail = |more: &str| told_to(&["Garrow"], narration(&format!("{detail}{more}")));
        if details {
            vec![detail(""), told, detail(" Still.")]
        } else {
            vec![told]
        }
    };
    let notes = |scene: &mut Scene, watched: &mut [Watched; 2], at: &str, beat: u64| {
        for watched in watched {
            watched.notes(scene, at, beat);
            watched.waits(scene);
        }
    };
    notes(&mut scene, &mut watched, "before the first beat", 0);
    let yard = |words: &str| told_in(YARD, narration(words));
    let mut opens = vec![goes(&["Ilse", "Garrow", "Maren"], YARD)];
    opens.extend(with("The mule limps.", yard("Rain.")));
    scene.opens_with(1, &opens);
    notes(&mut scene, &mut watched, "the beat opens", 1);
    scene.does("garrow", "say", attempts("Shoulder the barred door."));
    watched[0].does(&mut scene, "say", attempts("Free the wheel."));
    watched[1].does(&mut scene, "say", json!({"beat": 1, "pass": true}));
    notes(&mut scene, &mut watched, "their says", 1);
    for (pc, detail, words) in [
        ("Garrow", "Your purse is gone.", "The door holds."),
        ("Maren", "Her hand shakes.", "The wheel lifts."),
    ] {
        scene.does("gm", "resolve", outcome(1, pc, &with(detail, yard(words))));
        notes(&mut scene, &mut watched, words, 1);
    }
    scene.opens_with(
        2,
        &with("A knife in the straw.", yard("The shutter bangs.")),
    );
    notes(&mut scene, &mut watched, "the next beat opens", 2);
    let gm = scene.view("gm");
    scene.hands_over("maren");
    drop(scene);
    let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
    notes(&mut scene, &mut watched, "a table that started again", 2);
    (watched, gm)
}

#[test]
fn two_scenes_that_differ_only_in_details_told_to_a_companion_are_the_same_to_those_beside_him() {
    let [(told, with), (plain, without)] = [true, false].map(beside_one_told);
    for detail in [
        "The mule limps.",
        "Your purse is gone.",
        "Her hand shakes.",
        "A knife in the straw.",
    ] {
        for words in [detail.to_owned(), format!("{detail} Still.")] {
            let holds = |gm: &Value| {
                let mut history = gm["history"].as_array().unwrap().iter();
                history.any(|entry| entry["text"] == words && entry["to"] == "Garrow Teague")
            };
            assert!(holds(&with), "The GM is not shown {words:?}: {with}");
            assert!(!holds(&without), "{words:?} in the plain scene too");
        }
    }
    for (one, other) in told.iter().zip(&plain) {
        same("Details told to Garrow", one, other);
    }
}

/// Who is compared, who is unseen by them or slips away from them, and who else is there.
type Three = [&'static str; 3];

/// Ilse is the owner's at the window, and Maren a session's.
const THREES: [Three; 2] = [["ilse", "maren", "garrow"], ["maren", "garrow", "ilse"]];

/// What the second of [`Three`] does that the first cannot tell.
struct Unseen {
    what: &'static str,
    /// What the GM tells, after what the yard is told of it, as what follows their attempt in
    /// beat 1: where they hide or go.
    then: Vec<Value>,
    /// Their say in beat 2, and what the GM and they do about it, in which nobody else has a
    /// part.
    says: Value,
    about: Vec<Step>,
    /// Words the GM's view holds, and that of the scene it is compared with does not.
    shows: Vec<&'static str>,
}

/// Two beats and the opening of a third in the yard, where all three are at first and `one`
/// happens in it, then a new controller of the compared seat and a table that starts again.
/// In beat 2 the compared character has `own` say, early or once the other two have had
/// theirs. What their seat was given throughout, and the GM's view as it ended.
fn unseen(three: Three, one: &Unseen, own: &Value, early: bool) -> (Watched, Value) {
    let [compared, other, third] = three;
    let (_dir, store) = store();
    let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
    let mut watched = Watched::new(compared);
    let of = |say: &Value| {
        let mut say = say.clone();
        say["beat"] = json!(2);
        say
    };
    watched.waits(&mut scene);
    scene.opens(1, "Rain drums on the yard.");
    watched.notes(&mut scene, "the beat opens", 1);
    scene.does(other, "say", attempts("Lean on the cart."));
    watched.does(&mut scene, "say", json!({"beat": 1, "pass": true}));
    scene.does(third, "say", json!({"beat": 1, "pass": true}));
    watched.waits(&mut scene);
    let told = [vec![narration("The cart creaks.")], one.then.clone()].concat();
    scene.does("gm", "resolve", outcome(1, scene_name(other), &told));
    watched.notes(&mut scene, "what follows it", 1);
    scene.opens_with(2, &[]);
    watched.notes(&mut scene, "beat 2 opens", 2);
    watched.waits(&mut scene);
    if early {
        watched.does(&mut scene, "say", of(own));
        watched.notes(&mut scene, "their own say", 2);
    }
    let (op, his) = ("say", of(&one.says));
    scene.does(other, op, his);
    watched.notes(&mut scene, "the other's say", 2);
    scene.does(third, "say", json!({"beat": 2, "pass": true}));
    watched.notes(&mut scene, "the third's say", 2);
    if !early {
        watched.does(&mut scene, "say", of(own));
        watched.notes(&mut scene, "their own say", 2);
    }
    // The GM resolves the compared character's attempt, if they made one, before or after.
    let resolves_own = |scene: &mut Scene, watched: &mut Watched| {
        if own.get("attempt").is_some() {
            let told = [narration("It gives.")];
            scene.does("gm", "resolve", outcome(2, scene_name(compared), &told));
            watched.notes(scene, "what follows their own attempt", 2);
        }
    };
    if early {
        resolves_own(&mut scene, &mut watched);
    }
    quietly(
        &mut scene,
        std::slice::from_mut(&mut watched),
        2,
        one.about.clone(),
    );
    if !early {
        resolves_own(&mut scene, &mut watched);
    }
    watched.notes(&mut scene, "the next beat waits", 2);
    scene.opens(3, "The shutter bangs.");
    watched.notes(&mut scene, "beat 3 opens", 3);
    let gm = scene.view("gm");
    if compared != "ilse" {
        scene.hands_over(compared);
        watched.notes(&mut scene, "a new controller", 3);
    }
    drop(scene);
    let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
    watched.notes(&mut scene, "a table that started again", 3);
    (watched, gm)
}

/// Check that `plain` and each of `others` are the same to the compared seat of `three`, with
/// each of `own` as its say, had early and late.
fn cannot_be_told_apart(three: Three, plain: &Unseen, others: &[Unseen], own: &[Value]) {
    for own in own {
        for early in [true, false] {
            let (without, gm) = unseen(three, plain, own, early);
            let gm = gm.to_string();
            for other in others {
                let what = format!("{three:?}, {own}, early {early}: {}", other.what);
                let (with, shown) = unseen(three, other, own, early);
                let shown = shown.to_string();
                for words in &other.shows {
                    assert!(shown.contains(words), "{what}: {words:?} in {shown}");
                    assert!(!gm.contains(words), "{what}: {words:?} in {gm}");
                }
                same(&what, &with, &without);
            }
        }
    }
}

/// What the GM and the player of `pc` do about their attempt in beat 2, whatever it is.
fn about(pc: &'static str, ends: Option<Vec<Value>>) -> Vec<Step> {
    let of = |mut more: Value| {
        more["beat"] = json!(2);
        more["pc"] = json!(scene_name(pc));
        more
    };
    let mut steps = vec![
        (
            "gm",
            "ask_about_attempt",
            of(json!({"words": "To break it?"})),
        ),
        (pc, "answer_gm", json!({"beat": 2, "words": "To lift it."})),
        (
            "gm",
            "call_check",
            of(json!({"difficulty": "likely", "risk": "It creaks."})),
        ),
    ];
    steps.push(match ends {
        Some(_) => (pc, "roll_dice", json!({"beat": 2})),
        None => (pc, "withdraw_attempt", json!({"beat": 2})),
    });
    let ends = ends.map(|told| ("gm", "resolve", outcome(2, scene_name(pc), &told)));
    steps.extend(ends);
    steps
}

#[test]
fn a_hidden_companion_s_silent_attempts_change_nothing_a_character_who_does_not_see_them_is_given()
{
    for three in THREES {
        let [compared, other, third] = three;
        let (name, by) = (scene_name(other), [scene_name(compared)]);
        let hides = vec![hides(&[name], &by)];
        let told = || Some(vec![told_to(&[name], narration("It is loose."))]);
        let one = |what, says: Value, about: Vec<Step>, shows: &[&'static str]| Unseen {
            what,
            then: hides.clone(),
            says,
            about,
            shows: shows.to_vec(),
        };
        let resolved = |told| {
            let told: Option<Vec<Value>> = told;
            let told = outcome(2, name, &told.unwrap());
            vec![("gm", "resolve", told)]
        };
        let plain = one("A pass", json!({"pass": true}), vec![], &[]);
        let axe = "Reach for the axe.";
        let others = [
            one(
                "An attempt only the third can see",
                json!({"attempt": axe}),
                resolved(told()),
                &[axe, "It is loose."],
            ),
            one(
                "An attempt in both parts, of which the third is told what follows",
                json!({"attempt": axe, "hidden": "Cut the strap."}),
                about(
                    other,
                    Some(vec![told_to(
                        &[name, scene_name(third)],
                        narration("It is loose."),
                    )]),
                ),
                &[axe, "Cut the strap.", "To lift it.", "It creaks."],
            ),
            one(
                "A hidden attempt",
                json!({"hidden": axe}),
                resolved(told()),
                &[axe],
            ),
            one(
                "An attempt withdrawn",
                json!({"attempt": axe}),
                about(other, None),
                &[axe, "withdrawal"],
            ),
            one(
                "A whisper to the third",
                json!({"words": "Hush.", "to": scene_name(third), "attempt": axe}),
                resolved(told()),
                &["Hush.", axe],
            ),
        ];
        let own = [
            json!({"words": "Where are they?", "attempt": "Look about."}),
            json!({"words": "Gone?", "to": scene_name(third), "pass": true}),
        ];
        cannot_be_told_apart(three, &plain, &others, &own);
    }
}

#[test]
fn a_companion_who_slipped_away_is_the_same_to_whom_they_left_as_one_who_stayed_and_did_nothing() {
    for three in THREES {
        let [compared, other, third] = three;
        let name = scene_name(other);
        let slips = |by: &[&str]| {
            vec![
                unnoticed(by, goes(&[name], MILL)),
                told_in(MILL, narration("Dust.")),
            ]
        };
        let from = [scene_name(compared)];
        let from_both = [scene_name(compared), scene_name(third)];
        let one = |what, then, says: Value, about: Vec<Step>, shows: &[&'static str]| Unseen {
            what,
            then,
            says,
            about,
            shows: shows.to_vec(),
        };
        let pass = || json!({"pass": true});
        let plain = one("They stay", vec![], pass(), vec![], &[]);
        let lamp = json!({"words": "Anyone?", "attempt": "Light a lamp."});
        let others = [
            one("They pass there", slips(&from), pass(), vec![], &[MILL]),
            one(
                "The third does not notice either",
                slips(&from_both),
                pass(),
                vec![],
                &[MILL],
            ),
            one(
                "They speak and attempt something there",
                slips(&from),
                lamp.clone(),
                about(other, Some(vec![told_in(MILL, narration("It catches."))])),
                &["Anyone?", "Light a lamp.", "It creaks.", "It catches."],
            ),
            one(
                "They go further, from there",
                slips(&from_both),
                lamp,
                vec![(
                    "gm",
                    "resolve",
                    outcome(
                        2,
                        name,
                        &[
                            told_in(MILL, narration("It catches.")),
                            goes(&[name], LANDING),
                        ],
                    ),
                )],
                &["Light a lamp.", LANDING],
            ),
        ];
        let own = [
            json!({"words": "Are you there?", "to": name, "attempt": "Look about."}),
            json!({"words": "Quiet.", "to": scene_name(third), "pass": true}),
            json!({"words": "Quiet.", "attempt": "Look about.", "hidden": "Count the sacks."}),
        ];
        cannot_be_told_apart(three, &plain, &others, &own);
    }
}

#[test]
fn a_character_in_hiding_is_shown_nothing_of_who_has_noticed_them() {
    let everyone = ["Ilse", "Garrow", "Maren"];
    // Maren hides from both, or comes into the yard in secret.
    let comes = |from: &[&str]| {
        vec![
            goes(&everyone, YARD),
            goes(&["Maren"], MILL),
            goes(&["Maren"], YARD),
            hides(&["Maren"], from),
        ]
    };
    let ways = [
        vec![
            goes(&everyone, YARD),
            hides(&["Maren"], &["Ilse", "Garrow"]),
        ],
        comes(&["Ilse", "Garrow"]),
    ];
    let played = |way: &[Value], noticed: Option<&[&str]>| {
        let (_dir, store) = store();
        let mut scene = Scene::new(&store, SUCCEEDS);
        let mut watched = Watched::new("maren");
        let of = |beat: u64, mut say: Value| {
            say["beat"] = json!(beat);
            say
        };
        watched.waits(&mut scene);
        let rain = told_to(&everyone, narration("Rain."));
        let notices = noticed.map(|by| notices(by, &["Maren"]));
        let opens = [way.to_vec(), notices.into_iter().collect(), vec![rain]];
        scene.opens_with(1, &opens.concat());
        watched.notes(&mut scene, "the beat opens", 1);
        let whisper = json!({"words": "Hush.", "to": "Garrow", "attempt": "Reach for the axe."});
        watched.does(&mut scene, "say", of(1, whisper));
        for seat in ["ilse", "garrow"] {
            scene.does(seat, "say", of(1, json!({"pass": true})));
            watched.notes(&mut scene, "another's say", 1);
        }
        let told = |readers: &[&str]| told_to(readers, narration("The strap gives."));
        let told = [told(&["Maren", "Garrow"]), told(&["Maren"])];
        scene.does("gm", "resolve", outcome(1, "Maren", &told));
        watched.notes(&mut scene, "what follows it", 1);
        scene.opens_with(2, &[]);
        watched.notes(&mut scene, "beat 2 opens", 2);
        let ilse = scene.view("ilse")["hearers"].to_string();
        (watched, ilse)
    };
    for way in &ways {
        let (unnoticed, ilse) = played(way, None);
        assert!(!ilse.contains("Maren"), "{ilse}");
        for by in [&["Ilse"][..], &["Garrow"], &["Ilse", "Garrow"]] {
            let (noticed, ilse) = played(way, Some(by));
            assert_eq!(ilse.contains("Maren"), by.contains(&"Ilse"), "{ilse}");
            same(&format!("Noticed by {by:?}"), &noticed, &unnoticed);
        }
        let mut given = unnoticed.given.iter();
        let (_, said) = given.find(|(at, _)| at.contains("'s say ")).unwrap();
        assert_eq!(
            said["text"],
            "Said in beat 1. Your whisper was heard by Garrow Teague and the GM. Whoever else \
             there knows that you are there can see that the two of you whisper, and cannot hear \
             the words. Your attempt is seen by the GM and by whoever there knows that you are \
             there."
        );
        // One of them hidden from the other, a passage for the two names neither.
        let (_, last) = unnoticed
            .given
            .iter()
            .rfind(|(at, _)| at.ends_with("context"))
            .unwrap();
        let history = last["view"]["history"].as_array().unwrap().iter();
        let told: Vec<&Value> = history
            .filter(|it| it["text"] == "The strap gives.")
            .collect();
        assert_eq!(told.len(), 2);
        for told in told {
            assert_eq!(told["noticed_with"], Value::Null, "{told}");
            assert_eq!(told["not_noticed_by_all"], true, "{told}");
        }
        assert_eq!(last["view"]["beat"]["in_secret"], true, "{last}");
    }
    // Whom the GM says that she does not hide from notices her at once.
    let (hidden, _) = played(&ways[1], None);
    for from in [&["Garrow"][..], &["Ilse"], &[]] {
        let (noticed, ilse) = played(&comes(from), None);
        assert_eq!(ilse.contains("Maren"), !from.contains(&"Ilse"), "{ilse}");
        same(&format!("Hidden from {from:?}"), &noticed, &hidden);
    }
}

#[test]
fn a_character_who_comes_openly_is_shown_nothing_of_somebody_who_did_not_notice() {
    let everyone = ["Ilse", "Garrow", "Maren"];
    let played = |missed_by: &[&str]| {
        let (_dir, store) = store();
        let mut scene = Scene::new(&store, SUCCEEDS);
        let mut watched = Watched::new("maren");
        watched.waits(&mut scene);
        let comes = goes(&["Maren"], YARD);
        let comes = match missed_by {
            [] => comes,
            by => unnoticed(by, comes),
        };
        let opens = [
            goes(&everyone, YARD),
            goes(&["Maren"], MILL),
            comes,
            told_to(&everyone, narration("Rain.")),
        ];
        scene.opens_with(1, &opens);
        watched.notes(&mut scene, "the beat opens", 1);
        let gm = scene.view("gm")["beat"].clone();
        assert_eq!(gm["hidden"], Value::Null, "She came openly: {gm}");
        let whisper = json!({"beat": 1, "words": "Hush.", "to": "Garrow",
            "attempt": "Reach for the axe."});
        watched.does(&mut scene, "say", whisper);
        for seat in ["ilse", "garrow"] {
            scene.does(seat, "say", json!({"beat": 1, "pass": true}));
            watched.notes(&mut scene, "another's say", 1);
        }
        let told = |readers: &[&str]| told_to(readers, narration("The strap gives."));
        let told = [told(&["Maren", "Garrow"]), told(&["Maren"])];
        scene.does("gm", "resolve", outcome(1, "Maren", &told));
        watched.notes(&mut scene, "what follows it", 1);
        scene.opens_with(2, &[]);
        watched.notes(&mut scene, "beat 2 opens", 2);
        (watched, gm["mistaken"].clone())
    };
    let (seen, mistaken) = played(&[]);
    assert_eq!(mistaken, Value::Null);
    for by in [&["Ilse"][..], &["Ilse", "Garrow"]] {
        let (missed, mistaken) = played(by);
        // The GM is told who does not know that she is there.
        let mistaken = mistaken.as_array().unwrap().len();
        assert_eq!(mistaken, by.len(), "Missed by {by:?}");
        same(&format!("Missed by {by:?}"), &missed, &seen);
    }
    let mut given = seen.given.iter();
    let (_, said) = given.find(|(at, _)| at.contains("'s say ")).unwrap();
    assert_eq!(
        said["text"],
        "Said in beat 1. Your whisper was heard by Garrow Teague and the GM. Ilse Varrow can see \
         that the two of you whisper, and cannot hear the words. Your attempt is seen by Ilse \
         Varrow, Garrow Teague and the GM."
    );
}

/// Everything Maren's session was answered, in order: what it called, and the whole answer.
type Answers = Vec<(String, String, bool)>;

/// A scene at the running table, with Maren alone in the mill on the real bridge, and
/// Garrow's session and the owner as Ilse at the landing: a beat and the opening of the next,
/// then a new controller of her seat and a table that starts again. What `busy` has the
/// others do is nothing she is told of. Her answers, and what the owner was shown.
fn at_the_running_table(busy: bool) -> (Answers, String) {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, maren) = seated(data.path());
    let mut given: Answers = Vec::new();
    let calls = |maren: &mut Agent, given: &mut Answers, tool: &str, arguments: Value| {
        let (answer, refused) = maren.calls(tool, arguments.clone());
        given.push((format!("{tool} {arguments}"), answer, refused));
    };
    let looks = |maren: &mut Agent, given: &mut Answers, beat: u64| {
        calls(maren, given, "get_context", json!({}));
        for (tool, arguments) in [
            ("ask_gm", json!({"beat": beat + 1, "words": "Is it lit?"})),
            ("say", json!({"beat": beat + 1, "pass": true})),
            ("answer_gm", json!({"beat": beat, "words": "Yes."})),
            ("roll_dice", json!({"beat": beat})),
            ("withdraw_attempt", json!({"beat": beat})),
        ] {
            calls(maren, given, tool, arguments);
        }
    };
    let mut maren = maren;
    let mut opens = vec![
        goes(&["Garrow", "Ilse"], LANDING),
        goes(&["Maren"], MILL),
        landing("Rain on the river."),
        told_in(MILL, narration("Dust in the mill.")),
    ];
    if busy {
        opens.push(landing("A bell."));
    }
    acts(&mut gm, "open_beat", opening(1, &opens));
    owner.sees("Needs your response: Your say in beat 1");
    looks(&mut maren, &mut given, 1);
    if busy {
        acts(
            &mut garrow,
            "ask_gm",
            json!({"beat": 1, "words": "Is it deep?"}),
        );
        acts(
            &mut gm,
            "answer_question",
            json!({"question": 1, "kind": "can_tell", "words": "Waist deep."}),
        );
        let swims = json!({"beat": 1, "words": "Hold this.", "attempt": "Swim to the raft."});
        acts(&mut garrow, "say", swims);
    } else {
        acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    }
    looks(&mut maren, &mut given, 1);
    let own = json!({"beat": 1, "words": "Quiet.", "attempt": "Light a lamp."});
    calls(&mut maren, &mut given, "say", own);
    looks(&mut maren, &mut given, 1);
    owner.types(if busy {
        "/tell Garrow Mind the cold. /attempt Haul the rope."
    } else {
        "/pass"
    });
    owner.sees("Said in beat 1.");
    looks(&mut maren, &mut given, 1);
    if busy {
        let of = json!({"beat": 1, "pc": "Garrow", "difficulty": "likely", "risk": "The cold."});
        acts(&mut gm, "call_check", of);
    }
    looks(&mut maren, &mut given, 1);
    if busy {
        acts(&mut garrow, "roll_dice", json!({"beat": 1}));
        let told = [
            landing("He goes under."),
            goes(&["Garrow"], "On the raft"),
            told_in("On the raft", narration("He climbs up.")),
        ];
        acts(&mut gm, "narrate_outcome", outcome(1, "Garrow", &told));
    }
    looks(&mut maren, &mut given, 1);
    let told = [told_in(MILL, narration("It catches."))];
    acts(&mut gm, "narrate_outcome", outcome(1, "Maren", &told));
    looks(&mut maren, &mut given, 1);
    // Her session waits while the others go on, and is woken by the next beat alone.
    let waiting = waits(maren);
    owner.until_seats("Maren Esk: handed over, held by a session: waiting for the table");
    if busy {
        acts(
            &mut gm,
            "narrate_outcome",
            outcome(1, "Ilse", &[landing("It snaps.")]),
        );
        acts(
            &mut garrow,
            "ask_gm",
            json!({"beat": 1, "words": "Is it far?"}),
        );
        acts(
            &mut gm,
            "answer_question",
            json!({"question": 2, "kind": "can_tell", "words": "No."}),
        );
        owner.until_seats("Maren Esk: handed over, held by a session: waiting for the table");
    }
    let mut opens = vec![told_in(MILL, narration("The lamp gutters."))];
    if busy {
        opens.push(goes(&["Ilse"], "On the road"));
    }
    acts(&mut gm, "open_beat", opening(2, &opens));
    let (mut maren, woken) = waiting.join().unwrap();
    given.push(("wait_for_event".to_owned(), woken, false));
    looks(&mut maren, &mut given, 2);

    owner.types("/hand-over maren");
    let mut incoming = Agent::launch(&owner.seat_file("Maren Esk"));
    looks(&mut incoming, &mut given, 2);
    calls(&mut maren, &mut given, "get_context", json!({}));
    owner.types("/quit");
    owner.sees(QUIT_AGAIN);
    owner.types("/quit");
    assert!(owner.table.wait().unwrap().success());
    let shown = owner.everything();
    let mut owner = Owner::launch(data.path(), &args("--free-play --seat ilse"));
    owner.sees("handed over here.\n> ");
    looks(&mut incoming, &mut given, 2);
    owner.leaves();
    (given, shown)
}

#[test]
fn at_the_running_table_too_a_seat_is_answered_the_same_whatever_happens_in_another_place() {
    let (quiet, _) = at_the_running_table(false);
    let (busy, shown) = at_the_running_table(true);

    // It happened: the owner's character saw it, and then went to a place of her own.
    for happened in [
        "A bell.",
        "Garrow Teague attempts: Swim to the raft.",
        "He goes under.",
        "It snaps.",
        "Beat 2 opens. Where you are: On the road.",
    ] {
        assert!(shown.contains(happened), "{happened:?} in:\n{shown}");
    }
    for (one, other) in busy.iter().zip(&quiet) {
        assert_eq!(one, other);
    }
    assert_eq!(busy.len(), quiet.len());
    let (_, woken, _) = quiet
        .iter()
        .find(|(tool, ..)| tool == "wait_for_event")
        .unwrap();
    for told in [
        "Beat 2 opens. Where you are: In the mill.",
        "The lamp gutters.",
        "Where you are: In the mill.\nWho can hear you: the GM.\n\
         Elsewhere: Ilse Varrow and Garrow Teague.\n",
    ] {
        assert!(woken.contains(told), "{told:?} in:\n{woken}");
    }
}

#[test]
fn at_each_stage_of_a_divided_beat_a_restart_and_a_new_controller_show_a_seat_the_same_and_nothing_of_elsewhere()
 {
    let (_dir, store) = store();
    let mut scene = Some(Scene::new(&store, SUCCEEDS));
    // Everything told, said and done in each place, for no seat of the other to be shown.
    let landed = [
        "Rain.",
        "Hold on.",
        "Untie the raft.",
        "By hand?",
        "With a knife.",
        "It goes.",
        "The knot parts.",
        "The raft drifts.",
        "Is it deep?",
        "Waist deep.",
    ];
    let milled = [
        "Dust.",
        "Anyone?",
        "Light a lamp.",
        "What with?",
        "A flint.",
        "It burns.",
    ];
    let holds = |view: &Value, words: &str| {
        let mut history = view["history"].as_array().unwrap().iter();
        history.any(|entry| entry["text"].as_str().unwrap().contains(words))
    };
    let mut stages = 0;
    let mut check = |scene: &mut Option<Scene>, at: &str| {
        for (seat, elsewhere) in [
            ("ilse", &milled[..]),
            ("garrow", &milled[..]),
            ("maren", &landed[..]),
        ] {
            let table = scene.as_mut().unwrap();
            let before = table.view(seat);
            for words in elsewhere {
                let told = holds(&before, words);
                assert!(!told, "{at}, {seat}: {words:?} in {before}");
            }
            assert_eq!(before["beat"]["attempts"], Value::Null, "{at}, {seat}");
            table.hands_over(seat);
            assert_eq!(table.view(seat), before, "{at}: {seat}'s new controller");
            *scene = None;
            let table = scene.insert(Scene::new(&store, SUCCEEDS));
            assert_eq!(table.view(seat), before, "{at}: {seat} at another table");
        }
        stages += 1;
    };
    let of = |pc: &str, mut more: Value| {
        more["beat"] = json!(1);
        more["pc"] = json!(pc);
        more
    };
    let mill = |words: &str| told_in(MILL, narration(words));
    let opens = [
        goes(&["Ilse", "Garrow"], LANDING),
        goes(&["Maren"], MILL),
        landing("Rain."),
        mill("Dust."),
    ];
    let steps: Vec<(&str, &'static str, &'static str, Value)> = vec![
        ("the beat opens", "gm", "open_beat", opening(1, &opens)),
        (
            "a question waits",
            "garrow",
            "ask",
            json!({"beat": 1, "words": "Is it deep?"}),
        ),
        (
            "it is answered",
            "gm",
            "answer_question",
            json!({"question": 1, "kind": "can_tell", "words": "Waist deep."}),
        ),
        (
            "Ilse's say",
            "ilse",
            "say",
            json!({"beat": 1, "words": "Hold on.", "attempt": "Untie the raft."}),
        ),
        (
            "Maren's say",
            "maren",
            "say",
            json!({"beat": 1, "words": "Anyone?", "attempt": "Light a lamp."}),
        ),
        (
            "the last say",
            "garrow",
            "say",
            json!({"beat": 1, "pass": true}),
        ),
        (
            "a clarification waits",
            "gm",
            "ask_about_attempt",
            of("Ilse", json!({"words": "By hand?"})),
        ),
        (
            "it is given",
            "ilse",
            "answer_gm",
            json!({"beat": 1, "words": "With a knife."}),
        ),
        (
            "a check waits",
            "gm",
            "call_check",
            of("Ilse", json!({"difficulty": "likely", "risk": "It goes."})),
        ),
        ("it is rolled", "ilse", "roll_dice", json!({"beat": 1})),
        (
            "what follows",
            "gm",
            "resolve",
            outcome(1, "Ilse", &[landing("The knot parts.")]),
        ),
        (
            "the other's clarification",
            "gm",
            "ask_about_attempt",
            of("Maren", json!({"words": "What with?"})),
        ),
        (
            "it is given",
            "maren",
            "answer_gm",
            json!({"beat": 1, "words": "A flint."}),
        ),
        (
            "the next beat waits",
            "gm",
            "resolve",
            outcome(1, "Maren", &[mill("It burns.")]),
        ),
        (
            "the next beat opens",
            "gm",
            "open_beat",
            opening(2, &[landing("The raft drifts.")]),
        ),
    ];
    let count = steps.len();
    for (at, seat, op, arguments) in steps {
        scene.as_mut().unwrap().does(seat, op, arguments);
        check(&mut scene, at);
    }
    assert_eq!(stages, count);
    // The same reading finds each of them in the GM's history.
    let gm = scene.unwrap().view("gm");
    for words in landed.iter().chain(&milled) {
        assert!(holds(&gm, words), "{words:?} in {gm}");
    }
}

/// Where the beat stands while `watched`'s own say is had and nothing reaches them.
#[test]
fn after_its_say_a_seat_is_given_the_same_until_something_reaches_it_but_for_a_companions_card() {
    // Each seat in turn: a session's, and the owner's at the window; and what its say ends
    // with. Garrow's attempt is declared before it, and the other companion passes after it.
    for (seat, other, other_name) in [
        ("maren", "ilse", "Ilse Varrow"),
        ("ilse", "maren", "Maren Esk"),
    ] {
        for own in [json!({"pass": true}), json!({"attempt": "Free the wheel."})] {
            let what = format!("{seat}, {own}");
            let (_dir, store) = store();
            let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
            let mut seen = Watched::new(seat);
            scene.opens(1, "Rain drums on the yard.");
            let mut say = own.clone();
            say["beat"] = json!(1);
            let attempted = own["attempt"].is_string();
            if attempted {
                seen.does(&mut scene, "say", say);
                scene.does("garrow", "say", attempts("Shoulder the door."));
            } else {
                scene.does("garrow", "say", attempts("Shoulder the door."));
                seen.does(&mut scene, "say", say);
            }
            let others_owe = seen.looks(&mut scene, 1);
            seen.waits(&mut scene);
            assert!(!seen.is_told(&mut scene, "nothing"), "{what}");

            // The last say: its companion's card is all that changes, and a window is told.
            scene.does(other, "say", json!({"beat": 1, "pass": true}));
            assert_eq!(
                seen.is_told(&mut scene, "the last say"),
                seat == "ilse",
                "{what}"
            );
            let mut resolving = seen.looks(&mut scene, 1);
            assert_eq!(resolving, once_said(&others_owe, other_name), "{what}");
            if attempted {
                scene.resolves(scene_name(seat), "It lifts.");
                assert_eq!(seen.is_told(&mut scene, "its outcome"), seat == "ilse");
                resolving = seen.looks(&mut scene, 1);
            }

            // The GM works through Garrow's attempt until the beat has nothing left.
            let steps = [
                asks("garrow", "Is it oak?"),
                vec![clarifies(), clarified()],
                asks(other, "Who is there?"),
                vec![calls_a_check(), withdraws()],
                asks("garrow", "And now?"),
            ];
            quietly(
                &mut scene,
                std::slice::from_mut(&mut seen),
                1,
                steps.concat(),
            );
            let gm = scene.view("gm");
            assert_eq!(gm["pending"]["question"], "Open beat 2.", "{what}");
            assert_eq!(seen.looks(&mut scene, 1), resolving, "{what}");

            // Another table, and the same seat with it, finds the seat as it was.
            drop(scene);
            let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
            let after = seen.looks(&mut scene, 1);
            assert_eq!(after, resolving, "{what}: at a table that started again");
            scene.opens(2, "The shutter bangs.");
            assert_ne!(seen.looks(&mut scene, 2), resolving, "{what}");
        }
    }
}

/// The name the scene gives the PC of `seat`.
fn scene_name(seat: &str) -> &'static str {
    let named = scene::PARTY.iter().find(|(id, _)| *id == seat);
    named.expect("A PC").1
}

#[test]
fn a_scene_that_ends_does_not_say_how_far_the_beat_had_come() {
    // The scene ends while Garrow's attempt is in hand, and once the next beat waits.
    let ended = |further: bool| {
        let (_dir, store) = store();
        let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
        scene.opens(1, "Rain drums on the yard.");
        scene.does("garrow", "say", attempts("Shoulder the door."));
        scene.does("maren", "say", json!({"beat": 1, "pass": true}));
        scene.does("ilse", "say", json!({"beat": 1, "pass": true}));
        scene.does("gm", "ask_about_attempt", clarifies().2);
        if further {
            scene.does("garrow", "withdraw_attempt", json!({"beat": 1}));
        }
        let mut watched = [Watched::new("maren"), Watched::new("ilse")];
        let gm = scene.view("gm");
        scene
            .table
            .stop(Caller::Owner { seat: "ilse" }, "stop")
            .unwrap();
        for watched in &mut watched {
            watched.notes(&mut scene, "the end", 1);
        }
        drop(scene);
        let mut scene = Scene::with_window(&store, SUCCEEDS, "ilse");
        for watched in &mut watched {
            watched.notes(&mut scene, "a table that started again", 1);
        }
        (watched, gm["beat"]["stage"].clone())
    };
    let (in_hand, stage) = ended(false);
    assert_eq!(stage, "resolving");
    let (next_waits, stage) = ended(true);
    assert_eq!(stage, "opening");
    for (one, other) in in_hand.iter().zip(&next_waits) {
        same("the end", one, other);
    }
}

#[test]
fn a_player_is_shown_its_own_part_of_the_beat_and_the_gm_the_whole_of_it() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    let beat = |scene: &mut Scene, seat: &str| scene.view(seat)["beat"].clone();
    // The PC itself and those beside it, in the party's order, whoever spoke first.
    let party = |had: [bool; 3]| -> Value {
        let cards = scene::PARTY.iter().zip(had);
        cards
            .map(|((_, name), said)| json!({"name": name, "said": said}))
            .collect()
    };
    for seat in ["ilse", "garrow", "maren"] {
        let shown = beat(&mut scene, seat);
        assert_eq!(shown, json!({"party": party([false; 3])}), "{seat}");
    }
    scene.opens(1, "Rain drums on the yard.");
    scene.does("maren", "say", attempts("Free the wheel."));
    scene.does("garrow", "say", attempts("Shoulder the door."));
    let own = json!({"by": "Maren Esk", "attempt": "Free the wheel.", "resolved": false});
    assert_eq!(
        beat(&mut scene, "maren"),
        json!({"number": 1, "place": YARD, "party": party([false, true, true]), "attempt": own})
    );
    assert_eq!(
        beat(&mut scene, "ilse"),
        json!({"number": 1, "place": YARD, "party": party([false, true, true])})
    );
    assert_eq!(
        beat(&mut scene, "gm"),
        json!({"number": 1, "stage": "open", "said": ["Maren Esk", "Garrow Teague"],
        "owed": ["Ilse Varrow"], "attempts": [
            own,
            {"by": "Garrow Teague", "attempt": "Shoulder the door.", "resolved": false},
        ], "places": [
            {"place": YARD, "pcs": ["Ilse Varrow", "Garrow Teague", "Maren Esk"]},
        ]})
    );
}

#[test]
fn the_requests_compared_hold_every_tool_of_a_player_s_seat() {
    let asked: Vec<&str> = probes("maren", 1, false, false)
        .into_iter()
        .map(|(op, _)| op)
        .collect();
    for tool in tool_names(Role::FreePc) {
        let op = match tool.as_str() {
            // What every look at a seat begins with, and what the seat holds meanwhile.
            "get_context" | "wait_for_event" => continue,
            "read_dossier" => "dossier",
            "ask_gm" => "ask",
            other => other,
        };
        assert!(asked.contains(&op), "Nothing asks for {tool}");
    }
}
