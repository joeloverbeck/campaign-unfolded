//! The table's private store: one SQLite file. Each accepted change is one transaction.

use crate::admission::Client;
use crate::beats::{Attempt, Beat, Began, Clarification, Question, Reply, Said, Stage, Standing};
use crate::bridge::Role;
use crate::check::{Check, Difficulty};
use crate::places::{Places, Went};
use crate::scene::{GM, Pc, Scene};
use crate::table::Kind;
use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use std::collections::HashMap;
use std::path::Path;

const SCHEMA: &str = "6";

/// The role a PC's seat is played in.
const PC: &str = "pc";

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
    /// The PC whose words, attempt or pass it is, or `None` for what the GM or the table
    /// tells.
    pub speaker: Option<String>,
    pub audience: Vec<String>,
    pub text: String,
    /// What kind of thing it is: in a prepared scene, always [`Kind::Said`].
    pub kind: Kind,
    /// In free play, the beat it belongs to.
    pub beat: Option<u64>,
    /// The non-player character whose speech it is, as the GM named them.
    pub npc: Option<String>,
    /// For an outcome, a clarification, a check or a roll, the seat whose attempt it
    /// concerns.
    pub resolves: Option<String>,
    /// For a question or its answer, the question's number in the scene.
    pub question: Option<u64>,
    /// For an answer, its kind.
    pub reply: Option<Reply>,
    /// For a whisper, or the table's mark that two whisper, the seat of the companion it is to.
    pub whispers_to: Option<String>,
    /// For a PC who goes to a place or hides, the seats of the PCs who do not notice it. For
    /// one who notices, those of the companions they notice.
    pub others: Vec<String>,
    /// In free play, the place it belongs to when it is for whoever is there or whispered to
    /// somebody there, or the place a PC goes to. None for what goes to particular seats
    /// wherever they are, and in a table from before places.
    pub place: Option<String>,
    /// For a passage of the GM's that is heard or seen from another place, where from, in the
    /// GM's words. A PC's `speaker` is then the one it quotes.
    pub heard_from: Option<String>,
}

impl Event {
    /// Words or narration at a prepared scene's table: `speaker`'s, or the GM's for none.
    pub fn said(speaker: Option<String>, audience: Vec<String>, text: &str) -> Self {
        Self {
            speaker,
            audience,
            text: text.to_owned(),
            kind: Kind::Said,
            beat: None,
            npc: None,
            resolves: None,
            question: None,
            reply: None,
            whispers_to: None,
            others: Vec::new(),
            place: None,
            heard_from: None,
        }
    }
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
    /// In free play, the beat as it stands after it, with every say it gave or changed.
    pub beat: Option<Moved<'a>>,
}

/// What a change in free play leaves: the beat, the says it gave or changed, each with the
/// beat it belongs to, and the questions it asked or answered.
pub struct Moved<'a> {
    pub beat: &'a Beat,
    pub says: Vec<(u64, &'a Said)>,
    pub questions: Vec<&'a Question>,
}

/// The authority a seat's credential grants: the seat, the role played from it, the
/// client chosen for it, and the controller epoch the credential was issued for. A later
/// epoch supersedes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control {
    pub seat: &'static str,
    pub role: String,
    pub client: Option<Client>,
    pub epoch: u64,
}

/// A seat the owner has handed over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandedOver {
    pub seat: &'static str,
    /// The PC's name, or the GM.
    pub pc: &'static str,
    /// What it plays: the GM or a PC, in a prepared scene or in free play.
    pub role: Role,
    /// What its controller presents to claim it.
    pub credential: String,
    /// The client chosen to play it, if one was.
    pub client: Option<Client>,
    /// Its controller epoch.
    pub epoch: u64,
}

pub struct Store {
    connection: Connection,
    scene: &'static Scene,
}

/// `number` as the store keeps it, an SQLite integer, which no count the table keeps
/// reaches the end of.
fn stored(number: impl TryInto<i64>) -> i64 {
    number.try_into().unwrap_or(i64::MAX)
}

/// The id of the scene the store at `path` holds, or none when it holds none: when no store
/// is there yet, or one the table made but has not started a scene in, which `Store::open`
/// starts afresh. A store that cannot be read is an error naming its path. The store is only
/// read: nothing is created or changed.
pub(crate) fn recorded_scene(path: &Path) -> Result<Option<String>, String> {
    read_only(path, "meta", "SELECT value FROM meta WHERE key = 'scene'")
}

/// Whether the store at `path` holds a prepared scene, whichever it is: only such a scene
/// starts with a decision open, where free play starts with a beat. One that holds no scene
/// holds no prepared one. It is read as [`recorded_scene`] reads it.
pub(crate) fn holds_prepared_scene(path: &Path) -> Result<bool, String> {
    let decision: Option<i64> = read_only(path, "decision", "SELECT id FROM decision")?;
    Ok(decision.is_some())
}

/// The value `query` finds in `table` of the store at `path`, or none when it finds none, or
/// there is no such table or no store. The store is only read.
fn read_only<T: rusqlite::types::FromSql>(
    path: &Path,
    table: &str,
    query: &str,
) -> Result<Option<T>, String> {
    let unread = |error: &dyn std::fmt::Display| {
        format!("the store {} cannot be read: {error}", path.display())
    };
    if !path.try_exists().map_err(|error| unread(&error))? {
        return Ok(None);
    }
    let read = || -> rusqlite::Result<Option<T>> {
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let has_table: bool = connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [table],
            |row| row.get(0),
        )?;
        if !has_table {
            return Ok(None);
        }
        connection.query_row(query, [], |row| row.get(0)).optional()
    };
    read().map_err(|error| unread(&error))
}

impl Store {
    /// Open the store at `path`, starting `scene` in it when it is new. A store of an
    /// earlier schema is brought up to this one.
    pub fn open(path: &Path, scene: &'static Scene) -> Result<Self, StoreError> {
        Self::of(Connection::open(path)?, scene)
    }

    /// What the store at `path` holds of `scene`, to read and not to play on: a copy in memory,
    /// which is brought up to this schema while the file stays byte for byte as it is, also
    /// while a table plays on it.
    pub fn read(path: &Path, scene: &'static Scene) -> Result<Self, StoreError> {
        let kept = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut copy = Connection::open_in_memory()?;
        // The whole of it at once, so that it is the store as it stood at one moment. SQLite
        // waits a while for a change that is being written.
        let copied = Backup::new(&kept, &mut copy)?.step(-1)?;
        if copied != StepResult::Done {
            return Err(StoreError(
                "the table is changing it now, so ask again".to_owned(),
            ));
        }
        Self::of(copy, scene)
    }

    /// The store that `connection` holds, brought up to this schema.
    fn of(mut connection: Connection, scene: &'static Scene) -> Result<Self, StoreError> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS events (
                 seq INTEGER PRIMARY KEY,
                 speaker TEXT,
                 audience TEXT NOT NULL,
                 text TEXT NOT NULL,
                 kind TEXT,
                 beat INTEGER,
                 npc TEXT,
                 resolves TEXT,
                 question INTEGER,
                 reply TEXT,
                 place TEXT,
                 heard_from TEXT,
                 whispers_to TEXT,
                 others TEXT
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
        match (recorded, schema.as_deref()) {
            (None, _) => start(&transaction, scene)?,
            (Some(recorded), _) if recorded != scene.id => {
                return Err(StoreError(format!(
                    "this store holds the scene {recorded}, not {}",
                    scene.id
                )));
            }
            (Some(_), Some(SCHEMA)) => {}
            // Each earlier schema is brought up one step at a time.
            (Some(_), Some(schema @ ("1" | "2" | "3" | "4" | "5"))) => {
                // Schema 1 recorded no role, and every seat it knew was a PC's.
                if schema == "1" {
                    transaction.execute_batch(
                        "ALTER TABLE controls ADD COLUMN role TEXT NOT NULL DEFAULT 'pc';",
                    )?;
                }
                if matches!(schema, "1" | "2") {
                    before_the_gm(&transaction)?;
                }
                if matches!(schema, "1" | "2" | "3") {
                    the_gm_hears_confidences(&transaction)?;
                }
                before_places(&transaction)?;
                transaction.execute(
                    "UPDATE meta SET value = ?1 WHERE key = 'schema'",
                    params![SCHEMA],
                )?;
            }
            (Some(_), schema) => {
                return Err(StoreError(format!(
                    "this store's schema {} is not {SCHEMA}, which this table reads",
                    schema.unwrap_or("(none)")
                )));
            }
        }
        gained(&transaction, scene)?;
        transaction.commit()?;
        Ok(Self { connection, scene })
    }

    /// The scene's seat `seat`.
    fn seat(&self, seat: &str) -> Result<&'static Pc, StoreError> {
        self.scene
            .seat(seat)
            .ok_or_else(|| StoreError(format!("the store's seat {seat} is not in the scene")))
    }

    /// The work the scene waits on.
    pub fn open_work(&self) -> Result<Open, StoreError> {
        let (revision, step, phase, question, chosen): (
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
        let phase = match (phase.as_str(), chosen) {
            ("pose", _) => Phase::Pose,
            ("decide", _) => Phase::Decide { question },
            ("narrate", Some(option)) => Phase::Narrate {
                option: usize::try_from(option)
                    .map_err(|_| StoreError("the store's chosen option is not one".to_owned()))?,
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

    /// The beat a scene of free play holds, with the says given in the last one to open.
    pub fn beat(&self) -> Result<Beat, StoreError> {
        let (revision, number, stage): (i64, i64, String) =
            self.connection
                .query_row("SELECT revision, number, stage FROM beat", [], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })?;
        let stage = Stage::named(&stage).ok_or_else(|| {
            StoreError(format!(
                "the store's beat stage {stage} is not one this table knows"
            ))
        })?;
        let number = number.unsigned_abs();
        let asked: i64 = self.connection.query_row(
            "SELECT COALESCE(MAX(number), 0) FROM questions",
            [],
            |row| row.get(0),
        )?;
        // The next beat may wait to open, or never have: the last to open is the last that the
        // record marks.
        let last: i64 = self.connection.query_row(
            "SELECT COALESCE(MAX(beat), 0) FROM events WHERE kind = ?1",
            [Kind::Opening.name()],
            |row| row.get(0),
        )?;
        let last = last.unsigned_abs();
        Ok(Beat {
            revision: revision.unsigned_abs(),
            number,
            stage,
            last,
            says: self.says(last)?,
            questions: self.questions(last)?,
            asked: asked.unsigned_abs(),
            places: Places::standing(self.scene, &self.events()?),
        })
    }

    /// The questions asked in beat `beat`, and any asked before it that still wait for an
    /// answer, in the order they were asked.
    fn questions(&self, beat: u64) -> Result<Vec<Question>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT number, beat, seat, words, told, reply FROM questions
             WHERE beat = ?1 OR reply IS NULL ORDER BY number",
        )?;
        let rows = statement.query_map([stored(beat)], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })?;
        let mut questions = Vec::new();
        for row in rows {
            let (number, beat, seat, words, told, reply) = row?;
            let reply = match reply {
                Some(reply) => Some(Reply::named(&reply).ok_or_else(|| {
                    StoreError(format!(
                        "the store's answer kind {reply} is not one this table knows"
                    ))
                })?),
                None => None,
            };
            questions.push(Question {
                number: number.unsigned_abs(),
                beat: beat.unsigned_abs(),
                seat: self.seat(&seat)?.id,
                words,
                told: told.unsigned_abs(),
                reply,
            });
        }
        Ok(questions)
    }

    /// Every time a PC went to a place, in order.
    pub fn went(&self) -> Result<Vec<Went>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT speaker, place, beat, resolves IS NULL FROM events
             WHERE kind = ?1 ORDER BY seq",
        )?;
        let rows = statement.query_map([Kind::Goes.name()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get(1)?,
                row.get::<_, i64>(2)?,
                row.get(3)?,
            ))
        })?;
        rows.map(|row| {
            let (seat, place, beat, as_it_opened) = row?;
            Ok(Went {
                seat: self.seat(&seat)?.id,
                place,
                beat: beat.unsigned_abs(),
                as_it_opened,
            })
        })
        .collect()
    }

    /// Where each attempt in beat `beat` that has a visible part began and who saw it begin, by
    /// its PC's seat.
    fn began(&self, beat: u64) -> Result<HashMap<String, Began>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT speaker, place, audience FROM events WHERE kind = ?1 AND beat = ?2")?;
        let rows = statement.query_map(params![Kind::Attempt.name(), stored(beat)], |row| {
            let audience: String = row.get(2)?;
            Ok((
                row.get(0)?,
                Began {
                    place: row.get(1)?,
                    seen: audience.split(',').map(str::to_owned).collect(),
                },
            ))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// What each PC said in beat `beat`, by its seat, aloud or in a whisper.
    fn words(&self, beat: u64) -> Result<HashMap<String, String>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT speaker, text FROM events WHERE kind IN (?1, ?2) AND beat = ?3")?;
        let said = params![Kind::Words.name(), Kind::Whisper.name(), stored(beat)];
        let rows = statement.query_map(said, |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The says given in beat `beat`, in the order they were declared, each with the GM's
    /// clarification of its attempt and the check called on it.
    fn says(&self, beat: u64) -> Result<Vec<Said>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT seat, declared, attempt, hidden, state, asked, answer,
                    difficulty, risk, first_die, second_die
             FROM says WHERE beat = ?1 ORDER BY declared",
        )?;
        let rows = statement.query_map([stored(beat)], |row| {
            Ok((
                (
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    Attempt::of(row.get(2)?, row.get(3)?),
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                ),
                checked(row, 7)?,
            ))
        })?;
        let mut began = self.began(beat)?;
        let mut words = self.words(beat)?;
        let mut says = Vec::new();
        for row in rows {
            let ((seat, declared, attempt, state, asked, answer), check) = row?;
            let standing = match state.as_str() {
                PASSED | DECLARED => Standing::Declared,
                RESOLVED => Standing::Resolved,
                WITHDRAWN => Standing::Withdrawn,
                state => {
                    return Err(StoreError(format!(
                        "the store's say state {state} is not one this table knows"
                    )));
                }
            };
            says.push(Said {
                seat: self.seat(&seat)?.id,
                declared: declared.unsigned_abs(),
                words: words.remove(&seat),
                attempt,
                began: began.remove(&seat).unwrap_or_default(),
                standing,
                clarification: asked.map(|asked| Clarification { asked, answer }),
                check: check.into_check()?,
            });
        }
        Ok(says)
    }

    /// Every check called in the scene, by the beat and the seat of the attempt it was
    /// called on, with its roll once made.
    pub fn checks(&self) -> Result<HashMap<(u64, String), Check>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT beat, seat, difficulty, risk, first_die, second_die
             FROM says WHERE difficulty IS NOT NULL",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                checked(row, 2)?,
            ))
        })?;
        let mut checks = HashMap::new();
        for row in rows {
            let (beat, seat, check) = row?;
            if let Some(check) = check.into_check()? {
                checks.insert((beat.unsigned_abs(), seat), check);
            }
        }
        Ok(checks)
    }

    /// The seats the owner has handed over, each with the credential of its current
    /// controller epoch.
    pub fn handed_over(&self) -> Result<Vec<HandedOver>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT seat, credential, client, epoch FROM controls
             WHERE credential IS NOT NULL ORDER BY seat",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;
        let mut handed = Vec::new();
        for row in rows {
            let (seat, credential, client, epoch) = row?;
            let seat = self.seat(&seat)?;
            handed.push(HandedOver {
                seat: seat.id,
                pc: seat.name,
                role: Role::of(seat.id, self.scene),
                credential,
                // A client this table no longer knows plays nothing.
                client: client.as_deref().and_then(Client::named),
                epoch: epoch.unsigned_abs(),
            });
        }
        Ok(handed)
    }

    /// The control `credential` grants, while its epoch is its seat's current one.
    pub fn control(&self, credential: &str) -> Result<Option<Control>, StoreError> {
        let row = self
            .connection
            .query_row(
                "SELECT seat, role, client, epoch FROM controls WHERE credential = ?1",
                [credential],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                },
            )
            .optional()?;
        row.map(|(seat, role, client, epoch)| {
            Ok(Control {
                seat: self.seat(&seat)?.id,
                role,
                client: client.as_deref().and_then(Client::named),
                epoch: epoch.unsigned_abs(),
            })
        })
        .transpose()
    }

    /// The current control of `seat`.
    pub fn control_of(&self, seat: &str) -> Result<Control, StoreError> {
        let (role, client, epoch) = self.connection.query_row(
            "SELECT role, client, epoch FROM controls WHERE seat = ?1",
            [seat],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )?;
        Ok(Control {
            seat: self.seat(seat)?.id,
            role,
            client: client.as_deref().and_then(Client::named),
            epoch: epoch.unsigned_abs(),
        })
    }

    /// Start a new controller epoch for `seat`, held by whoever presents `credential` and
    /// played by `client`, if one is chosen.
    pub fn hand_over(
        &mut self,
        seat: &str,
        credential: &str,
        client: Option<Client>,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE controls SET epoch = epoch + 1, credential = ?2, client = ?3 WHERE seat = ?1",
            params![seat, credential, client.map(Client::name)],
        )?;
        Ok(())
    }

    /// Start a new controller epoch for `seat`, held by the owner: no credential holds it.
    pub fn take_back(&mut self, seat: &str) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE controls SET epoch = epoch + 1, credential = NULL, client = NULL
             WHERE seat = ?1",
            [seat],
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
            let kind = (event.kind != Kind::Said).then(|| event.kind.name());
            transaction.execute(
                "INSERT INTO events
                 (speaker, audience, text, kind, beat, npc, resolves, question, reply, place,
                  heard_from, whispers_to, others)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    event.speaker,
                    event.audience.join(","),
                    event.text,
                    kind,
                    event.beat.map(stored),
                    event.npc,
                    event.resolves,
                    event.question.map(stored),
                    event.reply.map(Reply::name),
                    event.place,
                    event.heard_from,
                    event.whispers_to,
                    (!event.others.is_empty()).then(|| event.others.join(","))
                ],
            )?;
        }
        if let Some(moved) = &change.beat {
            let beat = moved.beat;
            transaction.execute(
                "UPDATE beat SET revision = ?1, number = ?2, stage = ?3",
                params![
                    stored(beat.revision),
                    stored(beat.number),
                    beat.stage.name()
                ],
            )?;
            for (at, said) in &moved.says {
                let state = match (&said.attempt, said.standing) {
                    (None, _) => PASSED,
                    (Some(_), Standing::Declared) => DECLARED,
                    (Some(_), Standing::Resolved) => RESOLVED,
                    (Some(_), Standing::Withdrawn) => WITHDRAWN,
                };
                let clarification = said.clarification.as_ref();
                let check = said.check.as_ref();
                let dice = check.and_then(|check| check.roll.as_ref().map(|roll| roll.dice));
                transaction.execute(
                    "INSERT OR REPLACE INTO says
                         (beat, seat, declared, attempt, hidden, state, asked, answer,
                          difficulty, risk, first_die, second_die)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        stored(*at),
                        said.seat,
                        stored(said.declared),
                        said.attempt.as_ref().and_then(|it| it.visible.as_ref()),
                        said.attempt.as_ref().and_then(|it| it.hidden.as_ref()),
                        state,
                        clarification.map(|clarification| &clarification.asked),
                        clarification.and_then(|clarification| clarification.answer.as_ref()),
                        check.map(|check| check.difficulty.name()),
                        check.map(|check| &check.risk),
                        dice.map(|dice| dice[0]),
                        dice.map(|dice| dice[1])
                    ],
                )?;
            }
            for question in &moved.questions {
                // Each question is between its player and the GM, which is what `alone` says.
                // One asked before that was so keeps what its row says.
                transaction.execute(
                    "INSERT INTO questions
                     (number, beat, seat, alone, words, told, reply)
                     VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6)
                     ON CONFLICT (number) DO UPDATE SET reply = excluded.reply",
                    params![
                        stored(question.number),
                        stored(question.beat),
                        question.seat,
                        question.words,
                        stored(question.told),
                        question.reply.map(Reply::name)
                    ],
                )?;
            }
        }
        if let Some(open) = &change.open {
            let (phase, question, chosen) = match &open.phase {
                Phase::Pose => ("pose", None, None),
                Phase::Decide { question } => ("decide", question.as_deref(), None),
                Phase::Narrate { option } => ("narrate", None, Some(stored(*option))),
            };
            transaction.execute(
                "UPDATE decision SET revision = ?1, step = ?2, phase = ?3, question = ?4,
                 chosen = ?5",
                params![stored(open.revision), open.step, phase, question, chosen],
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
        let mut events = self.events()?;
        events.retain(|event| event.audience.iter().any(|member| member == seat));
        Ok(events)
    }

    /// Every event of the record, in order.
    pub fn events(&self) -> Result<Vec<Event>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT speaker, audience, text, kind, beat, npc, resolves, question, reply, place,
                    heard_from, whispers_to, others
             FROM events ORDER BY seq",
        )?;
        let events = statement.query_map([], |row| {
            let audience: String = row.get(1)?;
            Ok((
                Event {
                    speaker: row.get(0)?,
                    audience: audience.split(',').map(str::to_owned).collect(),
                    text: row.get(2)?,
                    kind: Kind::Said,
                    beat: row.get::<_, Option<i64>>(4)?.map(i64::unsigned_abs),
                    npc: row.get(5)?,
                    resolves: row.get(6)?,
                    question: row.get::<_, Option<i64>>(7)?.map(i64::unsigned_abs),
                    reply: None,
                    place: row.get(9)?,
                    heard_from: row.get(10)?,
                    whispers_to: row.get(11)?,
                    others: row
                        .get::<_, Option<String>>(12)?
                        .map(|others| others.split(',').map(str::to_owned).collect())
                        .unwrap_or_default(),
                },
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(8)?,
            ))
        })?;
        let mut record = Vec::new();
        for event in events {
            let (mut event, kind, reply) = event?;
            if let Some(reply) = reply {
                event.reply = Some(Reply::named(&reply).ok_or_else(|| {
                    StoreError(format!(
                        "the store's answer kind {reply} is not one this table knows"
                    ))
                })?);
            }
            if let Some(kind) = kind {
                event.kind = Kind::named(&kind).ok_or_else(|| {
                    StoreError(format!(
                        "the store's event kind {kind} is not one this table knows"
                    ))
                })?;
            }
            record.push(event);
        }
        Ok(record)
    }
}

/// A new store: nothing has happened, and the GM is to pose the first decision or to
/// open the first beat.
fn start(transaction: &Transaction, scene: &Scene) -> Result<(), StoreError> {
    free_play_tables(transaction)?;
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
             role TEXT NOT NULL,
             epoch INTEGER NOT NULL,
             credential TEXT,
             client TEXT
         );",
    )?;
    transaction.execute(
        "INSERT INTO meta (key, value) VALUES ('schema', ?1), ('scene', ?2)",
        params![SCHEMA, scene.id],
    )?;
    match scene.first() {
        Some(first) => transaction.execute(
            "INSERT INTO decision (id, revision, step, phase) VALUES (1, 0, ?1, 'pose')",
            params![first],
        )?,
        None => {
            let first = Beat::first();
            transaction.execute(
                "INSERT INTO beat (id, revision, number, stage, opened) VALUES (1, ?1, ?2, ?3, 0)",
                params![
                    stored(first.revision),
                    stored(first.number),
                    first.stage.name()
                ],
            )?
        }
    };
    for seat in scene.seats() {
        transaction.execute(
            "INSERT INTO controls (seat, role, epoch, credential) VALUES (?1, ?2, 0, NULL)",
            params![seat.id, if seat.id == GM { GM } else { PC }],
        )?;
    }
    Ok(())
}

/// Seats the scene has gained since the store began, as Maren's was: each is the owner's,
/// and its PC was at the table all along, so it heard what everyone heard.
fn gained(transaction: &Transaction, scene: &Scene) -> Result<(), StoreError> {
    let mut statement = transaction.prepare("SELECT seat FROM controls")?;
    let known = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<String>, _>>()?;
    drop(statement);
    for seat in scene
        .seats()
        .filter(|seat| !known.contains(&seat.id.to_owned()))
    {
        transaction.execute(
            "INSERT INTO controls (seat, role, epoch, credential) VALUES (?1, ?2, 0, NULL)",
            params![seat.id, if seat.id == GM { GM } else { PC }],
        )?;
        let mut statement = transaction.prepare("SELECT seq, audience FROM events")?;
        let heard_by_all = statement
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?
            .filter_map(|row| match row {
                Ok((seq, audience)) => {
                    let audience: Vec<&str> = audience.split(',').collect();
                    known
                        .iter()
                        .all(|seat| audience.contains(&seat.as_str()))
                        .then_some(Ok(seq))
                }
                Err(error) => Some(Err(error)),
            })
            .collect::<Result<Vec<i64>, _>>()?;
        drop(statement);
        for seq in heard_by_all {
            transaction.execute(
                "UPDATE events SET audience = audience || ',' || ?1 WHERE seq = ?2",
                params![seat.id, seq],
            )?;
        }
    }
    Ok(())
}

/// How the store records a say: a pass, an attempt the GM has yet to resolve, one it
/// resolved, or one its player withdrew.
const PASSED: &str = "passed";
const DECLARED: &str = "declared";
const RESOLVED: &str = "resolved";
const WITHDRAWN: &str = "withdrawn";

/// A check as a row of `says` holds it, from its column `at` on: how hard, what is at
/// risk, and the two dice once rolled.
struct Checked {
    difficulty: Option<String>,
    risk: Option<String>,
    dice: (Option<u8>, Option<u8>),
}

/// The check in the columns of `row` from `at` on.
fn checked(row: &rusqlite::Row, at: usize) -> rusqlite::Result<Checked> {
    Ok(Checked {
        difficulty: row.get(at)?,
        risk: row.get(at + 1)?,
        dice: (row.get(at + 2)?, row.get(at + 3)?),
    })
}

impl Checked {
    /// The check, if one was called, or why the store's record of it cannot be read.
    fn into_check(self) -> Result<Option<Check>, StoreError> {
        let Some(difficulty) = self.difficulty else {
            return Ok(None);
        };
        let called = Difficulty::named(&difficulty)
            .map(|difficulty| Check::called(difficulty, self.risk.unwrap_or_default()))
            .ok_or_else(|| {
                StoreError(format!(
                    "the store's check difficulty {difficulty} is not one this table knows"
                ))
            })?;
        Ok(Some(match self.dice {
            (Some(first), Some(second)) => called.rolled([first, second]),
            _ => called,
        }))
    }
}

/// The tables a scene of free play keeps its beat, says and questions in: one row for the
/// beat the table holds; one for each say in each beat, with the visible part of its attempt in
/// `attempt` and the hidden part in `hidden`, the GM's clarification of it and the player's
/// answer, and the check called on it with its dice; and one for
/// each question asked, with the kind of its answer once the GM answers. Nothing reads the
/// beat's `opened` since #209: the record says which beat opened last. The column stays, so
/// that a table kept before opens as it is.
fn free_play_tables(transaction: &Transaction) -> Result<(), StoreError> {
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS beat (
             id INTEGER PRIMARY KEY CHECK (id = 1),
             revision INTEGER NOT NULL,
             number INTEGER NOT NULL,
             stage TEXT NOT NULL,
             opened INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS says (
             beat INTEGER NOT NULL,
             seat TEXT NOT NULL,
             declared INTEGER NOT NULL,
             attempt TEXT,
             hidden TEXT,
             state TEXT NOT NULL,
             asked TEXT,
             answer TEXT,
             difficulty TEXT,
             risk TEXT,
             first_die INTEGER,
             second_die INTEGER,
             PRIMARY KEY (beat, seat)
         );
         CREATE TABLE IF NOT EXISTS questions (
             number INTEGER PRIMARY KEY,
             beat INTEGER NOT NULL,
             seat TEXT NOT NULL,
             alone INTEGER NOT NULL,
             words TEXT NOT NULL,
             told INTEGER NOT NULL,
             reply TEXT
         );",
    )?;
    Ok(())
}

/// A store from before free play, or from before places: its events gain what free play now
/// records of each, and it gains the tables of the beat, which a prepared scene never fills.
/// What it has of them already it keeps: no entry gains a place, none changes readers, and an
/// attempt is one that others saw, with no hidden part.
fn before_places(transaction: &Transaction) -> Result<(), StoreError> {
    free_play_tables(transaction)?;
    let events = [
        ("kind", "TEXT"),
        ("beat", "INTEGER"),
        ("npc", "TEXT"),
        ("resolves", "TEXT"),
        ("question", "INTEGER"),
        ("reply", "TEXT"),
        ("place", "TEXT"),
        ("heard_from", "TEXT"),
        ("whispers_to", "TEXT"),
        ("others", "TEXT"),
    ];
    gains(transaction, "events", &events)?;
    gains(transaction, "says", &[("hidden", "TEXT")])
}

/// The table `table` gains each of `columns` it lacks, by name and type.
fn gains(
    transaction: &Transaction,
    table: &str,
    columns: &[(&str, &str)],
) -> Result<(), StoreError> {
    let mut statement = transaction.prepare("SELECT name FROM pragma_table_info(?1)")?;
    let known = statement
        .query_map([table], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<String>, _>>()?;
    drop(statement);
    for (column, kind) in columns {
        if !known.iter().any(|known| known == column) {
            transaction
                .execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind};"))?;
        }
    }
    Ok(())
}

/// A store from before the GM heard what one PC tells another (owner decision,
/// 2026-12-12): the GM's seat hears each confidence already told, and the answer recorded
/// for it, which a retry gets again, says so.
fn the_gm_hears_confidences(transaction: &Transaction) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE events SET audience = audience || ',' || ?1
         WHERE speaker IS NOT NULL AND ',' || audience || ',' NOT LIKE '%,' || ?1 || ',%'",
        params![GM],
    )?;
    transaction.execute(
        "UPDATE requests
         SET answer = 'Heard privately by ' || substr(answer, 10, length(answer) - 16)
             || ' and ' || ?1 || '.'
         WHERE answer LIKE 'Heard by % alone.'",
        params![crate::scene::GM_NAME],
    )?;
    Ok(())
}

/// A store from before the GM had a seat: the scene's own narration had framed it, and
/// its open decision was a PC's, with the question the scene prepared. The GM is given a
/// seat that heard everything so far.
fn before_the_gm(transaction: &Transaction) -> Result<(), StoreError> {
    transaction.execute_batch(
        "ALTER TABLE decision ADD COLUMN phase TEXT NOT NULL DEFAULT 'decide';
         ALTER TABLE decision ADD COLUMN question TEXT;
         ALTER TABLE decision ADD COLUMN chosen INTEGER;
         ALTER TABLE controls ADD COLUMN client TEXT;
         UPDATE events SET audience = audience || ',gm';",
    )?;
    transaction.execute(
        "INSERT INTO controls (seat, role, epoch, credential) VALUES (?1, ?1, 0, NULL)",
        params![GM],
    )?;
    Ok(())
}
