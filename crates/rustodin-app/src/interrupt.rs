//! Keeps the program alive until a write is over.
//!
//! A phone with a partition written by half may not start. Ctrl+C, a closed
//! terminal and a request to end the program wait for the end of the write.
//! Before and after it they work as in any other program.
//!
//! Windows ends a program by itself soon after its console window is closed, so
//! there only Ctrl+C and Ctrl+Break can wait.

use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rustodin_core::AppState;

/// Whether a device is being written. The lock is also what makes ending the
/// program and beginning to write exclude each other.
static WRITING: Mutex<bool> = Mutex::new(false);

fn writing() -> MutexGuard<'static, bool> {
    WRITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Called with every new state, before anything is done in it.
pub(crate) fn follow(state: AppState) {
    *writing() = matches!(state, AppState::Flashing | AppState::Verifying);
}

/// Makes requests to end the program wait while a device is being written.
/// `held` is called for each request that has to wait, on another thread.
pub fn protect_writes(held: impl Fn() + Send + 'static) -> io::Result<()> {
    watch(move |obey| {
        let guard = writing();
        if *guard {
            drop(guard);
            held();
        } else {
            // Holding the lock, so that no write begins meanwhile.
            obey();
        }
    })
}

#[cfg(unix)]
fn watch(decide: impl Fn(&dyn Fn()) + Send + 'static) -> io::Result<()> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGTSTP};
    use signal_hook::iterator::Signals;
    use signal_hook::low_level::emulate_default_handler;

    // The last one is Ctrl+Z. A device does not wait forever for the next block.
    let mut signals = Signals::new([SIGINT, SIGTERM, SIGHUP, SIGQUIT, SIGTSTP])?;
    std::thread::Builder::new()
        .name("signals".to_owned())
        .spawn(move || {
            for signal in signals.forever() {
                decide(&|| {
                    // It only fails for signals that are not in the list above.
                    let _ = emulate_default_handler(signal);
                });
            }
        })?;
    Ok(())
}

#[cfg(windows)]
fn watch(decide: impl Fn(&dyn Fn()) + Send + 'static) -> io::Result<()> {
    /// What shells report for a program that ended with Ctrl+C.
    const INTERRUPTED: i32 = 130;
    ctrlc::set_handler(move || decide(&|| std::process::exit(INTERRUPTED)))
        .map_err(io::Error::other)
}
