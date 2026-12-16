//! Handing a seat to a new controller in the middle of the scene, at the running table:
//! the `campaign-table` process with the owner typing at its console, and the real
//! `campaign-seat` bridge driven by scripted MCP clients standing in for agent sessions.
//! Control changes after a choice has had its consequence and before the next answer.

mod support;

use campaign_table::admission::Client;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);

/// The refusal a session gets once its seat has a new controller.
const SUPERSEDED: &str = "This session no longer controls its seat.";

/// In Garrow's confidence, which he alone is given: what he saw the ferryman do.
const CONFIDENCE: &str = "cut it half through";
/// In the GM's own fact.
const GM_FACT: &str = "stolen grain";
/// What Garrow tells Ilse privately.
const CLAIM: &str = "Don't trust that rope tonight, Ilse.";
/// What Garrow tells Maren privately: a confidence between Ilse's companions.
const SIBLING: &str = "I watched him cut it half through at dusk. Keep it between us.";

/// Words that would tell a seat who or what holds another seat, or its own.
const CONTROL_WORDS: [&str; 10] = [
    "claude",
    "codex",
    "owner",
    "human",
    "console",
    "controller",
    "agent",
    "you, at",
    "taken back",
    "handed",
];

/// The owner at a running table: what they type, and everything the table has shown them.
struct Owner {
    table: Child,
    typing: ChildStdin,
    shown: Arc<Mutex<String>>,
    read: usize,
}

impl Owner {
    fn launch(data: &Path, args: &[&str]) -> Self {
        Self::launch_with(data, args, &[])
    }

    /// Launch the table with `env` over the owner's environment.
    fn launch_with(data: &Path, args: &[&str], env: &[(&str, PathBuf)]) -> Self {
        let mut table = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
            .args(args)
            .env("XDG_DATA_HOME", data)
            .envs(env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("The table starts");
        let typing = table.stdin.take().unwrap();
        let mut output = table.stdout.take().unwrap();
        let shown = Arc::new(Mutex::new(String::new()));
        let filling = shown.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(read) = output.read(&mut chunk) {
                if read == 0 {
                    break;
                }
                filling
                    .lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(&chunk[..read]));
            }
        });
        Self {
            table,
            typing,
            shown,
            read: 0,
        }
    }

    fn types(&mut self, line: &str) {
        writeln!(self.typing, "{line}").unwrap();
        self.typing.flush().unwrap();
    }

    /// Wait until the table shows `text` after what was already read: what it showed up
    /// to and including `text`.
    fn sees(&mut self, text: &str) -> String {
        let started = Instant::now();
        loop {
            let shown = self.shown.lock().unwrap().clone();
            if let Some(at) = shown[self.read..].find(text) {
                let seen = shown[self.read..self.read + at + text.len()].to_owned();
                self.read += at + text.len();
                return seen;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The owner never saw {text:?} after:\n{}",
                &shown[self.read..]
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The launch file of the seat the table names `name`, as it showed it for the
    /// stand-in.
    fn seat_file(&mut self, name: &str) -> PathBuf {
        self.sees(&format!("{name}'s seat is handed over"));
        self.sees("campaign-seat --seat ");
        PathBuf::from(self.sees("\n").trim())
    }

    /// The launch file of the seat the table names `name`, as it showed it for a client's
    /// session.
    fn launch_file(&mut self, name: &str) -> PathBuf {
        self.sees(&format!("{name}'s seat is handed over"));
        self.sees("campaign-seat --launch ");
        PathBuf::from(self.sees("\n").trim())
    }

    /// Ask who plays each seat until the owner's diagnostics show `text`: the last answer.
    fn until_seats(&mut self, text: &str) -> String {
        let started = Instant::now();
        loop {
            self.types("/seats");
            self.sees("Seats (only you see this):");
            let seats = self.sees("> ");
            if seats.contains(text) {
                return seats;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The owner never saw {text:?} in:\n{seats}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The owner leaves the table, which closes: they type `/quit` again where the table
    /// first says what quitting leaves open.
    fn leaves(mut self) {
        let (shown, read) = (&self.shown, self.read);
        let typing = &mut self.typing;
        support::leave(
            &mut self.table,
            || shown.lock().unwrap()[read..].to_owned(),
            |line| {
                writeln!(typing, "{line}").unwrap();
                typing.flush().unwrap();
            },
        );
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        let _ = self.table.kill();
        let _ = self.table.wait();
    }
}

/// A scripted MCP client running the real bridge for one seat, as Claude Code or Codex
/// would launch it, keeping every line the bridge told it.
struct Agent {
    bridge: Child,
    requests: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
    next: u64,
    told: Vec<String>,
}

impl Agent {
    /// The stand-in's bridge, as the owner starts it by hand.
    fn launch(seat: &Path) -> Self {
        let mut bridge = Command::new(env!("CARGO_BIN_EXE_campaign-seat"));
        bridge
            .arg("--seat")
            .arg(seat)
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID");
        Self::start(bridge)
    }

    /// The bridge of a client's seat as the client session `session` of Claude Code
    /// starts it from the profile its launcher wrote: the session's own identifier is in
    /// its environment.
    fn admitted(seat: &Path, session: &str) -> Self {
        Self::admitted_as(seat, "CLAUDE_CODE_SESSION_ID", session)
    }

    /// The bridge of a client's seat with `variable` set to `session`, as Claude Code
    /// (`CLAUDE_CODE_SESSION_ID`) or Codex (`CODEX_THREAD_ID`) gives its tool server.
    fn admitted_as(seat: &Path, variable: &str, session: &str) -> Self {
        let mut bridge = support::profile_server(seat);
        bridge.env(variable, session);
        Self::start(bridge)
    }

    fn start(mut bridge: Command) -> Self {
        let mut bridge = bridge
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("The bridge starts");
        let requests = bridge.stdin.take();
        let answers = BufReader::new(bridge.stdout.take().unwrap());
        let mut agent = Self {
            bridge,
            requests,
            answers,
            next: 0,
            told: Vec::new(),
        };
        agent.sends(
            "initialize",
            json!({"protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "scripted", "version": "0"}}),
        );
        agent.reads();
        agent
    }

    /// Send one request without reading its answer: its id.
    fn sends(&mut self, method: &str, params: Value) -> u64 {
        self.next += 1;
        let message =
            json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        let requests = self.requests.as_mut().expect("The bridge's input is open");
        writeln!(requests, "{message}").unwrap();
        requests.flush().unwrap();
        self.next
    }

    /// The next answer the bridge gives.
    fn reads(&mut self) -> Value {
        let mut line = String::new();
        self.answers.read_line(&mut line).unwrap();
        self.told.push(line.clone());
        serde_json::from_str(&line).expect("One JSON-RPC message a line")
    }

    /// Call `tool`: its text, and whether the tool reported an error.
    fn calls(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let id = self.sends("tools/call", json!({"name": tool, "arguments": arguments}));
        let answer = self.reads();
        assert_eq!(answer["id"], id, "{answer}");
        text(&answer)
    }

    /// Start waiting for the table, without reading the answer.
    fn waits(&mut self) -> u64 {
        self.sends(
            "tools/call",
            json!({"name": "wait_for_event", "arguments": {}}),
        )
    }

    /// The client cancels its request `id`, as when the person at it interrupts a turn.
    fn cancels(&mut self, id: u64) {
        let message = json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
            "params": {"requestId": id, "reason": "Interrupted."}});
        let requests = self.requests.as_mut().expect("The bridge's input is open");
        writeln!(requests, "{message}").unwrap();
        requests.flush().unwrap();
    }

    /// The answer to the wait `id`, when it comes.
    fn woken(&mut self, id: u64) -> (String, bool) {
        let answer = self.reads();
        assert_eq!(answer["id"], id, "{answer}");
        text(&answer)
    }

    /// The client ends, closing its tool server's input.
    fn ends(&mut self) {
        self.requests = None;
    }

    /// Everything the bridge told this session.
    fn everything(&self) -> String {
        self.told.join("")
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.bridge.kill();
        let _ = self.bridge.wait();
    }
}

/// A tool call's text, and whether it reported an error.
fn text(answer: &Value) -> (String, bool) {
    let result = &answer["result"];
    let text = result["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("Text content: {answer}"))
        .to_owned();
    (text, result["isError"] == true)
}

/// The number that follows `label` in a seat's view.
fn number_after(view: &str, label: &str) -> u64 {
    let at = view
        .find(label)
        .unwrap_or_else(|| panic!("No {label:?} in:\n{view}"))
        + label.len();
    view[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or_else(|_| panic!("No number after {label:?} in:\n{view}"))
}

/// Check that `refusal` names no seat and nobody who holds one.
fn names_nobody(refusal: &str) {
    let lower = refusal.to_lowercase();
    for name in ["ilse", "garrow", "maren", "the gm"] {
        assert!(!lower.contains(name), "{name:?} in {refusal:?}");
    }
    names_no_controller(refusal);
}

/// Check that what a seat was told says nothing of who or what holds a seat.
fn names_no_controller(told: &str) {
    let lower = told.to_lowercase();
    for word in CONTROL_WORDS {
        assert!(!lower.contains(word), "{word:?} in {told}");
    }
}

#[test]
fn the_owner_takes_back_a_pc_after_its_consequence_and_its_session_can_no_longer_act() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--seat", "garrow", "--hand-over", "ilse"]);
    let seat = owner.seat_file("Ilse Varrow");
    owner.sees("Nothing needs your response now.");
    let mut outgoing = Agent::launch(&seat);
    let (context, _) = outgoing.calls("get_context", json!({}));
    let first = json!({"decision": number_after(&context, "(decision "), "option": 2});
    outgoing.calls("choose_option", first.clone());
    owner.sees("torches gather on the far bank");
    let (follow_up, _) = outgoing.calls("get_context", json!({}));
    let open = number_after(&follow_up, "(decision ");
    owner.until_seats("Ilse Varrow: handed over, held by a session: connected");

    // The session is still thinking over the follow-up when the owner takes it back.
    owner.types("/take-back ilse");
    let taken = owner.sees("> ");
    let (late, late_refused) =
        outgoing.calls("choose_option", json!({"decision": open, "option": 1}));
    let (retried, retry_refused) = outgoing.calls("choose_option", first);
    let (rejoined, rejoin_refused) = Agent::launch(&seat).calls("get_context", json!({}));
    let seats = owner.until_seats("Ilse Varrow: you, at this console");
    owner.types("/choose 2");
    let answered = owner.sees("The scene has ended.");
    owner.leaves();
    // The table again, as Garrow, who heard everything Ilse did aloud.
    let mut owner = Owner::launch(data.path(), &["--seat", "garrow"]);
    let heard = owner.sees("The scene has ended.");
    owner.leaves();

    assert!(taken.contains("You are playing Ilse Varrow."), "{taken}");
    assert!(
        taken.contains("Ilse settles beneath the alders to watch."),
        "The consequence stays with the seat: {taken}"
    );
    assert!(
        taken.contains(&format!(
            "Needs your response (decision {open}): The horn sounds again."
        )),
        "The decision stays open, unchanged: {taken}"
    );
    for (refusal, refused) in [(&late, late_refused), (&retried, retry_refused)] {
        assert!(refused, "{refusal}");
        assert_eq!(refusal, SUPERSEDED);
        names_nobody(refusal);
    }
    assert!(rejoin_refused, "{rejoined}");
    names_nobody(&rejoined);
    assert!(
        seats.contains("Ilse Varrow: you, at this console"),
        "{seats}"
    );
    assert!(
        answered.contains("Ilse Varrow acts: Stay hidden and watch the torches."),
        "{answered}"
    );
    assert_eq!(heard.matches("Ilse Varrow acts:").count(), 2, "{heard}");
    assert_eq!(heard.matches("Ilse settles beneath").count(), 1, "{heard}");
    assert!(!heard.contains("Cross on the ferry now."), "{heard}");
}

#[test]
fn the_owner_hands_their_pc_over_after_its_consequence_and_a_fresh_session_makes_the_next_choice() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--seat", "ilse", "--hand-over", "garrow"]);
    let garrow_file = owner.seat_file("Garrow Teague");
    owner.sees("Needs your response (decision 1)");
    let mut garrow = Agent::launch(&garrow_file);
    let (garrow_sees, _) = garrow.calls("get_context", json!({}));
    let heard = number_after(&garrow_sees, "You have heard ");
    garrow.calls(
        "speak",
        json!({"words": CLAIM, "heard": heard, "to": "Ilse"}),
    );
    owner.sees(CLAIM);
    // Ilse, who holds the floor, answers aloud, which gives Garrow another line.
    owner.types("Then I'll mind the rope.");
    owner.sees("Heard by Garrow Teague, Maren Esk and the GM.");
    garrow.calls(
        "speak",
        json!({"words": SIBLING, "heard": heard, "to": "Maren"}),
    );
    owner.sees("> ");
    owner.types("/choose 1");
    let consequence = owner.sees("The raft is drifting toward the weir.");

    // Before Ilse answers the follow-up, the owner gives her seat to an agent session.
    owner.types("/hand-over ilse");
    let ilse_file = owner.seat_file("Ilse Varrow");
    let handed = owner.sees("> ");
    owner.types("/choose 1");
    let released = owner.sees("> ");
    owner.types("/sit maren");
    let watching = owner.sees("> ");
    let mut incoming = Agent::launch(&ilse_file);
    let (picked_up, _) = incoming.calls("get_context", json!({}));
    let decision = number_after(&picked_up, "(decision ");
    // The incoming player acts on the rope's fate, and keeps Garrow's warning to herself.
    let heard = number_after(&picked_up, "You have heard ");
    let (said, _) = incoming.calls(
        "speak",
        json!({"words": "The rope's gone. I'm poling for the bank!", "heard": heard}),
    );
    let choice = json!({"decision": decision, "option": 1});
    let (chosen, chose_failed) = incoming.calls("choose_option", choice.clone());
    let (again, again_failed) = incoming.calls("choose_option", choice);
    let ended = owner.sees("The scene has ended.");
    let (after, _) = incoming.calls("get_context", json!({}));
    incoming.ends();
    owner.sees("Only you see this: Ilse Varrow's session has ended.");
    let restart = owner.sees("\n");
    owner.sees("To stand in for it by hand again: ");
    let fresh = owner.sees("\n");
    owner.leaves();

    assert!(
        consequence.contains("Halfway across, the guide rope snaps."),
        "{consequence}"
    );
    let open = number_after(&consequence, "(decision ");
    assert!(handed.contains("Ilse Varrow is handed over."), "{handed}");
    assert!(
        released.contains("Ilse Varrow is handed over."),
        "{released}"
    );
    assert!(!released.contains("acts:"), "{released}");
    assert!(
        watching.contains("You are playing Maren Esk."),
        "{watching}"
    );
    assert!(watching.contains(SIBLING), "{watching}");
    // The fresh session picks up Ilse's seat from the table alone.
    assert_eq!(decision, open, "{picked_up}");
    assert!(
        picked_up.contains("You are playing Ilse Varrow."),
        "{picked_up}"
    );
    assert!(
        picked_up.contains("Ilse Varrow acts: Pay the ferryman and cross tonight."),
        "{picked_up}"
    );
    assert!(picked_up.contains("guide rope snaps"), "{picked_up}");
    assert!(
        picked_up.contains(&format!("Garrow Teague, privately to you: \"{CLAIM}\"")),
        "{picked_up}"
    );
    assert!(
        picked_up.contains("The raft is drifting toward the weir."),
        "{picked_up}"
    );
    for kept in [CONFIDENCE, GM_FACT, SIBLING] {
        assert!(
            !incoming.everything().contains(kept),
            "{kept:?} reached the incoming session"
        );
    }
    names_no_controller(&incoming.everything());
    assert_eq!(said, "Heard by Garrow Teague, Maren Esk and the GM.");
    assert!(!chose_failed, "{chosen}");
    assert!(chosen.contains("The pole bites."), "{chosen}");
    assert!(!again_failed, "{again}");
    assert_eq!(again, chosen);
    assert!(
        ended.contains("Ilse Varrow: \"The rope's gone. I'm poling for the bank!\""),
        "{ended}"
    );
    assert!(
        ended.contains("Ilse Varrow acts: Drive the pole into the riverbed"),
        "{ended}"
    );
    assert_eq!(after.matches("The pole bites.").count(), 1, "{after}");
    assert_eq!(after.matches("Ilse Varrow acts:").count(), 2, "{after}");
    // The console that handed the seat over knows how to start its session again.
    assert!(restart.contains("stay as they are"), "{restart}");
    assert!(
        fresh
            .trim()
            .ends_with(&format!("--seat {}", ilse_file.display())),
        "{fresh}"
    );
}

/// The credential a launch file holds.
fn credential(file: &Path) -> String {
    let launch: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    launch["credential"].as_str().unwrap().to_owned()
}

#[test]
fn an_outgoing_sessions_restarted_tool_server_cannot_take_the_incoming_controllers_seat() {
    let data = tempfile::tempdir().unwrap();
    let mut owner = Owner::launch(data.path(), &["--seat", "garrow", "--hand-over", "ilse"]);
    let outgoing_file = owner.seat_file("Ilse Varrow");
    owner.sees("> ");
    let mut outgoing = Agent::launch(&outgoing_file);
    let (first, _) = outgoing.calls("get_context", json!({}));
    let outgoing_credential = credential(&outgoing_file);

    // A new controller for Ilse. The outgoing session's client then starts its tool
    // server again, with the same command it was configured with.
    owner.types("/hand-over ilse");
    let incoming_file = owner.seat_file("Ilse Varrow");
    owner.sees("> ");
    outgoing.ends();
    drop(outgoing);
    let (restarted, restart_refused) =
        Agent::launch(&outgoing_file).calls("get_context", json!({}));
    let mut incoming = Agent::launch(&incoming_file);
    let (picked_up, incoming_refused) = incoming.calls("get_context", json!({}));
    let seats = owner.until_seats("Ilse Varrow: handed over, held by a session");
    owner.leaves();

    assert!(first.contains("You are playing Ilse Varrow."), "{first}");
    assert_ne!(
        incoming_file, outgoing_file,
        "Each controller epoch has its own launch file"
    );
    assert_eq!(
        credential(&outgoing_file),
        outgoing_credential,
        "The outgoing launch file still holds only the outgoing credential"
    );
    assert_ne!(credential(&incoming_file), outgoing_credential);
    assert!(restart_refused, "{restarted}");
    assert!(!restarted.contains("You are playing"), "{restarted}");
    names_nobody(&restarted);
    assert!(!incoming_refused, "{picked_up}");
    assert!(
        picked_up.contains("You are playing Ilse Varrow."),
        "{picked_up}"
    );
    assert!(seats.contains("held by a session"), "{seats}");
}

/// The GM's preparation note that starts with `label`.
fn note<'a>(view: &'a str, label: &str) -> &'a str {
    let at = view
        .find(label)
        .unwrap_or_else(|| panic!("No note {label:?} in:\n{view}"))
        + label.len();
    view[at..].lines().next().unwrap()
}

#[test]
fn a_gm_and_a_pc_replaced_mid_scene_recover_their_seats_from_the_table_alone() {
    let data = tempfile::tempdir().unwrap();
    let args = [
        "--seat",
        "maren",
        "--hand-over",
        "gm",
        "--hand-over",
        "ilse",
        "--hand-over",
        "garrow",
    ];
    let mut owner = Owner::launch(data.path(), &args);
    // The table shows the seats' launch files in the order of their seats' names.
    let garrow_file = owner.seat_file("Garrow Teague");
    let gm_file = owner.seat_file("The GM");
    let ilse_file = owner.seat_file("Ilse Varrow");
    owner.sees("You are playing Maren Esk.");
    let (mut gm, mut ilse, mut garrow) = (
        Agent::launch(&gm_file),
        Agent::launch(&ilse_file),
        Agent::launch(&garrow_file),
    );

    // The outgoing GM poses the first decision; Garrow tells Ilse and Maren apart.
    let (posing, _) = gm.calls("get_context", json!({}));
    gm.calls(
        "pose_choice",
        json!({"decision": number_after(&posing, "(decision "), "question": "Silver for the crossing, Ilse?"}),
    );
    let (garrow_sees, _) = garrow.calls("get_context", json!({}));
    let heard = number_after(&garrow_sees, "You have heard ");
    garrow.calls(
        "speak",
        json!({"words": CLAIM, "heard": heard, "to": "Ilse"}),
    );
    // Ilse, who holds the floor, answers aloud, which gives Garrow another line.
    let (answering, _) = ilse.calls("get_context", json!({}));
    let (answered, _) = ilse.calls(
        "speak",
        json!({"words": "Then I'll mind the rope.", "heard": number_after(&answering, "You have heard ")}),
    );
    assert!(answered.starts_with("Heard by"), "{answered}");
    let (told, _) = garrow.calls(
        "speak",
        json!({"words": SIBLING, "heard": heard, "to": "Maren"}),
    );
    assert!(told.starts_with("Heard privately by"), "{told}");
    // The outgoing Ilse pays; the outgoing GM narrates what follows.
    let (deciding, _) = ilse.calls("get_context", json!({}));
    ilse.calls(
        "choose_option",
        json!({"decision": number_after(&deciding, "(decision "), "option": 1}),
    );
    let (narrating, _) = gm.calls("get_context", json!({}));
    let follows = note(&narrating, "What follows: ");
    gm.calls(
        "narrate_outcome",
        json!({"decision": number_after(&narrating, "(decision "), "words": format!("The GM tells: {follows}")}),
    );
    owner.sees("The GM tells: Halfway across, the guide rope snaps.");
    let (to_pose, _) = gm.calls("get_context", json!({}));
    let open = number_after(&to_pose, "(decision ");
    // Ilse's session has nothing to answer until the GM poses: it waits.
    ilse.calls("get_context", json!({}));
    let wait = ilse.waits();
    owner.until_seats("Ilse Varrow: handed over, held by a session: waiting");

    // A fresh GM, before the outgoing one poses the follow-up.
    owner.types("/hand-over gm");
    let fresh_gm_file = owner.seat_file("The GM");
    assert_ne!(
        fresh_gm_file, gm_file,
        "The fresh GM has a launch file of its own"
    );
    let (late_pose, late_refused) = gm.calls(
        "pose_choice",
        json!({"decision": open, "question": "Pole or rope, Ilse?"}),
    );
    let mut fresh_gm = Agent::launch(&fresh_gm_file);
    let (gm_picks_up, _) = fresh_gm.calls("get_context", json!({}));
    // A fresh Ilse, while the outgoing one waits.
    owner.types("/hand-over ilse");
    let fresh_ilse_file = owner.seat_file("Ilse Varrow");
    assert_ne!(
        fresh_ilse_file, ilse_file,
        "The fresh Ilse has a launch file of its own"
    );
    let (released, wait_refused) = ilse.woken(wait);
    let question = format!(
        "The rope has parted and the raft swings for the weir. {}",
        note(&gm_picks_up, "A question for Ilse Varrow: ")
    );
    let (posed, pose_failed) = fresh_gm.calls(
        "pose_choice",
        json!({"decision": open, "question": question}),
    );
    let mut fresh_ilse = Agent::launch(&fresh_ilse_file);
    let (ilse_picks_up, _) = fresh_ilse.calls("get_context", json!({}));
    let choice = json!({"decision": number_after(&ilse_picks_up, "(decision "), "option": 1});
    let (chosen, chose_failed) = fresh_ilse.calls("choose_option", choice.clone());
    let (again, _) = fresh_ilse.calls("choose_option", choice);
    let (to_narrate, _) = fresh_gm.calls("get_context", json!({}));
    let (closing, close_failed) = fresh_gm.calls(
        "narrate_outcome",
        json!({"decision": number_after(&to_narrate, "(decision "), "words": format!("The GM tells: {}", note(&to_narrate, "What follows: "))}),
    );
    let ended = owner.sees("The scene has ended.");
    let (after, _) = fresh_ilse.calls("get_context", json!({}));
    owner.leaves();

    for (refusal, refused) in [(&late_pose, late_refused), (&released, wait_refused)] {
        assert!(refused, "{refusal}");
        assert_eq!(refusal, SUPERSEDED);
        names_nobody(refusal);
    }
    // The fresh GM: the scene so far, its own fact and the work that is still its own.
    assert!(gm_picks_up.contains("You are the GM."), "{gm_picks_up}");
    assert!(gm_picks_up.contains(GM_FACT), "{gm_picks_up}");
    assert!(
        gm_picks_up.contains("The GM tells: Halfway across, the guide rope snaps."),
        "{gm_picks_up}"
    );
    assert!(
        gm_picks_up.contains(&format!(
            "Needs your response (decision {open}): Pose the decision to Ilse Varrow."
        )),
        "{gm_picks_up}"
    );
    // The fresh Ilse: what she heard, Garrow's words to her, and the GM's new question.
    assert!(
        ilse_picks_up.contains(&format!("Garrow Teague, privately to you: \"{CLAIM}\"")),
        "{ilse_picks_up}"
    );
    assert!(
        ilse_picks_up.contains("Ilse Varrow acts: Pay the ferryman and cross tonight."),
        "{ilse_picks_up}"
    );
    assert!(
        ilse_picks_up.contains("The GM tells: Halfway across, the guide rope snaps."),
        "{ilse_picks_up}"
    );
    assert!(
        ilse_picks_up.contains("The rope has parted and the raft swings for the weir."),
        "{ilse_picks_up}"
    );
    let gm_told = fresh_gm.everything();
    for heard in [
        format!("Garrow Teague, privately to Ilse Varrow: \"{CLAIM}\""),
        format!("Garrow Teague, privately to Maren Esk: \"{SIBLING}\""),
    ] {
        // What the session was told is kept as the bridge sent it: JSON.
        let sent = serde_json::to_string(&heard).unwrap();
        assert!(
            gm_told.contains(&sent[1..sent.len() - 1]),
            "The fresh GM hears what Garrow told a companion: {heard:?}\n{gm_told}"
        );
    }
    names_no_controller(&gm_told);
    let ilse_told = fresh_ilse.everything();
    for fact in [CONFIDENCE, GM_FACT, SIBLING] {
        assert!(
            !ilse_told.contains(fact),
            "{fact:?} reached Ilse Varrow's fresh session:\n{ilse_told}"
        );
    }
    names_no_controller(&ilse_told);
    assert!(!pose_failed, "{posed}");
    assert!(!chose_failed, "{chosen}");
    assert_eq!(again, chosen);
    assert!(!close_failed, "{closing}");
    assert!(ended.contains("The GM tells: The pole bites."), "{ended}");
    assert!(!ended.contains("Pole or rope, Ilse?"), "{ended}");
    assert_eq!(after.matches("Ilse Varrow acts:").count(), 2, "{after}");
    assert_eq!(after.matches("The pole bites.").count(), 1, "{after}");
    assert!(after.contains("The scene has ended."), "{after}");
}

/// Stand-ins for Claude Code and Codex on the owner's PATH: they answer the version and
/// sign-in status calls as each client documents them, Codex its model catalog too, and
/// record the arguments and folder of any session they are asked to start. They start no
/// model turn.
fn client_stand_in() -> String {
    format!(
        r#"#!/bin/sh
name=$(basename "$0")
case "$1 $2" in
  "--version ") [ "$name" = claude ] && echo "{claude}" || echo "{codex}" ;;
  "auth status") printf '{{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "configDirectory": "%s"}}\n' "$CLAUDE_CONFIG_DIR" ;;
  "login status") echo "Logged in using ChatGPT" ;;
  "debug models") echo '{{"models": [{{"slug": "gpt-6.2-sol", "tool_mode": "code_mode_only"}}]}}' ;;
  *) printf '%s\n' "$@" > "$(dirname "$0")/../home/$name-args"; pwd > "$(dirname "$0")/../home/$name-folder" ;;
esac
"#,
        claude = support::version_line(Client::ClaudeCode),
        codex = support::version_line(Client::Codex)
    )
}

/// A machine whose Claude Code and Codex are the stand-ins, confirmed by the owner to
/// allow no charges past the plan.
struct Machine {
    dir: support::Scratch,
}

impl Machine {
    fn new() -> Self {
        let dir = support::Scratch::new();
        for folder in ["bin", "home", "share"] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        let script = client_stand_in();
        for client in ["claude", "codex"] {
            support::install_script(&dir.path().join("bin").join(client), &script);
        }
        let machine = Self { dir };
        for client in ["claude", "codex"] {
            for record in ["--confirm-no-extra-usage", "--record-client-check"] {
                let (recorded, said) =
                    machine.runs(env!("CARGO_BIN_EXE_campaign-table"), &[record, client]);
                assert!(recorded, "{said}");
            }
        }
        machine
    }

    fn path(&self, path: &str) -> PathBuf {
        self.dir.path().join(path)
    }

    fn env(&self) -> Vec<(&'static str, PathBuf)> {
        vec![
            (
                "PATH",
                PathBuf::from(format!("{}:/usr/bin:/bin", self.path("bin").display())),
            ),
            ("HOME", self.path("home")),
        ]
    }

    /// Run one of the table's programs here: whether it succeeded, and all it wrote.
    fn runs(&self, program: &str, args: &[&str]) -> (bool, String) {
        let out = Command::new(program)
            .args(args)
            .env("XDG_DATA_HOME", self.path("share"))
            .envs(self.env())
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    }

    /// How the stand-in for `client` was last asked to start a session: its arguments,
    /// one a line, and its folder.
    fn started(&self, client: &str) -> (String, String) {
        let read = |what: &str| {
            std::fs::read_to_string(self.path(&format!("home/{client}-{what}"))).unwrap()
        };
        (read("args"), read("folder").trim().to_owned())
    }
}

#[test]
fn an_interrupted_wait_or_session_resumes_and_answers_the_work_it_left_open() {
    let machine = Machine::new();
    let mut owner = Owner::launch_with(
        &machine.path("share"),
        &["--seat", "ilse", "--hand-over", "gm=claude"],
        &machine.env(),
    );
    let gm_file = owner.launch_file("The GM");
    owner.sees("Nothing needs your response now.");
    let launcher = env!("CARGO_BIN_EXE_campaign-seat");
    let gm_arg = gm_file.to_str().unwrap();

    // The GM's Claude Code session poses Ilse's decision and waits for her.
    let (launched, failure) = machine.runs(launcher, &["--launch", gm_arg]);
    let (claude_launch, claude_folder) = machine.started("claude");
    let mut gm = Agent::admitted(&gm_file, "gm-session");
    let (posing, _) = gm.calls("get_context", json!({}));
    gm.calls(
        "pose_choice",
        json!({"decision": number_after(&posing, "(decision "), "question": "Silver for the crossing, Ilse?"}),
    );
    let wait = gm.waits();
    owner.until_seats(
        "The GM: handed over to Claude Code on opus at high effort, held by a session: waiting",
    );
    // Its client interrupts the wait; the same session waits again.
    gm.cancels(wait);
    owner.until_seats(
        "The GM: handed over to Claude Code on opus at high effort, held by a session: connected",
    );
    let wait = gm.waits();
    owner.until_seats(
        "The GM: handed over to Claude Code on opus at high effort, held by a session: waiting",
    );
    owner.types("/choose 1");
    owner.sees("Ilse Varrow acts: Pay the ferryman and cross tonight.");
    let (woken, _) = gm.woken(wait);
    let decision = number_after(&woken, "(decision ");

    // Then the client stops before the GM narrates, and its tool server dies with it,
    // without leaving the seat. The owner resumes that same conversation.
    drop(gm);
    let (resumed, resume_failure) = machine.runs(launcher, &["--resume", gm_arg]);
    let (claude_resume, claude_resumed_in) = machine.started("claude");
    let mut gm = Agent::admitted(&gm_file, "gm-session");
    let (picked_up, _) = gm.calls("get_context", json!({}));
    let (told, failed) = gm.calls(
        "narrate_outcome",
        json!({"decision": decision, "words": format!("The GM tells: {}", note(&picked_up, "What follows: "))}),
    );
    let follow_up = owner.sees("the weir roars somewhere downstream.");
    owner.types("/stop");
    owner.sees("The party stops here.");
    owner.leaves();

    assert!(launched, "{failure}");
    assert!(resumed, "{resume_failure}");
    // Claude Code continues the seat folder's last conversation, with the same profile.
    // It is given no prompt at launch or on resuming: the owner types the line shown.
    assert_eq!(claude_resumed_in, claude_folder);
    assert!(
        !claude_launch.contains("call get_context"),
        "{claude_launch}"
    );
    assert_eq!(claude_resume, format!("{claude_launch}--continue\n"));
    assert!(
        failure.contains(&support::claude_starts_idle(
            "Take your seat at the table: call get_context."
        )),
        "{failure}"
    );
    assert!(
        resume_failure.contains(&support::claude_starts_idle(
            "Return to the table: call get_context."
        )),
        "{resume_failure}"
    );
    // The same session, joining again, finds the GM's work where its tool server left it.
    assert!(
        woken.contains("Ilse Varrow acts: Pay the ferryman"),
        "{woken}"
    );
    assert_eq!(
        number_after(&picked_up, "(decision "),
        decision,
        "{picked_up}"
    );
    assert!(
        picked_up.contains("Narrate what follows Ilse Varrow's choice."),
        "{picked_up}"
    );
    assert!(!failed, "{told}");
    assert!(
        follow_up.contains("The GM tells: Halfway across, the guide rope snaps."),
        "{follow_up}"
    );
}

/// The line of `shown` that runs `campaign-seat` with `flag`, and its launch file.
fn command_with(shown: &str, flag: &str) -> Option<PathBuf> {
    shown.lines().find_map(|line| {
        line.trim()
            .split_once(&format!("campaign-seat {flag} "))
            .map(|(_, file)| PathBuf::from(file))
    })
}

/// The part of the table's startup output that announces `name`'s seat, up to the blank
/// line that ends it.
fn seat_notice<'a>(banner: &'a str, name: &str) -> &'a str {
    let heading = format!("{name}'s seat is handed over");
    let start = banner
        .find(&heading)
        .unwrap_or_else(|| panic!("No {heading:?} in:\n{banner}"));
    let rest = &banner[start..];
    rest.split("\n\n").next().unwrap_or(rest)
}

#[test]
fn closing_the_table_and_every_client_mid_decision_and_resuming_keeps_the_decision_and_finishes_the_scene()
 {
    let machine = Machine::new();
    let launcher = env!("CARGO_BIN_EXE_campaign-seat");
    let mut owner = Owner::launch_with(
        &machine.path("share"),
        &[
            "--seat",
            "garrow",
            "--hand-over",
            "gm=codex",
            "--hand-over",
            "ilse=claude",
        ],
        &machine.env(),
    );
    let fresh_banner = owner.sees("You are playing Garrow Teague.");
    owner.sees("Nothing needs your response now.");
    let gm_notice = seat_notice(&fresh_banner, "The GM");
    let ilse_notice = seat_notice(&fresh_banner, "Ilse Varrow");
    let gm_file = command_with(gm_notice, "--launch").unwrap_or_else(|| panic!("{gm_notice}"));
    let ilse_file =
        command_with(ilse_notice, "--launch").unwrap_or_else(|| panic!("{ilse_notice}"));
    // Fresh hand-overs show only --launch, never --resume.
    assert_eq!(command_with(gm_notice, "--resume"), None, "{gm_notice}");
    assert_eq!(command_with(ilse_notice, "--resume"), None, "{ilse_notice}");

    let gm_arg = gm_file.to_str().unwrap();
    let ilse_arg = ilse_file.to_str().unwrap();
    let (gm_launched, gm_launch_said) = machine.runs(launcher, &["--launch", gm_arg]);
    assert!(gm_launched, "{gm_launch_said}");
    let (_, gm_folder) = machine.started("codex");
    let (ilse_launched, ilse_launch_said) = machine.runs(launcher, &["--launch", ilse_arg]);
    assert!(ilse_launched, "{ilse_launch_said}");
    let (ilse_launch_args, ilse_folder) = machine.started("claude");

    let mut gm = Agent::admitted_as(&gm_file, "CODEX_THREAD_ID", "gm-thread");
    let mut ilse = Agent::admitted_as(&ilse_file, "CLAUDE_CODE_SESSION_ID", "ilse-session");

    // Play into a mid-scene decision with a private confidence and a sibling confidence.
    let (posing, _) = gm.calls("get_context", json!({}));
    gm.calls(
        "pose_choice",
        json!({"decision": number_after(&posing, "(decision "), "question": "Silver for the crossing, Ilse?"}),
    );
    owner.sees("> ");
    owner.types(&format!("/tell Ilse {CLAIM}"));
    owner.sees("Heard privately by Ilse Varrow and the GM.");
    // Ilse, who holds the floor, answers aloud, which gives Garrow another line.
    let (answering, _) = ilse.calls("get_context", json!({}));
    ilse.calls(
        "speak",
        json!({"words": "Then I'll mind the rope.", "heard": number_after(&answering, "You have heard ")}),
    );
    owner.sees("Ilse Varrow: \"Then I'll mind the rope.\"");
    owner.sees("> ");
    owner.types(&format!("/tell Maren {SIBLING}"));
    owner.sees("Heard privately by Maren Esk and the GM.");
    let (first_decision, _) = ilse.calls("get_context", json!({}));
    assert!(
        first_decision.contains("Silver for the crossing, Ilse?"),
        "{first_decision}"
    );
    ilse.calls(
        "choose_option",
        json!({"decision": number_after(&first_decision, "(decision "), "option": 1}),
    );
    let (narrating, _) = gm.calls("get_context", json!({}));
    let follows = note(&narrating, "What follows: ").to_owned();
    gm.calls(
        "narrate_outcome",
        json!({"decision": number_after(&narrating, "(decision "), "words": format!("The GM tells: {follows}")}),
    );
    owner.sees("The GM tells: Halfway across, the guide rope snaps.");
    let (to_pose, _) = gm.calls("get_context", json!({}));
    let follow_up_question = "The raft swings for the weir. Pole or rope, Ilse?";
    gm.calls(
        "pose_choice",
        json!({"decision": number_after(&to_pose, "(decision "), "question": follow_up_question}),
    );

    // Snapshot every seat's exact view with the follow-up decision pending for Ilse.
    let (ilse_before, ilse_before_err) = ilse.calls("get_context", json!({}));
    assert!(!ilse_before_err, "{ilse_before}");
    assert!(
        ilse_before.contains(follow_up_question)
            && ilse_before.contains("Drive the pole into the riverbed")
            && ilse_before.contains("Lash herself to the raft"),
        "{ilse_before}"
    );
    let open = number_after(&ilse_before, "(decision ");
    let (gm_before, gm_before_err) = gm.calls("get_context", json!({}));
    assert!(!gm_before_err, "{gm_before}");
    let gm_wait = gm.waits();
    owner.until_seats(
        "The GM: handed over to Codex on gpt-6.2-sol at high effort, held by a session: waiting",
    );
    owner.until_seats(
        "Ilse Varrow: handed over to Claude Code on opus at high effort, held by a session: connected",
    );

    // Take a break the way the owner does: close the table and every client.
    owner.leaves();
    let (closed, closed_err) = gm.woken(gm_wait);
    assert!(!closed_err, "{closed}");
    assert!(closed.starts_with("The table has closed."), "{closed}");
    gm.ends();
    drop(gm);
    ilse.ends();
    drop(ilse);

    // Restart the table from its store without re-handing any seat over.
    let mut owner = Owner::launch_with(
        &machine.path("share"),
        &["--seat", "garrow"],
        &machine.env(),
    );
    let restarted_banner = owner.sees("The Ford at Hollin's Reach");
    let owner_after = owner.sees("> ");

    let restarted_gm = seat_notice(&restarted_banner, "The GM");
    let restarted_ilse = seat_notice(&restarted_banner, "Ilse Varrow");
    assert_eq!(
        command_with(restarted_gm, "--resume").as_ref(),
        Some(&gm_file),
        "Restarted table shows --resume for The GM:\n{restarted_gm}"
    );
    assert_eq!(
        command_with(restarted_gm, "--launch").as_ref(),
        Some(&gm_file),
        "Restarted table also shows --launch for The GM:\n{restarted_gm}"
    );
    assert!(
        restarted_gm.find("--resume") < restarted_gm.find("--launch"),
        "Restarted table puts --resume before --launch:\n{restarted_gm}"
    );
    assert_eq!(
        command_with(restarted_ilse, "--resume").as_ref(),
        Some(&ilse_file),
        "Restarted table shows --resume for Ilse Varrow:\n{restarted_ilse}"
    );
    assert_eq!(
        command_with(restarted_ilse, "--launch").as_ref(),
        Some(&ilse_file),
        "Restarted table also shows --launch for Ilse Varrow:\n{restarted_ilse}"
    );
    assert!(
        restarted_ilse.find("--resume") < restarted_ilse.find("--launch"),
        "Restarted table puts --resume before --launch:\n{restarted_ilse}"
    );

    // Resume each seat through campaign-seat --resume and reconnect its admitted bridge.
    let (gm_resumed, gm_resume_said) = machine.runs(launcher, &["--resume", gm_arg]);
    assert!(gm_resumed, "{gm_resume_said}");
    let (gm_resume_args, gm_resumed_folder) = machine.started("codex");
    let gm_resume_lines: Vec<&str> = gm_resume_args.lines().collect();
    assert_eq!(gm_resumed_folder, gm_folder);
    assert_eq!(
        &gm_resume_lines[..2],
        ["resume", "--last"],
        "{gm_resume_args}"
    );
    assert!(
        gm_resume_lines
            .windows(2)
            .any(|pair| pair == ["--profile", "campaign-original-scene-gm-1"]),
        "{gm_resume_args}"
    );
    assert_eq!(
        gm_resume_lines.last().copied(),
        Some(gm_folder.as_str()),
        "{gm_resume_args}"
    );
    assert!(
        gm_resume_said.contains(
            "Codex starts idle. Type this line into its window: Return to the table: call \
             get_context."
        ),
        "{gm_resume_said}"
    );

    let (ilse_resumed, ilse_resume_said) = machine.runs(launcher, &["--resume", ilse_arg]);
    assert!(ilse_resumed, "{ilse_resume_said}");
    let (ilse_resume_args, ilse_resumed_folder) = machine.started("claude");
    assert_eq!(ilse_resumed_folder, ilse_folder);
    assert_eq!(ilse_resume_args, format!("{ilse_launch_args}--continue\n"));
    assert!(
        ilse_resume_said.contains(&support::claude_starts_idle(
            "Return to the table: call get_context."
        )),
        "{ilse_resume_said}"
    );

    let mut gm = Agent::admitted_as(&gm_file, "CODEX_THREAD_ID", "gm-thread");
    let mut ilse = Agent::admitted_as(&ilse_file, "CLAUDE_CODE_SESSION_ID", "ilse-session");

    // The same decision, options, visible history and turn rights return unchanged.
    let (ilse_after, ilse_after_err) = ilse.calls("get_context", json!({}));
    assert!(!ilse_after_err, "{ilse_after}");
    assert_eq!(
        ilse_after, ilse_before,
        "Ilse's pending decision, options, visible history and turn right stayed identical across the break"
    );
    let (gm_after, gm_after_err) = gm.calls("get_context", json!({}));
    assert!(!gm_after_err, "{gm_after}");
    assert_eq!(
        gm_after, gm_before,
        "The GM's visible history and turn right stayed identical across the break"
    );
    assert!(
        owner_after.contains("The GM tells: Halfway across, the guide rope snaps.")
            && owner_after.contains("Ilse Varrow acts: Pay the ferryman and cross tonight.")
            && owner_after.contains("Nothing needs your response now."),
        "{owner_after}"
    );
    // Garrow still holds no turn right to answer Ilse's decision.
    owner.types("/choose 1");
    let not_garrows_turn = owner.sees("> ");
    assert!(
        not_garrows_turn.contains("Nothing needs your response now."),
        "{not_garrows_turn}"
    );
    let seats = owner.until_seats(
        "Ilse Varrow: handed over to Claude Code on opus at high effort, held by a session: connected",
    );
    assert!(
        seats.contains(
            "The GM: handed over to Codex on gpt-6.2-sol at high effort, held by a session: connected"
        ),
        "{seats}"
    );

    // Complete the pending exchange and carry the scene to its end.
    let gm_wait = gm.waits();
    owner.until_seats(
        "The GM: handed over to Codex on gpt-6.2-sol at high effort, held by a session: waiting",
    );
    let (chosen, chose_err) = ilse.calls("choose_option", json!({"decision": open, "option": 1}));
    assert!(!chose_err, "{chosen}");
    let (woken, woken_err) = gm.woken(gm_wait);
    assert!(!woken_err, "{woken}");
    assert!(
        woken.contains("Narrate what follows Ilse Varrow's choice."),
        "{woken}"
    );
    let (narrated, narrate_err) = gm.calls(
        "narrate_outcome",
        json!({
            "decision": number_after(&woken, "(decision "),
            "words": format!("The GM tells: {}", note(&woken, "What follows: "))
        }),
    );
    assert!(!narrate_err, "{narrated}");
    let ended = owner.sees("The scene has ended.");
    let (final_ilse, _) = ilse.calls("get_context", json!({}));
    let (final_gm, _) = gm.calls("get_context", json!({}));
    owner.leaves();

    assert!(ended.contains("The GM tells: The pole bites."), "{ended}");
    assert!(final_ilse.contains("The scene has ended."), "{final_ilse}");
    assert!(final_gm.contains("The scene has ended."), "{final_gm}");
    assert_eq!(
        final_ilse.matches("Ilse Varrow acts:").count(),
        2,
        "{final_ilse}"
    );
    assert_eq!(
        final_ilse.matches("The pole bites.").count(),
        1,
        "{final_ilse}"
    );
    for kept in [CONFIDENCE, GM_FACT, SIBLING] {
        assert!(
            !ilse.everything().contains(kept),
            "{kept:?} reached Ilse Varrow's resumed session"
        );
    }
    names_no_controller(&ilse.everything());
    names_no_controller(&gm.everything());
}

#[test]
fn restarting_the_table_shows_resume_only_for_client_seats_that_kept_their_hand_over() {
    let machine = Machine::new();
    let mut owner = Owner::launch_with(
        &machine.path("share"),
        &[
            "--seat",
            "maren",
            "--hand-over",
            "ilse=claude",
            "--hand-over",
            "gm=codex",
            "--hand-over",
            "garrow",
        ],
        &machine.env(),
    );
    let fresh = owner.sees("You are playing Maren Esk.");
    owner.leaves();

    for seat in ["Ilse Varrow", "The GM"] {
        let notice = seat_notice(&fresh, seat);
        assert!(command_with(notice, "--launch").is_some(), "{notice}");
        assert_eq!(command_with(notice, "--resume"), None, "{notice}");
    }
    let fresh_garrow = seat_notice(&fresh, "Garrow Teague");
    assert!(
        command_with(fresh_garrow, "--seat").is_some(),
        "{fresh_garrow}"
    );
    assert_eq!(
        command_with(fresh_garrow, "--resume"),
        None,
        "{fresh_garrow}"
    );

    // Restart: Ilse keeps her Claude hand-over (same flag repeated), the GM switches to a
    // new client (fresh epoch), and Garrow stays a stand-in driven by hand.
    let mut owner = Owner::launch_with(
        &machine.path("share"),
        &[
            "--seat",
            "maren",
            "--hand-over",
            "ilse=claude",
            "--hand-over",
            "gm=claude",
        ],
        &machine.env(),
    );
    let restarted = owner.sees("You are playing Maren Esk.");
    owner.leaves();

    let ilse = seat_notice(&restarted, "Ilse Varrow");
    assert_eq!(
        command_with(ilse, "--resume"),
        command_with(ilse, "--launch"),
        "Kept client seat shows both --resume and --launch for the same launch file:\n{ilse}"
    );
    assert!(
        command_with(ilse, "--resume")
            .is_some_and(|file| file.ends_with("original-scene.ilse.1.seat")),
        "{ilse}"
    );

    let gm = seat_notice(&restarted, "The GM");
    assert_eq!(
        command_with(gm, "--resume"),
        None,
        "A seat switched to another client starts a fresh epoch and shows no --resume:\n{gm}"
    );
    assert!(
        command_with(gm, "--launch").is_some_and(|file| file.ends_with("original-scene.gm.2.seat")),
        "{gm}"
    );

    let garrow = seat_notice(&restarted, "Garrow Teague");
    assert!(command_with(garrow, "--seat").is_some(), "{garrow}");
    assert_eq!(command_with(garrow, "--resume"), None, "{garrow}");
    assert_eq!(command_with(garrow, "--launch"), None, "{garrow}");
}
