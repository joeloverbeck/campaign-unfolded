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
