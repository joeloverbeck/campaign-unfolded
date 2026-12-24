//! What one player can tell of what the others and the GM do, in free play: nothing that did
//! not reach their character (docs/foundation/playing.md, "Each character's perspective";
//! spec #205, "What a seat is shown"). Two scenes that differ only in what a seat is not told
//! are compared by every answer that seat gets, whole (`table/tests/scene`), at a table in
//! this process that answers it as the running table does. One of the seats compared is a
//! session's, and the other is the owner's at the window.

mod scene;
mod support;

use campaign_table::Caller;
use campaign_table::bridge::{Role, tool_names};
use scene::{
    FAILS, SUCCEEDS, Scene, Step, Watched, kinds, once_said, probes, quietly, same, store,
};
use serde_json::{Value, json};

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
        json!({"number": 1, "party": party([false, true, true]), "attempt": own})
    );
    assert_eq!(
        beat(&mut scene, "ilse"),
        json!({"number": 1, "party": party([false, true, true])})
    );
    assert_eq!(
        beat(&mut scene, "gm"),
        json!({"number": 1, "stage": "open", "said": ["Maren Esk", "Garrow Teague"],
        "owed": ["Ilse Varrow"], "attempts": [
            own,
            {"by": "Garrow Teague", "attempt": "Shoulder the door.", "resolved": false},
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
