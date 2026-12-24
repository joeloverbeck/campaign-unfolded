//! The owner's journal, as the selected direction, F, draws it (`art/rounds/02-journal`): a
//! stitched page at the left of the conversation that holds whole notes, one under another,
//! each under a label the owner cannot change. Pointing at an entry of the conversation shows
//! a control that keeps it whole: the note arrives at the bottom as it was said, under who said
//! it, its beat and whom it was private with, and the journal shows its new end unless the
//! owner is writing in it. Nothing else moves: the draft, the focus and the stream's place stay
//! as they were. The owner changes a note's text as they like, and writes notes of their own
//! with Ctrl+N or the line at the journal's foot, each labelled with the beat it was begun in;
//! one left blank is not kept. The notes scroll on their own, never the conversation: while the
//! owner writes, no further than keeps the line with the caret in sight.
//!
//! A kept note's label, or its arrow, goes to its moment in the conversation, and one press
//! returns the reader to where they were (`reading`). A note moves one place up or down, and
//! a deleted one leaves a line in its place, "Note deleted", with "Undo", until another note
//! is deleted or the window closes. A note's controls show while the pointer rests on it or
//! it is being written. From the keyboard, in a note, Ctrl+Up and Ctrl+Down move it, Ctrl+M
//! goes to its moment and back, and Ctrl+D deletes it and leaves the focus on "Undo", which
//! Enter or Space presses.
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
use crate::reading::{Entry, Reading};
use crate::selection::Selection;
use crate::shown::{
    BETWEEN_YOU, GM, Item, Shown, Sign, State, TOLD_THE_GM, Who, decapitalized, first_name, is_gm,
    listed,
};
use crate::sitting::{RIBBON, Sides, TOP, board};
use bevy::input::mouse::MouseScrollUnit;
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{AcquireFocus, FocusCause, InputFocus};
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerScroll};
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::{PointerButton, PointerId, PointerPressState};
use bevy::prelude::*;
use bevy::text::{EditableText, LineHeight, TextCursorStyle, TextLayoutInfo};
use bevy::ui_widgets::{Activate, Button as Pressable, TextInput};
use bevy::window::{PrimaryWindow, RequestRedraw};
use campaign_table::{Kind, noticed_by};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

/// The journal's controls and fields, as an agent at the window's seat names them.
pub const RIBBON_NAME: &str = "journal:ribbon";
pub const WRITE: &str = "journal:write";
/// How the name of every note's field begins, before the note's place.
pub const NOTE: &str = "journal:note:";

/// The name of the field of the note at `place` in the journal, counted from the first.
pub fn note(place: usize) -> String {
    format!("{NOTE}{place}")
}

/// The name of the control that keeps the entry at `index` of the seat's history whole.
pub fn keep(index: usize) -> String {
    format!("journal:keep:{index}")
}

/// The name an agent at the window's seat points at the entry at `index` by.
pub fn entry(index: usize) -> String {
    format!("entry:{index}")
}

/// The name of the label of the kept note at `place`, which goes to its moment.
pub fn label(place: usize) -> String {
    format!("journal:label:{place}")
}

/// The name of the line a deleted note leaves, with "Undo".
pub const UNDO: &str = "journal:undo";
/// The words of that line.
pub const DELETED: &str = "Note deleted";

/// What one of a note's controls does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    /// Go to the kept note's moment in the conversation.
    Go,
    Up,
    Down,
    Delete,
}

impl Does {
    pub const ALL: [Does; 4] = [Does::Go, Does::Up, Does::Down, Does::Delete];

    pub fn name(self) -> &'static str {
        match self {
            Does::Go => "go",
            Does::Up => "up",
            Does::Down => "down",
            Does::Delete => "delete",
        }
    }

    /// The name of this control of the note at `place`.
    pub fn of(self, place: usize) -> String {
        format!("journal:{}:{place}", self.name())
    }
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
    /// For a passage that not everyone beside the character notices, who else does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noticed_with: Option<Vec<String>>,
    /// For such a passage kept while the character hid, that not everyone there notices it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_noticed_by_all: bool,
    /// For what was heard from another place, where from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard_from: Option<String>,
    /// For a whisper not made out, whom it was for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whispers_to: Option<String>,
    /// The place the character was in as the beat opened: none for a beat from before places,
    /// whose notes keep the label they had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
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

    /// Whom the kept words were private with, or who noticed them, in words, when not everyone
    /// there did.
    pub fn privately(&self) -> Option<String> {
        let source = self.kept.as_ref()?;
        if let Some(mark) = noticed_by(source.noticed_with.as_deref(), source.not_noticed_by_all) {
            return Some(decapitalized(&mark));
        }
        let with = source.private.as_ref()?;
        let gm = "the GM";
        let others: Vec<String> = with
            .iter()
            .filter(|name| name.as_str() != gm)
            .cloned()
            .collect();
        let kind = Kind::named(&source.kind);
        let placed = source.place.is_some();
        Some(match kind {
            Some(Kind::Hidden) => decapitalized(TOLD_THE_GM),
            Some(Kind::Pass) if placed => decapitalized(TOLD_THE_GM),
            Some(Kind::Roll) if placed => decapitalized(crate::tray::ONLY_YOU_SEE),
            Some(kind) if placed && kind.between() => decapitalized(BETWEEN_YOU),
            Some(Kind::Whisper) if !others.is_empty() => {
                format!("whispered to {}", listed(&others))
            }
            _ if !others.is_empty() => format!("privately to {}", listed(&others)),
            _ => format!("privately to {gm}"),
        })
    }

    /// The mark and the words for what the character did not perceive as those beside them do:
    /// where it was heard from, or whom a whisper was for.
    pub fn signed(&self) -> Option<(Sign, String)> {
        let source = self.kept.as_ref()?;
        if let Some(from) = &source.heard_from {
            let how = if source.speaker == GM {
                "you hear, from"
            } else {
                "heard from"
            };
            return Some((Sign::Heard, format!("{how} {from}")));
        }
        let to = source.whispers_to.as_deref()?;
        Some((Sign::Whisper, format!("whispers to {}", first_name(to))))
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
    /// Whether the owner wrote or moved the caret, and its line is yet to be brought into
    /// sight.
    bringing: bool,
    /// Whether the line with the caret of the note being written was in sight when the notes
    /// were last laid out.
    caret_shows: bool,
    /// The note deleted last, whose line stands in its place with "Undo" until another is
    /// deleted or the window closes.
    deleted: Option<Deleted>,
    /// Whether the line of the note deleted last is to have focus once it is drawn: the
    /// note had it.
    focus_undo: bool,
}

/// A deleted note, with the place it had and the window's name for it.
struct Deleted {
    place: usize,
    id: u64,
    note: Note,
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
            bringing: false,
            caret_shows: false,
            deleted: None,
            focus_undo: false,
        }
    }

    pub fn add(app: &mut App, book: Book) {
        app.insert_resource(Self::new(book))
            .add_systems(Startup, spawn.after(crate::draw::frame))
            .add_systems(
                Update,
                (arrive, keys, point, page, controls, ribbon, fit, follow)
                    .chain()
                    .after(crate::draw::draw)
                    .after(crate::look::fit)
                    // Which leaves the focus to the page, and the page gives it to what it
                    // draws in place of what had it.
                    .after(crate::composer::compose),
            )
            .add_systems(PostUpdate, bring.after(bevy::ui::UiSystems::PostLayout))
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

    /// Whether the line with the caret is still being brought into sight.
    pub fn bringing(&self) -> bool {
        self.bringing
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
        let history = shown.view().map_or(&[][..], |view| &view.history[..]);
        let entry = history.get(index);
        let opening = history[..index.min(history.len())]
            .iter()
            .rfind(|entry| entry.kind == Kind::Opening);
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
                kind: line.kind.name().to_owned(),
                beat: entry.and_then(|entry| entry.beat),
                private,
                noticed_with: entry.and_then(|entry| entry.noticed_with.clone()),
                not_noticed_by_all: entry.is_some_and(|entry| entry.not_noticed_by_all),
                heard_from: entry.and_then(|entry| entry.heard_from.clone()),
                whispers_to: entry
                    .filter(|entry| entry.kind == Kind::Whispering)
                    .and_then(|entry| entry.to.clone()),
                place: opening.and_then(|opening| opening.place.clone()),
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

    /// Whether the note at `place` stands under a rule: every note but the first does, and
    /// the first too under the line of a note deleted there.
    fn ruled(&self, place: usize) -> bool {
        place > 0 || self.deleted.as_ref().is_some_and(|line| line.place == 0)
    }

    /// Where the note the window names `id` stands, counted from the first.
    fn place_of(&self, id: u64) -> Option<usize> {
        self.notes.iter().position(|(named, _)| *named == id)
    }

    /// The entry of the seat's history the note `id` was kept from, for a kept one.
    fn source(&self, id: u64) -> Option<usize> {
        let place = self.place_of(id)?;
        self.notes[place].1.kept.as_ref().map(|source| source.entry)
    }

    /// Go to the moment of the kept note `id` in the conversation, as `reading` visits its
    /// entry. A folded journal open over the conversation closes, so that it covers none
    /// of the entry. Whether there was a moment to go to.
    fn goes_to(&mut self, id: u64, reading: &mut Reading) -> bool {
        let Some(entry) = self.source(id) else {
            return false;
        };
        reading.visit(entry);
        self.open = false;
        true
    }

    /// Move the note `id` one place up, or down: whether it moved.
    pub fn shift(&mut self, id: u64, up: bool) -> bool {
        let Some(at) = self.place_of(id) else {
            return false;
        };
        let to = if up {
            at.checked_sub(1)
        } else {
            Some(at + 1).filter(|to| *to < self.notes.len())
        };
        let Some(to) = to else {
            return false;
        };
        self.notes.swap(at, to);
        self.again += 1;
        true
    }

    /// Delete the note `id`: a line stands in its place, with "Undo", in place of the line
    /// of any note deleted before it, which is gone for good.
    pub fn delete(&mut self, id: u64) -> bool {
        let Some(place) = self.place_of(id) else {
            return false;
        };
        let (id, note) = self.notes.remove(place);
        self.deleted = Some(Deleted { place, id, note });
        self.again += 1;
        true
    }

    /// Put the note deleted last back, with its text and label, in the place its line
    /// stands, and give it focus.
    pub fn undo(&mut self) -> bool {
        let Some(Deleted { place, id, note }) = self.deleted.take() else {
            return false;
        };
        self.notes.insert(place.min(self.notes.len()), (id, note));
        self.focus_next = Some(id);
        self.focus_undo = false;
        self.again += 1;
        true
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
                json!({"label": note.label(), "privately": note.privately(),
                       "signed": note.signed().map(|(_, words)| words), "text": note.text,
                       "kept": note.kept, "own": note.kept.is_none()})
            })
            .collect();
        let deleted = self
            .deleted
            .as_ref()
            .map(|line| json!({"place": line.place, "words": DELETED, "label": line.note.label()}));
        json!({
            "plays": self.whose.as_ref().map(|(pc, _)| pc),
            "notes": notes,
            "count": self.notes.len(),
            "deleted": deleted,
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

/// A note on the page, by the window's own name for it.
#[derive(Component, Clone, Copy)]
pub struct NoteBody(u64);

/// A kept note's label, which goes to its moment.
#[derive(Component, Clone, Copy)]
pub struct NoteLabel(u64);

/// A note's controls, which show while the pointer rests on the note or its field has
/// focus.
#[derive(Component, Clone, Copy)]
pub struct NoteControls(u64);

/// One of a note's controls.
#[derive(Component, Clone, Copy)]
pub struct NoteControl {
    id: u64,
    pub does: Does,
}

/// The line a deleted note leaves, with "Undo".
#[derive(Component)]
pub struct DeletedLine;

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
/// folded journal over the conversation and closes it; Escape closes it. With a note's
/// field in focus, Ctrl+Up and Ctrl+Down move the note one place, Ctrl+D deletes it and
/// gives its line's "Undo" the focus, for Enter or Space to undo, and Ctrl+M goes to a kept
/// note's moment. Ctrl+M again, or anywhere but in another kept note, returns the reader to
/// where they were.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and moves.
fn keys(
    mut chords: crate::chords::Chords,
    pressed: Res<ButtonInput<KeyCode>>,
    look: Res<Look>,
    windows: Query<&Window, With<PrimaryWindow>>,
    shown: Res<Shown>,
    focus: Res<InputFocus>,
    fields: Query<&NoteField>,
    mut journal: ResMut<Journal>,
    mut reading: ResMut<Reading>,
) {
    let folded = sides(&look, &windows).is_some_and(|sides| sides.folded);
    let focused = || {
        focus
            .get()
            .and_then(|entity| fields.get(entity).ok())
            .map(|field| field.0)
    };
    for code in chords.pressed() {
        match code {
            KeyCode::KeyN => {
                journal.write(shown.beat());
                if folded {
                    journal.open = true;
                }
            }
            KeyCode::KeyB if folded => journal.open = !journal.open,
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                if let Some(id) = focused() {
                    journal.shift(id, code == KeyCode::ArrowUp);
                }
            }
            KeyCode::KeyD => {
                if let Some(id) = focused()
                    && journal.delete(id)
                {
                    journal.focus_undo = true;
                }
            }
            KeyCode::KeyM => match focused() {
                Some(id)
                    if journal.source(id).is_some() && reading.visiting() != journal.source(id) =>
                {
                    journal.goes_to(id, &mut reading);
                }
                _ => reading.back(),
            },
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
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and changes.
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

/// What stands in the journal's page: a note's field, "Undo" or the line that starts a note.
#[derive(bevy::ecs::system::SystemParam)]
pub struct InPage<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    pages: Query<'w, 's, (), With<Page>>,
}

impl InPage<'_, '_> {
    /// Whether `focus` is in the journal's page, on something it still draws.
    pub fn holds(&self, focus: &InputFocus) -> bool {
        focus.get().is_some_and(|entity| {
            self.parents
                .iter_ancestors(entity)
                .any(|above| self.pages.contains(above))
        })
    }
}

/// Pressing a control that changes how the window looks leaves focus in the journal and in the
/// composer's fields, if it is there: the owner writes on in their note, or in the same part of
/// their say. What they wrote for the GM alone must not go on in the words that others hear.
pub fn keeps_focus_in_writing(
    mut acquire: On<AcquireFocus>,
    focus: Res<InputFocus>,
    in_page: InPage,
    typed: Query<(), With<crate::composer::Typed>>,
) {
    if in_page.holds(&focus) || focus.get().is_some_and(|entity| typed.contains(entity)) {
        acquire.propagate(false);
    }
}

/// Pressing the keep control or the ribbon leaves focus where it was: the owner's draft or
/// note keeps it.
fn keeps_focus(mut acquire: On<AcquireFocus>) {
    acquire.propagate(false);
}

/// A press of a kept note's label goes to its moment.
fn label_pressed(
    mut event: On<PointerClick>,
    labels: Query<&NoteLabel>,
    mut journal: ResMut<Journal>,
    mut reading: ResMut<Reading>,
) {
    event.propagate(false);
    if event.button != PointerButton::Primary {
        return;
    }
    if let Ok(label) = labels.get(event.entity) {
        journal.goes_to(label.0, &mut reading);
    }
}

/// A press of one of a note's controls: going to its moment, moving it, or deleting it.
/// Deleting the note being written gives its line's "Undo" the focus.
fn control_pressed(
    mut event: On<PointerClick>,
    controls: Query<&NoteControl>,
    focus: Res<InputFocus>,
    fields: Query<&NoteField>,
    mut journal: ResMut<Journal>,
    mut reading: ResMut<Reading>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    event.propagate(false);
    if event.button != PointerButton::Primary {
        return;
    }
    let Ok(&NoteControl { id, does }) = controls.get(event.entity) else {
        return;
    };
    match does {
        Does::Go => {
            journal.goes_to(id, &mut reading);
        }
        Does::Up | Does::Down => {
            journal.shift(id, does == Does::Up);
        }
        Does::Delete => {
            let writing = focus
                .get()
                .and_then(|entity| fields.get(entity).ok())
                .is_some_and(|field| field.0 == id);
            if journal.delete(id) && writing {
                journal.focus_undo = true;
            }
        }
    }
    redraw.write(RequestRedraw);
}

/// "Undo" on the line of a deleted note, pressed or activated from the keyboard, puts the
/// note back.
fn undo_pressed(_: On<Activate>, mut journal: ResMut<Journal>) {
    journal.undo();
}

/// Show the controls of the note the pointer rests on and of the note whose field has
/// focus, and set each apart from the page as the studies draw the note in hand: the one
/// under the pointer on a strip, and the one being written on a field's ground, outlined.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
fn controls(
    hover: Option<Res<HoverMap>>,
    parents: Query<&ChildOf>,
    bodies: Query<&NoteBody>,
    focus: Res<InputFocus>,
    fields: Query<&NoteField>,
    look: Res<Look>,
    mut shown: Query<(&NoteControls, &mut Visibility, &mut BackgroundColor)>,
    mut grounds: Query<(&NoteBody, &mut BackgroundColor, &mut Outline), Without<NoteControls>>,
) {
    let written = focus
        .get()
        .and_then(|entity| fields.get(entity).ok())
        .map(|field| field.0);
    let mut lit: Vec<u64> = written.into_iter().collect();
    let hits = hover
        .as_ref()
        .and_then(|hover| hover.get(&PointerId::Mouse))
        .into_iter()
        .flat_map(|hits| hits.keys());
    for hit in hits {
        let mut at = Some(*hit);
        while let Some(entity) = at {
            if let Ok(body) = bodies.get(entity) {
                lit.push(body.0);
                break;
            }
            at = parents.get(entity).ok().map(ChildOf::parent);
        }
    }
    let palette = look.theme.palette();
    let ground_of = |id: u64| {
        if written == Some(id) {
            palette.field
        } else if lit.contains(&id) {
            palette.strip
        } else {
            Color::NONE
        }
    };
    for (controls, mut visibility, mut ground) in &mut shown {
        let wanted = if lit.contains(&controls.0) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != wanted {
            *visibility = wanted;
        }
        let wanted = ground_of(controls.0);
        if ground.0 != wanted {
            ground.0 = wanted;
        }
    }
    for (body, mut ground, mut outline) in &mut grounds {
        let wanted = ground_of(body.0);
        if ground.0 != wanted {
            ground.0 = wanted;
        }
        let edge = if written == Some(body.0) {
            palette.open
        } else {
            Color::NONE
        };
        if outline.color != edge {
            outline.color = edge;
        }
    }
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
    // At their end they follow it from there (`follow`), unless a note is being written.
    journal.follows = to > end - inverse;
    position.y = to;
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
/// taken away, or the journal's trouble change, keeping focus on the note or control that had
/// it; and add the notes kept or begun since at its end. A journal that folds with the focus
/// in it, or while a selection made from a note holds the keyboard, stands open over the
/// conversation, so the owner writes on.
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
    lists: Query<(Entity, &ComputedNode), With<NotesList>>,
    mut fields: Query<(Entity, &NoteField, &mut EditableText)>,
    named: Query<&Named>,
    in_page: InPage,
    selection: Res<Selection>,
    notes: Query<(), With<NoteField>>,
    mut focus: ResMut<InputFocus>,
    mut drawn: Local<Option<Shape>>,
) {
    let sides = sides(&look, &windows);
    let folded = sides.is_none_or(|sides| sides.folded);
    let stood = drawn
        .as_ref()
        .and_then(|before| before.sides)
        .is_some_and(|sides| !sides.folded);
    if folded && stood && (in_page.holds(&focus) || selection.began_in_journal(&notes)) {
        journal.open = true;
    }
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
    // A journal that closes in the frame something in it was to have focus gives it none, then
    // or when it opens again.
    if !shows {
        journal.focus_next = None;
        journal.focus_undo = false;
    }
    let draw = Drawing::new(&faces, &marks, *look);
    if drawn.as_ref() == Some(&now) {
        // Only notes were added: they take their place at the end.
        let added = std::mem::take(&mut journal.added);
        let Some((list, _)) = lists.iter().next().filter(|_| shows) else {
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
                let ruled = journal.ruled(place);
                spawned.push((*id, draw.note(list, place, *id, note, ruled, &shown)));
            }
        });
        give_focus(&mut journal, &mut focus, &spawned, None);
        return;
    }
    // The notes stay scrolled as far as they were, at the scale they are drawn at now.
    let scrolled = drawn.as_ref().map_or(0.0, |before| {
        lists.iter().next().map_or(0.0, |(_, node)| {
            node.scroll_position.y * node.inverse_scale_factor() * look.scale()
                / before.look.scale()
        })
    });
    *drawn = Some(now);
    journal.added.clear();
    // The note with focus keeps it.
    let focused = focus
        .get()
        .and_then(|entity| fields.get(entity).ok())
        .map(|(_, field, _)| field.0);
    // So does "Undo" or the line that starts a note, by its name.
    let held = focus
        .get()
        .filter(|_| focused.is_none() && in_page.holds(&focus))
        .and_then(|entity| Some((entity, named.get(entity).ok()?.0.clone())));
    // Each note drawn again keeps its caret where it was, and the keys of this frame that wait
    // in its field: the one a selection in the conversation was made from has focus again later.
    let written: Vec<(u64, EditableText)> = fields
        .iter_mut()
        .map(|(_, field, mut text)| (field.0, std::mem::take(&mut *text)))
        .collect();
    commands.entity(*page).despawn_related::<Children>();
    // Its line stays in sight where it was: a note that moves takes it elsewhere.
    if focused.is_some() && journal.caret_shows {
        journal.bringing = true;
    }
    let Some(sides) = sides.filter(|_| shows) else {
        commands.entity(*page).insert(Node {
            display: Display::None,
            ..default()
        });
        if focused.is_some() || held.is_some() {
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
    let mut undo = None;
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
                    // As round as the page's own corners, which it would stand out of.
                    border_radius: BorderRadius::left(draw.px(board(14.0))),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        }
        (spawned, undo) = draw.journal(page, journal_now, &shown, spined, scrolled);
    });
    for (id, was) in written {
        if let Some((_, entity)) = spawned.iter().find(|(drawn, _)| *drawn == id) {
            write_on(*entity, was, &mut commands);
        }
    }
    give_focus(&mut journal, &mut focus, &spawned, focused);
    // The note deleted from the keyboard leaves the focus to its line's "Undo".
    if std::mem::take(&mut journal.focus_undo)
        && let Some(undo) = undo
    {
        focus.set(undo, FocusCause::Navigated);
    }
    if let Some((entity, name)) = held
        && focus.get() == Some(entity)
    {
        commands.queue(move |world: &mut World| {
            let drawn = world
                .query::<(Entity, &Named)>()
                .iter(world)
                .find(|(_, named)| named.0 == name)
                .map(|(entity, _)| entity);
            let mut focus = world.resource_mut::<InputFocus>();
            match drawn {
                Some(entity) => focus.set(entity, FocusCause::Navigated),
                None => focus.clear(),
            }
        });
    }
}

/// Go on in the note's new field `entity` from its field before, `was`: its caret and the keys
/// that waited in it.
fn write_on(entity: Entity, mut was: EditableText, commands: &mut Commands) {
    // Its lines were laid out for the field before: `fit` waits until they are again.
    was.editor.set_width(None);
    commands
        .entity(entity)
        .queue(move |mut field: EntityWorldMut| {
            if let Some(mut text) = field.get_mut::<EditableText>() {
                text.editor = was.editor;
                text.pending_edits = was.pending_edits;
                text.pending_paste = was.pending_paste;
            }
        });
}

/// Give focus to the note that is to have it, among those just drawn, or back to the one
/// that had it, `focused`.
fn give_focus(
    journal: &mut Journal,
    focus: &mut InputFocus,
    spawned: &[(u64, Entity)],
    focused: Option<u64>,
) {
    if let Some(id) = journal.focus_next
        && let Some((_, entity)) = spawned.iter().find(|(drawn, _)| *drawn == id)
    {
        focus.set(*entity, FocusCause::Navigated);
        journal.focus_next = None;
        return;
    }
    let Some(id) = focused else {
        return;
    };
    match spawned.iter().find(|(drawn, _)| *drawn == id) {
        Some((_, entity)) => focus.set(*entity, FocusCause::Navigated),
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

/// How many lines a note's text takes, once it is laid out as it stands.
fn lines(text: &EditableText) -> Option<f32> {
    let layout = text.editor.try_layout()?;
    Some(layout.len().max(1) as f32)
}

/// Fit each note's field to the lines its text takes, so every note shows whole. The window
/// draws on until each does.
fn fit(
    mut fields: Query<&mut EditableText, With<NoteField>>,
    mut journal: ResMut<Journal>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let mut fitting = false;
    for mut text in &mut fields {
        // A text laid out again since it changed: until then its lines are not known.
        let lines = lines(&text);
        fitting |= lines.is_none() || text.visible_lines != lines;
        if lines.is_some() && text.visible_lines != lines {
            text.visible_lines = lines;
        }
    }
    if fitting {
        redraw.write(RequestRedraw);
    }
    if journal.fitting != fitting {
        journal.fitting = fitting;
    }
}

/// While the journal follows its end, and the owner is not writing in it, its notes show
/// their end. While the owner writes, or selects words in the conversation from a note, they
/// stay where they are, but for a note just begun at the end, which they show, and for the
/// line with the caret (`bring`).
fn follow(
    mut journal: ResMut<Journal>,
    focus: Res<InputFocus>,
    selection: Res<Selection>,
    fields: Query<(), With<NoteField>>,
    mut lists: Query<(&ComputedNode, &mut ScrollPosition), With<NotesList>>,
) {
    let writing = focus.get().is_some_and(|entity| fields.contains(entity))
        || selection.began_in_journal(&fields);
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

/// Where the line with the caret stands in the field of a note, drawn or scrolled out of
/// sight: its top and its bottom, in the window's physical pixels.
pub fn caret_line(
    text: &EditableText,
    laid: &TextLayoutInfo,
    node: &ComputedNode,
    transform: &UiGlobalTransform,
) -> Option<(f32, f32)> {
    let (_, caret) = laid.cursor?;
    let top = transform.translation.y + node.content_box().min.y - text.viewport.offset.y;
    Some((top + caret.min.y, top + caret.max.y))
}

/// The note being written, with its text and the two ends of its selection, the caret last:
/// while they stay the same, the owner has neither written nor moved the caret.
#[derive(PartialEq)]
struct Writing {
    note: u64,
    text: String,
    selected: [parley::Cursor; 2],
}

/// Once the notes are laid out: when the owner has written in a note, moved its caret or gone
/// to it, scroll the notes as far as brings the line with the caret wholly into sight, and no
/// further. Until the owner does so again they are the wheel's, wherever the caret is. A
/// selection in the conversation holds the keyboard for a while, and the note that then has it
/// back, with its caret where it was, is where the owner was, not one they went to.
///
/// A field grows to its new lines a frame after they are written, and the notes scroll a frame
/// after they are told to, so this draws on until the line is there. It waits while the
/// pointer is pressed, so the words do not move from under it.
#[allow(clippy::type_complexity)] // A Bevy query: its type is what it reads.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and moves.
fn bring(
    mut journal: ResMut<Journal>,
    focus: Res<InputFocus>,
    selection: Res<Selection>,
    notes: Query<(), With<NoteField>>,
    fields: Query<
        (
            &NoteField,
            &EditableText,
            &TextLayoutInfo,
            &ComputedNode,
            &UiGlobalTransform,
        ),
        With<NoteField>,
    >,
    mut lists: Query<(&ComputedNode, &UiGlobalTransform, &mut ScrollPosition), With<NotesList>>,
    pointers: Query<&PointerPressState>,
    mut seen: Local<Option<Writing>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if selection.began_in_journal(&notes) {
        journal.bringing = false;
        return;
    }
    let written = focus.get().and_then(|entity| fields.get(entity).ok());
    let now = written.map(|(field, text, ..)| {
        let selection = text.editor.raw_selection();
        Writing {
            note: field.0,
            text: text.value().to_string(),
            selected: [selection.anchor(), selection.focus()],
        }
    });
    if *seen != now {
        *seen = now;
        journal.bringing = written.is_some();
    }
    let Some((_, text, laid, node, transform)) = written else {
        return;
    };
    let waits = pointers.iter().any(PointerPressState::is_primary_pressed);
    let fitted =
        |text: &EditableText| lines(text).is_some_and(|now| text.visible_lines == Some(now));
    if !fields.iter().all(|(_, text, ..)| fitted(text)) {
        if journal.bringing && !waits {
            redraw.write(RequestRedraw);
        }
        return;
    }
    let (Some((top, bottom)), Some((list, at, mut position))) = (
        caret_line(text, laid, node, transform),
        lists.iter_mut().next(),
    ) else {
        journal.bringing = false;
        return;
    };
    let from = at.translation.y - list.size().y / 2.0;
    let to = from + list.size().y;
    let scroll = list.scroll_position.y;
    let end = (list.content_size.y - list.size().y).max(0.0);
    // Half a pixel is rounding. The layout scrolls by whole pixels, so the line is brought in
    // by the whole pixels that hold it.
    let wanted = if top < from - 0.5 {
        (scroll + top - from).floor()
    } else if bottom > to + 0.5 {
        // Of a line taller than the list, its top.
        (scroll + bottom - to)
            .ceil()
            .min((scroll + top - from).floor())
    } else {
        scroll
    }
    .clamp(0.0, end);
    journal.caret_shows = (wanted - scroll).abs() < 1.0;
    if journal.caret_shows && !waits {
        journal.bringing = false;
    }
    if !journal.bringing || waits {
        return;
    }
    // Taken up from their end, they no longer follow it, as when the wheel takes them up.
    if wanted < scroll {
        journal.follows = false;
    }
    // The layout rounds down to a whole pixel.
    position.y = (wanted + 0.5) * list.inverse_scale_factor();
    redraw.write(RequestRedraw);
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
    /// The page's heading, its notes, `scrolled` that far down, the line of a deleted note in
    /// its place and the line at its foot: the notes' fields, by the window's names for them,
    /// and the deleted note's "Undo".
    fn journal(
        &self,
        page: &mut ChildSpawnerCommands,
        journal: &Journal,
        shown: &Shown,
        spined: bool,
        scrolled: f32,
    ) -> (Vec<(u64, Entity)>, Option<Entity>) {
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
        let mut undo = None;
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
                    ScrollPosition(Vec2::new(0.0, scrolled)),
                ))
                .observe(wheel)
                .with_children(|list| {
                    let deleted = journal.deleted.as_ref().map(|line| line.place);
                    for (place, (id, note)) in journal.notes.iter().enumerate() {
                        if deleted == Some(place) {
                            undo = Some(self.deleted_line(list, place > 0, place));
                        }
                        let ruled = journal.ruled(place);
                        spawned.push((*id, self.note(list, place, *id, note, ruled, shown)));
                    }
                    if let Some(place) = deleted.filter(|place| *place >= journal.notes.len()) {
                        undo = Some(self.deleted_line(list, place > 0, place));
                    }
                });
            self.writing_line(column, spined);
        });
        (spawned, undo)
    }

    /// The line a deleted note leaves in its place, `ruled` over unless it is the first,
    /// with "Undo": the control it returns.
    fn deleted_line(&self, list: &mut ChildSpawnerCommands, ruled: bool, place: usize) -> Entity {
        let palette = self.palette;
        let mut undo = Entity::PLACEHOLDER;
        list.spawn((
            DeletedLine,
            Node {
                align_items: AlignItems::Center,
                column_gap: self.px(board(10.0)),
                padding: UiRect::new(
                    self.px(board(12.0)),
                    self.px(board(12.0)),
                    self.px(board(12.0)),
                    self.px(board(12.0)),
                ),
                border: UiRect::top(px(if ruled { 1 } else { 0 })),
                flex_shrink: 0.0,
                ..default()
            },
            BorderColor::all(palette.line),
        ))
        .with_children(|line| {
            self.image(line, self.marks.remove.clone(), board(22.0));
            self.text_with(
                line,
                LABEL.weighing(400).italic(),
                palette.soft,
                DELETED,
                Justify::Left,
                1.3,
            );
            line.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            undo = line
                .spawn((
                    Named(UNDO.to_owned()),
                    Pressable,
                    TabIndex(place as i32),
                    Node {
                        align_items: AlignItems::Center,
                        padding: UiRect::axes(self.px(board(14.0)), self.px(board(5.0))),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(self.px(board(8.0))),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BackgroundColor(palette.card),
                    BorderColor::all(palette.open),
                ))
                .observe(undo_pressed)
                .with_children(|control| {
                    self.text_with(control, KEEP, palette.ink, "Undo", Justify::Left, 1.3)
                        .insert(Pickable::IGNORE);
                })
                .id();
        });
        undo
    }

    /// A note's controls, at the end of its label: going to its moment, for a kept note,
    /// moving it up and down, and deleting it. They show while the pointer rests on the note
    /// or its field has focus, and take their room whether they show or not, so the label
    /// never moves.
    fn note_controls(&self, label: &mut ChildSpawnerCommands, place: usize, id: u64, kept: bool) {
        label
            .spawn((
                NoteControls(id),
                Node {
                    // At the right of the label's first line and over it, so that a note
                    // keeps its height whether its controls show or not, and a label they do
                    // not fit beside leaves no empty line for them.
                    position_type: PositionType::Absolute,
                    right: px(0),
                    top: self.px(board(-4.0)),
                    align_items: AlignItems::Center,
                    column_gap: self.px(board(4.0)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                Visibility::Hidden,
            ))
            .with_children(|controls| {
                for does in Does::ALL {
                    if does == Does::Go && !kept {
                        continue;
                    }
                    let mark = match does {
                        Does::Go => &self.marks.goto,
                        Does::Up => &self.marks.up,
                        Does::Down => &self.marks.down,
                        Does::Delete => &self.marks.remove,
                    };
                    controls
                        .spawn((
                            NoteControl { id, does },
                            Named(does.of(place)),
                            Node {
                                padding: UiRect::all(self.px(board(5.0))),
                                border_radius: BorderRadius::all(self.px(board(6.0))),
                                ..default()
                            },
                        ))
                        .observe(control_pressed)
                        .observe(keeps_focus)
                        .with_children(|control| {
                            control.spawn((
                                ImageNode::new(mark.clone()),
                                Node {
                                    width: self.px(board(24.0)),
                                    height: self.px(board(24.0)),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ));
                        });
                }
            });
    }

    /// One note, with a rule over it when `ruled`: the field of its text. The rule stands
    /// clear of the note, whose own ground has round corners.
    fn note(
        &self,
        list: &mut ChildSpawnerCommands,
        place: usize,
        id: u64,
        note: &Note,
        ruled: bool,
        shown: &Shown,
    ) -> Entity {
        let mut field = Entity::PLACEHOLDER;
        list.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                padding: UiRect::vertical(self.px(board(2.0))),
                border: UiRect::top(px(if ruled { 1 } else { 0 })),
                flex_shrink: 0.0,
                ..default()
            },
            BorderColor::all(self.palette.line),
        ))
        .with_children(|ruled| field = self.note_body(ruled, place, id, note, shown));
        field
    }

    /// A note's label with its controls, and its text: the field it returns. A kept note's
    /// label goes to its moment.
    fn note_body(
        &self,
        ruled: &mut ChildSpawnerCommands,
        place: usize,
        id: u64,
        note: &Note,
        shown: &Shown,
    ) -> Entity {
        let palette = self.palette;
        let mut field = Entity::PLACEHOLDER;
        ruled
            .spawn((
                NoteBody(id),
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: self.px(board(4.0)),
                    padding: UiRect::new(
                        self.px(board(12.0)),
                        self.px(board(12.0)),
                        self.px(board(10.0)),
                        self.px(board(12.0)),
                    ),
                    border_radius: BorderRadius::all(self.px(board(10.0))),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                // Drawn inside the note's edge, where the list does not clip it.
                Outline::new(px(1.5), px(-1.5), Color::NONE),
            ))
            .with_children(|body| {
                let mut label = body.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(board(10.0)),
                    flex_wrap: FlexWrap::Wrap,
                    row_gap: self.px(board(4.0)),
                    ..default()
                });
                if note.kept.is_some() {
                    label
                        .insert((NoteLabel(id), Named(self::label(place))))
                        .observe(label_pressed)
                        .observe(keeps_focus);
                }
                label.with_children(|label| {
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
                    let private = note.privately();
                    let private = private.map(|words| (self.marks.private.clone(), words));
                    let signed = note.signed().map(|(sign, words)| (self.sign(sign), words));
                    for (mark, words) in private.into_iter().chain(signed) {
                        label
                            .spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: self.px(board(6.0)),
                                ..default()
                            })
                            .with_children(|marked| {
                                self.image(marked, mark, board(20.0));
                                self.text_with(
                                    marked,
                                    LABEL.weighing(400),
                                    palette.soft,
                                    &words,
                                    Justify::Left,
                                    1.3,
                                );
                            });
                    }
                    self.note_controls(label, place, id, note.kept.is_some());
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
    } else {
        shown.whose_words(&source.speaker, &source.kind)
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
                noticed_with: None,
                not_noticed_by_all: false,
                heard_from: None,
                whispers_to: None,
                place: None,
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
            "beat": {"number": 4, "party": [{"name": "Ilse Varrow", "said": false}]},
        });
        let mut shown = Shown::default();
        shown.hear(Heard::Seat(Box::new(serde_json::from_value(view).unwrap())));
        let mut journal = Journal::new(Book::at(&folder.join("free-play.journal")));
        journal.opened("Ilse Varrow", "The Night at Sallow Mill");
        app.insert_resource(look)
            .insert_resource(shown)
            .insert_resource(journal)
            .insert_resource(Reading::default())
            .init_resource::<InputFocus>()
            .add_systems(Update, keys);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app
    }

    /// The same, with the journal's page drawn and its fields collected.
    fn paged(folder: &Path, larger: usize) -> App {
        let mut app = keyboard(folder, larger);
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Image>()
            .init_asset::<Font>()
            .init_resource::<Selection>()
            .add_systems(Update, page.after(keys))
            .add_systems(Last, collect);
        Faces::add(&mut app);
        Marks::add(&mut app);
        app.world_mut().spawn((Page, Node::default()));
        app.update();
        app
    }

    /// Ctrl and `code`, going down and coming up, in one frame; or the key alone.
    fn press(app: &mut App, code: KeyCode, ctrl: bool) {
        presses(app, &[(code, ctrl)]);
    }

    /// Each of `chords`, as `press` presses one, all in one frame.
    fn presses(app: &mut App, chords: &[(KeyCode, bool)]) {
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
        for (code, ctrl) in chords.iter().copied() {
            let mut keys = vec![key(code, other(), Pressed), key(code, other(), Released)];
            if ctrl {
                keys.insert(0, key(KeyCode::ControlLeft, Key::Control, Pressed));
                keys.push(key(KeyCode::ControlLeft, Key::Control, Released));
            }
            for key in keys {
                app.world_mut().write_message(key);
            }
        }
        app.update();
    }

    #[test]
    fn a_journal_closed_as_it_was_to_give_focus_gives_none_when_it_opens_again() {
        use KeyCode::{Escape, KeyB, KeyD, KeyN};
        let folder = tempfile::tempdir().unwrap();
        let focused = |app: &App| app.world().resource::<InputFocus>().get();
        // At 1280 wide the panels fold from the step 1.125 on. A note begun as the journal
        // closes has no focus to wait for, and nothing written in it: it goes.
        let mut app = paged(folder.path(), 2);
        presses(&mut app, &[(KeyN, true), (KeyB, true)]);
        assert!(!app.world().resource::<Journal>().open());
        press(&mut app, KeyB, true);
        assert!(app.world().resource::<Journal>().open());
        assert_eq!(focused(&app), None, "Opened to be read");
        assert_eq!(app.world().resource::<Journal>().notes().count(), 0);

        // So with the line of a note deleted as it closes.
        let journal = holding(folder.path(), vec![own("Watch the wheel.", 3)]);
        app.insert_resource(journal);
        press(&mut app, KeyB, true);
        let field = app
            .world_mut()
            .query_filtered::<Entity, With<NoteField>>()
            .single(app.world())
            .unwrap();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(field, FocusCause::Navigated);
        presses(&mut app, &[(KeyD, true), (Escape, false)]);
        assert!(app.world().resource::<Journal>().deleted.is_some());
        press(&mut app, KeyB, true);
        assert!(app.world().resource::<Journal>().open());
        assert_eq!(focused(&app), None, "Opened to be read");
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

    /// A journal opened on `notes`, each named by its place counted from one.
    fn holding(folder: &Path, notes: Vec<Note>) -> Journal {
        let mut journal = Journal::new(Book::at(&folder.join("free-play.journal")));
        journal.opened("Ilse Varrow", "Mill");
        for note in notes {
            journal.push(note);
        }
        journal
    }

    fn ids(journal: &Journal) -> Vec<u64> {
        journal.notes.iter().map(|(id, _)| *id).collect()
    }

    #[test]
    fn a_note_moves_one_place_and_a_deleted_one_comes_back_where_its_line_stands_each_kept() {
        let folder = tempfile::tempdir().unwrap();
        let book = Book::at(&folder.path().join("free-play.journal"));
        let (first, second, third) = (
            kept(5, "Garrow Teague", 2, Some(&["you", "the GM"])),
            own("Watch the wheel.", 3),
            kept(9, "The GM", 3, None),
        );
        let mut journal = holding(
            folder.path(),
            vec![first.clone(), second.clone(), third.clone()],
        );
        assert!(journal.shift(3, true));
        assert_eq!(ids(&journal), [1, 3, 2]);
        assert!(journal.shift(3, true));
        assert!(!journal.shift(3, true), "The first note moves no higher");
        assert!(!journal.shift(2, false), "The last no lower");
        assert_eq!(ids(&journal), [3, 1, 2]);
        journal.save();
        assert_eq!(
            book.notes("Ilse Varrow", "Mill"),
            Ok(vec![third.clone(), first.clone(), second.clone()]),
            "The order is kept"
        );

        // A deleted note leaves its line in its place, and is not kept.
        assert!(journal.delete(1));
        assert_eq!(ids(&journal), [3, 2]);
        assert_eq!(journal.deleted.as_ref().map(|line| line.place), Some(1));
        journal.save();
        assert_eq!(
            book.notes("Ilse Varrow", "Mill"),
            Ok(vec![third.clone(), second.clone()])
        );
        // Undo puts back its text, its label and its place, and gives it focus.
        assert!(journal.undo());
        assert_eq!(ids(&journal), [3, 1, 2]);
        assert_eq!(journal.notes[1].1, first);
        assert_eq!(journal.notes[1].1.label(), "Garrow Teague \u{b7} beat 2");
        assert_eq!(journal.focus_next, Some(1));
        assert!(journal.deleted.is_none(), "The line is gone");
        assert!(!journal.undo(), "There is nothing more to undo");
        journal.save();
        assert_eq!(
            book.notes("Ilse Varrow", "Mill"),
            Ok(vec![third.clone(), first.clone(), second.clone()])
        );

        // Another deletion takes the place of the line: the note deleted first is gone.
        journal.delete(3);
        journal.delete(2);
        assert_eq!(ids(&journal), [1]);
        assert!(journal.undo());
        assert_eq!(
            ids(&journal),
            [1, 2],
            "Only the note deleted last comes back"
        );
        journal.save();
        assert_eq!(book.notes("Ilse Varrow", "Mill"), Ok(vec![first, second]));
    }

    #[test]
    fn going_to_a_moment_closes_the_folded_journal_open_over_the_conversation() {
        let folder = tempfile::tempdir().unwrap();
        // At 1280 wide the panels fold from the step 1.125 on.
        let mut app = keyboard(folder.path(), 2);
        let journal = holding(folder.path(), vec![kept(5, "Garrow Teague", 2, None)]);
        let mut reading = Reading::default();
        reading.opened(("Ilse Varrow".to_owned(), "Mill".to_owned()), 12, None);
        app.insert_resource(journal).insert_resource(reading);
        press(&mut app, KeyCode::KeyB, true);
        assert!(app.world().resource::<Journal>().open(), "Ctrl+B opens it");
        let field = app.world_mut().spawn(NoteField(1)).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(field, FocusCause::Navigated);
        press(&mut app, KeyCode::KeyM, true);
        assert_eq!(app.world().resource::<Reading>().visiting(), Some(5));
        assert!(
            !app.world().resource::<Journal>().open(),
            "The journal open over the conversation would cover the entry"
        );
        // The label and the arrow go there the same way.
        let mut journal = app.world_mut().resource_mut::<Journal>();
        journal.open = true;
        let mut reading = Reading::default();
        reading.opened(("Ilse Varrow".to_owned(), "Mill".to_owned()), 12, None);
        assert!(journal.goes_to(1, &mut reading));
        assert!(!journal.open());
        assert_eq!(reading.visiting(), Some(5));
    }

    #[test]
    fn from_the_keyboard_a_note_moves_goes_to_its_moment_and_back_and_is_deleted() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = keyboard(folder.path(), 0);
        let journal = holding(
            folder.path(),
            vec![
                kept(5, "Garrow Teague", 2, None),
                own("Watch the wheel.", 3),
                kept(9, "The GM", 3, None),
            ],
        );
        let mut reading = Reading::default();
        reading.opened(("Ilse Varrow".to_owned(), "Mill".to_owned()), 12, None);
        app.insert_resource(journal).insert_resource(reading);
        let focus = |app: &mut App, id: u64| {
            let field = app.world_mut().spawn(NoteField(id)).id();
            app.world_mut()
                .resource_mut::<InputFocus>()
                .set(field, FocusCause::Navigated);
        };
        let order = |app: &App| ids(app.world().resource::<Journal>());
        let visiting = |app: &App| app.world().resource::<Reading>().visiting();

        // Ctrl+Up and Ctrl+Down move the note with focus.
        focus(&mut app, 3);
        press(&mut app, KeyCode::ArrowUp, true);
        assert_eq!(order(&app), [1, 3, 2]);
        press(&mut app, KeyCode::ArrowUp, true);
        press(&mut app, KeyCode::ArrowUp, true);
        assert_eq!(order(&app), [3, 1, 2]);
        press(&mut app, KeyCode::ArrowDown, true);
        assert_eq!(order(&app), [1, 3, 2]);
        press(&mut app, KeyCode::ArrowDown, false);
        assert_eq!(
            order(&app),
            [1, 3, 2],
            "An arrow alone moves the caret only"
        );

        // Ctrl+M goes to the moment of the note with focus, and again returns.
        press(&mut app, KeyCode::KeyM, true);
        assert_eq!(visiting(&app), Some(9));
        assert!(!app.world().resource::<Reading>().follows());
        focus(&mut app, 1);
        press(&mut app, KeyCode::KeyM, true);
        assert_eq!(visiting(&app), Some(5), "Another note's moment, from there");
        press(&mut app, KeyCode::KeyM, true);
        assert_eq!(visiting(&app), None);
        assert!(
            app.world().resource::<Reading>().follows(),
            "Back where the reader was, at the newest entry"
        );
        // A note of the owner's own has no moment.
        focus(&mut app, 2);
        press(&mut app, KeyCode::KeyM, true);
        assert_eq!(visiting(&app), None);

        // Ctrl+D deletes the note with focus, and its line is to have focus, for Enter to
        // undo.
        focus(&mut app, 3);
        press(&mut app, KeyCode::KeyD, true);
        let journal = app.world().resource::<Journal>();
        assert_eq!(ids(journal), [1, 2]);
        assert_eq!(journal.deleted.as_ref().map(|line| line.place), Some(1));
        assert!(journal.focus_undo);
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
        // The same two as whispers, which the table keeps apart from words recorded before.
        for (speaker, with, label) in [
            ("Garrow Teague", ["you", "the GM"], "whispered to you"),
            (
                "Ilse Varrow",
                ["Maren Esk", "the GM"],
                "whispered to Maren Esk",
            ),
        ] {
            let mut whisper = kept(3, speaker, 3, Some(&with));
            whisper.kept.as_mut().unwrap().kind = "whisper".to_owned();
            assert_eq!(whisper.privately(), Some(label.to_owned()));
        }
        // A question for the GM.
        assert_eq!(
            kept(3, "Ilse Varrow", 3, Some(&["the GM"])).privately(),
            Some("privately to the GM".to_owned())
        );
    }

    #[test]
    fn a_label_says_who_noticed_what_was_kept_and_where_it_was_heard_from_and_an_old_note_keeps_its_own()
     {
        // An entry of `kind` that `speaker` said in a beat with a place, private with the GM.
        let with = |kind: &str, speaker: &str, tell: &dyn Fn(&mut Source)| {
            let mut note = kept(3, speaker, 3, None);
            let source = note.kept.as_mut().unwrap();
            source.kind = kind.to_owned();
            source.place = Some("At the landing".to_owned());
            tell(source);
            (note.privately(), note.signed())
        };
        let words = |words: &str| Some(words.to_owned());
        let the_gm = |source: &mut Source| source.private = Some(vec!["the GM".to_owned()]);
        assert_eq!(
            with("narration", GM, &|it| it.noticed_with = Some(Vec::new())),
            (words("only you notice this"), None)
        );
        assert_eq!(
            with("narration", GM, &|it| {
                it.noticed_with = Some(vec!["Maren Esk".to_owned()]);
                it.heard_from = words("the road");
            }),
            (
                words("only you and Maren Esk notice this"),
                Some((Sign::Heard, "you hear, from the road".to_owned()))
            )
        );
        assert_eq!(
            with("speech", "Garrow Teague", &|it| it.heard_from =
                words("up the bank")),
            (
                None,
                Some((Sign::Heard, "heard from up the bank".to_owned()))
            )
        );
        assert_eq!(
            with("whispering", "Garrow Teague", &|it| it.whispers_to =
                words("Maren Esk")),
            (None, Some((Sign::Whisper, "whispers to Maren".to_owned())))
        );
        for (kind, label) in [
            ("hidden", "only the GM is told"),
            ("pass", "only the GM is told"),
            ("question", "between you and the GM"),
            ("roll", "only you and the GM see this roll"),
            ("withdrawal", "between you and the GM"),
        ] {
            assert_eq!(
                with(kind, "Ilse Varrow", &the_gm),
                (words(label), None),
                "{kind}"
            );
        }
        // The table says of an answer or a check whom it is for, and not who gives it.
        let to_you = |source: &mut Source| source.private = Some(vec!["you".to_owned()]);
        for kind in ["answer", "clarification", "check"] {
            let label = (words("between you and the GM"), None);
            assert_eq!(with(kind, GM, &to_you), label, "{kind}");
        }
        assert_eq!(
            with("narration", GM, &|it| it.not_noticed_by_all = true),
            (words("not everyone here notices this"), None)
        );
        // A beat from before places: the label it had.
        for kind in ["pass", "question"] {
            let old = with(kind, "Ilse Varrow", &|it| {
                the_gm(it);
                it.place = None;
            });
            assert_eq!(old, (words("privately to the GM"), None), "{kind}");
        }
    }
}
