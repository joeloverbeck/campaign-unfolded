//! A sitting started with the one command, `campaign`, as the owner starts it: the real
//! `campaign` program in a scratch data folder, with the real table, the real seat bridge
//! and the real window, which sits an agent seat in place of a display. Stand-in clients
//! take the place of Claude Code and Codex: the real launcher, `campaign-seat --launch` or
//! `--resume`, admits and starts each in a terminal of the table's own `tmux` server, as it
//! would start the client, and each shows its client's prompt, takes the line typed into
//! it or the opening given at launch, and plays through the seat's real bridge, which its
//! profile names. A stand-in can be told to drop, to refuse to continue, to end before it
//! calls the table, to stay silent and to leak.
//!
//! It needs `tmux` and a Vulkan adapter, so it runs in the local workspace check and not
//! in hosted CI, as the window's other tests do. A missing tool fails it.

#[path = "../../table/tests/support/mod.rs"]
mod support;

mod agent_seat;

use agent_seat::{AgentSeat, acts_of, panel_texts, words_at};
use campaign_table::admission::{Client, OPENING, RESUMING};
use campaign_table::scene::FREE_PLAY;
use campaign_window::composer::{
    ASK, ATTEMPT, ATTEMPT_WORDS, BACK, HIDDEN_WORDS, PASS, QUESTION, SEND, WORDS,
};
use campaign_window::tray::ROLL;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use support::files::{Held, fails_naming, read_at, walk};
use support::free::{goes, heard, narration, opening, outcome, speech, told_in, told_to};

/// How many sittings run at once: each window renders on the GPU. On 2026-12-22 the tests
/// here took about 2 minutes so, and about 4 one at a time. More were not tried: the tests
/// that `scripts/check-workspace` runs beside these take longer than 2 minutes (#186).
const AT_ONCE: usize = 2;

/// How many sittings run now, and the word to the tests that wait that one has ended.
static RUNNING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// A test's place among the sittings that run at once. A test takes it before anything
/// else, so that it is given back last, however the test ends.
struct Place;

impl Place {
    /// Wait for a place and take it.
    fn taken() -> Self {
        let (running, one_ended) = &RUNNING;
        let mut running = one_ended
            .wait_while(running.lock().unwrap(), |running| *running == AT_ONCE)
            .unwrap();
        *running += 1;
        Self
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let (running, one_ended) = &RUNNING;
        *running.lock().unwrap() -= 1;
        one_ended.notify_one();
    }
}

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

/// The stand-in client: an ignored test of this binary, which the stand-in `claude` or
/// `codex` on the owner's PATH runs in place of a session, and which does nothing
/// otherwise.
#[test]
#[ignore = "the stand-in for a client that a sitting's launcher starts; it does nothing alone"]
fn stand_in_client() {
    let Some(here) = std::env::var_os("CAMPAIGN_STAND_IN") else {
        return;
    };
    let client = std::env::var("CAMPAIGN_STAND_IN_CLIENT").unwrap_or_default();
    let args = std::env::var("CAMPAIGN_STAND_IN_ARGS").unwrap_or_default();
    stand_in::play(Path::new(&here), &client, &args);
}

mod stand_in {
    //! How a stand-in client plays, from the files the test writes beside it: its part,
    //! `parts/<seat>.json`, with its `mode` (`plays`, `silent`, `refuses`, `ends`, `leaks`
    //! or `resembles`); the calls it is told to make, one JSON line each in
    //! `directions/<seat>-<epoch>`, or `{"drop": true}` to end; and, while a file `hold`, or
    //! `hold-<seat>` for its seat alone, lies there, nothing at all. It logs, in
    //! `logs/<seat>-<epoch>`, the client it stands for, its process, its arguments, its
    //! tool server's process, the line typed into it or the opening it was given at launch,
    //! and each answer, as JSON lines in `answers/<seat>-<epoch>`.
    //!
    //! It starts as its client does (`admission::started`): Claude Code finds its tool
    //! server in `mcp.json` in its folder, shows `❯` and takes a typed line, whether fresh
    //! or continued (`--continue`); Codex finds it in the profile `--profile` names in its
    //! home, shows `›`, and takes its opening as its last argument when fresh, or a typed
    //! line when continued (`resume --last`).
    //!
    //! `refuses` ends at once when asked to continue, before its tool server starts, with
    //! the words Claude Code 2.1.356 holds for a folder with no conversation to continue
    //! (`table/src/clients.rs` says what is known of each client); started fresh, it plays.
    //! `ends` ends at once however it is started.
    //!
    //! Told `{"stop_waiting": true}`, it waits for the table and breaks the wait, as a client
    //! the user interrupts does, then shows its prompt and takes the next line typed into
    //! it. A session continued after an earlier one of its seat ended takes only the
    //! directions the earlier ones did not, as a client's history holds what it did.
    //!
    //! While it works on a line typed into it, its prompt is gone, as a client's is while it
    //! works. Told that the scene has ended, it reads the end as a model takes its time:
    //! a while with no prompt, then a while with its prompt shown but its screen still
    //! changing, as a client at work shows it; then it logs `read the ending` and waits at
    //! its prompt, which is when its client may be closed.

    use super::support::play::Agent;
    use serde_json::{Value, json};
    use std::io::{BufRead, Write};
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::Command;
    use std::time::Duration;

    /// The client's prompt.
    fn prompt(codex: bool) -> char {
        if codex { '\u{203a}' } else { '\u{276f}' }
    }

    /// Clear the client's screen, as a client at work no longer shows its prompt.
    fn works() {
        print!("\x1b[2J\x1b[H");
        std::io::stdout().flush().unwrap();
    }

    /// The session reads that the scene has ended, then waits at its prompt.
    fn reads_the_end(log: &Path, codex: bool) {
        works();
        std::thread::sleep(Duration::from_secs(2));
        for tick in 0..10 {
            print!("\r\x1b[2K{} reading {tick}", prompt(codex));
            std::io::stdout().flush().unwrap();
            std::thread::sleep(Duration::from_millis(200));
        }
        note(log, "read the ending");
        print!("\r\x1b[2K{} ", prompt(codex));
        std::io::stdout().flush().unwrap();
    }

    fn note(path: &Path, line: &str) {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        writeln!(file, "{line}").unwrap();
    }

    /// The seat's tool server as Codex's profile `profile` in its home names it: its
    /// program, arguments and environment. The table writes each as a TOML basic string,
    /// which reads as a JSON string.
    fn codex_server(profile: &str) -> (String, Vec<String>, Vec<(String, String)>) {
        let home = std::env::var_os("CODEX_HOME").expect("Codex is given its home");
        let text = std::fs::read_to_string(Path::new(&home).join(format!("{profile}.config.toml")))
            .unwrap();
        let section = text
            .split_once("[mcp_servers.campaign-seat]")
            .expect("The profile names the seat's tool server")
            .1;
        let value = |key: &str| {
            section
                .lines()
                .find_map(|line| line.strip_prefix(&format!("{key} = ")))
                .unwrap_or_else(|| panic!("The profile's tool server has no {key}"))
                .to_owned()
        };
        let strings = |text: &str| -> Vec<String> {
            let mut found = Vec::new();
            let mut rest = text;
            while let Some(start) = rest.find('"') {
                let mut stream = serde_json::Deserializer::from_str(&rest[start..]).into_iter();
                let string: String = stream.next().unwrap().unwrap();
                rest = &rest[start + stream.byte_offset()..];
                found.push(string);
            }
            found
        };
        let command = strings(&value("command")).remove(0);
        let args = strings(&value("args"));
        let env = value("env");
        let (name, word) = env
            .trim_start_matches(['{', ' '])
            .split_once(" = ")
            .unwrap();
        (
            command,
            args,
            vec![(name.to_owned(), strings(word).remove(0))],
        )
    }

    pub fn play(bin: &Path, client: &str, args: &str) {
        let root = bin.parent().unwrap();
        let folder = std::env::current_dir().unwrap();
        let me = folder.file_name().unwrap().to_string_lossy().into_owned();
        let (seat, _) = me.rsplit_once('-').unwrap();
        let log = root.join("logs").join(&me);
        let logged = log.clone();
        std::panic::set_hook(Box::new(move |panic| {
            note(&logged, &format!("panic {panic}"))
        }));
        note(&log, &format!("client {client}"));
        note(&log, &format!("pid {}", std::process::id()));
        note(&log, &format!("args {args}"));
        let part: Value = std::fs::read_to_string(root.join("parts").join(format!("{seat}.json")))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({"mode": "plays"}));
        let mode = part["mode"].as_str().unwrap_or("plays");
        let codex = client == "codex";
        let continued = if codex {
            args.starts_with("resume --last ")
        } else {
            args.split_whitespace().any(|arg| arg == "--continue")
        };
        if mode == "refuses" && continued {
            eprintln!("No conversation found to continue");
            note(&log, "refused");
            std::process::exit(1);
        }
        if mode == "ends" {
            note(&log, "ended");
            std::process::exit(1);
        }
        while root.join("hold").exists() || root.join(format!("hold-{seat}")).exists() {
            std::thread::sleep(Duration::from_millis(100));
        }
        // The seat's tool server, as its profile names it. It runs in a process group of
        // its own, as a client's server may, so that an interrupt in the client's terminal
        // reaches the client alone.
        let (program, server_args, server_env) = if codex {
            let words: Vec<&str> = args.split_whitespace().collect();
            let profile = words
                .iter()
                .position(|word| *word == "--profile")
                .map(|at| words[at + 1])
                .expect("Codex is given its profile");
            codex_server(profile)
        } else {
            let mcp: Value =
                serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap())
                    .unwrap();
            let server = &mcp["mcpServers"]["campaign-seat"];
            (
                server["command"].as_str().unwrap().to_owned(),
                server["args"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|arg| arg.as_str().unwrap().to_owned())
                    .collect(),
                server["env"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_owned()))
                    .collect(),
            )
        };
        let mut bridge = Command::new(program);
        bridge.args(server_args).envs(server_env).process_group(0);
        let mut agent = Agent::start(bridge);
        note(&log, &format!("bridge {}", agent.bridge.id()));
        agent.request("tools/list", json!({}));
        let planted = match mode {
            // Its seat was told the GM's own fact.
            "leaks" => Some(super::PASSAGE),
            // Its seat was told words like the GM's fact, which hold none of its sentences.
            "resembles" => Some(super::RESEMBLING),
            _ => None,
        };
        if let Some(planted) = planted {
            let told = json!({"sent": {"jsonrpc": "2.0", "id": 99, "result": {"content":
                [{"type": "text", "text": planted}]}}});
            note(&folder.with_extension("jsonl"), &told.to_string());
        }
        print!("{} ", prompt(codex));
        std::io::stdout().flush().unwrap();
        if codex && !continued {
            // A fresh Codex takes its opening as its last argument, after its folder.
            let (_, after) = args.split_once(" --cd ").unwrap();
            let (_, opening) = after.split_once(' ').unwrap_or((after, ""));
            note(&log, &format!("opening {opening}"));
        } else {
            let mut typed = String::new();
            std::io::stdin().lock().read_line(&mut typed).unwrap();
            note(&log, &format!("typed {}", typed.trim_end()));
        }
        if mode == "silent" {
            loop {
                std::thread::sleep(Duration::from_secs(3600));
            }
        }
        works();
        let directions = root.join("directions").join(&me);
        let answers = root.join("answers").join(&me);
        // How many directions the seat's sessions have taken.
        let taken = root.join("directions").join(format!("{me}.taken"));
        let mut done: usize = std::fs::read_to_string(&taken)
            .ok()
            .and_then(|count| count.trim().parse().ok())
            .unwrap_or(0);
        loop {
            let lines: Vec<String> = std::fs::read_to_string(&directions)
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect();
            for line in &lines[done.min(lines.len())..] {
                done += 1;
                std::fs::write(&taken, done.to_string()).unwrap();
                let direction: Value = serde_json::from_str(line).unwrap();
                if direction["drop"] == true {
                    note(&log, "dropped");
                    std::process::exit(0);
                }
                if direction["stop_waiting"] == true {
                    agent.next += 1;
                    let waiting = agent.next;
                    agent.sends(
                        json!({"jsonrpc": "2.0", "id": waiting, "method": "tools/call",
                        "params": {"name": "wait_for_event", "arguments": {}}}),
                    );
                    // The table holds the wait before the client breaks it.
                    std::thread::sleep(Duration::from_secs(1));
                    agent.sends(
                        json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
                        "params": {"requestId": waiting, "reason": "Interrupted."}}),
                    );
                    note(&log, "stopped waiting");
                    print!("{} ", prompt(codex));
                    std::io::stdout().flush().unwrap();
                    let mut typed = String::new();
                    std::io::stdin().lock().read_line(&mut typed).unwrap();
                    note(&log, &format!("typed {}", typed.trim_end()));
                    works();
                    continue;
                }
                let tool = direction["tool"].as_str().unwrap();
                let (text, error) = agent.calls(tool, direction["arguments"].clone());
                note(
                    &answers,
                    &json!({"tool": tool, "text": text, "error": error}).to_string(),
                );
                if text.contains(super::SCENE_ENDED) {
                    reads_the_end(&log, codex);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// A scratch machine for one sitting: the owner's PATH with the stand-in `claude` and
/// `codex`, their data folder, the window program sitting an agent seat in place of a
/// display, and a tmux folder of its own.
struct Machine {
    dir: support::Scratch,
    /// What the terminal of the sitting started last showed, for a failure to tell.
    terminal: Mutex<Arc<Mutex<String>>>,
    /// How many seconds a sitting gives a seat's client to call the table, where a test
    /// shortens it.
    patience: Option<u64>,
    /// How many seconds a sitting gives each seat to read the end of the scene, where a
    /// test shortens it.
    ending_limit: Option<u64>,
}

impl Machine {
    fn new() -> Self {
        Self::at("1280x720")
    }

    /// A machine whose window sits its agent seat at `size`, as `WIDTHxHEIGHT`.
    fn at(size: &str) -> Self {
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
            patience: None,
            ending_limit: None,
        };
        let test = std::env::current_exe().unwrap();
        machine.signs_in(true);
        // Codex answers its version, its sign-in status and its model catalog as it
        // documents them.
        support::install_script(
            &machine.path("bin/codex"),
            &format!(
                r#"#!/bin/sh
here=$(dirname "$0")
case "$1 $2" in
  "--version ") echo "{version}"; exit 0 ;;
  "login status") echo "Logged in using ChatGPT" >&2; exit 0 ;;
  "debug models") echo '{{"models": [{{"slug": "{model}", "tool_mode": "code_mode_only"}}]}}'; exit 0 ;;
esac
CAMPAIGN_STAND_IN="$here" CAMPAIGN_STAND_IN_CLIENT=codex CAMPAIGN_STAND_IN_ARGS="$*" exec '{test}' --exact stand_in_client --include-ignored --nocapture --test-threads 1 -q
"#,
                version = support::version_line(Client::Codex),
                model = Client::Codex.pin().model,
                test = test.display()
            ),
        );
        machine.window_at(size);
        for client in ["claude", "codex"] {
            for flag in ["--confirm-no-extra-usage", "--record-client-check"] {
                let out = Command::new(support::program("campaign-table"))
                    .args([flag, client])
                    .env_clear()
                    .envs(machine.env())
                    .stdin(Stdio::null())
                    .output()
                    .unwrap();
                assert!(
                    out.status.success(),
                    "{flag} {client}: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
            }
        }
        machine
    }

    /// Have the next window the sitting opens sit its agent seat at `size`, as `WIDTHxHEIGHT`.
    fn window_at(&self, size: &str) {
        support::install_script(
            &self.path("bin/window"),
            &format!(
                r#"#!/usr/bin/env bash
# The window, sitting an agent seat in place of a display. The command an agent runs
# returns once the seat it starts is ready, and the seat runs on apart from it; this stands
# for the window on a display, which runs until it closes: it lives as long as the seat,
# whose process it keeps in window.pid, and a stop ends the seat with it. A seat runs its
# frames only as it is asked, so a stop it has not heeded within two seconds is made a kill:
# what the window keeps, it has kept as it changed. A stop that comes before the seat is
# ready ends the seat as soon as it is known. It is given no display: what it copies stays
# out of the desktop's clipboard. While hold-window lies there it starts no seat, and a stop
# then ends it at once.
seat= stopping=
stop() {{
  stopping=1
  [[ -n $seat ]] || return
  kill -TERM "$seat" 2>/dev/null
  (sleep 2; kill -KILL "$seat" 2>/dev/null) &
}}
trap stop TERM INT HUP
while [[ -e '{hold}' && -z $stopping ]]; do sleep 0.05; done
[[ -z $stopping ]] || exit 0
env -u DISPLAY -u WAYLAND_DISPLAY '{window}' "$@" --agent-seat --seat-size {size} --socket '{socket}' &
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
                hold = self.path("hold-window").display(),
                socket = self.window_socket().display(),
                size = size,
                pid = self.path("window.pid").display()
            ),
        );
    }

    /// Put the stand-in `claude` on the owner's PATH: signed in to the subscription, or
    /// not, as its sign-in status says.
    fn signs_in(&self, signed_in: bool) {
        support::install_script(
            &self.path("bin/claude"),
            &format!(
                r#"#!/bin/sh
here=$(dirname "$0")
case "$1" in
  --version) echo "{version}"; exit 0 ;;
  auth) printf '{{"loggedIn": {signed_in}, "authMethod": "claude.ai", "apiProvider": "firstParty", "configDirectory": "%s"}}\n' "$CLAUDE_CONFIG_DIR"; exit 0 ;;
esac
CAMPAIGN_STAND_IN="$here" CAMPAIGN_STAND_IN_CLIENT=claude CAMPAIGN_STAND_IN_ARGS="$*" exec '{test}' --exact stand_in_client --include-ignored --nocapture --test-threads 1 -q
"#,
                version = support::version_line(Client::ClaudeCode),
                test = std::env::current_exe().unwrap().display()
            ),
        );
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
        let mut env = vec![
            (
                "PATH",
                format!("{}:/usr/bin:/bin", self.path("bin").display()).into(),
            ),
            ("HOME", self.path("home").into()),
            ("XDG_DATA_HOME", self.path("share").into()),
            ("CAMPAIGN_WINDOW_PROGRAM", self.path("bin/window").into()),
            ("TMUX_TMPDIR", self.path("tmux").into()),
            // The owner's desktop. The window at its agent seat opens no display, so this
            // names a remote one, which the sitting's check takes on trust.
            ("DISPLAY", "localhost:0".into()),
        ];
        if let Some(seconds) = self.patience {
            env.push(("CAMPAIGN_SEAT_PATIENCE", seconds.to_string().into()));
        }
        if let Some(seconds) = self.ending_limit {
            env.push(("CAMPAIGN_ENDING_LIMIT", seconds.to_string().into()));
        }
        env
    }

    /// The owner runs `campaign` with `args` in a terminal of its own.
    fn starts(&self, args: &[&str]) -> Sitting {
        self.starts_with(&support::program("campaign"), args, &[])
    }

    /// The owner runs `program`, a `campaign`, with `args`, in a terminal of its own whose
    /// environment has each of `changed` set, or unset where it is `None`.
    fn starts_with(
        &self,
        program: &Path,
        args: &[&str],
        changed: &[(&'static str, Option<OsString>)],
    ) -> Sitting {
        // The program, or the built one it is a copy of.
        let built = support::program("campaign");
        if let Some(changed) = support::built_before(&built) {
            panic!(
                "{} was built before {} changed: rebuild it with `cargo build --locked -p \
                 campaign-table`",
                built.display(),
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
        let mut env = self.env();
        env.retain(|(name, _)| changed.iter().all(|(changed, _)| changed != name));
        env.extend(
            changed
                .iter()
                .filter_map(|(name, value)| Some((*name, value.clone()?))),
        );
        let mut child = Command::new(program)
            .args(&args)
            .env_clear()
            .envs(env)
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
        self.holding("hold", held);
    }

    /// Hold `seat`'s stand-in before it reaches its tool server, or let it go.
    fn holds_seat(&self, seat: &str, held: bool) {
        self.holding(&format!("hold-{seat}"), held);
    }

    /// Hold the window's program before it starts its seat, or let it go.
    fn holds_window(&self, held: bool) {
        self.holding("hold-window", held);
    }

    fn holding(&self, hold: &str, held: bool) {
        let hold = self.path(hold);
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
        std::fs::remove_file(self.path("window.pid")).unwrap();
        for file in std::fs::read_dir(self.data()).unwrap() {
            let file = file.unwrap().path();
            if file.to_string_lossy().ends_with(".window.log") {
                std::fs::remove_file(file).unwrap();
            }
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

    /// Tell `seat`'s stand-in to end, as a client that drops does. Here and below, `seat`
    /// is that of controller 1, or `<seat>-<epoch>` for another.
    fn drops(&self, seat: &str) {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path(&format!("directions/{}", controlled(seat))))
            .unwrap();
        writeln!(file, "{}", json!({"drop": true})).unwrap();
    }

    /// Tell `seat`'s stand-in to wait for the table and break the wait, as a client the user
    /// interrupts does, then to take a line typed into it.
    fn stops_waiting(&self, seat: &str) {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path(&format!("directions/{}", controlled(seat))))
            .unwrap();
        writeln!(file, "{}", json!({"stop_waiting": true})).unwrap();
    }

    /// Tell `seat`'s stand-in to call `tool` with `arguments`.
    fn directs(&self, seat: &str, tool: &str, arguments: Value) {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path(&format!("directions/{}", controlled(seat))))
            .unwrap();
        writeln!(file, "{}", json!({"tool": tool, "arguments": arguments})).unwrap();
    }

    /// The answers `seat`'s stand-in has had.
    fn answers(&self, seat: &str) -> Vec<Value> {
        std::fs::read_to_string(self.path(&format!("answers/{}", controlled(seat))))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// Tell `seat`'s stand-in to call `tool`, and wait for its answer, which must not be
    /// an error.
    fn plays(&self, seat: &str, tool: &str, arguments: Value) -> String {
        let before = self.answers(seat).len();
        self.directs(seat, tool, arguments);
        let answer = self.answered(seat, tool, before);
        assert_eq!(answer["error"], false, "{seat}'s {tool}: {answer}");
        answer["text"].as_str().unwrap().to_owned()
    }

    /// Wait for the answer to `seat`'s stand-in after its first `before`, which its call of
    /// `tool` waits for: the answer, an error or not.
    fn answered(&self, seat: &str, tool: &str, before: usize) -> Value {
        let started = Instant::now();
        loop {
            if let Some(answer) = self.answers(seat).get(before) {
                return answer.clone();
            }
            assert!(
                started.elapsed() < PATIENCE,
                "{seat}'s {tool} was never answered. It logged:\n{}\nThe terminal showed:\n{}",
                self.log(seat),
                self.terminal.lock().unwrap().lock().unwrap()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// What `seat`'s stand-ins logged.
    fn log(&self, seat: &str) -> String {
        std::fs::read_to_string(self.path(&format!("logs/{}", controlled(seat))))
            .unwrap_or_default()
    }

    /// What `seat`'s stand-ins logged, one session each: how each was started and what it
    /// did.
    fn sessions(&self, seat: &str) -> Vec<String> {
        let log = self.log(seat);
        let mut sessions: Vec<String> = Vec::new();
        for line in log.lines() {
            if line.starts_with("client ") || sessions.is_empty() {
                sessions.push(String::new());
            }
            let last = sessions.last_mut().unwrap();
            last.push_str(line);
            last.push('\n');
        }
        sessions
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

    /// The record of the conversations of `seat`'s sessions.
    fn record(&self, seat: &str) -> String {
        std::fs::read_to_string(
            self.data()
                .join(format!("mill.seats/{}.jsonl", controlled(seat))),
        )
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

    /// Kill the window's process, as a window that fails ends.
    fn kills_the_window(&self) {
        let window = self.window().expect("The window runs");
        let killed = Command::new("kill")
            .args(["-KILL", &window.to_string()])
            .status()
            .unwrap();
        assert!(killed.success());
    }

    /// Whether a tmux server still runs on a socket in this machine's tmux folder. Fails
    /// naming what it cannot read there, as `walk` does.
    fn tmux_serves(&self) -> bool {
        walk(&self.path("tmux"))
            .into_iter()
            .filter(|(_, held)| *held == Held::Socket)
            .any(|(socket, _)| {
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

    /// Wait until no client the stand-ins logged, and not the window, still runs, as after
    /// `sitting` was left.
    fn nothing_runs(&self, sitting: &Sitting) {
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
        let still: Vec<String> = running().into_iter().map(described).collect();
        assert!(
            still.is_empty(),
            "A client or the window still runs: {still:?}\nThe terminal showed:\n{}",
            sitting.everything()
        );
    }

    /// Run tmux on the server `server` in this machine's tmux folder: whether it succeeded.
    fn tmux(&self, server: &str, args: &[&str]) -> bool {
        Command::new("tmux")
            .args(["-L", server, "-f", "/dev/null"])
            .args(args)
            .env("TMUX_TMPDIR", self.path("tmux"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    /// The name of the tmux server of the clients of the table kept in `store`, in a
    /// folder that exists, as `scripts/seat-windows` has always named it:
    /// `seats-<store's name>-<the start of the SHA-256 of its resolved path>`.
    fn server_of(store: &Path) -> String {
        use sha2::{Digest, Sha256};
        let resolved = std::fs::canonicalize(store.parent().unwrap())
            .unwrap()
            .join(store.file_name().unwrap());
        let digest = Sha256::digest(resolved.as_os_str().as_encoded_bytes());
        format!(
            "seats-{}-{:02x}{:02x}{:02x}{:02x}",
            store.file_stem().unwrap().to_string_lossy(),
            digest[0],
            digest[1],
            digest[2],
            digest[3]
        )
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
        // Best effort: a cleanup ends what it can find, and must not fail.
        for folder in std::fs::read_dir(self.path("tmux"))
            .into_iter()
            .flatten()
            .flatten()
        {
            // Best effort: a cleanup ends what it can find, and must not fail.
            for socket in std::fs::read_dir(folder.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                let _ = Command::new("tmux")
                    .arg("-S")
                    .arg(socket.path())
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
    /// The owner types `line` at the command's terminal.
    fn types(&mut self, line: &str) {
        let typing = self.typing.as_mut().expect("The terminal takes input");
        writeln!(typing, "{line}").unwrap();
        typing.flush().unwrap();
    }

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

    /// Wait for the command to end, which it must by itself and with a failure: what the
    /// terminal showed.
    fn fails(&mut self) -> String {
        let started = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                std::thread::sleep(Duration::from_millis(200));
                assert!(
                    !status.success(),
                    "campaign succeeded:\n{}",
                    self.everything()
                );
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

/// Process `pid` and its command line.
fn described(pid: u32) -> String {
    let line = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    format!(
        "{pid}: {}",
        String::from_utf8_lossy(&line).replace('\0', " ")
    )
}

/// The stand-ins' own name for `seat`: `<seat>-<epoch>`, controller 1's where `seat` names
/// no epoch.
fn controlled(seat: &str) -> String {
    if seat.contains('-') {
        seat.to_owned()
    } else {
        format!("{seat}-1")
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
    seat: AgentSeat,
}

impl std::ops::Deref for Window {
    type Target = AgentSeat;

    fn deref(&self) -> &AgentSeat {
        &self.seat
    }
}

impl Window {
    /// The window the sitting opened, once its seat is ready.
    fn opened(machine: &Machine) -> Self {
        Self::opened_at(machine, "mill")
    }

    /// The window the sitting of the table `table` opened, once its seat is ready.
    fn opened_at(machine: &Machine, table: &str) -> Self {
        Self::opened_as(machine, table, 1)
    }

    /// The `nth` window the sitting of the table `table` opened, once its seat is ready.
    fn opened_as(machine: &Machine, table: &str, nth: usize) -> Self {
        let log = machine.data().join(format!("{table}.window.log"));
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
            seat: AgentSeat {
                socket: machine.window_socket(),
            },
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

    /// Press the panel's or the rail's control `choice`: the seat's answer.
    fn presses(&self, choice: &str) -> Value {
        let revision = self.settled()["revision"].clone();
        self.ask(&json!({"op": "activate", "revision": revision, "choice": choice}))
    }
}

/// The rail's status of the seat `name` in a window's response.
fn rail_status(response: &Value, name: &str) -> String {
    response["observation"]["rail"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|card| card["name"] == name)
        .and_then(|card| card["status"].as_str())
        .unwrap_or_default()
        .to_owned()
}

/// The panel's act `choice` in a window's response, if it shows.
fn act_of(response: &Value, choice: &str) -> Option<Value> {
    response["table"]["sitting"]["acts"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|act| act["choice"] == choice)
        .cloned()
}

/// A note the owner writes in the journal, which no client, log or terminal may show.
const PLANTED: &str = "the miller hides the ledger under the third stair";

/// The seats' names, as the terminal gives them.
const NAMES: [&str; 3] = ["The GM", "Garrow Teague", "Maren Esk"];

/// Where in its first beat a sitting of the public scene is left.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The GM opened the beat and waits, and Garrow and Maren have had their says and wait.
    EverySayHad,
    /// The GM owes the beat's opening, and Garrow and Maren wait for it.
    BeforeTheBeat,
    /// The GM opened the beat and waits, Garrow has had his say and waits, and Maren's say
    /// is owed.
    SayOwed,
    /// The GM opened the beat, Garrow asked it a question and waits for the answer, which
    /// the GM, woken with the question, owes; Maren has had her say and waits.
    AnswerOwed,
    /// Everyone has had their say, Ilse and Garrow with an attempt each. The GM has told how
    /// Garrow's went and owes how Ilse's goes, and Garrow and Maren wait.
    AttemptsResolved,
    /// As `AttemptsResolved`, and the GM called a check on Ilse's attempt and waits for the
    /// owner's roll.
    RollAwaited,
    /// As `AttemptsResolved`, and the GM asked what Ilse's attempt is and waits for the
    /// owner's answer.
    ClarificationAwaited,
    /// As `AttemptsResolved`, and the GM has told how Ilse's attempt goes too, and owes the
    /// next beat's opening.
    NextBeatWaits,
}

impl Stage {
    /// What Ilse owes the table, as the terminal says it when the sitting is left: nothing of
    /// what the GM or a companion owes, or has done.
    fn ilse_owes(self) -> &'static str {
        match self {
            Self::EverySayHad | Self::SayOwed | Self::AnswerOwed => {
                " Ilse Varrow's say in beat 1 is owed."
            }
            Self::BeforeTheBeat | Self::AttemptsResolved | Self::NextBeatWaits => "",
            Self::ClarificationAwaited => {
                " The GM's clarification of Ilse Varrow's attempt in beat 1 waits for your answer."
            }
            Self::RollAwaited => {
                " The GM's check on Ilse Varrow's attempt in beat 1 waits for your roll."
            }
        }
    }

    /// Whether Ilse has had her say, so that the window takes no draft of one.
    fn ilse_has_spoken(self) -> bool {
        matches!(
            self,
            Self::AttemptsResolved
                | Self::RollAwaited
                | Self::ClarificationAwaited
                | Self::NextBeatWaits
        )
    }
}

/// A sitting of the public scene in the middle of its first beat, at `stage`, with the
/// owner at the window as Ilse, who has drafted her say once the beat is open. What the
/// terminal showed as the seats arrived.
struct MidBeat {
    stage: Stage,
    machine: Machine,
    sitting: Sitting,
    window: Window,
    /// The say the owner drafted, where it is owed.
    draft: Option<String>,
    /// The question the owner typed and did not send, before Ilse had her say.
    question: Option<&'static str>,
    arrived: String,
    /// The seats whose waits the table holds.
    waiting: Vec<&'static str>,
    /// The seat whose request is in flight as the sitting is left, which may be answered.
    in_flight: Option<&'static str>,
    /// How many lines each seat's record held, in the order of `NAMES`, before the
    /// sitting was left.
    told: [usize; 3],
    /// Where the owner stopped reading, once the beat is open: up the conversation, with the
    /// says that came since below the mark. How many entries of it are read.
    read: Option<usize>,
    /// What the window showed of the scene before the sitting was left.
    shown: Value,
}

/// What a window's response shows that the next start must show again: all of its
/// observation but which control has the focus, and how many entries stand below the view.
/// The mark in the conversation tells where the owner stopped reading, and the next start
/// opens at it, with the entries they had not read in view.
fn scene_shown(response: &Value) -> Value {
    let mut shown = response["observation"].clone();
    shown.as_object_mut().unwrap().remove("below");
    if let Some(composer) = shown["composer"].as_object_mut() {
        composer.remove("focus");
    }
    shown
}

/// How Garrow's attempt goes, where the GM has told it.
const WHEEL: &str = "The wheel bears him, and from the top he sees over the wall.";

/// More of the GM's opening of the first beat, which fills the window's view, so that the
/// owner can read further up than the newest entry.
const MORE: [&str; 5] = [
    "The wheel turns though the sluice should be shut, and every turn shakes dust from the \
     boards of the loft above you. Nobody has greased it this year, by the sound.",
    "Across the yard the miller's house shows one lit window. Someone moves behind the \
     shutter, stops, and does not come to the door.",
    "Three sacks stand under the eaves with their mouths tied in red cord, the way the \
     Marlow carters tie them, and the rain has not wet them through yet.",
    "The barge that brought you has cast off already. Its lamp is a small thing on the \
     water, and then it is behind the willows and gone.",
    "A dog should have barked by now. There is a chain by the trough, and a bowl, and no \
     dog.",
];

/// What the owner types to ask the GM and does not send.
const UNSENT: &str = "Is the sluice open";

/// What the owner writes in the journal in the middle of the beat.
const NOTED: &str = "Red cord on the sacks";

/// How many entries stand above the mark where the unread ones begin, in a window's response.
fn read_to(response: &Value) -> Option<usize> {
    response["observation"]["stream"]
        .as_array()
        .unwrap()
        .iter()
        .position(|item| item["mark"] == "New since you last read")
}

/// The journal's own file as the owner's window keeps it, and the texts of Ilse's notes in it.
fn ilses_notes(machine: &Machine) -> Vec<String> {
    let kept = std::fs::read_to_string(machine.store().with_extension("journal")).unwrap();
    let kept: Value = serde_json::from_str(&kept).unwrap();
    let scenes = kept["Ilse Varrow"].as_object().unwrap();
    assert_eq!(scenes.len(), 1, "{kept:#}");
    let notes = scenes.values().next().unwrap().as_array().unwrap();
    notes
        .iter()
        .map(|note| note["text"].as_str().unwrap().to_owned())
        .collect()
}

impl MidBeat {
    fn new() -> Self {
        Self::at(Stage::EverySayHad)
    }

    fn at(stage: Stage) -> Self {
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
        if stage != Stage::BeforeTheBeat {
            machine.plays(
                "gm",
                "open_beat",
                opening(
                    1,
                    &std::iter::once(MILL)
                        .chain(MORE)
                        .map(narration)
                        .collect::<Vec<_>>(),
                ),
            );
            window.until("the open beat", |response| {
                response["observation"]["composer"]["form"] == "say"
            });
        }
        // The owner writes a note.
        window.activated("journal:write");
        window.types("journal:note:0", NOTED);
        if stage.ilse_has_spoken() {
            // Garrow's attempt comes first, so the GM resolves it first.
            machine.plays(
                "garrow",
                "say",
                json!({"beat": 1, "words": "I take the yard.", "attempt": "Climb the wheel."}),
            );
            window.activated(ASK);
            window.types(QUESTION, UNSENT);
            window.activated(BACK);
            window.activated(ATTEMPT);
            window.types(ATTEMPT_WORDS, "Try the door");
            window.activated(SEND);
            window.until("Ilse's say had", |response| {
                response["observation"]["composer"]["form"] == "had"
            });
        }
        if stage != Stage::BeforeTheBeat {
            // The owner reads up the conversation, so what follows arrives unread.
            let up = window.scrolls(4.0);
            assert_eq!(up["table"]["follows_newest"], false, "{:#}", up["table"]);
        }
        if matches!(stage, Stage::EverySayHad | Stage::SayOwed) {
            machine.plays(
                "garrow",
                "say",
                json!({"beat": 1, "words": "I take the yard.", "pass": true}),
            );
        }
        if stage == Stage::AnswerOwed {
            machine.plays(
                "garrow",
                "ask_gm",
                json!({"beat": 1, "words": "Is anyone watching the yard?"}),
            );
            let woken = machine.plays("gm", "wait_for_event", json!({}));
            assert!(woken.contains("Answer question"), "{woken}");
        }
        if matches!(stage, Stage::EverySayHad | Stage::AnswerOwed) || stage.ilse_has_spoken() {
            machine.plays(
                "maren",
                "say",
                json!({"beat": 1, "words": "I watch the wheel.", "pass": true}),
            );
        }
        if stage.ilse_has_spoken() {
            machine.plays(
                "gm",
                "narrate_outcome",
                outcome(1, "Garrow Teague", &[narration(WHEEL)]),
            );
        }
        if stage == Stage::RollAwaited {
            machine.plays(
                "gm",
                "call_check",
                json!({"beat": 1, "pc": "Ilse Varrow", "difficulty": "uncertain",
                       "risk": "The bar falls, and the whole yard hears it."}),
            );
        }
        if stage == Stage::ClarificationAwaited {
            machine.plays(
                "gm",
                "ask_about_attempt",
                json!({"beat": 1, "pc": "Ilse Varrow", "words": "Quietly, or by force?"}),
            );
        }
        if stage == Stage::NextBeatWaits {
            machine.plays(
                "gm",
                "narrate_outcome",
                outcome(1, "Ilse Varrow", &[narration("The door gives.")]),
            );
        }
        let waiting = match stage {
            Stage::EverySayHad | Stage::RollAwaited | Stage::ClarificationAwaited => {
                vec!["gm", "garrow", "maren"]
            }
            Stage::BeforeTheBeat
            | Stage::AnswerOwed
            | Stage::AttemptsResolved
            | Stage::NextBeatWaits => vec!["garrow", "maren"],
            Stage::SayOwed => vec!["gm", "garrow"],
        };
        for seat in &waiting {
            machine.directs(seat, "wait_for_event", json!({}));
        }
        let last = match stage {
            Stage::BeforeTheBeat => None,
            Stage::SayOwed => Some("I take the yard."),
            Stage::EverySayHad | Stage::AnswerOwed => Some("I watch the wheel."),
            Stage::AttemptsResolved => Some(WHEEL),
            Stage::RollAwaited => Some("The bar falls"),
            Stage::ClarificationAwaited => Some("Quietly, or by force?"),
            Stage::NextBeatWaits => Some("The door gives."),
        };
        if let Some(last) = last {
            window.until("the last entry", |response| {
                response["observation"].to_string().contains(last)
            });
        }
        let drafts = last.is_some() && !stage.ilse_has_spoken();
        let draft = drafts.then(|| {
            let draft = "I keep my hood up".to_owned();
            assert_eq!(window.activates(WORDS)["status"], "activated");
            let drafted = window.types(WORDS, &draft);
            assert_eq!(drafted["observation"]["composer"]["words"], draft.as_str());
            draft
        });
        let shown = window.settled();
        let read = last.is_some().then(|| {
            read_to(&shown)
                .unwrap_or_else(|| panic!("Nothing is unread: {:#}", shown["observation"]))
        });
        // Each wait reaches the table and is held.
        std::thread::sleep(Duration::from_secs(1));
        let told = ["gm", "garrow", "maren"].map(|seat| machine.record(seat).lines().count());
        Self {
            stage,
            told,
            machine,
            sitting,
            window,
            draft,
            arrived,
            waiting,
            in_flight: None,
            question: stage.ilse_has_spoken().then_some(UNSENT),
            read,
            shown: scene_shown(&shown),
        }
    }

    /// The bare command, after the sitting was left, opens the table where the owner was: the
    /// same beat and says, the draft, the journal and the place where they stopped reading.
    /// The window shows all of it as it did before, and the store and the drafts, which hold
    /// what the window has no place to show at this stage, are the same once it is left again.
    fn comes_back(self) {
        let kept = || {
            let drafts = std::fs::read(self.machine.store().with_extension("drafts"));
            (self.machine.scene(), drafts.ok())
        };
        let before = kept();
        self.machine.starts_afresh();
        let mut sitting = self.machine.starts(&[]);
        sitting.sees("The window opens for Ilse Varrow");
        let window = Window::opened(&self.machine);
        seated(&self.machine, &mut sitting);
        let back = window.until("everyone at the table", |response| !names_a_seat(response));
        let back = scene_shown(&back);
        let [back_holds, left_held] = [&back, &self.shown].map(|shown| shown.as_object().unwrap());
        assert!(back_holds.keys().eq(left_held.keys()), "{back:#}");
        for (what, left) in left_held {
            assert_eq!(&back[what], left, "The next start shows another {what}");
        }
        assert_eq!(window.presses("leave-for-now")["status"], "exited");
        all_closed(&self.machine, &mut sitting);
        assert!(
            kept() == before,
            "The next start changed the scene or the drafts"
        );
    }

    /// The sitting was left: nothing of it runs, and what it kept is as it was left.
    /// `scene` is the scene as the store held it before, which a request in flight may
    /// have added to, whole.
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
        assert!(
            shown.contains("your drafts, your journal and where you stopped reading"),
            "The terminal did not say what was saved:\n{shown}"
        );
        let owed = self.stage.ilse_owes();
        assert!(
            shown.contains(&format!(
                "No window, client or table of mill runs.{owed}\nTo come back to it: campaign\n"
            )),
            "The terminal said more or less than what Ilse owes, {owed:?}:\n{shown}"
        );
        self.machine.nothing_runs(&self.sitting);
        assert!(
            !self.machine.tmux_serves(),
            "The table's tmux server still runs"
        );
        assert!(
            !self.machine.store().with_extension("sock").exists(),
            "The table's socket is still there"
        );
        if self.in_flight.is_none() {
            assert_eq!(self.machine.scene(), scene, "The store holds another scene");
        }
        for (form, words) in [("say", self.draft.as_deref()), ("question", self.question)] {
            let Some(words) = words else { continue };
            let drafts: Value = serde_json::from_str(
                &std::fs::read_to_string(self.machine.store().with_extension("drafts")).unwrap(),
            )
            .unwrap();
            assert_eq!(drafts["Ilse Varrow"][form]["words"], words, "{drafts}");
        }
        let reading: Value = serde_json::from_str(
            &std::fs::read_to_string(self.machine.store().with_extension("reading")).unwrap(),
        )
        .unwrap();
        assert!(
            reading.to_string().contains("Ilse Varrow"),
            "The reading position is not kept: {reading}"
        );
        if let Some(read) = self.read {
            assert_eq!(reading["Ilse Varrow"]["read"], read, "{reading}");
        }
        assert!(ilses_notes(&self.machine).contains(&NOTED.to_owned()));
        // No seat was told that the owner left: since the sitting was left, a seat was told
        // nothing but what any table tells a wait it holds as it closes, and each seat's
        // held wait was answered so. A seat that held no wait was told nothing, but the
        // answer to a request it had in flight.
        for (seat, before) in ["gm", "garrow", "maren"].into_iter().zip(&self.told) {
            if self.in_flight == Some(seat) {
                continue;
            }
            let record = self.machine.record(seat);
            let told: Vec<&str> = record
                .lines()
                .skip(*before)
                .filter(|line| line.starts_with("{\"sent\""))
                .collect();
            if self.waiting.contains(&seat) {
                assert!(
                    told.iter().all(|line| line.contains(CLOSED)) && !told.is_empty(),
                    "{seat} was told, after the sitting was left: {told:#?}"
                );
            } else {
                assert!(
                    told.is_empty(),
                    "{seat}, holding no wait, was told: {told:#?}"
                );
            }
        }
    }
}

#[test]
fn a_table_set_up_and_started_with_one_command_is_left_from_the_panel_in_the_middle_of_a_beat() {
    let _place = Place::taken();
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
    mid.comes_back();
}

#[test]
fn closing_the_window_leaves_and_the_bare_command_reopens_the_table_with_its_journal_kept_to_the_window_which_takes_a_draft_before_any_seat_has_called()
 {
    let _place = Place::taken();
    let mut mid = MidBeat::new();
    let scene = mid.machine.scene();
    // The owner writes a note of their own in the journal, which is the window's alone.
    let pressed = mid.window.activates("journal:write");
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    mid.window.settled();
    let noted = mid.window.types("journal:note:1", PLANTED);
    assert_eq!(noted["observation"]["journal"]["notes"][1]["text"], PLANTED);
    // And both parts of an attempt, beside the words drafted already.
    let parts = ["Leans on the gate.", "Counts the lamps."];
    for (name, part) in [ATTEMPT_WORDS, HIDDEN_WORDS].into_iter().zip(parts) {
        let choice = if name == ATTEMPT_WORDS { ATTEMPT } else { name };
        assert_eq!(mid.window.activates(choice)["status"], "activated");
        mid.window.types(name, part);
    }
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
    let kept = mid.draft.clone().expect("The owner drafted");
    let reopened = mid.window.until("the kept draft", |response| {
        response["observation"]["composer"]["words"] == kept.as_str()
    });
    assert!(
        reopened["observation"]
            .to_string()
            .contains("I watch the wheel."),
        "The reopened table shows the same beat"
    );
    let composer = &reopened["observation"]["composer"];
    assert_eq!([&composer["attempt"], &composer["hidden"]], parts);
    assert_eq!(
        reopened["observation"]["journal"]["notes"][1]["text"], PLANTED,
        "The journal is kept across leaving and coming back"
    );
    assert_eq!(
        read_to(&reopened),
        mid.read,
        "The mark stands where the owner stopped reading"
    );
    // The window has shown the owner what was unread.
    mid.read = None;
    let kept = format!("{kept} and wait");
    mid.draft = Some(kept.clone());
    let drafted = mid.window.types(WORDS, " and wait");
    assert_eq!(drafted["observation"]["composer"]["words"], kept.as_str());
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

    // The owner's report of the table holds what the seats said, and not the note.
    let report = mid.machine.scene();
    assert!(report.contains("I watch the wheel."), "{report}");
    assert!(!report.contains(PLANTED), "{report}");

    // What the owner wrote in the journal reached no client, no log and not the terminal:
    // the journal's own file alone holds it. The window here is an agent seat, whose
    // launcher puts the seat's first report of the window, journal and all, in the window's
    // log; that line stands for the owner's own sight of the window, which a window on a
    // display does not write.
    assert!(!mid.sitting.everything().contains(PLANTED));
    let window_log = mid.machine.data().join("mill.window.log");
    // A report like the agent seat's, holding the note, anywhere else is a leak the search
    // must find.
    let decoy = mid.machine.path("logs/decoy");
    let report = std::fs::read_to_string(&window_log)
        .unwrap()
        .lines()
        .find(|line| line.starts_with("{\"adapter\"") && line.contains("\"mode\":\"seat\""))
        .expect("The window's log holds its seat's report")
        .to_owned();
    assert!(
        report.contains(PLANTED),
        "The seat's report shows the journal"
    );
    std::fs::write(&decoy, format!("{report}\n")).unwrap();
    // And the note alone in a client's own folder, where the launcher wrote its profile.
    let folders_of_clients = ["gm-1", "garrow-1", "maren-1"]
        .map(|client| mid.machine.data().join("mill.seats").join(client));
    let decoy_of_a_client = folders_of_clients[0].join("decoy");
    std::fs::write(&decoy_of_a_client, PLANTED).unwrap();
    let mut searched = Vec::new();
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
            searched.push(found.path());
            let text = String::from_utf8_lossy(&bytes);
            let mut lines: Vec<&str> = text.lines().collect();
            // The one report the agent seat writes, in the window's log alone.
            if found.path() == window_log
                && let Some(report) = lines.iter().position(|line| {
                    line.starts_with("{\"adapter\"") && line.contains("\"mode\":\"seat\"")
                })
            {
                lines.remove(report);
            }
            let telling: Vec<String> = lines
                .into_iter()
                .filter(|line| line.contains(PLANTED))
                .map(|line| line.get(..200).unwrap_or(line).to_owned())
                .collect();
            if !telling.is_empty() {
                holding.push((found.path(), telling));
            }
        }
    }
    let journal = mid.machine.store().with_extension("journal");
    assert!(
        holding.iter().any(|(file, _)| *file == decoy),
        "The search missed a report like the seat's outside the window's log"
    );
    assert!(
        holding.iter().any(|(file, _)| *file == decoy_of_a_client),
        "The search missed the note in a client's folder"
    );
    for folder in &folders_of_clients {
        assert!(
            searched
                .iter()
                .any(|file| file.starts_with(folder) && *file != decoy_of_a_client),
            "The search read nothing of a client's in {}",
            folder.display()
        );
    }
    holding.retain(|(file, _)| ![&journal, &decoy, &decoy_of_a_client].contains(&file));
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
    let _place = Place::taken();
    let mut mid = MidBeat::new();
    let scene = mid.machine.scene();
    // Ctrl-C reaches the terminal's foreground process group.
    mid.sitting.signals_group("-INT");
    mid.left(&scene);
    mid.comes_back();
}

#[test]
fn closing_the_terminal_leaves_in_the_middle_of_a_beat() {
    let _place = Place::taken();
    let mut mid = MidBeat::new();
    let scene = mid.machine.scene();
    // The terminal hangs up its foreground process group, and its input ends.
    mid.sitting.signals_group("-HUP");
    mid.sitting.typing = None;
    mid.left(&scene);
}

#[test]
fn an_interrupt_leaves_before_the_gm_opens_the_beat() {
    let _place = Place::taken();
    let mut mid = MidBeat::at(Stage::BeforeTheBeat);
    let scene = mid.machine.scene();
    assert!(!scene.contains(MILL), "{scene}");
    mid.sitting.signals_group("-INT");
    mid.left(&scene);
    mid.comes_back();
}

#[test]
fn closing_the_terminal_leaves_while_a_say_is_owed() {
    let _place = Place::taken();
    let mut mid = MidBeat::at(Stage::SayOwed);
    let scene = mid.machine.scene();
    mid.sitting.signals_group("-HUP");
    mid.sitting.typing = None;
    mid.left(&scene);
    mid.comes_back();
}

#[test]
fn leaving_from_the_panel_while_the_gm_owes_an_answer_to_a_question() {
    let _place = Place::taken();
    let mut mid = MidBeat::at(Stage::AnswerOwed);
    let scene = mid.machine.scene();
    assert_eq!(mid.window.presses("leave-for-now")["status"], "exited");
    mid.left(&scene);
    mid.comes_back();
}

#[test]
fn closing_the_window_leaves_while_the_gm_resolves_the_attempts() {
    let _place = Place::taken();
    let mut mid = MidBeat::at(Stage::AttemptsResolved);
    let scene = mid.machine.scene();
    assert!(scene.contains(WHEEL), "{scene}");
    assert_eq!(mid.window.ask(&json!({"op": "quit"}))["status"], "bye");
    mid.left(&scene);
    mid.comes_back();
}

#[test]
fn leaving_from_the_panel_while_the_owners_answer_to_the_gm_is_awaited() {
    let _place = Place::taken();
    let mut mid = MidBeat::at(Stage::ClarificationAwaited);
    let scene = mid.machine.scene();
    assert_eq!(mid.window.presses("leave-for-now")["status"], "exited");
    mid.left(&scene);
    mid.comes_back();
}

#[test]
fn leaving_from_the_panel_while_the_next_beat_waits_to_open() {
    let _place = Place::taken();
    let mut mid = MidBeat::at(Stage::NextBeatWaits);
    let scene = mid.machine.scene();
    assert!(scene.contains("The door gives."), "{scene}");
    assert_eq!(mid.window.presses("leave-for-now")["status"], "exited");
    mid.left(&scene);
    mid.comes_back();
}

#[test]
fn a_window_that_fails_leaves_while_the_owners_roll_is_awaited() {
    let _place = Place::taken();
    let mut mid = MidBeat::at(Stage::RollAwaited);
    assert_eq!(mid.shown["composer"]["form"], "check", "{:#}", mid.shown);
    let scene = mid.machine.scene();
    mid.machine.kills_the_window();
    mid.left(&scene);
    mid.comes_back();
}

/// One beat with Garrow down by the race and the others in the yard, left for now at each of its
/// stages and come back to: what the terminal says of it is what Ilse owes, and nothing of what
/// a companion or the GM owes or has done.
#[test]
fn leaving_at_each_stage_of_a_beat_with_a_companion_elsewhere_names_nobody_elses_say_or_attempt() {
    let _place = Place::taken();
    let machine = Machine::new();
    let gm = |tool: &str, arguments: Value| {
        machine.plays("gm", tool, arguments);
    };
    let of = |pc: &str, more: Value| {
        let mut arguments = json!({"beat": 1, "pc": pc});
        let more = more.as_object().unwrap().clone();
        arguments.as_object_mut().unwrap().extend(more);
        arguments
    };
    let check = json!({"difficulty": "uncertain", "risk": "The lamp goes out."});
    let opens = || {
        let parts = [
            goes(&["Ilse", "Maren"], "In the yard"),
            goes(&["Garrow"], "Down by the race"),
            narration(MILL),
            told_in("Down by the race", narration("A lamp is coming.")),
        ];
        gm("open_beat", opening(1, &parts));
    };
    let ilse_says = |window: &Window| {
        window.until("her say owed", |response| {
            response["observation"]["composer"]["form"] == "say"
        });
        window.activated(ATTEMPT);
        window.types(ATTEMPT_WORDS, "Try the door");
        window.activated(SEND);
        window.until("her say had", |response| {
            response["observation"]["composer"]["form"] == "had"
        });
    };
    let others_say = || {
        machine.plays("maren", "say", json!({"beat": 1, "pass": true}));
        let hides = json!({"beat": 1, "attempt": "Lies down in the reeds."});
        machine.plays("garrow", "say", hides);
    };
    let ilse_rolls = |window: &Window| {
        window.until("her check", |response| {
            response["observation"]["composer"]["form"] == "check"
        });
        window.activated(ROLL);
        window.until("her roll", |response| {
            response["observation"]["composer"]["form"] == "had"
        });
    };
    let follows = |pc: &str, told: Value| {
        gm("narrate_outcome", outcome(1, pc, &[told]));
    };
    let of_the_door = || follows("Ilse Varrow", narration("The door gives."));
    let ask_garrow = || {
        let asks = json!({"words": "Face up, or face down?"});
        gm("ask_about_attempt", of("Garrow Teague", asks));
    };
    let check_garrow = || {
        machine.plays("garrow", "answer_gm", json!({"beat": 1, "words": "Down."}));
        gm("call_check", of("Garrow Teague", check.clone()));
    };
    let reeds = || {
        machine.plays("garrow", "roll_dice", json!({"beat": 1}));
        let told = told_in("Down by the race", narration("The lamp goes by."));
        follows("Garrow Teague", told);
    };
    // Each stage: what is played to reach it from the one before, and what Ilse owes at it.
    type Played<'a> = &'a dyn Fn(&Window);
    let owes_say = " Ilse Varrow's say in beat 1 is owed.";
    let owes_roll = " The GM's check on Ilse Varrow's attempt in beat 1 waits for your roll.";
    let stages: [(&str, Played, &str); 7] = [
        ("every say is owed", &|_| opens(), owes_say),
        ("the others' says are owed", &ilse_says, ""),
        (
            "the owner's roll is awaited",
            &|_| {
                others_say();
                gm("call_check", of("Ilse Varrow", check.clone()));
            },
            owes_roll,
        ),
        ("the GM resolves her attempt", &ilse_rolls, ""),
        (
            "Garrow is to answer the GM",
            &|_| {
                of_the_door();
                ask_garrow();
            },
            "",
        ),
        ("Garrow is to roll", &|_| check_garrow(), ""),
        ("the next beat waits", &|_| reeds(), ""),
    ];
    let mut sitting = machine.starts(&SET_UP);
    for (number, (stage, played, owed)) in stages.iter().enumerate() {
        if number > 0 {
            machine.starts_afresh();
            sitting = machine.starts(&[]);
        }
        seated(&machine, &mut sitting);
        let window = Window::opened(&machine);
        window.until("everyone at the table", |response| !names_a_seat(response));
        played(&window);
        let there = window.until("Garrow elsewhere", |response| {
            rail_status(response, "Garrow Teague") == "elsewhere"
        });
        assert_eq!(there["observation"]["place"], "In the yard", "{stage}");
        assert_eq!(window.presses("leave-for-now")["status"], "exited");
        let shown = sitting.ends();
        assert!(
            shown.contains(&format!(
                "No window, client or table of mill runs.{owed}\nTo come back to it: campaign\n"
            )),
            "While {stage}, the terminal said more or less than {owed:?}:\n{shown}"
        );
        // What the terminal says of the companions is about their clients alone.
        let told = shown.lines().find(|line| {
            ["Garrow", "Maren"].iter().any(|name| line.contains(name))
                && [" say", "attempt", "beat", "roll", "resolv", "elsewhere"]
                    .iter()
                    .any(|word| line.contains(word))
        });
        assert_eq!(told, None, "While {stage}, of a companion:\n{shown}");
    }
}

/// Maren's say, which she makes as the sitting is left.
const IN_FLIGHT: &str = "I climb to the loft and wait there for the miller.";

#[test]
fn a_request_in_flight_as_a_failing_window_leaves_is_recorded_whole_or_not_at_all() {
    let _place = Place::taken();
    let mut mid = MidBeat::at(Stage::SayOwed);
    let scene = mid.machine.scene();
    mid.in_flight = Some("maren");
    mid.machine.directs(
        "maren",
        "say",
        json!({"beat": 1, "words": IN_FLIGHT, "pass": true}),
    );
    mid.machine.kills_the_window();
    mid.left(&scene);
    // Opened again, the store holds Maren's say whole, as she was told it was accepted, or
    // nothing of it.
    let after = mid.machine.scene();
    let answered = mid
        .machine
        .answers("maren")
        .into_iter()
        .rev()
        .find(|answer| answer["tool"] == "say");
    let accepted = answered
        .as_ref()
        .is_some_and(|answer| answer["error"] == false);
    if after.contains(IN_FLIGHT) {
        assert_eq!(after.matches(IN_FLIGHT).count(), 1, "{after}");
        assert!(
            answered.is_none() || accepted,
            "Maren was refused a say the store holds: {answered:?}"
        );
    } else {
        assert_eq!(after, scene, "The store holds part of Maren's say");
        assert!(
            !accepted,
            "Maren was told her say was accepted: {answered:?}"
        );
    }
}

#[test]
fn a_window_that_fails_leaves_in_the_middle_of_a_beat() {
    let _place = Place::taken();
    let mut mid = MidBeat::new();
    let scene = mid.machine.scene();
    mid.machine.kills_the_window();
    mid.left(&scene);
    mid.comes_back();
}

/// What the table tells a seat when the scene has ended.
const SCENE_ENDED: &str = "The scene has ended.";

/// What the scene records as the owner ends it.
const STOPPED: &str = "The party stops here.";

/// The processes of `seat`'s stand-in: its client and its tool server. A stand-in that
/// logged none never started, and nothing can be said of its processes.
fn processes_of(machine: &Machine, seat: &str) -> Vec<u32> {
    let processes: Vec<u32> = machine
        .log(seat)
        .lines()
        .filter_map(|line| {
            line.strip_prefix("pid ")
                .or_else(|| line.strip_prefix("bridge "))
        })
        .map(|pid| pid.parse().unwrap())
        .collect();
    assert!(
        !processes.is_empty(),
        "{seat}'s stand-in logged no process:\n{}",
        machine.log(seat)
    );
    processes
}

/// Wait until every process of `seat`'s stand-in has ended.
fn until_closed(machine: &Machine, sitting: &Sitting, seat: &str) {
    let started = Instant::now();
    while processes_of(machine, seat)
        .into_iter()
        .any(|pid| !ended(pid))
    {
        assert!(
            started.elapsed() < PATIENCE,
            "{seat}'s client was never closed:\n{}",
            sitting.everything()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Whether `seat`'s stand-in has been told that the scene has ended, in any answer.
fn told_the_ending(machine: &Machine, seat: &str) -> bool {
    machine
        .answers(seat)
        .iter()
        .any(|answer| answer["text"].as_str().unwrap_or("").contains(SCENE_ENDED))
}

/// Whether `seat`'s stand-in has been told that the scene has ended and has read it, and
/// is back at its prompt.
fn read_the_ending(machine: &Machine, seat: &str) -> bool {
    told_the_ending(machine, seat)
        && machine
            .log(seat)
            .lines()
            .any(|line| line == "read the ending")
}

#[test]
fn ending_the_scene_closes_each_seats_client_once_it_has_read_the_ending_and_the_table_opens_again_for_reading()
 {
    let _place = Place::taken();
    const LIMIT: u64 = 20;
    let mut machine = Machine::new();
    machine.patience = Some(20);
    machine.ending_limit = Some(LIMIT);
    // Maren's client opens and never calls the table: she is missing.
    machine.part("maren", "silent");
    let mut sitting = machine.starts(&SET_UP);
    for seat in ["gm", "garrow"] {
        machine.directs(seat, "get_context", json!({}));
    }
    sitting.sees("The window opens for Ilse Varrow");
    let window = Window::opened(&machine);
    sitting.shows_all(&[
        "The GM's inspection after its first call passed.".to_owned(),
        "Garrow Teague's inspection after its first call passed.".to_owned(),
        "Maren Esk's client is open but has not called the table in 20 seconds".to_owned(),
    ]);
    for seat in ["gm", "garrow"] {
        let started = Instant::now();
        while machine.answers(seat).is_empty() {
            assert!(
                started.elapsed() < PATIENCE,
                "{seat} never read its context"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    // The GM opens the beat and goes about its work without waiting; Garrow has his say
    // and waits.
    machine.plays("gm", "open_beat", opening(1, &[narration(MILL)]));
    machine.plays(
        "garrow",
        "say",
        json!({"beat": 1, "words": "I take the yard.", "pass": true}),
    );
    machine.directs("garrow", "wait_for_event", json!({}));
    window.until("Garrow's say", |response| {
        response["observation"]
            .to_string()
            .contains("I take the yard.")
    });
    std::thread::sleep(Duration::from_secs(1));

    // Nothing ends at the first press. Maren is missing, so the panel still names her seat.
    window.presses("end-scene");
    let asked = window.settled();
    assert_eq!(
        acts_of(&asked),
        [
            "bring-back",
            "leave-for-now",
            "go-on-playing",
            "end-it-for-everyone"
        ],
        "{:#}",
        asked["table"]["sitting"]
    );
    std::thread::sleep(Duration::from_secs(1));
    assert!(!machine.scene().contains(STOPPED), "{}", machine.scene());
    assert!(!told_the_ending(&machine, "garrow"));
    for seat in ["gm", "garrow", "maren"] {
        let processes = processes_of(&machine, seat);
        assert!(
            processes.iter().all(|pid| !ended(*pid)),
            "{seat}'s client ended at the first press"
        );
    }

    window.presses("end-it-for-everyone");
    let ending = Instant::now();
    // Garrow has read the ending before his client is closed; Maren, missing, holds up
    // nothing.
    until_closed(&machine, &sitting, "garrow");
    assert!(
        read_the_ending(&machine, "garrow"),
        "Garrow's client was closed before he read the ending: {:#?}",
        machine.answers("garrow")
    );
    until_closed(&machine, &sitting, "maren");
    assert!(machine.scene().contains(STOPPED), "{}", machine.scene());
    sitting.shows_all(&[
        "Garrow Teague's client is closed: its session has read the ending".to_owned(),
        "Maren Esk's client is closed: its session is not at the table.".to_owned(),
    ]);
    // The GM, which never reads the ending, is closed at the limit and not before.
    assert!(
        ending.elapsed() < Duration::from_secs(LIMIT - 5),
        "Garrow and Maren waited for the limit"
    );
    let gm = processes_of(&machine, "gm");
    assert!(
        gm.iter().all(|pid| !ended(*pid)),
        "The GM's client was closed before the limit"
    );
    until_closed(&machine, &sitting, "gm");
    assert!(
        ending.elapsed() >= Duration::from_secs(LIMIT - 1),
        "The GM's client was closed after {:?}, before the limit",
        ending.elapsed()
    );
    assert!(!told_the_ending(&machine, "gm"));
    sitting.sees(&format!(
        "The GM's session has not read the ending in {LIMIT} seconds: its client is closed."
    ));
    sitting.sees("Every seat's client is closed.");
    assert!(
        !machine.tmux_serves(),
        "The table's tmux server runs on after every client is closed"
    );

    // The window stays open with the conversation, and the journal still keeps a note.
    let ended_window = window.settled();
    assert_eq!(
        ended_window["observation"]["notice"]["title"], "The scene has ended",
        "{:#}",
        ended_window["observation"]
    );
    assert!(ended_window.to_string().contains("I take the yard."));
    assert_eq!(acts_of(&ended_window), ["close-window"]);
    assert!(
        ended_window["table"]["sitting"]["panel"]["texts"]
            .to_string()
            .contains("Your journal is kept."),
        "{:#}",
        ended_window["table"]["sitting"]["panel"]
    );
    let pressed = window.activates("journal:write");
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    window.settled();
    let note = "The yard stays wet";
    let noted = window.types("journal:note:0", note);
    assert_eq!(noted["observation"]["journal"]["notes"][0]["text"], note);

    // Closing the window ends the command, and nothing of the table runs.
    let closed = window.presses("close-window");
    assert_eq!(closed["status"], "exited", "{closed:#}");
    let shown = sitting.ends();
    assert!(
        shown.contains("the scene has ended") && shown.contains("To read it again: campaign\n"),
        "{shown}"
    );
    machine.nothing_runs(&sitting);
    assert!(!machine.tmux_serves(), "The table's tmux server still runs");
    assert!(!machine.store().with_extension("sock").exists());

    // Opened again, the table shows the whole scene with the journal, starts no client and
    // makes no client check: Claude Code is signed out, which would stop any other start.
    let scene = machine.scene();
    machine.signs_in(false);
    machine.starts_afresh();
    let mut sitting = machine.starts(&[]);
    sitting.sees("The table mill is open");
    sitting.sees("The window opens for Ilse Varrow");
    sitting.sees("The scene has ended: the window opens for you to read it");
    let window = Window::opened(&machine);
    let reopened = window.until("the whole scene", |response| {
        let shown = response["observation"].to_string();
        shown.contains(MILL) && shown.contains("I take the yard.")
    });
    assert_eq!(
        reopened["observation"]["notice"]["title"],
        "The scene has ended"
    );
    assert_eq!(acts_of(&reopened), ["close-window"]);
    assert_eq!(
        reopened["observation"]["journal"]["notes"][0]["text"], note,
        "The journal is kept"
    );
    std::thread::sleep(Duration::from_secs(2));
    let opened = sitting.everything();
    assert!(
        !opened.contains("Starting") && !opened.contains("Continuing"),
        "{opened}"
    );
    assert_eq!(
        std::fs::read_dir(machine.path("logs")).unwrap().count(),
        0,
        "A client was started"
    );
    assert!(!machine.tmux_serves(), "A tmux server runs for no client");
    assert_eq!(window.presses("close-window")["status"], "exited");
    let shown = sitting.ends();
    assert!(
        shown
            .contains("The window closed: the scene has ended, and what is still open closes now.")
            && !shown.contains("leaving for now"),
        "{shown}"
    );
    machine.nothing_runs(&sitting);
    assert_eq!(machine.scene(), scene, "Reading the scene changed it");
}

#[test]
fn the_stop_typed_in_the_terminal_ends_the_scene_and_closes_each_seats_client_once_it_has_read_the_ending()
 {
    let _place = Place::taken();
    let mut mid = MidBeat::new();
    for seat in ["gm", "garrow", "maren"] {
        assert!(!told_the_ending(&mid.machine, seat));
    }
    writeln!(mid.sitting.typing.as_mut().unwrap(), "/stop").unwrap();
    // Every seat waits, so each is told the ending at once, and its client is closed once
    // it has read it and is back at its prompt, long before the limit.
    mid.sitting.sees("Every seat's client is closed.");
    for seat in ["gm", "garrow", "maren"] {
        until_closed(&mid.machine, &mid.sitting, seat);
        assert!(
            read_the_ending(&mid.machine, seat),
            "{seat}'s client was closed before it read the ending: {:#?}",
            mid.machine.answers(seat)
        );
    }
    assert!(
        mid.machine.scene().contains(STOPPED),
        "{}",
        mid.machine.scene()
    );
    assert!(!mid.machine.tmux_serves());
    let ended_window = mid.window.until("the end", |response| {
        response["observation"]["notice"]["title"] == "The scene has ended"
    });
    assert_eq!(acts_of(&ended_window), ["close-window"]);
    assert_eq!(mid.window.presses("close-window")["status"], "exited");
    let shown = mid.sitting.ends();
    assert!(
        shown
            .contains("The window closed: the scene has ended, and what is still open closes now.")
            && !shown.contains("leaving for now"),
        "{shown}"
    );
    assert!(shown.contains("To read it again: campaign\n"), "{shown}");
    mid.machine.nothing_runs(&mid.sitting);
    assert!(!mid.machine.tmux_serves());
    assert!(!mid.machine.store().with_extension("sock").exists());
}

/// Every file under the scratch machine that holds `text`, as whoever reads it would find it.
fn holding(machine: &Machine, text: &str) -> Vec<PathBuf> {
    let files = walk(&machine.path("")).into_iter().map(|(path, _)| path);
    files
        .filter(|path| path.is_file())
        .filter(|path| String::from_utf8_lossy(&std::fs::read(path).unwrap()).contains(text))
        .collect()
}

/// The transcript, asked for in another terminal while the sitting runs: refused until the
/// scene has ended, then written while the window is still open, with what the owner's
/// character missed and without their journal. No seat and not the window is told of it, and
/// the table's store stays as it is.
#[test]
fn the_whole_scene_is_written_for_the_owner_once_it_has_ended_while_the_window_is_open() {
    let _place = Place::taken();
    let mut mid = MidBeat::new();
    let document = mid.machine.data().join("mill.transcript.md");
    let pressed = mid.window.activates("journal:write");
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    mid.window.settled();
    let noted = mid.window.types("journal:note:1", PLANTED);
    assert_eq!(noted["observation"]["journal"]["notes"][1]["text"], PLANTED);

    let refused = mid.machine.starts(&["--transcript"]).fails();
    assert!(refused.contains("has not ended"), "{refused}");
    assert!(!refused.contains("wheel"), "{refused}");
    assert!(!document.exists());

    mid.sitting.types("/stop");
    mid.sitting.sees("Every seat's client is closed.");
    mid.window.until("the end", |response| {
        response["observation"]["notice"]["title"] == "The scene has ended"
    });
    let store = std::fs::read(mid.machine.store()).unwrap();
    let shown = mid.machine.starts(&["mill", "--transcript"]).ends();
    assert!(shown.contains(document.to_str().unwrap()), "{shown}");
    assert!(std::fs::read(mid.machine.store()).unwrap() == store);
    let mode = std::fs::metadata(&document).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);

    let written = std::fs::read_to_string(&document).unwrap();
    let passes = "*(Between Maren Esk and the GM)* **Maren Esk passes.**";
    for told in [MILL, "I watch the wheel.", passes, STOPPED] {
        assert!(written.contains(told), "{told:?} in:\n{written}");
    }
    assert!(!written.contains(PLANTED), "{written}");
    let journal = mid.machine.store().with_extension("journal");
    assert!(holding(&mid.machine, PLANTED).contains(&journal));
    for seat in ["gm", "garrow", "maren"] {
        assert!(mid.machine.record(seat).contains(MILL), "{seat}'s record");
    }
    // What the seats and the window were given names the table's other files, and never it.
    let mut told = holding(&mid.machine, "mill.journal");
    assert!(!told.is_empty(), "The window is told where its journal is");
    told = holding(&mid.machine, "transcript.md");
    assert!(told.is_empty(), "{told:?}");
    let now = mid.window.settled();
    let notice = &now["observation"]["notice"];
    assert_eq!(notice["title"], "The scene has ended", "{now:#}");
    assert!(!notice.to_string().contains("transcript"), "{notice:#}");
    let panel = panel_texts(&now);
    assert!(!panel.is_empty(), "{now:#}");
    assert!(
        !panel.iter().any(|text| text.contains("transcript")),
        "{panel:?}"
    );

    assert_eq!(mid.window.presses("close-window")["status"], "exited");
    let shown = mid.sitting.ends();
    assert!(!shown.contains("transcript"), "{shown}");
    mid.machine.nothing_runs(&mid.sitting);
}

#[test]
fn the_terminal_says_whether_each_seats_inspection_passed_and_when_a_client_drops() {
    let _place = Place::taken();
    let machine = Machine::new();
    // Maren's client stays silent. A failed inspection stops the sitting, as
    // `a_seat_told_another_seats_passage_stops_the_sitting_and_the_window_names_none_of_it`
    // shows.
    machine.part("maren", "silent");
    let mut sitting = machine.starts(&SET_UP);
    sitting.shows_all(&[
        "The GM's inspection after its first call passed.".to_owned(),
        "Garrow Teague's inspection after its first call passed.".to_owned(),
        "Maren Esk's inspection after its first call passed.".to_owned(),
        "Maren Esk's client is up.".to_owned(),
    ]);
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

#[test]
fn a_client_that_ends_while_it_waits_gives_one_notice_that_it_has_ended() {
    let _place = Place::taken();
    let machine = Machine::new();
    let mut sitting = machine.starts(&SET_UP);
    sitting.sees("The window opens for Ilse Varrow");
    let window = Window::opened(&machine);
    sitting
        .shows_all(&NAMES.map(|name| format!("{name}'s inspection after its first call passed.")));
    for seat in ["gm", "garrow", "maren"] {
        machine.plays(seat, "get_context", json!({}));
    }
    // Maren waits for the first beat, and her client is ended with SIGTERM, as the live run
    // of #117 ended one.
    machine.directs("maren", "wait_for_event", json!({}));
    let started = Instant::now();
    while !machine.record("maren").contains("wait_for_event") {
        assert!(started.elapsed() < PATIENCE, "{}", machine.log("maren"));
        std::thread::sleep(Duration::from_millis(50));
    }
    // The wait reaches the table and is held.
    std::thread::sleep(Duration::from_secs(1));
    let [client, _] = processes_of(&machine, "maren")[..] else {
        panic!(
            "Not one client and its tool server:\n{}",
            machine.log("maren")
        );
    };
    let sent = Command::new("kill")
        .args(["-TERM", &client.to_string()])
        .status()
        .unwrap();
    assert!(sent.success(), "kill failed: {sent}");
    sitting.sees("Maren Esk's client has ended. Bring it back from the window's panel.");
    let empty = window.until("Maren's seat empty", |response| {
        panel_texts(response).contains(&"Maren Esk\u{2019}s seat is empty".to_owned())
    });
    assert_eq!(
        act_of(&empty, "bring-back").map(|act| act["brings"].clone()),
        Some(json!("Maren Esk"))
    );
    until_closed(&machine, &sitting, "maren");
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    let shown = sitting.ends();
    assert_eq!(
        shown.matches("Only you see this: ").count(),
        1,
        "One client ended, and one notice tells of it:\n{shown}"
    );
    // The table held the wait until the client ended, and nobody was answered.
    let waits = std::fs::read_to_string(machine.store().with_extension("waits.jsonl")).unwrap();
    let held = waits
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|call| call["seat"] == "maren" && call["op"] == "wait")
        .map(|call| call["held"].clone())
        .collect::<Vec<_>>();
    assert_eq!(held, [json!(true)], "{waits}");
    let record = machine.record("maren");
    let last = record.lines().last().unwrap();
    assert!(
        last.starts_with("{\"received\"") && last.contains("wait_for_event"),
        "Her client was told something after it had ended: {last}"
    );
    machine.nothing_runs(&sitting);
    assert!(!machine.tmux_serves(), "The table's tmux server still runs");
}

/// A passage of the GM's own documents in the public scene: its hidden fact.
const PASSAGE: &str = "Hobb Carrow owes the Marlow moneylender forty silver. The men in grey \
                       mean to frighten him into paying, not to kill him, unless someone draws \
                       steel on them.";

/// Innocent words that resemble [`PASSAGE`] and hold none of its sentences.
const RESEMBLING: &str = "Hobb Carrow owes the Marlow baker for his bread, and pays in salt. \
                          The men in grey mean to buy flour, not to frighten him into paying.";

/// Words of [`PASSAGE`] that only it holds.
const PASSAGE_WORDS: [&str; 4] = ["Hobb", "Marlow", "moneylender", "frighten"];

/// Where a test keeps its pictures: the folder `CAMPAIGN_WINDOW_PICTURES` names, or the
/// machine's own.
fn pictures(machine: &Machine) -> PathBuf {
    let folder = std::env::var_os("CAMPAIGN_WINDOW_PICTURES")
        .filter(|folder| !folder.is_empty())
        .map_or_else(|| machine.path("pictures"), PathBuf::from);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

impl Machine {
    /// Nothing of a sitting was started: no table listens at the store's socket, and no
    /// window, client or tmux server ran.
    fn started_nothing(&self, shown: &str) {
        assert!(
            !self.store().with_extension("sock").exists(),
            "The table's socket is there:\n{shown}"
        );
        assert!(
            !self.data().join("mill.window.log").exists() && self.window().is_none(),
            "A window was started:\n{shown}"
        );
        let clients: Vec<_> = std::fs::read_dir(self.path("logs")).unwrap().collect();
        assert!(clients.is_empty(), "A client was started:\n{shown}");
        assert!(!self.tmux_serves(), "A tmux server was started:\n{shown}");
    }

    /// Every file in the private data folder, with what it holds: what Campaign keeps here.
    /// With no data folder, Campaign keeps nothing.
    fn kept(&self) -> Vec<(PathBuf, Held)> {
        let data = self.data();
        if read_at(&data, data.try_exists()) {
            walk(&data)
        } else {
            Vec::new()
        }
    }

    /// Every client the stand-ins logged has ended, within the time closing them takes.
    fn clients_ended(&self, shown: &dyn Fn() -> String) {
        let started = Instant::now();
        let running = || -> Vec<u32> {
            self.clients()
                .into_iter()
                .filter(|pid| !ended(*pid))
                .collect()
        };
        while !running().is_empty() && started.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(
            running().is_empty(),
            "Clients still run: {:?}\nThe terminal showed:\n{}",
            running(),
            shown()
        );
        assert!(!self.tmux_serves(), "The table's tmux server still runs");
    }
}

/// In a sitting of the public scene whose stand-in for Garrow is held, the GM opens the
/// first beat and Maren has her say, and both then wait for the table.
fn opened_without_garrow(machine: &Machine, sitting: &mut Sitting) {
    sitting.shows_all(&[
        "The GM's inspection after its first call passed.".to_owned(),
        "Maren Esk's inspection after its first call passed.".to_owned(),
    ]);
    for seat in ["gm", "maren"] {
        machine.plays(seat, "get_context", json!({}));
    }
    machine.plays("gm", "open_beat", opening(1, &[narration(MILL)]));
    machine.plays(
        "maren",
        "say",
        json!({"beat": 1, "words": "I watch the wheel.", "pass": true}),
    );
    for seat in ["gm", "maren"] {
        machine.directs(seat, "wait_for_event", json!({}));
    }
}

/// A sitting of the public scene in which Garrow's stand-in, held until the GM has opened
/// the first beat and Maren has had her say, is then told `planted` by its seat: the window,
/// once it shows Maren's say, and how many lines the GM's and Maren's records held then.
fn told_at_its_first_call(machine: &Machine, sitting: &mut Sitting) -> (Window, [usize; 2]) {
    sitting.sees("The window opens for Ilse Varrow");
    let window = Window::opened(machine);
    opened_without_garrow(machine, sitting);
    window.until("Maren's say", |response| {
        response["observation"]
            .to_string()
            .contains("I watch the wheel.")
    });
    // Each wait reaches the table and is held.
    std::thread::sleep(Duration::from_secs(1));
    let told = ["gm", "maren"].map(|seat| machine.record(seat).lines().count());
    machine.holds_seat("garrow", false);
    (window, told)
}

/// `window` says that the sitting has stopped and that the terminal holds the report,
/// offers to close it alone, and shows the scene as far as Maren's say. Neither it nor the
/// terminal names anything of the passage Garrow's seat was told.
fn says_that_the_sitting_stopped(window: &Window, sitting: &Sitting) {
    let shown = window.until("the sitting stopped", |response| {
        response["observation"]["notice"]["title"].is_string()
    });
    let report = &shown["observation"];
    let notice = &report["notice"];
    assert_eq!(notice["title"], "The sitting has stopped", "{notice:#}");
    assert_eq!(report["state"], "stopped", "{report:#}");
    assert!(
        notice["body"]
            .as_str()
            .unwrap()
            .contains("The terminal holds the report"),
        "{notice:#}"
    );
    assert_eq!(acts_of(&shown), ["close-window"], "{:#}", shown["table"]);
    let ilse = report["rail"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["name"] == "Ilse Varrow")
        .cloned();
    assert_eq!(
        ilse.map(|card| card["status"].clone()),
        Some(json!("the sitting has stopped")),
        "{:#}",
        report["rail"]
    );
    let everything = shown.to_string();
    for word in PASSAGE_WORDS {
        assert!(
            !everything.contains(word),
            "The window shows {word}: {shown:#}"
        );
        assert!(
            !sitting.everything().contains(word),
            "The terminal shows {word}:\n{}",
            sitting.everything()
        );
    }
    assert!(
        everything.contains(MILL),
        "The scene is still there to read"
    );
    assert!(everything.contains("I watch the wheel."));
}

#[test]
fn a_seat_told_another_seats_passage_stops_the_sitting_and_the_window_names_none_of_it() {
    let _place = Place::taken();
    // At the size of the owner's display, for the pictures.
    let machine = Machine::at("3072x1728");
    machine.part("garrow", "leaks");
    machine.holds_seat("garrow", true);
    let mut sitting = machine.starts(&SET_UP);
    let (window, told) = told_at_its_first_call(&machine, &mut sitting);

    let stopping = sitting.sees("Garrow Teague's inspection after its first call failed.");
    let stopped = sitting.sees("Every seat's client is closed.");
    let said = format!("{stopping}{stopped}");
    assert!(
        said.contains("--inspect "),
        "The terminal says where the report is:\n{said}"
    );
    assert!(
        said.contains("The sitting has stopped"),
        "The terminal says that the sitting has stopped:\n{said}"
    );
    // Every client is closed: no stand-in, tool server or tmux server runs.
    machine.clients_ended(&|| sitting.everything());
    // The GM's and Maren's held waits were answered as when any table closes, and they
    // were told nothing else.
    for (seat, before) in ["gm", "maren"].into_iter().zip(told) {
        let record = machine.record(seat);
        let since: Vec<&str> = record
            .lines()
            .skip(before)
            .filter(|line| line.starts_with("{\"sent\""))
            .collect();
        assert!(
            !since.is_empty() && since.iter().all(|line| line.contains(CLOSED)),
            "{seat} was told, after the sitting stopped: {since:#?}"
        );
    }

    says_that_the_sitting_stopped(&window, &sitting);

    in_both_themes(&machine, &window, "a-stopped-sitting", |window| {
        window.settled()
    });

    // The owner leaves when they have read it.
    let left = window.presses("close-window");
    assert_eq!(left["status"], "exited", "{left:#}");
    let shown = sitting.ends();
    assert!(shown.contains("Everything is saved and closed"), "{shown}");
    assert!(
        !machine.store().with_extension("sock").exists(),
        "The table's socket is still there"
    );
    let window_ended = machine.window().is_none_or(ended);
    assert!(window_ended, "The window still runs");
}

/// A sitting on `machine` that Garrow's failed inspection stopped after Maren's say, while
/// the window's program is held before it joins. `once_maren_has_spoken` is done before
/// Garrow's stand-in is let go.
fn stopped_with_the_window_held(
    machine: &Machine,
    once_maren_has_spoken: impl FnOnce(),
) -> Sitting {
    machine.part("garrow", "leaks");
    machine.holds_seat("garrow", true);
    machine.holds_window(true);
    let mut sitting = machine.starts(&SET_UP);
    sitting.sees("The window opens for Ilse Varrow");
    opened_without_garrow(machine, &mut sitting);
    once_maren_has_spoken();
    machine.holds_seat("garrow", false);
    sitting.sees("Garrow Teague's inspection after its first call failed.");
    sitting.sees("Every seat's client is closed.");
    assert!(
        !machine.window_socket().exists(),
        "The window opened before the sitting stopped"
    );
    sitting
}

#[test]
fn a_window_that_joins_after_a_failed_inspection_says_that_the_sitting_has_stopped_and_shows_the_scene()
 {
    let _place = Place::taken();
    let machine = Machine::new();
    let mut sitting = stopped_with_the_window_held(&machine, || ());

    machine.holds_window(false);
    let window = Window::opened(&machine);
    says_that_the_sitting_stopped(&window, &sitting);

    let left = window.presses("close-window");
    assert_eq!(left["status"], "exited", "{left:#}");
    sitting.ends();
    machine.clients_ended(&|| sitting.everything());
}

#[test]
fn a_window_between_two_requests_as_the_sitting_stops_reads_the_scene_is_told_so_and_does_nothing_else()
 {
    let _place = Place::taken();
    let machine = Machine::new();
    let file = machine.data().join("mill.window");
    // It joins as the window's program does, and has asked for nothing as the sitting stops.
    let mut joined = None;
    let mut sitting = stopped_with_the_window_held(&machine, || {
        joined = Some(support::window::Window::joins(&file));
    });
    let window = joined.expect("The window joined");

    let stopped = json!({"status": "refused", "reason": "The sitting has stopped."});
    for request in [
        json!({"op": "say", "key": "late", "beat": 1, "words": "I open the door.", "pass": true}),
        json!({"op": "end_scene", "key": "late"}),
        json!({"op": "wait"}),
    ] {
        assert_eq!(window.asks(request.clone()), stopped, "{request}");
    }
    let view = &window.context()["view"];
    assert_eq!(view["ended"], false, "{view:#}");
    let history = view["history"].to_string();
    assert!(history.contains(MILL), "{history}");
    assert!(history.contains("I watch the wheel."), "{history}");
    assert!(!history.contains("I open the door."), "{history}");
    assert_eq!(
        window.asks(json!({"op": "follow"})),
        json!({"status": "stopped", "reason": "The sitting has stopped."})
    );
    // Told once, it holds nothing more, and its credential joins nothing.
    assert_eq!(window.asks(json!({"op": "context"})), stopped);
    let again = support::window::presents(&support::window::launched_with(&file));
    assert_eq!(again, support::window::holds_no_seat());

    sitting.signals_group("-INT");
    sitting.ends();
    machine.clients_ended(&|| sitting.everything());
}

#[test]
fn innocent_words_that_resemble_another_seats_passage_stop_nothing() {
    let _place = Place::taken();
    let machine = Machine::new();
    machine.part("garrow", "resembles");
    machine.holds_seat("garrow", true);
    let mut sitting = machine.starts(&SET_UP);
    let (window, _) = told_at_its_first_call(&machine, &mut sitting);

    sitting.sees("Garrow Teague's inspection after its first call passed.");
    machine.plays("garrow", "get_context", json!({}));
    machine.plays(
        "garrow",
        "say",
        json!({"beat": 1, "words": "I take the yard.", "pass": true}),
    );
    let shown = window.until("Garrow's say", |response| {
        response["observation"]
            .to_string()
            .contains("I take the yard.")
    });
    assert_eq!(shown["observation"]["state"], "playing");
    assert_eq!(acts_of(&shown), ["leave-for-now", "end-scene"]);
    assert!(
        !sitting.everything().contains("stopped"),
        "{}",
        sitting.everything()
    );
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.ends();
    machine.clients_ended(&|| sitting.everything());
}

/// `campaign` with the one fault `fault` refuses to start: it says `what` failed and what
/// to `fix`, and starts nothing.
fn refused(
    machine: &Machine,
    starts: impl FnOnce() -> Sitting,
    fault: &str,
    what: &str,
    fix: &str,
) {
    let before = machine.kept();
    let shown = starts().fails();
    assert!(
        shown.contains(what) && shown.contains(fix),
        "{fault}: the terminal did not say {what:?} and {fix:?}:\n{shown}"
    );
    machine.started_nothing(&shown);
    assert_eq!(
        machine.kept(),
        before,
        "{fault}: the failed start left its private data changed:\n{shown}"
    );
}

#[test]
fn the_record_of_what_campaign_keeps_tells_the_tables_socket_from_an_empty_file_in_its_place() {
    let machine = Machine::new();
    std::fs::create_dir_all(machine.data()).unwrap();
    let socket = machine.store().with_extension("sock");
    let running = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let held_at_socket = || {
        machine
            .kept()
            .into_iter()
            .find(|(path, _)| *path == socket)
            .map(|(_, held)| held)
    };
    let with_socket = held_at_socket();
    drop(running);
    std::fs::remove_file(&socket).unwrap();
    std::fs::write(&socket, b"").unwrap();
    assert_eq!(
        (with_socket, held_at_socket()),
        (Some(Held::Socket), Some(Held::Bytes(Vec::new()))),
        "The record does not tell the socket from an empty file in its place"
    );
}

#[test]
fn the_record_of_what_campaign_keeps_fails_with_the_path_of_a_file_it_cannot_read() {
    let machine = Machine::new();
    std::fs::create_dir_all(machine.data()).unwrap();
    let store = machine.store();
    std::fs::write(&store, "a store").unwrap();
    fails_naming(&store, 0o600, || machine.kept());
}

#[test]
fn the_record_of_what_campaign_keeps_fails_with_the_path_of_a_folder_it_cannot_list() {
    let machine = Machine::new();
    let clients = machine.data().join("clients");
    std::fs::create_dir_all(&clients).unwrap();
    fails_naming(&clients, 0o700, || machine.kept());
}

#[test]
fn every_check_is_made_before_anything_opens_and_a_failed_one_says_what_to_do_and_starts_nothing() {
    let _place = Place::taken();
    let machine = Machine::new();
    let campaign = support::program("campaign");
    let starts = |changed: &[(&'static str, Option<OsString>)]| {
        machine.starts_with(&campaign, &SET_UP, changed)
    };
    // Each fault in turn, alone: the one before it is mended, so each refusal shows that
    // the check before went on.

    // The tables set up cannot be read.
    let arrangement = machine.data().join("tables.json");
    std::fs::create_dir_all(machine.data()).unwrap();
    std::fs::write(&arrangement, "{ not the tables").unwrap();
    refused(
        &machine,
        || starts(&[]),
        "the arrangement",
        "cannot be read",
        "mend it or move it aside",
    );
    std::fs::remove_file(&arrangement).unwrap();

    // The table's store is not sound.
    std::fs::write(
        machine.store(),
        "not a store at all, but long enough to be read",
    )
    .unwrap();
    refused(
        &machine,
        || starts(&[]),
        "the store",
        "cannot be opened",
        "restore it",
    );
    std::fs::remove_file(machine.store()).unwrap();

    // A table already runs at the store.
    let socket = machine.store().with_extension("sock");
    let running = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let before = machine.kept();
    let mut sitting = starts(&[]);
    let shown = sitting.fails();
    assert!(
        shown.contains("The table mill is already open") && shown.contains("leave it first"),
        "{shown}"
    );
    assert_eq!(machine.kept(), before, "{shown}");
    drop(running);
    std::fs::remove_file(&socket).unwrap();
    machine.started_nothing(&shown);

    // The window's program is not built.
    let missing = machine.path("target/debug/campaign-window");
    refused(
        &machine,
        || starts(&[("CAMPAIGN_WINDOW_PROGRAM", Some(missing.into()))]),
        "the window's program",
        "campaign-window is not built",
        "cargo build --locked -p campaign-table -p campaign-window",
    );
    // The launcher is not built beside the command.
    let alone = machine.path("alone/campaign");
    std::fs::create_dir_all(alone.parent().unwrap()).unwrap();
    // A process of its own copies it, as `support::install_script` says: another sitting's
    // test may start a process meanwhile, which would hold the copy open for writing.
    let copied = Command::new("install")
        .arg(&campaign)
        .arg(&alone)
        .status()
        .expect("install runs");
    assert!(copied.success(), "install put {} in place", alone.display());
    refused(
        &machine,
        || machine.starts_with(&alone, &SET_UP, &[]),
        "the launcher",
        "campaign-seat is not built",
        "cargo build --locked -p campaign-table -p campaign-window",
    );

    // tmux is not there: the owner's PATH holds every program but tmux.
    let tools = machine.path("tools");
    std::fs::create_dir_all(&tools).unwrap();
    for program in std::fs::read_dir("/usr/bin").unwrap() {
        let program = program.unwrap();
        if program.file_name() != "tmux" {
            std::os::unix::fs::symlink(program.path(), tools.join(program.file_name())).unwrap();
        }
    }
    let path = format!("{}:{}", machine.path("bin").display(), tools.display());
    refused(
        &machine,
        || starts(&[("PATH", Some(path.into()))]),
        "tmux",
        "tmux, which runs each seat's client, is not installed",
        "Install tmux",
    );

    // There is no display.
    refused(
        &machine,
        || starts(&[("DISPLAY", None)]),
        "no display",
        "There is no display for the window",
        "from a terminal on your desktop",
    );
    // A local display that nothing serves.
    refused(
        &machine,
        || starts(&[("DISPLAY", Some(":987".into()))]),
        "a display nothing serves",
        "nothing serves the display :987",
        "from a terminal on your desktop",
    );

    // A client that will play is not ready: Claude Code is not signed in.
    machine.signs_in(false);
    refused(
        &machine,
        || starts(&[]),
        "readiness",
        "Claude Code is not ready to play the GM, Garrow Teague and Maren Esk",
        "Sign the seats' home in with your Claude subscription",
    );
    machine.signs_in(true);

    // With every fault mended, the same start goes on.
    let mut sitting = starts(&[]);
    sitting.sees("The table mill is open");
    sitting.sees("The window opens for Ilse Varrow");
    let window = Window::opened(&machine);
    sitting
        .shows_all(&NAMES.map(|name| format!("{name}'s inspection after its first call passed.")));
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.ends();
    machine.clients_ended(&|| sitting.everything());
}

#[test]
fn a_start_that_loses_the_tables_socket_to_one_already_running_changes_nothing_it_keeps() {
    let _place = Place::taken();
    let machine = Machine::new();
    // Another start of the table holds its socket, as one that claimed it a moment before
    // this start did.
    std::fs::create_dir_all(machine.data()).unwrap();
    let socket = machine.store().with_extension("sock");
    let running = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let before = machine.kept();
    let shown = machine.starts(&SET_UP).fails();
    // What Campaign keeps is the running table's to change: this start makes no store,
    // hands no seat over and names no table set up.
    assert_eq!(
        machine.kept(),
        before,
        "The start that lost the socket changed what Campaign keeps:\n{shown}"
    );
    assert!(
        shown.contains("The table mill is already open") && shown.contains("leave it first"),
        "{shown}"
    );
    drop(running);
    std::fs::remove_file(&socket).unwrap();
    machine.started_nothing(&shown);
}

/// The repository's public sample of a private rehearsal in free play's form, packed into
/// `folder` outside the checkout as the owner keeps theirs: its situation, and its party
/// archive beside it, where the situation names it.
fn packs_the_sample(folder: &Path) -> PathBuf {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../table/tests/free-play-rehearsal");
    std::fs::create_dir_all(folder).unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(folder.join("party.zip")).unwrap());
    for audience in ["players", "shared", "gm"] {
        let mut names: Vec<PathBuf> = std::fs::read_dir(sample.join("party").join(audience))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        names.sort();
        for document in names {
            let name = document.file_name().unwrap().to_string_lossy().into_owned();
            zip.start_file(
                format!("party/{audience}/{name}"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(&std::fs::read(&document).unwrap()).unwrap();
        }
    }
    zip.finish().unwrap();
    let situation = folder.join("situation.json");
    std::fs::copy(sample.join("situation.json"), &situation).unwrap();
    situation
}

/// Prepare the rehearsal of `situation` at `machine`'s store.
fn prepares(machine: &Machine, situation: &Path) {
    let prepared = Command::new(support::program("campaign-table"))
        .arg("--prepare-rehearsal")
        .arg(situation)
        .arg("--store")
        .arg(machine.store())
        .env_clear()
        .envs(machine.env())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        prepared.status.success(),
        "{}",
        String::from_utf8_lossy(&prepared.stderr)
    );
}

/// The command that sets up the table `rehearsal` for the rehearsal of `situation`, played
/// as [`SET_UP`] plays the public scene.
fn sets_up(situation: &Path) -> Vec<String> {
    SET_UP
        .iter()
        .flat_map(|arg| match *arg {
            "mill" => vec!["rehearsal".to_owned()],
            "--free-play" => vec![
                "--rehearsal".to_owned(),
                situation.to_str().unwrap().to_owned(),
            ],
            arg => vec![arg.to_owned()],
        })
        .collect()
}

#[test]
fn a_prepared_rehearsal_is_set_up_and_started_and_one_changed_since_it_was_prepared_starts_nothing()
{
    let _place = Place::taken();
    let machine = Machine::new();
    let situation = packs_the_sample(&machine.path("private"));
    let archive = situation.with_file_name("party.zip");
    prepares(&machine, &situation);
    let set_up = sets_up(&situation);
    let set_up: Vec<&str> = set_up.iter().map(String::as_str).collect();

    // The situation changed since it was prepared.
    let kept = std::fs::read(&situation).unwrap();
    let mut changed = kept.clone();
    changed.extend_from_slice(b"\n");
    std::fs::write(&situation, &changed).unwrap();
    refused(
        &machine,
        || machine.starts(&set_up),
        "the situation",
        "this rehearsal was prepared from",
        "Prepare it again: campaign-table --prepare-rehearsal",
    );
    std::fs::write(&situation, &kept).unwrap();
    // The archive changed since it was prepared.
    let kept = std::fs::read(&archive).unwrap();
    let mut changed = kept.clone();
    changed.extend_from_slice(b"\0");
    std::fs::write(&archive, &changed).unwrap();
    refused(
        &machine,
        || machine.starts(&set_up),
        "the archive",
        "this rehearsal was prepared from",
        "Prepare it again: campaign-table --prepare-rehearsal",
    );
    std::fs::write(&archive, &kept).unwrap();

    // As prepared, it is set up and started like any table, and plays at the window.
    let mut sitting = machine.starts(&set_up);
    sitting.sees("The table rehearsal is open: The Salt Barge at Kessel Lock");
    sitting.sees("The window opens for Ilse Varrow");
    let window = Window::opened(&machine);
    sitting
        .shows_all(&NAMES.map(|name| format!("{name}'s inspection after its first call passed.")));
    for seat in ["gm", "garrow", "maren"] {
        machine.plays(seat, "get_context", json!({}));
    }
    machine.plays(
        "gm",
        "open_beat",
        opening(1, &[narration("The lock-keeper's lamp is out.")]),
    );
    let shown = window.until("the GM's narration", |response| {
        response["observation"]
            .to_string()
            .contains("The lock-keeper's lamp is out.")
    });
    assert_eq!(acts_of(&shown), ["leave-for-now", "end-scene"]);
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.ends();
    machine.clients_ended(&|| sitting.everything());
}

#[test]
fn with_the_one_command_what_a_character_senses_reaches_the_gm_s_seat_alone_and_it_passes_its_inspection()
 {
    let _place = Place::taken();
    let machine = Machine::new();
    let situation = packs_the_sample(&machine.path("private"));
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(&situation).unwrap()).unwrap();
    let senses = written["pcs"][2]["senses"].as_str().expect("Maren has one");
    prepares(&machine, &situation);
    let set_up = sets_up(&situation);
    let set_up: Vec<&str> = set_up.iter().map(String::as_str).collect();

    let mut sitting = machine.starts(&set_up);
    sitting.sees("The window opens for Ilse Varrow");
    let window = Window::opened(&machine);
    let context = machine.plays("gm", "get_context", json!({}));
    for seat in ["garrow", "maren"] {
        machine.plays(seat, "get_context", json!({}));
    }
    sitting
        .shows_all(&NAMES.map(|name| format!("{name}'s inspection after its first call passed.")));
    machine.plays(
        "gm",
        "open_beat",
        opening(1, &[narration("The lock-keeper's lamp is out.")]),
    );
    let shown = window.until("the GM's narration", |response| {
        response["observation"]
            .to_string()
            .contains("The lock-keeper's lamp is out.")
    });
    let players = ["garrow", "maren"].map(|seat| {
        machine.plays(seat, "get_context", json!({}));
        (seat, machine.record(seat))
    });
    let gm = machine.record("gm");
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.ends();

    assert!(context.contains(senses), "{context}");
    assert!(gm.contains(senses), "The search finds it in a record");
    let seen = [
        ("the window", shown.to_string()),
        ("the terminal", sitting.everything()),
    ];
    for (whose, told) in players.into_iter().chain(seen) {
        assert!(!told.is_empty(), "Nothing was seen of {whose}");
        assert!(!told.contains(senses), "It reached {whose}:\n{told}");
        assert!(!told.contains("beyond the ordinary"), "{whose}:\n{told}");
    }
    machine.clients_ended(&|| sitting.everything());
}

/// The public scene of free play, set up with the owner as Ilse, stand-ins for Claude Code
/// at the GM's and Garrow's seats, and one for Codex at Maren's.
const MIXED: [&str; 13] = [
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
    "maren=codex",
    "--store",
    "",
];

/// A PC's open work while the beat waits for its say, as its context states it.
const SAY_OWED: &str = "Your say in beat 1";

/// Wait for each of `seats` to have its context, then the GM opens the first beat: the
/// PCs among them each owe their say.
fn opens_the_beat(machine: &Machine, seats: &[&str]) {
    for seat in seats {
        machine.plays(seat, "get_context", json!({}));
    }
    machine.plays("gm", "open_beat", opening(1, &[narration(MILL)]));
}

/// The lines `session`'s stand-in logged with `label`, without it.
fn logged<'a>(session: &'a str, label: &str) -> Vec<&'a str> {
    session
        .lines()
        .filter_map(|line| line.strip_prefix(label))
        .collect()
}

#[test]
fn each_seat_goes_on_with_its_own_session_and_one_its_launcher_refuses_starts_afresh_once_knowing_its_open_work()
 {
    let _place = Place::taken();
    let machine = Machine::new();
    let mut sitting = machine.starts(&MIXED);
    sitting.shows_all(&[
        "Starting The GM's Claude Code session.".to_owned(),
        "Starting Garrow Teague's Claude Code session.".to_owned(),
        "Starting Maren Esk's Codex session.".to_owned(),
    ]);
    sitting
        .shows_all(&NAMES.map(|name| format!("{name}'s inspection after its first call passed.")));
    let window = Window::opened(&machine);
    opens_the_beat(&machine, &["gm", "garrow", "maren"]);
    for seat in ["garrow", "maren"] {
        let owed = machine.plays(seat, "get_context", json!({}));
        assert!(owed.contains(SAY_OWED), "{seat}: {owed}");
    }
    // A fresh Codex took its opening at launch, and nothing was typed into it.
    let maren = machine.sessions("maren");
    assert_eq!(maren.len(), 1, "{maren:#?}");
    assert_eq!(logged(&maren[0], "opening "), [OPENING], "{}", maren[0]);
    assert!(logged(&maren[0], "typed ").is_empty(), "{}", maren[0]);
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.sees("Everything is saved and closed");
    sitting.ends();
    machine.nothing_runs(&sitting);

    // Another table is set up and played since, so mill is no longer the last one opened.
    machine.starts_afresh();
    let yard = machine.data().join("yard.sqlite");
    let mut other = machine.starts(&[
        "--set-up",
        "yard",
        "--free-play",
        "--play",
        "garrow",
        "--hand-over",
        "gm=claude",
        "--hand-over",
        "ilse=claude",
        "--hand-over",
        "maren=claude",
        "--store",
        yard.to_str().unwrap(),
    ]);
    other.sees("The table yard is open");
    other.sees("The window opens for Garrow Teague");
    other.shows_all(
        &["The GM", "Ilse Varrow", "Maren Esk"]
            .map(|name| format!("{name}'s inspection after its first call passed.")),
    );
    let window = Window::opened_at(&machine, "yard");
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    other.sees("Everything is saved and closed");
    other.ends();
    machine.nothing_runs(&other);

    // The owner opens mill by its name. Garrow's launcher refuses to continue his session.
    machine.part("garrow", "refuses");
    machine.starts_afresh();
    let mut sitting = machine.starts(&["mill"]);
    sitting.sees("The table mill is open");
    sitting.sees("The window opens for Ilse Varrow");
    sitting.shows_all(&[
        "Continuing The GM's Claude Code session.".to_owned(),
        "Continuing Garrow Teague's Claude Code session.".to_owned(),
        "Continuing Maren Esk's Codex session.".to_owned(),
    ]);
    let mut arrived = vec![
        "Garrow Teague's session could not be continued: its client ended before it called \
         the table."
            .to_owned(),
    ];
    arrived.extend(NAMES.map(|name| format!("{name}'s inspection after its first call passed.")));
    sitting.shows_all(&arrived);
    let window = Window::opened(&machine);
    // Each seat plays on from where the table stands: the GM's open beat, and the PCs'
    // owed says, the fresh session's among them.
    let gm = machine.plays("gm", "get_context", json!({}));
    assert!(gm.contains(MILL), "{gm}");
    for seat in ["garrow", "maren"] {
        let owed = machine.plays(seat, "get_context", json!({}));
        assert!(owed.contains(SAY_OWED), "{seat}: {owed}");
    }
    window.until("the open beat", |response| {
        response["observation"].to_string().contains(MILL)
    });
    // Nothing retries by itself.
    std::thread::sleep(Duration::from_secs(2));

    // The GM's Claude Code session was continued, and asked to return.
    let gm = machine.sessions("gm");
    assert_eq!(gm.len(), 1, "{gm:#?}");
    assert!(
        logged(&gm[0], "args ")[0]
            .split_whitespace()
            .any(|arg| arg == "--continue"),
        "{}",
        gm[0]
    );
    assert_eq!(logged(&gm[0], "typed "), [RESUMING], "{}", gm[0]);
    // Garrow's launcher refused to continue his: he got exactly one fresh session, asked
    // to take his seat.
    let garrow = machine.sessions("garrow");
    assert_eq!(garrow.len(), 2, "{garrow:#?}");
    assert!(
        logged(&garrow[0], "args ")[0].contains("--continue")
            && garrow[0].contains("\nrefused\n")
            && logged(&garrow[0], "typed ").is_empty(),
        "{}",
        garrow[0]
    );
    assert!(
        !logged(&garrow[1], "args ")[0].contains("--continue"),
        "{}",
        garrow[1]
    );
    assert_eq!(logged(&garrow[1], "typed "), [OPENING], "{}", garrow[1]);
    // Maren's Codex session was continued, and asked to return.
    let maren = machine.sessions("maren");
    assert_eq!(maren.len(), 1, "{maren:#?}");
    assert!(
        logged(&maren[0], "args ")[0].starts_with("resume --last "),
        "{}",
        maren[0]
    );
    assert_eq!(logged(&maren[0], "typed "), [RESUMING], "{}", maren[0]);
    let shown = sitting.everything();
    assert_eq!(
        shown.matches("could not be continued").count(),
        1,
        "{shown}"
    );

    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.sees("Everything is saved and closed");
    sitting.ends();
    machine.nothing_runs(&sitting);
    assert!(!machine.tmux_serves(), "A tmux server still runs");
}

/// The public scene of free play, set up with the owner as Ilse, stand-ins for Claude Code
/// at the GM's and Maren's seats, and one for Codex at Garrow's.
const CODEX_AT_GARROW: [&str; 13] = [
    "--set-up",
    "mill",
    "--free-play",
    "--play",
    "ilse",
    "--hand-over",
    "gm=claude",
    "--hand-over",
    "garrow=codex",
    "--hand-over",
    "maren=claude",
    "--store",
    "",
];

#[test]
fn after_the_command_is_killed_the_next_start_ends_what_it_left_and_opens_each_seat_for_its_present_controller()
 {
    let _place = Place::taken();
    let mut machine = Machine::new();
    let mut sitting = machine.starts(&CODEX_AT_GARROW);
    sitting
        .shows_all(&NAMES.map(|name| format!("{name}'s inspection after its first call passed.")));
    Window::opened(&machine);
    opens_the_beat(&machine, &["gm", "garrow", "maren"]);
    // Another table's clients, and a tmux server of the owner's own.
    let mill = Machine::server_of(&machine.store());
    let another = Machine::server_of(&machine.data().join("another.sqlite"));
    assert!(
        machine.tmux(&mill, &["has-session"]),
        "mill's clients run on {mill}"
    );
    assert!(machine.tmux(
        &another,
        &[
            "new-session",
            "-d",
            "-s",
            "seats",
            "-n",
            "gm",
            "sleep",
            "600"
        ]
    ));
    assert!(machine.tmux("owner", &["new-session", "-d", "sleep", "600"]));

    // The command is killed outright: its window goes with it, and its clients run on.
    let left = machine.clients();
    assert_eq!(
        left.len(),
        6,
        "Three clients and their tool servers: {left:?}"
    );
    let window = machine.window().expect("The window runs");
    sitting.child.kill().unwrap();
    sitting.child.wait().unwrap();
    let started = Instant::now();
    while !ended(window) && started.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(ended(window), "The window outlived its command");
    std::thread::sleep(Duration::from_secs(1));
    let gone: Vec<String> = left
        .iter()
        .copied()
        .filter(|pid| ended(*pid))
        .map(described)
        .collect();
    assert!(gone.is_empty(), "A client ended with its command: {gone:?}");

    // Since, the owner handed Maren's seat to Codex at the table's console.
    let store = machine.store();
    let handed = Command::new(support::program("campaign-table"))
        .args([
            "--free-play",
            "--seat",
            "ilse",
            "--hand-over",
            "maren=codex",
            "--store",
        ])
        .arg(&store)
        .env_clear()
        .envs(machine.env())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        handed.status.success(),
        "{}{}",
        String::from_utf8_lossy(&handed.stdout),
        String::from_utf8_lossy(&handed.stderr)
    );

    // The GM's client ends however it starts, Garrow's refuses to continue, and Maren's
    // new client stays silent.
    machine.part("gm", "ends");
    machine.part("garrow", "refuses");
    machine.part("maren", "silent");
    machine.starts_afresh();
    machine.patience = Some(15);
    let mut sitting = machine.starts(&[]);
    sitting.sees("they are closed now");
    let started = Instant::now();
    while left.iter().any(|pid| !ended(*pid)) && started.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let running: Vec<String> = left
        .iter()
        .copied()
        .filter(|pid| !ended(*pid))
        .map(described)
        .collect();
    assert!(
        running.is_empty(),
        "What the killed sitting left runs on: {running:?}"
    );
    assert!(
        machine.tmux(&another, &["has-session"]),
        "Another table's clients were ended"
    );
    assert!(
        machine.tmux("owner", &["has-session"]),
        "The owner's own tmux server was ended"
    );
    sitting.shows_all(&[
        "Continuing The GM's Claude Code session.".to_owned(),
        "Continuing Garrow Teague's Codex session.".to_owned(),
        "Starting Maren Esk's Codex session.".to_owned(),
    ]);
    sitting.shows_all(&[
        "The GM's session could not be continued".to_owned(),
        "Garrow Teague's session could not be continued".to_owned(),
        "Garrow Teague's inspection after its first call passed.".to_owned(),
        "Maren Esk's inspection after its first call passed.".to_owned(),
    ]);
    let window = Window::opened(&machine);
    // Garrow's one fresh session knows his open work.
    let owed = machine.plays("garrow", "get_context", json!({}));
    assert!(owed.contains(SAY_OWED), "{owed}");
    let silent = sitting.sees("has not called the table");
    assert!(
        silent.ends_with("Maren Esk's client is open but has not called the table"),
        "{silent}"
    );
    let told = sitting.sees("Ctrl-b d");
    assert!(
        told.contains(&format!("tmux -L {mill} attach")),
        "The terminal says how to look at Maren's session:\n{told}"
    );
    let started = Instant::now();
    while !sitting
        .everything()
        .contains("The GM's client ended before it called the table")
    {
        assert!(
            started.elapsed() < PATIENCE,
            "The terminal never said that the GM's fresh session ended:\n{}",
            sitting.everything()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    // Nothing retries by itself.
    std::thread::sleep(Duration::from_secs(2));

    // The GM's session could not be continued, and its one fresh session ended too.
    let gm = machine.sessions("gm");
    assert_eq!(gm.len(), 2, "{gm:#?}");
    assert!(
        logged(&gm[0], "args ")[0].contains("--continue"),
        "{}",
        gm[0]
    );
    assert!(
        !logged(&gm[1], "args ")[0].contains("--continue"),
        "{}",
        gm[1]
    );
    // Garrow's Codex could not continue: its one fresh session took its opening at launch.
    let garrow = machine.sessions("garrow");
    assert_eq!(garrow.len(), 2, "{garrow:#?}");
    assert!(
        logged(&garrow[0], "args ")[0].starts_with("resume --last ")
            && garrow[0].contains("\nrefused\n"),
        "{}",
        garrow[0]
    );
    assert!(
        !logged(&garrow[1], "args ")[0].starts_with("resume"),
        "{}",
        garrow[1]
    );
    assert_eq!(logged(&garrow[1], "opening "), [OPENING], "{}", garrow[1]);
    // Maren's seat was opened for her present controller, Codex, under its own epoch, and
    // her silent client was not replaced: it runs on.
    assert!(
        machine.sessions("maren").is_empty(),
        "Maren's old controller was started"
    );
    let maren = machine.sessions("maren-2");
    assert_eq!(maren.len(), 1, "{maren:#?}");
    assert_eq!(logged(&maren[0], "client "), ["codex"], "{}", maren[0]);
    assert_eq!(logged(&maren[0], "opening "), [OPENING], "{}", maren[0]);
    let pid: u32 = logged(&maren[0], "pid ")[0].parse().unwrap();
    assert!(!ended(pid), "Maren's silent client was ended");

    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.sees("Everything is saved and closed");
    sitting.ends();
    machine.nothing_runs(&sitting);
    assert!(
        !machine.tmux(&mill, &["has-session"]),
        "mill's tmux server still runs"
    );
    assert!(machine.tmux(&another, &["has-session"]));
    assert!(machine.tmux("owner", &["has-session"]));
}

/// Whether the sitting panel of a window's response names any seat.
fn names_a_seat(response: &Value) -> bool {
    panel_texts(response)
        .iter()
        .any(|text| NAMES.iter().any(|name| text.contains(name)))
}

/// Pictures of the window, `name`, in both themes, the light theme's last, each once `poised`
/// has put the pointer or the focus where the picture has it: the window's response and the
/// picture's file, in each theme.
fn in_both_themes(
    machine: &Machine,
    window: &Window,
    name: &str,
    poised: impl Fn(&Window) -> Value,
) -> [(&'static str, Value, PathBuf); 2] {
    let pictures = pictures(machine);
    ["dark", "light"].map(|theme| {
        let pressed = window.presses(&format!("theme-{theme}"));
        assert_eq!(pressed["status"], "activated", "{pressed:#}");
        let settled = poised(window);
        assert_eq!(settled["observation"]["theme"], theme);
        let [width, height] = [0, 1].map(|side| settled["table"]["viewport"][side].as_f64());
        let size = format!("{}x{}", width.unwrap(), height.unwrap());
        let path = pictures.join(format!("{name}-{theme}-{size}.png"));
        let captured = window.ask(&json!({"op": "capture", "path": path}));
        assert_eq!(captured["status"], "captured", "{captured:#}");
        (theme, settled, path)
    })
}

#[test]
fn each_seat_is_named_while_it_arrives_and_one_whose_client_ended_or_stopped_waiting_comes_back_with_one_press_to_its_open_work()
 {
    let _place = Place::taken();
    let machine = Machine::at("3072x1728");
    // Every stand-in is held before it reaches its tool server: every seat is arriving.
    machine.holds(true);
    let mut sitting = machine.starts(&SET_UP);
    sitting.sees("The window opens for Ilse Varrow");
    let window = Window::opened(&machine);
    let arriving = window.until("every seat arriving", |response| {
        NAMES.iter().all(|name| {
            response["observation"]["rail"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|card| card["name"] == *name && card["status"] == "taking their seat")
        })
    });
    for name in NAMES {
        assert!(
            panel_texts(&arriving).contains(&format!("{name} is taking their seat")),
            "{:#}",
            arriving["table"]["sitting"]
        );
    }
    in_both_themes(&machine, &window, "a-seat-arriving", |window| {
        window.settled()
    });

    // Each seat is named until its own first call.
    machine.holds(false);
    sitting
        .shows_all(&NAMES.map(|name| format!("{name}'s inspection after its first call passed.")));
    for seat in ["gm", "maren"] {
        machine.plays(seat, "get_context", json!({}));
    }
    // The panel still names Garrow, so it shows: one that names neither the GM nor Maren
    // was drawn after both had called.
    let two_seated = window.until("the GM and Maren at the table", |response| {
        let texts = panel_texts(response);
        texts.contains(&"Garrow Teague is taking their seat".to_owned())
            && !texts
                .iter()
                .any(|text| text.starts_with("The GM ") || text.starts_with("Maren Esk "))
    });
    assert!(
        panel_texts(&two_seated).contains(&"Garrow Teague is taking their seat".to_owned()),
        "{:#}",
        two_seated["table"]["sitting"]
    );
    machine.plays("garrow", "get_context", json!({}));
    let everyone = window.until("a panel that names no seat", |response| {
        !names_a_seat(response)
    });
    assert!(
        !names_a_seat(&everyone),
        "{:#}",
        everyone["table"]["sitting"]
    );
    assert!(act_of(&everyone, "bring-back").is_none());

    // The GM opens beat 1, and Garrow's client ends with his say owed: the owner alone is
    // told, and his seat shows as empty.
    machine.plays("gm", "open_beat", opening(1, &[narration(MILL)]));
    machine.drops("garrow");
    sitting.sees("Only you see this: Garrow Teague's client has ended.");
    let empty = window.until("Garrow's seat empty", |response| {
        response["observation"]
            .to_string()
            .contains("seat is empty")
    });
    assert_eq!(rail_status(&empty, "Garrow Teague"), "seat is empty");
    assert!(
        panel_texts(&empty).contains(&"Garrow Teague\u{2019}s seat is empty".to_owned()),
        "{:#}",
        empty["table"]["sitting"]
    );
    assert_eq!(
        act_of(&empty, "bring-back").map(|act| act["brings"].clone()),
        Some(json!("Garrow Teague"))
    );
    in_both_themes(&machine, &window, "a-seat-missing", |window| {
        window.settled()
    });

    // One press: he is on his way back, held before his tool server, and the control takes
    // no second press.
    machine.holds_seat("garrow", true);
    let pressed = window.presses("bring-back");
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    sitting.sees("Bringing Garrow Teague back: continuing its session.");
    let on_its_way = window.until("Garrow on his way back", |response| {
        response["observation"]
            .to_string()
            .contains("on their way back")
    });
    assert!(
        panel_texts(&on_its_way).contains(&"Garrow Teague is on their way back".to_owned()),
        "{:#}",
        on_its_way["table"]["sitting"]
    );
    assert!(act_of(&on_its_way, "bring-back").is_none());
    assert_ne!(window.presses("bring-back")["status"], "activated");
    in_both_themes(&machine, &window, "a-seat-on-its-way-back", |window| {
        window.settled()
    });
    machine.holds_seat("garrow", false);
    let garrow = machine.plays("garrow", "get_context", json!({}));
    sitting.sees("Garrow Teague is back at the table.");
    let back = window.until("Garrow back at the table", |response| {
        !names_a_seat(response)
    });
    assert_eq!(rail_status(&back, "Garrow Teague"), "say owed");

    // Maren has had her say, and her session stops waiting: one press types the returning
    // line into her client again. While she is away the others have their says, and the GM
    // asks her about her attempt, which her seat then owes an answer.
    machine.plays(
        "maren",
        "say",
        json!({"beat": 1, "attempt": "Climbs to the loft."}),
    );
    machine.stops_waiting("maren");
    sitting.sees("Only you see this: Maren Esk's session stopped waiting.");
    window.until("Maren's seat empty", |response| {
        response["observation"]
            .to_string()
            .contains("seat is empty")
    });
    machine.plays("garrow", "say", json!({"beat": 1, "pass": true}));
    window.until("Garrow's say had", |response| {
        rail_status(response, "Garrow Teague") == "has had their say"
    });
    window.passes();
    machine.plays(
        "gm",
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Maren Esk", "words": "By the ladder, or by the chain?"}),
    );
    let pressed = window.presses("bring-back");
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    sitting.sees("Bringing Maren Esk back: its client is still open");
    let started = Instant::now();
    while !machine.log("maren").contains("stopped waiting\ntyped ") {
        assert!(started.elapsed() < PATIENCE, "{}", machine.log("maren"));
        std::thread::sleep(Duration::from_millis(50));
    }
    let maren = machine.plays("maren", "get_context", json!({}));
    sitting.sees("Maren Esk is back at the table.");
    let back = window.until("Maren back at the table", |response| {
        !names_a_seat(response)
    });
    let left = window.presses("leave-for-now");
    assert_eq!(left["status"], "exited", "{left:#}");
    sitting.sees("Everything is saved and closed");
    sitting.ends();

    // Garrow went on with his own session under the same controller and epoch, and his
    // say is still owed; Maren's one session took the returning line twice.
    let sessions = machine.sessions("garrow");
    assert_eq!(sessions.len(), 2, "{sessions:#?}");
    assert!(sessions[1].contains("--continue"), "{}", sessions[1]);
    assert!(
        sessions[1].contains("typed Return to the table: call get_context."),
        "{}",
        sessions[1]
    );
    assert!(
        machine.log("garrow-2").is_empty(),
        "No new controller epoch"
    );
    assert!(garrow.contains("Your say in beat 1"), "{garrow}");
    let sessions = machine.sessions("maren");
    assert_eq!(sessions.len(), 1, "{sessions:#?}");
    assert_eq!(
        sessions[0]
            .matches("typed Return to the table: call get_context.")
            .count(),
        1,
        "{}",
        sessions[0]
    );
    assert!(machine.log("maren-2").is_empty(), "No new controller epoch");
    assert!(
        maren.contains("Needs your response: Answer the GM about your attempt in beat 1"),
        "{maren}"
    );
    assert!(!names_a_seat(&back), "{:#}", back["table"]["sitting"]);
    assert!(!machine.tmux_serves(), "The table's tmux server still runs");
}

/// Garrow's client ends while he is down by the race and Ilse is in the yard: the sitting panel
/// names his seat and brings it back, and his card says "elsewhere" throughout, as before.
#[test]
fn a_seat_dropped_while_its_character_is_elsewhere_is_named_and_brought_back_by_the_panel_alone() {
    let _place = Place::taken();
    let machine = Machine::at("3072x1728");
    let mut sitting = machine.starts(&SET_UP);
    seated(&machine, &mut sitting);
    let window = Window::opened(&machine);
    window.until("everyone at the table", |response| !names_a_seat(response));
    let parts = [
        goes(&["Ilse", "Maren"], "In the yard"),
        goes(&["Garrow"], "Down by the race"),
        narration(MILL),
        told_in("Down by the race", narration("A lamp is coming.")),
    ];
    machine.plays("gm", "open_beat", opening(1, &parts));
    let garrow = |response: &Value| rail_status(response, "Garrow Teague");
    let apart = window.until("Garrow elsewhere", |response| {
        garrow(response) == "elsewhere"
    });
    let rail = &apart["observation"]["rail"];

    machine.drops("garrow");
    sitting.sees("Only you see this: Garrow Teague's client has ended.");
    let named = |title: &str| {
        let title = title.to_owned();
        window.until(&title, |response| panel_texts(response).contains(&title))
    };
    let empty = named("Garrow Teague\u{2019}s seat is empty");
    assert_eq!(&empty["observation"]["rail"], rail);
    assert_eq!(
        act_of(&empty, "bring-back").map(|act| act["brings"].clone()),
        Some(json!("Garrow Teague"))
    );
    in_both_themes(&machine, &window, "a-dropped-seat-elsewhere", |window| {
        window.settled()
    });

    // Folded at larger text, the panel's button in the rail is marked.
    let mut larger = 0;
    let folded = loop {
        let response = window.settled();
        if response["table"]["sitting"]["folded"] == true {
            break response;
        }
        assert!(larger < 5, "The panels never folded: {response:#}");
        assert_eq!(window.presses("text-larger")["status"], "activated");
        larger += 1;
    };
    assert_eq!(
        act_of(&folded, "sitting").map(|act| act["marked"].clone()),
        Some(json!(true)),
        "{:#}",
        folded["table"]["sitting"]
    );
    for _ in 0..larger {
        assert_eq!(window.presses("text-smaller")["status"], "activated");
    }

    machine.holds_seat("garrow", true);
    let pressed = window.presses("bring-back");
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    sitting.sees("Bringing Garrow Teague back: continuing its session.");
    let returning = named("Garrow Teague is on their way back");
    assert_eq!(&returning["observation"]["rail"], rail);
    machine.holds_seat("garrow", false);
    machine.plays("garrow", "get_context", json!({}));
    sitting.sees("Garrow Teague is back at the table.");
    let back = window.until("a panel that names no seat", |response| {
        !names_a_seat(response)
    });
    assert_eq!(&back["observation"]["rail"], rail);
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    all_closed(&machine, &mut sitting);
}

/// Every answer the GM's and Garrow's sessions have in the first beat of a sitting, in order:
/// each context, wait answer, other answer and refusal, whole. Maren sits at the table
/// throughout, or, with `comes_and_goes`, she arrives after both, and twice her client ends
/// and the owner brings her back. Both sittings make the same calls. In each state of her
/// seat (arriving, at the table, missing, on its way back, back) the GM reads its context and
/// is refused, while Garrow's wait for the answer to his question is held; then Garrow does
/// so while the GM's wait is held.
fn observed_beside_maren(comes_and_goes: bool) -> [Vec<Value>; 2] {
    let machine = Machine::new();
    machine.holds_seat("maren", comes_and_goes);
    let mut sitting = machine.starts(&SET_UP);
    let window = Window::opened(&machine);
    let marens = |status: &str| {
        if comes_and_goes {
            window.until(&format!("Maren's seat as {status:?}"), |response| {
                rail_status(response, "Maren Esk") == status
            });
        }
    };
    // Calls `tool` for `seat`, whether or not the table refuses it.
    let calls = |seat: &str, tool: &str, arguments: Value| {
        let before = machine.answers(seat).len();
        machine.directs(seat, tool, arguments);
        machine.answered(seat, tool, before)
    };
    // `seat` waits, and the table holds its wait: how many answers it had before.
    let waits = |seat: &str| {
        let before = machine.answers(seat).len();
        machine.directs(seat, "wait_for_event", json!({}));
        std::thread::sleep(Duration::from_secs(1));
        before
    };
    // `reader` looks at the table and is refused `tool`, and `waiter` waits on.
    let looks = |reader: &str, tool: &str, arguments: &Value, (waiter, before): (&str, usize)| {
        calls(reader, "get_context", json!({}));
        let refused = calls(reader, tool, arguments.clone());
        assert_eq!(refused["error"], true, "{refused:#}");
        std::thread::sleep(Duration::from_millis(500));
        let since = machine.answers(waiter).split_off(before);
        assert!(since.is_empty(), "{waiter}'s wait was woken: {since:#?}");
    };
    // Maren's client ends and the owner brings her back, with `look` done in each state.
    let goes = |look: &dyn Fn()| {
        if comes_and_goes {
            machine.holds_seat("maren", true);
            machine.drops("maren");
        }
        marens("seat is empty");
        look();
        if comes_and_goes {
            assert_eq!(window.presses("bring-back")["status"], "activated");
        }
        marens("on their way back");
        look();
        machine.holds_seat("maren", false);
        machine.plays("maren", "get_context", json!({}));
        marens("say owed");
        look();
    };

    // Maren is on her way, and Garrow asks the GM a question and waits for the answer.
    marens("taking their seat");
    for seat in ["gm", "garrow"] {
        machine.plays(seat, "get_context", json!({}));
    }
    let opened = opening(1, &[narration(MILL)]);
    machine.plays("gm", "open_beat", opened);
    let question = json!({"beat": 1, "words": "Is anyone watching the yard?"});
    machine.plays("garrow", "ask_gm", question);
    let garrows = ("garrow", waits("garrow"));
    let early = opening(2, &[narration("The rain eases.")]);
    let the_gm_looks = || looks("gm", "open_beat", &early, garrows);
    the_gm_looks();
    machine.holds_seat("maren", false);
    machine.plays("maren", "get_context", json!({}));
    marens("say owed");
    the_gm_looks();
    goes(&the_gm_looks);

    // The answer wakes Garrow. The GM waits, and Garrow looks as Maren goes and returns.
    let answer = json!({"question": 1, "kind": "can_tell", "words": "No one that you see."});
    machine.plays("gm", "answer_question", answer);
    machine.answered("garrow", "wait_for_event", garrows.1);
    let gms = ("gm", waits("gm"));
    let late = json!({"beat": 7, "pass": true});
    let garrow_looks = || looks("garrow", "say", &late, gms);
    garrow_looks();
    goes(&garrow_looks);

    // Everyone has their say, which wakes the GM, and the next beat wakes Garrow.
    let attempt = json!({"beat": 1, "attempt": "Try the barred door."});
    machine.plays("garrow", "say", attempt);
    let garrows = waits("garrow");
    machine.plays("maren", "say", json!({"beat": 1, "pass": true}));
    window.passes();
    machine.answered("gm", "wait_for_event", gms.1);
    let held = outcome(1, "Garrow Teague", &[narration("It holds.")]);
    machine.plays("gm", "narrate_outcome", held);
    machine.plays("gm", "open_beat", early.clone());
    machine.answered("garrow", "wait_for_event", garrows);
    for seat in ["gm", "garrow"] {
        machine.plays(seat, "get_context", json!({}));
    }
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    all_closed(&machine, &mut sitting);
    ["gm", "garrow"].map(|seat| machine.answers(seat))
}

#[test]
fn no_other_seat_is_told_or_woken_while_a_seat_of_a_sitting_is_arriving_missing_or_brought_back() {
    let _place = Place::taken();
    let throughout = observed_beside_maren(false);
    let comes_and_goes = observed_beside_maren(true);
    for (seat, (with, without)) in ["The GM", "Garrow"]
        .into_iter()
        .zip(comes_and_goes.iter().zip(&throughout))
    {
        assert_eq!(with.len(), without.len(), "{seat}: {with:#?}");
        for (with, without) in with.iter().zip(without) {
            assert_eq!(with, without, "{seat} is answered otherwise");
        }
    }
}

#[test]
fn a_seat_that_cannot_be_brought_back_says_so_and_nothing_more_is_started_and_folded_the_panels_button_is_marked_while_a_seat_is_missing()
 {
    let _place = Place::taken();
    let machine = Machine::at("3072x1728");
    let mut sitting = machine.starts(&SET_UP);
    sitting.sees("The window opens for Ilse Varrow");
    let window = Window::opened(&machine);
    sitting
        .shows_all(&NAMES.map(|name| format!("{name}'s inspection after its first call passed.")));
    for seat in ["gm", "garrow", "maren"] {
        machine.plays(seat, "get_context", json!({}));
    }
    window.until("everyone at the table", |response| !names_a_seat(response));

    // At larger text the panels fold: the panel's button in the rail is not marked.
    let mut folded = window.settled();
    let mut larger = 0;
    while folded["table"]["sitting"]["folded"] != true {
        assert!(larger < 5, "The panels never folded: {:#}", folded["table"]);
        assert_eq!(window.presses("text-larger")["status"], "activated");
        larger += 1;
        folded = window.settled();
    }
    if folded["table"]["sitting"]["open"] == true {
        window.presses("sitting");
        folded = window.settled();
    }
    assert_eq!(
        act_of(&folded, "sitting").map(|act| act["marked"].clone()),
        Some(json!(false)),
        "{:#}",
        folded["table"]["sitting"]
    );

    // Garrow's client ends, and every client started for him from now on ends at once.
    machine.part("garrow", "ends");
    machine.drops("garrow");
    sitting.sees("Only you see this: Garrow Teague's client has ended.");
    let marked = window.until("the panel's button marked", |response| {
        act_of(response, "sitting").is_some_and(|act| act["marked"] == true)
    });
    assert_eq!(rail_status(&marked, "Garrow Teague"), "seat is empty");

    // Unfolded again, one press: the continued session ends before it calls, so does the
    // one fresh session the rule gives it, and nothing more is started.
    assert_eq!(window.presses("sitting")["status"], "activated");
    for _ in 0..larger {
        assert_eq!(window.presses("text-smaller")["status"], "activated");
    }
    assert_eq!(window.settled()["table"]["sitting"]["folded"], false);
    let pressed = window.presses("bring-back");
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    sitting.sees("Bringing Garrow Teague back: continuing its session.");
    let said = sitting.sees("Garrow Teague could not be brought back: ");
    let reason = sitting.sees("\n");
    let failed = window.until("Garrow not brought back", |response| {
        response["observation"]
            .to_string()
            .contains("seat is empty")
            && !response["observation"]
                .to_string()
                .contains("on their way back")
    });
    assert!(
        panel_texts(&failed).contains(&"Garrow Teague could not be brought back".to_owned()),
        "{:#}",
        failed["table"]["sitting"]
    );
    in_both_themes(&machine, &window, "a-seat-not-brought-back", |window| {
        window.settled()
    });
    std::thread::sleep(Duration::from_secs(3));
    let sessions = machine.sessions("garrow");
    let left = window.presses("leave-for-now");
    assert_eq!(left["status"], "exited", "{left:#}");
    sitting.sees("Everything is saved and closed");
    sitting.ends();

    assert!(
        reason.contains("--launch"),
        "The terminal says how to see why: {said}{reason}"
    );
    assert_eq!(sessions.len(), 3, "{sessions:#?}");
    assert!(sessions[1].contains("--continue") && sessions[1].contains("ended"));
    assert!(!sessions[2].contains("--continue") && sessions[2].contains("ended"));
    assert!(!machine.tmux_serves(), "The table's tmux server still runs");
}

impl Machine {
    /// The stand-ins that have started, each as its seat and controller epoch.
    fn stand_ins(&self) -> Vec<String> {
        let mut who: Vec<String> = std::fs::read_dir(self.path("logs"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        who.sort();
        who
    }

    /// Wait until every process the stand-ins of `seat` logged has ended: each client and
    /// its tool server.
    fn until_ended(&self, seat: &str) {
        let started = Instant::now();
        let running = || -> Vec<u32> {
            self.log(seat)
                .lines()
                .filter_map(|line| {
                    ["pid ", "bridge "]
                        .iter()
                        .find_map(|label| line.strip_prefix(label))
                })
                .map(|pid| pid.parse().unwrap())
                .filter(|pid| !ended(*pid))
                .collect()
        };
        while !running().is_empty() {
            assert!(
                started.elapsed() < PATIENCE,
                "{seat}'s client still runs: {:?}\nThe terminal showed:\n{}",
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
}

/// Put the table that `sql` keeps, from before places, where `machine` keeps its own, whose
/// seats and their clients stay as the sitting set them up.
fn kept_from_before(machine: &Machine, sql: &str) {
    let before = machine.path("before.sqlite");
    let store = rusqlite::Connection::open(&before).unwrap();
    store.execute_batch(sql).unwrap();
    let own = machine.store();
    store
        .execute_batch(&format!(
            "ATTACH '{}' AS own; DELETE FROM controls;
             INSERT INTO controls SELECT * FROM own.controls; DETACH own;",
            own.display()
        ))
        .unwrap();
    drop(store);
    std::fs::rename(before, own).unwrap();
}

/// A note that such a journal holds: its words, who said them, their kind, their beat, their place
/// in Ilse's history and whom they were private with.
type NotedBefore<'a> = (&'a str, &'a str, &'a str, u64, usize, Option<&'a [&'a str]>);

/// The journal that the window of a table from before places kept beside `machine`'s store, as
/// that window wrote it, with Ilse's `notes`.
fn noted_before(machine: &Machine, notes: &[NotedBefore]) {
    let notes: Vec<Value> = notes
        .iter()
        .map(|(text, speaker, kind, beat, entry, private)| {
            let mut note = json!({"text": text, "kept": {
                "entry": entry, "speaker": speaker, "kind": kind, "beat": beat}});
            if let Some(private) = private {
                note["kept"]["private"] = json!(private);
            }
            note
        })
        .collect();
    let journal = json!({"Ilse Varrow": {"The Night at Sallow Mill": notes}});
    std::fs::write(
        machine.store().with_extension("journal"),
        journal.to_string(),
    )
    .unwrap();
}

/// Each of Ilse's notes in `window` has the label and what it was private with that `labels`
/// say, and a press on its label goes to the entry it was kept from, and one more returns.
fn notes_lead_to_their_moments(window: &Window, labels: &[(&str, Value, usize)]) {
    let notes = window.settled()["observation"]["journal"]["notes"].clone();
    assert_eq!(notes.as_array().unwrap().len(), labels.len(), "{notes:#}");
    for (place, (label, privately, entry)) in labels.iter().enumerate() {
        let note = &notes[place];
        assert_eq!(note["label"], *label, "{note:#}");
        assert_eq!(note["privately"], *privately, "{note:#}");
        assert_eq!(note["signed"], Value::Null, "{note:#}");
        let there = window.activated(&format!("journal:label:{place}"));
        let shown = &there["observation"];
        assert_eq!(shown["visiting"]["entry"], *entry, "{shown:#}");
        // The mark before the unread is no entry of hers.
        let stream = shown["stream"].as_array().unwrap().iter();
        let mut entries = stream.filter(|item| item["mark"].is_null());
        let moment = entries.nth(*entry).unwrap();
        assert_eq!(moment["text"], note["text"], "{moment:#}");
        assert_eq!(window.presses("back")["status"], "activated");
        assert!(window.settled()["observation"]["visiting"].is_null());
    }
}

/// How each entry of `response`'s stream stands: the name in its margin, what is under that and
/// what the outline round it says.
fn standing(response: &Value) -> Vec<Value> {
    let stream = response["observation"]["stream"].as_array().unwrap().iter();
    let entries = stream.filter(|item| !item["stands"].is_null());
    entries
        .map(|item| {
            let stands = &item["stands"];
            assert_eq!(stands["joins"], false, "{item:#}");
            json!([stands["name"], stands["under"], stands["frame"]])
        })
        .collect()
}

/// What the window at `response` shows of the scene, entry by entry: the words of each, or
/// the rule where a beat opens.
fn words_shown(response: &Value) -> Vec<String> {
    let stream = response["observation"]["stream"].as_array().unwrap();
    let entries = stream.iter().filter(|item| item["mark"].is_null());
    entries
        .map(|item| {
            let words = item["rule"].as_str().or(item["text"].as_str());
            words.unwrap_or_default().to_owned()
        })
        .collect()
}

/// A scene that ended before places, and one left in the middle of a beat, as the table's
/// programs of that time wrote them (`table/tests/from_before.rs` says how), each opened with
/// the one command: both read as they did, and the unfinished one goes on.
#[test]
fn a_table_from_before_places_opens_with_the_one_command_as_it_was_and_goes_on() {
    let _place = Place::taken();
    let machine = Machine::new();
    let mut sitting = machine.starts(&SET_UP);
    seated(&machine, &mut sitting);
    let window = Window::opened(&machine);
    window.ask(&json!({"op": "quit"}));
    all_closed(&machine, &mut sitting);

    // The one left in the middle of a beat: nobody is elsewhere, and there is no place.
    kept_from_before(
        &machine,
        include_str!("../../table/tests/from_before/unfinished.sql"),
    );
    let knock = "Knock at the barred door.";
    let asked = "\u{201c}Who opened it?\u{201d}";
    let old_notes: [NotedBefore; 3] = [
        (knock, "Ilse Varrow", "attempt", 1, 5, None),
        (
            "Nobody answers her knock.",
            "The GM",
            "narration",
            1,
            7,
            None,
        ),
        (asked, "Garrow Teague", "question", 2, 10, None),
    ];
    noted_before(&machine, &old_notes);
    machine.starts_afresh();
    let mut sitting = machine.starts(&[]);
    sitting.sees("The table mill is open");
    seated(&machine, &mut sitting);
    let window = Window::opened(&machine);
    let shown = window.until("the scene as it was", |response| {
        response["observation"]["composer"]["form"] == "say"
    });
    let was = [
        "Beat 1",
        MILL,
        "",
        "",
        "We are here to help.",
        "Knock at the barred door.",
        "",
        "Nobody answers her knock.",
        "Beat 2",
        "A shutter bangs open above the wheel.",
        "Who opened it?",
        "Up there!",
        "Free the stuck wheel.",
    ];
    let words = |response: &Value| -> Vec<String> {
        let curly = |words: String| words.replace(['\u{201c}', '\u{201d}'], "");
        words_shown(response).into_iter().map(curly).collect()
    };
    assert_eq!(words(&shown), was);
    assert!(shown["observation"]["place"].is_null(), "{shown:#}");
    let you = "Ilse Varrow \u{b7} you";
    assert_eq!(
        json!(standing(&shown)),
        json!([
            ["The GM", "narrates", null],
            ["Maren Esk", "passes", null],
            ["Garrow Teague", "passes", null],
            [you, "says", null],
            [you, "attempts", null],
            ["The GM", "tells what follows", null],
            ["The GM", "narrates", null],
            ["The GM", "narrates", null],
            ["Garrow Teague", "asks the GM, not a say", null],
            ["Maren Esk", "says", null],
            ["Maren Esk", "attempts", null],
        ])
    );
    let labels = [
        ("Ilse Varrow \u{b7} beat 1", Value::Null, 5),
        ("The GM \u{b7} beat 1", Value::Null, 7),
        ("Garrow Teague \u{b7} beat 2", Value::Null, 10),
    ];
    notes_lead_to_their_moments(&window, &labels);
    in_both_themes(&machine, &window, "a-scene-from-before", |window| {
        window.settled()
    });
    for (name, status) in [
        ("Ilse Varrow", "say owed"),
        ("Garrow Teague", "say owed"),
        ("Maren Esk", "has had their say"),
    ] {
        assert_eq!(rail_status(&shown, name), status, "{name}");
    }
    // It goes on: the beat ends, and the next one says where each character is.
    machine.plays(
        "gm",
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": "Nobody you can see."}),
    );
    machine.plays("garrow", "say", json!({"beat": 2, "pass": true}));
    window.passes();
    let told = told_to(&["Ilse", "Garrow", "Maren"], narration("It turns."));
    machine.plays("gm", "narrate_outcome", outcome(2, "Maren", &[told]));
    let parts = [
        goes(&["Ilse", "Garrow"], "In the yard"),
        goes(&["Maren"], "In the loft"),
        told_in("In the yard", narration("Straw falls.")),
    ];
    machine.plays("gm", "open_beat", opening(3, &parts));
    let opened = window.until("the next beat", |response| {
        response["observation"]["beat"] == 3
    });
    let shown = &opened["observation"];
    assert_eq!(shown["place"], "In the yard", "{shown:#}");
    assert_eq!(rail_status(&opened, "Maren Esk"), "elsewhere");
    assert_eq!(rail_status(&opened, "Garrow Teague"), "say owed");
    // Whom she can tell something is whoever is there.
    let composer = &shown["composer"];
    assert_eq!(composer["hears"], "heard by Garrow Teague and the GM");
    assert_eq!(composer["companions"], json!(["Garrow Teague"]));
    in_both_themes(&machine, &window, "a-companion-elsewhere", |window| {
        window.settled()
    });
    assert_eq!(
        words(&opened)[was.len()..],
        ["", "", "It turns.", "Beat 3", "Straw falls."]
    );
    let rules = shown["stream"].as_array().unwrap().iter();
    let rules = rules.filter(|item| !item["rule"].is_null());
    let places: Vec<&Value> = rules.map(|rule| &rule["place"]).collect();
    assert_eq!(places, [&Value::Null, &Value::Null, &json!("In the yard")]);
    let quiet = |response: &Value| {
        let mut stream = response["observation"]["stream"].as_array().unwrap().iter();
        stream.any(|item| !item["quiet"].is_null())
    };
    assert!(!quiet(&opened), "{shown:#}");
    // The notes stay once the scene goes on in places.
    notes_lead_to_their_moments(&window, &labels);
    window.ask(&json!({"op": "quit"}));
    all_closed(&machine, &mut sitting);

    // The one that had ended opens for reading.
    kept_from_before(
        &machine,
        include_str!("../../table/tests/from_before/ended.sql"),
    );
    let warns = "\u{201c}Mind the men up there!\u{201d}";
    let old_notes: [NotedBefore; 2] = [
        ("The dry side.", "Ilse Varrow", "clarified", 1, 13, None),
        (warns, "Odile Fenn", "speech", 1, 18, None),
    ];
    noted_before(&machine, &old_notes);
    machine.starts_afresh();
    let mut sitting = machine.starts(&[]);
    sitting.sees("The scene has ended: the window opens for you to read it");
    let window = Window::opened(&machine);
    let shown = window.until("the whole scene", |response| {
        response["observation"]["notice"]["title"] == "The scene has ended"
    });
    let kept: Value =
        serde_json::from_str(include_str!("../../table/tests/from_before/ended.json")).unwrap();
    let kept = kept["ilse"].as_array().unwrap();
    let words = words(&shown);
    // A roll stands in its check's tray, so its own words stand nowhere else.
    assert_eq!(words.len(), kept.len());
    for (shown, entry) in words.iter().zip(kept) {
        let told = entry["text"].as_str().unwrap();
        assert!(shown.contains(told), "{told:?} in {shown:?}");
    }
    assert!(shown["observation"]["place"].is_null(), "{shown:#}");
    assert!(!quiet(&shown), "{shown:#}");
    for name in ["Ilse Varrow", "Garrow Teague", "Maren Esk"] {
        assert_eq!(rail_status(&shown, name), "scene ended", "{name}");
    }
    let labels = [
        ("Ilse Varrow \u{b7} beat 1", Value::Null, 13),
        ("Odile Fenn \u{b7} beat 1", Value::Null, 18),
    ];
    notes_lead_to_their_moments(&window, &labels);
    window.ask(&json!({"op": "quit"}));
    all_closed(&machine, &mut sitting);
}

/// The seats' first calls in a sitting of `SET_UP`: each seat's client is up and its
/// inspection passed, and each read its context.
fn seated(machine: &Machine, sitting: &mut Sitting) {
    sitting.shows_all(&NAMES.map(|name| format!("{name}'s client is up.")));
    for seat in ["gm", "garrow", "maren"] {
        machine.plays(seat, "get_context", json!({}));
    }
}

/// The sitting was left and ended by itself: no client, window or `tmux` server of it runs.
fn all_closed(machine: &Machine, sitting: &mut Sitting) {
    sitting.ends();
    machine.nothing_runs(sitting);
    assert!(!machine.tmux_serves(), "The table's tmux server still runs");
}

#[test]
fn handing_a_seat_over_in_a_sitting_closes_its_old_client_and_starts_the_new_one_and_taking_one_back_closes_its_client()
 {
    let _place = Place::taken();
    let machine = Machine::new();
    let mut sitting = machine.starts(&SET_UP);
    seated(&machine, &mut sitting);
    machine.plays("gm", "open_beat", opening(1, &[narration(MILL)]));

    // Claude Code has lost its sign-in, so it is not ready: the hand-over is refused, and
    // Garrow's client plays on.
    machine.signs_in(false);
    sitting.types("/hand-over garrow=claude");
    let refused = sitting.sees("plays on.");
    assert!(refused.contains(": not ready"), "{refused}");
    machine.plays("garrow", "get_context", json!({}));
    assert_eq!(machine.stand_ins(), ["garrow-1", "gm-1", "maren-1"]);
    machine.signs_in(true);

    // Garrow's say is still owed when his seat is handed over to Codex.
    sitting.types("/hand-over garrow=codex");
    let handed = sitting.sees("Garrow Teague's client is up.");
    assert!(
        handed.contains("Garrow Teague's old client has closed.")
            && handed.contains("Starting Garrow Teague's Codex session.")
            && handed.contains("Garrow Teague's inspection after its first call passed."),
        "{handed}"
    );
    // The old client ended, and the new one started without a second command, with its
    // opening.
    machine.until_ended("garrow-1");
    let garrow = machine.sessions("garrow-2");
    assert_eq!(garrow.len(), 1, "{garrow:?}");
    assert_eq!(logged(&garrow[0], "client "), ["codex"], "{}", garrow[0]);
    assert_eq!(logged(&garrow[0], "opening "), [OPENING], "{}", garrow[0]);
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
    let context = machine.plays("garrow-2", "get_context", json!({}));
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

    // Garrow's new client ends, and the window shows his seat empty; taken back, no client
    // plays it, so the window names it no more.
    let window = Window::opened(&machine);
    machine.drops("garrow-2");
    sitting.sees("Only you see this: Garrow Teague's client has ended.");
    let empty = window.until("Garrow's seat empty", |response| {
        response["observation"]
            .to_string()
            .contains("seat is empty")
    });
    assert_eq!(rail_status(&empty, "Garrow Teague"), "seat is empty");
    sitting.types("/take-back garrow");
    sitting.sees("Garrow Teague's seat is yours again");
    let taken = window.until("a panel that names no seat", |response| {
        !names_a_seat(response)
    });
    assert!(act_of(&taken, "bring-back").is_none(), "{taken:#}");

    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.sees("Everything is saved and closed");
    all_closed(&machine, &mut sitting);
}

/// What the owner drafts and notes as Ilse, and drafts as Maren.
const ILSE_DRAFT: &str = "I keep my hood up";
const ILSE_NOTE: &str = "Hobb owes someone";
const MAREN_DRAFT: &str = "I count the sacks";

#[test]
fn changing_character_in_a_sitting_opens_the_window_for_the_new_one_with_its_drafts_and_journal_and_the_next_start_opens_the_same()
 {
    let _place = Place::taken();
    let machine = Machine::new();
    let mut sitting = machine.starts(&SET_UP);
    seated(&machine, &mut sitting);
    machine.plays("gm", "open_beat", opening(1, &[narration(MILL)]));
    let window = Window::opened(&machine);
    window.until("the open beat", |response| {
        response["observation"]["composer"]["form"] == "say"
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
    let window = Window::opened_as(&machine, "mill", 2);
    let maren = window.until("Maren's window", |response| {
        response["observation"]["plays"] == "Maren Esk"
    });
    // The window it replaces has closed.
    assert!(ended(ilse), "Ilse's window still runs");
    assert_eq!(maren["observation"]["composer"]["words"], "");
    assert_eq!(maren["observation"]["journal"]["notes"], json!([]));
    window.types(WORDS, MAREN_DRAFT);
    let maren = machine.window().expect("Maren's window runs");

    // Back to Ilse, with her draft and her journal.
    sitting.types("/sit ilse");
    sitting.sees("The window opens for Ilse Varrow");
    let window = Window::opened_as(&machine, "mill", 3);
    let ilse = window.until("Ilse's window", |response| {
        response["observation"]["plays"] == "Ilse Varrow"
    });
    assert!(ended(maren), "Maren's window still runs");
    assert_eq!(ilse["observation"]["composer"]["words"], ILSE_DRAFT);
    assert_eq!(
        ilse["observation"]["journal"]["notes"][0]["text"],
        ILSE_NOTE
    );

    // And to Maren again, whose draft is hers.
    sitting.types("/sit maren");
    sitting.sees("The window opens for Maren Esk");
    let window = Window::opened_as(&machine, "mill", 4);
    let maren = window.until("Maren's window", |response| {
        response["observation"]["plays"] == "Maren Esk"
    });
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
    sitting.types("/hand-over ilse=codex");
    sitting.sees("Ilse Varrow's client is up.");
    assert_eq!(
        machine.arrangement()["tables"]["mill"]["character"],
        "maren"
    );
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    sitting.sees("Everything is saved and closed");
    all_closed(&machine, &mut sitting);

    // The next start opens the same character and clients.
    machine.starts_afresh();
    let mut sitting = machine.starts(&[]);
    let opened = sitting.sees("The window opens for Maren Esk");
    assert!(!opened.contains("Ilse Varrow's"), "{opened}");
    let started = sitting.shows_all(&[
        "The GM's client is up.".to_owned(),
        "Garrow Teague's client is up.".to_owned(),
        "Ilse Varrow's client is up.".to_owned(),
    ]);
    assert!(
        started.contains("Ilse Varrow's Codex session.") && !started.contains("Maren Esk's"),
        "{started}"
    );
    let window = Window::opened(&machine);
    let maren = window.until("Maren's window", |response| {
        response["observation"]["plays"] == "Maren Esk"
            && response["observation"]["composer"]["words"] == MAREN_DRAFT
    });
    assert_eq!(maren["observation"]["state"], "playing");
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    all_closed(&machine, &mut sitting);
}

#[test]
fn handing_over_the_character_the_owner_plays_tells_the_window_and_closing_it_still_leaves_the_sitting()
 {
    let _place = Place::taken();
    let machine = Machine::new();
    let mut sitting = machine.starts(&SET_UP);
    seated(&machine, &mut sitting);
    let window = Window::opened(&machine);
    // The owner takes Garrow's and Maren's seats back, and plays neither yet.
    for (seat, name) in [("garrow", "Garrow Teague"), ("maren", "Maren Esk")] {
        sitting.types(&format!("/take-back {seat}"));
        sitting.sees(&format!("{name}'s client has closed."));
    }
    sitting.types("/hand-over ilse=claude");
    let handed = sitting.sees("Ilse Varrow's client is up.");
    // The arrangement names a character the owner still holds, the first in the party.
    assert_eq!(
        machine.arrangement()["tables"]["mill"]["character"],
        "garrow",
        "{handed}"
    );
    assert!(
        handed.contains("The next start opens Garrow Teague at the window."),
        "{handed}"
    );
    let told = window.until("that it no longer plays Ilse", |response| {
        response["observation"]["state"] == "not yours"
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
    all_closed(&machine, &mut sitting);

    // The next start opens the character the arrangement names, with Ilse's client and
    // the GM's, and says that nobody plays Maren, whose seat the owner took back.
    machine.starts_afresh();
    let mut sitting = machine.starts(&[]);
    let opened = sitting.sees("maren=claude or =codex hands the seat over.");
    assert!(
        opened.contains("The window opens for Garrow Teague")
            && opened.contains(
                "Nobody plays Maren Esk now: /sit maren plays it at the window, and /hand-over \
             maren=claude or =codex hands the seat over."
            ),
        "{opened}"
    );
    let started = sitting.shows_all(&[
        "The GM's client is up.".to_owned(),
        "Ilse Varrow's client is up.".to_owned(),
    ]);
    assert!(
        !started.contains("Garrow Teague's client") && !started.contains("Maren Esk's client"),
        "{started}"
    );
    let window = Window::opened(&machine);
    let garrow = window.until("Garrow's window", |response| {
        response["observation"]["plays"] == "Garrow Teague"
    });
    assert_eq!(garrow["observation"]["state"], "playing");
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    all_closed(&machine, &mut sitting);

    // With every character handed over, nothing starts, and the terminal says what to do.
    let store = machine.store();
    {
        let mut table =
            campaign_table::Table::open_scene(&store, &FREE_PLAY, campaign_table::Clock::system())
                .unwrap();
        for seat in ["garrow", "maren"] {
            table.hand_over_to(seat, Some(Client::Codex)).unwrap();
        }
    }
    machine.starts_afresh();
    let before = machine.kept();
    let shown = machine.starts(&[]).fails();
    assert!(
        shown.contains("no other character is yours to play at the window")
            && shown.contains("\n  campaign --take-back garrow\n  campaign\n"),
        "{shown}"
    );
    machine.started_nothing(&shown);
    assert_eq!(machine.kept(), before, "{shown}");
}

#[test]
fn an_owner_who_handed_every_character_over_in_a_sitting_takes_one_back_by_the_command_the_refusal_names_and_the_bare_command_opens_it()
 {
    let _place = Place::taken();
    let machine = Machine::new();
    let mut sitting = machine.starts(&SET_UP);
    seated(&machine, &mut sitting);
    let window = Window::opened(&machine);
    // While the sitting runs, the command takes no seat back, named table or not: the
    // sitting's terminal does. Maren stays handed over, as the refusal below shows.
    for args in [
        &["mill", "--take-back", "maren"][..],
        &["--take-back", "maren"],
    ] {
        let refused = machine.starts(args).fails();
        assert!(
            refused.contains(
                "The table mill is open: take the seat back at its terminal, /take-back maren."
            ),
            "{refused}"
        );
    }
    machine.plays("maren", "get_context", json!({}));
    // Ilse, the one character the owner holds, is handed over, and the owner leaves.
    sitting.types("/hand-over ilse=codex");
    let handed = sitting.sees("Ilse Varrow's client is up.");
    assert!(!handed.contains("The next start opens"), "{handed}");
    window.until("that it no longer plays Ilse", |response| {
        response["observation"]["state"] == "not yours"
    });
    assert_eq!(window.presses("close-window")["status"], "exited");
    sitting.sees("Everything is saved and closed");
    all_closed(&machine, &mut sitting);

    // Starting again is refused, and the refusal names the command that takes a seat back,
    // then the one that starts the table.
    machine.starts_afresh();
    let shown = machine.starts(&[]).fails();
    machine.started_nothing(&shown);
    let lines: Vec<&str> = shown.lines().map(str::trim).collect();
    let at = lines
        .iter()
        .position(|line| line.starts_with("campaign --take-back "))
        .unwrap_or_else(|| panic!("The refusal names no command that takes a seat back:\n{shown}"));
    assert_eq!(lines[at], "campaign --take-back ilse", "{shown}");
    assert_eq!(lines.get(at + 1), Some(&"campaign"), "{shown}");

    // That command takes Ilse's seat back and starts nothing.
    let args: Vec<&str> = lines[at].split_whitespace().skip(1).collect();
    let taken = machine.starts(&args).ends();
    assert!(
        taken.contains("Ilse Varrow's seat is yours again")
            && taken.contains("The next start opens Ilse Varrow at the window."),
        "{taken}"
    );
    machine.started_nothing(&taken);

    // The bare command opens the sitting at the window with Ilse, and starts every other
    // seat's client but hers.
    let mut sitting = machine.starts(&[]);
    sitting.sees("The window opens for Ilse Varrow");
    let started = sitting.shows_all(&[
        "The GM's client is up.".to_owned(),
        "Garrow Teague's client is up.".to_owned(),
        "Maren Esk's client is up.".to_owned(),
    ]);
    assert!(!started.contains("Ilse Varrow's client"), "{started}");
    let window = Window::opened(&machine);
    let ilse = window.until("Ilse's window", |response| {
        response["observation"]["plays"] == "Ilse Varrow"
    });
    assert_eq!(ilse["observation"]["state"], "playing");
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    all_closed(&machine, &mut sitting);
}

/// What a study of direction F gives the journal, the conversation and the sitting panel of
/// its window, each as its left edge and its width, in the study's own pixels. Read from
/// the studies' build source, `board_merge` and `f_state` in
/// `art/rounds/02-journal/build/journal.py`, and not from the window's code.
struct Study {
    window: [f64; 2],
    journal: [f64; 2],
    conversation: [f64; 2],
    panel: [f64; 2],
}

/// The studies at the size of the owner's display.
const STUDY: Study = Study {
    window: [3072.0, 1728.0],
    journal: [64.0, 718.0],
    conversation: [846.0, 1380.0],
    panel: [2290.0, 718.0],
};

/// The study of the smallest window, 1280×720, drawn at the boards' scale.
const SMALLEST_STUDY: Study = Study {
    window: [2454.0, 1380.0],
    journal: [20.0, 497.0],
    conversation: [537.0, 1380.0],
    panel: [1937.0, 497.0],
};

impl Study {
    /// The window `response` lays out gives the journal, the conversation and the panel the
    /// shares of it that the study does, within two of its pixels.
    fn is_matched_by(&self, response: &Value) {
        let table = &response["table"];
        let number = |at: &Value| at.as_f64().unwrap_or_else(|| panic!("{at} in {table:#}"));
        let window = [number(&table["viewport"][0]), number(&table["viewport"][1])];
        let across = |at: &Value| [number(&at[0]), number(&at[2])];
        let stream = [
            number(&table["stream"]["left"]),
            number(&table["stream"]["width"]),
        ];
        for (what, study, found) in [
            (
                "journal",
                self.journal,
                across(&table["journal"]["page"]["at"]),
            ),
            ("conversation", self.conversation, stream),
            (
                "sitting panel",
                self.panel,
                across(&table["sitting"]["panel"]["at"]),
            ),
        ] {
            println!(
                "{}x{}: the {what} takes {:.2}% of the width from {:.2}%, and the study's {:.2}% from {:.2}%",
                window[0],
                window[1],
                100.0 * found[1] / window[0],
                100.0 * found[0] / window[0],
                100.0 * study[1] / self.window[0],
                100.0 * study[0] / self.window[0]
            );
            for (found_at, study_at) in found.iter().zip(study) {
                let share = found_at / window[0] - study_at / self.window[0];
                assert!(
                    share.abs() * window[0] <= 2.0,
                    "The {what} stands at {found:?} of {window:?}, and in the study at {study:?} \
                     of {:?}",
                    self.window
                );
            }
        }
    }
}

/// How round the upper left corner of the ground at `inside` is in `picture`: how many
/// pixels sooner its edge, or its outline's, ends on the way up than the ground does above
/// `inside`. None for a square one, and fewer than none for one with a square outline.
fn rounding(picture: &image::RgbImage, [x, y]: [u32; 2]) -> i32 {
    let up = |x: u32| {
        let same = |up: &u32| picture.get_pixel(x, y - up) == picture.get_pixel(x, y);
        (1..=y).take_while(same).count() as i32
    };
    let left_of = |from: u32, while_on: &dyn Fn(&image::Rgb<u8>) -> bool| {
        let on = |x: &u32| while_on(picture.get_pixel(*x, y));
        (0..from).rev().take_while(on).last().unwrap_or(from)
    };
    let ground = picture.get_pixel(x, y);
    // Past the outline, which is two pixels wide at most, the page shows.
    let page = picture.get_pixel(left_of(x, &|pixel| pixel == ground) - 5, y);
    let edge = left_of(x, &|pixel| pixel != page);
    up(x) - up(edge)
}

impl Window {
    /// The place in the conversation of the last entry of `kind` that `speaker` said, which
    /// a response's report holds.
    fn entry_of(&self, speaker: &str, kind: &str) -> usize {
        let response = self.settled();
        response["observation"]["stream"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["mark"].is_null())
            .enumerate()
            .filter(|(_, item)| item["speaker"] == speaker && item["kind"] == kind)
            .last()
            .unwrap_or_else(|| {
                panic!(
                    "{speaker} said no {kind}: {:#}",
                    response["observation"]["stream"]
                )
            })
            .0
    }

    /// Keep whole the last entry of `kind` that `speaker` said: how many notes there are.
    fn keeps(&self, speaker: &str, kind: &str) -> u64 {
        let index = self.entry_of(speaker, kind);
        self.points(&format!("entry:{index}"));
        self.activated(&format!("journal:keep:{index}"));
        self.settled()["observation"]["journal"]["count"]
            .as_u64()
            .unwrap()
    }

    /// Write `words` as a note of the owner's own.
    fn notes(&self, words: &str) {
        let count = &self.settled()["observation"]["journal"]["count"];
        let field = format!("journal:note:{count}");
        self.activated("journal:write");
        self.types(&field, words);
    }

    /// Press the composer's or the journal's control `name`, which must be pressed.
    fn activated(&self, name: &str) -> Value {
        self.settled();
        let pressed = self.activates(name);
        assert_eq!(pressed["status"], "activated", "{pressed:#}");
        self.settled()
    }

    /// Drag over the words of the entry at `index` up to its `last`th word.
    fn selects_to(&self, index: usize, last: usize) -> Value {
        let to = words_at(&self.settled(), index)[last];
        self.drags(index, 0, (to[0] + to[2] - 1.0, to[1] + to[3] / 2.0))
    }

    /// Ilse passes in the open beat.
    fn passes(&self) {
        self.until("Ilse's say owed", |response| {
            response["observation"]["composer"]["form"] == "say"
        });
        self.activated(PASS);
        self.activated(SEND);
        self.until("Ilse's say had", |response| {
            response["observation"]["composer"]["form"] == "had"
        });
    }

    /// Pictures of a studies' moment in both themes, the light theme's last, each once
    /// `poised` has put the pointer or the focus where the study has it. The window's shares
    /// match `study`'s, and at each of `grounds`, a place in the window, the window has the
    /// very colour that `board`, the study's picture, has there. So has the note in hand at
    /// `in_hand`, beside its words, and the note's corner is as round as the study's.
    fn stands_beside(
        &self,
        machine: &Machine,
        study: &Study,
        board: &str,
        in_hand: [f64; 2],
        grounds: &[[f64; 2]],
        poised: impl Fn(&Self) -> Value,
    ) {
        let boards = Path::new(env!("CARGO_MANIFEST_DIR")).join("../art/rounds/02-journal");
        let mut taken = Vec::new();
        for (theme, settled, path) in in_both_themes(machine, self, board, poised) {
            study.is_matched_by(&settled);
            let [window, studied] = [path, boards.join(format!("{board}-{theme}.png"))]
                .map(|picture| image::open(picture).unwrap().to_rgb8());
            let scale = study.window[0] / f64::from(window.width());
            let studys = |place: [f64; 2]| place.map(|side| (side * scale).round() as u32);
            for place in std::iter::once(&in_hand).chain(grounds) {
                let [x, y] = place.map(|side| side as u32);
                let [studys_x, studys_y] = studys(*place);
                assert_eq!(
                    window.get_pixel(x, y),
                    studied.get_pixel(studys_x, studys_y),
                    "{board}, {theme}: the ground at {place:?} is the study's"
                );
            }
            let round = f64::from(rounding(&window, in_hand.map(|side| side as u32))) * scale;
            let studys = f64::from(rounding(&studied, studys(in_hand)));
            assert!(
                studys > 2.0 && (round - studys).abs() <= 2.5,
                "{board}, {theme}: the corner of the note in hand takes {round} of the study's \
                 pixels, and in the study {studys}"
            );
            taken.push(window);
        }
        assert!(taken[0] != taken[1], "{board}: the themes' pictures differ");
    }
}

/// The studies' moment, rebuilt in the public scene: beat 4 is open, Maren has had her say,
/// and Ilse's and Garrow's are owed. Ilse asked the GM a question in beat 3, Garrow told her
/// something alone, and she rolled at a check. Her journal holds eleven notes, some with
/// words of the owner's own, and her say is drafted.
fn the_studies_moment(machine: &Machine, window: &Window) {
    let opens = |beat: u64, passages: &[Value]| {
        machine.plays("gm", "open_beat", opening(beat, passages));
    };
    let says = |seat: &str, say: Value| {
        machine.plays(seat, "say", say);
    };
    let shows = |speaker: &str, kind: &str| {
        window.until(&format!("{speaker}'s {kind}"), |response| {
            let last = response["observation"]["stream"].as_array().unwrap().last();
            last.is_some_and(|item| item["speaker"] == speaker && item["kind"] == kind)
        });
    };
    let follows = |pc: &str, words: &str| {
        machine.plays("gm", "narrate_outcome", outcome(3, pc, &[narration(words)]));
    };
    opens(
        1,
        &[narration(
            "Rain drums on the yard of Sallow Mill. The wheel is turning, and no \
                     lamp is lit but one.",
        )],
    );
    says(
        "garrow",
        json!({"beat": 1, "words": "Somebody left it open.", "pass": true}),
    );
    says(
        "maren",
        json!({"beat": 1, "words": "We sleep dry tonight, or we do not sleep.", "pass": true}),
    );
    shows("Maren Esk", "words");
    window.keeps("The GM", "narration");
    window.notes("The carter wants us gone by morning. He would not say why.");
    // The press on a line this short puts the caret after it.
    let kept = format!(
        "journal:note:{}",
        window.keeps("Garrow Teague", "words") - 1
    );
    window.activated(&kept);
    let field = json!({"op": "key", "key": "Enter", "revision": window.settled()["revision"],
                       "focused": kept});
    assert_eq!(window.ask(&field)["status"], "pressed");
    window.types(&kept, "Who? He never said.");
    window.keeps("Maren Esk", "words");
    window.passes();

    opens(
        2,
        &[
            narration(
                "The door opens a hand\u{2019}s width. Odile Fenn holds a lamp in the gap; \
                       her sleeve is wet to the elbow.",
            ),
            speech("Odile Fenn", "Whatever you want, it can wait for daylight."),
        ],
    );
    says("garrow", json!({"beat": 2, "pass": true}));
    says(
        "maren",
        json!({"beat": 2, "words": "She is alone. No boy, no dog.", "pass": true}),
    );
    shows("Maren Esk", "words");
    window.keeps("The GM", "narration");
    window.keeps("Odile Fenn", "speech");
    window.keeps("Maren Esk", "words");
    window.passes();

    opens(
        3,
        &[
            narration(
                "Behind her the millstones grind on nothing, and the draught from the race \
                       lifts the flour off the floor.",
            ),
            speech(
                "Odile Fenn",
                "One night, in the barn, and silver first. I will not have three of you \
                       under this roof.",
            ),
        ],
    );
    says(
        "maren",
        json!({"beat": 3, "words": "We only want the dry of your barn, mistress.", "pass": true}),
    );
    says(
        "garrow",
        json!({"beat": 3, "words": "She has been at the wheel tonight. Watch her hands.",
               "to": "Ilse Varrow",
               "attempt": "Steps past the lamp to see into the mill behind her."}),
    );
    shows("Garrow Teague", "attempt");
    window.keeps("Odile Fenn", "speech");
    window.keeps("Garrow Teague", "whisper");
    window.notes("Garrow told only me. Maren should hear it before anyone sleeps in that barn.");
    window.activated(ASK);
    window.types(
        QUESTION,
        "Is her sleeve wet from the rain, or from the race?",
    );
    window.activated(SEND);
    shows("Ilse Varrow", "question");
    machine.plays(
        "gm",
        "answer_question",
        json!({"question": 1, "kind": "can_tell",
               "words": "From the race: there is flour paste on it."}),
    );
    shows("The GM", "answer");
    window.activated(BACK);
    window.types(WORDS, "Mistress Fenn, who else is awake under this roof?");
    window.activated(ATTEMPT);
    window.types(
        ATTEMPT_WORDS,
        "Watches her face while she answers, looking for the lie.",
    );
    window.activated(SEND);
    shows("Ilse Varrow", "attempt");
    follows(
        "Garrow Teague",
        "Behind her, the great wheel turns though the sluice should be shut.",
    );
    machine.plays(
        "gm",
        "call_check",
        json!({"beat": 3, "pc": "Ilse Varrow", "difficulty": "uncertain",
               "risk": "Odile sees you weighing her, and shuts the door."}),
    );
    shows("The GM", "check");
    window.activated(ROLL);
    shows("Ilse Varrow", "roll");
    follows(
        "Ilse Varrow",
        "She answers too quickly, and her eyes go to the wheel and back.",
    );
    shows("The GM", "narration");
    assert_eq!(window.keeps("The GM", "narration"), 11);

    opens(
        4,
        &[narration(
            "From the loft above, a board creaks. The lamp goes out in \
                     Odile\u{2019}s hand, and nobody has breathed on it. What do you do?",
        )],
    );
    says(
        "maren",
        json!({"beat": 4, "words": "Then nobody sleeps in this mill tonight.",
               "attempt": "Puts herself between Odile and the stair to the loft."}),
    );
    shows("Maren Esk", "attempt");
    window.until("Ilse's say in beat 4", |response| {
        response["observation"]["composer"]["form"] == "say"
    });
    window.activated(WORDS);
    window.types(WORDS, "Whose weight is that, mistress?");
    window.activated(ATTEMPT);
    window.types(
        ATTEMPT_WORDS,
        "Take the lamp from her hand and light it again.",
    );
}

/// The note of Garrow's private words in the studies' journal, on which the studies rest the
/// pointer.
const PRIVATE_NOTE: &str = "journal:note:8";

/// Where that note's ground shows beside its words, in the studies' pixels.
const IN_HAND: [f64; 2] = [136.0, 1225.0];

/// Just outside the round corner of the journal's page, by its spine.
const CORNER: [f64; 2] = [65.0, 137.0];

/// Where the ground of the sitting panel's first block shows beside its mark: the block that
/// names a seat which is not at the table.
const FIRST_BLOCK: [f64; 2] = [2318.0, 250.0];

#[test]
fn at_each_moment_the_studies_draw_the_window_gives_the_journal_the_conversation_and_the_panel_the_studies_shares_in_both_themes()
 {
    let _place = Place::taken();
    let mut machine = Machine::at("3072x1728");
    machine.ending_limit = Some(5);
    let mut sitting = machine.starts(&SET_UP);
    seated(&machine, &mut sitting);
    let window = Window::opened(&machine);
    the_studies_moment(&machine, &window);
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    all_closed(&machine, &mut sitting);

    // The smallest window, with everyone at the table and a note being changed.
    machine.starts_afresh();
    machine.window_at("1280x720");
    let mut sitting = machine.starts(&[]);
    seated(&machine, &mut sitting);
    let window = Window::opened(&machine);
    window.until("everyone at the table", |response| !names_a_seat(response));
    let own = "journal:note:9";
    window.activated(own);
    // The press puts the caret in the middle of the note, after "sleeps in".
    let changed = window.types(own, " the loft of");
    let notes = changed["observation"]["journal"]["notes"]
        .as_array()
        .unwrap();
    assert_eq!(notes.len(), 11);
    assert_eq!(
        notes[9]["text"],
        "Garrow told only me. Maren should hear it before anyone sleeps in the loft of that barn."
    );
    // The label of the private note, which leaves its controls no room beside it here, takes
    // one line, as the label of the note after it does.
    let above = |note: usize| {
        let edge = |note: usize, side: usize| {
            let drawn = changed["table"]["journal"]["notes"].as_array().unwrap();
            let name = format!("journal:note:{note}");
            let drawn = drawn.iter().find(|drawn| drawn["name"] == name.as_str());
            let at = &drawn.unwrap_or_else(|| panic!("{name} is not in view"))["at"];
            at[side].as_f64().unwrap()
        };
        edge(note, 1) - edge(note - 1, 1) - edge(note - 1, 3)
    };
    assert!(
        (above(8) - above(9)).abs() <= 1.0,
        "The private note's label takes {} and the next one's {}",
        above(8),
        above(9)
    );
    window.stands_beside(
        &machine,
        &SMALLEST_STUDY,
        "f-notebook-and-sitting-smallest",
        [24.0, 540.0],
        &[],
        |window| {
            // Long enough after the press before that the two are not a double click, which
            // the text field counts on the clock and not in the window's frames.
            std::thread::sleep(Duration::from_secs(1));
            window.activated(own)
        },
    );
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    all_closed(&machine, &mut sitting);

    // The owner comes back at the size of their display: Garrow is still taking his seat.
    machine.starts_afresh();
    machine.window_at("3072x1728");
    machine.holds_seat("garrow", true);
    let mut sitting = machine.starts(&[]);
    sitting.shows_all(&["The GM", "Maren Esk"].map(|name| format!("{name}'s client is up.")));
    for seat in ["gm", "maren"] {
        machine.plays(seat, "get_context", json!({}));
    }
    let window = Window::opened(&machine);
    let arriving = window.until("Garrow alone taking his seat", |response| {
        panel_texts(response)
            .iter()
            .filter(|text| text.ends_with(" is taking their seat"))
            .eq(["Garrow Teague is taking their seat"])
    });
    assert_eq!(rail_status(&arriving, "Garrow Teague"), "taking their seat");
    let hovered = |window: &Window| window.points(PRIVATE_NOTE);
    window.stands_beside(
        &machine,
        &STUDY,
        "f-notebook-and-sitting-arriving",
        IN_HAND,
        &[FIRST_BLOCK],
        hovered,
    );

    // Everyone is at the table.
    machine.holds_seat("garrow", false);
    machine.plays("garrow", "get_context", json!({}));
    window.until("everyone at the table", |response| !names_a_seat(response));
    window.stands_beside(
        &machine,
        &STUDY,
        "f-notebook-and-sitting-everyone",
        IN_HAND,
        &[CORNER],
        hovered,
    );

    // Words of the GM's are selected, and Garrow's seat goes empty.
    let narration = window.entry_of("The GM", "narration");
    let selected = window.selects_to(narration, 6);
    let words = "From the loft above, a board creaks.";
    assert_eq!(selected["observation"]["selection"]["words"], words);
    machine.drops("garrow");
    let empty = window.until("Garrow's seat empty", |response| {
        rail_status(response, "Garrow Teague") == "seat is empty"
    });
    assert_eq!(
        empty["observation"]["selection"]["words"], words,
        "The selection outlives a seat going empty"
    );
    window.stands_beside(
        &machine,
        &STUDY,
        "f-notebook-and-sitting",
        IN_HAND,
        &[FIRST_BLOCK],
        hovered,
    );
    assert_eq!(window.presses("bring-back")["status"], "activated");
    sitting.sees("Bringing Garrow Teague back: continuing its session.");
    sitting.sees("Garrow Teague's client is up.");
    machine.plays("garrow", "get_context", json!({}));
    window.until("everyone at the table", |response| !names_a_seat(response));

    // The scene's end is asked once more.
    window.activated(WORDS);
    window.presses("end-scene");
    assert_eq!(
        acts_of(&window.settled()),
        ["leave-for-now", "go-on-playing", "end-it-for-everyone"]
    );
    window.stands_beside(
        &machine,
        &STUDY,
        "f-notebook-and-sitting-asked",
        IN_HAND,
        &[],
        hovered,
    );

    // The scene has ended, and the owner keeps words from it all the same.
    window.presses("end-it-for-everyone");
    window.until("the end", |response| {
        response["observation"]["notice"]["title"] == "The scene has ended"
    });
    window.selects_to(narration, 6);
    let kept = window.activated("selection:keep");
    let note = &kept["observation"]["journal"]["notes"][11];
    assert_eq!(note["text"], words, "{note:#}");
    assert_eq!(note["label"], "The GM \u{b7} beat 4", "{note:#}");
    assert!(ilses_notes(&machine).contains(&words.to_owned()));
    window.ask(&json!({"op": "advance", "steps": 60}));
    window.stands_beside(
        &machine,
        &STUDY,
        "f-notebook-and-sitting-ended",
        [136.0, 1540.0],
        &[],
        |window| window.points("journal:note:11"),
    );
    // While Ilse's say was owed her card stood out in the rail, in the colour of what asks
    // for the owner. Now nothing does. The place under the scene's name has that colour
    // throughout, and the cards leave the first quarter of the rail to it.
    let asks = |board: &str| {
        let picture = pictures(&machine).join(format!("{board}-light-3072x1728.png"));
        let picture = image::open(picture).unwrap().to_rgb8();
        let cards = picture.width() / 4;
        let rail = picture.enumerate_pixels().filter(|(_, y, _)| *y < 112);
        rail.filter(|(x, _, pixel)| *x >= cards && pixel.0 == [160, 74, 23])
            .count()
    };
    assert!(asks("f-notebook-and-sitting-everyone") > 0);
    assert_eq!(asks("f-notebook-and-sitting-ended"), 0);
    sitting.sees("Every seat's client is closed.");
    assert_eq!(window.presses("close-window")["status"], "exited");
    all_closed(&machine, &mut sitting);
}

/// The journal's notes in the third round's studies: the words, the owner's own words after
/// them, and in which beat; for a note of the owner's own, no kept words.
const DRAWN_NOTES: [(&str, &str, u64); 11] = [
    (
        "The toll bridge went in the spring flood. The raft at Hollin\u{2019}s Reach is the only crossing left.",
        "",
        1,
    ),
    (
        "",
        "The reeve wants his letter across by morning. He would not say what is in it.",
        1,
    ),
    (
        "\u{201c}Somebody paid to have that bridge left down.\u{201d}",
        "Who? The reeve never said.",
        1,
    ),
    (
        "\u{201c}We cross tonight, or we don\u{2019}t get paid.\u{201d}",
        "",
        1,
    ),
    (
        "A raft is moored there, and beside it a man in an oilskin sits on an upturned pail.",
        "",
        2,
    ),
    ("\u{201c}I take who I\u{2019}m paid to take.\u{201d}", "", 2),
    ("\u{201c}He\u{2019}s alone. No boy, no dog.\u{201d}", "", 2),
    (
        "\u{201c}One at a time, and silver first. She won\u{2019}t carry three in this water.\u{201d}",
        "Why not three? The water, or the rope?",
        3,
    ),
    (
        "\u{201c}I watched him put a knife to that rope at dusk, out at the far post.\u{201d}",
        "",
        3,
    ),
    (
        "",
        "Garrow told only me. Maren should hear it before anyone steps on that raft.",
        3,
    ),
    ("He is lying, and he has seen you notice.", "", 3),
];

/// Keep [`DRAWN_NOTES`] as Ilse's in the journal beside `machine`'s closed table, each from the
/// entry of `response`'s stream that holds its words.
fn keeps_the_drawn_notes(machine: &Machine, response: &Value) {
    let stream = response["observation"]["stream"].as_array().unwrap();
    let place = stream[0]["place"].clone();
    let notes: Vec<Value> = DRAWN_NOTES
        .iter()
        .map(|(kept, own, beat)| {
            if kept.is_empty() {
                return json!({"text": own, "begun": beat});
            }
            let bare = kept.trim_matches(['\u{201c}', '\u{201d}']);
            let entry = stream.iter().position(|item| {
                item["text"]
                    .as_str()
                    .is_some_and(|text| text.contains(bare))
            });
            let entry = entry.unwrap_or_else(|| panic!("Nobody said {bare:?}"));
            let from = &stream[entry];
            let text = [*kept, own].join("\n");
            let mut note = json!({"text": text.trim_end(), "kept": {
                "entry": entry, "speaker": from["speaker"], "kind": from["kind"], "beat": beat,
                "place": place}});
            if !from["sees"].is_null() {
                note["kept"]["private"] = json!(["you", "the GM"]);
            }
            note
        })
        .collect();
    let journal = json!({"Ilse Varrow": {"The Night at Sallow Mill": notes}});
    std::fs::write(
        machine.store().with_extension("journal"),
        journal.to_string(),
    )
    .unwrap();
}

/// How the entries of `response`'s stream stand from the rule of `beat` on, as the studies set
/// their rows out: the name, what is under it, what the outline round the words says and the
/// mark before them. An entry that joins the one before it has no name of its own. A rule is
/// its beat, its place and what is under it.
fn rows_from(response: &Value, beat: u64) -> Vec<Value> {
    let stream = response["observation"]["stream"].as_array().unwrap().iter();
    let first = json!(format!("Beat {beat}"));
    stream
        .skip_while(|item| item["rule"] != first)
        .filter(|item| item["mark"].is_null())
        .map(|item| {
            let stands = &item["stands"];
            if stands.is_null() {
                json!([item["rule"], item["place"], item["quiet"]])
            } else if stands["joins"] == true {
                json!([item["kind"], stands["frame"]])
            } else {
                json!([
                    stands["name"],
                    stands["under"],
                    stands["frame"],
                    stands["sign"]
                ])
            }
        })
        .collect()
}

/// The three moments of `art/rounds/03-perspective`, each rebuilt in the public scene with the
/// studies' own words, so that its picture can be laid beside its board: the party together in
/// beat 4, apart in beat 6, and Ilse alone in beat 9. The panels take the shares of the window
/// that the studies give them, and the entries stand as they draw them. What the table tells
/// that the studies leave out stays: the owner's say in beat 4, and that a passage follows an
/// attempt, in the beat of the attempt.
#[test]
fn the_window_draws_the_party_together_apart_and_alone_as_the_studies_do_in_both_themes() {
    const LANDING: &str = "At the landing";
    const BANK: &str = "Up the bank";
    const REEDS: &str = "In the reeds";
    const RAFT: &str = "On the raft";
    let _place = Place::taken();
    let machine = Machine::at("3072x1728");
    let mut sitting = machine.starts(&SET_UP);
    seated(&machine, &mut sitting);
    let window = Window::opened(&machine);
    let opens = |beat: u64, parts: &[Value]| {
        machine.plays("gm", "open_beat", opening(beat, parts));
    };
    let follows = |beat: u64, pc: &str, parts: &[Value]| {
        machine.plays("gm", "narrate_outcome", outcome(beat, pc, parts));
    };
    let says = |seat: &str, beat: u64, mut say: Value| {
        say["beat"] = json!(beat);
        machine.plays(seat, "say", say);
    };
    let here = |words: &str| told_in(LANDING, narration(words));
    let owes = |window: &Window, beat: u64| {
        window.until("Ilse's say owed", |response| {
            let composer = &response["observation"]["composer"];
            composer["form"] == "say" && composer["beat"] == beat
        });
    };
    // Ilse's say in the open beat, with the parts of her attempt, or a pass. Alone, she has the
    // one field that only the GM is told of.
    let ilse = |window: &Window, words: &str, [seen, hidden]: [&str; 2]| {
        if !words.is_empty() {
            window.types(WORDS, words);
        }
        let passes = seen.is_empty() && hidden.is_empty();
        window.activated(if passes { PASS } else { ATTEMPT });
        if !seen.is_empty() {
            window.types(ATTEMPT_WORDS, seen);
        }
        if !hidden.is_empty() {
            window.activated(HIDDEN_WORDS);
            window.types(HIDDEN_WORDS, hidden);
        }
        window.activated(SEND);
        window.until("Ilse's say had", |response| {
            response["observation"]["composer"]["form"] == "had"
        });
    };
    // Its picture in both themes, and how its entries stand from the rule of `beat` on.
    let pictured = |window: &Window, name: &str, beat: u64| {
        let taken = in_both_themes(&machine, window, name, |window| {
            // Nothing the owner typed is still being pointed at.
            window.settled()
        });
        for (_, response, _) in &taken {
            STUDY.is_matched_by(response);
            assert_eq!(response["table"]["follows_newest"], true);
        }
        rows_from(&taken[0].1, beat)
    };

    opens(
        1,
        &[
            goes(&["Ilse", "Garrow", "Maren"], LANDING),
            here(
                "The toll bridge went in the spring flood. The raft at Hollin\u{2019}s Reach is \
                 the only crossing left.",
            ),
        ],
    );
    let bridge = "Somebody paid to have that bridge left down.";
    says("garrow", 1, json!({"words": bridge, "pass": true}));
    let paid = "We cross tonight, or we don\u{2019}t get paid.";
    says("maren", 1, json!({"words": paid, "pass": true}));
    owes(&window, 1);
    ilse(&window, "", ["", ""]);
    let ferryman = |words: &str| told_in(LANDING, speech("The ferryman", words));
    opens(
        2,
        &[
            here(
                "A raft is moored there, and beside it a man in an oilskin sits on an upturned \
                 pail.",
            ),
            ferryman("I take who I\u{2019}m paid to take."),
        ],
    );
    says("garrow", 2, json!({"pass": true}));
    let dog = "He\u{2019}s alone. No boy, no dog.";
    says("maren", 2, json!({"words": dog, "pass": true}));
    owes(&window, 2);
    ilse(&window, "", ["", ""]);
    opens(
        3,
        &[ferryman(
            "One at a time, and silver first. She won\u{2019}t carry three in this water.",
        )],
    );
    says(
        "garrow",
        3,
        json!({"words": "I watched him put a knife to that rope at dusk, out at the far post.",
               "to": "Ilse Varrow",
               "attempt": "Steps to the mooring post and leans his weight on the guide rope, to \
                           see how much it gives."}),
    );
    says("maren", 3, json!({"pass": true}));
    owes(&window, 3);
    ilse(
        &window,
        "Ferryman. Has that rope been looked at since the water rose?",
        [
            "Watches his face while he answers, looking for the lie.",
            "",
        ],
    );
    let gives = told_to(&["Garrow"], narration("It gives."));
    follows(3, "Garrow", &[gives]);
    machine.plays(
        "gm",
        "call_check",
        json!({"beat": 3, "pc": "Ilse Varrow", "difficulty": "uncertain",
               "risk": "You may read him wrong."}),
    );
    window.until("the check", |response| {
        response["observation"]["composer"]["form"] == "check"
    });
    window.activated(ROLL);
    follows(
        3,
        "Ilse",
        &[here(
            "He answers too fast. \u{201c}Sound as the day it was strung,\u{201d} he says, and \
             his eyes go to the far post and back. He is lying, and he has seen you notice. \
             Under Garrow\u{2019}s weight the rope sags farther than a sound rope should.",
        )],
    );

    // Together, in beat 4.
    opens(
        4,
        &[here(
            "From upriver, a horn: one long note, then nothing. The ferryman\u{2019}s hand \
             drifts to the mooring pin. What do you do?",
        )],
    );
    says(
        "garrow",
        4,
        json!({"words": "If I am not back, do not wait.", "to": "Maren Esk",
               "attempt": "Leaves the landing and goes up the bank, toward the horn."}),
    );
    says(
        "maren",
        4,
        json!({"words": "Then nobody crosses on that raft tonight.",
               "attempt": "Puts herself between the ferryman and the mooring pin."}),
    );
    owes(&window, 4);
    window.activated(ASK);
    window.types(QUESTION, "Does Ilse know whose horn that is?");
    window.activated(SEND);
    machine.plays(
        "gm",
        "answer_question",
        json!({"question": 1, "kind": "can_tell",
               "words": "The reeve\u{2019}s men carry horns like it. She has heard one at the \
                         toll bridge."}),
    );
    let played = window.until("the answer", |response| {
        let last = response["observation"]["stream"].as_array().unwrap().last();
        last.is_some_and(|item| item["kind"] == "answer")
    });
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    all_closed(&machine, &mut sitting);
    // The journal holds the studies' notes. The real dice give way to the studies' five and
    // four, so that the record beside the board shows the same throw.
    keeps_the_drawn_notes(&machine, &played);
    let store = rusqlite::Connection::open(machine.store()).unwrap();
    let changed = store.execute(
        "UPDATE says SET first_die = 5, second_die = 4 WHERE first_die IS NOT NULL",
        [],
    );
    assert_eq!(changed.unwrap(), 1);
    drop(store);
    machine.starts_afresh();
    let mut sitting = machine.starts(&[]);
    seated(&machine, &mut sitting);
    let window = Window::opened(&machine);
    window.until("everyone at the table", |response| !names_a_seat(response));
    let form = window.settled()["observation"]["composer"]["form"].clone();
    if form != "question" {
        window.activated(ASK);
    }
    window.types(
        QUESTION,
        "Can I tell what Garrow is so careful to hide from me?",
    );
    let gm = "The GM";
    let [i, garrow, maren] = ["Ilse Varrow", "Garrow Teague", "Maren Esk"];
    let null = Value::Null;
    assert_eq!(
        json!(pictured(&window, "drawn-together", 4)),
        json!([
            ["Beat 4", LANDING, null],
            [gm, "narrates", null, null],
            [garrow, "whispers to Maren", null, "whisper"],
            ["attempt", null],
            [maren, null, null, null],
            ["attempt", null],
            [
                "Ilse asks the GM",
                "a question, not a say",
                "Between you and the GM",
                null
            ],
            ["answer", "Between you and the GM"],
        ])
    );
    let settled = window.settled();
    let mut stream = settled["observation"]["stream"].as_array().unwrap().iter();
    let check = stream.find(|item| item["kind"] == "check").unwrap();
    assert_eq!(check["tray"]["note"], "Only you and the GM see this roll.");
    assert_eq!(check["tray"]["total"], 9);

    // Apart, in beat 6.
    for _ in 0..54 {
        let focused = json!({"op": "key", "key": "Backspace",
            "revision": window.settled()["revision"], "focused": QUESTION});
        assert_eq!(window.ask(&focused)["status"], "pressed");
    }
    window.activated(BACK);
    ilse(&window, "", ["", ""]);
    let goes_up = told_to(
        &["Garrow"],
        narration("Ten paces, and the landing is gone."),
    );
    follows(4, "Garrow", &[goes_up]);
    let stands = told_to(&["Maren"], narration("He looks past you."));
    follows(4, "Maren", &[stands]);
    opens(
        5,
        &[
            here("Garrow goes up the bank toward the horn. Ten paces, and the rain has him."),
            goes(&["Garrow"], BANK),
        ],
    );
    let lantern = "He should have taken the lantern.";
    says("maren", 5, json!({"words": lantern, "pass": true}));
    let riders = "Riders! Two, with a lamp!";
    says("garrow", 5, json!({"words": riders, "pass": true}));
    owes(&window, 5);
    ilse(
        &window,
        "Let him listen first.",
        [
            "Crouches at the mooring post and turns the rope's end to the light.",
            "Keeps a hand on the silver. The ferryman is standing too close to it.",
        ],
    );
    follows(
        5,
        "Ilse",
        &[here(
            "The rope is cut halfway through, clean, from below. The ferryman sees you holding \
             it, and takes one step back along the planks.",
        )],
    );
    let coil = "His oilskin has fallen open. There is a coil of new rope under it, dry.";
    opens(
        6,
        &[
            told_to(&["Ilse"], narration(coil)),
            heard("up the bank", told_in(LANDING, speech("Garrow", riders))),
        ],
    );
    says(
        "maren",
        6,
        json!({"words": "You heard him.",
               "attempt": "Turns the lantern down and steps off the planks into the reeds."}),
    );
    owes(&window, 6);
    window.until("Maren's say", |response| {
        rail_status(response, "Maren Esk") == "has had their say"
    });
    window.types(WORDS, "Who are you waiting for, ferryman?");
    window.activated(ATTEMPT);
    window.types(ATTEMPT_WORDS, "Walk up to the ferryman, hands open.");
    let from_him = "Get close enough to pull that coil from under his oilskin.";
    window.activated(HIDDEN_WORDS);
    window.types(HIDDEN_WORDS, from_him);
    let says_and_does = |frame: Value| json!(["attempt", frame]);
    assert_eq!(
        json!(pictured(&window, "drawn-apart", 5)),
        json!([
            ["Beat 5", LANDING, null],
            [gm, "narrates", null, null],
            [maren, null, null, null],
            [i, "you", null, null],
            says_and_does(null.clone()),
            ["hidden", "Only the GM is told"],
            // The studies leave out that it follows her attempt, and tell it in beat 6.
            [gm, null, null, null],
            [gm, "narrates", null, null],
            ["Beat 6", LANDING, null],
            [gm, "narrates, to you", "Only you notice this", null],
            [garrow, "heard from up the bank", null, "heard"],
            [maren, null, null, null],
            says_and_does(null.clone()),
        ])
    );

    // Alone, in beat 9.
    window.activated(SEND);
    window.until("Ilse's say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    says("garrow", 6, json!({"pass": true}));
    let hides = [
        goes(&["Maren"], REEDS),
        told_to(&["Maren"], narration("Wet reeds, and no light.")),
    ];
    follows(6, "Maren", &hides);
    follows(
        6,
        "Ilse",
        &[here(
            "Up close he smells of lamp oil. The coil comes away in your hand, and he lets it go.",
        )],
    );
    opens(
        7,
        &[here(
            "Behind you the reeds have closed over Maren and the light.",
        )],
    );
    let both_pass = |beat: u64| {
        says("garrow", beat, json!({"pass": true}));
        says("maren", beat, json!({"pass": true}));
    };
    both_pass(7);
    owes(&window, 7);
    ilse(
        &window,
        "Take me over. Now, and only me.",
        [
            "",
            "Steps onto the raft and holds the silver where he can see it.",
        ],
    );
    follows(7, "Ilse", &[here("He takes it, and he pushes off.")]);
    let afloat = |words: &str| told_in(RAFT, narration(words));
    opens(
        8,
        &[
            goes(&["Ilse"], RAFT),
            afloat(
                "The landing slides away behind you and the rain closes over it. There is the \
                 dark, the water, and the ferryman breathing through his mouth.",
            ),
            heard(
                "the landing",
                afloat(
                    "A horse, hard on the planks. Then somebody laughs. It is a man, too far off \
                     to know.",
                ),
            ),
        ],
    );
    both_pass(8);
    owes(&window, 8);
    ilse(
        &window,
        "You cut your own rope. Why?",
        ["", "Sits down between him and the pole."],
    );
    follows(
        8,
        "Ilse",
        &[
            afloat("He lets you sit. He looks at the rope, and not at you."),
            told_in(
                RAFT,
                speech(
                    "The ferryman",
                    "Because I was told what comes over behind you.",
                ),
            ),
        ],
    );
    opens(9, &[told_in(REEDS, narration("The riders dismount."))]);
    owes(&window, 9);
    ilse(&window, "Told by whom?", ["", ""]);
    assert_eq!(
        json!(pictured(&window, "drawn-alone", 7)),
        json!([
            ["Beat 7", LANDING, null],
            [gm, "narrates", null, null],
            [i, "you", null, null],
            says_and_does(null.clone()),
            [gm, null, null, null],
            [gm, "narrates", null, null],
            ["Beat 8", RAFT, null],
            [gm, "narrates", null, null],
            [gm, "you hear, from the landing", null, "heard"],
            [i, "you", null, null],
            says_and_does(null.clone()),
            [gm, null, null, null],
            [gm, "narrates", null, null],
            ["The ferryman", "voiced by the GM", null, null],
            ["Beat 9", RAFT, "Nothing changes where you are."],
            [i, "you", null, null],
            ["pass", null],
        ])
    );
    assert_eq!(window.presses("leave-for-now")["status"], "exited");
    all_closed(&machine, &mut sitting);
}
