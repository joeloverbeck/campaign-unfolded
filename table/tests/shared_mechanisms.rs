//! Every shared mechanism Campaign's Rust code uses falls under an `EVID-6` waiver's scope in
//! `docs/foundation/engineering.md`. A mechanism outside every waiver goes to the owner before
//! it is used (that file's step 6), and this check finds a use the code takes up without one.
//! The table's tests run it, so hosted CI holds it too.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const DEV_TOOLS: &str =
    "`unfolded-dev-tools`' `window_capture`, `compare-captures`, `shared_pins` and `bevy_version`";
const PLANTED_FAULT: &str =
    "One command in `unfolded-dev-tools` that plants a fault, runs a check and restores the code";
const PLAYERS: &str = "`unfolded-agent-players`' `seats` and `client`";
const TRANSPORT: &str = "the agent transport once split out of Bevy";
const RANDOM: &str = "`unfolded-random`'s fresh seed, generator and index";

/// Each shared path Campaign uses, a crate or anything in it, with the words of the waiver
/// scope in `docs/foundation/engineering.md` that cover it. A row covers the paths under it.
const COVERED: &[(&str, &str)] = &[
    ("unfolded_agent_players::client", PLAYERS),
    ("unfolded_agent_players::seats", PLAYERS),
    ("unfolded_agent_transport", TRANSPORT),
    ("unfolded_dev_tools::bevy_version", DEV_TOOLS),
    ("unfolded_dev_tools::planted_fault", PLANTED_FAULT),
    ("unfolded_dev_tools::shared_pins", DEV_TOOLS),
    ("unfolded_dev_tools::window_capture", DEV_TOOLS),
    ("unfolded_random", RANDOM),
    ("unfolded_seat_client", "the rest of `unfolded-seat-client`"),
    // The shared crate re-exports the transport's `Waker` here.
    ("unfolded_tabletop::agent_transport::Waker", TRANSPORT),
    (
        "unfolded_tabletop::agent_transport::window_waker",
        "`agent_transport::window_waker`",
    ),
    ("unfolded_tabletop::capture", "- `capture`;"),
    ("unfolded_tabletop::seat", "the agent seat as one mechanism"),
];

/// `source` with its comments and its string and character literals blanked, so that only
/// code remains.
fn code(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut kept = String::with_capacity(source.len());
    let mut at = 0;
    let blank = |kept: &mut String, c: char| kept.push(if c == '\n' { '\n' } else { ' ' });
    while at < chars.len() {
        let c = chars[at];
        let next = chars.get(at + 1).copied();
        if c == '/' && next == Some('/') {
            while at < chars.len() && chars[at] != '\n' {
                at += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while at < chars.len() {
                if chars[at] == '/' && chars.get(at + 1) == Some(&'*') {
                    depth += 1;
                    at += 2;
                } else if chars[at] == '*' && chars.get(at + 1) == Some(&'/') {
                    depth -= 1;
                    at += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    blank(&mut kept, chars[at]);
                    at += 1;
                }
            }
        } else if c == 'r' && matches!(next, Some('"' | '#')) && !continues_word(&chars, at) {
            // A raw string: r"…", r#"…"#, with as many hashes after the closing quote.
            let hashes = chars[at + 1..].iter().take_while(|c| **c == '#').count();
            if chars.get(at + 1 + hashes) != Some(&'"') {
                kept.push(c);
                at += 1;
                continue;
            }
            at += 2 + hashes;
            while at < chars.len() {
                let closes = chars[at] == '"'
                    && chars[at + 1..]
                        .iter()
                        .take(hashes)
                        .filter(|c| **c == '#')
                        .count()
                        == hashes;
                if closes {
                    at += 1 + hashes;
                    break;
                }
                blank(&mut kept, chars[at]);
                at += 1;
            }
        } else if c == '"' {
            at += 1;
            while at < chars.len() && chars[at] != '"' {
                if chars[at] == '\\' {
                    at += 1;
                }
                if let Some(&c) = chars.get(at) {
                    blank(&mut kept, c);
                }
                at += 1;
            }
            at += 1;
        } else if c == '\'' && (next == Some('\\') || chars.get(at + 2) == Some(&'\'')) {
            // A character literal, and not a lifetime: '\n', 'x'.
            // Past the opening quote, and past an escape's backslash and the character it
            // escapes, which may itself be a quote.
            at += if next == Some('\\') { 3 } else { 1 };
            while at < chars.len() && chars[at] != '\'' {
                at += 1;
            }
            at += 1;
        } else {
            kept.push(c);
            at += 1;
        }
    }
    kept
}

/// Whether the character before `at` is part of the same word.
fn continues_word(chars: &[char], at: usize) -> bool {
    at > 0 && (chars[at - 1].is_ascii_alphanumeric() || chars[at - 1] == '_')
}

/// The identifier that starts `text`.
fn ident(text: &str) -> &str {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

/// Each path `text` names from its start, after `prefix`: the path itself, or each member of
/// a `{…}` group, nested groups included.
fn paths(prefix: &str, text: &str, found: &mut BTreeSet<String>) {
    let mut path = prefix.to_owned();
    let mut rest = text;
    loop {
        if let Some(group) = rest.strip_prefix('{') {
            for member in members(group) {
                if member == "self" {
                    found.insert(path.clone());
                } else {
                    paths(&path, member, found);
                }
            }
            return;
        }
        let segment = ident(rest);
        if segment.is_empty() {
            break;
        }
        if !path.is_empty() {
            path.push_str("::");
        }
        path.push_str(segment);
        match rest[segment.len()..].trim_start().strip_prefix("::") {
            Some(after) => rest = after.trim_start(),
            None => break,
        }
    }
    if !path.is_empty() {
        found.insert(path);
    }
}

/// The members of the group whose text follows its `{`, each trimmed.
fn members(group: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let (mut depth, mut start) = (0, 0);
    for (at, c) in group.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => {
                found.push(group[start..at].trim());
                break;
            }
            '}' => depth -= 1,
            ',' if depth == 0 => {
                found.push(group[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    found.retain(|member| !member.is_empty());
    found
}

/// The shared paths `source` names in its code: each path that starts with an `unfolded_`
/// crate and `::`, with each member of a `crate::{…}` group, or a crate a `use` or
/// `extern crate` names alone. A crate's name counts only where it starts a word.
fn uses(source: &str) -> BTreeSet<String> {
    let code = code(source);
    let mut found = BTreeSet::new();
    for (at, _) in code.match_indices("unfolded_") {
        let before = &code[..at];
        if before
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            continue;
        }
        let krate = ident(&code[at..]);
        let rest = code[at + krate.len()..].trim_start();
        if let Some(after) = rest.strip_prefix("::") {
            paths(krate, after.trim_start(), &mut found);
        } else if before.trim_end().ends_with("use") || before.trim_end().ends_with("crate") {
            found.insert(krate.to_owned());
        }
    }
    found
}

/// Whether `used` is `covered` or a path under it.
fn under(used: &str, covered: &str) -> bool {
    used == covered
        || used
            .strip_prefix(covered)
            .is_some_and(|rest| rest.starts_with("::"))
}

/// The waiver scope that covers `used`, if any.
fn cover(used: &str) -> Option<&'static str> {
    COVERED
        .iter()
        .find(|(covered, _)| under(used, covered))
        .map(|(_, scope)| *scope)
}

/// The sections of `foundation` that hold the `EVID-6` waivers, each from its heading to the
/// next.
fn waivers(foundation: &str) -> Vec<&str> {
    foundation
        .split("\n## ")
        .filter(|section| section.starts_with("EVID-6 waiver"))
        .collect()
}

/// The repository's Rust sources, outside build output and agents' worktrees.
fn sources(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy();
            if path.is_dir() {
                if !matches!(name.as_ref(), "target" | ".git" | ".claude") {
                    folders.push(path);
                }
            } else if name.ends_with(".rs") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn every_shared_mechanism_the_code_uses_falls_under_a_waiver() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut used: BTreeMap<String, PathBuf> = BTreeMap::new();
    // This file names mechanisms as data, in its table and its search's examples.
    let itself = root.join(file!());
    for source in sources(root).into_iter().filter(|source| *source != itself) {
        for name in uses(&std::fs::read_to_string(&source).unwrap()) {
            used.entry(name)
                .or_insert_with(|| source.strip_prefix(root).unwrap().to_owned());
        }
    }
    let outside: Vec<String> = used
        .iter()
        .filter(|(name, _)| cover(name).is_none())
        .map(|(name, file)| format!("{name} ({})", file.display()))
        .collect();
    assert!(
        outside.is_empty(),
        "Outside every EVID-6 waiver: {outside:?}. Put each to the owner, as \
         docs/foundation/engineering.md step 6 says, before using it; then name its scope here."
    );

    let foundation = std::fs::read_to_string(root.join("docs/foundation/engineering.md")).unwrap();
    let waivers = waivers(&foundation);
    assert!(
        !waivers.is_empty(),
        "No EVID-6 waiver in docs/foundation/engineering.md"
    );
    for (covered, scope) in COVERED {
        assert!(
            waivers.iter().any(|waiver| waiver.contains(scope)),
            "{covered}'s scope is in no EVID-6 waiver of docs/foundation/engineering.md: {scope}"
        );
        assert!(
            used.keys().any(|name| under(name, covered)),
            "{covered} is named here but no longer used: remove it"
        );
    }
}

#[test]
fn the_search_counts_paths_in_code_and_each_member_of_a_group() {
    let source = r##"
//! The window at the shared seat (`unfolded_tabletop::window_size`), in a comment.
use unfolded_random::{SeededRandom, fresh_seed};
use unfolded_dev_tools::{bevy_version, shared_pins::REPOSITORY};
use unfolded_tabletop::seat::{
    self, Game, start::{self, Start},
};
use unfolded_seat_client;
let my_unfolded_tabletop = 1; let near = my_unfolded_tabletop::module();
let unfolded_view = 2; // unfolded_tabletop::trailing
let waker = unfolded_tabletop::agent_transport::window_waker(world);
let quoted = "unfolded_tabletop::in_a_string \" unfolded_tabletop::escaped";
let raw = r#"a "quoted unfolded_tabletop::in_a_raw_string" word"#;
let quote = '"'; let lifetime: &'a str = "x";
let escaped = ['\'','"']; let after = unfolded_random::after_a_char;
/* unfolded_tabletop::block /* unfolded_tabletop::nested */ unfolded_tabletop::after */
impl Answer for unfolded_agent_transport::Reply {}
"##;
    let expected: BTreeSet<String> = [
        "unfolded_agent_transport::Reply",
        "unfolded_dev_tools::bevy_version",
        "unfolded_dev_tools::shared_pins::REPOSITORY",
        "unfolded_random::SeededRandom",
        "unfolded_random::after_a_char",
        "unfolded_random::fresh_seed",
        "unfolded_seat_client",
        "unfolded_tabletop::agent_transport::window_waker",
        "unfolded_tabletop::seat",
        "unfolded_tabletop::seat::Game",
        "unfolded_tabletop::seat::start",
        "unfolded_tabletop::seat::start::Start",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(uses(source), expected);
    assert_eq!(cover("unfolded_tabletop::window_size"), None);
    assert_eq!(cover("unfolded_tabletop::seats"), None);
    assert_eq!(cover("unfolded_tabletop::agent_transport::Transport"), None);
    assert_eq!(cover("unfolded_random::fresh_seed"), Some(RANDOM));
}

#[test]
fn a_scope_counts_only_inside_a_waiver_section() {
    let foundation = "# Engineering\n\n- `capture`;\n\n## EVID-6 waiver accepted\n\nIt covers \
                      the agent seat as one mechanism.\n\n## Visual direction\n\n- `capture`;\n";
    let waivers = waivers(foundation);
    assert_eq!(waivers.len(), 1);
    assert!(waivers[0].contains("the agent seat as one mechanism"));
    assert!(!waivers[0].contains("`capture`"));
}
