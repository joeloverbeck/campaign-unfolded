//! The installed Claude Code and Codex, held to what they do at this table's seats, with the
//! table's own launch profile, launcher, seat server and running table, against a fake model
//! on this computer. `unfolded-client-check` runs the check and judges the clients; its
//! rustdoc says what each part shows. Here are the table's own parts: which seats play, and
//! what the table and its console must show as a client stops, ends and comes back.
//!
//! It needs the client at the version the table admits, which CI has not, so it does nothing
//! until a client is named. Run it through `scripts/check-clients`, which records a pass;
//! after a client's name, the names of parts run those alone, and nothing is recorded:
//!
//! ```sh
//! cargo test --locked -p campaign-table --test client_check -- codex sitting cloud-tasks
//! ```
//!
//! `left-alone` runs only when it is named, for it takes 33 minutes.

mod support;

use campaign_table::admission::{self, GAME, Seat, shell_word};
use campaign_table::bridge::{Launch, Role};
use campaign_table::clients::MARKER;
use serde_json::json;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use support::play::{Agent, Owner};
use support::{CLAUDE_CLOSES, assert_table_succeeds, program};
use unfolded_client_check::{Call, Check, Handed, Moment, Owner as Machine, Part, Stop, Table};
use unfolded_client_launch::Client;

/// The seat whose client is stopped as it decides, and its PC.
const STOPPED: &str = "ilse";
const STOPPED_PC: &str = "Ilse Varrow";

/// A line Ilse speaks while Garrow's session waits, so that its wait has something to bring,
/// and the GM's `get_context` carries real visible history across the table's restart.
const TABLE_LINE: &str = "Hold the horses by the bank.";

/// What `get_context` must tell the GM after that line.
const GM_SEES: [&str; 8] = [
    "You are the GM.",
    "The Ford at Hollin's Reach",
    TABLE_LINE,
    "You have heard 1 line.",
    "Needs your response (decision ",
    "Pose the decision to Ilse Varrow.",
    "Ilse Varrow's option 1: Pay the ferryman and cross tonight.",
    "Ilse Varrow's option 2: Refuse, and keep watch on the bank until the water falls.",
];

/// The seats that `launches` hand over, as `campaign-seat` starts and continues each one's
/// client. A continued session's launcher shows its words in the file `resumed` too, since
/// the client covers them.
fn handed(launches: &[PathBuf], resumed: &Path) -> Vec<Handed> {
    let launcher = program("campaign-seat");
    launches
        .iter()
        .map(|file| {
            let launch = Launch::read(file).unwrap();
            let words = |flag: &str| -> [OsString; 3] {
                [launcher.clone().into(), flag.into(), file.into()]
            };
            let resume = words("--resume").map(|word| shell_word(word.to_string_lossy()));
            Handed {
                seat: Seat {
                    name: "checked",
                    role: launch.role,
                    launch: file,
                    folder: launch.session_folder().unwrap(),
                    bridge: &launcher,
                }
                .shared(),
                fresh: words("--launch").into(),
                continued: [
                    "script".into(),
                    "-qfec".into(),
                    resume.join(" ").into(),
                    resumed.into(),
                ]
                .into(),
            }
        })
        .collect()
}

/// A seat of every role, of the scene's and of free play's, with no table running.
struct EveryRole(Vec<PathBuf>);

/// The table that those seats are of, with a name as long as a usual one: their folders are
/// then too deep to hold Claude Code's messaging socket, as those of a live run are.
const EVERY_ROLE: &str = "a-seat-of-every-role-2026-12-12";

impl EveryRole {
    fn hand_over(machine: &Machine, client: Client) -> Result<Self, String> {
        let launch = |(seat, role): (&str, Role)| {
            let folder = machine.data().join(format!("{EVERY_ROLE}.seats/{seat}-1"));
            assert!(folder.join("cc-socks/4194304.sock").as_os_str().len() >= 104);
            let file = machine.data().join(format!("{EVERY_ROLE}.{seat}.1.seat"));
            Launch {
                socket: machine.data().join("no-table.sock"),
                credential: "no-table".to_owned(),
                role,
                seat: seat.to_owned(),
                client: Some(client),
                folder: Some(folder),
            }
            .write(&file)?;
            Ok(file)
        };
        [
            ("pc", Role::Pc),
            ("gm", Role::Gm),
            ("free-pc", Role::FreePc),
            ("free-gm", Role::FreeGm),
        ]
        .into_iter()
        .map(launch)
        .collect::<Result<_, _>>()
        .map(Self)
    }
}

impl Table for EveryRole {
    fn seats(&self) -> Vec<Handed> {
        handed(&self.0, Path::new("/dev/null"))
    }

    fn release(&mut self) -> Result<String, String> {
        Err("no table runs".to_owned())
    }

    fn reopen(&mut self) -> Result<Vec<String>, String> {
        Err("no table runs".to_owned())
    }

    fn judge(&mut self, _: usize, _: Moment) -> Vec<String> {
        Vec::new()
    }
}

/// The GM's place among the seats that a sitting hands over.
const GM: usize = 1;

/// A running table with seats handed over to one client.
struct Running {
    client: Client,
    part: Part,
    env: Vec<(String, String)>,
    kept: PathBuf,
    /// `None` only while the table is closed to open again.
    table: Option<Owner>,
    /// The launch files of the seats handed over.
    launches: Vec<PathBuf>,
    /// The owner's seat diagnostics before any client started.
    before: String,
    /// What `get_context` told the last session that looked, of the seat it is kept for.
    looked: Option<(usize, String)>,
    /// Whether the table closed and opened again, so that the next session is continued.
    reopened: bool,
    /// Where a continued session's launcher shows its words.
    resumed: PathBuf,
}

impl Running {
    fn open(machine: &Machine, client: Client, part: Part) -> Self {
        let env = machine.env();
        let name = client.name();
        let (mine, given): (&str, &[&str]) = match part {
            Part::Stopped(_) => ("garrow", &[STOPPED]),
            _ => (STOPPED, &["garrow", "gm"]),
        };
        let over: Vec<String> = given.iter().map(|seat| format!("{seat}={name}")).collect();
        let mut args = vec!["--seat", mine];
        for over in &over {
            args.extend(["--hand-over", over]);
        }
        let mut table = Owner::launch_in(&args, env.clone());
        let launches = given
            .iter()
            .map(|_| {
                table.sees(&format!(
                    "Start its {} session in a terminal of its own:\n",
                    client.title()
                ));
                table.sees("campaign-seat --launch ");
                PathBuf::from(table.sees("\n").trim())
            })
            .collect();
        table.sees("> ");
        let before = table.seats();
        Self {
            client,
            part,
            env,
            kept: machine.kept().to_owned(),
            table: Some(table),
            launches,
            before,
            looked: None,
            reopened: false,
            resumed: machine.kept().join("resumed.txt"),
        }
    }

    fn table(&mut self) -> &mut Owner {
        self.table.as_mut().expect("The table runs")
    }

    /// What is wrong as `seat` looked with `get_context`, which told it `told`.
    fn looked(&mut self, seat: usize, told: &str) -> Vec<String> {
        let mut problems = Vec::new();
        let earlier = self.looked.replace((seat, told.to_owned()));
        if matches!(self.part, Part::Stopped(_)) {
            if !told.contains("Needs your response (decision 1)") {
                problems.push(format!("the seat was told of no open decision: {told}"));
            }
        } else if let Some((_, earlier)) = earlier.filter(|(looked, _)| *looked == seat) {
            if told != earlier {
                problems.push(format!(
                    "get_context changed as the table closed and opened again, from\n{earlier}\n\
                     to\n{told}"
                ));
            }
        } else if seat == GM {
            for wanted in GM_SEES.iter().filter(|wanted| !told.contains(**wanted)) {
                problems.push(format!("get_context lacks {wanted:?}: {told}"));
            }
        }
        problems
    }

    /// What is wrong at the table while the stopped seat's client stays open.
    fn stopped(&mut self) -> Vec<String> {
        let held = self.table().seats();
        let mut problems = self.others_stay(&held);
        let line = stopped_seat(&held);
        if !line.contains(&format!("handed over to {}", self.client.title()))
            || line.contains("no session holds it yet")
        {
            problems.push(format!("the open session did not keep its seat:\n{held}"));
        }
        problems
    }

    /// What is wrong at the table and its console once the stopped seat's client has ended.
    fn let_go(&mut self) -> Vec<String> {
        let title = self.client.title();
        let told = self.table().sees("stay as they are.");
        let advice = self.table().sees("> ");
        let pin = admission::pin(self.client);
        let seats = self.table().until_seats(&format!(
            "{STOPPED_PC}: handed over to {title} on {} at {} effort, no session holds it yet",
            pin.model, pin.effort
        ));
        // Read before anything else calls the seat's tools.
        let waits = assert_table_succeeds(&["--waits"], self.env.clone());
        let waits = waits
            .split("\n\n")
            .find(|part| {
                part.trim_start()
                    .starts_with(&format!("{title}, seat {STOPPED}:"))
            })
            .unwrap_or_default();
        println!("The console told the owner:\n{told}{advice}\nThe seat's waits:\n{waits}");
        let (after, _) = Agent::admitted(&self.launches[0]).calls("get_context", json!({}));

        let mut problems = self.others_stay(&seats);
        let deciding = self.looked.as_ref().map(|(_, told)| told.as_str());
        if deciding != Some(&after) {
            problems.push(format!(
                "the table changed: the session saw\n{}\nand after it ended\n{after}",
                deciding.unwrap_or_default()
            ));
        }
        if !waits.contains("Idle calls besides held waits: none.") {
            problems.push(format!("the seat's diagnostics show idle calls:\n{waits}"));
        }
        let sign_in = admission::sign_in(self.client, self.launches[0].parent().unwrap());
        for (words, wanted) in [
            (
                &told,
                format!("Only you see this: {STOPPED_PC}'s session has ended.").as_str(),
            ),
            (&advice, "nothing switched to a paid route"),
            (&advice, &sign_in),
            (&advice, "--resume"),
        ] {
            if !words.contains(wanted) {
                problems.push(format!("the console did not say {wanted:?}: {words}"));
            }
        }
        problems
    }

    /// What is wrong with the seats besides the stopped one, by the diagnostics `now`.
    fn others_stay(&self, now: &str) -> Vec<String> {
        self.before
            .lines()
            .filter(|line| !line.contains(STOPPED_PC) && !now.contains(*line))
            .map(|line| format!("{line} changed:\n{now}"))
            .collect()
    }

    /// What is wrong with the words the launcher showed as it continued a session.
    fn resumed(&self) -> Vec<String> {
        let shown = std::fs::read_to_string(&self.resumed).unwrap_or_default();
        let mut wanted = vec![format!(
            "{} starts idle. {MARKER}{}",
            self.client.title(),
            GAME.returning
        )];
        if self.client == Client::ClaudeCode {
            wanted.push(CLAUDE_CLOSES.to_owned());
        }
        wanted
            .into_iter()
            .filter(|words| !shown.contains(words))
            .map(|words| {
                format!(
                    "campaign-seat --resume did not show {words:?}: {}",
                    self.resumed.display()
                )
            })
            .collect()
    }
}

/// The stopped seat's line of the owner's seat diagnostics `seats`.
fn stopped_seat(seats: &str) -> &str {
    seats
        .lines()
        .find(|line| line.trim_start().starts_with(&format!("{STOPPED_PC}:")))
        .unwrap_or_default()
}

impl Table for Running {
    fn seats(&self) -> Vec<Handed> {
        handed(&self.launches, &self.resumed)
    }

    fn release(&mut self) -> Result<String, String> {
        self.table().types(TABLE_LINE);
        self.table().sees("> ");
        Ok(TABLE_LINE.to_owned())
    }

    fn reopen(&mut self) -> Result<Vec<String>, String> {
        self.table.take().expect("The table runs").leaves();
        let mut table = Owner::launch_in(&["--seat", STOPPED], self.env.clone());
        let mut banner = table.sees("The Ford at Hollin's Reach");
        banner.push_str(&table.sees("> "));
        self.table = Some(table);
        self.reopened = true;
        Ok(self
            .launches
            .iter()
            .map(|file| format!("--resume {}", file.display()))
            .filter(|resume| !banner.contains(resume))
            .map(|resume| format!("the table opened again without showing {resume:?}:\n{banner}"))
            .collect())
    }

    fn judge(&mut self, seat: usize, moment: Moment) -> Vec<String> {
        match moment {
            Moment::Looked(told) => self.looked(seat, told),
            Moment::Stopped(_) => self.stopped(),
            Moment::Ended if matches!(self.part, Part::Stopped(_)) => self.let_go(),
            Moment::Ended if self.reopened => self.resumed(),
            _ => Vec::new(),
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(table) = self.table.take()
            && !std::thread::panicking()
        {
            let shown = table.everything();
            let _ = std::fs::write(self.kept.join("console.txt"), shown);
            table.leaves();
        }
    }
}

fn part(name: &str) -> Option<Part> {
    [
        Part::Seats,
        Part::Sitting,
        Part::Stopped(Stop::Limit),
        Part::Stopped(Stop::SignIn),
        Part::CloudTasks,
        Part::LeftAlone,
    ]
    .into_iter()
    .find(|part| part.name() == name)
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let mut words = words.iter().filter(|word| !word.starts_with('-'));
    // Cargo gives every test of the package the filter that it is run with, so another word
    // than a client's name is one of those.
    let Some(client) = words.next().and_then(|word| Client::named(word)) else {
        println!("client_check: skipped. Name an installed client to check it: claude, codex.");
        return ExitCode::SUCCESS;
    };
    let mut parts = Vec::new();
    for word in words {
        let Some(part) = part(word) else {
            eprintln!("client_check: {word} is no part of the check.");
            return ExitCode::FAILURE;
        };
        parts.push(part);
    }
    let call = |tool| Call {
        tool,
        arguments: json!({}),
    };
    let check = Check {
        game: &GAME,
        data: ".local/share/campaign-unfolded",
        marker: MARKER,
        look: call("get_context"),
        wait: call("wait_for_event"),
        table: &|machine, client, part| match part {
            Part::Seats => Ok(Box::new(EveryRole::hand_over(machine, client)?)),
            _ => Ok(Box::new(Running::open(machine, client, part))),
        },
        kept: &Path::new(env!("CARGO_TARGET_TMPDIR")).join("client-check"),
    };
    let found = if parts.is_empty() {
        check.run(client)
    } else {
        check.parts(client, &parts)
    };
    for seen in &found.seen {
        println!("{seen}");
    }
    for problem in &found.problems {
        eprintln!("client_check: {} fails: {problem}", client.name());
    }
    if !found.problems.is_empty() {
        return ExitCode::FAILURE;
    }
    if parts.is_empty() {
        println!("client_check: {} passes.", client.name());
    } else {
        println!("client_check: {} passes the parts named.", client.name());
    }
    ExitCode::SUCCESS
}
