//! The running table: one loop owns the table and answers the owner's console and the
//! agent seats' socket in the order their input arrives. The socket is
//! `unfolded-agent-transport`'s; each request line it carries reaches the table through
//! [`Table::receive`], the same entry point the seat's tools use in process, with the
//! reply the table may hold. A held wait whose client hangs up wakes the loop too. In a
//! sitting, what the sitting's supervisor hears, of signals, the window and the seats'
//! clients, wakes it as well.

use crate::console::Console;
use crate::supervisor::{Supervisor, Told};
use crate::table::Table;
use serde_json::json;
use std::fmt;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use unfolded_agent_transport::socket::Unclaimable;
use unfolded_agent_transport::{Protocol, Transport, Unopened, Waker};

/// What wakes the loop.
enum Arrival {
    /// A line the owner typed.
    Typed(String),
    /// The owner's input ended.
    Ended,
    /// Requests have arrived on the socket.
    Requests,
    /// The sitting's supervisor heard something.
    Told(Told),
}

/// What wakes the running table from another thread with what it was told.
#[derive(Clone)]
pub struct Wake(mpsc::Sender<Arrival>);

impl Wake {
    /// Tell the running table `told`. Once it has stopped, nothing hears it.
    pub fn tell(&self, told: Told) {
        let _ = self.0.send(Arrival::Told(told));
    }
}

/// Send each line the owner types into `input` to `typing`, then that it ended.
fn typed_into(input: impl BufRead + Send + 'static, typing: mpsc::Sender<Arrival>) {
    std::thread::spawn(move || {
        for line in input.lines() {
            let Ok(line) = line else {
                break;
            };
            if typing.send(Arrival::Typed(line)).is_err() {
                return;
            }
        }
        let _ = typing.send(Arrival::Ended);
    });
}

/// The table's words where the transport answers for it.
struct Words;

impl Protocol for Words {
    fn players(&self) -> &str {
        "Agent seats"
    }

    fn closed(&self) -> String {
        json!({"status": "closed", "reason": crate::table::CLOSED}).to_string()
    }
}

/// The table's socket for agent seats, while it is open.
pub struct Running {
    transport: Transport,
    arrivals: mpsc::Receiver<Arrival>,
    sender: mpsc::Sender<Arrival>,
}

/// Why the table's socket was not claimed.
#[derive(Debug)]
pub enum Unclaimed {
    /// A table already runs at the socket: something answers there.
    Runs(PathBuf),
    /// The socket cannot be claimed, for the reason given.
    Failed(String),
}

impl fmt::Display for Unclaimed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Runs(socket) => write!(
                f,
                "a table already runs at {}; play there or quit it first",
                socket.display()
            ),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

impl From<Unclaimed> for String {
    fn from(unclaimed: Unclaimed) -> Self {
        unclaimed.to_string()
    }
}

impl Running {
    /// Claim `socket`, a path only the owner reaches, for agent seats.
    pub fn open(socket: &Path) -> Result<Self, Unclaimed> {
        let (sender, arrivals) = mpsc::channel();
        let waking = sender.clone();
        let waker: Waker = Arc::new(move || {
            let _ = waking.send(Arrival::Requests);
        });
        let transport =
            Transport::open(socket, Words, Some(waker)).map_err(|unopened| match unopened {
                Unopened::Unclaimed(unclaimed)
                    if matches!(unclaimed.cause(), Unclaimable::Answered) =>
                {
                    Unclaimed::Runs(socket.to_owned())
                }
                other => Unclaimed::Failed(other.to_string()),
            })?;
        Ok(Self {
            transport,
            arrivals,
            sender,
        })
    }

    /// Play until the owner leaves or their input ends: the owner types `input` at
    /// `console` and reads `output`, while agent seats' requests are answered as they
    /// arrive. What the agents do that the owner's PC sees or hears is shown at once.
    pub fn play(
        self,
        table: &mut Table,
        console: &mut Console,
        input: impl BufRead + Send + 'static,
        mut output: impl Write,
    ) -> io::Result<()> {
        typed_into(input, self.sender.clone());
        write!(output, "{}{}\n> ", console.show(table), console.help())?;
        output.flush()?;
        while let Ok(arrival) = self.arrivals.recv() {
            match arrival {
                Arrival::Typed(line) => {
                    let Some(answer) = console.enter(table, &line) else {
                        break;
                    };
                    let lapses = console.lapses(table);
                    write!(output, "{answer}{lapses}{}> ", console.show(table))?;
                }
                Arrival::Ended => break,
                // Nothing tells a console's table what a sitting hears.
                Arrival::Told(_) => {}
                Arrival::Requests => {
                    self.serve(table);
                    let mut shown = console.lapses(table);
                    if let Some(news) = console.news(table) {
                        shown.push_str(&news);
                    }
                    if !shown.is_empty() {
                        write!(output, "\n{shown}> ")?;
                    }
                }
            }
            output.flush()?;
        }
        writeln!(output)?;
        // The seats' held waits are answered before the socket closes.
        table.close();
        self.transport.close();
        Ok(())
    }

    /// Answer the requests that arrived on the socket, and bring the table up to date.
    fn serve(&self, table: &mut Table) {
        for incoming in self.transport.take() {
            table.receive(&incoming.line, incoming.reply);
        }
        table.tend();
    }

    /// What wakes this table from another thread.
    pub fn wake(&self) -> Wake {
        Wake(self.sender.clone())
    }

    /// Play a sitting until it is left: the owner plays at the window `sitting` opened,
    /// while agent seats' requests are answered as they arrive, and the terminal shows
    /// `output` what the sitting says. Leaving, by any way the sitting takes, answers the
    /// held waits as when a table closes, then closes the window and the clients while the
    /// seats' requests are still answered; then the socket closes. A failed inspection
    /// stops the sitting first: every session ends as when the table closes, and the window
    /// is told that the sitting has stopped, while the table runs on until it is left. Once
    /// the scene has ended, each seat's client is closed after its session has read the
    /// ending, while the table runs on until it is left.
    pub fn sit(
        self,
        table: &mut Table,
        sitting: &mut Supervisor,
        input: impl BufRead + Send + 'static,
        mut output: impl Write,
    ) {
        typed_into(input, self.sender.clone());
        // The terminal may be gone, as when it was closed: the sitting goes on to its end.
        let mut say = |words: String| {
            if !words.is_empty() {
                let _ = output.write_all(words.as_bytes());
                let _ = output.flush();
            }
        };
        let mut closed = false;
        let mut stopped = false;
        sitting.stand(table);
        while let Ok(arrival) = self.arrivals.recv() {
            match arrival {
                Arrival::Typed(line) => say(sitting.typed(table, &line)),
                Arrival::Ended => say(sitting.leave(table, "The terminal's input ended")),
                Arrival::Requests => {
                    self.serve(table);
                    say(sitting.tended(table));
                }
                Arrival::Told(Told::Closed(closed)) => {
                    say(closed);
                    break;
                }
                Arrival::Told(told) => say(sitting.told(table, told)),
            }
            // The owner's window alone learns where the seats stand.
            sitting.stand(table);
            if sitting.is_leaving() && !closed {
                table.close();
                closed = true;
            } else if sitting.is_halted() && !stopped {
                // A failed inspection stopped the sitting: the sessions end at once, as
                // the clients close, and the window reads on.
                table.stop_sitting();
                stopped = true;
            } else {
                // Once the scene has ended, each seat's client closes as its session reads
                // the ending, or at the limit, while the window reads on.
                say(sitting.ending(table));
            }
        }
        table.close();
        self.transport.close();
        say(sitting.farewell(table));
    }
}
