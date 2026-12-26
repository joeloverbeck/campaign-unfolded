//! A sitting started with the one command, `campaign`: how it is left, what a killed one
//! leaves behind, and what a seat told another's passage does to it. The table, the seats'
//! launcher and their tool server are the real ones. Scripts stand in for the window and for
//! Claude Code, so nothing here draws and no model is called.
//!
//! They need `tmux`, which hosted CI does not promise, so `scripts/check-workspace` runs them
//! on the owner's machine:
//!
//! ```text
//! cargo test --locked -p campaign-table --test sitting -- --ignored
//! ```

mod support;

use campaign_table::admission::Client;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::{BufRead, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::files::{Held, walk};
use support::free::{MILL, narration, opening};
use support::pause::wait_for;
use support::play::Agent;

/// How long a sitting may take to show what a test waits for.
const PATIENCE: Duration = Duration::from_secs(60);

/// The public scene of free play, set up with the owner as Ilse and a stand-in for Claude
/// Code at every other seat. The store's path goes after it.
const SET_UP: [&str; 12] = [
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
];

/// The seats' names, as the terminal gives them.
const NAMES: [&str; 3] = ["The GM", "Garrow Teague", "Maren Esk"];

/// What the GM alone knows, as the scene's preparation has it, and words of it that nobody
/// else may be shown.
const PASSAGE: &str = "Hobb Carrow owes the Marlow moneylender forty silver. The men in grey \
                       mean to frighten him into paying, not to kill him, unless someone draws \
                       steel on them.";
const PASSAGE_WORDS: [&str; 4] = ["Hobb", "Marlow", "moneylender", "frighten"];

/// Add `line` to the file at `path`.
fn note(path: &Path, line: &str) {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    writeln!(file, "{line}").unwrap();
}

/// The stand-in client, which the stand-in `claude` on the owner's PATH runs in place of a
/// session, and which does nothing otherwise. It starts the tool server its folder's
/// `mcp.json` names, shows Claude Code's prompt, takes the line typed into it, reads its
/// context and then waits for the table; the GM opens the first beat before it waits. It logs
/// its process, its tool server's, and what it has done, in `logs/<seat>-<epoch>`. While a
/// file `hold-<seat>` lies there it does not start, and a file `leaks-<seat>` has its seat's
/// record say that it was told [`PASSAGE`].
#[test]
#[ignore = "the stand-in for a client that a sitting starts; it does nothing alone"]
fn stand_in_client() {
    let Some(root) = std::env::var_os("CAMPAIGN_STAND_IN").map(PathBuf::from) else {
        return;
    };
    let folder = std::env::current_dir().unwrap();
    let me = folder.file_name().unwrap().to_string_lossy().into_owned();
    let (seat, _) = me.rsplit_once('-').unwrap();
    let log = root.join("logs").join(&me);
    note(&log, &format!("pid {}", std::process::id()));
    while root.join(format!("hold-{seat}")).exists() {
        std::thread::sleep(Duration::from_millis(50));
    }
    let mcp: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap()).unwrap();
    let server = &mcp["mcpServers"]["campaign-seat"];
    let mut bridge = Command::new(server["command"].as_str().unwrap());
    for arg in server["args"].as_array().unwrap() {
        bridge.arg(arg.as_str().unwrap());
    }
    for (key, value) in server["env"].as_object().into_iter().flatten() {
        bridge.env(key, value.as_str().unwrap());
    }
    // As a client's server may, it runs in a process group of its own.
    bridge.process_group(0);
    let mut agent = Agent::start(bridge);
    note(&log, &format!("pid {}", agent.bridge.id()));
    agent.request("tools/list", json!({}));
    if root.join(format!("leaks-{seat}")).exists() {
        let told = json!({"sent": {"jsonrpc": "2.0", "id": 99, "result": {"content":
            [{"type": "text", "text": PASSAGE}]}}});
        note(&folder.with_extension("jsonl"), &told.to_string());
    }
    print!("\u{276f} ");
    std::io::stdout().flush().unwrap();
    std::io::stdin()
        .lock()
        .read_line(&mut String::new())
        .unwrap();
    // At work, a client shows no prompt.
    print!("\x1b[2J\x1b[H");
    std::io::stdout().flush().unwrap();
    agent.calls("get_context", json!({}));
    if seat == "gm" {
        // In a table opened again the beat is open already, and this is refused.
        agent.calls("open_beat", opening(1, &[narration(MILL)]));
        note(&log, "opened the beat");
    }
    note(&log, "waits");
    agent.calls("wait_for_event", json!({}));
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

/// A scratch machine for one sitting: the owner's PATH with the stand-in `claude`, their data
/// folder, a stand-in for the window's program, and a `tmux` folder of its own.
struct Machine {
    dir: support::Scratch,
}

impl Machine {
    fn new() -> Self {
        let dir = support::Scratch::new();
        for folder in ["bin", "home", "share", "tmux", "logs"] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        let machine = Self { dir };
        support::install_script(
            &machine.path("bin/claude"),
            &format!(
                r#"#!/bin/sh
case "$1" in
  --version) echo "{version}"; exit 0 ;;
  auth) printf '{{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "configDirectory": "%s"}}\n' "$CLAUDE_CONFIG_DIR"; exit 0 ;;
esac
CAMPAIGN_STAND_IN='{root}' exec '{test}' --exact stand_in_client --include-ignored --nocapture --test-threads 1 -q
"#,
                version = support::version_line(Client::ClaudeCode),
                root = machine.path("").display(),
                test = std::env::current_exe().unwrap().display()
            ),
        );
        // It lives until it is stopped, as a window does.
        support::install_script(
            &machine.path("bin/window"),
            &format!(
                "#!/bin/sh\necho $$ >> '{}'\nexec sleep 600\n",
                machine.path("logs/window").display()
            ),
        );
        for flag in ["--confirm-no-extra-usage", "--record-client-check"] {
            let out = Command::new(support::program("campaign-table"))
                .args([flag, "claude"])
                .env_clear()
                .envs(machine.env())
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
            // The stand-in window opens no display, so this names a remote one, which the
            // sitting's check takes on trust.
            ("DISPLAY", "localhost:0".into()),
        ]
    }

    /// The owner sets the table up and starts it with the one command.
    fn sets_up(&self) -> Sitting {
        let store = self.store();
        self.starts(&[&SET_UP[..], &[store.to_str().unwrap()]].concat())
    }

    /// The owner runs `campaign` with `args` in a terminal of its own.
    fn starts(&self, args: &[&str]) -> Sitting {
        let mut child = Command::new(support::program("campaign"))
            .args(args)
            .env_clear()
            .envs(self.env())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .expect("campaign starts");
        let shown = Arc::new(Mutex::new(String::new()));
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
            shown,
            read: 0,
        }
    }

    /// What the stand-ins of `who`, a seat's `<seat>-<epoch>` or the window, logged.
    fn log(&self, who: &str) -> String {
        std::fs::read_to_string(self.path("logs").join(who)).unwrap_or_default()
    }

    /// The windows that were opened, by their processes.
    fn windows(&self) -> Vec<u32> {
        self.log("window")
            .lines()
            .map(|pid| pid.parse().unwrap())
            .collect()
    }

    /// The seats' clients and their tool servers, by their processes.
    fn clients(&self) -> Vec<u32> {
        ["gm-1", "garrow-1", "maren-1"]
            .iter()
            .flat_map(|seat| {
                self.log(seat)
                    .lines()
                    .filter_map(|line| line.strip_prefix("pid ")?.parse().ok())
                    .collect::<Vec<u32>>()
            })
            .collect()
    }

    /// Wait until each of `seats` has read its context and waits for the table, for the
    /// `nth` time.
    fn wait_at_the_table(&self, seats: &[&str], nth: usize) {
        wait_for(PATIENCE, "the seats to wait for the table", || {
            seats
                .iter()
                .all(|seat| self.log(seat).matches("waits").count() == nth)
        });
    }

    /// Run `tmux` on the server `server` of this machine: whether it succeeded.
    fn tmux(&self, server: &str, args: &[&str]) -> bool {
        Command::new("tmux")
            .args(["-L", server, "-f", "/dev/null"])
            .args(args)
            .env("TMUX_TMPDIR", self.path("tmux"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    /// The `tmux` servers that run on this machine, by their sockets' names.
    fn tmux_servers(&self) -> Vec<String> {
        walk(&self.path("tmux"))
            .into_iter()
            .filter(|(_, held)| *held == Held::Socket)
            .map(|(socket, _)| socket.file_name().unwrap().to_string_lossy().into_owned())
            .filter(|server| self.tmux(server, &["list-sessions"]))
            .collect()
    }

    /// Wait until every window and client that was opened has ended, and see that no `tmux`
    /// server runs but `others`, and that the table's socket is gone.
    fn all_closed(&self, others: &[&str]) {
        let opened = [self.windows(), self.clients()].concat();
        wait_for(
            Duration::from_secs(20),
            "the window and clients to end",
            || opened.iter().all(|pid| ended(*pid)),
        );
        assert_eq!(self.tmux_servers(), others);
        assert!(
            !self.store().with_extension("sock").exists(),
            "The table's socket is still there"
        );
    }
}

impl Drop for Machine {
    /// End whatever the test left running.
    fn drop(&mut self) {
        for server in self.tmux_servers() {
            self.tmux(&server, &["kill-server"]);
        }
        for pid in [self.windows(), self.clients()].concat() {
            let _ = Command::new("kill")
                .args(["-KILL", &pid.to_string()])
                .stderr(Stdio::null())
                .status();
        }
    }
}

/// Whether process `pid` has ended: gone, or ended and not yet collected.
fn ended(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).map_or(true, |stat| {
        stat.rsplit_once(')')
            .and_then(|(_, after)| after.split_whitespace().next())
            == Some("Z")
    })
}

/// The `campaign` command running in the owner's terminal.
struct Sitting {
    child: Child,
    shown: Arc<Mutex<String>>,
    read: usize,
}

impl Sitting {
    /// Wait until the terminal has shown each of `texts`, in any order, after what was
    /// already read.
    fn sees(&mut self, texts: &[&str]) {
        let started = Instant::now();
        loop {
            let shown = self.everything();
            let unread = &shown[self.read..];
            let ends: Option<Vec<usize>> = texts
                .iter()
                .map(|text| unread.find(text).map(|at| at + text.len()))
                .collect();
            if let Some(last) = ends.and_then(|ends| ends.into_iter().max()) {
                self.read += last;
                return;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The terminal never showed all of {texts:?} after:\n{unread}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Wait until every seat's client has called the table and passed its inspection.
    fn sees_everyone_arrive(&mut self) {
        let passed = NAMES.map(|name| format!("{name}'s inspection after its first call passed."));
        self.sees(&passed.each_ref().map(String::as_str));
    }

    /// Everything the terminal showed.
    fn everything(&self) -> String {
        self.shown.lock().unwrap().clone()
    }

    /// Press Ctrl-C at the terminal, whose foreground process group hears it.
    fn interrupted(&self) {
        let group = format!("-{}", self.child.id());
        let sent = Command::new("kill")
            .args(["-INT", "--", &group])
            .status()
            .unwrap();
        assert!(sent.success());
    }

    /// Wait for the command to end by itself: whether it succeeded, and what the terminal
    /// showed.
    fn ends(&mut self) -> (bool, String) {
        let mut status = None;
        wait_for(PATIENCE, "campaign to end", || {
            status = self.child.try_wait().unwrap();
            status.is_some()
        });
        // What was still on its way to the terminal.
        std::thread::sleep(Duration::from_millis(200));
        (status.unwrap().success(), self.everything())
    }

    /// Leave with Ctrl-C, which closes everything and says so.
    fn leaves(mut self) {
        self.interrupted();
        let (succeeded, shown) = self.ends();
        assert!(succeeded, "{shown}");
        assert!(shown.contains("Everything is saved and closed"), "{shown}");
    }
}

impl Drop for Sitting {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// #111: the window once outlived a sitting left with Ctrl-C.
#[test]
#[ignore = "needs tmux; scripts/check-workspace runs it"]
fn ctrl_c_closes_the_window_and_every_seat_s_client() {
    let machine = Machine::new();
    let mut sitting = machine.sets_up();
    sitting.sees_everyone_arrive();
    machine.wait_at_the_table(&["gm-1", "garrow-1", "maren-1"], 1);
    assert_eq!(machine.windows().len(), 1);
    assert_eq!(
        machine.clients().len(),
        6,
        "Three clients and their servers"
    );

    sitting.leaves();
    machine.all_closed(&[]);
}

/// #112: the window once outlived a killed command. The seats' clients do outlive it, and the
/// next start closes them.
#[test]
#[ignore = "needs tmux; scripts/check-workspace runs it"]
fn a_killed_sitting_takes_its_window_along_and_the_next_start_closes_the_clients_it_left() {
    let machine = Machine::new();
    let mut sitting = machine.sets_up();
    sitting.sees_everyone_arrive();
    machine.wait_at_the_table(&["gm-1", "garrow-1", "maren-1"], 1);
    // A `tmux` server of the owner's own, which no sitting may end.
    assert!(machine.tmux("owner", &["new-session", "-d", "sleep", "600"]));

    let (window, left) = (machine.windows()[0], machine.clients());
    sitting.child.kill().unwrap();
    sitting.child.wait().unwrap();
    wait_for(Duration::from_secs(10), "the window to end", || {
        ended(window)
    });
    assert!(!left.iter().any(|pid| ended(*pid)), "The clients run on");

    let mut sitting = machine.starts(&[]);
    sitting.sees(&["they are closed now"]);
    wait_for(Duration::from_secs(20), "the old clients to end", || {
        left.iter().all(|pid| ended(*pid))
    });
    sitting.sees_everyone_arrive();
    machine.wait_at_the_table(&["gm-1", "garrow-1", "maren-1"], 2);

    sitting.leaves();
    machine.all_closed(&["owner"]);
}

/// A seat told what only another may know stops the sitting. #147: a window that joined after
/// that was once told that its credential held no seat, and had no scene to show.
#[test]
#[ignore = "needs tmux; scripts/check-workspace runs it"]
fn a_leak_stops_the_sitting_and_a_window_that_joins_after_it_reads_the_scene_and_is_told_so() {
    let machine = Machine::new();
    for file in ["hold-garrow", "leaks-garrow"] {
        std::fs::write(machine.path(file), "").unwrap();
    }
    let mut sitting = machine.sets_up();
    machine.wait_at_the_table(&["gm-1", "maren-1"], 1);
    std::fs::remove_file(machine.path("hold-garrow")).unwrap();
    sitting.sees(&[
        "Garrow Teague's inspection after its first call failed.",
        "The sitting has stopped",
        "--inspect ",
        "Every seat's client is closed.",
    ]);
    let clients = machine.clients();
    wait_for(Duration::from_secs(20), "the clients to end", || {
        clients.iter().all(|pid| ended(*pid))
    });

    let window = support::window::Window::joins(&machine.data().join("mill.window"));
    let view = window.context()["view"].to_string();
    assert!(view.contains(MILL), "{view}");
    let stopped = json!({"status": "refused", "reason": "The sitting has stopped."});
    let say =
        json!({"op": "say", "key": "late", "beat": 1, "words": "Who is there?", "pass": true});
    assert_eq!(window.asks(say), stopped);
    for word in PASSAGE_WORDS {
        assert!(!view.contains(word), "The window is told {word}: {view}");
        let shown = sitting.everything();
        assert!(!shown.contains(word), "The terminal shows {word}:\n{shown}");
    }

    sitting.leaves();
    machine.all_closed(&[]);
}

/// #127: `campaign` once opened the store before it claimed the table's socket, so a second
/// start could write in the store of a table that was open.
#[test]
#[ignore = "needs tmux; scripts/check-workspace runs it"]
fn a_second_start_of_an_open_table_changes_nothing_and_starts_nothing() {
    let machine = Machine::new();
    // The first start holds the table's socket.
    let socket = machine.store().with_extension("sock");
    let first = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let before = walk(&machine.data());
    let (succeeded, shown) = machine.sets_up().ends();
    assert!(!succeeded, "{shown}");
    assert!(shown.contains("The table mill is already open"), "{shown}");
    assert_eq!(walk(&machine.data()), before, "{shown}");
    assert!(machine.windows().is_empty() && machine.clients().is_empty());
    drop(first);
}
