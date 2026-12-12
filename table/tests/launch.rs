//! The text table as the owner launches it from a clean checkout.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

fn play(args: &[&str], data: &std::path::Path, typed: &str) -> String {
    let mut table = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
        .args(args)
        .env("XDG_DATA_HOME", data)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("The table starts");
    table
        .stdin
        .take()
        .unwrap()
        .write_all(typed.as_bytes())
        .unwrap();
    let ended = table.wait_with_output().unwrap();
    let out = String::from_utf8(ended.stdout).unwrap();
    let err = String::from_utf8(ended.stderr).unwrap();
    assert!(ended.status.success(), "{out}\n{err}");
    out
}

#[test]
fn the_owner_sees_their_seat_before_typing_and_then_plays_the_decision() {
    let data = tempfile::tempdir().unwrap();

    let out = play(&["--pc", "ilse"], data.path(), "/choose 1\n/quit\n");

    let seat = out.find("You are playing Ilse Varrow.").expect(&out);
    let hearers = out
        .find("Who can hear you: Garrow Teague, Maren Esk and the GM.")
        .expect(&out);
    let question = out
        .find("The ferryman offers to take one passenger across tonight")
        .expect(&out);
    let consequence = out
        .find("Halfway across, the guide rope snaps.")
        .expect(&out);
    let follow_up = out
        .find("The raft is drifting toward the weir. What does Ilse do?")
        .expect(&out);
    assert!(seat < consequence && hearers < consequence && question < consequence);
    assert!(consequence < follow_up, "{out}");
}

#[test]
fn the_table_is_kept_privately_outside_the_checkout_and_resumes() {
    let data = tempfile::tempdir().unwrap();
    play(&["--pc", "ilse"], data.path(), "/choose 2\n");

    let resumed = play(&["--pc", "ilse"], data.path(), "");

    let folder = data.path().join("campaign-unfolded");
    let store = folder.join("original-scene.sqlite");
    let mode =
        |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&store), 0o600);
    assert!(
        resumed.contains("torches gather on the far bank"),
        "{resumed}"
    );
    assert!(
        resumed.contains("The horn sounds again. What does Ilse do?"),
        "{resumed}"
    );
}

#[test]
fn the_owner_cannot_play_a_seat_they_handed_over() {
    let data = tempfile::tempdir().unwrap();
    play(
        &["--pc", "garrow", "--hand-over", "ilse"],
        data.path(),
        "/quit\n",
    );

    let refused = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
        .args(["--pc", "ilse"])
        .env("XDG_DATA_HOME", data.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();

    let said = String::from_utf8(refused.stderr).unwrap();
    assert!(!refused.status.success(), "{said}");
    assert!(
        said.contains("Ilse Varrow is handed over. Play another seat with --seat."),
        "{said}"
    );
}

#[test]
fn handing_over_the_owners_own_pc_is_refused_and_leaves_it_theirs() {
    let data = tempfile::tempdir().unwrap();
    let refused = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
        .args(["--pc", "ilse", "--hand-over", "ilse"])
        .env("XDG_DATA_HOME", data.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();

    let still_hers = play(&["--pc", "ilse"], data.path(), "/quit\n");

    let said = String::from_utf8(refused.stderr).unwrap();
    assert!(!refused.status.success(), "{said}");
    assert!(
        said.contains("You play ilse. Hand over another seat."),
        "{said}"
    );
    assert!(
        still_hers.contains("You are playing Ilse Varrow."),
        "{still_hers}"
    );
}

#[test]
fn a_second_table_on_the_same_store_is_refused_before_it_changes_anything() {
    let data = tempfile::tempdir().unwrap();
    let mut first = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
        .args(["--pc", "ilse"])
        .env("XDG_DATA_HOME", data.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let socket = data.path().join("campaign-unfolded/original-scene.sock");
    let started = std::time::Instant::now();
    while !socket.exists() {
        assert!(
            started.elapsed().as_secs() < 20,
            "The first table never listened"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    let second = Command::new(env!("CARGO_BIN_EXE_campaign-table"))
        .args(["--pc", "garrow", "--hand-over", "ilse"])
        .env("XDG_DATA_HOME", data.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    first.stdin.take().unwrap().write_all(b"/quit\n").unwrap();
    assert!(first.wait().unwrap().success());
    let still_hers = play(&["--pc", "ilse"], data.path(), "/quit\n");

    let said = String::from_utf8(second.stderr).unwrap();
    assert!(!second.status.success(), "{said}");
    assert!(said.contains("a table already runs at"), "{said}");
    assert!(
        still_hers.contains("You are playing Ilse Varrow."),
        "{still_hers}"
    );
}
