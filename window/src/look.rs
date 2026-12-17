//! How the window looks: its theme, its text size and whether it fills the display. The
//! owner switches them from the sitting panel and from the keyboard. The window keeps them in one
//! file for every table, in Campaign's private data folder whatever folder a table's store
//! is in, readable by the owner alone, so a reopened window has them. It starts dark, full
//! screen, at the first step.
//!
//! The whole window is drawn at one scale. At the first step the design's measure takes
//! the share of the window the conversation takes in the approved studies, never less than
//! a logical pixel a unit, and the owner's steps multiply that. A look kept before the
//! window grew with its display gives its theme and not its text size, which made up for a
//! smaller window.
//!
//! The keyboard's keys are the usual chords: Ctrl and `+` or `=` makes the text larger,
//! Ctrl and `-` smaller, on the main keys or the keypad, and Ctrl and T switches the theme.
//! Each takes Ctrl, so none of them is a key that types. F11 changes between full screen
//! and a maximized window.

use crate::chords::Chords;
use crate::kept;
use crate::theme::Theme;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};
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
    /// Whether the window fills the display, hiding the desktop's bars, or is a maximized
    /// window. F11 changes between them.
    pub full_screen: bool,
    /// The scale at the first step that the window's size gives: the design's measure
    /// takes the studies' share of the window, and never less than one logical pixel a
    /// unit. It is the window's and not the owner's, so it is not kept.
    fit: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            size: FIRST,
            full_screen: true,
            fit: 1.0,
        }
    }
}

/// The approved studies' window, in logical pixels: the owner's display.
const STUDY: Vec2 = Vec2::new(3072.0, 1728.0);
/// The width the conversation's column takes in the studies' window
/// (`art/rounds/02-journal`).
pub(crate) const STUDY_COLUMN: f32 = 1380.0;

impl Look {
    /// The scale the whole window is drawn at, the rail, the stream, the composer and the
    /// tray alike: the window's fit times the owner's step.
    pub fn scale(self) -> f32 {
        self.fit * self.step()
    }

    /// The owner's step, as a scale of the first.
    pub fn step(self) -> f32 {
        SIZES[self.size]
    }

    /// The look in a window of `size` logical pixels. The column takes the share of the
    /// window it takes in the studies, by the width or, where the window is wider than
    /// their shape, by the height.
    pub fn fitted(self, size: Vec2) -> Self {
        let share = (size / STUDY).min_element() * STUDY_COLUMN;
        Self {
            fit: (share / crate::draw::MEASURE).max(1.0),
            ..self
        }
    }

    /// What the owner chose of the look, which the window keeps, whatever window it is in.
    fn chosen(self) -> Self {
        Self { fit: 1.0, ..self }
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

/// The controls of the look, in the sitting panel.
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

/// A click on one of the controls of the look.
pub fn press(event: On<PointerClick>, controls: Query<&Control>, mut look: ResMut<Look>) {
    if event.button != PointerButton::Primary {
        return;
    }
    if let Ok(control) = controls.get(event.entity) {
        let pressed = look.pressed(*control);
        look.set_if_neq(pressed);
    }
}

/// The keyboard's keys of the look: F11, and the chords with Ctrl, followed in the order
/// they came.
pub fn keys(mut chords: Chords, pressed: Res<ButtonInput<KeyCode>>, mut look: ResMut<Look>) {
    if pressed.just_pressed(KeyCode::F11) {
        look.full_screen = !look.full_screen;
    }
    for code in chords.pressed() {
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

/// The owner's window on the desktop as `look` opens it: full screen on the primary
/// display, since a window not yet open is on none, or maximized.
pub fn window(look: Look) -> Window {
    let mut window = Window::default();
    shown(look, &mut window, MonitorSelection::Primary);
    window
}

/// Show `window` full screen on the display `on`, or maximized, as `look` has it. Full
/// screen is borderless, at the display's own size, so the desktop's bars are hidden and
/// nothing changes the display's mode.
fn shown(look: Look, window: &mut Window, on: MonitorSelection) {
    if look.full_screen {
        window.mode = WindowMode::BorderlessFullscreen(on);
    } else {
        window.mode = WindowMode::Windowed;
        window.set_maximized(true);
    }
}

/// Follow the look's full screen in the window on the desktop, on the display it is on.
pub fn screen(look: Res<Look>, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    for mut window in &mut windows {
        let full = matches!(window.mode, WindowMode::BorderlessFullscreen(_));
        if full != look.full_screen {
            shown(*look, &mut window, MonitorSelection::Current);
        }
    }
}

/// Where the window keeps its look: one file for every table, in Campaign's private data
/// folder.
#[derive(Resource)]
pub struct Kept {
    file: kept::Kept<Stored>,
    folder: PathBuf,
}

/// The file's name.
pub const FILE: &str = "window-look.json";

/// The look as the file holds it.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Stored {
    Now(Now),
    /// A look kept before the window grew with its display. Its text size made up for a
    /// smaller window, so only its theme is read.
    Before(Before),
}

/// The look as the file holds it now: the step as its scale, so a change of the steps
/// keeps the nearest.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Now {
    theme: Theme,
    step: f32,
    full_screen: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    theme: Theme,
    #[serde(rename = "text_size")]
    _text_size: f32,
}

impl Kept {
    /// The look kept in `folder`, Campaign's private data folder.
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            file: kept::Kept::new(&folder.join(FILE), "look of the window"),
            folder: folder.to_owned(),
        }
    }

    /// The look kept there: the window's first look when none is kept yet, and why not
    /// when what is kept cannot be read.
    pub fn read(&self) -> Result<Look, String> {
        Ok(match self.file.read()? {
            None => Look::default(),
            Some(Stored::Now(now)) => Look {
                theme: now.theme,
                full_screen: now.full_screen,
                ..Look::default()
            }
            .at_scale(now.step),
            Some(Stored::Before(before)) => Look {
                theme: before.theme,
                ..Look::default()
            },
        })
    }

    /// The look kept there, as [`Kept::read`] gives it; or, while none is kept there yet,
    /// the theme of the look the window kept beside the table's store, in `beside`, before
    /// one look was kept for every table. Not its size: that made up for a smaller window.
    pub fn read_carrying(&self, beside: &Path) -> Result<Look, String> {
        let old = beside.join(FILE);
        if self.folder.join(FILE).exists() || beside == self.folder || !old.exists() {
            return self.read();
        }
        Ok(Look {
            theme: Self::in_folder(beside).read()?.theme,
            ..Look::default()
        })
    }

    /// Keep `look`, readable by the owner alone, in a folder only the owner can read.
    pub fn write(&self, look: Look) -> Result<(), String> {
        campaign_table::private::make_folder(&self.folder)?;
        let stored = Stored::Now(Now {
            theme: look.theme,
            step: SIZES[look.size],
            full_screen: look.full_screen,
        });
        self.file.change(|_| stored)
    }
}

/// Fit the look to the window's size, whenever it changes.
pub fn fit(windows: Query<&Window, With<PrimaryWindow>>, mut look: ResMut<Look>) {
    if let Some(window) = windows.iter().next() {
        let fitted = look.fitted(Vec2::new(window.width(), window.height()));
        look.set_if_neq(fitted);
    }
}

/// Keep the look whenever the owner changes it: not when it is fitted to the window.
pub fn keep(look: Res<Look>, kept: Res<Kept>, mut last: Local<Option<Look>>) {
    let chosen = look.chosen();
    let last = last.get_or_insert(chosen);
    if *last != chosen {
        *last = chosen;
        if let Err(error) = kept.write(chosen) {
            warn!("The window cannot keep its theme, text size and full screen: {error}");
        }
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

    /// The width the stream's column takes in a window of `width`×`height`, at the first
    /// step or at the `largest`.
    fn column(width: f32, height: f32, largest: bool) -> f32 {
        let mut look = Look::default();
        while largest && !look.largest() {
            look = look.pressed(Control::Larger);
        }
        look.fitted(Vec2::new(width, height)).scale() * 720.0
    }

    #[test]
    fn at_the_first_step_the_column_takes_the_studies_share_of_the_window_and_never_less_than_its_measure()
     {
        // The studies are 3072×1728, and the conversation's column takes 1380 of that
        // width (art/rounds/02-journal). Worked out by hand: a window of the studies' shape
        // gives the column 1380/3072 of its width, 1920 × 1380/3072 = 862.5; a window wider
        // than that shape gives it the share of its height, 1728 × 1380/1728 = 1380 at a
        // height of 1728 whatever the width; and the column is never narrower than the
        // design's measure, 720.
        let close = |one: f32, other: f32| (one - other).abs() < 0.01;
        for (width, height, expected) in [
            (3072.0, 1728.0, 1380.0),
            (1920.0, 1080.0, 862.5),
            (1280.0, 720.0, 720.0),
            (3840.0, 1728.0, 1380.0),
            (1920.0, 1600.0, 862.5),
            (1440.0, 900.0, 720.0),
        ] {
            let got = column(width, height, false);
            assert!(
                close(got, expected),
                "{width}×{height}: {got}, not {expected}"
            );
        }
        // The steps multiply it: the largest on the owner's display is 1.5 × 1380.
        assert!(close(column(3072.0, 1728.0, true), 2070.0));
        assert!(close(column(1280.0, 720.0, true), 1080.0));
        // What the window fits is not the owner's choice: a look fitted to any window is
        // kept as the same look.
        let look = Look::default().pressed(Control::Light);
        assert_eq!(look.fitted(Vec2::new(3072.0, 1728.0)).chosen(), look);
        assert_eq!(look.fitted(Vec2::new(3072.0, 1728.0)).step(), 1.0);
    }

    #[test]
    fn the_window_starts_full_screen_and_f11_changes_to_a_maximized_window_and_back() {
        let first = Look::default();
        assert!(first.full_screen, "The window starts full screen");
        let maximized = after_chord(&[KeyCode::F11]);
        assert!(!maximized.full_screen, "F11 leaves full screen");
        assert_eq!(
            Look {
                full_screen: true,
                ..maximized
            },
            first,
            "F11 changes nothing else"
        );
        // A second F11 returns to full screen; F11 with Ctrl is the same key.
        let mut app = App::new();
        app.add_plugins(InputPlugin)
            .insert_resource(maximized)
            .add_systems(Update, keys);
        for (code, state) in [
            (KeyCode::F11, ButtonState::Pressed),
            (KeyCode::F11, ButtonState::Released),
        ] {
            app.world_mut().write_message(KeyboardInput {
                key_code: code,
                logical_key: Key::F11,
                state,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
        }
        app.update();
        assert!(app.world().resource::<Look>().full_screen);
    }

    /// The window's mode once the look is `look`, from `mode`, as the system that follows
    /// the look sets it.
    fn shown_in(look: Look, mode: WindowMode) -> (WindowMode, Option<bool>) {
        let mut app = App::new();
        app.insert_resource(look).add_systems(Update, screen);
        let window = app
            .world_mut()
            .spawn((Window { mode, ..default() }, PrimaryWindow))
            .id();
        app.update();
        let mut window = app.world_mut().get_mut::<Window>(window).unwrap();
        let maximized = window.internal.take_maximize_request();
        (window.mode, maximized)
    }

    #[test]
    fn full_screen_hides_the_desktop_s_bars_and_its_other_is_a_maximized_window() {
        assert_eq!(
            shown_in(Look::default(), WindowMode::Windowed),
            (
                WindowMode::BorderlessFullscreen(MonitorSelection::Current),
                None
            )
        );
        let maximized = Look {
            full_screen: false,
            ..Look::default()
        };
        assert_eq!(
            shown_in(
                maximized,
                WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
            ),
            (WindowMode::Windowed, Some(true))
        );
        assert_eq!(
            window(Look::default()).mode,
            WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
            "The window opens full screen"
        );
        let mut opened = window(maximized);
        assert_eq!(
            (opened.mode, opened.internal.take_maximize_request()),
            (WindowMode::Windowed, Some(true)),
            "or maximized, as it was left"
        );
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
        let above = tempfile::tempdir().unwrap();
        // The private data folder may not be made yet, as when every table's store is
        // named elsewhere.
        let folder = above.path().join("campaign-unfolded");
        let kept = Kept::in_folder(&folder);
        assert_eq!(kept.read(), Ok(Look::default()), "Nothing kept yet");
        let look = Look {
            full_screen: false,
            ..Look::default()
                .pressed(Control::Light)
                .pressed(Control::Larger)
                .pressed(Control::Larger)
        };
        kept.write(look).unwrap();
        let file = folder.join(FILE);
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&file), 0o600, "Only the owner reads it");
        assert_eq!(mode(&folder), 0o700, "or its folder");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "{\"theme\":\"light\",\"step\":1.25,\"full_screen\":false}\n"
        );
        assert_eq!(kept.read(), Ok(look));

        // A step between the steps is read as the nearest; what is not a look is refused.
        std::fs::write(
            &file,
            "{\"theme\":\"dark\",\"step\":1.3,\"full_screen\":true}",
        )
        .unwrap();
        assert_eq!(
            kept.read(),
            Ok(Look::default()
                .pressed(Control::Larger)
                .pressed(Control::Larger))
        );
        let unreadable = "{\"theme\":\"sepia\",\"step\":1,\"full_screen\":true}";
        std::fs::write(&file, unreadable).unwrap();
        assert!(kept.read().is_err());
        // A file the window cannot read is left as it is.
        assert!(kept.write(look).is_err(), "It is not replaced");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), unreadable);
    }

    #[test]
    fn the_theme_kept_beside_a_store_outside_the_data_folder_carries_over_until_a_look_is_kept() {
        let data = tempfile::tempdir().unwrap();
        let beside = tempfile::tempdir().unwrap();
        let kept = Kept::in_folder(data.path());
        // The window kept its look beside the table's store before one was kept for every
        // table; that store is outside the private data folder.
        let old = beside.path().join(FILE);
        std::fs::write(&old, "{\"theme\":\"light\",\"text_size\":1.5}\n").unwrap();
        assert_eq!(
            kept.read_carrying(beside.path()),
            Ok(Look::default().pressed(Control::Light)),
            "Its theme, at the first step and full screen"
        );
        // Once a look is kept for every table, it is the one read.
        kept.write(Look::default()).unwrap();
        assert_eq!(kept.read_carrying(beside.path()), Ok(Look::default()));
        assert_eq!(
            std::fs::read_to_string(&old).unwrap(),
            "{\"theme\":\"light\",\"text_size\":1.5}\n",
            "The old file is left as it was"
        );
    }

    #[test]
    fn a_look_kept_before_the_window_grew_with_its_display_gives_its_theme_and_not_its_size() {
        let folder = tempfile::tempdir().unwrap();
        let kept = Kept::in_folder(folder.path());
        let file = folder.path().join(FILE);
        // Its text size made up for a smaller window, and would open this one far too
        // large.
        std::fs::write(&file, "{\"theme\":\"light\",\"text_size\":1.5}\n").unwrap();
        assert_eq!(
            kept.read(),
            Ok(Look::default().pressed(Control::Light)),
            "Its theme, at the first step and full screen"
        );
        // An older file that is not a look is refused, and left as it is.
        let unreadable = "{\"theme\":\"light\",\"text_size\":1.5,\"font\":\"serif\"}";
        std::fs::write(&file, unreadable).unwrap();
        assert!(kept.read().is_err());
        assert!(kept.write(Look::default()).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), unreadable);
    }
}
