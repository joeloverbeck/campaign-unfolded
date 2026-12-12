//! The table's private store: one SQLite file. Each accepted change is one transaction.

use crate::scene::{GM, Scene};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::path::Path;

const SCHEMA: &str = "2";

/// A store that cannot be opened or written, in words for the owner.
#[derive(Debug)]
pub struct StoreError(pub String);

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self(format!("the table's store failed: {error}"))
    }
}

/// One recorded event and who received it.
#[derive(Clone, Debug)]
pub struct Event {
    pub speaker: Option<String>,
    pub audience: Vec<String>,
    pub text: String,
}

/// The work the scene waits on: who must do what for which step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    /// The revision a response to it must name.
    pub revision: u64,
    /// The step, `None` once the scene has ended.
    pub step: Option<String>,
    pub phase: Phase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The GM is to pose the step's decision to its PC.
    Pose,
    /// The step's PC is to answer `question`, as the GM posed it; `None` is the
    /// question the scene prepared.
    Decide { question: Option<String> },
    /// The GM is to narrate what follows the PC's option, counted from 0.
    Narrate { option: usize },
}

/// An accepted request: its events, the work it opens, and the answer a retry of the same
/// request gets.
pub struct Change<'a> {
    pub seat: &'a str,
    pub key: &'a str,
    pub answer: &'a str,
    pub events: Vec<Event>,
    /// The work that is open after it, when the request moves it.
    pub open: Option<Open>,
}

/// A seat the owner has handed over: the credential of its current controller epoch and
/// the client chosen to play it, if one was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control {
    pub seat: String,
    pub epoch: u64,
    pub credential: String,
    pub client: Option<String>,
}

pub struct Store {
    connection: Connection,
}

impl Store {
    /// Open the store at `path`, starting `scene` in it when it is new. A store of the
    /// first schema, from before the GM had a seat, is brought up to this one.
    pub fn open(path: &Path, scene: &Scene) -> Result<Self, StoreError> {
        let mut connection = Connection::open(path)?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS events (
                 seq INTEGER PRIMARY KEY,
                 speaker TEXT,
                 audience TEXT NOT NULL,
                 text TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS requests (
                 seat TEXT NOT NULL,
                 key TEXT NOT NULL,
                 answer TEXT NOT NULL,
                 PRIMARY KEY (seat, key)
             );",
        )?;
        let transaction = connection.transaction()?;
        let meta = |key: &str| {
            transaction
                .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
                    row.get::<_, String>(0)
                })
                .optional()
        };
        let (schema, recorded) = (meta("schema")?, meta("scene")?);
        match recorded {
            Some(recorded) if recorded != scene.id => {
                return Err(StoreError(format!(
                    "this store holds the scene {recorded}, not {}",
                    scene.id
                )));
            }
            Some(_) if schema.as_deref() == Some(SCHEMA) => {}
            Some(_) if schema.as_deref() == Some("1") => migrate_from_first(&transaction)?,
            Some(_) => {
                return Err(StoreError(format!(
                    "this store's schema {} is not {SCHEMA}, which this table reads",
                    schema.as_deref().unwrap_or("(none)")
                )));
            }
            None => start(&transaction, scene)?,
        }
        transaction.commit()?;
        Ok(Self { connection })
    }

    /// The work the scene waits on.
    pub fn open_work(&self) -> Result<Open, StoreError> {
        let (revision, step, phase, question, option): (
            i64,
            Option<String>,
            String,
            Option<String>,
            Option<i64>,
        ) = self.connection.query_row(
            "SELECT revision, step, phase, question, chosen FROM decision",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )?;
        let phase = match (phase.as_str(), option) {
            ("pose", _) => Phase::Pose,
            ("decide", _) => Phase::Decide { question },
            ("narrate", Some(option)) => Phase::Narrate {
                option: usize::try_from(option)
                    .map_err(|_| StoreError("the store's open option is not one".to_owned()))?,
            },
            (phase, _) => {
                return Err(StoreError(format!(
                    "the store's open work {phase} is not one this table knows"
                )));
            }
        };
        Ok(Open {
            revision: revision.unsigned_abs(),
            step,
            phase,
        })
    }

    /// The seats the owner has handed over.
    pub fn handed_over(&self) -> Result<Vec<Control>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT seat, epoch, credential, client FROM controls
             WHERE credential IS NOT NULL ORDER BY seat",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(Control {
                seat: row.get(0)?,
                epoch: row.get::<_, i64>(1)?.unsigned_abs(),
                credential: row.get(2)?,
                client: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Start a new controller epoch for `seat`, held by whoever presents `credential` and
    /// played by `client`, if one is chosen.
    pub fn hand_over(
        &mut self,
        seat: &str,
        credential: &str,
        client: Option<&str>,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE controls SET epoch = epoch + 1, credential = ?2, client = ?3 WHERE seat = ?1",
            params![seat, credential, client],
        )?;
        Ok(())
    }

    /// The answer recorded for `seat`'s request `key`, if the table accepted it.
    pub fn recorded(&self, seat: &str, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .connection
            .query_row(
                "SELECT answer FROM requests WHERE seat = ?1 AND key = ?2",
                params![seat, key],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Record an accepted request whole, or not at all.
    pub fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        for event in &change.events {
            transaction.execute(
                "INSERT INTO events (speaker, audience, text) VALUES (?1, ?2, ?3)",
                params![event.speaker, event.audience.join(","), event.text],
            )?;
        }
        if let Some(open) = &change.open {
            let (phase, question, option) = match &open.phase {
                Phase::Pose => ("pose", None, None),
                Phase::Decide { question } => ("decide", question.as_deref(), None),
                Phase::Narrate { option } => (
                    "narrate",
                    None,
                    Some(i64::try_from(*option).unwrap_or(i64::MAX)),
                ),
            };
            transaction.execute(
                "UPDATE decision SET revision = ?1, step = ?2, phase = ?3, question = ?4,
                 chosen = ?5",
                params![
                    i64::try_from(open.revision).unwrap_or(i64::MAX),
                    open.step,
                    phase,
                    question,
                    option
                ],
            )?;
        }
        transaction.execute(
            "INSERT INTO requests (seat, key, answer) VALUES (?1, ?2, ?3)",
            params![change.seat, change.key, change.answer],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Every event `seat` received, in order.
    pub fn events_for(&self, seat: &str) -> Result<Vec<Event>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT speaker, audience, text FROM events ORDER BY seq")?;
        let events = statement.query_map([], |row| {
            let audience: String = row.get(1)?;
            Ok(Event {
                speaker: row.get(0)?,
                audience: audience.split(',').map(str::to_owned).collect(),
                text: row.get(2)?,
            })
        })?;
        let mut received = Vec::new();
        for event in events {
            let event = event?;
            if event.audience.iter().any(|member| member == seat) {
                received.push(event);
            }
        }
        Ok(received)
    }
}

/// A new store: nothing has happened, and the GM is to pose the first decision.
fn start(transaction: &Transaction, scene: &Scene) -> Result<(), StoreError> {
    transaction.execute_batch(
        "CREATE TABLE decision (
             id INTEGER PRIMARY KEY CHECK (id = 1),
             revision INTEGER NOT NULL,
             step TEXT,
             phase TEXT NOT NULL,
             question TEXT,
             chosen INTEGER
         );
         CREATE TABLE controls (
             seat TEXT PRIMARY KEY,
             epoch INTEGER NOT NULL,
             credential TEXT,
             client TEXT
         );",
    )?;
    transaction.execute(
        "INSERT INTO meta (key, value) VALUES ('schema', ?1), ('scene', ?2)",
        params![SCHEMA, scene.id],
    )?;
    transaction.execute(
        "INSERT INTO decision (id, revision, step, phase) VALUES (1, 0, ?1, 'pose')",
        params![scene.first],
    )?;
    for seat in std::iter::once(GM).chain(scene.pcs.iter().map(|pc| pc.id)) {
        transaction.execute(
            "INSERT INTO controls (seat, epoch, credential) VALUES (?1, 0, NULL)",
            params![seat],
        )?;
    }
    Ok(())
}

/// A store from before the GM had a seat: its scene's own narration had framed it, and
/// its open decision was a PC's, with the question the scene prepared. The GM is given a
/// seat that heard everything so far.
fn migrate_from_first(transaction: &Transaction) -> Result<(), StoreError> {
    transaction.execute_batch(
        "ALTER TABLE decision ADD COLUMN phase TEXT NOT NULL DEFAULT 'decide';
         ALTER TABLE decision ADD COLUMN question TEXT;
         ALTER TABLE decision ADD COLUMN chosen INTEGER;
         ALTER TABLE controls ADD COLUMN client TEXT;
         UPDATE events SET audience = audience || ',gm';
         UPDATE meta SET value = '2' WHERE key = 'schema';",
    )?;
    transaction.execute(
        "INSERT INTO controls (seat, epoch, credential) VALUES (?1, 0, NULL)",
        params![GM],
    )?;
    Ok(())
}
