//! Handing a seat to an agent session: the launch file the seat's bridge and launcher
//! read, and what the owner is shown to start the session. The table does this when it
//! starts and whenever the owner hands a seat over at the console.

use crate::admission::{self, Client, Host};
use crate::bridge::{Launch, Role};
use crate::console::Resume;
use crate::store::HandedOver;
use std::path::{Path, PathBuf};

/// Where a running table's handed-over seats are launched from.
pub struct Handing {
    /// The table's store. Each seat's launch file lies beside it.
    store: PathBuf,
    /// The table's socket for agent seats.
    socket: PathBuf,
    /// The `campaign-seat` program.
    bridge: PathBuf,
}

impl Handing {
    pub fn new(store: &Path, socket: &Path, bridge: &Path) -> Self {
        Self {
            store: store.to_owned(),
            socket: socket.to_owned(),
            bridge: bridge.to_owned(),
        }
    }

    /// The table's private data folder.
    fn folder(&self) -> &Path {
        self.store.parent().unwrap_or(Path::new("."))
    }

    /// Whether `client` may play seats now, in words for the owner.
    pub fn readiness(&self, client: Client) -> String {
        admission::readiness(client, &Host::this(self.folder())).report()
    }

    /// The launch file of the seat `seat`.
    fn file(&self, seat: &str) -> PathBuf {
        self.store.with_extension(format!("{seat}.seat"))
    }

    /// How the owner brings back the session playing `control`'s seat when it stops
    /// listening: the same session where a client was chosen, or a fresh one.
    pub fn resume(&self, control: &HandedOver) -> Resume {
        let client = control.client.as_deref().and_then(Client::named);
        let command = |flag: &str| {
            format!(
                "{} {flag} {}",
                admission::shell_word(&self.bridge),
                admission::shell_word(&self.file(control.seat))
            )
        };
        Resume {
            same: client.map(|_| command("--resume")),
            fresh: Some(command(if client.is_some() {
                "--launch"
            } else {
                "--seat"
            })),
        }
    }

    /// Write the launch file of `control`'s seat for its controller epoch, readable only
    /// by the owner, and say how to start the session that plays it.
    pub fn announce(&self, control: &HandedOver) -> Result<String, String> {
        let file = self.file(control.seat);
        let client = control.client.as_deref().and_then(Client::named);
        let stem = self.store.file_stem().map_or_else(
            || "table".into(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        Launch {
            socket: self.socket.clone(),
            credential: control.credential.clone(),
            role: if control.gm { Role::Gm } else { Role::Pc },
            seat: control.pc.to_owned(),
            client: client.map(|client| client.name().to_owned()),
            folder: Some(
                self.folder()
                    .join(format!("{stem}.seats"))
                    .join(format!("{}-{}", control.seat, control.epoch)),
            ),
        }
        .write(&file)?;
        let bridge = admission::shell_word(&self.bridge);
        let unbuilt = if self.bridge.exists() {
            ""
        } else {
            "  (Build it first with `cargo build --locked -p campaign-table`.)\n"
        };
        let mut out = format!(
            "{}'s seat is handed over. An agent session plays it through this MCP server:\n  {bridge} --seat {}\n{unbuilt}\n",
            crate::table::capitalized(control.pc),
            admission::shell_word(&file)
        );
        if let Some(client) = client {
            out.push_str(&format!(
                "Start its {} session in a terminal of its own:\n  {bridge} --launch {}\n\n",
                client.title(),
                admission::shell_word(&file)
            ));
        }
        Ok(out)
    }
}
