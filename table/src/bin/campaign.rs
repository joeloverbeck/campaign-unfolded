//! `campaign`: a sitting at the window with one command. It starts the table, then the
//! owner's window, then every other seat's client at once, and stops them all when the
//! owner leaves. See `usage` for its uses; the README says how to set up a table, start it
//! and leave it.

use campaign_table::admission::{self, Client, Host};
use campaign_table::arrangement::{Arranged, Arrangement, Played, nameable};
use campaign_table::handing::Handing;
use campaign_table::opening;
use campaign_table::private::data_folder;
use campaign_table::scene::{FREE_PLAY, GM, Pc, Scene};
use campaign_table::signals::catch_signals;
use campaign_table::supervisor::{Seat, Supervisor};
use campaign_table::{
    Caller, Clock, Controller, Controls, Running, Table, Unclaimed, Windowing, capitalized,
    rehearsal, transcript,
};
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn usage() -> String {
    "usage: campaign
       campaign NAME
       campaign --set-up NAME (--free-play | --rehearsal SITUATION) --play SEAT
                --hand-over SEAT=claude|codex... [--store PATH]
       campaign [NAME] --take-back SEAT
       campaign [NAME] --transcript

Starts a sitting at the window: the table, then your window, then each other seat's client,
every one through the launcher with its checks, each in a terminal of the table's own tmux
server. Bare, it opens the table you opened last; with a NAME, that table.

--set-up names a table and starts it. Its scene is the public scene of free play, or the
situation of a private rehearsal you prepared at its store with campaign-table
--prepare-rehearsal; the window shows free play only. --play names the character's seat you
play at the window, and --hand-over the client of every other seat. The table is kept in
PATH, by default $XDG_DATA_HOME/campaign-unfolded/NAME.sqlite; the tables you set up are
remembered beside it, in tables.json, readable by you alone. Who plays each seat is kept in
the table's store, which stays right when the two disagree.

While the sitting runs, type here /hand-over SEAT=claude or =codex to hand a seat over to a
client that is ready, which closes its old client and starts the new one; /take-back SEAT to
take a seat back, which closes its client; /sit SEAT to play another of your seats at the
window, which opens for that character as the one it replaces closes; and /stop to end the
scene for everyone.

--take-back takes a seat you handed over back while no sitting of the table runs, and starts
nothing: the last table you opened, or the table NAME. The next start opens a character you
hold at the window, so take one back when you handed every character over.

--transcript writes the whole scene of the last table you opened, or of the table NAME, as a
Markdown document beside the table's store, readable by you alone, and says where it is. It
shows everything your character missed, so it is refused until the scene has ended, also for
a scene you only left for now. The window may be open or closed. The table's store stays as
it is, and a new transcript takes the place of the last.

To leave for now, press Leave for now in the window's panel, or close the window: the
window and every client close, the table stops, and everything is kept as it stands.
Ctrl-C here, or closing this terminal, does the same. The same command goes on from there:
each seat continues its own client session, or gets one fresh session when its client ends
before it calls the table.

To end the scene, press End the scene in the window's panel, or type /stop here: every seat
is told, and each seat's client is closed once it has read the ending, or after 60 seconds.
The window stays open for you to read; close it to finish. A table whose scene has ended
opens for reading, with your journal, and starts no client."
        .to_owned()
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1).peekable();
    if args.peek().map(String::as_str) == Some("--seat-windows") {
        args.next();
        return campaign_table::seat_windows::run(args);
    }
    match sit(args.collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("campaign: {message}");
            ExitCode::FAILURE
        }
    }
}

/// A table being set up.
struct SetUp {
    name: String,
    played: Played,
    character: String,
    hand_over: Vec<(String, Client)>,
    store: Option<PathBuf>,
}

/// What the command line asks for.
enum Asked {
    /// The table opened last.
    Last,
    /// The table of that name.
    Named(String),
    /// A table to set up and start.
    SetUp(SetUp),
    /// A seat to take back, at the table of that name or else the one opened last, while
    /// no sitting of it runs.
    TakeBack { table: Option<String>, seat: String },
    /// The transcript of the scene that ended at the table of that name or else the one
    /// opened last.
    Transcript { table: Option<String> },
}

fn asked(args: Vec<String>) -> Result<Option<Asked>, String> {
    let mut args = args.into_iter();
    let Some(first) = args.next() else {
        return Ok(Some(Asked::Last));
    };
    match first.as_str() {
        "-h" | "--help" => {
            println!("{}", usage());
            return Ok(None);
        }
        "--set-up" => {}
        "--take-back" => return taking_back(None, args),
        "--transcript" => return transcript_of(None, args),
        name if !name.starts_with('-') => {
            return match args.next().as_deref() {
                None => Ok(Some(Asked::Named(name.to_owned()))),
                Some("--take-back") => taking_back(Some(name.to_owned()), args),
                Some("--transcript") => transcript_of(Some(name.to_owned()), args),
                Some(_) => Err(usage()),
            };
        }
        _ => return Err(usage()),
    }
    let name = args.next().ok_or_else(usage)?;
    let mut played = None;
    let mut character = None;
    let mut hand_over = Vec::new();
    let mut store = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--free-play" | "--rehearsal" => {
                if played.is_some() {
                    return Err("Name one scene: --free-play, or --rehearsal SITUATION.".to_owned());
                }
                played =
                    Some(if arg == "--free-play" {
                        Played::FreePlay
                    } else {
                        let situation = PathBuf::from(args.next().ok_or_else(usage)?);
                        Played::Rehearsal(std::path::absolute(&situation).map_err(|error| {
                            format!("cannot find {}: {error}", situation.display())
                        })?)
                    });
            }
            "--play" => character = Some(args.next().ok_or_else(usage)?),
            "--hand-over" => {
                let named = args.next().ok_or_else(usage)?;
                let (seat, client) = named.split_once('=').ok_or_else(|| {
                    format!("Name the client of {named}: {named}=claude or {named}=codex.")
                })?;
                let client = Client::named(client)
                    .ok_or_else(|| format!("no client {client}; use claude or codex"))?;
                hand_over.push((seat.to_owned(), client));
            }
            "--store" => store = Some(PathBuf::from(args.next().ok_or_else(usage)?)),
            _ => return Err(usage()),
        }
    }
    if !nameable(&name) {
        return Err(format!(
            "A table's name is letters, digits, - and _, starting with a letter or a digit, \
             not {name:?}."
        ));
    }
    Ok(Some(Asked::SetUp(SetUp {
        name,
        played: played.ok_or("Name its scene: --free-play, or --rehearsal SITUATION.")?,
        character: character.ok_or("Name the seat you play at the window: --play SEAT.")?,
        hand_over,
        store,
    })))
}

/// The seat that `--take-back` names, at `table`, with nothing after it.
fn taking_back(
    table: Option<String>,
    mut args: std::vec::IntoIter<String>,
) -> Result<Option<Asked>, String> {
    let seat = args.next().ok_or_else(usage)?;
    if args.next().is_some() {
        return Err(usage());
    }
    Ok(Some(Asked::TakeBack { table, seat }))
}

/// The transcript that `--transcript` asks for, of `table`, with nothing after it.
fn transcript_of(
    table: Option<String>,
    mut args: std::vec::IntoIter<String>,
) -> Result<Option<Asked>, String> {
    match args.next() {
        None => Ok(Some(Asked::Transcript { table })),
        Some(_) => Err(usage()),
    }
}

/// The table of that `name`, or else the one opened last, as the arrangement has it.
fn arranged_table(
    arrangement: &Arrangement,
    name: Option<String>,
) -> Result<(String, Arranged), String> {
    let Some(name) = name else {
        let name = arrangement.last.clone().ok_or_else(|| {
            format!(
                "No table is set up yet. Set one up and start it with:\n  {}",
                usage().lines().nth(2).unwrap_or_default().trim_start()
            )
        })?;
        let arranged =
            arrangement.tables.get(&name).cloned().ok_or_else(|| {
                format!("The table {name} you opened last is not set up any more.")
            })?;
        return Ok((name, arranged));
    };
    let arranged = arrangement.tables.get(&name).cloned().ok_or_else(|| {
        let known: Vec<&str> = arrangement.tables.keys().map(String::as_str).collect();
        if known.is_empty() {
            format!("No table is called {name}: set it up first with --set-up {name}.")
        } else {
            format!(
                "No table is called {name}. The tables set up are: {}. Set up another with \
                 --set-up {name}.",
                known.join(", ")
            )
        }
    })?;
    Ok((name, arranged))
}

/// The command that starts a table again as the owner named it: bare for the table opened
/// last, or with the table's name, `named`.
fn start_command(named: Option<&str>) -> String {
    named.map_or_else(|| "campaign".to_owned(), |name| format!("campaign {name}"))
}

/// The owner takes `seat` back at the table `name`, which `again` starts, while no sitting
/// of it runs: what to tell the owner. No client runs to close, and nothing starts.
fn take_back(name: &str, arranged: &Arranged, seat: &str, again: &str) -> Result<String, String> {
    let scene = scene_of(arranged)?;
    let store = &arranged.store;
    let socket = store.with_extension("sock");
    opening::no_table_runs(name, &socket).map_err(|_| {
        format!("The table {name} is open: take the seat back at its terminal, /take-back {seat}.")
    })?;
    // Claim the socket while the store changes, as a table does: a sitting of the table
    // that starts meanwhile finds it open, and starts nothing.
    let _claimed = Running::open(&socket)?;
    if !store.exists() {
        return Err(format!(
            "The table's store, {}, is not there, so no seat of it can be taken back. Restore \
             it from a copy, or set the table up again.",
            store.display()
        ));
    }
    let mut table = Table::open_scene(store, scene, Clock::system()).map_err(|error| {
        format!(
            "The table's store, {}, cannot be opened: {error}. It is left as it is.",
            store.display()
        )
    })?;
    table.take_back(seat).map_err(|refused| refused.0)?;
    let taken = scene.seat(seat).map_or(seat, |taken| taken.name);
    let mut out = format!("{}'s seat is yours again.\n", capitalized(taken));
    let next = scene
        .seat(&arranged.character)
        .and_then(|arranged| at_the_window(&table, scene, arranged, Some(again)).ok());
    match next {
        Some(next) => out.push_str(&format!(
            "The next start opens {} at the window. Start the table with: {again}\n",
            capitalized(next.name)
        )),
        None => out.push_str(&format!(
            "No character is yours to play at the window yet: take one back with {again} \
             --take-back SEAT.\n"
        )),
    }
    Ok(out)
}

/// The scene a table plays, as its store must hold it.
fn scene_of(arranged: &Arranged) -> Result<&'static Scene, String> {
    let scene: &'static Scene = match &arranged.scene {
        Played::FreePlay => &FREE_PLAY,
        Played::Rehearsal(situation) => {
            let rehearsal = rehearsal::load(situation, &arranged.store).map_err(|why| {
                if rehearsal::prepared(&arranged.store) {
                    why
                } else {
                    format!(
                        "{why}\nPrepare the rehearsal at the table's store first: \
                         campaign-table --prepare-rehearsal {} --store {}",
                        campaign_table::admission::shell_word(situation.display()),
                        campaign_table::admission::shell_word(arranged.store.display())
                    )
                }
            })?;
            rehearsal.scene
        }
    };
    if !scene.free() {
        return Err(
            "The window shows free play only, and this rehearsal moves by its decisions: \
             play it with campaign-table --rehearsal."
                .to_owned(),
        );
    }
    Ok(scene)
}

/// The character the owner plays at the window: the one the arrangement names, `arranged`,
/// unless its seat has been handed over since, when it is the first in the party the owner
/// still holds. A table being set up, with no command that starts it `again`, opens the
/// character named or none.
fn at_the_window(
    table: &Table,
    scene: &'static Scene,
    arranged: &'static Pc,
    again: Option<&str>,
) -> Result<&'static Pc, String> {
    let owners = table.owners_pcs();
    if owners.contains(&arranged.id) {
        return Ok(arranged);
    }
    let named = capitalized(arranged.name);
    let Some(again) = again else {
        return Err(format!(
            "{named} is handed over, so you cannot play it at the window."
        ));
    };
    owners
        .first()
        .and_then(|seat| scene.seat(seat))
        .ok_or_else(|| {
            format!(
                "{named} is handed over, and no other character is yours to play at the window, \
                 so nothing was started. Take {named}'s seat back, or another character's, then \
                 start again:\n  {again} --take-back {}\n  {again}",
                arranged.id
            )
        })
}

/// The client that will play each seat but the owner's `character`, by the seat's name, once
/// `set_up`, if any, is recorded: the client it names for the seat, or else the store's. A
/// seat the owner holds, with no client named, opens with nobody playing it.
fn playing(
    table: &Table,
    scene: &'static Scene,
    character: &Pc,
    set_up: Option<&SetUp>,
) -> Result<Vec<(&'static str, Client)>, String> {
    let prior = table.handed_over().map_err(|refused| refused.0)?;
    let mut playing = Vec::new();
    for seat in scene.seats().filter(|seat| seat.id != character.id) {
        let named = set_up.and_then(|set_up| {
            set_up
                .hand_over
                .iter()
                .find(|(held, _)| held == seat.id)
                .map(|(_, client)| *client)
        });
        let stored = || prior.of(seat.id).and_then(|control| control.client);
        if named.is_none() && prior.of(seat.id).is_none() {
            continue;
        }
        let Some(client) = named.or_else(stored) else {
            return Err(format!(
                "{} is not handed over to a client, so nothing would play it. Set the table up \
                 again with --hand-over {}=claude or =codex.",
                capitalized(seat.name),
                seat.id
            ));
        };
        playing.push((seat.name, client));
    }
    Ok(playing)
}

/// Whether each client in `playing` is ready, by the readiness check the launcher makes
/// again as it starts each seat, with the table's private data in `folder`.
fn ready(playing: &[(&'static str, Client)], folder: &Path) -> Result<(), String> {
    let host = Host::this(folder);
    let mut checked = Vec::new();
    for (_, client) in playing {
        if checked.contains(client) {
            continue;
        }
        checked.push(*client);
        let readiness = admission::readiness(*client, &host);
        if !readiness.ready {
            let seats: Vec<&str> = playing
                .iter()
                .filter(|(_, plays)| plays == client)
                .map(|(seat, _)| *seat)
                .collect();
            return Err(format!(
                "{} is not ready to play {}, so nothing was started.\n{}",
                client.title(),
                listed(&seats),
                readiness.report().trim_end()
            ));
        }
    }
    Ok(())
}

/// Take away the store at `store`, which this start made, with the files beside it that
/// SQLite keeps while it writes.
fn unmade(store: &Path) {
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let mut file = store.as_os_str().to_owned();
        file.push(suffix);
        let _ = std::fs::remove_file(file);
    }
}

/// `names` in words: `a`, `a and b`, `a, b and c`.
fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn sit(args: Vec<String>) -> Result<(), String> {
    let Some(asked) = asked(args)? else {
        return Ok(());
    };
    let data = data_folder()?;
    campaign_table::private::make_folder(&data)?;
    let arrangement = Arrangement::read(&data)?;
    // The command that starts the table again, as the owner started it: none for a table
    // being set up.
    let (name, arranged, setting_up, again) = match asked {
        Asked::Last => {
            let (name, arranged) = arranged_table(&arrangement, None)?;
            let again = start_command(None);
            (name, arranged, None, Some(again))
        }
        Asked::Named(name) => {
            let again = start_command(Some(&name));
            let (name, arranged) = arranged_table(&arrangement, Some(name))?;
            (name, arranged, None, Some(again))
        }
        Asked::TakeBack { table, seat } => {
            let again = start_command(table.as_deref());
            let (name, arranged) = arranged_table(&arrangement, table)?;
            print!("{}", take_back(&name, &arranged, &seat, &again)?);
            return Ok(());
        }
        // It reads the table's store alone, so the table may run or not.
        Asked::Transcript { table } => {
            let (name, arranged) = arranged_table(&arrangement, table)?;
            let written = transcript::write(&name, &arranged.store, scene_of(&arranged)?)?;
            println!(
                "The transcript of the table {name} is written: {}\nIt shows everything your \
                 character missed, and only you can read it.",
                written.display()
            );
            return Ok(());
        }
        Asked::SetUp(set_up) => {
            let store = match &set_up.store {
                Some(store) => std::path::absolute(store)
                    .map_err(|error| format!("cannot find {}: {error}", store.display()))?,
                None => data.join(format!("{}.sqlite", set_up.name)),
            };
            let arranged = Arranged {
                store,
                scene: set_up.played.clone(),
                character: set_up.character.clone(),
            };
            (set_up.name.clone(), arranged, Some(set_up), None)
        }
    };
    let store = arranged.store.clone();
    let folder = store.parent().ok_or("the store needs a folder")?.to_owned();
    campaign_table::private::make_folder(&folder)?;
    let scene = scene_of(&arranged)?;
    let character = scene
        .seat(&arranged.character)
        .filter(|seat| seat.id != GM)
        .ok_or_else(|| {
            let pcs: Vec<&str> = scene.pcs.iter().map(|pc| pc.id).collect();
            format!(
                "You play a character at the window: one of {}, not {}.",
                pcs.join(", "),
                arranged.character
            )
        })?;
    if let Some(set_up) = &setting_up {
        let others: Vec<&str> = scene
            .seats()
            .map(|seat| seat.id)
            .filter(|seat| *seat != character.id)
            .collect();
        for (seat, _) in &set_up.hand_over {
            if !others.contains(&seat.as_str()) {
                return Err(format!(
                    "Hand over the other seats, {}; not {seat}.",
                    others.join(", ")
                ));
            }
        }
        let missing: Vec<&str> = others
            .iter()
            .copied()
            .filter(|seat| !set_up.hand_over.iter().any(|(held, _)| held == seat))
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "Name a client for each other seat: --hand-over SEAT=claude or =codex for {}.",
                missing.join(", ")
            ));
        }
    }

    // Every check is made before anything opens: the first that fails is told with what
    // to do, and nothing has started. The first claims the table's socket, as a table
    // does: a table already running on this store keeps it, and this start stops before
    // touching the store. A check that fails after it lets the socket go.
    let socket = store.with_extension("sock");
    let running = Running::open(&socket).map_err(|unclaimed| match unclaimed {
        Unclaimed::Runs(socket) => opening::already_open(&name, &socket),
        failed @ Unclaimed::Failed(_) => failed.to_string(),
    })?;
    let bridge = std::env::current_exe()
        .map_err(|error| format!("cannot find campaign-seat: {error}"))?
        .with_file_name("campaign-seat");
    let window = std::env::var_os("CAMPAIGN_WINDOW_PROGRAM")
        .filter(|program| !program.is_empty())
        .map_or_else(|| bridge.with_file_name("campaign-window"), PathBuf::from);
    opening::built(&bridge)?;
    opening::built(&window)?;
    opening::tmux()?;
    opening::display(
        std::env::var_os("DISPLAY").as_deref(),
        Path::new("/tmp/.X11-unix"),
    )?;
    // Opening the store makes it where none was; a check after that which fails takes it
    // away again, so that a failed start leaves nothing behind.
    let made = !store.exists();
    let mut table = Table::open_scene(&store, scene, Clock::system()).map_err(|error| {
        if made {
            unmade(&store);
        }
        format!(
            "The table's store, {}, cannot be opened: {error}. It is left as it is: restore \
             it from a copy, or set the table up again with another --store.",
            store.display()
        )
    })?;
    // A table whose scene has ended opens for reading: it starts no client, so no client
    // is checked.
    let ended = table.ended();
    let checked = std::fs::set_permissions(&store, Permissions::from_mode(0o600))
        .map_err(|error| format!("cannot keep {} private: {error}", store.display()))
        .and_then(|()| at_the_window(&table, scene, character, again.as_deref()))
        .and_then(|character| {
            if !ended {
                let playing = playing(&table, scene, character, setting_up.as_ref())?;
                ready(&playing, &folder)?;
            }
            Ok(character)
        });
    let character = match checked {
        Ok(character) => character,
        Err(failed) => {
            if made {
                drop(table);
                unmade(&store);
            }
            return Err(failed);
        }
    };
    // The arrangement names the character opened, which may be another than it named.
    let arranged = Arranged {
        character: character.id.to_owned(),
        ..arranged
    };

    table.record_waits(&store.with_extension("waits.jsonl"))?;
    if let Some(set_up) = &setting_up {
        let prior = table.handed_over().map_err(|refused| refused.0)?;
        for (seat, client) in &set_up.hand_over {
            let current = prior.of(seat);
            if current.is_none_or(|control| control.client != Some(*client)) {
                table
                    .hand_over_to(seat, Some(*client))
                    .map_err(|refused| refused.0)?;
            }
        }
    }
    // The store says who plays each seat.
    let handed = table.handed_over().map_err(|refused| refused.0)?;
    if let Err(refused) = table.view(Caller::Owner { seat: character.id }) {
        return Err(refused.0);
    }
    table.sit(character.id);
    Arrangement::change(&data, |arrangement| {
        arrangement.tables.insert(name.clone(), arranged.clone());
        arrangement.last = Some(name.clone());
    })?;

    // The signals that end a sitting are caught from here, and kept until the sitting can
    // hear them.
    let signals = catch_signals()?;
    let handing = Handing::new(&store, &socket, &bridge);
    let mut seats = Vec::new();
    for control in &handed {
        let Some(client) = control.client.filter(|_| !ended) else {
            continue;
        };
        seats.push(Seat {
            seat: control.seat.to_owned(),
            name: control.name(),
            client,
            file: handing.write_launch(control)?,
        });
    }
    let windowing = Windowing::new(&store, &socket, &window).in_a_sitting();
    let credential = table
        .offer_window(character.id)
        .map_err(|refused| refused.0)?;
    let mut supervisor = Supervisor::new(&name, &store, &bridge, running.wake());
    // How long each seat's client has to call the table; the sitting's tests shorten it.
    if let Some(seconds) = std::env::var("CAMPAIGN_SEAT_PATIENCE")
        .ok()
        .and_then(|seconds| seconds.parse().ok())
    {
        supervisor = supervisor.patience(std::time::Duration::from_secs(seconds));
    }
    // How long each seat has to read the end of the scene; the sitting's tests shorten it.
    if let Some(seconds) = std::env::var("CAMPAIGN_ENDING_LIMIT")
        .ok()
        .and_then(|seconds| seconds.parse().ok())
    {
        supervisor = supervisor.ending_limit(std::time::Duration::from_secs(seconds));
    }
    println!(
        "The table {name} is open: {}, kept in {}.",
        scene.title,
        store.display()
    );
    // The table's socket is claimed, so no sitting of it runs: whatever its server still
    // runs, a sitting that was killed left.
    print!("{}", supervisor.end_what_was_left());
    print!(
        "{}",
        supervisor.open_window(&windowing, &credential, &capitalized(character.name))?
    );
    // Each other seat the owner holds, and no stand-in plays, opens with nobody playing it.
    for control in table.controls() {
        if !ended && control.seat != character.id && control.controller == Controller::Owner {
            print!(
                "{}",
                Supervisor::unplayed(&table, control.seat, &control.name())
            );
        }
    }
    if ended {
        println!(
            "The scene has ended: the window opens for you to read it, with your journal, and \
             no client is started."
        );
    }
    match supervisor.start_clients(&seats) {
        Ok(said) => print!("{said}"),
        Err(why) => {
            supervisor.end_window_now();
            return Err(why);
        }
    }
    supervisor.changes_seats(&data, handing, windowing, character.id);
    signals.tell(running.wake());
    running.sit(
        &mut table,
        &mut supervisor,
        std::io::BufReader::new(std::io::stdin()),
        std::io::stdout(),
    );
    Ok(())
}
