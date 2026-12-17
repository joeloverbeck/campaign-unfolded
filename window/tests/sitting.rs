//! A sitting started with the one command, `campaign`, as the owner starts it: the real
//! `campaign` program in a scratch data folder, with the real table, the real seat bridge
//! and the real window, which sits an agent seat in place of a display. Stand-in clients
//! take the place of Claude Code: the real launcher, `campaign-seat --launch`, admits and
//! starts each in a terminal of the table's own `tmux` server, as it would start Claude
//! Code, and each shows a prompt, takes the line typed into it, and plays through the
//! seat's real bridge, which its profile names. A stand-in can be told to drop, to refuse
//! to continue, to stay silent and to leak.
//!
//! It needs `tmux` and a Vulkan adapter, so it runs in the local workspace check and not
//! in hosted CI, as the window's other tests do. A missing tool fails it.

#[path = "../../table/tests/support/mod.rs"]
mod support;

use campaign_table::admission::{Client, OPENING};
use campaign_table::scene::FREE_PLAY;
use campaign_window::composer::WORDS;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use unfolded_seat_client::Connection;

/// One sitting at a time: each window renders on the GPU.
static ONE_SITTING: Mutex<()> = Mutex::new(());

/// How long a sitting may take to show what the test waits for.
const PATIENCE: Duration = Duration::from_secs(120);

/// The scene's narration as the GM opens the first beat.
const MILL: &str = "Rain drums on the yard of Sallow Mill.";

/// What the table tells a waiting session when it closes.
const CLOSED: &str = "The table has closed.";

/// The public scene of free play, set up with the owner as Ilse and a stand-in for Claude
/// Code at every other seat.
const SET_UP: [&str; 13] = [
    "--set-up",
    "mill",
    "--free-play",
    "--play",
    "ilse",
    "--hand-over",
    "gm=claude",
    "--hand-over",
    "garrow=claude",
    "--hand-over",
    "maren=claude",
    "--store",
    "",
];

/// The stand-in client: an ignored test of this binary, which the stand-in `claude` on
/// the owner's PATH runs in place of a session, and which does nothing otherwise.
#[test]
#[ignore = "the stand-in for Claude Code that a sitting's launcher starts; it does nothing alone"]
fn stand_in_client() {
    let Some(here) = std::env::var_os("CAMPAIGN_STAND_IN") else {
        return;
    };
    let args = std::env::var("CAMPAIGN_STAND_IN_ARGS").unwrap_or_default();
    stand_in::play(Path::new(&here), &args);
}

mod stand_in {
    //! How a stand-in client plays, from the files the test writes beside it: its part,
    //! `parts/<seat>.json`, with its `mode` (`plays`, `silent`, `refuses` or `leaks`); the
    //! calls it is told to make, one JSON line each in `directions/<seat>-<epoch>`, or
    //! `{"drop": true}` to end; and, while a file `hold` lies there, nothing at all. It
    //! logs, in `logs/<seat>-<epoch>`, its process, its tool server's, the line typed into
    //! it, and each answer, as JSON lines in `answers/<seat>-<epoch>`.

    use super::support::play::Agent;
    use serde_json::{Value, json};
    use std::io::{BufRead, Write};
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::Command;
    use std::time::Duration;

    fn note(path: &Path, line: &str) {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        writeln!(file, "{line}").unwrap();
    }

    pub fn play(bin: &Path, args: &str) {
        let root = bin.parent().unwrap();
        let folder = std::env::current_dir().unwrap();
        let me = folder.file_name().unwrap().to_string_lossy().into_owned();
        let (seat, _) = me.rsplit_once('-').unwrap();
        let log = root.join("logs").join(&me);
        let logged = log.clone();
        std::panic::set_hook(Box::new(move |panic| {
            note(&logged, &format!("panic {panic}"))
        }));
        note(&log, &format!("pid {}", std::process::id()));
        note(&log, &format!("args {args}"));
        let part: Value = std::fs::read_to_string(root.join("parts").join(format!("{seat}.json")))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({"mode": "plays"}));
        let mode = part["mode"].as_str().unwrap_or("plays");
        if mode == "refuses" && args.contains("--continue") {
            eprintln!("No conversation found to continue");
            std::process::exit(1);
        }
        while root.join("hold").exists() {
            std::thread::sleep(Duration::from_millis(100));
        }
        // The seat's tool server, as its profile names it. It runs in a process group of
        // its own, as a client's server may, so that an interrupt in the client's terminal
        // reaches the client alone.
        let mcp: Value =
            serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap())
                .unwrap();
        let server = &mcp["mcpServers"]["campaign-seat"];
        let mut bridge = Command::new(server["command"].as_str().unwrap());
        bridge
            .args(
                server["args"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|arg| arg.as_str().unwrap()),
            )
            .envs(
                server["env"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(key, value)| (key, value.as_str().unwrap())),
            )
            .process_group(0);
        let mut agent = Agent::start(bridge);
        note(&log, &format!("bridge {}", agent.bridge.id()));
        agent.request("tools/list", json!({}));
        if mode == "leaks" {
            // Its seat was told the GM's own fact.
            let told = json!({"sent": {"jsonrpc": "2.0", "id": 99, "result": {"content":
                [{"type": "text", "text": "Hobb Carrow owes the Marlow moneylender forty \
                  silver. The men in grey mean to frighten him into paying, not to kill him, \
                  unless someone draws steel on them."}]}}});
            note(&folder.with_extension("jsonl"), &told.to_string());
        }
        print!("\u{276f} ");
        std::io::stdout().flush().unwrap();
        let mut typed = String::new();
        std::io::stdin().lock().read_line(&mut typed).unwrap();
        note(&log, &format!("typed {}", typed.trim_end()));
        if mode == "silent" {
            loop {
                std::thread::sleep(Duration::from_secs(3600));
            }
        }
        let directions = root.join("directions").join(&me);
        let answers = root.join("answers").join(&me);
        let mut done = 0;
        loop {
            let lines: Vec<String> = std::fs::read_to_string(&directions)
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect();
            for line in &lines[done.min(lines.len())..] {
                done += 1;
                let direction: Value = serde_json::from_str(line).unwrap();
                if direction["drop"] == true {
                    note(&log, "dropped");
                    std::process::exit(0);
                }
                let tool = direction["tool"].as_str().unwrap();
                let (text, error) = agent.calls(tool, direction["arguments"].clone());
                note(
                    &answers,
                    &json!({"tool": tool, "text": text, "error": error}).to_string(),
                );
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// A scratch machine for one sitting: the owner's PATH with the stand-in `claude`, their
/// data folder, the window program sitting an agent seat in place of a display, and a tmux
/// folder of its own.
struct Machine {
    dir: support::Scratch,
    /// What the terminal of the sitting started last showed, for a failure to tell.
    terminal: Mutex<Arc<Mutex<String>>>,
}

impl Machine {
    fn new() -> Self {
        let tmux = Command::new("tmux").arg("-V").output();
        assert!(
            tmux.is_ok_and(|out| out.status.success()),
            "A sitting's tests need tmux, which runs each seat's client"
        );
        let dir = support::Scratch::new();
        for folder in [
            "bin",
            "home",
            "share",
            "tmux",
            "parts",
            "logs",
            "directions",
            "answers",
        ] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        let machine = Self {
            dir,
            terminal: Mutex::default(),
        };
        support::install_script(
            &machine.path("bin/claude"),
            &format!(
                r#"#!/bin/sh
here=$(dirname "$0")
case "$1" in
  --version) echo "{version}"; exit 0 ;;
  auth) printf '{{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "configDirectory": "%s"}}\n' "$CLAUDE_CONFIG_DIR"; exit 0 ;;
esac
CAMPAIGN_STAND_IN="$here" CAMPAIGN_STAND_IN_ARGS="$*" exec '{test}' --exact stand_in_client --include-ignored --nocapture --test-threads 1 -q
"#,
                version = support::version_line(Client::ClaudeCode),
                test = std::env::current_exe().unwrap().display()
            ),
        );
        support::install_script(
            &machine.path("bin/window"),
            &format!(
                r#"#!/usr/bin/env bash
# The window, sitting an agent seat in place of a display. The command an agent runs
# returns once the seat it starts is ready, and the seat runs on apart from it; this stands
# for the window on a display, which runs until it closes: it lives as long as the seat,
# whose process it keeps in window.pid, and a stop ends the seat with it. A seat runs its
# frames only as it is asked, so a stop it has not heeded within two seconds is made a kill:
# what the window keeps, it has kept as it changed. A stop that comes before the seat is
# ready ends the seat as soon as it is known.
seat= stopping=
stop() {{
  stopping=1
  [[ -n $seat ]] || return
  kill -TERM "$seat" 2>/dev/null
  (sleep 2; kill -KILL "$seat" 2>/dev/null) &
}}
trap stop TERM INT HUP
'{window}' "$@" --agent-seat --seat-size 1280x720 --socket '{socket}' &
launcher=$!
while kill -0 "$launcher" 2>/dev/null; do
  [[ -n $seat ]] || seat=$(cat /proc/"$launcher"/task/*/children 2>/dev/null | tr ' ' '\n' | grep -m 1 .)
  sleep 0.05
done
wait "$launcher"
status=$?
[[ -n $seat ]] || exit 1
echo "$seat" > '{pid}'
if [[ -n $stopping ]]; then
  stop
elif ((status != 0)); then
  exit "$status"
fi
while kill -0 "$seat" 2>/dev/null; do
  sleep 0.1 &
  wait $!
done
"#,
                window = env!("CARGO_BIN_EXE_campaign-window"),
                socket = machine.window_socket().display(),
                pid = machine.path("window.pid").display()
            ),
        );
        for flag in ["--confirm-no-extra-usage", "--record-client-check"] {
            let out = Command::new(support::program("campaign-table"))
                .args([flag, "claude"])
                .env_clear()
                .envs(machine.env())
                .stdin(Stdio::null())
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{flag}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        machine
    }

    fn path(&self, path: &str) -> PathBuf {
        self.dir.path().join(path)
    }

    /// The private data folder of Campaign on this machine.
    fn data(&self) -> PathBuf {
        self.path("share/campaign-unfolded")
    }

    fn store(&self) -> PathBuf {
        self.data().join("mill.sqlite")
    }

    fn window_socket(&self) -> PathBuf {
        self.path("window.sock")
    }

    /// The owner's environment on this machine.
    fn env(&self) -> Vec<(&'static str, OsString)> {
        vec![
            (
                "PATH",
                format!("{}:/usr/bin:/bin", self.path("bin").display()).into(),
            ),
            ("HOME", self.path("home").into()),
            ("XDG_DATA_HOME", self.path("share").into()),
            ("CAMPAIGN_WINDOW_PROGRAM", self.path("bin/window").into()),
            ("TMUX_TMPDIR", self.path("tmux").into()),
        ]
    }

    /// The owner runs `campaign` with `args` in a terminal of its own.
    fn starts(&self, args: &[&str]) -> Sitting {
        let program = support::program("campaign");
        if let Some(changed) = support::built_before(&program) {
            panic!(
                "{} was built before {} changed: rebuild it with `cargo build --locked -p \
                 campaign-table`",
                program.display(),
                changed.display()
            );
        }
        let store = self.store();
        let args: Vec<&str> = args
            .iter()
            .map(|arg| {
                if arg.is_empty() {
                    store.to_str().unwrap()
                } else {
                    arg
                }
            })
            .collect();
        let mut child = Command::new(program)
            .args(&args)
            .env_clear()
            .envs(self.env())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .expect("campaign starts");
        let typing = child.stdin.take();
        let shown = Arc::new(Mutex::new(String::new()));
        *self.terminal.lock().unwrap() = shown.clone();
        for mut output in [
            Box::new(child.stdout.take().unwrap()) as Box<dyn Read + Send>,
            Box::new(child.stderr.take().unwrap()),
        ] {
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
        }
        Sitting {
            child,
            typing,
            shown,
            read: 0,
        }
    }

    /// Hold every stand-in before it reaches its tool server, or let them go.
    fn holds(&self, held: bool) {
        let hold = self.path("hold");
        if held {
            std::fs::write(hold, "").unwrap();
        } else {
            let _ = std::fs::remove_file(hold);
        }
    }

    /// Forget what the last sitting's window and stand-ins did, for the next sitting's to
    /// do afresh: a stand-in of a seat reads its directions from the start.
    fn starts_afresh(&self) {
        for kept in ["directions", "answers", "logs"] {
            for file in std::fs::read_dir(self.path(kept)).unwrap() {
                std::fs::remove_file(file.unwrap().path()).unwrap();
            }
        }
        for gone in [self.data().join("mill.window.log"), self.path("window.pid")] {
            std::fs::remove_file(gone).unwrap();
        }
    }

    /// Give `seat`'s stand-in the part `mode`.
    fn part(&self, seat: &str, mode: &str) {
        std::fs::write(
            self.path(&format!("parts/{seat}.json")),
            json!({"mode": mode}).to_string(),
        )
        .unwrap();
    }

    /// Tell `seat`'s stand-in of controller 1 to end, as a client that drops does.
    fn drops(&self, seat: &str) {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path(&format!("directions/{seat}-1")))
            .unwrap();
        writeln!(file, "{}", json!({"drop": true})).unwrap();
    }

    /// Tell `seat`'s stand-in of controller 1 to call `tool` with `arguments`.
    fn directs(&self, seat: &str, tool: &str, arguments: Value) {
        self.directs_as(&format!("{seat}-1"), tool, arguments);
    }

    /// Tell the stand-in `who`, a seat and its controller epoch as `garrow-2`, to call
    /// `tool` with `arguments`.
    fn directs_as(&self, who: &str, tool: &str, arguments: Value) {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path(&format!("directions/{who}")))
            .unwrap();
        writeln!(file, "{}", json!({"tool": tool, "arguments": arguments})).unwrap();
    }

    /// The answers the stand-in `who` has had.
    fn answers_of(&self, who: &str) -> Vec<Value> {
        std::fs::read_to_string(self.path(&format!("answers/{who}")))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// Tell `seat`'s stand-in to call `tool`, and wait for its answer, which must not be
    /// an error.
    fn plays(&self, seat: &str, tool: &str, arguments: Value) -> String {
        self.plays_as(&format!("{seat}-1"), tool, arguments)
    }

    /// Tell the stand-in `who` to call `tool`, and wait for its answer, which must not be
    /// an error.
    fn plays_as(&self, who: &str, tool: &str, arguments: Value) -> String {
        let before = self.answers_of(who).len();
        self.directs_as(who, tool, arguments);
        let started = Instant::now();
        loop {
            if let Some(answer) = self.answers_of(who).get(before) {
                assert_eq!(answer["error"], false, "{who}'s {tool}: {answer}");
                return answer["text"].as_str().unwrap().to_owned();
            }
            assert!(
                started.elapsed() < PATIENCE,
                "{who}'s {tool} was never answered. It logged:\n{}\nThe terminal showed:\n{}",
                self.log_of(who),
                self.terminal.lock().unwrap().lock().unwrap()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// What `seat`'s stand-in of controller 1 logged.
    fn log(&self, seat: &str) -> String {
        self.log_of(&format!("{seat}-1"))
    }

    /// What the stand-in `who` logged.
    fn log_of(&self, who: &str) -> String {
        std::fs::read_to_string(self.path(&format!("logs/{who}"))).unwrap_or_default()
    }

    /// The processes the stand-in `who` logged: its client and its tool server.
    fn processes_of(&self, who: &str) -> Vec<u32> {
        self.log_of(who)
            .lines()
            .filter_map(|line| {
                ["pid ", "bridge "]
                    .iter()
                    .find_map(|label| line.strip_prefix(label))
            })
            .map(|pid| pid.parse().unwrap())
            .collect()
    }

    /// The stand-ins that have started, each as its seat and controller epoch.
    fn stand_ins(&self) -> Vec<String> {
        let mut who: Vec<String> = std::fs::read_dir(self.path("logs"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        who.sort();
        who
    }

    /// Wait until every process the stand-in `who` logged has ended.
    fn until_ended(&self, who: &str) {
        let started = Instant::now();
        let running = || -> Vec<u32> {
            self.processes_of(who)
                .into_iter()
                .filter(|pid| !ended(*pid))
                .collect()
        };
        while !running().is_empty() {
            assert!(
                started.elapsed() < PATIENCE,
                "{who}'s client still runs: {:?}\nThe terminal showed:\n{}",
                running(),
                self.terminal.lock().unwrap().lock().unwrap()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The tables the owner has set up, as `campaign` keeps them.
    fn arrangement(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.data().join("tables.json")).unwrap())
            .unwrap()
    }

    /// Nothing of the sitting runs: no client, no window and no tmux server.
    fn nothing_runs(&self) {
        let started = Instant::now();
        let running = || {
            let mut running: Vec<u32> = self
                .clients()
                .into_iter()
                .filter(|pid| !ended(*pid))
                .collect();
            running.extend(self.window().filter(|pid| !ended(*pid)));
            running
        };
        while !running().is_empty() && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(running(), Vec::<u32>::new(), "A client or the window runs");
        assert!(!self.tmux_serves(), "The table's tmux server still runs");
    }

    /// The processes the stand-ins logged: each client and its tool server.
    fn clients(&self) -> Vec<u32> {
        let mut pids = Vec::new();
        for entry in std::fs::read_dir(self.path("logs")).unwrap() {
            let log = std::fs::read_to_string(entry.unwrap().path()).unwrap();
            for line in log.lines() {
                for label in ["pid ", "bridge "] {
                    if let Some(pid) = line.strip_prefix(label) {
                        pids.push(pid.parse().unwrap());
                    }
                }
            }
        }
        pids
    }

    /// The record of the conversations of `seat`'s sessions of controller 1.
    fn record(&self, seat: &str) -> String {
        std::fs::read_to_string(self.data().join(format!("mill.seats/{seat}-1.jsonl")))
            .unwrap_or_default()
    }

    /// The window's process, once its seat is ready.
    fn window(&self) -> Option<u32> {
        std::fs::read_to_string(self.path("window.pid"))
            .ok()?
            .trim()
            .parse()
            .ok()
    }

    /// Whether a tmux server still runs in this machine's tmux folder.
    fn tmux_serves(&self) -> bool {
        let mut sockets = Vec::new();
        for folder in std::fs::read_dir(self.path("tmux")).unwrap() {
            for socket in std::fs::read_dir(folder.unwrap().path())
                .into_iter()
                .flatten()
            {
                sockets.push(socket.unwrap().path());
            }
        }
        sockets.iter().any(|socket| {
            Command::new("tmux")
                .arg("-S")
                .arg(socket)
                .arg("list-sessions")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        })
    }

    /// The scene as the store holds it, as the owner's report of free play gives it.
    fn scene(&self) -> String {
        campaign_table::sitting::report(&self.store(), &FREE_PLAY, None).unwrap()
    }
}

impl Drop for Machine {
    /// End this machine's window, tmux servers and stand-ins, whatever the test left
    /// running.
    fn drop(&mut self) {
        if let Some(window) = self.window() {
            let _ = Command::new("kill")
                .args(["-KILL", &window.to_string()])
                .stderr(Stdio::null())
                .status();
        }
        for folder in std::fs::read_dir(self.path("tmux")).into_iter().flatten() {
            for socket in std::fs::read_dir(folder.unwrap().path())
                .into_iter()
                .flatten()
            {
                let _ = Command::new("tmux")
                    .arg("-S")
                    .arg(socket.unwrap().path())
                    .arg("kill-server")
                    .stderr(Stdio::null())
                    .status();
            }
        }
        for pid in self.clients() {
            let _ = Command::new("kill")
                .args(["-KILL", &pid.to_string()])
                .stderr(Stdio::null())
                .status();
        }
    }
}

/// The `campaign` command running in the owner's terminal.
struct Sitting {
    child: Child,
    typing: Option<ChildStdin>,
    shown: Arc<Mutex<String>>,
    read: usize,
}

impl Sitting {
    /// Wait until the terminal shows `text` after what was already read: what it showed up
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
                "The terminal never showed {text:?} after:\n{}",
                &shown[self.read..]
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Wait until the terminal has shown each of `texts`, in any order, after what was
    /// already read: what it showed up to the last of them.
    fn shows_all(&mut self, texts: &[String]) -> String {
        let started = Instant::now();
        loop {
            let shown = self.shown.lock().unwrap().clone();
            let unread = &shown[self.read..];
            let ends: Option<Vec<usize>> = texts
                .iter()
                .map(|text| unread.find(text.as_str()).map(|at| at + text.len()))
                .collect();
            if let Some(last) = ends.and_then(|ends| ends.into_iter().max()) {
                let seen = unread[..last].to_owned();
                self.read += last;
                return seen;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The terminal never showed all of {texts:?} after:\n{unread}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The owner types `line` at the command's terminal.
    fn types(&mut self, line: &str) {
        let typing = self.typing.as_mut().expect("The terminal takes input");
        writeln!(typing, "{line}").unwrap();
        typing.flush().unwrap();
    }

    /// Everything the terminal showed.
    fn everything(&self) -> String {
        self.shown.lock().unwrap().clone()
    }

    /// Wait for the command to end, which it must by itself and cleanly: what the terminal
    /// showed.
    fn ends(&mut self) -> String {
        let started = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                // What was still on its way to the terminal.
                std::thread::sleep(Duration::from_millis(200));
                assert!(status.success(), "{status}:\n{}", self.everything());
                return self.everything();
            }
            assert!(
                started.elapsed() < PATIENCE,
                "campaign did not end:\n{}",
                self.everything()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Send `signal` to the command's process group, as a terminal does.
    fn signals_group(&self, signal: &str) {
        let group = format!("-{}", self.child.id());
        let sent = Command::new("kill")
            .args([signal, "--", &group])
            .status()
            .unwrap();
        assert!(sent.success());
    }
}

impl Drop for Sitting {
    fn drop(&mut self) {
        self.typing = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Whether process `pid` has ended: gone, or ended and not yet collected.
fn ended(pid: u32) -> bool {
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Err(_) => true,
        Ok(stat) => {
            stat.rsplit_once(')')
                .and_then(|(_, after)| after.split_whitespace().next())
                == Some("Z")
        }
    }
}

/// The owner's window at its agent seat.
struct Window {
    socket: PathBuf,
}

impl Window {
    /// The window the sitting opened, once its seat is ready.
    fn opened(machine: &Machine) -> Self {
        Self::opened_as(machine, 1)
    }

    /// The `nth` window the sitting opened, once its seat is ready.
    fn opened_as(machine: &Machine, nth: usize) -> Self {
        let log = machine.data().join("mill.window.log");
        let started = Instant::now();
        loop {
            let said = std::fs::read_to_string(&log).unwrap_or_default();
            if said.matches("\"status\":\"ready\"").count() >= nth {
                break;
            }
            assert!(
                !said.contains("\"status\":\"refused\"") && started.elapsed() < PATIENCE,
                "The window's seat did not start:\n{said}\n{}",
                std::fs::read_to_string(machine.path("window.sock.log")).unwrap_or_default()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        Self {
            socket: machine.window_socket(),
        }
    }

    fn ask(&self, request: &Value) -> Value {
        let started = Instant::now();
        let line = Connection::open(&self.socket)
            .expect("The window's seat listens")
            .ask(&request.to_string(), || {
                if started.elapsed() < PATIENCE {
                    Ok(())
                } else {
                    Err("The window's seat did not answer")
                }
            })
            .expect("The window's seat answers")
            .expect("The window's seat answers with a line");
        serde_json::from_slice(&line).expect("The window's seat answers in JSON")
    }

    fn settled(&self) -> Value {
        self.ask(&json!({"op": "settle"}))
    }

    /// Settle until the window's report shows what `done` looks for: that response.
    fn until(&self, what: &str, done: impl Fn(&Value) -> bool) -> Value {
        let started = Instant::now();
        loop {
            let response = self.settled();
            if response["settled"] == true && done(&response["observation"]) {
                return response;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The window never showed {what}: {:#}",
                response["observation"]
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Type `text` key by key into the field `field`: the window's response once settled.
    fn types(&self, field: &str, text: &str) -> Value {
        for typed in text.chars() {
            let key = match typed {
                ' ' => "Space".to_owned(),
                typed => typed.to_string(),
            };
            let revision = self.ask(&json!({"op": "observe"}))["revision"].clone();
            let answer =
                self.ask(&json!({"op": "key", "key": key, "revision": revision, "focused": field}));
            assert_eq!(answer["status"], "pressed", "{answer:#}");
        }
        self.settled()
    }

    /// Press the control named `name`, as the journal's are: the seat's answer.
    fn activates(&self, name: &str) -> Value {
        let revision = self.settled()["revision"].clone();
        self.ask(&json!({"op": "activate", "revision": revision, "component": name}))
    }

    /// Press the panel's or the rail's control `choice`: the seat's answer.
    fn presses(&self, choice: &str) -> Value {
        let revision = self.settled()["revision"].clone();
        self.ask(&json!({"op": "activate", "revision": revision, "choice": choice}))
    }
}

/// The names of the panel's acts in a window's response.
fn acts_of(response: &Value) -> Vec<String> {
    response["table"]["sitting"]["acts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|act| act["choice"].as_str().map(str::to_owned))
        .collect()
}

/// A note the owner writes in the journal, which no client, log or terminal may show.
const PLANTED: &str = "the miller hides the ledger under the third stair";

/// The seats' names, as the terminal gives them.
const NAMES: [&str; 3] = ["The GM", "Garrow Teague", "Maren Esk"];

/// A sitting of the public scene in the middle of its first beat: the GM opened it and
/// waits, Garrow has had his say and waits, Maren has had hers and waits, and the owner, at
/// the window as Ilse, has drafted theirs. What the terminal showed as the seats arrived.
struct MidBeat {
    machine: Machine,
    sitting: Sitting,
    window: Window,
    draft: String,
    arrived: String,
    /// How many lines each seat's record held, in the order of `NAMES`, before the
    /// sitting was left.
    told: [usize; 3],
}

impl MidBeat {
    fn new() -> Self {
        let machine = Machine::new();
        let mut sitting = machine.starts(&SET_UP);
        sitting.sees("The window opens for Ilse Varrow");
        let window = Window::opened(&machine);
        let arrived = sitting.shows_all(
            &NAMES.map(|name| format!("{name}'s inspection after its first call passed.")),
        );
        for seat in ["gm", "garrow", "maren"] {
            machine.plays(seat, "get_context", json!({}));
        }
        machine.plays(
            "gm",
            "open_beat",
            json!({"beat": 1, "parts": [{"words": MILL}]}),
        );
        machine.plays(
            "garrow",
            "say",
            json!({"beat": 1, "words": "I take the yard.", "pass": true}),
        );
        machine.plays(
            "maren",
            "say",
            json!({"beat": 1, "words": "I watch the wheel.", "pass": true}),
        );
        for seat in ["gm", "garrow", "maren"] {
            machine.directs(seat, "wait_for_event", json!({}));
        }
        window.until("Maren's say", |report| {
            report.to_string().contains("I watch the wheel.")
        });
        let draft = "I keep my hood up".to_owned();
        let drafted = window.types(WORDS, &draft);
        assert_eq!(drafted["observation"]["composer"]["words"], draft.as_str());
        // Each wait reaches the table and is held.
        std::thread::sleep(Duration::from_secs(1));
        let told = ["gm", "garrow", "maren"].map(|seat| machine.record(seat).lines().count());
        Self {
            told,
            machine,
            sitting,
            window,
            draft,
            arrived,
        }
    }

    /// The sitting was left: nothing of it runs, and what it kept is as it was left.
    /// `scene` is the scene as the store held it before.
    fn left(&mut self, scene: &str) {
        let shown = self.sitting.ends();
        assert!(
            shown.contains("Everything is saved and closed"),
            "The terminal did not say that everything is saved and closed:\n{shown}"
        );
        assert!(
            shown.contains("To come back to it: campaign\n"),
            "The terminal did not say how to come back:\n{shown}"
        );
        let started = Instant::now();
        let running = || {
            let mut running: Vec<u32> = self
                .machine
                .clients()
                .into_iter()
                .filter(|pid| !ended(*pid))
                .collect();
            running.extend(self.machine.window().filter(|pid| !ended(*pid)));
            running
        };
        while !running().is_empty() && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(100));
        }
        let still: Vec<String> = running()
            .into_iter()
            .map(|pid| {
                let line = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
                format!(
                    "{pid}: {}",
                    String::from_utf8_lossy(&line).replace('\0', " ")
                )
            })
            .collect();
        assert!(
            still.is_empty(),
            "A client or the window still runs: {still:?}\nThe terminal showed:\n{}",
            self.sitting.everything()
        );
        assert!(
            !self.machine.tmux_serves(),
            "The table's tmux server still runs"
        );
        assert!(
            !self.machine.store().with_extension("sock").exists(),
            "The table's socket is still there"
        );
        assert_eq!(self.machine.scene(), scene, "The store holds another scene");
        let drafts: Value = serde_json::from_str(
            &std::fs::read_to_string(self.machine.store().with_extension("drafts")).unwrap(),
        )
        .unwrap();
        assert_eq!(drafts["Ilse Varrow"]["say"]["words"], self.draft.as_str());
        let reading: Value = serde_json::from_str(
            &std::fs::read_to_string(self.machine.store().with_extension("reading")).unwrap(),
        )
        .unwrap();
        assert!(
            reading.to_string().contains("Ilse Varrow"),
            "The reading position is not kept: {reading}"
        );
        // No seat was told that the owner left: since the sitting was left, a seat was told
        // nothing but what any table tells a wait it holds as it closes, and each seat's
        // held wait was answered so.
        for (seat, before) in ["gm", "garrow", "maren"].into_iter().zip(&self.told) {
            let record = self.machine.record(seat);
            let told: Vec<&str> = record
                .lines()
                .skip(*before)
                .filter(|line| line.starts_with("{\"sent\""))
                .collect();
            assert!(
                told.iter().all(|line| line.contains(CLOSED)) && !told.is_empty(),
                "{seat} was told, after the sitting was left: {told:#?}"
            );
        }
    }
}

#[test]
fn a_table_set_up_and_started_with_one_command_is_left_from_the_panel_in_the_middle_of_a_beat() {
    let _one = ONE_SITTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mid = MidBeat::new();
    // The command opened every seat's client through the launcher, which typed its line
    // once, when its prompt showed.
    for seat in ["gm", "garrow", "maren"] {
        let log = mid.machine.log(seat);
        assert!(log.contains(" --mcp-config mcp.json "), "{log}");
        let typed: Vec<&str> = log
            .lines()
            .filter(|line| line.starts_with("typed "))
            .collect();
        assert_eq!(typed, [format!("typed {OPENING}")], "{seat}: {log}");
    }
    assert!(
        mid.arrived
            .contains("Starting Garrow Teague's Claude Code session."),
        "{}",
        mid.arrived
    );
    let scene = mid.machine.scene();
    assert!(scene.contains("I watch the wheel."), "{scene}");

    let panel = mid.window.settled();
    assert_eq!(
        acts_of(&panel),
        ["leave-for-now", "end-scene"],
        "{:#}",
        panel["table"]["sitting"]
    );
    // The arrangement is kept in the private data folder, for the owner alone, and holds
    // no credential, no client and nothing of the fiction: the store says who plays each
    // seat.
    let arrangement = mid.machine.data().join("tables.json");
    let mode = std::fs::metadata(&arrangement)
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600, "Only the owner reads the arrangement");
    let kept: Value =
        serde_json::from_str(&std::fs::read_to_string(&arrangement).unwrap()).unwrap();
    assert_eq!(
        kept,
        json!({"last": "mill", "tables": {"mill": {
            "store": mid.machine.store(), "scene": "free-play", "character": "ilse"}}})
    );

    let mut mid = mid;
    let left = mid.window.presses("leave-for-now");
    // The window closes at once.
    assert_eq!(left["status"], "exited", "{left:#}");
    mid.left(&scene);
}

#[test]
fn closing_the_window_leaves_and_the_bare_command_reopens_the_table_with_its_journal_kept_to_the_window_which_takes_a_draft_before_any_seat_has_called()
 {
    let _one = ONE_SITTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut mid = MidBeat::new();
    let scene = mid.machine.scene();
    // The owner writes a note of their own in the journal, which is the window's alone.
    let pressed = mid.window.activates("journal:write");
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    mid.window.settled();
    let noted = mid.window.types("journal:note:0", PLANTED);
    assert_eq!(noted["observation"]["journal"]["notes"][0]["text"], PLANTED);
    let closed = mid.window.ask(&json!({"op": "quit"}));
    assert_eq!(closed["status"], "bye", "{closed:#}");
    mid.left(&scene);

    // The bare command opens the table last opened. Every stand-in is held before it
    // reaches its tool server, and the window takes the owner's draft all the same.
    mid.machine.holds(true);
    let records = ["gm", "garrow", "maren"].map(|seat| mid.machine.record(seat));
    mid.machine.starts_afresh();
    mid.sitting = mid.machine.starts(&[]);
    mid.sitting.sees("The table mill is open");
    mid.sitting.sees("The window opens for Ilse Varrow");
    mid.window = Window::opened(&mid.machine);
    let reopened = mid.window.until("the kept draft", |report| {
        report["composer"]["words"] == mid.draft.as_str()
    });
    assert!(
        reopened["observation"]
            .to_string()
            .contains("I watch the wheel."),
        "The reopened table shows the same beat"
    );
    assert_eq!(
        reopened["observation"]["journal"]["notes"][0]["text"], PLANTED,
        "The journal is kept across leaving and coming back"
    );
    mid.draft.push_str(" and wait");
    let drafted = mid.window.types(WORDS, " and wait");
    assert_eq!(
        drafted["observation"]["composer"]["words"],
        mid.draft.as_str()
    );
    for (seat, record) in ["gm", "garrow", "maren"].into_iter().zip(&records) {
        assert_eq!(&mid.machine.record(seat), record, "{seat} called the table");
    }
    mid.machine.holds(false);
    mid.sitting
        .shows_all(&NAMES.map(|name| format!("{name}'s inspection after its first call passed.")));
    for seat in ["gm", "garrow", "maren"] {
        mid.machine.plays(seat, "get_context", json!({}));
        mid.machine.directs(seat, "wait_for_event", json!({}));
    }
    std::thread::sleep(Duration::from_secs(1));
    mid.told = ["gm", "garrow", "maren"].map(|seat| mid.machine.record(seat).lines().count());
    mid.sitting.signals_group("-INT");
    mid.left(&scene);

    // What the owner wrote in the journal reached no client, no log and not the terminal:
    // the journal's own file alone holds it. The window here is an agent seat, whose
    // launcher puts the seat's first report of the window, journal and all, in the window's
    // log; that line stands for the owner's own sight of the window, which a window on a
    // display does not write.
    assert!(!mid.sitting.everything().contains(PLANTED));
    let mut holding = Vec::new();
    let mut folders = vec![mid.machine.path("")];
    while let Some(folder) = folders.pop() {
        for found in std::fs::read_dir(&folder).unwrap() {
            let found = found.unwrap();
            let kind = found.file_type().unwrap();
            if kind.is_dir() {
                folders.push(found.path());
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let bytes = std::fs::read(found.path()).unwrap();
            let text = String::from_utf8_lossy(&bytes);
            let telling: Vec<String> = text
                .lines()
                .filter(|line| line.contains(PLANTED))
                .filter(|line| {
                    !line.starts_with("{\"adapter\"") || !line.contains("\"mode\":\"seat\"")
                })
                .map(|line| line.get(..200).unwrap_or(line).to_owned())
                .collect();
            if !telling.is_empty() {
                holding.push((found.path(), telling));
            }
        }
    }
    let journal = mid.machine.store().with_extension("journal");
    holding.retain(|(file, _)| *file != journal);
    assert!(
        holding.is_empty(),
        "Only the journal holds the owner's note: {holding:#?}"
    );
    assert!(
        std::fs::read_to_string(journal).unwrap().contains(PLANTED),
        "The journal holds the note"
    );
}

#[test]
fn an_interrupt_at_the_terminal_leaves_in_the_middle_of_a_beat() {
    let _one = ONE_SITTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut mid = MidBeat::new();
    let scene = mid.machine.scene();
    // Ctrl-C reaches the terminal's foreground process group.
    mid.sitting.signals_group("-INT");
    mid.left(&scene);
}

#[test]
fn closing_the_terminal_leaves_in_the_middle_of_a_beat() {
    let _one = ONE_SITTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut mid = MidBeat::new();
    let scene = mid.machine.scene();
    // The terminal hangs up its foreground process group, and its input ends.
    mid.sitting.signals_group("-HUP");
    mid.sitting.typing = None;
    mid.left(&scene);
}

#[test]
fn a_window_that_fails_leaves_in_the_middle_of_a_beat() {
    let _one = ONE_SITTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut mid = MidBeat::new();
    let scene = mid.machine.scene();
    let window = mid.machine.window().expect("The window runs");
    let killed = Command::new("kill")
        .args(["-KILL", &window.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    mid.left(&scene);
}

#[test]
fn the_terminal_says_whether_each_seats_inspection_passed_and_when_a_client_drops() {
    let _one = ONE_SITTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let machine = Machine::new();
    // Garrow's seat is told the GM's own fact; Maren's client stays silent.
    machine.part("garrow", "leaks");
    machine.part("maren", "silent");
    let mut sitting = machine.starts(&SET_UP);
    let arrived = sitting.shows_all(&[
        "The GM's inspection after its first call passed.".to_owned(),
        "Garrow Teague's inspection after its first call failed.".to_owned(),
        "Maren Esk's inspection after its first call passed.".to_owned(),
        "Maren Esk's client is up.".to_owned(),
    ]);
    // The report stays with the inspection: the terminal names no passage.
    assert!(!arrived.contains("Marlow"), "{arrived}");
    assert!(
        arrived.contains("--inspect "),
        "The terminal says where the report is:\n{arrived}"
    );
    // The GM's client drops; the owner alone is told.
    machine.plays("gm", "get_context", json!({}));
    machine.drops("gm");
    sitting.sees("Only you see this: The GM's client has ended.");
    // Maren's silent client called nothing.
    assert!(!machine.record("maren").contains("tools/call"));
    let window = Window::opened(&machine);
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.sees("Everything is saved and closed");
    sitting.ends();
    assert!(!machine.tmux_serves(), "The table's tmux server still runs");
}

/// The seats' first calls in a sitting of `SET_UP`: each seat's inspection passed, and each
/// read its context.
fn seated(machine: &Machine, sitting: &mut Sitting) {
    sitting
        .shows_all(&NAMES.map(|name| format!("{name}'s inspection after its first call passed.")));
    for seat in ["gm", "garrow", "maren"] {
        machine.plays(seat, "get_context", json!({}));
    }
}

#[test]
fn handing_a_seat_over_in_a_sitting_closes_its_old_client_and_starts_the_new_one_and_taking_one_back_closes_its_client()
 {
    let _one = ONE_SITTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let machine = Machine::new();
    let mut sitting = machine.starts(&SET_UP);
    seated(&machine, &mut sitting);
    machine.plays(
        "gm",
        "open_beat",
        json!({"beat": 1, "parts": [{"words": MILL}]}),
    );

    // Codex is not installed here, so it is not ready: the hand-over is refused, and
    // Garrow's client plays on.
    sitting.types("/hand-over garrow=codex");
    let refused = sitting.sees("plays on.");
    assert!(
        refused.contains("Codex (not found): not ready"),
        "{refused}"
    );
    machine.plays("garrow", "get_context", json!({}));
    assert_eq!(machine.stand_ins(), ["garrow-1", "gm-1", "maren-1"]);

    // Garrow's say is still owed when his seat is handed over to Claude Code.
    sitting.types("/hand-over garrow=claude");
    let handed = sitting.sees("Garrow Teague's client is up.");
    assert!(
        handed.contains("Garrow Teague's old client has closed.")
            && handed.contains("Starting Garrow Teague's Claude Code session.")
            && handed.contains("Garrow Teague's inspection after its first call passed."),
        "{handed}"
    );
    // The old client ended, and the new one started without a second command, typed its
    // opening once.
    machine.until_ended("garrow-1");
    let typed: Vec<String> = machine
        .log_of("garrow-2")
        .lines()
        .filter(|line| line.starts_with("typed "))
        .map(str::to_owned)
        .collect();
    assert_eq!(typed, [format!("typed {OPENING}")]);
    // The outgoing controller is refused: its credential, presented again by its own tool
    // server, holds nothing.
    let mut outgoing = support::play::Agent::admitted(&machine.data().join("mill.garrow.1.seat"));
    let (said, refused) = outgoing.calls("get_context", json!({}));
    assert!(
        refused && said.contains("That credential holds no seat at this table."),
        "The outgoing controller still plays: {said}"
    );
    drop(outgoing);
    // The incoming controller's context states the seat's open work.
    let context = machine.plays_as("garrow-2", "get_context", json!({}));
    assert!(
        context.contains("Needs your response: Your say in beat 1"),
        "{context}"
    );
    // Only the owner is told, and not that a client ended.
    assert!(
        !sitting.everything().contains("Only you see this"),
        "{}",
        sitting.everything()
    );

    // Taking a seat back closes its client.
    sitting.types("/take-back maren");
    let taken = sitting.sees("Maren Esk's client has closed.");
    assert!(taken.contains("Maren Esk's seat is yours again"), "{taken}");
    machine.until_ended("maren-1");
    assert_eq!(
        machine.stand_ins(),
        ["garrow-1", "garrow-2", "gm-1", "maren-1"]
    );

    let window = Window::opened(&machine);
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.sees("Everything is saved and closed");
    sitting.ends();
    machine.nothing_runs();
}

/// What the owner drafts and notes as Ilse, and as Maren.
const ILSE_DRAFT: &str = "I keep my hood up";
const ILSE_NOTE: &str = "Hobb owes someone";
const MAREN_DRAFT: &str = "I count the sacks";

#[test]
fn changing_character_in_a_sitting_opens_the_window_for_the_new_one_with_its_drafts_and_journal_and_the_next_start_opens_the_same()
 {
    let _one = ONE_SITTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let machine = Machine::new();
    let mut sitting = machine.starts(&SET_UP);
    seated(&machine, &mut sitting);
    machine.plays(
        "gm",
        "open_beat",
        json!({"beat": 1, "parts": [{"words": MILL}]}),
    );
    let window = Window::opened(&machine);
    window.until("the open beat", |report| {
        report["composer"]["form"] == "say"
    });
    window.types(WORDS, ILSE_DRAFT);
    assert_eq!(window.activates("journal:write")["status"], "activated");
    window.settled();
    let noted = window.types("journal:note:0", ILSE_NOTE);
    assert_eq!(
        noted["observation"]["journal"]["notes"][0]["text"],
        ILSE_NOTE
    );
    let ilse = machine.window().expect("Ilse's window runs");

    // Maren's seat is taken back, and the owner plays her at the window.
    sitting.types("/take-back maren");
    sitting.sees("Maren Esk's client has closed.");
    sitting.types("/sit maren");
    sitting.sees("The window opens for Maren Esk");
    let window = Window::opened_as(&machine, 2);
    let maren = window.until("Maren's window", |report| report["plays"] == "Maren Esk");
    // The window it replaces has closed.
    assert!(ended(ilse), "Ilse's window still runs");
    assert_eq!(maren["observation"]["composer"]["words"], "");
    assert_eq!(maren["observation"]["journal"]["notes"], json!([]));
    window.types(WORDS, MAREN_DRAFT);
    let maren = machine.window().expect("Maren's window runs");

    // Back to Ilse, with her draft and her journal.
    sitting.types("/sit ilse");
    sitting.sees("The window opens for Ilse Varrow");
    let window = Window::opened_as(&machine, 3);
    let ilse = window.until("Ilse's window", |report| report["plays"] == "Ilse Varrow");
    assert!(ended(maren), "Maren's window still runs");
    assert_eq!(ilse["observation"]["composer"]["words"], ILSE_DRAFT);
    assert_eq!(
        ilse["observation"]["journal"]["notes"][0]["text"],
        ILSE_NOTE
    );

    // And to Maren again, whose draft is hers.
    sitting.types("/sit maren");
    sitting.sees("The window opens for Maren Esk");
    let window = Window::opened_as(&machine, 4);
    let maren = window.until("Maren's window", |report| report["plays"] == "Maren Esk");
    assert_eq!(maren["observation"]["composer"]["words"], MAREN_DRAFT);
    assert_eq!(maren["observation"]["journal"]["notes"], json!([]));

    // The sitting went on through every change: the command runs, and the seats play.
    assert!(sitting.child.try_wait().unwrap().is_none());
    assert!(
        !sitting.everything().contains("leaving for now"),
        "{}",
        sitting.everything()
    );
    machine.plays("gm", "get_context", json!({}));
    assert_eq!(machine.stand_ins(), ["garrow-1", "gm-1", "maren-1"]);
    // Each character's reading position is kept apart, as their drafts are.
    let reading = std::fs::read_to_string(machine.store().with_extension("reading")).unwrap();
    assert!(
        reading.contains("Ilse Varrow") && reading.contains("Maren Esk"),
        "{reading}"
    );

    // Ilse's seat is handed over, and the arrangement names the character the owner plays.
    sitting.types("/hand-over ilse=claude");
    sitting.sees("Ilse Varrow's client is up.");
    assert_eq!(
        machine.arrangement()["tables"]["mill"]["character"],
        "maren"
    );
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.sees("Everything is saved and closed");
    sitting.ends();
    machine.nothing_runs();

    // The next start opens the same character and clients.
    machine.starts_afresh();
    let mut sitting = machine.starts(&[]);
    let opened = sitting.sees("The window opens for Maren Esk");
    assert!(!opened.contains("Ilse Varrow's"), "{opened}");
    let started = sitting.shows_all(&[
        "The GM's inspection after its first call passed.".to_owned(),
        "Garrow Teague's inspection after its first call passed.".to_owned(),
        "Ilse Varrow's inspection after its first call passed.".to_owned(),
    ]);
    assert!(!started.contains("Starting Maren Esk's"), "{started}");
    let window = Window::opened(&machine);
    let maren = window.until("Maren's window", |report| {
        report["plays"] == "Maren Esk" && report["composer"]["words"] == MAREN_DRAFT
    });
    assert_eq!(maren["observation"]["state"], "playing");
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.ends();
    machine.nothing_runs();
}

#[test]
fn handing_over_the_character_the_owner_plays_tells_the_window_and_closing_it_still_leaves_the_sitting()
 {
    let _one = ONE_SITTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let machine = Machine::new();
    let mut sitting = machine.starts(&SET_UP);
    seated(&machine, &mut sitting);
    let window = Window::opened(&machine);
    sitting.types("/hand-over ilse=claude");
    sitting.sees("Ilse Varrow's client is up.");
    let told = window.until("that it no longer plays Ilse", |report| {
        report["state"] == "not yours"
    });
    assert_eq!(
        told["observation"]["notice"]["title"],
        "Ilse Varrow's seat was handed over: this window no longer plays it."
    );
    assert_eq!(acts_of(&told), ["close-window"]);
    let texts = told["table"]["sitting"]["panel"]["texts"].to_string();
    assert!(texts.contains("Closing it leaves the sitting"), "{texts}");
    assert!(sitting.child.try_wait().unwrap().is_none());

    assert_eq!(window.presses("close-window")["status"], "exited");
    let left = sitting.sees("Everything is saved and closed");
    assert!(
        left.contains("The window closed: leaving for now"),
        "{left}"
    );
    sitting.ends();
    machine.nothing_runs();
}
