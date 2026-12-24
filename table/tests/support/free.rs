//! Free play at the running table, as the tests of its rules reach it: the public scene of
//! free play with the owner typing at the console as Ilse, the GM, Garrow and Maren handed
//! to scripted clients on the real `campaign-seat` bridge, and stand-in seats that answer
//! every wake.

use super::play::{Agent, Owner, PATIENCE};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The public scene of free play with the owner as Ilse and every other seat handed over.
pub const SEATED: &str =
    "--free-play --seat ilse --hand-over gm --hand-over garrow --hand-over maren";

pub const MILL: &str = "Rain drums on the yard of Sallow Mill.";

/// What the table tells each seat when the scene ends.
pub const ENDED: &str = "The scene has ended.";

/// What starts the work a seat's context or wake says needs its response.
pub const NEEDS: &str = "Needs your response: ";

/// What the table tells a waiting session when it closes.
pub const CLOSED: &str = "The table has closed.";

/// The table's command line `line`, split into its arguments.
pub fn args(line: &str) -> Vec<&str> {
    line.split(' ').collect()
}

/// Call `tool`, which must not fail: what it answered.
pub fn acts(agent: &mut Agent, tool: &str, arguments: Value) -> String {
    let (answer, failed) = agent.calls(tool, arguments);
    assert!(!failed, "{tool}: {answer}");
    answer
}

/// Call `tool`, which the table must refuse: what it answered.
pub fn refused(agent: &mut Agent, tool: &str, arguments: Value) -> String {
    let (answer, failed) = agent.calls(tool, arguments);
    assert!(failed, "{tool} was not refused: {answer}");
    answer
}

/// Close `agent`'s input, as its client does when it ends, and wait until its bridge has
/// gone.
pub fn ends(mut agent: Agent) {
    agent.requests = None;
    let started = Instant::now();
    while agent.bridge.try_wait().unwrap().is_none() {
        assert!(
            started.elapsed() < PATIENCE,
            "The bridge outlived its input"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The owner's report `flag`, `--beats` or `--waits`, of the table of free play kept in
/// `data`, which must run to its end.
pub fn reports(data: &Path, flag: &str) -> String {
    let report = std::process::Command::new(super::program("campaign-table"))
        .args(["--free-play", flag])
        .env("XDG_DATA_HOME", data)
        .output()
        .expect("The table reports");
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    String::from_utf8(report.stdout).unwrap()
}

/// The part of the owner's `report` from the line that starts with `heading` to the next line that
/// starts with no space.
pub fn part(report: &str, heading: &str) -> String {
    let mut lines = report.lines().skip_while(|line| !line.starts_with(heading));
    let first = lines
        .next()
        .unwrap_or_else(|| panic!("No {heading:?} in:\n{report}"));
    let mut part = vec![first];
    part.extend(lines.take_while(|line| line.starts_with(' ')));
    part.join("\n")
}

/// The line of `text` that starts with `label`, after any spaces.
pub fn line<'a>(text: &'a str, label: &str) -> &'a str {
    text.lines()
        .find(|line| line.trim_start().starts_with(label))
        .unwrap_or_else(|| panic!("No {label:?} line in:\n{text}"))
        .trim()
}

/// `agent` waits for the table on a thread of its own: the agent back, and what its wait
/// answered.
pub fn waits(mut agent: Agent) -> JoinHandle<(Agent, String)> {
    std::thread::spawn(move || {
        let answer = acts(&mut agent, "wait_for_event", json!({}));
        (agent, answer)
    })
}

/// The public scene of free play with the owner as Ilse, and the GM, Garrow and Maren
/// handed to stand-ins driven by scripted clients: the owner, the GM, Garrow and Maren.
pub fn seated(data: &Path) -> (Owner, Agent, Agent, Agent) {
    let mut owner = Owner::launch(data, &args(SEATED));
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

/// A passage in the GM's own voice, `words`, for [`opening`] and [`outcome`].
pub fn narration(words: &str) -> Value {
    json!({"words": words})
}

/// A passage in which the non-player character `speaker` says `words`, for [`opening`] and
/// [`outcome`].
pub fn speech(speaker: &str, words: &str) -> Value {
    json!({"speaker": speaker, "words": words})
}

/// Where everyone is in a test that does not speak of places.
pub const YARD: &str = "In the yard";

/// The PCs `who`, by first name, go to `place` from this point of what the GM tells, for
/// [`opening`] and [`outcome`].
pub fn goes(who: &[&str], place: &str) -> Value {
    json!({"who": who, "goes_to": place})
}

/// `goes`, unnoticed by the PCs `by`, by first name.
pub fn unnoticed(by: &[&str], mut goes: Value) -> Value {
    goes["unnoticed_by"] = json!(by);
    goes
}

/// The PCs `who`, by first name, hide where they are, unseen by those of `from` who are there.
pub fn hides(who: &[&str], from: &[&str]) -> Value {
    json!({"who": who, "hides_from": from})
}

/// The PCs `who`, by first name, notice where the PCs `whom` are.
pub fn notices(who: &[&str], whom: &[&str]) -> Value {
    json!({"who": who, "notice": whom})
}

/// `passage`, for everyone in `place`.
pub fn told_in(place: &str, mut passage: Value) -> Value {
    passage["place"] = json!(place);
    passage
}

/// Two places of the scenes that part the party.
pub const LANDING: &str = "At the landing";
pub const IN_THE_MILL: &str = "In the mill";

/// The GM tells whoever is at the landing `words`.
pub fn landing(words: &str) -> Value {
    told_in(LANDING, narration(words))
}

/// The GM tells whoever is in the mill `words`.
pub fn mill(words: &str) -> Value {
    told_in(IN_THE_MILL, narration(words))
}

/// `passage`, for the PCs `readers` alone, by first name.
pub fn told_to(readers: &[&str], mut passage: Value) -> Value {
    passage["to"] = json!(readers);
    passage
}

/// `passage`, heard or seen from another place, `from`.
pub fn heard(from: &str, mut passage: Value) -> Value {
    passage["from"] = json!(from);
    passage
}

/// `parts` as the GM gives them, with each passage that does not say whom it is for told in
/// the [`YARD`].
fn read_in_the_yard(parts: &[Value]) -> Vec<Value> {
    let unsaid = |part: &Value| ["place", "to", "who"].iter().all(|key| part[key].is_null());
    let parts = parts.iter().cloned();
    parts
        .map(|part| {
            if unsaid(&part) {
                told_in(YARD, part)
            } else {
                part
            }
        })
        .collect()
}

/// What `open_beat` is given to open beat `beat` with `parts`, in order. A passage that does
/// not say whom it is for is told in the [`YARD`], where the first beat finds everyone unless
/// `parts` say who goes where.
pub fn opening(beat: u64, parts: &[Value]) -> Value {
    let mut told = read_in_the_yard(parts);
    if beat == 1 && told.iter().all(|part| part["who"].is_null()) {
        told.insert(0, goes(&["Ilse", "Garrow", "Maren"], YARD));
    }
    json!({"beat": beat, "parts": told})
}

/// What `narrate_outcome` is given to tell, with `parts` in order, what follows the attempt
/// of `pc` in beat `beat`. A passage that does not say whom it is for is told in the [`YARD`].
pub fn outcome(beat: u64, pc: &str, parts: &[Value]) -> Value {
    json!({"beat": beat, "pc": pc, "parts": read_in_the_yard(parts)})
}

/// The request line that asks the table itself for `op` as the session `identity`, under
/// `key`, with an [`opening`] or an [`outcome`] as its `arguments`.
pub fn request(op: &str, identity: &str, key: &str, mut arguments: Value) -> Value {
    arguments["op"] = json!(op);
    arguments["identity"] = json!(identity);
    arguments["key"] = json!(key);
    arguments
}

/// The GM opens beat `beat` with narration alone, `words`.
pub fn opens(gm: &mut Agent, beat: u64, words: &str) -> String {
    acts(gm, "open_beat", opening(beat, &[narration(words)]))
}

/// The GM tells what follows the attempt of `pc` in beat `beat` with narration alone,
/// `words`.
pub fn follows(gm: &mut Agent, beat: u64, pc: &str, words: &str) -> String {
    acts(
        gm,
        "narrate_outcome",
        outcome(beat, pc, &[narration(words)]),
    )
}

/// Where `text` first stands in `within`, which must hold it.
pub fn at(within: &str, text: &str) -> usize {
    within
        .find(text)
        .unwrap_or_else(|| panic!("No {text:?} in:\n{within}"))
}

/// The rest of the line in `text` after `label`, which `text` must hold.
pub fn after<'a>(text: &'a str, label: &str) -> &'a str {
    let rest = &text[at(text, label) + label.len()..];
    rest.lines().next().unwrap_or("")
}

/// The number that starts `text`.
pub fn number_in(text: &str) -> u64 {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    digits
        .parse()
        .unwrap_or_else(|_| panic!("No number in {text:?}"))
}

/// What needs the response of the seat whose context is `seen`, if anything does.
pub fn work(seen: &str) -> Option<&str> {
    seen.contains(NEEDS).then(|| after(seen, NEEDS))
}

/// Every wait a stand-in seat made and what answered it: the seat's first name, and the
/// answer.
pub type Wakes = Arc<Mutex<Vec<(&'static str, String)>>>;

/// A stand-in seat on its own thread that answers every wake: it reads its seat and hands
/// what it read to `plays`, which does the work that needs its response and says whether
/// it did any. When it did none, the seat waits, until the scene ends. Every wait and its
/// answer goes in `wakes` under `name`, the seat's first name.
pub fn stands_in(
    seat: &Path,
    name: &'static str,
    wakes: &Wakes,
    plays: impl FnMut(&mut Agent, &str) -> bool + Send + 'static,
) -> JoinHandle<()> {
    let (seat, wakes) = (seat.to_owned(), wakes.clone());
    std::thread::spawn(move || stand_in(&mut Agent::launch(&seat), name, &wakes, None, plays))
}

/// [`stands_in`], for a table that closes and runs again: a wait the closing table answers
/// goes in `wakes` too, and the seat then waits for `returns`, which the test sends once the
/// table runs again, and retries its wait at once, as a client asked to return to the table
/// may.
pub fn stands_in_through_a_restart(
    seat: &Path,
    name: &'static str,
    wakes: &Wakes,
    returns: Receiver<()>,
    plays: impl FnMut(&mut Agent, &str) -> bool + Send + 'static,
) -> JoinHandle<()> {
    let (seat, wakes) = (seat.to_owned(), wakes.clone());
    std::thread::spawn(move || {
        stand_in(
            &mut Agent::launch(&seat),
            name,
            &wakes,
            Some(returns),
            plays,
        );
    })
}

fn stand_in(
    agent: &mut Agent,
    name: &'static str,
    wakes: &Wakes,
    returns: Option<Receiver<()>>,
    mut plays: impl FnMut(&mut Agent, &str) -> bool,
) {
    for _ in 0..80 {
        let seen = acts(agent, "get_context", json!({}));
        if seen.contains(ENDED) {
            return;
        }
        if plays(agent, &seen) {
            continue;
        }
        let mut woke = acts(agent, "wait_for_event", json!({}));
        if let (true, Some(returns)) = (woke.contains(CLOSED), &returns) {
            wakes.lock().unwrap().push((name, woke));
            returns
                .recv()
                .expect("The test says when the table runs again");
            woke = acts(agent, "wait_for_event", json!({}));
        }
        let ended = woke.contains(ENDED);
        wakes.lock().unwrap().push((name, woke));
        if ended {
            return;
        }
    }
    panic!("{name} never saw the scene end");
}

/// Wait until `count` sessions wait for the table, as the owner's diagnostics show it.
pub fn until_sessions_wait(owner: &mut Owner, count: usize) {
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

/// What [`woke_for`] names a wake by that the GM's answer to the seat's own question gave.
pub const ITS_ANSWER: &str = "its answer";

/// What woke `name`, in order: the end of the scene; the GM's answer to the seat's own
/// question, [`ITS_ANSWER`], whether or not the say it still owes came with it; the work
/// each other wake gave it, to its first stop or colon; the table closing; or nothing of
/// its own.
pub fn woke_for(wakes: &Wakes, name: &str) -> Vec<String> {
    let wakes = wakes.lock().unwrap();
    let theirs = wakes.iter().filter(|(whose, _)| *whose == name);
    theirs
        .map(|(_, answer)| {
            if answer.contains(ENDED) {
                ENDED.to_owned()
            } else if answer.contains(&format!("The GM answers {name} ")) {
                ITS_ANSWER.to_owned()
            } else if let Some(work) = work(answer) {
                work[..work.find([':', '.']).unwrap_or(work.len())].to_owned()
            } else if answer.contains(CLOSED) {
                CLOSED.to_owned()
            } else {
                format!("nothing of its own: {answer}")
            }
        })
        .collect()
}
