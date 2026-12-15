//! The owner's report of a sitting of free play (`campaign-table --beats`), as the live
//! proof of spec #40 reads it: a sitting played at the running table, with the owner at
//! the console as Ilse and scripted clients on the real `campaign-seat` bridge as the GM,
//! Garrow and Maren, then reported from the sitting's store and the owner's diagnostics
//! of the seats' calls kept beside it. Every expected count comes from what the sitting
//! did, by the rules of free play (docs/foundation/time-and-recovery.md, PACE-10 to
//! PACE-17, and spec #40, "What wakes a seat"); a roll's expected words come from the dice
//! Maren was told and the number an uncertain attempt needs.

mod support;

use serde_json::json;
use std::path::Path;
use std::time::{Duration, Instant};
use support::free::{MILL, acts, args, refused, waits};
use support::play::{Agent, Owner, PATIENCE};

/// Wait until the owner's diagnostics show each of `names` held by a session that waits
/// for the table.
fn until_waiting(owner: &mut Owner, names: &[&str]) {
    let started = Instant::now();
    loop {
        let seats = owner.seats();
        let waiting = |name: &str| {
            seats.lines().any(|line| {
                line.contains(&format!("{name}: ")) && line.ends_with("waiting for the table")
            })
        };
        if names.iter().all(|name| waiting(name)) {
            return;
        }
        assert!(
            started.elapsed() < PATIENCE,
            "Never {names:?} waiting:\n{seats}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The owner's report of the table of free play kept in `data`.
fn report(data: &Path) -> String {
    let report = std::process::Command::new(env!("CARGO_BIN_EXE_campaign-table"))
        .args(["--free-play", "--beats"])
        .env("XDG_DATA_HOME", data)
        .output()
        .expect("The table reports");
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    String::from_utf8(report.stdout).unwrap()
}

/// The part of `report` from the line that starts with `heading` to the next line that
/// starts with no space.
fn part(report: &str, heading: &str) -> String {
    let mut lines = report.lines().skip_while(|line| !line.starts_with(heading));
    let first = lines
        .next()
        .unwrap_or_else(|| panic!("No {heading:?} in:\n{report}"));
    let mut part = vec![first];
    part.extend(lines.take_while(|line| line.starts_with(' ')));
    part.join("\n")
}

/// The line of `text` that starts with `label`, after any spaces.
fn line<'a>(text: &'a str, label: &str) -> &'a str {
    text.lines()
        .find(|line| line.trim_start().starts_with(label))
        .unwrap_or_else(|| panic!("No {label:?} line in:\n{text}"))
        .trim()
}

/// The dice Maren was told she rolled: the two numbers before their total, which comes
/// before the 8 an uncertain attempt needs.
fn dice(rolled: &str) -> [u32; 2] {
    let at = rolled
        .find(" against 8 or more")
        .unwrap_or_else(|| panic!("No roll in {rolled:?}"));
    let numbers: Vec<u32> = rolled[..at]
        .split(|c: char| !c.is_ascii_digit())
        .filter(|word| !word.is_empty())
        .map(|word| word.parse().unwrap())
        .collect();
    let [.., first, second, total] = numbers[..] else {
        panic!("No dice and total in {rolled:?}");
    };
    assert_eq!(first + second, total, "The total of the dice in {rolled:?}");
    [first, second]
}

const ODILE: &str = "Help me with this cart and I'll tell you what I saw at noon.";
const CONFIDED: &str = "I saw a lamp move in the loft.";
const LEVER: &str = "Lever the cart's wheel out of the rut with a fence post.";
const BRAKE: &str = "Free the brake lever so the great wheel turns.";
const CLIMB: &str = "Climb the wet mill wheel to the loft door.";
const ALONE: &str = "Is the fence post sound?";
const OUTCOME: &str = "The post bites, and the wheel lifts free of the rut.";

#[test]
fn the_owners_report_counts_a_sitting_beat_by_beat_and_running_it_changes_nothing_at_the_table() {
    let data = tempfile::tempdir().unwrap();
    let line_ = "--free-play --seat ilse --hand-over gm --hand-over garrow --hand-over maren";
    let mut owner = Owner::launch(data.path(), &args(line_));
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    owner.sees("Nothing needs your response now.");
    let (mut gm, mut garrow, mut maren) = (
        Agent::launch(&gm),
        Agent::launch(&garrow),
        Agent::launch(&maren),
    );
    let store = data.path().join("campaign-unfolded/free-play.sqlite");
    let kept = data.path().join("campaign-unfolded/free-play.waits.jsonl");

    // Beat 1 opens, and the GM waits.
    acts(&mut gm, "get_context", json!({}));
    acts(
        &mut gm,
        "open_beat",
        json!({"beat": 1, "parts": [{"words": MILL}, {"speaker": "Odile Fenn", "words": ODILE}]}),
    );
    owner.sees("Beat 1 opens.");
    let gm_waits = waits(gm);
    // Maren waits while she owes her say, and is told so at once.
    acts(&mut maren, "get_context", json!({}));
    let owed = acts(&mut maren, "wait_for_event", json!({}));
    assert!(owed.contains("Your say in beat 1"), "{owed}");
    acts(
        &mut maren,
        "say",
        json!({"beat": 1, "words": CONFIDED, "to": "Garrow", "attempt": LEVER}),
    );
    until_waiting(&mut owner, &["The GM"]);
    // Her question for the GM alone wakes the GM; its answer wakes her.
    acts(
        &mut maren,
        "ask_gm",
        json!({"beat": 1, "words": ALONE, "alone": true}),
    );
    let (mut gm, _) = gm_waits.join().unwrap();
    let maren_waits = waits(maren);
    until_waiting(&mut owner, &["Maren Esk"]);
    acts(
        &mut gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": "It is green ash, and sound."}),
    );
    let (mut maren, _) = maren_waits.join().unwrap();
    // Garrow asks three questions; a fourth is refused, and his say follows.
    acts(&mut garrow, "get_context", json!({}));
    for asked in [
        "How deep is the mud?",
        "Is the loft door barred?",
        "Who can reach the brake lever?",
    ] {
        acts(&mut garrow, "ask_gm", json!({"beat": 1, "words": asked}));
    }
    refused(
        &mut garrow,
        "ask_gm",
        json!({"beat": 1, "words": "And the millrace?"}),
    );
    for (question, kind) in [
        (2, "can_tell"),
        (3, "would_have_to_try"),
        (4, "cannot_be_done"),
    ] {
        let words = format!("Answer {question}.");
        acts(
            &mut gm,
            "answer_question",
            json!({"question": question, "kind": kind, "words": words}),
        );
    }
    acts(
        &mut garrow,
        "say",
        json!({"beat": 1, "words": "Stand clear of the wheel.", "attempt": BRAKE}),
    );
    // A second say is refused, and Garrow waits.
    refused(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    let gm_waits = waits(gm);
    let garrow_waits = waits(garrow);
    until_waiting(&mut owner, &["The GM", "Garrow Teague"]);
    // Ilse alone owes her say: Maren's question wakes the GM, and its answer wakes Maren.
    acts(
        &mut maren,
        "ask_gm",
        json!({"beat": 1, "words": "Does the wheel creak?"}),
    );
    let (mut gm, _) = gm_waits.join().unwrap();
    let maren_waits = waits(maren);
    until_waiting(&mut owner, &["Maren Esk", "Garrow Teague"]);
    acts(
        &mut gm,
        "answer_question",
        json!({"question": 5, "kind": "can_tell", "words": "It groans against the brake."}),
    );
    let (maren, _) = maren_waits.join().unwrap();
    let gm_waits = waits(gm);
    let maren_waits = waits(maren);
    until_waiting(&mut owner, &["The GM", "Garrow Teague", "Maren Esk"]);

    // The owner reports the sitting while every session waits: no seat is woken, and
    // nothing the table keeps changes.
    let (store_before, kept_before) = (
        std::fs::read(&store).unwrap(),
        std::fs::read(&kept).unwrap(),
    );
    let during = report(data.path());
    std::thread::sleep(Duration::from_millis(300));
    until_waiting(&mut owner, &["The GM", "Garrow Teague", "Maren Esk"]);
    let (store_after, kept_after) = (
        std::fs::read(&store).unwrap(),
        std::fs::read(&kept).unwrap(),
    );

    // Ilse's say is the last: it wakes the GM, who resolves the attempts in order.
    owner.types(&format!("/attempt {CLIMB}"));
    owner.sees("Said in beat 1.");
    let (mut gm, _) = gm_waits.join().unwrap();
    acts(
        &mut gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Maren Esk", "words": "Which side of the cart?"}),
    );
    let (mut maren, _) = maren_waits.join().unwrap();
    let gm_waits = waits(gm);
    until_waiting(&mut owner, &["The GM"]);
    acts(
        &mut maren,
        "answer_gm",
        json!({"beat": 1, "words": "The side nearest the race."}),
    );
    let (mut gm, _) = gm_waits.join().unwrap();
    let maren_waits = waits(maren);
    until_waiting(&mut owner, &["Maren Esk"]);
    acts(
        &mut gm,
        "call_check",
        json!({"beat": 1, "pc": "Maren Esk", "difficulty": "uncertain", "risk": "The post may snap."}),
    );
    let (mut maren, _) = maren_waits.join().unwrap();
    let gm_waits = waits(gm);
    until_waiting(&mut owner, &["The GM"]);
    let rolled = acts(&mut maren, "roll_dice", json!({"beat": 1}));
    let (mut gm, _) = gm_waits.join().unwrap();
    acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Maren Esk", "parts": [{"words": OUTCOME}]}),
    );
    acts(
        &mut gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Garrow Teague", "words": "Maren stands by the wheel: still?"}),
    );
    let (mut garrow, _) = garrow_waits.join().unwrap();
    let gm_waits = waits(gm);
    until_waiting(&mut owner, &["The GM"]);
    acts(&mut garrow, "withdraw_attempt", json!({"beat": 1}));
    let (mut gm, _) = gm_waits.join().unwrap();
    acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Ilse Varrow", "parts": [{"words": "Ilse reaches the loft door."}]}),
    );

    // Beat 2 opens with narration, and everyone passes.
    let (garrow_waits, maren_waits) = (waits(garrow), waits(maren));
    until_waiting(&mut owner, &["Garrow Teague", "Maren Esk"]);
    acts(
        &mut gm,
        "open_beat",
        json!({"beat": 2, "parts": [{"words": "A shutter bangs above the wheel."}]}),
    );
    owner.sees("Beat 2 opens.");
    let ((mut garrow, _), (mut maren, _)) =
        (garrow_waits.join().unwrap(), maren_waits.join().unwrap());
    let gm_waits = waits(gm);
    until_waiting(&mut owner, &["The GM"]);
    acts(&mut maren, "say", json!({"beat": 2, "pass": true}));
    acts(&mut garrow, "say", json!({"beat": 2, "pass": true}));
    owner.types("/pass");
    owner.sees("Said in beat 2.");
    let (mut gm, _) = gm_waits.join().unwrap();

    // Beat 3 opens without narration, as no attempt stood in beat 2, and the owner stops.
    let (garrow_waits, maren_waits) = (waits(garrow), waits(maren));
    until_waiting(&mut owner, &["Garrow Teague", "Maren Esk"]);
    acts(&mut gm, "open_beat", json!({"beat": 3, "parts": []}));
    owner.sees("Beat 3 opens.");
    let (garrow_woken, maren_woken) = (garrow_waits.join().unwrap(), maren_waits.join().unwrap());
    let gm_waits = waits(gm);
    until_waiting(&mut owner, &["The GM"]);
    owner.types("/stop");
    owner.sees("The scene has ended.");
    let (gm, _) = gm_waits.join().unwrap();
    drop((gm, garrow_woken, maren_woken));
    owner.leaves();
    let report = report(data.path());

    // Running the report changed nothing at the table and woke nobody.
    assert!(store_before == store_after, "The report changed the store");
    assert!(
        kept_before == kept_after,
        "The report changed the seats' diagnostics"
    );
    assert!(
        during.contains("Beat 1, opened with narration:"),
        "{during}"
    );

    // The record, beat by beat, with every seat's private words and the question for the
    // GM alone.
    let first = &part(&report, "Beat 1, opened with narration:");
    for told in [
        MILL.to_owned(),
        format!("Odile Fenn: \"{ODILE}\""),
        format!("Maren Esk, privately to Garrow Teague: \"{CONFIDED}\""),
        format!("Maren Esk attempts: {LEVER}"),
        format!("Maren Esk asks the GM alone: {ALONE}"),
        format!("Garrow Teague attempts: {BRAKE}"),
        format!("Ilse Varrow attempts: {CLIMB}"),
        OUTCOME.to_owned(),
    ] {
        assert!(first.contains(&told), "{told:?} is not in beat 1:\n{first}");
    }
    assert_eq!(
        line(first, "Questions:"),
        "Questions: Ilse Varrow none; Garrow Teague 3, as many as a beat allows; Maren Esk 2, \
         1 of them for the GM alone. Answered: 5 of 5."
    );
    let [a, b] = dice(&rolled);
    let total = a + b;
    let roll = format!(
        "{a} and {b}, {total} against 8 or more: {}",
        if total >= 8 { "a success" } else { "a failure" }
    );
    assert!(rolled.contains(&roll), "{rolled}");
    assert_eq!(
        line(first, "1. Maren Esk:"),
        format!(
            "1. Maren Esk: a clarification, answered; a check, uncertain, 8 or more on two \
             dice, rolled {roll}; resolved."
        )
    );
    assert_eq!(
        line(first, "2. Garrow Teague:"),
        "2. Garrow Teague: a clarification; withdrawn."
    );
    assert_eq!(line(first, "3. Ilse Varrow:"), "3. Ilse Varrow: resolved.");
    assert_eq!(line(first, "Passes:"), "Passes: none.");
    assert_eq!(
        line(first, "Wakes:"),
        "Wakes: the GM 6, Garrow Teague 1, Maren Esk 4."
    );
    for woken in [
        "the GM, by Maren Esk's session (ask_gm)",
        "the GM, by the owner as Ilse Varrow",
        "the GM, by Maren Esk's session (answer_gm)",
        "the GM, by Maren Esk's session (roll_dice)",
        "the GM, by Garrow Teague's session (withdraw_attempt)",
        "Maren Esk, by the GM's session (answer_question)",
        "Maren Esk, by the GM's session (ask_about_attempt)",
        "Maren Esk, by the GM's session (call_check)",
        "Garrow Teague, by the GM's session (ask_about_attempt)",
    ] {
        assert!(
            first.contains(woken),
            "{woken:?} is not in beat 1:\n{first}"
        );
    }
    assert_eq!(
        line(first, "Wakes while one PC alone owed its say:"),
        "Wakes while one PC alone owed its say: 2, while Ilse Varrow's was owed."
    );
    assert!(
        line(first, "Waits while the seat owed a response:")
            .starts_with("Waits while the seat owed a response: Maren Esk at "),
        "{first}"
    );
    assert!(
        line(first, "Waits while the seat owed a response:").ends_with(", owing its say."),
        "{first}"
    );
    assert_eq!(line(first, "Refusals:"), "Refusals: 2.");
    for refusal in [
        "Garrow Teague's ask_gm, refused; recovered: its next call, say, was accepted.",
        "Garrow Teague's say, refused; recovered: its next call, wait_for_event, was woken.",
    ] {
        assert!(
            first.contains(refusal),
            "{refusal:?} is not in beat 1:\n{first}"
        );
    }

    let second = &part(&report, "Beat 2, opened with narration:");
    assert_eq!(
        line(second, "Questions:"),
        "Questions: Ilse Varrow none; Garrow Teague none; Maren Esk none. Answered: 0 of 0."
    );
    assert_eq!(
        line(second, "Attempts"),
        "Attempts, in the order declared: none."
    );
    assert_eq!(
        line(second, "Passes:"),
        "Passes: Maren Esk, Garrow Teague and Ilse Varrow."
    );
    assert_eq!(
        line(second, "Wakes:"),
        "Wakes: the GM 1, Garrow Teague 1, Maren Esk 1."
    );
    assert_eq!(
        line(second, "Wakes while one PC alone owed its say:"),
        "Wakes while one PC alone owed its say: none."
    );
    let third = &part(&report, "Beat 3, opened without narration:");
    assert_eq!(
        line(third, "Wakes:"),
        "Wakes: the GM 1, Garrow Teague 1, Maren Esk 1.",
        "{report}"
    );

    let sitting = &part(&report, "The sitting:");
    for counted in [
        "Beats opened: 3; resolved: 2.",
        "A beat with attempts from two PCs resolved in the order declared: beat 1.",
        "A check rolled and narrated: beat 1.",
        "A question answered: 5.",
        "A pass: 3.",
        "Questions that reached three in a beat: Garrow Teague in beat 1.",
        "Questions for the GM alone: 1.",
        "Clarifications: 2.",
        "Withdrawals: 1.",
        "Beats without narration: beat 3.",
        "Wakes: the GM 8, Garrow Teague 3, Maren Esk 6.",
        "Wakes while one PC alone owed its say: 2.",
        "Waits while the seat owed a response: 1.",
        "Refusals: 2; recovered: 2.",
    ] {
        assert!(
            sitting.lines().any(|line| line.trim() == counted),
            "{counted:?} is not in:\n{sitting}"
        );
    }
}

/// What the report says in place of what only the seats' diagnostics can count.
const ABSENT: &str = "Wakes, waits and refusals: not known, as the seats' diagnostics are absent.";

#[test]
fn a_report_without_the_seats_diagnostics_says_they_are_absent_and_counts_nothing_from_them() {
    let data = tempfile::tempdir().unwrap();
    let (owner, mut gm, garrow, maren) = support::free::seated(data.path());
    support::free::opens(&mut gm, 1, MILL);
    drop((gm, garrow, maren));
    owner.leaves();
    let kept = data.path().join("campaign-unfolded/free-play.waits.jsonl");
    assert!(kept.exists(), "The table kept no diagnostics to take away");
    std::fs::remove_file(&kept).unwrap();
    let report = report(data.path());

    let first = part(&report, "Beat 1, opened with narration:");
    assert_eq!(line(&first, "Wakes, waits and refusals:"), ABSENT);
    let sitting = part(&report, "The sitting:");
    assert_eq!(line(&sitting, "Wakes, waits and refusals:"), ABSENT);
    for counted in [
        "Wakes:",
        "Wakes while one PC alone owed its say:",
        "Waits while the seat owed a response:",
        "Refusals:",
        "The seats' calls ran from",
        "No seat's session called the table.",
    ] {
        assert!(
            !report
                .lines()
                .any(|line| line.trim_start().starts_with(counted)),
            "{counted:?} in:\n{report}"
        );
    }
}

#[test]
fn a_report_says_how_many_answers_showed_a_beat_the_diagnostics_could_not_read() {
    let data = tempfile::tempdir().unwrap();
    let (owner, mut gm, garrow, maren) = support::free::seated(data.path());
    support::free::opens(&mut gm, 1, MILL);
    acts(&mut gm, "get_context", json!({}));
    drop((gm, garrow, maren));
    owner.leaves();
    // The diagnostics as a table that showed a beat they could not read would keep them:
    // its last call marked so, with no beat and no say owed.
    let kept = data.path().join("campaign-unfolded/free-play.waits.jsonl");
    let mut calls: Vec<serde_json::Value> = std::fs::read_to_string(&kept)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let last = calls.last_mut().expect("The GM's calls were kept");
    assert!(last.get("says_owed").is_some(), "{last}");
    let unread = last.as_object_mut().unwrap();
    unread.remove("beat");
    unread.remove("says_owed");
    unread.insert("unread".to_owned(), json!(true));
    let lines: Vec<String> = calls.iter().map(ToString::to_string).collect();
    std::fs::write(&kept, lines.join("\n") + "\n").unwrap();
    let report = report(data.path());

    let sitting = part(&report, "The sitting:");
    assert_eq!(
        line(
            &sitting,
            "Answers whose beat the diagnostics could not read:"
        ),
        "Answers whose beat the diagnostics could not read: 1, so whose say was owed when they \
         were answered is not known."
    );
}

/// Close `agent`'s input, as its client does when it ends, and wait until its bridge has
/// gone.
fn ends(mut agent: Agent) {
    agent.requests = None;
    let started = Instant::now();
    while agent.bridge.try_wait().unwrap().is_none() {
        assert!(
            started.elapsed() < PATIENCE,
            "The bridge outlived its input"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_client_that_ends_is_no_refusal_and_is_counted_apart_after_the_scene_ended_and_before() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = support::free::seated(data.path());
    support::free::opens(&mut gm, 1, MILL);
    // Garrow's second say is refused, and his next call recovers.
    acts(
        &mut garrow,
        "say",
        json!({"beat": 1, "words": "Not tonight.", "pass": true}),
    );
    refused(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    acts(&mut garrow, "get_context", json!({}));
    // Maren has her say and waits, and her client ends while the scene goes on.
    acts(&mut maren, "say", json!({"beat": 1, "pass": true}));
    maren.sends(json!({"jsonrpc": "2.0", "id": 99, "method": "tools/call",
        "params": {"name": "wait_for_event", "arguments": {}}}));
    until_waiting(&mut owner, &["Maren Esk"]);
    ends(maren);
    owner.sees("Only you see this: Maren Esk's session has ended.");
    // The owner ends the scene, and the GM's and Garrow's clients end after it.
    owner.types("/stop");
    owner.sees("The scene has ended.");
    ends(gm);
    owner.sees("Only you see this: The GM's session");
    ends(garrow);
    owner.sees("Only you see this: Garrow Teague's session");
    owner.leaves();
    let report = report(data.path());

    let first = part(&report, "Beat 1, opened with narration:");
    assert_eq!(line(&first, "Refusals:"), "Refusals: 1.", "{first}");
    assert!(
        first.contains("Garrow Teague's say, refused; recovered: its next call, get_context"),
        "{first}"
    );
    let sitting = part(&report, "The sitting:");
    assert_eq!(
        line(&sitting, "Refusals:"),
        "Refusals: 1; recovered: 1.",
        "{sitting}"
    );
    assert!(
        line(&sitting, "Clients that ended while the scene went on:")
            .starts_with("Clients that ended while the scene went on: Maren Esk at "),
        "{sitting}"
    );
    assert_eq!(
        line(&sitting, "Clients that ended after the scene ended:"),
        "Clients that ended after the scene ended: the GM and Garrow Teague.",
        "{sitting}"
    );
}
