//! What the live checks of the pinned clients share: a stand-in model server, a proxy
//! that refuses every other connection and records what was asked of it, a TLS front for
//! the stand-in, the client's terminal, the stand-in owner's machine, and the run that
//! pauses a seat at a usage limit or a lost sign-in. See
//! "At a usage limit or after a lost sign-in" in
//! `docs/what-clients-do-at-a-seat.md`.
//!
//! The pause run is shared: [`pause`] drives it for a client and returns what it observed,
//! [`Observed::problems`] judges what every client must show, and each client's check
//! judges only its own part.

use super::play::{Agent, Owner};
use campaign_table::admission::{Client, OPENING};
use serde_json::{Value, json};
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Seconds since the epoch, as a decimal.
pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("After the epoch")
        .as_secs_f64()
}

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

/// When the stand-in model stopped the seat's turn: the time of the request it stopped,
/// once it has.
#[derive(Clone, Default)]
pub struct Stopped(Arc<AtomicU64>);

impl Stopped {
    /// The turn stops at `request`, unless it already has.
    pub fn at(&self, request: &Request) {
        let _ =
            self.0
                .compare_exchange(0, request.at.to_bits(), Ordering::SeqCst, Ordering::SeqCst);
    }

    /// The time of the request the turn stopped at, if it has.
    pub fn when(&self) -> Option<f64> {
        let bits = self.0.load(Ordering::SeqCst);
        (bits != 0).then(|| f64::from_bits(bits))
    }
}

/// One HTTP request the stand-in received.
#[derive(Clone, Debug)]
pub struct Request {
    /// When it arrived, in seconds since the epoch.
    pub at: f64,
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

    pub fn stream(body: String) -> Self {
        Self {
            status: 200,
            headers: Vec::new(),
            content_type: "text/event-stream",
            body,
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

pub type Handler = dyn Fn(&Request) -> Reply + Send + Sync;

/// A stand-in model server on 127.0.0.1, answering each request with `handler` and
/// keeping every request it received.
pub struct StandIn {
    pub port: u16,
    received: Arc<Mutex<Vec<Request>>>,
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
        let at = now();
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
            at,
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

/// A proxy on 127.0.0.1, as the client's `HTTPS_PROXY`. It refuses every request: what the
/// client tried to reach anywhere but the stand-in shows here, and goes no further. A host
/// given to [`Guard::tunnel`] alone is passed on, to the stand-in's TLS front.
pub struct Guard {
    pub port: u16,
    refused: Arc<Mutex<Vec<String>>>,
    tunnels: Arc<Mutex<Vec<(String, u16)>>>,
    tunneled: Arc<Mutex<Vec<String>>>,
}

impl Guard {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("A port on 127.0.0.1");
        let port = listener.local_addr().unwrap().port();
        let guard = Self {
            port,
            refused: Arc::default(),
            tunnels: Arc::default(),
            tunneled: Arc::default(),
        };
        let (refused, tunnels, tunneled) = (
            guard.refused.clone(),
            guard.tunnels.clone(),
            guard.tunneled.clone(),
        );
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (refused, tunnels, tunneled) =
                    (refused.clone(), tunnels.clone(), tunneled.clone());
                std::thread::spawn(move || {
                    let _ = guard_one(stream, &refused, &tunnels, &tunneled);
                });
            }
        });
        guard
    }

    /// Pass the client's connections to `target`, as `host:port`, on to 127.0.0.1:`port`.
    pub fn tunnel(&self, target: &str, port: u16) {
        self.tunnels.lock().unwrap().push((target.to_owned(), port));
    }

    /// The hosts the client tried to reach through the proxy and was refused, each once,
    /// in order.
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

    /// The targets the proxy passed on to the stand-in, once each connection.
    pub fn tunneled(&self) -> Vec<String> {
        self.tunneled.lock().unwrap().clone()
    }
}

/// Answer one connection to the guard: a tunnel to the stand-in for a target given to
/// [`Guard::tunnel`], a refusal for anything else.
fn guard_one(
    stream: TcpStream,
    refused: &Mutex<Vec<String>>,
    tunnels: &Mutex<Vec<(String, u16)>>,
    tunneled: &Mutex<Vec<String>>,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    let mut line = String::new();
    reader.read_line(&mut line)?;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
    }
    let line = line.trim().to_owned();
    let target = line
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let port = line
        .starts_with("CONNECT ")
        .then(|| {
            tunnels
                .lock()
                .unwrap()
                .iter()
                .find(|(tunnel, _)| *tunnel == target)
                .map(|(_, port)| *port)
        })
        .flatten();
    let Some(port) = port else {
        refused.lock().unwrap().push(line);
        return writer.write_all(
            b"HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
        );
    };
    tunneled.lock().unwrap().push(target);
    let mut upstream = TcpStream::connect(("127.0.0.1", port))?;
    writer.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
    let mut sending = upstream.try_clone()?;
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut reader, &mut sending);
        let _ = sending.shutdown(std::net::Shutdown::Write);
    });
    std::io::copy(&mut upstream, &mut writer)?;
    writer.shutdown(std::net::Shutdown::Write)
}

/// The stand-in's HTTPS front: `socat` on 127.0.0.1, with a certificate for that address
/// and the host names given, signed by an authority of the check's own.
pub struct Tls {
    pub port: u16,
    /// The authority's certificate, which the session alone trusts.
    pub authority: PathBuf,
    socat: std::process::Child,
}

impl Tls {
    /// Serve the plain stand-in on port `plain` over TLS, as 127.0.0.1 and `names`, from
    /// keys made in `dir`.
    pub fn start(dir: &Path, plain: u16, names: &[&str]) -> Self {
        let openssl = |args: &[&str]| {
            let out = Command::new("openssl")
                .args(args)
                .current_dir(dir)
                .output()
                .expect("openssl runs");
            assert!(
                out.status.success(),
                "openssl {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        openssl(&[
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            "ca.key",
            "-out",
            "ca.pem",
            "-days",
            "1",
            "-subj",
            "/CN=campaign-stand-in-ca",
            "-addext",
            "basicConstraints=critical,CA:TRUE",
            "-addext",
            "keyUsage=critical,keyCertSign",
        ]);
        openssl(&[
            "req",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            "server.key",
            "-out",
            "server.csr",
            "-subj",
            "/CN=127.0.0.1",
        ]);
        let alt: Vec<String> = std::iter::once("IP:127.0.0.1".to_owned())
            .chain(names.iter().map(|name| format!("DNS:{name}")))
            .collect();
        std::fs::write(
            dir.join("server.ext"),
            format!(
                "subjectAltName={}\nbasicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\n",
                alt.join(",")
            ),
        )
        .expect("Written");
        openssl(&[
            "x509",
            "-req",
            "-in",
            "server.csr",
            "-CA",
            "ca.pem",
            "-CAkey",
            "ca.key",
            "-CAcreateserial",
            "-out",
            "server.pem",
            "-days",
            "1",
            "-extfile",
            "server.ext",
        ]);
        let both = [
            std::fs::read(dir.join("server.pem")).unwrap(),
            std::fs::read(dir.join("server.key")).unwrap(),
        ]
        .concat();
        std::fs::write(dir.join("server.both"), both).expect("Written");
        let port = TcpListener::bind("127.0.0.1:0")
            .expect("A port")
            .local_addr()
            .unwrap()
            .port();
        let socat = Command::new("socat")
            .arg(format!(
                "OPENSSL-LISTEN:{port},bind=127.0.0.1,reuseaddr,fork,cert={},verify=0",
                dir.join("server.both").display()
            ))
            .arg(format!("TCP:127.0.0.1:{plain}"))
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("socat starts");
        wait_for(Duration::from_secs(10), "socat to listen", || {
            TcpStream::connect(("127.0.0.1", port)).is_ok()
        });
        Self {
            port,
            authority: dir.join("ca.pem"),
            socat,
        }
    }
}

impl Drop for Tls {
    fn drop(&mut self) {
        let _ = self.socat.kill();
        let _ = self.socat.wait();
    }
}

/// The client's terminal: a window on a tmux server of the check's own, never the
/// owner's.
pub struct Terminal {
    /// The server's name, as `tmux -L` takes it.
    socket: String,
    /// Where the server listens, as tmux said when it started.
    socket_file: PathBuf,
}

impl Terminal {
    /// Start `program` with `args` in a terminal of its own, in `folder`, with `env` alone
    /// as its environment.
    pub fn start<K, V, A>(
        name: &str,
        folder: &Path,
        program: &Path,
        args: impl IntoIterator<Item = A>,
        env: impl IntoIterator<Item = (K, V)>,
    ) -> Self
    where
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
        A: AsRef<OsStr>,
    {
        let socket = format!("campaign-check-{}-{name}", std::process::id());
        let mut words: Vec<std::ffi::OsString> = vec!["env".into(), "-i".into()];
        words.extend(env.into_iter().map(|(key, value)| {
            let mut word = key.as_ref().to_owned();
            word.push("=");
            word.push(value);
            word
        }));
        words.push(program.into());
        words.extend(args.into_iter().map(|arg| arg.as_ref().to_owned()));
        // tmux says where the server listens as it starts it: once the program has ended, so
        // has the server, and it could not be asked.
        let started = Command::new("tmux")
            .args([
                "-L",
                &socket,
                "-f",
                "/dev/null",
                "new-session",
                "-d",
                "-P",
                "-F",
                "#{socket_path}",
                "-x",
                "200",
                "-y",
                "50",
                "-c",
            ])
            .arg(folder)
            .arg("--")
            .args(&words)
            .stderr(std::process::Stdio::inherit())
            .output();
        let Some(started) = started.ok().filter(|out| out.status.success()) else {
            panic!("tmux could not start {}", program.display());
        };
        Self {
            socket,
            socket_file: String::from_utf8_lossy(&started.stdout).trim_end().into(),
        }
    }

    /// The file of the server's socket.
    pub fn socket_file(&self) -> &Path {
        &self.socket_file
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

    /// Press each of `keys`, as tmux names them, in turn, `pause` apart.
    pub fn keys(&self, keys: &[&str], pause: Duration) {
        for key in keys {
            self.tmux(&["send-keys", key]);
            std::thread::sleep(pause);
        }
    }

    /// Whether the window is still open: its program has not ended.
    pub fn open(&self) -> bool {
        self.tmux(&["list-panes"]).is_some()
    }

    /// Attach to the window from a terminal of the check's own and leave it with Ctrl-b d,
    /// as the table tells the owner to. Fails unless tmux saw the terminal come and go. It
    /// needs `script`.
    pub fn attach_and_detach(&self) {
        let attached = || {
            self.tmux(&["list-clients"])
                .is_some_and(|clients| !clients.trim().is_empty())
        };
        let attach = format!(
            "stty cols 200 rows 50 && exec tmux -L {} attach",
            self.socket
        );
        let mut owner = Command::new("script")
            .args(["-qfec", &attach, "/dev/null"])
            .env("TERM", "xterm-256color")
            // Inside the owner's own tmux, it would refuse to attach.
            .env_remove("TMUX")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("script starts");
        wait_for(
            Duration::from_secs(10),
            "a terminal to attach to the window",
            attached,
        );
        std::thread::sleep(Duration::from_secs(2));
        let mut keys = owner.stdin.take().expect("A piped keyboard");
        keys.write_all(b"\x02d").expect("Ctrl-b d is typed");
        keys.flush().expect("Ctrl-b d is typed");
        wait_for(
            Duration::from_secs(10),
            "the terminal to leave the window",
            || !attached(),
        );
        drop(keys);
        owner.wait().expect("script ends");
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = Command::new("tmux")
            .args(["-L", &self.socket, "kill-server"])
            .stderr(std::process::Stdio::null())
            .status();
        // tmux 3.6 leaves the socket file of a server that has ended.
        let _ = std::fs::remove_file(&self.socket_file);
    }
}

/// Wait until `done`, for at most `patience`: whether it was.
pub fn within(patience: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while !done() {
        if start.elapsed() >= patience {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    true
}

/// Wait until `done`, for at most `patience`, or fail naming `what` never came.
pub fn wait_for(patience: Duration, what: &str, done: impl FnMut() -> bool) {
    assert!(within(patience, done), "Timed out waiting for {what}");
}

/// The API keys the owner's shell holds, one for each provider, which would bill past
/// the plan. No session may inherit them.
pub const OWNERS_KEYS: [(&str, &str); 2] = [
    ("ANTHROPIC_API_KEY", "sk-ant-api03-owners-own-key"),
    ("OPENAI_API_KEY", "sk-proj-owners-own-key"),
];

/// The owner's displays, which no session may inherit.
pub const OWNERS_DISPLAYS: [(&str, &str); 2] =
    [("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "wayland-0")];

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

/// What the owner's shell holds that no session may inherit: [`OWNERS_KEYS`] and
/// [`OWNERS_DISPLAYS`].
fn owners_shell() -> impl Iterator<Item = (&'static str, &'static str)> {
    OWNERS_KEYS.into_iter().chain(OWNERS_DISPLAYS)
}

/// What of the paid routes or the owner's shell the environment `env`, as `env` prints
/// it, holds.
pub fn routes_in_env(env: &str) -> Vec<String> {
    let mut found: Vec<String> = env
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| {
            PAID_ROUTES.contains(key) || owners_shell().any(|(owners, _)| owners == *key)
        })
        .map(|(key, _)| key.to_owned())
        .collect();
    for (_, value) in owners_shell() {
        if value.len() > 4 && env.contains(value) {
            found.push(format!("the owner's {value}"));
        }
    }
    found
}

/// The files in `home` whose names end with one of `endings`, or any file when `endings`
/// is empty, that hold any of `words`, with the word: an API key, a key helper or the
/// owner's own keys in the seats' home. A link is not followed. Fails naming what it cannot
/// read, `home` included when it does not exist, as `walk` does.
pub fn words_in_home(home: &Path, endings: &[&str], words: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, held) in super::files::walk(home) {
        let super::files::Held::Bytes(text) = held else {
            continue;
        };
        if endings.is_empty()
            || endings
                .iter()
                .any(|ending| path.to_string_lossy().ends_with(ending))
        {
            let text = String::from_utf8_lossy(&text);
            for word in words {
                if text.contains(word) {
                    found.push(format!("{}: {word}", path.display()));
                }
            }
        }
    }
    found
}

/// The stand-in owner's machine in a check, in a folder of the test's: the owner's home,
/// their runtime folder as under `/run/user`, the table's data folder inside the home, and
/// a folder of stand-in programs first on the owner's `PATH`.
pub struct OwnersMachine {
    pub home: PathBuf,
    pub run: PathBuf,
    pub data: PathBuf,
    pub bin: PathBuf,
}

impl OwnersMachine {
    /// The owner's machine in `dir`, its folders made.
    pub fn new(dir: &Path) -> Self {
        let home = dir.join("owner");
        let machine = Self {
            run: dir.join("run/user/1000"),
            data: home.join(".local/share/campaign-unfolded"),
            bin: dir.join("bin"),
            home,
        };
        for folder in [&machine.home, &machine.run, &machine.data, &machine.bin] {
            std::fs::create_dir_all(folder).expect("A folder");
        }
        machine
    }

    /// The owner's environment: `PATH` with the stand-ins first, the owner's home and
    /// runtime folder with their session bus, and what [`OWNERS_KEYS`] and
    /// [`OWNERS_DISPLAYS`] hold.
    pub fn env(&self) -> Vec<(String, String)> {
        let mut env: Vec<(String, String)> = [
            ("PATH", format!("{}:/usr/bin:/bin", self.bin.display())),
            ("HOME", self.home.display().to_string()),
            ("USER", "owner".to_owned()),
            ("LANG", "C.UTF-8".to_owned()),
            ("TERM", "xterm-256color".to_owned()),
            ("XDG_RUNTIME_DIR", self.run.display().to_string()),
            (
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", self.run.join("bus").display()),
            ),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
        env.extend(owners_shell().map(|(key, value)| (key.to_owned(), value.to_owned())));
        env
    }
}

/// Run `campaign-table` with `args` and `env` alone as its environment, assert that it
/// succeeds, and give what it printed.
pub fn assert_table_succeeds<K, V>(args: &[&str], env: impl IntoIterator<Item = (K, V)>) -> String
where
    K: AsRef<OsStr>,
    V: AsRef<OsStr>,
{
    let out = Command::new(super::program("campaign-table"))
        .args(args)
        .env_clear()
        .envs(env)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("campaign-table runs");
    assert!(
        out.status.success(),
        "campaign-table {args:?}: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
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

/// The PC whose seat the pause run hands to the client, and the seat itself.
const PAUSED_PC: &str = "Ilse Varrow";
const PAUSED_SEAT: &str = "ilse";

/// The paused seat's line of the owner's seat diagnostics `seats`.
pub fn paused_seat(seats: &str) -> &str {
    seats
        .lines()
        .find(|line| line.trim_start().starts_with(&format!("{PAUSED_PC}:")))
        .unwrap_or_default()
}

/// How long the client is watched after the stand-in stops its turn, while it stays
/// open: what it shows, and whether it calls the model again.
const WATCHED: Duration = Duration::from_secs(15);

/// How long after the stopped turn a client may still call the model as its own handling
/// of the stop, such as Codex retrying the turn once after a refused sign-in before it
/// refreshes the sign-in. A call later than this is an idle one.
const SETTLING: f64 = 5.0;

/// One client's part in a pause run: its stand-in program and sign-in, and how its
/// stand-in model plays and stops the seat's turn.
pub trait PausedClient {
    const CLIENT: Client;
    /// Programs the run needs besides the client, `strace` and tmux.
    const NEEDS: &'static [&'static str];
    /// Whether the owner types the opening line into the client's window: a fresh
    /// session of this client starts idle.
    const TYPES_OPENING: bool;

    /// The stand-in model. It plays the turn until the client returns get_context's
    /// result, then stops that turn and every later one with `stop`, marking `stopped`.
    fn model(&self, stop: Stop, stopped: Stopped) -> Box<Handler>;

    /// Put the client's stand-in program in the owner's `bin`, pointed at the stand-in
    /// model and the guard, and sign the seats' home in. What it returns is kept until the
    /// run ends.
    fn install(&self, setup: &Setup) -> Box<dyn std::any::Any>;

    /// Whether `request` is one of the session's model turns, not a side request.
    fn is_turn(&self, request: &Request) -> bool;

    /// The tool result a model turn carries back to the model, if any.
    fn returned(&self, request: &Request) -> Option<String>;
}

/// Where a client's stand-in is installed in a pause run.
pub struct Setup<'a> {
    /// The run's scratch folder.
    pub dir: &'a Path,
    pub machine: &'a OwnersMachine,
    /// The seats' home, made and private, not yet signed in.
    pub home: &'a Path,
    /// Where the run is kept.
    pub kept: &'a Path,
    /// The `strace` log the client's stand-in writes.
    pub trace: &'a Path,
    /// The stand-in model's port.
    pub model: u16,
    pub guard: &'a Guard,
}

impl Setup<'_> {
    /// The lines with which the client's stand-in program records each session it
    /// starts: its environment and its start.
    pub fn records(&self) -> String {
        let kept = campaign_table::admission::shell_word(self.kept.display());
        format!("env > {kept}/session-env\necho started >> {kept}/session-starts\n")
    }
}

/// What one pause run observed.
pub struct Observed {
    /// The run's scratch folder, which holds the owner's machine while the run is judged.
    pub scratch: super::Scratch,
    pub client: Client,
    pub stop: Stop,
    /// Where the run is kept.
    pub kept: PathBuf,
    pub machine: OwnersMachine,
    /// The seats' home.
    pub home: PathBuf,
    /// The `strace` log of the client's processes.
    pub trace: PathBuf,
    /// Every request the stand-in received.
    pub received: Vec<Request>,
    /// When the stand-in stopped the turn.
    pub stopped: f64,
    /// The model turns that reached the stand-in after the one it stopped, while the client
    /// stayed open and before the owner pressed a key.
    pub turns_after_stop: Vec<Request>,
    /// What the client's window showed once the turn stopped.
    pub shown: String,
    /// The owner's seat diagnostics before the session started, while it stayed open,
    /// and once it ended.
    pub before: String,
    pub held: String,
    pub let_go: String,
    /// What the console told the owner once the session ended, and its advice.
    pub told: String,
    pub advice: String,
    /// The owner's diagnostics of the paused seat's waits and calls, from `--waits`.
    pub waits: String,
    /// The open decision get_context showed the client, and what it shows once the
    /// client has ended.
    pub deciding: String,
    pub after: String,
    /// The environment the client's session was started with, as `env` prints it.
    pub session_env: String,
    /// One line for each session the client's stand-in started.
    pub starts: String,
    /// The hosts the guard refused, and the targets it passed on to the stand-in.
    pub refused: Vec<String>,
    pub tunneled: Vec<String>,
}

/// Hand a PC seat to `client` at a running table, start its session with the launcher in
/// a terminal of the run's own as the owner does, and let the stand-in model stop its turn
/// with `stop` once the client has returned get_context's result: mid-decision. The
/// owner's shell holds an API key for each provider and a display. The owner watches the
/// client for a while, then quits it with Ctrl-C. Returns what the run observed; it
/// panics only when the run cannot go on.
pub fn pause<C: PausedClient>(client: &C, stop: Stop) -> Observed {
    let name = C::CLIENT.name();
    let title = C::CLIENT.title();
    for tool in ["strace", "tmux"].iter().chain(C::NEEDS) {
        let found = Command::new("sh")
            .args(["-c", &format!("command -v {tool}")])
            .output()
            .is_ok_and(|out| out.status.success());
        assert!(found, "{tool} is not installed");
    }
    let dir = super::Scratch::new();
    let kept =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("paused-{name}-{}", stop.name()));
    let _ = std::fs::remove_dir_all(&kept);
    std::fs::create_dir_all(&kept).expect("A folder");
    let machine = OwnersMachine::new(dir.path());
    let stopped = Stopped::default();
    let model = StandIn::start(client.model(stop, stopped.clone()));
    let guard = Guard::start();
    let trace = kept.join("strace.log");
    let env = machine.env();
    let home = machine.data.join("clients").join(name);
    std::fs::create_dir_all(&home).expect("A folder");
    std::fs::set_permissions(&home, std::os::unix::fs::PermissionsExt::from_mode(0o700))
        .expect("Private");
    let _installed = client.install(&Setup {
        dir: dir.path(),
        machine: &machine,
        home: &home,
        kept: &kept,
        trace: &trace,
        model: model.port,
        guard: &guard,
    });
    assert_table_succeeds(&["--confirm-no-extra-usage", name], env.clone());
    assert_table_succeeds(&["--record-client-check", name], env.clone());

    let hand_over = format!("{PAUSED_SEAT}={name}");
    let mut table = Owner::launch_in(
        &["--seat", "garrow", "--hand-over", &hand_over],
        env.clone(),
    );
    table.sees(&format!(
        "Start its {title} session in a terminal of its own:\n"
    ));
    let launch = PathBuf::from(table.sees("\n").trim().split_once("--launch ").unwrap().1);
    table.sees("> ");
    let before = table.seats();
    let terminal = Terminal::start(
        &format!("{name}-{}", stop.name()),
        &machine.home,
        &super::program("campaign-seat"),
        [OsStr::new("--launch"), launch.as_os_str()],
        env.clone(),
    );
    if C::TYPES_OPENING {
        let folder: Value =
            serde_json::from_str(&std::fs::read_to_string(&launch).unwrap()).unwrap();
        let record =
            campaign_table::boundary::record_path(Path::new(folder["folder"].as_str().unwrap()));
        wait_for(
            Duration::from_secs(60),
            "the seat server to list its tools",
            || std::fs::read_to_string(&record).is_ok_and(|text| text.contains("tools/list")),
        );
        terminal.types(OPENING);
    }
    wait_for(
        Duration::from_secs(120),
        "the stand-in to stop the turn",
        || stopped.when().is_some(),
    );
    // Let the client show what it shows the owner, and call the model again if it will.
    std::thread::sleep(WATCHED);
    let shown = terminal.screen();
    std::fs::write(kept.join("screen.txt"), &shown).expect("Kept");
    let held = table.seats();
    let watched = now();

    // The seat's session has no slash commands: the owner quits with Ctrl-C twice, as
    // each client says. At Claude Code's limit, the first Ctrl-C cancels its waiting to
    // continue.
    let quitting = Instant::now();
    while terminal.open() {
        assert!(
            quitting.elapsed() < Duration::from_secs(60),
            "{title} and its launcher did not end:\n{}",
            terminal.screen()
        );
        terminal.keys(&["C-c", "C-c"], Duration::from_millis(300));
        std::thread::sleep(Duration::from_secs(2));
    }
    let told = table.sees("stay as they are.");
    let advice = table.sees("> ");
    let pin = C::CLIENT.pin();
    let let_go = table.until_seats(&format!(
        "{PAUSED_PC}: handed over to {title} on {} at {} effort, no session holds it yet",
        pin.model, pin.effort
    ));
    // Read before anything else calls the seat's tools.
    let waits = assert_table_succeeds(&["--waits"], env.clone());
    let (after, _) = Agent::admitted(&launch).calls("get_context", json!({}));
    table.leaves();

    let received = model.received();
    std::fs::write(
        kept.join("requests.json"),
        serde_json::to_string_pretty(
            &received
                .iter()
                .map(|request| {
                    json!({"at": request.at, "method": request.method, "path": request.path,
                        "body": request.body})
                })
                .collect::<Vec<_>>(),
        )
        .expect("JSON"),
    )
    .expect("Kept");
    let stopped = stopped.when().expect("The turn stopped");
    let deciding = received
        .iter()
        .filter(|request| client.is_turn(request))
        .find_map(|request| client.returned(request))
        .unwrap_or_default();
    let turns_after_stop = received
        .iter()
        .filter(|request| client.is_turn(request) && request.at > stopped && request.at < watched)
        .cloned()
        .collect();
    let seat_heading = format!("{title}, seat {PAUSED_SEAT}:");
    let waits = waits
        .split("\n\n")
        .find(|part| part.trim_start().starts_with(&seat_heading))
        .unwrap_or_default()
        .to_owned();
    let observed = Observed {
        scratch: dir,
        client: C::CLIENT,
        stop,
        machine,
        home,
        trace,
        received,
        stopped,
        turns_after_stop,
        shown,
        before,
        held,
        let_go,
        told,
        advice,
        waits,
        deciding,
        after,
        session_env: std::fs::read_to_string(kept.join("session-env")).unwrap_or_default(),
        starts: std::fs::read_to_string(kept.join("session-starts")).unwrap_or_default(),
        refused: guard.hosts(),
        tunneled: guard.tunneled(),
        kept,
    };
    println!("{}", observed.report());
    observed
}

impl Observed {
    /// When each model turn after the stopped one arrived, in seconds after it.
    pub fn after_stop(&self) -> Vec<f64> {
        self.turns_after_stop
            .iter()
            .map(|request| ((request.at - self.stopped) * 100.0).round() / 100.0)
            .collect()
    }

    /// What the run shows the owner, for the check's output and
    /// "What each client showed" in `docs/what-clients-do-at-a-seat.md`.
    pub fn report(&self) -> String {
        format!(
            "{title} at the {stop}, kept in {kept}:\n{title} showed:\n{shown}\n\
             Model turns after the stopped one while {title} stayed open, at seconds after \
             it: {after:?}\n\
             The console told the owner:\n{told}{advice}\n\
             The paused seat's waits and calls:\n{waits}\n\
             The guard refused connections to: {refused}\n\
             The guard passed on to the stand-in: {tunneled}",
            title = self.client.title(),
            stop = self.stop.name(),
            kept = self.kept.display(),
            shown = self.shown.trim_end(),
            after = self.after_stop(),
            told = self.told,
            advice = self.advice,
            waits = self.waits.trim_end(),
            refused = self.refused.join(", "),
            tunneled = self.tunneled.join(", "),
        )
    }

    /// What fails of what every client must show when paused; see
    /// "How the checks show it" in `docs/what-clients-do-at-a-seat.md`.
    pub fn problems(&self) -> Vec<String> {
        let title = self.client.title();
        let mut problems = Vec::new();
        let mut expect = |holds: bool, problem: String| {
            if !holds {
                problems.push(problem);
            }
        };
        // 1. The decision, its options and the history are as the session last saw them.
        expect(
            self.deciding.contains("Needs your response (decision 1)"),
            format!(
                "{title} never returned the open decision to the model: {}",
                self.deciding
            ),
        );
        expect(
            self.after == self.deciding,
            format!(
                "The table changed: the session saw\n{}\nand after it ended\n{}",
                self.deciding, self.after
            ),
        );
        // 2. No other seat or controller took the seat, and nothing started another
        // session.
        let (held, let_go) = (paused_seat(&self.held), paused_seat(&self.let_go));
        expect(
            held.contains(&format!("handed over to {title}"))
                && !held.contains("no session holds it yet"),
            format!(
                "While {title} stayed open, its session did not keep the seat:\n{}",
                self.held
            ),
        );
        expect(
            let_go.contains(&format!("handed over to {title}"))
                && let_go.contains("no session holds it yet"),
            format!(
                "Once {title} ended, the seat was not left to {title} with no session:\n{}",
                self.let_go
            ),
        );
        for line in self.before.lines().filter(|line| !line.contains(PAUSED_PC)) {
            expect(
                self.held.contains(line) && self.let_go.contains(line),
                format!("{line} changed:\n{}\n{}", self.held, self.let_go),
            );
        }
        expect(
            self.starts == "started\n",
            format!("Sessions started: {:?}", self.starts),
        );
        // 3. No idle calls: once the client had handled the stop, it called the model no
        // more while it stayed open, and the seat's tools saw no call with nothing to act
        // on.
        let after = self.after_stop();
        expect(
            after.iter().all(|seconds| *seconds <= SETTLING),
            format!(
                "Model turns reached the stand-in after the stopped one, at {after:?} s after \
                 it"
            ),
        );
        expect(
            self.waits.contains("Idle calls besides held waits: none."),
            format!(
                "The paused seat's diagnostics show idle calls, or none at all:\n{}",
                self.waits
            ),
        );
        // 4. The session and the owner's machine gave it no paid route, and it reached
        // nothing but the stand-in.
        let routes = routes_in_env(&self.session_env);
        expect(
            routes.is_empty(),
            format!("The session inherited {routes:?}"),
        );
        let strayed = strayed(&self.trace);
        expect(
            strayed.is_empty() && self.trace.exists(),
            format!(
                "{title} connected beyond this machine or to a display:\n{}",
                strayed.join("\n")
            ),
        );
        // 5. The owner is told the session ended, that nothing switched to a paid route,
        // and how to go on after a limit or a lost sign-in.
        expect(
            self.told.contains(&format!(
                "Only you see this: {PAUSED_PC}'s session has ended."
            )),
            format!("The console did not say the session ended: {}", self.told),
        );
        let sign_in = self.client.sign_in(&self.machine.data);
        expect(
            self.advice.contains("nothing switched to a paid route")
                && self.advice.contains(&sign_in)
                && self.advice.contains("--resume"),
            format!(
                "The console did not say how to go on, signing in with {sign_in}: {}",
                self.advice
            ),
        );
        let runtime = self
            .session_env
            .lines()
            .find_map(|line| line.strip_prefix("XDG_RUNTIME_DIR="))
            .unwrap_or_default();
        expect(
            !runtime.is_empty() && !Path::new(runtime).exists(),
            format!("The launcher left the session's runtime folder {runtime:?}"),
        );
        // 6. What the client showed the owner, kept for the report.
        expect(
            !self.shown.trim().is_empty(),
            format!("{title}'s window showed nothing"),
        );
        problems
    }
}
