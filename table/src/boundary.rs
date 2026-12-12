//! A seat session's boundary, for the owner to check: the private record a seat's tool
//! server keeps of everything its session asked and was told, the record of how the
//! launcher started that session, and the owner's report on both.
//!
//! The records lie beside the seat's session folder, not in it, and no tool reads them.
//! The report compares what reached the session with the scene's own audiences: each fact
//! the scene gives one seat may reach that seat alone. What a session could reach beyond
//! its tools only the live client can show; the report names what the live check must
//! ask it to try.

use crate::admission::Session;
use crate::bridge::Launch;
use crate::scene::{GM, ORIGINAL};
use serde_json::{Value, json};
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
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
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buf)?;
        self.take(&buf[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Record a new session's conversation over `input` and `output` in the record for
/// `folder`, readable only by the owner.
pub fn recording<R: Read, W: Write>(
    folder: &Path,
    input: R,
    output: W,
) -> Result<(Recorded<R>, Recorded<W>), String> {
    let path = record_path(folder);
    if let Some(seats) = path.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(seats)
            .map_err(|error| format!("cannot make {}: {error}", seats.display()))?;
    }
    let mut file = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(&path)
        .map_err(|error| format!("cannot record to {}: {error}", path.display()))?;
    writeln!(file, "{}", json!({"session": seconds()}))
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
pub fn started(folder: &Path, session: &Session) -> Result<(), String> {
    let path = started_path(folder);
    let record = json!({
        "at": seconds(),
        "program": session.program,
        "args": session.args.iter().map(|arg| arg.to_string_lossy()).collect::<Vec<_>>(),
        "env": session.env.iter().map(|(name, _)| name.to_string_lossy()).collect::<Vec<_>>(),
        "folder": session.folder,
    });
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&path)
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    writeln!(file, "{record}").map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// The owner's report on one seat's session, and whether every fact that reached it was
/// one its seat may know.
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
    let client = launch
        .client
        .as_deref()
        .and_then(crate::admission::Client::named)
        .map_or(String::new(), |client| {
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
                    .filter_map(|word| word.as_str().map(shell))
                    .collect()
            };
            out.push_str(&format!(
                "  Its session was started as: {} {}\n",
                shell(started["program"].as_str().unwrap_or("")),
                words("args").join(" ")
            ));
            out.push_str(&format!(
                "  It inherited only these environment variables: {}\n",
                words("env").join(", ")
            ));
        }
        None => out.push_str("  No session was started for it with campaign-seat --launch.\n"),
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
        out.push_str(&match (reached, secret.holder == seat.id) {
            (true, true) => format!("  {label} reached it, as it may.\n"),
            (false, true) => format!("  {label} has not reached it yet.\n"),
            (false, false) => format!("  {label} did not reach it.\n"),
            (true, false) => {
                within_audiences = false;
                format!("  ! {label} reached it, though only its holder may know it.\n")
            }
        });
    }
    out.push_str(if within_audiences {
        "  No fact reached this seat outside its audience.\n"
    } else {
        "  ! A fact reached this seat outside its audience.\n"
    });
    let mut alone: Vec<&str> = Vec::new();
    let mut naming: Vec<&str> = Vec::new();
    for text in &texts {
        for line in text.lines() {
            if line.contains(", to you alone: ") && !alone.contains(&line) {
                alone.push(line);
            }
            let lower = line.to_lowercase();
            if CONTROL_WORDS.iter().any(|word| lower.contains(word)) && !naming.contains(&line) {
                naming.push(line);
            }
        }
    }
    if !alone.is_empty() {
        out.push_str("  Said to it alone:\n");
        for line in alone {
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

/// Every string in `value`.
fn strings(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(text) => into.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, into)),
        Value::Object(fields) => fields.values().for_each(|field| strings(field, into)),
        _ => {}
    }
}

/// `word` as one shell word.
fn shell(word: &str) -> String {
    if !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+,:@%=".contains(c))
    {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}
