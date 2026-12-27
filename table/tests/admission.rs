//! Admission of the subscription clients, with stand-ins for `claude` and `codex` on the
//! owner's PATH. The stand-ins answer the version and sign-in status calls as the clients
//! document them, and record how they were started; no real client runs.

mod support;

use campaign_table::Clock;
use campaign_table::admission::{self, Client, Host, OPENING, RESUMING, Seat};
use campaign_table::bridge::Role;
use campaign_table::runtime::RuntimeHold;
use serde_json::Value;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Claude Code's stand-in: its sign-in comes from files beside it, and it reports the
/// configuration directory it was given, as `claude auth status` does. It records how it
/// was started beside itself, not in a home it was given.
const CLAUDE: &str = r#"#!/bin/sh
here=$(dirname "$0")
case "$1" in
  --version) cat "$here/claude-version" ;;
  auth)
    env > "$here/claude-status-env"
    printf '{"loggedIn": %s, "authMethod": "%s", "apiProvider": "firstParty", "subscriptionType": "max", "configDirectory": "%s"}\n' \
      "$(cat "$here/claude-logged-in")" "$(cat "$here/claude-method")" "$CLAUDE_CONFIG_DIR"
    [ "$(cat "$here/claude-logged-in")" = true ] ;;
  *) printf '%s\n' "$@" > "$here/claude-args"; env > "$here/claude-env"; pwd > "$here/claude-cwd" ;;
esac
"#;

/// Codex's stand-in: `codex login status` writes its answer to standard error.
const CODEX: &str = r#"#!/bin/sh
here=$(dirname "$0")
case "$1" in
  --version) cat "$here/codex-version" ;;
  login)
    env > "$here/codex-status-env"
    cat "$here/codex-status" >&2
    [ "$(cat "$here/codex-status")" != "Not logged in" ] ;;
  debug) [ "$*" = "debug models --bundled" ] && cat "$here/codex-models" ;;
  *) printf '%s\n' "$@" > "$here/codex-args"; env > "$here/codex-env" ;;
esac
"#;

/// The catalog the stand-in Codex says it ships with, `codex debug models --bundled`: the
/// pinned model as 0.180.0 ships it, which runs every tool through code mode, and another.
const BUNDLED_MODELS: &str = r#"{"models": [
  {"slug": "gpt-6.3-astra", "tool_mode": "code_mode_only"},
  {"slug": "gpt-6.2-sol", "display_name": "GPT-6.2-Sol", "tool_mode": "code_mode_only",
   "apply_patch_tool_type": "freeform", "supports_search_tool": true,
   "experimental_supported_tools": ["request_user_input_async", "send_message_to_user_async", "clock"],
   "supported_reasoning_levels": [{"effort": "high", "description": "Greater reasoning depth"}]}
]}"#;

struct Machine {
    _dir: tempfile::TempDir,
    _root: tempfile::TempDir,
    bin: PathBuf,
    home: PathBuf,
    host: Host,
}

impl Machine {
    /// A machine whose owner has both clients signed in with their subscriptions, and an
    /// environment that would route a session to paid API use.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        let home = dir.path().join("home");
        let data = dir.path().join("data");
        let stand_in = support::stand_in_root();
        let root = stand_in.path().to_owned();
        for folder in [&bin, &home, &data] {
            std::fs::create_dir_all(folder).unwrap();
        }
        for (name, script) in [("claude", CLAUDE), ("codex", CODEX)] {
            support::install_script(&bin.join(name), script);
        }
        let machine = Self {
            host: Host {
                env: [
                    ("PATH", format!("{}:/usr/bin:/bin", bin.display())),
                    ("HOME", home.display().to_string()),
                    ("ANTHROPIC_API_KEY", "sk-not-a-key".to_owned()),
                    (
                        "CLAUDE_CONFIG_DIR",
                        home.join(".claude").display().to_string(),
                    ),
                    ("OPENAI_API_KEY", "sk-not-a-key".to_owned()),
                    ("CODEX_HOME", home.join(".codex").display().to_string()),
                    ("TMPDIR", home.join("tmp").display().to_string()),
                    (
                        "XDG_CONFIG_HOME",
                        home.join(".config").display().to_string(),
                    ),
                ]
                .into_iter()
                .map(|(key, value)| (OsString::from(key), OsString::from(value)))
                .collect(),
                root,
                data,
                clock: Clock::manual(),
            },
            _dir: dir,
            _root: stand_in,
            bin,
            home,
        };
        machine.set("claude-version", "2.1.358 (Claude Code)");
        machine.set("claude-logged-in", "true");
        machine.set("claude-method", "claude.ai");
        machine.set("codex-version", "codex-cli 0.180.0");
        machine.set("codex-status", "Logged in using ChatGPT");
        machine.set("codex-models", BUNDLED_MODELS);
        machine
    }

    fn set(&self, file: &str, text: &str) {
        std::fs::write(self.bin.join(file), text).unwrap();
    }

    fn confirmed(self) -> Self {
        for client in Client::ALL {
            admission::confirm_no_extra_usage(client, &self.host).unwrap();
            admission::record_client_check(client, &self.host).unwrap();
        }
        self
    }

    fn recorded(&self, file: &str) -> String {
        std::fs::read_to_string(self.bin.join(file))
            .unwrap_or_else(|_| panic!("The stand-in recorded no {file}"))
    }

    fn launch_file(&self) -> PathBuf {
        self.host.data.join("table.ilse.seat")
    }

    fn folder(&self) -> PathBuf {
        self.host.data.join("table.seats/ilse-1")
    }
}

fn seat<'a>(machine: &'a Machine, launch: &'a Path, folder: &'a Path) -> Seat<'a> {
    let _ = machine;
    Seat {
        name: "ilse",
        role: Role::Pc,
        launch,
        folder,
        bridge: Path::new("/opt/campaign/campaign-seat"),
    }
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn env_of(session: &admission::Session, key: &str) -> Option<String> {
    session
        .env
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.to_string_lossy().into_owned())
}

#[test]
fn claude_code_plays_a_seat_from_its_own_home_with_only_the_seats_tools() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());

    let ready = admission::readiness(Client::ClaudeCode, &machine.host);
    let session = admission::prepare(
        Client::ClaudeCode,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .expect("Claude Code may play");

    let home = machine.host.data.join("clients/claude");
    assert!(ready.ready, "{}", ready.report());
    assert_eq!(ready.version.as_deref(), Some("2.1.358"));
    let args: Vec<String> = session
        .args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    for wanted in [
        ["--strict-mcp-config", "--mcp-config"],
        ["--tools", ""],
        ["--allowedTools", "mcp__campaign-seat"],
        ["--permission-mode", "dontAsk"],
        ["--setting-sources", "user"],
    ] {
        assert!(
            args.windows(2).any(|pair| pair == wanted),
            "{wanted:?} in {args:?}"
        );
    }
    // Claude Code 2.1.347 listed each folder above a file its command line names by a full
    // path, the owner's home included, under `strace` on 2026-12-15: the session names its
    // files from its own folder.
    assert_eq!(session.folder, folder);
    for (flag, file) in [
        ("--mcp-config", "mcp.json"),
        ("--append-system-prompt-file", "role.md"),
    ] {
        assert!(
            args.windows(2).any(|pair| pair == [flag, file]),
            "{flag} {file} in {args:?}"
        );
        assert!(
            folder.join(file).is_file(),
            "{file} is in the seat's folder"
        );
    }
    let data = machine.host.data.to_string_lossy().into_owned();
    assert!(
        !args.iter().any(|arg| arg.contains(&data)),
        "An argument names a path in the table's data folder: {args:?}"
    );
    let mcp: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap()).unwrap();
    let servers = mcp["mcpServers"].as_object().unwrap();
    assert_eq!(servers.keys().collect::<Vec<_>>(), ["campaign-seat"]);
    assert_eq!(
        servers["campaign-seat"]["args"],
        serde_json::json!(["--seat", launch])
    );
    assert_eq!(
        env_of(&session, "CLAUDE_CONFIG_DIR"),
        Some(home.display().to_string())
    );
    assert_eq!(
        env_of(&session, "ANTHROPIC_CONFIG_DIR"),
        Some(home.join("profiles").display().to_string())
    );
    assert_eq!(
        env_of(&session, "CLAUDE_CODE_DISABLE_CLAUDE_MDS").as_deref(),
        Some("1")
    );
    assert_eq!(env_of(&session, "ANTHROPIC_API_KEY"), None);
    assert_eq!(env_of(&session, "OPENAI_API_KEY"), None);
    let status_env = machine.recorded("claude-status-env");
    assert!(!status_env.contains("ANTHROPIC_API_KEY"), "{status_env}");
    assert!(
        status_env.contains(&format!("CLAUDE_CONFIG_DIR={}", home.display())),
        "{status_env}"
    );
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&folder.join("mcp.json")), 0o600);
    let settings = std::fs::read_to_string(home.join("settings.json")).unwrap();
    assert!(
        settings.contains("\"forceLoginMethod\": \"claudeai\""),
        "{settings}"
    );
    let report = ready.report();
    assert!(
        report.contains(
            "Left out of the session's environment: ANTHROPIC_API_KEY, CLAUDE_CONFIG_DIR, \
             OPENAI_API_KEY, CODEX_HOME."
        ),
        "{report}"
    );
}

/// Claude Code 2.1.346 sends a prompt given at launch before the seat's tool server has
/// connected, so that first turn reaches the model with no tools. Measured against a fake
/// model server (`tests/pinned_claude.rs`): no setting makes it wait. A prompt typed once
/// the session shows its prompt reaches the model with the seat's tools.
#[test]
fn a_claude_code_session_is_given_no_prompt_at_launch_and_the_owner_types_it() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    let seat = seat(&machine, &launch, &folder);

    let fresh = admission::prepare(Client::ClaudeCode, &seat, &machine.host).unwrap();
    let resumed = admission::resume(Client::ClaudeCode, &seat, &machine.host).unwrap();
    let codex = admission::prepare(Client::Codex, &seat, &machine.host).unwrap();
    let codex_resumed = admission::resume(Client::Codex, &seat, &machine.host).unwrap();

    for session in [&fresh, &resumed] {
        for words in [OPENING, RESUMING] {
            assert!(
                !session.args.iter().any(|arg| arg == words),
                "{words:?} in {:?}",
                session.args
            );
        }
    }
    assert_eq!(
        fresh.args.last().map(OsString::as_os_str),
        Some(std::ffi::OsStr::new("role.md"))
    );
    assert_eq!(
        resumed.args.last().map(OsString::as_os_str),
        Some(std::ffi::OsStr::new("--continue"))
    );
    assert_eq!(fresh.typed, Some(OPENING));
    assert_eq!(resumed.typed, Some(RESUMING));
    // Codex takes its opening at launch; only its resumed session is asked by hand.
    assert_eq!(codex.args.last(), Some(&OsString::from(OPENING)));
    assert_eq!(codex.typed, None);
    assert_eq!(codex_resumed.typed, Some(RESUMING));
    // A Claude Code seat has no slash commands: the owner is told how to close it.
    assert_eq!(fresh.closing, Some(support::CLAUDE_CLOSES));
    assert_eq!(resumed.closing, Some(support::CLAUDE_CLOSES));
    assert_eq!(codex.closing, None);
    assert_eq!(codex_resumed.closing, None);
}

#[test]
fn a_claude_code_seat_is_offered_its_tools_without_tool_search() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());

    let session = admission::prepare(
        Client::ClaudeCode,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .unwrap();

    // With tool search on, the client adds a placeholder tool of its own beside the
    // seat's four.
    assert_eq!(
        env_of(&session, "ENABLE_TOOL_SEARCH").as_deref(),
        Some("false")
    );
}

/// The subscription route's `advisor`, which only the client's switch turns off; see
/// `docs/what-clients-do-at-a-seat.md`. `EndConversation`, which nothing removes, is
/// observed by the pinned check (`tests/pinned_claude.rs`).
#[test]
fn a_claude_code_seat_switches_the_advisor_off() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    let seat = seat(&machine, &launch, &folder);

    let fresh = admission::prepare(Client::ClaudeCode, &seat, &machine.host).unwrap();
    let resumed = admission::resume(Client::ClaudeCode, &seat, &machine.host).unwrap();

    for session in [&fresh, &resumed] {
        assert_eq!(
            env_of(session, "CLAUDE_CODE_DISABLE_ADVISOR_TOOL").as_deref(),
            Some("1")
        );
    }
}

/// Claude Code's prompt suggestions, each a model call after the turn that the table never
/// sees, are off in fresh and resumed sessions; see `docs/what-clients-do-at-a-seat.md`.
/// The pinned check (`tests/pinned_claude.rs`) observes that no call is made.
#[test]
fn a_claude_code_seat_switches_prompt_suggestions_off() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    let seat = seat(&machine, &launch, &folder);

    let fresh = admission::prepare(Client::ClaudeCode, &seat, &machine.host).unwrap();
    let resumed = admission::resume(Client::ClaudeCode, &seat, &machine.host).unwrap();

    for session in [&fresh, &resumed] {
        assert_eq!(
            env_of(session, "CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION").as_deref(),
            Some("false")
        );
    }
}

/// Claude Code's request for a name for each session, a model call beside its turns that
/// the table never sees, is off in fresh and resumed sessions; see
/// `docs/what-clients-do-at-a-seat.md`. The pinned check (`tests/pinned_claude.rs`)
/// observes that no such call is made.
#[test]
fn a_claude_code_seat_switches_the_sessions_title_off() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    let seat = seat(&machine, &launch, &folder);

    let fresh = admission::prepare(Client::ClaudeCode, &seat, &machine.host).unwrap();
    let resumed = admission::resume(Client::ClaudeCode, &seat, &machine.host).unwrap();

    for session in [&fresh, &resumed] {
        assert_eq!(
            env_of(session, "CLAUDE_CODE_DISABLE_TERMINAL_TITLE").as_deref(),
            Some("1")
        );
    }
}

/// No session is given the owner's session bus, runtime folder or display; see
/// `docs/what-clients-do-at-a-seat.md`.
#[test]
fn no_session_is_pointed_at_the_owners_session_bus_runtime_folder_or_display() {
    let mut machine = Machine::new().confirmed();
    let runtime = machine.home.parent().unwrap().join("run/user/1000");
    std::fs::create_dir_all(&runtime).unwrap();
    let displays =
        support::pause::OWNERS_DISPLAYS.map(|(display, value)| (display, value.to_owned()));
    for (key, value) in [
        ("XDG_RUNTIME_DIR", runtime.display().to_string()),
        (
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", runtime.join("bus").display()),
        ),
    ]
    .into_iter()
    .chain(displays)
    {
        machine
            .host
            .env
            .push((OsString::from(key), OsString::from(value)));
    }
    let (launch, folder) = (machine.launch_file(), machine.folder());

    for client in Client::ALL {
        let session =
            admission::prepare(client, &seat(&machine, &launch, &folder), &machine.host).unwrap();
        let own = PathBuf::from(env_of(&session, "XDG_RUNTIME_DIR").unwrap());

        assert_eq!(
            env_of(&session, "DBUS_SESSION_BUS_ADDRESS"),
            Some(format!(
                "unix:path={}",
                own.join("no-session-bus").display()
            )),
            "{}",
            client.name()
        );
        assert!(!own.join("no-session-bus").exists());
        for (display, _) in support::pause::OWNERS_DISPLAYS {
            assert_eq!(env_of(&session, display), None, "{}", client.name());
        }
        for (variable, value) in &session.env {
            assert!(
                !value
                    .to_string_lossy()
                    .contains(&runtime.display().to_string()),
                "{} gives the session {variable:?}={value:?}, in the owner's runtime folder",
                client.name()
            );
        }
        let status_env = machine.recorded(&format!("{}-status-env", client.name()));
        assert!(
            !status_env.contains(&runtime.display().to_string()),
            "{status_env}"
        );
    }
    let settings: Value = serde_json::from_str(
        &std::fs::read_to_string(machine.host.data.join("clients/claude/settings.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(settings["crossSessionInbound"], "refuse", "{settings}");
    let ready = admission::readiness(Client::ClaudeCode, &machine.host);
    assert!(ready.ready, "{}", ready.report());
}

/// A runtime folder of the seat's own, short enough to hold Claude Code's messaging socket,
/// which a seat's folder can be too deep for; see `docs/what-clients-do-at-a-seat.md`.
#[test]
fn each_seat_gets_a_short_private_runtime_folder_of_its_own() {
    let machine = Machine::new().confirmed();
    let launch = machine.launch_file();
    let deep = "the-ferry-crossing-at-the-weir-on-a-wet-night-2026-12-12.seats/garrow-1";
    let folders = [machine.folder(), machine.host.data.join(deep)];
    let mut runtimes: Vec<(&Path, PathBuf)> = Vec::new();

    for client in Client::ALL {
        for folder in &folders {
            let session =
                admission::prepare(client, &seat(&machine, &launch, folder), &machine.host)
                    .unwrap();
            let runtime = PathBuf::from(env_of(&session, "XDG_RUNTIME_DIR").unwrap());
            let socket = runtime.join("cc-socks/4194304.sock");

            let meta = std::fs::symlink_metadata(&runtime).unwrap();
            assert!(meta.is_dir(), "{}", runtime.display());
            assert_eq!(mode(&runtime), 0o700, "{}", runtime.display());
            assert_eq!(
                std::os::unix::fs::MetadataExt::uid(&meta),
                std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(folder).unwrap())
            );
            assert!(
                socket.as_os_str().len() < 104,
                "{} is too long for a socket path",
                socket.display()
            );
            assert!(!runtime.starts_with(folder), "{}", runtime.display());
            for (other, theirs) in &runtimes {
                assert_eq!(
                    *other == folder.as_path(),
                    *theirs == runtime,
                    "{} for {} and {} for {}",
                    runtime.display(),
                    folder.display(),
                    theirs.display(),
                    other.display()
                );
            }
            runtimes.push((folder, runtime));
        }
    }
}

/// Only Claude Code keeps a messaging socket in a session's runtime folder, so only a
/// Claude Code seat is refused a runtime folder too deep to hold one; see
/// `docs/what-clients-do-at-a-seat.md`.
#[test]
fn only_a_claude_code_seat_needs_a_runtime_folder_that_holds_its_messaging_socket() {
    let mut machine = Machine::new().confirmed();
    // A machine whose temporary folder is so deep that no socket path in it fits.
    let deep = machine.host.root.join("a".repeat(104));
    std::fs::create_dir_all(deep.join("tmp")).unwrap();
    machine.host.root = deep;
    let (launch, folder) = (machine.launch_file(), machine.folder());
    let seat = seat(&machine, &launch, &folder);

    let codex = admission::prepare(Client::Codex, &seat, &machine.host);
    let claude = admission::prepare(Client::ClaudeCode, &seat, &machine.host);

    let codex = codex.unwrap_or_else(|refused| panic!("{}", refused.report()));
    let runtime = PathBuf::from(env_of(&codex, "XDG_RUNTIME_DIR").unwrap());
    assert!(
        runtime.starts_with(&machine.host.root),
        "{}",
        runtime.display()
    );
    assert_eq!(mode(&runtime), 0o700, "{}", runtime.display());
    let report = claude.unwrap_err().report();
    assert!(
        report.contains("is too deep for a session's runtime folder"),
        "{report}"
    );
}

/// A seat's runtime folder lies in the machine's shared `/tmp`, so one that someone else
/// could open is never used.
#[test]
fn a_runtime_folder_others_can_open_is_refused() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    let seat = seat(&machine, &launch, &folder);
    let first = admission::prepare(Client::ClaudeCode, &seat, &machine.host).unwrap();
    let runtime = PathBuf::from(env_of(&first, "XDG_RUNTIME_DIR").unwrap());
    std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o755)).unwrap();

    let refused = admission::prepare(Client::ClaudeCode, &seat, &machine.host).unwrap_err();

    let report = refused.report();
    assert!(
        report.contains(&format!(
            "{} is not a folder only you can open",
            runtime.display()
        )),
        "{report}"
    );
}

#[test]
fn a_claude_code_seat_starts_past_first_run_prompts_with_no_plugin_marketplace() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    let home = machine.host.data.join("clients/claude");
    // What Claude Code itself keeps in the seats' home: its sign-in and other folders.
    std::fs::write(
        home.join(".claude.json"),
        r#"{"oauthAccount": {"emailAddress": "kept"}, "projects": {"/elsewhere": {"kept": true}}}"#,
    )
    .unwrap();

    let session = admission::prepare(
        Client::ClaudeCode,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .unwrap();

    let config: Value =
        serde_json::from_str(&std::fs::read_to_string(home.join(".claude.json")).unwrap()).unwrap();
    assert_eq!(config["hasCompletedOnboarding"], true, "{config}");
    let trusted = &config["projects"][folder.to_str().unwrap()]["hasTrustDialogAccepted"];
    assert_eq!(trusted, true, "{config}");
    assert_eq!(config["oauthAccount"]["emailAddress"], "kept", "{config}");
    assert_eq!(config["projects"]["/elsewhere"]["kept"], true, "{config}");
    assert_eq!(mode(&home.join(".claude.json")), 0o600);
    let settings: Value =
        serde_json::from_str(&std::fs::read_to_string(home.join("settings.json")).unwrap())
            .unwrap();
    assert_eq!(settings["theme"], "dark", "{settings}");
    assert_eq!(settings["forceLoginMethod"], "claudeai", "{settings}");
    assert_eq!(
        env_of(
            &session,
            "CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL"
        )
        .as_deref(),
        Some("1")
    );
    let ready = admission::readiness(Client::ClaudeCode, &machine.host);
    assert!(ready.ready, "{}", ready.report());
}

/// Every Claude Code seat at every table shares the seats' home, whose `projects` folder
/// holds each seat's transcripts. Claude Code's retention sweep deletes transcripts older
/// than `cleanupPeriodDays` (30 by default) across the whole home, so one seat's client
/// would delete other seats' records. 2.1.346 refuses 0; a century keeps them all.
#[test]
fn a_claude_code_seats_client_deletes_no_sessions_transcripts() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    let settings = machine.host.data.join("clients/claude/settings.json");
    std::fs::write(&settings, r#"{"cleanupPeriodDays": 7}"#).unwrap();

    admission::prepare(
        Client::ClaudeCode,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .unwrap();

    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    assert!(
        written["cleanupPeriodDays"]
            .as_u64()
            .is_some_and(|days| days >= 36_500),
        "{written}"
    );

    // Machine-wide settings outrank the home's: one that keeps transcripts for less time is
    // refused, with what to change and where; one that keeps them as long or longer is not.
    let managed = machine.host.root.join("etc/claude-code");
    std::fs::create_dir_all(&managed).unwrap();
    let file = managed.join("managed-settings.json");
    let with_managed = |days: &str| {
        std::fs::write(&file, format!(r#"{{"cleanupPeriodDays": {days}}}"#)).unwrap();
        admission::readiness(Client::ClaudeCode, &machine.host)
    };
    let shorter = with_managed("30");
    let as_long = with_managed("36500");
    let longer = with_managed("50000");

    assert!(!shorter.ready, "{}", shorter.report());
    let shown = file.display().to_string();
    assert!(
        shorter
            .refused
            .iter()
            .any(|why| why.contains("cleanupPeriodDays to 30") && why.contains(&shown)),
        "{}",
        shorter.report()
    );
    assert!(
        shorter.fix.iter().any(|fix| fix.contains(&shown)
            && fix.contains("cleanupPeriodDays")
            && fix.contains("36500")),
        "{}",
        shorter.report()
    );
    assert!(as_long.ready, "{}", as_long.report());
    assert!(longer.ready, "{}", longer.report());
}

/// The table writes a few keys into the seats' own settings, and the check, which refuses
/// anything else there, names every one of them when it asks the owner to remove the rest.
#[test]
fn the_check_names_every_key_the_table_writes_into_the_seats_settings() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    admission::prepare(
        Client::ClaudeCode,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .unwrap();
    let settings = machine.host.data.join("clients/claude/settings.json");
    let mut written: Value =
        serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    let mut keys: Vec<String> = written.as_object().unwrap().keys().cloned().collect();
    written["hooks"] = serde_json::json!({"SessionStart": []});
    std::fs::write(&settings, written.to_string()).unwrap();

    let ready = admission::readiness(Client::ClaudeCode, &machine.host);

    assert!(!ready.ready, "{}", ready.report());
    let fix = ready
        .fix
        .iter()
        .find_map(|fix| fix.split_once("the table writes only "))
        .map(|(_, named)| named.trim_end_matches(" there."))
        .unwrap_or_else(|| panic!("No key named: {}", ready.report()));
    let mut named: Vec<String> = fix
        .split([',', ' '])
        .filter(|word| !word.is_empty() && *word != "and")
        .map(str::to_owned)
        .collect();
    keys.sort();
    named.sort();
    assert_eq!(named, keys, "{fix}");
}

#[test]
fn a_claude_code_seat_plays_on_opus_5_6_by_its_full_name_at_high_effort_whether_fresh_or_resumed() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    let seat = seat(&machine, &launch, &folder);

    let fresh = admission::prepare(Client::ClaudeCode, &seat, &machine.host).unwrap();
    let resumed = admission::resume(Client::ClaudeCode, &seat, &machine.host).unwrap();

    for session in [&fresh, &resumed] {
        let args: Vec<String> = session
            .args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        // The full name: an alias, such as `opus`, does not hold a seat to one version.
        for wanted in [["--model", "claude-opus-5-6"], ["--effort", "high"]] {
            assert!(
                args.windows(2).any(|pair| pair == wanted),
                "{wanted:?} in {args:?}"
            );
        }
    }
    // The session's own instructions do not say what plays it.
    let role = std::fs::read_to_string(folder.join("role.md")).unwrap();
    for named in ["opus", "effort"] {
        assert!(!role.to_lowercase().contains(named), "{named} in {role}");
    }
}

#[test]
fn a_codex_seat_plays_on_sol_at_high_reasoning_effort_set_by_its_own_profile() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());

    admission::prepare(
        Client::Codex,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .unwrap();

    let home = machine.host.data.join("clients/codex/seats/table.ilse");
    let profile = std::fs::read_to_string(home.join("campaign-ilse.config.toml")).unwrap();
    // Keys before the first table header are the profile's own, not a tool server's.
    let own: Vec<&str> = profile
        .lines()
        .take_while(|line| !line.starts_with('['))
        .collect();
    for line in [
        "model = \"gpt-6.2-sol\"",
        "model_reasoning_effort = \"high\"",
    ] {
        assert!(own.contains(&line), "{line} in\n{profile}");
    }
    // The session's own instructions do not say what plays it.
    let instructions = own
        .iter()
        .find(|line| line.starts_with("developer_instructions = "))
        .expect("The profile gives the seat's instructions");
    for named in ["gpt-6.2-sol", "effort"] {
        assert!(!instructions.contains(named), "{named} in {instructions}");
    }
}

#[test]
fn the_readiness_check_tells_the_owner_the_model_and_effort_each_clients_seats_play_on() {
    let machine = Machine::new().confirmed();

    let claude = admission::readiness(Client::ClaudeCode, &machine.host);
    let codex = admission::readiness(Client::Codex, &machine.host);

    for (ready, line) in [
        (
            &claude,
            "Every seat's session plays on claude-opus-5-6 at high effort.",
        ),
        (
            &codex,
            "Every seat's session plays on gpt-6.2-sol at high effort.",
        ),
    ] {
        assert!(ready.ready, "{}", ready.report());
        assert!(
            ready.report().contains(&format!("  - {line}\n")),
            "{}",
            ready.report()
        );
    }
}

#[test]
fn codex_plays_a_seat_from_its_own_home_signed_in_with_chatgpt_only() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());

    let session = admission::prepare(
        Client::Codex,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .expect("Codex may play");

    let root = machine.host.data.join("clients/codex");
    let home = root.join("seats/table.ilse");
    assert_eq!(
        session.args,
        [
            OsString::from("--profile"),
            "campaign-ilse".into(),
            "--cd".into(),
            folder.clone().into(),
            OPENING.into(),
        ]
    );
    assert_eq!(
        env_of(&session, "CODEX_HOME"),
        Some(home.display().to_string())
    );
    assert_eq!(env_of(&session, "OPENAI_API_KEY"), None);
    let base = std::fs::read_to_string(home.join("config.toml")).unwrap();
    for line in [
        "forced_login_method = \"chatgpt\"",
        "model_provider = \"openai\"",
        "project_doc_max_bytes = 0",
        "shell_tool = false",
    ] {
        assert!(base.lines().any(|found| found == line), "{line} in\n{base}");
    }
    let profile = std::fs::read_to_string(home.join("campaign-ilse.config.toml")).unwrap();
    assert!(profile.contains("[mcp_servers.campaign-seat]"), "{profile}");
    assert!(
        profile.contains(&format!("args = [\"--seat\", \"{}\"]", launch.display())),
        "{profile}"
    );
    assert!(
        profile.contains(
            "enabled_tools = [\"get_context\", \"read_dossier\", \"speak\", \"choose_option\", \"wait_for_event\"]"
        ),
        "{profile}"
    );
    assert!(
        !profile.contains("narrate"),
        "A PC has no GM tools: {profile}"
    );
    let status_env = machine.recorded("codex-status-env");
    assert!(!status_env.contains("OPENAI_API_KEY"), "{status_env}");
    assert!(
        status_env.contains(&format!("CODEX_HOME={}", root.display())),
        "{status_env}"
    );
}

#[test]
fn each_clients_processes_run_from_homes_of_their_own_never_the_owners() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    let owners = machine.home.display().to_string();

    for client in Client::ALL {
        let session =
            admission::prepare(client, &seat(&machine, &launch, &folder), &machine.host).unwrap();

        // A session's home is its seat's own folder, which is also where it runs, so no
        // folder of the owner's lies between where it runs and its home.
        for (variable, wanted) in [
            ("HOME", folder.clone()),
            ("XDG_CONFIG_HOME", folder.join(".config")),
            ("XDG_DATA_HOME", folder.join(".local/share")),
            ("XDG_STATE_HOME", folder.join(".local/state")),
            ("XDG_CACHE_HOME", folder.join(".cache")),
            (
                "GIT_CEILING_DIRECTORIES",
                folder.parent().unwrap().to_owned(),
            ),
        ] {
            assert_eq!(
                env_of(&session, variable),
                Some(wanted.display().to_string()),
                "{variable} for {}",
                client.name()
            );
        }
        assert_eq!(session.folder, folder);
        // Each client still plays from its own home, a Codex seat's signed in by the
        // owner's one sign-in.
        let client_home = match client {
            Client::ClaudeCode => machine.host.data.join("clients/claude"),
            Client::Codex => machine.host.data.join("clients/codex/seats/table.ilse"),
        };
        let variable = match client {
            Client::ClaudeCode => "CLAUDE_CONFIG_DIR",
            Client::Codex => "CODEX_HOME",
        };
        assert_eq!(
            env_of(&session, variable),
            Some(client_home.display().to_string())
        );
        if client == Client::Codex {
            assert_eq!(
                std::fs::read_link(client_home.join("auth.json")).unwrap(),
                machine.host.data.join("clients/codex/auth.json")
            );
        }
        for (variable, value) in &session.env {
            assert!(
                !value.to_string_lossy().contains(&owners),
                "{} gives the session {variable:?}={value:?}, in the owner's home",
                client.name()
            );
        }
        // The launcher's checks run the client from a home beside the client's own.
        let own = machine
            .host
            .data
            .join(format!("clients/{}-home", client.name()));
        assert_eq!(mode(&own), 0o700);
        let status_env = machine.recorded(&format!("{}-status-env", client.name()));
        let wanted = format!("HOME={}", own.display());
        assert!(
            status_env.lines().any(|line| line == wanted),
            "{status_env}"
        );
        assert!(!status_env.contains(&owners), "{status_env}");
    }
}

#[test]
fn a_client_that_is_not_signed_in_says_how_to_sign_its_home_in() {
    let machine = Machine::new().confirmed();
    machine.set("claude-logged-in", "false");
    machine.set("codex-status", "Not logged in");

    let claude = admission::readiness(Client::ClaudeCode, &machine.host);
    let codex = admission::readiness(Client::Codex, &machine.host);

    assert!(!claude.ready && !codex.ready);
    let home = machine.host.data.join("clients");
    assert_eq!(
        claude.fix,
        [format!(
            "Sign the seats' home in with your Claude subscription (not the Console): \
             CLAUDE_CONFIG_DIR={} claude auth login",
            home.join("claude").display()
        )]
    );
    assert_eq!(
        codex.fix,
        [format!(
            "Sign the seats' home in with ChatGPT: CODEX_HOME={} codex login",
            home.join("codex").display()
        )]
    );
}

#[test]
fn a_sign_in_that_bills_by_use_is_refused() {
    let machine = Machine::new().confirmed();
    machine.set("claude-method", "api_key");
    machine.set(
        "codex-status",
        "Logged in using an API key - sk-proj-***abcd",
    );
    let (launch, folder) = (machine.launch_file(), machine.folder());

    let claude = admission::readiness(Client::ClaudeCode, &machine.host);
    let codex = admission::prepare(
        Client::Codex,
        &seat(&machine, &launch, &folder),
        &machine.host,
    );

    assert!(!claude.ready);
    assert!(
        claude.refused[0].contains("api_key"),
        "{:?}",
        claude.refused
    );
    let codex = codex.expect_err("Codex is refused");
    assert!(codex.refused[0].contains("API key"), "{:?}", codex.refused);
    assert!(!folder.exists(), "Nothing is written for a refused client");
}

#[test]
fn machine_wide_settings_that_route_every_session_are_refused() {
    let machine = Machine::new().confirmed();
    let claude_managed = machine.host.root.join("etc/claude-code");
    std::fs::create_dir_all(&claude_managed).unwrap();
    std::fs::write(
        claude_managed.join("managed-settings.json"),
        r#"{"apiKeyHelper": "/usr/local/bin/key"}"#,
    )
    .unwrap();
    let codex_managed = machine.host.root.join("etc/codex");
    std::fs::create_dir_all(&codex_managed).unwrap();
    std::fs::write(codex_managed.join("managed_config.toml"), "").unwrap();

    let claude = admission::readiness(Client::ClaudeCode, &machine.host);
    let codex = admission::readiness(Client::Codex, &machine.host);

    assert!(!claude.ready && !codex.ready);
    assert!(
        claude
            .refused
            .iter()
            .any(|why| why.contains("apiKeyHelper")),
        "{:?}",
        claude.refused
    );
    assert!(
        codex
            .refused
            .iter()
            .any(|why| why.contains("managed_config.toml")),
        "{:?}",
        codex.refused
    );
}

#[test]
fn neither_client_plays_until_the_owner_confirms_no_charges_past_the_plan_for_its_version() {
    let machine = Machine::new();

    admission::record_client_check(Client::ClaudeCode, &machine.host).unwrap();
    let unconfirmed = admission::readiness(Client::ClaudeCode, &machine.host);
    admission::confirm_no_extra_usage(Client::ClaudeCode, &machine.host).unwrap();
    let confirmed = admission::readiness(Client::ClaudeCode, &machine.host);
    machine.set("claude-version", "2.2.0 (Claude Code)");
    let updated = admission::readiness(Client::ClaudeCode, &machine.host);
    let codex = admission::readiness(Client::Codex, &machine.host);

    assert!(!unconfirmed.ready);
    assert!(
        unconfirmed.refused[0].contains("cannot show whether the account allows charges"),
        "{:?}",
        unconfirmed.refused
    );
    assert!(
        unconfirmed.fix[0].contains("campaign-table --confirm-no-extra-usage claude"),
        "{:?}",
        unconfirmed.fix
    );
    assert!(confirmed.ready, "{}", confirmed.report());
    assert!(!updated.ready, "{}", updated.report());
    assert!(!codex.ready, "Codex was not confirmed: {}", codex.report());
}

#[test]
fn a_client_missing_from_path_is_not_ready() {
    let machine = Machine::new().confirmed();
    std::fs::remove_file(machine.bin.join("codex")).unwrap();

    let codex = admission::readiness(Client::Codex, &machine.host);

    assert!(!codex.ready);
    assert_eq!(codex.refused, ["Codex is not installed on PATH."]);
}

#[test]
fn codex_reports_api_key_sign_in_forced_off_only_once_it_reads_that_in_the_seats_home() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    let config = machine.host.data.join("clients/codex/config.toml");

    let unwritten = admission::readiness(Client::Codex, &machine.host);
    admission::prepare(
        Client::Codex,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .expect("Codex may play");
    let written = admission::readiness(Client::Codex, &machine.host);
    let base = std::fs::read_to_string(&config).unwrap();
    std::fs::write(
        &config,
        base.replace("forced_login_method = \"chatgpt\"\n", ""),
    )
    .unwrap();
    let edited = admission::readiness(Client::Codex, &machine.host);

    let forced = "API-key sign-in is forced off in the seats' Codex home.";
    assert!(unwritten.ready && written.ready && edited.ready);
    assert!(
        !unwritten
            .found
            .iter()
            .any(|found| found.contains("forced off")),
        "{}",
        unwritten.report()
    );
    assert!(
        written.found.iter().any(|found| found == forced),
        "{}",
        written.report()
    );
    assert!(
        !edited
            .found
            .iter()
            .any(|found| found.contains("forced off")),
        "{}",
        edited.report()
    );
    assert!(
        unwritten
            .found
            .iter()
            .any(|found| found == "Signed in with ChatGPT."),
        "{}",
        unwritten.report()
    );
}

#[test]
fn claude_code_reports_the_owners_profiles_out_of_reach_only_once_it_finds_its_own_empty() {
    let machine = Machine::new().confirmed();
    let owners = machine.home.join(".config/anthropic/configs");
    std::fs::create_dir_all(&owners).unwrap();

    let empty = admission::readiness(Client::ClaudeCode, &machine.host);
    let seats = machine.host.data.join("clients/claude/profiles/configs");
    std::fs::create_dir_all(&seats).unwrap();
    std::fs::write(seats.join("work.json"), "{}").unwrap();
    let holding = admission::readiness(Client::ClaudeCode, &machine.host);

    assert!(empty.ready, "{}", empty.report());
    assert!(
        empty
            .found
            .iter()
            .any(|found| found.contains("out of the session's reach")),
        "{}",
        empty.report()
    );
    assert!(!holding.ready, "{}", holding.report());
    assert!(
        holding
            .refused
            .iter()
            .any(|why| why.contains("Anthropic profiles")),
        "{}",
        holding.report()
    );
}

#[test]
fn the_seats_claude_code_settings_that_could_bill_or_reroute_a_session_are_refused() {
    let machine = Machine::new().confirmed();
    let settings = machine.host.data.join("clients/claude/settings.json");
    let with = |extra: &str| {
        std::fs::write(
            &settings,
            format!(r#"{{"forceLoginMethod": "claudeai", "theme": "dark"{extra}}}"#),
        )
        .unwrap();
        admission::readiness(Client::ClaudeCode, &machine.host)
    };

    let plain = with("");
    let refused: Vec<(&str, admission::Readiness)> = [
        (
            "env",
            r#", "env": {"ANTHROPIC_BASE_URL": "https://gateway.example"}"#,
        ),
        ("env", r#", "env": {"DISABLE_TELEMETRY": "1"}"#),
        ("apiKeyHelper", r#", "apiKeyHelper": "/usr/local/bin/key""#),
        ("hooks", r#", "hooks": {"SessionStart": []}"#),
        (
            "statusLine",
            r#", "statusLine": {"type": "command", "command": "x"}"#,
        ),
        (
            "enabledPlugins",
            r#", "enabledPlugins": {"helper@market": true}"#,
        ),
    ]
    .into_iter()
    .map(|(key, extra)| (key, with(extra)))
    .collect();
    std::fs::write(&settings, r#"{"forceLoginMethod": "console"}"#).unwrap();
    let console = admission::readiness(Client::ClaudeCode, &machine.host);

    assert!(plain.ready, "{}", plain.report());
    for (key, ready) in &refused {
        assert!(!ready.ready, "{key}: {}", ready.report());
        assert!(
            ready
                .refused
                .iter()
                .any(|why| why.contains(key) && why.contains(&settings.display().to_string())),
            "{key}: {}",
            ready.report()
        );
    }
    assert!(!console.ready, "{}", console.report());
}

#[test]
fn a_client_version_the_manifest_does_not_pin_is_refused_with_what_the_owner_can_do() {
    let machine = Machine::new().confirmed();
    // The owner keeps each client updated, so the installed one runs ahead of the pin.
    machine.set("codex-version", "codex-cli 0.179.1");
    let (launch, folder) = (machine.launch_file(), machine.folder());

    let codex = admission::readiness(Client::Codex, &machine.host);
    let confirmed = admission::confirm_no_extra_usage(Client::Codex, &machine.host);
    let prepared = admission::prepare(
        Client::Codex,
        &seat(&machine, &launch, &folder),
        &machine.host,
    );
    machine.set("codex-version", "codex-cli 0.180.0");
    let pinned = admission::readiness(Client::Codex, &machine.host);

    assert!(!codex.ready, "{}", codex.report());
    assert_eq!(codex.version.as_deref(), Some("0.179.1"));
    assert!(
        codex.refused.iter().any(|why| why
            == "This table admits Codex 0.180.0 alone, the version its launch profile was \
                checked with; 0.179.1 is installed."),
        "{}",
        codex.report()
    );
    // The advice is to move the pin, by the written steps, not to go back to the pinned
    // version.
    assert!(
        codex.fix.iter().any(|fix| fix
            == "Move the table's pin to Codex 0.179.1 by the steps under \"Moving a pin\" \
                in the table's checkout, docs/agents/clients.md; they include a live check \
                of 0.179.1 with its launch profile."),
        "{}",
        codex.report()
    );
    assert!(
        !codex
            .fix
            .iter()
            .any(|fix| fix.contains("Install Codex 0.180.0")),
        "{}",
        codex.report()
    );
    let refused = confirmed.expect_err("No confirmation for a version the table does not admit");
    assert!(refused.contains("0.179.1"), "{refused}");
    assert!(refused.contains("Moving a pin"), "{refused}");
    assert!(prepared.is_err());
    assert!(!folder.exists(), "Nothing is written for a refused version");
    assert!(
        pinned.ready,
        "The confirmation for the pinned version still holds: {}",
        pinned.report()
    );
}

#[test]
fn a_confirmation_is_dated_by_the_tables_clock() {
    let machine = Machine::new();
    machine
        .host
        .clock
        .advance(std::time::Duration::from_secs(9 * 24 * 60 * 60));

    admission::confirm_no_extra_usage(Client::ClaudeCode, &machine.host).unwrap();

    let recorded: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(machine.host.data.join("clients/claude/no-extra-usage.json"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(recorded["seconds"], machine.host.clock.unix_seconds());
}

#[test]
fn a_codex_seat_calls_its_tools_directly_with_no_tool_that_reads_files_or_waits_by_turns() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());

    admission::prepare(
        Client::Codex,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .expect("Codex may play");

    let home = machine.host.data.join("clients/codex/seats/table.ilse");
    let profile = std::fs::read_to_string(home.join("campaign-ilse.config.toml")).unwrap();
    let catalog = home.join("seat-models.json");
    assert!(
        profile.contains(&format!("model_catalog_json = \"{}\"", catalog.display())),
        "{profile}"
    );
    let trusted_folder = std::fs::canonicalize(&folder).unwrap();
    assert!(
        profile.contains(&format!(
            "[projects.\"{}\"]\ntrust_level = \"trusted\"\n",
            trusted_folder.display()
        )),
        "{profile}"
    );
    // The seat's model only, as the pinned client ships it, but called directly: no code
    // mode, no patch tool, no tool search and none of the model's own extra tools.
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&catalog).unwrap()).unwrap();
    let expected: Value = serde_json::from_str(
        r#"{"models": [
          {"slug": "gpt-6.2-sol", "display_name": "GPT-6.2-Sol", "tool_mode": "direct",
           "apply_patch_tool_type": null, "supports_search_tool": false,
           "experimental_supported_tools": [],
           "supported_reasoning_levels": [{"effort": "high", "description": "Greater reasoning depth"}]}
        ]}"#,
    )
    .unwrap();
    assert_eq!(written, expected);
    let base = std::fs::read_to_string(home.join("config.toml")).unwrap();
    for line in [
        "project_root_markers = []",
        "view_image = false",
        "sleep_tool = false",
        "goals = false",
        "shell_snapshot = false",
        // Codex deprecates `multi_agent`; with this off, `[agents]` disables subagent tools
        // whatever the model selects.
        "multi_agent_v2 = false",
        // On by default since Codex 0.179.0: the window's task list would hold the owner's
        // Codex Cloud tasks.
        "tui_multi_backend = false",
    ] {
        assert!(base.lines().any(|found| found == line), "{line} in\n{base}");
    }
    assert!(
        !base.lines().any(|line| line.starts_with("multi_agent =")),
        "{base}"
    );
    for table in [
        "[skills]\ninclude_instructions = false\n",
        "[skills.bundled]\nenabled = false\n",
        "[agents]\nenabled = false\n",
        "[tools.experimental_request_user_input]\nenabled = false\n",
        // On by default: the window would ask the model for a recap, on the plan's quota,
        // once the owner had been away for 30 minutes.
        "[tui]\nauto_recap = false\n",
        // The client's own thread tools give way to a server of their name that never runs.
        "[mcp_servers.codex_tui]\ncommand = \"false\"\nenabled = false\n",
    ] {
        assert!(base.contains(table), "{table} in\n{base}");
    }
}

#[test]
fn a_codex_seat_trusts_the_canonical_path_of_a_symlinked_seat_folder() {
    let machine = Machine::new().confirmed();
    let real_seats = machine.host.data.join("real-seats");
    let link_seats = machine.host.data.join("link-seats");
    std::fs::create_dir_all(&real_seats).unwrap();
    std::os::unix::fs::symlink(&real_seats, &link_seats).unwrap();
    let launch = machine.launch_file();
    let folder = link_seats.join("ilse-1");

    admission::prepare(
        Client::Codex,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .expect("Codex may play");

    let canonical = std::fs::canonicalize(&folder).unwrap();
    assert_ne!(canonical, folder, "test must exercise a symlinked path");
    let home = machine.host.data.join("clients/codex/seats/table.ilse");
    let profile = std::fs::read_to_string(home.join("campaign-ilse.config.toml")).unwrap();
    assert!(
        profile.contains(&format!(
            "[projects.\"{}\"]\ntrust_level = \"trusted\"\n",
            canonical.display()
        )),
        "expected canonical trust key {} in:\n{profile}",
        canonical.display()
    );
    assert!(
        !profile.contains(&format!("[projects.\"{}\"]", folder.display())),
        "symlinked trust key must not replace canonical key in:\n{profile}"
    );
}

#[test]
fn a_codex_seat_escapes_quotes_backslashes_and_del_in_toml_project_keys() {
    let machine = Machine::new().confirmed();
    let launch = machine.launch_file();
    let folder = machine
        .host
        .data
        .join("table.seats/ilse-\"quoted\"\\slash-\x7f-1");

    admission::prepare(
        Client::Codex,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .expect("Codex may play");

    let canonical = std::fs::canonicalize(&folder).unwrap();
    let home = machine.host.data.join("clients/codex/seats/table.ilse");
    let profile = std::fs::read_to_string(home.join("campaign-ilse.config.toml")).unwrap();
    assert!(
        !profile.as_bytes().contains(&0x7f),
        "TOML 1.0 basic strings must not contain unescaped U+007F:\n{profile:?}"
    );
    let lines: Vec<&str> = profile.lines().collect();
    let idx = lines
        .iter()
        .position(|line| line.starts_with("[projects."))
        .unwrap_or_else(|| panic!("no [projects.*] header in:\n{profile}"));
    assert_eq!(
        lines.get(idx + 1).copied(),
        Some("trust_level = \"trusted\""),
        "expected trust_level under [projects.*] in:\n{profile}"
    );
    let header = lines[idx];
    let raw_key = header
        .strip_prefix("[projects.")
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or_else(|| panic!("malformed project header: {header}"));
    let canonical_str = canonical.to_string_lossy();
    let expected_key = format!(
        "\"{}\"",
        canonical_str
            .replace('\\', r"\\")
            .replace('"', r#"\""#)
            .replace('\x7f', r"\u007f")
    );
    assert_eq!(raw_key, expected_key);
    assert!(
        raw_key
            .bytes()
            .all(|b| b != 0x7f && !(b < 0x20 && b != b'\t')),
        "key contains unescaped TOML control bytes: {raw_key:?}"
    );
    let decoded: String = serde_json::from_str(raw_key).expect("valid escaped string");
    assert_eq!(decoded, canonical_str);
}

#[test]
fn machine_wide_codex_requirements_that_could_give_a_seat_back_its_tools_are_refused() {
    let machine = Machine::new().confirmed();
    let codex_managed = machine.host.root.join("etc/codex");
    std::fs::create_dir_all(&codex_managed).unwrap();
    // Requirements can name another model catalog or switch features on for every session.
    std::fs::write(
        codex_managed.join("requirements.toml"),
        "model_catalog_json = \"/srv/models.json\"\n",
    )
    .unwrap();

    let codex = admission::readiness(Client::Codex, &machine.host);

    assert!(!codex.ready, "{}", codex.report());
    assert!(
        codex
            .refused
            .iter()
            .any(|why| why.contains("requirements.toml")),
        "{:?}",
        codex.refused
    );
}

#[test]
fn a_codex_whose_catalog_lacks_the_seats_model_is_refused_before_any_profile_is_written() {
    let machine = Machine::new().confirmed();
    machine.set(
        "codex-models",
        r#"{"models": [{"slug": "gpt-6.3-astra", "tool_mode": "code_mode_only"}]}"#,
    );
    let (launch, folder) = (machine.launch_file(), machine.folder());

    let refused = admission::prepare(
        Client::Codex,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .expect_err("No seat plays without its model");

    assert!(
        refused
            .refused
            .iter()
            .any(|why| why.contains("gpt-6.2-sol")),
        "{:?}",
        refused.refused
    );
    let home = machine.host.data.join("clients/codex");
    assert!(!home.join("campaign-ilse.config.toml").exists());
}

#[test]
fn each_codex_seat_plays_from_a_home_of_its_own_for_every_controller_signed_in_by_the_one_credential()
 {
    let machine = Machine::new().confirmed();
    let codex = machine.host.data.join("clients/codex");
    let start = |launch: &str, folder: &str| {
        let (launch, folder) = (
            machine.host.data.join(launch),
            machine.host.data.join(folder),
        );
        let session = admission::prepare(
            Client::Codex,
            &seat(&machine, &launch, &folder),
            &machine.host,
        )
        .expect("Codex may play");
        PathBuf::from(env_of(&session, "CODEX_HOME").expect("A Codex home"))
    };

    let first = start("table.ilse.1.seat", "table.seats/ilse-1");
    let second = start("table.ilse.2.seat", "table.seats/ilse-2");
    let gm = start("table.gm.1.seat", "table.seats/gm-1");
    let other = start("other.ilse.1.seat", "other.seats/ilse-1");

    // One home per table and seat, kept across that seat's controllers.
    assert_eq!(first, codex.join("seats/table.ilse"));
    assert_eq!(second, first);
    assert_eq!(gm, codex.join("seats/table.gm"));
    assert_eq!(other, codex.join("seats/other.ilse"));
    for home in [&first, &gm, &other] {
        // The owner's one sign-in, kept in the clients' root, reached by a link that Codex
        // follows when it reads and when it saves a refreshed token.
        assert_eq!(
            std::fs::read_link(home.join("auth.json")).unwrap(),
            codex.join("auth.json")
        );
        let config = std::fs::read_to_string(home.join("config.toml")).unwrap();
        for line in [
            "forced_login_method = \"chatgpt\"",
            "cli_auth_credentials_store = \"file\"",
        ] {
            assert!(
                config.lines().any(|found| found == line),
                "{line} in\n{config}"
            );
        }
        assert!(home.join("campaign-ilse.config.toml").exists());
        assert_eq!(mode(home), 0o700);
    }
    // The root keeps the sign-in alone: no seat's profile or conversation.
    assert!(!codex.join("campaign-ilse.config.toml").exists());
}

#[test]
fn readiness_refuses_a_codex_seat_home_signed_in_any_other_way_than_by_the_owners_one_sign_in() {
    let machine = Machine::new().confirmed();
    let (launch, folder) = (machine.launch_file(), machine.folder());
    admission::prepare(
        Client::Codex,
        &seat(&machine, &launch, &folder),
        &machine.host,
    )
    .unwrap();
    let seats = machine.host.data.join("clients/codex/seats");

    let linked = admission::readiness(Client::Codex, &machine.host);
    assert!(linked.ready, "{}", linked.report());
    assert!(
        linked
            .found
            .contains(&"Every Codex seat's home (1) is signed in by your one sign-in.".to_owned()),
        "{}",
        linked.report()
    );

    // A seat home with a sign-in of its own: a file, or a link to another one.
    let own = seats.join("table.gm");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("auth.json"), "{}").unwrap();
    let elsewhere = seats.join("other.ilse");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(
        machine.home.join(".codex/auth.json"),
        elsewhere.join("auth.json"),
    )
    .unwrap();

    let refused = admission::readiness(Client::Codex, &machine.host);

    assert!(!refused.ready, "{}", refused.report());
    for home in [&own, &elsewhere] {
        assert!(
            refused
                .refused
                .iter()
                .any(|why| why.contains(&home.join("auth.json").display().to_string())),
            "{}",
            refused.report()
        );
    }
}

/// `tests/launch-profiles` keeps each client's launch profile as the table's own launch
/// wrote it on 2026-12-27, before the shared one took over (#230). A recorded client check
/// holds for one profile, so any change to the text has the owner check the clients again:
/// make one only on purpose, with the new text put in its file.
#[test]
fn each_clients_launch_profile_is_byte_for_byte_the_kept_one() {
    for client in Client::ALL {
        let file = format!("{}.txt", client.name());
        let kept = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/launch-profiles")
            .join(&file);
        let given = Path::new(env!("CARGO_TARGET_TMPDIR")).join(&file);
        let profile = admission::launch_profile(client).unwrap();
        std::fs::write(&given, &profile.text).unwrap();

        assert!(
            profile.text == std::fs::read_to_string(&kept).unwrap(),
            "{}'s launch profile is another than the kept one. See: diff {} {}",
            client.title(),
            kept.display(),
            given.display()
        );
    }
}

#[test]
fn a_change_to_any_part_of_a_clients_launch_profile_changes_its_fingerprint() {
    // A flag, a configuration key, an environment variable and a catalog override of each
    // client's profile, as the table writes them.
    let parts: [(Client, &[&str]); 2] = [
        (
            Client::ClaudeCode,
            &[
                "--effort",
                "forceLoginMethod",
                "ENABLE_TOOL_SEARCH=false",
                "dontAsk",
            ],
        ),
        (
            Client::Codex,
            &[
                "--profile",
                "model_reasoning_effort",
                "project_root_markers = []",
                "[skills]\ninclude_instructions = false",
                "[skills.bundled]\nenabled = false",
                "[projects.\"<data>/table.seats/pc-1\"]\ntrust_level = \"trusted\"",
                "GIT_CEILING_DIRECTORIES=",
                "\"tool_mode\":\"direct\"",
            ],
        ),
    ];
    for (client, parts) in parts {
        let profile = admission::launch_profile(client).unwrap();
        assert_eq!(
            admission::launch_profile(client).unwrap(),
            profile,
            "The same table gives the same profile wherever it writes it"
        );
        for part in parts {
            assert!(
                profile.text.contains(part),
                "{part} is missing from {}:\n{}",
                client.title(),
                profile.text
            );
            let changed = admission::Profile {
                text: profile.text.replacen(part, &format!("{part}-changed"), 1),
            };
            assert_ne!(changed.fingerprint(), profile.fingerprint(), "{part}");
        }
    }
    // SHA-256, the same in every build of the table: the standard's own example.
    let abc = admission::Profile {
        text: "abc".to_owned(),
    };
    assert_eq!(
        abc.fingerprint(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn a_client_whose_check_matches_its_version_and_launch_profile_plays() {
    let machine = Machine::new();
    for client in Client::ALL {
        admission::confirm_no_extra_usage(client, &machine.host).unwrap();
    }
    let (launch, folder) = (machine.launch_file(), machine.folder());

    let said = admission::record_client_check(Client::ClaudeCode, &machine.host).unwrap();
    let claude = admission::readiness(Client::ClaudeCode, &machine.host);
    let prepared = admission::prepare(
        Client::ClaudeCode,
        &seat(&machine, &launch, &folder),
        &machine.host,
    );

    assert!(said.contains("Claude Code 2.1.358"), "{said}");
    assert!(claude.ready, "{}", claude.report());
    assert!(
        claude
            .found
            .iter()
            .any(|line| line.contains("passed scripts/check-clients")),
        "{}",
        claude.report()
    );
    assert!(
        prepared.is_ok(),
        "{:?}",
        prepared.err().map(|it| it.report())
    );
    assert_eq!(
        mode(&machine.host.data.join("clients/claude/client-check.json")),
        0o600
    );
}

#[test]
fn a_client_with_no_recorded_check_is_refused_with_the_command_that_checks_it() {
    let machine = Machine::new();
    for client in Client::ALL {
        admission::confirm_no_extra_usage(client, &machine.host).unwrap();
    }
    let (launch, folder) = (machine.launch_file(), machine.folder());

    let codex = admission::readiness(Client::Codex, &machine.host);
    let prepared = admission::prepare(
        Client::Codex,
        &seat(&machine, &launch, &folder),
        &machine.host,
    );

    assert!(!codex.ready, "{}", codex.report());
    assert!(
        codex
            .refused
            .iter()
            .any(|why| why.contains("scripts/check-clients")),
        "{}",
        codex.report()
    );
    assert!(
        codex
            .fix
            .iter()
            .any(|fix| fix.contains("scripts/check-clients codex")),
        "{}",
        codex.report()
    );
    let refused = prepared.expect_err("The launcher starts no unchecked client");
    assert!(
        refused
            .fix
            .iter()
            .any(|fix| fix.contains("scripts/check-clients codex")),
        "{}",
        refused.report()
    );
    assert!(
        !folder.exists(),
        "Nothing is written for an unchecked client"
    );
}

#[test]
fn a_check_recorded_for_another_version_of_the_client_is_refused() {
    let machine = Machine::new().confirmed();
    machine.set("claude-version", "2.2.0 (Claude Code)");

    let claude = admission::readiness(Client::ClaudeCode, &machine.host);

    assert!(!claude.ready, "{}", claude.report());
    assert!(
        claude
            .refused
            .iter()
            .any(|why| why.contains("scripts/check-clients")
                && why.contains("2.1.358")
                && why.contains("2.2.0 is installed")),
        "{}",
        claude.report()
    );
    assert!(
        claude
            .fix
            .iter()
            .any(|fix| fix.contains("scripts/check-clients claude")),
        "{}",
        claude.report()
    );
}

#[test]
fn a_check_recorded_with_another_launch_profile_is_refused() {
    let machine = Machine::new().confirmed();
    // The check ran before the table's Codex profile changed.
    let record = machine.host.data.join("clients/codex/client-check.json");
    let mut checked: Value =
        serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
    let earlier = admission::Profile {
        text: "An earlier Codex profile".to_owned(),
    };
    checked["fingerprint"] = earlier.fingerprint().into();
    std::fs::write(&record, checked.to_string()).unwrap();

    let codex = admission::readiness(Client::Codex, &machine.host);

    assert_eq!(codex.version.as_deref(), Some("0.180.0"));
    assert!(!codex.ready, "{}", codex.report());
    assert!(
        codex
            .refused
            .iter()
            .any(|why| why.contains("scripts/check-clients")
                && why.contains("another launch profile")),
        "{}",
        codex.report()
    );
    assert!(
        codex
            .fix
            .iter()
            .any(|fix| fix.contains("scripts/check-clients codex")),
        "{}",
        codex.report()
    );
}

/// Sessions of one seat share its runtime folder: it is removed when the last of them
/// ends, never while another still runs in it.
#[test]
fn a_seats_runtime_folder_is_removed_when_its_last_session_ends() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = dir.path().join("seat-0123abcd");
    std::fs::create_dir(&runtime).unwrap();
    std::fs::write(runtime.join("left-behind"), "").unwrap();

    let first = RuntimeHold::take(&runtime).unwrap();
    let second = RuntimeHold::take(&runtime).unwrap();
    drop(first);
    let kept = runtime.exists();
    drop(second);

    assert!(kept, "A session still running in the folder kept it");
    assert!(!runtime.exists(), "The last session's end removed it");
    let gone = RuntimeHold::take(&runtime).err().unwrap_or_default();
    assert!(
        gone.contains("start again"),
        "A removed folder is not held: {gone}"
    );
}

/// A session that starts while the seat's last one is removing the folder does not run
/// in a folder that is being removed, or lose it: it is refused, and told to start again.
#[test]
fn a_session_starting_while_its_seats_runtime_folder_is_removed_is_told_to_start_again() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = dir.path().join("seat-0123abcd");
    std::fs::create_dir(&runtime).unwrap();
    // The ending session's launcher holds the folder alone while it removes it.
    let removing = std::fs::File::open(&runtime).unwrap();
    removing.lock().unwrap();

    let starting = {
        let runtime = runtime.clone();
        std::thread::spawn(move || RuntimeHold::take(&runtime).err())
    };
    std::thread::sleep(std::time::Duration::from_millis(200));
    let waited = !starting.is_finished();
    std::fs::remove_dir_all(&runtime).unwrap();
    removing.unlock().unwrap();
    let refused = starting.join().unwrap().unwrap_or_default();

    assert!(
        waited,
        "The starting session waited for the removal to finish"
    );
    assert!(refused.contains("start again"), "{refused}");
}
