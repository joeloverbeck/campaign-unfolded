//! The running table as the owner and an agent session reach it: the `campaign-table`
//! process with the owner typing at its console, and the real `campaign-seat` bridge
//! driven by a scripted MCP client over its socket.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);

/// The owner at a running table: what they type, and everything the table has shown them.
struct Owner {
    table: Child,
    typing: ChildStdin,
    shown: Arc<Mutex<String>>,
    /// How much of what was shown has been read.
    read: usize,
}

impl Owner {
    fn launch(data: &Path, args: &[&str]) -> Self {
        let mut table = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
            .args(args)
            .env("XDG_DATA_HOME", data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("The table starts");
        let typing = table.stdin.take().unwrap();
        let mut output = table.stdout.take().unwrap();
        let shown = Arc::new(Mutex::new(String::new()));
        let filling = shown.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(read) = output.read(&mut chunk) {
                if read == 0 {
                    break;
                }
                filling
                    .lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(&chunk[..read]));
            }
        });
        Self {
            table,
            typing,
            shown,
            read: 0,
        }
    }

    fn types(&mut self, line: &str) {
        writeln!(self.typing, "{line}").unwrap();
        self.typing.flush().unwrap();
    }

    /// Wait until the table shows `text` after what was already read: what it showed up
    /// to and including `text`.
    fn sees(&mut self, text: &str) -> String {
        let started = Instant::now();
        loop {
            let shown = self.shown.lock().unwrap().clone();
            if let Some(at) = shown[self.read..].find(text) {
                let seen = shown[self.read..self.read + at + text.len()].to_owned();
                self.read += at + text.len();
                return seen;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The owner never saw {text:?} after:\n{}",
                &shown[self.read..]
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The file an agent session's bridge is launched with, as the table showed it for
    /// the PC `name`.
    fn seat_file(&mut self, name: &str) -> PathBuf {
        self.sees(&format!("{name}'s seat is handed over."));
        self.sees("campaign-seat --seat ");
        PathBuf::from(self.sees("\n").trim())
    }

    /// Ask who plays each seat until the owner's diagnostics show `text`: the last answer.
    fn until_seats(&mut self, text: &str) -> String {
        let started = Instant::now();
        loop {
            self.types("/seats");
            self.sees("Seats (only you see this):");
            let seats = self.sees("> ");
            if seats.contains(text) {
                return seats;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The owner never saw {text:?} in:\n{seats}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The owner leaves the table, which closes.
    fn leaves(mut self) {
        self.types("/quit");
        let ended = self.table.wait().unwrap();
        assert!(ended.success(), "{ended}");
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        let _ = self.table.kill();
        let _ = self.table.wait();
    }
}

/// A scripted MCP client running the real bridge for one seat, as Claude Code or Codex
/// would launch it.
struct Agent {
    bridge: Child,
    requests: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
    next: u64,
}

impl Agent {
    fn launch(seat: &Path) -> Self {
        let mut bridge = Command::new(env!("CARGO_BIN_EXE_campaign-seat"))
            .arg("--seat")
            .arg(seat)
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("The bridge starts");
        let requests = bridge.stdin.take();
        let answers = BufReader::new(bridge.stdout.take().unwrap());
        let mut agent = Self {
            bridge,
            requests,
            answers,
            next: 0,
        };
        let initialized = agent.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "scripted", "version": "0"}
            }),
        );
        assert_eq!(initialized["result"]["protocolVersion"], "2025-11-25");
        agent.sends(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        agent
    }

    /// Send one message, answered or not.
    fn sends(&mut self, message: Value) {
        let requests = self.requests.as_mut().expect("The bridge's input is open");
        writeln!(requests, "{message}").unwrap();
        requests.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let message =
            json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        self.sends(message);
        let mut line = String::new();
        self.answers.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).expect("One JSON-RPC message a line");
        assert_eq!(answer["id"], self.next, "{answer}");
        answer
    }

    /// Call `tool`: its text, and whether the tool reported an error.
    fn calls(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let answer = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        let result = &answer["result"];
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("Text content: {answer}"))
            .to_owned();
        (text, result["isError"] == true)
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.bridge.kill();
        let _ = self.bridge.wait();
    }
}

#[test]
fn an_agent_seat_and_the_owner_play_the_same_running_table_until_the_party_stops() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--pc", "garrow", "--hand-over", "ilse"]);
    let seat = owner.seat_file("Ilse Varrow");
    owner.sees("You are playing Garrow Teague.");
    owner.sees("Who can hear you: Ilse Varrow and the GM.");
    owner.sees("Nothing needs your response now.");
    let mut agent = Agent::launch(&seat);

    let (before, _) = agent.calls("get_context", json!({}));
    let (second, refused_second) = Agent::launch(&seat).calls("get_context", json!({}));
    owner.types("Cross if you must, Ilse. I'll hold the horses.");
    owner.sees("Heard by Ilse Varrow and the GM.");
    let (consequence, failed) = agent.calls("choose_option", json!({"decision": 1, "option": 1}));
    let owner_sees = owner.sees("Halfway across, the guide rope snaps.");
    let (follow_up, _) = agent.calls("get_context", json!({}));
    owner.types("/stop");
    owner.sees("The party stops here.");
    let (late, refused) = agent.calls("choose_option", json!({"decision": 2, "option": 1}));
    let (after, _) = agent.calls("get_context", json!({}));

    assert!(before.contains("You are playing Ilse Varrow."), "{before}");
    assert!(
        before.contains("Who can hear you: Garrow Teague and the GM."),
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
fn play_gm(mut gm: Agent) -> Vec<String> {
    let (mut seen, _) = gm.calls("get_context", json!({}));
    let mut woken = Vec::new();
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
        }
        let (returned, failed) = gm.calls("wait_for_event", json!({}));
        assert!(!failed, "{returned}");
        woken.push(returned.clone());
        seen = returned;
    }
    woken
}

/// A scripted PC: it answers each decision with the next of `options` and otherwise
/// waits for the table. What each wait returned.
fn play_pc(mut pc: Agent, options: &[u64]) -> Vec<String> {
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

#[test]
fn an_agent_gm_and_an_agent_pc_play_the_scene_through_on_the_tables_events_alone() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(
        data.path(),
        &["--pc", "garrow", "--hand-over", "gm", "--hand-over", "ilse"],
    );
    let gm_seat = owner.seat_file("the GM");
    let ilse_seat = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");

    let gm = std::thread::spawn(move || play_gm(Agent::launch(&gm_seat)));
    let ilse = std::thread::spawn(move || play_pc(Agent::launch(&ilse_seat), &[2, 1]));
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
    owner.sees("Heard by Garrow Teague and the GM.");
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
