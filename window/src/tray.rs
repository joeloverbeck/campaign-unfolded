//! The dice tray (#55): where a check called on the attempt of the owner's character stands,
//! under the last say, in the selected direction's tray (`art/rounds/01-conversation`, G's
//! further states and D's roll). It names who rolls, the attempt, how hard it is, the number
//! needed and what is at risk, with "Roll the dice" and "Withdraw". Nothing rolls until the
//! owner chooses: the window sends the choice as the seat's tools send it, and the table
//! rolls and records the dice before anyone sees them. The table tells the window's seat of no
//! companion's check. One that stands in the history of a table from before that was so shows
//! as the record of what came of it, and the tray never opens for it.
//!
//! When the table's record of the roll arrives while the tray is in view, the tray shows it
//! in the order the studies stage it: the stakes, two dice thrown onto the felt and turning
//! through the faces a die passes, the second landing about half a second after the first,
//! the total, then the result stamped with a jolt, and a flash for a success. Then it
//! settles into the conversation as the record. The motion shows the recorded dice and
//! nothing else, and Space shows the result at once. A roll the reader was away from,
//! scrolled elsewhere or with the window closed, is shown settled. A failure is told apart
//! from a success by its words and its mark, a cross where a success has a tick, and is
//! stamped without the flash.
//!
//! The dice are VectorCraft's drawings of a die turning to rest on each face
//! (`gen_dice.py --every-face`), packed into one sheet a face by `window/art/build.py`.

use crate::composer::Named;
use crate::draw::{Drawing, Viewport, named};
use crate::faces::{NAMES, SPOKEN, Set, TABLE};
use crate::reading::{Entry, Reading};
use crate::shown::{Rolled, Shown, State, Who, first_name, kind_name};
use crate::table::Table;
use crate::theme::{DARK, tray};
use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::ui_widgets::{Activate, Button as Pressable};
use bevy::window::RequestRedraw;
use campaign_table::Kind;
use campaign_table::beats::{Attempted, both_parts};
use campaign_table::check::Difficulty;
use serde_json::{Value, json};
use std::time::Duration;

/// The tray's controls, as an agent at the window's seat names them.
pub const ROLL: &str = "tray:roll";
pub const WITHDRAW: &str = "tray:withdraw";

/// How far the open tray reaches past each side of the stream's measure, as a share of it:
/// the studies' tray is 1,800 wide over a stream of 1,380.
pub const REACH: f32 = 0.15;

/// The tray's art: a sheet of each face's dice, the shadow under a die, the stamps of a
/// success and a failure, and the flash behind a success.
pub struct Art {
    faces: [Handle<Image>; 6],
    shadow: Handle<Image>,
    success: Handle<Image>,
    failure: Handle<Image>,
    flash: Handle<Image>,
}

macro_rules! art {
    ($images:expr, $name:literal) => {
        crate::draw::add(
            $images,
            include_bytes!(concat!("../art/", $name, ".png")),
            $name,
        )
    };
}

impl Art {
    pub(crate) fn add(images: &mut Assets<Image>) -> Self {
        Self {
            faces: [
                art!(images, "dice/face-1"),
                art!(images, "dice/face-2"),
                art!(images, "dice/face-3"),
                art!(images, "dice/face-4"),
                art!(images, "dice/face-5"),
                art!(images, "dice/face-6"),
            ],
            shadow: art!(images, "dice/shadow"),
            success: art!(images, "stamp-success"),
            failure: art!(images, "stamp-failure"),
            flash: art!(images, "flash"),
        }
    }

    fn sheet(&self, face: u8) -> Handle<Image> {
        self.faces[usize::from(face.clamp(1, 6) - 1)].clone()
    }
}

/// The dice's sheets, as `window/art/build.py` packs them: cells of 128 pixels, eight
/// across, holding die A's 28 poses turning to rest on the sheet's face, then die B's 36.
/// The last pose of each is the die at rest. A cell holds the middle 96 of a pose's 120,
/// and the die at rest fills 54 of them, face on.
const CELL: f32 = 128.0;
const COLUMNS: usize = 8;
const POSES: [usize; 2] = [28, 36];
const FACE_IN_CELL: f32 = 54.0 / 96.0;

/// The cell of die `die`'s pose `pose`, counted from 0, in its face's sheet.
fn cell(die: usize, pose: usize) -> Rect {
    let index = if die == 0 { pose } else { POSES[0] + pose };
    let corner = Vec2::new((index % COLUMNS) as f32, (index / COLUMNS) as f32) * CELL;
    Rect::from_corners(corner, corner + Vec2::splat(CELL))
}

/// The face of die `die` at rest, cut to the die.
fn at_rest(die: usize) -> Rect {
    let cell = cell(die, POSES[die] - 1);
    cell.inflate(-CELL * (1.0 - FACE_IN_CELL) / 2.0)
}

/// The two dice that lie on the felt while the tray waits for the choice: the poses the
/// study's waiting tray draws (die A turning to 5, its sixth pose; die B turning to 4, its
/// ninth), the same before every check, since nothing is rolled yet.
const WAITING: [(u8, usize); 2] = [(5, 5), (4, 8)];

/// The motion, in seconds after the record arrived, as the studies stage it from the press
/// (`build/build_motion_g.py`): the stakes alone, then each die thrown, from when and for
/// how long, the second landing about half a second after the first; then the total, the
/// result stamped, and the tray settling into the record.
const THROWN: [(f32, f32); 2] = [(0.6, 1.4), (0.75, 1.8)];
const TOTAL: f32 = 2.8;
const STAMP: f32 = 3.2;
const SETTLING: f32 = 4.5;
const SETTLED: f32 = 4.8;
/// The dice turn through their poses at the studies' twenty a second.
const POSE_RATE: f32 = 20.0;
/// How long the flash behind a success lasts, and the jolt of the stamp, in thirtieths of
/// a second, in logical pixels.
const FLASH: f32 = 0.55;
const JOLT: [f32; 6] = [0.0, 3.8, -2.5, 1.7, -0.8, 0.0];

/// Where each die is thrown from and lands, and how far its path bends, as shares of the
/// felt's width and height; where the total and the stamp stand.
const FROM: [Vec2; 2] = [Vec2::new(0.04, 0.16), Vec2::new(0.02, 0.84)];
const TO: [Vec2; 2] = [Vec2::new(0.50, 0.44), Vec2::new(0.29, 0.60)];
const BEND: [f32; 2] = [-0.06, 0.06];
const TOTAL_AT: Vec2 = Vec2::new(0.75, 0.46);
const STAMP_AT: Vec2 = Vec2::new(0.75, 0.84);
/// Where the waiting dice lie.
const LYING: [Vec2; 2] = [Vec2::new(0.37, 0.30), Vec2::new(0.57, 0.36)];

/// The size of a die on the felt, face on, and in the record; the felt's least height.
const DIE: f32 = 50.0;
const RECORD_DIE: f32 = 26.0;
const FELT: f32 = 168.0;

/// The parts of the motion, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Motion {
    Stakes,
    Dice,
    Total,
    Result,
    Settling,
}

impl Motion {
    /// The part at `seconds` after the record arrived, none once the tray has settled.
    fn at(seconds: f32) -> Option<Self> {
        Some(match seconds {
            s if s < THROWN[0].0 => Self::Stakes,
            s if s < TOTAL => Self::Dice,
            s if s < STAMP => Self::Total,
            s if s < SETTLING => Self::Result,
            s if s < SETTLED => Self::Settling,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Stakes => "stakes",
            Self::Dice => "dice",
            Self::Total => "total",
            Self::Result => "result",
            Self::Settling => "settling",
        }
    }
}

/// A check the seat's history holds, with what came of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Called {
    /// The entries of the check, of its roll and of the withdrawal of its attempt.
    pub check: usize,
    pub roll: Option<usize>,
    pub withdrawal: Option<usize>,
    pub beat: u64,
    /// The PC who rolls, and whom the window shows them as.
    pub rolls: String,
    pub who: Who,
    /// Whether the PC is the window's own.
    pub yours: bool,
    pub attempt: String,
    pub difficulty: Difficulty,
    pub needs: u8,
    pub risk: String,
    pub rolled: Option<Rolled>,
    /// Whether the roll was told to the window's PC and the GM alone: a table from before that
    /// was so told everyone.
    pub between: bool,
    /// Whether the table waits for the window's PC to roll or to withdraw: never at a
    /// companion's check.
    pub waiting: bool,
}

/// Every check the seat's history holds, in order.
pub fn called(shown: &Shown) -> Vec<Called> {
    let Some(view) = shown.view() else {
        return Vec::new();
    };
    let history = &view.history;
    let mut called = Vec::new();
    for (index, entry) in history.iter().enumerate() {
        let (Kind::Check, Some(check), Some(rolls), Some(beat)) =
            (entry.kind, &entry.check, &entry.resolves, entry.beat)
        else {
            continue;
        };
        let by = |kind: Kind, at: &&campaign_table::Entry| {
            at.kind == kind && at.beat == Some(beat) && at.speaker.as_deref() == Some(rolls)
        };
        let part = |kind: Kind| {
            let told = history[..index].iter().rev().find(|at| by(kind, at));
            told.map(|at| at.text.as_str())
        };
        let attempt = both_parts(part(Kind::Attempt), part(Kind::Hidden));
        let later = || history.iter().enumerate().skip(index + 1);
        let roll = later()
            .find(|(_, at)| {
                at.kind == Kind::Roll
                    && at.beat == Some(beat)
                    && at.resolves.as_ref() == Some(rolls)
            })
            .map(|(at, _)| at);
        let withdrawal = later()
            .find(|(_, at)| by(Kind::Withdrawal, at))
            .map(|(at, _)| at);
        let rolled = roll.and_then(|at| {
            let check = history[at].check.as_ref()?;
            let roll = check.roll.as_ref()?;
            Some(Rolled {
                dice: roll.dice,
                total: roll.total,
                needs: check.needs,
                success: roll.success,
            })
        });
        let yours = *rolls == view.pc;
        let waiting = yours
            && roll.is_none()
            && withdrawal.is_none()
            && view
                .beat
                .as_ref()
                .and_then(|shown| shown.players())
                .filter(|shown| shown.number == Some(beat))
                .and_then(|shown| shown.attempt.as_ref())
                .is_some_and(Attempted::awaits_roll);
        called.push(Called {
            check: index,
            roll,
            withdrawal,
            beat,
            who: shown.whose(rolls),
            yours,
            rolls: rolls.clone(),
            attempt,
            difficulty: check.difficulty,
            needs: check.needs,
            risk: check.risk.clone(),
            rolled,
            between: yours && roll.is_some_and(|at| history[at].to.is_some()),
            waiting,
        });
    }
    called
}

/// The choice at a check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Roll,
    Withdraw,
}

impl Choice {
    fn label(self) -> &'static str {
        match self {
            Self::Roll => "Roll the dice",
            Self::Withdraw => "Withdraw",
        }
    }

    /// The request a seat's tool sends for it in `beat`, keyed the same way, so the table
    /// takes a repeat as the same choice and returns the same dice.
    pub fn request(self, beat: u64) -> Value {
        let op = match self {
            Self::Roll => "roll_dice",
            Self::Withdraw => "withdraw_attempt",
        };
        let arguments = json!({"beat": beat});
        json!({"op": op, "key": format!("{op}/{arguments}"), "beat": beat})
    }
}

/// The dice tray's state: the roll in motion, and the choice the window sent.
#[derive(Resource, Default)]
pub struct Rolling {
    /// How many entries of the seat's history the window has taken, once its first view
    /// has come.
    taken: Option<usize>,
    /// The roll in motion: its check's entry and when its record arrived.
    motion: Option<Moving>,
    /// The checks whose rolls the window played in motion.
    played: Vec<usize>,
    /// The choice the window sent at the check it names, until the view shows it made.
    choosing: Option<Choosing>,
    /// The check whose choice the table refused, and its words for why.
    refusal: Option<(usize, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Moving {
    check: usize,
    began: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Choosing {
    check: usize,
    choice: Choice,
}

impl Rolling {
    pub fn add(app: &mut App) {
        app.insert_resource(Self::default()).add_observer(pressed);
    }

    /// Whether a roll is in motion.
    pub fn moving(&self) -> bool {
        self.motion.is_some()
    }

    /// Whether the window waits for the table to take the choice it sent, or for its view
    /// to show it made.
    pub fn choosing(&self) -> bool {
        self.choosing.is_some()
    }

    /// What the table answered to the choice the window sent: the view shows a choice the
    /// table took, and the tray shows why it refused one.
    pub fn answered(&mut self, answer: Result<String, String>) {
        if let Err(reason) = answer
            && let Some(choosing) = self.choosing.take()
        {
            self.refusal = Some((choosing.check, reason));
        }
    }

    /// Why the table refused the choice at `check`, if it did.
    fn refused(&self, check: usize) -> Option<&str> {
        self.refusal
            .as_ref()
            .filter(|(at, _)| *at == check)
            .map(|(_, reason)| reason.as_str())
    }

    /// How far into its motion the roll of `check` is, in seconds, when it is in motion.
    fn seconds(&self, check: usize, now: Duration) -> Option<f32> {
        self.motion
            .filter(|motion| motion.check == check)
            .map(|motion| now.saturating_sub(motion.began).as_secs_f32())
    }
}

/// A control of the tray, and the check it chooses at.
#[derive(Component, Clone, Copy, Debug)]
struct Press {
    choice: Choice,
    check: usize,
    beat: u64,
}

/// The tray of the check at this entry, as it stands in the stream.
#[derive(Component)]
pub struct TrayOf(pub usize);

/// A part of the tray that the motion moves.
#[derive(Component, Clone, Copy, Debug)]
pub enum Part {
    Tray,
    Die(usize),
    Shadow(usize),
    Total,
    Stamp,
    Flash,
}

/// A control of the tray was pressed: the window sends the choice, once, while the table
/// waits for it.
fn pressed(
    activate: On<Activate>,
    presses: Query<&Press>,
    mut rolling: ResMut<Rolling>,
    table: Res<Table>,
    shown: Res<Shown>,
) {
    let Ok(press) = presses.get(activate.entity) else {
        return;
    };
    let waits = shown.state() == State::Playing
        && called(&shown)
            .iter()
            .any(|check| check.check == press.check && check.waiting);
    if rolling.choosing.is_some() || !waits {
        return;
    }
    table.choose(press.choice.request(press.beat));
    rolling.choosing = Some(Choosing {
        check: press.check,
        choice: press.choice,
    });
    rolling.refusal = None;
}

/// Take the table's view: a roll whose record arrives while its tray is in view is set in
/// motion. The first view's rolls arrived while the window was closed, and a roll that
/// arrives while its tray is out of view, the reader scrolled elsewhere, is shown settled.
/// A tray drawn for the first time is in view when the stream follows the newest entry.
pub fn arrive(
    shown: Res<Shown>,
    reading: Res<Reading>,
    time: Res<Time>,
    mut rolling: ResMut<Rolling>,
    trays: Query<(&TrayOf, &ComputedNode, &UiGlobalTransform)>,
    viewport: Single<(&ComputedNode, &UiGlobalTransform), With<Viewport>>,
) {
    if !shown.is_changed() {
        return;
    }
    let Some(entries) = shown.entries() else {
        return;
    };
    let called = called(&shown);
    // The choice is made once the view shows the check no longer waiting for it.
    if let Some(choosing) = rolling.choosing
        && (shown.state() != State::Playing
            || !called
                .iter()
                .any(|check| check.check == choosing.check && check.waiting))
    {
        rolling.choosing = None;
    }
    if rolling.taken == Some(entries) {
        return;
    }
    let Some(taken) = rolling.taken.replace(entries) else {
        return;
    };
    let view = area(viewport.0, viewport.1);
    for check in &called {
        if !check.roll.is_some_and(|roll| roll >= taken) {
            continue;
        }
        let in_view = match trays.iter().find(|(tray, ..)| tray.0 == check.check) {
            Some((_, node, transform)) => {
                let tray = area(node, transform);
                tray.max.y > view.min.y + 0.5 && tray.min.y < view.max.y - 0.5
            }
            None => reading.follows(),
        };
        if in_view {
            rolling.motion = Some(Moving {
                check: check.check,
                began: time.elapsed(),
            });
            rolling.played.push(check.check);
        }
    }
}

/// Where a node stands, in logical pixels.
fn area(node: &ComputedNode, transform: &UiGlobalTransform) -> Rect {
    let scale = node.inverse_scale_factor();
    Rect::from_center_size(transform.translation * scale, node.size() * scale)
}

/// End the motion once it has run, or at once when the owner presses Space, unless Space
/// is typing in a field.
pub fn progress(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    fields: Query<(), With<EditableText>>,
    mut rolling: ResMut<Rolling>,
) {
    let Some(motion) = rolling.motion else {
        return;
    };
    let typing = focus.get().is_some_and(|entity| fields.contains(entity));
    let seconds = time.elapsed().saturating_sub(motion.began).as_secs_f32();
    if (keys.just_pressed(KeyCode::Space) && !typing) || seconds >= SETTLED {
        rolling.motion = None;
    }
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powf(2.2)
}

/// Overshooting, then settling back.
fn back(t: f32) -> f32 {
    let t = t - 1.0;
    let k = 1.9;
    1.0 + t * t * ((k + 1.0) * t + k)
}

/// How high a thrown die is off the felt, from 0 to 1, through its flight: one throw and
/// two smaller bounces.
fn hop(t: f32) -> f32 {
    if t < 0.45 {
        1.0 - (t / 0.45).powi(2)
    } else if t < 0.75 {
        let u = (t - 0.45) / 0.30;
        0.34 * 4.0 * u * (1.0 - u)
    } else if t < 0.92 {
        let u = (t - 0.75) / 0.17;
        0.11 * 4.0 * u * (1.0 - u)
    } else {
        0.0
    }
}

/// Where die `die` is, `seconds` into the motion: none before it is thrown; its pose, its
/// place on the felt, how high it is, and whether it has landed.
struct Thrown {
    pose: usize,
    at: Vec2,
    height: f32,
    landed: bool,
}

fn thrown(die: usize, seconds: f32) -> Option<Thrown> {
    let (start, flight) = THROWN[die];
    if seconds < start {
        return None;
    }
    let u = ((seconds - start) / flight).min(1.0);
    let k = ease_out(u);
    let bend = BEND[die] * (std::f32::consts::PI * k).sin();
    let at = FROM[die] + (TO[die] - FROM[die]) * k + Vec2::new(0.0, bend);
    Some(Thrown {
        pose: (((seconds - start) * POSE_RATE) as usize).min(POSES[die] - 1),
        at,
        height: hop(u),
        landed: u >= 1.0,
    })
}

/// Move the parts of the tray in motion, and keep the window drawing while it moves.
#[allow(clippy::type_complexity)] // A Bevy query of the parts the motion moves.
pub fn animate(
    time: Res<Time>,
    rolling: Res<Rolling>,
    shown: Res<Shown>,
    look: Res<crate::look::Look>,
    mut parts: Query<(
        &Part,
        &mut Node,
        &mut UiTransform,
        &mut Visibility,
        Option<&mut ImageNode>,
    )>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let Some(motion) = rolling.motion else {
        return;
    };
    redraw.write(RequestRedraw);
    let seconds = time.elapsed().saturating_sub(motion.began).as_secs_f32();
    let Some(rolled) = called(&shown)
        .into_iter()
        .find(|check| check.check == motion.check)
        .and_then(|check| check.rolled)
    else {
        return;
    };
    let scale = look.scale();
    let shown = |visibility: &mut Visibility, show: bool| {
        let wanted = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != wanted {
            *visibility = wanted;
        }
    };
    for (part, mut node, mut transform, mut visibility, image) in &mut parts {
        match *part {
            Part::Tray => {
                let jolt = ((seconds - STAMP) * 30.0).floor();
                let lift = if (0.0..JOLT.len() as f32).contains(&jolt) {
                    JOLT[jolt as usize] * scale
                } else {
                    0.0
                };
                let shrink = if seconds >= SETTLING {
                    1.0 - 0.04 * ((seconds - SETTLING) / (SETTLED - SETTLING)).min(1.0)
                } else {
                    1.0
                };
                transform.translation = Val2::px(0.0, lift);
                transform.scale = Vec2::splat(shrink);
            }
            Part::Die(die) | Part::Shadow(die) => {
                let Some(flying) = thrown(die, seconds) else {
                    shown(&mut visibility, false);
                    continue;
                };
                shown(&mut visibility, true);
                node.left = percent(flying.at.x * 100.0);
                node.top = percent(flying.at.y * 100.0);
                if let Part::Die(_) = part {
                    transform.scale = Vec2::splat(1.0 + 0.42 * flying.height);
                    if let Some(mut image) = image {
                        let rect = Some(cell(die, flying.pose));
                        if image.rect != rect {
                            image.rect = rect;
                        }
                    }
                } else {
                    // The shadow stays on the felt, falling further from a die in the air.
                    let away = DIE * scale / 216.0;
                    transform.translation = Val2::px(
                        away * (20.0 + 120.0 * flying.height),
                        away * (26.0 + 150.0 * flying.height),
                    );
                    transform.scale = Vec2::splat(1.0 + 0.12 * flying.height);
                    if let Some(mut image) = image {
                        image.color = Color::srgba(1.0, 1.0, 1.0, 0.62 - 0.34 * flying.height);
                    }
                }
            }
            Part::Total => {
                shown(&mut visibility, seconds >= TOTAL);
                let u = ((seconds - TOTAL) / 0.3).clamp(0.0, 1.0);
                transform.scale = Vec2::splat(1.7 + (1.0 - 1.7) * back(u));
            }
            Part::Stamp => {
                shown(&mut visibility, seconds >= STAMP);
                let u = ease_out(((seconds - STAMP) / 0.2).clamp(0.0, 1.0));
                transform.scale = Vec2::splat(2.3 + (1.0 - 2.3) * u);
                transform.rotation = Rot2::degrees(-9.0 + 6.0 * u);
            }
            Part::Flash => {
                let lit = rolled.success && (STAMP..STAMP + FLASH).contains(&seconds);
                shown(&mut visibility, lit);
                let u = ease_out(((seconds - STAMP) / FLASH).clamp(0.0, 1.0));
                transform.scale = Vec2::splat(0.45 + 0.55 * u);
                transform.rotation = Rot2::degrees(30.0 * u);
                if let Some(mut image) = image {
                    image.color = Color::srgba(1.0, 1.0, 1.0, 0.7 * (1.0 - u));
                }
            }
        }
    }
}

/// The words and mark of a roll's result.
fn result(success: bool) -> (&'static str, &'static str) {
    if success {
        ("Success", "a tick in a double ring")
    } else {
        ("Failure", "a cross in a double ring")
    }
}

/// Each check's tray in the window's report, on its check's entry: who rolls, the stakes,
/// where it stands, its controls, and what it shows now of the roll: the part of the motion,
/// each die thrown, turning or landed on its face, the total and the result; and whether the
/// window played its roll in motion. While the tray waits, no die shows a result.
pub fn report(world: &World, report: &mut Value) {
    let shown = world.resource::<Shown>();
    let rolling = world.resource::<Rolling>();
    let now = world.resource::<Time>().elapsed();
    let playing = shown.state() == State::Playing;
    let Some(stream) = report["stream"].as_array_mut() else {
        return;
    };
    for check in called(shown) {
        let Some(item) = stream.get_mut(check.check) else {
            continue;
        };
        debug_assert_eq!(item["kind"], kind_name(Kind::Check));
        let seconds = rolling.seconds(check.check, now);
        let motion = seconds.and_then(Motion::at);
        let (dice, total, result_shown) = match (check.rolled, seconds) {
            (None, _) => (Value::Null, Value::Null, Value::Null),
            (Some(rolled), Some(seconds)) => {
                let dice: Vec<Value> = (0..2)
                    .map(|die| match thrown(die, seconds) {
                        None => Value::Null,
                        Some(flying) if flying.landed => json!({"face": rolled.dice[die]}),
                        Some(_) => json!({"turning": true}),
                    })
                    .collect();
                let total = (seconds >= TOTAL).then_some(rolled.total);
                let stamped = (seconds >= STAMP).then(|| result_value(rolled.success));
                (json!(dice), json!(total), json!(stamped))
            }
            (Some(rolled), None) => (
                json!([{"face": rolled.dice[0]}, {"face": rolled.dice[1]}]),
                json!(rolled.total),
                result_value(rolled.success),
            ),
        };
        let choosing = rolling
            .choosing
            .filter(|choosing| choosing.check == check.check);
        let controls: Vec<&str> = if check.waiting && playing && choosing.is_none() {
            vec![Choice::Roll.label(), Choice::Withdraw.label()]
        } else {
            Vec::new()
        };
        item["tray"] = json!({
            "rolls": check.rolls,
            "yours": check.yours,
            "attempt": check.attempt,
            "difficulty": difficulty(check.difficulty),
            "needs": check.needs,
            "risk": check.risk,
            "state": state(&check),
            "controls": controls,
            "note": note(&check, choosing, playing),
            "refusal": rolling.refused(check.check),
            "motion": motion.map(Motion::name),
            "played": rolling.played.contains(&check.check),
            "dice": dice,
            "total": total,
            "result": result_shown,
        });
    }
}

fn result_value(success: bool) -> Value {
    let (words, mark) = result(success);
    json!({"words": words, "mark": mark, "flash": success})
}

fn state(check: &Called) -> &'static str {
    if check.rolled.is_some() {
        "rolled"
    } else if check.withdrawal.is_some() {
        "withdrawn"
    } else if check.waiting {
        "waiting"
    } else {
        "not rolled"
    }
}

fn difficulty(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Likely => "Likely",
        Difficulty::Uncertain => "Uncertain",
        Difficulty::Unlikely => "Unlikely",
    }
}

/// Who sees the owner's own roll.
pub(crate) const ONLY_YOU_SEE: &str = "Only you and the GM see this roll";

/// What the record of a roll says of it: who sees it, or, for one that a table from before told
/// everyone, that the dice were recorded first.
fn told(check: &Called) -> &'static str {
    if check.between {
        ONLY_YOU_SEE
    } else {
        "Rolled before anyone saw it"
    }
}

/// The tray's line about the choice: where it stands.
fn note(check: &Called, choosing: Option<Choosing>, playing: bool) -> String {
    if let Some(choosing) = choosing {
        return match choosing.choice {
            Choice::Roll => "The table is rolling the dice.".to_owned(),
            Choice::Withdraw => "Your withdrawal is on its way to the table.".to_owned(),
        };
    }
    if check.rolled.is_some() {
        format!("{}.", told(check))
    } else if check.withdrawal.is_some() {
        format!(
            "{} withdrew the attempt. Nothing was rolled.",
            first_name(&check.rolls)
        )
    } else if check.waiting && playing {
        "Nothing is rolled until you choose.".to_owned()
    } else {
        "Nothing was rolled.".to_owned()
    }
}

/// The faces' sizes and weights in the tray.
const WHO: Set = Set::new(NAMES, 14.5, 600);
const CAPS: Set = Set::new(TABLE, 10.0, 700);
const ATTEMPT: Set = Set::new(SPOKEN, 16.5, 400).italic();
const STAKES: Set = Set::new(TABLE, 12.0, 400);
const CAPTION: Set = Set::new(TABLE, 10.5, 400);
const BUTTON: Set = Set::new(NAMES, 15.0, 600);
const WITHDRAW_SET: Set = Set::new(TABLE, 12.0, 700);
const BIG_TOTAL: Set = Set::new(NAMES, 44.0, 700);
const PILL: Set = Set::new(TABLE, 11.5, 700);
const RECORD_ATTEMPT: Set = Set::new(SPOKEN, 15.0, 400).italic();
const RECORD_TOTAL: Set = Set::new(NAMES, 26.0, 700);

impl Drawing<'_> {
    /// Words in the tray in capitals, spaced as the stream's labels are.
    fn tray_caps(&self, parent: &mut ChildSpawnerCommands, set: Set, colour: Color, words: &str) {
        self.text(parent, set, colour, &words.to_uppercase());
    }

    /// The check's tray: open while it waits for the choice and while its roll is in
    /// motion, else the record it settles into.
    pub(crate) fn tray(
        &self,
        stream: &mut ChildSpawnerCommands,
        check: &Called,
        rolling: &Rolling,
        reach: f32,
    ) {
        let moving = rolling
            .motion
            .is_some_and(|motion| motion.check == check.check);
        if check.waiting || moving {
            self.open_tray(stream, check, rolling, reach, moving);
        } else {
            self.record(stream, check);
        }
    }

    /// Who rolls, what the check is called on, how hard it is and what is at risk.
    fn stakes(&self, parent: &mut ChildSpawnerCommands, check: &Called, attempt: Set) {
        parent
            .spawn(Node {
                align_items: AlignItems::Center,
                column_gap: self.px(7.0),
                flex_wrap: FlexWrap::Wrap,
                ..default()
            })
            .with_children(|who| {
                self.image(who, self.marks.token(check.who), 16.0);
                // The tray is the same in both themes: the names keep their dark colours.
                self.text(who, WHO, named(&DARK, check.who), &check.rolls);
                self.tray_caps(who, CAPS, tray::LABEL, "Check \u{b7} called by the GM");
            });
        if !check.attempt.is_empty() {
            self.text(parent, attempt, tray::INK, &check.attempt);
        }
        self.text(
            parent,
            STAKES,
            tray::TEXT,
            &format!(
                "{}: needs {} or more on two dice.",
                difficulty(check.difficulty),
                check.needs
            ),
        );
        self.text(
            parent,
            STAKES,
            tray::INK,
            &format!("At risk: {}", check.risk),
        );
    }

    fn open_tray(
        &self,
        stream: &mut ChildSpawnerCommands,
        check: &Called,
        rolling: &Rolling,
        reach: f32,
        moving: bool,
    ) {
        let choosing = rolling
            .choosing
            .filter(|choosing| choosing.check == check.check);
        let mut tray = stream.spawn((
            TrayOf(check.check),
            Entry(check.check),
            Node {
                column_gap: self.px(12.0),
                padding: UiRect::all(self.px(12.0)),
                margin: UiRect {
                    left: px(-reach),
                    right: px(-reach),
                    top: self.px(4.0),
                    ..default()
                },
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(self.px(12.0)),
                ..default()
            },
            BackgroundColor(tray::FILL),
            BorderColor::all(tray::OUTLINE),
            UiTransform::default(),
            TabGroup::default(),
        ));
        if moving {
            tray.insert(Part::Tray);
        }
        tray.with_children(|tray| {
            tray.spawn(Node {
                width: percent(36),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: self.px(10.0),
                ..default()
            })
            .with_children(|side| {
                side.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: self.px(4.0),
                    ..default()
                })
                .with_children(|stakes| self.stakes(stakes, check, ATTEMPT));
                side.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: self.px(2.0),
                    ..default()
                })
                .with_children(|captions| {
                    let (first, second) = if moving {
                        (
                            "Rolled and recorded before anyone saw it.".to_owned(),
                            Some("Space shows the result at once.".to_owned()),
                        )
                    } else {
                        let second = if let Some(refusal) = rolling.refused(check.check) {
                            Some(refusal.to_owned())
                        } else if choosing.is_none() {
                            Some(
                                "If you withdraw, your words stand and the attempt is not made."
                                    .to_owned(),
                            )
                        } else {
                            None
                        };
                        (note(check, choosing, true), second)
                    };
                    self.text(captions, CAPTION, tray::TEXT, &first);
                    if let Some(second) = second {
                        self.text(captions, CAPTION, tray::LABEL, &second);
                    }
                });
            });
            let mut felt = tray.spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_height: self.px(FELT),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(self.px(10.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(tray::DEEP),
                BorderColor::all(tray::EDGE),
            ));
            if let Some(roll) = check.roll.filter(|_| moving) {
                felt.insert(Entry(roll));
            }
            felt.with_children(|felt| {
                felt.spawn(Node {
                    position_type: PositionType::Absolute,
                    top: self.px(12.0),
                    right: self.px(16.0),
                    ..default()
                })
                .with_children(|need| {
                    let needs = format!("Needs {} or more", check.needs);
                    self.tray_caps(need, CAPS.scaled(1.15), tray::LABEL, &needs);
                });
                match (moving, check.rolled) {
                    (true, Some(rolled)) => self.thrown(felt, rolled),
                    // Only the owner's own check waits here: see `called`.
                    _ => self.waiting(felt, check, choosing.is_none()),
                }
            });
        });
    }

    /// A picture of `rect` of `image`, `size` logical pixels square, centred where its node
    /// is placed.
    fn placed(&self, image: Handle<Image>, rect: Option<Rect>, size: f32, at: Vec2) -> impl Bundle {
        let size = size * self.scale;
        (
            ImageNode {
                image,
                rect,
                ..default()
            },
            Node {
                position_type: PositionType::Absolute,
                left: percent(at.x * 100.0),
                top: percent(at.y * 100.0),
                width: px(size),
                height: px(size),
                margin: UiRect {
                    left: px(-size / 2.0),
                    top: px(-size / 2.0),
                    ..default()
                },
                ..default()
            },
            UiTransform::default(),
            Pickable::IGNORE,
        )
    }

    /// The waiting felt: two dice lying on it, as before every check, and the owner's
    /// choices.
    fn waiting(&self, felt: &mut ChildSpawnerCommands, check: &Called, can_choose: bool) {
        let art = &self.dice.tray;
        let size = DIE / FACE_IN_CELL;
        for (die, (face, pose)) in WAITING.into_iter().enumerate() {
            // Each die's shadow, dim and a little below it, as the study lays them.
            felt.spawn(self.placed(art.shadow.clone(), None, size, LYING[die]))
                .insert((
                    UiTransform {
                        translation: Val2::px(5.0 * self.scale, 7.0 * self.scale),
                        ..default()
                    },
                    ImageNode {
                        image: art.shadow.clone(),
                        color: Color::srgba(1.0, 1.0, 1.0, 0.3),
                        ..default()
                    },
                ));
            felt.spawn(self.placed(art.sheet(face), Some(cell(die, pose)), size, LYING[die]));
        }
        if !can_choose {
            return;
        }
        felt.spawn(Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            bottom: self.px(14.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: self.px(14.0),
            ..default()
        })
        .with_children(|choices| {
            for (index, choice) in [Choice::Roll, Choice::Withdraw].into_iter().enumerate() {
                let (name, set, ink, fill, edge) = match choice {
                    Choice::Roll => (ROLL, BUTTON, tray::DEEP, tray::INK, tray::INK),
                    Choice::Withdraw => (
                        WITHDRAW,
                        WITHDRAW_SET,
                        tray::LABEL,
                        Color::NONE,
                        tray::LABEL,
                    ),
                };
                choices
                    .spawn((
                        Named(name.to_owned()),
                        Press {
                            choice,
                            check: check.check,
                            beat: check.beat,
                        },
                        Pressable,
                        TabIndex(index as i32),
                        Node {
                            padding: UiRect::axes(self.px(20.0), self.px(7.0)),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(self.px(9.0)),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(fill),
                        BorderColor::all(edge),
                    ))
                    .with_children(|button| {
                        self.text_with(button, set, ink, choice.label(), Justify::Center, 1.3)
                            .insert(Pickable::IGNORE);
                    });
            }
        });
    }

    /// The felt in motion: the dice, their shadows, the flash, the total and the stamp, which
    /// `animate` moves.
    fn thrown(&self, felt: &mut ChildSpawnerCommands, rolled: Rolled) {
        let art = &self.dice.tray;
        let size = DIE / FACE_IN_CELL;
        // The flash stays inside the felt, behind the total and the dice.
        felt.spawn((
            Part::Flash,
            Visibility::Hidden,
            self.placed(art.flash.clone(), None, FELT * 1.15, TOTAL_AT),
        ));
        for (die, from) in FROM.into_iter().enumerate() {
            felt.spawn((
                Part::Shadow(die),
                Visibility::Hidden,
                self.placed(art.shadow.clone(), None, size, from),
            ));
        }
        for (die, (face, from)) in rolled.dice.into_iter().zip(FROM).enumerate() {
            felt.spawn((
                Part::Die(die),
                Visibility::Hidden,
                self.placed(art.sheet(face), Some(cell(die, 0)), size, from),
            ));
        }
        felt.spawn((
            Part::Total,
            Visibility::Hidden,
            UiTransform::default(),
            Node {
                position_type: PositionType::Absolute,
                left: percent(TOTAL_AT.x * 100.0),
                top: percent(TOTAL_AT.y * 100.0),
                width: self.px(80.0),
                height: self.px(60.0),
                margin: UiRect {
                    left: self.px(-40.0),
                    top: self.px(-30.0),
                    ..default()
                },
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|total| {
            self.text_with(
                total,
                BIG_TOTAL,
                tray::INK,
                &rolled.total.to_string(),
                Justify::Center,
                1.0,
            );
        });
        felt.spawn((
            Part::Stamp,
            Visibility::Hidden,
            UiTransform::default(),
            Node {
                position_type: PositionType::Absolute,
                left: percent(STAMP_AT.x * 100.0),
                top: percent(STAMP_AT.y * 100.0),
                width: self.px(124.0),
                height: self.px(30.0),
                margin: UiRect {
                    left: self.px(-62.0),
                    top: self.px(-15.0),
                    ..default()
                },
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|stamp| self.pill(stamp, rolled.success, PILL, 15.0));
    }

    /// The result's pill: its stamp and its words, on its colour.
    fn pill(&self, parent: &mut ChildSpawnerCommands, success: bool, set: Set, mark: f32) {
        let (words, _) = result(success);
        let (fill, stamp) = if success {
            (tray::SUCCESS, self.dice.tray.success.clone())
        } else {
            (tray::FAILURE, self.dice.tray.failure.clone())
        };
        parent
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(5.0),
                    padding: UiRect::axes(self.px(9.0), self.px(3.0)),
                    border_radius: BorderRadius::all(self.px(12.0)),
                    ..default()
                },
                BackgroundColor(fill),
            ))
            .with_children(|pill| {
                pill.spawn((
                    ImageNode::new(stamp).with_color(tray::FILL),
                    Node {
                        width: self.px(mark),
                        height: self.px(mark),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
                self.tray_caps(pill, set, tray::FILL, words);
            });
    }

    /// The record a check settles into: the stakes, and the recorded dice, their total and
    /// the result; or that its attempt was withdrawn and nothing was rolled.
    fn record(&self, stream: &mut ChildSpawnerCommands, check: &Called) {
        stream
            .spawn((
                TrayOf(check.check),
                Entry(check.check),
                Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(16.0),
                    padding: UiRect::axes(self.px(14.0), self.px(10.0)),
                    margin: UiRect::top(self.px(4.0)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(self.px(8.0)),
                    ..default()
                },
                BackgroundColor(tray::FILL),
                BorderColor::all(tray::EDGE),
            ))
            .with_children(|record| {
                record
                    .spawn(Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_width: px(0),
                        flex_direction: FlexDirection::Column,
                        row_gap: self.px(3.0),
                        ..default()
                    })
                    .with_children(|what| self.stakes(what, check, RECORD_ATTEMPT));
                let mut outcome = record.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(10.0),
                    flex_shrink: 0.0,
                    ..default()
                });
                if let Some(roll) = check.roll {
                    outcome.insert(Entry(roll));
                }
                outcome.with_children(|outcome| match check.rolled {
                    Some(rolled) => {
                        for (die, face) in rolled.dice.into_iter().enumerate() {
                            outcome.spawn((
                                ImageNode {
                                    image: self.dice.tray.sheet(face),
                                    rect: Some(at_rest(die)),
                                    ..default()
                                },
                                Node {
                                    width: self.px(RECORD_DIE),
                                    height: self.px(RECORD_DIE),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                            ));
                        }
                        self.text(outcome, RECORD_TOTAL, tray::INK, &rolled.total.to_string());
                        outcome
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::FlexStart,
                                row_gap: self.px(3.0),
                                ..default()
                            })
                            .with_children(|result| {
                                self.pill(result, rolled.success, CAPS, 12.0);
                                // The studies break the longer words into two lines.
                                let told = told(check).replace(" the GM", " the\nGM");
                                self.text(result, CAPTION, tray::TEXT, &told);
                            });
                    }
                    None => {
                        outcome
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::FlexEnd,
                                row_gap: self.px(2.0),
                                ..default()
                            })
                            .with_children(|withdrawn| {
                                let words = if check.withdrawal.is_some() {
                                    "Withdrawn"
                                } else {
                                    "Not rolled"
                                };
                                self.tray_caps(withdrawn, CAPS, tray::LABEL, words);
                                self.text(withdrawn, CAPTION, tray::TEXT, "Nothing was rolled.");
                            });
                    }
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::Heard;

    /// The tray in the window's report of a scene where the GM called a check on Garrow's
    /// attempt and he rolled `dice`, needing 8.
    fn tray_of_a_roll(dice: [u8; 2], success: bool) -> Value {
        tray_in(rolled(checked(), dice, success))
    }

    /// Ilse's view of a scene where the GM called a check on Garrow's attempt, which waits
    /// for him, at a table that told everyone present of it, as a table before #207 did.
    fn checked() -> Value {
        json!({
            "scene": "The Night at Sallow Mill",
            "pc": "Ilse Varrow",
            "gm": false,
            "hearers": ["Garrow Teague", "Maren Esk", "the GM"],
            "history": [
                {"speaker": "Garrow Teague", "text": "Puts his shoulder to the barred door.",
                 "kind": "attempt", "beat": 1},
                {"speaker": null, "text": "The bar splits loudly.", "kind": "check", "beat": 1,
                 "resolves": "Garrow Teague",
                 "check": {"difficulty": "uncertain", "needs": 8, "risk": "The bar splits loudly."}},
            ],
            "pending": null,
            "ended": false,
            "notes": [],
            "beat": {"number": 1, "party": [
                {"name": "Ilse Varrow", "said": true}, {"name": "Garrow Teague", "said": true}]},
        })
    }

    /// The record of a roll on the check of [`checked`], which joins its history.
    fn rolled(mut view: Value, dice: [u8; 2], success: bool) -> Value {
        let roll = json!({"speaker": "Garrow Teague", "text": "", "kind": "roll", "beat": 1,
            "resolves": "Garrow Teague",
            "check": {"difficulty": "uncertain", "needs": 8, "risk": "The bar splits loudly.",
                      "roll": {"dice": dice, "total": dice[0] + dice[1], "success": success}}});
        view["history"].as_array_mut().unwrap().push(roll);
        view
    }

    /// `view` with the check on the attempt of the window's own PC.
    fn own(view: &Value) -> Value {
        let own = view.to_string().replace("Garrow Teague", "Ilse Varrow");
        let mut own: Value = serde_json::from_str(&own).unwrap();
        own["beat"] = json!({"number": 1, "party": [{"name": "Ilse Varrow", "said": true}],
            "attempt": {"by": "Ilse Varrow", "attempt": "Puts his shoulder to the barred door.",
                "resolved": false, "check": own["history"][1]["check"]}});
        own
    }

    /// Whether the window plays the owner's own roll when its record arrives while the check's
    /// tray is drawn `top` below the top of a view 100 high.
    fn plays_with_the_tray_at(top: f32) -> bool {
        use bevy::ecs::system::RunSystemOnce as _;
        let node = |height: f32, top: f32| {
            let size = Vec2::new(100.0, height);
            let node = ComputedNode {
                size,
                ..ComputedNode::default()
            };
            let centre = Vec2::new(0.0, top + height / 2.0);
            (node, UiGlobalTransform::from_translation(centre))
        };
        let mut world = World::new();
        world.insert_resource(Rolling::default());
        world.insert_resource(Reading::default());
        world.insert_resource(Time::<()>::default());
        world.spawn((Viewport, node(100.0, 0.0)));
        world.spawn((TrayOf(1), node(40.0, top)));
        for view in [own(&checked()), own(&rolled(checked(), [5, 4], true))] {
            let mut shown = Shown::default();
            shown.hear(Heard::Seat(Box::new(serde_json::from_value(view).unwrap())));
            world.insert_resource(shown);
            world.run_system_once(arrive).unwrap();
        }
        let rolling = world.resource::<Rolling>();
        assert_eq!(rolling.moving(), rolling.played == [1]);
        rolling.moving()
    }

    #[test]
    fn a_roll_whose_tray_the_reader_has_scrolled_away_from_is_not_played() {
        assert!(plays_with_the_tray_at(30.0), "In view, the roll is played");
        assert!(!plays_with_the_tray_at(-60.0), "Above the view");
        assert!(!plays_with_the_tray_at(110.0), "Below the view");
    }

    /// The tray of the check in `view`, the second entry of its history, in the window's
    /// report.
    fn tray_in(view: Value) -> Value {
        let mut world = World::new();
        let mut shown = Shown::default();
        shown.hear(Heard::Seat(Box::new(serde_json::from_value(view).unwrap())));
        world.insert_resource(shown);
        world.insert_resource(Rolling::default());
        world.insert_resource(Time::<()>::default());
        let kinds = [Kind::Attempt, Kind::Check, Kind::Roll];
        let mut report = json!({
            "stream": kinds.map(|kind| json!({"kind": kind_name(kind)})),
        });
        super::report(&world, &mut report);
        report["stream"][1]["tray"].clone()
    }

    #[test]
    fn a_companion_s_check_told_by_a_table_from_before_never_opens_the_tray() {
        let companion_s = tray_in(checked());
        assert_eq!(companion_s["state"], "not rolled", "{companion_s:#}");
        assert_eq!(companion_s["controls"], json!([]));
        assert_eq!(companion_s["note"], "Nothing was rolled.");

        // The same check on the window's own PC waits for the owner.
        let own = tray_in(own(&checked()));
        assert_eq!(own["state"], "waiting", "{own:#}");
        assert_eq!(own["controls"], json!(["Roll the dice", "Withdraw"]));
    }

    #[test]
    fn a_roll_says_who_sees_it_and_one_that_a_table_from_before_told_everyone_that_it_was_recorded_first()
     {
        let mut own = own(&rolled(checked(), [5, 4], true));
        assert_eq!(tray_in(own.clone())["note"], "Rolled before anyone saw it.");
        own["history"][2]["to"] = json!("the GM");
        assert_eq!(tray_in(own)["note"], "Only you and the GM see this roll.");
    }

    #[test]
    fn a_failure_is_told_apart_from_a_success_by_its_words_and_its_mark_not_its_colour_alone() {
        let failure = tray_of_a_roll([3, 2], false);
        let success = tray_of_a_roll([5, 4], true);
        assert_eq!(failure["total"], 5);
        assert_eq!(
            failure["result"],
            json!({"words": "Failure", "mark": "a cross in a double ring", "flash": false}),
            "{failure:#}"
        );
        assert_eq!(
            success["result"],
            json!({"words": "Success", "mark": "a tick in a double ring", "flash": true}),
            "{success:#}"
        );
        assert_ne!(
            include_bytes!("../art/stamp-failure.png").as_slice(),
            include_bytes!("../art/stamp-success.png").as_slice(),
            "The failure's stamp is its own drawing"
        );
    }
}
