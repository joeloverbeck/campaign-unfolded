//! A seat's view in words, the same for the owner's console and a seat's tools.

use crate::table::{Entry, View};

pub fn entry(entry: &Entry) -> String {
    match (&entry.speaker, &entry.to) {
        (Some(speaker), Some(to)) => format!("{speaker}, privately to {to}: \"{}\"", entry.text),
        (Some(speaker), None) => format!("{speaker}: \"{}\"", entry.text),
        (None, Some(to)) => format!("To {to} alone: {}", entry.text),
        (None, None) => entry.text.clone(),
    }
}

/// The whole view: the scene, what the seat has seen and heard, how many lines that is,
/// and its status.
pub fn view(view: &View) -> String {
    let mut out = format!("{}\n\n", view.scene);
    for line in &view.history {
        out.push_str(&entry(line));
        out.push('\n');
    }
    out.push_str(&format!(
        "\nYou have heard {}.\n",
        lines(view.history.len())
    ));
    out.push_str(&status(view));
    out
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
    out.push_str(&format!("You have heard {}.\n", lines(view.history.len())));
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

/// `count` lines, in words.
pub fn lines(count: usize) -> String {
    format!("{count} line{}", if count == 1 { "" } else { "s" })
}
