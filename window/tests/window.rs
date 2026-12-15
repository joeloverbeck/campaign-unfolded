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

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use support::free::{SEATED, acts, args, opens};
use support::play::{Agent, Owner};
use unfolded_seat_client::Connection;

/// One window's seat at a time: each renders on the GPU.
static ONE_WINDOW: Mutex<()> = Mutex::new(());

/// How long a window may take to start and to show what the table told it.
const PATIENCE: Duration = Duration::from_secs(120);

/// The window's report and layout as an agent seat reads them.
struct Seat {
    socket: PathBuf,
}

impl Seat {
    /// The owner types `/window`; the console starts the window program, which sits an
    /// agent seat of `size` at the window on `socket`, and the seat is ready.
    fn opened(owner: &mut Owner, data: &Path, socket: &Path) -> Self {
        let log = data.join("campaign-unfolded/free-play.window.log");
        let earlier = std::fs::read_to_string(&log).unwrap_or_default().len();
        owner.types("/window");
        owner.sees("Opening a window for Ilse Varrow.");
        let started = Instant::now();
        loop {
            let said = std::fs::read_to_string(&log).unwrap_or_default();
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
        Self {
            socket: socket.to_owned(),
        }
    }

    fn ask(&self, request: &Value) -> Value {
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
    fn settled(&self) -> Value {
        self.ask(&json!({"op": "settle"}))
    }

    /// Settle until the window's report shows what `done` looks for: that response.
    fn until(&self, what: &str, done: impl Fn(&Value) -> bool) -> Value {
        let started = Instant::now();
        loop {
            let response = self.settled();
            if response["settled"] == true && done(&response["observation"]) {
                return response;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The window never showed {what}: {:#}",
                response["observation"]
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The window closes, and the console plays Ilse again.
    fn closes(self, owner: &mut Owner) {
        let response = self.ask(&json!({"op": "quit"}));
        assert_eq!(response["status"], "bye", "{response:#}");
        owner.sees("The window no longer plays Ilse Varrow: you play Ilse Varrow here again.");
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

    /// The window's picture, written to `path`.
    fn captures(&self, path: &Path) -> Vec<u8> {
        let response = self.ask(&json!({"op": "capture", "path": path}));
        assert_eq!(response["status"], "captured", "{response:#}");
        image::open(path)
            .expect("The window's picture is a PNG")
            .to_rgb8()
            .into_raw()
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        if let Ok(connection) = Connection::open(&self.socket) {
            let _ = connection.ask(r#"{"op":"quit"}"#, || Ok::<(), ()>(()));
        }
    }
}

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

/// The GM tells what follows `pc`'s attempt in `beat`.
fn follows(gm: &mut Agent, beat: u64, pc: &str, parts: Value) {
    acts(
        gm,
        "narrate_outcome",
        json!({"beat": beat, "pc": pc, "parts": parts}),
    );
}

impl Moment {
    /// Beat 3 has finished and beat 4 is open, as the studies' moment has it, at Sallow
    /// Mill: in beat 3 the GM narrated and Odile Fenn spoke in the GM's voice; Ilse asked
    /// the GM a question and was answered; Maren spoke and passed; Garrow spoke privately
    /// to Ilse and declared an attempt; Ilse spoke aloud and declared an attempt, the GM
    /// called a check on it, the table rolled, and the GM told what followed. In beat 4 the
    /// GM has spoken and Maren has had her say; the table waits for Garrow's and Ilse's.
    /// Beat 2 holds what the studies do not: a clarification and its answer, a check
    /// withdrawn and another PC's outcome. The window, at `size`, opens on it.
    fn rebuilt(size: &str) -> Self {
        let folder = tempfile::Builder::new().prefix("cw-").tempdir().unwrap();
        let data = folder.path();
        let socket = data.join("window.sock");
        let program = data.join("window-program");
        // The program the console starts: the window, sitting an agent seat in place of
        // a display.
        support::install_script(
            &program,
            &format!(
                "#!/usr/bin/env bash\nexec '{}' \"$@\" --agent-seat --seat-size {size} \
                 --socket '{}'\n",
                env!("CARGO_BIN_EXE_campaign-window"),
                socket.display()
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
        let (garrow_file, gm_file) = (garrow.clone(), gm.clone());
        let (mut gm, mut garrow, mut maren) = (
            Agent::launch(&gm),
            Agent::launch(&garrow),
            Agent::launch(&maren),
        );

        // Beat 1: everyone passes.
        opens(&mut gm, 1, "Rain drums on the yard of Sallow Mill.");
        says(&mut garrow, 1, json!({"pass": true}));
        says(&mut maren, 1, json!({"pass": true}));
        owner_says(&mut owner, 1, "/pass");

        // Beat 2: Maren's attempt is resolved; the GM asks Garrow about his, calls a
        // check on it, and Garrow withdraws it.
        opens(
            &mut gm,
            2,
            "The millrace roars under the boards, louder than before.",
        );
        says(
            &mut maren,
            2,
            json!({"attempt": "Climbs the ladder to the loft to look over the yard."}),
        );
        says(
            &mut garrow,
            2,
            json!({"words": "Someone has barred this from inside.",
                   "attempt": "Puts his shoulder to the barred door."}),
        );
        owner_says(&mut owner, 2, "/pass");
        follows(
            &mut gm,
            2,
            "Maren Esk",
            json!([{"words": "From the loft Maren sees one lamp lit, in the miller\u{2019}s house."}]),
        );
        acts(
            &mut gm,
            "ask_about_attempt",
            json!({"beat": 2, "pc": "Garrow Teague", "words": "Do you mean to break it, or only to test it?"}),
        );
        acts(
            &mut garrow,
            "answer_gm",
            json!({"beat": 2, "words": "Only to test it; I do not want the house woken."}),
        );
        acts(
            &mut gm,
            "call_check",
            json!({"beat": 2, "pc": "Garrow Teague", "difficulty": "unlikely",
                   "risk": "The bar splits loudly and wakes the house."}),
        );
        acts(&mut garrow, "withdraw_attempt", json!({"beat": 2}));

        // Beat 3: the studies' first beat.
        acts(
            &mut gm,
            "open_beat",
            json!({"beat": 3, "parts": [
                {"words": "The door opens a hand\u{2019}s width. Odile Fenn holds a lamp in the gap; her sleeve is wet to the elbow."},
                {"words": "Whatever you want, it can wait for daylight.", "speaker": "Odile Fenn"},
            ]}),
        );
        owner.sees("Needs your response: Your say in beat 3");
        owner.types("/ask Is her sleeve wet from the rain, or from the race?");
        owner.sees("Asked the GM");
        acts(
            &mut gm,
            "answer_question",
            json!({"question": 1, "kind": "can_tell",
                   "words": "From the race: there is flour paste on it, and rain does not carry flour."}),
        );
        says(
            &mut maren,
            3,
            json!({"words": "We only want the dry of your barn, mistress.", "pass": true}),
        );
        says(
            &mut garrow,
            3,
            json!({"words": "She has been at the wheel tonight. Watch her hands.",
                   "to": "Ilse Varrow",
                   "attempt": "Steps past the lamp to see into the mill behind her."}),
        );
        owner_says(
            &mut owner,
            3,
            "Mistress Fenn \u{2014} who else is awake under this roof? /attempt Watches her face while she answers, looking for the lie.",
        );
        follows(
            &mut gm,
            3,
            "Garrow Teague",
            json!([{"words": "Behind her, the great wheel turns though the sluice should be shut."}]),
        );
        acts(
            &mut gm,
            "call_check",
            json!({"beat": 3, "pc": "Ilse Varrow", "difficulty": "uncertain",
                   "risk": "Odile sees you weighing her, and shuts the door."}),
        );
        owner.sees("Needs your response: Roll the dice for your attempt in beat 3");
        owner.types("/roll");
        owner.sees("the GM tells what follows.");
        follows(
            &mut gm,
            3,
            "Ilse Varrow",
            json!([
                {"words": "She answers too quickly, and her eyes go to the wheel and back."},
                {"words": "No one. My brother sleeps like the dead.", "speaker": "Odile Fenn"},
            ]),
        );

        // Beat 4: the GM has spoken and Maren has had her say.
        opens(
            &mut gm,
            4,
            "From the loft above, a board creaks under a weight that is not the wind. What do you do?",
        );
        says(
            &mut maren,
            4,
            json!({"words": "Then we sleep in the barn, and no one crosses that yard tonight.",
                   "attempt": "Puts herself between Odile and the stair to the loft."}),
        );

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
        .map(|item| match item["rule"].as_str() {
            Some(rule) => format!("-- {rule} --"),
            None => {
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
        })
        .collect()
}

#[test]
fn the_window_shows_each_kind_of_entry_with_its_speaker_and_new_entries_as_they_arrive() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1280x720");
    let response = moment.seat.until("Maren's say in beat 4", |report| {
        entries(report).last().map(String::as_str) == Some("Maren Esk (triangle): attempt")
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
            "Garrow Teague (rounded square): pass",
            "Maren Esk (triangle): pass",
            "Ilse Varrow (circle): pass",
            "-- Beat 2 --",
            "The GM (hexagon): narration",
            "Maren Esk (triangle): attempt",
            "Garrow Teague (rounded square): words",
            "Garrow Teague (rounded square): attempt",
            "Ilse Varrow (circle): pass",
            "The GM (hexagon): outcome",
            "The GM (hexagon): narration",
            "The GM (hexagon): clarification",
            "Garrow Teague (rounded square): clarified",
            "The GM (hexagon): check",
            "Garrow Teague (rounded square): withdrawal",
            "-- Beat 3 --",
            "The GM (hexagon): narration",
            "Odile Fenn (diamond): speech",
            "Ilse Varrow (circle): question",
            "The GM (hexagon): answer",
            "Maren Esk (triangle): words",
            "Maren Esk (triangle): pass",
            "Garrow Teague (rounded square): words, private",
            "Garrow Teague (rounded square): attempt",
            "Ilse Varrow (circle): words",
            "Ilse Varrow (circle): attempt",
            "The GM (hexagon): outcome",
            "The GM (hexagon): narration",
            "The GM (hexagon): check",
            "Ilse Varrow (circle): roll",
            "The GM (hexagon): outcome",
            "The GM (hexagon): narration",
            "Odile Fenn (diamond): speech",
            "-- Beat 4 --",
            "The GM (hexagon): narration",
            "Maren Esk (triangle): words",
            "Maren Esk (triangle): attempt",
        ],
        "Each entry has its speaker's shape and name, and its kind"
    );
    // Words only some seats see name who sees them.
    let private = report["stream"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| !item["sees"].is_null())
        .unwrap();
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

    // A new entry appears as it arrives: Maren asks the GM a question, and it is answered.
    acts(
        &mut moment.maren,
        "ask_gm",
        json!({"beat": 4, "words": "Is the stair to the loft the only way up?"}),
    );
    moment.seat.until("Maren's question", |report| {
        entries(report).last().map(String::as_str) == Some("Maren Esk (triangle): question")
    });
    acts(
        &mut moment.gm,
        "answer_question",
        json!({"question": 2, "kind": "can_tell", "words": "There is a hoist door on the yard side, shut."}),
    );
    let answered = moment.seat.until("the GM's answer to Maren", |report| {
        entries(report).last().map(String::as_str) == Some("The GM (hexagon): answer")
    });
    assert_eq!(answered["table"]["follows_newest"], true);
    let _ = &mut moment.garrow;
}

#[test]
fn another_characters_question_for_the_gm_alone_is_in_neither_the_report_nor_the_picture() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1440x1600");
    let before = moment.seat.until("Maren's say in beat 4", |report| {
        entries(report).last().map(String::as_str) == Some("Maren Esk (triangle): attempt")
    });
    let pictured = moment
        .seat
        .captures(&moment.picture("before-the-question-alone.png"));

    // Garrow asks the GM alone, and the GM answers him alone.
    acts(
        &mut moment.garrow,
        "ask_gm",
        json!({"beat": 4, "words": "Does Odile carry a knife?", "alone": true}),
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
        "Garrow's question for the GM alone is not in the window's report"
    );
    assert!(
        moment
            .seat
            .captures(&moment.picture("after-the-question-alone.png"))
            == pictured,
        "Garrow's question for the GM alone is not in the window's picture"
    );

    // The control: Garrow asks the GM a question everyone sees, the same way.
    acts(
        &mut moment.garrow,
        "ask_gm",
        json!({"beat": 4, "words": "Does Odile carry a knife, that we can all see?"}),
    );
    std::thread::sleep(Duration::from_millis(500));
    let asked = moment.seat.until("what the table told it", |_| true);
    assert_eq!(
        entries(&asked["observation"]).last().map(String::as_str),
        Some("Garrow Teague (rounded square): question"),
        "A question everyone sees reaches the report"
    );
    assert!(
        moment
            .seat
            .captures(&moment.picture("after-a-question-for-everyone.png"))
            != pictured,
        "A question everyone sees changes the picture"
    );
    let _ = (&mut moment.owner, &mut moment.maren);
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
    let held = seat.until("Maren's say in beat 4", |report| {
        entries(report).last().map(String::as_str) == Some("Maren Esk (triangle): attempt")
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
    seat.until("Garrow's pass", |report| {
        report["waiting"] == json!(["Waiting for the say of Ilse Varrow."])
    });
    seat.closes(&mut owner);
    owner_says(&mut owner, 4, "/pass");
    let seat = Seat::opened(&mut owner, &data, &socket);
    let gm_waited = json!(["Waiting for the GM to resolve Maren Esk\u{2019}s attempt."]);
    let gm_held = seat.until("the GM awaited", |report| report["waiting"] == gm_waited);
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
fn a_window_left_open_after_the_scene_ends_says_so_and_the_stream_keeps_its_measure_in_a_larger_window()
 {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1920x1080");
    let open = moment.seat.until("Maren's say in beat 4", |report| {
        entries(report).last().map(String::as_str) == Some("Maren Esk (triangle): attempt")
    });
    // A larger window gives the stream no more width: its sides grow.
    let layout = &open["table"];
    assert_eq!(layout["viewport"], json!([1920.0, 1080.0]));
    assert_eq!(layout["stream"]["width"], layout["stream"]["measure"]);
    let width = layout["stream"]["width"].as_f64().unwrap();
    assert_eq!(
        layout["stream"]["left"].as_f64().unwrap(),
        (1920.0 - width) / 2.0
    );
    let revision = open["revision"].clone();
    moment
        .seat
        .captures(&moment.picture("the-studies-moment-1920x1080.png"));

    moment.owner.types("/stop");
    moment.owner.sees("The party stops here.");
    let ended = moment
        .seat
        .until("the scene's end", |report| report["state"] == "ended");
    let report = &ended["observation"];
    assert_eq!(
        report["notice"],
        json!({"title": "The scene has ended.",
               "body": "Nothing more is said here. Close the window when you have read it."})
    );
    assert_eq!(report["waiting"], json!([]), "Nothing is waited for");
    assert_ne!(
        ended["revision"], revision,
        "The window's revision moves at the end"
    );
    moment
        .seat
        .captures(&moment.picture("the-scene-has-ended-1920x1080.png"));
    let _ = (&mut moment.gm, &mut moment.garrow, &mut moment.maren);
}

#[test]
fn a_window_left_open_when_the_seat_is_no_longer_the_owners_to_play_says_so() {
    let _one = ONE_WINDOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut moment = Moment::rebuilt("1280x720");
    let open = moment.seat.until("Maren's say in beat 4", |report| {
        entries(report).last().map(String::as_str) == Some("Maren Esk (triangle): attempt")
    });
    let revision = open["revision"].clone();

    // A new entry arrives, which does not move the window's revision.
    acts(
        &mut moment.maren,
        "ask_gm",
        json!({"beat": 4, "words": "Is the stair to the loft the only way up?"}),
    );
    let asked = moment.seat.until("Maren's question", |report| {
        entries(report).last().map(String::as_str) == Some("Maren Esk (triangle): question")
    });
    assert_eq!(
        asked["revision"], revision,
        "An entry arriving keeps the revision"
    );

    moment.owner.types("/hand-over ilse");
    moment.owner.sees("Ilse Varrow");
    let gone = moment
        .seat
        .until("that the seat is no longer its", |report| {
            report["state"] == "not yours"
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
    let _ = (&mut moment.gm, &mut moment.garrow);
}

/// The look a response shows: its theme and its text size.
fn look_of(response: &Value) -> (String, f64) {
    let report = &response["observation"];
    (
        report["theme"].as_str().unwrap().to_owned(),
        report["text_size"].as_f64().unwrap(),
    )
}

/// The rail's controls a response lays out, which are all whole: inside the window and
/// unclipped.
fn assert_controls_whole(response: &Value) {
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
    } = Moment::rebuilt("1280x720");
    let size = "1280x720";
    // Each look's picture, named for its theme, its text size and the window's size.
    let picture = |response: &Value| {
        let (theme, text) = look_of(response);
        assert_controls_whole(response);
        std::fs::create_dir_all(&pictures).unwrap();
        seat.captures(&pictures.join(format!("{theme}-text-{text}x-{size}.png")))
    };
    let first = seat.until("Maren's say in beat 4", |report| {
        entries(report).last().map(String::as_str) == Some("Maren Esk (triangle): attempt")
    });
    assert_eq!(
        look_of(&first),
        ("dark".to_owned(), 1.0),
        "The window starts dark, at the studies' text size"
    );
    picture(&first);

    // The text size moves a step at a time, from the rail.
    let dark_smallest = seat.presses("text-smaller");
    assert_eq!(look_of(&dark_smallest), ("dark".to_owned(), 0.875));
    assert_eq!(
        look_of(&seat.presses("text-smaller")),
        ("dark".to_owned(), 0.875),
        "The smallest text size is the last"
    );
    let dark_smallest_pictured = picture(&dark_smallest);

    // The light theme has the same layout, in its own colours and marks.
    let light_smallest = seat.presses("theme-light");
    assert_eq!(look_of(&light_smallest), ("light".to_owned(), 0.875));
    assert_eq!(
        light_smallest["table"], dark_smallest["table"],
        "Both themes have one layout"
    );
    assert!(
        picture(&light_smallest) != dark_smallest_pictured,
        "The themes differ in what is drawn"
    );

    let light_first = seat.presses("text-larger");
    assert_eq!(look_of(&light_first), ("light".to_owned(), 1.0));
    picture(&light_first);
    // Four presses reach the largest size, and a fifth goes no further.
    let mut light_largest = seat.presses("text-larger");
    for _ in 1..5 {
        light_largest = seat.presses("text-larger");
    }
    assert_eq!(
        look_of(&light_largest),
        ("light".to_owned(), 1.5),
        "The largest text size is the last"
    );
    // A larger text size makes the stream's measure grow with it, and what it holds taller.
    let stream = |response: &Value, what: &str| response["table"]["stream"][what].as_f64().unwrap();
    assert_eq!(stream(&light_largest, "measure"), 1080.0);
    assert_eq!(stream(&light_largest, "width"), 1080.0);
    assert!(stream(&light_largest, "height") > stream(&light_first, "height"));
    assert!(stream(&light_first, "height") > stream(&light_smallest, "height"));
    picture(&light_largest);
    let dark_largest = seat.presses("theme-dark");
    assert_eq!(dark_largest["table"], light_largest["table"]);
    picture(&dark_largest);

    // The look is kept in the table's private data folder, readable by the owner alone.
    let light_kept = seat.presses("theme-light");
    let folder = data.join("campaign-unfolded");
    let kept = folder.join("window-look.json");
    let mode = |path: &Path| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    };
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&kept), 0o600);
    let held: Value = serde_json::from_str(&std::fs::read_to_string(&kept).unwrap()).unwrap();
    assert_eq!(held, json!({"theme": "light", "text_size": 1.5}));

    // Closed and opened again, the window has the look it was left in.
    seat.closes(&mut owner);
    let seat = Seat::opened(&mut owner, &data, &socket);
    let reopened = seat.until("Maren's say in beat 4", |report| {
        entries(report).last().map(String::as_str) == Some("Maren Esk (triangle): attempt")
    });
    assert_eq!(look_of(&reopened), ("light".to_owned(), 1.5));
    assert_eq!(reopened["table"], light_kept["table"]);
    let _ = (gm, garrow, maren, garrow_file, gm_file);
}
