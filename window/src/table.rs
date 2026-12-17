//! The window's connection to the running table: it joins with the credential the console
//! offered, reads its seat's view, and then follows the table on a thread of its own, one
//! held request at a time, as the table's socket answers it. What the owner sends, the
//! window sends as a seat's bridge does, one request a connection, on a thread of its own.
//! What the table tells it is posted to a channel that the app drains, and wakes the
//! window, which sleeps between frames on a display, through the shared window waker. The
//! window keeps no state of play: what it shows is the last view the table sent. When the
//! window closes, its process ends and its held request with it, and the table takes that
//! as the window leaving: the console plays the seat again.

use bevy::prelude::*;
use campaign_table::{SeatPresence, View};
use serde::Deserialize;
use serde_json::{Value, json};
use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use unfolded_agent_players::client::{self, Unanswered};
use unfolded_tabletop::agent_transport::Waker;

/// What the console wrote for the window: where the table listens, what the window joins
/// with, whom it plays and where it keeps its drafts. Only the owner can read it.
#[derive(Clone, Debug, Deserialize)]
pub struct Launch {
    pub socket: PathBuf,
    pub credential: String,
    /// The PC the window plays.
    pub seat: String,
    /// The table's private data folder, where the window keeps what it remembers.
    pub folder: PathBuf,
    /// The file in that folder that keeps this table's drafts, each with its seat.
    pub drafts: PathBuf,
    /// The file in that folder that keeps how far each seat's conversation at this table
    /// was read.
    pub reading: PathBuf,
    /// The file in that folder that keeps the owner's journal at this table, each
    /// character's notes apart. The window alone reads and writes it.
    pub journal: PathBuf,
    /// Whether the window is a sitting's, which `campaign` opened: closing it leaves the
    /// sitting, and its panel offers "Leave for now".
    #[serde(default)]
    pub sitting: bool,
}

impl Launch {
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        serde_json::from_str(&text)
            .map_err(|error| format!("{} is no window launch file: {error}", path.display()))
    }
}

/// What the table told the window.
pub enum Heard {
    /// The seat's view as it stands.
    Seat(Box<View>),
    /// The window no longer plays its seat, or cannot reach the table: the table's words.
    Gone(String),
    /// The sitting stopped after a seat's inspection failed: nothing more reaches the
    /// window, which reads on. The table's words.
    SittingStopped(String),
    /// The table's answer to what the window sent: its words when it did what the window
    /// asked, or why it did not.
    Answered(Result<String, String>),
    /// The table's answer to the choice the window sent at a check, in the same form.
    Chose(Result<String, String>),
    /// The table's answer to the owner's request to end the scene, in the same form.
    Stopped(Result<String, String>),
    /// In a sitting, each seat that is not at the table, and where it stands: the owner's
    /// window alone is told.
    Seats(Vec<SeatPresence>),
    /// The table's answer to the owner's request to bring a missing seat back, in the same
    /// form as `Answered`.
    BroughtBack(Result<String, String>),
}

/// The table, as the window reaches it.
#[derive(Resource)]
pub struct Table {
    heard: Mutex<Receiver<Heard>>,
    /// How many answers the connection has posted, and how many the app has taken.
    posted: Arc<AtomicU64>,
    taken: u64,
    socket: PathBuf,
    /// The identity the window joined with, once it has.
    identity: Arc<OnceLock<String>>,
    posting: Posting,
}

impl Table {
    /// Join the table that `launch` names and follow it on a thread of its own. Whenever
    /// the table tells the window something, `waker` wakes the window to draw it; at the
    /// agent seat, which runs the window's frames itself, there is none.
    pub fn join(launch: Launch, waker: Option<Waker>) -> Self {
        let (post, heard) = channel();
        let posted = Arc::new(AtomicU64::new(0));
        let posting = Posting {
            post,
            posted: posted.clone(),
            waker,
        };
        let identity = Arc::new(OnceLock::new());
        let table = Self {
            heard: Mutex::new(heard),
            posted,
            taken: 0,
            socket: launch.socket.clone(),
            identity: identity.clone(),
            posting: posting.clone(),
        };
        std::thread::spawn(move || follow(&launch, &identity, &posting));
        table
    }

    /// Send `request` as the window's seat, on a thread of its own: the table's answer is
    /// posted with whatever else it tells the window.
    pub fn send(&self, request: Value) {
        self.send_as(request, Heard::Answered);
    }

    /// Send the choice at a check that `request` makes, as `send` does: its answer is the
    /// tray's.
    pub fn choose(&self, request: Value) {
        self.send_as(request, Heard::Chose);
    }

    /// Ask the table to end the scene for the party, as the owner's window alone may, as
    /// `send` does: its answer is the sitting panel's.
    pub fn end_scene(&self) {
        self.send_as(
            json!({"op": "end_scene", "key": "end_scene"}),
            Heard::Stopped,
        );
    }

    /// Ask the table to bring back the missing seat the window shows as `name`, as the
    /// owner's window alone may, as `send` does: its answer is the sitting panel's.
    pub fn bring_back(&self, name: &str) {
        self.send_as(
            json!({"op": "bring_back", "seat": name}),
            Heard::BroughtBack,
        );
    }

    fn send_as(&self, mut request: Value, heard: fn(Result<String, String>) -> Heard) {
        let socket = self.socket.clone();
        let identity = self.identity.clone();
        let posting = self.posting.clone();
        std::thread::spawn(move || {
            let answer = match identity.get() {
                Some(identity) => {
                    request["identity"] = json!(identity);
                    ask(&socket, &request).map_or_else(Err, |answer| answered(&answer))
                }
                None => Err("The window has not joined the table yet.".to_owned()),
            };
            posting.post(heard(answer));
        });
    }

    /// What the table told the window since the app last took it.
    pub fn take(&mut self) -> Vec<Heard> {
        let heard: Vec<Heard> = self.heard.lock().unwrap().try_iter().collect();
        self.taken += heard.len() as u64;
        heard
    }

    /// Whether the table has told the window something the app has not taken.
    pub fn untaken(&self) -> bool {
        self.posted.load(Ordering::SeqCst) > self.taken
    }
}

#[derive(Clone)]
struct Posting {
    post: Sender<Heard>,
    posted: Arc<AtomicU64>,
    waker: Option<Waker>,
}

impl Posting {
    /// Post what the table told the window, then wake the window to take it.
    fn post(&self, heard: Heard) {
        if self.post.send(heard).is_ok() {
            self.posted.fetch_add(1, Ordering::SeqCst);
            if let Some(wake) = &self.waker {
                wake();
            }
        }
    }
}

/// Join, read the seat, and follow the table until the window no longer plays its seat.
fn follow(launch: &Launch, identity: &OnceLock<String>, posting: &Posting) {
    let joined = json!({"op": "join", "credential": launch.credential, "session": null});
    let joined = match ask(&launch.socket, &joined) {
        Ok(answer) if answer["status"] == "joined" => {
            answer["identity"].as_str().map(str::to_owned)
        }
        Ok(answer) => return posting.post(Heard::Gone(reason(&answer))),
        Err(error) => return posting.post(Heard::Gone(error)),
    };
    let Some(joined) = joined else {
        return posting.post(Heard::Gone(
            "The table gave the window no identity.".to_owned(),
        ));
    };
    let _ = identity.set(joined.clone());
    let mut request = json!({"op": "context", "identity": joined});
    loop {
        let answer = match ask(&launch.socket, &request) {
            Ok(answer) => answer,
            Err(error) => return posting.post(Heard::Gone(error)),
        };
        match answer["status"].as_str() {
            Some("context" | "woken") => {
                match serde_json::from_value::<View>(answer["view"].clone()) {
                    Ok(view) => posting.post(Heard::Seat(Box::new(view))),
                    Err(error) => {
                        return posting.post(Heard::Gone(format!(
                            "The window could not read its seat: {error}"
                        )));
                    }
                }
                // Where the seats stand comes with each follow in a sitting.
                if let Ok(seats) = serde_json::from_value(answer["seats"].clone()) {
                    posting.post(Heard::Seats(seats));
                }
            }
            Some("replaced") => {}
            Some("stopped") => return posting.post(Heard::SittingStopped(reason(&answer))),
            _ => return posting.post(Heard::Gone(reason(&answer))),
        }
        request = json!({"op": "follow", "identity": joined});
    }
}

/// The table's answer to a request that acts: its words when it accepted it, or why not.
fn answered(answer: &Value) -> Result<String, String> {
    match answer["status"].as_str() {
        Some("accepted") => Ok(answer["text"].as_str().unwrap_or_default().to_owned()),
        _ => Err(reason(answer)),
    }
}

/// The table's words for why it did not do what the window asked.
fn reason(answer: &Value) -> String {
    answer["reason"]
        .as_str()
        .map_or_else(|| format!("The table answered {answer}."), str::to_owned)
}

/// One request line to the table on `socket`, and its answer, however long the table holds
/// it.
fn ask(socket: &Path, request: &Value) -> Result<Value, String> {
    let answer = client::request(socket, &request.to_string(), || Ok::<(), Infallible>(()))
        .map_err(|unanswered| match unanswered {
            Unanswered::NotListening(_) | Unanswered::Closed => CLOSED.to_owned(),
            other => format!("The window cannot reach the table: {other}"),
        })?;
    let mut line = Vec::new();
    answer
        .write_to(&mut line)
        .map_err(|error| format!("The window cannot read the table's answer: {error}"))?;
    serde_json::from_slice(&line)
        .map_err(|error| format!("The window cannot read the table's answer: {error}"))
}

/// What the window says when the table is gone, in the table's own words.
const CLOSED: &str = "The table has closed.";

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use std::time::{Duration, Instant};

    /// A stand-in table on `socket`: it lets the window join, refuses its read of the seat,
    /// as a table refuses a window that no longer plays it, and accepts what it sends.
    fn stand_in_table(socket: &Path) {
        let listener = UnixListener::bind(socket).unwrap();
        std::thread::spawn(move || {
            for connection in listener.incoming() {
                let mut connection = connection.unwrap();
                let mut line = String::new();
                BufReader::new(&connection).read_line(&mut line).unwrap();
                let request: Value = serde_json::from_str(&line).unwrap();
                let answer = match request["op"].as_str() {
                    Some("join") => json!({"status": "joined", "identity": "window-1"}),
                    Some("context") => json!({"status": "refused", "reason": "Gone."}),
                    _ => json!({"status": "accepted", "text": "Said."}),
                };
                writeln!(connection, "{answer}").unwrap();
            }
        });
    }

    #[test]
    fn each_thing_the_table_tells_the_window_wakes_it_once_after_it_is_posted() {
        let folder = tempfile::tempdir().unwrap();
        let socket = folder.path().join("table.sock");
        stand_in_table(&socket);
        let launch = Launch {
            socket,
            credential: "offered".to_owned(),
            seat: "Ilse Varrow".to_owned(),
            folder: folder.path().to_owned(),
            drafts: folder.path().join("drafts"),
            reading: folder.path().join("reading"),
            journal: folder.path().join("journal"),
            sitting: false,
        };
        let posted_when_woken = Arc::new(Mutex::new(Vec::new()));
        let (wakes, posted) = (posted_when_woken.clone(), Arc::new(OnceLock::new()));
        let seen: Arc<OnceLock<Arc<AtomicU64>>> = posted.clone();
        let waker: Waker = Arc::new(move || {
            let count = seen.get().map_or(0, |posted| posted.load(Ordering::SeqCst));
            wakes.lock().unwrap().push(count);
        });
        let mut table = Table::join(launch, Some(waker));
        let _ = posted.set(table.posted.clone());

        // The table refuses the window's read: that is posted. Then the window sends a say,
        // whose answer is posted too.
        let mut heard = Vec::new();
        let started = Instant::now();
        while heard.is_empty() {
            heard.extend(table.take());
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "Nothing posted"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        table.send(json!({"op": "say"}));
        while heard.len() < 2 {
            heard.extend(table.take());
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "No answer posted"
            );
            std::thread::sleep(Duration::from_millis(10));
        }

        assert!(matches!(&heard[0], Heard::Gone(reason) if reason == "Gone."));
        assert!(matches!(&heard[1], Heard::Answered(Ok(text)) if text == "Said."));
        assert_eq!(
            *posted_when_woken.lock().unwrap(),
            [1, 2],
            "Each post woke the window once, after it was posted"
        );
    }
}
