//! The operation state machine.
//!
//! Every screen and every worker shares one [`StateMachine`]. A step that the
//! table below does not list is refused, so a bug in the interface cannot start
//! a second flash or close a window while a partition is being written.

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppState {
    #[default]
    Disconnected,
    Connected,
    Identifying,
    LoadingFirmware,
    Validating,
    Ready,
    Simulating,
    /// The user or the device has to do something before anything is written.
    Waiting,
    Preparing,
    Flashing,
    Verifying,
    Completed,
    Failed,
    /// A write started and did not finish. The device may not boot.
    RecoveryRequired,
}

use AppState::{
    Completed, Connected, Disconnected, Failed, Flashing, Identifying, LoadingFirmware, Preparing,
    Ready, RecoveryRequired, Simulating, Validating, Verifying, Waiting,
};

impl AppState {
    pub const ALL: [Self; 14] = [
        Disconnected,
        Connected,
        Identifying,
        LoadingFirmware,
        Validating,
        Ready,
        Simulating,
        Waiting,
        Preparing,
        Flashing,
        Verifying,
        Completed,
        Failed,
        RecoveryRequired,
    ];

    /// States that may directly follow this one.
    #[must_use]
    pub const fn successors(self) -> &'static [Self] {
        match self {
            Disconnected => &[Connected, LoadingFirmware, Validating, Simulating],
            Connected => &[
                Disconnected,
                Identifying,
                LoadingFirmware,
                Validating,
                Simulating,
                Waiting,
            ],
            Identifying => &[Connected, Disconnected, Validating, Failed],
            LoadingFirmware => &[Validating, Connected, Disconnected, Failed],
            Validating => &[Ready, Connected, Disconnected, Failed],
            Ready => &[
                Simulating,
                Waiting,
                Preparing,
                LoadingFirmware,
                Validating,
                Identifying,
                Connected,
                Disconnected,
            ],
            Simulating => &[Ready, Connected, Disconnected, Failed],
            // Nothing has been written yet, so leaving is still harmless.
            Waiting => &[Preparing, Failed, Connected, Disconnected],
            Preparing => &[Flashing, Failed, Disconnected],
            // From here on, stopping early always means recovery is needed.
            Flashing => &[Verifying, RecoveryRequired],
            Verifying => &[Completed, RecoveryRequired],
            Completed => &[
                Connected,
                Disconnected,
                Identifying,
                LoadingFirmware,
                Validating,
                Waiting,
            ],
            Failed => &[
                Connected,
                Disconnected,
                Identifying,
                LoadingFirmware,
                Validating,
                Waiting,
            ],
            RecoveryRequired => &[Connected, Disconnected],
        }
    }

    #[must_use]
    pub fn can_become(self, next: Self) -> bool {
        self.successors().contains(&next)
    }

    /// The device is being prepared or written: files are locked and the window
    /// must not close without a warning.
    #[must_use]
    pub const fn is_critical(self) -> bool {
        matches!(self, Preparing | Flashing | Verifying)
    }

    /// Some worker is running, so no other operation may start.
    #[must_use]
    pub const fn is_busy(self) -> bool {
        self.is_critical()
            || matches!(
                self,
                Identifying | LoadingFirmware | Validating | Simulating | Waiting
            )
    }

    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Disconnected => "state.disconnected",
            Connected => "state.connected",
            Identifying => "state.identifying",
            LoadingFirmware => "state.loading_firmware",
            Validating => "state.validating",
            Ready => "state.ready",
            Simulating => "state.simulating",
            Waiting => "state.waiting",
            Preparing => "state.preparing",
            Flashing => "state.flashing",
            Verifying => "state.verifying",
            Completed => "state.completed",
            Failed => "state.failed",
            RecoveryRequired => "state.recovery_required",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Transition {
    pub from: AppState,
    pub to: AppState,
    pub at: DateTime<Local>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the application cannot go from {from:?} to {to:?}")]
pub struct InvalidTransition {
    pub from: AppState,
    pub to: AppState,
}

#[derive(Debug, Clone, Default)]
pub struct StateMachine {
    state: AppState,
    history: Vec<Transition>,
}

impl StateMachine {
    const HISTORY_LIMIT: usize = 512;

    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub const fn state(&self) -> AppState {
        self.state
    }

    #[must_use]
    pub fn history(&self) -> &[Transition] {
        &self.history
    }

    /// Moves to `to`, or explains why that is not allowed. The state is
    /// unchanged on error.
    pub fn go(&mut self, to: AppState) -> Result<Transition, InvalidTransition> {
        let from = self.state;
        if !from.can_become(to) {
            return Err(InvalidTransition { from, to });
        }
        let transition = Transition {
            from,
            to,
            at: Local::now(),
        };
        self.state = to;
        if self.history.len() == Self::HISTORY_LIMIT {
            self.history.remove(0);
        }
        self.history.push(transition.clone());
        Ok(transition)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine_at(path: &[AppState]) -> StateMachine {
        let mut machine = StateMachine::new();
        for state in path {
            machine.go(*state).unwrap();
        }
        machine
    }

    #[test]
    fn a_full_flash_follows_the_expected_path() {
        let machine = machine_at(&[
            Connected,
            Identifying,
            Connected,
            LoadingFirmware,
            Validating,
            Ready,
            Simulating,
            Ready,
            Preparing,
            Flashing,
            Verifying,
            Completed,
            Connected,
        ]);
        assert_eq!(machine.state(), Connected);
        assert_eq!(machine.history().len(), 13);
    }

    #[test]
    fn flashing_is_reachable_only_through_preparing() {
        for state in AppState::ALL {
            // From the analysis, or from the wait for a sideload.
            assert_eq!(
                state.can_become(Preparing),
                matches!(state, Ready | Waiting),
                "{state:?} -> Preparing"
            );
            assert_eq!(
                state.can_become(Flashing),
                state == Preparing,
                "{state:?} -> Flashing"
            );
        }
    }

    #[test]
    fn an_interrupted_write_can_only_end_in_recovery() {
        for state in [Flashing, Verifying] {
            assert!(state.can_become(RecoveryRequired));
            for harmless in [Failed, Connected, Disconnected, Ready] {
                assert!(!state.can_become(harmless), "{state:?} -> {harmless:?}");
            }
        }
    }

    #[test]
    fn an_invalid_step_is_refused_and_changes_nothing() {
        let mut machine = machine_at(&[Connected]);
        let error = machine.go(Flashing).unwrap_err();
        assert_eq!(
            error,
            InvalidTransition {
                from: Connected,
                to: Flashing
            }
        );
        assert_eq!(machine.state(), Connected);
        assert_eq!(machine.history().len(), 1);
    }

    #[test]
    fn every_state_is_reachable_and_has_a_way_out() {
        let mut seen = vec![Disconnected];
        let mut index = 0;
        while index < seen.len() {
            for next in seen[index].successors() {
                if !seen.contains(next) {
                    seen.push(*next);
                }
            }
            index += 1;
        }
        assert_eq!(seen.len(), AppState::ALL.len());
        assert!(AppState::ALL.iter().all(|s| !s.successors().is_empty()));
        assert!(AppState::ALL.iter().all(|s| !s.can_become(*s)));
    }

    #[test]
    fn history_is_bounded() {
        let mut machine = StateMachine::new();
        for _ in 0..600 {
            machine.go(Connected).unwrap();
            machine.go(Disconnected).unwrap();
        }
        assert_eq!(machine.history().len(), StateMachine::HISTORY_LIMIT);
    }
}
