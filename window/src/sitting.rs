//! The sitting panel, as the selected direction, F, draws it (`art/rounds/02-journal`): at
//! the upper right, beside the conversation, what the sitting needs of the owner, over the
//! window's own settings. In a sitting `campaign` started, it holds "Leave for now", which
//! closes the window as closing it does, and the sitting with it. It holds "End the scene", which asks once more in its place with
//! "Go on playing" as the choice that stands out, and the text size and the theme, which
//! left the rail. Once the scene has ended, or a failed inspection has stopped the sitting,
//! it offers "Close the window", and the window stays open to read. Only the owner's window may ask the table to end the scene.
//!
//! In a sitting, the panel names a seat only while it is not at the table, above
//! everything else: one still arriving, which the owner may read and write meanwhile; one
//! whose seat is empty, with "Bring back"; one on its way back, whose control takes no
//! second press; and one that could not be brought back, whose reason is the terminal's.
//! With everyone at the table it names none. An empty seat's notice has its card's dashed
//! outline in the seat's colour, as F draws it. Folded, the panel's button in the rail is
//! marked while a seat is missing.
//!
//! The panel folds when a side of the conversation is narrower than the panels need at the
//! window's scale: the width a side has in the smallest window's study, where the column
//! leaves 280 of 1280. Folded, the panel is one button in the rail. Pressed, the panel opens
//! over the conversation at the upper right and moves nothing; Escape closes it. The journal
//! stands at the left (`journal`) and folds with it: the sides are the same width.
//!
//! Lengths are the studies': a pixel of a study is `MEASURE / 1380` of the window's units,
//! since the studies give the conversation's column 1380 pixels where the window's measure
//! is 720 units.

use crate::draw::{Drawing, KEY, MEASURE, Marks, NAME, NOTICE, SMALL, SMALLEST, named};
use crate::faces::Faces;
use crate::look::{Look, STUDY_COLUMN};
use crate::shown::{Card, Shown, State};
use crate::table::Table;
use bevy::picking::Pickable;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::text::LetterSpacing;
use campaign_table::Presence;

/// `pixels` of a study, in the window's units.
pub(crate) const fn board(pixels: f32) -> f32 {
    pixels * MEASURE / STUDY_COLUMN
}

/// The width each side of the column has in the smallest window's study, which the panels
/// need: the window's smallest width less the measure, halved.
pub const SIDE: f32 = (SMALLEST.x as f32 - MEASURE) / 2.0;
/// The panel's width in the studies of the owner's display: 718 pixels.
const WIDE: f32 = board(718.0);
/// The least that stands between a panel and the window's edge or the column: 20 pixels in
/// the smallest window's study.
const EDGE: f32 = board(20.0);
/// Where the panel's top stands in every study: 136 pixels from the window's top.
pub(crate) const TOP: f32 = board(136.0);
/// The width of the ribbon the journal folds to at the window's left edge (`journal`).
pub(crate) const RIBBON: f32 = board(64.0);
/// What "Leave for now" does, in the studies' words.
const LEAVE: &str =
    "Saves here, in the middle of the beat, and closes the table. Start it again to go on.";

/// Where the panels stand beside the column, in logical pixels, in a window of one width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sides {
    /// Whether the panels are folded: a side is narrower than they need.
    pub folded: bool,
    /// The width of each side of the column.
    pub side: f32,
    /// The panel's width, where it stands or, folded, where it opens.
    pub width: f32,
    /// What stands between the panel and the window's right edge.
    pub right: f32,
    /// The window's scale.
    scale: f32,
}

impl Sides {
    /// The sides of a window `width` logical pixels wide, in `look`. A panel takes its
    /// studies' width and stands in the middle of its side, so as much stands between it
    /// and the column as between it and the window's edge; never less than the smallest
    /// study's edge.
    pub fn of(look: Look, width: f32) -> Self {
        let scale = look.scale();
        let column = (MEASURE * scale).min(width);
        let side = (width - column) / 2.0;
        // Laid on whole pixels, a side may stand half a pixel short of its share.
        let folded = side + 0.5 < SIDE * scale;
        let edge = EDGE * scale;
        let (width, right) = if folded {
            ((SIDE - 2.0 * EDGE) * scale, edge)
        } else {
            let width = (WIDE * scale).min(side - 2.0 * edge);
            (width, (side - width) / 2.0)
        };
        Self {
            folded,
            side,
            width,
            right,
            scale,
        }
    }

    /// How far past the column an open dice tray may reach on each side: only into the gap
    /// before a panel, and never closer to it than the smallest study's edge. With the
    /// panels folded it may reach to near the journal's ribbon at the window's left edge.
    pub fn room(self) -> f32 {
        if self.folded {
            self.side - RIBBON * self.scale - 16.0
        } else {
            self.right - EDGE * self.scale
        }
    }
}

/// The sitting panel.
#[derive(Component)]
pub struct Panel;

/// The rail's button that opens the folded panel, marked while a seat is missing.
#[derive(Component)]
pub struct Marked;

/// The seat a "Bring back" brings back, by the name the window shows.
#[derive(Component, Clone, Debug)]
pub struct Brings(pub String);

/// What the owner does in the sitting panel, and with the button that opens it folded.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// The rail's button that opens the folded panel over the conversation.
    Open,
    /// Leave the sitting for now, as closing the window does: only a sitting's window
    /// offers it.
    Leave,
    /// End the scene: the panel asks once more.
    End,
    /// The panel asked once more, and the owner goes on playing.
    GoOn,
    /// The panel asked once more, and the owner ends the scene for the party.
    EndForEveryone,
    /// The scene has ended, or the window no longer plays its seat: close the window.
    Close,
    /// Bring back the missing seat the control's [`Brings`] names.
    BringBack,
}

impl Act {
    pub const ALL: [Self; 7] = [
        Self::Open,
        Self::BringBack,
        Self::Leave,
        Self::End,
        Self::GoOn,
        Self::EndForEveryone,
        Self::Close,
    ];

    /// The choice an agent at the window's seat names to press it.
    pub fn choice(self) -> &'static str {
        match self {
            Self::Open => "sitting",
            Self::Leave => "leave-for-now",
            Self::End => "end-scene",
            Self::GoOn => "go-on-playing",
            Self::EndForEveryone => "end-it-for-everyone",
            Self::Close => "close-window",
            Self::BringBack => "bring-back",
        }
    }

    /// The words it shows.
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "This sitting",
            Self::Leave => "Leave for now",
            Self::End => "End the scene",
            Self::GoOn => "Go on playing",
            Self::EndForEveryone => "End it for everyone",
            Self::Close => "Close the window",
            Self::BringBack => "Bring back",
        }
    }
}

/// Where the owner stands with the sitting panel.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Sitting {
    /// "End the scene" was pressed, and the panel asks once more.
    asked: bool,
    /// The folded panel is open over the conversation.
    open: bool,
    /// The request to end the scene is on its way to the table.
    sending: bool,
    /// The table ended the scene at the owner's request.
    accepted: bool,
    /// Why the table did not end the scene, in its words.
    refused: Option<String>,
    /// The window is a sitting's, and offers to leave it for now.
    leaves: bool,
    /// The seat whose return the window asked for, while the request is on its way.
    bringing: Option<String>,
    /// Why the table did not bring a seat back, in its words, by the seat's name.
    not_brought: Option<(String, String)>,
}

impl Sitting {
    /// The panel of a window that `leaves` a sitting, or of the console's window.
    pub fn add(app: &mut App, leaves: bool) {
        app.insert_resource(Self {
            leaves,
            ..Self::default()
        });
    }

    /// The table's answer to the owner's request to end the scene.
    pub fn answered(&mut self, answer: Result<String, String>) {
        self.sending = false;
        match answer {
            Ok(_) => self.accepted = true,
            Err(reason) => self.refused = Some(reason),
        }
    }

    /// The table's answer to the owner's request to bring a seat back. Once accepted, the
    /// table tells the window that the seat is on its way.
    pub fn brought_back(&mut self, answer: Result<String, String>) {
        let seat = self.bringing.take();
        if let (Err(reason), Some(seat)) = (answer, seat) {
            self.not_brought = Some((seat, reason));
        }
    }

    /// What the window waits for from the table for the panel, if anything.
    pub fn on_its_way(&self) -> Option<&'static str> {
        if self.bringing.is_some() {
            return Some("The request to bring a seat back is on its way to the table.");
        }
        self.sending
            .then_some("The request to end the scene is on its way to the table.")
    }

    /// Whether the panel asks once more before the scene ends.
    pub fn asked(&self) -> bool {
        self.asked
    }

    /// Whether the folded panel is open over the conversation.
    pub fn open(&self) -> bool {
        self.open
    }
}

/// A click on one of the panel's acts, or on the rail's button that opens it.
#[allow(clippy::too_many_arguments)] // A Bevy observer: its parameters are what it reads and changes.
pub fn press(
    event: On<PointerClick>,
    acts: Query<&Act>,
    brings: Query<&Brings>,
    shown: Res<Shown>,
    table: Res<Table>,
    mut sitting: ResMut<Sitting>,
    mut exit: MessageWriter<AppExit>,
) {
    if event.button != PointerButton::Primary {
        return;
    }
    let Ok(act) = acts.get(event.entity) else {
        return;
    };
    match act {
        Act::Open => sitting.open = !sitting.open,
        Act::End => {
            sitting.asked = true;
            sitting.refused = None;
        }
        Act::GoOn => sitting.asked = false,
        Act::EndForEveryone => {
            // One request at a time, while the scene is still open.
            if sitting.asked
                && !sitting.sending
                && !sitting.accepted
                && shown.state() == State::Playing
            {
                sitting.sending = true;
                sitting.refused = None;
                table.end_scene();
            }
        }
        // Leaving for now is closing the window: the sitting closes everything else.
        Act::Close | Act::Leave => {
            exit.write(AppExit::Success);
        }
        Act::BringBack => {
            // One request at a time, for a seat that is still missing.
            let Ok(Brings(seat)) = brings.get(event.entity) else {
                return;
            };
            if sitting.bringing.is_none() && shown.away(seat).is_some_and(Presence::missing) {
                sitting.bringing = Some(seat.clone());
                sitting.not_brought = None;
                table.bring_back(seat);
            }
        }
    }
}

/// A press of the text size or the theme in the panel keeps it open, so a press that
/// folds the panels leaves it in view over the conversation.
pub fn kept_open(event: On<PointerClick>, mut sitting: ResMut<Sitting>) {
    if event.button == PointerButton::Primary && !sitting.open {
        sitting.open = true;
    }
}

/// Escape closes the panel open over the conversation, and answers the panel's asking
/// once more as "Go on playing" does.
pub fn keys(pressed: Res<ButtonInput<KeyCode>>, mut sitting: ResMut<Sitting>) {
    if !pressed.just_pressed(KeyCode::Escape) {
        return;
    }
    if sitting.open {
        sitting.open = false;
    }
    if sitting.asked && !sitting.sending && !sitting.accepted {
        sitting.asked = false;
    }
}

/// What the panel was last drawn from.
#[derive(PartialEq)]
pub struct Shape {
    sitting: Sitting,
    state: State,
    look: Look,
    sides: Option<Sides>,
    /// The seats that are not at the table.
    away: Vec<Card>,
}

/// Place the panel beside the column and draw it again whenever the sitting, the window's
/// state, its look or its width changes.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
pub fn panel(
    mut commands: Commands,
    mut sitting: ResMut<Sitting>,
    shown: Res<Shown>,
    look: Res<Look>,
    faces: Res<Faces>,
    marks: Res<Marks>,
    windows: Query<&Window>,
    panel: Single<Entity, With<Panel>>,
    mut drawn: Local<Option<Shape>>,
) {
    let sides = windows
        .iter()
        .next()
        .map(|window| Sides::of(*look, window.width()));
    let folded = sides.is_none_or(|sides| sides.folded);
    // Unfolded, the panel stands in its place, and nothing is open over the conversation.
    if !folded && sitting.open {
        sitting.open = false;
    }
    let away = shown.not_at_the_table();
    let now = Shape {
        sitting: sitting.clone(),
        state: shown.state(),
        look: *look,
        sides,
        away: away.clone(),
    };
    if drawn.as_ref() == Some(&now) {
        return;
    }
    *drawn = Some(now);
    let Some(sides) = sides else {
        return;
    };
    let draw = Drawing::new(&faces, &marks, *look);
    let palette = draw.palette;
    let shows = !sides.folded || sitting.open;
    commands
        .entity(*panel)
        .despawn_related::<Children>()
        .insert((
            Node {
                display: if shows { Display::Flex } else { Display::None },
                position_type: PositionType::Absolute,
                top: px(TOP * sides.scale),
                right: px(sides.right),
                width: px(sides.width),
                flex_direction: FlexDirection::Column,
                row_gap: draw.px(board(14.0)),
                padding: UiRect::axes(draw.px(board(20.0)), draw.px(board(18.0))),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(draw.px(board(14.0))),
                ..default()
            },
            BackgroundColor(palette.page),
            BorderColor::all(palette.line),
        ));
    if !shows {
        return;
    }
    commands
        .entity(*panel)
        .with_children(|panel| draw.sitting(panel, &sitting, &shown.state(), &away));
}

impl Drawing<'_> {
    /// What the panel holds: its heading, what the sitting offers now, and the window's
    /// text size and theme.
    fn sitting(
        &self,
        panel: &mut ChildSpawnerCommands,
        sitting: &Sitting,
        state: &State,
        away: &[Card],
    ) {
        let palette = self.palette;
        panel
            .spawn(Node {
                align_items: AlignItems::Baseline,
                column_gap: self.px(board(10.0)),
                ..default()
            })
            .with_children(|heading| {
                self.text(heading, NOTICE, palette.ink, "This sitting");
                heading.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                self.text(heading, SMALL, palette.soft, "only you see this");
            });
        // The seats that are not at the table come first, as F draws them; `away` is empty
        // once the sitting no longer goes on.
        for card in away {
            self.seat(panel, card, sitting);
        }
        if sitting.leaves && *state == State::Playing {
            self.act(panel, Act::Leave, self.marks.leave.clone(), LEAVE);
        }
        match state {
            State::Playing if sitting.asked => self.asked(panel, sitting),
            State::Playing => self.act(
                panel,
                Act::End,
                self.marks.end.clone(),
                "Ends it for the whole party. Nothing more can happen in this scene.",
            ),
            State::Ended => self.act(
                panel,
                Act::Close,
                self.marks.leave.clone(),
                "Everyone has been told that the scene is over. Your journal is kept.",
            ),
            // In a sitting, closing the window leaves it.
            State::NotYours(_) if sitting.leaves => self.act(
                panel,
                Act::Close,
                self.marks.leave.clone(),
                "Nothing more reaches this window. Closing it leaves the sitting, as Leave \
                 for now does.",
            ),
            State::NotYours(_) => self.act(
                panel,
                Act::Close,
                self.marks.leave.clone(),
                "Nothing more reaches this window.",
            ),
            State::Stopped => self.act(
                panel,
                Act::Close,
                self.marks.leave.clone(),
                "The sitting has stopped, and the terminal holds the report. Your journal is \
                 kept.",
            ),
            State::Joining => {}
        }
        panel
            .spawn(Node {
                align_items: AlignItems::Center,
                column_gap: self.px(board(8.0)),
                ..default()
            })
            .with_children(|row| self.look(row));
    }

    /// A seat that is not at the table: where it stands, and for one that is missing,
    /// "Bring back", which takes no second press while the seat is on its way.
    fn seat(&self, panel: &mut ChildSpawnerCommands, card: &Card, sitting: &Sitting) {
        let palette = self.palette;
        let Some(away) = card.away else {
            return;
        };
        let colour = named(palette, card.who);
        let name = &card.name;
        let asking = sitting.bringing.as_deref() == Some(name.as_str());
        let refused = sitting
            .not_brought
            .as_ref()
            .filter(|(seat, _)| seat == name)
            .map(|(_, reason)| reason.as_str());
        let (title, words) = match away {
            Presence::Arriving => (
                format!("{name} is taking their seat"),
                "You can read and write meanwhile.".to_owned(),
            ),
            Presence::Returning => (
                format!("{name} is on their way back"),
                "Their client is starting again. Nothing is lost, and the table waits.".to_owned(),
            ),
            Presence::Missing => (
                format!("{name}\u{2019}s seat is empty"),
                refused
                    .unwrap_or("Nothing is lost, and the table waits.")
                    .to_owned(),
            ),
            Presence::NotBroughtBack => (
                format!("{name} could not be brought back"),
                refused
                    .unwrap_or("The terminal says why. Nothing more was started; the table waits.")
                    .to_owned(),
            ),
        };
        let empty = away.missing();
        let (fill, edge) = if empty {
            (Color::NONE, Color::NONE)
        } else {
            (palette.card, palette.line)
        };
        panel
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(board(14.0)),
                    padding: UiRect::new(
                        self.px(board(16.0)),
                        self.px(board(16.0)),
                        self.px(board(14.0)),
                        self.px(board(16.0)),
                    ),
                    border: UiRect::all(px(if empty { 0.0 } else { 1.0 })),
                    border_radius: BorderRadius::all(self.px(board(12.0))),
                    ..default()
                },
                BackgroundColor(fill),
                BorderColor::all(edge),
            ))
            .with_children(|notice| {
                if empty {
                    self.dashed(notice, colour);
                    self.tinted(notice, self.marks.vacant.clone(), 22.0, colour);
                } else {
                    self.image(notice, self.marks.token(card.who), 22.0);
                }
                notice
                    .spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            min_width: px(0),
                            flex_direction: FlexDirection::Column,
                            row_gap: self.px(board(2.0)),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|words_of| {
                        self.text_with(words_of, NAME, palette.ink, &title, Justify::Left, 1.3);
                        self.text_with(words_of, SMALL, palette.soft, &words, Justify::Left, 1.4);
                    });
                if away == Presence::Returning || asking {
                    // On its way: the control says so, and takes no press.
                    self.text_with(
                        notice,
                        KEY,
                        palette.soft,
                        "On its way\u{2026}",
                        Justify::Center,
                        1.4,
                    )
                    .insert(LetterSpacing::Px(0.0));
                } else if empty {
                    self.answer(notice, Act::BringBack, true)
                        .insert(Brings(name.clone()));
                }
            });
    }

    /// One act of the panel: its mark, its name and what it does, as one control.
    fn act(&self, panel: &mut ChildSpawnerCommands, act: Act, mark: Handle<Image>, words: &str) {
        let palette = self.palette;
        panel
            .spawn((
                act,
                Node {
                    align_items: AlignItems::FlexStart,
                    column_gap: self.px(board(14.0)),
                    padding: UiRect::new(
                        self.px(board(16.0)),
                        self.px(board(18.0)),
                        self.px(board(14.0)),
                        self.px(board(16.0)),
                    ),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(self.px(board(12.0))),
                    ..default()
                },
                BackgroundColor(palette.card),
                BorderColor::all(palette.line),
            ))
            .observe(press)
            .with_children(|card| {
                self.mark(card, mark);
                card.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_width: px(0),
                        flex_direction: FlexDirection::Column,
                        row_gap: self.px(board(2.0)),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|words_of| {
                    self.text_with(words_of, NAME, palette.ink, act.label(), Justify::Left, 1.3)
                        .insert(Pickable::IGNORE);
                    self.text_with(words_of, SMALL, palette.soft, words, Justify::Left, 1.4)
                        .insert(Pickable::IGNORE);
                });
            });
    }

    /// "End the scene", pressed: the panel asks once more where it stood, with "Go on
    /// playing" as the choice that stands out.
    fn asked(&self, panel: &mut ChildSpawnerCommands, sitting: &Sitting) {
        let palette = self.palette;
        panel
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: self.px(board(12.0)),
                    padding: UiRect::new(
                        self.px(board(16.0)),
                        self.px(board(16.0)),
                        self.px(board(14.0)),
                        self.px(board(18.0)),
                    ),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(self.px(board(12.0))),
                    ..default()
                },
                BackgroundColor(palette.card),
                BorderColor::all(palette.accent),
            ))
            .with_children(|card| {
                card.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(board(14.0)),
                    ..default()
                })
                .with_children(|heading| {
                    self.mark(heading, self.marks.end.clone());
                    self.text(heading, NAME, palette.ink, "End the scene?");
                });
                self.text(
                    card,
                    SMALL,
                    palette.soft,
                    "Nothing more can happen in this scene once it ends. Your journal stays.",
                );
                if sitting.sending || sitting.accepted {
                    self.text(card, SMALL, palette.soft, "Ending the scene\u{2026}");
                    return;
                }
                if let Some(reason) = &sitting.refused {
                    self.text(card, SMALL, palette.open, reason);
                }
                card.spawn(Node {
                    column_gap: self.px(board(10.0)),
                    flex_wrap: FlexWrap::Wrap,
                    row_gap: self.px(board(10.0)),
                    ..default()
                })
                .with_children(|answers| {
                    self.answer(answers, Act::GoOn, true);
                    self.answer(answers, Act::EndForEveryone, false);
                });
            });
    }

    /// One answer to the panel's asking once more: the one that stands out filled, the
    /// other outlined.
    fn answer<'p>(
        &self,
        answers: &'p mut ChildSpawnerCommands,
        act: Act,
        stands_out: bool,
    ) -> EntityCommands<'p> {
        let palette = self.palette;
        let (fill, edge, ink) = if stands_out {
            (palette.accent, palette.accent, palette.on_accent)
        } else {
            (Color::NONE, palette.accent, palette.ink)
        };
        let mut button = answers.spawn((
            act,
            Node {
                padding: UiRect::axes(self.px(board(14.0)), self.px(board(9.0))),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(self.px(board(10.0))),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(fill),
            BorderColor::all(edge),
        ));
        button.observe(press).with_children(|button| {
            // Words, not capitals: set without the capitals' spacing.
            self.text_with(button, KEY, ink, act.label(), Justify::Center, 1.4)
                .insert((Pickable::IGNORE, LetterSpacing::Px(0.0)));
        });
        button
    }

    /// An act's mark, which the pointer passes through.
    fn mark(&self, parent: &mut ChildSpawnerCommands, mark: Handle<Image>) {
        parent.spawn((
            ImageNode::new(mark),
            Node {
                width: self.px(22.0),
                height: self.px(22.0),
                flex_shrink: 0.0,
                ..default()
            },
            Pickable::IGNORE,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Control;

    /// The look at the step `step`, from the first, in a window of `size`.
    fn at(step: usize, size: Vec2) -> Look {
        let mut look = Look::default().fitted(size);
        look = look.pressed(Control::Smaller);
        for _ in 0..step {
            look = look.pressed(Control::Larger);
        }
        look
    }

    #[test]
    fn the_panels_fold_where_a_side_is_narrower_than_the_smallest_study_gives_them() {
        // Worked out from the studies, not from the code: the smallest window's study gives
        // each side (1280 − 720) / 2 = 280 units, and the owner's display gives the column
        // 1380 of 3072. At the step s a side there is (3072 − 1380 s) / 2 and needs
        // 280 × 1380/720 × s, which holds to s = 1536 / 1226.7 = 1.252.
        let steps = [0.875, 1.0, 1.125, 1.25, 1.375, 1.5];
        for (size, holds) in [
            (Vec2::new(3072.0, 1728.0), 4),
            (Vec2::new(1920.0, 1080.0), 4),
            (Vec2::new(1280.0, 720.0), 2),
        ] {
            for (at_step, step) in steps.iter().enumerate() {
                let sides = Sides::of(at(at_step, size), size.x);
                assert_eq!(
                    sides.folded,
                    at_step >= holds,
                    "At {size} and step {step}: {sides:?}"
                );
            }
        }
    }

    #[test]
    fn unfolded_the_panel_takes_its_studies_width_and_stands_in_the_middle_of_its_side() {
        // The study of the owner's display: the column from 846 to 2226, the panel from
        // 2290, 718 wide, so 64 stand on each side of it.
        let sides = Sides::of(at(1, Vec2::new(3072.0, 1728.0)), 3072.0);
        assert!(!sides.folded);
        assert!((sides.width - 718.0).abs() < 1.0, "{sides:?}");
        assert!((sides.right - 64.0).abs() < 1.0, "{sides:?}");
        // The smallest window's study: the column from 280 to 1000, the panel 497 of 2454
        // pixels wide, 259 of 1280, with 20 of 2454, about 10, on each side.
        let sides = Sides::of(at(1, Vec2::new(1280.0, 720.0)), 1280.0);
        assert!(!sides.folded);
        assert!((sides.width - 259.3).abs() < 1.0, "{sides:?}");
        assert!((sides.right - 10.4).abs() < 0.5, "{sides:?}");
    }
}
