//! The owner can take any seat, a PC or the GM, by typing. What the owner sees and may
//! do there is what a session holding the same seat is told and may do; who controls a
//! seat, and with which client, is the owner's alone to see.

use campaign_table::admission::{OPENING, role_instructions};
use campaign_table::bridge::{Bridge, Role};
use campaign_table::{Console, Table};
use serde_json::{Value, json};

/// Words that would tell a seat who or what controls it.
const CONTROL_WORDS: [&str; 12] = [
    "claude",
    "codex",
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
    bridge: Bridge,
    next: u64,
    told: Vec<String>,
}

impl Scripted {
    fn new(credential: String, role: Role, table: &mut Table) -> Self {
        let mut scripted = Self {
            bridge: Bridge::new(credential, None).playing(role),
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
        let answer = self
            .bridge
            .handle(&message.to_string(), table)
            .expect("An answer");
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
    let garrow = owners.hand_over_to("garrow", Some("claude")).unwrap();
    let mut garrow_at_owners = Scripted::new(garrow, Role::Pc, &mut owners);
    let garrow = sessions.hand_over_to("garrow", Some("codex")).unwrap();
    let mut garrow_at_sessions = Scripted::new(garrow, Role::Pc, &mut sessions);
    let ilse = sessions.hand_over_to("ilse", Some("claude")).unwrap();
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
        diagnostics.contains("Garrow Teague: handed over to Claude Code, held by a session"),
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
    let ilse = owners.hand_over_to("ilse", Some("codex")).unwrap();
    let mut ilse_at_owners = Scripted::new(ilse, Role::Pc, &mut owners);
    let ilse = sessions.hand_over_to("ilse", Some("codex")).unwrap();
    let mut ilse_at_sessions = Scripted::new(ilse, Role::Pc, &mut sessions);
    let gm = sessions.hand_over_to("gm", Some("claude")).unwrap();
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
