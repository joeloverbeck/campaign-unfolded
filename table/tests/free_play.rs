//! Free play at the running table, as the owner and the seats' tools reach it: the
//! `campaign-table` process on the public scene of free play, with the owner typing at its
//! console as one PC, and the real `campaign-seat` bridge driven by scripted MCP clients
//! for the GM and the other PCs. The GM opens a beat; each PC has one say, in any
//! order; the GM resolves the attempts in the order they were declared and opens the next
//! beat (docs/foundation/time-and-recovery.md, PACE-10 to PACE-13).

mod support;

use serde_json::{Value, json};
use std::time::Duration;
use support::free::{
    ENDED, MILL, Wakes, YARD, acts, after, args, at, ends, follows, goes, heard, narration,
    number_in, opening, outcome, refused, reports, seated, speech, stands_in, told_in, told_to,
    until_sessions_wait, waits, woke_for, work,
};
use support::play::{Agent, Owner, PATIENCE};

const ODILE: &str = "Help me with this cart and I'll tell you what I saw at noon.";

/// The GM opens beat `beat` with narration and Odile's plea.
fn opens(gm: &mut Agent, beat: u64, words: &str) -> String {
    let passages = [narration(words), speech("Odile Fenn", ODILE)];
    acts(gm, "open_beat", opening(beat, &passages))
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
    owner.types("I'll keep watch on the loft. /attempt Climb the wet mill wheel to the loft door.");
    owner.sees("Said in beat 1.");
    // Maren waits with Ilse's say unseen: what others say does not answer her wait.
    let maren_waits = waits(maren);
    acts(&mut garrow, "get_context", json!({}));
    let garrow_said = acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    let (mut gm, gm_woken) = gm_waits.join().unwrap();
    let out_of_order = refused(
        &mut gm,
        "narrate_outcome",
        outcome(1, "Ilse Varrow", &[narration("Ilse climbs.")]),
    );
    let first = follows(
        &mut gm,
        1,
        "Maren Esk",
        "The post bites, and the wheel lifts free of the rut.",
    );
    let second = acts(
        &mut gm,
        "narrate_outcome",
        outcome(
            1,
            "Ilse Varrow",
            &[
                narration("Ilse reaches the loft door, soaked to the skin."),
                speech("Odile Fenn", "Mind the men up there!"),
            ],
        ),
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
        "What follows Ilse Varrow's attempt:",
        "Beat 2 opens.",
        "Needs your response: Your say in beat 2",
    ] {
        assert!(maren_woken.contains(told), "{told:?} in:\n{maren_woken}");
    }
    // His pass is between Garrow and the GM.
    for told in [&maren_woken, &owner_next] {
        assert!(!told.contains("Garrow Teague passes."), "{told}");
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
    let speech_only = opening(1, &[speech("Odile Fenn", ODILE)]);
    let mut refusals = Vec::new();
    let mut refuse = |agent: &mut Agent, tool: &str, arguments: Value| {
        let answer = refused(agent, tool, arguments);
        refusals.push(answer.clone());
        answer
    };

    let first_unnarrated = refuse(&mut gm, "open_beat", speech_only);
    let first_empty = refuse(&mut gm, "open_beat", opening(1, &[]));
    opens(&mut gm, 1, MILL);
    let while_owed = refuse(&mut gm, "open_beat", opening(2, &[narration("Dawn.")]));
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
    let unresolved = refuse(&mut gm, "open_beat", opening(2, &[narration("Dawn.")]));
    let out_of_order = refuse(
        &mut gm,
        "narrate_outcome",
        outcome(1, "Garrow", &[narration("The door gives.")]),
    );
    for pc in ["Maren Esk", "Ilse Varrow", "Garrow Teague"] {
        follows(&mut gm, 1, pc, "It goes as hoped.");
    }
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
    let unnarrated = acts(&mut gm, "open_beat", opening(3, &[]));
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
        closed_before_opening.contains(
            "You have had your say in beat 1. Each PC has one say in a beat: wait for the next."
        ),
        "{closed_before_opening}"
    );
    assert!(
        closed.contains("Beat 1 has closed. Beat 2 is open: have your say in it."),
        "{closed}"
    );
    // The GM may open any beat but the first without narration.
    assert!(unnarrated.contains("Beat 3 is open."), "{unnarrated}");
    refusals.push(second_at_console);
    for refusal in &refusals {
        assert_eq!(control_words(refusal), Vec::<&str>::new(), "{refusal}");
    }
}

#[test]
fn an_attempt_is_given_in_either_part_or_both_at_the_console_and_with_a_seat_s_tool() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    opens(&mut gm, 1, MILL);
    owner.sees("Needs your response: Your say in beat 1");
    let both = json!({"beat": 1, "words": "Hold on.", "attempt": "Lean on the barred door.",
        "hidden": "Work the hinge pin out."});
    let garrow_said = acts(&mut garrow, "say", both);
    acts(
        &mut maren,
        "say",
        json!({"beat": 1, "hidden": "Palm the key."}),
    );
    // Two hidden parts are no say, and the console shows its help.
    owner.types("/hidden Look for a lamp. /hidden Listen.");
    owner.sees("`/hidden WHAT`");
    owner.sees("> ");
    owner.types("Up I go. /attempt Climb the wet mill wheel. /hidden Look for Teodric's mark.");
    let mut ilse_saw = owner.sees("Only the GM is told its hidden part.");
    ilse_saw += &owner.sees("> ");
    let gm_told = acts(&mut gm, "get_context", json!({}));
    let garrow_told = acts(&mut garrow, "get_context", json!({}));
    for pc in ["Garrow", "Maren", "Ilse"] {
        follows(&mut gm, 1, pc, "It goes as hoped.");
    }
    opens(&mut gm, 2, "The lamp in the loft goes out.");
    owner.sees("Your say in beat 2");
    // The hidden part may come first.
    owner.types("/hidden Look down. /attempt Edge along the beam.");
    owner.sees("Only the GM is told its hidden part.");
    for agent in [&mut garrow, &mut maren] {
        acts(agent, "say", json!({"beat": 2, "pass": true}));
    }
    let gm_told_next = acts(&mut gm, "get_context", json!({}));
    follows(&mut gm, 2, "Ilse", "The beam holds.");
    opens(&mut gm, 3, "A door bangs.");
    owner.sees("Your say in beat 3");
    // And it may be all there is.
    owner.types("/hidden Slip the mark into a sleeve.");
    owner.sees("Only the GM is told what you attempt.");
    owner.leaves();

    assert!(
        garrow_said.contains(
            "Your attempt is seen by Ilse Varrow, Maren Esk and the GM. Only the GM is told its \
             hidden part."
        ),
        "{garrow_said}"
    );
    for line in [
        "[In the yard] Garrow Teague attempts: Lean on the barred door.",
        "Garrow Teague attempts, hidden from the others: Work the hinge pin out.",
        "Maren Esk attempts, hidden from the others: Palm the key.",
        "[In the yard] Ilse Varrow attempts: Climb the wet mill wheel.",
        "Ilse Varrow attempts, hidden from the others: Look for Teodric's mark.",
        "  1. Garrow Teague: Lean on the barred door. (hidden part: Work the hinge pin out.) (in \
         hand)",
        "  2. Maren Esk: (hidden part: Palm the key.)",
    ] {
        assert!(
            gm_told.lines().any(|told| told == line),
            "{line:?} in:\n{gm_told}"
        );
    }
    let next = "  1. Ilse Varrow: Edge along the beam. (hidden part: Look down.) (in hand)";
    assert!(gm_told_next.contains(next), "{gm_told_next}");
    // Each player is shown their own hidden part, and nothing of another's.
    let own = "Garrow Teague attempts, hidden from the others: Work the hinge pin out.";
    assert!(garrow_told.contains(own), "{garrow_told}");
    let hers = "Ilse Varrow attempts, hidden from the others: Look for Teodric's mark.";
    assert!(ilse_saw.contains(hers), "{ilse_saw}");
    for (told, others) in [
        (&garrow_told, ["Palm the key", "Teodric's mark"]),
        (&ilse_saw, ["Palm the key", "hinge pin"]),
    ] {
        for hidden in others {
            assert!(!told.contains(hidden), "{hidden:?} in:\n{told}");
        }
    }
}

#[test]
fn a_whisper_reaches_the_named_companion_and_the_gm_and_a_third_seat_sees_that_they_whisper_and_the_attempt()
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
    let ilse_said = owner.sees("Your attempt is seen by Garrow Teague, Maren Esk and the GM.");
    ilse_saw += &ilse_said;
    let garrow_before = acts(&mut garrow, "get_context", json!({}));
    let garrow_said = acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    let garrow_after = acts(&mut garrow, "get_context", json!({}));
    let maren_after = acts(&mut maren, "get_context", json!({}));
    let gm_after = acts(&mut gm, "get_context", json!({}));
    owner.types("/seats");
    ilse_saw += &owner.sees("Seats (only you see this):");
    owner.leaves();

    assert!(
        maren_said.contains("Your whisper was heard by Garrow Teague and the GM."),
        "{maren_said}"
    );
    assert!(
        ilse_said.contains("Your whisper was heard by Maren Esk and the GM."),
        "{ilse_said}"
    );
    let words_to_garrow = format!("Maren Esk whispers to Garrow Teague: \"{to_garrow}\"");
    let words_to_maren = format!("Ilse Varrow whispers to Maren Esk: \"{to_maren}\"");
    // The companion and the GM hear the words.
    let garrow_hears = format!("Maren Esk whispers to you: \"{to_garrow}\"");
    let maren_hears = format!("Ilse Varrow whispers to you: \"{to_maren}\"");
    assert!(garrow_before.contains(&garrow_hears), "{garrow_before}");
    assert!(maren_after.contains(&maren_hears), "{maren_after}");
    assert!(gm_after.contains(&words_to_garrow), "{gm_after}");
    assert!(gm_after.contains(&words_to_maren), "{gm_after}");
    // A third seat sees that the character had their say and what they attempted.
    assert!(
        garrow_before.contains("Had their say: Ilse Varrow and Maren Esk."),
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
    // And that they whispered to a companion, never the words.
    let cannot = "You cannot make out the words.";
    for (third, seen, whispers) in [
        (
            "Ilse",
            &ilse_saw,
            format!("Maren Esk whispers to Garrow Teague. {cannot}"),
        ),
        (
            "Garrow",
            &garrow_before,
            format!("Ilse Varrow whispers to Maren Esk. {cannot}"),
        ),
    ] {
        assert!(seen.contains(&whispers), "{third}:\n{seen}");
    }
    for (third, seen) in [
        ("Ilse", ilse_saw.as_str()),
        ("Garrow", garrow_before.as_str()),
        ("Garrow", garrow_said.as_str()),
        ("Garrow", garrow_after.as_str()),
    ] {
        let theirs = if third == "Ilse" { to_garrow } else { to_maren };
        assert!(!seen.contains(theirs), "{third} heard {theirs:?}:\n{seen}");
    }
}

#[test]
fn the_console_shows_where_the_character_is_and_who_is_elsewhere_whom_no_whisper_reaches() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, _garrow, mut maren) = seated(data.path());
    let parts = [
        goes(&["Ilse", "Garrow"], YARD),
        goes(&["Maren"], "In the loft"),
        narration(MILL),
        told_in("In the loft", narration("Straw and dust.")),
    ];
    acts(&mut gm, "open_beat", opening(1, &parts));
    let shown = owner.sees("Needs your response: Your say in beat 1");
    owner.types("/tell Maren Come down. /pass");
    let refused = owner.sees("and with you: Garrow Teague.");
    owner.types("/tell Garrow She is up there. /pass");
    let whispered = owner.sees("Only the GM is told that you pass.");
    let loft = acts(&mut maren, "get_context", json!({}));
    owner.leaves();

    for told in [
        "Beat 1 opens. Where you are: In the yard.\n",
        "Where you are: In the yard.\nWho can hear you: Garrow Teague and the GM.\n\
         Elsewhere: Maren Esk.\n",
        "Say owed: Ilse Varrow and Garrow Teague.\n",
    ] {
        assert!(shown.contains(told), "{told:?} in:\n{shown}");
    }
    assert!(!shown.contains("Straw and dust."), "{shown}");
    assert!(refused.contains("Maren Esk is elsewhere."), "{refused}");
    assert!(
        whispered.contains("Your whisper was heard by Garrow Teague and the GM."),
        "{whispered}"
    );
    for untold in [MILL, "Come down.", "She is up there."] {
        assert!(!loft.contains(untold), "{untold:?} in:\n{loft}");
    }
}

#[test]
fn the_console_and_a_seat_mark_what_some_notice_and_what_is_heard_and_keep_it_apart_from_an_outcome()
 {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    let loft = "In the loft";
    let parts = [
        goes(&["Garrow"], loft),
        goes(&["Ilse", "Maren"], YARD),
        narration(MILL),
        told_in(loft, narration("Straw and dust.")),
        told_to(&["Ilse"], narration("The mule limps.")),
        told_to(&["Maren"], speech("Odile Fenn", "Psst.")),
    ];
    acts(&mut gm, "open_beat", opening(1, &parts));
    let opened = owner.sees("Needs your response: Your say in beat 1");
    let shouts = json!({"beat": 1, "words": "Mind the ladder! It's rotten.", "pass": true});
    acts(&mut garrow, "say", shouts);
    let wheel = json!({"beat": 1, "attempt": "Free the wheel."});
    acts(&mut maren, "say", wheel);
    owner.types("/pass");
    owner.sees("Only the GM is told that you pass.");
    let parts = [
        told_to(&["Ilse"], narration("Your purse is gone.")),
        narration("The wheel lifts."),
        heard(
            "the loft",
            told_in(YARD, speech("Garrow", "Mind the ladder")),
        ),
        told_to(&["Ilse", "Maren"], narration("The rain stops.")),
        narration("It turns."),
        heard("the road", told_in(YARD, narration("Hooves."))),
    ];
    acts(&mut gm, "narrate_outcome", outcome(1, "Maren", &parts));
    opens(&mut gm, 2, "The shutter bangs.");
    let shown = owner.sees("Needs your response: Your say in beat 2");
    let maren = acts(&mut maren, "get_context", json!({}));
    owner.leaves();
    let report = reports(data.path(), "--beats");

    let alone = "Only you notice this: The mule limps.";
    assert!(opened.lines().any(|line| line == alone), "{opened}");
    let psst = "Only you notice this. Odile Fenn: \"Psst.\"";
    assert!(maren.lines().any(|line| line == psst), "{maren}");
    // Ilse saw Maren's attempt begin. What she alone noticed stands before the words that say
    // whose outcome follows; what everyone notices but is no part of it, or is heard from
    // elsewhere, stands after a line of its own; and what follows is told as such again.
    let follows = "What follows Maren Esk's attempt:";
    let told = [
        "Only you notice this: Your purse is gone.",
        follows,
        "The wheel lifts.",
        "",
        "Garrow Teague, heard from the loft: \"Mind the ladder!\"",
        "The rain stops.",
        follows,
        "It turns.",
        "",
        "Heard from the road: Hooves.\n",
    ];
    assert!(shown.contains(&told.join("\n")), "{shown}");
    // She made the attempt, so all of it is its outcome to her.
    let hers = "What follows Maren Esk's attempt:\nThe wheel lifts.\nGarrow Teague, heard from \
                the loft: \"Mind the ladder!\"\nThe rain stops.\nIt turns.\nHeard from the \
                road: Hooves.\nBeat 2 opens.";
    assert!(maren.contains(hers), "{maren}");
    for line in [
        "    To Ilse Varrow alone: Your purse is gone.",
        "    [In the yard] Garrow Teague, heard from the loft: \"Mind the ladder!\"",
        "    [In the yard] Heard from the road: Hooves.",
    ] {
        assert!(
            report.lines().any(|held| held == line),
            "{line:?} in:\n{report}"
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
        // A player whose PC has had their say is told that and no more; the GM is told the
        // order of the says, and a player the party's.
        let (stands, had) = match whose {
            "Ilse" => (
                "You have had your say in beat 1. The table waits for the others.",
                "Had their say: Ilse Varrow and Garrow Teague.",
            ),
            "Maren" => (
                "Beat 1 is open: each PC has one say, wherever they are",
                "Had their say: Ilse Varrow and Garrow Teague.",
            ),
            _ => (
                "Beat 1 is open: each PC has one say, wherever they are",
                "Had their say: Garrow Teague and Ilse Varrow.",
            ),
        };
        assert!(context.contains(stands), "{whose}: {context}");
        assert!(context.contains(had), "{whose}: {context}");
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

/// What the stand-in seat `name` does with what it reads of its seat: the GM opens each
/// beat with narration and resolves each attempt; Garrow attempts something in every beat,
/// and Maren passes. Whether it did anything.
fn plays(name: &'static str) -> impl FnMut(&mut Agent, &str) -> bool + Send + 'static {
    move |agent, seen| {
        let Some(work) = work(seen) else {
            return false;
        };
        if let Some(beat) = work.strip_prefix("Open beat ") {
            let beat = number_in(beat);
            let words = format!("Beat {beat}: the rain does not let up.");
            acts(agent, "open_beat", opening(beat, &[narration(&words)]));
        } else if let Some(resolve) = work.strip_prefix("Resolve ") {
            let pc = &resolve[..at(resolve, "'s attempt in beat ")];
            let beat = number_in(after(resolve, "'s attempt in beat "));
            follows(agent, beat, pc, &format!("{pc}'s attempt goes as hoped."));
        } else if let Some(beat) = work.strip_prefix("Your say in beat ") {
            let beat = number_in(beat);
            let say = if name == "Garrow" {
                json!({"beat": beat, "attempt": "Try the barred door again."})
            } else {
                json!({"beat": beat, "pass": true})
            };
            acts(agent, "say", say);
        } else {
            return false;
        }
        true
    }
}

#[test]
fn stand_ins_that_answer_every_wake_play_several_beats_and_fall_quiet_while_one_seat_holds_its_say()
{
    let data = tempfile::tempdir().unwrap();
    let line = "--free-play --seat ilse --hand-over gm --hand-over garrow --hand-over maren";
    let mut owner = Owner::launch(data.path(), &args(line));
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
    // Ilse holds her say in beat 4: every other seat has had its say and waits.
    owner.sees("Needs your response: Your say in beat 4");
    until_sessions_wait(&mut owner, 3);
    let holding = wakes.lock().unwrap().len();
    std::thread::sleep(Duration::from_millis(500));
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
        assert_eq!(
            woke_for(&wakes, pc),
            [
                "Your say in beat 1",
                "Your say in beat 2",
                "Your say in beat 3",
                "Your say in beat 4",
                ENDED,
            ],
            "{pc} was woken only when a beat opened and when the scene ended"
        );
    }
    let gm_woke = woke_for(&wakes, "GM");
    assert_eq!(gm_woke.len(), 4, "{gm_woke:?}");
    assert!(
        gm_woke[..3].iter().all(|work| work.starts_with("Resolve ")),
        "The GM was woken by each beat's last say: {gm_woke:?}"
    );
    assert_eq!(gm_woke[3], ENDED, "{gm_woke:?}");
}

#[test]
fn a_pc_that_waits_while_it_owes_its_say_is_answered_at_once_with_its_say() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, maren) = seated(data.path());
    opens(&mut gm, 1, MILL);
    acts(&mut garrow, "get_context", json!({}));
    owner.sees("Needs your response: Your say in beat 1");
    owner.types("/attempt Climb the wet mill wheel.");
    owner.sees("Said in beat 1.");

    // Garrow has not seen Ilse's say, and waits although his own say is owed.
    let (sent, answered) = std::sync::mpsc::channel();
    let waiting = std::thread::spawn(move || {
        let answer = garrow.calls("wait_for_event", json!({}));
        let _ = sent.send(answer);
        garrow
    });
    let (answer, failed) = answered
        .recv_timeout(PATIENCE)
        .expect("Garrow's wait is answered at once");
    waiting.join().unwrap();
    drop(maren);
    owner.leaves();
    let report = reports(data.path(), "--waits");

    assert!(!failed, "{answer}");
    assert!(
        answer.contains("Needs your response: Your say in beat 1"),
        "{answer}"
    );
    // The owner's diagnostics show a wait for nothing but the say the seat owes, not a
    // wake: Ilse's say did not wake Garrow.
    let garrow = &report[at(&report, "seat garrow:")..];
    let garrow = &garrow[..at(garrow, "\n\n")];
    assert!(
        garrow.contains("wait_for_event, answered at once: yours, with a response to make"),
        "{report}"
    );
    assert!(!garrow.contains("woken by"), "{report}");
}

#[test]
fn the_report_of_waits_in_free_play_claims_no_count_of_lines_that_woke_nobody() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    opens(&mut gm, 1, MILL);
    acts(&mut garrow, "say", json!({"beat": 1, "pass": true}));
    let garrow_waits = waits(garrow);
    until_sessions_wait(&mut owner, 1);
    // Maren's words reach Garrow's held wait and do not wake it: the scene's end does.
    acts(
        &mut maren,
        "say",
        json!({"beat": 1, "words": "I watch the wheel.", "pass": true}),
    );
    until_sessions_wait(&mut owner, 1);
    owner.types("/stop");
    owner.sees(ENDED);
    let (garrow, woken) = garrow_waits.join().unwrap();
    drop((gm, garrow, maren));
    owner.leaves();

    assert!(woken.contains("I watch the wheel."), "{woken}");
    // A sitting's report names its store and no kind of scene, as the runbooks do.
    let store = data.path().join("campaign-unfolded/free-play.sqlite");
    let named = std::process::Command::new(env!("CARGO_BIN_EXE_campaign-table"))
        .arg("--waits")
        .arg("--store")
        .arg(&store)
        .output()
        .expect("The table reports");
    assert!(named.status.success(), "{named:?}");
    for report in [
        reports(data.path(), "--waits"),
        String::from_utf8(named.stdout).unwrap(),
    ] {
        let garrow = &report[at(&report, "seat garrow:")..];
        let garrow = &garrow[..at(garrow, "\n\n")];
        assert!(garrow.contains("Waits held: 1; woken: 1;"), "{report}");
        assert!(
            !report.contains("Lines that reached a held wait"),
            "{report}"
        );
    }
}

/// A table of free play in this process, on a clock that moves only when the test moves
/// it, as `tests/waiting.rs` keeps one for the prepared scene: the binary always tells the
/// time by the system's clock.
mod in_hours {
    use super::support::free::{narration, opening, request};
    use campaign_table::admission::Client;
    use campaign_table::scene::FREE_PLAY;
    use campaign_table::{Caller, Clock, Table};
    use serde_json::{Value, json};
    use std::path::Path;
    use std::sync::mpsc::{Receiver, TryRecvError, channel};
    use std::time::Duration;

    const THREE_HOURS: Duration = Duration::from_secs(3 * 60 * 60);
    const ILSE: Caller = Caller::Owner { seat: "ilse" };

    fn send(table: &mut Table, request: Value) -> Receiver<String> {
        let (reply, answer) = channel();
        table.receive(&request.to_string(), reply);
        answer
    }

    fn ask(table: &mut Table, request: Value) -> Value {
        let answer = send(table, request).try_recv().expect("An answer at once");
        serde_json::from_str(&answer).unwrap()
    }

    fn seated(table: &mut Table, seat: &str) -> String {
        let credential = table.hand_over_to(seat, Client::named("codex")).unwrap();
        let joined = ask(table, json!({"op": "join", "credential": credential}));
        joined["identity"].as_str().unwrap().to_owned()
    }

    fn context(table: &mut Table, identity: &str) -> Value {
        ask(table, json!({"op": "context", "identity": identity}))["view"].clone()
    }

    fn answered(answer: &Receiver<String>) -> Option<Value> {
        match answer.try_recv() {
            Ok(line) => Some(serde_json::from_str(&line).unwrap()),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => panic!("The table dropped the wait"),
        }
    }

    fn open(store: &Path, clock: &Clock) -> Table {
        Table::open_scene(store, &FREE_PLAY, clock.clone()).expect("The table opens")
    }

    #[test]
    fn a_say_left_owed_for_hours_is_still_owed_and_nothing_else_changed() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("free-play.sqlite");
        let clock = Clock::manual();
        let mut table = open(&store, &clock);
        let gm = seated(&mut table, "gm");
        let garrow = seated(&mut table, "garrow");
        let maren = seated(&mut table, "maren");
        table.sit("ilse");
        context(&mut table, &gm);
        let opened = ask(
            &mut table,
            request(
                "open_beat",
                &gm,
                "open-1",
                opening(1, &[narration("Rain drums on the yard of Sallow Mill.")]),
            ),
        );
        assert_eq!(opened["status"], "accepted", "{opened}");
        context(&mut table, &garrow);
        let said = ask(
            &mut table,
            json!({"op": "say", "identity": garrow, "key": "say-1", "beat": 1, "pass": true}),
        );
        assert_eq!(said["status"], "accepted", "{said}");
        let maren_before = context(&mut table, &maren);
        let gm_waits = send(&mut table, json!({"op": "wait", "identity": gm}));
        let garrow_waits = send(&mut table, json!({"op": "wait", "identity": garrow}));
        let ilse_before = table.view(ILSE).unwrap();
        let kept = std::fs::read(&store).unwrap();

        clock.advance(THREE_HOURS);
        table.tend();
        let gm_slept = answered(&gm_waits);
        let garrow_slept = answered(&garrow_waits);
        let ilse_after = table.view(ILSE).unwrap();
        let maren_after = context(&mut table, &maren);
        let kept_after = std::fs::read(&store).unwrap();
        drop(table);
        let restarted = open(&store, &clock);
        let ilse_restarted = restarted.view(ILSE).unwrap();

        assert_eq!(gm_slept, None, "Time alone woke the GM");
        assert_eq!(garrow_slept, None, "Time alone woke Garrow");
        assert_eq!(
            ilse_after, ilse_before,
            "Time alone changed what Ilse sees or may do"
        );
        assert_eq!(
            maren_after, maren_before,
            "Time alone changed what Maren sees or may do"
        );
        assert!(
            kept_after == kept,
            "Time alone changed what the table keeps"
        );
        for view in [&maren_after, &serde_json::to_value(&ilse_after).unwrap()] {
            let work = view["pending"]["question"].as_str().unwrap_or("");
            assert!(work.starts_with("Your say in beat 1"), "{view}");
            assert_eq!(
                view["beat"]["party"],
                json!([
                    {"name": "Ilse Varrow", "said": false},
                    {"name": "Garrow Teague", "said": true},
                    {"name": "Maren Esk", "said": false},
                ]),
                "{view}"
            );
        }
        assert_eq!(
            ilse_restarted, ilse_after,
            "A restarted table holds the say still owed"
        );
    }
}

/// The names of the tools `agent`'s bridge offers its seat.
fn tool_names(agent: &mut Agent) -> Vec<String> {
    let listed = agent.request("tools/list", json!({}));
    let tools = listed["result"]["tools"]
        .as_array()
        .expect("A list of tools")
        .clone();
    tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_seat_in_free_play_is_offered_only_the_tools_its_role_can_use_there() {
    let data = tempfile::tempdir().unwrap();
    let (owner, mut gm, mut garrow, maren) = seated(data.path());

    let gm_tools = tool_names(&mut gm);
    let pc_tools = tool_names(&mut garrow);
    let gm_instructions = gm.request("initialize", json!({"protocolVersion": "2025-11-25"}));
    let mut unknown = Vec::new();
    // Each seat calls every tool of the other role in free play, and every tool of the
    // prepared scene that is not its own in free play too.
    let prepared = ["speak", "choose_option", "narrate", "pose_choice"];
    let gm_only = [
        "open_beat",
        "answer_question",
        "ask_about_attempt",
        "call_check",
        "narrate_outcome",
    ];
    let pc_only = [
        "read_dossier",
        "say",
        "ask_gm",
        "answer_gm",
        "roll_dice",
        "withdraw_attempt",
    ];
    let pc_refused = prepared.iter().chain(&gm_only).map(|tool| (false, *tool));
    let gm_refused = prepared.iter().chain(&pc_only).map(|tool| (true, *tool));
    for (gm_tool, tool) in pc_refused.chain(gm_refused) {
        let agent = if gm_tool { &mut gm } else { &mut garrow };
        let call = json!({"name": tool, "arguments": {"beat": 1, "pass": true}});
        unknown.push((tool, agent.request("tools/call", call)));
    }
    drop(maren);
    owner.leaves();

    assert_eq!(
        gm_tools,
        [
            "get_context",
            "open_beat",
            "answer_question",
            "ask_about_attempt",
            "call_check",
            "narrate_outcome",
            "wait_for_event"
        ]
    );
    assert_eq!(
        pc_tools,
        [
            "get_context",
            "read_dossier",
            "say",
            "ask_gm",
            "answer_gm",
            "roll_dice",
            "withdraw_attempt",
            "wait_for_event"
        ]
    );
    let instructions = gm_instructions["result"]["instructions"]
        .as_str()
        .unwrap_or("");
    assert!(instructions.contains("in free play"), "{gm_instructions}");
    for (tool, answer) in unknown {
        assert_eq!(
            answer["error"]["message"],
            format!("Unknown tool: {tool}"),
            "{answer}"
        );
    }
}

#[test]
fn each_clients_launch_profile_covers_the_seats_of_free_play() {
    use campaign_table::admission::{self, Client, role_instructions};
    use campaign_table::bridge::Role;

    let codex = admission::launch_profile(Client::Codex).unwrap().text;
    let claude = admission::launch_profile(Client::ClaudeCode).unwrap().text;

    // Codex enables each seat's tools by name; a client check of the profile checks them.
    for tools in [
        r#"enabled_tools = ["get_context", "read_dossier", "say", "ask_gm", "answer_gm", "roll_dice", "withdraw_attempt", "wait_for_event"]"#,
        r#"enabled_tools = ["get_context", "open_beat", "answer_question", "ask_about_attempt", "call_check", "narrate_outcome", "wait_for_event"]"#,
    ] {
        assert!(codex.contains(tools), "{tools} is not in:\n{codex}");
    }
    // Claude Code is given each seat's part as a file.
    for role in [Role::FreePc, Role::FreeGm] {
        let part = role_instructions(role);
        assert!(
            claude.contains(part.trim()),
            "{role:?}'s part is not in:\n{claude}"
        );
    }
}

#[test]
fn the_console_plays_no_gm_in_free_play_and_tells_the_owner_alone_that_the_scene_waits_for_one() {
    let data = tempfile::tempdir().unwrap();
    let line = "--free-play --seat ilse --hand-over garrow";
    let mut owner = Owner::launch(data.path(), &args(line));
    let garrow = owner.seat_file("Garrow Teague");
    let waiting = owner.sees("the scene waits for a GM.");
    owner.types("/sit gm");
    let sat = owner.sees("not the GM.");
    let seats = owner.seats();
    let garrow_context = acts(&mut Agent::launch(&garrow), "get_context", json!({}));
    owner.types("/hand-over gm");
    let mut gm = Agent::launch(&owner.seat_file("The GM"));
    opens(&mut gm, 1, MILL);
    let opened = owner.sees("Needs your response: Your say in beat 1");
    owner.leaves();

    assert!(
        waiting.contains("Only you see this: the scene waits for a GM."),
        "{waiting}"
    );
    assert!(
        sat.contains("In free play the console plays PCs, not the GM."),
        "{sat}"
    );
    assert!(
        seats.contains("The GM: yours, and nobody plays it here: the scene waits for a GM"),
        "{seats}"
    );
    assert!(
        !garrow_context.contains("waits for a GM"),
        "{garrow_context}"
    );
    assert!(!opened.contains("waits for a GM"), "{opened}");
}

#[test]
fn words_that_open_or_close_with_their_own_quotation_marks_print_without_the_tables_pair_and_others_keep_it()
 {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    // Garrow's words open with straight marks, Maren's with curly ones, whispered to Garrow,
    // and Ilse's close with straight marks: each marks its speech itself. Odile's plea
    // carries no marks, and her other lines quote a phrase inside them: speech the table
    // marks.
    let garrow_words = "\"I've got a back.\" (to Odile, crouching by the wheel) \"Sunk deep. You load her heavy?\"";
    let maren_words = "\u{201c}Lamp in the loft,\u{201d} she breathes.";
    let ilse_words = "Ilse points at the wheel: \"Up there.\"";
    let plea = "Help me with this cart.";
    let quoting = [
        "Tell them \"Bram sent me\" and wait",
        "I'd call it \"luck\".",
    ];

    let mut passages = vec![narration(MILL)];
    for words in std::iter::once(plea).chain(quoting) {
        passages.push(speech("Odile Fenn", words));
    }
    acts(&mut gm, "open_beat", opening(1, &passages));
    acts(
        &mut garrow,
        "say",
        json!({"beat": 1, "words": garrow_words, "pass": true}),
    );
    acts(
        &mut maren,
        "say",
        json!({"beat": 1, "words": maren_words, "to": "Garrow", "pass": true}),
    );
    let mut ilse_saw = owner.sees("You load her heavy?\"");
    owner.types(&format!("{ilse_words} /pass"));
    ilse_saw += &owner.sees("Ilse Varrow passes.");
    let gm_saw = acts(&mut gm, "get_context", json!({}));
    let garrow_saw = acts(&mut garrow, "get_context", json!({}));
    owner.leaves();
    let report = reports(data.path(), "--beats");

    let garrow_line = format!("Garrow Teague: {garrow_words}");
    let ilse_line = format!("Ilse Varrow: {ilse_words}");
    let odile_lines: Vec<String> = std::iter::once(plea)
        .chain(quoting)
        .map(|words| format!("Odile Fenn: \"{words}\"\n"))
        .collect();
    for (whose, text) in [("The GM's context", &gm_saw), ("The report", &report)] {
        for line in [
            &garrow_line,
            &ilse_line,
            &format!("Maren Esk whispers to Garrow Teague: {maren_words}"),
        ]
        .into_iter()
        .chain(&odile_lines)
        {
            assert!(text.contains(line), "{whose} lacks {line:?}:\n{text}");
        }
    }
    for line in [&garrow_line, &ilse_line].into_iter().chain(&odile_lines) {
        assert!(ilse_saw.contains(line), "Ilse lacks {line:?}:\n{ilse_saw}");
    }
    for line in std::iter::once(&ilse_line).chain(&odile_lines) {
        assert!(
            garrow_saw.contains(line),
            "Garrow lacks {line:?}:\n{garrow_saw}"
        );
    }
    assert!(
        garrow_saw.contains(maren_words),
        "Garrow lacks Maren's words:\n{garrow_saw}"
    );
    // No pair of the table's stands beside a mark of the words' own.
    for (whose, text) in [
        ("The GM's context", &gm_saw),
        ("Garrow's context", &garrow_saw),
        ("Ilse's console", &ilse_saw),
        ("The report", &report),
    ] {
        for doubled in [": \"\"", "\"\"\n", ": \"\u{201c}", "\u{201d}\"\n"] {
            assert!(
                !text.contains(doubled),
                "{whose} holds {doubled:?}:\n{text}"
            );
        }
    }
}

#[test]
fn a_session_that_ends_after_the_scene_ended_is_told_to_the_owner_plainly_and_without_advice() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = seated(data.path());
    opens(&mut gm, 1, MILL);
    acts(&mut garrow, "get_context", json!({}));
    acts(&mut maren, "get_context", json!({}));

    // Maren's client ends while the scene goes on: the owner is told how to bring her back.
    ends(maren);
    owner.sees("Only you see this: Maren Esk's session has ended.");
    let during = owner.sees("> ");
    owner.types("/stop");
    owner.sees(ENDED);
    // Garrow's client ends after the scene has ended, as its window is closed.
    ends(garrow);
    owner.sees("Only you see this: Garrow Teague's session");
    let after = owner.sees("> ");
    owner.leaves();

    assert!(
        during.contains("To stand in for it by hand again:"),
        "{during}"
    );
    assert!(
        after.starts_with(" has ended after the scene ended, as expected."),
        "{after}"
    );
    for advice in [
        "stay as they are",
        "To stand in for it by hand again",
        "To start a fresh one",
        "To go on with the same session",
        "usage limit",
        "sign-in",
    ] {
        assert!(!after.contains(advice), "{advice:?} is in:\n{after}");
    }
}
