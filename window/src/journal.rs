//! The owner's journal, as the selected direction, F, draws it (`art/rounds/02-journal`): a
//! stitched page at the left of the conversation that holds whole notes, one under another,
//! each under a label the owner cannot change. Pointing at an entry of the conversation shows
//! a control that keeps it whole: the note arrives at the bottom as it was said, under who said
//! it, its beat and whom it was private with, and the journal shows its new end unless the
//! owner is writing in it. Nothing else moves: the draft, the focus and the stream's place stay
//! as they were. The owner changes a note's text as they like, and writes notes of their own
//! with Ctrl+N or the line at the journal's foot, each labelled with the beat it was begun in;
//! one left blank is not kept. The notes scroll on their own, never the conversation.
//!
//! The journal folds with the sitting panel (`sitting`), to a ribbon at the window's left edge
//! that shows how many notes it holds. The ribbon and Ctrl+B open it over the conversation,
//! where it moves nothing, and Escape closes it. Entries are kept while it is folded.
//!
//! It is the window's alone. It is kept as the drafts are, in a file of its own beside the
//! table's store that only the owner can read, saved as the owner writes and replaced whole,
//! with each character's notes apart and keyed by the scene too, so a store that one day holds
//! more than one scene keeps each scene's notes. No request carries any of it and the table's
//! program never opens it. A file the window cannot read is left as it was, and the journal
//! says so.
//!
//! A kept note's source names the entry by its place in the seat's history, which the table
//! only adds to, so the entry can be found again after the window opens again and after new
//! entries arrive.

use crate::composer::Named;
use crate::draw::{Drawing, Frame, Marks};
use crate::faces::{Faces, NAMES, SPOKEN, Set, TABLE};
use crate::kept;
use crate::look::Look;
use crate::reading::Entry;
use crate::shown::{GM, Item, Shown, State, Who, is_gm, kind_name, listed};
use crate::sitting::{RIBBON, Sides, TOP, board};
use bevy::input::mouse::MouseScrollUnit;
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{AcquireFocus, FocusCause, InputFocus};
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerScroll};
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::text::{EditableText, LineHeight, TextCursorStyle};
use bevy::ui_widgets::{Activate, Button as Pressable, TextInput};
use bevy::window::{PrimaryWindow, RequestRedraw};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

/// The journal's controls and fields, as an agent at the window's seat names them.
pub const RIBBON_NAME: &str = "journal:ribbon";
pub const WRITE: &str = "journal:write";

/// The name of the field of the note at `place` in the journal, counted from the first.
pub fn note(place: usize) -> String {
    format!("journal:note:{place}")
}

/// The name of the control that keeps the entry at `index` of the seat's history whole.
pub fn keep(index: usize) -> String {
    format!("journal:keep:{index}")
}

/// The name an agent at the window's seat points at the entry at `index` by.
pub fn entry(index: usize) -> String {
    format!("entry:{index}")
}

/// Where a note's words came from, written when they were kept and never changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    /// The entry's place in the seat's history, which the table only adds to.
    pub entry: usize,
    /// Who said it, as the stream names them.
    pub speaker: String,
    /// What kind of entry it is, as the window's report names it.
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<u64>,
    /// For words only some seats saw, whom they were private with besides their speaker, as
    /// the stream names them: `you` for the character whose journal it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private: Option<Vec<String>>,
}

/// One note: its text, which is the owner's to change, and for a kept one its source. A note
/// of the owner's own has the beat it was begun in instead.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<Source>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub begun: Option<u64>,
}

impl Note {
    /// The label over the note: who said it and in which beat, or that it is the owner's own.
    pub fn label(&self) -> String {
        let (who, beat) = match &self.kept {
            Some(source) => (source.speaker.as_str(), source.beat),
            None => ("Your note", self.begun),
        };
        match beat {
            Some(beat) => format!("{who} \u{b7} beat {beat}"),
            None => who.to_owned(),
        }
    }

    /// Whom the kept words were private with, in words, when they were.
    pub fn privately(&self) -> Option<String> {
        let with = self.kept.as_ref()?.private.as_ref()?;
        let gm = "the GM";
        let others: Vec<String> = with
            .iter()
            .filter(|name| name.as_str() != gm)
            .cloned()
            .collect();
        Some(if others.is_empty() {
            format!("privately to {gm}")
        } else {
            format!("privately to {}", listed(&others))
        })
    }

    /// Whether it is a note of the owner's own with nothing written in it.
    pub fn blank(&self) -> bool {
        self.kept.is_none() && self.text.trim().is_empty()
    }
}

/// The journal's file: for each character, for each scene, the notes in order.
type Notes = BTreeMap<String, BTreeMap<String, Vec<Note>>>;

/// Where the window keeps the journal at one table: a file beside its store.
pub struct Book(kept::Kept<Notes>);

impl Book {
    pub fn at(path: &Path) -> Self {
        Self(kept::Kept::new(path, "journal"))
    }

    /// The notes of `pc` in `scene`, as they were kept: none when none were.
    pub fn notes(&self, pc: &str, scene: &str) -> Result<Vec<Note>, String> {
        Ok(self
            .0
            .read()?
            .and_then(|mut kept| kept.remove(pc)?.remove(scene))
            .unwrap_or_default())
    }

    /// Keep `notes` as those of `pc` in `scene`, readable by the owner alone, leaving every
    /// other character's and scene's as they were. A note of the owner's own left blank is
    /// not kept.
    pub fn keep(&self, pc: &str, scene: &str, notes: &[Note]) -> Result<(), String> {
        let notes: Vec<Note> = notes.iter().filter(|note| !note.blank()).cloned().collect();
        self.0.change(|kept| {
            let mut kept = kept.unwrap_or_default();
            let scenes = kept.entry(pc.to_owned()).or_default();
            if notes.is_empty() {
                scenes.remove(scene);
            } else {
                scenes.insert(scene.to_owned(), notes);
            }
            if scenes.is_empty() {
                kept.remove(pc);
            }
            kept
        })
    }
}

/// The journal of the character the window plays, as it stands.
#[derive(Resource)]
pub struct Journal {
    book: Book,
    /// The character and the scene whose notes these are, once the table's first view came.
    whose: Option<(String, String)>,
    /// The notes in order, each with the window's own name for it while it runs.
    notes: Vec<(u64, Note)>,
    named: u64,
    /// The notes as they were last kept.
    kept: Vec<Note>,
    /// Why the journal cannot be read or kept.
    trouble: Option<String>,
    /// Whether the folded journal is open over the conversation.
    open: bool,
    /// Moves whenever notes are read or taken away, so the page is drawn again whole.
    again: u64,
    /// The notes added since the page was drawn, which it adds at its end.
    added: Vec<u64>,
    /// The note to give focus once it is drawn.
    focus_next: Option<u64>,
    /// Whether the notes show their end, as they do until the owner scrolls them.
    follows: bool,
    /// Whether the notes show their end once, for a note begun there, though it has focus.
    reveal: bool,
    /// Whether a note's field is still being fitted to its lines.
    fitting: bool,
}

impl Journal {
    pub fn new(book: Book) -> Self {
        Self {
            book,
            whose: None,
            notes: Vec::new(),
            named: 0,
            kept: Vec::new(),
            trouble: None,
            open: false,
            again: 0,
            added: Vec::new(),
            focus_next: None,
            follows: true,
            reveal: false,
            fitting: false,
        }
    }

    pub fn add(app: &mut App, book: Book) {
        app.insert_resource(Self::new(book))
            .add_systems(Startup, spawn.after(crate::draw::frame))
            .add_systems(
                Update,
                (arrive, keys, point, page, ribbon, fit, follow)
                    .chain()
                    .after(crate::draw::draw)
                    .after(crate::look::fit),
            )
            .add_systems(Last, collect);
    }

    /// The table's first view: the notes of `pc` in `scene`, as they were kept. A journal the
    /// window cannot read is left as it was, and the journal says so.
    pub fn opened(&mut self, pc: &str, scene: &str) {
        let notes = match self.book.notes(pc, scene) {
            Ok(notes) => notes,
            Err(trouble) => {
                self.trouble = Some(trouble);
                Vec::new()
            }
        };
        self.whose = Some((pc.to_owned(), scene.to_owned()));
        self.kept = notes.clone();
        self.notes = notes
            .into_iter()
            .map(|note| {
                self.named += 1;
                (self.named, note)
            })
            .collect();
        self.again += 1;
    }

    /// The notes, in order.
    pub fn notes(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter().map(|(_, note)| note)
    }

    /// Whether the folded journal is open over the conversation.
    pub fn open(&self) -> bool {
        self.open
    }

    /// Whether a note is still being fitted to its lines.
    pub fn fitting(&self) -> bool {
        self.fitting
    }

    fn push(&mut self, note: Note) -> u64 {
        self.named += 1;
        self.notes.push((self.named, note));
        self.added.push(self.named);
        self.named
    }

    /// Keep the entry at `index` of the seat's history whole, as `shown` shows it, at the
    /// journal's end. Unless the owner is `writing` in the journal, it shows its new end.
    pub fn keep_entry(&mut self, index: usize, shown: &Shown, writing: bool) -> bool {
        self.keep(index, shown, writing, None)
    }

    /// Keep `words` of the entry at `index`, as they were said, at the journal's end, labelled
    /// as the whole entry would be.
    pub fn keep_words(&mut self, index: usize, shown: &Shown, writing: bool, words: &str) -> bool {
        self.keep(index, shown, writing, Some(words))
    }

    fn keep(&mut self, index: usize, shown: &Shown, writing: bool, words: Option<&str>) -> bool {
        if self.whose.is_none() {
            return false;
        }
        let Some(Item::Line(line)) = shown.stream().into_iter().nth(index) else {
            return false;
        };
        let beat = shown
            .view()
            .and_then(|view| view.history.get(index))
            .and_then(|entry| entry.beat);
        // A pass or an outcome says nothing of its own: its label says what it is.
        let text = if let Some(words) = words {
            words.to_owned()
        } else if line.text.is_empty() {
            line.label.clone().unwrap_or_default()
        } else {
            line.text.clone()
        };
        // Among those who see the words the stream names the speaker as it names everyone.
        let speaker = if line.speaker == shown.plays() {
            "you"
        } else if line.who == Who::Gm {
            "the GM"
        } else {
            line.speaker.as_str()
        };
        let private = line.sees.as_ref().map(|sees| {
            sees.iter()
                .filter(|name| name.as_str() != speaker)
                .cloned()
                .collect()
        });
        self.push(Note {
            text,
            kept: Some(Source {
                entry: index,
                speaker: line.speaker.clone(),
                kind: kind_name(line.kind).to_owned(),
                beat,
                private,
            }),
            begun: None,
        });
        if !writing {
            self.follows = true;
        }
        true
    }

    /// Start a note of the owner's own, begun in `beat`, at the journal's end, and give it
    /// focus: the blank one already there, if there is one.
    pub fn write(&mut self, beat: Option<u64>) {
        if self.whose.is_none() {
            return;
        }
        let id = match self.notes.last() {
            Some((id, note)) if note.blank() => *id,
            _ => self.push(Note {
                text: String::new(),
                kept: None,
                begun: beat,
            }),
        };
        self.focus_next = Some(id);
        self.follows = true;
        self.reveal = true;
    }

    /// Keep the notes as they stand, if they changed: a journal the window could not read
    /// is not replaced.
    fn save(&mut self) {
        let Some((pc, scene)) = &self.whose else {
            return;
        };
        let now: Vec<Note> = self.notes().filter(|note| !note.blank()).cloned().collect();
        if now == self.kept {
            return;
        }
        if self.trouble.is_some() {
            return;
        }
        match self.book.keep(pc, scene, &now) {
            Ok(()) => self.kept = now,
            Err(trouble) => self.trouble = Some(trouble),
        }
    }

    /// What the journal says when its file cannot be read or kept.
    fn notice(&self) -> Option<String> {
        self.trouble.as_ref().map(|_| {
            "Your journal could not be read, so it is left as it was. Nothing written here is \
             kept."
                .to_owned()
        })
    }

    /// The journal as the window's report gives it.
    pub fn report(&self) -> Value {
        let notes: Vec<Value> = self
            .notes()
            .map(|note| {
                json!({"label": note.label(), "privately": note.privately(), "text": note.text,
                       "kept": note.kept, "own": note.kept.is_none()})
            })
            .collect();
        json!({
            "plays": self.whose.as_ref().map(|(pc, _)| pc),
            "notes": notes,
            "count": self.notes.len(),
            "notice": self.notice(),
            "trouble": self.trouble,
        })
    }
}

/// The journal's page, beside the conversation or open over it.
#[derive(Component)]
pub struct Page;

/// The ribbon the folded journal shows at the window's left edge.
#[derive(Component)]
pub struct Ribbon;

/// What scrolls in the page: the notes.
#[derive(Component)]
pub struct NotesList;

/// A note's field, by the window's own name for the note.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct NoteField(u64);

/// The control that keeps the entry at its index of the seat's history.
#[derive(Component, Clone, Copy)]
pub struct KeepControl(pub usize);

/// Spawn the page and the ribbon over the window's frame, at its left.
fn spawn(mut commands: Commands, frame: Single<Entity, With<Frame>>) {
    commands.entity(*frame).with_children(|frame| {
        frame.spawn((
            Page,
            Node {
                display: Display::None,
                ..default()
            },
        ));
        frame
            .spawn((
                Ribbon,
                Named(RIBBON_NAME.to_owned()),
                Node {
                    display: Display::None,
                    ..default()
                },
            ))
            .observe(ribbon_pressed)
            .observe(keeps_focus);
    });
}

/// The table's first view opens the journal of the character the window plays.
fn arrive(shown: Res<Shown>, mut journal: ResMut<Journal>) {
    if journal.whose.is_some() || shown.state() == State::Joining {
        return;
    }
    if shown.view().is_some() {
        journal.opened(shown.plays(), shown.scene());
    }
}

/// The sides of the conversation in the window, if it has one.
fn sides(look: &Look, windows: &Query<&Window, With<PrimaryWindow>>) -> Option<Sides> {
    windows
        .iter()
        .next()
        .map(|window| Sides::of(*look, window.width()))
}

/// Ctrl+N starts a note of the owner's own, opening the folded journal; Ctrl+B opens the
/// folded journal over the conversation and closes it; Escape closes it.
fn keys(
    mut chords: crate::chords::Chords,
    pressed: Res<ButtonInput<KeyCode>>,
    look: Res<Look>,
    windows: Query<&Window, With<PrimaryWindow>>,
    shown: Res<Shown>,
    mut journal: ResMut<Journal>,
) {
    let folded = sides(&look, &windows).is_some_and(|sides| sides.folded);
    for code in chords.pressed() {
        match code {
            KeyCode::KeyN => {
                journal.write(shown.beat());
                if folded {
                    journal.open = true;
                }
            }
            KeyCode::KeyB if folded => journal.open = !journal.open,
            _ => {}
        }
    }
    if pressed.just_pressed(KeyCode::Escape) && journal.open {
        journal.open = false;
    }
}

/// A press of the ribbon opens the folded journal over the conversation, or closes it.
fn ribbon_pressed(event: On<PointerClick>, mut journal: ResMut<Journal>) {
    if event.button == PointerButton::Primary {
        journal.open = !journal.open;
    }
}

/// A press of the line at the journal's foot starts a note of the owner's own.
fn write_pressed(_: On<Activate>, shown: Res<Shown>, mut journal: ResMut<Journal>) {
    journal.write(shown.beat());
}

/// A press of the keep control keeps its entry whole.
fn keep_pressed(
    event: On<PointerClick>,
    controls: Query<&KeepControl>,
    shown: Res<Shown>,
    focus: Res<InputFocus>,
    fields: Query<(), With<NoteField>>,
    mut journal: ResMut<Journal>,
    mut redraw: MessageWriter<RequestRedraw>,
    mut kept: MessageWriter<crate::selection::Kept>,
) {
    if event.button != PointerButton::Primary {
        return;
    }
    let Ok(control) = controls.get(event.entity) else {
        return;
    };
    let writing = focus.get().is_some_and(|entity| fields.contains(entity));
    if journal.keep_entry(control.0, &shown, writing) {
        kept.write(crate::selection::Kept {
            entry: control.0,
            span: None,
        });
        redraw.write(RequestRedraw);
    }
}

/// Pressing the keep control or the ribbon leaves focus where it was: the owner's draft or
/// note keeps it.
fn keeps_focus(mut acquire: On<AcquireFocus>) {
    acquire.propagate(false);
}

/// The wheel turned over the notes scrolls them, and only them.
fn wheel(
    mut scroll: On<PointerScroll>,
    look: Res<Look>,
    mut lists: Query<(&ComputedNode, &mut ScrollPosition), With<NotesList>>,
    mut journal: ResMut<Journal>,
) {
    scroll.propagate(false);
    let Ok((node, mut position)) = lists.get_mut(scroll.entity) else {
        return;
    };
    let by = match scroll.unit {
        MouseScrollUnit::Line => scroll.y * 3.0 * WRITTEN.size * 1.44 * look.scale(),
        MouseScrollUnit::Pixel => scroll.y,
    };
    let inverse = node.inverse_scale_factor();
    let height = node.size().y * inverse;
    let end = (node.content_size().y * inverse - height).max(0.0);
    let to = (node.scroll_position.y * inverse - by).clamp(0.0, end);
    journal.follows = to > end - inverse;
    position.y = if journal.follows { f32::MAX } else { to };
}

/// Show the keep control on the entry of the conversation the pointer rests on: the
/// innermost, since a roll stands in its check's tray. A beat's rule keeps nothing.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
fn point(
    mut commands: Commands,
    hover: Option<Res<HoverMap>>,
    parents: Query<&ChildOf>,
    entries: Query<&Entry>,
    shown: Res<Shown>,
    journal: Res<Journal>,
    look: Res<Look>,
    faces: Res<Faces>,
    marks: Res<Marks>,
    mut shown_on: Local<Option<(Entity, Entity)>>,
) {
    let pointed = hover
        .as_ref()
        .and_then(|hover| hover.get(&PointerId::Mouse))
        .into_iter()
        .flat_map(|hits| hits.keys())
        .find_map(|hit| {
            let mut at = Some(*hit);
            while let Some(entity) = at {
                if let Ok(entry) = entries.get(entity) {
                    return Some((entity, entry.0));
                }
                at = parents.get(entity).ok().map(ChildOf::parent);
            }
            None
        })
        .filter(|(_, index)| {
            journal.whose.is_some() && matches!(shown.stream().get(*index), Some(Item::Line(_)))
        });
    let alive = |entity: Entity| entries.contains(entity);
    if let Some((on, control)) = *shown_on {
        let same = pointed.is_some_and(|(entity, _)| entity == on);
        if same && alive(on) {
            return;
        }
        if alive(on) {
            commands.entity(control).try_despawn();
        }
        *shown_on = None;
    }
    let Some((on, index)) = pointed else {
        return;
    };
    let draw = Drawing::new(&faces, &marks, *look);
    let mut control = None;
    commands.entity(on).with_children(|entry| {
        control = Some(draw.keep_control(entry, index));
    });
    if let Some(control) = control {
        *shown_on = Some((on, control));
    }
}

/// What the page was last drawn from.
#[derive(PartialEq)]
struct Shape {
    look: Look,
    sides: Option<Sides>,
    open: bool,
    again: u64,
    trouble: bool,
}

/// Draw the page again whenever the window's look or width, the fold, the notes read or
/// taken away, or the journal's trouble change, keeping focus on the note that had it; and
/// add the notes kept or begun since at its end.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
fn page(
    mut commands: Commands,
    mut journal: ResMut<Journal>,
    look: Res<Look>,
    faces: Res<Faces>,
    marks: Res<Marks>,
    shown: Res<Shown>,
    windows: Query<&Window, With<PrimaryWindow>>,
    page: Single<Entity, With<Page>>,
    lists: Query<Entity, With<NotesList>>,
    mut fields: Query<(Entity, &NoteField, &mut EditableText)>,
    mut focus: ResMut<InputFocus>,
    mut drawn: Local<Option<Shape>>,
) {
    let sides = sides(&look, &windows);
    let folded = sides.is_none_or(|sides| sides.folded);
    // Unfolded, the journal stands in its place, and nothing is open over the conversation.
    if !folded && journal.open {
        journal.open = false;
    }
    let shows = sides.is_some() && (!folded || journal.open);
    let now = Shape {
        look: *look,
        sides,
        open: journal.open,
        again: journal.again,
        trouble: journal.trouble.is_some(),
    };
    let draw = Drawing::new(&faces, &marks, *look);
    if drawn.as_ref() == Some(&now) {
        // Only notes were added: they take their place at the end.
        let added = std::mem::take(&mut journal.added);
        let Some(list) = lists.iter().next().filter(|_| shows) else {
            return;
        };
        let first = journal.notes.len() - added.len();
        // A note already drawn is given focus where it stands.
        let mut spawned: Vec<(u64, Entity)> = fields
            .iter()
            .map(|(entity, field, _)| (field.0, entity))
            .collect();
        commands.entity(list).with_children(|list| {
            for (place, (id, note)) in journal.notes.iter().enumerate().skip(first) {
                spawned.push((*id, draw.note(list, place, *id, note, &shown)));
            }
        });
        give_focus(&mut journal, &mut focus, &spawned, None, &mut commands);
        return;
    }
    *drawn = Some(now);
    journal.added.clear();
    // The note with focus keeps it, with the keys of this frame that wait in its field.
    let focused = focus
        .get()
        .and_then(|entity| fields.get_mut(entity).ok())
        .map(|(_, field, mut text)| (field.0, std::mem::take(&mut text.pending_edits)));
    commands.entity(*page).despawn_related::<Children>();
    let Some(sides) = sides.filter(|_| shows) else {
        commands.entity(*page).insert(Node {
            display: Display::None,
            ..default()
        });
        if focused.is_some() {
            focus.clear();
        }
        return;
    };
    let scale = look.scale();
    let palette = draw.palette;
    // Open over the conversation, the page stands beside the ribbon it opened from.
    let left = if folded {
        (RIBBON + board(8.0)) * scale
    } else {
        sides.right
    };
    commands.entity(*page).insert((
        Node {
            position_type: PositionType::Absolute,
            left: px(left),
            top: px(TOP * scale),
            bottom: px(board(36.0) * scale),
            width: px(sides.width),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(draw.px(board(14.0))),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(palette.page),
        BorderColor::all(palette.line),
        TabGroup::default(),
    ));
    // The smallest study draws no spine: there the page is too narrow to spare it.
    let spined = sides.width >= board(600.0) * scale;
    let mut spawned = Vec::new();
    let journal_now = &*journal;
    commands.entity(*page).with_children(|page| {
        if spined {
            page.spawn((
                ImageNode::new(draw.marks.spine.clone()),
                // Laid over the page's left, so the page's one column fills it exactly.
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    bottom: px(0),
                    width: draw.px(board(44.0)),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        }
        spawned = draw.journal(page, journal_now, &shown, spined);
    });
    give_focus(&mut journal, &mut focus, &spawned, focused, &mut commands);
}

/// Give focus to the note that is to have it, among those just drawn, or back to the one
/// that had it, with the keys that waited in its field.
fn give_focus(
    journal: &mut Journal,
    focus: &mut InputFocus,
    spawned: &[(u64, Entity)],
    focused: Option<(u64, Vec<bevy::text::TextEdit>)>,
    commands: &mut Commands,
) {
    if let Some(id) = journal.focus_next
        && let Some((_, entity)) = spawned.iter().find(|(drawn, _)| *drawn == id)
    {
        focus.set(*entity, FocusCause::Navigated);
        journal.focus_next = None;
        return;
    }
    let Some((id, waiting)) = focused else {
        return;
    };
    match spawned.iter().find(|(drawn, _)| *drawn == id) {
        Some((_, entity)) => {
            focus.set(*entity, FocusCause::Navigated);
            if !waiting.is_empty() {
                commands
                    .entity(*entity)
                    .queue(move |mut field: EntityWorldMut| {
                        if let Some(mut text) = field.get_mut::<EditableText>() {
                            text.pending_edits.extend(waiting);
                        }
                    });
            }
        }
        None => focus.clear(),
    }
}

/// Draw the ribbon at the window's left edge while the journal is folded, with the count of
/// its notes.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
fn ribbon(
    mut commands: Commands,
    journal: Res<Journal>,
    look: Res<Look>,
    faces: Res<Faces>,
    marks: Res<Marks>,
    windows: Query<&Window, With<PrimaryWindow>>,
    ribbon: Single<Entity, With<Ribbon>>,
    mut drawn: Local<Option<(Look, bool, usize)>>,
) {
    let folded = sides(&look, &windows).is_some_and(|sides| sides.folded);
    let now = (*look, folded, journal.notes.len());
    if drawn.as_ref() == Some(&now) {
        return;
    }
    *drawn = Some(now);
    commands.entity(*ribbon).despawn_related::<Children>();
    if !folded {
        commands.entity(*ribbon).insert(Node {
            display: Display::None,
            ..default()
        });
        return;
    }
    let draw = Drawing::new(&faces, &marks, *look);
    let scale = look.scale();
    let inset = board(10.0);
    commands.entity(*ribbon).insert(Node {
        position_type: PositionType::Absolute,
        left: px(inset * scale),
        top: px(TOP * scale),
        width: px((RIBBON - inset) * scale),
        height: px(board(200.0) * scale),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        padding: UiRect::top(draw.px(board(24.0))),
        ..default()
    });
    commands.entity(*ribbon).with_children(|ribbon| {
        ribbon.spawn((
            ImageNode::new(draw.marks.ribbon.clone()),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                bottom: px(0),
                ..default()
            },
            Pickable::IGNORE,
        ));
        draw.text_with(
            ribbon,
            COUNT.scaled(1.0),
            draw.palette.on_accent,
            &journal.notes.len().to_string(),
            Justify::Center,
            1.2,
        )
        .insert(Pickable::IGNORE);
    });
}

/// Fit each note's field to the lines its text takes, so every note shows whole.
fn fit(mut fields: Query<&mut EditableText, With<NoteField>>, mut journal: ResMut<Journal>) {
    let mut fitting = false;
    for mut text in &mut fields {
        // A text laid out again since it changed: until then its lines are not known.
        let Some(layout) = text.editor.try_layout() else {
            fitting = true;
            continue;
        };
        let lines = layout.len().max(1) as f32;
        if text.visible_lines != Some(lines) {
            text.visible_lines = Some(lines);
            fitting = true;
        }
    }
    if journal.fitting != fitting {
        journal.fitting = fitting;
    }
}

/// While the journal follows its end, and the owner is not writing in it, its notes show
/// their end. While the owner writes they stay where they are, but for a note just begun at
/// the end, which they show.
fn follow(
    mut journal: ResMut<Journal>,
    focus: Res<InputFocus>,
    fields: Query<(), With<NoteField>>,
    mut lists: Query<(&ComputedNode, &mut ScrollPosition), With<NotesList>>,
) {
    let writing = focus.get().is_some_and(|entity| fields.contains(entity));
    let reveal = std::mem::take(&mut journal.reveal);
    for (node, mut position) in &mut lists {
        if reveal {
            position.y = f32::MAX;
        } else if writing {
            // Held where it shows now, so notes added at the end do not move it.
            if position.y == f32::MAX {
                position.y = node.scroll_position.y * node.inverse_scale_factor();
            }
        } else if journal.follows && position.y != f32::MAX {
            position.y = f32::MAX;
        }
    }
}

/// The text in each note's field, as the owner wrote it, into the journal, which is kept. A
/// note of the owner's own left blank goes once nothing is written in it.
fn collect(
    fields: Query<(&NoteField, &EditableText)>,
    focus: Res<InputFocus>,
    mut journal: ResMut<Journal>,
) {
    let journal = &mut *journal;
    for (field, text) in &fields {
        let value = text.value().to_string();
        if let Some((_, note)) = journal.notes.iter_mut().find(|(id, _)| *id == field.0)
            && note.text != value
        {
            note.text = value;
        }
    }
    let focused = focus
        .get()
        .and_then(|entity| fields.get(entity).ok())
        .map(|(field, _)| field.0);
    let before = journal.notes.len();
    let waiting = journal.focus_next;
    journal
        .notes
        .retain(|(id, note)| !note.blank() || Some(*id) == focused || Some(*id) == waiting);
    if journal.notes.len() != before {
        journal.again += 1;
    }
    journal.save();
}

/// The faces' sizes and weights in the journal, as the studies draw them.
const HEADING: Set = Set::new(NAMES, board(30.0), 600);
const UNDER: Set = Set::new(TABLE, board(18.0), 400);
const LABEL: Set = Set::new(TABLE, board(17.0), 700);
const WRITTEN: Set = Set::new(SPOKEN, board(27.0), 400);
const BEGIN: Set = Set::new(SPOKEN, board(23.0), 400).italic();
const HINT: Set = Set::new(TABLE, board(17.0), 400);
const KEEP: Set = Set::new(TABLE, board(19.0), 700);
const COUNT: Set = Set::new(TABLE, board(22.0), 700);

impl Drawing<'_> {
    /// The page's heading, its notes and the line at its foot: the notes' fields, by the
    /// window's names for them.
    fn journal(
        &self,
        page: &mut ChildSpawnerCommands,
        journal: &Journal,
        shown: &Shown,
        spined: bool,
    ) -> Vec<(u64, Entity)> {
        let palette = self.palette;
        let padding = if spined {
            UiRect::new(
                self.px(board(44.0 + 22.0)),
                self.px(board(20.0)),
                self.px(board(20.0)),
                self.px(board(20.0)),
            )
        } else {
            UiRect::new(
                self.px(board(16.0)),
                self.px(board(14.0)),
                self.px(board(18.0)),
                self.px(board(16.0)),
            )
        };
        let mut spawned = Vec::new();
        page.spawn(Node {
            width: percent(100),
            min_width: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: self.px(board(16.0)),
            padding,
            ..default()
        })
        .with_children(|column| {
            column
                .spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(board(12.0)),
                    ..default()
                })
                .with_children(|heading| {
                    self.image(heading, self.marks.journal.clone(), board(36.0));
                    heading
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            min_width: px(0),
                            ..default()
                        })
                        .with_children(|words| {
                            self.text_with(
                                words,
                                HEADING,
                                palette.ink,
                                "Your journal",
                                Justify::Left,
                                1.2,
                            );
                            let pc = journal.whose.as_ref().map_or("", |(pc, _)| pc.as_str());
                            self.text_with(
                                words,
                                UNDER,
                                palette.soft,
                                &format!("{pc} \u{b7} only you can read this"),
                                Justify::Left,
                                1.3,
                            );
                        });
                });
            if let Some(notice) = journal.notice() {
                self.text_with(column, UNDER, palette.open, &notice, Justify::Left, 1.35);
            }
            column
                .spawn((
                    NotesList,
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_height: px(0),
                        flex_direction: FlexDirection::Column,
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    ScrollPosition::default(),
                ))
                .observe(wheel)
                .with_children(|list| {
                    for (place, (id, note)) in journal.notes.iter().enumerate() {
                        spawned.push((*id, self.note(list, place, *id, note, shown)));
                    }
                });
            self.writing_line(column, spined);
        });
        spawned
    }

    /// One note: a rule over it unless it is the first, its label and its text: the field it
    /// returns.
    fn note(
        &self,
        list: &mut ChildSpawnerCommands,
        place: usize,
        id: u64,
        note: &Note,
        shown: &Shown,
    ) -> Entity {
        let palette = self.palette;
        let mut field = Entity::PLACEHOLDER;
        list.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: self.px(board(4.0)),
            padding: UiRect::new(
                self.px(board(12.0)),
                self.px(board(12.0)),
                self.px(board(12.0)),
                self.px(board(14.0)),
            ),
            border: UiRect::top(px(if place == 0 { 0 } else { 1 })),
            flex_shrink: 0.0,
            ..default()
        })
        .insert(BorderColor::all(palette.line))
        .with_children(|body| {
            body.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: self.px(board(10.0)),
                flex_wrap: FlexWrap::Wrap,
                row_gap: self.px(board(4.0)),
                ..default()
            })
            .with_children(|label| {
                let mark = match &note.kept {
                    Some(source) => self.marks.token(whom(source, shown)),
                    None => self.marks.note.clone(),
                };
                self.image(label, mark, board(26.0));
                self.text_with(
                    label,
                    LABEL,
                    palette.soft,
                    &note.label(),
                    Justify::Left,
                    1.3,
                );
                if let Some(privately) = note.privately() {
                    label
                        .spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: self.px(board(6.0)),
                            ..default()
                        })
                        .with_children(|private| {
                            self.image(private, self.marks.private.clone(), board(20.0));
                            self.text_with(
                                private,
                                LABEL.weighing(400),
                                palette.soft,
                                &privately,
                                Justify::Left,
                                1.3,
                            );
                        });
                }
            });
            let (set, ink) = if note.kept.is_some() {
                (WRITTEN, palette.ink)
            } else {
                (WRITTEN.italic(), palette.own)
            };
            field = body
                .spawn((
                    Named(self::note(place)),
                    NoteField(id),
                    TextInput,
                    TabIndex(place as i32),
                    EditableText {
                        allow_newlines: true,
                        visible_lines: Some(1.0),
                        // The window sleeps between events: the caret stays lit.
                        cursor_blink_period: Duration::MAX,
                        ..EditableText::new(&note.text)
                    },
                    set.scaled(self.scale).font(),
                    TextColor(ink),
                    TextCursorStyle {
                        color: palette.open,
                        selection_color: palette.line,
                        ..default()
                    },
                    LineHeight::RelativeToFont(1.44),
                    Node {
                        width: percent(100),
                        ..default()
                    },
                ))
                .id();
        });
        field
    }

    /// The line at the page's foot that starts a note of the owner's own.
    fn writing_line(&self, column: &mut ChildSpawnerCommands, keyed: bool) {
        let palette = self.palette;
        column
            .spawn((
                Named(WRITE.to_owned()),
                Pressable,
                TabIndex(i32::MAX),
                Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(board(12.0)),
                    padding: UiRect::new(
                        self.px(board(14.0)),
                        self.px(board(18.0)),
                        self.px(board(14.0)),
                        self.px(board(14.0)),
                    ),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(self.px(board(12.0))),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(palette.field),
                BorderColor::all(palette.line),
            ))
            .observe(write_pressed)
            .with_children(|line| {
                line.spawn((
                    ImageNode::new(self.marks.note.clone()),
                    Node {
                        width: self.px(board(28.0)),
                        height: self.px(board(28.0)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                self.text_with(
                    line,
                    BEGIN,
                    palette.soft,
                    "Write a note\u{2026}",
                    Justify::Left,
                    1.3,
                )
                .insert(Pickable::IGNORE);
                if keyed {
                    line.spawn((
                        Node {
                            flex_grow: 1.0,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    self.text_with(line, HINT, palette.soft, "Ctrl+N", Justify::Right, 1.3)
                        .insert(Pickable::IGNORE);
                }
            });
    }

    /// The control on an entry of the conversation that keeps it whole: at the entry's upper
    /// right, over what it says.
    fn keep_control(&self, entry: &mut ChildSpawnerCommands, index: usize) -> Entity {
        let palette = self.palette;
        entry
            .spawn((
                KeepControl(index),
                Named(keep(index)),
                Node {
                    position_type: PositionType::Absolute,
                    top: px(0),
                    right: px(0),
                    align_items: AlignItems::Center,
                    column_gap: self.px(board(8.0)),
                    padding: UiRect::axes(self.px(board(12.0)), self.px(board(6.0))),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(self.px(board(8.0))),
                    ..default()
                },
                BackgroundColor(palette.card),
                BorderColor::all(palette.line),
                GlobalZIndex(1),
            ))
            .observe(keep_pressed)
            .observe(keeps_focus)
            .with_children(|control| {
                control.spawn((
                    ImageNode::new(self.marks.keep.clone()),
                    Node {
                        width: self.px(board(22.0)),
                        height: self.px(board(22.0)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                self.text_with(control, KEEP, palette.ink, "Keep", Justify::Left, 1.3)
                    .insert(Pickable::IGNORE);
            })
            .id()
    }
}

/// Whom a kept note's token shows: the GM, a character the GM voices, or a PC as the window
/// numbers them.
fn whom(source: &Source, shown: &Shown) -> Who {
    if source.speaker == GM || is_gm(&source.speaker) {
        Who::Gm
    } else if source.kind == "speech" {
        Who::Npc
    } else {
        shown.whose(&source.speaker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn kept(entry: usize, speaker: &str, beat: u64, private: Option<&[&str]>) -> Note {
        Note {
            text: format!("Words of {speaker}."),
            kept: Some(Source {
                entry,
                speaker: speaker.to_owned(),
                kind: "words".to_owned(),
                beat: Some(beat),
                private: private.map(|names| names.iter().map(|name| (*name).to_owned()).collect()),
            }),
            begun: None,
        }
    }

    fn own(text: &str, beat: u64) -> Note {
        Note {
            text: text.to_owned(),
            kept: None,
            begun: Some(beat),
        }
    }

    #[test]
    fn each_character_has_their_own_notes_at_each_scene_and_only_the_owner_reads_them() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("free-play.journal");
        let book = Book::at(&path);
        let mill = "The Night at Sallow Mill";
        assert_eq!(book.notes("Ilse Varrow", mill), Ok(Vec::new()));

        let ilses = vec![
            kept(12, "Garrow Teague", 3, None),
            own("Watch the wheel.", 3),
        ];
        book.keep("Ilse Varrow", mill, &ilses).unwrap();
        let garrows = vec![own("Odile lies.", 4)];
        book.keep("Garrow Teague", mill, &garrows).unwrap();
        book.keep("Ilse Varrow", "Another scene", &[own("Elsewhere.", 1)])
            .unwrap();

        assert_eq!(book.notes("Ilse Varrow", mill), Ok(ilses.clone()));
        assert_eq!(book.notes("Garrow Teague", mill), Ok(garrows));
        assert_eq!(
            book.notes("Maren Esk", mill),
            Ok(Vec::new()),
            "Nobody else's notes are shown as Maren's"
        );
        assert_eq!(
            book.notes("Ilse Varrow", "Another scene"),
            Ok(vec![own("Elsewhere.", 1)])
        );
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "Only the owner reads or writes the journal");
    }

    #[test]
    fn a_note_of_the_owner_s_own_left_blank_is_not_kept() {
        let folder = tempfile::tempdir().unwrap();
        let book = Book::at(&folder.path().join("free-play.journal"));
        let notes = vec![
            own("  \n ", 2),
            kept(5, "The GM", 2, None),
            own("A thought.", 2),
        ];
        book.keep("Ilse Varrow", "Mill", &notes).unwrap();
        assert_eq!(
            book.notes("Ilse Varrow", "Mill"),
            Ok(vec![kept(5, "The GM", 2, None), own("A thought.", 2)])
        );
    }

    #[test]
    fn a_journal_the_window_cannot_read_is_left_as_it_was_and_the_journal_says_so() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("free-play.journal");
        std::fs::write(&path, "{\"Ilse Varrow\": [not a journal").unwrap();
        let before = std::fs::read(&path).unwrap();
        let mut journal = Journal::new(Book::at(&path));
        journal.opened("Ilse Varrow", "Mill");
        assert!(journal.notice().is_some(), "The journal says so");
        assert_eq!(journal.notes().count(), 0);
        journal.write(Some(2));
        journal.notes[0].1.text = "Written anyway.".to_owned();
        journal.save();
        assert_eq!(
            std::fs::read(&path).unwrap(),
            before,
            "The file is left byte for byte"
        );
    }

    /// The window's keys of the journal, in a window of the smallest size at the text size
    /// `larger` steps past the first, with beat 4 open.
    fn keyboard(folder: &Path, larger: usize) -> App {
        use crate::look::Control;
        use crate::table::Heard;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::input::InputPlugin));
        let mut look = Look::default();
        for _ in 0..larger {
            look = look.pressed(Control::Larger);
        }
        let view = json!({
            "scene": "The Night at Sallow Mill", "pc": "Ilse Varrow", "gm": false,
            "hearers": ["Garrow Teague", "Maren Esk", "the GM"], "history": [],
            "pending": null, "ended": false, "notes": [],
            "beat": {"number": 4, "stage": "open", "said": [], "owed": ["Ilse Varrow"],
                     "attempts": []},
        });
        let mut shown = Shown::default();
        shown.hear(Heard::Seat(Box::new(serde_json::from_value(view).unwrap())));
        let mut journal = Journal::new(Book::at(&folder.join("free-play.journal")));
        journal.opened("Ilse Varrow", "The Night at Sallow Mill");
        app.insert_resource(look)
            .insert_resource(shown)
            .insert_resource(journal)
            .add_systems(Update, keys);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app
    }

    /// Ctrl and `code`, going down and coming up, in one frame; or the key alone.
    fn press(app: &mut App, code: KeyCode, ctrl: bool) {
        use bevy::input::ButtonState::{Pressed, Released};
        use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
        let key = |code, logical: Key, state| KeyboardInput {
            key_code: code,
            logical_key: logical,
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        let other = || Key::Unidentified(NativeKey::Unidentified);
        let mut keys = vec![key(code, other(), Pressed), key(code, other(), Released)];
        if ctrl {
            keys.insert(0, key(KeyCode::ControlLeft, Key::Control, Pressed));
            keys.push(key(KeyCode::ControlLeft, Key::Control, Released));
        }
        for key in keys {
            app.world_mut().write_message(key);
        }
        app.update();
    }

    #[test]
    fn ctrl_n_begins_a_note_in_the_open_beat_and_ctrl_b_and_escape_open_and_close_the_folded_journal()
     {
        let folder = tempfile::tempdir().unwrap();
        // At 1280 wide the panels fold from the step 1.125 on.
        let mut app = keyboard(folder.path(), 2);
        press(&mut app, KeyCode::KeyN, true);
        let journal = app.world().resource::<Journal>();
        assert_eq!(
            journal.notes().cloned().collect::<Vec<_>>(),
            [own("", 4)],
            "A note of the owner's own, begun in beat 4"
        );
        assert!(
            journal.open(),
            "Ctrl+N opens the folded journal to write in"
        );
        assert!(journal.focus_next.is_some(), "and gives the note focus");
        press(&mut app, KeyCode::KeyN, true);
        assert_eq!(
            app.world().resource::<Journal>().notes().count(),
            1,
            "A blank note begun is the one Ctrl+N goes to"
        );

        press(&mut app, KeyCode::KeyB, true);
        assert!(
            !app.world().resource::<Journal>().open(),
            "Ctrl+B closes it"
        );
        press(&mut app, KeyCode::KeyB, true);
        assert!(app.world().resource::<Journal>().open(), "and opens it");
        press(&mut app, KeyCode::Escape, false);
        assert!(
            !app.world().resource::<Journal>().open(),
            "Escape closes it"
        );
        press(&mut app, KeyCode::KeyB, false);
        assert!(
            !app.world().resource::<Journal>().open(),
            "B alone is no chord"
        );

        // Unfolded, the journal stands beside the conversation: Ctrl+B opens nothing over it.
        let mut app = keyboard(folder.path(), 0);
        press(&mut app, KeyCode::KeyB, true);
        assert!(!app.world().resource::<Journal>().open());
    }

    #[test]
    fn a_label_says_who_said_it_in_which_beat_and_whom_it_was_private_with() {
        assert_eq!(
            kept(3, "Garrow Teague", 3, None).label(),
            "Garrow Teague \u{b7} beat 3"
        );
        assert_eq!(kept(3, "Garrow Teague", 3, None).privately(), None);
        assert_eq!(own("Mine.", 4).label(), "Your note \u{b7} beat 4");
        // Garrow's words to the PC whose journal it is, which the GM hears too.
        assert_eq!(
            kept(3, "Garrow Teague", 3, Some(&["you", "the GM"])).privately(),
            Some("privately to you".to_owned())
        );
        // The PC's own words to Maren.
        assert_eq!(
            kept(3, "Ilse Varrow", 3, Some(&["Maren Esk", "the GM"])).privately(),
            Some("privately to Maren Esk".to_owned())
        );
        // A question for the GM alone.
        assert_eq!(
            kept(3, "Ilse Varrow", 3, Some(&["the GM"])).privately(),
            Some("privately to the GM".to_owned())
        );
    }
}
