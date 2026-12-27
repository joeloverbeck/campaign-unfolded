//! What each seat of free play is told it does at the table, as its session receives it:
//! its part, which the real `campaign-seat` bridge gives when the session starts, and its
//! tools with their descriptions, at the running table of the public scene of free play.
//! Free play is told in the glossary's words (GLOSSARY.md, "Free play", and
//! docs/foundation/time-and-recovery.md, PACE-10 to PACE-17), in the same words for every
//! PC's seat, naming only the tools the seat is offered (spec #40, "Role instructions and
//! launch profiles").

mod support;

use campaign_table::admission::{self, Client};
use campaign_table::bridge::{Role, tool_names};
use serde_json::{Value, json};
use support::play::{Agent, Owner};

const GLOSSARY: &str = include_str!("../../GLOSSARY.md");

/// What one seat's session is told: its part, and the tools it is offered.
struct Told {
    part: String,
    tools: Vec<Value>,
}

impl Told {
    fn of(agent: &mut Agent) -> Self {
        let started = agent.request("initialize", json!({"protocolVersion": "2025-11-25"}));
        let listed = agent.request("tools/list", json!({}));
        Self {
            part: started["result"]["instructions"]
                .as_str()
                .expect("The bridge gives the seat its part")
                .to_owned(),
            tools: listed["result"]["tools"]
                .as_array()
                .expect("A list of tools")
                .clone(),
        }
    }

    /// The names of the tools it is offered.
    fn offered(&self) -> Vec<String> {
        self.tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Every tool's description, and every description of what a tool takes.
    fn descriptions(&self) -> Vec<String> {
        let mut found = Vec::new();
        for tool in &self.tools {
            descriptions_in(tool, &mut found);
        }
        assert!(!found.is_empty(), "No tool is described");
        found
    }

    /// The names its tools take and the values they offer: what a seat may write in
    /// backticks besides a tool's name.
    fn schema_words(&self) -> Vec<String> {
        let mut words = Vec::new();
        for tool in &self.tools {
            schema_words_in(&tool["inputSchema"], &mut words);
        }
        words
    }
}

fn descriptions_in(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                match (key.as_str(), value) {
                    ("description", Value::String(text)) => found.push(text.clone()),
                    _ => descriptions_in(value, found),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| descriptions_in(item, found)),
        _ => {}
    }
}

fn schema_words_in(schema: &Value, words: &mut Vec<String>) {
    if let Some(properties) = schema["properties"].as_object() {
        for (name, property) in properties {
            words.push(name.clone());
            for value in property["enum"].as_array().into_iter().flatten() {
                words.push(value.as_str().unwrap().to_owned());
            }
            schema_words_in(property, words);
            schema_words_in(&property["items"], words);
        }
    }
}

/// The table of free play with the owner as `owner`, and the GM and the other two PCs
/// handed to stand-ins: the owner, and each stand-in's bridge by its seat, in the order the
/// table shows their seats.
fn seated(data: &std::path::Path, owner: &str) -> (Owner, Vec<(&'static str, Agent)>) {
    let seats: [(&str, &str); 4] = [
        ("garrow", "Garrow Teague"),
        ("gm", "The GM"),
        ("ilse", "Ilse Varrow"),
        ("maren", "Maren Esk"),
    ];
    let mut line = format!("--free-play --seat {owner}");
    for (seat, _) in seats.iter().filter(|(seat, _)| *seat != owner) {
        line.push_str(&format!(" --hand-over {seat}"));
    }
    let args: Vec<&str> = line.split(' ').collect();
    let mut table = Owner::launch(data, &args);
    let mut agents = Vec::new();
    for (seat, name) in seats.into_iter().filter(|(seat, _)| *seat != owner) {
        let file = table.seat_file(name);
        agents.push((seat, Agent::launch(&file)));
    }
    (table, agents)
}

/// What the GM's seat and each PC's seat is told, from two tables of free play: one with
/// the owner as Ilse, one with the owner as Maren, so that every PC's seat is a session's
/// in one of them.
fn every_seat_told() -> (Told, Vec<(&'static str, Told)>) {
    let mut gm = None;
    let mut pcs = Vec::new();
    for owner in ["ilse", "maren"] {
        let data = tempfile::tempdir().unwrap();
        let (table, agents) = seated(data.path(), owner);
        for (seat, mut agent) in agents {
            let told = Told::of(&mut agent);
            match seat {
                "gm" => gm = Some(told),
                _ if pcs.iter().any(|(known, _)| *known == seat) => {}
                _ => pcs.push((seat, told)),
            }
        }
        table.leaves();
    }
    pcs.sort_by_key(|(seat, _)| *seat);
    (gm.expect("The GM's seat was a session's"), pcs)
}

/// Whether `text` uses `word` as a word of its own, alone or with a plural s, in any case.
fn uses(text: &str, word: &str) -> bool {
    let text = text.to_lowercase();
    let letter = |at: Option<char>| at.is_some_and(|c| c.is_ascii_lowercase());
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let mut after = text[at + word.len()..].chars();
        let mut next = after.next();
        if next == Some('s') {
            next = after.next();
        }
        !letter(before) && !letter(next)
    })
}

/// The glossary's terms of free play, and the words the glossary avoids: a term is a bold
/// line; an avoided word is an item of an `_Avoid_` line, of one or two words, that is not a
/// word of a term's name.
fn glossary() -> (Vec<String>, Vec<String>) {
    let bold = |line: &str| {
        line.strip_prefix("**")
            .and_then(|line| line.strip_suffix("**"))
            .map(str::to_lowercase)
    };
    let free_play = &GLOSSARY[GLOSSARY.find("### Free play").expect("A free play section")..];
    let terms: Vec<String> = free_play.lines().filter_map(bold).collect();
    let term_words: Vec<String> = GLOSSARY
        .lines()
        .filter_map(bold)
        .flat_map(|term| {
            term.split(|c: char| !c.is_ascii_lowercase())
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    let avoided: Vec<String> = GLOSSARY
        .lines()
        .filter_map(|line| line.strip_prefix("_Avoid_:"))
        .flat_map(|items| items.split(','))
        .map(|item| item.trim().to_lowercase())
        .filter(|item| !item.is_empty() && item.split_whitespace().count() <= 2)
        .filter(|item| !term_words.contains(item))
        .collect();
    (terms, avoided)
}

/// The names `text` gives in backticks, and the words with an underscore it gives bare.
fn names(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut quoted, mut bare) = (Vec::new(), Vec::new());
    for (at, piece) in text.split('`').enumerate() {
        if at % 2 == 1 {
            quoted.push(piece.to_owned());
            continue;
        }
        let words = piece.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
        bare.extend(words.filter(|word| word.contains('_')).map(str::to_owned));
    }
    (quoted, bare)
}

/// Every tool any seat has, in a prepared scene or in free play.
fn every_tool() -> Vec<String> {
    let mut every: Vec<String> = [Role::Pc, Role::Gm, Role::FreePc, Role::FreeGm]
        .into_iter()
        .flat_map(tool_names)
        .collect();
    every.sort();
    every.dedup();
    every
}

/// What in `text` names a tool the seat that is `told` is not offered, or names a tool
/// outside backticks, where it could be read as a word: `say` is a tool, and a say is
/// what a PC has in each beat.
fn misnamed(text: &str, told: &Told) -> Vec<String> {
    let (offered, schema) = (told.offered(), told.schema_words());
    let (quoted, bare) = names(text);
    let mut wrong: Vec<String> = quoted
        .into_iter()
        .filter(|name| !offered.contains(name) && !schema.contains(name))
        .map(|name| format!("`{name}`, not offered"))
        .collect();
    for word in bare {
        if every_tool().contains(&word) {
            wrong.push(format!("{word}, a tool named outside backticks"));
        } else if !schema.contains(&word) {
            wrong.push(format!("{word}, no tool's or argument's name"));
        }
    }
    wrong
}

#[test]
fn every_pc_seat_in_free_play_is_told_its_part_and_tools_in_the_same_words() {
    let (gm, pcs) = every_seat_told();

    let seats: Vec<&str> = pcs.iter().map(|(seat, _)| *seat).collect();
    assert_eq!(
        seats,
        ["garrow", "ilse", "maren"],
        "Every PC's seat was seen"
    );
    let (_, first) = &pcs[0];
    assert!(first.part.contains("in free play"), "{}", first.part);
    for (seat, told) in &pcs {
        assert_eq!(told.part, first.part, "{seat}'s part differs");
        assert_eq!(told.tools, first.tools, "{seat}'s tools differ");
    }
    assert_ne!(gm.part, first.part, "The GM is told the GM's part");
    // Nothing in a part tells a seat who plays any seat (PACE-13).
    for (part, whose) in [(&gm.part, "The GM's"), (&first.part, "A PC's")] {
        for controller in ["owner", "person", "human", "agent", "claude", "codex"] {
            assert!(!uses(part, controller), "{whose} part names {controller}");
        }
    }
    // Each client is given the same part in its launch profile.
    for client in [Client::ClaudeCode, Client::Codex] {
        let profile = admission::launch_profile(client).unwrap().text;
        let given = admission::role_instructions(Role::FreePc);
        assert!(given.starts_with(&first.part), "{given}");
        let given = given.trim();
        let quoted = serde_json::to_string(given).unwrap();
        let quoted = &quoted[1..quoted.len() - 1];
        assert!(
            profile.contains(given) || profile.contains(quoted),
            "{client:?}'s profile lacks the PC's part:\n{profile}"
        );
    }
}

#[test]
fn free_play_is_told_in_the_glossarys_words() {
    let (terms, avoided) = glossary();
    // The search finds the glossary's words as words, and stays quiet inside longer ones.
    assert_eq!(
        terms,
        [
            "beat",
            "say",
            "attempt",
            "pass",
            "check",
            "question",
            "clarification",
            "withdrawal"
        ]
    );
    for word in [
        "round",
        "turn",
        "line",
        "move",
        "skip",
        "cancel",
        "table talk",
    ] {
        assert!(avoided.contains(&word.to_owned()), "{word} in {avoided:?}");
    }
    assert!(!avoided.contains(&"question".to_owned()), "{avoided:?}");
    for (guilty, word) in [
        ("Free play moves in beats.", "move"),
        ("Each PC takes a turn.", "turn"),
        ("Say one line, then wait.", "line"),
        ("No table talk here.", "table talk"),
    ] {
        assert!(uses(guilty, word), "{word} not found in {guilty:?}");
    }
    for innocent in [
        "The outline of the returned, saved, testing and skipping wheel, beside the posted \
         guard; it moved.",
        "Each PC has one say.",
    ] {
        let found: Vec<&String> = avoided.iter().filter(|word| uses(innocent, word)).collect();
        assert!(found.is_empty(), "{found:?} in {innocent:?}");
    }

    let (gm, pcs) = every_seat_told();
    let (_, pc) = &pcs[0];

    for (told, whose) in [(&gm, "The GM's"), (pc, "A PC's")] {
        for term in &terms {
            assert!(uses(&told.part, term), "{whose} part does not use {term}");
        }
        let mut texts = told.descriptions();
        texts.push(told.part.clone());
        for text in &texts {
            for word in &avoided {
                assert!(!uses(text, word), "{whose} seat is told {word}: {text}");
            }
        }
    }
}

#[test]
fn each_seat_in_free_play_is_told_only_the_tools_it_is_offered_each_in_backticks() {
    let (gm, pcs) = every_seat_told();
    let (_, pc) = &pcs[0];

    // The search names a tool another seat has, and a tool named bare, and stays quiet on
    // the glossary's say and on the seat's own tools in backticks.
    assert_eq!(
        misnamed("Give your say with `say`, then call `wait_for_event`.", pc),
        Vec::<String>::new()
    );
    assert_eq!(
        misnamed("Speak with `speak`, or open a beat with `open_beat`.", pc),
        ["`speak`, not offered", "`open_beat`, not offered"]
    );
    assert_eq!(
        misnamed("Each PC has one say; call get_context.", pc),
        ["get_context, a tool named outside backticks"]
    );
    assert_eq!(
        misnamed("Each PC has one say, given with `say`.", &gm),
        ["`say`, not offered"]
    );

    for (told, whose) in [(&gm, "The GM's"), (pc, "A PC's")] {
        let wrong = misnamed(&told.part, told);
        assert!(wrong.is_empty(), "{whose} part: {wrong:?}\n{}", told.part);
        for text in told.descriptions() {
            let wrong = misnamed(&text, told);
            assert!(wrong.is_empty(), "{whose} tools: {wrong:?}\n{text}");
        }
        let (named, _) = names(&told.part);
        for tool in told.offered() {
            assert!(named.contains(&tool), "{whose} part does not name `{tool}`");
        }
    }
}

#[test]
fn each_seat_is_told_what_stays_between_one_player_and_the_gm_and_asking_offers_no_other_choice() {
    let (gm, pcs) = every_seat_told();
    let (_, pc) = &pcs[0];

    for (told, words) in [
        (
            pc,
            "Your questions, the GM's clarification, checks, rolls and withdrawals, with every \
             answer, stay between you and the GM. Your companions learn of them only what your \
             PC tells them or what the GM narrates.",
        ),
        (pc, "a pass, which only the GM is told"),
        (
            &gm,
            "A question, a clarification, a check, a roll, a withdrawal and a pass stay between \
             you and that player: no other player is told of them. When others saw a withdrawn \
             attempt begin, the table tells you who: tell them what they see of it the next \
             time you narrate.",
        ),
    ] {
        assert!(told.part.contains(words), "{words:?} in:\n{}", told.part);
    }
    let asks = pc.tools.iter().find(|tool| tool["name"] == "ask_gm");
    let takes = asks.unwrap()["inputSchema"]["properties"]
        .as_object()
        .unwrap();
    let takes: Vec<&String> = takes.keys().collect();
    assert_eq!(takes, ["beat", "words"], "A question is asked in one way");
}

#[test]
fn each_seat_is_told_of_an_attempt_s_two_parts_and_the_gm_not_to_give_a_hidden_one_away() {
    let (gm, pcs) = every_seat_told();
    let (_, pc) = &pcs[0];

    for (told, words) in [
        (
            pc,
            "Its visible part, `attempt`, is what everyone there sees your PC start to do. Its \
             hidden part, `hidden`, such as an aim or something done on the sly, only the GM is \
             told, and nobody else learns that there was one. Give either, or both.",
        ),
        (
            &gm,
            "An attempt can have a visible part, which reaches everyone in the PC's place, and a \
             hidden part, which only you are told, or either alone.",
        ),
        (
            &gm,
            "Never give a hidden part away: tell the others what they would perceive of it, if \
             anything, and never that there was one.",
        ),
    ] {
        assert!(told.part.contains(words), "{words:?} in:\n{}", told.part);
    }
    let say = pc.tools.iter().find(|tool| tool["name"] == "say").unwrap();
    let takes = say["inputSchema"]["properties"].as_object().unwrap();
    let mut takes: Vec<&String> = takes.keys().collect();
    takes.sort();
    assert_eq!(takes, ["attempt", "beat", "hidden", "pass", "to", "words"]);
}

#[test]
fn each_seat_is_told_how_places_and_perspectives_work_and_no_player_s_part_names_a_character() {
    let (gm, pcs) = every_seat_told();

    for (_, pc) in &pcs {
        for words in [
            "What you are given is what your PC perceives.",
            "Your companions know only what they perceived or were told, as your PC does.",
            "When characters who were apart meet again, nobody is brought up to date",
            "A PC who attempts to leave is there until the GM resolves it.",
        ] {
            assert!(pc.part.contains(words), "{words:?} in:\n{}", pc.part);
        }
        // The same for every character, whose name its context gives.
        for name in ["Ilse", "Garrow", "Maren"] {
            assert!(!pc.part.contains(name), "{name} in:\n{}", pc.part);
        }
    }
    for words in [
        "Every PC is in exactly one place",
        "a new name makes a new place",
        "Tell each passage to those who perceive it, and to nobody else.",
        "Never tell a reader that something is kept from them, or that they missed something.",
        "show those who saw it begin what became of it",
        "When no PC has anything new to notice, open the beat without telling anything, also \
         after a beat with attempts",
    ] {
        assert!(gm.part.contains(words), "{words:?} in:\n{}", gm.part);
    }
    // Both acts of the GM's take the same list.
    for tool in ["open_beat", "narrate_outcome"] {
        let takes = gm.tools.iter().find(|offered| offered["name"] == tool);
        let part = &takes.unwrap()["inputSchema"]["properties"]["parts"]["items"]["properties"];
        let mut takes: Vec<&String> = part.as_object().unwrap().keys().collect();
        takes.sort();
        assert_eq!(
            takes,
            [
                "from",
                "goes_to",
                "hides_from",
                "notice",
                "place",
                "speaker",
                "to",
                "unnoticed_by",
                "who",
                "words"
            ],
            "{tool}"
        );
    }
}

#[test]
fn the_gm_is_told_to_judge_by_the_senses_written_for_each_pc_and_no_player_is_told_of_them() {
    let (gm, pcs) = every_seat_told();

    let judges = "Your preparation says what each PC senses beyond the ordinary, or short of it: \
                  judge by that what each of them perceives. Tell one who sees in the dark what \
                  they see there, and tell one whose senses are weaker nothing of what they would \
                  miss. Where nothing is written, a PC's senses are ordinary.";
    assert!(gm.part.contains(judges), "{}", gm.part);
    for (seat, pc) in &pcs {
        let mut texts = pc.descriptions();
        texts.push(pc.part.clone());
        for text in texts {
            assert!(!text.contains("beyond the ordinary"), "{seat}: {text}");
        }
    }
}

#[test]
fn the_gm_is_told_when_to_tell_some_of_those_there_and_to_let_a_sound_carry_sparingly() {
    let (gm, _) = every_seat_told();
    for words in [
        "What only some of those there would notice goes to them by name in `to`",
        "each is shown that only they notice it",
        "Say in `from` where they hear or see it from, in words that fit what they know",
        "Do so sparingly",
        "name that PC as the `speaker` and quote what they said, whole or in part, in the beat \
         you resolve or the one just closed",
        "describe the sound when not",
        "You never write words for a PC.",
        "Told by name what an attempt cost them, a PC is not shown whose attempt it was",
    ] {
        assert!(gm.part.contains(words), "{words:?} in:\n{}", gm.part);
    }
}

#[test]
fn the_gm_is_told_to_name_nobody_before_its_readers_know_who_it_is_nor_tell_one_player_more() {
    let (gm, _) = every_seat_told();
    for words in [
        "Give one of the world's people a name, in your words or as the `speaker`, only once \
         every reader of the passage knows that this is who it is. Until then give what those \
         readers perceive",
        "What you write to one player, an answer, a clarification you ask for or a check, holds \
         no more than their PC can tell: not where somebody is whom they neither see nor hear, \
         nor what somebody thinks beyond what shows.",
    ] {
        assert!(gm.part.contains(words), "{words:?} in:\n{}", gm.part);
    }
    for tool in ["open_beat", "narrate_outcome"] {
        let takes = gm.tools.iter().find(|offered| offered["name"] == tool);
        let part = &takes.unwrap()["inputSchema"]["properties"]["parts"]["items"]["properties"];
        let speaker = part["speaker"]["description"].as_str().unwrap();
        assert!(
            speaker.contains("only once every reader of the passage knows that this is who it is"),
            "{tool}: {speaker}"
        );
    }
}

#[test]
fn words_to_one_companion_are_a_whisper_to_every_seat_and_each_is_told_who_can_tell_of_one() {
    let (gm, pcs) = every_seat_told();
    let (_, pc) = &pcs[0];

    assert!(
        pc.part.contains(
            "The GM hears a whisper too, and anyone else there sees that the two whisper, never \
             what is said."
        ),
        "{}",
        pc.part
    );
    assert!(
        gm.part.contains(
            "You hear what one PC whispers to another. Other PCs in their place are told that \
             the two whisper, never what they say"
        ),
        "{}",
        gm.part
    );
    let says = pc.tools.iter().find(|tool| tool["name"] == "say").unwrap();
    let to = says["inputSchema"]["properties"]["to"]["description"].as_str();
    assert!(
        to.unwrap().contains("to whisper the words to them"),
        "{says}"
    );
    for told in [&gm, pc] {
        for text in std::iter::once(told.part.clone()).chain(told.descriptions()) {
            assert!(!text.contains("privately"), "{text}");
        }
    }
}

#[test]
fn the_gm_is_told_how_a_character_hides_or_slips_away_and_a_player_that_who_is_there_is_a_belief() {
    let (gm, pcs) = every_seat_told();
    for words in [
        "Each player is shown who their PC believes is there.",
        "name them in `who` and in `hides_from` those there who do not notice where they are; \
         everyone else there does",
        "The list is empty when all of them do, or when nobody is there.",
        "Whoever comes in later does not see them, unless somebody who does not hide was \
         there and everyone there noticed.",
        "whoever comes there later does see them. So someone who comes in secret also gets \
         `hides_from`, after it in the same list, also when somebody notices them at once.",
        "each is shown that only they notice it, or while they hide, that not everyone there \
         does.",
        "name in `unnoticed_by` who misses a PC that does not hide",
        "Name those left behind unaware in `unnoticed_by` too when a PC slips away.",
        "name them in `who` and in `notice` whom they notice",
        "Never tell a PC of somebody they do not know is there.",
        "Tell one in hiding what they perceive, not who has noticed them.",
        "When somebody is there and is not shown an attempt, the table tells you: tell them \
         what they perceive of it.",
        "When a PC whispers to a companion who has gone, tell them what they notice.",
    ] {
        assert!(gm.part.contains(words), "{words:?} in:\n{}", gm.part);
    }
    for (_, pc) in &pcs {
        let words = "Who is with your PC, and who is elsewhere, is what your PC believes.";
        assert!(pc.part.contains(words), "{}", pc.part);
    }
}

#[test]
fn the_gm_asks_another_pc_before_settling_a_consequence_on_them_and_the_pc_answers_in_its_next_say()
{
    let (gm, pcs) = every_seat_told();
    let (_, pc) = &pcs[0];

    assert!(
        gm.part.contains(
            "When an attempt would bring a consequence on another PC, stop where that PC is \
             affected and ask them by name. Settle the consequence only after their next say. \
             Where that PC would not notice it, such as a picked pocket, asking would give it \
             away: settle it without asking, tell them nothing, and tell them when they would \
             notice. Whatever they would feel or notice, ask first."
        ),
        "{}",
        gm.part
    );
    assert!(
        pc.part.contains(
            "When the GM asks your PC by name how they meet what another's attempt brings \
             on them, answer in your next say."
        ),
        "{}",
        pc.part
    );
}
