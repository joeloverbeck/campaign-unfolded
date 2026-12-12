//! `campaign-table`: the owner's text table for the original scene, and the local socket
//! through which agent sessions play the seats the owner hands over.

use campaign_table::admission::{self, Client, Host};
use campaign_table::bridge::{Launch, Role};
use campaign_table::scene::ORIGINAL;
use campaign_table::{Caller, Console, Resume, Running, Table, waits};
use std::fs::{DirBuilder, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// How to run the table, naming the scene's seats.
fn usage() -> String {
    let seats: Vec<&str> = ORIGINAL.seats().map(|seat| seat.id).collect();
    let seats = seats.join("|");
    format!(
        "usage: campaign-table [--seat {seats}] [--hand-over SEAT[=claude|codex]]...
                      [--store PATH]
       campaign-table --readiness [--store PATH]
       campaign-table --confirm-no-extra-usage claude|codex [--store PATH]
       campaign-table --waits [--store PATH]

Plays the original scene at a text table, as the scene's first PC unless --seat names
another seat: a PC, or the GM. The table is kept in PATH, by default
$XDG_DATA_HOME/campaign-unfolded/original-scene.sqlite, and resumes from it. While it
runs, agent seats reach it on a socket beside PATH. While nobody holds the GM's seat,
the scene's prepared words stand in for the GM.

--hand-over SEAT hands that seat to an agent session and shows the command that starts
the session's MCP server. With =claude or =codex it also checks that client and shows the
command that starts its session for the seat. A seat stays handed over when the table
restarts; naming another client starts a new controller epoch for it.

--readiness checks whether Claude Code and Codex may play seats, and says what to do
when they may not. --confirm-no-extra-usage records that you checked the account allows
no charges past the plan; neither client shows that setting to the table.

--waits shows the owner's diagnostics of the seats' waits and calls at that table, by
client and seat: when each wait started and ended, what woke it, and the calls a seat
made with nothing to act on. The running table keeps them beside PATH."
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
    let mut seat = ORIGINAL.pcs[0].id.to_owned();
    let mut store = None;
    let mut hand_over = Vec::new();
    let mut readiness = false;
    let mut confirm = None;
    let mut waits = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seat" | "--pc" => seat = args.next().ok_or_else(usage)?,
            "--store" => store = Some(PathBuf::from(args.next().ok_or_else(usage)?)),
            "--hand-over" => {
                let named = args.next().ok_or_else(usage)?;
                let (held, client) = match named.split_once('=') {
                    Some((held, client)) => {
                        let client = Client::named(client)
                            .ok_or_else(|| format!("no client {client}; use claude or codex"))?;
                        (held.to_owned(), Some(client))
                    }
                    None => (named, None),
                };
                hand_over.push((held, client));
            }
            "--readiness" => readiness = true,
            "--waits" => waits = true,
            "--confirm-no-extra-usage" => {
                let client = args.next().ok_or_else(usage)?;
                confirm = Some(
                    Client::named(&client)
                        .ok_or_else(|| format!("no client {client}; use claude or codex"))?,
                );
            }
            "-h" | "--help" => {
                println!("{}", usage());
                return Ok(());
            }
            _ => return Err(usage()),
        }
    }
    let store = match store {
        Some(store) => store,
        None => private_data()?.join("original-scene.sqlite"),
    };
    let store = std::path::absolute(&store)
        .map_err(|error| format!("cannot find {}: {error}", store.display()))?;
    let folder = store.parent().ok_or("the store needs a folder")?.to_owned();
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)
        .map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
    let host = Host::this(&folder);
    if readiness {
        for client in Client::ALL {
            print!("{}", admission::readiness(client, &host).report());
        }
        return Ok(());
    }
    if let Some(client) = confirm {
        println!("{}", admission::confirm_no_extra_usage(client, &host)?);
        return Ok(());
    }
    let kept = store.with_extension("waits.jsonl");
    if waits {
        if !kept.exists() {
            println!("No seat has called the table kept in {}.", store.display());
            return Ok(());
        }
        print!("{}", waits::report(&waits::read(&kept)?));
        return Ok(());
    }
    let known = |seat: &str| ORIGINAL.seat(seat).is_some();
    if !known(&seat) {
        return Err(format!("the scene has no seat {seat}\n{}", usage()));
    }
    if let Some((unknown, _)) = hand_over.iter().find(|(held, _)| !known(held)) {
        return Err(format!("the scene has no seat {unknown}\n{}", usage()));
    }
    if hand_over.iter().any(|(held, _)| *held == seat) {
        return Err(format!("You play {seat}. Hand over another seat."));
    }
    // Claim the socket first: a table already running on this store keeps it, and this
    // one stops before touching the store.
    let socket = store.with_extension("sock");
    let running = Running::open(&socket)?;
    let mut table = Table::open(&store).map_err(|error| error.to_string())?;
    std::fs::set_permissions(&store, Permissions::from_mode(0o600))
        .map_err(|error| format!("cannot keep {} private: {error}", store.display()))?;
    table.record_waits(&kept)?;
    let handed = table.handed_over().map_err(|refused| refused.0)?;
    for (held, client) in &hand_over {
        let client = client.map(Client::name);
        let current = handed.iter().find(|control| control.seat == held);
        if current.is_none_or(|control| client.is_some() && control.client.as_deref() != client) {
            table
                .hand_over_to(held, client)
                .map_err(|refused| refused.0)?;
        }
    }
    if let Err(refused) = table.view(Caller::Owner { seat: &seat }) {
        return Err(format!("{} Play another seat with --seat.", refused.0));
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
    let handed = table.handed_over().map_err(|refused| refused.0)?;
    let mut checked = Vec::new();
    for client in handed
        .iter()
        .filter_map(|control| control.client.as_deref().and_then(Client::named))
    {
        if !checked.contains(&client) {
            checked.push(client);
            println!("{}", admission::readiness(client, &host).report());
        }
    }
    let stem = store.file_stem().map_or_else(
        || "table".into(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let mut resumes = Vec::new();
    for control in handed {
        let file = store.with_extension(format!("{}.seat", control.seat));
        let client = control.client.as_deref().and_then(Client::named);
        Launch {
            socket: socket.clone(),
            credential: control.credential,
            role: if control.gm { Role::Gm } else { Role::Pc },
            seat: control.pc.to_owned(),
            client: client.map(|client| client.name().to_owned()),
            folder: Some(
                folder
                    .join(format!("{stem}.seats"))
                    .join(format!("{}-{}", control.seat, control.epoch)),
            ),
        }
        .write(&file)?;
        println!(
            "{}'s seat is handed over. An agent session plays it through this MCP server:\n  {} --seat {}\n{unbuilt}",
            campaign_table::capitalized(control.pc),
            quoted(&bridge),
            quoted(&file)
        );
        if let Some(client) = client {
            println!(
                "Start its {} session in a terminal of its own:\n  {} --launch {}\n",
                client.title(),
                quoted(&bridge),
                quoted(&file)
            );
        }
        let command = |flag: &str| format!("{} {flag} {}", quoted(&bridge), quoted(&file));
        resumes.push((
            control.seat,
            Resume {
                same: client.map(|_| command("--resume")),
                fresh: Some(command(if client.is_some() {
                    "--launch"
                } else {
                    "--seat"
                })),
            },
        ));
    }
    let mut console = Console::sit(&mut table, &seat);
    for (held, resume) in resumes {
        console.resume_with(held, resume);
    }
    running
        .play(
            &mut table,
            &mut console,
            std::io::BufReader::new(std::io::stdin()),
            std::io::stdout().lock(),
        )
        .map_err(|error| error.to_string())
}

fn quoted(path: &Path) -> String {
    admission::shell_word(path)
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
