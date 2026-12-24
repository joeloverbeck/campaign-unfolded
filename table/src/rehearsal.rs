//! A private rehearsal with the owner's party: a situation the owner writes privately,
//! played at the same table as the original scene, with each PC's seat given what the
//! owner's party archive says about that PC.
//!
//! **Local and replaceable.** This reads one owner-designated archive in the layout
//! `party-readback` inventories (`players`, `shared` and `gm` folders of Markdown under a
//! common root) and one situation file. It is the rehearsal's own path, not a general
//! dossier importer or retrieval system. A dossier's sections are its level-two headings;
//! a speech sample is a level-three heading under its `Speech bank`.
//!
//! **Two forms.** A situation moves by decisions prepared for it, as G1's rehearsal did, or
//! in beats of free play: then it gives the GM's preparation in place of decisions, and
//! has none. Everything else below is the same in both.
//!
//! **What each seat is given.** A PC's seat: the common history the situation names, and
//! from the PC's own dossier the sections the situation names as its quick guide, sheet,
//! relationships and voice direction, and the speech samples it names. The seat may read
//! the whole of its own dossier. The GM's seat: the common history and the situation's
//! own preparation, in free play with what the situation says that each PC senses beyond
//! the ordinary or short of it, which no other seat is given. No seat is given any shared
//! document the situation does not name,
//! such as the expedition's opening. The archive is read whole, to identify it by its
//! digest, but the documents of its `gm` folder are left unpacked.
//!
//! **Its own history.** The rehearsal keeps its own store, by default
//! `rehearsal.sqlite` beside the original scene's. The preparation records the digests of
//! the situation file and the archive, and the rehearsal plays only while both still
//! match. Its scene is recorded as `rehearsal/<id>/<situation>-<archive>`, with the start
//! of each digest, which no other table and no other preparation opens: a store keeps the
//! history of one preparation alone. The archive is only read.
//!
//! **What the owner sees.** Preparation and refusals show counts, positions, paths and
//! the archive's digest, never a title, heading or passage of the archive or situation:
//! their output may be shared when something goes wrong.

use crate::render::count;
use crate::scene::{
    Dossier, GM, Moves, Outcome, Part, Pc, Scene, Secret, Senses, Step, same_title,
};
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The most of an archive the table reads, as `party-readback` inspects it.
const LIMIT: u64 = 32 * 1024 * 1024;

/// The dossier section whose level-three headings are the PC's speech samples.
const SPEECH_BANK: &str = "Speech bank";

const MISSING: &str = "The party archive the situation names cannot be read, so the rehearsal \
                       cannot start. The original scene still plays without it: \
                       campaign-table --seat SEAT.";
const LAYOUT: &str = "The party archive's layout is not one the table reads: Markdown documents \
                      in players, shared and gm folders under one root.";
const TOO_LARGE: &str = "The party archive exceeds the 32 MiB the table reads.";

/// What the owner is told of a situation that gives both forms, or neither.
const ONE_FORM: &str = "Give one: decisions, with first and steps, or the GM's preparation, with \
                        preparation.";

/// A rehearsal ready to play: its scene, and the digest of the archive it was read from.
pub struct Rehearsal {
    pub scene: &'static Scene,
    /// The SHA-256 of the party archive, in hex.
    pub digest: String,
}

/// The situation file the owner writes privately.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Situation {
    id: String,
    title: String,
    archive: PathBuf,
    framing: String,
    /// Documents of the archive's `shared` folder, by file name: the common history.
    common: Vec<String>,
    pcs: Vec<SituationPc>,
    /// In a situation of decisions, the decision that opens first.
    first: Option<String>,
    /// In a situation of decisions, its decisions: the GM's preparation.
    steps: Option<Vec<SituationStep>>,
    /// In a situation of free play, the GM's preparation, in notes. It has no decisions.
    preparation: Option<Vec<String>>,
    #[serde(default)]
    secrets: Vec<SituationSecret>,
}

/// How a situation moves.
enum Form<'a> {
    /// By its decisions.
    Decisions {
        first: &'a str,
        steps: &'a [SituationStep],
    },
    /// In beats of free play, from the GM's preparation.
    FreePlay { preparation: &'a [String] },
}

impl Situation {
    /// How the situation moves, as it says: one form, never both or neither.
    fn form(&self) -> Result<Form<'_>, String> {
        let decisions = self.first.is_some() || self.steps.is_some();
        match &self.preparation {
            Some(_) if decisions => Err(format!(
                "The situation gives both decisions and the GM's preparation for free play. \
                 {ONE_FORM}"
            )),
            Some(preparation) => Ok(Form::FreePlay { preparation }),
            None if decisions => Ok(Form::Decisions {
                first: self.first.as_deref().unwrap_or_default(),
                steps: self.steps.as_deref().unwrap_or_default(),
            }),
            None => Err(format!(
                "The situation gives neither decisions nor the GM's preparation for free play. \
                 {ONE_FORM}"
            )),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SituationPc {
    seat: String,
    name: String,
    /// The PC's dossier in the archive's `players` folder, by file name.
    dossier: String,
    /// The titles of the dossier's sections that hold each part of the briefing.
    quick_guide: String,
    sheet: String,
    relationships: String,
    voice: String,
    /// The titles of the speech samples the situation calls for.
    samples: Vec<String>,
    /// In a situation of free play, what the PC senses beyond the ordinary or short of it,
    /// for the GM's seat alone, if anything is written.
    senses: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SituationStep {
    id: String,
    seat: String,
    question: String,
    options: Vec<SituationOption>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SituationOption {
    action: String,
    consequence: String,
    next: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SituationSecret {
    holder: String,
    fact: String,
}

/// The documents unpacked from the archive, by file name: every PC dossier and every
/// shared document. The `gm` folder's documents are left unpacked for play, and only the
/// owner's inspection of a seat unpacks them.
struct Archive {
    players: BTreeMap<String, String>,
    shared: BTreeMap<String, String>,
    gm: BTreeMap<String, String>,
}

/// What a reading of the archive unpacks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unpack {
    /// The players' and shared documents: all a rehearsal plays from.
    ForPlay,
    /// Those and the `gm` folder's, for the owner's inspection of a seat alone.
    ForInspection,
}

/// What a rehearsal is read from: the situation file and the party archive it names,
/// each with its SHA-256 in hex.
#[derive(Serialize, Deserialize)]
struct Sources {
    situation: PathBuf,
    situation_sha256: String,
    archive: PathBuf,
    archive_sha256: String,
}

impl Sources {
    /// Which of the files read is not the one `prepared` records, by its digest, in
    /// words; `None` when both are.
    fn changed_since(&self, prepared: &Self) -> Option<&'static str> {
        if self.archive_sha256 != prepared.archive_sha256 {
            Some("The party archive is not the copy this rehearsal was prepared from.")
        } else if self.situation_sha256 != prepared.situation_sha256 {
            Some("The situation file is not the one this rehearsal was prepared from.")
        } else {
            None
        }
    }
}

/// The private record of a preparation, beside the rehearsal's store.
#[derive(Serialize, Deserialize)]
struct Prepared {
    #[serde(flatten)]
    sources: Sources,
    /// When, in seconds since the Unix epoch.
    prepared: u64,
}

impl Prepared {
    fn path(store: &Path) -> PathBuf {
        store.with_extension("prepared.json")
    }

    /// The record of the preparation for the table kept at `store`, if there is one.
    fn read(store: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(Self::path(store)).ok()?;
        serde_json::from_str(&text).ok()
    }
}

/// Whether a record of a preparation lies beside the store at `store`, whether or not it
/// can be read.
pub fn prepared(store: &Path) -> bool {
    Prepared::path(store).exists()
}

/// Prepare the rehearsal `situation` describes for the table kept at `store`: read and
/// check the situation and its archive, and record both digests privately. A store that
/// holds the history of another preparation is refused, so that each rehearsal's history
/// is its own. What to tell the owner.
pub fn prepare(situation: &Path, store: &Path, clock: &crate::Clock) -> Result<String, String> {
    outside_checkout(store, "The rehearsal's store")?;
    let (read, sources) = read(situation)?;
    let held = crate::store::recorded_scene(store).map_err(|error| {
        format!(
            "The rehearsal is not prepared: {error}. Prepare it at a fresh store with \
             --store PATH, and rehearse with the same --store."
        )
    })?;
    if held.is_some_and(|held| held != read.id) {
        return Err(format!(
            "The rehearsal's store, {}, holds the history of another preparation: of another \
             situation or archive, or of another scene. A rehearsal keeps a history of its own: \
             prepare it at a fresh store with --store PATH, and rehearse with the same --store.",
            store.display()
        ));
    }
    let digest = sources.archive_sha256.clone();
    let record = Prepared::path(store);
    let prepared = Prepared {
        sources,
        prepared: clock.unix_seconds(),
    };
    let text = serde_json::to_string(&prepared).expect("A preparation is JSON");
    crate::private::write(&record, &format!("{text}\n"))?;
    let samples: usize = read
        .dossiers
        .iter()
        .map(|dossier| dossier.samples.len())
        .sum();
    let (form, moves) = if read.free() {
        (
            " for free play",
            format!(
                "{} of the GM's preparation",
                count(read.preparation().len(), "note")
            ),
        )
    } else {
        ("", count(read.steps().len(), "decision"))
    };
    let senses = if read.free() {
        let written = match read.senses().len() {
            0 => "none".to_owned(),
            written => written.to_string(),
        };
        format!(
            "What a PC senses beyond the ordinary, or short of it, is written for {written} of \
             the {}.\n",
            count(read.pcs.len(), "PC")
        )
    } else {
        String::new()
    };
    Ok(format!(
        "The rehearsal is prepared{form}: {} PCs, {}, {} and {moves}. The archive's gm \
         folder was left unpacked.\n\
         {senses}\
         The party archive's SHA-256 is {digest}.\n\
         It is recorded, for you alone, in {}.\n",
        read.pcs.len(),
        count(read.common.len(), "common-history document"),
        count(samples, "speech sample"),
        record.display()
    ))
}

/// Load the rehearsal `situation` describes for the table kept at `store`, from the
/// archive it was prepared from.
pub fn load(situation: &Path, store: &Path) -> Result<Rehearsal, String> {
    outside_checkout(store, "The rehearsal's store")?;
    let (read, sources) = read(situation)?;
    let again = format!(
        "campaign-table --prepare-rehearsal {} --store {}",
        crate::admission::shell_word(situation.display()),
        crate::admission::shell_word(store.display())
    );
    let prepared = Prepared::read(store).ok_or_else(|| {
        format!("This rehearsal has not been prepared. Prepare it first: {again}")
    })?;
    if let Some(changed) = sources.changed_since(&prepared.sources) {
        return Err(format!("{changed} Prepare it again: {again}"));
    }
    Ok(Rehearsal {
        scene: Box::leak(Box::new(read)),
        digest: sources.archive_sha256,
    })
}

/// The SHA-256 of `bytes`, in hex.
fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The scene the situation file at `path` describes, read with its archive, and what it
/// was read from.
fn read(path: &Path) -> Result<(Scene, Sources), String> {
    let (situation, archive, sources) = read_sources(path, Unpack::ForPlay)?;
    let scene = scene(&situation, &archive, &sources)?;
    Ok((scene, sources))
}

/// The situation file at `path`, checked, and its archive, as `unpack` asks.
fn read_sources(path: &Path, unpack: Unpack) -> Result<(Situation, Archive, Sources), String> {
    outside_checkout(path, "The situation file")?;
    let text = std::fs::read_to_string(path)
        .map_err(|_| "The situation file cannot be read.".to_owned())?;
    let situation: Situation = serde_json::from_str(&text).map_err(|error| {
        format!(
            "The situation file is not in the form the table reads, at line {}, column {}.",
            error.line(),
            error.column()
        )
    })?;
    check(&situation)?;
    // A relative path names the archive from the situation's own folder.
    let archive_path = path.parent().map_or_else(
        || situation.archive.clone(),
        |folder| folder.join(&situation.archive),
    );
    outside_checkout(&archive_path, "The party archive")?;
    let (archive, archive_sha256) = read_archive(&archive_path, unpack)?;
    let sources = Sources {
        situation: path.to_owned(),
        situation_sha256: sha256(text.as_bytes()),
        archive: archive_path,
        archive_sha256,
    };
    Ok((situation, archive, sources))
}

/// What the owner's inspection of a rehearsal seat compares its record with: the
/// rehearsal as it was prepared, and every passage of the PCs' dossiers and of the
/// archive's `gm` folder.
pub struct Inspected {
    pub scene: &'static Scene,
    pub passages: Vec<Passage>,
}

/// One block of a dossier or a `gm` document: a heading, a paragraph, a quotation, a list
/// or a code block, as its source words it; or one sentence or list item of such a block.
pub struct Passage {
    /// Where it lies, in words that quote none of it.
    pub position: String,
    /// The seat of the PC whose dossier holds it; `None` for the `gm` folder's.
    pub holder: Option<&'static str>,
    pub text: String,
    /// A block's sentences and list items, when it has more than one, each a passage of
    /// its own.
    pub sentences: Vec<Passage>,
}

/// For the owner's inspection of a seat at the rehearsal whose store, `store`, holds the
/// scene `held`: the rehearsal as it was prepared, with its passages. This alone unpacks
/// the archive's `gm` folder.
pub fn inspected(store: &Path, held: &str) -> Result<Inspected, String> {
    let prepared = Prepared::read(store).ok_or_else(|| {
        format!(
            "The record of the rehearsal's preparation, {}, cannot be read, so its seats \
             cannot be inspected.",
            Prepared::path(store).display()
        )
    })?;
    let (situation, archive, sources) =
        read_sources(&prepared.sources.situation, Unpack::ForInspection)?;
    if let Some(changed) = sources.changed_since(&prepared.sources) {
        return Err(format!(
            "{changed} What its seats were told cannot be compared with it."
        ));
    }
    let scene: &'static Scene = Box::leak(Box::new(scene(&situation, &archive, &sources)?));
    if scene.id != held {
        return Err(format!(
            "The rehearsal's store, {}, holds the history of another preparation than the one \
             recorded beside it, so its seats cannot be inspected.",
            store.display()
        ));
    }
    let mut found = Vec::new();
    for (number, (pc, seat)) in situation.pcs.iter().zip(scene.pcs).enumerate() {
        let text = archive.players.get(&pc.dossier).map_or("", String::as_str);
        let place = format!("PC {}'s dossier", number + 1);
        found.extend(passages(text, &place, Some(seat.id)));
    }
    for (number, text) in archive.gm.values().enumerate() {
        let place = format!("The archive's gm folder, document {} by name", number + 1);
        found.extend(passages(text, &place, None));
    }
    Ok(Inspected {
        scene,
        passages: found,
    })
}

/// The passages of `markdown`, which lies at `place` and which `holder` may know: each
/// block, with its sentences and list items when it has more than one.
fn passages(markdown: &str, place: &str, holder: Option<&'static str>) -> Vec<Passage> {
    let passage = |position: String, text: String, sentences| Passage {
        position,
        holder,
        text,
        sentences,
    };
    blocks(markdown)
        .into_iter()
        .enumerate()
        .map(|(number, block)| {
            let position = format!("{place}, passage {}", number + 1);
            let mut within = sentences(&block);
            if within.len() < 2 {
                within.clear();
            }
            let within = within
                .into_iter()
                .map(|(at, text)| passage(format!("{position}, {at}"), text, Vec::new()))
                .collect();
            passage(position, block, within)
        })
        .collect()
}

/// The sentences of `block`, one block of Markdown, each with where it lies in the block:
/// `sentence 2`, or in a list, `item 3` or `item 3, sentence 2`. A sentence ends at `.`,
/// `!` or `?`, with any closing quotes or brackets, before a space; a list item, a
/// paragraph or a heading ends one too.
pub(crate) fn sentences(block: &str) -> Vec<(String, String)> {
    // The block's runs of text, each with the number of the list item it lies in.
    let mut runs: Vec<(Option<usize>, String)> = Vec::new();
    // The numbers of the list items open around the text now.
    let mut open: Vec<usize> = Vec::new();
    let mut items = 0;
    let mut run = String::new();
    for event in Parser::new(block) {
        let (end, starts) = match event {
            Event::Text(text) | Event::Code(text) => {
                run.push_str(&text);
                continue;
            }
            Event::SoftBreak | Event::HardBreak => {
                run.push(' ');
                continue;
            }
            Event::Start(tag) => (TagEnd::from(tag), true),
            Event::End(end) => (end, false),
            _ => continue,
        };
        if matches!(
            end,
            TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Superscript
                | TagEnd::Subscript
                | TagEnd::Link
                | TagEnd::Image
        ) {
            continue;
        }
        // Where a block starts or ends, the run of text before it ends.
        let ended = std::mem::take(&mut run);
        if !ended.trim().is_empty() {
            runs.push((open.last().copied(), ended));
        }
        if end == TagEnd::Item {
            if starts {
                items += 1;
                open.push(items);
            } else {
                open.pop();
            }
        }
    }
    if !run.trim().is_empty() {
        runs.push((None, run));
    }
    let found: Vec<(Option<usize>, &str)> = runs
        .iter()
        .flat_map(|(item, run)| split(run).into_iter().map(move |text| (*item, text.trim())))
        .collect();
    let mut numbers: BTreeMap<Option<usize>, usize> = BTreeMap::new();
    found
        .iter()
        .map(|(item, text)| {
            let number = *numbers.entry(*item).and_modify(|n| *n += 1).or_insert(1);
            let at = match item {
                None => format!("sentence {number}"),
                Some(item)
                    if found
                        .iter()
                        .filter(|(other, _)| other == &Some(*item))
                        .count()
                        == 1 =>
                {
                    format!("item {item}")
                }
                Some(item) => format!("item {item}, sentence {number}"),
            };
            (at, (*text).to_owned())
        })
        .collect()
}

/// `text` in sentences, each ending at `.`, `!` or `?`, with any closing quotes or
/// brackets, before a space.
fn split(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        if !matches!(c, '.' | '!' | '?') {
            continue;
        }
        while chars
            .next_if(|(_, c)| matches!(c, '"' | '\'' | '”' | '’' | ')' | ']'))
            .is_some()
        {}
        if let Some(&(at, next)) = chars.peek()
            && next.is_whitespace()
        {
            found.push(&text[start..at]);
            start = at;
        }
    }
    found.push(&text[start..]);
    found.retain(|sentence| !sentence.trim().is_empty());
    found
}

/// The blocks of `markdown`, in order, each as its source words it.
fn blocks(markdown: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut depth = 0usize;
    for (event, range) in Parser::new(markdown).into_offset_iter() {
        match event {
            Event::Start(_) => {
                if depth == 0 {
                    found.push(markdown[range].trim().to_owned());
                }
                depth += 1;
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    found.retain(|passage| !passage.is_empty());
    found
}

/// Refuse `path`, which `what` names, when it lies inside the checkout this table was
/// built from: the party's files and the rehearsal's history stay outside it.
pub fn outside_checkout(path: &Path, what: &str) -> Result<(), String> {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|checkout| std::fs::canonicalize(checkout).ok());
    // What does not exist yet lies where its folder does.
    let found = std::fs::canonicalize(path).or_else(|_| {
        let name = path.file_name().unwrap_or_default();
        std::fs::canonicalize(path.parent().unwrap_or(Path::new(".")))
            .map(|folder| folder.join(name))
    });
    match (checkout, found) {
        (Some(checkout), Ok(found)) if found.starts_with(&checkout) => Err(format!(
            "{what} lies inside this checkout, {}. Keep the party's private files and the \
             rehearsal's history outside it.",
            checkout.display()
        )),
        _ => Ok(()),
    }
}

/// Check what the situation says of itself.
fn check(situation: &Situation) -> Result<(), String> {
    let blank = |text: &str| text.trim().is_empty();
    if [&situation.id, &situation.title, &situation.framing]
        .iter()
        .any(|text| blank(text))
    {
        return Err("The situation needs an id, a title and a framing.".to_owned());
    }
    if situation.pcs.is_empty() || situation.common.is_empty() {
        return Err(
            "The situation needs its PCs and at least one common-history document.".to_owned(),
        );
    }
    for (number, pc) in situation.pcs.iter().enumerate() {
        let number = number + 1;
        let fine = !pc.seat.is_empty()
            && pc.seat != GM
            && pc
                .seat
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        if !fine {
            return Err(format!(
                "PC {number} of the situation needs a seat in lowercase letters, digits, - or \
                 _, other than gm."
            ));
        }
        if blank(&pc.name) {
            return Err(format!("PC {number} of the situation needs a name."));
        }
        let earlier = &situation.pcs[..number - 1];
        if earlier.iter().any(|other| other.seat == pc.seat) {
            return Err(format!(
                "PC {number} of the situation has an earlier PC's seat."
            ));
        }
        if earlier
            .iter()
            .any(|other| other.name.trim().to_lowercase() == pc.name.trim().to_lowercase())
        {
            return Err(format!(
                "PC {number} of the situation has an earlier PC's name."
            ));
        }
        if earlier.iter().any(|other| other.dossier == pc.dossier) {
            return Err(format!(
                "PC {number} of the situation names an earlier PC's dossier."
            ));
        }
        if pc.samples.is_empty() {
            return Err(format!(
                "PC {number} of the situation names no speech sample."
            ));
        }
        if pc.senses.as_deref().is_some_and(blank) {
            return Err(format!(
                "PC {number} of the situation has senses with no text. Leave senses out where \
                 nothing beyond the ordinary is written."
            ));
        }
    }
    let seat = |id: &str| id == GM || situation.pcs.iter().any(|pc| pc.seat == id);
    match situation.form()? {
        Form::Decisions { first, steps } => {
            if let Some(at) = situation.pcs.iter().position(|pc| pc.senses.is_some()) {
                return Err(format!(
                    "PC {} of the situation has senses, which only a situation for free play \
                     gives.",
                    at + 1
                ));
            }
            check_decisions(first, steps, &seat)?;
        }
        Form::FreePlay { preparation } => {
            if preparation.is_empty() || preparation.iter().any(|note| blank(note)) {
                return Err(
                    "The GM's preparation for free play needs at least one note, each with text."
                        .to_owned(),
                );
            }
        }
    }
    for (number, secret) in situation.secrets.iter().enumerate() {
        if !seat(&secret.holder) || blank(&secret.fact) {
            return Err(format!(
                "Secret {} of the situation needs a fact and a seat that holds it.",
                number + 1
            ));
        }
    }
    Ok(())
}

/// Check a situation's decisions, `steps`, of which `first` opens first: each is put to a
/// seat that `seat` knows.
fn check_decisions(
    first: &str,
    steps: &[SituationStep],
    seat: &impl Fn(&str) -> bool,
) -> Result<(), String> {
    let blank = |text: &str| text.trim().is_empty();
    let decision = |id: &str| steps.iter().any(|step| step.id == id);
    if !decision(first) {
        return Err("The situation's first decision is not one of its decisions.".to_owned());
    }
    for (number, step) in steps.iter().enumerate() {
        let number = number + 1;
        let earlier = &steps[..number - 1];
        if blank(&step.id) || earlier.iter().any(|other| other.id == step.id) {
            return Err(format!(
                "Decision {number} of the situation needs an id of its own."
            ));
        }
        if step.seat == GM || !seat(&step.seat) {
            return Err(format!(
                "Decision {number} of the situation is not one PC's."
            ));
        }
        if blank(&step.question) || step.options.is_empty() {
            return Err(format!(
                "Decision {number} of the situation needs a question and options."
            ));
        }
        for option in &step.options {
            if blank(&option.action) || blank(&option.consequence) {
                return Err(format!(
                    "Each option of decision {number} needs an action and a consequence."
                ));
            }
            if option.next.as_deref().is_some_and(|next| !decision(next)) {
                return Err(format!(
                    "An option of decision {number} leads to no decision of the situation."
                ));
            }
        }
    }
    Ok(())
}

/// Read the archive at `path` whole, once: the documents `unpack` asks for, and its
/// SHA-256.
fn read_archive(path: &Path, unpack: Unpack) -> Result<(Archive, String), String> {
    let file = std::fs::File::open(path).map_err(|_| MISSING.to_owned())?;
    let size = file.metadata().map_err(|_| MISSING.to_owned())?.len();
    if size > LIMIT {
        return Err(TOO_LARGE.to_owned());
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| MISSING.to_owned())?;
    if bytes.len() as u64 > LIMIT {
        return Err(TOO_LARGE.to_owned());
    }
    let digest = sha256(&bytes);
    let unreadable = || "The party archive cannot be read as a ZIP archive.".to_owned();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| unreadable())?;
    let mut archive = Archive {
        players: BTreeMap::new(),
        shared: BTreeMap::new(),
        gm: BTreeMap::new(),
    };
    let mut root = None;
    let mut remaining = LIMIT;
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(|_| unreadable())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.enclosed_name().ok_or(LAYOUT)?;
        if !entry.is_file() || name.extension().is_none_or(|ext| ext != "md") {
            return Err(LAYOUT.to_owned());
        }
        let folder = name.parent().ok_or(LAYOUT)?;
        let above = folder.parent().ok_or(LAYOUT)?;
        if !above
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
            || root.get_or_insert_with(|| above.to_owned()) != above
        {
            return Err(LAYOUT.to_owned());
        }
        let file = name
            .file_name()
            .and_then(|file| file.to_str())
            .ok_or(LAYOUT)?
            .to_owned();
        let documents = match folder.file_name().and_then(|folder| folder.to_str()) {
            Some("players") => &mut archive.players,
            Some("shared") => &mut archive.shared,
            // The GM's documents, the expedition's among them, are left unpacked for play.
            Some("gm") if unpack == Unpack::ForPlay => continue,
            Some("gm") => &mut archive.gm,
            _ => return Err(LAYOUT.to_owned()),
        };
        if entry.size() > remaining {
            return Err(TOO_LARGE.to_owned());
        }
        let mut text = String::new();
        entry
            .take(remaining + 1)
            .read_to_string(&mut text)
            .map_err(|_| unreadable())?;
        remaining = remaining.checked_sub(text.len() as u64).ok_or(TOO_LARGE)?;
        documents.insert(file, text);
    }
    Ok((archive, digest))
}

/// The scene the situation describes, with what the archive says about each PC. Its id
/// names the situation and both digests, so that a store keeps the history of one
/// preparation alone.
fn scene(situation: &Situation, archive: &Archive, sources: &Sources) -> Result<Scene, String> {
    let named = situation.pcs.len();
    let unnamed = archive
        .players
        .keys()
        .filter(|file| !situation.pcs.iter().any(|pc| &pc.dossier == *file))
        .count();
    if unnamed > 0 {
        return Err(format!(
            "The archive holds {} the situation does not name, beside the {named} it names. \
             Every authored PC takes part in the rehearsal.",
            count(unnamed, "PC dossier")
        ));
    }
    let mut common = Vec::new();
    for (number, file) in situation.common.iter().enumerate() {
        let text = archive.shared.get(file).ok_or_else(|| {
            format!(
                "Common-history document {} of the situation is not among the archive's shared \
                 documents.",
                number + 1
            )
        })?;
        common.push(text.trim().to_owned());
    }
    let mut dossiers = Vec::new();
    for (number, pc) in situation.pcs.iter().enumerate() {
        let number = number + 1;
        let text = archive.players.get(&pc.dossier).ok_or_else(|| {
            format!("PC {number} of the situation names a dossier the archive does not hold.")
        })?;
        let sections = sections(text);
        let mut briefing = Vec::new();
        for (part, title) in [
            ("quick guide", &pc.quick_guide),
            ("sheet", &pc.sheet),
            ("relationships", &pc.relationships),
            ("voice direction", &pc.voice),
        ] {
            let section = sections
                .iter()
                .find(|section| section.level == 2 && same_title(&section.title, title))
                .filter(|section| !section.body.trim().is_empty())
                .ok_or_else(|| {
                    format!(
                        "PC {number}'s dossier has no section with text that the situation names \
                         as its {part}."
                    )
                })?;
            if !briefing.contains(&section.text) {
                briefing.push(section.text.clone());
            }
        }
        let bank = sections
            .iter()
            .position(|section| section.level == 2 && same_title(&section.title, SPEECH_BANK))
            .ok_or_else(|| format!("PC {number}'s dossier has no {SPEECH_BANK} section."))?;
        let in_bank = sections[bank + 1..]
            .iter()
            .take_while(|section| section.level > 2);
        let mut samples = Vec::new();
        for (sample_number, title) in pc.samples.iter().enumerate() {
            let sample = in_bank
                .clone()
                .find(|section| section.level == 3 && same_title(&section.title, title))
                .filter(|section| !section.body.trim().is_empty())
                .ok_or_else(|| {
                    format!(
                        "PC {number}'s {SPEECH_BANK} has no sample with text that the situation \
                         names as its sample {}.",
                        sample_number + 1
                    )
                })?;
            samples.push(sample.text.clone());
        }
        dossiers.push(Dossier {
            seat: leak(pc.seat.clone()),
            briefing,
            samples,
            parts: parts(text, &sections, pc.name.trim()),
        });
    }
    let pcs = situation
        .pcs
        .iter()
        .map(|pc| Pc {
            id: leak(pc.seat.clone()),
            name: leak(pc.name.trim().to_owned()),
        })
        .collect::<Vec<_>>();
    let moves = match situation.form()? {
        Form::Decisions { first, steps } => Moves::Prepared {
            first: leak(first.to_owned()),
            steps: decisions(steps),
        },
        Form::FreePlay { preparation } => Moves::Beats {
            preparation: Box::leak(
                preparation
                    .iter()
                    .map(|note| leak(note.trim().to_owned()))
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            ),
            senses: Box::leak(
                situation
                    .pcs
                    .iter()
                    .filter_map(|pc| {
                        Some(Senses {
                            seat: leak(pc.seat.clone()),
                            text: leak(pc.senses.as_ref()?.trim().to_owned()),
                        })
                    })
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            ),
        },
    };
    let secrets = situation
        .secrets
        .iter()
        .map(|secret| Secret {
            holder: leak(secret.holder.clone()),
            fact: leak(secret.fact.trim().to_owned()),
        })
        .collect::<Vec<_>>();
    Ok(Scene {
        id: leak(format!(
            "rehearsal/{}/{}-{}",
            situation.id.trim(),
            &sources.situation_sha256[..12],
            &sources.archive_sha256[..12]
        )),
        title: leak(situation.title.trim().to_owned()),
        framing: leak(situation.framing.trim().to_owned()),
        pcs: Box::leak(pcs.into_boxed_slice()),
        moves,
        secrets: Box::leak(secrets.into_boxed_slice()),
        common: Box::leak(common.into_boxed_slice()),
        dossiers: Box::leak(dossiers.into_boxed_slice()),
    })
}

/// The scene's decisions, as the situation gives them in `steps`.
fn decisions(steps: &[SituationStep]) -> &'static [Step] {
    let steps = steps
        .iter()
        .map(|step| Step {
            id: leak(step.id.clone()),
            seat: leak(step.seat.clone()),
            question: leak(step.question.trim().to_owned()),
            options: Box::leak(
                step.options
                    .iter()
                    .map(|option| Outcome {
                        action: leak(option.action.trim().to_owned()),
                        consequence: leak(option.consequence.trim().to_owned()),
                        next: option.next.clone().map(leak),
                    })
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            ),
        })
        .collect::<Vec<_>>();
    Box::leak(steps.into_boxed_slice())
}

/// The whole of `markdown`, a dossier, in parts: the text before its first heading of
/// level one or two, under `opening`, then each such heading with what follows it up to
/// the next. Every line lies in one part; a part with nothing under its heading is left
/// out.
fn parts(markdown: &str, sections: &[Section], opening: &str) -> Vec<Part> {
    let tops: Vec<&Section> = sections
        .iter()
        .filter(|section| section.level <= 2)
        .collect();
    let mut parts = Vec::new();
    let first = tops.first().map_or(markdown.len(), |top| top.start);
    if !markdown[..first].trim().is_empty() {
        parts.push(Part {
            title: opening.to_owned(),
            text: markdown[..first].trim().to_owned(),
            samples: false,
        });
    }
    for (index, top) in tops.iter().enumerate() {
        let end = tops
            .get(index + 1)
            .map_or(markdown.len(), |next| next.start);
        if !markdown[top.heading_end.min(end)..end].trim().is_empty() {
            parts.push(Part {
                title: top.title.clone(),
                text: markdown[top.start..end].trim().to_owned(),
                samples: top.level == 2 && same_title(&top.title, SPEECH_BANK),
            });
        }
    }
    parts
}

/// One heading of a dossier and what follows it, up to the next heading at its level or
/// above.
struct Section {
    level: usize,
    title: String,
    /// Where its heading starts.
    start: usize,
    /// Where its heading ends.
    heading_end: usize,
    /// The heading and what follows it.
    text: String,
    /// What follows the heading.
    body: String,
}

/// The sections of `markdown` under its top-level headings, in order. A heading quoted or
/// inside a list or code block starts none.
fn sections(markdown: &str) -> Vec<Section> {
    let mut headings = Vec::new();
    let mut depth = 0usize;
    let mut events = Parser::new(markdown).into_offset_iter();
    while let Some((event, range)) = events.next() {
        match event {
            Event::Start(Tag::Heading { level, .. }) if depth == 0 => {
                let mut title = String::new();
                for (part, _) in events.by_ref() {
                    match part {
                        Event::End(TagEnd::Heading(_)) => break,
                        Event::Text(text) | Event::Code(text) => title.push_str(&text),
                        _ => {}
                    }
                }
                headings.push((level_number(level), title.trim().to_owned(), range));
            }
            Event::Start(_) => depth += 1,
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    headings
        .iter()
        .enumerate()
        .map(|(index, (level, title, range))| {
            let end = headings[index + 1..]
                .iter()
                .find(|(other, ..)| other <= level)
                .map_or(markdown.len(), |(_, _, next)| next.start);
            Section {
                level: *level,
                title: title.clone(),
                start: range.start,
                heading_end: range.end,
                text: markdown[range.start..end].trim().to_owned(),
                body: markdown[range.end.min(end)..end].to_owned(),
            }
        })
        .collect()
}

fn level_number(level: HeadingLevel) -> usize {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// The rehearsal's scene lives as long as the table that plays it: the whole process.
fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}
