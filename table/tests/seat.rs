//! A seat held by an agent session, through the table's request lines: the seam the
//! local socket will serve.

use campaign_table::{Console, Table};
use serde_json::{Value, json};

fn fresh_table(dir: &tempfile::TempDir) -> Table {
    Table::open(&dir.path().join("table.sqlite")).expect("The table opens")
}

fn ask(table: &mut Table, request: Value) -> Value {
    let answer = table.receive(&request.to_string());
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
    let mut owner = Console::new("ilse");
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
        "op": "choose", "identity": identity, "key": "first", "decision": 0, "option": 1,
    });

    let first = ask(&mut table, choose.clone());
    let retried = ask(&mut table, choose);
    let another = ask(
        &mut table,
        json!({"op": "choose", "identity": identity, "key": "second", "decision": 0, "option": 2}),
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
