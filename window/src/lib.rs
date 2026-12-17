//! Campaign's window: the owner's own seat at the running table, shown as the selected
//! direction draws it. The console's `/window` starts it with the launch file it wrote;
//! the window joins the table with that file's credential and plays the owner's seat, so
//! the console does not, until the window closes. It opens full screen, or maximized as the
//! owner left it, and shows the conversation, in the theme and at the text size the owner
//! chooses from its sitting panel and keyboard, at the approved studies' share of the window; it keeps the reader's
//! place in it, which the wheel and the keyboard move; its composer has the seat's say. On
//! a display it sleeps between frames, and its input and the table's answers wake it. With
//! `--agent-seat` it sits an agent at the same window without a display, through the
//! shared agent seat.

pub mod chords;
pub mod composer;
pub mod drafts;
pub mod draw;
pub mod faces;
pub mod journal;
pub mod kept;
pub mod look;
pub mod reading;
pub mod seat;
pub mod selection;
pub mod shown;
pub mod sitting;
pub mod table;
pub mod theme;
pub mod tray;

use bevy::prelude::*;
use bevy::window::WindowResizeConstraints;
use bevy::winit::{UpdateMode, WinitSettings};
use std::path::PathBuf;
use std::time::Duration;
use unfolded_tabletop::agent_transport::Waker;
use unfolded_tabletop::capture;
use unfolded_tabletop::seat::start::{self, Start};

/// How the window was asked to start.
#[derive(Debug, PartialEq)]
pub struct Options {
    pub launch: PathBuf,
    /// Sit an agent at the window without a display, held on this socket when one is given.
    pub seat: Option<SeatOptions>,
    /// Whether the table's answers wake the window on a display. Only the control run of
    /// the real-window route (`scripts/real-window`) turns this off, to show that nothing
    /// else draws the sleeping window.
    pub woken: bool,
}

#[derive(Debug, PartialEq)]
pub struct SeatOptions {
    pub socket: Option<PathBuf>,
    pub size: UVec2,
}

pub const USAGE: &str = "Usage: campaign-window --launch FILE [--without-waker | --agent-seat \
                         [--socket PATH] [--seat-size WIDTHxHEIGHT]]";

impl Options {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut launch = None;
        let mut woken = true;
        let mut seated = false;
        let mut socket = None;
        let mut size = draw::SMALLEST;
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let mut value = |name: &str| {
                args.next()
                    .ok_or_else(|| format!("{name} needs a value. {USAGE}"))
            };
            match arg.as_str() {
                "--launch" => launch = Some(PathBuf::from(value("--launch")?)),
                "--without-waker" => woken = false,
                "--agent-seat" => seated = true,
                "--socket" => socket = Some(PathBuf::from(value("--socket")?)),
                "--seat-size" => size = seat_size(&value("--seat-size")?)?,
                other => return Err(format!("{other} is no option of the window. {USAGE}")),
            }
        }
        let launch = launch.ok_or_else(|| format!("The window needs --launch. {USAGE}"))?;
        if !seated && socket.is_some() {
            return Err(format!("--socket is for --agent-seat. {USAGE}"));
        }
        if seated && !woken {
            return Err(format!(
                "--without-waker is for the window on a display: the agent seat runs the \
                 window's frames itself. {USAGE}"
            ));
        }
        Ok(Self {
            launch,
            seat: seated.then_some(SeatOptions { socket, size }),
            woken,
        })
    }
}

fn seat_size(value: &str) -> Result<UVec2, String> {
    let parsed = value
        .split_once('x')
        .and_then(|(width, height)| Some(UVec2::new(width.parse().ok()?, height.parse().ok()?)));
    match parsed {
        Some(size) if size.x >= draw::SMALLEST.x && size.y >= draw::SMALLEST.y => Ok(size),
        Some(_) => Err(format!(
            "The window supports {}\u{d7}{} and larger, not {value}.",
            draw::SMALLEST.x,
            draw::SMALLEST.y
        )),
        None => Err(format!("--seat-size takes WIDTHxHEIGHT, not {value}.")),
    }
}

/// The marker of the seat the launching command started, and its words for a window
/// that did not hear from the table in time.
const START: Start = Start::new("CAMPAIGN_WINDOW_SEAT_DETACHED", |_, limit| {
    format!(
        "The window did not hear from the table within {} seconds.",
        limit.as_secs()
    )
})
.admission(Duration::from_secs(60));

/// Run the window as `options` asks, until it closes.
pub fn run(options: Options) -> Result<(), String> {
    let launch = table::Launch::read(&options.launch)?;
    match options.seat {
        None => {
            let mut app = window(launch, options.woken);
            app.run();
            Ok(())
        }
        Some(seat) => START.run(seat.socket.as_deref(), || {
            let app = seated(launch, seat.size);
            Ok(start::Table::new(app, seat::Seated))
        }),
    }
}

/// The window on the owner's desktop, which the table's answers wake when `woken`.
fn window(launch: table::Launch, woken: bool) -> App {
    let (kept, look) = look_of(&launch);
    let mut app = App::new();
    // It opens full screen, or maximized, as the owner left it; this size is the one a
    // maximized window returns to when the owner makes it smaller.
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: format!("{} \u{2014} Campaign", launch.seat),
            resolution: (1440, 900).into(),
            resize_constraints: WindowResizeConstraints {
                min_width: draw::SMALLEST.x as f32,
                min_height: draw::SMALLEST.y as f32,
                ..default()
            },
            ..look::window(look)
        }),
        ..default()
    }));
    app.add_systems(Update, (look::screen.after(look::keys), redrawn));
    // The window sleeps until something happens to it: input, a change to the window, or
    // the table telling it something, which wakes it through the shared window waker. No
    // frame runs on a timer, so an idle window draws nothing, and the real-window route's
    // control shows that nothing but the waker draws a new entry.
    app.insert_resource(WinitSettings {
        focused_mode: UpdateMode::reactive(Duration::MAX),
        unfocused_mode: UpdateMode::reactive_low_power(Duration::MAX),
    });
    let waker = woken
        .then(|| unfolded_tabletop::agent_transport::window_waker(app.world()))
        .flatten();
    shared(&mut app, launch, waker, (kept, look));
    app
}

/// How long the window on the desktop goes on drawing after it changes size, comes back to
/// the front or is uncovered.
const REDRAWN: Duration = Duration::from_millis(500);

/// Go on drawing for a moment after the window changes size, comes back to the front or is
/// uncovered. On the owner's desktop, through XWayland, a full-screen window brought back
/// after F11 was left black until the next input: the frame it drew on coming back was lost,
/// and a sleeping window draws no other (#106).
fn redrawn(
    mut resized: MessageReader<bevy::window::WindowResized>,
    mut focused: MessageReader<bevy::window::WindowFocused>,
    mut occluded: MessageReader<bevy::window::WindowOccluded>,
    time: Res<Time<Real>>,
    mut until: Local<Duration>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    let changed = resized.read().count() + focused.read().count() + occluded.read().count();
    if changed > 0 {
        *until = time.elapsed() + REDRAWN;
    }
    if time.elapsed() < *until {
        redraw.write(bevy::window::RequestRedraw);
    }
}

/// The window without a display, for the agent seat, at `size` logical pixels.
fn seated(launch: table::Launch, size: UVec2) -> App {
    let look = look_of(&launch);
    let mut app = App::new();
    app.add_plugins(capture::windowless(DefaultPlugins));
    // The seat runs the window's frames in its requests: nothing needs waking.
    shared(&mut app, launch, None, look);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::ZERO,
    ));
    capture::install::<Camera2d>(&mut app, size);
    app.insert_resource(seat::Desktop(size))
        .add_systems(Update, seat::desktop.after(look::keys).before(look::fit));
    app
}

/// The look the owner keeps for every table, and where it is kept: in Campaign's private
/// data folder, whatever folder the table's store is in. Where the folder cannot be named,
/// the look is kept beside the store. Until one is kept there, the theme of the look kept
/// beside the store, where the window kept it before, carries over.
fn look_of(launch: &table::Launch) -> (look::Kept, look::Look) {
    let folder = campaign_table::private::data_folder().unwrap_or_else(|error| {
        eprintln!("The window keeps its look beside the table's store: {error}");
        launch.folder.clone()
    });
    let kept = look::Kept::in_folder(&folder);
    let look = kept.read_carrying(&launch.folder).unwrap_or_else(|error| {
        eprintln!("The window starts in its first look: {error}");
        look::Look::default()
    });
    (kept, look)
}

/// What the window is wherever it runs: its faces and marks, its look as it was kept, its
/// connection to the table, which `waker` wakes it for, what it draws and its composer.
fn shared(
    app: &mut App,
    launch: table::Launch,
    waker: Option<Waker>,
    (kept, look): (look::Kept, look::Look),
) {
    faces::Faces::add(app);
    draw::Marks::add(app);
    // Tab moves focus between the composer's fields and choices.
    app.add_plugins(bevy::input_focus::tab_navigation::TabNavigationPlugin);
    composer::Composer::add(app, drafts::Drafts::new(&launch.drafts, &launch.seat));
    tray::Rolling::add(app);
    sitting::Sitting::add(app, launch.sitting);
    journal::Journal::add(app, journal::Book::at(&launch.journal));
    selection::Selection::add(app);
    app.insert_resource(ClearColor(look.theme.palette().background))
        .insert_resource(look)
        .insert_resource(kept)
        .insert_resource(reading::Reading::default())
        .insert_resource(reading::Kept::at(&launch.reading))
        .insert_resource(shown::Shown::default())
        .insert_resource(table::Table::join(launch, waker))
        .add_systems(Startup, draw::frame)
        // A chord types nothing into the field with focus.
        .add_systems(
            PreUpdate,
            chords::untyped
                .after(bevy::input::InputSystems)
                .before(bevy::input_focus::InputFocusSystems::Dispatch),
        )
        .add_systems(
            Update,
            (
                draw::hear,
                tray::arrive,
                reading::arrive,
                look::keys,
                sitting::keys,
                look::fit,
                reading::keys,
                tray::progress,
                draw::paint,
                draw::draw,
                sitting::panel,
                tray::animate,
                draw::edge,
                reading::moment,
                reading::follow,
                look::keep,
            )
                .chain(),
        )
        .add_systems(
            PostUpdate,
            reading::settle.after(bevy::ui::UiSystems::Layout),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::message::Messages;
    use bevy::window::{RequestRedraw, WindowFocused, WindowOccluded, WindowResized};
    use std::time::Instant;

    #[test]
    fn the_window_goes_on_drawing_for_a_moment_after_it_changes_size_comes_back_or_is_uncovered() {
        let start = Instant::now();
        let mut app = App::new();
        app.add_message::<WindowResized>()
            .add_message::<WindowFocused>()
            .add_message::<WindowOccluded>()
            .add_message::<RequestRedraw>()
            .insert_resource(Time::<Real>::new(start))
            .add_systems(Update, redrawn);
        // Whether a frame `at` milliseconds after the start asks for another.
        let asks = |app: &mut App, at: u64| {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .update_with_instant(start + Duration::from_millis(at));
            app.update();
            app.world()
                .resource::<Messages<RequestRedraw>>()
                .iter_current_update_messages()
                .count()
                > 0
        };
        assert!(!asks(&mut app, 10), "An idle window sleeps");
        let window = Entity::PLACEHOLDER;
        for (at, what) in [(1000, "comes back"), (3000, "resized"), (5000, "uncovered")] {
            let world = app.world_mut();
            match what {
                "comes back" => {
                    world.write_message(WindowFocused {
                        window,
                        focused: true,
                    });
                }
                "resized" => {
                    world.write_message(WindowResized {
                        window,
                        width: 3072.0,
                        height: 1728.0,
                    });
                }
                _ => {
                    world.write_message(WindowOccluded {
                        window,
                        occluded: false,
                    });
                }
            }
            assert!(asks(&mut app, at), "{what}");
            assert!(asks(&mut app, at + 400), "{what}, 400 ms on");
            assert!(
                !asks(&mut app, at + 600),
                "{what}, 600 ms on: it sleeps again"
            );
        }
    }

    fn parsed(line: &str) -> Result<Options, String> {
        Options::parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn the_window_starts_on_its_launch_file_and_an_agent_seat_takes_a_size_no_smaller_than_it_supports()
     {
        assert_eq!(
            parsed("--launch a.window"),
            Ok(Options {
                launch: "a.window".into(),
                seat: None,
                woken: true,
            })
        );
        assert_eq!(
            parsed("--launch a.window --agent-seat --socket s --seat-size 1920x1080"),
            Ok(Options {
                launch: "a.window".into(),
                seat: Some(SeatOptions {
                    socket: Some("s".into()),
                    size: UVec2::new(1920, 1080)
                }),
                woken: true,
            })
        );
        assert_eq!(
            parsed("--launch a.window --agent-seat --seat-size 1279x720"),
            Err("The window supports 1280\u{d7}720 and larger, not 1279x720.".to_owned())
        );
        assert!(parsed("--agent-seat").is_err(), "The launch file is needed");
    }

    #[test]
    fn the_window_on_a_display_is_woken_by_the_table_unless_the_route_s_control_turns_its_waker_off()
     {
        assert!(
            parsed("--launch a.window").unwrap().woken,
            "The window the console opens is woken"
        );
        assert!(
            !parsed("--launch a.window --without-waker").unwrap().woken,
            "The control runs without the waker"
        );
        assert_eq!(
            parsed("--launch a.window --agent-seat --without-waker"),
            Err(
                "--without-waker is for the window on a display: the agent seat runs the \
                 window's frames itself. "
                    .to_owned()
                    + USAGE
            )
        );
    }
}
