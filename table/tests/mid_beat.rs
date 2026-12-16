//! Restarting the table and changing a seat's controller in the middle of a beat of free
//! play, at the running table as the owner and the seats' tools reach it: the
//! `campaign-table` process on the public scene of free play, with the owner typing at its
//! console as Ilse, and the real `campaign-seat` bridge driven by scripted MCP clients for
//! the GM, Garrow and Maren. A restart or a change of controller changes nothing in the
//! fiction: the table starts again where the beat was, and a seat's incoming controller
//! finds its open work while the outgoing one can do nothing more (spec #40, "Restart and
//! handover"). The owner alone sees who holds the beat, and at what stage.

mod support;

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use support::free::{MILL, SEATED, acts, args, at, refused};
use support::holds;
use support::play::{Agent, Owner, PATIENCE};

const TITLE: &str = "The Night at Sallow Mill";
const ODILE: &str = "Help me with this cart and I'll tell you what I saw at noon.";
const GARROW_ASKS: &str = "How deep is the millrace by the cart?";
const LEVER: &str = "Lever the cart's wheel out of the rut with a fence post.";
const MAREN_ASKS: &str = "Does the wheel turn freely?";
const STEADY: &str = "Steady the great wheel for Ilse.";
const CLIMB: &str = "Climb the wet mill wheel to the loft door.";
const ASKED: &str = "Are you lifting the wheel, or freeing the cart for Odile?";
const RISK: &str = "The post may snap and drop the cart on Garrow's foot.";
/// Ilse's questions for the GM alone, and the GM's answers: nothing of them reaches
/// Garrow's or Maren's seat.
const ALONE: [&str; 4] = [
    "Is the loft door barred from inside?",
    "Barred, and the bar is new oak.",
    "Can I hear voices in the loft?",
    "Two men, arguing about money.",
];

#[test]
fn the_owner_is_told_once_of_each_response_a_seat_keeps_waiting_while_it_owes() {
    let data = tempfile::tempdir().unwrap();
    let (mut owner, mut gm, mut garrow, mut maren) = support::free::seated(data.path());
    let mut shown = String::new();
    support::free::opens(&mut gm, 1, MILL);
    acts(&mut maren, "get_context", json!({}));
    acts(&mut garrow, "get_context", json!({}));
    let say = |beat: u64| {
        format!(
            "Only you see this: Maren Esk's session waited for the table while its say in beat \
             {beat} is owed. The table answered it at once with that say."
        )
    };
    let response = "Only you see this: Garrow Teague's session waited for the table while a \
                    response of its own is owed. The table answered it at once with that \
                    response.";

    // Maren waits again and again while her say in beat 1 is owed, and still owes it after
    // Garrow has had his.
    for _ in 0..3 {
        acts(&mut maren, "wait_for_event", json!({}));
    }
    shown.push_str(&owner.sees(&say(1)));
    acts(
        &mut garrow,
        "say",
        json!({"beat": 1, "words": "Hold the mule.", "attempt": LEVER}),
    );
    acts(&mut maren, "wait_for_event", json!({}));
    acts(&mut maren, "say", json!({"beat": 1, "pass": true}));
    owner.types("/pass");
    shown.push_str(&owner.sees("Said in beat 1."));
    // Garrow waits twice while the GM's clarification of his attempt waits for him.
    acts(
        &mut gm,
        "ask_about_attempt",
        json!({"beat": 1, "pc": "Garrow", "words": ASKED}),
    );
    acts(&mut garrow, "get_context", json!({}));
    for _ in 0..2 {
        acts(&mut garrow, "wait_for_event", json!({}));
    }
    shown.push_str(&owner.sees(response));
    acts(
        &mut garrow,
        "answer_gm",
        json!({"beat": 1, "words": "Freeing the cart for Odile."}),
    );
    acts(
        &mut gm,
        "narrate_outcome",
        json!({"beat": 1, "pc": "Garrow Teague", "parts": [{"words": "The cart rolls free."}]}),
    );
    // A new say owed is told again, however often she waits while she owes it.
    support::free::opens(&mut gm, 2, "A shutter bangs open above the wheel.");
    acts(&mut maren, "get_context", json!({}));
    for _ in 0..2 {
        acts(&mut maren, "wait_for_event", json!({}));
    }
    shown.push_str(&owner.sees(&say(2)));
    owner.types("/seats");
    shown.push_str(&owner.sees("Seats (only you see this):"));
    owner.leaves();

    for told in [say(1), response.to_owned(), say(2)] {
        assert_eq!(shown.matches(&told).count(), 1, "{told:?} in:\n{shown}");
    }
    assert_eq!(shown.matches("Only you see this: ").count(), 3, "{shown}");
}

/// What the table tells a session whose seat has a new controller.
const SUPERSEDED: &str = "This session no longer controls its seat.";

/// Words that would tell a seat who or what controls a seat.
const CONTROL_WORDS: &str = "claude codex owner console human person controller agent \
                             stand-in model handed taken";

/// The words of `CONTROL_WORDS` that `text` holds.
fn control_words(text: &str) -> Vec<&'static str> {
    let text = text.to_lowercase();
    let words = CONTROL_WORDS.split_whitespace();
    words.filter(|word| text.contains(word)).collect()
}

/// The stages of a beat at which the walk stops for the test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Beat 1 is open: Garrow has had his say, after a question answered; Ilse and Maren
    /// owe theirs. Ilse has asked the GM alone, and it answered.
    Says,
    /// Beat 1 is still open, and Maren's question and Ilse's second for the GM alone wait
    /// for the GM's answer.
    Question,
    /// Every PC has had their say, and the GM is to resolve Garrow's attempt, the first.
    Resolving,
    /// The GM's clarification of Garrow's attempt waits for Garrow.
    Clarification,
    /// The GM's check on Garrow's attempt waits for Garrow to roll.
    Check,
    /// Garrow has rolled: the dice are recorded, and the GM's narration is owed.
    Rolled,
    /// Every attempt of beat 1 is resolved, and beat 2 waits for the GM to open it.
    Opening,
}

/// The public scene of free play with the owner as Ilse at the console, and the GM,
/// Garrow and Maren handed to stand-ins driven by scripted clients.
struct Party {
    data: PathBuf,
    owner: Owner,
    gm: Agent,
    garrow: Agent,
    maren: Agent,
}

impl Party {
    fn seated(data: &Path) -> Self {
        let mut owner = Owner::launch(data, &args(SEATED));
        let garrow = owner.seat_file("Garrow Teague");
        let gm = owner.seat_file("The GM");
        let maren = owner.seat_file("Maren Esk");
        owner.sees("Nothing needs your response now.");
        Self {
            data: data.to_owned(),
            owner,
            gm: Agent::launch(&gm),
            garrow: Agent::launch(&garrow),
            maren: Agent::launch(&maren),
        }
    }

    /// The owner, as Ilse, types `line` and sees `answer`.
    fn ilse(&mut self, line: &str, answer: &str) {
        self.owner.types(line);
        self.owner.sees(answer);
    }

    /// The GM answers question `number` with what the character can tell.
    fn answers(&mut self, number: u64, words: &str) {
        acts(
            &mut self.gm,
            "answer_question",
            json!({"question": number, "kind": "can_tell", "words": words}),
        );
    }

    /// The GM tells what follows the attempt of `pc` in beat 1.
    fn resolves(&mut self, pc: &str) {
        let parts = json!([{"words": format!("What follows {pc}'s attempt, follows.")}]);
        acts(
            &mut self.gm,
            "narrate_outcome",
            json!({"beat": 1, "pc": pc, "parts": parts}),
        );
    }

    /// Play beat 1 from its opening to the opening of beat 2, stopping at each of its
    /// stages for `at`, which may restart the table or give a seat a new controller.
    fn walk(&mut self, mut at: impl FnMut(&mut Self, Stage)) {
        acts(
            &mut self.gm,
            "open_beat",
            json!({"beat": 1, "parts": [{"words": MILL}, {"speaker": "Odile Fenn", "words": ODILE}]}),
        );
        acts(
            &mut self.garrow,
            "ask_gm",
            json!({"beat": 1, "words": GARROW_ASKS}),
        );
        self.answers(1, "Waist deep and fast.");
        self.ilse(&format!("/ask-alone {}", ALONE[0]), "Asked the GM alone.");
        self.answers(2, ALONE[1]);
        acts(
            &mut self.garrow,
            "say",
            json!({"beat": 1, "words": "Hold the mule, Odile.", "attempt": LEVER}),
        );
        at(self, Stage::Says);
        acts(
            &mut self.maren,
            "ask_gm",
            json!({"beat": 1, "words": MAREN_ASKS}),
        );
        self.ilse(&format!("/ask-alone {}", ALONE[2]), "Asked the GM alone.");
        at(self, Stage::Question);
        self.answers(3, "Only with the brake freed.");
        self.answers(4, ALONE[3]);
        acts(
            &mut self.maren,
            "say",
            json!({"beat": 1, "attempt": STEADY}),
        );
        self.ilse(&format!("/attempt {CLIMB}"), "Said in beat 1.");
        at(self, Stage::Resolving);
        acts(
            &mut self.gm,
            "ask_about_attempt",
            json!({"beat": 1, "pc": "Garrow", "words": ASKED}),
        );
        at(self, Stage::Clarification);
        acts(
            &mut self.garrow,
            "answer_gm",
            json!({"beat": 1, "words": "Freeing the cart for Odile."}),
        );
        acts(
            &mut self.gm,
            "call_check",
            json!({"beat": 1, "pc": "Garrow", "difficulty": "uncertain", "risk": RISK}),
        );
        at(self, Stage::Check);
        acts(&mut self.garrow, "roll_dice", json!({"beat": 1}));
        at(self, Stage::Rolled);
        for pc in ["Garrow Teague", "Maren Esk", "Ilse Varrow"] {
            self.resolves(pc);
        }
        at(self, Stage::Opening);
        acts(
            &mut self.gm,
            "open_beat",
            json!({"beat": 2, "parts": [{"words": "A shutter bangs open above the wheel."}]}),
        );
        self.owner.sees("Needs your response: Your say in beat 2");
    }
}

impl Party {
    /// What the console shows the owner of Ilse's seat, whole: the scene, what Ilse has
    /// seen and heard, and what needs her response.
    fn ilse_sees(&mut self) -> String {
        self.owner.types("/sit ilse");
        self.owner.sees("You now play Ilse Varrow at this console.");
        let shown = self.owner.sees("\n> ");
        shown[at(&shown, TITLE)..].to_owned()
    }

    /// Every seat's context, as each seat's tools or the console show it: the GM's,
    /// Garrow's, Maren's and Ilse's.
    fn contexts(&mut self) -> [String; 4] {
        [
            acts(&mut self.gm, "get_context", json!({})),
            acts(&mut self.garrow, "get_context", json!({})),
            acts(&mut self.maren, "get_context", json!({})),
            self.ilse_sees(),
        ]
    }

    /// The owner quits the table, knowing it leaves the scene and the seats' sessions open,
    /// and runs it again on the same store, as Ilse.
    fn restarts(&mut self) {
        self.owner.types("/quit");
        self.owner.sees(support::QUIT_AGAIN);
        self.owner.types("/quit");
        let ended = self.owner.table.wait().unwrap();
        assert!(ended.success(), "{ended}");
        self.owner = Owner::launch(&self.data, &args("--free-play --seat ilse"));
        self.owner.sees("handed over here.\n> ");
    }
}

/// Check that nothing of the first `asked` of Ilse's questions for the GM alone and the
/// GM's answers to them is in `told`, what Garrow's or Maren's seat was told.
fn nothing_alone(told: &str, asked: usize) {
    for words in &ALONE[..asked] {
        assert!(
            !holds(told, words),
            "{words:?} reached a companion:\n{told}"
        );
    }
}

/// How many of Ilse's questions for the GM alone, and answers, have been told at `stage`.
fn alone_by(stage: Stage) -> usize {
    match stage {
        Stage::Says => 2,
        Stage::Question => 3,
        _ => 4,
    }
}

#[test]
fn at_each_stage_of_a_beat_a_restarted_table_gives_every_seat_the_same_context_and_open_work() {
    let data = tempfile::tempdir().unwrap();
    let mut party = Party::seated(data.path());
    let mut restarts = Vec::new();

    party.walk(|party, stage| {
        let before = party.contexts();
        party.restarts();
        let after = party.contexts();
        restarts.push((stage, before, after));
    });
    party.owner.leaves();

    let stages: Vec<Stage> = restarts.iter().map(|(stage, ..)| *stage).collect();
    assert_eq!(
        stages,
        [
            Stage::Says,
            Stage::Question,
            Stage::Resolving,
            Stage::Clarification,
            Stage::Check,
            Stage::Rolled,
            Stage::Opening
        ]
    );
    let seats = ["the GM", "Garrow", "Maren", "Ilse"];
    for (stage, before, after) in &restarts {
        for ((seat, before), after) in seats.iter().zip(before).zip(after) {
            assert_eq!(
                after, before,
                "{seat}'s context at {stage:?} after a restart"
            );
        }
        // The recap after a restart carries nothing of Ilse's questions for the GM alone,
        // which the search finds in the GM's.
        let [gm, garrow, maren, _] = after;
        for words in &ALONE[..alone_by(*stage)] {
            assert!(holds(gm, words), "{words:?} is not in the GM's:\n{gm}");
        }
        for companion in [garrow, maren] {
            nothing_alone(companion, alone_by(*stage));
        }
    }
    // The open work each stage left, as the seat whose work it is finds it after the
    // restart.
    let work = |stage: Stage, seat: usize| {
        let (.., after) = restarts.iter().find(|(at, ..)| *at == stage).unwrap();
        after[seat].clone()
    };
    for (stage, seat, needs) in [
        (Stage::Says, 2, "Needs your response: Your say in beat 1"),
        (Stage::Says, 3, "Needs your response: Your say in beat 1"),
        (Stage::Says, 1, "Nothing needs your response now."),
        (
            Stage::Question,
            0,
            "Needs your response: Answer question 3 from Maren Esk: Does the wheel turn freely?",
        ),
        (
            Stage::Question,
            0,
            "Question 4 from Ilse Varrow, for you alone, waits for your answer: Can I hear \
             voices in the loft?",
        ),
        (
            Stage::Question,
            2,
            "Your question waits for the GM's answer: Does the wheel turn freely?",
        ),
        (
            Stage::Question,
            3,
            "Your question for the GM alone waits for its answer: Can I hear voices in the \
             loft?",
        ),
        (
            Stage::Resolving,
            0,
            "Needs your response: Resolve Garrow Teague's attempt in beat 1",
        ),
        (
            Stage::Clarification,
            1,
            "Needs your response: Answer the GM about your attempt in beat 1, or withdraw it. \
             The GM asks: Are you lifting the wheel, or freeing the cart for Odile?",
        ),
        (
            Stage::Check,
            1,
            "Needs your response: Roll the dice for your attempt in beat 1, or withdraw it.",
        ),
        (
            Stage::Rolled,
            0,
            "Needs your response: Resolve Garrow Teague's attempt in beat 1 from its roll.",
        ),
        (Stage::Opening, 0, "Needs your response: Open beat 2."),
    ] {
        let context = work(stage, seat);
        assert!(
            context.contains(needs),
            "{stage:?}: {needs:?} in:\n{context}"
        );
    }
    // Each PC's count of questions, kept through every restart while the beat is open.
    for (seat, count) in [(1, "1 of 3"), (2, "1 of 3"), (3, "2 of 3")] {
        let count = format!("Questions you have asked the GM in beat 1: {count}.");
        let context = work(Stage::Question, seat);
        assert!(context.contains(&count), "{count:?} in:\n{context}");
    }
}

#[test]
fn the_owner_alone_sees_who_holds_the_beat_at_each_stage_and_is_told_of_a_seat_that_waits_while_it_owes_its_say()
 {
    let data = tempfile::tempdir().unwrap();
    let mut party = Party::seated(data.path());
    let mut beats = Vec::new();
    let mut notices = Vec::new();
    let mut seats_saw = Vec::new();

    party.walk(|party, stage| {
        beats.push((stage, party.owner.seats()));
        match stage {
            // Maren reads her seat and then waits, though her say is owed.
            Stage::Says => {
                seats_saw.push(acts(&mut party.maren, "get_context", json!({})));
                seats_saw.push(acts(&mut party.maren, "wait_for_event", json!({})));
                notices.push(party.owner.sees(".\n> "));
            }
            // Garrow waits, though the GM's clarification of his attempt waits for him.
            Stage::Clarification => {
                seats_saw.push(acts(&mut party.garrow, "get_context", json!({})));
                seats_saw.push(acts(&mut party.garrow, "wait_for_event", json!({})));
                notices.push(party.owner.sees(".\n> "));
            }
            _ => {}
        }
        for agent in [&mut party.gm, &mut party.garrow, &mut party.maren] {
            seats_saw.push(acts(agent, "get_context", json!({})));
        }
    });
    beats.push((Stage::Opening, party.owner.seats()));
    party.owner.types("/stop");
    party.owner.sees("The scene has ended.");
    let ended = party.owner.seats();
    for agent in [&mut party.gm, &mut party.garrow, &mut party.maren] {
        seats_saw.push(acts(agent, "get_context", json!({})));
    }
    party.owner.leaves();

    let held = [
        (
            Stage::Says,
            "Beat 1 is open. Held by Ilse Varrow and Maren Esk, whose say is owed.",
        ),
        (
            Stage::Question,
            "Beat 1 is open. Held by Ilse Varrow and Maren Esk, whose say is owed.",
        ),
        (
            Stage::Resolving,
            "Beat 1 is being resolved. Held by the GM, who resolves Garrow Teague's attempt.",
        ),
        (
            Stage::Clarification,
            "Beat 1 is being resolved. Held by Garrow Teague, who answers the GM's \
             clarification of the attempt or withdraws it.",
        ),
        (
            Stage::Check,
            "Beat 1 is being resolved. Held by Garrow Teague, who rolls for the GM's check on \
             the attempt or withdraws it.",
        ),
        (
            Stage::Rolled,
            "Beat 1 is being resolved. Held by the GM, who tells what follows Garrow Teague's \
             attempt from its roll.",
        ),
        (
            Stage::Opening,
            "Beat 2 waits to open. Held by the GM, who opens it.",
        ),
        (
            Stage::Opening,
            "Beat 2 is open. Held by Ilse Varrow, Garrow Teague and Maren Esk, whose say is \
             owed.",
        ),
    ];
    assert_eq!(beats.len(), held.len());
    for ((stage, seats), (expected, line)) in beats.iter().zip(held) {
        assert_eq!(*stage, expected);
        assert!(
            seats.contains(&format!("\n  {line}\n")),
            "{stage:?}: {line:?} in:\n{seats}"
        );
    }
    assert!(ended.contains("\n  The scene has ended.\n"), "{ended}");
    let told = [
        "Only you see this: Maren Esk's session waited for the table while its say in beat 1 \
         is owed. The table answered it at once with that say.",
        "Only you see this: Garrow Teague's session waited for the table while a response of \
         its own is owed. The table answered it at once with that response.",
    ];
    for (notice, told) in notices.iter().zip(told) {
        assert!(notice.contains(told), "{told:?} in:\n{notice}");
    }
    // None of it reaches a seat: not a line of the owner's diagnostics, nor a word that
    // names who controls a seat.
    let owners: Vec<&str> = held
        .iter()
        .map(|(_, line)| *line)
        .chain(told)
        .chain(["Only you see this", "Held by "])
        .collect();
    for seen in &seats_saw {
        for line in &owners {
            assert!(!seen.contains(line), "{line:?} reached a seat:\n{seen}");
        }
        assert_eq!(control_words(seen), Vec::<&str>::new(), "{seen}");
    }
    assert!(
        seats_saw[1].contains("The table is waiting for your response."),
        "Maren's wait was answered at once: {}",
        seats_saw[1]
    );
}

impl Party {
    /// The owner hands the seat `seat`, its PC named `name`, to a new controller, whose
    /// session now plays it here: the outgoing session.
    fn hands_over(&mut self, seat: &str, name: &str) -> Agent {
        self.owner.types(&format!("/hand-over {seat}"));
        let incoming = Agent::launch(&self.owner.seat_file(name));
        let playing = match seat {
            "gm" => &mut self.gm,
            "garrow" => &mut self.garrow,
            "maren" => &mut self.maren,
            _ => panic!("No session plays {seat} here"),
        };
        std::mem::replace(playing, incoming)
    }

    /// The owner hands the seat `seat`, its PC named `name`, to a new controller while its
    /// session holds a wait for the table: the outgoing session, what its wait answered,
    /// and whether the wait was refused.
    fn hands_over_waiting(&mut self, seat: &str, name: &str) -> (Agent, String, bool) {
        let Self {
            owner,
            gm,
            garrow,
            maren,
            ..
        } = self;
        let playing = match seat {
            "gm" => gm,
            "garrow" => garrow,
            "maren" => maren,
            _ => panic!("No session plays {seat} here"),
        };
        let bridge = playing.bridge.id();
        let (sent, answered) = std::sync::mpsc::channel();
        let (woken, refused) = std::thread::scope(|scope| {
            scope.spawn(|| sent.send(playing.calls("wait_for_event", json!({}))));
            owner.until_seats(&format!(
                "{name}: handed over, held by a session: waiting for the table"
            ));
            owner.types(&format!("/hand-over {seat}"));
            answered.recv_timeout(PATIENCE).unwrap_or_else(|_| {
                // The wait was never answered: its bridge ends, so the test does.
                let _ = std::process::Command::new("kill")
                    .arg(bridge.to_string())
                    .status();
                panic!("The outgoing session's wait was never answered")
            })
        });
        let incoming = Agent::launch(&owner.seat_file(name));
        (std::mem::replace(playing, incoming), woken, refused)
    }
}

/// Check that `outgoing`, a session whose seat has a new controller, can do nothing more:
/// each of `calls` is refused in words that name nobody.
fn outgoing_refused(outgoing: &mut Agent, calls: &[(&str, Value)]) {
    for (tool, arguments) in calls {
        let refusal = refused(outgoing, tool, arguments.clone());
        assert_eq!(refusal, SUPERSEDED, "{tool}");
    }
}

/// Check that `context` holds each of `told`.
fn states(context: &str, told: &[&str]) {
    for told in told {
        assert!(context.contains(told), "{told:?} in:\n{context}");
    }
    assert_eq!(control_words(context), Vec::<&str>::new(), "{context}");
}

#[test]
fn at_each_stage_of_a_beat_a_pcs_incoming_controller_finds_its_open_work_and_the_outgoing_one_is_refused()
 {
    let data = tempfile::tempdir().unwrap();
    let mut party = Party::seated(data.path());
    let mut stages = Vec::new();

    party.walk(|party, stage| {
        stages.push(stage);
        match stage {
            // Garrow has had his say, after a question: under a new controller he still has,
            // and his count of questions carries over.
            Stage::Says => {
                let mut outgoing = party.hands_over("garrow", "Garrow Teague");
                let incoming = acts(&mut party.garrow, "get_context", json!({}));
                let again = refused(&mut party.garrow, "say", json!({"beat": 1, "pass": true}));
                outgoing_refused(
                    &mut outgoing,
                    &[
                        ("get_context", json!({})),
                        ("ask_gm", json!({"beat": 1, "words": "Is the moon up?"})),
                        ("say", json!({"beat": 1, "pass": true})),
                    ],
                );
                states(
                    &incoming,
                    &[
                        "You are playing Garrow Teague.",
                        "Garrow Teague attempts: Lever the cart's wheel out of the rut",
                        "Had their say: Garrow Teague.",
                        "Questions you have asked the GM in beat 1: 1 of 3.",
                        "Nothing needs your response now.",
                    ],
                );
                nothing_alone(&incoming, 2);
                assert_eq!(
                    again,
                    "You have had your say in beat 1. Each PC has one say in a beat: wait for \
                     the next."
                );
            }
            // Maren owes her say, and her question waits: the owner takes her seat back and
            // finds both at the console, then hands it to a new controller, which finds
            // them too.
            Stage::Question => {
                party.owner.types("/take-back maren");
                party.owner.sees("You now play Maren Esk at this console.");
                let console = party.owner.sees("\n> ");
                let console = console[at(&console, TITLE)..].to_owned();
                let mut outgoing = party.hands_over("maren", "Maren Esk");
                party.owner.types("/sit ilse");
                party
                    .owner
                    .sees("You now play Ilse Varrow at this console.");
                let incoming = acts(&mut party.maren, "get_context", json!({}));
                outgoing_refused(
                    &mut outgoing,
                    &[
                        ("get_context", json!({})),
                        ("say", json!({"beat": 1, "attempt": STEADY})),
                    ],
                );
                for maren in [&console, &incoming] {
                    states(
                        maren,
                        &[
                            "You are playing Maren Esk.",
                            "Say owed: Ilse Varrow and Maren Esk.",
                            "Questions you have asked the GM in beat 1: 1 of 3.",
                            "Your question waits for the GM's answer: Does the wheel turn freely?",
                            "Needs your response: Your say in beat 1",
                        ],
                    );
                    nothing_alone(maren, 3);
                }
            }
            // Every PC has had their say: the owner hands Ilse's seat over and takes it back,
            // and her questions for the GM alone go with her seat.
            Stage::Resolving => {
                party.owner.types("/hand-over ilse");
                let mut outgoing = Agent::launch(&party.owner.seat_file("Ilse Varrow"));
                let handed = acts(&mut outgoing, "get_context", json!({}));
                party.owner.types("/take-back ilse");
                party
                    .owner
                    .sees("You now play Ilse Varrow at this console.");
                let console = party.owner.sees("\n> ");
                let console = console[at(&console, TITLE)..].to_owned();
                outgoing_refused(&mut outgoing, &[("get_context", json!({}))]);
                for ilse in [&handed, &console] {
                    states(
                        ilse,
                        &[
                            "You are playing Ilse Varrow.",
                            "Had their say: Garrow Teague, Maren Esk and Ilse Varrow.",
                            "Ilse Varrow attempts: Climb the wet mill wheel to the loft door.",
                            "Nothing needs your response now.",
                        ],
                    );
                    for words in ALONE {
                        assert!(holds(ilse, words), "{words:?} in:\n{ilse}");
                    }
                }
            }
            // The GM's clarification waits for Garrow.
            Stage::Clarification => {
                let mut outgoing = party.hands_over("garrow", "Garrow Teague");
                outgoing_refused(
                    &mut outgoing,
                    &[
                        (
                            "answer_gm",
                            json!({"beat": 1, "words": "Lifting the wheel."}),
                        ),
                        ("withdraw_attempt", json!({"beat": 1})),
                    ],
                );
                let incoming = acts(&mut party.garrow, "get_context", json!({}));
                states(
                    &incoming,
                    &[
                        &format!("The GM asks about Garrow Teague's attempt: {ASKED}"),
                        &format!(
                            "Needs your response: Answer the GM about your attempt in beat 1, \
                             or withdraw it. The GM asks: {ASKED}"
                        ),
                    ],
                );
                assert!(!incoming.contains("Garrow Teague clarifies"), "{incoming}");
                nothing_alone(&incoming, 4);
            }
            // The GM's check waits for Garrow's roll.
            Stage::Check => {
                let mut outgoing = party.hands_over("garrow", "Garrow Teague");
                outgoing_refused(
                    &mut outgoing,
                    &[
                        ("roll_dice", json!({"beat": 1})),
                        ("withdraw_attempt", json!({"beat": 1})),
                    ],
                );
                let incoming = acts(&mut party.garrow, "get_context", json!({}));
                states(
                    &incoming,
                    &[
                        &format!("At risk: {RISK}"),
                        "Needs your response: Roll the dice for your attempt in beat 1, or \
                         withdraw it.",
                    ],
                );
                assert!(!incoming.contains("Garrow Teague rolls"), "{incoming}");
                nothing_alone(&incoming, 4);
            }
            // Garrow has rolled: nothing more is his until the GM tells what follows.
            Stage::Rolled => {
                let before = acts(&mut party.garrow, "get_context", json!({}));
                // His session waits for the table, and the change of control answers it.
                let (mut outgoing, woken, refused_wait) =
                    party.hands_over_waiting("garrow", "Garrow Teague");
                assert!(refused_wait, "{woken}");
                assert_eq!(woken, SUPERSEDED);
                outgoing_refused(&mut outgoing, &[("withdraw_attempt", json!({"beat": 1}))]);
                let incoming = acts(&mut party.garrow, "get_context", json!({}));
                let withdrawn = refused(&mut party.garrow, "withdraw_attempt", json!({"beat": 1}));
                assert_eq!(
                    incoming, before,
                    "Garrow's seat changed with its controller"
                );
                states(
                    &incoming,
                    &["Garrow Teague rolls ", "Nothing needs your response now."],
                );
                assert_eq!(incoming.matches("Garrow Teague rolls ").count(), 1);
                assert!(
                    withdrawn.starts_with(
                        "You have rolled for your attempt in beat 1: nothing is withdrawn after \
                         the roll"
                    ),
                    "{withdrawn}"
                );
            }
            // Beat 2 waits for the GM: Maren's new controller finds nothing of hers to do.
            Stage::Opening => {
                let mut outgoing = party.hands_over("maren", "Maren Esk");
                outgoing_refused(&mut outgoing, &[("get_context", json!({}))]);
                let incoming = acts(&mut party.maren, "get_context", json!({}));
                states(
                    &incoming,
                    &[
                        "What follows Maren Esk's attempt:",
                        "Beat 2 waits for the GM to open it.",
                        "Nothing needs your response now.",
                    ],
                );
                nothing_alone(&incoming, 4);
            }
        }
    });
    party.owner.leaves();

    assert_eq!(stages.len(), 7, "{stages:?}");
}

#[test]
fn at_each_stage_of_a_beat_the_gms_incoming_session_finds_the_attempt_in_hand_and_its_stage() {
    let data = tempfile::tempdir().unwrap();
    let mut party = Party::seated(data.path());
    let in_hand = format!("  1. Garrow Teague: {LEVER} (in hand)\n");
    let resolving = "Beat 1 is being resolved: the GM resolves its attempts in the order they \
                     were declared.";
    let mut stages = Vec::new();

    party.walk(|party, stage| {
        stages.push(stage);
        // While two says are owed, the GM's session waits for the table, and the change of
        // control answers it.
        let mut outgoing = if stage == Stage::Says {
            let (outgoing, woken, refused_wait) = party.hands_over_waiting("gm", "The GM");
            assert!(refused_wait, "{woken}");
            assert_eq!(woken, SUPERSEDED);
            outgoing
        } else {
            party.hands_over("gm", "The GM")
        };
        let incoming = acts(&mut party.gm, "get_context", json!({}));
        let (late, told): (Vec<(&str, Value)>, Vec<String>) = match stage {
            Stage::Says => (
                vec![(
                    "answer_question",
                    json!({"question": 2, "kind": "can_tell", "words": "Yes."}),
                )],
                vec![
                    "Had their say: Garrow Teague.".to_owned(),
                    "Say owed: Ilse Varrow and Maren Esk.".to_owned(),
                    format!("Ilse Varrow asks the GM alone: {}", ALONE[0]),
                    "Nothing needs your response now.".to_owned(),
                ],
            ),
            Stage::Question => (
                vec![(
                    "answer_question",
                    json!({"question": 3, "kind": "can_tell", "words": "It does."}),
                )],
                vec![
                    format!("Needs your response: Answer question 3 from Maren Esk: {MAREN_ASKS}"),
                    format!(
                        "Question 4 from Ilse Varrow, for you alone, waits for your answer: {}",
                        ALONE[2]
                    ),
                ],
            ),
            Stage::Resolving => (
                vec![(
                    "ask_about_attempt",
                    json!({"beat": 1, "pc": "Garrow", "words": "How?"}),
                )],
                vec![
                    resolving.to_owned(),
                    in_hand.clone(),
                    format!(
                        "Needs your response: Resolve Garrow Teague's attempt in beat 1: {LEVER}"
                    ),
                ],
            ),
            Stage::Clarification => (
                vec![(
                    "call_check",
                    json!({"beat": 1, "pc": "Garrow", "difficulty": "likely", "risk": RISK}),
                )],
                vec![
                    resolving.to_owned(),
                    format!("{in_hand}     The GM asked: {ASKED}\n"),
                    "The table waits for Garrow Teague to answer or withdraw it.".to_owned(),
                    "Nothing needs your response now.".to_owned(),
                ],
            ),
            Stage::Check => (
                vec![(
                    "narrate_outcome",
                    json!({"beat": 1, "pc": "Garrow", "parts": [{"words": "Done."}]}),
                )],
                vec![
                    resolving.to_owned(),
                    in_hand.clone(),
                    format!(
                        "The GM called a check: uncertain, 8 or more on two dice. At risk: {RISK}"
                    ),
                    "The table waits for Garrow Teague to roll or withdraw it.".to_owned(),
                    "Nothing needs your response now.".to_owned(),
                ],
            ),
            Stage::Rolled => (
                vec![(
                    "narrate_outcome",
                    json!({"beat": 1, "pc": "Garrow", "parts": [{"words": "Done."}]}),
                )],
                vec![
                    resolving.to_owned(),
                    in_hand.clone(),
                    "     Garrow Teague rolled ".to_owned(),
                    "Needs your response: Resolve Garrow Teague's attempt in beat 1 from its roll."
                        .to_owned(),
                ],
            ),
            Stage::Opening => (
                vec![(
                    "open_beat",
                    json!({"beat": 2, "parts": [{"words": "Dawn."}]}),
                )],
                vec![
                    "What follows Ilse Varrow's attempt:".to_owned(),
                    "Beat 2 waits for the GM to open it.".to_owned(),
                    "Needs your response: Open beat 2.".to_owned(),
                ],
            ),
        };
        outgoing_refused(&mut outgoing, &late);
        let told: Vec<&str> = told.iter().map(String::as_str).collect();
        states(&incoming, &told);
        // The GM's own: Ilse's questions for the GM alone, as far as she has asked them.
        for words in &ALONE[..alone_by(stage)] {
            assert!(
                holds(&incoming, words),
                "{stage:?}: {words:?} in:\n{incoming}"
            );
        }
        // The outgoing session's refused requests left the GM's work where it was.
        let after = acts(&mut party.gm, "get_context", json!({}));
        assert_eq!(
            after, incoming,
            "{stage:?}: a refused request changed the GM's seat"
        );
    });
    party.owner.leaves();

    assert_eq!(stages.len(), 7, "{stages:?}");
}
