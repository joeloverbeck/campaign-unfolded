//! `campaign-seat`: the stdio MCP server through which one agent session plays one
//! handed-over seat at the running table.

use campaign_table::bridge::{self, Bridge, Launch, Socket};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: campaign-seat --seat FILE

Serves the seat's tools as an MCP server on standard input and output. FILE is the
launch file the text table wrote when the owner handed the seat over; it names the
table's socket and the seat's credential.";

fn main() -> ExitCode {
    match serve() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("campaign-seat: {message}");
            ExitCode::FAILURE
        }
    }
}

fn serve() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = match args.as_slice() {
        [flag, file] if flag == "--seat" => PathBuf::from(file),
        [help] if help == "-h" || help == "--help" => {
            eprintln!("{USAGE}");
            return Ok(());
        }
        _ => return Err(USAGE.to_owned()),
    };
    let launch = Launch::read(&file)?;
    let mut bridge = Bridge::new(launch.credential, unfolded_agent_players::client::session())
        .playing(launch.role);
    bridge::serve(
        std::io::stdin().lock(),
        std::io::stdout(),
        &mut bridge,
        &mut Socket(launch.socket),
    )
    .map_err(|error| error.to_string())
}
