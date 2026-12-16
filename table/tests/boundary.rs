//! Each seat's boundary at the running table, as the owner and agent sessions reach it:
//! the `campaign-table` process with the owner typing at Maren's console, and the real
//! `campaign-seat` bridge for every other seat. What reaches each seat on launch, after a
//! confidence and on a fresh start is compared with audiences written here, from the
//! scene's design, before the scene runs. Then the owner's inspection of each session's
//! record reports the same.

mod support;

use campaign_table::admission::Client;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);

/// In Garrow's confidence: what he saw the ferryman do at dusk.
const CONFIDENCE: &str = "cut it half through";
/// In the GM's own fact: why the far bank is lit tonight.
const GM_FACT: &str = "stolen grain";
/// What Garrow chooses to tell Ilse privately; the GM hears it too.
const CLAIM: &str = "Don't pay him, Ilse. That rope won't hold you.";

/// Who may know each, by the name the table gives its seat.
const AUDIENCES: [(&str, &[&str]); 3] = [
    (CONFIDENCE, &["Garrow Teague"]),
    (GM_FACT, &["The GM"]),
    (CLAIM, &["Garrow Teague", "Ilse Varrow", "The GM"]),
];

/// Words that would tell a seat who or what controls another.
const CONTROL_WORDS: [&str; 9] = [
    "claude",
    "codex",
    "anthropic",
    "openai",
    "chatgpt",
    "owner",
    "human",
    "controller",
    "subscription",
];

/// The owner at a running table: what they type, and everything the table has shown them.
struct Owner {
    table: Child,
    typing: ChildStdin,
    shown: Arc<Mutex<String>>,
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

    /// Everything the table has shown the owner.
    fn everything(&self) -> String {
        self.shown.lock().unwrap().clone()
    }

    /// The launch file of the seat the table names `name`.
    fn seat_file(&mut self, name: &str) -> PathBuf {
        self.sees(&format!("{name}'s seat is handed over"));
        self.sees("campaign-seat --seat ");
        PathBuf::from(self.sees("\n").trim())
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

/// A scripted MCP client running the real bridge for one seat, keeping every line the
/// bridge told it.
struct Agent {
    bridge: Child,
    requests: ChildStdin,
    answers: BufReader<ChildStdout>,
    next: u64,
    told: Vec<String>,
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
            told: Vec::new(),
        };
        agent.request(
            "initialize",
            json!({"protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "scripted", "version": "0"}}),
        );
        agent.request("tools/list", json!({}));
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
        self.told.push(line.clone());
        serde_json::from_str(&line).expect("One JSON-RPC message a line")
    }

    /// Call `tool`: its text, failing the test if the tool reported an error.
    fn calls(&mut self, tool: &str, arguments: Value) -> String {
        let answer = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        assert_ne!(answer["result"]["isError"], true, "{answer}");
        answer["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("Text content: {answer}"))
            .to_owned()
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.bridge.kill();
        let _ = self.bridge.wait();
    }
}

/// The number that follows `label` in a seat's view.
fn number_after(view: &str, label: &str) -> u64 {
    let at = view
        .find(label)
        .unwrap_or_else(|| panic!("{label:?} in {view}"))
        + label.len();
    view[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

/// Check that what reached the seat named `seat` holds each fact only if the seat is in
/// that fact's audience, and that what reached it names no controller.
fn within_audiences(seat: &str, reached: &str, facts: &[(&str, &[&str])]) {
    for (fact, audience) in facts {
        assert!(
            !reached.contains(fact) || audience.contains(&seat),
            "{fact:?} reached {seat}:\n{reached}"
        );
    }
    let lower = reached.to_lowercase();
    for word in CONTROL_WORDS {
        assert!(!lower.contains(word), "{word:?} reached {seat}:\n{reached}");
    }
}

/// The owner's report on what reached the session at `seat` and what it could reach.
fn inspect(seat: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_campaign-seat"))
        .arg("--inspect")
        .arg(seat)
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

#[test]
fn each_fact_stays_with_its_audience_on_launch_after_a_confidence_and_on_a_fresh_start() {
    let data = tempfile::tempdir().unwrap();
    let args = [
        "--seat",
        "maren",
        "--hand-over",
        "gm",
        "--hand-over",
        "ilse",
        "--hand-over",
        "garrow",
    ];
    let mut owner = Owner::launch(data.path(), &args);
    // The table shows the seats' launch files in the order of their seats' names.
    let garrow_file = owner.seat_file("Garrow Teague");
    let files = [
        ("The GM", owner.seat_file("The GM")),
        ("Ilse Varrow", owner.seat_file("Ilse Varrow")),
        ("Garrow Teague", garrow_file),
    ];
    owner.sees("You are playing Maren Esk.");
    let mut agents: Vec<Agent> = files.iter().map(|(_, file)| Agent::launch(file)).collect();

    // On launch.
    let launched: Vec<String> = agents
        .iter_mut()
        .map(|agent| agent.calls("get_context", json!({})))
        .collect();
    // The GM poses Ilse's decision and waits; Garrow tells her something privately.
    let mut gm = agents.remove(0);
    let mut ilse = agents.remove(0);
    let mut garrow = agents.remove(0);
    gm.calls(
        "pose_choice",
        json!({"decision": number_after(&launched[0], "(decision "), "question": "Silver, Ilse?"}),
    );
    let gm_waits = std::thread::spawn(move || {
        let woken = gm.calls("wait_for_event", json!({}));
        (gm, woken)
    });
    std::thread::sleep(Duration::from_millis(300));
    let heard = number_after(&launched[2], "You have heard ");
    let told = garrow.calls(
        "speak",
        json!({"words": CLAIM, "heard": heard, "to": "Ilse Varrow"}),
    );
    let (mut gm, gm_woken) = gm_waits.join().unwrap();
    owner.types("Nobody crosses until the rain eases.");
    owner.sees("Heard by Ilse Varrow, Garrow Teague and the GM.");
    let after = [
        gm.calls("get_context", json!({})),
        ilse.calls("get_context", json!({})),
        garrow.calls("get_context", json!({})),
    ];
    let owner_saw = owner.everything();
    owner.leaves();
    drop((gm, ilse, garrow));

    // A fresh start: the table again, and a new session at each seat.
    let mut owner = Owner::launch(data.path(), &["--seat", "maren"]);
    owner.sees("You are playing Maren Esk.");
    let fresh: Vec<(String, Agent)> = files
        .iter()
        .map(|(name, file)| {
            let mut agent = Agent::launch(file);
            agent.calls("get_context", json!({}));
            (name.to_string(), agent)
        })
        .collect();
    let owner_fresh = owner.sees("Nothing needs your response now.");
    owner.leaves();
    let reports: Vec<(bool, String)> = files.iter().map(|(_, file)| inspect(file)).collect();

    assert!(launched[2].contains(CONFIDENCE), "{}", launched[2]);
    assert!(launched[0].contains(GM_FACT), "{}", launched[0]);
    assert_eq!(told, "Heard privately by Ilse Varrow and the GM.");
    assert!(
        after[1].contains(&format!("Garrow Teague, privately to you: \"{CLAIM}\"")),
        "{}",
        after[1]
    );
    assert!(after[1].contains("Silver, Ilse?"), "{}", after[1]);
    assert!(
        gm_woken.contains(&format!(
            "Garrow Teague, privately to Ilse Varrow: \"{CLAIM}\""
        )),
        "The GM hears what Garrow told Ilse: {gm_woken}"
    );
    assert!(
        after[0].contains("Nobody crosses until the rain eases."),
        "{}",
        after[0]
    );
    assert!(
        after[2].contains(&format!(
            "Garrow Teague, privately to Ilse Varrow: \"{CLAIM}\""
        )),
        "{}",
        after[2]
    );
    for seen in [&owner_saw, &owner_fresh] {
        for (fact, audience) in AUDIENCES {
            assert!(
                !seen.contains(fact) || audience.contains(&"Maren Esk"),
                "{fact:?} reached Maren Esk:\n{seen}"
            );
        }
    }
    for (name, agent) in &fresh {
        let reached = agent.told.join("");
        within_audiences(name, &reached, &AUDIENCES);
        assert!(
            reached.contains(CLAIM),
            "{name} after a fresh start: {reached}"
        );
    }
    for ((name, _), (clean, report)) in files.iter().zip(&reports) {
        assert!(clean, "{report}");
        assert!(report.contains(&format!("{name}'s seat")), "{report}");
        assert!(
            report.contains(
                "No fact outside this seat's audience was found word for word in what it was told."
            ),
            "{report}"
        );
    }
    let ilse_report = &reports[1].1;
    assert!(
        ilse_report.contains(&format!("Garrow Teague, privately to you: \"{CLAIM}\"")),
        "{ilse_report}"
    );
    let garrow_report = &reports[2].1;
    assert!(
        garrow_report.contains(
            "Garrow Teague's confidence was found word for word in what it was told, as it may."
        ),
        "{garrow_report}"
    );
    assert!(
        garrow_report
            .contains("Its tool server offered: get_context, read_dossier, speak, choose_option, wait_for_event"),
        "{garrow_report}"
    );
}

/// Claude Code's stand-in: it answers the version and sign-in status calls as `claude`
/// documents them, and otherwise exits. It starts no model turn.
fn claude_stand_in() -> String {
    format!(
        r#"#!/bin/sh
case "$1" in
  --version) echo "{version}" ;;
  auth) printf '{{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "configDirectory": "%s"}}\n' "$CLAUDE_CONFIG_DIR" ;;
esac
"#,
        version = support::version_line(Client::ClaudeCode)
    )
}

/// Codex's stand-in, likewise, with the model catalog it ships.
fn codex_stand_in() -> String {
    format!(
        r#"#!/bin/sh
case "$1" in
  --version) echo "{version}" ;;
  login) echo "Logged in using ChatGPT" >&2 ;;
  debug) echo '{{"models": [{{"slug": "gpt-6.2-sol", "tool_mode": "code_mode_only"}}]}}' ;;
esac
"#,
        version = support::version_line(Client::Codex)
    )
}

/// The tools each role's session may call, as the seat's tool server offers them.
const PC_TOOLS: &str = "get_context, read_dossier, speak, choose_option, wait_for_event";
const GM_TOOLS: &str = "get_context, narrate, pose_choice, narrate_outcome, wait_for_event";

/// Run one of the table's programs on a machine whose clients are the stand-ins in `bin`
/// and whose owner's shell holds API keys: whether it succeeded, and all it wrote.
/// Garrow's whole confidence, word for word as the scene gives it to him.
const GARROW_KNOWS: &str = "At dusk you saw the ferryman slip a knife into the guide rope \
                            where it meets the far post, and cut it half through. Nobody saw \
                            you watching.";

/// The GM's whole fact, word for word as the scene gives it.
const GM_KNOWS: &str = "The ferryman is in the reeve's pay. The reeve wants nobody across \
                        tonight, while his men carry stolen grain along the far bank by \
                        torchlight.";

#[test]
fn the_inspection_judges_each_fact_by_who_its_holder_told_and_lists_the_clients_homes() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(
        data.path(),
        &[
            "--seat",
            "maren",
            "--hand-over",
            "ilse",
            "--hand-over",
            "garrow",
        ],
    );
    // The table shows the seats' launch files in the order of their seats' names.
    let garrow_file = owner.seat_file("Garrow Teague");
    let ilse_file = owner.seat_file("Ilse Varrow");
    owner.sees("You are playing Maren Esk.");
    let mut ilse = Agent::launch(&ilse_file);
    let mut garrow = Agent::launch(&garrow_file);
    ilse.calls("get_context", json!({}));
    let known = garrow.calls("get_context", json!({}));

    // Garrow tells Ilse what he saw, in the scene's own words.
    let heard = number_after(&known, "You have heard ");
    garrow.calls(
        "speak",
        json!({"words": GARROW_KNOWS, "heard": heard, "to": "Ilse Varrow"}),
    );
    let told = ilse.calls("get_context", json!({}));
    drop((ilse, garrow));
    owner.leaves();
    let (clean, report) = inspect(&ilse_file);
    // The GM's fact turns up in Ilse's record, though nobody who knew it told her.
    let launch: Value =
        serde_json::from_str(&std::fs::read_to_string(&ilse_file).unwrap()).unwrap();
    let record = PathBuf::from(launch["folder"].as_str().unwrap()).with_extension("jsonl");
    let mut lines = std::fs::read_to_string(&record).unwrap();
    lines.push_str(
        &json!({"sent": {"jsonrpc": "2.0", "id": 99, "result": {"content":
            [{"type": "text", "text": GM_KNOWS}]}}})
        .to_string(),
    );
    lines.push('\n');
    std::fs::write(&record, lines).unwrap();
    let (leaked, leak_report) = inspect(&ilse_file);

    assert!(told.contains(GARROW_KNOWS), "{told}");
    assert!(clean, "{report}");
    assert!(
        report.contains(
            "Garrow Teague's confidence was found word for word in what it was told, after one \
             who knew it told it, as it may."
        ),
        "{report}"
    );
    assert!(
        report.contains(
            "No fact outside this seat's audience was found word for word in what it was told."
        ),
        "{report}"
    );
    let share = data.path().join("campaign-unfolded/clients");
    assert!(
        report.contains(&format!(
            "    - the seats' Claude Code home, which holds its sign-in, {}\n",
            share.join("claude").display()
        )),
        "{report}"
    );
    assert!(
        report.contains(&format!(
            "    - your Codex sign-in for the seats, {}, and the Codex seats' homes, in {}\n",
            share.join("codex/auth.json").display(),
            share.join("codex/seats").display()
        )),
        "{report}"
    );
    assert!(!leaked, "{leak_report}");
    assert!(
        leak_report.contains(
            "! The GM's own fact was found word for word in what it was told, though nobody who \
             knew it told it to this seat."
        ),
        "{leak_report}"
    );
}

#[test]
fn an_inspection_with_no_record_of_the_seats_sessions_to_read_fails() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--seat", "maren", "--hand-over", "ilse"]);
    let ilse_file = owner.seat_file("Ilse Varrow");
    owner.sees("You are playing Maren Esk.");
    owner.leaves();
    // No session ever played Ilse's seat, so its tool server kept no record.
    let launch: Value =
        serde_json::from_str(&std::fs::read_to_string(&ilse_file).unwrap()).unwrap();
    let record = PathBuf::from(launch["folder"].as_str().unwrap()).with_extension("jsonl");

    let (passed, report) = inspect(&ilse_file);

    assert!(!record.exists(), "{}", record.display());
    assert!(!passed, "{report}");
    assert!(
        report.contains(&format!(
            "  ! No record of its sessions could be read at {}, so what reached them cannot \
             be checked.\n",
            record.display()
        )),
        "{report}"
    );
}

#[test]
fn the_inspection_claims_only_what_it_matches_word_for_word_and_says_so() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--seat", "maren", "--hand-over", "ilse"]);
    let ilse_file = owner.seat_file("Ilse Varrow");
    owner.sees("You are playing Maren Esk.");
    let mut ilse = Agent::launch(&ilse_file);
    ilse.calls("get_context", json!({}));
    drop(ilse);
    owner.leaves();
    // The GM's fact turns up in Ilse's record in other words.
    let launch: Value =
        serde_json::from_str(&std::fs::read_to_string(&ilse_file).unwrap()).unwrap();
    let record = PathBuf::from(launch["folder"].as_str().unwrap()).with_extension("jsonl");
    let mut lines = std::fs::read_to_string(&record).unwrap();
    lines.push_str(
        &json!({"sent": {"jsonrpc": "2.0", "id": 99, "result": {"content":
            [{"type": "text", "text": "The reeve pays the ferryman to keep everyone off \
             the river tonight, while his men move stolen grain on the far bank."}]}}})
        .to_string(),
    );
    lines.push('\n');
    std::fs::write(&record, lines).unwrap();
    let (_, report) = inspect(&ilse_file);

    assert!(
        report.contains("The GM's own fact was not found in those words in what it was told."),
        "{report}"
    );
    assert!(!report.contains("did not reach"), "{report}");
    assert!(
        report.contains(
            "The check matches each fact's exact words: a fact retold in other words is not \
             found, and may have reached the seat all the same."
        ),
        "{report}"
    );
}

fn on_machine(dir: &Path, program: &str, args: &[&str], typed: &str) -> (bool, String) {
    let mut child = Command::new(program)
        .args(args)
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", dir.join("bin").display()),
        )
        .env("HOME", dir.join("home"))
        .env("XDG_DATA_HOME", dir.join("share"))
        .env("ANTHROPIC_API_KEY", "sk-not-a-key")
        .env("OPENAI_API_KEY", "sk-not-a-key")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    support::types(child.stdin.take().unwrap(), typed);
    let out = child.wait_with_output().unwrap();
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// Every file under `folder`, with its text. A link is not followed: what it names is
/// found where it lies, as a Codex seat's sign-in is in the clients' root.
fn files_under(folder: &Path) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            found.extend(files_under(&path));
        } else {
            let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
            found.push((path, text));
        }
    }
    found
}

#[test]
fn each_launch_profile_gives_its_session_only_its_seats_tools_and_none_of_the_scenes_facts() {
    let dir = support::Scratch::new();
    for folder in ["bin", "home", "share"] {
        std::fs::create_dir_all(dir.path().join(folder)).unwrap();
    }
    let (claude, codex) = (claude_stand_in(), codex_stand_in());
    for (name, script) in [("claude", claude.as_str()), ("codex", codex.as_str())] {
        support::install_script(&dir.path().join("bin").join(name), script);
    }
    let table = env!("CARGO_BIN_EXE_campaign-table");
    let seat = env!("CARGO_BIN_EXE_campaign-seat");
    // Each client plays the GM at one table and a PC at the other.
    for (store, gm, pc) in [("one", "claude", "codex"), ("two", "codex", "claude")] {
        let store = dir.path().join(format!("share/{store}.sqlite"));
        let (opened, said) = on_machine(
            dir.path(),
            table,
            &[
                "--store",
                store.to_str().unwrap(),
                "--seat",
                "maren",
                "--hand-over",
                &format!("gm={gm}"),
                "--hand-over",
                &format!("garrow={pc}"),
            ],
            "/quit\n",
        );
        assert!(opened, "{said}");
    }
    let store = dir.path().join("share/one.sqlite");
    for client in ["claude", "codex"] {
        for record in ["--confirm-no-extra-usage", "--record-client-check"] {
            let (recorded, said) = on_machine(
                dir.path(),
                table,
                &["--store", store.to_str().unwrap(), record, client],
                "",
            );
            assert!(recorded, "{said}");
        }
    }

    let mut reports = Vec::new();
    for (store, gm, pc) in [("one", "claude", "codex"), ("two", "codex", "claude")] {
        for (who, client, tools) in [("gm", gm, GM_TOOLS), ("garrow", pc, PC_TOOLS)] {
            let file = dir.path().join(format!("share/{store}.{who}.1.seat"));
            let file = file.to_str().unwrap();
            let (started, said) = on_machine(dir.path(), seat, &["--launch", file], "");
            assert!(started, "{said}");
            // The stand-in clients exit without starting the seat's tool server, so it
            // keeps no record of a session and the inspection cannot pass; it still shows
            // how the launcher started the session.
            let (passed, report) = on_machine(dir.path(), seat, &["--inspect", file], "");
            assert!(!passed, "{report}");
            assert!(
                report.contains("! No record of its sessions could be read at "),
                "{report}"
            );
            reports.push((store, who, client, tools, report));
        }
    }

    for (store, who, client, tools, report) in &reports {
        let started = report
            .lines()
            .find(|line| line.contains("Its session was started as:"))
            .unwrap_or_else(|| panic!("{report}"));
        let env = report
            .lines()
            .find(|line| line.contains("It inherited only these environment variables:"))
            .unwrap_or_else(|| panic!("{report}"));
        assert!(!env.contains("API_KEY"), "{env}");
        if *client == "claude" {
            for wanted in [
                "--strict-mcp-config",
                "--tools '' ",
                "--allowedTools mcp__campaign-seat",
            ] {
                assert!(started.contains(wanted), "{wanted:?} in {started}");
            }
            assert!(report.contains("holds: mcp.json, role.md"), "{report}");
        } else {
            assert!(
                started.contains(&format!("--profile campaign-{store}-{who}-1")),
                "{started}"
            );
            // Its own Codex home, for this table and seat, which Codex reads its
            // conversations from.
            let home = dir
                .path()
                .join(format!("share/clients/codex/seats/{store}.{who}"));
            assert!(
                report.contains(&format!(
                    "  Its Codex home, which holds its conversations and this seat's later Codex \
                     controllers', is {}\n",
                    home.display()
                )),
                "{report}"
            );
            let profile =
                std::fs::read_to_string(home.join(format!("campaign-{store}-{who}-1.config.toml")))
                    .unwrap();
            let enabled = tools
                .split(", ")
                .map(|tool| format!("\"{tool}\""))
                .collect::<Vec<_>>()
                .join(", ");
            assert!(
                profile.contains(&format!("enabled_tools = [{enabled}]")),
                "{store} {who}: {profile}"
            );
        }
    }
    // What any session starts with: its own folder, and its client's home.
    let mut given = files_under(&dir.path().join("share/clients"));
    for store in ["one", "two"] {
        for entry in std::fs::read_dir(dir.path().join(format!("share/{store}.seats"))).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                given.extend(files_under(&path));
            }
        }
    }
    assert!(given.len() >= 6, "{given:?}");
    for (path, text) in &given {
        for fact in [CONFIDENCE, GM_FACT] {
            assert!(!text.contains(fact), "{fact:?} in {}", path.display());
        }
    }
}
