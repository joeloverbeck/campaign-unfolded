//! What the window's tests share of the window at its agent seat: asking it, letting it
//! settle, pressing its controls, pointing, scrolling and dragging in it, and reading its
//! sitting panel and where its words stand from a response. The tests
//! beside a running table (`window.rs`) and the tests of a sitting started with one command
//! (`sitting.rs`) each hold one of these in the type that opens their window.

#![allow(dead_code)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use unfolded_seat_client::Connection;

/// How long the window's seat may take to answer, or to show what a test waits for.
const PATIENCE: Duration = Duration::from_secs(120);

/// The window's seat, on the socket it listens on.
pub struct AgentSeat {
    pub socket: PathBuf,
}

impl AgentSeat {
    /// Ask the seat `request`: its answer.
    pub fn ask(&self, request: &Value) -> Value {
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
        serde_json::from_slice(&line).expect("The window's seat answers in JSON")
    }

    /// Let the window draw what the table told it: its seat's response.
    pub fn settled(&self) -> Value {
        self.ask(&json!({"op": "settle"}))
    }

    /// Settle until a settled response holds what `done` looks for in it: that response.
    /// `done` is given the whole response, its `observation` and its `table` layout, so it
    /// judges the response the test then reads. A closure that settled again and judged that
    /// one let the test read a response nothing checked (#137).
    pub fn until(&self, what: &str, done: impl Fn(&Value) -> bool) -> Value {
        let started = Instant::now();
        loop {
            let response = self.settled();
            if response["settled"] == true && done(&response) {
                return response;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The window never showed {what}: {response:#}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The window's revision, which a request names to act.
    pub fn revision(&self) -> Value {
        let observed = self.ask(&json!({"op": "observe"}));
        assert_eq!(observed["status"], "observed", "{observed:#}");
        observed["revision"].clone()
    }

    /// Press the control or field named `name`, as the pointer does: the seat's answer.
    pub fn activates(&self, name: &str) -> Value {
        let revision = self.revision();
        self.ask(&json!({"op": "activate", "revision": revision, "component": name}))
    }

    /// Let the window settle, which it must: its seat's response.
    fn settles(&self) -> Value {
        let settled = self.settled();
        assert_eq!(settled["settled"], true, "{settled:#}");
        settled
    }

    /// Rest the pointer on the component `name`: the window's response once it has settled.
    pub fn points(&self, name: &str) -> Value {
        let revision = self.settled()["revision"].clone();
        let pointed = self.ask(&json!({"op": "point", "revision": revision, "component": name}));
        assert_eq!(pointed["status"], "pointed", "{pointed:#}");
        self.settles()
    }

    /// Turn the wheel over the stream by `lines`, upward when positive, at the window's
    /// revision: the window's response once it has settled.
    pub fn scrolls(&self, lines: f32) -> Value {
        let revision = self.settled()["revision"].clone();
        let response = self.ask(&json!({"op": "scroll", "revision": revision,
                                         "component": "stream", "y": lines}));
        assert_eq!(response["status"], "scrolled", "{response:#}");
        self.settles()
    }

    /// Press on the `word`th word of the entry at `index` and drag the pointer to `to`, in
    /// logical pixels, before letting go: the window's response once it has settled.
    pub fn drags(&self, index: usize, word: usize, to: (f64, f64)) -> Value {
        let settled = self.settled();
        let from = words_at(&settled, index)[word];
        let (x, y) = (from[0] + 1.0, from[1] + from[3] / 2.0);
        let response = self.ask(&json!({"op": "drag", "revision": settled["revision"],
                                         "component": format!("word:{index}:{word}"),
                                         "button": "left", "x": to.0 - x, "y": to.1 - y}));
        assert_eq!(response["status"], "dragged", "{response:#}");
        self.settles()
    }
}

/// A rectangle a response's layout gives, in logical pixels: its left, top, width and height.
pub fn rect(at: &Value) -> [f64; 4] {
    let at: Vec<f64> = at
        .as_array()
        .unwrap_or_else(|| panic!("{at} is no rectangle"))
        .iter()
        .map(|side| side.as_f64().unwrap())
        .collect();
    [at[0], at[1], at[2], at[3]]
}

/// Where the words of the entry at `index` stand, as a response's layout gives them: one
/// rectangle a word, on its first line.
pub fn words_at(response: &Value, index: usize) -> Vec<[f64; 4]> {
    let selection = &response["table"]["selection"];
    selection["words"]
        .as_array()
        .unwrap()
        .iter()
        .find(|shown| shown["entry"] == index)
        .unwrap_or_else(|| panic!("The entry {index} shows its words: {selection:#}"))["words"]
        .as_array()
        .unwrap()
        .iter()
        .map(rect)
        .collect()
}

/// End every window whose seat was started to listen on `socket`: those that have not ended
/// two seconds after they were asked to quit are killed. A seat runs its frames only as it
/// is asked, so it never heeds a stop signal; and one whose socket is gone, as when the
/// test's folder went before it, cannot be asked to quit at all.
pub fn end_windows_at(socket: &Path) {
    let listening = format!("\0--socket\0{}\0", socket.display());
    let windows = || -> Vec<u32> {
        // Best effort: a cleanup ends what it can find, and must not fail.
        std::fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse().ok())
            .filter(|pid: &u32| {
                std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|line| {
                    let line = String::from_utf8_lossy(&line);
                    line.contains("--agent-seat") && format!("\0{line}").contains(&listening)
                })
            })
            .filter(|pid| {
                // An ended window its parent has not collected is gone all the same.
                std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
                    stat.rsplit_once(')')
                        .and_then(|(_, after)| after.split_whitespace().next())
                        != Some("Z")
                })
            })
            .collect()
    };
    let started = Instant::now();
    while !windows().is_empty() && started.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(50));
    }
    for pid in windows() {
        let _ = std::process::Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status();
    }
}

/// The choices of the sitting panel's acts, and of the rail's button that opens it, that a
/// response lays out, in order.
pub fn acts_of(response: &Value) -> Vec<String> {
    response["table"]["sitting"]["acts"]
        .as_array()
        .unwrap_or_else(|| panic!("The response lays out no acts: {response:#}"))
        .iter()
        .map(|act| act["choice"].as_str().unwrap().to_owned())
        .collect()
}

/// The words the sitting panel shows in a response, in order: none while it does not show.
/// A response that lays out no table fails, as an observation alone would: a reading of no
/// words from it would pass a check that the panel names no seat (#137).
pub fn panel_texts(response: &Value) -> Vec<String> {
    let sitting = &response["table"]["sitting"];
    assert!(
        sitting.is_object(),
        "The response lays out no table: {response:#}"
    );
    if sitting["panel"].is_null() {
        return Vec::new();
    }
    sitting["panel"]["texts"]
        .as_array()
        .unwrap_or_else(|| panic!("The panel lays out no texts: {response:#}"))
        .iter()
        .map(|text| text.as_str().unwrap().to_owned())
        .collect()
}
