//! The private rehearsal with the owner's party, played against an invented party archive
//! and situation: preparation from the archive, the console, and the real `campaign-seat`
//! bridge driven by scripted MCP clients standing in for agent sessions.
//!
//! Every document below is invented for this test. Each section carries a mark of its own,
//! so what reached a seat can be told apart from what must not.

mod support;

use support::play::{Agent, Owner};

use campaign_table::admission::Client;
use serde_json::{Value, json};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The four invented PCs: seat, name, and the titles their dossiers give the quick guide,
/// the relationships and the voice direction. Bryn's dossier names them its own way.
const PCS: [(&str, &str, &str, &str, &str); 4] = [
    (
        "alder",
        "Alder Quay",
        "Quick guide",
        "Relationships",
        "Voice direction",
    ),
    (
        "bryn",
        "Bryn Tamsin",
        "At a glance",
        "Ties",
        "How Bryn speaks",
    ),
    (
        "corin",
        "Corin Vale",
        "Quick guide",
        "Relationships",
        "Voice direction",
    ),
    (
        "dace",
        "Dace Morrow",
        "Quick guide",
        "Relationships",
        "Voice direction",
    ),
];

/// What a PC's briefing carries from its own dossier, by the mark each section holds.
const BRIEFED: [&str; 5] = ["guide", "sheet", "ties", "voice", "sample-chosen"];
/// What stays in a PC's dossier until its seat asks for it: the text under its title,
/// a section of its own, a second section under that section's title, and an unchosen
/// sample.
const ON_REQUEST: [&str; 4] = ["intro", "extra", "extra-again", "sample-unchosen"];

/// The common history, which every seat is given.
const COMMON: &str = "common-history-mark";
/// A shared document the situation does not name, such as an expedition's opening brief.
const SHARED_OPENING: &str = "expedition-opening-shared-mark";
/// The archive's GM material, which the rehearsal never reads.
const GM_OPENING: &str = "expedition-opening-gm-mark";
/// The situation's own fact for the GM.
const SITUATION_FACT: &str = "situation-gm-mark";

/// The mark of `part` of the dossier of the PC seated at `seat`.
fn mark(seat: &str, part: &str) -> String {
    format!("{seat}-{part}-mark")
}

/// Every mark any seat's dossier holds.
fn every_mark(seat: &str) -> Vec<String> {
    BRIEFED
        .iter()
        .chain(ON_REQUEST.iter())
        .map(|part| mark(seat, part))
        .collect()
}

/// Bryn's dossier, with the paragraphs `more` after its last.
fn bryn_with(more: &str) -> String {
    let (seat, name, guide, ties, voice) = PCS[1];
    format!("{}\n{more}\n", dossier(seat, name, guide, ties, voice))
}

fn dossier(seat: &str, name: &str, guide: &str, ties: &str, voice: &str) -> String {
    let extra = if seat == "bryn" {
        "Oaths"
    } else {
        "Private history"
    };
    format!(
        "# {name}\n\n\
         Walks the salt road by night. {intro_mark}\n\n\
         ## {guide}\n{name} keeps the lamps of the salt road. {guide_mark}\n\n\
         ## Character sheet\nStrength 3, Wits 4, a lantern and a knife. {sheet_mark}\n\n\
         ## {ties}\nOwes the others a winter's rent. {ties_mark}\n\n\
         ## {voice}\nShort sentences; counts things aloud. {voice_mark}\n\n\
         ## {extra}\nOnce burned a ledger to keep a friend's name out of it. {extra_mark}\n\n\
         ```\n## Not a section\n```\n\n\
         ## Speech bank\n\n\
         ### At the gate\n> \"Three guards. Two awake.\" {chosen}\n\n\
         ### In the rain\n> \"Rain is a fair clerk.\" {unchosen}\n\n\
         ## {extra}\nKept the ashes in a tin. {extra_again_mark}\n",
        intro_mark = mark(seat, "intro"),
        guide_mark = mark(seat, "guide"),
        sheet_mark = mark(seat, "sheet"),
        ties_mark = mark(seat, "ties"),
        voice_mark = mark(seat, "voice"),
        extra_mark = mark(seat, "extra"),
        extra_again_mark = mark(seat, "extra-again"),
        chosen = mark(seat, "sample-chosen"),
        unchosen = mark(seat, "sample-unchosen"),
    )
}

/// The owner's private files for one rehearsal, outside the checkout: the party archive,
/// the situation, and the table's data folder.
struct Party {
    dir: support::Scratch,
}

impl Party {
    fn new() -> Self {
        let party = Self {
            dir: support::Scratch::new(),
        };
        std::fs::create_dir_all(party.path("share")).unwrap();
        party.write_archive(&[]);
        party.write_situation(|_| {});
        party
    }

    fn path(&self, path: &str) -> PathBuf {
        self.dir.path().join(path)
    }

    fn archive(&self) -> PathBuf {
        self.path("party.zip")
    }

    fn situation(&self) -> PathBuf {
        self.path("situation.json")
    }

    fn data(&self) -> PathBuf {
        self.path("share/campaign-unfolded")
    }

    /// Write the party archive, with `more` documents beside the invented party's, or in
    /// place of the one of the same name.
    fn write_archive(&self, more: &[(&str, &str)]) {
        let mut documents: Vec<(String, String)> = PCS
            .iter()
            .map(|(seat, name, guide, ties, voice)| {
                (
                    format!("party/players/{seat}.md"),
                    dossier(seat, name, guide, ties, voice),
                )
            })
            .collect();
        documents.push((
            "party/shared/history.md".to_owned(),
            format!("# Common history\nThe four met at the salt fair. {COMMON}\n"),
        ));
        documents.push((
            "party/shared/opening.md".to_owned(),
            format!("# Opening\nThe expedition begins at dawn. {SHARED_OPENING}\n"),
        ));
        documents.push((
            "party/gm/expedition.md".to_owned(),
            format!("# The expedition\nWhat waits on the road. {GM_OPENING}\n"),
        ));
        for (name, text) in more {
            documents.retain(|(held, _)| held != name);
            documents.push(((*name).to_owned(), (*text).to_owned()));
        }
        let mut zip = zip::ZipWriter::new(std::fs::File::create(self.archive()).unwrap());
        for (name, text) in documents {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    /// Write the situation, as `change` makes it.
    fn write_situation(&self, change: impl FnOnce(&mut Value)) {
        let pcs: Vec<Value> = PCS
            .iter()
            .map(|(seat, name, guide, ties, voice)| {
                json!({
                    "seat": seat,
                    "name": name,
                    "dossier": format!("{seat}.md"),
                    "quick_guide": guide,
                    "sheet": "Character sheet",
                    "relationships": ties,
                    "voice": voice,
                    "samples": ["At the gate"],
                })
            })
            .collect();
        let mut situation = json!({
            "id": "salt-toll",
            "title": "The Toll at Ember Gate",
            "archive": self.archive(),
            "framing": "Night at Ember Gate. A tollkeeper bars the road with a pike.",
            "common": ["history.md"],
            "pcs": pcs,
            "first": "toll",
            "steps": [
                {
                    "id": "toll",
                    "seat": "alder",
                    "question": "The tollkeeper wants a silver piece from each of you. What does Alder do?",
                    "options": [
                        {
                            "action": "Pay for everyone.",
                            "consequence": "The tollkeeper bites the coin and it bends. He shouts for the watch.",
                            "next": "watch",
                        },
                        {
                            "action": "Refuse, and wait for dawn.",
                            "consequence": "The tollkeeper shrugs and lowers his lantern.",
                            "next": null,
                        },
                    ],
                },
                {
                    "id": "watch",
                    "seat": "bryn",
                    "question": "Lanterns come down the road. What does Bryn do?",
                    "options": [
                        {
                            "action": "Talk to the watch.",
                            "consequence": "The watch captain listens, then laughs.",
                            "next": null,
                        },
                        {
                            "action": "Run for the trees.",
                            "consequence": "Branches whip past in the dark.",
                            "next": null,
                        },
                    ],
                },
            ],
            "secrets": [
                {"holder": "gm", "fact": format!("The tollkeeper's purse holds only lead. {SITUATION_FACT}")},
            ],
        });
        change(&mut situation);
        std::fs::write(
            self.situation(),
            serde_json::to_string_pretty(&situation).unwrap(),
        )
        .unwrap();
    }

    /// Run `campaign-table` with this party's data folder: whether it succeeded, and all
    /// it wrote.
    fn table(&self, args: &[&str], typed: &str) -> (bool, String) {
        let mut table = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
            .args(args)
            .env("XDG_DATA_HOME", self.path("share"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("The table starts");
        support::types(table.stdin.take().unwrap(), typed);
        let out = table.wait_with_output().unwrap();
        (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    }

    /// Put stand-ins for Claude Code and Codex on this party's PATH, confirmed to allow no
    /// charges past the plan and checked with this table's launch profile.
    fn with_clients(self) -> Self {
        for folder in ["bin", "home"] {
            std::fs::create_dir_all(self.path(folder)).unwrap();
        }
        for client in ["claude", "codex"] {
            support::install_script(&self.path("bin").join(client), &client_stand_in());
            for record in ["--confirm-no-extra-usage", "--record-client-check"] {
                let (recorded, said) =
                    self.runs(env!("CARGO_BIN_EXE_campaign-table"), &[record, client]);
                assert!(recorded, "{said}");
            }
        }
        self
    }

    /// The owner's environment on this machine, with the table's data folder.
    fn env(&self) -> Vec<(&'static str, PathBuf)> {
        vec![
            (
                "PATH",
                PathBuf::from(format!("{}:/usr/bin:/bin", self.path("bin").display())),
            ),
            ("HOME", self.path("home")),
            ("XDG_DATA_HOME", self.path("share")),
        ]
    }

    /// Run one of the table's programs in the owner's environment: whether it succeeded,
    /// and all it wrote.
    fn runs(&self, program: &str, args: &[&str]) -> (bool, String) {
        let out = Command::new(program)
            .args(args)
            .env_clear()
            .envs(self.env())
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

    fn prepares(&self) -> String {
        let (prepared, said) = self.table(
            &["--prepare-rehearsal", self.situation().to_str().unwrap()],
            "",
        );
        assert!(prepared, "{said}");
        said
    }
}

/// Stand-ins for Claude Code and Codex: they answer the version, sign-in and model calls
/// as each client documents them, and start no model turn.
fn client_stand_in() -> String {
    format!(
        r#"#!/bin/sh
name=$(basename "$0")
case "$1 $2" in
  "--version ") [ "$name" = claude ] && echo "{claude}" || echo "{codex}" ;;
  "auth status") printf '{{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "configDirectory": "%s"}}\n' "$CLAUDE_CONFIG_DIR" ;;
  "login status") echo "Logged in using ChatGPT" ;;
  "debug models") echo '{{"models": [{{"slug": "gpt-6.2-sol", "tool_mode": "code_mode_only"}}]}}' ;;
  *) ;;
esac
"#,
        claude = support::version_line(Client::ClaudeCode),
        codex = support::version_line(Client::Codex)
    )
}

/// The launch file the owner was shown for `name`'s seat, handed to a client.
fn launch_file(owner: &mut Owner, name: &str) -> PathBuf {
    owner.sees(&format!("{name}'s seat is handed over to"));
    owner.sees("campaign-seat --launch ");
    PathBuf::from(owner.sees("\n").trim())
}

/// The number shown after `marker` in `text`.
fn number_after(text: &str, marker: &str) -> u64 {
    let rest = &text[text
        .find(marker)
        .unwrap_or_else(|| panic!("{marker:?} in:\n{text}"))
        + marker.len()..];
    rest.chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

/// The SHA-256 of the file at `path`, as `sha256sum` reports it.
fn sha256sum(path: &Path) -> String {
    let out = Command::new("sha256sum").arg(path).output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()[..64].to_owned()
}

/// What the archive holds that no seat and no table output may show.
fn never_shown() -> Vec<String> {
    vec![GM_OPENING.to_owned(), SHARED_OPENING.to_owned()]
}

#[test]
fn preparation_identifies_the_archive_by_its_digest_in_a_private_record() {
    let party = Party::new();

    let said = party.prepares();

    let digest = sha256sum(&party.archive());
    let record_path = party.data().join("rehearsal.prepared.json");
    let record = std::fs::read_to_string(&record_path).unwrap();
    let mode = std::fs::metadata(&record_path)
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert!(said.contains(&digest), "{said}");
    assert!(record.contains(&digest), "{record}");
    assert_eq!(mode, 0o600);
    assert!(said.contains("4 PCs"), "{said}");
    // The owner's terminal shows counts and the digest, never what the archive says.
    let marks: Vec<String> = PCS
        .iter()
        .flat_map(|(seat, ..)| every_mark(seat))
        .chain([COMMON.to_owned(), SITUATION_FACT.to_owned()])
        .chain(never_shown())
        .collect();
    for mark in marks {
        assert!(!said.contains(&mark), "{mark:?} was shown:\n{said}");
    }
}

#[test]
fn a_missing_archive_blocks_the_rehearsal_and_the_original_scene_still_plays() {
    let party = Party::new();
    party.prepares();
    std::fs::remove_file(party.archive()).unwrap();
    let situation = party.situation();
    let situation = situation.to_str().unwrap();

    let (rehearsed, refused) = party.table(&["--rehearsal", situation], "/quit\n");
    let (prepared, unprepared) = party.table(&["--prepare-rehearsal", situation], "");
    let (played, original) = party.table(&["--seat", "ilse"], "/choose 1\n/quit\n");

    let blocked = "The party archive the situation names cannot be read, so the rehearsal \
                   cannot start. The original scene still plays without it";
    assert!(!rehearsed, "{refused}");
    assert!(refused.contains(blocked), "{refused}");
    assert!(!prepared, "{unprepared}");
    assert!(unprepared.contains(blocked), "{unprepared}");
    assert!(!party.data().join("rehearsal.sqlite").exists());
    assert!(played, "{original}");
    assert!(
        original.contains("Halfway across, the guide rope snaps."),
        "{original}"
    );
}

#[test]
fn the_owner_can_play_any_pc_at_the_console_with_its_briefing_and_its_own_dossier_alone() {
    let party = Party::new();
    party.prepares();
    let situation = party.situation();
    let situation = situation.to_str().unwrap();

    for (seat, name, ..) in PCS {
        let (own_extra, siblings_extra) = if seat == "bryn" {
            ("Oaths", "Private history")
        } else {
            ("Private history", "Oaths")
        };
        let (played, shown) = party.table(
            &["--rehearsal", situation, "--seat", seat],
            &format!("/dossier\n/dossier {own_extra}\n/dossier {siblings_extra}\n/quit\n"),
        );

        assert!(played, "{shown}");
        assert!(
            shown.contains(&format!("You are playing {name}.")),
            "{shown}"
        );
        assert!(shown.contains(COMMON), "{shown}");
        for part in BRIEFED {
            assert!(
                shown.contains(&mark(seat, part)),
                "{part} of {seat}:\n{shown}"
            );
        }
        // The samples are offered as illustrations, apart from what happened here.
        assert!(
            shown.contains("None of them happened at this table."),
            "{shown}"
        );
        // More of the PC's own dossier, when asked for.
        assert!(
            shown.contains(&format!("The sections of {name}'s dossier:")),
            "{shown}"
        );
        assert!(shown.contains(&format!("  - {own_extra}")), "{shown}");
        // A heading inside a code block starts no section.
        assert!(!shown.contains("  - Not a section"), "{shown}");
        assert!(shown.contains(&mark(seat, "extra")), "{shown}");
        assert!(
            shown.contains(&format!("{name}'s dossier has no section by that name.")),
            "{shown}"
        );
        assert!(!shown.contains(&mark(seat, "sample-unchosen")), "{shown}");
        let others = PCS
            .iter()
            .filter(|(other, ..)| *other != seat)
            .flat_map(|(other, ..)| every_mark(other));
        for unseen in others
            .chain([SITUATION_FACT.to_owned()])
            .chain(never_shown())
        {
            assert!(
                !shown.contains(&unseen),
                "{unseen:?} reached {seat}:\n{shown}"
            );
        }
    }
}

#[test]
fn every_part_of_a_pcs_own_dossier_can_be_read_by_the_titles_it_lists() {
    let party = Party::new();
    party.prepares();
    let situation = party.situation();
    let situation = situation.to_str().unwrap();

    for (seat, name, ..) in PCS {
        let args = ["--rehearsal", situation, "--seat", seat];
        let (listed, shown) = party.table(&args, "/dossier\n/quit\n");
        assert!(listed, "{shown}");
        let heading = format!("The sections of {name}'s dossier:\n");
        let after = &shown[shown.find(&heading).expect("The titles are listed") + heading.len()..];
        let titles: Vec<&str> = after
            .lines()
            .map_while(|line| line.strip_prefix("  - "))
            .collect();
        let typed: String = titles
            .iter()
            .map(|title| format!("/dossier {title}\n"))
            .collect();
        let (read, parts) = party.table(&args, &format!("{typed}/quit\n"));

        assert!(read, "{parts}");
        for part in ON_REQUEST {
            assert!(
                parts.contains(&mark(seat, part)),
                "{part} of {seat}, under {titles:?}:\n{parts}"
            );
        }
    }
}

#[test]
fn speech_samples_read_from_a_dossier_are_marked_as_illustrations() {
    let party = Party::new();
    party.prepares();
    let situation = party.situation();
    let situation = situation.to_str().unwrap();

    let (played, shown) = party.table(
        &["--rehearsal", situation, "--seat", "bryn"],
        "/dossier speech bank\n/quit\n",
    );
    let mut owner = Owner::launch(
        &party.path("share"),
        &[
            "--rehearsal",
            situation,
            "--seat",
            "gm",
            "--hand-over",
            "alder",
        ],
    );
    let alder_file = owner.seat_file("Alder Quay");
    let mut alder = Agent::launch(&alder_file);
    let (bank, refused) = alder.calls("read_dossier", json!({"section": "Speech bank"}));
    drop(alder);
    owner.leaves();

    let note = "None of them happened at this table.";
    assert!(played, "{shown}");
    // Once over the chosen samples in the briefing, and once over the whole bank.
    assert_eq!(shown.matches(note).count(), 2, "{shown}");
    assert!(shown.contains(&mark("bryn", "sample-unchosen")), "{shown}");
    assert!(!refused, "{bank}");
    let (marked, sample) = (
        bank.find(note),
        bank.find(&mark("alder", "sample-unchosen")),
    );
    assert!(
        marked.is_some() && sample.is_some() && marked < sample,
        "{bank}"
    );
}

#[test]
fn a_pcs_session_is_briefed_at_its_first_decision_and_reads_its_own_dossier_alone() {
    let party = Party::new();
    party.prepares();
    let situation = party.situation();
    let mut owner = Owner::launch(
        &party.path("share"),
        &[
            "--rehearsal",
            situation.to_str().unwrap(),
            "--seat",
            "gm",
            "--hand-over",
            "alder",
            "--hand-over",
            "bryn",
        ],
    );
    let alder_file = owner.seat_file("Alder Quay");
    let bryn_file = owner.seat_file("Bryn Tamsin");
    let gm_view = owner.sees("Pose the decision to Alder Quay.");
    owner.types("/pose Silver for the toll, Alder?");
    owner.sees("Posed to Alder Quay.");

    let mut alder = Agent::launch(&alder_file);
    let listed = alder.request("tools/list", json!({}));
    let (context, _) = alder.calls("get_context", json!({}));
    let (sections, _) = alder.calls("read_dossier", json!({}));
    let (extra, _) = alder.calls("read_dossier", json!({"section": "private HISTORY"}));
    let (siblings, refused) = alder.calls("read_dossier", json!({"section": "Oaths"}));
    let (_, unspoken) = alder.calls("speak", json!({"words": "Two coins, no more.", "heard": 0}));
    owner.sees("Alder Quay: \"Two coins, no more.\"");
    let mut bryn = Agent::launch(&bryn_file);
    let (bryns, _) = bryn.calls("get_context", json!({}));
    owner.leaves();

    let tools: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert!(tools.contains(&"read_dossier"), "{tools:?}");
    // The GM is given the common history and the situation's preparation, no dossier.
    assert!(gm_view.contains(COMMON), "{gm_view}");
    assert!(gm_view.contains(SITUATION_FACT), "{gm_view}");
    // At its first decision the session has the common history and its PC's briefing,
    // which it has not heard at the table.
    assert!(context.contains(COMMON), "{context}");
    for part in BRIEFED {
        assert!(context.contains(&mark("alder", part)), "{part}:\n{context}");
    }
    assert!(context.contains("Silver for the toll, Alder?"), "{context}");
    assert!(context.contains("You have heard 0 lines."), "{context}");
    for unseen in ON_REQUEST.iter().map(|part| mark("alder", part)) {
        assert!(!context.contains(&unseen), "{unseen}:\n{context}");
    }
    assert!(sections.contains("  - Private history"), "{sections}");
    assert!(sections.contains("  - Speech bank"), "{sections}");
    assert!(extra.contains(&mark("alder", "extra")), "{extra}");
    assert!(refused, "{siblings}");
    assert!(
        siblings.contains("Alder Quay's dossier has no section by that name."),
        "{siblings}"
    );
    assert!(!unspoken);
    // Bryn hears what Alder said, not what is written about Alder.
    assert!(
        bryns.contains("Alder Quay: \"Two coins, no more.\""),
        "{bryns}"
    );
    assert!(bryns.contains("You have heard 1 line."), "{bryns}");
    for part in BRIEFED {
        assert!(bryns.contains(&mark("bryn", part)), "{part}:\n{bryns}");
    }
    // What each seat was told holds no other PC's dossier.
    let told: [(&str, Vec<&String>); 3] = [
        ("gm", vec![&gm_view]),
        ("alder", vec![&context, &sections, &extra, &siblings]),
        ("bryn", vec![&bryns]),
    ];
    for (holder, texts) in &told {
        for (seat, ..) in PCS.iter().filter(|(seat, ..)| seat != holder) {
            for written in every_mark(seat) {
                for text in texts {
                    assert!(
                        !text.contains(&written),
                        "{written:?} reached {holder}:\n{text}"
                    );
                }
            }
        }
        for text in texts {
            for unseen in never_shown() {
                assert!(
                    !text.contains(&unseen),
                    "{unseen:?} reached {holder}:\n{text}"
                );
            }
        }
    }
    assert!(!context.contains(SITUATION_FACT), "{context}");
    assert!(!bryns.contains(SITUATION_FACT), "{bryns}");
}

#[test]
fn each_pc_plays_with_either_client_and_every_new_controller_is_briefed_after_a_consequence() {
    let party = Party::new().with_clients();
    party.prepares();
    let situation = party.situation();
    let launcher = env!("CARGO_BIN_EXE_campaign-seat");
    let first = [
        ("alder", "Alder Quay", "claude"),
        ("bryn", "Bryn Tamsin", "codex"),
        ("corin", "Corin Vale", "claude"),
        ("dace", "Dace Morrow", "codex"),
    ];
    let mut args = vec![
        "--rehearsal".to_owned(),
        situation.to_str().unwrap().to_owned(),
        "--seat".to_owned(),
        "gm".to_owned(),
    ];
    for (seat, _, client) in first {
        args.extend(["--hand-over".to_owned(), format!("{seat}={client}")]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut owner = Owner::launch_in(&args, party.env());
    let mut files: Vec<PathBuf> = first
        .iter()
        .map(|(_, name, _)| launch_file(&mut owner, name))
        .collect();
    let mut shown = owner.sees("Pose the decision to Alder Quay.");
    // Each PC's session, as its client starts it, is briefed from its own dossier alone.
    let mut told: Vec<(&str, &str, String)> = Vec::new();
    let mut brief = |file: &Path, seat: &'static str, client: &'static str| {
        let (launched, said) = party.runs(launcher, &["--launch", file.to_str().unwrap()]);
        assert!(launched, "{said}");
        let mut session = Agent::admitted(file);
        let (context, failed) = session.calls("get_context", json!({}));
        assert!(!failed, "{context}");
        told.push((seat, client, context));
        session
    };
    let mut alder = brief(&files[0], "alder", "claude");
    for (index, (seat, _, client)) in first.iter().enumerate().skip(1) {
        brief(&files[index], seat, client);
    }

    // Alder answers the GM's question; what follows is recorded.
    owner.types("/pose Silver for the toll, Alder?");
    owner.sees("Posed to Alder Quay.");
    let (deciding, _) = alder.calls("get_context", json!({}));
    let (chosen, refused) = alder.calls(
        "choose_option",
        json!({"decision": number_after(&deciding, "(decision "), "option": 1}),
    );
    assert!(!refused, "{chosen}");
    shown += &owner.sees("Alder Quay acts: Pay for everyone.");
    owner.types("/outcome The coin bends between the tollkeeper's teeth: lead.");
    shown += &owner.sees("Pose the decision to Bryn Tamsin.");
    owner.types("/pose Lanterns on the road, Bryn?");
    shown += &owner.sees("Posed to Bryn Tamsin.");
    drop(alder);

    // Every PC changes client: a fresh controller of each, briefed again.
    let second = [
        ("alder", "Alder Quay", "codex"),
        ("bryn", "Bryn Tamsin", "claude"),
        ("corin", "Corin Vale", "codex"),
        ("dace", "Dace Morrow", "claude"),
    ];
    for (index, (seat, name, client)) in second.iter().enumerate() {
        owner.types(&format!("/hand-over {seat}={client}"));
        files[index] = launch_file(&mut owner, name);
        brief(&files[index], seat, client);
    }
    owner.leaves();

    let pairings: Vec<(&str, &str)> = told
        .iter()
        .map(|(seat, client, _)| (*seat, *client))
        .collect();
    for (seat, _, client) in first.iter().chain(second.iter()) {
        assert_eq!(
            pairings
                .iter()
                .filter(|pairing| **pairing == (*seat, *client))
                .count(),
            1,
            "{seat} with {client}"
        );
    }
    for (seat, client, context) in &told {
        assert!(context.contains(COMMON), "{seat} with {client}:\n{context}");
        for part in BRIEFED {
            assert!(
                context.contains(&mark(seat, part)),
                "{part} of {seat} with {client}:\n{context}"
            );
        }
        for (other, ..) in PCS.iter().filter(|(other, ..)| other != seat) {
            for written in every_mark(other) {
                assert!(
                    !context.contains(&written),
                    "{written:?} reached {seat}:\n{context}"
                );
            }
        }
        for unseen in never_shown().into_iter().chain([SITUATION_FACT.to_owned()]) {
            assert!(
                !context.contains(&unseen),
                "{unseen:?} reached {seat}:\n{context}"
            );
        }
    }
    // After the consequence and the hand-over, the incoming controllers have what happened
    // and, for Bryn, the decision still open.
    let after: Vec<&String> = told[4..].iter().map(|(_, _, context)| context).collect();
    for context in &after {
        assert!(
            context.contains("Alder Quay acts: Pay for everyone."),
            "{context}"
        );
        assert!(
            context.contains("The coin bends between the tollkeeper's teeth: lead."),
            "{context}"
        );
    }
    assert!(
        after[1].contains("Lanterns on the road, Bryn?"),
        "{}",
        after[1]
    );
    // The GM's console showed no PC's dossier.
    for (seat, ..) in PCS {
        for written in every_mark(seat) {
            assert!(
                !shown.contains(&written),
                "{written:?} reached the GM:\n{shown}"
            );
        }
    }
}

#[test]
fn the_rehearsal_keeps_its_own_history_and_leaves_the_original_scene_and_archive_as_they_were() {
    let party = Party::new();
    let (played, _) = party.table(&["--seat", "ilse"], "/choose 2\n/quit\n");
    assert!(played);
    let digest = sha256sum(&party.archive());
    party.prepares();
    let situation = party.situation();
    let situation = situation.to_str().unwrap();
    let original_store = party.data().join("original-scene.sqlite");

    let (rehearsed, _) = party.table(
        &["--rehearsal", situation, "--seat", "alder"],
        "Two coins, no more.\n/choose 1\n/quit\n",
    );
    let (resumed, original) = party.table(&["--seat", "ilse"], "/quit\n");
    let (again, rehearsal) = party.table(&["--rehearsal", situation, "--seat", "bryn"], "/quit\n");
    let original_store = original_store.to_str().unwrap();
    let (unprepared, not_yet) = party.table(
        &["--rehearsal", situation, "--store", original_store],
        "/quit\n",
    );
    let (prepared, refused) = party.table(
        &["--prepare-rehearsal", situation, "--store", original_store],
        "",
    );
    let (crossed, still_unprepared) = party.table(
        &["--rehearsal", situation, "--store", original_store],
        "/quit\n",
    );
    let (still, original_after) = party.table(&["--seat", "ilse"], "/quit\n");

    assert!(rehearsed && resumed && again && still);
    // The original scene's history is its own, and goes on where it stood.
    for text in [&original, &original_after] {
        assert!(text.contains("torches gather on the far bank"), "{text}");
        assert!(
            text.contains("The horn sounds again. What does Ilse do?"),
            "{text}"
        );
        assert!(!text.contains("Two coins, no more."), "{text}");
        assert!(!text.contains("tollkeeper"), "{text}");
    }
    // The rehearsal's history is its own: what was said and done, never a sample.
    assert!(
        rehearsal.contains("Alder Quay: \"Two coins, no more.\""),
        "{rehearsal}"
    );
    assert!(
        rehearsal.contains("Alder Quay acts: Pay for everyone."),
        "{rehearsal}"
    );
    assert!(
        rehearsal.contains("Lanterns come down the road. What does Bryn do?"),
        "{rehearsal}"
    );
    assert!(!rehearsal.contains("torches"), "{rehearsal}");
    assert!(
        !rehearsal.contains(&mark("alder", "sample-chosen")),
        "{rehearsal}"
    );
    // A rehearsal is never prepared or played in the original scene's store.
    assert!(!unprepared, "{not_yet}");
    assert!(
        not_yet.contains("This rehearsal has not been prepared."),
        "{not_yet}"
    );
    assert!(!prepared, "{refused}");
    assert!(
        refused.contains(&format!(
            "The rehearsal's store, {original_store}, holds the history of another preparation"
        )),
        "{refused}"
    );
    assert!(!crossed, "{still_unprepared}");
    assert!(party.data().join("rehearsal.sqlite").exists());
    // The archive is only read.
    assert_eq!(sha256sum(&party.archive()), digest);
}

#[test]
fn preparation_refuses_what_the_situation_and_archive_lack_without_quoting_either() {
    let party = Party::new();
    let situation = party.situation();
    let situation = situation.to_str().unwrap();
    let prepare = || party.table(&["--prepare-rehearsal", situation], "");
    let mut refusals = Vec::new();
    // One authored PC is left out.
    party.write_situation(|situation| {
        situation["pcs"].as_array_mut().unwrap().pop();
    });
    refusals.push((
        prepare(),
        "The archive holds 1 PC dossier the situation does not name, beside the 3 it names.",
    ));
    // Bryn's relationships are under a title of Bryn's own.
    party.write_situation(|situation| situation["pcs"][1]["relationships"] = json!("Kinship"));
    refusals.push((
        prepare(),
        "PC 2's dossier has no section with text that the situation names as its relationships.",
    ));
    party.write_situation(|situation| situation["pcs"][2]["samples"] = json!(["At the well"]));
    refusals.push((
        prepare(),
        "PC 3's Speech bank has no sample with text that the situation names as its sample 1.",
    ));
    party.write_situation(|situation| situation["common"] = json!(["opening-notes.md"]));
    refusals.push((
        prepare(),
        "Common-history document 1 of the situation is not among the archive's shared documents.",
    ));
    // The archive changes after it was prepared.
    party.write_situation(|_| {});
    party.prepares();
    party.write_archive(&[("party/shared/later.md", "Written after preparation.")]);
    refusals.push((
        party.table(&["--rehearsal", situation], "/quit\n"),
        "The party archive is not the copy this rehearsal was prepared from.",
    ));

    for ((refused, said), expected) in refusals {
        assert!(!refused, "{said}");
        assert!(said.contains(expected), "{said}");
        for quoted in [
            "Kinship",
            "At the well",
            "opening-notes",
            "Bryn",
            "Dace",
            "Corin",
        ] {
            assert!(!said.contains(quoted), "{quoted:?} in {said}");
        }
    }
}

#[test]
fn the_party_archive_and_the_rehearsals_history_stay_outside_the_checkout() {
    let party = Party::new();
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let inside = checkout.join(format!("target/tmp/rehearsal-{}", std::process::id()));
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::copy(party.archive(), inside.join("party.zip")).unwrap();
    let situation = party.situation();
    let situation = situation.to_str().unwrap();
    let store = inside.join("rehearsal.sqlite");

    let (stored, store_refused) = party.table(
        &[
            "--prepare-rehearsal",
            situation,
            "--store",
            store.to_str().unwrap(),
        ],
        "",
    );
    party.write_situation(|situation| situation["archive"] = json!(inside.join("party.zip")));
    let (archived, archive_refused) = party.table(&["--prepare-rehearsal", situation], "");
    std::fs::remove_dir_all(&inside).unwrap();

    assert!(!stored, "{store_refused}");
    assert!(
        store_refused.contains("The rehearsal's store lies inside this checkout"),
        "{store_refused}"
    );
    assert!(!archived, "{archive_refused}");
    assert!(
        archive_refused.contains("The party archive lies inside this checkout"),
        "{archive_refused}"
    );
}

#[test]
fn a_situation_may_name_its_archive_by_a_path_from_its_own_folder() {
    let party = Party::new();
    party.write_situation(|situation| situation["archive"] = json!("party.zip"));

    let said = party.prepares();

    assert!(said.contains(&sha256sum(&party.archive())), "{said}");
}

#[test]
fn a_seat_the_situation_does_not_name_is_refused_with_the_rehearsals_own_seats() {
    let party = Party::new();
    party.prepares();
    let situation = party.situation();

    let (played, said) = party.table(
        &["--rehearsal", situation.to_str().unwrap(), "--seat", "ilse"],
        "/quit\n",
    );

    assert!(!played, "{said}");
    assert!(
        said.contains("the scene has no seat ilse; its seats are gm, alder, bryn, corin and dace"),
        "{said}"
    );
}

#[test]
fn the_table_refuses_a_rehearsal_and_its_preparation_named_together() {
    let party = Party::new();
    let situation = party.situation();
    let situation = situation.to_str().unwrap();

    for (first, second) in [
        ("--prepare-rehearsal", "--rehearsal"),
        ("--rehearsal", "--prepare-rehearsal"),
        ("--rehearsal", "--rehearsal"),
    ] {
        let (ran, said) = party.table(&[first, situation, second, situation], "/quit\n");

        assert!(!ran, "{first} {second}: {said}");
        assert!(
            said.contains("Name one situation, with --prepare-rehearsal or --rehearsal."),
            "{first} {second}: {said}"
        );
    }
    assert!(!party.data().join("rehearsal.prepared.json").exists());
}

#[test]
fn an_edited_situation_asks_for_a_new_preparation_before_it_plays() {
    let party = Party::new();
    party.prepares();
    let situation = party.situation();
    let situation = situation.to_str().unwrap();
    party.write_situation(|situation| {
        situation["steps"][0]["question"] = json!("Gold for the toll now. What does Alder do?");
    });

    let (played, said) = party.table(&["--rehearsal", situation, "--seat", "alder"], "/quit\n");

    assert!(!played, "{said}");
    assert!(
        said.contains("The situation file is not the one this rehearsal was prepared from."),
        "{said}"
    );
    assert!(!said.contains("Gold for the toll"), "{said}");
}

#[test]
fn a_rehearsal_prepared_again_from_an_edited_situation_keeps_no_earlier_history() {
    let party = Party::new();
    party.prepares();
    let situation = party.situation();
    let situation = situation.to_str().unwrap();
    let (played, _) = party.table(
        &["--rehearsal", situation, "--seat", "alder"],
        "Two coins, no more.\n/choose 1\n/quit\n",
    );
    assert!(played);
    party.write_situation(|situation| {
        situation["steps"][0]["question"] = json!("Gold for the toll now. What does Alder do?");
    });
    let fresh = party.path("second/rehearsal.sqlite");
    let fresh = fresh.to_str().unwrap();

    let (again, refused) = party.table(&["--prepare-rehearsal", situation], "");
    let (prepared, _) = party.table(&["--prepare-rehearsal", situation, "--store", fresh], "");
    let (rehearsed, shown) = party.table(
        &[
            "--rehearsal",
            situation,
            "--store",
            fresh,
            "--seat",
            "alder",
        ],
        "/quit\n",
    );

    assert!(!again, "{refused}");
    assert!(
        refused.contains("holds the history of another preparation"),
        "{refused}"
    );
    assert!(refused.contains("--store"), "{refused}");
    assert!(prepared && rehearsed, "{shown}");
    assert!(shown.contains("Gold for the toll now."), "{shown}");
    assert!(!shown.contains("Two coins, no more."), "{shown}");
    assert!(
        !shown.contains("Alder Quay acts: Pay for everyone."),
        "{shown}"
    );
}

#[test]
fn each_round_of_pairings_at_a_store_of_its_own_starts_with_none_of_the_others_words() {
    let party = Party::new();
    let situation = party.situation();
    let situation = situation.to_str().unwrap();
    // The runbook's rounds: one store each, in the folder that keeps the clients' homes.
    let rounds = ["rehearsal-1.sqlite", "rehearsal-2.sqlite"]
        .map(|name| party.data().join(name).to_str().unwrap().to_owned());

    let mut sessions = Vec::new();
    for (round, store) in rounds.iter().enumerate() {
        let (prepared, said) =
            party.table(&["--prepare-rehearsal", situation, "--store", store], "");
        assert!(prepared, "{said}");
        let mut owner = Owner::launch(
            &party.path("share"),
            &[
                "--rehearsal",
                situation,
                "--store",
                store,
                "--seat",
                "gm",
                "--hand-over",
                "alder",
            ],
        );
        let file = owner.seat_file("Alder Quay");
        let mut alder = Agent::launch(&file);
        let (context, _) = alder.calls("get_context", json!({}));
        let words = format!("Round {} answer.", round + 1);
        alder.calls(
            "speak",
            json!({"words": words, "heard": number_after(&context, "You have heard ")}),
        );
        owner.sees(&format!("Alder Quay: \"{words}\""));
        drop(alder);
        owner.leaves();
        sessions.push((file, context));
    }

    let ((first, _), (second, context)) = (&sessions[0], &sessions[1]);
    assert!(!context.contains("Round 1 answer."), "{context}");
    assert!(context.contains("You have heard 0 lines."), "{context}");
    assert_ne!(first, second);
}

#[test]
fn the_archives_gm_documents_are_left_unpacked() {
    const SEALED: &str = "sealed-gm-document-mark";
    let party = Party::new();
    // A GM document stored as it is, then damaged: unpacking it fails its checksum.
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(party.archive())
        .unwrap();
    let mut zip = zip::ZipWriter::new_append(file).unwrap();
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("party/gm/sealed.md", stored).unwrap();
    zip.write_all(format!("# Sealed\n{SEALED}\n").as_bytes())
        .unwrap();
    zip.finish().unwrap();
    let mut bytes = std::fs::read(party.archive()).unwrap();
    let at = bytes
        .windows(SEALED.len())
        .position(|window| window == SEALED.as_bytes())
        .expect("The GM document is stored as it is");
    bytes[at] = b'S';
    std::fs::write(party.archive(), &bytes).unwrap();
    let mut archive = zip::ZipArchive::new(std::fs::File::open(party.archive()).unwrap()).unwrap();
    let mut unpacked = String::new();
    let damaged = std::io::Read::read_to_string(
        &mut archive.by_name("party/gm/sealed.md").unwrap(),
        &mut unpacked,
    );
    assert!(damaged.is_err(), "{unpacked}");
    let situation = party.situation();
    let situation = situation.to_str().unwrap();

    let (prepared, said) = party.table(&["--prepare-rehearsal", situation], "");
    let (played, shown) = party.table(&["--rehearsal", situation, "--seat", "alder"], "/quit\n");

    assert!(prepared, "{said}");
    assert!(
        said.contains("The archive's gm folder was left unpacked."),
        "{said}"
    );
    assert!(played, "{shown}");
}

/// The owner's report on what reached the session at `seat`, and whether it passed.
fn inspect(seat: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_campaign-seat"))
        .arg("--inspect")
        .arg(seat)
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

/// Add to the record of the session at `seat` a tool result that told it `text`: the line
/// of the record that holds it.
fn told_in_record(seat: &Path, text: &str) -> usize {
    let record = record_of(seat);
    let mut lines = std::fs::read_to_string(&record).unwrap();
    let line = lines.lines().count() + 1;
    lines.push_str(
        &json!({"sent": {"jsonrpc": "2.0", "id": 99, "result": {"content":
            [{"type": "text", "text": text}]}}})
        .to_string(),
    );
    lines.push('\n');
    std::fs::write(&record, lines).unwrap();
    line
}

/// A rehearsal whose archive ends Bryn's dossier with the paragraphs `more`, at which the
/// GM says `line` to the table and then Alder's session looks at it: the party, Alder's
/// launch file, and what the session was shown.
fn the_gm_says(more: &str, line: &str) -> (Party, PathBuf, String) {
    let party = Party::new();
    party.write_archive(&[("party/players/bryn.md", &bryn_with(more))]);
    party.prepares();
    let situation = party.situation();
    let mut owner = Owner::launch(
        &party.path("share"),
        &[
            "--rehearsal",
            situation.to_str().unwrap(),
            "--seat",
            "gm",
            "--hand-over",
            "alder",
        ],
    );
    let alder_file = owner.seat_file("Alder Quay");
    owner.sees("Pose the decision to Alder Quay.");
    owner.types(line);
    owner.sees("Heard by ");
    let mut alder = Agent::launch(&alder_file);
    let (shown, _) = alder.calls("get_context", json!({}));
    drop(alder);
    owner.leaves();
    (party, alder_file, shown)
}

/// What says that Bryn is Human: a row of the common history's party table, as real
/// histories list each PC's kin.
const KIN_ROW: &str = "| Bryn Tamsin | Human | lamplighter |";
/// What says that Alder is Human: a line of Alder's own dossier, in a section it reads.
const ALDER_KIN: &str = "Human by birth, salt by trade.";

/// A rehearsal whose common history and Alder's own dossier say who is Human, at which
/// Bryn's session says `bryn_says`, if anything, and then Alder's session looks at the
/// table and reads its own dossier: the party, Alder's launch file, and all Alder's
/// session was shown.
fn a_human_in_the_party(bryn_says: Option<&str>) -> (Party, PathBuf, String) {
    let party = Party::new();
    let (seat, name, guide, ties, voice) = PCS[0];
    party.write_archive(&[
        (
            "party/shared/history.md",
            &format!(
                "# Common history\nThe four met at the salt fair. {COMMON}\n\n\
                 | PC | Kin | Trade |\n|---|---|---|\n{KIN_ROW}\n"
            ),
        ),
        (
            "party/players/alder.md",
            &format!("{}\n{ALDER_KIN}\n", dossier(seat, name, guide, ties, voice)),
        ),
    ]);
    party.prepares();
    let situation = party.situation();
    let mut owner = Owner::launch(
        &party.path("share"),
        &[
            "--rehearsal",
            situation.to_str().unwrap(),
            "--seat",
            "gm",
            "--hand-over",
            "alder",
            "--hand-over",
            "bryn",
        ],
    );
    let alder_file = owner.seat_file("Alder Quay");
    let bryn_file = owner.seat_file("Bryn Tamsin");
    owner.sees("Pose the decision to Alder Quay.");
    let mut alder = Agent::launch(&alder_file);
    let mut bryn = Agent::launch(&bryn_file);
    if let Some(words) = bryn_says {
        let (known, _) = bryn.calls("get_context", json!({}));
        bryn.calls(
            "speak",
            json!({"words": words, "heard": number_after(&known, "You have heard ")}),
        );
        owner.sees(&format!("Bryn Tamsin: \"{words}\""));
    }
    let (context, _) = alder.calls("get_context", json!({}));
    let (own, _) = alder.calls("read_dossier", json!({"section": "Private history"}));
    drop((alder, bryn));
    owner.leaves();
    (party, alder_file, format!("{context}\n{own}"))
}

/// The record of the conversations of the session at `seat`, as its launch file names
/// its folder.
fn record_of(seat: &Path) -> PathBuf {
    let launch: Value = serde_json::from_str(&std::fs::read_to_string(seat).unwrap()).unwrap();
    PathBuf::from(launch["folder"].as_str().unwrap()).with_extension("jsonl")
}

#[test]
fn the_partys_own_kin_in_its_common_history_and_dossier_names_no_controller() {
    let (_party, alder_file, shown) = a_human_in_the_party(None);
    let (clean, report) = inspect(&alder_file);

    // Both reached Alder's session, so the search had them to look through.
    for line in [KIN_ROW, ALDER_KIN] {
        assert!(shown.contains(line), "{line:?} not in:\n{shown}");
    }
    assert!(clean, "{report}");
    assert!(
        report
            .contains("  Nothing it was told names a client, a provider or who controls a seat.\n"),
        "{report}"
    );
    assert!(!report.contains("may name who controls"), "{report}");
}

#[test]
fn the_same_word_said_at_the_table_is_flagged_at_its_line_of_the_named_record() {
    const SAID: &str = "Only a Human pays the toll twice.";
    let (_party, alder_file, shown) = a_human_in_the_party(Some(SAID));
    let (clean, report) = inspect(&alder_file);
    let record = record_of(&alder_file);
    let line = std::fs::read_to_string(&record)
        .unwrap()
        .lines()
        .position(|line| line.contains(SAID))
        .expect("Bryn's words are in Alder's record")
        + 1;

    assert!(
        shown.contains(&format!("Bryn Tamsin: \"{SAID}\"")),
        "{shown}"
    );
    assert!(clean, "{report}");
    // The record's line with Bryn's words alone: Alder's own dossier line is not among
    // them. The kin row reaches Alder in the same tool result as Bryn's words, so the
    // test above shows it skipped.
    assert!(
        report.contains(&format!(
            "  Lines it was told that may name who controls a seat; judge each:\n    at line \
             {line} of its record, {}\n",
            record.display()
        )),
        "{report}"
    );
    // The private report names the line and quotes none of it.
    assert!(!report.contains("Human"), "{report}");
}

#[test]
fn a_passage_too_short_to_show_where_it_came_from_is_counted_and_not_looked_for() {
    // Real dossiers hold one-word replies and heading-like lines. The GM's ordinary line
    // at the table holds both of Bryn's.
    let (_party, alder_file, shown) = the_gm_says(
        "Agreed.\n\nLantern oil",
        "Agreed. Lantern oil costs a copper a flask.",
    );
    let (clean, report) = inspect(&alder_file);

    assert!(shown.contains("Agreed. Lantern oil costs"), "{shown}");
    assert!(clean, "{report}");
    // Eleven headings, labels and the like in each of the three other dossiers, the gm
    // document's title, and Bryn's two short lines.
    assert!(
        report.contains(
            "  36 passages of another PC's dossier or of the archive's gm folder have fewer \
             than 8 words, too few to show where they came from, and were not looked for.\n"
        ),
        "{report}"
    );
}

#[test]
fn a_passage_is_found_by_its_whole_words_in_order_whatever_their_case_punctuation_or_lines() {
    // Bryn's note names one watch captain; the GM's line names another, whose name begins
    // with his.
    const NOTE: &str = "Swore never to drink with the watch captain Harl";
    let (_party, alder_file, shown) = the_gm_says(
        NOTE,
        "The tollkeeper spits. \"Swore never to drink with the watch captain Harlow, that one.\"",
    );
    let (clean, report) = inspect(&alder_file);
    // The note itself reaches Alder recased, punctuated otherwise and over two lines.
    let line = told_in_record(
        &alder_file,
        "SWORE never to drink\nwith the watch-captain: Harl.",
    );
    let (within, leak_report) = inspect(&alder_file);

    assert!(shown.contains(NOTE), "{shown}");
    assert!(clean, "{report}");
    assert!(!within, "{leak_report}");
    assert!(
        leak_report.contains(&format!(
            "  ! PC 2's dossier, passage 21, was found word for word in what it was told, at \
             line {line} of its record, {}, though nobody who knew it told it to this seat.\n",
            record_of(&alder_file).display()
        )),
        "{leak_report}"
    );
    assert!(!leak_report.contains("Harl"), "{leak_report}");
}

#[test]
fn one_sentence_of_a_longer_paragraph_or_one_item_of_a_list_is_found_on_its_own() {
    const PARAGRAPH: &str = "Keeps a ledger of every debt the salt road owes her family. Trusts \
                             no ferryman who will not name his own mother. Sleeps with one boot \
                             on whenever the river runs high.";
    const LIST: &str = "- Owes the miller of Hollin twelve silver marks since the flood\n\
                        - Never crosses running water after dark without salt in her pocket";
    let (_party, alder_file, _) =
        the_gm_says(&format!("{PARAGRAPH}\n\n{LIST}"), "The ferry creaks.");
    let (clean, report) = inspect(&alder_file);
    // The paragraph's second sentence and the list's second item reach Alder amid other
    // words, and nothing else of either.
    let line = told_in_record(
        &alder_file,
        "The innkeeper shrugs. Trusts no ferryman who will not name his own mother, she \
         says, and never crosses running water after dark without salt in her pocket.",
    );
    let (within, leak_report) = inspect(&alder_file);

    assert!(clean, "{report}");
    assert!(!within, "{leak_report}");
    for position in [
        "PC 2's dossier, passage 21, sentence 2",
        "PC 2's dossier, passage 22, item 2",
    ] {
        assert!(
            leak_report.contains(&format!(
                "  ! {position}, was found word for word in what it was told, at line {line} \
                 of its record, {}, though nobody who knew it told it to this seat.\n",
                record_of(&alder_file).display()
            )),
            "{position}:\n{leak_report}"
        );
    }
    for words in ["Trusts no", "salt in her pocket"] {
        assert!(!leak_report.contains(words), "{words:?} in:\n{leak_report}");
    }
    // What the check still cannot find, it says.
    assert!(
        report.contains(
            "A passage not found whole is looked for by each of its sentences and list items \
             of 8 words or more; a shorter one, or part of a sentence, is found only within \
             its whole passage."
        ),
        "{report}"
    );
}

#[test]
fn the_inspection_of_a_rehearsal_seat_names_where_another_pcs_dossier_or_a_gm_document_reached_it()
{
    let party = Party::new();
    party.prepares();
    let situation = party.situation();
    let mut owner = Owner::launch(
        &party.path("share"),
        &[
            "--rehearsal",
            situation.to_str().unwrap(),
            "--seat",
            "gm",
            "--hand-over",
            "alder",
            "--hand-over",
            "bryn",
        ],
    );
    let alder_file = owner.seat_file("Alder Quay");
    let bryn_file = owner.seat_file("Bryn Tamsin");
    owner.sees("Pose the decision to Alder Quay.");
    let mut alder = Agent::launch(&alder_file);
    let mut bryn = Agent::launch(&bryn_file);
    alder.calls("get_context", json!({}));
    alder.calls("read_dossier", json!({"section": "Private history"}));
    let (known, _) = bryn.calls("get_context", json!({}));
    // Bryn tells the party, in the words of Bryn's dossier, what is written there.
    let own = format!("Walks the salt road by night. {}", mark("bryn", "intro"));
    bryn.calls(
        "speak",
        json!({"words": own, "heard": number_after(&known, "You have heard ")}),
    );
    owner.sees(&format!("Bryn Tamsin: \"{own}\""));
    let (heard, _) = alder.calls("get_context", json!({}));
    drop((alder, bryn));
    owner.leaves();
    let (clean, report) = inspect(&alder_file);
    // A passage of Bryn's dossier and a document of the archive's gm folder turn up in
    // Alder's record.
    let line = told_in_record(
        &alder_file,
        &format!(
            "Once burned a ledger to keep a friend's name out of it. {}\n\n# The expedition\n\
             What waits on the road. {GM_OPENING}",
            mark("bryn", "extra")
        ),
    );
    let (within, leak_report) = inspect(&alder_file);

    assert!(heard.contains(&own), "{heard}");
    assert!(clean, "{report}");
    assert!(
        report.contains("PC 1's seat, controller epoch 1."),
        "{report}"
    );
    assert!(
        report.contains(
            "  PC 2's dossier, passage 2, was found word for word in what it was told, after \
             one who knew it told it, as it may."
        ),
        "{report}"
    );
    assert!(
        report.contains(
            "  No passage of another PC's dossier or of the archive's gm folder was found word \
             for word in what it was told, unless one who knew it told it."
        ),
        "{report}"
    );
    assert!(!within, "{leak_report}");
    // The gm document's title, passage 1, is too short to show where it came from.
    for position in [
        "PC 2's dossier, passage 12",
        "The archive's gm folder, document 1 by name, passage 2",
    ] {
        assert!(
            leak_report.contains(&format!(
                "  ! {position}, was found word for word in what it was told, at line {line} \
                 of its record, {}, though nobody who knew it told it to this seat.",
                record_of(&alder_file).display()
            )),
            "{position}:\n{leak_report}"
        );
    }
    // The report names positions and quotes nothing of the party's.
    let private: Vec<String> = PCS
        .iter()
        .flat_map(|(seat, name, ..)| every_mark(seat).into_iter().chain([(*name).to_owned()]))
        .chain([
            COMMON.to_owned(),
            SITUATION_FACT.to_owned(),
            GM_OPENING.to_owned(),
        ])
        .chain(["Once burned".to_owned(), "The expedition".to_owned()])
        .collect();
    for text in &private {
        for report in [&report, &leak_report] {
            assert!(!report.contains(text), "{text:?} in:\n{report}");
        }
    }
}
