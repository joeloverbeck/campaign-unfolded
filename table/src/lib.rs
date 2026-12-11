//! Campaign Unfolded's text table: one original scene, played by the owner at a console
//! and by agent sessions through seat-bound tools, at the same headless table.

pub mod bridge;
mod console;
mod key;
mod render;
pub mod scene;
mod store;
mod table;

pub use console::Console;
pub use store::StoreError;
pub use table::{Caller, Choice, Decision, Entry, Refused, Table, View};
