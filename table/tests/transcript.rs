//! The transcript of a played scene, as the owner asks for it: the real `campaign` command,
//! with `--transcript`, on a table's store in a scratch data folder (spec #205, "The
//! transcript"). The documents expected, `transcript/divided.md` and
//! `transcript/before_places.md`, were written by hand from the scenes and the foundations
//! before there was a transcript. `window/tests/sitting.rs` asks for one in a real sitting,
//! beside its window and its seats.

#[allow(dead_code)]
mod sample;
mod scene;
mod support;

use campaign_table::arrangement::{Arranged, Arrangement, Played};
use campaign_table::scene::{FREE_PLAY, GM, Scene as Written};
use campaign_table::{Caller, Clock, Table, rehearsal};
use scene::{SUCCEEDS, Scene};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use support::free::{
    goes, heard, hides, narration, notices, opening, outcome, speech, told_in, told_to, unnoticed,
};

const LANDING: &str = "At the landing";
const MILL: &str = "In the mill";

const ENDED: &str = include_str!("from_before/ended.sql");
const UNFINISHED: &str = include_str!("from_before/unfinished.sql");

/// The owner's machine, as far as the command reads it: a data folder with the tables set up
/// in it, each kept beside the list.
struct Machine {
    dir: tempfile::TempDir,
}

impl Machine {
    /// A machine where nothing is set up.
    fn new() -> Self {
        let machine = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir(machine.data()).unwrap();
        machine
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("campaign-unfolded")
    }

    fn store(&self, name: &str) -> PathBuf {
        self.data().join(format!("{name}.sqlite"))
    }

    fn document(&self, name: &str) -> PathBuf {
        self.data().join(format!("{name}.transcript.md"))
    }

    /// The table `name`, which plays `scene`, is the last one opened.
    fn opened_last(&self, name: &str, scene: Played) {
        let arranged = Arranged {
            store: self.store(name),
            scene,
            character: "ilse".to_owned(),
        };
        Arrangement::change(&self.data(), |arrangement| {
            arrangement.tables.insert(name.to_owned(), arranged);
            arrangement.last = Some(name.to_owned());
        })
        .unwrap();
    }

    /// Run `campaign` with `args`: whether it succeeded, and all it wrote.
    fn campaign(&self, args: &[&str]) -> (bool, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_campaign"))
            .args(args)
            .env("XDG_DATA_HOME", self.dir.path())
            .env_remove("DISPLAY")
            .stdin(Stdio::null())
            .output()
            .expect("The command runs");
        let said = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(said).unwrap())
    }

    /// Every file in the data folder with what it holds.
    fn kept(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut kept: Vec<(PathBuf, Vec<u8>)> = std::fs::read_dir(self.data())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .map(|path| (path.clone(), std::fs::read(path).unwrap()))
            .collect();
        kept.sort();
        kept
    }

    /// Ask for a transcript with `args`, which is refused in the words `why`, and changes and
    /// makes no file.
    fn refuses(&self, args: &[&str], why: &str) {
        let before = self.kept();
        let (wrote, said) = self.campaign(args);
        assert!(!wrote, "{said}");
        assert_eq!(said, format!("campaign: {why}\n"));
        assert!(before == self.kept(), "{args:?} changed a file");
    }

    /// Ask for the transcript of the table `name` with `args`: the document written, the only
    /// file that is changed or made.
    fn writes(&self, args: &[&str], name: &str) -> String {
        let document = self.document(name);
        let others = || {
            let mut kept = self.kept();
            kept.retain(|(path, _)| *path != document);
            kept
        };
        let before = others();
        let (wrote, said) = self.campaign(args);
        assert!(wrote, "{said}");
        assert_eq!(
            said,
            format!(
                "The transcript of the table {name} is written: {}\nIt shows everything your \
                 character missed, and only you can read it.\n",
                document.display()
            )
        );
        assert!(before == others(), "{args:?} changed another file");
        let mode = std::fs::metadata(&document).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        std::fs::read_to_string(document).unwrap()
    }
}

/// What the command says of a scene that goes on at the table `name`.
fn goes_on(name: &str) -> String {
    format!(
        "The scene at the table {name} has not ended, so nothing is written: its transcript \
         would show what your character has not perceived. End the scene first, also one you \
         have only left for now."
    )
}

fn landing(words: &str) -> Value {
    told_in(LANDING, narration(words))
}

fn mill(words: &str) -> Value {
    told_in(MILL, narration(words))
}

/// Play the scene that `transcript/divided.md` tells, but for its end.
fn divided(scene: &mut Scene) {
    let resolves = |scene: &mut Scene, beat: u64, pc: &str, parts: &[Value]| {
        scene.does("gm", "resolve", outcome(beat, pc, parts));
    };
    scene.does(
        "gm",
        "open_beat",
        opening(
            1,
            &[
                goes(&["Ilse", "Garrow", "Maren"], LANDING),
                landing("Rain on the river.\n\n## Beat 9 is no heading, *nor is this* stressed."),
                told_in(LANDING, speech("Odile Fenn", "Mind the ropes.")),
                told_to(&["Maren"], narration("The mule's eye is dull.")),
            ],
        ),
    );
    scene.does("ilse", "ask", json!({"beat": 1, "words": "Is it deep?"}));
    scene.gm_answers("Waist deep.");
    let aloud = json!({"beat": 1, "words": "Hold it steady.", "attempt": "Untie the raft."});
    scene.does("ilse", "say", aloud);
    let whisper = json!({"beat": 1, "words": "She drinks.", "to": "Maren", "pass": true});
    scene.does("garrow", "say", whisper);
    let both = json!({"beat": 1, "attempt": "Walk up to the mill.", "hidden": "Pocket the key."});
    scene.does("maren", "say", both);
    let asks = json!({"beat": 1, "pc": "Ilse", "words": "By hand?"});
    scene.does("gm", "ask_about_attempt", asks);
    let answers = json!({"beat": 1, "words": "With a knife."});
    scene.does("ilse", "answer_gm", answers);
    let check = json!({"beat": 1, "pc": "Ilse", "difficulty": "likely", "risk": "The raft goes."});
    scene.does("gm", "call_check", check);
    scene.does("ilse", "roll_dice", json!({"beat": 1}));
    let purse = told_to(&["Garrow"], narration("Your purse is lighter."));
    resolves(scene, 1, "Ilse", &[landing("The knot parts."), purse]);
    resolves(
        scene,
        1,
        "Maren",
        &[
            landing("Maren walks up the path."),
            unnoticed(&["Garrow"], goes(&["Maren"], MILL)),
            mill("The mill is dark."),
            told_to(&["Ilse", "Maren"], narration("An owl calls.")),
        ],
    );

    let crash = heard("the mill", landing("A crash."));
    scene.does("gm", "open_beat", opening(2, &[crash]));
    let lamp = json!({"beat": 2, "words": "Anyone?", "attempt": "Light a lamp."});
    scene.does("maren", "say", lamp);
    let gone =
        json!({"beat": 2, "words": "Stay close.", "to": "Maren", "attempt": "Swim to the raft."});
    scene.does("garrow", "say", gone);
    scene.does("ilse", "say", json!({"beat": 2, "pass": true}));
    let calls = heard("the mill", told_in(LANDING, speech("Maren", "Anyone?")));
    resolves(scene, 2, "Maren", &[mill("The lamp catches."), calls]);
    let asks = json!({"beat": 2, "pc": "Garrow", "words": "In boots?"});
    scene.does("gm", "ask_about_attempt", asks);
    scene.does("garrow", "withdraw_attempt", json!({"beat": 2}));

    let hiding = [
        goes(&["Garrow"], MILL),
        hides(&["Maren"], &["Garrow"]),
        mill("Dust hangs in the light."),
    ];
    scene.does("gm", "open_beat", opening(3, &hiding));
    let sacks = json!({"beat": 3, "attempt": "Search the sacks."});
    scene.does("garrow", "say", sacks);
    let breath = json!({"beat": 3, "hidden": "Hold her breath."});
    scene.does("maren", "say", breath);
    scene.does("ilse", "say", json!({"beat": 3, "pass": true}));
    let sleeve = [notices(&["Garrow"], &["Maren"]), mill("Her sleeve shows.")];
    resolves(scene, 3, "Garrow", &sleeve);
    let burn = told_to(&["Maren"], narration("Your lungs burn."));
    resolves(scene, 3, "Maren", &[burn]);
    scene.does("gm", "open_beat", opening(4, &[]));
}

/// `text` without its letters' case, its punctuation and its line breaks: its words alone.
fn words(text: &str) -> String {
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words: Vec<String> = words
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    format!(" {} ", words.join(" "))
}

/// Check that `document` holds no line of `hidden`, each of which is somebody's to know and
/// was never told at the table. No message quotes it.
fn holds_none(document: &str, hidden: &[String]) {
    assert!(!hidden.is_empty());
    let document = words(document);
    for (at, line) in hidden.iter().enumerate() {
        assert!(words(line).len() > 2, "Line {at} has no words to look for");
        assert!(!document.contains(&words(line)), "Line {at} is in it");
    }
}

/// What `scene` gives its seats apart from what is told at the table: the GM's preparation,
/// what each seat alone knows as it starts, and what is written of the characters.
fn beyond_the_table(scene: &Written) -> Vec<String> {
    let mut beyond: Vec<String> = scene.senses().iter().map(|it| it.text.to_owned()).collect();
    beyond.extend(scene.preparation().iter().map(|note| (*note).to_owned()));
    beyond.extend(scene.secrets.iter().map(|secret| secret.fact.to_owned()));
    let texts = scene.common.iter().cloned();
    let parts = scene.dossiers.iter().flat_map(|dossier| &dossier.parts);
    let texts = texts.chain(parts.map(|part| part.text.clone()));
    beyond.extend(texts.flat_map(|text| sample::lines(&text)));
    beyond
}

#[test]
fn a_divided_scene_is_written_whole_once_it_has_ended_and_says_who_perceived_each_passage() {
    let machine = Machine::new();
    machine.opened_last("mill", Played::FreePlay);
    // The owner plays Ilse at the window.
    let mut scene = Scene::with_window(&machine.store("mill"), SUCCEEDS, "ilse");
    divided(&mut scene);

    // While it goes on, at a table that runs, and once the owner has left it for now.
    machine.refuses(&["--transcript"], &goes_on("mill"));
    machine.refuses(&["mill", "--transcript"], &goes_on("mill"));
    drop(scene);
    machine.refuses(&["--transcript"], &goes_on("mill"));

    let mut scene = Scene::with_window(&machine.store("mill"), SUCCEEDS, "ilse");
    let ilse = Caller::Owner { seat: "ilse" };
    scene.table.stop(ilse, "stop").unwrap();
    let journal = "Odile lies about the barrels.";
    std::fs::write(machine.data().join("mill.journal"), journal).unwrap();
    // An earlier transcript, which others can read, gives way to the new one.
    std::fs::write(machine.document("mill"), "An earlier one.").unwrap();
    let readable = std::fs::Permissions::from_mode(0o644);
    std::fs::set_permissions(machine.document("mill"), readable).unwrap();

    // The table is still open.
    let written = machine.writes(&["--transcript"], "mill");
    assert_eq!(written, include_str!("transcript/divided.md"));
    drop(scene);
    assert_eq!(machine.writes(&["mill", "--transcript"], "mill"), written);

    let store = rusqlite::Connection::open(machine.store("mill")).unwrap();
    let held = "SELECT credential FROM controls WHERE credential IS NOT NULL
                UNION SELECT client FROM controls WHERE client IS NOT NULL";
    let mut held = store.prepare(held).unwrap();
    let held = held.query_map([], |row| row.get(0)).unwrap();
    let mut hidden: Vec<String> = held.map(Result::unwrap).collect();
    let client = "codex".to_owned();
    assert!(hidden.contains(&client) && hidden.len() > 3, "{hidden:?}");
    hidden.push(journal.to_owned());
    hidden.extend(beyond_the_table(&FREE_PLAY));
    holds_none(&written, &hidden);
}

#[test]
fn an_opening_that_tells_moves_and_tells_again_leaves_everyone_in_the_place_the_window_shows() {
    let machine = Machine::new();
    machine.opened_last("mill", Played::FreePlay);
    let mut scene = Scene::with_window(&machine.store("mill"), SUCCEEDS, "ilse");
    let both = [
        goes(&["Ilse", "Garrow", "Maren"], LANDING),
        landing("Rain on the river."),
        goes(&["Garrow"], MILL),
        mill("The mill is dark."),
    ];
    scene.opens_with(1, &both);
    for seat in ["ilse", "garrow", "maren"] {
        scene.does(seat, "say", json!({"beat": 1, "pass": true}));
    }
    let all = [
        landing("The rain stops."),
        goes(&["Ilse", "Maren"], MILL),
        mill("It is dry here."),
    ];
    scene.opens_with(2, &all);
    let garrow = scene.view("garrow");
    let history = garrow["history"].as_array().unwrap().iter();
    let opened = history.filter(|entry| entry["kind"] == "opening");
    let places: Vec<&Value> = opened.map(|entry| &entry["place"]).collect();
    assert_eq!(places, [MILL, MILL]);
    let ilse = Caller::Owner { seat: "ilse" };
    scene.table.stop(ilse, "stop").unwrap();

    let written = machine.writes(&["--transcript"], "mill");
    let beats = &written[written.find("## Beat 1").unwrap()..written.find("## The end").unwrap()];
    assert_eq!(
        beats,
        "## Beat 1

### At the landing

*Here as the beat opens: Ilse Varrow and Maren Esk.*

- Rain on the river.

- *Garrow Teague goes to \"In the mill\".*

- *(Between Ilse Varrow and the GM)* **Ilse Varrow passes.**

- *(Between Maren Esk and the GM)* **Maren Esk passes.**

### In the mill

*Here as the beat opens: Garrow Teague.*

- *Garrow Teague comes from \"At the landing\".*

- The mill is dark.

- *(Between Garrow Teague and the GM)* **Garrow Teague passes.**

## Beat 2

### In the mill

*Here as the beat opens: Ilse Varrow, Garrow Teague and Maren Esk.*

- *Ilse Varrow comes from \"At the landing\".*

- *Maren Esk comes from \"At the landing\".*

- It is dry here.

### At the landing

*Nobody is here as the beat opens.*

- The rain stops.

- *Ilse Varrow goes to \"In the mill\".*

- *Maren Esk goes to \"In the mill\".*

"
    );
}

#[test]
fn a_scene_from_before_places_is_written_with_its_beats_and_who_was_told_each_passage() {
    let machine = Machine::new();
    for (name, sql) in [("unfinished", UNFINISHED), ("ended", ENDED)] {
        let store = rusqlite::Connection::open(machine.store(name)).unwrap();
        store.execute_batch(sql).unwrap();
        machine.opened_last(name, Played::FreePlay);
    }

    let written = machine.writes(&["--transcript"], "ended");
    assert_eq!(written, include_str!("transcript/before_places.md"));
    machine.refuses(&["unfinished", "--transcript"], &goes_on("unfinished"));
    // The store is as the old build left it, at its own schema.
    let store = rusqlite::Connection::open(machine.store("ended")).unwrap();
    let schema = "SELECT value FROM meta WHERE key = 'schema'";
    let schema: String = store.query_row(schema, [], |row| row.get(0)).unwrap();
    assert_eq!(schema, "5");
}

#[test]
fn a_rehearsals_transcript_holds_its_title_and_framing_and_nothing_else_written_for_a_seat() {
    let machine = Machine::new();
    let private = machine.dir.path().join("private");
    std::fs::create_dir(&private).unwrap();
    sample::pack(&private, &sample::situation());
    let situation = private.join("situation.json");
    machine.opened_last("barge", Played::Rehearsal(situation.clone()));
    let store = machine.store("barge");
    rehearsal::prepare(&situation, &store, &Clock::manual()).unwrap();
    let written_for = rehearsal::load(&situation, &store).unwrap().scene;
    let mut table = Table::open_scene(&store, written_for, Clock::manual()).unwrap();
    machine.refuses(&["--transcript"], &goes_on("barge"));
    let ilse = Caller::Owner { seat: "ilse" };
    table.stop(ilse, "stop").unwrap();

    let written = machine.writes(&["--transcript"], "barge");
    let (told, _) = written.split_once("*This is everything").unwrap();
    assert_eq!(
        told,
        format!("# {}\n\n{}\n\n", written_for.title, written_for.framing)
    );
    assert!(!written_for.senses().is_empty() && !written_for.dossiers.is_empty());
    assert!(written_for.secrets_of(GM).next().is_some());
    holds_none(&written, &beyond_the_table(written_for));
}

#[test]
fn a_table_with_no_scene_to_read_says_so_and_nothing_is_made() {
    let machine = Machine::new();
    let (wrote, said) = machine.campaign(&["--transcript"]);
    assert!(!wrote && said.contains("No table is set up yet."), "{said}");
    machine.opened_last("mill", Played::FreePlay);
    let store = machine.store("mill");
    let missing = format!(
        "The table's store, {}, is not there, so there is no scene to write.",
        store.display()
    );
    machine.refuses(&["--transcript"], &missing);
    machine.refuses(
        &["inn", "--transcript"],
        "No table is called inn. The tables set up are: mill. Set up another with --set-up inn.",
    );
    // Made by a start that ended before the scene began.
    std::fs::write(&store, "").unwrap();
    let empty = format!(
        "The table's store, {}, holds no scene yet, so there is none to write.",
        store.display()
    );
    machine.refuses(&["--transcript"], &empty);
    let (wrote, said) = machine.campaign(&["mill", "--transcript", "again"]);
    assert!(!wrote && said.contains("usage: campaign"), "{said}");
    // Another scene's store, and one that is no store.
    let other = "INSERT INTO meta VALUES ('scene', 'another'), ('schema', '6')";
    let kept = rusqlite::Connection::open(&store).unwrap();
    kept.execute_batch(&format!(
        "CREATE TABLE meta (key TEXT, value TEXT); {other}"
    ))
    .unwrap();
    drop(kept);
    let another = format!(
        "The table's store, {}, holds another scene than the table is set up for.",
        store.display()
    );
    machine.refuses(&["--transcript"], &another);
    std::fs::write(&store, "Ilse knows the way.".repeat(100)).unwrap();
    let before = machine.kept();
    let (wrote, said) = machine.campaign(&["--transcript"]);
    assert!(!wrote && said.contains("cannot be read"), "{said}");
    assert!(!said.contains("knows the way"), "{said}");
    assert!(before == machine.kept());
    assert!(!Path::exists(&machine.document("mill")));
}
