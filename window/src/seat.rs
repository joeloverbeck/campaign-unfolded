//! The window at the shared agent seat (`unfolded_tabletop::seat`), without a display: an
//! agent reads what the window shows, in the words it draws, presses the composer's
//! controls by name, types into its fields with the shared seat's typed keys, lets the
//! window settle and captures its picture.

use crate::composer::{Composer, Form, Named};
use crate::draw::{MEASURE, Stream, Viewport};
use crate::faces::Faces;
use crate::shown::Shown;
use crate::table::Table;
use bevy::input::keyboard::Key;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use serde_json::{Value, json};
use std::sync::LazyLock;
use unfolded_tabletop::seat::{
    Admission, Focus, Game, Hit, Logical, Name, Observed, SeatKey, TYPED_KEYS, ui_target,
};

/// The window, as the seat reaches it.
pub struct Seated;

/// The keys an agent presses in the window: the shared printable keys, which type their
/// text into the focused field, and Space, Enter and Backspace. None commits: Enter makes a
/// new line, and only Ctrl+Enter, which the seat cannot press, or the send control sends.
static KEYS: LazyLock<Vec<SeatKey>> = LazyLock::new(|| {
    let named = |name, code, key| SeatKey {
        name,
        code,
        logical: Logical::Named(key),
        commits: false,
    };
    TYPED_KEYS
        .iter()
        .cloned()
        .chain([
            named("Space", KeyCode::Space, Key::Space),
            named("Enter", KeyCode::Enter, Key::Enter),
            named("Backspace", KeyCode::Backspace, Key::Backspace),
        ])
        .collect()
});

impl Game for Seated {
    fn observe(&self, world: &mut World) -> Observed {
        let focus = focused(world);
        let report = {
            let faces = world.resource::<Faces>();
            let shown = world.resource::<Shown>();
            let mut report = shown.report(|text| faces.shown(text));
            report["composer"] = world
                .resource::<Composer>()
                .report(&Form::of(shown), focus.as_deref());
            report
        };
        Observed {
            observation: report,
            table: layout(world),
        }
    }

    fn revision(&self, world: &mut World) -> u64 {
        world.resource::<Shown>().revision()
    }

    fn resolve(&self, world: &mut World, name: &Name) -> Result<Vec<Vec2>, String> {
        let Name::Component(wanted) = name else {
            return Err(format!(
                "The window names its controls as components, not {name:?}."
            ));
        };
        let viewport = viewport(world);
        let found: Vec<Entity> = world
            .query::<(Entity, &Named)>()
            .iter(world)
            .filter(|(_, named)| named.0 == *wanted)
            .map(|(entity, _)| entity)
            .collect();
        let [entity] = found[..] else {
            return Err(format!(
                "Nothing the window shows is named {wanted:?}: see the composer in the report."
            ));
        };
        match ui_target(world, entity, viewport) {
            Some(target) if target.on_screen => Ok(vec![target.position]),
            _ => Err(format!("{wanted} is not in view.")),
        }
    }

    fn identify(&self, world: &mut World, entity: Entity) -> Hit {
        let mut at = Some(entity);
        while let Some(entity) = at {
            if let Some(named) = world.get::<Named>(entity) {
                return Hit {
                    name: Some(Name::Component(named.0.clone())),
                    description: json!(named.0),
                };
            }
            at = world.get::<ChildOf>(entity).map(ChildOf::parent);
        }
        Hit {
            name: None,
            description: json!("the conversation"),
        }
    }

    fn unsettled(&self, world: &mut World) -> Vec<String> {
        let mut unsettled = Vec::new();
        if !world.resource::<Shown>().heard() {
            unsettled.push("The window has not heard from the table yet.".to_owned());
        }
        if world.resource::<Table>().untaken() {
            unsettled.push("The table told the window something it has not drawn yet.".to_owned());
        }
        if world.resource::<Composer>().sending() {
            unsettled.push("The window's say is on its way to the table.".to_owned());
        }
        unsettled
    }

    fn admission(&self, world: &World) -> Admission {
        if world.resource::<Shown>().heard() {
            Admission::Admitted
        } else {
            Admission::Checking
        }
    }

    fn focus(&self, world: &mut World) -> Focus {
        match focused(world) {
            Some(label) => Focus::Control {
                choice: None,
                label,
            },
            None => Focus::Nothing,
        }
    }

    fn keys(&self) -> &[SeatKey] {
        &KEYS
    }
}

/// The name of the control or field that has focus.
fn focused(world: &World) -> Option<String> {
    let entity = world.get_resource::<InputFocus>()?.get()?;
    world.get::<Named>(entity).map(|named| named.0.clone())
}

/// The logical size of the window.
fn viewport(world: &mut World) -> Option<Vec2> {
    world
        .query_filtered::<&Window, With<PrimaryWindow>>()
        .iter(world)
        .next()
        .map(|window| Vec2::new(window.width(), window.height()))
}

/// Where a node stands in the window, in logical pixels.
fn rect(node: &ComputedNode, transform: &UiGlobalTransform) -> Value {
    let scale = node.inverse_scale_factor();
    let size = node.size() * scale;
    let middle = transform.to_scale_angle_translation().2 * scale;
    json!({"left": middle.x - size.x / 2.0, "top": middle.y - size.y / 2.0,
           "width": size.x, "height": size.y})
}

/// Where the stream and the composer stand in the window, in logical pixels, and whether
/// the stream's newest entry is in view.
fn layout(world: &mut World) -> Value {
    let viewport = viewport(world).map(|size| [size.x, size.y]);
    let stream = world
        .query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Stream>>()
        .iter(world)
        .next()
        .map(|(node, transform)| {
            let mut stream = rect(node, transform);
            stream["measure"] = json!(MEASURE);
            stream
        });
    let composer = world
        .query_filtered::<(&ComputedNode, &UiGlobalTransform, &Node), With<crate::composer::Dock>>()
        .iter(world)
        .next()
        .filter(|(_, _, node)| node.display != Display::None)
        .map(|(node, transform, _)| rect(node, transform));
    let follows = world
        .query_filtered::<(&ComputedNode, &ScrollPosition), With<Viewport>>()
        .iter(world)
        .next()
        .map(|(node, _)| {
            // The position the layout scrolled to, within what can scroll.
            let hidden = (node.content_size.y - node.size.y).max(0.0);
            node.scroll_position.y >= hidden - 0.5
        });
    json!({"viewport": viewport, "stream": stream, "composer": composer,
           "follows_newest": follows})
}
