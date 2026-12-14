//! A seat's view in words, the same for the owner's console and a seat's tools.

use crate::scene::Part;
use crate::table::{Entry, View};

pub fn entry(entry: &Entry) -> String {
    match (&entry.speaker, &entry.to) {
        (Some(speaker), Some(to)) => format!("{speaker}, privately to {to}: \"{}\"", entry.text),
        (Some(speaker), None) => format!("{speaker}: \"{}\"", entry.text),
        (None, Some(to)) => format!("To {to} alone: {}", entry.text),
        (None, None) => entry.text.clone(),
    }
}

/// The whole view: the scene, what is written for the seat, what it has seen and heard,
/// how many lines that is, and its status.
pub fn view(view: &View) -> String {
    let mut out = format!("{}\n\n", view.scene);
    out.push_str(&briefing(view));
    for line in &view.history {
        out.push_str(&entry(line));
        out.push('\n');
    }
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
        for line in new {
            out.push_str(&entry(line));
            out.push('\n');
        }
        out.push('\n');
    }
    out.push_str(&format!(
        "You have heard {}.\n",
        count(view.history.len(), "line")
    ));
    out.push_str(&status(view));
    out
}

/// Whom the seat plays, who hears it, what it alone was given to know, what needs its
/// response and, for the GM, its preparation for that.
pub fn status(view: &View) -> String {
    let mut out = if view.gm {
        "You are the GM.\n".to_owned()
    } else {
        format!("You are playing {}.\n", view.pc)
    };
    if view.hearers.is_empty() {
        out.push_str("Nobody can hear you.\n");
    } else {
        out.push_str(&format!("Who can hear you: {}.\n", list(&view.hearers)));
    }
    if !view.knows.is_empty() {
        out.push_str("What you know:\n");
        for fact in &view.knows {
            out.push_str(&format!("  - {fact}\n"));
        }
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
