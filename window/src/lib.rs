//! Campaign's window: the owner's own seat at the running table, shown as the selected
//! direction draws it. The console's `/window` starts it with the launch file it wrote;
//! the window joins the table with that file's credential and plays the owner's seat, so
//! the console does not, until the window closes. It shows the conversation, in the theme
//! and at the text size the owner chooses from its rail and keyboard; it takes no other
//! input yet. With `--agent-seat` it sits an agent at the same window without a display,
//! through the shared agent seat.

pub mod draw;
pub mod faces;
pub mod look;
pub mod seat;
pub mod shown;
pub mod table;
pub mod theme;

use bevy::prelude::*;
use bevy::window::WindowResizeConstraints;
use std::path::PathBuf;
use std::time::Duration;
use unfolded_tabletop::capture;
use unfolded_tabletop::seat::start::{self, Start};

/// How the window was asked to start.
#[derive(Debug, PartialEq)]
pub struct Options {
    pub launch: PathBuf,
    /// Sit an agent at the window without a display, held on this socket when one is given.
    pub seat: Option<SeatOptions>,
}

#[derive(Debug, PartialEq)]
pub struct SeatOptions {
    pub socket: Option<PathBuf>,
    pub size: UVec2,
}

pub const USAGE: &str = "Usage: campaign-window --launch FILE [--agent-seat [--socket PATH] \
                         [--seat-size WIDTHxHEIGHT]]";

impl Options {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut launch = None;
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
        Ok(Self {
            launch,
            seat: seated.then_some(SeatOptions { socket, size }),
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
            let mut app = window(launch);
            app.run();
            Ok(())
        }
        Some(seat) => START.run(seat.socket.as_deref(), || {
            let app = seated(launch, seat.size);
            Ok(start::Table::new(app, seat::Seated))
        }),
    }
}

/// The window on the owner's desktop.
fn window(launch: table::Launch) -> App {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: format!("{} \u{2014} Campaign", launch.seat),
            resolution: (1440, 900).into(),
            resize_constraints: WindowResizeConstraints {
                min_width: draw::SMALLEST.x as f32,
                min_height: draw::SMALLEST.y as f32,
                ..default()
            },
            ..default()
        }),
        ..default()
    }));
    app.add_plugins(unfolded_tabletop::window_size::WindowSizeLogPlugin);
    shared(&mut app, launch);
    app
}

/// The window without a display, for the agent seat, at `size` logical pixels.
fn seated(launch: table::Launch, size: UVec2) -> App {
    let mut app = App::new();
    app.add_plugins(capture::windowless(DefaultPlugins));
    shared(&mut app, launch);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::ZERO,
    ));
    capture::install::<Camera2d>(&mut app, size);
    app
}

/// What the window is wherever it runs: its faces and marks, its look as it was kept, its
/// connection to the table and what it draws.
fn shared(app: &mut App, launch: table::Launch) {
    faces::Faces::add(app);
    draw::Marks::add(app);
    let kept = look::Kept::in_folder(&launch.folder);
    let look = kept.read().unwrap_or_else(|error| {
        eprintln!("The window starts in its first look: {error}");
        look::Look::default()
    });
    app.insert_resource(ClearColor(look.theme.palette().background))
        .insert_resource(look)
        .insert_resource(kept)
        .insert_resource(shown::Shown::default())
        .insert_resource(table::Table::join(launch))
        .add_systems(Startup, draw::frame)
        .add_systems(
            Update,
            (
                draw::hear,
                look::keys,
                draw::paint,
                draw::draw,
                draw::follow,
                look::keep,
            )
                .chain(),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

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
                seat: None
            })
        );
        assert_eq!(
            parsed("--launch a.window --agent-seat --socket s --seat-size 1920x1080"),
            Ok(Options {
                launch: "a.window".into(),
                seat: Some(SeatOptions {
                    socket: Some("s".into()),
                    size: UVec2::new(1920, 1080)
                })
            })
        );
        assert_eq!(
            parsed("--launch a.window --agent-seat --seat-size 1279x720"),
            Err("The window supports 1280\u{d7}720 and larger, not 1279x720.".to_owned())
        );
        assert!(parsed("--agent-seat").is_err(), "The launch file is needed");
    }
}
