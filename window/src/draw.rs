//! The window as it is drawn: the rail across the top, and under it one stream that reads
//! from top to bottom, in the dark theme of the selected direction, G, the script table
//! (`art/rounds/01-conversation`). Each entry has its speaker's shape, name and kind in
//! the left margin and what was said to the right; a rule marks where each beat opens.
//! What the table waits for, and the notice of a scene that has ended or a seat the
//! window no longer plays, stand at the stream's end. The stream keeps one measure and
//! stands in the middle, so a narrower window gives up the empty sides first. It follows
//! the newest entry.

use crate::composer::{Composer, Dock, Form};
use crate::faces::{Faces, NAMES, SPOKEN, Set, TABLE};
use crate::shown::{Card, Item, Line, Mark, Notice, Shown, Who};
use crate::table::{Heard, Table};
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::sprite::{BorderRect, SliceScaleMode, TextureSlicer};
use bevy::text::{LetterSpacing, LineHeight};
use campaign_table::Kind;

/// The stream's measure, in logical pixels: the left margin, the token and the content.
pub const MEASURE: f32 = 720.0;
/// The rail's height.
pub const RAIL: f32 = 60.0;
/// The smallest window the window supports.
pub const SMALLEST: UVec2 = UVec2::new(1280, 720);

/// The dark theme's colours (`art/rounds/01-conversation/build/boards.py`).
pub(crate) mod colour {
    use bevy::prelude::Color;

    pub const BACKGROUND: Color = Color::srgb_u8(0x17, 0x13, 0x0F);
    /// What a field is filled with, under what is typed into it.
    pub const FIELD: Color = Color::srgb_u8(0x1A, 0x15, 0x11);
    pub const RAIL: Color = Color::srgb_u8(0x1D, 0x18, 0x13);
    pub const CARD: Color = Color::srgb_u8(0x23, 0x1D, 0x17);
    pub const STRIP: Color = Color::srgb_u8(0x2D, 0x25, 0x1D);
    pub const LINE: Color = Color::srgb_u8(0x3A, 0x30, 0x27);
    pub const INK: Color = Color::srgb_u8(0xF1, 0xE7, 0xD3);
    pub const SOFT: Color = Color::srgb_u8(0xA8, 0x9A, 0x82);
    pub const ACCENT: Color = Color::srgb_u8(0xE8, 0xA3, 0x3D);
    pub const QUESTION: Color = Color::srgb_u8(0x9D, 0xB4, 0xC0);
    pub const QUESTION_FILL: Color = Color::srgb_u8(0x19, 0x21, 0x26);
    pub const TRAY: Color = Color::srgb_u8(0x12, 0x30, 0x2F);
    pub const TRAY_EDGE: Color = Color::srgb_u8(0x1F, 0x4B, 0x48);
    pub const TRAY_LABEL: Color = Color::srgb_u8(0x8F, 0xD0, 0xC6);
    pub const TRAY_TEXT: Color = Color::srgb_u8(0xB9, 0xD6, 0xD0);
    pub const SUCCESS: Color = Color::srgb_u8(0x9C, 0xC0, 0x8A);
    pub const SECOND: Color = Color::srgb_u8(0x8F, 0xB4, 0xD6);
    pub const THIRD: Color = Color::srgb_u8(0xA6, 0xCA, 0x94);
    pub const FOURTH: Color = Color::srgb_u8(0xC4, 0x9B, 0xD6);
    pub const NPC: Color = Color::srgb_u8(0xCD, 0xBF, 0xA6);
}

/// The window's drawn marks, built into the program (`window/art`).
#[derive(Resource)]
pub struct Marks {
    tokens: [Handle<Image>; 6],
    pub(crate) attempt: Handle<Image>,
    pub(crate) pass: Handle<Image>,
    withdrawal: Handle<Image>,
    pub(crate) private: Handle<Image>,
    said: Handle<Image>,
    pub(crate) waiting: Handle<Image>,
    question: Handle<Image>,
    answer: Handle<Image>,
    outcome: Handle<Image>,
    ended: Handle<Image>,
    not_yours: Handle<Image>,
    broken: Handle<Image>,
    dice: [Handle<Image>; 6],
}

macro_rules! art {
    ($images:expr, $name:literal) => {
        add(
            $images,
            include_bytes!(concat!("../art/", $name, ".png")),
            $name,
        )
    };
}

fn add(images: &mut Assets<Image>, bytes: &[u8], name: &str) -> Handle<Image> {
    let image = Image::from_buffer(
        bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::default(),
    )
    .unwrap_or_else(|error| panic!("The window's mark {name} is no picture: {error}"));
    images.add(image)
}

impl Marks {
    pub fn add(app: &mut App) {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let images = &mut *images;
        let marks = Self {
            tokens: [
                art!(images, "token-gm"),
                art!(images, "token-npc"),
                art!(images, "token-you"),
                art!(images, "token-second"),
                art!(images, "token-third"),
                art!(images, "token-fourth"),
            ],
            attempt: art!(images, "attempt"),
            pass: art!(images, "pass"),
            withdrawal: art!(images, "withdrawal"),
            private: art!(images, "private"),
            said: art!(images, "said"),
            waiting: art!(images, "waiting"),
            question: art!(images, "question"),
            answer: art!(images, "answer"),
            outcome: art!(images, "outcome"),
            ended: art!(images, "ended"),
            not_yours: art!(images, "not-yours"),
            broken: art!(images, "broken-outline"),
            dice: [
                art!(images, "die-1"),
                art!(images, "die-2"),
                art!(images, "die-3"),
                art!(images, "die-4"),
                art!(images, "die-5"),
                art!(images, "die-6"),
            ],
        };
        app.insert_resource(marks);
    }

    pub(crate) fn token(&self, who: Who) -> Handle<Image> {
        self.tokens[match who {
            Who::Gm => 0,
            Who::Npc => 1,
            Who::Pc(index) => 2 + index.min(3),
        }]
        .clone()
    }

    fn die(&self, face: u8) -> Handle<Image> {
        self.dice[usize::from(face.clamp(1, 6) - 1)].clone()
    }
}

/// The colour of a speaker's name.
fn named(who: Who) -> Color {
    match who {
        Who::Gm => colour::INK,
        Who::Npc => colour::NPC,
        Who::Pc(0) => colour::ACCENT,
        Who::Pc(1) => colour::SECOND,
        Who::Pc(2) => colour::THIRD,
        Who::Pc(_) => colour::FOURTH,
    }
}

/// The rail across the top.
#[derive(Component)]
pub struct Rail;

/// What scrolls: the stream's viewport.
#[derive(Component)]
pub struct Viewport;

/// The stream's column, one measure wide.
#[derive(Component)]
pub struct Stream;

/// Spawn the window's camera and frame.
pub fn frame(mut commands: Commands) {
    commands.spawn((Camera2d, IsDefaultUiCamera));
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(colour::BACKGROUND),
        ))
        .with_children(|frame| {
            frame.spawn((
                Rail,
                Node {
                    width: percent(100),
                    height: px(RAIL),
                    flex_shrink: 0.0,
                    padding: UiRect::horizontal(px(24)),
                    align_items: AlignItems::Center,
                    column_gap: px(16),
                    border: UiRect::bottom(px(1)),
                    ..default()
                },
                BackgroundColor(colour::RAIL),
                BorderColor::all(colour::LINE),
            ));
            frame
                .spawn((
                    Viewport,
                    Node {
                        width: percent(100),
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    ScrollPosition::default(),
                ))
                .with_children(|viewport| {
                    viewport.spawn((
                        Stream,
                        Node {
                            width: percent(100),
                            max_width: px(MEASURE),
                            flex_shrink: 0.0,
                            flex_direction: FlexDirection::Column,
                            row_gap: px(14),
                            padding: UiRect {
                                top: px(20),
                                bottom: px(28),
                                ..default()
                            },
                            ..default()
                        },
                    ));
                });
            // The composer, under the stream and as wide as its measure.
            frame.spawn((
                Dock,
                Node {
                    width: percent(100),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    padding: UiRect {
                        left: px(24),
                        right: px(24),
                        top: px(6),
                        bottom: px(14),
                    },
                    display: Display::None,
                    ..default()
                },
            ));
        });
}

/// Take what the table told the window.
pub fn hear(mut table: ResMut<Table>, mut shown: ResMut<Shown>, mut composer: ResMut<Composer>) {
    for heard in table.take() {
        match heard {
            Heard::Answered(answer) => composer.answered(answer),
            heard => shown.hear(heard),
        }
    }
}

/// Draw the rail and the stream again whenever what is shown changes.
pub fn draw(
    mut commands: Commands,
    shown: Res<Shown>,
    faces: Res<Faces>,
    marks: Res<Marks>,
    rail: Single<Entity, With<Rail>>,
    stream: Single<Entity, With<Stream>>,
    mut windows: Query<&mut Window>,
) {
    if !shown.is_changed() {
        return;
    }
    let shown = &*shown;
    let draw = Drawing {
        faces: &faces,
        marks: &marks,
    };
    if !shown.plays().is_empty() {
        for mut window in &mut windows {
            let title = format!("{} \u{2014} {}", shown.plays(), shown.scene());
            if window.title != title {
                window.title = title;
            }
        }
    }
    commands.entity(*rail).despawn_related::<Children>();
    commands
        .entity(*rail)
        .with_children(|rail| draw.rail(rail, shown));
    commands.entity(*stream).despawn_related::<Children>();
    commands
        .entity(*stream)
        .with_children(|stream| draw.stream(stream, shown));
}

/// The stream follows the newest entry: its end stays in view.
pub fn follow(mut viewport: Query<&mut ScrollPosition, With<Viewport>>) {
    for mut position in &mut viewport {
        if position.y != f32::MAX {
            position.y = f32::MAX;
        }
    }
}

struct Drawing<'a> {
    faces: &'a Faces,
    marks: &'a Marks,
}

/// The faces' sizes and weights.
const TITLE: Set = Set::new(NAMES, 17.0, 600);
const CARD_NAME: Set = Set::new(NAMES, 13.5, 600);
const NAME: Set = Set::new(NAMES, 14.5, 600);
const SMALL: Set = Set::new(TABLE, 11.0, 400);
const CAPS: Set = Set::new(TABLE, 10.0, 700);
const SAID: Set = Set::new(SPOKEN, 17.5, 400);
const TOLD: Set = Set::new(TABLE, 13.0, 400);
const NOTICE: Set = Set::new(NAMES, 16.0, 600);
const TOTAL: Set = Set::new(NAMES, 26.0, 600);

impl Drawing<'_> {
    fn text(&self, parent: &mut ChildSpawnerCommands, set: Set, colour: Color, words: &str) {
        self.text_with(parent, set, colour, words, Justify::Left, 1.4);
    }

    fn text_with(
        &self,
        parent: &mut ChildSpawnerCommands,
        set: Set,
        colour: Color,
        words: &str,
        justify: Justify,
        height: f32,
    ) {
        let mut text = parent.spawn((
            Text::new(self.faces.shown(words)),
            set.font(),
            TextColor(colour),
            TextLayout::justify(justify),
            LineHeight::RelativeToFont(height),
        ));
        if set.weight == CAPS.weight && set.family == TABLE {
            text.insert(LetterSpacing::Px(0.8));
        }
    }

    fn caps(&self, parent: &mut ChildSpawnerCommands, colour: Color, words: &str) {
        self.text(parent, CAPS, colour, &words.to_uppercase());
    }

    fn image(&self, parent: &mut ChildSpawnerCommands, image: Handle<Image>, size: f32) {
        parent.spawn((
            ImageNode::new(image),
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.0,
                ..default()
            },
        ));
    }

    /// A row of a mark and the table's label in capitals.
    fn label(
        &self,
        parent: &mut ChildSpawnerCommands,
        mark: Handle<Image>,
        colour: Color,
        words: &str,
    ) {
        parent
            .spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(6),
                ..default()
            })
            .with_children(|row| {
                self.image(row, mark, 13.0);
                self.caps(row, colour, words);
            });
    }

    fn rail(&self, rail: &mut ChildSpawnerCommands, shown: &Shown) {
        // The scene and its beat, at the left; the seats in the middle; the right balances
        // the left so the seats stand in the middle.
        rail.spawn(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            align_items: AlignItems::Center,
            column_gap: px(10),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|left| {
            self.text(left, TITLE, colour::INK, shown.scene());
            if let Some(beat) = shown.beat() {
                left.spawn((
                    Node {
                        padding: UiRect::axes(px(6), px(2)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(4)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BorderColor::all(colour::LINE),
                ))
                .with_children(|chip| self.caps(chip, colour::SOFT, &format!("Beat {beat}")));
            }
        });
        rail.spawn(Node {
            column_gap: px(8),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|cards| {
            for card in shown.rail() {
                self.card(cards, &card);
            }
        });
        rail.spawn(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            ..default()
        });
    }

    fn card(&self, cards: &mut ChildSpawnerCommands, card: &Card) {
        let edge = if card.you {
            colour::ACCENT
        } else {
            colour::LINE
        };
        cards
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    padding: UiRect::axes(px(10), px(5)),
                    border: UiRect::all(px(if card.you { 1.5 } else { 1.0 })),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BackgroundColor(colour::CARD),
                BorderColor::all(edge),
            ))
            .with_children(|inside| {
                self.image(inside, self.marks.token(card.who), 18.0);
                inside
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        ..default()
                    })
                    .with_children(|words| {
                        let name = if card.you {
                            format!("{} \u{b7} you", card.name)
                        } else {
                            card.name.clone()
                        };
                        self.text(words, CARD_NAME, named(card.who), &name);
                        words
                            .spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: px(4),
                                min_height: px(14),
                                ..default()
                            })
                            .with_children(|status| {
                                match card.mark {
                                    Mark::Said => self.image(status, self.marks.said.clone(), 10.0),
                                    Mark::Owed => {
                                        self.image(status, self.marks.waiting.clone(), 10.0);
                                    }
                                    Mark::None => {}
                                }
                                let tone = if card.you {
                                    colour::ACCENT
                                } else {
                                    colour::SOFT
                                };
                                self.text(status, SMALL, tone, &card.status);
                            });
                    });
            });
    }

    fn stream(&self, stream: &mut ChildSpawnerCommands, shown: &Shown) {
        for item in shown.stream() {
            match item {
                Item::Beat(number) => self.rule(stream, number),
                Item::Line(line) => self.line(stream, &line),
            }
        }
        // What the table asks of the seat stands in the composer, and so does what it waits
        // for once the seat has had its say.
        if !matches!(Form::of(shown), Form::Had(_)) {
            for waiting in shown.waiting() {
                self.waits(stream, &waiting, colour::LINE, colour::SOFT);
            }
        }
        if let Some(notice) = shown.notice() {
            self.notice(stream, &notice);
        }
    }

    /// The rule across the stream where a beat opens.
    fn rule(&self, stream: &mut ChildSpawnerCommands, number: u64) {
        stream
            .spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(12),
                margin: UiRect::top(px(6)),
                ..default()
            })
            .with_children(|rule| {
                let line = || {
                    (
                        Node {
                            flex_grow: 1.0,
                            height: px(1),
                            ..default()
                        },
                        BackgroundColor(colour::LINE),
                    )
                };
                rule.spawn(line());
                self.caps(rule, colour::SOFT, &format!("Beat {number}"));
                rule.spawn(line());
            });
    }

    fn line(&self, stream: &mut ChildSpawnerCommands, line: &Line) {
        stream
            .spawn(Node {
                width: percent(100),
                ..default()
            })
            .with_children(|row| {
                row.spawn(Node {
                    width: px(150),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexEnd,
                    padding: UiRect::top(px(2)),
                    ..default()
                })
                .with_children(|margin| {
                    let name = if line.who == Who::Pc(0) {
                        format!("{} \u{b7} you", line.speaker)
                    } else {
                        line.speaker.clone()
                    };
                    self.text_with(margin, NAME, named(line.who), &name, Justify::Right, 1.3);
                    let words = if line.sees.is_some() {
                        format!("{}, privately", line.words)
                    } else {
                        line.words.clone()
                    };
                    self.text_with(margin, SMALL, colour::SOFT, &words, Justify::Right, 1.3);
                });
                row.spawn((
                    ImageNode::new(self.marks.token(line.who)),
                    Node {
                        width: px(22),
                        height: px(22),
                        flex_shrink: 0.0,
                        margin: UiRect {
                            left: px(10),
                            right: px(14),
                            top: px(2),
                            ..default()
                        },
                        ..default()
                    },
                ));
                row.spawn(Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_width: px(0),
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|content| match &line.sees {
                    Some(sees) => {
                        content
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: px(4),
                                padding: UiRect::axes(px(14), px(10)),
                                ..default()
                            })
                            .with_children(|private| {
                                // The broken outline stands behind the words, the size of
                                // the box they make: an image laid out by its own size
                                // would size the box instead.
                                private.spawn((
                                    ImageNode::new(self.marks.broken.clone()).with_mode(
                                        NodeImageMode::Sliced(TextureSlicer {
                                            border: BorderRect::all(12.0),
                                            center_scale_mode: SliceScaleMode::Stretch,
                                            sides_scale_mode: SliceScaleMode::Tile {
                                                stretch_value: 1.0,
                                            },
                                            max_corner_scale: 1.0,
                                        }),
                                    ),
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: px(0),
                                        right: px(0),
                                        top: px(0),
                                        bottom: px(0),
                                        ..default()
                                    },
                                ));
                                let names = crate::shown::listed(sees);
                                self.label(
                                    private,
                                    self.marks.private.clone(),
                                    colour::SOFT,
                                    &format!("Only {names} see this"),
                                );
                                self.content(private, line);
                            });
                    }
                    None => self.content(content, line),
                });
            });
    }

    /// What an entry says, as its kind shows it.
    fn content(&self, content: &mut ChildSpawnerCommands, line: &Line) {
        let label = line.label.as_deref().unwrap_or_default();
        match line.kind {
            Kind::Attempt | Kind::Withdrawal => {
                let (mark, edge) = if line.kind == Kind::Attempt {
                    (self.marks.attempt.clone(), colour::ACCENT)
                } else {
                    (self.marks.withdrawal.clone(), colour::SOFT)
                };
                content
                    .spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(3),
                            padding: UiRect::axes(px(12), px(8)),
                            border: UiRect::left(px(3)),
                            border_radius: BorderRadius::all(px(4)),
                            ..default()
                        },
                        BackgroundColor(colour::STRIP),
                        BorderColor::all(edge),
                    ))
                    .with_children(|strip| {
                        self.label(strip, mark, edge, label);
                        self.text(strip, SAID.italic(), colour::INK, &line.text);
                    });
            }
            Kind::Pass => {
                self.label(content, self.marks.pass.clone(), colour::SOFT, label);
            }
            Kind::Question | Kind::Clarification | Kind::Answer | Kind::Clarified => {
                let asks = matches!(line.kind, Kind::Question | Kind::Clarification);
                let mark = if asks {
                    self.marks.question.clone()
                } else {
                    self.marks.answer.clone()
                };
                content
                    .spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(3),
                            padding: UiRect::axes(px(12), px(8)),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(6)),
                            ..default()
                        },
                        BackgroundColor(colour::QUESTION_FILL),
                        BorderColor::all(colour::QUESTION),
                    ))
                    .with_children(|box_| {
                        self.label(box_, mark, colour::QUESTION, label);
                        let set = if asks { SAID } else { SAID.italic() };
                        self.text(box_, set, colour::INK, &line.text);
                    });
            }
            Kind::Check | Kind::Roll => {
                content
                    .spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(6),
                            padding: UiRect::axes(px(14), px(10)),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(8)),
                            ..default()
                        },
                        BackgroundColor(colour::TRAY),
                        BorderColor::all(colour::TRAY_EDGE),
                    ))
                    .with_children(|tray| {
                        self.caps(tray, colour::TRAY_LABEL, label);
                        match line.roll {
                            Some(roll) => self.roll(tray, roll, &line.text),
                            None => self.text(tray, TOLD, colour::TRAY_TEXT, &line.text),
                        }
                    });
            }
            Kind::Outcome => {
                self.label(content, self.marks.outcome.clone(), colour::SOFT, label);
            }
            Kind::Said | Kind::Opening | Kind::Narration | Kind::Speech | Kind::Words => {
                self.text(content, SAID, colour::INK, &line.text);
            }
        }
    }

    fn roll(&self, tray: &mut ChildSpawnerCommands, roll: crate::shown::Rolled, words: &str) {
        tray.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(10),
            ..default()
        })
        .with_children(|row| {
            for face in roll.dice {
                self.image(row, self.marks.die(face), 36.0);
            }
            self.text(row, TOTAL, colour::INK, &roll.total.to_string());
            let (fill, words_of) = if roll.success {
                (colour::SUCCESS, "Success")
            } else {
                (colour::SOFT, "Failure")
            };
            row.spawn((
                Node {
                    padding: UiRect::axes(px(8), px(3)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(fill),
            ))
            .with_children(|chip| self.caps(chip, colour::TRAY, words_of));
            self.text(
                row,
                TOLD,
                colour::TRAY_TEXT,
                &format!("needed {} or more", roll.needs),
            );
        });
        self.text(tray, SMALL, colour::TRAY_TEXT, words);
    }

    /// What the table waits for, at the stream's end.
    fn waits(&self, stream: &mut ChildSpawnerCommands, words: &str, edge: Color, ink: Color) {
        stream
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(10),
                    padding: UiRect::axes(px(14), px(9)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(8)),
                    margin: UiRect::left(px(196)),
                    ..default()
                },
                BackgroundColor(colour::CARD),
                BorderColor::all(edge),
            ))
            .with_children(|row| {
                self.image(row, self.marks.waiting.clone(), 16.0);
                self.text(row, TOLD, ink, words);
            });
    }

    fn notice(&self, stream: &mut ChildSpawnerCommands, notice: &Notice) {
        let (mark, edge) = if notice.ended {
            (self.marks.ended.clone(), colour::SOFT)
        } else {
            (self.marks.not_yours.clone(), colour::ACCENT)
        };
        stream
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(14),
                    padding: UiRect::axes(px(18), px(14)),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(8)),
                    margin: UiRect::top(px(6)),
                    ..default()
                },
                BackgroundColor(colour::CARD),
                BorderColor::all(edge),
            ))
            .with_children(|card| {
                self.image(card, mark, 28.0);
                card.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4),
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    ..default()
                })
                .with_children(|words| {
                    self.text(words, NOTICE, colour::INK, &notice.title);
                    self.text(words, TOLD, colour::SOFT, &notice.body);
                });
            });
    }
}
