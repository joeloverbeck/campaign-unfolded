//! What each seat knows, through the table's request lines: an invented confidence one
//! PC holds at first, a separate fact only the GM holds, and what a PC chooses to tell.
//!
//! The audiences below are written from the scene's design, before any scene runs. Each
//! invented fact is found by a phrase only it contains.

use campaign_table::Table;
use serde_json::{Value, json};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// In Garrow's confidence: what he saw the ferryman do at dusk.
const CONFIDENCE: &str = "cut it half through";
/// In the GM's own fact: why the far bank is lit tonight.
const GM_FACT: &str = "stolen grain";

/// Who may know each invented fact when the scene begins.
const AT_FIRST: [(&str, &[&str]); 2] = [(CONFIDENCE, &["garrow"]), (GM_FACT, &["gm"])];

const SEATS: [&str; 4] = ["gm", "ilse", "garrow", "maren"];

fn fresh_table(dir: &tempfile::TempDir) -> Table {
    Table::open(&dir.path().join("table.sqlite")).expect("The table opens")
}

fn ask(table: &mut Table, request: Value) -> Value {
    let answer = send(table, request)
        .try_recv()
        .expect("The table answers at once");
    serde_json::from_str(&answer).expect("The table answers one JSON line")
}

/// Send `request`, whose answer the table may hold.
fn send(table: &mut Table, request: Value) -> Receiver<String> {
    let (reply, answer) = channel();
    table.receive(&request.to_string(), reply);
    answer
}

fn answered(answer: &Receiver<String>) -> Option<String> {
    match answer.try_recv() {
        Ok(line) => Some(line),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => panic!("The table dropped the wait unanswered"),
    }
}

/// Every seat handed over and held by a session: each seat's identity, in `SEATS` order.
fn everyone_seated(table: &mut Table) -> Vec<String> {
    SEATS
        .iter()
        .map(|seat| {
            let credential = table.hand_over(seat).expect("The seat is handed over");
            let joined = ask(table, json!({"op": "join", "credential": credential}));
            joined["identity"]
                .as_str()
                .unwrap_or_else(|| panic!("Joined: {joined}"))
                .to_owned()
        })
        .collect()
}

fn context(table: &mut Table, identity: &str) -> Value {
    let context = ask(table, json!({"op": "context", "identity": identity}));
    assert_eq!(context["status"], "context", "{context}");
    context["view"].clone()
}

#[test]
fn each_seat_begins_knowing_only_the_facts_given_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let identities = everyone_seated(&mut table);

    let views: Vec<Value> = identities
        .iter()
        .map(|identity| context(&mut table, identity))
        .collect();

    for (seat, view) in SEATS.iter().zip(&views) {
        for (fact, audience) in AT_FIRST {
            assert_eq!(
                view.to_string().contains(fact),
                audience.contains(seat),
                "{fact:?} for {seat}: {view}"
            );
        }
    }
}

/// What Garrow chooses to tell: his own claim, not the fact he holds.
const CLAIM: &str = "Don't pay him, Ilse. That rope won't hold you.";

#[test]
fn a_pc_tells_one_companion_privately_who_learns_the_claim_as_the_speakers_words_and_the_gm_hears_it()
 {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let ids = everyone_seated(&mut table);
    let (gm, garrow, maren) = (&ids[0], &ids[2], &ids[3]);
    let before: Vec<Value> = ids.iter().map(|id| context(&mut table, id)).collect();

    let told = ask(
        &mut table,
        json!({"op": "confide", "identity": garrow, "key": "tell", "heard": 0, "to": "Ilse Varrow",
            "words": CLAIM}),
    );
    let after: Vec<Value> = ids.iter().map(|id| context(&mut table, id)).collect();

    assert_eq!(
        told,
        json!({"status": "accepted", "text": "Heard privately by Ilse Varrow and the GM."})
    );
    let ilse_now = &after[1];
    assert_eq!(
        ilse_now["history"],
        json!([{"speaker": "Garrow Teague", "to": "you", "text": CLAIM}]),
        "{ilse_now}"
    );
    assert_eq!(
        ilse_now["knows"], before[1]["knows"],
        "A claim is not a fact she knows"
    );
    assert!(!ilse_now.to_string().contains(CONFIDENCE), "{ilse_now}");
    assert_eq!(
        after[2]["history"],
        json!([{"speaker": "Garrow Teague", "to": "Ilse Varrow", "text": CLAIM}]),
        "Garrow's own record of what he said, and to whom"
    );
    assert_eq!(
        after[0]["history"],
        json!([{"speaker": "Garrow Teague", "to": "Ilse Varrow", "text": CLAIM}]),
        "The GM hears it, to keep the fiction consistent: {gm}"
    );
    assert_eq!(
        after[0]["knows"], before[0]["knows"],
        "A claim is not a fact the GM knows"
    );
    assert!(!after[0].to_string().contains(CONFIDENCE), "{}", after[0]);
    assert_eq!(after[3], before[3], "{maren} keeps what it knew");
}

/// Words that would tell a seat who or what controls another.
const CONTROL_WORDS: [&str; 8] = [
    "claude",
    "codex",
    "anthropic",
    "openai",
    "owner",
    "human",
    "agent",
    "controller",
];

#[test]
fn a_confidence_wakes_only_the_companion_it_was_told_to_and_the_gm() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let ids = everyone_seated(&mut table);
    // The GM poses Ilse's decision, so only Ilse owes a response; everyone reads the table.
    ask(
        &mut table,
        json!({"op": "pose", "identity": ids[0], "key": "pose", "decision": 0, "question": "Well?"}),
    );
    for id in &ids {
        context(&mut table, id);
    }
    let (gm, garrow, maren) = (&ids[0], &ids[2], &ids[3]);
    let waits: Vec<Receiver<String>> = [gm, maren]
        .iter()
        .map(|id| send(&mut table, json!({"op": "wait", "identity": id})))
        .collect();

    ask(
        &mut table,
        json!({"op": "confide", "identity": garrow, "key": "tell", "heard": 0, "to": "Maren",
            "words": CLAIM}),
    );
    let held: Vec<Option<String>> = waits.iter().map(answered).collect();

    let gm_told: Value = serde_json::from_str(held[0].as_ref().expect("The GM is woken")).unwrap();
    assert_eq!(gm_told["status"], "woken", "{gm_told}");
    assert_eq!(
        gm_told["new"],
        json!([{"speaker": "Garrow Teague", "to": "Maren Esk", "text": CLAIM}])
    );
    assert!(!gm_told.to_string().contains(CONFIDENCE), "{gm_told}");
    let maren_told: Value =
        serde_json::from_str(held[1].as_ref().expect("Maren is woken")).unwrap();
    assert_eq!(maren_told["status"], "woken", "{maren_told}");
    assert_eq!(
        maren_told["new"],
        json!([{"speaker": "Garrow Teague", "to": "you", "text": CLAIM}])
    );
}

#[test]
fn addressing_the_party_reaches_everyone_it_names_as_hearing() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let ids = everyone_seated(&mut table);
    let garrow_before = context(&mut table, &ids[2]);
    let words = "I saw the ferryman at the rope with a knife.";

    let said = ask(
        &mut table,
        json!({"op": "speak", "identity": ids[2], "key": "aloud", "heard": 0, "words": words}),
    );
    let after: Vec<Value> = ids.iter().map(|id| context(&mut table, id)).collect();

    assert_eq!(
        garrow_before["hearers"],
        json!(["Ilse Varrow", "Maren Esk", "the GM"])
    );
    assert_eq!(
        said["text"], "Heard by Ilse Varrow, Maren Esk and the GM.",
        "{said}"
    );
    for view in &after {
        assert_eq!(
            view["history"],
            json!([{"speaker": "Garrow Teague", "text": words}]),
            "{view}"
        );
    }
    for (seat, view) in SEATS.iter().zip(&after) {
        assert_eq!(
            view.to_string().contains(CONFIDENCE),
            *seat == "garrow",
            "Words aloud are not the fact behind them: {view}"
        );
    }
}

#[test]
fn a_confidence_to_nobody_at_the_table_is_refused_and_reveals_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let ids = everyone_seated(&mut table);
    let before: Vec<Value> = ids.iter().map(|id| context(&mut table, id)).collect();

    let refusals: Vec<Value> = [
        (&ids[2], "the GM"),
        (&ids[2], "Garrow"),
        (&ids[2], "the reeve"),
        (&ids[0], "Ilse"),
    ]
    .iter()
    .map(|(id, to)| {
        ask(
            &mut table,
            json!({"op": "confide", "identity": id, "key": format!("to {to}"), "heard": 0,
                "to": to, "words": CLAIM}),
        )
    })
    .collect();
    let after: Vec<Value> = ids.iter().map(|id| context(&mut table, id)).collect();

    assert_eq!(
        refusals[0],
        json!({"status": "refused", "reason": "Name one of your companions: Ilse Varrow or Maren Esk."})
    );
    assert_eq!(refusals[1], refusals[0]);
    assert_eq!(refusals[2], refusals[0]);
    assert_eq!(
        refusals[3]["reason"],
        "Only a PC tells a companion something privately."
    );
    assert_eq!(after, before, "Nothing was said");
    for refusal in &refusals {
        let text = refusal.to_string().to_lowercase();
        for word in CONTROL_WORDS.iter().chain(&[CONFIDENCE, GM_FACT]) {
            assert!(!text.contains(word), "{word:?} in {refusal}");
        }
    }
}

#[test]
fn a_retried_confidence_is_told_once_and_gets_its_first_answer() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let ids = everyone_seated(&mut table);
    let confide = json!({"op": "confide", "identity": ids[2], "key": "tell/0/Ilse", "heard": 0,
        "to": "Ilse", "words": CLAIM});

    let first = ask(&mut table, confide.clone());
    let again = ask(&mut table, confide);
    let ilse = context(&mut table, &ids[1]);

    assert_eq!(again, first);
    assert_eq!(ilse["history"].as_array().unwrap().len(), 1, "{ilse}");
}

/// Ask as `seat`, keeping every answer the table gave it.
fn ask_as(table: &mut Table, told: &mut Vec<(usize, String)>, seat: usize, request: Value) {
    let answer = ask(table, request);
    assert_ne!(answer["status"], "refused", "{answer}");
    told.push((seat, answer.to_string()));
}

#[test]
fn a_pc_who_keeps_the_confidence_reveals_nothing_while_the_decision_is_played() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let ids = everyone_seated(&mut table);
    let mut told = Vec::new();

    for (seat, id) in ids.iter().enumerate() {
        ask_as(
            &mut table,
            &mut told,
            seat,
            json!({"op": "context", "identity": id}),
        );
    }
    ask_as(
        &mut table,
        &mut told,
        0,
        json!({"op": "speak", "identity": ids[0], "key": "frame",
        "heard": 0, "words": "Rain hammers the ford. The ferryman holds out his palm."}),
    );
    ask_as(
        &mut table,
        &mut told,
        0,
        json!({"op": "pose", "identity": ids[0], "key": "pose",
        "decision": 0, "question": "Silver for the crossing, Ilse?"}),
    );
    ask_as(
        &mut table,
        &mut told,
        2,
        json!({"op": "speak", "identity": ids[2], "key": "aloud",
        "heard": 1, "words": "Your choice, Ilse. I'll see to the horses."}),
    );
    ask_as(
        &mut table,
        &mut told,
        1,
        json!({"op": "choose", "identity": ids[1], "key": "choose",
        "decision": 1, "option": 1}),
    );
    ask_as(
        &mut table,
        &mut told,
        0,
        json!({"op": "outcome", "identity": ids[0], "key": "outcome",
        "decision": 2, "words": "Halfway over, the rope parts with a crack."}),
    );
    for (seat, id) in ids.iter().enumerate() {
        ask_as(
            &mut table,
            &mut told,
            seat,
            json!({"op": "context", "identity": id}),
        );
    }

    for (fact, audience) in AT_FIRST {
        for (seat, answer) in &told {
            assert!(
                !answer.contains(fact) || audience.contains(&SEATS[*seat]),
                "{fact:?} told to {}: {answer}",
                SEATS[*seat]
            );
        }
        for holder in audience {
            let seat = SEATS.iter().position(|seat| seat == holder).unwrap();
            assert!(
                told.iter()
                    .any(|(to, answer)| *to == seat && answer.contains(fact)),
                "{holder} was never told {fact:?}"
            );
        }
    }
    let ilse = context(&mut table, &ids[1]);
    assert!(
        ilse["history"].to_string().contains("the rope parts"),
        "The decision was played: {ilse}"
    );
}

#[test]
fn after_a_restart_fresh_sessions_know_what_their_seats_knew() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut table = fresh_table(&dir);
        let ids = everyone_seated(&mut table);
        ask(
            &mut table,
            json!({"op": "confide", "identity": ids[2], "key": "tell", "heard": 0, "to": "Ilse",
                "words": CLAIM}),
        );
    }

    let mut table = fresh_table(&dir);
    let ids = everyone_seated(&mut table);
    let views: Vec<Value> = ids.iter().map(|id| context(&mut table, id)).collect();

    for (seat, view) in SEATS.iter().zip(&views) {
        for (fact, audience) in AT_FIRST {
            assert_eq!(
                view.to_string().contains(fact),
                audience.contains(seat),
                "{fact:?} for {seat}: {view}"
            );
        }
        let claim = match *seat {
            "ilse" => json!([{"speaker": "Garrow Teague", "to": "you", "text": CLAIM}]),
            "garrow" | "gm" => {
                json!([{"speaker": "Garrow Teague", "to": "Ilse Varrow", "text": CLAIM}])
            }
            _ => json!([]),
        };
        assert_eq!(view["history"], claim, "{seat}: {view}");
    }
}

#[test]
fn a_store_kept_while_the_gm_was_left_out_of_confidences_lets_the_gm_hear_them() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let ids = everyone_seated(&mut table);
    ask(
        &mut table,
        json!({"op": "confide", "identity": ids[2], "key": "tell", "heard": 0,
            "to": "Ilse Varrow", "words": CLAIM}),
    );
    drop(table);
    // As the third schema kept it: only Garrow and Ilse heard, and his answer said so.
    let store = rusqlite::Connection::open(dir.path().join("table.sqlite")).unwrap();
    store
        .execute_batch(
            "UPDATE events SET audience = 'garrow,ilse' WHERE speaker = 'garrow';
             UPDATE requests SET answer = 'Heard by Ilse Varrow alone.' WHERE key = 'tell';
             UPDATE meta SET value = '3' WHERE key = 'schema';",
        )
        .unwrap();
    drop(store);

    let mut table = fresh_table(&dir);
    let ids = everyone_seated(&mut table);
    let gm = context(&mut table, &ids[0]);
    let maren = context(&mut table, &ids[3]);
    let retold = ask(
        &mut table,
        json!({"op": "confide", "identity": ids[2], "key": "tell", "heard": 0,
            "to": "Ilse Varrow", "words": CLAIM}),
    );

    assert_eq!(
        gm["history"],
        json!([{"speaker": "Garrow Teague", "to": "Ilse Varrow", "text": CLAIM}]),
        "{gm}"
    );
    assert_eq!(maren["history"], json!([]), "{maren}");
    assert_eq!(
        retold,
        json!({"status": "accepted", "text": "Heard privately by Ilse Varrow and the GM."})
    );
}
