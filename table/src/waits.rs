//! The owner's diagnostics of the seats' waits and calls, for the live wait trials.
//!
//! While the table runs, it can keep one line for every request a seat's session sends
//! it: which seat and client, when it was asked and answered, whether the seat had
//! anything to act on, and how it ended. For a wait the table held, that is when the wait
//! started and ended and what ended it: what reached the seat and whose move it was, or
//! that the client stopped waiting or ended. In a prepared scene, it also counts the lines
//! that reached the seat while the wait was held without waking it, because the seat had
//! had its say. Calls made while the seat had nothing to act on are what an idle session
//! costs, as far as the table can see. Words the table accepts from a seat are play, never
//! idle; a refused call is counted, and so are words not said because the seat had had its
//! say.
//!
//! **Sanitized.** A line holds seats, clients, request names, times and counts, and in free
//! play the last beat to open, the PCs whose say it still waited for, and whether a
//! PC's wait was for the answer to its own question while its say was owed. It holds no
//! words of the fiction, no credential and no session identity: sessions are numbered in
//! the order they first called. A request's name, and the wait it woke, can show that
//! one PC told another something privately, never what.
//!
//! **What the table cannot see.** Only tool calls reach it. A model turn that calls no
//! tool, a client's own background requests, retries inside the client, and the
//! provider's metering are not in these lines. A tool call the seat's MCP server refuses
//! itself, as one missing an argument, never reaches the table either.

use crate::admission::Client;
use crate::clock::Clock;
use crate::render::count;
use crate::table::{Answer, LATER, LEFT, SUPERSEDED};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// One request a seat's session sent the table, and how it ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    pub seat: String,
    /// The client the owner chose for the seat, if one was named.
    pub client: Option<Client>,
    /// The seat's controller epoch.
    pub epoch: u64,
    /// The session, numbered in the order sessions first called this running table.
    pub session: u64,
    pub op: Op,
    /// When the table received it and when it answered, in milliseconds since the Unix
    /// epoch.
    pub asked: u64,
    pub answered: u64,
    /// Whether the session had been shown its seat before it asked.
    pub looked: bool,
    /// Whether the seat had a response to make when it asked.
    pub owed: bool,
    /// How many lines the seat had heard that the session had not been shown.
    pub unseen: usize,
    /// Whether the table held it, rather than answering it as it arrived.
    pub held: bool,
    /// The answer's status, or why there was none: `hung up` when the client stopped
    /// waiting, `dropped` when the table let it go unanswered.
    pub outcome: String,
    /// For a held wait answered because something reached its seat: whose move it was.
    pub woken_by: Option<Cause>,
    /// How many new lines a wait's answer told.
    pub new: usize,
    /// The seat's open decision the answer showed, if any.
    pub decision: Option<u64>,
    /// Whether the scene had ended when the table received it.
    #[serde(default)]
    pub ended: bool,
    /// For a held wait: how many lines reached its seat while it was held without waking
    /// it, because the seat had had its say.
    #[serde(default)]
    pub withheld: usize,
    /// In free play, the last beat the GM had opened when the table answered the call with its
    /// seat's view. None when the answer held no view. Kept before #209, it was read from the
    /// view, which showed every seat the beat's stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<u64>,
    /// In free play, the PCs whose say that beat still waited for then, by name. A player's
    /// own answer never holds all of them: the table knows them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub says_owed: Vec<String>,
    /// Whether the answer showed a beat these diagnostics could not read, in calls kept before
    /// #209, when they read it from there: then neither the beat nor whose say it waited for
    /// is known, and the owner's report says so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
    /// In free play, whether this was a wait of a PC that owed its say and had asked the GM
    /// a question still unanswered: the table holds such a wait for that answer, where it
    /// answers a wait for nothing but the say at once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub for_its_answer: bool,
}

/// The outcomes a call is kept with that the table's own statuses do not name.
mod outcome {
    /// The table held a wait and answered it because something reached its seat.
    pub const WOKEN: &str = "woken";
    /// The table answered a wait at once, as its seat owed a response.
    pub const YOURS: &str = "yours";
    pub const REFUSED: &str = "refused";
    /// Refused, as the seat had been handed to a new controller.
    pub const SUPERSEDED: &str = "superseded";
    /// Refused, as the session had left its seat, or a held wait ended as it left.
    pub const LEFT: &str = "left";
    /// The client stopped waiting.
    pub const HUNG_UP: &str = "hung up";
    /// The table let the request go unanswered.
    pub const DROPPED: &str = "dropped";
}

impl Call {
    /// Whether the table held this wait and answered it because something reached its seat.
    pub fn woken(&self) -> bool {
        self.op == Op::Wait && self.held && self.outcome == outcome::WOKEN
    }

    /// Whether this was a wait the table answered at once, as its seat owed a response.
    pub fn waited_owing(&self) -> bool {
        self.op == Op::Wait && self.outcome == outcome::YOURS
    }

    /// Whether the call is the seat's client ending: its MCP server left the seat. That is
    /// no request of a model's, so it is never refused and never idle, though the table
    /// answers it `left`.
    pub fn client_ended(&self) -> bool {
        self.op == Op::Leave
    }

    /// Whether the table refused the call, with why in the owner's words. A wait it held
    /// until the session left its seat was not refused: its client ended while it waited.
    pub fn refusal(&self) -> Option<&'static str> {
        if self.client_ended() || (self.held && self.outcome == outcome::LEFT) {
            return None;
        }
        match self.outcome.as_str() {
            outcome::REFUSED => Some("refused"),
            outcome::SUPERSEDED => Some("refused, as the seat had a new controller"),
            outcome::LEFT => Some("refused, as its session had left the seat"),
            _ => None,
        }
    }

    /// Whether the session asked during play with nothing to act on: it had seen its
    /// seat, nothing new had reached it, and nothing needed its response. Words the table
    /// accepted, a PC's in character or the GM's narration, are play, never idle. A refused
    /// call is idle like any other, such as a choice on a stale decision. Words not said
    /// because the seat had had its say are always idle: the call did nothing, and what
    /// the seat had not seen was not its to answer yet. A client's ending
    /// ([`Call::client_ended`]) is never idle. A call after the scene ended is counted
    /// apart, by [`Call::after_end`].
    pub fn idle(&self) -> bool {
        !self.ended && (self.not_said() || self.nothing_to_act_on())
    }

    /// Whether the call was words the table did not say, because the seat had had its say.
    pub fn not_said(&self) -> bool {
        self.outcome == LATER
    }

    /// Whether the session asked after the scene had ended, with nothing new to see. The
    /// table tells every seat at the end that there is nothing more to wait for. One such
    /// call, the one that reads that, is expected of a client; any more are the client not
    /// stopping, which the report flags, not what waiting during play costs.
    pub fn after_end(&self) -> bool {
        self.ended && self.nothing_to_act_on()
    }

    fn nothing_to_act_on(&self) -> bool {
        let play = matches!(self.op, Op::Speak | Op::Confide) && self.outcome == "accepted";
        !self.client_ended() && !play && self.looked && !self.owed && self.unseen == 0
    }

    /// How long the table took to answer, in milliseconds.
    pub fn lasted(&self) -> u64 {
        self.answered.saturating_sub(self.asked)
    }
}

/// A request a seat's session sent the table, named in the diagnostics as it is in the
/// request line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    /// `get_context`.
    Context,
    /// `read_dossier`.
    Dossier,
    /// `wait_for_event`.
    Wait,
    /// The seat's MCP server left: its client ended.
    Leave,
    /// `speak`, or the GM's `narrate`.
    Speak,
    /// `speak` to one companion.
    Confide,
    /// `choose_option`.
    Choose,
    /// `pose_choice`.
    Pose,
    /// `narrate_outcome`.
    Outcome,
    /// A PC's `say` in free play.
    Say,
    /// The GM's `open_beat`.
    OpenBeat,
    /// The GM's `narrate_outcome` in free play.
    Resolve,
    /// A PC's `ask_gm`.
    Ask,
    /// The GM's `answer_question`.
    AnswerQuestion,
    /// The GM's `ask_about_attempt`.
    AskAboutAttempt,
    /// A PC's `answer_gm`.
    AnswerGm,
    /// A PC's `withdraw_attempt`.
    WithdrawAttempt,
    /// The GM's `call_check`.
    CallCheck,
    /// A PC's `roll_dice`.
    RollDice,
}

impl Op {
    /// The name the request line gives it.
    fn name(self) -> &'static str {
        match self {
            Self::Context => "context",
            Self::Dossier => "dossier",
            Self::Wait => "wait",
            Self::Leave => "leave",
            Self::Speak => "speak",
            Self::Confide => "confide",
            Self::Choose => "choose",
            Self::Pose => "pose",
            Self::Outcome => "outcome",
            Self::Say => "say",
            Self::OpenBeat => "open_beat",
            Self::Resolve => "resolve",
            Self::Ask => "ask_gm",
            Self::AnswerQuestion => "answer_question",
            Self::AskAboutAttempt => "ask_about_attempt",
            Self::AnswerGm => "answer_gm",
            Self::WithdrawAttempt => "withdraw_attempt",
            Self::CallCheck => "call_check",
            Self::RollDice => "roll_dice",
        }
    }
}

/// Whose move reached a waiting seat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cause {
    /// The seat that moved.
    pub seat: String,
    /// `owner` at the console, `session` for an agent's, or `stand-in` for the scene's
    /// prepared words in the GM's place.
    pub by: String,
    /// A session's request.
    pub op: Option<Op>,
}

impl Cause {
    pub(crate) fn of(seat: &str, by: &str, op: Option<Op>) -> Self {
        Self {
            seat: seat.to_owned(),
            by: by.to_owned(),
            op,
        }
    }
}

/// Read the diagnostics the table kept at `path`.
pub fn read(path: &Path) -> Result<Vec<Call>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .enumerate()
        .map(|(number, line)| {
            serde_json::from_str(line).map_err(|_| {
                format!(
                    "line {} of {} is not one of the table's calls",
                    number + 1,
                    path.display()
                )
            })
        })
        .collect()
}

/// What the table knows of a request as it arrives.
pub(crate) struct Asked {
    pub seat: &'static str,
    pub client: Option<Client>,
    pub epoch: u64,
    pub identity: String,
    pub op: Op,
    pub looked: bool,
    pub owed: bool,
    /// For a wait: whether its PC owed its say and waited for the answer to a question of
    /// its own, in free play.
    pub for_its_answer: bool,
    pub unseen: usize,
    pub ended: bool,
}

/// Where the running table keeps its diagnostics, if it keeps them.
#[derive(Clone, Default)]
pub(crate) struct Log(Option<Arc<Mutex<Book>>>);

struct Book {
    file: File,
    /// Each session's number.
    sessions: HashMap<String, u64>,
    /// Whose move the table is answering now.
    cause: Option<Cause>,
    /// In free play, the last beat to open, 0 before the first, and the PCs whose say it
    /// waits for.
    stands: Option<(u64, Vec<String>)>,
    /// The request the table is receiving now, by its place in arrival order.
    receiving: Option<u64>,
    arrived: u64,
    /// For each session by its number, the lines that reached its held wait so far
    /// without waking it.
    withheld: HashMap<u64, usize>,
}

impl Log {
    /// Keep the diagnostics at `path`, after any kept there before. Only the owner can
    /// read them.
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = crate::private::append(path)?;
        Ok(Self(Some(Arc::new(Mutex::new(Book {
            file,
            sessions: HashMap::new(),
            cause: None,
            stands: None,
            receiving: None,
            arrived: 0,
            withheld: HashMap::new(),
        })))))
    }

    /// `count` lines in all have reached the held wait of the session `identity` without
    /// waking it, because its seat has had its say.
    pub fn withheld(&self, identity: &str, count: usize) {
        if let Some(book) = &self.0 {
            let mut book = book.lock().expect("Not poisoned");
            if let Some(&session) = book.sessions.get(identity) {
                book.withheld.insert(session, count);
            }
        }
    }

    /// Whether the table keeps its diagnostics.
    pub fn keeping(&self) -> bool {
        self.0.is_some()
    }

    /// The table is answering `cause`'s move now.
    pub fn cause(&self, cause: Cause) {
        if let Some(book) = &self.0 {
            book.lock().expect("Not poisoned").cause = Some(cause);
        }
    }

    /// In free play, `last` is the last beat to open now, 0 before the first, and it waits for
    /// the say of the PCs `owed`.
    pub fn stands(&self, last: u64, owed: Vec<String>) {
        if let Some(book) = &self.0 {
            book.lock().expect("Not poisoned").stands = Some((last, owed));
        }
    }

    /// A request has arrived: `reply`, which notes how and when it is answered.
    pub fn note(&self, asked: Asked, reply: Box<dyn Answer>, clock: &Clock) -> Box<dyn Answer> {
        let Some(book) = &self.0 else {
            return reply;
        };
        let (session, arrived) = {
            let mut book = book.lock().expect("Not poisoned");
            let next = book.sessions.len() as u64 + 1;
            let session = *book.sessions.entry(asked.identity).or_insert(next);
            book.arrived += 1;
            let arrived = book.arrived;
            book.receiving = Some(arrived);
            (session, arrived)
        };
        Box::new(Noted {
            reply: Some(reply),
            call: Call {
                seat: asked.seat.to_owned(),
                client: asked.client,
                epoch: asked.epoch,
                session,
                op: asked.op,
                asked: clock.unix_millis(),
                answered: 0,
                looked: asked.looked,
                owed: asked.owed,
                unseen: asked.unseen,
                held: false,
                outcome: String::new(),
                woken_by: None,
                new: 0,
                decision: None,
                ended: asked.ended,
                withheld: 0,
                beat: None,
                says_owed: Vec::new(),
                unread: false,
                for_its_answer: asked.for_its_answer,
            },
            arrived,
            book: book.clone(),
            clock: clock.clone(),
        })
    }

    /// The request that arrived last has been received: an answer from now on was held.
    pub fn received(&self) {
        if let Some(book) = &self.0 {
            book.lock().expect("Not poisoned").receiving = None;
        }
    }
}

/// A request's answer, noted in the diagnostics as it is sent or dropped.
struct Noted {
    reply: Option<Box<dyn Answer>>,
    call: Call,
    arrived: u64,
    book: Arc<Mutex<Book>>,
    clock: Clock,
}

impl Noted {
    fn finish(&mut self, answer: Option<&str>, hung_up: bool) {
        let mut book = self.book.lock().expect("Not poisoned");
        let call = &mut self.call;
        call.answered = self.clock.unix_millis();
        call.held = book.receiving != Some(self.arrived);
        if call.op == Op::Wait {
            call.withheld = book.withheld.remove(&call.session).unwrap_or(0);
        }
        match answer.and_then(|line| serde_json::from_str::<Value>(line).ok()) {
            Some(answer) => {
                let status = answer["status"].as_str().unwrap_or("unknown");
                call.outcome = match (status, answer["reason"].as_str()) {
                    (outcome::REFUSED, Some(SUPERSEDED)) => outcome::SUPERSEDED,
                    (outcome::REFUSED, Some(LEFT)) => outcome::LEFT,
                    (status, _) => status,
                }
                .to_owned();
                call.decision = answer["view"]["pending"]["revision"].as_u64();
                if let (Some((last, owed)), false) = (&book.stands, answer["view"].is_null()) {
                    call.beat = Some((*last).max(1));
                    call.says_owed.clone_from(owed);
                }
                if status == outcome::WOKEN {
                    call.new = answer["new"].as_array().map_or(0, Vec::len);
                    if call.held {
                        call.woken_by = book.cause.clone();
                    }
                }
            }
            None if hung_up => call.outcome = outcome::HUNG_UP.to_owned(),
            None => call.outcome = outcome::DROPPED.to_owned(),
        }
        if let Ok(line) = serde_json::to_string(call) {
            // Diagnostics never stop play: a line that cannot be written is lost.
            let _ = writeln!(book.file, "{line}").and_then(|()| book.file.flush());
        }
    }
}

impl Answer for Noted {
    fn send(mut self: Box<Self>, line: String) {
        self.finish(Some(&line), false);
        if let Some(reply) = self.reply.take() {
            reply.send(line);
        }
    }

    fn hung_up(&self) -> bool {
        self.reply.as_ref().is_some_and(|reply| reply.hung_up())
    }
}

impl Drop for Noted {
    fn drop(&mut self) {
        if let Some(reply) = &self.reply {
            let hung_up = reply.hung_up();
            self.finish(None, hung_up);
        }
    }
}

/// What the lines cannot show, in words for the owner.
pub const UNSEEN: &str = "These lines cannot show a model turn that called no tool, the \
     client's own background requests and retries, a call its MCP server refused before it \
     reached the table, or what the provider metered. Look for those in the client's own \
     session record and on the account's usage page.";

/// The calls at the table kept in `store`, in words for the owner: by client, then seat, each
/// in the order it was asked, with what each wait cost. The store is only read.
pub fn report(store: &Path, calls: &[Call]) -> Result<String, String> {
    let prepared = crate::store::holds_prepared_scene(store)?;
    let mut groups: Vec<(Option<Client>, &str, Vec<&Call>)> = Vec::new();
    for call in calls {
        match groups
            .iter_mut()
            .find(|(client, seat, _)| *client == call.client && *seat == call.seat)
        {
            Some((_, _, group)) => group.push(call),
            None => groups.push((call.client, &call.seat, vec![call])),
        }
    }
    groups.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let mut out = String::from("The seats' waits and calls, by client and seat. Times are UTC.\n");
    for (client, seat, group) in groups {
        let client = client.map_or("No client named", Client::title);
        out.push_str(&format!("\n{client}, seat {seat}:\n"));
        let mut session = None;
        for call in &group {
            if session != Some((call.epoch, call.session)) {
                session = Some((call.epoch, call.session));
                out.push_str(&format!(
                    "  Controller {}, session {}:\n",
                    call.epoch, call.session
                ));
            }
            out.push_str(&format!("    {}\n", line(call)));
        }
        out.push_str(&summary(&group, prepared));
    }
    out.push('\n');
    out.push_str(UNSEEN);
    out.push('\n');
    Ok(out)
}

/// One call in words. An idle call that was not a held wait is marked `!`.
fn line(call: &Call) -> String {
    let tool = tool(call);
    let what = if call.held {
        let ended = match call.outcome.as_str() {
            outcome::WOKEN => {
                let mut told = vec![count(call.new, "new line")];
                if let Some(decision) = call.decision {
                    told.push(format!("decision {decision}"));
                }
                format!(
                    "woken by {}: {}",
                    cause(call.woken_by.as_ref()),
                    told.join(", ")
                )
            }
            outcome::HUNG_UP => "ended: the client stopped waiting".to_owned(),
            outcome::SUPERSEDED => "ended: the seat was handed to a new controller".to_owned(),
            outcome::LEFT => "ended: the session left its seat".to_owned(),
            "replaced" => "ended: a newer wait replaced it".to_owned(),
            "closed" => "ended: the table closed".to_owned(),
            outcome::DROPPED => "ended: the table let it go unanswered".to_owned(),
            other => format!("ended: {other}"),
        };
        let mut what = format!("{tool} held {}, {ended}", duration(call.lasted()));
        if call.withheld > 0 {
            what.push_str(&format!(
                "; before that, {} reached it without waking it, as it had had its say",
                count(call.withheld, "line")
            ));
        }
        what
    } else {
        let outcome = if call.not_said() {
            "not said, as it had had its say"
        } else {
            &call.outcome
        };
        let mut what = format!("{tool}, answered at once: {outcome}");
        if call.owed {
            what.push_str(", with a response to make");
        } else if call.unseen > 0 {
            what.push_str(&format!(", with {} unseen", count(call.unseen, "new line")));
        } else if call.after_end() {
            what.push_str(", after the scene ended");
        } else if call.idle() {
            what.push_str(", with nothing to act on");
        }
        what
    };
    let mark = if call.idle() && !call.held { "! " } else { "" };
    format!("{mark}{}  {what}", date(call.asked))
}

/// The shortest pause AC-08 asks a pending decision to survive, in milliseconds: the
/// report counts the waits woken after at least this long.
const LONG_WAIT: u64 = 30 * 60 * 1000;

/// The held waits, idle calls and calls after the scene ended of one client's seat. Only a
/// `prepared` scene has a floor, so only there can a seat have had its say: elsewhere no
/// line that woke nobody is counted, and to say there were none would be untrue.
fn summary(group: &[&Call], prepared: bool) -> String {
    let held: Vec<&&Call> = group
        .iter()
        .filter(|call| call.op == Op::Wait && call.held)
        .collect();
    let woken = held.iter().filter(|call| call.woken());
    let long = woken
        .clone()
        .filter(|call| call.lasted() >= LONG_WAIT)
        .count();
    let longest = held.iter().map(|call| call.lasted()).max();
    let idle: Vec<String> = group
        .iter()
        .filter(|call| call.idle() && !call.held)
        .map(|call| tool(call))
        .collect();
    let after: Vec<String> = group
        .iter()
        .filter(|call| call.after_end())
        .map(|call| tool(call))
        .collect();
    let mut out = format!(
        "  Waits held: {}; woken: {}; woken after {} or more: {long}",
        held.len(),
        woken.count(),
        minutes(LONG_WAIT)
    );
    if let Some(longest) = longest {
        out.push_str(&format!("; longest: {}", duration(longest)));
    }
    out.push_str(".\n");
    let withheld: usize = held.iter().map(|call| call.withheld).sum();
    let quieted = held.iter().filter(|call| call.withheld > 0).count();
    out.push_str(&match withheld {
        0 if !prepared => String::new(),
        0 => "  Lines that reached a held wait without waking it, as the seat had had its say: \
              none.\n"
            .to_owned(),
        _ => format!(
            "  Lines that reached a held wait without waking it, as the seat had had its say: \
             {withheld}, over {}.\n",
            count(quieted, "wait")
        ),
    });
    out.push_str(&counted("Idle calls besides held waits", &idle, None));
    out.push_str(&counted(
        "Calls after the scene ended",
        &after,
        (after.len() > 1).then_some("more than the one call that reads the ending"),
    ));
    out
}

/// A summary line: `label`, then how many `calls` and which, or none, and `flag` if any.
fn counted(label: &str, calls: &[String], flag: Option<&str>) -> String {
    let mut line = if calls.is_empty() {
        format!("  {label}: none")
    } else {
        format!("  {label}: {} ({})", calls.len(), calls.join(", "))
    };
    if let Some(flag) = flag {
        line.push_str(&format!("; {flag}"));
    }
    line + ".\n"
}

/// The tool a call came from.
pub(crate) fn tool(call: &Call) -> String {
    tool_of(call.op, call.seat == crate::scene::GM).to_owned()
}

/// The tool a request `op` comes from, for the GM's seat when `gm`.
pub(crate) fn tool_of(op: Op, gm: bool) -> &'static str {
    match op {
        Op::Context => "get_context",
        Op::Dossier => "read_dossier",
        Op::Wait => "wait_for_event",
        Op::Speak if gm => "narrate",
        Op::Speak => "speak",
        Op::Confide => "speak, to one companion",
        Op::Choose => "choose_option",
        Op::Pose => "pose_choice",
        Op::Outcome | Op::Resolve => "narrate_outcome",
        Op::Say => "say",
        Op::OpenBeat => "open_beat",
        Op::Ask => "ask_gm",
        Op::AnswerQuestion => "answer_question",
        Op::AskAboutAttempt => "ask_about_attempt",
        Op::AnswerGm => "answer_gm",
        Op::WithdrawAttempt => "withdraw_attempt",
        Op::CallCheck => "call_check",
        Op::RollDice => "roll_dice",
        Op::Leave => "(its MCP server left: the client ended)",
    }
}

fn cause(cause: Option<&Cause>) -> String {
    match cause {
        Some(Cause { seat, by, op }) => match by.as_str() {
            "owner" => format!("the owner as {seat}"),
            "stand-in" => "the scene's prepared words for the GM".to_owned(),
            _ => format!(
                "{seat}'s session{}",
                op.map_or(String::new(), |op| format!(" ({})", op.name()))
            ),
        },
        None => "something the table did not note".to_owned(),
    }
}

/// A whole number of minutes in words, such as `30 minutes`.
fn minutes(millis: u64) -> String {
    count((millis / 60_000) as usize, "minute")
}

/// A length of time in hours, minutes and seconds.
pub(crate) fn duration(millis: u64) -> String {
    let seconds = millis / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    match (hours, minutes) {
        (0, 0) => format!("{seconds}s"),
        (0, _) => format!("{minutes}m {seconds:02}s"),
        _ => format!("{hours}h {minutes:02}m {seconds:02}s"),
    }
}

/// A moment as a UTC date and time.
pub(crate) fn date(millis: u64) -> String {
    let seconds = millis / 1000;
    let (days, of_day) = (seconds / 86_400, seconds % 86_400);
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let shifted = days.cast_signed() + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60
    )
}

#[cfg(test)]
mod tests {
    use super::{Asked, Log, Op, minutes, read};
    use crate::clock::Clock;
    use serde_json::{Value, json};

    #[test]
    fn a_whole_number_of_minutes_reads_as_words() {
        assert_eq!(minutes(60_000), "1 minute");
        assert_eq!(minutes(30 * 60_000), "30 minutes");
    }

    /// What the diagnostics keep of one wait the table answered with `answer`, while the beat
    /// stands as `stands` says.
    fn kept(stands: Option<(u64, &[&str])>, answer: &Value) -> super::Call {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("waits.jsonl");
        let log = Log::open(&path).unwrap();
        if let Some((last, owed)) = stands {
            log.stands(last, owed.iter().map(|&pc| pc.to_owned()).collect());
        }
        let asked = Asked {
            seat: "garrow",
            client: None,
            epoch: 1,
            identity: "session".to_owned(),
            op: Op::Wait,
            looked: true,
            owed: false,
            for_its_answer: false,
            unseen: 0,
            ended: false,
        };
        let (sent, _answered) = std::sync::mpsc::channel();
        log.note(asked, Box::new(sent), &Clock::system())
            .send(answer.to_string());
        read(&path).unwrap().remove(0)
    }

    #[test]
    fn a_call_keeps_whose_say_the_beat_waits_for_though_its_answer_does_not_hold_it() {
        let owed = ["Garrow Teague", "Maren Esk"];
        let woken = json!({"status": "woken", "new": [], "view": {"beat": {"number": 2}}});

        let open = kept(Some((2, &owed)), &woken);
        let first = kept(Some((0, &[])), &woken);
        let no_view = kept(Some((2, &owed)), &json!({"status": "left"}));
        let prepared = kept(None, &woken);

        assert_eq!(open.beat, Some(2));
        assert_eq!(open.says_owed, owed);
        assert_eq!(first.beat, Some(1), "Before the first beat opens");
        for call in [&no_view, &prepared] {
            assert_eq!(call.beat, None);
            assert!(call.says_owed.is_empty());
        }
        assert!(
            [&open, &first, &no_view, &prepared]
                .iter()
                .all(|it| !it.unread)
        );
    }
}
