//! Waits at the running table as the owner and agent sessions reach it: the
//! `campaign-table` process with the owner typing at its console, and the real
//! `campaign-seat` bridge driven by a scripted MCP client. The waits here last seconds;
//! nothing at the table measures them except the owner's diagnostics.

mod support;

use support::pause::assert_table_succeeds;

use campaign_table::admission::Client;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);

/// No Claude Code or Codex on it: the clients are the stand-ins a test puts before it.
const PATH: &str = "/usr/bin:/bin";

/// The owner at a running table: what they type, and everything the table has shown them.
struct Owner {
    table: Child,
    typing: ChildStdin,
    shown: Arc<Mutex<String>>,
    read: usize,
}

impl Owner {
    /// The table on `machine`, with the owner at its console.
    fn launch(machine: &Machine, args: &[&str]) -> Self {
        let mut table = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
            .args(args)
            .envs(machine.env())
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

    /// The launch file of the seat of `name`, as the table showed it in the command that
    /// starts its client's session.
    fn launch_file(&mut self, name: &str) -> PathBuf {
        self.sees(&format!("{name}'s seat is handed over"));
        self.sees("campaign-seat --launch ");
        PathBuf::from(self.sees("\n").trim())
    }

    /// Ask who plays each seat until the owner's diagnostics show `text`.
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

    /// The owner leaves the table, which closes: they type `/quit` again where the table
    /// first says what quitting leaves open.
    fn leaves(mut self) {
        let (shown, read) = (&self.shown, self.read);
        let typing = &mut self.typing;
        support::leave(
            &mut self.table,
            || shown.lock().unwrap()[read..].to_owned(),
            |line| {
                writeln!(typing, "{line}").unwrap();
                typing.flush().unwrap();
            },
        );
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        let _ = self.table.kill();
        let _ = self.table.wait();
    }
}

/// A scripted MCP client running the real bridge for one seat, as its client's session
/// starts it.
struct Agent {
    bridge: Child,
    requests: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
    next: u64,
}

impl Agent {
    /// The seat's client session, started on `machine` by its launcher, and its bridge as
    /// the session starts it from the profile the launcher wrote.
    fn launch(machine: &Machine, seat: &Path) -> Self {
        let (launched, failure) = machine.runs(
            env!("CARGO_BIN_EXE_campaign-seat"),
            &["--launch", seat.to_str().unwrap()],
        );
        assert!(launched, "{failure}");
        let mut bridge = support::profile_server(seat)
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

    fn sends(&mut self, message: Value) {
        let requests = self.requests.as_mut().expect("The bridge's input is open");
        writeln!(requests, "{message}").unwrap();
        requests.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.starts(method, params);
        self.answer(id)
    }

    /// Send a request without reading its answer: its id.
    fn starts(&mut self, method: &str, params: Value) -> u64 {
        self.next += 1;
        let id = self.next;
        self.sends(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        id
    }

    /// The answer to the request `id`, the next the bridge writes.
    fn answer(&mut self, id: u64) -> Value {
        let mut line = String::new();
        self.answers.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).expect("One JSON-RPC message a line");
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// Call `tool`: its text, and whether the tool reported an error.
    fn calls(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let answer = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        text(&answer)
    }

    /// Start waiting for the table: the request's id.
    fn waits(&mut self) -> u64 {
        self.starts(
            "tools/call",
            json!({"name": "wait_for_event", "arguments": {}}),
        )
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.bridge.kill();
        let _ = self.bridge.wait();
    }
}

/// A tool call's text, and whether the tool reported an error.
fn text(answer: &Value) -> (String, bool) {
    let result = &answer["result"];
    let text = result["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("Text content: {answer}"))
        .to_owned();
    (text, result["isError"] == true)
}

/// The decision number in a seat's status, if something needs its response.
fn needs(text: &str) -> Option<u64> {
    let label = "Needs your response (decision ";
    let at = text.find(label)? + label.len();
    let digits: String = text[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// How many seconds the report says the first wait in `part` was held: under a minute.
fn held_seconds(part: &str) -> u64 {
    let label = "wait_for_event held ";
    let at = part
        .find(label)
        .unwrap_or_else(|| panic!("No held wait in:\n{part}"))
        + label.len();
    let seconds = part[at..]
        .split_once('s')
        .map(|(seconds, _)| seconds.parse());
    match seconds {
        Some(Ok(seconds)) => seconds,
        _ => panic!("Not seconds after {label:?} in:\n{part}"),
    }
}

#[test]
fn the_running_table_keeps_each_seats_waits_and_the_owner_reads_them_by_client_and_seat() {
    let machine = Machine::confirmed();
    let mut owner = Owner::launch(
        &machine,
        &[
            "--seat",
            "ilse",
            "--hand-over",
            "gm=codex",
            "--hand-over",
            "garrow=claude",
        ],
    );
    let garrow_seat = owner.launch_file("Garrow Teague");
    let gm_seat = owner.launch_file("The GM");
    owner.sees("Nothing needs your response now.");
    let mut gm = Agent::launch(&machine, &gm_seat);
    let mut garrow = Agent::launch(&machine, &garrow_seat);
    let (to_pose, _) = gm.calls("get_context", json!({}));
    let decision = needs(&to_pose).expect("The GM poses the first decision");
    gm.calls(
        "pose_choice",
        json!({"decision": decision, "question": "Ilse, the ferryman waits. Well?"}),
    );
    garrow.calls("get_context", json!({}));
    let gm_waits = gm.waits();
    let garrow_waits = garrow.waits();
    owner.sees("Ilse, the ferryman waits. Well?");
    owner.until_seats("Garrow Teague: handed over to Claude Code on opus at high effort, held by a session: waiting");
    owner.until_seats(
        "The GM: handed over to Codex on gpt-6.2-sol at high effort, held by a session: waiting",
    );
    std::thread::sleep(Duration::from_secs(1));
    owner.types("/choose 2");
    let (gm_woken, _) = text(&gm.answer(gm_waits));
    let (garrow_woken, _) = text(&garrow.answer(garrow_waits));
    owner.leaves();

    let report = assert_table_succeeds(&["--waits"], machine.env());

    assert!(
        gm_woken.contains("Narrate what follows Ilse Varrow's choice."),
        "{gm_woken}"
    );
    assert!(
        garrow_woken.contains("Ilse Varrow acts: Refuse"),
        "{garrow_woken}"
    );
    let codex = report
        .find("Codex, seat gm")
        .unwrap_or_else(|| panic!("No Codex seat in:\n{report}"));
    let claude = report
        .find("Claude Code, seat garrow")
        .unwrap_or_else(|| panic!("No Claude Code seat in:\n{report}"));
    let (claude_part, codex_part) = if claude < codex {
        (&report[claude..codex], &report[codex..])
    } else {
        (&report[claude..], &report[codex..claude])
    };
    for part in [claude_part, codex_part] {
        assert!(held_seconds(part) >= 1, "{part}");
        assert!(part.contains("woken by the owner as ilse"), "{part}");
        assert!(
            part.contains("Idle calls besides held waits: none."),
            "{part}"
        );
    }
    assert!(codex_part.contains("pose_choice"), "{codex_part}");
    assert!(report.contains("cannot show"), "{report}");
    assert!(!report.contains("ferryman"), "{report}");
}

#[test]
fn a_wait_the_table_closes_on_tells_the_session_to_end_its_turn_and_the_decision_stays_open() {
    let machine = Machine::confirmed();
    let mut owner = Owner::launch(
        &machine,
        &["--seat", "ilse", "--hand-over", "garrow=claude"],
    );
    let seat = owner.launch_file("Garrow Teague");
    owner.sees("Needs your response (decision ");
    let deciding = owner.sees("\n");
    let mut garrow = Agent::launch(&machine, &seat);
    garrow.calls("get_context", json!({}));
    let waiting = garrow.waits();
    owner.until_seats("Garrow Teague: handed over to Claude Code on opus at high effort, held by a session: waiting");
    owner.leaves();

    let (closed, closed_failed) = text(&garrow.answer(waiting));
    let (unreachable, unreachable_failed) = garrow.calls("wait_for_event", json!({}));
    let mut owner = Owner::launch(&machine, &["--seat", "ilse"]);
    owner.sees("Needs your response (decision ");
    let resumed = owner.sees("\n");
    owner.leaves();
    let report = assert_table_succeeds(&["--waits"], machine.env());

    assert!(closed.starts_with("The table has closed."), "{closed}");
    assert!(!closed_failed, "{closed}");
    for stopped in [&closed, &unreachable] {
        assert!(
            stopped.contains("Your seat keeps its place. End your turn now"),
            "{stopped}"
        );
    }
    assert!(
        unreachable.starts_with("The table cannot be reached"),
        "{unreachable}"
    );
    assert!(unreachable_failed, "{unreachable}");
    assert_eq!(
        resumed, deciding,
        "The same decision is open after the table closed"
    );
    assert!(
        report.contains("wait_for_event held") && report.contains("ended: the table closed"),
        "{report}"
    );
}

/// Stand-ins for Claude Code and Codex on the owner's PATH: they answer the version and
/// sign-in status calls as each client documents them, Codex its model catalog too, and
/// record how a session was started. They start no model turn.
fn client_stand_in() -> String {
    format!(
        r#"#!/bin/sh
name=$(basename "$0")
case "$1 $2" in
  "--version ") [ "$name" = claude ] && echo "{claude}" || echo "{codex}" ;;
  "auth status") printf '{{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "configDirectory": "%s"}}\n' "$CLAUDE_CONFIG_DIR" ;;
  "login status") echo "Logged in using ChatGPT" ;;
  "debug models") echo '{{"models": [{{"slug": "gpt-6.2-sol", "tool_mode": "code_mode_only"}}]}}' ;;
  *) printf '%s\n' "$@" > "$(dirname "$0")/../home/$name-args"; pwd > "$(dirname "$0")/../home/$name-cwd" ;;
esac
"#,
        claude = support::version_line(Client::ClaudeCode),
        codex = support::version_line(Client::Codex)
    )
}

/// A machine with both clients' stand-ins signed in.
struct Machine {
    dir: support::Scratch,
}

impl Machine {
    fn new() -> Self {
        let dir = support::Scratch::new();
        for folder in ["bin", "home", "share"] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        let script = client_stand_in();
        for client in ["claude", "codex"] {
            support::install_script(&dir.path().join("bin").join(client), &script);
        }
        Self { dir }
    }

    /// A machine whose owner has confirmed both clients allow no charges past the plan.
    fn confirmed() -> Self {
        let machine = Self::new();
        for client in ["claude", "codex"] {
            for record in ["--confirm-no-extra-usage", "--record-client-check"] {
                let (recorded, said) =
                    machine.runs(env!("CARGO_BIN_EXE_campaign-table"), &[record, client]);
                assert!(recorded, "{said}");
            }
        }
        machine
    }

    fn path(&self, path: &str) -> PathBuf {
        self.dir.path().join(path)
    }

    /// The owner's environment here.
    fn env(&self) -> Vec<(&'static str, String)> {
        vec![
            ("XDG_DATA_HOME", self.path("share").display().to_string()),
            ("HOME", self.path("home").display().to_string()),
            ("PATH", format!("{}:{PATH}", self.path("bin").display())),
        ]
    }

    /// Run one of the table's programs here: whether it succeeded, and what it wrote.
    fn runs(&self, program: &str, args: &[&str]) -> (bool, String) {
        let out = Command::new(program)
            .args(args)
            .envs(self.env())
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    }

    /// How the stand-in for `client` was last started: its arguments, and its folder.
    fn started(&self, client: &str) -> (Vec<String>, PathBuf) {
        let args = std::fs::read_to_string(self.path(&format!("home/{client}-args"))).unwrap();
        let cwd = std::fs::read_to_string(self.path(&format!("home/{client}-cwd"))).unwrap();
        (
            args.lines().map(str::to_owned).collect(),
            PathBuf::from(cwd.trim()),
        )
    }
}

#[test]
fn the_owner_resumes_a_seats_own_conversation_in_its_client() {
    let machine = Machine::new();
    let table = env!("CARGO_BIN_EXE_campaign-table");
    let seat = env!("CARGO_BIN_EXE_campaign-seat");
    let (played, shown) = machine.runs(
        table,
        &[
            "--seat",
            "ilse",
            "--hand-over",
            "garrow=claude",
            "--hand-over",
            "gm=codex",
        ],
    );
    assert!(played, "{shown}");
    for client in ["claude", "codex"] {
        for record in ["--confirm-no-extra-usage", "--record-client-check"] {
            let (recorded, said) = machine.runs(table, &[record, client]);
            assert!(recorded, "{said}");
        }
    }
    let data = machine.path("share/campaign-unfolded");
    let garrow = data.join("original-scene.garrow.1.seat");
    let gm = data.join("original-scene.gm.1.seat");

    let (claude_resumed, claude_said) = machine.runs(seat, &["--resume", garrow.to_str().unwrap()]);
    let (claude_args, claude_folder) = machine.started("claude");
    let (codex_resumed, codex_said) = machine.runs(seat, &["--resume", gm.to_str().unwrap()]);
    let (codex_args, codex_folder) = machine.started("codex");

    assert!(claude_resumed, "{claude_said}");
    assert!(claude_folder.ends_with("original-scene.seats/garrow-1"));
    assert!(
        claude_args.contains(&"--continue".to_owned()),
        "{claude_args:?}"
    );
    assert_eq!(
        claude_args.last().map(String::as_str),
        Some("--continue"),
        "Claude Code resumes idle: {claude_args:?}"
    );
    assert!(
        claude_said.contains(&support::claude_starts_idle(
            "Return to the table: call get_context."
        )),
        "The owner is told what to type: {claude_said}"
    );
    // The session names its tool server's file from the seat's folder, where it runs.
    assert!(
        claude_args
            .windows(2)
            .any(|pair| pair == ["--mcp-config", "mcp.json"]),
        "{claude_args:?}"
    );
    assert!(claude_folder.join("mcp.json").is_file());
    assert!(codex_resumed, "{codex_said}");
    assert!(codex_folder.ends_with("original-scene.seats/gm-1"));
    assert_eq!(codex_args[..2], ["resume", "--last"], "{codex_args:?}");
    assert!(
        codex_args
            .windows(2)
            .any(|pair| pair == ["--profile", "campaign-original-scene-gm-1"]),
        "{codex_args:?}"
    );
    assert_eq!(
        codex_args.last().map(PathBuf::from),
        Some(codex_folder.clone()),
        "Codex resumes with no prompt, which it could read as a session's name: {codex_args:?}"
    );
    assert!(
        codex_said.contains("Return to the table: call get_context."),
        "The owner is told what to type: {codex_said}"
    );
}

#[test]
fn a_wait_its_client_breaks_leaves_the_decision_open_and_shows_the_owner_how_to_resume() {
    let machine = Machine::confirmed();
    let mut owner = Owner::launch(
        &machine,
        &["--seat", "ilse", "--hand-over", "garrow=claude"],
    );
    let seat = owner.launch_file("Garrow Teague");
    owner.sees("Needs your response (decision ");
    let deciding = owner.sees("\n");
    let mut garrow = Agent::launch(&machine, &seat);
    garrow.calls("get_context", json!({}));
    let waiting = garrow.waits();
    owner.until_seats("Garrow Teague: handed over to Claude Code on opus at high effort, held by a session: waiting");

    // The client breaks the wait, as the user's interruption or a tool timeout does.
    garrow.sends(
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
        "params": {"requestId": waiting, "reason": "Interrupted."}}),
    );
    let stopped = owner.sees("Return to the table: call get_context.");
    // Then the client closes.
    garrow.requests = None;
    let ended = owner.sees(&format!("--launch {}", seat.display()));
    owner.types("");
    owner.sees("Needs your response (decision ");
    let still = owner.sees("\n");
    owner.leaves();
    let report = assert_table_succeeds(&["--waits"], machine.env());

    assert!(
        stopped.contains("Garrow Teague's session stopped waiting for the table."),
        "{stopped}"
    );
    assert!(stopped.contains("Only you see this"), "{stopped}");
    assert!(
        ended.contains("Garrow Teague's session has ended."),
        "{ended}"
    );
    assert!(
        ended.contains(&format!("campaign-seat --resume {}", seat.display())),
        "{ended}"
    );
    assert_eq!(still, deciding, "Ilse's decision is as it was");
    assert!(
        report.contains("wait_for_event held") && report.contains("the client stopped waiting"),
        "{report}"
    );
}
