//! `campaign-table`: the owner's text table for the original scene.

use campaign_table::{Console, Table};
use std::fs::{DirBuilder, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: campaign-table [--pc ilse|garrow] [--store PATH]

Plays the original scene at a text table. The table is kept in PATH, by default
$XDG_DATA_HOME/campaign-unfolded/original-scene.sqlite, and resumes from it.";

fn main() -> ExitCode {
    match play() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("campaign-table: {message}");
            ExitCode::FAILURE
        }
    }
}

fn play() -> Result<(), String> {
    let mut pc = "ilse".to_owned();
    let mut store = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--pc" => pc = args.next().ok_or(USAGE)?,
            "--store" => store = Some(PathBuf::from(args.next().ok_or(USAGE)?)),
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(USAGE.to_owned()),
        }
    }
    if campaign_table::scene::ORIGINAL.pc(&pc).is_none() {
        return Err(format!("the scene has no PC {pc}\n{USAGE}"));
    }
    let store = match store {
        Some(store) => store,
        None => private_data()?.join("original-scene.sqlite"),
    };
    if let Some(folder) = store
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)
            .map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
    }
    let mut table = Table::open(&store).map_err(|error| error.to_string())?;
    std::fs::set_permissions(&store, Permissions::from_mode(0o600))
        .map_err(|error| format!("cannot keep {} private: {error}", store.display()))?;
    println!("The table is kept in {}.\n", store.display());
    Console::new(&pc)
        .run(
            &mut table,
            std::io::stdin().lock(),
            std::io::stdout().lock(),
        )
        .map_err(|error| error.to_string())
}

/// Campaign Unfolded's private data folder.
fn private_data() -> Result<PathBuf, String> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|data| !data.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .ok_or("neither XDG_DATA_HOME nor HOME is set; give --store PATH")?;
    Ok(data.join("campaign-unfolded"))
}
