//! A seat's view in words, the same for the owner's console and a seat's tools.

use crate::table::{Entry, View};

pub fn entry(entry: &Entry) -> String {
    match &entry.speaker {
        Some(speaker) => format!("{speaker}: \"{}\"", entry.text),
        None => entry.text.clone(),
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

/// Whom the seat plays, who hears it and what needs its response.
pub fn status(view: &View) -> String {
    let mut out = format!("You are playing {}.\n", view.pc);
    if view.hearers.is_empty() {
        out.push_str("Nobody can hear you.\n");
    } else {
        out.push_str(&format!("Who can hear you: {}.\n", list(&view.hearers)));
    }
    match &view.pending {
        Some(decision) => {
            out.push_str(&format!(
                "Needs your response (decision {}): {}\n",
                decision.decision, decision.question
            ));
            for (number, option) in decision.options.iter().enumerate() {
                out.push_str(&format!("  {}. {option}\n", number + 1));
            }
        }
        None if view.ended => out.push_str("The scene has ended.\n"),
        None => out.push_str("Nothing needs your response now.\n"),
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

/// `count` lines, in words.
pub fn lines(count: usize) -> String {
    format!("{count} line{}", if count == 1 { "" } else { "s" })
}
