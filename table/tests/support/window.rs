//! The owner's window as the table's socket sees it: a client that joins with the
//! credential the console offered when the owner typed `/window`, and sends the table's
//! own requests, as the window program does. The console opens a stand-in program here,
//! which records how it was opened, so no real window starts in these tests.

use super::play::{Owner, PATIENCE};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The variable that names the program the console opens as the window.
pub const PROGRAM: &str = "CAMPAIGN_WINDOW_PROGRAM";

/// A stand-in for the window program: it records the arguments it was opened with beside
/// the launch file it names, and ends.
const STAND_IN: &str = "#!/usr/bin/env bash\nprintf '%s\\n' \"$@\" > \"$2.opened\"\n";

/// Put the stand-in window program in `folder`: its path.
pub fn stand_in(folder: &Path) -> PathBuf {
    let program = folder.join("stand-in-window");
    super::install_script(&program, STAND_IN);
    program
}

/// The table of free play kept in `data`, with the owner at its console as `line` seats
/// them and the stand-in window program in `data` as the one the console opens.
pub fn launch(data: &Path, line: &str) -> Owner {
    let program = stand_in(data);
    Owner::launch_with(
        data,
        &line.split(' ').collect::<Vec<_>>(),
        [(PROGRAM, program.as_os_str())],
    )
}

/// The launch file of the window the console of the table kept in `data` opens.
pub fn launch_file(data: &Path) -> PathBuf {
    data.join("campaign-unfolded/free-play.window")
}

/// The owner types `/window` and the console opens the stand-in program with the window's
/// launch file: the file.
pub fn opens(owner: &mut Owner, data: &Path) -> PathBuf {
    let file = launch_file(data);
    let opened = file.with_extension("window.opened");
    let _ = std::fs::remove_file(&opened);
    owner.types("/window");
    let started = Instant::now();
    loop {
        if let Ok(arguments) = std::fs::read_to_string(&opened) {
            assert_eq!(
                arguments,
                format!("--launch\n{}\n", file.display()),
                "The console opens the window program with its launch file"
            );
            return file;
        }
        assert!(started.elapsed() < PATIENCE, "The console opened no window");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// One request line to the table on `socket`, and its answer, held until `stop` is set.
pub fn ask(socket: &Path, request: &Value, stop: &AtomicBool) -> Option<Value> {
    let answer = unfolded_agent_players::client::request(socket, &request.to_string(), || {
        if stop.load(Ordering::SeqCst) {
            Err("stopped")
        } else {
            Ok(())
        }
    });
    let answer = match answer {
        Ok(answer) => answer,
        Err(unfolded_agent_players::client::Unanswered::Stopped(_)) => return None,
        Err(other) => panic!("The table did not answer {request}: {other}"),
    };
    let mut line = Vec::new();
    answer.write_to(&mut line).unwrap();
    Some(serde_json::from_slice(&line).expect("One JSON answer"))
}

/// What the console wrote in the launch file `file`.
pub fn launched_with(file: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).expect("The launch file is JSON")
}

/// A window presents the credential of `launch`, what a launch file held, to the table: its
/// answer.
pub fn presents(launch: &Value) -> Value {
    let socket = Path::new(launch["socket"].as_str().expect("A socket"));
    let credential = launch["credential"].as_str().expect("A credential");
    ask(
        socket,
        &json!({"op": "join", "credential": credential, "session": null}),
        &AtomicBool::new(false),
    )
    .unwrap()
}

/// What the table answers a credential that joins nothing.
pub fn holds_no_seat() -> Value {
    json!({"status": "refused", "reason": "That credential holds no seat at this table."})
}

/// The window, joined to the table as the seat the owner plays.
#[derive(Clone)]
pub struct Window {
    pub socket: PathBuf,
    pub identity: String,
}

impl Window {
    /// The window opened with the launch file `file` joins the table.
    pub fn joins(file: &Path) -> Self {
        let launch = launched_with(file);
        let joined = presents(&launch);
        assert_eq!(joined["status"], "joined", "{joined}");
        Self {
            socket: PathBuf::from(launch["socket"].as_str().expect("A socket")),
            identity: joined["identity"].as_str().unwrap().to_owned(),
        }
    }

    /// Send `request` with the window's identity: the table's answer.
    pub fn asks(&self, mut request: Value) -> Value {
        request["identity"] = json!(self.identity);
        ask(&self.socket, &request, &AtomicBool::new(false)).unwrap()
    }

    /// The seat's view, as the window reads it.
    pub fn context(&self) -> Value {
        let context = self.asks(json!({"op": "context"}));
        assert_eq!(context["status"], "context", "{context}");
        context
    }

    /// Follow the table on a thread of its own until it answers or `stop` is set.
    pub fn follows(&self, stop: &Arc<AtomicBool>) -> std::thread::JoinHandle<Option<Value>> {
        let (window, stop) = (self.clone(), stop.clone());
        std::thread::spawn(move || {
            let request = json!({"op": "follow", "identity": window.identity});
            ask(&window.socket, &request, &stop)
        })
    }

    /// The window closes: it leaves the table.
    pub fn closes(self) {
        let left = self.asks(json!({"op": "leave"}));
        assert_eq!(left["status"], "left", "{left}");
    }
}
