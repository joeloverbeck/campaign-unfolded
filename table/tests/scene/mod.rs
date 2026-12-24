//! A table of free play in the test's own process, which answers each seat as the running
//! table does, numbers and all, and the comparison of what a seat is given: [`Watched`]
//! keeps every answer one seat gets, whole, as the table sends it. Two scenes are the same to
//! a seat when everything it was given is ([`same`]), and what others do shows it nothing
//! when nothing it is given changes ([`quietly`]).
//!
//! What is compared is never picked out field by field, so a field added to a seat's view, or
//! a number to a refusal, is compared from the day it is there. [`probes`] asks for what
//! nothing at the table waits for, by every request a seat's session can send.

#![allow(dead_code)]

use crate::support::free::{narration, opening, outcome};
use campaign_table::admission::Client;
use campaign_table::check::Dice;
use campaign_table::scene::FREE_PLAY;
use campaign_table::{Clock, Table};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};

pub const SEATS: [&str; 4] = ["gm", "garrow", "maren", "ilse"];

/// The PCs' seats and names, in the party's order.
pub const PARTY: [(&str, &str); 3] = [
    ("ilse", "Ilse Varrow"),
    ("garrow", "Garrow Teague"),
    ("maren", "Maren Esk"),
];

/// The seeds of a roll that reaches 8 and of one that does not: 6 and 2, and 4 and 1
/// (`table/tests/check.rs` works them out).
pub const SUCCEEDS: u64 = 1;
pub const FAILS: u64 = 7;

/// A table of the public scene of free play whose every seat a session holds, or every seat
/// but the one the owner plays in the window. Each PC's rolls come from seeds of its own, of
/// which Garrow's first is the `seed` it is made with.
pub struct Scene {
    pub table: Table,
    sessions: HashMap<&'static str, String>,
    window: Option<&'static str>,
}

impl Scene {
    pub fn new(store: &Path, seed: u64) -> Self {
        Self::seated(store, seed, None)
    }

    /// The same, with the owner playing `seat` in the window.
    pub fn with_window(store: &Path, seed: u64, seat: &'static str) -> Self {
        Self::seated(store, seed, Some(seat))
    }

    fn seated(store: &Path, seed: u64, window: Option<&'static str>) -> Self {
        let mut scene = Self {
            table: opened(store).with_dice(Dice::named([
                ("garrow", [seed, SUCCEEDS]),
                ("maren", [SUCCEEDS, FAILS]),
                ("ilse", [SUCCEEDS, FAILS]),
            ])),
            sessions: HashMap::new(),
            window,
        };
        for seat in SEATS {
            if window != Some(seat) {
                scene.hands_over(seat);
            }
        }
        if let Some(seat) = window {
            scene.table.sit(seat);
            let credential = scene.table.offer_window(seat).unwrap();
            scene.joins(seat, &credential);
        }
        scene
    }

    /// `seat` goes to a new controller, whose session joins.
    pub fn hands_over(&mut self, seat: &'static str) {
        let credential = self
            .table
            .hand_over_to(seat, Client::named("codex"))
            .unwrap();
        self.joins(seat, &credential);
    }

    fn joins(&mut self, seat: &'static str, credential: &str) {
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
    pub fn request(&mut self, seat: &str, op: &str, mut arguments: Value) -> Receiver<String> {
        // No key is used twice, by another table of the same store either: the table answers a
        // key it knows with what it answered first.
        static REQUESTS: AtomicUsize = AtomicUsize::new(0);
        let number = REQUESTS.fetch_add(1, Ordering::Relaxed);
        arguments["op"] = json!(op);
        arguments["identity"] = json!(self.sessions[seat]);
        if !matches!(op, "context" | "wait" | "follow" | "dossier" | "bring_back") {
            arguments["key"] = json!(format!("{op}-{number}"));
        }
        self.send(arguments)
    }

    pub fn asks(&mut self, seat: &str, op: &str, arguments: Value) -> Value {
        let answer = self.request(seat, op, arguments).try_recv();
        serde_json::from_str(&answer.expect("An answer at once")).unwrap()
    }

    /// What `seat`'s request `op` is answered, which the table must accept.
    pub fn does(&mut self, seat: &str, op: &str, arguments: Value) -> String {
        let answer = self.asks(seat, op, arguments);
        assert_eq!(answer["status"], "accepted", "{seat}'s {op}: {answer}");
        answer["text"].as_str().unwrap().to_owned()
    }

    pub fn opens(&mut self, beat: u64, words: &str) {
        self.opens_with(beat, &[narration(words)]);
    }

    /// The GM opens beat `beat` with `parts`: what it tells and who goes where, in order.
    pub fn opens_with(&mut self, beat: u64, parts: &[Value]) {
        self.does("gm", "open_beat", opening(beat, parts));
    }

    pub fn resolves(&mut self, pc: &str, words: &str) {
        self.does("gm", "resolve", outcome(1, pc, &[narration(words)]));
    }

    /// What `seat`'s session is shown.
    pub fn view(&mut self, seat: &str) -> Value {
        let context = self.asks(seat, "context", json!({}));
        assert_eq!(context["status"], "context", "{context}");
        context["view"].clone()
    }

    /// The GM answers the question that waits for it.
    pub fn gm_answers(&mut self, words: &str) {
        let gm = self.view("gm");
        let number = &gm["questions"]["waiting"][0]["number"];
        assert!(number.is_u64(), "No question waits: {gm}");
        self.does(
            "gm",
            "answer_question",
            json!({"question": number, "kind": "can_tell", "words": words}),
        );
    }
}

pub fn opened(store: &Path) -> Table {
    Table::open_scene(store, &FREE_PLAY, Clock::manual()).expect("The table opens")
}

/// A folder of the test's own, and the store in it.
pub fn store() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("free-play.sqlite");
    (dir, store)
}

/// The kinds of entry in the history of `view`, in order.
pub fn kinds(view: &Value) -> Vec<String> {
    let history = view["history"].as_array().unwrap();
    history
        .iter()
        .map(|entry| entry["kind"].as_str().unwrap().to_owned())
        .collect()
}

/// One answer a seat was given: when and to what, and the whole answer.
pub type Given = (String, Value);

/// A PC's seat whose every answer is kept.
pub struct Watched {
    pub seat: &'static str,
    /// The answer its session waits for, or its window follows for, once it does.
    held: Option<Receiver<String>>,
    pub given: Vec<Given>,
    /// How many of them came unasked: what woke its session, or told its window of a change.
    pub wakes: usize,
}

impl Watched {
    pub fn new(seat: &'static str) -> Self {
        Self {
            seat,
            held: None,
            given: Vec::new(),
            wakes: 0,
        }
    }

    /// The seat waits to be told something: its session waits, or its window follows.
    pub fn waits(&mut self, scene: &mut Scene) {
        let op = if scene.window == Some(self.seat) {
            "follow"
        } else {
            "wait"
        };
        self.held = Some(scene.request(self.seat, op, json!({})));
    }

    /// Keep what the seat was told unasked since it began to wait, as what `at` told it:
    /// whether it was told anything. A window goes on following, and may be told more at
    /// once; a session waits again when the test has it.
    pub fn is_told(&mut self, scene: &mut Scene, at: &str) -> bool {
        let before = self.wakes;
        while let Some(answer) = self.held.as_ref().and_then(|held| held.try_recv().ok()) {
            let answer: Value = serde_json::from_str(&answer).unwrap();
            self.given
                .push((format!("{}, {at}: told", self.seat), answer));
            self.wakes += 1;
            self.held = None;
            if scene.window == Some(self.seat) {
                self.waits(scene);
            }
        }
        self.wakes > before
    }

    /// The seat's request `op`, which the table must accept, with its answer kept.
    pub fn does(&mut self, scene: &mut Scene, op: &str, arguments: Value) {
        let answer = scene.asks(self.seat, op, arguments.clone());
        assert_eq!(
            answer["status"], "accepted",
            "{}'s {op}: {answer}",
            self.seat
        );
        self.given
            .push((format!("{}'s {op} {arguments}", self.seat), answer));
    }

    /// Everything the table answers the seat now: what it is shown, and each of [`probes`],
    /// while `beat` is the last beat to open.
    pub fn looks(&self, scene: &mut Scene, beat: u64) -> Vec<Given> {
        let context = scene.asks(self.seat, "context", json!({}));
        assert_eq!(context["status"], "context", "{context}");
        let owes = !context["view"]["pending"].is_null();
        let window = scene.window == Some(self.seat);
        let mut seen = vec![("context".to_owned(), context)];
        for (op, arguments) in probes(self.seat, beat, owes, window) {
            let label = format!("{op} {arguments}");
            let answer = scene.asks(self.seat, op, arguments);
            let status = if op == "dossier" {
                "dossier"
            } else {
                "refused"
            };
            assert_eq!(
                answer["status"], status,
                "{}'s {label}: {answer}",
                self.seat
            );
            seen.push((label, answer));
        }
        seen
    }

    /// Keep what the seat is told and shown `at` a point of the scene.
    pub fn notes(&mut self, scene: &mut Scene, at: &str, beat: u64) -> Vec<Given> {
        self.is_told(scene, at);
        let seen = self.looks(scene, beat);
        let label = |what: &str| format!("{}, {at}: {what}", self.seat);
        self.given.extend(
            seen.iter()
                .map(|(what, answer)| (label(what), answer.clone())),
        );
        seen
    }
}

/// Requests of the PC `seat` that nothing at the table waits for, while `beat` is the last to
/// open: each is refused, or reads the PC's dossier, and none changes anything. They hold
/// every request a seat's session or window can send but those that read the seat's view,
/// leave, or end the scene. While the seat `owes` something, the requests it could send for it
/// are left out.
pub fn probes(seat: &str, beat: u64, owes: bool, window: bool) -> Vec<(&'static str, Value)> {
    let companions: Vec<&str> = PARTY
        .iter()
        .filter(|(other, _)| *other != seat)
        .map(|(_, name)| *name)
        .collect();
    let mut probes = vec![
        // A say that is no whole one, and one to nobody at the table, in the open beat.
        ("say", json!({"beat": beat, "words": "Well?"})),
        (
            "say",
            json!({"beat": beat, "attempt": "Wait.", "pass": true}),
        ),
        (
            "say",
            json!({"beat": beat, "hidden": "Wait.", "pass": true}),
        ),
        (
            "say",
            json!({"beat": beat, "to": companions[0], "pass": true}),
        ),
        (
            "say",
            json!({"beat": beat, "words": "Well?", "to": "Nobody", "pass": true}),
        ),
        ("ask", json!({"beat": beat, "words": " "})),
    ];
    let wrong = [beat.checked_sub(1), Some(beat + 1), Some(beat + 2)];
    for number in wrong.into_iter().flatten() {
        probes.push(("say", json!({"beat": number, "pass": true})));
        probes.push((
            "say",
            json!({"beat": number, "words": "Well?", "attempt": "Wait."}),
        ));
        probes.push(("ask", json!({"beat": number, "words": "Is it lit?"})));
        probes.push((
            "answer_gm",
            json!({"beat": number, "words": "The left one."}),
        ));
        probes.push(("roll_dice", json!({"beat": number})));
        probes.push(("withdraw_attempt", json!({"beat": number})));
    }
    if !owes {
        probes.push(("say", json!({"beat": beat, "pass": true})));
        probes.push((
            "say",
            json!({"beat": beat, "words": "And?", "attempt": "Go on."}),
        ));
        for to in &companions {
            let whisper = json!({"beat": beat, "words": "Come.", "to": to, "pass": true});
            probes.push(("say", whisper));
        }
        probes.push(("answer_gm", json!({"beat": beat, "words": "The left one."})));
        probes.push(("roll_dice", json!({"beat": beat})));
        probes.push(("withdraw_attempt", json!({"beat": beat})));
    }
    // What a seat of a prepared scene asks, what the GM's seat does, and what only an agent's
    // session, or only the owner's window, does.
    let pc = companions[0];
    probes.extend([
        ("speak", json!({"heard": 0, "words": "Well?"})),
        ("confide", json!({"heard": 0, "to": pc, "words": "Well?"})),
        ("choose", json!({"decision": 1, "option": 1})),
        ("pose", json!({"decision": 1, "question": "Well?"})),
        ("outcome", json!({"decision": 1, "words": "Well."})),
        ("open_beat", opening(beat + 1, &[narration("Dawn.")])),
        ("resolve", outcome(beat, pc, &[narration("It holds.")])),
        (
            "answer_question",
            json!({"question": 1, "kind": "can_tell", "words": "Yes."}),
        ),
        (
            "ask_about_attempt",
            json!({"beat": beat, "pc": pc, "words": "Why?"}),
        ),
        (
            "call_check",
            json!({"beat": beat, "pc": pc, "difficulty": "likely", "risk": "It creaks."}),
        ),
        ("bring_back", json!({"seat": pc})),
        ("dossier", json!({})),
    ]);
    probes.push(if window {
        ("wait", json!({}))
    } else {
        ("follow", json!({}))
    });
    if !window {
        probes.push(("end_scene", json!({})));
    }
    probes
}

/// One request of another seat's: the seat, the request and its arguments.
pub type Step = (&'static str, &'static str, Value);

/// Carry out `steps`, of which none of `watched` is to be told anything: after each, each of
/// those seats is given what it was given before it, and nobody woke. `beat` is the last beat
/// to open.
pub fn quietly(scene: &mut Scene, watched: &mut [Watched], beat: u64, steps: Vec<Step>) {
    let before: Vec<Vec<Given>> = watched.iter().map(|it| it.looks(scene, beat)).collect();
    for (seat, op, arguments) in steps {
        let step = format!("{seat}'s {op} {arguments}");
        if op == "answer_question" {
            scene.gm_answers(arguments["words"].as_str().unwrap());
        } else {
            scene.does(seat, op, arguments);
        }
        for (watched, before) in watched.iter_mut().zip(&before) {
            assert!(
                !watched.is_told(scene, &step),
                "{step} told {}: {}",
                watched.seat,
                watched.given.last().unwrap().1
            );
            let now = watched.looks(scene, beat);
            alike(&format!("{}, after {step}", watched.seat), &now, before);
        }
    }
}

/// Check that the seat of `one` and `other` was given the same in both scenes, `what` says
/// which: every answer, whole, and nothing more in either.
pub fn same(what: &str, one: &Watched, other: &Watched) {
    assert_eq!(one.seat, other.seat);
    assert!(
        !one.given.is_empty(),
        "{what}: {} was given nothing",
        one.seat
    );
    alike(what, &one.given, &other.given);
    assert_eq!(one.wakes, other.wakes, "{what}: {}'s wakes", one.seat);
}

fn alike(what: &str, one: &[Given], other: &[Given]) {
    for ((at, answer), (at_other, unchanged)) in one.iter().zip(other) {
        assert_eq!(at, at_other, "{what}: not the same moment");
        assert_eq!(answer, unchanged, "{what}: {at}");
    }
    assert_eq!(one.len(), other.len(), "{what}: how many answers");
}

/// `seen` with the PC `companion` shown as having had their say: what may change in what a
/// seat is shown once its own say is had. The rest is left as it is.
pub fn once_said(seen: &[Given], companion: &str) -> Vec<Given> {
    let mut seen = seen.to_vec();
    let shown = seen[0].1["view"]["beat"]["party"]
        .as_array_mut()
        .expect("The party beside the seat");
    let card = shown
        .iter_mut()
        .find(|shown| shown["name"] == companion)
        .unwrap_or_else(|| panic!("{companion} is not shown"));
    assert_eq!(card["said"], false, "{companion} has had their say already");
    card["said"] = json!(true);
    seen
}
