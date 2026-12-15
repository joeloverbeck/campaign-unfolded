//! The window at the shared agent seat (`unfolded_tabletop::seat`), without a display: an
//! agent reads what the window shows, in the words it draws, lets it settle and captures
//! its picture. It presses the rail's controls of the theme and the text size by their
//! choices, and the composer's controls and fields by their names as components, and types
//! into the composer's fields with the shared seat's typed keys. The layout says where each
//! of the rail's controls stands and whether it is whole, inside the window and unclipped,
//! and where the composer stands.

use crate::composer::{Composer, Dock, Form, Named};
use crate::draw::{MEASURE, Stream, Viewport};
use crate::faces::Faces;
use crate::look::{Control, Look};
use crate::shown::Shown;
use crate::table::Table;
use bevy::input::keyboard::Key;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui::CalculatedClip;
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
        let mut report = {
            let faces = world.resource::<Faces>();
            let shown = world.resource::<Shown>();
            let mut report = shown.report(|text| faces.shown(text));
            report["composer"] = world
                .resource::<Composer>()
                .report(&Form::of(shown), focus.as_deref());
            report
        };
        let look = *world.resource::<Look>();
        report["theme"] = json!(look.theme.name());
        report["text_size"] = json!(look.scale());
        Observed {
            observation: report,
            table: layout(world),
        }
    }

    fn revision(&self, world: &mut World) -> u64 {
        world.resource::<Shown>().revision()
    }

    fn resolve(&self, world: &mut World, name: &Name) -> Result<Vec<Vec2>, String> {
        let viewport = viewport(world);
        let found: Vec<Entity> = match name {
            Name::Choice(wanted) => world
                .query::<(Entity, &Control)>()
                .iter(world)
                .filter(|(_, control)| control.choice() == wanted)
                .map(|(entity, _)| entity)
                .collect(),
            Name::Component(wanted) => world
                .query::<(Entity, &Named)>()
                .iter(world)
                .filter(|(_, named)| named.0 == *wanted)
                .map(|(entity, _)| entity)
                .collect(),
        };
        let [entity] = found[..] else {
            return Err(format!(
                "The window shows {} controls named {name:?}: {}, and the composer's are in \
                 its report.",
                found.len(),
                choices()
            ));
        };
        match ui_target(world, entity, viewport) {
            Some(target) if target.on_screen => Ok(vec![target.position]),
            _ => Err(format!("The control {name:?} is not in view.")),
        }
    }

    fn identify(&self, world: &mut World, entity: Entity) -> Hit {
        let mut current = Some(entity);
        while let Some(at) = current {
            if let Some(control) = world.get::<Control>(at) {
                return Hit {
                    name: Some(Name::Choice(control.choice().to_owned())),
                    description: json!({"control": control.label()}),
                };
            }
            if let Some(named) = world.get::<Named>(at) {
                return Hit {
                    name: Some(Name::Component(named.0.clone())),
                    description: json!({"composer": named.0}),
                };
            }
            current = world.get::<ChildOf>(at).map(ChildOf::parent);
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

/// The name of the composer's control or field that has focus.
fn focused(world: &World) -> Option<String> {
    let entity = world.get_resource::<InputFocus>()?.get()?;
    world.get::<Named>(entity).map(|named| named.0.clone())
}

/// The choices of the rail's controls.
fn choices() -> String {
    let choices: Vec<&str> = Control::ALL
        .iter()
        .map(|control| control.choice())
        .collect();
    format!("its controls are {}", choices.join(", "))
}

/// The window's size in logical pixels.
fn viewport(world: &mut World) -> Option<Vec2> {
    world
        .query_filtered::<&Window, With<bevy::window::PrimaryWindow>>()
        .iter(world)
        .next()
        .map(|window| Vec2::new(window.width(), window.height()))
}

/// Where a node stands, in logical pixels: its least and greatest corners.
fn area(world: &World, entity: Entity) -> Option<Rect> {
    let node = world.get::<ComputedNode>(entity)?;
    let transform = world.get::<UiGlobalTransform>(entity)?;
    let scale = node.inverse_scale_factor();
    Some(Rect::from_center_size(
        transform.translation * scale,
        node.size() * scale,
    ))
}

/// Whether `entity` and everything in it stand inside `bounds`, in logical pixels, and
/// inside whatever clips them, with half a pixel for rounding.
fn whole(world: &World, entity: Entity, bounds: Rect) -> bool {
    let (Some(node), Some(transform)) = (
        world.get::<ComputedNode>(entity),
        world.get::<UiGlobalTransform>(entity),
    ) else {
        return false;
    };
    let children_whole = world
        .get::<Children>(entity)
        .is_none_or(|children| children.iter().all(|child| whole(world, child, bounds)));
    if node.is_empty() {
        return children_whole;
    }
    // Its corners, in the physical pixels clips are kept in, and in logical pixels.
    let physical = Rect::from_center_size(transform.translation, node.size()).inflate(-0.5);
    let corners = [
        physical.min,
        physical.max,
        Vec2::new(physical.min.x, physical.max.y),
        Vec2::new(physical.max.x, physical.min.y),
    ];
    let scale = node.inverse_scale_factor();
    corners
        .iter()
        .all(|corner| bounds.contains(*corner * scale))
        && world
            .get::<CalculatedClip>(entity)
            .is_none_or(|clip| corners.iter().all(|corner| clip.contains_point(*corner)))
        && children_whole
}

/// Where the stream stands in the window, in logical pixels, how tall what it holds is, and
/// whether its newest entry is in view; where each control stands and whether it is whole;
/// and where the composer stands, when it shows.
fn layout(world: &mut World) -> Value {
    let viewport = viewport(world);
    let scale = world.resource::<Look>().scale();
    let stream = world
        .query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Stream>>()
        .iter(world)
        .next()
        .map(|(node, transform)| {
            let inverse = node.inverse_scale_factor();
            let width = node.size().x * inverse;
            let middle = transform.to_scale_angle_translation().2.x * inverse;
            json!({"left": middle - width / 2.0, "width": width, "height": node.size().y * inverse,
                   "measure": MEASURE * scale})
        });
    let follows = world
        .query_filtered::<(&ComputedNode, &ScrollPosition), With<Viewport>>()
        .iter(world)
        .next()
        .map(|(node, _)| {
            // The position the layout scrolled to, within what can scroll.
            let hidden = (node.content_size.y - node.size.y).max(0.0);
            node.scroll_position.y >= hidden - 0.5
        });
    let mut controls: Vec<(Entity, Control)> = world
        .query::<(Entity, &Control)>()
        .iter(world)
        .map(|(entity, control)| (entity, *control))
        .collect();
    controls.sort_by_key(|(_, control)| Control::ALL.iter().position(|each| each == control));
    let bounds = Rect::from_corners(Vec2::ZERO, viewport.unwrap_or_default());
    let controls: Vec<Value> = controls
        .into_iter()
        .map(|(entity, control)| {
            let at = area(world, entity).map(|at| [at.min.x, at.min.y, at.width(), at.height()]);
            json!({"choice": control.choice(), "label": control.label(), "at": at,
                   "whole": whole(world, entity, bounds)})
        })
        .collect();
    let dock = world
        .query_filtered::<(Entity, &Node), With<Dock>>()
        .iter(world)
        .find(|(_, node)| node.display != Display::None)
        .map(|(entity, _)| entity);
    let composer = dock.and_then(|dock| area(world, dock)).map(|at| {
        json!({"left": at.min.x, "top": at.min.y, "width": at.width(), "height": at.height(),
               "whole": dock.is_some_and(|dock| whole(world, dock, bounds))})
    });
    json!({"viewport": viewport.map(|size| [size.x, size.y]), "stream": stream,
           "follows_newest": follows, "controls": controls, "composer": composer})
}
