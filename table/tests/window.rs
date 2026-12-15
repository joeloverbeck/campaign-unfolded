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
use support::free::{acts, woke_for, work};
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
    assert_eq!(
        followed["reason"],
        "Only the owner's window follows every entry. Wait for the table instead."
    );
    assert_eq!(waited["status"], "refused", "{waited}");
    assert_eq!(
        waited["reason"],
        "The window follows every entry; it does not wait."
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
