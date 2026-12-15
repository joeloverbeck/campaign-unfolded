//! The reader's place in the stream. While the reader is at the newest entry, the stream
//! follows each new one. Anywhere else the stream stays where it is: a mark stands where the
//! unread entries begin, and the rail's edge says how many arrived below and takes the
//! reader to them. The reader scrolls with the wheel over the stream, and from the keyboard
//! with Page Up and Page Down, which never type. A switch of theme or text size, or a change
//! of the window's size, keeps the entry at the top of the view where it stands.
//!
//! The window remembers how far its seat's conversation was read: how many of the seat's
//! entries the reader has seen to their end, as the table counts how much of a seat's
//! history it showed. It keeps that with its seat and scene in the table's private data
//! folder, readable by the owner alone, so a window closed and reopened marks where the
//! reader stopped. A window that kept nothing for its seat counts the whole conversation as
//! read: the console showed it.

use crate::draw::{LINE, Viewport};
use crate::look::Look;
use crate::shown::{Shown, State};
use bevy::input::mouse::MouseScrollUnit;
use bevy::picking::events::{PointerClick, PointerScroll};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The mark's words.
pub const MARK: &str = "New since you last read";
/// The choice an agent at the window's seat names to press the count at the rail's edge.
pub const CHOICE: &str = "new-below";

/// The words of the count at the rail's edge.
pub fn below(count: usize) -> String {
    format!("{count} new below")
}

/// An entry of the stream, by its place in the seat's history.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry(pub usize);

/// The mark where the unread entries begin.
#[derive(Component)]
pub struct Unread;

/// The count at the rail's edge of the entries below, which takes the reader to them.
#[derive(Component)]
pub struct NewBelow;

/// Where the reader is in the seat's conversation.
#[derive(Resource, Debug)]
pub struct Reading {
    /// The PC the window plays and the scene, once the table's first view has come.
    conversation: Option<(String, String)>,
    /// How many entries the seat's history holds.
    entries: usize,
    /// How many of them the reader has read: those that have stood whole above the view's
    /// foot, counted from the first.
    read: usize,
    /// How many the window keeps as read in its folder.
    kept: Option<usize>,
    /// Where the mark stands: before this entry.
    mark: Option<usize>,
    /// Whether the reader is at the newest entry, which the stream then follows.
    follows: bool,
    /// Where the view stands when the reader is elsewhere, which a change of the layout
    /// keeps; none while the reader's own scrolling has yet to be laid out.
    place: Option<Place>,
    /// Whether the view is still on its way to its place.
    placing: bool,
    /// The count the rail's edge shows.
    edge: Option<usize>,
}

impl Default for Reading {
    fn default() -> Self {
        Self {
            conversation: None,
            entries: 0,
            read: 0,
            kept: None,
            mark: None,
            follows: true,
            place: None,
            placing: false,
            edge: None,
        }
    }
}

/// Where the view's top stands: at a point of an anchor, a share `into` of its height down
/// from its top, less `lead` logical pixels, so the anchor stands that far below it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    at: Anchor,
    into: f32,
    lead: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Anchor {
    Entry(usize),
    Mark,
}

/// How far below the view's top the reader is taken to the unread entries: the mark stands
/// clear of the count at the rail's edge, which may still be there.
const LEAD: f32 = 44.0;

impl Reading {
    /// The table's first view of the seat: `entries` entries in its history, of which the
    /// window `kept` that many as read. The reader starts at the mark, or at the newest
    /// entry when nothing is unread.
    pub fn opened(&mut self, conversation: (String, String), entries: usize, kept: Option<usize>) {
        let read = kept.unwrap_or(entries).min(entries);
        *self = Self {
            conversation: Some(conversation),
            entries,
            read,
            kept,
            ..Self::default()
        };
        if read < entries {
            self.mark = Some(read);
            self.to_unread();
        }
    }

    /// The seat's history now holds `entries` entries. Those that arrive while the reader is
    /// elsewhere and has read everything before them are marked where they begin.
    pub fn grew(&mut self, entries: usize) {
        if entries > self.entries && !self.follows && self.read == self.entries {
            self.mark = Some(self.entries);
        }
        self.entries = entries;
        self.read = self.read.min(entries);
    }

    /// The reader has seen the first `seen` entries to their end.
    pub fn saw(&mut self, seen: usize) {
        self.read = self.read.max(seen.min(self.entries));
    }

    /// How many entries the reader has not read, all of them below where the reader read
    /// to.
    pub fn below(&self) -> usize {
        self.entries - self.read
    }

    /// Where the mark stands: before this entry of the seat's history.
    pub fn mark(&self) -> Option<usize> {
        self.mark.filter(|mark| *mark < self.entries)
    }

    pub fn follows(&self) -> bool {
        self.follows
    }

    /// Whether the view is still on its way to the reader's place.
    pub fn placing(&self) -> bool {
        self.placing
    }

    /// Whether the rail's edge shows the count of what the reader has not read.
    pub fn edge_drawn(&self) -> bool {
        self.edge == Some(self.below())
    }

    /// Take the reader to the first entry not read: to the mark when they begin there.
    pub fn to_unread(&mut self) {
        if self.below() == 0 {
            return;
        }
        let at = if self.mark() == Some(self.read) {
            Anchor::Mark
        } else {
            Anchor::Entry(self.read)
        };
        self.follows = false;
        self.place = Some(Place {
            at,
            into: 0.0,
            lead: LEAD,
        });
    }

    /// The rail's edge now shows `count`.
    pub fn drew_edge(&mut self, count: usize) {
        self.edge = Some(count);
    }

    /// The reader moved `view` to `to`, in logical pixels: at its end, the reader is at the
    /// newest entry, which the stream then follows.
    fn scrolled(&mut self, to: f32, view: View, position: &mut ScrollPosition) {
        self.follows = view.at_end(to);
        self.place = None;
        self.placing = false;
        position.y = if self.follows { f32::MAX } else { to };
    }
}

/// Where the stream's view stands over what it holds, in logical pixels.
#[derive(Clone, Copy, Debug)]
struct View {
    /// How far down the view is scrolled, and how far it can be.
    scroll: f32,
    end: f32,
    height: f32,
    /// One physical pixel.
    pixel: f32,
}

impl View {
    fn of(node: &ComputedNode) -> Self {
        let inverse = node.inverse_scale_factor();
        let height = node.size().y * inverse;
        Self {
            scroll: node.scroll_position.y * inverse,
            end: (node.content_size().y * inverse - height).max(0.0),
            height,
            pixel: inverse,
        }
    }

    /// Whether `scroll` is at the view's end. The layout scrolls by whole physical pixels,
    /// rounding down, so a view less than one short of an end that falls between them is at
    /// it.
    fn at_end(self, scroll: f32) -> bool {
        scroll > self.end - self.pixel
    }
}

/// Where a node stands in the window, in logical pixels: its top and its height.
#[derive(Clone, Copy, Debug)]
struct Span {
    top: f32,
    height: f32,
}

impl Span {
    fn of(node: &ComputedNode, transform: &UiGlobalTransform) -> Self {
        let inverse = node.inverse_scale_factor();
        let height = node.size().y * inverse;
        Self {
            top: transform.translation.y * inverse - height / 2.0,
            height,
        }
    }

    fn bottom(self) -> f32 {
        self.top + self.height
    }
}

/// How far a turn of the wheel by a line moves the stream: three lines of what is said.
fn wheel_line(look: &Look) -> f32 {
    3.0 * LINE * look.scale()
}

/// The share of the view's height that Page Up and Page Down move it by.
const PAGE: f32 = 0.85;

/// The wheel turned over the stream.
pub fn wheel(
    mut scroll: On<PointerScroll>,
    look: Res<Look>,
    viewport: Single<(&ComputedNode, &mut ScrollPosition), With<Viewport>>,
    mut reading: ResMut<Reading>,
) {
    scroll.propagate(false);
    let by = match scroll.unit {
        MouseScrollUnit::Line => scroll.y * wheel_line(&look),
        MouseScrollUnit::Pixel => scroll.y,
    };
    let (node, mut position) = viewport.into_inner();
    let view = View::of(node);
    // The wheel turned up moves the view toward the first entry.
    reading.scrolled((view.scroll - by).clamp(0.0, view.end), view, &mut position);
}

/// Page Up and Page Down, which move the view by most of its height.
pub fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    viewport: Single<(&ComputedNode, &mut ScrollPosition), With<Viewport>>,
    mut reading: ResMut<Reading>,
) {
    let (node, mut position) = viewport.into_inner();
    let view = View::of(node);
    let by = if keys.just_pressed(KeyCode::PageUp) {
        -view.height * PAGE
    } else if keys.just_pressed(KeyCode::PageDown) {
        view.height * PAGE
    } else {
        return;
    };
    reading.scrolled((view.scroll + by).clamp(0.0, view.end), view, &mut position);
}

/// A click on the count at the rail's edge.
pub fn press(click: On<PointerClick>, mut reading: ResMut<Reading>) {
    if click.button == PointerButton::Primary {
        reading.to_unread();
    }
}

/// While the reader is at the newest entry, the stream's end stays in view, as the layout
/// places a scroll past it.
pub fn follow(reading: Res<Reading>, mut viewport: Single<&mut ScrollPosition, With<Viewport>>) {
    if reading.follows && viewport.y != f32::MAX {
        viewport.y = f32::MAX;
    }
}

/// Once the stream is laid out: move the view to the reader's place if the layout moved it,
/// count what the reader has read, and keep it.
pub fn settle(
    mut reading: ResMut<Reading>,
    viewport: Single<(&ComputedNode, &UiGlobalTransform, &mut ScrollPosition), With<Viewport>>,
    entries: Query<(&Entry, &ComputedNode, &UiGlobalTransform)>,
    unread: Query<(&ComputedNode, &UiGlobalTransform), With<Unread>>,
    kept: Res<Kept>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let reading = &mut *reading;
    let Some((pc, scene)) = reading.conversation.clone() else {
        return;
    };
    let (node, transform, mut position) = viewport.into_inner();
    let view = View::of(node);
    let top = Span::of(node, transform).top;
    let mut spans: Vec<(usize, Span)> = entries
        .iter()
        .map(|(entry, node, transform)| (entry.0, Span::of(node, transform)))
        .collect();
    spans.sort_by_key(|(index, _)| *index);
    if !reading.follows
        && let Some(place) = reading.place
    {
        let anchor = match place.at {
            Anchor::Entry(index) => spans
                .iter()
                .find(|(at, _)| *at == index)
                .map(|(_, span)| *span),
            Anchor::Mark => unread
                .iter()
                .next()
                .map(|(node, transform)| Span::of(node, transform)),
        };
        match anchor {
            Some(anchor) => {
                let wanted =
                    (view.scroll + anchor.top + place.into * anchor.height - place.lead - top)
                        .clamp(0.0, view.end);
                if (wanted - view.scroll).abs() >= 1.0 {
                    position.y = wanted;
                    reading.placing = true;
                    redraw.write(RequestRedraw);
                    return;
                }
            }
            // The stream is not drawn yet.
            None if spans.len() < reading.entries => {
                reading.placing = true;
                redraw.write(RequestRedraw);
                return;
            }
            None => {}
        }
    }
    reading.placing = false;
    if !reading.follows && view.at_end(view.scroll) {
        reading.follows = true;
        position.y = f32::MAX;
    }
    // The place to keep: the first entry that shows in the view, and how far into it the
    // view's top is.
    reading.place = if reading.follows {
        None
    } else {
        spans
            .iter()
            .find(|(_, span)| span.bottom() > top + 0.5)
            .map(|(index, span)| Place {
                at: Anchor::Entry(*index),
                into: (top - span.top) / span.height.max(1.0),
                lead: 0.0,
            })
    };
    let foot = top + view.height + 0.5;
    let seen = spans
        .iter()
        .enumerate()
        .take_while(|(order, (index, span))| order == index && span.bottom() <= foot)
        .count();
    reading.saw(seen);
    if reading.kept != Some(reading.read) {
        if let Err(error) = kept.write(&pc, &scene, reading.read) {
            warn!("The window cannot keep how far its seat's conversation was read: {error}");
        }
        reading.kept = Some(reading.read);
    }
    if !reading.edge_drawn() {
        redraw.write(RequestRedraw);
    }
}

/// Where the window keeps how far each seat's conversation was read: a file in the table's
/// private data folder.
#[derive(Resource)]
pub struct Kept {
    path: PathBuf,
}

/// The file's name.
pub const FILE: &str = "window-reading.json";

/// How far one seat's conversation was read, and in which scene.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    scene: String,
    read: usize,
}

impl Kept {
    /// The reading positions kept in `folder`, the table's private data folder.
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            path: folder.join(FILE),
        }
    }

    /// How many entries of `pc`'s conversation in `scene` were read, when the window kept
    /// it.
    pub fn read(&self, pc: &str, scene: &str) -> Result<Option<usize>, String> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("cannot read {}: {error}", self.path.display())),
        };
        let stored: BTreeMap<String, Stored> = serde_json::from_str(&text).map_err(|error| {
            format!(
                "{} holds no reading positions: {error}",
                self.path.display()
            )
        })?;
        Ok(stored
            .get(pc)
            .filter(|stored| stored.scene == scene)
            .map(|stored| stored.read))
    }

    /// Keep that `read` entries of `pc`'s conversation in `scene` were read, readable by the
    /// owner alone, beside what the other seats keep.
    pub fn write(&self, pc: &str, scene: &str, read: usize) -> Result<(), String> {
        campaign_table::private::update(&self.path, |text| {
            // The window alone writes the file: what it cannot read as reading positions,
            // which it said when it started, it replaces.
            let mut stored: BTreeMap<String, Stored> = text
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default();
            stored.insert(
                pc.to_owned(),
                Stored {
                    scene: scene.to_owned(),
                    read,
                },
            );
            let text = serde_json::to_string(&stored).map_err(|error| error.to_string())?;
            Ok(format!("{text}\n"))
        })
    }
}

/// Take the table's view: the first opens the conversation where the reader stopped, and
/// each later one counts what arrived.
pub fn arrive(shown: Res<Shown>, kept: Res<Kept>, mut reading: ResMut<Reading>) {
    if !shown.is_changed() || shown.state() == State::Joining {
        return;
    }
    let Some(entries) = shown.entries() else {
        return;
    };
    if reading.conversation.is_some() {
        reading.grew(entries);
        return;
    }
    let read = kept
        .read(shown.plays(), shown.scene())
        .unwrap_or_else(|error| {
            warn!("The window starts with the whole conversation read: {error}");
            None
        });
    reading.opened(
        (shown.plays().to_owned(), shown.scene().to_owned()),
        entries,
        read,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn conversation() -> (String, String) {
        (
            "Ilse Varrow".to_owned(),
            "The Night at Sallow Mill".to_owned(),
        )
    }

    #[test]
    fn a_window_that_kept_nothing_for_its_seat_starts_at_the_newest_entry_with_everything_read() {
        let mut reading = Reading::default();
        reading.opened(conversation(), 12, None);
        assert!(reading.follows(), "The stream follows the newest entry");
        assert_eq!(reading.mark(), None, "No mark");
        assert_eq!(reading.below(), 0, "Nothing unread");
        assert!(!reading.placing());

        // Kept read to the end: the same.
        let mut reading = Reading::default();
        reading.opened(conversation(), 12, Some(12));
        assert!(reading.follows());
        assert_eq!((reading.mark(), reading.below()), (None, 0));
    }

    #[test]
    fn a_window_opened_where_the_reader_stopped_marks_the_first_unread_entry_and_goes_there() {
        let mut reading = Reading::default();
        reading.opened(conversation(), 12, Some(9));
        assert_eq!(
            reading.mark(),
            Some(9),
            "The mark stands before the tenth entry"
        );
        assert_eq!(reading.below(), 3);
        assert!(!reading.follows(), "The reader is taken to the mark");
        assert_eq!(
            reading.place,
            Some(Place {
                at: Anchor::Mark,
                into: 0.0,
                lead: LEAD
            })
        );
        // A count kept for a longer conversation is read as the whole of this one.
        let mut reading = Reading::default();
        reading.opened(conversation(), 12, Some(40));
        assert_eq!((reading.mark(), reading.below()), (None, 0));
    }

    #[test]
    fn entries_arriving_while_the_reader_is_elsewhere_are_marked_where_they_begin_and_counted() {
        let mut reading = Reading::default();
        reading.opened(conversation(), 12, None);
        // At the newest entry, an arrival is followed and moves no mark.
        reading.grew(13);
        reading.saw(13);
        assert_eq!((reading.mark(), reading.below()), (None, 0));

        // Scrolled back, with everything read: the arrivals are marked where they begin.
        reading.follows = false;
        reading.grew(14);
        assert_eq!(reading.mark(), Some(13));
        assert_eq!(reading.below(), 1);
        reading.grew(16);
        assert_eq!(
            reading.mark(),
            Some(13),
            "The mark stays where the unread begin"
        );
        assert_eq!(reading.below(), 3);

        // Reading some of them leaves the mark where they began and counts fewer below.
        reading.saw(15);
        assert_eq!((reading.mark(), reading.below()), (Some(13), 1));
        // What was read stays read, wherever the reader goes.
        reading.saw(2);
        assert_eq!(reading.below(), 1);

        // Taken to them, the reader stands at the first not read.
        reading.to_unread();
        assert_eq!(
            reading.place,
            Some(Place {
                at: Anchor::Entry(15),
                into: 0.0,
                lead: LEAD
            })
        );
        reading.saw(16);
        assert_eq!((reading.mark(), reading.below()), (Some(13), 0));

        // Back at the newest entry, the mark stays; scrolled back again, the next arrivals
        // are marked where they begin.
        reading.follows = true;
        reading.grew(17);
        reading.saw(17);
        assert_eq!((reading.mark(), reading.below()), (Some(13), 0));
        reading.follows = false;
        reading.grew(18);
        assert_eq!((reading.mark(), reading.below()), (Some(17), 1));
    }

    #[test]
    fn taken_to_the_unread_entries_where_they_begin_the_reader_stands_at_the_mark() {
        let mut reading = Reading::default();
        reading.opened(conversation(), 12, None);
        reading.follows = false;
        reading.grew(15);
        reading.to_unread();
        assert_eq!(
            reading.place.map(|place| place.at),
            Some(Anchor::Mark),
            "The mark stands where the first unread entry begins"
        );
        assert!(!reading.follows());
    }

    #[test]
    fn how_far_each_seat_read_is_kept_readable_by_the_owner_alone_and_read_back() {
        let folder = tempfile::tempdir().unwrap();
        let kept = Kept::in_folder(folder.path());
        let (pc, scene) = conversation();
        assert_eq!(kept.read(&pc, &scene), Ok(None), "Nothing kept yet");
        kept.write(&pc, &scene, 31).unwrap();
        kept.write("Garrow Teague", &scene, 30).unwrap();
        let file = folder.path().join(FILE);
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "Only the owner reads it");
        assert_eq!(kept.read(&pc, &scene), Ok(Some(31)));
        assert_eq!(kept.read("Garrow Teague", &scene), Ok(Some(30)));
        kept.write(&pc, &scene, 33).unwrap();
        assert_eq!(kept.read(&pc, &scene), Ok(Some(33)));
        assert_eq!(
            kept.read("Garrow Teague", &scene),
            Ok(Some(30)),
            "Each seat keeps its own"
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(&file).unwrap())
                .unwrap(),
            serde_json::json!({
                "Garrow Teague": {"scene": "The Night at Sallow Mill", "read": 30},
                "Ilse Varrow": {"scene": "The Night at Sallow Mill", "read": 33},
            })
        );
        // Another scene's conversation is not this one; what is not a reading position is
        // refused.
        assert_eq!(kept.read(&pc, "The Ford at Hollin's Reach"), Ok(None));
        std::fs::write(&file, "{\"Ilse Varrow\": {\"read\": \"far\"}}").unwrap();
        assert!(kept.read(&pc, &scene).is_err());
    }
}
