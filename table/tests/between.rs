//! What stays between one player and the GM in free play, at a table in this process that
//! answers each seat's session as the running table does, numbers and all: a question, its
//! answer, a clarification, its answer, a check, its roll, a withdrawal and a pass
//! (docs/foundation/playing.md, "Each character's perspective", and
//! docs/foundation/time-and-recovery.md, PACE-15 to PACE-20; spec #205, "Who is told").
//! Every scene here is played with each seat's session in turn, so what a seat is told is
//! what its tools would show it.

mod scene;
mod support;

use scene::{SEATS, SUCCEEDS, Scene, store};
use serde_json::{Value, json};
use std::path::Path;
use support::free::{YARD, narration, opening, outcome, told_in, told_to};

/// The history of `view` as the test writes it: who, what kind, to whom, and the words. That
/// everyone went to the one place this file plays in, which the GM is shown, is left out.
fn told(view: &Value) -> Vec<String> {
    let text = |value: &Value| value.as_str().unwrap_or("-").to_owned();
    let history = view["history"].as_array().unwrap();
    history
        .iter()
        .filter(|entry| entry["kind"] != "goes")
        .map(|entry| {
            let [speaker, kind, to, words] =
                ["speaker", "kind", "to", "text"].map(|field| text(&entry[field]));
            format!("{speaker} | {kind} | {to} | {words}")
        })
        .collect()
}

/// A beat in which each thing that stays between a player and the GM happens, to Garrow and
/// to Maren, and Ilse passes.
fn everything(store: &Path) -> Scene {
    let mut scene = Scene::new(store, SUCCEEDS);
    scene.opens(1, "Rain drums on the yard.");
    scene.does(
        "garrow",
        "ask",
        json!({"beat": 1, "words": "Is the bar new?"}),
    );
    scene.does(
        "gm",
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": "New oak."}),
    );
    let attempts = |attempt: &str| json!({"beat": 1, "attempt": attempt});
    scene.does("garrow", "say", attempts("Shoulder the door."));
    scene.does("maren", "say", attempts("Free the wheel."));
    scene.does("ilse", "say", json!({"beat": 1, "pass": true}));
    let of = |pc: &str, words: &str| json!({"beat": 1, "pc": pc, "words": words});
    scene.does("gm", "ask_about_attempt", of("Garrow Teague", "Break it?"));
    scene.does("garrow", "answer_gm", json!({"beat": 1, "words": "Yes."}));
    scene.does(
        "gm",
        "call_check",
        json!({"beat": 1, "pc": "Garrow Teague", "difficulty": "uncertain", "risk": "It cracks."}),
    );
    scene.does("garrow", "roll_dice", json!({"beat": 1}));
    scene.resolves("Garrow Teague", "The bar splits.");
    scene.does("gm", "ask_about_attempt", of("Maren Esk", "Which wheel?"));
    scene.does("maren", "withdraw_attempt", json!({"beat": 1}));
    scene
}

/// What everyone is told of that beat, up to Maren's say, between which each seat's own
/// entries stand.
const RAIN: [&str; 2] = [
    "- | opening | - | ",
    "- | narration | - | Rain drums on the yard.",
];
const SAYS: [&str; 2] = [
    "Garrow Teague | attempt | - | Shoulder the door.",
    "Maren Esk | attempt | - | Free the wheel.",
];
const SPLITS: [&str; 2] = ["- | outcome | - | ", "- | narration | - | The bar splits."];

#[test]
fn each_player_is_told_what_passed_between_them_and_the_gm_and_nothing_of_another_s() {
    let (_dir, store) = store();
    let mut scene = everything(&store);

    let expected: [(&str, Vec<&str>); 4] = [
        (
            "garrow",
            [
                &RAIN[..],
                &[
                    "Garrow Teague | question | the GM | Is the bar new?",
                    "- | answer | you | New oak.",
                ],
                &SAYS,
                &[
                    "- | clarification | you | Break it?",
                    "Garrow Teague | clarified | the GM | Yes.",
                    "- | check | you | It cracks.",
                    "Garrow Teague | roll | the GM | ",
                ],
                &SPLITS,
            ]
            .concat(),
        ),
        (
            "maren",
            [
                &RAIN[..],
                &SAYS,
                &SPLITS,
                &[
                    "- | clarification | you | Which wheel?",
                    "Maren Esk | withdrawal | the GM | Free the wheel.",
                ],
            ]
            .concat(),
        ),
        (
            "ilse",
            [
                &RAIN[..],
                &SAYS,
                &["Ilse Varrow | pass | the GM | "],
                &SPLITS,
            ]
            .concat(),
        ),
        (
            "gm",
            [
                &RAIN[..],
                &[
                    "Garrow Teague | question | you | Is the bar new?",
                    "- | answer | Garrow Teague | New oak.",
                ],
                &SAYS,
                &[
                    "Ilse Varrow | pass | you | ",
                    "- | clarification | Garrow Teague | Break it?",
                    "Garrow Teague | clarified | you | Yes.",
                    "- | check | Garrow Teague | It cracks.",
                    "Garrow Teague | roll | you | ",
                ],
                &SPLITS,
                &[
                    "- | clarification | Maren Esk | Which wheel?",
                    "Maren Esk | withdrawal | you | Free the wheel.",
                ],
            ]
            .concat(),
        ),
    ];
    for (seat, expected) in &expected {
        assert_eq!(told(&scene.view(seat)), *expected, "{seat}");
    }
}

#[test]
fn the_beat_shows_the_gm_and_the_player_alone_what_has_become_of_an_attempt() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    scene.opens(1, "Rain drums on the yard.");
    let attempts = |attempt: &str| json!({"beat": 1, "attempt": attempt});
    scene.does("garrow", "say", attempts("Shoulder the door."));
    scene.does("maren", "say", attempts("Free the wheel."));
    scene.does("ilse", "say", attempts("Climb the wheel."));
    let garrow = |more: Value| {
        let mut arguments = json!({"beat": 1, "pc": "Garrow Teague"});
        for (name, value) in more.as_object().unwrap() {
            arguments[name] = value.clone();
        }
        arguments
    };
    scene.does(
        "gm",
        "ask_about_attempt",
        garrow(json!({"words": "Break it?"})),
    );
    scene.does("garrow", "answer_gm", json!({"beat": 1, "words": "Yes."}));
    scene.does(
        "gm",
        "call_check",
        garrow(json!({"difficulty": "likely", "risk": "It cracks."})),
    );
    scene.does("garrow", "withdraw_attempt", json!({"beat": 1}));

    let whole = json!({"by": "Garrow Teague", "attempt": "Shoulder the door.",
        "resolved": false, "withdrawn": true,
        "clarification": {"asked": "Break it?", "answer": "Yes."},
        "check": {"difficulty": "likely", "needs": 6, "risk": "It cracks."}});
    let beat = |scene: &mut Scene, seat: &str| scene.view(seat)["beat"].clone();
    assert_eq!(beat(&mut scene, "gm")["attempts"][0], whole);
    assert_eq!(beat(&mut scene, "garrow")["attempt"], whole);
    for (seat, name, attempt) in [
        ("maren", "Maren Esk", "Free the wheel."),
        ("ilse", "Ilse Varrow", "Climb the wheel."),
    ] {
        let own = json!({"by": name, "attempt": attempt, "resolved": false});
        assert_eq!(beat(&mut scene, seat)["attempt"], own, "{seat}");
    }
}

#[test]
fn the_gm_alone_is_told_who_saw_a_withdrawn_attempt_begin() {
    let (_dir, store) = store();
    let mut scene = everything(&store);

    let saw = |view: &Value| -> Vec<Value> {
        let history = view["history"].as_array().unwrap();
        history
            .iter()
            .filter(|entry| !entry["saw_it_begin"].is_null())
            .map(|entry| json!([entry["kind"], entry["saw_it_begin"]]))
            .collect()
    };
    assert_eq!(
        saw(&scene.view("gm")),
        [json!(["withdrawal", ["Ilse Varrow", "Garrow Teague"]])]
    );
    for seat in ["garrow", "maren", "ilse"] {
        assert_eq!(saw(&scene.view(seat)), Vec::<Value>::new(), "{seat}");
    }
}

/// What Garrow gives of an attempt, and how the GM is told it: the part others see, a hidden
/// part alone, or both.
fn in_parts() -> [(Value, &'static str); 3] {
    [
        (json!({"attempt": "Lean on the door."}), "Lean on the door."),
        (
            json!({"hidden": "Work the pin out."}),
            "(hidden part: Work the pin out.)",
        ),
        (
            json!({"attempt": "Lean on the door.", "hidden": "Work the pin out."}),
            "Lean on the door. (hidden part: Work the pin out.)",
        ),
    ]
}

/// The scene of a beat in which Garrow attempts `parts` and the others pass, and the store.
fn garrow_attempts(parts: &Value) -> (tempfile::TempDir, std::path::PathBuf, Scene) {
    let (dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    scene.opens(1, "Rain drums on the yard.");
    let mut say = parts.clone();
    say["beat"] = json!(1);
    scene.does("garrow", "say", say);
    for seat in ["ilse", "maren"] {
        scene.does(seat, "say", json!({"beat": 1, "pass": true}));
    }
    (dir, store, scene)
}

fn of_garrow_s(mut more: Value) -> Value {
    more["beat"] = json!(1);
    more["pc"] = json!("Garrow");
    more
}

/// The attempt `parts`, as the beat shows it to its player and to the GM, with `more` of it.
fn garrow_s(parts: &Value, more: &Value) -> Value {
    let mut attempted = json!({"by": "Garrow Teague", "resolved": false});
    for added in [parts, more] {
        for (name, value) in added.as_object().unwrap() {
            attempted[name] = value.clone();
        }
    }
    attempted
}

#[test]
fn an_attempt_in_either_part_or_both_is_clarified_rolled_for_and_resolved_alike() {
    for (parts, in_words) in in_parts() {
        let (_dir, store, mut scene) = garrow_attempts(&parts);
        let clarification = json!({"asked": "How?", "answer": "By hand."});
        let check = json!({"difficulty": "likely", "needs": 6, "risk": "It creaks."});
        let rolled = json!({"difficulty": "likely", "needs": 6, "risk": "It creaks.",
            "roll": {"dice": [6, 2], "total": 8, "success": true}});
        let work = format!("Resolve Garrow Teague's attempt in beat 1: {in_words}");
        assert_eq!(scene.view("gm")["pending"]["question"], *work);
        let steps = [
            (
                "gm",
                "ask_about_attempt",
                of_garrow_s(json!({"words": "How?"})),
                json!({"clarification": {"asked": "How?"}}),
            ),
            (
                "garrow",
                "answer_gm",
                json!({"beat": 1, "words": "By hand."}),
                json!({"clarification": clarification}),
            ),
            (
                "gm",
                "call_check",
                of_garrow_s(json!({"difficulty": "likely", "risk": "It creaks."})),
                json!({"clarification": clarification, "check": check}),
            ),
            (
                "garrow",
                "roll_dice",
                json!({"beat": 1}),
                json!({"clarification": clarification, "check": rolled}),
            ),
        ];
        for (seat, op, arguments, more) in steps {
            scene.does(seat, op, arguments);
            // The same at a table that starts again, and to a new controller.
            drop(scene);
            scene = Scene::new(&store, SUCCEEDS);
            let whole = garrow_s(&parts, &more);
            assert_eq!(scene.view("garrow")["beat"]["attempt"], whole, "{op}");
            assert_eq!(scene.view("gm")["beat"]["attempts"], json!([whole]), "{op}");
        }
        let work = format!(
            "Resolve Garrow Teague's attempt in beat 1 from its roll. It rolled 6 and 2, 8 \
             against 6 or more: a success. The attempt: {in_words}"
        );
        assert_eq!(scene.view("gm")["pending"]["question"], *work);
        // Told to the yard, it says whose attempt it follows only to those who saw one begin.
        let gives = [told_in(YARD, narration("The door gives."))];
        scene.does("gm", "resolve", outcome(1, "Garrow", &gives));
        assert_eq!(scene.view("garrow")["beat"]["attempt"]["resolved"], true);
        assert_eq!(scene.view("gm")["pending"]["question"], "Open beat 2.");
        for seat in ["ilse", "maren"] {
            let view = scene.view(seat);
            let last = view["history"].as_array().unwrap().last().unwrap().clone();
            assert_eq!(last["text"], "The door gives.", "{seat}");
            let whose = if parts["attempt"].is_null() {
                Value::Null
            } else {
                json!("Garrow Teague")
            };
            assert_eq!(last["resolves"], whose, "{seat}, {parts}");
            let tells = |line: &String| line.contains("pin out");
            assert!(!told(&view).iter().any(tells), "{seat}: {view}");
            assert_eq!(view["beat"]["attempts"], Value::Null, "{seat}: {view}");
        }
        // The GM's history holds the hidden part, where there is one.
        let gm = told(&scene.view("gm"));
        let hidden = gm.iter().any(|line| line.contains("pin out"));
        assert_eq!(hidden, !parts["hidden"].is_null(), "{gm:?}");
    }
}

#[test]
fn a_withdrawn_attempt_is_whole_to_the_gm_who_is_told_others_saw_it_begin_only_if_they_did() {
    for (parts, _) in in_parts() {
        let (_dir, _store, mut scene) = garrow_attempts(&parts);
        let others = ["ilse", "maren"].map(|seat| scene.view(seat));
        let asks = of_garrow_s(json!({"words": "How?"}));
        scene.does("gm", "ask_about_attempt", asks);
        scene.does("garrow", "withdraw_attempt", json!({"beat": 1}));

        let last = |view: Value| view["history"].as_array().unwrap().last().unwrap().clone();
        let mut withdrawal = json!({"speaker": "Garrow Teague", "to": "the GM", "beat": 1,
            "kind": "withdrawal", "text": parts["attempt"].as_str().unwrap_or("")});
        if !parts["hidden"].is_null() {
            withdrawal["hidden"] = parts["hidden"].clone();
        }
        assert_eq!(last(scene.view("garrow")), withdrawal);
        withdrawal["to"] = json!("you");
        if !parts["attempt"].is_null() {
            withdrawal["saw_it_begin"] = json!(["Ilse Varrow", "Maren Esk"]);
        }
        let gm = scene.view("gm");
        assert_eq!(gm["pending"]["question"], "Open beat 2.");
        assert_eq!(last(gm), withdrawal);
        assert_eq!(["ilse", "maren"].map(|seat| scene.view(seat)), others);
    }
}

#[test]
fn a_say_ends_with_an_attempt_in_either_part_or_a_pass_and_never_both_or_neither() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    scene.opens(1, "Rain drums on the yard.");
    let before = SEATS.map(|seat| scene.view(seat));
    let neither = "A say ends with an attempt or a pass: say what Garrow Teague attempts, or pass.";
    let both = "A say has an attempt or a pass, not both.";
    for (mut say, reason) in [
        (json!({"words": "Cold."}), neither),
        (json!({"attempt": " ", "hidden": ""}), neither),
        (json!({"hidden": "Work the pin out.", "pass": true}), both),
        (
            json!({"attempt": "Lean.", "hidden": "Work the pin out.", "pass": true}),
            both,
        ),
    ] {
        say["beat"] = json!(1);
        let refused = scene.asks("garrow", "say", say.clone());
        assert_eq!(refused["status"], "refused", "{say}: {refused}");
        assert_eq!(refused["reason"], reason, "{say}");
    }
    assert_eq!(SEATS.map(|seat| scene.view(seat)), before);
    // Words, whispered to one companion, go with a hidden part as with any say.
    let say = json!({"beat": 1, "words": "Now.", "to": "Maren", "hidden": "Work the pin out."});
    let said = scene.does("garrow", "say", say);
    assert_eq!(
        said,
        "Said in beat 1. Your whisper was heard by Maren Esk and the GM. Ilse Varrow can see that \
         the two of you whisper, and cannot hear the words. Only the GM is told what you attempt."
    );
    // What follows a hidden part can be told to its player alone.
    for seat in ["ilse", "maren"] {
        scene.does(seat, "say", json!({"beat": 1, "pass": true}));
    }
    let loose = [told_to(&["Garrow"], narration("It is loose."))];
    scene.does("gm", "resolve", outcome(1, "Garrow", &loose));
}

/// Make the store at `store` what the table kept of the same scene before #207: every entry
/// told to every seat, and each question recorded as one for everyone present.
fn as_told_before(store: &Path) {
    let store = rusqlite::Connection::open(store).unwrap();
    let everyone = "gm,ilse,garrow,maren";
    let public: String = store
        .query_row(
            "SELECT audience FROM events WHERE kind = 'opening'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(public, everyone, "What the table keeps for everyone");
    let moved = store
        .execute(
            "UPDATE events SET audience = ?1 WHERE audience != ?1",
            [everyone],
        )
        .unwrap();
    assert!(moved > 0, "No entry was between a player and the GM");
    let questions = store.execute("UPDATE questions SET alone = 0", []).unwrap();
    assert!(questions > 0, "No question was kept");
}

#[test]
fn a_table_from_before_keeps_every_entry_with_those_it_was_told_to_and_goes_on_by_the_new_rule() {
    let (_dir, store) = store();
    let mut scene = everything(&store);
    scene.opens(2, "The shutter bangs.");
    // A question for everyone present was still waiting when that table was last left.
    scene.does(
        "garrow",
        "ask",
        json!({"beat": 2, "words": "Who is there?"}),
    );
    drop(scene);
    as_told_before(&store);

    let mut scene = Scene::new(&store, SUCCEEDS);
    let before: Vec<Vec<String>> = SEATS.map(|seat| told(&scene.view(seat))).to_vec();
    let expected = [
        &RAIN[..],
        &[
            "Garrow Teague | question | - | Is the bar new?",
            "- | answer | - | New oak.",
        ],
        &SAYS,
        &[
            "Ilse Varrow | pass | - | ",
            "- | clarification | - | Break it?",
            "Garrow Teague | clarified | - | Yes.",
            "- | check | - | It cracks.",
            "Garrow Teague | roll | - | ",
        ],
        &SPLITS,
        &[
            "- | clarification | - | Which wheel?",
            "Maren Esk | withdrawal | - | Free the wheel.",
            "- | opening | - | ",
            "- | narration | - | The shutter bangs.",
            "Garrow Teague | question | - | Who is there?",
        ],
    ]
    .concat();
    for (seat, before) in SEATS.iter().zip(&before) {
        assert_eq!(*before, expected, "{seat}");
    }
    // Everyone was told of that withdrawal, so nobody waits to be told what they see of it.
    let gm = scene.view("gm");
    let history = gm["history"].as_array().unwrap();
    assert!(history.iter().all(|entry| entry["saw_it_begin"].is_null()));

    // What is told from now on is between Garrow and the GM.
    scene.does(
        "gm",
        "answer_question",
        json!({"question": 2, "kind": "can_tell", "words": "Two men."}),
    );
    for (seat, before) in SEATS.iter().zip(&before) {
        let mut expected = before.clone();
        expected.extend(match *seat {
            "gm" => Some("- | answer | Garrow Teague | Two men.".to_owned()),
            "garrow" => Some("- | answer | you | Two men.".to_owned()),
            _ => None,
        });
        assert_eq!(told(&scene.view(seat)), expected, "{seat}");
    }
}

#[test]
fn each_answer_names_the_question_of_the_seat_s_own_that_it_is_for() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    scene.opens(1, "Rain drums on the yard.");
    // Garrow has asked two before Maren asks hers, and hers says nothing of them.
    for (seat, words) in [
        ("garrow", "Is the bar new?"),
        ("garrow", "Is it oak?"),
        ("maren", "Is it late?"),
        ("maren", "Is it cold?"),
    ] {
        scene.does(seat, "ask", json!({"beat": 1, "words": words}));
    }
    for (number, words) in [
        (4, "Freezing."),
        (1, "New."),
        (3, "Past nine."),
        (2, "Oak."),
    ] {
        scene.does(
            "gm",
            "answer_question",
            json!({"question": number, "kind": "can_tell", "words": words}),
        );
    }
    let asked = |scene: &mut Scene, seat: &str| -> Vec<(String, Value)> {
        let view = scene.view(seat);
        let history = view["history"].as_array().unwrap().iter();
        let asked = history.filter(|it| it["kind"] == "question" || it["kind"] == "answer");
        asked
            .map(|it| {
                (
                    it["text"].as_str().unwrap().to_owned(),
                    it["question"].clone(),
                )
            })
            .collect()
    };
    let expected = |entries: &[(&str, u64)]| -> Vec<(String, Value)> {
        let entries = entries.iter();
        entries
            .map(|(text, number)| ((*text).to_owned(), json!(number)))
            .collect()
    };
    assert_eq!(
        asked(&mut scene, "maren"),
        expected(&[
            ("Is it late?", 1),
            ("Is it cold?", 2),
            ("Freezing.", 2),
            ("Past nine.", 1),
        ])
    );
    assert_eq!(
        asked(&mut scene, "garrow"),
        expected(&[
            ("Is the bar new?", 1),
            ("Is it oak?", 2),
            ("New.", 1),
            ("Oak.", 2),
        ])
    );
    // The GM's are numbered as it answers them by.
    assert_eq!(
        asked(&mut scene, "gm")[4..],
        expected(&[
            ("Freezing.", 4),
            ("New.", 1),
            ("Past nine.", 3),
            ("Oak.", 2),
        ])
    );
}

/// Where the scene stands in beat 1 of [`stages`], each with its player's work, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The beat is open and nobody has had their say.
    BeforeTheSays,
    /// Garrow alone has had his say.
    OthersOwe,
    /// Everyone has had their say, and Garrow's attempt is in hand.
    Resolving,
    /// The GM's clarification waits for Garrow.
    Clarification,
    /// The GM's check waits for Garrow.
    Check,
    /// Garrow has rolled, and the GM is to tell what follows.
    Rolled,
    /// The beat's last attempt is resolved, and beat 2 waits for the GM to open it.
    NextWaits,
}

/// Play beat 1 to the opening of beat 2, stopping at each of its stages for `at`, which
/// leaves the scene as it found it but for questions and their answers.
fn stages(scene: &mut Scene, mut at: impl FnMut(&mut Scene, Stage)) {
    let attempts = |attempt: &str| json!({"beat": 1, "attempt": attempt});
    let check =
        json!({"beat": 1, "pc": "Garrow", "difficulty": "uncertain", "risk": "The bar cracks."});
    scene.opens(1, "Rain drums on the yard.");
    at(scene, Stage::BeforeTheSays);
    scene.does("garrow", "say", attempts("Shoulder the door."));
    at(scene, Stage::OthersOwe);
    scene.does("maren", "say", attempts("Free the wheel."));
    scene.does("ilse", "say", json!({"beat": 1, "pass": true}));
    at(scene, Stage::Resolving);
    scene.does(
        "gm",
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Garrow", "words": "Break it?"}),
    );
    at(scene, Stage::Clarification);
    scene.does("garrow", "answer_gm", json!({"beat": 1, "words": "Yes."}));
    scene.does("gm", "call_check", check);
    at(scene, Stage::Check);
    scene.does("garrow", "roll_dice", json!({"beat": 1}));
    at(scene, Stage::Rolled);
    scene.resolves("Garrow Teague", "The bar splits.");
    scene.resolves("Maren Esk", "The wheel lifts.");
    at(scene, Stage::NextWaits);
}

/// The PCs' seats.
const PCS: [&str; 3] = ["garrow", "maren", "ilse"];

/// Each act of the GM that is its next at some stage of beat 1.
fn gm_acts() -> [(&'static str, Value); 4] {
    [
        ("open_beat", opening(2, &[narration("The shutter bangs.")])),
        (
            "resolve",
            outcome(1, "Garrow Teague", &[narration("It holds.")]),
        ),
        (
            "ask_about_attempt",
            json!({"beat": 1, "pc": "Garrow", "words": "With a shoulder?"}),
        ),
        (
            "call_check",
            json!({"beat": 1, "pc": "Garrow", "difficulty": "likely", "risk": "It creaks."}),
        ),
    ]
}

/// The GM answers question `number`.
fn gm_answers(scene: &mut Scene, number: u64) {
    scene.does(
        "gm",
        "answer_question",
        json!({"question": number, "kind": "can_tell", "words": "As you think."}),
    );
}

#[test]
fn a_question_is_accepted_until_the_next_beat_opens_and_holds_every_act_of_the_gm() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    // Who asks at each stage, and how many that makes for them in the beat.
    let asks = [
        (Stage::BeforeTheSays, "garrow", "Garrow Teague", 1),
        (Stage::OthersOwe, "garrow", "Garrow Teague", 2),
        (Stage::Resolving, "ilse", "Ilse Varrow", 1),
        // Garrow asks while the GM waits for him, and Maren while it waits for Garrow.
        (Stage::Clarification, "garrow", "Garrow Teague", 3),
        (Stage::Check, "maren", "Maren Esk", 1),
        (Stage::Rolled, "maren", "Maren Esk", 2),
        (Stage::NextWaits, "maren", "Maren Esk", 3),
    ];
    let mut asked = Vec::new();
    stages(&mut scene, |scene, stage| {
        let (_, seat, pc, count) = asks[asked.len()];
        let number = asked.len() + 1;
        let others: Vec<&str> = PCS.into_iter().filter(|pc| *pc != seat).collect();
        let before: Vec<Value> = others.iter().map(|other| scene.view(other)).collect();
        let answer = scene.does(
            seat,
            "ask",
            json!({"beat": 1, "words": format!("Question {number}?")}),
        );
        assert!(
            answer.ends_with(&format!(
                "You have asked {count} of your 3 questions in beat 1."
            )),
            "{stage:?}: {answer}"
        );
        let gm = scene.view("gm");
        assert_eq!(
            gm["pending"]["question"],
            format!("Answer question {number} from {pc}: Question {number}?"),
            "{stage:?}"
        );
        for (op, arguments) in gm_acts() {
            let refusal = scene.asks("gm", op, arguments);
            assert_eq!(refusal["status"], "refused", "{stage:?}, {op}: {refusal}");
            let reason = refusal["reason"].as_str().unwrap();
            if matches!(stage, Stage::BeforeTheSays | Stage::OthersOwe) {
                assert!(reason.starts_with("Beat 1 is open"), "{op}: {reason}");
            } else {
                assert!(
                    reason.starts_with(&format!("Question {number} from {pc} waits for your")),
                    "{stage:?}, {op}: {reason}"
                );
            }
        }
        assert_eq!(scene.view("gm"), gm, "{stage:?}: a refused act changed it");
        let while_it_waits: Vec<Value> = others.iter().map(|other| scene.view(other)).collect();
        gm_answers(scene, number as u64);
        let after: Vec<Value> = others.iter().map(|other| scene.view(other)).collect();
        // Nothing another player is shown tells them, the number of their own work included.
        assert_eq!(
            while_it_waits, before,
            "{stage:?}: a question reached others"
        );
        assert_eq!(after, before, "{stage:?}: an answer reached others");
        asked.push(stage);
    });

    assert_eq!(asked, asks.map(|(stage, ..)| stage));
    // Each question answered, the GM opens the next beat, and the last one's are over.
    scene.opens(2, "The shutter bangs.");
    let late = scene.asks("ilse", "ask", json!({"beat": 1, "words": "Who is there?"}));
    assert_eq!(
        late,
        json!({"status": "refused", "reason": "Beat 1 has closed. Ask in beat 2, the last to open."})
    );
}

#[test]
fn while_a_question_waits_a_player_still_answers_rolls_or_withdraws() {
    for (gm_asks, op, arguments) in [
        (
            "ask_about_attempt",
            "answer_gm",
            json!({"beat": 1, "words": "Yes."}),
        ),
        ("ask_about_attempt", "withdraw_attempt", json!({"beat": 1})),
        ("call_check", "roll_dice", json!({"beat": 1})),
        ("call_check", "withdraw_attempt", json!({"beat": 1})),
    ] {
        let (_dir, store) = store();
        let mut scene = Scene::new(&store, SUCCEEDS);
        scene.opens(1, "Rain drums on the yard.");
        scene.does(
            "garrow",
            "say",
            json!({"beat": 1, "attempt": "Shoulder it."}),
        );
        scene.does("maren", "say", json!({"beat": 1, "pass": true}));
        scene.does("ilse", "say", json!({"beat": 1, "pass": true}));
        let (_, asked) = gm_acts()
            .into_iter()
            .find(|(act, _)| *act == gm_asks)
            .unwrap();
        scene.does("gm", gm_asks, asked);
        for (seat, words) in [("garrow", "Is it oak?"), ("ilse", "Is it lit?")] {
            scene.does(seat, "ask", json!({"beat": 1, "words": words}));
        }
        scene.does("garrow", op, arguments);
        // Both questions still hold the GM's next act, whichever that now is.
        for (number, pc) in [(1, "Garrow Teague"), (2, "Ilse Varrow")] {
            for (act, arguments) in gm_acts() {
                let refusal = scene.asks("gm", act, arguments);
                let reason = refusal["reason"].as_str().unwrap_or_default();
                assert!(
                    reason.starts_with(&format!("Question {number} from {pc} waits")),
                    "After {op}, {act}: {refusal}"
                );
            }
            gm_answers(&mut scene, number);
        }
        if op != "withdraw_attempt" {
            scene.resolves("Garrow Teague", "It holds.");
        }
        scene.opens(2, "The shutter bangs.");
    }
}

#[test]
fn a_question_while_the_next_beat_waits_counts_for_the_last_one_and_is_kept_by_a_restart_and_a_new_controller()
 {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    let counted = |view: &Value| view["questions"]["asked"].clone();
    stages(&mut scene, |scene, stage| {
        if stage == Stage::BeforeTheSays {
            scene.does("garrow", "ask", json!({"beat": 1, "words": "Is it oak?"}));
            gm_answers(scene, 1);
        }
    });
    assert_eq!(counted(&scene.view("garrow")), 1, "The beat's still count");
    // One late question is answered, and one still waits.
    scene.does("garrow", "ask", json!({"beat": 1, "words": "Is it lit?"}));
    gm_answers(&mut scene, 2);
    scene.does(
        "garrow",
        "ask",
        json!({"beat": 1, "words": "Who is up there?"}),
    );
    let before = SEATS.map(|seat| scene.view(seat));
    let fourth = json!({"beat": 1, "words": "Is the moon up?"});
    let refusal = scene.asks("garrow", "ask", fourth.clone());
    assert_eq!(
        refusal["reason"],
        "You have asked the GM 3 questions in beat 1, as many as a PC may ask in a beat. Ask \
         again once beat 2 opens."
    );
    assert_eq!(
        before[1]["questions"],
        json!({"beat": 1, "asked": 3, "waiting": [{"by": "Garrow Teague", "words": "Who is up there?"}]})
    );

    // The table starts again with a new controller for every seat.
    drop(scene);
    let mut scene = Scene::new(&store, SUCCEEDS);
    for (seat, before) in SEATS.iter().zip(&before) {
        assert_eq!(scene.view(seat), *before, "{seat}");
    }
    assert_eq!(scene.asks("garrow", "ask", fourth), refusal);
    let held = scene.asks("gm", "open_beat", opening(2, &[narration("Dawn.")]));
    assert!(
        held["reason"]
            .as_str()
            .unwrap()
            .starts_with("Question 3 from Garrow Teague waits for your answer."),
        "{held}"
    );
    gm_answers(&mut scene, 3);
    assert_eq!(counted(&scene.view("garrow")), 3);
    scene.opens(2, "The shutter bangs.");
    let garrow = scene.view("garrow");
    assert_eq!(
        garrow["questions"],
        json!({"beat": 2, "asked": 0, "waiting": []})
    );
}

#[test]
fn a_refused_question_is_refused_in_the_same_words_at_every_stage_of_the_beat() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    let unopened = scene.asks("maren", "ask", json!({"beat": 1, "words": "Is it lit?"}));
    assert_eq!(
        unopened["reason"],
        "Beat 1 is not open yet. Wait for the GM to open beat 1, and ask then."
    );
    let mut refusals: Vec<(Stage, Vec<Value>)> = Vec::new();
    stages(&mut scene, |scene, stage| {
        if stage == Stage::BeforeTheSays {
            for number in 1..=3 {
                scene.does(
                    "maren",
                    "ask",
                    json!({"beat": 1, "words": format!("Question {number}?")}),
                );
                gm_answers(scene, number);
            }
        }
        let refused = [
            json!({"beat": 1, "words": "A fourth?"}),
            json!({"beat": 1, "words": " "}),
            json!({"beat": 2, "words": "In the next?"}),
            json!({"beat": 3, "words": "After it?"}),
        ]
        .map(|question| scene.asks("maren", "ask", question));
        refusals.push((stage, refused.to_vec()));
    });

    assert_eq!(refusals.len(), 7);
    let (_, first) = &refusals[0];
    assert_eq!(
        first[2]["reason"],
        "Beat 2 is not open yet. Ask in beat 1, the last to open."
    );
    for (stage, refused) in &refusals {
        for refusal in refused {
            assert_eq!(refusal["status"], "refused", "{stage:?}: {refusal}");
        }
        assert_eq!(refused, first, "{stage:?}");
    }
}

#[test]
fn a_late_question_wakes_the_gm_and_its_answer_the_player_who_asked_and_nobody_else() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    let mut tried = Vec::new();
    stages(&mut scene, |scene, stage| {
        // The GM waits while its only work is to be asked, or while a player has the
        // attempt in hand.
        if !matches!(
            stage,
            Stage::OthersOwe | Stage::Clarification | Stage::Check
        ) {
            return;
        }
        tried.push(stage);
        // Garrow has had his say, and asks; at a clarification and a check he owes the
        // answer or the roll, and his wait is for the answer to his question alone.
        for asker in ["garrow", "maren"] {
            let asks = json!({"beat": 1, "words": format!("{asker}, {stage:?}?")});
            let other = if asker == "garrow" { "maren" } else { "garrow" };
            let gm_waits = scene.request("gm", "wait", json!({}));
            assert!(
                gm_waits.try_recv().is_err(),
                "{stage:?}: the GM has no work"
            );
            // Whoever owes nothing waits: a seat with work of its own is answered at once.
            let other_waits = (scene.view(other)["pending"].is_null())
                .then(|| scene.request(other, "wait", json!({})));
            scene.view(asker);
            scene.does(asker, "ask", asks);
            let woken: Value =
                serde_json::from_str(&gm_waits.try_recv().expect("The question wakes the GM"))
                    .unwrap();
            let number = woken["view"]["questions"]["waiting"][0]["number"]
                .as_u64()
                .unwrap();
            let asker_waits = scene.request(asker, "wait", json!({}));
            assert!(
                asker_waits.try_recv().is_err(),
                "{stage:?}: {asker} waits for the answer"
            );
            gm_answers(scene, number);
            let answered: Value =
                serde_json::from_str(&asker_waits.try_recv().expect("The answer wakes them"))
                    .unwrap();
            assert_eq!(answered["status"], "woken");
            assert_eq!(answered["new"].as_array().unwrap().len(), 1);
            assert_eq!(answered["new"][0]["kind"], "answer");
            if let Some(waits) = &other_waits {
                assert!(waits.try_recv().is_err(), "{stage:?}: {other} was woken");
            }
            // Nothing is left for the GM: it waits again.
            let quiet = scene.request("gm", "wait", json!({}));
            assert!(quiet.try_recv().is_err(), "{stage:?}: the GM woke again");
        }
    });
    assert_eq!(
        tried,
        [Stage::OthersOwe, Stage::Clarification, Stage::Check]
    );
}
