//! The end of a scene, through the table's request lines in this process: which seats a
//! sitting still waits for to read it. A seat has read the ending once the table has
//! answered its session's wait with it; a seat whose session is not at the table, because
//! it never joined, left or stopped waiting, is missing, and nothing waits for it.

mod support;

use campaign_table::admission::Client;
use campaign_table::scene::FREE_PLAY;
use campaign_table::{Answer, Caller, Clock, Table};
use serde_json::{Value, json};
use std::sync::mpsc::{Receiver, channel};
use support::free::{narration, opening, request};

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
    let credential = table.hand_over_to(seat, Client::named("claude")).unwrap();
    let joined = ask(table, json!({"op": "join", "credential": credential}));
    let identity = joined["identity"].as_str().unwrap().to_owned();
    ask(table, json!({"op": "context", "identity": identity}));
    identity
}

/// A wait whose client has gone, as a client that stopped waiting leaves it.
struct HungUp;

impl Answer for HungUp {
    fn send(self: Box<Self>, _line: String) {}

    fn hung_up(&self) -> bool {
        true
    }
}

#[test]
fn the_end_waits_only_for_the_seats_at_the_table_that_have_not_read_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("free-play.sqlite");
    let mut table =
        Table::open_scene(&store, &FREE_PLAY, Clock::manual()).expect("The table opens");
    let gm = seated(&mut table, "gm");
    let garrow = seated(&mut table, "garrow");
    let maren = seated(&mut table, "maren");
    table.sit("ilse");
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
    let said = ask(
        &mut table,
        json!({"op": "say", "identity": garrow, "key": "say-1", "beat": 1, "pass": true}),
    );
    assert_eq!(said["status"], "accepted", "{said}");
    // Garrow has had his say and waits; Maren's client stops waiting; the GM is about its
    // work and does not wait.
    let garrow_waits = send(&mut table, json!({"op": "wait", "identity": garrow}));
    table.receive(
        &json!({"op": "wait", "identity": maren}).to_string(),
        HungUp,
    );
    table.tend();
    assert!(
        garrow_waits.try_recv().is_err(),
        "Garrow's wait is held until something reaches him"
    );
    assert_eq!(
        table.yet_to_read_the_end(),
        Vec::<&str>::new(),
        "Nothing is to be read before the scene ends"
    );

    table
        .stop(ILSE, "stop-1")
        .expect("The owner ends the scene");

    let told: Value = serde_json::from_str(
        &garrow_waits
            .try_recv()
            .expect("Garrow's held wait is answered at the end"),
    )
    .unwrap();
    assert_eq!(told["view"]["ended"], true, "{told}");
    // Garrow has read it, and Maren is missing: the end waits for the GM alone.
    assert_eq!(table.yet_to_read_the_end(), ["gm"]);

    // The GM's next wait is answered at once with the end.
    let waited = ask(&mut table, json!({"op": "wait", "identity": gm}));
    assert_eq!(waited["view"]["ended"], true, "{waited}");
    assert_eq!(table.yet_to_read_the_end(), Vec::<&str>::new());
    // A wait asked after that, with nothing new, is answered that the scene has ended.
    let again = ask(&mut table, json!({"op": "wait", "identity": gm}));
    assert_eq!(again["status"], "ended", "{again}");
}

#[test]
fn a_seat_whose_session_stopped_waiting_is_at_the_table_again_once_it_calls() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("free-play.sqlite");
    let mut table =
        Table::open_scene(&store, &FREE_PLAY, Clock::manual()).expect("The table opens");
    let gm = seated(&mut table, "gm");
    let maren = seated(&mut table, "maren");
    table.sit("ilse");
    table.receive(
        &json!({"op": "wait", "identity": maren}).to_string(),
        HungUp,
    );
    table.tend();
    // Maren's session calls again, as a client that was interrupted and goes on does.
    ask(&mut table, json!({"op": "context", "identity": maren}));

    table
        .stop(ILSE, "stop-1")
        .expect("The owner ends the scene");

    assert_eq!(table.yet_to_read_the_end(), ["gm", "maren"]);
    let waited = ask(&mut table, json!({"op": "wait", "identity": gm}));
    assert_eq!(waited["view"]["ended"], true, "{waited}");
    assert_eq!(table.yet_to_read_the_end(), ["maren"]);
    let waited = ask(&mut table, json!({"op": "wait", "identity": maren}));
    assert_eq!(waited["view"]["ended"], true, "{waited}");
    assert_eq!(table.yet_to_read_the_end(), Vec::<&str>::new());
}
