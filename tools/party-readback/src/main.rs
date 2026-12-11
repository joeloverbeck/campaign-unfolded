use std::{env, fs::File, io::Read, path::Path, process::ExitCode};

use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
use zip::ZipArchive;

const MAX_BYTES: u64 = 32 * 1024 * 1024;
const UNREADABLE: &str = "Could not read the party archive.";
const LAYOUT: &str = "Unrecognized party archive layout.";
const LIMIT: &str = "Party archive exceeds the inspection limit.";

#[derive(Default)]
struct Inventory {
    players: usize,
    shared: usize,
    gm: usize,
    sheets: usize,
    speech_banks: usize,
}

// Inspect only the two authored section labels. Heading text itself is never evidence
// of content, and quoted examples inside a code block cannot introduce a section.
fn dossier_sections(markdown: &str) -> (bool, bool) {
    let (mut sheet, mut speech) = (false, false);
    let mut heading = String::new();
    let mut depth = 0usize;
    let mut events = Parser::new(markdown);
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::Heading { level, .. }) if depth == 0 => {
                if level <= HeadingLevel::H2 {
                    heading.clear();
                }
                for part in events.by_ref() {
                    match part {
                        Event::End(TagEnd::Heading(_)) => break,
                        Event::Text(text) | Event::Code(text) if level == HeadingLevel::H2 => {
                            heading.push_str(&text);
                        }
                        _ => {}
                    }
                }
            }
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            Event::Text(text) | Event::Code(text) if !text.trim().is_empty() => {
                match heading.trim() {
                    "Character sheet" => sheet = true,
                    "Speech bank" => speech = true,
                    _ => {}
                }
            }
            _ => {}
        }
    }
    (sheet, speech)
}

fn inspect(path: &Path) -> Result<Inventory, &'static str> {
    let file = File::open(path).map_err(|_| UNREADABLE)?;
    if file.metadata().map_err(|_| UNREADABLE)?.len() > MAX_BYTES {
        return Err(LIMIT);
    }
    let mut archive = ZipArchive::new(file).map_err(|_| UNREADABLE)?;
    let mut inventory = Inventory::default();
    let mut remaining = MAX_BYTES;
    let mut archive_root = None;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|_| UNREADABLE)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.enclosed_name().ok_or(LAYOUT)?;
        if !entry.is_file() || name.extension().is_none_or(|ext| ext != "md") {
            return Err(LAYOUT);
        }
        let folder = name.parent().ok_or(LAYOUT)?;
        let root = folder.parent().ok_or(LAYOUT)?;
        if !root
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
            || archive_root.get_or_insert_with(|| root.to_owned()) != root
        {
            return Err(LAYOUT);
        }
        let audience = folder.file_name().and_then(|s| s.to_str()).ok_or(LAYOUT)?;
        match audience {
            "gm" => inventory.gm += 1,
            "shared" => inventory.shared += 1,
            "players" => {
                if entry.size() > remaining {
                    return Err(LIMIT);
                }
                let mut markdown = String::new();
                entry
                    .take(remaining + 1)
                    .read_to_string(&mut markdown)
                    .map_err(|_| UNREADABLE)?;
                remaining = remaining.checked_sub(markdown.len() as u64).ok_or(LIMIT)?;
                let (sheet, speech) = dossier_sections(&markdown);
                inventory.players += 1;
                inventory.sheets += usize::from(sheet);
                inventory.speech_banks += usize::from(speech);
            }
            _ => return Err(LAYOUT),
        }
    }
    Ok(inventory)
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(path) = args.next().filter(|_| args.next().is_none()) else {
        eprintln!("Usage: party-readback PRIVATE_ZIP");
        return ExitCode::FAILURE;
    };
    match inspect(Path::new(&path)) {
        Ok(i) => {
            println!(
                "PC dossiers: {}\nShared documents: {}\nGM documents: {}\nDossiers with a sheet section: {}\nDossiers with a speech bank: {}",
                i.players, i.shared, i.gm, i.sheets, i.speech_banks
            );
            if i.players > 0
                && i.shared > 0
                && i.gm > 0
                && i.sheets == i.players
                && i.speech_banks == i.players
            {
                ExitCode::SUCCESS
            } else {
                eprintln!("Party inventory incomplete.");
                ExitCode::FAILURE
            }
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
