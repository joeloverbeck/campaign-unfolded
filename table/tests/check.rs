//! The stand-in check in free play, at the running table as the owner and the seats' tools
//! reach it: the `campaign-table` process on the public scene of free play, with the owner
//! typing at its console as Ilse, and the real `campaign-seat` bridge driven by scripted MCP
//! clients for the GM, Garrow and Maren. The GM calls a check on the attempt in hand with
//! how hard it is and what is at risk; the player rolls or withdraws; the table rolls two
//! six-sided dice, records them, and shows everyone present the dice, the number needed and
//! the result (docs/foundation/time-and-recovery.md, PACE-17; spec #40, "The stand-in
//! check"). A running table seeds each roll from the operating system, so what these tests
//! know of its dice is the rule: two dice from 1 to 6, their total, and the number each
//! difficulty needs. Named seeds, and the dice they give, are tried in this process.

mod support;

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::play::{Agent, Owner, PATIENCE};

/// The table's command line `line`, split into its arguments.
fn args(line: &str) -> Vec<&str> {
    line.split(' ').collect()
}

/// Call `tool`, which must not fail: what it answered.
fn acts(agent: &mut Agent, tool: &str, arguments: Value) -> String {
    let (answer, failed) = agent.calls(tool, arguments);
    assert!(!failed, "{tool}: {answer}");
    answer
}

/// Call `tool`, which the table must refuse: what it answered.
fn refused(agent: &mut Agent, tool: &str, arguments: Value) -> String {
    let (answer, failed) = agent.calls(tool, arguments);
    assert!(failed, "{tool} was not refused: {answer}");
    answer
}

/// The public scene of free play with the owner as Ilse, and the GM, Garrow and Maren
/// handed to stand-ins driven by scripted clients: the owner, the GM, Garrow and Maren.
fn seated(data: &Path) -> (Owner, Agent, Agent, Agent) {
    let line = "--free-play --seat ilse --hand-over gm --hand-over garrow --hand-over maren";
    let mut owner = Owner::launch(data, &args(line));
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    owner.sees("Nothing needs your response now.");
    (
        owner,
        Agent::launch(&gm),
        Agent::launch(&garrow),
        Agent::launch(&maren),
    )
}

/// The GM opens beat `beat` with `narration`.
fn opens(gm: &mut Agent, beat: u64, narration: &str) -> String {
    acts(
        gm,
        "open_beat",
        json!({"beat": beat, "parts": [{"words": narration}]}),
    )
}

const MILL: &str = "Rain drums on the yard of Sallow Mill.";
const LEVER: &str = "Lever the cart's wheel out of the rut with a fence post.";
const RISK: &str = "The post may snap and drop the cart on Maren's foot.";

/// A roll as a seat is told it: two dice, their total, the number needed and the result.
#[derive(Debug, PartialEq, Eq)]
struct Rolled {
    dice: [u32; 2],
    total: u32,
    needs: u32,
    success: bool,
}

/// The roll told after `label` in `text`, in the table's words: `A and B, T against N or
/// more: a success` or `a failure`.
fn rolled(text: &str, label: &str) -> Rolled {
    let at = text
        .find(label)
        .unwrap_or_else(|| panic!("No {label:?} in:\n{text}"));
    let told = text[at + label.len()..].lines().next().unwrap_or("");
    let numbers: Vec<u32> = told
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
    let result = &told[shape.len()..];
    let success = match result.split_once('.') {
        Some(("success", _)) => true,
        Some(("failure", _)) => false,
        _ => panic!("{result:?} is neither a success nor a failure"),
    };
    Rolled {
        dice: [first, second],
        total,
        needs,
        success,
    }
}

/// Every file under `folder`, by its path below it.
fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                found.push(path.strip_prefix(folder).unwrap().to_owned());
            }
        }
    }
    found.sort();
    found
}

#[test]
fn the_gm_calls_a_check_with_how_hard_and_what_is_at_risk_and_everyone_present_sees_the_recorded_roll()
 {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    opens(&mut gm, 1, MILL);
    acts(
        &mut maren,
        "say",
        json!({"beat": 1, "words": "Let me see that axle.", "attempt": LEVER}),
    );
    acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    owner.sees("Needs your response: Your say in beat 1");
    owner.types("/pass");
    owner.sees("Said in beat 1.");
    let before = files(data.path());

    let call = |difficulty: Value, risk: Value| json!({"beat": 1, "pc": "Maren Esk", "difficulty": difficulty, "risk": risk});
    let no_risk = refused(&mut gm, "call_check", call(json!("uncertain"), Value::Null));
    let blank_risk = refused(&mut gm, "call_check", call(json!("uncertain"), json!("  ")));
    let no_difficulty = refused(&mut gm, "call_check", call(Value::Null, json!(RISK)));
    let no_such = refused(&mut gm, "call_check", call(json!("hard"), json!(RISK)));
    let called = acts(&mut gm, "call_check", call(json!("uncertain"), json!(RISK)));
    let second = refused(&mut gm, "call_check", call(json!("likely"), json!(RISK)));
    let narrated_first = refused(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Maren Esk", "parts": [{"words": "The wheel lifts."}]}),
    );
    let maren_is_called = acts(&mut maren, "get_context", json!({}));
    let garrow_before = acts(&mut garrow, "get_context", json!({}));
    let ilse_before = owner.sees(&format!("At risk: {RISK}"));
    let roll = acts(&mut maren, "roll_dice", json!({"beat": 1}));
    let gm_after = acts(&mut gm, "get_context", json!({}));
    let garrow_after = acts(&mut garrow, "get_context", json!({}));
    let ilse_after = owner.sees(" against 8 or more: a ");
    let ilse_after = ilse_after + &owner.sees("\n");
    let resolved = acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Maren Esk", "parts": [{"words": "The post holds, or it does not."}]}),
    );
    let after = files(data.path());
    owner.leaves();

    // Both how hard the attempt is and what is at risk are required.
    for refusal in [&no_risk, &blank_risk] {
        assert!(
            refusal.contains("Name what Maren Esk can tell is at risk"),
            "{refusal}"
        );
    }
    for refusal in [&no_difficulty, &no_such] {
        assert!(
            refusal.contains(
                "Name how hard Maren Esk's attempt is: likely, 6 or more on two dice; \
                 uncertain, 8 or more; or unlikely, 10 or more."
            ),
            "{refusal}"
        );
    }
    assert!(
        called.contains(
            "You called a check on Maren Esk's attempt: uncertain, 8 or more on two dice. The \
             table waits for Maren Esk to roll or to withdraw the attempt."
        ),
        "{called}"
    );
    assert!(
        second.contains("One attempt has at most one check."),
        "{second}"
    );
    assert!(
        narrated_first.contains(
            "The table waits for Maren Esk to roll for your check or withdraw the attempt."
        ),
        "{narrated_first}"
    );
    assert!(
        maren_is_called.contains(&format!(
            "Needs your response: Roll the dice for your attempt in beat 1, or withdraw it. The \
             GM calls a check: uncertain, 8 or more on two dice. At risk: {RISK}"
        )),
        "{maren_is_called}"
    );
    // Everyone present sees the check called, and no dice before the player's choice.
    let check_told = format!(
        "The GM calls a check on Maren Esk's attempt: uncertain, 8 or more on two dice. At \
         risk: {RISK}"
    );
    for (who, seen) in [
        ("Maren", &maren_is_called),
        ("Garrow", &garrow_before),
        ("Ilse", &ilse_before),
    ] {
        assert!(
            seen.contains(&check_told),
            "{who} did not see the check:\n{seen}"
        );
        assert!(
            !seen.contains("Maren Esk rolls "),
            "{who} saw dice:\n{seen}"
        );
    }
    // The roll follows the rule for an uncertain check, and everyone present sees the
    // same dice.
    let told = rolled(&roll, "You rolled ");
    for die in told.dice {
        assert!((1..=6).contains(&die), "{roll}");
    }
    assert_eq!(told.total, told.dice[0] + told.dice[1], "{roll}");
    assert_eq!(told.needs, 8, "{roll}");
    assert_eq!(told.success, told.total >= 8, "{roll}");
    assert!(
        roll.contains("Everyone present sees the roll, and the GM tells what follows."),
        "{roll}"
    );
    for (who, seen) in [
        ("GM", &gm_after),
        ("Garrow", &garrow_after),
        ("Ilse", &ilse_after),
    ] {
        assert_eq!(rolled(seen, "Maren Esk rolls "), told, "{who}:\n{seen}");
    }
    // The GM tells what follows from the record.
    assert!(
        gm_after
            .contains("Needs your response: Resolve Maren Esk's attempt in beat 1 from its roll."),
        "{gm_after}"
    );
    assert_eq!(
        rolled(&gm_after, "from its roll. It rolled "),
        told,
        "{gm_after}"
    );
    assert!(
        resolved.contains("Maren Esk's attempt is resolved"),
        "{resolved}"
    );
    // The stand-in check writes nothing outside the table's own store.
    assert!(!before.is_empty());
    assert_eq!(after, before);
}

const AXLE: &str = "Let me see that axle.";
const DOOR: &str = "Shoulder the barred door.";
const WHEEL: &str = "Climb the wet mill wheel.";

/// Words that would tell a seat who or what controls a seat.
const CONTROL_WORDS: &str = "claude codex owner console human person controller agent session \
                             stand-in model";

/// The words of `CONTROL_WORDS` that `text` holds.
fn control_words(text: &str) -> Vec<&'static str> {
    let text = text.to_lowercase();
    let words = CONTROL_WORDS.split_whitespace();
    words.filter(|word| text.contains(word)).collect()
}

#[test]
fn a_withdrawal_at_a_check_leaves_the_words_and_nothing_is_withdrawn_clarified_or_checked_after_the_roll()
 {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    opens(&mut gm, 1, MILL);
    acts(
        &mut maren,
        "say",
        json!({"beat": 1, "words": AXLE, "attempt": LEVER}),
    );
    acts(&mut garrow, "say", json!({"beat": 1, "attempt": DOOR}));
    let ilse_first = owner.sees("Needs your response: Your say in beat 1");
    owner.types("/pass");
    let ilse_first = ilse_first + &owner.sees("Said in beat 1.");
    let check = |pc: &str, difficulty: &str| json!({"beat": 1, "pc": pc, "difficulty": difficulty, "risk": RISK});
    let ask = |pc: &str| json!({"beat": 1, "pc": pc, "words": "How, exactly?"});

    // Maren withdraws at the check: her words stand, and her attempt is not made.
    acts(&mut gm, "call_check", check("Maren Esk", "uncertain"));
    let clarified_late = refused(&mut gm, "ask_about_attempt", ask("Maren Esk"));
    let gm_rolls = gm.request(
        "tools/call",
        json!({"name": "roll_dice", "arguments": {"beat": 1}}),
    );
    let garrow_rolls_first = refused(&mut garrow, "roll_dice", json!({"beat": 1}));
    let withdrawn = acts(&mut maren, "withdraw_attempt", json!({"beat": 1}));
    let rolled_withdrawn = refused(&mut maren, "roll_dice", json!({"beat": 1}));
    let not_made = refused(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Maren Esk", "parts": [{"words": "The wheel lifts."}]}),
    );
    // Garrow's attempt: a clarification first, then the check and the roll.
    acts(&mut gm, "ask_about_attempt", ask("Garrow Teague"));
    let rolled_at_clarification = refused(&mut garrow, "roll_dice", json!({"beat": 1}));
    let checked_at_clarification = refused(&mut gm, "call_check", check("Garrow", "likely"));
    acts(
        &mut garrow,
        "answer_gm",
        json!({"beat": 1, "words": "With my shoulder, low."}),
    );
    acts(&mut gm, "call_check", check("Garrow", "unlikely"));
    let roll = acts(&mut garrow, "roll_dice", json!({"beat": 1}));
    let withdrawn_late = refused(&mut garrow, "withdraw_attempt", json!({"beat": 1}));
    let checked_again = refused(&mut gm, "call_check", check("Garrow", "likely"));
    let clarified_again = refused(&mut gm, "ask_about_attempt", ask("Garrow"));
    let gm_sees = acts(&mut gm, "get_context", json!({}));
    let ilse_sees = ilse_first + &owner.sees("Garrow Teague rolls ");
    let ilse_sees = ilse_sees + &owner.sees("\n");
    acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Garrow Teague", "parts": [{"words": "The bar groans."}]}),
    );
    // In beat 2, Ilse rolls at the console, twice, and cannot withdraw after.
    opens(&mut gm, 2, "The mule kicks at its traces.");
    acts(&mut maren, "say", json!({"beat": 2, "pass": true}));
    acts(&mut garrow, "say", json!({"beat": 2, "pass": true}));
    owner.sees("Needs your response: Your say in beat 2");
    owner.types(&format!("/attempt {WHEEL}"));
    owner.sees("Said in beat 2.");
    acts(
        &mut gm,
        "call_check",
        json!({"beat": 2, "pc": "Ilse", "difficulty": "likely", "risk": "A fall into the race."}),
    );
    let ilse_called = owner
        .sees("Needs your response: Roll the dice for your attempt in beat 2, or withdraw it.");
    owner.types("/roll");
    let ilse_rolled = owner.sees("the GM tells what follows.");
    owner.types("/roll");
    let ilse_again = owner.sees("the GM tells what follows.");
    owner.types("/withdraw");
    let ilse_withdraws_late = owner.sees("A player withdraws an attempt only while");
    let gm_after = acts(&mut gm, "get_context", json!({}));
    owner.leaves();

    assert!(
        clarified_late.contains(
            "You have called a check on Maren Esk's attempt: a clarification comes before the \
             check. The table waits for Maren Esk to roll for your check or withdraw the attempt."
        ),
        "{clarified_late}"
    );
    // The GM cannot roll: its seat has no such tool.
    assert_eq!(
        gm_rolls["error"]["message"], "Unknown tool: roll_dice",
        "{gm_rolls}"
    );
    assert!(
        garrow_rolls_first.contains(
            "Your attempt in beat 1 stands until the GM resolves it. You roll only when the GM \
             calls a check on your attempt."
        ),
        "{garrow_rolls_first}"
    );
    assert!(
        withdrawn
            .contains("You withdrew your attempt in beat 1. It is not made, and your words stand."),
        "{withdrawn}"
    );
    assert!(
        rolled_withdrawn.contains("You have withdrawn your attempt in beat 1."),
        "{rolled_withdrawn}"
    );
    assert!(
        not_made.contains("Maren Esk withdrew their attempt in beat 1: it is not made."),
        "{not_made}"
    );
    assert!(
        rolled_at_clarification.contains(
            "The GM's clarification of your attempt waits for you: answer it or withdraw the \
             attempt."
        ),
        "{rolled_at_clarification}"
    );
    assert!(
        checked_at_clarification.contains(
            "The table waits for Garrow Teague to answer your clarification or withdraw the \
             attempt. Call a check after that."
        ),
        "{checked_at_clarification}"
    );
    let told = rolled(&roll, "You rolled ");
    assert_eq!(told.needs, 10, "{roll}");
    assert!(
        withdrawn_late.contains(
            "You have rolled for your attempt in beat 1: nothing is withdrawn after the roll"
        ),
        "{withdrawn_late}"
    );
    assert!(
        checked_again.contains("One attempt has at most one check."),
        "{checked_again}"
    );
    assert!(
        checked_again.contains("Resolve Garrow Teague's attempt from its roll."),
        "{checked_again}"
    );
    assert!(
        clarified_again.contains("a clarification comes before the check"),
        "{clarified_again}"
    );
    // The withdrawn attempt's words stand, and everyone present sees the check and what
    // came of it.
    for (who, seen) in [("GM", &gm_sees), ("Ilse", &ilse_sees)] {
        for told in [
            format!("Maren Esk: \"{AXLE}\""),
            format!("Maren Esk withdraws the attempt: {LEVER}"),
            format!(
                "The GM calls a check on Garrow Teague's attempt: unlikely, 10 or more on two dice. At risk: {RISK}"
            ),
        ] {
            assert!(seen.contains(&told), "{who} did not see {told:?}:\n{seen}");
        }
        assert_eq!(rolled(seen, "Garrow Teague rolls "), told, "{who}");
    }
    assert!(
        gm_sees.contains(&format!(
            "  1. Maren Esk: {LEVER} (withdrawn)\n     The GM called a check: uncertain, 8 or \
             more on two dice. At risk: {RISK}\n  2. Garrow Teague: {DOOR} (in hand)\n"
        )),
        "{gm_sees}"
    );
    assert!(
        gm_sees.contains(&format!(
            "     The GM called a check: unlikely, 10 or more on two dice. At risk: {RISK}\n     \
             Garrow Teague rolled "
        )),
        "{gm_sees}"
    );
    // At the console, the roll is the owner's to make, once.
    assert!(
        ilse_called.contains(
            "The GM calls a check on Ilse Varrow's attempt: likely, 6 or more on two dice. At \
             risk: A fall into the race."
        ),
        "{ilse_called}"
    );
    let ilse_told = rolled(&ilse_rolled, "You rolled ");
    assert_eq!(ilse_told.needs, 6);
    assert_eq!(rolled(&ilse_again, "You rolled "), ilse_told);
    assert!(
        ilse_withdraws_late.contains("nothing is withdrawn after the roll"),
        "{ilse_withdraws_late}"
    );
    assert_eq!(rolled(&gm_after, "Ilse Varrow rolls "), ilse_told);
    assert_eq!(
        gm_after.matches("Ilse Varrow rolls ").count(),
        1,
        "{gm_after}"
    );
    for refusal in [
        &clarified_late,
        &garrow_rolls_first,
        &rolled_withdrawn,
        &rolled_at_clarification,
        &checked_at_clarification,
        &withdrawn_late,
        &checked_again,
        &clarified_again,
        &ilse_withdraws_late,
    ] {
        assert_eq!(control_words(refusal), Vec::<&str>::new(), "{refusal}");
    }
}

/// The file a seat's bridge is launched with, but whose socket loses the table's first
/// answer to a roll: the bridge's client sees the table unreachable, and the roll was made.
fn losing_the_first_roll(seat: &Path, folder: &Path) -> PathBuf {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::Shutdown;
    use std::os::unix::net::{UnixListener, UnixStream};

    let mut launch: Value =
        serde_json::from_str(&std::fs::read_to_string(seat).unwrap()).expect("A seat file is JSON");
    let table = PathBuf::from(launch["socket"].as_str().expect("The table's socket"));
    let lossy = folder.join("lossy.sock");
    let listener = UnixListener::bind(&lossy).expect("The lossy socket opens");
    std::thread::spawn(move || {
        let mut lost = false;
        for client in listener.incoming() {
            let Ok(client) = client else {
                return;
            };
            let mut request = String::new();
            BufReader::new(&client).read_line(&mut request).unwrap();
            let Ok(mut answering) = UnixStream::connect(&table) else {
                continue;
            };
            answering.write_all(request.as_bytes()).unwrap();
            answering.shutdown(Shutdown::Write).unwrap();
            let mut answer = Vec::new();
            let _ = answering.read_to_end(&mut answer);
            let op = serde_json::from_str::<Value>(&request).unwrap()["op"].clone();
            if op == "roll_dice" && !lost {
                lost = true;
                continue;
            }
            let _ = (&client).write_all(&answer);
        }
    });
    launch["socket"] = json!(lossy);
    let file = folder.join("lossy.seat");
    std::fs::write(&file, launch.to_string()).unwrap();
    file
}

#[test]
fn a_roll_asked_again_after_a_lost_answer_or_a_crash_tells_the_same_dice_and_waits_for_the_narration()
 {
    let data = tempfile::tempdir().unwrap();
    let line = "--free-play --seat ilse --hand-over gm --hand-over garrow --hand-over maren";
    let mut owner = Owner::launch(data.path(), &args(line));
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    owner.sees("Nothing needs your response now.");
    let (mut gm, mut garrow) = (Agent::launch(&gm), Agent::launch(&garrow));
    let mut maren = Agent::launch(&losing_the_first_roll(&maren, data.path()));
    opens(&mut gm, 1, MILL);
    acts(&mut maren, "say", json!({"beat": 1, "attempt": LEVER}));
    acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    owner.sees("Needs your response: Your say in beat 1");
    owner.types("/pass");
    owner.sees("Said in beat 1.");
    acts(
        &mut gm,
        "call_check",
        json!({"beat": 1, "pc": "Maren", "difficulty": "uncertain", "risk": RISK}),
    );

    let (lost, unanswered) = maren.calls("roll_dice", json!({"beat": 1}));
    let first = acts(&mut maren, "roll_dice", json!({"beat": 1}));
    let ilse_saw = owner.sees("Maren Esk rolls ");
    let ilse_saw = ilse_saw + &owner.sees("\n");
    // The table stops at once, before the GM tells what follows, and starts again.
    owner.table.kill().unwrap();
    owner.table.wait().unwrap();
    drop(owner);
    let mut owner = Owner::launch(data.path(), &args("--free-play --seat ilse"));
    let ilse_again = owner.sees("Nothing needs your response now.");
    let again = acts(&mut maren, "roll_dice", json!({"beat": 1}));
    let gm_again = acts(&mut gm, "get_context", json!({}));
    let garrow_again = acts(&mut garrow, "get_context", json!({}));
    acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Maren Esk", "parts": [{"words": "What follows, follows."}]}),
    );
    let ilse_narrated = owner.sees("What follows, follows.");
    owner.leaves();

    assert!(unanswered, "{lost}");
    assert!(lost.contains("The table cannot be reached"), "{lost}");
    let told = rolled(&first, "You rolled ");
    assert_eq!(rolled(&again, "You rolled "), told, "{again}");
    assert_eq!(again, first);
    assert_eq!(rolled(&ilse_saw, "Maren Esk rolls "), told);
    for (who, seen) in [
        ("Ilse", &ilse_again),
        ("GM", &gm_again),
        ("Garrow", &garrow_again),
    ] {
        assert_eq!(
            seen.matches("Maren Esk rolls ").count(),
            1,
            "{who}:\n{seen}"
        );
        assert_eq!(rolled(seen, "Maren Esk rolls "), told, "{who}");
    }
    assert!(
        gm_again
            .contains("Needs your response: Resolve Maren Esk's attempt in beat 1 from its roll."),
        "{gm_again}"
    );
    assert!(
        ilse_narrated.contains("What follows Maren Esk's attempt:"),
        "{ilse_narrated}"
    );
}

/// What the table tells each seat when the scene ends.
const ENDED: &str = "The scene has ended.";

const NEEDS: &str = "Needs your response: ";

/// Every wait a stand-in seat made and what answered it: the seat's name, and the answer.
type Wakes = Arc<Mutex<Vec<(&'static str, String)>>>;

/// Where `text` first stands in `within`, which must hold it.
fn at(within: &str, text: &str) -> usize {
    within
        .find(text)
        .unwrap_or_else(|| panic!("No {text:?} in:\n{within}"))
}

/// The rest of the line in `text` after `label`, which `text` must hold.
fn after<'a>(text: &'a str, label: &str) -> &'a str {
    let rest = &text[at(text, label) + label.len()..];
    rest.lines().next().unwrap_or("")
}

/// The beat number that starts `text`.
fn beat_in(text: &str) -> u64 {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    digits
        .parse()
        .unwrap_or_else(|_| panic!("No beat in {text:?}"))
}

/// A stand-in seat that answers every wake: it reads its seat, does the work that needs
/// its response, and waits when nothing does, until the scene ends. The GM opens each beat
/// with narration, calls a check on each attempt, and tells what follows from its roll.
/// Garrow attempts something in every beat, rolls in odd beats and withdraws the attempt in
/// even ones; Maren passes. Every wait and its answer goes in `wakes`.
fn stand_in(mut agent: Agent, name: &'static str, wakes: &Wakes) {
    for _ in 0..80 {
        let seen = acts(&mut agent, "get_context", json!({}));
        if seen.contains(ENDED) {
            return;
        }
        let work = seen.contains(NEEDS).then(|| after(&seen, NEEDS));
        match work {
            Some(work) if work.starts_with("Open beat ") => {
                let beat = beat_in(&work["Open beat ".len()..]);
                opens(
                    &mut agent,
                    beat,
                    &format!("Beat {beat}: the rain does not let up."),
                );
            }
            Some(work) if work.starts_with("Resolve ") => {
                let pc = work["Resolve ".len()..at(work, "'s attempt in beat ")].to_owned();
                let beat = beat_in(after(work, "'s attempt in beat "));
                if work.contains(" from its roll.") {
                    let parts = json!([{"words": format!("{pc}'s roll decides it.")}]);
                    let resolved = json!({"beat": beat, "pc": pc, "parts": parts});
                    acts(&mut agent, "narrate_outcome", resolved);
                } else {
                    let risk = format!("{pc} may slip in the mud.");
                    let call =
                        json!({"beat": beat, "pc": pc, "difficulty": "uncertain", "risk": risk});
                    acts(&mut agent, "call_check", call);
                }
            }
            Some(work) if work.starts_with("Your say in beat ") => {
                let beat = beat_in(&work["Your say in beat ".len()..]);
                let say = if name == "Garrow" {
                    json!({"beat": beat, "attempt": "Try the barred door again."})
                } else {
                    json!({"beat": beat, "pass": true})
                };
                acts(&mut agent, "say", say);
            }
            Some(work) if work.starts_with("Roll the dice for your attempt in beat ") => {
                let beat = beat_in(&work["Roll the dice for your attempt in beat ".len()..]);
                let tool = if beat % 2 == 1 {
                    "roll_dice"
                } else {
                    "withdraw_attempt"
                };
                acts(&mut agent, tool, json!({"beat": beat}));
            }
            _ => {
                let woke = acts(&mut agent, "wait_for_event", json!({}));
                wakes.lock().unwrap().push((name, woke.clone()));
                if woke.contains(ENDED) {
                    return;
                }
            }
        }
    }
    panic!("{name} never saw the scene end");
}

/// Start a stand-in seat on its own thread.
fn stands_in(seat: &Path, name: &'static str, wakes: &Wakes) -> std::thread::JoinHandle<()> {
    let (seat, wakes) = (seat.to_owned(), wakes.clone());
    std::thread::spawn(move || stand_in(Agent::launch(&seat), name, &wakes))
}

/// Wait until `count` sessions wait for the table, as the owner's diagnostics show it.
fn until_waiting(owner: &mut Owner, count: usize) {
    let started = Instant::now();
    loop {
        let seats = owner.seats();
        if seats.matches("waiting for the table").count() == count {
            return;
        }
        assert!(
            started.elapsed() < PATIENCE,
            "Never {count} sessions waiting:\n{seats}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// What woke `name`, in order: the work each wake gave it, to its first stop or colon,
/// or the end of the scene.
fn woke_for(wakes: &Wakes, name: &str) -> Vec<String> {
    let wakes = wakes.lock().unwrap();
    let theirs = wakes.iter().filter(|(whose, _)| *whose == name);
    theirs
        .map(|(_, answer)| {
            if answer.contains(ENDED) {
                ENDED.to_owned()
            } else if answer.contains(NEEDS) {
                let work = after(answer, NEEDS);
                work[..work.find([':', '.']).unwrap_or(work.len())].to_owned()
            } else {
                format!("nothing of its own: {answer}")
            }
        })
        .collect()
}

#[test]
fn a_check_wakes_its_player_alone_and_the_roll_or_withdrawal_the_gm_and_the_table_settles() {
    let data = tempfile::tempdir().unwrap();
    let line = "--free-play --seat ilse --hand-over gm --hand-over garrow --hand-over maren";
    let mut owner = Owner::launch(data.path(), &args(line));
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    let wakes = Wakes::default();
    let garrow = stands_in(&garrow, "Garrow", &wakes);
    let maren = stands_in(&maren, "Maren", &wakes);
    until_waiting(&mut owner, 2);
    let gm = stands_in(&gm, "GM", &wakes);
    let mut holding = 0;
    let mut held = 0;
    for beat in 1..=3 {
        owner.sees(&format!("{NEEDS}Your say in beat {beat}"));
        // Garrow and Maren have had their say, so Ilse's attempt is declared last.
        until_waiting(&mut owner, 3);
        owner.types("/attempt Look for another way up.");
        owner.sees(&format!("Said in beat {beat}."));
        owner.sees(&format!(
            "{NEEDS}Roll the dice for your attempt in beat {beat}, or withdraw it."
        ));
        // The GM has gone back to waiting after its check, so Ilse's roll wakes it;
        // Garrow and Maren wait too.
        until_waiting(&mut owner, 3);
        if beat == 3 {
            // Ilse holds her roll: every other seat waits, and nothing wakes one.
            holding = wakes.lock().unwrap().len();
            std::thread::sleep(Duration::from_millis(500));
            until_waiting(&mut owner, 3);
            held = wakes.lock().unwrap().len();
        }
        owner.types("/roll");
        owner.sees("You rolled ");
    }
    owner.sees(&format!("{NEEDS}Your say in beat 4"));
    until_waiting(&mut owner, 3);
    owner.types("/stop");
    owner.sees(ENDED);
    for seat in [garrow, maren, gm] {
        seat.join().expect("Each seat played to the end");
    }
    owner.leaves();

    assert_eq!(
        held, holding,
        "Nothing woke a seat while Ilse held her roll"
    );
    let says = |beat: u64| format!("Your say in beat {beat}");
    let called =
        |beat: u64| format!("Roll the dice for your attempt in beat {beat}, or withdraw it");
    let resolve = |pc: &str, beat: u64| format!("Resolve {pc}'s attempt in beat {beat}");
    let from_roll =
        |pc: &str, beat: u64| format!("Resolve {pc}'s attempt in beat {beat} from its roll");
    assert_eq!(
        woke_for(&wakes, "Maren"),
        [says(1), says(2), says(3), says(4), ENDED.to_owned()],
        "Maren was woken only when a beat opened and when the scene ended"
    );
    assert_eq!(
        woke_for(&wakes, "Garrow"),
        [
            says(1),
            called(1),
            says(2),
            called(2),
            says(3),
            called(3),
            says(4),
            ENDED.to_owned()
        ],
        "Garrow was woken when a beat opened, when the GM called a check on his attempt, and \
         at the end"
    );
    let mut gm_woke = Vec::new();
    for beat in 1..=3 {
        // The last say, then Garrow's roll or withdrawal, then Ilse's roll.
        gm_woke.push(resolve("Garrow Teague", beat));
        gm_woke.push(if beat % 2 == 1 {
            from_roll("Garrow Teague", beat)
        } else {
            resolve("Ilse Varrow", beat)
        });
        gm_woke.push(from_roll("Ilse Varrow", beat));
    }
    gm_woke.push(ENDED.to_owned());
    assert_eq!(woke_for(&wakes, "GM"), gm_woke);
}

/// A table of free play in this process, whose dice come from named seeds, and stopped and
/// started again on its store.
mod named {
    use super::{LEVER, MILL, RISK};
    use campaign_table::admission::Client;
    use campaign_table::beats::Say;
    use campaign_table::check::{Dice, Roll};
    use campaign_table::scene::FREE_PLAY;
    use campaign_table::{Caller, Clock, Kind, Table, View};
    use serde_json::{Value, json};
    use std::path::Path;
    use std::sync::mpsc::{Receiver, TryRecvError, channel};

    const ILSE: Caller = Caller::Owner { seat: "ilse" };

    /// The dice two seeds give, worked out apart from the table: a copy of the shared
    /// generator's formula (SplitMix64, and an index drawn again below its threshold), one
    /// generator for each roll, and two dice drawn from it in order.
    fn dice_of(seed: u64) -> [u8; 2] {
        let mut generator = SplitMix(seed);
        [generator.index(6) as u8 + 1, generator.index(6) as u8 + 1]
    }

    struct SplitMix(u64);

    impl SplitMix {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }

        fn index(&mut self, upper: u64) -> u64 {
            let threshold = upper.wrapping_neg() % upper;
            loop {
                let value = self.next();
                if value >= threshold {
                    return value % upper;
                }
            }
        }
    }

    #[test]
    fn the_copy_of_the_generator_gives_the_numbers_the_shared_repository_pins() {
        // `random/tests/random.rs` at unfolded-tabletop 0e1f4c46: seed 89, these uppers.
        let mut generator = SplitMix(89);
        let drawn: Vec<u64> = [1, 2, 6, 16, 33, 52, 1000]
            .into_iter()
            .map(|upper| generator.index(upper))
            .collect();
        assert_eq!(drawn, [0, 1, 4, 8, 10, 13, 244]);
    }

    fn ask(table: &mut Table, request: Value) -> Value {
        let answer = send(table, request).try_recv().expect("An answer at once");
        serde_json::from_str(&answer).unwrap()
    }

    fn send(table: &mut Table, request: Value) -> Receiver<String> {
        let (reply, answer) = channel();
        table.receive(&request.to_string(), reply);
        answer
    }

    /// The table's answer to `request`, which it must accept: its words.
    fn accepts(table: &mut Table, request: Value) -> String {
        let answer = ask(table, request);
        assert_eq!(answer["status"], "accepted", "{answer}");
        answer["text"].as_str().unwrap().to_owned()
    }

    fn answered(answer: &Receiver<String>) -> Option<Value> {
        match answer.try_recv() {
            Ok(line) => Some(serde_json::from_str(&line).unwrap()),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => panic!("The table dropped the wait"),
        }
    }

    /// A session joined to `seat` with the credential the table keeps for it: its identity.
    fn joined(table: &mut Table, seat: &str) -> String {
        let handed = table.handed_over().unwrap();
        let credential = &handed
            .iter()
            .find(|control| control.seat == seat)
            .unwrap()
            .credential;
        let joined = ask(table, json!({"op": "join", "credential": credential}));
        joined["identity"].as_str().unwrap().to_owned()
    }

    fn open(store: &Path, dice: Dice) -> Table {
        Table::open_scene(store, &FREE_PLAY, Clock::manual())
            .expect("The table opens")
            .with_dice(dice)
    }

    /// The table on `store`, with the GM, Garrow and Maren handed to sessions and the owner
    /// as Ilse: the sessions' identities, the GM's first.
    fn seated(store: &Path, dice: Dice) -> (Table, [String; 3]) {
        let mut table = open(store, dice);
        for seat in ["gm", "garrow", "maren"] {
            table.hand_over_to(seat, Client::named("codex")).unwrap();
        }
        table.sit("ilse");
        let sessions = ["gm", "garrow", "maren"].map(|seat| joined(&mut table, seat));
        (table, sessions)
    }

    /// Beat `beat` opened, and an attempt by each of Garrow, Maren and Ilse, in that order.
    fn attempts(table: &mut Table, [gm, garrow, maren]: &[String; 3], beat: u64) {
        accepts(
            table,
            json!({"op": "open_beat", "identity": gm, "key": format!("open-{beat}"),
                "beat": beat, "parts": [{"words": MILL}]}),
        );
        for (pc, attempt) in [(garrow, "Shoulder the barred door."), (maren, LEVER)] {
            accepts(
                table,
                json!({"op": "say", "identity": pc, "key": format!("say-{beat}"), "beat": beat,
                    "attempt": attempt}),
            );
        }
        let attempt = Say {
            attempt: Some("Climb the wet mill wheel.".to_owned()),
            ..Say::default()
        };
        table
            .have_say(ILSE, &format!("say-{beat}"), beat, &attempt)
            .unwrap();
    }

    /// The rolls a seat's view tells, in order: each one's dice, total and result.
    fn rolls(view: &View) -> Vec<Roll> {
        view.history
            .iter()
            .filter(|entry| entry.kind == Kind::Roll)
            .map(|entry| entry.check.as_ref().unwrap().roll.clone().unwrap())
            .collect()
    }

    /// A roll of `dice` against `needs`, as the rule decides it.
    fn rule(dice: [u8; 2], needs: u8) -> Roll {
        let total = dice[0] + dice[1];
        Roll {
            dice,
            total,
            success: total >= needs,
        }
    }

    #[test]
    fn named_seeds_give_the_dice_worked_out_apart_and_each_difficulty_decides_exactly_at_its_number()
     {
        // Worked out apart from the table, with the formula's copy above and in Python
        // (2026-12-15): the total each seed gives, just below and at each difficulty's number.
        let seeds = [
            (7, [4, 1], "likely", 6),
            (11, [4, 2], "likely", 6),
            (20, [1, 6], "uncertain", 8),
            (1, [6, 2], "uncertain", 8),
            (6, [3, 6], "unlikely", 10),
            (4, [5, 5], "unlikely", 10),
        ];
        for (seed, dice, ..) in seeds {
            assert_eq!(dice_of(seed), dice, "seed {seed}");
        }
        let dir = tempfile::tempdir().unwrap();
        let (mut table, sessions) = seated(
            &dir.path().join("free-play.sqlite"),
            Dice::named(seeds.map(|(seed, ..)| seed)),
        );
        let [gm, garrow, maren] = sessions.clone();
        let mut told = Vec::new();
        let mut called = seeds.iter();
        for beat in 1..=2 {
            attempts(&mut table, &sessions, beat);
            for (pc, session) in [
                ("Garrow Teague", Some(&garrow)),
                ("Maren Esk", Some(&maren)),
                ("Ilse Varrow", None),
            ] {
                let (_, _, difficulty, _) = called.next().unwrap();
                accepts(
                    &mut table,
                    json!({"op": "call_check", "identity": gm, "key": format!("check-{beat}-{pc}"),
                        "beat": beat, "pc": pc, "difficulty": difficulty, "risk": RISK}),
                );
                told.push(match session {
                    Some(session) => accepts(
                        &mut table,
                        json!({"op": "roll_dice", "identity": session,
                            "key": format!("roll-{beat}"), "beat": beat}),
                    ),
                    None => table
                        .roll_dice(ILSE, &format!("roll-{beat}"), beat)
                        .unwrap(),
                });
                accepts(
                    &mut table,
                    json!({"op": "resolve", "identity": gm, "key": format!("outcome-{beat}-{pc}"),
                        "beat": beat, "pc": pc, "parts": [{"words": "What follows, follows."}]}),
                );
            }
        }
        let seen = table.view(ILSE).unwrap();

        let expected: Vec<Roll> = seeds
            .iter()
            .map(|(_, dice, _, needs)| rule(*dice, *needs))
            .collect();
        assert_eq!(rolls(&seen), expected);
        let results: Vec<bool> = expected.iter().map(|roll| roll.success).collect();
        assert_eq!(results, [false, true, false, true, false, true]);
        let words = [
            "4 and 1, 5 against 6 or more: a failure",
            "4 and 2, 6 against 6 or more: a success",
            "1 and 6, 7 against 8 or more: a failure",
            "6 and 2, 8 against 8 or more: a success",
            "3 and 6, 9 against 10 or more: a failure",
            "5 and 5, 10 against 10 or more: a success",
        ];
        for (answer, words) in told.iter().zip(words) {
            assert!(answer.contains(&format!("You rolled {words}.")), "{answer}");
        }
    }

    /// Every seat's view, the GM's, Garrow's, Maren's and Ilse's, as the table holds it now.
    fn views(table: &mut Table, sessions: &[String; 3]) -> Vec<Value> {
        let mut views: Vec<Value> = sessions
            .iter()
            .map(|session| {
                ask(table, json!({"op": "context", "identity": session}))["view"].clone()
            })
            .collect();
        views.push(serde_json::to_value(table.view(ILSE).unwrap()).unwrap());
        views
    }

    /// Beat 1 with Garrow's, Maren's and Ilse's attempts, and an uncertain check called on
    /// Garrow's, the first; the GM's session then waits.
    fn called(table: &mut Table, sessions: &[String; 3]) -> Receiver<String> {
        let gm = &sessions[0];
        attempts(table, sessions, 1);
        accepts(
            table,
            json!({"op": "call_check", "identity": gm, "key": "check", "beat": 1,
                "pc": "Garrow", "difficulty": "uncertain", "risk": RISK}),
        );
        let gm_waits = send(table, json!({"op": "wait", "identity": gm}));
        assert_eq!(
            answered(&gm_waits),
            None,
            "The GM was woken by its own check"
        );
        gm_waits
    }

    #[test]
    fn the_gm_answers_every_waiting_question_before_calling_a_check() {
        let dir = tempfile::tempdir().unwrap();
        let (mut table, sessions) = seated(&dir.path().join("free-play.sqlite"), Dice::named([7]));
        let [gm, garrow, maren] = sessions.clone();
        accepts(
            &mut table,
            json!({"op": "open_beat", "identity": gm, "key": "open", "beat": 1,
                "parts": [{"words": MILL}]}),
        );
        for (pc, attempt) in [(&garrow, "Shoulder the barred door."), (&maren, LEVER)] {
            accepts(
                &mut table,
                json!({"op": "say", "identity": pc, "key": "say", "beat": 1, "attempt": attempt}),
            );
        }
        accepts(
            &mut table,
            json!({"op": "ask", "identity": maren, "key": "ask", "beat": 1,
                "words": "Does the door look rotten?"}),
        );
        let last = Say {
            attempt: Some("Climb the wet mill wheel.".to_owned()),
            ..Say::default()
        };
        table.have_say(ILSE, "say", 1, &last).unwrap();
        let call = json!({"op": "call_check", "identity": gm, "key": "check", "beat": 1,
            "pc": "Garrow", "difficulty": "likely", "risk": RISK});
        let before = views(&mut table, &sessions);
        let early = ask(&mut table, call.clone());
        let after = views(&mut table, &sessions);
        accepts(
            &mut table,
            json!({"op": "answer_question", "identity": gm, "key": "answer", "question": 1,
                "kind": "can_tell", "words": "Its lower boards are soft."}),
        );
        let called = accepts(&mut table, call);

        assert_eq!(
            early["reason"],
            "Question 1 from Maren Esk waits for your answer. Answer every question before you \
             call a check.",
            "{early}"
        );
        assert_eq!(after, before, "A refused check changed what a seat sees");
        assert!(
            called.starts_with("You called a check on Garrow Teague's attempt"),
            "{called}"
        );
    }

    #[test]
    fn the_table_lets_only_the_gm_call_a_check_and_only_the_attempts_player_roll_it() {
        let dir = tempfile::tempdir().unwrap();
        let (mut table, sessions) = seated(&dir.path().join("free-play.sqlite"), Dice::named([7]));
        let [gm, garrow, maren] = sessions.clone();
        attempts(&mut table, &sessions, 1);
        let maren_calls = ask(
            &mut table,
            json!({"op": "call_check", "identity": maren, "key": "check", "beat": 1,
                "pc": "Garrow", "difficulty": "likely", "risk": RISK}),
        );
        accepts(
            &mut table,
            json!({"op": "call_check", "identity": gm, "key": "check", "beat": 1,
                "pc": "Garrow", "difficulty": "likely", "risk": RISK}),
        );
        let before = views(&mut table, &sessions);
        let gm_rolls = ask(
            &mut table,
            json!({"op": "roll_dice", "identity": gm, "key": "roll", "beat": 1}),
        );
        let maren_rolls = ask(
            &mut table,
            json!({"op": "roll_dice", "identity": maren, "key": "roll", "beat": 1}),
        );
        let ilse_rolls = table.roll_dice(ILSE, "roll", 1);
        let after = views(&mut table, &sessions);
        let rolled = accepts(
            &mut table,
            json!({"op": "roll_dice", "identity": garrow, "key": "roll", "beat": 1}),
        );

        assert_eq!(
            maren_calls["reason"], "Only the GM calls a check.",
            "{maren_calls}"
        );
        assert_eq!(
            gm_rolls["reason"],
            "The GM does not roll: when a check is called, its attempt's player chooses to \
             roll, and the table rolls the dice.",
            "{gm_rolls}"
        );
        let ilse_refused = ilse_rolls.unwrap_err().0;
        for refused in [
            maren_rolls["reason"].as_str().unwrap(),
            ilse_refused.as_str(),
        ] {
            assert_eq!(
                refused,
                "Your attempt in beat 1 stands until the GM resolves it. You roll only when the \
                 GM calls a check on your attempt."
            );
        }
        assert_eq!(after, before, "A refused roll changed what a seat sees");
        // Nothing was drawn for the refused rolls: Garrow's is the first seed's.
        assert!(
            rolled.contains("You rolled 4 and 1, 5 against 6 or more: a failure."),
            "{rolled}"
        );
    }

    #[test]
    fn with_no_seed_the_roll_is_refused_nothing_is_recorded_and_the_check_still_waits_for_its_player()
     {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("free-play.sqlite");
        // No seed at all: the GM still calls the check, because nothing is rolled for it.
        let (mut table, sessions) = seated(&store, Dice::named([]));
        let gm_waits = called(&mut table, &sessions);
        let garrow = &sessions[1];
        let before = views(&mut table, &sessions);
        let refused = ask(
            &mut table,
            json!({"op": "roll_dice", "identity": garrow, "key": "roll", "beat": 1}),
        );
        let after = views(&mut table, &sessions);
        let gm_woken = answered(&gm_waits);
        drop(table);

        let mut table = open(&store, Dice::named([89]));
        let garrow = joined(&mut table, "garrow");
        let waits = ask(&mut table, json!({"op": "context", "identity": garrow}))["view"].clone();
        let rolled = accepts(
            &mut table,
            json!({"op": "roll_dice", "identity": garrow, "key": "roll", "beat": 1}),
        );

        assert_eq!(refused["status"], "refused", "{refused}");
        assert_eq!(
            refused["reason"],
            "The table could not roll: the operating system gave it no seed for the dice. \
             Nothing is rolled, and the check still waits for you: roll again, or withdraw the \
             attempt."
        );
        assert_eq!(after, before, "The refused roll changed what a seat sees");
        assert_eq!(gm_woken, None, "The refused roll woke the GM");
        assert!(
            waits["pending"]["question"]
                .as_str()
                .unwrap()
                .starts_with("Roll the dice for your attempt in beat 1, or withdraw it."),
            "{waits}"
        );
        // The roll the request with the same key makes after the restart is a first one,
        // from the seed named then: 3 and 2.
        assert!(
            rolled.contains("You rolled 3 and 2, 5 against 8 or more: a failure."),
            "{rolled}"
        );
        assert_eq!(dice_of(89), [3, 2]);
    }

    #[test]
    fn dice_the_store_cannot_take_reach_no_seat_and_the_recorded_dice_are_the_ones_every_seat_sees()
    {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("table");
        std::fs::create_dir(&folder).unwrap();
        let store = folder.join("free-play.sqlite");
        let (mut table, sessions) = seated(&store, Dice::named([7, 11]));
        let gm_waits = called(&mut table, &sessions);
        let garrow = &sessions[1];
        let before = views(&mut table, &sessions);
        // The store's folder takes no new file, so the store cannot begin a change.
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
        let unrecorded = ask(
            &mut table,
            json!({"op": "roll_dice", "identity": garrow, "key": "roll", "beat": 1}),
        );
        let unseen = views(&mut table, &sessions);
        let gm_unwoken = answered(&gm_waits);
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        let rolled = accepts(
            &mut table,
            json!({"op": "roll_dice", "identity": garrow, "key": "roll", "beat": 1}),
        );
        let gm_woken = answered(&gm_waits).expect("The roll woke the GM");
        let seen = views(&mut table, &sessions);
        drop(table);
        let table = open(&store, Dice::named([]));
        let ilse_again = serde_json::to_value(table.view(ILSE).unwrap()).unwrap();

        assert_eq!(unrecorded["status"], "refused", "{unrecorded}");
        assert!(
            unrecorded["reason"]
                .as_str()
                .unwrap()
                .starts_with("The table cannot answer now"),
            "{unrecorded}"
        );
        assert_eq!(unseen, before, "Dice the store did not take reached a seat");
        assert_eq!(gm_unwoken, None, "Dice the store did not take woke the GM");
        // The dice of the first seed were never recorded, and nobody saw them: the roll that
        // was recorded is the next seed's, 4 and 2, and it is what every seat sees.
        assert!(
            rolled.contains("You rolled 4 and 2, 6 against 8 or more: a failure."),
            "{rolled}"
        );
        assert_eq!(dice_of(11), [4, 2]);
        let recorded = rule([4, 2], 8);
        let gm_saw: View = serde_json::from_value(gm_woken["view"].clone()).unwrap();
        assert_eq!(rolls(&gm_saw), std::slice::from_ref(&recorded));
        for view in seen.iter().chain([&ilse_again]) {
            let view: View = serde_json::from_value(view.clone()).unwrap();
            assert_eq!(rolls(&view), std::slice::from_ref(&recorded), "{}", view.pc);
        }
    }
}
