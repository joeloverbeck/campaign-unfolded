//! The floor while a decision is open, at the running table as the owner and the seats'
//! tools reach it: the `campaign-table` process with the owner typing at its console, and
//! the real `campaign-seat` bridge driven by scripted MCP clients standing in for agent
//! sessions. One seat holds the floor: the GM while it poses a decision or narrates what
//! follows, the deciding PC while it decides. Every other seat says one line, then waits
//! for its line back: from the GM's pose or narration of what follows, or from the
//! deciding PC's lines in its hearing and its choice.

mod support;

use support::play::{Agent, Owner, PATIENCE};

use serde_json::json;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The most lines a talkative seat says in one test, so a table that never stops it
/// still lets the test end.
const MOST: usize = 8;

/// Every line the table accepted from a talkative seat: the seat's name, for each line.
type Said = Arc<Mutex<Vec<&'static str>>>;

/// What the table tells each seat when the scene ends.
const ENDED: &str = "The scene has ended.";

/// What a seat that has had its say is told when it speaks anyway while the GM holds the
/// floor: only its pose or its narration of what follows a choice gives the line back.
const NOT_SAID_GM: &str = "Not said: you have had your say for now. You may speak again once the \
                           GM poses a decision or tells what follows a choice, not when it \
                           narrates otherwise.";

/// What a seat's status says once it has had its say while the GM holds the floor.
const HAD_ITS_SAY_GM: &str = "You have had your say: you may speak again once the GM poses a \
                              decision or tells what follows a choice, not when it narrates \
                              otherwise.";

/// What a seat that has had its say is told when it speaks anyway while a PC decides:
/// that PC's lines in its hearing and its choice give the line back.
const NOT_SAID_PC: &str = "Not said: you have had your say for now. You may speak again once the \
                           PC whose decision it is speaks in your hearing or chooses.";

/// What a seat's status says once it has had its say while a PC decides.
const HAD_ITS_SAY_PC: &str = "You have had your say: you may speak again once the PC whose \
                              decision it is speaks in your hearing or chooses.";

/// Words that would tell a seat who or what controls a seat.
const CONTROL_WORDS: &str = "claude codex owner console human person controller agent session \
                             stand-in model";

/// The words of `CONTROL_WORDS` that `text` holds.
fn control_words(text: &str) -> Vec<&'static str> {
    let text = text.to_lowercase();
    let words = CONTROL_WORDS.split_whitespace();
    words.filter(|word| text.contains(word)).collect()
}

/// The table's command line `line`, split into its arguments.
fn args(line: &str) -> Vec<&str> {
    line.split(' ').collect()
}

/// Call `tool`, which must not fail, and keep what the table told.
fn acts(agent: &mut Agent, told: &mut Vec<String>, tool: &str, arguments: serde_json::Value) {
    let (answer, failed) = agent.calls(tool, arguments);
    assert!(!failed, "{tool}: {answer}");
    told.push(answer);
}

/// The number that follows the last `label` in `text`, if any does.
fn number_after(text: &str, label: &str) -> Option<u64> {
    let at = text.rfind(label)? + label.len();
    let digits: String = text[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The decision number in a seat's status, if something needs its response.
fn needs(text: &str) -> Option<u64> {
    number_after(text, "Needs your response (decision ")
}

/// How many lines a seat's text says it has heard.
fn heard(text: &str) -> u64 {
    number_after(text, "You have heard ").unwrap_or_else(|| panic!("No count in:\n{text}"))
}

/// The GM's preparation note that starts with `label`.
fn note<'a>(text: &'a str, label: &str) -> &'a str {
    let at = text
        .find(label)
        .unwrap_or_else(|| panic!("No note {label:?} in:\n{text}"))
        + label.len();
    text[at..].lines().next().unwrap()
}

/// A seat whose session answers every line that reaches it with a line of its own, as
/// the agent seats did in the mixed exchange of 2026-12-14, up to [`MOST`] lines. The GM
/// poses each decision and then speaks for the world, and narrates what follows each
/// choice; a PC answers its decisions with `options` in turn, saying a line first. What
/// the table told it, until the scene ended.
fn talkative(
    mut agent: Agent,
    name: &'static str,
    gm: bool,
    options: &[u64],
    said: &Said,
) -> Vec<String> {
    let mut options = options.iter();
    let (mut seen, _) = agent.calls("get_context", json!({}));
    let mut told = vec![seen.clone()];
    let mut lines = 0;
    let mut asked = None;
    let mut say = |agent: &mut Agent, seen: &str, told: &mut Vec<String>| {
        if lines >= MOST {
            return;
        }
        let tool = if gm { "narrate" } else { "speak" };
        let words = format!("{name}, line {}.", lines + 1);
        let (answer, failed) = agent.calls(tool, json!({"words": words, "heard": heard(seen)}));
        // The scene may end between what woke the seat and its answer.
        assert!(!failed || answer.contains(ENDED), "{name}: {answer}");
        if answer.starts_with("Heard by") {
            lines += 1;
            said.lock().unwrap().push(name);
        }
        told.push(answer);
    };
    while !seen.contains(ENDED) {
        match needs(&seen) {
            Some(decision) if gm && seen.contains("Pose the decision to ") => {
                let question = note(&seen, "A question for Ilse Varrow: ");
                let posed = json!({"decision": decision, "question": question});
                acts(&mut agent, &mut told, "pose_choice", posed);
                say(&mut agent, &seen, &mut told);
            }
            Some(decision) if gm => {
                let follows = json!({"decision": decision, "words": note(&seen, "What follows: ")});
                acts(&mut agent, &mut told, "narrate_outcome", follows);
            }
            Some(decision) if asked == Some(decision) => {
                let option = options.next().expect("An option for each decision");
                let chosen = json!({"decision": decision, "option": option});
                acts(&mut agent, &mut told, "choose_option", chosen);
            }
            Some(decision) => {
                asked = Some(decision);
                say(&mut agent, &seen, &mut told);
            }
            None if seen.contains("New at the table:") => say(&mut agent, &seen, &mut told),
            None => {}
        }
        acts(&mut agent, &mut told, "wait_for_event", json!({}));
        seen = told.last().unwrap().clone();
    }
    told
}

/// Start a talkative seat on its own thread.
fn talks(
    seat: &Path,
    name: &'static str,
    gm: bool,
    options: &'static [u64],
    said: &Said,
) -> std::thread::JoinHandle<Vec<String>> {
    let (seat, said) = (seat.to_owned(), said.clone());
    std::thread::spawn(move || talkative(Agent::launch(&seat), name, gm, options, &said))
}

/// Wait until `count` sessions wait for the table, as the owner's diagnostics show it.
fn until_waiting(owner: &mut Owner, count: usize) {
    let started = Instant::now();
    loop {
        let seats = owner.seats();
        if seats.matches("waiting for the table").count() == count {
            return;
        }
        assert!(
            started.elapsed() < PATIENCE,
            "Never {count} sessions waiting:\n{seats}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Wait until the talkative seats have said `count` lines in all, then until all `seats`
/// of them wait for the table: how many lines each said by then.
fn settled(
    owner: &mut Owner,
    said: &Said,
    count: usize,
    seats: usize,
) -> Vec<(&'static str, usize)> {
    let started = Instant::now();
    while said.lock().unwrap().len() < count {
        assert!(
            started.elapsed() < PATIENCE,
            "Only {:?} were said",
            said.lock().unwrap()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    until_waiting(owner, seats);
    let mut counts = std::collections::BTreeMap::new();
    for name in said.lock().unwrap().iter() {
        *counts.entry(*name).or_insert(0) += 1;
    }
    counts.into_iter().collect()
}

#[test]
fn with_the_deciding_pc_silent_talkative_seats_say_one_line_each_until_it_speaks_or_acts() {
    let data = tempfile::tempdir().unwrap();
    let line = "--pc ilse --hand-over gm --hand-over garrow --hand-over maren";
    let mut owner = Owner::launch(data.path(), &args(line));
    let garrow_seat = owner.seat_file("Garrow Teague");
    let gm_seat = owner.seat_file("The GM");
    let maren_seat = owner.seat_file("Maren Esk");
    owner.sees("Nothing needs your response now.");
    let said = Said::default();
    let garrow = talks(&garrow_seat, "Garrow", false, &[], &said);
    let maren = talks(&maren_seat, "Maren", false, &[], &said);
    until_waiting(&mut owner, 2);

    // The GM poses Ilse's decision and speaks for the ferryman; Ilse's player says nothing.
    let gm = talks(&gm_seat, "GM", true, &[], &said);
    owner.sees("Needs your response (decision 1)");
    let while_silent = settled(&mut owner, &said, 3, 3);
    owner.types("How deep is the water tonight?");
    owner.sees("Heard by Garrow Teague, Maren Esk and the GM.");
    let after_a_line = settled(&mut owner, &said, 6, 3);
    owner.types("/choose 2");
    owner.sees("Ilse Varrow acts: Refuse");
    owner.sees("Needs your response (decision 4)");
    owner.types("/choose 1");
    owner.sees(ENDED);
    let told: Vec<String> = [garrow, maren, gm]
        .into_iter()
        .flat_map(|seat| seat.join().expect("Each seat played to the end"))
        .collect();
    owner.leaves();

    assert_eq!(
        while_silent,
        [("GM", 1), ("Garrow", 1), ("Maren", 1)],
        "While Ilse was silent, each other seat said one line"
    );
    assert_eq!(
        after_a_line,
        [("GM", 2), ("Garrow", 2), ("Maren", 2)],
        "Ilse's line gave each other seat one more"
    );
    assert!(told.iter().any(|text| text.contains(ENDED)), "{told:#?}");
    for text in &told {
        assert_eq!(control_words(text), Vec::<&str>::new(), "{text}");
    }
    // The GM said its line, and Garrow's and Maren's answers reached its wait without
    // waking it, until Ilse spoke.
    let report = waits(data.path());
    let gm_part = seat_part(&report, "No client named, seat gm:");
    assert!(
        gm_part.contains(
            "woken by the owner as ilse: 3 new lines; before that, 2 lines reached it without \
             waking it, as it had had its say"
        ),
        "{gm_part}"
    );
    assert!(
        gm_part.contains(
            "Lines that reached a held wait without waking it, as the seat had had its say: "
        ) && !gm_part.contains("as the seat had had its say: none."),
        "{gm_part}"
    );
}

/// The owner's report of the seats' waits and calls at the table kept in `data`.
fn waits(data: &Path) -> String {
    let report = std::process::Command::new(env!("CARGO_BIN_EXE_campaign-table"))
        .arg("--waits")
        .env("XDG_DATA_HOME", data)
        .output()
        .expect("The table reports");
    assert!(report.status.success(), "{report:?}");
    String::from_utf8(report.stdout).unwrap()
}

/// The part of the owner's report `report` that the heading `heading` starts, up to the
/// next client's seat.
fn seat_part<'a>(report: &'a str, heading: &str) -> &'a str {
    let at = report
        .find(heading)
        .unwrap_or_else(|| panic!("No {heading:?} in:\n{report}"));
    let rest = &report[at + heading.len()..];
    &report[at..at + heading.len() + rest.find("\n\n").unwrap_or(rest.len())]
}

#[test]
fn a_seat_that_has_had_its_say_is_told_so_alike_at_the_console_and_at_its_tools() {
    // The owner plays Garrow. The scene's words stand in for the GM, so Ilse decides at once.
    let data = tempfile::tempdir().unwrap();
    let line = "--pc garrow --hand-over ilse --hand-over maren";
    let mut owner = Owner::launch(data.path(), &args(line));
    let ilse_seat = owner.seat_file("Ilse Varrow");
    let maren_seat = owner.seat_file("Maren Esk");
    owner.sees("Nothing needs your response now.");
    let (mut ilse, mut maren) = (Agent::launch(&ilse_seat), Agent::launch(&maren_seat));

    let (before, _) = maren.calls("get_context", json!({}));
    let lines = heard(&before);
    let (first, _) = maren.calls(
        "speak",
        json!({"words": "The rope looks frayed.", "heard": lines}),
    );
    let (again, again_failed) = maren.calls(
        "speak",
        json!({"words": "Did nobody hear me?", "heard": lines + 1}),
    );
    let (spent, _) = maren.calls("get_context", json!({}));
    owner.types("I'll watch the horses.");
    owner.sees("Heard by Ilse Varrow, Maren Esk and the GM.");
    owner.types("Ilse? Ilse!");
    let owner_again = owner.sees(NOT_SAID_PC);
    let owner_status = owner.sees(HAD_ITS_SAY_PC);
    // The deciding PC is never held back. Its words to Maren alone give her a line, and
    // Garrow, who did not hear them, none; its words aloud give him one.
    let (deciding, _) = ilse.calls("get_context", json!({}));
    let lines = heard(&deciding);
    let (ilse_first, _) = ilse.calls(
        "speak",
        json!({"words": "Stay close.", "heard": lines, "to": "Maren"}),
    );
    let (back, _) = maren.calls("get_context", json!({}));
    let (maren_again, _) = maren.calls("speak", json!({"words": "Always.", "heard": heard(&back)}));
    owner.types("Ilse, answer me.");
    owner.sees(NOT_SAID_PC);
    let (ilse_second, _) = ilse.calls(
        "speak",
        json!({"words": "Let me think.", "heard": lines + 1}),
    );
    owner.sees("Let me think.");
    owner.types("Aye.");
    owner.sees("Heard by Ilse Varrow, Maren Esk and the GM.");
    owner.leaves();

    assert!(first.starts_with("Heard by"), "{first}");
    assert!(!again_failed, "Speaking out of turn is no error: {again}");
    assert!(again.starts_with(NOT_SAID_PC), "{again}");
    assert!(spent.contains(HAD_ITS_SAY_PC), "{spent}");
    assert!(
        !spent.contains("Did nobody hear me?"),
        "The words not said are not at the table: {spent}"
    );
    assert!(owner_again.contains(NOT_SAID_PC), "{owner_again}");
    assert!(owner_status.ends_with(HAD_ITS_SAY_PC), "{owner_status}");
    for (said, answer) in [
        ("Ilse's first", &ilse_first),
        ("Ilse's second", &ilse_second),
    ] {
        assert!(answer.starts_with("Heard"), "{said}: {answer}");
    }
    assert!(!back.contains(HAD_ITS_SAY_PC), "{back}");
    assert!(maren_again.starts_with("Heard by"), "{maren_again}");
    for text in [&again, &spent, &owner_again, &owner_status, &back] {
        assert_eq!(control_words(text), Vec::<&str>::new(), "{text}");
    }
    // Words sent after the seat had had its say, and a look with nothing new, did nothing.
    let report = waits(data.path());
    let maren_part = seat_part(&report, "No client named, seat maren:");
    assert!(
        maren_part.contains("speak, answered at once: not said, as it had had its say"),
        "{maren_part}"
    );
    assert!(
        maren_part.contains("Idle calls besides held waits: 2 (speak, get_context)."),
        "{maren_part}"
    );
}

#[test]
fn a_seat_that_has_had_its_say_is_told_what_gives_its_line_back_while_the_gm_holds_the_floor_and_while_a_pc_decides()
 {
    // The owner plays Garrow; sessions play the GM, Ilse and Maren.
    let data = tempfile::tempdir().unwrap();
    let line = "--pc garrow --hand-over gm --hand-over ilse --hand-over maren";
    let mut owner = Owner::launch(data.path(), &args(line));
    let gm_seat = owner.seat_file("The GM");
    let ilse_seat = owner.seat_file("Ilse Varrow");
    let maren_seat = owner.seat_file("Maren Esk");
    owner.sees("Nothing needs your response now.");
    let mut gm = Agent::launch(&gm_seat);
    let mut ilse = Agent::launch(&ilse_seat);
    let mut maren = Agent::launch(&maren_seat);

    // The GM holds the floor until it poses Ilse's decision. Maren says her line, and the
    // GM's narration gives her none back.
    let (to_pose, _) = gm.calls("get_context", json!({}));
    let (seen, _) = maren.calls("get_context", json!({}));
    let (said, _) = maren.calls(
        "speak",
        json!({"words": "The rope looks frayed.", "heard": heard(&seen)}),
    );
    let (narrated, _) = gm.calls(
        "narrate",
        json!({"words": "The ferryman spits into the river.", "heard": heard(&to_pose) + 1}),
    );
    let (gm_floor_again, _) = maren.calls(
        "speak",
        json!({"words": "Did nobody hear me?", "heard": heard(&seen) + 2}),
    );
    let (gm_floor_status, _) = maren.calls("get_context", json!({}));
    owner.types("I'll watch the horses.");
    owner.sees("Heard by ");
    owner.types("Ilse? Ilse!");
    let owner_gm_floor = owner.sees(NOT_SAID_GM);
    let owner_gm_floor_status = owner.sees(HAD_ITS_SAY_GM);

    // Ilse decides once the GM poses it: every seat has its line again. Her lines and her
    // choice give the others their line back, and nothing else does.
    let decision = needs(&to_pose).expect("The GM poses the first decision");
    let posed = json!({"decision": decision, "question": "Pay the ferryman, or not?"});
    let (_, pose_failed) = gm.calls("pose_choice", posed);
    let (back, _) = maren.calls("get_context", json!({}));
    let (said_again, _) = maren.calls(
        "speak",
        json!({"words": "Pay him, Ilse.", "heard": heard(&back)}),
    );
    let (gm_seen, _) = gm.calls("get_context", json!({}));
    let (gm_said, _) = gm.calls(
        "narrate",
        json!({"words": "The ferryman holds out a hand.", "heard": heard(&gm_seen)}),
    );
    let (gm_again, _) = gm.calls(
        "narrate",
        json!({"words": "He waits.", "heard": heard(&gm_seen) + 1}),
    );
    let (gm_status, _) = gm.calls("get_context", json!({}));
    let (pc_floor_again, _) = maren.calls(
        "speak",
        json!({"words": "Ilse?", "heard": heard(&back) + 2}),
    );
    let (pc_floor_status, _) = maren.calls("get_context", json!({}));
    owner.types("Pay him.");
    owner.sees("Heard by Ilse Varrow, Maren Esk and the GM.");
    owner.types("Now!");
    let owner_pc_floor = owner.sees(NOT_SAID_PC);
    let owner_pc_floor_status = owner.sees(HAD_ITS_SAY_PC);
    let (deciding, _) = ilse.calls("get_context", json!({}));
    drop((gm, ilse, maren));
    owner.leaves();

    for accepted in [&said, &narrated, &said_again, &gm_said] {
        assert!(accepted.starts_with("Heard by"), "{accepted}");
    }
    assert!(!pose_failed, "The GM poses Ilse's decision");
    assert!(!back.contains("You have had your say"), "{back}");
    assert!(needs(&deciding).is_some(), "{deciding}");
    assert!(!deciding.contains("You have had your say"), "{deciding}");
    for (phase, again, status) in [
        ("GM's floor, Maren", &gm_floor_again, &gm_floor_status),
        (
            "GM's floor, the owner",
            &owner_gm_floor,
            &owner_gm_floor_status,
        ),
    ] {
        assert!(again.contains(NOT_SAID_GM), "{phase}: {again}");
        assert!(status.contains(HAD_ITS_SAY_GM), "{phase}: {status}");
    }
    for (phase, again, status) in [
        ("Ilse's floor, Maren", &pc_floor_again, &pc_floor_status),
        ("Ilse's floor, the GM", &gm_again, &gm_status),
        (
            "Ilse's floor, the owner",
            &owner_pc_floor,
            &owner_pc_floor_status,
        ),
    ] {
        assert!(again.contains(NOT_SAID_PC), "{phase}: {again}");
        assert!(status.contains(HAD_ITS_SAY_PC), "{phase}: {status}");
    }
    for text in [
        &gm_floor_again,
        &gm_floor_status,
        &owner_gm_floor,
        &owner_gm_floor_status,
        &pc_floor_again,
        &pc_floor_status,
        &gm_again,
        &gm_status,
        &owner_pc_floor,
        &owner_pc_floor_status,
    ] {
        assert_eq!(control_words(text), Vec::<&str>::new(), "{text}");
    }
}

/// The floor never stops a table with nobody at its console: each holder's acts carry
/// the scene on, and every seat gets to speak. How many lines each says is the first
/// test's matter; here the holders act soon enough that it shows nothing.
#[test]
fn a_scene_with_talkative_seats_in_every_seat_still_plays_to_its_end() {
    let data = tempfile::tempdir().unwrap();
    let line = "--pc maren --hand-over gm --hand-over garrow --hand-over ilse";
    let mut owner = Owner::launch(data.path(), &args(line));
    let garrow_seat = owner.seat_file("Garrow Teague");
    let gm_seat = owner.seat_file("The GM");
    let ilse_seat = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");
    owner.types("/hand-over maren");
    let maren_seat = owner.seat_file("Maren Esk");
    let said = Said::default();

    // Ilse speaks to the ferryman before each of her decisions; the GM answers her.
    let seats = [
        talks(&garrow_seat, "Garrow", false, &[], &said),
        talks(&maren_seat, "Maren", false, &[], &said),
        talks(&ilse_seat, "Ilse", false, &[1, 1], &said),
        talks(&gm_seat, "GM", true, &[], &said),
    ];
    let started = Instant::now();
    while !seats.iter().all(std::thread::JoinHandle::is_finished) {
        assert!(
            started.elapsed() < PATIENCE,
            "The scene stopped short:\n{}\n{:?}",
            owner.seats(),
            said.lock().unwrap()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let told: Vec<Vec<String>> = seats
        .into_iter()
        .map(|seat| seat.join().expect("Each seat played to the end"))
        .collect();
    owner.leaves();

    for told in &told {
        let last = told.last().unwrap();
        assert!(last.contains(ENDED), "{last}");
    }
    let said = said.lock().unwrap();
    for name in ["GM", "Garrow", "Maren", "Ilse"] {
        assert!(said.contains(&name), "{name} never spoke: {said:?}");
    }
}
