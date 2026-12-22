//! `scripts/seat-windows` against a stand-in for `campaign-seat`, `tests/fake-campaign-seat`:
//! it opens a window for each seat handed over to a client, types the line the launcher
//! shows into it once the seat's server has listed its tools and the client shows its
//! prompt, inspects each seat with the real `campaign-seat --inspect` once its session has
//! first called the table, and closes every window with Ctrl-C twice. Each test runs the
//! script with its tmux servers in a scratch folder of its own, never the owner's, at a
//! table prepared for the rehearsal of the repository's public sample.
//!
//! It needs jq, and tmux, which hosted CI does not promise, so it is opt-in and
//! `scripts/check-workspace` runs it on the owner's machine:
//! `cargo test --locked -p campaign-table --test seat_windows -- --ignored`.

mod sample;
mod support;

use sample::{document, section};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// What each fake launch file holds where the real one holds the seat's credential. The
/// script must never show it.
const CREDENTIAL: &str = "fake-credential-never-shown";

/// Long enough to stand for never, within a test.
const NEVER: u64 = 3_600_000;

/// A table's data folder with the launch files of its handed-over seats, beside a store
/// prepared for the sample's rehearsal, whose table ran once and no longer runs.
struct Table {
    dir: tempfile::TempDir,
}

/// How the fake launcher plays one seat: when its seat server lists its tools and when its
/// client shows its prompt, in milliseconds from its start, and the lines it shows to type.
struct Part {
    client: Option<&'static str>,
    listed_after_ms: u64,
    prompt_after_ms: u64,
    prompt: Option<&'static str>,
    launch_line: Option<&'static str>,
    resume_line: Option<&'static str>,
    busy: bool,
}

/// A Claude Code seat, which starts idle and shows the line to type.
fn claude(listed_after_ms: u64, prompt_after_ms: u64, line: &'static str) -> Part {
    Part {
        client: Some("claude"),
        listed_after_ms,
        prompt_after_ms,
        prompt: Some("❯"),
        launch_line: Some(line),
        resume_line: None,
        busy: false,
    }
}

/// A Codex seat, which takes its opening at launch and is in its turn until interrupted.
fn codex() -> Part {
    Part {
        client: Some("codex"),
        listed_after_ms: 1000,
        prompt_after_ms: NEVER,
        prompt: None,
        launch_line: None,
        resume_line: None,
        busy: true,
    }
}

impl Table {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("A scratch folder");
        std::fs::create_dir_all(dir.path().join("table.seats")).expect("A folder");
        std::fs::create_dir_all(dir.path().join("tmux")).expect("A folder");
        let table = Self { dir };
        sample::pack(table.dir.path(), &sample::situation());
        let situation = table.dir.path().join("situation.json");
        // The preparation is recorded beside the store, and the table's first run, which
        // reads nothing here, starts the rehearsal's scene in the store: before it, an
        // inspection of a seat fails, for it cannot know what passages to look for.
        for flag in ["--prepare-rehearsal", "--rehearsal"] {
            let ran = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
                .arg(flag)
                .arg(&situation)
                .arg("--store")
                .arg(table.store())
                .env("XDG_DATA_HOME", table.dir.path())
                .stdin(Stdio::null())
                .output()
                .expect("The table runs");
            assert!(
                ran.status.success(),
                "The table failed with {flag}:\n{}",
                String::from_utf8_lossy(&ran.stderr)
            );
        }
        table
    }

    /// The name the table gives `seat` in its launch file: the GM's, or its PC's.
    fn name(seat: &str) -> String {
        if seat == "gm" {
            return "the GM".to_owned();
        }
        sample::situation()["pcs"]
            .as_array()
            .expect("The PCs")
            .iter()
            .find(|pc| pc["seat"] == seat)
            .map_or_else(
                || seat.to_owned(),
                |pc| pc["name"].as_str().expect("A name").to_owned(),
            )
    }

    fn store(&self) -> PathBuf {
        self.dir.path().join("table.sqlite")
    }

    fn folder(&self, seat: &str, epoch: u32) -> PathBuf {
        self.dir
            .path()
            .join("table.seats")
            .join(format!("{seat}-{epoch}"))
    }

    fn record(&self, seat: &str, epoch: u32) -> PathBuf {
        campaign_table::boundary::record_path(&self.folder(seat, epoch))
    }

    /// Write `seat`'s launch file for controller `epoch`, as the table names it, at once.
    fn hand_over(&self, seat: &str, epoch: u32, part: Part) {
        let launch = json!({
            "socket": self.dir.path().join("table.sock"),
            "credential": CREDENTIAL,
            "role": if seat == "gm" { "gm" } else { "pc" },
            "seat": Self::name(seat),
            "client": part.client,
            "folder": self.folder(seat, epoch),
            "fake": {
                "record": self.record(seat, epoch),
                "listed_after_ms": part.listed_after_ms,
                "prompt_after_ms": part.prompt_after_ms,
                "prompt": part.prompt,
                "busy": part.busy,
            },
        });
        let file = self.dir.path().join(format!("table.{seat}.{epoch}.seat"));
        // The fake launcher shows these before it reads anything else.
        for (mode, line) in [("launch", part.launch_line), ("resume", part.resume_line)] {
            if let Some(line) = line {
                std::fs::write(
                    file.with_extension(format!("{mode}.line")),
                    format!("{line}\n"),
                )
                .expect("Written");
            }
        }
        let written = file.with_extension("new");
        std::fs::write(&written, launch.to_string()).expect("Written");
        std::fs::rename(&written, &file).expect("Renamed");
    }

    /// Start the script with `args` and this table's store, its tmux servers in this
    /// scratch folder, and the fake launcher.
    fn start(&self, args: &[&str]) -> Run {
        let printed = tempfile::NamedTempFile::new_in(self.dir.path()).expect("A file");
        let out = || printed.as_file().try_clone().expect("A handle");
        let child =
            Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/seat-windows"))
                .args(args)
                .arg("--store")
                .arg(self.store())
                .env(
                    "CAMPAIGN_SEAT",
                    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-campaign-seat"),
                )
                .env(
                    "CAMPAIGN_SEAT_INSPECTOR",
                    env!("CARGO_BIN_EXE_campaign-seat"),
                )
                .env("TMUX_TMPDIR", self.dir.path().join("tmux"))
                .env("XDG_DATA_HOME", self.dir.path())
                .env_remove("TMUX")
                .stdin(Stdio::null())
                .stdout(out())
                .stderr(out())
                .spawn()
                .expect("The script starts");
        Run { child, printed }
    }

    /// Run the script with `args` until it ends, require that it succeeded, and return what
    /// it printed.
    fn run(&self, args: &[&str]) -> String {
        self.start(args).succeeds()
    }

    /// What the fake launcher logged for `seat`'s controller `epoch`, started with `mode`
    /// (`launch` or `resume`); `None` when it never started.
    fn log(&self, seat: &str, epoch: u32, mode: &str) -> Option<String> {
        std::fs::read_to_string(
            self.dir
                .path()
                .join(format!("table.{seat}.{epoch}.{mode}.log")),
        )
        .ok()
    }

    /// The lines typed into `seat`'s window, each with whether the seat was ready for it.
    fn typed(&self, seat: &str, epoch: u32, mode: &str) -> Vec<String> {
        let log = self
            .log(seat, epoch, mode)
            .unwrap_or_else(|| panic!("{seat}'s {mode} of controller {epoch} never started"));
        log.lines()
            .filter(|line| line.starts_with("typed "))
            .map(str::to_owned)
            .collect()
    }

    /// The tmux servers the script started, by socket.
    fn servers(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for folder in std::fs::read_dir(self.dir.path().join("tmux")).expect("The folder") {
            for socket in std::fs::read_dir(folder.expect("An entry").path()).expect("A folder") {
                found.push(socket.expect("An entry").path());
            }
        }
        found
    }

    /// The one tmux server the script started for this table.
    fn server(&self) -> PathBuf {
        let servers = self.servers();
        assert_eq!(servers.len(), 1, "One tmux server, not {servers:?}");
        servers.into_iter().next().expect("One")
    }

    /// The names of the windows open on the table's tmux server; none once it has ended.
    fn windows(&self) -> Vec<String> {
        let listed = Command::new("tmux")
            .arg("-S")
            .arg(self.server())
            .args(["list-windows", "-a", "-F", "#{window_name}"])
            .stderr(Stdio::null())
            .output()
            .expect("tmux runs");
        let mut names: Vec<String> = String::from_utf8_lossy(&listed.stdout)
            .lines()
            .map(str::to_owned)
            .collect();
        names.sort();
        names
    }

    /// Whether the table's tmux server still runs.
    fn serving(&self) -> bool {
        self.servers().iter().any(|socket| {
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
}

impl Drop for Table {
    /// End this table's tmux servers, whatever the test left running.
    fn drop(&mut self) {
        for socket in self.servers() {
            let _ = Command::new("tmux")
                .arg("-S")
                .arg(&socket)
                .arg("kill-server")
                .stderr(Stdio::null())
                .status();
        }
    }
}

/// A run of the script, and the file that keeps what it prints.
struct Run {
    child: Child,
    printed: tempfile::NamedTempFile,
}

impl Run {
    /// Wait for the run to end, require that it succeeded, and return what it printed.
    fn succeeds(self) -> String {
        let (status, printed) = self.ends();
        assert!(status.success(), "The script failed ({status}):\n{printed}");
        printed
    }

    /// Wait for the run to end, and return how it ended and what it printed. It never shows
    /// a seat's credential.
    fn ends(mut self) -> (ExitStatus, String) {
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self.child.try_wait().expect("A status") {
                break status;
            }
            if start.elapsed() > Duration::from_secs(90) {
                let _ = self.child.kill();
                panic!("The script did not end:\n{}", self.printed());
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let printed = self.printed();
        assert!(
            !printed.contains(CREDENTIAL),
            "The script showed a seat's credential:\n{printed}"
        );
        (status, printed)
    }

    fn printed(&self) -> String {
        std::fs::read_to_string(self.printed.path()).unwrap_or_default()
    }
}

/// The process ids the fake launcher logged for one session.
fn pids(log: &str) -> Vec<u32> {
    log.lines()
        .filter_map(|line| line.strip_prefix("pid "))
        .map(|pid| pid.parse().expect("A process id"))
        .collect()
}

/// The line the script prints when `seat`'s inspection after its first call passed.
fn passed(seat: &str) -> String {
    format!("seat-windows: {seat}'s inspection after its first call passed.\n")
}

/// Require that `printed` says `line` once, and return where.
fn says_once(printed: &str, line: &str) -> usize {
    assert_eq!(
        printed.matches(line).count(),
        1,
        "Not once {line:?} in:\n{printed}"
    );
    printed.find(line).expect("Said")
}

fn ended(pid: u32) -> bool {
    !Path::new(&format!("/proc/{pid}")).exists()
}

#[test]
#[ignore = "needs tmux and jq; run with `cargo test -p campaign-table --test seat_windows -- --ignored`"]
fn open_types_each_launchers_line_once_its_seat_is_ready() {
    let table = Table::new();
    // The GM's client shows its prompt two seconds before its seat server lists its tools.
    table.hand_over("gm", 1, claude(3000, 1000, "Fake opening for the GM"));
    // Garrow's lists its tools two seconds before its client shows its prompt. Its first
    // controller was Codex; it is now handed over to Claude Code.
    table.hand_over("garrow", 1, codex());
    table.hand_over("garrow", 2, claude(1000, 3000, "Fake opening for Garrow"));
    // Codex takes its opening at launch: no line to type.
    table.hand_over("ilse", 1, codex());
    // A stand-in driven by hand has no client and no window.
    table.hand_over(
        "pc4",
        1,
        Part {
            client: None,
            ..claude(0, 0, "Never shown")
        },
    );

    let printed = table.run(&["open"]);
    assert_eq!(table.windows(), ["garrow", "gm", "ilse"]);
    let server = table.server();
    let name = server.file_name().unwrap().to_string_lossy();
    assert!(
        printed.contains(&format!("tmux -L {name} attach")),
        "The script did not say how to watch the windows:\n{printed}"
    );

    // A line typed twice would reach the window by now.
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(
        table.typed("gm", 1, "launch"),
        ["typed when ready: Fake opening for the GM"]
    );
    assert_eq!(
        table.typed("garrow", 2, "launch"),
        ["typed when ready: Fake opening for Garrow"]
    );
    assert_eq!(table.typed("ilse", 1, "launch"), Vec::<String>::new());
    assert_eq!(table.log("garrow", 1, "launch"), None);
    assert_eq!(table.log("pc4", 1, "launch"), None);
}

#[test]
#[ignore = "needs tmux and jq; run with `cargo test -p campaign-table --test seat_windows -- --ignored`"]
fn open_inspects_each_seat_once_its_session_has_first_called_the_table() {
    let table = Table::new();
    // Garrow's session calls the table two seconds before its client shows its prompt.
    table.hand_over("garrow", 1, claude(1000, 3000, "Fake opening for Garrow"));
    table.hand_over("ilse", 1, codex());

    let printed = table.run(&["open"]);
    let garrow = says_once(&printed, &passed("garrow"));
    says_once(&printed, &passed("ilse"));
    // An inspection run before the first call finds no record, and fails.
    assert!(
        garrow < says_once(&printed, "seat-windows: garrow is up; typed: "),
        "Garrow was inspected only once ready:\n{printed}"
    );
    table.run(&["close"]);
}

#[test]
#[ignore = "needs tmux and jq; run with `cargo test -p campaign-table --test seat_windows -- --ignored`"]
fn open_says_to_stop_the_run_when_a_seats_inspection_fails() {
    let table = Table::new();
    table.hand_over("garrow", 1, claude(1000, 500, "Fake opening for Garrow"));
    table.hand_over("ilse", 1, codex());
    // Garrow's seat was told a passage of Maren's dossier.
    let passage = &section(&document("players/maren-esk.md"), "## Private history")[0];
    let told = json!({"sent": {"jsonrpc": "2.0", "id": 99, "result": {"content":
        [{"type": "text", "text": passage}]}}});
    std::fs::write(table.record("garrow", 1), format!("{told}\n")).expect("Written");

    let (status, printed) = table.start(&["open"]).ends();
    assert!(!status.success(), "The script passed:\n{printed}");
    says_once(
        &printed,
        "seat-windows: garrow's inspection after its first call failed: stop the run, as \
         \"What stops the run\" in docs/runbooks/free-play-rehearsal.md says.",
    );
    says_once(&printed, &passed("ilse"));
    // The report, which names the passage's position, stays with the inspection.
    assert!(!printed.contains("dossier, passage"), "{printed}");
    assert!(!support::holds(&printed, passage), "{printed}");
    table.run(&["close"]);
}

#[test]
#[ignore = "needs tmux and jq; run with `cargo test -p campaign-table --test seat_windows -- --ignored`"]
fn close_quits_every_client_with_ctrl_c_twice_and_ends_its_server() {
    let table = Table::new();
    // Named seats are waited for: their launch files appear once the table has started.
    let opening = table.start(&["open", "gm", "ilse"]);
    std::thread::sleep(Duration::from_secs(1));
    table.hand_over("gm", 1, claude(500, 500, "Fake opening for the GM"));
    table.hand_over("ilse", 1, codex());
    opening.succeeds();
    assert_eq!(table.windows(), ["gm", "ilse"]);

    table.run(&["close"]);
    let gm = table
        .log("gm", 1, "launch")
        .expect("The GM's window started");
    assert!(
        gm.ends_with("typed when ready: Fake opening for the GM\nclosed by Ctrl-C\n"),
        "The GM's client was not closed with Ctrl-C:\n{gm}"
    );
    // Codex was still in its turn: the first Ctrl-C only ended it.
    let ilse = table
        .log("ilse", 1, "launch")
        .expect("Ilse's window started");
    assert!(
        ilse.ends_with("turn interrupted\nclosed by Ctrl-C\n"),
        "Ilse's client was not closed with Ctrl-C:\n{ilse}"
    );
    assert!(!table.serving(), "The table's tmux server still runs");
    for pid in pids(&gm).into_iter().chain(pids(&ilse)) {
        assert!(ended(pid), "Process {pid} still runs");
    }
}

#[test]
#[ignore = "needs tmux and jq; run with `cargo test -p campaign-table --test seat_windows -- --ignored`"]
fn swap_closes_a_seats_window_and_opens_its_new_controllers() {
    let table = Table::new();
    table.hand_over("garrow", 1, claude(500, 500, "Fake opening for Garrow"));
    table.hand_over("gm", 1, claude(500, 500, "Fake opening for the GM"));
    table.run(&["open"]);

    // The swap waits for the launch file `/hand-over garrow=claude` writes.
    let swapping = table.start(&["swap", "garrow"]);
    std::thread::sleep(Duration::from_secs(1));
    table.hand_over(
        "garrow",
        2,
        claude(1000, 2500, "Fake opening for Garrow's second controller"),
    );
    let swapped = swapping.succeeds();
    // The new controller's session is inspected; the GM's is not inspected again.
    says_once(&swapped, &passed("garrow"));
    assert!(!swapped.contains("gm's inspection"), "{swapped}");

    let first = table
        .log("garrow", 1, "launch")
        .expect("Garrow's first window");
    assert!(
        first.ends_with("typed when ready: Fake opening for Garrow\nclosed by Ctrl-C\n"),
        "Garrow's first client was not closed with Ctrl-C:\n{first}"
    );
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(
        table.typed("garrow", 2, "launch"),
        ["typed when ready: Fake opening for Garrow's second controller"]
    );
    assert_eq!(table.windows(), ["garrow", "gm"]);
    let gm = table.log("gm", 1, "launch").expect("The GM's window");
    assert!(
        !gm.contains("closed"),
        "The swap closed another seat's window:\n{gm}"
    );
    table.run(&["close"]);
}

#[test]
#[ignore = "needs tmux and jq; run with `cargo test -p campaign-table --test seat_windows -- --ignored`"]
fn resume_types_each_line_once_its_session_lists_its_tools_again() {
    let table = Table::new();
    // Each seat's server listed its tools to the session that stopped.
    let earlier = "{\"session\":1}\n\
                   {\"received\":{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}}\n";
    // The GM's client shows its prompt two seconds before its server lists its tools.
    table.hand_over(
        "gm",
        1,
        Part {
            resume_line: Some("Fake return for the GM"),
            ..claude(3000, 1000, "Never typed")
        },
    );
    std::fs::write(table.record("gm", 1), earlier).expect("Written");
    // A resumed Codex session starts idle too, with its own prompt.
    table.hand_over(
        "ilse",
        1,
        Part {
            listed_after_ms: 1000,
            prompt_after_ms: 3000,
            prompt: Some("›"),
            resume_line: Some("Fake return for Ilse"),
            busy: false,
            ..codex()
        },
    );
    std::fs::write(table.record("ilse", 1), earlier).expect("Written");

    let printed = table.run(&["open", "--resume"]);
    says_once(&printed, &passed("gm"));
    says_once(&printed, &passed("ilse"));
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(
        table.typed("gm", 1, "resume"),
        ["typed when ready: Fake return for the GM"]
    );
    assert_eq!(
        table.typed("ilse", 1, "resume"),
        ["typed when ready: Fake return for Ilse"]
    );
    assert_eq!(table.log("gm", 1, "launch"), None);
    table.run(&["close"]);
}
