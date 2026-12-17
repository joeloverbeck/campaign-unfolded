//! The sitting's supervisor: what `campaign` starts beside the running table and closes
//! when the owner leaves. It holds the owner's window and every handed-over seat's client,
//! each in its terminal on the table's own `tmux` server ([`crate::clients`]), and hears
//! what becomes of them, and the signals that end a sitting, on threads of their own,
//! which wake the running table ([`crate::Running::sit`]).
//!
//! **Leaving.** "Leave for now" in the window's panel closes the window, and closing the
//! window is the same act. So is the end of the terminal's input, an interrupt, the
//! terminal's hang-up, a stop signal, and a window that fails. Each closes the window if it
//! still runs, then ends every client as `scripts/seat-windows close` does, while the table
//! goes on answering the seats' requests, each recorded whole or not at all; then the held
//! waits are answered as when any table closes, so no seat is told that the owner left,
//! and the table stops. What the window keeps, the drafts and how far the conversation was
//! read, it saves as the owner goes, so a window that fails loses none of it.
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

use crate::admission::Client;
use crate::clients::{Arriving, Heard, PATIENCE, Start, Terminals};
use crate::console::Windowing;
use crate::running::Wake;
use crate::seat_windows::Captures;
use crate::table::{Lapse, Presence, Table, capitalized};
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
    /// Whether where the seats stand changed since the table was last told.
    moved: bool,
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
            moved: true,
        }
    }

    /// Give each seat's client `patience`, from its start, to call the table, in place of
    /// [`PATIENCE`].
    pub fn patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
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
    fn arrive(&self, name: String, arriving: Arriving) {
        let terminals = self.terminals.clone();
        let inspector = self.launcher.clone();
        let stopped = self.stopped.clone();
        let wake = self.wake.clone();
        let patience = self.patience;
        // The captures are kept until every client has started.
        let captures = self.captures.clone();
        std::thread::spawn(move || {
            let _captures = captures;
            let file = arriving.file.clone();
            let stopped = || stopped.load(Ordering::SeqCst);
            let mut tell = |heard| {
                wake.tell(Told::Seat(SeatNews {
                    name: name.clone(),
                    file: file.clone(),
                    heard,
                }));
            };
            let mut up = false;
            terminals.arrive(&arriving, &inspector, patience, &stopped, &mut |heard| {
                up |= matches!(heard, Heard::Up(_));
                tell(heard);
            });
            if up {
                terminals.first_call(&arriving, patience, &stopped, &mut tell);
            }
        });
    }

    /// What the owner typed at the sitting's terminal: what to tell them.
    pub fn typed(&mut self, _line: &str) -> String {
        if self.leaving {
            return String::new();
        }
        if self.halted {
            return "The sitting has stopped. Close the window to leave; Ctrl-C here does the \
                    same.\n"
                .to_owned();
        }
        "This sitting is played at the window. To leave for now, press Leave for now in its \
         panel or close the window; Ctrl-C here does the same.\n"
            .to_owned()
    }

    /// What the supervisor heard: what to tell the owner.
    pub fn told(&mut self, told: Told) -> String {
        match told {
            Told::Signal(signal) => self.leave(match signal {
                libc::SIGINT => "Interrupted",
                libc::SIGHUP => "The terminal closed",
                _ => "Stopped",
            }),
            Told::WindowEnded(number) => {
                if self
                    .window
                    .as_ref()
                    .is_some_and(|window| window.number == number)
                {
                    self.window = None;
                    self.leave("The window closed")
                } else {
                    String::new()
                }
            }
            Told::Seat(_) | Told::Closed(_) | Told::ClientsClosed(_) if self.leaving => {
                String::new()
            }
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
    fn hear_return(&self, name: String, arriving: Arriving) {
        let terminals = self.terminals.clone();
        let stopped = self.stopped.clone();
        let wake = self.wake.clone();
        let patience = self.patience;
        std::thread::spawn(move || {
            terminals.type_line(&arriving.seat, crate::admission::RESUMING);
            let file = arriving.file.clone();
            let stopped = || stopped.load(Ordering::SeqCst);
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
        self.closing = Some(std::thread::spawn(move || {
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
        if self.leaving || self.halted {
            return String::new();
        }
        let controls = table.controls();
        let mut out = String::new();
        for (seat, lapse) in lapses {
            let who = controls
                .iter()
                .find(|control| control.seat == seat)
                .map_or_else(|| seat.to_owned(), |control| capitalized(control.pc));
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
                Lapse::WaitedOwing { .. } => {}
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
    pub fn leave(&mut self, cause: &str) -> String {
        if self.leaving {
            return String::new();
        }
        self.leaving = true;
        self.stopped.store(true, Ordering::SeqCst);
        let window = self.window.take();
        let terminals = self.terminals.clone();
        let wake = self.wake.clone();
        let closing = self.closing.take();
        std::thread::spawn(move || {
            if let Some(window) = window {
                end_window(&window.child);
            }
            // Clients being closed since the sitting stopped are closed first.
            if let Some(closing) = closing {
                let _ = closing.join();
            }
            wake.tell(Told::Closed(closed(&terminals)));
        });
        format!("{cause}: leaving for now, and closing the window and every seat's client.\n")
    }

    /// What the owner is told once the sitting is left and the table has stopped.
    pub fn farewell(&self, table: &Table) -> String {
        let beat = table
            .held_beat()
            .map_or_else(String::new, |beat| format!(" {beat}"));
        format!(
            "Everything is saved and closed: the scene as it stands, your drafts and where \
             you stopped reading. No window, client or table of {name} runs.{beat}\nTo come \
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

/// The signals that end a sitting, as they arrive: the reading end of the pipe their
/// handler writes each one to.
pub struct Signals(std::fs::File);

/// The writing end of the pipe that the signals that end a sitting are written to.
static SIGNALLED: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

/// Write the signal that arrived to the pipe, for [`Signals::tell`] to read.
extern "C" fn signalled(signal: libc::c_int) {
    let byte = u8::try_from(signal).unwrap_or(u8::MAX);
    // SAFETY: `write` is async-signal-safe, and the pipe outlives the program.
    unsafe {
        libc::write(
            SIGNALLED.load(Ordering::Relaxed),
            std::ptr::from_ref(&byte).cast(),
            1,
        );
    }
}

/// Catch the signals that end a sitting: an interrupt, the terminal's hang-up and a stop.
/// Each is kept until [`Signals::tell`] passes it on. A program the sitting starts has
/// none of this: a caught signal is reset there to what it does by default, and no signal
/// is held from it.
pub fn catch_signals() -> Result<Signals, String> {
    let cannot = |what: &str| format!("cannot {what} the signals that end a sitting");
    let mut ends = [0; 2];
    // SAFETY: `ends` is a place for two descriptors.
    if unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
        return Err(cannot("hear"));
    }
    // SAFETY: the reading end was just opened and nothing else owns it.
    let reading = unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(ends[0]) };
    // Only the writing end needs not to block: a full pipe already holds a signal.
    // SAFETY: a plain change to a descriptor this call opened.
    unsafe { libc::fcntl(ends[0], libc::F_SETFL, 0) };
    SIGNALLED.store(ends[1], Ordering::Relaxed);
    for signal in [libc::SIGINT, libc::SIGHUP, libc::SIGTERM] {
        // SAFETY: `action` is initialised and its handler is async-signal-safe.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = signalled as extern "C" fn(libc::c_int) as libc::sighandler_t;
            action.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut action.sa_mask);
            if libc::sigaction(signal, &action, std::ptr::null_mut()) != 0 {
                return Err(cannot("catch"));
            }
        }
    }
    Ok(Signals(reading))
}

impl Signals {
    /// Tell the running table, through `wake`, of each of these signals as it arrives.
    pub fn tell(self, wake: Wake) {
        let mut reading = self.0;
        std::thread::spawn(move || {
            let mut byte = [0];
            while std::io::Read::read_exact(&mut reading, &mut byte).is_ok() {
                wake.tell(Told::Signal(i32::from(byte[0])));
            }
        });
    }
}
