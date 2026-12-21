//! `campaign-seat`: the stdio MCP server through which one agent session plays one
//! handed-over seat at the running table, and the launcher that starts that session.

use campaign_table::admission::{self, Host, Seat};
use campaign_table::boundary;
use campaign_table::bridge::{self, Bridge, Launch, Socket};
use campaign_table::runtime::RuntimeHold;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: campaign-seat --launch FILE
       campaign-seat --resume FILE
       campaign-seat --inspect FILE
       campaign-seat --seat FILE

FILE is the launch file the text table wrote when the owner handed the seat over; it
names the table's socket and the seat's credential.

--launch checks the client chosen for the seat and starts its session for the seat, in
this terminal: a fresh session whose only tools are the seat's. It starts nothing when
the client may not play. Codex is asked to take its seat. Claude Code starts idle, and
this shows one short line to type into its window. A Claude Code seat has no slash
commands, so `/exit` and `/quit` do not close it: press Ctrl-C twice.

--resume checks the client and continues the seat's own session where it stopped, as
when its wait was broken or its client closed: the same conversation, in the seat's
folder, for the same hand-over. The session starts idle, and this shows one short line
to type into its window to bring it back to the table.

--inspect reports, for your eyes only, what reached the seat's sessions and what they
could reach: how the launcher started the last one, its folder, the tools and words its
tool server gave, whether any fact of the scene outside its audience was found word for
word in what it was told, and the paths the live check asks the session to try. At a
private rehearsal it also looks for each passage of 8 words or more of another PC's
dossier and of the party archive's gm folder, its words in order whatever their case,
punctuation or line breaks, and says how many shorter passages, too short to show where
they came from, it did not look for. A passage not found whole is looked for by each of
its sentences and list items of 8 words or more; a shorter one, or part of a sentence,
is found only within its whole passage. It names seats, passages and lines of the seat's
record instead of quoting the party's words. It matches exact words only: a fact or
passage retold in other words is not found. It fails when anything outside the seat's
audience was found, and when there is no record of the seat's sessions to read.

--seat serves the seat's tools as an MCP server on standard input and output. A client's
session gets it from the launcher, and it serves no session the launcher did not start.
For a seat handed over without a client, it is the stand-in you drive by hand in a second
terminal, and it serves no agent session.";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("campaign-seat: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [flag, file] if flag == "--seat" => serve(&PathBuf::from(file)),
        [flag, file] if flag == "--launch" => launch(&PathBuf::from(file), false),
        [flag, file] if flag == "--resume" => launch(&PathBuf::from(file), true),
        [flag, file] if flag == "--inspect" => {
            let inspection = boundary::inspect(&PathBuf::from(file))?;
            print!("{}", inspection.report);
            match inspection.failure {
                None => Ok(()),
                Some(failure) => Err(failure.to_owned()),
            }
        }
        [help] if help == "-h" || help == "--help" => {
            eprintln!("{USAGE}");
            Ok(())
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn serve(file: &std::path::Path) -> Result<(), String> {
    let launch = Launch::read(file)?;
    let file = std::path::absolute(file)
        .map_err(|error| format!("cannot find {}: {error}", file.display()))?;
    let program =
        std::env::current_exe().map_err(|error| format!("cannot find campaign-seat: {error}"))?;
    admission::may_serve(&launch, &file, &program)?;
    let mut bridge = Bridge::new(launch.credential, unfolded_agent_players::client::session())
        .playing(launch.role);
    leave_on_signal(bridge.leaving(), launch.socket.clone())?;
    let mut socket = Socket(launch.socket);
    // The session's conversation is recorded beside its folder, for the owner's checks.
    let served = match &launch.folder {
        Some(folder) => {
            let (input, output) = boundary::recording(
                folder,
                &campaign_table::Clock::system(),
                std::io::stdin().lock(),
                std::io::stdout(),
            )?;
            bridge::serve(
                std::io::BufReader::new(input),
                output,
                &mut bridge,
                &mut socket,
            )
        }
        None => bridge::serve(
            std::io::stdin().lock(),
            std::io::stdout(),
            &mut bridge,
            &mut socket,
        ),
    };
    served.map_err(|error| error.to_string())
}

/// Leave the seat before a signal ends this process. Codex 0.177.4 quits by sending its
/// tool server `SIGTERM` with the server's input still open, so serving never reaches its
/// own leave; 0.179.0 closes the input as it sends the signal, which can end this process
/// before serving has left (both measured on 2026-12-21). Without this the owner is never
/// told the session ended, and the seat stays held. A signal this process inherited as
/// ignored stays ignored.
fn leave_on_signal(leaving: bridge::Leaving, socket: PathBuf) -> Result<(), String> {
    // SAFETY: each call gets initialised arguments, and the mask is set before this
    // process starts any thread, so every thread it starts blocks these signals and only
    // the waiting thread below receives them.
    let signals = unsafe {
        let mut signals: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut signals);
        for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
            let mut current: libc::sigaction = std::mem::zeroed();
            libc::sigaction(signal, std::ptr::null(), &mut current);
            if current.sa_sigaction != libc::SIG_IGN {
                libc::sigaddset(&mut signals, signal);
            }
        }
        if libc::pthread_sigmask(libc::SIG_BLOCK, &signals, std::ptr::null_mut()) != 0 {
            return Err("cannot hold the signals that end a session".to_owned());
        }
        signals
    };
    std::thread::spawn(move || {
        let mut signal = 0;
        // SAFETY: `signals` is initialised and `signal` is a place to write to.
        if unsafe { libc::sigwait(&signals, &mut signal) } != 0 {
            return;
        }
        leaving.leave(&mut Socket(socket));
        // End as the signal would have: unblocked here, its default action ends the process.
        // SAFETY: as above.
        unsafe {
            libc::pthread_sigmask(libc::SIG_UNBLOCK, &signals, std::ptr::null_mut());
            libc::raise(signal);
        }
        std::process::exit(128 + signal);
    });
    Ok(())
}

/// Check the seat's client and run its session in this terminal until it ends: a fresh
/// one, or the one it last left when `resuming`. Its runtime folder is then removed,
/// unless another session of the seat still runs in it.
fn launch(file: &std::path::Path, resuming: bool) -> Result<(), String> {
    let file = std::path::absolute(file)
        .map_err(|error| format!("cannot find {}: {error}", file.display()))?;
    let launch = Launch::read(&file)?;
    let client = launch
        .client
        .ok_or("no client was chosen for this seat; hand it over with =claude or =codex")?;
    let folder = launch
        .folder
        .clone()
        .ok_or("the launch file names no folder for the seat's session")?;
    let data = file.parent().ok_or("the launch file has no folder")?;
    let bridge =
        std::env::current_exe().map_err(|error| format!("cannot find campaign-seat: {error}"))?;
    // The launch file is named for its table, seat and controller epoch:
    // `<table>.<seat>.<epoch>.seat`.
    let name: String = file
        .file_stem()
        .map_or_else(|| "seat".into(), |stem| stem.to_string_lossy())
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let seat = Seat {
        name: &name,
        role: launch.role,
        launch: &file,
        folder: &folder,
        bridge: &bridge,
    };
    let host = Host::this(data);
    let session = if resuming {
        admission::resume(client, &seat, &host)
    } else {
        admission::prepare(client, &seat, &host)
    };
    let session = session.map_err(|refused| {
        format!(
            "{} may not play {} now; nothing was started.\n{}",
            client.title(),
            launch.seat,
            refused.report()
        )
    })?;
    // The session's runtime folder is held from here, and let go on every way out of this
    // function: removed once the session ends or if it cannot start.
    let hold = match session.runtime() {
        Some(runtime) => Some(RuntimeHold::take(&runtime)?),
        None => None,
    };
    boundary::started(&folder, &session, &host.clock)?;
    if let Some(words) = session.typed {
        eprintln!(
            "{} starts idle. Type this line into its window: {words}",
            client.title()
        );
    }
    if let Some(closing) = session.closing {
        eprintln!("{closing}");
    }
    // The session runs as this process's child, so that its runtime folder can be removed
    // once it ends.
    let mut child = session
        .command()
        .spawn()
        .map_err(|error| format!("cannot start {}: {error}", client.title()))?;
    // The terminal's signals are the client's to answer: this process only waits for it.
    // The child was started with them as they were.
    // SAFETY: setting a signal's disposition to ignore is always sound.
    unsafe {
        for signal in [libc::SIGINT, libc::SIGQUIT, libc::SIGHUP] {
            libc::signal(signal, libc::SIG_IGN);
        }
    }
    let status = child
        .wait()
        .map_err(|error| format!("lost {}: {error}", client.title()))?;
    // Exiting runs no destructor, so the folder is let go first.
    drop(hold);
    use std::os::unix::process::ExitStatusExt;
    match (status.code(), status.signal()) {
        (Some(0), _) => Ok(()),
        (Some(code), _) => std::process::exit(code),
        (None, Some(signal)) => std::process::exit(128 + signal),
        (None, None) => Err(format!("{} ended oddly: {status}", client.title())),
    }
}
