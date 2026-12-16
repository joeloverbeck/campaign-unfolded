//! How the window looks: its theme and its text size. The owner switches them from the
//! rail and from the keyboard. The window keeps them in the table's private data folder,
//! readable by the owner alone, so a reopened window has them. It starts dark, at the text
//! size the selected direction draws.
//!
//! The keyboard's keys are the usual chords: Ctrl and `+` or `=` makes the text larger,
//! Ctrl and `-` smaller, on the main keys or the keypad, and Ctrl and T switches the theme.
//! Each takes Ctrl, so none of them is a key that types.

use crate::chords::Held;
use crate::theme::Theme;
use bevy::input::keyboard::{KeyboardFocusLost, KeyboardInput};
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The text sizes, in steps, as scales of the size the selected direction draws.
pub const SIZES: [f32; 6] = [0.875, 1.0, 1.125, 1.25, 1.375, 1.5];
/// The step the window starts at: the selected direction's own size.
const FIRST: usize = 1;

/// The window's theme and text size.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub theme: Theme,
    /// The step of `SIZES`.
    size: usize,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            size: FIRST,
        }
    }
}

impl Look {
    /// The text size, as a scale of the size the selected direction draws.
    pub fn scale(self) -> f32 {
        SIZES[self.size]
    }

    pub fn smallest(self) -> bool {
        self.size == 0
    }

    pub fn largest(self) -> bool {
        self.size + 1 == SIZES.len()
    }

    /// The look once `control` is pressed. A text size at its end stays there.
    pub fn pressed(self, control: Control) -> Self {
        match control {
            Control::Smaller => Self {
                size: self.size.saturating_sub(1),
                ..self
            },
            Control::Larger => Self {
                size: (self.size + 1).min(SIZES.len() - 1),
                ..self
            },
            Control::Light => Self {
                theme: Theme::Light,
                ..self
            },
            Control::Dark => Self {
                theme: Theme::Dark,
                ..self
            },
        }
    }

    /// The look at the text size nearest `scale`.
    fn at_scale(self, scale: f32) -> Self {
        let size = (0..SIZES.len())
            .min_by(|one, other| {
                (SIZES[*one] - scale)
                    .abs()
                    .total_cmp(&(SIZES[*other] - scale).abs())
            })
            .unwrap_or(FIRST);
        Self { size, ..self }
    }
}

/// The rail's controls of the look.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Smaller,
    Larger,
    Light,
    Dark,
}

impl Control {
    /// In the order the rail shows them.
    pub const ALL: [Self; 4] = [Self::Smaller, Self::Larger, Self::Light, Self::Dark];

    /// The choice an agent at the window's seat names to press it.
    pub fn choice(self) -> &'static str {
        match self {
            Self::Smaller => "text-smaller",
            Self::Larger => "text-larger",
            Self::Light => "theme-light",
            Self::Dark => "theme-dark",
        }
    }

    /// The words it shows.
    pub fn label(self) -> &'static str {
        match self {
            Self::Smaller => "A\u{2212}",
            Self::Larger => "A+",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// A click on one of the rail's controls of the look.
pub fn press(event: On<PointerClick>, controls: Query<&Control>, mut look: ResMut<Look>) {
    if event.button != PointerButton::Primary {
        return;
    }
    if let Ok(control) = controls.get(event.entity) {
        let pressed = look.pressed(*control);
        look.set_if_neq(pressed);
    }
}

/// The keyboard's keys of the look, each a chord with Ctrl, followed in the order they came.
pub fn keys(
    mut keys: MessageReader<KeyboardInput>,
    mut lost: MessageReader<KeyboardFocusLost>,
    mut held: Local<Held>,
    mut look: ResMut<Look>,
) {
    if lost.read().count() > 0 {
        held.clear();
    }
    for code in held.chords(keys.read()) {
        let control = match code {
            KeyCode::Equal | KeyCode::NumpadAdd => Control::Larger,
            KeyCode::Minus | KeyCode::NumpadSubtract => Control::Smaller,
            KeyCode::KeyT => match look.theme.other() {
                Theme::Dark => Control::Dark,
                Theme::Light => Control::Light,
            },
            _ => continue,
        };
        let pressed = look.pressed(control);
        look.set_if_neq(pressed);
    }
}

/// Where the window keeps its look: a file in the table's private data folder.
#[derive(Resource)]
pub struct Kept {
    path: PathBuf,
}

/// The file's name.
pub const FILE: &str = "window-look.json";

/// The look as the file holds it: the text size as its scale, so a change of the steps
/// keeps the nearest.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    theme: Theme,
    text_size: f32,
}

impl Kept {
    /// The look kept in `folder`, the table's private data folder.
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            path: folder.join(FILE),
        }
    }

    /// The look kept there: the window's first look when none is kept yet, and why not
    /// when what is kept cannot be read.
    pub fn read(&self) -> Result<Look, String> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Look::default());
            }
            Err(error) => return Err(format!("cannot read {}: {error}", self.path.display())),
        };
        let stored: Stored = serde_json::from_str(&text).map_err(|error| {
            format!(
                "{} holds no look of the window: {error}",
                self.path.display()
            )
        })?;
        Ok(Look {
            theme: stored.theme,
            ..Look::default()
        }
        .at_scale(stored.text_size))
    }

    /// Keep `look`, readable by the owner alone.
    pub fn write(&self, look: Look) -> Result<(), String> {
        let stored = Stored {
            theme: look.theme,
            text_size: look.scale(),
        };
        let text = serde_json::to_string(&stored).map_err(|error| error.to_string())?;
        campaign_table::private::write(&self.path, &format!("{text}\n"))
    }
}

/// Keep the look whenever the owner changes it.
pub fn keep(look: Res<Look>, kept: Res<Kept>) {
    if look.is_changed()
        && !look.is_added()
        && let Err(error) = kept.write(*look)
    {
        warn!("The window cannot keep its theme and text size: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::ButtonState;
    use bevy::input::InputPlugin;
    use bevy::input::keyboard::{Key, KeyboardInput};
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn the_text_size_moves_in_steps_and_stays_at_its_ends() {
        let mut look = Look::default();
        assert_eq!(look.scale(), 1.0, "The window starts at the studies' size");
        assert_eq!(look.theme, Theme::Dark, "The window starts dark");
        let mut scales = vec![look.scale()];
        for _ in 0..SIZES.len() {
            look = look.pressed(Control::Larger);
            scales.push(look.scale());
        }
        assert_eq!(scales, [1.0, 1.125, 1.25, 1.375, 1.5, 1.5, 1.5]);
        assert!(look.largest());
        for _ in 0..SIZES.len() {
            look = look.pressed(Control::Smaller);
        }
        assert_eq!(look.scale(), 0.875);
        assert!(look.smallest());
        assert_eq!(look.pressed(Control::Light).theme, Theme::Light);
        assert_eq!(
            look.pressed(Control::Light).scale(),
            0.875,
            "A theme keeps the text size"
        );
    }

    /// The window's keys of the look in an app of their own, as Bevy's input reads a
    /// keyboard: each key named is pressed in turn, then all are released.
    fn after_chord(chord: &[KeyCode]) -> Look {
        let mut app = App::new();
        app.add_plugins(InputPlugin)
            .insert_resource(Look::default())
            .add_systems(Update, keys);
        app.update();
        for (state, codes) in [
            (ButtonState::Pressed, chord.to_vec()),
            (ButtonState::Released, chord.iter().rev().copied().collect()),
        ] {
            for code in codes {
                app.world_mut().write_message(KeyboardInput {
                    key_code: code,
                    logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
                    state,
                    text: None,
                    repeat: false,
                    window: Entity::PLACEHOLDER,
                });
                app.update();
            }
        }
        *app.world().resource::<Look>()
    }

    #[test]
    fn ctrl_and_plus_or_minus_move_the_text_size_a_step_and_ctrl_and_t_switches_the_theme() {
        let first = Look::default();
        for larger in [KeyCode::Equal, KeyCode::NumpadAdd] {
            assert_eq!(
                after_chord(&[KeyCode::ControlLeft, larger]),
                first.pressed(Control::Larger),
                "{larger:?}"
            );
        }
        for smaller in [KeyCode::Minus, KeyCode::NumpadSubtract] {
            assert_eq!(
                after_chord(&[KeyCode::ControlRight, smaller]),
                first.pressed(Control::Smaller),
                "{smaller:?}"
            );
        }
        assert_eq!(
            after_chord(&[KeyCode::ControlLeft, KeyCode::KeyT]).theme,
            Theme::Light
        );
        // Without Ctrl, the same keys type and change nothing.
        for key in [KeyCode::Equal, KeyCode::Minus, KeyCode::KeyT] {
            assert_eq!(after_chord(&[key]), first, "{key:?} alone");
        }
    }

    /// The look after `chord` comes in one frame, as a quick hand, a slow frame or xdotool
    /// gives it: each key named goes down in turn, then all come up, and the app updates once.
    fn after_quick_chord(chord: &[KeyCode]) -> Look {
        let mut app = App::new();
        app.add_plugins(InputPlugin)
            .insert_resource(Look::default())
            .add_systems(Update, keys);
        app.update();
        let pressed = chord.iter().map(|code| (*code, ButtonState::Pressed));
        let released = chord
            .iter()
            .rev()
            .map(|code| (*code, ButtonState::Released));
        for (code, state) in pressed.chain(released) {
            app.world_mut().write_message(KeyboardInput {
                key_code: code,
                logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
                state,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
        }
        app.update();
        *app.world().resource::<Look>()
    }

    #[test]
    fn a_chord_of_the_look_that_one_frame_takes_whole_still_changes_it() {
        let first = Look::default();
        for (chord, after) in [
            (
                [KeyCode::ControlLeft, KeyCode::Equal],
                first.pressed(Control::Larger),
            ),
            (
                [KeyCode::ControlRight, KeyCode::NumpadAdd],
                first.pressed(Control::Larger),
            ),
            (
                [KeyCode::ControlLeft, KeyCode::Minus],
                first.pressed(Control::Smaller),
            ),
            (
                [KeyCode::ControlLeft, KeyCode::KeyT],
                first.pressed(Control::Light),
            ),
        ] {
            assert_eq!(after_quick_chord(&chord), after, "{chord:?} in one frame");
        }
        // Ctrl that comes up before the key goes down holds nothing.
        let mut app = App::new();
        app.add_plugins(InputPlugin)
            .insert_resource(Look::default())
            .add_systems(Update, keys);
        for (code, state) in [
            (KeyCode::ControlLeft, ButtonState::Pressed),
            (KeyCode::ControlLeft, ButtonState::Released),
            (KeyCode::KeyT, ButtonState::Pressed),
            (KeyCode::KeyT, ButtonState::Released),
        ] {
            app.world_mut().write_message(KeyboardInput {
                key_code: code,
                logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
                state,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
        }
        app.update();
        assert_eq!(
            *app.world().resource::<Look>(),
            first,
            "T after Ctrl came up"
        );
    }

    #[test]
    fn the_look_is_kept_readable_by_the_owner_alone_and_read_back() {
        let folder = tempfile::tempdir().unwrap();
        let kept = Kept::in_folder(folder.path());
        assert_eq!(kept.read(), Ok(Look::default()), "Nothing kept yet");
        let look = Look::default()
            .pressed(Control::Light)
            .pressed(Control::Larger)
            .pressed(Control::Larger);
        kept.write(look).unwrap();
        let file = folder.path().join(FILE);
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "Only the owner reads it");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "{\"theme\":\"light\",\"text_size\":1.25}\n"
        );
        assert_eq!(kept.read(), Ok(look));

        // A size between the steps is read as the nearest; what is not a look is refused.
        std::fs::write(&file, "{\"theme\":\"dark\",\"text_size\":1.3}").unwrap();
        assert_eq!(
            kept.read(),
            Ok(Look::default()
                .pressed(Control::Larger)
                .pressed(Control::Larger))
        );
        std::fs::write(&file, "{\"theme\":\"sepia\",\"text_size\":1}").unwrap();
        assert!(kept.read().is_err());
    }
}
