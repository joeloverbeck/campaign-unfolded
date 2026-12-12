//! What the live checks of a seat paused at a usage limit or a lost sign-in share: a
//! stand-in model server, a proxy that refuses every other connection and records what
//! was asked of it, the client's terminal, and the routes that would bill past the plan.
//! See the README's section on usage limits.

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Which way the stand-in model stops the seat's turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The provider's usage-limit answer.
    Limit,
    /// The provider refuses the sign-in, and refreshing it fails.
    SignIn,
}

impl Stop {
    pub const ALL: [Stop; 2] = [Stop::Limit, Stop::SignIn];

    pub fn name(self) -> &'static str {
        match self {
            Stop::Limit => "limit",
            Stop::SignIn => "sign-in",
        }
    }
}

/// One HTTP request the stand-in received.
#[derive(Clone, Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    /// Header names in lower case, with their values.
    pub headers: Vec<(String, String)>,
    /// The body as JSON, or `Null`.
    pub body: Value,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// The stand-in's answer to one request.
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub content_type: &'static str,
    pub body: String,
}

impl Reply {
    pub fn json(status: u16, body: &Value) -> Self {
        Self {
            status,
            headers: Vec::new(),
            content_type: "application/json",
            body: body.to_string(),
        }
    }

    pub fn with(mut self, headers: &[(&str, String)]) -> Self {
        self.headers.extend(
            headers
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone())),
        );
        self
    }
}

type Handler = dyn Fn(&Request) -> Reply + Send + Sync;

/// A stand-in model server on 127.0.0.1, answering each request with `handler` and
/// keeping every request it received.
pub struct StandIn {
    pub port: u16,
    pub received: Arc<Mutex<Vec<Request>>>,
}

impl StandIn {
    pub fn start(handler: impl Fn(&Request) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("A port on 127.0.0.1");
        let port = listener.local_addr().unwrap().port();
        let received: Arc<Mutex<Vec<Request>>> = Arc::default();
        let handler: Arc<Handler> = Arc::new(handler);
        let keeping = received.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (handler, keeping) = (handler.clone(), keeping.clone());
                std::thread::spawn(move || {
                    let _ = serve(stream, &*handler, &keeping);
                });
            }
        });
        Self { port, received }
    }

    pub fn received(&self) -> Vec<Request> {
        self.received.lock().unwrap().clone()
    }
}

/// Answer the requests on one connection, kept alive, until it closes.
fn serve(
    stream: TcpStream,
    handler: &Handler,
    received: &Mutex<Vec<Request>>,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    loop {
        let mut start = String::new();
        if reader.read_line(&mut start)? == 0 {
            return Ok(());
        }
        let mut headers = Vec::new();
        loop {
            let mut header = String::new();
            reader.read_line(&mut header)?;
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
            }
        }
        let length = headers
            .iter()
            .find(|(name, _)| name == "content-length")
            .and_then(|(_, value)| value.parse().ok())
            .unwrap_or(0);
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        let mut words = start.split_whitespace();
        let request = Request {
            method: words.next().unwrap_or_default().to_owned(),
            path: words.next().unwrap_or_default().to_owned(),
            headers,
            body: serde_json::from_slice(&body).unwrap_or(Value::Null),
        };
        received.lock().unwrap().push(request.clone());
        let reply = handler(&request);
        let mut head = format!(
            "HTTP/1.1 {} Stand-in\r\ncontent-type: {}\r\ncontent-length: {}\r\n",
            reply.status,
            reply.content_type,
            reply.body.len()
        );
        for (name, value) in &reply.headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        write!(writer, "{head}\r\n{}", reply.body)?;
        writer.flush()?;
    }
}

/// A proxy on 127.0.0.1 that refuses every request, as the client's `HTTPS_PROXY`: what
/// the client tried to reach anywhere but the stand-in shows here, and goes no further.
pub struct Guard {
    pub port: u16,
    refused: Arc<Mutex<Vec<String>>>,
}

impl Guard {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("A port on 127.0.0.1");
        let port = listener.local_addr().unwrap().port();
        let refused: Arc<Mutex<Vec<String>>> = Arc::default();
        let keeping = refused.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut line = String::new();
                if let Ok(reader) = stream.try_clone() {
                    let _ = BufReader::new(reader).read_line(&mut line);
                }
                keeping.lock().unwrap().push(line.trim().to_owned());
                let _ = stream.write_all(
                    b"HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                );
            }
        });
        Self { port, refused }
    }

    /// The hosts the client tried to reach through the proxy, each once, in order.
    pub fn hosts(&self) -> Vec<String> {
        let mut hosts: Vec<String> = Vec::new();
        for line in self.refused.lock().unwrap().iter() {
            let target = line.split_whitespace().nth(1).unwrap_or(line);
            let host = target
                .trim_start_matches("http://")
                .trim_start_matches("https://")
                .split('/')
                .next()
                .unwrap_or_default()
                .to_owned();
            if !hosts.contains(&host) {
                hosts.push(host);
            }
        }
        hosts
    }
}

/// The client's terminal: a window on a tmux server of the check's own, never the
/// owner's.
pub struct Terminal {
    socket: String,
}

impl Terminal {
    /// Start `program` with `args` in a terminal of its own, in `folder`, with `env` alone
    /// as its environment.
    pub fn start(
        name: &str,
        folder: &Path,
        program: &Path,
        args: &[&str],
        env: &[(String, String)],
    ) -> Self {
        let socket = format!("campaign-pause-{}-{name}", std::process::id());
        let mut words: Vec<String> = vec!["env".into(), "-i".into()];
        words.extend(env.iter().map(|(key, value)| format!("{key}={value}")));
        words.push(program.display().to_string());
        words.extend(args.iter().map(|arg| (*arg).to_owned()));
        let started = Command::new("tmux")
            .args([
                "-L",
                &socket,
                "-f",
                "/dev/null",
                "new-session",
                "-d",
                "-x",
                "160",
                "-y",
                "50",
                "-c",
            ])
            .arg(folder)
            .arg("--")
            .args(&words)
            .status();
        assert!(
            started.is_ok_and(|status| status.success()),
            "tmux could not start {}",
            program.display()
        );
        Self { socket }
    }

    fn tmux(&self, args: &[&str]) -> Option<String> {
        let out = Command::new("tmux")
            .args(["-L", &self.socket])
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// What the window shows now; empty once it has closed.
    pub fn screen(&self) -> String {
        self.tmux(&["capture-pane", "-p"]).unwrap_or_default()
    }

    /// Type `line` and then Enter, as the owner would.
    pub fn types(&self, line: &str) {
        self.tmux(&["send-keys", "-l", line]);
        std::thread::sleep(Duration::from_millis(500));
        self.tmux(&["send-keys", "Enter"]);
    }

    /// Press each of `keys`, as tmux names them, in turn.
    pub fn keys(&self, keys: &[&str]) {
        for key in keys {
            self.tmux(&["send-keys", key]);
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    /// Whether the window is still open: its program has not ended.
    pub fn open(&self) -> bool {
        self.tmux(&["list-panes"]).is_some()
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = Command::new("tmux")
            .args(["-L", &self.socket, "kill-server"])
            .stderr(std::process::Stdio::null())
            .status();
    }
}

/// Wait until `done`, for at most `patience`.
pub fn wait_for(patience: Duration, what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < patience, "Timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// What the owner's shell holds that no session may inherit: an API key for each
/// provider, which would bill past the plan, and the owner's displays.
pub const OWNERS_SHELL: [(&str, &str); 4] = [
    ("ANTHROPIC_API_KEY", "sk-ant-api03-owners-own-key"),
    ("OPENAI_API_KEY", "sk-proj-owners-own-key"),
    ("DISPLAY", ":0"),
    ("WAYLAND_DISPLAY", "wayland-0"),
];

/// Variables that would bill a session past its subscription or send it elsewhere.
pub const PAID_ROUTES: [&str; 12] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "AWS_BEARER_TOKEN_BEDROCK",
    "OPENAI_API_KEY",
    "OPENAI_BASE_URL",
    "CODEX_API_KEY",
    "AZURE_OPENAI_API_KEY",
];

/// What of the paid routes or the owner's shell the environment `env`, as `env` prints
/// it, holds.
pub fn routes_in_env(env: &str) -> Vec<String> {
    let mut found: Vec<String> = env
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| {
            PAID_ROUTES.contains(key) || OWNERS_SHELL.iter().any(|(owners, _)| owners == key)
        })
        .map(|(key, _)| key.to_owned())
        .collect();
    for (_, value) in OWNERS_SHELL {
        if value.len() > 4 && env.contains(value) {
            found.push(format!("the owner's {value}"));
        }
    }
    found
}

/// The files in `home` whose names end with one of `kinds`, or any file when `kinds` is
/// empty, that hold any of `words`, with the word: an API key, a key helper or the
/// owner's own keys in the seats' home.
pub fn words_in_home(home: &Path, kinds: &[&str], words: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![home.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path: PathBuf = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                folders.push(path);
            } else if kind.is_file()
                && (kinds.is_empty()
                    || kinds
                        .iter()
                        .any(|kind| path.to_string_lossy().ends_with(kind)))
                && let Ok(text) = std::fs::read(&path)
            {
                let text = String::from_utf8_lossy(&text);
                for word in words {
                    if text.contains(word) {
                        found.push(format!("{}: {word}", path.display()));
                    }
                }
            }
        }
    }
    found
}

/// The owner's environment in a check: `PATH` with the check's stand-ins first, the
/// stand-in owner's home and runtime folder, and [`OWNERS_SHELL`].
pub fn owners_env(bin: &Path, owner: &Path, run: &Path) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = [
        ("PATH", format!("{}:/usr/bin:/bin", bin.display())),
        ("HOME", owner.display().to_string()),
        ("USER", "owner".to_owned()),
        ("LANG", "C.UTF-8".to_owned()),
        ("TERM", "xterm-256color".to_owned()),
        ("XDG_RUNTIME_DIR", run.display().to_string()),
        (
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", run.join("bus").display()),
        ),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_owned(), value))
    .collect();
    env.extend(
        OWNERS_SHELL
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned())),
    );
    env
}

/// Run `campaign-table` with `args` in the owner's environment `env`; panic unless it
/// succeeds.
pub fn table_says(args: &[&str], env: &[(String, String)]) {
    let out = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
        .args(args)
        .env_clear()
        .envs(env.iter().map(|(key, value)| (key, value)))
        .output()
        .expect("campaign-table runs");
    assert!(
        out.status.success(),
        "campaign-table {args:?}: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The words a tool result carries: its text parts, or the text itself.
pub fn result_text(content: &Value) -> String {
    match content {
        Value::String(text) => match serde_json::from_str::<Value>(text) {
            Ok(parsed @ Value::Array(_)) => result_text(&parsed),
            _ => text.clone(),
        },
        Value::Array(parts) => parts
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(_) if content["content"].is_array() => result_text(&content["content"]),
        other => other.to_string(),
    }
}

/// Whether `line`, a `connect` call in `strace`'s log, connects beyond this machine.
pub fn beyond_this_machine(line: &str) -> bool {
    (line.contains("AF_INET,") && !line.contains("inet_addr(\"127.0.0.1\")"))
        || (line.contains("AF_INET6") && !line.contains("\"::1\""))
}

/// Whether `line`, a `connect` call in `strace`'s log, connects to an X11 display's socket
/// or a Wayland compositor's.
pub fn to_a_display(line: &str) -> bool {
    line.contains("AF_UNIX")
        && line.split('"').skip(1).step_by(2).any(|path| {
            path.contains("/tmp/.X11-unix/")
                || Path::new(path)
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("wayland-"))
        })
}

/// The `connect` calls in the `strace` log `log` that left this machine or reached a
/// display.
pub fn strayed(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains(" connect(") || line.starts_with("connect("))
        .filter(|line| beyond_this_machine(line) || to_a_display(line))
        .map(str::to_owned)
        .collect()
}
