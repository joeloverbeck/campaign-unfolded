//! A decision left open for hours, through the table's request lines and the owner's
//! seat, on a clock the test moves by hand: time passing changes nothing at the table,
//! and a wait ends only when something reaches its seat.

use campaign_table::admission::Client;
use campaign_table::waits::{self, Cause, Op};
use campaign_table::{Caller, Clock, Table};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

const THREE_HOURS: Duration = Duration::from_secs(3 * 60 * 60);

const ILSE: Caller = Caller::Owner { seat: "ilse" };

/// A table on a clock that moves only when the test moves it.
struct Waiting {
    _dir: tempfile::TempDir,
    store: PathBuf,
    /// The owner's diagnostics of the seats' waits and calls.
    waits: PathBuf,
    clock: Clock,
    table: Table,
}

impl Waiting {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("table.sqlite");
        let clock = Clock::manual();
        let mut table = Table::open_with_clock(&store, clock.clone()).expect("The table opens");
        let waits = dir.path().join("table.waits.jsonl");
        table
            .record_waits(&waits)
            .expect("The diagnostics are kept");
        Self {
            _dir: dir,
            store,
            waits,
            clock,
            table,
        }
    }

    fn ask(&mut self, request: Value) -> Value {
        let answer = self
            .send(request)
            .try_recv()
            .expect("The table answers at once");
        serde_json::from_str(&answer).expect("The table answers one JSON line")
    }

    /// Send `request`, whose answer the table may hold.
    fn send(&mut self, request: Value) -> Receiver<String> {
        let (reply, answer) = channel();
        self.table.receive(&request.to_string(), reply);
        answer
    }

    /// A session joined to the seat the owner hands over to `client`: its identity.
    fn seated(&mut self, seat: &str, client: &str) -> String {
        let credential = self
            .table
            .hand_over_to(seat, Client::named(client))
            .expect("The seat is handed over");
        let joined = self.ask(json!({"op": "join", "credential": credential}));
        joined["identity"]
            .as_str()
            .unwrap_or_else(|| panic!("Joined: {joined}"))
            .to_owned()
    }

    fn context(&mut self, identity: &str) -> Value {
        let context = self.ask(json!({"op": "context", "identity": identity}));
        assert_eq!(context["status"], "context", "{context}");
        context["view"].clone()
    }

    fn wait(&mut self, identity: &str) -> Receiver<String> {
        self.send(json!({"op": "wait", "identity": identity}))
    }

    /// The owner plays Ilse; Codex plays the GM and Claude Code plays Garrow. The GM has
    /// posed Ilse's first decision, which is the owner's to answer: the GM's and Garrow's
    /// sessions, which have read their seats.
    fn ilse_to_decide() -> (Self, String, String) {
        let mut waiting = Self::new();
        let gm = waiting.seated("gm", "codex");
        let garrow = waiting.seated("garrow", "claude");
        waiting.table.sit("ilse");
        let to_pose = waiting.context(&gm);
        let posed = waiting.ask(json!({"op": "pose", "identity": gm, "key": "pose",
            "decision": to_pose["pending"]["revision"], "question": "The ferryman waits. Well?"}));
        assert_eq!(posed["status"], "accepted", "{posed}");
        waiting.context(&garrow);
        (waiting, gm, garrow)
    }
}

fn answered(answer: &Receiver<String>) -> Option<Value> {
    match answer.try_recv() {
        Ok(line) => Some(serde_json::from_str(&line).expect("One JSON line")),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => panic!("The table dropped the wait unanswered"),
    }
}

#[test]
fn a_decision_left_open_for_hours_is_the_same_decision_and_the_table_is_unchanged() {
    let (mut waiting, gm, garrow) = Waiting::ilse_to_decide();
    let before = waiting.table.view(ILSE).expect("Ilse is the owner's");
    let gm_waits = waiting.wait(&gm);
    let garrow_waits = waiting.wait(&garrow);
    let kept = std::fs::read(&waiting.store).unwrap();

    waiting.clock.advance(THREE_HOURS);
    waiting.table.tend();
    let after = waiting.table.view(ILSE).expect("Ilse is still the owner's");
    let kept_after = std::fs::read(&waiting.store).unwrap();
    let gm_slept = answered(&gm_waits);
    let garrow_slept = answered(&garrow_waits);
    let decision = before.pending.as_ref().expect("Ilse must decide").revision;
    let chosen = waiting.table.choose(ILSE, "after-hours", decision, 1);

    assert_eq!(gm_slept, None, "Time alone woke the GM");
    assert_eq!(garrow_slept, None, "Time alone woke Garrow");
    assert_eq!(after, before, "Time alone changed what Ilse sees or may do");
    assert!(
        kept_after == kept,
        "Time alone changed what the table keeps"
    );
    assert_eq!(
        before.pending.as_ref().map(|pending| pending.options.len()),
        Some(2)
    );
    assert!(chosen.is_ok(), "{chosen:?}");
    let gm_woken = answered(&gm_waits).expect("Ilse's choice wakes the GM");
    assert_eq!(gm_woken["status"], "woken", "{gm_woken}");
    assert_eq!(
        gm_woken["view"]["pending"]["question"], "Narrate what follows Ilse Varrow's choice.",
        "{gm_woken}"
    );
    let garrow_woken = answered(&garrow_waits).expect("Ilse's act wakes Garrow, who sees it");
    assert_eq!(
        garrow_woken["new"],
        json!([{"speaker": null, "text": "Ilse Varrow acts: Pay the ferryman and cross tonight."}]),
        "{garrow_woken}"
    );
}

#[test]
fn a_question_put_to_one_pc_wakes_that_seat_alone_and_requests_that_change_nothing_wake_nobody() {
    let mut waiting = Waiting::new();
    let gm = waiting.seated("gm", "claude");
    let ilse = waiting.seated("ilse", "codex");
    let garrow = waiting.seated("garrow", "claude");
    let to_pose = waiting.context(&gm);
    waiting.context(&ilse);
    waiting.context(&garrow);
    let ilse_waits = waiting.wait(&ilse);
    let garrow_waits = waiting.wait(&garrow);
    let pose = json!({"op": "pose", "identity": gm, "key": "pose",
        "decision": to_pose["pending"]["revision"], "question": "Ilse, the ferryman waits. Well?"});

    let posed = waiting.ask(pose.clone());
    let ilse_woken = answered(&ilse_waits);
    let still_garrow = answered(&garrow_waits);
    let gm_waits = waiting.wait(&gm);
    // While Ilse decides, requests that change nothing at the table: a retry, reads, a
    // refused choice, the owner's diagnostics, and hours passing.
    let retried = waiting.ask(pose);
    waiting.context(&ilse);
    let refused = waiting.ask(json!({"op": "choose", "identity": ilse, "key": "c",
        "decision": 0, "option": 1}));
    waiting.table.controls();
    waiting.clock.advance(THREE_HOURS);
    waiting.table.tend();
    let gm_slept = answered(&gm_waits);
    let garrow_slept = answered(&garrow_waits);
    let spoken = waiting.ask(
        json!({"op": "speak", "identity": ilse, "key": "s", "heard": 0,
        "words": "Wait for me on the far bank."}),
    );

    assert_eq!(posed["status"], "accepted", "{posed}");
    let ilse_woken = ilse_woken.expect("The question wakes Ilse");
    assert_eq!(
        ilse_woken["view"]["pending"]["question"], "Ilse, the ferryman waits. Well?",
        "{ilse_woken}"
    );
    assert_eq!(still_garrow, None, "A question for Ilse alone woke Garrow");
    assert_eq!(retried, posed, "A retry gets its first answer");
    assert_eq!(refused["status"], "refused", "{refused}");
    assert_eq!(gm_slept, None, "Nothing new reached the GM");
    assert_eq!(garrow_slept, None, "Nothing new reached Garrow");
    assert_eq!(spoken["status"], "accepted", "{spoken}");
    for (seat, waits) in [("the GM", &gm_waits), ("Garrow", &garrow_waits)] {
        let woken = answered(waits).unwrap_or_else(|| panic!("Ilse's words wake {seat}"));
        assert_eq!(
            woken["new"],
            json!([{"speaker": "Ilse Varrow", "text": "Wait for me on the far bank."}]),
            "{woken}"
        );
    }
}

#[test]
fn the_owners_diagnostics_date_each_wait_say_what_woke_it_and_list_calls_made_with_nothing_to_do() {
    let (mut waiting, gm, garrow) = Waiting::ilse_to_decide();
    waiting.context(&garrow);
    let gm_waits = waiting.wait(&gm);
    let garrow_waits = waiting.wait(&garrow);
    waiting.clock.advance(THREE_HOURS);
    waiting.table.tend();
    let decision = waiting.table.view(ILSE).unwrap().pending.unwrap().revision;
    waiting.table.choose(ILSE, "late", decision, 2).unwrap();
    let gm_woken = answered(&gm_waits).expect("The GM is woken");
    answered(&garrow_waits).expect("Garrow is woken");

    let calls = waits::read(&waiting.waits).expect("The diagnostics read back");
    let kept = std::fs::read_to_string(&waiting.waits).unwrap();

    let wait = |seat: &str| {
        calls
            .iter()
            .find(|call| call.seat == seat && call.op == Op::Wait)
            .unwrap_or_else(|| panic!("No wait of {seat}'s in {calls:#?}"))
    };
    let ilse_moved = Some(Cause {
        seat: "ilse".to_owned(),
        by: "owner".to_owned(),
        op: None,
    });
    let (gm_wait, garrow_wait) = (wait("gm"), wait("garrow"));
    assert_eq!(gm_wait.client, Some(Client::Codex));
    assert_eq!(gm_wait.epoch, 1);
    assert!(gm_wait.held, "{gm_wait:?}");
    assert_eq!(gm_wait.answered - gm_wait.asked, 3 * 60 * 60 * 1000);
    assert_eq!(gm_wait.outcome, "woken");
    assert_eq!(gm_wait.woken_by, ilse_moved);
    assert_eq!(gm_wait.new, 1, "Ilse's act");
    assert_eq!(
        gm_wait.decision,
        gm_woken["view"]["pending"]["revision"].as_u64(),
        "The GM was told its decision"
    );
    assert_eq!(garrow_wait.client, Some(Client::ClaudeCode));
    assert_eq!(garrow_wait.answered - garrow_wait.asked, 3 * 60 * 60 * 1000);
    assert_eq!(garrow_wait.woken_by, ilse_moved);
    assert_eq!((garrow_wait.new, garrow_wait.decision), (1, None));
    let idle = |seat: &str| -> Vec<Op> {
        calls
            .iter()
            .filter(|call| call.seat == seat && call.idle())
            .map(|call| call.op)
            .collect()
    };
    assert_eq!(
        idle("garrow"),
        [Op::Context, Op::Wait],
        "Garrow looked again with nothing new, then waited: {calls:#?}"
    );
    assert_eq!(idle("gm"), [Op::Wait], "{calls:#?}");
    for private in ["ferryman", "Ilse Varrow", gm.as_str(), garrow.as_str()] {
        assert!(
            !kept.contains(private),
            "{private:?} in the diagnostics:\n{kept}"
        );
    }
}

/// AC-08 holds a decision pending for at least 30 minutes: the report counts a wait woken
/// at 30 minutes and leaves out one woken a second sooner.
#[test]
fn the_report_counts_the_waits_woken_after_30_minutes_or_more() {
    let (mut waiting, gm, garrow) = Waiting::ilse_to_decide();
    let gm_waits = waiting.wait(&gm);
    waiting.clock.advance(Duration::from_secs(1));
    let garrow_waits = waiting.wait(&garrow);
    waiting.clock.advance(Duration::from_secs(30 * 60 - 1));
    waiting.table.tend();
    let decision = waiting.table.view(ILSE).unwrap().pending.unwrap().revision;
    waiting
        .table
        .choose(ILSE, "half-hour", decision, 1)
        .unwrap();
    answered(&gm_waits).expect("The GM is woken");
    answered(&garrow_waits).expect("Garrow is woken");

    let report = waits::report(&waiting.store, &waits::read(&waiting.waits).unwrap()).unwrap();

    let gm_part = seat_part(&report, "Codex, seat gm");
    assert!(
        gm_part.contains("Waits held: 1; woken: 1; woken after 30 minutes or more: 1;"),
        "{gm_part}"
    );
    let garrow_part = seat_part(&report, "Claude Code, seat garrow");
    assert!(
        garrow_part.contains("Waits held: 1; woken: 1; woken after 30 minutes or more: 0;"),
        "{garrow_part}"
    );
}

#[test]
fn words_told_to_one_companion_wake_that_companion_and_the_gm_only() {
    let mut waiting = Waiting::new();
    let gm = waiting.seated("gm", "claude");
    let ilse = waiting.seated("ilse", "codex");
    let garrow = waiting.seated("garrow", "claude");
    let maren = waiting.seated("maren", "codex");
    let to_pose = waiting.context(&gm);
    for pc in [&ilse, &garrow, &maren] {
        waiting.context(pc);
    }
    let posed = waiting.ask(json!({"op": "pose", "identity": gm, "key": "pose",
        "decision": to_pose["pending"]["revision"], "question": "Well?"}));
    let gm_waits = waiting.wait(&gm);
    let garrow_waits = waiting.wait(&garrow);
    let maren_waits = waiting.wait(&maren);

    let told = waiting.ask(
        json!({"op": "confide", "identity": ilse, "key": "c", "heard": 0,
        "to": "Garrow", "words": "I can't swim."}),
    );
    let gm_slept = answered(&gm_waits);
    let maren_slept = answered(&maren_waits);
    let garrow_woken = answered(&garrow_waits);

    assert_eq!(posed["status"], "accepted", "{posed}");
    assert_eq!(told["status"], "accepted", "{told}");
    let gm_woken = gm_slept.expect("The GM hears what one PC tells another");
    assert_eq!(
        gm_woken["new"],
        json!([{"speaker": "Ilse Varrow", "text": "I can't swim.", "to": "Garrow Teague"}]),
        "{gm_woken}"
    );
    assert_eq!(maren_slept, None, "Words for Garrow woke Maren");
    let garrow_woken = garrow_woken.expect("Ilse's words to Garrow wake him");
    assert_eq!(
        garrow_woken["new"],
        json!([{"speaker": "Ilse Varrow", "text": "I can't swim.", "to": "you"}]),
        "{garrow_woken}"
    );
    let calls = waits::read(&waiting.waits).unwrap();
    let woken = calls
        .iter()
        .find(|call| call.seat == "garrow" && call.op == Op::Wait)
        .expect("Garrow's wait");
    assert_eq!(
        woken.woken_by,
        Some(Cause {
            seat: "ilse".to_owned(),
            by: "session".to_owned(),
            op: Some(Op::Confide),
        })
    );
}

#[test]
fn a_pcs_words_said_with_nothing_to_act_on_are_play_and_not_idle_calls() {
    let (mut waiting, gm, garrow) = Waiting::ilse_to_decide();
    let heard = lines(&waiting.context(&garrow));
    let gm_waits = waiting.wait(&gm);

    let said = waiting.ask(json!({"op": "speak", "identity": garrow, "key": "aloud",
        "heard": heard, "words": "Pay him, Ilse. I'll watch the rope."}));
    // Ilse, who holds the floor, answers, which gives Garrow another line; he reads it.
    let answered = waiting
        .table
        .speak(ILSE, "answer", heard + 1, "Not yet, Garrow.");
    let heard = lines(&waiting.context(&garrow));
    let told = waiting.ask(json!({"op": "confide", "identity": garrow, "key": "aside",
        "heard": heard, "to": "Ilse", "words": "Keep your knife close."}));
    waiting.context(&garrow);

    assert_eq!(said["status"], "accepted", "{said}");
    assert!(answered.is_ok(), "{answered:?}");
    assert_eq!(told["status"], "accepted", "{told}");
    drop(gm_waits);
    let calls = waits::read(&waiting.waits).unwrap();
    let idle: Vec<Op> = calls
        .iter()
        .filter(|call| call.seat == "garrow" && call.idle())
        .map(|call| call.op)
        .collect();
    assert_eq!(
        idle,
        [Op::Context, Op::Context],
        "Only Garrow's looks again with nothing new to see were idle: {calls:#?}"
    );
    let report = waits::report(&waiting.store, &calls).unwrap();
    let garrow_part = seat_part(&report, "Claude Code, seat garrow");
    assert!(
        garrow_part.contains("Idle calls besides held waits: 2 (get_context, get_context)."),
        "{garrow_part}"
    );
}

#[test]
fn a_session_leaving_its_seat_when_its_client_ends_is_not_an_idle_call() {
    let (mut waiting, _gm, garrow) = Waiting::ilse_to_decide();

    let left = waiting.ask(json!({"op": "leave", "identity": garrow}));

    assert_ne!(left["status"], "refused", "{left}");
    let calls = waits::read(&waiting.waits).unwrap();
    assert!(
        calls
            .iter()
            .any(|call| call.seat == "garrow" && call.op == Op::Leave),
        "The leave is in the diagnostics: {calls:#?}"
    );
    let report = waits::report(&waiting.store, &calls).unwrap();
    let garrow_part = seat_part(&report, "Claude Code, seat garrow");
    assert!(
        garrow_part.contains("Idle calls besides held waits: none."),
        "{garrow_part}"
    );
}

#[test]
fn once_the_scene_has_ended_the_table_refuses_new_words_and_tells_only_the_seat_that_spoke() {
    let (mut waiting, gm, garrow) = Waiting::ilse_to_decide();
    waiting.table.stop(ILSE, "stop").expect("The party stops");
    let heard = lines(&waiting.context(&garrow));
    let gm_before = waiting.context(&gm);
    let ilse_before = waiting.table.view(ILSE).unwrap();

    let said = waiting.ask(json!({"op": "speak", "identity": garrow, "key": "late",
        "heard": heard, "words": "Wait, we can still cross."}));
    let told = waiting.ask(
        json!({"op": "confide", "identity": garrow, "key": "late-aside",
        "heard": heard, "to": "Ilse", "words": "Come back tomorrow."}),
    );
    let narrated = waiting.ask(json!({"op": "speak", "identity": gm, "key": "epilogue",
        "heard": 0, "words": "The river runs on."}));

    for answer in [&said, &told, &narrated] {
        assert_eq!(answer["status"], "refused", "{answer}");
        assert_eq!(
            answer["reason"], "The scene has ended. There is nothing more to wait for.",
            "{answer}"
        );
    }
    assert_eq!(
        waiting.context(&gm),
        gm_before,
        "Refused words reached the GM"
    );
    assert_eq!(
        waiting.table.view(ILSE).unwrap(),
        ilse_before,
        "Refused words reached Ilse"
    );
    let garrow_after = waiting.context(&garrow);
    assert_eq!(lines(&garrow_after), heard, "{garrow_after}");
}

#[test]
fn a_refused_call_made_with_nothing_to_act_on_is_still_an_idle_call() {
    let (mut waiting, _gm, garrow) = Waiting::ilse_to_decide();
    // A choice on a decision that is not Garrow's to make.
    let stale = waiting.ask(json!({"op": "choose", "identity": garrow, "key": "stale",
        "decision": 0, "option": 1}));

    assert_eq!(stale["status"], "refused", "{stale}");
    let calls = waits::read(&waiting.waits).unwrap();
    let idle: Vec<Op> = calls
        .iter()
        .filter(|call| call.seat == "garrow" && call.idle())
        .map(|call| call.op)
        .collect();
    assert_eq!(
        idle,
        [Op::Choose],
        "Garrow's refused choice had nothing to act on: {calls:#?}"
    );
}

/// Words a seat sends after it has had its say are not said, and the call does nothing,
/// though lines it has not seen are waiting for it: the owner's report counts it idle.
#[test]
fn words_sent_after_a_seat_has_had_its_say_are_an_idle_call_even_with_lines_unseen() {
    let (mut waiting, gm, garrow) = Waiting::ilse_to_decide();
    let heard = lines(&waiting.context(&garrow));
    let said = waiting.ask(json!({"op": "speak", "identity": garrow, "key": "aloud",
        "heard": heard, "words": "Pay him, Ilse."}));
    // The GM's line reaches Garrow, who has had his say and does not look.
    let gm_heard = lines(&waiting.context(&gm));
    let narrated = waiting.ask(json!({"op": "speak", "identity": gm, "key": "aloud",
        "heard": gm_heard, "words": "The ferryman holds out a hand."}));
    let again = waiting.ask(json!({"op": "speak", "identity": garrow, "key": "again",
        "heard": heard + 1, "words": "Ilse?"}));

    assert_eq!(said["status"], "accepted", "{said}");
    assert_eq!(narrated["status"], "accepted", "{narrated}");
    assert_eq!(again["status"], "later", "{again}");
    let calls = waits::read(&waiting.waits).unwrap();
    let not_said = calls
        .iter()
        .find(|call| call.seat == "garrow" && call.outcome == "later")
        .unwrap_or_else(|| panic!("Garrow's words not said: {calls:#?}"));
    assert_eq!(not_said.unseen, 1, "{not_said:#?}");
    assert!(not_said.idle(), "{not_said:#?}");
    let report = waits::report(&waiting.store, &calls).unwrap();
    let garrow_part = seat_part(&report, "Claude Code, seat garrow");
    // Garrow's second look, with nothing new to see, is idle too.
    assert!(
        garrow_part.contains("Idle calls besides held waits: 2 (get_context, speak)."),
        "{garrow_part}"
    );
    assert!(
        garrow_part
            .lines()
            .any(|line| line.trim_start().starts_with("! ")
                && line.contains("speak, answered at once: not said, as it had had its say")),
        "{garrow_part}"
    );
}

/// Once the scene has ended there is nothing to wait for, and the table says so; a call a
/// seat makes after that, with nothing new to see, is the client not stopping rather than
/// what waiting during play costs, so the owner's report counts it apart.
#[test]
fn calls_after_the_scene_ended_are_reported_apart_from_idle_calls_during_play() {
    let (mut waiting, _gm, garrow) = Waiting::ilse_to_decide();
    let stale = waiting.ask(json!({"op": "choose", "identity": garrow, "key": "stale",
        "decision": 0, "option": 1}));
    waiting.table.stop(ILSE, "stop").expect("The party stops");
    // Reading the ending is not idle: it was news to Garrow.
    let heard = lines(&waiting.context(&garrow));
    let waited = answered(&waiting.wait(&garrow)).expect("A wait after the end is answered");
    let late = waiting.ask(json!({"op": "speak", "identity": garrow, "key": "late",
        "heard": heard, "words": "Wait, we can still cross."}));

    assert_eq!(stale["status"], "refused", "{stale}");
    assert_eq!(waited["status"], "ended", "{waited}");
    assert_eq!(late["status"], "refused", "{late}");
    let calls = waits::read(&waiting.waits).unwrap();
    let garrow_calls = |kind: fn(&waits::Call) -> bool| -> Vec<Op> {
        calls
            .iter()
            .filter(|call| call.seat == "garrow" && kind(call))
            .map(|call| call.op)
            .collect()
    };
    assert_eq!(garrow_calls(waits::Call::idle), [Op::Choose], "{calls:#?}");
    assert_eq!(
        garrow_calls(waits::Call::after_end),
        [Op::Wait, Op::Speak],
        "{calls:#?}"
    );
    let report = waits::report(&waiting.store, &calls).unwrap();
    let garrow_part = seat_part(&report, "Claude Code, seat garrow");
    assert!(
        garrow_part.contains("Idle calls besides held waits: 1 (choose_option)."),
        "{garrow_part}"
    );
    assert!(
        garrow_part.contains(
            "Calls after the scene ended: 2 (wait_for_event, speak); \
             more than the one call that reads the ending."
        ),
        "{garrow_part}"
    );
    let gm_part = seat_part(&report, "Codex, seat gm");
    assert!(
        gm_part.contains("Calls after the scene ended: none."),
        "{gm_part}"
    );
}

/// A seat whose client calls once more after the scene ended, and reads there that it has,
/// did what is expected of it: the report does not flag that one call.
#[test]
fn the_one_call_that_reads_the_ending_is_not_flagged() {
    let (mut waiting, _gm, garrow) = Waiting::ilse_to_decide();
    waiting.table.stop(ILSE, "stop").expect("The party stops");
    waiting.context(&garrow);
    let waited = answered(&waiting.wait(&garrow)).expect("A wait after the end is answered");

    assert_eq!(waited["status"], "ended", "{waited}");
    let report = waits::report(&waiting.store, &waits::read(&waiting.waits).unwrap()).unwrap();
    let garrow_part = seat_part(&report, "Claude Code, seat garrow");
    assert!(
        garrow_part
            .lines()
            .any(|line| line == "  Calls after the scene ended: 1 (wait_for_event)."),
        "{garrow_part}"
    );
}

#[test]
fn superseded_calls_and_leave_after_take_back_keep_the_outgoing_sessions_client() {
    let (mut waiting, _gm, garrow) = Waiting::ilse_to_decide();
    waiting
        .table
        .take_back("garrow")
        .expect("The owner takes back Garrow");

    let late = waiting.ask(json!({"op": "context", "identity": garrow}));
    let left = waiting.ask(json!({"op": "leave", "identity": garrow}));

    assert_eq!(late["status"], "refused", "{late}");
    assert_eq!(left["status"], "left", "{left}");
    let calls = waits::read(&waiting.waits).unwrap();
    let garrow_calls: Vec<&waits::Call> =
        calls.iter().filter(|call| call.seat == "garrow").collect();
    assert!(
        garrow_calls
            .iter()
            .any(|call| call.op == Op::Context && call.outcome == "superseded"),
        "Superseded get_context must be recorded: {garrow_calls:#?}"
    );
    assert!(
        garrow_calls.iter().any(|call| call.op == Op::Leave),
        "Outgoing leave must be recorded: {garrow_calls:#?}"
    );
    for call in &garrow_calls {
        assert_eq!(
            call.client,
            Some(Client::ClaudeCode),
            "Every outgoing call must stay attributed to Claude Code: {call:#?}"
        );
    }
    let report = waits::report(&waiting.store, &calls).unwrap();
    assert!(
        !report.contains("No client named"),
        "Taken-back session must not split into No client named:\n{report}"
    );
    let garrow_part = seat_part(&report, "Claude Code, seat garrow");
    assert!(
        garrow_part.contains("get_context, answered at once: superseded"),
        "{garrow_part}"
    );
    assert!(
        garrow_part.contains("(its MCP server left: the client ended), answered at once: left"),
        "{garrow_part}"
    );
}

#[test]
fn superseded_calls_and_leave_after_hand_over_to_another_client_keep_the_outgoing_sessions_client()
{
    let mut waiting = Waiting::new();
    let codex_gm = waiting.seated("gm", "codex");
    waiting.context(&codex_gm);
    let claude_gm = waiting.seated("gm", "claude");

    let late = waiting.ask(json!({"op": "context", "identity": codex_gm}));
    let left = waiting.ask(json!({"op": "leave", "identity": codex_gm}));
    waiting.context(&claude_gm);

    assert_eq!(late["status"], "refused", "{late}");
    assert_eq!(left["status"], "left", "{left}");
    let calls = waits::read(&waiting.waits).unwrap();
    let epoch1: Vec<&waits::Call> = calls
        .iter()
        .filter(|call| call.seat == "gm" && call.epoch == 1)
        .collect();
    let epoch2: Vec<&waits::Call> = calls
        .iter()
        .filter(|call| call.seat == "gm" && call.epoch == 2)
        .collect();
    assert!(
        epoch1
            .iter()
            .any(|call| call.op == Op::Context && call.outcome == "superseded"),
        "Outgoing superseded get_context must be recorded: {epoch1:#?}"
    );
    assert!(
        epoch1.iter().any(|call| call.op == Op::Leave),
        "Outgoing leave must be recorded: {epoch1:#?}"
    );
    assert!(
        !epoch2.is_empty(),
        "Incoming session call must be recorded: {calls:#?}"
    );
    for call in &epoch1 {
        assert_eq!(
            call.client,
            Some(Client::Codex),
            "Epoch 1 call must stay attributed to Codex: {call:#?}"
        );
    }
    for call in &epoch2 {
        assert_eq!(
            call.client,
            Some(Client::ClaudeCode),
            "Epoch 2 call must be attributed to Claude Code: {call:#?}"
        );
    }
    let report = waits::report(&waiting.store, &calls).unwrap();
    let codex_part = seat_part(&report, "Codex, seat gm");
    assert!(
        codex_part.contains("Controller 1")
            && codex_part.contains("get_context, answered at once: superseded")
            && codex_part
                .contains("(its MCP server left: the client ended), answered at once: left")
            && !codex_part.contains("Controller 2"),
        "{codex_part}"
    );
    let claude_part = seat_part(&report, "Claude Code, seat gm");
    assert!(
        claude_part.contains("Controller 2")
            && !claude_part.contains("Controller 1")
            && !claude_part.contains("superseded")
            && !claude_part.contains("its MCP server left"),
        "{claude_part}"
    );
}

/// The part of the owner's report `report` that the heading `heading` starts, up to the
/// next client's seat.
fn seat_part<'a>(report: &'a str, heading: &str) -> &'a str {
    let start = report
        .find(heading)
        .unwrap_or_else(|| panic!("No {heading} in:\n{report}"));
    report[start..].split("\n\n").next().unwrap()
}

/// How many lines a seat's view holds.
fn lines(view: &Value) -> usize {
    view["history"].as_array().map_or(0, Vec::len)
}
