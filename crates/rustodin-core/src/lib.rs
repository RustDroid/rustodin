//! Types shared by every Rustodin crate.
//!
//! Nothing here performs I/O. The crate describes what a device and a firmware
//! package *are*, how sure we are about each fact, and which operations may
//! follow one another.

pub mod catalog;
pub mod facts;
pub mod format;
pub mod i18n;
pub mod model;
pub mod privacy;
pub mod slot;
pub mod state;
pub mod version;

pub use facts::{
    Confidence, ConnectionMode, DeviceFact, DeviceProfile, FirmwareFact, Source, Sourced,
};
pub use i18n::Lang;
pub use model::ModelNumber;
pub use privacy::Sanitizer;
pub use slot::{FirmwareKind, Slot};
pub use state::{AppState, InvalidTransition, StateMachine, Transition};
pub use version::{FirmwareVersion, model_in_old_version};
