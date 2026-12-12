//! The running table as the owner and an agent session reach it: the `campaign-table`
//! process with the owner typing at its console, and the real `campaign-seat` bridge
//! driven by a scripted MCP client over its socket.

mod support;

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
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
        Self::launch_with(data, args, &[])
    }

    /// Launch the table with `env` over the owner's environment.
    fn launch_with(data: &Path, args: &[&str], env: &[(&str, &Path)]) -> Self {
        let mut table = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
            .args(args)
            .env("XDG_DATA_HOME", data)
            .envs(env.iter().copied())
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

    /// The file the stand-in's bridge is launched with, as the table showed it for the
    /// PC `name`.
    fn seat_file(&mut self, name: &str) -> PathBuf {
        self.sees(&format!("{name}'s seat is handed over"));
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
    /// The stand-in's bridge, as the owner starts it by hand.
    fn launch(seat: &Path) -> Self {
        let mut bridge = Command::new(env!("CARGO_BIN_EXE_campaign-seat"));
        bridge
            .arg("--seat")
            .arg(seat)
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID");
        Self::start(bridge)
    }

    /// The bridge of a client's seat, as its session starts it from the profile its
    /// launcher wrote.
    fn admitted(seat: &Path) -> Self {
        Self::start(support::profile_server(seat))
    }

    fn start(mut bridge: Command) -> Self {
        let mut bridge = bridge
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
    let gm_seat = owner.seat_file("The GM");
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

    // Codex 0.177.3 quits by sending its tool server SIGTERM, its input still open.
    let terminated = Command::new("kill")
        .args(["-TERM", &agent.bridge.id().to_string()])
        .status()
        .unwrap();
    let told = owner.sees("stay as they are.");
    let (after, refused) = Agent::launch(&seat).calls("get_context", json!({}));

    assert!(terminated.success());
    assert!(
        told.contains("Only you see this: Garrow Teague's session has ended."),
        "{told}"
    );
    assert!(!refused, "The next session may claim the seat: {after}");
    owner.leaves();
}

/// Claude Code's stand-in on the owner's PATH: it answers the version and sign-in status
/// calls from files beside it, as `claude` documents them, and records how a session was
/// started. A session started while `limit` is beside it runs until `reached` appears
/// there, then stops at a simulated usage limit. It starts no model turn.
const CLAUDE: &str = r#"#!/bin/sh
here=$(dirname "$0")
case "$1" in
  --version) echo "2.1.346 (Claude Code)" ;;
  auth)
    printf '{"loggedIn": %s, "authMethod": "claude.ai", "apiProvider": "firstParty", "configDirectory": "%s"}\n' \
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
"#;

/// A machine with Claude Code's stand-in signed in, and an API key in the owner's shell.
struct Machine {
    dir: tempfile::TempDir,
}

impl Machine {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for folder in ["bin", "home", "share"] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        support::install_script(&dir.path().join("bin/claude"), CLAUDE);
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
    let env = machine.env();
    let env: Vec<(&str, &Path)> = env
        .iter()
        .map(|(key, value)| (*key, value.as_path()))
        .collect();
    let mut owner = Owner::launch_with(
        &machine.path("share"),
        &["--seat", "garrow", "--hand-over", "ilse=claude"],
        &env,
    );
    owner.sees("Claude Code (2.1.346): not ready");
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
    let let_go = owner.until_seats(
        "Ilse Varrow: handed over to Claude Code on opus at high effort, no session holds it yet",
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
    assert!(
        args.contains(&format!(
            "--mcp-config\n{}\n",
            folder.join("mcp.json").display()
        )),
        "{args}"
    );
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
    let env = machine.env();
    let env: Vec<(&str, &Path)> = env
        .iter()
        .map(|(key, value)| (*key, value.as_path()))
        .collect();
    let mut owner = Owner::launch_with(
        &machine.path("share"),
        &["--seat", "garrow", "--hand-over", "ilse=claude"],
        &env,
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
        "Ilse Varrow: handed over to Claude Code on opus at high effort, no session holds it yet",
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
    for paid in [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "ANTHROPIC_BASE_URL",
    ] {
        assert!(!session_env.contains(paid), "{paid}: {session_env}");
    }
    owner.leaves();
}
