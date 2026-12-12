//! `campaign-table`: the owner's text table for the original scene, and the local socket
//! through which agent sessions play the seats the owner hands over.

use campaign_table::bridge::Launch;
use campaign_table::scene::ORIGINAL;
use campaign_table::{Caller, Console, Running, Table};
use std::fs::{DirBuilder, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// How to run the table, naming the scene's PCs.
fn usage() -> String {
    let pcs: Vec<&str> = ORIGINAL.pcs.iter().map(|pc| pc.id).collect();
    let pcs = pcs.join("|");
    format!(
        "usage: campaign-table [--pc {pcs}] [--hand-over {pcs}] [--store PATH]

Plays the original scene at a text table, as the scene's first PC unless --pc names
another. The table is kept in PATH, by default
$XDG_DATA_HOME/campaign-unfolded/original-scene.sqlite, and resumes from it. While it
runs, agent seats reach it on a socket beside PATH.

--hand-over SEAT hands that PC's seat to an agent session and shows the command that
starts the session's MCP server. A seat stays handed over when the table restarts."
    )
}

fn main() -> ExitCode {
    match play() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("campaign-table: {message}");
            ExitCode::FAILURE
        }
    }
}

fn play() -> Result<(), String> {
    let mut pc = ORIGINAL.pcs[0].id.to_owned();
    let mut store = None;
    let mut hand_over = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--pc" => pc = args.next().ok_or_else(usage)?,
            "--store" => store = Some(PathBuf::from(args.next().ok_or_else(usage)?)),
            "--hand-over" => hand_over.push(args.next().ok_or_else(usage)?),
            "-h" | "--help" => {
                println!("{}", usage());
                return Ok(());
            }
            _ => return Err(usage()),
        }
    }
    if ORIGINAL.pc(&pc).is_none() {
        return Err(format!("the scene has no PC {pc}\n{}", usage()));
    }
    if hand_over.contains(&pc) {
        return Err(format!("You play {pc}. Hand over another PC."));
    }
    let store = match store {
        Some(store) => store,
        None => private_data()?.join("original-scene.sqlite"),
    };
    let store = std::path::absolute(&store)
        .map_err(|error| format!("cannot find {}: {error}", store.display()))?;
    if let Some(folder) = store.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)
            .map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
    }
    // Claim the socket first: a table already running on this store keeps it, and this
    // one stops before touching the store.
    let socket = store.with_extension("sock");
    let running = Running::open(&socket)?;
    let mut table = Table::open(&store).map_err(|error| error.to_string())?;
    std::fs::set_permissions(&store, Permissions::from_mode(0o600))
        .map_err(|error| format!("cannot keep {} private: {error}", store.display()))?;
    let handed = table.handed_over().map_err(|refused| refused.0)?;
    for seat in &hand_over {
        if !handed.iter().any(|held| held.seat == seat) {
            table.hand_over(seat).map_err(|refused| refused.0)?;
        }
    }
    if let Err(refused) = table.view(Caller::Owner { seat: &pc }) {
        return Err(format!("{} Play another PC with --pc.", refused.0));
    }
    println!("The table is kept in {}.", store.display());
    println!("Agent seats reach it at {}.\n", socket.display());
    let bridge = std::env::current_exe()
        .map_err(|error| format!("cannot find campaign-seat: {error}"))?
        .with_file_name("campaign-seat");
    let unbuilt = if bridge.exists() {
        ""
    } else {
        "  (Build it first with `cargo build --locked -p campaign-table`.)\n"
    };
    for seat in table.handed_over().map_err(|refused| refused.0)? {
        let file = store.with_extension(format!("{}.seat", seat.seat));
        Launch {
            socket: socket.clone(),
            credential: seat.credential,
        }
        .write(&file)?;
        println!(
            "{}'s seat is handed over. An agent session plays it through this MCP server:\n  {} --seat {}\n{unbuilt}",
            seat.pc,
            quoted(&bridge),
            quoted(&file)
        );
    }
    running
        .play(
            &mut table,
            &mut Console::new(&pc),
            std::io::BufReader::new(std::io::stdin()),
            std::io::stdout().lock(),
        )
        .map_err(|error| error.to_string())
}

/// `path` as a shell word.
fn quoted(path: &Path) -> String {
    let text = path.display().to_string();
    if text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-+,:@%".contains(c))
    {
        text
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// Campaign Unfolded's private data folder.
fn private_data() -> Result<PathBuf, String> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|data| !data.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .ok_or("neither XDG_DATA_HOME nor HOME is set; give --store PATH")?;
    Ok(data.join("campaign-unfolded"))
}
