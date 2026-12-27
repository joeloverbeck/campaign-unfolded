//! The owner can take any seat, a PC or the GM, by typing. What the owner sees and may
//! do there is what a session holding the same seat is told and may do; who controls a
//! seat, and with which client, is the owner's alone to see.

mod scripted;

use campaign_table::admission::{Client, OPENING, role_instructions};
use campaign_table::bridge::Role;
use campaign_table::{Console, Table};
use scripted::Connection;
use serde_json::{Value, json};

/// Words that would tell a seat who or what controls it.
const CONTROL_WORDS: [&str; 15] = [
    "claude",
    "codex",
    "opus",
    "gpt-6.2-sol",
    "effort",
    "anthropic",
    "openai",
    "chatgpt",
    "owner",
    "console",
    "human",
    "controller",
    "handed over",
    "subscription",
    "agent",
];

/// A scripted MCP client holding one seat's bridge, keeping everything it was told.
struct Scripted {
    connection: Connection,
    next: u64,
    told: Vec<String>,
}

impl Scripted {
    fn new(credential: String, role: Role, table: &mut Table) -> Self {
        let mut scripted = Self {
            connection: Connection::new(credential, role),
            next: 0,
            told: Vec::new(),
        };
        scripted.request(
            table,
            "initialize",
            json!({"protocolVersion": "2025-11-25"}),
        );
        scripted.request(table, "tools/list", json!({}));
        scripted
    }

    fn request(&mut self, table: &mut Table, method: &str, params: Value) -> Value {
        self.next += 1;
        let message =
            json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        self.connection.send(&message.to_string());
        let answer = self.connection.answer(table);
        self.told.push(answer.clone());
        serde_json::from_str(&answer).unwrap()
    }

    fn call(&mut self, table: &mut Table, tool: &str, arguments: Value) -> String {
        let answer = self.request(
            table,
            "tools/call",
            json!({"name": tool, "arguments": arguments}),
        );
        answer["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("Text: {answer}"))
            .to_owned()
    }
}

fn fresh(dir: &tempfile::TempDir, name: &str) -> Table {
    Table::open(&dir.path().join(name)).unwrap()
}

/// A seat's view as a session's tools give it, without the count of lines it has heard:
/// that count is what the `heard` argument of its tools takes, not part of the fiction,
/// and the owner types without it.
fn fiction(text: &str) -> String {
    text.lines()
        .filter(|line| !line.starts_with("You have heard "))
        .map(|line| format!("{line}\n"))
        .collect()
}

/// What `text` says about control, if anything.
fn control_words(text: &str) -> Vec<&'static str> {
    let text = text.to_lowercase();
    CONTROL_WORDS
        .into_iter()
        .filter(|word| text.contains(word))
        .collect()
}

#[test]
fn the_owner_at_a_pc_sees_and_may_choose_what_a_session_at_that_pc_is_told() {
    let dir = tempfile::tempdir().unwrap();
    // The owner plays Ilse at one table; a session plays her at another in the same state.
    let mut owners = fresh(&dir, "owner.sqlite");
    let mut sessions = fresh(&dir, "session.sqlite");
    let garrow = owners
        .hand_over_to("garrow", Some(Client::ClaudeCode))
        .unwrap();
    let mut garrow_at_owners = Scripted::new(garrow, Role::Pc, &mut owners);
    let garrow = sessions
        .hand_over_to("garrow", Some(Client::Codex))
        .unwrap();
    let mut garrow_at_sessions = Scripted::new(garrow, Role::Pc, &mut sessions);
    let ilse = sessions
        .hand_over_to("ilse", Some(Client::ClaudeCode))
        .unwrap();
    let mut ilse_session = Scripted::new(ilse, Role::Pc, &mut sessions);
    let mut console = Console::sit(&mut owners, "ilse");
    for (scripted, table) in [
        (&mut garrow_at_owners, &mut owners),
        (&mut garrow_at_sessions, &mut sessions),
    ] {
        scripted.call(
            table,
            "speak",
            json!({"words": "Hold the lantern high.", "heard": 1}),
        );
    }

    let owner_sees = console.show(&owners);
    let session_sees = ilse_session.call(&mut sessions, "get_context", json!({}));
    let owner_refused = console.enter(&mut owners, "/choose 3").unwrap();
    let session_refused = ilse_session.call(
        &mut sessions,
        "choose_option",
        json!({"decision": 1, "option": 3}),
    );
    let owner_chose = console.enter(&mut owners, "/choose 2").unwrap();
    let session_chose = ilse_session.call(
        &mut sessions,
        "choose_option",
        json!({"decision": 1, "option": 2}),
    );
    let diagnostics = console.enter(&mut owners, "/seats").unwrap();

    assert_eq!(owner_sees, fiction(&session_sees));
    assert!(
        owner_sees.contains("Garrow Teague: \"Hold the lantern high.\""),
        "{owner_sees}"
    );
    assert_eq!(owner_refused.trim_end(), session_refused);
    assert_eq!(session_refused, "There is no option 3. Choose from 1 to 2.");
    assert_eq!(owner_chose.trim_end(), session_chose);
    assert!(
        diagnostics.contains(
            "Garrow Teague: handed over to Claude Code on claude-opus-5-6 at high effort, held by a session"
        ),
        "{diagnostics}"
    );
    assert!(
        diagnostics.contains("Ilse Varrow: you, at this console"),
        "{diagnostics}"
    );
    for told in ilse_session.told.iter().chain(&garrow_at_sessions.told) {
        assert_eq!(control_words(told), Vec::<&str>::new(), "{told}");
    }
}

#[test]
fn the_owner_at_the_gms_seat_poses_and_narrates_as_a_gm_session_does() {
    let dir = tempfile::tempdir().unwrap();
    let mut owners = fresh(&dir, "owner.sqlite");
    let mut sessions = fresh(&dir, "session.sqlite");
    let ilse = owners.hand_over_to("ilse", Some(Client::Codex)).unwrap();
    let mut ilse_at_owners = Scripted::new(ilse, Role::Pc, &mut owners);
    let ilse = sessions.hand_over_to("ilse", Some(Client::Codex)).unwrap();
    let mut ilse_at_sessions = Scripted::new(ilse, Role::Pc, &mut sessions);
    let gm = sessions
        .hand_over_to("gm", Some(Client::ClaudeCode))
        .unwrap();
    let mut gm_session = Scripted::new(gm, Role::Gm, &mut sessions);
    let mut console = Console::sit(&mut owners, "gm");

    let owner_sees = console.show(&owners);
    let session_sees = gm_session.call(&mut sessions, "get_context", json!({}));
    let owner_narrated = console
        .enter(&mut owners, "Rain drums on the ferryman's hood.")
        .unwrap();
    let session_narrated = gm_session.call(
        &mut sessions,
        "narrate",
        json!({"words": "Rain drums on the ferryman's hood.", "heard": 0}),
    );
    let owner_posed = console
        .enter(&mut owners, "/pose Silver for the crossing, Ilse. Well?")
        .unwrap();
    let session_posed = gm_session.call(
        &mut sessions,
        "pose_choice",
        json!({"decision": 0, "question": "Silver for the crossing, Ilse. Well?"}),
    );
    let ilse_hears_owner = ilse_at_owners.call(&mut owners, "get_context", json!({}));
    let ilse_hears_session = ilse_at_sessions.call(&mut sessions, "get_context", json!({}));
    for (scripted, table) in [
        (&mut ilse_at_owners, &mut owners),
        (&mut ilse_at_sessions, &mut sessions),
    ] {
        scripted.call(table, "choose_option", json!({"decision": 1, "option": 1}));
    }
    let owner_then = console.show(&owners);
    let session_then = gm_session.call(&mut sessions, "get_context", json!({}));

    assert_eq!(owner_sees, fiction(&session_sees));
    assert!(owner_sees.contains("You are the GM."), "{owner_sees}");
    assert!(
        owner_sees.contains("Needs your response (decision 0): Pose the decision to Ilse Varrow."),
        "{owner_sees}"
    );
    assert_eq!(owner_narrated.trim_end(), session_narrated);
    assert_eq!(owner_posed.trim_end(), session_posed);
    assert_eq!(ilse_hears_owner, ilse_hears_session);
    assert!(
        ilse_hears_owner.contains("Rain drums on the ferryman's hood.\n"),
        "Narration, spoken by no PC: {ilse_hears_owner}"
    );
    assert!(
        ilse_hears_owner
            .contains("Needs your response (decision 1): Silver for the crossing, Ilse. Well?"),
        "{ilse_hears_owner}"
    );
    let status = |text: &str| text[text.find("You are the GM.").unwrap()..].to_owned();
    assert_eq!(status(&owner_then), status(&session_then));
    assert!(
        session_then.contains("What follows: Halfway across, the guide rope snaps."),
        "{session_then}"
    );
    for told in gm_session.told.iter().chain(&ilse_at_sessions.told) {
        assert_eq!(control_words(told), Vec::<&str>::new(), "{told}");
    }
}

#[test]
fn what_a_seats_session_is_started_with_names_no_controller() {
    for role in [Role::Pc, Role::Gm] {
        let instructions = role_instructions(role);

        assert_eq!(
            control_words(&instructions),
            Vec::<&str>::new(),
            "{instructions}"
        );
    }
    assert_eq!(control_words(OPENING), Vec::<&str>::new());
}

#[test]
fn the_owner_at_a_pc_tells_one_companion_as_a_session_at_that_pc_does() {
    let dir = tempfile::tempdir().unwrap();
    let mut owners = fresh(&dir, "owner.sqlite");
    let mut sessions = fresh(&dir, "session.sqlite");
    let mut at_owners = Vec::new();
    let mut at_sessions = Vec::new();
    for seat in ["ilse", "maren"] {
        let credential = owners.hand_over_to(seat, Some(Client::Codex)).unwrap();
        at_owners.push(Scripted::new(credential, Role::Pc, &mut owners));
        let credential = sessions
            .hand_over_to(seat, Some(Client::ClaudeCode))
            .unwrap();
        at_sessions.push(Scripted::new(credential, Role::Pc, &mut sessions));
    }
    let garrow = sessions
        .hand_over_to("garrow", Some(Client::Codex))
        .unwrap();
    let mut garrow_session = Scripted::new(garrow, Role::Pc, &mut sessions);
    let mut console = Console::sit(&mut owners, "garrow");
    let words = "Don't pay him. That rope won't hold you.";

    let owner_sees = console.show(&owners);
    let session_sees = garrow_session.call(&mut sessions, "get_context", json!({}));
    let owner_told = console
        .enter(&mut owners, &format!("/tell Ilse Varrow {words}"))
        .unwrap();
    let session_told = garrow_session.call(
        &mut sessions,
        "speak",
        json!({"words": words, "heard": 0, "to": "Ilse Varrow"}),
    );
    let owner_then = console.show(&owners);
    let session_then = garrow_session.call(&mut sessions, "get_context", json!({}));
    let heard: Vec<String> = at_owners
        .iter_mut()
        .map(|seat| seat.call(&mut owners, "get_context", json!({})))
        .chain(
            at_sessions
                .iter_mut()
                .map(|seat| seat.call(&mut sessions, "get_context", json!({}))),
        )
        .collect();

    assert_eq!(owner_sees, fiction(&session_sees));
    assert!(
        owner_sees.contains("What you know:\n  - At dusk you saw the ferryman slip a knife"),
        "{owner_sees}"
    );
    assert_eq!(owner_told.trim_end(), session_told);
    assert_eq!(session_told, "Heard privately by Ilse Varrow and the GM.");
    assert!(
        owner_then.contains(&format!(
            "Garrow Teague, privately to Ilse Varrow: \"{words}\""
        )),
        "{owner_then}"
    );
    let status = |text: &str| text[text.find("You are playing").unwrap()..].to_owned();
    assert_eq!(status(&owner_then), status(&session_then));
    for (ilse, maren) in [(&heard[0], &heard[1]), (&heard[2], &heard[3])] {
        assert!(
            ilse.contains(&format!("Garrow Teague, privately to you: \"{words}\"")),
            "{ilse}"
        );
        assert!(!ilse.contains("What you know:"), "{ilse}");
        assert!(!maren.contains(words), "{maren}");
        // The scene's framing, which the prepared words told while nobody held the GM.
        assert!(maren.contains("You have heard 1 line."), "{maren}");
    }
    for told in at_sessions
        .iter()
        .chain(&at_owners)
        .flat_map(|seat| &seat.told)
        .chain(&garrow_session.told)
    {
        assert_eq!(control_words(told), Vec::<&str>::new(), "{told}");
    }
}

#[test]
fn narration_meant_for_one_pc_alone_is_refused_rather_than_told_to_everyone() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh(&dir, "table.sqlite");
    let gm = table.hand_over("gm").unwrap();
    let mut gm = Scripted::new(gm, Role::Gm, &mut table);
    let maren = table.hand_over("maren").unwrap();
    let mut maren = Scripted::new(maren, Role::Pc, &mut table);
    let words = "Only you notice the ferryman's knife.";

    let answer = gm.request(
        &mut table,
        "tools/call",
        json!({"name": "narrate", "arguments": {"words": words, "heard": 0, "to": "Ilse"}}),
    );
    let heard = maren.call(&mut table, "get_context", json!({}));

    assert_eq!(answer["result"]["isError"], true, "{answer}");
    assert!(!heard.contains(words), "{heard}");
}
