//! A scripted client of a seat's tool server, within the test: the server that
//! `campaign-seat` runs, with the test's own table answering on a socket while the client
//! waits for its answer.

use campaign_table::Table;
use campaign_table::bridge::{self, Launch, Role};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};
use unfolded_agent_transport::{Protocol, Transport};

/// One session's connection to its tool server.
pub struct Connection {
    /// Dropped first, so that a session that a test is done with doesn't leave its seat.
    transport: Transport,
    client: BufReader<UnixStream>,
    _folder: tempfile::TempDir,
}

struct Words;

impl Protocol for Words {
    fn players(&self) -> &str {
        "The scripted seats"
    }

    fn closed(&self) -> String {
        String::new()
    }
}

impl Connection {
    /// The session of the seat that `credential` was given for, which plays `role`.
    pub fn new(credential: String, role: Role) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let socket = folder.path().join("table.sock");
        let transport = Transport::open(&socket, Words, None).unwrap();
        let launch = Launch {
            socket,
            credential,
            role,
            seat: String::new(),
            client: None,
            folder: Some(folder.path().join("seat-1")),
        };
        let server = bridge::server(launch, None).unwrap();
        let (near, far) = UnixStream::pair().unwrap();
        near.set_read_timeout(Some(Duration::from_millis(1)))
            .unwrap();
        std::thread::spawn(move || server.serve(far.try_clone().unwrap(), far));
        Self {
            transport,
            client: BufReader::new(near),
            _folder: folder,
        }
    }

    pub fn send(&mut self, message: &str) {
        writeln!(self.client.get_mut(), "{message}").unwrap();
    }

    /// The next line that the server sends, for which `table` answers what it asks.
    pub fn answer(&mut self, table: &mut Table) -> String {
        let start = Instant::now();
        let mut line = Vec::new();
        loop {
            for incoming in self.transport.take() {
                table.receive(&incoming.line, incoming.reply);
            }
            match self.client.read_until(b'\n', &mut line) {
                Ok(_) => {
                    assert_eq!(line.pop(), Some(b'\n'), "The server goes on");
                    return String::from_utf8(line).unwrap();
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(error) => panic!("{error}"),
            }
            assert!(start.elapsed() < Duration::from_secs(20), "No answer");
        }
    }
}
