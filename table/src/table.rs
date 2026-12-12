//! The headless table: the one authority over the scene's audiences, its open decision
//! and the consequences it has accepted. The owner's console and every seat's tools
//! reach it through the same entry points.

use crate::scene::{ORIGINAL, Pc, Scene, Step};
use crate::store::{Change, Control, Event, HandedOver, Store, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::time::Instant;
use unfolded_agent_players::seats::{
    ClaimRefused, Game, Holder, Joining, Refusal, Seats, Submitted,
};

const STOPPED: &str = "The party stops here.";
const UNSEATED: &str = "This session holds no seat. Join again.";
const SUPERSEDED: &str = "This session no longer controls its seat.";

/// Who sent a request, as the table knows it.
#[derive(Clone, Copy, Debug)]
pub enum Caller<'a> {
    /// The owner, at the console, acting for a seat that is still theirs.
    Owner { seat: &'a str },
    /// The agent session the shared seat registry knows by `identity`.
    Session { identity: &'a str },
}

/// Why the table did nothing, in words its caller may see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub String);

/// What one seat may see now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    pub scene: String,
    pub pc: String,
    /// Who hears what this seat says.
    pub hearers: Vec<String>,
    /// What this seat has seen or heard, in order.
    pub history: Vec<Entry>,
    /// The decision this seat must answer, if any.
    pub pending: Option<Decision>,
    pub ended: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The PC who spoke, or `None` for the scene's own narration.
    pub speaker: Option<String>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    /// The revision a choice must name: the decision's number as a seat sees it.
    pub revision: u64,
    pub question: String,
    pub options: Vec<String>,
}

/// A seat's answer to its decision: the option, counted from 1, and the request's key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub option: usize,
    pub key: String,
}

/// The scene as it stands, and its store.
struct Play {
    scene: &'static Scene,
    store: Store,
    /// The open decision's revision, which moves with every choice applied.
    revision: u64,
    /// The open decision, `None` once the scene has ended.
    step: Option<&'static Step>,
}

impl Play {
    fn everyone(&self) -> Vec<String> {
        self.scene.pcs.iter().map(|pc| pc.id.to_owned()).collect()
    }

    /// The names of those who hear what `seat` says: everyone else in the scene.
    fn hearers(&self, seat: &str) -> Vec<String> {
        self.scene
            .pcs
            .iter()
            .filter(|other| other.id != seat)
            .map(|other| other.name.to_owned())
            .collect()
    }

    fn name(&self, seat: &str) -> String {
        self.scene
            .pc(seat)
            .map_or_else(|| seat.to_owned(), |pc| pc.name.to_owned())
    }

    /// Whether `seat` may make `choice` now, and if not, why.
    fn check(&self, seat: &str, choice: &Choice) -> Result<(), String> {
        let Some(step) = self.step.filter(|step| step.seat == seat) else {
            return Err(format!("Nothing needs {}'s response now.", self.name(seat)));
        };
        if choice.option == 0 || choice.option > step.options.len() {
            return Err(format!(
                "There is no option {}. Choose from 1 to {}.",
                choice.option,
                step.options.len()
            ));
        }
        Ok(())
    }

    /// Record `seat`'s choice and its consequence, and open what follows.
    fn commit(&mut self, seat: &str, choice: &Choice) -> Result<(), String> {
        self.check(seat, choice)?;
        let step = self.step.expect("Checked");
        let outcome = &step.options[choice.option - 1];
        let next = outcome.next.and_then(|next| self.scene.step(next));
        let revision = self.revision + 1;
        let everyone = self.everyone();
        self.store
            .commit(&Change {
                seat,
                key: &choice.key,
                answer: outcome.consequence,
                events: vec![
                    Event {
                        speaker: None,
                        audience: everyone.clone(),
                        text: format!("{} acts: {}", self.name(seat), outcome.action),
                    },
                    Event {
                        speaker: None,
                        audience: everyone,
                        text: outcome.consequence.to_owned(),
                    },
                ],
                decision: Some((revision, next.map(|next| next.id))),
            })
            .map_err(|error| format!("The table cannot record that now: {error}"))?;
        self.revision = revision;
        self.step = next;
        Ok(())
    }
}

impl Game for Play {
    type Seat = &'static str;
    type Choice = Choice;

    fn revision(&self) -> u64 {
        self.revision
    }

    /// Nothing at this table is in motion between requests: a choice applies at once.
    fn settled(&self) -> bool {
        true
    }

    fn check(&self, seat: &&'static str, choice: &Choice) -> Result<(), String> {
        Play::check(self, seat, choice)
    }

    fn commit(&mut self, seat: &&'static str, choice: &Choice) -> Result<(), String> {
        Play::commit(self, seat, choice)
    }
}

/// A request line from a seat's tools.
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Join {
        credential: String,
        session: Option<String>,
    },
    Context {
        identity: String,
    },
    Speak {
        identity: String,
        key: String,
        heard: usize,
        words: String,
    },
    Choose {
        identity: String,
        key: String,
        decision: u64,
        option: usize,
    },
}

impl Request {
    /// The session a request comes from, once it has joined.
    fn identity(&self) -> Option<&str> {
        match self {
            Self::Join { .. } => None,
            Self::Context { identity }
            | Self::Speak { identity, .. }
            | Self::Choose { identity, .. } => Some(identity),
        }
    }
}

/// The seats' runtime holders. The table answers every request at once, so no wait is
/// held and a wait's reply is nothing.
type Holders = Seats<&'static str, Choice, ()>;

pub struct Table {
    play: Play,
    seats: Holders,
    /// The control each session that joined this running table was granted. A session's
    /// authority is its control while that is still its seat's current one.
    granted: Vec<(String, Control)>,
}

impl Table {
    /// Open the table stored at `path`, starting the original scene when it is new.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let scene = &ORIGINAL;
        let store = Store::open(path, scene)?;
        let (revision, step) = store.decision()?;
        let step = match step {
            Some(id) => Some(scene.step(&id).ok_or_else(|| {
                StoreError(format!(
                    "the store's open decision {id} is not in the scene"
                ))
            })?),
            None => None,
        };
        let mut seats = Holders::new(scene.pcs.iter().map(|pc| pc.id));
        for handed in store.handed_over()? {
            seats.hand_over(&handed.seat);
        }
        Ok(Self {
            play: Play {
                scene,
                store,
                revision,
                step,
            },
            seats,
            granted: Vec::new(),
        })
    }

    /// The owner hands `seat` over: a new controller epoch begins, and its credential is
    /// what an agent session presents to claim the seat. A seat already handed over gets
    /// a new controller: the outgoing one's credential and session no longer hold it, and
    /// its open decision and recorded consequences stay with the seat.
    pub fn hand_over(&mut self, seat: &str) -> Result<String, Refused> {
        let pc = self.play.scene.pc(seat).ok_or_else(|| no_seat(seat))?;
        let credential = crate::key::fresh(32);
        self.play
            .store
            .hand_over(pc.id, &credential)
            .map_err(unavailable)?;
        // The registry frees the seat for the incoming session to claim.
        let _ = self.seats.take_back(&pc.id, SUPERSEDED);
        self.seats.hand_over(&pc.id);
        Ok(credential)
    }

    /// The seats the owner has handed over, each with the credential of its current
    /// controller epoch: what an agent session's bridge is launched with.
    pub fn handed_over(&self) -> Result<Vec<HandedOver>, Refused> {
        self.play.store.handed_over().map_err(unavailable)
    }

    /// The PC whose seat is `seat`, while that seat is still the owner's.
    fn owned_pc(&self, seat: &str) -> Result<&'static Pc, Refused> {
        let pc = self.play.scene.pc(seat).ok_or_else(|| no_seat(seat))?;
        match self.seats.holder(&pc.id) {
            Holder::Human => Ok(pc),
            _ => Err(Refused(format!("{} is handed over.", pc.name))),
        }
    }

    /// Answer one request line from a seat's tools with one JSON line.
    pub fn receive(&mut self, line: &str) -> String {
        let Ok(request) = serde_json::from_str::<Request>(line) else {
            return refused("The table did not understand that request.").to_string();
        };
        if let Some(identity) = request.identity()
            && self.grant(identity).is_none()
        {
            // Sessions are the running table's alone: after a restart it knows none, and
            // the bridge joins again with its seat's credential.
            return json!({"status": "unseated", "reason": UNSEATED}).to_string();
        }
        let answer = match request {
            Request::Join {
                credential,
                session,
            } => self.join(&credential, session.as_deref()),
            Request::Context { identity } => {
                match self.view(Caller::Session {
                    identity: &identity,
                }) {
                    Ok(view) => json!({"status": "context", "view": view}),
                    Err(Refused(reason)) => refused(&reason),
                }
            }
            Request::Speak {
                identity,
                key,
                heard,
                words,
            } => accepted(self.speak(
                Caller::Session {
                    identity: &identity,
                },
                &key,
                heard,
                &words,
            )),
            Request::Choose {
                identity,
                key,
                decision,
                option,
            } => accepted(self.choose(
                Caller::Session {
                    identity: &identity,
                },
                &key,
                decision,
                option,
            )),
        };
        answer.to_string()
    }

    /// A session presents `credential` and is granted the control it carries, while that
    /// is its seat's current control.
    fn join(&mut self, credential: &str, session: Option<&str>) -> serde_json::Value {
        let control = match self.play.store.control(credential) {
            Ok(Some(control)) => control,
            Ok(None) => return refused("That credential holds no seat at this table."),
            Err(error) => return refused(&unavailable(error).0),
        };
        let joining = Joining {
            identity: None,
            session,
        };
        let identity = match self.seats.claim(&control.seat, joining, Instant::now()) {
            Ok(identity) => identity,
            Err(ClaimRefused::Held) => return refused("Another session holds this seat."),
            // The registry recognised the session that holds this very seat: its bridge
            // started again and lost the identity, which it gets back.
            Err(ClaimRefused::SameSession(seat)) if seat == control.seat => {
                match self.seats.holder(&control.seat) {
                    Holder::Session(identity) => identity,
                    _ => return refused("This session already holds a seat."),
                }
            }
            Err(ClaimRefused::Holds(_) | ClaimRefused::SameSession(_)) => {
                return refused("This session already holds a seat.");
            }
            Err(_) => return refused("That seat is not handed over."),
        };
        self.granted.retain(|(granted, _)| *granted != identity);
        self.granted.push((identity.clone(), control));
        json!({"status": "joined", "identity": identity})
    }

    /// The control granted to the session `identity`, if it joined this running table.
    fn grant(&self, identity: &str) -> Option<&Control> {
        self.granted
            .iter()
            .find(|(granted, _)| granted == identity)
            .map(|(_, control)| control)
    }

    /// The PC `caller` acts for. A session acts for its seat only while the control it was
    /// granted, seat, role and epoch, is the seat's current one.
    fn seat_of(&self, caller: Caller) -> Result<&'static Pc, Refused> {
        match caller {
            Caller::Owner { seat } => self.owned_pc(seat),
            Caller::Session { identity } => {
                let granted = self
                    .grant(identity)
                    .ok_or_else(|| Refused(UNSEATED.to_owned()))?;
                let current = self
                    .play
                    .store
                    .control_of(granted.seat)
                    .map_err(unavailable)?;
                if *granted != current {
                    return Err(Refused(SUPERSEDED.to_owned()));
                }
                Ok(self
                    .play
                    .scene
                    .pc(granted.seat)
                    .expect("A seat of the scene"))
            }
        }
    }

    /// What `caller`'s seat may see now.
    pub fn view(&self, caller: Caller) -> Result<View, Refused> {
        let pc = self.seat_of(caller)?;
        let play = &self.play;
        let history = play
            .store
            .events_for(pc.id)
            .map_err(unavailable)?
            .into_iter()
            .map(|event| Entry {
                speaker: event.speaker.as_deref().map(|seat| play.name(seat)),
                text: event.text,
            })
            .collect();
        let pending = play
            .step
            .filter(|step| step.seat == pc.id)
            .map(|step| Decision {
                revision: play.revision,
                question: step.question.to_owned(),
                options: step
                    .options
                    .iter()
                    .map(|option| option.action.to_owned())
                    .collect(),
            });
        Ok(View {
            scene: play.scene.title.to_owned(),
            pc: pc.name.to_owned(),
            hearers: play.hearers(pc.id),
            history,
            pending,
            ended: play.step.is_none(),
        })
    }

    /// `caller`'s seat answers the decision at `revision` with `option`, counted from 1:
    /// the consequence the table recorded. The same `key` again gets the same answer and
    /// records nothing more.
    pub fn choose(
        &mut self,
        caller: Caller,
        key: &str,
        revision: u64,
        option: usize,
    ) -> Result<String, Refused> {
        self.once(caller, key, |table, pc| {
            let choice = Choice {
                option,
                key: key.to_owned(),
            };
            match caller {
                Caller::Owner { .. } => {
                    if revision != table.play.revision {
                        return Err(stale());
                    }
                    table.play.check(pc.id, &choice).map_err(Refused)?;
                    table.play.commit(pc.id, &choice).map_err(Refused)
                }
                Caller::Session { identity } => {
                    match table
                        .seats
                        .submit(identity, revision, choice, &mut table.play)
                    {
                        Submitted::Applied => Ok(()),
                        Submitted::Held => {
                            Err(Refused("The table could not apply that now.".to_owned()))
                        }
                        Submitted::Refused(Refusal::Stale { .. }) => Err(stale()),
                        Submitted::Refused(Refusal::Game(reason)) => Err(Refused(reason)),
                        Submitted::Refused(Refusal::Unseated) => {
                            Err(Refused("This session holds no seat.".to_owned()))
                        }
                    }
                }
            }
        })
    }

    /// `caller`'s PC says `words` to everyone who hears it, following the first `heard`
    /// lines of what the seat has heard: who heard. The same `key` again gets the same
    /// answer and says nothing more.
    pub fn speak(
        &mut self,
        caller: Caller,
        key: &str,
        heard: usize,
        words: &str,
    ) -> Result<String, Refused> {
        self.once(caller, key, |table, pc| {
            let words = words.trim();
            if words.is_empty() {
                return Err(Refused("There were no words to say.".to_owned()));
            }
            let lines = table
                .play
                .store
                .events_for(pc.id)
                .map_err(unavailable)?
                .len();
            if heard > lines {
                return Err(Refused(format!(
                    "You have heard {}. Look at the table again.",
                    crate::render::lines(lines)
                )));
            }
            let hearers = table.play.hearers(pc.id);
            let answer = if hearers.is_empty() {
                "Nobody heard you.".to_owned()
            } else {
                format!("Heard by {}.", crate::render::list(&hearers))
            };
            let everyone = table.play.everyone();
            table
                .play
                .store
                .commit(&Change {
                    seat: pc.id,
                    key,
                    answer: &answer,
                    events: vec![Event {
                        speaker: Some(pc.id.to_owned()),
                        audience: everyone,
                        text: words.to_owned(),
                    }],
                    decision: None,
                })
                .map_err(unavailable)
        })
    }

    /// The party elects to stop: the scene ends with its open decision unanswered. Only the
    /// owner, for the party, ends the scene.
    pub fn stop(&mut self, caller: Caller, key: &str) -> Result<String, Refused> {
        self.once(caller, key, |table, pc| {
            if table.play.step.is_none() {
                return Err(Refused("The scene has already ended.".to_owned()));
            }
            let revision = table.play.revision + 1;
            let everyone = table.play.everyone();
            table
                .play
                .store
                .commit(&Change {
                    seat: pc.id,
                    key,
                    answer: STOPPED,
                    events: vec![Event {
                        speaker: None,
                        audience: everyone,
                        text: STOPPED.to_owned(),
                    }],
                    decision: Some((revision, None)),
                })
                .map_err(unavailable)?;
            table.play.revision = revision;
            table.play.step = None;
            Ok(())
        })
    }

    /// Carry out `caller`'s request `key` once, through `act`, which records it: the
    /// answer the table recorded. A request the table accepted before gets that answer
    /// again, and `act` does not run.
    fn once(
        &mut self,
        caller: Caller,
        key: &str,
        act: impl FnOnce(&mut Self, &'static Pc) -> Result<(), Refused>,
    ) -> Result<String, Refused> {
        let pc = self.seat_of(caller)?;
        if let Some(answer) = self.play.store.recorded(pc.id, key).map_err(unavailable)? {
            return Ok(answer);
        }
        act(self, pc)?;
        self.play
            .store
            .recorded(pc.id, key)
            .map_err(unavailable)?
            .ok_or_else(|| Refused("The table lost its answer to that request.".to_owned()))
    }
}

fn stale() -> Refused {
    Refused("That decision is no longer open. Look at the table again.".to_owned())
}

fn refused(reason: &str) -> serde_json::Value {
    json!({"status": "refused", "reason": reason})
}

fn accepted(answer: Result<String, Refused>) -> serde_json::Value {
    match answer {
        Ok(text) => json!({"status": "accepted", "text": text}),
        Err(Refused(reason)) => refused(&reason),
    }
}

fn unavailable(error: StoreError) -> Refused {
    Refused(format!("The table cannot answer now: {error}"))
}

fn no_seat(seat: &str) -> Refused {
    Refused(format!("This scene has no seat {seat}."))
}
