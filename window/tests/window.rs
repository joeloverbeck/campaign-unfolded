//! The window as the owner opens it at the running table, driven without a display through
//! the shared agent seat: scripted seats play the public scene of free play, the owner types
//! `/window` at the console, and the console starts the window program, which here sits an
//! agent seat at the window in place of a display. The tests read what the window reports
//! and take its picture. Pictures are evidence, not golden images: with
//! `CAMPAIGN_WINDOW_PICTURES` set to a folder, they are kept there.
//!
//! The window needs the table's programs, which `cargo test --workspace` builds beside it;
//! `cargo test -p campaign-window` alone runs whichever table programs were built last.

#[path = "../../table/tests/support/mod.rs"]
mod support;

mod agent_seat;

use agent_seat::{AgentSeat, acts_of, panel_texts, rect, words_at};
use bevy::color::{Color, ColorToPacked};
use campaign_window::composer::{
    ALOUD, ANSWER, ASK, ATTEMPT, ATTEMPT_WORDS, BACK, HIDDEN_WORDS, PASS, QUESTION, SEND, WHISPER,
    WITHDRAW, WORDS,
};
use campaign_window::theme::Theme;
use campaign_window::tray::ROLL;
use image::RgbImage;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::free::{
    MILL, SEATED, YARD, acts, args, follows, goes, heard, hides, narration, opening, opens,
    outcome, speech, told_in, told_to, unnoticed,
};
use support::holds;
use support::play::{Agent, Owner};
use unfolded_seat_client::Connection;

/// One window's seat at a time: each renders on the GPU.
static ONE_WINDOW: Mutex<()> = Mutex::new(());

/// How long a window may take to start and to show what the table told it.
const PATIENCE: Duration = Duration::from_secs(120);

/// The window's report and layout as an agent seat reads them.
struct Seat {
    seat: AgentSeat,
}

impl std::ops::Deref for Seat {
    type Target = AgentSeat;

    fn deref(&self) -> &AgentSeat {
        &self.seat
    }
}

impl Seat {
    /// The owner types `/window`; the console starts the window program, which sits an
    /// agent seat of `size` at the window on `socket`, and the seat is ready.
    fn opened(owner: &mut Owner, data: &Path, socket: &Path) -> Self {
        Self::opened_as(owner, data, socket, "Ilse Varrow")
    }

    /// The same, for the window of the PC `pc`, whom the console plays.
    fn opened_as(owner: &mut Owner, data: &Path, socket: &Path, pc: &str) -> Self {
        let log = data.join("campaign-unfolded/free-play.window.log");
        Self::opened_logging(owner, &log, socket, pc)
    }

    /// The same, for a table whose window writes `log`.
    fn opened_logging(owner: &mut Owner, log: &Path, socket: &Path, pc: &str) -> Self {
        let earlier = std::fs::read_to_string(log).unwrap_or_default().len();
        // Held before the window starts, so that a window that never gets ready ends too.
        let seat = Self {
            seat: AgentSeat {
                socket: socket.to_owned(),
            },
        };
        owner.types("/window");
        owner.sees(&format!("Opening a window for {pc}."));
        let started = Instant::now();
        loop {
            let said = std::fs::read_to_string(log).unwrap_or_default();
            let said = said.get(earlier..).unwrap_or_default();
            if said.contains("\"status\":\"ready\"") {
                break;
            }
            assert!(
                !said.contains("\"status\":\"refused\"") && started.elapsed() < PATIENCE,
                "The window's seat did not start:\n{said}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        seat
    }

    /// The window closes, and the console plays Ilse again.
    fn closes(self, owner: &mut Owner) {
        self.closes_as(owner, "Ilse Varrow");
    }

    /// The window of `pc` closes, and the console plays `pc` again.
    fn closes_as(self, owner: &mut Owner, pc: &str) {
        let response = self.ask(&json!({"op": "quit"}));
        assert_eq!(response["status"], "bye", "{response:#}");
        owner.sees(&format!(
            "The window no longer plays {pc}: you play {pc} here again."
        ));
    }

    /// A window that no longer plays its seat closes: the console hears nothing of it,
    /// and its seat no longer listens.
    fn quits(self) {
        let response = self.ask(&json!({"op": "quit"}));
        assert_eq!(response["status"], "bye", "{response:#}");
        let started = Instant::now();
        while self.socket.exists() {
            assert!(
                started.elapsed() < PATIENCE,
                "The window's seat still listens"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Press the composer's control `name`, which must be pressed, and let the window
    /// settle.
    fn presses_in_composer(&self, name: &str) -> Value {
        let response = self.activates(name);
        assert_eq!(response["status"], "activated", "{response:#}");
        self.settled()
    }

    /// Type `text` key by key into the field `field`, which must have focus for each key:
    /// a space with Space and a new line with Enter. Then let the window settle.
    fn types(&self, field: &str, text: &str) -> Value {
        let revision = self.revision();
        let requests: Vec<String> = text
            .chars()
            .map(|typed| {
                let key = match typed {
                    ' ' => "Space".to_owned(),
                    '\n' => "Enter".to_owned(),
                    typed => typed.to_string(),
                };
                json!({"op": "key", "key": key, "revision": revision, "focused": field}).to_string()
            })
            .collect();
        let started = Instant::now();
        let mut answers = Vec::new();
        Connection::open(&self.socket)
            .expect("The window's seat listens")
            .send(&requests, &mut answers, || {
                if started.elapsed() < PATIENCE {
                    Ok(())
                } else {
                    Err("The window's seat did not answer")
                }
            })
            .expect("The window's seat answers");
        let answers: Vec<Value> = answers
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice(line).expect("The seat answers in JSON"))
            .collect();
        assert_eq!(answers.len(), requests.len(), "Each key is answered");
        for answer in &answers {
            assert_eq!(answer["status"], "pressed", "{answer:#}");
        }
        self.settled()
    }

    /// The window's composer, as its report gives it, once the window has settled.
    fn composer(&self) -> Value {
        let response = self.settled();
        assert_eq!(response["status"], "settled", "{response:#}");
        response["observation"]["composer"].clone()
    }

    /// Press the rail's control named by `choice`, at the window's revision: the window's
    /// response once it has settled.
    fn presses(&self, choice: &str) -> Value {
        let revision = self.settled()["revision"].clone();
        let response = self.ask(&json!({"op": "activate", "revision": revision, "choice": choice}));
        assert_eq!(response["status"], "activated", "{response:#}");
        let settled = self.settled();
        assert_eq!(settled["settled"], true, "{settled:#}");
        settled
    }

    /// Press the look's control named by `choice` in the sitting panel, opening the folded
    /// panel first: the window's response once it has settled. The press keeps the panel
    /// open.
    fn looks(&self, choice: &str) -> Value {
        let sitting = &self.settled()["table"]["sitting"];
        if sitting["folded"] == true && sitting["open"] == false {
            self.presses("sitting");
        }
        self.presses(choice)
    }

    /// The window's picture, written to `path`.
    fn captures(&self, path: &Path) -> Vec<u8> {
        self.pictured(path).into_raw()
    }

    /// The window's picture, written to `path`, as an image.
    fn pictured(&self, path: &Path) -> image::RgbImage {
        let response = self.ask(&json!({"op": "capture", "path": path}));
        assert_eq!(response["status"], "captured", "{response:#}");
        image::open(path)
            .expect("The window's picture is a PNG")
            .to_rgb8()
    }

    /// What the window shows now, without letting it settle: its seat's response.
    fn observed(&self) -> Value {
        let response = self.ask(&json!({"op": "observe"}));
        assert_eq!(response["status"], "observed", "{response:#}");
        response
    }

    /// Run `steps` of the window's frames, a sixtieth of a second each, settled or not and
    /// with no input: its seat's response.
    fn advances(&self, steps: u32) -> Value {
        let response = self.ask(&json!({"op": "advance", "steps": steps}));
        assert_eq!(response["status"], "advanced", "{response:#}");
        response
    }

    /// Press `key` at the window's revision without letting it settle first, as the owner
    /// does while the dice are in motion: the seat's response.
    fn keys_now(&self, key: &str) -> Value {
        let revision = self.observed()["revision"].clone();
        self.ask(&json!({"op": "key", "key": key, "revision": revision}))
    }

    /// Press `key` at the window's revision: the window's response once it has settled.
    fn keys(&self, key: &str) -> Value {
        let revision = self.settled()["revision"].clone();
        let response = self.ask(&json!({"op": "key", "key": key, "revision": revision}));
        assert_eq!(response["status"], "pressed", "{response:#}");
        let settled = self.settled();
        assert_eq!(settled["settled"], true, "{settled:#}");
        settled
    }
}

/// How far below the stream's top the compared region of a picture begins, in logical
/// pixels: the band at the rail's edge where the count of entries below stands.
const EDGE_BAND: f64 = 40.0;

/// The part of `picture` inside `at`, a rectangle in logical pixels of the window that
/// `response` lays out.
fn crop(picture: &image::RgbImage, response: &Value, at: [f64; 4]) -> image::RgbImage {
    let scale = f64::from(picture.width()) / response["table"]["viewport"][0].as_f64().unwrap();
    let [left, top, width, height] = at.map(|side| (side * scale).round() as u32);
    image::imageops::crop_imm(picture, left, top, width, height).to_image()
}

/// The compared region of a picture: the stream's view, below the band at the rail's edge.
fn stream_region(picture: &image::RgbImage, response: &Value) -> image::RgbImage {
    let [left, top, width, height] = rect(&response["table"]["view"]);
    crop(
        picture,
        response,
        [left, top + EDGE_BAND, width, height - EDGE_BAND],
    )
}

/// The first and the last entry of the seat's history that the stream's view shows.
/// The reader's place in a report: the first entry that shows in the view, and how far
/// into it, as a share of its height, the view's top is.
fn place(response: &Value) -> (u64, f64) {
    let top = &response["table"]["top"];
    (
        top["entry"].as_u64().unwrap_or_else(|| panic!("{top}")),
        top["into"].as_f64().unwrap_or_else(|| panic!("{top}")),
    )
}

#[test]
fn well_up_the_conversation_the_reader_keeps_their_place_as_f11_changes_the_window_between_full_screen_and_maximized()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // The owner's desktop, at the size the window is drawn at the studies' share.
    let moment = Moment::rebuilt("3072x1728");
    let newest = moment.seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    assert_eq!(newest["table"]["viewport"], json!([3072.0, 1728.0]));

    // The reader goes well up the conversation, to a place inside an entry.
    let mut back = moment.seat.scrolls(2.0);
    for _ in 0..200 {
        let (entry, into) = place(&back);
        if entry <= 12 && (0.1..0.9).contains(&into) {
            break;
        }
        back = moment.seat.scrolls(2.0);
    }
    println!("Well up the conversation: {:?}", place(&back));
    assert_eq!(back["table"]["follows_newest"], false);
    let (entry, into) = place(&back);
    assert!(entry > 0, "The view is not at the conversation's start");
    moment
        .seat
        .captures(&moment.picture("reading-well-up-3072x1728.png"));

    // F11 makes the window maximized: smaller by the desktop's bars, which the seat's
    // desktop leaves clear as the owner's does, and drawn at a smaller scale. The reader's
    // place stays where it was; and F11 again brings back the full screen, with the place.
    // The shared seat has no request that resizes its window, so this change of mode is
    // also the route's change of size.
    for (way, viewport) in [
        ("maximized", [3005.0, 1696.0]),
        ("full screen", [3072.0, 1728.0]),
    ] {
        let changed = moment.seat.keys("F11");
        assert_eq!(changed["table"]["viewport"], json!(viewport), "{way}");
        assert!(
            (changed["observation"]["scale"].as_f64().unwrap()
                - back["observation"]["scale"].as_f64().unwrap())
            .abs()
                > 0.01
                || way == "full screen",
            "{way}: the scale changes with the window"
        );
        let (kept, kept_into) = place(&changed);
        assert_eq!(
            kept, entry,
            "{way}: the same entry stands at the top of the view"
        );
        assert!(
            (kept_into - into).abs() < 0.02,
            "{way}: the view's top stands as far into it: {kept_into} for {into}"
        );
        assert_eq!(changed["table"]["follows_newest"], false, "{way}");
        moment.seat.captures(&moment.picture(&format!(
            "reading-well-up-{}-3072x1728.png",
            way.replace(' ', "-")
        )));
    }
}

fn in_view(response: &Value) -> (u64, u64) {
    let in_view = &response["table"]["in_view"];
    (
        in_view[0].as_u64().unwrap_or_else(|| panic!("{in_view}")),
        in_view[1].as_u64().unwrap_or_else(|| panic!("{in_view}")),
    )
}

/// Where the mark stands in a report's stream, by the entries above it.
fn mark_of(report: &Value) -> Option<usize> {
    report["stream"]
        .as_array()
        .unwrap()
        .iter()
        .position(|item| item["mark"] == "New since you last read")
}

impl Drop for Seat {
    /// The window ends with its test, whether the test passed or failed, and whether its
    /// seat can still be asked to quit or its folder has gone first.
    fn drop(&mut self) {
        if let Ok(connection) = Connection::open(&self.socket) {
            let _ = connection.ask(r#"{"op":"quit"}"#, || Ok::<(), ()>(()));
        }
        agent_seat::end_windows_at(&self.socket);
    }
}

/// Ilse's attempt at her check, and what is at risk in it.
const HER_ATTEMPT: &str = "Watches her face while she answers, looking for the lie.";
const HER_RISK: &str = "Odile sees you weighing her, and shuts the door.";

/// The scene at the moment the studies drew, rebuilt from the public scene by scripted
/// seats, with the owner's window open on it.
struct Moment {
    owner: Owner,
    data: PathBuf,
    socket: PathBuf,
    garrow_file: PathBuf,
    gm_file: PathBuf,
    gm: Agent,
    garrow: Agent,
    maren: Agent,
    seat: Seat,
    pictures: PathBuf,
    _folder: tempfile::TempDir,
}

/// Where a test keeps its pictures: the folder `CAMPAIGN_WINDOW_PICTURES` names, or the
/// test's own.
fn pictures(own: &Path) -> PathBuf {
    std::env::var_os("CAMPAIGN_WINDOW_PICTURES")
        .filter(|folder| !folder.is_empty())
        .map_or_else(|| own.to_owned(), PathBuf::from)
}

/// Each says what the table answers.
fn says(agent: &mut Agent, beat: u64, say: Value) {
    let mut say = say;
    say["beat"] = json!(beat);
    acts(agent, "say", say);
}

/// The owner's say in `beat` at the console.
fn owner_says(owner: &mut Owner, beat: u64, line: &str) {
    owner.sees(&format!("Needs your response: Your say in beat {beat}"));
    owner.types(line);
    owner.sees(&format!("Said in beat {beat}."));
}

/// Put in `data` the program the console starts: the window, sitting an agent seat of `size` on
/// `socket` in place of a display. It is given none: what it copies stays out of the desktop's
/// clipboard.
fn installs_window(data: &Path, socket: &Path, size: &str) -> PathBuf {
    let program = data.join("window-program");
    support::install_script(
        &program,
        &format!(
            "#!/usr/bin/env bash\nexec env -u DISPLAY -u WAYLAND_DISPLAY '{}' \"$@\" \
             --agent-seat --seat-size {size} --socket '{}'\n",
            env!("CARGO_BIN_EXE_campaign-window"),
            socket.display()
        ),
    );
    program
}

impl Moment {
    /// Beat 3 has finished and beat 4 is open, as the studies' moment has it, at Sallow
    /// Mill: in beat 3 the GM narrated and Odile Fenn spoke in the GM's voice; Ilse asked
    /// the GM a question and was answered; Maren spoke and passed; Garrow whispered
    /// to Ilse and declared an attempt; Ilse spoke aloud and declared an attempt, the GM
    /// called a check on it, the table rolled, and the GM told what followed. In beat 4 the
    /// GM has spoken and Maren has had her say; the table waits for Garrow's and Ilse's.
    /// Beat 2 holds what the studies do not: a clarification of Ilse's attempt and its
    /// answer, a check at which she withdraws it, and another PC's outcome.
    fn studies_moment(owner: &mut Owner, gm: &mut Agent, garrow: &mut Agent, maren: &mut Agent) {
        // Beat 1: everyone passes.
        opens(gm, 1, "Rain drums on the yard of Sallow Mill.");
        says(garrow, 1, json!({"pass": true}));
        says(maren, 1, json!({"pass": true}));
        owner_says(owner, 1, "/pass");

        // Beat 2: Maren's attempt is resolved; the GM asks Ilse about hers, calls a check
        // on it, and Ilse withdraws it.
        opens(
            gm,
            2,
            "The millrace roars under the boards, louder than before.",
        );
        says(
            maren,
            2,
            json!({"attempt": "Climbs the ladder to the loft to look over the yard."}),
        );
        says(garrow, 2, json!({"pass": true}));
        owner_says(
            owner,
            2,
            "Someone has barred this from inside. /attempt Puts her shoulder to the barred door.",
        );
        follows(
            gm,
            2,
            "Maren Esk",
            "From the loft Maren sees one lamp lit, in the miller\u{2019}s house.",
        );
        acts(
            gm,
            "ask_about_attempt",
            json!({"beat": 2, "pc": "Ilse Varrow", "words": "Do you mean to break it, or only to test it?"}),
        );
        owner.sees("Needs your response: Answer the GM about your attempt in beat 2");
        owner.types("/answer Only to test it; I do not want the house woken.");
        owner.sees("Your answer is recorded with your attempt in beat 2.");
        acts(
            gm,
            "call_check",
            json!({"beat": 2, "pc": "Ilse Varrow", "difficulty": "unlikely",
                   "risk": "The bar splits loudly and wakes the house."}),
        );
        owner.sees("Needs your response: Roll the dice for your attempt in beat 2");
        owner.types("/withdraw");
        owner.sees("You withdrew your attempt in beat 2.");

        // Beat 3: the studies' first beat.
        acts(
            gm,
            "open_beat",
            opening(
                3,
                &[
                    narration(
                        "The door opens a hand\u{2019}s width. Odile Fenn holds a lamp in the gap; her sleeve is wet to the elbow.",
                    ),
                    speech("Odile Fenn", "Whatever you want, it can wait for daylight."),
                ],
            ),
        );
        owner.sees("Needs your response: Your say in beat 3");
        owner.types("/ask Is her sleeve wet from the rain, or from the race?");
        owner.sees("Asked the GM");
        acts(
            gm,
            "answer_question",
            json!({"question": 1, "kind": "can_tell",
                   "words": "From the race: there is flour paste on it, and rain does not carry flour."}),
        );
        says(
            maren,
            3,
            json!({"words": "We only want the dry of your barn, mistress.", "pass": true}),
        );
        says(
            garrow,
            3,
            json!({"words": "She has been at the wheel tonight. Watch her hands.",
                   "to": "Ilse Varrow",
                   "attempt": "Steps past the lamp to see into the mill behind her."}),
        );
        owner_says(
            owner,
            3,
            "Mistress Fenn \u{2014} who else is awake under this roof? /attempt Watches her face while she answers, looking for the lie.",
        );
        follows(
            gm,
            3,
            "Garrow Teague",
            "Behind her, the great wheel turns though the sluice should be shut.",
        );
        acts(
            gm,
            "call_check",
            json!({"beat": 3, "pc": "Ilse Varrow", "difficulty": "uncertain",
                   "risk": "Odile sees you weighing her, and shuts the door."}),
        );
        owner.sees("Needs your response: Roll the dice for your attempt in beat 3");
        owner.types("/roll");
        owner.sees("the GM tells what follows.");
        acts(
            gm,
            "narrate_outcome",
            outcome(
                3,
                "Ilse Varrow",
                &[
                    narration("She answers too quickly, and her eyes go to the wheel and back."),
                    speech("Odile Fenn", "No one. My brother sleeps like the dead."),
                ],
            ),
        );

        // Beat 4: the GM has spoken and Maren has had her say.
        opens(
            gm,
            4,
            "From the loft above, a board creaks under a weight that is not the wind. What do you do?",
        );
        says(
            maren,
            4,
            json!({"words": "Then we sleep in the barn, and no one crosses that yard tonight.",
                   "attempt": "Puts herself between Odile and the stair to the loft."}),
        );
    }

    /// The studies' moment.
    fn rebuilt(size: &str) -> Self {
        Self::played(size, Self::studies_moment)
    }

    /// In beat 1 the GM has called a check on Ilse's attempt, which waits at the tray for
    /// the owner to roll or withdraw.
    fn at_her_check(size: &str) -> Self {
        Self::played(size, |owner, gm, garrow, maren| {
            opens(gm, 1, MILL);
            says(garrow, 1, json!({"pass": true}));
            says(
                maren,
                1,
                json!({"words": "Someone is up in the mill.", "pass": true}),
            );
            owner_says(
                owner,
                1,
                &format!("Mistress Fenn, who else is awake? /attempt {HER_ATTEMPT}"),
            );
            acts(
                gm,
                "call_check",
                json!({"beat": 1, "pc": "Ilse Varrow", "difficulty": "uncertain", "risk": HER_RISK}),
            );
            owner.sees("Needs your response: Roll the dice for your attempt in beat 1");
        })
    }

    /// Beat 1 has just opened: nothing has been said, and every PC owes their say.
    fn opening(size: &str) -> Self {
        Self::played(size, |owner, gm, _, _| {
            opens(gm, 1, MILL);
            owner.sees("Needs your response: Your say in beat 1");
        })
    }

    /// The table, with the scene that `scene` plays, and the owner's window, at `size`,
    /// open on it.
    fn played(
        size: &str,
        scene: impl FnOnce(&mut Owner, &mut Agent, &mut Agent, &mut Agent),
    ) -> Self {
        let folder = tempfile::Builder::new().prefix("cw-").tempdir().unwrap();
        let data = folder.path();
        let socket = data.join("window.sock");
        let program = installs_window(data, &socket, size);
        let mut owner = Owner::launch_with(
            data,
            &args(SEATED),
            [("CAMPAIGN_WINDOW_PROGRAM", program.as_os_str())],
        );
        let garrow = owner.seat_file("Garrow Teague");
        let gm = owner.seat_file("The GM");
        let maren = owner.seat_file("Maren Esk");
        owner.sees("Nothing needs your response now.");
        let (garrow_file, gm_file) = (garrow.clone(), gm.clone());
        let (mut gm, mut garrow, mut maren) = (
            Agent::launch(&gm),
            Agent::launch(&garrow),
            Agent::launch(&maren),
        );
        scene(&mut owner, &mut gm, &mut garrow, &mut maren);
        let seat = Seat::opened(&mut owner, data, &socket);
        Self {
            owner,
            data: data.to_owned(),
            socket,
            garrow_file,
            gm_file,
            gm,
            garrow,
            maren,
            seat,
            pictures: pictures(data),
            _folder: folder,
        }
    }

    fn picture(&self, name: &str) -> PathBuf {
        std::fs::create_dir_all(&self.pictures).unwrap();
        self.pictures.join(name)
    }
}

/// The entries of a report's stream, as speaker and kind, in order, with the rules where
/// beats open.
fn entries(report: &Value) -> Vec<String> {
    report["stream"]
        .as_array()
        .unwrap()
        .iter()
        .map(
            |item| match (item["rule"].as_str(), item["mark"].as_str()) {
                (Some(rule), _) => format!("-- {rule} --"),
                (None, Some(mark)) => format!("== {mark} =="),
                (None, None) => {
                    let private = if item["sees"].is_null() {
                        ""
                    } else {
                        ", private"
                    };
                    format!(
                        "{} ({}): {}{private}",
                        item["speaker"].as_str().unwrap(),
                        item["shape"].as_str().unwrap(),
                        item["kind"].as_str().unwrap()
                    )
                }
            },
        )
        .collect()
}

#[test]
fn the_window_shows_each_kind_of_entry_with_its_speaker_and_new_entries_as_they_arrive() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1280x720");
    let response = moment.seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    let report = &response["observation"];
    assert_eq!(report["state"], "playing");
    assert_eq!(report["scene"], "The Night at Sallow Mill");
    assert_eq!(report["plays"], "Ilse Varrow");
    assert_eq!(
        entries(report),
        [
            "-- Beat 1 --",
            "The GM (hexagon): narration",
            "Ilse Varrow (circle): pass, private",
            "-- Beat 2 --",
            "The GM (hexagon): narration",
            "Maren Esk (triangle): attempt",
            "Ilse Varrow (circle): words",
            "Ilse Varrow (circle): attempt",
            "The GM (hexagon): outcome",
            "The GM (hexagon): narration",
            "The GM (hexagon): clarification, private",
            "Ilse Varrow (circle): clarified, private",
            "The GM (hexagon): check, private",
            "Ilse Varrow (circle): withdrawal, private",
            "-- Beat 3 --",
            "The GM (hexagon): narration",
            "Odile Fenn (diamond): speech",
            "Ilse Varrow (circle): question, private",
            "The GM (hexagon): answer, private",
            "Maren Esk (triangle): words",
            "Garrow Teague (rounded square): whisper, private",
            "Garrow Teague (rounded square): attempt",
            "Ilse Varrow (circle): words",
            "Ilse Varrow (circle): attempt",
            "The GM (hexagon): outcome",
            "The GM (hexagon): narration",
            "The GM (hexagon): check, private",
            "Ilse Varrow (circle): roll, private",
            "The GM (hexagon): outcome",
            "The GM (hexagon): narration",
            "Odile Fenn (diamond): speech",
            "-- Beat 4 --",
            "The GM (hexagon): narration",
            "Maren Esk (triangle): words",
            "Maren Esk (triangle): attempt",
        ],
        "Each entry has its speaker's shape and name, and its kind, and what passes between \
         another player and the GM is not among them"
    );
    // Words only some seats see name who sees them.
    let private = report["stream"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["kind"] == "whisper")
        .unwrap();
    assert_eq!(private["words"], "whispers to you");
    assert_eq!(private["sees"], json!(["you", "Garrow Teague", "the GM"]));
    assert_eq!(
        private["text"],
        "\u{201c}She has been at the wheel tonight. Watch her hands.\u{201d}"
    );
    // The rail: the seats, which PC the window plays, who has had their say and whose say
    // is owed.
    assert_eq!(
        report["rail"],
        json!([
            {"name": "The GM", "shape": "hexagon", "you": false, "status": "opened beat 4"},
            {"name": "Ilse Varrow", "shape": "circle", "you": true, "status": "say owed"},
            {"name": "Garrow Teague", "shape": "rounded square", "you": false, "status": "say owed"},
            {"name": "Maren Esk", "shape": "triangle", "you": false, "status": "has had their say"},
        ])
    );
    assert_eq!(
        report["waiting"],
        json!(["Waiting for the say of Ilse Varrow and Garrow Teague."])
    );
    // The window supports 1280×720: the stream keeps its measure there, in the middle.
    let layout = &response["table"];
    assert_eq!(layout["viewport"], json!([1280.0, 720.0]));
    assert_eq!(layout["stream"]["width"], layout["stream"]["measure"]);
    let width = layout["stream"]["width"].as_f64().unwrap();
    assert_eq!(
        layout["stream"]["left"].as_f64().unwrap(),
        (1280.0 - width) / 2.0
    );
    assert_eq!(layout["follows_newest"], true);
    moment
        .seat
        .captures(&moment.picture("the-studies-moment-1280x720.png"));

    // A new entry appears as it arrives: Garrow has his say.
    says(
        &mut moment.garrow,
        4,
        json!({"words": "There is a hoist door on the yard side.", "pass": true}),
    );
    let said = moment.seat.until("Garrow's say", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Garrow Teague (rounded square): words")
    });
    assert_eq!(said["table"]["follows_newest"], true);
}

#[test]
fn a_whisper_between_two_companions_shows_who_whispers_to_whom_and_none_of_the_words() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1280x720");
    let whisper = json!({"words": "Teodric knows my face.", "to": "Maren Esk",
        "attempt": "Pulls his hood up."});
    says(&mut moment.garrow, 4, whisper);
    let seen = moment.seat.until("Garrow's say", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Garrow Teague (rounded square): attempt")
    });
    let report = &seen["observation"];
    let entry = by_entry(report).len() - 2;
    let whispers = &by_entry(report)[entry];
    assert_eq!(whispers["speaker"], "Garrow Teague");
    assert_eq!(whispers["kind"], "whispering");
    assert_eq!(whispers["words"], "whispers to Maren Esk");
    let told = "They whisper together. You can\u{2019}t make out the words.";
    assert_eq!(whispers["text"], told);
    assert_eq!(
        whispers["sees"],
        Value::Null,
        "It is no secret of the owner's"
    );
    // The GM hears the words, and nothing the window holds does.
    assert!(context(&mut moment.gm).contains("Teodric knows my face."));
    for item in report["stream"].as_array().unwrap() {
        for field in ["text", "words"] {
            let shown = item[field].as_str().unwrap_or_default();
            assert!(!shown.contains("knows my face"), "{item:#}");
        }
    }
    moment
        .seat
        .captures(&moment.picture("a-whisper-beside-you-1280x720.png"));

    let kept = moment.seat.keeps(entry);
    let note = notes(&kept).last().unwrap().clone();
    assert_eq!(note["label"], "Garrow Teague \u{b7} beat 4");
    assert_eq!(note["text"], told);
    assert_eq!(note["privately"], Value::Null, "{note:#}");
    assert_eq!(note["signed"], "whispers to Maren", "{note:#}");
}

/// Every kind of entry that the characters' perspectives brought, and the owner's own hidden
/// part, pass and question, each kept in the journal under its label and with words that can be
/// picked and copied from it. The states no study draws are pictured in both themes at the
/// studies' size: a passage for Ilse and one other, and her attempt with a hidden part alone.
#[test]
fn what_the_character_perceives_stands_in_the_conversation_and_the_journal_as_such_and_its_words_can_be_copied()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    const BANK: &str = "Up the bank";
    let mut moment = Moment::played("1280x3400", |owner, gm, garrow, maren| {
        let parts = [
            narration(MILL),
            told_to(&["Ilse"], narration("The latch is wet, and warm.")),
        ];
        acts(gm, "open_beat", opening(1, &parts));
        says(
            garrow,
            1,
            json!({"words": "Watch both her hands.", "to": "Ilse Varrow",
                   "attempt": "Steps past the lamp."}),
        );
        says(
            maren,
            1,
            json!({"words": "Teodric knows my face.", "to": "Garrow Teague",
                   "attempt": "Pulls her hood up."}),
        );
        owner_says(
            owner,
            1,
            "Who else is awake? /attempt Holds her eye all the while. /hidden Keeps a hand on \
             the silver.",
        );
        // A loss told to Ilse by name is no part of what follows Garrow's attempt.
        let parts = [
            narration("The lamp swings on its hook."),
            told_to(&["Ilse"], narration("Your belt hangs lighter now.")),
            narration("Odile does not turn round."),
        ];
        acts(gm, "narrate_outcome", outcome(1, "Garrow Teague", &parts));
        follows(gm, 1, "Maren Esk", "The hood drips.");
        follows(gm, 1, "Ilse Varrow", "She looks away first.");

        let parts = [goes(&["Garrow"], BANK), narration("Garrow goes to listen.")];
        acts(gm, "open_beat", opening(2, &parts));
        says(
            garrow,
            2,
            json!({"words": "Riders! Two of them!", "pass": true}),
        );
        says(maren, 2, json!({"pass": true}));
        owner.sees("Needs your response: Your say in beat 2");
        owner.types("/ask Is there another door?");
        owner.sees("Asked the GM");
        acts(
            gm,
            "answer_question",
            json!({"question": 1, "kind": "can_tell", "words": "One, on the yard side."}),
        );
        owner_says(owner, 2, "I heard nothing yet. /pass");

        let parts = [
            heard(
                "up the bank",
                told_in(YARD, speech("Garrow", "Riders! Two of them!")),
            ),
            heard(
                "the road",
                told_in(YARD, narration("Hooves, on wet stone.")),
            ),
            goes(&["Garrow"], YARD),
            narration("Garrow comes back at a run."),
            told_to(
                &["Ilse", "Maren"],
                narration("There is fresh mud on his knees."),
            ),
        ];
        acts(gm, "open_beat", opening(3, &parts));
        owner_says(owner, 3, "/hidden Turns the key behind her back.");
    });
    let shown = moment.seat.until("Ilse's last say", |response| {
        let last = last_entry(&response["observation"]);
        last["kind"] == "hidden" && last["text"] == "Turns the key behind her back."
    });
    let stream = by_entry(&shown["observation"]);
    let null = Value::Null;
    // Each entry's words, what the conversation says of them, and the journal's label after who
    // said them and when: whom they were private with, and where they came from.
    let label = |private: &str| (json!(private), null.clone());
    let signed = |words: &str| (null.clone(), json!(words));
    let to_you = "Only you notice this";
    let two = "Only you and Maren Esk notice this";
    for (text, stands, (privately, sign)) in [
        (
            "The latch is wet, and warm.",
            json!(["The GM", "narrates, to you", to_you, null]),
            label("only you notice this"),
        ),
        (
            "\u{201c}Watch both her hands.\u{201d}",
            json!([
                "Garrow Teague",
                "whispers to you",
                "Only you hear this",
                null
            ]),
            label("whispered to you"),
        ),
        (
            "They whisper together. You can\u{2019}t make out the words.",
            json!(["Maren Esk", "whispers to Garrow", null, "whisper"]),
            signed("whispers to Garrow"),
        ),
        (
            "Keeps a hand on the silver.",
            json!(["Ilse Varrow", "you", "Only the GM is told", null]),
            label("only the GM is told"),
        ),
        (
            "Your belt hangs lighter now.",
            json!(["The GM", "narrates, to you", to_you, null]),
            label("only you notice this"),
        ),
        (
            "\u{201c}Is there another door?\u{201d}",
            json!([
                "Ilse asks the GM",
                "a question, not a say",
                "Between you and the GM",
                null
            ]),
            label("between you and the GM"),
        ),
        (
            "One, on the yard side.",
            json!(["The GM", "answers you", "Between you and the GM", null]),
            label("between you and the GM"),
        ),
        (
            "\u{201c}Riders! Two of them!\u{201d}",
            json!(["Garrow Teague", "heard from up the bank", null, "heard"]),
            signed("heard from up the bank"),
        ),
        (
            "Hooves, on wet stone.",
            json!(["The GM", "you hear, from the road", null, "heard"]),
            signed("you hear, from the road"),
        ),
        (
            "There is fresh mud on his knees.",
            json!(["The GM", "narrates, to you", two, null]),
            label("only you and Maren Esk notice this"),
        ),
        (
            "Turns the key behind her back.",
            json!([
                "Ilse Varrow",
                "you",
                "Attempts \u{b7} only the GM is told",
                null
            ]),
            label("only the GM is told"),
        ),
    ] {
        let index = stream
            .iter()
            .position(|item| item["text"] == text)
            .unwrap_or_else(|| panic!("No {text:?} in {stream:#?}"));
        let found = &stream[index]["stands"];
        let found = ["name", "under", "frame", "sign"].map(|part| &found[part]);
        assert_eq!(json!(found), stands, "{text}");
        let kept = moment.seat.keeps(index);
        let note = notes(&kept).last().unwrap().clone();
        assert_eq!(note["text"], text, "{note:#}");
        assert_eq!(note["privately"], privately, "{note:#}");
        assert_eq!(note["signed"], sign, "{note:#}");
        // Words of it are picked with the pointer, and copied as they were said.
        moment.seat.selects_words(index);
        let copied = moment.seat.presses_in_composer("selection:copy");
        let words: Vec<&str> = text.split(' ').take(3).collect();
        assert_eq!(
            selection(&copied)["copied"]["words"],
            words.join(" "),
            "{text}"
        );
        moment.seat.keys("Escape");
    }
    // Ilse's pass has no words of its own.
    let pass = stream.iter().position(|item| item["kind"] == "pass");
    let kept = moment.seat.keeps(pass.expect("Ilse's pass"));
    let note = notes(&kept).last().unwrap().clone();
    assert_eq!(note["text"], "Passes");
    assert_eq!(note["privately"], "only the GM is told");
    // What was told to Ilse alone is told apart from what follows Garrow's attempt, which then
    // goes on under its mark.
    let above = |text: &str| {
        let item = stream.iter().find(|item| item["text"] == text);
        item.unwrap()["stands"]["above"].clone()
    };
    assert_eq!(above("The lamp swings on its hook."), null);
    assert_eq!(above("Your belt hangs lighter now."), "a break");
    assert_eq!(
        above("Odile does not turn round."),
        "What follows Garrow Teague\u{2019}s attempt"
    );
    // The words kept last have landed in the journal.
    moment.seat.advances(45);
    in_both_themes(&moment.seat, &moment.pictures, "every-new-entry");

    moment.seat.closes(&mut moment.owner);
    installs_window(&moment.data, &moment.socket, "3072x1728");
    let seat = Seat::opened(&mut moment.owner, &moment.data, &moment.socket);
    to_the_newest(&seat);
    let name = "for-you-and-one-other-and-a-hidden-part-alone";
    in_both_themes(&seat, &moment.pictures, name);
}

/// The stream of a report, and what the composer and the waiting line say.
fn beside_the_rail(response: &Value) -> Value {
    let report = &response["observation"];
    json!([report["stream"], report["composer"], report["waiting"]])
}

#[test]
fn what_passes_between_another_player_and_the_gm_is_in_neither_the_report_nor_the_picture_and_opens_no_tray()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1440x1600");
    let before = moment.seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    let pictured = moment
        .seat
        .captures(&moment.picture("before-the-question.png"));

    // Garrow asks the GM, and the GM answers him.
    acts(
        &mut moment.garrow,
        "ask_gm",
        json!({"beat": 4, "words": "Does Odile carry a knife?"}),
    );
    acts(
        &mut moment.gm,
        "answer_question",
        json!({"question": 2, "kind": "can_tell", "words": "A short one, at her belt, under the apron."}),
    );
    // Anything the table told the window of it was sent before the GM's answer returned.
    std::thread::sleep(Duration::from_millis(500));
    let after = moment.seat.until("what the table told it", |_| true);
    assert_eq!(
        after["observation"], before["observation"],
        "Garrow's question is not in the window's report"
    );
    assert!(
        moment
            .seat
            .captures(&moment.picture("after-the-question.png"))
            == pictured,
        "Garrow's question is not in the window's picture"
    );

    // Garrow passes, which the stream does not tell, and Ilse attempts something: the GM
    // resolves Maren's attempt first.
    let stream = after["observation"]["stream"].clone();
    says(&mut moment.garrow, 4, json!({"pass": true}));
    std::thread::sleep(Duration::from_millis(500));
    let passed = moment.seat.until("what the table told it", |_| true);
    assert_eq!(
        passed["observation"]["stream"], stream,
        "Garrow's pass is not in the window's conversation"
    );
    moment.seat.presses_in_composer(ATTEMPT);
    moment
        .seat
        .types(ATTEMPT_WORDS, "Listens at the foot of the stair.");
    moment.seat.activates(SEND);
    let had = moment.seat.until("the say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    let pictured = moment
        .seat
        .captures(&moment.picture("before-maren-s-check.png"));

    // The GM asks Maren about her attempt, she answers, the GM calls a check and she rolls:
    // the window stays as it was at each step.
    let of = |more: Value| {
        let mut arguments = json!({"beat": 4, "pc": "Maren Esk"});
        for (name, value) in more.as_object().unwrap() {
            arguments[name] = value.clone();
        }
        arguments
    };
    let asked = of(json!({"words": "Between them, or on the stair itself?"}));
    let check = of(json!({"difficulty": "likely", "risk": "Odile shoves past you."}));
    for (seat, tool, arguments) in [
        ("gm", "ask_about_attempt", asked),
        (
            "maren",
            "answer_gm",
            json!({"beat": 4, "words": "On the lowest step."}),
        ),
        ("gm", "call_check", check),
        ("maren", "roll_dice", json!({"beat": 4})),
    ] {
        let agent = match seat {
            "gm" => &mut moment.gm,
            _ => &mut moment.maren,
        };
        acts(agent, tool, arguments);
        std::thread::sleep(Duration::from_millis(500));
        let after = moment.seat.until("what the table told it", |_| true);
        assert_eq!(
            after["observation"], had["observation"],
            "Maren's {tool} is in the window's report"
        );
    }
    assert!(
        moment
            .seat
            .captures(&moment.picture("after-maren-s-roll.png"))
            == pictured,
        "Maren's check or roll is in the window's picture"
    );

    // The control: the GM tells what follows Maren's attempt, the same way.
    follows(
        &mut moment.gm,
        4,
        "Maren Esk",
        "Odile stops short of the stair.",
    );
    let told = moment
        .seat
        .until("what follows Maren's attempt", |response| {
            entries(&response["observation"]).last().map(String::as_str)
                == Some("The GM (hexagon): narration")
        });
    assert_ne!(told["observation"]["stream"], had["observation"]["stream"]);
    assert!(
        moment
            .seat
            .captures(&moment.picture("after-maren-s-outcome.png"))
            != pictured,
        "What everyone is told changes the picture"
    );
}

#[test]
fn what_the_owner_alone_notices_and_what_is_heard_from_elsewhere_are_marked_as_such() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let moment = Moment::played("1280x720", |owner, gm, garrow, maren| {
        let bank = "On the bank";
        let parts = [
            goes(&["Ilse", "Maren"], YARD),
            goes(&["Garrow"], bank),
            narration(MILL),
            told_in(bank, narration("Reeds.")),
            told_to(&["Ilse"], narration("The mule limps.")),
            told_to(&["Ilse", "Maren"], narration("It is cold.")),
        ];
        acts(gm, "open_beat", opening(1, &parts));
        says(
            garrow,
            1,
            json!({"words": "Riders! Two of them.", "pass": true}),
        );
        says(maren, 1, json!({"pass": true}));
        owner_says(owner, 1, "/pass");
        let parts = [
            heard("up the bank", told_in(YARD, speech("Garrow", "riders"))),
            heard("the road", told_in(YARD, narration("Hooves."))),
            heard("the road", told_in(YARD, speech("Odile Fenn", "Who goes?"))),
            heard("the mill", told_to(&["Ilse"], narration("A board creaks."))),
        ];
        acts(gm, "open_beat", opening(2, &parts));
    });
    let response = moment.seat.until("what the GM told last", |response| {
        response["observation"]["stream"]
            .as_array()
            .and_then(|stream| stream.last())
            .is_some_and(|item| item["text"] == "A board creaks.")
    });
    let shown: Vec<Value> = response["observation"]["stream"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["kind"] == "narration" || item["kind"] == "speech")
        .map(|item| {
            json!([
                item["speaker"],
                item["shape"],
                item["words"],
                item["label"],
                item["text"]
            ])
        })
        .collect();
    let alone = "Only you notice this";
    let gm = "The GM";
    assert_eq!(
        json!(shown),
        json!([
            [gm, "hexagon", "narrates", null, MILL],
            [gm, "hexagon", "narrates, to you", alone, "The mule limps."],
            [gm, "hexagon", "narrates", null, "It is cold."],
            [
                "Garrow Teague",
                "rounded square",
                "heard from up the bank",
                null,
                "\u{201c}Riders!\u{201d}"
            ],
            [gm, "hexagon", "you hear, from the road", null, "Hooves."],
            [
                "Odile Fenn",
                "diamond",
                "heard from the road, voiced by the GM",
                null,
                "\u{201c}Who goes?\u{201d}"
            ],
            [
                gm,
                "hexagon",
                "you hear, from the mill",
                alone,
                "A board creaks."
            ],
        ])
    );
    moment
        .seat
        .captures(&moment.picture("noticed-and-heard-1280x720.png"));
}

#[test]
fn a_companion_s_withdrawal_shows_nothing_and_the_owner_s_own_clarification_and_check_still_open() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::played("1280x720", |owner, gm, garrow, maren| {
        opens(gm, 1, MILL);
        says(garrow, 1, json!({"attempt": "Tries the barred door."}));
        says(maren, 1, json!({"pass": true}));
        owner_says(
            owner,
            1,
            &format!("Mistress Fenn, who else is awake? /attempt {HER_ATTEMPT}"),
        );
    });
    let seat = &moment.seat;
    let before = seat.until("Ilse's attempt", |response| {
        response["observation"]["composer"]["form"] == "had"
            && entries(&response["observation"]).last().map(String::as_str)
                == Some("Ilse Varrow (circle): attempt")
    });
    acts(
        &mut moment.gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Garrow Teague", "words": "Break it, or ease it?"}),
    );
    acts(&mut moment.garrow, "withdraw_attempt", json!({"beat": 1}));
    std::thread::sleep(Duration::from_millis(500));
    let after = seat.until("what the table told it", |_| true);
    assert_eq!(beside_the_rail(&after), beside_the_rail(&before));
    assert_eq!(after["observation"], before["observation"]);

    // Ilse's own attempt is in hand: the GM's clarification of it takes the composer, the
    // check on it opens the tray, and the window waits for her, not for Garrow.
    acts(
        &mut moment.gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Ilse Varrow", "words": "From where do you watch her?"}),
    );
    let asked = seat.until("the GM's clarification", |response| {
        response["observation"]["composer"]["form"] == "clarification"
    });
    assert_eq!(
        asked["observation"]["waiting"],
        json!(["Waiting for Ilse Varrow to answer the GM\u{2019}s question about the attempt."])
    );
    seat.types(ANSWER, "From the door.");
    seat.activates(SEND);
    seat.until("her answer", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Ilse Varrow (circle): clarified, private")
    });
    acts(
        &mut moment.gm,
        "call_check",
        json!({"beat": 1, "pc": "Ilse Varrow", "difficulty": "uncertain", "risk": HER_RISK}),
    );
    let called = seat.until("the tray waiting for Ilse", |response| {
        tray_state(&response["observation"], "Ilse Varrow").as_deref() == Some("waiting")
    });
    assert_eq!(
        tray(&called["observation"], "Ilse Varrow")["controls"],
        json!(["Roll the dice", "Withdraw"])
    );
    assert_eq!(
        called["observation"]["waiting"],
        json!(["Waiting for Ilse Varrow to roll the dice or withdraw the attempt."])
    );
    let _ = &mut moment.owner;
}

#[test]
fn the_window_shows_the_owner_the_hidden_part_of_their_own_attempt_wherever_it_shows_the_attempt() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // The console takes both parts, and the window shows them.
    let hidden = "Keeps a hand on the silver.";
    let mut moment = Moment::played("1280x720", |owner, gm, garrow, maren| {
        opens(gm, 1, MILL);
        says(garrow, 1, json!({"hidden": "Palms the key."}));
        says(maren, 1, json!({"pass": true}));
        let say = format!("Who else is awake? /attempt {HER_ATTEMPT} /hidden {hidden}");
        owner_says(owner, 1, &say);
    });
    let seat = &moment.seat;
    let said = seat.until("Ilse's say", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    // Garrow's hidden part, like a pass, is nowhere in it.
    assert_eq!(
        entries(&said["observation"])[2..],
        [
            "Ilse Varrow (circle): words",
            "Ilse Varrow (circle): attempt",
            "Ilse Varrow (circle): hidden, private",
        ]
    );
    let own = last_entry(&said["observation"]);
    assert_eq!(own["label"], "The hidden part of the attempt");
    assert_eq!(own["text"], hidden);
    assert_eq!(own["sees"], json!(["you", "the GM"]));
    seat.captures(&moment.picture("your-hidden-part-1280x720.png"));
    seat.looks("theme-light");
    seat.captures(&moment.picture("your-hidden-part-light-1280x720.png"));
    seat.looks("theme-dark");

    // What the GM asks of the attempt, its check and its withdrawal show both parts.
    let whole = format!("{HER_ATTEMPT} (hidden part: {hidden})");
    acts(
        &mut moment.gm,
        "narrate_outcome",
        outcome(
            1,
            "Garrow Teague",
            &[told_to(&["Garrow"], narration("It is cold."))],
        ),
    );
    acts(
        &mut moment.gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Ilse Varrow", "words": "Which hand?"}),
    );
    let asked = seat.until("the GM's clarification", |response| {
        response["observation"]["composer"]["form"] == "clarification"
    });
    assert_eq!(asked["observation"]["composer"]["attempt"], whole);
    seat.types(ANSWER, "The left.");
    seat.activates(SEND);
    seat.until("her answer", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Ilse Varrow (circle): clarified, private")
    });
    acts(
        &mut moment.gm,
        "call_check",
        json!({"beat": 1, "pc": "Ilse Varrow", "difficulty": "uncertain", "risk": HER_RISK}),
    );
    let called = seat.until("the tray waiting for Ilse", |response| {
        tray_state(&response["observation"], "Ilse Varrow").as_deref() == Some("waiting")
    });
    assert_eq!(
        tray(&called["observation"], "Ilse Varrow")["attempt"],
        whole
    );
    seat.activates(campaign_window::tray::WITHDRAW);
    let withdrawn = seat.until("the withdrawal", |response| {
        last_entry(&response["observation"])["kind"] == "withdrawal"
    });
    assert_eq!(last_entry(&withdrawn["observation"])["text"], whole);
    let _ = &mut moment.owner;
}

#[test]
fn the_waiting_words_name_characters_and_the_gm_and_are_the_same_whoever_holds_the_awaited_seat() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Moment {
        mut owner,
        data,
        socket,
        garrow_file,
        gm_file,
        gm,
        garrow,
        mut maren,
        seat,
        pictures,
        _folder,
    } = Moment::rebuilt("1280x720");
    let picture = |name: &str| pictures.join(name);
    let held = seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    let waiting = json!(["Waiting for the say of Ilse Varrow and Garrow Teague."]);
    assert_eq!(held["observation"]["waiting"], waiting);
    let pictured = seat.captures(&picture("garrow-held-by-a-session.png"));

    // Garrow's session ends: the seat is handed over and no session holds it.
    support::free::ends(garrow);
    owner.until_seats("no session holds it yet");
    std::thread::sleep(Duration::from_millis(500));
    let unheld = seat.until("what the table told it", |_| true);
    assert_eq!(
        unheld["observation"], held["observation"],
        "The window says the same whoever holds the seat it waits for, or if nobody does"
    );
    assert!(
        seat.captures(&picture("garrow-held-by-nobody.png")) == pictured,
        "The window shows the same whoever holds the seat it waits for, or if nobody does"
    );

    // A new session holds Garrow's seat and has his say; the owner closes the window, has
    // Ilse's say at the console and opens the window again, and the GM is awaited.
    let mut garrow = Agent::launch(&garrow_file);
    says(&mut garrow, 4, json!({"pass": true}));
    seat.until("Garrow's pass", |response| {
        response["observation"]["waiting"] == json!(["Waiting for the say of Ilse Varrow."])
    });
    seat.closes(&mut owner);
    owner_says(&mut owner, 4, "/pass");
    let seat = Seat::opened(&mut owner, &data, &socket);
    // From the say on, the window waits for the others and names none of them.
    let others = json!(["Waiting for the others."]);
    let gm_held = seat.until("the GM awaited", |response| {
        response["observation"]["waiting"] == others
    });
    let pictured = seat.captures(&picture("the-gm-held-by-a-session.png"));
    support::free::ends(gm);
    owner.until_seats("no session holds it yet");
    std::thread::sleep(Duration::from_millis(500));
    let gm_unheld = seat.until("what the table told it", |_| true);
    assert_eq!(gm_unheld["observation"], gm_held["observation"]);
    assert!(seat.captures(&picture("the-gm-held-by-nobody.png")) == pictured);
    let _ = (&mut maren, &gm_file);
}

#[test]
fn a_window_left_open_after_the_scene_ends_says_so_and_the_stream_keeps_its_share_in_a_larger_window()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1920x1080");
    let open = moment.seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    // A larger window gives the stream the studies' share of its width, 1920 × 1380/3072,
    // in the middle, laid on whole pixels.
    let layout = &open["table"];
    assert_eq!(layout["viewport"], json!([1920.0, 1080.0]));
    assert_eq!(layout["stream"]["measure"], 862.5);
    let width = layout["stream"]["width"].as_f64().unwrap();
    assert!((width - 862.5).abs() < 1.0, "{layout:#}");
    assert!(
        (layout["stream"]["left"].as_f64().unwrap() - (1920.0 - width) / 2.0).abs() < 1.0,
        "{layout:#}"
    );
    let revision = open["revision"].clone();
    moment
        .seat
        .captures(&moment.picture("the-studies-moment-1920x1080.png"));

    moment.owner.types("/stop");
    moment.owner.sees("The party stops here.");
    let ended = moment.seat.until("the scene's end", |response| {
        response["observation"]["state"] == "ended"
    });
    let report = &ended["observation"];
    assert_eq!(
        report["notice"],
        json!({"title": "The scene has ended", "body": "You can still read it, and keep notes from it."})
    );
    assert_eq!(report["waiting"], json!([]), "Nothing is waited for");
    assert_ne!(
        ended["revision"], revision,
        "The window's revision moves at the end"
    );
    moment
        .seat
        .captures(&moment.picture("the-scene-has-ended-1920x1080.png"));
    let light = moment.seat.looks("theme-light");
    assert_eq!(look_of(&light), ("light".to_owned(), 1.0));
    assert_eq!(light["observation"]["notice"], report["notice"]);
    moment
        .seat
        .captures(&moment.picture("the-scene-has-ended-light-1920x1080.png"));
    let _ = (&mut moment.gm, &mut moment.garrow, &mut moment.maren);
}

/// Whether `inner` stands inside `outer`, with half a pixel for rounding.
fn inside(inner: [f64; 4], outer: [f64; 4]) -> bool {
    inner[0] >= outer[0] - 0.5
        && inner[1] >= outer[1] - 0.5
        && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5
        && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5
}

/// The place under the scene's name and the rail's seats with their statuses, in `response`.
fn where_everyone_is(response: &Value) -> Value {
    let report = &response["observation"];
    let rail = report["rail"].as_array().unwrap().iter();
    let rail = rail.map(|card| json!([card["name"], card["status"]]));
    json!([report["place"], rail.collect::<Vec<_>>()])
}

/// Take the reader to the newest entry.
fn to_the_newest(seat: &Seat) {
    if !seat.settled()["observation"]["below"].is_null() {
        seat.presses("new-below");
    }
}

/// Each beat's rule in `response`'s stream: its number, the place it names, and what stands
/// under it when it opened with nothing new.
fn rules(response: &Value) -> Vec<Value> {
    let stream = response["observation"]["stream"].as_array().unwrap().iter();
    stream
        .filter(|item| !item["rule"].is_null())
        .map(|item| json!([item["rule"], item["place"], item["quiet"]]))
        .collect()
}

/// How the rail in the window's `picture`, drawn in `theme`, shows where everyone is: whether
/// the place under the scene's name is written in the colour of what asks for the owner,
/// whether a card has an outline or words in it, and whether Garrow's and Maren's tokens have
/// their full colours. The rail is the window's top, 60 of the smallest window's 720 pixels
/// high, and the cards leave its first quarter to the scene.
fn drawn_in_the_rail(picture: &Path, theme: Theme) -> [bool; 4] {
    let picture = image::open(picture)
        .expect("The window's picture")
        .to_rgb8();
    let (rail, scene) = (picture.height() * 60 / 720, picture.width() / 4);
    let holds = |from: u32, to: u32, colour: [u8; 3]| {
        let pixels = picture.enumerate_pixels();
        let within = pixels.filter(|(x, y, _)| *y < rail && (from..to).contains(x));
        within.filter(|(_, _, pixel)| pixel.0 == colour).count() > 100
    };
    let token = |name: &str| {
        let own = if theme == Theme::Light { "light/" } else { "" };
        let art = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("art/{own}{name}.png"));
        let token = image::open(art).unwrap().to_rgb8();
        token.get_pixel(token.width() / 2, token.height() / 2).0
    };
    let (open, end) = (rgb(theme.palette().open), picture.width());
    // In the dark theme Ilse's token has that colour too, so there her card always holds it.
    [
        holds(0, scene, open),
        theme == Theme::Light && holds(scene, end, open),
        holds(scene, end, token("token-second")),
        holds(scene, end, token("token-third")),
    ]
}

/// What the window says under the rule of a beat that opened with nothing new.
const NOTHING_CHANGES: &str = "Nothing changes where you are.";

/// The moments of `art/rounds/03-perspective`, rebuilt in the public scene, each in both themes
/// at the studies' size and at the smallest window's: the party together in beat 4, apart in
/// beat 6, and Ilse alone in beat 9.
#[test]
fn the_window_says_where_the_character_is_and_who_is_with_them_together_apart_and_alone() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    const RACE: &str = "Down by the race";
    const BARGE: &str = "On the barge";
    let Moment {
        mut owner,
        data,
        socket,
        mut gm,
        mut garrow,
        mut maren,
        seat,
        pictures,
        _folder,
        ..
    } = Moment::rebuilt("3072x1728");
    // Pictures of `name` at both sizes, once the seats stand as `stands` has them: what the
    // window shows, the same at both. The window is closed after it.
    let shows = |owner: &mut Owner, seat: Seat, name: &str, stands: Value| {
        let shown = seat.until(name, |response| where_everyone_is(response) == stands);
        to_the_newest(&seat);
        in_both_themes(&seat, &pictures, name);
        seat.closes(owner);
        installs_window(&data, &socket, "1280x720");
        let small = Seat::opened(owner, &data, &socket);
        let shown_small = small.until(name, |response| where_everyone_is(response) == stands);
        assert_eq!(rules(&shown_small), rules(&shown));
        to_the_newest(&small);
        in_both_themes(&small, &pictures, name);
        small.closes(owner);
        installs_window(&data, &socket, "3072x1728");
        shown
    };
    // The place, whether a card asks for the owner, which only the light theme tells, and
    // whether Garrow and Maren stand out, as each theme's picture of `name` draws them.
    let drawn = |name: &str| {
        [Theme::Dark, Theme::Light].map(|theme| {
            let picture = pictures.join(format!("{name}-{}-3072x1728.png", theme.name()));
            drawn_in_the_rail(&picture, theme)
        })
    };
    let had = "has had their say";

    // Beat 4: everyone is in the yard, and Garrow whispers to Maren.
    says(
        &mut garrow,
        4,
        json!({"words": "If I am not back, do not wait.", "to": "Maren Esk",
               "attempt": "Leaves the yard and goes down to the race, toward the sound."}),
    );
    let stands = json!([
        YARD,
        [
            ["The GM", "opened beat 4"],
            ["Ilse Varrow", "say owed"],
            ["Garrow Teague", had],
            ["Maren Esk", had]
        ]
    ]);
    let shown = shows(&mut owner, seat, "together", stands);
    let quiet = Value::Null;
    assert_eq!(
        rules(&shown),
        (1..=4)
            .map(|beat| json!([format!("Beat {beat}"), YARD, quiet]))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        drawn("together"),
        [[true, false, true, true], [true, true, true, true]]
    );

    // Garrow leaves in beat 4's outcome. In beat 5 Ilse keeps part of her attempt to the GM.
    owner_says(
        &mut owner,
        4,
        "Whose weight is that, mistress? /attempt Lights the lamp again.",
    );
    follows(&mut gm, 4, "Maren Esk", "Odile stops short of the stair.");
    let leaves = [
        narration("Garrow goes down toward the race. Ten paces, and the rain has him."),
        goes(&["Garrow"], RACE),
        told_in(RACE, narration("The water is loud, and a lamp is coming.")),
    ];
    acts(
        &mut gm,
        "narrate_outcome",
        outcome(4, "Garrow Teague", &leaves),
    );
    follows(&mut gm, 4, "Ilse Varrow", "The wick takes.");
    opens(&mut gm, 5, "The board above does not creak again.");
    says(
        &mut maren,
        5,
        json!({"words": "He should have taken the lantern.", "pass": true}),
    );
    says(
        &mut garrow,
        5,
        json!({"words": "Riders! Two, with a lamp!", "pass": true}),
    );
    owner_says(
        &mut owner,
        5,
        "Let him listen first. /attempt Turns the lamp on the stair. /hidden Keeps a hand on \
         the silver.",
    );
    follows(
        &mut gm,
        5,
        "Ilse Varrow",
        "There are wet prints on the stair, going up. Odile sees you looking, and takes one \
         step back along the wall.",
    );
    // Beat 6: Ilse alone notices something, and hears Garrow.
    let parts = [
        told_to(
            &["Ilse"],
            narration("There is a coil of new rope under her shawl, dry."),
        ),
        heard(
            "down by the race",
            told_in(YARD, speech("Garrow", "Riders! Two, with a lamp!")),
        ),
    ];
    acts(&mut gm, "open_beat", opening(6, &parts));
    says(
        &mut maren,
        6,
        json!({"words": "You heard him.",
               "attempt": "Turns the lantern down and steps off into the orchard."}),
    );
    let seat = Seat::opened(&mut owner, &data, &socket);
    let stands = json!([
        YARD,
        [
            ["The GM", "opened beat 6"],
            ["Ilse Varrow", "say owed"],
            ["Garrow Teague", "elsewhere"],
            ["Maren Esk", had]
        ]
    ]);
    let shown = shows(&mut owner, seat, "apart", stands);
    assert_eq!(
        rules(&shown)[4..],
        [
            json!(["Beat 5", YARD, quiet]),
            json!(["Beat 6", YARD, quiet])
        ]
    );
    assert_eq!(
        drawn("apart"),
        [[true, false, false, true], [true, true, false, true]],
        "Garrow is faded"
    );

    // Maren leaves too, and Ilse goes onto the barge as beat 8 opens.
    says(&mut garrow, 6, json!({"pass": true}));
    owner_says(
        &mut owner,
        6,
        "Who are you waiting for, mistress? /attempt Walks up to her, hands open.",
    );
    let leaves = [
        goes(&["Maren"], "In the orchard"),
        told_to(&["Maren"], narration("Wet leaves, and no light.")),
    ];
    acts(&mut gm, "narrate_outcome", outcome(6, "Maren Esk", &leaves));
    follows(&mut gm, 6, "Ilse Varrow", "She lets the rope go.");
    opens(
        &mut gm,
        7,
        "Behind you the orchard has closed over Maren and the light.",
    );
    for companion in [&mut garrow, &mut maren] {
        says(companion, 7, json!({"pass": true}));
    }
    owner_says(
        &mut owner,
        7,
        "Take me over. Now, and only me. /attempt Steps onto the barge.",
    );
    follows(&mut gm, 7, "Ilse Varrow", "Odile takes the pole.");
    let parts = [
        goes(&["Ilse"], BARGE),
        told_in(
            BARGE,
            narration("She pushes off, and the rain closes over the yard."),
        ),
        heard(
            "the yard",
            told_in(
                BARGE,
                narration("A horse, hard on the stones. Somebody laughs."),
            ),
        ),
    ];
    acts(&mut gm, "open_beat", opening(8, &parts));
    for companion in [&mut garrow, &mut maren] {
        says(companion, 8, json!({"pass": true}));
    }
    owner_says(
        &mut owner,
        8,
        "You cut your own rope. Why? /attempt Sits down between her and the pole.",
    );
    let sits = told_in(BARGE, narration("She looks at the rope, and not at you."));
    let told = told_in(
        BARGE,
        speech(
            "Odile Fenn",
            "Because I was told what comes over behind you.",
        ),
    );
    acts(
        &mut gm,
        "narrate_outcome",
        outcome(8, "Ilse Varrow", &[sits, told]),
    );
    // Beat 9 opens for the others alone.
    let parts = [told_in(RACE, narration("The riders have dismounted."))];
    acts(&mut gm, "open_beat", opening(9, &parts));
    owner_says(&mut owner, 9, "Told by whom? /pass");
    let seat = Seat::opened(&mut owner, &data, &socket);
    let stands = json!([
        BARGE,
        [
            ["The GM", "opened beat 9"],
            ["Ilse Varrow", had],
            ["Garrow Teague", "elsewhere"],
            ["Maren Esk", "elsewhere"]
        ]
    ]);
    let shown = shows(&mut owner, seat, "alone", stands);
    assert_eq!(
        rules(&shown)[6..],
        [
            json!(["Beat 7", YARD, quiet]),
            json!(["Beat 8", BARGE, quiet]),
            json!(["Beat 9", BARGE, NOTHING_CHANGES])
        ]
    );
    // Ilse has had her say, so her card no longer stands out.
    assert_eq!(drawn("alone"), [[true, false, false, false]; 2]);
}

/// The states no study draws: a companion in hiding looks like one elsewhere, one who slipped
/// away like one who is there, and nothing marks Ilse when she hides herself. A companion who
/// comes back has their card where it was, and one elsewhere as the scene ends stays so.
#[test]
fn a_companion_in_hiding_is_elsewhere_and_one_who_slipped_away_is_there_and_the_cards_keep_their_order()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    const LOFT: &str = "Up in the hay loft over the miller\u{2019}s house, behind the sacks";
    let mut moment = Moment::played("3072x1728", |_, gm, _, _| {
        let parts = [
            goes(&["Ilse", "Garrow", "Maren"], YARD),
            hides(&["Garrow"], &["Ilse"]),
            narration(MILL),
        ];
        acts(gm, "open_beat", opening(1, &parts));
    });
    let seat = &moment.seat;
    let shows = |what: &str, stands: Value| {
        seat.until(what, |response| where_everyone_is(response) == stands)
    };
    // The rail in `beat`, with the statuses of the PCs in the party's order.
    let rail = |place: &str, beat: u64, [ilse, garrow, maren]: [&str; 3]| {
        json!([
            place,
            [
                ["The GM", format!("opened beat {beat}")],
                ["Ilse Varrow", ilse],
                ["Garrow Teague", garrow],
                ["Maren Esk", maren]
            ]
        ])
    };
    let (owed, had, elsewhere) = ("say owed", "has had their say", "elsewhere");
    shows("Garrow in hiding", rail(YARD, 1, [owed, elsewhere, owed]));
    in_both_themes(seat, &moment.pictures, "a-companion-in-hiding");
    let passes = || {
        seat.presses_in_composer(PASS);
        seat.activates(SEND);
        seat.until("Ilse's say had", |response| {
            response["observation"]["composer"]["form"] == "had"
        });
    };
    // Every seat but Ilse passes in `beat`, and then she does.
    let mut pass = |beat: u64, [garrow, maren]: [&str; 2]| {
        says(&mut moment.garrow, beat, json!({"pass": true}));
        says(&mut moment.maren, beat, json!({"pass": true}));
        shows("their says", rail(YARD, beat, [owed, garrow, maren]));
        passes();
    };
    pass(1, [elsewhere, had]);

    // Garrow is noticed as he goes to the loft and comes back.
    let mut gm = |beat: u64, parts: &[Value]| {
        acts(&mut moment.gm, "open_beat", opening(beat, parts));
    };
    let comes = [
        goes(&["Garrow"], LOFT),
        goes(&["Garrow"], YARD),
        narration("Garrow climbs down from the loft."),
    ];
    gm(2, &comes);
    shows("Garrow back", rail(YARD, 2, [owed; 3]));
    pass(2, [had; 2]);

    // He slips away, and Ilse does not notice: he has his say like Maren.
    gm(3, &[unnoticed(&["Ilse"], goes(&["Garrow"], LOFT))]);
    says(
        &mut moment.garrow,
        3,
        json!({"words": "It is dry up here.", "pass": true}),
    );
    let slipped = shows("Garrow's say", rail(YARD, 3, [owed, had, owed]));
    assert_eq!(rules(&slipped)[2], json!(["Beat 3", YARD, NOTHING_CHANGES]));
    in_both_themes(seat, &moment.pictures, "a-companion-who-slipped-away");
    says(&mut moment.maren, 3, json!({"pass": true}));
    shows("Maren's say", rail(YARD, 3, [owed, had, had]));
    passes();

    // Ilse hides from Maren: the window shows her what she is told, and marks her no other way.
    let hidden = [
        hides(&["Ilse"], &["Maren"]),
        told_to(
            &["Ilse"],
            narration("You are behind the wheel, and Maren has not seen you."),
        ),
    ];
    acts(&mut moment.gm, "open_beat", opening(4, &hidden));
    let hiding = shows("Ilse in hiding", rail(YARD, 4, [owed; 3]));
    assert_eq!(rules(&hiding)[3], json!(["Beat 4", YARD, null]));
    // Neither what she is told nor the composer says who has noticed her, or that anybody has.
    let stream = hiding["observation"]["stream"].as_array().unwrap();
    assert_eq!(
        stream.last().unwrap()["stands"]["frame"],
        "Not everyone here notices this"
    );
    seat.presses_in_composer(ATTEMPT);
    assert_eq!(whole_composer(seat)["sees"], "What can be seen of it");
    in_both_themes(seat, &moment.pictures, "your-own-character-in-hiding");
    for companion in [&mut moment.garrow, &mut moment.maren] {
        says(companion, 4, json!({"pass": true}));
    }
    shows("their says", rail(YARD, 4, [owed, had, had]));
    passes();

    // She goes to the loft, of which the GM tells her nothing: the rule alone says so, whole,
    // and not that nothing changed.
    acts(
        &mut moment.gm,
        "open_beat",
        opening(5, &[goes(&["Ilse"], LOFT)]),
    );
    let went = shows("Ilse in the loft", rail(LOFT, 5, [owed, owed, elsewhere]));
    assert_eq!(rules(&went)[4], json!(["Beat 5", LOFT, null]));
    in_both_themes(seat, &moment.pictures, "a-place-with-a-long-name");

    // The scene ends, and Maren is elsewhere still.
    moment.owner.types("/stop");
    let ended = seat.until("the scene's end", |response| {
        response["observation"]["state"] == "ended"
    });
    let ends = "scene ended";
    assert_eq!(
        where_everyone_is(&ended)[1],
        json!([
            ["The GM", ends],
            ["Ilse Varrow", ends],
            ["Garrow Teague", ends],
            ["Maren Esk", elsewhere]
        ])
    );
    in_both_themes(seat, &moment.pictures, "the-scene-has-ended-apart");
}

/// Two questions of Ilse's wait at once, and the GM answers the first first; then a companion
/// leaves without a word to her, and the next beat brings her nothing.
#[test]
fn each_answer_is_shown_with_its_own_question_and_a_beat_in_which_a_companion_left_is_not_quiet() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::played("3072x1728", |owner, gm, _, _| {
        let parts = [goes(&["Ilse", "Garrow", "Maren"], YARD), narration(MILL)];
        acts(gm, "open_beat", opening(1, &parts));
        owner.sees("Needs your response: Your say in beat 1");
        for (number, question) in ["Is it late?", "Is the mule lame?"].iter().enumerate() {
            owner.types(&format!("/ask {question}"));
            owner.sees(&format!("You have asked {} of", number + 1));
        }
        for (number, words) in [(1, "Past nine."), (2, "Only tired.")] {
            let answer = json!({"question": number, "kind": "can_tell", "words": words});
            acts(gm, "answer_question", answer);
        }
    });
    let seat = &moment.seat;
    let shown = seat.until("both answers", |response| {
        let stream = response["observation"]["stream"].as_array().unwrap().iter();
        stream.filter(|item| item["kind"] == "answer").count() == 2
    });
    let stream = shown["observation"]["stream"].as_array().unwrap().iter();
    let answers = stream.filter(|item| item["kind"] == "answer");
    let answers: Vec<Value> = answers
        .map(|item| {
            json!([
                item["text"],
                item["stands"]["joins"],
                item["stands"]["asked"]
            ])
        })
        .collect();
    assert_eq!(
        answers,
        [
            json!(["Past nine.", false, "\u{201c}Is it late?\u{201d}"]),
            json!(["Only tired.", false, "\u{201c}Is the mule lame?\u{201d}"]),
        ]
    );
    in_both_themes(seat, &moment.pictures, "two-questions-answered-in-order");

    let mut beat = |number: u64, parts: &[Value]| {
        says(&mut moment.garrow, number - 1, json!({"pass": true}));
        says(&mut moment.maren, number - 1, json!({"pass": true}));
        let had = |response: &Value| {
            let rail = response["observation"]["rail"].as_array().unwrap().iter();
            let mut maren = rail.filter(|card| card["name"] == "Maren Esk");
            maren.next().unwrap()["status"] == "has had their say"
        };
        seat.until("Maren's say", had);
        seat.presses_in_composer(PASS);
        seat.activates(SEND);
        seat.until("Ilse's say had", |response| {
            response["observation"]["composer"]["form"] == "had"
        });
        acts(&mut moment.gm, "open_beat", opening(number, parts));
        let opened = seat.until("the next beat", |response| {
            response["observation"]["beat"] == number
        });
        rules(&opened).last().unwrap().clone()
    };
    let leaves = [goes(&["Garrow"], "On the road")];
    assert_eq!(beat(2, &leaves), json!(["Beat 2", YARD, null]));
    assert_eq!(beat(3, &[]), json!(["Beat 3", YARD, NOTHING_CHANGES]));
}

/// Take the window's picture as `name` in the dark theme and in the light, and leave it
/// dark: the light's response. Where the panel is folded and shut it is opened to change
/// the theme, and shut again with Escape.
fn in_both_themes(seat: &Seat, pictures: &Path, name: &str) -> Value {
    std::fs::create_dir_all(pictures).unwrap();
    let shut = |response: &Value| {
        let sitting = &response["table"]["sitting"];
        sitting["folded"] == true && sitting["open"] == false
    };
    let dark = seat.settled();
    assert_eq!(look_of(&dark).0, "dark");
    let [width, height] = [0, 1].map(|side| dark["table"]["viewport"][side].as_f64().unwrap());
    seat.captures(&pictures.join(format!("{name}-dark-{width}x{height}.png")));
    let mut light = seat.looks("theme-light");
    if shut(&dark) {
        light = seat.keys("Escape");
    }
    assert_eq!(look_of(&light).0, "light");
    seat.captures(&pictures.join(format!("{name}-light-{width}x{height}.png")));
    seat.looks("theme-dark");
    if shut(&dark) {
        seat.keys("Escape");
    }
    light
}

/// `waits` has been answered, within the time the window's tests allow: what it answered.
fn answered(waits: std::thread::JoinHandle<(Agent, String)>, seat: &str) -> String {
    let started = Instant::now();
    while !waits.is_finished() {
        assert!(started.elapsed() < PATIENCE, "{seat}'s wait was never told");
        std::thread::sleep(Duration::from_millis(50));
    }
    waits.join().unwrap().1
}

#[test]
fn the_owner_ends_the_scene_from_the_sitting_panel_once_it_has_asked_again_and_the_window_stays_open_to_read()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Moment {
        mut owner,
        seat,
        gm,
        maren,
        pictures,
        garrow: _garrow,
        _folder,
        ..
    } = Moment::rebuilt("3072x1728");
    // The GM and Maren have nothing to do in beat 4 until Garrow and Ilse have had their
    // say: they wait for the table.
    let gm_waits = support::free::waits(gm);
    let maren_waits = support::free::waits(maren);
    support::free::until_sessions_wait(&mut owner, 2);
    let open = seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });

    // At the studies' size and the first step the panel stands where the studies draw it:
    // from 2290 of 3072, 718 wide, 136 from the top, beside a column 1380 wide from 846.
    let sitting = &open["table"]["sitting"];
    assert_eq!(sitting["folded"], false, "{sitting:#}");
    let panel = rect(&sitting["panel"]["at"]);
    for (what, found, study) in [("left", panel[0], 2290.0), ("top", panel[1], 136.0)] {
        assert!((found - study).abs() < 2.0, "The panel's {what}: {panel:?}");
    }
    assert!(
        (panel[2] / 3072.0 - 718.0 / 3072.0).abs() < 0.001,
        "The panel's share of the window: {panel:?}"
    );
    let stream = &open["table"]["stream"];
    assert!((stream["left"].as_f64().unwrap() - 846.0).abs() < 1.0);
    assert!((stream["width"].as_f64().unwrap() / 3072.0 - 1380.0 / 3072.0).abs() < 0.001);
    // The panel holds the text size and the theme, and the rail none of them: it holds the
    // scene, the beat and the seats.
    assert_eq!(acts_of(&open), ["end-scene"]);
    let rail = rect(&open["table"]["rail"]);
    for control in open["table"]["controls"].as_array().unwrap() {
        let at = rect(&control["at"]);
        assert!(inside(at, panel), "{control:#} stands in the panel");
        assert!(!inside(at, rail), "{control:#} stands in the rail");
    }
    assert_eq!(
        panel_texts(&open),
        [
            "This sitting",
            "only you see this",
            "End the scene",
            "Ends it for the whole party. Nothing more can happen in this scene.",
            "Text",
            "A\u{2212}",
            "A+",
            "Light",
            "Dark",
        ]
    );
    assert_eq!(sitting["panel"]["whole"], true);
    in_both_themes(&seat, &pictures, "the-sitting-panel");

    // The first press ends nothing: the panel asks once more in its place, and "Go on
    // playing" stands out.
    let asked = seat.presses("end-scene");
    assert_eq!(asked["observation"]["state"], "playing");
    assert_eq!(asked["table"]["sitting"]["asked"], true);
    assert_eq!(acts_of(&asked), ["go-on-playing", "end-it-for-everyone"]);
    let texts = panel_texts(&asked);
    assert!(
        texts.starts_with(&[
            "This sitting".to_owned(),
            "only you see this".to_owned(),
            "End the scene?".to_owned(),
            "Nothing more can happen in this scene once it ends. Your journal stays.".to_owned(),
            "Go on playing".to_owned(),
            "End it for everyone".to_owned(),
        ]),
        "{texts:?}"
    );
    in_both_themes(&seat, &pictures, "ending-asked-again");
    let quiet = owner.seats();
    assert!(!quiet.contains("The scene has ended."), "{quiet}");
    assert!(
        !gm_waits.is_finished() && !maren_waits.is_finished(),
        "Nothing reached a waiting seat"
    );
    // "Go on playing" goes back, and so does Escape.
    let back = seat.presses("go-on-playing");
    assert_eq!(acts_of(&back), ["end-scene"]);
    seat.presses("end-scene");
    let escaped = seat.keys("Escape");
    assert_eq!(acts_of(&escaped), ["end-scene"]);
    assert_eq!(escaped["observation"]["state"], "playing");

    // The second press ends the scene for the party: the table records the end, and every
    // waiting seat is told, as with the console's stop.
    let before = entries(&seat.settled()["observation"]);
    seat.presses("end-scene");
    seat.presses("end-it-for-everyone");
    let ended = seat.until("the scene's end", |response| {
        response["observation"]["state"] == "ended"
    });
    for (who, waits) in [("The GM", gm_waits), ("Maren", maren_waits)] {
        let told = answered(waits, who);
        assert!(told.contains(support::free::ENDED), "{who}: {told}");
    }
    let recorded = owner.seats();
    assert!(
        recorded.contains("\n  The scene has ended.\n"),
        "The table records the end:\n{recorded}"
    );

    // The window stays open: it says the scene has ended, the conversation stays as it was
    // and can be read back, and the panel offers to close the window.
    let report = &ended["observation"];
    assert_eq!(
        report["notice"],
        json!({"title": "The scene has ended", "body": "You can still read it, and keep notes from it."})
    );
    assert!(
        entries(report).starts_with(&before),
        "{:#?}",
        entries(report)
    );
    // The rail says so of every seat, and of nobody what they still owed or had said.
    let rail = report["rail"].as_array().unwrap();
    assert_eq!(rail.len(), 4);
    for card in rail {
        assert_eq!(card["status"], "scene ended", "{card:#}");
    }
    assert_eq!(acts_of(&ended), ["close-window"]);
    assert!(
        panel_texts(&ended).starts_with(&[
            "This sitting".to_owned(),
            "only you see this".to_owned(),
            "Close the window".to_owned(),
            "Everyone has been told that the scene is over. Your journal is kept.".to_owned(),
        ]),
        "{:?}",
        panel_texts(&ended)
    );
    in_both_themes(&seat, &pictures, "the-scene-has-ended");
    let read_back = seat.scrolls(12.0);
    assert!(
        place(&read_back).0 < place(&ended).0,
        "The ended conversation scrolls back"
    );

    // Closed from the panel, the window ends well and gives the seat back to the console.
    let revision = seat.settled()["revision"].clone();
    let closed = seat.ask(&json!({"op": "activate", "revision": revision,
                                  "choice": "close-window"}));
    assert_eq!(closed["status"], "exited", "{closed:#}");
    assert_eq!(closed["ok"], true, "{closed:#}");
    owner.sees("The window no longer plays Ilse Varrow: you play Ilse Varrow here again.");
    owner.leaves();
}

#[test]
fn folded_the_sitting_panel_is_one_button_in_the_rail_and_opens_over_the_conversation_moving_nothing_until_escape()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let moment = Moment::rebuilt("3072x1728");
    let seat = &moment.seat;
    seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    seat.looks("text-larger");
    let whole = seat.looks("text-larger");
    assert_eq!(look_of(&whole).1, 1.25);
    assert_eq!(whole["table"]["sitting"]["folded"], false);
    // At 1.375 the panels fold. The press stood in the panel, which stays open over the
    // conversation; Escape shuts it.
    let pressed = seat.looks("text-larger");
    assert_eq!(look_of(&pressed).1, 1.375);
    assert_eq!(pressed["table"]["sitting"]["folded"], true);
    assert_eq!(pressed["table"]["sitting"]["open"], true);
    let shut = seat.keys("Escape");
    let sitting = &shut["table"]["sitting"];
    assert_eq!(sitting["open"], false);
    assert_eq!(sitting["panel"], Value::Null, "{sitting:#}");
    assert_eq!(shut["table"]["controls"], json!([]));
    // Folded, the panel is one button in the rail.
    assert_eq!(acts_of(&shut), ["sitting"]);
    let button = &sitting["acts"][0];
    assert_eq!(button["whole"], true);
    assert!(inside(rect(&button["at"]), rect(&shut["table"]["rail"])));
    in_both_themes(seat, &moment.pictures, "the-panels-folded");

    // Opened, it stands over the conversation and moves nothing.
    let opened = seat.presses("sitting");
    let sitting = &opened["table"]["sitting"];
    assert_eq!(sitting["open"], true);
    let panel = rect(&sitting["panel"]["at"]);
    let stream = &opened["table"]["stream"];
    assert!(
        panel[0] < stream["left"].as_f64().unwrap() + stream["width"].as_f64().unwrap(),
        "The open panel stands over the conversation: {panel:?}, {stream:#}"
    );
    assert_eq!(sitting["panel"]["whole"], true);
    assert_controls_whole(&opened);
    assert_eq!(acts_of(&opened), ["sitting", "end-scene"]);
    for what in ["stream", "view", "top", "in_view", "rail", "composer"] {
        assert_eq!(
            opened["table"][what], shut["table"][what],
            "Opening the panel moved the {what}"
        );
    }
    in_both_themes(seat, &moment.pictures, "the-panels-folded-open");
    // Escape shuts it, and nothing moved.
    let shut_again = seat.keys("Escape");
    assert_eq!(shut_again["table"], shut["table"]);
}

#[test]
fn a_window_left_open_when_the_seat_is_no_longer_the_owners_to_play_says_so() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1280x720");
    let open = moment.seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    let revision = open["revision"].clone();

    // A new entry arrives, which does not move the window's revision.
    says(
        &mut moment.garrow,
        4,
        json!({"words": "Then I keep the yard while you talk.", "pass": true}),
    );
    let said = moment.seat.until("Garrow's words", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Garrow Teague (rounded square): words")
    });
    assert_eq!(
        said["revision"], revision,
        "An entry arriving keeps the revision"
    );

    moment.owner.types("/hand-over ilse");
    moment.owner.sees("Ilse Varrow");
    let gone = moment
        .seat
        .until("that the seat is no longer its", |response| {
            response["observation"]["state"] == "not yours"
        });
    let report = &gone["observation"];
    assert_eq!(
        report["notice"]["title"],
        "Ilse Varrow's seat was handed over: this window no longer plays it."
    );
    assert_eq!(
        report["asked"],
        Value::Null,
        "Nothing is asked of a seat it does not play"
    );
    assert_eq!(
        report["waiting"],
        json!([]),
        "What the table waits for is no longer heard"
    );
    assert_eq!(
        report["rail"][1],
        json!({"name": "Ilse Varrow", "shape": "circle", "you": false,
               "status": "no longer played here"})
    );
    assert_ne!(
        gone["revision"], revision,
        "The window's revision moves when its hold ends"
    );
    moment
        .seat
        .captures(&moment.picture("no-longer-yours-1280x720.png"));
    let light = moment.seat.looks("theme-light");
    assert_eq!(look_of(&light), ("light".to_owned(), 1.0));
    assert_eq!(light["observation"]["notice"], report["notice"]);
    moment
        .seat
        .captures(&moment.picture("no-longer-yours-light-1280x720.png"));
    let _ = (&mut moment.gm, &mut moment.maren);
}

/// The composer's part of the window's picture at `path`, which the layout in `response`
/// places.
fn composer_picture(response: &Value, path: &Path) -> RgbImage {
    let picture = image::open(path).expect("The window's picture").to_rgb8();
    let layout = &response["table"];
    let scale = f64::from(picture.width()) / layout["viewport"][0].as_f64().unwrap();
    let rect = &layout["composer"];
    let at = |key: &str| (rect[key].as_f64().unwrap() * scale).round() as u32;
    image::imageops::crop_imm(&picture, at("left"), at("top"), at("width"), at("height")).to_image()
}

/// The colour the composer's card is filled with, in the window's picture at `path`: the
/// middle of the card's top padding, where nothing is written.
fn card_colour(response: &Value, path: &Path) -> [u8; 3] {
    let composer = composer_picture(response, path);
    composer.get_pixel(composer.width() / 2, 12).0
}

/// `colour` as the picture holds it.
fn rgb(colour: Color) -> [u8; 3] {
    let [red, green, blue, _] = colour.to_srgba().to_u8_array();
    [red, green, blue]
}

/// What `agent`'s seat is told of the scene.
fn context(agent: &mut Agent) -> String {
    acts(agent, "get_context", json!({}))
}

/// The words of every entry in the window's stream, as the report gives them.
fn stream_text(report: &Value) -> String {
    report["stream"].to_string()
}

#[test]
fn a_say_typed_in_the_composer_reaches_the_other_seats_as_it_was_typed_once_an_attempt_or_a_pass_is_chosen()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::opening("1280x720");
    let seat = &moment.seat;
    seat.until("the say's form", |response| {
        response["observation"]["composer"]["form"] == "say"
    });
    let composer = seat.composer();
    assert_eq!(composer["title"], "Your say");
    assert_eq!(composer["plays"], "Ilse Varrow");
    assert_eq!(composer["beat"], 1);
    assert_eq!(composer["for"], "aloud");
    assert_eq!(
        composer["hears"], "heard by Garrow Teague, Maren Esk and the GM",
        "The form shows who will hear the words"
    );
    assert_eq!(composer["focus"], WORDS, "The words have focus");
    assert_eq!(composer["ready"], false);
    assert_eq!(composer["status"], "Choose an attempt or a pass.");

    // Enter makes a new line and sends nothing.
    let words = "Who keeps a lamp lit\nat this hour?";
    let typed = seat.types(WORDS, words);
    let report = &typed["observation"];
    assert_eq!(
        report["composer"]["words"], words,
        "What was typed, Enter as a new line"
    );
    assert_eq!(report["composer"]["form"], "say", "Enter sent nothing");
    assert!(
        !entries(report)
            .iter()
            .any(|entry| entry.starts_with("Ilse Varrow")),
        "Nothing Ilse says is in the stream"
    );

    // The say cannot be sent before an attempt or a pass is chosen.
    let pressed = seat.activates(SEND);
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    let composer = seat.composer();
    assert_eq!(composer["form"], "say", "Nothing was sent");
    assert_eq!(composer["words"], words);
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        !holds(&context(&mut moment.gm), "keeps a lamp lit"),
        "The table heard nothing of the say"
    );

    // In a whisper to Garrow, with an attempt.
    let composer = seat.presses_in_composer(WHISPER)["observation"]["composer"].clone();
    assert_eq!(composer["for"], "whisper");
    assert_eq!(
        composer["companions"],
        json!(["Garrow Teague", "Maren Esk"])
    );
    assert_eq!(composer["hears"], "Choose whom you whisper to.");
    let composer =
        seat.presses_in_composer("composer:to:Garrow Teague")["observation"]["composer"].clone();
    assert_eq!(composer["to"], "Garrow Teague");
    assert_eq!(composer["hears"], "heard by Garrow Teague and the GM alone");
    let composer = seat.presses_in_composer(ATTEMPT)["observation"]["composer"].clone();
    assert_eq!(composer["choice"], "attempt");
    assert_eq!(composer["focus"], ATTEMPT_WORDS, "The attempt takes focus");
    assert_eq!(composer["status"], "Say what Ilse attempts.");
    assert_eq!(composer["ready"], false);
    let ready = seat.types(ATTEMPT_WORDS, "Lifts the lamp");
    assert_eq!(ready["observation"]["composer"]["ready"], true);
    // Enter, with the say ready to send, makes a new line and sends nothing.
    let composed = seat.types(ATTEMPT_WORDS, "\nto see who answers.");
    let attempt = "Lifts the lamp\nto see who answers.";
    let composer = &composed["observation"]["composer"];
    assert_eq!(composer["form"], "say", "Enter sent nothing");
    assert_eq!(composer["attempt"], attempt);
    assert_eq!(composer["words"], words);
    assert_eq!(composer["sees"], "What Garrow and Maren see you do");
    assert_eq!(composer["ready"], true);
    seat.captures(&moment.picture("a-say-composed-1280x720.png"));

    // Sent with the send control, the table takes it as typed.
    seat.activates(SEND);
    let had = seat.until("the say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    let composer = &had["observation"]["composer"];
    assert_eq!(composer["title"], "You have had your say");
    assert_eq!(
        composer["line"],
        "One say each beat: your next is in beat 2."
    );
    assert_eq!(
        composer["waits"],
        json!(["Waiting for the others."]),
        "The composer says what the table waits for"
    );
    assert_eq!(
        entries(&had["observation"])[2..],
        [
            "Ilse Varrow (circle): whisper, private",
            "Ilse Varrow (circle): attempt"
        ]
    );
    seat.captures(&moment.picture("the-say-had-1280x720.png"));
    let garrow = context(&mut moment.garrow);
    assert!(
        garrow.contains(&format!("Ilse Varrow whispers to you: \"{words}\"")),
        "Garrow hears the words as typed:\n{garrow}"
    );
    assert!(
        garrow.contains(&format!("Ilse Varrow attempts: {attempt}")),
        "{garrow}"
    );
    let maren = context(&mut moment.maren);
    assert!(
        !holds(&maren, "keeps a lamp lit"),
        "Maren does not hear words whispered to Garrow:\n{maren}"
    );
    assert!(
        maren.contains("Ilse Varrow whispers to Garrow Teague. You cannot make out the words."),
        "Maren sees that they whisper:\n{maren}"
    );
    assert!(
        maren.contains(&format!("Ilse Varrow attempts: {attempt}")),
        "Everyone sees the attempt:\n{maren}"
    );
    let gm = context(&mut moment.gm);
    assert!(
        holds(&gm, "keeps a lamp lit") && gm.contains(&format!("Ilse Varrow attempts: {attempt}")),
        "The GM hears the words and sees the attempt:\n{gm}"
    );
    let _ = &mut moment.owner;
}

/// The window's pictures in both themes at its size, `size`, which end with the dark one.
fn pictured_in_both_themes(seat: &Seat, folder: &Path, name: &str, size: &str) {
    std::fs::create_dir_all(folder).unwrap();
    for theme in ["light", "dark"] {
        let folded = seat.settled()["table"]["sitting"]["folded"] == true;
        seat.looks(&format!("theme-{theme}"));
        if folded {
            seat.keys("Escape");
        }
        seat.captures(&folder.join(format!("{name}-{theme}-{size}.png")));
    }
}

/// The window's composer, whole, once it has settled.
fn whole_composer(seat: &Seat) -> Value {
    let settled = seat.settled();
    assert_eq!(settled["table"]["composer"]["whole"], true, "{settled:#}");
    settled["observation"]["composer"].clone()
}

/// How tall the composer is drawn.
fn composer_height(seat: &Seat) -> f64 {
    let settled = seat.settled();
    settled["table"]["composer"]["height"].as_f64().unwrap()
}

/// Ilse's say through each change of who is there, at `size`: with both companions, with one,
/// with the other in her place, with nobody, and with one who comes. The window is closed
/// while they go, since the GM moves nobody while a say is owed, and open as one comes.
fn a_say_for_those_who_are_there(size: &str) {
    const LOFT: &str = "In the loft";
    let words = "Who are you waiting for, ferryman?";
    let seen = "Walk up to the ferryman, hands open.";
    let told = "Get close enough to pull that coil from under his oilskin.";
    let mut moment = Moment::opening(size);
    let folder = pictures(&moment.data);
    let composes = |seat: &Seat, beat: u64| {
        seat.until("the say's form", |response| {
            let composer = &response["observation"]["composer"];
            composer["form"] == "say" && composer["beat"] == beat
        });
        whole_composer(seat)
    };
    let pictures = |seat: &Seat, name: &str| pictured_in_both_themes(seat, &folder, name, size);

    // Both companions are there.
    let composer = composes(&moment.seat, 1);
    assert_eq!(
        composer["hears"],
        "heard by Garrow Teague, Maren Esk and the GM"
    );
    moment.seat.presses_in_composer(ATTEMPT);
    let composer = whole_composer(&moment.seat);
    assert_eq!(composer["sees"], "What Garrow and Maren see you do");
    assert_eq!(composer["told"], "Only the GM is told");
    pictures(&moment.seat, "together-nothing-written");
    // What the GM alone is told is an attempt of its own.
    moment.seat.presses_in_composer(HIDDEN_WORDS);
    let one_line = composer_height(&moment.seat);
    moment
        .seat
        .types(HIDDEN_WORDS, "Watches the ferryman's hands.");
    let composer = whole_composer(&moment.seat);
    assert_eq!(composer["attempt"], "");
    assert_eq!(composer["ready"], true, "{composer:#}");
    assert!((composer_height(&moment.seat) - one_line).abs() < 1.0);
    pictures(&moment.seat, "a-hidden-part-alone");
    // Its field grows to the lines its text takes.
    moment.seat.presses_in_composer(HIDDEN_WORDS);
    moment.seat.keys("End");
    moment.seat.types(
        HIDDEN_WORDS,
        " Keeps one of her own on the silver, and turns her back to the light.",
    );
    assert!(composer_height(&moment.seat) > one_line + 10.0);
    moment.seat.presses_in_composer(SEND);
    moment.seat.until("the say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    let garrow = context(&mut moment.garrow);
    assert!(
        !holds(&garrow, "attempts") && !holds(&garrow, "ferryman"),
        "{garrow}"
    );
    says(&mut moment.garrow, 1, json!({"pass": true}));
    says(&mut moment.maren, 1, json!({"pass": true}));
    let gm = context(&mut moment.gm);
    assert!(holds(&gm, "Watches the ferryman's hands"), "{gm}");
    let resolved = told_to(&["Ilse"], narration("They are empty."));
    acts(
        &mut moment.gm,
        "narrate_outcome",
        outcome(1, "Ilse Varrow", &[resolved]),
    );

    // Garrow goes: Maren alone is there, as the board has it.
    let rain = "The rain comes harder.";
    let parts = [
        goes(&["Garrow"], LOFT),
        told_in(YARD, narration(rain)),
        told_in(LOFT, narration("Dust, and old rope.")),
    ];
    acts(&mut moment.gm, "open_beat", opening(2, &parts));
    let composer = composes(&moment.seat, 2);
    assert_eq!(composer["hears"], "heard by Maren Esk and the GM");
    assert_eq!(composer["companions"], json!(["Maren Esk"]));
    moment.seat.presses_in_composer(WORDS);
    moment.seat.types(WORDS, words);
    moment.seat.presses_in_composer(ATTEMPT);
    moment.seat.types(ATTEMPT_WORDS, seen);
    moment.seat.presses_in_composer(HIDDEN_WORDS);
    moment.seat.types(HIDDEN_WORDS, told);
    let composer = whole_composer(&moment.seat);
    assert_eq!(composer["sees"], "What Maren sees you do");
    pictures(&moment.seat, "apart");
    moment.seat.presses_in_composer(ASK);
    pictures(&moment.seat, "asking-the-gm");
    moment.seat.presses_in_composer(BACK);
    moment.seat.presses_in_composer(PASS);
    pictures(&moment.seat, "a-pass");
    moment.seat.presses_in_composer(ATTEMPT);
    moment.seat.presses_in_composer(WHISPER);
    pictures(&moment.seat, "a-whisper-for-nobody-yet");
    moment.seat.presses_in_composer("composer:to:Maren Esk");
    let composer = whole_composer(&moment.seat);
    assert_eq!(composer["hears"], "heard by Maren Esk and the GM alone");
    assert_eq!(composer["ready"], true, "{composer:#}");
    pictures(&moment.seat, "a-whisper");

    let Moment {
        mut owner,
        data,
        socket,
        mut gm,
        mut garrow,
        mut maren,
        seat,
        _folder,
        ..
    } = moment;
    // While the window is closed, Maren goes and Garrow comes back: the whisper is nobody's,
    // and what was for the companions to see is for him now.
    seat.closes(&mut owner);
    owner_says(&mut owner, 2, "/pass");
    says(&mut garrow, 2, json!({"pass": true}));
    says(&mut maren, 2, json!({"pass": true}));
    let parts = [
        goes(&["Garrow"], YARD),
        goes(&["Maren"], LOFT),
        told_in(YARD, narration(rain)),
    ];
    acts(&mut gm, "open_beat", opening(3, &parts));
    let seat = Seat::opened(&mut owner, &data, &socket);
    let held = |seat: &Seat, beat: u64, companions: Value| {
        let composer = composes(seat, beat);
        assert_eq!(composer["for"], "whisper", "It stays a whisper");
        assert_eq!(composer["lost"], "Maren Esk");
        assert_eq!(composer["to"], Value::Null);
        assert_eq!(composer["companions"], companions);
        assert_eq!(composer["words"], words);
        assert_eq!(composer["ready"], false);
        assert_eq!(
            composer["status"],
            "Maren Esk is no longer with you. Choose again who hears your words."
        );
        seat.presses_in_composer(SEND);
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(whole_composer(seat), composer, "Nothing is sent");
        composer
    };
    let composer = held(&seat, 3, json!(["Garrow Teague"]));
    assert_eq!(composer["sees"], "What Garrow sees you do");
    assert_eq!([&composer["attempt"], &composer["hidden"]], [seen, told]);
    pictures(&seat, "a-whisper-that-lost-its-companion");

    // He goes too: nobody is there, and the attempt has one field, which holds all of it.
    seat.closes(&mut owner);
    owner_says(&mut owner, 3, "/pass");
    says(&mut garrow, 3, json!({"pass": true}));
    says(&mut maren, 3, json!({"pass": true}));
    let parts = [goes(&["Garrow"], LOFT), told_in(YARD, narration(rain))];
    acts(&mut gm, "open_beat", opening(4, &parts));
    let seat = Seat::opened(&mut owner, &data, &socket);
    let whole = format!("{seen}\n{told}");
    let composer = held(&seat, 4, json!([]));
    assert_eq!(composer["attempt"], Value::Null);
    assert_eq!(composer["sees"], Value::Null);
    assert_eq!(composer["hidden"], whole);
    assert_eq!(composer["hears"], "Nobody is with you to whisper to.");
    pictures(&seat, "a-whisper-that-lost-its-companion-alone");
    seat.presses_in_composer(ALOUD);
    let composer = whole_composer(&seat);
    assert_eq!(composer["hears"], "heard by the GM");
    assert_eq!(composer["ready"], true, "The owner chose");
    pictures(&seat, "alone");

    // She writes on with nobody there, and Garrow, who slipped in unseen, speaks.
    seat.closes(&mut owner);
    owner_says(&mut owner, 4, "/pass");
    says(&mut garrow, 4, json!({"pass": true}));
    says(&mut maren, 4, json!({"pass": true}));
    let parts = [unnoticed(&["Ilse"], goes(&["Garrow"], YARD))];
    acts(&mut gm, "open_beat", opening(5, &parts));
    let seat = Seat::opened(&mut owner, &data, &socket);
    assert_eq!(composes(&seat, 5)["hears"], "heard by the GM");
    seat.presses_in_composer(HIDDEN_WORDS);
    for key in ["ArrowDown", "ArrowDown", "ArrowDown", "End"] {
        seat.keys(key);
    }
    seat.types(HIDDEN_WORDS, " Runs");
    says(
        &mut garrow,
        5,
        json!({"words": "It is only me.", "pass": true}),
    );
    seat.until("Garrow there", |response| {
        response["observation"]["composer"]["companions"] == json!(["Garrow Teague"])
    });
    seat.types(HIDDEN_WORDS, " for it.");
    let composer = whole_composer(&seat);
    let whole = format!("{whole} Runs for it.");
    assert_eq!(composer["sees"], "What Garrow sees you do");
    assert_eq!(
        composer["attempt"], "",
        "Nothing for the GM alone is visible"
    );
    assert_eq!(composer["hidden"], whole);
    assert_eq!(composer["hears"], "heard by Garrow Teague and the GM");
    pictures(&seat, "somebody-came");
    seat.presses_in_composer(SEND);
    seat.until("the say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    pictures(&seat, "the-say-had");
    let heard = context(&mut garrow);
    assert!(holds(&heard, words), "Aloud, he hears them:\n{heard}");
    for part in ["hands open", "that coil", "Runs for it"] {
        assert!(!holds(&heard, part), "Garrow is told {part:?}:\n{heard}");
        assert!(holds(&context(&mut gm), part), "The GM is told {part:?}");
    }
    assert!(!holds(&context(&mut maren), words), "She is elsewhere");
}

#[test]
fn the_composer_is_written_for_those_who_are_there_as_they_come_and_go_at_the_studies_size() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    a_say_for_those_who_are_there("3072x1728");
}

#[test]
fn the_composer_is_written_for_those_who_are_there_as_they_come_and_go_in_the_smallest_window() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    a_say_for_those_who_are_there("1280x720");
}

#[test]
fn a_draft_is_the_windows_alone_and_unchanged_by_arriving_entries_or_closing_the_window() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1280x720");
    moment.seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    let draft = "Who else hears the wheel at night";
    moment.seat.types(WORDS, draft);
    moment.seat.presses_in_composer(WHISPER);
    moment.seat.presses_in_composer("composer:to:Maren Esk");
    moment.seat.presses_in_composer(ATTEMPT);
    moment.seat.types(ATTEMPT_WORDS, "Climbs to the loft.");
    moment.seat.presses_in_composer(HIDDEN_WORDS);
    let drafted = moment.seat.types(HIDDEN_WORDS, "Looks for a way out.");
    let composer = drafted["observation"]["composer"].clone();
    assert_eq!(composer["words"], draft);
    assert_eq!(composer["to"], "Maren Esk");
    assert_eq!(composer["attempt"], "Climbs to the loft.");
    assert_eq!(composer["hidden"], "Looks for a way out.");
    let pictured = moment.picture("a-draft-1280x720.png");
    moment.seat.captures(&pictured);
    let drafted_picture = composer_picture(&drafted, &pictured);

    // The draft is kept with its seat, in the table's private data folder, which only the
    // owner can read.
    let drafts = moment.data.join("campaign-unfolded/free-play.drafts");
    let mode = std::fs::metadata(&drafts)
        .expect("The draft is kept")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600, "Only the owner reads the drafts");
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&drafts).unwrap()).unwrap();
    assert_eq!(kept["Ilse Varrow"]["say"]["words"], draft);
    // No seat's view holds it, nor the window's own stream.
    std::thread::sleep(Duration::from_millis(500));
    for (seat, context) in [
        ("The GM", context(&mut moment.gm)),
        ("Garrow", context(&mut moment.garrow)),
        ("Maren", context(&mut moment.maren)),
        ("The window's stream", stream_text(&drafted["observation"])),
    ] {
        assert!(
            !holds(&context, draft),
            "{seat} holds the draft:\n{context}"
        );
    }

    // Entries arrive: Garrow speaks and passes. The draft stays as it was, and so does the
    // composer's picture.
    says(
        &mut moment.garrow,
        4,
        json!({"words": "Then I take the yard.", "pass": true}),
    );
    let arrived = moment.seat.until("Garrow's words", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Garrow Teague (rounded square): words")
    });
    assert_eq!(
        arrived["observation"]["composer"], composer,
        "Arriving entries leave the draft as it was"
    );
    let arrived_path = moment.picture("a-draft-after-entries-arrive-1280x720.png");
    moment.seat.captures(&arrived_path);
    assert!(
        composer_picture(&arrived, &arrived_path) == drafted_picture,
        "Arriving entries leave the composer's picture as it was"
    );

    // The owner switches the theme, then the text size: the composer is drawn again, in the
    // light theme and then larger, and the draft stays as it was.
    let unchanged = |response: &Value, switch: &str| {
        let mut now = response["observation"]["composer"].clone();
        now["focus"] = composer["focus"].clone();
        assert_eq!(now, composer, "{switch} leaves the draft as it was");
    };
    assert_eq!(
        card_colour(&arrived, &arrived_path),
        rgb(Theme::Dark.palette().card),
        "The composer stands on the dark theme's card"
    );
    let light = moment.seat.looks("theme-light");
    unchanged(&light, "A switch of theme");
    let light_path = moment.picture("a-draft-light-1280x720.png");
    moment.seat.captures(&light_path);
    assert_eq!(
        card_colour(&light, &light_path),
        rgb(Theme::Light.palette().card),
        "The composer is drawn again in the light theme"
    );
    assert_eq!(
        light["table"]["composer"], arrived["table"]["composer"],
        "Both themes have one layout"
    );
    let switched = moment.seat.looks("text-larger");
    assert_eq!(look_of(&switched), ("light".to_owned(), 1.125));
    unchanged(&switched, "A switch of text size");
    let height = |response: &Value| response["table"]["composer"]["height"].as_f64().unwrap();
    assert!(
        height(&switched) > height(&arrived),
        "The composer is drawn at the larger text size"
    );
    assert_eq!(
        switched["table"]["composer"]["whole"], true,
        "The composer is whole"
    );
    let switched_path = moment.picture("a-draft-light-larger-text-1280x720.png");
    moment.seat.captures(&switched_path);
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&drafts).unwrap()).unwrap();
    assert_eq!(kept["Ilse Varrow"]["say"]["words"], draft);

    // Closed and opened again, the window offers the same draft.
    let Moment {
        mut owner,
        data,
        socket,
        mut gm,
        seat,
        ..
    } = moment;
    seat.closes(&mut owner);
    let seat = Seat::opened(&mut owner, &data, &socket);
    let reopened = seat.until("the say's form", |response| {
        response["observation"]["composer"]["form"] == "say"
    });
    let mut restored = reopened["observation"]["composer"].clone();
    assert_eq!(
        restored["focus"], WORDS,
        "A window opened has focus on the words"
    );
    restored["focus"] = composer["focus"].clone();
    assert_eq!(
        restored, composer,
        "Reopened, the window offers the draft as it was"
    );
    seat.captures(&pictures(&data).join("a-draft-reopened-1280x720.png"));

    // The control: sent, the words reach the GM's view and the window's stream, where the
    // same search finds them.
    seat.activates(SEND);
    let had = seat.until("the say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    assert!(
        holds(&context(&mut gm), draft),
        "Sent, the GM hears the draft"
    );
    assert!(
        holds(&stream_text(&had["observation"]), draft),
        "Sent, the window's stream shows the words"
    );
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&drafts).unwrap()).unwrap();
    assert_eq!(kept, json!({}), "A say sent is no longer a draft");
}

#[test]
fn a_seat_is_played_in_one_place_and_a_draft_is_offered_only_as_its_own_pc() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Moment {
        mut owner,
        data,
        socket,
        mut gm,
        garrow,
        maren: _maren,
        seat,
        pictures,
        _folder,
        ..
    } = Moment::opening("1280x720");
    seat.until("the say's form", |response| {
        response["observation"]["composer"]["form"] == "say"
    });
    let draft = "Hold the lamp higher";
    seat.types(WORDS, draft);
    let composer = seat.presses_in_composer(PASS)["observation"]["composer"].clone();
    assert_eq!(composer["ready"], true);

    // The owner hands the seat over: the window says so, and its say is not sent.
    owner.types("/hand-over ilse");
    owner.sees("Ilse Varrow's seat is handed over");
    let gone = seat.until("that the seat is no longer its", |response| {
        response["observation"]["state"] == "not yours"
    });
    assert_eq!(
        gone["observation"]["notice"]["title"],
        "Ilse Varrow's seat was handed over: this window no longer plays it."
    );
    assert_eq!(
        gone["observation"]["composer"],
        Value::Null,
        "No say is composed"
    );
    let refused = seat.activates(SEND);
    assert_eq!(refused["status"], "refused", "{refused:#}");
    seat.captures(&pictures.join("handed-over-with-a-draft-1280x720.png"));
    std::thread::sleep(Duration::from_millis(500));
    assert!(!holds(&context(&mut gm), draft), "The say is not sent");
    seat.quits();

    // Taken back and opened again, the window offers Ilse's draft.
    owner.types("/take-back ilse");
    owner.sees("You now play Ilse Varrow at this console.");
    let seat = Seat::opened(&mut owner, &data, &socket);
    let reopened = seat.until("the say's form", |response| {
        response["observation"]["composer"]["form"] == "say"
    });
    assert_eq!(reopened["observation"]["composer"]["words"], draft);
    assert_eq!(reopened["observation"]["composer"]["choice"], "pass");

    // The owner takes Garrow's seat at the console: the window no longer plays Ilse.
    support::free::ends(garrow);
    owner.until_seats("no session holds it yet");
    owner.types("/take-back garrow");
    owner.sees("You now play Garrow Teague at this console.");
    let sat = seat.until("that the seat is no longer its", |response| {
        response["observation"]["state"] == "not yours"
    });
    assert_eq!(
        sat["observation"]["notice"]["title"],
        "You sat at the console: this window no longer plays Ilse Varrow."
    );
    assert_eq!(sat["observation"]["composer"], Value::Null);
    seat.quits();

    // A window for Garrow offers no draft of Ilse's.
    let seat = Seat::opened_as(&mut owner, &data, &socket, "Garrow Teague");
    let garrows = seat.until("the say's form", |response| {
        response["observation"]["composer"]["form"] == "say"
    });
    let composer = &garrows["observation"]["composer"];
    assert_eq!(composer["plays"], "Garrow Teague");
    assert_eq!(
        composer["words"], "",
        "Ilse's draft is not offered as Garrow's"
    );
    assert_eq!(composer["choice"], Value::Null);
    seat.captures(&pictures.join("garrows-window-1280x720.png"));
    seat.closes_as(&mut owner, "Garrow Teague");

    // Back to Ilse, whose draft is still hers.
    owner.types("/sit ilse");
    owner.sees("You now play Ilse Varrow at this console.");
    let seat = Seat::opened(&mut owner, &data, &socket);
    let ilses = seat.until("the say's form", |response| {
        response["observation"]["composer"]["form"] == "say"
    });
    assert_eq!(ilses["observation"]["composer"]["words"], draft);
    assert_eq!(ilses["observation"]["composer"]["plays"], "Ilse Varrow");
}

/// The journal, as a response's report gives it.
fn journal(response: &Value) -> &Value {
    &response["observation"]["journal"]
}

/// Where the journal stands, as a response's layout gives it.
fn journal_layout(response: &Value) -> &Value {
    &response["table"]["journal"]
}

/// The notes of the journal, as a response's report gives them.
fn notes(response: &Value) -> Vec<Value> {
    journal(response)["notes"].as_array().unwrap().clone()
}

/// Where the window keeps the journal: beside the table's store.
fn journal_file(data: &Path) -> PathBuf {
    data.join("campaign-unfolded/free-play.journal")
}

/// The entries of a report's stream by their place in the seat's history, the rules where
/// beats open included and the mark before the unread left out.
fn by_entry(report: &Value) -> Vec<Value> {
    report["stream"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["mark"].is_null())
        .cloned()
        .collect()
}

impl Seat {
    /// Rest the pointer on the entry at `index` of the seat's history, and press the
    /// control that shows on it to keep it: the window's response once it has settled.
    fn keeps(&self, index: usize) -> Value {
        let revision = self.settled()["revision"].clone();
        let pointed = self.ask(&json!({"op": "point", "revision": revision,
                                        "component": format!("entry:{index}")}));
        assert_eq!(pointed["status"], "pointed", "{pointed:#}");
        let keep = &pointed["table"]["journal"]["keep"];
        assert_eq!(
            keep["entry"], index,
            "The keep control shows on the entry: {keep:#}"
        );
        assert_eq!(keep["whole"], true, "{keep:#}");
        let pressed = self.activates(&format!("journal:keep:{index}"));
        assert_eq!(pressed["status"], "activated", "{pressed:#}");
        let settled = self.settled();
        assert_eq!(settled["settled"], true, "{settled:#}");
        settled
    }
}

#[test]
fn every_kind_of_entry_is_kept_whole_with_one_click_beside_the_store_for_the_owner_alone_and_a_journal_the_window_cannot_read_is_left_as_it_was()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // A window tall enough to show every entry of the studies' moment at once.
    let Moment {
        mut owner,
        data,
        socket,
        gm: _gm,
        garrow: _garrow,
        maren: _maren,
        seat,
        pictures,
        _folder,
        ..
    } = Moment::rebuilt("1280x3400");
    let first = seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    assert_eq!(
        notes(&first),
        Vec::<Value>::new(),
        "The journal starts empty"
    );
    assert_eq!(journal(&first)["plays"], "Ilse Varrow");
    assert_eq!(journal_layout(&first)["folded"], false);
    assert_eq!(journal_layout(&first)["page"]["whole"], true);

    // The first entry of every kind, kept in turn. Each arrives at the journal's end, as it
    // was said, under who said it, the beat it was said in and whom it was private with,
    // and the journal shows it.
    let stream = by_entry(&first["observation"]);
    let mut beat = None;
    let mut kinds: Vec<String> = Vec::new();
    for (index, item) in stream.iter().enumerate() {
        if let Some(rule) = item["rule"].as_str() {
            beat = rule.strip_prefix("Beat ").map(str::to_owned);
            continue;
        }
        let kind = item["kind"].as_str().unwrap().to_owned();
        if kinds.contains(&kind) {
            continue;
        }
        let kept = seat.keeps(index);
        kinds.push(kind.clone());
        let notes = notes(&kept);
        assert_eq!(
            notes.len(),
            kinds.len(),
            "One note for each press: {notes:#?}"
        );
        let note = notes.last().unwrap();
        let said = item["text"].as_str().filter(|text| !text.is_empty());
        let said = said.or(item["label"].as_str()).unwrap();
        assert_eq!(note["text"], said, "The {kind} is kept as it was said");
        let speaker = item["speaker"].as_str().unwrap();
        let label = match &beat {
            Some(beat) => format!("{speaker} \u{b7} beat {beat}"),
            None => speaker.to_owned(),
        };
        assert_eq!(note["label"], label, "{note:#}");
        assert_eq!(
            note["kept"]["entry"], index,
            "The note names its entry: {note:#}"
        );
        assert_eq!(note["kept"]["kind"], kind.as_str());
        assert_eq!(
            note["privately"].is_null(),
            item["sees"].is_null(),
            "Whom the {kind} was private with: {note:#} {item:#}"
        );
        assert_eq!(
            journal_layout(&kept)["end_shows"],
            true,
            "The journal shows its new end"
        );
    }
    for kind in [
        "narration",
        "speech",
        "words",
        "whisper",
        "attempt",
        "pass",
        "outcome",
        "question",
        "answer",
        "clarification",
        "clarified",
        "withdrawal",
        "check",
        "roll",
    ] {
        assert!(
            kinds.iter().any(|kept| kept == kind),
            "No {kind} was kept: {kinds:?}"
        );
    }
    // A whisper says to whom.
    let privately = |speaker: &str, kind: &str| {
        let response = seat.settled();
        let index = by_entry(&response["observation"])
            .iter()
            .position(|item| {
                item["speaker"] == speaker && item["kind"] == kind && !item["sees"].is_null()
            })
            .unwrap_or_else(|| panic!("{speaker} said no {kind} privately"));
        let kept = seat.keeps(index);
        notes(&kept).last().unwrap()["privately"].clone()
    };
    assert_eq!(privately("Garrow Teague", "whisper"), "whispered to you");
    let kept = notes(&seat.settled());
    seat.captures(&pictures.join("every-kind-kept-1280x3400.png"));

    // The journal is kept beside the store, and only the owner can read it.
    let file = journal_file(&data);
    let mode = std::fs::metadata(&file)
        .expect("The journal is kept")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600, "Only the owner reads the journal");
    let on_disk: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let scenes = on_disk["Ilse Varrow"].as_object().unwrap();
    assert_eq!(scenes.len(), 1, "{on_disk:#}");
    let in_file = scenes.values().next().unwrap().as_array().unwrap();
    assert_eq!(in_file.len(), kept.len());
    for (note, in_file) in kept.iter().zip(in_file) {
        assert_eq!(note["text"], in_file["text"]);
        assert_eq!(note["kept"], in_file["kept"]);
    }

    // Closed and opened again, the window shows the same notes.
    seat.closes(&mut owner);
    let seat = Seat::opened(&mut owner, &data, &socket);
    let reopened = seat.until("the journal", |response| {
        response["observation"]["journal"]["count"] == kept.len()
    });
    assert_eq!(notes(&reopened), kept, "The notes are unchanged");
    assert_eq!(journal(&reopened)["notice"], Value::Null);

    // A journal the window cannot read is left byte for byte as it was, and the journal
    // says so. What is kept while the window is open is not written over it.
    seat.closes(&mut owner);
    let unreadable = b"{\"Ilse Varrow\": {\"The Night\": [ this is not a journal".to_vec();
    std::fs::write(&file, &unreadable).unwrap();
    let seat = Seat::opened(&mut owner, &data, &socket);
    let troubled = seat.until("the journal's notice", |response| {
        !response["observation"]["journal"]["notice"].is_null()
    });
    assert_eq!(
        journal(&troubled)["notice"],
        "Your journal could not be read, so it is left as it was. Nothing written here is kept."
    );
    assert_eq!(notes(&troubled), Vec::<Value>::new());
    let texts = journal_layout(&troubled)["page"]["texts"].clone();
    assert!(
        texts
            .as_array()
            .unwrap()
            .iter()
            .any(|text| *text == journal(&troubled)["notice"]),
        "The page shows the notice: {texts:#}"
    );
    seat.keeps(1);
    std::thread::sleep(Duration::from_millis(300));
    seat.settled();
    assert_eq!(
        std::fs::read(&file).unwrap(),
        unreadable,
        "The journal the window could not read is left byte for byte"
    );
    seat.captures(&pictures.join("journal-unreadable-1280x3400.png"));
}

#[test]
fn keeping_an_entry_moves_nothing_own_notes_lose_no_key_and_the_folded_journal_opens_over_the_conversation()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Moment {
        owner: _owner,
        data,
        gm: _gm,
        mut garrow,
        maren: _maren,
        seat,
        pictures,
        _folder,
        ..
    } = Moment::rebuilt("3072x1728");
    seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    in_both_themes(&seat, &pictures, "journal-empty");

    // Kept entries fill the journal past its height; it shows its end after each.
    let first = seat.settled();
    let stream = by_entry(&first["observation"]);
    let (top, bottom) = in_view(&first);
    let long: Vec<usize> = (top as usize + 1..bottom as usize)
        .filter(|index| {
            stream[*index]["text"]
                .as_str()
                .is_some_and(|text| text.len() > 40)
        })
        .collect();
    assert!(long.len() >= 4, "{long:?}");
    for index in long.iter().cycle().take(12) {
        let kept = seat.keeps(*index);
        assert_eq!(
            journal_layout(&kept)["end_shows"],
            true,
            "{:#}",
            journal_layout(&kept)
        );
    }
    let full = seat.settled();
    assert!(
        notes(&full).len() >= 10,
        "Enough notes to fill the journal: {}",
        notes(&full).len()
    );

    // The reader scrolls back and starts a draft. Keeping an entry leaves the draft, the
    // focus and the stream's place as they were, and the journal shows its new end.
    seat.scrolls(6.0);
    let drafted = seat.types(WORDS, "Who keeps the wheel");
    let before = seat.points(WORDS);
    let pictured = seat.pictured(&pictures.join("before-keeping-3072x1728.png"));
    let (top, bottom) = in_view(&before);
    let shown = by_entry(&before["observation"]);
    let index = (top + 1..bottom)
        .map(|index| index as usize)
        .find(|index| shown[*index]["rule"].is_null() && !long.contains(index))
        .expect("An entry in view");
    let kept = seat.keeps(index);
    assert_eq!(
        kept["observation"]["composer"], drafted["observation"]["composer"],
        "Keeping leaves the draft and the focus as they were"
    );
    assert_eq!(kept["observation"]["composer"]["focus"], WORDS);
    for what in ["stream", "view", "top", "in_view", "composer"] {
        assert_eq!(
            kept["table"][what], before["table"][what],
            "Keeping moved the {what}"
        );
    }
    assert_eq!(journal_layout(&kept)["end_shows"], true);
    assert_eq!(notes(&kept).last().unwrap()["kept"]["entry"], index);
    // Once the kept words have crossed to the journal and the pointer rests where it did,
    // the stream's picture is the same too, while the journal's differs.
    let landed = seat.points(WORDS);
    seat.advances(45);
    let after = seat.pictured(&pictures.join("after-keeping-3072x1728.png"));
    let column = |picture: &RgbImage, response: &Value| {
        let [_, top, _, height] = rect(&response["table"]["view"]);
        let across = |side: &str| response["table"]["stream"][side].as_f64().unwrap();
        let place = [across("left"), top, across("width"), height];
        crop(picture, response, place)
    };
    assert!(
        column(&after, &landed) == column(&pictured, &before),
        "Keeping changed the stream's picture"
    );
    let list = |picture: &RgbImage, response: &Value| {
        crop(picture, response, rect(&journal_layout(response)["list"]))
    };
    assert!(
        list(&after, &landed) != list(&pictured, &before),
        "The journal's picture shows the kept entry"
    );
    in_both_themes(&seat, &pictures, "journal-open");

    // The line at the journal's foot starts a note of the owner's own, labelled with the
    // beat it was begun in, and gives it focus.
    let count = notes(&kept).len();
    let written = seat.presses_in_composer("journal:write");
    let note = format!("journal:note:{count}");
    assert_eq!(written["observation"]["composer"]["focus"], note.as_str());
    assert_eq!(notes(&written).len(), count + 1);
    assert_eq!(notes(&written)[count]["label"], "Your note \u{b7} beat 4");
    assert_eq!(notes(&written)[count]["own"], true);

    // Typing in it while entries arrive loses no key.
    let words = "she lied about the wheel and her brother is not asleep at all";
    let speaking = std::thread::spawn(move || {
        says(
            &mut garrow,
            4,
            json!({"words": "Then I take the yard, and the stair with it.", "attempt": "Goes back out to the gate."}),
        );
        garrow
    });
    seat.types(&note, words);
    let _garrow = speaking.join().unwrap();
    let arrived = seat.until("Garrow's say", garrow_has_spoken);
    assert_eq!(notes(&arrived)[count]["text"], words, "No key was lost");
    assert_eq!(arrived["observation"]["composer"]["focus"], note.as_str());
    // It is saved as it is written.
    let on_disk = std::fs::read_to_string(journal_file(&data)).unwrap();
    assert!(
        on_disk.contains(words),
        "The note is saved as it is written"
    );

    // Kept while the owner writes, an entry arrives at the end, but the journal does not
    // move from the note being written.
    let writing = seat.settled();
    let at = |response: &Value| {
        journal_layout(response)["notes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|drawn| drawn["name"] == note.as_str())
            .map(|drawn| drawn["at"].clone())
    };
    let shown = by_entry(&writing["observation"]);
    let (top, bottom) = in_view(&writing);
    let another = (top + 1..bottom)
        .rev()
        .map(|index| index as usize)
        .find(|index| shown[*index]["rule"].is_null())
        .expect("An entry in view");
    let kept = seat.keeps(another);
    assert_eq!(notes(&kept).len(), count + 2);
    assert_eq!(
        kept["observation"]["composer"]["focus"],
        note.as_str(),
        "The note keeps focus"
    );
    assert_eq!(
        at(&kept),
        at(&writing),
        "The journal does not move from the note being written"
    );
    assert_eq!(journal_layout(&kept)["end_shows"], false);

    // A note of the owner's own left blank is not kept: it goes once focus leaves it.
    let blank = seat.presses_in_composer("journal:write");
    assert_eq!(notes(&blank).len(), count + 3);
    let left = seat.presses_in_composer(WORDS);
    assert_eq!(notes(&left).len(), count + 2, "The blank note is gone");
    let on_disk: Value =
        serde_json::from_str(&std::fs::read_to_string(journal_file(&data)).unwrap()).unwrap();
    let in_file = on_disk["Ilse Varrow"]
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap();
    assert_eq!(
        in_file.as_array().unwrap().len(),
        count + 2,
        "and is not kept"
    );

    // At the step 1.375 the journal folds with the sitting panel, to a ribbon at the left
    // edge that shows the count of notes.
    seat.looks("text-larger");
    seat.looks("text-larger");
    let folded = seat.looks("text-larger");
    assert_eq!(look_of(&folded).1, 1.375);
    let shut = seat.keys("Escape");
    let layout = journal_layout(&shut);
    assert_eq!(layout["folded"], true);
    assert_eq!(layout["open"], false);
    assert_eq!(layout["page"], Value::Null, "{layout:#}");
    assert_eq!(layout["ribbon"]["whole"], true, "{layout:#}");
    let count = notes(&shut).len();
    assert_eq!(layout["ribbon"]["texts"], json!([count.to_string()]));
    let stream = &shut["table"]["stream"];
    assert!(
        rect(&layout["ribbon"]["at"])[0] + rect(&layout["ribbon"]["at"])[2]
            <= stream["left"].as_f64().unwrap(),
        "The ribbon stands at the left edge, beside the conversation"
    );
    // The words kept last have landed before the pictures.
    seat.advances(45);
    in_both_themes(&seat, &pictures, "journal-folded");

    // An entry is kept while it is folded, and the ribbon counts it.
    let shown = by_entry(&shut["observation"]);
    let (top, bottom) = in_view(&shut);
    let index = (top + 1..bottom)
        .rev()
        .map(|index| index as usize)
        .find(|index| shown[*index]["rule"].is_null())
        .unwrap();
    let kept = seat.keeps(index);
    assert_eq!(notes(&kept).len(), count + 1);
    assert_eq!(
        journal_layout(&kept)["ribbon"]["texts"],
        json!([(count + 1).to_string()])
    );

    // The ribbon opens it over the conversation, where it moves nothing; Escape closes it.
    let closed = seat.settled();
    let opened = seat.presses_in_composer("journal:ribbon");
    let layout = journal_layout(&opened);
    assert_eq!(layout["open"], true);
    assert_eq!(layout["page"]["whole"], true, "{layout:#}");
    assert_eq!(layout["end_shows"], true);
    let page = rect(&layout["page"]["at"]);
    let stream = &opened["table"]["stream"];
    assert!(
        page[0] + page[2] > stream["left"].as_f64().unwrap(),
        "The open journal stands over the conversation: {page:?}, {stream:#}"
    );
    for what in ["stream", "view", "top", "in_view", "rail", "composer"] {
        assert_eq!(
            opened["table"][what], closed["table"][what],
            "Opening the journal moved the {what}"
        );
    }
    // The words kept last have landed.
    seat.advances(45);
    journal_open_in_both_themes(&seat, &pictures, "journal-folded-open");
    let shut_again = seat.keys("Escape");
    assert_eq!(journal_layout(&shut_again)["open"], false);
    assert_eq!(journal_layout(&shut_again)["page"], Value::Null);
}

/// The top and the bottom of the journal's list of notes, as a response's layout gives them.
fn list_edges(response: &Value) -> (f64, f64) {
    let [_, top, _, height] = rect(&journal_layout(response)["list"]);
    (top, top + height)
}

/// The top and the bottom of the line with the caret in the note being written.
fn caret_line(response: &Value) -> (f64, f64) {
    let caret = &journal_layout(response)["caret"];
    let side = |side: &str| {
        caret[side]
            .as_f64()
            .unwrap_or_else(|| panic!("A note is being written: {caret:#}"))
    };
    (side("top"), side("bottom"))
}

/// Whether the line with the caret is wholly in sight: inside the list, with half a pixel for
/// rounding.
fn caret_shows(response: &Value) -> bool {
    let ((top, bottom), (from, to)) = (caret_line(response), list_edges(response));
    top >= from - 0.5 && bottom <= to + 0.5
}

/// How far down the notes are scrolled: how far the first one stands above the list's top.
fn notes_scrolled(response: &Value) -> f64 {
    let first = journal_layout(response)["notes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|note| note["name"] == "journal:note:0")
        .expect("The first note is drawn");
    list_edges(response).0 - rect(&first["at"])[1]
}

/// The owner wrote, or moved the caret, between `before` and `after`: its line is wholly in
/// sight, the notes moved no further than that took, and the conversation did not move. How
/// far the notes moved.
fn caret_kept_in_sight(before: &Value, after: &Value, doing: &str) -> f64 {
    let (line, list) = (caret_line(after), list_edges(after));
    assert!(
        caret_shows(after),
        "{doing}: the caret's line {line:?} is out of the list {list:?}"
    );
    let moved = notes_scrolled(after) - notes_scrolled(before);
    // Moved only as far as the edge the line was past, on whole pixels.
    if moved > 0.5 {
        assert!(
            list.1 - line.1 < 1.5,
            "{doing}: the notes moved {moved} down, past the line {line:?} in {list:?}"
        );
    } else if moved < -0.5 {
        assert!(
            line.0 - list.0 < 1.5,
            "{doing}: the notes moved {moved} up, past the line {line:?} in {list:?}"
        );
    }
    for what in ["stream", "view", "top", "in_view"] {
        assert_eq!(
            after["table"][what], before["table"][what],
            "{doing} moved the conversation's {what}"
        );
    }
    moved
}

impl Seat {
    /// Keep entries of the conversation until the notes are taller than the journal's list.
    fn fills_the_journal(&self) -> Value {
        let first = self.settled();
        let shown = by_entry(&first["observation"]);
        let (top, bottom) = in_view(&first);
        let index = (top as usize + 1..bottom as usize)
            .rev()
            .find(|index| {
                shown[*index]["text"]
                    .as_str()
                    .is_some_and(|text| text.len() > 40)
            })
            .expect("An entry in view with some words");
        for _ in 0..40 {
            let kept = self.keeps(index);
            let (from, to) = list_edges(&kept);
            if notes_scrolled(&kept) > to - from {
                return kept;
            }
        }
        panic!("Forty notes did not fill the journal");
    }

    /// Turn the wheel by `lines` over the component `name` of the journal, upward when
    /// positive: the window's response once it has settled.
    fn scrolls_notes(&self, name: &str, lines: f32) -> Value {
        let revision = self.settled()["revision"].clone();
        let response = self.ask(&json!({"op": "scroll", "revision": revision,
                                         "component": name, "y": lines}));
        assert_eq!(response["status"], "scrolled", "{response:#}");
        let settled = self.settled();
        assert_eq!(settled["settled"], true, "{settled:#}");
        settled
    }
}

/// The name of a note that stands wholly in the list, the last of them.
fn note_in_sight(response: &Value) -> String {
    let (from, to) = list_edges(response);
    journal_layout(response)["notes"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|note| {
            let [_, top, _, height] = rect(&note["at"]);
            top >= from && top + height <= to
        })
        .expect("A note wholly in sight")["name"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn the_line_being_written_in_a_full_journal_stays_in_sight_and_nothing_else_moves_the_notes() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // The smallest window.
    let moment = Moment::rebuilt("1280x720");
    let seat = &moment.seat;
    seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    let full = seat.fills_the_journal();
    let count = notes(&full).len();

    // A note at the end of the full journal grows line by line, until it is taller than the
    // list, and the line being written is in sight after each.
    let mut before = seat.presses_in_composer("journal:write");
    let last = format!("journal:note:{count}");
    assert_eq!(before["observation"]["composer"]["focus"], last.as_str());
    assert!(caret_shows(&before), "{:#}", journal_layout(&before));
    seat.types(&last, "She lied");
    let (from, to) = list_edges(&before);
    let line = caret_line(&before).1 - caret_line(&before).0;
    let lines = ((to - from) / line) as usize + 3;
    let mut moved = 0.0;
    for written in 1..=lines {
        let after = seat.types(&last, &format!("\nline {written}"));
        moved += caret_kept_in_sight(&before, &after, "Writing at the end");
        before = after;
        if written == 3 {
            seat.captures(&moment.picture("journal-writing-at-the-end-1280x720.png"));
        }
    }
    let tall = rect(&journal_layout(&before)["notes"][count]["at"])[3];
    assert!(tall > to - from, "The note is taller than the list");
    assert!(moved > line * (lines - 2) as f64, "The notes moved {moved}");

    // The caret goes up to the note's first line, down to its last and up again, by keys.
    for (key, sign) in [("ArrowUp", -1.0), ("ArrowDown", 1.0), ("ArrowUp", -1.0)] {
        let mut moved = 0.0;
        for _ in 0..lines {
            let after = seat.keys(key);
            moved += caret_kept_in_sight(&before, &after, key);
            before = after;
        }
        assert!(moved * sign > line, "{key} moved the notes {moved}");
    }

    // The caret took the notes up from their end, so the owner's place is there: leaving the
    // note does not take them back to it.
    let left = seat.presses_in_composer(WORDS);
    assert_eq!(notes_scrolled(&left), notes_scrolled(&before));
    let again = seat.presses_in_composer(&last);
    assert_eq!(again["observation"]["composer"]["focus"], last.as_str());
    assert_eq!(notes_scrolled(&again), notes_scrolled(&before));

    // The wheel scrolls the notes freely, and neither time nor a note kept from the
    // conversation brings them back; the next letter does.
    let away = seat.scrolls_notes(&last, 30.0);
    assert!(!caret_shows(&away), "{:#}", journal_layout(&away));
    assert_eq!(away["observation"]["composer"]["focus"], last.as_str());
    seat.advances(30);
    let still = seat.settled();
    assert_eq!(notes_scrolled(&still), notes_scrolled(&away));
    // Nor does drawing the notes again, as when another of them moves.
    let place = note_in_sight(&still).rsplit(':').next().unwrap().parse();
    let shifted = seat.presses_on_note(place.unwrap(), "up");
    assert_eq!(shifted["observation"]["composer"]["focus"], last.as_str());
    assert_eq!(
        notes_scrolled(&shifted),
        notes_scrolled(&away),
        "Moving another note brought the notes back"
    );
    let (top, bottom) = in_view(&still);
    let shown = by_entry(&still["observation"]);
    let another = (top as usize + 1..bottom as usize)
        .rev()
        .find(|index| shown[*index]["rule"].is_null())
        .expect("An entry in view");
    let kept = seat.keeps(another);
    assert_eq!(notes(&kept).len(), count + 2);
    assert_eq!(kept["observation"]["composer"]["focus"], last.as_str());
    assert_eq!(
        notes_scrolled(&kept),
        notes_scrolled(&away),
        "Keeping an entry moved the notes"
    );
    let wrote = seat.types(&last, "s");
    assert!(caret_kept_in_sight(&kept, &wrote, "Writing on") > line);
    // Scrolled away again, moving the caret brings them back too.
    let away = seat.scrolls_notes(&last, 30.0);
    assert!(!caret_shows(&away), "{:#}", journal_layout(&away));
    let back = seat.keys("ArrowUp");
    assert!(caret_kept_in_sight(&away, &back, "Moving the caret") > line);

    // Drawn again, as when another note moves, the notes stay scrolled as far as they were,
    // and the caret, now in a line clear of both edges, stays in its place.
    seat.keys("ArrowUp");
    let clear = seat.keys("ArrowUp");
    let ((top, bottom), (from, to)) = (caret_line(&clear), list_edges(&clear));
    assert!(top > from + line && bottom < to - line);
    assert!(notes_scrolled(&clear) > line);
    let place = note_in_sight(&clear).rsplit(':').next().unwrap().parse();
    let shifted = seat.presses_on_note(place.unwrap(), "up");
    assert_eq!(shifted["observation"]["composer"]["focus"], last.as_str());
    assert_eq!(notes_scrolled(&shifted), notes_scrolled(&clear));
    assert_eq!(caret_line(&shifted), caret_line(&clear));

    // A note in the middle grows past the list's bottom edge, with others below it.
    let middle = note_in_sight(&shifted);
    assert_ne!(middle, last);
    let mut middle = middle;
    let mut before = seat.presses_in_composer(&middle);
    assert_eq!(before["observation"]["composer"]["focus"], middle.as_str());
    let mut moved = 0.0;
    for written in 1..=lines {
        let after = seat.types(&middle, &format!("\nline {written}"));
        moved += caret_kept_in_sight(&before, &after, "Writing in the middle");
        before = after;
        // Moved down with its caret's line at the list's bottom edge, the note takes the
        // line past it, and the line is brought back in.
        if written == 6 {
            let at: usize = middle.rsplit(':').next().unwrap().parse().unwrap();
            let after = seat.presses_on_note(at, "down");
            middle = format!("journal:note:{}", at + 1);
            assert_eq!(after["observation"]["composer"]["focus"], middle.as_str());
            assert!(caret_kept_in_sight(&before, &after, "Moving the note") > line);
            before = after;
        }
    }
    assert!(moved > line, "The notes moved {moved}");
    in_both_themes(seat, &moment.pictures, "journal-writing-in-the-middle");
}

impl Seat {
    /// Drag over the first three words of the entry at `index`: the window's response once it
    /// has settled, with them selected.
    fn selects_words(&self, index: usize) -> Value {
        let end = words_at(&self.settled(), index)[2];
        let selected = self.drags(index, 0, (end[0] + end[2] - 1.0, end[1] + end[3] / 2.0));
        assert!(selection(&selected)["words"].is_string(), "{selected:#}");
        selected
    }
}

#[test]
fn selecting_words_while_a_note_is_written_leaves_the_notes_where_they_were_scrolled_to() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let moment = Moment::rebuilt("1280x720");
    let seat = &moment.seat;
    seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    let full = seat.fills_the_journal();
    let shown = by_entry(&full["observation"]);
    let (top, bottom) = in_view(&full);
    let index = (top as usize + 1..bottom as usize)
        .rev()
        .find(|index| {
            let text = shown[*index]["text"].as_str().unwrap_or_default();
            text.split_whitespace().count() > 5
        })
        .expect("An entry in view with some words");
    let stay = |response: &Value, at: f64, doing: &str| {
        assert_eq!(notes_scrolled(response), at, "{doing} moved the notes");
    };

    // Writing in a note above the end, the owner keeps an entry: the notes stand where they
    // stood, no longer at their end, and selecting words does not take them there.
    let above = note_in_sight(&full);
    seat.presses_in_composer(&above);
    let held = notes_scrolled(&seat.keeps(index));
    stay(&seat.selects_words(index), held, "Selecting");
    let kept = seat.presses_in_composer("selection:keep");
    stay(&kept, held, "Keeping");
    let count = notes(&kept).len();
    // The wheel takes them there, and up again.
    let end = seat.scrolls_notes(&above, -30.0);
    assert_eq!(journal_layout(&end)["end_shows"], true, "{end:#}");

    // Scrolled away from the note being written, they stay there as words are selected,
    // kept, copied and let go, and as the notes are drawn again under a selection.
    seat.presses_in_composer("journal:write");
    let last = format!("journal:note:{count}");
    seat.types(&last, "She lied");
    // The caret stands before the words, and a new field begins with it at their end.
    seat.keys("Home");
    let away = seat.scrolls_notes(&last, 30.0);
    assert!(!caret_shows(&away), "{:#}", journal_layout(&away));
    let at = notes_scrolled(&away);
    let ends: [(&str, &dyn Fn() -> Value); 4] = [
        ("Keeping the words", &|| {
            seat.presses_in_composer("selection:keep")
        }),
        ("Copying the words", &|| {
            seat.presses_in_composer("selection:copy");
            seat.keys("Escape")
        }),
        ("Escape", &|| seat.keys("Escape")),
        ("Another theme", &|| {
            seat.looks("theme-light");
            seat.keys("Escape")
        }),
    ];
    for (doing, ends) in ends {
        stay(&seat.selects_words(index), at, "Selecting");
        let ended = ends();
        assert!(selection(&ended)["entry"].is_null(), "{doing}: {ended:#}");
        assert_eq!(ended["observation"]["composer"]["focus"], last.as_str());
        stay(&ended, at, doing);
        seat.advances(30);
        stay(&seat.settled(), at, doing);
    }

    // So with larger text, which folds the journal open over the conversation and scrolls it
    // as far as the notes grew: letting the words go moves the notes no further.
    seat.selects_words(index);
    let larger = seat.changes("text-larger");
    assert_eq!(journal_layout(&larger)["open"], true);
    let at = notes_scrolled(&larger);
    let ended = seat.keys("Escape");
    assert_eq!(ended["observation"]["composer"]["focus"], last.as_str());
    stay(&ended, at, "Larger text");
    assert!(!caret_shows(&ended), "{:#}", journal_layout(&ended));
    seat.advances(30);
    stay(&seat.settled(), at, "Larger text");
    seat.changes("text-smaller");

    // The next letter brings the line being written back.
    let before = seat.settled();
    let wrote = seat.types(&last, "s");
    assert!(caret_kept_in_sight(&before, &wrote, "Writing on") > 0.0);
}

#[test]
fn words_dragged_over_in_a_note_stay_under_the_pointer_until_it_lets_go() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let moment = Moment::rebuilt("1280x720");
    let seat = &moment.seat;
    let begun = seat.presses_in_composer("journal:write");
    let (from, to) = list_edges(&begun);
    let line = caret_line(&begun).1 - caret_line(&begun).0;
    // So many that the note's middle stands just above the list's bottom edge while its top
    // is in sight, and an odd count, so the middle is the middle of a line.
    let count = (2 * ((to - from) / line) as usize - 5) | 1;
    let lines: Vec<String> = (1..=count).map(|at| format!("line {at}")).collect();
    seat.types("journal:note:0", &lines.join("\n"));
    seat.keys("ArrowUp");
    let before = seat.scrolls_notes("journal:note:0", 30.0);
    assert!(notes_scrolled(&before) < 0.0, "The note's top is in sight");
    let [_, top, _, height] = rect(&journal_layout(&before)["notes"][0]["at"]);
    assert!(
        top + height > to + 4.0 * line,
        "{:#}",
        journal_layout(&before)
    );

    // From the note's middle to the middle of a line that the list's bottom edge hides, two
    // lines past the first of them, so most of the way is past the edge.
    let y = top + height / 2.0;
    assert!(
        y < to,
        "The note's middle is in sight: {:#}",
        journal_layout(&before)
    );
    let end = top + (((to - top) / line).floor() + 2.5) * line;
    let dragged = seat.ask(&json!({"op": "drag", "revision": before["revision"],
                                   "component": "journal:note:0", "button": "left",
                                   "x": 0.0, "y": end - y}));
    assert_eq!(dragged["status"], "dragged", "{dragged:#}");
    let after = seat.settled();
    assert_eq!(after["settled"], true, "{after:#}");
    let at_line = |y: f64| ((y - top) / line) as usize;
    let selected = at_line(end) - at_line(y);
    assert!(selected > 2, "{selected} lines from {y} to {end}");
    // Let go, the pointer leaves the caret in a line out of sight, which is brought in.
    assert!(caret_kept_in_sight(&before, &after, "Dragging") > line);
    // A letter takes the place of the words selected: those between the line the drag began
    // on and the line that stood under the pointer where it ended.
    let typed = seat.types("journal:note:0", "x");
    let text = notes(&typed)[0]["text"].as_str().unwrap().to_owned();
    assert_eq!(text.lines().count(), count - selected, "{text}");
}

#[test]
fn the_line_being_written_stays_in_sight_at_every_text_size_in_the_smallest_window_and_the_studies()
{
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for size in ["1280x720", "3072x1728"] {
        let moment = Moment::rebuilt(size);
        let seat = &moment.seat;
        seat.until("Maren's say in beat 4", |response| {
            entries(&response["observation"]).last().map(String::as_str)
                == Some("Maren Esk (triangle): attempt")
        });
        seat.fills_the_journal();
        seat.looks("text-smaller");
        for step in [0.875, 1.0, 1.125, 1.25, 1.375, 1.5] {
            if step > 0.875 {
                seat.looks("text-larger");
            }
            // Escape shuts the folded panel that changes the size; the ribbon opens the
            // folded journal.
            let shut = seat.keys("Escape");
            assert_eq!(look_of(&shut).1, step, "{size}");
            if journal_layout(&shut)["folded"] == true {
                seat.presses_in_composer("journal:ribbon");
            }
            let mut before = seat.presses_in_composer("journal:write");
            let doing = format!("At {size} and step {step}");
            assert!(
                caret_shows(&before),
                "{doing}: {:#}",
                journal_layout(&before)
            );
            let note = before["observation"]["composer"]["focus"]
                .as_str()
                .unwrap()
                .to_owned();
            let mut moved = 0.0;
            for text in ["She lied", "\nabout", "\nthe wheel", "\nand"] {
                let after = seat.types(&note, text);
                moved += caret_kept_in_sight(&before, &after, &doing);
                before = after;
            }
            assert!(moved > 0.0, "{doing} the note grew within the list");
            // Up to the first line, scrolled away, and down again.
            seat.scrolls_notes(&note, -30.0);
            for key in ["ArrowUp"; 4].into_iter().chain(["ArrowDown"; 5]) {
                let before = seat.settled();
                caret_kept_in_sight(&before, &seat.keys(key), &doing);
            }
        }
    }
}

impl Seat {
    /// Type `text` key by key to whatever has focus, as an owner types on while the window
    /// changes: a key the window was too busy for, or that met it as it changed, is pressed
    /// again until it is taken.
    fn types_on(&self, text: &str) {
        for typed in text.chars() {
            let key = if typed == ' ' {
                "Space".to_owned()
            } else {
                typed.to_string()
            };
            let started = Instant::now();
            loop {
                let answer = self.keys_now(&key);
                if answer["status"] == "pressed" {
                    break;
                }
                assert!(started.elapsed() < PATIENCE, "{key:?}: {answer:#}");
                self.advances(1);
            }
        }
    }

    /// Change the window's size with F11, or its look with the sitting panel's control named
    /// by `change`, and shut the panel again where it is folded: the window's response once it
    /// has settled, changed.
    fn changes(&self, change: &str) -> Value {
        let shows = |response: &Value| {
            let viewport = response["table"]["viewport"].clone();
            (look_of(response), viewport)
        };
        let before = self.settled();
        let changed = if change == "F11" {
            self.keys(change)
        } else {
            self.looks(change)
        };
        assert_ne!(shows(&before), shows(&changed), "{change}");
        let sitting = &changed["table"]["sitting"];
        if sitting["folded"] == true && sitting["open"] == true {
            return self.presses("sitting");
        }
        changed
    }

    /// Give the note at `place`, of one line, focus with the caret before its words.
    fn takes_up_note(&self, place: usize) {
        self.presses_in_composer(&format!("journal:note:{place}"));
        self.keys("Home");
    }

    /// The note at `place` once the window has settled, which must be `text` and have focus,
    /// with nothing drafted in the composer.
    fn writes_on_in_the_note(&self, place: usize, text: &str, across: &str) {
        let response = self.settled();
        assert_eq!(note_texts(&response)[place], text, "Across {across}");
        let composer = &response["observation"]["composer"];
        assert!(
            composer["words"].as_str().is_none_or(str::is_empty),
            "Across {across}, a key reached the composer: {composer:#}"
        );
        // The caret shows in the note that has focus alone.
        let note = format!("journal:note:{place}");
        let caret = &journal_layout(&response)["caret"];
        assert_eq!(caret["note"], note.as_str(), "Across {across}");
    }
}

/// Wait until the window's composer has the form `form`, or "none".
fn composer_has(seat: &Seat, form: &str) {
    seat.until(&format!("the composer's form {form:?}"), |response| {
        let shows = &response["observation"]["composer"]["form"];
        shows.as_str().unwrap_or("none") == form
    });
}

#[test]
fn a_note_being_written_keeps_every_key_typed_while_the_table_plays_on() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Moment {
        mut owner,
        mut gm,
        mut garrow,
        mut maren,
        seat,
        _folder,
        ..
    } = Moment::opening("1920x1080");
    composer_has(&seat, "say");
    seat.presses_in_composer(PASS);
    seat.presses_in_composer("journal:write");
    seat.types("journal:note:0", "wheel");
    seat.takes_up_note(0);
    let mut text = String::new();
    // Each change comes with a word typed while it does, and one once it is there.
    let mut writes = |across: &str, form: &str, change: &mut (dyn FnMut() + Send)| {
        std::thread::scope(|threads| {
            let changing = threads.spawn(change);
            seat.types_on("lied ");
            changing.join().unwrap();
        });
        composer_has(&seat, form);
        seat.types_on("now ");
        text.push_str("lied now ");
        seat.writes_on_in_the_note(0, &format!("{text}wheel"), across);
    };

    // The owner has had their say, and the next beat opens while they write.
    seat.activates(SEND);
    writes("the say had", "had", &mut || {});
    writes("the next beat's opening", "say", &mut || {
        says(&mut garrow, 1, json!({"pass": true}));
        says(&mut maren, 1, json!({"pass": true}));
        opens(&mut gm, 2, "The wheel stops.");
    });

    // The GM asks about their attempt, and hears the answer.
    seat.presses_in_composer(ATTEMPT);
    seat.types(ATTEMPT_WORDS, "Climbs to the loft");
    seat.takes_up_note(0);
    seat.activates(SEND);
    writes("the attempt had", "had", &mut || {});
    writes("the GM's question", "clarification", &mut || {
        says(&mut garrow, 2, json!({"pass": true}));
        says(&mut maren, 2, json!({"pass": true}));
        acts(
            &mut gm,
            "ask_about_attempt",
            json!({"beat": 2, "pc": "Ilse Varrow", "words": "Quietly?"}),
        );
    });
    seat.presses_in_composer(ANSWER);
    seat.types(ANSWER, "Quietly");
    seat.takes_up_note(0);
    seat.activates(SEND);
    writes("the answer", "had", &mut || {});

    // A check waits for their roll, and the scene ends.
    writes("a check", "check", &mut || {
        acts(
            &mut gm,
            "call_check",
            json!({"beat": 2, "pc": "Ilse Varrow", "difficulty": "uncertain", "risk": HER_RISK}),
        );
    });
    writes("the scene's end", "none", &mut || {
        owner.types("/stop");
        owner.sees("The party stops here.");
    });
}

#[test]
fn a_note_being_written_keeps_every_key_typed_as_the_window_s_look_and_size_change() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // In the smallest window, which F11 leaves its size, a larger text folds the journal: it
    // then stands open over the conversation with the note being written.
    let looks = ["theme-light", "text-larger", "theme-dark", "text-smaller"];
    let screens = ["F11", "F11"];
    for (size, changes) in [
        ("1280x720", looks.to_vec()),
        ("1920x1080", [&screens[..], &looks].concat()),
    ] {
        let moment = Moment::opening(size);
        let seat = &moment.seat;
        composer_has(seat, "say");
        seat.presses_in_composer("journal:write");
        seat.types("journal:note:0", "wheel");
        seat.takes_up_note(0);
        let mut text = String::new();
        let mut folds = 0;
        for change in changes {
            let changed = seat.changes(change);
            folds += usize::from(journal_layout(&changed)["folded"] == true);
            seat.types_on("lied ");
            text.push_str("lied ");
            seat.writes_on_in_the_note(0, &format!("{text}wheel"), &format!("{change} at {size}"));
        }
        // Deleted, the note leaves the focus to its line's "Undo", which keeps it too.
        seat.presses_on_note(0, "delete");
        assert!(note_texts(&seat.looks("text-larger")).is_empty());
        let undone = seat.keys("Enter");
        assert_eq!(note_texts(&undone), [format!("{text}wheel")], "{size}");
        // So does the line that starts a note, pressed and let go elsewhere, so that it has
        // the focus and starts none.
        let pressed = seat.ask(&json!({"op": "drag", "revision": undone["revision"],
                                       "component": "journal:write", "button": "left",
                                       "x": 0.0, "y": -100.0}));
        assert_eq!(pressed["status"], "dragged", "{pressed:#}");
        for response in [seat.settled(), seat.looks("text-smaller")] {
            let focus = &response["observation"]["composer"]["focus"];
            assert_eq!(focus, "journal:write", "{size}");
            assert_eq!(notes(&response).len(), 1, "{size}");
        }
        let begun = seat.keys("Enter");
        assert_eq!(note_texts(&begun)[1..], [""], "{size}");
        assert_eq!(folds, if size == "1280x720" { 2 } else { 0 }, "{size}");
    }
}

#[test]
fn each_field_of_the_say_keeps_its_caret_as_the_window_s_look_and_size_change() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // In the smallest window a larger text folds the sitting panel, which is then opened and
    // shut again for each change.
    let looks = ["theme-light", "text-larger", "theme-dark", "text-smaller"];
    let screens = ["F11", "F11"];
    for (size, changes) in [
        ("1280x720", looks.to_vec()),
        ("1920x1080", [&screens[..], &looks].concat()),
    ] {
        let moment = Moment::opening(size);
        let seat = &moment.seat;
        composer_has(seat, "say");
        seat.presses_in_composer(ATTEMPT);
        for (field, part) in [
            (WORDS, "words"),
            (ATTEMPT_WORDS, "attempt"),
            (HIDDEN_WORDS, "hidden"),
        ] {
            seat.presses_in_composer(field);
            seat.types(field, "wheel");
            seat.keys("Home");
            let mut text = String::new();
            for (count, change) in changes.iter().enumerate() {
                seat.changes(change);
                // Never the same twice, so that a caret back at the start shows.
                seat.types_on(&format!("{count} "));
                text.push_str(&format!("{count} "));
                let composer = seat.composer();
                let across = format!("{part}, {change} at {size}");
                assert_eq!(composer["focus"], field, "{across}");
                assert_eq!(composer[part], format!("{text}wheel"), "{across}");
            }
        }
    }
}

#[test]
fn a_note_has_its_caret_back_where_it_was_after_the_look_or_the_size_changes_under_a_selection() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Each group of changes stands under one selection, and together they leave the window as
    // it was, for the next way of ending one.
    let looks: [&[&str]; 3] = [
        &["theme-light"],
        &["text-larger"],
        &["theme-dark", "text-smaller"],
    ];
    let screens: [&[&str]; 2] = [&["F11"], &["F11"]];
    // In the smallest window a larger text folds the journal, as in the test above.
    for (size, groups) in [
        ("1280x720", looks.to_vec()),
        ("1920x1080", [&looks[..], &screens].concat()),
    ] {
        let moment = Moment::opening(size);
        let seat = &moment.seat;
        composer_has(seat, "say");
        seat.presses_in_composer("journal:write");
        seat.types("journal:note:0", "wheel");
        seat.takes_up_note(0);
        let ends: [(&str, &dyn Fn() -> Value); 3] = [
            ("Keeping", &|| seat.presses_in_composer("selection:keep")),
            ("Copying", &|| {
                let copied = seat.presses_in_composer("selection:copy");
                assert!(selection(&copied)["copied"].is_object(), "{copied:#}");
                seat.keys("Escape")
            }),
            ("Escape", &|| seat.keys("Escape")),
        ];
        let mut text = String::new();
        let mut folds = 0;
        for (doing, ends) in ends {
            for group in &groups {
                let across = format!("{doing} after {group:?} at {size}");
                let words = selection(&seat.selects_words(1))["words"].clone();
                for change in *group {
                    let changed = seat.changes(change);
                    folds += usize::from(journal_layout(&changed)["folded"] == true);
                    assert_eq!(selection(&changed)["words"], words, "{across}");
                }
                assert!(selection(&ends())["entry"].is_null(), "{across}");
                seat.types_on("lied ");
                text.push_str("lied ");
                seat.writes_on_in_the_note(0, &format!("{text}wheel"), &across);
            }
        }
        // Folded at the larger text, in both themes, for each way of ending a selection.
        assert_eq!(folds, if size == "1280x720" { 6 } else { 0 }, "{size}");
    }
}

#[test]
fn a_note_of_one_line_that_larger_text_wraps_shows_whole_without_another_input() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let moment = Moment::opening("1920x1080");
    let seat = &moment.seat;
    composer_has(seat, "say");
    let height = |response: &Value| rect(&journal_layout(response)["notes"][0]["at"])[3];
    // As many words as one line takes.
    seat.presses_in_composer("journal:write");
    let line = height(&seat.types("journal:note:0", "so"));
    let wrapped = (0..40).any(|_| height(&seat.types("journal:note:0", " so")) > line);
    assert!(wrapped, "Forty words more took no second line");
    for _ in 0..3 {
        seat.keys("Backspace");
    }
    seat.presses_in_composer(WORDS);
    assert_eq!(height(&seat.settled()), line);

    let larger = seat.looks("text-larger");
    assert!(
        height(&larger) > 1.5 * line,
        "The note shows both its lines"
    );
    seat.advances(30);
    assert_eq!(height(&seat.settled()), height(&larger));
}

#[test]
fn a_selection_made_from_a_note_gives_it_back_the_keys_after_the_next_beat_opens() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::opening("1920x1080");
    let seat = &moment.seat;
    composer_has(seat, "say");
    seat.presses_in_composer(PASS);
    seat.presses_in_composer(SEND);
    composer_has(seat, "had");
    seat.presses_in_composer("journal:write");
    seat.types("journal:note:0", "wheel");
    seat.takes_up_note(0);
    let selected = seat.settled();
    let words = words_at(&selected, 1);
    let end = words[2];
    let selected = seat.drags(1, 0, (end[0] + end[2] - 1.0, end[1] + end[3] / 2.0));
    let held = selection(&selected)["words"].clone();
    assert!(held.is_string(), "{selected:#}");

    says(&mut moment.garrow, 1, json!({"pass": true}));
    says(&mut moment.maren, 1, json!({"pass": true}));
    opens(&mut moment.gm, 2, "The wheel stops.");
    composer_has(seat, "say");
    seat.types_on("x");
    let opened = seat.settled();
    assert_eq!(selection(&opened)["words"], held, "The selection stands");
    assert_eq!(note_texts(&opened), ["wheel"]);
    seat.keys("Escape");
    seat.types_on("lied ");
    seat.writes_on_in_the_note(0, "lied wheel", "a beat opening under a selection");

    // The note deleted, its line's "Undo" keeps the focus as the GM's question comes.
    seat.presses_in_composer(ATTEMPT);
    seat.types(ATTEMPT_WORDS, "Climbs to the loft");
    seat.presses_in_composer("journal:note:0");
    seat.presses_on_note(0, "delete");
    seat.presses_in_composer(SEND);
    composer_has(seat, "had");
    says(&mut moment.garrow, 2, json!({"pass": true}));
    says(&mut moment.maren, 2, json!({"pass": true}));
    acts(
        &mut moment.gm,
        "ask_about_attempt",
        json!({"beat": 2, "pc": "Ilse Varrow", "words": "Quietly?"}),
    );
    composer_has(seat, "clarification");
    let undone = seat.keys("Enter");
    assert_eq!(note_texts(&undone), ["lied wheel"]);
}

/// Take the window's picture as `name` with the folded journal open over the conversation,
/// in the dark theme and in the light, and leave it dark and open. Escape shuts the panel
/// that changes the theme, and the journal with it, so the ribbon opens it again.
fn journal_open_in_both_themes(seat: &Seat, pictures: &Path, name: &str) {
    std::fs::create_dir_all(pictures).unwrap();
    let reopen = || {
        seat.keys("Escape");
        let opened = seat.presses_in_composer("journal:ribbon");
        assert_eq!(journal_layout(&opened)["open"], true);
    };
    seat.captures(&pictures.join(format!("{name}-dark-3072x1728.png")));
    seat.looks("theme-light");
    reopen();
    seat.captures(&pictures.join(format!("{name}-light-3072x1728.png")));
    seat.looks("theme-dark");
    reopen();
}

/// Put a tap between the window and the table: a program for the console to open in place of
/// the one it opened before, which gives the window its launch file with the tap's socket for
/// the table's. The tap passes on everything each way, but not that a waiting window has
/// gone, so a tapped window is not one to close. What the window has sent through it.
fn tapped(data: &Path, socket: &Path) -> Arc<Mutex<Vec<u8>>> {
    let tap = data.join("tap.sock");
    let table = data.join("campaign-unfolded/free-play.sock");
    support::install_script(
        &data.join("window-program"),
        &format!(
            "#!/usr/bin/env bash\nset -e\nsed 's#{}#{}#' \"$2\" > '{launch}'\n\
             exec env -u DISPLAY -u WAYLAND_DISPLAY '{}' --launch '{launch}' \
             --agent-seat --seat-size 1280x720 --socket '{}'\n",
            table.display(),
            tap.display(),
            env!("CARGO_BIN_EXE_campaign-window"),
            socket.display(),
            launch = data.join("tapped.window").display(),
        ),
    );
    let listener = UnixListener::bind(&tap).unwrap();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let kept = sent.clone();
    std::thread::spawn(move || {
        for window in listener.incoming() {
            let (Ok(mut window), Ok(mut table)) = (window, UnixStream::connect(&table)) else {
                return;
            };
            let (mut answers, mut answered) =
                (table.try_clone().unwrap(), window.try_clone().unwrap());
            std::thread::spawn(move || {
                let _ = std::io::copy(&mut answers, &mut answered);
                let _ = answered.shutdown(Shutdown::Write);
            });
            let kept = kept.clone();
            std::thread::spawn(move || {
                let mut chunk = [0; 4096];
                while let Ok(read) = window.read(&mut chunk) {
                    if read == 0 {
                        break;
                    }
                    kept.lock().unwrap().extend_from_slice(&chunk[..read]);
                    if table.write_all(&chunk[..read]).is_err() {
                        break;
                    }
                }
                // The window ends its side once it has asked, and still reads the answer.
                let _ = table.shutdown(Shutdown::Write);
            });
        }
    });
    sent
}

#[test]
fn a_note_is_the_owners_alone_and_each_character_keeps_their_own() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Moment {
        mut owner,
        data,
        socket,
        mut gm,
        garrow,
        mut maren,
        seat,
        pictures,
        _folder,
        ..
    } = Moment::rebuilt("1280x720");
    // The window opens again with a tap on what it asks the table.
    seat.closes(&mut owner);
    let untapped = std::fs::read_to_string(data.join("window-program")).unwrap();
    let sent = tapped(&data, &socket);
    let seat = Seat::opened(&mut owner, &data, &socket);
    let first = seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    // A phrase planted in a note of the owner's own, beside an entry kept from Maren.
    let planted = "the lantern under the quern is the signal for the barge";
    let count = notes(&first).len();
    seat.presses_in_composer("journal:write");
    let note = format!("journal:note:{count}");
    let written = seat.types(&note, planted);
    assert_eq!(notes(&written)[count]["text"], planted);
    let marens = by_entry(&written["observation"])
        .iter()
        .rposition(|item| item["speaker"] == "Maren Esk" && item["kind"] == "words")
        .unwrap();
    seat.keeps(marens);
    // The owner has Ilse's say from the window, which follows the table meanwhile.
    let ilses = "Then I sit up by the door.";
    seat.presses_in_composer(WORDS);
    seat.types(WORDS, ilses);
    seat.presses_in_composer(PASS);
    seat.activates(SEND);
    seat.until("Ilse's say", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Ilse Varrow (circle): pass, private")
    });
    // Words a seat said, which the store holds: the search that finds nothing of the
    // planted phrase finds these.
    let said = "Then we sleep in the barn, and no one crosses that yard tonight.";
    std::thread::sleep(Duration::from_millis(500));
    let settled = seat.settled();

    // No seat's view holds it, nor the window's stream, nor any file the table or the
    // window keeps but the journal: the store, the table's record and logs, the window's
    // log, the drafts and the reading place.
    for (who, context) in [
        ("The GM", context(&mut gm)),
        ("Maren", context(&mut maren)),
        ("The window's stream", stream_text(&settled["observation"])),
    ] {
        assert!(
            !holds(&context, planted),
            "{who} holds the note:\n{context}"
        );
    }
    // No request the window made holds it, though the tap heard the window join, follow the
    // table and send Ilse's say.
    let requests = String::from_utf8(sent.lock().unwrap().clone()).unwrap();
    let asked: Vec<Value> = requests
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    for op in ["join", "context", "follow", "say"] {
        assert!(
            asked.iter().any(|request| request["op"] == op),
            "The tap heard no {op}:\n{requests}"
        );
    }
    assert!(holds(&requests, ilses), "{requests}");
    assert!(
        !holds(&requests, planted),
        "A request holds the note:\n{requests}"
    );
    // Nor do the owner's reports of the table, each shown to report it: one holds what the
    // seats said, and the other the calls they made.
    for (flag, told) in [("--beats", ilses), ("--waits", "narrate_outcome")] {
        let report = support::free::reports(&data, flag);
        assert!(holds(&report, told), "{flag} tells nothing:\n{report}");
        assert!(
            !holds(&report, planted),
            "A report holds the note:\n{report}"
        );
    }
    let journal_path = journal_file(&data);
    let mut searched = Vec::new();
    let mut found_said = false;
    let mut folders = vec![data.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            if !path.is_file()
                || path == journal_path
                || path.extension().is_some_and(|e| e == "png")
            {
                continue;
            }
            let bytes = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
            assert!(!holds(&bytes, planted), "{} holds the note", path.display());
            found_said |= holds(&bytes, said);
            searched.push(path);
        }
    }
    assert!(
        searched
            .iter()
            .any(|path| path.ends_with("campaign-unfolded/free-play.window.log")),
        "The window's log was searched: {searched:#?}"
    );
    assert!(
        found_said,
        "The same search finds the seats' own words: {searched:#?}"
    );
    let kept = String::from_utf8_lossy(&std::fs::read(&journal_path).unwrap()).into_owned();
    assert!(
        holds(&kept, planted),
        "The same search finds it in the journal"
    );

    // Garrow's window, once the owner sits in his seat, shows none of Ilse's notes.
    support::free::ends(garrow);
    owner.until_seats("no session holds it yet");
    owner.types("/take-back garrow");
    owner.sees("You now play Garrow Teague at this console.");
    seat.until("that the seat is no longer its", |response| {
        response["observation"]["state"] == "not yours"
    });
    seat.quits();
    support::install_script(&data.join("window-program"), &untapped);
    let seat = Seat::opened_as(&mut owner, &data, &socket, "Garrow Teague");
    let his = seat.until("Garrow's journal", |response| {
        response["observation"]["journal"]["plays"] == "Garrow Teague"
    });
    assert_eq!(
        notes(&his),
        Vec::<Value>::new(),
        "Ilse's notes are not shown as Garrow's"
    );
    seat.captures(&pictures.join("garrows-journal-1280x720.png"));
    let his_own = "the miller owes me a debt";
    seat.presses_in_composer("journal:write");
    seat.types("journal:note:0", his_own);
    seat.closes_as(&mut owner, "Garrow Teague");

    // Back to Ilse, whose notes are hers alone.
    owner.types("/sit ilse");
    owner.sees("You now play Ilse Varrow at this console.");
    let seat = Seat::opened(&mut owner, &data, &socket);
    let hers = seat.until("Ilse's journal", |response| {
        response["observation"]["journal"]["count"] == count + 2
    });
    let texts: Vec<Value> = notes(&hers)
        .iter()
        .map(|note| note["text"].clone())
        .collect();
    assert!(texts.contains(&json!(planted)), "{texts:#?}");
    assert!(
        !texts.contains(&json!(his_own)),
        "Garrow's note is not shown as Ilse's"
    );
}

/// The last item of a report's stream.
fn last_entry(report: &Value) -> Value {
    report["stream"]
        .as_array()
        .and_then(|stream| stream.last())
        .cloned()
        .unwrap_or(Value::Null)
}

/// The window's composer in `response`, with focus set aside: what the owner typed and chose.
fn drafted(response: &Value) -> Value {
    let mut composer = response["observation"]["composer"].clone();
    composer["focus"] = Value::Null;
    composer
}

#[test]
fn the_owner_asks_the_gm_from_the_window_before_and_after_the_say_and_the_table_refuses_a_fourth_question()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1280x720");
    moment.seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    // The say's draft: words and a pass.
    let words = "Then I keep watch on the stair";
    moment.seat.types(WORDS, words);
    let say = moment.seat.presses_in_composer(PASS);
    assert_eq!(
        say["observation"]["composer"]["ask"],
        "Ask the GM a question"
    );
    assert_eq!(say["observation"]["composer"]["switch"], "Ctrl+G");

    // The owner turns the composer to a question, with who will see it, the count of three
    // and the way back to the say. Nothing in the form chooses who sees it.
    let asking = moment.seat.presses_in_composer(ASK);
    let composer = &asking["observation"]["composer"];
    assert_eq!(composer["form"], "question", "{composer:#}");
    assert_eq!(composer["title"], "Ask the GM");
    assert_eq!(composer["plays"], "Ilse Varrow");
    assert_eq!(composer["beat"], 4);
    assert_eq!(
        composer["label"],
        "Your question \u{b7} only you and the GM will see it"
    );
    assert!(composer["for"].is_null(), "{composer:#}");
    assert_eq!(
        asking["table"]["composer"]["texts"],
        json!([
            "Ask the GM",
            "Ilse Varrow \u{b7} beat 4",
            "YOUR QUESTION \u{b7} ONLY YOU AND THE GM WILL SEE IT",
            "Back to your say",
            "Ctrl+G",
            "Write your question for the GM.",
            "0 of 3 asked this beat",
            "Ask the GM"
        ]),
        "One way to ask"
    );
    assert_eq!(composer["count"], "0 of 3 asked this beat");
    assert_eq!(composer["back"], "Back to your say");
    assert_eq!(
        composer["focus"], QUESTION,
        "The question's field has focus"
    );
    assert_eq!(
        composer["waits"],
        json!([]),
        "The stream shows what the table waits for"
    );
    let question = "Does Ilse know whose weight that is on the loft boards";
    let typed = moment.seat.types(QUESTION, question);
    assert_eq!(typed["observation"]["composer"]["words"], question);

    // Back to the say, and to the question again: each draft as it was, and both kept.
    let back = moment.seat.presses_in_composer(BACK);
    assert_eq!(back["observation"]["composer"]["form"], "say");
    assert_eq!(
        drafted(&back),
        drafted(&say),
        "The say's draft is unchanged after a question and back"
    );
    let again = moment.seat.presses_in_composer(ASK);
    assert_eq!(
        drafted(&again),
        drafted(&typed),
        "The question's draft is unchanged after the say and back"
    );
    let drafts = moment.data.join("campaign-unfolded/free-play.drafts");
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&drafts).unwrap()).unwrap();
    assert_eq!(kept["Ilse Varrow"]["say"]["words"], words);
    assert_eq!(kept["Ilse Varrow"]["question"]["words"], question);

    // Sent with the send control.
    assert_eq!(again["observation"]["composer"]["ready"], true);
    moment
        .seat
        .captures(&moment.picture("asking-the-gm-1280x720.png"));
    moment.seat.activates(SEND);
    let asked = moment.seat.until("the question", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Ilse Varrow (circle): question, private")
    });
    let entry = last_entry(&asked["observation"]);
    assert_eq!(
        entry["sees"],
        json!(["you", "the GM"]),
        "Shown with who sees it"
    );
    assert!(
        holds(entry["text"].as_str().unwrap(), question),
        "{entry:#}"
    );
    let composer = moment.seat.composer();
    assert_eq!(composer["form"], "question", "The form stays for the next");
    assert_eq!(composer["words"], "", "The question's draft is spent");
    assert_eq!(composer["count"], "1 of 3 asked this beat");
    assert!(
        holds(&context(&mut moment.gm), question),
        "The GM is asked the question"
    );
    for (seat, context) in [
        ("Garrow", context(&mut moment.garrow)),
        ("Maren", context(&mut moment.maren)),
    ] {
        assert!(
            !holds(&context, question),
            "{seat} sees Ilse's question:\n{context}"
        );
    }

    // The GM's answer shows with its kind and who sees it, as the question did.
    // Ilse asked the scene's first question at the console in beat 3.
    let told = "Nobody you know: the miller keeps no hand who would climb up there at night.";
    acts(
        &mut moment.gm,
        "answer_question",
        json!({"question": 2, "kind": "can_tell", "words": told}),
    );
    let answered = moment.seat.until("the GM's answer", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("The GM (hexagon): answer, private")
    });
    let entry = last_entry(&answered["observation"]);
    assert_eq!(entry["label"], "What Ilse Varrow can tell");
    assert_eq!(entry["sees"], json!(["you", "the GM"]));
    assert_eq!(entry["text"], told);
    let pictured = moment.picture("the-gm-answers-1280x720.png");
    let picture = moment.seat.pictured(&pictured);
    let light = moment.seat.looks("theme-light");
    assert_eq!(light["observation"]["composer"]["form"], "question");
    let light_picture = moment
        .seat
        .pictured(&moment.picture("the-gm-answers-light-1280x720.png"));
    assert!(picture != light_picture, "The light theme is drawn");
    moment.seat.looks("theme-dark");

    // The say, sent from its form, as it was drafted.
    moment.seat.presses_in_composer(BACK);
    moment.seat.activates(SEND);
    let had = moment.seat.until("the say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    let composer = &had["observation"]["composer"];
    assert_eq!(
        composer["ask"], "Ask the GM a question",
        "After the say the composer still offers a question"
    );
    assert!(holds(&context(&mut moment.garrow), words));

    // Two more questions after the say, each answered with its kind.
    let asking = moment.seat.presses_in_composer(ASK);
    assert_eq!(
        asking["observation"]["composer"]["count"],
        "1 of 3 asked this beat"
    );
    assert_eq!(
        asking["observation"]["composer"]["waits"],
        json!(["Waiting for the others."]),
        "Once the say is had, the question shows what the table waits for"
    );
    for (number, question, kind, told, label) in [
        (
            3,
            "Can I reach the loft ladder before Odile does",
            "would_have_to_try",
            "You would have to try: she stands nearer to it.",
            "Ilse Varrow would have to try",
        ),
        (
            4,
            "Can I hear who is up there from the yard",
            "cannot_be_done",
            "Not over the wheel and the rain.",
            "It cannot be done",
        ),
    ] {
        moment.seat.types(QUESTION, question);
        moment.seat.activates(SEND);
        moment.seat.until("the next question", |response| {
            entries(&response["observation"]).last().map(String::as_str)
                == Some("Ilse Varrow (circle): question, private")
        });
        assert!(
            !holds(&context(&mut moment.garrow), question),
            "Garrow sees Ilse's question"
        );
        acts(
            &mut moment.gm,
            "answer_question",
            json!({"question": number, "kind": kind, "words": told}),
        );
        let answered = moment.seat.until("the GM's answer", |response| {
            entries(&response["observation"]).last().map(String::as_str)
                == Some("The GM (hexagon): answer, private")
        });
        assert_eq!(last_entry(&answered["observation"])["label"], label);
    }
    assert_eq!(moment.seat.composer()["count"], "3 of 3 asked this beat");

    // A fourth is sent, and the table's refusal stands in its own words; the draft stays.
    let fourth = "Is the hatch to the loft barred";
    moment.seat.types(QUESTION, fourth);
    moment.seat.activates(SEND);
    let refused = moment.seat.until("the table's refusal", |response| {
        !response["observation"]["composer"]["refusal"].is_null()
    });
    let composer = &refused["observation"]["composer"];
    let words = "You have asked the GM 3 questions in beat 4, as many as a PC may ask in a beat. \
                 Ask again once beat 5 opens.";
    assert_eq!(composer["refusal"], words);
    assert_eq!(composer["status"], words, "Shown under the question");
    assert_eq!(composer["words"], fourth, "The draft stays");
    assert!(!holds(&stream_text(&refused["observation"]), fourth));
    assert!(
        !holds(&context(&mut moment.gm), fourth),
        "Nothing was asked"
    );
    moment
        .seat
        .captures(&moment.picture("a-fourth-question-refused-1280x720.png"));
    let _ = &mut moment.owner;
}

#[test]
fn from_the_owner_s_say_to_the_next_beat_the_window_waits_for_the_others_and_nothing_else_changes()
{
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::played("3072x1728", |owner, gm, garrow, _maren| {
        opens(gm, 1, MILL);
        says(garrow, 1, json!({"attempt": "Tries the barred door."}));
        owner_says(owner, 1, &format!("/attempt {HER_ATTEMPT}"));
    });
    let settled = |seat: &Seat| {
        std::thread::sleep(Duration::from_millis(500));
        seat.until("what the table told it", |_| true)["observation"].clone()
    };
    moment.seat.until("Ilse's say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    let had = settled(&moment.seat);
    assert_eq!(
        had["composer"],
        json!({"form": "had", "title": "You have had your say", "plays": "Ilse Varrow", "beat": 1,
            "line": "One say each beat: your next is in beat 2.",
            "waits": ["Waiting for the others."], "ask": "Ask the GM a question",
            "switch": "Ctrl+G"})
    );
    assert_eq!(had["waiting"], json!(["Waiting for the others."]));
    let rail = |observation: &Value| -> Vec<String> {
        let cards = observation["rail"].as_array().unwrap();
        cards
            .iter()
            .map(|card| card["status"].as_str().unwrap().to_owned())
            .collect()
    };
    let said = "has had their say";
    assert_eq!(rail(&had), ["opened beat 1", said, said, "say owed"]);
    moment
        .seat
        .captures(&moment.picture("waiting-for-the-others-dark-3072x1728.png"));
    moment.seat.looks("theme-light");
    moment
        .seat
        .captures(&moment.picture("waiting-for-the-others-light-3072x1728.png"));
    moment.seat.looks("theme-dark");

    // The last say changes Maren's card, and nothing else of what waits.
    says(&mut moment.maren, 1, json!({"pass": true}));
    moment.seat.until("Maren's card", |response| {
        rail(&response["observation"])[3] == said
    });
    let resolving = settled(&moment.seat);
    assert_eq!(rail(&resolving), ["opened beat 1", said, said, said]);
    let but_her_card = |observation: &Value| {
        let mut rest = observation.clone();
        rest["rail"].as_array_mut().unwrap().truncate(3);
        rest
    };
    assert_eq!(but_her_card(&resolving), but_her_card(&had));
    let pictured = moment
        .seat
        .captures(&moment.picture("the-others-resolved-before-3072x1728.png"));

    // The GM works through Garrow's attempt, and answers him.
    let garrows = |more: Value| {
        let mut arguments = json!({"beat": 1, "pc": "Garrow Teague"});
        for (name, value) in more.as_object().unwrap() {
            arguments[name] = value.clone();
        }
        arguments
    };
    acts(
        &mut moment.garrow,
        "ask_gm",
        json!({"beat": 1, "words": "Is the bar new?"}),
    );
    acts(
        &mut moment.gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": "New oak."}),
    );
    acts(
        &mut moment.gm,
        "ask_about_attempt",
        garrows(json!({"words": "Break it, or ease it?"})),
    );
    acts(
        &mut moment.garrow,
        "answer_gm",
        json!({"beat": 1, "words": "Ease it."}),
    );
    acts(
        &mut moment.gm,
        "call_check",
        garrows(json!({"difficulty": "likely", "risk": "It creaks."})),
    );
    acts(&mut moment.garrow, "roll_dice", json!({"beat": 1}));
    assert_eq!(settled(&moment.seat), resolving);
    assert!(
        moment
            .seat
            .captures(&moment.picture("the-others-resolved-after-3072x1728.png"))
            == pictured,
        "What the others did is in the window's picture"
    );

    // Once her own attempt is resolved the next beat waits for the GM: the outcomes are told,
    // and the composer and the rail are what they were.
    follows(&mut moment.gm, 1, "Garrow Teague", "The bar lifts.");
    follows(&mut moment.gm, 1, "Ilse Varrow", "She sees the yard whole.");
    moment
        .seat
        .until("what follows Ilse's attempt", |response| {
            stream_text(&response["observation"]).contains("She sees the yard whole.")
        });
    let next_waits = settled(&moment.seat);
    for part in ["composer", "waiting", "rail"] {
        assert_eq!(next_waits[part], resolving[part], "{part}");
    }
    opens(&mut moment.gm, 2, "A shutter bangs.");
    moment.seat.until("beat 2", |response| {
        response["observation"]["composer"]["form"] == "say"
            && response["observation"]["rail"][0]["status"] == "opened beat 2"
    });
    let _ = &mut moment.owner;
}

#[test]
fn the_owner_asks_the_gm_from_the_window_after_the_last_say_until_the_next_beat_opens() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::opening("1280x720");
    let seat = &moment.seat;
    let shows = |form: &str| {
        seat.until(form, |response| {
            response["observation"]["composer"]["form"] == form
        })
    };
    let answered = |gm: &mut Agent, number: u64| {
        acts(
            gm,
            "answer_question",
            json!({"question": number, "kind": "can_tell", "words": "As you think."}),
        );
        seat.until("the GM's answer", |response| {
            entries(&response["observation"]).last().map(String::as_str)
                == Some("The GM (hexagon): answer, private")
        });
    };
    shows("say");
    seat.presses_in_composer(ATTEMPT);
    seat.types(ATTEMPT_WORDS, "Climbs to the loft");
    seat.activates(SEND);
    shows("had");
    says(&mut moment.garrow, 1, json!({"pass": true}));
    says(&mut moment.maren, 1, json!({"pass": true}));
    seat.until("the last say", |response| {
        let rail = response["observation"]["rail"].as_array().unwrap();
        rail[1..]
            .iter()
            .all(|card| card["status"] == "has had their say")
    });

    // While the GM resolves, the owner writes a question. The GM's clarification leaves it its
    // place, its focus and the keys that follow.
    seat.presses_in_composer(ASK);
    seat.types(QUESTION, "Is the loft");
    acts(
        &mut moment.gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Ilse Varrow", "words": "Quietly?"}),
    );
    seat.until("the way back to the answer", |response| {
        response["observation"]["composer"]["back"] == "Back to your answer"
    });
    let typed = seat.types(QUESTION, " dark");
    assert_eq!(
        typed["observation"]["composer"]["words"],
        "Is the loft dark"
    );
    seat.captures(&moment.picture("asking-beside-a-clarification-1280x720.png"));
    seat.activates(SEND);
    seat.until("the question asked", |response| {
        response["observation"]["composer"]["count"] == "1 of 3 asked this beat"
    });
    answered(&mut moment.gm, 1);
    let back = seat.presses_in_composer(BACK);
    let composer = &back["observation"]["composer"];
    assert_eq!(composer["form"], "clarification", "{composer:#}");
    assert_eq!(composer["focus"], ANSWER);
    assert_eq!(composer["words"], "", "No key of the question is in it");
    assert_eq!(composer["ask"], "Ask the GM a question");
    seat.captures(&moment.picture("a-clarification-offers-a-question-1280x720.png"));
    let asking = seat.presses_in_composer(ASK);
    assert_eq!(asking["observation"]["composer"]["form"], "question");
    seat.presses_in_composer(BACK);
    seat.types(ANSWER, "Quietly");
    seat.activates(SEND);
    shows("had");

    // While the check waits for her, the composer offers a question, and the tray her roll.
    acts(
        &mut moment.gm,
        "call_check",
        json!({"beat": 1, "pc": "Ilse Varrow", "difficulty": "uncertain", "risk": HER_RISK}),
    );
    shows("check");
    seat.presses_in_composer(ASK);
    seat.types(QUESTION, "Does the ladder creak");
    seat.activates(SEND);
    seat.until("the question asked", |response| {
        response["observation"]["composer"]["count"] == "2 of 3 asked this beat"
    });
    answered(&mut moment.gm, 2);
    let back = seat.presses_in_composer(BACK);
    assert_eq!(back["observation"]["composer"]["form"], "check");
    seat.activates(ROLL);
    seat.until("the roll", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    follows(&mut moment.gm, 1, "Ilse Varrow", "The ladder holds.");
    seat.until("the next beat to wait", |response| {
        entries(&response["observation"])
            .last()
            .is_some_and(|entry| entry.starts_with("The GM"))
    });

    // While the next beat waits, a question belongs to the beat the owner last saw open.
    let asking = seat.presses_in_composer(ASK);
    let composer = &asking["observation"]["composer"];
    assert_eq!(composer["form"], "question", "{composer:#}");
    assert_eq!(composer["beat"], 1);
    assert_eq!(composer["count"], "2 of 3 asked this beat");
    seat.types(QUESTION, "Who sleeps up here");
    seat.captures(&moment.picture("asking-while-the-next-beat-waits-1280x720.png"));
    seat.activates(SEND);
    seat.until("the question asked", |response| {
        response["observation"]["composer"]["count"] == "3 of 3 asked this beat"
    });
    answered(&mut moment.gm, 3);

    // The next beat opens on a question being written: it stays, and the say keeps no key.
    seat.types(QUESTION, "Is it");
    opens(&mut moment.gm, 2, "A lamp gutters.");
    seat.until("beat 2", |response| {
        response["observation"]["composer"]["count"] == "0 of 3 asked this beat"
    });
    let typed = seat.types(QUESTION, " warm");
    let composer = &typed["observation"]["composer"];
    assert_eq!(composer["words"], "Is it warm");
    assert_eq!(composer["beat"], 2);
    let back = seat.presses_in_composer(BACK);
    let composer = &back["observation"]["composer"];
    assert_eq!(composer["form"], "say");
    assert_eq!(composer["words"], "");
    let _ = &mut moment.owner;
}

#[test]
fn the_owner_answers_the_gms_clarification_from_the_window_and_withdraws_a_later_attempt() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::opening("1280x720");
    let seat = &moment.seat;
    seat.until("the say's form", |response| {
        response["observation"]["composer"]["form"] == "say"
    });
    let attempt = "Climbs to the loft";
    seat.presses_in_composer(ATTEMPT);
    seat.types(ATTEMPT_WORDS, attempt);
    seat.activates(SEND);
    seat.until("the say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    says(&mut moment.garrow, 1, json!({"pass": true}));
    says(&mut moment.maren, 1, json!({"pass": true}));

    // The GM asks about Ilse's attempt: the composer takes the answer, with the withdrawal.
    // A character no shipped face holds shows as a replacement, as in the stream.
    let asks = "Quietly, or calling out as you go? \u{1F56F}";
    acts(
        &mut moment.gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Ilse Varrow", "words": asks}),
    );
    let asked = seat.until("the GM's clarification", |response| {
        response["observation"]["composer"]["form"] == "clarification"
    });
    let composer = &asked["observation"]["composer"];
    assert_eq!(composer["title"], "The GM asks about your attempt");
    assert_eq!(composer["asks"], asks);
    assert_eq!(composer["attempt"], attempt);
    assert_eq!(composer["withdraw"], "Withdraw the attempt");
    assert_eq!(composer["send"], "Answer");
    assert_eq!(composer["focus"], ANSWER, "The answer's field has focus");
    let drawn: Vec<&str> = asked["table"]["composer"]["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|text| text.as_str().unwrap())
        .collect();
    assert!(
        drawn
            .iter()
            .any(|text| text.contains("Quietly, or calling out as you go? ")),
        "The composer draws the GM's words: {drawn:?}"
    );
    for text in &drawn {
        assert!(
            text.chars()
                .all(|c| c.is_whitespace() || campaign_window::faces::held(c)),
            "Every character the composer draws is one a shipped face holds: {text:?}"
        );
    }
    assert_eq!(composer["ready"], false);
    assert_eq!(
        asked["observation"]["asked"],
        Value::Null,
        "The window takes it"
    );
    assert_eq!(
        entries(&asked["observation"]).last().map(String::as_str),
        Some("The GM (hexagon): clarification, private")
    );
    let answer = "Quietly, testing each rung before I trust it";
    let typed = seat.types(ANSWER, answer);
    assert_eq!(typed["observation"]["composer"]["ready"], true);
    seat.captures(&moment.picture("the-gm-asks-you-1280x720.png"));
    seat.looks("theme-light");
    seat.captures(&moment.picture("the-gm-asks-you-light-1280x720.png"));
    seat.looks("theme-dark");

    // Answered from the window: the stream shows the answer, and the GM alone sees it too.
    seat.activates(SEND);
    let clarified = seat.until("the answer in the stream", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Ilse Varrow (circle): clarified, private")
    });
    assert_eq!(clarified["observation"]["composer"]["form"], "had");
    assert!(holds(
        last_entry(&clarified["observation"])["text"]
            .as_str()
            .unwrap(),
        answer
    ));
    for (who, context) in [
        ("The GM", context(&mut moment.gm)),
        ("Garrow", context(&mut moment.garrow)),
    ] {
        assert_eq!(
            context.contains(&format!("Ilse Varrow clarifies: {answer}")),
            who == "The GM",
            "{who}:\n{context}"
        );
    }

    // In beat 2 the GM asks about Ilse's next attempt, and she withdraws it from the window.
    follows(
        &mut moment.gm,
        1,
        "Ilse Varrow",
        "The rungs hold, and the loft is dark and empty.",
    );
    opens(&mut moment.gm, 2, "Below, the wheel slows, and stops.");
    let seat = &moment.seat;
    seat.until("the say's form in beat 2", |response| {
        response["observation"]["composer"]["form"] == "say"
            && response["observation"]["composer"]["beat"] == 2
    });
    let spoken = "Someone has shut the sluice";
    seat.types(WORDS, spoken);
    seat.presses_in_composer(ATTEMPT);
    seat.types(ATTEMPT_WORDS, "Goes down to the sluice gate");
    seat.activates(SEND);
    seat.until("the say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    says(&mut moment.garrow, 2, json!({"pass": true}));
    says(&mut moment.maren, 2, json!({"pass": true}));
    acts(
        &mut moment.gm,
        "ask_about_attempt",
        json!({"beat": 2, "pc": "Ilse Varrow", "words": "Alone, in the dark?"}),
    );
    seat.until("the GM's clarification", |response| {
        response["observation"]["composer"]["form"] == "clarification"
            && response["observation"]["composer"]["beat"] == 2
    });
    let pressed = seat.activates(WITHDRAW);
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    let withdrawn = seat.until("the withdrawal in the stream", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Ilse Varrow (circle): withdrawal, private")
    });
    assert_ne!(
        withdrawn["observation"]["composer"]["form"],
        "clarification"
    );
    assert!(
        holds(&stream_text(&withdrawn["observation"]), spoken),
        "Her words stand in the stream"
    );
    let gm = context(&mut moment.gm);
    assert!(
        gm.contains("Ilse Varrow withdraws the attempt: Goes down to the sluice gate"),
        "The GM sees the withdrawal:\n{gm}"
    );
    assert!(holds(&gm, spoken), "Her words stand:\n{gm}");
    seat.captures(&moment.picture("an-attempt-withdrawn-1280x720.png"));
}

/// The look a response shows: its theme and its text size.
fn look_of(response: &Value) -> (String, f64) {
    let report = &response["observation"];
    (
        report["theme"].as_str().unwrap().to_owned(),
        report["text_size"].as_f64().unwrap(),
    )
}

/// The controls a response lays out, which are all whole: inside the window and unclipped.
/// They are the rail's, the composer's, which shows, and those of a tray that waits for the
/// owner's choice.
fn assert_controls_whole(response: &Value) {
    assert_composer_and_tray_whole(response);
    let controls = response["table"]["controls"].as_array().unwrap();
    let choices: Vec<&str> = controls
        .iter()
        .map(|control| control["choice"].as_str().unwrap())
        .collect();
    assert_eq!(
        choices,
        ["text-smaller", "text-larger", "theme-light", "theme-dark"],
        "The rail ends with the text size and the theme switch"
    );
    for control in controls {
        assert_eq!(control["whole"], true, "No control is clipped: {control:#}");
    }
}

/// The composer's controls, when it shows, and those of a tray that waits for the owner's
/// choice, which are all whole.
fn assert_composer_and_tray_whole(response: &Value) {
    let composer = &response["table"]["composer"];
    assert_eq!(
        composer["whole"], true,
        "No composer control is clipped: {composer:#}"
    );
    for control in response["table"]["tray"].as_array().unwrap() {
        assert_eq!(
            control["whole"], true,
            "No tray control is clipped: {control:#}"
        );
    }
}

#[test]
fn the_owner_switches_the_theme_and_the_text_size_from_the_rail_and_a_reopened_window_has_them() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Moment {
        mut owner,
        data,
        socket,
        seat,
        pictures,
        gm,
        garrow,
        maren,
        garrow_file,
        gm_file,
        _folder,
    } = Moment::rebuilt("1920x1080");
    // In this window the panel's controls are whole at every step, in their place or, from
    // the step 1.375, in the folded panel opened over the conversation.
    let size = "1920x1080";
    // Each look's picture, named for its theme, its text size and the window's size.
    let picture = |response: &Value| {
        let (theme, text) = look_of(response);
        assert_controls_whole(response);
        std::fs::create_dir_all(&pictures).unwrap();
        seat.captures(&pictures.join(format!("{theme}-text-{text}x-{size}.png")))
    };
    let first = seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    assert_eq!(
        look_of(&first),
        ("dark".to_owned(), 1.0),
        "The window starts dark, at the studies' text size"
    );
    picture(&first);

    // The text size moves a step at a time, from the rail.
    let dark_smallest = seat.looks("text-smaller");
    assert_eq!(look_of(&dark_smallest), ("dark".to_owned(), 0.875));
    assert_eq!(
        look_of(&seat.looks("text-smaller")),
        ("dark".to_owned(), 0.875),
        "The smallest text size is the last"
    );
    let dark_smallest_pictured = picture(&dark_smallest);

    // The light theme has the same layout, in its own colours and marks.
    let light_smallest = seat.looks("theme-light");
    assert_eq!(look_of(&light_smallest), ("light".to_owned(), 0.875));
    assert_eq!(
        light_smallest["table"], dark_smallest["table"],
        "Both themes have one layout"
    );
    assert!(
        picture(&light_smallest) != dark_smallest_pictured,
        "The themes differ in what is drawn"
    );

    let light_first = seat.looks("text-larger");
    assert_eq!(look_of(&light_first), ("light".to_owned(), 1.0));
    picture(&light_first);
    // Four presses reach the largest size, and a fifth goes no further.
    let mut light_largest = seat.looks("text-larger");
    for _ in 1..5 {
        light_largest = seat.looks("text-larger");
    }
    assert_eq!(
        look_of(&light_largest),
        ("light".to_owned(), 1.5),
        "The largest text size is the last"
    );
    // A larger text size makes the stream's measure grow with it, and what it holds taller.
    let stream = |response: &Value, what: &str| response["table"]["stream"][what].as_f64().unwrap();
    // At 1920×1080 the first step's measure is the studies' share, 1920 × 1380/3072.
    assert_eq!(stream(&light_largest, "measure"), 1.5 * 862.5);
    assert!((stream(&light_largest, "width") - 1.5 * 862.5).abs() < 1.0);
    assert!(stream(&light_largest, "height") > stream(&light_first, "height"));
    assert!(stream(&light_first, "height") > stream(&light_smallest, "height"));
    picture(&light_largest);
    let dark_largest = seat.looks("theme-dark");
    assert_eq!(dark_largest["table"], light_largest["table"]);
    picture(&dark_largest);

    // The look is kept in Campaign's private data folder, readable by the owner alone.
    let light_kept = seat.looks("theme-light");
    let folder = data.join("campaign-unfolded");
    let kept = folder.join("window-look.json");
    let mode = |path: &Path| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    };
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&kept), 0o600);
    let held: Value = serde_json::from_str(&std::fs::read_to_string(&kept).unwrap()).unwrap();
    assert_eq!(
        held,
        json!({"theme": "light", "step": 1.5, "full_screen": true})
    );

    // Closed and opened again, the window has the look it was left in.
    seat.closes(&mut owner);
    let seat = Seat::opened(&mut owner, &data, &socket);
    let reopened = seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    assert_eq!(look_of(&reopened), ("light".to_owned(), 1.5));
    // Folded at that size, the panel opens over the conversation as it was left.
    assert_eq!(reopened["table"]["sitting"]["open"], false);
    let reopened = seat.presses("sitting");
    assert_eq!(reopened["table"], light_kept["table"]);
    seat.closes(&mut owner);

    // A second table, whose store is in another folder, opens with the same look: one
    // look is kept for every table, and none beside the second store.
    let elsewhere = data.join("elsewhere");
    let line = format!(
        "{SEATED} --store {}",
        elsewhere.join("second.sqlite").display()
    );
    let mut second = Owner::launch_with(
        &data,
        &args(&line),
        [(
            "CAMPAIGN_WINDOW_PROGRAM",
            data.join("window-program").as_os_str(),
        )],
    );
    for name in ["Garrow Teague", "The GM", "Maren Esk"] {
        second.seat_file(name);
    }
    second.sees("Nothing needs your response now.");
    let log = elsewhere.join("second.window.log");
    let seat = Seat::opened_logging(&mut second, &log, &socket, "Ilse Varrow");
    assert_eq!(look_of(&seat.settled()), ("light".to_owned(), 1.5));
    assert!(
        !elsewhere.join("window-look.json").exists(),
        "No look is kept beside the second store"
    );
    seat.closes(&mut second);

    // A look kept before the window grew with its display gives its theme and not its
    // size: that size made up for a smaller window.
    std::fs::write(&kept, "{\"theme\":\"light\",\"text_size\":1.5}\n").unwrap();
    let seat = Seat::opened_logging(&mut second, &log, &socket, "Ilse Varrow");
    let before = seat.settled();
    assert_eq!(look_of(&before), ("light".to_owned(), 1.0));
    assert_eq!(before["table"]["stream"]["measure"], 862.5);
    seat.closes(&mut second);
    let _ = (gm, garrow, maren, garrow_file, gm_file);
}

/// What a response lays out at one scale, each a length in logical pixels that the scale
/// multiplies: the rail's height, how wide the panel's keys of the text size stand from the
/// first's left edge to the second's right, and its theme switch from its first option's
/// left edge to its second's right, the stream's measure, the composer's height and the
/// height of the tray's roll. The panel itself takes what its side leaves it, so the space
/// between the keys and the switch does not grow by the scale.
fn scaled_lengths(response: &Value) -> [f64; 6] {
    let table = &response["table"];
    let height = |at: &Value| rect(at)[3];
    let roll = table["tray"]
        .as_array()
        .unwrap()
        .iter()
        .find(|control| control["name"] == ROLL)
        .unwrap_or_else(|| panic!("The tray waits for the roll: {table:#}"));
    let span = |first: usize, last: usize| {
        let (first, last) = (
            rect(&table["controls"][first]["at"]),
            rect(&table["controls"][last]["at"]),
        );
        last[0] + last[2] - first[0]
    };
    [
        height(&table["rail"]),
        span(0, 1),
        span(2, 3),
        table["stream"]["measure"].as_f64().unwrap(),
        table["composer"]["height"].as_f64().unwrap(),
        height(&roll["at"]),
    ]
}

#[test]
fn the_column_takes_the_studies_share_of_the_window_and_the_whole_window_grows_by_one_factor_at_every_step()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Worked out from the studies, not from the code: the studies are 3072×1728 and give the
    // conversation's column 1380 of the width. A window of their shape gives the column the
    // same share, 1920 × 1380/3072 = 862.5, but never less than the design's measure, 720,
    // which a 1280×720 window would cut to 575.
    let steps = [0.875, 1.0, 1.125, 1.25, 1.375, 1.5];
    for (size, column) in [
        ("3072x1728", 1380.0),
        ("1920x1080", 862.5),
        ("1280x720", 720.0),
    ] {
        let moment = Moment::at_her_check(size);
        let seat = &moment.seat;
        let first = seat.until("the tray waiting for Ilse", |response| {
            tray_state(&response["observation"], "Ilse Varrow").as_deref() == Some("waiting")
        });
        assert_eq!(look_of(&first), ("dark".to_owned(), 1.0), "{size}");
        // The layout lays each length on whole pixels, so it stands less than a pixel from
        // its exact share.
        let stream = &first["table"]["stream"];
        assert!(
            (stream["width"].as_f64().unwrap() - column).abs() < 1.0,
            "At {size} the column is {column} wide: {stream:#}"
        );
        // The rail grows with the column: its height is the design's 60 at the column's
        // scale.
        let rail = rect(&first["table"]["rail"])[3];
        assert!(
            (rail - 60.0 * column / 720.0).abs() < 1.0,
            "At {size} the rail is {rail} tall"
        );
        seat.captures(&moment.picture(&format!("the-check-at-step-1-{size}.png")));
        if size == "3072x1728" {
            in_both_themes(seat, &moment.pictures, "the-tray-between-the-panels");
        }

        // Each step multiplies every length by the same factor, from the smallest to the
        // largest. Hairlines stay one pixel wide at every scale, and each line of text is
        // laid on whole pixels, so a length may stand two pixels, or 1.5% of a longer
        // one, from its exact share.
        let base = scaled_lengths(&first);
        // So does the journal's text: a note of one line stands as tall as its line.
        seat.presses_in_composer("journal:write");
        let noted = seat.types("journal:note:0", "Odile lies");
        let note = |response: &Value| {
            let drawn = &journal_layout(response)["notes"][0];
            assert_eq!(drawn["name"], "journal:note:0", "{drawn:#}");
            rect(&drawn["at"])[3]
        };
        let note_at_one = note(&noted);
        // A press elsewhere lets the note go: a journal that folds with a note being written in
        // it stands open over the conversation, which its own test covers.
        seat.presses("end-scene");
        seat.presses("go-on-playing");
        let mut notes_measured = 0;
        let width = rect(&first["table"]["rail"])[2];
        let mut response = seat.looks("text-smaller");
        let mut folded_at = Vec::new();
        for (at, step) in steps.iter().enumerate() {
            if at > 0 {
                response = seat.looks("text-larger");
            }
            assert_eq!(look_of(&response).1, *step, "{size}");
            // The panels are whole or folded at the steps worked out from the studies, and
            // every control is whole, the rail's, the panel's, opened over the conversation
            // where it is folded, the composer's and the tray's.
            let sitting = &response["table"]["sitting"];
            assert_eq!(
                sitting["folded"],
                folds(width, column, *step),
                "At {size} and step {step}: {sitting:#}"
            );
            if sitting["folded"] == true {
                folded_at.push(*step);
                assert_eq!(sitting["open"], true, "The press kept the panel open");
            }
            assert_controls_whole(&response);
            for act in sitting["acts"].as_array().unwrap() {
                assert_eq!(act["whole"], true, "At {size} and step {step}: {act:#}");
            }
            assert_eq!(sitting["panel"]["whole"], true, "{sitting:#}");
            // The open tray is whole, and reaches past the column only into the gap before
            // a panel that stands in its place.
            let tray = &response["table"]["open_tray"];
            assert_eq!(tray["whole"], true, "At {size} and step {step}: {tray:#}");
            if sitting["folded"] == false {
                let (tray, panel) = (rect(&tray["at"]), rect(&sitting["panel"]["at"]));
                assert!(
                    tray[0] + tray[2] <= panel[0],
                    "At {size} and step {step} the tray {tray:?} reaches the panel {panel:?}"
                );
            }
            // The journal folds with the panel, to its ribbon, and is whole; the open tray
            // reaches neither the journal nor its ribbon.
            let journal = &response["table"]["journal"];
            assert_eq!(
                journal["folded"], sitting["folded"],
                "At {size} and step {step}: {journal:#}"
            );
            let left = if sitting["folded"] == true {
                assert_eq!(journal["page"], Value::Null, "{journal:#}");
                &journal["ribbon"]
            } else {
                assert_eq!(journal["ribbon"], Value::Null, "{journal:#}");
                &journal["page"]
            };
            assert_eq!(
                left["whole"], true,
                "At {size} and step {step}: {journal:#}"
            );
            let (tray, left) = (rect(&tray["at"]), rect(&left["at"]));
            assert!(
                left[0] + left[2] <= tray[0],
                "At {size} and step {step} the tray {tray:?} reaches the journal {left:?}"
            );
            if sitting["folded"] == false {
                let height = note(&response);
                assert!(
                    (height - note_at_one * step).abs() <= 2.0,
                    "At {size} and step {step} a note is {height} tall, not {note_at_one} × {step}"
                );
                notes_measured += 1;
            }
            let lengths = scaled_lengths(&response);
            // The two keys' outlines are four hairlines, and the switch's two, which stay
            // one pixel wide at every step: in the keys' short span they count.
            let hairlines = [0.0, 4.0, 2.0, 0.0, 0.0, 0.0];
            for ((what, hairlines), (length, first)) in
                ["rail", "keys", "switch", "measure", "composer", "roll"]
                    .iter()
                    .zip(hairlines)
                    .zip(lengths.iter().zip(base))
            {
                assert!(
                    (length - first * step).abs()
                        <= (0.015 * first * step).max(2.0) + hairlines * (step - 1.0).abs(),
                    "At {size} and step {step} the {what} is {length}, not {first} × {step}"
                );
            }
        }
        assert_eq!(notes_measured, steps.len() - folded_at.len());
        assert!(notes_measured >= 2, "{size}: the note's size was compared");
        seat.captures(&moment.picture(&format!("the-check-at-step-1.5-{size}.png")));
        // On the owner's display the panels stay to the step 1.25 and fold at 1.375 and
        // 1.5, as the spec worked out.
        if size == "3072x1728" {
            assert_eq!(folded_at, [1.375, 1.5]);
        }
    }
}

/// Whether the panels fold at `step` in a window `width` wide whose column is `column` at
/// the first step. Worked out from the studies, not from the code: the panels need a side
/// as wide as the smallest window's study gives them, (1280 − 720) / 2 = 280 of the
/// measure's 720 units, at the window's scale.
fn folds(width: f64, column: f64, step: f64) -> bool {
    let side = (width - column * step) / 2.0;
    side + 0.5 < 280.0 * column / 720.0 * step
}

/// How many entries the seat's history holds at the studies' moment: the window's report
/// shows one item for each, the rules where beats open included.
const MOMENT: usize = 35;

/// A settled response shows Garrow's say in beat 4, which arrives in two entries.
fn garrow_has_spoken(response: &Value) -> bool {
    entries(&response["observation"]).last().map(String::as_str)
        == Some("Garrow Teague (rounded square): attempt")
}

#[test]
fn scrolled_back_the_stream_stays_in_place_as_entries_arrive_and_the_rail_s_edge_counts_them_and_takes_the_reader_there()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1280x720");
    let newest = moment.seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    assert_eq!(newest["table"]["follows_newest"], true);
    assert_eq!(
        in_view(&newest).1,
        MOMENT as u64 - 1,
        "The newest entry is in view"
    );
    assert_eq!(newest["observation"]["below"], Value::Null);
    assert_eq!(
        mark_of(&newest["observation"]),
        None,
        "A window that kept nothing marks nothing"
    );
    let at_newest = moment
        .seat
        .pictured(&moment.picture("reading-at-the-newest-entry-1280x720.png"));

    // The wheel takes the reader back, which the compared region shows.
    let back = moment.seat.scrolls(6.0);
    let scrolled = moment
        .seat
        .pictured(&moment.picture("reading-scrolled-back-1280x720.png"));
    assert!(
        stream_region(&scrolled, &back) != stream_region(&at_newest, &newest),
        "The scrolling has a visible effect in the compared region"
    );
    assert_eq!(back["table"]["follows_newest"], false);
    assert!(
        in_view(&back).1 < in_view(&newest).1,
        "Scrolled back, the newest entry is out of view: {:?}",
        in_view(&back)
    );

    // Garrow has his say, in two entries, which arrive below the view.
    says(
        &mut moment.garrow,
        4,
        json!({"words": "Then I keep the yard while you talk.", "attempt": "Goes back out to the gate."}),
    );
    let arrived = moment.seat.until("Garrow's say", garrow_has_spoken);
    let counted = moment
        .seat
        .pictured(&moment.picture("reading-new-below-1280x720.png"));
    assert!(
        stream_region(&counted, &arrived) == stream_region(&scrolled, &back),
        "New entries leave the compared region in place"
    );
    let report = &arrived["observation"];
    assert_eq!(
        entries(report)[MOMENT..],
        [
            "== New since you last read ==",
            "Garrow Teague (rounded square): words",
            "Garrow Teague (rounded square): attempt",
        ],
        "The mark stands where the unread entries begin"
    );
    assert_eq!(
        report["below"],
        json!({"count": 2, "words": "2 new below"}),
        "The rail's edge counts what arrived below"
    );
    assert_eq!(arrived["table"]["follows_newest"], false);
    assert_eq!(
        in_view(&arrived),
        in_view(&back),
        "The view stands where it was"
    );
    let edge = &arrived["table"]["new_below"];
    assert_eq!(edge["whole"], true, "The count is whole: {edge:#}");
    let edge = rect(&edge["at"]);
    let view = rect(&arrived["table"]["view"]);
    let mark = rect(&arrived["table"]["mark"]);
    assert!(
        mark[1] >= view[1] + view[3],
        "The mark is drawn below the view, with what arrived: {mark:?}"
    );
    assert!(
        edge[1] + edge[3] <= view[1] + EDGE_BAND,
        "The count stands at the rail's edge, outside the compared region: {edge:?}"
    );
    assert!(
        crop(&counted, &arrived, edge) != crop(&scrolled, &back, edge),
        "The count shows at the rail's edge"
    );

    // A switch of text size or theme keeps the entry at the top of the view.
    let (top, _) = in_view(&arrived);
    let mut looked = arrived.clone();
    for choice in [
        "text-larger",
        "text-larger",
        "theme-light",
        "text-smaller",
        "text-smaller",
        "text-smaller",
    ] {
        let before = looked;
        looked = moment.seat.presses(choice);
        assert_eq!(in_view(&looked).0, top, "{choice} keeps the reader's place");
        assert_eq!(looked["table"]["follows_newest"], false, "{choice}");
        if choice.starts_with("theme") {
            assert_eq!(looked["table"], before["table"], "A theme keeps the layout");
        }
    }
    assert_eq!(look_of(&looked), ("light".to_owned(), 0.875));
    assert_eq!(looked["observation"]["below"]["count"], 2);
    moment
        .seat
        .captures(&moment.picture("reading-new-below-light-text-0.875x-1280x720.png"));

    // The count takes the reader to the entries below, which the view now holds whole, so
    // the reader is at the newest entry.
    let taken = moment.seat.presses("new-below");
    assert_eq!(taken["table"]["follows_newest"], true);
    let (first, last) = in_view(&taken);
    assert!(
        first < MOMENT as u64 && last == MOMENT as u64 + 1,
        "The mark and the entries below it are in view: {:?}",
        (first, last)
    );
    assert_eq!(taken["observation"]["below"], Value::Null, "Nothing unread");
    assert_eq!(taken["table"]["new_below"], Value::Null);
    assert_eq!(
        mark_of(&taken["observation"]),
        Some(MOMENT),
        "The mark stays where the entries began"
    );

    // At the newest entry, the stream follows each new one.
    moment.seat.presses_in_composer(ASK);
    for (asked, words) in [
        (1, "Is the stair to the loft the only way up?"),
        (2, "Does the hoist door open from inside?"),
    ] {
        moment.seat.types(QUESTION, words);
        moment.seat.activates(SEND);
        // Garrow's two entries, the mark and Ilse's questions.
        let followed = moment.seat.until("Ilse's question", |response| {
            response["observation"]["stream"].as_array().unwrap().len() == MOMENT + 3 + asked
        });
        assert_eq!(followed["table"]["follows_newest"], true);
        assert_eq!(in_view(&followed).1, (MOMENT + 1 + asked) as u64);
        assert_eq!(followed["observation"]["below"], Value::Null);
    }
    moment
        .seat
        .captures(&moment.picture("reading-following-light-1280x720.png"));
    let _ = (&mut moment.owner, &mut moment.gm);
}

#[test]
fn the_reader_scrolls_from_the_keyboard_and_a_window_closed_and_reopened_marks_where_the_reader_stopped()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Moment {
        mut owner,
        data,
        socket,
        seat,
        pictures,
        gm,
        mut garrow,
        maren,
        garrow_file,
        gm_file,
        _folder,
    } = Moment::rebuilt("1280x720");
    let picture = |name: &str| {
        std::fs::create_dir_all(&pictures).unwrap();
        pictures.join(name)
    };
    let newest = seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    let at_newest = seat.pictured(&picture("keys-at-the-newest-entry-1280x720.png"));

    // Page Up takes the reader back a page, which the compared region shows; Page Down
    // takes the reader to the newest entry again, which the stream then follows.
    let back = seat.keys("PageUp");
    let paged = seat.pictured(&picture("keys-a-page-back-1280x720.png"));
    assert!(
        stream_region(&paged, &back) != stream_region(&at_newest, &newest),
        "Page Up has a visible effect in the compared region"
    );
    assert_eq!(back["table"]["follows_newest"], false);
    assert!(in_view(&back).1 < in_view(&newest).1);
    let forth = seat.keys("PageDown");
    let paged_on = seat.pictured(&picture("keys-a-page-on-1280x720.png"));
    assert!(
        stream_region(&paged_on, &forth) == stream_region(&at_newest, &newest),
        "Page Down brings back the newest entry"
    );
    assert_eq!(forth["table"]["follows_newest"], true);

    // Scrolled back again, Garrow has his say.
    seat.keys("PageUp");
    says(
        &mut garrow,
        4,
        json!({"words": "Then I keep the yard while you talk.", "attempt": "Goes back out to the gate."}),
    );
    let arrived = seat.until("Garrow's say", garrow_has_spoken);
    assert_eq!(mark_of(&arrived["observation"]), Some(MOMENT));
    assert_eq!(arrived["observation"]["below"]["count"], 2);

    // The window keeps how far its seat's conversation was read, beside the table's store
    // as its drafts are, readable by the owner alone: another store's history is not this
    // one.
    seat.closes(&mut owner);
    let kept = data.join("campaign-unfolded/free-play.reading");
    let mode = std::fs::metadata(&kept).unwrap().permissions();
    assert_eq!(
        std::os::unix::fs::PermissionsExt::mode(&mode) & 0o777,
        0o600
    );
    let held: Value = serde_json::from_str(&std::fs::read_to_string(&kept).unwrap()).unwrap();
    assert_eq!(
        held,
        json!({"Ilse Varrow": {"scene": "The Night at Sallow Mill", "read": MOMENT}})
    );

    // Reopened, the window shows the same conversation, with the mark where the reader
    // stopped, in view.
    let seat = Seat::opened(&mut owner, &data, &socket);
    let reopened = seat.until("Garrow's say", garrow_has_spoken);
    assert_eq!(
        entries(&reopened["observation"]),
        entries(&arrived["observation"])
    );
    let mark = rect(&reopened["table"]["mark"]);
    let view = rect(&reopened["table"]["view"]);
    assert!(
        mark[1] >= view[1] && mark[1] + mark[3] <= view[1] + view[3],
        "The mark is drawn in view: {mark:?} in {view:?}"
    );
    seat.captures(&picture("reopened-at-the-mark-1280x720.png"));
    let _ = (gm, maren, garrow_file, gm_file);
}

/// The tray of the last check called on `pc`'s attempt, as the window's report gives it.
fn tray(report: &Value, pc: &str) -> Value {
    report["stream"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|item| item["kind"] == "check" && item["tray"]["rolls"] == pc)
        .map(|item| item["tray"].clone())
        .unwrap_or_else(|| panic!("The window shows no tray for {pc}'s attempt: {report:#}"))
}

/// Where the tray of `pc`'s last check stands: waiting for the choice, rolled, withdrawn.
fn tray_state(report: &Value, pc: &str) -> Option<String> {
    report["stream"]
        .as_array()?
        .iter()
        .rev()
        .find(|item| item["kind"] == "check" && item["tray"]["rolls"] == pc)
        .and_then(|item| item["tray"]["state"].as_str().map(str::to_owned))
}

/// The roll the table recorded for `pc`'s last check, as it tells the GM's seat: the two
/// dice, their total and whether it succeeded. None while nothing is rolled.
fn recorded(gm: &mut Agent, pc: &str) -> Option<([u64; 2], u64, bool)> {
    let context = context(gm);
    let label = format!("{pc} rolls ");
    let told = context.lines().rev().find_map(|line| {
        line.find(&label)
            .map(|at| line[at + label.len()..].to_owned())
    })?;
    let numbers: Vec<u64> = told
        .split(|c: char| !c.is_ascii_digit())
        .filter(|digits| !digits.is_empty())
        .take(4)
        .map(|digits| digits.parse().unwrap())
        .collect();
    let [first, second, total, needs] = numbers[..] else {
        panic!("No roll in {told:?}");
    };
    let shape = format!("{first} and {second}, {total} against {needs} or more: a ");
    assert!(told.starts_with(&shape), "{told:?} is not a roll");
    let success = match &told[shape.len()..] {
        result if result.starts_with("success") => true,
        result if result.starts_with("failure") => false,
        result => panic!("{result:?} is neither a success nor a failure"),
    };
    Some(([first, second], total, success))
}

/// The tray's result as the table's record says it.
fn result_of(success: bool) -> Value {
    if success {
        json!({"words": "Success", "mark": "a tick in a double ring", "flash": true})
    } else {
        json!({"words": "Failure", "mark": "a cross in a double ring", "flash": false})
    }
}

/// What the tray of `pc`'s check showed at each of the window's frames from the record's
/// arrival until it settled, every `every` steps: its motion, dice, total and result. The
/// pictures named in `pictures` are taken at the first frame of each motion they name.
fn watches_the_roll(seat: &Seat, pc: &str, every: u32, pictures: &[(&str, PathBuf)]) -> Vec<Value> {
    let started = Instant::now();
    let mut frames = Vec::new();
    let mut taken = Vec::new();
    loop {
        let response = seat.advances(every);
        let tray = tray(&response["observation"], pc);
        if tray["state"] == "rolled" {
            let motion = tray["motion"].as_str().unwrap_or("settled").to_owned();
            for (when, path) in pictures {
                if *when == motion && !taken.contains(when) {
                    seat.captures(path);
                    taken.push(*when);
                }
            }
            frames.push(tray.clone());
            if tray["motion"].is_null() {
                assert_eq!(response["settled"], true, "{response:#}");
                return frames;
            }
        }
        assert!(
            started.elapsed() < PATIENCE,
            "The roll never settled: {tray:#}"
        );
    }
}

/// The motions the frames showed, in order, each once.
fn motions(frames: &[Value]) -> Vec<String> {
    let mut motions: Vec<String> = Vec::new();
    for frame in frames {
        let motion = frame["motion"].as_str().unwrap_or("settled").to_owned();
        if motions.last() != Some(&motion) {
            motions.push(motion);
        }
    }
    motions
}

/// Each frame shows only the recorded dice: a die that has landed shows its recorded face,
/// the total shows only once both have landed, and it and the result are the record's.
fn only_the_record(frames: &[Value], dice: [u64; 2], total: u64, success: bool) {
    for frame in frames {
        for (index, die) in frame["dice"].as_array().unwrap().iter().enumerate() {
            if let Some(face) = die["face"].as_u64() {
                assert_eq!(
                    face, dice[index],
                    "A die shows its recorded face: {frame:#}"
                );
            }
        }
        if !frame["total"].is_null() {
            assert_eq!(frame["total"], total, "{frame:#}");
            assert!(
                frame["dice"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|die| !die["face"].is_null()),
                "The total lands after the dice: {frame:#}"
            );
        }
        if !frame["result"].is_null() {
            assert_eq!(frame["result"], result_of(success), "{frame:#}");
            assert!(
                !frame["total"].is_null(),
                "The result is stamped after the total"
            );
        }
    }
}

#[test]
fn at_her_own_check_the_owner_rolls_or_withdraws_at_the_tray_and_sees_the_recorded_dice_land() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::at_her_check("1280x720");
    let (risk, attempt) = (HER_RISK, HER_ATTEMPT);
    let seat = &moment.seat;

    // The tray waits under the last say, with who rolls, how hard it is, the number needed
    // and what is at risk, and the owner's two choices. No die shows a result.
    let waiting = seat.until("the tray waiting for Ilse", |response| {
        tray_state(&response["observation"], "Ilse Varrow").as_deref() == Some("waiting")
    });
    let report = &waiting["observation"];
    let before = tray(report, "Ilse Varrow");
    assert_eq!(before["yours"], true);
    assert_eq!(before["attempt"], attempt);
    assert_eq!(before["difficulty"], "Uncertain");
    assert_eq!(before["needs"], 8);
    assert_eq!(before["risk"], risk);
    assert_eq!(before["controls"], json!(["Roll the dice", "Withdraw"]));
    assert_eq!(before["note"], "Nothing is rolled until you choose.");
    assert_eq!(before["played"], false);
    for shown in ["dice", "total", "result", "motion"] {
        assert!(
            before[shown].is_null(),
            "No {shown} before the press: {before:#}"
        );
    }
    assert_eq!(
        report["stream"].as_array().unwrap().last().unwrap()["kind"],
        "check",
        "The tray opens under the last say"
    );
    assert_eq!(report["composer"]["form"], "check");
    assert_eq!(
        report["composer"]["line"],
        "The GM has called a check on your attempt: roll the dice or withdraw the attempt at the tray."
    );
    seat.captures(&moment.picture("the-tray-before-the-choice-dark-1280x720.png"));
    seat.looks("theme-light");
    seat.captures(&moment.picture("the-tray-before-the-choice-light-1280x720.png"));
    seat.looks("theme-dark");

    // At the largest text size in the smallest window, the tray's and the composer's
    // controls are whole too.
    let mut largest = seat.looks("text-larger");
    for _ in 1..4 {
        largest = seat.looks("text-larger");
    }
    assert_eq!(look_of(&largest), ("dark".to_owned(), 1.5));
    let tray_controls: Vec<&str> = largest["table"]["tray"]
        .as_array()
        .unwrap()
        .iter()
        .map(|control| control["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        tray_controls,
        [ROLL, campaign_window::tray::WITHDRAW],
        "{largest:#}"
    );
    assert_composer_and_tray_whole(&largest);
    seat.captures(&moment.picture("the-tray-before-the-choice-dark-1.5x-1280x720.png"));
    for _ in 0..4 {
        seat.looks("text-smaller");
    }

    // Nothing rolls until the owner chooses, however long the window waits.
    let waited = seat.advances(600);
    assert_eq!(
        tray_state(&waited["observation"], "Ilse Varrow").as_deref(),
        Some("waiting")
    );
    assert!(tray(&waited["observation"], "Ilse Varrow")["dice"].is_null());
    assert_eq!(
        recorded(&mut moment.gm, "Ilse Varrow"),
        None,
        "Nothing is rolled"
    );

    // The owner rolls from the tray. The roll arrives in view, and the tray shows it in the
    // studies' order: the stakes, the dice, the total, then the result.
    let pressed = seat.activates(ROLL);
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    let frames = watches_the_roll(
        seat,
        "Ilse Varrow",
        3,
        &[
            (
                "dice",
                moment.picture("the-tray-in-motion-dice-dark-1280x720.png"),
            ),
            (
                "result",
                moment.picture("the-tray-in-motion-result-dark-1280x720.png"),
            ),
        ],
    );
    let (dice, total, success) =
        recorded(&mut moment.gm, "Ilse Varrow").expect("The table recorded the roll");
    assert_eq!(
        motions(&frames),
        ["stakes", "dice", "total", "result", "settling", "settled"],
        "The motion keeps the studies' order"
    );
    assert!(
        frames
            .iter()
            .any(|frame| frame["dice"][0]["face"].is_u64() && frame["dice"][1]["turning"] == true),
        "The second die settles after the first"
    );
    only_the_record(&frames, dice, total, success);
    let settled = frames.last().unwrap();
    assert_eq!(
        settled["dice"],
        json!([{"face": dice[0]}, {"face": dice[1]}]),
        "The settled tray shows the recorded dice"
    );
    assert_eq!(settled["total"], total);
    assert_eq!(settled["result"], result_of(success));
    assert_eq!(settled["controls"], json!([]));
    assert_eq!(
        settled["played"], true,
        "The window played the roll in view"
    );
    let report = seat.settled()["observation"].clone();
    let roll = report["stream"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|item| item["kind"] == "roll")
        .unwrap()["roll"]
        .clone();
    assert_eq!(
        roll["dice"],
        json!(dice),
        "The window's record is the table's"
    );
    seat.captures(&moment.picture("the-tray-settled-dark-1280x720.png"));
    seat.looks("theme-light");
    seat.captures(&moment.picture("the-tray-settled-light-1280x720.png"));
    seat.looks("theme-dark");

    // In beat 2 the owner withdraws at the tray: the attempt is not made, and her words
    // stand.
    follows(
        &mut moment.gm,
        1,
        "Ilse Varrow",
        "Odile looks back at the wheel before she answers.",
    );
    opens(&mut moment.gm, 2, "The wheel turns on in the dark.");
    says(&mut moment.garrow, 2, json!({"pass": true}));
    says(&mut moment.maren, 2, json!({"pass": true}));
    let seat = &moment.seat;
    seat.until("the say's form in beat 2", |response| {
        response["observation"]["composer"]["form"] == "say"
            && response["observation"]["composer"]["beat"] == 2
    });
    seat.types(WORDS, "I will see that wheel.");
    seat.presses_in_composer(ATTEMPT);
    seat.types(ATTEMPT_WORDS, "Follows Odile to the wheel.");
    seat.activates(SEND);
    seat.until("the say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    acts(
        &mut moment.gm,
        "call_check",
        json!({"beat": 2, "pc": "Ilse Varrow", "difficulty": "unlikely",
               "risk": "Odile bars the door behind you."}),
    );
    let called = seat.until("the second check", |response| {
        tray(&response["observation"], "Ilse Varrow")["needs"] == 10
            && tray_state(&response["observation"], "Ilse Varrow").as_deref() == Some("waiting")
    });
    assert_eq!(
        tray(&called["observation"], "Ilse Varrow")["controls"],
        json!(["Roll the dice", "Withdraw"])
    );
    // The tray's withdrawal, not the composer's beside the GM's clarification.
    let pressed = seat.activates(campaign_window::tray::WITHDRAW);
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    let withdrawn = seat.until("the attempt withdrawn", |response| {
        tray_state(&response["observation"], "Ilse Varrow").as_deref() == Some("withdrawn")
    });
    let after = tray(&withdrawn["observation"], "Ilse Varrow");
    assert_eq!(after["controls"], json!([]));
    assert!(after["dice"].is_null(), "Nothing was rolled: {after:#}");
    assert_eq!(
        entries(&withdrawn["observation"])
            .last()
            .map(String::as_str),
        Some("Ilse Varrow (circle): withdrawal, private")
    );
    for (who, seat_context) in [
        ("GM", context(&mut moment.gm)),
        ("Garrow", context(&mut moment.garrow)),
    ] {
        assert_eq!(
            seat_context.contains("Ilse Varrow withdraws the attempt: Follows Odile to the wheel."),
            who == "GM",
            "{who}:\n{seat_context}"
        );
        assert!(
            holds(&seat_context, "I will see that wheel."),
            "The say's words stand:\n{seat_context}"
        );
    }
    assert_eq!(
        recorded(&mut moment.gm, "Ilse Varrow").map(|(dice, ..)| dice),
        Some(dice),
        "The withdrawn check rolled nothing: the last roll is beat 1's"
    );
    seat.captures(&moment.picture("the-tray-withdrawn-dark-1280x720.png"));
    let _ = &mut moment.owner;
}

#[test]
fn space_shows_a_roll_in_motion_at_once_and_a_roll_that_came_while_the_window_was_closed_is_shown_settled()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Ilse rolls at the console before the window opens: the window was closed when the roll
    // arrived.
    let mut moment = Moment::played("1280x720", |owner, gm, garrow, maren| {
        opens(gm, 1, MILL);
        says(garrow, 1, json!({"pass": true}));
        says(maren, 1, json!({"pass": true}));
        owner_says(owner, 1, &format!("/attempt {HER_ATTEMPT}"));
        acts(
            gm,
            "call_check",
            json!({"beat": 1, "pc": "Ilse Varrow", "difficulty": "uncertain", "risk": HER_RISK}),
        );
        owner.sees("Needs your response: Roll the dice for your attempt in beat 1");
        owner.types("/roll");
        owner.sees("the GM tells what follows.");
        follows(gm, 1, "Ilse Varrow", "Odile looks back at the wheel.");
    });
    let opened = moment.seat.until("Ilse's roll", |response| {
        tray_state(&response["observation"], "Ilse Varrow").as_deref() == Some("rolled")
    });
    let (dice, total, success) = recorded(&mut moment.gm, "Ilse Varrow").unwrap();
    let away = tray(&opened["observation"], "Ilse Varrow");
    assert!(away["motion"].is_null(), "Shown settled: {away:#}");
    assert_eq!(
        away["played"], false,
        "A roll that came while the window was closed is not played: {away:#}"
    );
    assert_eq!(away["dice"], json!([{"face": dice[0]}, {"face": dice[1]}]));
    assert_eq!(away["total"], total);
    assert_eq!(away["result"], result_of(success));

    // Ilse rolls while the tray is in view: the motion plays, and Space shows the result at
    // once.
    opens(&mut moment.gm, 2, "The wheel turns on in the dark.");
    says(&mut moment.garrow, 2, json!({"pass": true}));
    says(&mut moment.maren, 2, json!({"pass": true}));
    let seat = &moment.seat;
    seat.until("the say's form in beat 2", |response| {
        response["observation"]["composer"]["form"] == "say"
            && response["observation"]["composer"]["beat"] == 2
    });
    seat.presses_in_composer(ATTEMPT);
    seat.types(ATTEMPT_WORDS, "Follows Odile to the wheel.");
    seat.activates(SEND);
    seat.until("the say had", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    acts(
        &mut moment.gm,
        "call_check",
        json!({"beat": 2, "pc": "Ilse Varrow", "difficulty": "likely",
               "risk": "Odile bars the door behind you."}),
    );
    seat.until("the tray waiting", |response| {
        tray_state(&response["observation"], "Ilse Varrow").as_deref() == Some("waiting")
    });
    seat.looks("theme-light");
    seat.activates(ROLL);
    let started = Instant::now();
    let moving = loop {
        let response = seat.advances(1);
        if tray_state(&response["observation"], "Ilse Varrow").as_deref() == Some("rolled") {
            break response;
        }
        assert!(started.elapsed() < PATIENCE, "The roll never arrived");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(
        tray(&moving["observation"], "Ilse Varrow")["motion"],
        "stakes"
    );
    let tumbling = seat.advances(60);
    let shown = tray(&tumbling["observation"], "Ilse Varrow");
    assert_eq!(shown["motion"], "dice", "{shown:#}");
    seat.captures(&moment.picture("the-tray-in-motion-dice-light-1280x720.png"));
    let spaced = seat.keys_now("Space");
    assert_eq!(spaced["status"], "pressed", "{spaced:#}");
    let (dice, total, success) = recorded(&mut moment.gm, "Ilse Varrow").unwrap();
    let at_once = tray(&spaced["observation"], "Ilse Varrow");
    assert!(
        at_once["motion"].is_null(),
        "Space settles the roll: {at_once:#}"
    );
    assert_eq!(
        at_once["dice"],
        json!([{"face": dice[0]}, {"face": dice[1]}])
    );
    assert_eq!(at_once["total"], total);
    assert_eq!(at_once["result"], result_of(success));
    assert_eq!(at_once["played"], true);
    assert_eq!(spaced["settled"], true, "{spaced:#}");
    let dark = seat.looks("theme-dark");
    assert_eq!(look_of(&dark), ("dark".to_owned(), 1.0));
    assert_eq!(tray(&dark["observation"], "Ilse Varrow"), at_once);
}

impl Seat {
    /// Rest the pointer on the note at `place`, and press its control `does` that shows
    /// there: the window's response once it has settled.
    fn presses_on_note(&self, place: usize, does: &str) -> Value {
        self.points(&format!("journal:note:{place}"));
        self.presses_in_composer(&format!("journal:{does}:{place}"))
    }
}

/// The names of the note controls that show, as a response's layout gives them.
fn note_controls(response: &Value) -> Vec<String> {
    journal_layout(response)["controls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|control| control["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The texts of the journal's notes, in order, as a response's report gives them.
fn note_texts(response: &Value) -> Vec<String> {
    notes(response)
        .iter()
        .map(|note| note["text"].as_str().unwrap().to_owned())
        .collect()
}

/// The texts of the notes kept in the journal's file, in order.
fn kept_texts(data: &Path) -> Vec<String> {
    let on_disk: Value =
        serde_json::from_str(&std::fs::read_to_string(journal_file(data)).unwrap()).unwrap();
    on_disk["Ilse Varrow"]
        .as_object()
        .unwrap()
        .values()
        .next()
        .map_or_else(Vec::new, |notes| {
            notes
                .as_array()
                .unwrap()
                .iter()
                .map(|note| note["text"].as_str().unwrap().to_owned())
                .collect()
        })
}

/// The window is at the moment of the entry at `index`: the entry shows in the view and is
/// marked, and the way back stands whole at the rail's edge.
fn at_the_moment(response: &Value, index: usize) {
    let report = &response["observation"];
    assert_eq!(
        report["visiting"]["entry"], index,
        "{:#}",
        report["visiting"]
    );
    assert_eq!(report["visiting"]["back"], "Back to where you were");
    assert_eq!(report["marked"], index, "The entry is marked");
    let (first, last) = in_view(response);
    assert!(
        first as usize <= index && index <= last as usize,
        "The entry {index} is in view: {:?}",
        (first, last)
    );
    assert_eq!(
        response["table"]["back"]["whole"], true,
        "{:#}",
        response["table"]["back"]
    );
    assert_eq!(response["table"]["follows_newest"], false);
}

#[test]
fn a_kept_note_goes_to_its_moment_after_new_entries_and_a_restart_and_one_press_returns_the_reader_with_nothing_read()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Moment {
        mut owner,
        data,
        socket,
        mut gm,
        mut garrow,
        maren: _maren,
        seat,
        pictures,
        _folder,
        ..
    } = Moment::rebuilt("3072x1728");
    seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });

    // An entry from the conversation's start is kept, and a note of the owner's own is
    // written. The reader returns to the newest entry, where the kept one is out of view.
    let mut start = seat.scrolls(32.0);
    for _ in 0..20 {
        if start["table"]["top"]["entry"] == 0 && start["table"]["top"]["into"] == 0.0 {
            break;
        }
        start = seat.scrolls(32.0);
    }
    let stream = by_entry(&start["observation"]);
    let (first, last) = in_view(&start);
    let early = (first as usize..=last as usize)
        .find(|index| {
            stream[*index]["rule"].is_null()
                && stream[*index]["text"]
                    .as_str()
                    .is_some_and(|text| !text.is_empty())
        })
        .expect("An entry at the start");
    seat.keeps(early);
    seat.presses_in_composer("journal:write");
    seat.types("journal:note:1", "Who keeps the wheel");
    seat.presses_in_composer(WORDS);
    let mut newest = seat.scrolls(-32.0);
    for _ in 0..20 {
        if newest["table"]["follows_newest"] == true {
            break;
        }
        newest = seat.scrolls(-32.0);
    }
    assert_eq!(newest["table"]["follows_newest"], true);
    assert!(
        (in_view(&newest).0 as usize) > early,
        "The kept entry is out of view"
    );
    assert_eq!(newest["observation"]["below"], Value::Null);

    // A note of the owner's own has no arrow to a moment; a kept note has.
    let own = seat.points("journal:note:1");
    assert_eq!(
        note_controls(&own),
        ["journal:delete:1", "journal:down:1", "journal:up:1"]
    );
    let kept = seat.points("journal:note:0");
    assert_eq!(
        note_controls(&kept),
        [
            "journal:delete:0",
            "journal:down:0",
            "journal:go:0",
            "journal:up:0"
        ]
    );
    seat.captures(&pictures.join("note-in-hand-dark-3072x1728.png"));

    // At the newest entry, the arrow brings the kept entry into view and marks it. Nothing
    // is read and nothing is marked unread.
    let reading_file = data.join("campaign-unfolded/free-play.reading");
    let read = std::fs::read(&reading_file).unwrap();
    let went = seat.presses_on_note(0, "go");
    at_the_moment(&went, early);
    assert_eq!(went["observation"]["below"], Value::Null);
    assert_eq!(mark_of(&went["observation"]), None);
    std::fs::create_dir_all(&pictures).unwrap();
    seat.captures(&pictures.join("moment-marked-dark-3072x1728.png"));
    seat.looks("theme-light");
    let again = seat.presses_on_note(0, "go");
    at_the_moment(&again, early);
    seat.captures(&pictures.join("moment-marked-light-3072x1728.png"));
    // The mark is for a moment: it is gone two seconds later, and the reader is still there.
    let later = seat.advances(150);
    assert_eq!(later["observation"]["marked"], Value::Null);
    assert_eq!(later["observation"]["visiting"]["entry"], early);
    seat.looks("theme-dark");
    // One press returns the reader to the newest entry.
    let back = seat.presses("back");
    assert_eq!(back["table"]["follows_newest"], true);
    assert_eq!(
        in_view(&back),
        in_view(&newest),
        "The reader is where they were"
    );
    assert_eq!(back["observation"]["visiting"], Value::Null);
    assert_eq!(back["table"]["back"], Value::Null, "The way back is gone");
    assert_eq!(back["observation"]["below"], Value::Null);
    assert_eq!(std::fs::read(&reading_file).unwrap(), read);

    // Up the conversation, with an entry unread below the mark, the note's label goes to the
    // moment too. The reader reads around it, and nothing is read or marked; one press
    // returns them to their place.
    seat.scrolls(6.0);
    says(
        &mut garrow,
        4,
        json!({"words": "Then I keep the yard while you talk.", "pass": true}),
    );
    let up = seat.until("Garrow's words", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Garrow Teague (rounded square): words")
    });
    assert_eq!(up["observation"]["below"]["count"], 1);
    let mark = mark_of(&up["observation"]);
    assert!(mark.is_some(), "The arrival is marked");
    let read = std::fs::read(&reading_file).unwrap();
    let went = seat.presses_in_composer("journal:label:0");
    at_the_moment(&went, early);
    let around = seat.scrolls(-2.0);
    assert_eq!(around["observation"]["visiting"]["entry"], early);
    for response in [&went, &around] {
        assert_eq!(response["observation"]["below"], up["observation"]["below"]);
        assert_eq!(mark_of(&response["observation"]), mark, "The mark stays");
    }
    assert_eq!(
        std::fs::read(&reading_file).unwrap(),
        read,
        "Nothing at the moment is read"
    );
    let back = seat.presses("back");
    assert_eq!(back["table"]["top"]["entry"], up["table"]["top"]["entry"]);
    let into = |response: &Value| response["table"]["top"]["into"].as_f64().unwrap();
    assert!(
        (into(&back) - into(&up)).abs() < 0.02,
        "The reader is where they were: {} {}",
        back["table"]["top"],
        up["table"]["top"]
    );
    assert_eq!(in_view(&back), in_view(&up));
    assert_eq!(back["table"]["follows_newest"], false);
    assert_eq!(back["observation"]["below"], up["observation"]["below"]);
    assert_eq!(mark_of(&back["observation"]), mark);

    // After the window closes and opens again, and new entries arrive, the note finds its
    // entry.
    seat.closes(&mut owner);
    let seat = Seat::opened(&mut owner, &data, &socket);
    seat.until("the journal", |response| {
        response["observation"]["journal"]["count"] == 2
    });
    seat.presses_in_composer(PASS);
    seat.activates(SEND);
    seat.until("Ilse's say", |response| {
        response["observation"]["composer"]["form"] == "had"
    });
    follows(&mut gm, 4, "Maren Esk", "Odile stops short of the stair.");
    seat.until("what follows Maren's attempt", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("The GM (hexagon): narration")
    });
    let went = seat.presses_on_note(0, "go");
    at_the_moment(&went, early);
    assert_eq!(
        by_entry(&went["observation"])[early]["text"],
        notes(&went)[0]["text"],
        "It is the entry the note was kept from"
    );
}

#[test]
fn a_note_moves_up_and_down_and_a_deleted_one_leaves_its_line_with_undo_each_so_when_the_window_opens_again()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Moment {
        mut owner,
        data,
        socket,
        gm: _gm,
        garrow: _garrow,
        maren: _maren,
        seat,
        pictures,
        _folder,
        ..
    } = Moment::rebuilt("3072x1728");
    let first = seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    let stream = by_entry(&first["observation"]);
    let (top, bottom) = in_view(&first);
    let chosen: Vec<usize> = (top as usize + 1..bottom as usize)
        .filter(|index| stream[*index]["rule"].is_null())
        .take(3)
        .collect();
    assert_eq!(chosen.len(), 3);
    for index in &chosen {
        seat.keeps(*index);
    }
    let start = seat.settled();
    let [a, b, c] = <[String; 3]>::try_from(note_texts(&start)).unwrap();
    let (a, b, c) = (a.as_str(), b.as_str(), c.as_str());

    // Each moves one place, down or up.
    let moved = seat.presses_on_note(0, "down");
    assert_eq!(note_texts(&moved), [b, a, c]);
    let moved = seat.presses_on_note(2, "up");
    assert_eq!(note_texts(&moved), [b, c, a]);
    assert_eq!(kept_texts(&data), [b, c, a]);

    // The owner adds to a kept note: its text is theirs to change, and its label and its
    // source stay as they were.
    let added = " (so she says)";
    seat.presses_in_composer("journal:note:2");
    let changed = seat.types("journal:note:2", added);
    // The press puts the caret among the note's words.
    let longer = note_texts(&changed)[2].clone();
    assert!(longer.contains(added), "{longer}");
    assert_eq!(longer.replacen(added, "", 1), a, "Only that was added");
    let a = longer.as_str();
    assert_eq!(note_texts(&changed), [b, c, a]);
    for what in ["label", "kept", "privately"] {
        assert_eq!(
            notes(&changed)[2][what],
            notes(&moved)[2][what],
            "Changing the note changed its {what}"
        );
    }
    assert!(notes(&changed)[2]["kept"]["entry"].is_u64());
    assert_eq!(kept_texts(&data), [b, c, a]);

    // The order and the change are kept when the window closes and opens again.
    seat.closes(&mut owner);
    let seat = Seat::opened(&mut owner, &data, &socket);
    let reopened = seat.until("the journal", |response| {
        response["observation"]["journal"]["count"] == 3
    });
    assert_eq!(note_texts(&reopened), [b, c, a]);
    assert_eq!(notes(&reopened), notes(&changed), "Each label is as it was");

    // A deleted note leaves a line in its place, with "Undo", and is not kept.
    let deleted = seat.presses_on_note(1, "delete");
    assert_eq!(note_texts(&deleted), [b, a]);
    assert_eq!(journal(&deleted)["deleted"]["place"], 1);
    let line = &journal_layout(&deleted)["deleted"];
    assert_eq!(line["texts"], json!(["Note deleted", "Undo"]), "{line:#}");
    let fields = journal_layout(&deleted)["notes"]
        .as_array()
        .unwrap()
        .clone();
    let y = |at: &Value| rect(at)[1];
    assert!(
        y(&fields[0]["at"]) < y(&line["at"]) && y(&line["at"]) < y(&fields[1]["at"]),
        "The line stands in the note's place: {line:#} {fields:#?}"
    );
    assert_eq!(kept_texts(&data), [b, a]);
    in_both_themes(&seat, &pictures, "note-deleted");

    // Undo puts back its text, its label and its place.
    let undone = seat.presses_in_composer("journal:undo");
    assert_eq!(notes(&undone), notes(&reopened), "As it was");
    assert_eq!(journal(&undone)["deleted"], Value::Null);
    assert_eq!(journal_layout(&undone)["deleted"], Value::Null);
    assert_eq!(kept_texts(&data), [b, c, a]);

    // Another deletion takes the place of the line: the note deleted first is gone.
    seat.presses_on_note(0, "delete");
    let twice = seat.presses_on_note(0, "delete");
    assert_eq!(note_texts(&twice), [a]);
    assert_eq!(journal(&twice)["deleted"]["place"], 0);
    let undone = seat.presses_in_composer("journal:undo");
    assert_eq!(note_texts(&undone), [c, a]);

    // Deleting the note being written gives its line's "Undo" the focus, and Enter undoes.
    seat.presses_in_composer("journal:note:0");
    let deleted = seat.presses_on_note(0, "delete");
    assert_eq!(note_texts(&deleted), [a]);
    assert_eq!(deleted["observation"]["composer"]["focus"], "journal:undo");
    let undone = seat.keys("Enter");
    assert_eq!(note_texts(&undone), [c, a]);
    assert_eq!(
        undone["observation"]["composer"]["focus"], "journal:note:0",
        "The note has the focus again"
    );

    // A note deleted when the window closes stays deleted, and its line is gone.
    seat.presses_in_composer(WORDS);
    seat.presses_on_note(1, "delete");
    seat.closes(&mut owner);
    let seat = Seat::opened(&mut owner, &data, &socket);
    let reopened = seat.until("the journal", |response| {
        response["observation"]["journal"]["count"] == 1
    });
    assert_eq!(note_texts(&reopened), [c]);
    assert_eq!(journal(&reopened)["deleted"], Value::Null);
    assert_eq!(journal_layout(&reopened)["deleted"], Value::Null);
}

/// The selection, as a response's report gives it.
fn selection(response: &Value) -> &Value {
    &response["observation"]["selection"]
}

/// Where the selection's choices, the marked entry and the words of the entries in view stand,
/// as a response's layout gives them.
fn selection_layout(response: &Value) -> &Value {
    &response["table"]["selection"]
}

/// The words of `text`, each as the places of its first character and of the one after its
/// last: the window counts characters, not bytes.
fn word_places(text: &str) -> Vec<(usize, usize)> {
    let mut words = Vec::new();
    let mut start = None;
    for (place, character) in text.chars().chain([' ']).enumerate() {
        match (character.is_whitespace(), start) {
            (false, None) => start = Some(place),
            (true, Some(begun)) => {
                words.push((begun, place));
                start = None;
            }
            _ => {}
        }
    }
    words
}

/// The characters of `text` from `start` to before `end`.
fn characters(text: &str, start: usize, end: usize) -> String {
    text.chars().skip(start).take(end - start).collect()
}

#[test]
fn words_dragged_in_one_entry_are_kept_or_copied_as_they_were_said_and_the_selection_outlasts_arrivals_and_a_change_of_look()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Moment {
        owner: _owner,
        gm: _gm,
        mut garrow,
        maren: _maren,
        seat,
        pictures,
        _folder,
        ..
    } = Moment::rebuilt("3072x1728");
    seat.until("Maren's say in beat 4", |response| {
        entries(&response["observation"]).last().map(String::as_str)
            == Some("Maren Esk (triangle): attempt")
    });
    let drafted = seat.types(WORDS, "Who keeps the wheel");

    // An entry in view whose words take more than one line on screen.
    let first = seat.settled();
    let stream = by_entry(&first["observation"]);
    let (top, bottom) = in_view(&first);
    let (index, rects) = (top as usize..=bottom as usize)
        .filter(|index| stream[*index]["kind"] != "attempt" && stream[*index]["text"].is_string())
        .filter_map(|index| {
            let shown = selection_layout(&first)["words"].as_array().unwrap();
            shown.iter().find(|each| each["entry"] == index)?;
            let rects = words_at(&first, index);
            let lines = rects.iter().filter(|at| at[1] > rects[0][1] + 1.0).count();
            (lines >= 2 && rects.len() >= 6).then_some((index, rects))
        })
        .next()
        .unwrap_or_else(|| {
            panic!(
                "An entry in view on two lines or more: {:#}",
                selection_layout(&first)
            )
        });
    let text = stream[index]["text"].as_str().unwrap().to_owned();
    let places = word_places(&text);
    assert_eq!(places.len(), rects.len(), "{text:?}");
    // From the second word of its first line to the second of its next: across the line
    // break the screen puts there, which is a space where the words were said.
    let next_line = rects
        .iter()
        .position(|at| at[1] > rects[0][1] + 1.0)
        .unwrap();
    let last = next_line + 1;
    let end = rects[last];
    let dragged = seat.drags(index, 1, (end[0] + end[2] - 1.0, end[1] + end[3] / 2.0));
    let expected = characters(&text, places[1].0, places[last].1);
    assert_eq!(
        selection(&dragged)["entry"],
        index,
        "{:#}",
        selection(&dragged)
    );
    assert_eq!(selection(&dragged)["words"], expected.as_str());
    assert!(
        !expected.contains('\n'),
        "The screen's line break is not in the words: {expected:?}"
    );

    // Three choices stand above the words, whole.
    let bar = &selection_layout(&dragged)["choices"];
    assert_eq!(bar["whole"], true, "{bar:#}");
    let names: Vec<&str> = bar["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|choice| choice["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["selection:keep", "selection:all", "selection:copy"]);
    let at = rect(&bar["at"]);
    assert!(
        at[1] + at[3] <= rects[1][1],
        "The choices stand above the selection's first line: {at:?} over {:?}",
        rects[1]
    );

    // The selection outlasts a change of theme, an arriving entry and a change of size.
    in_both_themes(&seat, &pictures, "selection");
    let speaking = std::thread::spawn(move || {
        says(
            &mut garrow,
            4,
            json!({"words": "Then I take the yard, and the stair with it.", "attempt": "Goes back out to the gate."}),
        );
        garrow
    });
    let _garrow = speaking.join().unwrap();
    let arrived = seat.until("Garrow's say", garrow_has_spoken);
    assert_eq!(
        selection(&arrived)["words"],
        expected.as_str(),
        "after an arrival"
    );
    assert!(
        arrived["observation"]["composer"]["focus"].is_null(),
        "The selection holds the keyboard though the composer was drawn again: {:#}",
        arrived["observation"]["composer"]
    );
    seat.looks("text-larger");
    let larger = seat.settled();
    assert_eq!(
        selection(&larger)["words"],
        expected.as_str(),
        "at a larger text size"
    );
    assert_eq!(selection_layout(&larger)["choices"]["whole"], true);
    seat.looks("text-smaller");

    // Copy takes the words as they were said, and the selection stays.
    let copied = seat.presses_in_composer("selection:copy");
    assert_eq!(selection(&copied)["copied"]["words"], expected.as_str());
    assert_eq!(selection(&copied)["words"], expected.as_str());

    // Keeping the words moves nothing: the draft, the focus and the stream's place stay,
    // and the journal has them at its end, labelled as the entry they were said in.
    let before = seat.settled();
    let count = notes(&before).len();
    let pressed = seat.activates("selection:keep");
    assert_eq!(pressed["status"], "activated", "{pressed:#}");
    let flying = seat.observed();
    let flights = selection_layout(&flying)["flights"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(
        flights.len(),
        1,
        "The words cross to the journal: {flights:#?}"
    );
    assert_eq!(flights[0]["words"], expected.as_str());
    let kept = seat.settled();
    assert_eq!(
        kept["settled"], true,
        "Nothing waits for the motion: {kept:#}"
    );
    assert_eq!(notes(&kept).len(), count + 1);
    let note = notes(&kept).last().unwrap().clone();
    assert_eq!(note["text"], expected.as_str(), "{note:#}");
    assert_eq!(note["kept"]["entry"], index, "{note:#}");
    let beat = stream[..index]
        .iter()
        .rev()
        .find_map(|item| item["rule"].as_str()?.strip_prefix("Beat "))
        .expect("The entry stands under its beat's rule");
    let speaker = stream[index]["speaker"].as_str().unwrap();
    assert_eq!(note["label"], format!("{speaker} \u{b7} beat {beat}"));
    assert_eq!(
        kept["observation"]["composer"], drafted["observation"]["composer"],
        "Keeping leaves the draft and the focus as they were"
    );
    for what in ["stream", "view", "top", "in_view", "composer"] {
        assert_eq!(
            kept["table"][what], before["table"][what],
            "Keeping moved the {what}"
        );
    }
    assert!(
        selection(&kept)["entry"].is_null(),
        "Keeping ends the selection"
    );
    let landed = seat.advances(45);
    assert_eq!(
        selection_layout(&landed)["flights"],
        json!([]),
        "In about half a second the words have landed"
    );

    // Keep it all keeps the whole entry the words were selected in: here an attempt, which
    // is an entry of its own beside its say.
    let shown = by_entry(&kept["observation"]);
    let attempt = shown
        .iter()
        .rposition(|item| item["kind"] == "attempt")
        .expect("Maren's attempt");
    let attempt_text = shown[attempt]["text"].as_str().unwrap().to_owned();
    let second = words_at(&kept, attempt)[1];
    seat.drags(
        attempt,
        0,
        (second[0] + second[2] - 1.0, second[1] + second[3] / 2.0),
    );
    let all = seat.presses_in_composer("selection:all");
    let note = notes(&all).last().unwrap().clone();
    assert_eq!(note["text"], attempt_text.as_str(), "{note:#}");
    assert_eq!(note["kept"]["entry"], attempt);
    assert_eq!(note["kept"]["kind"], "attempt");

    // A drag that runs on into the next entry selects only in the one it began in; Escape
    // ends it and gives the focus back.
    let below = words_at(&all, index + 1);
    let into = seat.drags(
        index,
        0,
        (below[2][0] + 2.0, below[2][1] + below[2][3] / 2.0),
    );
    assert_eq!(selection(&into)["entry"], index, "{:#}", selection(&into));
    let within = selection(&into)["words"].as_str().unwrap().to_owned();
    assert!(
        text.starts_with(&within) && !within.is_empty(),
        "{within:?} of {text:?}"
    );
    let ended = seat.keys("Escape");
    assert!(
        selection(&ended)["entry"].is_null(),
        "{:#}",
        selection(&ended)
    );
    assert_eq!(ended["observation"]["composer"]["focus"], WORDS);
    assert!(selection_layout(&ended)["choices"].is_null());
}
