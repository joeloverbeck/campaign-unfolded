//! A scripted caller of the seat-bound MCP tools: JSON-RPC lines in, as Claude Code or
//! Codex would send them, at the same table the owner's console reaches.

mod scripted;

use campaign_table::admission::role_instructions;
use campaign_table::bridge::Role;
use campaign_table::{Console, Table};
use scripted::Connection;
use serde_json::{Value, json};

fn fresh_table(dir: &tempfile::TempDir) -> Table {
    Table::open(&dir.path().join("table.sqlite")).expect("The table opens")
}

/// A scripted MCP client holding the bridge for one handed-over seat.
struct Scripted {
    connection: Connection,
    next: u64,
}

impl Scripted {
    fn new(credential: String, table: &mut Table) -> Self {
        let mut scripted = Self {
            connection: Connection::new(credential, Role::Pc),
            next: 0,
        };
        let initialized = scripted.request(
            table,
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "scripted", "version": "0"}
            }),
        );
        assert_eq!(initialized["result"]["protocolVersion"], "2025-11-25");
        // A notification has no answer: the next line is the next request's.
        scripted
            .connection
            .send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string());
        scripted
    }

    fn request(&mut self, table: &mut Table, method: &str, params: Value) -> Value {
        self.next += 1;
        let message =
            json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        self.connection.send(&message.to_string());
        let answer = self.connection.answer(table);
        let answer: Value = serde_json::from_str(&answer).expect("JSON-RPC");
        assert_eq!(answer["id"], self.next, "{answer}");
        answer
    }

    /// Call `tool`: its text, and whether the tool reported an error.
    fn call(&mut self, table: &mut Table, tool: &str, arguments: Value) -> (String, bool) {
        let answer = self.request(
            table,
            "tools/call",
            json!({"name": tool, "arguments": arguments}),
        );
        let result = &answer["result"];
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("Text content: {answer}"))
            .to_owned();
        (text, result["isError"] == true)
    }
}

#[test]
fn the_tools_are_the_ones_this_exchange_needs() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table.hand_over("ilse").unwrap();
    let mut agent = Scripted::new(credential, &mut table);

    let listed = agent.request(&mut table, "tools/list", json!({}));

    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "get_context",
            "read_dossier",
            "speak",
            "choose_option",
            "wait_for_event"
        ]
    );
}

#[test]
fn a_pcs_session_is_told_the_gm_hears_what_it_says_privately() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table.hand_over("ilse").unwrap();
    let mut agent = Scripted::new(credential, &mut table);

    let listed = agent.request(&mut table, "tools/list", json!({}));
    let speak = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "speak")
        .unwrap()
        .to_string();
    let pc = role_instructions(Role::Pc);
    let gm = role_instructions(Role::Gm);

    for told in [&speak, &pc] {
        assert!(told.contains("the GM hears it too"), "{told}");
        assert!(!told.contains("alone"), "{told}");
    }
    assert!(
        gm.contains(
            "You hear what one PC tells another privately; the other PCs do not, and the \
             world's people know it only if the fiction lets them."
        ),
        "{gm}"
    );
}

#[test]
fn every_seat_is_told_what_gives_its_line_back_while_the_gm_holds_the_floor_and_while_a_pc_decides()
{
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table.hand_over("ilse").unwrap();
    let mut agent = Scripted::new(credential, &mut table);

    let listed = agent.request(&mut table, "tools/list", json!({}));
    let wait = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "wait_for_event")
        .unwrap()["description"]
        .as_str()
        .unwrap()
        .to_owned();
    let pc = role_instructions(Role::Pc);
    let gm = role_instructions(Role::Gm);

    for (told, rule) in [
        (
            &pc,
            "While the GM holds the floor, only its posing a decision or telling what follows a \
             choice gives the others their line back; its other narration does not. While a PC \
             decides, each of their lines gives one back to the seats that hear it, and their \
             choice gives one to every seat.",
        ),
        (
            &gm,
            "While you hold the floor, only pose_choice and narrate_outcome give the PCs their \
             line back; your narration does not. While a PC decides, each of their lines gives \
             one back to the seats that hear it, you among them, and their choice gives one to \
             every seat.",
        ),
        (
            &wait,
            "Once you have had your say, others' words wake you only when your line is given \
             back: while the GM holds the floor, when it poses a decision or tells what follows \
             a choice; while a PC decides, when that PC speaks in your hearing or chooses.",
        ),
    ] {
        assert!(told.contains(rule), "{told}");
        assert!(!told.contains("speaks or acts"), "{told}");
    }
}

#[test]
fn an_agent_answers_the_decision_and_the_owner_reads_the_consequence_as_the_other_pc() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table.hand_over("ilse").unwrap();
    let mut agent = Scripted::new(credential, &mut table);
    let mut owner = Console::sit(&mut table, "garrow");
    owner.show(&table);

    let (before, _) = agent.call(&mut table, "get_context", json!({}));
    let (consequence, failed) = agent.call(
        &mut table,
        "choose_option",
        json!({"decision": 1, "option": 2}),
    );
    let (after, _) = agent.call(&mut table, "get_context", json!({}));
    let owner_sees = owner.show(&table);

    assert!(before.contains("You are playing Ilse Varrow."), "{before}");
    assert!(
        before.contains("Who can hear you: Garrow Teague, Maren Esk and the GM."),
        "{before}"
    );
    assert!(
        before.contains("2. Refuse, and keep watch on the bank until the water falls."),
        "{before}"
    );
    assert!(!failed, "{consequence}");
    assert!(
        consequence.contains("torches gather on the far bank"),
        "{consequence}"
    );
    assert!(
        after.contains("The horn sounds again. What does Ilse do?"),
        "{after}"
    );
    assert!(
        owner_sees.contains("Ilse Varrow acts: Refuse"),
        "{owner_sees}"
    );
    assert!(
        owner_sees.contains("torches gather on the far bank"),
        "{owner_sees}"
    );
    assert!(
        owner_sees.contains("Nothing needs your response now."),
        "{owner_sees}"
    );
}

#[test]
fn the_owners_words_and_the_agents_words_reach_whoever_hears_them() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table.hand_over("garrow").unwrap();
    let mut agent = Scripted::new(credential, &mut table);
    let mut owner = Console::sit(&mut table, "ilse");
    owner.show(&table);

    let said = owner
        .enter(&mut table, "Hold the lantern, Garrow. I'll go alone.")
        .unwrap();
    let (heard, _) = agent.call(&mut table, "get_context", json!({}));
    let (replied, failed) = agent.call(
        &mut table,
        "speak",
        json!({"words": "Go, then. I'll keep the horses.", "heard": 2}),
    );
    let owner_sees = owner.show(&table);

    assert!(
        said.contains("Heard by Garrow Teague, Maren Esk and the GM."),
        "{said}"
    );
    assert!(
        heard.contains("Ilse Varrow: \"Hold the lantern, Garrow. I'll go alone.\""),
        "{heard}"
    );
    assert!(heard.contains("You have heard 2 lines."), "{heard}");
    assert!(!failed, "{replied}");
    assert!(
        owner_sees.contains("Garrow Teague: \"Go, then. I'll keep the horses.\""),
        "{owner_sees}"
    );
}

#[test]
fn words_that_follow_more_lines_than_the_seat_has_heard_are_refused_and_unheard() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table.hand_over("garrow").unwrap();
    let mut agent = Scripted::new(credential, &mut table);
    let mut owner = Console::sit(&mut table, "ilse");
    owner.show(&table);

    let (refused, failed) = agent.call(
        &mut table,
        "speak",
        json!({"words": "That horn means trouble.", "heard": 5}),
    );
    let owner_sees = owner.show(&table);

    assert!(failed, "{refused}");
    assert!(refused.contains("You have heard 1 line."), "{refused}");
    assert!(
        !owner_sees.contains("That horn means trouble."),
        "{owner_sees}"
    );
}

#[test]
fn the_bridge_speaks_mcp_over_stdio_one_message_per_line() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table.hand_over("ilse").unwrap();
    let input = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "scripted", "version": "0"}}})
        .to_string(),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": "get_context", "arguments": {}}})
        .to_string(),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": {"name": "read_adventure", "arguments": {}}})
        .to_string(),
        json!({"jsonrpc": "2.0", "id": 4, "method": "resources/list"}).to_string(),
        "not json".to_owned(),
    ]
    .join("\n");
    let mut connection = Connection::new(credential, Role::Pc);

    connection.send(&input);

    let lines: Vec<Value> = (0..5)
        .map(|_| serde_json::from_str(&connection.answer(&mut table)).expect("One message a line"))
        .collect();
    assert_eq!(lines[0]["result"]["protocolVersion"], "2025-06-18");
    let context = lines[1]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        context.contains("You are playing Ilse Varrow."),
        "{context}"
    );
    assert_eq!(lines[2]["error"]["code"], -32602);
    assert_eq!(lines[3]["error"]["code"], -32601);
    assert_eq!(lines[4]["error"]["code"], -32700);
    // Nothing else was said: the next line answers the next request.
    connection.send(&json!({"jsonrpc": "2.0", "id": 5, "method": "ping"}).to_string());
    let next: Value = serde_json::from_str(&connection.answer(&mut table)).unwrap();
    assert_eq!(next, json!({"jsonrpc": "2.0", "id": 5, "result": {}}));
}

#[test]
fn a_refused_tool_call_is_a_tool_error_the_model_can_read() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let credential = table.hand_over("garrow").unwrap();
    let mut agent = Scripted::new(credential, &mut table);

    let (refused, failed) = agent.call(
        &mut table,
        "choose_option",
        json!({"decision": 1, "option": 1}),
    );

    assert!(failed, "{refused}");
    assert!(
        refused.contains("Nothing needs Garrow Teague's response now."),
        "{refused}"
    );
}

/// Whether `text` names either PC of the scene.
fn names_a_seat(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("ilse") || text.contains("garrow")
}

#[test]
fn a_superseded_controllers_commands_are_refused_without_naming_a_seat() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = fresh_table(&dir);
    let superseded = table.hand_over("ilse").unwrap();
    let mut outgoing = Scripted::new(superseded.clone(), &mut table);
    outgoing.call(&mut table, "get_context", json!({}));
    let current = table.hand_over("ilse").unwrap();
    let mut owner = Console::sit(&mut table, "garrow");
    owner.show(&table);

    let (spoken, refused_speech) = outgoing.call(
        &mut table,
        "speak",
        json!({"words": "I'll take the ferry.", "heard": 1}),
    );
    let (looked, refused_look) = outgoing.call(&mut table, "get_context", json!({}));
    let (joined, refused_join) =
        Scripted::new(superseded.clone(), &mut table).call(&mut table, "get_context", json!({}));
    let (incoming, failed) =
        Scripted::new(current, &mut table).call(&mut table, "get_context", json!({}));
    let owner_sees = owner.show(&table);
    drop(table);
    let mut table = fresh_table(&dir);
    let (restarted, refused_restarted) =
        Scripted::new(superseded, &mut table).call(&mut table, "get_context", json!({}));

    for (refusal, refused) in [
        (&spoken, refused_speech),
        (&looked, refused_look),
        (&joined, refused_join),
        (&restarted, refused_restarted),
    ] {
        assert!(refused, "{refusal}");
        assert!(!names_a_seat(refusal), "{refusal}");
    }
    assert!(!owner_sees.contains("I'll take the ferry."), "{owner_sees}");
    assert!(!failed, "{incoming}");
    assert!(
        incoming.contains("Needs your response (decision 1): The ferryman offers"),
        "{incoming}"
    );
}
