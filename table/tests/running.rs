//! The running table as the owner and an agent session reach it: the `campaign-table`
//! process with the owner typing at its console, and the real `campaign-seat` bridge
//! driven by a scripted MCP client over its socket.

mod support;

use support::play::{Agent, Owner, PATIENCE};

use campaign_table::admission::Client;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

/// A seat file whose bridge reaches the table through a socket that passes every request
/// on, but loses the table's answer to the first speech and the first choice, as a
/// connection broken after the table acted would.
fn losing_first_answers(seat: &Path, folder: &Path) -> PathBuf {
    let mut launch: Value =
        serde_json::from_str(&std::fs::read_to_string(seat).unwrap()).expect("A seat file is JSON");
    let table = PathBuf::from(launch["socket"].as_str().expect("The table's socket"));
    let lossy = folder.join("lossy.sock");
    let listener = UnixListener::bind(&lossy).expect("The lossy socket opens");
    std::thread::spawn(move || {
        let mut lost = Vec::new();
        for client in listener.incoming() {
            let Ok(client) = client else {
                return;
            };
            let mut request = String::new();
            BufReader::new(&client).read_line(&mut request).unwrap();
            let mut answering = UnixStream::connect(&table).expect("The table listens");
            answering.write_all(request.as_bytes()).unwrap();
            answering.shutdown(Shutdown::Write).unwrap();
            let mut answer = Vec::new();
            answering.read_to_end(&mut answer).unwrap();
            let op = serde_json::from_str::<Value>(&request).unwrap()["op"].clone();
            if (op == "speak" || op == "choose") && !lost.contains(&op) {
                lost.push(op);
                continue;
            }
            (&client).write_all(&answer).unwrap();
        }
    });
    launch["socket"] = json!(lossy);
    let file = folder.join("lossy.seat");
    std::fs::write(&file, launch.to_string()).unwrap();
    file
}

/// The number that follows `label` in a seat's view.
fn number_after(view: &str, label: &str) -> u64 {
    let at = view
        .find(label)
        .unwrap_or_else(|| panic!("No {label:?} in:\n{view}"))
        + label.len();
    view[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or_else(|_| panic!("No number after {label:?} in:\n{view}"))
}

#[test]
fn a_retried_speech_or_choice_is_recorded_once_and_gets_its_first_answer() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "garrow", "--hand-over", "ilse"]);
    let seat = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");
    let mut agent = Agent::launch(&seat);
    let (context, _) = agent.calls("get_context", json!({}));
    let words = "Hold the rope steady, ferryman.";
    let speech = json!({"words": words, "heard": number_after(&context, "You have heard ")});
    let choice = json!({"decision": number_after(&context, "(decision "), "option": 1});

    let (said, _) = agent.calls("speak", speech.clone());
    let (said_again, failed_again) = agent.calls("speak", speech);
    let (consequence, _) = agent.calls("choose_option", choice.clone());
    let (chosen_again, failed) = agent.calls("choose_option", choice);
    let owner_saw = owner.sees("Halfway across, the guide rope snaps.");
    let (after, _) = agent.calls("get_context", json!({}));

    assert_eq!(said, "Heard by Garrow Teague, Maren Esk and the GM.");
    assert!(!failed_again, "{said_again}");
    assert_eq!(said_again, said);
    assert!(
        consequence.contains("Halfway across, the guide rope snaps."),
        "{consequence}"
    );
    assert!(!failed, "{chosen_again}");
    assert_eq!(chosen_again, consequence);
    assert_eq!(owner_saw.matches(words).count(), 1, "{owner_saw}");
    assert_eq!(after.matches(words).count(), 1, "{after}");
    assert_eq!(after.matches("guide rope snaps").count(), 1, "{after}");
    owner.leaves();
}

#[test]
fn a_speech_or_choice_retried_after_the_tables_answer_was_lost_is_recorded_once() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "garrow", "--hand-over", "ilse"]);
    let seat = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");
    let mut agent = Agent::launch(&losing_first_answers(&seat, data.path()));
    let (context, _) = agent.calls("get_context", json!({}));
    let words = "Hold the rope steady, ferryman.";
    let speech = json!({"words": words, "heard": number_after(&context, "You have heard ")});
    let choice = json!({"decision": number_after(&context, "(decision "), "option": 1});

    let (lost, unanswered) = agent.calls("speak", speech.clone());
    let (said, failed) = agent.calls("speak", speech);
    let (lost_choice, unanswered_choice) = agent.calls("choose_option", choice.clone());
    let (consequence, failed_choice) = agent.calls("choose_option", choice);
    let owner_saw = owner.sees("Halfway across, the guide rope snaps.");
    let (after, _) = agent.calls("get_context", json!({}));

    assert!(unanswered, "{lost}");
    assert!(lost.contains("The table cannot be reached"), "{lost}");
    assert!(!failed, "{said}");
    assert_eq!(said, "Heard by Garrow Teague, Maren Esk and the GM.");
    assert!(unanswered_choice, "{lost_choice}");
    assert!(!failed_choice, "{consequence}");
    assert!(
        consequence.contains("Halfway across, the guide rope snaps."),
        "{consequence}"
    );
    assert_eq!(owner_saw.matches(words).count(), 1, "{owner_saw}");
    assert_eq!(after.matches(words).count(), 1, "{after}");
    assert_eq!(after.matches("guide rope snaps").count(), 1, "{after}");
    owner.leaves();
}

#[test]
fn an_agent_seat_and_the_owner_play_the_same_running_table_until_the_party_stops() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "garrow", "--hand-over", "ilse"]);
    let seat = owner.seat_file("Ilse Varrow");
    owner.sees("You are playing Garrow Teague.");
    owner.sees("Who can hear you: Ilse Varrow, Maren Esk and the GM.");
    owner.sees("Nothing needs your response now.");
    let mut agent = Agent::launch(&seat);

    let (before, _) = agent.calls("get_context", json!({}));
    let (second, refused_second) = Agent::launch(&seat).calls("get_context", json!({}));
    owner.types("Cross if you must, Ilse. I'll hold the horses.");
    owner.sees("Heard by Ilse Varrow, Maren Esk and the GM.");
    let (consequence, failed) = agent.calls("choose_option", json!({"decision": 1, "option": 1}));
    let owner_sees = owner.sees("Halfway across, the guide rope snaps.");
    let (follow_up, _) = agent.calls("get_context", json!({}));
    owner.types("/stop");
    owner.sees("The party stops here.");
    let (late, refused) = agent.calls("choose_option", json!({"decision": 2, "option": 1}));
    let (after, _) = agent.calls("get_context", json!({}));

    assert!(before.contains("You are playing Ilse Varrow."), "{before}");
    assert!(
        before.contains("Who can hear you: Garrow Teague, Maren Esk and the GM."),
        "{before}"
    );
    assert!(
        before.contains("1. Pay the ferryman and cross tonight."),
        "{before}"
    );
    assert!(refused_second, "{second}");
    assert!(
        second.contains("Another session holds this seat."),
        "{second}"
    );
    assert!(!failed, "{consequence}");
    assert!(
        consequence.contains("Halfway across, the guide rope snaps."),
        "{consequence}"
    );
    assert!(
        owner_sees.contains("Ilse Varrow acts: Pay the ferryman and cross tonight."),
        "{owner_sees}"
    );
    assert!(
        follow_up.contains("Garrow Teague: \"Cross if you must, Ilse. I'll hold the horses.\""),
        "{follow_up}"
    );
    assert!(
        follow_up
            .contains("Needs your response (decision 2): The raft is drifting toward the weir."),
        "{follow_up}"
    );
    assert!(refused, "{late}");
    assert!(after.contains("The party stops here."), "{after}");
    assert!(after.contains("The scene has ended."), "{after}");
    owner.leaves();
}

#[test]
fn quitting_while_a_seat_is_handed_over_says_what_it_leaves_open_and_quitting_again_leaves() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "garrow", "--hand-over", "ilse"]);
    let seat = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");
    let mut agent = Agent::launch(&seat);
    let (joined, failed) = agent.calls("get_context", json!({}));
    assert!(!failed, "{joined}");

    owner.types("/quit");
    let told = owner.sees(support::QUIT_AGAIN);
    let (still, unreachable) = agent.calls("get_context", json!({}));
    assert!(owner.runs(), "The table closed at the first /quit:\n{told}");
    owner.types("/quit");
    owner.closes();
    let (after, closed) = agent.calls("get_context", json!({}));

    for words in [
        "Quitting leaves the scene where it is",
        "stays open, waiting for the table",
        "`/stop` ends the scene for the party",
    ] {
        assert!(told.contains(words), "{words:?} in:\n{told}");
    }
    assert!(!unreachable, "{still}");
    assert!(still.contains("You are playing Ilse Varrow."), "{still}");
    assert!(closed, "{after}");
    assert!(after.contains("The table cannot be reached"), "{after}");
}

#[test]
fn quitting_with_no_seat_handed_over_or_after_the_party_stops_leaves_at_once() {
    let data = tempfile::tempdir().unwrap();
    let mut alone = Owner::launch(data.path(), &["--pc", "garrow"]);
    alone.sees("Nothing needs your response now.");
    alone.types("/quit");
    alone.closes();

    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "garrow", "--hand-over", "ilse"]);
    let seat = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");
    let mut agent = Agent::launch(&seat);
    let (joined, failed) = agent.calls("get_context", json!({}));
    assert!(!failed, "{joined}");
    owner.types("/stop");
    owner.sees("The party stops here.");
    owner.types("/quit");
    owner.closes();
}

#[test]
fn a_line_between_two_quits_means_the_second_says_again_what_quitting_leaves_open() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "garrow", "--hand-over", "ilse"]);
    let seat = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");
    let mut agent = Agent::launch(&seat);
    let (joined, failed) = agent.calls("get_context", json!({}));
    assert!(!failed, "{joined}");

    owner.types("/quit");
    owner.sees(support::QUIT_AGAIN);
    owner.types("/seats");
    owner.sees("Seats (only you see this):");
    owner.types("/quit");
    let again = owner.sees(support::QUIT_AGAIN);
    // The table still answers a seat after the second explanation, so it did not leave.
    let (still, unreachable) = agent.calls("get_context", json!({}));
    assert!(!unreachable, "{still}");
    assert!(
        owner.runs(),
        "The table closed at the /quit after /seats:\n{again}"
    );
    owner.types("/quit");
    owner.closes();
}

#[test]
fn the_seat_rejoins_after_the_table_restarts_and_answers_the_follow_up_it_left_open() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "garrow", "--hand-over", "ilse"]);
    let seat = owner.seat_file("Ilse Varrow");
    let mut agent = Agent::launch(&seat);
    agent.calls("choose_option", json!({"decision": 1, "option": 2}));
    owner.sees("torches gather on the far bank");
    owner.leaves();

    let (closed, unreachable) = agent.calls("get_context", json!({}));
    let mut owner = Owner::launch(data.path(), &["--pc", "garrow"]);
    let relaunched = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");
    let (rejoined, failed) = agent.calls("get_context", json!({}));
    let (answer, _) = agent.calls("choose_option", json!({"decision": 2, "option": 1}));
    let owner_sees = owner.sees("The scene has ended.");

    assert!(unreachable, "{closed}");
    assert!(closed.contains("The table cannot be reached"), "{closed}");
    assert_eq!(relaunched, seat);
    assert!(!failed, "{rejoined}");
    assert!(
        rejoined.contains("Needs your response (decision 2): The horn sounds again."),
        "{rejoined}"
    );
    assert!(
        answer.contains("The ferryman grumbles but takes her silver."),
        "{answer}"
    );
    assert!(
        owner_sees.contains("Ilse Varrow acts: Cross on the ferry now."),
        "{owner_sees}"
    );
    owner.leaves();
}

/// The decision number in a seat's status, if something needs its response.
fn needs(text: &str) -> Option<u64> {
    let at = text.find("Needs your response (decision ")? + "Needs your response (decision ".len();
    let digits: String = text[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The GM's preparation note that starts with `label`.
fn note<'a>(text: &'a str, label: &str) -> &'a str {
    let at = text
        .find(label)
        .unwrap_or_else(|| panic!("No note {label:?} in:\n{text}"))
        + label.len();
    text[at..].lines().next().unwrap()
}

/// A scripted GM: it reads its seat, poses each decision and narrates what follows in
/// words of its own, and otherwise waits for the table. What each wait returned.
fn play_gm(gm: Agent) -> Vec<String> {
    play_gm_answered(gm).0
}

/// [`play_gm`], with the table's answer to each of the GM's responses too.
fn play_gm_answered(mut gm: Agent) -> (Vec<String>, Vec<String>) {
    let (mut seen, _) = gm.calls("get_context", json!({}));
    let mut woken = Vec::new();
    let mut answers = Vec::new();
    while !seen.contains("The scene has ended.") {
        if let Some(decision) = needs(&seen) {
            let (answer, failed) = if seen.contains("Pose the decision to Ilse Varrow.") {
                let question = note(&seen, "A question for Ilse Varrow: ");
                gm.calls(
                    "pose_choice",
                    json!({"decision": decision, "question": format!("The GM asks: {question}")}),
                )
            } else {
                let follows = note(&seen, "What follows: ");
                gm.calls(
                    "narrate_outcome",
                    json!({"decision": decision, "words": format!("The GM tells: {follows}")}),
                )
            };
            assert!(!failed, "{answer}");
            answers.push(answer);
        }
        let (returned, failed) = gm.calls("wait_for_event", json!({}));
        assert!(!failed, "{returned}");
        woken.push(returned.clone());
        seen = returned;
    }
    (woken, answers)
}

/// A scripted PC: it answers each decision with the next of `options` and otherwise
/// waits for the table, until the scene ends. What each wait returned.
fn play_pc(pc: &mut Agent, options: &[u64]) -> Vec<String> {
    let mut options = options.iter();
    let (mut seen, _) = pc.calls("get_context", json!({}));
    let mut woken = Vec::new();
    while !seen.contains("The scene has ended.") {
        if let Some(decision) = needs(&seen) {
            let option = options.next().expect("An option for each decision");
            let (answer, failed) = pc.calls(
                "choose_option",
                json!({"decision": decision, "option": option}),
            );
            assert!(!failed, "{answer}");
        }
        let (returned, failed) = pc.calls("wait_for_event", json!({}));
        assert!(!failed, "{returned}");
        woken.push(returned.clone());
        seen = returned;
    }
    woken
}

/// What the table tells each seat when the scene ends.
const NOTHING_TO_WAIT_FOR: &str = "The scene has ended. There is nothing more to wait for.";

#[test]
fn when_the_scene_ends_every_seat_is_told_there_is_nothing_more_to_wait_for() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(
        data.path(),
        &[
            "--pc",
            "maren",
            "--hand-over",
            "gm",
            "--hand-over",
            "ilse",
            "--hand-over",
            "garrow",
        ],
    );
    let garrow_seat = owner.seat_file("Garrow Teague");
    let gm_seat = owner.seat_file("The GM");
    let ilse_seat = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");

    // Garrow has no decision in this scene: he waits until the scene ends, then once more.
    let garrow = std::thread::spawn(move || {
        let mut garrow = Agent::launch(&garrow_seat);
        let woken = play_pc(&mut garrow, &[]);
        let (again, failed) = garrow.calls("wait_for_event", json!({}));
        assert!(!failed, "{again}");
        (woken, again)
    });
    let gm = std::thread::spawn(move || play_gm_answered(Agent::launch(&gm_seat)));
    let ilse = std::thread::spawn(move || play_pc(&mut Agent::launch(&ilse_seat), &[2, 1]));
    owner.sees("The scene has ended.");
    let (gm_woken, gm_answers) = gm.join().expect("The GM played through");
    let ilse_woken = ilse.join().expect("Ilse played through");
    let (garrow_woken, garrow_again) = garrow.join().expect("Garrow waited it out");

    let ending = gm_answers.last().expect("The GM narrated the ending");
    assert!(ending.contains(NOTHING_TO_WAIT_FOR), "{ending}");
    for (seat, last) in [
        ("The GM", gm_woken.last()),
        ("Ilse", ilse_woken.last()),
        ("Garrow", garrow_woken.last()),
        ("Garrow, waiting again", Some(&garrow_again)),
    ] {
        let last = last.unwrap_or_else(|| panic!("{seat} was never woken"));
        assert!(last.contains(NOTHING_TO_WAIT_FOR), "{seat}:\n{last}");
    }
    owner.leaves();
}

#[test]
fn an_agent_gm_and_an_agent_pc_play_the_scene_through_on_the_tables_events_alone() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(
        data.path(),
        &["--pc", "garrow", "--hand-over", "gm", "--hand-over", "ilse"],
    );
    let gm_seat = owner.seat_file("The GM");
    let ilse_seat = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");

    let gm = std::thread::spawn(move || play_gm(Agent::launch(&gm_seat)));
    let ilse = std::thread::spawn(move || play_pc(&mut Agent::launch(&ilse_seat), &[2, 1]));
    let owner_sees = owner.sees("The scene has ended.");
    let gm_woken = gm.join().expect("The GM played through");
    let ilse_woken = ilse.join().expect("Ilse played through");

    assert!(
        owner_sees.contains("Ilse Varrow acts: Refuse, and keep watch"),
        "{owner_sees}"
    );
    assert!(
        owner_sees.contains("The GM tells: Ilse settles beneath the alders to watch."),
        "{owner_sees}"
    );
    assert!(
        owner_sees.contains("Ilse Varrow acts: Cross on the ferry now."),
        "{owner_sees}"
    );
    assert!(
        owner_sees.contains("The GM tells: The ferryman grumbles but takes her silver."),
        "{owner_sees}"
    );
    for woken in gm_woken.iter().chain(&ilse_woken) {
        assert!(
            woken.contains("New at the table:")
                || woken.contains("Needs your response")
                || woken.contains("The scene has ended."),
            "A wait returned with nothing for its seat:\n{woken}"
        );
    }
    assert!(gm_woken.len() <= 6, "{gm_woken:#?}");
    assert!(ilse_woken.len() <= 6, "{ilse_woken:#?}");
    assert!(
        ilse_woken
            .iter()
            .any(|woken| woken.contains("The GM asks: The horn sounds again.")),
        "{ilse_woken:#?}"
    );
    owner.leaves();
}

#[test]
fn a_cancelled_wait_gets_no_answer_and_the_table_lets_it_go() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "ilse", "--hand-over", "garrow"]);
    let seat = owner.seat_file("Garrow Teague");
    owner.sees("Needs your response (decision 1)");
    let mut agent = Agent::launch(&seat);
    agent.calls("get_context", json!({}));

    agent.next += 1;
    let waiting = agent.next;
    agent.sends(
        json!({"jsonrpc": "2.0", "id": waiting, "method": "tools/call",
        "params": {"name": "wait_for_event", "arguments": {}}}),
    );
    let held = owner.until_seats("Garrow Teague: handed over, held by a session: waiting");
    agent.sends(
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
        "params": {"requestId": waiting, "reason": "The user stopped it."}}),
    );
    let let_go = owner.until_seats("Garrow Teague: handed over, held by a session: connected");
    owner.types("Garrow, hold the horses.");
    owner.sees("Heard by Garrow Teague, Maren Esk and the GM.");
    let (heard, _) = agent.calls("get_context", json!({}));
    let pong = agent.request("ping", json!({}));

    assert!(held.contains("waiting for the table"), "{held}");
    assert!(let_go.contains("connected"), "{let_go}");
    assert!(heard.contains("Garrow, hold the horses."), "{heard}");
    assert_eq!(pong["result"], json!({}));
    agent.requests = None;
    let started = Instant::now();
    while agent.bridge.try_wait().unwrap().is_none() {
        assert!(
            started.elapsed() < PATIENCE,
            "The bridge outlived its input"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    owner.leaves();
}

#[test]
fn a_client_that_quits_by_terminating_its_tool_server_tells_the_owner_its_session_ended() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "ilse", "--hand-over", "garrow"]);
    let seat = owner.seat_file("Garrow Teague");
    owner.sees("Needs your response (decision 1)");
    let mut agent = Agent::launch(&seat);
    agent.calls("get_context", json!({}));

    // Codex 0.177.4 quits by sending its tool server SIGTERM, its input still open.
    signal(&agent, "-TERM");
    let told = owner.sees("stay as they are.");
    let (after, refused) = Agent::launch(&seat).calls("get_context", json!({}));

    assert!(
        told.contains("Only you see this: Garrow Teague's session has ended."),
        "{told}"
    );
    assert!(!refused, "The next session may claim the seat: {after}");
    owner.leaves();
}

#[test]
fn a_client_that_ends_its_tool_servers_input_as_it_terminates_it_tells_the_owner_too() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "ilse", "--hand-over", "garrow"]);
    let seat = owner.seat_file("Garrow Teague");
    owner.sees("Needs your response (decision 1)");
    let mut agent = Agent::launch(&seat);
    agent.calls("get_context", json!({}));

    // Codex 0.179.0 quits by closing its tool server's input as it sends it SIGTERM. The
    // bridge is stopped meanwhile, so that it finds both at once.
    signal(&agent, "-STOP");
    agent.requests = None;
    signal(&agent, "-TERM");
    signal(&agent, "-CONT");
    let told = owner.sees("stay as they are.");
    let (after, refused) = Agent::launch(&seat).calls("get_context", json!({}));

    assert!(
        told.contains("Only you see this: Garrow Teague's session has ended."),
        "{told}"
    );
    assert!(!refused, "The next session may claim the seat: {after}");
    owner.leaves();
}

#[test]
fn a_client_that_ends_while_it_waits_is_told_of_once_as_ended() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "ilse", "--hand-over", "garrow"]);
    let seat = owner.seat_file("Garrow Teague");
    owner.sees("Needs your response (decision 1)");

    // A client that is killed closes its tool server's input; one that quits as Codex
    // 0.179.0 does sends it SIGTERM as well.
    for terminated in [false, true] {
        let mut agent = Agent::launch(&seat);
        agent.calls("get_context", json!({}));
        agent.sends(json!({"jsonrpc": "2.0", "id": 99, "method": "tools/call",
            "params": {"name": "wait_for_event", "arguments": {}}}));
        owner.until_seats("Garrow Teague: handed over, held by a session: waiting");
        if terminated {
            signal(&agent, "-STOP");
            agent.requests = None;
            signal(&agent, "-TERM");
            signal(&agent, "-CONT");
        }
        support::free::ends(agent);
        owner.sees("Only you see this: Garrow Teague's session has ended.");
        owner.until_seats("Garrow Teague: handed over, no session holds it yet");
    }

    let told = owner.everything();
    assert_eq!(
        told.matches("Only you see this: Garrow Teague's").count(),
        2,
        "One notice for each of the two clients that ended:\n{told}"
    );
    assert!(!told.contains("stopped waiting"), "{told}");
    owner.leaves();
}

/// A seat file whose bridge reaches the table through a socket that passes on every request
/// and answer, but gives the table a wait only once the session has left, as a wait still on
/// its way when the client ends arrives. Beside the file, what tells of each wait sent.
fn waits_arrive_after_leaving(seat: &Path, folder: &Path) -> (PathBuf, mpsc::Receiver<()>) {
    let mut launch: Value =
        serde_json::from_str(&std::fs::read_to_string(seat).unwrap()).expect("A seat file is JSON");
    let table = PathBuf::from(launch["socket"].as_str().expect("The table's socket"));
    let late = folder.join("late.sock");
    let listener = UnixListener::bind(&late).expect("The late socket opens");
    let left = Arc::new((Mutex::new(false), Condvar::new()));
    let (sending, sent) = mpsc::channel();
    std::thread::spawn(move || {
        for client in listener.incoming() {
            let Ok(mut client) = client else {
                return;
            };
            let (table, left, sending) = (table.clone(), left.clone(), sending.clone());
            std::thread::spawn(move || {
                let mut request = String::new();
                BufReader::new(&client).read_line(&mut request).unwrap();
                let op = serde_json::from_str::<Value>(&request).unwrap()["op"].clone();
                let (gone, told) = &*left;
                if op == "wait" {
                    let _ = sending.send(());
                    drop(
                        told.wait_while(gone.lock().unwrap(), |gone| !*gone)
                            .unwrap(),
                    );
                }
                let mut answering = UnixStream::connect(&table).expect("The table listens");
                answering.write_all(request.as_bytes()).unwrap();
                answering.shutdown(Shutdown::Write).unwrap();
                let mut answer = Vec::new();
                answering.read_to_end(&mut answer).unwrap();
                if op == "leave" {
                    *gone.lock().unwrap() = true;
                    told.notify_all();
                }
                // A bridge that let go of its request reads no answer.
                let _ = client.write_all(&answer);
            });
        }
    });
    launch["socket"] = json!(late);
    let seat = folder.join("late.seat");
    std::fs::write(&seat, launch.to_string()).unwrap();
    (seat, sent)
}

#[test]
fn a_client_that_ends_as_it_starts_to_wait_is_told_of_once_and_does_not_join_again() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "ilse", "--hand-over", "garrow"]);
    let seat = owner.seat_file("Garrow Teague");
    owner.sees("Needs your response (decision 1)");
    let (seat, sent) = waits_arrive_after_leaving(&seat, data.path());
    let mut agent = Agent::launch(&seat);
    agent.calls("get_context", json!({}));

    agent.sends(json!({"jsonrpc": "2.0", "id": 99, "method": "tools/call",
        "params": {"name": "wait_for_event", "arguments": {}}}));
    sent.recv_timeout(PATIENCE).expect("The wait is on its way");
    support::free::ends(agent);
    owner.sees("Only you see this: Garrow Teague's session has ended.");
    owner.until_seats("Garrow Teague: handed over, no session holds it yet");
    let told = owner.everything();
    owner.leaves();
    let calls = campaign_table::waits::read(
        &data
            .path()
            .join("campaign-unfolded/original-scene.waits.jsonl"),
    )
    .unwrap();

    assert_eq!(
        told.matches("Only you see this: Garrow Teague's").count(),
        1,
        "{told}"
    );
    // The session read its seat and left it. A second session would be one that joined again.
    assert!(calls.iter().any(|call| call.client_ended()), "{calls:#?}");
    assert!(calls.iter().all(|call| call.session == 1), "{calls:#?}");
}

/// Send `agent`'s bridge the signal that `kill` calls `name`.
fn signal(agent: &Agent, name: &str) {
    let sent = Command::new("kill")
        .args([name, &agent.bridge.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success(), "kill {name} failed: {sent}");
}

/// Claude Code's stand-in on the owner's PATH: it answers the version and sign-in status
/// calls from files beside it, as `claude` documents them, and records how a session was
/// started. A session started while `limit` is beside it runs until `reached` appears
/// there, then stops at a simulated usage limit. It starts no model turn.
fn claude_stand_in() -> String {
    format!(
        r#"#!/bin/sh
here=$(dirname "$0")
case "$1" in
  --version) echo "{version}" ;;
  auth)
    printf '{{"loggedIn": %s, "authMethod": "claude.ai", "apiProvider": "firstParty", "configDirectory": "%s"}}\n' \
      "$(cat "$here/logged-in")" "$CLAUDE_CONFIG_DIR"
    [ "$(cat "$here/logged-in")" = true ] ;;
  *) printf '%s\n' "$@" > "$(dirname "$0")/../home/session-args"; env > "$(dirname "$0")/../home/session-env"; pwd > "$(dirname "$0")/../home/session-cwd"
     echo started >> "$(dirname "$0")/../home/session-starts"
     if [ -e "$here/limit" ]; then
       while [ ! -e "$here/reached" ]; do sleep 0.02; done
       echo "Claude usage limit reached. Your limit resets at 3pm." >&2
       exit 1
     fi ;;
esac
"#,
        version = support::version_line(Client::ClaudeCode)
    )
}

/// A machine with Claude Code's stand-in signed in, and an API key in the owner's shell.
struct Machine {
    dir: support::Scratch,
}

impl Machine {
    fn new() -> Self {
        let dir = support::Scratch::new();
        for folder in ["bin", "home", "share"] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        support::install_script(&dir.path().join("bin/claude"), &claude_stand_in());
        let machine = Self { dir };
        machine.signed_in(true);
        machine
    }

    fn signed_in(&self, signed_in: bool) {
        std::fs::write(self.path("bin/logged-in"), signed_in.to_string()).unwrap();
    }

    fn path(&self, path: &str) -> PathBuf {
        self.dir.path().join(path)
    }

    fn env(&self) -> Vec<(&'static str, PathBuf)> {
        vec![
            (
                "PATH",
                PathBuf::from(format!("{}:/usr/bin:/bin", self.path("bin").display())),
            ),
            ("HOME", self.path("home")),
            ("ANTHROPIC_API_KEY", PathBuf::from("sk-not-a-key")),
        ]
    }

    /// The owner's whole environment on this machine, with the table's data folder.
    fn owners_env(&self) -> Vec<(&'static str, PathBuf)> {
        let mut env = self.env();
        env.push(("XDG_DATA_HOME", self.path("share")));
        env
    }

    /// Run one of the table's programs on this machine: whether it succeeded, and what it
    /// wrote to standard error.
    fn runs(&self, program: &str, args: &[&str]) -> (bool, String) {
        let out = Command::new(program)
            .args(args)
            .env("XDG_DATA_HOME", self.path("share"))
            .envs(self.env())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }
}

#[test]
fn the_owner_starts_a_seats_claude_code_session_and_a_lost_sign_in_leaves_its_decision_open() {
    let machine = Machine::new();
    let mut owner = Owner::launch_in(
        &["--seat", "garrow", "--hand-over", "ilse=claude"],
        machine.owners_env(),
    );
    owner.sees(&format!(
        "Claude Code ({}): not ready",
        campaign_table::admission::pin(Client::ClaudeCode).version
    ));
    owner.sees("campaign-table --confirm-no-extra-usage claude");
    owner.sees("Ilse Varrow's seat is handed over to Claude Code.");
    owner.sees("Start its Claude Code session in a terminal of its own:\n");
    let launch = owner.sees("\n");
    let seat = PathBuf::from(launch.trim().split_once("--launch ").unwrap().1);
    owner.sees("Nothing needs your response now.");
    let launcher = env!("CARGO_BIN_EXE_campaign-seat");
    let seat_arg = seat.to_str().unwrap();

    let (unconfirmed, why) = machine.runs(launcher, &["--launch", seat_arg]);
    let (recorded, _) = machine.runs(
        env!("CARGO_BIN_EXE_campaign-table"),
        &["--confirm-no-extra-usage", "claude"],
    );
    let (checked, said) = machine.runs(
        env!("CARGO_BIN_EXE_campaign-table"),
        &["--record-client-check", "claude"],
    );
    assert!(checked, "{said}");
    let (started, failure) = machine.runs(launcher, &["--launch", seat_arg]);
    let folder = std::fs::read_to_string(machine.path("home/session-cwd")).unwrap();
    let folder = PathBuf::from(folder.trim());
    let mcp: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap()).unwrap();
    let mut session = Agent::admitted(&seat);
    let (deciding, _) = session.calls("get_context", json!({}));
    // Its sign-in lapses mid-decision: the client stops, and its tool server's input ends.
    session.requests = None;
    owner.sees("Ilse Varrow's session has ended.");
    let advice = owner.sees("> ");
    let let_go = owner.until_seats(
        "Ilse Varrow: handed over to Claude Code on claude-opus-5-6 at high effort, no session holds it yet",
    );
    machine.signed_in(false);
    let (relaunched, lapsed) = machine.runs(launcher, &["--launch", seat_arg]);
    machine.signed_in(true);
    let (resumed, _) = Agent::admitted(&seat).calls("get_context", json!({}));

    assert!(
        launch.trim().ends_with(&format!("--launch {seat_arg}")),
        "{launch}"
    );
    assert!(!unconfirmed, "{why}");
    assert!(
        why.contains("Claude Code may not play Ilse Varrow now; nothing was started."),
        "{why}"
    );
    assert!(recorded);
    assert!(started, "{failure}");
    let args = std::fs::read_to_string(machine.path("home/session-args")).unwrap();
    // The session names its tool server's file from the seat's folder, where it runs.
    assert!(args.contains("--mcp-config\nmcp.json\n"), "{args}");
    let session_env = std::fs::read_to_string(machine.path("home/session-env")).unwrap();
    assert!(!session_env.contains("ANTHROPIC_API_KEY"), "{session_env}");
    assert!(
        folder.ends_with("campaign-unfolded/original-scene.seats/ilse-1"),
        "{}",
        folder.display()
    );
    assert_eq!(mcp["mcpServers"]["campaign-seat"]["command"], launcher);
    assert_eq!(
        mcp["mcpServers"]["campaign-seat"]["args"],
        json!(["--seat", seat_arg])
    );
    assert!(
        deciding.contains("Needs your response (decision 1)"),
        "{deciding}"
    );
    assert!(let_go.contains("no session holds it yet"), "{let_go}");
    // The owner is told how to go on after a lost sign-in: sign the seats' home in again,
    // then resume the same session.
    let home = machine.path("share/campaign-unfolded/clients/claude");
    let sign_in = format!(
        "If it lost its sign-in, sign the seats' home in again: CLAUDE_CONFIG_DIR={} claude \
         auth login",
        home.display()
    );
    let signing_in = advice
        .find(&sign_in)
        .unwrap_or_else(|| panic!("No {sign_in:?} in:\n{advice}"));
    let resuming = advice
        .find(&format!("--resume {seat_arg}"))
        .unwrap_or_else(|| panic!("No --resume in:\n{advice}"));
    assert!(
        signing_in < resuming,
        "Sign in first, then resume:\n{advice}"
    );
    assert!(
        advice.contains(
            "The launcher's sign-in check cannot tell a sign-in the provider no longer accepts"
        ),
        "{advice}"
    );
    assert!(!relaunched, "{lapsed}");
    assert!(
        lapsed.contains("The seats' Claude Code home is not signed in."),
        "{lapsed}"
    );
    assert!(lapsed.contains("claude auth login"), "{lapsed}");
    assert!(
        resumed.contains("Needs your response (decision 1)"),
        "The decision waits, unchanged: {resumed}"
    );
    assert!(!resumed.contains("acts:"), "{resumed}");
    owner.leaves();
}

#[test]
fn a_session_stopped_at_its_usage_limit_leaves_its_decision_open_and_moves_to_no_paid_route() {
    let machine = Machine::new();
    std::fs::write(machine.path("bin/limit"), "").unwrap();
    let mut owner = Owner::launch_in(
        &["--seat", "garrow", "--hand-over", "ilse=claude"],
        machine.owners_env(),
    );
    owner.sees("Start its Claude Code session in a terminal of its own:\n");
    let seat = PathBuf::from(owner.sees("\n").trim().split_once("--launch ").unwrap().1);
    owner.sees("Nothing needs your response now.");
    let (recorded, _) = machine.runs(
        env!("CARGO_BIN_EXE_campaign-table"),
        &["--confirm-no-extra-usage", "claude"],
    );
    let (checked, said) = machine.runs(
        env!("CARGO_BIN_EXE_campaign-table"),
        &["--record-client-check", "claude"],
    );
    assert!(checked, "{said}");
    let launcher = Command::new(env!("CARGO_BIN_EXE_campaign-seat"))
        .args(["--launch", seat.to_str().unwrap()])
        .env("XDG_DATA_HOME", machine.path("share"))
        .envs(machine.env())
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while !machine.path("home/session-starts").exists() {
        assert!(started.elapsed() < PATIENCE, "The session never started");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut session = Agent::admitted(&seat);
    let (deciding, _) = session.calls("get_context", json!({}));

    // The client reaches its usage limit and stops, and its tool server's input ends.
    std::fs::write(machine.path("bin/reached"), "").unwrap();
    let stopped = launcher.wait_with_output().unwrap();
    session.requests = None;
    let told = owner.sees("stay as they are.");
    let advice = owner.sees("> ");
    let seats = owner.until_seats(
        "Ilse Varrow: handed over to Claude Code on claude-opus-5-6 at high effort, no session holds it yet",
    );
    let (after, _) = Agent::admitted(&seat).calls("get_context", json!({}));

    assert!(recorded);
    assert!(!stopped.status.success());
    assert!(
        String::from_utf8_lossy(&stopped.stderr).contains("Claude usage limit reached."),
        "The owner sees the client's own words in its terminal"
    );
    assert!(
        deciding.contains("Needs your response (decision 1)"),
        "{deciding}"
    );
    assert_eq!(after, deciding, "The table is as the session left it");
    assert!(
        told.contains("Only you see this: Ilse Varrow's session has ended."),
        "{told}"
    );
    assert!(
        advice.contains(
            "If Claude Code stopped at a usage limit, nothing switched to a paid route: go \
             on with the same session once the limit resets."
        ),
        "{advice}"
    );
    assert!(advice.contains("--resume"), "{advice}");
    assert!(seats.contains("no session holds it yet"), "{seats}");
    let starts = std::fs::read_to_string(machine.path("home/session-starts")).unwrap();
    assert_eq!(
        starts, "started\n",
        "Nothing started another session in its place"
    );
    let session_env = std::fs::read_to_string(machine.path("home/session-env")).unwrap();
    let runtime = session_env
        .lines()
        .find_map(|line| line.strip_prefix("XDG_RUNTIME_DIR="))
        .expect("The session had a runtime folder");
    assert!(
        runtime.starts_with("/tmp/seat-") && !Path::new(runtime).exists(),
        "The launcher left the ended session's runtime folder {runtime}"
    );
    for paid in [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "ANTHROPIC_BASE_URL",
    ] {
        assert!(!session_env.contains(paid), "{paid}: {session_env}");
    }
    owner.leaves();
}
