//! Admission: whether a subscription client may play a seat, and the role-bound session
//! it is launched as.
//!
//! **Whose code this is.** The checks before play, the clients' homes, what a session
//! inherits, the launch profile and the session's start and end are
//! [`unfolded_client_launch`]'s, which came from this table (#230). Its documentation says
//! what each does and what none of them checks. This module gives it what is the table's:
//! the version, model and effort of each client, and the names and lines beside them, in
//! `GAME`, and each seat's part, tools and instructions. It tells the owner, in the table's
//! words, what the launcher found and refused.
//!
//! **The only route.** A client's session reaches its seat only through the launcher,
//! whose admission the seat's tool server asks for before it serves ([`may_serve`]). A seat
//! handed over without a client is played by a stand-in the owner drives by hand, and its
//! seat server serves no client's session.
//!
//! **What the clients do with it**, and why the profile is as it is, is in
//! unfolded-tabletop's `docs/agents/clients.md`. What the table does about it is in
//! `docs/what-clients-do-at-a-seat.md`.
//!
//! **The seats' model and effort**, read on 2026-12-12 for Claude Code 2.1.346 and
//! codex-cli 0.177.3. Claude Code: `claude --help` (`--model` takes an alias such as
//! `opus` or a full name; `--effort` takes low, medium, high, xhigh or max, for the
//! session) and code.claude.com/docs/en/model-config (the `opus` alias; effort is taken
//! first from `CLAUDE_CODE_EFFORT_LEVEL`, which no session inherits, then a level picked
//! in the session, then `--effort`, then settings, and Opus defaults to medium). Codex:
//! `codex --help` and `codex resume --help` (`--profile` layers
//! `$CODEX_HOME/<name>.config.toml` on the home's own configuration; no flag sets effort,
//! and `-c` is deprecated in favour of configuration), learn.chatgpt.com/docs/config-file/
//! config-reference (`model`; `model_reasoning_effort`, one of the levels the model
//! advertises) and openai/codex at rust-v0.177.3 (`ConfigToml.model` and
//! `.model_reasoning_effort`; models.json lists `gpt-6.2-sol` with `high` among its
//! levels and `low` as its default). The model configuration page, read again on 2026-12-22
//! for 2.1.355, says to use a model's full name to pin its version.

use crate::bridge::Role;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use unfolded_client_launch::{
    self as shared, Doing, Example, Found, Game, Launcher, NotRecorded, Pin, Refusal,
    SettingsFault, Start,
};

pub use unfolded_client_launch::{Client, Profile, Session};

/// The one tool server a seat's session has.
const SERVER: &str = "campaign-seat";

/// The variable through which a launched session's client gives the seat's tool server
/// the admission its launcher recorded.
const ADMISSION: &str = "CAMPAIGN_SEAT_ADMISSION";

/// What a seat's session is first asked.
pub const OPENING: &str = "Take your seat at the table: call get_context.";

/// What a seat's session is asked when it is brought back to the table after its wait
/// was broken.
pub const RESUMING: &str = "Return to the table: call get_context.";

/// How the owner closes a Claude Code seat's session. 2.1.346 has no way to keep `/exit`
/// or `/quit` while `--disable-slash-commands` turns every other command off.
const CLAUDE_CODE_CLOSES: &str = "It has no slash commands, so close it with Ctrl-C twice.";

/// How the owner closes `client`'s session, when the client's own way of ending it is off.
pub fn closing(client: Client) -> Option<&'static str> {
    match client {
        Client::ClaudeCode => Some(CLAUDE_CODE_CLOSES),
        Client::Codex => None,
    }
}

/// What the table gives the clients' launcher.
///
/// Its two pins are the integration manifest (AGENT-05): the one version of each client
/// whose launch profile this admission was written and checked with, and the model and
/// effort that profile sets for every seat's session, so that no client's default chooses
/// them. Any other version is refused, so a client update cannot silently change how a
/// seat's session runs or bills; a pin moves only after a live check of the new version
/// with its launch profile. `scripts/check-clients` reads the versions here.
pub const GAME: Game = Game {
    claude_code: Pin {
        version: "2.1.358",
        // The full name: on 2026-12-22 the alias `opus` gave two seats started by one
        // profile different versions (unfolded-tabletop's `docs/agents/clients.md`).
        model: "claude-opus-5-6",
        effort: "high",
    },
    codex: Pin {
        version: "0.180.0",
        model: "gpt-6.2-sol",
        effort: "high",
    },
    writer: "Campaign Unfolded's table",
    server: SERVER,
    admission: ADMISSION,
    opening: OPENING,
    returning: RESUMING,
    examples,
};

/// The one version of `client` that the table admits, and the model and effort every
/// seat's session plays at.
pub fn pin(client: Client) -> Pin {
    GAME.pin(client)
}

/// A PC's seat and a GM's, in a prepared scene and in free play: what a client check
/// holds for.
fn examples(data: &Path) -> Vec<Example> {
    [
        ("pc", Role::Pc),
        ("gm", Role::Gm),
        ("free-pc", Role::FreePc),
        ("free-gm", Role::FreeGm),
    ]
    .into_iter()
    .map(|(name, role)| {
        let seat = Seat {
            name,
            role,
            launch: &data.join(format!("table.{name}.1.seat")),
            folder: &data.join(format!("table.seats/{name}-1")),
            bridge: Path::new("<campaign-seat>"),
        };
        Example {
            name,
            seat: seat.shared(),
        }
    })
    .collect()
}

/// The owner's machine, as admission sees it.
#[derive(Clone, Debug)]
pub struct Host {
    /// The owner's environment.
    pub env: Vec<(OsString, OsString)>,
    /// Where machine-wide settings are found: `/` but in tests.
    pub root: PathBuf,
    /// The table's private data folder, which holds the clients' homes.
    pub data: PathBuf,
    /// The clock that dates the owner's records.
    pub clock: crate::Clock,
}

impl Host {
    /// This machine, with the table's private data in `data`.
    pub fn this(data: &Path) -> Self {
        let shared::Machine { env, root, data } = shared::Machine::this(data);
        Self {
            env,
            root,
            data,
            clock: crate::Clock::system(),
        }
    }

    fn machine(&self) -> shared::Machine {
        shared::Machine {
            env: self.env.clone(),
            root: self.root.clone(),
            data: self.data.clone(),
        }
    }

    /// The folder `client` plays seats from. For Codex it is the clients' root, which
    /// keeps the owner's one sign-in; each seat plays from its own home inside it.
    pub fn home(&self, client: Client) -> PathBuf {
        self.machine().home(client)
    }

    /// The home the session of the seat whose launch file is `launch` plays from: for
    /// Codex one per table and seat, which that seat's later Codex controllers share. The
    /// owner's decisions of 2026-12-12 and 2026-12-13 keep Claude Code's one shared home as a
    /// known limitation: a seat's client process can reach the other seats' transcripts
    /// there, and only its tool list stops it. See `docs/what-clients-do-at-a-seat.md`.
    pub fn seat_home(&self, client: Client, launch: &Path) -> PathBuf {
        self.machine().seat_home(client, &seat_key(launch))
    }

    fn launcher(&self) -> Launcher {
        Launcher {
            game: GAME,
            machine: self.machine(),
        }
    }
}

/// The command that signs in the seats' home of the table whose private data folder is
/// `data`, as the owner types it.
pub fn sign_in(client: Client, data: &Path) -> String {
    let sign_in = Host::this(data).machine().sign_in(client);
    format!(
        "{}={} {}",
        sign_in.variable,
        shell_word(sign_in.home.display()),
        sign_in.command.join(" ")
    )
}

/// Why `version` may not play, and what the owner can do, when it is not the pinned one.
fn unpinned(client: Client, version: &str) -> (String, String) {
    let title = client.title();
    let pinned = pin(client).version;
    (
        format!(
            "This table admits {title} {pinned} alone, the version its launch profile \
             was checked with; {version} is installed."
        ),
        format!(
            "Move the table's pin to {title} {version} by the steps under \"Moving a \
             pin\" in the table's checkout, docs/agents/clients.md; they include a \
             live check of {version} with its launch profile."
        ),
    )
}

/// Where `client`'s account's setting for charges past the plan is.
fn usage_setting(client: Client) -> &'static str {
    match client {
        Client::ClaudeCode => {
            "extra usage (usage credits) at claude.ai, Settings > Usage: keep it off"
        }
        Client::Codex => {
            "credits at chatgpt.com, Settings > Usage: keep the balance at zero and \
             automatic reload off"
        }
    }
}

/// Whether a client may play seats now, and what the owner can do if not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Readiness {
    pub client: Client,
    pub version: Option<String>,
    /// Ready to play: every check passed.
    pub ready: bool,
    /// What was found, check by check.
    pub found: Vec<String>,
    /// Why it may not play, if it may not.
    pub refused: Vec<String>,
    /// What the owner can do about it.
    pub fix: Vec<String>,
    /// Whether the last refusal is that the seat's runtime folder could not be held.
    unheld: bool,
}

impl Readiness {
    /// What the launcher found and refused, in the table's words.
    fn told(checked: &shared::Readiness, host: &Host) -> Self {
        let mut told = Self {
            client: checked.client,
            version: checked.version.clone(),
            ready: checked.ready(),
            found: Vec::new(),
            refused: Vec::new(),
            fix: Vec::new(),
            unheld: false,
        };
        for found in &checked.found {
            told.found.push(self::found(checked, found));
        }
        for cause in &checked.refused {
            told.refused.push(refused(checked, cause));
            told.unheld = matches!(
                cause,
                Refusal::RuntimeRemoved { .. }
                    | Refusal::File {
                        doing: Doing::Open | Doing::Hold,
                        ..
                    }
            );
            told.fix.extend(fix(checked.client, cause, host));
        }
        told
    }

    /// Why the seat's runtime folder could not be held, as when the seat's last session was
    /// just removing it. The client itself passed every check, so the owner is told this
    /// alone, without the rest.
    pub fn unheld(&self) -> Option<&str> {
        self.refused
            .last()
            .filter(|_| self.unheld)
            .map(String::as_str)
    }

    /// The result in words, for the owner.
    pub fn report(&self) -> String {
        let version = self.version.as_deref().unwrap_or("not found");
        let mut out = format!(
            "{} ({version}): {}\n",
            self.client.title(),
            if self.ready { "ready" } else { "not ready" }
        );
        for line in &self.found {
            out.push_str(&format!("  - {line}\n"));
        }
        for line in &self.refused {
            out.push_str(&format!("  ! {line}\n"));
        }
        for line in &self.fix {
            out.push_str(&format!("  > {line}\n"));
        }
        out
    }
}

/// What speaks for a client, in the table's words, for the owner alone: no seat is told
/// what plays it.
fn found(checked: &shared::Readiness, found: &Found) -> String {
    let title = checked.client.title();
    let version = checked.version.as_deref().unwrap_or_default();
    match found {
        Found::Version => {
            let pin = pin(checked.client);
            format!(
                "Every seat's session plays on {} at {} effort.",
                pin.model, pin.effort
            )
        }
        Found::SignedIn { plan } => match checked.client {
            Client::ClaudeCode => format!(
                "Signed in with a Claude subscription{}.",
                plan.as_ref()
                    .map_or(String::new(), |plan| format!(" ({plan})"))
            ),
            Client::Codex => "Signed in with ChatGPT.".to_owned(),
        },
        Found::OwnersProfilesOutOfReach => {
            "Your Anthropic profiles are out of the session's reach: its own profile folder \
             is empty."
                .to_owned()
        }
        Found::ApiKeysForcedOff => {
            "API-key sign-in is forced off in the seats' Codex home.".to_owned()
        }
        Found::SeatsSignedIn { homes } => {
            format!("Every Codex seat's home ({homes}) is signed in by your one sign-in.")
        }
        Found::LeftOut { variables } => format!(
            "Left out of the session's environment: {}.",
            variables.join(", ")
        ),
        Found::NoFurtherCharges => {
            format!("You confirmed no charges past the plan for {title} {version}.")
        }
        Found::Checked => {
            format!("{title} {version} passed scripts/check-clients with this launch profile.")
        }
        // A finding that a later revision of the launcher adds.
        other => format!("{other:?}"),
    }
}

/// Why a client may not play, in the table's words.
fn refused(checked: &shared::Readiness, cause: &Refusal) -> String {
    let title = checked.client.title();
    let version = checked.version.as_deref().unwrap_or_default();
    match cause {
        Refusal::NotInstalled => format!("{title} is not installed on PATH."),
        Refusal::VersionUnread => format!("{title} did not report its version."),
        Refusal::OtherVersion { installed } => unpinned(checked.client, installed).0,
        Refusal::SignInUnread => format!("{title}'s sign-in status could not be read."),
        Refusal::SignedOut => format!("The seats' {title} home is not signed in."),
        Refusal::OtherSignIn { method, provider } => format!(
            "Claude Code would sign in through {method} with {provider}, not a Claude \
             subscription; that can bill by use."
        ),
        Refusal::ApiKey => "Codex is signed in with an API key, which bills by use.".to_owned(),
        Refusal::NotChatGpt => "Codex is not signed in with ChatGPT.".to_owned(),
        Refusal::OtherHome => {
            "Claude Code did not use the seats' own home, so the session would not be \
             isolated."
                .to_owned()
        }
        Refusal::ProfilesHeld { folder } => format!(
            "The seats' Anthropic profiles folder, {}, holds Anthropic profiles, which \
             could sign a session in another way.",
            folder.display()
        ),
        Refusal::ClaudeCodeSettings { file } => format!(
            "Machine-wide Claude Code settings in {} apply to every session, and the table \
             cannot check where they route it, which tools they give it or what they run.",
            file.display()
        ),
        Refusal::HomeSettings { file, fault } => home_settings_refused(file, fault),
        Refusal::CodexSettings { file } => format!(
            "Machine-wide Codex settings in {} apply to every session, and the table \
             cannot check where they route it or which tools they give it.",
            file.display()
        ),
        Refusal::SeatSignIn {
            home,
            link,
            sign_in,
        } => format!(
            "The Codex seat's home {} is signed in another way than your one sign-in: \
             {} is not a link to {}.",
            home.display(),
            link.display(),
            sign_in.display()
        ),
        Refusal::ChargesUnconfirmed => format!(
            "{title} cannot show whether the account allows charges past the plan, so the \
             table cannot check it."
        ),
        Refusal::Unchecked => format!(
            "{title} has not passed scripts/check-clients, the checks of the client with a \
             stand-in model, on this machine."
        ),
        Refusal::CheckedAtOtherVersion { checked } => format!(
            "{title} passed scripts/check-clients with {title} {checked}; {version} is installed."
        ),
        Refusal::CheckedWithOtherProfile => format!(
            "{title} passed scripts/check-clients with another launch profile than the \
             one this table gives its seats."
        ),
        cause => failed(cause),
    }
}

/// What stood in the way of a session or a record, in the table's words.
fn failed(cause: &Refusal) -> String {
    match cause {
        Refusal::Unusable { what, given } => {
            format!("A launch profile cannot hold {given:?} as its {what:?}.")
        }
        Refusal::CatalogUnread { error } => {
            format!("Codex's model catalog could not be read: {error}")
        }
        Refusal::CatalogRefused => "Codex did not give its model catalog.".to_owned(),
        Refusal::ModelMissing => {
            let pin = pin(Client::Codex);
            format!(
                "Codex {}'s model catalog has no {}, the model every seat plays on.",
                pin.version, pin.model
            )
        }
        Refusal::StateUnread { file } => {
            format!("cannot read Claude Code's state in {}", file.display())
        }
        Refusal::RuntimeTooDeep { folder } => format!(
            "{} is too deep for a session's runtime folder: Claude Code's messaging socket \
             would not fit there.",
            folder.display()
        ),
        Refusal::RuntimeNotPrivate { folder } => format!(
            "{} is not a folder only you can open, so no session uses it as its runtime \
             folder. Remove it and start again.",
            folder.display()
        ),
        Refusal::RuntimeRemoved { folder } => format!(
            "{} was removed as another session of this seat ended; start again.",
            folder.display()
        ),
        Refusal::File { doing, path, error } => {
            let path = path.display();
            match doing {
                Doing::KeepPrivate => format!("cannot keep {path} private: {error}"),
                Doing::Make => format!("cannot make {path}: {error}"),
                Doing::Write => format!("cannot write {path}: {error}"),
                Doing::Change => format!("cannot change {path}: {error}"),
                Doing::Link => format!("cannot link {path}: {error}"),
                Doing::Open => format!("cannot open {path}: {error}"),
                Doing::Hold => format!("cannot hold {path}: {error}"),
                Doing::Read => format!("cannot read {path}: {error}"),
                // Something that a later revision of the launcher does with a file.
                other => format!("{other:?} {path}: {error}"),
            }
        }
        // A cause that a later revision of the launcher adds.
        other => format!("{other:?}"),
    }
}

/// What is wrong with `file`, the seats' home's own Claude Code settings, in the table's
/// words.
fn home_settings_refused(file: &Path, fault: &SettingsFault) -> String {
    let source = format!("The seats' Claude Code settings in {}", file.display());
    match fault {
        SettingsFault::Unreadable => {
            format!("{source} cannot be read, so the session's route cannot be checked.")
        }
        SettingsFault::Sets { key } => format!(
            "{source} set {key}, which the table did not write there and cannot check: a \
             setting can bill a session, route it elsewhere or run commands in it."
        ),
        SettingsFault::OtherLogin => {
            format!("{source} set forceLoginMethod to another sign-in than a Claude subscription.")
        }
        // A fault that a later revision of the launcher adds.
        other => format!("{source} cannot be used: {other:?}."),
    }
}

/// What the owner can do about `cause`, when there is something.
fn fix(client: Client, cause: &Refusal, host: &Host) -> Option<String> {
    let name = client.name();
    Some(match cause {
        Refusal::NotInstalled => format!("Install {} and start again.", client.title()),
        Refusal::OtherVersion { installed } => unpinned(client, installed).1,
        Refusal::SignedOut
        | Refusal::OtherSignIn { .. }
        | Refusal::ApiKey
        | Refusal::NotChatGpt => format!(
            "Sign the seats' home in with {}: {}",
            match client {
                Client::ClaudeCode => "your Claude subscription (not the Console)",
                Client::Codex => "ChatGPT",
            },
            sign_in(client, &host.data)
        ),
        Refusal::ProfilesHeld { folder } => format!("Empty {}.", folder.display()),
        Refusal::ClaudeCodeSettings { file } => format!(
            "Remove {}: Claude Code plays no seat while it is there, whatever it says.",
            file.display()
        ),
        Refusal::HomeSettings { file, .. } => format!(
            "Remove it from {}; the table writes only {} there.",
            file.display(),
            crate::render::list(&shared::SETTINGS_WRITTEN.map(str::to_owned))
        ),
        Refusal::SeatSignIn { link, .. } => format!(
            "Remove {}; the launcher links it again to your sign-in.",
            link.display()
        ),
        Refusal::ChargesUnconfirmed => format!(
            "Check {}. Then record it: campaign-table --confirm-no-extra-usage {name}",
            usage_setting(client)
        ),
        Refusal::Unchecked
        | Refusal::CheckedAtOtherVersion { .. }
        | Refusal::CheckedWithOtherProfile => format!(
            "Run scripts/check-clients {name} from the table's checkout; it records the \
             check once it passes."
        ),
        _ => return None,
    })
}

/// Check whether `client` may play seats on `host` now.
pub fn readiness(client: Client, host: &Host) -> Readiness {
    Readiness::told(&host.launcher().readiness(client), host)
}

/// Record the owner's confirmation that `client`'s account allows no charges past the
/// plan, for the version installed now.
pub fn confirm_no_extra_usage(client: Client, host: &Host) -> Result<String, String> {
    let version = host
        .launcher()
        .confirm_no_charges(client, host.clock.wall())
        .map_err(|why| not_recorded(client, &why, host))?;
    Ok(format!(
        "Recorded: {} {version} plays seats with no charges past the plan. Record it again \
         after the client updates, and whenever the account's setting changes.",
        client.title()
    ))
}

/// Record that the opt-in checks of `client` passed with the installed version and the
/// launch profile this table gives it. `scripts/check-clients` records it, only once the
/// checks pass.
pub fn record_client_check(client: Client, host: &Host) -> Result<String, String> {
    let checked = host
        .launcher()
        .record_check(client, host.clock.wall())
        .map_err(|why| not_recorded(client, &why, host))?;
    Ok(format!(
        "Recorded: {} {} passed scripts/check-clients with launch profile {}.",
        client.title(),
        checked.version,
        &checked.fingerprint[..12]
    ))
}

fn not_recorded(client: Client, why: &NotRecorded, host: &Host) -> String {
    match why {
        NotRecorded::NoVersion(readiness) => Readiness::told(readiness, host).report(),
        // Each confirmation holds for one version, and only a pinned version may play.
        NotRecorded::OtherVersion { installed } => {
            let (why, fix) = unpinned(client, installed);
            format!("Nothing was recorded. {why} {fix}")
        }
        NotRecorded::Refused(cause) => failed(cause),
    }
}

/// The launch profile the table gives a client's seats, as text: for a PC seat and a GM
/// seat, in a prepared scene and in free play. A client check holds for the profile it was
/// run with, named by its fingerprint.
pub fn launch_profile(client: Client) -> Result<Profile, String> {
    GAME.profile(client).map_err(|cause| failed(&cause))
}

/// Whether the seat server, this process, may serve the seat `launch` names, the launch
/// file `file`. A seat handed to a client is served only to the session its launcher
/// started after the client passed its checks: the admission that launcher gave is in
/// this process's environment. A seat handed to the stand-in is served to the owner
/// driving it by hand, never to a client's session: a session's identifiers are in this
/// process's environment too, as [`unfolded_agent_players::client::session`] reads them.
/// `bridge` is this program, for the owner's message.
pub fn may_serve(launch: &crate::bridge::Launch, file: &Path, bridge: &Path) -> Result<(), String> {
    let seat = crate::table::capitalized(&launch.seat);
    match launch.client {
        Some(client) => {
            let title = client.title();
            let given = std::env::var(ADMISSION).ok();
            if launch.folder.as_deref().is_some_and(|folder| {
                unfolded_client_launch::admitted(client, folder, given.as_deref())
            }) {
                return Ok(());
            }
            Err(format!(
                "{seat}'s seat is handed to {title}, and its server serves only the session \
                 the launcher starts once {title} passes its checks. Start that session with:\n  \
                 {} --launch {}",
                shell_word(bridge.display()),
                shell_word(file.display())
            ))
        }
        None if unfolded_agent_players::client::session().is_some() => Err(format!(
            "{seat}'s seat is handed to a stand-in you drive by hand, not to an agent \
             session. To have Claude Code or Codex play it, hand it over with =claude or \
             =codex and start its session with campaign-seat --launch."
        )),
        None => Ok(()),
    }
}

/// What a seat's session is: whom it plays and how its bridge is started.
pub struct Seat<'a> {
    /// A name for the seat's session, unique to its table, seat and controller epoch.
    pub name: &'a str,
    pub role: crate::bridge::Role,
    /// The launch file its bridge reads.
    pub launch: &'a Path,
    /// The seat's folder for this controller epoch.
    pub folder: &'a Path,
    /// The bridge program.
    pub bridge: &'a Path,
}

impl Seat<'_> {
    /// The seat as the clients' launcher takes it.
    pub fn shared(&self) -> shared::Seat {
        shared::Seat {
            name: format!("campaign-{}", self.name),
            key: seat_key(self.launch),
            folder: self.folder.to_owned(),
            instructions: role_instructions(self.role),
            command: self.bridge.to_owned(),
            args: vec![
                "--seat".to_owned(),
                self.launch.to_string_lossy().into_owned(),
            ],
            tools: crate::bridge::tool_names(self.role)
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
        }
    }
}

/// Write `seat`'s profile for `client` and give the session that plays it. Nothing is
/// written for a client that is not ready.
pub fn prepare(client: Client, seat: &Seat, host: &Host) -> Result<Session, Readiness> {
    session(client, seat, host, Start::Fresh)
}

/// `seat`'s session for `client` as it last left it: its conversation in the seat's own
/// folder, of this controller epoch, continued with the same profile, and asked to return
/// to the table.
pub fn resume(client: Client, seat: &Seat, host: &Host) -> Result<Session, Readiness> {
    session(client, seat, host, Start::Continued)
}

fn session(client: Client, seat: &Seat, host: &Host, start: Start) -> Result<Session, Readiness> {
    host.launcher()
        .start(client, &seat.shared(), start)
        .map_err(|refused| Readiness::told(&refused, host))
}

/// The key of the seat whose launch file is `launch`, `<table>.<seat>.<epoch>.seat`:
/// `<table>.<seat>`, in letters, digits, `.`, `_` and `-`.
fn seat_key(launch: &Path) -> String {
    let stem = launch
        .file_stem()
        .map_or_else(|| "seat".into(), |stem| stem.to_string_lossy());
    let seat = match stem.rsplit_once('.') {
        Some((seat, epoch)) if epoch.bytes().all(|byte| byte.is_ascii_digit()) => seat,
        _ => &stem,
    };
    seat.chars()
        .enumerate()
        .map(|(at, c)| match c {
            '.' if at > 0 => c,
            c if c.is_ascii_alphanumeric() || c == '_' || c == '-' => c,
            _ => '-',
        })
        .collect()
}

/// The instructions a seat's session plays by. They name the game and the seat's part,
/// never who controls it.
pub fn role_instructions(role: crate::bridge::Role) -> String {
    format!(
        "{}\n\nUse only the {SERVER} tools; you have no others. Stay in your part. The table \
         tells you when something needs you, so wait for it rather than asking.\n",
        crate::bridge::instructions(role)
    )
}

/// `word` as one shell word, to show the owner a command they can paste: bare when the
/// shell reads it as itself, single-quoted otherwise. `=` is quoted, so that no word
/// reads as a variable assignment.
pub fn shell_word(word: impl std::fmt::Display) -> String {
    let text = word.to_string();
    if !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+,:@%".contains(c))
    {
        text
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::shell_word;

    #[test]
    fn a_word_the_shell_reads_as_itself_is_shown_bare_and_any_other_is_quoted() {
        let shown: Vec<String> = [
            "/home/you/.local/share/campaign-unfolded/original-scene.ilse.1.seat",
            "--resume",
            "",
            "/home/you/My Games/table.seat",
            "it's",
            "KEY=value",
            "$HOME",
        ]
        .into_iter()
        .map(shell_word)
        .collect();

        assert_eq!(
            shown,
            [
                "/home/you/.local/share/campaign-unfolded/original-scene.ilse.1.seat",
                "--resume",
                "''",
                "'/home/you/My Games/table.seat'",
                r"'it'\''s'",
                "'KEY=value'",
                "'$HOME'",
            ]
        );
    }
}
