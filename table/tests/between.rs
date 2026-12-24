//! What stays between one player and the GM in free play, at a table in this process that
//! answers each seat's session as the running table does, numbers and all: a question, its
//! answer, a clarification, its answer, a check, its roll, a withdrawal and a pass
//! (docs/foundation/playing.md, "Each character's perspective", and
//! docs/foundation/time-and-recovery.md, PACE-15 to PACE-20; spec #205, "Who is told").
//! Every scene here is played with each seat's session in turn, so what a seat is told is
//! what its tools would show it.

mod support;

use campaign_table::admission::Client;
use campaign_table::check::Dice;
use campaign_table::scene::FREE_PLAY;
use campaign_table::{Clock, Table};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use support::free::{narration, opening, outcome};

const SEATS: [&str; 4] = ["gm", "garrow", "maren", "ilse"];

/// The seeds of a roll that reaches 8 and of one that does not: 6 and 2, and 4 and 1
/// (`table/tests/check.rs` works them out).
const SUCCEEDS: u64 = 1;
const FAILS: u64 = 7;

/// A table of the public scene of free play whose every seat a session holds.
struct Scene {
    table: Table,
    sessions: HashMap<&'static str, String>,
    requests: usize,
}

impl Scene {
    fn new(store: &Path, seed: u64) -> Self {
        let mut scene = Self {
            table: opened(store).with_dice(Dice::named([seed])),
            sessions: HashMap::new(),
            requests: 0,
        };
        for seat in SEATS {
            scene.hands_over(seat);
        }
        scene
    }

    /// `seat` goes to a new controller, whose session joins.
    fn hands_over(&mut self, seat: &'static str) {
        let credential = self
            .table
            .hand_over_to(seat, Client::named("codex"))
            .unwrap();
        let joined = self.send(json!({"op": "join", "credential": credential}));
        let joined: Value = serde_json::from_str(&joined.try_recv().unwrap()).unwrap();
        let identity = joined["identity"].as_str().unwrap().to_owned();
        self.sessions.insert(seat, identity);
    }

    fn send(&mut self, request: Value) -> Receiver<String> {
        let (reply, answer) = channel();
        self.table.receive(&request.to_string(), reply);
        answer
    }

    /// The request `op` of `seat`'s session, with a key of its own where it takes one.
    fn request(&mut self, seat: &str, op: &str, mut arguments: Value) -> Receiver<String> {
        self.requests += 1;
        arguments["op"] = json!(op);
        arguments["identity"] = json!(self.sessions[seat]);
        if !matches!(op, "context" | "wait") {
            arguments["key"] = json!(format!("{op}-{}", self.requests));
        }
        self.send(arguments)
    }

    fn asks(&mut self, seat: &str, op: &str, arguments: Value) -> Value {
        let answer = self.request(seat, op, arguments).try_recv();
        serde_json::from_str(&answer.expect("An answer at once")).unwrap()
    }

    /// What `seat`'s request `op` is answered, which the table must accept.
    fn does(&mut self, seat: &str, op: &str, arguments: Value) -> String {
        let answer = self.asks(seat, op, arguments);
        assert_eq!(answer["status"], "accepted", "{seat}'s {op}: {answer}");
        answer["text"].as_str().unwrap().to_owned()
    }

    fn opens(&mut self, beat: u64, words: &str) {
        self.does("gm", "open_beat", opening(beat, &[narration(words)]));
    }

    fn resolves(&mut self, pc: &str, words: &str) {
        self.does("gm", "resolve", outcome(1, pc, &[narration(words)]));
    }

    /// What `seat`'s session is shown.
    fn view(&mut self, seat: &str) -> Value {
        let context = self.asks(seat, "context", json!({}));
        assert_eq!(context["status"], "context", "{context}");
        context["view"].clone()
    }
}

fn opened(store: &Path) -> Table {
    Table::open_scene(store, &FREE_PLAY, Clock::manual()).expect("The table opens")
}

/// A folder of the test's own, and the store in it.
fn store() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("free-play.sqlite");
    (dir, store)
}

/// How the scenes compared differ, all in what passes between Garrow's player and the GM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Garrow {
    /// His attempt is resolved with nothing asked of it.
    Plain,
    /// He asks two questions before his say, and one after it.
    Asks,
    /// He asks once everyone has had their say: while his attempt is in hand, once it is
    /// resolved, and while the next beat waits to open.
    AsksLate,
    /// The GM asks a clarification, which he answers.
    Clarifies,
    /// The GM calls a check, and his roll succeeds or fails.
    Rolls { succeeds: bool },
    /// He withdraws at the clarification.
    WithdrawsAtTheClarification,
    /// He withdraws at the check.
    WithdrawsAtTheCheck,
}

/// What Maren's and Ilse's seats were given through one scene.
struct Others {
    /// Every answer their sessions got, labelled, but for the number an open work is told
    /// by, which follows with #209.
    given: Vec<(String, Value)>,
    /// The kinds of entry in the GM's history: what happened.
    happened: Vec<String>,
}

/// What Maren's session gets on looking at its seat and on each request that nothing at the
/// table waits for it to make, and what Ilse's gets on looking.
fn look(scene: &mut Scene) -> Vec<Value> {
    let mut given = Vec::new();
    for seat in ["maren", "ilse"] {
        let mut context = scene.asks(seat, "context", json!({}));
        without_number(&mut context);
        given.push(context);
    }
    for (op, arguments) in [
        ("answer_gm", json!({"beat": 1, "words": "The left wheel."})),
        ("roll_dice", json!({"beat": 1})),
        ("withdraw_attempt", json!({"beat": 1})),
    ] {
        let refusal = scene.asks("maren", op, arguments);
        assert_eq!(refusal["status"], "refused", "{refusal}");
        given.push(refusal);
    }
    given
}

/// Leave the number an open work is told by out of a seat's answer.
fn without_number(answer: &mut Value) {
    if let Some(pending) = answer["view"]["pending"].as_object_mut() {
        assert!(pending.remove("revision").is_some());
    }
}

/// One beat with an attempt each from Garrow, Maren and Ilse, and the opening of the next,
/// then a table that starts again and a new controller of Maren's seat.
fn scene(garrow: Garrow) -> Others {
    let (_dir, store) = store();
    let mut scene = Scene::new(
        &store,
        if garrow == (Garrow::Rolls { succeeds: false }) {
            FAILS
        } else {
            SUCCEEDS
        },
    );
    let mut given: Vec<(String, Value)> = Vec::new();
    let note = |at: &str, seen: Vec<Value>, given: &mut Vec<(String, Value)>| {
        given.extend(seen.into_iter().map(|seen| (at.to_owned(), seen)));
    };
    let mut asked = 0;
    let mut question = |scene: &mut Scene, words: &str| {
        asked += 1;
        scene.does("garrow", "ask", json!({"beat": 1, "words": words}));
        let waits = look(scene);
        scene.does(
            "gm",
            "answer_question",
            json!({"question": asked, "kind": "can_tell", "words": "As you think."}),
        );
        assert_eq!(look(scene), waits, "The answer to {words} reached another");
        waits
    };

    scene.opens(1, "Rain drums on the yard.");
    let opened = look(&mut scene);
    if garrow == Garrow::Asks {
        assert_eq!(question(&mut scene, "Is the bar new?"), opened);
        assert_eq!(question(&mut scene, "Is the hinge?"), opened);
    }
    note("The beat opens", opened, &mut given);
    let attempts = |attempt: &str| json!({"beat": 1, "attempt": attempt});
    scene.does("garrow", "say", attempts("Shoulder the barred door."));
    let said = look(&mut scene);
    if garrow == Garrow::Asks {
        assert_eq!(question(&mut scene, "Did it give?"), said);
    }
    note("Garrow's say", said, &mut given);
    let answer = scene.does("maren", "say", attempts("Free the wheel."));
    note("Maren's say", vec![json!(answer)], &mut given);
    scene.does("ilse", "say", attempts("Climb the mill wheel."));
    let ilse_waits = scene.request("ilse", "wait", json!({}));
    let maren_waits = scene.request("maren", "wait", json!({}));

    // What passes between Garrow's player and the GM shows nothing to the others at any
    // step: they are given what they were given before it.
    let before = look(&mut scene);
    let on_garrow = |more: Value| {
        let mut arguments = json!({"beat": 1, "pc": "Garrow Teague"});
        for (name, value) in more.as_object().unwrap() {
            arguments[name] = value.clone();
        }
        arguments
    };
    let clarification = on_garrow(json!({"words": "To break it, or to test it?"}));
    let check = on_garrow(json!({"difficulty": "uncertain", "risk": "The bar cracks."}));
    let steps: Vec<(&str, &str, Value)> = match garrow {
        Garrow::Plain | Garrow::Asks | Garrow::AsksLate => vec![],
        Garrow::Clarifies => vec![
            ("gm", "ask_about_attempt", clarification),
            (
                "garrow",
                "answer_gm",
                json!({"beat": 1, "words": "To break it."}),
            ),
        ],
        Garrow::Rolls { .. } => vec![
            ("gm", "call_check", check),
            ("garrow", "roll_dice", json!({"beat": 1})),
        ],
        Garrow::WithdrawsAtTheClarification => vec![
            ("gm", "ask_about_attempt", clarification),
            ("garrow", "withdraw_attempt", json!({"beat": 1})),
        ],
        Garrow::WithdrawsAtTheCheck => vec![
            ("gm", "call_check", check),
            ("garrow", "withdraw_attempt", json!({"beat": 1})),
        ],
    };
    for (seat, op, arguments) in steps {
        scene.does(seat, op, arguments);
        assert_eq!(look(&mut scene), before, "{garrow:?}: {op} showed another");
        for (whose, wait) in [("Maren", &maren_waits), ("Ilse", &ilse_waits)] {
            assert!(wait.try_recv().is_err(), "{garrow:?}: {op} woke {whose}");
        }
    }
    if garrow == Garrow::AsksLate {
        assert_eq!(question(&mut scene, "Does the bar give?"), before);
        for (whose, wait) in [("Maren", &maren_waits), ("Ilse", &ilse_waits)] {
            assert!(wait.try_recv().is_err(), "A late question woke {whose}");
        }
    }
    note("Garrow's attempt in hand", before, &mut given);

    if !matches!(
        garrow,
        Garrow::WithdrawsAtTheClarification | Garrow::WithdrawsAtTheCheck
    ) {
        scene.resolves("Garrow Teague", "The door holds.");
    }
    let resolved = look(&mut scene);
    if garrow == Garrow::AsksLate {
        assert_eq!(question(&mut scene, "Is it cracked?"), resolved);
    }
    note("After Garrow's attempt", resolved, &mut given);
    scene.resolves("Maren Esk", "The wheel lifts.");
    note("After Maren's attempt", look(&mut scene), &mut given);
    scene.resolves("Ilse Varrow", "The paddles are slick.");
    let next_waits = look(&mut scene);
    if garrow == Garrow::AsksLate {
        assert_eq!(question(&mut scene, "Who is up there?"), next_waits);
    }
    note("The next beat waits", next_waits, &mut given);
    scene.opens(2, "The shutter bangs.");
    note("The next beat opens", look(&mut scene), &mut given);
    for (whose, wait) in [("Maren", maren_waits), ("Ilse", ilse_waits)] {
        let woken = wait.try_recv().expect("The next beat wakes each player");
        let mut woken: Value = serde_json::from_str(&woken).unwrap();
        without_number(&mut woken);
        given.push((format!("What woke {whose}"), woken));
    }
    let gm = scene.view("gm");
    let happened = kinds(&gm);

    drop(scene);
    let mut scene = Scene::new(&store, SUCCEEDS);
    note(
        "New controllers at a table that started again",
        look(&mut scene),
        &mut given,
    );
    Others { given, happened }
}

/// The kinds of entry in the history of `view`, in order.
fn kinds(view: &Value) -> Vec<String> {
    let history = view["history"].as_array().unwrap();
    history
        .iter()
        .map(|entry| entry["kind"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn two_scenes_that_differ_only_in_what_passes_between_one_player_and_the_gm_are_the_same_to_every_other_player()
 {
    let plain = scene(Garrow::Plain);
    assert_eq!(plain.given.len(), 7 * 5 + 1 + 2 + 5);
    for (garrow, kind, times) in [
        (Garrow::Asks, "question", 3),
        (Garrow::AsksLate, "question", 3),
        (Garrow::Clarifies, "clarified", 1),
        (Garrow::Rolls { succeeds: true }, "roll", 1),
        (Garrow::Rolls { succeeds: false }, "roll", 1),
    ] {
        let differs = scene(garrow);
        assert_eq!(count(&differs, kind), times, "{garrow:?} did not happen");
        assert_eq!(count(&plain, kind), 0);
        same(garrow, &differs, &plain);
    }
    // An attempt withdrawn has no outcome, so its scene is another than the plain one. It is
    // the same whatever the GM had asked, and until the GM tells what follows the next
    // attempt, the same as one that waits.
    let at_the_clarification = scene(Garrow::WithdrawsAtTheClarification);
    let at_the_check = scene(Garrow::WithdrawsAtTheCheck);
    for withdrawn in [&at_the_clarification, &at_the_check] {
        assert_eq!(count(withdrawn, "withdrawal"), 1);
        let after = |at: &str| -> Vec<&Value> {
            let given = withdrawn.given.iter();
            given
                .filter(|(when, _)| when == at)
                .map(|(_, seen)| seen)
                .collect()
        };
        assert_eq!(
            after("After Garrow's attempt"),
            after("Garrow's attempt in hand")
        );
    }
    same(
        Garrow::WithdrawsAtTheCheck,
        &at_the_check,
        &at_the_clarification,
    );
}

fn count(others: &Others, kind: &str) -> usize {
    others.happened.iter().filter(|it| *it == kind).count()
}

/// Check that the other players were given the same in the scene `garrow` as in `other`.
fn same(garrow: Garrow, scene: &Others, other: &Others) {
    assert_eq!(scene.given.len(), other.given.len());
    for ((at, seen), (_, unchanged)) in scene.given.iter().zip(&other.given) {
        assert_eq!(seen, unchanged, "{garrow:?}: {at}");
    }
}

/// The history of `view` as the test writes it: who, what kind, to whom, and the words.
fn told(view: &Value) -> Vec<String> {
    let text = |value: &Value| value.as_str().unwrap_or("-").to_owned();
    let history = view["history"].as_array().unwrap();
    history
        .iter()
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
fn the_beat_shows_a_player_the_state_of_their_own_attempt_and_only_the_declaration_of_another_s() {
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

    let declared =
        json!({"by": "Garrow Teague", "attempt": "Shoulder the door.", "resolved": false});
    let whole = json!({"by": "Garrow Teague", "attempt": "Shoulder the door.",
        "resolved": false, "withdrawn": true,
        "clarification": {"asked": "Break it?", "answer": "Yes."},
        "check": {"difficulty": "likely", "needs": 6, "risk": "It cracks."}});
    for (seat, shown) in [
        ("gm", &whole),
        ("garrow", &whole),
        ("maren", &declared),
        ("ilse", &declared),
    ] {
        let view = scene.view(seat);
        assert_eq!(view["beat"]["attempts"][0], *shown, "{seat}");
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
