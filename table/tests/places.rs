//! Where each player character is in free play, and who is told what because of it: the GM
//! names the places, and what it tells and who goes where is one ordered list
//! (docs/foundation/playing.md, "Each character's perspective"; spec #205, "Places and who is
//! where" and "Who is told"). Each seat's whole history is written out beforehand, from the
//! spec's table of who receives what.

mod scene;
mod support;

use campaign_table::scene::FREE_PLAY;
use campaign_table::sitting;
use scene::{SEATS, SUCCEEDS, Scene, store};
use serde_json::{Value, json};
use support::free::{
    goes, heard, hides, narration, notices, opening, outcome, speech, told_in, told_to, unnoticed,
};

const LANDING: &str = "At the landing";
const MILL: &str = "In the mill";
const EVERYONE: [&str; 3] = ["Ilse", "Garrow", "Maren"];

/// The history of `view` as this test writes it: who, what kind and the words, then whom it
/// is shown as being for, whose attempt it is shown to follow, the place it names, where it
/// is shown to be heard from, who of those there is shown to notice it, and who the GM is
/// told sees two whisper.
fn told(view: &Value) -> Vec<String> {
    let history = view["history"].as_array().unwrap();
    let entry = |entry: &Value| {
        let text = |field: &str| entry[field].as_str();
        let mut told = format!(
            "{} {}: {}",
            text("speaker").unwrap_or("-"),
            text("kind").unwrap(),
            text("text").unwrap()
        );
        for (before, field) in [
            (" > ", "to"),
            (" of ", "resolves"),
            (" @ ", "place"),
            (" ~ ", "heard_from"),
        ] {
            if let Some(said) = text(field) {
                told += &format!("{before}{said}");
            }
        }
        for there in entry["places"].as_array().into_iter().flatten() {
            let pcs: Vec<&str> = there["pcs"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(Value::as_str)
                .collect();
            told += &format!(" @ {} {}", there["place"].as_str().unwrap(), pcs.join(", "));
        }
        for (before, field) in [("unnoticed", "unnoticed_by"), ("missed", "missed_by")] {
            for by in entry[field].as_array().into_iter().flatten() {
                told += &format!(" {before} by {}", by.as_str().unwrap());
            }
        }
        if entry["unheard"] == true {
            told += " unheard";
        }
        if let Some(others) = entry["noticed_with"].as_array() {
            told += " ! only you";
            for other in others {
                told += &format!(" and {}", other.as_str().unwrap());
            }
        }
        if entry["not_noticed_by_all"] == true {
            told += " ! not everyone";
        }
        for seen_by in entry["seen_by"].as_array().into_iter().flatten() {
            told += &format!(" seen by {}", seen_by.as_str().unwrap());
        }
        told
    };
    history.iter().map(entry).collect()
}

fn landing(words: &str) -> Value {
    told_in(LANDING, narration(words))
}

fn mill(words: &str) -> Value {
    told_in(MILL, narration(words))
}

fn resolves(scene: &mut Scene, beat: u64, pc: &str, parts: &[Value]) {
    scene.does("gm", "resolve", outcome(beat, pc, parts));
}

/// The scene whose every seat's history is written out below. In beat 1 the party is together
/// at the landing, and Maren walks off to the mill. In beat 2 she is there alone, and Garrow
/// follows her as beat 3 opens, of which nobody is told anything but that it opens. Maren comes
/// back as Ilse's attempt is resolved, and sees what became of it but not what it was; in beat
/// 4 she sees another begin, of which Ilse alone is told the end. Garrow whispers to Maren with
/// Ilse beside them in beat 1, and Ilse to him in beat 2, once Maren has gone.
fn together_and_apart(scene: &mut Scene) {
    scene.opens_with(
        1,
        &[
            goes(&EVERYONE, LANDING),
            landing("Rain on the river."),
            told_in(LANDING, speech("Odile Fenn", "Mind the ropes.")),
            told_to(&["Maren"], narration("The mule's eye is dull.")),
        ],
    );
    let say = |beat: u64, mut say: Value| {
        say["beat"] = json!(beat);
        say
    };
    let aloud = json!({"words": "Hold it steady.", "attempt": "Untie the raft."});
    scene.does("ilse", "say", say(1, aloud));
    let whisper = json!({"words": "She drinks.", "to": "Maren", "pass": true});
    scene.does("garrow", "say", say(1, whisper));
    scene.does("maren", "ask", json!({"beat": 1, "words": "Is it sick?"}));
    scene.gm_answers("It is tired.");
    let leaves = json!({"words": "Leave it.", "attempt": "Walk up to the mill."});
    scene.does("maren", "say", say(1, leaves));
    scene.does(
        "gm",
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Ilse", "words": "By hand?"}),
    );
    scene.does(
        "ilse",
        "answer_gm",
        json!({"beat": 1, "words": "With a knife."}),
    );
    scene.does(
        "gm",
        "call_check",
        json!({"beat": 1, "pc": "Ilse", "difficulty": "likely", "risk": "The raft goes."}),
    );
    scene.does("ilse", "roll_dice", json!({"beat": 1}));
    resolves(
        scene,
        1,
        "Ilse",
        &[
            landing("The knot parts."),
            told_to(&["Garrow"], narration("Your purse is lighter.")),
        ],
    );
    // What the landing is told before she goes, and what she is told once she is there.
    resolves(
        scene,
        1,
        "Maren",
        &[
            landing("Maren walks up the path."),
            goes(&["Maren"], MILL),
            landing("The rain closes behind her."),
            mill("The mill is dark."),
        ],
    );

    scene.opens_with(2, &[landing("The raft drifts.")]);
    scene.does(
        "maren",
        "say",
        say(2, json!({"words": "Anyone?", "attempt": "Light a lamp."})),
    );
    let whisper = json!({"words": "She is slow.", "to": "Garrow", "pass": true});
    scene.does("ilse", "say", say(2, whisper));
    scene.does(
        "garrow",
        "say",
        say(
            2,
            json!({"words": "I'll swim.", "attempt": "Swim to the raft."}),
        ),
    );
    resolves(
        scene,
        2,
        "Maren",
        &[
            mill("The lamp catches."),
            landing("A light wakes in the mill."),
        ],
    );
    scene.does(
        "gm",
        "ask_about_attempt",
        json!({"beat": 2, "pc": "Garrow", "words": "In boots?"}),
    );
    scene.does("garrow", "withdraw_attempt", json!({"beat": 2}));

    scene.opens_with(3, &[goes(&["Garrow"], "in THE  mill")]);
    scene.does(
        "garrow",
        "say",
        say(3, json!({"words": "There you are.", "pass": true})),
    );
    scene.does(
        "ilse",
        "say",
        say(3, json!({"words": "Hello?", "attempt": "Whistle."})),
    );
    scene.does("maren", "say", say(3, json!({"pass": true})));
    let echo = [goes(&["Maren"], LANDING), landing("An echo.")];
    resolves(scene, 3, "Ilse", &echo);

    scene.opens_with(4, &[]);
    scene.does("ilse", "say", say(4, json!({"attempt": "Haul the rope."})));
    for seat in ["garrow", "maren"] {
        scene.does(seat, "say", say(4, json!({"pass": true})));
    }
    let tires = told_to(&["Ilse"], narration("Your arms give out."));
    resolves(scene, 4, "Ilse", &[tires]);
    hidden_and_slipped_away(scene);
}

/// The rest of that scene. In beat 5 Garrow is back at the landing, where Maren hides from
/// Ilse, and he slips away from Ilse to the mill as her attempt is resolved. In beat 6 Ilse
/// whispers to him, and notices then that he is gone. In beat 7 she believes that she is alone
/// until Maren speaks. In beat 8 he looks in and slips away from both, and Maren sees Ilse
/// whisper to him.
fn hidden_and_slipped_away(scene: &mut Scene) {
    let say = |beat: u64, mut say: Value| {
        say["beat"] = json!(beat);
        say
    };
    let pass = || json!({"pass": true});
    scene.opens_with(
        5,
        &[goes(&["Garrow"], LANDING), hides(&["Maren"], &["Ilse"])],
    );
    let creeps = json!({"words": "Hush.", "to": "Garrow", "attempt": "Creep to the raft.",
        "hidden": "Reach for the axe."});
    scene.does("maren", "say", say(5, creeps));
    let looks = json!({"words": "Where is she?", "attempt": "Look under the tarp."});
    scene.does("ilse", "say", say(5, looks));
    let whisper = json!({"words": "Stay down.", "to": "Maren", "pass": true});
    scene.does("garrow", "say", say(5, whisper));
    let dips = told_to(&["Garrow", "Maren"], narration("The raft dips."));
    resolves(scene, 5, "Maren", &[dips, landing("A splash.")]);
    let slips = unnoticed(&["Ilse"], goes(&["Garrow"], MILL));
    resolves(scene, 5, "Ilse", &[slips, landing("Only rope.")]);

    scene.opens_with(6, &[]);
    let asks = json!({"words": "Hear that?", "to": "Garrow", "attempt": "Strike a match."});
    scene.does("ilse", "say", say(6, asks));
    let bars = json!({"words": "Dark.", "attempt": "Bar the door."});
    scene.does("garrow", "say", say(6, bars));
    scene.does("maren", "say", say(6, pass()));
    let gone = [
        notices(&["Ilse"], &["Garrow"]),
        told_to(&["Ilse"], narration("Nobody answers.")),
    ];
    resolves(scene, 6, "Ilse", &gone);
    resolves(scene, 6, "Garrow", &[mill("The bar drops.")]);

    scene.opens_with(7, &[]);
    scene.does("ilse", "say", say(7, json!({"attempt": "Cut the rope."})));
    let leaps = json!({"words": "Don't.", "attempt": "Grab the knife."});
    scene.does("maren", "say", say(7, leaps));
    scene.does("garrow", "say", say(7, pass()));
    let sees = told_to(&["Maren"], narration("She saws at the rope."));
    resolves(scene, 7, "Ilse", &[sees, landing("It holds.")]);
    resolves(scene, 7, "Maren", &[landing("You both hold it.")]);

    let slips = unnoticed(&["Ilse", "Maren"], goes(&["Garrow"], MILL));
    scene.opens_with(
        8,
        &[
            goes(&["Garrow"], LANDING),
            landing("Garrow looks in."),
            slips,
        ],
    );
    let whisper = json!({"words": "Stay close.", "to": "Garrow", "pass": true});
    scene.does("ilse", "say", say(8, whisper));
    for seat in ["garrow", "maren"] {
        scene.does(seat, "say", say(8, pass()));
    }
}

#[test]
fn each_seat_is_told_what_reaches_its_character_together_and_apart_and_nothing_else() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    together_and_apart(&mut scene);

    let ilse = [
        "- opening:  @ At the landing",
        "- narration: Rain on the river.",
        "Odile Fenn speech: Mind the ropes.",
        "Ilse Varrow words: Hold it steady.",
        "Ilse Varrow attempt: Untie the raft.",
        "Garrow Teague whispering:  > Maren Esk",
        "Maren Esk words: Leave it.",
        "Maren Esk attempt: Walk up to the mill.",
        "- clarification: By hand? > you of Ilse Varrow",
        "Ilse Varrow clarified: With a knife. > the GM",
        "- check: The raft goes. > you of Ilse Varrow",
        "Ilse Varrow roll:  > the GM of Ilse Varrow",
        "- outcome:  of Ilse Varrow",
        "- narration: The knot parts. of Ilse Varrow",
        "- outcome:  of Maren Esk",
        "- narration: Maren walks up the path. of Maren Esk",
        "- narration: The rain closes behind her. of Maren Esk",
        "- opening:  @ At the landing",
        "- narration: The raft drifts.",
        "Ilse Varrow whisper: She is slow. > Garrow Teague",
        "Ilse Varrow pass:  > the GM",
        "Garrow Teague words: I'll swim.",
        "Garrow Teague attempt: Swim to the raft.",
        "- narration: A light wakes in the mill.",
        "- opening:  @ At the landing",
        "Ilse Varrow words: Hello?",
        "Ilse Varrow attempt: Whistle.",
        "- outcome:  of Ilse Varrow",
        "- narration: An echo. of Ilse Varrow",
        "- opening:  @ At the landing",
        "Ilse Varrow attempt: Haul the rope.",
        "- outcome:  of Ilse Varrow",
        // Maren is beside her, and is not told it.
        "- narration: Your arms give out. of Ilse Varrow ! only you",
        // Nothing of Maren, who hides from her, until she is told of a splash.
        "- opening:  @ At the landing",
        "Ilse Varrow words: Where is she?",
        "Ilse Varrow attempt: Look under the tarp.",
        "- narration: A splash.",
        "- outcome:  of Ilse Varrow",
        "- narration: Only rope. of Ilse Varrow",
        "- opening:  @ At the landing",
        "Ilse Varrow whisper: Hear that? > Garrow Teague",
        "Ilse Varrow attempt: Strike a match.",
        "- outcome:  of Ilse Varrow",
        // She believes now that nobody is there who could miss it.
        "- narration: Nobody answers. of Ilse Varrow",
        "- opening:  @ At the landing",
        "Ilse Varrow attempt: Cut the rope.",
        "Maren Esk words: Don't.",
        "Maren Esk attempt: Grab the knife.",
        "- outcome:  of Ilse Varrow",
        "- narration: It holds. of Ilse Varrow",
        "- outcome:  of Maren Esk",
        "- narration: You both hold it. of Maren Esk",
        "- opening:  @ At the landing",
        "- narration: Garrow looks in.",
        "Ilse Varrow whisper: Stay close. > Garrow Teague",
        "Ilse Varrow pass:  > the GM",
    ];
    let garrow = [
        "- opening:  @ At the landing",
        "- narration: Rain on the river.",
        "Odile Fenn speech: Mind the ropes.",
        "Ilse Varrow words: Hold it steady.",
        "Ilse Varrow attempt: Untie the raft.",
        "Garrow Teague whisper: She drinks. > Maren Esk",
        "Garrow Teague pass:  > the GM",
        "Maren Esk words: Leave it.",
        "Maren Esk attempt: Walk up to the mill.",
        "- outcome:  of Ilse Varrow",
        "- narration: The knot parts. of Ilse Varrow",
        // Told to him alone, it does not say whose attempt it followed.
        "- narration: Your purse is lighter. ! only you",
        "- outcome:  of Maren Esk",
        "- narration: Maren walks up the path. of Maren Esk",
        "- narration: The rain closes behind her. of Maren Esk",
        "- opening:  @ At the landing",
        "- narration: The raft drifts.",
        "Ilse Varrow whisper: She is slow. > you",
        "Garrow Teague words: I'll swim.",
        "Garrow Teague attempt: Swim to the raft.",
        "- narration: A light wakes in the mill.",
        "- clarification: In boots? > you of Garrow Teague",
        "Garrow Teague withdrawal: Swim to the raft. > the GM",
        "- opening:  @ In the mill",
        "Garrow Teague words: There you are.",
        "Garrow Teague pass:  > the GM",
        "- opening:  @ In the mill",
        "Garrow Teague pass:  > the GM",
        "- opening:  @ At the landing",
        "Maren Esk whisper: Hush. > you",
        "Maren Esk attempt: Creep to the raft.",
        "Ilse Varrow words: Where is she?",
        "Ilse Varrow attempt: Look under the tarp.",
        "Garrow Teague whisper: Stay down. > Maren Esk",
        "Garrow Teague pass:  > the GM",
        "- narration: The raft dips. ! only you and Maren Esk",
        "- outcome:  of Maren Esk",
        "- narration: A splash. of Maren Esk",
        // He saw Ilse's attempt begin, and has gone before what followed was told there.
        "- opening:  @ In the mill",
        "Garrow Teague words: Dark.",
        "Garrow Teague attempt: Bar the door.",
        "- outcome:  of Garrow Teague",
        "- narration: The bar drops. of Garrow Teague",
        "- opening:  @ In the mill",
        "Garrow Teague pass:  > the GM",
        "- opening:  @ In the mill",
        "- narration: Garrow looks in.",
        "Garrow Teague pass:  > the GM",
    ];
    let maren = [
        "- opening:  @ At the landing",
        "- narration: Rain on the river.",
        "Odile Fenn speech: Mind the ropes.",
        "- narration: The mule's eye is dull. ! only you",
        "Ilse Varrow words: Hold it steady.",
        "Ilse Varrow attempt: Untie the raft.",
        "Garrow Teague whisper: She drinks. > you",
        "Maren Esk question: Is it sick? > the GM",
        "- answer: It is tired. > you",
        "Maren Esk words: Leave it.",
        "Maren Esk attempt: Walk up to the mill.",
        "- outcome:  of Ilse Varrow",
        "- narration: The knot parts. of Ilse Varrow",
        "- outcome:  of Maren Esk",
        "- narration: Maren walks up the path. of Maren Esk",
        "- narration: The mill is dark. of Maren Esk",
        "- opening:  @ In the mill",
        "Maren Esk words: Anyone?",
        "Maren Esk attempt: Light a lamp.",
        "- outcome:  of Maren Esk",
        "- narration: The lamp catches. of Maren Esk",
        "- opening:  @ In the mill",
        "Garrow Teague words: There you are.",
        "Maren Esk pass:  > the GM",
        "- narration: An echo.",
        "- opening:  @ At the landing",
        "Ilse Varrow attempt: Haul the rope.",
        "Maren Esk pass:  > the GM",
        "- opening:  @ At the landing",
        "Maren Esk whisper: Hush. > Garrow Teague",
        "Maren Esk attempt: Creep to the raft.",
        "Maren Esk hidden: Reach for the axe. > the GM",
        "Ilse Varrow words: Where is she?",
        "Ilse Varrow attempt: Look under the tarp.",
        "Garrow Teague whisper: Stay down. > you",
        "- outcome:  of Maren Esk",
        // In hiding, she is not told who else there notices it.
        "- narration: The raft dips. of Maren Esk ! not everyone",
        "- narration: A splash. of Maren Esk",
        "- outcome:  of Ilse Varrow",
        "- narration: Only rope. of Ilse Varrow",
        // She knows that Garrow has gone, so she sees nobody whisper to him.
        "- opening:  @ At the landing",
        "Ilse Varrow attempt: Strike a match.",
        "Maren Esk pass:  > the GM",
        "- opening:  @ At the landing",
        "Maren Esk words: Don't.",
        "Maren Esk attempt: Grab the knife.",
        "- narration: She saws at the rope. ! only you",
        "- narration: It holds.",
        "- outcome:  of Maren Esk",
        "- narration: You both hold it. of Maren Esk",
        "- opening:  @ At the landing",
        "- narration: Garrow looks in.",
        "Ilse Varrow whispering:  > Garrow Teague",
        "Maren Esk pass:  > the GM",
    ];
    let gm = [
        "- opening:  @ At the landing Ilse Varrow, Garrow Teague, Maren Esk",
        "Ilse Varrow goes:  @ At the landing",
        "Garrow Teague goes:  @ At the landing",
        "Maren Esk goes:  @ At the landing",
        "- narration: Rain on the river. @ At the landing",
        "Odile Fenn speech: Mind the ropes. @ At the landing",
        "- narration: The mule's eye is dull. > Maren Esk",
        "Ilse Varrow words: Hold it steady. @ At the landing",
        "Ilse Varrow attempt: Untie the raft. @ At the landing",
        "Garrow Teague whisper: She drinks. > Maren Esk @ At the landing",
        "Garrow Teague whispering:  > Maren Esk @ At the landing seen by Ilse Varrow",
        "Garrow Teague pass:  > you",
        "Maren Esk question: Is it sick? > you",
        "- answer: It is tired. > Maren Esk",
        "Maren Esk words: Leave it. @ At the landing",
        "Maren Esk attempt: Walk up to the mill. @ At the landing",
        "- clarification: By hand? > Ilse Varrow of Ilse Varrow",
        "Ilse Varrow clarified: With a knife. > you",
        "- check: The raft goes. > Ilse Varrow of Ilse Varrow",
        "Ilse Varrow roll:  > you of Ilse Varrow",
        "- outcome:  of Ilse Varrow",
        "- narration: The knot parts. of Ilse Varrow @ At the landing",
        "- narration: Your purse is lighter. > Garrow Teague of Ilse Varrow",
        "- outcome:  of Maren Esk",
        "- narration: Maren walks up the path. of Maren Esk @ At the landing",
        "Maren Esk goes:  of Maren Esk @ In the mill",
        "- narration: The rain closes behind her. of Maren Esk @ At the landing",
        "- narration: The mill is dark. of Maren Esk @ In the mill",
        "- opening:  @ At the landing Ilse Varrow, Garrow Teague @ In the mill Maren Esk",
        "- narration: The raft drifts. @ At the landing",
        "Maren Esk words: Anyone? @ In the mill",
        "Maren Esk attempt: Light a lamp. @ In the mill",
        "Ilse Varrow whisper: She is slow. > Garrow Teague @ At the landing",
        "Ilse Varrow pass:  > you",
        "Garrow Teague words: I'll swim. @ At the landing",
        "Garrow Teague attempt: Swim to the raft. @ At the landing",
        "- outcome:  of Maren Esk",
        "- narration: The lamp catches. of Maren Esk @ In the mill",
        "- narration: A light wakes in the mill. of Maren Esk @ At the landing",
        "- clarification: In boots? > Garrow Teague of Garrow Teague",
        "Garrow Teague withdrawal: Swim to the raft. > you",
        "- opening:  @ At the landing Ilse Varrow @ In the mill Garrow Teague, Maren Esk",
        "Garrow Teague goes:  @ In the mill",
        "Garrow Teague words: There you are. @ In the mill",
        "Garrow Teague pass:  > you",
        "Ilse Varrow words: Hello? @ At the landing",
        "Ilse Varrow attempt: Whistle. @ At the landing",
        "Maren Esk pass:  > you",
        "- outcome:  of Ilse Varrow",
        "Maren Esk goes:  of Ilse Varrow @ At the landing",
        "- narration: An echo. of Ilse Varrow @ At the landing",
        "- opening:  @ At the landing Ilse Varrow, Maren Esk @ In the mill Garrow Teague",
        "Ilse Varrow attempt: Haul the rope. @ At the landing",
        "Garrow Teague pass:  > you",
        "Maren Esk pass:  > you",
        "- outcome:  of Ilse Varrow",
        "- narration: Your arms give out. > Ilse Varrow of Ilse Varrow",
        "- opening:  @ At the landing Ilse Varrow, Garrow Teague, Maren Esk",
        "Garrow Teague goes:  @ At the landing",
        "Maren Esk hides:  @ At the landing unnoticed by Ilse Varrow",
        // Ilse does not know that Maren is there to whisper, nor that anybody whispers to her.
        "Maren Esk whisper: Hush. > Garrow Teague @ At the landing",
        "Maren Esk attempt: Creep to the raft. @ At the landing missed by Ilse Varrow",
        "Maren Esk hidden: Reach for the axe. > you",
        "Ilse Varrow words: Where is she? @ At the landing",
        "Ilse Varrow attempt: Look under the tarp. @ At the landing",
        "Garrow Teague whisper: Stay down. > Maren Esk @ At the landing",
        "Garrow Teague pass:  > you",
        "- outcome:  of Maren Esk",
        "- narration: The raft dips. > Garrow Teague and Maren Esk of Maren Esk",
        "- narration: A splash. of Maren Esk @ At the landing",
        "- outcome:  of Ilse Varrow",
        "Garrow Teague goes:  of Ilse Varrow @ In the mill unnoticed by Ilse Varrow",
        "- narration: Only rope. of Ilse Varrow @ At the landing",
        "- opening:  @ At the landing Ilse Varrow, Maren Esk @ In the mill Garrow Teague",
        "Ilse Varrow whisper: Hear that? > Garrow Teague @ At the landing unheard",
        "Ilse Varrow attempt: Strike a match. @ At the landing",
        "Garrow Teague words: Dark. @ In the mill",
        "Garrow Teague attempt: Bar the door. @ In the mill",
        "Maren Esk pass:  > you",
        "- outcome:  of Ilse Varrow",
        "Ilse Varrow notices:  > Garrow Teague of Ilse Varrow",
        "- narration: Nobody answers. > Ilse Varrow of Ilse Varrow",
        "- outcome:  of Garrow Teague",
        "- narration: The bar drops. of Garrow Teague @ In the mill",
        "- opening:  @ At the landing Ilse Varrow, Maren Esk @ In the mill Garrow Teague",
        "Ilse Varrow attempt: Cut the rope. @ At the landing missed by Maren Esk",
        "Maren Esk words: Don't. @ At the landing",
        "Maren Esk attempt: Grab the knife. @ At the landing",
        "Garrow Teague pass:  > you",
        "- outcome:  of Ilse Varrow",
        "- narration: She saws at the rope. > Maren Esk of Ilse Varrow",
        "- narration: It holds. of Ilse Varrow @ At the landing",
        "- outcome:  of Maren Esk",
        "- narration: You both hold it. of Maren Esk @ At the landing",
        "- opening:  @ At the landing Ilse Varrow, Maren Esk @ In the mill Garrow Teague",
        "Garrow Teague goes:  @ At the landing",
        "- narration: Garrow looks in. @ At the landing",
        "Garrow Teague goes:  @ In the mill unnoticed by Ilse Varrow unnoticed by Maren Esk",
        "Ilse Varrow whisper: Stay close. > Garrow Teague @ At the landing unheard",
        "Ilse Varrow whispering:  > Garrow Teague @ At the landing seen by Maren Esk",
        "Ilse Varrow pass:  > you",
        "Garrow Teague pass:  > you",
        "Maren Esk pass:  > you",
    ];
    let expected: [(&str, &[&str]); 4] = [
        ("ilse", &ilse),
        ("garrow", &garrow),
        ("maren", &maren),
        ("gm", &gm),
    ];
    for (seat, expected) in expected {
        assert_eq!(told(&scene.view(seat)), expected, "{seat}");
    }
    // Only those beside Garrow saw begin the attempt he withdrew.
    let gm = scene.view("gm");
    let withdrawn = gm["history"].as_array().unwrap().iter();
    let mut withdrawn = withdrawn.filter(|entry| entry["kind"] == "withdrawal");
    assert_eq!(
        withdrawn.next().unwrap()["saw_it_begin"],
        json!(["Ilse Varrow"])
    );

    // Another table on the same store, and each seat's next controller, find the same.
    let before = SEATS.map(|seat| scene.view(seat));
    drop(scene);
    let mut scene = Scene::new(&store, SUCCEEDS);
    assert_eq!(SEATS.map(|seat| scene.view(seat)), before);
}

/// What happens before beat 2 opens in a case of the test below, and what it opens with.
struct Opens {
    what: &'static str,
    /// What follows Garrow's attempt in beat 1.
    before: Vec<Value>,
    with: Vec<Value>,
    /// Whether Ilse is shown that beat 2 brought her nothing new.
    unchanged: bool,
}

#[test]
fn a_beat_that_opens_says_that_nothing_is_new_only_to_whom_nothing_is() {
    let opens = |what, before: &[Value], with: &[Value], unchanged| Opens {
        what,
        before: before.to_vec(),
        with: with.to_vec(),
        unchanged,
    };
    let still = || vec![landing("The bar holds.")];
    let garrow = |words: &str| told_to(&["Garrow"], narration(words));
    let slips = || unnoticed(&["Ilse"], goes(&["Garrow"], MILL));
    let walks = || goes(&["Garrow"], MILL);
    for case in [
        opens("Nothing", &still(), &[], true),
        opens(
            "She is told something",
            &still(),
            &[landing("Hail.")],
            false,
        ),
        opens("Another is", &still(), &[garrow("Your boot leaks.")], true),
        opens("She goes", &still(), &[goes(&["Ilse"], MILL)], false),
        opens("A companion goes", &still(), &[walks()], false),
        opens("One slips away", &still(), &[slips()], true),
        opens(
            "One hides from her",
            &still(),
            &[hides(&["Maren"], &["Ilse"])],
            false,
        ),
        opens(
            "She notices that one has gone",
            &[slips(), garrow("Dust.")],
            &[notices(&["Ilse"], &["Garrow"])],
            false,
        ),
        opens(
            "One comes back whom she never missed",
            &[slips(), garrow("Dust.")],
            &[goes(&["Garrow"], LANDING)],
            true,
        ),
        // The beat before told her that he went, or it did not.
        opens(
            "One went as she was told",
            &[landing("He walks off."), walks(), garrow("Dust.")],
            &[],
            true,
        ),
        opens(
            "One went without a word to her",
            &[walks(), garrow("Dust.")],
            &[],
            false,
        ),
    ] {
        let (_dir, store) = store();
        let mut scene = Scene::new(&store, SUCCEEDS);
        scene.opens_with(1, &[goes(&EVERYONE, LANDING), landing("Rain.")]);
        scene.does(
            "garrow",
            "say",
            json!({"beat": 1, "attempt": "Try the bar."}),
        );
        for seat in ["ilse", "maren"] {
            scene.does(seat, "say", json!({"beat": 1, "pass": true}));
        }
        resolves(&mut scene, 1, "Garrow", &case.before);
        scene.opens_with(2, &case.with);
        let opened = |view: &Value| -> Vec<Value> {
            let history = view["history"].as_array().unwrap().iter();
            let opened = history.filter(|entry| entry["kind"] == "opening");
            opened.map(|entry| entry["unchanged"].clone()).collect()
        };
        let second = if case.unchanged {
            json!(true)
        } else {
            Value::Null
        };
        assert_eq!(
            opened(&scene.view("ilse")),
            [Value::Null, second],
            "{}",
            case.what
        );
        // The GM is told what happened, and never that nothing did.
        let gm = opened(&scene.view("gm"));
        assert_eq!(gm, [Value::Null, Value::Null], "{}", case.what);
    }
}

const BANK: &str = "On the bank";

/// Garrow's words, or some of them, as the GM gives them to be heard at the landing.
fn shouted(words: &str) -> Value {
    heard("up the bank", told_in(LANDING, speech("Garrow", words)))
}

/// The scene whose every seat's history is written out below: what some of those in a place
/// notice, what is heard from another place, and what follows an attempt. Garrow goes from the
/// landing up the bank in beat 1, and is heard from there in beats 2 and 3.
fn noticed_and_heard(scene: &mut Scene, again: impl Fn() -> Scene) {
    let pair = ["Ilse", "Garrow"];
    scene.opens_with(
        1,
        &[
            goes(&EVERYONE, LANDING),
            landing("Rain."),
            told_to(&pair, narration("A coil under his coat.")),
            told_to(&EVERYONE, narration("It is cold.")),
            told_to(&["Maren"], speech("Odile Fenn", "Psst.")),
        ],
    );
    let say = |beat: u64, mut say: Value| {
        say["beat"] = json!(beat);
        say
    };
    let climbs = json!({"words": "Hold the rope.", "attempt": "Walk up the bank."});
    scene.does("garrow", "say", say(1, climbs));
    scene.does(
        "ilse",
        "say",
        say(1, json!({"attempt": "Count the silver."})),
    );
    scene.does("maren", "say", say(1, json!({"pass": true})));
    resolves(
        scene,
        1,
        "Garrow",
        &[
            told_to(&["Maren"], narration("Your purse is gone.")),
            landing("He climbs."),
            goes(&["Garrow"], BANK),
            told_in(BANK, narration("Riders below.")),
            told_to(&pair, narration("A horn.")),
            told_to(&["Garrow"], narration("Your knee aches.")),
        ],
    );
    resolves(
        scene,
        1,
        "Ilse",
        &[
            heard("the far shore", landing("A bell.")),
            landing("Two coins short."),
        ],
    );

    scene.opens_with(2, &[]);
    let riders = "Riders! Two, with a lamp. It's the reeve\u{2019}s men!";
    let shouts = json!({"words": riders, "attempt": "Lie flat."});
    scene.does("garrow", "say", say(2, shouts));
    for seat in ["ilse", "maren"] {
        scene.does(seat, "say", say(2, json!({"pass": true})));
    }
    // What he said is there also for a table that starts again.
    *scene = again();
    resolves(
        scene,
        2,
        "Garrow",
        &[
            told_in(BANK, narration("They pass.")),
            shouted("\u{201c}\u{2026}two, with a LAMP\u{2026}\u{201d}"),
        ],
    );
    scene.opens_with(
        3,
        &[
            heard(
                "from  up the bank",
                told_to(&["Ilse"], speech("garrow teague", "The reeve's men")),
            ),
            heard("the road", told_to(&["Maren"], narration("Hooves."))),
            heard("the road", landing("A shout.")),
        ],
    );
}

#[test]
fn what_some_notice_what_is_heard_and_what_follows_an_attempt_is_marked_for_those_it_may_be() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    noticed_and_heard(&mut scene, || Scene::new(&store, SUCCEEDS));

    let ilse = [
        "- opening:  @ At the landing",
        "- narration: Rain.",
        "- narration: A coil under his coat. ! only you and Garrow Teague",
        "- narration: It is cold.",
        "Garrow Teague words: Hold the rope.",
        "Garrow Teague attempt: Walk up the bank.",
        "Ilse Varrow attempt: Count the silver.",
        "- outcome:  of Garrow Teague",
        "- narration: He climbs. of Garrow Teague",
        // Garrow is told it too, and is not there any more.
        "- narration: A horn. ! only you",
        "- outcome:  of Ilse Varrow",
        "- narration: A bell. of Ilse Varrow ~ the far shore",
        "- narration: Two coins short. of Ilse Varrow",
        "- opening:  @ At the landing",
        "Ilse Varrow pass:  > the GM",
        "Garrow Teague speech: Two, with a lamp. ~ up the bank",
        "- opening:  @ At the landing",
        "Garrow Teague speech: the reeve\u{2019}s men! ~ up the bank ! only you",
        "- narration: A shout. ~ the road",
    ];
    let garrow = [
        "- opening:  @ At the landing",
        "- narration: Rain.",
        "- narration: A coil under his coat. ! only you and Ilse Varrow",
        "- narration: It is cold.",
        "Garrow Teague words: Hold the rope.",
        "Garrow Teague attempt: Walk up the bank.",
        "Ilse Varrow attempt: Count the silver.",
        "- outcome:  of Garrow Teague",
        "- narration: He climbs. of Garrow Teague",
        "- narration: Riders below. of Garrow Teague",
        // Nobody is beside him, so nobody there misses it.
        "- narration: A horn. of Garrow Teague",
        "- narration: Your knee aches. of Garrow Teague",
        "- opening:  @ On the bank",
        "Garrow Teague words: Riders! Two, with a lamp. It's the reeve\u{2019}s men!",
        "Garrow Teague attempt: Lie flat.",
        "- outcome:  of Garrow Teague",
        "- narration: They pass. of Garrow Teague",
        "- opening:  @ On the bank",
    ];
    let maren = [
        "- opening:  @ At the landing",
        "- narration: Rain.",
        "- narration: It is cold.",
        "Odile Fenn speech: Psst. ! only you",
        "Garrow Teague words: Hold the rope.",
        "Garrow Teague attempt: Walk up the bank.",
        "Ilse Varrow attempt: Count the silver.",
        "Maren Esk pass:  > the GM",
        // The GM told her of the purse first. It says nothing of whose attempt it followed,
        // and does not stand under what says so.
        "- narration: Your purse is gone. ! only you",
        "- outcome:  of Garrow Teague",
        "- narration: He climbs. of Garrow Teague",
        "- narration: A bell. ~ the far shore",
        "- outcome:  of Ilse Varrow",
        "- narration: Two coins short. of Ilse Varrow",
        "- opening:  @ At the landing",
        "Maren Esk pass:  > the GM",
        "Garrow Teague speech: Two, with a lamp. ~ up the bank",
        "- opening:  @ At the landing",
        "- narration: Hooves. ~ the road ! only you",
        "- narration: A shout. ~ the road",
    ];
    let expected: [(&str, &[&str]); 3] = [("ilse", &ilse), ("garrow", &garrow), ("maren", &maren)];
    for (seat, expected) in expected {
        assert_eq!(told(&scene.view(seat)), expected, "{seat}");
    }

    // The owner's report has each mark, and says who alone was told what.
    drop(scene);
    let report = sitting::report(&store, &FREE_PLAY, None).unwrap();
    for line in [
        "    To Ilse Varrow and Garrow Teague alone: A coil under his coat.",
        "    What follows Garrow Teague's attempt:",
        "    [At the landing] Heard from the far shore: A bell.",
        "    [At the landing] Garrow Teague, heard from up the bank: \"Two, with a lamp.\"",
        "    Garrow Teague, heard from up the bank by Ilse Varrow alone: \"the reeve\u{2019}s men!\"",
        "    To Maren Esk alone, heard from the road: Hooves.",
    ] {
        let held = report.lines().any(|held| held == line);
        assert!(held, "{line:?} in:\n{report}");
    }
}

#[test]
fn a_player_character_is_quoted_only_in_words_they_said_in_the_beat_resolved_or_just_closed() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    let place = [goes(&EVERYONE, LANDING), landing("Rain.")];
    let refused = |scene: &mut Scene, op: &str, beat: u64, part: Value, says: &[&str]| {
        let arguments = if op == "resolve" {
            outcome(beat, "Garrow", &[landing("Mud."), part])
        } else {
            opening(beat, &[&place[..], &[part]].concat())
        };
        refuses(scene, op, arguments, says);
    };
    let not_yours = "Garrow Teague is a PC: only their player says what they say.";
    let nothing = [not_yours, "They have said nothing"];
    refused(&mut scene, "open_beat", 1, shouted("Riders!"), &nothing);
    scene.opens_with(1, &place);
    let garrow = json!({"beat": 1, "words": "Riders! Two of them.", "attempt": "Run."});
    scene.does("garrow", "say", garrow);
    let ilse = json!({"beat": 1, "words": "Where?", "to": "Maren", "pass": true});
    scene.does("ilse", "say", ilse);
    scene.does("maren", "say", json!({"beat": 1, "pass": true}));

    // Words nobody said, words another said, words put together, part of a word, and none.
    let said = "What they said in beat 1: \"Riders! Two of them.\"";
    for words in ["Run!", "Where?", "Riders of them", "Rider", "\u{2026}!"] {
        refused(&mut scene, "resolve", 1, shouted(words), &[not_yours, said]);
    }
    let silent = heard("the landing", told_in(LANDING, speech("Maren", "Hm.")));
    let hers = [
        "Maren Esk is a PC: only their player says what they say.",
        "They have said nothing in beat 1.",
    ];
    refused(&mut scene, "resolve", 1, silent, &hers);
    // The words stand in front of nobody they were not said to: they come from somewhere.
    let from_nowhere = told_in(LANDING, speech("Garrow", "Riders!"));
    let from = [not_yours, "say in `from` where they are heard from"];
    refused(&mut scene, "resolve", 1, from_nowhere, &from);
    refused(
        &mut scene,
        "resolve",
        1,
        heard("  ", told_in(LANDING, speech("Garrow", "Riders!"))),
        &from,
    );

    scene.does(
        "gm",
        "resolve",
        outcome(1, "Garrow", &[landing("Mud."), shouted("riders")]),
    );
    // The beat just closed is quoted as the next opens, and not after that one closes.
    scene.opens_with(2, &[shouted("Two of them")]);
    let whisper = json!({"beat": 2, "words": "Come away.", "to": "Maren", "pass": true});
    scene.does("ilse", "say", whisper);
    for seat in ["garrow", "maren"] {
        scene.does(seat, "say", json!({"beat": 2, "pass": true}));
    }
    drop(scene);
    let mut scene = Scene::new(&store, SUCCEEDS);
    refused(&mut scene, "open_beat", 3, shouted("Riders!"), &nothing);
    // What a character whispered they said too, also to a table that starts again.
    let whispered = told_in(LANDING, speech("Ilse", "come away"));
    scene.opens_with(3, &[heard("the trees", whispered)]);
    let heard: Vec<String> = told(&scene.view("maren"))
        .into_iter()
        .filter(|told| told.contains(" ~ "))
        .collect();
    assert_eq!(
        heard,
        [
            "Garrow Teague speech: Riders! ~ up the bank",
            "Garrow Teague speech: Two of them. ~ up the bank",
            "Ilse Varrow speech: Come away. ~ the trees",
        ]
    );
}

#[test]
fn the_owners_report_shows_who_is_where_and_which_place_each_thing_was_told_said_or_attempted_in() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    together_and_apart(&mut scene);
    drop(scene);
    let report = sitting::report(&store, &FREE_PLAY, None).unwrap();

    for line in [
        "Beat 1, opened with narration:",
        "    Beat 1 opens. The places: \"At the landing\", with Ilse Varrow, Garrow Teague and \
         Maren Esk.",
        "    To Maren Esk alone: The mule's eye is dull.",
        "    [At the landing] Ilse Varrow attempts: Untie the raft.",
        "    [At the landing] Garrow Teague whispers to Maren Esk: \"She drinks.\"",
        "    [At the landing] Ilse Varrow can see that Garrow Teague whispers to Maren Esk.",
        "    [At the landing] Maren walks up the path.",
        "    Maren Esk goes to \"In the mill\".",
        "    [In the mill] The mill is dark.",
        "    Beat 2 opens. The places: \"At the landing\", with Ilse Varrow and Garrow Teague; \
         \"In the mill\", with Maren Esk.",
        "Beat 3, opened without narration:",
        "    [In the mill] Garrow Teague: \"There you are.\"",
        "    [At the landing] Maren Esk hides, unnoticed by Ilse Varrow.",
        "    [At the landing] Maren Esk attempts: Creep to the raft. (Ilse Varrow is there and is \
         not shown it: tell them what they perceive of it.)",
        "    Garrow Teague goes to \"In the mill\", unnoticed by Ilse Varrow.",
        "    [At the landing] Ilse Varrow whispers to Garrow Teague: \"Hear that?\" (Garrow \
         Teague is not there, and does not hear it: tell Ilse Varrow what they notice.)",
        "    Ilse Varrow notices that Garrow Teague is not with them.",
        "    Garrow Teague goes to \"In the mill\", unnoticed by Ilse Varrow and Maren Esk.",
    ] {
        let held = report.lines().any(|held| held == line);
        assert!(held, "{line:?} in:\n{report}");
    }
}

/// Beat 1 with Ilse and Garrow at the landing and Maren alone in the mill, up to the last say:
/// Ilse attempts something in both parts, Garrow something hidden alone, and Maren `hers`. What
/// each was answered.
fn in_two_parts(scene: &mut Scene, hers: Value) -> [String; 3] {
    let parts = [
        goes(&["Ilse", "Garrow"], LANDING),
        goes(&["Maren"], MILL),
        landing("Rain."),
        mill("Dust."),
    ];
    scene.opens_with(1, &parts);
    let ilse = json!({"beat": 1, "words": "Well met.", "attempt": "Walk up to the ferryman.",
        "hidden": "Keep a hand on the silver."});
    let mut hers = hers;
    hers["beat"] = json!(1);
    [
        ("ilse", ilse),
        ("garrow", json!({"beat": 1, "hidden": "Palm the key."})),
        ("maren", hers),
    ]
    .map(|(seat, say)| scene.does(seat, "say", say))
}

#[test]
fn the_visible_part_of_an_attempt_reaches_the_place_and_the_hidden_part_its_player_and_the_gm() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    let [ilse, garrow, maren] = in_two_parts(&mut scene, json!({"hidden": "Search the sacks."}));

    assert_eq!(
        ilse,
        "Said in beat 1. Your words were heard by Garrow Teague and the GM. Your attempt is \
         seen by Garrow Teague and the GM. Only the GM is told its hidden part."
    );
    assert_eq!(
        garrow,
        "Said in beat 1. Only the GM is told what you attempt."
    );
    assert_eq!(maren, "Said in beat 1. Only the GM sees your attempt.");
    let expected: [(&str, &[&str]); 4] = [
        (
            "ilse",
            &[
                "- opening:  @ At the landing",
                "- narration: Rain.",
                "Ilse Varrow words: Well met.",
                "Ilse Varrow attempt: Walk up to the ferryman.",
                "Ilse Varrow hidden: Keep a hand on the silver. > the GM",
            ],
        ),
        (
            "garrow",
            &[
                "- opening:  @ At the landing",
                "- narration: Rain.",
                "Ilse Varrow words: Well met.",
                "Ilse Varrow attempt: Walk up to the ferryman.",
                "Garrow Teague hidden: Palm the key. > the GM",
            ],
        ),
        (
            // Nobody is there to be kept from it: her player is shown an attempt.
            "maren",
            &[
                "- opening:  @ In the mill",
                "- narration: Dust.",
                "Maren Esk attempt: Search the sacks.",
            ],
        ),
        (
            "gm",
            &[
                "- opening:  @ At the landing Ilse Varrow, Garrow Teague @ In the mill Maren Esk",
                "Ilse Varrow goes:  @ At the landing",
                "Garrow Teague goes:  @ At the landing",
                "Maren Esk goes:  @ In the mill",
                "- narration: Rain. @ At the landing",
                "- narration: Dust. @ In the mill",
                "Ilse Varrow words: Well met. @ At the landing",
                "Ilse Varrow attempt: Walk up to the ferryman. @ At the landing",
                "Ilse Varrow hidden: Keep a hand on the silver. > you",
                "Garrow Teague hidden: Palm the key. > you",
                "Maren Esk attempt: Search the sacks. @ In the mill",
            ],
        ),
    ];
    for (seat, expected) in expected {
        assert_eq!(told(&scene.view(seat)), expected, "{seat}");
    }
    // Each player is shown their own attempt whole, and the GM all three.
    let attempts = [
        json!({"by": "Ilse Varrow", "attempt": "Walk up to the ferryman.",
            "hidden": "Keep a hand on the silver.", "resolved": false}),
        json!({"by": "Garrow Teague", "hidden": "Palm the key.", "resolved": false}),
        json!({"by": "Maren Esk", "attempt": "Search the sacks.", "resolved": false}),
    ];
    for (seat, own) in ["ilse", "garrow", "maren"].iter().zip(&attempts) {
        assert_eq!(scene.view(seat)["beat"]["attempt"], *own, "{seat}");
    }
    let gm = scene.view("gm");
    assert_eq!(gm["beat"]["attempts"], json!(attempts));
    assert_eq!(
        gm["pending"]["question"],
        "Resolve Ilse Varrow's attempt in beat 1: Walk up to the ferryman. (hidden part: Keep a \
         hand on the silver.)"
    );

    // Each seat's next controller, and another table on the same store, find the same.
    let before = SEATS.map(|seat| scene.view(seat));
    for seat in SEATS {
        scene.hands_over(seat);
    }
    assert_eq!(SEATS.map(|seat| scene.view(seat)), before);
    drop(scene);
    let mut scene = Scene::new(&store, SUCCEEDS);
    assert_eq!(SEATS.map(|seat| scene.view(seat)), before);

    // The owner's report has both parts, in the record and in what became of each attempt.
    resolves(&mut scene, 1, "Ilse", &[landing("He looks up.")]);
    drop(scene);
    let report = sitting::report(&store, &FREE_PLAY, None).unwrap();
    for line in [
        "    [At the landing] Ilse Varrow attempts: Walk up to the ferryman.",
        "    Ilse Varrow attempts, hidden from the others: Keep a hand on the silver.",
        "    Garrow Teague attempts, hidden from the others: Palm the key.",
        "    [In the mill] Maren Esk attempts: Search the sacks.",
        "    1. Ilse Varrow, in a visible and a hidden part: resolved.",
        "    2. Garrow Teague, hidden alone: unresolved.",
        "    3. Maren Esk: unresolved.",
    ] {
        let held = report.lines().any(|held| held == line);
        assert!(held, "{line:?} in:\n{report}");
    }
}

#[test]
fn what_a_character_attempts_with_nobody_there_is_the_same_whichever_part_it_was_given_as() {
    let played = |hers: Value| {
        let (_dir, store) = store();
        let mut scene = Scene::new(&store, SUCCEEDS);
        let answers = in_two_parts(&mut scene, hers);
        (answers, SEATS.map(|seat| scene.view(seat)))
    };
    let visible = played(json!({"attempt": "Search the sacks."}));
    assert_eq!(played(json!({"hidden": "Search the sacks."})), visible);
    // Given in both parts, it is one attempt that holds both.
    let (_, [_, _, maren, _]) = played(json!({"attempt": "Search.", "hidden": "Pocket a coin."}));
    let one = "Maren Esk attempt: Search.\nPocket a coin.";
    assert_eq!(told(&maren).last().unwrap(), one);
}

#[test]
fn what_a_player_is_answered_names_only_those_it_reached() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    scene.opens_with(
        1,
        &[
            goes(&["Ilse", "Garrow"], LANDING),
            goes(&["Maren"], MILL),
            landing("Rain."),
            mill("Dust."),
        ],
    );
    let say = json!({"beat": 1, "words": "Hold on.", "attempt": "Untie the raft."});
    let ilse = scene.does("ilse", "say", say.clone());
    let maren = scene.does("maren", "say", say.clone());
    // One place holds him and Ilse. Of Maren he is told what he knew: that she is elsewhere.
    let mut whisper = json!({"beat": 1, "words": "Now.", "pass": true});
    whisper["to"] = json!("Maren");
    let elsewhere = scene.asks("garrow", "say", whisper.clone());
    whisper["to"] = json!("Ilse");
    let garrow = scene.does("garrow", "say", whisper);

    assert_eq!(
        ilse,
        "Said in beat 1. Your words were heard by Garrow Teague and the GM. Your attempt is \
         seen by Garrow Teague and the GM."
    );
    assert_eq!(
        maren,
        "Said in beat 1. Your words were heard by the GM. Only the GM sees your attempt."
    );
    assert_eq!(
        elsewhere["reason"],
        "Maren Esk is elsewhere. You whisper only to a companion who is with you, and with you: \
         Ilse Varrow."
    );
    assert_eq!(
        garrow,
        "Said in beat 1. Your whisper was heard by Ilse Varrow and the GM. Only the GM is told \
         that you pass."
    );
}

#[test]
fn a_whisper_reaches_one_companion_there_and_the_others_there_see_it_without_the_words() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    scene.opens_with(1, &[goes(&EVERYONE, LANDING), landing("Rain.")]);
    let whisper = json!({"beat": 1, "words": "Now.", "to": "maren", "attempt": "Grin."});
    let garrow = scene.does("garrow", "say", whisper);
    assert_eq!(
        garrow,
        "Said in beat 1. Your whisper was heard by Maren Esk and the GM. Ilse Varrow can see \
         that the two of you whisper, and cannot hear the words. Your attempt is seen by Ilse \
         Varrow, Maren Esk and the GM."
    );
    // A say names one companion at most, says something to them, and ends with an attempt or
    // a pass.
    for (say, says) in [
        (
            json!({"words": "Now.", "to": "Garrow"}),
            "A say ends with an attempt or a pass",
        ),
        (
            json!({"words": "Now.", "to": "Garrow", "attempt": "Nod.", "pass": true}),
            "not both",
        ),
        (
            json!({"to": "Garrow", "pass": true}),
            "There are no words to whisper to Garrow.",
        ),
        (
            json!({"words": "Now.", "to": "Garrow and Maren", "pass": true}),
            "Name one of your companions: Garrow Teague or Maren Esk.",
        ),
    ] {
        let mut say = say;
        say["beat"] = json!(1);
        let refused = scene.asks("ilse", "say", say);
        assert_eq!(refused["status"], "refused", "{refused}");
        let reason = refused["reason"].as_str().unwrap();
        assert!(reason.contains(says), "{says:?} in: {reason}");
    }
}

#[test]
fn a_whisper_to_a_companion_elsewhere_is_refused_in_the_same_words_wherever_they_are() {
    let refused = |place: &str| {
        let (_dir, store) = store();
        let mut scene = Scene::new(&store, SUCCEEDS);
        let opens = [
            goes(&["Ilse", "Garrow"], LANDING),
            goes(&["Maren"], place),
            landing("Rain."),
            told_in(place, narration("Dust.")),
        ];
        scene.opens_with(1, &opens);
        let before = SEATS.map(|seat| scene.view(seat));
        let whisper = json!({"beat": 1, "words": "Now.", "to": "Maren", "pass": true});
        let garrow = scene.asks("garrow", "say", whisper);
        assert_eq!(SEATS.map(|seat| scene.view(seat)), before, "{garrow}");
        garrow
    };
    let near = refused(MILL);
    assert_eq!(near["status"], "refused", "{near}");
    assert_eq!(near, refused("At the far end of the landing"));
}

#[test]
fn a_seat_is_shown_its_place_who_is_there_and_who_is_elsewhere_and_the_gm_who_is_in_each_place() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    scene.opens_with(
        1,
        &[
            goes(&["Ilse", "Garrow"], LANDING),
            goes(&["Maren"], MILL),
            landing("Rain."),
            mill("Dust."),
        ],
    );
    for seat in ["garrow", "maren"] {
        scene.does(seat, "say", json!({"beat": 1, "pass": true}));
    }
    let shown = |scene: &mut Scene, seat: &str| {
        let view = scene.view(seat);
        (view["beat"].clone(), view["hearers"].clone())
    };
    let ilse = json!({"number": 1, "place": LANDING, "party": [
        {"name": "Ilse Varrow", "said": false}, {"name": "Garrow Teague", "said": true},
        {"name": "Maren Esk"}]});
    let garrow = shown(&mut scene, "garrow");
    assert_eq!(garrow, (ilse.clone(), json!(["Ilse Varrow", "the GM"])));
    let there = json!(["Garrow Teague", "the GM"]);
    assert_eq!(shown(&mut scene, "ilse"), (ilse, there));
    let maren = json!({"number": 1, "place": MILL, "party": [
        {"name": "Ilse Varrow"}, {"name": "Garrow Teague"},
        {"name": "Maren Esk", "said": true}]});
    assert_eq!(shown(&mut scene, "maren"), (maren, json!(["the GM"])));
    assert_eq!(
        scene.view("gm")["beat"]["places"],
        json!([
            {"place": LANDING, "pcs": ["Ilse Varrow", "Garrow Teague"]},
            {"place": MILL, "pcs": ["Maren Esk"]},
        ])
    );
}

/// What the GM asked, which the table must refuse in words that hold each of `says`, leaving
/// every seat's view as it was.
fn refuses(scene: &mut Scene, op: &str, arguments: Value, says: &[&str]) {
    let before = SEATS.map(|seat| scene.view(seat));
    let refused = scene.asks("gm", op, arguments);
    assert_eq!(refused["status"], "refused", "{refused}");
    let reason = refused["reason"].as_str().unwrap();
    for words in says {
        assert!(reason.contains(words), "{words:?} in: {reason}");
    }
    assert_eq!(SEATS.map(|seat| scene.view(seat)), before, "{reason}");
}

#[test]
fn a_list_that_leaves_a_reader_or_a_character_out_is_refused_and_nothing_of_it_is_recorded() {
    let (_dir, store) = store();
    let mut scene = Scene::new(&store, SUCCEEDS);
    let first = |parts: &[Value]| json!({"beat": 1, "parts": parts});
    let together = goes(&EVERYONE, LANDING);
    let nowhere = "The PCs are in no named place yet.";
    let landed =
        "The places now: \"At the landing\", with Ilse Varrow, Garrow Teague and Maren Esk.";
    let whom = "A passage does not say whom it is for";
    for (parts, says) in [
        // A passage without a reader, narration's or a character's speech.
        (vec![narration("Rain.")], [whom, nowhere]),
        (
            vec![
                together.clone(),
                landing("Rain."),
                speech("Odile Fenn", "Hm."),
            ],
            [whom, landed],
        ),
        (
            vec![together.clone(), mill("Dust.")],
            ["Nobody is in \"In the mill\"", landed],
        ),
        // A place is there from the point of the list at which somebody goes to it.
        (
            vec![landing("Rain."), together.clone()],
            ["Nobody is in \"At the landing\"", nowhere],
        ),
        (
            vec![together.clone(), told_to(&["Teodric"], narration("Hm."))],
            ["No PC of this scene is called Teodric.", landed],
        ),
        (
            vec![
                together.clone(),
                told_in(LANDING, told_to(&["Ilse"], narration("Hm."))),
            ],
            ["not for both", landed],
        ),
        // Each character has a place, and is told something.
        (
            vec![goes(&["Ilse", "Garrow"], LANDING), landing("Rain.")],
            [
                "Say where each PC is as beat 1 opens",
                "Maren Esk is in no named place yet.",
            ],
        ),
        (
            vec![
                goes(&["Ilse", "Garrow"], LANDING),
                goes(&["Maren"], MILL),
                landing("Rain."),
            ],
            [
                "nothing in this one is for Maren Esk.",
                "\"In the mill\", with Maren Esk.",
            ],
        ),
        (
            vec![goes(&["Teodric"], LANDING)],
            ["No PC of this scene is called Teodric.", nowhere],
        ),
        (
            vec![goes(&["Ilse"], "  ")],
            ["Name the place the PCs go to.", nowhere],
        ),
        (
            vec![goes(&[], LANDING)],
            ["Name the PCs who go to \"At the landing\".", nowhere],
        ),
    ] {
        refuses(&mut scene, "open_beat", first(&parts), &says);
    }

    scene.opens_with(
        1,
        &[
            goes(&["Ilse", "Garrow"], LANDING),
            goes(&["Maren"], MILL),
            landing("Rain."),
            mill("Dust."),
        ],
    );
    scene.does(
        "maren",
        "say",
        json!({"beat": 1, "attempt": "Light a lamp."}),
    );
    for seat in ["ilse", "garrow"] {
        scene.does(seat, "say", json!({"beat": 1, "pass": true}));
    }
    let apart =
        "\"At the landing\", with Ilse Varrow and Garrow Teague; \"In the mill\", with Maren Esk.";
    let of = |parts: &[Value]| json!({"beat": 1, "pc": "Maren", "parts": parts});
    for (parts, says) in [
        // An outcome that does not reach whoever attempted it, also once they are gone.
        (
            vec![landing("A light wakes.")],
            vec!["Tell Maren Esk what follows", apart],
        ),
        (
            vec![goes(&["Maren"], LANDING)],
            vec!["Tell Maren Esk what follows"],
        ),
        (
            vec![goes(&["Maren"], "On the road"), mill("Dark.")],
            vec![
                "Nobody is in \"In the mill\"",
                "\"On the road\", with Maren Esk.",
            ],
        ),
        (
            vec![mill("It catches."), narration("Smoke.")],
            vec![whom, apart],
        ),
    ] {
        refuses(&mut scene, "resolve", of(&parts), &says);
    }
    let bridge_would_not = json!({"beat": 1, "pc": "Maren", "parts": [{"goes_to": MILL}]});
    let malformed = scene.asks("gm", "resolve", bridge_would_not);
    assert_eq!(malformed["status"], "refused", "{malformed}");

    // It is resolved, and no beat after the first owes anybody a passage.
    resolves(
        &mut scene,
        1,
        "Maren",
        &[told_to(&["Maren"], narration("It catches."))],
    );
    scene.does("gm", "open_beat", opening(2, &[]));
    for seat in ["ilse", "garrow", "maren"] {
        let view = scene.view(seat);
        let place = if seat == "maren" { MILL } else { LANDING };
        assert_eq!(
            told(&view).last().unwrap(),
            &format!("- opening:  @ {place}"),
            "{seat}"
        );
        assert_eq!(view["beat"]["number"], 2, "{seat}");
    }
}
