//! `campaign-window --launch FILE`: the owner's window at the running table, which the
//! console's `/window` starts. See the library for what it shows.

fn main() -> std::process::ExitCode {
    let run =
        campaign_window::Options::parse(std::env::args().skip(1)).and_then(campaign_window::run);
    match run {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
