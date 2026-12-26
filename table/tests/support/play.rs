//! The running table as the owner and an agent session reach it: the `campaign-table`
//! process with the owner typing at its console, and the real `campaign-seat` bridge
//! driven by a scripted MCP client.

use serde_json::{Value, json};
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long the owner waits to see what they expect.
pub const PATIENCE: Duration = Duration::from_secs(20);

/// Add to `shown` whatever `output` prints, as it prints it, until it ends.
pub fn shows(mut output: impl Read + Send + 'static, shown: &Arc<Mutex<String>>) {
    let shown = shown.clone();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(read) = output.read(&mut chunk) {
            if read == 0 {
                break;
            }
            let text = String::from_utf8_lossy(&chunk[..read]);
            shown.lock().unwrap().push_str(&text);
        }
    });
}

/// The owner at a running table: what they type, and everything the table has shown them.
pub struct Owner {
    pub table: Child,
    typing: ChildStdin,
    shown: Arc<Mutex<String>>,
    /// How much of what was shown has been read.
    read: usize,
}

impl Owner {
    /// Launch the table over the owner's environment, with its data in `data`.
    pub fn launch(data: &Path, args: &[&str]) -> Self {
        let mut table = Command::new(super::program("campaign-table"));
        table.args(args).env("XDG_DATA_HOME", data);
        Self::start(table)
    }

    /// Launch the table over the owner's environment and `env`, with its data in `data`.
    pub fn launch_with<K, V>(
        data: &Path,
        args: &[&str],
        env: impl IntoIterator<Item = (K, V)>,
    ) -> Self
    where
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        let mut table = Command::new(super::program("campaign-table"));
        table.args(args).env("XDG_DATA_HOME", data).envs(env);
        Self::start(table)
    }

    /// Launch the table with `env` alone as the owner's environment.
    pub fn launch_in<K, V>(args: &[&str], env: impl IntoIterator<Item = (K, V)>) -> Self
    where
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        let mut table = Command::new(super::program("campaign-table"));
        table.args(args).env_clear().envs(env);
        Self::start(table)
    }

    fn start(mut table: Command) -> Self {
        let mut table = table
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("The table starts");
        let typing = table.stdin.take().unwrap();
        let shown = Arc::new(Mutex::new(String::new()));
        shows(table.stdout.take().unwrap(), &shown);
        Self {
            table,
            typing,
            shown,
            read: 0,
        }
    }

    pub fn types(&mut self, line: &str) {
        writeln!(self.typing, "{line}").unwrap();
        self.typing.flush().unwrap();
    }

    /// Wait until the table shows `text` after what was already read: what it showed up
    /// to and including `text`.
    pub fn sees(&mut self, text: &str) -> String {
        let started = Instant::now();
        loop {
            let shown = self.shown.lock().unwrap().clone();
            if let Some(at) = shown[self.read..].find(text) {
                let seen = shown[self.read..self.read + at + text.len()].to_owned();
                self.read += at + text.len();
                return seen;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The owner never saw {text:?} after:\n{}",
                &shown[self.read..]
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The file the stand-in's bridge is launched with, as the table showed it for the
    /// PC `name`.
    pub fn seat_file(&mut self, name: &str) -> PathBuf {
        self.sees(&format!("{name}'s seat is handed over"));
        self.sees("campaign-seat --seat ");
        PathBuf::from(self.sees("\n").trim())
    }

    /// The launch file of the seat the table names `name`, as it showed it in the command
    /// that starts its client's session.
    pub fn launch_file(&mut self, name: &str) -> PathBuf {
        self.sees(&format!("{name}'s seat is handed over"));
        self.sees("campaign-seat --launch ");
        PathBuf::from(self.sees("\n").trim())
    }

    /// Everything the table has shown the owner, read or not.
    pub fn everything(&self) -> String {
        self.shown.lock().unwrap().clone()
    }

    /// Who plays each seat, as the owner's diagnostics show it now.
    pub fn seats(&mut self) -> String {
        self.types("/seats");
        self.sees("Seats (only you see this):");
        self.sees("> ")
    }

    /// Ask who plays each seat until the owner's diagnostics show `text`: the last answer.
    pub fn until_seats(&mut self, text: &str) -> String {
        let started = Instant::now();
        loop {
            self.types("/seats");
            self.sees("Seats (only you see this):");
            let seats = self.sees("> ");
            if seats.contains(text) {
                return seats;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "The owner never saw {text:?} in:\n{seats}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The owner leaves the table, which closes: they type `/quit` again where the table
    /// first says what quitting leaves open.
    pub fn leaves(mut self) {
        super::leave(&mut self.table, &mut self.typing, &self.shown, self.read);
    }

    /// The table closes by itself, with nothing more typed.
    pub fn closes(mut self) {
        super::wait_closed(&mut self.table, &self.shown, self.read);
    }

    /// Whether the table still runs.
    pub fn runs(&mut self) -> bool {
        self.table.try_wait().unwrap().is_none()
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        let _ = self.table.kill();
        let _ = self.table.wait();
    }
}

/// A scripted MCP client running the real bridge for one seat, as Claude Code or Codex
/// would launch it.
pub struct Agent {
    pub bridge: Child,
    pub requests: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
    /// The last request's id.
    pub next: u64,
}

impl Agent {
    /// The stand-in's bridge, as the owner starts it by hand.
    pub fn launch(seat: &Path) -> Self {
        let mut bridge = Command::new(super::program("campaign-seat"));
        bridge
            .arg("--seat")
            .arg(seat)
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID");
        Self::start(bridge)
    }

    /// The bridge of a client's seat, as its session starts it from the profile its
    /// launcher wrote.
    pub fn admitted(seat: &Path) -> Self {
        Self::start(super::profile_server(seat))
    }

    pub fn start(mut bridge: Command) -> Self {
        let mut bridge = bridge
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("The bridge starts");
        let requests = bridge.stdin.take();
        let answers = BufReader::new(bridge.stdout.take().unwrap());
        let mut agent = Self {
            bridge,
            requests,
            answers,
            next: 0,
        };
        let initialized = agent.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "scripted", "version": "0"}
            }),
        );
        assert_eq!(initialized["result"]["protocolVersion"], "2025-11-25");
        agent.sends(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        agent
    }

    /// Send one message, answered or not.
    pub fn sends(&mut self, message: Value) {
        let requests = self.requests.as_mut().expect("The bridge's input is open");
        writeln!(requests, "{message}").unwrap();
        requests.flush().unwrap();
    }

    pub fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let message =
            json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        self.sends(message);
        let mut line = String::new();
        self.answers.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).expect("One JSON-RPC message a line");
        assert_eq!(answer["id"], self.next, "{answer}");
        answer
    }

    /// Call `tool`: its text, and whether the tool reported an error.
    pub fn calls(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let answer = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        let result = &answer["result"];
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("Text content: {answer}"))
            .to_owned();
        (text, result["isError"] == true)
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.bridge.kill();
        let _ = self.bridge.wait();
    }
}
