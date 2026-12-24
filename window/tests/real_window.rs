//! The real window on an X11 display, beside a running table whose other seats are
//! scripted: an idle window shows a new entry by itself. The window sleeps until something
//! happens to it, and the table's answer to its held follow wakes it through the shared
//! window waker. The control, the same run with the waker turned off, must not show the
//! entry, which shows that nothing else draws the sleeping window. The window's pixels are
//! read through the shared window reader. And real keyboard typing, which xdotool sends
//! through the X server as a keyboard does, reaches the composer, and its chords turn the
//! composer to a question and switch the theme. Words dragged over with the pointer, and
//! words selected with Shift and the arrows, are kept exactly, and what Ctrl+C copies is read
//! from the display's clipboard by another program. Lines pasted into a note past the
//! journal's end leave the caret's line in sight, and keys typed in a note as the next beat
//! opens, and as the look changes, all stay in it.
//!
//! Opt-in and outside CI: `scripts/real-window` runs it on an isolated display that Xvfb
//! serves. It needs `DISPLAY` to name an X11 display, and says so in plain words when none
//! is available. With `CAMPAIGN_WINDOW_PICTURES` set to a folder, it keeps the frames it
//! compared there.

#[path = "../../table/tests/support/mod.rs"]
mod support;

use bevy::color::ColorToPacked;
use campaign_window::theme::Theme;
use image::RgbImage;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use support::free::{MILL, SEATED, acts, args, opens};
use support::holds;
use support::play::{Agent, Owner};
use unfolded_dev_tools::window_capture;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConfigureWindowAux, ConnectionExt,
    CreateWindowAux, EventMask, MapState, PropMode, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// How long an idle window has to show an entry the table has accepted. The control waits
/// this long for an entry it must not show.
const SHOWN_WITHIN: Duration = Duration::from_secs(10);

/// How long the window may take to start, and to draw once exposed.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long a frame must stay the same to count as drawn.
const STILL: Duration = Duration::from_millis(500);

/// How often the route reads the window's pixels.
const EVERY: Duration = Duration::from_millis(50);

/// The X11 display the route runs on: the one `DISPLAY` names.
struct Display {
    connection: RustConnection,
}

impl Display {
    /// Connect to the display `DISPLAY` names, or say in plain words that none is available.
    fn connect() -> Self {
        let name = std::env::var("DISPLAY")
            .ok()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| {
                panic!(
                    "No X11 display is available: DISPLAY is not set. scripts/real-window \
                     starts an isolated one with Xvfb."
                )
            });
        let connected = RustConnection::connect(Some(&name))
            .map_err(|error| error.to_string())
            .and_then(|(connection, _)| {
                // A server counts once it has answered a first request.
                let answered = connection
                    .get_input_focus()
                    .map_err(|error| error.to_string())?
                    .reply()
                    .map_err(|error| error.to_string());
                answered.map(|_| connection)
            });
        match connected {
            Ok(connection) => Self { connection },
            Err(error) => panic!("No X11 display is available: {name} does not answer ({error})."),
        }
    }

    fn atom(&self, name: &str) -> u32 {
        self.connection
            .intern_atom(false, name.as_bytes())
            .unwrap()
            .reply()
            .unwrap()
            .atom
    }

    /// The mapped X11 window of the process `pid`, once it has one: the window the window
    /// program opened, whether a window manager reparented it or not.
    fn window_of(&self, pid: u32) -> Option<Window> {
        let pid_atom = self.atom("_NET_WM_PID");
        let mut windows: Vec<Window> = self
            .connection
            .setup()
            .roots
            .iter()
            .map(|screen| screen.root)
            .collect();
        while let Some(window) = windows.pop() {
            let Ok(tree) = self.connection.query_tree(window).unwrap().reply() else {
                continue;
            };
            for child in tree.children {
                let owner = self
                    .connection
                    .get_property(false, child, pid_atom, AtomEnum::CARDINAL, 0, 1)
                    .unwrap()
                    .reply()
                    .ok()
                    .and_then(|property| property.value32()?.next());
                let mapped = self
                    .connection
                    .get_window_attributes(child)
                    .unwrap()
                    .reply()
                    .is_ok_and(|attributes| attributes.map_state == MapState::VIEWABLE);
                if owner == Some(pid) && mapped {
                    return Some(child);
                }
                windows.push(child);
            }
        }
        None
    }

    /// The window's pixels, whole, through the shared window reader.
    fn frame(&self, window: Window) -> RgbImage {
        let geometry = window_capture::geometry(&self.connection, window)
            .unwrap_or_else(|error| panic!("The window's geometry: {error:#}"));
        let (width, height) = geometry.size;
        let frame = window_capture::capture(&self.connection, window, width, height)
            .unwrap_or_else(|error| panic!("The window's pixels: {error:#}"));
        RgbImage::from_raw(width.into(), height.into(), frame.into_rgb()).expect("A whole frame")
    }

    /// Expose the whole window, as uncovering it does: the X server asks it to draw again.
    /// No input reaches it.
    fn expose(&self, window: Window) {
        self.connection
            .clear_area(true, window, 0, 0, 0, 0)
            .unwrap();
        self.connection.flush().unwrap();
    }

    /// What the display's clipboard holds as text, read as another program reads it: asked
    /// of whoever holds the clipboard, through the X server. None when nobody holds it.
    fn clipboard(&self) -> Option<String> {
        let connection = &self.connection;
        let root = connection.setup().roots[0].root;
        let reader = connection.generate_id().unwrap();
        connection
            .create_window(
                x11rb::COPY_DEPTH_FROM_PARENT,
                reader,
                root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new(),
            )
            .unwrap();
        let (clipboard, text, into) = (
            self.atom("CLIPBOARD"),
            self.atom("UTF8_STRING"),
            self.atom("CAMPAIGN_WINDOW_READ"),
        );
        connection
            .convert_selection(reader, clipboard, text, into, x11rb::CURRENT_TIME)
            .unwrap();
        connection.flush().unwrap();
        let started = Instant::now();
        let given = loop {
            match connection.poll_for_event().unwrap() {
                Some(Event::SelectionNotify(notice)) if notice.requestor == reader => {
                    break notice.property != x11rb::NONE;
                }
                Some(_) => {}
                None if started.elapsed() > Duration::from_secs(5) => break false,
                None => std::thread::sleep(Duration::from_millis(10)),
            }
        };
        let read = given.then(|| {
            let property = connection
                .get_property(true, reader, into, AtomEnum::ANY, 0, u32::MAX / 4)
                .unwrap()
                .reply()
                .unwrap();
            String::from_utf8(property.value).expect("The clipboard's text is UTF-8")
        });
        connection.destroy_window(reader).unwrap();
        connection.flush().unwrap();
        read
    }

    /// Ask the window to close, as its close button does.
    fn close(&self, window: Window) {
        let (protocols, delete) = (self.atom("WM_PROTOCOLS"), self.atom("WM_DELETE_WINDOW"));
        let event = ClientMessageEvent::new(32, window, protocols, [delete, 0, 0, 0, 0]);
        self.connection
            .send_event(false, window, EventMask::NO_EVENT, event)
            .unwrap();
        self.connection.flush().unwrap();
    }
}

/// A window manager's part in full screen, for a display that runs none, as Xvfb does: a
/// window that asks the window manager for full screen is given the whole screen, as
/// GNOME gives it on the owner's desktop (#106). It hears the request as a window manager
/// does, sent to the screen's root, and changes nothing else. Without it a window that asks
/// for full screen keeps its size.
struct FullScreenGrants {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    granting: Option<std::thread::JoinHandle<()>>,
}

impl FullScreenGrants {
    fn start() -> Self {
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopping = stop.clone();
        let (connection, screen) = RustConnection::connect(None).expect("The display answers");
        let granting = std::thread::spawn(move || {
            let root = connection.setup().roots[screen].clone();
            let atom = |name: &str| {
                connection
                    .intern_atom(false, name.as_bytes())
                    .unwrap()
                    .reply()
                    .unwrap()
                    .atom
            };
            let (state, full) = (atom("_NET_WM_STATE"), atom("_NET_WM_STATE_FULLSCREEN"));
            connection
                .change_window_attributes(
                    root.root,
                    &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY),
                )
                .unwrap();
            connection.flush().unwrap();
            while !stopping.load(std::sync::atomic::Ordering::SeqCst) {
                let Some(event) = connection.poll_for_event().unwrap() else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let Event::ClientMessage(message) = event else {
                    continue;
                };
                // _NET_WM_STATE's data: the action, 1 to add, and the states it names.
                let [action, first, second, ..] = message.data.as_data32();
                if message.type_ != state || action != 1 || ![first, second].contains(&full) {
                    continue;
                }
                connection
                    .configure_window(
                        message.window,
                        &ConfigureWindowAux::new()
                            .x(0)
                            .y(0)
                            .width(u32::from(root.width_in_pixels))
                            .height(u32::from(root.height_in_pixels)),
                    )
                    .unwrap();
                connection
                    .change_property32(
                        PropMode::REPLACE,
                        message.window,
                        state,
                        AtomEnum::ATOM,
                        &[full],
                    )
                    .unwrap();
                connection.flush().unwrap();
            }
        });
        Self {
            stop,
            granting: Some(granting),
        }
    }
}

impl Drop for FullScreenGrants {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(granting) = self.granting.take() {
            let _ = granting.join();
        }
    }
}

/// One run of the route: the public scene of free play with the other seats played by
/// scripts, the GM's opening of beat 1 told, and the owner's window open on Ilse
/// Varrow on the display.
struct Run<'a> {
    display: &'a Display,
    owner: Owner,
    garrow: Agent,
    gm: Agent,
    maren: Agent,
    window: Window,
    pid: u32,
    _folder: tempfile::TempDir,
}

impl<'a> Run<'a> {
    /// The owner types `/window` and the console opens the real window program on the
    /// display, with its waker unless `woken` is false.
    fn opened(display: &'a Display, woken: bool) -> Self {
        Self::opened_in(display, woken, None)
    }

    /// The same, with `look` the look the owner kept, when one is given.
    fn opened_in(display: &'a Display, woken: bool, look: Option<&str>) -> Self {
        let folder = tempfile::Builder::new()
            .prefix("cw-x11-")
            .tempdir()
            .unwrap();
        let data = folder.path();
        if let Some(look) = look {
            let kept = data.join("campaign-unfolded");
            std::fs::create_dir_all(&kept).unwrap();
            std::fs::write(kept.join(campaign_window::look::FILE), look).unwrap();
        }
        let program = data.join("window-program");
        let recorded = data.join("window.pid");
        // The program the console opens: the window itself, which first records its
        // process, so that the route finds its X11 window by it.
        support::install_script(
            &program,
            &format!(
                "#!/usr/bin/env bash\necho $$ > '{}'\nexec '{}' \"$@\"{}\n",
                recorded.display(),
                env!("CARGO_BIN_EXE_campaign-window"),
                if woken { "" } else { " --without-waker" }
            ),
        );
        let mut owner = Owner::launch_with(
            data,
            &args(SEATED),
            [("CAMPAIGN_WINDOW_PROGRAM", program.as_os_str())],
        );
        let garrow = owner.seat_file("Garrow Teague");
        let gm = owner.seat_file("The GM");
        let maren = owner.seat_file("Maren Esk");
        owner.sees("Nothing needs your response now.");
        let (mut gm, garrow) = (Agent::launch(&gm), Agent::launch(&garrow));
        let maren = Agent::launch(&maren);
        opens(&mut gm, 1, MILL);
        owner.sees("Needs your response: Your say in beat 1");
        owner.types("/window");
        owner.sees("You play Ilse Varrow in the window now.");
        let pid = until("the window program to start", || {
            std::fs::read_to_string(&recorded).ok()?.trim().parse().ok()
        });
        let window = until("the window on the display", || display.window_of(pid));
        Self {
            display,
            owner,
            garrow,
            gm,
            maren,
            window,
            pid,
            _folder: folder,
        }
    }

    fn frame(&self) -> RgbImage {
        self.display.frame(self.window)
    }

    /// The frame once it stays the same for [`STILL`], starting from `frame`.
    fn still(&self, mut frame: RgbImage) -> RgbImage {
        let mut since = Instant::now();
        let started = since;
        while since.elapsed() < STILL {
            assert!(
                started.elapsed() < PATIENCE,
                "The window's frame did not stay the same"
            );
            std::thread::sleep(EVERY);
            let next = self.frame();
            if next != frame {
                (frame, since) = (next, Instant::now());
            }
        }
        frame
    }

    /// The window's frame once it has drawn what the table told it: exposed, as uncovering
    /// it does, until exposing it again changes nothing.
    fn drawn(&self) -> RgbImage {
        let mut drawn: Option<RgbImage> = None;
        let started = Instant::now();
        loop {
            self.display.expose(self.window);
            let frame = self.still(self.frame());
            if drawn.as_ref() == Some(&frame) {
                return frame;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "Exposing the window changed it each time"
            );
            drawn = Some(frame);
        }
    }

    /// Garrow speaks aloud and passes in beat 1: a new entry in Ilse's view. When the table
    /// had accepted it.
    fn garrow_speaks(&mut self) -> Instant {
        acts(
            &mut self.garrow,
            "say",
            json!({"beat": 1, "words": "The wheel is turning, and nobody is at the sluice.",
                   "pass": true}),
        );
        Instant::now()
    }

    /// The first frame that differs from `idle` within [`SHOWN_WITHIN`] of `accepted`, and
    /// how long after `accepted` it was read; or, when none did, the last frame read.
    fn changed(
        &self,
        idle: &RgbImage,
        accepted: Instant,
    ) -> Result<(RgbImage, Duration), RgbImage> {
        loop {
            let frame = self.frame();
            if &frame != idle {
                return Ok((frame, accepted.elapsed()));
            }
            if accepted.elapsed() >= SHOWN_WITHIN {
                return Err(frame);
            }
            std::thread::sleep(EVERY);
        }
    }

    /// Give the window the display's keyboard focus, as clicking into it does, and type
    /// with the keyboard: each of `steps` is xdotool's command and its arguments, sent
    /// through the X server's test extension as real keys are.
    fn keyboard(&self, steps: &[&[&str]]) {
        xdotool(&["windowfocus", "--sync", &self.window.to_string()]);
        for step in steps {
            xdotool(step);
        }
    }

    /// Move the pointer to `from` in the window, in its pixels, press its left button, drag
    /// it to `to` and let go, as a hand does, through the X server.
    fn drags(&self, from: (u32, u32), to: (u32, u32)) {
        let window = self.window.to_string();
        let at = |(x, y): (u32, u32)| {
            xdotool(&[
                "mousemove",
                "--window",
                &window,
                &x.to_string(),
                &y.to_string(),
            ]);
            std::thread::sleep(Duration::from_millis(60));
        };
        at(from);
        xdotool(&["mousedown", "1"]);
        std::thread::sleep(Duration::from_millis(60));
        let steps = 8;
        for step in 1..=steps {
            let along = |start: u32, end: u32| {
                (f64::from(start)
                    + (f64::from(end) - f64::from(start)) * f64::from(step) / f64::from(steps))
                .round() as u32
            };
            at((along(from.0, to.0), along(from.1, to.1)));
        }
        xdotool(&["mouseup", "1"]);
    }

    /// The texts of the notes the window keeps for Ilse Varrow, as the journal on disk has
    /// them.
    fn notes(&self) -> Vec<String> {
        let file = self
            ._folder
            .path()
            .join("campaign-unfolded/free-play.journal");
        let Ok(kept) = std::fs::read_to_string(file) else {
            return Vec::new();
        };
        let kept: serde_json::Value = serde_json::from_str(&kept).expect("The journal is JSON");
        kept["Ilse Varrow"]
            .as_object()
            .into_iter()
            .flat_map(|scenes| scenes.values())
            .flat_map(|notes| notes.as_array().cloned().unwrap_or_default())
            .filter_map(|note| note["text"].as_str().map(str::to_owned))
            .collect()
    }

    /// The frame once it differs from `before` and has stayed the same: what `doing` shows.
    fn after(&self, before: &RgbImage, since: Instant, doing: &str) -> RgbImage {
        let (changed, _) = self
            .changed(before, since)
            .unwrap_or_else(|_| panic!("The window did not show {doing}"));
        self.still(changed)
    }

    /// What the GM's seat is told of the scene, where Ilse's question and pass reach.
    fn the_gm_hears(&mut self) -> String {
        acts(&mut self.gm, "get_context", json!({}))
    }

    /// The owner closes the window, and the console plays Ilse again.
    fn closes(mut self) {
        self.display.close(self.window);
        self.owner
            .sees("The window no longer plays Ilse Varrow: you play Ilse Varrow here again.");
    }
}

impl Drop for Run<'_> {
    fn drop(&mut self) {
        // A window still open when the run ends, as when it fails, ends with it.
        let _ = std::process::Command::new("kill")
            .arg(self.pid.to_string())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

/// Run xdotool on the display, which must succeed.
fn xdotool(arguments: &[&str]) {
    let status = std::process::Command::new("xdotool")
        .args(arguments)
        .status()
        .unwrap_or_else(|error| {
            panic!("xdotool, which types in the window, did not start ({error}): install it")
        });
    assert!(status.success(), "xdotool {arguments:?} failed: {status}");
}

/// Wait up to [`PATIENCE`] for `found` to find what it looks for.
fn until<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let started = Instant::now();
    loop {
        if let Some(found) = found() {
            return found;
        }
        assert!(started.elapsed() < PATIENCE, "No sign of {what}");
        std::thread::sleep(EVERY);
    }
}

/// Keep `frame` as `name` in the folder `CAMPAIGN_WINDOW_PICTURES` names, if it names one.
fn keep(frame: &RgbImage, name: &str) {
    if let Some(folder) = std::env::var_os("CAMPAIGN_WINDOW_PICTURES").filter(|f| !f.is_empty()) {
        let path: PathBuf = Path::new(&folder).join(name);
        frame.save(&path).expect("The frame is kept");
    }
}

#[test]
#[ignore = "needs an X11 display: run scripts/real-window"]
fn an_idle_window_shows_a_new_entry_by_itself_and_its_control_without_the_waker_does_not() {
    let display = Display::connect();

    // The route: the window with its waker, idle, and Garrow's say accepted at the table.
    let mut woken = Run::opened(&display, true);
    // The window has its seat's view by now: it reads it as soon as it joins.
    std::thread::sleep(Duration::from_secs(1));
    let idle = woken.drawn();
    keep(&idle, "woken-idle.png");
    let accepted = woken.garrow_speaks();
    let (shown, after) = woken.changed(&idle, accepted).unwrap_or_else(|_| {
        panic!(
            "The idle window did not show Garrow's say within {SHOWN_WITHIN:?} of the table \
             accepting it"
        )
    });
    let shown = woken.still(shown);
    keep(&shown, "woken-shown.png");
    woken.closes();

    // The control: the same run, with the waker turned off.
    let mut control = Run::opened(&display, false);
    std::thread::sleep(Duration::from_secs(1));
    let control_idle = control.drawn();
    keep(&control_idle, "control-idle.png");
    assert!(
        control_idle == idle,
        "The two runs' idle windows differ, so their frames cannot be compared"
    );
    let accepted = control.garrow_speaks();
    let unshown = match control.changed(&control_idle, accepted) {
        Ok((frame, after)) => {
            keep(&frame, "control-changed.png");
            panic!(
                "Without its waker, the idle window changed {after:?} after the table accepted \
                 Garrow's say: something other than the waker draws it, so the route cannot \
                 show that the waker does"
            );
        }
        Err(unshown) => unshown,
    };
    keep(&unshown, "control-unshown.png");
    // The control's window had heard the table all along; exposed, it draws what it heard.
    let exposed = control.drawn();
    keep(&exposed, "control-exposed.png");
    assert!(
        exposed != control_idle,
        "Exposed, the control's window still shows no new entry: the table did not tell it"
    );
    assert!(
        shown == exposed,
        "The woken window did not draw the entry whole: it differs from the frame the same \
         view draws once exposed"
    );
    control.closes();
    println!(
        "With its waker, the idle window showed Garrow's say {after:?} after the table accepted \
         it, with no input. Without the waker, it still showed its idle frame {SHOWN_WITHIN:?} \
         later, and drew the say only once exposed."
    );
}

/// Whether `shown` is `colour`, as the frame reads it.
fn is(shown: [u8; 3], colour: bevy::color::Color) -> bool {
    let [red, green, blue, _] = colour.to_srgba().to_u8_array();
    shown
        .iter()
        .zip([red, green, blue])
        .all(|(shown, colour)| shown.abs_diff(colour) <= 2)
}

#[test]
#[ignore = "needs an X11 display: run scripts/real-window"]
fn the_window_asks_for_full_screen_when_it_opens_and_fills_the_display_it_is_given() {
    let display = Display::connect();
    let root = &display.connection.setup().roots[0];
    let screen = (root.width_in_pixels, root.height_in_pixels);
    let grants = FullScreenGrants::start();
    let size = |run: &Run| {
        window_capture::geometry(&display.connection, run.window)
            .unwrap_or_else(|error| panic!("The window's geometry: {error:#}"))
            .size
    };

    // The window opens asking for full screen, and once given the whole screen it draws
    // across all of it: the rail reaches the screen's right edge, over the ground.
    let run = Run::opened(&display, true);
    until("the window filling the display", || {
        (size(&run) == screen).then_some(())
    });
    let full = run.drawn();
    keep(&full, "full-screen.png");
    assert_eq!(
        (full.width(), full.height()),
        (u32::from(screen.0), u32::from(screen.1))
    );
    let palette = Theme::Dark.palette();
    let right = full.width() - 4;
    assert!(
        is(full.get_pixel(right, 8).0, palette.rail),
        "The rail reaches the screen's right edge: {:?}",
        full.get_pixel(right, 8).0
    );
    assert!(
        is(
            full.get_pixel(right, full.height() - 4).0,
            palette.background
        ),
        "The ground fills the screen's lower right corner"
    );
    run.closes();

    // The control: a window the owner left maximized does not ask for full screen, and
    // keeps a smaller size on a display that grants only full screen.
    let control = Run::opened_in(
        &display,
        true,
        Some("{\"theme\":\"dark\",\"step\":1.0,\"full_screen\":false}\n"),
    );
    let _ = control.drawn();
    std::thread::sleep(Duration::from_secs(2));
    let kept = size(&control);
    assert!(
        kept.0 < screen.0 && kept.1 < screen.1,
        "The maximized window was given full screen: {kept:?}"
    );
    control.closes();
    drop(grants);
    println!(
        "The window asked for full screen as it opened and, given the {}\u{d7}{} screen, drew \
         across all of it; one left maximized asked for none and kept {}\u{d7}{}.",
        screen.0, screen.1, kept.0, kept.1
    );
}

#[test]
#[ignore = "needs an X11 display: run scripts/real-window"]
fn real_keyboard_typing_reaches_the_composer_only_ctrl_enter_sends_and_ctrl_g_and_ctrl_t_turn_it() {
    let display = Display::connect();
    // The whole window on the display: the composer stands at its foot.
    let _grants = FullScreenGrants::start();
    let mut run = Run::opened(&display, true);
    std::thread::sleep(Duration::from_secs(1));
    let idle = run.drawn();
    keep(&idle, "typing-idle.png");

    // From the words, which have focus, Tab to the pass and Space chooses it: the say is
    // ready to send. Tab on, past the journal's line that starts a note, which is a stop of
    // its own since the journal came (#108), and the start, back to the words.
    let chose = Instant::now();
    run.keyboard(&[&["key", "--delay", "200", "Tab", "Tab", "space"]]);
    let (chosen, _) = run
        .changed(&idle, chose)
        .unwrap_or_else(|_| panic!("The real keys did not reach the window"));
    let chosen = run.still(chosen);
    keep(&chosen, "typing-pass-chosen.png");
    run.keyboard(&[&["key", "--delay", "200", "Tab", "Tab", "Tab", "Tab"]]);

    // The owner types two lines of words, with Enter between them: Enter makes a new line
    // and sends nothing, though the say is ready.
    let typed = Instant::now();
    run.keyboard(&[
        &["type", "--delay", "30", "Who keeps a lamp lit"],
        &["key", "Return"],
        &["type", "--delay", "30", "at this hour?"],
    ]);
    let (shown, _) = run
        .changed(&chosen, typed)
        .unwrap_or_else(|_| panic!("The typed words did not reach the window"));
    let shown = run.still(shown);
    keep(&shown, "typing-typed.png");
    std::thread::sleep(Duration::from_secs(1));
    let heard = run.the_gm_hears();
    assert!(
        !holds(&heard, "keeps a lamp lit") && !heard.contains("Ilse Varrow passes."),
        "Enter sent the say:\n{heard}"
    );

    // Ctrl+Enter sends it.
    run.keyboard(&[&["key", "ctrl+Return"]]);
    let said = until("the GM hearing Ilse's say", || {
        let heard = run.the_gm_hears();
        heard.contains("Ilse Varrow passes.").then_some(heard)
    });
    assert!(
        said.contains("Ilse Varrow: \"Who keeps a lamp lit\nat this hour?\""),
        "The say reached the table as typed:\n{said}"
    );
    let sent = run.still(run.frame());
    keep(&sent, "typing-sent.png");

    // Ctrl+G, which xdotool gives in one burst, turns the composer to a question: the say is
    // had and the beat is open. The owner types it, and Ctrl+Enter asks it of the GM.
    let turned = Instant::now();
    run.keyboard(&[&["key", "ctrl+g"]]);
    let (asking, _) = run
        .changed(&sent, turned)
        .unwrap_or_else(|_| panic!("Ctrl+G did not turn the composer to a question"));
    let asking = run.still(asking);
    keep(&asking, "typing-asking.png");
    // Ctrl+Enter follows the last key at once, as a quick hand gives it.
    run.keyboard(&[
        &["type", "--delay", "30", "Is anyone at the sluice?"],
        &["key", "ctrl+Return"],
    ]);
    let asked = until("the GM hearing Ilse's question", || {
        let heard = run.the_gm_hears();
        heard.contains("Ilse Varrow asks the GM").then_some(heard)
    });
    assert!(
        asked
            .lines()
            .any(|line| line.ends_with("Ilse Varrow asks the GM: Is anyone at the sluice?")),
        "The question reached the table as typed, with nothing the chord typed:\n{asked}"
    );
    // A question begun, Ctrl+G away from it and back leaves its draft as typed: the chord
    // types nothing into the field that has focus. The owner waits to see each step, as a
    // hand does.
    let ready = run.still(run.frame());
    let typed = Instant::now();
    run.keyboard(&[&["type", "--delay", "30", "Who"]]);
    let (begun, _) = run
        .changed(&ready, typed)
        .unwrap_or_else(|_| panic!("The question's first word was not drawn"));
    let mut shown = run.still(begun);
    for way in ["back to the say", "to the question again"] {
        let turned = Instant::now();
        run.keyboard(&[&["key", "ctrl+g"]]);
        let (turn, _) = run
            .changed(&shown, turned)
            .unwrap_or_else(|_| panic!("Ctrl+G did not turn the composer {way}"));
        shown = run.still(turn);
    }
    run.keyboard(&[
        &["type", "--delay", "30", " opened the sluice?"],
        &["key", "ctrl+Return"],
    ]);
    let asked = until("the GM hearing Ilse's second question", || {
        let heard = run.the_gm_hears();
        heard.contains("opened the sluice?").then_some(heard)
    });
    assert!(
        asked
            .lines()
            .any(|line| line.ends_with("Ilse Varrow asks the GM: Who opened the sluice?")),
        "The question's draft came back from the say as typed:\n{asked}"
    );
    let asked = run.still(run.frame());
    keep(&asked, "typing-asked.png");

    // Ctrl+T, in one burst as well, switches the window to the light theme.
    let switched = Instant::now();
    run.keyboard(&[&["key", "ctrl+t"]]);
    let (light, _) = run
        .changed(&asked, switched)
        .unwrap_or_else(|_| panic!("Ctrl+T did not switch the theme"));
    let light = run.still(light);
    keep(&light, "typing-light.png");
    let [red, green, blue, _] = Theme::Light.palette().background.to_srgba().to_u8_array();
    let corner = light.get_pixel(4, light.height() - 4).0;
    assert!(
        corner
            .iter()
            .zip([red, green, blue])
            .all(|(shown, light)| shown.abs_diff(light) <= 2),
        "The window's ground is the light theme's: {corner:?}"
    );
    run.closes();
    println!(
        "Real keys typed two lines into the composer; Enter sent nothing, and Ctrl+Enter sent the say as typed. Ctrl+G turned the composer to a question, asked as typed with Ctrl+Enter at once after its last key; a question's draft came back from the say as typed; and Ctrl+T switched the theme."
    );
}

#[test]
#[ignore = "needs an X11 display: run scripts/real-window"]
fn a_whisper_with_both_parts_of_an_attempt_is_written_and_sent_with_real_keys_alone() {
    let display = Display::connect();
    let _grants = FullScreenGrants::start();
    let mut run = Run::opened(&display, true);
    std::thread::sleep(Duration::from_secs(1));
    let mut shown = run.drawn();
    let steps: [(&str, &[&[&str]]); 5] = [
        // Back from the words, which have focus, to "Whisper to…".
        (
            "the companions to whisper to",
            &[&["key", "--delay", "200", "shift+Tab", "space"]],
        ),
        // On from it, past Garrow, to Maren, and to the words.
        (
            "the whisper's words",
            &[
                &["key", "--delay", "200", "Tab", "Tab", "space", "Tab"],
                &["type", "--delay", "30", "Watch his hands."],
            ],
        ),
        (
            "the attempt's fields",
            &[&["key", "--delay", "200", "Tab", "space"]],
        ),
        // The attempt gives its first field the focus.
        (
            "the visible part",
            &[&["type", "--delay", "30", "Walks up to him."]],
        ),
        (
            "the hidden part",
            &[
                &["key", "--delay", "200", "Tab"],
                &["type", "--delay", "30", "Reaches for the coil."],
            ],
        ),
    ];
    for (what, keys) in steps {
        let pressed = Instant::now();
        run.keyboard(keys);
        shown = run.after(&shown, pressed, what);
    }
    keep(&shown, "whisper-by-keyboard.png");
    run.keyboard(&[&["key", "ctrl+Return"]]);
    let heard = until("the GM hearing Ilse's say", || {
        let heard = run.the_gm_hears();
        heard.contains("Walks up to him.").then_some(heard)
    });
    for told in [
        "whispers to Maren Esk: \"Watch his hands.\"",
        "Reaches for the coil.",
    ] {
        assert!(heard.contains(told), "{told:?} in:\n{heard}");
    }
    run.closes();
}

/// The words of the GM's opening, the first line of words in the window's ink below the
/// rail: each as its left and right edge, and the line's middle, in the window's pixels. The
/// opening is the line's last stretch of drawn columns, after the GM's name and mark; within
/// it the `count - 1` widest gaps are the spaces between its `count` words.
fn opening_words(frame: &RgbImage, count: usize) -> (Vec<(u32, u32)>, u32) {
    let (width, height) = frame.dimensions();
    let columns = width / 4..width * 3 / 4;
    // Ink, not the softer colours of labels and the composer's amber.
    let ink = |x: u32, y: u32| frame.get_pixel(x, y).0.iter().all(|channel| *channel > 180);
    let drawn = |x: u32, y: u32| frame.get_pixel(x, y).0.iter().any(|channel| *channel > 90);
    let inked = |y: u32| columns.clone().any(|x| ink(x, y));
    let top = (height / 10..height / 2)
        .find(|y| inked(*y))
        .expect("A line of words below the rail");
    let bottom = (top..height / 2).find(|y| !inked(*y)).unwrap();
    // Runs of drawn columns, split by any column with nothing drawn.
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for x in columns {
        if !(top..bottom).any(|y| drawn(x, y)) {
            continue;
        }
        match runs.last_mut() {
            Some(run) if x == run.1 + 1 => run.1 = x,
            _ => runs.push((x, x)),
        }
    }
    // The opening begins after the last gap wider than a space: the one after the GM's mark.
    let begins = runs
        .windows(2)
        .rposition(|pair| pair[1].0 - pair[0].1 > 12)
        .map_or(0, |at| at + 1);
    let runs = &runs[begins..];
    let mut gaps: Vec<(u32, usize)> = runs
        .windows(2)
        .enumerate()
        .map(|(at, pair)| (pair[1].0 - pair[0].1, at))
        .collect();
    assert!(
        gaps.len() + 1 >= count,
        "The opening shows {} runs: {runs:?}",
        runs.len()
    );
    gaps.sort_by(|one, other| other.cmp(one));
    let mut spaces: Vec<usize> = gaps[..count - 1].iter().map(|(_, at)| *at).collect();
    spaces.sort_unstable();
    let mut words = Vec::new();
    let mut first = 0;
    for space in spaces.into_iter().chain([runs.len() - 1]) {
        words.push((runs[first].0, runs[space].1));
        first = space + 1;
    }
    (words, (top + bottom) / 2)
}

#[test]
#[ignore = "needs an X11 display: run scripts/real-window"]
fn words_dragged_with_the_pointer_or_selected_with_shift_and_the_arrows_are_kept_and_copied_to_the_display_s_clipboard()
 {
    let display = Display::connect();
    // The window fills the screen, as it does on the owner's desktop.
    let _grants = FullScreenGrants::start();
    let mut run = Run::opened(&display, true);
    std::thread::sleep(Duration::from_secs(1));
    let idle = run.drawn();
    // The say is made ready with a pass, and the words have focus again, two steps back.
    run.keyboard(&[&["key", "--delay", "200", "Tab", "Tab", "space"]]);
    let chosen = run.after(&idle, Instant::now(), "the pass chosen");
    run.keyboard(&[&["key", "--delay", "200", "shift+Tab", "shift+Tab"]]);
    let ready = run.still(run.frame());

    // The pointer drags from "drums" to "yard" in the opening: the choices show above the
    // words, in both themes, and Ctrl+J keeps exactly the words dragged.
    let opening = "Rain drums on the yard of Sallow Mill.";
    let (words, middle) = opening_words(&chosen, opening.split(' ').count());
    let dragged = Instant::now();
    run.drags((words[1].0 + 1, middle), (words[4].1 - 1, middle));
    let selected = run.after(&ready, dragged, "the words dragged over");
    keep(&selected, "selection-dark.png");
    let switched = Instant::now();
    run.keyboard(&[&["key", "ctrl+t"]]);
    let light = run.after(&selected, switched, "the light theme");
    keep(&light, "selection-light.png");
    let switched = Instant::now();
    run.keyboard(&[&["key", "ctrl+t"]]);
    run.after(&light, switched, "the dark theme again");
    run.keyboard(&[&["key", "ctrl+j"]]);
    let kept = until("the dragged words in the journal", || {
        let notes = run.notes();
        (!notes.is_empty()).then_some(notes)
    });
    assert_eq!(
        kept,
        ["drums on the yard"],
        "The words dragged, as they were said"
    );

    // Alt+Up marks the opening, the last entry in view, in both themes. Ctrl with Shift and
    // the right arrow selects a word at a time from its start, Shift and the arrow a
    // character, and Ctrl+J keeps exactly them.
    let shown = run.still(run.frame());
    let marking = Instant::now();
    run.keyboard(&[&["key", "alt+Up"]]);
    let marked = run.after(&shown, marking, "the entry marked");
    keep(&marked, "marked-dark.png");
    let switched = Instant::now();
    run.keyboard(&[&["key", "ctrl+t"]]);
    let light = run.after(&marked, switched, "the light theme");
    keep(&light, "marked-light.png");
    let switched = Instant::now();
    run.keyboard(&[&["key", "ctrl+t"]]);
    run.after(&light, switched, "the dark theme again");
    run.keyboard(&[&[
        "key",
        "--delay",
        "120",
        "ctrl+shift+Right",
        "ctrl+shift+Right",
        "shift+Right",
        "shift+Right",
        "ctrl+j",
    ]]);
    let kept = until("the selected words in the journal", || {
        let notes = run.notes();
        (notes.len() == 2).then_some(notes)
    });
    assert_eq!(
        kept[1], "Rain drums o",
        "The words selected, as they were said"
    );

    // Ctrl+C copies the words selected to the display's clipboard, where another program
    // reads them. Escape gives the composer's words their focus back, and Ctrl+V pastes them
    // there; Ctrl+A and Ctrl+X cut what the field holds to the same clipboard, and Ctrl+V
    // pastes it back. Ctrl+Enter sends it as it was pasted.
    run.keyboard(&[&[
        "key",
        "--delay",
        "120",
        "alt+Up",
        "ctrl+shift+Right",
        "ctrl+shift+Right",
        "ctrl+shift+Right",
        "ctrl+c",
    ]]);
    let copied = until("the words on the clipboard", || {
        display.clipboard().filter(|text| text == "Rain drums on")
    });
    assert_eq!(copied, "Rain drums on");
    run.keyboard(&[
        &["key", "--delay", "120", "Escape", "ctrl+v"],
        &["type", "--delay", "30", " the"],
        &["key", "--delay", "120", "ctrl+a", "ctrl+x"],
    ]);
    let cut = until("the cut words on the clipboard", || {
        display
            .clipboard()
            .filter(|text| text == "Rain drums on the")
    });
    assert_eq!(cut, "Rain drums on the");
    run.keyboard(&[&["key", "--delay", "120", "ctrl+v", "ctrl+Return"]]);
    let said = until("the GM hearing Ilse's say", || {
        let heard = run.the_gm_hears();
        heard.contains("Ilse Varrow passes.").then_some(heard)
    });
    assert!(
        said.contains("Ilse Varrow: \"Rain drums on the\""),
        "The say reached the table as it was pasted:\n{said}"
    );
    assert_eq!(run.notes().len(), 2, "Copying kept nothing");
    keep(&run.still(run.frame()), "selection-pasted.png");
    run.closes();
    println!(
        "The pointer dragged over four words and Ctrl+J kept exactly them; Alt+Up marked the opening, Shift and Ctrl with the arrows selected within it, and Ctrl+J kept exactly what they selected; Ctrl+C copied words that another program read from the display's clipboard, Ctrl+V pasted them into the composer, Ctrl+A and Ctrl+X cut the field to the same clipboard, and the say was sent as pasted."
    );
}

/// The caret in `frame`: the top and the bottom of the widest solid bar of the caret's colour
/// in the window's left quarter, which the journal fills. The outline of the note being
/// written has the same colour, and its sides are longer than a line.
fn caret_in(frame: &RgbImage) -> Option<(u32, u32)> {
    let colour = Theme::Dark.palette().open;
    let mut bars: Vec<(u32, u32, u32, u32)> = Vec::new();
    for x in 0..frame.width() / 4 {
        let mut y = 0;
        while y < frame.height() {
            let top = y;
            while y < frame.height() && is(frame.get_pixel(x, y).0, colour) {
                y += 1;
            }
            if y - top >= 8 {
                match bars
                    .iter_mut()
                    .find(|bar| bar.1 + 1 == x && (bar.2, bar.3) == (top, y))
                {
                    Some(bar) => bar.1 = x,
                    None => bars.push((x, x, top, y)),
                }
            }
            y += 1;
        }
    }
    bars.into_iter()
        .filter(|(from, to, top, bottom)| to > from && bottom - top <= 40)
        .max_by_key(|(from, to, ..)| to - from)
        .map(|(_, _, top, bottom)| (top, bottom))
}

#[test]
#[ignore = "needs an X11 display: run scripts/real-window"]
fn lines_pasted_into_a_note_past_the_journal_s_end_leave_the_caret_s_line_in_sight() {
    let display = Display::connect();
    let _grants = FullScreenGrants::start();
    let run = Run::opened(&display, true);
    std::thread::sleep(Duration::from_secs(1));
    let idle = run.drawn();
    let writing = Instant::now();
    run.keyboard(&[
        &["key", "--delay", "200", "ctrl+n"],
        &["type", "--delay", "30", "line"],
    ]);
    let one = run.after(&idle, writing, "a note being written");
    let (top, bottom) = caret_in(&one).expect("The caret shows in a note of one line");
    let line = bottom - top;

    // More lines than the journal can show, copied, and pasted at the note's end at once.
    let lines = one.height() / line + 5;
    let mut typed = vec!["key", "--delay", "12"];
    for _ in 1..lines {
        typed.extend(["Return", "x"]);
    }
    run.keyboard(&[&typed, &["key", "--delay", "120", "ctrl+a", "ctrl+c"]]);
    until("the note's lines on the clipboard", || {
        display
            .clipboard()
            .filter(|text| text.lines().count() == lines as usize)
    });
    run.keyboard(&[&["key", "--delay", "120", "ctrl+a", "BackSpace"]]);
    until("the note empty", || run.notes().is_empty().then_some(()));
    let emptied = run.still(run.frame());
    assert!(caret_in(&emptied).is_some_and(|(_, bottom)| bottom < one.height() / 2));
    let pasting = Instant::now();
    run.keyboard(&[&["key", "ctrl+v"]]);
    let pasted = run.after(&emptied, pasting, "the lines pasted");
    keep(&pasted, "note-pasted.png");
    assert_eq!(run.notes()[0].lines().count(), lines as usize);
    let (top, bottom) = caret_in(&pasted).expect("The caret shows once the lines are pasted");
    // Drawn on without any more input until the note had grown to its lines.
    assert!(
        bottom > one.height() / 2,
        "The caret is in the note's last line"
    );
    assert_eq!(bottom - top, line, "The caret's line is whole");

    // From there it goes up to the note's first line, and the notes with it.
    let going = Instant::now();
    run.keyboard(&[&["key", "ctrl+Home"]]);
    let first = run.after(&pasted, going, "the note's first line");
    keep(&first, "note-pasted-first-line.png");
    let (top, bottom) = caret_in(&first).expect("The caret shows in the note's first line");
    assert_eq!(bottom - top, line, "The caret's line is whole");

    // Drawn larger, the note grows to its lines by itself: exposing the window, which draws
    // it again, changes nothing.
    let growing = Instant::now();
    run.keyboard(&[&["key", "ctrl+equal"]]);
    let larger = run.after(&first, growing, "larger text");
    keep(&larger, "note-pasted-larger.png");
    assert!(run.drawn() == larger, "The larger note was not drawn whole");
    run.closes();
    println!(
        "{lines} lines pasted into a note with Ctrl+V, more than the journal shows, left the \
         caret's line whole in sight, and Ctrl+Home brought the note's first line in."
    );
}

#[test]
#[ignore = "needs an X11 display: run scripts/real-window"]
fn real_keys_typed_in_a_note_stay_in_it_as_the_next_beat_opens_and_the_look_changes() {
    let display = Display::connect();
    let _grants = FullScreenGrants::start();
    let mut run = Run::opened(&display, true);
    std::thread::sleep(Duration::from_secs(1));
    run.drawn();
    // The pass chosen, the owner begins a note and has their say from it.
    run.keyboard(&[
        &["key", "--delay", "200", "Tab", "Tab", "space", "ctrl+n"],
        &["type", "--delay", "30", "she lied "],
        &["key", "--delay", "200", "ctrl+Return"],
    ]);
    until("the GM hearing Ilse's pass", || {
        let heard = run.the_gm_hears();
        heard.contains("Ilse Varrow passes.").then_some(())
    });

    // They write on while the others speak and the GM opens the next beat.
    let words = "about the wheel, and her brother is not asleep at all, ".repeat(2);
    let had = run.drawn();
    std::thread::scope(|threads| {
        let typing = threads.spawn(|| xdotool(&["type", "--delay", "60", &words]));
        acts(&mut run.garrow, "say", json!({"beat": 1, "pass": true}));
        acts(&mut run.maren, "say", json!({"beat": 1, "pass": true}));
        opens(&mut run.gm, 2, "The wheel stops.");
        assert!(!typing.is_finished(), "The beat opened after the last key");
        typing.join().unwrap();
    });
    let opened = run.still(run.frame());
    assert!(opened != had);
    keep(&opened, "note-as-a-beat-opens.png");
    let mut text = format!("she lied {words}");
    until("every key in the note", || {
        (run.notes() == [text.as_str()]).then_some(())
    });

    // The text grows and shrinks and the theme turns between one word and the next.
    for chord in ["ctrl+equal", "ctrl+t", "ctrl+minus", "ctrl+t", "F11", "F11"] {
        run.keyboard(&[&["key", chord], &["type", "--delay", "30", "x"]]);
        std::thread::sleep(Duration::from_millis(300));
        text.push('x');
    }
    until("every key after a change of the look in the note", || {
        (run.notes() == [text.as_str()]).then_some(())
    });
    keep(&run.drawn(), "note-after-the-look.png");
    run.closes();
    println!(
        "{} keys typed in a note stayed in it as the next beat opened, and one after each of \
         six changes of the look.",
        words.len()
    );
}
