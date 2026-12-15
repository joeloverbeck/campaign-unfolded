//! The window at the shared agent seat (`unfolded_tabletop::seat`), without a display: an
//! agent reads what the window shows, in the words it draws, lets it settle and captures
//! its picture. The window reports what it shows; it names nothing to press, as it takes
//! no input yet.

use crate::draw::{MEASURE, Stream, Viewport};
use crate::faces::Faces;
use crate::shown::Shown;
use crate::table::Table;
use bevy::prelude::*;
use serde_json::{Value, json};
use unfolded_tabletop::seat::{Admission, Game, Hit, Name, Observed};

/// The window, as the seat reaches it.
pub struct Seated;

impl Game for Seated {
    fn observe(&self, world: &mut World) -> Observed {
        let report = {
            let faces = world.resource::<Faces>();
            world.resource::<Shown>().report(|text| faces.shown(text))
        };
        Observed {
            observation: report,
            table: layout(world),
        }
    }

    fn revision(&self, world: &mut World) -> u64 {
        world.resource::<Shown>().revision()
    }

    fn resolve(&self, _world: &mut World, name: &Name) -> Result<Vec<Vec2>, String> {
        Err(format!(
            "Nothing in the window is named {name:?}: it shows the table and takes no input."
        ))
    }

    fn identify(&self, _world: &mut World, _entity: Entity) -> Hit {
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
        unsettled
    }

    fn admission(&self, world: &World) -> Admission {
        if world.resource::<Shown>().heard() {
            Admission::Admitted
        } else {
            Admission::Checking
        }
    }
}

/// Where the stream stands in the window, in logical pixels, and whether its newest entry
/// is in view.
fn layout(world: &mut World) -> Value {
    let viewport = world
        .query_filtered::<&Window, With<bevy::window::PrimaryWindow>>()
        .iter(world)
        .next()
        .map(|window| [window.width(), window.height()]);
    let stream = world
        .query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Stream>>()
        .iter(world)
        .next()
        .map(|(node, transform)| {
            let scale = node.inverse_scale_factor();
            let width = node.size().x * scale;
            let middle = transform.to_scale_angle_translation().2.x * scale;
            json!({"left": middle - width / 2.0, "width": width, "measure": MEASURE})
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
    json!({"viewport": viewport, "stream": stream, "follows_newest": follows})
}
