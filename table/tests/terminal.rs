//! The terminal that the live checks of the pinned clients start each client in,
//! `support::pause::Terminal`: once dropped, it leaves no socket in tmux's folder, which
//! held 402 of the checks' on 2026-12-22 (#167).
//!
//! It needs tmux, which hosted CI does not promise, so it is opt-in and
//! `scripts/check-workspace` runs it on the owner's machine:
//!
//! ```text
//! cargo test --locked -p campaign-table --test terminal -- --ignored
//! ```

mod support;

use std::path::Path;
use std::time::Duration;
use support::pause::{Terminal, wait_for};

/// A terminal that runs `program` with `args`, whose server's socket file is there.
fn started(name: &str, program: &str, args: &[&str]) -> Terminal {
    let folder = std::env::temp_dir();
    let terminal = Terminal::start(
        name,
        &folder,
        Path::new(program),
        args,
        [("PATH", "/usr/bin:/bin")],
    );
    assert!(
        terminal.socket_file().exists(),
        "tmux made no socket at {}, so the test would show nothing",
        terminal.socket_file().display()
    );
    terminal
}

/// Dropping `terminal` leaves no socket file of its server.
fn leaves_no_socket(terminal: Terminal) {
    let socket = terminal.socket_file().to_owned();
    drop(terminal);
    assert!(
        !socket.exists(),
        "The dropped terminal left {}",
        socket.display()
    );
}

#[test]
#[ignore = "needs tmux; scripts/check-workspace runs it"]
fn a_dropped_terminal_leaves_no_socket_file() {
    let terminal = started("open", "sleep", &["60"]);
    assert!(terminal.open(), "The program still runs");
    leaves_no_socket(terminal);
}

/// A server whose program has ended can no longer be asked where its socket is.
#[test]
#[ignore = "needs tmux; scripts/check-workspace runs it"]
fn a_terminal_whose_program_ended_leaves_no_socket_file() {
    let terminal = started("ended", "true", &[]);
    wait_for(Duration::from_secs(10), "the program to end", || {
        !terminal.open()
    });
    leaves_no_socket(terminal);
}
