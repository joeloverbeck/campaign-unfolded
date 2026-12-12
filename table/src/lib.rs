//! Campaign Unfolded's text table: one original scene, played by the owner at a console
//! and by agent sessions through seat-bound tools, at the same headless table.

pub mod bridge;
mod console;
mod key;
mod render;
mod running;
pub mod scene;
mod store;
mod table;

pub use console::Console;
pub use running::Running;
pub use store::{HandedOver, StoreError};
pub use table::{Caller, Choice, Decision, Entry, Refused, Table, View};
