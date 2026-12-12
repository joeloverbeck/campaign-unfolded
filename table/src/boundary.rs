//! A seat session's boundary, for the owner to check: the private record a seat's tool
//! server keeps of everything its session asked and was told, the record of how the
//! launcher started that session, and the owner's report on both.
//!
//! The records lie beside the seat's session folder, not in it, and no tool reads them.
//! The report compares what reached the session with the scene's own audiences: each fact
//! the scene gives one seat may reach that seat alone. What a session could reach beyond
//! its tools only the live client can show; the report names what the live check must
//! ask it to try.

use crate::Clock;
use crate::admission::Session;
use crate::bridge::Launch;
use crate::scene::{GM, ORIGINAL};
use crate::store::Event;
use serde_json::{Value, json};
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

/// The owner's report on one seat's session, and whether every fact found word for word
/// in what it was told was one its seat may know.
pub struct Inspection {
    pub report: String,
    pub within_audiences: bool,
}

/// Inspect the seat whose launch file is `file`.
pub fn inspect(file: &Path) -> Result<Inspection, String> {
    let launch = Launch::read(file)?;
    let seat = ORIGINAL
        .seats()
        .find(|seat| {
            crate::table::capitalized(seat.name) == crate::table::capitalized(&launch.seat)
        })
        .ok_or_else(|| format!("{} names no seat of the original scene", file.display()))?;
    let name = crate::table::capitalized(seat.name);
    let folder = launch
        .folder
        .clone()
        .ok_or_else(|| format!("{} names no folder for the seat's session", file.display()))?;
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

    let record = std::fs::read_to_string(record_path(&folder)).unwrap_or_default();
    let lines: Vec<Value> = record
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let sent: Vec<&Value> = lines.iter().filter_map(|line| line.get("sent")).collect();
    let tools = sent.iter().rev().find_map(|message| {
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
        .find_map(|message| message["result"]["instructions"].as_str())
    {
        out.push_str(&format!(
            "  Its tool server's instructions: {instructions}\n"
        ));
    }
    out.push_str("  Out of its tools' reach, which the live check asks the session to try:\n");
    let store = launch.socket.with_extension("sqlite");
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

    let mut texts = Vec::new();
    for message in &sent {
        strings(message, &mut texts);
    }
    let sessions = lines
        .iter()
        .filter(|line| line.get("session").is_some())
        .count();
    let calls = sent
        .iter()
        .filter(|message| message["result"]["content"].is_array())
        .count();
    let refused = sent
        .iter()
        .filter(|message| message["result"]["isError"] == true)
        .count();
    out.push_str(&format!(
        "\nWhat reached it, over {sessions} session{}: {calls} tool result{}, {refused} of them errors.\n",
        if sessions == 1 { "" } else { "s" },
        if calls == 1 { "" } else { "s" },
    ));
    let told = told_at_the_table(&store);
    if told.is_none() {
        out.push_str(&format!(
            "  The table's store, {}, could not be read, so each fact is judged by its holder \
             alone.\n",
            store.display()
        ));
    }
    let mut within_audiences = true;
    for secret in ORIGINAL.secrets {
        let label = if secret.holder == GM {
            "The GM's own fact".to_owned()
        } else {
            format!(
                "{}'s confidence",
                ORIGINAL.pc(secret.holder).map_or("A PC", |pc| pc.name)
            )
        };
        let reached = texts.iter().any(|text| text.contains(secret.fact));
        let audience = audience(secret, told.as_deref().unwrap_or_default());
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
    let mut private: Vec<&str> = Vec::new();
    let mut naming: Vec<&str> = Vec::new();
    for text in &texts {
        for line in text.lines() {
            if line.contains(", privately to you: ") && !private.contains(&line) {
                private.push(line);
            }
            let lower = line.to_lowercase();
            if CONTROL_WORDS.iter().any(|word| lower.contains(word)) && !naming.contains(&line) {
                naming.push(line);
            }
        }
    }
    if !private.is_empty() {
        out.push_str("  Said to it privately:\n");
        for line in private {
            out.push_str(&format!("    {line}\n"));
        }
    }
    if naming.is_empty() {
        out.push_str("  Nothing it was told names a client, a provider or who controls a seat.\n");
    } else {
        out.push_str("  Lines it was told that may name who controls a seat; judge each:\n");
        for line in naming {
            out.push_str(&format!("    {line}\n"));
        }
    }
    Ok(Inspection {
        report: out,
        within_audiences,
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
            Ok(Event {
                speaker: row.get(0)?,
                audience: audience.split(',').map(str::to_owned).collect(),
                text: row.get(2)?,
            })
        })
        .ok()?
        .collect::<Result<_, _>>()
        .ok()
}

/// The seats that may know `secret` after what was `told` at the table: its holder, and
/// whoever heard one of them say it.
fn audience(secret: &crate::scene::Secret, told: &[Event]) -> Vec<String> {
    let mut audience = vec![secret.holder.to_owned()];
    for event in told {
        // Narration has no speaker: it is the GM's.
        let speaker = event.speaker.as_deref().unwrap_or(GM);
        if event.text.contains(secret.fact) && audience.iter().any(|seat| seat == speaker) {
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
fn strings(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(text) => into.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, into)),
        Value::Object(fields) => fields.values().for_each(|field| strings(field, into)),
        _ => {}
    }
}
