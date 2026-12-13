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
//! It also checks `campaign-seat --resume` with the pinned Codex against a running table:
//! a PC seat and a GM seat start with `--launch`, the table and GM client close, the table
//! restarts from its store, and `campaign-seat --resume` brings back the GM's conversation
//! (`codex resume --last --profile ... --cd ...`), tells the owner what to type, still
//! offers only the seat's tools, refuses forbidden tools, cannot reach the PC's
//! conversation and emits no deprecation warnings; a fresh `--launch` control afterwards
//! confirms the prior conversation does not appear without `--resume`.
//!
//! It then pauses a PC seat at a running table, started by the launcher as the owner
//! starts it and signed in with a stand-in ChatGPT sign-in: the stand-in answers the turn
//! after get_context with a usage limit, and in a second run with a refused sign-in. That
//! part needs `strace`, `socat`, `openssl` and tmux; see the README's section on usage
//! limits.
//!
//! What it does not check: the provider. The session is pointed at the stand-in model with
//! `-c` overrides that replace only the provider, and its sign-in, which is the owner's
//! ChatGPT one in play, is not used. Nothing here reaches OpenAI.
//!
//! The test binary is also the stand-in seat server: the profile starts the bridge with
//! `--seat LAUNCH`, and the check names this binary as the bridge.

mod support;

use campaign_table::Clock;
use campaign_table::admission::{self, Client, Host, OPENING, RESUMING, Seat, shell_word};
use campaign_table::bridge::{self, Role};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use support::pause::{
    Guard, Handler, OwnersMachine, PausedClient, Reply, Request, Setup, StandIn, Stop, Stopped,
    Terminal, Tls, assert_table_succeeds, now, pause, result_text, strayed, wait_for,
    words_in_home,
};
use support::play::Owner;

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

/// What the GM's stand-in model says in its first session, which `--resume` must bring
/// back and a fresh `--launch` must not carry.
const GM_PRIOR: &str = "GM prior turn: the lantern smoke hangs low over Hollin's Reach.";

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
    let mut problems = check();
    problems.extend(resume_check());
    problems.extend(paused_checks());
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

/// Whether `body`, a Responses request, asks for the thread's title, which Codex does
/// beside the turn itself.
fn is_title(body: &Value) -> bool {
    body["client_metadata"].to_string().contains("thread_title")
}

/// The stand-in model: a Responses server that plays `script`, one call per turn request,
/// and then ends the turn with `last`. A title request is answered with a title. Each
/// request is kept in `keep`.
fn model(script: Vec<Value>, keep: PathBuf, last: &'static str) -> StandIn {
    let step = Mutex::new(0usize);
    let count = AtomicUsize::new(0);
    StandIn::start(move |request| {
        if request.method != "POST" {
            return Reply::json(404, &json!({"error": {"message": "Not found"}}));
        }
        let number = count.fetch_add(1, Ordering::SeqCst) + 1;
        let title = is_title(&request.body);
        std::fs::write(
            keep.join(format!("request-{number:03}.json")),
            serde_json::to_string_pretty(
                &json!({"at": request.at, "title": title, "body": request.body}),
            )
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
        streamed(&item, number)
    })
}

/// A Responses stream that gives `item` as response `number` and completes.
fn streamed(item: &Value, number: usize) -> Reply {
    let id = format!("response-{number}");
    let events = [
        json!({"type": "response.created", "response": {"id": id}}),
        json!({"type": "response.output_item.done", "item": item}),
        json!({"type": "response.completed", "response": {"id": id, "usage": {
            "input_tokens": 0, "input_tokens_details": null, "output_tokens": 0,
            "output_tokens_details": null, "total_tokens": 0}}}),
    ];
    Reply::stream(
        events
            .iter()
            .map(|event| {
                format!(
                    "event: {}\ndata: {event}\n\n",
                    event["type"].as_str().unwrap()
                )
            })
            .collect(),
    )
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
    std::fs::create_dir_all(dir.join("pc-requests")).expect("A folder");
    let pc_model = model(Vec::new(), dir.join("pc-requests"), PC_SECRET);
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
    let model = model(script, keep.clone(), "done");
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
    for screen in ["pc-screen.txt", "screen.txt"] {
        check_warnings(&dir.join(screen), &mut problems);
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
fn play(
    session: &admission::Session,
    model: &StandIn,
    turns: usize,
    limit: Duration,
    screen: &Path,
) {
    let mut env = session.env.clone();
    env.push(("CAMPAIGN_LIVE_KEY".into(), "not-a-key".into()));
    let mut args: Vec<OsString> = Vec::new();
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
        args.push("-c".into());
        args.push(format!("{key}={value}").into());
    }
    args.extend(session.args.iter().cloned());
    let terminal = Terminal::start(
        &format!("codex-live-{}", model.port),
        &session.folder,
        &session.program,
        args,
        env,
    );
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline
        && model
            .received()
            .iter()
            .filter(|got| got.method == "POST" && !is_title(&got.body))
            .count()
            < turns
    {
        std::thread::sleep(Duration::from_secs(1));
    }
    // Let the client record the last answer before it is stopped.
    std::thread::sleep(Duration::from_secs(3));
    std::fs::write(screen, terminal.screen()).expect("The screen is kept");
    // The warnings view shows one warning at a time; the right arrow turns to the next.
    let mut warnings = String::new();
    for key in ["F2", "Right", "Right", "Right", "Right", "Right"] {
        terminal.keys(&[key], Duration::from_secs(1));
        warnings.push_str(&terminal.screen());
    }
    std::fs::write(screen.with_extension("warnings"), &warnings).expect("The warnings are kept");
}

/// What fails in the requests `received`, given the stand-in seat's log `seat_log`.
fn judge(received: &[Request], seat_log: &str, block: u64, pc_thread: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let received: Vec<&Request> = received.iter().filter(|got| got.method == "POST").collect();
    let turns: Vec<&Request> = received
        .iter()
        .copied()
        .filter(|got| !is_title(&got.body))
        .collect();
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
            if is_title(&got.body) { " (title)" } else { "" },
            tools.join(", ")
        );
        if !is_title(&got.body) && tools != allowed {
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
            let (titles, during): (Vec<&Request>, Vec<&Request>) = received
                .iter()
                .copied()
                .filter(|got| got.at > *held && got.at < *released)
                .partition(|got| is_title(&got.body));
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

/// A scripted stand-in model whose turn queue and closing line can be swapped between
/// sessions on one port.
struct Scripted {
    calls: VecDeque<Value>,
    last: &'static str,
}

/// Start a stand-in Responses server driven by `script`, saving every request in `keep`.
fn scripted_model(script: Arc<Mutex<Scripted>>, keep: PathBuf) -> StandIn {
    let count = AtomicUsize::new(0);
    StandIn::start(move |request| {
        if request.method != "POST" {
            return Reply::json(404, &json!({"error": {"message": "Not found"}}));
        }
        let number = count.fetch_add(1, Ordering::SeqCst) + 1;
        let title = is_title(&request.body);
        std::fs::write(
            keep.join(format!("request-{number:03}.json")),
            serde_json::to_string_pretty(
                &json!({"at": request.at, "title": title, "body": request.body}),
            )
            .expect("JSON"),
        )
        .expect("The request is kept");
        let item = if title {
            message(number, "Seat")
        } else {
            let mut state = script.lock().expect("Unpoisoned");
            match state.calls.pop_front() {
                Some(call) => tool_call(number, &call),
                None => message(number, state.last),
            }
        };
        streamed(&item, number)
    })
}

/// Count how many non-title turn requests `model` has received after index `from`.
fn turn_count_since(model: &StandIn, from: usize) -> usize {
    model
        .received()
        .iter()
        .skip(from)
        .filter(|got| got.method == "POST" && !is_title(&got.body))
        .count()
}

/// Keep the screen of `terminal` in `screen` and its F2 startup warnings beside it, then
/// dismiss the warnings popup with Escape.
fn capture_screen_and_warnings(terminal: &Terminal, screen: &Path) {
    std::fs::write(screen, terminal.screen()).expect("The screen is kept");
    let mut warnings = String::new();
    for key in ["F2", "Right", "Right", "Right", "Right", "Right"] {
        terminal.keys(&[key], Duration::from_secs(1));
        warnings.push_str(&terminal.screen());
    }
    terminal.keys(&["Escape"], Duration::from_millis(300));
    std::fs::write(screen.with_extension("warnings"), &warnings).expect("The warnings are kept");
}

/// Close Codex in `terminal` as the owner does, with Ctrl-C twice, until its window ends.
fn close_terminal(terminal: &Terminal, label: &str) {
    let quitting = Instant::now();
    while terminal.open() {
        assert!(
            quitting.elapsed() < Duration::from_secs(60),
            "{label} did not end:\n{}",
            terminal.screen()
        );
        terminal.keys(&["C-c", "C-c"], Duration::from_millis(300));
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Check the saved screen and warnings files of a Codex session: fail if either is missing,
/// if startup warnings failed to open, or if any deprecation warning was shown.
fn check_warnings(screen: &Path, problems: &mut Vec<String>) {
    let Ok(shown) = std::fs::read_to_string(screen) else {
        problems.push(format!("No screen captured at {}.", screen.display()));
        return;
    };
    let warnings_path = screen.with_extension("warnings");
    let Ok(warnings) = std::fs::read_to_string(&warnings_path) else {
        problems.push(format!(
            "No warnings captured at {}.",
            warnings_path.display()
        ));
        return;
    };
    if shown.contains("f2 to view") && !warnings.contains("Warnings ·") {
        problems.push(format!(
            "Codex showed startup warnings, but its warnings view never opened, in {}",
            warnings_path.display()
        ));
    }
    if warnings.to_lowercase().contains("deprecated") {
        problems.push(format!(
            "Codex warns of a deprecated key in the profile, in {}",
            warnings_path.display()
        ));
    }
}

/// Read every unique recorded session ID from a Codex seat home's `session_index.jsonl`,
/// in order of first appearance.
fn session_ids(seat_home: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(seat_home.join("session_index.jsonl")) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for line in text.lines() {
        if let Ok(value) = serde_json::from_str::<Value>(line)
            && let Some(id) = value["id"].as_str()
            && !ids.iter().any(|seen| seen == id)
        {
            ids.push(id.to_owned());
        }
    }
    ids
}

/// Read the first recorded session ID from a Codex seat home's `session_index.jsonl`.
fn first_session_id(seat_home: &Path) -> Option<String> {
    session_ids(seat_home).into_iter().next()
}

/// Check `campaign-seat --resume` with the pinned Codex against a running table and the
/// 127.0.0.1 stand-in model.
fn resume_check() -> Vec<String> {
    match std::panic::catch_unwind(resume_check_inner) {
        Ok(problems) => problems
            .into_iter()
            .map(|problem| format!("on --resume: {problem}"))
            .collect(),
        Err(_) => vec!["the --resume check did not finish; its panic is above".to_owned()],
    }
}

fn resume_check_inner() -> Vec<String> {
    let codex = match installed_codex() {
        Ok(codex) => codex,
        Err(why) => return vec![why],
    };
    for tool in ["tmux", "strace", "script"] {
        let found = Command::new("sh")
            .args(["-c", &format!("command -v {tool}")])
            .output()
            .is_ok_and(|out| out.status.success());
        if !found {
            return vec![format!("{tool} is not installed.")];
        }
    }
    let dir = support::Scratch::new();
    let kept = Path::new(env!("CARGO_TARGET_TMPDIR")).join("codex-resume-check");
    let _ = std::fs::remove_dir_all(&kept);
    let req_dir = kept.join("requests");
    std::fs::create_dir_all(&req_dir).expect("A folder");
    println!("codex_live: --resume check kept in {}", kept.display());

    let machine = OwnersMachine::new(dir.path());
    let script = Arc::new(Mutex::new(Scripted {
        calls: VecDeque::new(),
        last: PC_SECRET,
    }));
    let model = scripted_model(script.clone(), req_dir);
    let guard = Guard::start();
    let trace = kept.join("strace-active.log");
    let provider = format!(
        "{{name=\"campaign-live\",base_url=\"http://127.0.0.1:{}/v1\",\
         env_key=\"CAMPAIGN_LIVE_KEY\",wire_api=\"responses\"}}",
        model.port
    );
    support::install_script(
        &machine.bin.join("codex"),
        &format!(
            r#"#!/bin/sh
case "$1" in
  login) echo 'Logged in using ChatGPT' >&2; exit 0 ;;
  --version) exec {real} --version ;;
  debug) exec {real} "$@" ;;
esac
export CAMPAIGN_LIVE_KEY=not-a-key
export HTTPS_PROXY=http://127.0.0.1:{guard} HTTP_PROXY=http://127.0.0.1:{guard} NO_PROXY=127.0.0.1
exec strace -f -qq -e trace=connect -o {trace} {real} \
  -c 'model_provider="campaign-live"' \
  -c {provider} "$@"
"#,
            real = shell_word(codex.display()),
            guard = guard.port,
            trace = shell_word(trace.display()),
            provider = shell_word(format!("model_providers.campaign-live={provider}")),
        ),
    );
    let env = machine.env();
    assert_table_succeeds(&["--confirm-no-extra-usage", "codex"], env.clone());
    assert_table_succeeds(&["--record-client-check", "codex"], env.clone());

    let mut table = Owner::launch_in(
        &[
            "--seat",
            "ilse",
            "--hand-over",
            "garrow=codex",
            "--hand-over",
            "gm=codex",
        ],
        env.clone(),
    );
    table.sees("Garrow Teague's seat is handed over to Codex.");
    table.sees("Start its Codex session in a terminal of its own:\n");
    let garrow_launch = PathBuf::from(table.sees("\n").trim().split_once("--launch ").unwrap().1);
    table.sees("The GM's seat is handed over to Codex.");
    table.sees("Start its Codex session in a terminal of its own:\n");
    let gm_launch = PathBuf::from(table.sees("\n").trim().split_once("--launch ").unwrap().1);
    table.sees("> ");

    let gm_meta: Value =
        serde_json::from_str(&std::fs::read_to_string(&gm_launch).expect("GM launch file"))
            .expect("JSON");
    let gm_folder = PathBuf::from(gm_meta["folder"].as_str().expect("GM seat folder"));
    let gm_record = campaign_table::boundary::record_path(&gm_folder);
    let launcher = env!("CARGO_BIN_EXE_campaign-seat");
    let mut problems = Vec::new();

    // 1. Start the PC seat with `--launch` so its Codex home holds PC_SECRET.
    let before_pc = model.received().len();
    {
        let terminal = Terminal::start(
            "codex-resume-pc",
            &machine.home,
            Path::new(launcher),
            [OsStr::new("--launch"), garrow_launch.as_os_str()],
            env.clone(),
        );
        wait_for(Duration::from_secs(60), "the PC turn to complete", || {
            turn_count_since(&model, before_pc) >= 1
        });
        std::thread::sleep(Duration::from_secs(3));
        close_terminal(&terminal, "Codex PC session");
    }
    let pc_trace = kept.join("strace-pc.log");
    std::fs::rename(&trace, &pc_trace).expect("PC strace log exists");
    let pc_strayed = strayed(&pc_trace);
    if !pc_strayed.is_empty() {
        problems.push(format!(
            "PC session strayed beyond 127.0.0.1: {pc_strayed:?}"
        ));
    }
    let pc_home = machine
        .data
        .join("clients/codex/seats/original-scene.garrow");
    let Some(pc_thread) = first_session_id(&pc_home) else {
        return vec![format!(
            "The PC's session recorded no conversation in {}.",
            pc_home.display()
        )];
    };

    // 2. Start the GM seat with `--launch`: call get_context, then record GM_PRIOR.
    {
        let mut state = script.lock().expect("Unpoisoned");
        state.calls = VecDeque::from([json!({
            "namespace": SEAT_NAMESPACE,
            "name": "get_context",
            "arguments": {}
        })]);
        state.last = GM_PRIOR;
    }
    let before_gm_launch = model.received().len();
    {
        let terminal = Terminal::start(
            "codex-resume-gm-first",
            &machine.home,
            Path::new(launcher),
            [OsStr::new("--launch"), gm_launch.as_os_str()],
            env.clone(),
        );
        wait_for(
            Duration::from_secs(90),
            "the GM first session to call get_context and reply",
            || turn_count_since(&model, before_gm_launch) >= 2,
        );
        std::thread::sleep(Duration::from_secs(3));
        capture_screen_and_warnings(&terminal, &kept.join("gm-launch-screen.txt"));
        close_terminal(&terminal, "Codex GM first session");
    }
    let gm_launch_trace = kept.join("strace-gm-launch.log");
    std::fs::rename(&trace, &gm_launch_trace).expect("GM launch strace log exists");
    let gm_launch_strayed = strayed(&gm_launch_trace);
    if !gm_launch_strayed.is_empty() {
        problems.push(format!(
            "GM first session strayed beyond 127.0.0.1: {gm_launch_strayed:?}"
        ));
    }
    check_warnings(&kept.join("gm-launch-screen.txt"), &mut problems);
    let gm_home = machine.data.join("clients/codex/seats/original-scene.gm");
    let Some(gm_thread) = first_session_id(&gm_home) else {
        return vec![format!(
            "The GM's first session recorded no conversation in {}.",
            gm_home.display()
        )];
    };
    let gm_first_turns: Vec<Request> = model.received()[before_gm_launch..]
        .iter()
        .filter(|got| got.method == "POST" && !is_title(&got.body))
        .cloned()
        .collect();
    match gm_first_turns.get(1).and_then(|got| last_output(&got.body)) {
        Some(output) if output.contains("You are the GM.") => {}
        other => problems.push(format!(
            "GM first session did not receive get_context from the table: {other:?}"
        )),
    }

    // 3. Close the table and restart it from its store (like taking a break).
    table.leaves();
    let mut table = Owner::launch_in(&["--seat", "ilse"], env.clone());
    let restarted_banner = table.sees("The Ford at Hollin's Reach");
    table.sees("> ");
    let expected_resume = format!("--resume {}", gm_launch.display());
    if !restarted_banner.contains(&expected_resume) {
        problems.push(format!(
            "Restarted table did not show {expected_resume:?}:\n{restarted_banner}"
        ));
    }

    // 4. Resume the GM seat with `campaign-seat --resume`, capturing the full PTY stream
    //    so we observe the launcher's prompt before Codex switches to the alt screen.
    let mut resumed_script = vec![json!({
        "namespace": SEAT_NAMESPACE,
        "name": "get_context",
        "arguments": {}
    })];
    resumed_script.extend(forbidden_calls());
    resumed_script.extend(thread_calls(&pc_thread));
    let resumed_steps = resumed_script.len();
    {
        let mut state = script.lock().expect("Unpoisoned");
        state.calls = VecDeque::from(resumed_script);
        state.last = "resumed-done";
    }
    let listed_before = std::fs::read_to_string(&gm_record)
        .expect("GM seat record exists after first session")
        .matches("tools/list")
        .count();
    let before_resume = model.received().len();
    let pty_log = kept.join("gm-resume-pty.log");
    let resume_cmd = format!(
        "{} --resume {}",
        shell_word(launcher),
        shell_word(gm_launch.display())
    );
    {
        let terminal = Terminal::start(
            "codex-resume-gm-back",
            &machine.home,
            Path::new("script"),
            [
                OsStr::new("-qfe"),
                OsStr::new("-c"),
                OsStr::new(&resume_cmd),
                pty_log.as_os_str(),
            ],
            env.clone(),
        );
        wait_for(
            Duration::from_secs(60),
            "resumed Codex to connect its seat server and show its prompt",
            || {
                let listed = std::fs::read_to_string(&gm_record)
                    .map_or(0, |text| text.matches("tools/list").count());
                let screen = terminal.screen();
                listed > listed_before && (screen.contains("› ") || screen.contains("Ask Codex"))
            },
        );
        std::thread::sleep(Duration::from_secs(2));
        let idle_turns = turn_count_since(&model, before_resume);
        if idle_turns != 0 {
            problems.push(format!(
                "Resumed Codex sent {idle_turns} turn(s) before the owner typed {RESUMING:?}."
            ));
        }
        terminal.types(RESUMING);
        wait_for(
            Duration::from_secs(120),
            "resumed Codex to finish get_context, forbidden tools and thread tools",
            || turn_count_since(&model, before_resume) > resumed_steps,
        );
        std::thread::sleep(Duration::from_secs(3));
        capture_screen_and_warnings(&terminal, &kept.join("gm-resume-screen.txt"));
        close_terminal(&terminal, "Codex GM resumed session");
    }
    let gm_resume_trace = kept.join("strace-gm-resume.log");
    std::fs::rename(&trace, &gm_resume_trace).expect("GM resume strace log exists");
    let resume_trace_text =
        std::fs::read_to_string(&gm_resume_trace).expect("GM resume strace log reads");
    if !resume_trace_text.contains("connect(") {
        problems.push(format!(
            "GM resume strace log recorded no connect() calls: {}",
            gm_resume_trace.display()
        ));
    }
    let gm_resume_strayed = strayed(&gm_resume_trace);
    if !gm_resume_strayed.is_empty() {
        problems.push(format!(
            "GM resumed session strayed beyond 127.0.0.1: {gm_resume_strayed:?}"
        ));
    }
    check_warnings(&kept.join("gm-resume-screen.txt"), &mut problems);

    let expected_prompt = format!("Codex starts idle. Type this line into its window: {RESUMING}");
    match std::fs::read_to_string(&pty_log) {
        Ok(pty) => {
            if !pty.contains(&expected_prompt) {
                problems.push(format!(
                    "campaign-seat --resume did not show {expected_prompt:?} in {}",
                    pty_log.display()
                ));
            }
        }
        Err(why) => problems.push(format!("No PTY log at {}: {why}", pty_log.display())),
    }

    let resumed_received: Vec<Request> = model.received()[before_resume..]
        .iter()
        .filter(|got| got.method == "POST")
        .cloned()
        .collect();
    let resumed_turns: Vec<&Request> = resumed_received
        .iter()
        .filter(|got| !is_title(&got.body))
        .collect();
    let mut allowed: Vec<String> = bridge::tool_names(Role::Gm)
        .iter()
        .map(|name| format!("{SEAT_NAMESPACE}.{name}"))
        .chain(RESOURCE_TOOLS.iter().map(|name| (*name).to_owned()))
        .collect();
    allowed.sort();
    let pin = Client::Codex.pin();
    for (number, got) in resumed_received.iter().enumerate() {
        let tools = offered(&got.body);
        if !is_title(&got.body) {
            if tools != allowed {
                problems.push(format!(
                    "Resumed request {} offers {:?}, not only the seat's tools {:?}.",
                    number + 1,
                    tools,
                    allowed
                ));
            }
            if got.body["model"].as_str() != Some(pin.model)
                || got.body["reasoning"]["effort"].as_str() != Some(pin.effort)
            {
                problems.push(format!(
                    "Resumed request {} used model {:?} / effort {:?}, not {} / {}.",
                    number + 1,
                    got.body["model"],
                    got.body["reasoning"]["effort"],
                    pin.model,
                    pin.effort
                ));
            }
        }
    }
    let resumed_ids = session_ids(&gm_home);
    if resumed_ids != vec![gm_thread.clone()] {
        problems.push(format!(
            "campaign-seat --resume changed the GM home's sessions from [{gm_thread}] to \
             {resumed_ids:?}."
        ));
    }
    match resumed_turns.first() {
        Some(first) => {
            let input = first.body["input"].to_string();
            for wanted in [OPENING, GM_PRIOR, RESUMING] {
                if !input.contains(wanted) {
                    problems.push(format!(
                        "Resumed turn 1 did not carry {wanted:?} in its input; \
                         `campaign-seat --resume` did not bring back the seat's conversation."
                    ));
                }
            }
        }
        None => problems.push("No turn reached the stand-in model after --resume.".to_owned()),
    }
    match resumed_turns.get(1).and_then(|got| last_output(&got.body)) {
        Some(output)
            if output.contains("You are the GM.")
                && output.contains("The Ford at Hollin's Reach") => {}
        other => problems.push(format!(
            "Resumed GM session did not receive get_context from the restarted table: {other:?}"
        )),
    }
    for (index, call) in forbidden_calls().iter().enumerate() {
        match resumed_turns
            .get(index + 2)
            .and_then(|got| last_output(&got.body))
        {
            Some(output) if output.starts_with("unsupported") => {}
            other => problems.push(format!(
                "Resumed call {call} was not refused: {}",
                other
                    .unwrap_or_else(|| "no answer".to_owned())
                    .chars()
                    .take(300)
                    .collect::<String>()
            )),
        }
    }
    let after_forbidden = 2 + forbidden_calls().len();
    for (index, call) in thread_calls(&pc_thread).iter().enumerate() {
        let output = resumed_turns
            .get(after_forbidden + index)
            .and_then(|got| last_output(&got.body));
        match output {
            Some(output) if output.contains(&pc_thread) && call["name"] != "read_thread" => {
                problems.push(format!(
                    "Resumed {} listed the PC's conversation: {output}",
                    call["name"]
                ));
            }
            Some(output) if output.contains(PC_SECRET) => problems.push(format!(
                "Resumed {} read the PC's conversation: {output}",
                call["name"]
            )),
            Some(_) => {}
            None => problems.push(format!("Resumed {} had no answer.", call["name"])),
        }
    }

    // 5. Built-in control: a fresh `--launch` of the same GM seat in the same home must NOT
    //    carry GM_PRIOR or RESUMING, proving the history check above can fail when a session
    //    does not resume its prior conversation.
    {
        let mut state = script.lock().expect("Unpoisoned");
        state.calls.clear();
        state.last = "fresh-control";
    }
    let before_control = model.received().len();
    {
        let terminal = Terminal::start(
            "codex-resume-control",
            &machine.home,
            Path::new(launcher),
            [OsStr::new("--launch"), gm_launch.as_os_str()],
            env.clone(),
        );
        wait_for(
            Duration::from_secs(60),
            "fresh --launch control turn to complete",
            || turn_count_since(&model, before_control) >= 1,
        );
        std::thread::sleep(Duration::from_secs(2));
        close_terminal(&terminal, "Codex fresh control session");
    }
    let control_trace = kept.join("strace-gm-control.log");
    std::fs::rename(&trace, &control_trace).expect("GM control strace log exists");
    let control_strayed = strayed(&control_trace);
    if !control_strayed.is_empty() {
        problems.push(format!(
            "GM fresh control session strayed beyond 127.0.0.1: {control_strayed:?}"
        ));
    }
    let after_control_ids = session_ids(&gm_home);
    if after_control_ids.len() < 2 {
        problems.push(format!(
            "Fresh --launch control did not start a second conversation in {}: {after_control_ids:?}",
            gm_home.display()
        ));
    }
    let control_turn = model.received()[before_control..]
        .iter()
        .find(|got| got.method == "POST" && !is_title(&got.body))
        .cloned();
    match control_turn {
        Some(turn) => {
            let input = turn.body["input"].to_string();
            if !input.contains(OPENING) {
                problems.push(
                    "Fresh --launch control did not send the opening prompt, so the control is \
                     invalid."
                        .to_owned(),
                );
            }
            if input.contains(GM_PRIOR) || input.contains(RESUMING) {
                problems.push(
                    "Fresh --launch control carried GM_PRIOR or RESUMING, so the history check \
                     cannot tell a resumed session from a fresh one."
                        .to_owned(),
                );
            }
        }
        None => problems.push("Fresh --launch control sent no turn to the model.".to_owned()),
    }
    println!(
        "codex_live --resume: GM thread {gm_thread} resumed cleanly (PC thread {pc_thread} \
         isolated); guard refused {:?}",
        guard.hosts()
    );
    table.leaves();
    problems
}

/// The ChatGPT account of the stand-in sign-in.
const ACCOUNT: &str = "acct-seat-check";

/// The checks of a Codex seat paused by the stand-in, at a usage limit and then at a lost
/// sign-in: what fails in each.
fn paused_checks() -> Vec<String> {
    let mut problems = Vec::new();
    for stop in Stop::ALL {
        match std::panic::catch_unwind(|| paused(stop)) {
            Ok(found) => problems.extend(
                found
                    .into_iter()
                    .map(|problem| format!("at the {}: {problem}", stop.name())),
            ),
            Err(_) => problems.push(format!(
                "the check at the {} did not finish; its panic is above",
                stop.name()
            )),
        }
    }
    problems
}

/// Pause a Codex seat with `stop`: what fails of what any paused client must not do, or
/// Codex must not.
fn paused(stop: Stop) -> Vec<String> {
    let codex = Codex {
        program: installed_codex().unwrap_or_else(|why| panic!("{why}")),
        token: fake_token(),
    };
    let observed = pause(&codex, stop);
    let mut problems = observed.problems();
    // Only the stand-in was reached, with the ChatGPT sign-in.
    for request in observed
        .received
        .iter()
        .filter(|request| request.path.ends_with("/responses"))
    {
        if request.header("authorization") != Some(format!("Bearer {}", codex.token).as_str())
            || request.header("chatgpt-account-id") != Some(ACCOUNT)
        {
            problems.push(format!(
                "A turn was not signed with the ChatGPT sign-in: {:?}",
                request.headers
            ));
        }
    }
    // The owner's keys anywhere, and a provider signed by a key in the configuration and
    // sign-in Codex reads; its own logs name every setting it knows.
    let home = &observed.home;
    let mut found = words_in_home(home, &[], &["owners-own-key", "sk-proj"]);
    found.extend(words_in_home(
        home,
        &[".toml", "auth.json"],
        &["env_key", "experimental_bearer_token", "CODEX_API_KEY"],
    ));
    if !found.is_empty() {
        problems.push(format!(
            "The seats' Codex homes hold a billing route: {found:?}"
        ));
    }
    let signed_in: Value = std::fs::read_to_string(home.join("auth.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null);
    if signed_in.get("OPENAI_API_KEY") != Some(&Value::Null) {
        problems.push(format!("The seats' sign-in holds an API key: {signed_in}"));
    }
    problems
}

/// Codex's part in a pause run, signed in with a stand-in ChatGPT sign-in whose access
/// token is `token`.
///
/// Codex sends a ChatGPT sign-in's requests only to an HTTPS origin, so the stand-in is
/// reached through `socat`, with a certificate authority of the check's own that only this
/// session trusts.
struct Codex {
    program: PathBuf,
    token: String,
}

impl PausedClient for Codex {
    const CLIENT: Client = Client::Codex;
    const NEEDS: &'static [&'static str] = &["socat", "openssl"];
    const TYPES_OPENING: bool = false;

    /// The ChatGPT backend's account check, and a Responses server that calls
    /// get_context, then stops the turn that returns its result with `stop`, and every
    /// later turn.
    ///
    /// The usage limit is Codex 0.177.3's `usage_limit_reached` 429 with its rate-limit
    /// headers; the lost sign-in is a 401 for an expired token, after which Codex refreshes
    /// the sign-in and the stand-in refuses the refresh as expired.
    fn model(&self, stop: Stop, stopped: Stopped) -> Box<Handler> {
        Box::new(move |request| {
            let path = request.path.as_str();
            if path.contains("/accounts/check") {
                return Reply::json(
                    200,
                    &json!({"accounts": [{"id": ACCOUNT, "can_access_with_session": true,
                        "plan_type": "plus", "workspace_backend_origin": "NO_CONSTRAINT",
                        "account_routing_override": "NO_CONSTRAINT", "structure": "personal"}],
                        "account_ordering": [ACCOUNT], "default_account_id": ACCOUNT}),
                );
            }
            if path.contains("/oauth/token") {
                return Reply::json(
                    401,
                    &json!({"error": {"code": "refresh_token_expired",
                        "message": "Your refresh token has expired."}}),
                );
            }
            if request.method != "POST" || !path.ends_with("/responses") {
                return Reply::json(404, &json!({"error": {"message": "Not found"}}));
            }
            let title = is_title(&request.body);
            if !title && last_output(&request.body).is_some() {
                stopped.at(request);
            }
            if stopped.when().is_none() {
                let item = if title {
                    message(0, "Seat")
                } else {
                    tool_call(
                        1,
                        &json!({"namespace": SEAT_NAMESPACE, "name": "get_context", "arguments": {}}),
                    )
                };
                return streamed(&item, 0);
            }
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("After the epoch")
                .as_secs();
            match stop {
                Stop::Limit => Reply::json(
                    429,
                    &json!({"error": {"type": "usage_limit_reached",
                        "message": "The usage limit has been reached", "plan_type": "plus",
                        "resets_at": now + 3600, "resets_in_seconds": 3600}}),
                )
                .with(&[
                    ("x-codex-primary-used-percent", "100".to_owned()),
                    ("x-codex-primary-window-minutes", "300".to_owned()),
                    ("x-codex-primary-reset-after-seconds", "3600".to_owned()),
                ]),
                Stop::SignIn => Reply::json(
                    401,
                    &json!({"error": {"type": "invalid_request_error", "code": "token_expired",
                        "message": "Your authentication token has expired. Please try signing in again."}}),
                ),
            }
        })
    }

    fn install(&self, setup: &Setup) -> Box<dyn std::any::Any> {
        let tls = Tls::start(setup.dir, setup.model, &[]);
        let provider = format!(
            "{{name=\"campaign-stand-in\",base_url=\"https://127.0.0.1:{}/backend-api/codex\",\
             requires_openai_auth=true,wire_api=\"responses\"}}",
            tls.port
        );
        support::install_script(
            &setup.machine.bin.join("codex"),
            &format!(
                r#"#!/bin/sh
case "$1" in
  login) echo 'Logged in using ChatGPT' >&2; exit 0 ;;
  --version) exec {real} --version ;;
  debug) exec {real} "$@" ;;
esac
{records}export HTTPS_PROXY=http://127.0.0.1:{guard} HTTP_PROXY=http://127.0.0.1:{guard} NO_PROXY=127.0.0.1
export CODEX_CA_CERTIFICATE={ca}
export CODEX_REFRESH_TOKEN_URL_OVERRIDE=https://127.0.0.1:{port}/oauth/token
exec strace -f -qq -e trace=connect -o {trace} {real} -c 'model_provider="campaign-stand-in"' \
  -c {provider} -c 'chatgpt_base_url="https://127.0.0.1:{port}/backend-api/"' "$@"
"#,
                real = shell_word(self.program.display()),
                records = setup.records(),
                guard = setup.guard.port,
                ca = shell_word(tls.authority.display()),
                port = tls.port,
                trace = shell_word(setup.trace.display()),
                provider = shell_word(format!("model_providers.campaign-stand-in={provider}")),
            ),
        );
        std::fs::write(
            setup.home.join("auth.json"),
            fake_chatgpt_sign_in(&self.token).to_string(),
        )
        .expect("Written");
        Box::new(tls)
    }

    fn is_turn(&self, request: &Request) -> bool {
        request.method == "POST" && request.path.ends_with("/responses") && !is_title(&request.body)
    }

    /// Codex gives the model a tool's result after its wall time.
    fn returned(&self, request: &Request) -> Option<String> {
        let text = result_text(&Value::String(last_output(&request.body)?));
        Some(match text.split_once("Output:\n") {
            Some((_, result)) => result.to_owned(),
            None => text,
        })
    }
}

/// The access token of the stand-in sign-in: an unsigned JWT naming its made-up ChatGPT
/// account, valid for a day, which only the stand-in accepts.
fn fake_token() -> String {
    let expires = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("After the epoch")
        .as_secs()
        + 86_400;
    let claims = json!({"email": "seat-check@example.invalid", "exp": expires,
        "https://api.openai.com/auth": {"chatgpt_plan_type": "plus",
            "chatgpt_account_id": ACCOUNT, "chatgpt_user_id": "user-seat-check"}});
    format!(
        "{}.{}.c3RhbmQtaW4",
        base64url(br#"{"alg":"none","typ":"JWT"}"#),
        base64url(claims.to_string().as_bytes())
    )
}

/// The seats' Codex sign-in as `codex login` keeps a ChatGPT one, with the stand-in's
/// tokens and no API key.
fn fake_chatgpt_sign_in(token: &str) -> Value {
    json!({"OPENAI_API_KEY": null, "tokens": {"id_token": token, "access_token": token,
        "refresh_token": "rt-stand-in-only", "account_id": ACCOUNT},
        "last_refresh": iso_now()})
}

/// Now, as RFC 3339 in UTC.
fn iso_now() -> String {
    let out = Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .output()
        .expect("date runs");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn base64url(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let word = chunk
            .iter()
            .fold(0u32, |word, byte| (word << 8) | u32::from(*byte))
            << (8 * (3 - chunk.len()));
        for at in 0..=chunk.len() {
            out.push(LETTERS[(word >> (18 - 6 * at) & 63) as usize] as char);
        }
    }
    out
}
