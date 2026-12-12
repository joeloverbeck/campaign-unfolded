//! The table's clock: the system's, or a manual one that stands still until it is moved.
//! The table reads it to measure silences and to date the owner's diagnostics; nothing
//! at the table changes because it moves.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

    /// Now, in whole seconds since the Unix epoch, as the owner's records date things.
    pub fn unix_seconds(&self) -> u64 {
        self.since_epoch().as_secs()
    }

    /// Now, in milliseconds since the Unix epoch.
    pub fn unix_millis(&self) -> u64 {
        u64::try_from(self.since_epoch().as_millis()).unwrap_or(u64::MAX)
    }

    /// How long after the Unix epoch now is; nothing, for a clock set before it.
    fn since_epoch(&self) -> Duration {
        self.wall()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
    }
}
