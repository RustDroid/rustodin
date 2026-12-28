//! Keeps the computer from falling asleep, which would cut the connection in
//! the middle of a write.

use keepawake::{Builder, Error, KeepAwake};

/// The computer does not fall asleep by itself while the result exists.
///
/// It has to be dropped on the thread that called this, because Windows ties
/// the request to the thread. Closing the lid can still suspend a laptop.
pub(crate) fn hold(reason: &str) -> Result<KeepAwake, Error> {
    Builder::default()
        .idle(true)
        // Only on Linux does this mean refusing a suspend somebody asks for.
        // Windows would enter the away mode of media centers instead.
        .sleep(cfg!(target_os = "linux"))
        .reason(reason)
        .app_name("Rustodin")
        .app_reverse_domain("io.github.rustodin")
        .create()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::process::Command;
    use std::thread;
    use std::time::Duration;

    /// Whether the system itself lists the request. `None` when it does not
    /// answer, as Windows does without administrator rights.
    fn listed(reason: &str) -> Option<bool> {
        let (program, args, mark) = if cfg!(windows) {
            // Windows shows the program and not the reason.
            ("powercfg", &["/requests"][..], "rustodin_app")
        } else if cfg!(target_os = "macos") {
            ("pmset", &["-g", "assertions"][..], reason)
        } else {
            ("systemd-inhibit", &["--list", "--no-pager"][..], reason)
        };
        let output = Command::new(program).args(args).output().ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        output.status.success().then(|| text.contains(mark))
    }

    #[test]
    fn the_system_knows_about_the_request_until_it_is_dropped() {
        let reason = "Rustodin test";
        let awake = match hold(reason) {
            Ok(awake) => awake,
            // A container has no service to ask.
            Err(_) if cfg!(target_os = "linux") => return,
            Err(error) => panic!("{error}"),
        };
        let Some(during) = listed(reason) else { return };
        assert!(during, "the system does not list the request");
        drop(awake);
        let gone = (0..40).any(|_| {
            thread::sleep(Duration::from_millis(50));
            listed(reason) == Some(false)
        });
        assert!(gone, "the request outlived the guard");
    }
}
