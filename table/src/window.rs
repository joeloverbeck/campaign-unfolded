//! The owner's window, as the table serves it: the table's half of the console's `/window`
//! command. The window is a client of the table that joins with a credential the console
//! offered, as the owner, and plays the seat the owner plays at the console. It is no
//! handover: nothing is stored, no controller epoch begins, and nothing another seat
//! receives changes. While a window holds the seat, the console does not play it. The window
//! follows every entry its seat sees, which no agent seat may do: every seat's wake rules
//! stay its own.
//!
//! In a sitting, the window alone is told where each handed-over seat stands, as the
//! sitting's supervisor tells the table: arriving, missing, or on its way back. It travels
//! beside the seat's view in the window's follow, never in a view, which agents receive
//! too; nothing is stored, and no seat is woken or told anything when another arrives,
//! drops or returns. The window alone may ask for a missing seat to be brought back.
//!
//! Everything the table does for the window is here. `table.rs` calls it at the points where
//! a request, a join, a sitting, a handover or the table's close meets the window.

use super::{
    Answer, BY_DECISIONS, Caller, Refused, Request, SITTING_STOPPED, Table, UNSEATED, View,
    capitalized, refused,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;

/// What an agent session is told when it asks to follow every entry, in neutral seat terms
/// (UI-06): only the owner's window follows, and every seat's wake rules stay their own.
const ONLY_THE_WINDOW_FOLLOWS: &str = "A seat waits for the table; it does not follow every entry.";
/// What the owner's window is told when it asks to wait as an agent seat does.
const THE_WINDOW_FOLLOWS: &str = "The window follows every entry; it does not wait.";
/// What a window that closed is told if it asks anything after.
const WINDOW_CLOSED: &str = "This window has closed.";

/// The running table's windows: the one the owner opened for the seat they play, while it
/// is offered or holds it, and why each window that held a seat no longer does, by the
/// identity it joined with: what its later requests are told.
#[derive(Default)]
pub(super) struct Windows {
    open: Option<Window>,
    closed: HashMap<String, String>,
    /// Where each handed-over seat that is not at the table stands, in a sitting.
    standing: Vec<(&'static str, Presence)>,
    /// The seats the window asked to bring back, until the sitting takes them.
    bringing: Vec<&'static str>,
}

/// Where a handed-over seat that is not at the table stands in a sitting, for the owner's
/// window alone. A seat at the table has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    /// Its client was started, and its session has not yet called the table.
    Arriving,
    /// Its client ended, its session stopped waiting, or it did not arrive.
    Missing,
    /// The owner asked for it to be brought back, and its client is on its way.
    Returning,
    /// Bringing it back failed, and nothing more is started for it: the terminal says why.
    NotBroughtBack,
}

impl Presence {
    /// Whether the owner may ask for the seat to be brought back.
    pub fn missing(self) -> bool {
        matches!(self, Self::Missing | Self::NotBroughtBack)
    }
}

/// A seat that is not at the table, as the owner's window is told of it: by its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatPresence {
    /// The seat's PC, or the GM, as the seat's view names it.
    pub name: String,
    pub standing: Presence,
}

/// The owner's seat played in a window.
struct Window {
    seat: &'static str,
    /// What the window joins with. The running table alone knows it.
    credential: String,
    /// The identity the window joined with: `None` until it joins, and while it has not
    /// the console plays the seat.
    identity: Option<String>,
    /// The window's held request to be told of what changes.
    follow: Option<Box<dyn Answer>>,
    /// The seat's view as the window was last told it.
    told: Option<View>,
    /// Where the seats stood as the window was last told it: none, until it is told.
    told_standing: Vec<SeatPresence>,
    /// The sitting stopped while the window was not following: it may still join and read
    /// the scene, and its next follow is told so.
    stopped: bool,
}

impl Windows {
    /// The identity of the window that holds its seat now.
    fn identity(&self) -> Option<&str> {
        self.open.as_ref()?.identity.as_deref()
    }

    /// The window that joined as `identity` and holds its seat now.
    fn joined(&mut self, identity: &str) -> Option<&mut Window> {
        self.open
            .as_mut()
            .filter(|window| window.identity.as_deref() == Some(identity))
    }

    /// Whether `identity` is a window's: the one that holds its seat, or one that did.
    pub(super) fn knows(&self, identity: &str) -> bool {
        self.identity() == Some(identity) || self.closed.contains_key(identity)
    }

    /// Whether `identity` is the window's that holds its seat now.
    pub(super) fn holds(&self, identity: &str) -> bool {
        self.identity() == Some(identity)
    }

    /// Who sent each request as a session's identity: the owner's window, or an agent
    /// session. It holds no borrow of the table.
    pub(super) fn callers(&self) -> impl for<'a> Fn(&'a str) -> Caller<'a> + use<> {
        let window = self.identity().map(str::to_owned);
        move |identity| {
            if window.as_deref() == Some(identity) {
                Caller::Window { identity }
            } else {
                Caller::Session { identity }
            }
        }
    }
}

impl Table {
    /// The owner asks for a window to play `seat`, the seat they play at the console: the
    /// credential it joins with. Nothing is stored and no controller epoch begins; until the
    /// window joins, the console plays the seat. A window opened before no longer plays it.
    pub fn offer_window(&mut self, seat: &str) -> Result<String, Refused> {
        let seat = self.owners(seat)?;
        if !self.play.in_beats() {
            return Err(Refused(format!(
                "The window shows free play. {BY_DECISIONS}"
            )));
        }
        if self.windows.open.is_some() {
            let reason = format!(
                "Another window was opened: this one no longer plays {}.",
                self.play.name(seat)
            );
            self.end_window(Some(refused(&reason)));
        }
        let credential = crate::key::fresh(32);
        self.windows.open = Some(Window {
            seat,
            credential: credential.clone(),
            identity: None,
            follow: None,
            told: None,
            told_standing: Vec::new(),
            stopped: false,
        });
        Ok(credential)
    }

    /// The seat a window plays now: one that joined and still holds it.
    pub fn in_window(&self) -> Option<&'static str> {
        self.windows
            .open
            .as_ref()
            .filter(|window| window.identity.is_some())
            .map(|window| window.seat)
    }

    /// The owner sat at the console: a window no longer plays its seat.
    pub(super) fn sat_at_the_console(&mut self) {
        if let Some(window) = &self.windows.open {
            let reason = format!(
                "You sat at the console: this window no longer plays {}.",
                self.play.name(window.seat)
            );
            self.end_window(Some(refused(&reason)));
        }
    }

    /// `seat` was handed over: a window that plays it no longer does.
    pub(super) fn handed_over_from_the_window(&mut self, seat: &'static str) {
        if self
            .windows
            .open
            .as_ref()
            .is_some_and(|window| window.seat == seat)
        {
            let reason = format!(
                "{}'s seat was handed over: this window no longer plays it.",
                capitalized(self.play.name(seat))
            );
            self.end_window(Some(refused(&reason)));
        }
    }

    /// The window no longer plays its seat: its held follow is answered `ended`, and its
    /// later requests are refused as `ended` says. Without `ended` the window has closed,
    /// and nobody is told. The console plays the seat again.
    pub(super) fn end_window(&mut self, ended: Option<serde_json::Value>) {
        let Some(window) = self.windows.open.take() else {
            return;
        };
        let Some(identity) = window.identity else {
            return;
        };
        self.shown.remove(&identity);
        let reason = match ended {
            Some(ended) => {
                let reason = ended["reason"].as_str().unwrap_or(super::CLOSED).to_owned();
                if let Some(follow) = window.follow {
                    follow.send(ended.to_string());
                }
                reason
            }
            None => WINDOW_CLOSED.to_owned(),
        };
        self.windows.closed.insert(identity, reason);
    }

    /// The sitting stopped: the window is told so by its held follow, and no longer plays
    /// its seat. One that holds no follow, because it has not joined yet or is between two
    /// requests, is told by its next, and can read the scene until then.
    pub(super) fn stop_window(&mut self) {
        match &mut self.windows.open {
            Some(window) if window.follow.is_none() => window.stopped = true,
            _ => self.end_window_as_stopped(),
        }
    }

    /// The window's held follow is told that the sitting has stopped, and the window no
    /// longer plays its seat.
    fn end_window_as_stopped(&mut self) {
        self.end_window(Some(
            json!({"status": "stopped", "reason": SITTING_STOPPED}),
        ));
    }

    /// The seat of `request` from the window `identity`, one [`Windows::knows`]: the seat it
    /// plays, as the owner, or why it no longer does, whatever it asks. A window that has
    /// yet to be told that the sitting stopped reads, follows and leaves, and does nothing
    /// else.
    pub(super) fn window_seat(
        &self,
        identity: &str,
        request: &Request,
    ) -> Result<&'static str, String> {
        if let Some(reason) = self.windows.closed.get(identity) {
            return Err(reason.clone());
        }
        let Some(window) = &self.windows.open else {
            return Err(UNSEATED.to_owned());
        };
        let still_allowed = matches!(
            request,
            Request::Context { .. } | Request::Follow { .. } | Request::Leave { .. }
        );
        if window.stopped && !still_allowed {
            return Err(SITTING_STOPPED.to_owned());
        }
        Ok(window.seat)
    }

    /// The window that holds its seat asks to wait as an agent seat does: it is told that it
    /// follows.
    pub(super) fn window_waits(reply: Box<dyn Answer>) {
        reply.send(refused(THE_WINDOW_FOLLOWS).to_string());
    }

    /// The window asks to be told of every change to its seat's view: what changed since it
    /// was last told, at once, or when something does. Only the owner's window may ask: every
    /// other seat's wake rules stay its own. A newer follow replaces an older one.
    pub(super) fn follow(&mut self, identity: &str, reply: Box<dyn Answer>) {
        let Some(window) = self.windows.joined(identity) else {
            return reply.send(refused(ONLY_THE_WINDOW_FOLLOWS).to_string());
        };
        if let Some(older) = window.follow.replace(reply) {
            older.send(
                json!({"status": "replaced", "reason": "A newer follow replaced this one."})
                    .to_string(),
            );
        }
        if window.stopped {
            return self.end_window_as_stopped();
        }
        self.tell_window();
    }

    /// Answer the window's held follow when its seat's view has changed since the window
    /// was last told it: with the entries it has not been told and the view as it stands.
    /// A window that went without leaving has closed.
    pub(super) fn tell_window(&mut self) {
        let Some(window) = &mut self.windows.open else {
            return;
        };
        let Some(follow) = &window.follow else {
            return;
        };
        if follow.hung_up() {
            self.end_window(None);
            return;
        }
        let Ok(view) = self.play.view(window.seat) else {
            return;
        };
        let standing: Vec<SeatPresence> = self
            .windows
            .standing
            .iter()
            .map(|&(seat, standing)| SeatPresence {
                name: self.play.name(seat).to_owned(),
                standing,
            })
            .collect();
        let Some(window) = &mut self.windows.open else {
            return;
        };
        if window.told.as_ref() == Some(&view) && window.told_standing == standing {
            return;
        }
        let shown = window.told.as_ref().map_or(0, |told| told.history.len());
        let new = view.history[shown.min(view.history.len())..].to_vec();
        let follow = window.follow.take().expect("Held");
        let shown = view.history.len();
        window.told = Some(view.clone());
        window.told_standing.clone_from(&standing);
        follow.send(
            json!({"status": "woken", "new": new, "view": view, "shown": shown,
                   "seats": standing})
            .to_string(),
        );
    }

    /// Where each handed-over seat that is not at the table stands, as a sitting's
    /// supervisor tells it, by the seats' names in the scene: every other seat is at the
    /// table. The owner's window alone is told, in its follow. Nothing is stored, and
    /// nothing any seat receives changes.
    pub fn seats_stand(&mut self, standing: &[(&str, Presence)]) {
        self.windows.standing = standing
            .iter()
            .filter_map(|&(seat, standing)| Some((self.play.seat(seat)?, standing)))
            .collect();
        self.tell_window();
    }

    /// The seats the owner's window asked to bring back since this was last asked: the
    /// sitting brings each back.
    pub fn brought_back(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.windows.bringing)
    }

    /// The owner's window asks for the missing seat its view names `name` to be brought
    /// back. It is on its way at once, as the window is told, and asked once.
    pub(super) fn bring_back(&mut self, name: &str) -> Result<String, Refused> {
        let at = self
            .windows
            .standing
            .iter()
            .position(|&(seat, _)| self.play.name(seat).eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| Refused(format!("{} is not missing.", capitalized(name.trim()))))?;
        let (seat, standing) = self.windows.standing[at];
        let name = capitalized(self.play.name(seat));
        if !standing.missing() {
            return Err(Refused(format!("{name} is not missing.")));
        }
        self.windows.standing[at].1 = Presence::Returning;
        self.windows.bringing.push(seat);
        self.tell_window();
        Ok(format!("Bringing {name} back."))
    }

    /// The window `identity` read its seat as `view`: what it has read, it is not told of
    /// again. Any other session's read changes nothing here.
    pub(super) fn window_read(&mut self, identity: &str, view: &View) {
        if let Some(window) = self.windows.joined(identity) {
            window.told = Some(view.clone());
        }
    }

    /// The owner closes the window: the console plays the seat again.
    pub(super) fn window_leaves(&mut self) -> serde_json::Value {
        self.end_window(None);
        json!({"status": "left"})
    }

    /// The answer to a join with `credential`, when it is the one the console offered the
    /// owner's window. One that joins again replaces the identity it joined with before.
    pub(super) fn join_window(&mut self, credential: &str) -> Option<serde_json::Value> {
        let window = self
            .windows
            .open
            .as_mut()
            .filter(|window| window.credential == credential)?;
        let identity = format!("window-{}", crate::key::fresh(16));
        let earlier = window.identity.replace(identity.clone());
        let older = window.follow.take();
        window.told = None;
        window.told_standing = Vec::new();
        if let Some(earlier) = earlier {
            let reason = "The window joined the table again.".to_owned();
            if let Some(older) = older {
                older.send(refused(&reason).to_string());
            }
            self.shown.remove(&earlier);
            self.windows.closed.insert(earlier, reason);
        }
        Some(json!({"status": "joined", "identity": identity}))
    }

    /// The seat the owner plays at the console as `seat`, while no window plays it.
    pub(super) fn console_plays(&self, seat: &str) -> Result<&'static str, Refused> {
        let seat = self.owners(seat)?;
        if self.in_window() == Some(seat) {
            return Err(Refused(format!(
                "You play {} in the window now. Close the window to play here, or /sit SEAT \
                 to play here at once.",
                self.play.name(seat)
            )));
        }
        Ok(seat)
    }

    /// The seat the window `identity` plays, or why it plays none.
    pub(super) fn window_plays(&self, identity: &str) -> Result<&'static str, Refused> {
        match &self.windows.open {
            Some(window) if window.identity.as_deref() == Some(identity) => {
                self.owners(window.seat)
            }
            _ => Err(Refused(
                self.windows
                    .closed
                    .get(identity)
                    .cloned()
                    .unwrap_or_else(|| UNSEATED.to_owned()),
            )),
        }
    }

    /// `caller`'s seat, where the owner at the console still sees, and stops, the seat a
    /// window plays.
    pub(super) fn seat_beside_the_window(&self, caller: Caller) -> Result<&'static str, Refused> {
        match caller {
            Caller::Owner { seat } => self.owners(seat),
            caller => self.seat_of(caller),
        }
    }
}
