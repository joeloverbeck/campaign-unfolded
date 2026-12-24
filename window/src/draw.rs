//! The window as it is drawn: the rail across the top, and under it one stream that reads
//! from top to bottom, in the selected direction, G, the script table
//! (`art/rounds/01-conversation`). Each entry has its speaker's shape, name and kind in
//! the left margin and what was said to the right; a rule marks where each beat opens.
//! What the table waits for, and the notice of a scene that has ended or a seat the
//! window no longer plays, stand at the stream's end; what it asks of the seat, and what
//! it waits for once the seat has had its say, stand in the composer under the stream
//! (`composer`), in the same look. The stream keeps one measure and stands in the middle,
//! so a narrower window gives up the empty sides first. Where the reader is in it, and the
//! mark where the unread entries begin, are the reader's (`reading`); the count of the
//! entries below stands at the rail's edge.
//!
//! The rail holds the scene, the place the owner's PC is in, the beat and the seats, as the
//! third round draws them (`art/rounds/03-perspective`); the text size and the theme switch are
//! in the sitting panel at the upper right (`sitting`), and while the panels are folded the
//! rail ends with the one button that opens it. Both themes have one layout: only colours
//! and drawn marks change between them. The rail, the stream and the panel are drawn at the
//! look's one scale, the stream's measure with it, so a line holds as many words at every
//! size. Hairlines stay one pixel wide.

use crate::composer::{Composer, Dock, Form};
use crate::faces::{Faces, NAMES, SPOKEN, Set, TABLE};
use crate::look::{self, Control, Look};
use crate::reading::{self, Back, Entry, NewBelow, Reading, Unread};
use crate::shown::{Above, Card, Item, Line, Mark, Notice, Shown, Sign, TOLD_THE_GM, Who};
use crate::sitting::{Act, Panel, Sides, Sitting};
use crate::table::{Heard, Table};
use crate::theme::{Palette, Theme, tray};
use crate::tray::Rolling;
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::sprite::{BorderRect, SliceScaleMode, TextureSlicer};
use bevy::text::{LetterSpacing, LineHeight};
use campaign_table::{Kind, Presence};

/// The stream's measure at the selected direction's text size, in logical pixels: the left
/// margin, the token and the content.
pub const MEASURE: f32 = 720.0;
/// The rail's height.
pub const RAIL: f32 = 60.0;
/// The smallest window the window supports.
pub const SMALLEST: UVec2 = UVec2::new(1280, 720);

/// The window's drawn marks, built into the program (`window/art`): each theme's own, and
/// the tray's dice and stamps, which stand on the tray that is the same in both.
#[derive(Resource)]
pub struct Marks {
    dark: Drawn,
    light: Drawn,
    pub(crate) tray: crate::tray::Art,
}

/// One theme's marks.
pub struct Drawn {
    tokens: [Handle<Image>; 6],
    pub(crate) attempt: Handle<Image>,
    pub(crate) pass: Handle<Image>,
    pub(crate) withdrawal: Handle<Image>,
    pub(crate) private: Handle<Image>,
    said: Handle<Image>,
    pub(crate) waiting: Handle<Image>,
    pub(crate) question: Handle<Image>,
    answer: Handle<Image>,
    /// What is heard from another place, and a whisper whose words are not made out.
    pub(crate) heard: Handle<Image>,
    pub(crate) whisper: Handle<Image>,
    outcome: Handle<Image>,
    ended: Handle<Image>,
    not_yours: Handle<Image>,
    below: Handle<Image>,
    /// The sitting panel's marks: ending the scene, and leaving.
    pub(crate) end: Handle<Image>,
    pub(crate) leave: Handle<Image>,
    /// The journal's marks: its book, a note of the owner's own and keeping an entry, its
    /// stitched spine and the ribbon it folds to.
    pub(crate) journal: Handle<Image>,
    pub(crate) note: Handle<Image>,
    pub(crate) keep: Handle<Image>,
    pub(crate) spine: Handle<Image>,
    pub(crate) ribbon: Handle<Image>,
    /// A note's controls: going to its moment, which turned back is the way back from it,
    /// moving it up or down, and deleting it.
    pub(crate) goto: Handle<Image>,
    pub(crate) up: Handle<Image>,
    pub(crate) down: Handle<Image>,
    pub(crate) remove: Handle<Image>,
    /// An empty seat's mark and its card's dashed outline, in white, tinted with the
    /// seat's colour: the same in both themes.
    pub(crate) vacant: Handle<Image>,
    pub(crate) outline: Handle<Image>,
}

/// The dashed outline `outline`, white and tinted in `colour`, stretched round a box by its
/// dashes and not by their length.
pub(crate) fn dashes(outline: Handle<Image>, colour: Color) -> ImageNode {
    ImageNode::new(outline)
        .with_color(colour)
        .with_mode(NodeImageMode::Sliced(TextureSlicer {
            border: BorderRect::all(12.0),
            center_scale_mode: SliceScaleMode::Stretch,
            sides_scale_mode: SliceScaleMode::Tile { stretch_value: 1.0 },
            max_corner_scale: 1.0,
        }))
}

macro_rules! art {
    ($images:expr, $folder:literal, $name:literal) => {
        add(
            $images,
            include_bytes!(concat!("../art/", $folder, $name, ".png")),
            concat!($folder, $name),
        )
    };
}

/// The marks of the theme whose marks are in `$folder` of `window/art`.
macro_rules! drawn {
    ($images:expr, $folder:literal) => {
        Drawn {
            tokens: [
                art!($images, $folder, "token-gm"),
                art!($images, $folder, "token-npc"),
                art!($images, $folder, "token-you"),
                art!($images, $folder, "token-second"),
                art!($images, $folder, "token-third"),
                art!($images, $folder, "token-fourth"),
            ],
            attempt: art!($images, $folder, "attempt"),
            pass: art!($images, $folder, "pass"),
            withdrawal: art!($images, $folder, "withdrawal"),
            private: art!($images, $folder, "private"),
            said: art!($images, $folder, "said"),
            waiting: art!($images, $folder, "waiting"),
            question: art!($images, $folder, "question"),
            answer: art!($images, $folder, "answer"),
            heard: art!($images, $folder, "heard"),
            whisper: art!($images, $folder, "whisper"),
            outcome: art!($images, $folder, "outcome"),
            ended: art!($images, $folder, "ended"),
            not_yours: art!($images, $folder, "not-yours"),
            below: art!($images, $folder, "below"),
            end: art!($images, $folder, "end"),
            leave: art!($images, $folder, "leave"),
            journal: art!($images, $folder, "journal"),
            note: art!($images, $folder, "note"),
            keep: art!($images, $folder, "keep"),
            spine: art!($images, $folder, "spine"),
            ribbon: art!($images, $folder, "ribbon"),
            goto: art!($images, $folder, "goto"),
            up: art!($images, $folder, "up"),
            down: art!($images, $folder, "down"),
            remove: art!($images, $folder, "remove"),
            vacant: art!($images, "", "vacant"),
            outline: art!($images, "", "seat-outline"),
        }
    };
}

pub(crate) fn add(images: &mut Assets<Image>, bytes: &[u8], name: &str) -> Handle<Image> {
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
            dark: drawn!(images, ""),
            light: drawn!(images, "light/"),
            tray: crate::tray::Art::add(images),
        };
        app.insert_resource(marks);
    }

    pub(crate) fn of(&self, theme: Theme) -> &Drawn {
        match theme {
            Theme::Dark => &self.dark,
            Theme::Light => &self.light,
        }
    }
}

impl Drawn {
    pub(crate) fn token(&self, who: Who) -> Handle<Image> {
        self.tokens[match who {
            Who::Gm => 0,
            Who::Npc => 1,
            Who::Pc(index) => 2 + index.min(3),
        }]
        .clone()
    }
}

/// The colour of a speaker's name.
pub(crate) fn named(palette: &Palette, who: Who) -> Color {
    match who {
        Who::Gm => palette.ink,
        Who::Npc => palette.npc,
        Who::Pc(index) => palette.pcs[index.min(3)],
    }
}

/// The window's frame, behind the rail and the stream.
#[derive(Component)]
pub struct Frame;

/// The rail across the top.
#[derive(Component)]
pub struct Rail;

/// What scrolls: the stream's viewport.
#[derive(Component)]
pub struct Viewport;

/// The stream's column, one measure wide.
#[derive(Component)]
pub struct Stream;

/// The rail's edge, where the count of the entries below stands over the stream.
#[derive(Component)]
pub struct Edge;

/// Spawn the window's camera and frame.
pub fn frame(mut commands: Commands) {
    commands.spawn((Camera2d, IsDefaultUiCamera));
    commands
        .spawn((
            Frame,
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                ..default()
            },
        ))
        .with_children(|frame| {
            frame.spawn((Rail, rail(1.0)));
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
                .observe(reading::wheel)
                .with_children(|viewport| {
                    viewport.spawn((Stream, stream(1.0)));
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
            // Over the stream, hanging from the rail's lower edge, in the middle; only the
            // count in it takes the pointer.
            frame.spawn((Edge, edge_node(1.0), Pickable::IGNORE));
            // The sitting panel, at the upper right, over everything else.
            frame.spawn((
                Panel,
                Node {
                    display: Display::None,
                    ..default()
                },
            ));
        });
}

/// The rail at `scale`.
fn rail(scale: f32) -> Node {
    Node {
        width: percent(100),
        height: px(RAIL * scale),
        flex_shrink: 0.0,
        padding: UiRect::horizontal(px(19.0 * scale)),
        align_items: AlignItems::Center,
        column_gap: px(16.0 * scale),
        border: UiRect::bottom(px(1)),
        ..default()
    }
}

/// Where the count of the entries below hangs, from the rail's lower edge, at `scale`.
fn edge_node(scale: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        top: px(RAIL * scale - 1.0),
        left: px(0),
        right: px(0),
        justify_content: JustifyContent::Center,
        column_gap: px(8.0 * scale),
        ..default()
    }
}

/// The stream's column at the text size of `scale`: one measure wide, and narrower only in
/// a window narrower than that.
fn stream(scale: f32) -> Node {
    Node {
        width: percent(100),
        max_width: px(MEASURE * scale),
        flex_shrink: 0.0,
        flex_direction: FlexDirection::Column,
        row_gap: px(APART * scale),
        padding: UiRect {
            top: px(20.0 * scale),
            bottom: px(28.0 * scale),
            ..default()
        },
        ..default()
    }
}

/// Paint the frame, the rail and the stream's column in the window's look, and size them
/// at its scale, whenever it changes.
#[allow(clippy::type_complexity)] // A Bevy system's queries, each kept apart from the others.
pub fn paint(
    look: Res<Look>,
    mut clear: ResMut<ClearColor>,
    mut frame: Single<&mut BackgroundColor, (With<Frame>, Without<Rail>)>,
    rail: Single<(&mut BackgroundColor, &mut BorderColor, &mut Node), (With<Rail>, Without<Frame>)>,
    mut column: Single<&mut Node, (With<Stream>, Without<Rail>, Without<Edge>)>,
    mut edge: Single<&mut Node, (With<Edge>, Without<Rail>, Without<Stream>)>,
) {
    if !look.is_changed() {
        return;
    }
    let palette = look.theme.palette();
    let scale = look.scale();
    clear.0 = palette.background;
    frame.0 = palette.background;
    let (mut fill, mut line, mut node) = rail.into_inner();
    fill.0 = palette.rail;
    *line = BorderColor::all(palette.line);
    *node = self::rail(scale);
    **column = stream(scale);
    **edge = edge_node(scale);
}

/// Take what the table told the window.
pub fn hear(
    mut table: ResMut<Table>,
    mut shown: ResMut<Shown>,
    mut composer: ResMut<Composer>,
    mut rolling: ResMut<Rolling>,
    mut sitting: ResMut<Sitting>,
) {
    for heard in table.take() {
        match heard {
            Heard::Answered(answer) => composer.answered(answer),
            Heard::Chose(answer) => rolling.answered(answer),
            Heard::Stopped(answer) => sitting.answered(answer),
            Heard::BroughtBack(answer) => sitting.brought_back(answer),
            heard => shown.hear(heard),
        }
    }
}

/// Draw the rail and the stream again whenever what is shown, the window's look, the place
/// of the mark or the dice tray changes.
#[allow(clippy::too_many_arguments)] // A Bevy system: its parameters are what it reads and draws.
pub fn draw(
    mut commands: Commands,
    shown: Res<Shown>,
    look: Res<Look>,
    reading: Res<Reading>,
    rolling: Res<Rolling>,
    mut marked: Local<Option<usize>>,
    mut wide: Local<Option<f32>>,
    faces: Res<Faces>,
    marks: Res<Marks>,
    rail: Single<Entity, With<Rail>>,
    stream: Single<Entity, With<Stream>>,
    mut windows: Query<&mut Window>,
) {
    // The open tray reaches as far as the window's width lets it.
    let width = windows.iter().next().map(Window::width);
    if !shown.is_changed()
        && !look.is_changed()
        && *marked == reading.mark()
        && !rolling.is_changed()
        && *wide == width
    {
        return;
    }
    *marked = reading.mark();
    *wide = width;
    let shown = &*shown;
    let look = *look;
    // The rail and the stream are drawn at one scale.
    let draw = Drawing::new(&faces, &marks, look);
    if !shown.plays().is_empty() {
        for mut window in &mut windows {
            let title = format!("{} \u{2014} {}", shown.plays(), shown.scene());
            if window.title != title {
                window.title = title;
            }
        }
    }
    // How far the open tray reaches past the stream's measure on each side: as far as the
    // studies' tray does, but only into the gap before a panel.
    let column = MEASURE * draw.scale;
    let sides = width.map(|width| Sides::of(look, width));
    let room = sides.map_or(0.0, Sides::room);
    let reach = (crate::tray::REACH * column).min(room).max(0.0);
    let folded = sides.is_some_and(|sides| sides.folded);
    commands.entity(*rail).despawn_related::<Children>();
    commands
        .entity(*rail)
        .with_children(|rail| draw.rail(rail, shown, folded));
    commands.entity(*stream).despawn_related::<Children>();
    commands.entity(*stream).with_children(|stream| {
        draw.stream(stream, shown, reading.mark(), &rolling, reach);
    });
}

/// Draw the count of the entries below at the rail's edge again whenever it or the
/// window's look changes: nothing while the reader has read everything. Beside it, while the
/// reader is at a note's moment, stands the way back to where they were.
pub fn edge(
    mut commands: Commands,
    mut reading: ResMut<Reading>,
    look: Res<Look>,
    faces: Res<Faces>,
    marks: Res<Marks>,
    edge: Single<Entity, With<Edge>>,
) {
    let below = reading.below();
    if reading.edge_drawn() && !look.is_changed() {
        return;
    }
    reading.drew_edge(below);
    commands.entity(*edge).despawn_related::<Children>();
    let back = reading.visiting().is_some();
    if below == 0 && !back {
        return;
    }
    let draw = Drawing::new(&faces, &marks, *look);
    commands.entity(*edge).with_children(|edge| {
        if back {
            draw.back(edge);
        }
        if below > 0 {
            draw.new_below(edge, below);
        }
    });
}

/// Which part of one say an entry is.
#[derive(Clone, Copy)]
struct Part {
    /// It stands under the entry before it, without a margin of its own.
    joins: bool,
    /// No entry after it joins it.
    last: bool,
}

/// What the window is drawn with: its faces, the theme's marks and colours, and the scale
/// of the text size.
#[derive(Clone, Copy)]
pub(crate) struct Drawing<'a> {
    faces: &'a Faces,
    pub(crate) marks: &'a Drawn,
    /// For the tray's dice and stamps, the same in both themes.
    pub(crate) dice: &'a Marks,
    pub(crate) palette: &'static Palette,
    look: Look,
    pub(crate) scale: f32,
}

/// The faces' sizes and weights, at the selected direction's text size.
const TITLE: Set = Set::new(NAMES, 17.0, 600);
const CARD_NAME: Set = Set::new(NAMES, 13.5, 600);
pub(crate) const NAME: Set = Set::new(NAMES, 14.5, 600);
pub(crate) const SMALL: Set = Set::new(TABLE, 11.0, 400);
const CAPS: Set = Set::new(TABLE, 10.0, 700);
pub(crate) const SAID: Set = Set::new(SPOKEN, 17.5, 400);
/// What the window says of a beat that opened with nothing new, and of a whisper beside the PC.
const SAID_QUIETLY: Set = Set::new(SPOKEN, 14.5, 400).italic();
/// The size of a seat's token in the rail.
const CARD_TOKEN: f32 = 25.0;
/// The height of a line of what is said, at the selected direction's text size.
pub const LINE: f32 = SAID.size * 1.4;
const TOLD: Set = Set::new(TABLE, 13.0, 400);
/// That the owner's PC passes, which the GM alone is told.
const PASSES: Set = Set::new(TABLE, 12.0, 400);
/// The space between the stream's entries, and between the parts of one say.
const APART: f32 = 14.0;
const TOGETHER: f32 = 5.0;
/// Where the entries' content begins: past the margin, the token and their gaps.
const CONTENT: f32 = 196.0;
pub(crate) const NOTICE: Set = Set::new(NAMES, 16.0, 600);
/// The rail's controls of the look.
pub(crate) const KEY: Set = Set::new(TABLE, 11.0, 700);

/// Each option of the theme switch has one width, so the switch stands still whichever is
/// chosen and both themes have one layout.
const OPTION: f32 = 46.0;

impl<'a> Drawing<'a> {
    /// Drawing in `look`, with the window's faces and the marks of its theme.
    pub(crate) fn new(faces: &'a Faces, marks: &'a Marks, look: Look) -> Self {
        Self {
            faces,
            marks: marks.of(look.theme),
            dice: marks,
            palette: look.theme.palette(),
            look,
            scale: look.scale(),
        }
    }
}

impl Drawing<'_> {
    /// `size` logical pixels at the text size.
    pub(crate) fn px(&self, size: f32) -> Val {
        px(size * self.scale)
    }

    pub(crate) fn text(
        &self,
        parent: &mut ChildSpawnerCommands,
        set: Set,
        colour: Color,
        words: &str,
    ) {
        self.text_with(parent, set, colour, words, Justify::Left, 1.4);
    }

    pub(crate) fn text_with<'p>(
        &self,
        parent: &'p mut ChildSpawnerCommands,
        set: Set,
        colour: Color,
        words: &str,
        justify: Justify,
        height: f32,
    ) -> EntityCommands<'p> {
        let mut text = parent.spawn((
            Text::new(self.faces.shown(words)),
            set.scaled(self.scale).font(),
            TextColor(colour),
            TextLayout::justify(justify),
            LineHeight::RelativeToFont(height),
        ));
        if set.weight == CAPS.weight && set.family == TABLE {
            text.insert(LetterSpacing::Px(0.8 * self.scale));
        }
        text
    }

    fn caps(&self, parent: &mut ChildSpawnerCommands, colour: Color, words: &str) {
        self.text(parent, CAPS, colour, &words.to_uppercase());
    }

    /// `image`, a white mark, `size` square in `colour`.
    pub(crate) fn tinted(
        &self,
        parent: &mut ChildSpawnerCommands,
        image: Handle<Image>,
        size: f32,
        colour: Color,
    ) {
        parent.spawn((
            ImageNode::new(image).with_color(colour),
            Node {
                width: self.px(size),
                height: self.px(size),
                flex_shrink: 0.0,
                ..default()
            },
            Pickable::IGNORE,
        ));
    }

    /// A dashed outline in `colour` behind what `parent` holds, the size of the box it
    /// makes, as an empty seat's card and notice draw it.
    pub(crate) fn dashed(&self, parent: &mut ChildSpawnerCommands, colour: Color) {
        parent.spawn((
            dashes(self.marks.outline.clone(), colour),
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
    }

    pub(crate) fn image(&self, parent: &mut ChildSpawnerCommands, image: Handle<Image>, size: f32) {
        parent.spawn((
            ImageNode::new(image),
            Node {
                width: self.px(size),
                height: self.px(size),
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
                column_gap: self.px(6.0),
                ..default()
            })
            .with_children(|row| {
                self.image(row, mark, 13.0);
                self.caps(row, colour, words);
            });
    }

    fn rail(&self, rail: &mut ChildSpawnerCommands, shown: &Shown, folded: bool) {
        let palette = self.palette;
        // The scene and its beat, at the left; the seats in the middle; at the right, which
        // balances the left so the seats stand in the middle, the button that opens the
        // sitting panel while it is folded.
        rail.spawn(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            align_items: AlignItems::Center,
            column_gap: self.px(10.0),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|left| {
            // The scene's name stays on one line: where the seats leave it too little room,
            // as in the smallest window at the largest steps, its end is cut, and the beat
            // stays whole.
            // The place the owner's PC is in stands close under it, cut the same way: the
            // beat's rule in the stream has it whole.
            left.spawn(Node {
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|name| {
                let one_line = || TextLayout::new(Justify::Left, LineBreak::NoWrap);
                self.text_with(name, TITLE, palette.ink, shown.scene(), Justify::Left, 1.2)
                    .insert(one_line());
                if let Some(place) = shown.place() {
                    self.place(name, place, 1.2).insert(one_line());
                }
            });
            if let Some(beat) = shown.beat() {
                left.spawn((
                    Node {
                        padding: UiRect::axes(self.px(6.0), self.px(2.0)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(self.px(4.0)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BorderColor::all(palette.line),
                ))
                .with_children(|chip| self.caps(chip, palette.soft, &format!("Beat {beat}")));
            }
        });
        rail.spawn(Node {
            column_gap: self.px(8.0),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|cards| {
            // The owner's own card stands out while the table asks something of them.
            let asks = shown.asks_the_owner();
            for card in shown.rail() {
                self.card(cards, &card, card.you && asks);
            }
        });
        rail.spawn(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            justify_content: JustifyContent::FlexEnd,
            align_items: AlignItems::Center,
            column_gap: self.px(14.0),
            ..default()
        })
        .with_children(|right| {
            if folded {
                // Marked while a seat is missing.
                self.key(right, Act::Open, palette.ink, shown.missing());
            }
        });
    }

    /// A key of the window's own: its words in a hairline outline, which the pointer
    /// presses. `marked`, it has the mark of an empty seat in the open colour, as the
    /// folded panel's button has while a seat is missing.
    pub(crate) fn key(
        &self,
        parent: &mut ChildSpawnerCommands,
        act: Act,
        ink: Color,
        marked: bool,
    ) {
        let edge = if marked {
            self.palette.open
        } else {
            self.palette.line
        };
        let mut key = parent.spawn((
            act,
            Node {
                align_items: AlignItems::Center,
                column_gap: self.px(5.0),
                padding: UiRect::axes(self.px(10.0), self.px(3.0)),
                border: UiRect::all(px(if marked { 1.5 } else { 1.0 })),
                border_radius: BorderRadius::all(self.px(5.0)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(self.palette.card),
            BorderColor::all(edge),
        ));
        if marked {
            key.insert(crate::sitting::Marked);
        }
        // It opens the panel the look's controls stand in, folded.
        if act == Act::Open {
            key.observe(crate::journal::keeps_focus_in_writing);
        }
        key.observe(crate::sitting::press).with_children(|key| {
            if marked {
                self.tinted(key, self.marks.vacant.clone(), 14.0, self.palette.open);
            }
            // Words, not capitals: set without the capitals' spacing.
            self.text_with(key, KEY, ink, act.label(), Justify::Center, 1.4)
                .insert((Pickable::IGNORE, LetterSpacing::Px(0.0)));
        });
    }

    /// The text size, with a key each way, and the theme switch, across `row`, apart. Each
    /// of them also keeps the folded panel they stand in open.
    pub(crate) fn look(&self, row: &mut ChildSpawnerCommands) {
        let palette = self.palette;
        row.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: self.px(5.0),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|size| {
            self.text(size, SMALL, palette.soft, "Text");
            for (control, at_its_end) in [
                (Control::Smaller, self.look.smallest()),
                (Control::Larger, self.look.largest()),
            ] {
                // A key that can go no further is written soft.
                let ink = if at_its_end {
                    palette.soft
                } else {
                    palette.ink
                };
                size.spawn((
                    control,
                    Node {
                        padding: UiRect::axes(self.px(7.0), self.px(2.0)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(self.px(5.0)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BorderColor::all(palette.line),
                ))
                .observe(look::press)
                .observe(crate::journal::keeps_focus_in_writing)
                .observe(crate::sitting::kept_open)
                .with_children(|key| self.control_label(key, KEY, ink, control));
            }
        });
        row.spawn(Node {
            flex_grow: 1.0,
            ..default()
        });
        row.spawn((
            Node {
                padding: UiRect::all(self.px(2.0)),
                column_gap: self.px(1.0),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(self.px(7.0)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(palette.field),
            BorderColor::all(palette.line),
        ))
        .with_children(|switch| {
            for (control, theme) in [(Control::Light, Theme::Light), (Control::Dark, Theme::Dark)] {
                let chosen = self.look.theme == theme;
                let (fill, ink, weight) = if chosen {
                    (palette.accent, palette.on_accent, 700)
                } else {
                    (Color::NONE, palette.soft, 400)
                };
                switch
                    .spawn((
                        control,
                        Node {
                            width: self.px(OPTION),
                            padding: UiRect::vertical(self.px(3.0)),
                            border_radius: BorderRadius::all(self.px(5.0)),
                            justify_content: JustifyContent::Center,
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(fill),
                    ))
                    .observe(look::press)
                    .observe(crate::journal::keeps_focus_in_writing)
                    .observe(crate::sitting::kept_open)
                    .with_children(|option| {
                        self.control_label(option, KEY.weighing(weight), ink, control);
                    });
            }
        });
    }

    /// A control's words, which the pointer passes through to the control.
    fn control_label(
        &self,
        control: &mut ChildSpawnerCommands,
        set: Set,
        ink: Color,
        which: Control,
    ) {
        self.text_with(control, set, ink, which.label(), Justify::Center, 1.4)
            .insert(Pickable::IGNORE);
    }

    /// The name of the place the window's PC is in, or was in as a beat opened: words, not
    /// capitals, in the colour of what is the owner's now.
    fn place<'p>(
        &self,
        parent: &'p mut ChildSpawnerCommands,
        place: &str,
        height: f32,
    ) -> EntityCommands<'p> {
        let open = self.palette.open;
        let mut name = self.text_with(parent, KEY, open, place, Justify::Center, height);
        name.insert(LetterSpacing::Px(0.0));
        name
    }

    /// The card of a seat in the rail, which stands out while it `asks` for the owner. That of a companion
    /// elsewhere has no ground and no edge, and its token and name are faded.
    fn card(&self, cards: &mut ChildSpawnerCommands, card: &Card, asks: bool) {
        let palette = self.palette;
        // An empty seat's card turns to a dashed outline in the seat's colour, with the
        // mark of a vacant seat in place of its token.
        let empty = card.away.is_some_and(Presence::missing);
        let colour = named(palette, card.who);
        let (fill, edge, width) = if empty {
            (Color::NONE, Color::NONE, 0.0)
        } else if card.elsewhere {
            (Color::NONE, Color::NONE, 1.0)
        } else if asks {
            (palette.card, palette.open, 1.5)
        } else {
            (palette.card, Color::NONE, 1.0)
        };
        cards
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(8.0),
                    padding: UiRect::axes(self.px(10.0), self.px(5.0)),
                    border: UiRect::all(px(width)),
                    border_radius: BorderRadius::all(self.px(6.0)),
                    ..default()
                },
                BackgroundColor(fill),
                BorderColor::all(edge),
            ))
            .with_children(|inside| {
                if empty {
                    self.dashed(inside, colour);
                    self.tinted(inside, self.marks.vacant.clone(), CARD_TOKEN, colour);
                } else {
                    let strength = if card.elsewhere {
                        palette.elsewhere
                    } else {
                        1.0
                    };
                    let faded = Color::WHITE.with_alpha(strength);
                    self.tinted(inside, self.marks.token(card.who), CARD_TOKEN, faded);
                }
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
                        let ink = if card.elsewhere {
                            palette.soft
                        } else if empty {
                            colour
                        } else {
                            palette.ink
                        };
                        self.text(words, CARD_NAME, ink, &name);
                        words
                            .spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: self.px(4.0),
                                min_height: self.px(14.0),
                                ..default()
                            })
                            .with_children(|status| {
                                // The outline and the bold words say what the owner owes.
                                match card.mark {
                                    Mark::Owed if asks => {}
                                    Mark::Said => self.image(status, self.marks.said.clone(), 10.0),
                                    Mark::Owed => {
                                        self.image(status, self.marks.waiting.clone(), 10.0);
                                    }
                                    Mark::None => {}
                                }
                                let tone = if empty {
                                    colour
                                } else if asks {
                                    palette.open
                                } else {
                                    palette.soft
                                };
                                let weight = if empty || asks { 700 } else { 400 };
                                let set = SMALL.weighing(weight);
                                self.text_with(status, set, tone, &card.status, Justify::Left, 1.4)
                                    .insert(LetterSpacing::Px(0.0));
                            });
                    });
            });
    }

    fn stream(
        &self,
        stream: &mut ChildSpawnerCommands,
        shown: &Shown,
        mark: Option<usize>,
        rolling: &Rolling,
        reach: f32,
    ) {
        let palette = self.palette;
        let called = crate::tray::called(shown);
        let marked = |at: usize| mark == Some(at);
        // The mark before the unread parts what it stands between.
        let goes_on = |item: &Item, at: usize| {
            matches!(item, Item::Line(line) if line.stands.joins) && !marked(at)
        };
        let items = shown.stream();
        for (index, item) in items.iter().enumerate() {
            // A roll stands in its check's tray, and the mark before an unread roll stands
            // before the tray. An answer stands under its question.
            let answers =
                |item: &Item| matches!(item, Item::Line(line) if line.kind == Kind::Answer);
            if called.iter().any(|check| check.roll == Some(index))
                || (answers(item) && goes_on(item, index))
            {
                continue;
            }
            let tray = called.iter().find(|check| check.check == index);
            if marked(index) || tray.is_some_and(|tray| tray.roll.is_some_and(marked)) {
                self.unread(stream);
            }
            let entry = Entry(index);
            match (item, tray) {
                (_, Some(tray)) => self.tray(stream, tray, rolling, reach),
                (
                    Item::Beat {
                        number,
                        place,
                        quiet,
                    },
                    None,
                ) => self.rule(stream, entry, *number, place.as_deref(), *quiet),
                (Item::Line(line), None) => {
                    let answer = items
                        .get(index + 1)
                        .filter(|next| answers(next) && goes_on(next, index + 1));
                    let answer = answer.and_then(|next| match next {
                        Item::Line(answer) => Some(answer.as_ref()),
                        Item::Beat { .. } => None,
                    });
                    let last = !items
                        .get(index + 1)
                        .is_some_and(|next| !answers(next) && goes_on(next, index + 1));
                    let part = Part {
                        joins: goes_on(item, index),
                        last,
                    };
                    self.line(stream, entry, line, part, answer);
                }
            }
        }
        // What the table asks of the seat stands in the composer, and so does what it waits
        // for once the seat has had its say, whether the composer shows the say had or a
        // question, or while its check waits at the tray.
        if !matches!(Form::of(shown, None), Form::Had(_) | Form::Check(_)) {
            for waiting in shown.waits_at_the_end() {
                self.waits(stream, &waiting, palette.line, palette.soft);
            }
        }
        if let Some(notice) = shown.notice() {
            self.notice(stream, &notice);
        }
    }

    /// The rule across the stream where a beat opens, with the place the window's PC was in,
    /// and under it, where the entries' content stands, that nothing changed for them if the
    /// beat opened `quiet`.
    fn rule(
        &self,
        stream: &mut ChildSpawnerCommands,
        entry: Entry,
        number: u64,
        place: Option<&str>,
        quiet: bool,
    ) {
        let palette = self.palette;
        stream
            .spawn((
                entry,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: self.px(14.0),
                    margin: UiRect::top(self.px(6.0)),
                    ..default()
                },
            ))
            .with_children(|opens| {
                opens
                    .spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: self.px(12.0),
                        ..default()
                    })
                    .with_children(|rule| {
                        // A place with a long name leaves the rule a stub at each end, and
                        // its name takes more lines.
                        let line = || {
                            (
                                Node {
                                    flex_grow: 1.0,
                                    min_width: self.px(24.0),
                                    height: px(1),
                                    ..default()
                                },
                                BackgroundColor(palette.line),
                            )
                        };
                        rule.spawn(line());
                        rule.spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: self.px(7.0),
                            ..default()
                        })
                        .with_children(|names| {
                            names
                                .spawn(Node {
                                    flex_shrink: 0.0,
                                    ..default()
                                })
                                .with_children(|beat| {
                                    self.caps(beat, palette.soft, &format!("Beat {number}"));
                                });
                            if let Some(place) = place {
                                self.place(names, place, 1.4);
                            }
                        });
                        rule.spawn(line());
                    });
                if quiet {
                    opens
                        .spawn(Node {
                            margin: UiRect::left(self.px(CONTENT)),
                            ..default()
                        })
                        .with_children(|under| {
                            self.text(under, SAID_QUIETLY, palette.soft, crate::shown::QUIET);
                        });
                }
            });
    }

    /// The mark where the unread entries begin: a rule as a beat's, in the colour of what
    /// asks for the owner, with the studies' words.
    fn unread(&self, stream: &mut ChildSpawnerCommands) {
        let open = self.palette.open;
        stream
            .spawn((
                Unread,
                Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(12.0),
                    margin: UiRect::vertical(self.px(4.0)),
                    ..default()
                },
            ))
            .with_children(|mark| {
                let line = || {
                    (
                        Node {
                            flex_grow: 1.0,
                            height: px(2),
                            ..default()
                        },
                        BackgroundColor(open),
                    )
                };
                mark.spawn(line());
                self.caps(mark, open, reading::MARK);
                mark.spawn(line());
            });
    }

    /// The count of the entries below, hanging from the rail's edge as a tab of the rail,
    /// with an arrow down to them: pressed, it takes the reader there.
    fn new_below(&self, edge: &mut ChildSpawnerCommands, count: usize) {
        let palette = self.palette;
        edge.spawn((
            NewBelow,
            Node {
                align_items: AlignItems::Center,
                column_gap: self.px(6.0),
                padding: UiRect::new(self.px(12.0), self.px(12.0), self.px(4.0), self.px(5.0)),
                border: UiRect {
                    left: px(1),
                    right: px(1),
                    bottom: px(1),
                    top: px(0),
                },
                border_radius: BorderRadius::bottom(self.px(8.0)),
                ..default()
            },
            BackgroundColor(palette.rail),
            BorderColor::all(palette.open),
        ))
        .observe(reading::press)
        .with_children(|tab| {
            tab.spawn((
                ImageNode::new(self.marks.below.clone()),
                Node {
                    width: self.px(12.0),
                    height: self.px(12.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                Pickable::IGNORE,
            ));
            let words = reading::below(count).to_uppercase();
            self.text_with(tab, KEY, palette.open, &words, Justify::Left, 1.4)
                .insert(Pickable::IGNORE);
        });
    }

    /// The way back from a note's moment to where the reader was, hanging from the rail's
    /// edge as a tab of the rail, with the arrow that went there turned back.
    fn back(&self, edge: &mut ChildSpawnerCommands) {
        let palette = self.palette;
        edge.spawn((
            Back,
            Node {
                align_items: AlignItems::Center,
                column_gap: self.px(6.0),
                padding: UiRect::new(self.px(12.0), self.px(12.0), self.px(4.0), self.px(5.0)),
                border: UiRect {
                    left: px(1),
                    right: px(1),
                    bottom: px(1),
                    top: px(0),
                },
                border_radius: BorderRadius::bottom(self.px(8.0)),
                ..default()
            },
            BackgroundColor(palette.rail),
            BorderColor::all(palette.line),
        ))
        .observe(reading::press_back)
        .with_children(|tab| {
            tab.spawn((
                ImageNode {
                    flip_x: true,
                    ..ImageNode::new(self.marks.goto.clone())
                },
                Node {
                    width: self.px(12.0),
                    height: self.px(12.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                Pickable::IGNORE,
            ));
            let words = reading::BACK_WORDS.to_uppercase();
            self.text_with(tab, KEY, palette.ink, &words, Justify::Left, 1.4)
                .insert(Pickable::IGNORE);
        });
    }

    /// An entry: who and what kind of thing in the margin, and beside it what was said, or under
    /// the entry before it if its `part` joins that one. The `answer` to a question stands with
    /// it.
    fn line(
        &self,
        stream: &mut ChildSpawnerCommands,
        entry: Entry,
        line: &Line,
        part: Part,
        answer: Option<&Line>,
    ) {
        let Part { joins, last } = part;
        // The table's mark over an outcome stands close over the outcome's first passage, and
        // the parts of a say close under each other.
        let closer = self.px(TOGETHER - APART);
        let heads = line.kind == Kind::Outcome && line.stands.under.is_none();
        stream
            .spawn((
                entry,
                Node {
                    width: percent(100),
                    flex_direction: FlexDirection::Column,
                    margin: UiRect {
                        top: if joins { closer } else { px(0) },
                        bottom: if heads { closer } else { px(0) },
                        ..default()
                    },
                    ..default()
                },
            ))
            .with_children(|entry_| {
                if let Some(above) = &line.stands.above {
                    self.above(entry_, above);
                }
                entry_
                    .spawn(Node {
                        width: percent(100),
                        padding: UiRect::left(if joins || heads {
                            self.px(CONTENT)
                        } else {
                            px(0)
                        }),
                        ..default()
                    })
                    .with_children(|row| {
                        if !joins && !heads {
                            self.margin(row, line, last);
                        }
                        row.spawn(Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            min_width: px(0),
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|content| self.framed(content, entry.0, line, answer));
                    });
            });
    }

    /// Who an entry is from, in its margin, with what stands under the name, and the token. The
    /// token of somebody heard from another place is faded. What stands under the name reaches
    /// down beside the parts that follow, unless this is the `last`.
    fn margin(&self, row: &mut ChildSpawnerCommands, line: &Line, last: bool) {
        let palette = self.palette;
        let asks = line.kind == Kind::Question && line.stands.between;
        row.spawn(Node {
            width: self.px(150.0),
            height: if last { Val::Auto } else { px(0) },
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            padding: UiRect::top(self.px(2.0)),
            ..default()
        })
        .with_children(|margin| {
            let ink = if asks {
                palette.question
            } else {
                named(palette, line.who)
            };
            self.text_with(margin, NAME, ink, &line.stands.name, Justify::Right, 1.3);
            if let Some(under) = &line.stands.under {
                self.text_with(margin, SMALL, palette.soft, under, Justify::Right, 1.3);
            }
        });
        let token = if asks {
            self.marks.question.clone()
        } else {
            self.marks.token(line.who)
        };
        let strength = if line.stands.sign == Some(Sign::Heard) && line.who != Who::Gm {
            palette.heard
        } else {
            1.0
        };
        row.spawn((
            ImageNode::new(token).with_color(Color::WHITE.with_alpha(strength)),
            Node {
                width: self.px(22.0),
                height: self.px(22.0),
                flex_shrink: 0.0,
                margin: UiRect {
                    left: self.px(10.0),
                    right: self.px(14.0),
                    top: self.px(2.0),
                    ..default()
                },
                ..default()
            },
        ));
    }

    /// What stands above a passage where an outcome and what is not part of it meet, over the
    /// content.
    fn above(&self, entry: &mut ChildSpawnerCommands, above: &Above) {
        match above {
            Above::Break => {
                entry.spawn((
                    Node {
                        height: px(1),
                        margin: UiRect {
                            left: self.px(CONTENT),
                            top: self.px(4.0),
                            bottom: self.px(APART),
                            ..default()
                        },
                        ..default()
                    },
                    BackgroundColor(self.palette.line),
                ));
            }
            Above::Follows(label) => {
                entry
                    .spawn(Node {
                        margin: UiRect {
                            left: self.px(CONTENT),
                            bottom: self.px(TOGETHER),
                            ..default()
                        },
                        ..default()
                    })
                    .with_children(|over| {
                        let mark = self.marks.outcome.clone();
                        self.label(over, mark, self.palette.soft, label);
                    });
            }
        }
    }

    /// What the entry at `index` says, in the broken outline when it does not reach everyone
    /// there, with the `answer` to it when it is a question.
    fn framed(
        &self,
        content: &mut ChildSpawnerCommands,
        index: usize,
        line: &Line,
        answer: Option<&Line>,
    ) {
        let palette = self.palette;
        let Some(frame) = &line.stands.frame else {
            self.signed(content, index, line);
            return;
        };
        let between = line.stands.between;
        let (edge, fill) = if between {
            (palette.question, palette.question_fill)
        } else {
            (palette.soft, Color::NONE)
        };
        content
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: self.px(2.0),
                    padding: UiRect::new(self.px(10.0), self.px(10.0), self.px(6.0), self.px(6.0)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(fill),
            ))
            .with_children(|private| {
                self.dashed(private, edge);
                self.label(private, self.marks.private.clone(), palette.soft, frame);
                if !between {
                    self.signed(private, index, line);
                    return;
                }
                self.exchanged(private, index, line);
                if let Some(answer) = answer {
                    private
                        .spawn((Entry(index + 1), Node::default()))
                        .with_children(|under| self.exchanged(under, index + 1, answer));
                }
            });
    }

    /// The words at `index` that pass between the owner and the GM, the reply to them behind the
    /// mark of an answer.
    fn exchanged(&self, parent: &mut ChildSpawnerCommands, index: usize, line: &Line) {
        let palette = self.palette;
        let label = |parent: &mut ChildSpawnerCommands| {
            if let Some(label) = line.label.as_deref().filter(|_| line.stands.labelled) {
                self.caps(parent, palette.question, label);
            }
        };
        if matches!(line.kind, Kind::Question | Kind::Clarification) {
            label(parent);
            self.said(parent, SAID, palette.ink, index, &line.text);
            return;
        }
        self.beside(parent, self.marks.answer.clone(), 13.0, |words| {
            // Its question does not stand over it, and the one that does may be another.
            if let Some(asked) = &line.stands.asked {
                let asked = format!("You asked: {asked}");
                self.text(words, SAID_QUIETLY, palette.soft, &asked);
            }
            label(words);
            self.said(words, SAID.italic(), palette.ink, index, &line.text);
        });
    }

    /// `mark`, let down to the middle of the first line of what `words` puts beside it.
    fn beside(
        &self,
        parent: &mut ChildSpawnerCommands,
        mark: Handle<Image>,
        size: f32,
        words: impl FnOnce(&mut ChildSpawnerCommands),
    ) {
        parent
            .spawn(Node {
                width: percent(100),
                column_gap: self.px(7.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    ImageNode::new(mark),
                    Node {
                        width: self.px(size),
                        height: self.px(size),
                        flex_shrink: 0.0,
                        margin: UiRect::top(self.px((LINE - size) / 2.0)),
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
                .with_children(words);
            });
    }

    /// The drawn mark of `sign`.
    pub(crate) fn sign(&self, sign: Sign) -> Handle<Image> {
        match sign {
            Sign::Heard => self.marks.heard.clone(),
            Sign::Whisper => self.marks.whisper.clone(),
        }
    }

    /// What the entry at `index` says, behind the mark that it was heard from another place or is
    /// a whisper not made out.
    fn signed(&self, content: &mut ChildSpawnerCommands, index: usize, line: &Line) {
        match line.stands.sign {
            Some(sign @ Sign::Heard) => self.beside(content, self.sign(sign), 20.0, |words| {
                self.content(words, index, line);
            }),
            Some(sign @ Sign::Whisper) => {
                self.beside(content, self.sign(sign), 20.0, |words| {
                    words
                        .spawn(Node {
                            min_height: self.px(LINE),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|words| {
                            let soft = self.palette.soft;
                            self.said(words, SAID_QUIETLY, soft, index, &line.text);
                        });
                });
            }
            None => self.content(content, index, line),
        }
    }

    /// What an entry says, as its kind shows it: the entry at `index` of the seat's history.
    fn content(&self, content: &mut ChildSpawnerCommands, index: usize, line: &Line) {
        let palette = self.palette;
        let label = line.label.as_deref().unwrap_or_default();
        match line.kind {
            // Its frame says what it is.
            Kind::Hidden => {
                self.said(content, SAID.italic(), palette.ink, index, &line.text);
            }
            Kind::Attempt | Kind::Withdrawal => {
                let (mark, edge) = if line.kind == Kind::Withdrawal {
                    (self.marks.withdrawal.clone(), palette.soft)
                } else {
                    (self.marks.attempt.clone(), palette.accent)
                };
                content
                    .spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: self.px(3.0),
                            padding: UiRect::axes(self.px(12.0), self.px(8.0)),
                            border: UiRect::left(px(3)),
                            border_radius: BorderRadius::all(px(4)),
                            ..default()
                        },
                        BackgroundColor(palette.strip),
                        BorderColor::all(edge),
                    ))
                    .with_children(|strip| {
                        self.label(strip, mark, edge, label);
                        self.said(strip, SAID.italic(), palette.ink, index, &line.text);
                    });
            }
            Kind::Pass if line.sees.is_some() && line.stands.frame.is_none() => {
                content
                    .spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: self.px(6.0),
                        min_height: self.px(LINE),
                        ..default()
                    })
                    .with_children(|pass| {
                        self.image(pass, self.marks.pass.clone(), 14.0);
                        let words = format!("{label}. {TOLD_THE_GM}.");
                        self.text(pass, PASSES, palette.soft, &words);
                    });
            }
            Kind::Pass => {
                self.label(content, self.marks.pass.clone(), palette.soft, label);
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
                            row_gap: self.px(3.0),
                            padding: UiRect::axes(self.px(12.0), self.px(8.0)),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(6)),
                            ..default()
                        },
                        BackgroundColor(palette.question_fill),
                        BorderColor::all(palette.question),
                    ))
                    .with_children(|box_| {
                        self.label(box_, mark, palette.question, label);
                        let set = if asks { SAID } else { SAID.italic() };
                        self.said(box_, set, palette.ink, index, &line.text);
                    });
            }
            // A check and its roll stand in the dice tray (`tray`); this is only for one
            // whose check the seat's history does not hold.
            Kind::Check | Kind::Roll => {
                content
                    .spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: self.px(6.0),
                            padding: UiRect::axes(self.px(14.0), self.px(10.0)),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(8)),
                            ..default()
                        },
                        BackgroundColor(tray::FILL),
                        BorderColor::all(tray::EDGE),
                    ))
                    .with_children(|felt| {
                        self.caps(felt, tray::LABEL, label);
                        self.said(felt, TOLD, tray::TEXT, index, &line.text);
                    });
            }
            Kind::Outcome => {
                self.label(content, self.marks.outcome.clone(), palette.soft, label);
            }
            Kind::Said
            | Kind::Opening
            | Kind::Narration
            | Kind::Speech
            | Kind::Words
            | Kind::Whisper
            | Kind::Whispering
            | Kind::Goes
            | Kind::Hides
            | Kind::Notices => {
                self.said(content, SAID, palette.ink, index, &line.text);
            }
        }
    }

    /// What the entry at `index` says, in words the owner can select.
    fn said(
        &self,
        parent: &mut ChildSpawnerCommands,
        set: Set,
        colour: Color,
        index: usize,
        words: &str,
    ) {
        self.text_with(parent, set, colour, words, Justify::Left, 1.4)
            .insert(crate::selection::Said {
                entry: index,
                text: self.faces.shown(words),
            });
    }

    /// What the table waits for, at the stream's end.
    fn waits(&self, stream: &mut ChildSpawnerCommands, words: &str, edge: Color, ink: Color) {
        stream
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(10.0),
                    padding: UiRect::axes(self.px(14.0), self.px(9.0)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(8)),
                    margin: UiRect::left(self.px(CONTENT)),
                    ..default()
                },
                BackgroundColor(self.palette.card),
                BorderColor::all(edge),
            ))
            .with_children(|row| {
                self.image(row, self.marks.waiting.clone(), 16.0);
                self.text(row, TOLD, ink, words);
            });
    }

    fn notice(&self, stream: &mut ChildSpawnerCommands, notice: &Notice) {
        let palette = self.palette;
        let (mark, edge) = if notice.ended {
            (self.marks.ended.clone(), palette.soft)
        } else {
            (self.marks.not_yours.clone(), palette.accent)
        };
        stream
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: self.px(14.0),
                    padding: UiRect::axes(self.px(18.0), self.px(14.0)),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(8)),
                    margin: UiRect::top(self.px(6.0)),
                    ..default()
                },
                BackgroundColor(palette.card),
                BorderColor::all(edge),
            ))
            .with_children(|card| {
                self.image(card, mark, 28.0);
                card.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: self.px(4.0),
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    ..default()
                })
                .with_children(|words| {
                    self.text(words, NOTICE, palette.ink, &notice.title);
                    self.text(words, TOLD, palette.soft, &notice.body);
                });
            });
    }
}
