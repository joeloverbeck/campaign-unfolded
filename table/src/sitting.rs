//! The owner's report of a sitting of free play, beat by beat: the scene as the table
//! recorded it, counted as the first proof of spec #40 reports it, beside what woke each
//! seat and what each seat was refused, from the owner's diagnostics of the seats' calls
//! ([`crate::waits`]).
//!
//! **The owner's alone.** It holds every whisper and every question to the
//! GM. It is printed for the owner and reaches no seat: it reads the table's store and
//! the diagnostics kept beside it, and changes neither.
//!
//! **What it counts.** What the table decides: each PC's questions in each beat,
//! clarifications, withdrawals, checks and their dice, beats opened without narration, and
//! which beats were resolved. From the seats' calls: each seat's
//! wakes in each beat and what woke it, the wakes while one PC alone owed its say, a seat's
//! wait while it owed a response, which the table answered at once, apart from a PC's wait
//! for the answer to its own question while its say was owed, which the table held, and
//! each refusal with whether the seat's next call was refused too. A client's ending is no
//! refusal: the sitting counts the clients that ended while the scene went on and those
//! that ended after it, apart. A call whose answer showed no beat, as an accepted say or a
//! refusal does, is counted in the beat the table showed last before it.
//!
//! **What it leaves to the reader.** The table cannot read prose: whom an attempt touched,
//! whether the GM stopped there and asked that PC first, and whether an outcome's words
//! agree with the roll recorded before it. The record is printed whole for the reader to
//! judge them.
//!
//! **Places.** Each beat's opening names the places and who is in each, each entry the place
//! it was told, said or attempted in, and who goes where, hides, does not notice it or notices
//! somebody stands where the GM said so. An attempt that somebody there was not shown says so,
//! and so does a whisper to a companion who had gone.

use crate::Clock;
use crate::beats::QUESTIONS;
use crate::check::Check;
use crate::render::list;
use crate::scene::{GM, Scene};
use crate::table::{Entry, Kind, Table};
use crate::waits::{self, Call, Cause};
use std::path::Path;

/// One attempt of a beat, and what became of it.
struct Attempted {
    by: String,
    /// Which of its two parts it has.
    visible: bool,
    hidden: bool,
    /// The GM's clarification of it, if it asked one: whether its player answered.
    clarified: Option<bool>,
    check: Option<Check>,
    withdrawn: bool,
    resolved: bool,
}

/// One beat as the record shows it.
struct Beat<'a> {
    number: u64,
    record: Vec<&'a Entry>,
    /// Whether the GM opened it with narration.
    narrated: bool,
    /// Who asked each question.
    questions: Vec<String>,
    answered: usize,
    attempts: Vec<Attempted>,
    passes: Vec<String>,
    /// The PCs whose attempts the GM told what follows, in the order it told them.
    told: Vec<String>,
}

impl Beat<'_> {
    fn new(number: u64) -> Self {
        Self {
            number,
            record: Vec::new(),
            narrated: false,
            questions: Vec::new(),
            answered: 0,
            attempts: Vec::new(),
            passes: Vec::new(),
            told: Vec::new(),
        }
    }

    /// The PC `by` attempted something, of which one part is now told.
    fn attempted(&mut self, by: Option<&String>) -> &mut Attempted {
        let by = by.cloned().unwrap_or_default();
        let at = self.attempts.iter().position(|attempt| attempt.by == by);
        let at = at.unwrap_or_else(|| {
            self.attempts.push(Attempted {
                by,
                visible: false,
                hidden: false,
                clarified: None,
                check: None,
                withdrawn: false,
                resolved: false,
            });
            self.attempts.len() - 1
        });
        &mut self.attempts[at]
    }

    fn attempt(&mut self, by: Option<&String>) -> Option<&mut Attempted> {
        let by = by?;
        self.attempts.iter_mut().find(|attempt| &attempt.by == by)
    }

    /// Whether every PC of `scene` had their say in it and each attempt was resolved or
    /// withdrawn.
    fn resolved(&self, scene: &Scene) -> bool {
        self.attempts.len() + self.passes.len() == scene.pcs.len()
            && self
                .attempts
                .iter()
                .all(|attempt| attempt.resolved || attempt.withdrawn)
    }

    /// Whether two attempts or more were resolved in it, in the order they were declared.
    fn resolved_in_order(&self) -> Option<bool> {
        let resolved: Vec<&String> = self
            .attempts
            .iter()
            .filter(|attempt| attempt.resolved)
            .map(|attempt| &attempt.by)
            .collect();
        (resolved.len() >= 2).then(|| resolved.iter().copied().eq(self.told.iter()))
    }
}

/// The beats of the scene's record, in order. What no beat holds, as the scene's end, is
/// told with the beat before it.
fn beats(history: &[Entry]) -> Vec<Beat<'_>> {
    let mut beats: Vec<Beat> = Vec::new();
    let mut opening = false;
    for entry in history {
        if entry.kind == Kind::Opening {
            beats.push(Beat::new(entry.beat.unwrap_or(beats.len() as u64 + 1)));
        }
        let at = beats
            .iter()
            .position(|beat| Some(beat.number) == entry.beat)
            .or(beats.len().checked_sub(1));
        let Some(beat) = at.map(|at| &mut beats[at]) else {
            continue;
        };
        beat.record.push(entry);
        // The opening's parts follow it, before anything a PC does.
        let part = matches!(
            entry.kind,
            Kind::Narration | Kind::Speech | Kind::Goes | Kind::Hides | Kind::Notices
        ) && entry.resolves.is_none();
        opening = entry.kind == Kind::Opening || (opening && part);
        let whose = entry.resolves.as_ref().or(entry.speaker.as_ref());
        match entry.kind {
            Kind::Narration if opening => beat.narrated = true,
            Kind::Question => {
                beat.questions
                    .push(entry.speaker.clone().unwrap_or_default());
            }
            Kind::Answer => beat.answered += 1,
            Kind::Attempt => beat.attempted(entry.speaker.as_ref()).visible = true,
            Kind::Hidden => beat.attempted(entry.speaker.as_ref()).hidden = true,
            Kind::Pass => beat.passes.push(entry.speaker.clone().unwrap_or_default()),
            Kind::Clarification | Kind::Clarified => {
                let answered = entry.kind == Kind::Clarified;
                if let Some(attempt) = beat.attempt(whose) {
                    attempt.clarified = Some(answered);
                }
            }
            Kind::Withdrawal => {
                if let Some(attempt) = beat.attempt(whose) {
                    attempt.withdrawn = true;
                }
            }
            Kind::Check | Kind::Roll => {
                let check = entry.check.clone();
                if let Some(attempt) = beat.attempt(whose) {
                    attempt.check = check;
                }
            }
            Kind::Outcome => {
                if let Some(attempt) = beat.attempt(whose) {
                    attempt.resolved = true;
                }
                beat.told.extend(whose.cloned());
            }
            _ => {}
        }
    }
    beats
}

/// What the report says in place of what only the seats' diagnostics can count, when they
/// are absent.
const ABSENT: &str =
    "  Wakes, waits and refusals: not known, as the seats' diagnostics are absent.\n";

/// The owner's report of the scene of free play `scene` kept in `store`, with the seats'
/// calls the table kept beside it, or `None` when those diagnostics are absent. It changes
/// nothing the table keeps.
pub fn report(
    store: &Path,
    scene: &'static Scene,
    calls: Option<&[Call]>,
) -> Result<String, String> {
    let table =
        Table::open_scene(store, scene, Clock::system()).map_err(|error| error.to_string())?;
    let record = table.whole_scene().map_err(|refused| refused.0)?;
    let beats = beats(&record.history);
    let diagnostics = calls.map(|calls| Diagnostics::new(calls, scene));
    let placed = placed(calls.unwrap_or_default(), &beats);

    let mut out = format!(
        "The owner's report of {}, kept in {}. Only you see it: it holds every whisper and \
         every question to the GM. Times are UTC.\n",
        record.scene,
        store.display()
    );
    for beat in &beats {
        let opened = if beat.narrated { "with" } else { "without" };
        out.push_str(&format!(
            "\nBeat {}, opened {opened} narration:\n",
            beat.number
        ));
        for entry in &beat.record {
            out.push_str(&format!("    {}\n", crate::render::entry(entry)));
        }
        out.push_str(&questions(beat, scene));
        out.push_str(&attempts(beat));
        out.push_str(&format!("  Passes: {}.\n", or_none(&list(&beat.passes))));
        let Some(diagnostics) = &diagnostics else {
            out.push_str(ABSENT);
            continue;
        };
        let here: Vec<(usize, &Call)> = placed
            .iter()
            .filter(|(at, _, _)| *at == beat.number)
            .map(|(_, index, call)| (*index, *call))
            .collect();
        out.push_str(&diagnostics.wakes(&here));
        out.push_str(&diagnostics.owing(&here));
        out.push_str(&diagnostics.refusals(&here));
    }
    out.push_str(&sitting(&beats, scene));
    out.push_str(&match &diagnostics {
        Some(diagnostics) => diagnostics.totals(&placed),
        None => ABSENT.to_owned(),
    });
    out.push_str(
        "\nWhat this report cannot judge, for you to read in the record above: whom each \
         attempt touched, and whether the GM stopped where another PC was affected and asked \
         them by name before settling it; and whether each outcome's words agree with the \
         roll recorded before it.\n",
    );
    out.push_str(waits::UNSEEN);
    out.push('\n');
    Ok(out)
}

/// Each call with the beat of `beats` it is counted in and its place in the diagnostics:
/// the beat its answer showed, or the beat the table showed last before it, or if the
/// scene ended before that beat opened, the last that did.
fn placed<'a>(calls: &'a [Call], beats: &[Beat]) -> Vec<(u64, usize, &'a Call)> {
    let mut shown = None;
    calls
        .iter()
        .enumerate()
        .map(|(index, call)| {
            shown = call.beat.or(shown);
            let shown = shown.unwrap_or(1);
            let opened = beats
                .iter()
                .map(|beat| beat.number)
                .filter(|number| *number <= shown)
                .max()
                .unwrap_or(1);
            (opened, index, call)
        })
        .collect()
}

fn or_none(text: &str) -> &str {
    if text.is_empty() { "none" } else { text }
}

/// Each PC's questions in `beat`, and how many the GM answered.
fn questions(beat: &Beat, scene: &Scene) -> String {
    let each: Vec<String> = scene
        .pcs
        .iter()
        .map(|pc| {
            let asked = beat
                .questions
                .iter()
                .filter(|asker| *asker == pc.name)
                .count();
            let mut told = match asked {
                0 => format!("{} none", pc.name),
                asked => format!("{} {asked}", pc.name),
            };
            if asked as u64 >= QUESTIONS {
                told.push_str(", as many as a beat allows");
            }
            told
        })
        .collect();
    format!(
        "  Questions: {}. Answered: {} of {}.\n",
        each.join("; "),
        beat.answered,
        beat.questions.len()
    )
}

/// `beat`'s attempts in the order they were declared, and what became of each.
fn attempts(beat: &Beat) -> String {
    if beat.attempts.is_empty() {
        return "  Attempts, in the order declared: none.\n".to_owned();
    }
    let mut out = String::from("  Attempts, in the order declared:\n");
    for (at, attempt) in beat.attempts.iter().enumerate() {
        let mut became = Vec::new();
        match attempt.clarified {
            Some(true) => became.push("a clarification, answered".to_owned()),
            Some(false) => became.push("a clarification".to_owned()),
            None => {}
        }
        if let Some(check) = &attempt.check {
            let rolled = match check.roll {
                Some(_) => format!("rolled {}", check.outcome()),
                None => "not rolled".to_owned(),
            };
            became.push(format!("a check, {}, {rolled}", check.stakes()));
        }
        became.push(
            match (attempt.withdrawn, attempt.resolved) {
                (true, _) => "withdrawn",
                (false, true) => "resolved",
                (false, false) => "unresolved",
            }
            .to_owned(),
        );
        let parts = match (attempt.visible, attempt.hidden) {
            (true, true) => ", in a visible and a hidden part",
            (false, true) => ", hidden alone",
            (_, false) => "",
        };
        out.push_str(&format!(
            "    {}. {}{parts}: {}.\n",
            at + 1,
            attempt.by,
            became.join("; ")
        ));
    }
    out
}

/// The seats' calls the owner's diagnostics kept, as the report tells them: each seat by
/// the scene's name for it.
struct Diagnostics<'a> {
    calls: &'a [Call],
    scene: &'static Scene,
    /// The seats whose sessions called the table, in the scene's order.
    sessions: Vec<&'static str>,
}

/// What the seat's next call met after a refusal.
enum Recovery<'a> {
    /// The seat called the table no more.
    NoLaterCall,
    /// The seat's client ended next.
    Ended,
    /// Its next call was refused too.
    RefusedAgain(&'a Call),
    /// Its next call was not refused.
    Recovered(&'a Call),
}

impl Recovery<'_> {
    fn words(&self) -> String {
        match self {
            Self::NoLaterCall => "no later call.".to_owned(),
            Self::Ended => "not recovered: its client ended next.".to_owned(),
            Self::RefusedAgain(next) => format!(
                "not recovered: its next call, {}, was refused too.",
                waits::tool(next)
            ),
            Self::Recovered(next) => format!(
                "recovered: its next call, {}, was {}.",
                waits::tool(next),
                next.outcome
            ),
        }
    }
}

impl<'a> Diagnostics<'a> {
    fn new(calls: &'a [Call], scene: &'static Scene) -> Self {
        let sessions = scene
            .seats()
            .map(|seat| seat.id)
            .filter(|seat| calls.iter().any(|call| call.seat == *seat))
            .collect();
        Self {
            calls,
            scene,
            sessions,
        }
    }

    /// The scene's name for the seat `seat`.
    fn name<'s>(&self, seat: &'s str) -> &'s str {
        self.scene.seat(seat).map_or(seat, |seat| seat.name)
    }

    /// How many of `woke` each seat whose session called the table had, in words.
    fn tally(&self, woke: &[&Call]) -> String {
        let each: Vec<String> = self
            .sessions
            .iter()
            .map(
                |seat| match woke.iter().filter(|call| call.seat == *seat).count() {
                    0 => format!("{} none", self.name(seat)),
                    times => format!("{} {times}", self.name(seat)),
                },
            )
            .collect();
        or_none(&each.join(", ")).to_owned()
    }

    /// Whose move woke a seat, in words.
    fn cause(&self, cause: Option<&Cause>) -> String {
        match cause {
            Some(Cause { seat, by, op }) => match by.as_str() {
                "owner" => format!("the owner as {}", self.name(seat)),
                "stand-in" => "the scene's prepared words for the GM".to_owned(),
                _ => format!(
                    "{}'s session{}",
                    self.name(seat),
                    op.map_or(String::new(), |op| format!(
                        " ({})",
                        waits::tool_of(op, seat == GM)
                    ))
                ),
            },
            None => "something the table did not note".to_owned(),
        }
    }

    /// Each session's wakes among `calls`, and the wakes while one PC alone owed its say.
    fn wakes(&self, calls: &[(usize, &Call)]) -> String {
        let mut woke: Vec<&Call> = calls
            .iter()
            .map(|(_, call)| *call)
            .filter(|call| call.woken())
            .collect();
        woke.sort_by_key(|call| call.answered);
        let mut out = format!("  Wakes: {}.\n", self.tally(&woke));
        for call in &woke {
            let alone =
                alone_owed(call).map_or(String::new(), |pc| format!("; only {pc}'s say was owed"));
            out.push_str(&format!(
                "    {}  {}, by {}{alone}\n",
                waits::date(call.answered),
                self.name(&call.seat),
                self.cause(call.woken_by.as_ref())
            ));
        }
        let lone: Vec<&String> = woke.iter().filter_map(|call| alone_owed(call)).collect();
        out.push_str(&format!(
            "  Wakes while one PC alone owed its say: {}\n",
            alone_owed_words(&lone)
        ));
        out
    }

    /// The waits among `calls` a seat made while it owed a response: those the table
    /// answered at once, and apart from them those it held for the answer to a PC's own
    /// question.
    fn owing(&self, calls: &[(usize, &Call)]) -> String {
        let each: Vec<String> = calls
            .iter()
            .map(|(_, call)| *call)
            .filter(|call| call.waited_owing())
            .map(|call| {
                let pc = self.name(&call.seat);
                let what = if call.says_owed.iter().any(|owed| owed == pc) {
                    "its say"
                } else {
                    "a response"
                };
                format!("{pc} at {}, owing {what}", waits::date(call.asked))
            })
            .collect();
        let held: Vec<String> = calls
            .iter()
            .map(|(_, call)| *call)
            .filter(|call| call.for_its_answer)
            .map(|call| format!("{} at {}", self.name(&call.seat), waits::date(call.asked)))
            .collect();
        format!(
            "  Waits while the seat owed a response: {}.\n  {HELD_FOR_ITS_ANSWER}: {}.\n",
            or_none(&each.join("; ")),
            or_none(&list(&held))
        )
    }

    /// Each refusal among `calls`, and what the seat's next call met.
    fn refusals(&self, calls: &[(usize, &Call)]) -> String {
        let refused: Vec<(usize, &Call, &str)> = calls
            .iter()
            .filter_map(|(index, call)| call.refusal().map(|why| (*index, *call, why)))
            .collect();
        if refused.is_empty() {
            return "  Refusals: none.\n".to_owned();
        }
        let mut out = format!("  Refusals: {}.\n", refused.len());
        for (index, call, why) in refused {
            out.push_str(&format!(
                "    {}  {}'s {}, {why}; {}\n",
                waits::date(call.asked),
                self.name(&call.seat),
                waits::tool(call),
                self.recovery(index, call).words()
            ));
        }
        out
    }

    /// What came of the refused `call`, at `index` among every call: what the seat's next
    /// call met.
    fn recovery(&self, index: usize, call: &Call) -> Recovery<'a> {
        let next = self
            .calls
            .iter()
            .enumerate()
            .filter(|(at, later)| {
                later.seat == call.seat && (later.asked, *at) > (call.asked, index)
            })
            .min_by_key(|(at, later)| (later.asked, *at))
            .map(|(_, later)| later);
        match next {
            None => Recovery::NoLaterCall,
            Some(next) if next.client_ended() => Recovery::Ended,
            Some(next) if next.refusal().is_some() => Recovery::RefusedAgain(next),
            Some(next) => Recovery::Recovered(next),
        }
    }

    /// What the whole sitting's calls counted, each counted in the beat `placed` gives it.
    fn totals(&self, placed: &[(u64, usize, &Call)]) -> String {
        let calls = self.calls;
        let mut out = String::new();
        let woke: Vec<&Call> = calls.iter().filter(|call| call.woken()).collect();
        out.push_str(&format!("  Wakes: {}.\n", self.tally(&woke)));
        let lone = woke
            .iter()
            .filter(|call| alone_owed(call).is_some())
            .count();
        out.push_str(&format!(
            "  Wakes while one PC alone owed its say: {lone}.\n"
        ));
        let owing = calls.iter().filter(|call| call.waited_owing()).count();
        out.push_str(&format!(
            "  Waits while the seat owed a response: {owing}.\n"
        ));
        let held = calls.iter().filter(|call| call.for_its_answer).count();
        out.push_str(&format!("  {HELD_FOR_ITS_ANSWER}: {held}.\n"));
        let unread = calls.iter().filter(|call| call.unread).count();
        if unread > 0 {
            out.push_str(&format!(
                "  Answers whose beat the diagnostics could not read: {unread}, so whose say was \
                 owed when they were answered is not known.\n"
            ));
        }
        let refused: Vec<(usize, &Call)> = placed
            .iter()
            .filter(|(_, _, call)| call.refusal().is_some())
            .map(|(_, index, call)| (*index, *call))
            .collect();
        let recovered = refused
            .iter()
            .filter(|(index, call)| matches!(self.recovery(*index, call), Recovery::Recovered(_)))
            .count();
        out.push_str(&format!(
            "  Refusals: {}; recovered: {recovered}.\n",
            refused.len()
        ));
        // A client's ending is no refusal. After the scene's end it is expected, as when
        // the seats' windows are closed; before it, it is when the scene lost the seat.
        let leaves = || calls.iter().filter(|call| call.client_ended());
        let during: Vec<String> = leaves()
            .filter(|call| !call.ended)
            .map(|call| format!("{} at {}", self.name(&call.seat), waits::date(call.asked)))
            .collect();
        let after: Vec<String> = leaves()
            .filter(|call| call.ended)
            .map(|call| self.name(&call.seat).to_owned())
            .collect();
        out.push_str(&format!(
            "  Clients that ended while the scene went on: {}.\n",
            or_none(&list(&during))
        ));
        out.push_str(&format!(
            "  Clients that ended after the scene ended: {}.\n",
            or_none(&list(&after))
        ));
        let first = calls.iter().map(|call| call.asked).min();
        let last = calls.iter().map(|call| call.answered).max();
        out.push_str(&match first.zip(last) {
            Some((first, last)) => format!(
                "  The seats' calls ran from {} to {}, {}.\n",
                waits::date(first),
                waits::date(last),
                waits::duration(last.saturating_sub(first))
            ),
            None => "  No seat's session called the table.\n".to_owned(),
        });
        out
    }
}

/// The label of a PC's waits for the answer to its own question while its say was owed,
/// which the table held rather than answering them at once.
const HELD_FOR_ITS_ANSWER: &str = "Waits for the answer to its own question while its say was owed";

/// The one PC whose say was owed when `call` was answered, if one alone's was.
fn alone_owed(call: &Call) -> Option<&String> {
    match &call.says_owed[..] {
        [one] => Some(one),
        _ => None,
    }
}

/// How many wakes came while one PC alone owed its say, and whose, in words.
fn alone_owed_words(lone: &[&String]) -> String {
    let mut whose: Vec<(&String, usize)> = Vec::new();
    for &pc in lone {
        match whose.iter_mut().find(|(known, _)| *known == pc) {
            Some((_, times)) => *times += 1,
            None => whose.push((pc, 1)),
        }
    }
    match &whose[..] {
        [] => "none.".to_owned(),
        [(pc, _)] => format!("{}, while {pc}'s was owed.", lone.len()),
        _ => {
            let each: Vec<String> = whose
                .iter()
                .map(|(pc, times)| format!("{times} while {pc}'s was owed"))
                .collect();
            format!("{}: {}.", lone.len(), list(&each))
        }
    }
}

/// `beats`' numbers in words, or `none`.
fn numbered(beats: &[u64]) -> String {
    let words: Vec<String> = beats.iter().map(u64::to_string).collect();
    match words.len() {
        0 => "none".to_owned(),
        1 => format!("beat {}", words[0]),
        _ => format!("beats {}", list(&words)),
    }
}

/// What the whole sitting saw and counted in its record.
fn sitting(beats: &[Beat], scene: &Scene) -> String {
    let mut out = String::from("\nThe sitting:\n");
    let resolved = beats.iter().filter(|beat| beat.resolved(scene)).count();
    out.push_str(&format!(
        "  Beats opened: {}; resolved: {resolved}.\n",
        beats.len()
    ));
    let seen = |label: &str, found: &[u64]| {
        let found = if found.is_empty() {
            "not seen".to_owned()
        } else {
            numbered(found)
        };
        format!("  {label}: {found}.\n")
    };
    let where_ = |keep: &dyn Fn(&Beat) -> bool| -> Vec<u64> {
        beats
            .iter()
            .filter(|beat| keep(beat))
            .map(|beat| beat.number)
            .collect()
    };
    out.push_str(&seen(
        "A beat with attempts from two PCs resolved in the order declared",
        &where_(&|beat| beat.resolved_in_order() == Some(true)),
    ));
    let disordered = where_(&|beat| beat.resolved_in_order() == Some(false));
    if !disordered.is_empty() {
        out.push_str(&format!(
            "  Attempts resolved out of the order declared: {}.\n",
            numbered(&disordered)
        ));
    }
    out.push_str(&seen(
        "A check rolled and narrated",
        &where_(&|beat| {
            beat.attempts.iter().any(|attempt| {
                attempt.resolved && attempt.check.as_ref().is_some_and(|c| c.roll.is_some())
            })
        }),
    ));
    let total = |each: &dyn Fn(&Beat) -> usize| beats.iter().map(each).sum::<usize>();
    let some = |number: usize| {
        if number == 0 {
            "not seen".to_owned()
        } else {
            number.to_string()
        }
    };
    out.push_str(&format!(
        "  A question answered: {}.\n",
        some(total(&|beat| beat.answered))
    ));
    out.push_str(&format!(
        "  A pass: {}.\n",
        some(total(&|beat| beat.passes.len()))
    ));
    let mut three = Vec::new();
    for beat in beats {
        for pc in scene.pcs {
            let asked = beat.questions.iter().filter(|asker| *asker == pc.name);
            if asked.count() as u64 >= QUESTIONS {
                three.push(format!("{} in beat {}", pc.name, beat.number));
            }
        }
    }
    out.push_str(&format!(
        "  Questions that reached three in a beat: {}.\n",
        or_none(&list(&three))
    ));
    let clarified = total(&|beat| {
        beat.attempts
            .iter()
            .filter(|attempt| attempt.clarified.is_some())
            .count()
    });
    let withdrawn = total(&|beat| {
        beat.attempts
            .iter()
            .filter(|attempt| attempt.withdrawn)
            .count()
    });
    out.push_str(&format!("  Clarifications: {clarified}.\n"));
    out.push_str(&format!("  Withdrawals: {withdrawn}.\n"));
    out.push_str(&format!(
        "  Beats without narration: {}.\n",
        numbered(&where_(&|beat| !beat.narrated))
    ));
    out
}
