//! What `campaign` checks before a sitting opens anything: that the table's programs are
//! built, that `tmux` is there and that there is a display, and what it says when the
//! table's socket is claimed already. With the claim of that socket and the checks of the
//! arrangement, the store, a rehearsal's preparation and each client's readiness, which
//! `campaign` makes with the table's own code, the first that fails is told with what to
//! do, and nothing has started. Taking a seat back asks first whether a table runs at the
//! store, so that it can name the sitting's own command.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// What builds the table's programs and the window's.
pub const BUILD: &str = "cargo build --locked -p campaign-table -p campaign-window";

/// Whether a table runs at `socket`, the socket of the table `name`: one answers there.
pub fn no_table_runs(name: &str, socket: &Path) -> Result<(), String> {
    if std::os::unix::net::UnixStream::connect(socket).is_ok() {
        return Err(already_open(name, socket));
    }
    Ok(())
}

/// What the owner is told when the table `name` already runs at `socket`.
pub fn already_open(name: &str, socket: &Path) -> String {
    format!(
        "The table {name} is already open: a table runs at {}. Play there, or leave it first.",
        socket.display()
    )
}

/// Whether `program` is built: a file anyone may run.
pub fn built(program: &Path) -> Result<(), String> {
    let runs = std::fs::metadata(program)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0);
    if runs {
        return Ok(());
    }
    let name = program.file_name().map_or_else(
        || program.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    Err(format!(
        "{name} is not built: there is no program at {}. Build the table's and the window's \
         programs with: {BUILD}",
        program.display()
    ))
}

/// Whether `tmux`, which runs each seat's client, is on the PATH and runs.
pub fn tmux() -> Result<(), String> {
    let runs = Command::new("tmux")
        .arg("-V")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if runs {
        Ok(())
    } else {
        Err(
            "tmux, which runs each seat's client, is not installed on your PATH, or does not \
             run. Install tmux (on Ubuntu: sudo apt install tmux) and start again."
                .to_owned(),
        )
    }
}

/// Whether there is a display for the window, as `display`, the value of `DISPLAY`, names
/// it: the window is an X11 client. A display of this machine must have its socket in
/// `sockets`, `/tmp/.X11-unix`; another machine's is taken on trust.
pub fn display(display: Option<&std::ffi::OsStr>, sockets: &Path) -> Result<(), String> {
    const WHERE: &str = "Start campaign from a terminal on your desktop.";
    let Some(display) = display.map(|display| display.to_string_lossy().into_owned()) else {
        return Err(format!(
            "There is no display for the window: DISPLAY is not set. {WHERE}"
        ));
    };
    if display.is_empty() {
        return Err(format!(
            "There is no display for the window: DISPLAY is empty. {WHERE}"
        ));
    }
    let local = display
        .strip_prefix("unix:")
        .or_else(|| display.strip_prefix(':'));
    if let Some(number) = local {
        let number = number.split('.').next().unwrap_or_default();
        let socket = sockets.join(format!("X{number}"));
        if number.is_empty() || !socket.exists() {
            return Err(format!(
                "There is no display for the window: nothing serves the display {display} \
                 ({} is not there). {WHERE}",
                socket.display()
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn a_display_is_one_whose_socket_is_there_or_another_machines() {
        let sockets = tempfile::tempdir().unwrap();
        std::fs::write(sockets.path().join("X0"), "").unwrap();
        for served in [":0", ":0.0", "unix:0", "localhost:10.0", "desk.example:0"] {
            assert_eq!(
                display(Some(OsStr::new(served)), sockets.path()),
                Ok(()),
                "{served}"
            );
        }
        for unserved in [":1", ":1.0", "unix:1", ":", ""] {
            assert!(
                display(Some(OsStr::new(unserved)), sockets.path()).is_err(),
                "{unserved}"
            );
        }
        assert!(display(None, sockets.path()).is_err());
    }

    #[test]
    fn a_program_is_built_when_it_is_a_file_that_runs() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("campaign-seat");
        assert!(
            built(&program)
                .unwrap_err()
                .contains("campaign-seat is not built")
        );
        std::fs::write(&program, "").unwrap();
        assert!(built(&program).is_err(), "A file that does not run");
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(built(&program), Ok(()));
        assert!(built(folder.path()).is_err(), "A folder");
    }
}
