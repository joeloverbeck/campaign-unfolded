//! The owner's text interface: one seat that is still the owner's, played by typing.

use crate::table::{Caller, Table};
use std::io::{self, BufRead, Write};

const HELP: &str = "Type what your PC says, `/choose N` to answer with option N, `/stop` to \
                    end the scene for the party, or `/quit` to leave the table.";

/// The owner at the console, playing the PC `seat`.
pub struct Console {
    seat: String,
    /// How much of the seat's history the owner has been shown.
    shown: usize,
    /// The revision of the decision the owner was last shown, if one needed them.
    decision: Option<u64>,
}

impl Console {
    pub fn new(seat: &str) -> Self {
        Self {
            seat: seat.to_owned(),
            shown: 0,
            decision: None,
        }
    }

    /// What the owner sees before typing: anything new at the table, their PC, who hears
    /// them and what needs their response.
    pub fn show(&mut self, table: &Table) -> String {
        let view = match table.view(Caller::Owner { seat: &self.seat }) {
            Ok(view) => view,
            Err(refused) => return format!("{}\n", refused.0),
        };
        let mut out = String::new();
        if self.shown == 0 {
            out.push_str(&format!("{}\n\n", view.scene));
        }
        for entry in view.history.iter().skip(self.shown) {
            out.push_str(&crate::render::entry(entry));
            out.push('\n');
        }
        self.shown = view.history.len();
        self.decision = view.pending.as_ref().map(|pending| pending.decision);
        out.push('\n');
        out.push_str(&crate::render::status(&view));
        out
    }

    /// Act on one line the owner typed: what to print, or `None` when they leave.
    pub fn enter(&mut self, table: &mut Table, line: &str) -> Option<String> {
        let line = line.trim();
        let caller = Caller::Owner { seat: &self.seat };
        let answer = match line.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["/quit"] => return None,
            ["/choose", option] => {
                let Ok(option) = option.parse() else {
                    return Some(format!("{option} is not an option number.\n"));
                };
                let Some(decision) = self.decision else {
                    return Some("Nothing needs your response now.\n".to_owned());
                };
                table.choose(caller, &crate::key::fresh(16), decision, option)
            }
            ["/stop"] => table.stop(caller, &crate::key::fresh(16)),
            [] => return Some(String::new()),
            [command, ..] if command.starts_with('/') => return Some(format!("{HELP}\n")),
            _ => table.speak(caller, &crate::key::fresh(16), line),
        };
        Some(match answer {
            Ok(text) => format!("{text}\n"),
            Err(refused) => format!("{}\n", refused.0),
        })
    }

    /// Play at the console: show the table, read one line, act on it, until the owner
    /// leaves or the input ends.
    pub fn run(
        &mut self,
        table: &mut Table,
        input: impl BufRead,
        mut output: impl Write,
    ) -> io::Result<()> {
        write!(output, "{}{HELP}\n> ", self.show(table))?;
        output.flush()?;
        for line in input.lines() {
            let Some(answer) = self.enter(table, &line?) else {
                break;
            };
            write!(output, "{answer}{}> ", self.show(table))?;
            output.flush()?;
        }
        writeln!(output)
    }
}
