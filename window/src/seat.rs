//! The window at the shared agent seat (`unfolded_tabletop::seat`), without a display: an
//! agent reads what the window shows, in the words it draws, lets it settle and captures
//! its picture. It presses the sitting panel's acts and its controls of the theme and the
//! text size, the rail's button that opens the folded panel, and the count of the entries
//! below and the way back from a note's moment at the rail's edge, by their choices, and
//! Escape; it turns the wheel over
//! the stream, the component `stream`, and presses Page Up and Page Down, and F11, which
//! changes the window between full screen and maximized on a stand-in for the owner's
//! desktop and so changes its size. It presses the
//! composer's controls and fields by their names as components, and types into its fields
//! with the shared seat's typed keys. The layout says where the stream's view stands, which
//! entries it shows and the reader's place among them, where each control stands and
//! whether it is whole, inside the window and unclipped, where the composer and an open
//! dice tray stand, and whether the sitting panel is folded, open over the conversation,
//! and where it stands with its acts. The report says which note's moment the reader is at
//! and which entry is marked; the layout gives the way back, the note controls that show,
//! and a deleted note's line. The arrows move the caret in a note, and the layout says where
//! the line with the caret stands.

use crate::composer::{Composer, Dock, Named};
use crate::draw::{MEASURE, Rail, SMALLEST, Stream, Viewport};
use crate::faces::Faces;
use crate::journal::{
    self, DeletedLine, Journal, KeepControl, NoteControl, NoteField, NotesList, Page, Ribbon,
};
use crate::look::{Control, Look};
use crate::reading::{self, Back, Entry, Marked, NewBelow, Reading, Unread};
use crate::selection::{self, Said, Selection};
use crate::shown::Shown;
use crate::sitting::{Act, Panel, Sitting};
use crate::table::Table;
use crate::tray::{self, Rolling};
use bevy::input::keyboard::Key;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::render::render_resource::Extent3d;
use bevy::text::{EditableText, TextLayoutInfo};
use bevy::ui::CalculatedClip;
use serde_json::{Value, json};
use std::sync::LazyLock;
use unfolded_tabletop::capture::Surface;
use unfolded_tabletop::seat::{
    Admission, Focus, Game, Hit, Interrupt, Logical, Name, Observed, SeatKey, TYPED_KEYS, ui_target,
};

/// The stream, as the seat names it to turn the wheel over it.
pub const STREAM: &str = "stream";

/// The window, as the seat reaches it.
pub struct Seated;

/// The keys an agent presses in the window: the shared printable keys, which type their
/// text into the focused field, Space, Enter and Backspace, and Page Up and Page Down, which
/// move the stream's view a page and never type, the arrows, Home and End, which move the
/// caret of the focused field, and F11, which types nothing either. None
/// commits: Enter makes a new line, and
/// only Ctrl+Enter, which the seat cannot press, or the send control sends.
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
            named("PageUp", KeyCode::PageUp, Key::PageUp),
            named("PageDown", KeyCode::PageDown, Key::PageDown),
            named("ArrowUp", KeyCode::ArrowUp, Key::ArrowUp),
            named("ArrowDown", KeyCode::ArrowDown, Key::ArrowDown),
            named("Home", KeyCode::Home, Key::Home),
            named("End", KeyCode::End, Key::End),
            named("F11", KeyCode::F11, Key::F11),
            named("Escape", KeyCode::Escape, Key::Escape),
        ])
        .collect()
});

/// The owner's desktop's bars, in logical pixels, which a maximized window leaves clear:
/// on the owner's 3072×1728 display, #106's probe found the work area 3005×1696.
pub const BARS: UVec2 = UVec2::new(67, 32);

/// The desktop the seat's window stands on, which a seat has none of: full screen, the
/// window has the seat's whole size; maximized, that size less the desktop's [`BARS`], as
/// the owner's desktop gives it. So F11 changes the window's size at the seat as on the
/// desktop.
#[derive(Resource)]
pub struct Desktop(pub UVec2);

/// Give the seat's window, and the surface it draws on, the size its desktop gives it.
pub fn desktop(
    desktop: Res<Desktop>,
    look: Res<Look>,
    surface: Res<Surface>,
    mut images: ResMut<Assets<Image>>,
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
) {
    let size = if look.full_screen {
        desktop.0
    } else {
        desktop.0.saturating_sub(BARS).max(SMALLEST)
    };
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    if Vec2::new(window.width(), window.height()) == size.as_vec2() {
        return;
    }
    window.resolution.set(size.x as f32, size.y as f32);
    if let Some(mut image) = images.get_mut(&surface.image()) {
        image.resize(Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        });
    }
}

impl Game for Seated {
    fn observe(&self, world: &mut World) -> Observed {
        let focus = focused(world);
        let mut report = {
            let faces = world.resource::<Faces>();
            let shown = world.resource::<Shown>();
            let mut report = shown.report(|text| faces.shown(text));
            let composer = world.resource::<Composer>();
            report["composer"] = composer.report(&composer.form(shown), focus.as_deref());
            report
        };
        let look = *world.resource::<Look>();
        report["theme"] = json!(look.theme.name());
        // The owner's step, and the scale the window draws at: the step times what the
        // window's size gives.
        report["text_size"] = json!(look.step());
        report["scale"] = json!(look.scale());
        tray::report(world, &mut report);
        report["journal"] = world.resource::<Journal>().report();
        report["selection"] = world
            .resource::<Selection>()
            .report(world.resource::<Shown>());
        let marked = world
            .query::<&Marked>()
            .iter(world)
            .next()
            .map(|marked| marked.0);
        // The mark where the unread entries begin stands in the stream, before the first of
        // them; the count of the entries below stands at the rail's edge.
        let reading = world.resource::<Reading>();
        if let Some(mark) = reading.mark()
            && let Some(stream) = report["stream"].as_array_mut()
            && mark <= stream.len()
        {
            stream.insert(mark, json!({"mark": reading::MARK}));
        }
        report["below"] = match reading.below() {
            0 => Value::Null,
            count => json!({"count": count, "words": reading::below(count)}),
        };
        // The moment of a note the reader went to, and the entry marked for a moment.
        report["visiting"] = reading.visiting().map_or(
            Value::Null,
            |entry| json!({"entry": entry, "back": reading::BACK_WORDS}),
        );
        report["marked"] = marked.map_or(Value::Null, |entry| json!(entry));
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
            Name::Choice(wanted) => {
                let mut found: Vec<Entity> = world
                    .query::<(Entity, &Control)>()
                    .iter(world)
                    .filter(|(_, control)| control.choice() == wanted)
                    .map(|(entity, _)| entity)
                    .collect();
                if wanted == reading::CHOICE {
                    found.extend(world.query_filtered::<Entity, With<NewBelow>>().iter(world));
                }
                if wanted == reading::BACK {
                    found.extend(world.query_filtered::<Entity, With<Back>>().iter(world));
                }
                found.extend(
                    world
                        .query::<(Entity, &Act)>()
                        .iter(world)
                        .filter(|(_, act)| act.choice() == wanted)
                        .map(|(entity, _)| entity),
                );
                found
            }
            Name::Component(stream) if stream == STREAM => {
                let entity = world
                    .query_filtered::<Entity, With<Viewport>>()
                    .single(world)
                    .map_err(|_| "The window shows no stream.".to_owned())?;
                return match ui_target(world, entity, viewport) {
                    // An entry answers to its own name, so the wheel turns over the stream
                    // where no entry stands: in a gap between two, or else the view's middle.
                    Some(target) if target.on_screen => {
                        let mut at = gaps(world, entity);
                        at.push(target.position);
                        Ok(at)
                    }
                    _ => Err("The stream is not in view.".to_owned()),
                };
            }
            Name::Component(wanted) if wanted.starts_with("word:") => {
                return selection::word_place(world, wanted).unwrap_or_else(|| {
                    Err(format!(
                        "{wanted:?} names no word: it is word:<entry>:<word>."
                    ))
                });
            }
            Name::Component(wanted) if wanted.starts_with("entry:") => world
                .query::<(Entity, &Entry)>()
                .iter(world)
                .filter(|(_, entry)| journal::entry(entry.0) == *wanted)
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
            // An entry may hold another, as a check's tray holds its roll: the pointer may
            // rest anywhere on it that shows, its middle first.
            Some(target) if target.on_screen && world.get::<Entry>(entity).is_some() => {
                let at = area(world, entity)
                    .unwrap_or(Rect::from_center_size(target.position, Vec2::ZERO));
                let mut places = vec![target.position];
                for y in [0.1, 0.5, 0.9] {
                    for x in [0.1, 0.5, 0.9] {
                        places.push(at.min + at.size() * Vec2::new(x, y));
                    }
                    // An answer in its question's outline is words all through but for its mark,
                    // at its left.
                    places.push(Vec2::new(at.min.x + 2.0, at.min.y + at.height() * y));
                }
                Ok(places)
            }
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
            if let Some(act) = world.get::<Act>(at) {
                return Hit {
                    name: Some(Name::Choice(act.choice().to_owned())),
                    description: json!({"control": act.label()}),
                };
            }
            if world.get::<Panel>(at).is_some() {
                return Hit {
                    name: None,
                    description: json!("the sitting panel"),
                };
            }
            if let Some(named) = world.get::<Named>(at) {
                return Hit {
                    name: Some(Name::Component(named.0.clone())),
                    description: json!({"composer": named.0}),
                };
            }
            if world.get::<Page>(at).is_some() {
                return Hit {
                    name: None,
                    description: json!("the journal"),
                };
            }
            // An entry's words answer to the word under the pointer, so a drag can begin on
            // one; the entry answers anywhere else on it.
            if world.get::<Said>(at).is_some()
                && let Some(word) = selection::word_under(world, at)
            {
                return Hit {
                    name: Some(Name::Component(word.clone())),
                    description: json!({"word": word}),
                };
            }
            if let Some(entry) = world.get::<Entry>(at) {
                return Hit {
                    name: Some(Name::Component(journal::entry(entry.0))),
                    description: json!({"entry": entry.0}),
                };
            }
            if world.get::<NewBelow>(at).is_some() {
                let count = world.resource::<Reading>().below();
                return Hit {
                    name: Some(Name::Choice(reading::CHOICE.to_owned())),
                    description: json!({"control": reading::below(count)}),
                };
            }
            if world.get::<Back>(at).is_some() {
                return Hit {
                    name: Some(Name::Choice(reading::BACK.to_owned())),
                    description: json!({"control": reading::BACK_WORDS}),
                };
            }
            if world.get::<Viewport>(at).is_some() {
                return Hit {
                    name: Some(Name::Component(STREAM.to_owned())),
                    description: json!("the conversation"),
                };
            }
            if world.get::<Dock>(at).is_some() {
                return Hit {
                    name: None,
                    description: json!("the composer"),
                };
            }
            current = world.get::<ChildOf>(at).map(ChildOf::parent);
        }
        Hit {
            name: None,
            description: json!("the rail"),
        }
    }

    fn unsettled(&self, world: &mut World) -> Vec<String> {
        let mut unsettled = Vec::new();
        if !world.resource::<Shown>().heard() {
            unsettled.push("The window has not heard from the table yet.".to_owned());
        }
        if world.resource::<Table>().untaken() {
            unsettled.push(UNTAKEN.to_owned());
        }
        if let Some(on_its_way) = world.resource::<Composer>().on_its_way() {
            unsettled.push(on_its_way.to_owned());
        }
        if world.resource::<Composer>().fitting() {
            unsettled.push(FITTING_FIELDS.to_owned());
        }
        if let Some(on_its_way) = world.resource::<Sitting>().on_its_way() {
            unsettled.push(on_its_way.to_owned());
        }
        if world.resource::<Journal>().fitting() {
            unsettled.push(FITTING.to_owned());
        }
        if world.resource::<Journal>().bringing() {
            unsettled.push(BRINGING.to_owned());
        }
        if world.resource::<Selection>().placing() {
            unsettled.push("The choices over the selection are not placed yet.".to_owned());
        }
        let rolling = world.resource::<Rolling>();
        if rolling.moving() {
            unsettled.push("The roll is still in motion.".to_owned());
        }
        if rolling.choosing() {
            unsettled
                .push("The window's choice at the check is on its way to the table.".to_owned());
        }
        let reading = world.resource::<Reading>();
        if reading.placing() {
            unsettled.push("The stream is still moving to the reader's place.".to_owned());
        }
        if !reading.edge_drawn() {
            unsettled.push("The rail's edge does not show the count below yet.".to_owned());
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

    /// Space shows the result of a roll in motion at once, as the owner's Space does.
    fn interrupts(&self, world: &mut World, input: Interrupt<'_>) -> bool {
        match input {
            Interrupt::Key("Space") if world.resource::<Rolling>().moving() => true,
            // The owner types on while a note or a field of the composer grows to the lines its
            // words take and the notes move to the line being written, and writes on in the
            // journal while entries arrive in the stream beside it.
            Interrupt::Key(_) => {
                let writing =
                    focused(world).is_some_and(|name| name.starts_with(crate::journal::NOTE));
                self.unsettled(world).iter().all(|pending| {
                    [FITTING, BRINGING, FITTING_FIELDS].contains(&pending.as_str())
                        || (writing && pending == UNTAKEN)
                })
            }
            _ => false,
        }
    }
}

/// What the window says while what the table told it waits to be drawn.
const UNTAKEN: &str = "The table told the window something it has not drawn yet.";

/// What the window says while the composer fits its fields to their lines.
const FITTING_FIELDS: &str = "The composer is still fitting its fields to their lines.";

/// What the window says while the journal fits its notes to their lines.
const FITTING: &str = "The journal is still fitting its notes to their lines.";

/// What the window says while the journal's notes move to the line with the caret.
const BRINGING: &str = "The journal is still bringing the line being written into sight.";

/// The name of the composer's control or field that has focus.
fn focused(world: &World) -> Option<String> {
    let entity = world.get_resource::<InputFocus>()?.get()?;
    world.get::<Named>(entity).map(|named| named.0.clone())
}

/// The choices of the rail's controls.
fn choices() -> String {
    let mut choices: Vec<&str> = Control::ALL
        .iter()
        .map(|control| control.choice())
        .collect();
    choices.extend(Act::ALL.iter().map(|act| act.choice()));
    choices.push(reading::CHOICE);
    choices.push(reading::BACK);
    format!(
        "its controls are {}, the panel's while it shows them, the count while entries wait \
         below and the way back while the reader is at a note's moment",
        choices.join(", ")
    )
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
    whole_but(world, entity, bounds, |_| false)
}

/// The same, but of what scrolls inside an entity `scrolls` finds, only that it stands
/// there: what has scrolled out of its view is not drawn.
fn whole_but(
    world: &World,
    entity: Entity,
    bounds: Rect,
    scrolls: impl Fn(Entity) -> bool + Copy,
) -> bool {
    let (Some(node), Some(transform)) = (
        world.get::<ComputedNode>(entity),
        world.get::<UiGlobalTransform>(entity),
    ) else {
        return false;
    };
    let children_whole = scrolls(entity)
        || world.get::<Children>(entity).is_none_or(|children| {
            children
                .iter()
                .all(|child| whole_but(world, child, bounds, scrolls))
        });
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

/// The text drawn in `entity` and everything in it, in order, as `texts`.
fn drawn_texts(world: &World, entity: Entity, texts: &mut Vec<String>) {
    if let Some(text) = world.get::<Text>(entity) {
        texts.push(text.0.clone());
    }
    if let Some(children) = world.get::<Children>(entity) {
        for child in children.iter() {
            drawn_texts(world, child, texts);
        }
    }
}

/// Where the stream stands in the window, in logical pixels, how tall what it holds is,
/// where its view stands, which entries show in it, whether its newest entry is in view and
/// where the mark is drawn; where each control and the count at the rail's edge stand and
/// whether they are whole; and where the composer stands, when it shows, and whether it is
/// whole.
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
    let corners = |at: Rect| [at.min.x, at.min.y, at.width(), at.height()];
    let controls: Vec<Value> = controls
        .into_iter()
        .map(|(entity, control)| {
            let at = area(world, entity).map(corners);
            json!({"choice": control.choice(), "label": control.label(), "at": at,
                   "whole": whole(world, entity, bounds)})
        })
        .collect();
    // Where the stream's view stands, and the first and the last entry of the seat's
    // history that show in it.
    let view = world
        .query_filtered::<Entity, With<Viewport>>()
        .iter(world)
        .next()
        .and_then(|entity| area(world, entity));
    let entries: Vec<(Entity, usize)> = world
        .query::<(Entity, &Entry)>()
        .iter(world)
        .map(|(entity, entry)| (entity, entry.0))
        .collect();
    // The reader's place: the first entry that shows in the view, and how far into it, as
    // a share of its height, the view's top is.
    let top = view.and_then(|view| {
        let (at, index) = entries
            .iter()
            .filter_map(|(entity, index)| Some((area(world, *entity)?, *index)))
            .filter(|(at, _)| at.max.y > view.min.y + 0.5)
            .min_by_key(|(_, index)| *index)?;
        Some(json!({"entry": index, "into": (view.min.y - at.min.y) / at.height().max(1.0)}))
    });
    let in_view = view.and_then(|view| {
        let shown: Vec<usize> = entries
            .into_iter()
            .filter(|(entity, _)| {
                area(world, *entity)
                    .is_some_and(|at| at.max.y > view.min.y + 0.5 && at.min.y < view.max.y - 0.5)
            })
            .map(|(_, index)| index)
            .collect();
        Some([*shown.iter().min()?, *shown.iter().max()?])
    });
    // The mark as it is drawn in the stream.
    let mark = world
        .query_filtered::<Entity, With<Unread>>()
        .iter(world)
        .next()
        .and_then(|entity| area(world, entity))
        .map(corners);
    // The count of the entries below, at the rail's edge.
    let new_below = world
        .query_filtered::<Entity, With<NewBelow>>()
        .iter(world)
        .next()
        .map(|entity| {
            json!({"at": area(world, entity).map(corners),
                   "whole": whole(world, entity, bounds)})
        });
    // The way back from a note's moment, at the rail's edge.
    let back = world
        .query_filtered::<Entity, With<Back>>()
        .iter(world)
        .next()
        .map(|entity| {
            json!({"at": area(world, entity).map(corners),
                   "whole": whole(world, entity, bounds)})
        });
    // The composer, under the stream, when it shows.
    let dock = world
        .query_filtered::<(Entity, &Node), With<Dock>>()
        .iter(world)
        .find(|(_, node)| node.display != Display::None)
        .map(|(entity, _)| entity);
    let composer = dock
        .and_then(|dock| Some((dock, area(world, dock)?)))
        .map(|(dock, at)| {
            let mut texts = Vec::new();
            drawn_texts(world, dock, &mut texts);
            json!({"left": at.min.x, "top": at.min.y, "width": at.width(), "height": at.height(),
               "whole": whole(world, dock, bounds), "texts": texts})
        });
    // The controls of a tray that waits for the owner's choice, in the stream.
    let mut tray: Vec<(Entity, String)> = world
        .query::<(Entity, &Named)>()
        .iter(world)
        .filter(|(_, named)| [tray::ROLL, tray::WITHDRAW].contains(&named.0.as_str()))
        .map(|(entity, named)| (entity, named.0.clone()))
        .collect();
    tray.sort_by(|one, other| one.1.cmp(&other.1));
    let tray: Vec<Value> = tray
        .into_iter()
        .map(|(entity, name)| {
            json!({"name": name, "at": area(world, entity).map(corners),
                   "whole": whole(world, entity, bounds)})
        })
        .collect();
    // The rail across the top.
    let rail = world
        .query_filtered::<Entity, With<Rail>>()
        .iter(world)
        .next()
        .and_then(|entity| area(world, entity))
        .map(corners);
    // The open dice tray, in the stream, as a whole.
    let open_tray = world
        .query_filtered::<Entity, With<tray::TrayOf>>()
        .iter(world)
        .next()
        .map(|entity| {
            json!({"at": area(world, entity).map(corners),
                   "whole": whole(world, entity, bounds)})
        });
    // The sitting panel, when it shows, and its acts and the rail's button that opens it.
    let mut acts: Vec<(Entity, Act)> = world
        .query::<(Entity, &Act)>()
        .iter(world)
        .map(|(entity, act)| (entity, *act))
        .collect();
    acts.sort_by_key(|(_, act)| Act::ALL.iter().position(|each| each == act));
    let acts: Vec<Value> = acts
        .into_iter()
        .map(|(entity, act)| {
            json!({"choice": act.choice(), "label": act.label(),
                   "at": area(world, entity).map(corners), "whole": whole(world, entity, bounds),
                   "marked": world.get::<crate::sitting::Marked>(entity).is_some(),
                   "brings": world.get::<crate::sitting::Brings>(entity).map(|brings| &brings.0)})
        })
        .collect();
    let panel = world
        .query_filtered::<(Entity, &Node), With<Panel>>()
        .iter(world)
        .find(|(_, node)| node.display != Display::None)
        .map(|(entity, _)| entity)
        .and_then(|entity| Some((entity, area(world, entity)?)))
        .map(|(entity, at)| {
            let mut texts = Vec::new();
            drawn_texts(world, entity, &mut texts);
            json!({"at": corners(at), "whole": whole(world, entity, bounds), "texts": texts})
        });
    let sitting = world.resource::<Sitting>();
    let width = viewport.map_or(0.0, |size| size.x);
    let folded = crate::sitting::Sides::of(*world.resource::<Look>(), width).folded;
    let sitting = json!({"folded": folded, "open": sitting.open(), "asked": sitting.asked(),
                         "panel": panel, "acts": acts});
    let journal = journal_layout(world, folded, bounds);
    let selection = selection::layout(world, view, |world, entity| whole(world, entity, bounds));
    json!({"selection": selection,
           "viewport": viewport.map(|size| [size.x, size.y]), "rail": rail, "stream": stream,
           "view": view.map(corners), "in_view": in_view, "top": top, "follows_newest": follows,
           "mark": mark, "new_below": new_below, "back": back, "controls": controls,
           "composer": composer,
           "tray": tray, "open_tray": open_tray, "sitting": sitting, "journal": journal})
}

/// Where the stream's view shows a gap between two entries, in logical pixels: places the
/// wheel can turn over the stream without resting on an entry.
fn gaps(world: &mut World, viewport: Entity) -> Vec<Vec2> {
    let Some(view) = area(world, viewport) else {
        return Vec::new();
    };
    let mut spans: Vec<(usize, Rect)> = world
        .query::<(Entity, &Entry)>()
        .iter(world)
        .map(|(entity, entry)| (entity, entry.0))
        .collect::<Vec<_>>()
        .into_iter()
        .filter_map(|(entity, index)| Some((index, area(world, entity)?)))
        .collect();
    spans.sort_by(|one, other| one.1.min.y.total_cmp(&other.1.min.y));
    spans
        .windows(2)
        .filter(|pair| pair[1].1.min.y - pair[0].1.max.y >= 2.0)
        .map(|pair| Vec2::new(view.center().x, (pair[0].1.max.y + pair[1].1.min.y) / 2.0))
        .filter(|at| at.y > view.min.y + 1.0 && at.y < view.max.y - 1.0)
        .collect()
}

/// Where the journal stands: whether it is folded with the panel and open over the
/// conversation, its page and the notes in it, whether its last note shows, the line with the
/// caret in the note being written, the ribbon it folds to, and the control that keeps the
/// entry the pointer rests on.
fn journal_layout(world: &mut World, folded: bool, bounds: Rect) -> Value {
    let corners = |at: Rect| [at.min.x, at.min.y, at.width(), at.height()];
    let shown = |world: &mut World, entity: Entity| {
        world
            .get::<Node>(entity)
            .is_some_and(|node| node.display != Display::None)
    };
    let page = world
        .query_filtered::<Entity, With<Page>>()
        .iter(world)
        .next()
        .filter(|entity| shown(world, *entity))
        .and_then(|entity| Some((entity, area(world, entity)?)))
        .map(|(entity, at)| {
            let mut texts = Vec::new();
            drawn_texts(world, entity, &mut texts);
            let scrolls = |entity| world.get::<NotesList>(entity).is_some();
            json!({"at": corners(at), "whole": whole_but(world, entity, bounds, scrolls),
                   "texts": texts})
        });
    let list = world
        .query_filtered::<Entity, With<NotesList>>()
        .iter(world)
        .next()
        .and_then(|entity| area(world, entity));
    let mut fields: Vec<(String, Rect)> = world
        .query::<(Entity, &Named)>()
        .iter(world)
        .filter(|(_, named)| named.0.starts_with(crate::journal::NOTE))
        .map(|(entity, named)| (entity, named.0.clone()))
        .collect::<Vec<_>>()
        .into_iter()
        .filter_map(|(entity, name)| Some((name, area(world, entity)?)))
        .collect();
    fields.sort_by(|one, other| one.1.min.y.total_cmp(&other.1.min.y));
    let end_shows = match (list, fields.last()) {
        (Some(list), Some((_, last))) => {
            last.max.y <= list.max.y + 0.5 && last.min.y >= list.min.y - 0.5
        }
        _ => true,
    };
    let notes: Vec<Value> = fields
        .iter()
        .map(|(name, at)| json!({"name": name, "at": corners(*at)}))
        .collect();
    // The line with the caret in the note whose field has focus, wherever it stands.
    let caret = world
        .resource::<InputFocus>()
        .get()
        .filter(|entity| world.get::<NoteField>(*entity).is_some())
        .and_then(|entity| {
            let node = world.get::<ComputedNode>(entity)?;
            let (top, bottom) = journal::caret_line(
                world.get::<EditableText>(entity)?,
                world.get::<TextLayoutInfo>(entity)?,
                node,
                world.get::<UiGlobalTransform>(entity)?,
            )?;
            let inverse = node.inverse_scale_factor();
            Some(json!({"note": focused(world), "top": top * inverse,
                        "bottom": bottom * inverse}))
        });
    let ribbon = world
        .query_filtered::<Entity, With<Ribbon>>()
        .iter(world)
        .next()
        .filter(|entity| shown(world, *entity))
        .and_then(|entity| Some((entity, area(world, entity)?)))
        .map(|(entity, at)| {
            let mut texts = Vec::new();
            drawn_texts(world, entity, &mut texts);
            json!({"at": corners(at), "whole": whole(world, entity, bounds), "texts": texts})
        });
    let keep = world
        .query::<(Entity, &KeepControl)>()
        .iter(world)
        .map(|(entity, control)| (entity, control.0))
        .collect::<Vec<_>>()
        .into_iter()
        .next()
        .map(|(entity, index)| {
            json!({"entry": index, "name": journal::keep(index),
                   "at": area(world, entity).map(corners), "whole": whole(world, entity, bounds)})
        });
    // The note controls that show, on the note the pointer rests on or whose field has
    // focus.
    let mut controls: Vec<(Entity, String)> = world
        .query::<(Entity, &Named, &NoteControl, &InheritedVisibility)>()
        .iter(world)
        .filter(|(.., visible)| visible.get())
        .map(|(entity, named, ..)| (entity, named.0.clone()))
        .collect();
    controls.sort_by(|one, other| one.1.cmp(&other.1));
    let controls: Vec<Value> = controls
        .into_iter()
        .map(|(entity, name)| {
            json!({"name": name, "at": area(world, entity).map(corners),
                   "whole": whole(world, entity, bounds)})
        })
        .collect();
    // The line a deleted note leaves in its place, with "Undo".
    let deleted = world
        .query_filtered::<Entity, With<DeletedLine>>()
        .iter(world)
        .next()
        .map(|entity| {
            let mut texts = Vec::new();
            drawn_texts(world, entity, &mut texts);
            json!({"at": area(world, entity).map(corners), "texts": texts})
        });
    let open = world.resource::<Journal>().open();
    json!({"folded": folded, "open": open, "page": page, "list": list.map(corners),
           "notes": notes, "controls": controls, "deleted": deleted, "end_shows": end_shows,
           "caret": caret, "ribbon": ribbon, "keep": keep})
}
