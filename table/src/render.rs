//! A seat's view in words, the same for the owner's console and a seat's tools.

use crate::beats::{
    BeatView, InPlace, Mistaken, PlayersBeat, QUESTIONS, Reply, Stage, WholeBeat, both_parts,
};
use crate::scene::Part;
use crate::table::{Entry, Kind, View};

/// What stands between the names of a PC who whispers and the companion they whisper to.
const WHISPERS: &str = "whispers to ";

/// Whether `line`, one a seat was told, is where a whisper to that seat begins, from one of
/// the PCs named `pcs`, as [`entry`] prints it. Words that only speak of a whisper are not:
/// their own speaker's name stands before them.
pub fn whispered_to_you<'a>(line: &str, pcs: impl IntoIterator<Item = &'a str>) -> bool {
    let to_you = format!(" {WHISPERS}you: ");
    let mut rests = pcs.into_iter().filter_map(|pc| line.strip_prefix(pc));
    rests.any(|rest| rest.starts_with(&to_you))
}

/// One entry of a seat's history. The GM's says in brackets which place it was told, said or
/// attempted in.
pub fn entry(entry: &Entry) -> String {
    let told = words_of(entry);
    match &entry.place {
        Some(place) if !matches!(entry.kind, Kind::Opening | Kind::Goes) => {
            format!("[{place}] {told}")
        }
        _ => told,
    }
}

/// `entries` one to a line. What the GM tells of an outcome stands under the mark that says
/// whose attempt it follows. A passage that is not marked as following it stands apart, after
/// an empty line, and the mark is told again before the outcome goes on.
pub fn entries(entries: &[Entry]) -> String {
    let mut out = String::new();
    let mut before = None;
    for line in entries {
        match before.and_then(|before| parting(before, line)) {
            None => {}
            Some(Parting::Break) => out.push('\n'),
            Some(Parting::Follows(pc)) => {
                out.push_str(&what_follows(pc));
                out.push('\n');
            }
        }
        out.push_str(&entry(line));
        out.push('\n');
        before = Some(line);
    }
    out
}

/// What stands between a passage and the entry before it.
pub enum Parting<'a> {
    /// The passage is no part of the outcome that the entry before it belongs to.
    Break,
    /// The outcome of the attempt of the PC named goes on, after a passage that was no part of it.
    Follows(&'a str),
}

/// What parts `entry` from `before`, the entry before it, where an outcome and a passage that
/// is no part of one meet.
pub fn parting<'a>(before: &Entry, entry: &'a Entry) -> Option<Parting<'a>> {
    let follows = entry.passage().then_some(entry.resolves.as_deref())?;
    let under = before.resolves.is_some() && (before.passage() || before.kind == Kind::Outcome);
    match follows {
        None if under => Some(Parting::Break),
        Some(pc) if before.passage() && !under => Some(Parting::Follows(pc)),
        _ => None,
    }
}

/// The mark over the outcome of the attempt of the PC `pc`.
fn what_follows(pc: &str) -> String {
    format!("What follows {pc}'s attempt:")
}

/// What marks a passage that not every companion beside its reader notices, if it is one: who
/// notices it, the reader and `with`, or for a reader who hides, `not_all`, only that not
/// everyone there does.
pub fn noticed_by(with: Option<&[String]>, not_all: bool) -> Option<String> {
    if not_all {
        return Some("Not everyone here notices this".to_owned());
    }
    let who = [&["you".to_owned()], with?].concat();
    Some(format!("Only {} notice this", list(&who)))
}

/// A passage of the GM's with what marks it: whom it is for, when it is not for everyone in a
/// place, and where it is heard from. The GM is told whom it was for; a player, that only
/// their PC notices it, or who else there does, or while their PC hides, that not everyone does.
fn passage(entry: &Entry) -> String {
    let heard = entry.heard_from.as_ref();
    let heard = heard.map(|from| format!("heard from {from}"));
    let to = entry.to.as_deref();
    let alone = noticed_by(entry.noticed_with.as_deref(), entry.not_noticed_by_all);
    let Some(speaker) = &entry.speaker else {
        let marks = [alone, to.map(|to| format!("To {to} alone")), heard];
        let marks: Vec<String> = marks.into_iter().flatten().collect();
        return if marks.is_empty() {
            entry.text.clone()
        } else {
            let marks = crate::table::capitalized(&marks.join(", "));
            format!("{marks}: {}", entry.text)
        };
    };
    let whose = match (heard, to) {
        (Some(heard), Some(to)) => format!("{speaker}, {heard} by {to} alone"),
        (Some(heard), None) => format!("{speaker}, {heard}"),
        (None, Some(to)) => format!("{speaker}, privately to {to}"),
        (None, None) => speaker.clone(),
    };
    let alone = alone.map(|alone| format!("{alone}. ")).unwrap_or_default();
    format!("{alone}{whose}: {}", quoted(&entry.text))
}

fn words_of(entry: &Entry) -> String {
    let speaker = entry.speaker.as_deref().unwrap_or("Someone");
    match entry.kind {
        Kind::Opening => {
            let opens = format!("Beat {} opens.", entry.beat.unwrap_or_default());
            match &entry.place {
                Some(place) => format!("{opens} Where you are: {place}."),
                None if entry.places.is_empty() => opens,
                None => format!("{opens} The places: {}.", in_each(&entry.places)),
            }
        }
        Kind::Whisper => {
            let to = entry.to.as_deref().unwrap_or("someone");
            let whispers = format!("{speaker} {WHISPERS}{to}: {}", quoted(&entry.text));
            if entry.unheard {
                format!(
                    "{whispers} ({to} is not there, and does not hear it: tell {speaker} what \
                     they notice.)"
                )
            } else {
                whispers
            }
        }
        Kind::Whispering => {
            let to = entry.to.as_deref().unwrap_or("someone");
            let whispers = format!("{speaker} {WHISPERS}{to}.");
            if entry.seen_by.is_empty() {
                format!("{whispers} You cannot make out the words.")
            } else {
                format!("{} can see that {whispers}", list(&entry.seen_by))
            }
        }
        Kind::Goes => format!(
            "{speaker} goes to \"{}\"{}.",
            entry.place.as_deref().unwrap_or_default(),
            unnoticed(entry)
        ),
        Kind::Hides => format!("{speaker} hides{}.", unnoticed(entry)),
        Kind::Notices => {
            let companion = entry.to.as_deref().unwrap_or("someone");
            if entry.place.is_some() {
                format!("{speaker} notices {companion} there.")
            } else {
                format!("{speaker} notices that {companion} is not with them.")
            }
        }
        Kind::Attempt if !entry.missed_by.is_empty() => {
            let is = if entry.missed_by.len() == 1 {
                "is"
            } else {
                "are"
            };
            format!(
                "{speaker} attempts: {} ({} {is} there and {is} not shown it: tell them what \
                 they perceive of it.)",
                entry.text,
                list(&entry.missed_by)
            )
        }
        Kind::Attempt => format!("{speaker} attempts: {}", entry.text),
        Kind::Hidden => format!("{speaker} attempts, hidden from the others: {}", entry.text),
        Kind::Pass => format!("{speaker} passes."),
        Kind::Outcome => what_follows(entry.resolves.as_deref().unwrap_or("someone")),
        Kind::Question => format!("{speaker} asks the GM: {}", entry.text),
        Kind::Answer => {
            let asker = entry.asker.as_deref().unwrap_or("someone");
            format!("{}: {}", answers(asker, entry.reply), entry.text)
        }
        Kind::Clarification => format!(
            "The GM asks about {}'s attempt: {}",
            entry.resolves.as_deref().unwrap_or("someone"),
            entry.text
        ),
        Kind::Clarified => format!("{speaker} clarifies: {}", entry.text),
        Kind::Withdrawal => {
            let visible = Some(entry.text.as_str()).filter(|text| !text.is_empty());
            let attempt = both_parts(visible, entry.hidden.as_deref());
            let withdraws = format!("{speaker} withdraws the attempt: {attempt}");
            if entry.saw_it_begin.is_empty() {
                withdraws
            } else {
                format!(
                    "{withdraws} ({} saw it begin and are not told that it was withdrawn: the \
                     GM tells them what they see of it.)",
                    list(&entry.saw_it_begin)
                )
            }
        }
        Kind::Check => format!(
            "The GM calls a check on {}'s attempt: {}. At risk: {}",
            entry.resolves.as_deref().unwrap_or("someone"),
            entry
                .check
                .as_ref()
                .map_or_else(String::new, crate::check::Check::stakes),
            entry.text
        ),
        Kind::Roll => format!(
            "{speaker} rolls {}.",
            entry
                .check
                .as_ref()
                .map_or_else(String::new, crate::check::Check::outcome)
        ),
        Kind::Narration | Kind::Speech => passage(entry),
        Kind::Said | Kind::Words => match (&entry.speaker, &entry.to) {
            (Some(speaker), Some(to)) => {
                format!("{speaker}, privately to {to}: {}", quoted(&entry.text))
            }
            (Some(speaker), None) => format!("{speaker}: {}", quoted(&entry.text)),
            (None, Some(to)) => format!("To {to} alone: {}", entry.text),
            (None, None) => entry.text.clone(),
        },
    }
}

/// That the GM answers the PC `asker`, and with which kind of answer.
pub fn answers(asker: &str, reply: Option<Reply>) -> String {
    let kind = match reply {
        Some(Reply::CanTell) => format!("What {asker} can tell"),
        Some(Reply::WouldHaveToTry) => format!("{asker} would have to try"),
        Some(Reply::CannotBeDone) => "It cannot be done".to_owned(),
        None => "The answer".to_owned(),
    };
    format!("The GM answers {asker}. {kind}")
}

/// Who did not notice that a PC went or hid, in words for the GM, if anyone.
fn unnoticed(entry: &Entry) -> String {
    if entry.unnoticed_by.is_empty() {
        String::new()
    } else {
        format!(", unnoticed by {}", list(&entry.unnoticed_by))
    }
}

/// A speaker's `words` as they are printed: in the table's quotation marks, unless they
/// open or close with quotation marks of their own, straight or curly, and so mark their
/// speech themselves. Words that quote a phrase only inside them are speech the table marks.
pub fn quoted(words: &str) -> String {
    const MARKS: [char; 3] = ['"', '\u{201c}', '\u{201d}'];
    let trimmed = words.trim();
    if trimmed.starts_with(MARKS) || trimmed.ends_with(MARKS) {
        words.to_owned()
    } else {
        format!("\"{words}\"")
    }
}

/// What reached a seat that it had not seen, told with the answer to its own request.
pub fn news_before(new: &[Entry]) -> String {
    format!("New at the table:\n{}", entries(new))
}

/// The whole view: the scene, what is written for the seat, what it has seen and heard,
/// how many lines that is, and its status.
pub fn view(view: &View) -> String {
    let mut out = format!("{}\n\n", view.scene);
    out.push_str(&briefing(view));
    out.push_str(&entries(&view.history));
    out.push_str(&format!(
        "\nYou have heard {}.\n",
        count(view.history.len(), "line")
    ));
    out.push_str(&status(view));
    out
}

/// What is written for the seat beyond the scene: the common history and, for a PC, its
/// own briefing and speech samples, which are illustrations, not events here. Nothing
/// when nothing is written.
pub fn briefing(view: &View) -> String {
    let briefing = &view.briefing;
    let pc = &view.pc;
    let mut out = String::new();
    let mut part = |heading: String, texts: &[String]| {
        if texts.is_empty() {
            return;
        }
        out.push_str(&heading);
        out.push_str("\n\n");
        for text in texts {
            out.push_str(text);
            out.push_str("\n\n");
        }
    };
    part(
        "The common history, as every seat at this table has it:".to_owned(),
        &briefing.common,
    );
    part(
        format!(
            "What is written about {pc}, for you alone. More of {pc}'s dossier is there to \
             read when a moment calls for it."
        ),
        &briefing.own,
    );
    part(samples_note(pc), &briefing.samples);
    out
}

/// What marks `pc`'s speech samples, wherever a seat reads them, as illustrations rather
/// than events at this table.
fn samples_note(pc: &str) -> String {
    format!(
        "Speech samples: each shows how {pc} might speak in other circumstances. None of them \
         happened at this table. Anyone else in them answers for themselves here, so speak and \
         act only as {pc}."
    )
}

/// A part of `pc`'s dossier as its seat reads it: speech samples under their note.
pub fn dossier_part(pc: &str, part: &Part) -> String {
    if part.samples {
        format!("{}\n\n{}", samples_note(pc), part.text)
    } else {
        part.text.clone()
    }
}

/// What is new since the seat last looked, how many lines it has heard in all, then its
/// status.
pub fn news(new: &[Entry], view: &View) -> String {
    let mut out = String::new();
    if !new.is_empty() {
        out.push_str("New at the table:\n");
        out.push_str(&entries(new));
        out.push('\n');
    }
    out.push_str(&format!(
        "You have heard {}.\n",
        count(view.history.len(), "line")
    ));
    out.push_str(&status(view));
    out
}

/// Whom the seat plays, where its PC is and who hears it, or for the GM who is where, what it
/// alone was given to know, what needs its response and, for the GM, its preparation for that.
pub fn status(view: &View) -> String {
    let mut out = if view.gm {
        "You are the GM.\n".to_owned()
    } else {
        format!("You are playing {}.\n", view.pc)
    };
    match &view.beat {
        // Whoever is in a place hears what the GM tells it, and nobody else does.
        Some(BeatView::Whole(beat)) if !beat.places.is_empty() => {
            out.push_str("Who is where:\n");
            for there in &beat.places {
                out.push_str(&format!("  - {}: {}\n", there.place, list(&there.pcs)));
            }
            if !beat.mistaken.is_empty() {
                out.push_str("Who is mistaken:\n");
            }
            for Mistaken {
                pc,
                companion,
                there,
            } in &beat.mistaken
            {
                let believed = if *there { "with them" } else { "elsewhere" };
                out.push_str(&format!(
                    "  - {pc} believes that {companion} is {believed}.\n"
                ));
            }
            if !beat.hidden.is_empty() {
                out.push_str(&format!(
                    "Not seen by whoever comes in: {}.\n",
                    list(&beat.hidden)
                ));
            }
        }
        beat => {
            let beat = beat.as_ref().and_then(BeatView::players);
            if let Some(place) = beat.and_then(|beat| beat.place.as_ref()) {
                out.push_str(&format!("Where you are: {place}.\n"));
            }
            if view.hearers.is_empty() {
                out.push_str("Nobody can hear you.\n");
            } else {
                out.push_str(&format!("Who can hear you: {}.\n", list(&view.hearers)));
            }
            let elsewhere = beat.map(PlayersBeat::elsewhere).unwrap_or_default();
            if !elsewhere.is_empty() {
                out.push_str(&format!("Elsewhere: {}.\n", list(&elsewhere)));
            }
        }
    }
    if !view.knows.is_empty() {
        out.push_str("What you know:\n");
        for fact in &view.knows {
            out.push_str(&format!("  - {fact}\n"));
        }
    }
    if let Some(beat) = &view.beat {
        out.push_str(&match beat {
            BeatView::Whole(beat) => whole_beat(beat),
            BeatView::Players(beat) => players_beat(view, beat),
        });
        if let Some(questions) = &view.questions {
            out.push_str(&questions_status(view, questions));
        }
        if let BeatView::Whole(beat) = beat {
            out.push_str(&attempts(beat));
        }
        out.push_str(&match &view.pending {
            Some(work) => format!("Needs your response: {}\n", work.question),
            None if view.ended => format!("{}\n", crate::table::SCENE_ENDED),
            None => "Nothing needs your response now.\n".to_owned(),
        });
        if !view.notes.is_empty() {
            out.push_str("Your preparation:\n");
            for note in &view.notes {
                out.push_str(&format!("  - {note}\n"));
            }
        }
        return out;
    }
    match &view.pending {
        Some(decision) => {
            out.push_str(&format!(
                "Needs your response (decision {}): {}\n",
                decision.revision, decision.question
            ));
            for (number, option) in decision.options.iter().enumerate() {
                out.push_str(&format!("  {}. {option}\n", number + 1));
            }
        }
        None if view.ended => out.push_str(&format!("{}\n", crate::table::SCENE_ENDED)),
        None => out.push_str("Nothing needs your response now.\n"),
    }
    if let Some(again) = view.had_its_say {
        out.push_str(&format!("{}\n", again.status()));
    }
    if !view.notes.is_empty() {
        out.push_str("Your preparation:\n");
        for note in &view.notes {
            out.push_str(&format!("  - {note}\n"));
        }
    }
    out
}

/// The last beat to open as a player is shown it: whether its PC has had its say, and which
/// companions have. Once it has, the words change with nothing but those.
fn players_beat(view: &View, beat: &PlayersBeat) -> String {
    if view.ended {
        return String::new();
    }
    let Some(number) = beat.number else {
        return "Beat 1 waits for the GM to open it.\n".to_owned();
    };
    let mut out = if beat.said(&view.pc) != Some(true) {
        open_beat(number)
    } else if view.pending.is_some() {
        format!("You have had your say in beat {number}.\n")
    } else {
        waits_for_the_others(number)
    };
    out.push_str(&says(&beat.those_who(true), &beat.those_who(false)));
    out
}

/// What a seat is told of beat `number` while it is open for says.
fn open_beat(number: u64) -> String {
    format!(
        "Beat {number} is open: each PC has one say, wherever they are, their words if any and \
         then an attempt or a pass.\n"
    )
}

/// What a player is told of beat `number` once it has had its say, while nothing needs it.
fn waits_for_the_others(number: u64) -> String {
    format!("You have had your say in beat {number}. The table waits for the others.\n")
}

/// The words of a seat's status that stand in it whatever happens at the table, in beat
/// `number`, and are long enough to be taken for somebody's passage.
pub fn stock(number: u64) -> String {
    open_beat(number) + &waits_for_the_others(number)
}

/// Who has had their say and whose say is owed.
fn says(said: &[String], owed: &[String]) -> String {
    let mut out = String::new();
    if !said.is_empty() {
        out.push_str(&format!("Had their say: {}.\n", list(said)));
    }
    if !owed.is_empty() {
        out.push_str(&format!("Say owed: {}.\n", list(owed)));
    }
    out
}

/// Where the beat stands, who has had their say and whose say is owed, as the GM is shown it.
fn whole_beat(beat: &WholeBeat) -> String {
    let number = beat.number;
    let mut out = match beat.stage {
        Stage::Opening => format!("Beat {number} waits for the GM to open it.\n"),
        Stage::Open => open_beat(number),
        Stage::Resolving => format!(
            "Beat {number} is being resolved: the GM resolves its attempts in the order they \
             were declared.\n"
        ),
        Stage::Ended => String::new(),
    };
    if matches!(beat.stage, Stage::Open | Stage::Resolving) {
        out.push_str(&says(&beat.said, &beat.owed));
    }
    out
}

/// The beat's attempts while the GM resolves them, and what has become of each.
fn attempts(beat: &WholeBeat) -> String {
    let mut out = String::new();
    if beat.stage == Stage::Resolving {
        out.push_str("Attempts, in the order they were declared:\n");
        let in_hand = beat.in_hand();
        for (number, attempted) in beat.attempts.iter().enumerate() {
            let state = if attempted.resolved {
                " (resolved)"
            } else if attempted.withdrawn {
                " (withdrawn)"
            } else if in_hand == Some(attempted) {
                " (in hand)"
            } else {
                ""
            };
            out.push_str(&format!(
                "  {}. {}: {}{state}\n",
                number + 1,
                attempted.by,
                attempted.in_words()
            ));
            if let Some(clarification) = &attempted.clarification {
                out.push_str(&format!("     The GM asked: {}\n", clarification.asked));
                match &clarification.answer {
                    Some(answer) => {
                        out.push_str(&format!("     {} clarified: {answer}\n", attempted.by));
                    }
                    None => out.push_str(&format!(
                        "     The table waits for {} to answer or withdraw it.\n",
                        attempted.by
                    )),
                }
            }
            if let Some(check) = &attempted.check {
                out.push_str(&format!(
                    "     The GM called a check: {}. At risk: {}\n",
                    check.stakes(),
                    check.risk
                ));
                if check.roll.is_some() {
                    out.push_str(&format!(
                        "     {} rolled {}.\n",
                        attempted.by,
                        check.outcome()
                    ));
                } else if !attempted.withdrawn {
                    out.push_str(&format!(
                        "     The table waits for {} to roll or withdraw it.\n",
                        attempted.by
                    ));
                }
            }
        }
    }
    out
}

/// A PC's count of its questions in the beat it may ask in, and the questions that wait for
/// the GM's answer that the seat may see.
fn questions_status(view: &View, questions: &crate::beats::Questions) -> String {
    let mut out = String::new();
    if let Some(beat) = questions.beat {
        out.push_str(&format!(
            "Questions you have asked the GM in beat {beat}: {} of {QUESTIONS}.\n",
            questions.asked
        ));
    }
    for waiting in &questions.waiting {
        out.push_str(&match (view.gm, waiting.number) {
            (true, Some(number)) => format!(
                "Question {number} from {} waits for your answer: {}\n",
                waiting.by, waiting.words
            ),
            _ => format!(
                "Your question waits for the GM's answer: {}\n",
                waiting.words
            ),
        });
    }
    out
}

/// Each place and who is in it, in words: `"The mill", with Ilse; "The yard", with Garrow`.
pub fn in_each(places: &[InPlace]) -> String {
    let each = places
        .iter()
        .map(|there| format!("\"{}\", with {}", there.place, list(&there.pcs)));
    each.collect::<Vec<_>>().join("; ")
}

pub fn list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// One of `names`, in words: `A`, `A or B`, `A, B or C`.
pub fn either(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// `number` of `thing`, in words, such as `1 line` or `2 lines`.
pub fn count(number: usize, thing: &str) -> String {
    format!("{number} {thing}{}", plural(number))
}

/// The ending of a plural noun counting `number`.
pub fn plural(number: usize) -> &'static str {
    if number == 1 { "" } else { "s" }
}
