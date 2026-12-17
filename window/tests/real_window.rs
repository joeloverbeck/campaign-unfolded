//! The real window on an X11 display, beside a running table whose other seats are
//! scripted: an idle window shows a new entry by itself. The window sleeps until something
//! happens to it, and the table's answer to its held follow wakes it through the shared
//! window waker. The control, the same run with the waker turned off, must not show the
//! entry, which shows that nothing else draws the sleeping window. The window's pixels are
//! read through the shared window reader. And real keyboard typing, which xdotool sends
//! through the X server as a keyboard does, reaches the composer, and its chords turn the
//! composer to a question and switch the theme.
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
    EventMask, MapState, PropMode, Window,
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

/// One run of the route: the public scene of free play with the GM and Garrow played by
/// scripted seats, the GM's opening of beat 1 told, and the owner's window open on Ilse
/// Varrow on the display.
struct Run<'a> {
    display: &'a Display,
    owner: Owner,
    garrow: Agent,
    _gm: Agent,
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
        owner.sees("Nothing needs your response now.");
        let (mut gm, garrow) = (Agent::launch(&gm), Agent::launch(&garrow));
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
            _gm: gm,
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

    /// What Garrow's seat is told of the scene.
    fn garrow_hears(&mut self) -> String {
        acts(&mut self.garrow, "get_context", json!({}))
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
    let mut run = Run::opened(&display, true);
    std::thread::sleep(Duration::from_secs(1));
    let idle = run.drawn();
    keep(&idle, "typing-idle.png");

    // From the words, which have focus, Tab to the pass and Space chooses it: the say is
    // ready to send. Tab on, past the start, back to the words.
    let chose = Instant::now();
    run.keyboard(&[&["key", "--delay", "200", "Tab", "Tab", "space"]]);
    let (chosen, _) = run
        .changed(&idle, chose)
        .unwrap_or_else(|_| panic!("The real keys did not reach the window"));
    let chosen = run.still(chosen);
    keep(&chosen, "typing-pass-chosen.png");
    run.keyboard(&[&["key", "--delay", "200", "Tab", "Tab", "Tab"]]);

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
    let heard = run.garrow_hears();
    assert!(
        !holds(&heard, "keeps a lamp lit") && !heard.contains("Ilse Varrow passes."),
        "Enter sent the say:\n{heard}"
    );

    // Ctrl+Enter sends it.
    run.keyboard(&[&["key", "ctrl+Return"]]);
    let said = until("Garrow hearing Ilse's say", || {
        let heard = run.garrow_hears();
        heard.contains("Ilse Varrow passes.").then_some(heard)
    });
    assert!(
        said.contains("Ilse Varrow: \"Who keeps a lamp lit\nat this hour?\""),
        "The say reached the table as typed:\n{said}"
    );
    let sent = run.still(run.frame());
    keep(&sent, "typing-sent.png");

    // Ctrl+G, which xdotool gives in one burst, turns the composer to a question: the say is
    // had and the beat is open. The owner types it, and Ctrl+Enter asks it of the GM, for
    // everyone here.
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
    let asked = until("Garrow hearing Ilse's question", || {
        let heard = run.garrow_hears();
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
    let asked = until("Garrow hearing Ilse's second question", || {
        let heard = run.garrow_hears();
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
