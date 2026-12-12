//! Campaign Unfolded's text table: one original scene, played by the owner at a console
//! and by agent sessions through seat-bound tools, at the same headless table.

pub mod admission;
pub mod boundary;
pub mod bridge;
mod console;
pub mod handing;
mod key;
mod render;
mod running;
pub mod scene;
mod store;
mod table;

pub use console::Console;
pub use running::Running;
pub use store::{HandedOver, StoreError};
pub use table::{
    Act, Answer, Caller, Choice, Controller, Decision, Entry, Refused, SeatControl, Table, View,
    capitalized,
};
