//! Campaign Unfolded's text table: one original scene, played by the owner at a console
//! and by agent sessions through seat-bound tools, at the same headless table.

pub mod admission;
pub mod arrangement;
pub mod beats;
pub mod boundary;
pub mod bridge;
pub mod check;
pub mod clients;
mod clock;
mod console;
pub mod handing;
mod key;
pub mod opening;
mod others;
mod places;
pub mod private;
pub mod rehearsal;
mod render;
mod running;
pub mod runtime;
pub mod scene;
pub mod seat_windows;
pub mod signals;
pub mod sitting;
mod store;
pub mod supervisor;
mod table;
pub mod transcript;
pub mod waits;

pub use clock::Clock;
pub use console::{Console, Resume, Windowing};
pub use render::{Parting, noticed_by, parting};
pub use running::{Running, Unclaimed, Wake};
pub use scene::Briefing;
pub use store::{HandedOver, StoreError};
pub use table::{
    Act, Again, Answer, Caller, Choice, Controller, Controls, Decision, Entry, Kind, Lapse,
    NotSaid, Presence, Refused, SeatControl, SeatPresence, Table, View, capitalized,
};
