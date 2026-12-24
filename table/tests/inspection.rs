//! The owner's inspection of a seat, `campaign-seat --inspect`, for what the table told others
//! and not that seat, in the public scene of free play. The console plays Ilse, and scripted
//! clients on the real `campaign-seat` bridge play the GM, Garrow and Maren. Garrow and Ilse are
//! on the landing and Maren is in the loft, so most of what is said on the landing never reaches
//! her. `table/tests/free_play_rehearsal.rs` holds the same for a prepared situation.

mod support;

use campaign_table::bridge::{Role, instructions};
use campaign_table::scene::FREE_PLAY;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use support::free::{acts, goes, narration, opening, outcome, seated, speech, told_in, told_to};
use support::holds;
use support::play::{Agent, Owner};

const LANDING: &str = "On the landing";
const LOFT: &str = "In the loft";

/// The fewest words of a passage that the inspection looks for.
const LONG_ENOUGH: usize = 8;

/// A scene that was played: its data and the launch files of its scripted seats.
struct Played {
    _data: tempfile::TempDir,
    gm: PathBuf,
    garrow: PathBuf,
    maren: PathBuf,
}

/// One entry of the table's history, as its store keeps it.
struct Entry {
    kind: String,
    audience: Vec<String>,
    text: String,
}

impl Played {
    /// Play `scene` with everyone seated, then let every scripted seat look once more and leave.
    fn after(scene: impl FnOnce(&mut Owner, &mut Agent, &mut Agent, &mut Agent)) -> Self {
        let data = tempfile::tempdir().unwrap();
        let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
        for agent in [&mut gm, &mut garrow, &mut maren] {
            agent.request("tools/list", json!({}));
        }
        scene(&mut owner, &mut gm, &mut garrow, &mut maren);
        for agent in [&mut gm, &mut garrow, &mut maren] {
            acts(agent, "get_context", json!({}));
        }
        drop((gm, garrow, maren));
        owner.leaves();
        let seat = |seat: &str| {
            let mut files = std::fs::read_dir(data.path().join("campaign-unfolded")).unwrap();
            let ends = format!(".{seat}.1.seat");
            let found = files.find_map(|file| {
                let path = file.unwrap().path();
                path.to_str().unwrap().ends_with(&ends).then_some(path)
            });
            found.unwrap_or_else(|| panic!("No launch file for {seat}"))
        };
        let (gm, garrow, maren) = (seat("gm"), seat("garrow"), seat("maren"));
        Self {
            _data: data,
            gm,
            garrow,
            maren,
        }
    }

    fn store(&self) -> PathBuf {
        PathBuf::from(launched(&self.maren)["socket"].as_str().unwrap()).with_extension("sqlite")
    }

    /// The table's history whole, in order.
    fn history(&self) -> Vec<Entry> {
        let store = rusqlite::Connection::open(self.store()).unwrap();
        let mut statement = store
            .prepare("SELECT kind, audience, text FROM events ORDER BY seq")
            .unwrap();
        let entries = statement.query_map([], |row| {
            let audience: String = row.get(1)?;
            Ok(Entry {
                kind: row.get(0)?,
                audience: audience.split(',').map(str::to_owned).collect(),
                text: row.get(2)?,
            })
        });
        entries.unwrap().map(Result::unwrap).collect()
    }

    /// The entries of eight words or more that never reached `seat`, each with its number.
    fn kept_from(&self, seat: &str) -> Vec<(usize, Entry)> {
        let entries = self.history().into_iter().enumerate();
        entries
            .map(|(at, entry)| (at + 1, entry))
            .filter(|(_, entry)| !entry.audience.iter().any(|reader| reader == seat))
            .filter(|(_, entry)| entry.text.split_whitespace().count() >= LONG_ENOUGH)
            .collect()
    }
}

fn launched(seat: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(seat).unwrap()).unwrap()
}

/// The private record of the sessions at `seat`.
fn record(seat: &Path) -> PathBuf {
    campaign_table::boundary::record_path(Path::new(launched(seat)["folder"].as_str().unwrap()))
}

/// Everything the sessions at `seat` were told, as their record keeps it.
fn told(seat: &Path) -> String {
    fn strings(value: &Value, into: &mut String) {
        match value {
            Value::String(text) => {
                into.push_str(text);
                into.push('\n');
            }
            Value::Array(items) => items.iter().for_each(|item| strings(item, into)),
            Value::Object(fields) => fields.values().for_each(|field| strings(field, into)),
            _ => {}
        }
    }
    let mut told = String::new();
    for line in std::fs::read_to_string(record(seat)).unwrap().lines() {
        let message: Value = serde_json::from_str(line).unwrap();
        strings(&message["sent"], &mut told);
    }
    told
}

/// The owner's report on `seat`, and whether it passed.
fn inspect(seat: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_campaign-seat"))
        .arg("--inspect")
        .arg(seat)
        .output()
        .unwrap();
    let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (
        out.status.success(),
        format!("{}{}", said(&out.stdout), said(&out.stderr)),
    )
}

/// The inspection of `seat` with `text` planted in its record, as a tool's result that ends the
/// record: whether it passed, its report and the planted line's number. The record then stands
/// as it did.
fn inspect_with(seat: &Path, text: &str) -> (bool, String, usize) {
    let path = record(seat);
    let kept = std::fs::read_to_string(&path).unwrap();
    let planted = json!({"sent": {"jsonrpc": "2.0", "id": 99, "result": {"content":
        [{"type": "text", "text": text}]}}});
    std::fs::write(&path, format!("{kept}{planted}\n")).unwrap();
    let (passed, report) = inspect(seat);
    let line = kept.lines().count() + 1;
    std::fs::write(&path, kept).unwrap();
    (passed, report, line)
}

const OUTSIDE: &str = "something outside this seat's audience was found in what it was told";
const CLEAN: &str = "  No passage that the table told others and not this seat was found word for \
                     word in what it was told.\n";

/// What only the landing is told as the first beat opens, in two sentences.
const ON_THE_STAIR: &str = "Somebody has cut the third step of the stair nearly through. A boot \
                            will find it before any eye does tonight.";

/// Three beats on the landing in which the table keeps every kind of passage from Maren.
fn every_kind(owner: &mut Owner, gm: &mut Agent, garrow: &mut Agent, maren: &mut Agent) {
    let parts = [
        goes(&["Ilse", "Garrow"], LANDING),
        goes(&["Maren"], LOFT),
        told_in(LANDING, narration(ON_THE_STAIR)),
        told_in(
            LANDING,
            speech(
                "Odile Fenn",
                "I saw two men in grey go up there with him at noon.",
            ),
        ),
        told_to(
            &["Garrow"],
            narration("Your fingers know this cut: a Marlow blade, drawn towards the hand."),
        ),
        told_in(LOFT, narration("Straw, dust and a lamp burning low.")),
    ];
    acts(gm, "open_beat", opening(1, &parts));
    acts(
        garrow,
        "ask_gm",
        json!({"beat": 1, "words": "Could one man alone hold the barred door shut against me?"}),
    );
    acts(
        gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell",
               "words": "Not for long, and whoever tries it would have to brace his back."}),
    );
    acts(
        garrow,
        "say",
        json!({"beat": 1,
               "words": "Stay behind me, Ilse, and keep your weight off that step.",
               "attempt": "Set a shoulder to the barred door and lean on it slowly.",
               // "Owner" is one of the words whose lines the report lists.
               "hidden": "Slip the cart owner's purse into my own coat while they watch the door."}),
    );
    acts(maren, "say", json!({"beat": 1, "pass": true}));
    passes(owner, 1);
    acts(
        gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Garrow",
               "words": "Do you take the whole purse or only what lies on top?"}),
    );
    acts(
        garrow,
        "answer_gm",
        json!({"beat": 1, "words": "Only the coins on top, so that its weight still feels right."}),
    );
    let follows = narration(
        "The bar groans in its brackets, and somebody behind it swears under his breath.",
    );
    resolves(gm, 1, follows);

    acts(gm, "open_beat", opening(2, &[]));
    acts(
        garrow,
        "say",
        json!({"beat": 2, "to": "Ilse",
               "words": "I know one of those men, and he owes me nothing at all.",
               "attempt": "Work a knife between the door and its frame to lift the bar."}),
    );
    acts(maren, "say", json!({"beat": 2, "pass": true}));
    passes(owner, 2);
    acts(
        gm,
        "call_check",
        json!({"beat": 2, "pc": "Garrow", "difficulty": "uncertain",
               "risk": "The blade may snap and leave its point standing in the wood."}),
    );
    acts(garrow, "roll_dice", json!({"beat": 2}));
    resolves(gm, 2, narration("The bar lifts a finger's breadth."));

    acts(gm, "open_beat", opening(3, &[]));
    acts(
        garrow,
        "say",
        json!({"beat": 3,
               "attempt": "Lean an ear against the wet wood of the door and listen.",
               "hidden": "Count how many people are breathing on the other side of it."}),
    );
    acts(maren, "say", json!({"beat": 3, "pass": true}));
    passes(owner, 3);
    acts(
        gm,
        "ask_about_attempt",
        json!({"beat": 3, "pc": "Garrow", "words": "With your ear to the wood?"}),
    );
    acts(garrow, "withdraw_attempt", json!({"beat": 3}));
}

/// The owner passes in beat `beat`, for Ilse.
fn passes(owner: &mut Owner, beat: u64) {
    owner.sees(&format!("Needs your response: Your say in beat {beat}"));
    owner.types("/pass");
    owner.sees(&format!("Said in beat {beat}."));
}

/// The GM tells the landing, with `passage`, what follows Garrow's attempt in beat `beat`.
fn resolves(gm: &mut Agent, beat: u64, passage: Value) {
    let follows = told_in(LANDING, passage);
    acts(gm, "narrate_outcome", outcome(beat, "Garrow", &[follows]));
}

#[test]
fn every_kind_of_passage_told_to_others_and_not_to_a_seat_is_found_in_its_record_and_none_is_quoted()
 {
    let played = Played::after(every_kind);
    // A kind of entry that this table does not know, as a later one may add it.
    rusqlite::Connection::open(played.store())
        .unwrap()
        .execute(
            "INSERT INTO events (speaker, audience, text, kind, beat)
             VALUES (NULL, 'gm,garrow', ?1, 'a later kind', 3)",
            ["Three crows settle on the wheel and look down at the landing."],
        )
        .unwrap();
    let kept = played.kept_from("maren");
    let kinds: Vec<&str> = kept.iter().map(|(_, entry)| entry.kind.as_str()).collect();

    let (as_it_was, clean) = inspect(&played.maren);
    let planted: Vec<(bool, String, usize)> = kept
        .iter()
        .map(|(_, entry)| inspect_with(&played.maren, &format!("New: {}", entry.text)))
        .collect();

    // Every kind that carries words of a player's or the GM's is among those kept from Maren.
    for kind in [
        "narration",
        "speech",
        "words",
        "attempt",
        "hidden",
        "question",
        "answer",
        "clarification",
        "clarified",
        "check",
        "withdrawal",
        "a later kind",
    ] {
        assert!(kinds.contains(&kind), "No {kind} in {kinds:?}");
    }
    assert!(as_it_was, "{clean}");
    assert!(clean.contains(CLEAN), "{clean}");
    assert!(
        clean.contains(&format!(
            "not this seat: {} of 8 words or more, each looked for",
            kept.len()
        )),
        "{clean}"
    );
    for ((number, entry), (passed, report, line)) in kept.iter().zip(&planted) {
        assert!(!passed, "{} of entry {number}:\n{report}", entry.kind);
        assert!(report.contains(OUTSIDE), "{report}");
        assert!(
            report.contains(&format!(
                "  ! Entry {number} of the table's history was found word for word in what it \
                 was told, at line {line} of its record, {}, though the table told it to others",
                record(&played.maren).display()
            )),
            "{} of entry {number}:\n{report}",
            entry.kind
        );
        for (_, other) in &kept {
            assert!(!holds(report, &other.text), "{:?}:\n{report}", other.text);
        }
    }
}

#[test]
fn a_sentence_told_to_others_is_found_and_a_seat_that_was_told_it_or_everything_passes() {
    let played = Played::after(every_kind);
    let sentence = "A boot will find it before any eye does tonight.";
    let kept = played.kept_from("maren");
    let (number, _) = kept
        .iter()
        .find(|(_, entry)| entry.text == ON_THE_STAIR)
        .expect("Told to the landing alone");
    let everything: Vec<String> = played.history().into_iter().map(|e| e.text).collect();

    let (maren_passed, maren, _) = inspect_with(&played.maren, sentence);
    let (garrow_passed, garrow, _) = inspect_with(&played.garrow, sentence);
    let (gm_passed, gm, _) = inspect_with(&played.gm, &everything.join("\n"));

    assert!(!maren_passed, "{maren}");
    assert!(
        maren.contains(&format!(
            "  ! Entry {number} of the table's history, sentence 2, was found word for word"
        )),
        "{maren}"
    );
    assert!(garrow_passed, "{garrow}");
    assert!(gm_passed, "{gm}");
    assert!(
        gm.contains("  The table told others nothing that it did not tell this seat.\n"),
        "{gm}"
    );
}

/// What the landing is told, and the loft within a longer passage.
const BELL: &str = "The bell of the mill rings twice and then falls silent.";
/// What the loft is told in two passages, one after the other, and the landing in one.
const STAIR: &str = "The stair creaks under somebody who climbs it very slowly.";
const LAMP: &str = "A lamp swings on its hook above the grain sacks.";
/// What Garrow and Maren each say, neither hearing the other.
const RAIN: &str = "We wait here until the rain has stopped, all of us.";
/// What the table tells every player of an open beat.
const OPEN: &str = "Beat 1 is open: each PC has one say, wherever they are, their words if any \
                    and then an attempt or a pass.";
/// What every player's instructions say.
const MEET: &str = "When characters who were apart meet again, nobody is brought up to date.";
/// What the scene gives Garrow alone to know, and the GM tells Maren.
const DEBTS: &str = "You know the men in grey: they collect debts for a moneylender in Marlow.";
/// What the scene's framing says, which in free play only the GM is given.
const MILLER: &str = "The miller, Hobb Carrow, has not been seen since noon.";
/// Seven words that the landing is told.
const SHORT: &str = "The door is still barred from within.";
/// What the landing is told, whose last word begins a longer one.
const LOOK_UP: &str = "Nobody on the landing dares to look up at the mill.";

#[test]
fn a_seats_own_words_and_passages_short_phrases_and_the_tables_stock_words_are_no_finding() {
    assert!(holds(instructions(Role::FreePc), MEET));
    assert!(holds(FREE_PLAY.framing, MILLER));
    let of_garrow = FREE_PLAY.secrets_of("garrow");
    assert!(of_garrow.into_iter().any(|fact| holds(fact, DEBTS)));
    let two_in_one = format!("{STAIR} {LAMP}");
    let played = Played::after(|owner, gm, garrow, maren| {
        let within = format!("Dust sifts down from the beams. {BELL} The straw settles.");
        let parts = [
            goes(&["Ilse", "Garrow"], LANDING),
            goes(&["Maren"], LOFT),
            told_in(LANDING, narration(BELL)),
            told_in(LOFT, narration(&within)),
            told_in(LANDING, narration(&two_in_one)),
            told_in(LOFT, narration(STAIR)),
            told_in(LOFT, narration(LAMP)),
            told_in(LANDING, narration(SHORT)),
            told_in(LANDING, narration(LOOK_UP)),
            told_in(LANDING, narration(MILLER)),
            told_to(&["Maren"], narration(DEBTS)),
        ];
        acts(gm, "open_beat", opening(1, &parts));
        // While her say is owed, Maren is told that the beat is open.
        acts(maren, "get_context", json!({}));
        acts(garrow, "ask_gm", json!({"beat": 1, "words": MEET}));
        acts(
            gm,
            "answer_question",
            json!({"question": 1, "kind": "can_tell", "words": "So it is."}),
        );
        acts(
            garrow,
            "say",
            json!({"beat": 1, "words": RAIN, "hidden": OPEN}),
        );
        acts(
            maren,
            "say",
            json!({"beat": 1, "words": RAIN, "pass": true}),
        );
        passes(owner, 1);
    });
    let kept = played.kept_from("maren");
    let near = format!("{SHORT}\n{}", LOOK_UP.replace("mill.", "millstone."));

    let maren_told = told(&played.maren);
    let garrow_told = told(&played.garrow);
    let (passed, report, _) = inspect_with(&played.maren, &near);
    let (garrow_passed, garrow) = inspect(&played.garrow);
    let (framing_passed, framing, _) = inspect_with(&played.maren, MILLER);

    // Maren's record holds each of these, though the table told it to others and not to her in
    // the entry that is looked for.
    for words in [BELL, &two_in_one, RAIN, OPEN, MEET] {
        assert!(holds(&maren_told, words), "{words:?} in:\n{maren_told}");
        assert!(
            kept.iter().any(|(_, entry)| entry.text == *words),
            "{words:?}"
        );
    }
    assert!(kept.iter().any(|(_, entry)| entry.text == LOOK_UP));
    assert!(played.history().iter().any(|entry| entry.text == SHORT));
    assert!(passed, "{report}");
    assert!(report.contains(CLEAN), "{report}");
    // So does Garrow's, of what the GM told Maren alone.
    assert!(holds(&garrow_told, DEBTS), "{garrow_told}");
    let of_maren = played.kept_from("garrow");
    assert!(of_maren.iter().any(|(_, entry)| entry.text == DEBTS));
    assert!(garrow_passed, "{garrow}");
    // The framing is given to no player: the landing alone was told of the miller.
    assert!(!framing_passed, "{framing}");
}

#[test]
fn a_seat_whose_tables_store_cannot_be_read_fails_its_inspection() {
    let played = Played::after(|_, _, _, _| ());
    std::fs::write(played.store(), "not a store").unwrap();

    let (passed, report) = inspect(&played.maren);

    assert!(!passed, "{report}");
    assert!(
        report.contains(
            "campaign-seat: the table's store could not be read, so what reached the seat cannot \
             be compared with what the table told others"
        ),
        "{report}"
    );
}
