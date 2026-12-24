//! The sitting's supervisor: what `campaign` starts beside the running table and closes
//! when the owner leaves. It holds the owner's window and every handed-over seat's client,
//! each in its terminal on the table's own `tmux` server ([`crate::clients`]), and hears
//! what becomes of them, and the signals that end a sitting, on threads of their own,
//! which wake the running table ([`crate::Running::sit`]).
//!
//! **Leaving.** "Leave for now" in the window's panel closes the window, and closing the
//! window is the same act. So is the end of the terminal's input, an interrupt, the
//! terminal's hang-up, a stop signal, and a window that fails. Each answers the held waits
//! at once, as when any table closes, so no seat is told that the owner left
//! ([`crate::Running::sit`]); then it closes the window if it still runs and ends every
//! client as `scripts/seat-windows close` does, while the table goes on answering the
//! seats' requests, each recorded whole or not at all; and the table stops. What the window
//! keeps, the drafts, the journal and how far the conversation was read, it saves as the
//! owner goes, so a window that fails loses none of it.
//!
//! **Going on or starting afresh.** Each seat's client continues its earlier session under
//! the seat's present controller, where it has one ([`Start::of`]). One whose launcher
//! ends before its session calls the table, as when it refuses to continue, gets one fresh
//! session, which the table brings up to date when it calls; a fresh session that does the
//! same gets nothing more. A client still open that has not called the table in time is
//! left open: the owner is told how to look at it. Nothing retries by itself.
//!
//! **Where each seat stands.** The supervisor keeps, for the owner's window alone, whether
//! each seat whose client it started is arriving, at the table or missing
//! ([`Presence`]), and tells the table, which tells the window and no seat. A seat is
//! arriving from the moment its client is started until its session first calls the table.
//! It is missing when its client ended, its session stopped waiting, or it did not arrive.
//! Nothing of this is stored: it starts again with each sitting.
//!
//! **Bringing a seat back.** The owner asks from the window's panel, and one press does the
//! least that can work. A client whose terminal is still open, as one whose session stopped
//! waiting is, gets the returning line typed again. One that ended is continued, or started
//! afresh, by the rule above. Its controller and epoch stay the same, so its open work waits
//! for it. Until its session calls the table, the seat is on its way back; a return that
//! fails says so, and the terminal says why, and nothing more is started for it.
//!
//! **Coming back after a sitting that was killed.** The window ends with the command,
//! however it ends ([`Windowing::in_a_sitting`]); the clients do not. The next start of
//! the table ends what its own `tmux` server still runs before its clients start
//! ([`Supervisor::end_what_was_left`]), and touches no other server.
//!
//! **A failed inspection stops the sitting.** Once a seat's inspection after its first call
//! fails, every seat's client is closed at once, as leaving closes them, and the table ends
//! every session as it does when it closes, so no seat learns why. The window stays open
//! with what it shows, told only that the sitting has stopped and that the terminal holds
//! the report; the owner reads on, and closing it leaves as ever.
//!
//! **Changing who plays a seat.** The sitting's terminal takes the console's commands for
//! it. Handing a seat over to a client that is ready begins a new controller, whose fresh
//! session starts once the old client has closed; a client that is not ready is refused,
//! and the present one plays on. Taking a seat back closes its client. Sitting at another
//! of the owner's seats closes the window, then opens one for that character, with its own
//! drafts, journal and reading position: a window the sitting replaced ends no sitting. The
//! arrangement then names that character, so the next start opens it; the store says who
//! plays every other seat.
//! **Ending the scene.** End the scene in the window's panel, or `/stop` typed in the
//! terminal, records the end, and every seat waiting is told. Each seat's client is then
//! closed once its session has read the ending: once the table has answered one of its
//! waits with the end ([`Table::read_the_end`]) and the client waits at its prompt again,
//! its screen still ([`Terminals::idle`]), so a model is not interrupted as it reads; at
//! once for a seat that is not at the table, as one whose client ended, stopped waiting or
//! never called; and after [`ENDING_LIMIT`] for one that never reads it, or never comes
//! back to its prompt. Nothing more is started. The window stays
//! open to read and keep notes, and closing it leaves as ever. A table whose scene has
//! ended opens for reading, and starts no client.

use crate::admission::Client;
use crate::arrangement::Arrangement;
use crate::clients::{Arriving, Heard, PATIENCE, Start, Terminals};
use crate::console::{Change, Windowing, client_named, command_of};
use crate::handing::Handing;
use crate::running::Wake;
use crate::seat_windows::Captures;
use crate::table::{Caller, Controller, Controls, Lapse, Presence, SeatControl, Table};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// What the supervisor hears on its threads, which wakes the running table.
#[derive(Debug)]
pub enum Told {
    /// A signal that ends the sitting: an interrupt, the terminal's hang-up or a stop.
    Signal(i32),
    /// The window the supervisor opened as its `number`th ended.
    WindowEnded(u64),
    /// What became of a seat's client as it started.
    Seat(SeatNews),
    /// Everything the sitting held is closed: what to tell the owner of it.
    Closed(String),
    /// Every seat's client is closed after the sitting stopped: what to tell the owner of
    /// it.
    ClientsClosed(String),
    /// What to tell the owner of a seat's client that closed or started on a thread.
    Said(String),
    /// The time given the seats to read the end of the scene has passed.
    EndingLimit,
    /// Some seats' clients are closed after the scene ended: what to tell the owner of it.
    ClosedAfterTheEnd(String),
}

/// How long a seat's session has, once the scene has ended, to read the ending before its
/// client is closed.
pub const ENDING_LIMIT: Duration = Duration::from_secs(60);

/// The clients still to close once the scene has ended.
struct Ending {
    /// When every client still open is closed, read or not.
    limit: Instant,
    /// The seats whose clients are still open, waiting for their sessions to read the end.
    open: Vec<String>,
    /// The threads closing clients.
    closing: Vec<JoinHandle<()>>,
    /// How many of those threads have yet to tell that they are done.
    unfinished: usize,
    /// Set once every client is closed and their server ended.
    done: bool,
}

/// What became of one seat's client as it started.
#[derive(Debug)]
pub struct SeatNews {
    /// The seat's name: its PC's, or the GM.
    pub name: String,
    /// The seat's launch file.
    pub file: PathBuf,
    pub heard: Heard,
}

/// A handed-over seat whose client the sitting starts.
#[derive(Clone, Debug)]
pub struct Seat {
    /// The seat, as its launch file names it.
    pub seat: String,
    /// The seat's name for the owner: its PC's, or the GM.
    pub name: String,
    pub client: Client,
    /// The seat's launch file for its present controller.
    pub file: PathBuf,
}

/// A seat whose client the sitting started, how its latest session started, and where it
/// stands.
struct Started {
    seat: Seat,
    start: Start,
    /// Where it stands, while it is not at the table.
    standing: Option<Presence>,
}

/// The owner's window, while the sitting holds it.
struct Window {
    child: Arc<Mutex<Child>>,
    number: u64,
}

/// What hears a seat's client start, on a thread of its own.
#[derive(Clone)]
struct Hearing {
    terminals: Terminals,
    /// `campaign-seat`, which launches and inspects each seat's client.
    launcher: PathBuf,
    stopped: Arc<AtomicBool>,
    wake: Wake,
    /// Kept until every client has started.
    captures: Arc<Captures>,
    /// How long a seat's client has, from its start, to call the table.
    patience: Duration,
}

impl Hearing {
    /// Hear what becomes of `arriving`'s client, the seat `name`'s, as it starts, up to its
    /// session's first call to the table, or until the sitting is left or `replaced` says
    /// that another client replaced it.
    fn hear(&self, name: &str, arriving: &Arriving, replaced: &AtomicBool) {
        let file = arriving.file.clone();
        let stopped = || self.stopped.load(Ordering::SeqCst) || replaced.load(Ordering::SeqCst);
        let mut tell = |heard| {
            self.wake.tell(Told::Seat(SeatNews {
                name: name.to_owned(),
                file: file.clone(),
                heard,
            }));
        };
        let mut up = false;
        self.terminals.arrive(
            arriving,
            &self.launcher,
            self.patience,
            &stopped,
            &mut |heard| {
                up |= matches!(heard, Heard::Up(_));
                tell(heard);
            },
        );
        if up {
            self.terminals
                .first_call(arriving, self.patience, &stopped, &mut tell);
        }
    }
}

/// What the sitting changes who plays each seat with, from its terminal.
struct Changing {
    /// Where the table's private data is kept: the arrangement, beside the stores.
    data: PathBuf,
    handing: Handing,
    windowing: Windowing,
    /// The seat the owner plays at the window, while they play one.
    playing: Option<String>,
}

/// What the owner may type at the sitting's terminal.
const SITTING_HELP: &str = "This sitting is played at the window. Here you can hand a seat \
                            over, /hand-over SEAT=claude or =codex, which closes its client and \
                            starts the new one; take a seat back, /take-back SEAT, which closes \
                            its client; play another of your seats at the window, /sit SEAT; \
                            or end the scene for everyone, /stop. To leave for now, press \
                            Leave for now in the window's panel or close the window; Ctrl-C \
                            here does the same.\n";

/// The sitting's supervisor.
pub struct Supervisor {
    /// The table's name, which the owner opens it by.
    name: String,
    terminals: Terminals,
    /// `campaign-seat`, which launches and inspects each seat's client.
    launcher: PathBuf,
    wake: Wake,
    window: Option<Window>,
    /// How many windows the sitting has opened.
    windows: u64,
    /// Set once the sitting is left: the threads that wait for the clients stop.
    stopped: Arc<AtomicBool>,
    leaving: bool,
    /// Set once a seat's inspection has failed: the sitting has stopped.
    halted: bool,
    /// The thread that closes every seat's client after the sitting stopped.
    closing: Option<JoinHandle<()>>,
    /// Where the launchers' lines to type are kept while the clients start.
    captures: Arc<Captures>,
    /// The seats whose clients the sitting started.
    started: Vec<Started>,
    /// How long a seat's client has, from its start, to call the table.
    patience: Duration,
    /// For each seat, set once its client is replaced or closed: the thread that hears it
    /// start stops.
    replaced: HashMap<String, Arc<AtomicBool>>,
    /// Held while a seat's client is closed and its new one opened, and while the sitting
    /// closes every client, so that no client opens after they are all closed.
    changing: Arc<Mutex<()>>,
    /// What changes who plays each seat, once the sitting has begun.
    seats: Option<Changing>,
    /// Whether where the seats stand changed since the table was last told.
    moved: bool,
    /// How long a seat's session has, once the scene has ended, to read the ending.
    ending_limit: Duration,
    /// Set once the scene has ended: the clients still to close.
    ending: Option<Ending>,
}

impl Supervisor {
    /// The supervisor of a sitting at the table `name`, kept in `store`, whose seats'
    /// clients `launcher` starts, waking the running table through `wake`.
    pub fn new(name: &str, store: &Path, launcher: &Path, wake: Wake) -> Self {
        Self {
            name: name.to_owned(),
            terminals: Terminals::of(store),
            launcher: launcher.to_owned(),
            wake,
            window: None,
            windows: 0,
            stopped: Arc::new(AtomicBool::new(false)),
            leaving: false,
            halted: false,
            closing: None,
            captures: Arc::new(Captures::new()),
            started: Vec::new(),
            patience: PATIENCE,
            replaced: HashMap::new(),
            changing: Arc::new(Mutex::new(())),
            seats: None,
            moved: true,
            ending_limit: ENDING_LIMIT,
            ending: None,
        }
    }

    /// From now on the owner may change who plays each seat from the sitting's terminal:
    /// seats are handed over as `handing` launches them, the window for another character
    /// opens as `windowing` opens it, and the character the owner plays, now `playing`, is
    /// remembered in the arrangement in `data`.
    pub fn changes_seats(
        &mut self,
        data: &Path,
        handing: Handing,
        windowing: Windowing,
        playing: &str,
    ) {
        self.seats = Some(Changing {
            data: data.to_owned(),
            handing,
            windowing,
            playing: Some(playing.to_owned()),
        });
    }

    /// Give each seat's client `patience`, from its start, to call the table, in place of
    /// [`PATIENCE`].
    pub fn patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    /// Give each seat's session `limit`, once the scene has ended, to read the ending, in
    /// place of [`ENDING_LIMIT`].
    pub fn ending_limit(mut self, limit: Duration) -> Self {
        self.ending_limit = limit;
        self
    }

    /// End the clients an earlier sitting of this table left running on its `tmux` server,
    /// as a sitting that was killed leaves them, and the server: what to tell the owner.
    /// No other server is touched.
    pub fn end_what_was_left(&self) -> String {
        let left = self.terminals.windows();
        self.terminals.close(&left);
        self.terminals.end();
        if left.is_empty() {
            return String::new();
        }
        format!(
            "An earlier sitting of {} left clients running at {}: they are closed now.\n",
            self.name,
            left.join(", ")
        )
    }

    /// Open the owner's window, which joins with `credential` to play `pc`, and hear when
    /// it ends.
    pub fn open_window(
        &mut self,
        windowing: &Windowing,
        credential: &str,
        pc: &str,
    ) -> Result<String, String> {
        let child = Arc::new(Mutex::new(windowing.start(credential, pc)?));
        self.windows += 1;
        let number = self.windows;
        let watched = child.clone();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            loop {
                let ended = watched
                    .lock()
                    .map_or(true, |mut child| !matches!(child.try_wait(), Ok(None)));
                if ended {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            wake.tell(Told::WindowEnded(number));
        });
        self.window = Some(Window { child, number });
        Ok(format!("The window opens for {pc}: play there.\n"))
    }

    /// Start every seat's client at once, each in its own terminal, continuing its earlier
    /// session where it has one, and hear what becomes of each as it starts. A client that
    /// cannot be opened closes those already opened.
    pub fn start_clients(&mut self, seats: &[Seat]) -> Result<String, String> {
        let mut arriving = Vec::new();
        let mut said = String::new();
        for seat in seats {
            let start = Start::of(&seat.file);
            let opened = self.terminals.open(
                &seat.seat,
                &self.launcher,
                start,
                &seat.file,
                &self.captures.0,
            );
            match opened {
                Ok(opened) => arriving.push((seat.name.clone(), opened)),
                Err(why) => {
                    let open = self.terminals.windows();
                    self.terminals.close(&open);
                    self.terminals.end();
                    return Err(why);
                }
            }
            said.push_str(&format!(
                "{} {}'s {} session.\n",
                match start {
                    Start::Fresh => "Starting",
                    Start::Resumed => "Continuing",
                },
                seat.name,
                seat.client.title()
            ));
            self.started.push(Started {
                seat: seat.clone(),
                start,
                standing: Some(Presence::Arriving),
            });
        }
        if !arriving.is_empty() {
            said.push_str(&format!("{}\n", self.terminals.watching()));
        }
        for (name, arriving) in arriving {
            self.arrive(name, arriving);
        }
        Ok(said)
    }

    /// Hear, on a thread of its own, what becomes of `arriving`'s client as it starts, up
    /// to its session's first call to the table.
    fn arrive(&mut self, name: String, arriving: Arriving) {
        let replaced = self
            .replaced
            .entry(arriving.seat.clone())
            .or_default()
            .clone();
        let hearing = self.hearing();
        std::thread::spawn(move || hearing.hear(&name, &arriving, &replaced));
    }

    /// What hears the seats' clients start, on threads of their own.
    fn hearing(&self) -> Hearing {
        Hearing {
            terminals: self.terminals.clone(),
            launcher: self.launcher.clone(),
            stopped: self.stopped.clone(),
            wake: self.wake.clone(),
            captures: self.captures.clone(),
            patience: self.patience,
        }
    }

    /// `seat`'s client is replaced or closed: the thread that hears it start stops. What
    /// says when the next one is.
    fn replace(&mut self, seat: &str) -> Arc<AtomicBool> {
        let next = Arc::new(AtomicBool::new(false));
        if let Some(earlier) = self.replaced.insert(seat.to_owned(), next.clone()) {
            earlier.store(true, Ordering::SeqCst);
        }
        // No client of the seat stands anywhere now: a new one arrives, or none plays it.
        self.started.retain(|started| started.seat.seat != seat);
        self.moved = true;
        next
    }

    /// Close the client of `seat`, whose name for the owner is `name`, if one runs, then
    /// start a fresh session for `incoming`, on a thread of their own, as the owner would: a
    /// seat's window on the table's server is named for the seat, so the new one opens once
    /// the old one has closed.
    fn replace_client(&mut self, seat: &str, name: &str, incoming: Option<Seat>) {
        let replaced = self.replace(seat);
        if let Some(incoming) = &incoming {
            self.started.push(Started {
                seat: incoming.clone(),
                start: Start::Fresh,
                standing: Some(Presence::Arriving),
            });
        }
        let hearing = self.hearing();
        let changing = self.changing.clone();
        let seat = seat.to_owned();
        let name = name.to_owned();
        std::thread::spawn(move || {
            let opened = {
                let Ok(_changing) = changing.lock() else {
                    return;
                };
                if hearing.stopped.load(Ordering::SeqCst) || replaced.load(Ordering::SeqCst) {
                    return;
                }
                let mut said = String::new();
                if hearing.terminals.is_open(&seat) {
                    let which = if incoming.is_some() {
                        "old client"
                    } else {
                        "client"
                    };
                    let killed = hearing.terminals.close(std::slice::from_ref(&seat));
                    said.push_str(&if killed.is_empty() {
                        format!("{name}'s {which} has closed.\n")
                    } else {
                        format!("{name}'s {which} did not end at Ctrl-C; its terminal was ended.\n")
                    });
                }
                let opened = incoming.and_then(|incoming| {
                    let opened = hearing.terminals.open(
                        &incoming.seat,
                        &hearing.launcher,
                        Start::Fresh,
                        &incoming.file,
                        &hearing.captures.0,
                    );
                    match opened {
                        Ok(arriving) => {
                            said.push_str(&format!(
                                "Starting {name}'s {} session.\n{}\n",
                                incoming.client.title(),
                                hearing.terminals.watching()
                            ));
                            Some(arriving)
                        }
                        Err(why) => {
                            said.push_str(&format!("{name}'s new client did not start: {why}\n"));
                            None
                        }
                    }
                });
                hearing.wake.tell(Told::Said(said));
                opened
            };
            if let Some(arriving) = opened {
                hearing.hear(&name, &arriving, &replaced);
            }
        });
    }

    /// What the owner typed at the sitting's terminal, at `table`: what to tell them.
    pub fn typed(&mut self, table: &mut Table, line: &str) -> String {
        if self.leaving {
            return String::new();
        }
        if self.halted {
            return "The sitting has stopped. Close the window to leave; Ctrl-C here does the \
                    same.\n"
                .to_owned();
        }
        let line = line.trim();
        if line != "/stop" && table.ended() {
            return "The scene has ended. Close the window to finish; Ctrl-C here does the \
                    same.\n"
                .to_owned();
        }
        let (command, rest) = command_of(line);
        match Change::read(command, rest) {
            None if line.is_empty() => String::new(),
            Some(Ok(Change::HandOver { seat, client })) => self.hands_over(table, seat, client),
            Some(Ok(Change::TakeBack(seat))) => self.takes_back(table, seat),
            Some(Ok(Change::Sit(seat))) => self.sits(table, seat),
            Some(Ok(Change::Stop)) => Self::stops(table),
            _ => SITTING_HELP.to_owned(),
        }
    }

    /// The owner's name for `seat`, if the table has it: its PC's, or the GM.
    fn name_of(table: &Table, seat: &str) -> Option<String> {
        table.controls().of(seat).map(SeatControl::name)
    }

    /// What the owner may do with `seat` now that nobody plays it: in words for them.
    pub fn unplayed(table: &Table, seat: &str, name: &str) -> String {
        let sit = if table.view(Caller::Owner { seat }).is_ok() {
            format!("/sit {seat} plays it at the window, and ")
        } else {
            String::new()
        };
        format!(
            "Nobody plays {name} now: {sit}/hand-over {seat}=claude or =codex hands the seat \
             over.\n"
        )
    }

    /// The owner hands `seat` over to the client `client` names, if it is ready: a new
    /// controller, whose client starts once the old one has closed. What to tell the owner.
    fn hands_over(&mut self, table: &mut Table, seat: &str, client: Option<&str>) -> String {
        let Some(changing) = &self.seats else {
            return SITTING_HELP.to_owned();
        };
        let Some(client) = client else {
            return format!(
                "In a sitting a client plays each seat you hand over: /hand-over {seat}=claude \
                 or =codex.\n"
            );
        };
        let client = match client_named(client) {
            Ok(client) => client,
            Err(words) => return words,
        };
        let Some(name) = Self::name_of(table, seat) else {
            return format!("There is no seat {seat}.\n");
        };
        let readiness = changing.handing.ready(client);
        if !readiness.ready {
            return format!(
                "{}{name}'s seat stays as it is, and its client plays on.\n",
                readiness.report()
            );
        }
        if let Err(refused) = table.hand_over_to(seat, Some(client)) {
            return format!("{}\n", refused.0);
        }
        let handed = table.handed_over().unwrap_or_default();
        let Some(control) = handed.of(seat) else {
            return "The table lost the seat it handed over.\n".to_owned();
        };
        let file = match changing.handing.write_launch(control) {
            Ok(file) => file,
            Err(error) => return format!("{error}\n"),
        };
        let mut out = format!(
            "{name}'s seat is handed over to {}: its old client closes, and the new one \
             starts.\n",
            client.title()
        );
        let incoming = Seat {
            seat: seat.to_owned(),
            name: name.clone(),
            client,
            file,
        };
        self.replace_client(seat, &name, Some(incoming));
        if let Some(changing) = &mut self.seats
            && changing.playing.as_deref() == Some(seat)
        {
            changing.playing = None;
            out.push_str(&format!(
                "You no longer play {name} at the window, and it says so. Closing it leaves \
                 the sitting. To play another of your characters there, take its seat back, \
                 /take-back SEAT, then /sit SEAT.\n"
            ));
            // The arrangement names a character the owner still holds, if any, so that the
            // next start opens it.
            if let Some(next) = table.owners_pcs().first().copied() {
                let data = changing.data.clone();
                let table_name = self.name.clone();
                let kept = Arrangement::change(&data, |arrangement| {
                    if let Some(arranged) = arrangement.tables.get_mut(&table_name) {
                        arranged.character = next.to_owned();
                    }
                });
                match (kept, Self::name_of(table, next)) {
                    (Ok(()), Some(next)) => {
                        out.push_str(&format!("The next start opens {next} at the window.\n"))
                    }
                    (Err(error), _) => out.push_str(&format!("{error}\n")),
                    (Ok(()), None) => {}
                }
            }
        }
        out
    }

    /// The owner takes `seat` back: its client closes, and nobody plays it until the owner
    /// sits there or hands it over again. What to tell the owner.
    fn takes_back(&mut self, table: &mut Table, seat: &str) -> String {
        let Some(name) = Self::name_of(table, seat) else {
            return format!("There is no seat {seat}.\n");
        };
        if let Err(refused) = table.take_back(seat) {
            return format!("{}\n", refused.0);
        }
        self.replace_client(seat, &name, None);
        format!(
            "{name}'s seat is yours again, and its client closes.\n{}",
            Self::unplayed(table, seat, &name)
        )
    }

    /// The owner plays `seat`, another of their own, at the window: the window for it
    /// opens, with that character's drafts, journal and reading position, and the one it
    /// replaces closes, without ending the sitting. What to tell the owner.
    fn sits(&mut self, table: &mut Table, seat: &str) -> String {
        let Some(changing) = &self.seats else {
            return SITTING_HELP.to_owned();
        };
        let Some(name) = Self::name_of(table, seat) else {
            return format!("There is no seat {seat}.\n");
        };
        if changing.playing.as_deref() == Some(seat) {
            return format!("You play {name} at the window already.\n");
        }
        if let Err(refused) = table.view(Caller::Owner { seat }) {
            let handed = table.handed_over().unwrap_or_default();
            let first = if handed.of(seat).is_some() {
                format!(" To play it at the window, take its seat back first: /take-back {seat}")
            } else {
                String::new()
            };
            return format!("{}{first}\n", refused.0);
        }
        let before = changing.playing.clone();
        // The window it replaces closes first, so that it never shows the change.
        let mut out = String::new();
        if let Some(window) = self.window.take() {
            end_window(&window.child);
            if let Some(before) = before
                .as_deref()
                .and_then(|seat| Self::name_of(table, seat))
            {
                out.push_str(&format!("{before}'s window has closed.\n"));
            }
        }
        table.sit(seat);
        let credential = match table.offer_window(seat) {
            Ok(credential) => credential,
            Err(refused) => {
                out.push_str(&self.leave(table, &refused.0));
                return out;
            }
        };
        let Some(changing) = &mut self.seats else {
            return out;
        };
        changing.playing = Some(seat.to_owned());
        let windowing = changing.windowing.clone();
        let data = changing.data.clone();
        match self.open_window(&windowing, &credential, &name) {
            Ok(opened) => out.push_str(&opened),
            Err(why) => {
                out.push_str(&format!("{why}\n"));
                out.push_str(&self.leave(table, "The window could not open"));
                return out;
            }
        }
        let table_name = self.name.clone();
        let kept = Arrangement::change(&data, |arrangement| {
            if let Some(arranged) = arrangement.tables.get_mut(&table_name) {
                arranged.character = seat.to_owned();
            }
        });
        if let Err(error) = kept {
            out.push_str(&format!(
                "{error}\nThe next start opens the character the arrangement names.\n"
            ));
        }
        if let Some(before) = before.as_deref()
            && table.view(Caller::Owner { seat: before }).is_ok()
            && let Some(name) = Self::name_of(table, before)
        {
            out.push_str(&Self::unplayed(table, before, &name));
        }
        out
    }

    /// The owner ends the scene from the terminal, as End the scene in the window's panel
    /// does, for the character the window plays: what to tell them.
    fn stops(table: &mut Table) -> String {
        let played = table
            .controls()
            .into_iter()
            .find(|control| matches!(control.controller, Controller::Window | Controller::Console))
            .map(|control| control.seat);
        let Some(seat) = played else {
            return "You play no character now, so the scene is ended from no seat of yours.\n"
                .to_owned();
        };
        match table.stop(Caller::Owner { seat }, &crate::key::fresh(16)) {
            Ok(text) => format!("{text}\n"),
            Err(refused) => format!("{}\n", refused.0),
        }
    }

    /// What the supervisor heard: what to tell the owner.
    pub fn told(&mut self, table: &Table, told: Told) -> String {
        match told {
            Told::Signal(signal) => {
                let cause = match signal {
                    libc::SIGINT => "Interrupted",
                    libc::SIGHUP => "The terminal closed",
                    _ => "Stopped",
                };
                self.leave(table, cause)
            }
            Told::WindowEnded(number) => {
                if self
                    .window
                    .as_ref()
                    .is_some_and(|window| window.number == number)
                {
                    self.window = None;
                    self.leave(table, "The window closed")
                } else {
                    String::new()
                }
            }
            Told::Seat(_)
            | Told::Closed(_)
            | Told::ClientsClosed(_)
            | Told::EndingLimit
            | Told::ClosedAfterTheEnd(_)
            | Told::Said(_)
                if self.leaving =>
            {
                String::new()
            }
            // A stopped sitting has closed every client, and starts none.
            Told::Said(_) if self.halted => String::new(),
            Told::Said(words) => words,
            // The running table looks again at who has read the ending.
            Told::EndingLimit => String::new(),
            Told::ClosedAfterTheEnd(words) => self.closed_after_the_end(words),
            Told::Seat(news) => {
                let failed = news.heard == Heard::Inspected(false);
                let mut said = self.seat_news(news);
                if failed {
                    said.push_str(&self.halt());
                }
                said
            }
            Told::Closed(words) => words,
            Told::ClientsClosed(words) => format!("{words}Every seat's client is closed.\n"),
        }
    }

    /// What became of a seat's client as it started, in words for the owner.
    fn seat_news(&mut self, news: SeatNews) -> String {
        let SeatNews { name, file, heard } = news;
        let seat = self
            .started
            .iter()
            .position(|started| started.seat.file == file);
        // A seat on its way back that does not arrive could not be brought back.
        let returning =
            seat.is_some_and(|seat| self.started[seat].standing == Some(Presence::Returning));
        let not_back = |words: String| {
            if returning {
                format!("{name} could not be brought back: {words}")
            } else {
                words
            }
        };
        let file = crate::admission::shell_word(file.display());
        let launcher = crate::admission::shell_word(self.launcher.display());
        match heard {
            Heard::Inspected(true) => {
                format!("{name}'s inspection after its first call passed.\n")
            }
            Heard::Inspected(false) => format!(
                "{name}'s inspection after its first call failed. Its report, for your eyes \
                 only: {launcher} --inspect {file}\n"
            ),
            // Once the scene has ended, each client is closed as its seat reads the ending,
            // or at once where it is not at the table, and nothing more is started.
            _ if self.ending.is_some() => String::new(),
            Heard::Up(_) => format!("{name}'s client is up.\n"),
            Heard::EndedBeforeCalling => match seat {
                // A stopped sitting starts no client, and its own closing ended this one.
                _ if self.halted => String::new(),
                Some(at) if self.started[at].start == Start::Resumed => {
                    self.started[at].start = Start::Fresh;
                    let seat = self.started[at].seat.clone();
                    match self.terminals.open(
                        &seat.seat,
                        &self.launcher,
                        Start::Fresh,
                        &seat.file,
                        &self.captures.0,
                    ) {
                        Ok(arriving) => {
                            self.arrive(seat.name, arriving);
                            format!(
                                "{name}'s session could not be continued: its client ended \
                                 before it called the table. Starting one fresh session for \
                                 it, which the table brings up to date.\n"
                            )
                        }
                        Err(why) => {
                            self.lose(Some(at));
                            not_back(format!(
                                "{name}'s session could not be continued, and no fresh one \
                                 could be started: {why}\n"
                            ))
                        }
                    }
                }
                _ => {
                    self.lose(seat);
                    not_back(format!(
                        "{name}'s client ended before it called the table, and nothing more \
                         is started for it. To see why, run it by hand: {launcher} --launch \
                         {file}\n"
                    ))
                }
            },
            Heard::NotReady(missing) => {
                self.lose(seat);
                not_back(format!(
                    "{name} was not ready after {} seconds: {missing}. Its client stays \
                     open.\n{}\n",
                    self.patience.as_secs(),
                    self.terminals.watching()
                ))
            }
            Heard::Called => {
                let Some(seat) = seat else {
                    return String::new();
                };
                let started = &mut self.started[seat];
                match started.standing {
                    Some(Presence::Arriving) => {
                        started.standing = None;
                        self.moved = true;
                        String::new()
                    }
                    Some(Presence::Returning) => {
                        started.standing = None;
                        self.moved = true;
                        format!("{name} is back at the table.\n")
                    }
                    _ => String::new(),
                }
            }
            Heard::Silent => {
                self.lose(seat);
                not_back(format!(
                    "{name}'s client is open but has not called the table in {} seconds, as when \
                 it is at a usage limit. Nothing replaces it, and its session stays open: look \
                 at it in its window, {}.\n{}\n",
                    self.patience.as_secs(),
                    seat.map_or("", |seat| self.started[seat].seat.seat.as_str()),
                    self.terminals.watching()
                ))
            }
        }
    }

    /// The seat at `seat` of those started went missing: on its way back, it could not be
    /// brought back.
    fn lose(&mut self, seat: Option<usize>) {
        let Some(started) = seat.map(|seat| &mut self.started[seat]) else {
            return;
        };
        started.standing = Some(match started.standing {
            Some(Presence::Returning) => Presence::NotBroughtBack,
            _ => Presence::Missing,
        });
        self.moved = true;
    }

    /// Tell `table` where the seats stand, if that changed since it was last told: the
    /// owner's window alone learns it.
    pub fn stand(&mut self, table: &mut Table) {
        if !self.moved || self.leaving || self.halted {
            return;
        }
        self.moved = false;
        let standing: Vec<(&str, Presence)> = self
            .started
            .iter()
            .filter_map(|started| Some((started.seat.seat.as_str(), started.standing?)))
            .collect();
        table.seats_stand(&standing);
    }

    /// Bring back the seat `seat`, which the owner asked for from the window, if it is
    /// missing: its client's terminal still open gets the returning line typed again, and
    /// one that ended is continued, or started afresh, by the rule every start follows.
    /// What to tell the owner.
    fn bring_back(&mut self, seat: &str) -> String {
        let Some(at) = self
            .started
            .iter()
            .position(|started| started.seat.seat == seat)
        else {
            return String::new();
        };
        let missing = self.started[at].standing.is_some_and(Presence::missing);
        self.moved = true;
        if !missing {
            return String::new();
        }
        self.started[at].standing = Some(Presence::Returning);
        let started = &self.started[at];
        let name = started.seat.name.clone();
        let file = started.seat.file.clone();
        let open = self.terminals.is_open(seat)
            && self.terminals.epoch(seat) == Some(crate::clients::epoch_of(&file));
        if open {
            let arriving = match self.terminals.returning(seat, &file) {
                Ok(arriving) => arriving,
                Err(why) => {
                    self.lose(Some(at));
                    return format!("{name} could not be brought back: {why}\n");
                }
            };
            // No launcher started this session again: if it ends before it calls, it is
            // not continued or replaced, and nothing more is started for it.
            self.started[at].start = Start::Fresh;
            self.hear_return(name.clone(), arriving);
            return format!(
                "Bringing {name} back: its client is still open, so the returning line is \
                 typed into it again.\n"
            );
        }
        let start = Start::of(&file);
        self.started[at].start = start;
        match self
            .terminals
            .open(seat, &self.launcher, start, &file, &self.captures.0)
        {
            Ok(arriving) => {
                self.arrive(name.clone(), arriving);
                format!(
                    "Bringing {name} back: {} its session.\n",
                    match start {
                        Start::Fresh => "starting",
                        Start::Resumed => "continuing",
                    }
                )
            }
            Err(why) => {
                self.lose(Some(at));
                format!("{name} could not be brought back: {why}\n")
            }
        }
    }

    /// Type the returning line into `arriving`'s client, open in its terminal, and hear, on
    /// a thread of its own, whether its session calls the table again.
    fn hear_return(&mut self, name: String, arriving: Arriving) {
        let terminals = self.terminals.clone();
        let stopped = self.stopped.clone();
        let wake = self.wake.clone();
        let patience = self.patience;
        let replaced = self
            .replaced
            .entry(arriving.seat.clone())
            .or_default()
            .clone();
        std::thread::spawn(move || {
            terminals.type_line(&arriving.seat, crate::admission::RESUMING);
            let file = arriving.file.clone();
            // A client replaced or closed meanwhile is heard no more.
            let stopped = || stopped.load(Ordering::SeqCst) || replaced.load(Ordering::SeqCst);
            terminals.first_call(&arriving, patience, &stopped, &mut |heard| {
                wake.tell(Told::Seat(SeatNews {
                    name: name.clone(),
                    file: file.clone(),
                    heard,
                }));
            });
        });
    }

    /// A seat's inspection failed: stop the sitting, closing every seat's client at once,
    /// while the window stays open to read. What to tell the owner now.
    fn halt(&mut self) -> String {
        if self.halted {
            return String::new();
        }
        self.halted = true;
        // The clients still starting are given up on.
        self.stopped.store(true, Ordering::SeqCst);
        let terminals = self.terminals.clone();
        let wake = self.wake.clone();
        let changing = self.changing.clone();
        self.closing = Some(std::thread::spawn(move || {
            // A client being replaced has opened, or will not open now.
            let _changing = changing.lock();
            let said = closed(&terminals);
            wake.tell(Told::ClientsClosed(said));
        }));
        "The sitting has stopped: a seat was given what it should not have, so every \
         seat's client is being closed, and no seat is told why. Read the report before you \
         start this table again. The window stays open for you to read; close it to leave.\n"
            .to_owned()
    }

    /// Whether the sitting has stopped after a failed inspection.
    pub fn is_halted(&self) -> bool {
        self.halted
    }

    /// Bring the owner's notices up to date after the seats' requests: what to tell them.
    pub fn tended(&mut self, table: &mut Table) -> String {
        let lapses = table.lapses();
        let brought_back = table.brought_back();
        // Once the scene has ended, the seats' clients end as they are meant to.
        if self.leaving || self.halted || self.ending.is_some() {
            return String::new();
        }
        let controls = table.controls();
        let mut out = String::new();
        for (seat, lapse) in lapses {
            let who = controls
                .of(seat)
                .map_or_else(|| seat.to_owned(), SeatControl::name);
            let started = self
                .started
                .iter()
                .position(|started| started.seat.seat == seat);
            match lapse {
                Lapse::StoppedWaiting => {
                    out.push_str(&format!(
                        "Only you see this: {who}'s session stopped waiting. Bring it back \
                         from the window's panel.\n"
                    ));
                    self.lapsed(started);
                }
                Lapse::Ended => {
                    out.push_str(&format!(
                        "Only you see this: {who}'s client has ended. Bring it back from the \
                         window's panel.\n"
                    ));
                    self.lapsed(started);
                }
                Lapse::EndedAfterTheScene => {
                    out.push_str(&format!("Only you see this: {who}'s client has ended.\n"));
                }
            }
        }
        for seat in brought_back {
            out.push_str(&self.bring_back(seat));
        }
        out
    }

    /// The session of the seat at `seat` of those started stopped listening: it is
    /// missing, unless it is on its way back, which hears for itself whether it arrives.
    fn lapsed(&mut self, seat: Option<usize>) {
        let Some(started) = seat.map(|seat| &mut self.started[seat]) else {
            return;
        };
        if started.standing != Some(Presence::Returning) {
            started.standing = Some(Presence::Missing);
            self.moved = true;
        }
    }

    /// Once the scene at `table` has ended, close each seat's client after its session has
    /// read the ending: at once for one not at the table; for one told the end, once its
    /// client waits at its prompt again, having read it; for the others once they are told
    /// it and have read it; and for any still open when the limit has passed, read or not.
    /// The window stays open. What to tell the owner now.
    pub fn ending(&mut self, table: &Table) -> String {
        if self.leaving || self.halted || !table.ended() {
            return String::new();
        }
        let mut said = String::new();
        if self.ending.is_none() {
            let open: Vec<String> = self
                .started
                .iter()
                .map(|started| started.seat.seat.clone())
                .collect();
            if !open.is_empty() {
                let wake = self.wake.clone();
                let limit = self.ending_limit;
                std::thread::spawn(move || {
                    std::thread::sleep(limit);
                    wake.tell(Told::EndingLimit);
                });
                said.push_str(&format!(
                    "The scene has ended, and every seat waiting is told. Each seat's client is closed \
                     once its session has read the ending, or after {} seconds. The window \
                     stays open for you to read; close it to finish.\n",
                    self.ending_limit.as_secs()
                ));
            }
            self.ending = Some(Ending {
                limit: Instant::now() + self.ending_limit,
                open,
                closing: Vec::new(),
                unfinished: 0,
                done: false,
            });
        }
        let Some(ending) = self.ending.as_mut() else {
            return said;
        };
        let unread = table.yet_to_read_the_end();
        let read = table.read_the_end();
        let due = Instant::now() >= ending.limit;
        let (closing, open): (Vec<String>, Vec<String>) = std::mem::take(&mut ending.open)
            .into_iter()
            .partition(|seat| due || !unread.contains(&seat.as_str()));
        ending.open = open;
        // A seat whose session was told the end keeps its client until the client waits at
        // its prompt again, having read it, or until the limit; the others close at once.
        let (reading, closing): (Vec<String>, Vec<String>) = closing
            .into_iter()
            .filter(|seat| self.terminals.is_open(seat))
            .partition(|seat| !due && read.contains(&seat.as_str()));
        for seat in reading {
            let Some(started) = self
                .started
                .iter()
                .find(|started| started.seat.seat == seat)
            else {
                continue;
            };
            let (name, client) = (started.seat.name.clone(), started.seat.client);
            ending.unfinished += 1;
            let terminals = self.terminals.clone();
            let wake = self.wake.clone();
            let stopped = self.stopped.clone();
            let limit = ending.limit;
            let seconds = self.ending_limit.as_secs();
            ending.closing.push(std::thread::spawn(move || {
                let mut idle = false;
                while !stopped.load(Ordering::SeqCst) && Instant::now() < limit {
                    idle = terminals.idle(&seat, client);
                    if idle {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                let mut words = if idle {
                    format!("{name}'s client is closed: its session has read the ending.\n")
                } else {
                    format!(
                        "{name}'s session was told the ending, but its client was not back at \
                         its prompt in {seconds} seconds: it is closed.\n"
                    )
                };
                for seat in terminals.close(std::slice::from_ref(&seat)) {
                    words.push_str(&format!(
                        "{seat}'s client did not end at Ctrl-C; its terminal was ended.\n"
                    ));
                }
                wake.tell(Told::ClosedAfterTheEnd(words));
            }));
        }
        for seat in &closing {
            let name = self
                .started
                .iter()
                .find(|started| started.seat.seat == *seat)
                .map_or(seat.as_str(), |started| started.seat.name.as_str());
            said.push_str(&if unread.contains(&seat.as_str()) {
                format!(
                    "{name}'s session has not read the ending in {} seconds: its client is \
                     closed.\n",
                    self.ending_limit.as_secs()
                )
            } else if read.contains(&seat.as_str()) {
                format!(
                    "{name}'s session was told the ending, but its client was not back at its \
                     prompt in {} seconds: it is closed.\n",
                    self.ending_limit.as_secs()
                )
            } else {
                format!("{name}'s client is closed: its session is not at the table.\n")
            });
        }
        if !closing.is_empty() {
            ending.unfinished += 1;
            let terminals = self.terminals.clone();
            let wake = self.wake.clone();
            ending.closing.push(std::thread::spawn(move || {
                let mut words = String::new();
                for seat in terminals.close(&closing) {
                    words.push_str(&format!(
                        "{seat}'s client did not end at Ctrl-C; its terminal was ended.\n"
                    ));
                }
                wake.tell(Told::ClosedAfterTheEnd(words));
            }));
        }
        said.push_str(&self.all_closed());
        said
    }

    /// Some seats' clients are closed after the scene ended, as `words` tell: what to tell
    /// the owner.
    fn closed_after_the_end(&mut self, words: String) -> String {
        if let Some(ending) = self.ending.as_mut() {
            ending.unfinished = ending.unfinished.saturating_sub(1);
        }
        format!("{words}{}", self.all_closed())
    }

    /// Once the scene has ended and every client the sitting started is closed, end their
    /// server, once: what to tell the owner.
    fn all_closed(&mut self) -> String {
        let Some(ending) = self.ending.as_mut() else {
            return String::new();
        };
        if ending.done || ending.unfinished > 0 || !ending.open.is_empty() {
            return String::new();
        }
        ending.done = true;
        self.terminals.end();
        if self.started.is_empty() {
            return String::new();
        }
        "Every seat's client is closed. The window stays open for you to read; close it to \
         finish.\n"
            .to_owned()
    }

    /// End the window at once, as a sitting that could not start does.
    pub fn end_window_now(&mut self) {
        if let Some(window) = self.window.take() {
            end_window(&window.child);
        }
    }

    /// Whether the sitting is being left.
    pub fn is_leaving(&self) -> bool {
        self.leaving
    }

    /// Leave the sitting, for `cause`: close the window and every client while the table
    /// answers the seats' requests, then tell the running table so. What to tell the owner
    /// now.
    pub fn leave(&mut self, table: &Table, cause: &str) -> String {
        if self.leaving {
            return String::new();
        }
        self.leaving = true;
        self.stopped.store(true, Ordering::SeqCst);
        let window = self.window.take();
        let terminals = self.terminals.clone();
        let wake = self.wake.clone();
        let closing: Vec<JoinHandle<()>> = self
            .closing
            .take()
            .into_iter()
            .chain(
                self.ending
                    .as_mut()
                    .map(|ending| std::mem::take(&mut ending.closing))
                    .unwrap_or_default(),
            )
            .collect();
        let changing = self.changing.clone();
        std::thread::spawn(move || {
            if let Some(window) = window {
                end_window(&window.child);
            }
            // Clients being closed since the sitting stopped, or the scene ended, are
            // closed first.
            for closing in closing {
                let _ = closing.join();
            }
            // A client being replaced has opened, or will not open now.
            let said = {
                let _changing = changing.lock();
                closed(&terminals)
            };
            wake.tell(Told::Closed(said));
        });
        // Nobody comes back to play a scene that has ended, and its clients may be closed.
        if table.ended() {
            return format!("{cause}: the scene has ended, and what is still open closes now.\n");
        }
        format!("{cause}: leaving for now, and closing the window and every seat's client.\n")
    }

    /// What the owner is told once the sitting is left and the table has stopped.
    pub fn farewell(&self, table: &Table) -> String {
        if table.ended() {
            return format!(
                "Everything is closed, and the scene has ended: it is kept as it ended, with \
                 your journal. No window, client or table of {name} runs.\nTo read it again: \
                 campaign\n(or campaign {name} once you have opened another table)\n",
                name = self.name
            );
        }
        // What the owner's own PC owes, and nothing of how far the others have come.
        let owed = table
            .owed_by_the_owner()
            .map_or_else(String::new, |owed| format!(" {owed}"));
        format!(
            "Everything is saved and closed: the scene as it stands, your drafts, your journal \
             and where you stopped reading. No window, client or table of {name} runs.{owed}\nTo come \
             back to it: campaign\n(or campaign {name} once you have opened another table)\n",
            name = self.name
        )
    }
}

/// Close every seat's client and end their server: what to tell the owner of it.
fn closed(terminals: &Terminals) -> String {
    let open = terminals.windows();
    let mut said = String::new();
    for seat in terminals.close(&open) {
        said.push_str(&format!(
            "{seat}'s client did not end at Ctrl-C; its terminal was ended.\n"
        ));
    }
    terminals.end();
    said
}

/// End the window: ask it to stop, and stop it after five seconds.
fn end_window(child: &Mutex<Child>) {
    let Ok(mut window) = child.lock() else {
        return;
    };
    if !matches!(window.try_wait(), Ok(None)) {
        return;
    }
    if let Ok(pid) = i32::try_from(window.id()) {
        // SAFETY: a plain signal to the window's own process, which has not been reaped.
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
    }
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(5) {
        if !matches!(window.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = window.kill();
    let _ = window.wait();
}
