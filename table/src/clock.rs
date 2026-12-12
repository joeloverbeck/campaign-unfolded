//! The table's clock: the system's, or a manual one that stands still until it is moved.
//! The table reads it to measure silences and to date the owner's diagnostics; nothing
//! at the table changes because it moves.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Debug, Default)]
pub struct Clock(Option<Arc<Mutex<(Instant, SystemTime)>>>);

impl Clock {
    /// The system's clock.
    pub fn system() -> Self {
        Self(None)
    }

    /// A clock that shows the moment it was made until [`advance`](Self::advance) moves
    /// it on.
    pub fn manual() -> Self {
        Self(Some(Arc::new(Mutex::new((
            Instant::now(),
            SystemTime::now(),
        )))))
    }

    /// Move a manual clock on by `by`, and every clone of it.
    ///
    /// # Panics
    ///
    /// The system's clock is not moved by hand.
    pub fn advance(&self, by: Duration) {
        let manual = self
            .0
            .as_ref()
            .expect("Only a manual clock is moved by hand");
        let mut shown = manual.lock().expect("Not poisoned");
        shown.0 += by;
        shown.1 += by;
    }

    /// Now, to measure how long something took.
    pub fn now(&self) -> Instant {
        self.0.as_ref().map_or_else(Instant::now, |manual| {
            manual.lock().expect("Not poisoned").0
        })
    }

    /// Now, as a date.
    pub fn wall(&self) -> SystemTime {
        self.0.as_ref().map_or_else(SystemTime::now, |manual| {
            manual.lock().expect("Not poisoned").1
        })
    }
}
