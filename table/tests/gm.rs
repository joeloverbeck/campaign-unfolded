//! The GM's seat, through the table's request lines: the GM poses each decision and
//! narrates what follows, the PC decides, and a waiting seat is answered when something
//! reaches it.

use campaign_table::Table;
use serde_json::{Value, json};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

const FRAMING: &str = "Rain has swollen the river at Hollin's Reach.";
const REFUSED: &str = "torches gather on the far bank";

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

fn answered(answer: &Receiver<String>) -> Option<Value> {
    match answer.try_recv() {
        Ok(line) => Some(serde_json::from_str(&line).expect("One JSON line")),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => panic!("The table dropped the wait unanswered"),
    }
}

/// A session joined to the seat `credential` holds: its identity.
fn joined(table: &mut Table, credential: &str) -> String {
    let joined = ask(table, json!({"op": "join", "credential": credential}));
    joined["identity"]
        .as_str()
        .unwrap_or_else(|| panic!("Joined: {joined}"))
        .to_owned()
}

fn context(table: &mut Table, identity: &str) -> Value {
    let context = ask(table, json!({"op": "context", "identity": identity}));
    assert_eq!(context["status"], "context", "{context}");
    context["view"].clone()
}

/// The GM's seat and Ilse's, each held by a session.
fn gm_and_ilse(table: &mut Table) -> (String, String) {
    let gm = table.hand_over("gm").expect("The GM's seat is handed over");
    let ilse = table.hand_over("ilse").expect("Ilse's seat is handed over");
    (joined(table, &gm), joined(table, &ilse))
}

#[test]
fn the_gm_poses_the_decision_in_its_own_words_and_the_pc_chooses() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let (gm, ilse) = gm_and_ilse(&mut table);

    let to_pose = context(&mut table, &gm);
    let before = context(&mut table, &ilse);
    let framed = ask(
        &mut table,
        json!({"op": "speak", "identity": gm, "key": "frame", "heard": 0,
            "words": "Rain hammers the ford. The ferryman eyes your purse."}),
    );
    let posed = ask(
        &mut table,
        json!({"op": "pose", "identity": gm, "key": "pose", "decision": 0,
            "question": "Ilse, the ferryman names his price. What do you do?"}),
    );
    let deciding = context(&mut table, &ilse);

    assert_eq!(to_pose["pending"]["revision"], 0, "{to_pose}");
    assert_eq!(
        to_pose["pending"]["question"], "Pose the decision to Ilse Varrow.",
        "{to_pose}"
    );
    let notes = to_pose["notes"].to_string();
    assert!(notes.contains(FRAMING), "{notes}");
    assert!(
        notes.contains("Pay the ferryman and cross tonight."),
        "{notes}"
    );
    assert_eq!(before["pending"], Value::Null, "{before}");
    assert_eq!(before["notes"], json!([]), "{before}");
    assert!(!before["history"].to_string().contains(FRAMING), "{before}");
    assert_eq!(framed["status"], "accepted", "{framed}");
    assert_eq!(posed["status"], "accepted", "{posed}");
    assert_eq!(
        deciding["history"][0],
        json!({"speaker": null, "text": "Rain hammers the ford. The ferryman eyes your purse."}),
        "{deciding}"
    );
    assert_eq!(deciding["pending"]["revision"], 1, "{deciding}");
    assert_eq!(
        deciding["pending"]["question"],
        "Ilse, the ferryman names his price. What do you do?"
    );
    assert_eq!(
        deciding["pending"]["options"][1],
        "Refuse, and keep watch on the bank until the water falls."
    );
}

#[test]
fn the_gm_narrates_what_follows_the_choice_the_pc_made() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let (gm, ilse) = gm_and_ilse(&mut table);
    ask(
        &mut table,
        json!({"op": "pose", "identity": gm, "key": "pose", "decision": 0, "question": "Well?"}),
    );

    let chosen = ask(
        &mut table,
        json!({"op": "choose", "identity": ilse, "key": "c", "decision": 1, "option": 2}),
    );
    let to_narrate = context(&mut table, &gm);
    let early = ask(
        &mut table,
        json!({"op": "choose", "identity": ilse, "key": "d", "decision": 2, "option": 1}),
    );
    let narrated = ask(
        &mut table,
        json!({"op": "outcome", "identity": gm, "key": "o", "decision": 2,
            "words": "Lanterns bob on the far bank, and a horn sounds."}),
    );
    let after = context(&mut table, &ilse);

    assert_eq!(chosen["status"], "accepted", "{chosen}");
    assert!(
        !chosen["text"].as_str().unwrap().contains(REFUSED),
        "{chosen}"
    );
    assert_eq!(
        to_narrate["pending"]["question"], "Narrate what follows Ilse Varrow's choice.",
        "{to_narrate}"
    );
    assert!(
        to_narrate["notes"].to_string().contains(REFUSED),
        "{to_narrate}"
    );
    assert_eq!(early["status"], "refused", "{early}");
    assert_eq!(narrated["status"], "accepted", "{narrated}");
    let history = after["history"].to_string();
    assert!(
        history.contains("Ilse Varrow acts: Refuse, and keep watch"),
        "{history}"
    );
    assert!(
        history.contains("Lanterns bob on the far bank, and a horn sounds."),
        "{history}"
    );
    assert!(!history.contains(REFUSED), "{history}");
    assert_eq!(
        after["pending"],
        Value::Null,
        "The GM poses the next: {after}"
    );
}

#[test]
fn each_seat_does_only_its_own_part() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let (gm, ilse) = gm_and_ilse(&mut table);

    let pc_poses = ask(
        &mut table,
        json!({"op": "pose", "identity": ilse, "key": "p", "decision": 0, "question": "Me?"}),
    );
    ask(
        &mut table,
        json!({"op": "pose", "identity": gm, "key": "pose", "decision": 0, "question": "Well?"}),
    );
    let gm_chooses = ask(
        &mut table,
        json!({"op": "choose", "identity": gm, "key": "c", "decision": 1, "option": 1}),
    );
    let pc_narrates = ask(
        &mut table,
        json!({"op": "outcome", "identity": ilse, "key": "o", "decision": 1, "words": "I win."}),
    );

    for refused in [&pc_poses, &gm_chooses, &pc_narrates] {
        assert_eq!(refused["status"], "refused", "{refused}");
    }
    assert_eq!(
        pc_poses["reason"],
        "Nothing needs Ilse Varrow's response now."
    );
    assert_eq!(gm_chooses["reason"], "Nothing needs the GM's response now.");
    assert_eq!(
        pc_narrates["reason"],
        "Answer with one of the numbered options."
    );
}

#[test]
fn a_waiting_seat_is_answered_only_when_something_reaches_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let (gm, ilse) = gm_and_ilse(&mut table);
    context(&mut table, &ilse);

    let waiting = send(&mut table, json!({"op": "wait", "identity": ilse}));
    let before = answered(&waiting);
    context(&mut table, &gm);
    table.tend();
    let still = answered(&waiting);
    ask(
        &mut table,
        json!({"op": "pose", "identity": gm, "key": "pose", "decision": 0,
            "question": "The ferryman wants silver. Well?"}),
    );
    let woken = answered(&waiting).expect("The posed decision wakes Ilse's seat");

    assert_eq!(before, None, "Nothing had reached Ilse yet");
    assert_eq!(still, None, "The GM reading its seat reaches nobody");
    assert_eq!(woken["status"], "woken", "{woken}");
    assert_eq!(woken["view"]["pending"]["revision"], 1, "{woken}");
    assert_eq!(
        woken["view"]["pending"]["question"],
        "The ferryman wants silver. Well?"
    );
}

#[test]
fn a_waiting_gm_is_woken_by_the_pcs_choice_and_told_what_is_new() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let (gm, ilse) = gm_and_ilse(&mut table);
    ask(
        &mut table,
        json!({"op": "pose", "identity": gm, "key": "pose", "decision": 0, "question": "Well?"}),
    );

    let waiting = send(&mut table, json!({"op": "wait", "identity": gm}));
    let before = answered(&waiting);
    ask(
        &mut table,
        json!({"op": "speak", "identity": ilse, "key": "s", "heard": 0, "words": "Not tonight."}),
    );
    let woken = answered(&waiting).expect("Ilse's words reach the GM");
    let again = send(&mut table, json!({"op": "wait", "identity": gm}));
    let quiet = answered(&again);
    ask(
        &mut table,
        json!({"op": "choose", "identity": ilse, "key": "c", "decision": 1, "option": 2}),
    );
    let chosen = answered(&again).expect("Ilse's choice wakes the GM");

    assert_eq!(before, None);
    assert_eq!(woken["status"], "woken", "{woken}");
    assert_eq!(
        woken["new"],
        json!([{"speaker": "Ilse Varrow", "text": "Not tonight."}])
    );
    assert_eq!(quiet, None, "What the GM was told is not new again");
    assert_eq!(chosen["view"]["pending"]["revision"], 2, "{chosen}");
    assert!(
        chosen["new"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Ilse Varrow acts: Refuse"),
        "{chosen}"
    );
}

#[test]
fn a_wait_while_the_seats_own_response_is_owed_is_answered_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let (gm, _) = gm_and_ilse(&mut table);
    context(&mut table, &gm);

    let owed = ask(&mut table, json!({"op": "wait", "identity": gm}));

    assert_eq!(owed["status"], "yours", "{owed}");
    assert_eq!(owed["view"]["pending"]["revision"], 0, "{owed}");
}

#[test]
fn while_nobody_holds_the_gms_seat_the_scenes_words_stand_in_for_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let ilse = table.hand_over("ilse").unwrap();
    let ilse = joined(&mut table, &ilse);

    let view = context(&mut table, &ilse);
    let chosen = ask(
        &mut table,
        json!({"op": "choose", "identity": ilse, "key": "c", "decision": 1, "option": 2}),
    );

    assert!(
        view["history"][0]["text"]
            .as_str()
            .unwrap()
            .contains(FRAMING),
        "{view}"
    );
    assert_eq!(
        view["pending"]["question"],
        "The ferryman offers to take one passenger across tonight for a silver piece. \
         What does Ilse do?"
    );
    assert!(
        chosen["text"].as_str().unwrap().contains(REFUSED),
        "{chosen}"
    );
}

#[test]
fn a_store_from_before_the_gm_had_a_seat_resumes_with_its_decision_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("table.sqlite");
    first_schema_store(&path);

    let mut table = Table::open(&path).expect("The older store opens");
    let ilse = table.hand_over("ilse").unwrap();
    let ilse = joined(&mut table, &ilse);
    let view = context(&mut table, &ilse);

    assert!(
        view["history"][0]["text"]
            .as_str()
            .unwrap()
            .contains(FRAMING),
        "{view}"
    );
    assert_eq!(view["pending"]["revision"], 0, "{view}");
    assert_eq!(
        view["hearers"],
        json!(["Garrow Teague", "Maren Esk", "the GM"]),
        "{view}"
    );
    // Maren, whose seat the scene gained since, was at the table all along.
    let maren = table.hand_over("maren").unwrap();
    let maren = joined(&mut table, &maren);
    assert_eq!(
        context(&mut table, &maren)["history"],
        json!([{"speaker": null, "text": FRAMING}])
    );
}

/// A store as the table of ticket #12 left it: the framing told, Ilse's first decision
/// open at revision 0.
fn first_schema_store(path: &std::path::Path) {
    let store = rusqlite::Connection::open(path).unwrap();
    store
        .execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE events (seq INTEGER PRIMARY KEY, speaker TEXT,
                 audience TEXT NOT NULL, text TEXT NOT NULL);
             CREATE TABLE decision (id INTEGER PRIMARY KEY CHECK (id = 1),
                 revision INTEGER NOT NULL, step TEXT);
             CREATE TABLE controls (seat TEXT PRIMARY KEY, epoch INTEGER NOT NULL,
                 credential TEXT);
             CREATE TABLE requests (seat TEXT NOT NULL, key TEXT NOT NULL,
                 answer TEXT NOT NULL, PRIMARY KEY (seat, key));
             INSERT INTO meta VALUES ('schema', '1'), ('scene', 'hollins-reach/1');
             INSERT INTO decision VALUES (1, 0, 'ferry');
             INSERT INTO controls VALUES ('ilse', 0, NULL), ('garrow', 0, NULL);",
        )
        .unwrap();
    store
        .execute(
            "INSERT INTO events (speaker, audience, text) VALUES (NULL, 'ilse,garrow', ?1)",
            [FRAMING],
        )
        .unwrap();
}

#[test]
fn a_store_whose_seats_had_roles_but_no_gm_resumes_with_its_controls() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("table.sqlite");
    first_schema_store(&path);
    let store = rusqlite::Connection::open(&path).unwrap();
    store
        .execute_batch(
            "ALTER TABLE controls ADD COLUMN role TEXT NOT NULL DEFAULT 'pc';
             UPDATE controls SET epoch = 1, credential = 'kept' WHERE seat = 'garrow';
             UPDATE meta SET value = '2' WHERE key = 'schema';",
        )
        .unwrap();
    drop(store);

    let mut table = Table::open(&path).expect("The second-schema store opens");
    let garrow = joined(&mut table, "kept");
    let view = context(&mut table, &garrow);
    let gm = table
        .hand_over("gm")
        .expect("The GM's seat is the owner's to hand over");

    assert_eq!(view["pc"], "Garrow Teague", "{view}");
    assert!(
        view["history"][0]["text"]
            .as_str()
            .unwrap()
            .contains(FRAMING),
        "{view}"
    );
    assert!(!gm.is_empty());
}
