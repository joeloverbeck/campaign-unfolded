//! The private rehearsal in free play's form, played by scripted seats from the repository's
//! public sample in `tests/free-play-rehearsal`: a situation for the three stand-in
//! characters of the public scene of free play, and a party archive invented for this
//! repository, packed outside the checkout as the owner keeps theirs. The situation gives
//! the framing, the common history, each PC's parts of its dossier and the GM's
//! preparation, with no decisions. A second situation of the same archive, `apart.json`,
//! starts with the party in two places.

mod sample;
mod support;

use sample::{document, lines, section, situation, situation_in};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use support::free::{
    acts, at, follows, goes, heard, narration, opening, opens, outcome, speech, told_in, told_to,
    waits,
};
use support::holds;
use support::play::{Agent, Owner};

/// One PC of the sample's situation.
struct SamplePc {
    seat: String,
    dossier: String,
}

impl SamplePc {
    fn all() -> Vec<Self> {
        situation()["pcs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pc| Self {
                seat: pc["seat"].as_str().unwrap().to_owned(),
                dossier: document(&format!("players/{}", pc["dossier"].as_str().unwrap())),
            })
            .collect()
    }

    /// What its seat is given from its dossier: the sections the situation names as its
    /// quick guide, sheet, relationships and voice direction, and its chosen samples.
    fn briefed(&self) -> Vec<String> {
        let pc = situation()["pcs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|pc| pc["seat"] == self.seat.as_str())
            .unwrap()
            .clone();
        let mut briefed = Vec::new();
        for part in ["quick_guide", "sheet", "relationships", "voice"] {
            let heading = format!("## {}", pc[part].as_str().unwrap());
            briefed.extend(section(&self.dossier, &heading));
        }
        for sample in pc["samples"].as_array().unwrap() {
            let heading = format!("### {}", sample.as_str().unwrap());
            briefed.extend(section(&self.dossier, &heading));
        }
        briefed
    }

    /// What stays in its dossier until its seat asks: every line it is not briefed with.
    fn on_request(&self) -> Vec<String> {
        let briefed = self.briefed();
        lines(&self.dossier)
            .into_iter()
            .filter(|line| !briefed.contains(line))
            .collect()
    }
}

/// The fewest words in a row that quote a passage: a shorter run is a stock phrase or a
/// name that innocent text holds too.
const QUOTED_WORDS: usize = 6;

/// Whether `text` quotes `passage`: it holds a run of [`QUOTED_WORDS`] of the passage's
/// words in a row, whole and in any case, whatever punctuation or quotation marks surround
/// them. A passage of fewer words is never quoted.
fn quotes(text: &str, passage: &str) -> bool {
    let words: Vec<&str> = passage
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words
        .windows(QUOTED_WORDS)
        .any(|run| holds(text, &run.join(" ")))
}

#[test]
fn a_passage_is_quoted_by_a_run_of_its_whole_words_and_not_by_a_fragment_or_a_longer_word() {
    let passage = "Garrow Teague owes her eleven silver, and she has stopped reminding him of it.";
    let sample = "> \"So: you carry the crate, we carry the risk, and you pay the toll.\"";

    // A run of its words, in another case and with other punctuation, is a quotation.
    assert!(quotes(
        "She says that garrow teague owes her ELEVEN silver: so be it.",
        passage
    ));
    assert!(quotes(
        "Maren: So, you carry the crate, we carry the risk.",
        sample
    ));
    // A short fragment, a name or a stock phrase is not, nor a run inside longer words.
    for innocent in [
        "Garrow Teague owes her a favour.",
        "Garrow Teague and Maren Esk have had their say.",
        "MacGarrow Teague owes her eleven silvery coins, and she has stopped.",
    ] {
        assert!(!quotes(innocent, passage), "{innocent:?}");
    }
    // A passage too short to quote is never found, even word for word.
    assert!(!quotes("Maren Esk has had her say.", "Maren Esk"));
}

/// The common history every seat is given.
fn common() -> Vec<String> {
    lines(&document("shared/how-we-met.md"))
}

/// What no seat and no output of the table may hold: the expedition's opening, which the
/// situation leaves out of the common history, and the archive's gm folder.
fn never_shown() -> Vec<String> {
    let mut never = lines(&document("shared/the-road-north.md"));
    never.extend(lines(&document("gm/the-road-north.md")));
    never
}

/// The GM's preparation for free play, and the GM's own fact.
fn the_gms_own() -> Vec<String> {
    let situation = situation();
    let mut own: Vec<String> = situation["preparation"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note.as_str().unwrap().to_owned())
        .collect();
    own.push(situation["secrets"][0]["fact"].as_str().unwrap().to_owned());
    own
}

/// The owner's private files for a rehearsal of the sample, outside the checkout: the
/// situation, the archive packed beside it, and the table's data folder.
struct Rehearsal {
    dir: support::Scratch,
}

impl Rehearsal {
    /// The sample's situation as `change` makes it, with its archive packed beside it.
    fn with(change: impl FnOnce(&mut Value)) -> Self {
        let mut situation = situation();
        change(&mut situation);
        Self::of(&situation)
    }

    /// `situation`, with the sample's archive packed beside it.
    fn of(situation: &Value) -> Self {
        let rehearsal = Self {
            dir: support::Scratch::new(),
        };
        sample::pack(rehearsal.dir.path(), situation);
        rehearsal
    }

    fn new() -> Self {
        Self::with(|_| {})
    }

    fn path(&self, path: &str) -> PathBuf {
        self.dir.path().join(path)
    }

    /// Where the situation names its archive: beside it.
    fn archive(&self) -> PathBuf {
        self.path("party.zip")
    }

    fn situation(&self) -> String {
        self.path("situation.json").display().to_string()
    }

    fn data(&self) -> PathBuf {
        self.path("share")
    }

    fn store(&self) -> String {
        self.path("share/campaign-unfolded/free-play-rehearsal.sqlite")
            .display()
            .to_string()
    }

    /// Run `campaign-table` with this rehearsal's data folder: whether it succeeded, and all
    /// it wrote.
    fn table(&self, args: &[&str]) -> (bool, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
            .args(args)
            .env("XDG_DATA_HOME", self.data())
            .stdin(Stdio::null())
            .output()
            .expect("The table runs");
        (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    }

    fn prepare(&self) -> (bool, String) {
        self.table(&[
            "--prepare-rehearsal",
            &self.situation(),
            "--store",
            &self.store(),
        ])
    }

    fn prepares(&self) -> String {
        let (prepared, said) = self.prepare();
        assert!(prepared, "{said}");
        said
    }

    /// The table of the prepared rehearsal, with the owner at the console as Ilse and the
    /// seats `handed` handed to stand-ins.
    fn sits(&self, handed: &[&str]) -> Owner {
        let (situation, store) = (self.situation(), self.store());
        let mut args = vec![
            "--rehearsal",
            &situation,
            "--store",
            &store,
            "--seat",
            "ilse",
        ];
        for seat in handed {
            args.extend(["--hand-over", seat]);
        }
        Owner::launch(&self.data(), &args)
    }
}

/// The SHA-256 of the file at `path`, as `sha256sum` reports it.
fn sha256sum(path: &Path) -> String {
    let out = Command::new("sha256sum").arg(path).output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()[..64].to_owned()
}

/// The names of the tools `agent`'s seat is offered.
fn tools(agent: &mut Agent) -> Vec<String> {
    let listed = agent.request("tools/list", json!({}));
    listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect()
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

/// Add to the record of the session at `seat` a tool result that told it `text`.
fn told_in_record(seat: &Path, text: &str) {
    let launch: Value = serde_json::from_str(&std::fs::read_to_string(seat).unwrap()).unwrap();
    let record = PathBuf::from(launch["folder"].as_str().unwrap()).with_extension("jsonl");
    let mut lines = std::fs::read_to_string(&record).unwrap();
    lines.push_str(
        &json!({"sent": {"jsonrpc": "2.0", "id": 99, "result": {"content":
            [{"type": "text", "text": text}]}}})
        .to_string(),
    );
    lines.push('\n');
    std::fs::write(&record, lines).unwrap();
}

#[test]
fn the_public_sample_is_prepared_for_free_play_showing_counts_and_the_archives_digest_alone() {
    let rehearsal = Rehearsal::new();

    let said = rehearsal.prepares();

    let record = rehearsal.path("share/campaign-unfolded/free-play-rehearsal.prepared.json");
    let mode = std::fs::metadata(&record).unwrap().permissions().mode() & 0o777;
    assert!(
        said.contains(
            "The rehearsal is prepared for free play: 3 PCs, 1 common-history document, \
             3 speech samples and 3 notes of the GM's preparation. The archive's gm folder \
             was left unpacked."
        ),
        "{said}"
    );
    assert!(said.contains(&sha256sum(&rehearsal.archive())), "{said}");
    assert_eq!(mode, 0o600);
    // The owner's terminal shows counts and the digest, never what the situation or the
    // archive says.
    let situation = situation();
    let mut words = vec![
        situation["title"].as_str().unwrap().to_owned(),
        situation["framing"].as_str().unwrap().to_owned(),
    ];
    words.extend(the_gms_own());
    words.extend(common());
    words.extend(never_shown());
    for pc in SamplePc::all() {
        words.extend(lines(&pc.dossier));
    }
    for unseen in words {
        assert!(!said.contains(&unseen), "{unseen:?} was shown:\n{said}");
    }
}

#[test]
fn scripted_seats_play_the_public_sample_in_beats_each_given_its_own_alone() {
    let rehearsal = Rehearsal::new();
    let prepared = rehearsal.prepares();
    let digest = sha256sum(&rehearsal.archive());
    let mut owner = rehearsal.sits(&["gm", "garrow", "maren"]);
    let garrow_file = owner.seat_file("Garrow Teague");
    let gm_file = owner.seat_file("The GM");
    let maren_file = owner.seat_file("Maren Esk");
    let mut console = owner.sees("Nothing needs your response now.");

    let mut gm = Agent::launch(&gm_file);
    let gm_tools = tools(&mut gm);
    let gm_context = acts(&mut gm, "get_context", json!({}));
    let opened = acts(
        &mut gm,
        "open_beat",
        opening(
            1,
            &[
                narration("The barge groans against the gates as the water slackens."),
                speech(
                    "Sabe Rook",
                    "Rope, hands, anything! She grounds by moonrise.",
                ),
            ],
        ),
    );
    console.push_str(&owner.sees("Needs your response: Your say in beat 1"));
    let gm_waits = waits(gm);
    let mut garrow = Agent::launch(&garrow_file);
    let garrow_tools = tools(&mut garrow);
    let garrow_context = acts(&mut garrow, "get_context", json!({}));
    let garrow_bank = acts(
        &mut garrow,
        "read_dossier",
        json!({"section": "Speech bank"}),
    );
    let garrow_said = acts(
        &mut garrow,
        "say",
        json!({"beat": 1, "words": "Hold that lantern high, Ilse.",
               "attempt": "Wade out through the race and make a line fast to the barge's bow."}),
    );
    let mut maren = Agent::launch(&maren_file);
    let maren_context = acts(&mut maren, "get_context", json!({}));
    let maren_private = acts(
        &mut maren,
        "read_dossier",
        json!({"section": "Private history"}),
    );
    let maren_said = acts(&mut maren, "say", json!({"beat": 1, "pass": true}));
    owner.types(
        "I have the light. /attempt Hold the lantern over the race to show Garrow his footing.",
    );
    console.push_str(&owner.sees("Said in beat 1."));
    let (mut gm, gm_woken) = gm_waits.join().unwrap();
    let mut gm_told = vec![
        gm_context.clone(),
        opened,
        gm_woken.clone(),
        follows(
            &mut gm,
            1,
            "Garrow Teague",
            "Garrow reaches the bow chest deep and makes the line fast.",
        ),
        follows(
            &mut gm,
            1,
            "Ilse Varrow",
            "The lantern finds every stone under the water.",
        ),
    ];
    gm_told.push(opens(
        &mut gm,
        2,
        "A shutter of the gatehouse opens a crack.",
    ));
    console.push_str(&owner.sees("Needs your response: Your say in beat 2"));
    owner.leaves();

    // The situation moves in beats: the GM opens them, with the tools of free play.
    assert!(
        gm_tools.iter().any(|tool| tool == "open_beat"),
        "{gm_tools:?}"
    );
    assert!(
        !gm_tools.iter().any(|tool| tool == "pose_choice"),
        "{gm_tools:?}"
    );
    assert!(
        garrow_tools.iter().any(|tool| tool == "say")
            && garrow_tools.iter().any(|tool| tool == "read_dossier"),
        "{garrow_tools:?}"
    );
    assert!(
        gm_context.contains("Needs your response: Open beat 1."),
        "{gm_context}"
    );
    assert!(garrow_said.contains("Said in beat 1."), "{garrow_said}");
    assert!(maren_said.contains("Said in beat 1."), "{maren_said}");
    for said in [
        "Garrow Teague attempts: Wade out through the race",
        "Maren Esk passes.",
        "Ilse Varrow attempts: Hold the lantern over the race",
    ] {
        assert!(gm_woken.contains(said), "{said:?} in:\n{gm_woken}");
    }
    assert!(
        at(&console, "What follows Garrow Teague's attempt:")
            < at(&console, "What follows Ilse Varrow's attempt:"),
        "{console}"
    );
    assert!(console.contains("Beat 2 opens."), "{console}");
    // The GM is given the framing, the common history and its preparation.
    let framing = situation()["framing"].as_str().unwrap().to_owned();
    for given in std::iter::once(framing)
        .chain(common())
        .chain(the_gms_own())
    {
        assert!(gm_context.contains(&given), "{given:?} in:\n{gm_context}");
    }
    // Each PC is given the common history and its own parts of its dossier, and reads more
    // of its own when it asks.
    let pcs = SamplePc::all();
    let contexts = [
        ("ilse", console.clone()),
        ("garrow", garrow_context.clone()),
        ("maren", maren_context.clone()),
    ];
    for (seat, context) in &contexts {
        let pc = pcs.iter().find(|pc| pc.seat == *seat).unwrap();
        for given in common().iter().chain(pc.briefed().iter()) {
            assert!(context.contains(given), "{given:?} for {seat}:\n{context}");
        }
        for kept in pc.on_request().iter().chain(the_gms_own().iter()) {
            assert!(
                !context.contains(kept),
                "{kept:?} reached {seat}:\n{context}"
            );
        }
    }
    let garrow = pcs.iter().find(|pc| pc.seat == "garrow").unwrap();
    for sample in section(&garrow.dossier, "### In his cups") {
        assert!(
            garrow_bank.contains(&sample),
            "{sample:?} in:\n{garrow_bank}"
        );
    }
    let maren = pcs.iter().find(|pc| pc.seat == "maren").unwrap();
    for private in section(&maren.dossier, "## Private history") {
        assert!(
            maren_private.contains(&private),
            "{private:?} in:\n{maren_private}"
        );
    }
    // No seat is told anything of another PC's dossier, of the archive's gm folder or of the
    // expedition's opening.
    let told: [(&str, Vec<&String>); 4] = [
        ("gm", gm_told.iter().collect()),
        ("ilse", vec![&console]),
        ("garrow", vec![&garrow_context, &garrow_bank, &garrow_said]),
        ("maren", vec![&maren_context, &maren_private, &maren_said]),
    ];
    for (holder, texts) in &told {
        let others = pcs.iter().filter(|pc| pc.seat != *holder);
        let unseen: Vec<String> = others
            .flat_map(|pc| lines(&pc.dossier))
            .chain(never_shown())
            .collect();
        // Every line is long enough to be quoted, so that the search can find it.
        for line in &unseen {
            assert!(quotes(line, line), "{line:?} is too short to be found");
        }
        for text in texts {
            for line in &unseen {
                assert!(!quotes(text, line), "{line:?} reached {holder}:\n{text}");
            }
        }
    }
    for line in never_shown() {
        assert!(!quotes(&prepared, &line), "{line:?}:\n{prepared}");
    }
    // The archive is only read.
    assert_eq!(sha256sum(&rehearsal.archive()), digest);
}

/// The scene that starts with the party apart is prepared from the sample's archive, and its
/// first beat is played as its preparation opens it: Ilse and Maren in one place, Garrow in
/// the other, and in each something that only some of the readers may be told.
#[test]
fn the_scene_that_starts_with_the_party_apart_is_prepared_and_its_first_beat_played_in_two_places()
{
    const TOLL_HOUSE: &str = "In the toll house";
    const BELL_TOWER: &str = "In the bell tower";
    let apart = situation_in("apart.json");
    let preparation: Vec<&str> = apart["preparation"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note.as_str().unwrap())
        .collect();
    let rehearsal = Rehearsal::of(&apart);

    let prepared = rehearsal.prepares();
    let mut owner = rehearsal.sits(&["gm", "garrow", "maren"]);
    let files = ["Garrow Teague", "The GM", "Maren Esk"].map(|name| owner.seat_file(name));
    let [mut garrow, mut gm, mut maren] = files.each_ref().map(|file| Agent::launch(file));
    let gm_context = acts(&mut gm, "get_context", json!({}));
    let opened = opening(
        1,
        &[
            goes(&["Ilse", "Maren"], TOLL_HOUSE),
            goes(&["Garrow"], BELL_TOWER),
            told_in(
                TOLL_HOUSE,
                narration("Pell nods at two chairs by the fire."),
            ),
            told_to(
                &["Maren"],
                heard(
                    "across the water",
                    narration("A face, high up, and one raised hand."),
                ),
            ),
            told_in(
                BELL_TOWER,
                narration("A cut rope sways over the broken ladder."),
            ),
        ],
    );
    acts(&mut gm, "open_beat", opened);
    let garrow_context = acts(&mut garrow, "get_context", json!({}));
    let maren_context = acts(&mut maren, "get_context", json!({}));
    let calls = json!({"beat": 1, "words": "Who is up there?",
        "attempt": "Climb as far as the ladder holds."});
    acts(&mut garrow, "say", calls);
    let reads = json!({"beat": 1, "words": "May I see your figures?",
        "attempt": "Turn the toll book to the lamp."});
    acts(&mut maren, "say", reads);
    owner.sees("Needs your response: Your say in beat 1");
    owner.types(
        "A quiet night. /attempt Sit down with my back to the lamp. \
         /hidden Slit the seal and look inside.",
    );
    owner.sees("Said in beat 1.");
    let resolves = [
        (
            "Garrow",
            vec![told_in(
                BELL_TOWER,
                speech("A voice overhead", "Softly, or he hears us."),
            )],
        ),
        (
            "Maren",
            vec![
                told_in(TOLL_HOUSE, narration("The pages turn under the lamp.")),
                told_to(&["Maren"], narration("Four nights stand empty.")),
            ],
        ),
        (
            "Ilse",
            vec![
                told_in(TOLL_HOUSE, narration("A chair creaks as she settles.")),
                told_to(&["Ilse"], narration("Ten marks are promised here.")),
            ],
        ),
    ];
    for (pc, parts) in resolves {
        acts(&mut gm, "narrate_outcome", outcome(1, pc, &parts));
    }
    acts(&mut gm, "open_beat", json!({"beat": 2, "parts": []}));
    owner.sees("Needs your response: Your say in beat 2");
    for agent in [&mut garrow, &mut maren, &mut gm] {
        acts(agent, "get_context", json!({}));
    }
    let console = owner.everything();
    owner.leaves();

    // It is prepared with what one character senses beyond the ordinary, and its GM is given
    // the two places by the names they are played under.
    assert!(
        prepared.contains("is written for 1 of the 3 PCs."),
        "{prepared}"
    );
    for place in [TOLL_HOUSE, BELL_TOWER] {
        assert!(preparation[0].contains(place), "{place:?}: {preparation:?}");
    }
    for note in &preparation {
        assert!(gm_context.contains(note), "{note:?} in:\n{gm_context}");
    }
    // The party is apart from its first beat, as each of its players is shown.
    for (seat, shown, elsewhere) in [
        (
            "garrow",
            &garrow_context,
            "Elsewhere: Ilse Varrow and Maren Esk.",
        ),
        ("maren", &maren_context, "Elsewhere: Garrow Teague."),
        ("ilse", &console, "Elsewhere: Garrow Teague."),
    ] {
        assert!(
            shown.contains(elsewhere),
            "{elsewhere:?} for {seat}:\n{shown}"
        );
    }
    assert!(garrow_context.contains("Where you are: In the bell tower."));
    assert!(maren_context.contains("Where you are: In the toll house."));
    // Each player is told what their own character perceives, and the GM everything.
    let [garrow_sent, gm_sent, maren_sent] = files.each_ref().map(|file| sent_to(file));
    let seats = [
        ("ilse", &console),
        ("garrow", &garrow_sent),
        ("maren", &maren_sent),
        ("gm", &gm_sent),
    ];
    for (words, readers) in [
        ("two chairs by the fire", vec!["ilse", "maren"]),
        ("high up, and one raised hand", vec!["maren"]),
        ("sways over the broken ladder", vec!["garrow"]),
        ("Who is up there", vec!["garrow"]),
        ("Climb as far as the ladder holds", vec!["garrow"]),
        ("May I see your figures", vec!["ilse", "maren"]),
        ("Turn the toll book to the lamp", vec!["ilse", "maren"]),
        ("Sit down with my back to the lamp", vec!["ilse", "maren"]),
        ("Slit the seal and look inside", vec!["ilse"]),
        ("Softly, or he hears us", vec!["garrow"]),
        ("pages turn under the lamp", vec!["ilse", "maren"]),
        ("Four nights stand empty", vec!["maren"]),
        ("chair creaks as she settles", vec!["ilse", "maren"]),
        ("Ten marks are promised here", vec!["ilse"]),
    ] {
        for (seat, told) in seats {
            assert_eq!(
                told.contains(words),
                seat == "gm" || readers.contains(&seat),
                "{words:?} for {seat}:\n{told}"
            );
        }
    }
    // What the scene writes for one seat reaches no other: the GM's notes and fact and what a
    // character senses, and Ilse's reason to keep something from the companion beside her.
    let mut written: Vec<(&str, &str)> = preparation.iter().map(|note| ("gm", *note)).collect();
    for secret in apart["secrets"].as_array().unwrap() {
        let holder = secret["holder"].as_str().unwrap();
        written.push((holder, secret["fact"].as_str().unwrap()));
    }
    assert!(written.iter().any(|(holder, _)| *holder == "ilse"));
    let senses = sensed(&apart);
    assert_eq!(senses.len(), 1, "One character senses more than the others");
    written.push(("gm", senses[0].1.as_str()));
    for (holder, text) in written {
        // The GM may tell what a player's character knows from the start in its own notes.
        for (seat, told) in seats {
            if seat == "gm" && holder != "gm" {
                continue;
            }
            assert_eq!(
                quotes(told, text),
                seat == holder,
                "{text:?} for {seat}:\n{told}"
            );
        }
    }
    // Nothing the scene writes makes a seat fail the inspection that would stop a live run.
    for file in &files {
        let (passed, report) = inspect(file);
        assert!(passed, "{report}");
    }
}

#[test]
fn a_situation_gives_decisions_or_the_gms_preparation_for_free_play_and_never_both() {
    let decisions = json!([{
        "id": "gates",
        "seat": "ilse",
        "question": "The gates groan. What does Ilse do?",
        "options": [{"action": "Wade in.", "consequence": "The race is cold.", "next": null}],
    }]);
    let cases = [
        (
            Rehearsal::with(|situation| {
                situation["first"] = json!("gates");
                situation["steps"] = decisions.clone();
            }),
            "The situation gives both decisions and the GM's preparation for free play. Give \
             one: decisions, with first and steps, or the GM's preparation, with preparation.",
        ),
        (
            Rehearsal::with(|situation| {
                situation.as_object_mut().unwrap().remove("preparation");
            }),
            "The situation gives neither decisions nor the GM's preparation for free play. Give \
             one: decisions, with first and steps, or the GM's preparation, with preparation.",
        ),
        (
            Rehearsal::with(|situation| situation["preparation"] = json!([])),
            "The GM's preparation for free play needs at least one note, each with text.",
        ),
        (
            Rehearsal::with(|situation| situation["preparation"][1] = json!("  ")),
            "The GM's preparation for free play needs at least one note, each with text.",
        ),
    ];

    for (rehearsal, expected) in cases {
        let (prepared, said) = rehearsal.prepare();

        assert!(!prepared, "{said}");
        assert!(said.contains(expected), "{said}");
        assert!(!said.contains("Kessel"), "{said}");
        assert!(!said.contains("gates groan"), "{said}");
        assert!(!said.contains("Sabe Rook"), "{said}");
    }
}

/// What the sample's situation says that its characters sense beyond the ordinary or short
/// of it, each by seat. The sample must have one.
fn sensed(situation: &Value) -> Vec<(String, String)> {
    let found: Vec<(String, String)> = situation["pcs"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|pc| {
            Some((
                pc["seat"].as_str()?.to_owned(),
                pc["senses"].as_str()?.into(),
            ))
        })
        .collect();
    assert!(!found.is_empty(), "No senses in {situation}");
    found
}

/// `situation` with `text` as what the character seated at `seat` senses.
fn senses(situation: &mut Value, seat: &str, text: &str) {
    let pcs = situation["pcs"].as_array_mut().unwrap();
    let pc = pcs.iter_mut().find(|pc| pc["seat"] == seat).unwrap();
    pc["senses"] = json!(text);
}

/// `situation` with nothing written of what anybody senses.
fn senses_nothing(situation: &mut Value) {
    for pc in situation["pcs"].as_array_mut().unwrap() {
        pc.as_object_mut().unwrap().remove("senses");
    }
}

/// Everything the sessions at `seat` were sent, as the record beside its folder keeps it.
fn sent_to(seat: &Path) -> String {
    let launch: Value = serde_json::from_str(&std::fs::read_to_string(seat).unwrap()).unwrap();
    let record = PathBuf::from(launch["folder"].as_str().unwrap()).with_extension("jsonl");
    std::fs::read_to_string(&record).unwrap()
}

#[test]
fn what_each_character_senses_is_told_to_the_gm_s_seat_and_to_no_other() {
    let hears = "Garrow hears badly on his left side since the stampede at Orrin's ford.";
    let rehearsal = Rehearsal::with(|situation| senses(situation, "garrow", hears));
    let sample = sensed(&situation());
    assert_eq!(sample.len(), 1, "One of the sample's characters has one");
    assert_eq!(sample[0].0, "maren");
    let sees = sample[0].1.as_str();
    rehearsal.prepares();
    let mut owner = rehearsal.sits(&["gm", "garrow", "maren"]);
    let files = ["Garrow Teague", "The GM", "Maren Esk"].map(|name| owner.seat_file(name));
    let [mut garrow, mut gm, mut maren] = files.each_ref().map(|file| Agent::launch(file));

    let before = acts(&mut gm, "get_context", json!({}));
    opens(&mut gm, 1, "The barge groans against the gates.");
    for (number, pc) in (1..).zip([&mut garrow, &mut maren]) {
        acts(pc, "get_context", json!({}));
        for section in ["", "Character sheet", "Private history"] {
            acts(pc, "read_dossier", json!({"section": section}));
        }
        let asks = json!({"beat": 1, "words": "What can I sense from here?"});
        acts(pc, "ask_gm", asks);
        let answer = json!({"question": number, "kind": "can_tell", "words": "Little."});
        acts(&mut gm, "answer_question", answer);
        acts(pc, "say", json!({"beat": 1, "pass": true}));
    }
    let later = acts(&mut gm, "get_context", json!({}));
    owner.sees("Needs your response: Your say in beat 1");
    let console = owner.everything();
    owner.leaves();

    // The GM's seat is told each text whole, by its character's name, as the scene waits and
    // during a beat, and that nothing is written about the one who has none.
    for context in [&before, &later] {
        for told in [
            format!("What Garrow Teague senses beyond the ordinary, or short of it: {hears}"),
            format!("What Maren Esk senses beyond the ordinary, or short of it: {sees}"),
            "Nothing beyond the ordinary is written about what Ilse Varrow senses.".to_owned(),
        ] {
            assert!(context.contains(&told), "{told:?} in:\n{context}");
        }
    }
    // No other seat is, its own character's text included: neither at the owner's console nor
    // in anything a session was sent.
    let [garrow_sent, gm_sent, maren_sent] = files.each_ref().map(|file| sent_to(file));
    for text in [hears, sees] {
        assert!(quotes(&gm_sent, text), "The search finds {text:?}");
        for (seat, told) in [
            ("ilse", &console),
            ("garrow", &garrow_sent),
            ("maren", &maren_sent),
        ] {
            assert!(!quotes(told, text), "{text:?} reached {seat}:\n{told}");
        }
    }
    for (seat, told) in [
        ("ilse", &console),
        ("garrow", &garrow_sent),
        ("maren", &maren_sent),
    ] {
        assert!(
            !told.contains("beyond the ordinary"),
            "{seat} is told that such a text can be written:\n{told}"
        );
    }
}

#[test]
fn a_situation_that_writes_nothing_of_what_a_character_senses_loads_and_the_gm_is_told_so() {
    let rehearsal = Rehearsal::with(senses_nothing);
    rehearsal.prepares();
    let mut owner = rehearsal.sits(&["gm"]);
    let gm_file = owner.seat_file("The GM");

    let context = acts(&mut Agent::launch(&gm_file), "get_context", json!({}));
    owner.leaves();

    let told = "Nothing beyond the ordinary is written about what any PC senses.";
    assert!(context.contains(told), "{context}");
    assert!(!context.contains("or short of it: "), "{context}");
}

#[test]
fn preparing_a_situation_says_for_how_many_characters_senses_are_written_and_quotes_none() {
    let ilses = "Ilse sees by starlight as others see by lantern, at any distance.";
    let garrows = "Garrow hears badly on his left side since the stampede at Orrin's ford.";
    let sample = sensed(&situation())[0].1.clone();
    let none = Rehearsal::with(senses_nothing);
    let one = Rehearsal::new();
    let all = Rehearsal::with(|situation| {
        senses(situation, "ilse", ilses);
        senses(situation, "garrow", garrows);
    });

    for (rehearsal, count) in [
        (none, "none of the 3 PCs"),
        (one, "1 of the 3 PCs"),
        (all, "3 of the 3 PCs"),
    ] {
        let said = rehearsal.prepares();

        let told = format!(
            "What a PC senses beyond the ordinary, or short of it, is written for {count}."
        );
        assert!(said.contains(&told), "{told:?} in:\n{said}");
        for text in [ilses, garrows, sample.as_str()] {
            assert!(!quotes(&said, text), "{text:?} was shown:\n{said}");
        }
    }
}

#[test]
fn senses_with_no_text_or_in_a_situation_of_decisions_are_refused_and_never_quoted() {
    let blank = Rehearsal::with(|situation| senses(situation, "garrow", " \n"));
    let decisions = Rehearsal::with(|situation| {
        situation.as_object_mut().unwrap().remove("preparation");
        situation["first"] = json!("gates");
        situation["steps"] = json!([{
            "id": "gates",
            "seat": "ilse",
            "question": "The gates groan. What does Ilse do?",
            "options": [{"action": "Wade in.", "consequence": "The race is cold.", "next": null}],
        }]);
    });

    for (rehearsal, expected) in [
        (
            blank,
            "PC 2 of the situation has senses with no text. Leave senses out where nothing \
             beyond the ordinary is written.",
        ),
        (
            decisions,
            "PC 3 of the situation has senses, which only a situation for free play gives.",
        ),
    ] {
        let (prepared, said) = rehearsal.prepare();

        assert!(!prepared, "{said}");
        assert!(said.contains(expected), "{said}");
        let sample = &sensed(&situation())[0].1;
        assert!(!quotes(&said, sample), "{said}");
        assert!(!said.contains("Maren"), "{said}");
    }
}

/// A rehearsal whose situation writes what two characters sense in the words of their own
/// dossiers, Ilse's a whole passage and Maren's one sentence of one, and Garrow's in words
/// that hold one the inspection takes for a controller's: the rehearsal, prepared, Maren's
/// sentence, and the rest of the passage it stands in.
fn senses_in_the_dossiers_words() -> (Rehearsal, String, String) {
    let sheet = |seat: &str| {
        let pcs = SamplePc::all();
        let pc = pcs.iter().find(|pc| pc.seat == seat).unwrap();
        section(&pc.dossier, "## Character sheet")[0].clone()
    };
    let marens = sheet("maren");
    let (sentence, rest) = marens.split_once(". ").expect("Two sentences");
    let (sentence, rest) = (format!("{sentence}."), rest.to_owned());
    let rehearsal = Rehearsal::with(|situation| {
        senses(situation, "ilse", &sheet("ilse"));
        senses(situation, "maren", &sentence);
        senses(situation, "garrow", "Human, and no sharper than one.");
        // The sample's own speak of the lock's owner, another such word.
        situation["preparation"] = json!(["The barge is wedged fast."]);
        situation["secrets"] = json!([]);
    });
    rehearsal.prepares();
    (rehearsal, sentence, rest)
}

const NO_PASSAGE: &str = "  No passage of another PC's dossier or of the archive's gm folder was \
                          found word for word in what it was told, unless one who knew it told \
                          it.\n";

#[test]
fn the_gm_s_seat_passes_its_inspection_with_senses_in_a_dossier_s_words_and_no_more_of_it() {
    let (rehearsal, sentence, rest) = senses_in_the_dossiers_words();
    let mut owner = rehearsal.sits(&["gm", "garrow"]);
    let files = ["Garrow Teague", "The GM"].map(|name| owner.seat_file(name));
    let [garrow_file, gm_file] = &files;
    owner.sees("Nothing needs your response now.");
    let gm_told = acts(&mut Agent::launch(gm_file), "get_context", json!({}));
    acts(&mut Agent::launch(garrow_file), "get_context", json!({}));
    owner.leaves();

    let (gm_passes, gm_report) = inspect(gm_file);
    let (garrow_passes, garrow_report) = inspect(garrow_file);
    // The rest of the same passage, which the situation does not give the GM; a line about a
    // controller; and Maren's sentence in a seat it was not given to.
    told_in_record(gm_file, &rest);
    told_in_record(gm_file, "Garrow is a human's to play tonight.");
    told_in_record(garrow_file, &sentence);
    let (gm_after, gm_found) = inspect(gm_file);
    let (garrow_after, garrow_found) = inspect(garrow_file);

    assert!(gm_told.contains(&sentence), "{gm_told}");
    assert!(gm_passes, "{gm_report}");
    assert!(gm_report.contains(NO_PASSAGE), "{gm_report}");
    // The situation gave it the senses: nobody at the table told it a dossier's passage.
    assert!(!gm_report.contains("dossier, passage "), "{gm_report}");
    assert!(
        gm_report.contains("Nothing it was told names a client, a provider or who controls"),
        "{gm_report}"
    );
    assert!(garrow_passes, "{garrow_report}");
    assert!(!gm_after, "{gm_found}");
    let found: Vec<&str> = gm_found
        .lines()
        .filter(|line| line.contains("  ! PC"))
        .collect();
    assert_eq!(found.len(), 1, "{gm_found}");
    assert!(found[0].contains("PC 3's dossier, passage "), "{gm_found}");
    assert!(found[0].contains(", sentence 2, was found"), "{gm_found}");
    assert!(
        gm_found.contains("may name who controls a seat"),
        "{gm_found}"
    );
    assert!(!garrow_after, "{garrow_found}");
    assert!(
        garrow_found.contains("though nobody who knew it told it to this seat"),
        "{garrow_found}"
    );
}

#[test]
fn a_character_the_gm_tells_what_another_senses_was_told_it_by_one_who_knew_it() {
    let (rehearsal, sentence, _) = senses_in_the_dossiers_words();
    let mut owner = rehearsal.sits(&["gm", "garrow"]);
    let files = ["Garrow Teague", "The GM"].map(|name| owner.seat_file(name));
    let [garrow_file, gm_file] = &files;
    let mut gm = Agent::launch(gm_file);
    acts(&mut gm, "get_context", json!({}));

    opens(&mut gm, 1, &sentence);
    let garrow_told = acts(&mut Agent::launch(garrow_file), "get_context", json!({}));
    owner.leaves();
    let (passes, report) = inspect(garrow_file);

    assert!(garrow_told.contains(&sentence), "{garrow_told}");
    assert!(passes, "{report}");
    assert!(
        report
            .contains("was found word for word in what it was told, after one who knew it told it"),
        "{report}"
    );
}

/// Garrow's launch file at the prepared `rehearsal`, written as the table would name it
/// though the table has not run, and a record of one session told a passage of Maren's
/// dossier, which an inspection of the rehearsal finds: the launch file and the passage.
fn garrow_told_marens_dossier(rehearsal: &Rehearsal) -> (PathBuf, String) {
    let store = PathBuf::from(rehearsal.store());
    let seats = store.with_extension("seats");
    std::fs::create_dir_all(&seats).unwrap();
    let folder = seats.join("garrow-1");
    let seat = seats.join("garrow-1.seat");
    std::fs::write(
        &seat,
        json!({
            "socket": store.with_extension("sock"),
            "credential": "a credential",
            "role": "pc",
            "seat": "Garrow Teague",
            "folder": folder,
        })
        .to_string(),
    )
    .unwrap();
    let pcs = SamplePc::all();
    let maren = pcs.iter().find(|pc| pc.seat == "maren").unwrap();
    let passage = section(&maren.dossier, "## Private history")[0].clone();
    std::fs::write(
        campaign_table::boundary::record_path(&folder),
        format!(
            "{}\n{}\n",
            json!({"session": 1}),
            json!({"sent": {"jsonrpc": "2.0", "id": 1, "result": {"content":
                [{"type": "text", "text": passage}]}}})
        ),
    )
    .unwrap();
    (seat, passage)
}

#[test]
fn a_rehearsal_is_not_prepared_at_a_store_that_cannot_be_read() {
    let rehearsal = Rehearsal::new();
    let store = PathBuf::from(rehearsal.store());
    std::fs::create_dir_all(store.parent().unwrap()).unwrap();
    std::fs::write(&store, "not a store").unwrap();

    let (prepared, said) = rehearsal.prepare();

    assert!(!prepared, "{said}");
    assert!(
        said.contains(&format!(
            "The rehearsal is not prepared: the store {} cannot be read",
            store.display()
        )),
        "{said}"
    );
    assert!(!said.contains("is prepared"), "{said}");
    assert!(!said.contains("Garrow"), "{said}");
    assert!(
        !rehearsal
            .path("share/campaign-unfolded/free-play-rehearsal.prepared.json")
            .exists()
    );
}

/// The table makes its store empty before it writes anything to it, so a first run that
/// ends there leaves an empty store, which the table starts afresh on its next run.
#[test]
fn a_rehearsal_is_prepared_at_an_empty_store_the_table_left_unstarted() {
    let rehearsal = Rehearsal::new();
    let store = PathBuf::from(rehearsal.store());
    std::fs::create_dir_all(store.parent().unwrap()).unwrap();
    std::fs::write(&store, "").unwrap();

    let said = rehearsal.prepares();

    assert!(
        said.contains("The rehearsal is prepared for free play"),
        "{said}"
    );
}

#[test]
fn a_seat_of_a_rehearsal_the_table_has_not_yet_run_fails_its_inspection_naming_the_store_alone() {
    let rehearsal = Rehearsal::new();
    rehearsal.prepares();
    let store = PathBuf::from(rehearsal.store());
    let (seat, passage) = garrow_told_marens_dossier(&rehearsal);

    let (passed, report) = inspect(&seat);

    assert!(!passed, "{report}");
    assert!(
        report.contains(&format!(
            "The table has not yet run the rehearsal prepared for its store, {}, so its \
             seats cannot be inspected.",
            store.display()
        )),
        "{report}"
    );
    assert!(
        report.contains(
            "campaign-seat: the table has not yet run this rehearsal, so its seats cannot be \
             inspected"
        ),
        "{report}"
    );
    assert!(!report.contains(passage.as_str()), "{report}");
    assert!(!report.contains("Garrow"), "{report}");
}

#[test]
fn a_seat_of_a_prepared_rehearsal_whose_store_cannot_be_read_fails_its_inspection_saying_so() {
    let rehearsal = Rehearsal::new();
    rehearsal.prepares();
    let store = PathBuf::from(rehearsal.store());
    let (seat, passage) = garrow_told_marens_dossier(&rehearsal);
    std::fs::write(&store, "not a store").unwrap();

    let (passed, report) = inspect(&seat);

    assert!(!passed, "{report}");
    assert!(
        report.contains(&format!(
            "The rehearsal's store, {}, holds no scene that can be read, so its seats cannot \
             be inspected.",
            store.display()
        )),
        "{report}"
    );
    assert!(
        report.contains(
            "campaign-seat: the rehearsal's store holds no scene that can be read, so its \
             seats cannot be inspected"
        ),
        "{report}"
    );
    assert!(!report.contains("not yet run"), "{report}");
    assert!(!report.contains(passage.as_str()), "{report}");
    assert!(!report.contains("Garrow"), "{report}");
}

#[test]
fn a_seat_of_the_rehearsal_in_free_play_is_inspected_for_another_pcs_dossier_and_the_gm_folder() {
    let rehearsal = Rehearsal::new();
    rehearsal.prepares();
    let mut owner = rehearsal.sits(&["gm", "garrow"]);
    let garrow_file = owner.seat_file("Garrow Teague");
    let gm_file = owner.seat_file("The GM");
    owner.sees("Nothing needs your response now.");
    for file in [&gm_file, &garrow_file] {
        let mut agent = Agent::launch(file);
        acts(&mut agent, "get_context", json!({}));
    }
    owner.leaves();
    let (gm_clean, gm_report) = inspect(&gm_file);
    let (garrow_clean, garrow_report) = inspect(&garrow_file);
    let pcs = SamplePc::all();
    let maren = pcs.iter().find(|pc| pc.seat == "maren").unwrap();
    told_in_record(
        &garrow_file,
        &section(&maren.dossier, "## Private history")[0],
    );
    told_in_record(&gm_file, &lines(&document("gm/the-road-north.md"))[0]);
    let (garrow_after, garrow_found) = inspect(&garrow_file);
    let (gm_after, gm_found) = inspect(&gm_file);

    let clean = "  No passage of another PC's dossier or of the archive's gm folder was found word \
                 for word in what it was told, unless one who knew it told it.\n";
    let found = "  ! A passage of another PC's dossier or of the archive's gm folder was found \
                 word for word in what it was told.\n";
    assert!(gm_clean, "{gm_report}");
    assert!(gm_report.contains(clean), "{gm_report}");
    assert!(garrow_clean, "{garrow_report}");
    assert!(garrow_report.contains(clean), "{garrow_report}");
    assert!(!garrow_after, "{garrow_found}");
    assert!(garrow_found.contains(found), "{garrow_found}");
    assert!(
        garrow_found.contains("PC 3's dossier, passage "),
        "{garrow_found}"
    );
    assert!(!gm_after, "{gm_found}");
    assert!(gm_found.contains(found), "{gm_found}");
    assert!(
        gm_found.contains("The archive's gm folder, document 1 by name, passage "),
        "{gm_found}"
    );
}

#[test]
fn a_seat_of_the_rehearsal_is_inspected_for_what_the_table_told_others_naming_none_of_it() {
    let rehearsal = Rehearsal::new();
    rehearsal.prepares();
    let mut owner = rehearsal.sits(&["gm", "garrow"]);
    let garrow_file = owner.seat_file("Garrow Teague");
    let gm_file = owner.seat_file("The GM");
    owner.sees("Nothing needs your response now.");
    let mut gm = Agent::launch(&gm_file);
    let ashore = "A lantern goes out on the bank, and somebody there drops into the reeds.";
    // The situation gives both to the GM alone, who may still tell a player of them.
    let framing = situation()["framing"].as_str().unwrap().to_owned();
    let sensed = sensed(&situation());
    let sees = &sensed[0].1;
    let parts = [
        goes(&["Garrow"], "On the barge"),
        goes(&["Ilse", "Maren"], "On the bank"),
        told_in("On the barge", narration("The deck tilts under you.")),
        told_in("On the bank", narration(ashore)),
        told_in("On the bank", narration(&framing)),
        told_in("On the bank", narration(sees)),
    ];
    acts(&mut gm, "open_beat", opening(1, &parts));
    let mut garrow = Agent::launch(&garrow_file);
    let seen = acts(&mut garrow, "get_context", json!({}));
    let gm_seen = acts(&mut gm, "get_context", json!({}));
    drop((gm, garrow));
    owner.leaves();

    let (gm_clean, gm_report) = inspect(&gm_file);
    let (clean, report) = inspect(&garrow_file);
    let launch: Value =
        serde_json::from_str(&std::fs::read_to_string(&garrow_file).unwrap()).unwrap();
    let record =
        campaign_table::boundary::record_path(Path::new(launch["folder"].as_str().unwrap()));
    let as_it_was = std::fs::read_to_string(&record).unwrap();
    let planted = [ashore, &framing, sees].map(|passage| {
        std::fs::write(&record, &as_it_was).unwrap();
        told_in_record(&garrow_file, passage);
        inspect(&garrow_file)
    });

    assert!(seen.contains("The deck tilts under you."), "{seen}");
    assert!(gm_clean, "{gm_report}");
    assert!(clean, "{report}");
    assert!(
        report.contains(
            "  No passage that the table told others and not this seat was found word for word \
             in what it was told.\n"
        ),
        "{report}"
    );
    for given in [&framing, sees] {
        assert!(holds(&gm_seen, given), "{given:?} in:\n{gm_seen}");
    }
    for (after, found) in &planted {
        assert!(!after, "{found}");
        assert!(
            found
                .contains("of the table's history was found word for word in what it was told, at"),
            "{found}"
        );
        for passage in [ashore, &framing, sees] {
            assert!(!quotes(found, passage), "{passage:?} in:\n{found}");
        }
        for name in ["Garrow", "Ilse", "Maren", "On the bank"] {
            assert!(!found.contains(name), "{name} in:\n{found}");
        }
    }
}
