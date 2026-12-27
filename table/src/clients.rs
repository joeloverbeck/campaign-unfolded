//! The seats' clients in terminals: each handed-over seat's client runs in a window of a
//! `tmux` server of its table's own, never the owner's or another table's. This is the one
//! implementation for opening a client, typing to it, inspecting its seat and closing it,
//! whichever holds it: a sitting (`campaign`) or `scripts/seat-windows`.
//!
//! **Opening.** A window runs the launcher, `campaign-seat --launch FILE` or `--resume
//! FILE`, with the seat's launch file, as the owner would by hand, so every check, profile
//! and isolation rule of admission holds. The launcher waits until the window's output is
//! piped to a file that keeps the line it shows to type, however the client redraws.
//!
//! **Typing.** Where the launcher shows a line to type into the client's window, it is
//! typed once, after the seat's server has listed its tools and the client shows its
//! prompt: Claude Code starts idle and every resumed session does; a fresh Codex takes its
//! opening at launch, and has none to type (`Session::typed`).
//!
//! **Going on or starting afresh.** A seat whose launcher has started a session under its
//! present controller, in the seat's folder of that controller's epoch, continues it
//! ([`Start::of`]). Once a client is up, its holder may wait for its session's first call
//! to the table ([`Terminals::first_call`]): a launcher that ends first refused to continue
//! the session, or its client ended. Claude Code 2.1.358's program holds the words "No
//! conversation found to continue", for `--continue` in a folder with none; Codex 0.180.0's
//! source (`codex-rs/tui/src/lib.rs` at `rust-v0.180.0`) starts a fresh conversation for
//! `resume --last` when the folder holds none, and ends only when it cannot look. Neither
//! was run here; the first live run of a sitting shows what each does. A client still open
//! and silent is left open.
//!
//! **Inspecting.** Once a seat's session has first called the table, its seat is inspected
//! with `campaign-seat --inspect FILE`; the report, which may name the party's seats and
//! passages, stays with that command, and the holder learns only whether it passed.
//!
//! **Closing.** Each client is quit as the owner would, with Ctrl-C twice, 0.3 seconds
//! apart, and twice again for one still running: a client in its turn takes the first
//! Ctrl-C to end the turn. A window still open after that is ended, and its client with
//! it.
//!
//! **The server's name** is `seats-<table>-<8 hex digits>`: the store's file name without
//! its extension, each character other than a letter, a digit, `_` or `-` made `-`, and
//! the start of the SHA-256 of the store's resolved path. So the server a table's clients
//! ran on can be found again from its store alone, and no other is touched.

use crate::admission::Client;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use unfolded_tool_server::Record;

/// What the launcher shows before the line to type into a client's window.
pub const MARKER: &str = "Type this line into its window: ";
/// How long a seat may take to start before its holder gives up on it.
pub const PATIENCE: Duration = Duration::from_secs(120);
/// The tmux session that holds the seats' windows.
const SESSION: &str = "seats";
/// How often a seat's start is looked at.
const LOOK: Duration = Duration::from_millis(200);
/// How long a client's screen stays the same while it waits at its prompt, for [`Terminals::idle`].
const STILL: Duration = Duration::from_secs(1);

/// The `tmux` server of one table's clients.
#[derive(Clone, Debug)]
pub struct Terminals {
    server: String,
}

/// How a seat's client is started: a fresh session, or its earlier one continued.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Fresh,
    Resumed,
}

impl Start {
    /// The launcher's flag for it.
    pub fn flag(self) -> &'static str {
        match self {
            Self::Fresh => "--launch",
            Self::Resumed => "--resume",
        }
    }

    /// How the client of the seat whose launch file is `file` starts: its earlier session
    /// continued, where the launcher has started one in the seat's folder, which is its
    /// present controller's, named for the epoch as the file is; a fresh one otherwise.
    pub fn of(file: &Path) -> Self {
        let started = crate::bridge::Launch::read(file)
            .ok()
            .and_then(|launch| launch.folder)
            .is_some_and(|folder| Record::of(&folder).started_path().exists());
        if started { Self::Resumed } else { Self::Fresh }
    }
}

/// A seat's client whose window was opened, until it is up.
#[derive(Clone, Debug)]
pub struct Arriving {
    /// The seat, as its launch file is named.
    pub seat: String,
    pub client: Client,
    /// The seat's launch file.
    pub file: PathBuf,
    /// The seat server's record of its sessions.
    record: PathBuf,
    /// How many `tools/list` requests the record held before the window opened.
    before: usize,
    /// How many `tools/call` requests the record held before the window opened.
    calls: usize,
    /// When the window opened.
    opened: Instant,
    /// The file that keeps the line the launcher showed.
    kept: PathBuf,
    /// Whether the launcher shows a line to type.
    typed: bool,
}

/// What became of a seat's client as it started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Its session first called the table, and its seat was inspected: whether the
    /// inspection passed.
    Inspected(bool),
    /// It is up: the line typed into its window, or none where it took its opening at
    /// launch.
    Up(Option<String>),
    /// Its launcher ended before its session first called the table: it refused to
    /// continue the session, or its client ended.
    EndedBeforeCalling,
    /// It was not ready in time: what was missing. Its window stays open.
    NotReady(&'static str),
    /// Once up, its session first called the table.
    Called,
    /// Once up, it is open but its session had not called the table in time, as a client
    /// at a usage limit is. Its window stays open.
    Silent,
}

impl Terminals {
    /// The server of the clients of the table kept in `store`.
    pub fn of(store: &Path) -> Self {
        let store = resolved(store);
        let name = store
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        // A name with a dot after its first character loses its last extension.
        let table = match name.rfind('.') {
            Some(dot) if dot > 0 => &name[..dot],
            _ => name.as_str(),
        };
        let table: String = table
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let digest = {
            use sha2::{Digest, Sha256};
            let digest = Sha256::digest(store.as_os_str().as_encoded_bytes());
            digest
                .iter()
                .take(4)
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };
        Self {
            server: format!("seats-{table}-{digest}"),
        }
    }

    /// The server's name, as `tmux -L` takes it.
    pub fn server(&self) -> &str {
        &self.server
    }

    /// How the owner watches the windows.
    pub fn watching(&self) -> String {
        format!(
            "Watch the windows with: tmux -L {}\n(Ctrl-b n shows the next window, Ctrl-b d \
             leaves them running.)",
            self.attach()
        )
    }

    /// The arguments after `tmux -L` that attach to the windows.
    fn attach(&self) -> String {
        format!("{} attach", self.server)
    }

    fn tmux(&self) -> Command {
        let mut tmux = Command::new("tmux");
        tmux.args(["-u", "-L", &self.server, "-f", "/dev/null"])
            .stdin(Stdio::null());
        tmux
    }

    /// Run tmux with `args`: what it printed, if it succeeded.
    fn run(&self, args: &[&str]) -> Option<String> {
        let out = self.tmux().args(args).stderr(Stdio::null()).output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// The seats with a window open.
    pub fn windows(&self) -> Vec<String> {
        self.run(&[
            "list-windows",
            "-t",
            &format!("={SESSION}"),
            "-F",
            "#{window_name}",
        ])
        .map(|names| names.lines().map(str::to_owned).collect())
        .unwrap_or_default()
    }

    /// Whether `seat` has a window open.
    pub fn is_open(&self, seat: &str) -> bool {
        self.windows().iter().any(|name| name == seat)
    }

    /// The controller epoch of the launch file `seat`'s open window was started with.
    pub fn epoch(&self, seat: &str) -> Option<u64> {
        self.run(&["show-options", "-w", "-v", "-t", &target(seat), "@epoch"])?
            .trim()
            .parse()
            .ok()
    }

    /// Open a window for `seat`, whose launch file is `file`, running `launcher` as
    /// `start` says: its client, once its window is up, as `arrive` tells. `captures` is a
    /// folder of the holder's own for the lines the launchers show.
    pub fn open(
        &self,
        seat: &str,
        launcher: &Path,
        start: Start,
        file: &Path,
        captures: &Path,
    ) -> Result<Arriving, String> {
        let kept = captures.join(seat);
        let mut arriving = Self::arriving(seat, file, kept.clone())?;
        // A line an earlier start of the seat showed is not this one's.
        let _ = std::fs::remove_file(&kept);
        self.start_window(seat, launcher, start, file, &kept)?;
        arriving.typed = arriving.client == Client::ClaudeCode || start == Start::Resumed;
        Ok(arriving)
    }

    /// `seat`'s client, whose launch file is `file` and whose window is still open, as it
    /// comes back once the returning line is typed into it again: for
    /// [`Terminals::first_call`], from now.
    pub fn returning(&self, seat: &str, file: &Path) -> Result<Arriving, String> {
        Self::arriving(seat, file, PathBuf::new())
    }

    /// `seat`'s client, whose launch file is `file`, as it arrives from now, with the line
    /// its launcher shows kept in `kept`.
    fn arriving(seat: &str, file: &Path, kept: PathBuf) -> Result<Arriving, String> {
        let text = std::fs::read_to_string(file)
            .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        let launch: serde_json::Value = serde_json::from_str(&text)
            .map_err(|_| format!("{} is not a seat's launch file", file.display()))?;
        let client = launch["client"]
            .as_str()
            .and_then(Client::named)
            .ok_or_else(|| {
                format!("{seat} is handed over to a stand-in you drive by hand, not a client.")
            })?;
        let folder = launch["folder"]
            .as_str()
            .ok_or_else(|| format!("{} names no folder for the seat", file.display()))?;
        let record = crate::boundary::record_path(Path::new(folder));
        Ok(Arriving {
            seat: seat.to_owned(),
            client,
            file: file.to_owned(),
            before: counted(&record, b"tools/list"),
            calls: counted(&record, b"tools/call"),
            record,
            opened: Instant::now(),
            kept,
            typed: true,
        })
    }

    /// Start `seat`'s window running `launcher` with its launch file. The launcher waits
    /// until the window's output is piped to `kept`, which keeps the line to type and only
    /// that line.
    fn start_window(
        &self,
        seat: &str,
        launcher: &Path,
        start: Start,
        file: &Path,
        kept: &Path,
    ) -> Result<(), String> {
        let gate = format!("seat-windows-{}-{seat}", std::process::id());
        let launcher = launcher.to_string_lossy();
        let file_text = file.to_string_lossy();
        let run = [
            "sh",
            "-c",
            "tmux wait-for \"$0\" && exec \"$@\"",
            &gate,
            &launcher,
            start.flag(),
            &file_text,
        ];
        let opened = if self
            .run(&["has-session", "-t", &format!("={SESSION}")])
            .is_some()
        {
            let mut args = vec!["new-window", "-d", "-t", "=seats:", "-n", seat, "--"];
            args.extend(run);
            self.run(&args)
        } else {
            let mut args = vec![
                "new-session",
                "-d",
                "-s",
                SESSION,
                "-n",
                seat,
                "-x",
                "200",
                "-y",
                "50",
                "--",
            ];
            args.extend(run);
            self.run(&args)
        };
        if opened.is_none() {
            return Err(format!("tmux could not open a window for {seat}."));
        }
        let epoch = epoch_of(file).to_string();
        self.run(&["set-option", "-w", "-t", &target(seat), "@epoch", &epoch]);
        let pipe = format!(
            "exec grep -a -m 1 -F {} > {}",
            quoted(MARKER),
            quoted(&kept.to_string_lossy())
        );
        self.run(&["pipe-pane", "-t", &target(seat), &pipe]);
        self.run(&["wait-for", "-S", &gate]);
        Ok(())
    }

    /// Wait until `arriving`'s client is ready, then type the launcher's line into its
    /// window once. Its seat is inspected with `inspector` as soon as its session has first
    /// called the table, ready or not. What becomes of it is told to `heard`, ending with
    /// it up, its launcher ended, or it not ready within `patience`. Once `stopped` says
    /// so, it gives up and tells nothing more.
    pub fn arrive(
        &self,
        arriving: &Arriving,
        inspector: &Path,
        patience: Duration,
        stopped: &dyn Fn() -> bool,
        heard: &mut dyn FnMut(Heard),
    ) {
        let seat = arriving.seat.as_str();
        let started = Instant::now();
        let mut inspected = false;
        let ready = |kept: &Path| {
            std::fs::metadata(kept).is_ok_and(|meta| meta.len() > 0)
                && self.prompt_shown(seat, arriving.client)
        };
        loop {
            if stopped() {
                return;
            }
            if counted(&arriving.record, b"tools/list") > arriving.before {
                if !inspected {
                    inspected = true;
                    heard(Heard::Inspected(inspect(inspector, &arriving.file)));
                }
                if !arriving.typed || ready(&arriving.kept) {
                    break;
                }
            }
            if stopped() {
                return;
            }
            if !self.is_open(seat) {
                heard(Heard::EndedBeforeCalling);
                return;
            }
            if started.elapsed() >= patience {
                let missing = if counted(&arriving.record, b"tools/list") <= arriving.before {
                    "its seat server listed no tools"
                } else if std::fs::metadata(&arriving.kept).map_or(true, |meta| meta.len() == 0) {
                    "the launcher showed no line to type"
                } else {
                    "its client shows no prompt"
                };
                heard(Heard::NotReady(missing));
                return;
            }
            std::thread::sleep(LOOK);
        }
        self.run(&["pipe-pane", "-t", &target(seat)]);
        if !arriving.typed {
            heard(Heard::Up(None));
            return;
        }
        let shown = std::fs::read_to_string(&arriving.kept).unwrap_or_default();
        let shown = shown.trim_end_matches('\n');
        let line = shown.split_once(MARKER).map_or(shown, |(_, line)| line);
        let line = line.strip_suffix('\r').unwrap_or(line).to_owned();
        self.type_line(seat, &line);
        heard(Heard::Up(Some(line)));
    }

    /// Once `arriving`'s client is up, wait for its session's first call to the table, and
    /// tell `heard` what came first: that call, its launcher's end, or `patience` passing
    /// since its window opened, its window left open. Once `stopped` says so, it gives up
    /// and tells nothing.
    pub fn first_call(
        &self,
        arriving: &Arriving,
        patience: Duration,
        stopped: &dyn Fn() -> bool,
        heard: &mut dyn FnMut(Heard),
    ) {
        loop {
            if stopped() {
                return;
            }
            if counted(&arriving.record, b"tools/call") > arriving.calls {
                heard(Heard::Called);
                return;
            }
            if !self.is_open(&arriving.seat) {
                heard(Heard::EndedBeforeCalling);
                return;
            }
            if arriving.opened.elapsed() >= patience {
                heard(Heard::Silent);
                return;
            }
            std::thread::sleep(LOOK);
        }
    }

    /// Type `line` into `seat`'s window, then Enter.
    pub fn type_line(&self, seat: &str, line: &str) {
        self.run(&["send-keys", "-t", &target(seat), "-l", "--", line]);
        // As the stand-in checks do: Claude Code takes text and Enter that arrive together
        // as a paste, and does not send it.
        std::thread::sleep(Duration::from_millis(500));
        self.run(&["send-keys", "-t", &target(seat), "Enter"]);
    }

    /// Whether `seat`'s client, `client`, shows its prompt.
    fn prompt_shown(&self, seat: &str, client: Client) -> bool {
        self.screen(seat)
            .is_some_and(|screen| shows_prompt(&screen, client))
    }

    /// What `seat`'s window shows.
    fn screen(&self, seat: &str) -> Option<String> {
        self.run(&["capture-pane", "-p", "-t", &target(seat)])
    }

    /// Whether `seat`'s client, `client`, waits at its prompt: it shows its prompt, and its
    /// screen stays the same for a moment, as a client at work, whose screen moves while
    /// it works, does not.
    pub fn idle(&self, seat: &str, client: Client) -> bool {
        let Some(before) = self
            .screen(seat)
            .filter(|screen| shows_prompt(screen, client))
        else {
            return false;
        };
        std::thread::sleep(STILL);
        self.screen(seat).is_some_and(|after| after == before)
    }

    /// Quit the clients of `seats` as the owner would: the seats whose windows were still
    /// open after that, and were ended with their clients.
    pub fn close(&self, seats: &[String]) -> Vec<String> {
        let mut closing: Vec<String> = seats.to_vec();
        for seconds in [3, 10] {
            for seat in &closing {
                self.run(&["send-keys", "-t", &target(seat), "C-c"]);
                std::thread::sleep(Duration::from_millis(300));
                self.run(&["send-keys", "-t", &target(seat), "C-c"]);
            }
            let deadline = Instant::now() + Duration::from_secs(seconds);
            loop {
                let open = self.windows();
                closing.retain(|seat| open.contains(seat));
                if closing.is_empty() || Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(LOOK);
            }
        }
        for seat in &closing {
            self.run(&["kill-window", "-t", &target(seat)]);
        }
        closing
    }

    /// End the server, and every window still on it.
    pub fn end(&self) {
        self.run(&["kill-server"]);
    }
}

/// Whether `screen` shows `client`'s prompt.
fn shows_prompt(screen: &str, client: Client) -> bool {
    match client {
        Client::ClaudeCode => screen.contains('❯'),
        Client::Codex => screen.contains('›') || screen.contains("Ask Codex"),
    }
}

/// The tmux target of `seat`'s window.
fn target(seat: &str) -> String {
    format!("={SESSION}:={seat}")
}

/// `text` as one word for `sh`.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The controller epoch a launch file is named for: `<table>.<seat>.<epoch>.seat`.
pub fn epoch_of(file: &Path) -> u64 {
    file.file_stem()
        .and_then(|stem| stem.to_string_lossy().rsplit('.').next()?.parse().ok())
        .unwrap_or(0)
}

/// How many lines of the seat server's record `record` hold a request of `method`, such as
/// `tools/list`: none when there is no record.
fn counted(record: &Path, method: &[u8]) -> usize {
    std::fs::read(record).map_or(0, |bytes| {
        bytes
            .split(|byte| *byte == b'\n')
            .filter(|line| line.windows(method.len()).any(|word| word == method))
            .count()
    })
}

/// Whether the inspection of the seat whose launch file is `file`, by `inspector`, passed.
fn inspect(inspector: &Path, file: &Path) -> bool {
    Command::new(inspector)
        .arg("--inspect")
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// `path` made absolute with every link in it that exists followed, as `realpath -m`
/// gives it.
fn resolved(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    if let Ok(real) = std::fs::canonicalize(&absolute) {
        return real;
    }
    match (absolute.parent(), absolute.file_name()) {
        (Some(parent), Some(name)) => resolved(parent).join(name),
        _ => absolute,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tables_server_is_named_from_its_store_as_seat_windows_has_named_it() {
        // `printf %s /data/campaign-unfolded/free-play.sqlite | sha256sum | cut -c1-8`
        assert_eq!(
            Terminals::of(Path::new("/data/campaign-unfolded/free-play.sqlite")).server(),
            "seats-free-play-56c1709d"
        );
        assert_eq!(
            Terminals::of(Path::new("/data/my table.v2.sqlite")).server(),
            "seats-my-table-v2-ee090670"
        );
    }
}
