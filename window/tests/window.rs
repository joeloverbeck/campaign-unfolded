//! The journal while a note is written in it, in the real window: the owner types `/window`
//! at the console of a running table, and the window opens without a display and is driven
//! through the shared agent seat.
//!
//! Each test here guards against a fault that was seen in the window and that nothing cheaper
//! shows. They draw on the GPU, so hosted CI leaves them out. They need the table's programs,
//! which `cargo test --workspace` builds beside the window.

#[path = "../../table/tests/support/mod.rs"]
mod support;

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use support::free::{SEATED, args, opens};
use support::play::{Agent, Owner};
use unfolded_seat_client::Connection;

/// How long the window may take to start, to answer or to show what the table told it.
const PATIENCE: Duration = Duration::from_secs(120);

/// One window at a time: each draws on the GPU.
static ONE_WINDOW: Mutex<()> = Mutex::new(());

/// What the GM opens the scene with, and its place in Ilse's history: after the beat's rule.
const OPENING: &str = "The millrace roars under the boards, and one lamp burns in the house.";
const ENTRY: usize = 1;

/// The owner's window, at its smallest size, on a table where the GM has opened the first beat.
/// It ends with its test.
struct Window {
    owner: Owner,
    socket: PathBuf,
    _folder: tempfile::TempDir,
    _one: MutexGuard<'static, ()>,
}

impl Window {
    fn opened() -> Self {
        let one = ONE_WINDOW.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = tempfile::Builder::new().prefix("cw-").tempdir().unwrap();
        let data = folder.path();
        let (socket, program) = (data.join("window.sock"), data.join("window-program"));
        let log = data.join("campaign-unfolded/free-play.window.log");
        // Without a display, so that nothing it copies reaches the desktop's clipboard.
        support::install_script(
            &program,
            &format!(
                "#!/bin/sh\necho $$ > '{}'\nexec env -u DISPLAY -u WAYLAND_DISPLAY '{}' \"$@\" --agent-seat \
                 --seat-size 1280x720 --socket '{}'\n",
                socket.with_extension("pid").display(),
                env!("CARGO_BIN_EXE_campaign-window"),
                socket.display()
            ),
        );
        let mut owner = Owner::launch_with(
            data,
            &args(SEATED),
            [("CAMPAIGN_WINDOW_PROGRAM", program.as_os_str())],
        );
        let gm = owner.seat_file("The GM");
        opens(&mut Agent::launch(&gm), 1, OPENING);
        owner.sees("Needs your response: Your say in beat 1");
        let mut window = Self {
            owner,
            socket,
            _folder: folder,
            _one: one,
        };
        window.starts(&log);
        let shown = window.until(
            "the opening, and the composer for the owner's say",
            |shown| {
                shown["observation"]["stream"][ENTRY]["text"] == OPENING
                    && shown["observation"]["composer"]["form"] == "say"
            },
        );
        assert_eq!(journal(&shown)["folded"], false, "{shown:#}");
        window
    }

    /// The owner types `/window`, and the window's seat is ready, as its `log` says.
    fn starts(&mut self, log: &Path) {
        self.owner.types("/window");
        self.owner.sees("Opening a window for Ilse Varrow.");
        let started = Instant::now();
        loop {
            let said = std::fs::read_to_string(log).unwrap_or_default();
            if said.contains("\"status\":\"ready\"") {
                return;
            }
            assert!(
                !said.contains("\"status\":\"refused\"") && started.elapsed() < PATIENCE,
                "The window's seat did not start:\n{said}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Ask the window's seat `request`, which must be answered with `status`: the answer.
    fn asks(&self, request: &Value, status: &str) -> Value {
        let started = Instant::now();
        let line = Connection::open(&self.socket)
            .expect("The window's seat listens")
            .ask(&request.to_string(), || {
                if started.elapsed() < PATIENCE {
                    Ok(())
                } else {
                    Err("The window's seat did not answer")
                }
            })
            .expect("The window's seat answers")
            .expect("The window's seat answers with a line");
        let answer: Value = serde_json::from_slice(&line).expect("The seat answers in JSON");
        assert_eq!(answer["status"], status, "{request}: {answer:#}");
        answer
    }

    /// Let the window draw what it was told and come to rest: its report and layout.
    fn settled(&self) -> Value {
        let settled = self.asks(&json!({"op": "settle"}), "settled");
        assert_eq!(settled["settled"], true, "{settled:#}");
        settled
    }

    /// Settle until the window shows what `done` looks for: that report and layout.
    fn until(&self, what: &str, done: impl Fn(&Value) -> bool) -> Value {
        let started = Instant::now();
        loop {
            let shown = self.asks(&json!({"op": "settle"}), "settled");
            if shown["settled"] == true && done(&shown) {
                return shown;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The window never showed {what}: {shown:#}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Do `request` at the window's present revision, and let the window settle.
    fn does(&self, mut request: Value, status: &str) -> Value {
        request["revision"] = self.settled()["revision"].clone();
        self.asks(&request, status);
        self.settled()
    }

    /// Press the component `name`, as the pointer does.
    fn presses(&self, name: &str) -> Value {
        self.does(json!({"op": "activate", "component": name}), "activated")
    }

    /// Press the key `key`.
    fn keys(&self, key: &str) -> Value {
        self.does(json!({"op": "key", "key": key}), "pressed")
    }

    /// Type `text` key by key, with a new line as Enter.
    fn types(&self, text: &str) -> Value {
        for typed in text.chars() {
            match typed {
                ' ' => self.keys("Space"),
                '\n' => self.keys("Enter"),
                typed => self.keys(&typed.to_string()),
            };
        }
        self.settled()
    }

    /// Turn the wheel by `lines` over the component `name`, upward when positive.
    fn scrolls(&self, name: &str, lines: f32) -> Value {
        let turned = json!({"op": "scroll", "component": name, "y": lines});
        self.does(turned, "scrolled")
    }

    /// Rest the pointer on the GM's opening and press the control that keeps it as a note.
    fn keeps_the_opening(&self) -> Value {
        let entry = json!({"op": "point", "component": format!("entry:{ENTRY}")});
        self.does(entry, "pointed");
        self.presses(&format!("journal:keep:{ENTRY}"))
    }

    /// Keep the GM's opening until the notes are twice as tall as the journal's list.
    fn fills_the_journal(&self) -> Value {
        for _ in 0..40 {
            let kept = self.keeps_the_opening();
            let (from, to) = list(&kept);
            if scrolled(&kept) > to - from {
                return kept;
            }
        }
        panic!("Forty notes did not fill the journal");
    }

    /// Drag over the first three words of the GM's opening, which selects them.
    fn selects_words(&self) -> Value {
        let shown = self.settled();
        let entries = shown["table"]["selection"]["words"].as_array().unwrap();
        let entry = entries.iter().find(|shown| shown["entry"] == ENTRY);
        let words = &entry.expect("The opening shows its words")["words"];
        let (first, third) = (rect(&words[0]), rect(&words[2]));
        let selected = self.does(
            json!({"op": "drag", "component": format!("word:{ENTRY}:0"), "button": "left",
                   "x": third[0] + third[2] - first[0] - 2.0, "y": 0.0}),
            "dragged",
        );
        let selection = &selected["observation"]["selection"];
        assert_eq!(selection["words"], "The millrace roars", "{selection:#}");
        selected
    }

    /// Press the look's control `choice` in the sitting panel, and shut the panel again where
    /// it is folded.
    fn looks(&self, choice: &str) -> Value {
        let sitting = |shown: &Value| shown["table"]["sitting"].clone();
        let press = json!({"op": "activate", "choice": "sitting"});
        let shown = sitting(&self.settled());
        if shown["folded"] == true && shown["open"] == false {
            self.does(press.clone(), "activated");
        }
        let changed = self.does(json!({"op": "activate", "choice": choice}), "activated");
        if sitting(&changed)["folded"] == true && sitting(&changed)["open"] == true {
            return self.does(press, "activated");
        }
        changed
    }
}

impl Drop for Window {
    /// Tell the window to quit, and kill it if it has not ended soon after.
    fn drop(&mut self) {
        let asked = Instant::now();
        let soon = || {
            (asked.elapsed() < Duration::from_secs(5))
                .then_some(())
                .ok_or(())
        };
        if let Ok(connection) = Connection::open(&self.socket) {
            let _ = connection.ask(r#"{"op":"quit"}"#, soon);
        }
        let Ok(pid) = std::fs::read_to_string(self.socket.with_extension("pid")) else {
            return;
        };
        let runs = || {
            std::fs::read_to_string(format!("/proc/{}/stat", pid.trim()))
                .is_ok_and(|stat| !stat.contains(") Z "))
        };
        while runs() {
            if soon().is_err() {
                let _ = Command::new("kill").args(["-KILL", pid.trim()]).status();
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// A rectangle in a layout: its left, top, width and height, in logical pixels.
fn rect(at: &Value) -> [f64; 4] {
    [0, 1, 2, 3].map(|side| {
        at[side]
            .as_f64()
            .unwrap_or_else(|| panic!("{at} is no rectangle"))
    })
}

/// Where the journal stands.
fn journal(shown: &Value) -> &Value {
    &shown["table"]["journal"]
}

/// The top and the bottom of the journal's list of notes.
fn list(shown: &Value) -> (f64, f64) {
    let [_, top, _, height] = rect(&journal(shown)["list"]);
    (top, top + height)
}

/// The top and the bottom of the line with the caret in the note being written.
fn caret(shown: &Value) -> (f64, f64) {
    let caret = &journal(shown)["caret"];
    let side = |side: &str| caret[side].as_f64().expect("A note is being written");
    (side("top"), side("bottom"))
}

/// Whether the line with the caret is wholly inside the list, with half a pixel for rounding.
fn caret_shows(shown: &Value) -> bool {
    let ((top, bottom), (from, to)) = (caret(shown), list(shown));
    top >= from - 0.5 && bottom <= to + 0.5
}

/// How far down the notes are scrolled: how far the first stands above the list's top.
fn scrolled(shown: &Value) -> f64 {
    let notes = journal(shown)["notes"].as_array().unwrap();
    let first = notes.iter().find(|note| note["name"] == "journal:note:0");
    list(shown).0 - rect(&first.expect("The first note is drawn")["at"])[1]
}

/// The notes' texts, in order.
fn notes(shown: &Value) -> Vec<&str> {
    let notes = shown["observation"]["journal"]["notes"].as_array().unwrap();
    notes
        .iter()
        .map(|note| note["text"].as_str().unwrap())
        .collect()
}

/// The owner's sitting of 2026-12-22 (#118): a note written at the end of a full journal grew
/// out of sight.
#[test]
fn the_line_being_written_stays_in_sight_at_the_end_of_a_full_journal() {
    let window = Window::opened();
    window.fills_the_journal();
    let mut written = window.presses("journal:write");
    assert!(caret_shows(&written), "{:#}", journal(&written));
    let ((top, bottom), (from, to)) = (caret(&written), list(&written));
    let lines = ((to - from) / (bottom - top)) as usize + 1;
    // Until the note is taller than the list.
    for line in 0..lines {
        written = window.types("a\n");
        assert!(
            caret_shows(&written),
            "Line {line} is out of sight: {:?} in {:?}",
            caret(&written),
            list(&written)
        );
    }
    // And as the caret goes back up to its first line.
    for _ in 0..lines {
        let up = window.keys("ArrowUp");
        assert!(caret_shows(&up), "{:?} in {:?}", caret(&up), list(&up));
    }
}

/// The review of #195: selecting words in the conversation while a note was being written
/// scrolled the notes away from where the owner had left them.
#[test]
fn selecting_words_while_a_note_is_written_leaves_the_notes_where_they_were_scrolled_to() {
    let window = Window::opened();
    let written = notes(&window.fills_the_journal()).len();
    window.presses("journal:write");
    window.types("She lied");
    let note = format!("journal:note:{written}");
    let away = window.scrolls(&note, 30.0);
    assert!(!caret_shows(&away), "{:#}", journal(&away));
    let at = scrolled(&away);
    for (doing, ends) in [
        ("Letting the words go", "Escape"),
        ("Keeping them", "selection:keep"),
    ] {
        assert_eq!(scrolled(&window.selects_words()), at, "Selecting words");
        let ended = if ends == "Escape" {
            window.keys(ends)
        } else {
            window.presses(ends)
        };
        assert!(ended["observation"]["selection"]["entry"].is_null());
        assert_eq!(ended["observation"]["composer"]["focus"], note.as_str());
        assert_eq!(scrolled(&ended), at, "{doing}");
    }
    // The next letter brings the line being written back.
    assert!(caret_shows(&window.types("s")));
}

/// #118: the composer, drawn again as the window's look changed, took the keys from a note
/// being written.
#[test]
fn a_note_being_written_keeps_every_key_typed_as_the_window_s_look_changes() {
    let window = Window::opened();
    window.presses("journal:write");
    let mut text = String::new();
    let mut folded = false;
    // The larger text folds the journal, which then stands open with the note in it.
    for choice in ["theme-light", "text-larger", "theme-dark", "text-smaller"] {
        let changed = window.looks(choice);
        folded |= journal(&changed)["folded"] == true;
        text.push_str("lied ");
        let typed = window.types("lied ");
        assert_eq!(notes(&typed), [text.as_str()], "After {choice}");
        let composer = &typed["observation"]["composer"];
        assert_eq!(composer["focus"], "journal:note:0", "After {choice}");
    }
    assert!(folded, "The larger text folds the journal");
}
