//! The composer, under the stream: where the owner has their say from the window. Its form
//! follows what the table asks of the seat. While the say is owed it takes the words, for
//! everyone present or for one companion, and then an attempt or a pass, showing who will
//! hear the words and that everyone will see the attempt; it cannot be sent until an attempt
//! or a pass is chosen. Enter makes a new line; Ctrl+Enter or the send control sends, as
//! the same request a seat's tool sends, and the table decides. Once the seat has had its
//! say, the composer says so and what the table waits for.
//!
//! The draft is the window's alone: it reaches the table only when sent, and is kept with
//! its seat in the table's private data folder as it is typed, so arriving entries, closing
//! the window and opening it again leave it as it was. Only what the composer asks for is
//! drawn again: arriving entries redraw the stream, never the fields typed into.

use crate::drafts::{Choice, Drafts, Say};
use crate::draw::{Drawn, MEASURE, Marks};
use crate::faces::{NAMES, Set, TABLE};
use crate::look::Look;
use crate::shown::{Shown, State, Who, is_gm, listed};
use crate::table::Table;
use crate::theme::Palette;
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyboardFocusLost, KeyboardInput};
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{AcquireFocus, FocusCause, InputFocus};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::text::{EditableText, LineHeight, TextCursorStyle};
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Activate, Button as Pressable, TextInput};
use campaign_table::beats::Stage;
use serde_json::{Value, json};
use std::time::Duration;

/// The names the composer's controls go by, to an agent seat as in the report.
pub const WORDS: &str = "composer:words";
pub const ALOUD: &str = "composer:aloud";
pub const PRIVATELY: &str = "composer:privately";
pub const ATTEMPT: &str = "composer:attempt";
pub const PASS: &str = "composer:pass";
pub const ATTEMPT_WORDS: &str = "composer:attempt-words";
pub const SEND: &str = "composer:send";

/// The name of the control that makes the words private to `companion`.
pub fn to(companion: &str) -> String {
    format!("composer:to:{companion}")
}

/// What the composer's text says while nothing stops the say being sent.
const SENDS: &str = "Enter makes a new line. Ctrl+Enter or \u{201c}Have your say\u{201d} sends.";

/// A control or field the owner, or an agent seat, can reach by name.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Named(pub String);

/// Where the composer stands, under the stream.
#[derive(Component)]
pub struct Dock;

/// The form the composer shows, from what the table asks of the window's seat.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// Nothing to compose: the window has not heard from the table, the scene has ended,
    /// or the window no longer plays its seat. The stream's notice says which.
    Closed,
    Say(SayForm),
    Had(Had),
    /// The GM has called a check on the seat's attempt: the choice is made at the tray, and
    /// the composer says so.
    Check(Had),
    /// The table asks something of the seat that the window does not take yet.
    Asked(Asked),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SayForm {
    pub pc: String,
    pub beat: u64,
    /// Who hears the PC's words when they are said aloud.
    pub hearers: Vec<String>,
    /// The companions the words can be said to privately.
    pub companions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Had {
    pub pc: String,
    pub beat: Option<u64>,
    pub title: String,
    pub line: Option<String>,
    /// What the table waits for.
    pub waits: Vec<String>,
    /// The beat's attempts, in the order they were declared.
    pub queue: Vec<Queued>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Queued {
    pub by: String,
    pub attempt: String,
    /// Where it stands while the GM resolves the attempts: done, withdrawn or now.
    pub state: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub pc: String,
    pub beat: u64,
    pub text: String,
}

impl Form {
    pub fn of(shown: &Shown) -> Self {
        let (State::Playing, Some(view)) = (shown.state(), shown.view()) else {
            return Self::Closed;
        };
        let pc = view.pc.clone();
        let Some(beat) = &view.beat else {
            return Self::Had(Had {
                pc,
                beat: None,
                title: "Waiting for the table".to_owned(),
                line: None,
                waits: shown.waiting(),
                queue: Vec::new(),
            });
        };
        let number = beat.number;
        if let Some(text) = shown.asked() {
            return Self::Asked(Asked {
                pc,
                beat: number,
                text,
            });
        }
        if shown.owes_say() {
            let companions = view
                .hearers
                .iter()
                .filter(|hearer| !is_gm(hearer))
                .cloned()
                .collect();
            return Self::Say(SayForm {
                pc,
                beat: number,
                hearers: view.hearers.clone(),
                companions,
            });
        }
        let resolving = beat.stage == Stage::Resolving;
        let mut now = resolving;
        let queue = beat
            .attempts
            .iter()
            .map(|attempt| Queued {
                by: attempt.by.clone(),
                attempt: attempt.attempt.clone(),
                state: if !resolving {
                    None
                } else if attempt.withdrawn {
                    Some("withdrawn")
                } else if attempt.resolved {
                    Some("done")
                } else if std::mem::take(&mut now) {
                    Some("now")
                } else {
                    None
                },
            })
            .collect();
        if shown.awaits_roll() {
            return Self::Check(Had {
                pc,
                beat: Some(number),
                title: "You have had your say".to_owned(),
                line: Some(
                    "The GM has called a check on your attempt: roll the dice or withdraw the \
                     attempt at the tray."
                        .to_owned(),
                ),
                waits: Vec::new(),
                queue,
            });
        }
        let said = beat.said.contains(&pc);
        let (title, line) = match beat.stage {
            Stage::Ended => return Self::Closed,
            Stage::Opening => (format!("Beat {number} opens next"), None),
            Stage::Resolving => (
                "You have had your say".to_owned(),
                Some("The GM resolves the attempts in the order they were declared.".to_owned()),
            ),
            Stage::Open if said => (
                "You have had your say".to_owned(),
                Some(format!(
                    "One say each beat: your next is in beat {}.",
                    number + 1
                )),
            ),
            Stage::Open => ("Waiting".to_owned(), None),
        };
        Self::Had(Had {
            pc,
            beat: Some(number),
            title,
            line,
            waits: shown.waiting(),
            queue,
        })
    }
}

/// Where a say the window sent stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sending {
    /// Sent for this beat: the table has not answered.
    Asked { beat: u64 },
    /// The table accepted it, and its view has not shown it yet.
    Accepted { beat: u64 },
}

/// The composer: the say's draft, as typed and kept, and what came of sending it.
#[derive(Resource)]
pub struct Composer {
    drafts: Drafts,
    pub draft: Say,
    /// The draft as it was last kept.
    kept: Say,
    sending: Option<Sending>,
    /// The table's words for why it refused the say the window sent.
    refusal: Option<String>,
    /// Why the draft could not be read or kept.
    trouble: Option<String>,
    /// The control to give focus once the composer is drawn again.
    focus_next: Option<String>,
}

impl Composer {
    /// The composer of the seat whose drafts `drafts` keeps, with its draft as it was kept.
    pub fn new(drafts: Drafts) -> Self {
        let (draft, trouble) = match drafts.say() {
            Ok(draft) => (draft, None),
            Err(trouble) => (Say::default(), Some(trouble)),
        };
        Self {
            drafts,
            kept: draft.clone(),
            draft,
            sending: None,
            refusal: None,
            trouble,
            focus_next: None,
        }
    }

    pub fn add(app: &mut App, drafts: Drafts) {
        app.insert_resource(Self::new(drafts))
            .add_observer(pressed)
            .add_systems(
                Update,
                (sends_on_ctrl_enter, compose, refresh)
                    .chain()
                    // After what the table told the window and the owner's keys of the look,
                    // so the composer is drawn in the frame that changes them.
                    .after(crate::draw::hear)
                    .after(crate::look::keys),
            )
            .add_systems(Last, collect);
    }

    /// Whether the window waits for the table's answer to a say it sent, or for its view
    /// to show a say it accepted.
    pub fn sending(&self) -> bool {
        self.sending.is_some()
    }

    /// Why the say cannot be sent now, if anything stops it.
    pub fn unready(&self, form: &SayForm) -> Option<String> {
        if self.sending.is_some() {
            return Some("Your say is on its way to the table.".to_owned());
        }
        let first = first_name(&form.pc);
        match self.draft.choice {
            None => return Some("Choose an attempt or a pass.".to_owned()),
            Some(Choice::Attempt) if self.draft.attempt.trim().is_empty() => {
                return Some(format!("Say what {first} attempts."));
            }
            _ => {}
        }
        if !self.draft.words.trim().is_empty() && self.draft.private && self.to(form).is_none() {
            return Some("Choose who hears your words privately.".to_owned());
        }
        None
    }

    /// The companion the words are for, when private and one of `form`'s.
    fn to<'a>(&self, form: &'a SayForm) -> Option<&'a String> {
        let to = self.draft.to.as_ref()?;
        form.companions.iter().find(|companion| *companion == to)
    }

    /// Who hears the words, as the composer says it before they are sent.
    pub fn hears(&self, form: &SayForm) -> String {
        if !self.draft.private {
            return format!("Heard by {}.", listed(&form.hearers));
        }
        match self.to(form) {
            Some(to) => format!("Heard by {to} and the GM alone."),
            None => "Choose who hears your words privately.".to_owned(),
        }
    }

    /// Who sees the attempt or the pass.
    pub fn sees(&self, form: &SayForm) -> String {
        match self.draft.choice {
            Some(Choice::Pass) => {
                format!("Everyone here sees that {} passes.", first_name(&form.pc))
            }
            _ => "Everyone here sees the attempt.".to_owned(),
        }
    }

    /// The request that has the say in `form`'s beat: the one a seat's `say` tool sends,
    /// keyed the same way, so the table takes a repeat as the same say.
    pub fn request(&self, form: &SayForm) -> Value {
        let filled = |text: &str| (!text.trim().is_empty()).then(|| text.to_owned());
        let words = filled(&self.draft.words);
        let to = words
            .as_ref()
            .and_then(|_| self.draft.private.then(|| self.to(form)).flatten())
            .cloned();
        let attempt = match self.draft.choice {
            Some(Choice::Attempt) => filled(&self.draft.attempt),
            _ => None,
        };
        let pass = self.draft.choice == Some(Choice::Pass);
        let mut arguments = serde_json::Map::new();
        arguments.insert("beat".to_owned(), json!(form.beat));
        for (name, value) in [("words", &words), ("to", &to), ("attempt", &attempt)] {
            if let Some(value) = value {
                arguments.insert(name.to_owned(), json!(value));
            }
        }
        if pass {
            arguments.insert("pass".to_owned(), json!(true));
        }
        json!({
            "op": "say",
            "key": format!("say/{}", Value::Object(arguments)),
            "beat": form.beat,
            "words": words,
            "to": to,
            "attempt": attempt,
            "pass": pass,
        })
    }

    /// Send the say in `form`, when nothing stops it.
    fn send(&mut self, form: &SayForm, table: &Table) {
        if self.unready(form).is_some() {
            return;
        }
        table.send(self.request(form));
        self.sending = Some(Sending::Asked { beat: form.beat });
        self.refusal = None;
    }

    /// What the table answered to the say the window sent. Accepted, the draft is spent;
    /// refused, it stays, with the table's words for why.
    pub fn answered(&mut self, answer: Result<String, String>) {
        let beat = match self.sending.take() {
            Some(Sending::Asked { beat } | Sending::Accepted { beat }) => Some(beat),
            None => None,
        };
        match answer {
            Ok(_) => {
                self.draft = Say::default();
                self.refusal = None;
                self.keep();
                self.sending = beat.map(|beat| Sending::Accepted { beat });
            }
            Err(reason) => self.refusal = Some(reason),
        }
    }

    /// A say the table accepted is no longer on its way once the form has moved on.
    fn settle(&mut self, form: &Form) {
        if let Some(Sending::Accepted { beat }) = self.sending
            && !matches!(form, Form::Say(say) if say.beat == beat)
        {
            self.sending = None;
        }
    }

    /// Keep the draft as it now stands, if it changed.
    fn keep(&mut self) {
        if self.draft == self.kept {
            return;
        }
        match self.drafts.keep(&self.draft) {
            Ok(()) => {
                self.kept = self.draft.clone();
                self.trouble = None;
            }
            Err(trouble) => self.trouble = Some(trouble),
        }
    }

    /// What the owner pressed.
    fn press(&mut self, press: &Press) {
        let draft = &mut self.draft;
        match press {
            Press::Aloud => draft.private = false,
            Press::Privately => draft.private = true,
            Press::To(companion) => {
                draft.private = true;
                draft.to = Some(companion.clone());
            }
            Press::Attempt => {
                draft.choice = Some(Choice::Attempt);
                self.focus_next = Some(ATTEMPT_WORDS.to_owned());
            }
            Press::Pass => draft.choice = Some(Choice::Pass),
            Press::Send => {}
        }
        self.keep();
    }

    /// The composer as the window's report gives it: what it shows, in words.
    pub fn report(&self, form: &Form, focus: Option<&str>) -> Value {
        match form {
            Form::Closed => Value::Null,
            Form::Say(say) => {
                let unready = self.unready(say);
                json!({
                    "form": "say",
                    "title": "Your say",
                    "plays": say.pc,
                    "beat": say.beat,
                    "for": if self.draft.private { "privately" } else { "aloud" },
                    "companions": say.companions,
                    "to": self.draft.private.then(|| self.to(say)).flatten(),
                    "words": self.draft.words,
                    "hears": self.hears(say),
                    "choice": self.draft.choice,
                    "attempt": (self.draft.choice == Some(Choice::Attempt))
                        .then_some(&self.draft.attempt),
                    "sees": self.sees(say),
                    "send": if self.sending.is_some() { "Sending\u{2026}" } else { "Have your say" },
                    "ready": unready.is_none(),
                    "status": self.status(say),
                    "refusal": self.refusal,
                    "trouble": self.trouble,
                    "focus": focus,
                })
            }
            Form::Had(had) | Form::Check(had) => json!({
                "form": if matches!(form, Form::Check(_)) { "check" } else { "had" },
                "title": had.title,
                "plays": had.pc,
                "beat": had.beat,
                "line": had.line,
                "waits": had.waits,
                "queue": had.queue.iter().map(|queued| json!({
                    "by": queued.by, "attempt": queued.attempt, "state": queued.state,
                })).collect::<Vec<_>>(),
            }),
            Form::Asked(asked) => json!({
                "form": "asked",
                "plays": asked.pc,
                "beat": asked.beat,
                "text": asked.text,
            }),
        }
    }

    /// The line under the say's form: the table's refusal, else what stops the say being
    /// sent, else how to send it.
    fn status(&self, form: &SayForm) -> String {
        if let Some(trouble) = &self.trouble {
            return format!("The draft cannot be kept: {trouble}");
        }
        self.refusal
            .clone()
            .or_else(|| self.unready(form))
            .unwrap_or_else(|| SENDS.to_owned())
    }
}

fn first_name(pc: &str) -> &str {
    pc.split_whitespace().next().unwrap_or(pc)
}

/// What a control of the composer does when pressed.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
enum Press {
    Aloud,
    Privately,
    To(String),
    Attempt,
    Pass,
    Send,
}

/// A field, the box it stands in, the line under the form and the send control, which the
/// composer changes in place as the draft does.
#[derive(Component)]
struct FieldBox(&'static str);
#[derive(Component)]
struct Status;
#[derive(Component)]
struct SendButton;
#[derive(Component)]
struct SendLabel;

/// A control of the composer was pressed.
fn pressed(
    activate: On<Activate>,
    presses: Query<&Press>,
    mut composer: ResMut<Composer>,
    table: Res<Table>,
    shown: Res<Shown>,
) {
    let Ok(press) = presses.get(activate.entity) else {
        return;
    };
    if *press == Press::Send {
        if let Form::Say(form) = Form::of(&shown) {
            composer.send(&form, &table);
        }
    } else {
        composer.press(press);
    }
}

/// Ctrl+Enter sends the say, wherever focus is. Enter alone makes a new line in a field.
fn sends_on_ctrl_enter(
    mut keys: MessageReader<KeyboardInput>,
    mut lost: MessageReader<KeyboardFocusLost>,
    mut held: Local<Vec<KeyCode>>,
    mut composer: ResMut<Composer>,
    table: Res<Table>,
    shown: Res<Shown>,
) {
    // A key held when the window lost the keyboard is not held when it comes back.
    if lost.read().count() > 0 {
        held.clear();
    }
    if ctrl_enter(&mut held, keys.read())
        && let Form::Say(form) = Form::of(&shown)
    {
        composer.send(&form, &table);
    }
}

/// Whether `keys`, in the order they came, press Enter while Ctrl is held, which stays in
/// `held` from one frame to the next. One frame can take Ctrl going down, Enter going down
/// and up and Ctrl coming up, as a quick hand or a slow frame gives them: what is held is
/// followed key by key, not read once the frame has them all.
fn ctrl_enter<'a>(
    held: &mut Vec<KeyCode>,
    keys: impl IntoIterator<Item = &'a KeyboardInput>,
) -> bool {
    let mut sends = false;
    for key in keys {
        match (key.key_code, key.state) {
            (KeyCode::ControlLeft | KeyCode::ControlRight, ButtonState::Pressed) => {
                if !held.contains(&key.key_code) {
                    held.push(key.key_code);
                }
            }
            (KeyCode::ControlLeft | KeyCode::ControlRight, ButtonState::Released) => {
                held.retain(|code| *code != key.key_code);
            }
            (KeyCode::Enter | KeyCode::NumpadEnter, ButtonState::Pressed) if !key.repeat => {
                sends |= !held.is_empty();
            }
            _ => {}
        }
    }
    sends
}

/// The text in each field, as the owner typed it, into the draft, which is kept. Nothing is
/// taken while a say is on its way: the fields still hold the say the table took.
fn collect(fields: Query<(&Named, &EditableText)>, mut composer: ResMut<Composer>) {
    if composer.sending() {
        return;
    }
    for (named, text) in &fields {
        let value = text.value().to_string();
        let draft = &mut composer.draft;
        let typed = match named.0.as_str() {
            WORDS => &mut draft.words,
            ATTEMPT_WORDS => &mut draft.attempt,
            _ => continue,
        };
        if *typed != value {
            *typed = value;
        }
    }
    composer.keep();
}

/// What the composer was last drawn for: its form, what of the draft changes its shape,
/// and the window's look. The text typed does not: it stays in its fields, and a form
/// drawn again takes it from the draft.
#[derive(PartialEq)]
struct Shape {
    form: Form,
    private: bool,
    to: Option<String>,
    choice: Option<Choice>,
    look: Look,
}

/// Draw the composer again when its form, its shape or the window's look changes, keeping
/// focus on the control that had it.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
fn compose(
    mut commands: Commands,
    shown: Res<Shown>,
    look: Res<Look>,
    mut composer: ResMut<Composer>,
    marks: Res<Marks>,
    dock: Single<(Entity, &mut Node), With<Dock>>,
    named: Query<&Named>,
    mut focus: ResMut<InputFocus>,
    mut drawn: Local<Option<Shape>>,
) {
    let form = Form::of(&shown);
    composer.settle(&form);
    let now = Shape {
        form: form.clone(),
        private: composer.draft.private,
        to: composer.draft.to.clone(),
        choice: composer.draft.choice,
        look: *look,
    };
    if drawn.as_ref() == Some(&now) {
        return;
    }
    *drawn = Some(now);
    let (dock, mut node) = dock.into_inner();
    let display = if form == Form::Closed {
        Display::None
    } else {
        Display::Flex
    };
    let scale = look.scale();
    let padding = UiRect {
        left: Val::Px(24.0 * scale),
        right: Val::Px(24.0 * scale),
        top: Val::Px(6.0 * scale),
        bottom: Val::Px(14.0 * scale),
    };
    if node.display != display || node.padding != padding {
        node.display = display;
        node.padding = padding;
    }
    let focused = composer.focus_next.take().or_else(|| {
        focus
            .get()
            .and_then(|entity| named.get(entity).ok())
            .map(|named| named.0.clone())
    });
    commands.entity(dock).despawn_related::<Children>();
    let mut controls = Vec::new();
    let drawing = Drawing {
        marks: marks.of(look.theme),
        palette: look.theme.palette(),
        scale,
        composer: &composer,
    };
    commands.entity(dock).with_children(|dock| match &form {
        Form::Closed => {}
        Form::Say(say) => drawing.say(dock, say, &mut controls),
        Form::Had(had) => drawing.had(dock, had, drawing.palette.line),
        // Edged as what asks for the owner, while the check waits for the choice.
        Form::Check(had) => drawing.had(dock, had, drawing.palette.open),
        Form::Asked(asked) => drawing.asked(dock, asked),
    });
    let wanted = focused.or_else(|| matches!(form, Form::Say(_)).then(|| WORDS.to_owned()));
    match controls
        .iter()
        .find(|(name, _)| Some(name) == wanted.as_ref())
    {
        Some((_, entity)) => focus.set(*entity, FocusCause::Navigated),
        // What had focus is drawn no more.
        None => focus.clear(),
    }
}

/// The words of the composer marked `Of`, and their colour, which it changes in place.
type Words<'w, 's, Of, Not> =
    Query<'w, 's, (&'static mut Text, &'static mut TextColor), (With<Of>, Without<Not>)>;

/// Change in place what follows the draft as it is typed: whether the say can be sent, the
/// line under the form and which field has focus.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
fn refresh(
    composer: Res<Composer>,
    shown: Res<Shown>,
    look: Res<Look>,
    focus: Res<InputFocus>,
    named: Query<&Named>,
    mut commands: Commands,
    mut send: Query<(Entity, &mut BackgroundColor, Has<InteractionDisabled>), With<SendButton>>,
    mut label: Words<SendLabel, Status>,
    mut status: Words<Status, SendLabel>,
    mut boxes: Query<(&FieldBox, &mut BorderColor)>,
) {
    let Form::Say(form) = Form::of(&shown) else {
        return;
    };
    let palette = look.theme.palette();
    let unready = composer.unready(&form);
    for (entity, mut fill, disabled) in &mut send {
        let colour = if unready.is_none() {
            palette.accent
        } else {
            palette.line
        };
        if fill.0 != colour {
            fill.0 = colour;
        }
        match (unready.is_some(), disabled) {
            (true, false) => {
                commands.entity(entity).insert(InteractionDisabled);
            }
            (false, true) => {
                commands.entity(entity).remove::<InteractionDisabled>();
            }
            _ => {}
        }
    }
    let words = if composer.sending() {
        "Sending\u{2026}"
    } else {
        "Have your say"
    };
    let ink = if unready.is_none() {
        palette.on_accent
    } else {
        palette.soft
    };
    for (mut text, mut colour) in &mut label {
        if text.0 != words {
            text.0 = words.to_owned();
        }
        if colour.0 != ink {
            colour.0 = ink;
        }
    }
    let line = composer.status(&form);
    let tone = if composer.refusal.is_some() || composer.trouble.is_some() {
        palette.accent
    } else {
        palette.soft
    };
    for (mut text, mut colour) in &mut status {
        if text.0 != line {
            text.0.clone_from(&line);
        }
        if colour.0 != tone {
            colour.0 = tone;
        }
    }
    let focused = focus
        .get()
        .and_then(|entity| named.get(entity).ok())
        .map(|named| named.0.as_str());
    for (field, mut border) in &mut boxes {
        let edge = if focused == Some(field.0) {
            palette.accent
        } else {
            palette.line
        };
        if border.top != edge {
            *border = BorderColor::all(edge);
        }
    }
}

/// The faces' sizes and weights in the composer.
const HEAD: Set = Set::new(NAMES, 16.0, 600);
const META: Set = Set::new(TABLE, 11.5, 400);
const CAPS: Set = Set::new(TABLE, 9.5, 700);
const OPTION: Set = Set::new(TABLE, 12.0, 400);
const CHOSEN: Set = Set::new(TABLE, 12.0, 700);
const TYPED: Set = Set::new(TABLE, 14.0, 400);
const NOTE: Set = Set::new(TABLE, 11.5, 400);
const BUTTON: Set = Set::new(TABLE, 13.0, 700);

/// What the composer is drawn with: the theme's marks and colours, the scale of the text
/// size, and the draft.
struct Drawing<'a> {
    marks: &'a Drawn,
    palette: &'static Palette,
    scale: f32,
    composer: &'a Composer,
}

impl Drawing<'_> {
    /// `size` logical pixels at the text size.
    fn px(&self, size: impl Into<f64>) -> Val {
        Val::Px((size.into() as f32) * self.scale)
    }

    fn text(&self, parent: &mut ChildSpawnerCommands, set: Set, colour: Color, words: &str) {
        parent.spawn((
            Text::new(words),
            set.scaled(self.scale).font(),
            TextColor(colour),
            LineHeight::RelativeToFont(1.35),
            Pickable::IGNORE,
        ));
    }

    fn caps(&self, parent: &mut ChildSpawnerCommands, words: &str) {
        parent.spawn((
            Text::new(words.to_uppercase()),
            CAPS.scaled(self.scale).font(),
            TextColor(self.palette.soft),
            bevy::text::LetterSpacing::Px(0.8 * self.scale),
            Pickable::IGNORE,
        ));
    }

    fn image(&self, parent: &mut ChildSpawnerCommands, image: Handle<Image>, size: f32) {
        parent.spawn((
            ImageNode::new(image),
            Node {
                width: self.px(size),
                height: self.px(size),
                flex_shrink: 0.0,
                ..default()
            },
            Pickable::IGNORE,
        ));
    }

    /// The card the composer's form stands on, edged in `edge`.
    fn card<'a>(&self, dock: &'a mut ChildSpawnerCommands, edge: Color) -> EntityCommands<'a> {
        let palette = self.palette;
        dock.spawn((
            Node {
                width: percent(100),
                max_width: self.px(MEASURE),
                flex_direction: FlexDirection::Column,
                row_gap: self.px(8),
                padding: UiRect::axes(self.px(16), self.px(12)),
                border: UiRect::all(self.px(1.5)),
                border_radius: BorderRadius::all(self.px(10)),
                ..default()
            },
            BackgroundColor(palette.card),
            BorderColor::all(edge),
            TabGroup::default(),
        ))
    }

    /// The form's head: the token of the PC the window plays, the title and the beat.
    fn head(
        &self,
        card: &mut ChildSpawnerCommands,
        title: &str,
        pc: &str,
        beat: Option<u64>,
        right: impl FnOnce(&mut ChildSpawnerCommands),
    ) {
        let palette = self.palette;
        card.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: self.px(10),
            ..default()
        })
        .with_children(|head| {
            self.image(head, self.marks.token(Who::Pc(0)), 20.0);
            self.text(head, HEAD, palette.ink, title);
            let meta = match beat {
                Some(beat) => format!("{pc} \u{b7} beat {beat}"),
                None => pc.to_owned(),
            };
            self.text(head, META, palette.soft, &meta);
            head.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            right(head);
        });
    }

    /// A row of options, one of them chosen.
    fn segments(
        &self,
        parent: &mut ChildSpawnerCommands,
        options: &[(String, &str, Press, bool)],
        tab: i32,
        controls: &mut Vec<(String, Entity)>,
    ) {
        let palette = self.palette;
        parent
            .spawn((
                Node {
                    column_gap: self.px(2),
                    padding: UiRect::all(self.px(2)),
                    border: UiRect::all(self.px(1)),
                    border_radius: BorderRadius::all(self.px(8)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(palette.field),
                BorderColor::all(palette.line),
            ))
            .with_children(|row| {
                for (index, (name, words, press, chosen)) in options.iter().enumerate() {
                    let (fill, set, ink) = if *chosen {
                        (palette.accent, CHOSEN, palette.on_accent)
                    } else {
                        (Color::NONE, OPTION, palette.soft)
                    };
                    let id = row
                        .spawn((
                            Named(name.clone()),
                            press.clone(),
                            Pressable,
                            TabIndex(tab + index as i32),
                            Node {
                                padding: UiRect::axes(self.px(10), self.px(4)),
                                border_radius: BorderRadius::all(self.px(6)),
                                ..default()
                            },
                            BackgroundColor(fill),
                        ))
                        .with_children(|option| self.text(option, set, ink, words))
                        .id();
                    controls.push((name.clone(), id));
                }
            });
    }

    /// A field to type into, under its label, with what was typed so far.
    #[allow(clippy::too_many_arguments)]
    fn field(
        &self,
        parent: &mut ChildSpawnerCommands,
        name: &'static str,
        label: &str,
        typed: &str,
        lines: f32,
        tab: i32,
        controls: &mut Vec<(String, Entity)>,
    ) {
        let palette = self.palette;
        parent
            .spawn((
                FieldBox(name),
                Node {
                    flex_grow: 1.0,
                    flex_basis: self.px(0),
                    min_width: self.px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: self.px(3),
                    padding: UiRect::axes(self.px(10), self.px(6)),
                    border: UiRect::all(self.px(1)),
                    border_radius: BorderRadius::all(self.px(7)),
                    ..default()
                },
                BackgroundColor(palette.field),
                BorderColor::all(palette.line),
            ))
            .with_children(|field| {
                self.caps(field, label);
                let id = field
                    .spawn((
                        Named(name.to_owned()),
                        TextInput,
                        TabIndex(tab),
                        EditableText {
                            allow_newlines: true,
                            visible_lines: Some(lines),
                            // The window sleeps between events, so a blinking caret would
                            // change only when something else woke it: it stays lit.
                            cursor_blink_period: Duration::MAX,
                            ..EditableText::new(typed)
                        },
                        TYPED.scaled(self.scale).font(),
                        TextColor(palette.ink),
                        TextCursorStyle {
                            color: palette.accent,
                            selection_color: palette.line,
                            ..default()
                        },
                        LineHeight::RelativeToFont(1.35),
                        Node {
                            width: percent(100),
                            ..default()
                        },
                    ))
                    .id();
                controls.push((name.to_owned(), id));
            });
    }

    /// A line of the composer's own words, with a mark before it.
    fn note(&self, parent: &mut ChildSpawnerCommands, mark: Handle<Image>, words: &str) {
        let palette = self.palette;
        parent
            .spawn(Node {
                align_items: AlignItems::Center,
                column_gap: self.px(6),
                ..default()
            })
            .with_children(|row| {
                self.image(row, mark, 11.0);
                self.text(row, NOTE, palette.soft, words);
            });
    }

    fn say(
        &self,
        dock: &mut ChildSpawnerCommands,
        form: &SayForm,
        controls: &mut Vec<(String, Entity)>,
    ) {
        let palette = self.palette;
        let draft = &self.composer.draft;
        let first = first_name(&form.pc);
        // Edged as what asks for the owner, while the say is theirs to have.
        self.card(dock, palette.open).with_children(|card| {
            self.head(card, "Your say", &form.pc, Some(form.beat), |head| {
                let options = [
                    (ALOUD.to_owned(), "Aloud", Press::Aloud, !draft.private),
                    (
                        PRIVATELY.to_owned(),
                        "Privately to\u{2026}",
                        Press::Privately,
                        draft.private,
                    ),
                ];
                self.segments(head, &options, 1, controls);
            });
            if draft.private {
                card.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(10),
                    ..default()
                })
                .with_children(|row| {
                    self.caps(row, "Only to");
                    let options: Vec<(String, &str, Press, bool)> = form
                        .companions
                        .iter()
                        .map(|companion| {
                            (
                                to(companion),
                                companion.as_str(),
                                Press::To(companion.clone()),
                                draft.to.as_ref() == Some(companion),
                            )
                        })
                        .collect();
                    self.segments(row, &options, 3, controls);
                });
            }
            card.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: self.px(4),
                ..default()
            })
            .with_children(|words| {
                self.field(
                    words,
                    WORDS,
                    "Words \u{b7} optional",
                    &draft.words,
                    2.0,
                    10,
                    controls,
                );
                let mark = if draft.private {
                    self.marks.private.clone()
                } else {
                    self.marks.waiting.clone()
                };
                self.note(words, mark, &self.composer.hears(form));
            });
            card.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: self.px(4),
                ..default()
            })
            .with_children(|attempts| {
                attempts
                    .spawn(Node {
                        column_gap: self.px(10),
                        align_items: AlignItems::FlexStart,
                        ..default()
                    })
                    .with_children(|row| {
                        let options = [
                            (
                                ATTEMPT.to_owned(),
                                "Attempt",
                                Press::Attempt,
                                draft.choice == Some(Choice::Attempt),
                            ),
                            (
                                PASS.to_owned(),
                                "Pass",
                                Press::Pass,
                                draft.choice == Some(Choice::Pass),
                            ),
                        ];
                        self.segments(row, &options, 20, controls);
                        match draft.choice {
                            Some(Choice::Attempt) => self.field(
                                row,
                                ATTEMPT_WORDS,
                                &format!("What {first} attempts"),
                                &draft.attempt,
                                2.0,
                                22,
                                controls,
                            ),
                            Some(Choice::Pass) => self.text(
                                row,
                                OPTION,
                                palette.ink,
                                &format!("{first} attempts nothing this beat."),
                            ),
                            None => self.text(
                                row,
                                OPTION,
                                palette.soft,
                                "A say ends with an attempt or a pass.",
                            ),
                        }
                    });
                let mark = if draft.choice == Some(Choice::Pass) {
                    self.marks.pass.clone()
                } else {
                    self.marks.attempt.clone()
                };
                self.note(attempts, mark, &self.composer.sees(form));
            });
            card.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: self.px(12),
                ..default()
            })
            .with_children(|foot| {
                foot.spawn((
                    Status,
                    Text::new(self.composer.status(form)),
                    NOTE.scaled(self.scale).font(),
                    TextColor(palette.soft),
                    LineHeight::RelativeToFont(1.35),
                    Node {
                        flex_grow: 1.0,
                        flex_basis: self.px(0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                let id = foot
                    .spawn((
                        Named(SEND.to_owned()),
                        Press::Send,
                        SendButton,
                        Pressable,
                        InteractionDisabled,
                        Node {
                            padding: UiRect::axes(self.px(14), self.px(7)),
                            border_radius: BorderRadius::all(self.px(7)),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(palette.line),
                    ))
                    // Pressing it sends; it leaves focus where it was, so the owner types
                    // on after a refusal.
                    .observe(|mut acquire: On<AcquireFocus>| acquire.propagate(false))
                    .with_children(|button| {
                        button.spawn((
                            SendLabel,
                            Text::new("Have your say"),
                            BUTTON.scaled(self.scale).font(),
                            TextColor(palette.soft),
                            Pickable::IGNORE,
                        ));
                    })
                    .id();
                controls.push((SEND.to_owned(), id));
            });
        });
    }

    fn had(&self, dock: &mut ChildSpawnerCommands, had: &Had, edge: Color) {
        let palette = self.palette;
        self.card(dock, edge).with_children(|card| {
            self.head(card, &had.title, &had.pc, had.beat, |_| {});
            if let Some(line) = &had.line {
                self.text(card, NOTE, palette.soft, line);
            }
            for wait in &had.waits {
                self.note(card, self.marks.waiting.clone(), wait);
            }
            if !had.queue.is_empty() {
                card.spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: self.px(8),
                    row_gap: self.px(6),
                    ..default()
                })
                .with_children(|queue| {
                    for (index, queued) in had.queue.iter().enumerate() {
                        let now = queued.state == Some("now");
                        queue
                            .spawn((
                                Node {
                                    align_items: AlignItems::Center,
                                    column_gap: self.px(8),
                                    padding: UiRect::axes(self.px(10), self.px(4)),
                                    border: UiRect::all(self.px(1)),
                                    border_radius: BorderRadius::all(self.px(6)),
                                    ..default()
                                },
                                BorderColor::all(if now { palette.accent } else { palette.line }),
                            ))
                            .with_children(|item| {
                                self.text(item, CHOSEN, palette.soft, &(index + 1).to_string());
                                let ink = if now { palette.ink } else { palette.soft };
                                self.text(
                                    item,
                                    OPTION,
                                    ink,
                                    &format!(
                                        "{} \u{2014} {}",
                                        first_name(&queued.by),
                                        queued.attempt
                                    ),
                                );
                                if let Some(state) = queued.state {
                                    let tone = if now { palette.accent } else { palette.soft };
                                    self.text(item, CHOSEN, tone, state);
                                }
                            });
                    }
                });
            }
        });
    }

    fn asked(&self, dock: &mut ChildSpawnerCommands, asked: &Asked) {
        let palette = self.palette;
        self.card(dock, palette.open).with_children(|card| {
            self.head(card, "Asked of you", &asked.pc, Some(asked.beat), |_| {});
            self.text(card, NOTE, palette.ink, &asked.text);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::Heard;

    /// The window's seat, Ilse, as the table shows it in beat `number` at `stage`, with
    /// `said` having had their say, `owed` owing it and `attempts` declared.
    fn shown(stage: &str, said: &[&str], owed: &[&str], attempts: Value, pending: bool) -> Shown {
        let view = json!({
            "scene": "The Night at Sallow Mill",
            "pc": "Ilse Varrow",
            "gm": false,
            "hearers": ["Garrow Teague", "Maren Esk", "the GM"],
            "history": [],
            "pending": pending.then(|| json!({"revision": 7, "question": "Your say in beat 4: your words, if any, then an attempt or a pass.", "options": []})),
            "ended": false,
            "notes": [],
            "beat": {"number": 4, "stage": stage, "said": said, "owed": owed, "attempts": attempts},
        });
        let mut shown = Shown::default();
        shown.hear(Heard::Seat(Box::new(serde_json::from_value(view).unwrap())));
        shown
    }

    fn composer(folder: &std::path::Path) -> Composer {
        Composer::new(Drafts::new(&folder.join("free-play.drafts"), "Ilse Varrow"))
    }

    fn say_form(shown: &Shown) -> SayForm {
        match Form::of(shown) {
            Form::Say(form) => form,
            other => panic!("Not the say's form: {other:?}"),
        }
    }

    #[test]
    fn the_say_cannot_be_sent_until_an_attempt_or_a_pass_is_chosen_and_says_who_hears_the_words() {
        let folder = tempfile::tempdir().unwrap();
        let shown = shown(
            "open",
            &["Maren Esk"],
            &["Ilse Varrow", "Garrow Teague"],
            json!([]),
            true,
        );
        let form = say_form(&shown);
        assert_eq!(form.companions, ["Garrow Teague", "Maren Esk"]);
        let mut composer = composer(folder.path());
        composer.draft.words = "Who else is awake?".to_owned();
        assert_eq!(
            composer.unready(&form).as_deref(),
            Some("Choose an attempt or a pass.")
        );
        assert_eq!(
            composer.hears(&form),
            "Heard by Garrow Teague, Maren Esk and the GM."
        );

        composer.press(&Press::Attempt);
        assert_eq!(
            composer.unready(&form).as_deref(),
            Some("Say what Ilse attempts.")
        );
        composer.draft.attempt = "   ".to_owned();
        assert_eq!(
            composer.unready(&form).as_deref(),
            Some("Say what Ilse attempts.")
        );
        composer.draft.attempt = "Watches her face.".to_owned();
        assert_eq!(composer.unready(&form), None);
        assert_eq!(composer.sees(&form), "Everyone here sees the attempt.");

        composer.press(&Press::Privately);
        assert_eq!(
            composer.unready(&form).as_deref(),
            Some("Choose who hears your words privately."),
            "Private words wait for the companion they are for"
        );
        assert_eq!(
            composer.hears(&form),
            "Choose who hears your words privately."
        );
        composer.press(&Press::To("Garrow Teague".to_owned()));
        assert_eq!(composer.unready(&form), None);
        assert_eq!(
            composer.hears(&form),
            "Heard by Garrow Teague and the GM alone."
        );

        // A companion kept with an earlier draft who is not here is not chosen.
        composer.draft.to = Some("Odile Fenn".to_owned());
        assert_eq!(
            composer.unready(&form).as_deref(),
            Some("Choose who hears your words privately.")
        );
        composer.press(&Press::Pass);
        composer.press(&Press::To("Garrow Teague".to_owned()));
        assert_eq!(composer.unready(&form), None, "A pass needs no attempt");
        assert_eq!(composer.sees(&form), "Everyone here sees that Ilse passes.");
    }

    #[test]
    fn the_window_sends_the_request_a_seat_s_say_tool_sends() {
        let folder = tempfile::tempdir().unwrap();
        let shown = shown("open", &[], &["Ilse Varrow"], json!([]), true);
        let form = say_form(&shown);
        let mut composer = composer(folder.path());
        composer.draft = Say {
            words: "Line one\nline two".to_owned(),
            private: true,
            to: Some("Garrow Teague".to_owned()),
            choice: Some(Choice::Attempt),
            attempt: "Climbs.".to_owned(),
        };
        // The bridge keys a say by its tool's arguments (`table/src/bridge.rs`).
        let arguments = json!({"beat": 4, "words": "Line one\nline two", "to": "Garrow Teague", "attempt": "Climbs."});
        assert_eq!(
            composer.request(&form),
            json!({"op": "say", "key": format!("say/{arguments}"), "beat": 4,
                   "words": "Line one\nline two", "to": "Garrow Teague", "attempt": "Climbs.",
                   "pass": false})
        );
        // A pass sends no attempt, and words left empty go to nobody.
        composer.draft.choice = Some(Choice::Pass);
        composer.draft.words = " \n".to_owned();
        let arguments = json!({"beat": 4, "pass": true});
        assert_eq!(
            composer.request(&form),
            json!({"op": "say", "key": format!("say/{arguments}"), "beat": 4,
                   "words": null, "to": null, "attempt": null, "pass": true})
        );
    }

    #[test]
    fn a_refusal_is_shown_in_the_table_s_words_and_keeps_the_draft_and_an_accepted_say_spends_it() {
        let folder = tempfile::tempdir().unwrap();
        let shown = shown("open", &[], &["Ilse Varrow"], json!([]), true);
        let form = say_form(&shown);
        let mut composer = composer(folder.path());
        composer.draft = Say {
            words: "Who else is awake?".to_owned(),
            choice: Some(Choice::Pass),
            ..Say::default()
        };
        composer.keep();
        composer.sending = Some(Sending::Asked { beat: 4 });
        assert!(
            composer.unready(&form).is_some(),
            "A say on its way is not sent again"
        );
        let refused = "Beat 4 has closed. Beat 5 is open: have your say in it.";
        composer.answered(Err(refused.to_owned()));
        let report = composer.report(&Form::Say(form.clone()), None);
        assert_eq!(report["refusal"], refused);
        assert_eq!(
            report["status"], refused,
            "The refusal stands under the form"
        );
        assert_eq!(report["words"], "Who else is awake?", "The draft stays");
        assert_eq!(report["ready"], true, "It can be sent again");
        let kept = Drafts::new(&folder.path().join("free-play.drafts"), "Ilse Varrow");
        assert_eq!(kept.say().unwrap(), composer.draft);

        composer.sending = Some(Sending::Asked { beat: 4 });
        composer.answered(Ok("Said in beat 4.".to_owned()));
        assert_eq!(composer.draft, Say::default(), "The say is spent");
        assert_eq!(kept.say().unwrap(), Say::default(), "Nothing is kept");
        assert!(composer.sending(), "Until the view shows the say");
        composer.settle(&Form::Say(form));
        assert!(composer.sending());
        composer.settle(&Form::of(&shown_had()));
        assert!(!composer.sending());
    }

    fn key(code: KeyCode, state: ButtonState) -> KeyboardInput {
        KeyboardInput {
            key_code: code,
            logical_key: bevy::input::keyboard::Key::Unidentified(
                bevy::input::keyboard::NativeKey::Unidentified,
            ),
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    #[test]
    fn ctrl_enter_sends_even_when_one_frame_takes_every_key_and_enter_alone_does_not() {
        use ButtonState::{Pressed, Released};
        use KeyCode::{ControlLeft, ControlRight, Enter, NumpadEnter};
        let mut held = Vec::new();
        // A quick hand, or a slow frame: all four keys in one frame.
        let quick = [
            key(ControlLeft, Pressed),
            key(Enter, Pressed),
            key(Enter, Released),
            key(ControlLeft, Released),
        ];
        assert!(
            ctrl_enter(&mut held, &quick),
            "Ctrl+Enter in one frame sends"
        );
        assert!(held.is_empty(), "Ctrl came up");
        assert!(
            !ctrl_enter(&mut held, &[key(Enter, Pressed)]),
            "Enter alone sends nothing"
        );
        // Ctrl held from one frame to the next.
        assert!(!ctrl_enter(&mut held, &[key(ControlRight, Pressed)]));
        assert!(ctrl_enter(&mut held, &[key(NumpadEnter, Pressed)]));
        assert!(!ctrl_enter(
            &mut held,
            &[key(ControlRight, Released), key(Enter, Pressed)]
        ));
        let mut repeated = key(Enter, Pressed);
        repeated.repeat = true;
        assert!(
            !ctrl_enter(&mut held, &[key(ControlLeft, Pressed), repeated]),
            "A held Enter repeating sends nothing more"
        );
    }

    fn shown_had() -> Shown {
        shown(
            "open",
            &["Ilse Varrow"],
            &["Garrow Teague"],
            json!([]),
            false,
        )
    }

    #[test]
    fn once_the_seat_has_had_its_say_the_composer_says_so_and_what_the_table_waits_for() {
        let had = match Form::of(&shown_had()) {
            Form::Had(had) => had,
            other => panic!("{other:?}"),
        };
        assert_eq!(had.title, "You have had your say");
        assert_eq!(
            had.line.as_deref(),
            Some("One say each beat: your next is in beat 5.")
        );
        assert_eq!(had.waits, ["Waiting for the say of Garrow Teague."]);

        let attempts = json!([
            {"by": "Garrow Teague", "attempt": "Tests the guide rope.", "resolved": true},
            {"by": "Maren Esk", "attempt": "Bars the stair.", "resolved": false, "withdrawn": true},
            {"by": "Ilse Varrow", "attempt": "Reads the ferryman.", "resolved": false},
            {"by": "Hobb", "attempt": "Waits.", "resolved": false},
        ]);
        let resolving = shown(
            "resolving",
            &["Garrow Teague", "Maren Esk", "Ilse Varrow"],
            &[],
            attempts,
            false,
        );
        let Form::Had(had) = Form::of(&resolving) else {
            panic!("The resolving beat's form");
        };
        assert_eq!(
            had.line.as_deref(),
            Some("The GM resolves the attempts in the order they were declared.")
        );
        let states: Vec<_> = had
            .queue
            .iter()
            .map(|queued| (queued.by.as_str(), queued.state))
            .collect();
        assert_eq!(
            states,
            [
                ("Garrow Teague", Some("done")),
                ("Maren Esk", Some("withdrawn")),
                ("Ilse Varrow", Some("now")),
                ("Hobb", None),
            ]
        );
        assert_eq!(
            had.waits,
            ["Waiting for the GM to resolve Ilse Varrow\u{2019}s attempt."]
        );
    }
}
