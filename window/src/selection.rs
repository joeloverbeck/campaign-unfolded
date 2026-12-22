//! Picking words from the conversation, as the selected direction, F, draws it
//! (`art/rounds/02-journal`). Dragging over the words of one entry selects them and shows three
//! choices above them: keep these words, keep it all, and copy. From the keyboard, Alt with the
//! up and down arrows marks an entry, Shift with the arrows selects within it, by word when Ctrl
//! is held too, Ctrl+J keeps the selection, or the whole marked entry when nothing is selected,
//! and Ctrl+C copies. Escape ends it and gives the focus back to what had it. A selection stays
//! within one entry: a say's words and its attempt are two.
//!
//! The selection is kept apart from what is drawn: the entry, by its place in the seat's
//! history, and the span of its words, by the places of their characters in the text as it was
//! said. So the words kept or copied are as they were said, whatever their line breaks on
//! screen, and the selection survives the stream being drawn again for an arriving entry, and a
//! change of size or theme. Bevy's read-only text field could not stand in the stream (#109's
//! first probe): the window finds the place under the pointer, and the rectangles a span
//! covers, in the layout Bevy laid each entry's words out with, and paints the selected words
//! as a span of the text with a ground of its own.
//!
//! Kept words cross to the journal in about half a second, as the studies' clip shows, and so
//! does a whole entry kept. Nothing waits for the motion: the note is in the journal at once,
//! and the draft, the focus and the stream's place stay as they were. Copying puts the words
//! on the desktop's own clipboard, through Bevy's.

use crate::composer::Named;
use crate::draw::{Drawing, Frame, Marks, SAID, Viewport};
use crate::faces::{Faces, Set, TABLE};
use crate::journal::{Journal, NoteField, NotesList, Page, Ribbon};
use crate::look::Look;
use crate::reading::{Entry, Reading};
use crate::shown::{Item, Shown};
use crate::sitting::board;
use bevy::clipboard::Clipboard;
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyboardFocusLost, KeyboardInput};
use bevy::input_focus::{AcquireFocus, FocusCause, InputFocus};
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerDrag, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::text::{ComputedTextBlock, LetterSpacing, LineHeight, TextBackgroundColor, TextBrush};
use bevy::window::RequestRedraw;
use parley::{Affinity, Cursor, Layout};
use serde_json::{Value, json};
use std::ops::Range;
use std::time::Duration;

/// The choices over a selection, as an agent at the window's seat names them.
pub const KEEP: &str = "selection:keep";
pub const ALL: &str = "selection:all";
pub const COPY: &str = "selection:copy";

/// The name an agent at the window's seat points at the `word`th word of the entry at `entry`
/// by, counted from the first.
pub fn word(entry: usize, word: usize) -> String {
    format!("word:{entry}:{word}")
}

/// How long kept words take to cross to the journal.
pub const FLIGHT: Duration = Duration::from_millis(500);

/// A span of an entry's words, by the places of their characters: where it began and where it
/// reaches now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub anchor: usize,
    pub focus: usize,
}

impl Span {
    pub fn at(place: usize) -> Self {
        Self {
            anchor: place,
            focus: place,
        }
    }

    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }
}

/// The words of `text`: each run of characters between spaces, by the places of its
/// characters.
pub fn words(text: &str) -> Vec<Range<usize>> {
    let mut words = Vec::new();
    let mut start = None;
    for (place, character) in text.chars().chain([' ']).enumerate() {
        match (character.is_whitespace(), start) {
            (false, None) => start = Some(place),
            (true, Some(begun)) => {
                words.push(begun..place);
                start = None;
            }
            _ => {}
        }
    }
    words
}

/// The place one step from `place` in `text`: one character to the right or the left, or with
/// `by_word` to the end of the next word on the right or the start of the word on the left.
pub fn step(text: &str, place: usize, right: bool, by_word: bool) -> usize {
    let length = text.chars().count();
    let place = place.min(length);
    if !by_word {
        return if right {
            (place + 1).min(length)
        } else {
            place.saturating_sub(1)
        };
    }
    let words = words(text);
    if right {
        words
            .iter()
            .map(|word| word.end)
            .find(|end| *end > place)
            .unwrap_or(length)
    } else {
        words
            .iter()
            .rev()
            .map(|word| word.start)
            .find(|start| *start < place)
            .unwrap_or(0)
    }
}

/// The characters of `text` at the places in `range`.
pub fn slice(text: &str, range: Range<usize>) -> String {
    text.chars().skip(range.start).take(range.len()).collect()
}

/// Where the character at `place` of `text` begins, in bytes.
fn byte(text: &str, place: usize) -> usize {
    text.char_indices()
        .nth(place)
        .map_or(text.len(), |(at, _)| at)
}

/// The place of the character that begins at `at` bytes into `text`.
fn place_of(text: &str, at: usize) -> usize {
    text.char_indices()
        .take_while(|(byte, _)| *byte < at)
        .count()
}

/// What an entry says as it was said, by its place in the seat's history: none for a beat's
/// rule.
fn said(shown: &Shown, entry: usize) -> Option<String> {
    match shown.stream().into_iter().nth(entry) {
        Some(Item::Line(line)) => Some(line.text),
        _ => None,
    }
}

/// The text that shows what an entry says, by the entry's place in the seat's history, with
/// the words as the window draws them: the same characters, but for one no shipped face holds.
#[derive(Component, Clone, Debug)]
pub struct Said {
    pub entry: usize,
    pub text: String,
}

/// The span of a text that is painted as selected.
#[derive(Component, Default, PartialEq)]
struct Painted(Option<Range<usize>>);

/// The choices over a selection.
#[derive(Component)]
pub struct Choices;

/// One choice over a selection.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Choice {
    Keep,
    All,
    Copy,
}

/// The outline of the entry marked from the keyboard.
#[derive(Component)]
pub struct MarkedOutline;

/// Kept words, or a whole entry, on their way to the journal.
#[derive(Component)]
pub struct Flight {
    from: Rect,
    to: Rect,
    began: Duration,
    pub words: String,
}

/// An entry was kept, whole or for the span of its words: they cross to the journal.
#[derive(Message, Clone, Debug)]
pub struct Kept {
    pub entry: usize,
    pub span: Option<Range<usize>>,
}

/// The owner's selection in the conversation.
#[derive(Resource, Default)]
pub struct Selection {
    /// The entry marked or selected in, by its place in the seat's history.
    entry: Option<usize>,
    span: Option<Span>,
    /// Whether the entry was marked from the keyboard.
    marked: bool,
    /// The text the pointer is dragging over.
    dragging: Option<Entity>,
    /// What had focus when the selection began, and its name: it has focus again when the
    /// selection ends, or what took its place by that name if the window drew it again.
    returns: Option<(Entity, Option<String>)>,
    /// What is to have focus again, once the selection ended.
    give_back: Option<(Entity, Option<String>)>,
    /// Whether the choices stand over the selection as it is now.
    placed: bool,
    /// The words last copied, and whether the desktop's clipboard took them.
    copied: Option<(String, bool)>,
}

impl Selection {
    pub fn add(app: &mut App) {
        app.init_resource::<Self>()
            .add_message::<Kept>()
            .add_observer(press)
            .add_observer(drag)
            .add_observer(hold_focus)
            .add_systems(
                Update,
                (keys, give_back)
                    .chain()
                    .before(crate::sitting::keys)
                    .before(crate::look::fit)
                    .after(crate::draw::hear),
            )
            .add_systems(
                Update,
                (released, give_back, paint, outline, place, launch, fly)
                    .chain()
                    .after(crate::draw::draw),
            )
            .add_systems(PostUpdate, reclaim);
    }

    /// Hold the keyboard for the selection, unless it already does: what has focus gives it up
    /// until the selection ends.
    fn hold(&mut self, focus: &mut InputFocus, named: &Query<&Named>) {
        if self.entry.is_none() {
            self.returns = focus
                .get()
                .map(|entity| (entity, named.get(entity).ok().map(|named| named.0.clone())));
            focus.clear();
        }
    }

    fn begin(&mut self, entry: usize, place: usize, focus: &mut InputFocus, named: &Query<&Named>) {
        self.hold(focus, named);
        self.entry = Some(entry);
        self.span = Some(Span::at(place));
        self.marked = false;
        self.placed = false;
    }

    fn mark(&mut self, entry: usize, focus: &mut InputFocus, named: &Query<&Named>) {
        self.hold(focus, named);
        self.entry = Some(entry);
        self.span = None;
        self.marked = true;
        self.placed = false;
    }

    /// End the selection, and give focus back to what had it when `give_back`.
    fn end(&mut self, give_back: bool) {
        if self.entry.is_none() {
            return;
        }
        *self = Self {
            copied: self.copied.take(),
            give_back: self.returns.take().filter(|_| give_back),
            ..Self::default()
        };
    }

    /// Whether what had focus when the selection began is a note of the journal: false once
    /// the selection has ended.
    pub fn began_in_journal(&self, notes: &Query<(), With<NoteField>>) -> bool {
        self.returns.as_ref().is_some_and(|(entity, name)| {
            notes.contains(*entity)
                || name
                    .as_deref()
                    .is_some_and(|name| name.starts_with(crate::journal::NOTE))
        })
    }

    /// The entry and the span of its words selected, when some are.
    fn selected(&self) -> Option<(usize, Range<usize>)> {
        let range = self.span?.range();
        (!range.is_empty()).then_some((self.entry?, range))
    }

    /// The words selected as they were said, or the whole marked entry when none are.
    fn words(&self, shown: &Shown) -> Option<String> {
        let entry = self.entry?;
        let text = said(shown, entry)?;
        match self.selected() {
            Some((_, range)) => Some(slice(&text, range)),
            None if self.marked => Some(text),
            None => None,
        }
    }

    /// Whether the choices are still to be placed over the selection.
    pub fn placing(&self) -> bool {
        self.selected().is_some() && self.dragging.is_none() && !self.placed
    }

    /// The selection as the window's report gives it.
    pub fn report(&self, shown: &Shown) -> Value {
        let selected = self.selected().map(|(_, range)| range);
        json!({
            "entry": self.entry,
            "marked": self.marked,
            "words": selected.and_then(|_| self.words(shown)),
            "span": self.selected().map(|(_, range)| [range.start, range.end]),
            "copied": self.copied.as_ref().map(|(words, desktop)| {
                json!({"words": words, "desktop": desktop})
            }),
        })
    }
}

/// Where a text's words were laid out: the layout, the text's content box in physical pixels
/// and how a physical pixel scales to a logical one.
struct Laid<'a> {
    layout: &'a Layout<TextBrush>,
    node: &'a ComputedNode,
    transform: &'a UiGlobalTransform,
}

impl<'a> Laid<'a> {
    fn of(
        block: &'a ComputedTextBlock,
        node: &'a ComputedNode,
        transform: &'a UiGlobalTransform,
    ) -> Option<Self> {
        let layout = block.buffer();
        (!layout.is_empty() && node.size().x > 0.0).then_some(Self {
            layout,
            node,
            transform,
        })
    }

    /// A point in the window, in logical pixels, in the layout's own.
    fn local(&self, at: Vec2) -> Option<Vec2> {
        let physical = at / self.node.inverse_scale_factor();
        let inverse = self.transform.try_inverse()?;
        Some(inverse.transform_point2(physical) - self.node.content_box().min)
    }

    /// A rectangle in the layout's pixels, in the window's logical ones.
    fn window(&self, at: Rect) -> Rect {
        let scale = self.node.inverse_scale_factor();
        let corner = |point: Vec2| {
            self.transform
                .transform_point2(point + self.node.content_box().min)
                * scale
        };
        Rect::from_corners(corner(at.min), corner(at.max))
    }

    /// The place in `text` nearest the point `at` in the window: past the text's ends, its
    /// nearest end.
    fn place_at(&self, text: &str, at: Vec2) -> Option<usize> {
        let local = self.local(at)?;
        let cursor = Cursor::from_point(self.layout, local.x, local.y);
        Some(place_of(text, cursor.index()))
    }

    /// The rectangles the characters of `text` at `range` cover, a line at a time, in the
    /// window's logical pixels.
    fn boxes(&self, text: &str, range: Range<usize>) -> Vec<Rect> {
        let from =
            Cursor::from_byte_index(self.layout, byte(text, range.start), Affinity::Downstream);
        let to = Cursor::from_byte_index(self.layout, byte(text, range.end), Affinity::Upstream);
        parley::Selection::new(from, to)
            .geometry(self.layout)
            .into_iter()
            .map(|(bounds, _)| {
                self.window(Rect::new(
                    bounds.x0 as f32,
                    bounds.y0 as f32,
                    bounds.x1 as f32,
                    bounds.y1 as f32,
                ))
            })
            .collect()
    }

    /// The place a line above or below `span`'s focus, as the layout moves it.
    fn line(&self, text: &str, span: Span, down: bool) -> usize {
        let cursor = |place: usize| {
            Cursor::from_byte_index(self.layout, byte(text, place), Affinity::Downstream)
        };
        let selection = parley::Selection::new(cursor(span.anchor), cursor(span.focus));
        let moved = if down {
            selection.next_line(self.layout, true)
        } else {
            selection.previous_line(self.layout, true)
        };
        place_of(text, moved.focus().index())
    }
}

/// The texts that show what entries say, with their layouts.
type Texts<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Said,
        &'static ComputedTextBlock,
        &'static ComputedNode,
        &'static UiGlobalTransform,
    ),
>;

/// The text that shows what `entry` says, as it was laid out.
fn text_of<'a>(texts: &'a Texts, entry: usize) -> Option<(Entity, &'a Said, Laid<'a>)> {
    texts
        .iter()
        .find(|(_, said, ..)| said.entry == entry)
        .and_then(|(entity, said, block, node, transform)| {
            Some((entity, said, Laid::of(block, node, transform)?))
        })
}

/// Where a node stands in the window, in logical pixels.
fn area(node: &ComputedNode, transform: &UiGlobalTransform) -> Rect {
    let scale = node.inverse_scale_factor();
    Rect::from_center_size(transform.translation * scale, node.size() * scale)
}

/// Where a press lands, for the selection.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Landed {
    /// On the choices over it, the rail or the sitting panel, which leave it as it is: the
    /// owner changes the theme or the text size with a selection standing.
    Beside,
    /// In the composer or the journal, where the press gives focus as it does.
    Elsewhere,
    /// Anywhere in the stream but an entry's words.
    Stream,
}

/// Where a press on `entity` lands.
fn landed(entity: Entity, parents: &Query<&ChildOf>, places: &Query<Place>) -> Landed {
    let mut at = Some(entity);
    while let Some(entity) = at {
        if let Ok((choices, rail, panel, dock, page)) = places.get(entity) {
            if choices || rail || panel {
                return Landed::Beside;
            }
            if dock || page {
                return Landed::Elsewhere;
            }
        }
        at = parents.get(entity).ok().map(ChildOf::parent);
    }
    Landed::Stream
}

type Place = (
    Has<Choices>,
    Has<crate::draw::Rail>,
    Has<crate::sitting::Panel>,
    Has<crate::composer::Dock>,
    Has<Page>,
);

/// A press on an entry's words begins a selection there. A press in the stream elsewhere ends
/// one, and gives focus back to what had it; a press in the composer or the journal ends it
/// and gives focus as it does.
fn press(
    press: On<PointerPress>,
    texts: Texts,
    parents: Query<&ChildOf>,
    places: Query<Place>,
    named: Query<&Named>,
    mut selection: ResMut<Selection>,
    mut focus: ResMut<InputFocus>,
) {
    if press.entity != press.original_event_target() || press.button != PointerButton::Primary {
        return;
    }
    if let Ok((entity, said, block, node, transform)) = texts.get(press.entity) {
        if let Some(laid) = Laid::of(block, node, transform)
            && let Some(at) = laid.place_at(&said.text, press.pointer.position)
        {
            selection.begin(said.entry, at, &mut focus, &named);
            selection.dragging = Some(entity);
        }
        return;
    }
    match landed(press.entity, &parents, &places) {
        Landed::Beside => {}
        Landed::Elsewhere => selection.end(false),
        Landed::Stream => selection.end(true),
    }
}

/// The pointer dragged from an entry's words moves the selection's end, within that entry.
fn drag(drag: On<PointerDrag>, texts: Texts, mut selection: ResMut<Selection>) {
    if selection.dragging != Some(drag.entity) || drag.button != PointerButton::Primary {
        return;
    }
    let Ok((_, said, block, node, transform)) = texts.get(drag.entity) else {
        return;
    };
    let Some(at) = Laid::of(block, node, transform)
        .and_then(|laid| laid.place_at(&said.text, drag.pointer.position))
    else {
        return;
    };
    if let Some(span) = &mut selection.span
        && span.focus != at
    {
        span.focus = at;
        selection.placed = false;
    }
}

/// A press on an entry's words gives no focus: what had it keeps it until the selection ends.
fn hold_focus(mut acquire: On<AcquireFocus>, texts: Query<(), With<Said>>) {
    if texts.contains(acquire.original_event_target()) {
        acquire.propagate(false);
    }
}

/// The pointer let go: a press that selected nothing ends the selection.
fn released(mut releases: MessageReader<PointerRelease>, mut selection: ResMut<Selection>) {
    let let_go = releases
        .read()
        .any(|release| release.button == PointerButton::Primary);
    if !let_go || selection.dragging.is_none() {
        return;
    }
    selection.dragging = None;
    if selection.selected().is_none() && !selection.marked {
        selection.end(true);
    }
}

/// While the selection holds the keyboard, nothing the window draws again takes it: the
/// composer gives its field focus when it is drawn, as for a change of theme or text size.
/// What had focus before the selection has it again when the selection ends.
fn reclaim(selection: Res<Selection>, mut focus: ResMut<InputFocus>) {
    if selection.entry.is_some() && focus.get().is_some() {
        focus.clear();
    }
}

/// Give focus back to what had it when the selection began, or to what the window drew in its
/// place, by its name.
fn give_back(
    mut selection: ResMut<Selection>,
    mut focus: ResMut<InputFocus>,
    named: Query<(Entity, &Named)>,
    entities: &bevy::ecs::entity::Entities,
) {
    let Some((entity, name)) = selection.give_back.take() else {
        return;
    };
    let alive = entities.contains(entity)
        && named.get(entity).ok().map(|(_, named)| &named.0) == name.as_ref();
    let found = if alive {
        Some(entity)
    } else {
        name.and_then(|name| {
            named
                .iter()
                .find(|(_, named)| named.0 == name)
                .map(|(entity, _)| entity)
        })
    };

    if let Some(entity) = found {
        focus.set(entity, FocusCause::Navigated);
    }
}

/// Which of Ctrl, Shift and Alt are held, key by key in the order the keys came: one frame can
/// take a modifier going down and up around its key, as a quick hand or xdotool gives them.
#[derive(Default)]
struct Held {
    ctrl: bool,
    shift: bool,
    alt: bool,
}

impl Held {
    /// Follow `key`: whether it is a modifier.
    fn follow(&mut self, key: &KeyboardInput) -> bool {
        let down = key.state == ButtonState::Pressed;
        match key.key_code {
            KeyCode::ControlLeft | KeyCode::ControlRight => self.ctrl = down,
            KeyCode::ShiftLeft | KeyCode::ShiftRight => self.shift = down,
            KeyCode::AltLeft | KeyCode::AltRight => self.alt = down,
            _ => return false,
        }
        true
    }
}

/// What the keyboard asks of the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Mark { up: bool },
    Extend { code: KeyCode, by_word: bool },
    Keep,
    Copy,
    End,
}

/// What `key`, pressed with `held`, asks of the selection.
fn asked(key: &KeyboardInput, held: &Held) -> Option<Asked> {
    let arrow = matches!(
        key.key_code,
        KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::ArrowLeft | KeyCode::ArrowRight
    );
    match key.key_code {
        KeyCode::ArrowUp | KeyCode::ArrowDown if held.alt && !held.shift && !held.ctrl => {
            Some(Asked::Mark {
                up: key.key_code == KeyCode::ArrowUp,
            })
        }
        _ if arrow && held.shift && !held.alt => Some(Asked::Extend {
            code: key.key_code,
            by_word: held.ctrl,
        }),
        KeyCode::KeyJ if held.ctrl && !key.repeat => Some(Asked::Keep),
        KeyCode::KeyC if held.ctrl && !key.repeat => Some(Asked::Copy),
        KeyCode::Escape if !key.repeat => Some(Asked::End),
        _ => None,
    }
}

/// The entries the keyboard can mark, in the stream's order: every one but a beat's rule,
/// among those drawn.
fn markable(shown: &Shown, drawn: &[usize]) -> Vec<usize> {
    shown
        .stream()
        .into_iter()
        .enumerate()
        .filter(|(index, item)| matches!(item, Item::Line(_)) && drawn.contains(index))
        .map(|(index, _)| index)
        .collect()
}

/// The entry the keyboard marks next: the one above or below the marked one, or with none
/// marked, the last or the first in view.
fn next_mark(
    markable: &[usize],
    marked: Option<usize>,
    in_view: &[usize],
    up: bool,
) -> Option<usize> {
    match marked {
        Some(marked) if up => markable
            .iter()
            .rev()
            .find(|index| **index < marked)
            .copied(),
        Some(marked) => markable.iter().find(|index| **index > marked).copied(),
        None => {
            let shown = markable.iter().filter(|index| in_view.contains(index));
            if up { shown.max() } else { shown.min() }.copied()
        }
    }
}

/// The keyboard's part: Alt and the up and down arrows mark an entry, Shift and the arrows
/// select within it, by word with Ctrl, Ctrl+J keeps, Ctrl+C copies and Escape ends it.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and changes.
fn keys(
    mut input: MessageReader<KeyboardInput>,
    mut lost: MessageReader<KeyboardFocusLost>,
    mut held: Local<Held>,
    mut buttons: ResMut<ButtonInput<KeyCode>>,
    mut selection: ResMut<Selection>,
    mut acting: Acting,
    texts: Texts,
    entries: Query<(&Entry, &ComputedNode, &UiGlobalTransform)>,
    mut viewport: Query<(&ComputedNode, &UiGlobalTransform, &mut ScrollPosition), With<Viewport>>,
    mut reading: ResMut<Reading>,
) {
    if lost.read().count() > 0 {
        *held = Held::default();
    }
    let mut asks = Vec::new();
    for key in input.read() {
        if held.follow(key) || key.state != ButtonState::Pressed {
            continue;
        }
        if let Some(ask) = asked(key, &held) {
            asks.push(ask);
        }
    }
    for ask in asks {
        match ask {
            Asked::Mark { up } => {
                let drawn: Vec<usize> = entries.iter().map(|(entry, ..)| entry.0).collect();
                let view = viewport
                    .iter()
                    .next()
                    .map(|(node, transform, _)| area(node, transform));
                let in_view: Vec<usize> = entries
                    .iter()
                    .filter(|(_, node, transform)| {
                        let at = area(node, transform);
                        view.is_some_and(|view| at.max.y > view.min.y && at.min.y < view.max.y)
                    })
                    .map(|(entry, ..)| entry.0)
                    .collect();
                let markable = markable(&acting.shown, &drawn);
                let marked = selection.entry;
                let Some(next) = next_mark(&markable, marked, &in_view, up) else {
                    continue;
                };
                selection.mark(next, &mut acting.focus, &acting.named);
                // The marked entry is brought into view, as little as it can be moved.
                let at = entries
                    .iter()
                    .filter(|(entry, ..)| entry.0 == next)
                    .map(|(_, node, transform)| area(node, transform))
                    .reduce(|one, other| one.union(other));
                if let (Some(at), Some((node, transform, mut position))) =
                    (at, viewport.iter_mut().next())
                {
                    let view = area(node, transform);
                    let by = if at.min.y < view.min.y {
                        at.min.y - view.min.y
                    } else if at.max.y > view.max.y {
                        (at.max.y - view.max.y).min(at.min.y - view.min.y)
                    } else {
                        0.0
                    };
                    if by != 0.0 {
                        reading.moved(by, node, &mut position);
                    }
                }
            }
            Asked::Extend { code, by_word } => {
                let Some(entry) = selection.entry else {
                    continue;
                };
                let Some(text) = said(&acting.shown, entry) else {
                    continue;
                };
                let length = text.chars().count();
                let forward = matches!(code, KeyCode::ArrowRight | KeyCode::ArrowDown);
                let span = selection
                    .span
                    .unwrap_or_else(|| Span::at(if forward { 0 } else { length }));
                let focus = match code {
                    KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                        step(&text, span.focus, forward, by_word)
                    }
                    _ => text_of(&texts, entry)
                        .map(|(_, _, laid)| laid.line(&text, span, forward))
                        .unwrap_or(if forward { length } else { 0 }),
                };
                selection.span = Some(Span {
                    anchor: span.anchor,
                    focus,
                });
                selection.placed = false;
            }
            Asked::Keep if selection.entry.is_some() => {
                let whole = selection.selected().is_none();
                acting.keep(&mut selection, whole);
            }
            Asked::Copy if selection.entry.is_some() => acting.copy(&mut selection),
            Asked::End if selection.entry.is_some() => {
                selection.end(true);
                // Escape ends the selection alone: the panel and the journal stay open.
                buttons.clear_just_pressed(KeyCode::Escape);
            }
            _ => {}
        }
    }
}

/// What keeping and copying act on.
#[derive(bevy::ecs::system::SystemParam)]
struct Acting<'w, 's> {
    shown: Res<'w, Shown>,
    journal: ResMut<'w, Journal>,
    focus: ResMut<'w, InputFocus>,
    notes: Query<'w, 's, (), With<NoteField>>,
    named: Query<'w, 's, &'static Named>,
    clipboard: ResMut<'w, Clipboard>,
    kept: MessageWriter<'w, Kept>,
    redraw: MessageWriter<'w, RequestRedraw>,
}

impl Acting<'_, '_> {
    /// Keep the selected words, or the whole entry, in the journal, and end the selection:
    /// focus goes back to what had it, and the journal shows its new end unless the owner was
    /// writing in it.
    fn keep(&mut self, selection: &mut Selection, whole: bool) {
        let Some(entry) = selection.entry else {
            return;
        };
        let writing = selection.began_in_journal(&self.notes);
        let span = selection
            .selected()
            .map(|(_, range)| range)
            .filter(|_| !whole);
        let kept = match &span {
            Some(range) => said(&self.shown, entry).is_some_and(|text| {
                let words = slice(&text, range.clone());
                self.journal.keep_words(entry, &self.shown, writing, &words)
            }),
            None => self.journal.keep_entry(entry, &self.shown, writing),
        };
        if kept {
            self.kept.write(Kept { entry, span });
            self.redraw.write(RequestRedraw);
        }
        selection.end(true);
    }

    /// Copy the selected words, or the whole marked entry, to the desktop's clipboard.
    fn copy(&mut self, selection: &mut Selection) {
        let Some(words) = selection.words(&self.shown) else {
            return;
        };
        let desktop = match self.clipboard.set_text(words.clone()) {
            Ok(()) => true,
            Err(error) => {
                eprintln!("The words could not be copied to the desktop's clipboard: {error:?}");
                false
            }
        };
        selection.copied = Some((words, desktop));
    }
}

/// A press of one of the choices over a selection.
fn chosen(
    event: On<PointerClick>,
    choices: Query<&Choice>,
    mut selection: ResMut<Selection>,
    mut acting: Acting,
) {
    if event.button != PointerButton::Primary {
        return;
    }
    match choices.get(event.entity) {
        Ok(Choice::Keep) => acting.keep(&mut selection, false),
        Ok(Choice::All) => acting.keep(&mut selection, true),
        Ok(Choice::Copy) => acting.copy(&mut selection),
        Err(_) => {}
    }
}

/// Pressing a choice leaves focus where it was.
fn keeps_focus(mut acquire: On<AcquireFocus>) {
    acquire.propagate(false);
}

/// An entry's text as it is painted: its words, how they are set, and what of them is painted.
type Paintable = (
    Entity,
    &'static Said,
    &'static mut Text,
    &'static TextFont,
    &'static TextColor,
    &'static LineHeight,
    &'static LetterSpacing,
    Option<&'static Painted>,
);

/// Paint the selected words of each entry's text with the selection's ground, as a span of the
/// text, and take the span away once they are no longer selected.
fn paint(
    mut commands: Commands,
    selection: Res<Selection>,
    look: Res<Look>,
    mut texts: Query<Paintable>,
) {
    let selected = look.theme.palette().selected;
    for (entity, said, mut text, font, colour, height, spacing, painted) in &mut texts {
        let wanted = selection
            .selected()
            .filter(|(entry, _)| *entry == said.entry)
            .map(|(_, range)| range);
        if painted.is_some_and(|painted| painted.0 == wanted) {
            continue;
        }
        commands.entity(entity).insert(Painted(wanted.clone()));
        if painted.is_none() && wanted.is_none() {
            continue;
        }
        commands.entity(entity).despawn_related::<Children>();
        let Some(range) = wanted else {
            text.0.clone_from(&said.text);
            continue;
        };
        let length = said.text.chars().count();
        text.0 = slice(&said.text, 0..range.start);
        let span = |words: String| (TextSpan(words), font.clone(), *colour, *height, *spacing);
        commands.entity(entity).with_children(|spans| {
            spans.spawn((
                span(slice(&said.text, range.clone())),
                TextBackgroundColor(selected),
            ));
            spans.spawn(span(slice(&said.text, range.end..length)));
        });
    }
}

/// Outline the entry marked from the keyboard.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
fn outline(
    mut commands: Commands,
    selection: Res<Selection>,
    look: Res<Look>,
    faces: Res<Faces>,
    marks: Res<Marks>,
    entries: Query<(Entity, &Entry, Option<&Children>)>,
    outlines: Query<(), With<MarkedOutline>>,
    mut drawn: Local<Option<(Entity, Look)>>,
) {
    let wanted = selection
        .marked
        .then_some(selection.entry)
        .flatten()
        .and_then(|marked| {
            // The innermost entry: a roll stands in its check's tray.
            entries
                .iter()
                .filter(|(_, entry, _)| entry.0 == marked)
                .last()
                .map(|(entity, ..)| entity)
        });
    let alive = |entity: Entity| {
        entries
            .get(entity)
            .ok()
            .and_then(|(_, _, children)| children)
            .is_some_and(|children| children.iter().any(|child| outlines.contains(child)))
    };
    if let Some((on, at)) = *drawn
        && Some(on) == wanted
        && at == *look
        && alive(on)
    {
        return;
    }
    for (_, _, children) in &entries {
        for child in children.into_iter().flatten() {
            if outlines.contains(*child) {
                commands.entity(*child).try_despawn();
            }
        }
    }
    *drawn = None;
    let Some(on) = wanted else {
        return;
    };
    let draw = Drawing::new(&faces, &marks, *look);
    commands
        .entity(on)
        .with_children(|entry| draw.marked_outline(entry));
    *drawn = Some((on, *look));
}

/// Where the choices stand: from the left of the entry, and above the selection's first line or
/// below its last.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Placement {
    Above { left: f32, bottom: f32 },
    Below { left: f32, top: f32 },
}

/// Place the choices over the selection once its words are laid out, from the entry's left, and
/// again whenever the selection, the stream or the look changes.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
fn place(
    mut commands: Commands,
    mut selection: ResMut<Selection>,
    look: Res<Look>,
    faces: Res<Faces>,
    marks: Res<Marks>,
    texts: Texts,
    parents: Query<&ChildOf>,
    entries: Query<(&ComputedNode, &UiGlobalTransform), With<Entry>>,
    viewport: Query<(&ComputedNode, &UiGlobalTransform), With<Viewport>>,
    choices: Query<(), With<Choices>>,
    mut drawn: Local<Option<(Entity, Entity, Placement, Look)>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let wanted = selection
        .selected()
        .filter(|_| selection.dragging.is_none());
    let Some((entry, range)) = wanted else {
        if let Some((_, bar, ..)) = drawn.take() {
            commands.entity(bar).try_despawn();
        }
        return;
    };
    let laid = text_of(&texts, entry).and_then(|(entity, said, laid)| {
        let boxes = laid.boxes(&said.text, range.clone());
        // The entry the words stand in.
        let mut at = parents.get(entity).ok().map(ChildOf::parent);
        while let Some(parent) = at {
            if let Ok((node, transform)) = entries.get(parent) {
                return Some((parent, area(node, transform), boxes));
            }
            at = parents.get(parent).ok().map(ChildOf::parent);
        }
        None
    });
    let Some((on, area_of_entry, boxes)) = laid.filter(|(_, _, boxes)| !boxes.is_empty()) else {
        selection.placed = false;
        redraw.write(RequestRedraw);
        return;
    };
    let scale = look.scale();
    let gap = board(8.0) * scale;
    let height = (CHOICE.size * 1.3 + 2.0 * (board(11.0) + board(2.0))) * scale + 3.0;
    let first = boxes[0];
    let last = boxes[boxes.len() - 1];
    let view = viewport
        .iter()
        .next()
        .map(|(node, transform)| area(node, transform));
    let left = (first.min.x - area_of_entry.min.x).round();
    let placement = if view.is_none_or(|view| first.min.y - height - gap >= view.min.y) {
        Placement::Above {
            left,
            bottom: (area_of_entry.max.y - first.min.y + gap).round(),
        }
    } else {
        Placement::Below {
            left,
            top: (last.max.y - area_of_entry.min.y + gap).round(),
        }
    };
    if let Some((parent, bar, at, drawn_look)) = *drawn
        && parent == on
        && at == placement
        && drawn_look == *look
        && choices.contains(bar)
    {
        selection.placed = true;
        return;
    }
    if let Some((_, bar, ..)) = drawn.take() {
        commands.entity(bar).try_despawn();
    }
    let draw = Drawing::new(&faces, &marks, *look);
    let mut bar = None;
    commands.entity(on).with_children(|entry| {
        bar = Some(draw.choices(entry, placement));
    });
    if let Some(bar) = bar {
        *drawn = Some((on, bar, placement, *look));
    }
    selection.placed = true;
    redraw.write(RequestRedraw);
}

/// Kept words, and whole entries, set out for the journal: from where they stand in the stream
/// to the end of the journal's notes, or to the folded journal's ribbon.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
fn launch(
    mut commands: Commands,
    mut kept: MessageReader<Kept>,
    time: Res<Time>,
    look: Res<Look>,
    faces: Res<Faces>,
    shown: Res<Shown>,
    texts: Texts,
    entries: Query<(&Entry, &ComputedNode, &UiGlobalTransform)>,
    lists: Query<(&ComputedNode, &UiGlobalTransform), With<NotesList>>,
    pages: Query<&Node, With<Page>>,
    ribbons: Query<(&Node, &ComputedNode, &UiGlobalTransform), With<Ribbon>>,
    frame: Single<Entity, With<Frame>>,
) {
    for kept in kept.read() {
        let Some(Item::Line(line)) = shown.stream().into_iter().nth(kept.entry) else {
            continue;
        };
        let words = match &kept.span {
            Some(range) => slice(&line.text, range.clone()),
            None if line.text.is_empty() => line.label.clone().unwrap_or_default(),
            None => line.text.clone(),
        };
        let from = text_of(&texts, kept.entry)
            .and_then(|(_, said, laid)| {
                let range = kept.span.clone().unwrap_or(0..said.text.chars().count());
                laid.boxes(&said.text, range)
                    .into_iter()
                    .reduce(|one, other| one.union(other))
            })
            .or_else(|| {
                entries
                    .iter()
                    .filter(|(entry, ..)| entry.0 == kept.entry)
                    .map(|(_, node, transform)| area(node, transform))
                    .last()
            });
        let page_shows = pages.iter().any(|node| node.display != Display::None);
        let to = lists
            .iter()
            .map(|(node, transform)| area(node, transform))
            .find(|at| page_shows && at.width() > 0.0)
            .map(|list| {
                // The new note's place: the foot of the notes, at the journal's text size.
                let height = WRITTEN_TO_SAID * from.map_or(0.0, |from| from.height());
                let width = list.width().min(from.map_or(0.0, |from| from.width()));
                Rect::new(
                    list.min.x,
                    list.max.y - height,
                    list.min.x + width,
                    list.max.y,
                )
            })
            .or_else(|| {
                ribbons
                    .iter()
                    .find(|(node, ..)| node.display != Display::None)
                    .map(|(_, node, transform)| area(node, transform))
            });
        let (Some(from), Some(to)) = (from, to) else {
            continue;
        };
        let draw_scale = look.scale();
        let palette = look.theme.palette();
        commands.entity(*frame).with_children(|frame| {
            frame
                .spawn((
                    Flight {
                        from,
                        to,
                        began: time.elapsed(),
                        words: words.clone(),
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(from.min.x),
                        top: px(from.min.y),
                        width: px(from.width()),
                        padding: UiRect::axes(px(2.0 * draw_scale), px(0)),
                        border_radius: BorderRadius::all(px(3.0 * draw_scale)),
                        ..default()
                    },
                    UiTransform::IDENTITY,
                    BackgroundColor(palette.selected),
                    GlobalZIndex(5),
                    Pickable::IGNORE,
                ))
                .with_children(|chip| {
                    chip.spawn((
                        Text::new(faces.shown(&words)),
                        SAID.scaled(draw_scale).font(),
                        TextColor(palette.ink),
                        LineHeight::RelativeToFont(1.4),
                        Pickable::IGNORE,
                    ));
                });
        });
    }
}

/// The journal's words against the stream's, in size: the studies' 27 board pixels against
/// 17.5 logical ones at the selected direction's text size.
const WRITTEN_TO_SAID: f32 = board(27.0) / 17.5;

/// Move the words on their way to the journal, easing in and out, and growing smaller to the
/// journal's text; once there, they go.
fn fly(
    mut commands: Commands,
    time: Res<Time>,
    mut flights: Query<(Entity, &Flight, &mut Node, &mut UiTransform)>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    for (entity, flight, mut node, mut transform) in &mut flights {
        let t = (time.elapsed().saturating_sub(flight.began)).as_secs_f32() / FLIGHT.as_secs_f32();
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let eased = t * t * (3.0 - 2.0 * t);
        let centre = flight.from.center().lerp(flight.to.center(), eased);
        let size = flight.from.size();
        let shrink = (flight.to.height() / size.y.max(1.0)).clamp(0.2, 1.0);
        node.left = px(centre.x - size.x / 2.0);
        node.top = px(centre.y - size.y / 2.0);
        transform.scale = Vec2::splat(1.0 + (shrink - 1.0) * eased);
        redraw.write(RequestRedraw);
    }
}

/// The choices' words, as the studies draw them.
const CHOICE: Set = Set::new(TABLE, board(19.0), 700);
const HINT: Set = Set::new(TABLE, board(16.0), 400);

impl Drawing<'_> {
    /// The choices over a selection: keep these words, keep it all, and copy.
    fn choices(&self, entry: &mut ChildSpawnerCommands, placement: Placement) -> Entity {
        let palette = self.palette;
        let (left, bottom, top) = match placement {
            Placement::Above { left, bottom } => (left, Val::Px(bottom), Val::Auto),
            Placement::Below { left, top } => (left, Val::Auto, Val::Px(top)),
        };
        entry
            .spawn((
                Choices,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(left),
                    bottom,
                    top,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(self.px(board(6.0)), self.px(board(2.0))),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(self.px(board(10.0))),
                    ..default()
                },
                BackgroundColor(palette.card),
                BorderColor::all(palette.open),
                GlobalZIndex(2),
            ))
            .observe(keeps_focus)
            .with_children(|bar| {
                let separator = |bar: &mut ChildSpawnerCommands| {
                    bar.spawn((
                        Node {
                            width: px(1),
                            height: self.px(board(22.0)),
                            ..default()
                        },
                        BackgroundColor(palette.line),
                        Pickable::IGNORE,
                    ));
                };
                self.choice(bar, Choice::Keep, KEEP, |button| {
                    button.spawn((
                        ImageNode::new(self.marks.keep.clone()),
                        Node {
                            width: self.px(board(22.0)),
                            height: self.px(board(22.0)),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    self.text_with(
                        button,
                        CHOICE,
                        palette.ink,
                        "Keep these words",
                        Justify::Left,
                        1.3,
                    )
                    .insert(Pickable::IGNORE);
                    self.text_with(button, HINT, palette.soft, "Ctrl+J", Justify::Left, 1.3)
                        .insert(Pickable::IGNORE);
                });
                separator(bar);
                self.choice(bar, Choice::All, ALL, |button| {
                    self.text_with(
                        button,
                        CHOICE.weighing(400),
                        palette.ink,
                        "Keep it all",
                        Justify::Left,
                        1.3,
                    )
                    .insert(Pickable::IGNORE);
                });
                separator(bar);
                self.choice(bar, Choice::Copy, COPY, |button| {
                    self.text_with(
                        button,
                        CHOICE.weighing(400),
                        palette.ink,
                        "Copy",
                        Justify::Left,
                        1.3,
                    )
                    .insert(Pickable::IGNORE);
                });
            })
            .id()
    }

    fn choice(
        &self,
        bar: &mut ChildSpawnerCommands,
        choice: Choice,
        name: &str,
        inside: impl FnOnce(&mut ChildSpawnerCommands),
    ) {
        bar.spawn((
            choice,
            Named(name.to_owned()),
            Node {
                align_items: AlignItems::Center,
                column_gap: self.px(board(8.0)),
                padding: UiRect::axes(self.px(board(14.0)), self.px(board(11.0))),
                ..default()
            },
        ))
        .observe(chosen)
        .observe(keeps_focus)
        .with_children(inside);
    }

    /// The outline of an entry marked from the keyboard, around it, with a tab that says what
    /// the keys do.
    fn marked_outline(&self, entry: &mut ChildSpawnerCommands) {
        let palette = self.palette;
        let out = self.px(board(10.0));
        entry
            .spawn((
                MarkedOutline,
                Node {
                    position_type: PositionType::Absolute,
                    // From the stream's edge, which clips what stands past it.
                    left: px(0),
                    right: self.px(-board(10.0)),
                    top: self.px(-board(8.0)),
                    bottom: self.px(-board(8.0)),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(out),
                    ..default()
                },
                BorderColor::all(palette.open),
                GlobalZIndex(1),
                Pickable::IGNORE,
            ))
            .with_children(|outline| {
                outline
                    .spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: self.px(board(14.0)),
                            bottom: Val::Percent(100.0),
                            align_items: AlignItems::Center,
                            column_gap: self.px(board(8.0)),
                            padding: UiRect::axes(self.px(board(10.0)), self.px(board(3.0))),
                            border_radius: BorderRadius::top(self.px(board(6.0))),
                            ..default()
                        },
                        BackgroundColor(palette.open),
                        Pickable::IGNORE,
                    ))
                    .with_children(|tab| {
                        self.text_with(
                            tab,
                            HINT.weighing(700),
                            palette.on_accent,
                            "Ctrl+J keeps it \u{b7} Shift and the arrows select \u{b7} Esc",
                            Justify::Left,
                            1.3,
                        )
                        .insert(Pickable::IGNORE);
                    });
            });
    }
}

/// Where the `n`th word of an entry stands, for an agent at the window's seat to press: just
/// inside its first character, on its line's middle. `name` is `word:<entry>:<n>`.
pub fn word_place(world: &mut World, name: &str) -> Option<Result<Vec<Vec2>, String>> {
    let rest = name.strip_prefix("word:")?;
    let (entry, n) = rest.split_once(':')?;
    let (entry, n): (usize, usize) = (entry.parse().ok()?, n.parse().ok()?);
    let mut texts = world.query::<(&Said, &ComputedTextBlock, &ComputedNode, &UiGlobalTransform)>();
    let found = texts
        .iter(world)
        .find(|(said, ..)| said.entry == entry)
        .and_then(|(said, block, node, transform)| {
            let laid = Laid::of(block, node, transform)?;
            let word = words(&said.text).into_iter().nth(n)?;
            let first = *laid.boxes(&said.text, word).first()?;
            Some(Vec2::new(first.min.x + 1.0, first.center().y))
        });
    Some(found.map(|at| vec![at]).ok_or_else(|| {
        format!("The entry {entry} shows no word {n} laid out: {name} is not in view.")
    }))
}

/// The name of the word under the pointer, when `entity` is an entry's text: the word whose
/// characters the place under the pointer begins, ends or is in.
pub fn word_under(world: &mut World, entity: Entity) -> Option<String> {
    let cursor = world
        .query_filtered::<&Window, With<bevy::window::PrimaryWindow>>()
        .iter(world)
        .next()?
        .cursor_position()?;
    let said = world.get::<Said>(entity)?;
    let laid = Laid::of(
        world.get::<ComputedTextBlock>(entity)?,
        world.get::<ComputedNode>(entity)?,
        world.get::<UiGlobalTransform>(entity)?,
    )?;
    let at = laid.place_at(&said.text, cursor)?;
    let n = words(&said.text)
        .iter()
        .position(|word| word.start <= at && at <= word.end)?;
    Some(word(said.entry, n))
}

/// Where the selection stands for an agent at the window's seat: its choices, the outline of a
/// marked entry, the words on their way to the journal, and where each word of the entries in
/// `view` stands, in logical pixels.
pub fn layout(
    world: &mut World,
    view: Option<Rect>,
    whole: impl Fn(&World, Entity) -> bool,
) -> Value {
    let corners = |at: Rect| [at.min.x, at.min.y, at.width(), at.height()];
    let area_of = |world: &World, entity: Entity| {
        Some(area(
            world.get::<ComputedNode>(entity)?,
            world.get::<UiGlobalTransform>(entity)?,
        ))
    };
    let bar: Option<Entity> = world
        .query_filtered::<Entity, With<Choices>>()
        .iter(world)
        .next();
    let choices = bar.map(|bar| {
        let mut named: Vec<(Entity, String)> = world
            .query_filtered::<(Entity, &Named), With<Choice>>()
            .iter(world)
            .map(|(entity, named)| (entity, named.0.clone()))
            .collect();
        named.sort_by_key(|(_, name)| [KEEP, ALL, COPY].iter().position(|each| each == name));
        let named: Vec<Value> = named
            .into_iter()
            .map(|(entity, name)| {
                json!({"name": name, "at": area_of(world, entity).map(corners),
                       "whole": whole(world, entity)})
            })
            .collect();
        json!({"at": area_of(world, bar).map(corners), "whole": whole(world, bar),
               "choices": named})
    });
    let outline = world
        .query_filtered::<Entity, With<MarkedOutline>>()
        .iter(world)
        .next()
        .and_then(|entity| area_of(world, entity))
        .map(corners);
    let flights: Vec<Value> = world
        .query::<(Entity, &Flight)>()
        .iter(world)
        .map(|(entity, flight)| (entity, flight.words.clone()))
        .collect::<Vec<_>>()
        .into_iter()
        .map(|(entity, words)| json!({"words": words, "at": area_of(world, entity).map(corners)}))
        .collect();
    let mut texts = world.query::<(&Said, &ComputedTextBlock, &ComputedNode, &UiGlobalTransform)>();
    let mut shown: Vec<(usize, Vec<Value>)> = texts
        .iter(world)
        .filter(|(_, _, node, transform)| {
            let at = area(node, transform);
            view.is_some_and(|view| at.max.y > view.min.y && at.min.y < view.max.y)
        })
        .filter_map(|(said, block, node, transform)| {
            let laid = Laid::of(block, node, transform)?;
            let rects = words(&said.text)
                .into_iter()
                .map(|word| {
                    let boxes = laid.boxes(&said.text, word);
                    json!(boxes.first().map(|first| corners(*first)))
                })
                .collect();
            Some((said.entry, rects))
        })
        .collect();
    shown.sort_by_key(|(entry, _)| *entry);
    let words: Vec<Value> = shown
        .into_iter()
        .map(|(entry, rects)| json!({"entry": entry, "words": rects}))
        .collect();
    json!({"choices": choices, "outline": outline, "flights": flights, "words": words})
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAID_WORDS: &str = "From upriver, a horn: one long note,\nthen  nothing.";

    #[test]
    fn the_words_of_a_text_are_its_runs_between_spaces_and_line_breaks() {
        let found: Vec<String> = words(SAID_WORDS)
            .into_iter()
            .map(|word| slice(SAID_WORDS, word))
            .collect();
        assert_eq!(
            found,
            [
                "From", "upriver,", "a", "horn:", "one", "long", "note,", "then", "nothing."
            ]
        );
    }

    #[test]
    fn a_step_moves_a_character_or_to_a_word_s_end_on_the_right_and_its_start_on_the_left() {
        let text = "a horn: one long";
        assert_eq!(step(text, 0, true, false), 1);
        assert_eq!(
            step(text, 0, false, false),
            0,
            "Nothing is left of the start"
        );
        assert_eq!(
            step(text, 16, true, false),
            16,
            "Nothing is right of the end"
        );
        assert_eq!(step(text, 0, true, true), 1, "To the end of `a`");
        assert_eq!(step(text, 1, true, true), 7, "To the end of `horn:`");
        assert_eq!(
            step(text, 4, true, true),
            7,
            "From inside `horn:` to its end"
        );
        assert_eq!(step(text, 16, false, true), 12, "To the start of `long`");
        assert_eq!(step(text, 12, false, true), 8, "To the start of `one`");
        assert_eq!(step(text, 2, false, true), 0);
        assert_eq!(step(text, 12, true, true), 16);
    }

    #[test]
    fn what_is_kept_or_copied_is_the_text_as_it_was_said_whatever_its_line_breaks() {
        // From `one` to `then`, across the line break the words were said with.
        let mut selection = Selection {
            entry: Some(0),
            span: Some(Span {
                anchor: 41,
                focus: 22,
            }),
            ..default()
        };
        assert_eq!(selection.selected(), Some((0, 22..41)));
        assert_eq!(slice(SAID_WORDS, 22..41), "one long note,\nthen");
        selection.span = Some(Span::at(30));
        assert_eq!(
            selection.selected(),
            None,
            "A span of nothing selects nothing"
        );
        // Places are characters, not bytes.
        assert_eq!(slice("Mistress Fenn \u{2014} who", 14..19), "\u{2014} who");
        assert_eq!(place_of("a\u{2014}b", byte("a\u{2014}b", 2)), 2);
    }

    #[test]
    fn alt_and_the_arrows_mark_from_the_view_then_step_over_rules_and_stop_at_the_ends() {
        let markable = [1, 2, 4, 5, 7];
        assert_eq!(
            next_mark(&markable, None, &[2, 4, 5], true),
            Some(5),
            "Up: the last in view"
        );
        assert_eq!(
            next_mark(&markable, None, &[2, 4, 5], false),
            Some(2),
            "Down: the first"
        );
        assert_eq!(
            next_mark(&markable, Some(4), &[], true),
            Some(2),
            "Over the rule at 3"
        );
        assert_eq!(next_mark(&markable, Some(5), &[], false), Some(7));
        assert_eq!(
            next_mark(&markable, Some(1), &[], true),
            None,
            "Nothing above the first"
        );
        assert_eq!(next_mark(&markable, Some(7), &[], false), None);
    }

    /// `code` going down, with the modifiers held as it does.
    fn pressed(code: KeyCode) -> KeyboardInput {
        use bevy::input::keyboard::{Key, NativeKey};
        KeyboardInput {
            key_code: code,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    #[test]
    fn the_keys_ask_by_the_modifiers_held_as_each_key_came_even_when_they_come_up_in_the_same_frame()
     {
        let mut held = Held::default();
        let mut asks = Vec::new();
        let release = |code| KeyboardInput {
            state: ButtonState::Released,
            ..pressed(code)
        };
        // Alt+Up, Shift+Right, Ctrl+Shift+Left, Ctrl+J and Escape, each modifier down and up
        // around its key, all in one frame.
        for key in [
            pressed(KeyCode::AltLeft),
            pressed(KeyCode::ArrowUp),
            release(KeyCode::ArrowUp),
            release(KeyCode::AltLeft),
            pressed(KeyCode::ShiftLeft),
            pressed(KeyCode::ArrowRight),
            pressed(KeyCode::ControlLeft),
            pressed(KeyCode::ArrowLeft),
            release(KeyCode::ShiftLeft),
            pressed(KeyCode::KeyJ),
            pressed(KeyCode::KeyC),
            release(KeyCode::ControlLeft),
            pressed(KeyCode::KeyJ),
            pressed(KeyCode::Escape),
        ] {
            if !held.follow(&key) && key.state == ButtonState::Pressed {
                asks.push(asked(&key, &held));
            }
        }
        assert_eq!(
            asks,
            [
                Some(Asked::Mark { up: true }),
                Some(Asked::Extend {
                    code: KeyCode::ArrowRight,
                    by_word: false
                }),
                Some(Asked::Extend {
                    code: KeyCode::ArrowLeft,
                    by_word: true
                }),
                Some(Asked::Keep),
                Some(Asked::Copy),
                None,
                Some(Asked::End),
            ]
        );
        // Shift and Alt together, and an arrow alone, ask nothing.
        let mut held = Held {
            shift: true,
            alt: true,
            ..default()
        };
        assert_eq!(asked(&pressed(KeyCode::ArrowDown), &held), None);
        held = Held::default();
        assert_eq!(asked(&pressed(KeyCode::ArrowDown), &held), None);
    }
}
