//! The owner's window at the running table, as the table's socket sees it: the owner types
//! `/window` at the console, and a client joins with the credential it offered and plays
//! the owner's own seat. It is no handover: no controller epoch begins, nothing another seat
//! receives changes, and while the window holds the seat the console does not play it. The
//! window follows every entry its seat sees, which no agent seat may do. A hand-over of the
//! seat, or `/sit` at the console, ends the window's hold, and the window is told so.

mod support;

use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use support::free::{ENDED, SEATED, Wakes, after, at, number_in, stands_in, until_sessions_wait};
use support::free::{ITS_ANSWER, acts, woke_for, work};
use support::holds;
use support::play::Agent;
use support::window::{self, Window};

/// What the stand-in seat `name` does with what it reads of its seat: the GM opens each
/// beat with narration and resolves each attempt; Garrow attempts something in every beat,
/// and Maren passes. Whether it did anything.
fn plays(name: &'static str) -> impl FnMut(&mut Agent, &str) -> bool + Send + 'static {
    move |agent, seen| {
        let Some(work) = work(seen) else {
            return false;
        };
        if let Some(beat) = work.strip_prefix("Open beat ") {
            let beat = number_in(beat);
            let narration = format!("Beat {beat}: the rain does not let up.");
            let parts = json!([{"words": narration}]);
            acts(agent, "open_beat", json!({"beat": beat, "parts": parts}));
        } else if let Some(resolve) = work.strip_prefix("Resolve ") {
            let pc = &resolve[..at(resolve, "'s attempt in beat ")];
            let beat = number_in(after(resolve, "'s attempt in beat "));
            let parts = json!([{"words": format!("{pc}'s attempt goes as hoped.")}]);
            let resolved = json!({"beat": beat, "pc": pc, "parts": parts});
            acts(agent, "narrate_outcome", resolved);
        } else if let Some(beat) = work.strip_prefix("Your say in beat ") {
            let beat = number_in(beat);
            let say = if name == "Garrow" {
                json!({"beat": beat, "attempt": "Try the barred door again."})
            } else {
                json!({"beat": beat, "pass": true})
            };
            acts(agent, "say", say);
        } else {
            return false;
        }
        true
    }
}

/// The beat whose say the seat seen as `view` owes, if it owes one.
fn say_owed(view: &Value) -> Option<u64> {
    let question = view["pending"]["question"].as_str()?;
    question.strip_prefix("Your say in beat ").map(number_in)
}

fn entries(answer: &Value, field: &str) -> Vec<Value> {
    answer[field]
        .as_array()
        .unwrap_or_else(|| panic!("No {field} in {answer}"))
        .clone()
}

#[test]
fn the_window_is_told_each_entry_once_while_stand_ins_answer_every_wake_and_all_fall_quiet_while_ilse_holds_her_say()
 {
    let data = tempfile::tempdir().unwrap();
    let mut owner = window::launch(data.path(), SEATED);
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    owner.sees("Nothing needs your response now.");
    let file = window::opens(&mut owner, data.path());
    let window = Window::joins(&file);
    owner.sees("You play Ilse Varrow in the window now.");
    let wakes = Wakes::default();
    let garrow = stands_in(&garrow, "Garrow", &wakes, plays("Garrow"));
    let maren = stands_in(&maren, "Maren", &wakes, plays("Maren"));
    until_sessions_wait(&mut owner, 2);
    let gm = stands_in(&gm, "GM", &wakes, plays("GM"));

    // The window reads its seat once, then follows the table, and has Ilse's say in each of
    // the first three beats as it is owed.
    let read = window.context();
    let mut told = entries(&read["view"], "history");
    let mut view = read["view"].clone();
    let never = Arc::new(AtomicBool::new(false));
    let mut follows = 0;
    loop {
        match say_owed(&view) {
            // In beat 4 the window follows until every other PC has had their say.
            Some(4) if view["beat"]["owed"] == json!(["Ilse Varrow"]) => break,
            Some(4) => {}
            Some(beat) => {
                let say = json!({"op": "say", "key": format!("window-say-{beat}"), "beat": beat,
                    "attempt": "Look for another way up."});
                let said = window.asks(say);
                assert_eq!(said["status"], "accepted", "{said}");
            }
            None => {}
        }
        let woken = window.follows(&never).join().unwrap().unwrap();
        assert_eq!(woken["status"], "woken", "{woken}");
        assert_ne!(
            woken["view"], view,
            "A follow answered with nothing changed"
        );
        told.extend(entries(&woken, "new"));
        view = woken["view"].clone();
        follows += 1;
        assert!(follows < 200, "The window was told of changes without end");
    }

    // Ilse holds her say in beat 4: every other seat has had its say and waits, and so does
    // the window's follow, which has been told everything so far.
    until_sessions_wait(&mut owner, 3);
    let holding = wakes.lock().unwrap().len();
    let stop = Arc::new(AtomicBool::new(false));
    let held = window.follows(&stop);
    std::thread::sleep(Duration::from_millis(500));
    until_sessions_wait(&mut owner, 3);
    let quiet = wakes.lock().unwrap().len();
    let followed_on = held.is_finished();
    // The owner stops the scene from the console while the window plays Ilse.
    owner.types("/stop");
    owner.sees("The party stops here.");
    let ended = held
        .join()
        .unwrap()
        .expect("The end answers the window's follow");
    told.extend(entries(&ended, "new"));
    for seat in [garrow, maren, gm] {
        seat.join().expect("Each seat played to the end");
    }
    stop.store(true, Ordering::SeqCst);
    let last = window.context();
    owner.leaves();

    assert_eq!(
        quiet, holding,
        "Nothing woke a seat while Ilse held her say"
    );
    assert!(
        !followed_on,
        "Nothing answered the window while Ilse held her say"
    );
    assert_eq!(ended["view"]["ended"], true, "{ended}");
    assert_eq!(
        told,
        entries(&last["view"], "history"),
        "The window was told every entry of Ilse's seat, each once and in order"
    );
    for pc in ["Garrow", "Maren"] {
        assert_eq!(
            woke_for(&wakes, pc),
            [
                "Your say in beat 1",
                "Your say in beat 2",
                "Your say in beat 3",
                "Your say in beat 4",
                ENDED,
            ],
            "{pc} was woken only when a beat opened and when the scene ended, as without a window"
        );
    }
    let gm_woke = woke_for(&wakes, "GM");
    assert_eq!(gm_woke.len(), 4, "{gm_woke:?}");
    assert!(
        gm_woke[..3].iter().all(|work| work.starts_with("Resolve ")),
        "The GM was woken by each beat's last say: {gm_woke:?}"
    );
    assert_eq!(gm_woke[3], ENDED, "{gm_woke:?}");
}

/// What the stand-in seat `name` does with what it reads of its seat, `seen`, when the PCs
/// wait in the other orders a seat may: in each beat Garrow asks the GM alone before his say
/// and waits while his question waits, then attempts something; Maren waits once before
/// her say, then passes. The GM takes a moment over each question, so that its asker is
/// waiting when the answer comes, then answers it; it opens each beat and resolves each
/// attempt. Whether it did anything.
fn waits_in_each_order(
    name: &'static str,
) -> impl FnMut(&mut Agent, &str) -> bool + Send + 'static {
    // The last beat in which Maren waited before her say.
    let mut waited_before = 0;
    move |agent, seen| {
        match work(seen) {
            Some(work) if work.starts_with("Answer question ") => {
                std::thread::sleep(Duration::from_millis(200));
                let question = number_in(&work["Answer question ".len()..]);
                let answer = json!({"question": question, "kind": "can_tell", "words": "Nothing more than you see."});
                acts(agent, "answer_question", answer);
            }
            Some(work) if work.starts_with("Open beat ") => {
                let beat = number_in(&work["Open beat ".len()..]);
                let parts = json!([{"words": format!("Beat {beat}: the rain does not let up.")}]);
                acts(agent, "open_beat", json!({"beat": beat, "parts": parts}));
            }
            Some(work) if work.starts_with("Resolve ") => {
                let pc = &work["Resolve ".len()..at(work, "'s attempt in beat ")];
                let beat = number_in(after(work, "'s attempt in beat "));
                let parts = json!([{"words": format!("{pc}'s attempt goes as hoped.")}]);
                let resolved = json!({"beat": beat, "pc": pc, "parts": parts});
                acts(agent, "narrate_outcome", resolved);
            }
            Some(work) if work.starts_with("Your say in beat ") => {
                let beat = number_in(&work["Your say in beat ".len()..]);
                if name == "Garrow" && seen.contains(": 0 of 3.") {
                    let question = json!({"beat": beat, "words": "Is anyone watching the yard?", "alone": true});
                    acts(agent, "ask_gm", question);
                } else if name == "Garrow" && seen.contains("Your question ") {
                    // His question waits for the GM's answer: he waits for the answer.
                    return false;
                } else if name == "Garrow" {
                    let say = json!({"beat": beat, "attempt": "Try the barred door again."});
                    acts(agent, "say", say);
                } else if waited_before < beat {
                    // Maren waits before her say.
                    waited_before = beat;
                    return false;
                } else {
                    acts(agent, "say", json!({"beat": beat, "pass": true}));
                }
            }
            _ => return false,
        }
        true
    }
}

/// Whether Ilse's own question waits for the GM's answer in the view `view`.
fn own_question_waits(view: &Value) -> bool {
    view["questions"]["waiting"]
        .as_array()
        .is_some_and(|waiting| waiting.iter().any(|asked| asked["by"] == "Ilse Varrow"))
}

#[test]
fn stand_ins_and_the_window_that_wait_before_their_say_and_while_their_question_waits_are_woken_once_by_what_is_theirs_and_fall_quiet()
 {
    let data = tempfile::tempdir().unwrap();
    let mut owner = window::launch(data.path(), SEATED);
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    owner.sees("Nothing needs your response now.");
    let file = window::opens(&mut owner, data.path());
    let window = Window::joins(&file);
    owner.sees("You play Ilse Varrow in the window now.");
    let wakes = Wakes::default();
    let garrow = stands_in(&garrow, "Garrow", &wakes, waits_in_each_order("Garrow"));
    let maren = stands_in(&maren, "Maren", &wakes, waits_in_each_order("Maren"));
    until_sessions_wait(&mut owner, 2);
    let gm = stands_in(&gm, "GM", &wakes, waits_in_each_order("GM"));

    // In each beat the window asks the GM before Ilse's say and follows while her question
    // waits; once it is answered, it has her say, in the first three beats.
    let read = window.context();
    let mut told = entries(&read["view"], "history");
    let mut view = read["view"].clone();
    let never = Arc::new(AtomicBool::new(false));
    let (mut follows, mut while_asking) = (0, 0);
    loop {
        let asked = view["questions"]["asked"].as_u64();
        match say_owed(&view) {
            Some(beat) if asked == Some(0) => {
                let ask = json!({"op": "ask", "key": format!("window-ask-{beat}"), "beat": beat,
                    "words": "Is the loft door barred?", "alone": false});
                let asked = window.asks(ask);
                assert_eq!(asked["status"], "accepted", "{asked}");
            }
            Some(_) if own_question_waits(&view) => while_asking += 1,
            // In beat 4 she holds her say once every other PC has had theirs.
            Some(4) if view["beat"]["owed"] == json!(["Ilse Varrow"]) => break,
            Some(4) => {}
            Some(beat) => {
                let say = json!({"op": "say", "key": format!("window-say-{beat}"), "beat": beat,
                    "attempt": "Look for another way up."});
                let said = window.asks(say);
                assert_eq!(said["status"], "accepted", "{said}");
            }
            None => {}
        }
        let woken = window.follows(&never).join().unwrap().unwrap();
        assert_eq!(woken["status"], "woken", "{woken}");
        assert_ne!(
            woken["view"], view,
            "A follow answered with nothing changed"
        );
        told.extend(entries(&woken, "new"));
        view = woken["view"].clone();
        follows += 1;
        assert!(follows < 200, "The window was told of changes without end");
    }

    // Ilse holds her say in beat 4: every other seat has had its say and waits, and so does
    // the window's follow.
    until_sessions_wait(&mut owner, 3);
    let holding = wakes.lock().unwrap().len();
    let stop = Arc::new(AtomicBool::new(false));
    let held = window.follows(&stop);
    std::thread::sleep(Duration::from_millis(500));
    until_sessions_wait(&mut owner, 3);
    let quiet = wakes.lock().unwrap().len();
    let followed_on = held.is_finished();
    owner.types("/stop");
    owner.sees("The party stops here.");
    let ended = held
        .join()
        .unwrap()
        .expect("The end answers the window's follow");
    told.extend(entries(&ended, "new"));
    for seat in [garrow, maren, gm] {
        seat.join().expect("Each seat played to the end");
    }
    stop.store(true, Ordering::SeqCst);
    let last = window.context();
    owner.leaves();

    assert_eq!(
        quiet, holding,
        "Nothing woke a seat while Ilse held her say"
    );
    assert!(
        !followed_on,
        "Nothing answered the window while Ilse held her say"
    );
    assert!(
        while_asking >= 4,
        "The window followed while its own question waited in each beat: {while_asking}"
    );
    assert_eq!(
        told,
        entries(&last["view"], "history"),
        "The window was told every entry of Ilse's seat, each once and in order"
    );
    // Garrow is woken by each beat opening, the answer to his own question and the end
    // alone, never at once while his question waited.
    let woke = woke_for(&wakes, "Garrow");
    let work: Vec<&String> = woke.iter().filter(|wake| *wake != ITS_ANSWER).collect();
    let says = [
        "Your say in beat 1",
        "Your say in beat 2",
        "Your say in beat 3",
        "Your say in beat 4",
    ];
    assert_eq!(work, [&says[..], &[ENDED]].concat(), "{woke:?}");
    assert_eq!(
        woke.iter().filter(|wake| *wake == ITS_ANSWER).count(),
        4,
        "Garrow was woken once by each answer: {woke:?}"
    );
    // Maren is woken by each beat opening, then answered at once with the say she owes when
    // she waits before it, and by the end.
    let twice: Vec<&str> = says.iter().flat_map(|say| [*say, *say]).collect();
    assert_eq!(
        woke_for(&wakes, "Maren"),
        [&twice[..], &[ENDED]].concat(),
        "Maren was answered once in each beat for the say she owed"
    );
    let gm_woke = woke_for(&wakes, "GM");
    assert_eq!(
        gm_woke.last().map(String::as_str),
        Some(ENDED),
        "{gm_woke:?}"
    );
    for work in &gm_woke[..gm_woke.len() - 1] {
        assert!(
            work.starts_with("Answer question ") || work.starts_with("Resolve "),
            "The GM was woken by a question or a beat's last say alone: {gm_woke:?}"
        );
    }
}

/// The public scene of free play with the owner as Ilse, the stand-in window program as the
/// one the console opens, and the GM, Garrow and Maren handed to scripted clients: the owner,
/// the GM, Garrow and Maren, once the GM has opened beat 1.
fn seated(data: &std::path::Path) -> (support::play::Owner, Agent, Agent, Agent) {
    let mut owner = window::launch(data, SEATED);
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    owner.sees("Nothing needs your response now.");
    let mut gm = Agent::launch(&gm);
    support::free::opens(&mut gm, 1, support::free::MILL);
    owner.sees("Needs your response: Your say in beat 1");
    (owner, gm, Agent::launch(&garrow), Agent::launch(&maren))
}

/// The files in the table's private data folder: a controller epoch writes a launch file.
fn kept(data: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(data.join("campaign-unfolded"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with("free-play.window") && !name.ends_with(".jsonl"))
        .collect();
    names.sort();
    names
}

/// The lines of the owner's diagnostics of who plays each seat, but Ilse's.
fn others(seats: &str) -> Vec<String> {
    seats
        .lines()
        .filter(|line| line.starts_with("  ") && !line.contains("Ilse Varrow:"))
        .map(|line| line.split(", silent for").next().unwrap_or(line).to_owned())
        .collect()
}

#[test]
fn opening_and_closing_the_window_changes_nothing_at_the_table_and_the_console_plays_the_seat_again()
 {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, gm, mut garrow, mut maren) = seated(data.path());
    let contexts = |garrow: &mut Agent, maren: &mut Agent| {
        [garrow, maren].map(|agent| acts(agent, "get_context", json!({})))
    };
    let before = contexts(&mut garrow, &mut maren);
    let files_before = kept(data.path());
    let gm_waits = support::free::waits(gm);
    until_sessions_wait(&mut owner, 1);
    let seats_before = owner.seats();

    let file = window::opens(&mut owner, data.path());
    let window = Window::joins(&file);
    owner.sees("You play Ilse Varrow in the window now.");
    let seats_at_the_window = owner.seats();
    owner.types("/attempt Look for another way up.");
    let refused_at_the_console = owner.sees("> ");
    let read = window.context();
    let files_at_the_window = kept(data.path());
    window.closes();
    owner.sees("The window no longer plays Ilse Varrow: you play Ilse Varrow here again.");
    let seats_after = owner.seats();
    let after = contexts(&mut garrow, &mut maren);
    let gm_woken = gm_waits.is_finished();
    owner.types("/attempt Look for another way up.");
    owner.sees("Said in beat 1.");
    acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    acts(&mut maren, "say", json!({"beat": 1, "pass": true}));
    let (_gm, woke) = gm_waits.join().unwrap();
    let ilse = woke.find("Ilse Varrow attempts: Look for another way up.");
    owner.leaves();

    assert!(
        seats_at_the_window.contains("  Ilse Varrow: you, in the window\n"),
        "{seats_at_the_window}"
    );
    assert!(
        seats_after.contains("  Ilse Varrow: you, at this console\n"),
        "{seats_after}"
    );
    assert_eq!(others(&seats_at_the_window), others(&seats_before));
    assert_eq!(others(&seats_after), others(&seats_before));
    assert!(!others(&seats_before).is_empty(), "{seats_before}");
    assert!(
        refused_at_the_console.contains(
            "You play Ilse Varrow in the window now. Close the window to play here, or /sit \
             SEAT to play here at once."
        ),
        "{refused_at_the_console}"
    );
    assert_eq!(read["view"]["pc"], "Ilse Varrow", "{read}");
    assert_eq!(
        files_at_the_window, files_before,
        "Holding the seat at the window began no controller epoch"
    );
    assert!(
        files_before.iter().any(|name| name.ends_with(".seat")),
        "Each handed-over seat's epoch has its launch file: {files_before:?}"
    );
    assert!(!gm_woken, "Opening and closing the window woke no seat");
    assert!(
        ilse.is_some(),
        "The say Ilse had at the console reached the GM: {woke}"
    );
    assert_eq!(
        after, before,
        "Garrow's and Maren's contexts, compared whole, are as they were before the window"
    );
}

#[test]
fn a_hand_over_or_a_sit_ends_the_windows_hold_and_the_window_is_told_so_in_plain_words() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, _gm, _garrow, _maren) = seated(data.path());
    let never = Arc::new(AtomicBool::new(false));

    let file = window::opens(&mut owner, data.path());
    let window = Window::joins(&file);
    owner.sees("You play Ilse Varrow in the window now.");
    window.context();
    let held = window.follows(&never);
    owner.types("/hand-over ilse");
    owner.sees("Ilse Varrow's seat is handed over");
    let handed = held.join().unwrap().unwrap();
    let asked_after_hand_over = window.asks(json!({"op": "context"}));
    let said_after_hand_over = window.asks(
        json!({"op": "say", "key": "after", "beat": 1, "attempt": "Look for another way up."}),
    );

    owner.types("/take-back ilse");
    owner.sees("You now play Ilse Varrow at this console.");
    let file = window::opens(&mut owner, data.path());
    let second = Window::joins(&file);
    owner.sees("You play Ilse Varrow in the window now.");
    second.context();
    let held = second.follows(&never);
    owner.types("/sit ilse");
    owner.sees("You now play Ilse Varrow at this console.");
    let sat = held.join().unwrap().unwrap();
    let said_after_sit = second.asks(
        json!({"op": "say", "key": "after", "beat": 1, "attempt": "Look for another way up."}),
    );
    owner.types("/attempt Look for another way up.");
    owner.sees("Said in beat 1.");
    owner.leaves();

    let handed_over = "Ilse Varrow's seat was handed over: this window no longer plays it.";
    for answer in [&handed, &asked_after_hand_over, &said_after_hand_over] {
        assert_eq!(answer["status"], "refused", "{answer}");
        assert_eq!(answer["reason"], handed_over, "{answer}");
    }
    let sat_down = "You sat at the console: this window no longer plays Ilse Varrow.";
    for answer in [&sat, &said_after_sit] {
        assert_eq!(answer["status"], "refused", "{answer}");
        assert_eq!(answer["reason"], sat_down, "{answer}");
    }
}

#[test]
fn the_credential_of_a_window_that_was_replaced_or_closed_joins_nothing() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, _gm, _garrow, _maren) = seated(data.path());

    // The first window has not joined when a second is opened in its place.
    let replaced = window::launched_with(&window::opens(&mut owner, data.path()));
    let file = window::opens(&mut owner, data.path());
    let closed = window::launched_with(&file);
    let nothing = window::holds_no_seat();
    assert_eq!(window::presents(&replaced), nothing, "Replaced");
    let window = Window::joins(&file);
    owner.sees("You play Ilse Varrow in the window now.");
    assert_eq!(window::presents(&replaced), nothing, "Replaced and held");
    window.closes();
    assert_eq!(window::presents(&closed), nothing, "Closed");
    owner.sees("The window no longer plays Ilse Varrow: you play Ilse Varrow here again.");
    owner.leaves();
}

#[test]
fn only_the_window_follows_every_entry_and_the_window_does_not_wait_as_an_agent_seat_does() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = window::launch(data.path(), SEATED);
    let garrow = owner.seat_file("Garrow Teague");
    owner.sees("Nothing needs your response now.");
    let launch: Value = serde_json::from_str(&std::fs::read_to_string(&garrow).unwrap()).unwrap();
    let socket = std::path::PathBuf::from(launch["socket"].as_str().unwrap());
    let never = AtomicBool::new(false);
    let joined = window::ask(
        &socket,
        &json!({"op": "join", "credential": launch["credential"], "session": null}),
        &never,
    )
    .unwrap();
    let session = joined["identity"].as_str().unwrap();
    let followed = window::ask(
        &socket,
        &json!({"op": "follow", "identity": session}),
        &never,
    )
    .unwrap();

    let file = window::opens(&mut owner, data.path());
    let window = Window::joins(&file);
    let waited = window.asks(json!({"op": "wait"}));
    owner.leaves();

    assert_eq!(followed["status"], "refused", "{followed}");
    // An agent seat is told in neutral seat terms (UI-06): no owner, window or human.
    let reason = followed["reason"].as_str().unwrap();
    assert_eq!(
        reason,
        "A seat waits for the table; it does not follow every entry."
    );
    for word in ["owner", "window", "human", "console"] {
        assert!(!holds(reason, word), "{word:?} in {reason:?}");
    }
    assert_eq!(waited["status"], "refused", "{waited}");
    assert_eq!(
        waited["reason"],
        "The window follows every entry; it does not wait."
    );
}

/// The words a session may not be told: who or what controls a seat.
const CONTROL_WORDS: [&str; 10] = [
    "owner",
    "window",
    "human",
    "console",
    "person",
    "claude",
    "codex",
    "agent",
    "session",
    "controller",
];

/// A session's request to end the scene was refused in words that name no controller.
fn refused_in_seat_terms(refused: &Value) {
    assert_eq!(refused["status"], "refused", "{refused}");
    let reason = refused["reason"].as_str().unwrap();
    assert_eq!(reason, "The table takes that request from no seat.");
    for word in CONTROL_WORDS {
        assert!(!holds(reason, word), "{word:?} in {reason:?}");
    }
}

#[test]
fn the_window_alone_ends_the_scene_and_every_waiting_seat_is_told_as_with_the_console_s_stop() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = window::launch(data.path(), SEATED);
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    owner.sees("Nothing needs your response now.");
    // Garrow's session joins the table's socket itself, as any session can, and sends the
    // window's request to end the scene, before the window opens and after.
    let launch: Value = serde_json::from_str(&std::fs::read_to_string(&garrow).unwrap()).unwrap();
    let socket = std::path::PathBuf::from(launch["socket"].as_str().unwrap());
    let never = AtomicBool::new(false);
    let joined = window::ask(
        &socket,
        &json!({"op": "join", "credential": launch["credential"], "session": null}),
        &never,
    )
    .unwrap();
    let session = joined["identity"].as_str().unwrap().to_owned();
    let as_a_session = |request: Value| {
        let mut request = request;
        request["identity"] = json!(session);
        window::ask(&socket, &request, &never).unwrap()
    };
    let refused_before = as_a_session(json!({"op": "end_scene", "key": "end"}));
    refused_in_seat_terms(&refused_before);
    let (mut gm, mut maren) = (Agent::launch(&gm), Agent::launch(&maren));
    support::free::opens(&mut gm, 1, support::free::MILL);
    owner.sees("Needs your response: Your say in beat 1");
    let garrow_read = as_a_session(json!({"op": "context"}));
    acts(&mut maren, "say", json!({"beat": 1, "pass": true}));
    // The GM and Maren wait for the table, with nothing of their own to do.
    let gm_waits = support::free::waits(gm);
    let maren_waits = support::free::waits(maren);
    until_sessions_wait(&mut owner, 2);
    let quiet = owner.seats();

    let file = window::opens(&mut owner, data.path());
    let window = Window::joins(&file);
    owner.sees("You play Ilse Varrow in the window now.");
    let ended = window.asks(json!({"op": "end_scene", "key": "end"}));
    assert_eq!(ended["status"], "accepted", "{ended}");
    let again = window.asks(json!({"op": "end_scene", "key": "end"}));
    let later = window.asks(json!({"op": "end_scene", "key": "later"}));
    let started = std::time::Instant::now();
    while !(gm_waits.is_finished() && maren_waits.is_finished()) {
        assert!(
            started.elapsed() < support::play::PATIENCE,
            "The waiting seats were never told: {ended}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let (_gm, gm_told) = gm_waits.join().unwrap();
    let (_maren, maren_told) = maren_waits.join().unwrap();
    let refused_after = as_a_session(json!({"op": "end_scene", "key": "after"}));
    let recorded = owner.seats();
    owner.leaves();

    refused_in_seat_terms(&refused_after);
    assert_eq!(
        garrow_read["view"]["ended"], false,
        "A session's request ended nothing: {garrow_read}"
    );
    assert!(
        !quiet.contains("The scene has ended."),
        "The scene was open before the window ended it:\n{quiet}"
    );
    assert_eq!(
        again, ended,
        "The same request is answered once, the same way"
    );
    assert_eq!(later["status"], "refused", "{later}");
    assert_eq!(
        later["reason"],
        "The scene has ended. There is nothing more to wait for."
    );
    for (seat, told) in [("The GM", &gm_told), ("Maren", &maren_told)] {
        assert!(
            told.contains(support::free::ENDED),
            "{seat}'s wait was told the scene has ended: {told}"
        );
    }
    assert!(
        recorded.contains("\n  The scene has ended.\n"),
        "The table records the end:\n{recorded}"
    );
    // The table opened again holds the party's stop, as the console's `/stop` records it.
    let report = support::free::reports(data.path(), "--beats");
    assert!(
        report.contains("    Maren Esk passes.\n    The party stops here.\n"),
        "{report}"
    );
}

#[test]
fn a_window_that_goes_without_leaving_while_it_follows_has_closed_and_the_console_plays_again() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, _gm, _garrow, _maren) = seated(data.path());
    let file = window::opens(&mut owner, data.path());
    let window = Window::joins(&file);
    owner.sees("You play Ilse Varrow in the window now.");
    window.context();
    let stop = Arc::new(AtomicBool::new(false));
    let held = window.follows(&stop);
    std::thread::sleep(Duration::from_millis(200));
    // The window ends with its follow held, as a window killed mid-wait does.
    stop.store(true, Ordering::SeqCst);
    assert!(held.join().unwrap().is_none());
    owner.sees("The window no longer plays Ilse Varrow: you play Ilse Varrow here again.");
    let asked = window.asks(json!({"op": "context"}));
    owner.types("/attempt Look for another way up.");
    owner.sees("Said in beat 1.");
    owner.leaves();

    assert_eq!(asked["status"], "refused", "{asked}");
    assert_eq!(asked["reason"], "This window has closed.", "{asked}");
}

/// The window's tests start the table's programs from beside the window's, which
/// `cargo test -p campaign-window` does not rebuild. A program built before one of its own
/// sources changed or went away, by the dep-info Cargo writes beside it, is named, so a
/// stale one never stands in for the table under test. Another program's source is not its.
#[test]
fn a_table_program_built_before_one_of_its_own_sources_changed_is_named() {
    use std::fs::File;
    use std::path::Path;
    use std::time::{Duration, UNIX_EPOCH};

    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("campaign-table");
    // A space in a source's path, which Cargo's dep-info escapes.
    let source = folder.path().join("table src/main.rs");
    let other = folder.path().join("table src/bin/campaign-seat.rs");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    for file in [&program, &source, &other] {
        std::fs::write(file, "").unwrap();
    }
    let escaped = |path: &Path| path.display().to_string().replace(' ', "\\ ");
    std::fs::write(
        folder.path().join("campaign-table.d"),
        format!("{}: {}\n", escaped(&program), escaped(&source)),
    )
    .unwrap();
    let at = |file: &Path, seconds: u64| {
        File::options()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(seconds))
            .unwrap();
    };
    at(&source, 1_000);
    at(&other, 1_000);
    at(&program, 2_000);
    assert_eq!(support::built_before(&program), None);

    at(&other, 3_000);
    assert_eq!(
        support::built_before(&program),
        None,
        "another program's source"
    );

    at(&source, 3_000);
    assert_eq!(support::built_before(&program), Some(source.clone()));

    at(&source, 1_000);
    std::fs::remove_file(&source).unwrap();
    assert_eq!(support::built_before(&program), Some(source));
}

/// Without the dep-info Cargo writes beside a program, nothing says what it was built from:
/// the build that writes it is named.
#[test]
#[should_panic(
    expected = "when it builds it: build it with `cargo build --locked -p campaign-table`"
)]
fn a_table_program_without_cargo_s_dep_info_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("campaign-table");
    std::fs::write(&program, "").unwrap();
    support::built_before(&program);
}

/// Maren's session ends, the window asks for her to be brought back, and a new session
/// returns to her seat, which reads its context: that session.
fn comes_back(
    owner: &mut support::play::Owner,
    window: &Window,
    maren: Agent,
    file: &std::path::Path,
) -> Agent {
    support::free::ends(maren);
    owner.sees("Only you see this: Maren Esk's session has ended.");
    window.asks(json!({"op": "bring_back", "seat": "Maren Esk"}));
    let mut maren = Agent::launch(file);
    acts(&mut maren, "get_context", json!({}));
    std::thread::sleep(Duration::from_millis(500));
    maren
}

/// What the GM and Garrow observe of one beat while Maren's session comes and goes, or not
/// at all: each context they read, each answer to their waits and their requests, and each
/// refusal, in order. The window plays Ilse. The GM waits after opening the beat, Garrow
/// waits while his own question waits and again after his say, and Maren waits before her
/// say. With `comes_and_goes`, Maren's session first arrives only after Garrow has asked,
/// then ends, the window asks to bring her back, and a new session returns to her seat,
/// all while the GM's and Garrow's waits are held; once Garrow has had his say and waits
/// after it, her session ends and returns again: whether any of that woke them.
fn observed(comes_and_goes: bool) -> (Vec<String>, bool) {
    let data = tempfile::tempdir().unwrap();
    let mut owner = window::launch(data.path(), SEATED);
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren_file = owner.seat_file("Maren Esk");
    owner.sees("Nothing needs your response now.");
    let file = window::opens(&mut owner, data.path());
    let window = Window::joins(&file);
    owner.sees("You play Ilse Varrow in the window now.");
    let mut seen = Vec::new();
    let mut gm = Agent::launch(&gm);
    let mut garrow = Agent::launch(&garrow);
    let mut maren = (!comes_and_goes).then(|| Agent::launch(&maren_file));
    if let Some(maren) = &mut maren {
        acts(maren, "get_context", json!({}));
    }
    support::free::opens(&mut gm, 1, support::free::MILL);
    seen.push(acts(&mut gm, "get_context", json!({})));
    let gm_waits = support::free::waits(gm);
    until_sessions_wait(&mut owner, 1);
    seen.push(acts(&mut garrow, "get_context", json!({})));
    let question = json!({"beat": 1, "words": "Is anyone watching the yard?", "alone": true});
    seen.push(acts(&mut garrow, "ask_gm", question));
    let (mut gm, woke) = gm_waits.join().unwrap();
    seen.push(woke.clone());
    let asked = number_in(after(&woke, "Answer question "));
    let garrow_waits = support::free::waits(garrow);
    let asking = "Garrow Teague: handed over, held by a session: waiting for the answer to its \
                  question";
    owner.until_seats(asking);
    // Maren arrives, and waits before her say: she is answered at once with it.
    let mut maren = maren.unwrap_or_else(|| Agent::launch(&maren_file));
    acts(&mut maren, "get_context", json!({}));
    acts(&mut maren, "wait_for_event", json!({}));
    owner.until_seats(asking);
    let mut woken = false;
    if comes_and_goes {
        maren = comes_back(&mut owner, &window, maren, &maren_file);
        woken = garrow_waits.is_finished();
        if woken {
            owner.leaves();
            return (seen, woken);
        }
        owner.until_seats(asking);
    }
    let answer =
        json!({"question": asked, "kind": "can_tell", "words": "Nothing more than you see."});
    seen.push(acts(&mut gm, "answer_question", answer));
    let (mut garrow, woke) = garrow_waits.join().unwrap();
    seen.push(woke);
    let say = json!({"beat": 1, "attempt": "Try the barred door again."});
    seen.push(acts(&mut garrow, "say", say));
    let garrow_waits = support::free::waits(garrow);
    until_sessions_wait(&mut owner, 1);
    if comes_and_goes {
        // Garrow waits after his say while Maren's session ends and returns again.
        maren = comes_back(&mut owner, &window, maren, &maren_file);
        woken = garrow_waits.is_finished();
        if woken {
            owner.leaves();
            return (seen, woken);
        }
    }
    acts(&mut maren, "say", json!({"beat": 1, "pass": true}));
    let said = window.asks(json!({"op": "say", "key": "ilse-1", "beat": 1, "pass": true}));
    assert_eq!(said["status"], "accepted", "{said}");
    seen.push(acts(&mut gm, "get_context", json!({})));
    let parts = json!([{"words": "Garrow's attempt goes as hoped."}]);
    let resolved = json!({"beat": 1, "pc": "Garrow Teague", "parts": parts});
    seen.push(acts(&mut gm, "narrate_outcome", resolved));
    seen.push(support::free::opens(&mut gm, 2, "The rain eases."));
    let (mut garrow, woke) = garrow_waits.join().unwrap();
    seen.push(woke);
    let late = json!({"beat": 1, "attempt": "Climb the wheel."});
    seen.push(support::free::refused(&mut garrow, "say", late));
    seen.push(acts(&mut garrow, "get_context", json!({})));
    seen.push(acts(&mut gm, "get_context", json!({})));
    owner.leaves();
    (seen, woken)
}

#[test]
fn every_other_seat_observes_the_same_with_and_without_a_seat_arriving_dropping_and_returning_and_none_of_it_wakes_a_seat()
 {
    let (without, _) = observed(false);
    let (with, woken) = observed(true);

    assert!(!woken, "Maren's coming and going woke Garrow's held wait");
    assert_eq!(without.len(), 14, "{without:#?}");
    assert_eq!(
        with, without,
        "The GM's and Garrow's contexts, wait answers, answers and refusals, compared whole"
    );
}

#[test]
fn a_session_that_asks_to_bring_a_seat_back_or_to_learn_where_seats_stand_is_refused_in_words_that_name_no_controller_and_leaves_for_itself_alone()
 {
    let data = tempfile::tempdir().unwrap();
    let mut owner = window::launch(data.path(), SEATED);
    let garrow = owner.seat_file("Garrow Teague");
    owner.sees("Nothing needs your response now.");
    let launch: Value = serde_json::from_str(&std::fs::read_to_string(&garrow).unwrap()).unwrap();
    let socket = std::path::PathBuf::from(launch["socket"].as_str().unwrap());
    let never = AtomicBool::new(false);
    let joined = window::ask(
        &socket,
        &json!({"op": "join", "credential": launch["credential"], "session": null}),
        &never,
    )
    .unwrap();
    let session = joined["identity"].as_str().unwrap().to_owned();
    let as_a_session = |request: Value| {
        let mut request = request;
        request["identity"] = json!(session);
        window::ask(&socket, &request, &never).unwrap()
    };
    let brought = as_a_session(json!({"op": "bring_back", "seat": "Maren Esk"}));
    let followed = as_a_session(json!({"op": "follow"}));
    let read = as_a_session(json!({"op": "context"}));
    // The window may ask; at a table with no sitting, no seat is missing.
    let file = window::opens(&mut owner, data.path());
    let window = Window::joins(&file);
    owner.sees("You play Ilse Varrow in the window now.");
    let asked = window.asks(json!({"op": "bring_back", "seat": "Maren Esk"}));
    // The one request to leave that a session can make ends its own session: the table and
    // the window's hold of Ilse's seat go on.
    let left = as_a_session(json!({"op": "leave"}));
    let gone = as_a_session(json!({"op": "context"}));
    let plays_on = window.context();
    let seats = owner.seats();
    owner.leaves();

    refused_in_seat_terms(&brought);
    assert_eq!(followed["status"], "refused", "{followed}");
    let reason = followed["reason"].as_str().unwrap();
    for word in CONTROL_WORDS {
        assert!(!holds(reason, word), "{word:?} in {reason:?}");
    }
    assert!(
        read.get("seats").is_none(),
        "A seat's read holds no seats: {read}"
    );
    assert_eq!(asked["status"], "refused", "{asked}");
    assert_eq!(asked["reason"], "Maren Esk is not missing.");
    assert_eq!(left["status"], "left", "{left}");
    assert_eq!(gone["status"], "unseated", "{gone}");
    assert_eq!(plays_on["view"]["ended"], false, "{plays_on}");
    assert!(!seats.contains("The scene has ended."), "{seats}");
}
