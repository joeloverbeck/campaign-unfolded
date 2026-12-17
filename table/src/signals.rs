//! The signals that end a sitting: an interrupt, the terminal's hang-up and a stop. They are
//! caught, not blocked: a handler writes each to a pipe that closes in every program the
//! sitting starts, and a thread of the sitting's own reads them and wakes the running table
//! ([`crate::Running::sit`]). A blocked signal would be held from the programs the sitting
//! starts too, which inherit the mask.

use crate::running::Wake;
use crate::supervisor::Told;
use std::sync::atomic::{AtomicI32, Ordering};

/// The signals that end a sitting, as they arrive: the reading end of the pipe their
/// handler writes each one to.
pub struct Signals(std::fs::File);

/// The writing end of the pipe that the signals that end a sitting are written to.
static SIGNALLED: AtomicI32 = AtomicI32::new(-1);

/// Write the signal that arrived to the pipe, for [`Signals::tell`] to read.
extern "C" fn signalled(signal: libc::c_int) {
    let byte = u8::try_from(signal).unwrap_or(u8::MAX);
    // SAFETY: `write` is async-signal-safe, and the pipe outlives the program.
    unsafe {
        libc::write(
            SIGNALLED.load(Ordering::Relaxed),
            std::ptr::from_ref(&byte).cast(),
            1,
        );
    }
}

/// Catch the signals that end a sitting: an interrupt, the terminal's hang-up and a stop.
/// Each is kept until [`Signals::tell`] passes it on. A program the sitting starts has
/// none of this: a caught signal is reset there to what it does by default, and no signal
/// is held from it.
pub fn catch_signals() -> Result<Signals, String> {
    let cannot = |what: &str| format!("cannot {what} the signals that end a sitting");
    let mut ends = [0; 2];
    // SAFETY: `ends` is a place for two descriptors.
    if unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
        return Err(cannot("hear"));
    }
    // SAFETY: the reading end was just opened and nothing else owns it.
    let reading = unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(ends[0]) };
    // Only the writing end needs not to block: a full pipe already holds a signal.
    // SAFETY: a plain change to a descriptor this call opened.
    unsafe { libc::fcntl(ends[0], libc::F_SETFL, 0) };
    SIGNALLED.store(ends[1], Ordering::Relaxed);
    for signal in [libc::SIGINT, libc::SIGHUP, libc::SIGTERM] {
        // SAFETY: `action` is initialised and its handler is async-signal-safe.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = signalled as extern "C" fn(libc::c_int) as libc::sighandler_t;
            action.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut action.sa_mask);
            if libc::sigaction(signal, &action, std::ptr::null_mut()) != 0 {
                return Err(cannot("catch"));
            }
        }
    }
    Ok(Signals(reading))
}

impl Signals {
    /// Tell the running table, through `wake`, of each of these signals as it arrives.
    pub fn tell(self, wake: Wake) {
        let mut reading = self.0;
        std::thread::spawn(move || {
            let mut byte = [0];
            while std::io::Read::read_exact(&mut reading, &mut byte).is_ok() {
                wake.tell(Told::Signal(i32::from(byte[0])));
            }
        });
    }
}
