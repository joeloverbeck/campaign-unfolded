//! `campaign`: one command for a sitting at the window. See `usage` for what it does.

use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1).peekable();
    if args.peek().map(String::as_str) == Some("--seat-windows") {
        args.next();
        return campaign_table::seat_windows::run(args);
    }
    eprintln!("campaign: not yet");
    ExitCode::FAILURE
}
