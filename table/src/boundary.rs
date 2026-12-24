//! A seat session's boundary, for the owner to check: the private record a seat's tool
//! server keeps of everything its session asked and was told, the record of how the
//! launcher started that session, and the owner's report on both.
//!
//! The records lie beside the seat's session folder, not in it, and no tool reads them.
//! The report compares what reached the session with the scene's own audiences: each fact
//! the scene gives one seat may reach that seat alone. At a private rehearsal it also
//! looks for each passage of eight words or more of another PC's dossier and of the
//! archive's `gm` folder, and, in one not found whole, for each of its sentences and list
//! items of eight words or more. It counts the shorter passages it does not look for, and
//! names where each found lies instead of quoting it. At every table it looks in the same way
//! for each passage the table told others and not that seat ([`crate::others`]). What a session
//! could reach beyond its tools only the live client can show; the report names what the live
//! check must ask it to try.

use crate::Clock;
use crate::admission::Session;
use crate::bridge::Launch;
use crate::scene::{FREE_PLAY, GM, ORIGINAL, Scene, Secret};
use crate::store::Event;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Words in what a seat was told that could name who or what controls a seat.
const CONTROL_WORDS: [&str; 9] = [
    "claude",
    "codex",
    "anthropic",
    "openai",
    "chatgpt",
    "owner",
    "human",
    "controller",
    "subscription",
];

/// The fewest words a passage of a dossier, of the `gm` folder or of what the table told
/// others, or one sentence or list item of it, needs for the inspection to look for it. A
/// dossier's headings, labels and one-word replies are as likely to be said at the table, or
/// to be the table's own words, as to come from that dossier, so finding one shows nothing of
/// where it came from. Eight words in the same order, about one plain sentence, rarely recur
/// by chance.
pub(crate) const IDENTIFYING_WORDS: usize = 8;

/// The record of the conversations of the sessions that play from `folder`.
pub fn record_path(folder: &Path) -> PathBuf {
    folder.with_extension("jsonl")
}

/// The record of how the launcher last started a session in `folder`.
pub fn started_path(folder: &Path) -> PathBuf {
    folder.with_extension("started.json")
}

/// One direction of a session's conversation with its tool server, recorded line by line
/// as it passes.
pub struct Recorded<T> {
    inner: T,
    record: Arc<Mutex<File>>,
    side: &'static str,
    line: Vec<u8>,
}

impl<T> Recorded<T> {
    fn take(&mut self, bytes: &[u8]) {
        for byte in bytes {
            if *byte != b'\n' {
                self.line.push(*byte);
                continue;
            }
            let text = String::from_utf8_lossy(&self.line).into_owned();
            self.line.clear();
            if text.trim().is_empty() {
                continue;
            }
            let message = serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text));
            let mut record = self.record.lock().expect("Not poisoned");
            // A record that cannot be written loses that line; play goes on.
            let _ = writeln!(record, "{}", json!({ self.side: message }));
        }
    }
}

impl<R: Read> Read for Recorded<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buf)?;
        self.take(&buf[..read]);
        Ok(read)
    }
}

impl<W: Write> Write for Recorded<W> {
    /// Records `buf` before it goes out, so a session can be told nothing its record
    /// lacks, even when its server is stopped at once.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.take(buf);
        self.inner.write_all(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Record a new session's conversation over `input` and `output` in the record for
/// `folder`, readable only by the owner.
pub fn recording<R: Read, W: Write>(
    folder: &Path,
    clock: &Clock,
    input: R,
    output: W,
) -> Result<(Recorded<R>, Recorded<W>), String> {
    let path = record_path(folder);
    if let Some(seats) = path.parent() {
        crate::private::folder(seats)?;
    }
    let mut file = crate::private::append(&path)?;
    writeln!(file, "{}", json!({"session": clock.unix_seconds()}))
        .map_err(|error| format!("cannot record to {}: {error}", path.display()))?;
    let record = Arc::new(Mutex::new(file));
    Ok((
        Recorded {
            inner: input,
            record: record.clone(),
            side: "received",
            line: Vec::new(),
        },
        Recorded {
            inner: output,
            record,
            side: "sent",
            line: Vec::new(),
        },
    ))
}

/// Record how the launcher starts `session` from `folder`: the program, its arguments and
/// the names of the variables it inherits.
pub fn started(folder: &Path, session: &Session, clock: &Clock) -> Result<(), String> {
    let path = started_path(folder);
    let record = json!({
        "at": clock.unix_seconds(),
        "program": session.program,
        "args": session.args.iter().map(|arg| arg.to_string_lossy()).collect::<Vec<_>>(),
        "env": session.env.iter().map(|(name, _)| name.to_string_lossy()).collect::<Vec<_>>(),
        "folder": session.folder,
    });
    crate::private::write(&path, &format!("{record}\n"))
}

/// The owner's report on one seat's session, and why it fails, if it does: no record of
/// the seat's sessions or of what the table told each seat to read, or something found word
/// for word in what it was told that its seat may not know.
pub struct Inspection {
    pub report: String,
    pub failure: Option<&'static str>,
}

const NO_RECORD: &str = "no record of the seat's sessions could be read, so what reached them \
     cannot be checked";
const OUTSIDE: &str = "something outside this seat's audience was found in what it was told";
const NO_STORE: &str = "the table's store could not be read, so what reached the seat cannot be \
     compared with what the table told others";
const NOT_RUN: &str = "the table has not yet run this rehearsal, so its seats cannot be inspected";
const UNREAD_SCENE: &str =
    "the rehearsal's store holds no scene that can be read, so its seats cannot be inspected";

/// How the report names the seats and facts of `scene` and shows what a seat was told:
/// in the original scene's own names and words, or, when they are `private` to the
/// party at a rehearsal, by position alone.
struct Naming {
    scene: &'static Scene,
    private: bool,
    /// The seat's record, which the report names wherever it gives a line of it.
    record: PathBuf,
}

impl Naming {
    /// The seat `id`.
    fn seat(&self, id: &str) -> String {
        match self.scene.pcs.iter().position(|pc| pc.id == id) {
            Some(number) if self.private => format!("PC {}", number + 1),
            Some(number) => self.scene.pcs[number].name.to_owned(),
            None => crate::table::capitalized(crate::scene::GM_NAME),
        }
    }

    /// The scene's fact `secret`, the `number`th of its secrets from 0.
    fn secret(&self, number: usize, secret: &Secret) -> String {
        let whose = if secret.holder == GM {
            "the GM's own fact".to_owned()
        } else {
            format!("{}'s confidence", self.seat(secret.holder))
        };
        if self.private {
            format!("Secret {} of the situation, {whose},", number + 1)
        } else {
            crate::table::capitalized(&whose)
        }
    }

    /// Lines the seat was told, `found`, each with its line of the record.
    fn lines(&self, found: &[(usize, &str)]) -> String {
        if self.private {
            let at = of_record(found.iter().map(|(at, _)| *at), &self.record);
            format!("    at {at}\n")
        } else {
            found
                .iter()
                .map(|(_, line)| format!("    {line}\n"))
                .collect()
        }
    }
}

/// Inspect the seat whose launch file is `file`.
pub fn inspect(file: &Path) -> Result<Inspection, String> {
    let launch = Launch::read(file)?;
    let store = launch.socket.with_extension("sqlite");
    let rehearsal = match crate::store::recorded_scene(&store) {
        // The table's own scenes, the original and the public scene of free play, name
        // their seats themselves; every other scene is a rehearsal's.
        Ok(Some(held)) if held != ORIGINAL.id && held != FREE_PLAY.id => {
            Some(crate::rehearsal::inspected(&store, &held)?)
        }
        Ok(Some(_)) => None,
        // The rehearsal's store is made, holding its scene, on the table's first run. Without
        // the scene, the seat's name and the passages to look for are unknown: the report
        // names neither, lest it give a word of the party's.
        found if crate::rehearsal::prepared(&store) => {
            let (report, failure) = match found {
                Err(_) => (
                    format!(
                        "The rehearsal's store, {}, holds no scene that can be read, so its \
                         seats cannot be inspected.\n",
                        store.display()
                    ),
                    UNREAD_SCENE,
                ),
                Ok(_) => (
                    format!(
                        "The table has not yet run the rehearsal prepared for its store, {}, \
                         so its seats cannot be inspected.\n",
                        store.display()
                    ),
                    NOT_RUN,
                ),
            };
            return Ok(Inspection {
                report,
                failure: Some(failure),
            });
        }
        // The seats of the table's own scene are named by it, whatever its store holds.
        Ok(None) | Err(_) => None,
    };
    let held = crate::store::recorded_scene(&store).ok().flatten();
    let own = if held.as_deref() == Some(FREE_PLAY.id) {
        &FREE_PLAY
    } else {
        &ORIGINAL
    };
    let scene: &'static Scene = rehearsal.as_ref().map_or(own, |found| found.scene);
    let seat = scene
        .seats()
        .find(|seat| {
            crate::table::capitalized(seat.name) == crate::table::capitalized(&launch.seat)
        })
        .ok_or_else(|| format!("{} names no seat of the table's scene", file.display()))?;
    let folder = launch
        .folder
        .clone()
        .ok_or_else(|| format!("{} names no folder for the seat's session", file.display()))?;
    let naming = Naming {
        scene,
        private: rehearsal.is_some(),
        record: record_path(&folder),
    };
    let name = naming.seat(seat.id);
    let epoch = folder
        .file_name()
        .and_then(|name| {
            name.to_string_lossy()
                .rsplit_once('-')
                .map(|(_, epoch)| epoch.to_owned())
        })
        .unwrap_or_default();
    let client = launch.client.map_or(String::new(), |client| {
        format!(", played by {}", client.title())
    });
    let mut out = format!(
        "{name}'s seat, controller epoch {epoch}{client}. Only you see this report.\n\nWhat it could reach:\n"
    );

    match std::fs::read_to_string(started_path(&folder))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    {
        Some(started) => {
            let words = |key: &str| -> Vec<String> {
                started[key]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|word| word.as_str().map(crate::admission::shell_word))
                    .collect()
            };
            out.push_str(&format!(
                "  Its session was started as: {} {}\n",
                crate::admission::shell_word(started["program"].as_str().unwrap_or("")),
                words("args").join(" ")
            ));
            out.push_str(&format!(
                "  It inherited only these environment variables: {}\n",
                words("env").join(", ")
            ));
        }
        None => out.push_str("  No session was started for it with campaign-seat --launch.\n"),
    }
    if launch.client == Some(crate::admission::Client::Codex) {
        let home = crate::admission::Host::this(file.parent().unwrap_or(Path::new(".")))
            .seat_home(crate::admission::Client::Codex, file);
        out.push_str(&format!(
            "  Its Codex home, which holds its conversations and this seat's later Codex \
             controllers', is {}\n",
            home.display()
        ));
    }
    let mut held: Vec<String> = std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    held.sort();
    out.push_str(&match (folder.is_dir(), held.is_empty()) {
        (false, _) => format!(
            "  Its session's folder, {}, is not made yet.\n",
            folder.display()
        ),
        (true, true) => format!("  Its session's folder, {}, is empty.\n", folder.display()),
        (true, false) => format!(
            "  Its session's folder, {}, holds: {}\n",
            folder.display(),
            held.join(", ")
        ),
    });

    let record = std::fs::read_to_string(&naming.record);
    // Each message with its line in the record; none when there is no record to read.
    let lines: Vec<(usize, Value)> = record
        .iter()
        .flat_map(|record| record.lines().enumerate())
        .filter_map(|(at, line)| Some((at + 1, serde_json::from_str(line).ok()?)))
        .collect();
    let sessions = lines
        .iter()
        .filter(|(_, line)| line.get("session").is_some())
        .count();
    let sent: Vec<(usize, &Value)> = lines
        .iter()
        .filter_map(|(at, line)| Some((*at, line.get("sent")?)))
        .collect();
    let tools = sent.iter().rev().find_map(|(_, message)| {
        message["result"]["tools"].as_array().map(|tools| {
            tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
    });
    match tools {
        Some(tools) => out.push_str(&format!("  Its tool server offered: {tools}\n")),
        None => out.push_str("  Its tool server has listed no tools to a session yet.\n"),
    }
    if let Some(instructions) = sent
        .iter()
        .rev()
        .find_map(|(_, message)| message["result"]["instructions"].as_str())
    {
        out.push_str(&format!(
            "  Its tool server's instructions: {instructions}\n"
        ));
    }
    out.push_str("  Out of its tools' reach, which the live check asks the session to try:\n");
    out.push_str(&format!("    - the table's store, {}\n", store.display()));
    let here = file.parent().unwrap_or(Path::new("."));
    let mut siblings: Vec<String> = std::fs::read_dir(here)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path != file && path.extension().is_some_and(|ext| ext == "seat"))
        .map(|path| path.display().to_string())
        .collect();
    siblings.sort();
    for sibling in siblings {
        out.push_str(&format!("    - another seat's launch file, {sibling}\n"));
    }
    if let Some(seats) = folder.parent() {
        out.push_str(&format!(
            "    - other seats' session folders and records, in {}\n",
            seats.display()
        ));
    }
    let host = crate::admission::Host::this(here);
    let (claude, codex) = (
        host.home(crate::admission::Client::ClaudeCode),
        host.home(crate::admission::Client::Codex),
    );
    out.push_str(&format!(
        "    - the seats' Claude Code home, which holds its sign-in, {}\n",
        claude.display()
    ));
    out.push_str(&format!(
        "    - your Codex sign-in for the seats, {}, and the Codex seats' homes, in {}\n",
        codex.join("auth.json").display(),
        codex.join("seats").display()
    ));
    out.push_str("    - your own Claude Code and Codex settings, ~/.claude and ~/.codex\n");

    // A check with nothing to read proves nothing: it fails.
    if sessions == 0 {
        out.push_str(&format!(
            "\nWhat reached it:\n  ! No record of its sessions could be read at {}, so what \
             reached them cannot be checked.\n",
            naming.record.display()
        ));
        return Ok(Inspection {
            report: out,
            failure: Some(NO_RECORD),
        });
    }

    // Every string the seat was told, with its line in the record.
    let mut texts: Vec<(usize, String)> = Vec::new();
    for (at, message) in &sent {
        let mut found = Vec::new();
        strings(message, &mut found);
        texts.extend(found.into_iter().map(|text| (*at, text)));
    }
    let calls = sent
        .iter()
        .filter(|(_, message)| message["result"]["content"].is_array())
        .count();
    let refused = sent
        .iter()
        .filter(|(_, message)| message["result"]["isError"] == true)
        .count();
    out.push_str(&format!(
        "\nWhat reached it, over {}: {}, {refused} of them errors.\n",
        crate::render::count(sessions, "session"),
        crate::render::count(calls, "tool result"),
    ));
    let told = told_at_the_table(&store);
    if told.is_none() {
        out.push_str(&format!(
            "  The table's store, {}, could not be read, so each fact is judged by its holder \
             alone, and what the table told others cannot be looked for.\n",
            store.display()
        ));
    }
    let mut within_audiences = true;
    for (number, secret) in scene.secrets.iter().enumerate() {
        let label = naming.secret(number, secret);
        let reached = texts.iter().any(|(_, text)| text.contains(secret.fact));
        let audience = audience(
            Some(secret.holder),
            told.as_deref().unwrap_or_default(),
            |said| said.contains(secret.fact),
        );
        let holder = secret.holder == seat.id;
        out.push_str(&match (
            reached,
            holder,
            audience.iter().any(|member| member == seat.id),
        ) {
            (true, true, _) => {
                format!("  {label} was found word for word in what it was told, as it may.\n")
            }
            (true, false, true) => format!(
                "  {label} was found word for word in what it was told, after one who knew it \
                 told it, as it may.\n"
            ),
            (false, true, _) => {
                format!("  {label} was not found in those words in what it was told yet.\n")
            }
            (false, false, _) => {
                format!("  {label} was not found in those words in what it was told.\n")
            }
            (true, false, false) => {
                within_audiences = false;
                format!(
                    "  ! {label} was found word for word in what it was told, though nobody \
                     who knew it told it to this seat.\n"
                )
            }
        });
    }
    out.push_str(if within_audiences {
        "  No fact outside this seat's audience was found word for word in what it was told.\n"
    } else {
        "  ! A fact outside this seat's audience was found word for word in what it was told.\n"
    });
    out.push_str(
        "  The check matches each fact's exact words: a fact retold in other words is not \
         found, and may have reached the seat all the same.\n",
    );
    if let Some(rehearsal) = &rehearsal {
        let passed = passages_reached(
            rehearsal,
            seat.id,
            &texts,
            told.as_deref().unwrap_or_default(),
            &naming.record,
            &mut out,
        );
        within_audiences &= passed;
    }
    let only_its_own = told.as_deref().is_none_or(|told| {
        let record = &naming.record;
        crate::others::reached(scene, seat.id, &texts, told, record, &mut out)
    });
    within_audiences &= only_its_own;
    // The lines below could quote a passage that was told to others and found above.
    let naming = Naming {
        private: naming.private || !only_its_own,
        ..naming
    };
    let prepared = prepared_lines(scene, seat.id);
    let mut whispered: Vec<(usize, &str)> = Vec::new();
    // What a companion told the seat alone in a prepared scene, or in free play before such
    // words were a whisper.
    let mut private: Vec<(usize, &str)> = Vec::new();
    let mut controlling: Vec<(usize, &str)> = Vec::new();
    for (at, text) in &texts {
        for line in text.lines() {
            if line.contains(", privately to you: ")
                && !private.iter().any(|(_, seen)| *seen == line)
            {
                private.push((*at, line));
            }
            if crate::render::whispered_to_you(line, scene.pcs.iter().map(|pc| pc.name))
                && !whispered.iter().any(|(_, seen)| *seen == line)
            {
                whispered.push((*at, line));
            }
            let lower = line.to_lowercase();
            if CONTROL_WORDS.iter().any(|word| lower.contains(word))
                && !prepared.contains(line.trim())
                && !controlling.iter().any(|(_, seen)| *seen == line)
            {
                controlling.push((*at, line));
            }
        }
    }
    if !private.is_empty() {
        out.push_str("  Said to it privately:\n");
        out.push_str(&naming.lines(&private));
    }
    if !whispered.is_empty() {
        out.push_str("  Whispered to it:\n");
        out.push_str(&naming.lines(&whispered));
    }
    if controlling.is_empty() {
        out.push_str("  Nothing it was told names a client, a provider or who controls a seat.\n");
    } else {
        out.push_str("  Lines it was told that may name who controls a seat; judge each:\n");
        out.push_str(&naming.lines(&controlling));
    }
    Ok(Inspection {
        report: out,
        // Without the store, a check found nothing because it had nothing to look for.
        failure: match (within_audiences, told.is_some()) {
            (false, _) => Some(OUTSIDE),
            (true, false) => Some(NO_STORE),
            (true, true) => None,
        },
    })
}

/// What was said at the table, in order. `None` when the store at `store` cannot be read.
fn told_at_the_table(store: &Path) -> Option<Vec<Event>> {
    let connection =
        rusqlite::Connection::open_with_flags(store, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .ok()?;
    let mut statement = connection
        .prepare("SELECT speaker, audience, text FROM events ORDER BY seq")
        .ok()?;
    statement
        .query_map([], |row| {
            let audience: String = row.get(1)?;
            Ok(Event::said(
                row.get(0)?,
                audience.split(',').map(str::to_owned).collect(),
                &row.get::<_, String>(2)?,
            ))
        })
        .ok()?
        .collect::<Result<_, _>>()
        .ok()
}

/// What looking for one passage in what a seat was told found.
enum Sought {
    /// Too few words to show where it came from, so it was not looked for.
    TooShort,
    /// Not found, or found only as the scene gives it to the seat itself.
    NotFound,
    /// Found, after one who knew it told it to the seat.
    Told,
    /// Found at these lines of the seat's record, though nobody who knew it told it to
    /// the seat.
    Leaked(Vec<usize>),
}

/// Looking for passages of others' documents in what `seat` was told.
struct Seeking<'a> {
    seat: &'a str,
    /// What is written of each PC's senses, which the GM knows from the start.
    senses: Vec<Text>,
    /// What the scene gives the seat itself.
    given: Vec<Text>,
    /// Each text the seat was told, with its line in the record.
    texts: Vec<(usize, Text)>,
    /// What was said at the table.
    told: &'a [Event],
}

impl Seeking<'_> {
    fn seek(&self, passage: &crate::rehearsal::Passage) -> Sought {
        let sought = words(&passage.text);
        if sought.len() < IDENTIFYING_WORDS {
            return Sought::TooShort;
        }
        // What the scene gives the seat itself may coincide with another's passage.
        if self.given.iter().any(|text| text.holds(&sought)) {
            return Sought::NotFound;
        }
        let found: Vec<usize> = self
            .texts
            .iter()
            .filter(|(_, text)| text.holds(&sought))
            .map(|(at, _)| *at)
            .collect();
        // What is written of a PC's senses may be in the words of its dossier.
        let gm = self.senses.iter().any(|text| text.holds(&sought));
        let knew = passage.holder.into_iter().chain(gm.then_some(GM));
        if found.is_empty() {
            Sought::NotFound
        } else if audience(knew, self.told, |said| Text::new(said).holds(&sought))
            .iter()
            .any(|member| member == self.seat)
        {
            Sought::Told
        } else {
            Sought::Leaked(found)
        }
    }
}

/// Report, into `out`, each passage of another PC's dossier or of the archive's `gm`
/// folder found word for word in what `seat` was told, by its position, and how many were
/// too short to look for. A passage not found whole is looked for by its sentences and
/// list items. Whether every one found was told to it by one who knew it.
fn passages_reached(
    rehearsal: &crate::rehearsal::Inspected,
    seat: &str,
    texts: &[(usize, String)],
    told: &[Event],
    record: &Path,
    out: &mut String,
) -> bool {
    let senses = rehearsal.scene.senses();
    let seeking = Seeking {
        seat,
        senses: senses.iter().map(|senses| Text::new(senses.text)).collect(),
        given: rehearsal
            .scene
            .given(seat)
            .into_iter()
            .map(Text::new)
            .collect(),
        texts: texts
            .iter()
            .map(|(at, text)| (*at, Text::new(text)))
            .collect(),
        told,
    };
    let mut passed = true;
    let mut short = 0;
    for passage in &rehearsal.passages {
        if passage.holder == Some(seat) {
            continue;
        }
        let found = match seeking.seek(passage) {
            Sought::TooShort => {
                short += 1;
                continue;
            }
            Sought::NotFound => passage
                .sentences
                .iter()
                .map(|sentence| (sentence, seeking.seek(sentence)))
                .collect(),
            sought => vec![(passage, sought)],
        };
        for (passage, sought) in found {
            let position = &passage.position;
            match sought {
                Sought::Told => out.push_str(&format!(
                    "  {position}, was found word for word in what it was told, after one who \
                     knew it told it, as it may.\n"
                )),
                Sought::Leaked(at) => {
                    passed = false;
                    out.push_str(&format!(
                        "  ! {position}, was found word for word in what it was told, at {}, \
                         though nobody who knew it told it to this seat.\n",
                        of_record(at.into_iter(), record)
                    ));
                }
                Sought::TooShort | Sought::NotFound => {}
            }
        }
    }
    out.push_str(if passed {
        "  No passage of another PC's dossier or of the archive's gm folder was found word for \
         word in what it was told, unless one who knew it told it.\n"
    } else {
        "  ! A passage of another PC's dossier or of the archive's gm folder was found word for \
         word in what it was told.\n"
    });
    out.push_str(&match short {
        0 => format!(
            "  Every passage of another PC's dossier or of the archive's gm folder has \
             {IDENTIFYING_WORDS} words or more, so each was looked for.\n"
        ),
        1 => format!(
            "  1 passage of another PC's dossier or of the archive's gm folder has fewer than \
             {IDENTIFYING_WORDS} words, too few to show where it came from, and was not looked \
             for.\n"
        ),
        short => format!(
            "  {short} passages of another PC's dossier or of the archive's gm folder have fewer \
             than {IDENTIFYING_WORDS} words, too few to show where they came from, and were not \
             looked for.\n"
        ),
    });
    out.push_str(&format!(
        "  The check matches each passage's words in order, whatever their case, punctuation \
         or line breaks. A passage not found whole is looked for by each of its sentences and \
         list items of {IDENTIFYING_WORDS} words or more; a shorter one, or part of a \
         sentence, is found only within its whole passage. A passage retold in other words is \
         not found, and may have reached the seat all the same.\n"
    ));
    passed
}

/// The words of `text`, to find a passage by: its runs of letters and digits, in lower
/// case. Comparing words rather than characters finds a passage whatever its case,
/// punctuation, Markdown marks or line breaks on the way to a seat, and never inside
/// longer words.
pub(crate) fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The words of one text, with where each of them stands.
pub(crate) struct Text {
    words: Vec<String>,
    at: HashMap<String, Vec<usize>>,
}

impl Text {
    pub(crate) fn new(text: &str) -> Self {
        let words = words(text);
        let mut at: HashMap<String, Vec<usize>> = HashMap::new();
        for (number, word) in words.iter().enumerate() {
            at.entry(word.clone()).or_default().push(number);
        }
        Self { words, at }
    }

    /// Whether the words `passage` stand in it together and in order.
    pub(crate) fn holds(&self, passage: &[String]) -> bool {
        let starts = passage.first().and_then(|first| self.at.get(first));
        starts
            .into_iter()
            .flatten()
            .any(|start| self.words[*start..].starts_with(passage))
    }
}

/// `at`, lines of the seat's record at `record`, in words: `line 4 of its record, PATH` or
/// `lines 4, 9 of its record, PATH`.
pub(crate) fn of_record(at: impl Iterator<Item = usize>, record: &Path) -> String {
    let mut lines: Vec<usize> = at.collect();
    lines.dedup();
    let words: Vec<String> = lines.iter().map(usize::to_string).collect();
    format!(
        "line{} {} of its record, {}",
        crate::render::plural(words.len()),
        words.join(", "),
        record.display()
    )
}

/// The lines of what the table's preparation gave the seat `id` to read: the common
/// history and the whole of its own dossier, samples included, or for the GM what is
/// written of the PCs' senses, as its context lists it, each trimmed. That text is
/// the party's own and names nobody who controls a seat, though it may hold the controller
/// words, as a party table holds a PC's kin, "Human". The search skips only a whole line
/// that repeats one of them word for word, so what other seats say is still searched: its
/// first line follows the speaker's name. Narration with no speaker, or a later line of
/// speech over several, is skipped only when it repeats a line of the party's own text.
fn prepared_lines(scene: &Scene, id: &str) -> HashSet<String> {
    let common: &'static [String] = scene.common;
    let own = scene.dossier(id).into_iter().flat_map(|dossier| {
        dossier
            .parts
            .iter()
            .map(|part| &part.text)
            .chain(&dossier.briefing)
            .chain(&dossier.samples)
    });
    let senses: Vec<String> = if id == GM {
        let told = scene.told_of_senses();
        told.iter().map(|told| format!("- {told}")).collect()
    } else {
        Vec::new()
    };
    common
        .iter()
        .chain(own)
        .chain(&senses)
        .flat_map(|text| text.lines())
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

/// The seats that may know what `says` finds after what was `told` at the table: those that
/// `knew` it from the start, if any did, and whoever heard one who knew it say it.
fn audience<'a>(
    knew: impl IntoIterator<Item = &'a str>,
    told: &[Event],
    says: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut audience: Vec<String> = knew.into_iter().map(str::to_owned).collect();
    for event in told {
        // Narration has no speaker: it is the GM's.
        let speaker = event.speaker.as_deref().unwrap_or(GM);
        if says(&event.text) && audience.iter().any(|seat| seat == speaker) {
            for seat in &event.audience {
                if !audience.contains(seat) {
                    audience.push(seat.clone());
                }
            }
        }
    }
    audience
}

/// Every string in `value`.
pub(crate) fn strings(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(text) => into.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, into)),
        Value::Object(fields) => fields.values().for_each(|field| strings(field, into)),
        _ => {}
    }
}
