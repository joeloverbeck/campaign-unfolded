//! `campaign-seat`: the stdio MCP server through which one agent session plays one
//! handed-over seat at the running table, and the launcher that starts that session.

use campaign_table::admission::{self, Client, Host, Seat};
use campaign_table::boundary;
use campaign_table::bridge::{self, Bridge, Launch, Socket};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: campaign-seat --seat FILE
       campaign-seat --launch FILE
       campaign-seat --resume FILE
       campaign-seat --inspect FILE

--seat serves the seat's tools as an MCP server on standard input and output. FILE is the
launch file the text table wrote when the owner handed the seat over; it names the
table's socket and the seat's credential.

--launch checks the client chosen for the seat and starts its session for the seat, in
this terminal: a fresh session whose only tools are the seat's. It starts nothing when
the client may not play.

--resume checks the client the same way and resumes, in this terminal, the conversation
the launcher last started for the seat since it was handed over: after the client was
interrupted or stopped. Tell the resumed session to go on.

--inspect reports, for your eyes only, what reached the seat's sessions and what they
could reach: how the launcher started the last one, its folder, the tools and words its
tool server gave, whether any fact of the scene reached it outside its audience, and the
paths the live check asks the session to try. It fails when a fact reached the seat
outside its audience.";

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
            if inspection.within_audiences {
                Ok(())
            } else {
                Err("a fact reached this seat outside its audience".to_owned())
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
    let mut bridge = Bridge::new(launch.credential, unfolded_agent_players::client::session())
        .playing(launch.role);
    let mut socket = Socket(launch.socket);
    // The session's conversation is recorded beside its folder, for the owner's checks.
    let served = match &launch.folder {
        Some(folder) => {
            let (input, output) =
                boundary::recording(folder, std::io::stdin().lock(), std::io::stdout())?;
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

/// Check the seat's client and start its session in place of this process: a fresh one,
/// or, when `resume`, the conversation last started from the seat's folder.
fn launch(file: &std::path::Path, resume: bool) -> Result<(), String> {
    let file = std::path::absolute(file)
        .map_err(|error| format!("cannot find {}: {error}", file.display()))?;
    let launch = Launch::read(&file)?;
    let client = launch
        .client
        .as_deref()
        .and_then(Client::named)
        .ok_or("no client was chosen for this seat; hand it over with =claude or =codex")?;
    let folder = launch
        .folder
        .clone()
        .ok_or("the launch file names no folder for the seat's session")?;
    let data = file.parent().ok_or("the launch file has no folder")?;
    let bridge =
        std::env::current_exe().map_err(|error| format!("cannot find campaign-seat: {error}"))?;
    if resume && !boundary::started_path(&folder).exists() {
        return Err(format!(
            "No session has played {} since this hand-over, so there is none to resume. \
             Start one with:\n  {} --launch {}",
            launch.seat,
            admission::shell_word(&bridge),
            admission::shell_word(&file)
        ));
    }
    // The launch file is named for its seat: `<table>.<seat>.seat`.
    let name = file
        .file_stem()
        .and_then(|stem| std::path::Path::new(stem).extension())
        .map_or_else(
            || "seat".to_owned(),
            |seat| seat.to_string_lossy().into_owned(),
        );
    let seat = Seat {
        seat: &name,
        role: launch.role,
        launch: &file,
        folder: &folder,
        bridge: &bridge,
    };
    let host = Host::this(data);
    let session = if resume {
        admission::resume(client, &seat, &host)
    } else {
        admission::prepare(client, &seat, &host)
    }
    .map_err(|refused| {
        format!(
            "{} may not play {} now; nothing was started.\n{}",
            client.title(),
            launch.seat,
            refused.report()
        )
    })?;
    boundary::started(&folder, &session)?;
    use std::os::unix::process::CommandExt;
    let error = session.command().exec();
    Err(format!("cannot start {}: {error}", client.title()))
}
