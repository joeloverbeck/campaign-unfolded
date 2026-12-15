//! Free play at the running table, as the owner and the seats' tools reach it: the
//! `campaign-table` process on the public scene of free play, with the owner typing at its
//! console as one PC, and the real `campaign-seat` bridge driven by scripted MCP clients
//! for the GM and the other PCs. The GM opens a beat; each PC present has one say, in any
//! order; the GM resolves the attempts in the order they were declared and opens the next
//! beat (docs/foundation/time-and-recovery.md, PACE-10 to PACE-13).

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

/// `agent` waits for the table on a thread of its own: the agent back, and what its wait
/// answered.
fn waits(mut agent: Agent) -> std::thread::JoinHandle<(Agent, String)> {
    std::thread::spawn(move || {
        let answer = acts(&mut agent, "wait_for_event", json!({}));
        (agent, answer)
    })
}

/// Where `text` first stands in `within`, which must hold it.
fn at(within: &str, text: &str) -> usize {
    within
        .find(text)
        .unwrap_or_else(|| panic!("No {text:?} in:\n{within}"))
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

const MILL: &str = "Rain drums on the yard of Sallow Mill.";
const ODILE: &str = "Help me with this cart and I'll tell you what I saw at noon.";

/// The GM opens beat `beat` with narration and Odile's plea.
fn opens(gm: &mut Agent, beat: u64, narration: &str) -> String {
    acts(
        gm,
        "open_beat",
        json!({"beat": beat, "parts": [
            {"words": narration},
            {"speaker": "Odile Fenn", "words": ODILE},
        ]}),
    )
}

#[test]
fn a_whole_beat_plays_from_its_opening_through_says_in_any_order_to_the_next_opening() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());

    let before = acts(&mut gm, "get_context", json!({}));
    let opened = opens(&mut gm, 1, MILL);
    let owner_opening = owner.sees("Needs your response: Your say in beat 1");
    let gm_waits = waits(gm);
    let maren_context = acts(&mut maren, "get_context", json!({}));
    let maren_said = acts(
        &mut maren,
        "say",
        json!({"beat": 1, "words": "Let me see that axle.", "attempt": "Lever the cart's wheel out of the rut with a fence post."}),
    );
    let maren_waits = waits(maren);
    owner.types("I'll keep watch on the loft. /attempt Climb the wet mill wheel to the loft door.");
    owner.sees("Said in beat 1.");
    acts(&mut garrow, "get_context", json!({}));
    let garrow_said = acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    let (mut gm, gm_woken) = gm_waits.join().unwrap();
    let out_of_order = refused(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Ilse Varrow", "parts": [{"words": "Ilse climbs."}]}),
    );
    let first = acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Maren Esk", "parts": [{"words": "The post bites, and the wheel lifts free of the rut."}]}),
    );
    let second = acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Ilse Varrow", "parts": [{"words": "Ilse reaches the loft door, soaked to the skin."}, {"speaker": "Odile Fenn", "words": "Mind the men up there!"}]}),
    );
    let to_open = acts(&mut gm, "get_context", json!({}));
    let next = opens(&mut gm, 2, "A shutter bangs open above the wheel.");
    let owner_next = owner.sees("Needs your response: Your say in beat 2");
    let (_maren, maren_woken) = maren_waits.join().unwrap();
    owner.leaves();

    assert!(
        before.contains("Needs your response: Open beat 1."),
        "{before}"
    );
    assert!(opened.contains("Beat 1 is open."), "{opened}");
    assert!(owner_opening.contains("Beat 1 opens."), "{owner_opening}");
    assert!(owner_opening.contains(MILL), "{owner_opening}");
    assert!(
        owner_opening.contains(&format!("Odile Fenn: \"{ODILE}\"")),
        "{owner_opening}"
    );
    assert!(
        maren_context.contains("Say owed: Ilse Varrow, Garrow Teague and Maren Esk."),
        "{maren_context}"
    );
    assert!(maren_said.contains("Said in beat 1."), "{maren_said}");
    assert!(garrow_said.contains("Said in beat 1."), "{garrow_said}");
    // The GM was woken by the last say, with every say of the beat and the attempt in hand.
    for said in [
        "Maren Esk: \"Let me see that axle.\"",
        "Maren Esk attempts: Lever the cart's wheel out of the rut with a fence post.",
        "Ilse Varrow: \"I'll keep watch on the loft.\"",
        "Ilse Varrow attempts: Climb the wet mill wheel to the loft door.",
        "Garrow Teague passes.",
        "Needs your response: Resolve Maren Esk's attempt in beat 1",
    ] {
        assert!(gm_woken.contains(said), "{said:?} in:\n{gm_woken}");
    }
    assert!(
        at(&gm_woken, "Maren Esk attempts") < at(&gm_woken, "Ilse Varrow attempts"),
        "{gm_woken}"
    );
    assert!(
        out_of_order.contains("Resolve Maren Esk's attempt first"),
        "{out_of_order}"
    );
    assert!(
        first.contains("Resolve Ilse Varrow's attempt next."),
        "{first}"
    );
    assert!(second.contains("Open beat 2 next."), "{second}");
    assert!(
        to_open.contains("Needs your response: Open beat 2."),
        "{to_open}"
    );
    assert!(next.contains("Beat 2 is open."), "{next}");
    // The owner sees the beat resolved in the order its attempts were declared, then the
    // next opening, and owes a say again.
    for told in [
        "What follows Maren Esk's attempt:",
        "What follows Ilse Varrow's attempt:",
        "Odile Fenn: \"Mind the men up there!\"",
        "Beat 2 opens.",
        "Needs your response: Your say in beat 2",
    ] {
        assert!(owner_next.contains(told), "{told:?} in:\n{owner_next}");
    }
    assert!(
        at(&owner_next, "What follows Maren Esk's attempt:")
            < at(&owner_next, "What follows Ilse Varrow's attempt:"),
        "{owner_next}"
    );
    // Maren, who waited after her say, was woken by the next opening with everything that
    // happened meanwhile.
    for told in [
        "Ilse Varrow attempts: Climb the wet mill wheel to the loft door.",
        "Garrow Teague passes.",
        "What follows Ilse Varrow's attempt:",
        "Beat 2 opens.",
        "Needs your response: Your say in beat 2",
    ] {
        assert!(maren_woken.contains(told), "{told:?} in:\n{maren_woken}");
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
fn the_table_refuses_each_say_and_beat_out_of_turn_in_plain_words_that_name_no_controller() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let speech_only = json!({"beat": 1, "parts": [{"speaker": "Odile Fenn", "words": ODILE}]});
    let mut refusals = Vec::new();
    let mut refuse = |agent: &mut Agent, tool: &str, arguments: Value| {
        let answer = refused(agent, tool, arguments);
        refusals.push(answer.clone());
        answer
    };

    let first_unnarrated = refuse(&mut gm, "open_beat", speech_only);
    let first_empty = refuse(&mut gm, "open_beat", json!({"beat": 1, "parts": []}));
    opens(&mut gm, 1, MILL);
    let while_owed = refuse(
        &mut gm,
        "open_beat",
        json!({"beat": 2, "parts": [{"words": "Dawn."}]}),
    );
    let neither = refuse(
        &mut maren,
        "say",
        json!({"beat": 1, "words": "Hold the mule."}),
    );
    let both = refuse(
        &mut maren,
        "say",
        json!({"beat": 1, "attempt": "Calm the mule.", "pass": true}),
    );
    acts(
        &mut maren,
        "say",
        json!({"beat": 1, "attempt": "Calm the mule."}),
    );
    let second = refuse(&mut maren, "say", json!({"beat": 1, "pass": true}));
    owner.types("/attempt Climb the wet mill wheel.");
    owner.sees("Said in beat 1.");
    owner.sees("> ");
    owner.types("Wait, I'll pass instead. /pass");
    let second_at_console = owner.sees("> ");
    acts(
        &mut garrow,
        "say",
        json!({"beat": 1, "attempt": "Lean on the barred door."}),
    );
    let unresolved = refuse(
        &mut gm,
        "open_beat",
        json!({"beat": 2, "parts": [{"words": "Dawn."}]}),
    );
    let out_of_order = refuse(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Garrow", "parts": [{"words": "The door gives."}]}),
    );
    for pc in ["Maren Esk", "Ilse Varrow", "Garrow Teague"] {
        acts(
            &mut gm,
            "narrate_outcome",
            json!({"beat": 1, "pc": pc, "parts": [{"words": "It goes as hoped."}]}),
        );
    }
    let after_one_stood = refuse(&mut gm, "open_beat", json!({"beat": 2, "parts": []}));
    let closed_before_opening = refuse(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    opens(&mut gm, 2, "The lamp in the loft goes out.");
    let closed = refuse(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    acts(&mut garrow, "say", json!({"beat": 2, "pass": true}));
    acts(
        &mut maren,
        "say",
        json!({"beat": 2, "words": "Quiet now.", "pass": true}),
    );
    owner.types("/pass");
    owner.sees("Said in beat 2.");
    let unnarrated = acts(&mut gm, "open_beat", json!({"beat": 3, "parts": []}));
    owner.leaves();

    assert!(
        first_unnarrated.contains("The first beat opens with narration"),
        "{first_unnarrated}"
    );
    assert!(
        first_empty.contains("The first beat opens with narration"),
        "{first_empty}"
    );
    assert!(
        while_owed.contains("Beat 1 is open: the table waits for the say of Ilse Varrow, Garrow Teague and Maren Esk."),
        "{while_owed}"
    );
    assert!(
        neither.contains("A say ends with an attempt or a pass"),
        "{neither}"
    );
    assert!(
        both.contains("A say has an attempt or a pass, not both."),
        "{both}"
    );
    assert!(
        second.contains("You have had your say in beat 1."),
        "{second}"
    );
    assert!(
        second_at_console.contains("You have had your say in beat 1."),
        "{second_at_console}"
    );
    assert!(
        unresolved.contains("Maren Esk's attempt in beat 1 is unresolved"),
        "{unresolved}"
    );
    assert!(
        out_of_order.contains("Garrow Teague's attempt was declared after Maren Esk's."),
        "{out_of_order}"
    );
    assert!(
        after_one_stood.contains("An attempt stood in beat 1"),
        "{after_one_stood}"
    );
    assert!(
        closed_before_opening.contains("Beat 1 has closed. Wait for the GM to open beat 2."),
        "{closed_before_opening}"
    );
    assert!(
        closed.contains("Beat 1 has closed. Beat 2 is open: have your say in it."),
        "{closed}"
    );
    // After a beat in which nobody attempted anything, the GM may open the next without
    // narration.
    assert!(unnarrated.contains("Beat 3 is open."), "{unnarrated}");
    refusals.push(second_at_console);
    for refusal in &refusals {
        assert_eq!(control_words(refusal), Vec::<&str>::new(), "{refusal}");
    }
}

#[test]
fn private_words_reach_the_named_companion_and_the_gm_and_a_third_seat_sees_only_the_say_and_its_attempt()
 {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let to_garrow = "The one by the door is Teodric's man.";
    let to_maren = "Leave the brake alone until I'm down.";

    opens(&mut gm, 1, MILL);
    let mut ilse_saw = owner.sees("Needs your response: Your say in beat 1");
    let maren_said = acts(
        &mut maren,
        "say",
        json!({"beat": 1, "words": to_garrow, "to": "Garrow", "attempt": "Slip round to the brake lever."}),
    );
    ilse_saw += &owner.sees("Maren Esk attempts: Slip round to the brake lever.");
    owner.types(&format!(
        "/tell Maren {to_maren} /attempt Climb the wet mill wheel."
    ));
    let ilse_said = owner.sees("Everyone present sees your attempt.");
    ilse_saw += &ilse_said;
    let garrow_before = acts(&mut garrow, "get_context", json!({}));
    let garrow_said = acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    let garrow_after = acts(&mut garrow, "get_context", json!({}));
    let maren_after = acts(&mut maren, "get_context", json!({}));
    let gm_after = acts(&mut gm, "get_context", json!({}));
    ilse_saw += &owner.sees("Garrow Teague passes.");
    owner.types("/seats");
    ilse_saw += &owner.sees("> ");
    owner.leaves();

    assert!(
        maren_said.contains("Your words were heard privately by Garrow Teague and the GM."),
        "{maren_said}"
    );
    assert!(
        ilse_said.contains("Your words were heard privately by Maren Esk and the GM."),
        "{ilse_said}"
    );
    let words_to_garrow = format!("Maren Esk, privately to Garrow Teague: \"{to_garrow}\"");
    let words_to_maren = format!("Ilse Varrow, privately to Maren Esk: \"{to_maren}\"");
    // The companion and the GM hear the words.
    let garrow_hears = format!("Maren Esk, privately to you: \"{to_garrow}\"");
    let maren_hears = format!("Ilse Varrow, privately to you: \"{to_maren}\"");
    assert!(garrow_before.contains(&garrow_hears), "{garrow_before}");
    assert!(maren_after.contains(&maren_hears), "{maren_after}");
    assert!(gm_after.contains(&words_to_garrow), "{gm_after}");
    assert!(gm_after.contains(&words_to_maren), "{gm_after}");
    // A third seat sees that the character had their say and what they attempted.
    assert!(
        garrow_before.contains("Had their say: Maren Esk and Ilse Varrow."),
        "{garrow_before}"
    );
    assert!(
        garrow_before.contains("Ilse Varrow attempts: Climb the wet mill wheel."),
        "{garrow_before}"
    );
    assert!(
        ilse_saw.contains("Maren Esk attempts: Slip round to the brake lever."),
        "{ilse_saw}"
    );
    // And nothing else: not the words, nor that there were any.
    for (third, seen) in [
        ("Ilse", ilse_saw.as_str()),
        ("Garrow", garrow_before.as_str()),
        ("Garrow", garrow_said.as_str()),
        ("Garrow", garrow_after.as_str()),
    ] {
        let (by, theirs) = if third == "Ilse" {
            ("Maren Esk", to_garrow)
        } else {
            ("Ilse Varrow", to_maren)
        };
        assert!(!seen.contains(theirs), "{third} heard {theirs:?}:\n{seen}");
        assert!(
            !seen.contains(&format!("{by}, privately")),
            "{third}:\n{seen}"
        );
    }
}

#[test]
fn the_scene_of_free_play_gives_one_pc_a_fact_alone_and_the_gm_what_its_people_want() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let only_garrow = "they collect debts for a moneylender in Marlow";

    let gm_context = acts(&mut gm, "get_context", json!({}));
    let garrow_context = acts(&mut garrow, "get_context", json!({}));
    let maren_context = acts(&mut maren, "get_context", json!({}));
    owner.types("/seats");
    let ilse_saw = owner.sees("> ");
    owner.leaves();

    assert!(garrow_context.contains(only_garrow), "{garrow_context}");
    assert!(!maren_context.contains(only_garrow), "{maren_context}");
    assert!(!ilse_saw.contains(only_garrow), "{ilse_saw}");
    // The PCs learn the situation from the GM's narration of the first beat; the GM has
    // it to tell.
    assert!(gm_context.contains("The situation: Rain"), "{gm_context}");
    // An NPC who wants something, something uncertain and worth attempting, and a place
    // where one character's attempt touches another's.
    assert!(
        gm_context.contains("What Odile Fenn wants:"),
        "{gm_context}"
    );
    assert!(
        gm_context.contains("Uncertain and worth attempting:"),
        "{gm_context}"
    );
    assert!(
        gm_context.contains(
            "Whoever frees the brake sets the wheel turning, and with it anyone who is climbing it."
        ),
        "{gm_context}"
    );
    assert!(
        gm_context.contains("Needs your response: Open beat 1."),
        "{gm_context}"
    );
}

/// A seat's view as a session's tools give it, without the count of lines it has heard,
/// which the owner's console does not show.
fn fiction(text: &str) -> String {
    text.lines()
        .filter(|line| !line.starts_with("You have heard "))
        .map(|line| format!("{line}\n"))
        .collect()
}

#[test]
fn a_pcs_view_of_a_beat_waiting_for_another_seat_is_the_same_whether_the_owner_or_a_session_holds_it()
 {
    // The owner plays Ilse at one table; at another, in the same state, a session plays
    // her and the owner plays Maren.
    let owners_data = tempfile::tempdir().unwrap();
    let sessions_data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(owners_data.path());
    let line = "--free-play --seat maren --hand-over gm --hand-over garrow --hand-over ilse";
    let mut maren_owner = Owner::launch(sessions_data.path(), &args(line));
    let garrow_at_sessions = maren_owner.seat_file("Garrow Teague");
    let gm_at_sessions = maren_owner.seat_file("The GM");
    let ilse = maren_owner.seat_file("Ilse Varrow");
    let (mut ilse, mut garrow_at_sessions, mut gm_at_sessions) = (
        Agent::launch(&ilse),
        Agent::launch(&garrow_at_sessions),
        Agent::launch(&gm_at_sessions),
    );
    let garrows_say =
        json!({"beat": 1, "words": "I know those cloaks.", "attempt": "Lean on the barred door."});

    for (gm, garrow) in [
        (&mut gm, &mut garrow),
        (&mut gm_at_sessions, &mut garrow_at_sessions),
    ] {
        opens(gm, 1, MILL);
        acts(garrow, "say", garrows_say.clone());
    }
    owner.sees("Garrow Teague attempts: Lean on the barred door.");
    owner.types("I'll keep watch. /pass");
    owner.sees("Said in beat 1.");
    acts(
        &mut ilse,
        "say",
        json!({"beat": 1, "words": "I'll keep watch.", "pass": true}),
    );
    owner.types("/sit ilse");
    owner.sees("You now play Ilse Varrow at this console.");
    // Everything the console shows, to its prompt.
    let shown = owner.sees("\n> ");
    let owner_sees = &shown[at(&shown, "The Night at Sallow Mill")..shown.len() - "> ".len()];
    let session_sees = acts(&mut ilse, "get_context", json!({}));
    let maren_context = acts(&mut maren, "get_context", json!({}));
    let gm_context = acts(&mut gm, "get_context", json!({}));
    owner.leaves();
    maren_owner.leaves();

    assert_eq!(owner_sees, fiction(&session_sees));
    for (whose, context) in [
        ("Ilse", owner_sees),
        ("Maren", &maren_context),
        ("GM", &gm_context),
    ] {
        assert!(
            context.contains("Beat 1 is open: each PC present has one say"),
            "{whose}: {context}"
        );
        assert!(
            context.contains("Had their say: Garrow Teague and Ilse Varrow."),
            "{whose}: {context}"
        );
        assert!(
            context.contains("Say owed: Maren Esk."),
            "{whose}: {context}"
        );
    }
    assert!(
        owner_sees.contains("Nothing needs your response now."),
        "{owner_sees}"
    );
    assert!(
        maren_context.contains("Needs your response: Your say in beat 1"),
        "{maren_context}"
    );
    assert!(
        gm_context.contains("Nothing needs your response now."),
        "{gm_context}"
    );
}
