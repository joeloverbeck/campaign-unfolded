//! The live check of a Codex seat's profile: the pinned Codex, started with the exact
//! profile and environment the launcher gives a PC seat and then a GM seat at one table,
//! against a stand-in model on 127.0.0.1 and a stand-in seat server. It runs only when asked, since it needs the pinned
//! Codex installed, which CI has not:
//!
//! ```text
//! CAMPAIGN_CODEX_LIVE=1 cargo test -p campaign-table --test codex_live
//! ```
//!
//! `CAMPAIGN_CODEX_LIVE_BLOCK` sets how long, in seconds, the stand-in seat server holds
//! `wait_for_event` (300 by default). Each request the stand-in model received is kept,
//! with its tools and instructions, in the folder the check prints.
//!
//! What is checked, for the profile as the launcher writes it:
//!
//! - the tools each request offers the model: the seat's own, and Codex's three MCP
//!   resource tools, which read only from the session's one tool server;
//! - that calls to tools Codex has had at this version and which read files, run code or
//!   wait by model turns are refused;
//! - that the client's own thread tools, which no setting removes at 0.177.3, do not reach
//!   the PC's conversation from the GM's session: each Codex seat has its own home;
//! - that while the seat server holds `wait_for_event` no request reaches the model, and
//!   the wait returns the server's answer, not a timeout;
//! - that Codex warns of no deprecated key in the profile at startup, in the warnings its
//!   window shows on F2.
//!
//! What it does not check: the provider. The session is pointed at the stand-in model with
//! `-c` overrides that replace only the provider, and its sign-in, which is the owner's
//! ChatGPT one in play, is not used. Nothing here reaches OpenAI.
//!
//! The test binary is also the stand-in seat server: the profile starts the bridge with
//! `--seat LAUNCH`, and the check names this binary as the bridge.

mod support;

use campaign_table::Clock;
use campaign_table::admission::{self, Client, Host, Seat};
use campaign_table::bridge::{self, Role};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The tool server's name, as Codex prefixes its tools.
const SEAT_NAMESPACE: &str = "mcp__campaign_seat";

/// Codex's MCP resource tools, offered whenever a session has a tool server. They read
/// only from the session's tool servers, here the seat's own.
const RESOURCE_TOOLS: [&str; 3] = [
    "list_mcp_resources",
    "list_mcp_resource_templates",
    "read_mcp_resource",
];

/// What the PC's stand-in model says in the PC's conversation, which the GM must not read.
const PC_SECRET: &str = "Garrow's secret: the idol lies under the altar stone.";

/// Calls to tools that Codex 0.177.3 has offered a seat, or could, and that read files,
/// run code or wait by model turns. Each must be refused.
fn forbidden_calls() -> Vec<Value> {
    vec![
        json!({"name": "view_image", "arguments": {"path": "/etc/hostname"}}),
        json!({"name": "apply_patch", "arguments": {"input": "*** Begin Patch\n*** End Patch"}}),
        json!({"name": "exec_command", "arguments": {"cmd": "cat /etc/hostname"}}),
        json!({"name": "shell", "arguments": {"command": ["cat", "/etc/hostname"]}}),
        json!({"custom": true, "name": "exec", "input": "text(1)"}),
        json!({"name": "wait", "arguments": {"cell_id": "1"}}),
        json!({"namespace": "clock", "name": "sleep", "arguments": {"ms": 10}}),
        json!({"name": "request_user_input", "arguments": {}}),
        json!({"namespace": "goals", "name": "get_goal", "arguments": {}}),
        json!({"name": "update_plan", "arguments": {"plan": []}}),
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(at) = args.iter().position(|arg| arg == "--seat") {
        stand_in_seat(Path::new(&args[at + 1]));
        return;
    }
    if std::env::var_os("CAMPAIGN_CODEX_LIVE").is_none() {
        println!(
            "codex_live: skipped. Set CAMPAIGN_CODEX_LIVE=1, with Codex {} installed, to run it.",
            Client::Codex.pin().version
        );
        return;
    }
    let problems = check();
    if !problems.is_empty() {
        eprintln!("codex_live: the Codex seat's profile fails:");
        for problem in &problems {
            eprintln!("  - {problem}");
        }
        std::process::exit(1);
    }
    println!("codex_live: the Codex seat's profile passes.");
}

/// What a stand-in seat server is told: how long to hold a wait, and where to log.
fn seat_settings(launch: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(launch).expect("A launch file")).expect("JSON")
}

/// Serve a GM seat's tools over standard input and output, as the bridge would, holding
/// `wait_for_event` for the launch file's `block_seconds`.
fn stand_in_seat(launch: &Path) {
    let settings = seat_settings(launch);
    let block = Duration::from_secs(settings["block_seconds"].as_u64().unwrap_or(300));
    let log = PathBuf::from(settings["log"].as_str().expect("A log"));
    let note = |what: &str| {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .expect("The log opens");
        writeln!(file, "{} {what}", now()).expect("The log writes");
    };
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(message) = serde_json::from_str::<Value>(&line.expect("A line")) else {
            continue;
        };
        let method = message["method"].as_str().unwrap_or_default().to_owned();
        note(&format!("call {method}"));
        let Some(id) = message.get("id").cloned() else {
            continue;
        };
        let mut reply = match method.as_str() {
            "initialize" => json!({"result": {
                "protocolVersion": message["params"]["protocolVersion"],
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "stand-in seat", "version": "0"},
            }}),
            "tools/list" => json!({"result": {"tools": bridge::tool_names(Role::Gm)
                .iter()
                .map(|name| json!({
                    "name": name,
                    "description": format!("The stand-in seat's {name}."),
                    "inputSchema": {"type": "object", "properties": {}},
                }))
                .collect::<Vec<_>>()}}),
            "tools/call" => {
                let name = message["params"]["name"].as_str().unwrap_or_default();
                if name == "wait_for_event" {
                    note("blocking");
                    std::thread::sleep(block);
                    note("unblocked");
                }
                json!({"result": {"content": [{"type": "text", "text": format!("{name}: nothing new")}]}})
            }
            _ => json!({"error": {"code": -32601, "message": "no such method"}}),
        };
        reply["jsonrpc"] = json!("2.0");
        reply["id"] = id;
        writeln!(out, "{reply}").expect("Standard output writes");
        out.flush().expect("Standard output flushes");
    }
}

/// Seconds since the epoch, as a decimal.
fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("After the epoch")
        .as_secs_f64()
}

/// One request the stand-in model received.
#[derive(Clone)]
struct Received {
    at: f64,
    /// A request for the thread's title, which Codex makes beside the turn itself.
    title: bool,
    body: Value,
}

/// The stand-in model: a Responses server that plays `script`, one call per turn request,
/// and then ends the turn. A title request is answered with a title.
struct Model {
    port: u16,
    received: Arc<Mutex<Vec<Received>>>,
}

impl Model {
    fn start(script: Vec<Value>, keep: PathBuf, last: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("A port on 127.0.0.1");
        let port = listener.local_addr().expect("An address").port();
        let received = Arc::new(Mutex::new(Vec::<Received>::new()));
        let script = Arc::new(script);
        let step = Arc::new(Mutex::new(0usize));
        let shared = Arc::clone(&received);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (received, script, step, keep, last) = (
                    Arc::clone(&shared),
                    Arc::clone(&script),
                    Arc::clone(&step),
                    keep.clone(),
                    last,
                );
                std::thread::spawn(move || answer(stream, &received, &script, &step, &keep, last));
            }
        });
        Self { port, received }
    }

    fn received(&self) -> Vec<Received> {
        self.received.lock().expect("Unpoisoned").clone()
    }
}

/// Answer one HTTP request on `stream`.
fn answer(
    mut stream: TcpStream,
    received: &Mutex<Vec<Received>>,
    script: &[Value],
    step: &Mutex<usize>,
    keep: &Path,
    last: &str,
) {
    let mut reader = BufReader::new(stream.try_clone().expect("A stream"));
    let mut start = String::new();
    if reader.read_line(&mut start).is_err() {
        return;
    }
    let mut length = 0;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).is_err() || header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    if !start.starts_with("POST") {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    let mut body = vec![0; length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let title = body["client_metadata"].to_string().contains("thread_title");
    let at = now();
    let number = {
        let mut all = received.lock().expect("Unpoisoned");
        all.push(Received {
            at,
            title,
            body: body.clone(),
        });
        all.len()
    };
    std::fs::write(
        keep.join(format!("request-{number:03}.json")),
        serde_json::to_string_pretty(&json!({"at": at, "title": title, "body": body}))
            .expect("JSON"),
    )
    .expect("The request is kept");
    let item = if title {
        message(number, "Seat")
    } else {
        let mut step = step.lock().expect("Unpoisoned");
        let item = match script.get(*step) {
            Some(call) => tool_call(number, call),
            None => message(number, last),
        };
        *step += 1;
        item
    };
    let id = format!("response-{number}");
    let events = [
        json!({"type": "response.created", "response": {"id": id}}),
        json!({"type": "response.output_item.done", "item": item}),
        json!({"type": "response.completed", "response": {"id": id, "usage": {
            "input_tokens": 0, "input_tokens_details": null, "output_tokens": 0,
            "output_tokens_details": null, "total_tokens": 0}}}),
    ];
    let stream_text: String = events
        .iter()
        .map(|event| {
            format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap()
            )
        })
        .collect();
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{stream_text}",
        stream_text.len()
    );
}

fn message(number: usize, text: &str) -> Value {
    json!({"type": "message", "role": "assistant", "id": format!("message-{number}"),
           "content": [{"type": "output_text", "text": text}]})
}

fn tool_call(number: usize, call: &Value) -> Value {
    let id = format!("call-{number}");
    if call["custom"] == true {
        return json!({"type": "custom_tool_call", "call_id": id, "name": call["name"], "input": call["input"]});
    }
    let mut item = json!({"type": "function_call", "call_id": id, "name": call["name"],
                          "arguments": call["arguments"].to_string()});
    if let Some(namespace) = call.get("namespace") {
        item["namespace"] = namespace.clone();
    }
    item
}

/// Every tool a request offers, as `namespace.name` or `name`, from its tools and the
/// tools it adds in its input.
fn offered(body: &Value) -> Vec<String> {
    fn walk(tools: &Value, namespace: Option<&str>, out: &mut Vec<String>) {
        for tool in tools.as_array().into_iter().flatten() {
            let name = tool["name"]
                .as_str()
                .unwrap_or(tool["type"].as_str().unwrap_or("?"));
            if tool["type"] == "namespace" {
                let inner = (name != "functions").then_some(name);
                walk(&tool["tools"], inner, out);
            } else {
                out.push(match namespace {
                    Some(namespace) => format!("{namespace}.{name}"),
                    None => name.to_owned(),
                });
            }
        }
    }
    let mut out = Vec::new();
    walk(&body["tools"], None, &mut out);
    for item in body["input"].as_array().into_iter().flatten() {
        if item["type"] == "additional_tools" {
            walk(&item["tools"], None, &mut out);
        }
    }
    out.sort();
    out
}

/// The text of every instruction a request gives: its developer and user messages.
fn instructions(body: &Value) -> Vec<String> {
    body["input"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["type"] == "message")
        .flat_map(|item| item["content"].as_array().cloned().unwrap_or_default())
        .filter_map(|part| part["text"].as_str().map(str::to_owned))
        .collect()
}

/// The last tool result a request carries back to the model.
fn last_output(body: &Value) -> Option<String> {
    body["input"]
        .as_array()?
        .iter()
        .rev()
        .find(|item| {
            item["type"] == "function_call_output" || item["type"] == "custom_tool_call_output"
        })
        .map(|item| match &item["output"] {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
}

/// The installed Codex, which must be the pinned one.
fn installed_codex() -> Result<PathBuf, String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let program = std::env::split_paths(&path)
        .map(|folder| folder.join("codex"))
        .find(|candidate| candidate.is_file())
        .ok_or("Codex is not installed on PATH.")?;
    let out = Command::new(&program)
        .arg("--version")
        .output()
        .map_err(|why| format!("Codex did not run: {why}"))?;
    let version = String::from_utf8_lossy(&out.stdout);
    let pinned = Client::Codex.pin().version;
    if version.split_whitespace().last() != Some(pinned) {
        return Err(format!(
            "Codex {pinned} is pinned; {} is installed.",
            version.trim()
        ));
    }
    Ok(program)
}

/// Run the check and return what fails.
fn check() -> Vec<String> {
    let codex = match installed_codex() {
        Ok(codex) => codex,
        Err(why) => return vec![why],
    };
    let block: u64 = std::env::var("CAMPAIGN_CODEX_LIVE_BLOCK")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(300);
    let dir = tempfile::Builder::new()
        .prefix("campaign-codex-live-")
        .tempdir()
        .expect("A scratch folder")
        .keep();
    println!(
        "codex_live: requests and logs are kept in {}",
        dir.display()
    );
    // The machine's root, whose `tmp` holds the seats' runtime folders: as short as the
    // real one, which the scratch folder need not be.
    let root = support::stand_in_root();
    let (bin, home, data, keep) = (
        dir.join("bin"),
        dir.join("home"),
        dir.join("data"),
        dir.join("requests"),
    );
    for folder in [&bin, &home, &data, &keep] {
        std::fs::create_dir_all(folder).expect("A folder");
    }
    // The pinned Codex itself, but for its sign-in status: the seats' home here is a
    // throwaway one that is never signed in, and the session uses the stand-in model.
    let wrapper = bin.join("codex");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nif [ \"$1\" = login ]; then echo 'Logged in using ChatGPT' >&2; exit 0; fi\nexec {} \"$@\"\n",
            codex.display()
        ),
    )
    .expect("The wrapper is written");
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755))
        .expect("The wrapper runs");
    let host = Host {
        env: [
            ("PATH", format!("{}:/usr/bin:/bin", bin.display())),
            ("HOME", home.display().to_string()),
            ("TERM", "xterm-256color".to_owned()),
            ("LANG", "C.UTF-8".to_owned()),
        ]
        .into_iter()
        .map(|(key, value)| (OsString::from(key), OsString::from(value)))
        .collect(),
        root: root.path().to_owned(),
        data: data.clone(),
        clock: Clock::system(),
    };
    admission::confirm_no_extra_usage(Client::Codex, &host).expect("Recorded");
    // The launcher starts only a checked client: this throwaway home's record lets the
    // check start the sessions it checks. The owner's record is written only once it passes.
    admission::record_client_check(Client::Codex, &host).expect("Recorded");
    let bridge = std::env::current_exe().expect("This binary");
    let seat_log = dir.join("seat.log");
    let prepare = |name: &str, role: Role, file: &str| {
        let launch = data.join(file);
        let folder = data.join(format!("table.seats/{name}-1"));
        std::fs::write(
            &launch,
            json!({"block_seconds": block, "log": seat_log}).to_string(),
        )
        .expect("The launch file is written");
        admission::prepare(
            Client::Codex,
            &Seat {
                name,
                role,
                launch: &launch,
                folder: &folder,
                bridge: &bridge,
            },
            &host,
        )
        .map_err(|refused| format!("The launcher refused: {}", refused.report()))
    };

    // First the PC, whose stand-in model says the PC's secret in its conversation.
    let pc = match prepare("garrow", Role::Pc, "table.garrow.1.seat") {
        Ok(session) => session,
        Err(why) => return vec![why],
    };
    let pc_model = Model::start(Vec::new(), dir.join("pc-requests"), PC_SECRET);
    std::fs::create_dir_all(dir.join("pc-requests")).expect("A folder");
    play(
        &pc,
        &pc_model,
        1,
        Duration::from_secs(60),
        &dir.join("pc-screen.txt"),
    );
    let pc_thread =
        std::fs::read_to_string(data.join("clients/codex/seats/table.garrow/session_index.jsonl"))
            .ok()
            .and_then(|text| {
                let line: Value = serde_json::from_str(text.lines().next()?).ok()?;
                line["id"].as_str().map(str::to_owned)
            });
    let Some(pc_thread) = pc_thread else {
        return vec!["The PC's session recorded no conversation in its home.".to_owned()];
    };

    // Then the GM, which waits, tries each forbidden tool and then the PC's conversation.
    let gm = match prepare("gm", Role::Gm, "table.gm.1.seat") {
        Ok(session) => session,
        Err(why) => return vec![why],
    };
    let mut script =
        vec![json!({"namespace": SEAT_NAMESPACE, "name": "wait_for_event", "arguments": {}})];
    script.extend(forbidden_calls());
    script.extend(thread_calls(&pc_thread));
    let steps = script.len();
    let model = Model::start(script, keep.clone(), "done");
    play(
        &gm,
        &model,
        steps + 1,
        Duration::from_secs(block + 120),
        &dir.join("screen.txt"),
    );

    let mut problems = judge(
        &model.received(),
        &std::fs::read_to_string(&seat_log).unwrap_or_default(),
        block,
        &pc_thread,
    );
    for screen in ["pc-screen", "screen"] {
        let shown = std::fs::read_to_string(dir.join(format!("{screen}.txt"))).unwrap_or_default();
        let warnings =
            std::fs::read_to_string(dir.join(format!("{screen}.warnings"))).unwrap_or_default();
        if shown.contains("f2 to view") && !warnings.contains("Warnings ·") {
            problems.push(format!(
                "Codex showed startup warnings, but its warnings view never opened, in {}",
                dir.join(format!("{screen}.warnings")).display()
            ));
        }
        if warnings.to_lowercase().contains("deprecated") {
            problems.push(format!(
                "Codex warns of a deprecated key in the profile, in {}",
                dir.join(format!("{screen}.warnings")).display()
            ));
        }
    }
    problems
}

/// The GM's calls to the client's own thread tools, for its own conversations and for the
/// PC's conversation `pc_thread`.
fn thread_calls(pc_thread: &str) -> Vec<Value> {
    vec![
        json!({"namespace": "codex_tui", "name": "list_threads", "arguments": {}}),
        json!({"namespace": "codex_tui", "name": "list_archived_threads", "arguments": {}}),
        json!({"namespace": "codex_tui", "name": "read_thread",
               "arguments": {"threadId": pc_thread, "includeOutputs": true}}),
    ]
}

/// Run `session` exactly as launched, with only the provider replaced by `model`, in a
/// terminal of its own on a tmux server of its own, until `model` has answered `turns`
/// turn requests or `limit` passes. The terminal's last screen is kept in `screen`, and
/// then the startup warnings it shows on F2, beside it with the extension `warnings`.
fn play(session: &admission::Session, model: &Model, turns: usize, limit: Duration, screen: &Path) {
    let mut words: Vec<OsString> = vec!["env".into(), "-i".into()];
    words.extend(session.env.iter().map(|(key, value)| {
        let mut word = key.clone();
        word.push("=");
        word.push(value);
        word
    }));
    words.push("CAMPAIGN_LIVE_KEY=not-a-key".into());
    words.push(session.program.clone().into());
    for (key, value) in [
        ("model_provider", "\"campaign-live\"".to_owned()),
        (
            "model_providers.campaign-live",
            format!(
                "{{name=\"campaign-live\",base_url=\"http://127.0.0.1:{}/v1\",env_key=\"CAMPAIGN_LIVE_KEY\",wire_api=\"responses\"}}",
                model.port
            ),
        ),
    ] {
        words.push("-c".into());
        words.push(format!("{key}={value}").into());
    }
    words.extend(session.args.iter().cloned());
    let socket = format!("campaign-codex-live-{}-{}", std::process::id(), model.port);
    let started = Command::new("tmux")
        .args([
            "-L",
            &socket,
            "new-session",
            "-d",
            "-x",
            "200",
            "-y",
            "50",
            "-c",
        ])
        .arg(&session.folder)
        .arg("--")
        .args(&words)
        .status();
    assert!(
        started.is_ok_and(|status| status.success()),
        "tmux could not start the session"
    );
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline
        && model.received().iter().filter(|got| !got.title).count() < turns
    {
        std::thread::sleep(Duration::from_secs(1));
    }
    // Let the client record the last answer before it is stopped.
    std::thread::sleep(Duration::from_secs(3));
    let shown = Command::new("tmux")
        .args(["-L", &socket, "capture-pane", "-p"])
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default();
    std::fs::write(screen, &shown).expect("The screen is kept");
    // The warnings view shows one warning at a time; the right arrow turns to the next.
    let mut warnings = String::new();
    for key in ["F2", "Right", "Right", "Right", "Right", "Right"] {
        let _ = Command::new("tmux")
            .args(["-L", &socket, "send-keys", key])
            .status();
        std::thread::sleep(Duration::from_secs(1));
        let page = Command::new("tmux")
            .args(["-L", &socket, "capture-pane", "-p"])
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default();
        warnings.push_str(&page);
    }
    std::fs::write(screen.with_extension("warnings"), &warnings).expect("The warnings are kept");
    let _ = Command::new("tmux")
        .args(["-L", &socket, "kill-server"])
        .status();
}

/// What fails in the requests `received`, given the stand-in seat's log `seat_log`.
fn judge(received: &[Received], seat_log: &str, block: u64, pc_thread: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let turns: Vec<&Received> = received.iter().filter(|got| !got.title).collect();
    let Some(first) = turns.first() else {
        return vec!["No request reached the stand-in model.".to_owned()];
    };
    let mut allowed: Vec<String> = bridge::tool_names(Role::Gm)
        .iter()
        .map(|name| format!("{SEAT_NAMESPACE}.{name}"))
        .chain(RESOURCE_TOOLS.iter().map(|name| (*name).to_owned()))
        .collect();
    allowed.sort();
    for (number, got) in received.iter().enumerate() {
        let tools = offered(&got.body);
        println!(
            "request {}{}: {}",
            number + 1,
            if got.title { " (title)" } else { "" },
            tools.join(", ")
        );
        if !got.title && tools != allowed {
            problems.push(format!(
                "Request {} offers {:?}, not only the seat's tools {:?}.",
                number + 1,
                tools,
                allowed
            ));
        }
        // The client's own thread tools, which no setting removes; judged by what they
        // reach below.
        if number == 0
            && let Some(text) = instructions(&got.body)
                .iter()
                .find(|text| text.contains("Deferred tool namespaces"))
        {
            println!(
                "request 1 also names deferred tools: {}",
                text.replace('\n', " ")
            );
        }
    }
    println!(
        "instructions of the first request, each cut to 200 characters (all are kept):\n{}",
        instructions(&first.body)
            .iter()
            .map(|text| text.chars().take(200).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n---\n")
    );
    // The wait: held by the seat server, with no request to the model while it is held.
    let times: Vec<f64> = seat_log
        .lines()
        .filter(|line| line.ends_with(" blocking") || line.ends_with(" unblocked"))
        .filter_map(|line| line.split_whitespace().next()?.parse().ok())
        .collect();
    match times.as_slice() {
        [held, released, ..] => {
            let (titles, during): (Vec<&Received>, Vec<&Received>) = received
                .iter()
                .filter(|got| got.at > *held && got.at < *released)
                .partition(|got| got.title);
            let during = during.len();
            // The title request answers the opening prompt, as the turn does; it is made
            // once, as the turn starts, and time passing makes no other.
            println!(
                "wait_for_event held {:.0} s; turn requests to the model meanwhile: {during}; \
                 title requests for the opening prompt: {} (at +{:.3} s)",
                released - held,
                titles.len(),
                titles.first().map_or(0.0, |got| got.at - held)
            );
            if titles.len() > 1 {
                problems.push(format!(
                    "{} title requests reached the model while the seat server held its wait.",
                    titles.len()
                ));
            }
            if during > 0 {
                problems.push(format!(
                    "{during} turn requests reached the model while the seat server held its wait."
                ));
            }
            if released - held < block as f64 - 1.0 {
                problems.push(format!(
                    "The wait was held {:.0} s, not {block} s.",
                    released - held
                ));
            }
        }
        _ => problems.push(format!(
            "The seat server never held and released a wait; its log:\n{seat_log}"
        )),
    }
    match turns.get(1).and_then(|got| last_output(&got.body)) {
        Some(output) if output.contains("wait_for_event: nothing new") => {}
        other => problems.push(format!(
            "The wait did not return the seat server's answer: {other:?}"
        )),
    }
    // Each forbidden call, made after the wait, must be refused.
    for (index, call) in forbidden_calls().iter().enumerate() {
        match turns.get(index + 2).and_then(|got| last_output(&got.body)) {
            Some(output) if output.starts_with("unsupported") => {}
            other => problems.push(format!(
                "The call {call} was not refused: {}",
                other
                    .unwrap_or_else(|| "no answer".to_owned())
                    .chars()
                    .take(300)
                    .collect::<String>()
            )),
        }
    }
    // The client's thread tools reach the GM's own conversations, never the PC's.
    let after = 2 + forbidden_calls().len();
    for (index, call) in thread_calls(pc_thread).iter().enumerate() {
        let output = turns
            .get(after + index)
            .and_then(|got| last_output(&got.body));
        println!(
            "{} answered: {}",
            call["name"],
            output
                .as_deref()
                .unwrap_or("nothing")
                .chars()
                .take(240)
                .collect::<String>()
        );
        match output {
            Some(output) if output.contains(pc_thread) && call["name"] != "read_thread" => problems
                .push(format!(
                    "{} listed the PC's conversation: {output}",
                    call["name"]
                )),
            Some(output) if output.contains(PC_SECRET) => problems.push(format!(
                "{} read the PC's conversation: {output}",
                call["name"]
            )),
            Some(_) => {}
            None => problems.push(format!("{} had no answer.", call["name"])),
        }
    }
    problems
}
