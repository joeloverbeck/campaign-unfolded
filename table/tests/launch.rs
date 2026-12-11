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
    let hearers = out.find("Who can hear you: Garrow Teague.").expect(&out);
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
