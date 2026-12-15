//! Every declaration of an unfolded-tabletop package, and the workspace's `wgpu-hal` patch,
//! names one full commit: the shared `shared_pins` check, over every manifest in the
//! repository that declares one. The table's tests run it, so hosted CI holds it too.

use std::path::{Path, PathBuf};

/// The repository's Cargo manifests that declare anything from unfolded-tabletop, outside
/// build output.
fn manifests(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy();
            if path.is_dir() {
                if !matches!(name.as_ref(), "target" | ".git" | ".claude") {
                    folders.push(path);
                }
            } else if name == "Cargo.toml"
                && std::fs::read_to_string(&path)
                    .unwrap()
                    .to_lowercase()
                    .contains(unfolded_dev_tools::shared_pins::REPOSITORY)
            {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn every_manifest_names_one_full_commit_of_unfolded_tabletop() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let manifests = manifests(root);
    let named: Vec<String> = manifests
        .iter()
        .map(|path| path.strip_prefix(root).unwrap().display().to_string())
        .collect();
    assert_eq!(
        named,
        ["Cargo.toml", "table/Cargo.toml", "window/Cargo.toml"],
        "The workspace root's patch, the table's packages and the window's"
    );
    match unfolded_dev_tools::shared_pins::check_files(&manifests) {
        Ok(summary) => println!("{summary}"),
        Err(failure) => panic!("{failure}"),
    }
}
