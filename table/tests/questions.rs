//! Questions to the GM in free play, at the running table as the owner and the seats'
//! tools reach it: the `campaign-table` process on the public scene of free play, with the
//! owner typing at its console as Ilse, and the real `campaign-seat` bridge driven by
//! scripted MCP clients for the GM, Garrow and Maren. From a beat's opening until the next
//! beat opens a PC may ask the GM a question out of character, which stays between them, three
//! in a beat; the GM answers each before its next act
//! (docs/foundation/time-and-recovery.md, PACE-14 and PACE-15; spec #205, "Who is told").

mod support;

use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use support::free::{
    CLOSED, ENDED, ITS_ANSWER, MILL, SEATED, Wakes, acts, after, args, follows, line, narration,
    number_in, opening, opens, outcome, part, refused, reports, seated, stands_in,
    stands_in_through_a_restart, until_sessions_wait, waits, woke_for, work,
};
use support::holds;
use support::play::{Agent, Owner, PATIENCE};

#[test]
fn the_pc_who_asks_and_the_gm_alone_see_a_question_and_the_gms_answer_with_its_kind() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let question = "How deep is the millrace by the cart?";
    let answer = "Waist deep and fast; the cart's near wheel hangs over it.";

    opens(&mut gm, 1, MILL);
    let ilse_saw = owner.sees("Needs your response: Your say in beat 1");
    let asked = acts(&mut garrow, "ask_gm", json!({"beat": 1, "words": question}));
    let gm_work = acts(&mut gm, "get_context", json!({}));
    let answered = acts(
        &mut gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": answer}),
    );
    let gm_after = acts(&mut gm, "get_context", json!({}));
    owner.types("/pass");
    let ilse_saw = ilse_saw + &owner.sees("Said in beat 1.");
    let garrow_after = acts(&mut garrow, "get_context", json!({}));
    let maren_after = acts(&mut maren, "get_context", json!({}));
    owner.leaves();

    assert!(asked.contains("Asked the GM."), "{asked}");
    assert!(
        gm_work.contains(&format!(
            "Needs your response: Answer question 1 from Garrow Teague: {question}"
        )),
        "{gm_work}"
    );
    assert!(
        answered.contains("Answered question 1, from Garrow Teague."),
        "{answered}"
    );
    let asks = format!("Garrow Teague asks the GM: {question}");
    let tells = format!("The GM answers Garrow Teague. What Garrow Teague can tell: {answer}");
    for (whose, seen) in [("Garrow", &garrow_after), ("The GM", &gm_after)] {
        assert!(seen.contains(&asks), "{whose}:\n{seen}");
        assert!(seen.contains(&tells), "{whose}:\n{seen}");
    }
    for (whose, seen) in [("Ilse", &ilse_saw), ("Maren", &maren_after)] {
        for untold in [
            "Garrow Teague asks the GM",
            "The GM answers",
            question,
            answer,
        ] {
            assert!(!seen.contains(untold), "{whose}, {untold:?}:\n{seen}");
        }
    }
}

/// Ilse's question to the GM, and the GM's answer to it.
const ASKED: &str = "Is the loft door barred from inside?";
const ITS_WORDS: &str = "Barred, and the bar is new oak.";
/// Maren's words, which resemble Ilse's question without being it.
const LIKE_IT: &str = "Is the loft door barred, do you think?";

/// What Garrow's and Maren's seats received through one beat in which Ilse asks the GM
/// a question, or does not, in order, with the GM's view and the owner's console for the table
/// with the question.
struct Others {
    /// Every answer Garrow's and Maren's seats got, labelled.
    seen: Vec<(&'static str, String)>,
    gm: String,
    console: String,
}

/// Play one beat at a table of its own, in which Ilse asks the GM `ASKED` at the
/// console and the GM answers, when `asks`: what the other seats received.
fn one_beat(asks: bool) -> Others {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let mut seen = Vec::new();

    acts(
        &mut gm,
        "open_beat",
        opening(
            1,
            &[
                narration(MILL),
                narration("A lamp burns behind the loft door."),
            ],
        ),
    );
    seen.push((
        "Garrow's context",
        acts(&mut garrow, "get_context", json!({})),
    ));
    seen.push((
        "Garrow's say",
        acts(
            &mut garrow,
            "say",
            json!({"beat": 1, "words": "I'll take the door.", "attempt": "Lean on the barred door."}),
        ),
    ));
    let garrow_waits = waits(garrow);
    seen.push((
        "Maren's context",
        acts(&mut maren, "get_context", json!({})),
    ));
    let mut console = owner.sees("Garrow Teague attempts: Lean on the barred door.");
    let mut gm_saw = String::new();
    if asks {
        owner.types(&format!("/ask {ASKED}"));
        console += &owner.sees("Asked the GM.");
        gm_saw = acts(&mut gm, "get_context", json!({}));
        acts(
            &mut gm,
            "answer_question",
            json!({"question": 1, "kind": "can_tell", "words": ITS_WORDS}),
        );
        console += &owner.sees(ITS_WORDS);
    }
    seen.push((
        "Maren's say",
        acts(
            &mut maren,
            "say",
            json!({"beat": 1, "words": LIKE_IT, "attempt": "Steady the wheel for Ilse."}),
        ),
    ));
    seen.push((
        "Maren's second say",
        refused(&mut maren, "say", json!({"beat": 1, "pass": true})),
    ));
    seen.push((
        "Maren's question to the GM",
        acts(
            &mut maren,
            "ask_gm",
            json!({"beat": 1, "words": "Does the wheel turn freely?"}),
        ),
    ));
    acts(
        &mut gm,
        "answer_question",
        json!({"question": if asks { 2 } else { 1 }, "kind": "would_have_to_try", "words": "Only with the brake freed."}),
    );
    owner.types("/attempt Climb the wet mill wheel to the loft door.");
    console += &owner.sees("Said in beat 1.");
    for pc in ["Garrow Teague", "Maren Esk", "Ilse Varrow"] {
        follows(&mut gm, 1, pc, &format!("{pc}'s attempt goes as hoped."));
    }
    opens(&mut gm, 2, "The shutter bangs.");
    let (mut garrow, woken) = garrow_waits.join().unwrap();
    seen.push(("Garrow's wait", woken));
    seen.push((
        "Garrow's context after",
        acts(&mut garrow, "get_context", json!({})),
    ));
    seen.push((
        "Maren's context after",
        acts(&mut maren, "get_context", json!({})),
    ));
    seen.push((
        "Garrow's question for a closed beat",
        refused(
            &mut garrow,
            "ask_gm",
            json!({"beat": 1, "words": "Who barred it?"}),
        ),
    ));
    seen.push((
        "Garrow's say for a closed beat",
        refused(&mut garrow, "say", json!({"beat": 1, "pass": true})),
    ));
    // Garrow's seat changes controller: the incoming session's first context.
    owner.types("/hand-over garrow");
    let mut fresh = Agent::launch(&owner.seat_file("Garrow Teague"));
    seen.push((
        "Garrow's fresh session",
        acts(&mut fresh, "get_context", json!({})),
    ));
    gm_saw += &acts(&mut gm, "get_context", json!({}));
    console += &owner.sees("Needs your response: Your say in beat 2");
    drop(garrow);
    owner.leaves();
    // The table starts again on the same store: what each seat finds there.
    let mut owner = Owner::launch(data.path(), &args("--free-play --seat ilse"));
    console += &owner.sees("Needs your response: Your say in beat 2");
    seen.push((
        "Garrow after a restart",
        acts(&mut fresh, "get_context", json!({})),
    ));
    seen.push((
        "Maren after a restart",
        acts(&mut maren, "get_context", json!({})),
    ));
    owner.leaves();
    Others {
        seen,
        gm: gm_saw,
        console,
    }
}

#[test]
fn a_question_leaves_every_other_seat_exactly_as_it_would_be_without_it() {
    let with = one_beat(true);
    let without = one_beat(false);

    // Compared whole: context, history, answers to a say, a wait's answer, refusals, a
    // fresh session's context and the recap after a restart.
    assert_eq!(with.seen.len(), without.seen.len());
    for ((what, seen), (_, unasked)) in with.seen.iter().zip(&without.seen) {
        assert_eq!(seen, unasked, "{what} differs");
    }
    // The question and its answer reached the GM and the PC who asked, and nobody else.
    for (whose, text) in [("The GM", &with.gm), ("Ilse", &with.console)] {
        assert!(holds(text, ASKED), "{whose}:\n{text}");
        assert!(holds(text, ITS_WORDS), "{whose}:\n{text}");
    }
    assert!(
        with.console
            .contains(&format!("Ilse Varrow asks the GM: {ASKED}")),
        "{}",
        with.console
    );
    assert!(
        with.console.contains(&format!(
            "The GM answers Ilse Varrow. What Ilse Varrow can tell: {ITS_WORDS}"
        )),
        "{}",
        with.console
    );
    for (what, seen) in &with.seen {
        assert!(!holds(seen, ASKED), "{what}:\n{seen}");
        assert!(!holds(seen, ITS_WORDS), "{what}:\n{seen}");
    }
    // The search finds the question in a line that quotes it, and stays quiet on innocent
    // text that resembles it: Maren's own words, which every seat heard, a fragment, the
    // words run into longer ones, and the table's own words for a question.
    assert!(holds(&format!("Ilse Varrow asks the GM: {ASKED}"), ASKED));
    assert!(with.seen.iter().any(|(_, seen)| seen.contains(LIKE_IT)));
    for innocent in [
        LIKE_IT,
        "the loft door",
        "This the loft door barred from insides?",
        "Is the loft door barred from in side?",
        "Questions you have asked the GM in beat 1: 0 of 3.",
        "asks the GM: The GM answers Ilse Varrow.",
    ] {
        assert!(!holds(innocent, ASKED), "{innocent}");
    }
}

/// Tables of free play in this process, whose seats' views the test reads whole, as the
/// table sends them, numbers and all: the bridge shows a session only its words.
mod whole_views {
    use super::support::free::{narration, opening, request};
    use campaign_table::admission::Client;
    use campaign_table::scene::FREE_PLAY;
    use campaign_table::{Caller, Clock, Table};
    use serde_json::{Value, json};
    use std::sync::mpsc::channel;

    const ILSE: Caller = Caller::Owner { seat: "ilse" };

    fn ask(table: &mut Table, request: Value) -> Value {
        let (reply, answer) = channel();
        table.receive(&request.to_string(), reply);
        let answer = answer.try_recv().expect("An answer at once");
        serde_json::from_str(&answer).unwrap()
    }

    fn seated(table: &mut Table, seat: &str) -> String {
        let credential = table.hand_over_to(seat, Client::named("codex")).unwrap();
        let joined = ask(table, json!({"op": "join", "credential": credential}));
        joined["identity"].as_str().unwrap().to_owned()
    }

    fn accepted(table: &mut Table, request: Value) {
        let answer = ask(table, request);
        assert_eq!(answer["status"], "accepted", "{answer}");
    }

    /// Two beats at a table where Ilse asks the GM in the first, when `asks`: Garrow's
    /// and Maren's views, whole, as each beat opens and after each say.
    fn views(asks: bool) -> Vec<Value> {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("free-play.sqlite");
        let mut table = Table::open_scene(&store, &FREE_PLAY, Clock::manual()).unwrap();
        let gm = seated(&mut table, "gm");
        let garrow = seated(&mut table, "garrow");
        let maren = seated(&mut table, "maren");
        table.sit("ilse");
        let mut seen = Vec::new();
        let mut look = |table: &mut Table| {
            for identity in [&garrow, &maren] {
                seen.push(ask(table, json!({"op": "context", "identity": identity})));
            }
        };
        for beat in 1..=2 {
            accepted(
                &mut table,
                request(
                    "open_beat",
                    &gm,
                    &format!("open-{beat}"),
                    opening(beat, &[narration("Rain.")]),
                ),
            );
            look(&mut table);
            if asks && beat == 1 {
                table
                    .ask_gm(ILSE, "ask-1", 1, "Is the loft door barred?")
                    .unwrap();
                accepted(
                    &mut table,
                    json!({"op": "answer_question", "identity": gm, "key": "answer-1",
                        "question": 1, "kind": "can_tell", "words": "It is."}),
                );
            }
            for (pc, key) in [(&garrow, "garrow"), (&maren, "maren")] {
                accepted(
                    &mut table,
                    json!({"op": "say", "identity": pc, "key": format!("{key}-{beat}"),
                        "beat": beat, "pass": true}),
                );
                look(&mut table);
            }
            table
                .have_say(
                    ILSE,
                    &format!("ilse-{beat}"),
                    beat,
                    &campaign_table::beats::Say {
                        pass: true,
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        seen
    }

    #[test]
    fn a_question_moves_no_number_another_pcs_view_holds() {
        let with = views(true);
        let without = views(false);

        assert_eq!(with.len(), 12);
        for (seen, unasked) in with.iter().zip(&without) {
            assert_eq!(seen["status"], "context", "{seen}");
            assert_eq!(seen, unasked);
        }
        // The views hold the numbers their work is told by, which would show a difference.
        assert!(
            with.iter()
                .any(|seen| seen["view"]["pending"]["revision"].is_u64()),
            "{with:?}"
        );
    }
}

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
fn a_question_is_asked_until_the_next_beat_opens_leaves_the_say_unused_and_holds_the_gm_until_answered()
 {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let brake = "Can I see a way round to the brake lever?";
    let mut refusals = Vec::new();
    let mut refuse = |agent: &mut Agent, tool: &str, arguments: Value| {
        let answer = refused(agent, tool, arguments);
        refusals.push(answer.clone());
        answer
    };

    let before_opening = refuse(&mut garrow, "ask_gm", json!({"beat": 1, "words": brake}));
    opens(&mut gm, 1, MILL);
    let wordless = refuse(&mut garrow, "ask_gm", json!({"beat": 1, "words": "  "}));
    acts(&mut garrow, "ask_gm", json!({"beat": 1, "words": brake}));
    let garrow_after_asking = acts(&mut garrow, "get_context", json!({}));
    // The other PCs have their say while Garrow's question waits, and so does Garrow.
    acts(
        &mut maren,
        "say",
        json!({"beat": 1, "attempt": "Work the cart free of the mud."}),
    );
    owner.types("/attempt Climb the wet mill wheel.");
    owner.sees("Said in beat 1.");
    acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    let after_last_say = acts(
        &mut garrow,
        "ask_gm",
        json!({"beat": 1, "words": "Is the wheel slick?"}),
    );
    let resolving = refuse(
        &mut gm,
        "narrate_outcome",
        outcome(1, "Maren Esk", &[narration("The cart shifts.")]),
    );
    let opening_unresolved = refuse(&mut gm, "open_beat", opening(2, &[narration("Dawn.")]));
    let answered = acts(
        &mut gm,
        "answer_question",
        json!({"question": 1, "kind": "cannot_be_done", "words": "Not unseen: the yard is lit."}),
    );
    let again = refuse(
        &mut gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": "Once more."}),
    );
    let resolving_the_second = refuse(
        &mut gm,
        "narrate_outcome",
        outcome(1, "Maren Esk", &[narration("The cart shifts.")]),
    );
    let answered_second = acts(
        &mut gm,
        "answer_question",
        json!({"question": 2, "kind": "can_tell", "words": "Slick, and turning."}),
    );
    for pc in ["Maren Esk", "Ilse Varrow"] {
        follows(&mut gm, 1, pc, "It goes as hoped.");
    }
    opens(&mut gm, 2, "The shutter bangs.");
    // In beat 2 everyone passes while Maren's question waits.
    acts(
        &mut maren,
        "ask_gm",
        json!({"beat": 2, "words": "Do I hear voices in the loft?"}),
    );
    acts(&mut maren, "say", json!({"beat": 2, "pass": true}));
    acts(&mut garrow, "say", json!({"beat": 2, "pass": true}));
    owner.types("/pass");
    owner.sees("Said in beat 2.");
    let gm_holds = acts(&mut gm, "get_context", json!({}));
    let opening = refuse(&mut gm, "open_beat", opening(3, &[]));
    let answered_last = acts(
        &mut gm,
        "answer_question",
        json!({"question": 3, "kind": "can_tell", "words": "Two men, arguing about money."}),
    );
    let opened = opens(&mut gm, 3, "The voices stop.");
    let maren_after = acts(&mut maren, "get_context", json!({}));
    owner.leaves();

    assert!(
        before_opening
            .contains("Beat 1 is not open yet. Wait for the GM to open beat 1, and ask then."),
        "{before_opening}"
    );
    assert!(wordless.contains("A question needs words"), "{wordless}");
    // Asking used no say: Garrow's is still owed, and he had it afterwards.
    assert!(
        garrow_after_asking.contains("Needs your response: Your say in beat 1"),
        "{garrow_after_asking}"
    );
    assert!(
        garrow_after_asking.contains("Say owed: Ilse Varrow, Garrow Teague and Maren Esk."),
        "{garrow_after_asking}"
    );
    assert!(
        garrow_after_asking.contains("Your question waits for the GM's answer: Can I see"),
        "{garrow_after_asking}"
    );
    assert!(
        after_last_say.contains("You have asked 2 of your 3 questions in beat 1."),
        "{after_last_say}"
    );
    assert!(
        resolving_the_second.contains("Question 2 from Garrow Teague waits for your answer."),
        "{resolving_the_second}"
    );
    for held in [&resolving, &opening_unresolved] {
        assert!(
            held.contains("Question 1 from Garrow Teague waits for your answer."),
            "{held}"
        );
    }
    assert!(
        resolving.contains("Answer every question before you resolve an attempt."),
        "{resolving}"
    );
    assert!(
        answered.contains("Answered question 1, from Garrow Teague. Only Garrow Teague and you see the answer. Answer question 2 from Garrow Teague next."),
        "{answered}"
    );
    assert!(
        answered_second.ends_with("Resolve Maren Esk's attempt next."),
        "{answered_second}"
    );
    assert!(again.contains("Question 1 is answered already."), "{again}");
    assert!(
        gm_holds.contains(
            "Needs your response: Answer question 3 from Maren Esk: Do I hear \
             voices in the loft?"
        ),
        "{gm_holds}"
    );
    assert!(
        opening.contains(
            "Question 3 from Maren Esk waits for your answer. Answer every question before you \
             open the next beat."
        ),
        "{opening}"
    );
    assert!(
        answered_last.contains("Only Maren Esk and you see the answer. Open beat 3 next."),
        "{answered_last}"
    );
    assert!(opened.contains("Beat 3 is open."), "{opened}");
    assert!(
        maren_after.contains(
            "The GM answers Maren Esk. What Maren Esk can tell: Two men, arguing about \
             money."
        ),
        "{maren_after}"
    );
    for refusal in &refusals {
        assert_eq!(control_words(refusal), Vec::<&str>::new(), "{refusal}");
    }
}

#[test]
fn each_pc_has_three_questions_a_beat_the_fourth_is_refused_and_its_count_is_its_own_through_a_restart()
 {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let questions = [
        "Does the wheel creak when it turns?",
        "Could I force the barred door?",
        "Do I know the men's names?",
    ];
    let answers = [
        ("can_tell", "It groans like a ship."),
        ("would_have_to_try", "It is stout, and the bar is new."),
        (
            "cannot_be_done",
            "Not from here: you have never heard them named.",
        ),
    ];

    opens(&mut gm, 1, MILL);
    let mut asked = Vec::new();
    for words in questions {
        asked.push(acts(
            &mut garrow,
            "ask_gm",
            json!({"beat": 1, "words": words}),
        ));
    }
    let fourth = refused(
        &mut garrow,
        "ask_gm",
        json!({"beat": 1, "words": "Is the moon up?"}),
    );
    for (number, (kind, words)) in answers.iter().enumerate() {
        acts(
            &mut gm,
            "answer_question",
            json!({"question": number + 1, "kind": kind, "words": words}),
        );
    }
    let garrow_before = acts(&mut garrow, "get_context", json!({}));
    let maren_before = acts(&mut maren, "get_context", json!({}));
    let gm_before = acts(&mut gm, "get_context", json!({}));
    owner.types("/seats");
    let ilse_before = owner.sees("Seats (only you see this):");
    owner.leaves();
    // The table starts again on the same store.
    let mut owner = Owner::launch(data.path(), &args("--free-play --seat ilse"));
    owner.sees("Needs your response: Your say in beat 1");
    let garrow_restarted = acts(&mut garrow, "get_context", json!({}));
    let fourth_restarted = refused(
        &mut garrow,
        "ask_gm",
        json!({"beat": 1, "words": "Is the moon up, then?"}),
    );
    acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    acts(&mut maren, "say", json!({"beat": 1, "pass": true}));
    owner.types("/pass");
    owner.sees("Said in beat 1.");
    acts(&mut gm, "open_beat", opening(2, &[]));
    let garrow_next = acts(&mut garrow, "get_context", json!({}));
    let asked_next = acts(
        &mut garrow,
        "ask_gm",
        json!({"beat": 2, "words": "Is the moon up?"}),
    );
    owner.leaves();

    for (number, asked) in asked.iter().enumerate() {
        let count = format!(
            "You have asked {} of your 3 questions in beat 1.",
            number + 1
        );
        assert!(asked.contains(&count), "{asked}");
    }
    assert!(
        fourth.contains(
            "You have asked the GM 3 questions in beat 1, as many as a PC may ask in a beat. \
             Ask again once beat 2 opens."
        ),
        "{fourth}"
    );
    assert_eq!(fourth_restarted, fourth);
    let count = "Questions you have asked the GM in beat 1: 3 of 3.";
    for (whose, seen) in [
        ("Garrow", &garrow_before),
        ("Garrow restarted", &garrow_restarted),
    ] {
        assert!(seen.contains(count), "{whose}:\n{seen}");
        // Each kind of answer, recorded with its words.
        for told in [
            "The GM answers Garrow Teague. What Garrow Teague can tell: It groans like a ship.",
            "The GM answers Garrow Teague. Garrow Teague would have to try: It is stout, and \
             the bar is new.",
            "The GM answers Garrow Teague. It cannot be done: Not from here: you have \
             never heard them named.",
        ] {
            assert!(seen.contains(told), "{told:?} in {whose}:\n{seen}");
        }
    }
    // The count is shown to Garrow's seat alone.
    assert!(
        maren_before.contains("Questions you have asked the GM in beat 1: 0 of 3."),
        "{maren_before}"
    );
    for (whose, seen) in [
        ("Maren", &maren_before),
        ("GM", &gm_before),
        ("Ilse", &ilse_before),
    ] {
        assert!(!seen.contains("3 of 3"), "{whose}:\n{seen}");
    }
    assert!(
        !gm_before.contains("Questions you have asked"),
        "{gm_before}"
    );
    // The count goes back to nothing in the next beat.
    assert!(
        garrow_next.contains("Questions you have asked the GM in beat 2: 0 of 3."),
        "{garrow_next}"
    );
    assert!(
        asked_next.contains("You have asked 1 of your 3 questions in beat 2."),
        "{asked_next}"
    );
}

/// A wait an agent holds on a thread of its own: the agent back once it is answered, and
/// the receiver of whatever answered it, which a test can look at without waiting for it.
type Held = (JoinHandle<Agent>, Receiver<String>);

/// `agent` waits for the table on a thread of its own, whatever its wait answers.
fn holds_a_wait(mut agent: Agent) -> Held {
    let (sent, answered) = std::sync::mpsc::channel();
    let waiting = std::thread::spawn(move || {
        let (answer, _) = agent.calls("wait_for_event", json!({}));
        let _ = sent.send(answer);
        agent
    });
    (waiting, answered)
}

/// The agent whose wait [`holds_a_wait`] holds, and what answered it, which must come within
/// the owner's patience.
fn woken((waiting, answered): Held) -> (Agent, String) {
    let answer = answered
        .recv_timeout(PATIENCE)
        .expect("The wait was never answered");
    (waiting.join().unwrap(), answer)
}

/// How the owner's diagnostics show a session that waits for the table.
const WAITING: &str = "waiting for the table";

/// How they show a PC's session that waits for the GM's answer to its own question while
/// its say is owed.
const FOR_ITS_ANSWER: &str = "waiting for the answer to its question; its say is owed";

/// Wait until the owner's diagnostics show `pc`'s session holding its wait, as `state`
/// says. That wait, whose answer `answered` receives, must not be answered first.
fn until_held(owner: &mut Owner, pc: &str, state: &str, answered: &Receiver<String>) {
    let held = format!("{pc}: handed over, held by a session: {state}");
    let started = Instant::now();
    loop {
        if let Ok(answer) = answered.try_recv() {
            panic!("{pc}'s wait was answered before the owner saw it held: {answer}");
        }
        let seats = owner.seats();
        if seats.contains(&held) {
            return;
        }
        assert!(
            started.elapsed() < PATIENCE,
            "The owner never saw {held:?} in:\n{seats}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_question_wakes_the_gm_and_its_answer_wakes_the_pc_who_asked_and_no_other_seat() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let mule = "Is the mule calm enough to pull?";
    let teodric = "Is Teodric among the men in grey?";

    opens(&mut gm, 1, MILL);
    let gm_waits = holds_a_wait(gm);
    until_held(&mut owner, "The GM", WAITING, &gm_waits.1);
    acts(&mut maren, "say", json!({"beat": 1, "pass": true}));
    acts(&mut maren, "ask_gm", json!({"beat": 1, "words": mule}));
    let maren_waits = holds_a_wait(maren);
    let (mut gm, gm_woken) = woken(gm_waits);
    acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    acts(&mut garrow, "ask_gm", json!({"beat": 1, "words": teodric}));
    let garrow_waits = holds_a_wait(garrow);
    until_held(&mut owner, "Garrow Teague", WAITING, &garrow_waits.1);
    acts(
        &mut gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": "Calm, and hungry."}),
    );
    let (maren, maren_woken) = woken(maren_waits);
    // Maren's answer, of which Garrow was told nothing, did not wake him.
    let garrow_slept = garrow_waits.1.try_recv().is_err();
    until_held(&mut owner, "Garrow Teague", WAITING, &garrow_waits.1);
    acts(
        &mut gm,
        "answer_question",
        json!({"question": 2, "kind": "can_tell", "words": "He is, at the loft door."}),
    );
    let (_garrow, garrow_woken) = woken(garrow_waits);
    // Ilse asks the GM at the console while Maren and the GM wait.
    let maren_waits = holds_a_wait(maren);
    let gm_waits = holds_a_wait(gm);
    until_held(&mut owner, "Maren Esk", WAITING, &maren_waits.1);
    until_held(&mut owner, "The GM", WAITING, &gm_waits.1);
    owner.types("/ask Can I reach the loft door from the wheel's top paddle?");
    owner.sees("Asked the GM.");
    let (mut gm, gm_woken_again) = woken(gm_waits);
    acts(
        &mut gm,
        "answer_question",
        json!({"question": 3, "kind": "would_have_to_try", "words": "With a long reach."}),
    );
    owner.sees("With a long reach.");
    let maren_slept = maren_waits.1.try_recv().is_err();
    until_held(&mut owner, "Maren Esk", WAITING, &maren_waits.1);
    owner.types("/pass");
    owner.sees("Said in beat 1.");
    opens(&mut gm, 2, "The rain eases.");
    let (_maren, maren_woken_again) = woken(maren_waits);
    owner.leaves();

    assert!(
        gm_woken.contains(&format!(
            "Needs your response: Answer question 1 from Maren Esk: {mule}"
        )),
        "{gm_woken}"
    );
    assert!(
        maren_woken
            .contains("The GM answers Maren Esk. What Maren Esk can tell: Calm, and hungry."),
        "{maren_woken}"
    );
    assert!(
        maren_woken.contains("Nothing needs your response now."),
        "{maren_woken}"
    );
    assert!(garrow_slept, "Maren's answer woke Garrow");
    assert!(
        garrow_woken.contains(
            "The GM answers Garrow Teague. What Garrow Teague can tell: He is, at the \
             loft door."
        ),
        "{garrow_woken}"
    );
    assert!(
        gm_woken_again.contains("Needs your response: Answer question 3 from Ilse Varrow"),
        "{gm_woken_again}"
    );
    assert!(maren_slept, "Ilse's question or its answer woke Maren");
    // What woke Maren next was the next beat, and nothing of Ilse's question came with it.
    assert!(
        maren_woken_again.contains("Needs your response: Your say in beat 2"),
        "{maren_woken_again}"
    );
    assert!(
        !maren_woken_again.contains("loft door from the wheel"),
        "{maren_woken_again}"
    );
}

/// The GM's act `tool`, which the table refuses when a question has come since the GM last
/// read its seat: the GM then reads it again.
fn acts_unless_asked(gm: &mut Agent, tool: &str, arguments: Value) {
    let (answer, refused) = gm.calls(tool, arguments);
    assert!(
        !refused || answer.contains("waits for your answer. Answer every question before you"),
        "{tool}: {answer}"
    );
}

/// What the stand-in seat `name` does with what it reads of its seat, `seen`: the GM
/// answers each question it is asked, opens each beat with narration and resolves each
/// attempt. In each beat Garrow asks the GM, then attempts something; Maren passes, then
/// asks while the beat is open. Whether it did anything.
fn plays(name: &'static str) -> impl FnMut(&mut Agent, &str) -> bool + Send + 'static {
    move |agent, seen| {
        let asking = seen.contains(": 0 of 3.");
        match work(seen) {
            Some(work) if work.starts_with("Answer question ") => {
                let question = number_in(&work["Answer question ".len()..]);
                let answer = json!({"question": question, "kind": "can_tell", "words": "Nothing more than you see."});
                acts(agent, "answer_question", answer);
            }
            Some(work) if work.starts_with("Open beat ") => {
                let beat = number_in(&work["Open beat ".len()..]);
                let words = narration(&format!("Beat {beat}: the rain does not let up."));
                acts_unless_asked(agent, "open_beat", opening(beat, &[words]));
            }
            Some(work) if work.starts_with("Resolve ") => {
                let pc = &work["Resolve ".len()..work.find("'s attempt in beat ").unwrap()];
                let beat = number_in(after(work, "'s attempt in beat "));
                let words = narration(&format!("{pc}'s attempt goes as hoped."));
                acts_unless_asked(agent, "narrate_outcome", outcome(beat, pc, &[words]));
            }
            Some(work) if work.starts_with("Your say in beat ") => {
                let beat = number_in(&work["Your say in beat ".len()..]);
                if name == "Garrow" && asking {
                    let question = json!({"beat": beat, "words": "Is anyone watching the yard?"});
                    acts(agent, "ask_gm", question);
                } else if name == "Garrow" {
                    let say = json!({"beat": beat, "attempt": "Try the barred door again."});
                    acts(agent, "say", say);
                } else {
                    acts(agent, "say", json!({"beat": beat, "pass": true}));
                }
            }
            _ if name == "Maren" && asking && seen.contains("is open: each PC has one say") => {
                let beat = number_in(after(seen, "Questions you have asked the GM in beat "));
                let question = json!({"beat": beat, "words": "Does the mule stand still?"});
                // The next beat may open before the question arrives: the table says so.
                let _ = agent.calls("ask_gm", question);
            }
            _ => return false,
        }
        true
    }
}

#[test]
fn stand_ins_that_answer_every_wake_ask_and_answer_questions_and_fall_quiet_while_one_seat_holds_its_say()
 {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &args(SEATED));
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    let wakes = Wakes::default();
    let garrow = stands_in(&garrow, "Garrow", &wakes, plays("Garrow"));
    let maren = stands_in(&maren, "Maren", &wakes, plays("Maren"));
    until_sessions_wait(&mut owner, 2);
    let gm = stands_in(&gm, "GM", &wakes, plays("GM"));
    for beat in 1..=3 {
        owner.sees(&format!("Needs your response: Your say in beat {beat}"));
        owner.types("/attempt Look for another way up.");
        owner.sees(&format!("Said in beat {beat}."));
    }
    // Ilse holds her say in beat 4: the others ask, are answered and have their say, and
    // every seat falls quiet.
    owner.sees("Needs your response: Your say in beat 4");
    until_sessions_wait(&mut owner, 3);
    let holding = wakes.lock().unwrap().len();
    std::thread::sleep(std::time::Duration::from_millis(500));
    until_sessions_wait(&mut owner, 3);
    let held = wakes.lock().unwrap().len();
    owner.types("/stop");
    owner.sees(ENDED);
    for seat in [garrow, maren, gm] {
        seat.join().expect("Each seat played to the end");
    }
    owner.leaves();

    assert_eq!(held, holding, "Nothing woke a seat while Ilse held her say");
    for pc in ["Garrow", "Maren"] {
        let woke = woke_for(&wakes, pc);
        let work: Vec<&String> = woke.iter().filter(|wake| *wake != ITS_ANSWER).collect();
        assert_eq!(
            work,
            [
                "Your say in beat 1",
                "Your say in beat 2",
                "Your say in beat 3",
                "Your say in beat 4",
                ENDED,
            ],
            "{pc} was woken by a beat opening, an answer to its own question and the end \
             alone: {woke:?}"
        );
    }
    let gm_woke = woke_for(&wakes, "GM");
    assert_eq!(
        gm_woke.last().map(String::as_str),
        Some(ENDED),
        "{gm_woke:?}"
    );
    for work in &gm_woke[..gm_woke.len() - 1] {
        assert!(
            work.starts_with("Answer question ") || work.starts_with("Resolve "),
            "The GM was woken by a question or a beat's last say alone: {gm_woke:?}"
        );
    }
    assert!(
        gm_woke
            .iter()
            .any(|work| work.starts_with("Answer question ")),
        "{gm_woke:?}"
    );
}

#[test]
fn after_a_restart_a_seat_that_waits_again_is_woken_by_its_own_work_and_not_by_what_it_was_shown() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &args(SEATED));
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    let wakes = Wakes::default();
    let mut returns = Vec::new();
    let mut seat = |file: &std::path::Path, name: &'static str| {
        let (back, told) = std::sync::mpsc::channel();
        returns.push(back);
        stands_in_through_a_restart(file, name, &wakes, told, plays(name))
    };
    let garrow = seat(&garrow, "Garrow");
    let maren = seat(&maren, "Maren");
    let gm = seat(&gm, "GM");
    // In beat 1 Garrow and Maren each ask the GM a question and are answered, and have
    // their say. Ilse holds hers, and every seat falls quiet: the GM waits only once no
    // question waits for it.
    owner.sees("Needs your response: Your say in beat 1");
    until_sessions_wait(&mut owner, 3);
    // The owner restarts the table: each seat's wait is answered that the table has closed,
    // and each waits again once the table runs again.
    owner.types("/quit");
    owner.sees(support::QUIT_AGAIN);
    owner.types("/quit");
    assert!(owner.table.wait().unwrap().success());
    let mut owner = Owner::launch(data.path(), &args("--free-play --seat ilse"));
    owner.sees("handed over here.\n> ");
    let started = std::time::Instant::now();
    while wakes
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, woke)| woke.contains(CLOSED))
        .count()
        < 3
    {
        assert!(
            started.elapsed() < PATIENCE,
            "Not every seat was told the table closed"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let closed = wakes.lock().unwrap().len();
    for back in &returns {
        back.send(()).unwrap();
    }
    until_sessions_wait(&mut owner, 3);
    std::thread::sleep(std::time::Duration::from_millis(500));
    until_sessions_wait(&mut owner, 3);
    let waited_again = wakes.lock().unwrap().len();
    // Ilse's say is the last of beat 1: the GM resolves, and opens beat 2.
    owner.types("/attempt Look for another way up.");
    owner.sees("Said in beat 1.");
    owner.sees("Needs your response: Your say in beat 2");
    until_sessions_wait(&mut owner, 3);
    owner.types("/stop");
    owner.sees(ENDED);
    for seat in [garrow, maren, gm] {
        seat.join().expect("Each seat played to the end");
    }
    owner.leaves();

    let woke: Vec<(&str, Vec<String>)> = ["Garrow", "Maren", "GM"]
        .into_iter()
        .map(|name| (name, woke_for(&wakes, name)))
        .collect();
    assert_eq!(
        waited_again, closed,
        "A seat that waited again after the restart was woken with nothing new: {woke:?}"
    );
    for (name, woke) in &woke {
        let at = woke.iter().position(|wake| wake == CLOSED).unwrap();
        let first = &woke[at + 1];
        let expected = if *name == "GM" {
            first.starts_with("Resolve ")
        } else {
            first == "Your say in beat 2"
        };
        assert!(
            expected,
            "{name}'s first wake after the restart was not its own work: {woke:?}"
        );
    }
}

#[test]
fn the_gm_answers_every_waiting_question_before_asking_about_an_attempt() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let mule = "Is the mule calm enough to pull?";

    opens(&mut gm, 1, MILL);
    acts(&mut maren, "ask_gm", json!({"beat": 1, "words": mule}));
    acts(
        &mut garrow,
        "say",
        json!({"beat": 1, "attempt": "Force the loft door."}),
    );
    acts(&mut maren, "say", json!({"beat": 1, "pass": true}));
    owner.types("/pass");
    owner.sees("Said in beat 1.");
    let clarify = json!({"beat": 1, "pc": "Garrow Teague", "words": "Break it, or ease it?"});
    let garrow_before = acts(&mut garrow, "get_context", json!({}));
    let gm_before = acts(&mut gm, "get_context", json!({}));
    let early = refused(&mut gm, "ask_about_attempt", clarify.clone());
    let garrow_after = acts(&mut garrow, "get_context", json!({}));
    let gm_after = acts(&mut gm, "get_context", json!({}));
    let answered = acts(
        &mut gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": "Calm, and hungry."}),
    );
    let asked = acts(&mut gm, "ask_about_attempt", clarify);
    acts(
        &mut garrow,
        "answer_gm",
        json!({"beat": 1, "words": "Ease it, quietly."}),
    );
    let resolved = follows(&mut gm, 1, "Garrow Teague", "It gives.");
    owner.leaves();

    assert!(
        gm_before.contains(&format!(
            "Needs your response: Answer question 1 from Maren Esk: {mule}"
        )),
        "{gm_before}"
    );
    assert_eq!(
        early,
        "Question 1 from Maren Esk waits for your answer. Answer every question before you ask \
         about an attempt."
    );
    // The refused clarification asked Garrow nothing, and left the GM's work as it was.
    assert_eq!(garrow_after, garrow_before);
    assert_eq!(gm_after, gm_before);
    assert!(
        answered.ends_with(
            "Only Maren Esk and you see the answer. Resolve Garrow Teague's attempt next."
        ),
        "{answered}"
    );
    assert!(
        asked.starts_with("You asked Garrow Teague about the attempt."),
        "{asked}"
    );
    assert!(
        resolved.contains("Garrow Teague's attempt is resolved"),
        "{resolved}"
    );
}

/// The part of the owner's diagnostics `report` for the seat `seat`, up to the next seat.
fn seat_calls<'a>(report: &'a str, seat: &str) -> &'a str {
    let heading = format!("seat {seat}:");
    let start = report
        .find(&heading)
        .unwrap_or_else(|| panic!("No {heading} in:\n{report}"));
    report[start..].split("\n\n").next().unwrap()
}

#[test]
fn a_pc_that_asks_while_it_owes_its_say_waits_for_its_answer_and_is_woken_once_by_it() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let mule = "Is the mule calm enough to pull?";
    let teodric = "Is Teodric among the men in grey?";

    // Beat 1: Maren asks the GM and so does Garrow. Garrow, who
    // still owes his say, waits for his answer, and the owner sees what he waits for.
    opens(&mut gm, 1, MILL);
    acts(&mut maren, "ask_gm", json!({"beat": 1, "words": mule}));
    acts(&mut garrow, "get_context", json!({}));
    acts(&mut garrow, "ask_gm", json!({"beat": 1, "words": teodric}));
    let (garrow_waits, garrow_woke) = holds_a_wait(garrow);
    until_held(&mut owner, "Garrow Teague", FOR_ITS_ANSWER, &garrow_woke);
    // Maren's say, Ilse's, and the answer to Maren's question leave him waiting.
    acts(&mut maren, "say", json!({"beat": 1, "pass": true}));
    owner.types("/pass");
    owner.sees("Said in beat 1.");
    acts(
        &mut gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": "Calm, and hungry."}),
    );
    let seats_then = owner.seats();
    acts(
        &mut gm,
        "answer_question",
        json!({"question": 2, "kind": "can_tell", "words": "He is, at the loft door."}),
    );
    let (mut garrow, woke) = woken((garrow_waits, garrow_woke));
    acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));

    // Beat 2: each asks, and each waits for the answer while owing the say. The owner takes
    // Maren's seat back, which ends her wait, and then ends the scene, which ends Garrow's.
    opens(&mut gm, 2, "The rain eases.");
    acts(&mut maren, "get_context", json!({}));
    acts(
        &mut maren,
        "ask_gm",
        json!({"beat": 2, "words": "Does the mule stand still?"}),
    );
    acts(
        &mut garrow,
        "ask_gm",
        json!({"beat": 2, "words": "Is the bolt drawn?"}),
    );
    let maren_waits = holds_a_wait(maren);
    let garrow_waits = holds_a_wait(garrow);
    until_held(&mut owner, "Maren Esk", FOR_ITS_ANSWER, &maren_waits.1);
    until_held(&mut owner, "Garrow Teague", FOR_ITS_ANSWER, &garrow_waits.1);
    owner.types("/take-back maren");
    let (maren, taken) = woken(maren_waits);
    owner.types("/stop");
    owner.sees(ENDED);
    let (garrow, ended) = woken(garrow_waits);
    drop((maren, garrow, gm));
    owner.leaves();
    let report = reports(data.path(), "--waits");
    let beats = reports(data.path(), "--beats");

    assert!(
        seats_then.contains(&format!(
            "Garrow Teague: handed over, held by a session: {FOR_ITS_ANSWER}"
        )),
        "Others' says or Maren's answer woke Garrow:\n{seats_then}"
    );
    assert!(
        woke.contains(
            "The GM answers Garrow Teague. What Garrow Teague can tell: He is, at the \
             loft door."
        ),
        "{woke}"
    );
    assert!(
        woke.contains("Needs your response: Your say in beat 1"),
        "{woke}"
    );
    assert!(
        taken.contains("This session no longer controls its seat."),
        "{taken}"
    );
    assert!(ended.contains(ENDED), "{ended}");
    // Neither seat polled: each wait was held, and Garrow's first was woken by his answer.
    for seat in ["garrow", "maren"] {
        let calls = seat_calls(&report, seat);
        assert!(
            !calls.contains("wait_for_event, answered at once"),
            "{calls}"
        );
    }
    let garrow_calls = seat_calls(&report, "garrow");
    assert_eq!(
        garrow_calls.matches("wait_for_event held ").count(),
        2,
        "{garrow_calls}"
    );
    assert_eq!(
        garrow_calls
            .matches("woken by gm's session (answer_question)")
            .count(),
        1,
        "{garrow_calls}"
    );
    // The owner's report names each such wait, apart from the waits answered at once:
    // Garrow's in beat 1, and Maren's and Garrow's in beat 2.
    let held = "Waits for the answer to its own question while its say was owed:";
    let first = part(&beats, "Beat 1, opened with narration:");
    let second = part(&beats, "Beat 2, opened with narration:");
    let sitting = part(&beats, "The sitting:");
    let first_held = line(&first, held);
    assert!(
        first_held.starts_with(&format!("{held} Garrow Teague at ")),
        "{first}"
    );
    assert_eq!(first_held.matches(" at ").count(), 1, "{first}");
    let second_held = line(&second, held);
    for pc in ["Maren Esk", "Garrow Teague"] {
        assert!(second_held.contains(&format!("{pc} at ")), "{second}");
    }
    assert_eq!(second_held.matches(" at ").count(), 2, "{second}");
    for beat in [&first, &second] {
        assert_eq!(
            line(beat, "Waits while the seat owed a response:"),
            "Waits while the seat owed a response: none.",
            "{beat}"
        );
    }
    assert_eq!(line(&sitting, held), format!("{held} 3."), "{sitting}");
    assert_eq!(
        line(&sitting, "Waits while the seat owed a response:"),
        "Waits while the seat owed a response: 0.",
        "{sitting}"
    );
}

/// What the stand-in seat `name` does with what it reads of its seat, `seen`, when each PC
/// asks before its say and waits for the answer: the GM takes a moment over each question
/// it is asked, so that its asker is waiting when the answer comes, then answers it; it
/// opens each beat with narration and resolves each attempt. In each beat Garrow and
/// Maren each ask the GM; each waits for the answer, and then
/// Garrow attempts something and Maren passes. Whether it did anything.
fn asks_and_waits(name: &'static str) -> impl FnMut(&mut Agent, &str) -> bool + Send + 'static {
    move |agent, seen| {
        match work(seen) {
            Some(work) if work.starts_with("Answer question ") => {
                std::thread::sleep(std::time::Duration::from_millis(200));
                let question = number_in(&work["Answer question ".len()..]);
                let answer = json!({"question": question, "kind": "can_tell", "words": "Nothing more than you see."});
                acts(agent, "answer_question", answer);
            }
            Some(work) if work.starts_with("Open beat ") => {
                let beat = number_in(&work["Open beat ".len()..]);
                opens(
                    agent,
                    beat,
                    &format!("Beat {beat}: the rain does not let up."),
                );
            }
            Some(work) if work.starts_with("Resolve ") => {
                let pc = &work["Resolve ".len()..work.find("'s attempt in beat ").unwrap()];
                let beat = number_in(after(work, "'s attempt in beat "));
                follows(agent, beat, pc, &format!("{pc}'s attempt goes as hoped."));
            }
            Some(work) if work.starts_with("Your say in beat ") => {
                let beat = number_in(&work["Your say in beat ".len()..]);
                if seen.contains(": 0 of 3.") {
                    let question = json!({"beat": beat, "words": "Is anyone watching the yard?"});
                    acts(agent, "ask_gm", question);
                } else if seen.contains("Your question ") {
                    // Its question waits for the GM's answer: it waits for the answer.
                    return false;
                } else if name == "Garrow" {
                    let say = json!({"beat": beat, "attempt": "Try the barred door again."});
                    acts(agent, "say", say);
                } else {
                    acts(agent, "say", json!({"beat": beat, "pass": true}));
                }
            }
            _ => return false,
        }
        true
    }
}

#[test]
fn stand_ins_that_ask_before_their_say_and_wait_for_the_answer_are_woken_once_by_it_and_fall_quiet()
{
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &args(SEATED));
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    let wakes = Wakes::default();
    let garrow = stands_in(&garrow, "Garrow", &wakes, asks_and_waits("Garrow"));
    let maren = stands_in(&maren, "Maren", &wakes, asks_and_waits("Maren"));
    until_sessions_wait(&mut owner, 2);
    let gm = stands_in(&gm, "GM", &wakes, asks_and_waits("GM"));
    for beat in 1..=3 {
        owner.sees(&format!("Needs your response: Your say in beat {beat}"));
        owner.types("/attempt Look for another way up.");
        owner.sees(&format!("Said in beat {beat}."));
    }
    // Ilse holds her say in beat 4: the others ask, wait for their answers and have their
    // say, and every seat falls quiet.
    owner.sees("Needs your response: Your say in beat 4");
    until_sessions_wait(&mut owner, 3);
    let holding = wakes.lock().unwrap().len();
    std::thread::sleep(std::time::Duration::from_millis(500));
    until_sessions_wait(&mut owner, 3);
    let held = wakes.lock().unwrap().len();
    owner.types("/stop");
    owner.sees(ENDED);
    for seat in [garrow, maren, gm] {
        seat.join().expect("Each seat played to the end");
    }
    owner.leaves();

    assert_eq!(held, holding, "Nothing woke a seat while Ilse held her say");
    for pc in ["Garrow", "Maren"] {
        // Each wake, named by what woke it: the answer to the seat's own question, which
        // comes while its say is still owed, or other work of its own.
        let woke = woke_for(&wakes, pc);
        let work: Vec<&String> = woke.iter().filter(|wake| *wake != ITS_ANSWER).collect();
        assert_eq!(
            work,
            [
                "Your say in beat 1",
                "Your say in beat 2",
                "Your say in beat 3",
                "Your say in beat 4",
                ENDED,
            ],
            "{pc} was woken by a beat opening, the answer to its own question and the end \
             alone, never at once while its question waited: {woke:?}"
        );
        assert!(
            woke.iter().any(|wake| wake == ITS_ANSWER),
            "{pc} waited for its answer and was woken by it: {woke:?}"
        );
        assert!(
            !woke.windows(2).any(|pair| pair == [ITS_ANSWER, ITS_ANSWER]),
            "{pc} was woken once by each answer: {woke:?}"
        );
    }
    let gm_woke = woke_for(&wakes, "GM");
    assert_eq!(
        gm_woke.last().map(String::as_str),
        Some(ENDED),
        "{gm_woke:?}"
    );
    for work in &gm_woke[..gm_woke.len() - 1] {
        assert!(
            work.starts_with("Answer question ") || work.starts_with("Resolve "),
            "The GM was woken by a question or a beat's last say alone: {gm_woke:?}"
        );
    }
}

/// How far the owner lets a beat go on for the stand-ins that [`asks_late`] plays.
#[derive(Default)]
struct Going {
    /// How many says the stand-ins have had.
    said: AtomicU64,
    /// The last beat whose late question Maren may ask: its last say is in.
    late: AtomicU64,
}

/// Wait until `count` holds.
fn until(what: &str, holds: impl Fn() -> bool) {
    let started = Instant::now();
    while !holds() {
        assert!(started.elapsed() < PATIENCE, "Never {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// What the stand-in seat `name` does with what it reads of its seat, `seen`, when the PCs
/// ask after the beat's last say. In each beat before the last, `held`, the GM asks about
/// Garrow's attempt, and in the one before `held` about Ilse's too. Garrow asks a question
/// of his own before he answers, and waits for its answer first. Maren passes, and asks once
/// `going` says that the beat's last say is in; the GM opens no beat before she has. In
/// `held`, which stays open, she asks at once. Whether it did anything.
fn asks_late(
    name: &'static str,
    going: Arc<Going>,
    held: u64,
) -> impl FnMut(&mut Agent, &str) -> bool + Send + 'static {
    move |agent, seen| {
        match work(seen) {
            Some(work) if work.starts_with("Answer question ") => {
                // Its asker is waiting when the answer comes.
                std::thread::sleep(Duration::from_millis(200));
                let question = number_in(&work["Answer question ".len()..]);
                let answer = json!({"question": question, "kind": "can_tell", "words": "Nothing more than you see."});
                acts(agent, "answer_question", answer);
            }
            Some(work) if work.starts_with("Open beat ") => {
                let beat = number_in(&work["Open beat ".len()..]);
                if beat > 1 && !seen.contains(&format!("After the says of beat {}?", beat - 1)) {
                    std::thread::sleep(Duration::from_millis(200));
                } else {
                    let words = narration("The rain does not let up.");
                    acts_unless_asked(agent, "open_beat", opening(beat, &[words]));
                }
            }
            Some(work) if work.starts_with("Resolve ") => {
                let pc = &work["Resolve ".len()..work.find("'s attempt in beat ").unwrap()];
                let beat = number_in(after(work, "'s attempt in beat "));
                let asks = format!("What is {pc} after in beat {beat}?");
                if (pc == "Garrow Teague" || beat + 1 == held) && !seen.contains(&asks) {
                    let asks = json!({"beat": beat, "pc": pc, "words": asks});
                    acts_unless_asked(agent, "ask_about_attempt", asks);
                } else {
                    let words = narration("It goes as hoped.");
                    acts_unless_asked(agent, "narrate_outcome", outcome(beat, pc, &[words]));
                }
            }
            Some(work) if work.starts_with("Your say in beat ") => {
                let beat = number_in(&work["Your say in beat ".len()..]);
                let say = match name {
                    "Garrow" => json!({"beat": beat, "attempt": "Try the barred door again."}),
                    _ => json!({"beat": beat, "pass": true}),
                };
                acts(agent, "say", say);
                going.said.fetch_add(1, Ordering::SeqCst);
                if name == "Maren" {
                    if beat < held {
                        let late = || going.late.load(Ordering::SeqCst) >= beat;
                        until("the beat's last say", late);
                    }
                    let words = format!("After the says of beat {beat}?");
                    acts(agent, "ask_gm", json!({"beat": beat, "words": words}));
                }
            }
            Some(work) if work.starts_with("Answer the GM about your attempt in beat ") => {
                let beat = number_in(after(work, "your attempt in beat "));
                let words = format!("Does beat {beat}'s door give?");
                if !seen.contains(&words) {
                    acts(agent, "ask_gm", json!({"beat": beat, "words": words}));
                } else if seen.contains("Your question ") {
                    // His question waits for the GM's answer: he waits for the answer.
                    return false;
                } else {
                    let answer = json!({"beat": beat, "words": "To get in."});
                    acts(agent, "answer_gm", answer);
                }
            }
            _ => return false,
        }
        true
    }
}

#[test]
fn the_console_asks_the_gm_until_the_next_beat_opens() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &args(SEATED));
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    let (mut gm, mut garrow, mut maren) = (
        Agent::launch(&gm),
        Agent::launch(&garrow),
        Agent::launch(&maren),
    );
    opens(&mut gm, 1, MILL);
    owner.sees("Needs your response: Your say in beat 1");
    owner.types("/help");
    let help = owner.sees("three in each beat");
    assert!(
        help.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .contains("until the next beat opens, `/ask QUESTION` asks the GM"),
        "{help}"
    );
    for agent in [&mut garrow, &mut maren] {
        acts(agent, "say", json!({"beat": 1, "pass": true}));
    }
    owner.types("/pass");
    let waits = owner.sees("You have had your say in beat 1. The table waits for the others.");
    let waits = waits + &owner.sees("in beat 1: 0 of 3.");
    assert!(waits.contains("Questions you have asked the GM in beat 1: 0 of 3."));
    owner.types("/ask Who is up there?");
    owner.sees("You have asked 1 of your 3 questions in beat 1.");
    acts(
        &mut gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": "Nobody you know."}),
    );
    owner.sees("Nobody you know.");
    opens(&mut gm, 2, "The rain stops.");
    owner.sees("in beat 2: 0 of 3.");
    owner.leaves();
}

#[test]
fn stand_ins_that_ask_after_the_last_say_are_woken_once_by_each_answer_and_fall_quiet_while_the_owner_thinks()
 {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &args(SEATED));
    let garrow = owner.seat_file("Garrow Teague");
    let gm = owner.seat_file("The GM");
    let maren = owner.seat_file("Maren Esk");
    let wakes = Wakes::default();
    let going = Arc::new(Going::default());
    let plays = |name| asks_late(name, going.clone(), 4);
    let garrow = stands_in(&garrow, "Garrow", &wakes, plays("Garrow"));
    let maren = stands_in(&maren, "Maren", &wakes, plays("Maren"));
    until_sessions_wait(&mut owner, 2);
    let gm = stands_in(&gm, "GM", &wakes, plays("GM"));
    // Every seat waits, and nothing wakes one while the owner thinks.
    let quiet = |owner: &mut Owner, thinks: &str| {
        until_sessions_wait(owner, 3);
        let before = wakes.lock().unwrap().len();
        std::thread::sleep(Duration::from_millis(500));
        until_sessions_wait(owner, 3);
        assert_eq!(wakes.lock().unwrap().len(), before, "Woken {thinks}");
    };
    for beat in 1..=3 {
        owner.sees(&format!("Needs your response: Your say in beat {beat}"));
        // Ilse's say is the beat's last.
        until("both says", || {
            going.said.load(Ordering::SeqCst) == 2 * beat
        });
        owner.types("/attempt Look for another way up.");
        owner.sees(&format!("Said in beat {beat}."));
        if beat == 3 {
            // The GM asks about Ilse's attempt, and waits for her, as Garrow waits for the
            // next beat. Only then does Maren ask.
            owner.sees("Needs your response: Answer the GM about your attempt in beat 3");
            until_sessions_wait(&mut owner, 2);
        }
        going.late.store(beat, Ordering::SeqCst);
    }
    // The owner thinks over the GM's clarification: Maren's question was asked and answered
    // meanwhile. So is one of the owner's own, and they answer the GM after it.
    let asked = "Maren Esk asks the GM: After the says of beat 3?";
    let gm_woken = |words: &str| {
        let wakes = wakes.lock().unwrap();
        wakes
            .iter()
            .any(|(who, woke)| *who == "GM" && woke.contains(words))
    };
    until("Maren's late question woke the GM", || gm_woken(asked));
    quiet(&mut owner, "while the owner owes the GM an answer");
    owner.types("/ask Is the hatch barred?");
    owner.sees("The GM answers Ilse Varrow. What Ilse Varrow can tell: Nothing more");
    assert!(gm_woken("Ilse Varrow asks the GM: Is the hatch barred?"));
    quiet(&mut owner, "after the owner's own question");
    owner.types("/answer To get out of the rain.");
    // Ilse holds her say in beat 4, and every seat falls quiet.
    owner.sees("Needs your response: Your say in beat 4");
    until("both says", || going.said.load(Ordering::SeqCst) == 8);
    until("Maren's question in beat 4 woke the GM", || {
        gm_woken("After the says of beat 4?")
    });
    quiet(&mut owner, "while Ilse held her say");
    owner.types("/stop");
    owner.sees(ENDED);
    for seat in [garrow, maren, gm] {
        seat.join().expect("Each seat played to the end");
    }
    owner.leaves();

    // Each PC was woken once by each thing that was its own, and by nothing else: one that is
    // already there when a seat reads its context wakes no wait.
    for (pc, own) in [
        (
            "Garrow",
            vec![
                "Your say in beat ",
                "Answer the GM about your attempt in beat ",
            ],
        ),
        ("Maren", vec!["Your say in beat "]),
    ] {
        let woke = woke_for(&wakes, pc);
        assert_eq!(woke.last().map(String::as_str), Some(ENDED), "{woke:?}");
        let (answers, work): (Vec<&String>, Vec<&String>) = woke[..woke.len() - 1]
            .iter()
            .partition(|wake| *wake == ITS_ANSWER);
        assert!(
            (1..=4).contains(&answers.len()),
            "{pc} asked at most once in each beat: {woke:?}"
        );
        for (index, wake) in work.iter().enumerate() {
            assert!(own.iter().any(|own| wake.starts_with(own)), "{woke:?}");
            assert!(!work[..index].contains(wake), "{pc} woke twice: {woke:?}");
        }
    }
}
