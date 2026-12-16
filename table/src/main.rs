//! `campaign-table`: the owner's text table for the original scene, and the local socket
//! through which agent sessions play the seats the owner hands over.

use campaign_table::admission::{self, Client, Host};
use campaign_table::handing::Handing;
use campaign_table::scene::{FREE_PLAY, ORIGINAL, Scene};
use campaign_table::{
    Caller, Clock, Console, Running, Table, Windowing, rehearsal, sitting, waits,
};
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::ExitCode;

/// How to run the table, naming the scene's seats.
fn usage() -> String {
    let seats: Vec<&str> = ORIGINAL.seats().map(|seat| seat.id).collect();
    let seats = seats.join("|");
    format!(
        "usage: campaign-table [--seat {seats}] [--hand-over SEAT[=claude|codex]]...
                      [--store PATH]
       campaign-table --free-play [--seat SEAT] [--hand-over SEAT[=claude|codex]]...
                      [--store PATH]
       campaign-table --prepare-rehearsal SITUATION [--store PATH]
       campaign-table --rehearsal SITUATION [--seat SEAT] [--hand-over SEAT[=claude|codex]]...
                      [--store PATH]
       campaign-table --readiness [--store PATH]
       campaign-table --confirm-no-extra-usage claude|codex [--store PATH]
       campaign-table --record-client-check claude|codex [--store PATH]
       campaign-table --waits [--store PATH]
       campaign-table --free-play --beats [--store PATH]

Plays the original scene at a text table, as the scene's first PC unless --seat names
another seat: a PC, or the GM. The table is kept in PATH, by default
$XDG_DATA_HOME/campaign-unfolded/original-scene.sqlite, and resumes from it. While it
runs, agent seats reach it on a socket beside PATH. While nobody holds the GM's seat,
the scene's prepared words stand in for the GM.

--free-play plays the public scene of free play instead, with the same three PCs: the GM
opens each beat, each PC present has one say, and the GM resolves what they attempted.
Nothing in it is prepared as a decision, so nothing stands in for the GM: hand the GM's
seat over, and play a PC at the console. Its table is kept by default in
$XDG_DATA_HOME/campaign-unfolded/free-play.sqlite.

--prepare-rehearsal reads the private situation file SITUATION and the party archive it
names, checks them, and records the archive's SHA-256 privately beside the rehearsal's
store. --rehearsal plays that situation with the party's PCs, by its decisions or, when
it gives the GM's preparation instead, in beats of free play, from the archive it was
prepared from, at a table of its own: by default
$XDG_DATA_HOME/campaign-unfolded/rehearsal.sqlite. Without its archive the rehearsal does
not start; the original scene still plays. Keep the situation, the archive and the store
outside this checkout.

--hand-over SEAT=claude or =codex hands that seat to an agent session of that client: the
table checks the client and shows the command that starts its session, which checks the
client again. --hand-over SEAT with no client hands it to a stand-in you drive by hand in
a second terminal, for scripted or manual checks, and shows the command that starts its
seat server; no agent session plays it. A seat stays handed over when the table
restarts; naming another client starts a new controller epoch for it. While the table
runs, /hand-over, /take-back and /sit at the console change who plays a seat.

--readiness checks whether Claude Code and Codex may play seats, and says what to do
when they may not. --confirm-no-extra-usage records that you checked the account allows
no charges past the plan; neither client shows that setting to the table.
--record-client-check records that the client's checks against a stand-in model passed
with the installed version and this table's launch profile; scripts/check-clients runs
the checks and records them only when they pass.

--waits shows the owner's diagnostics of the seats' waits and calls at that table, by
client and seat: when each wait started and ended, what woke it, the lines that reached
it without waking it because its seat had had its say, and the calls a seat made with
nothing to act on; words the table accepts are play, not idle calls, and words it did
not say because the seat had had its say are idle calls. The running table keeps them
beside PATH.

--beats shows the owner's report of free play at that table, beat by beat: everything
said and done there, private words and questions for the GM alone among them; each PC's
questions, the clarifications, withdrawals and checks with their dice; and from the
diagnostics, what woke each seat in each beat, a seat that waited while it owed a
response, and each refusal a seat met. It changes nothing at the table, and no seat
sees it."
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

/// What the owner is told on naming free play and a rehearsal together.
const ONE_SCENE: &str = "Name one scene: --free-play, or a situation with --prepare-rehearsal \
                         or --rehearsal.";

/// The table the command line asks for.
enum Asked {
    /// The original scene.
    Original,
    /// The public scene of free play.
    FreePlay,
    /// The preparation of the private rehearsal the situation file describes.
    Prepare(PathBuf),
    /// The private rehearsal the situation file describes.
    Rehearse(PathBuf),
}

fn play() -> Result<(), String> {
    let mut seat = None;
    let mut store = None;
    let mut asked = Asked::Original;
    let mut hand_over = Vec::new();
    let mut readiness = false;
    let mut confirm = None;
    let mut checked = None;
    let mut waits = false;
    let mut beats = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seat" | "--pc" => seat = Some(args.next().ok_or_else(usage)?),
            "--rehearsal" | "--prepare-rehearsal" => {
                match asked {
                    Asked::Original => {}
                    Asked::FreePlay => return Err(ONE_SCENE.to_owned()),
                    Asked::Prepare(_) | Asked::Rehearse(_) => {
                        return Err(
                            "Name one situation, with --prepare-rehearsal or --rehearsal."
                                .to_owned(),
                        );
                    }
                }
                let situation = PathBuf::from(args.next().ok_or_else(usage)?);
                let situation = std::path::absolute(&situation)
                    .map_err(|error| format!("cannot find {}: {error}", situation.display()))?;
                asked = if arg == "--prepare-rehearsal" {
                    Asked::Prepare(situation)
                } else {
                    Asked::Rehearse(situation)
                };
            }
            "--free-play" => {
                if !matches!(asked, Asked::Original) {
                    return Err(ONE_SCENE.to_owned());
                }
                asked = Asked::FreePlay;
            }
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
            "--beats" => beats = true,
            "--confirm-no-extra-usage" => {
                let client = args.next().ok_or_else(usage)?;
                confirm = Some(
                    Client::named(&client)
                        .ok_or_else(|| format!("no client {client}; use claude or codex"))?,
                );
            }
            "--record-client-check" => {
                let client = args.next().ok_or_else(usage)?;
                checked = Some(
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
    let store = match (store, &asked) {
        (Some(store), _) => store,
        (None, Asked::Original) => private_data()?.join("original-scene.sqlite"),
        (None, Asked::FreePlay) => private_data()?.join("free-play.sqlite"),
        (None, _) => private_data()?.join("rehearsal.sqlite"),
    };
    let store = std::path::absolute(&store)
        .map_err(|error| format!("cannot find {}: {error}", store.display()))?;
    let folder = store.parent().ok_or("the store needs a folder")?.to_owned();
    campaign_table::private::make_folder(&folder)?;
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
    if let Some(client) = checked {
        println!("{}", admission::record_client_check(client, &host)?);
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
    if beats {
        if !matches!(asked, Asked::FreePlay) {
            return Err("--beats reports free play: add --free-play.".to_owned());
        }
        if !store.exists() {
            println!("No table is kept in {}.", store.display());
            return Ok(());
        }
        let calls = if kept.exists() {
            Some(waits::read(&kept)?)
        } else {
            None
        };
        print!("{}", sitting::report(&store, &FREE_PLAY, calls.as_deref())?);
        return Ok(());
    }
    let scene: &'static Scene = match &asked {
        Asked::Prepare(situation) => {
            print!(
                "{}",
                rehearsal::prepare(situation, &store, &Clock::system())?
            );
            return Ok(());
        }
        Asked::Rehearse(situation) => {
            let rehearsal = rehearsal::load(situation, &store)?;
            println!(
                "A private rehearsal, from the party archive with SHA-256 {}.",
                rehearsal.digest
            );
            rehearsal.scene
        }
        Asked::Original => &ORIGINAL,
        Asked::FreePlay => &FREE_PLAY,
    };
    let seat = seat.unwrap_or_else(|| scene.pcs[0].id.to_owned());
    let known = |seat: &str| scene.seat(seat).is_some();
    let seats: Vec<&str> = scene.seats().map(|seat| seat.id).collect();
    let seats = match seats.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => seats.join(""),
    };
    let unknown = |seat: &str| format!("the scene has no seat {seat}; its seats are {seats}");
    if !known(&seat) {
        return Err(unknown(&seat));
    }
    if let Some((held, _)) = hand_over.iter().find(|(held, _)| !known(held)) {
        return Err(unknown(held));
    }
    if hand_over.iter().any(|(held, _)| *held == seat) {
        return Err(format!("You play {seat}. Hand over another seat."));
    }
    // Claim the socket first: a table already running on this store keeps it, and this
    // one stops before touching the store.
    let socket = store.with_extension("sock");
    let running = Running::open(&socket)?;
    let mut table =
        Table::open_scene(&store, scene, Clock::system()).map_err(|error| error.to_string())?;
    std::fs::set_permissions(&store, Permissions::from_mode(0o600))
        .map_err(|error| format!("cannot keep {} private: {error}", store.display()))?;
    table.record_waits(&kept)?;
    let prior = table.handed_over().map_err(|refused| refused.0)?;
    for (held, client) in &hand_over {
        let current = prior.iter().find(|control| control.seat == held);
        if current.is_none_or(|control| client.is_some() && control.client != *client) {
            table
                .hand_over_to(held, *client)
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
    let handing = Handing::new(&store, &socket, &bridge);
    let handed = table.handed_over().map_err(|refused| refused.0)?;
    let mut checked = Vec::new();
    for client in handed.iter().filter_map(|control| control.client) {
        if !checked.contains(&client) {
            checked.push(client);
            println!("{}", handing.readiness(client));
        }
    }
    let mut console = Console::sit(&mut table, &seat);
    for control in handed {
        let kept = prior
            .iter()
            .any(|earlier| earlier.seat == control.seat && earlier.epoch == control.epoch);
        let notice = if kept {
            handing.announce_existing(&control)?
        } else {
            handing.announce(&control)?
        };
        print!("{notice}");
        console.resume_with(control.seat, handing.resume(&control));
    }
    // The console's window: the window program beside this one, unless the environment
    // names another, as a test does.
    let window = std::env::var_os("CAMPAIGN_WINDOW_PROGRAM")
        .filter(|program| !program.is_empty())
        .map_or_else(|| bridge.with_file_name("campaign-window"), PathBuf::from);
    let mut console = console
        .handing(handing)
        .windowing(Windowing::new(&store, &socket, &window));
    running
        .play(
            &mut table,
            &mut console,
            std::io::BufReader::new(std::io::stdin()),
            std::io::stdout().lock(),
        )
        .map_err(|error| error.to_string())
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
