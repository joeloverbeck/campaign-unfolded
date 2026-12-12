//! A seat held by an agent session, through the table's request lines: the seam the
//! local socket serves.

use campaign_table::{Console, Table};
use serde_json::{Value, json};

fn fresh_table(dir: &tempfile::TempDir) -> Table {
    Table::open(&dir.path().join("table.sqlite")).expect("The table opens")
}

fn ask(table: &mut Table, request: Value) -> Value {
    let (reply, answer) = std::sync::mpsc::channel();
    table.receive(&request.to_string(), reply);
    let answer = answer.try_recv().expect("The table answers at once");
    serde_json::from_str(&answer).expect("The table answers one JSON line")
}

fn join(table: &mut Table, credential: &str) -> Value {
    ask(table, json!({"op": "join", "credential": credential}))
}

#[test]
fn a_session_claims_a_handed_over_seat_and_reads_the_owners_consequence() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table
        .hand_over("garrow")
        .expect("Garrow's seat is handed over");
    let joined = join(&mut table, &credential);
    let identity = joined["identity"].as_str().expect("An identity").to_owned();
    let mut owner = Console::sit(&mut table, "ilse");
    owner.show(&table);
    owner.enter(&mut table, "/choose 1");

    let context = ask(&mut table, json!({"op": "context", "identity": identity}));

    assert_eq!(joined["status"], "joined", "{joined}");
    assert_eq!(context["view"]["pc"], "Garrow Teague", "{context}");
    let history = context["view"]["history"].to_string();
    assert!(
        history.contains("Ilse Varrow acts: Pay the ferryman"),
        "{history}"
    );
    assert!(
        history.contains("Halfway across, the guide rope snaps."),
        "{history}"
    );
    assert_eq!(context["view"]["pending"], Value::Null, "{context}");
}

#[test]
fn a_held_seat_refuses_a_second_session() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table.hand_over("garrow").unwrap();
    join(&mut table, &credential);

    let second = join(&mut table, &credential);

    assert_eq!(second["status"], "refused", "{second}");
}

#[test]
fn a_credential_that_names_no_handed_over_seat_is_refused_without_naming_a_seat() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    table.hand_over("garrow").unwrap();

    let refused = join(&mut table, "not-a-credential");

    assert_eq!(refused["status"], "refused", "{refused}");
    let reason = refused["reason"].as_str().unwrap();
    assert!(
        !reason.contains("Garrow") && !reason.contains("Ilse"),
        "{reason}"
    );
}

#[test]
fn a_retried_choice_gets_its_first_answer_and_records_one_consequence() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table.hand_over("ilse").unwrap();
    let joined = join(&mut table, &credential);
    let identity = joined["identity"].as_str().unwrap().to_owned();
    let choose = json!({
        "op": "choose", "identity": identity, "key": "first", "decision": 1, "option": 1,
    });

    let first = ask(&mut table, choose.clone());
    let retried = ask(&mut table, choose);
    let another = ask(
        &mut table,
        json!({"op": "choose", "identity": identity, "key": "second", "decision": 1, "option": 2}),
    );
    let context = ask(&mut table, json!({"op": "context", "identity": identity}));

    assert_eq!(first["status"], "accepted", "{first}");
    assert_eq!(retried, first);
    assert_eq!(another["status"], "refused", "{another}");
    let history = context["view"]["history"].to_string();
    assert_eq!(
        history
            .matches("Halfway across, the guide rope snaps.")
            .count(),
        1,
        "{history}"
    );
    assert!(!history.contains("torches gather"), "{history}");
}

/// While the scene's authored words stand in for the GM, the PC's choice that ends the
/// scene gets the ending in its answer, and with it what every other seat's view says.
#[test]
fn the_choice_that_ends_the_scene_with_the_stand_in_gm_tells_its_seat_nothing_more_will_come() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table.hand_over("ilse").unwrap();
    let joined = join(&mut table, &credential);
    let identity = joined["identity"].as_str().unwrap().to_owned();

    let first = ask(
        &mut table,
        json!({"op": "choose", "identity": identity, "key": "first", "decision": 1, "option": 1}),
    );
    let last = ask(
        &mut table,
        json!({"op": "choose", "identity": identity, "key": "last", "decision": 2, "option": 1}),
    );

    assert_eq!(first["status"], "accepted", "{first}");
    assert!(
        !first["text"]
            .as_str()
            .unwrap()
            .contains("nothing more to wait for"),
        "{first}"
    );
    assert_eq!(last["status"], "accepted", "{last}");
    assert!(
        last["text"]
            .as_str()
            .unwrap()
            .ends_with("\nThe scene has ended. There is nothing more to wait for."),
        "{last}"
    );
}

#[test]
fn the_session_holding_a_seat_gets_its_identity_back_when_its_bridge_starts_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let ilse = table.hand_over("ilse").unwrap();
    let garrow = table.hand_over("garrow").unwrap();
    let session = "CLAUDE_CODE_SESSION_ID=one";
    let join_as = |table: &mut Table, credential: &str, session: &str| {
        ask(
            table,
            json!({"op": "join", "credential": credential, "session": session}),
        )
    };
    let first = join_as(&mut table, &ilse, session);

    let again = join_as(&mut table, &ilse, session);
    let other_seat = join_as(&mut table, &garrow, session);
    let other_session = join_as(&mut table, &ilse, "CLAUDE_CODE_SESSION_ID=two");

    assert_eq!(first["status"], "joined", "{first}");
    assert_eq!(again["status"], "joined", "{again}");
    assert_eq!(again["identity"], first["identity"]);
    assert_eq!(other_seat["status"], "refused", "{other_seat}");
    assert_eq!(other_session["status"], "refused", "{other_session}");
}

#[test]
fn a_table_kept_before_controls_recorded_their_role_resumes_with_its_seat_handed_over() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("table.sqlite");
    // A table as the first schema kept it: the follow-up open and Garrow handed over.
    rusqlite::Connection::open(&path)
        .unwrap()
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
             INSERT INTO events (speaker, audience, text)
                 VALUES (NULL, 'ilse,garrow', 'Rain has swollen the river.');
             INSERT INTO decision VALUES (1, 1, 'horn');
             INSERT INTO controls VALUES ('ilse', 0, NULL), ('garrow', 1, 'kept');",
        )
        .unwrap();

    let mut table = Table::open(&path).expect("The kept table opens");
    let joined = join(&mut table, "kept");
    let identity = joined["identity"].as_str().unwrap_or_default().to_owned();
    let context = ask(&mut table, json!({"op": "context", "identity": identity}));
    let shown = Console::sit(&mut table, "ilse").show(&table);

    assert_eq!(joined["status"], "joined", "{joined}");
    assert_eq!(context["view"]["pc"], "Garrow Teague", "{context}");
    assert!(
        shown.contains("Needs your response (decision 1): The horn sounds again."),
        "{shown}"
    );
}
