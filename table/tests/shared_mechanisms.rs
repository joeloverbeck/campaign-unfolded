//! Every shared mechanism Campaign's Rust code uses falls under an `EVID-6` waiver's scope in
//! `docs/foundation/engineering.md`. A mechanism outside every waiver goes to the owner before
//! it is used (that file's step 6), and this check finds a use the code takes up without one.
//! The table's tests run it, so hosted CI holds it too.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const DEV_TOOLS: &str =
    "`unfolded-dev-tools`' `window_capture`, `compare-captures`, `shared_pins` and `bevy_version`";
const PLAYERS: &str = "`unfolded-agent-players`' `seats` and `client`";

/// Each shared crate, or one module of it, that Campaign uses, with the words of the waiver
/// scope in `docs/foundation/engineering.md` that cover it. A crate alone covers all of it.
const COVERED: &[(&str, &str)] = &[
    ("unfolded_agent_players::client", PLAYERS),
    ("unfolded_agent_players::seats", PLAYERS),
    (
        "unfolded_agent_transport",
        "the agent transport once split out of Bevy",
    ),
    ("unfolded_dev_tools::bevy_version", DEV_TOOLS),
    ("unfolded_dev_tools::shared_pins", DEV_TOOLS),
    ("unfolded_dev_tools::window_capture", DEV_TOOLS),
    (
        "unfolded_random",
        "`unfolded-random`'s fresh seed, generator and index",
    ),
    ("unfolded_seat_client", "the rest of `unfolded-seat-client`"),
    (
        "unfolded_tabletop::agent_transport",
        "`agent_transport::window_waker`",
    ),
    ("unfolded_tabletop::capture", "- `capture`;"),
    ("unfolded_tabletop::seat", "the agent seat as one mechanism"),
];

/// The shared crates and modules `source` names in its code, outside comment lines: each as
/// `crate::module`, or `crate::Item` for an item at the crate's root. A name counts only where
/// it starts a word, and each member of a `crate::{…}` group counts.
fn uses(source: &str) -> BTreeSet<String> {
    let code: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let ident = |text: &str| -> String {
        text.chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect()
    };
    let mut found = BTreeSet::new();
    for (at, _) in code.match_indices("unfolded_") {
        if code[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            continue;
        }
        let krate = ident(&code[at..]);
        let rest = &code[at + krate.len()..];
        let Some(path) = rest.strip_prefix("::") else {
            found.insert(krate);
            continue;
        };
        if let Some(group) = path.strip_prefix('{') {
            let mut depth = 1;
            let mut member_starts = true;
            for (offset, c) in group.char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    ',' if depth == 1 => member_starts = true,
                    c if member_starts && (c.is_ascii_alphanumeric() || c == '_') => {
                        let member = ident(&group[offset..]);
                        if member != "self" {
                            found.insert(format!("{krate}::{member}"));
                        }
                        member_starts = false;
                    }
                    _ => {}
                }
            }
        } else {
            found.insert(format!("{krate}::{}", ident(path)));
        }
    }
    found
}

/// The waiver scope that covers `used`, if any.
fn cover(used: &str) -> Option<&'static str> {
    COVERED
        .iter()
        .find(|(covered, _)| {
            used == *covered
                || used
                    .strip_prefix(covered)
                    .is_some_and(|rest| rest.starts_with("::"))
        })
        .map(|(_, scope)| *scope)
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
    for (covered, scope) in COVERED {
        assert!(
            foundation.contains(scope),
            "{covered}'s scope is no longer in docs/foundation/engineering.md: {scope}"
        );
        assert!(
            used.keys().any(|name| cover(name) == Some(scope)
                && (name == covered || name.starts_with(&format!("{covered}::")))),
            "{covered} is named here but no longer used: remove it"
        );
    }
}

#[test]
fn the_search_counts_names_in_code_and_each_member_of_a_group() {
    let source = "\
//! The window at the shared seat (`unfolded_tabletop::window_size`), in a comment.
use unfolded_random::{SeededRandom, fresh_seed};
use unfolded_dev_tools::{bevy_version, shared_pins::REPOSITORY};
use unfolded_tabletop::seat::{
    Game, Observed,
};
let my_unfolded_tabletop = 1;
let waker = unfolded_tabletop::agent_transport::window_waker(world);
impl Answer for unfolded_agent_transport::Reply {}
";
    let expected: BTreeSet<String> = [
        "unfolded_agent_transport::Reply",
        "unfolded_dev_tools::bevy_version",
        "unfolded_dev_tools::shared_pins",
        "unfolded_random::SeededRandom",
        "unfolded_random::fresh_seed",
        "unfolded_tabletop::agent_transport",
        "unfolded_tabletop::seat",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(uses(source), expected);
    assert_eq!(cover("unfolded_tabletop::window_size"), None);
    assert_eq!(cover("unfolded_tabletop::seats"), None);
    assert_eq!(cover("unfolded_random::fresh_seed"), Some(COVERED[6].1));
}
