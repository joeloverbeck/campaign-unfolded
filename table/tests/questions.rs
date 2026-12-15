//! Questions to the GM in free play, at the running table as the owner and the seats'
//! tools reach it: the `campaign-table` process on the public scene of free play, with the
//! owner typing at its console as Ilse, and the real `campaign-seat` bridge driven by
//! scripted MCP clients for the GM, Garrow and Maren. While a beat is open a PC may ask
//! the GM a question out of character, for everyone present or for the GM alone, three in
//! a beat; the GM answers each before it resolves an attempt or opens a beat
//! (docs/foundation/time-and-recovery.md, PACE-14 and PACE-15).

mod support;

use serde_json::{Value, json};
use support::play::{Agent, Owner};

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

const SEATED: &str = "--free-play --seat ilse --hand-over gm --hand-over garrow --hand-over maren";

/// The public scene of free play with the owner as Ilse, and the GM, Garrow and Maren
/// handed to stand-ins driven by scripted clients: the owner, the GM, Garrow and Maren.
fn seated(data: &std::path::Path) -> (Owner, Agent, Agent, Agent) {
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

const MILL: &str = "Rain drums on the yard of Sallow Mill.";

/// The GM opens beat `beat` with `narration`.
fn opens(gm: &mut Agent, beat: u64, narration: &str) -> String {
    acts(
        gm,
        "open_beat",
        json!({"beat": beat, "parts": [{"words": narration}]}),
    )
}

#[test]
fn everyone_present_sees_a_question_for_everyone_and_the_gms_answer_with_its_kind() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let question = "How deep is the millrace by the cart?";
    let answer = "Waist deep and fast; the cart's near wheel hangs over it.";

    opens(&mut gm, 1, MILL);
    owner.sees("Needs your response: Your say in beat 1");
    let asked = acts(&mut garrow, "ask_gm", json!({"beat": 1, "words": question}));
    let gm_work = acts(&mut gm, "get_context", json!({}));
    let answered = acts(
        &mut gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": answer}),
    );
    let ilse_saw = owner.sees(answer);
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
    for (whose, seen) in [
        ("Ilse", ilse_saw.as_str()),
        ("Garrow", garrow_after.as_str()),
        ("Maren", maren_after.as_str()),
    ] {
        assert!(seen.contains(&asks), "{whose}:\n{seen}");
        assert!(seen.contains(&tells), "{whose}:\n{seen}");
    }
}

/// `agent` waits for the table on a thread of its own: the agent back, and what its wait
/// answered.
fn waits(mut agent: Agent) -> std::thread::JoinHandle<(Agent, String)> {
    std::thread::spawn(move || {
        let answer = acts(&mut agent, "wait_for_event", json!({}));
        (agent, answer)
    })
}

/// Ilse's question for the GM alone, and the GM's answer to it.
const ALONE: &str = "Is the loft door barred from inside?";
const ALONE_ANSWER: &str = "Barred, and the bar is new oak.";
/// Maren's words, which resemble Ilse's question without being it.
const LIKE_ALONE: &str = "Is the loft door barred, do you think?";

/// Whether `text` holds `quoted`, word for word and in any case, with neither end inside
/// a longer word: what a leak of `quoted` would look like.
fn holds(text: &str, quoted: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let (text, quoted) = (words(text), words(quoted));
    !quoted.is_empty() && text.windows(quoted.len()).any(|window| window == quoted)
}

/// What Garrow's and Maren's seats received through one beat in which Ilse asks the GM
/// alone, or does not, in order, with the GM's view and the owner's console for the table
/// with the question.
struct Others {
    /// Every answer Garrow's and Maren's seats got, labelled.
    seen: Vec<(&'static str, String)>,
    gm: String,
    console: String,
}

/// Play one beat at a table of its own, in which Ilse asks the GM `ALONE` for it alone at
/// the console and the GM answers, when `asks`: what the other seats received.
fn one_beat(asks: bool) -> Others {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let mut seen = Vec::new();

    acts(
        &mut gm,
        "open_beat",
        json!({"beat": 1, "parts": [{"words": MILL}, {"words": "A lamp burns behind the loft door."}]}),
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
        owner.types(&format!("/ask-alone {ALONE}"));
        console += &owner.sees("Asked the GM alone.");
        gm_saw = acts(&mut gm, "get_context", json!({}));
        acts(
            &mut gm,
            "answer_question",
            json!({"question": 1, "kind": "can_tell", "words": ALONE_ANSWER}),
        );
        console += &owner.sees(ALONE_ANSWER);
    }
    seen.push((
        "Maren's say",
        acts(
            &mut maren,
            "say",
            json!({"beat": 1, "words": LIKE_ALONE, "attempt": "Steady the wheel for Ilse."}),
        ),
    ));
    seen.push((
        "Maren's second say",
        refused(&mut maren, "say", json!({"beat": 1, "pass": true})),
    ));
    seen.push((
        "Maren's question to the GM alone",
        acts(
            &mut maren,
            "ask_gm",
            json!({"beat": 1, "words": "Does the wheel turn freely?", "alone": true}),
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
        acts(
            &mut gm,
            "narrate_outcome",
            json!({"beat": 1, "pc": pc, "parts": [{"words": format!("{pc}'s attempt goes as hoped.")}]}),
        );
    }
    acts(
        &mut gm,
        "open_beat",
        json!({"beat": 2, "parts": [{"words": "The shutter bangs."}]}),
    );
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
fn a_question_for_the_gm_alone_leaves_every_other_seat_exactly_as_it_would_be_without_it() {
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
        assert!(holds(text, ALONE), "{whose}:\n{text}");
        assert!(holds(text, ALONE_ANSWER), "{whose}:\n{text}");
    }
    assert!(
        with.console
            .contains(&format!("Ilse Varrow asks the GM alone: {ALONE}")),
        "{}",
        with.console
    );
    assert!(
        with.console.contains(&format!(
            "The GM answers Ilse Varrow alone. What Ilse Varrow can tell: {ALONE_ANSWER}"
        )),
        "{}",
        with.console
    );
    for (what, seen) in &with.seen {
        assert!(!holds(seen, ALONE), "{what}:\n{seen}");
        assert!(!holds(seen, ALONE_ANSWER), "{what}:\n{seen}");
    }
    // The search finds the question in a line that quotes it, and stays quiet on innocent
    // text that resembles it: Maren's own words, which every seat heard, a fragment, the
    // words run into longer ones, and the table's own words for a question.
    assert!(holds(
        &format!("Ilse Varrow asks the GM alone: {ALONE}"),
        ALONE
    ));
    assert!(with.seen.iter().any(|(_, seen)| seen.contains(LIKE_ALONE)));
    for innocent in [
        LIKE_ALONE,
        "the loft door",
        "This the loft door barred from insides?",
        "Is the loft door barred from in side?",
        "Questions you have asked the GM in beat 1: 0 of 3.",
        "asks the GM alone: The GM answers Ilse Varrow alone.",
    ] {
        assert!(!holds(innocent, ALONE), "{innocent}");
    }
}

/// Tables of free play in this process, whose seats' views the test reads whole, as the
/// table sends them, numbers and all: the bridge shows a session only its words.
mod whole_views {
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

    /// Two beats at a table where Ilse asks the GM alone in the first, when `asks`: Garrow's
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
                json!({"op": "open_beat", "identity": gm, "key": format!("open-{beat}"),
                    "beat": beat, "parts": [{"words": "Rain."}]}),
            );
            look(&mut table);
            if asks && beat == 1 {
                table
                    .ask_gm(ILSE, "ask-1", 1, "Is the loft door barred?", true)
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
    fn a_question_for_the_gm_alone_moves_no_number_another_pcs_view_holds() {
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
fn a_question_is_asked_while_its_beat_is_open_leaves_the_say_unused_and_holds_the_gm_until_answered()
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
    let after_last_say = refuse(
        &mut garrow,
        "ask_gm",
        json!({"beat": 1, "words": "Is the wheel slick?"}),
    );
    let resolving = refuse(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Maren Esk", "parts": [{"words": "The cart shifts."}]}),
    );
    let opening_unresolved = refuse(
        &mut gm,
        "open_beat",
        json!({"beat": 2, "parts": [{"words": "Dawn."}]}),
    );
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
    for pc in ["Maren Esk", "Ilse Varrow"] {
        acts(
            &mut gm,
            "narrate_outcome",
            json!({"beat": 1, "pc": pc, "parts": [{"words": "It goes as hoped."}]}),
        );
    }
    opens(&mut gm, 2, "The shutter bangs.");
    // In beat 2 everyone passes while Maren's question to the GM alone waits.
    acts(
        &mut maren,
        "ask_gm",
        json!({"beat": 2, "words": "Do I hear voices in the loft?", "alone": true}),
    );
    acts(&mut maren, "say", json!({"beat": 2, "pass": true}));
    acts(&mut garrow, "say", json!({"beat": 2, "pass": true}));
    owner.types("/pass");
    owner.sees("Said in beat 2.");
    let gm_holds = acts(&mut gm, "get_context", json!({}));
    let opening = refuse(&mut gm, "open_beat", json!({"beat": 3, "parts": []}));
    let alone_answered = acts(
        &mut gm,
        "answer_question",
        json!({"question": 2, "kind": "can_tell", "words": "Two men, arguing about money."}),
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
        after_last_say.contains(
            "Beat 1 has had its last say, and a question is asked only while its beat is \
             open. Beat 1 is being resolved: ask once beat 2 opens."
        ),
        "{after_last_say}"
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
        answered.contains("Answered question 1, from Garrow Teague. Everyone present sees the answer. Resolve Maren Esk's attempt next."),
        "{answered}"
    );
    assert!(again.contains("Question 1 is answered already."), "{again}");
    assert!(
        gm_holds.contains(
            "Needs your response: Answer question 2 from Maren Esk, for you alone: Do I hear \
             voices in the loft?"
        ),
        "{gm_holds}"
    );
    assert!(
        opening.contains(
            "Question 2 from Maren Esk waits for your answer. Answer every question before you \
             open the next beat."
        ),
        "{opening}"
    );
    assert!(
        alone_answered.contains("Only Maren Esk and you see the answer. Open beat 3 next."),
        "{alone_answered}"
    );
    assert!(opened.contains("Beat 3 is open."), "{opened}");
    assert!(
        maren_after.contains(
            "The GM answers Maren Esk alone. What Maren Esk can tell: Two men, arguing about \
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
        ("Does the wheel creak when it turns?", false),
        ("Could I force the barred door?", false),
        ("Do I know the men's names?", true),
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
    for (words, alone) in questions {
        asked.push(acts(
            &mut garrow,
            "ask_gm",
            json!({"beat": 1, "words": words, "alone": alone}),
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
    acts(&mut gm, "open_beat", json!({"beat": 2, "parts": []}));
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
            "The GM answers Garrow Teague alone. It cannot be done: Not from here: you have \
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

/// `agent` waits for the table on a thread of its own, as [`waits`] does, and the receiver
/// of its answer, which a test can look at without waiting for it.
fn holds_a_wait(
    agent: Agent,
) -> (
    std::thread::JoinHandle<(Agent, String)>,
    std::sync::mpsc::Receiver<()>,
) {
    let (done, answered) = std::sync::mpsc::channel();
    let waiting = std::thread::spawn(move || {
        let woken = waits(agent).join().unwrap();
        let _ = done.send(());
        woken
    });
    (waiting, answered)
}

/// The agent whose wait [`holds_a_wait`] holds, and what answered it, which must come within
/// the owner's patience.
fn woken(
    (waiting, answered): (
        std::thread::JoinHandle<(Agent, String)>,
        std::sync::mpsc::Receiver<()>,
    ),
) -> (Agent, String) {
    answered
        .recv_timeout(support::play::PATIENCE)
        .expect("The wait was never answered");
    waiting.join().unwrap()
}

/// Wait until the owner's diagnostics show `seat`'s session waiting for the table.
fn until_waiting(owner: &mut Owner, pc: &str) {
    owner.until_seats(&format!(
        "{pc}: handed over, held by a session: waiting for the table"
    ));
}

#[test]
fn a_question_wakes_the_gm_and_its_answer_wakes_the_pc_who_asked_and_no_other_seat() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let mule = "Is the mule calm enough to pull?";
    let teodric = "Is Teodric among the men in grey?";

    opens(&mut gm, 1, MILL);
    let gm_waits = holds_a_wait(gm);
    until_waiting(&mut owner, "The GM");
    acts(&mut maren, "say", json!({"beat": 1, "pass": true}));
    acts(&mut maren, "ask_gm", json!({"beat": 1, "words": mule}));
    let maren_waits = holds_a_wait(maren);
    let (mut gm, gm_woken) = woken(gm_waits);
    acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    acts(
        &mut garrow,
        "ask_gm",
        json!({"beat": 1, "words": teodric, "alone": true}),
    );
    let garrow_waits = holds_a_wait(garrow);
    until_waiting(&mut owner, "Garrow Teague");
    acts(
        &mut gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": "Calm, and hungry."}),
    );
    let (maren, maren_woken) = woken(maren_waits);
    // Maren's answer, which Garrow saw too, did not wake him.
    let garrow_slept = garrow_waits.1.try_recv().is_err();
    until_waiting(&mut owner, "Garrow Teague");
    acts(
        &mut gm,
        "answer_question",
        json!({"question": 2, "kind": "can_tell", "words": "He is, at the loft door."}),
    );
    let (_garrow, garrow_woken) = woken(garrow_waits);
    // Ilse asks the GM alone at the console while Maren and the GM wait.
    let maren_waits = holds_a_wait(maren);
    let gm_waits = holds_a_wait(gm);
    until_waiting(&mut owner, "Maren Esk");
    until_waiting(&mut owner, "The GM");
    owner.types("/ask-alone Can I reach the loft door from the wheel's top paddle?");
    owner.sees("Asked the GM alone.");
    let (mut gm, gm_woken_again) = woken(gm_waits);
    acts(
        &mut gm,
        "answer_question",
        json!({"question": 3, "kind": "would_have_to_try", "words": "With a long reach."}),
    );
    owner.sees("With a long reach.");
    let maren_slept = maren_waits.1.try_recv().is_err();
    until_waiting(&mut owner, "Maren Esk");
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
            "The GM answers Garrow Teague alone. What Garrow Teague can tell: He is, at the \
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

/// What the table tells each seat when the scene ends.
const ENDED: &str = "The scene has ended.";

/// Every wait a stand-in seat made and what answered it: the seat's name, and the answer.
type Wakes = std::sync::Arc<std::sync::Mutex<Vec<(&'static str, String)>>>;

/// The rest of the line in `text` after `label`, which `text` must hold.
fn after<'a>(text: &'a str, label: &str) -> &'a str {
    let at = text
        .find(label)
        .unwrap_or_else(|| panic!("No {label:?} in:\n{text}"));
    text[at + label.len()..].lines().next().unwrap_or("")
}

/// The number that starts `text`.
fn number_in(text: &str) -> u64 {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    digits
        .parse()
        .unwrap_or_else(|_| panic!("No number in {text:?}"))
}

/// A stand-in seat that answers every wake: it reads its seat, does the work that needs
/// its response, and waits when nothing does, until the scene ends. The GM answers each
/// question it is asked, opens each beat with narration and resolves each attempt. In each
/// beat Garrow asks the GM alone, then attempts something; Maren passes, then asks before
/// everyone present while the beat is open. Every wait and its answer goes in `wakes`.
fn stand_in(mut agent: Agent, name: &'static str, full: &str, wakes: &Wakes) {
    for _ in 0..80 {
        let seen = acts(&mut agent, "get_context", json!({}));
        if seen.contains(ENDED) {
            return;
        }
        let asking = seen.contains(": 0 of 3.");
        if seen.contains("Needs your response: Answer question ") {
            let question = number_in(after(&seen, "Needs your response: Answer question "));
            let answer = json!({"question": question, "kind": "can_tell", "words": "Nothing more than you see."});
            acts(&mut agent, "answer_question", answer);
        } else if seen.contains("Needs your response: Open beat ") {
            let beat = number_in(after(&seen, "Needs your response: Open beat "));
            let parts = json!([{"words": format!("Beat {beat}: the rain does not let up.")}]);
            acts(
                &mut agent,
                "open_beat",
                json!({"beat": beat, "parts": parts}),
            );
        } else if seen.contains("Needs your response: Resolve ") {
            let work = after(&seen, "Needs your response: Resolve ");
            let pc = &work[..work.find("'s attempt in beat ").unwrap()];
            let beat = number_in(after(work, "'s attempt in beat "));
            let parts = json!([{"words": format!("{pc}'s attempt goes as hoped.")}]);
            let resolved = json!({"beat": beat, "pc": pc, "parts": parts});
            acts(&mut agent, "narrate_outcome", resolved);
        } else if seen.contains("Needs your response: Your say in beat ") {
            let beat = number_in(after(&seen, "Needs your response: Your say in beat "));
            if name == "Garrow" && asking {
                let question =
                    json!({"beat": beat, "words": "Is anyone watching the yard?", "alone": true});
                acts(&mut agent, "ask_gm", question);
            } else if name == "Garrow" {
                let say = json!({"beat": beat, "attempt": "Try the barred door again."});
                acts(&mut agent, "say", say);
            } else {
                acts(&mut agent, "say", json!({"beat": beat, "pass": true}));
            }
        } else if name == "Maren" && asking && seen.contains("is open: each PC present") {
            let beat = number_in(after(&seen, "Questions you have asked the GM in beat "));
            let question = json!({"beat": beat, "words": "Does the mule stand still?"});
            // The beat may close before the question arrives: the table says so.
            let _ = agent.calls("ask_gm", question);
        } else {
            let woke = acts(&mut agent, "wait_for_event", json!({}));
            let woke = if woke.contains("Needs your response: ") || woke.contains(ENDED) {
                woke
            } else if woke.contains(&format!("The GM answers {full}")) {
                format!("its answer: {woke}")
            } else {
                format!("nothing of its own: {woke}")
            };
            let ended = woke.contains(ENDED);
            wakes.lock().unwrap().push((name, woke));
            if ended {
                return;
            }
        }
    }
    panic!("{name} never saw the scene end");
}

/// Start a stand-in seat on its own thread.
fn stands_in(
    seat: &std::path::Path,
    name: &'static str,
    full: &'static str,
    wakes: &Wakes,
) -> std::thread::JoinHandle<()> {
    let (seat, wakes) = (seat.to_owned(), wakes.clone());
    std::thread::spawn(move || stand_in(Agent::launch(&seat), name, full, &wakes))
}

/// Wait until `count` sessions wait for the table, as the owner's diagnostics show it.
fn until_sessions_wait(owner: &mut Owner, count: usize) {
    let started = std::time::Instant::now();
    loop {
        let seats = owner.seats();
        if seats.matches("waiting for the table").count() == count {
            return;
        }
        assert!(
            started.elapsed() < support::play::PATIENCE,
            "Never {count} sessions waiting:\n{seats}"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// What woke `name`, in order: the work each wake gave it, the answer to its question, or
/// the end of the scene.
fn woke_for(wakes: &Wakes, name: &str) -> Vec<String> {
    let wakes = wakes.lock().unwrap();
    let theirs = wakes.iter().filter(|(whose, _)| *whose == name);
    theirs
        .map(|(_, answer)| {
            if answer.contains(ENDED) {
                ENDED.to_owned()
            } else if answer.contains("Needs your response: ") {
                let work = after(answer, "Needs your response: ");
                work[..work.find(':').unwrap_or(work.len())].to_owned()
            } else if answer.starts_with("its answer: ") {
                "its answer".to_owned()
            } else {
                answer.clone()
            }
        })
        .collect()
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
    let garrow = stands_in(&garrow, "Garrow", "Garrow Teague", &wakes);
    let maren = stands_in(&maren, "Maren", "Maren Esk", &wakes);
    until_sessions_wait(&mut owner, 2);
    let gm = stands_in(&gm, "GM", "the GM", &wakes);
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
        let work: Vec<&String> = woke.iter().filter(|wake| *wake != "its answer").collect();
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
fn a_question_still_waiting_while_the_gms_clarification_waits_for_its_player_is_the_gms_work() {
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
    acts(&mut gm, "ask_about_attempt", clarify);
    // The clarification waits for Garrow, and the question still waits for the GM, who is
    // told so without waiting for Garrow.
    let (mut gm, gm_woken) = woken(holds_a_wait(gm));
    let answered = acts(
        &mut gm,
        "answer_question",
        json!({"question": 1, "kind": "can_tell", "words": "Calm, and hungry."}),
    );
    acts(
        &mut garrow,
        "answer_gm",
        json!({"beat": 1, "words": "Ease it, quietly."}),
    );
    let outcome = json!({"beat": 1, "pc": "Garrow Teague", "parts": [{"words": "It gives."}]});
    let resolved = acts(&mut gm, "narrate_outcome", outcome);
    owner.leaves();

    assert!(
        gm_woken.contains(&format!(
            "Needs your response: Answer question 1 from Maren Esk: {mule}"
        )),
        "{gm_woken}"
    );
    assert!(
        answered.ends_with(
            "Everyone present sees the answer. The table waits for Garrow Teague to answer \
             your clarification or withdraw the attempt."
        ),
        "{answered}"
    );
    assert!(
        resolved.contains("Garrow Teague's attempt is resolved"),
        "{resolved}"
    );
}
