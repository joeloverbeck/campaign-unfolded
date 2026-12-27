//! The seat-bound MCP bridge: the tools one agent session uses to play one seat.
//!
//! The bridge speaks MCP's stdio transport to its client (newline-delimited JSON-RPC
//! 2.0) and sends the table one request line per tool call through a [`Gateway`]. It
//! holds the seat's credential, given when it is launched, and never a tool argument:
//! no tool names a seat. It joins the table on its first tool call, through the shared
//! seat registry, and presents the identity the registry gave on every later request,
//! joining again when a restarted table no longer knows it. The running table is reached
//! on its socket ([`Socket`]); the [`Launch`] file the table wrote names both.
//!
//! **Roles.** In a prepared scene, a PC's session gets the tools to speak and to choose;
//! the GM's gets the tools to narrate, to pose a decision and to narrate what follows it.
//! In a scene of free play, a PC's session gets the tools to have its say, to ask the GM
//! a question, to answer the GM's clarification of its attempt, to roll for a check called
//! on it and to withdraw the attempt; the GM's gets the tools to open a beat, to answer a
//! question, to ask a clarification of an attempt, to call a check on it and to resolve
//! it. All can read their seat and wait.
//! A seat is offered only the tools its role and scene can use; the table, not the list
//! of tools, decides what a seat may do.
//!
//! **Waiting.** `wait_for_event` is held on a thread of its own until the table answers,
//! so the session's other calls go on. An MCP cancellation of the call ends the wait: the
//! table sees its client hang up. At the end of the bridge's input the session leaves its
//! seat, and the table ends the wait with it.

use crate::scene::{GM, Scene};
use crate::table::{Entry, LATER, Table, View};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use unfolded_agent_players::client::{self, Unanswered};

/// The MCP revision answered when a client asks for one this bridge does not know.
const LATEST: &str = "2025-11-25";
const KNOWN: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

const PC_INSTRUCTIONS: &str = "You play one PC at a tabletop RPG table. Call get_context to see \
     your PC, who hears you, what your PC knows and what needs your response, with whatever is \
     written about your PC; read_dossier reads more of what is written. Speak in \
     character with speak; name one companion in its `to` to say it to them privately: the \
     other PCs do not hear it, but the GM hears it too. What your PC knows stays theirs \
     unless they choose to tell it. Answer a decision with \
     choose_option. One seat holds the floor at a time: the GM until it poses a decision, and \
     again from a choice until it tells what follows, and the PC whose decision is open until \
     they choose. The holder speaks and acts freely; every other seat says one line, then \
     waits for its line back. While the GM holds the floor, only its posing a decision or \
     telling what follows a choice gives the others their line back; its other narration \
     does not. While a PC decides, each of their lines gives one back to the seats that hear \
     it, and their choice gives one to every seat. So leave room: when the decision is not \
     yours, say one line at most, then wait. When nothing needs you, call wait_for_event: it \
     returns when something reaches your PC that you may answer.";

const GM_INSTRUCTIONS: &str = "You are the GM at a tabletop RPG table. Call get_context to see \
     the scene, your preparation and what needs your response. Narrate with narrate, pose the \
     open decision to its PC with pose_choice, and narrate what follows a choice with \
     narrate_outcome. The PCs' players choose what their PCs do. You hear what one PC tells \
     another privately; the other PCs do not, and the world's people know it only if the \
     fiction lets them. One seat holds the floor at a time: you until you pose a decision, and \
     again from a choice until you narrate what follows, and the PC whose decision is open \
     until they choose. The holder speaks and acts freely; every other seat says one line, \
     then waits for its line back. While you hold the floor, only pose_choice and \
     narrate_outcome give the PCs their line back; your narration does not. While a PC \
     decides, each of their lines gives one back to the seats that hear it, you among them, \
     and their choice gives one to every seat. So leave room: while a PC decides, answer each \
     of their lines with one line at most, then wait. When nothing needs you, call \
     wait_for_event: it returns when something reaches you that you may answer.";

/// What a session is told when the table stops answering: no call of its can do
/// anything until the table runs again, and it is asked to come back then.
const STOP: &str = "Your seat keeps its place. End your turn now, and do not call the table \
     again until you are asked to return to it.";

const FREE_PC_INSTRUCTIONS: &str = "You play one PC at a tabletop RPG table, in free play. \
     `get_context` shows your PC, the place they are in, who hears you, who is elsewhere, what \
     your PC knows, the beat and what needs your response; `read_dossier` reads more of what is \
     written about your PC. What your PC knows stays theirs unless they choose to tell it.\n\n\
     What you are given is what your PC perceives. Your companions know only what they \
     perceived or were told, as your PC does. When characters who were apart meet again, nobody \
     is brought up to date: what one of them missed, the others may tell. Who is with your PC, \
     and who is elsewhere, is what your PC believes. One who is elsewhere may be far away or \
     hidden near by.\n\n\
     Free play goes in beats. The GM opens each beat, and each PC then has one say in it, \
     wherever they are, in any order. Give your say whole with `say`: your PC's words, if any, \
     to everyone in the same place or in a whisper to one companion there, and then an attempt, \
     or a pass, which only the GM is told. The GM hears a whisper too, and anyone else there \
     sees that the two whisper, never what is said. A PC who attempts to leave is there until \
     the GM resolves it. A beat may open with nothing new \
     for your PC: go on from what they know. Nothing times out.\n\n\
     An attempt can have two parts. Its visible part, `attempt`, is what everyone there sees \
     your PC start to do. Its hidden part, `hidden`, such as an aim or something done on the \
     sly, only the GM is told, and nobody else learns that there was one. Give either, or both. \
     An attempt has not happened until the GM resolves it, in the order the beat's attempts \
     were declared. A later say may oppose an earlier attempt but cannot undo it; one declared \
     after your say is yours to answer in the next beat. When the GM asks your PC by name how \
     they meet what another's attempt brings on them, answer in your next say.\n\n\
     From a beat's opening until the next beat opens, before your say and after it, `ask_gm` \
     asks the GM a question out of character: what your PC perceives or knows, whether \
     something can be done and how hard it looks, or how a rule works. A question is not your \
     say and attempts nothing. You have three in each beat.\n\n\
     Before resolving your attempt, the GM may ask you one clarification: answer it with \
     `answer_gm`, which makes the attempt exact and adds no other. When the outcome is \
     uncertain, the GM may call a check instead, naming how hard the attempt is and what your \
     PC can tell is at risk: roll with `roll_dice`. At either, `withdraw_attempt` makes a \
     withdrawal: the attempt is not made, your words stand, and your PC attempts nothing else \
     in that beat. Nothing is withdrawn after the roll; otherwise what is said is said.\n\n\
     Your questions, the GM's clarification, checks, rolls and withdrawals, with every answer, \
     stay between you and the GM. Your companions learn of them only what your PC tells them \
     or what the GM narrates.\n\n\
     When nothing needs you, call `wait_for_event`: it returns when the next beat opens, when \
     the GM answers your question, asks about your attempt or calls a check on it, or when the \
     scene ends. From your say until something reaches your PC, the table tells you which \
     companions with you have had theirs and that it waits for the others, and nothing of how \
     far they or the GM have come.";

const FREE_GM_INSTRUCTIONS: &str = "You are the GM at a tabletop RPG table, in free play. \
     `get_context` shows the scene, your preparation, who is where, the beat and what needs \
     your response. \
     The PCs' players decide what their PCs say and attempt. You hear what one PC whispers to \
     another. Other PCs in their place are told that the two whisper, never what they say, and \
     the world's people know it only if the fiction lets them.\n\n\
     Every PC is in exactly one place: where characters can ordinarily see and hear each other. \
     You name the places. What you tell and who goes where is one list, in order, as you open a \
     beat and as you tell an outcome. Each passage, your narration or what one of the world's \
     people says, names whom it is for: a `place`, for everyone in it at that point of the \
     list, or in `to` one or more PCs. Between passages, `who` go to a place, `goes_to`, and a \
     new name makes a new place. So you can tell the landing that one of them walks off, have \
     them go, and then tell them what they find. Tell each passage to those who perceive it, \
     and to nobody else. Never tell a reader that something is kept from them, or that they \
     missed something. Give one of the world's people a name, in your words or as the \
     `speaker`, only once every reader of the passage knows that this is who it is. Until then \
     give what those readers perceive, such as \"A hoarse voice\" or \"The rider in red\". What \
     a PC says aloud reaches everyone in their place. A PC \
     who attempts to leave is there until you resolve it and say where they go.\n\n\
     Your preparation says what each PC senses beyond the ordinary, or short of it: judge by \
     that what each of them perceives. Tell one who sees in the dark what they see there, and \
     tell one whose senses are weaker nothing of what they would miss. Where nothing is \
     written, a PC's senses are ordinary.\n\n\
     Each player is shown who their PC believes is there. That follows what you tell of who goes \
     where, unless you say otherwise in the same list. To have PCs hide where they are, name \
     them in `who` and in `hides_from` those there who do not notice where they are; everyone \
     else there does. The list is empty when all of them do, or when nobody is there. Whoever \
     comes in later does not see them, unless somebody who does not hide was there and everyone \
     there noticed. With `goes_to`, name in `unnoticed_by` who misses a PC that does not hide: \
     those in the place left go on believing that the PC is there, and those in the place \
     reached do not see them come, but whoever comes there later does see them. So someone who \
     comes in secret also gets `hides_from`, after it in the same list, also when somebody \
     notices them at once. Name those left behind unaware in `unnoticed_by` too when a PC slips \
     away. When somebody would notice, name them in `who` and in `notice` whom they notice: \
     that a PC is there, or that one is gone. A PC who speaks aloud is known to everyone there. \
     `get_context` shows you who is mistaken. Never tell a PC of somebody they do not \
     know is there. Tell one in hiding what they perceive, not who has noticed them. When \
     somebody is there and is not shown an attempt, the table tells you: tell them what they \
     perceive of it. When a PC whispers to a companion who has gone, tell them what they \
     notice.\n\n\
     What only some of those there would notice goes to them by name in `to`: each is shown \
     that only they notice it, or while they hide, that not everyone there does. So tell the \
     place what everyone there perceives. A sound, a shout or a light can carry from another place \
     to those you judge it reaches. Say in `from` where they hear or see it from, in words that \
     fit what they know, such as \"up the bank\". Do so sparingly, so that it means something when \
     it comes. When they could make out a PC's words, name that PC as the `speaker` and quote what \
     they said, whole or in part, in the beat you resolve or the one just closed; describe the \
     sound when not. You never write words for a PC.\n\n\
     An attempt can have a visible part, which reaches everyone in the PC's place, and a hidden \
     part, which only you are told, or either alone. Never give a hidden part away: tell the \
     others what they would perceive of it, if anything, and never that there was one.\n\n\
     Free play goes in beats. Open each beat with `open_beat`. The first beat needs narration, \
     says which place each PC is in, together or apart, and tells each of them something. After \
     that, tell those who have something new to notice, and tell the others nothing. When no PC \
     has anything new to notice, open the beat without telling anything, also after a beat with \
     attempts, so that the PCs go on talking. Each PC then has one say, wherever they are: \
     their words, if any, and an attempt or a pass. Nothing times out.\n\n\
     A PC may ask you a question out of character from a beat's opening until the next beat \
     opens, also while you wait for a player's clarification or roll. Answer each with \
     `answer_question` before you do anything else: what the character can tell, that they \
     would have to try it, or that it cannot be done, and your words. Whatever they would have \
     to try is an attempt, which belongs in a say. While a beat is open, that is your only \
     act.\n\n\
     After the last say, answer any question still waiting, then resolve the attempts one at \
     a time, in the order they were declared; a later attempt that opposes an earlier one \
     does not undo it. Before resolving an attempt you may ask its player one clarification \
     with `ask_about_attempt`: what they are after, or how they go about it. Do not settle an \
     unclear attempt against the player without asking. Then tell what follows with \
     `narrate_outcome`: always tell the PC who made the attempt, and show those who saw it \
     begin what became of it, as they perceive it, in the place where it began. Told by name \
     what an attempt cost them, a PC is not shown whose attempt it was. When the outcome is \
     uncertain, first call a check with `call_check`: \
     how hard it is and what the PC can tell is at risk. The player then rolls or withdraws. \
     The table rolls the dice and shows you and that player the result, and you tell what \
     follows from it: you never roll or state dice. After a withdrawal the attempt is not \
     made; go on to the next. Correct a mistake of yours in an answer or in your next \
     narration.\n\n\
     A question, a clarification, a check, a roll, a withdrawal and a pass stay between you \
     and that player: no other player is told of them. When others saw a withdrawn attempt \
     begin, the table tells you who: tell them what they see of it the next time you narrate. \
     What you write to one player, an answer, a clarification you ask for or a check, holds no \
     more than their PC can tell: not where somebody is whom they neither see nor hear, nor what \
     somebody thinks beyond what shows.\n\n\
     When an attempt would bring a consequence on another PC, stop where that PC is affected \
     and ask them by name. Settle the consequence only after their next say. Where that PC \
     would not notice it, such as a picked pocket, asking would give it away: settle it without \
     asking, tell them nothing, and tell them when they would notice. Whatever they would feel \
     or notice, ask first.\n\n\
     When every attempt is resolved or withdrawn, open the next beat. When nothing needs you, \
     call `wait_for_event`: it returns when a question is asked, when the last say arrives, \
     when a player answers your clarification, rolls or withdraws, or when the scene ends.";

/// What a seat that has had its say is told to do instead of speaking.
const MEANWHILE: &str = "Call wait_for_event: it returns when you may speak again and something \
     new has reached you.";

/// Whom a seat plays, and in what kind of scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// A PC, in a prepared scene.
    #[default]
    Pc,
    /// The GM, in a prepared scene.
    Gm,
    /// A PC, in a scene of free play.
    FreePc,
    /// The GM, in a scene of free play.
    FreeGm,
}

impl Role {
    /// The role of the seat `seat` in `scene`.
    pub fn of(seat: &str, scene: &Scene) -> Self {
        match (seat == GM, scene.free()) {
            (false, false) => Self::Pc,
            (true, false) => Self::Gm,
            (false, true) => Self::FreePc,
            (true, true) => Self::FreeGm,
        }
    }

    /// Whether the seat is the GM's.
    pub fn gm(self) -> bool {
        matches!(self, Self::Gm | Self::FreeGm)
    }
}

/// How the bridge reaches the table: one request line in, one answer line out.
pub trait Gateway {
    fn ask(&mut self, line: &str) -> Result<String, String>;

    /// The running table's socket, on which a wait can be held. A table in this process
    /// cannot hold one.
    fn socket(&self) -> Option<PathBuf> {
        None
    }
}

/// The table in this process, which answers what it can at once.
impl Gateway for Table {
    fn ask(&mut self, line: &str) -> Result<String, String> {
        let (answer, answered) = std::sync::mpsc::channel();
        self.receive(line, answer);
        answered
            .try_recv()
            .map_err(|_| "the table holds that request".to_owned())
    }
}

/// The running table, reached on its socket. Each request is one connection, as
/// `unfolded-agent-players`' client makes it.
pub struct Socket(pub PathBuf);

impl Gateway for Socket {
    fn ask(&mut self, line: &str) -> Result<String, String> {
        ask_socket(&self.0, line, &AtomicBool::new(false))
    }

    fn socket(&self) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

/// Ask the table on `socket`, until `stop` is set.
fn ask_socket(socket: &Path, line: &str, stop: &AtomicBool) -> Result<String, String> {
    let answer = client::request(socket, line, || {
        if stop.load(Ordering::SeqCst) {
            Err("the wait was cancelled")
        } else {
            Ok(())
        }
    })
    .map_err(|unanswered| match unanswered {
        Unanswered::NotListening(_) => "it is not running".to_owned(),
        other => other.to_string(),
    })?;
    let mut line = Vec::new();
    answer
        .write_to(&mut line)
        .map_err(|error| error.to_string())?;
    String::from_utf8(line)
        .map(|line| line.trim_end().to_owned())
        .map_err(|_| "its answer was not text".to_owned())
}

/// What a seat's bridge is launched with: where the table listens, the credential of the
/// seat's controller epoch, whom the seat plays and the client chosen for it. The table
/// writes it, readable only by the owner, when it hands the seat over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Launch {
    pub socket: PathBuf,
    pub credential: String,
    #[serde(default)]
    pub role: Role,
    /// The PC's name, or the GM, for the owner's messages.
    #[serde(default)]
    pub seat: String,
    /// The client chosen to play the seat, if one was.
    #[serde(default)]
    pub client: Option<crate::admission::Client>,
    /// The seat's own folder for its client session, for this controller epoch.
    #[serde(default)]
    pub folder: Option<PathBuf>,
}

impl Launch {
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        serde_json::from_str(&text)
            .map_err(|_| format!("{} is not a seat's launch file", path.display()))
    }

    /// Write the file at `path`, readable only by the owner.
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string(self).expect("A launch is JSON");
        crate::private::write(path, &format!("{text}\n"))
    }
}

/// One seat's bridge.
pub struct Bridge {
    seat: Seat,
}

/// Leaves the seat of the bridge it came from, if its session holds one.
pub struct Leaving(Seat);

impl Leaving {
    /// The session leaves its seat: the owner is told it ended, and the next session may
    /// claim the seat.
    pub fn leave(&self, gateway: &mut impl Gateway) {
        self.0.leave(gateway);
    }
}

/// Where the session stands with the table.
enum Standing {
    /// It joins with its next request.
    Apart,
    /// It has joined, and the shared seat registry knows it by this identity.
    Joined(String),
    /// It has left its seat, as its client ended, and does not join again.
    Left,
}

/// What the bridge presents for its seat. Clones share where the session stands.
#[derive(Clone)]
struct Seat {
    credential: String,
    /// The client tool's own identifiers of its session, if it gives any.
    session: Option<String>,
    role: Role,
    /// Locked while the session joins or leaves, so that neither overtakes the other.
    standing: Arc<Mutex<Standing>>,
    /// How much of its seat's history the table has shown this session, as its last answer
    /// that said so told it: what the session tells a table that started again when it joins
    /// it again.
    shown: Arc<Mutex<Option<u64>>>,
}

impl Bridge {
    pub fn new(credential: String, session: Option<String>) -> Self {
        Self {
            seat: Seat {
                credential,
                session,
                role: Role::Pc,
                standing: Arc::new(Mutex::new(Standing::Apart)),
                shown: Arc::new(Mutex::new(None)),
            },
        }
    }

    /// The bridge for a seat that plays `role`.
    pub fn playing(mut self, role: Role) -> Self {
        self.seat.role = role;
        self
    }

    /// What leaves this session's seat from another thread, as when the client ends its
    /// tool server with a signal rather than by closing its input.
    pub fn leaving(&self) -> Leaving {
        Leaving(self.seat.clone())
    }

    /// Answer one JSON-RPC message: the answer's line, or `None` for a notification. A
    /// wait is answered at once in this form, as far as the gateway can answer it.
    pub fn handle(&mut self, message: &str, gateway: &mut impl Gateway) -> Option<String> {
        let message = match serde_json::from_str::<Value>(message) {
            Ok(message) => message,
            Err(_) => return Some(error(&Value::Null, -32700, "Parse error").to_string()),
        };
        self.answer(&message, gateway)
            .map(|answer| answer.to_string())
    }

    fn answer(&mut self, message: &Value, gateway: &mut impl Gateway) -> Option<Value> {
        let id = message.get("id")?.clone();
        let Some(method) = message["method"].as_str() else {
            if message.get("result").is_some() || message.get("error").is_some() {
                return None;
            }
            return Some(error(&id, -32600, "Invalid request"));
        };
        let params = &message["params"];
        Some(match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or(LATEST);
                let version = KNOWN.into_iter().find(|known| *known == asked);
                result(
                    &id,
                    json!({
                        "protocolVersion": version.unwrap_or(LATEST),
                        "capabilities": {"tools": {}},
                        "serverInfo": {
                            "name": "campaign-seat",
                            "version": env!("CARGO_PKG_VERSION"),
                        },
                        "instructions": instructions(self.seat.role),
                    }),
                )
            }
            "ping" => result(&id, json!({})),
            "tools/list" => result(&id, json!({"tools": tools(self.seat.role)})),
            "tools/call" => match self.call(params, gateway) {
                Some(called) => result(&id, called),
                None => error(
                    &id,
                    -32602,
                    &format!("Unknown tool: {}", params["name"].as_str().unwrap_or("")),
                ),
            },
            _ => error(&id, -32601, "Method not found"),
        })
    }

    /// The result of calling a tool, or `None` when this seat has no such tool.
    fn call(&mut self, params: &Value, gateway: &mut impl Gateway) -> Option<Value> {
        let arguments = &params["arguments"];
        let tool = params["name"].as_str()?;
        let request = request(self.seat.role, tool, arguments)?;
        let request = match request {
            Ok(request) => request,
            Err(missing) => return Some(tool_result(&missing, true)),
        };
        if tool == "wait_for_event" && gateway.socket().is_none() {
            return Some(tool_result(
                "Waiting needs the running table; this one cannot hold a wait.",
                true,
            ));
        }
        Some(match self.seat.ask(gateway, request) {
            Ok(answer) => rendered(&answer),
            Err(reason) => tool_result(&reason, true),
        })
    }
}

impl Seat {
    /// Send `request` as this session, joining the table first if it has not. A table
    /// that no longer knows the session, as after it restarted, is joined again with the
    /// seat's credential and asked once more, with the same key.
    fn ask(&self, gateway: &mut impl Gateway, mut request: Value) -> Result<Value, String> {
        let identity = self.join(gateway)?;
        request["identity"] = json!(identity);
        let mut answer = ask(gateway, &request)?;
        if answer["status"] == "unseated" {
            self.unseated(&identity);
            request["identity"] = json!(self.join(gateway)?);
            answer = ask(gateway, &request)?;
        }
        if let Some(shown) = answer["shown"].as_u64() {
            *self.shown.lock().expect("Not poisoned") = Some(shown);
        }
        Ok(answer)
    }

    /// The table no longer knows the session as `identity`: it is to join again, unless it
    /// has joined again since, or left.
    fn unseated(&self, identity: &str) {
        let mut standing = self.standing.lock().expect("Not poisoned");
        if matches!(&*standing, Standing::Joined(joined) if joined == identity) {
            *standing = Standing::Apart;
        }
    }

    /// The session leaves its seat, if it holds one, and does not join again: a request
    /// still on its way as its client ended must not take the seat back.
    fn leave(&self, gateway: &mut impl Gateway) {
        let mut standing = self.standing.lock().expect("Not poisoned");
        if let Standing::Joined(identity) = std::mem::replace(&mut *standing, Standing::Left) {
            let _ = gateway.ask(&json!({"op": "leave", "identity": identity}).to_string());
        }
    }

    /// This session's identity, joining the table first if it has not.
    fn join(&self, gateway: &mut impl Gateway) -> Result<String, String> {
        let mut standing = self.standing.lock().expect("Not poisoned");
        match &*standing {
            Standing::Joined(identity) => return Ok(identity.clone()),
            Standing::Left => return Err(crate::table::LEFT.to_owned()),
            Standing::Apart => {}
        }
        let shown = *self.shown.lock().expect("Not poisoned");
        let answer = ask(
            gateway,
            &json!({"op": "join", "credential": self.credential, "session": self.session,
                    "shown": shown}),
        )?;
        let identity = answer["identity"]
            .as_str()
            .filter(|_| answer["status"] == "joined")
            .ok_or_else(|| {
                answer["reason"]
                    .as_str()
                    .unwrap_or("The table refused this seat.")
                    .to_owned()
            })?;
        *standing = Standing::Joined(identity.to_owned());
        Ok(identity.to_owned())
    }
}

/// A wait in progress: the session's held request on the table's socket.
struct Held(Arc<AtomicBool>);

/// The table's socket, asked until a wait is cancelled.
struct Until {
    socket: PathBuf,
    stop: Arc<AtomicBool>,
}

impl Gateway for Until {
    fn ask(&mut self, line: &str) -> Result<String, String> {
        ask_socket(&self.socket, line, &self.stop)
    }

    fn socket(&self) -> Option<PathBuf> {
        Some(self.socket.clone())
    }
}

/// Serve MCP's stdio transport: one JSON-RPC message per line in, one per line out. A
/// wait is held on a thread of its own, so the session's other calls go on meanwhile.
pub fn serve(
    input: impl BufRead,
    output: impl Write + Send,
    bridge: &mut Bridge,
    gateway: &mut impl Gateway,
) -> io::Result<()> {
    let output = Mutex::new(output);
    let write = |answer: &Value| -> io::Result<()> {
        let mut output = output.lock().expect("Not poisoned");
        writeln!(output, "{answer}")?;
        output.flush()
    };
    let held: Mutex<HashMap<String, Held>> = Mutex::new(HashMap::new());
    std::thread::scope(|scope| {
        let read = (|| -> io::Result<()> {
            for line in input.lines() {
                let line = line?;
                if line.trim().is_empty() {
                    continue;
                }
                let Ok(message) = serde_json::from_str::<Value>(&line) else {
                    write(&error(&Value::Null, -32700, "Parse error"))?;
                    continue;
                };
                if message["method"] == "notifications/cancelled" {
                    let cancelled = message["params"]["requestId"].to_string();
                    if let Some(Held(stop)) = held.lock().expect("Not poisoned").remove(&cancelled)
                    {
                        stop.store(true, Ordering::SeqCst);
                    }
                    continue;
                }
                let waits = message["method"] == "tools/call"
                    && message["params"]["name"] == "wait_for_event"
                    && message.get("id").is_some();
                let socket = gateway.socket();
                if let (true, Some(socket)) = (waits, socket) {
                    let id = message["id"].clone();
                    let stop = Arc::new(AtomicBool::new(false));
                    held.lock()
                        .expect("Not poisoned")
                        .insert(id.to_string(), Held(stop.clone()));
                    let seat = bridge.seat.clone();
                    let (held, write) = (&held, &write);
                    scope.spawn(move || {
                        let mut until = Until {
                            socket,
                            stop: stop.clone(),
                        };
                        let request = json!({"op": "wait"});
                        let answer = match seat.ask(&mut until, request) {
                            Ok(answer) => rendered(&answer),
                            Err(reason) => tool_result(&reason, true),
                        };
                        // Nobody is answered once the request is cancelled or the client
                        // has closed the input: either takes the wait from those held.
                        let awaited = held.lock().expect("Not poisoned").remove(&id.to_string());
                        if awaited.is_some() {
                            let _ = write(&result(&id, answer));
                        }
                    });
                    continue;
                }
                if let Some(answer) = bridge.answer(&message, gateway) {
                    write(&answer)?;
                }
            }
            Ok(())
        })();
        // The client has gone: nobody reads what a held wait would tell, and the seat is
        // free for the session that plays it next. The session leaves before it lets go of
        // its waits, so that the table hears that the client ended, and not first that one
        // still open stopped waiting.
        let waits = std::mem::take(&mut *held.lock().expect("Not poisoned"));
        bridge.seat.leave(gateway);
        for Held(stop) in waits.into_values() {
            stop.store(true, Ordering::SeqCst);
        }
        read
    })
}

fn ask(gateway: &mut impl Gateway, request: &Value) -> Result<Value, String> {
    let line = gateway
        .ask(&request.to_string())
        .map_err(|reason| format!("The table cannot be reached: {reason}. {STOP}"))?;
    serde_json::from_str(&line).map_err(|_| "The table's answer was not understood.".to_owned())
}

/// The table's answer, as the tool's result.
fn rendered(answer: &Value) -> Value {
    let view = || serde_json::from_value::<View>(answer["view"].clone()).ok();
    match answer["status"].as_str() {
        Some("context" | "ended") => match view() {
            Some(view) => tool_result(&crate::render::view(&view), false),
            None => tool_result("The table's answer was not a view.", true),
        },
        Some("woken") => {
            let new = serde_json::from_value::<Vec<Entry>>(answer["new"].clone());
            match (view(), new) {
                (Some(view), Ok(new)) => tool_result(&crate::render::news(&new, &view), false),
                _ => tool_result("The table's answer was not a view.", true),
            }
        }
        Some("yours") => match view() {
            Some(view) => tool_result(
                &format!(
                    "The table is waiting for your response.\n\n{}",
                    crate::render::status(&view)
                ),
                false,
            ),
            None => tool_result("The table's answer was not a view.", true),
        },
        Some("replaced") => tool_result(answer["reason"].as_str().unwrap_or(""), false),
        Some("closed") => tool_result(
            &format!("{} {STOP}", answer["reason"].as_str().unwrap_or("")),
            false,
        ),
        Some("accepted") if answer.get("new").is_some() => {
            let text = answer["text"].as_str().unwrap_or("");
            match serde_json::from_value::<Vec<Entry>>(answer["new"].clone()) {
                Ok(new) if new.is_empty() => tool_result(text, false),
                Ok(new) => tool_result(
                    &format!("{text}\n\n{}", crate::render::news_before(&new)),
                    false,
                ),
                Err(_) => tool_result("The table's answer was not understood.", true),
            }
        }
        Some("accepted" | "dossier") => tool_result(answer["text"].as_str().unwrap_or(""), false),
        Some(LATER) => tool_result(
            &format!(
                "{} {MEANWHILE}",
                answer["reason"].as_str().unwrap_or("Not said yet.")
            ),
            false,
        ),
        _ => tool_result(answer["reason"].as_str().unwrap_or("Refused."), true),
    }
}

/// The table request a tool call makes, `None` for a tool this role does not have, or
/// what the call is missing.
///
/// A mutating call's key is the call itself at the revision it names, so the same call
/// again, from a retrying client, after a lost answer or from a restarted bridge, is the
/// same request: the table answers it with what it recorded first.
fn request(role: Role, tool: &str, arguments: &Value) -> Option<Result<Value, String>> {
    let decision = || {
        arguments["decision"].as_u64().ok_or(format!(
            "{tool} needs the decision number get_context shows."
        ))
    };
    let text = |name: &str| {
        arguments[name]
            .as_str()
            .map(|text| text.trim().to_owned())
            .ok_or(format!("{tool} needs your {name}."))
    };
    let said = || {
        let heard = arguments["heard"].as_u64().ok_or(format!(
            "{tool} needs your words and how many lines get_context says you have heard."
        ))?;
        let words = text("words")?;
        Ok(match arguments["to"].as_str().map(str::trim) {
            Some(_) if role == Role::Gm => {
                return Err("narrate tells everyone at the table; it takes no `to`.".to_owned());
            }
            Some(to) => json!({
                "op": "confide",
                "key": format!("confide/{heard}/{to}/{words}"),
                "heard": heard,
                "to": to,
                "words": words,
            }),
            _ => json!({
                "op": "speak",
                "key": format!("speak/{heard}/{words}"),
                "heard": heard,
                "words": words,
            }),
        })
    };
    let beat = || {
        arguments["beat"]
            .as_u64()
            .ok_or(format!("{tool} needs the beat number get_context shows."))
    };
    let parts = || {
        let parts = arguments["parts"].clone();
        serde_json::from_value::<Vec<crate::beats::Part>>(parts).map_err(|_| {
            format!(
                "{tool}'s parts are a list, in order. A passage has its words, whom it is for, \
                 a place or PCs in to, and for what a non-player character says, its \
                 speaker. A part without words has who, and one of goes_to, hides_from and \
                 notice; unnoticed_by goes with goes_to."
            )
        })
    };
    let optional = |name: &str| arguments[name].as_str().map(str::to_owned);
    Some(match (role, tool) {
        (_, "get_context") => Ok(json!({"op": "context"})),
        (_, "wait_for_event") => Ok(json!({"op": "wait"})),
        (Role::FreePc, "say") => beat().and_then(|beat| {
            let pass = match &arguments["pass"] {
                Value::Null => false,
                Value::Bool(pass) => *pass,
                _ => return Err("say's pass is true or false.".to_owned()),
            };
            Ok(json!({
                "op": "say",
                "key": format!("say/{arguments}"),
                "beat": beat,
                "words": optional("words"),
                "to": optional("to"),
                "attempt": optional("attempt"),
                "hidden": optional("hidden"),
                "pass": pass,
            }))
        }),
        (Role::FreePc, "ask_gm") => beat().and_then(|beat| {
            Ok(json!({
                "op": "ask",
                "key": format!("ask_gm/{arguments}"),
                "beat": beat,
                "words": text("words")?,
            }))
        }),
        (Role::FreeGm, "answer_question") => {
            let question = arguments["question"].as_u64().ok_or(
                "answer_question needs the number of the question get_context shows.".to_owned(),
            );
            let kind = arguments["kind"]
                .as_str()
                .and_then(crate::beats::Reply::named)
                .ok_or(
                    "answer_question's kind is can_tell, would_have_to_try or cannot_be_done."
                        .to_owned(),
                );
            question.and_then(|question| {
                Ok(json!({
                    "op": "answer_question",
                    "key": format!("answer_question/{arguments}"),
                    "question": question,
                    "kind": kind?.name(),
                    "words": text("words")?,
                }))
            })
        }
        (Role::FreeGm, "open_beat") => beat().and_then(|beat| {
            Ok(json!({
                "op": "open_beat",
                "key": format!("open_beat/{arguments}"),
                "beat": beat,
                "parts": parts()?,
            }))
        }),
        (Role::FreeGm, "ask_about_attempt") => beat().and_then(|beat| {
            Ok(json!({
                "op": "ask_about_attempt",
                "key": format!("ask_about_attempt/{arguments}"),
                "beat": beat,
                "pc": text("pc")?,
                "words": text("words")?,
            }))
        }),
        (Role::FreePc, "answer_gm") => beat().and_then(|beat| {
            Ok(json!({
                "op": "answer_gm",
                "key": format!("answer_gm/{arguments}"),
                "beat": beat,
                "words": text("words")?,
            }))
        }),
        (Role::FreePc, "withdraw_attempt") => beat().map(|beat| {
            json!({
                "op": "withdraw_attempt",
                "key": format!("withdraw_attempt/{arguments}"),
                "beat": beat,
            })
        }),
        (Role::FreeGm, "call_check") => beat().and_then(|beat| {
            Ok(json!({
                "op": "call_check",
                "key": format!("call_check/{arguments}"),
                "beat": beat,
                "pc": text("pc")?,
                "difficulty": optional("difficulty"),
                "risk": optional("risk"),
            }))
        }),
        (Role::FreePc, "roll_dice") => beat().map(|beat| {
            json!({
                "op": "roll_dice",
                "key": format!("roll_dice/{arguments}"),
                "beat": beat,
            })
        }),
        (Role::FreeGm, "narrate_outcome") => beat().and_then(|beat| {
            Ok(json!({
                "op": "resolve",
                "key": format!("narrate_outcome/{arguments}"),
                "beat": beat,
                "pc": text("pc")?,
                "parts": parts()?,
            }))
        }),
        (Role::Pc | Role::FreePc, "read_dossier") => match &arguments["section"] {
            Value::Null => Ok(json!({"op": "dossier"})),
            Value::String(section) => Ok(json!({"op": "dossier", "section": section})),
            _ => Err("read_dossier's section is a section's title.".to_owned()),
        },
        (Role::Pc, "speak") | (Role::Gm, "narrate") => said(),
        (Role::Pc, "choose_option") => match (decision(), arguments["option"].as_u64()) {
            (Ok(decision), Some(option)) => Ok(json!({
                "op": "choose",
                "key": format!("choose/{decision}/{option}"),
                "decision": decision,
                "option": option,
            })),
            _ => Err("choose_option needs the decision number and an option number.".to_owned()),
        },
        (Role::Gm, "pose_choice") => decision().and_then(|decision| {
            text("question").map(|question| {
                json!({
                    "op": "pose",
                    "key": format!("pose/{decision}/{question}"),
                    "decision": decision,
                    "question": question,
                })
            })
        }),
        (Role::Gm, "narrate_outcome") => decision().and_then(|decision| {
            text("words").map(|words| {
                json!({
                    "op": "outcome",
                    "key": format!("outcome/{decision}/{words}"),
                    "decision": decision,
                    "words": words,
                })
            })
        }),
        _ => return None,
    })
}

/// What a seat that plays `role` is told it does at the table.
pub fn instructions(role: Role) -> &'static str {
    match role {
        Role::Pc => PC_INSTRUCTIONS,
        Role::Gm => GM_INSTRUCTIONS,
        Role::FreePc => FREE_PC_INSTRUCTIONS,
        Role::FreeGm => FREE_GM_INSTRUCTIONS,
    }
}

/// The words a seat that plays `role` is told whatever happens at the table: its instructions,
/// what its tools say of themselves, and what it is told to do when it can't act.
pub(crate) fn stock(role: Role) -> Vec<String> {
    let mut stock = vec![
        instructions(role).to_owned(),
        STOP.to_owned(),
        MEANWHILE.to_owned(),
    ];
    crate::boundary::strings(&tools(role), &mut stock);
    stock
}

/// The names of the tools a seat that plays `role` has.
pub fn tool_names(role: Role) -> Vec<String> {
    tools(role)
        .as_array()
        .expect("A list")
        .iter()
        .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
        .collect()
}

fn tools(role: Role) -> Value {
    let get_context = json!({
        "name": "get_context",
        "description": match role {
            Role::Pc => "Your seat at the table: the PC you play, who hears you, what has \
                         happened in your hearing and the decision that needs your response.",
            Role::Gm => "Your seat at the table: everything that has happened, who hears you, \
                         what needs your response and your preparation for it.",
            Role::FreePc => "Your seat at the table: the PC you play, the place they are in, \
                             who hears you, who is elsewhere, what your PC has perceived, the \
                             last beat to open, which PCs with you have had their say in it \
                             and what needs your response.",
            Role::FreeGm => "Your seat at the table: everything that has happened, each place \
                             and who is in it, the beat and its stage, who has had their say, \
                             whose say is owed, the attempts in the order they were declared, \
                             what needs your response and your preparation.",
        },
        "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
    });
    let wait = json!({
        "name": "wait_for_event",
        "description": "Wait until something reaches you at the table: what others say or do \
                        in your hearing, or something that needs your response. Once you have \
                        had your say, others' words wake you only when your line is given \
                        back: while the GM holds the floor, when it poses a decision or tells \
                        what follows a choice; while a PC decides, when that PC speaks in your \
                        hearing or chooses. It returns what is new. It can take a long time; \
                        call it again after it returns.",
        "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
    });
    let words = |description: &str| {
        json!({
            "type": "object",
            "properties": {
                "words": {"type": "string", "description": description},
                "heard": {
                    "type": "integer",
                    "minimum": 0,
                    "description": "How many lines get_context says you have heard: what \
                                    your words follow. The same words again after the same \
                                    line are said once.",
                },
            },
            "required": ["words", "heard"],
            "additionalProperties": false,
        })
    };
    let decision = json!({
        "type": "integer",
        "minimum": 0,
        "description": "The decision number get_context shows.",
    });
    let mut spoken = words("What your PC says.");
    spoken["properties"]["to"] = json!({
        "type": "string",
        "description": "One companion's name, as get_context lists who hears you, to say \
                        this to them privately; the GM hears it too. Leave it out to say it \
                        to everyone who hears you.",
    });
    match role {
        Role::Pc => json!([
            get_context,
            {
                "name": "read_dossier",
                "description": "Read more of what is written about your PC: with no section, \
                                the titles of its sections; with one of those titles, that \
                                section.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "section": {"type": "string", "description": "A section's title, as read_dossier lists them."},
                    },
                    "additionalProperties": false,
                },
            },
            {
                "name": "speak",
                "description": "Say something in character. Everyone get_context lists as \
                                hearing you hears it, unless you name one companion in `to`: \
                                then only they hear it of the PCs, and the GM hears it too.",
                "inputSchema": spoken,
            },
            {
                "name": "choose_option",
                "description": "Answer the decision that needs your response with one of its \
                                numbered options.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "decision": decision,
                        "option": {"type": "integer", "minimum": 1, "description": "The option's number."},
                    },
                    "required": ["decision", "option"],
                    "additionalProperties": false,
                },
            },
            wait,
        ]),
        Role::Gm => json!([
            get_context,
            {
                "name": "narrate",
                "description": "Narrate to everyone at the table: the scene, what its people \
                                do and say.",
                "inputSchema": words("Your narration."),
            },
            {
                "name": "pose_choice",
                "description": "Pose the open decision to its PC, in your own words. Their \
                                player chooses from the options get_context lists.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "decision": decision,
                        "question": {"type": "string", "description": "The question you put to the PC."},
                    },
                    "required": ["decision", "question"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "narrate_outcome",
                "description": "Narrate what follows the choice a PC made, in your own words, \
                                as your preparation describes it.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "decision": decision,
                        "words": {"type": "string", "description": "What follows the choice."},
                    },
                    "required": ["decision", "words"],
                    "additionalProperties": false,
                },
            },
            wait,
        ]),
        Role::FreePc | Role::FreeGm => free_tools(role, get_context),
    }
}

/// The tools of a seat in a scene of free play, after `get_context`.
fn free_tools(role: Role, get_context: Value) -> Value {
    let wait = json!({
        "name": "wait_for_event",
        "description": match role {
            Role::FreeGm => "Wait until something needs you at the table: a question, the last \
                             say of a beat, the answer to your clarification, the roll for \
                             your check or the attempt's withdrawal, or the end of the scene. \
                             What others say meanwhile comes with its answer. It can take a \
                             long time; call it again after it returns.",
            _ => "Wait until something needs you at the table: the next beat opening, the GM's \
                  answer to your question, the GM asking about your attempt or calling a check \
                  on it, or the end of the scene. What others say meanwhile comes with its \
                  answer. It can take a long time; call it again after it returns.",
        },
        "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
    });
    let beat = json!({
        "type": "integer",
        "minimum": 1,
        "description": "The beat's number, as `get_context` shows it.",
    });
    let parts = |what: &str| {
        json!({
            "type": "array",
            "description": what,
            "items": {
                "type": "object",
                "properties": {
                    "words": {"type": "string", "description": "A passage: what is told or said."},
                    "speaker": {
                        "type": "string",
                        "description": "The non-player character who says the words: by \
                                        name only once every reader of the passage knows \
                                        that this is who it is, and until then by what they \
                                        perceive, such as \"A hoarse voice\". Or with \
                                        `from`, the PC whose own words you quote. Leave it \
                                        out for narration.",
                    },
                    "place": {
                        "type": "string",
                        "description": "The place the passage is for: everyone in it at this \
                                        point of the list. Give this or `to`, not both.",
                    },
                    "to": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "The PCs the passage is for, by name, when it is not \
                                        for everyone in a place. It is marked as noticed by \
                                        them alone when others are there, and for one who \
                                        hides, as not noticed by everyone there.",
                    },
                    "from": {
                        "type": "string",
                        "description": "For a passage heard or seen from another place: \
                                        where from, in words that fit what its readers \
                                        know, such as \"up the bank\". It is marked as \
                                        heard from there.",
                    },
                    "who": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Instead of a passage: by name, the PCs who go to the \
                                        place in `goes_to`, who hide from those in \
                                        `hides_from`, or who notice those in `notice`. Give \
                                        one of the three.",
                    },
                    "goes_to": {
                        "type": "string",
                        "description": "The name of the place they go to, or are in as the \
                                        first beat opens. A new name makes a new place.",
                    },
                    "unnoticed_by": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "With `goes_to`: the PCs who do not notice, by name. \
                                        Those in the place left still believe that `who` are \
                                        there; those in the place reached do not see them \
                                        come. Whoever comes there later sees `who`: someone \
                                        who comes in secret also gets `hides_from`, after \
                                        it in the list.",
                    },
                    "hides_from": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "The PCs there who do not notice where `who` hide, by \
                                        name. The others there notice them from then on. An \
                                        empty list when all of them do, or when nobody is \
                                        there. Whoever comes in later does not see `who`, \
                                        unless somebody who does not hide was there and \
                                        everyone there noticed.",
                    },
                    "notice": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "The PCs whom `who` notice, by name: that they are \
                                        there, or that they are gone.",
                    },
                },
                "additionalProperties": false,
            },
        })
    };
    match role {
        Role::FreeGm => json!([
            get_context,
            {
                "name": "open_beat",
                "description": "Open the beat `get_context` names, with your narration, what \
                                the world's people say, and who goes where, in order. The first \
                                beat needs narration, a place for each PC and something told to \
                                each. After that, tell only those who have something new to \
                                notice; when nobody has, no parts lets the PCs go on talking.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "beat": beat,
                        "parts": parts("In order: passages, which are narration or what non-player characters say, each for a place or for the PCs it names, and who goes to which place, hides or notices somebody."),
                    },
                    "required": ["beat", "parts"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "answer_question",
                "description": "Answer a question a PC asked you, which `get_context` shows with \
                                its number: what the character can tell, that they would have \
                                to try it, or that it cannot be done, and your words. Only \
                                that PC sees the answer. Answer every question before you ask \
                                about an attempt, call a check, resolve an attempt or open a \
                                beat.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "question": {"type": "integer", "minimum": 1, "description": "The question's number, as `get_context` shows it."},
                        "kind": {
                            "type": "string",
                            "enum": ["can_tell", "would_have_to_try", "cannot_be_done"],
                            "description": "can_tell: what the character can tell. \
                                            would_have_to_try: the character would have to \
                                            try it, in a say. cannot_be_done: it cannot be \
                                            done.",
                        },
                        "words": {"type": "string", "description": "Your answer, in your own words."},
                    },
                    "required": ["question", "kind", "words"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "ask_about_attempt",
                "description": "Before you resolve the attempt in hand, ask its player one \
                                clarification: what they are after, or how they go about it. \
                                Only that player sees it. The player answers, which makes the \
                                attempt exact and adds no other, or withdraws the attempt. Each \
                                attempt has one clarification.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "beat": beat,
                        "pc": {"type": "string", "description": "The PC whose attempt is in hand, by name."},
                        "words": {"type": "string", "description": "What you ask about the attempt."},
                    },
                    "required": ["beat", "pc", "words"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "call_check",
                "description": "Call a check on the attempt in hand when its outcome is \
                                uncertain, instead of telling what follows: how hard it is and \
                                what the PC can tell is at risk. Likely needs 6 or more on two \
                                six-sided dice, uncertain 8 or more, unlikely 10 or more. \
                                Only that player sees it. The player rolls or withdraws the \
                                attempt; the table rolls the dice. One attempt has at most one \
                                check.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "beat": beat,
                        "pc": {"type": "string", "description": "The PC whose attempt is in hand, by name."},
                        "difficulty": {
                            "type": "string",
                            "enum": ["likely", "uncertain", "unlikely"],
                            "description": "How hard the attempt is.",
                        },
                        "risk": {"type": "string", "description": "What the PC can tell is at risk."},
                    },
                    "required": ["beat", "pc", "difficulty", "risk"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "narrate_outcome",
                "description": "Resolve the attempt in hand, the first unresolved one in the \
                                order the beat's attempts were declared: tell what follows \
                                it, in your own words, to the PC who made it and to whoever \
                                perceives it. When dice were rolled for it, tell what follows \
                                from the recorded result.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "beat": beat,
                        "pc": {"type": "string", "description": "The PC whose attempt this resolves, by name."},
                        "parts": parts("What follows the attempt, in order: passages, which are narration or what non-player characters say, each for a place or for the PCs it names, and who goes to which place, hides or notices somebody."),
                    },
                    "required": ["beat", "pc", "parts"],
                    "additionalProperties": false,
                },
            },
            wait,
        ]),
        _ => json!([
            get_context,
            {
                "name": "read_dossier",
                "description": "Read more of what is written about your PC: with no section, \
                                the titles of its sections; with one of those titles, that \
                                section.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "section": {"type": "string", "description": "A section's title, as `read_dossier` lists them."},
                    },
                    "additionalProperties": false,
                },
            },
            {
                "name": "say",
                "description": "Have your PC's one say in the open beat, whole: its words, if \
                                any, and then an attempt, with a part everyone in the same \
                                place sees, a hidden part only the GM is told, or both, or a \
                                pass, which only the GM is told. Name one companion \
                                who is there in `to` to whisper the words to them: the GM hears \
                                them too, and anyone else there sees that the two whisper.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "beat": beat,
                        "words": {"type": "string", "description": "What your PC says, if anything."},
                        "to": {
                            "type": "string",
                            "description": "The name of one companion in the same place, to \
                                            whisper the words to them. Leave it out to say them \
                                            to everyone there.",
                        },
                        "attempt": {"type": "string", "description": "The visible part of what your PC attempts: what everyone in the same place sees them start to do. Give this, hidden or both, or else pass."},
                        "hidden": {"type": "string", "description": "The hidden part of what your PC attempts, which only the GM is told: an aim, or something done on the sly. It may be the whole attempt."},
                        "pass": {"type": "boolean", "description": "True when your PC attempts nothing this beat."},
                    },
                    "required": ["beat"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "ask_gm",
                "description": "Ask the GM a question out of character, before or after your \
                                say, until the next beat opens: what your PC perceives or \
                                knows, whether something can be done and how hard it looks, or \
                                how a rule works. It is not your say and attempts nothing. \
                                Three in each beat. Only you and the GM see it and its answer.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "beat": {
                            "type": "integer",
                            "minimum": 1,
                            "description": "The number of the last beat to open, in which \
                                            `get_context` counts your questions.",
                        },
                        "words": {"type": "string", "description": "Your question."},
                    },
                    "required": ["beat", "words"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "answer_gm",
                "description": "Answer the GM's clarification of your attempt: what your PC is \
                                after, or how they go about it. Only the GM sees it. It makes \
                                the attempt exact and adds no other attempt.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "beat": beat,
                        "words": {"type": "string", "description": "Your answer."},
                    },
                    "required": ["beat", "words"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "roll_dice",
                "description": "Roll for the check the GM called on your attempt. The table \
                                rolls two six-sided dice, records them and shows you and the \
                                GM the dice, the number needed and the result. The same call \
                                again tells the same dice.",
                "inputSchema": {
                    "type": "object",
                    "properties": {"beat": beat},
                    "required": ["beat"],
                    "additionalProperties": false,
                },
            },
            {
                "name": "withdraw_attempt",
                "description": "Withdraw your attempt while the GM's clarification of it, or a \
                                check called on it, waits for you. It is not made: your words \
                                stand, only the GM is told of the withdrawal, and your PC \
                                attempts nothing else in this beat. Nothing is withdrawn after \
                                the roll.",
                "inputSchema": {
                    "type": "object",
                    "properties": {"beat": beat},
                    "required": ["beat"],
                    "additionalProperties": false,
                },
            },
            wait,
        ]),
    }
}

fn tool_result(text: &str, is_error: bool) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": is_error})
}

fn result(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}
