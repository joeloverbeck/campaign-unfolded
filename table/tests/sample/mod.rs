//! The repository's public sample of the private rehearsal in free play's form, in
//! `tests/free-play-rehearsal`: a situation for the three stand-in characters of the public
//! scene of free play, a second that starts with them apart, and a party archive invented for
//! this repository, which a test packs outside the checkout as the owner keeps theirs.

use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The public sample, as the repository keeps it.
pub fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/free-play-rehearsal")
}

/// The sample's situation, as the repository keeps it.
pub fn situation() -> Value {
    situation_in("situation.json")
}

/// The situation in `file`, beside the sample's own and of the same archive.
pub fn situation_in(file: &str) -> Value {
    let text = std::fs::read_to_string(sample().join(file)).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// The document of the sample's archive at `path`, under its `party` folder.
pub fn document(path: &str) -> String {
    std::fs::read_to_string(sample().join("party").join(path)).unwrap()
}

/// The paragraphs and quotations of `markdown`: each line that is neither blank nor a
/// heading. The sample writes each on one line.
pub fn lines(markdown: &str) -> Vec<String> {
    markdown
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// The lines of `markdown` under the heading `heading`, up to the next heading. The heading
/// must be there and have lines under it, so that a check on them can fail.
pub fn section(markdown: &str, heading: &str) -> Vec<String> {
    let under: String = markdown
        .lines()
        .skip_while(|line| line.trim() != heading)
        .skip(1)
        .take_while(|line| !line.starts_with('#'))
        .map(|line| format!("{line}\n"))
        .collect();
    let found = lines(&under);
    assert!(
        !found.is_empty(),
        "No lines under {heading:?} in:\n{markdown}"
    );
    found
}

/// Write `situation` to `situation.json` in `dir`, and the sample's archive beside it, at
/// `party.zip`, where the sample's situation names it.
pub fn pack(dir: &Path, situation: &Value) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(dir.join("party.zip")).unwrap());
    for folder in ["players", "shared", "gm"] {
        let mut names: Vec<String> = std::fs::read_dir(sample().join("party").join(folder))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        for name in names {
            zip.start_file(
                format!("party/{folder}/{name}"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(document(&format!("{folder}/{name}")).as_bytes())
                .unwrap();
        }
    }
    zip.finish().unwrap();
    std::fs::write(
        dir.join("situation.json"),
        serde_json::to_string_pretty(situation).unwrap(),
    )
    .unwrap();
}
