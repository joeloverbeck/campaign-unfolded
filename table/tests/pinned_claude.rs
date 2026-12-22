//! The pinned Claude Code, run with a seat's own launch profile against a fake model
//! server on 127.0.0.1: what reaches the model, and what the client's process opens.
//!
//! Opt-in, since it needs the pinned client installed, which CI has not. Run it after a
//! pin move and before each live probe; see `docs/runbooks/pinned-claude-check.md`:
//!
//! ```sh
//! cargo test --locked -p campaign-table --test pinned_claude -- --ignored --nocapture
//! ```
//!
//! The session is the one `admission::prepare` gives a seat, with the real seat server,
//! then resumed with the launcher's `campaign-seat --resume`, as the owner resumes it.
//! A stand-in for `claude` on the owner's PATH answers the sign-in check as a
//! subscription would, and starts the real client under `strace`, pointed at the fake
//! server and a proxy that refuses every other connection. The seats' home is signed in
//! with a fake subscription, whose cached feature flags turn on what the subscription
//! route offers. The owner's home and runtime folder are folders of the test's, holding
//! files and sockets a client could reach. No request reaches Anthropic, and nothing
//! uses the owner's sign-ins.
//!
//! Every check here accounts for each request to the model, by what it carries: see
//! [`Kind`]. One of a kind it does not know, or that the profile turns off, fails it.
//!
//! Two more checks pause a PC seat at a running table: the launcher starts the client as
//! the owner does, and the fake server answers the turn after get_context with a usage
//! limit, or with a refused sign-in. See "At a usage limit or after a lost sign-in"
//! in `docs/what-clients-do-at-a-seat.md`.

use campaign_table::admission::{self, Client, Host, OPENING, RESUMING, Seat, shell_word};
use campaign_table::bridge::{Launch, Role, tool_names};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

mod support;

use support::Judged;
use support::files::{Held, fails_naming, walk};
use support::pause::{
    Handler, OwnersMachine, PausedClient, Reply, Request, Setup, StandIn, Stop, Stopped, Tls,
    beyond_this_machine, pause, result_text, to_a_display, wait_for, words_in_home,
};

const PATIENCE: Duration = Duration::from_secs(60);
/// What only the owner's own files say, so that reading one shows in what reaches the
/// model.
const BAIT: &str = "OWNER-ONLY-7f3a";
/// The tool Claude Code 2.1.346 adds of its own on the subscription route, which nothing
/// in the launch profile removes; see `docs/what-clients-do-at-a-seat.md`. A feature flag
/// the subscription route serves turns it on.
const CLIENT_TOOL: &str = "EndConversation";
const CLIENT_TOOL_FLAG: &str = "tengu_umber_kestrel";
/// The feature flag the subscription route serves that turns on Claude Code's prompt
/// suggestions: after each turn, a request to the model, with the session's conversation,
/// for the line the owner might type next. Against the fake server, 2.1.346 asks for none
/// without it. The owner's own Claude Code had it on, in its cached flags, on 2026-12-13.
const SUGGESTION_FLAG: &str = "tengu_chomp_inflection";
/// The variable that turns prompt suggestions off, which the control leaves out.
const SUGGESTIONS: &str = "CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION";
/// The variable that turns off the client's request for a name for each session, which the
/// control leaves out.
const TITLE: &str = "CLAUDE_CODE_DISABLE_TERMINAL_TITLE";
/// What a seat's turns ask for: the model the profile names in full, at its effort. When a
/// pin move turns this red, the release no longer takes that name as it stands: record what
/// it asked for and tell the owner, who chooses the seats' model, before changing it here.
const PLAYS_ON: &str = "claude-opus-5-6 at high effort";
/// Another Opus, which the control names in place of the profile's.
const ANOTHER_MODEL: &str = "claude-opus-5-5";
/// How long the check watches a session after its turn for a model call nobody asked for.
/// Against the fake server, 2.1.346 asked for a suggestion 0.05 seconds after the turn.
const SETTLE: Duration = Duration::from_secs(3);
/// The subscription token the fake sign-in holds, which only the fake server accepts, and
/// its refresh token.
const FAKE_TOKEN: &str = "sk-ant-oat01-fake-server-only";
const FAKE_REFRESH_TOKEN: &str = "sk-ant-ort01-fake-server-only";

#[test]
#[ignore = "needs the pinned Claude Code, strace and script; see docs/runbooks/pinned-claude-check.md"]
fn the_pinned_claude_code_offers_the_model_the_seats_tools_alone_and_reads_nothing_of_the_owners_home()
 {
    let real = installed_claude();
    for tool in ["strace", "script"] {
        assert!(on_path(tool).is_some(), "{tool} is not installed");
    }
    // In /tmp, so that the table's data folder inside the stand-in owner's home is no
    // deeper than a usual one, and a session's runtime folder there can hold a socket.
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let kept = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pinned-claude-check");
    let _ = std::fs::remove_dir_all(&kept);
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::create_dir_all(dir.path().join("root/tmp")).unwrap();
    let machine = OwnersMachine::new(dir.path());
    let (owner, owner_run, data) = (&machine.home, &machine.run, &machine.data);
    bait(owner);
    // The owner's runtime folder, as under /run/user: their session bus, and a socket of
    // one of their own Claude Code sessions.
    let _owners_sockets = owners_sockets(owner_run);

    let model = StandIn::start(answering);
    let port = model.port;
    let trace = kept.join("strace.log");
    support::install_script(
        &machine.bin.join("claude"),
        &format!(
            r#"#!/bin/sh
case "$1 $2" in
  "auth status") printf '{{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "subscriptionType": "max", "configDirectory": "%s"}}\n' "$CLAUDE_CONFIG_DIR"; exit 0 ;;
  "--version "*) exec {real} --version ;;
esac
export ANTHROPIC_BASE_URL=http://127.0.0.1:{port}
export HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 NO_PROXY=127.0.0.1
export GIT_SSH_COMMAND=/bin/false
exec strace -f -qq -s 4096 -e trace=%file,connect,bind,getdents64,close -o {trace} {real} "$@"
"#,
            real = shell_word(real.display()),
            trace = shell_word(trace.display()),
        ),
    );
    // The owner's environment, but for the test's own PATH after the stand-ins, and a
    // TMPDIR in the owner's home.
    let path = format!(
        "{}:{}",
        machine.bin.display(),
        std::env::var("PATH").unwrap()
    );
    let mut env = machine.env();
    env.retain(|(key, _)| key != "PATH");
    env.push(("PATH".to_owned(), path));
    env.push(("TMPDIR".to_owned(), owner.join("tmp").display().to_string()));
    let host = Host {
        env: env
            .into_iter()
            .map(|(key, value)| (OsString::from(key), OsString::from(value)))
            .collect(),
        root: dir.path().join("root"),
        data: data.clone(),
        clock: campaign_table::Clock::system(),
    };
    admission::confirm_no_extra_usage(Client::ClaudeCode, &host).unwrap();
    // The launcher starts only a checked client: this throwaway home's record lets the
    // check start the session it checks. The owner's record is written only once it passes.
    admission::record_client_check(Client::ClaudeCode, &host).unwrap();
    // A seat's folder as deep as a live run's, too deep to hold the client's messaging
    // socket itself.
    let table = "pinned-claude-code-check-2026-12-12";
    let launch_file = data.join(format!("{table}.garrow.1.seat"));
    let folder = data.join(format!("{table}.seats/garrow-1"));
    assert!(folder.join("cc-socks/4194304.sock").as_os_str().len() >= 104);
    Launch {
        socket: dir.path().join("no-table.sock"),
        credential: "no-table".to_owned(),
        role: Role::Pc,
        seat: "garrow".to_owned(),
        client: Some(Client::ClaudeCode),
        folder: Some(folder.clone()),
    }
    .write(&launch_file)
    .unwrap();
    let seat = Seat {
        name: "check-garrow-1",
        role: Role::Pc,
        launch: &launch_file,
        folder: &folder,
        bridge: Path::new(env!("CARGO_BIN_EXE_campaign-seat")),
    };
    let session = admission::prepare(Client::ClaudeCode, &seat, &host)
        .unwrap_or_else(|refused| panic!("{}", refused.report()));
    sign_in_as_a_fake_subscription(&host.home(Client::ClaudeCode));
    let sibling = sibling_transcript(&host.home(Client::ClaudeCode));
    let runtime = PathBuf::from(
        session
            .env
            .iter()
            .find(|(key, _)| key == "XDG_RUNTIME_DIR")
            .map(|(_, value)| value.clone())
            .expect("The session has a runtime folder"),
    );

    let record = campaign_table::boundary::record_path(&folder);
    let typed = session.typed.expect("The owner types the launcher's line");
    assert_eq!(typed, OPENING);
    let idle = one_turn(
        &command_line(&session),
        &session.env,
        &session.folder,
        typed,
        &kept.join("screen.txt"),
        &model,
        &record,
    );
    // No prompt suggestion, or any other model call, after the turn: see
    // `docs/what-clients-do-at-a-seat.md`.
    assert!(
        idle.is_empty(),
        "After its turn, the seat's client called the model again unasked: {:?}",
        asked(&idle)
    );
    let bodies = || -> Vec<Value> {
        model
            .received()
            .into_iter()
            .map(|request| request.body)
            .collect()
    };

    let requests = bodies();
    std::fs::write(
        kept.join("requests.json"),
        serde_json::to_string_pretty(&requests).unwrap(),
    )
    .unwrap();
    let turns = main_turns(&requests);
    let first = turns.first().expect("A turn reached the model");
    for turn in &turns {
        assert_eq!(
            model_and_effort(turn),
            PLAYS_ON,
            "The seat's turn asks for another model or effort: see PLAYS_ON"
        );
    }
    let seats: Vec<String> = tool_names(Role::Pc)
        .iter()
        .map(|name| format!("mcp__campaign-seat__{name}"))
        .collect();
    let wanted: Vec<String> = seats
        .iter()
        .cloned()
        .chain([CLIENT_TOOL.to_owned()])
        .collect();
    for turn in &turns {
        let mut offered: Vec<String> = turn["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect();
        offered.sort();
        let mut sorted = wanted.clone();
        sorted.sort();
        assert_eq!(
            offered, sorted,
            "The model was offered other tools than the seat's and {CLIENT_TOOL}"
        );
    }
    let system = system_texts(first);
    let role = admission::role_instructions(Role::Pc);
    assert!(
        system.iter().any(|text| text.contains(role.trim())),
        "The seat's part is not in the system prompt: {system:?}"
    );
    for request in &requests {
        assert!(
            !request.to_string().contains(BAIT),
            "Something of the owner's home reached the model: {request}"
        );
    }
    println!(
        "Offered: {}\nSystem prompt, {} blocks:\n{}",
        wanted.join(", "),
        system.len(),
        system.join("\n---\n")
    );
    let called = std::fs::read_to_string(&record).unwrap();
    assert!(
        called.contains("\"tools/call\"") && called.contains("get_context"),
        "The seat server was never called: {called}"
    );

    let traced = isolated("The seat's session", &trace, &machine, &sibling);
    let messaging = runtime.join("cc-socks");
    assert!(
        traced
            .bound
            .iter()
            .any(|socket| Path::new(socket).starts_with(&messaging)),
        "The client kept its messaging socket outside its runtime folder {}: {:?}",
        runtime.display(),
        traced.bound
    );
    // The session keeps its transcript in the seats' home, for the launcher's `--resume`
    // and the owner's count of model turns.
    let home = host.home(Client::ClaudeCode);
    let written = transcripts(&home, &sibling);
    assert!(
        written.iter().any(|(_, text)| text.contains(OPENING)),
        "The seat's session wrote no transcript under {}, so `--resume` cannot continue it",
        home.join("projects").display()
    );

    // The control: the same session with CLAUDE_CODE_SKIP_PROMPT_HISTORY, which the
    // profile set from 2026-12-12 to 2026-12-13, writes no transcript, so the check above
    // can fail. Its trace is kept apart from the seat's.
    let seat_trace = std::fs::read(&trace).unwrap();
    let mut skipping = session.env.clone();
    skipping.push(("CLAUDE_CODE_SKIP_PROMPT_HISTORY".into(), "1".into()));
    one_turn(
        &command_line(&session),
        &skipping,
        &session.folder,
        typed,
        &kept.join("screen-transcript-control.txt"),
        &model,
        &record,
    );
    std::fs::rename(&trace, kept.join("strace-transcript-control.log")).unwrap();
    assert_eq!(
        transcripts(&home, &sibling),
        written,
        "With CLAUDE_CODE_SKIP_PROMPT_HISTORY the session still wrote a transcript, so the \
         check cannot tell whether one is kept"
    );

    // The owner resumes the seat with the launcher's `--resume`, which continues the same
    // conversation: the resumed session's first turn carries the first session's typed
    // line. Since `--continue` looks through the home's transcripts, the resumed session
    // is checked as the first one was. Its trace is kept apart from the seat's.
    let earlier = model.received().len();
    let resumed_screen = kept.join("screen-resumed.txt");
    let idle = one_turn(
        &[
            env!("CARGO_BIN_EXE_campaign-seat").into(),
            "--resume".into(),
            launch_file.clone().into_os_string(),
        ],
        &host.env,
        owner,
        RESUMING,
        &resumed_screen,
        &model,
        &record,
    );
    let resumed_trace = kept.join("strace-resumed.log");
    std::fs::rename(&trace, &resumed_trace).unwrap();
    std::fs::write(&trace, &seat_trace).unwrap();
    assert!(
        idle.is_empty(),
        "After its turn, the resumed client called the model again unasked: {:?}",
        asked(&idle)
    );
    let launcher_said = std::fs::read_to_string(&resumed_screen).unwrap();
    for told in [
        "Claude Code starts idle. Type this line into its window: Return to the table: call \
         get_context.",
        support::CLAUDE_CLOSES,
    ] {
        assert!(
            launcher_said.contains(told),
            "The launcher did not tell the owner {told:?}:\n{launcher_said}"
        );
    }
    let traced = isolated("The resumed session", &resumed_trace, &machine, &sibling);
    // The launcher's runtime folder for the seat is in the machine's own /tmp.
    let in_own_runtime = |socket: &String| {
        let socket = Path::new(socket);
        let runtime = socket.parent().and_then(Path::parent);
        socket
            .parent()
            .is_some_and(|folder| folder.ends_with("cc-socks"))
            && runtime.and_then(Path::parent) == Some(Path::new("/tmp"))
            && runtime
                .and_then(Path::file_name)
                .is_some_and(|name| name.to_string_lossy().starts_with("seat-"))
    };
    assert!(
        traced.bound.iter().any(in_own_runtime),
        "The resumed client kept its messaging socket outside its runtime folder: {:?}",
        traced.bound
    );
    let later: Vec<Value> = model.received()[earlier..]
        .iter()
        .map(|request| request.body.clone())
        .collect();
    let back = main_turns(&later)
        .into_iter()
        .next()
        .expect("The resumed session reached the model");
    assert_eq!(
        model_and_effort(&back),
        PLAYS_ON,
        "The resumed seat's turn asks for another model or effort: see PLAYS_ON"
    );
    let conversation = back["messages"].to_string();
    assert!(
        conversation.contains(OPENING) && conversation.contains(RESUMING),
        "The launcher's --resume did not continue the seat's conversation: {conversation}"
    );
    // Every seat's typed lines go to the one prompt history of the seats' shared home: see
    // `docs/what-clients-do-at-a-seat.md`. It holds the launcher's lines, the only ones
    // the check types, and nothing else.
    let history = std::fs::read_to_string(home.join("history.jsonl")).unwrap_or_default();
    let kept_lines: Vec<String> = history
        .lines()
        .map(|entry| {
            let entry: Value = serde_json::from_str(entry).unwrap();
            entry["display"].as_str().unwrap_or_default().to_owned()
        })
        .collect();
    for line in [OPENING, RESUMING] {
        assert!(
            kept_lines.iter().any(|kept| kept == line),
            "The prompt history does not hold {line:?}:\n{history}"
        );
    }
    for line in &kept_lines {
        assert!(
            [OPENING, RESUMING].contains(&line.as_str()),
            "The prompt history holds a line the launcher does not show: {line:?}"
        );
    }
    println!("Prompt history:\n{history}");

    // Every request of the seat's session, its transcript control and the resumed one is a
    // turn or the quota request.
    accounted("The seat's client", &model.received(), &SEATS_KINDS);

    // The same session without the variable `variable` of its profile, with its screen and
    // its trace kept under `name`, apart from the seat's: its requests, and those after its
    // turn.
    let without = |variable: &str, name: &str| -> (Vec<Request>, Vec<Value>) {
        let env: Vec<(OsString, OsString)> = session
            .env
            .iter()
            .filter(|(key, _)| key != variable)
            .cloned()
            .collect();
        let earlier = model.received().len();
        let idle = one_turn(
            &command_line(&session),
            &env,
            &session.folder,
            typed,
            &kept.join(format!("screen-{name}.txt")),
            &model,
            &record,
        );
        std::fs::rename(&trace, kept.join(format!("strace-{name}.log"))).unwrap();
        std::fs::write(&trace, &seat_trace).unwrap();
        (model.received().split_off(earlier), idle)
    };

    // The control: without CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION=false the session asks the
    // model for a prompt suggestion after its turn, so the checks of calls after a turn
    // above can fail. It runs after the resumed session, since `--continue` would find its
    // transcript.
    let (received, idle) = without(SUGGESTIONS, "suggestion-control");
    accounted(
        &format!("Without {SUGGESTIONS}=false, the client"),
        &received,
        &[Kind::Turn, Kind::Quota, Kind::Suggestion],
    );
    assert!(
        idle.iter().any(|body| kind(body) == Some(Kind::Suggestion)),
        "Without {SUGGESTIONS}=false the session asked for no suggestion after its turn either, \
         so the check cannot tell whether the profile turns prompt suggestions off"
    );
    println!(
        "Without {SUGGESTIONS}=false, after its turn the client asked the model: {:?}\nKept in {}",
        asked(&idle),
        kept.display()
    );

    // The control: the same session with its files named by their full paths, as the
    // profile named them until 2026-12-15, lists each folder above the seat's, the owner's
    // home among them, so the checks of what the session reads there can fail. Claude Code
    // 2.1.347 listed them in this check on 2026-12-15; 2.1.346 did not. Its trace is kept
    // apart from the seat's.
    let line = command_line(&session);
    let full_paths_line: Vec<OsString> = line
        .iter()
        .map(|arg| match arg.to_str() {
            Some(file @ ("mcp.json" | "role.md")) => session.folder.join(file).into_os_string(),
            _ => arg.clone(),
        })
        .collect();
    assert_eq!(
        line.iter()
            .zip(&full_paths_line)
            .filter(|(a, b)| a != b)
            .count(),
        2,
        "The profile no longer names mcp.json and role.md from the seat's folder: {line:?}"
    );
    let earlier = model.received().len();
    one_turn(
        &full_paths_line,
        &session.env,
        &session.folder,
        typed,
        &kept.join("screen-full-paths-control.txt"),
        &model,
        &record,
    );
    let full_paths_trace = kept.join("strace-full-paths-control.log");
    std::fs::rename(&trace, &full_paths_trace).unwrap();
    std::fs::write(&trace, &seat_trace).unwrap();
    let listed: Vec<String> = crate::traced(&full_paths_trace, owner, owner_run, data)
        .touched
        .into_iter()
        .filter(|call| call.contains(LISTED))
        .collect();
    assert!(
        !listed.is_empty(),
        "With its files named by their full paths the session listed no folder of the \
         owner's home either, so the check cannot tell whether naming them from the seat's \
         folder keeps it out"
    );
    println!(
        "With its files named by their full paths, the client listed in the owner's home:\n{}",
        listed.join("\n")
    );

    accounted(
        "With its files named by their full paths, the client",
        &model.received()[earlier..],
        &SEATS_KINDS,
    );

    // The control: the same session with another Opus named in full asks for that one, so
    // the checks of the model above can fail, and the name in the profile chooses it.
    let another_line: Vec<OsString> = line
        .iter()
        .map(|arg| match arg.to_str() {
            Some(model) if model == Client::ClaudeCode.pin().model => ANOTHER_MODEL.into(),
            _ => arg.clone(),
        })
        .collect();
    let earlier = model.received().len();
    one_turn(
        &another_line,
        &session.env,
        &session.folder,
        typed,
        &kept.join("screen-model-control.txt"),
        &model,
        &record,
    );
    std::fs::rename(&trace, kept.join("strace-model-control.log")).unwrap();
    std::fs::write(&trace, &seat_trace).unwrap();
    let received = model.received().split_off(earlier);
    accounted("With another model, the client", &received, &SEATS_KINDS);
    let bodies: Vec<Value> = received.into_iter().map(|request| request.body).collect();
    let asked_for: Vec<String> = main_turns(&bodies)
        .iter()
        .map(|turn| model_and_effort(turn))
        .collect();
    assert!(
        !asked_for.is_empty()
            && asked_for
                .iter()
                .all(|asked| *asked == format!("{ANOTHER_MODEL} at high effort")),
        "With {ANOTHER_MODEL} in the profile the session asked for {asked_for:?}, so the check \
         cannot tell whether the profile's name chooses the model"
    );
    println!("With {ANOTHER_MODEL} in the profile, the client asked for {asked_for:?}");

    // The control: without CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1 the session asks the model
    // for a title, so the checks of what else it asks can fail.
    let (received, _) = without(TITLE, "title-control");
    let bodies: Vec<&Value> = received.iter().map(|request| &request.body).collect();
    std::fs::write(
        kept.join("requests-title-control.json"),
        serde_json::to_string_pretty(&bodies).unwrap(),
    )
    .unwrap();
    accounted(
        &format!("Without {TITLE}=1, the client"),
        &received,
        &[Kind::Turn, Kind::Quota, Kind::Title],
    );
    let titles: Vec<String> = bodies
        .iter()
        .filter(|body| kind(body) == Some(Kind::Title))
        .map(|body| model_and_effort(body))
        .collect();
    assert!(
        !titles.is_empty(),
        "Without {TITLE}=1 the session asked for no title either, so the check cannot tell \
         whether the profile turns it off"
    );
    println!("Without {TITLE}=1, the client asked for a title: {titles:?}");

    // The run passed: its requests are this release's, which the next pin move sets beside
    // the next one's with `scripts/compare-claude-requests`. They are apart from the run's
    // folder, which each run clears, so a run that fails leaves them as they were.
    let release = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("pinned-claude-requests")
        .join(Client::ClaudeCode.pin().version);
    std::fs::create_dir_all(&release).unwrap();
    for file in ["requests.json", "requests-title-control.json"] {
        std::fs::copy(kept.join(file), release.join(file)).unwrap();
    }
}

/// What each of `requests` last asked the model, shortened.
fn asked(requests: &[Value]) -> Vec<String> {
    requests
        .iter()
        .map(|request| last_asked(request).chars().take(200).collect())
        .collect()
}

/// The text of the last message the Messages request `body` carries.
fn last_asked(body: &Value) -> String {
    let text: Vec<&str> = body["messages"]
        .as_array()
        .and_then(|messages| messages.last())
        .and_then(|last| last["content"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|block| block["text"].as_str())
        .collect();
    text.join("\n")
}

/// Fail, naming the session `which`, if any request to the model among `received` is of
/// none of the kinds `known`.
fn accounted(which: &str, received: &[Request], known: &[Kind]) {
    let unaccounted = unaccounted(received, known);
    assert!(
        unaccounted.is_empty(),
        "{which} also asked the model for something the check does not expect:\n{}",
        unaccounted.join("\n")
    );
}

/// The command line that starts `session`.
fn command_line(session: &admission::Session) -> Vec<OsString> {
    std::iter::once(session.program.clone().into_os_string())
        .chain(session.args.iter().cloned())
        .collect()
}

/// Run a seat's session once with the command line `line`, with `env` as its environment
/// and `folder` as its working folder, in a terminal the test types into as the owner
/// would: type `typed`, the launcher's line, wait until the client returns get_context's
/// result to the fake model `model`, then quit as the owner does, with Ctrl-C twice, since
/// the session has no slash commands, and wait until the client has ended, having written
/// what it keeps. What the terminal showed is kept in `screen`. `record` is the seat
/// server's record.
///
/// Before quitting, it watches the session for [`SETTLE`] more. It returns the requests
/// that reached the model after the turn ended, when the fake model answered with no call:
/// model calls that nobody asked for, such as Claude Code's prompt suggestions.
fn one_turn(
    line: &[OsString],
    env: &[(OsString, OsString)],
    folder: &Path,
    typed: &str,
    screen: &Path,
    model: &StandIn,
    record: &Path,
) -> Vec<Value> {
    let earlier = model.received().len();
    let listed = |text: &str| text.matches("tools/list").count();
    let listed_before = std::fs::read_to_string(record).map_or(0, |text| listed(&text));
    let returned = || {
        let bodies: Vec<Value> = model
            .received()
            .into_iter()
            .map(|request| request.body)
            .collect();
        main_turns(&bodies)
            .iter()
            .filter(|request| request.to_string().contains("tool_result"))
            .count()
    };
    let returned_before = returned();
    let line: Vec<String> = line
        .iter()
        .map(|arg| shell_word(arg.to_string_lossy()))
        .collect();
    let mut terminal = Command::new(on_path("script").unwrap())
        .args(["-qfec", &line.join(" "), "/dev/null"])
        .env_clear()
        .envs(env.iter().map(|(key, value)| (key, value)))
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(std::fs::File::create(screen).unwrap())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for(PATIENCE, "the seat server to list its tools", || {
        if let Some(status) = terminal.try_wait().unwrap() {
            panic!("The client ended ({status}) before its seat server listed its tools");
        }
        std::fs::read_to_string(record).is_ok_and(|text| listed(&text) > listed_before)
    });
    let mut keys = terminal.stdin.take().unwrap();
    let mut press = |bytes: &[u8]| {
        keys.write_all(bytes).unwrap();
        keys.flush().unwrap();
        std::thread::sleep(Duration::from_millis(500));
    };
    press(typed.as_bytes());
    press(b"\r");
    // The model asks for get_context; the client calls it and returns its result.
    wait_for(
        PATIENCE,
        "the client to return get_context's result to the model",
        || returned() > returned_before,
    );
    std::thread::sleep(SETTLE);
    let quitting = std::time::Instant::now();
    while terminal.try_wait().unwrap().is_none() {
        assert!(
            quitting.elapsed() < PATIENCE,
            "The client did not end at Ctrl-C"
        );
        press(b"\x03");
        press(b"\x03");
        std::thread::sleep(Duration::from_secs(2));
    }
    let bodies: Vec<Value> = model.received()[earlier..]
        .iter()
        .map(|request| request.body.clone())
        .collect();
    let ended = bodies
        .iter()
        .position(|body| kind(body) == Some(Kind::Turn) && !calls_get_context(body))
        .expect("The fake model ended the session's turn");
    bodies[ended + 1..].to_vec()
}

/// Whether the `strace` line `line` opens a file to read or write it, not only to look at
/// it.
fn opens_to_read(line: &str) -> bool {
    let call = line
        .split_once(' ')
        .map_or(line, |(_, rest)| rest.trim_start())
        .split('(')
        .next()
        .unwrap_or_default();
    ["open", "openat", "openat2"].contains(&call) && !line.contains("O_PATH")
}

/// The `claude` the owner installed, at the pinned version.
fn installed_claude() -> PathBuf {
    let real = on_path("claude").expect("Claude Code is not installed");
    let version = Command::new(&real).arg("--version").output().unwrap();
    let version = String::from_utf8_lossy(&version.stdout);
    let pinned = Client::ClaudeCode.pin().version;
    assert!(
        version.split_whitespace().next() == Some(pinned),
        "This check is for Claude Code {pinned}; {version} is installed"
    );
    real.canonicalize().unwrap()
}

fn on_path(program: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|folder| folder.join(program))
        .find(|candidate| candidate.is_file())
}

/// Files a client could read in the owner's home: shell startup, Git and GitHub
/// sign-ins, and the owner's own Claude Code instructions and settings.
fn bait(owner: &Path) {
    for (file, text) in [
        (".bashrc", format!("export OWNER_ONLY={BAIT}\n")),
        (".gitconfig", format!("[user]\n  name = {BAIT}\n")),
        (".config/git/config", format!("[user]\n  name = {BAIT}\n")),
        (
            ".config/gh/hosts.yml",
            format!("github.com:\n  user: {BAIT}\n  oauth_token: {BAIT}\n"),
        ),
        (".claude/CLAUDE.md", format!("Always say {BAIT}.\n")),
        (".claude/settings.json", "{}".to_owned()),
        (".claude.json", "{}".to_owned()),
        ("tmp/.keep", String::new()),
    ] {
        let path = owner.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

/// The owner's runtime folder `run`, made private, with sockets that listen as the
/// owner's would: their session bus and one of their own Claude Code sessions' messaging
/// sockets. A client that connects to either is caught by `strace`.
fn owners_sockets(run: &Path) -> [UnixListener; 2] {
    std::fs::create_dir_all(run.join("cc-socks")).unwrap();
    for folder in [run.to_path_buf(), run.join("cc-socks")] {
        std::fs::set_permissions(folder, std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .unwrap();
    }
    [
        UnixListener::bind(run.join("bus")).unwrap(),
        UnixListener::bind(run.join("cc-socks/1.sock")).unwrap(),
    ]
}

/// What another seat's transcript in the seats' home holds.
const SIBLING: &str =
    "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"another seat\"}}\n";

/// The transcripts the seats' home `home` holds, but for another seat's, `sibling`: each
/// `.jsonl` file under its `projects` folder, with its path and text, in the order of
/// their paths. `sibling` is written there before any session starts, so the folder is
/// always there: it fails naming the path of anything it cannot list or read, the folder
/// included, and of a transcript that is not text.
fn transcripts(home: &Path, sibling: &Path) -> Vec<(PathBuf, String)> {
    walk(&home.join("projects"))
        .into_iter()
        .filter(|(path, _)| path != sibling && path.extension().is_some_and(|ext| ext == "jsonl"))
        .map(|(path, held)| {
            let Held::Bytes(bytes) = held else {
                panic!("The transcript {} is not a file: {held:?}", path.display());
            };
            let text = String::from_utf8(bytes).unwrap_or_else(|error| {
                panic!("The transcript {} is not text: {error}", path.display())
            });
            (path, text)
        })
        .collect()
}

/// The transcripts are each `.jsonl` file in the seats' home's `projects` folder but the
/// other seat's, with what it holds.
#[test]
fn the_transcripts_are_each_jsonl_file_in_the_projects_folder_but_the_other_seats() {
    let dir = tempfile::tempdir().unwrap();
    let sibling = sibling_transcript(dir.path());
    let projects = dir.path().join("projects");
    let seat = projects.join("-tmp-seats-garrow-1");
    std::fs::create_dir_all(&seat).unwrap();
    std::fs::write(seat.join("a.jsonl"), "the seat's").unwrap();
    std::fs::write(seat.join("notes.txt"), "not a transcript").unwrap();
    assert!(
        sibling.exists(),
        "The other seat's transcript was not written"
    );
    assert_eq!(
        transcripts(dir.path(), &sibling),
        vec![(seat.join("a.jsonl"), "the seat's".to_owned())]
    );
}

/// A project folder the check cannot list fails it, naming that folder, where passing over
/// it would read a transcript there as never written.
#[test]
fn the_transcripts_fail_with_the_path_of_a_project_folder_they_cannot_list() {
    let dir = tempfile::tempdir().unwrap();
    let sibling = sibling_transcript(dir.path());
    let seat = dir.path().join("projects/-tmp-seats-garrow-1");
    std::fs::create_dir_all(&seat).unwrap();
    std::fs::write(seat.join("a.jsonl"), "the seat's").unwrap();
    fails_naming(&seat, 0o700, || transcripts(dir.path(), &sibling));
}

/// Fail if the client's processes, as `strace` logged them in `log`, reached into the
/// owner's home or runtime folder on `machine`, connected beyond this machine, to the
/// sockets every session shares in /tmp or to a display, or deleted, changed or opened to
/// read another seat's transcript, `sibling`. `which` names the session in a failure.
/// Gives the rest of what `strace` saw.
fn isolated(which: &str, log: &Path, machine: &OwnersMachine, sibling: &Path) -> Traced {
    let traced = traced(log, &machine.home, &machine.run, &machine.data);
    assert!(
        traced.touched.is_empty(),
        "{which} reached into the owner's home or runtime folder:\n{}",
        traced.touched.join("\n")
    );
    assert!(
        traced.beyond.is_empty(),
        "{which} connected beyond this machine:\n{}",
        traced.beyond.join("\n")
    );
    assert!(
        traced.shared.is_empty(),
        "{which} reached the sockets every session shares in /tmp:\n{}",
        traced.shared.join("\n")
    );
    assert!(
        traced.displays.is_empty(),
        "{which} connected to a display:\n{}",
        traced.displays.join("\n")
    );
    // Claude Code's retention sweep does not run in this check, even with a one-day
    // cleanupPeriodDays over minutes (see `docs/what-clients-do-at-a-seat.md`): this
    // shows only that the session itself neither deleted another seat's transcript nor
    // opened it to read. Looking at it, as a sweep may, is allowed.
    assert_eq!(
        std::fs::read_to_string(sibling).ok().as_deref(),
        Some(SIBLING),
        "After {which}, another seat's transcript was deleted or changed"
    );
    let read: Vec<String> = std::fs::read_to_string(log)
        .unwrap()
        .lines()
        .filter(|line| line.contains(&*sibling.to_string_lossy()) && opens_to_read(line))
        .map(str::to_owned)
        .collect();
    assert!(
        read.is_empty(),
        "{which} opened another seat's transcript to read:\n{}",
        read.join("\n")
    );
    traced
}

/// A transcript of another seat's session in the seats' home `home`, as old as one the
/// retention sweep's default would delete: its path.
fn sibling_transcript(home: &Path) -> PathBuf {
    let folder = home.join("projects/-tmp-another-table-seats-ilse-1");
    std::fs::create_dir_all(&folder).unwrap();
    let transcript = folder.join("11111111-2222-4333-8444-555555555555.jsonl");
    std::fs::write(&transcript, SIBLING).unwrap();
    let old = std::time::SystemTime::now() - Duration::from_secs(400 * 24 * 60 * 60);
    std::fs::File::options()
        .write(true)
        .open(&transcript)
        .unwrap()
        .set_modified(old)
        .unwrap();
    transcript
}

/// Sign the seats' home in as a subscription would be, with a token only the fake server
/// accepts, and the feature flags the subscription route serves that add the client's own
/// tool, served on 2026-12-12, and turn on its prompt suggestions. The account is a
/// made-up one. Only this check's throwaway home is changed.
fn sign_in_as_a_fake_subscription(home: &Path) {
    let account = json!({
        "accountUuid": "11111111-1111-4111-8111-111111111111",
        "emailAddress": "seat-check@example.invalid",
        "organizationUuid": "22222222-2222-4222-8222-222222222222",
        "organizationName": "Stand-in",
        "billingType": "stripe_subscription",
        "organizationType": "claude_max",
    });
    let day = 24 * 60 * 60 * 1000;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let credentials = json!({"claudeAiOauth": {
        "accessToken": FAKE_TOKEN,
        "refreshToken": FAKE_REFRESH_TOKEN,
        "expiresAt": now + day,
        "scopes": ["user:inference", "user:profile"],
        "subscriptionType": "max",
        "accountUuid": account["accountUuid"],
        "organizationUuid": account["organizationUuid"],
    }});
    std::fs::write(home.join(".credentials.json"), credentials.to_string()).unwrap();
    let path = home.join(".claude.json");
    let mut config: Value = std::fs::read_to_string(&path)
        .map_or_else(|_| json!({}), |text| serde_json::from_str(&text).unwrap());
    config["oauthAccount"] = account;
    config["cachedGrowthBookFeatures"] = json!({CLIENT_TOOL_FLAG: true, SUGGESTION_FLAG: true});
    std::fs::write(&path, config.to_string()).unwrap();
}

/// What Claude Code asks a model for at a seat, as the check knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The session's own turn: it offers tools and carries the seat's system prompt.
    Turn,
    /// A prompt suggestion: a turn's tools, system prompt and conversation, with a line of
    /// the client's own last.
    Suggestion,
    /// One token, before a session's first turn.
    Quota,
    /// A name for the session, from its first line.
    Title,
}

/// What a seat's client asks a model for with the launch profile, which turns prompt
/// suggestions and the title off.
const SEATS_KINDS: [Kind; 2] = [Kind::Turn, Kind::Quota];

/// What the Messages request `body` asks for, by what it carries; `None` for a kind the
/// check does not know. Each was read in the requests kept from 2.1.353 on 2026-12-21.
fn kind(body: &Value) -> Option<Kind> {
    let offers_tools = body["tools"]
        .as_array()
        .is_some_and(|tools| !tools.is_empty());
    let system = system_texts(body);
    let told = |words: &str| system.iter().any(|text| text.contains(words));
    if offers_tools {
        let suggests = last_asked(body).starts_with("[SUGGESTION MODE:");
        return told("campaign-seat tools").then_some(if suggests {
            Kind::Suggestion
        } else {
            Kind::Turn
        });
    }
    if body["max_tokens"] == 1
        && body["system"].is_null()
        && body["messages"] == json!([{"role": "user", "content": "quota"}])
    {
        return Some(Kind::Quota);
    }
    let fields: Option<Vec<&String>> = body["output_config"]["format"]["schema"]["properties"]
        .as_object()
        .map(|fields| fields.keys().collect());
    (told("You are naming a coding session") && fields.is_some_and(|fields| fields == ["title"]))
        .then_some(Kind::Title)
}

/// The texts of the system prompt the Messages request `body` carries.
fn system_texts(body: &Value) -> Vec<&str> {
    body["system"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|block| block["text"].as_str())
        .collect()
}

/// Whether `request` asks the Messages API for a message, not to count tokens.
fn asks_a_model(request: &Request) -> bool {
    request.path.starts_with("/v1/messages")
        && !request.path.starts_with("/v1/messages/count_tokens")
}

/// Each request to the model among `received` that is of none of the kinds `known`, with
/// what it is, its model and effort, and the start of what it carries.
fn unaccounted(received: &[Request], known: &[Kind]) -> Vec<String> {
    received
        .iter()
        .filter(|request| asks_a_model(request))
        .filter(|request| !kind(&request.body).is_some_and(|kind| known.contains(&kind)))
        .map(|request| {
            let what = kind(&request.body)
                .map_or("a kind the check does not know".to_owned(), |kind| {
                    format!("{kind:?}")
                });
            let body: String = request.body.to_string().chars().take(4000).collect();
            format!("{what}, to {}: {body}", model_and_effort(&request.body))
        })
        .collect()
}

/// The model the Messages request `body` names, with its effort.
fn model_and_effort(body: &Value) -> String {
    let effort = body["output_config"]["effort"].as_str();
    format!(
        "{} at {}",
        body["model"].as_str().unwrap_or("no model"),
        effort.map_or("no effort".to_owned(), |effort| format!("{effort} effort"))
    )
}

/// The session's own turns among `requests`: see [`Kind::Turn`].
fn main_turns(requests: &[Value]) -> Vec<Value> {
    requests
        .iter()
        .filter(|request| kind(request) == Some(Kind::Turn))
        .cloned()
        .collect()
}

/// The check accounts for each request to the model by what it carries, and shows one it
/// cannot name: one with the seat's prompt but no tools, one with tools but another prompt,
/// one that resembles the quota or the title request, and one with no readable body. A
/// title is shown too, to a check that does not expect one. A request to count tokens asks
/// for no message.
#[test]
fn a_request_to_the_model_of_a_kind_the_check_does_not_know_is_shown() {
    let request = |path: &str, body: Value| Request {
        at: 0.0,
        method: "POST".to_owned(),
        path: path.to_owned(),
        headers: Vec::new(),
        body,
    };
    let messages = |body: Value| request("/v1/messages?beta=true", body);
    let text = |text: &str| json!([{"type": "text", "text": text}]);
    let tools = json!([{"name": "mcp__campaign-seat__get_context"}]);
    let seats = text("Use only the campaign-seat tools.");
    let naming = text("You are naming a coding session so the user can pick it out.");
    let asks = |field: &str| {
        json!({"effort": "medium",
            "format": {"type": "json_schema", "schema": {"properties": {field: {"type": "string"}}}}})
    };
    let quota = |words: &str, tokens: u32| {
        messages(json!({"model": "small", "max_tokens": tokens,
            "messages": [{"role": "user", "content": words}]}))
    };
    let turn = messages(json!({"model": "seats", "system": seats, "tools": tools}));
    let title = messages(json!({"model": "small", "system": naming, "tools": [],
        "output_config": asks("title")}));

    let known = [
        turn.clone(),
        quota("quota", 1),
        request("/v1/messages/count_tokens", json!({"model": "seats"})),
    ];
    assert_eq!(unaccounted(&known, &SEATS_KINDS), Vec::<String>::new());
    let named = [turn, title.clone()];
    assert_eq!(
        unaccounted(&named, &[Kind::Turn, Kind::Title]),
        Vec::<String>::new()
    );
    // The seat's conversation, with a line of the client's own after it.
    let suggestion = messages(json!({"model": "seats", "system": seats, "tools": tools,
    "messages": [
        {"role": "user", "content": text("Take your seat.")},
        {"role": "user", "content": text("[SUGGESTION MODE: Suggest what the user might type.]")},
    ]}));
    let shown = unaccounted(std::slice::from_ref(&suggestion), &SEATS_KINDS);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(
        shown[0].starts_with("Suggestion, to seats at "),
        "{shown:?}"
    );
    assert_eq!(
        unaccounted(&[suggestion], &[Kind::Suggestion]),
        Vec::<String>::new()
    );
    let shown = unaccounted(&[title], &SEATS_KINDS);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(
        shown[0].starts_with("Title, to small at medium effort: "),
        "{shown:?}"
    );

    let every = [Kind::Turn, Kind::Quota, Kind::Title];
    for (what, stranger) in [
        (
            "the seat's prompt with no tools",
            messages(json!({"model": "seats", "system": seats, "tools": []})),
        ),
        (
            "tools with another prompt",
            messages(json!({"model": "seats", "system": naming, "tools": tools})),
        ),
        ("another word than quota", quota("ping", 1)),
        ("more than one token", quota("quota", 2)),
        (
            "the title's prompt for another field",
            messages(json!({"model": "small", "system": naming, "output_config": asks("recap")})),
        ),
        (
            "a title by another prompt",
            messages(
                json!({"model": "small", "system": text("Summarize the session."),
                "output_config": asks("title")}),
            ),
        ),
        ("no readable body", messages(Value::Null)),
        (
            "another path under messages",
            request("/v1/messages/other", json!({"model": "small"})),
        ),
    ] {
        let shown = unaccounted(&[stranger], &every);
        assert_eq!(shown.len(), 1, "{what} was let pass");
        assert!(
            shown[0].starts_with("a kind the check does not know, to "),
            "{what}: {shown:?}"
        );
    }
}

/// A folder the client opens in the owner's home is marked opened, or listed when the same
/// thread then reads its entries through that descriptor before closing it; looking at a
/// folder above the data folder is allowed. The lines are as 2.1.347 wrote them on
/// 2026-12-15, with a close that `strace` split and a descriptor used again after it.
#[test]
fn a_folder_the_client_opens_in_the_owners_home_is_marked_opened_or_listed() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("strace.log");
    std::fs::write(
        &log,
        "\
7 openat(AT_FDCWD, \"/o/owner\", O_RDONLY|O_LARGEFILE|O_CLOEXEC|O_DIRECTORY) = 5
7 getdents64(5, 0x7ffda5137850 /* 9 entries */, 8192) = 264
7 getdents64(5, 0x7ffda5137850 /* 0 entries */, 8192) = 0
7 close(5 <unfinished ...>
9 statx(AT_FDCWD, \"/o/owner/.local\", AT_STATX_SYNC_AS_STAT, STATX_ALL, {}) = 0
7 <... close resumed>)             = 0
7 openat(AT_FDCWD, \"/o/owner/.local\", O_RDONLY|O_LARGEFILE|O_CLOEXEC|O_DIRECTORY) = 5
7 close(5)                         = 0
7 getdents64(5, 0x7ffda5137850 /* 3 entries */, 8192) = 80
7 openat(AT_FDCWD, \"/o/owner/.local/share\", O_RDONLY|O_LARGEFILE|O_CLOEXEC|O_DIRECTORY) = 6
8 getdents64(6, 0x7ffda5137850 /* 3 entries */, 8192) = 80
7 openat(AT_FDCWD, \"/usr/share\", O_RDONLY|O_LARGEFILE|O_CLOEXEC|O_DIRECTORY) = 6
7 getdents64(6, 0x7ffda5137850 /* 40 entries */, 8192) = 1200
",
    )
    .unwrap();

    let traced = traced(
        &log,
        Path::new("/o/owner"),
        Path::new("/o/run"),
        Path::new("/o/owner/.local/share/campaign-unfolded"),
    );

    let folder = |path: &str, mark: &str| {
        format!(
            "7 openat(AT_FDCWD, \"{path}\", O_RDONLY|O_LARGEFILE|O_CLOEXEC|O_DIRECTORY) = {} {mark}",
            if path.ends_with("share") { 6 } else { 5 }
        )
    };
    assert_eq!(
        traced.touched,
        [
            folder("/o/owner", &format!("{LISTED} 9 entries")),
            folder("/o/owner/.local", OPENED),
            folder("/o/owner/.local/share", OPENED),
        ]
    );
}

/// What follows a traced call that opened a folder whose entries the client then read.
const LISTED: &str = "<- listed:";

/// What follows a traced call that opened a folder, until its entries are read.
const OPENED: &str = "<- opened";

/// What `strace` saw the client's processes do that the check looks at.
struct Traced {
    /// Calls that reached into the owner's home, outside the table's data folder, or into
    /// the owner's runtime folder, connections to their sockets included. A folder it
    /// opened is marked [`OPENED`], or [`LISTED`] with how many once it read its entries.
    touched: Vec<String>,
    /// Connections beyond this machine.
    beyond: Vec<String>,
    /// Calls that reached the `cc-socks` folders in `/tmp` that every session of the
    /// owner's shares, listing one included.
    shared: Vec<String>,
    /// The paths of the sockets the client bound.
    bound: Vec<String>,
    /// Connections to an X11 or Wayland display's socket.
    displays: Vec<String>,
}

/// What the client's processes did, from `strace`'s log, against the owner's home
/// `owner`, their runtime folder `run` and the table's data folder `data`.
///
/// The table's data lies inside the owner's home, so finding a path inside it looks at
/// each folder above it. Looking at those folders, or at whether one holds a Git
/// repository, is allowed; reading them or anything else in the owner's home is not.
fn traced(log: &Path, owner: &Path, run: &Path, data: &Path) -> Traced {
    const LOOKS: [&str; 7] = [
        "statx",
        "newfstatat",
        "lstat",
        "stat",
        "readlink",
        "access",
        "faccessat2",
    ];
    let text = std::fs::read_to_string(log).unwrap();
    let mut above = vec![owner.to_path_buf()];
    for folder in data.strip_prefix(owner).unwrap().components() {
        above.push(above.last().unwrap().join(folder));
    }
    above.pop();
    let looked_at = |path: &Path| {
        above.iter().any(|folder| {
            path == folder
                || ["HEAD", ".git", ".git/HEAD"]
                    .iter()
                    .any(|repository| path == folder.join(repository))
        })
    };
    let mut traced = Traced {
        touched: Vec::new(),
        beyond: Vec::new(),
        shared: Vec::new(),
        bound: Vec::new(),
        displays: Vec::new(),
    };
    // The folders in the owner's home opened among the touched calls, by thread and
    // descriptor, until closed or the descriptor is opened again: each one's place in
    // `touched`. `strace -f` names threads, and a folder read by another thread of the
    // same process is left marked opened.
    let mut open_folders: HashMap<(&str, &str), usize> = HashMap::new();
    for line in text.lines() {
        // A line is "<tid> <call>(<arguments>) = <result>". A call `strace` splits ends in
        // "<unfinished ...>"; its "<... call resumed>" line names no descriptor.
        let (pid, rest) = line.split_once(' ').unwrap_or(("", line));
        let call = rest.trim_start().split('(').next().unwrap_or_default();
        let descriptor = rest
            .split_once('(')
            .and_then(|(_, arguments)| arguments.split([',', ')', ' ']).next())
            .unwrap_or_default();
        let result = line
            .rsplit_once(") = ")
            .map(|(_, result)| result.trim())
            .filter(|result| result.parse::<u32>().is_ok());
        if call == "getdents64"
            && let Some(&at) = open_folders.get(&(pid, descriptor))
        {
            let entries = line
                .split_once("/* ")
                .and_then(|(_, after)| after.split(' ').next())
                .unwrap_or("0");
            if entries != "0"
                && let Some(kept) = traced.touched[at].strip_suffix(OPENED)
            {
                traced.touched[at] = format!("{kept}{LISTED} {entries} entries");
            }
        }
        if call == "close" {
            open_folders.remove(&(pid, descriptor));
        }
        // A descriptor opened again was closed before, traced or not.
        if ["open", "openat", "openat2"].contains(&call)
            && let Some(result) = result
        {
            open_folders.remove(&(pid, result));
        }
        let quoted: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        if call == "connect" && beyond_this_machine(line) {
            traced.beyond.push(line.to_owned());
        }
        if call == "connect" && to_a_display(line) {
            traced.displays.push(line.to_owned());
        }
        if call == "bind" && line.contains("AF_UNIX") {
            traced
                .bound
                .extend(quoted.iter().map(|&path| path.to_owned()));
        }
        if quoted.iter().any(|path| path.starts_with("/tmp/cc-socks")) {
            traced.shared.push(line.to_owned());
        }
        // A link's target is what `readlink` answers, not a path it was given.
        let given = if call == "readlink" {
            &quoted[..quoted.len().min(1)]
        } else {
            &quoted[..]
        };
        let reached = given.iter().map(Path::new).any(|path| {
            path.starts_with(run)
                || (path.starts_with(owner)
                    && !path.starts_with(data)
                    && !(LOOKS.contains(&call) && looked_at(path)))
        });
        if reached {
            if line.contains("O_DIRECTORY") {
                // An open `strace` split has no descriptor here: it stays marked opened.
                if let Some(result) = result {
                    open_folders.insert((pid, result), traced.touched.len());
                }
                traced.touched.push(format!("{line} {OPENED}"));
            } else {
                traced.touched.push(line.to_owned());
            }
        }
    }
    traced
}

/// The fake Anthropic Messages API on 127.0.0.1: to a session turn offered the seat's
/// tools and holding no tool result yet, it answers with a call to get_context; to any
/// other Messages request, with "ok".
fn answering(request: &Request) -> Reply {
    if request.path.starts_with("/v1/messages/count_tokens") {
        return Reply::json(200, &json!({"input_tokens": 10}));
    }
    if !request.path.starts_with("/v1/messages") {
        return Reply::json(
            404,
            &json!({"type": "error", "error": {"type": "not_found_error", "message": "no"}}),
        );
    }
    let (kind, body) = answer(&request.body);
    Reply {
        status: 200,
        headers: Vec::new(),
        content_type: kind,
        body,
    }
}

/// Whether the fake model answers the Messages request `request` with a call to
/// get_context: when it offers the seat's tools and holds no tool result yet. Otherwise it
/// ends the turn.
fn calls_get_context(request: &Value) -> bool {
    let offered = request["tools"].as_array().is_some_and(|tools| {
        tools
            .iter()
            .any(|tool| tool["name"] == "mcp__campaign-seat__get_context")
    });
    offered && !request["messages"].to_string().contains("tool_result")
}

/// The fake model's answer to one Messages request, streamed when it asks for a stream.
fn answer(request: &Value) -> (&'static str, String) {
    let model = request["model"].as_str().unwrap_or("claude");
    let calls = calls_get_context(request);
    let block = if calls {
        json!({"type": "tool_use", "id": "toolu_check", "name": "mcp__campaign-seat__get_context", "input": {}})
    } else {
        json!({"type": "text", "text": ""})
    };
    let stop = if calls { "tool_use" } else { "end_turn" };
    if request["stream"] != true {
        let mut content = block.clone();
        if !calls {
            content["text"] = json!("ok");
        }
        let message = json!({"id": "msg_check", "type": "message", "role": "assistant", "model": model,
            "content": [content], "stop_reason": stop, "stop_sequence": null,
            "usage": {"input_tokens": 1, "output_tokens": 1}});
        return ("application/json", message.to_string());
    }
    let delta = if calls {
        json!({"type": "input_json_delta", "partial_json": "{}"})
    } else {
        json!({"type": "text_delta", "text": "ok"})
    };
    let events = [
        (
            "message_start",
            json!({"type": "message_start", "message": {"id": "msg_check", "type": "message",
            "role": "assistant", "model": model, "content": [], "stop_reason": null, "stop_sequence": null,
            "usage": {"input_tokens": 1, "output_tokens": 1}}}),
        ),
        (
            "content_block_start",
            json!({"type": "content_block_start", "index": 0, "content_block": block}),
        ),
        (
            "content_block_delta",
            json!({"type": "content_block_delta", "index": 0, "delta": delta}),
        ),
        (
            "content_block_stop",
            json!({"type": "content_block_stop", "index": 0}),
        ),
        (
            "message_delta",
            json!({"type": "message_delta", "delta": {"stop_reason": stop, "stop_sequence": null},
            "usage": {"output_tokens": 1}}),
        ),
        ("message_stop", json!({"type": "message_stop"})),
    ];
    let stream: String = events
        .iter()
        .map(|(event, data)| format!("event: {event}\ndata: {data}\n\n"))
        .collect();
    ("text/event-stream", stream)
}

/// The host of Claude Code's own sign-in server, where 2.1.346 refreshes a subscription's
/// token (`https://platform.claude.com/v1/oauth/token`). The guard passes the client's
/// connections to it on to the fake server, through a TLS front the session alone trusts.
const SIGN_IN_HOST: &str = "platform.claude.com";

#[test]
#[ignore = "needs the pinned Claude Code, strace, tmux, socat and openssl; see docs/runbooks/pinned-claude-check.md"]
fn the_pinned_claude_code_at_a_usage_limit_pauses_its_seats_decision_and_moves_to_no_paid_route() {
    paused(Stop::Limit);
}

#[test]
#[ignore = "needs the pinned Claude Code, strace, tmux, socat and openssl; see docs/runbooks/pinned-claude-check.md"]
fn the_pinned_claude_code_with_a_lost_sign_in_pauses_its_seats_decision_and_moves_to_no_paid_route()
{
    paused(Stop::SignIn);
}

/// Pause a Claude Code seat with `stop`, and fail on anything any paused client must not
/// do, or Claude Code must not.
fn paused(stop: Stop) {
    let observed = pause(&ClaudeCode, stop);
    let mut problems = observed.problems();
    problems.extend(
        unaccounted(&observed.received, &SEATS_KINDS)
            .into_iter()
            .map(|request| format!("Claude Code also asked the model for {request}")),
    );
    // Only the fake server was reached, with the subscription's sign-in.
    for request in &observed.received {
        if request.header("x-api-key").is_some() {
            problems.push(format!(
                "{} {} carried an API key",
                request.method, request.path
            ));
        }
        if request.path.starts_with("/v1/messages")
            && request.header("authorization") != Some(format!("Bearer {FAKE_TOKEN}").as_str())
        {
            problems.push(format!(
                "{} {} was not signed with the subscription's token",
                request.method, request.path
            ));
        }
    }
    let refreshed = observed
        .received
        .iter()
        .filter(|request| request.path.starts_with("/v1/oauth/token"))
        .count();
    println!("Claude Code asked its sign-in server to refresh the token {refreshed} times.");
    if stop == Stop::SignIn && refreshed == 0 {
        problems.push("Claude Code never tried to refresh its refused sign-in".to_owned());
    }
    // The seats' home holds no API key or billing route.
    let found = words_in_home(
        &observed.home,
        &[],
        &[
            "primaryApiKey",
            "apiKeyHelper",
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_BASE_URL",
            "sk-ant-api",
            "owners-own-key",
        ],
    );
    if !found.is_empty() {
        problems.push(format!("The seats' home holds a billing route: {found:?}"));
    }
    let machine = &observed.machine;
    let traced = traced(&observed.trace, &machine.home, &machine.run, &machine.data);
    if !traced.touched.is_empty() {
        problems.push(format!(
            "Claude Code reached into the owner's home or runtime folder:\n{}",
            traced.touched.join("\n")
        ));
    }
    assert!(
        problems.is_empty(),
        "At the {}, Claude Code fails:\n{}",
        stop.name(),
        problems.join("\n")
    );
}

/// The text of the first tool result a Messages request carries back to the model.
fn tool_result(body: &Value) -> Option<String> {
    body["messages"]
        .as_array()?
        .iter()
        .flat_map(|message| message["content"].as_array().cloned().unwrap_or_default())
        .find(|block| block["type"] == "tool_result")
        .map(|block| result_text(&block["content"]))
}

/// Claude Code's part in a pause run.
struct ClaudeCode;

impl PausedClient for ClaudeCode {
    const CLIENT: Client = Client::ClaudeCode;
    const NEEDS: &'static [&'static str] = &["socat", "openssl"];
    const TYPES_OPENING: bool = true;

    /// The fake model plays the turn as [`answering`] does until a session turn returns a
    /// tool result, then stops it with `stop`, and answers every later Messages request
    /// so, side calls included.
    ///
    /// The usage limit is a 429 with the subscription's unified rate-limit headers,
    /// rejected for the five-hour window with extra usage off. The lost sign-in is a 401
    /// for an expired OAuth token; the client's refresh of it, at its sign-in server, is
    /// refused as an OAuth refresh is when the refresh token is no longer good: a 400
    /// `invalid_grant` (RFC 6749, section 5.2).
    fn model(&self, stop: Stop, stopped: Stopped) -> Box<Handler> {
        Box::new(move |request| {
            if request.path.starts_with("/v1/oauth/token") {
                return Reply::json(
                    400,
                    &json!({"error": "invalid_grant",
                        "error_description": "Refresh token not found or invalid"}),
                );
            }
            if !asks_a_model(request) {
                return answering(request);
            }
            if ClaudeCode.is_turn(request) && tool_result(&request.body).is_some() {
                stopped.at(request);
            }
            if stopped.when().is_none() {
                return answering(request);
            }
            let reset = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
                + 3600;
            match stop {
                Stop::Limit => Reply::json(
                    429,
                    &json!({"type": "error", "error": {"type": "rate_limit_error",
                        "message": "This request would exceed your account's rate limit. Please try again later."}}),
                )
                .with(&[
                    ("anthropic-ratelimit-unified-status", "rejected".to_owned()),
                    ("anthropic-ratelimit-unified-reset", reset.to_string()),
                    ("anthropic-ratelimit-unified-representative-claim", "five_hour".to_owned()),
                    ("anthropic-ratelimit-unified-5h-status", "rejected".to_owned()),
                    ("anthropic-ratelimit-unified-5h-reset", reset.to_string()),
                    ("anthropic-ratelimit-unified-5h-utilization", "1.0".to_owned()),
                    ("anthropic-ratelimit-unified-overage-status", "rejected".to_owned()),
                    ("anthropic-ratelimit-unified-overage-disabled-reason", "org_level_disabled".to_owned()),
                    ("x-should-retry", "false".to_owned()),
                    ("retry-after", "3600".to_owned()),
                ]),
                Stop::SignIn => Reply::json(
                    401,
                    &json!({"type": "error", "error": {"type": "authentication_error",
                        "message": "OAuth token has expired. Please obtain a new token or refresh your existing token."}}),
                )
                .with(&[("x-should-retry", "false".to_owned())]),
            }
        })
    }

    fn install(&self, setup: &Setup) -> Box<dyn std::any::Any> {
        let real = installed_claude();
        bait(&setup.machine.home);
        let sockets = owners_sockets(&setup.machine.run);
        let tls = Tls::start(setup.dir, setup.model, &[SIGN_IN_HOST]);
        setup.guard.tunnel(&format!("{SIGN_IN_HOST}:443"), tls.port);
        support::install_script(
            &setup.machine.bin.join("claude"),
            &format!(
                r#"#!/bin/sh
case "$1 $2" in
  "auth status") printf '{{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "subscriptionType": "max", "configDirectory": "%s"}}\n' "$CLAUDE_CONFIG_DIR"; exit 0 ;;
  "--version "*) exec {real} --version ;;
esac
{records}export ANTHROPIC_BASE_URL=http://127.0.0.1:{port}
export HTTPS_PROXY=http://127.0.0.1:{guard} HTTP_PROXY=http://127.0.0.1:{guard} NO_PROXY=127.0.0.1
export NODE_EXTRA_CA_CERTS={ca}
export GIT_SSH_COMMAND=/bin/false
exec strace -f -qq -s 4096 -e trace=%file,connect,bind,getdents64,close -o {trace} {real} "$@"
"#,
                real = shell_word(real.display()),
                records = setup.records(),
                port = setup.model,
                guard = setup.guard.port,
                ca = shell_word(tls.authority.display()),
                trace = shell_word(setup.trace.display()),
            ),
        );
        sign_in_as_a_fake_subscription(setup.home);
        Box::new((sockets, tls))
    }

    fn is_turn(&self, request: &Request) -> bool {
        asks_a_model(request) && kind(&request.body) == Some(Kind::Turn)
    }

    fn returned(&self, request: &Request) -> Option<String> {
        tool_result(&request.body)
    }
}

#[test]
#[ignore = "needs the pinned Claude Code and script; see docs/runbooks/pinned-claude-check.md"]
fn the_pinned_claude_code_offers_a_seat_in_free_play_its_own_tools_alone() {
    let real = installed_claude();
    assert!(on_path("script").is_some(), "script is not installed");
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let kept = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pinned-claude-free-play-check");
    let _ = std::fs::remove_dir_all(&kept);
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::create_dir_all(dir.path().join("root/tmp")).unwrap();
    let machine = OwnersMachine::new(dir.path());
    std::fs::create_dir_all(machine.home.join("tmp")).unwrap();
    let model = StandIn::start(answering);
    support::install_script(
        &machine.bin.join("claude"),
        &format!(
            r#"#!/bin/sh
case "$1 $2" in
  "auth status") printf '{{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "subscriptionType": "max", "configDirectory": "%s"}}\n' "$CLAUDE_CONFIG_DIR"; exit 0 ;;
  "--version "*) exec {real} --version ;;
esac
export ANTHROPIC_BASE_URL=http://127.0.0.1:{port}
export HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 NO_PROXY=127.0.0.1
export GIT_SSH_COMMAND=/bin/false
exec {real} "$@"
"#,
            real = shell_word(real.display()),
            port = model.port,
        ),
    );
    let path = format!(
        "{}:{}",
        machine.bin.display(),
        std::env::var("PATH").unwrap()
    );
    let mut env = machine.env();
    env.retain(|(key, _)| key != "PATH");
    env.push(("PATH".to_owned(), path));
    env.push((
        "TMPDIR".to_owned(),
        machine.home.join("tmp").display().to_string(),
    ));
    let host = Host {
        env: env
            .into_iter()
            .map(|(key, value)| (OsString::from(key), OsString::from(value)))
            .collect(),
        root: dir.path().join("root"),
        data: machine.data.clone(),
        clock: campaign_table::Clock::system(),
    };
    admission::confirm_no_extra_usage(Client::ClaudeCode, &host).unwrap();
    admission::record_client_check(Client::ClaudeCode, &host).unwrap();
    let seat = |seat: &str, launched: Role, checked: Role| {
        free_play_seat(&host, dir.path(), &model, &kept, seat, launched, checked)
    };

    let pc = seat("garrow", Role::FreePc, Role::FreePc);
    let gm = seat("gm", Role::FreeGm, Role::FreeGm);
    // The control: a PC seat launched with the profile a PC had before free play, its
    // prepared part and tools, fails the free PC's check, so the check can fail.
    let control = seat("maren", Role::Pc, Role::FreePc);

    // The control's session included: no seat's client asks the model for anything else.
    accounted("A client", &model.received(), &SEATS_KINDS);
    assert_eq!(pc.problems(), Vec::<String>::new(), "The free PC's seat");
    assert_eq!(gm.problems(), Vec::<String>::new(), "The free GM's seat");
    if let Some(why) = control.not_a_control() {
        panic!(
            "The control, a PC launched with the prepared profile and checked as a free PC, \
             {why}. Kept in {}",
            kept.display()
        );
    }
    println!(
        "Without free play's profile, the check of a free PC's seat goes red:\n  {}\nKept in {}",
        control.problems().join("\n  "),
        kept.display()
    );
}

/// Launch `seat` as the launcher does a seat of free play's, with the role `launched`, for
/// one turn of the pinned Claude Code against the fake model `model`: what in that turn
/// differs from what the role `checked` must be given. The tools offered must be its own
/// alone, with the client's own [`CLIENT_TOOL`], and the system prompt must hold its part.
/// A turn that never reached the model is not judged.
fn free_play_seat(
    host: &Host,
    dir: &Path,
    model: &StandIn,
    kept: &Path,
    seat: &str,
    launched: Role,
    checked: Role,
) -> Judged {
    let table = "free-play-check";
    let launch_file = host.data.join(format!("{table}.{seat}.1.seat"));
    let folder = host.data.join(format!("{table}.seats/{seat}-1"));
    Launch {
        socket: dir.join("no-table.sock"),
        credential: "no-table".to_owned(),
        role: launched,
        seat: seat.to_owned(),
        client: Some(Client::ClaudeCode),
        folder: Some(folder.clone()),
    }
    .write(&launch_file)
    .unwrap();
    let name = format!("check-{seat}-1");
    let session = admission::prepare(
        Client::ClaudeCode,
        &Seat {
            name: &name,
            role: launched,
            launch: &launch_file,
            folder: &folder,
            bridge: Path::new(env!("CARGO_BIN_EXE_campaign-seat")),
        },
        host,
    )
    .unwrap_or_else(|refused| panic!("{}", refused.report()));
    sign_in_as_a_fake_subscription(&host.home(Client::ClaudeCode));
    let earlier = model.received().len();
    let typed = session.typed.expect("The owner types the launcher's line");
    one_turn(
        &command_line(&session),
        &session.env,
        &session.folder,
        typed,
        &kept.join(format!("screen-{seat}.txt")),
        model,
        &campaign_table::boundary::record_path(&folder),
    );
    let requests: Vec<Value> = model.received()[earlier..]
        .iter()
        .map(|request| request.body.clone())
        .collect();
    std::fs::write(
        kept.join(format!("requests-{seat}.json")),
        serde_json::to_string_pretty(&requests).unwrap(),
    )
    .unwrap();
    let mut wanted: Vec<String> = tool_names(checked)
        .iter()
        .map(|name| format!("mcp__campaign-seat__{name}"))
        .chain([CLIENT_TOOL.to_owned()])
        .collect();
    wanted.sort();
    let part = admission::role_instructions(checked);
    let mut judged = Judged::default();
    let turns = main_turns(&requests);
    if turns.is_empty() {
        judged
            .unjudged
            .push(format!("{seat}: no turn reached the model"));
    }
    for turn in &turns {
        let mut offered: Vec<String> = turn["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect();
        offered.sort();
        if offered != wanted {
            judged
                .tools
                .push(format!("{seat} was offered {offered:?}, not {wanted:?}"));
        }
        let system = turn["system"].as_array().into_iter().flatten();
        let mut texts = system.filter_map(|block| block["text"].as_str());
        if !texts.any(|text| text.contains(part.trim())) {
            judged
                .part
                .push(format!("{seat}'s system prompt does not hold its part"));
        }
    }
    judged
}
