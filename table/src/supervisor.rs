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
//! **Changing who plays a seat.** The sitting's terminal takes the console's commands for
//! it. Handing a seat over to a client that is ready begins a new controller, whose client
//! starts once the old one has closed; a client that is not ready is refused, and the
//! present one plays on. Taking a seat back closes its client. Sitting at another of the
//! owner's seats closes the window, then opens one for that character, with its own drafts,
//! journal and reading position: a window the sitting replaced ends no sitting. The
//! arrangement then names that character, so the next start opens it; the store says who
//! plays every other seat.

use crate::admission::Client;
use crate::arrangement::Arrangement;
use crate::clients::{Arriving, Heard, PATIENCE, Start, Terminals};
use crate::console::Windowing;
use crate::handing::Handing;
use crate::running::Wake;
use crate::seat_windows::Captures;
use crate::table::{Caller, Lapse, Table, capitalized};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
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
    /// What to tell the owner of a seat's client that closed or started on a thread.
    Said(String),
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
    pub start: Start,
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
}

impl Hearing {
    /// Hear what becomes of `arriving`'s client, the seat `name`'s, as it starts, until it
    /// is up, or until the sitting is left or `replaced` says the client was replaced.
    fn hear(&self, name: &str, arriving: &Arriving, replaced: &AtomicBool) {
        let file = arriving.file.clone();
        self.terminals.arrive(
            arriving,
            &self.launcher,
            PATIENCE,
            &|| self.stopped.load(Ordering::SeqCst) || replaced.load(Ordering::SeqCst),
            &mut |heard| {
                self.wake.tell(Told::Seat(SeatNews {
                    name: name.to_owned(),
                    file: file.clone(),
                    heard,
                }));
            },
        );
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
    /// Where the launchers' lines to type are kept while the clients start.
    captures: Arc<Captures>,
    /// For each seat, set once its client is replaced or closed: the thread that hears it
    /// start stops.
    replaced: HashMap<String, Arc<AtomicBool>>,
    /// Held while a seat's client is closed and its new one opened, and while the sitting
    /// is left, so that no client opens after the sitting has closed them all.
    changing: Arc<Mutex<()>>,
    /// What changes who plays each seat, once the sitting has begun.
    seats: Option<Changing>,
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
            captures: Arc::new(Captures::new()),
            replaced: HashMap::new(),
            changing: Arc::new(Mutex::new(())),
            seats: None,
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

    /// Start every seat's client at once, each in its own terminal, and hear what becomes
    /// of each as it starts. A client that cannot be opened closes those already opened.
    pub fn start_clients(&mut self, seats: &[Seat]) -> Result<String, String> {
        let mut arriving = Vec::new();
        let mut said = String::new();
        for seat in seats {
            let opened = self.terminals.open(
                &seat.seat,
                &self.launcher,
                seat.start,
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
                "Starting {}'s {} session.\n",
                seat.name,
                seat.client.title()
            ));
        }
        if !arriving.is_empty() {
            said.push_str(&format!("{}\n", self.terminals.watching()));
        }
        for (name, arriving) in arriving {
            self.arrive(name, arriving);
        }
        Ok(said)
    }

    /// Hear, on a thread of its own, what becomes of `arriving`'s client as it starts.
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
        }
    }

    /// `seat`'s client is replaced or closed: the thread that hears it start stops. What
    /// says when the next one is.
    fn replace(&mut self, seat: &str) -> Arc<AtomicBool> {
        let next = Arc::new(AtomicBool::new(false));
        if let Some(earlier) = self.replaced.insert(seat.to_owned(), next.clone()) {
            earlier.store(true, Ordering::SeqCst);
        }
        next
    }

    /// Close the client of `seat`, whose name for the owner is `name`, if one runs, then
    /// start `incoming`'s, on a thread of their own, as the owner would: a seat's window on
    /// the table's server is named for the seat, so the new one opens once the old one has
    /// closed.
    fn replace_client(&mut self, seat: &str, name: &str, incoming: Option<Seat>) {
        let replaced = self.replace(seat);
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
                        incoming.start,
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

    /// What the owner typed at the sitting's terminal: what to tell them.
    pub fn typed(&mut self, table: &mut Table, line: &str) -> String {
        if self.leaving {
            return String::new();
        }
        let line = line.trim();
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        match (command, rest) {
            ("", "") => String::new(),
            ("/hand-over", named) if !named.is_empty() => self.hands_over(table, named),
            ("/take-back", seat) if !seat.is_empty() => self.takes_back(table, seat),
            ("/sit", seat) if !seat.is_empty() => self.sits(table, seat),
            ("/stop", "") => self.stops(table),
            _ => SITTING_HELP.to_owned(),
        }
    }

    /// The owner's name for `seat`, if the table has it: its PC's, or the GM.
    fn name_of(table: &Table, seat: &str) -> Option<String> {
        table
            .controls()
            .into_iter()
            .find(|control| control.seat == seat)
            .map(|control| capitalized(control.pc))
    }

    /// What the owner may do with `seat` now that nobody plays it: in words for them.
    fn unplayed(table: &Table, seat: &str, name: &str) -> String {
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

    /// The owner hands the seat `named`, `SEAT=CLIENT`, over to a client that is ready:
    /// a new controller, whose client starts once the old one has closed. What to tell the
    /// owner.
    fn hands_over(&mut self, table: &mut Table, named: &str) -> String {
        let Some(changing) = &self.seats else {
            return SITTING_HELP.to_owned();
        };
        let Some((seat, client)) = named.split_once('=') else {
            return format!(
                "In a sitting a client plays each seat you hand over: /hand-over {named}=claude \
                 or =codex.\n"
            );
        };
        let Some(client) = Client::named(client) else {
            return format!("There is no client {client}; name claude or codex.\n");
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
        let control = table
            .handed_over()
            .ok()
            .into_iter()
            .flatten()
            .find(|control| control.seat == seat);
        let Some(control) = control else {
            return "The table lost the seat it handed over.\n".to_owned();
        };
        let file = match changing.handing.write_launch(&control) {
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
            start: Start::Fresh,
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
            let handed = table
                .handed_over()
                .ok()
                .into_iter()
                .flatten()
                .any(|control| control.seat == seat);
            let first = if handed {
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
                out.push_str(&self.leave(&refused.0));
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
                out.push_str(&self.leave("The window could not open"));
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

    /// The owner ends the scene for the whole party, as the window's "End the scene" does.
    /// What to tell the owner.
    fn stops(&mut self, table: &mut Table) -> String {
        let Some(seat) = self
            .seats
            .as_ref()
            .and_then(|changing| changing.playing.clone())
        else {
            return "You play no character now, so the scene is ended from no seat of yours.\n"
                .to_owned();
        };
        let key = crate::key::fresh(16);
        match table.stop(Caller::Owner { seat: &seat }, &key) {
            Ok(text) => format!("{text}\n"),
            Err(refused) => format!("{}\n", refused.0),
        }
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
            Told::Seat(_) | Told::Closed(_) | Told::Said(_) if self.leaving => String::new(),
            Told::Seat(news) => self.seat_news(news),
            Told::Closed(words) | Told::Said(words) => words,
        }
    }

    /// What became of a seat's client as it started, in words for the owner.
    fn seat_news(&self, news: SeatNews) -> String {
        let SeatNews { name, file, heard } = news;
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
            Heard::EndedBeforeReady => format!(
                "{name}'s client ended before its session was ready. To see why, run it by \
                 hand: {launcher} --launch {file}\n"
            ),
            Heard::NotReady(missing) => format!(
                "{name} was not ready after {} seconds: {missing}. Its client stays open.\n{}\n",
                PATIENCE.as_secs(),
                self.terminals.watching()
            ),
        }
    }

    /// Bring the owner's notices up to date after the seats' requests: what to tell them.
    pub fn tended(&mut self, table: &mut Table) -> String {
        let lapses = table.lapses();
        if self.leaving {
            return String::new();
        }
        let controls = table.controls();
        let mut out = String::new();
        for (seat, lapse) in lapses {
            let who = controls
                .iter()
                .find(|control| control.seat == seat)
                .map_or_else(|| seat.to_owned(), |control| capitalized(control.pc));
            match lapse {
                Lapse::StoppedWaiting => {
                    out.push_str(&format!(
                        "Only you see this: {who}'s session stopped waiting.\n"
                    ));
                }
                Lapse::Ended | Lapse::EndedAfterTheScene => {
                    out.push_str(&format!("Only you see this: {who}'s client has ended.\n"));
                }
                Lapse::WaitedOwing { .. } => {}
            }
        }
        out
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
        let changing = self.changing.clone();
        std::thread::spawn(move || {
            if let Some(window) = window {
                end_window(&window.child);
            }
            // A client being replaced has opened, or will not open now.
            let _changing = changing.lock();
            let open = terminals.windows();
            let mut said = String::new();
            for seat in terminals.close(&open) {
                said.push_str(&format!(
                    "{seat}'s client did not end at Ctrl-C; its terminal was ended.\n"
                ));
            }
            terminals.end();
            wake.tell(Told::Closed(said));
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
