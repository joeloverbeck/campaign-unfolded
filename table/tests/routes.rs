//! The routes by which a session reaches a seat, as the owner and the clients reach the
//! running table: the `campaign-table` process at the owner's console, the launcher and
//! seat server `campaign-seat`, and a stand-in for Claude Code on the owner's PATH. Every
//! route a model client takes goes through admission; the bare seat server is the
//! stand-in the owner drives by hand.

mod support;

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);

/// Claude Code's stand-in: it answers the version and sign-in status calls as `claude`
/// documents them, and records each start of a session, how it was started and what it
/// inherited. It starts no model turn.
const CLAUDE: &str = r#"#!/bin/sh
case "$1" in
  --version) echo "2.1.348 (Claude Code)" ;;
  auth) printf '{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "configDirectory": "%s"}\n' "$CLAUDE_CONFIG_DIR"
     if [ -e "$(dirname "$0")/vanish" ]; then
       printf '#!/nonexistent/interpreter\n' > "$0.next"; chmod 755 "$0.next"; mv -f "$0.next" "$0"
     fi ;;
  *) printf '%s\n' "$@" > "$(dirname "$0")/../home/claude-args"; env > "$(dirname "$0")/../home/claude-env"; pwd > "$(dirname "$0")/../home/claude-cwd"; echo started >> "$(dirname "$0")/../home/claude-starts"
     if [ -d "$XDG_RUNTIME_DIR" ]; then echo present > "$(dirname "$0")/../home/claude-runtime"; fi ;;
esac
"#;

/// A machine whose Claude Code is the stand-in, signed in and confirmed by the owner to
/// allow no charges past the plan, with an API key in the owner's shell.
struct Machine {
    dir: support::Scratch,
}

impl Machine {
    fn new() -> Self {
        let dir = support::Scratch::new();
        for folder in ["bin", "home", "share"] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        support::install_script(&dir.path().join("bin/claude"), CLAUDE);
        let machine = Self { dir };
        for record in ["--confirm-no-extra-usage", "--record-client-check"] {
            let (recorded, said) =
                machine.runs(env!("CARGO_BIN_EXE_campaign-table"), &[record, "claude"]);
            assert!(recorded, "{said}");
        }
        machine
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
            ("XDG_DATA_HOME", self.path("share")),
            ("ANTHROPIC_API_KEY", PathBuf::from("sk-not-a-key")),
        ]
    }

    /// Run one of the table's programs here: whether it succeeded, and all it wrote.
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

    /// The table, with the owner at its console.
    fn table(&self, args: &[&str]) -> Owner {
        let mut table = Command::new(env!("CARGO_BIN_EXE_campaign-table"));
        table.args(args).envs(self.env());
        Owner::launch(table)
    }
}

/// The owner at a running table: what they type, and everything the table has shown them.
struct Owner {
    table: Child,
    typing: ChildStdin,
    shown: Arc<Mutex<String>>,
    read: usize,
}

impl Owner {
    fn launch(mut table: Command) -> Self {
        let mut table = table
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

/// A scripted MCP client running a seat server.
struct Agent {
    bridge: Child,
    requests: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
    next: u64,
}

impl Agent {
    fn start(mut bridge: Command) -> Self {
        let mut bridge = bridge
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("The seat server starts");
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
            json!({"protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "scripted", "version": "0"}}),
        );
        assert_eq!(initialized["result"]["protocolVersion"], "2025-11-25");
        agent
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let message =
            json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        let requests = self.requests.as_mut().expect("The server's input is open");
        writeln!(requests, "{message}").unwrap();
        requests.flush().unwrap();
        let mut line = String::new();
        self.answers.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("One JSON-RPC message: {line:?}"))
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

/// The bare seat server for `file`, run with `env` over the owner's environment, given
/// one MCP request to answer: whether it ran, and all it wrote.
fn bare_server(file: &Path, env: &[(&str, &str)]) -> (bool, String) {
    let mut server = Command::new(env!("CARGO_BIN_EXE_campaign-seat"))
        .arg("--seat")
        .arg(file)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "get_context", "arguments": {}}});
    // A server that refuses at once may have closed its input already.
    let _ = writeln!(server.stdin.take().unwrap(), "{call}");
    let out = server.wait_with_output().unwrap();
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// The line of `shown` that runs `campaign-seat` with `flag`, and its file.
fn command_with(shown: &str, flag: &str) -> Option<PathBuf> {
    shown.lines().find_map(|line| {
        line.trim()
            .split_once(&format!("campaign-seat {flag} "))
            .map(|(_, file)| PathBuf::from(file))
    })
}

#[test]
fn a_seat_handed_to_a_client_is_offered_only_through_its_launcher_and_a_stand_in_is_labelled() {
    let machine = Machine::new();
    let mut owner = machine.table(&[
        "--seat",
        "maren",
        "--hand-over",
        "ilse=claude",
        "--hand-over",
        "garrow",
    ]);
    // The table shows the seats it handed over in the order of their seats' names.
    owner.sees("Garrow Teague's seat is handed over");
    let garrow = owner.sees("Ilse Varrow's seat is handed over");
    let ilse = owner.sees("You are playing Maren Esk.");
    owner.sees("> ");
    owner.types("/hand-over gm");
    let gm = owner.sees("> ");
    owner.leaves();

    let file = command_with(&ilse, "--launch").unwrap_or_else(|| panic!("{ilse}"));
    assert!(
        ilse.starts_with(" to Claude Code."),
        "Whose session plays it: {ilse}"
    );
    assert_eq!(
        command_with(&ilse, "--seat"),
        None,
        "No bare server is offered for a client's seat: {ilse}"
    );
    assert!(file.exists(), "{}", file.display());
    for (stand_in, shown) in [("Garrow", &garrow), ("The GM", &gm)] {
        assert!(
            shown.contains("to a stand-in you drive by hand, not to an agent session"),
            "{stand_in}: {shown}"
        );
        assert!(
            command_with(shown, "--seat").is_some(),
            "{stand_in}: {shown}"
        );
        assert_eq!(command_with(shown, "--launch"), None, "{stand_in}: {shown}");
        assert!(
            shown.contains("hand it over with =claude or =codex"),
            "{stand_in}: {shown}"
        );
    }
}

/// The launcher gives each seat's sessions a runtime folder in the machine's real `/tmp`,
/// and removes it once its session ends.
#[test]
fn the_launcher_leaves_no_runtime_folder_of_an_ended_session_in_tmp() {
    let machine = Machine::new();
    let mut owner = machine.table(&["--seat", "garrow", "--hand-over", "ilse=claude"]);
    owner.sees("Start its Claude Code session in a terminal of its own:\n");
    let file = owner.sees("\n");
    let file = file.trim().split_once("campaign-seat --launch ").unwrap().1;
    owner.sees("Nothing needs your response now.");
    let (launched, failure) =
        machine.runs(env!("CARGO_BIN_EXE_campaign-seat"), &["--launch", file]);
    owner.leaves();
    assert!(launched, "{failure}");
    let env = std::fs::read_to_string(machine.path("home/claude-env")).unwrap();
    let runtime = PathBuf::from(
        env.lines()
            .find_map(|line| line.strip_prefix("XDG_RUNTIME_DIR="))
            .expect("The session has a runtime folder"),
    );
    assert!(runtime.starts_with("/tmp"), "{}", runtime.display());
    let existed = std::fs::read_to_string(machine.path("home/claude-runtime"));
    assert_eq!(
        existed.ok().as_deref(),
        Some("present\n"),
        "{} existed while the session ran",
        runtime.display()
    );
    assert!(!runtime.exists(), "{} is left in /tmp", runtime.display());
}

/// A client the launcher checked but then cannot start, as when it is replaced meanwhile
/// by one that cannot run, leaves no runtime folder behind either.
#[test]
fn the_launcher_removes_the_runtime_folder_of_a_session_whose_client_could_not_start() {
    let machine = Machine::new();
    let mut owner = machine.table(&["--seat", "garrow", "--hand-over", "ilse=claude"]);
    owner.sees("Start its Claude Code session in a terminal of its own:\n");
    let file = owner.sees("\n");
    let file = file.trim().split_once("campaign-seat --launch ").unwrap().1;
    owner.sees("Nothing needs your response now.");
    let launcher = env!("CARGO_BIN_EXE_campaign-seat");
    // A first session shows which runtime folder the seat's sessions are given.
    let (launched, failure) = machine.runs(launcher, &["--launch", file]);
    assert!(launched, "{failure}");
    let env = std::fs::read_to_string(machine.path("home/claude-env")).unwrap();
    let runtime = PathBuf::from(
        env.lines()
            .find_map(|line| line.strip_prefix("XDG_RUNTIME_DIR="))
            .expect("The session has a runtime folder"),
    );

    std::fs::write(machine.path("bin/vanish"), "").unwrap();
    let (started, said) = machine.runs(launcher, &["--launch", file]);
    owner.leaves();

    assert!(!started, "{said}");
    assert!(said.contains("cannot start Claude Code"), "{said}");
    assert!(!runtime.exists(), "{} is left in /tmp", runtime.display());
}

#[test]
fn the_seat_server_serves_a_clients_seat_only_to_the_session_its_launcher_admitted() {
    let machine = Machine::new();
    let mut owner = machine.table(&["--seat", "garrow", "--hand-over", "ilse=claude"]);
    owner.sees("Start its Claude Code session in a terminal of its own:\n");
    let file = PathBuf::from(
        owner
            .sees("\n")
            .trim()
            .split_once("campaign-seat --launch ")
            .unwrap()
            .1,
    );
    owner.sees("Nothing needs your response now.");

    // The owner's own client, or anything else, wired to the seat's server directly.
    let (served, refusal) = bare_server(&file, &[]);
    let unheld = owner.until_seats(
        "Ilse Varrow: handed over to Claude Code on opus at high effort, no session holds",
    );
    // The launcher checks the client, then its session starts the server it was given.
    let (launched, failure) = machine.runs(
        env!("CARGO_BIN_EXE_campaign-seat"),
        &["--launch", file.to_str().unwrap()],
    );
    let mut admitted = Agent::start(support::profile_server(&file));
    let (context, refused) = admitted.calls("get_context", json!({}));
    owner.leaves();

    assert!(!served, "{refusal}");
    assert!(
        refusal.contains(&format!("campaign-seat --launch {}", file.display())),
        "The refusal says how to start the seat's session: {refusal}"
    );
    assert!(!refusal.contains("You are playing"), "{refusal}");
    assert!(unheld.contains("no session holds it yet"), "{unheld}");
    assert!(launched, "{failure}");
    assert!(!refused, "{context}");
    assert!(
        context.contains("You are playing Ilse Varrow."),
        "{context}"
    );
}

#[test]
fn the_stand_ins_seat_server_serves_no_agent_session() {
    let machine = Machine::new();
    let mut owner = machine.table(&["--seat", "maren", "--hand-over", "garrow"]);
    owner.sees("Garrow Teague's seat is handed over");
    let shown = owner.sees("You are playing Maren Esk.");
    let file = command_with(&shown, "--seat").unwrap_or_else(|| panic!("{shown}"));

    // A Claude Code or Codex session that runs the stand-in's server gives its session's
    // identifier to it, as the client gives it to every command it runs.
    let with_session = ["CLAUDE_CODE_SESSION_ID", "CODEX_THREAD_ID"]
        .map(|variable| (variable, bare_server(&file, &[(variable, "a-session")])));
    let (by_hand, said) = bare_server(&file, &[]);
    owner.leaves();

    for (variable, (served, refusal)) in with_session {
        assert!(!served, "{variable}: {refusal}");
        assert!(
            refusal.contains("hand it over with =claude or =codex"),
            "{variable}: {refusal}"
        );
    }
    assert!(by_hand, "{said}");
    assert!(said.contains("You are playing Garrow Teague."), "{said}");
}
