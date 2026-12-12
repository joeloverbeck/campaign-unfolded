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
    requests: ChildStdin,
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
        let requests = bridge.stdin.take().unwrap();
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
        writeln!(
            agent.requests,
            "{}",
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
        )
        .unwrap();
        agent
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let message =
            json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        writeln!(self.requests, "{message}").unwrap();
        self.requests.flush().unwrap();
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
    owner.sees("Who can hear you: Ilse Varrow.");
    owner.sees("Nothing needs your response now.");
    let mut agent = Agent::launch(&seat);

    let (before, _) = agent.calls("get_context", json!({}));
    let (second, refused_second) = Agent::launch(&seat).calls("get_context", json!({}));
    owner.types("Cross if you must, Ilse. I'll hold the horses.");
    owner.sees("Heard by Ilse Varrow.");
    let (consequence, failed) = agent.calls("choose_option", json!({"decision": 0, "option": 1}));
    let owner_sees = owner.sees("Halfway across, the guide rope snaps.");
    let (follow_up, _) = agent.calls("get_context", json!({}));
    owner.types("/stop");
    owner.sees("The party stops here.");
    let (late, refused) = agent.calls("choose_option", json!({"decision": 1, "option": 1}));
    let (after, _) = agent.calls("get_context", json!({}));

    assert!(before.contains("You are playing Ilse Varrow."), "{before}");
    assert!(
        before.contains("Who can hear you: Garrow Teague."),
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
            .contains("Needs your response (decision 1): The raft is drifting toward the weir."),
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
    agent.calls("choose_option", json!({"decision": 0, "option": 2}));
    owner.sees("torches gather on the far bank");
    owner.leaves();

    let (closed, unreachable) = agent.calls("get_context", json!({}));
    let mut owner = Owner::launch(data.path(), &["--pc", "garrow"]);
    let relaunched = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");
    let (rejoined, failed) = agent.calls("get_context", json!({}));
    let (answer, _) = agent.calls("choose_option", json!({"decision": 1, "option": 1}));
    let owner_sees = owner.sees("The scene has ended.");

    assert!(unreachable, "{closed}");
    assert!(closed.contains("The table cannot be reached"), "{closed}");
    assert_eq!(relaunched, seat);
    assert!(!failed, "{rejoined}");
    assert!(
        rejoined.contains("Needs your response (decision 1): The horn sounds again."),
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
