//! Clarification and withdrawal in free play, at the running table as the owner and the
//! seats' tools reach it: the `campaign-table` process on the public scene of free play,
//! with the owner typing at its console as Ilse, and the real `campaign-seat` bridge driven
//! by scripted MCP clients for the GM, Garrow and Maren. Before resolving an attempt, the
//! GM may ask its player one clarification; the player answers or withdraws the attempt
//! (docs/foundation/time-and-recovery.md, PACE-16 and PACE-17; spec #40, "Clarification"
//! and "Withdrawal").

mod support;

use serde_json::{Value, json};
use std::collections::HashSet;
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
fn seated(data: &std::path::Path) -> (Owner, Agent, Agent, Agent) {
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
const DOOR: &str = "Lean on the barred door.";
const ASKED: &str = "Are you lifting the wheel, or freeing the cart for Odile?";
const ANSWER: &str = "Freeing the cart: Odile can drive it out once the wheel is up.";

/// How many times `text` stands in `within`.
fn times(within: &str, text: &str) -> usize {
    within.matches(text).count()
}

#[test]
fn the_gm_asks_one_clarification_of_the_attempt_in_hand_and_its_answer_stays_with_it_as_no_new_attempt()
 {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    opens(&mut gm, 1, MILL);
    acts(
        &mut maren,
        "say",
        json!({"beat": 1, "words": "Let me see that axle.", "attempt": LEVER}),
    );
    acts(&mut garrow, "say", json!({"beat": 1, "attempt": DOOR}));
    owner.sees("Needs your response: Your say in beat 1");
    owner.types("/pass");
    owner.sees("Said in beat 1.");

    let of_another = refused(
        &mut gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Garrow Teague", "words": "Which door?"}),
    );
    let asked = acts(
        &mut gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Maren Esk", "words": ASKED}),
    );
    let again_while_it_waits = refused(
        &mut gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Maren Esk", "words": "And the mule?"}),
    );
    let resolved_unanswered = refused(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Maren Esk", "parts": [{"words": "The wheel lifts."}]}),
    );
    let maren_is_asked = acts(&mut maren, "get_context", json!({}));
    let answered = acts(&mut maren, "answer_gm", json!({"beat": 1, "words": ANSWER}));
    let again = refused(
        &mut gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Maren", "words": "And the mule?"}),
    );
    let gm_after = acts(&mut gm, "get_context", json!({}));
    let garrow_sees = acts(&mut garrow, "get_context", json!({}));
    let ilse_sees = owner.sees(&format!("Maren Esk clarifies: {ANSWER}"));
    let first = acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Maren Esk", "parts": [{"words": "The post bites, and the wheel lifts free."}]}),
    );
    owner.leaves();

    assert!(
        of_another.contains("Garrow Teague's attempt was declared after Maren Esk's."),
        "{of_another}"
    );
    assert!(
        asked.contains("You asked Maren Esk about the attempt."),
        "{asked}"
    );
    for refusal in [&again_while_it_waits, &again] {
        assert!(
            refusal.contains("Each attempt has one clarification."),
            "{refusal}"
        );
    }
    assert!(
        resolved_unanswered.contains(
            "The table waits for Maren Esk to answer your clarification or withdraw the attempt."
        ),
        "{resolved_unanswered}"
    );
    assert!(
        maren_is_asked.contains(&format!(
            "Needs your response: Answer the GM about your attempt in beat 1, or withdraw it. \
             The GM asks: {ASKED}"
        )),
        "{maren_is_asked}"
    );
    assert!(
        answered.contains("Your answer is recorded with your attempt in beat 1."),
        "{answered}"
    );
    // Everyone present sees the clarification and what came of it.
    for (who, seen) in [
        ("GM", &gm_after),
        ("Garrow", &garrow_sees),
        ("Ilse", &ilse_sees),
    ] {
        for told in [
            format!("The GM asks about Maren Esk's attempt: {ASKED}"),
            format!("Maren Esk clarifies: {ANSWER}"),
        ] {
            assert!(seen.contains(&told), "{who} did not see {told:?}:\n{seen}");
        }
    }
    // The answer stays with the attempt and adds none: the beat still has two attempts,
    // and the GM resolves Maren's, then goes on to Garrow's.
    assert!(
        gm_after.contains(&format!(
            "  1. Maren Esk: {LEVER} (in hand)\n     The GM asked: {ASKED}\n     Maren Esk clarified: \
             {ANSWER}\n  2. Garrow Teague: {DOOR}\n"
        )),
        "{gm_after}"
    );
    assert!(!gm_after.contains("  3. "), "{gm_after}");
    assert!(
        gm_after.contains("Needs your response: Resolve Maren Esk's attempt in beat 1"),
        "{gm_after}"
    );
    assert_eq!(times(&garrow_sees, " attempts: "), 2, "{garrow_sees}");
    assert!(
        first.contains("Resolve Garrow Teague's attempt next."),
        "{first}"
    );
}

const AXLE: &str = "Let me see that axle.";

#[test]
fn a_withdrawn_attempt_is_not_made_its_words_stand_and_the_gm_goes_on_to_the_next() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    opens(&mut gm, 1, MILL);
    acts(
        &mut maren,
        "say",
        json!({"beat": 1, "words": AXLE, "attempt": LEVER}),
    );
    acts(&mut garrow, "say", json!({"beat": 1, "attempt": DOOR}));
    let mut ilse_sees = owner.sees("Needs your response: Your say in beat 1");
    owner.types("/pass");
    ilse_sees += &owner.sees("Said in beat 1.");
    acts(
        &mut gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Maren Esk", "words": ASKED}),
    );
    let withdrawn = acts(&mut maren, "withdraw_attempt", json!({"beat": 1}));
    let no_other = refused(
        &mut maren,
        "say",
        json!({"beat": 1, "attempt": "Calm the mule."}),
    );
    let not_made = refused(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Maren Esk", "parts": [{"words": "The wheel lifts."}]}),
    );
    let gm_next = acts(&mut gm, "get_context", json!({}));
    let garrow_sees = acts(&mut garrow, "get_context", json!({}));
    ilse_sees += &owner.sees(&format!("Maren Esk withdraws the attempt: {LEVER}"));
    acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Garrow Teague", "parts": [{"words": "The bar holds."}]}),
    );
    // Garrow's attempt stood in beat 1, so beat 2 needs narration.
    let after_one_stood = refused(&mut gm, "open_beat", json!({"beat": 2, "parts": []}));
    opens(&mut gm, 2, "A shutter bangs open above the wheel.");
    // In beat 2 every attempt is withdrawn: Maren's, and Ilse's at the console.
    acts(
        &mut maren,
        "say",
        json!({"beat": 2, "attempt": "Calm the mule."}),
    );
    acts(&mut garrow, "say", json!({"beat": 2, "pass": true}));
    owner.sees("Needs your response: Your say in beat 2");
    owner.types("Up I go. /attempt Climb the wet mill wheel.");
    owner.sees("Said in beat 2.");
    acts(
        &mut gm,
        "ask_about_attempt",
        json!({"beat": 2, "pc": "Maren", "words": "With what?"}),
    );
    acts(&mut maren, "withdraw_attempt", json!({"beat": 2}));
    acts(
        &mut gm,
        "ask_about_attempt",
        json!({"beat": 2, "pc": "Ilse", "words": "From which side of the race?"}),
    );
    let ilse_asked = owner.sees("Needs your response: Answer the GM about your attempt in beat 2");
    owner.types("/withdraw");
    let ilse_withdrew = owner.sees("your words stand.");
    let gm_after = acts(&mut gm, "get_context", json!({}));
    let unnarrated = acts(&mut gm, "open_beat", json!({"beat": 3, "parts": []}));
    owner.leaves();

    assert!(
        withdrawn
            .contains("You withdrew your attempt in beat 1. It is not made, and your words stand."),
        "{withdrawn}"
    );
    // That character declares no other attempt in the beat.
    assert!(
        no_other.contains("You have had your say in beat 1."),
        "{no_other}"
    );
    assert!(
        not_made.contains("Maren Esk withdrew their attempt in beat 1: it is not made."),
        "{not_made}"
    );
    // The GM goes on to the next attempt.
    assert!(
        gm_next.contains("Needs your response: Resolve Garrow Teague's attempt in beat 1"),
        "{gm_next}"
    );
    assert!(
        gm_next.contains(&format!("  1. Maren Esk: {LEVER} (withdrawn)\n")),
        "{gm_next}"
    );
    // The say's words stand, and everyone present sees the withdrawal.
    for (who, seen) in [
        ("GM", &gm_next),
        ("Garrow", &garrow_sees),
        ("Ilse", &ilse_sees),
    ] {
        for told in [
            format!("Maren Esk: \"{AXLE}\""),
            format!("Maren Esk attempts: {LEVER}"),
            format!("Maren Esk withdraws the attempt: {LEVER}"),
        ] {
            assert!(seen.contains(&told), "{who} did not see {told:?}:\n{seen}");
        }
    }
    assert!(
        after_one_stood.contains("An attempt stood in beat 1"),
        "{after_one_stood}"
    );
    assert!(
        ilse_asked
            .contains("The GM asks about Ilse Varrow's attempt: From which side of the race?"),
        "{ilse_asked}"
    );
    assert!(
        ilse_withdrew.contains("You withdrew your attempt in beat 2."),
        "{ilse_withdrew}"
    );
    assert!(
        gm_after.contains("Ilse Varrow withdraws the attempt: Climb the wet mill wheel."),
        "{gm_after}"
    );
    // A beat in which every attempt was withdrawn is one in which no attempt stood.
    assert!(
        gm_after.contains("Needs your response: Open beat 3."),
        "{gm_after}"
    );
    assert!(unnarrated.contains("Beat 3 is open."), "{unnarrated}");
}

/// What every refusal of a withdrawal ends with: the rule, in the foundation's words.
const ONLY_WHILE: &str = "A player withdraws an attempt only while the GM's clarification of it, \
                          or a check called on it, waits for them.";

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
fn a_withdrawal_is_refused_in_plain_words_unless_the_gms_clarification_of_that_attempt_waits_for_its_player()
 {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let mut refusals: Vec<(&str, String)> = Vec::new();
    let withdraws =
        |agent: &mut Agent, beat: u64| refused(agent, "withdraw_attempt", json!({"beat": beat}));

    refusals.push(("before the beat opens", withdraws(&mut maren, 1)));
    opens(&mut gm, 1, MILL);
    refusals.push(("before Maren's say", withdraws(&mut maren, 1)));
    acts(
        &mut maren,
        "say",
        json!({"beat": 1, "words": AXLE, "attempt": LEVER}),
    );
    refusals.push(("after Maren's say", withdraws(&mut maren, 1)));
    acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    refusals.push(("after Garrow's pass", withdraws(&mut garrow, 1)));
    owner.sees("Needs your response: Your say in beat 1");
    owner.types("/attempt Climb the wet mill wheel.");
    owner.sees("Said in beat 1.");
    refusals.push(("in hand, unasked", withdraws(&mut maren, 1)));
    owner.types("/withdraw");
    refusals.push(("not in hand, at the console", owner.sees(ONLY_WHILE)));
    acts(
        &mut gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Maren", "words": ASKED}),
    );
    // While Maren's clarification waits, nobody else withdraws or answers for her.
    refusals.push((
        "Garrow, at Maren's clarification",
        withdraws(&mut garrow, 1),
    ));
    owner.types("/withdraw");
    refusals.push(("Ilse, at Maren's clarification", owner.sees(ONLY_WHILE)));
    let garrow_answers = refused(
        &mut garrow,
        "answer_gm",
        json!({"beat": 1, "words": "She means the cart."}),
    );
    owner.types("/answer She means the cart.");
    let ilse_answers = owner.sees("You answer the GM only when it asks about your attempt.");
    refusals.push(("Maren, naming the next beat", withdraws(&mut maren, 2)));
    let maren_still_asked = acts(&mut maren, "get_context", json!({}));
    let gm_meanwhile = acts(&mut gm, "get_context", json!({}));
    acts(&mut maren, "answer_gm", json!({"beat": 1, "words": ANSWER}));
    refusals.push(("after Maren's answer", withdraws(&mut maren, 1)));
    let second_answer = refused(
        &mut maren,
        "answer_gm",
        json!({"beat": 1, "words": "Or lifting it."}),
    );
    acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Maren", "parts": [{"words": "The wheel lifts free."}]}),
    );
    refusals.push((
        "after Maren's attempt is resolved",
        withdraws(&mut maren, 1),
    ));
    acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Ilse", "parts": [{"words": "Ilse reaches the loft door."}]}),
    );
    refusals.push(("after the beat closed", withdraws(&mut maren, 1)));
    owner.leaves();

    let expected = [
        ("before the beat opens", "Beat 1 is not open yet."),
        ("before Maren's say", "You have no attempt in beat 1."),
        (
            "after Maren's say",
            "Your attempt in beat 1 stands until the GM resolves it.",
        ),
        (
            "after Garrow's pass",
            "You passed in beat 1: you have no attempt in it.",
        ),
        (
            "in hand, unasked",
            "Your attempt in beat 1 stands until the GM resolves it.",
        ),
        (
            "not in hand, at the console",
            "Your attempt in beat 1 stands until the GM resolves it.",
        ),
        (
            "Garrow, at Maren's clarification",
            "You passed in beat 1: you have no attempt in it.",
        ),
        (
            "Ilse, at Maren's clarification",
            "Your attempt in beat 1 stands until the GM resolves it.",
        ),
        ("Maren, naming the next beat", "Beat 2 is not open yet."),
        (
            "after Maren's answer",
            "You have answered the GM about your attempt in beat 1, and it stands until the GM \
             resolves it.",
        ),
        (
            "after Maren's attempt is resolved",
            "Your attempt in beat 1 is resolved.",
        ),
        ("after the beat closed", "Beat 1 has closed."),
    ];
    assert_eq!(refusals.len(), expected.len());
    for ((moment, refusal), (expected_moment, why)) in refusals.iter().zip(expected) {
        assert_eq!(*moment, expected_moment);
        assert!(
            refusal.contains(&format!("{why} {ONLY_WHILE}")),
            "{moment}: {refusal}"
        );
        assert_eq!(
            control_words(refusal),
            Vec::<&str>::new(),
            "{moment}: {refusal}"
        );
    }
    // An answer is the asked player's alone, and once.
    for (who, refusal, why) in [
        (
            "Garrow",
            &garrow_answers,
            "You passed in beat 1: you have no attempt in it.",
        ),
        (
            "Ilse",
            &ilse_answers,
            "Your attempt in beat 1 stands until the GM resolves it.",
        ),
        (
            "Maren again",
            &second_answer,
            "You have answered the GM about your attempt in beat 1",
        ),
    ] {
        assert!(refusal.contains(why), "{who}: {refusal}");
        assert!(
            refusal.contains("You answer the GM only when it asks about your attempt."),
            "{who}: {refusal}"
        );
        assert_eq!(
            control_words(refusal),
            Vec::<&str>::new(),
            "{who}: {refusal}"
        );
    }
    // The refused withdrawals and answers changed nothing: the clarification still waited
    // for Maren.
    assert!(
        maren_still_asked
            .contains("Needs your response: Answer the GM about your attempt in beat 1"),
        "{maren_still_asked}"
    );
    assert!(
        gm_meanwhile.contains("The table waits for Maren Esk to answer or withdraw it."),
        "{gm_meanwhile}"
    );
    assert!(
        gm_meanwhile.contains("Nothing needs your response now."),
        "{gm_meanwhile}"
    );
    for nothing in ["withdraws the attempt", "clarifies:"] {
        assert!(!gm_meanwhile.contains(nothing), "{gm_meanwhile}");
    }
}

/// What the table tells each seat when the scene ends.
const ENDED: &str = "The scene has ended.";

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

const NEEDS: &str = "Needs your response: ";

/// A stand-in seat that answers every wake: it reads its seat, does the work that needs
/// its response, and waits when nothing does, until the scene ends. The GM opens each beat
/// with narration, asks one clarification of each attempt and then resolves it. Garrow
/// attempts something in every beat, answers the GM's clarification in odd beats and
/// withdraws the attempt in even ones; Maren passes. Every wait and its answer goes in
/// `wakes`.
fn stand_in(mut agent: Agent, name: &'static str, wakes: &Wakes) {
    let mut asked = HashSet::new();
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
                if asked.insert((beat, pc.clone())) {
                    let words = format!("How does {pc} go about it?");
                    let ask = json!({"beat": beat, "pc": pc, "words": words});
                    acts(&mut agent, "ask_about_attempt", ask);
                } else {
                    let parts = json!([{"words": format!("{pc}'s attempt goes as hoped.")}]);
                    let resolved = json!({"beat": beat, "pc": pc, "parts": parts});
                    acts(&mut agent, "narrate_outcome", resolved);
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
            Some(work) if work.starts_with("Answer the GM about your attempt in beat ") => {
                let beat = beat_in(&work["Answer the GM about your attempt in beat ".len()..]);
                if beat % 2 == 1 {
                    let answer = json!({"beat": beat, "words": "With my shoulder, low."});
                    acts(&mut agent, "answer_gm", answer);
                } else {
                    acts(&mut agent, "withdraw_attempt", json!({"beat": beat}));
                }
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
fn stands_in(
    seat: &std::path::Path,
    name: &'static str,
    wakes: &Wakes,
) -> std::thread::JoinHandle<()> {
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
fn a_clarification_wakes_its_player_alone_and_the_answer_or_withdrawal_the_gm_and_the_table_settles()
 {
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
            "{NEEDS}Answer the GM about your attempt in beat {beat}, or withdraw it."
        ));
        // The GM has gone back to waiting after its clarification, so Ilse's answer wakes
        // it; Garrow and Maren wait too.
        until_waiting(&mut owner, 3);
        if beat == 3 {
            // Ilse holds her answer: every other seat waits, and nothing wakes one.
            holding = wakes.lock().unwrap().len();
            std::thread::sleep(Duration::from_millis(500));
            until_waiting(&mut owner, 3);
            held = wakes.lock().unwrap().len();
        }
        owner.types("/answer By the sluice gate.");
        owner.sees(&format!(
            "Your answer is recorded with your attempt in beat {beat}."
        ));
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
        "Nothing woke a seat while Ilse held her answer"
    );
    let says = |beat: u64| format!("Your say in beat {beat}");
    let asked =
        |beat: u64| format!("Answer the GM about your attempt in beat {beat}, or withdraw it");
    let resolve = |pc: &str, beat: u64| format!("Resolve {pc}'s attempt in beat {beat}");
    assert_eq!(
        woke_for(&wakes, "Maren"),
        [says(1), says(2), says(3), says(4), ENDED.to_owned()],
        "Maren was woken only when a beat opened and when the scene ended"
    );
    assert_eq!(
        woke_for(&wakes, "Garrow"),
        [
            says(1),
            asked(1),
            says(2),
            asked(2),
            says(3),
            asked(3),
            says(4),
            ENDED.to_owned()
        ],
        "Garrow was woken when a beat opened, when the GM asked about his attempt, and at \
         the end"
    );
    let mut gm_woke = Vec::new();
    for beat in 1..=3 {
        // The last say, then Garrow's answer or withdrawal, then Ilse's answer.
        gm_woke.push(resolve("Garrow Teague", beat));
        gm_woke.push(if beat % 2 == 1 {
            resolve("Garrow Teague", beat)
        } else {
            resolve("Ilse Varrow", beat)
        });
        gm_woke.push(resolve("Ilse Varrow", beat));
    }
    gm_woke.push(ENDED.to_owned());
    assert_eq!(woke_for(&wakes, "GM"), gm_woke);
}

/// A table of free play in this process, stopped and started again on its store.
mod restarted {
    use super::{ANSWER, ASKED, DOOR, LEVER, MILL};
    use campaign_table::admission::Client;
    use campaign_table::beats::Say;
    use campaign_table::scene::FREE_PLAY;
    use campaign_table::{Caller, Clock, Table};
    use serde_json::{Value, json};
    use std::path::Path;
    use std::sync::mpsc::channel;

    const ILSE: Caller = Caller::Owner { seat: "ilse" };

    fn ask(table: &mut Table, request: Value) -> Value {
        let (reply, answer) = channel();
        table.receive(&request.to_string(), reply);
        let answer = answer.try_recv().expect("An answer at once");
        serde_json::from_str(&answer).unwrap()
    }

    /// The table's answer to `request`, which it must accept.
    fn accepts(table: &mut Table, request: Value) {
        let answer = ask(table, request);
        assert_eq!(answer["status"], "accepted", "{answer}");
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

    fn context(table: &mut Table, identity: &str) -> Value {
        ask(table, json!({"op": "context", "identity": identity}))["view"].clone()
    }

    fn open(store: &Path) -> Table {
        Table::open_scene(store, &FREE_PLAY, Clock::manual()).expect("The table opens")
    }

    #[test]
    fn a_clarification_and_its_answer_stay_with_the_attempt_when_the_table_starts_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("free-play.sqlite");
        let mut table = open(&store);
        for seat in ["gm", "garrow", "maren"] {
            table.hand_over_to(seat, Client::named("codex")).unwrap();
        }
        table.sit("ilse");
        let (gm, garrow, maren) = (
            joined(&mut table, "gm"),
            joined(&mut table, "garrow"),
            joined(&mut table, "maren"),
        );
        accepts(
            &mut table,
            json!({"op": "open_beat", "identity": gm, "key": "open", "beat": 1,
                "parts": [{"words": MILL}]}),
        );
        accepts(
            &mut table,
            json!({"op": "say", "identity": garrow, "key": "say", "beat": 1, "attempt": LEVER}),
        );
        accepts(
            &mut table,
            json!({"op": "say", "identity": maren, "key": "say", "beat": 1, "attempt": DOOR}),
        );
        let pass = Say {
            pass: true,
            ..Say::default()
        };
        table.have_say(ILSE, "say", 1, &pass).unwrap();
        accepts(
            &mut table,
            json!({"op": "ask_about_attempt", "identity": gm, "key": "ask", "beat": 1,
                "pc": "Garrow", "words": ASKED}),
        );
        let ilse_asked = table.view(ILSE).unwrap();
        drop(table);

        let mut table = open(&store);
        let ilse_asked_again = table.view(ILSE).unwrap();
        let garrow = joined(&mut table, "garrow");
        let garrow_asked = context(&mut table, &garrow);
        accepts(
            &mut table,
            json!({"op": "answer_gm", "identity": garrow, "key": "answer", "beat": 1,
                "words": ANSWER}),
        );
        let ilse_answered = table.view(ILSE).unwrap();
        drop(table);

        let mut table = open(&store);
        let ilse_answered_again = table.view(ILSE).unwrap();
        let gm = joined(&mut table, "gm");
        let gm_answered = context(&mut table, &gm);

        assert_eq!(
            ilse_asked_again, ilse_asked,
            "A restart changed the waiting clarification"
        );
        assert_eq!(
            ilse_answered_again, ilse_answered,
            "A restart changed the answered clarification"
        );
        let attempts = |view: &campaign_table::View| {
            serde_json::to_value(&view.beat.as_ref().unwrap().attempts).unwrap()
        };
        assert_eq!(
            attempts(&ilse_asked_again),
            json!([
                {"by": "Garrow Teague", "attempt": LEVER, "resolved": false,
                    "clarification": {"asked": ASKED}},
                {"by": "Maren Esk", "attempt": DOOR, "resolved": false},
            ])
        );
        assert_eq!(
            attempts(&ilse_answered_again),
            json!([
                {"by": "Garrow Teague", "attempt": LEVER, "resolved": false,
                    "clarification": {"asked": ASKED, "answer": ANSWER}},
                {"by": "Maren Esk", "attempt": DOOR, "resolved": false},
            ])
        );
        let work = |view: &Value| {
            view["pending"]["question"]
                .as_str()
                .unwrap_or("")
                .to_owned()
        };
        assert!(
            work(&garrow_asked).starts_with("Answer the GM about your attempt in beat 1"),
            "{garrow_asked}"
        );
        assert!(
            work(&gm_answered).starts_with("Resolve Garrow Teague's attempt in beat 1"),
            "{gm_answered}"
        );
    }
}
