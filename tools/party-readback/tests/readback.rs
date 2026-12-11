use std::{
    fs::File,
    io::Write,
    path::Path,
    process::{Command, Output},
};

use tempfile::tempdir;
use zip::{ZipWriter, write::SimpleFileOptions};

const PRIVATE: &str = "invented-gm-revelation";

fn make_archive(path: &Path, documents: &[(&str, &[u8])]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    for (name, body) in documents {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body).unwrap();
    }
    zip.finish().unwrap();
}

fn inspect(path: &Path) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_party-readback"))
        .arg(path)
        .output()
        .unwrap();
    for stream in [&out.stdout, &out.stderr] {
        assert!(!String::from_utf8_lossy(stream).contains(PRIVATE));
    }
    out
}

#[test]
fn inventories_audiences_and_sections_using_only_fixed_output() {
    let dir = tempdir().unwrap();
    let path = dir.path().join(PRIVATE);
    let dossier = format!(
        "# {PRIVATE}\n## Character sheet\nStats\n## Speech bank\n### {PRIVATE}\nA sample line."
    );
    let gm_name = format!("party/gm/{PRIVATE}.md");
    make_archive(
        &path,
        &[
            (&gm_name, PRIVATE.as_bytes()),
            ("party/shared/history.md", b"Common history"),
            ("party/players/first.md", dossier.as_bytes()),
            ("party/players/second.md", dossier.as_bytes()),
        ],
    );
    let out = inspect(&path);
    assert!(out.status.success());
    assert_eq!(out.stdout, b"PC dossiers: 2\nShared documents: 1\nGM documents: 1\nDossiers with a sheet section: 2\nDossiers with a speech bank: 2\n");
    assert!(out.stderr.is_empty());
}

#[test]
fn empty_sections_and_example_headings_do_not_count() {
    let dir = tempdir().unwrap();
    let path = dir.path().join(PRIVATE);
    make_archive(&path, &[
        ("players/one.md", b"```\n## Speech bank\nHello\n```\n> ## Speech bank\n> A quoted example\n\n## Character sheet\n### A heading only\n## Other\nSome text"),
        ("shared/history.md", b"Common history"),
        ("gm/notes.md", PRIVATE.as_bytes()),
    ]);
    let out = inspect(&path);
    assert!(!out.status.success());
    assert_eq!(out.stdout, b"PC dossiers: 1\nShared documents: 1\nGM documents: 1\nDossiers with a sheet section: 0\nDossiers with a speech bank: 0\n");
    assert_eq!(out.stderr, b"Party inventory incomplete.\n");
}

#[test]
fn missing_corrupt_and_unrecognized_inputs_have_content_free_errors() {
    let dir = tempdir().unwrap();
    let path = dir.path().join(PRIVATE);
    let check_error = |expected: &[u8]| {
        let out = inspect(&path);
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert_eq!(out.stderr, expected);
    };
    check_error(b"Could not read the party archive.\n");
    std::fs::write(&path, PRIVATE).unwrap();
    check_error(b"Could not read the party archive.\n");
    make_archive(&path, &[(PRIVATE, PRIVATE.as_bytes())]);
    check_error(b"Unrecognized party archive layout.\n");
    make_archive(&path, &[("players/sample.md", &[0xff])]);
    check_error(b"Could not read the party archive.\n");
}
