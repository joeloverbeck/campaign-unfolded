//! The table's private store: one SQLite file. Each accepted change is one transaction.

use crate::scene::Scene;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

const SCHEMA: &str = "1";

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

/// An accepted request: its events, the decision it opens, and the answer a retry of the
/// same request gets.
pub struct Change<'a> {
    pub seat: &'a str,
    pub key: &'a str,
    pub answer: &'a str,
    pub events: Vec<Event>,
    /// The decision's new revision and step, when the request moves it.
    pub decision: Option<(u64, Option<&'a str>)>,
}

pub struct Store {
    connection: Connection,
}

impl Store {
    /// Open the store at `path`, starting `scene` in it when it is new.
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
             CREATE TABLE IF NOT EXISTS decision (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 revision INTEGER NOT NULL,
                 step TEXT
             );
             CREATE TABLE IF NOT EXISTS controls (
                 seat TEXT PRIMARY KEY,
                 epoch INTEGER NOT NULL,
                 credential TEXT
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
            Some(_) if schema.as_deref() != Some(SCHEMA) => {
                return Err(StoreError(format!(
                    "this store's schema {} is not {SCHEMA}, which this table reads",
                    schema.as_deref().unwrap_or("(none)")
                )));
            }
            Some(recorded) if recorded == scene.id => {}
            Some(recorded) => {
                return Err(StoreError(format!(
                    "this store holds the scene {recorded}, not {}",
                    scene.id
                )));
            }
            None => {
                transaction.execute(
                    "INSERT INTO meta (key, value) VALUES ('schema', ?1), ('scene', ?2)",
                    params![SCHEMA, scene.id],
                )?;
                let everyone: Vec<&str> = scene.pcs.iter().map(|pc| pc.id).collect();
                transaction.execute(
                    "INSERT INTO events (speaker, audience, text) VALUES (NULL, ?1, ?2)",
                    params![everyone.join(","), scene.framing],
                )?;
                transaction.execute(
                    "INSERT INTO decision (id, revision, step) VALUES (1, 0, ?1)",
                    params![scene.first],
                )?;
                for pc in scene.pcs {
                    transaction.execute(
                        "INSERT INTO controls (seat, epoch, credential) VALUES (?1, 0, NULL)",
                        params![pc.id],
                    )?;
                }
            }
        }
        transaction.commit()?;
        Ok(Self { connection })
    }

    /// The revision of the open decision, and its step, `None` once the scene has ended.
    pub fn decision(&self) -> Result<(u64, Option<String>), StoreError> {
        let (revision, step): (i64, Option<String>) =
            self.connection
                .query_row("SELECT revision, step FROM decision", [], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })?;
        Ok((revision.unsigned_abs(), step))
    }

    /// The seats the owner has handed over, each with the credential of its current
    /// controller epoch.
    pub fn handed_over(&self) -> Result<Vec<(String, String)>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT seat, credential FROM controls WHERE credential IS NOT NULL ORDER BY seat",
        )?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Start a new controller epoch for `seat`, held by whoever presents `credential`.
    pub fn hand_over(&mut self, seat: &str, credential: &str) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE controls SET epoch = epoch + 1, credential = ?2 WHERE seat = ?1",
            params![seat, credential],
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
        if let Some((revision, step)) = &change.decision {
            transaction.execute(
                "UPDATE decision SET revision = ?1, step = ?2",
                params![i64::try_from(*revision).unwrap_or(i64::MAX), step],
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
