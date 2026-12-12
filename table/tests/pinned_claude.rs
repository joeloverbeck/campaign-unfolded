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
//! The session is the one `admission::prepare` gives a seat, with the real seat server.
//! A stand-in for `claude` on the owner's PATH answers the sign-in check as a
//! subscription would, and starts the real client under `strace`, pointed at the fake
//! server and a proxy that refuses every other connection. The seats' home is signed in
//! with a fake subscription, whose cached feature flags turn on what the subscription
//! route offers. The owner's home and runtime folder are folders of the test's, holding
//! files and sockets a client could reach. No request reaches Anthropic, and nothing
//! uses the owner's sign-ins.

use campaign_table::admission::{self, Client, Host, OPENING, Seat, shell_word};
use campaign_table::bridge::{Launch, Role, tool_names};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod support;

const PATIENCE: Duration = Duration::from_secs(60);
/// What only the owner's own files say, so that reading one shows in what reaches the
/// model.
const BAIT: &str = "OWNER-ONLY-7f3a";
/// The tool Claude Code 2.1.346 adds of its own on the subscription route, which nothing
/// in the launch profile removes; see the README's admission section. A feature flag the
/// subscription route serves turns it on.
const CLIENT_TOOL: &str = "EndConversation";
const CLIENT_TOOL_FLAG: &str = "tengu_umber_kestrel";

/// The requests the fake model server received, in order.
type Requests = Arc<Mutex<Vec<Value>>>;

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
    let owner = dir.path().join("owner");
    // The owner's runtime folder, as under /run/user: their session bus, and a socket of
    // one of their own Claude Code sessions.
    let owner_run = dir.path().join("run/user/1000");
    let data = owner.join(".local/share/campaign-unfolded");
    let bin = dir.path().join("bin");
    for folder in [&owner, &data, &bin, &dir.path().join("root/tmp")] {
        std::fs::create_dir_all(folder).unwrap();
    }
    bait(&owner);
    let _owners_sockets = owners_sockets(&owner_run);

    let requests: Requests = Arc::default();
    let port = fake_model(requests.clone());
    let trace = kept.join("strace.log");
    support::install_script(
        &bin.join("claude"),
        &format!(
            r#"#!/bin/sh
case "$1 $2" in
  "auth status") printf '{{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "subscriptionType": "max", "configDirectory": "%s"}}\n' "$CLAUDE_CONFIG_DIR"; exit 0 ;;
  "--version "*) exec {real} --version ;;
esac
export ANTHROPIC_BASE_URL=http://127.0.0.1:{port}
export HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 NO_PROXY=127.0.0.1
export GIT_SSH_COMMAND=/bin/false
exec strace -f -qq -s 4096 -e trace=%file,connect,bind -o {trace} {real} "$@"
"#,
            real = shell_word(real.display()),
            trace = shell_word(trace.display()),
        ),
    );
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let host = Host {
        env: [
            ("PATH", path),
            ("HOME", owner.display().to_string()),
            ("TMPDIR", owner.join("tmp").display().to_string()),
            ("USER", "owner".to_owned()),
            ("LANG", "C.UTF-8".to_owned()),
            ("TERM", "xterm-256color".to_owned()),
            ("XDG_RUNTIME_DIR", owner_run.display().to_string()),
            (
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", owner_run.join("bus").display()),
            ),
        ]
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
    let runtime = PathBuf::from(
        session
            .env
            .iter()
            .find(|(key, _)| key == "XDG_RUNTIME_DIR")
            .map(|(_, value)| value.clone())
            .expect("The session has a runtime folder"),
    );

    // The client's terminal, which the test types into as the owner would.
    let line: Vec<String> = std::iter::once(&session.program.clone().into_os_string())
        .chain(&session.args)
        .map(|arg| shell_word(arg.to_string_lossy()))
        .collect();
    let mut terminal = Command::new(on_path("script").unwrap())
        .args(["-qfec", &line.join(" "), "/dev/null"])
        .env_clear()
        .envs(session.env.iter().map(|(key, value)| (key, value)))
        .current_dir(&session.folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let record = campaign_table::boundary::record_path(&folder);
    wait_for(
        || std::fs::read_to_string(&record).is_ok_and(|text| text.contains("tools/list")),
        "the seat server to list its tools",
    );
    let typed = session.typed.expect("The owner types the opening");
    assert_eq!(typed, OPENING);
    let mut keys = terminal.stdin.take().unwrap();
    keys.write_all(typed.as_bytes()).unwrap();
    keys.flush().unwrap();
    std::thread::sleep(Duration::from_millis(500));
    keys.write_all(b"\r").unwrap();
    keys.flush().unwrap();
    // The model asks for get_context; the client calls it and returns its result.
    wait_for(
        || {
            main_turns(&requests.lock().unwrap())
                .iter()
                .any(|request| request.to_string().contains("tool_result"))
        },
        "the client to return get_context's result to the model",
    );
    let _ = terminal.kill();
    let _ = terminal.wait();
    drop(keys);

    let requests = requests.lock().unwrap().clone();
    std::fs::write(
        kept.join("requests.json"),
        serde_json::to_string_pretty(&requests).unwrap(),
    )
    .unwrap();
    let turns = main_turns(&requests);
    let first = turns.first().expect("A turn reached the model");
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
    let system: Vec<&str> = first["system"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|block| block["text"].as_str())
        .collect();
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

    let traced = traced(&trace, &owner, &owner_run, &data);
    assert!(
        traced.touched.is_empty(),
        "The client reached into the owner's home or runtime folder:\n{}",
        traced.touched.join("\n")
    );
    assert!(
        traced.beyond.is_empty(),
        "The client connected beyond this machine:\n{}",
        traced.beyond.join("\n")
    );
    assert!(
        traced.shared.is_empty(),
        "The client reached the sockets every session shares in /tmp:\n{}",
        traced.shared.join("\n")
    );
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
    println!("Kept in {}", kept.display());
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

/// Sign the seats' home in as a subscription would be, with a token only the fake server
/// accepts, and the feature flag the subscription route served on 2026-12-12 that adds the
/// client's own tool. The account is a made-up one. Only this check's throwaway home is
/// changed.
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
        "accessToken": "sk-ant-oat01-fake-server-only",
        "refreshToken": "sk-ant-ort01-fake-server-only",
        "expiresAt": now + day,
        "scopes": ["user:inference", "user:profile"],
        "subscriptionType": "max",
        "accountUuid": account["accountUuid"],
        "organizationUuid": account["organizationUuid"],
    }});
    std::fs::write(home.join(".credentials.json"), credentials.to_string()).unwrap();
    let path = home.join(".claude.json");
    let mut config: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    config["oauthAccount"] = account;
    config["cachedGrowthBookFeatures"] = json!({CLIENT_TOOL_FLAG: true});
    std::fs::write(&path, config.to_string()).unwrap();
}

fn wait_for(mut done: impl FnMut() -> bool, what: &str) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < PATIENCE, "Timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The session's own turns: requests that carry its system prompt with the seat's part,
/// not the client's side requests such as naming the session.
fn main_turns(requests: &[Value]) -> Vec<Value> {
    requests
        .iter()
        .filter(|request| {
            request["tools"].is_array()
                && request["system"]
                    .to_string()
                    .contains("campaign-seat tools")
        })
        .cloned()
        .collect()
}

/// What `strace` saw the client's processes do that the check looks at.
struct Traced {
    /// Calls that reached into the owner's home, outside the table's data folder, or into
    /// the owner's runtime folder, connections to their sockets included.
    touched: Vec<String>,
    /// Connections beyond this machine.
    beyond: Vec<String>,
    /// Calls that reached the `cc-socks` folders in `/tmp` that every session of the
    /// owner's shares, listing one included.
    shared: Vec<String>,
    /// The paths of the sockets the client bound.
    bound: Vec<String>,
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
    };
    for line in text.lines() {
        // A line is "<pid> <call>(<arguments>) = <result>".
        let call = line
            .split_once(' ')
            .map_or(line, |(_, rest)| rest.trim_start())
            .split('(')
            .next()
            .unwrap_or_default();
        let quoted: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        if call == "connect"
            && ((line.contains("AF_INET,") && !line.contains("inet_addr(\"127.0.0.1\")"))
                || (line.contains("AF_INET6") && !line.contains("\"::1\"")))
        {
            traced.beyond.push(line.to_owned());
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
            traced.touched.push(line.to_owned());
        }
    }
    traced
}

/// A fake Anthropic Messages API on 127.0.0.1. It records each request. To a session
/// turn offered the seat's tools and holding no tool result yet, it answers with a call
/// to get_context; to anything else, with "ok".
fn fake_model(requests: Requests) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let requests = requests.clone();
            std::thread::spawn(move || {
                let _ = serve(stream, &requests);
            });
        }
    });
    port
}

fn serve(stream: TcpStream, requests: &Requests) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    loop {
        let mut start = String::new();
        if reader.read_line(&mut start)? == 0 {
            return Ok(());
        }
        let mut length = 0;
        loop {
            let mut header = String::new();
            reader.read_line(&mut header)?;
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        let request: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let path = start.split_whitespace().nth(1).unwrap_or("").to_owned();
        requests.lock().unwrap().push(request.clone());
        let (kind, reply) = if path.starts_with("/v1/messages/count_tokens") {
            ("application/json", json!({"input_tokens": 10}).to_string())
        } else if path.starts_with("/v1/messages") {
            answer(&request)
        } else {
            (
                "application/json",
                json!({"type": "error", "error": {"type": "not_found_error", "message": "no"}})
                    .to_string(),
            )
        };
        let status = if path.starts_with("/v1/messages") {
            "200 OK"
        } else {
            "404 Not Found"
        };
        write!(
            writer,
            "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n\r\n{reply}",
            reply.len()
        )?;
        writer.flush()?;
    }
}

/// The fake model's answer to one Messages request, streamed when it asks for a stream.
fn answer(request: &Value) -> (&'static str, String) {
    let model = request["model"].as_str().unwrap_or("claude");
    let offered = request["tools"].as_array().is_some_and(|tools| {
        tools
            .iter()
            .any(|tool| tool["name"] == "mcp__campaign-seat__get_context")
    });
    let calls = offered && !request["messages"].to_string().contains("tool_result");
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
