//! A store kept before free play, at the running table: the `campaign-table` process with
//! the owner typing at its console, and the real `campaign-seat` bridge driven by a
//! scripted MCP client. The table brings the store up to its schema, and its prepared
//! scene plays on from where it was (spec #40, "Restart and handover").

mod support;

use serde_json::json;
use std::path::Path;
use support::play::{Agent, Owner};

/// The store as the table of main at `5a1e1a5` kept it, at schema 4, after the owner
/// playing Ilse spoke and chose to cross, with Garrow's seat handed over to a stand-in:
/// its tables as that build creates them, and its rows as that build wrote them, but for
/// the credential, which that build drew at random.
fn schema_four_store(path: &Path) {
    let store = rusqlite::Connection::open(path).unwrap();
    store
        .execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE events (
                 seq INTEGER PRIMARY KEY,
                 speaker TEXT,
                 audience TEXT NOT NULL,
                 text TEXT NOT NULL
             );
             CREATE TABLE requests (
                 seat TEXT NOT NULL,
                 key TEXT NOT NULL,
                 answer TEXT NOT NULL,
                 PRIMARY KEY (seat, key)
             );
             CREATE TABLE decision (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 revision INTEGER NOT NULL,
                 step TEXT,
                 phase TEXT NOT NULL,
                 question TEXT,
                 chosen INTEGER
             );
             CREATE TABLE controls (
                 seat TEXT PRIMARY KEY,
                 role TEXT NOT NULL,
                 epoch INTEGER NOT NULL,
                 credential TEXT,
                 client TEXT
             );
             INSERT INTO meta VALUES ('schema', '4'), ('scene', 'hollins-reach/1');
             INSERT INTO events VALUES
                 (1, NULL, 'gm,ilse,garrow,maren', 'Rain has swollen the river at Hollin''s \
                  Reach. A ferryman waits beside his raft with a hooded lantern, and the far \
                  bank is dark. The village you were sent to warn lies two hours beyond it, \
                  and the raft carries one passenger at a time.'),
                 (2, 'ilse', 'gm,ilse,garrow,maren', 'Hold the lantern high, Garrow.'),
                 (3, NULL, 'gm,ilse,garrow,maren',
                  'Ilse Varrow acts: Pay the ferryman and cross tonight.'),
                 (4, NULL, 'gm,ilse,garrow,maren', 'Halfway across, the guide rope snaps. The \
                  raft swings into the current with Ilse and the ferryman aboard, and the weir \
                  roars somewhere downstream.');
             INSERT INTO requests VALUES
                 ('gm', 'stand-in/0', ''),
                 ('ilse', '0f3b8102ab7c26b778691952b11590e7',
                  'Heard by Garrow Teague, Maren Esk and the GM.'),
                 ('ilse', 'a957740b1d9c6455d9f123885ea6e6ec', 'Ilse Varrow acts: Pay the \
                  ferryman and cross tonight.' || char(10) || 'Halfway across, the guide rope \
                  snaps. The raft swings into the current with Ilse and the ferryman aboard, \
                  and the weir roars somewhere downstream.');
             INSERT INTO decision VALUES (1, 2, 'drift', 'decide', NULL, NULL);
             INSERT INTO controls VALUES
                 ('gm', 'gm', 0, NULL, NULL),
                 ('ilse', 'pc', 0, NULL, NULL),
                 ('garrow', 'pc', 1, 'kept-since-schema-four', NULL),
                 ('maren', 'pc', 0, NULL, NULL);",
        )
        .unwrap();
}

/// The schema `path`'s store says it is at.
fn schema(path: &Path) -> String {
    let store = rusqlite::Connection::open(path).unwrap();
    store
        .query_row("SELECT value FROM meta WHERE key = 'schema'", [], |row| {
            row.get(0)
        })
        .unwrap()
}

#[test]
fn a_store_from_before_free_play_is_brought_up_to_the_new_schema_and_its_prepared_scene_plays_on() {
    let data = tempfile::tempdir().unwrap();
    let kept = data.path().join("campaign-unfolded");
    std::fs::create_dir_all(&kept).unwrap();
    let path = kept.join("original-scene.sqlite");
    schema_four_store(&path);

    let mut owner = Owner::launch(data.path(), &["--seat", "ilse"]);
    let garrow = owner.seat_file("Garrow Teague");
    let resumed = owner.sees("What does Ilse do?");
    let mut garrow = Agent::launch(&garrow);
    let (before, failed) = garrow.calls("get_context", json!({}));
    assert!(!failed, "{before}");
    owner.sees("> ");
    owner.types("/choose 1");
    let chose = owner.sees("The scene has ended.");
    let (after, failed) = garrow.calls("get_context", json!({}));
    assert!(!failed, "{after}");
    owner.leaves();
    let migrated = schema(&path);
    // The table opens the store it brought up as one of its own.
    let mut again = Owner::launch(data.path(), &["--seat", "ilse"]);
    let reopened = again.sees("The scene has ended.");
    again.leaves();

    assert_eq!(migrated, "5");
    for (seen, told) in [
        (&resumed, "Ilse Varrow: \"Hold the lantern high, Garrow.\""),
        (&resumed, "Halfway across, the guide rope snaps."),
        (
            &resumed,
            "Needs your response (decision 2): The raft is drifting toward the weir.",
        ),
        (&before, "Hold the lantern high, Garrow."),
        (
            &before,
            "Ilse Varrow acts: Pay the ferryman and cross tonight.",
        ),
        (
            &chose,
            "Ilse Varrow acts: Drive the pole into the riverbed and steer for the far bank.",
        ),
        (&chose, "The pole bites."),
        (&after, "The pole bites."),
        (&reopened, "The pole bites."),
    ] {
        assert!(seen.contains(told), "{told:?} in:\n{seen}");
    }
}
