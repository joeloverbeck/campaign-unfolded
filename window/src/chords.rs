//! The window's chords of Ctrl and one key: Ctrl+Enter sends, Ctrl+G switches between the
//! say and a question, Ctrl and `+`, `=` or `-` change the text size and Ctrl+T the theme.
//!
//! One frame can take Ctrl going down, the key going down and up and Ctrl coming up, as a
//! quick hand, a slow frame or xdotool gives them. What is held is followed key by key in
//! the order the keys came, and kept from one frame to the next: read once the frame has
//! them all, Ctrl would already be up and the chord missed. The field with focus reads Ctrl
//! that way, so its key would be typed into the field: the chord's key types nothing. A key
//! after a chord in the same frame waits until the chord was acted on, and is typed in the
//! next frame.

use bevy::ecs::entity::Entities;
use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::{Key, KeyboardFocusLost, KeyboardInput, NativeKey};
use bevy::input::{ButtonInput, ButtonState};
use bevy::input_focus::{FocusedInput, InputFocus};
use bevy::prelude::{
    Commands, Entity, Has, KeyCode, Local, MessageMutator, MessageReader, Query, Res, With,
};
use bevy::text::{EditableText, TextEdit, TextReadWriteMode};
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::TextInput;
use bevy::window::PrimaryWindow;

/// Which Ctrl keys are held, from one frame to the next.
#[derive(Default)]
pub struct Held(Vec<KeyCode>);

impl Held {
    /// The keys that `keys`, in the order they came, press while Ctrl is held. A key held
    /// down and repeating presses once.
    pub fn chords<'a>(
        &mut self,
        keys: impl IntoIterator<Item = &'a KeyboardInput>,
    ) -> Vec<KeyCode> {
        keys.into_iter()
            .filter(|key| self.follow(key) && !key.repeat)
            .map(|key| key.key_code)
            .collect()
    }

    /// Follow `key`: whether it is a key other than Ctrl that goes down, or repeats, while
    /// Ctrl is held.
    fn follow(&mut self, key: &KeyboardInput) -> bool {
        match (key.key_code, key.state) {
            (KeyCode::ControlLeft | KeyCode::ControlRight, ButtonState::Pressed) => {
                if !self.0.contains(&key.key_code) {
                    self.0.push(key.key_code);
                }
                false
            }
            (KeyCode::ControlLeft | KeyCode::ControlRight, ButtonState::Released) => {
                self.0.retain(|code| *code != key.key_code);
                false
            }
            (_, ButtonState::Pressed) => !self.0.is_empty(),
            (_, ButtonState::Released) => false,
        }
    }

    /// Nothing is held: the window lost the keyboard, and a key held then is not held when
    /// it comes back.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// The chords a system acts on: the keys pressed while Ctrl is held since it last looked.
/// Once the window lost the keyboard, nothing is held.
#[derive(SystemParam)]
pub struct Chords<'w, 's> {
    keys: MessageReader<'w, 's, KeyboardInput>,
    lost: MessageReader<'w, 's, KeyboardFocusLost>,
    held: Local<'s, Held>,
}

impl Chords<'_, '_> {
    /// The keys pressed while Ctrl was held, in the order they came.
    pub fn pressed(&mut self) -> Vec<KeyCode> {
        if self.lost.read().count() > 0 {
            self.held.clear();
        }
        self.held.chords(self.keys.read())
    }
}

/// Before the field with focus reads them, take the text off each key pressed while Ctrl is
/// held, and the Enter off Ctrl+Enter: a chord types nothing. And while Ctrl is still down
/// as the frame ends, the field would type none of the frame's keys: the keys that came
/// before Ctrl went down are typed into it here.
///
/// The field takes all of a frame's keys at once, and the chord is acted on after them. So a
/// key pressed after a chord in its frame waits: it types nothing in this frame, and is
/// typed at the start of the next, into what has focus once the chord was acted on. A key
/// after Ctrl+G is typed into the question it turned to.
///
/// For the same reason a field whose Ctrl+A, Ctrl+C, Ctrl+X or Ctrl+V came with Ctrl up again
/// as the frame ends would not select all, copy, cut or paste: those are given to it here.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and types into.
pub fn untyped(
    mut keys: MessageMutator<KeyboardInput>,
    mut lost: MessageReader<KeyboardFocusLost>,
    mut held: Local<Held>,
    mut waiting: Local<Vec<KeyboardInput>>,
    buttons: Res<ButtonInput<Key>>,
    focus: Res<InputFocus>,
    window: Query<Entity, With<PrimaryWindow>>,
    entities: &Entities,
    mut fields: Query<
        (
            &mut EditableText,
            &TextReadWriteMode,
            Has<InteractionDisabled>,
        ),
        With<TextInput>,
    >,
    mut commands: Commands,
) {
    if lost.read().count() > 0 {
        held.clear();
    }
    let mut field = focus
        .get()
        .filter(|_| buttons.pressed(Key::Control))
        .and_then(|entity| fields.get_mut(entity).ok())
        .filter(|(text, mode, disabled)| {
            **mode == TextReadWriteMode::Editable && !disabled && !text.is_composing()
        });
    // The keys that waited for last frame's chords, before this frame's, as the field with
    // focus would have taken them: as it takes this frame's keys, or typed here while Ctrl
    // is down.
    for key in waiting.drain(..) {
        if let Some((text, ..)) = &mut field {
            if let Some(typed) = typing(&key, text.allow_newlines) {
                text.queue_edit(typed);
            }
        } else if let Ok(window) = window.single() {
            // As Bevy's `dispatch_focused_input` gives a frame's keys: to the entity with
            // focus while it stands, otherwise to the window.
            let to = focus
                .get()
                .filter(|entity| entities.contains(*entity))
                .unwrap_or(window);
            commands.trigger(FocusedInput::new(to, key, window));
        }
    }
    let mut chorded = false;
    let quick = !buttons.pressed(Key::Control);
    let mut edits = Vec::new();
    for key in keys.read() {
        if held.follow(key) {
            chorded = true;
            if quick
                && !key.repeat
                && let Some(edit) = editing(key.key_code)
            {
                edits.push(edit);
            }
            key.text = None;
            if key.logical_key == Key::Enter {
                key.logical_key = Key::Unidentified(NativeKey::Unidentified);
            }
        } else if chorded
            && key.state == ButtonState::Pressed
            && !matches!(key.key_code, KeyCode::ControlLeft | KeyCode::ControlRight)
        {
            waiting.push(key.clone());
            key.text = None;
            key.logical_key = Key::Unidentified(NativeKey::Unidentified);
        } else if let Some((text, ..)) = &mut field
            && key.state == ButtonState::Pressed
            && let Some(typed) = typing(key, text.allow_newlines)
        {
            text.queue_edit(typed);
        }
    }
    drop(field);
    let Some((mut text, mode, disabled)) =
        focus.get().and_then(|entity| fields.get_mut(entity).ok())
    else {
        return;
    };
    for edit in edits {
        // As the field takes them: what changes the text only where it can be written.
        if !text.is_composing()
            && (*mode == TextReadWriteMode::Editable || !edit.is_destructive())
            && (!disabled || *mode == TextReadWriteMode::ReadOnly)
        {
            text.queue_edit(edit);
        }
    }
}

/// What a chord of Ctrl and `code` asks of a field: to select all of it, copy, cut or paste.
fn editing(code: KeyCode) -> Option<TextEdit> {
    match code {
        KeyCode::KeyA => Some(TextEdit::SelectAll),
        KeyCode::KeyC => Some(TextEdit::Copy),
        KeyCode::KeyX => Some(TextEdit::Cut),
        KeyCode::KeyV => Some(TextEdit::Paste),
        _ => None,
    }
}

/// What `key` types into a field, as the field types it.
fn typing(key: &KeyboardInput, newlines: bool) -> Option<TextEdit> {
    match &key.logical_key {
        Key::Character(_) | Key::Unidentified(_) | Key::Space => key
            .text
            .clone()
            .filter(|text| !text.is_empty())
            .map(TextEdit::Insert),
        Key::Enter if newlines => Some(TextEdit::Insert("\n".into())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::Entity;

    /// `code` going down or coming up: Ctrl and Shift as what they mean, the others as
    /// nothing in particular.
    fn key(code: KeyCode, state: ButtonState) -> KeyboardInput {
        KeyboardInput {
            key_code: code,
            logical_key: match code {
                KeyCode::ControlLeft | KeyCode::ControlRight => Key::Control,
                KeyCode::ShiftLeft | KeyCode::ShiftRight => Key::Shift,
                _ => Key::Unidentified(NativeKey::Unidentified),
            },
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    #[test]
    fn a_chord_counts_when_one_frame_takes_every_key_and_a_key_without_ctrl_does_not() {
        use ButtonState::{Pressed, Released};
        use KeyCode::{ControlLeft, ControlRight, Enter, KeyG, KeyT};
        let mut held = Held::default();
        // A quick hand, or a slow frame: all four keys in one frame.
        let quick = [
            key(ControlLeft, Pressed),
            key(KeyG, Pressed),
            key(KeyG, Released),
            key(ControlLeft, Released),
        ];
        assert_eq!(held.chords(&quick), [KeyG], "Ctrl+G in one frame");
        assert_eq!(held.chords(&[key(Enter, Pressed)]), [], "Enter alone");
        // Ctrl held from one frame to the next.
        assert_eq!(held.chords(&[key(ControlRight, Pressed)]), []);
        assert_eq!(held.chords(&[key(KeyT, Pressed)]), [KeyT]);
        assert_eq!(
            held.chords(&[key(ControlRight, Released), key(Enter, Pressed)]),
            [],
            "Enter after Ctrl came up"
        );
        let mut repeated = key(Enter, Pressed);
        repeated.repeat = true;
        assert_eq!(
            held.chords(&[key(ControlLeft, Pressed), repeated]),
            [],
            "A held key repeating presses nothing more"
        );
        held.clear();
        assert_eq!(
            held.chords(&[key(Enter, Pressed)]),
            [],
            "Nothing held after a loss"
        );
    }

    /// What the field with focus reads of each key pressed: its key, its text and what it
    /// means.
    #[derive(bevy::prelude::Resource, Default)]
    struct Read(Vec<(KeyCode, Option<String>, Key)>);

    fn typed(code: KeyCode, state: ButtonState, text: &str, logical: Key) -> KeyboardInput {
        KeyboardInput {
            logical_key: logical,
            text: (!text.is_empty()).then(|| text.into()),
            ..key(code, state)
        }
    }

    #[test]
    fn a_chord_types_nothing_into_the_field_even_when_one_frame_takes_every_key() {
        use ButtonState::{Pressed, Released};
        use KeyCode::{ControlLeft, Enter, KeyG, KeyH};
        use bevy::prelude::*;
        let mut app = App::new();
        app.add_plugins(bevy::input::InputPlugin)
            .init_resource::<bevy::input_focus::InputFocus>()
            .init_resource::<Read>()
            .add_systems(PreUpdate, untyped.after(bevy::input::InputSystems))
            .add_systems(
                PreUpdate,
                (|mut keys: MessageReader<KeyboardInput>, mut read: ResMut<Read>| {
                    for key in keys.read() {
                        if key.state == Pressed {
                            let text = key.text.as_ref().map(ToString::to_string);
                            read.0.push((key.key_code, text, key.logical_key.clone()));
                        }
                    }
                })
                .after(untyped),
            );
        let character = |text: &str| Key::Character(text.into());
        // One frame: "h", Enter alone, Ctrl+G, then Ctrl+Enter.
        for key in [
            typed(KeyH, Pressed, "h", character("h")),
            typed(KeyH, Released, "", character("h")),
            typed(Enter, Pressed, "\r", Key::Enter),
            typed(Enter, Released, "", Key::Enter),
            key(ControlLeft, Pressed),
            typed(KeyG, Pressed, "g", character("g")),
            typed(KeyG, Released, "", character("g")),
            key(ControlLeft, Released),
            key(ControlLeft, Pressed),
            typed(Enter, Pressed, "\r", Key::Enter),
            typed(Enter, Released, "", Key::Enter),
            key(ControlLeft, Released),
        ] {
            app.world_mut().write_message(key);
        }
        app.update();
        let read = &app.world().resource::<Read>().0;
        let unidentified = Key::Unidentified(NativeKey::Unidentified);
        assert_eq!(
            read,
            &[
                (KeyH, Some("h".to_owned()), character("h")),
                (Enter, Some("\r".to_owned()), Key::Enter),
                (ControlLeft, None, Key::Control),
                (KeyG, None, character("g")),
                (ControlLeft, None, Key::Control),
                (Enter, None, unidentified),
            ],
            "The chord's keys type nothing, and the keys before them type as they did"
        );
    }

    #[test]
    fn a_key_after_a_chord_in_its_frame_waits_and_is_typed_into_the_field_in_the_next_frame() {
        use ButtonState::{Pressed, Released};
        use KeyCode::{ControlLeft, KeyG, KeyI};
        use bevy::input_focus::{FocusedInput, InputFocus};
        use bevy::prelude::*;
        use bevy::ui_widgets::TextInput;
        let mut app = App::new();
        app.add_plugins(bevy::input::InputPlugin)
            .init_resource::<Read>()
            .add_systems(PreUpdate, untyped.after(bevy::input::InputSystems))
            .add_systems(
                PreUpdate,
                (|mut keys: MessageReader<KeyboardInput>, mut read: ResMut<Read>| {
                    for key in keys.read() {
                        if key.state == Pressed {
                            let text = key.text.as_ref().map(ToString::to_string);
                            read.0.push((key.key_code, text, key.logical_key.clone()));
                        }
                    }
                })
                .after(untyped),
            );
        app.world_mut()
            .spawn((Window::default(), bevy::window::PrimaryWindow));
        let field = app.world_mut().spawn(TextInput).id();
        app.world_mut()
            .insert_resource(InputFocus::from_entity(field));
        // What the field with focus is given apart from the frame's own keys.
        #[derive(Resource, Default)]
        struct Given(Vec<(Entity, Option<String>)>);
        app.init_resource::<Given>().add_observer(
            |given: On<FocusedInput<KeyboardInput>>, mut to: ResMut<Given>| {
                let text = given.input.text.as_ref().map(ToString::to_string);
                to.0.push((given.focused_entity, text));
            },
        );
        let character = |text: &str| Key::Character(text.into());
        for key in [
            key(ControlLeft, Pressed),
            typed(KeyG, Pressed, "g", character("g")),
            typed(KeyG, Released, "", character("g")),
            key(ControlLeft, Released),
            typed(KeyI, Pressed, "i", character("i")),
            typed(KeyI, Released, "", character("i")),
        ] {
            app.world_mut().write_message(key);
        }
        app.update();
        let unidentified = Key::Unidentified(NativeKey::Unidentified);
        assert_eq!(
            app.world().resource::<Read>().0.last(),
            Some(&(KeyI, None, unidentified)),
            "The key after the chord types nothing in its frame"
        );
        assert_eq!(app.world().resource::<Given>().0, []);
        app.update();
        assert_eq!(
            app.world().resource::<Given>().0,
            [(field, Some("i".to_owned()))],
            "It is given to the field with focus in the next frame"
        );
    }

    #[test]
    fn a_key_typed_in_the_frame_that_ctrl_goes_down_in_is_still_typed_into_the_field() {
        use ButtonState::{Pressed, Released};
        use KeyCode::{ControlLeft, Enter, KeyG, ShiftLeft, Slash};
        use bevy::input_focus::InputFocus;
        use bevy::prelude::*;
        use bevy::text::EditableText;
        use bevy::ui_widgets::TextInput;
        let mut app = App::new();
        app.add_plugins(bevy::input::InputPlugin)
            .init_resource::<InputFocus>()
            .add_systems(PreUpdate, untyped.after(bevy::input::InputSystems));
        let field = app.world_mut().spawn(TextInput).id();
        app.world_mut()
            .insert_resource(InputFocus::from_entity(field));
        let frame = |app: &mut App, keys: Vec<KeyboardInput>| {
            for key in keys {
                app.world_mut().write_message(key);
            }
            app.update();
            let edits = &app
                .world()
                .get::<EditableText>(field)
                .unwrap()
                .pending_edits;
            format!("{edits:?}")
        };
        let character = |text: &str| Key::Character(text.into());
        // "?", then Ctrl+Enter with Ctrl still down as the frame ends: the field, reading Ctrl
        // then, types none of the frame's keys.
        let field_has = frame(
            &mut app,
            vec![
                key(ShiftLeft, Pressed),
                typed(Slash, Pressed, "?", character("?")),
                typed(Slash, Released, "", character("?")),
                key(ShiftLeft, Released),
                key(ControlLeft, Pressed),
                typed(Enter, Pressed, "\r", Key::Enter),
                typed(Enter, Released, "", Key::Enter),
            ],
        );
        assert_eq!(field_has, r#"[Insert("?")]"#, "The question mark is typed");
        // Ctrl still down: G is a chord, and types nothing.
        let field_has = frame(&mut app, vec![typed(KeyG, Pressed, "g", character("g"))]);
        assert_eq!(field_has, r#"[Insert("?")]"#, "Ctrl+G types nothing");
        // Ctrl up as the frame ends: the field types the frame's keys itself.
        let field_has = frame(
            &mut app,
            vec![
                typed(KeyG, Released, "", character("g")),
                key(ControlLeft, Released),
                typed(KeyG, Pressed, "g", character("g")),
            ],
        );
        assert_eq!(field_has, r#"[Insert("?")]"#, "Left to the field");
    }

    #[test]
    fn a_quick_ctrl_a_c_x_or_v_selects_all_copies_cuts_or_pastes_in_the_field_though_ctrl_is_up_as_the_frame_ends()
     {
        use ButtonState::{Pressed, Released};
        use KeyCode::{ControlLeft, KeyA, KeyC, KeyV, KeyX};
        use bevy::input_focus::InputFocus;
        use bevy::prelude::*;
        use bevy::text::EditableText;
        use bevy::ui_widgets::TextInput;
        let mut app = App::new();
        app.add_plugins(bevy::input::InputPlugin)
            .init_resource::<InputFocus>()
            .add_systems(PreUpdate, untyped.after(bevy::input::InputSystems));
        let field = app.world_mut().spawn(TextInput).id();
        app.world_mut()
            .insert_resource(InputFocus::from_entity(field));
        let character = |text: &str| Key::Character(text.into());
        let chord = |code: KeyCode, text: &str| {
            vec![
                key(ControlLeft, Pressed),
                typed(code, Pressed, text, character(text)),
                typed(code, Released, "", character(text)),
                key(ControlLeft, Released),
            ]
        };
        let mut keys = chord(KeyA, "a");
        keys.extend(chord(KeyC, "c"));
        keys.extend(chord(KeyX, "x"));
        keys.extend(chord(KeyV, "v"));
        for key in keys {
            app.world_mut().write_message(key);
        }
        app.update();
        let edits = &app
            .world()
            .get::<EditableText>(field)
            .unwrap()
            .pending_edits;
        assert_eq!(format!("{edits:?}"), "[SelectAll, Copy, Cut, Paste]");
    }
}
