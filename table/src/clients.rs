//! The seats' clients in terminals: each handed-over seat's client runs in a window of a
//! `tmux` server of its table's own, never the owner's or another table's.
//! `unfolded-client-terminals` opens the windows, types to the clients, hears whether they
//! arrive and closes them; its rustdoc says how. Here are the table's own parts, whichever
//! holds the windows, a sitting (`campaign`) or `scripts/seat-windows`: a seat is found by
//! its launch file, its window runs `campaign-seat --launch FILE` or `--resume FILE`, and it
//! is inspected.
//!
//! **Going on or starting afresh.** A seat whose launcher has started a session under its
//! present controller, in the seat's folder of that controller's epoch, continues it
//! ([`start_of`]). Once a client is up, its holder may wait for its session's first call to
//! the table ([`Terminals::first_call`]): a launcher that ends first refused to continue the
//! session, or its client ended. A client still open and silent is left open.
//!
//! **Inspecting.** Once a seat's session has first called the table, its seat is inspected
//! with `campaign-seat --inspect FILE`; the report, which may name the party's seats and
//! passages, stays with that command, and the holder learns only whether it passed.

use crate::admission::Client;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
pub use unfolded_client_launch::Start;
use unfolded_client_terminals as shared;

/// What the launcher shows before the line to type into a client's window.
pub const MARKER: &str = "Type this line into its window: ";
/// How long a seat may take to start before its holder gives up on it.
pub const PATIENCE: Duration = Duration::from_secs(120);

/// The launcher's flag for a client that starts as `start` says.
pub fn flag(start: Start) -> &'static str {
    match start {
        Start::Fresh => "--launch",
        Start::Continued => "--resume",
    }
}

/// How the client of the seat whose launch file is `file` starts: its earlier session
/// continued, where the launcher has started one in the seat's folder, which is its present
/// controller's, named for the epoch as the file is; a fresh one otherwise.
pub fn start_of(file: &Path) -> Start {
    crate::bridge::Launch::read(file)
        .ok()
        .and_then(|launch| launch.folder)
        .map_or(Start::Fresh, |folder| {
            unfolded_client_launch::start_of(&folder)
        })
}

/// The terminals of one table's clients.
#[derive(Clone, Debug)]
pub struct Terminals {
    windows: shared::Terminals,
}

/// A seat's client whose window was opened, until it is up.
#[derive(Clone, Debug)]
pub struct Arriving {
    /// The seat, as its launch file is named.
    pub seat: String,
    /// The seat's launch file.
    pub file: PathBuf,
    client: shared::Arriving,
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

impl Heard {
    /// What `news` says of a seat's client. That it connected is told by the inspection of
    /// its seat instead ([`Terminals::arrive`]).
    fn of(news: shared::Heard) -> Self {
        match news {
            shared::Heard::Up(line) => Self::Up(line),
            shared::Heard::Called => Self::Called,
            shared::Heard::Ended => Self::EndedBeforeCalling,
            shared::Heard::NotReady(missing) => Self::NotReady(match missing {
                shared::Missing::Tools => "its seat server listed no tools",
                shared::Missing::Line => "the launcher showed no line to type",
                _ => "its client shows no prompt",
            }),
            _ => Self::Silent,
        }
    }
}

/// The client of the seat whose launch file is `file`, and the folder its sessions run in.
fn client_of(seat: &str, file: &Path) -> Result<(Client, PathBuf), String> {
    let launch = crate::bridge::Launch::read(file)?;
    let client = launch.client.ok_or_else(|| {
        format!("{seat} is handed over to a stand-in you drive by hand, not a client.")
    })?;
    Ok((client, launch.session_folder()?.to_owned()))
}

impl Terminals {
    /// The terminals of the clients of the table kept in `store`.
    pub fn of(store: &Path) -> Self {
        Self {
            windows: shared::Terminals::of(store),
        }
    }

    /// How the owner watches the windows.
    pub fn watching(&self) -> String {
        format!(
            "Watch the windows with: tmux -L {} attach\n(Ctrl-b n shows the next window, \
             Ctrl-b d leaves them running.)",
            self.windows.server()
        )
    }

    /// The seats with a window open.
    pub fn windows(&self) -> Vec<String> {
        self.windows.seats()
    }

    /// Whether `seat` has a window open.
    pub fn is_open(&self, seat: &str) -> bool {
        self.windows.is_open(seat)
    }

    /// The controller epoch that `seat`'s open window was started under, for which the
    /// folder of its sessions is named: `<seat>-<epoch>`.
    pub fn epoch(&self, seat: &str) -> Option<u64> {
        let folder = self.windows.folder(seat)?;
        let (_, epoch) = folder.file_name()?.to_str()?.rsplit_once('-')?;
        epoch.parse().ok()
    }

    /// Open a window for `seat`, whose launch file is `file`, running `launcher` as `start`
    /// says: its client, once its window is up, as `arrive` tells.
    pub fn open(
        &self,
        seat: &str,
        launcher: &Path,
        start: Start,
        file: &Path,
    ) -> Result<Arriving, String> {
        let (client, folder) = client_of(seat, file)?;
        let launcher: [OsString; 3] = [launcher.into(), flag(start).into(), file.into()];
        let client = self
            .windows
            .open(&shared::Window {
                seat,
                client,
                start,
                folder: &folder,
                launcher: &launcher,
                marker: MARKER,
            })
            .map_err(|why| format!("no window opened for {seat}: {why}."))?;
        Ok(Arriving {
            seat: seat.to_owned(),
            file: file.to_owned(),
            client,
        })
    }

    /// Type `line` into `seat`'s client, `client`, whose launch file is `file`: the client as
    /// it comes back, for [`Terminals::first_call`], from now. `None` where its window has
    /// closed.
    pub fn wake(&self, seat: &str, client: Client, file: &Path, line: &str) -> Option<Arriving> {
        Some(Arriving {
            seat: seat.to_owned(),
            file: file.to_owned(),
            client: self.windows.wake(seat, client, line)?,
        })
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
        self.windows
            .arrive(&arriving.client, patience, stopped, &mut |news| {
                heard(match news {
                    shared::Heard::Connected => {
                        Heard::Inspected(inspect(inspector, &arriving.file))
                    }
                    news => Heard::of(news),
                });
            });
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
        self.windows
            .first_call(&arriving.client, patience, stopped, &mut |news| {
                heard(Heard::of(news));
            });
    }

    /// Whether `seat`'s client, `client`, waits at its prompt.
    pub fn idle(&self, seat: &str, client: Client) -> bool {
        self.windows.is_idle(seat, client)
    }

    /// Quit the clients of `seats` as the owner would: the seats whose windows were still
    /// open after that, and were ended with their clients.
    pub fn close(&self, seats: &[String]) -> Vec<String> {
        self.windows.close(seats)
    }

    /// End the server, and every window still on it.
    pub fn end(&self) {
        self.windows.end();
    }
}

/// The controller epoch a launch file is named for: `<table>.<seat>.<epoch>.seat`.
pub fn epoch_of(file: &Path) -> u64 {
    file.file_stem()
        .and_then(|stem| stem.to_string_lossy().rsplit('.').next()?.parse().ok())
        .unwrap_or(0)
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
