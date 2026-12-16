//! The faces the window ships, built into the program: Alegreya for what is said, Kreon
//! for names and Atkinson Hyperlegible Next for the table's own words. No face of the
//! system is used. A character that no shipped face holds would draw as nothing, so the
//! window shows a visible replacement for it instead.

use bevy::prelude::*;
use bevy::text::{FontSource, FontWeight};
use skrifa::{FontRef, MetadataProvider};

/// Each shipped face: its file in `window/fonts`, which `SHA256SUMS` there holds.
pub const FILES: [(&str, &[u8]); 4] = [
    (
        "Alegreya[wght].ttf",
        include_bytes!("../fonts/Alegreya[wght].ttf"),
    ),
    (
        "Alegreya-Italic[wght].ttf",
        include_bytes!("../fonts/Alegreya-Italic[wght].ttf"),
    ),
    ("Kreon-wght.ttf", include_bytes!("../fonts/Kreon-wght.ttf")),
    (
        "AtkinsonHyperlegibleNext-wght.ttf",
        include_bytes!("../fonts/AtkinsonHyperlegibleNext-wght.ttf"),
    ),
];

/// The families, by the names the faces carry.
pub const SPOKEN: &str = "Alegreya";
pub const NAMES: &str = "Kreon";
pub const TABLE: &str = "Atkinson Hyperlegible Next";

/// What stands for a character no shipped face holds, in order of preference: the first
/// that a shipped face holds is used.
const REPLACEMENTS: [char; 3] = ['\u{FFFD}', '\u{25A1}', '?'];

/// The shipped faces, added to the app's fonts, and which characters they hold.
#[derive(Resource)]
pub struct Faces {
    /// Kept so the fonts stay loaded.
    _handles: Vec<Handle<Font>>,
    replacement: char,
}

impl Faces {
    /// Add every shipped face to `app`'s fonts.
    pub fn add(app: &mut App) {
        let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
        let handles = FILES
            .iter()
            .map(|(_, bytes)| fonts.add(Font::from_bytes(bytes.to_vec())))
            .collect();
        let replacement = REPLACEMENTS
            .into_iter()
            .find(|candidate| held(*candidate))
            .unwrap_or('?');
        app.insert_resource(Self {
            _handles: handles,
            replacement,
        });
    }

    /// `text` as the window draws it: each character that no shipped face holds is
    /// replaced by one they hold, so it shows rather than vanishing.
    pub fn shown(&self, text: &str) -> String {
        text.chars()
            .map(|character| {
                if character.is_whitespace() || character.is_control() || held(character) {
                    character
                } else {
                    self.replacement
                }
            })
            .collect()
    }
}

/// Whether a shipped face holds `character`.
pub fn held(character: char) -> bool {
    FILES.iter().any(|(_, bytes)| {
        FontRef::new(bytes).is_ok_and(|face| face.charmap().map(character).is_some())
    })
}

/// The family name a shipped face carries, as Bevy's text layout registers it: its
/// typographic family name, or its family name when it has none.
pub fn family(bytes: &[u8]) -> Option<String> {
    use skrifa::string::StringId;
    let face = FontRef::new(bytes).ok()?;
    let name = face
        .localized_strings(StringId::TYPOGRAPHIC_FAMILY_NAME)
        .english_or_first()
        .or_else(|| {
            face.localized_strings(StringId::FAMILY_NAME)
                .english_or_first()
        })?;
    Some(name.chars().collect())
}

/// How text is set: its family, size, weight and slant.
#[derive(Clone, Copy)]
pub struct Set {
    pub family: &'static str,
    pub size: f32,
    pub weight: u16,
    pub italic: bool,
}

impl Set {
    pub const fn new(family: &'static str, size: f32, weight: u16) -> Self {
        Self {
            family,
            size,
            weight,
            italic: false,
        }
    }

    pub const fn italic(self) -> Self {
        Self {
            italic: true,
            ..self
        }
    }

    /// The same, at `scale` times its size.
    pub const fn scaled(self, scale: f32) -> Self {
        Self {
            size: self.size * scale,
            ..self
        }
    }

    /// The same, at `weight`.
    pub const fn weighing(self, weight: u16) -> Self {
        Self { weight, ..self }
    }

    /// The font, with the other shipped faces after it for a character it lacks.
    pub fn font(self) -> TextFont {
        let others: Vec<FontSource> = [SPOKEN, TABLE, NAMES]
            .into_iter()
            .filter(|family| *family != self.family)
            .map(FontSource::family)
            .collect();
        let mut sources = vec![FontSource::family(self.family)];
        sources.extend(others);
        TextFont {
            font: FontSource::List(sources),
            font_size: bevy::text::FontSize::Px(self.size),
            weight: FontWeight(self.weight),
            style: if self.italic {
                bevy::text::FontStyle::Italic
            } else {
                bevy::text::FontStyle::Normal
            },
            ..default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::collections::BTreeMap;
    use std::path::Path;

    /// The digests `SHA256SUMS` records, by file.
    fn recorded() -> BTreeMap<String, String> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts");
        std::fs::read_to_string(folder.join("SHA256SUMS"))
            .unwrap()
            .lines()
            .map(|line| {
                let (digest, file) = line.split_once("  ").unwrap();
                (file.to_owned(), digest.to_owned())
            })
            .collect()
    }

    fn digest(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[test]
    fn each_face_the_window_draws_with_is_the_one_shipped_with_its_licence_and_digest() {
        let recorded = recorded();
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts");
        for (file, bytes) in FILES {
            assert_eq!(
                recorded.get(file),
                Some(&digest(bytes)),
                "{file} is drawn with as SHA256SUMS records it"
            );
        }
        for licence in [
            "Alegreya-OFL.txt",
            "Kreon-OFL.txt",
            "AtkinsonHyperlegibleNext-OFL.txt",
        ] {
            let text = std::fs::read(folder.join(licence)).unwrap();
            assert_eq!(recorded.get(licence), Some(&digest(&text)), "{licence}");
            assert!(
                String::from_utf8(text)
                    .unwrap()
                    .contains("SIL OPEN FONT LICENSE Version 1.1"),
                "{licence} is the SIL Open Font License"
            );
        }
        assert_eq!(recorded.len(), FILES.len() + 3, "Nothing else is recorded");
    }

    #[test]
    fn the_families_the_window_names_are_the_ones_the_shipped_faces_carry() {
        let families: Vec<Option<String>> = FILES.iter().map(|(_, bytes)| family(bytes)).collect();
        let named = |name: &str| Some(name.to_owned());
        assert_eq!(
            families,
            [named(SPOKEN), named(SPOKEN), named(NAMES), named(TABLE)]
        );
    }

    #[test]
    fn curly_quotes_dashes_and_accented_letters_are_drawn_and_a_character_no_face_holds_shows_as_a_replacement()
     {
        let drawn = "\u{201c}Don\u{2019}t\u{201d} \u{2018}a\u{2019} \u{2013} \u{2014} \u{2026} é è ê ë à â ç ñ ö ü ß Æ œ";
        for character in drawn.chars().filter(|c| !c.is_whitespace()) {
            assert!(
                held_by(FILES[0].1, character),
                "Alegreya holds {character:?}"
            );
        }
        let faces = Faces {
            _handles: Vec::new(),
            replacement: REPLACEMENTS.into_iter().find(|c| held(*c)).unwrap(),
        };
        assert_eq!(
            faces.shown(drawn),
            drawn,
            "Nothing a face holds is replaced"
        );
        // A Han character and an emoji, which no shipped face holds.
        let unheld = "a\u{4E2D}b\u{1F600}c";
        let shown = faces.shown(unheld);
        let replacement = faces.replacement;
        assert_eq!(shown, format!("a{replacement}b{replacement}c"));
        assert!(held(replacement), "The replacement is itself drawn");
    }

    fn held_by(bytes: &[u8], character: char) -> bool {
        FontRef::new(bytes).is_ok_and(|face| face.charmap().map(character).is_some())
    }
}
