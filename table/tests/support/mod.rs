//! What several test binaries share: stand-in programs on the owner's PATH, and a seat's
//! tool server started as its client session would start it.
//!
//! `window/tests` compiles this module by path too, so it may use only crates both
//! packages list as dev-dependencies. Helpers only the table's tests need go beside it, as
//! `tests/sample` does.

#![allow(dead_code)]

pub mod free;
pub mod pause;
pub mod play;
pub mod window;

use campaign_table::admission::Client;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The command that builds the table's programs, with the dep-info beside each.
const BUILD: &str = "`cargo build --locked -p campaign-table`";

/// The table's program `name`, `campaign-table` or `campaign-seat`: Cargo's own in the
/// table's tests, and the one beside the window program in the window's tests, which share
/// this support.
pub fn program(name: &str) -> PathBuf {
    let built = match name {
        "campaign-table" => option_env!("CARGO_BIN_EXE_campaign-table"),
        "campaign-seat" => option_env!("CARGO_BIN_EXE_campaign-seat"),
        _ => None,
    };
    let beside_window = option_env!("CARGO_BIN_EXE_campaign-window")
        .map(|window| Path::new(window).with_file_name(name));
    let cargo_built = built.is_some();
    let program = built
        .map(PathBuf::from)
        .or(beside_window)
        .expect("The table's tests or the window's run this");
    assert!(
        program.exists(),
        "{} is not built: build it with {BUILD}",
        program.display()
    );
    // Cargo builds its own programs for the table's tests, but the window's tests take the
    // ones beside the window's program, which `cargo test -p campaign-window` leaves as
    // they were: after an edit or a `scripts/mutate` of the table, they are stale. The table
    // starts `campaign-seat` from beside itself, so both are checked.
    if !cargo_built {
        for table_program in ["campaign-table", "campaign-seat"] {
            let table_program = program.with_file_name(table_program);
            if let Some(changed) = built_before(&table_program) {
                panic!(
                    "{} was built before {} changed: rebuild it with {BUILD}",
                    table_program.display(),
                    changed.display()
                );
            }
        }
    }
    program
}

/// The first source `program` was built from that changed or went away after it was built,
/// by the dep-info Cargo writes beside it: `<program>.d`, the program's path, then its
/// sources, with each space in a path escaped.
pub fn built_before(program: &Path) -> Option<PathBuf> {
    let modified = |path: &Path| std::fs::metadata(path).and_then(|meta| meta.modified());
    let built = modified(program)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", program.display()));
    let info = program.with_extension("d");
    let dep_info = std::fs::read_to_string(&info).unwrap_or_else(|error| {
        panic!(
            "cannot read {} ({error}), which Cargo writes beside {} when it builds it: build \
             it with {BUILD}",
            info.display(),
            program.display()
        )
    });
    let (_, sources) = dep_info
        .lines()
        .next()
        .and_then(|line| line.split_once(": "))
        .unwrap_or_else(|| panic!("{} names no sources", info.display()));
    sources
        .replace("\\ ", "\0")
        .split(' ')
        .filter(|source| !source.is_empty())
        .map(|source| PathBuf::from(source.replace('\0', " ")))
        .find(|source| modified(source).map_or(true, |changed| changed > built))
}

/// What one turn of a seat showed when judged as a role of free play: what kept it from
/// being judged, and how its tools and its part differ from that role's.
#[derive(Debug, Default)]
pub struct Judged {
    /// What kept the turn from being judged: a launch refused, no turn that reached the
    /// model, a warning on the client's screen.
    pub unjudged: Vec<String>,
    /// How the tools the model was offered differ from the role's own.
    pub tools: Vec<String>,
    /// How the instructions the model was given lack the role's part.
    pub part: Vec<String>,
}

impl Judged {
    /// Every problem the turn showed: a seat judged as the role it was launched with has
    /// none.
    pub fn problems(&self) -> Vec<String> {
        [&self.unjudged, &self.tools, &self.part]
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    }

    /// Why this turn, of a seat launched with another role's profile, does not show that
    /// the check can fail: it was not judged, or the check found its tools or its part
    /// right. `None` when the check found both wrong.
    pub fn not_a_control(&self) -> Option<String> {
        if !self.unjudged.is_empty() {
            return Some(format!(
                "could not be judged, so it shows nothing of the check: {}",
                self.unjudged.join(" ")
            ));
        }
        let right: Vec<&str> = [("its tools", &self.tools), ("its part", &self.part)]
            .into_iter()
            .filter(|(_, wrong)| wrong.is_empty())
            .map(|(what, _)| what)
            .collect();
        (!right.is_empty()).then(|| {
            format!(
                "passed the check of {}, so the check cannot tell them from the role's own",
                right.join(" and ")
            )
        })
    }
}

/// What a stand-in for `client` prints for `--version`, formatted from its manifest pin so
/// non-admission tests do not scatter version literals.
pub fn version_line(client: Client) -> String {
    let version = client.pin().version;
    match client {
        Client::ClaudeCode => format!("{version} (Claude Code)"),
        Client::Codex => format!("codex-cli {version}"),
    }
}

/// How a Claude Code seat's session is closed, as the launcher tells the owner: Claude
/// Code 2.1.346 keeps no `/exit` or `/quit` while `--disable-slash-commands` turns every
/// other command off.
pub const CLAUDE_CLOSES: &str = "It has no slash commands, so close it with Ctrl-C twice.";

/// What the launcher shows the owner as it starts a Claude Code seat whose owner types
/// `line` into its window.
pub fn claude_starts_idle(line: &str) -> String {
    format!("Claude Code starts idle. Type this line into its window: {line}\n{CLAUDE_CLOSES}")
}

/// Type `typed` into a program's standard input, then close it. A program that ends
/// before reading it all, such as a table refusing at start, leaves the rest unread; the
/// test judges what the program said and how it ended, so a broken pipe is no failure.
pub fn types(mut stdin: std::process::ChildStdin, typed: &str) {
    use std::io::Write;
    if let Err(error) = stdin.write_all(typed.as_bytes()) {
        assert_eq!(
            error.kind(),
            std::io::ErrorKind::BrokenPipe,
            "Typing into the program: {error}"
        );
    }
}

/// The end of what the console says when `/quit` would leave a handed-over seat's session
/// open: typing it again leaves.
pub const QUIT_AGAIN: &str = "`/quit` again leaves now.";

/// How long a table that was told to close may take to close.
const CLOSING: std::time::Duration = std::time::Duration::from_secs(60);

/// The owner leaves the running `table` by typing `/quit` into `typing`. Where the table
/// first says what quitting leaves open, as it does while a seat is handed over and the
/// scene has not ended, they type `/quit` again. `shown` is everything the table showed,
/// of which the test has read the first `read` bytes. The table must close cleanly.
pub fn leave(
    table: &mut std::process::Child,
    typing: &mut std::process::ChildStdin,
    shown: &std::sync::Mutex<String>,
    read: usize,
) {
    use std::io::Write;
    let unread = || shown.lock().unwrap()[read..].to_owned();
    let mut quit = || {
        writeln!(typing, "/quit").unwrap();
        typing.flush().unwrap();
    };
    quit();
    let started = std::time::Instant::now();
    while table.try_wait().unwrap().is_none() {
        if unread().contains(QUIT_AGAIN) {
            quit();
            break;
        }
        assert!(
            started.elapsed() < CLOSING,
            "The table neither closed nor said what quitting leaves open:\n{}",
            unread()
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    wait_closed(table, shown, read);
}

/// Wait for the running `table` to close by itself, and check it closed cleanly. `shown`
/// is everything it showed, of which the test has read the first `read` bytes.
pub fn wait_closed(table: &mut std::process::Child, shown: &std::sync::Mutex<String>, read: usize) {
    let started = std::time::Instant::now();
    loop {
        if let Some(ended) = table.try_wait().unwrap() {
            assert!(ended.success(), "{ended}");
            return;
        }
        assert!(
            started.elapsed() < CLOSING,
            "The table did not close. It showed:\n{}",
            &shown.lock().unwrap()[read..]
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Put `script` at `path` as an executable stand-in for a program on the owner's PATH.
///
/// The script is copied into place by a separate `install` process, so this test process
/// never holds the installed file open for writing. A process it forks while another
/// test writes would inherit that open file, and running the script would then fail with
/// "Text file busy" until the forked process let it go.
///
/// Whenever it runs, the stand-in first adds its runtime folder to the list beside it
/// that a [`Scratch`] removes them by.
pub fn install_script(path: &Path, script: &str) {
    let source = path.with_extension("source");
    let (shebang, body) = script.split_once('\n').expect("A script with a #! line");
    std::fs::write(&source, format!("{shebang}\n{RECORD_RUNTIME}{body}")).unwrap();
    let installed = Command::new("install")
        .args(["-m", "755"])
        .arg(&source)
        .arg(path)
        .status()
        .expect("install runs");
    assert!(
        installed.success(),
        "install put {} in place",
        path.display()
    );
    std::fs::remove_file(&source).unwrap();
}

/// The tool server of the seat whose launch file is `launch`, as its client session
/// starts it from the profile `campaign-seat --launch` wrote: the command, arguments and
/// variables of Claude Code's `mcp.json` in the seat's folder, or of Codex's profile in
/// its home beside the table. Nothing of the test's own client session reaches it.
pub fn profile_server(launch: &Path) -> Command {
    let seat: Value = serde_json::from_str(&std::fs::read_to_string(launch).unwrap()).unwrap();
    let (program, args, env) = match seat["client"].as_str() {
        Some("claude") => {
            let folder = Path::new(seat["folder"].as_str().expect("A seat folder"));
            let mcp: Value =
                serde_json::from_str(&std::fs::read_to_string(folder.join("mcp.json")).unwrap())
                    .unwrap();
            let server = &mcp["mcpServers"]["campaign-seat"];
            let strings = |value: &Value| -> Vec<(String, String)> {
                value
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_owned()))
                    .collect()
            };
            (
                server["command"].as_str().unwrap().to_owned(),
                server["args"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|arg| arg.as_str().unwrap().to_owned())
                    .collect::<Vec<_>>(),
                strings(&server["env"]),
            )
        }
        Some("codex") => codex_profile(launch),
        other => panic!("{} names no client: {other:?}", launch.display()),
    };
    let mut server = Command::new(program);
    server
        .args(args)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .envs(env);
    server
}

/// The server of Codex's profile, in the Codex seats' homes beside `launch`, that runs the
/// seat server for `launch`.
fn codex_profile(launch: &Path) -> (String, Vec<String>, Vec<(String, String)>) {
    let home = launch.parent().unwrap().join("clients/codex/seats");
    let profiles = std::fs::read_dir(&home).unwrap().flat_map(|seat| {
        std::fs::read_dir(seat.unwrap().path())
            .into_iter()
            .flatten()
    });
    for entry in profiles {
        let path = entry.unwrap().path();
        if !path.to_string_lossy().ends_with(".config.toml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let value = |key: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix(&format!("{key} = ")))
                .map(str::to_owned)
        };
        let (Some(command), Some(args)) = (value("command"), value("args")) else {
            continue;
        };
        let args: Vec<String> = serde_json::from_str(&args).unwrap();
        if args.last().map(Path::new) != Some(launch) {
            continue;
        }
        let env = value("env")
            .map(|table| {
                table
                    .trim()
                    .trim_start_matches('{')
                    .trim_end_matches('}')
                    .split(',')
                    .filter(|pair| !pair.trim().is_empty())
                    .map(|pair| {
                        let (key, value) = pair.split_once('=').unwrap();
                        (
                            key.trim().to_owned(),
                            serde_json::from_str::<String>(value.trim()).unwrap(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        return (serde_json::from_str(&command).unwrap(), args, env);
    }
    panic!(
        "No Codex profile in {} runs {}",
        home.display(),
        launch.display()
    )
}

/// A stand-in for the machine's root, `/`, as admission sees it: a folder of the test's own
/// holding a `tmp` folder. Prefer the real `/tmp` so a seat's runtime folder is as short as
/// a real one regardless of `TMPDIR` (see the README's admission section); fall back to
/// `std::env::temp_dir()` when `/tmp` is read-only (for example in a sandboxed test runner).
/// Dropping it removes the folder and every runtime folder in it.
pub fn stand_in_root() -> tempfile::TempDir {
    let root = tempfile::Builder::new()
        .prefix("cu-")
        .tempdir_in("/tmp")
        .or_else(|_| tempfile::Builder::new().prefix("cu-").tempdir())
        .expect("A stand-in root in /tmp or TMPDIR");
    std::fs::create_dir(root.path().join("tmp")).expect("The stand-in root's /tmp");
    root
}

/// Whether `text` holds `quoted`, word for word and in any case, with neither end inside
/// a longer word: what a leak of `quoted` would look like.
pub fn holds(text: &str, quoted: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let (text, quoted) = (words(text), words(quoted));
    !quoted.is_empty() && text.windows(quoted.len()).any(|window| window == quoted)
}

/// The line each stand-in client starts with: it adds the runtime folder it was given to
/// `runtime-folders` beside it.
const RECORD_RUNTIME: &str = "if [ -n \"$XDG_RUNTIME_DIR\" ]; then \
    echo \"$XDG_RUNTIME_DIR\" >> \"$(dirname \"$0\")/runtime-folders\"; fi\n";

/// A test's scratch folder, whose stand-in clients are in its `bin`. The launcher gives a
/// seat's sessions a runtime folder in the machine's real `/tmp`, `/tmp/seat-` and a short
/// name (see the README's admission section); dropping the scratch folder removes those its
/// stand-ins were given, then the folder itself.
pub struct Scratch(tempfile::TempDir);

impl Scratch {
    pub fn new() -> Self {
        Self(tempfile::tempdir().expect("A scratch folder"))
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let list = self.path().join("bin/runtime-folders");
        for line in std::fs::read_to_string(list).unwrap_or_default().lines() {
            let folder = Path::new(line);
            if folder.parent() == Some(Path::new("/tmp"))
                && line.starts_with("/tmp/seat-")
                && folder.is_dir()
            {
                let _ = std::fs::remove_dir_all(folder);
            }
        }
    }
}
