//! The headless table: the one authority over the scene's audiences, its open decision
//! and the consequences it has accepted. The owner's console and every seat's tools
//! reach it through the same entry points.

use crate::scene::{ORIGINAL, Pc, Scene, Step};
use crate::store::{Change, Event, Store, StoreError};
use serde::{Deserialize, Serialize};
use std::path::Path;

const STOPPED: &str = "The party stops here.";

/// Who sent a request, as the table knows it.
#[derive(Clone, Copy, Debug)]
pub enum Caller<'a> {
    /// The owner, at the console, acting for a seat that is still theirs.
    Owner { seat: &'a str },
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
    /// The revision a choice must name.
    pub decision: u64,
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

pub struct Table {
    play: Play,
}

impl Table {
    /// Open the table stored at `path`, starting the original scene when it is new.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let scene = &ORIGINAL;
        let store = Store::open(path, scene)?;
        let (revision, step) = store.decision()?;
        let step = match step {
            Some(id) => Some(scene.step(&id).ok_or_else(|| {
                StoreError(format!("the store's open decision {id} is not in the scene"))
            })?),
            None => None,
        };
        Ok(Self {
            play: Play {
                scene,
                store,
                revision,
                step,
            },
        })
    }

    fn seat_of(&self, caller: Caller) -> Result<&'static Pc, Refused> {
        match caller {
            Caller::Owner { seat } => self
                .play
                .scene
                .pc(seat)
                .ok_or_else(|| Refused(format!("This scene has no seat {seat}."))),
        }
    }

    /// What `caller`'s seat may see now.
    pub fn view(&self, caller: Caller) -> Result<View, Refused> {
        let pc = self.seat_of(caller)?;
        let play = &self.play;
        let hearers = play
            .scene
            .pcs
            .iter()
            .filter(|other| other.id != pc.id)
            .map(|other| other.name.to_owned())
            .collect();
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
                decision: play.revision,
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
            hearers,
            history,
            pending,
            ended: play.step.is_none(),
        })
    }

    /// `caller`'s seat answers the decision at revision `decision` with `option`, counted
    /// from 1: the consequence the table recorded. The same `key` again gets the same
    /// answer and records nothing more.
    pub fn choose(
        &mut self,
        caller: Caller,
        key: &str,
        decision: u64,
        option: usize,
    ) -> Result<String, Refused> {
        let pc = self.seat_of(caller)?;
        if let Some(answer) = self.play.store.recorded(pc.id, key).map_err(unavailable)? {
            return Ok(answer);
        }
        let choice = Choice {
            option,
            key: key.to_owned(),
        };
        if decision != self.play.revision {
            return Err(Refused(
                "That decision is no longer open. Look at the table again.".to_owned(),
            ));
        }
        self.play.check(pc.id, &choice).map_err(Refused)?;
        self.play.commit(pc.id, &choice).map_err(Refused)?;
        self.recorded(pc.id, key)
    }

    /// The party elects to stop: the scene ends with its open decision unanswered. Only the
    /// owner, for the party, ends the scene.
    pub fn stop(&mut self, caller: Caller, key: &str) -> Result<String, Refused> {
        let pc = self.seat_of(caller)?;
        if let Some(answer) = self.play.store.recorded(pc.id, key).map_err(unavailable)? {
            return Ok(answer);
        }
        if self.play.step.is_none() {
            return Err(Refused("The scene has already ended.".to_owned()));
        }
        let revision = self.play.revision + 1;
        self.play
            .store
            .commit(&Change {
                seat: pc.id,
                key,
                answer: STOPPED,
                events: vec![Event {
                    speaker: None,
                    audience: self.play.everyone(),
                    text: STOPPED.to_owned(),
                }],
                decision: Some((revision, None)),
            })
            .map_err(unavailable)?;
        self.play.revision = revision;
        self.play.step = None;
        self.recorded(pc.id, key)
    }

    fn recorded(&self, seat: &str, key: &str) -> Result<String, Refused> {
        self.play
            .store
            .recorded(seat, key)
            .map_err(unavailable)?
            .ok_or_else(|| Refused("The table lost its answer to that request.".to_owned()))
    }
}

fn unavailable(error: StoreError) -> Refused {
    Refused(format!("The table cannot answer now: {error}"))
}
