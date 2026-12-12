//! What several test binaries share: stand-in programs on the owner's PATH, and a seat's
//! tool server started as its client session would start it.

#![allow(dead_code)]

use serde_json::Value;
use std::path::Path;
use std::process::Command;

/// Put `script` at `path` as an executable stand-in for a program on the owner's PATH.
///
/// The script is copied into place by a separate `install` process, so this test process
/// never holds the installed file open for writing. A process it forks while another
/// test writes would inherit that open file, and running the script would then fail with
/// "Text file busy" until the forked process let it go.
pub fn install_script(path: &Path, script: &str) {
    let source = path.with_extension("source");
    std::fs::write(&source, script).unwrap();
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
