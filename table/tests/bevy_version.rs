//! The workspace's `Cargo.lock` holds the window's Bevy at one version, and one wgpu with
//! `wgpu-hal` from unfolded-tabletop's patch: the shared `bevy_version` check, which
//! unfolded-tabletop's ADR 0001 ("Keep every game on the newest Bevy") asks every game that
//! draws with Bevy to run. The window's exact `bevy` requirement holds only the `bevy`
//! package, so Bevy's other packages could stay at another release. The table's tests run
//! the check beside `shared_pins`, so hosted CI holds it too without building Bevy.

use std::path::Path;
use unfolded_dev_tools::{bevy_version, shared_pins::REPOSITORY};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

/// The version the window's `bevy` requirement names exactly.
fn windows_bevy() -> String {
    let manifest = std::fs::read_to_string(root().join("window/Cargo.toml")).unwrap();
    let prefix = "bevy = { version = \"=";
    let line = manifest
        .lines()
        .find(|line| line.starts_with(prefix))
        .expect("the window requires one exact bevy");
    let rest = &line[prefix.len()..];
    rest[..rest.find('"').unwrap()].to_owned()
}

#[test]
fn the_lockfile_holds_the_windows_bevy_and_one_wgpu_with_the_shared_patch() {
    let bevy = windows_bevy();
    let lockfile = root().join("Cargo.lock");
    match bevy_version::check_file(&lockfile) {
        // A lockfile without Bevy passes the check with nothing compared, so the summary
        // must name the window's.
        Ok(summary) => {
            println!("{summary}");
            assert!(summary.contains(&format!(": Bevy {bevy} in ")), "{summary}");
            assert!(
                summary.ends_with(&format!(", with wgpu-hal from {REPOSITORY}")),
                "{summary}"
            );
        }
        Err(failure) => panic!("{failure}"),
    }
}

#[test]
fn the_check_refuses_this_lockfile_with_a_second_bevy_or_a_bevy_package_left_behind() {
    let lockfile = std::fs::read_to_string(root().join("Cargo.lock")).unwrap();
    let bevy = windows_bevy();
    let other = format!("{}.999", bevy.rsplit_once('.').unwrap().0);

    // A second `bevy`, as a plugin built for another release brings.
    let second = format!(
        "{lockfile}\n[[package]]\nname = \"bevy\"\nversion = \"{other}\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n"
    );
    let refused = bevy_version::check("Cargo.lock", &second).unwrap_err();
    assert!(
        refused.contains(&format!("bevy is at 2 versions: {bevy}, {other}")),
        "{refused}"
    );

    // One of Bevy's packages at another patch release, as a move that missed it leaves.
    let entry =
        |version: &str| format!("[[package]]\nname = \"bevy_ecs\"\nversion = \"{version}\"");
    assert_eq!(
        lockfile.matches(&entry(&bevy)).count(),
        1,
        "bevy_ecs {bevy}"
    );
    let behind = lockfile.replace(&entry(&bevy), &entry(&other));
    let refused = bevy_version::check("Cargo.lock", &behind).unwrap_err();
    assert!(
        refused.contains(&format!("are at {other}, not at bevy's {bevy}: bevy_ecs")),
        "{refused}"
    );
}
