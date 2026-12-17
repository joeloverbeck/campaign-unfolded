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
use crate::table::{Lapse, Table, capitalized};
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
    pub start: Start,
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
        }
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
    fn arrive(&self, name: String, arriving: Arriving) {
        let terminals = self.terminals.clone();
        let inspector = self.launcher.clone();
        let stopped = self.stopped.clone();
        let wake = self.wake.clone();
        // The captures are kept until every client has started.
        let captures = self.captures.clone();
        std::thread::spawn(move || {
            let _captures = captures;
            let file = arriving.file.clone();
            terminals.arrive(
                &arriving,
                &inspector,
                PATIENCE,
                &|| stopped.load(Ordering::SeqCst),
                &mut |heard| {
                    wake.tell(Told::Seat(SeatNews {
                        name: name.clone(),
                        file: file.clone(),
                        heard,
                    }));
                },
            );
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
