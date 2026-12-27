//! Handing a seat to an agent session: the launch file the seat's bridge and launcher
//! read, and what the owner is shown to start the session. The table does this when it
//! starts and whenever the owner hands a seat over at the console.

use crate::admission::{self, Client, Host};
use crate::bridge::Launch;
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
        self.ready(client).report()
    }

    /// Whether `client` may play seats now, check by check.
    pub fn ready(&self, client: Client) -> admission::Readiness {
        admission::readiness(client, &Host::this(self.folder()))
    }

    /// The launch file of `control`'s seat for its controller epoch. Each epoch has its
    /// own, so an outgoing session whose tool server starts again reads its own
    /// credential, which no longer holds the seat, never the incoming controller's.
    fn file(&self, control: &HandedOver) -> PathBuf {
        self.store
            .with_extension(format!("{}.{}.seat", control.seat, control.epoch))
    }

    /// How the owner brings back the session playing `control`'s seat when it stops
    /// listening: for a client's seat, the same session or a fresh one, each through the
    /// launcher, which checks the client first; for the stand-in's, its seat server.
    pub fn resume(&self, control: &HandedOver) -> Resume {
        let client = control.client;
        let command = |flag: &str| {
            format!(
                "{} {flag} {}",
                admission::shell_word(self.bridge.display()),
                admission::shell_word(self.file(control).display())
            )
        };
        match client {
            Some(client) => Resume {
                client: Some(client),
                sign_in: Some(admission::sign_in(client, self.folder())),
                same: Some(command("--resume")),
                fresh: Some(command("--launch")),
                by_hand: None,
            },
            None => Resume {
                by_hand: Some(command("--seat")),
                ..Resume::default()
            },
        }
    }

    /// Write the launch file of `control`'s seat for its controller epoch, readable only
    /// by the owner, and say how to start the session that plays it.
    pub fn announce(&self, control: &HandedOver) -> Result<String, String> {
        self.announce_seat(control, false)
    }

    /// Write the launch file of `control`'s seat, which stayed handed over from an
    /// earlier run of the table, and say how to resume its existing session or start a
    /// fresh one.
    pub fn announce_existing(&self, control: &HandedOver) -> Result<String, String> {
        self.announce_seat(control, true)
    }

    /// Write the launch file of `control`'s seat for its controller epoch, readable only by
    /// the owner: where it is.
    pub fn write_launch(&self, control: &HandedOver) -> Result<PathBuf, String> {
        let file = self.file(control);
        let stem = self.store.file_stem().map_or_else(
            || "table".into(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        Launch {
            socket: self.socket.clone(),
            credential: control.credential.clone(),
            role: control.role,
            seat: control.pc.to_owned(),
            client: control.client,
            folder: Some(
                self.folder()
                    .join(format!("{stem}.seats"))
                    .join(format!("{}-{}", control.seat, control.epoch)),
            ),
        }
        .write(&file)?;
        Ok(file)
    }

    fn announce_seat(&self, control: &HandedOver, existing: bool) -> Result<String, String> {
        let file = self.write_launch(control)?;
        let client = control.client;
        let bridge = admission::shell_word(self.bridge.display());
        let unbuilt = if self.bridge.exists() {
            ""
        } else {
            "  (Build it first with `cargo build --locked -p campaign-table`.)\n"
        };
        let name = crate::table::capitalized(control.pc);
        let file = admission::shell_word(file.display());
        // A client's session reaches the seat only through the launcher, which checks the
        // client first. The bare seat server is the stand-in the owner drives by hand.
        let out = match (client, existing) {
            (Some(client), true) => format!(
                "{name}'s seat is handed over to {title}.\n\
                 To go on with the same {title} session in a terminal of its own:\n  {bridge} --resume {file}\n\
                 To start a fresh one:\n  {bridge} --launch {file}\n{unbuilt}\n",
                title = client.title()
            ),
            (Some(client), false) => format!(
                "{name}'s seat is handed over to {title}.\n\
                 Start its {title} session in a terminal of its own:\n  {bridge} --launch {file}\n{unbuilt}\n",
                title = client.title()
            ),
            (None, _) => format!(
                "{name}'s seat is handed over to a stand-in you drive by hand, not to an agent \
                 session. To stand in, run its seat server in a second terminal and paste MCP \
                 requests into it:\n  {bridge} --seat {file}\n{unbuilt}\
                 To have Claude Code or Codex play it, hand it over with =claude or =codex.\n\n"
            ),
        };
        Ok(out)
    }
}
