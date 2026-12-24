//! The owner's text interface: one seat that is still the owner's, a PC or the GM,
//! played by typing. The seat's view is the one its tools give an agent session; the
//! owner alone also sees who controls each seat, and changes it: they hand a seat to an
//! agent session, take it back, or play another of their own.

use crate::admission::Client;
use crate::beats::Say;
use crate::handing::Handing;
use crate::table::{Again, Caller, Controller, Lapse, Refused, Table};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PC_HELP: &str = "Type what your PC says to everyone who hears you, `/tell NAME WORDS` to say \
                       it privately to one companion (the GM hears it too), `/choose N` to \
                       answer with option N, `/dossier` or `/dossier SECTION` to read more of \
                       what is written about your PC, `/stop` to end the scene for the party, \
                       or `/quit` to leave the table.";

const FREE_PC_HELP: &str = "Have your PC's say in the open beat whole, on one line: what they \
                            say, if anything, then `/attempt WHAT` or `/pass`. Everyone in \
                            the same place sees what you attempt; `/hidden WHAT`, after it or \
                            in its place, is what only the GM is told of it. Begin the say with \
                            `/tell NAME` to whisper the words to one companion who is with your \
                            PC (the GM hears them too, and anyone else there sees that the two \
                            of you whisper). Before your say and after it, until the next beat \
                            opens, `/ask QUESTION` asks the GM a question out of character, \
                            which only you and the GM see; it is not your say, and you have \
                            three in each beat. When the GM \
                            asks about your attempt, `/answer WORDS` answers it and \
                            `/withdraw` withdraws the attempt; when it calls a check on your \
                            attempt, `/roll` rolls the dice and `/withdraw` withdraws the \
                            attempt. `/dossier` or `/dossier SECTION` reads more of what is \
                            written about your PC, `/stop` ends the scene for the party, and \
                            `/quit` leaves the table.";

/// What the owner alone is told while a scene of free play has no GM.
const WAITS_FOR_GM: &str = "Only you see this: the scene waits for a GM. Hand the GM's seat \
                            over: /hand-over gm=claude or gm=codex, or /hand-over gm for a \
                            stand-in you drive by hand.";

const GM_HELP: &str = "Type what you narrate, `/pose QUESTION` to pose the open decision, \
                       `/outcome WORDS` to narrate what follows a choice, `/stop` to end the \
                       scene for the party, or `/quit` to leave the table.";

const SEATS_HELP: &str = "`/seats` shows who plays each seat, `/sit SEAT` plays another of your \
                          seats here, `/hand-over SEAT=claude` or `=codex` gives a seat to an agent \
                          session once its client passes its checks, `/hand-over SEAT` gives it to a \
                          stand-in you drive by hand, and `/take-back SEAT` plays a seat you \
                          handed over here.";

/// What the owner is told at their first `/quit` while a seat is handed over and the scene
/// has not ended, instead of leaving.
const QUIT_LEAVES_OPEN: &str = "Quitting leaves the scene where it is, for the table to find \
                                when it runs again. Any session playing a seat you handed over \
                                stays open, waiting for the table. `/stop` ends the scene \
                                for the party. `/quit` again leaves now.";

/// The console's one command for the window: free play's seat played in a window instead.
const WINDOW_HELP: &str = "`/window` opens a window that plays your seat instead of this \
                           console; closing it plays the seat here again.";

/// A line the owner typed, read as its command and the words after it.
pub(crate) fn command_of(line: &str) -> (&str, &str) {
    let line = line.trim();
    let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
    (command, rest.trim())
}

/// What the owner may type, at the console or at a sitting's terminal, to change who plays
/// a seat or to end the scene: both read it here, in the same words.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Change<'a> {
    /// `/hand-over SEAT=CLIENT`, or `/hand-over SEAT`, which names no client.
    HandOver {
        seat: &'a str,
        client: Option<&'a str>,
    },
    /// `/take-back SEAT`.
    TakeBack(&'a str),
    /// `/sit SEAT`.
    Sit(&'a str),
    /// `/stop`.
    Stop,
}

/// The command is one of [`Change`]'s, but it names no seat, or `/stop` has words after it:
/// the owner is shown what they may type.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Unread;

impl<'a> Change<'a> {
    /// The change `command`, with `rest` after it, asks for; `None` when it is none of these
    /// commands.
    pub(crate) fn read(command: &str, rest: &'a str) -> Option<Result<Self, Unread>> {
        let seat = || Some(rest).filter(|seat| !seat.is_empty()).ok_or(Unread);
        Some(match command {
            "/hand-over" => seat().map(|named| match named.split_once('=') {
                Some((seat, client)) => Change::HandOver {
                    seat,
                    client: Some(client),
                },
                None => Change::HandOver {
                    seat: named,
                    client: None,
                },
            }),
            "/take-back" => seat().map(Change::TakeBack),
            "/sit" => seat().map(Change::Sit),
            "/stop" if rest.is_empty() => Ok(Change::Stop),
            "/stop" => Err(Unread),
            _ => return None,
        })
    }
}

/// The client `name` names, or the words that say there is none.
pub(crate) fn client_named(name: &str) -> Result<Client, String> {
    Client::named(name).ok_or_else(|| format!("There is no client {name}; name claude or codex.\n"))
}

/// The owner at the console, playing `seat`.
pub struct Console {
    seat: String,
    /// How much of the seat's history the owner has been shown.
    shown: usize,
    /// The revision of the open work the owner was last shown, if it was theirs.
    revision: Option<u64>,
    /// Whether the owner's seat had had its say when they were last shown it, and what
    /// would give its line back.
    had_its_say: Option<Again>,
    /// In free play, the beat the owner was last shown: the last to open, or the first while
    /// none has.
    beat: Option<u64>,
    /// Where the running table launches the seats the owner hands over.
    handing: Option<Handing>,
    /// How the owner brings each handed-over seat's session back.
    resumes: HashMap<String, Resume>,
    /// Where the console opens a window for the seat the owner plays.
    windowing: Option<Windowing>,
    /// Whether a window played the owner's seat when the owner was last shown it.
    in_window: bool,
    /// Whether the owner's last line was a `/quit` they were told what quitting leaves
    /// open about, so that `/quit` now leaves.
    told_of_quitting: bool,
}

/// How the console opens a window for the seat the owner plays: the window program, with a
/// launch file in the table's private data folder that says where the table listens and what
/// the window joins with.
#[derive(Clone)]
pub struct Windowing {
    /// The window program.
    program: PathBuf,
    /// The launch file it is opened with.
    launch: PathBuf,
    /// What the window program writes, beside the launch file.
    log: PathBuf,
    /// Where the window keeps what the owner typed and has not sent, with its seat.
    drafts: PathBuf,
    /// Where the window keeps how far each seat's conversation was read: like the drafts,
    /// beside the store, so another store's history opens at its own start.
    reading: PathBuf,
    /// Where the window keeps the owner's journal, beside the store as the drafts are. The
    /// table names the file to the window and never opens it.
    journal: PathBuf,
    /// The table's socket.
    socket: PathBuf,
    /// Whether the window is a sitting's, where closing it leaves the sitting.
    sitting: bool,
}

impl Windowing {
    /// Open `program` as the window of the table kept in `store` and listening on `socket`.
    pub fn new(store: &Path, socket: &Path, program: &Path) -> Self {
        Self {
            program: program.to_owned(),
            launch: store.with_extension("window"),
            log: store.with_extension("window.log"),
            drafts: store.with_extension("drafts"),
            reading: store.with_extension("reading"),
            journal: store.with_extension("journal"),
            socket: socket.to_owned(),
            sitting: false,
        }
    }

    /// The window of a sitting, which offers to leave it: closing the window leaves too.
    /// The window runs in a process group of its own, so that an interrupt at the
    /// sitting's terminal reaches the sitting alone, which then closes the window. It is
    /// asked to stop when the thread that opened it ends, as when the sitting's command is
    /// killed outright and closes nothing itself.
    pub fn in_a_sitting(mut self) -> Self {
        self.sitting = true;
        self
    }

    /// The command that opens the window by hand.
    fn command(&self) -> String {
        format!(
            "{} --launch {}",
            crate::admission::shell_word(self.program.display()),
            crate::admission::shell_word(self.launch.display())
        )
    }

    /// Write the launch file, readable only by the owner, for the window that joins with
    /// `credential` to play `pc`, and start the window program with it.
    pub fn start(&self, credential: &str, pc: &str) -> Result<std::process::Child, String> {
        let folder = self.launch.parent().unwrap_or(Path::new("."));
        let mut launch = serde_json::json!({
            "socket": self.socket,
            "credential": credential,
            "seat": pc,
            "folder": folder,
            "drafts": self.drafts,
            "reading": self.reading,
            "journal": self.journal,
        });
        if self.sitting {
            launch["sitting"] = true.into();
        }
        crate::private::write(&self.launch, &format!("{launch}\n"))?;
        if !self.program.exists() {
            return Err(format!(
                "The window program is not built. Build it with `cargo build --locked -p \
                 campaign-window`, then open the window:\n  {}\n",
                self.command()
            ));
        }
        let log = crate::private::append(&self.log)?;
        let errors = log
            .try_clone()
            .map_err(|error| format!("cannot keep {}: {error}", self.log.display()))?;
        let mut window = Command::new(&self.program);
        window
            .arg("--launch")
            .arg(&self.launch)
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(errors);
        if self.sitting {
            use std::os::unix::process::CommandExt;
            window.process_group(0);
            // SAFETY: `prctl` is async-signal-safe, and nothing else runs in the child
            // between its fork and its exec.
            unsafe {
                window.pre_exec(|| {
                    if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) == -1 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
        window
            .spawn()
            .map_err(|error| format!("cannot open the window: {error}"))
    }

    /// Write the launch file, readable only by the owner, for the window that joins with
    /// `credential` to play `pc`, and open the window program with it: what to tell the owner.
    fn open(&self, credential: &str, pc: &str) -> Result<String, String> {
        let mut window = match self.start(credential, pc) {
            Ok(window) => window,
            // A window program that is not built is the owner's to build.
            Err(unbuilt) if !self.program.exists() => return Ok(unbuilt),
            Err(error) => return Err(error),
        };
        // The window runs beside the table; its end is collected here.
        std::thread::spawn(move || window.wait());
        Ok(format!(
            "Opening a window for {pc}. Once it opens, you play {pc} there and not here; close \
             it to play here again.\n"
        ))
    }
}

/// How the owner brings a seat's session back to the table: the commands to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resume {
    /// The client that plays the seat, if it is handed to one.
    pub client: Option<crate::admission::Client>,
    /// Signs the seats' home in again, after the client lost its sign-in.
    pub sign_in: Option<String>,
    /// Continues the seat's own session, where its client can, through the launcher.
    pub same: Option<String>,
    /// Starts a fresh session for the seat, through the launcher.
    pub fresh: Option<String>,
    /// Starts the seat server again for the stand-in the owner drives by hand.
    pub by_hand: Option<String>,
}

impl Console {
    /// The owner sits at the table as `seat`.
    pub fn sit(table: &mut Table, seat: &str) -> Self {
        table.sit(seat);
        Self {
            seat: seat.to_owned(),
            shown: 0,
            revision: None,
            had_its_say: None,
            beat: None,
            handing: None,
            resumes: HashMap::new(),
            windowing: None,
            in_window: false,
            told_of_quitting: false,
        }
    }

    /// The owner may open a window for their seat from this console, as `windowing` says.
    pub fn windowing(mut self, windowing: Windowing) -> Self {
        self.windowing = Some(windowing);
        self
    }

    /// Whether a window plays the seat the owner plays at this console.
    fn windowed(&self, table: &Table) -> bool {
        table.in_window() == Some(self.seat.as_str())
    }

    /// What the owner is shown while a window plays their seat.
    fn at_the_window(&self, table: &Table) -> String {
        let pc = self.pc(table);
        format!("You play {pc} in the window now. Close the window to play here.\n")
    }

    /// The PC of the seat the owner plays, by name, or the seat when it cannot be seen.
    fn pc(&self, table: &Table) -> String {
        table
            .view(Caller::Owner { seat: &self.seat })
            .map_or_else(|_| self.seat.clone(), |view| view.pc)
    }

    /// The owner may hand seats over from this console, launched as `handing` says.
    pub fn handing(mut self, handing: Handing) -> Self {
        self.handing = Some(handing);
        self
    }

    /// Show `resume` when the session playing `seat` stops listening.
    pub fn resume_with(&mut self, seat: &str, resume: Resume) {
        self.resumes.insert(seat.to_owned(), resume);
    }

    /// The owner's notices of seats whose sessions stopped listening since the last, with
    /// how to bring each back: nothing when none did. That a session waited while its seat
    /// owes a response, which tells how far the others have come, is shown by `/seats` alone.
    pub fn lapses(&self, table: &mut Table) -> String {
        let lapses = table.lapses();
        let controls = table.controls();
        let mut out = String::new();
        for (seat, lapse) in lapses {
            let who = controls
                .iter()
                .find(|control| control.seat == seat)
                .map_or_else(
                    || seat.to_owned(),
                    |control| crate::table::capitalized(control.pc),
                );
            let resume = self.resumes.get(seat).cloned().unwrap_or_default();
            out.push_str("Only you see this: ");
            match lapse {
                Lapse::StoppedWaiting => out.push_str(&format!(
                    "{who}'s session stopped waiting for the table. Its client ended the \
                     wait, so nothing will wake it. Its seat and any decision of its own stay \
                     as they are. If that session is still open, type in it: {}\n",
                    crate::admission::RESUMING
                )),
                Lapse::Ended => {
                    out.push_str(&format!(
                        "{who}'s session has ended. Its seat and any decision of its own stay \
                         as they are.\n"
                    ));
                    if let Some(client) = resume.client {
                        // The table cannot see why a client ended. A usage limit is one cause
                        // the owner must not answer with a paid route; a lost sign-in is
                        // another, which only signing the seats' home in again mends.
                        out.push_str(&format!(
                            "  If {} stopped at a usage limit, nothing switched to a paid \
                             route: go on with the same session once the limit resets.\n",
                            client.title()
                        ));
                    }
                    if let Some(sign_in) = resume.sign_in {
                        out.push_str(&format!(
                            "  If it lost its sign-in, sign the seats' home in again: \
                             {sign_in}\n  Then go on with the same session. The launcher's \
                             sign-in check cannot tell a sign-in the provider no longer \
                             accepts: it reads only what this machine keeps.\n"
                        ));
                    }
                    if let Some(same) = resume.same {
                        out.push_str(&format!("  To go on with the same session: {same}\n"));
                    }
                    if let Some(fresh) = resume.fresh {
                        out.push_str(&format!("  To start a fresh one: {fresh}\n"));
                    }
                    if let Some(by_hand) = resume.by_hand {
                        out.push_str(&format!("  To stand in for it by hand again: {by_hand}\n"));
                    }
                }
                // Nothing is open after the end, so no advice on bringing it back applies.
                Lapse::EndedAfterTheScene => out.push_str(&format!(
                    "{who}'s session has ended after the scene ended, as expected. Nothing at \
                     the table waits for it.\n"
                )),
            }
        }
        out
    }

    /// How to play this seat at the console, and how to change who plays which.
    pub fn help(&self) -> String {
        let play = if self.beat.is_some() {
            FREE_PC_HELP
        } else if self.seat == crate::scene::GM {
            GM_HELP
        } else {
            PC_HELP
        };
        let window = if self.windowing.is_some() && self.beat.is_some() {
            format!(" {WINDOW_HELP}")
        } else {
            String::new()
        };
        format!("{play}{window}\n{SEATS_HELP}")
    }

    /// What the owner sees before typing: anything new at the table, whom they play, who
    /// hears them and what needs their response.
    pub fn show(&mut self, table: &Table) -> String {
        self.in_window = self.windowed(table);
        if self.in_window {
            return self.at_the_window(table);
        }
        let view = match table.view(Caller::Owner { seat: &self.seat }) {
            Ok(view) => view,
            Err(refused) => {
                return format!(
                    "{} You play no seat here now: `/sit SEAT` or `/take-back SEAT` plays one.\n",
                    refused.0
                );
            }
        };
        let mut out = String::new();
        if self.shown == 0 {
            out.push_str(&format!("{}\n\n", view.scene));
            out.push_str(&crate::render::briefing(&view));
        }
        out.push_str(&self.heard(&view));
        self.revision = view.pending.as_ref().map(|pending| pending.revision);
        self.had_its_say = view.had_its_say;
        // Before the first beat opens, the table says so of what is sent for it.
        self.beat = view
            .beat
            .as_ref()
            .map(|beat| beat.players().and_then(|beat| beat.number).unwrap_or(1));
        out.push('\n');
        out.push_str(&crate::render::status(&view));
        if table.waits_for_gm() {
            out.push_str(&format!("{WAITS_FOR_GM}\n"));
        }
        out
    }

    /// The lines `view` holds that the owner has not been shown, which they are shown now.
    fn heard(&mut self, view: &crate::table::View) -> String {
        let mut out = String::new();
        for entry in view.history.iter().skip(self.shown) {
            out.push_str(&crate::render::entry(entry));
            out.push('\n');
        }
        self.shown = view.history.len();
        out
    }

    /// What is new at the table since the owner was last shown it, if anything: what
    /// other seats did that the owner's seat saw or heard, work that became theirs, or
    /// their line given back.
    pub fn news(&mut self, table: &Table) -> Option<String> {
        // A window opened or closed: the owner is told where they play, once.
        if self.windowed(table) != self.in_window {
            if self.in_window {
                let pc = self.pc(table);
                return Some(format!(
                    "The window no longer plays {pc}: you play {pc} here again.\n{}",
                    self.show(table)
                ));
            }
            return Some(self.show(table));
        }
        if self.in_window {
            return None;
        }
        let view = table.view(Caller::Owner { seat: &self.seat }).ok()?;
        let revision = view.pending.as_ref().map(|pending| pending.revision);
        (view.history.len() > self.shown
            || revision != self.revision
            || view.had_its_say != self.had_its_say)
            .then(|| self.show(table))
    }

    /// Act on one line the owner typed: what to print, or `None` when they leave.
    pub fn enter(&mut self, table: &mut Table, line: &str) -> Option<String> {
        let line = line.trim();
        // Any line but a second `/quit` in a row means a `/quit` explains again.
        let told_of_quitting = std::mem::take(&mut self.told_of_quitting);
        let caller = Caller::Owner { seat: &self.seat };
        let key = crate::key::fresh(16);
        let (command, rest) = command_of(line);
        let admin = [
            "/quit",
            "/seats",
            "/dossier",
            "/stop",
            "/hand-over",
            "/sit",
            "/take-back",
            "/window",
        ];
        // What the GM asked of the owner's attempt is answered or rolled for, or the attempt
        // withdrawn.
        if let Some(beat) = self.beat {
            let answered = match (command, rest) {
                ("/answer", "") => return Some(format!("{}\n", self.help())),
                ("/answer", words) => Some(table.answer_gm(caller, &key, beat, words)),
                ("/roll", "") => Some(table.roll_dice(caller, &key, beat)),
                ("/withdraw", "") => Some(table.withdraw_attempt(caller, &key, beat)),
                _ => None,
            };
            if let Some(answered) = answered {
                return Some(match answered {
                    Ok(text) => format!("{text}\n"),
                    Err(refused) => format!("{}\n", refused.0),
                });
            }
        }
        if let Some(beat) = self
            .beat
            .filter(|_| !line.is_empty() && !admin.contains(&command))
        {
            if let ("/ask", question) = (command, rest) {
                return Some(match table.ask_gm(caller, &key, beat, question) {
                    Ok(text) => format!("{text}\n"),
                    Err(refused) => format!("{}\n", refused.0),
                });
            }
            let Some(say) = say(table, &self.seat, line) else {
                return Some(format!("{}\n", self.help()));
            };
            return Some(match table.have_say(caller, &key, beat, &say) {
                Ok(text) => format!("{text}\n"),
                Err(refused) => format!("{}\n", refused.0),
            });
        }
        if let Some(change) = Change::read(command, rest) {
            return Some(match change {
                Err(Unread) => format!("{}\n", self.help()),
                Ok(Change::Stop) => {
                    let stopped = table.stop(caller, &key);
                    self.added(table, stopped)
                }
                Ok(Change::HandOver { seat, client }) => self.hands_over(table, seat, client),
                Ok(Change::Sit(seat)) => match table.view(Caller::Owner { seat }) {
                    Ok(_) => self.moves_to(table, seat),
                    Err(refused) => format!("{}\n", refused.0),
                },
                Ok(Change::TakeBack(seat)) => match table.take_back(seat) {
                    Ok(()) => {
                        self.resumes.remove(seat);
                        match table.view(Caller::Owner { seat }) {
                            Ok(_) => self.moves_to(table, seat),
                            // The GM's seat in free play: the owner holds it, and the
                            // console does not play it.
                            Err(refused) => {
                                format!("That seat is yours again. {}\n", refused.0)
                            }
                        }
                    }
                    Err(refused) => format!("{}\n", refused.0),
                },
            });
        }
        let answer = match (command, rest) {
            ("/quit", "") if told_of_quitting || !leaves_open(table) => return None,
            ("/quit", "") => {
                self.told_of_quitting = true;
                return Some(format!("{QUIT_LEAVES_OPEN}\n"));
            }
            ("/seats", "") => return Some(seats(table)),
            ("/dossier", section) => {
                let section = Some(section).filter(|section| !section.is_empty());
                return Some(match table.dossier(caller, section) {
                    Ok(text) => format!("{text}\n"),
                    Err(refused) => format!("{}\n", refused.0),
                });
            }
            ("/choose", option) => {
                let Ok(option) = option.parse() else {
                    return Some(format!("{option} is not an option number.\n"));
                };
                let Some(revision) = self.revision else {
                    return Some("Nothing needs your response now.\n".to_owned());
                };
                let chosen = table.choose(caller, &key, revision, option);
                return Some(self.added(table, chosen));
            }
            ("/pose" | "/outcome" | "/tell", "") => return Some(format!("{}\n", self.help())),
            ("/tell", named) => {
                let Some((to, words)) = companion(table, &self.seat, named) else {
                    return Some(format!("{}\n", self.help()));
                };
                table
                    .confide(caller, &key, self.shown, &to, &words)
                    .map_err(Refused::from)
            }
            ("/pose", question) => match self.revision {
                Some(revision) => table.pose(caller, &key, revision, question),
                None => return Some("Nothing needs your response now.\n".to_owned()),
            },
            ("/outcome", words) => match self.revision {
                Some(revision) => table.narrate_outcome(caller, &key, revision, words),
                None => return Some("Nothing needs your response now.\n".to_owned()),
            },
            ("/window", "") => return Some(self.opens_window(table)),
            ("", "") => return Some(String::new()),
            (command, _) if command.starts_with('/') => return Some(format!("{}\n", self.help())),
            _ => table
                .speak(caller, &key, self.shown, line)
                .map_err(Refused::from),
        };
        Some(match answer {
            Ok(text) => format!("{text}\n"),
            Err(refused) => format!("{}\n", refused.0),
        })
    }

    /// The answer to a choice or a stop: the lines it added to the table, which the
    /// owner's seat hears, shown once as what the owner has now heard.
    fn added(&mut self, table: &Table, answer: Result<String, Refused>) -> String {
        // While a window plays the seat, the window shows what was added.
        if self.windowed(table) {
            return match answer {
                Ok(text) => format!("{text}\n"),
                Err(refused) => format!("{}\n", refused.0),
            };
        }
        match answer.and_then(|_| table.view(Caller::Owner { seat: &self.seat })) {
            Ok(view) => self.heard(&view),
            Err(refused) => format!("{}\n", refused.0),
        }
    }

    /// The owner hands `seat` over to an agent session of the client `client` names, or,
    /// naming none, to the stand-in they drive by hand: a new controller epoch, with its
    /// launch file. A seat already handed over gets a
    /// fresh controller, whose session starts with nothing but what the table tells it.
    fn hands_over(&mut self, table: &mut Table, seat: &str, client: Option<&str>) -> String {
        let Some(handing) = &self.handing else {
            return "This console cannot hand seats over.\n".to_owned();
        };
        let client = match client.map(client_named).transpose() {
            Ok(client) => client,
            Err(words) => return words,
        };
        if let Err(refused) = table.hand_over_to(seat, client) {
            return format!("{}\n", refused.0);
        }
        let handed = table.handed_over().ok().into_iter().flatten();
        let Some(control) = handed.into_iter().find(|control| control.seat == seat) else {
            return "The table lost the seat it handed over.\n".to_owned();
        };
        let mut out = client.map_or_else(String::new, |client| {
            format!("{}\n", handing.readiness(client))
        });
        match handing.announce(&control) {
            Ok(announced) => out.push_str(&announced),
            Err(error) => out.push_str(&format!("{error}\n")),
        }
        let resume = handing.resume(&control);
        self.resumes.insert(control.seat.to_owned(), resume);
        out
    }

    /// The owner opens a window for the seat they play: the table offers it a credential,
    /// and the window program opens with it. Until the window joins, the console plays on.
    fn opens_window(&mut self, table: &mut Table) -> String {
        let Some(windowing) = &self.windowing else {
            return "This console cannot open a window.\n".to_owned();
        };
        let pc = match table.view(Caller::Owner { seat: &self.seat }) {
            Ok(view) => view.pc,
            Err(refused) => return format!("{}\n", refused.0),
        };
        match table.offer_window(&self.seat) {
            Ok(credential) => windowing
                .open(&credential, &pc)
                .unwrap_or_else(|error| format!("{error}\n")),
            Err(refused) => format!("{}\n", refused.0),
        }
    }

    /// The owner plays `seat` at the console from now on. Their own memory of the seat
    /// they leave stays with them, so the seat they now play is shown whole, by name.
    fn moves_to(&mut self, table: &mut Table, seat: &str) -> String {
        table.sit(seat);
        self.seat = seat.to_owned();
        self.shown = 0;
        self.revision = None;
        let name = table
            .view(Caller::Owner { seat })
            .map_or_else(|_| seat.to_owned(), |view| view.pc);
        format!("You now play {name} at this console. {}\n\n", self.help())
    }
}

/// The say the owner typed as `line`: what their PC says, if anything, then `/attempt
/// WHAT` for what others see, `/hidden WHAT` for what only the GM is told, or both, or
/// `/pass`, all begun with `/tell NAME` for words whispered to one companion. `None` for a
/// line that is no say. Whether it is a whole one, with an attempt or a pass and not both, is
/// the table's to judge.
fn say(table: &Table, seat: &str, line: &str) -> Option<Say> {
    let (to, line) = match line.strip_prefix("/tell ") {
        Some(named) => {
            let (to, rest) = companion(table, seat, named)?;
            (Some(to), rest)
        }
        None => (None, line.to_owned()),
    };
    let mut say = Say {
        to,
        ..Say::default()
    };
    let mut words = Vec::new();
    // The attempt's parts, each once, in the order they were typed.
    let mut parts: Vec<(&str, Vec<&str>)> = Vec::new();
    for word in line.split(' ') {
        match word {
            "/attempt" | "/hidden" => {
                if parts.iter().any(|(part, _)| *part == word) {
                    return None;
                }
                parts.push((word, Vec::new()));
            }
            "/pass" => say.pass = true,
            command if command.starts_with('/') => return None,
            word => match parts.last_mut() {
                Some((_, part)) => part.push(word),
                None if say.pass => return None,
                None => words.push(word),
            },
        }
    }
    let part = |named: &str| {
        let part = parts.iter().find(|(part, _)| *part == named);
        part.and_then(|(_, words)| joined(words))
    };
    say.words = joined(&words);
    say.attempt = part("/attempt");
    say.hidden = part("/hidden");
    Some(say)
}

/// Whether leaving the table now leaves anything open: a seat handed over, held by a
/// session or waiting for one, in a scene that has not ended.
fn leaves_open(table: &Table) -> bool {
    !table.ended()
        && table.controls().iter().any(|control| {
            matches!(
                control.controller,
                Controller::Unclaimed { .. } | Controller::Session { .. }
            )
        })
}

/// `words` joined into one text, unless they hold nothing.
fn joined(words: &[&str]) -> Option<String> {
    Some(words.join(" ")).filter(|words| !words.trim().is_empty())
}

/// The companion `named` begins with, by full or first name as the seat hears them, and
/// the words that follow. One who is elsewhere is found too, for the table to say so.
fn companion(table: &Table, seat: &str, named: &str) -> Option<(String, String)> {
    let view = table.view(Caller::Owner { seat }).ok()?;
    let lower = named.to_lowercase();
    let beat = view.beat.as_ref().and_then(|beat| beat.players());
    let elsewhere = beat.map(|beat| beat.elsewhere()).unwrap_or_default();
    view.hearers.iter().chain(&elsewhere).find_map(|name| {
        let first = name.split_whitespace().next().unwrap_or(name);
        [name.as_str(), first].into_iter().find_map(|called| {
            let rest = lower.strip_prefix(&called.to_lowercase())?;
            rest.starts_with(' ').then(|| {
                let words = named[named.len() - rest.len()..].trim();
                (called.to_owned(), words.to_owned())
            })
        })
    })
}

/// Who plays each seat: the owner's diagnostics, which no seat sees.
fn seats(table: &Table) -> String {
    let mut out = String::from("Seats (only you see this):\n");
    for control in table.controls() {
        let who = match control.controller {
            Controller::Console => "you, at this console".to_owned(),
            Controller::Window => "you, in the window".to_owned(),
            Controller::StandIn => "the scene's prepared words, while nobody holds it".to_owned(),
            Controller::Owner if control.seat == crate::scene::GM && table.waits_for_gm() => {
                "yours, and nobody plays it here: the scene waits for a GM".to_owned()
            }
            Controller::Owner => "yours, not at this console".to_owned(),
            Controller::Unclaimed { client } => format!(
                "handed over{}, no session holds it yet",
                client_name(client)
            ),
            Controller::Session {
                client,
                waiting,
                for_its_answer,
                waited_owing,
                silent_seconds,
            } => {
                let mut state = match (waiting, silent_seconds) {
                    (true, _) if for_its_answer => {
                        "waiting for the answer to its question; its say is owed".to_owned()
                    }
                    (true, _) => "waiting for the table".to_owned(),
                    (false, Some(0) | None) => "connected".to_owned(),
                    (false, Some(seconds)) => format!("connected, silent for {seconds}s"),
                };
                if waited_owing {
                    state.push_str(
                        "; it waited for the table while its response is owed, and was told so \
                         at once",
                    );
                }
                format!(
                    "handed over{}, held by a session: {state}",
                    client_name(client)
                )
            }
        };
        out.push_str(&format!(
            "  {}: {who}\n",
            crate::table::capitalized(control.pc)
        ));
    }
    // In free play, which seats hold the beat: a seat that holds it and is silent may be
    // thinking, or stuck.
    if let Some(held) = table.held_beat() {
        out.push_str(&format!("  {held}\n"));
    }
    out
}

/// The client a seat is handed to, with the model and effort its launch profile pins.
fn client_name(client: Option<Client>) -> String {
    match client {
        Some(client) => {
            let pin = client.pin();
            format!(
                " to {} on {} at {} effort",
                client.title(),
                pin.model,
                pin.effort
            )
        }
        None => String::new(),
    }
}
