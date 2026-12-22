//! `scripts/seat-windows`: the client windows of a table's handed-over seats in tmux,
//! instead of a terminal for each, for a table the owner runs with `campaign-table`. It
//! opens, types to, inspects and closes each client through [`crate::clients`], as a
//! sitting does. The script's comment says what each command does; the words it prints
//! are these.

use crate::clients::{Heard, PATIENCE, Start, Terminals};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "usage: scripts/seat-windows open [--resume] [SEAT...] [--store PATH]
       scripts/seat-windows swap SEAT [--store PATH]
       scripts/seat-windows close [--store PATH]";

/// The table the windows are for, and the programs they run.
struct Table {
    /// The table's private data folder, where its launch files lie.
    data: PathBuf,
    /// The store's name without its extension, which starts each launch file's name.
    name: String,
    store: PathBuf,
    terminals: Terminals,
    launcher: PathBuf,
    inspector: PathBuf,
    start: Start,
}

/// Run `seat-windows` with `args`, the script's own.
pub fn run(args: impl IntoIterator<Item = String>) -> ExitCode {
    let usage = || {
        eprintln!("{USAGE}");
        ExitCode::from(2)
    };
    let mut args = args.into_iter();
    let command = args.next().unwrap_or_default();
    let mut store = None;
    let mut start = Start::Fresh;
    let mut seats = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--store" => match args.next() {
                Some(path) => store = Some(PathBuf::from(path)),
                None => return usage(),
            },
            "--resume" => start = Start::Resumed,
            flag if flag.starts_with('-') => return usage(),
            _ => seats.push(arg),
        }
    }
    let fits = match command.as_str() {
        "open" => true,
        "swap" => seats.len() == 1 && start == Start::Fresh,
        "close" => seats.is_empty() && start == Start::Fresh,
        _ => false,
    };
    if !fits {
        return usage();
    }
    if Command::new("tmux").arg("-V").output().is_err() {
        eprintln!("seat-windows needs tmux.");
        return ExitCode::FAILURE;
    }
    let store = match store {
        Some(store) => store,
        None => match crate::private::data_folder() {
            Ok(data) => data.join("original-scene.sqlite"),
            Err(why) => {
                eprintln!("seat-windows: {why}");
                return ExitCode::FAILURE;
            }
        },
    };
    let table = Table::of(&store, start);
    let status = match command.as_str() {
        "open" => {
            let status = table.open_all(seats);
            println!("{}", table.terminals.watching());
            status
        }
        "swap" => {
            let status = table.swap(&seats[0]);
            println!("{}", table.terminals.watching());
            status
        }
        _ => {
            let open = table.terminals.windows();
            for seat in table.terminals.close(&open) {
                eprintln!(
                    "seat-windows: {seat}'s client did not end at Ctrl-C; ending its window."
                );
            }
            table.terminals.end();
            println!(
                "seat-windows: closed {} window(s) and ended their tmux server.",
                open.len()
            );
            true
        }
    };
    if status {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

use std::process::Command;

impl Table {
    fn of(store: &Path, start: Start) -> Self {
        let store = std::path::absolute(store).unwrap_or_else(|_| store.to_owned());
        let data = store.parent().unwrap_or(Path::new("/")).to_owned();
        let file = store
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let name = match file.rfind('.') {
            Some(dot) if dot > 0 => file[..dot].to_owned(),
            _ => file,
        };
        let beside = std::env::current_exe()
            .unwrap_or_default()
            .with_file_name("campaign-seat");
        let launcher = std::env::var_os("CAMPAIGN_SEAT")
            .filter(|program| !program.is_empty())
            .map_or(beside, PathBuf::from);
        let inspector = std::env::var_os("CAMPAIGN_SEAT_INSPECTOR")
            .filter(|program| !program.is_empty())
            .map_or_else(|| launcher.clone(), PathBuf::from);
        Self {
            data,
            name,
            terminals: Terminals::of(&store),
            store,
            launcher,
            inspector,
            start,
        }
    }

    /// The seats with a launch file beside the store, in order.
    fn handed_over(&self) -> Vec<String> {
        let mut seats: Vec<String> = self
            .launch_files()
            .into_iter()
            .map(|(seat, _, _)| seat)
            .collect();
        seats.sort();
        seats.dedup();
        seats
    }

    /// Every launch file beside the store: its seat, its controller epoch and its path.
    fn launch_files(&self) -> Vec<(String, u64, PathBuf)> {
        let prefix = format!("{}.", self.name);
        std::fs::read_dir(&self.data)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let file = entry.file_name().to_string_lossy().into_owned();
                let rest = file.strip_prefix(&prefix)?.strip_suffix(".seat")?;
                let (seat, epoch) = rest.split_once('.')?;
                let seat_like = !seat.is_empty()
                    && seat
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-".contains(c));
                let epoch_like = !epoch.is_empty() && epoch.chars().all(|c| c.is_ascii_digit());
                (seat_like && epoch_like).then(|| {
                    (
                        seat.to_owned(),
                        epoch.parse().unwrap_or(u64::MAX),
                        entry.path(),
                    )
                })
            })
            .collect()
    }

    /// The newest launch file of `seat`, for its latest controller epoch.
    fn newest(&self, seat: &str) -> Option<(u64, PathBuf)> {
        self.launch_files()
            .into_iter()
            .filter(|(each, _, _)| each == seat)
            .max_by_key(|(_, epoch, _)| *epoch)
            .map(|(_, epoch, file)| (epoch, file))
    }

    /// Wait for a launch file of `seat` newer than controller epoch `after`.
    fn awaited(&self, seat: &str, after: Option<u64>) -> Option<PathBuf> {
        let started = Instant::now();
        loop {
            if let Some((epoch, file)) = self.newest(seat)
                && after.is_none_or(|after| epoch > after)
            {
                return Some(file);
            }
            if started.elapsed() >= PATIENCE {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }

    fn open_all(&self, mut seats: Vec<String>) -> bool {
        if seats.is_empty() {
            seats = self
                .handed_over()
                .into_iter()
                .filter(|seat| {
                    self.newest(seat).is_some_and(|(_, file)| {
                        std::fs::read_to_string(&file).is_ok_and(|text| {
                            serde_json::from_str::<serde_json::Value>(&text)
                                .is_ok_and(|launch| launch["client"].is_string())
                        })
                    })
                })
                .collect();
            if seats.is_empty() {
                eprintln!(
                    "seat-windows: no seat beside {} is handed over to a client.",
                    self.store.display()
                );
                return false;
            }
        }
        self.open(&seats)
    }

    /// Open a window for each of `seats`, and type each launcher's line once it is ready.
    /// Every window starts before any is waited for, and each is waited for on its own, so
    /// the seats start together and one slow seat holds back no other's line.
    fn open(&self, seats: &[String]) -> bool {
        // An inspector that cannot run would fail every seat's inspection as if a passage
        // of another's documents had reached it.
        for program in [&self.launcher, &self.inspector] {
            if !executable(program) {
                eprintln!(
                    "seat-windows: nothing to run at {}; build it with cargo build --locked -p \
                     campaign-table",
                    program.display()
                );
                return false;
            }
        }
        let captures = Captures::new();
        let mut arriving = Vec::new();
        for seat in seats {
            let Some(file) = self.awaited(seat, None) else {
                eprintln!(
                    "seat-windows: no launch file for {seat} beside {}.",
                    self.store.display()
                );
                return false;
            };
            if self.terminals.is_open(seat) {
                eprintln!(
                    "seat-windows: {seat} already has a window; close its client first, or swap \
                     it after a hand-over."
                );
                return false;
            }
            match self
                .terminals
                .open(seat, &self.launcher, self.start, &file, &captures.0)
            {
                Ok(opened) => arriving.push(opened),
                Err(why) => {
                    eprintln!("seat-windows: {why}");
                    return false;
                }
            }
            println!(
                "seat-windows: opened {seat}'s window: {} {} {}",
                self.launcher.display(),
                self.start.flag(),
                crate::admission::shell_word(file.display())
            );
        }
        std::thread::scope(|scope| {
            let waiting: Vec<_> = arriving
                .iter()
                .map(|arriving| scope.spawn(move || self.arrive(arriving)))
                .collect();
            // Every seat is waited for, whichever went wrong first.
            let well: Vec<bool> = waiting
                .into_iter()
                .map(|waiting| waiting.join().unwrap_or(false))
                .collect();
            well.into_iter().all(|each| each)
        })
    }

    /// Wait for one seat's client, saying what becomes of it: whether all went well.
    fn arrive(&self, arriving: &crate::clients::Arriving) -> bool {
        let seat = arriving.seat.as_str();
        let mut well = true;
        self.terminals.arrive(
            arriving,
            &self.inspector,
            PATIENCE,
            &|| false,
            &mut |heard| match heard {
                Heard::Inspected(true) => {
                    println!("seat-windows: {seat}'s inspection after its first call passed.");
                }
                Heard::Inspected(false) => {
                    well = false;
                    complain(&format!(
                        "seat-windows: {seat}'s inspection after its first call failed: stop the \
                         run, as \"What stops the run\" in docs/runbooks/free-play-rehearsal.md \
                         says. Read its report with: {} --inspect {}",
                        self.inspector.display(),
                        quoted(&arriving.file)
                    ));
                }
                Heard::Up(Some(line)) => println!("seat-windows: {seat} is up; typed: {line}"),
                Heard::Up(None) => {
                    println!("seat-windows: {seat} is up; its client took its opening at launch.");
                }
                Heard::EndedBeforeCalling => {
                    well = false;
                    let newest = self.newest(seat).map(|(_, file)| file).unwrap_or_default();
                    complain(&format!(
                        "seat-windows: {seat}'s launcher ended before its session was ready. Run \
                         it by hand to see why:\n  {} {} {}",
                        self.launcher.display(),
                        self.start.flag(),
                        quoted(&newest)
                    ));
                }
                Heard::NotReady(missing) => {
                    well = false;
                    complain(&format!(
                        "seat-windows: {seat} was not ready after {} seconds: {missing}. Its \
                         window stays open.",
                        PATIENCE.as_secs()
                    ));
                }
                // Told only by `Terminals::first_call`, which seat-windows does not wait for.
                Heard::Called | Heard::Silent => {}
            },
        );
        well
    }

    /// After `/hand-over SEAT=CLIENT`, wait for the seat's new launch file, close its
    /// window and open one for its new controller.
    fn swap(&self, seat: &str) -> bool {
        let current = self.terminals.epoch(seat).unwrap_or(0);
        if self.awaited(seat, Some(current)).is_none() {
            eprintln!(
                "seat-windows: no new launch file for {seat} beside {}; hand it over first.",
                self.store.display()
            );
            return false;
        }
        if self.terminals.is_open(seat) {
            for seat in self.terminals.close(&[seat.to_owned()]) {
                eprintln!(
                    "seat-windows: {seat}'s client did not end at Ctrl-C; ending its window."
                );
            }
        }
        self.open(&[seat.to_owned()])
    }
}

/// Print `text` and a line's end on the error stream in one write. The seats are waited for
/// side by side, and `eprintln!` writes a line in pieces, between which what another seat's
/// wait prints can land.
fn complain(text: &str) {
    let _ = std::io::stderr().write_all(format!("{text}\n").as_bytes());
}

/// `path` as one word for the shell, always quoted, as the script printed it.
fn quoted(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}

/// Whether `program` is a file this process may run.
fn executable(program: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(program)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// A folder of this run's own for the lines the launchers show, removed when it ends.
pub struct Captures(pub PathBuf);

impl Captures {
    pub fn new() -> Self {
        let folder = std::env::temp_dir().join(format!(
            "campaign-captures-{}-{}",
            std::process::id(),
            crate::key::fresh(8)
        ));
        let _ = crate::private::make_folder(&folder);
        Self(folder)
    }
}

impl Default for Captures {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Captures {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
