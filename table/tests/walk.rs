//! The one walk of a folder that the tests' checks read, `support::files::walk`: what the
//! table keeps, the files a session is given, the tmux servers that run, a Codex seat's
//! profile and the keys in a seat's home. It fails naming what it cannot read, where a walk
//! that skipped it would pass on input it never saw (#133).

mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use support::files::{Held, walk};
use support::pause::words_in_home;

#[test]
fn the_walk_holds_each_file_by_its_kind_and_does_not_follow_a_link() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("root");
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(root.join("inner")).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(root.join("inner/store"), "a store").unwrap();
    std::fs::write(elsewhere.join("beyond"), "not under the root").unwrap();
    std::os::unix::fs::symlink(&elsewhere, root.join("link")).unwrap();
    let _listening = std::os::unix::net::UnixListener::bind(root.join("socket")).unwrap();
    assert_eq!(
        walk(&root),
        vec![
            (root.join("inner/store"), Held::Bytes(b"a store".to_vec())),
            (root.join("link"), Held::Link(elsewhere)),
            (root.join("socket"), Held::Socket),
        ]
    );
}

#[test]
fn the_walk_fails_with_the_path_of_a_folder_it_cannot_list() {
    let dir = tempfile::tempdir().unwrap();
    let inner = dir.path().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    fails_naming(&inner, 0o700, || walk(dir.path()));
}

#[test]
fn the_walk_fails_with_the_path_of_a_file_it_cannot_read() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("inner/store");
    std::fs::create_dir_all(store.parent().unwrap()).unwrap();
    std::fs::write(&store, "a store").unwrap();
    fails_naming(&store, 0o600, || walk(dir.path()));
}

/// The kernel gives each entry's kind with the listing on the filesystems these tests run
/// on, so the walk cannot be made to fail reading one: the step it takes for each entry is
/// given the failure instead.
#[test]
fn the_walk_fails_with_the_path_of_an_entry_whose_kind_it_cannot_read() {
    let path = Path::new("/an/entry");
    let failed = std::panic::catch_unwind(|| {
        Held::of(path, Err(std::io::Error::other("no kind for this entry")))
    });
    failure_names(failed, path);
}

#[test]
fn the_check_for_keys_in_a_seats_home_fails_with_the_path_of_a_home_that_does_not_exist() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let failed = std::panic::catch_unwind(|| words_in_home(&home, &[], &["sk-proj"]));
    failure_names(failed, &home);
}

/// With `path` closed to everyone, `walks` fails and names `path`. `path` gets `mode` back
/// afterwards, so its scratch folder can be removed.
fn fails_naming(path: &Path, mode: u32, walks: impl FnOnce() -> Vec<(PathBuf, Held)>) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let opened = std::fs::File::open(path);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(walks));
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    assert!(
        opened.is_err(),
        "This user can open {} with no permissions, so the test shows nothing",
        path.display()
    );
    failure_names(failed, path);
}

/// `failed` is a failure that names `path`.
fn failure_names<T: std::fmt::Debug>(failed: std::thread::Result<T>, path: &Path) {
    let Err(failure) = failed else {
        panic!("{} was passed over as {failed:?}", path.display());
    };
    let said = failure
        .downcast_ref::<String>()
        .expect("The walk failed without saying why");
    assert!(
        said.contains(&path.display().to_string()),
        "The failure does not name {}: {said:?}",
        path.display()
    );
}
