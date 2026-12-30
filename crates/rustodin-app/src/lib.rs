//! The application itself, without a window.
//!
//! [`App`] owns the state machine, the selected firmware, the device and the
//! open session. The graphical interface runs it on a worker thread and the
//! command line calls it directly, so both follow exactly the same rules.

mod app;
mod awake;
mod comparison;
mod device;
mod events;
mod firmware;
mod interrupt;
mod operations;
mod sideload;
mod snapshot;

pub use app::{App, Sink};
pub use comparison::{ComparisonRow, Relation};
pub use device::{Found, scan_devices, scan_usb};
pub use events::{Event, FlashOptions, OperationReport, ProgressUpdate, StepOutcome, StepReport};
pub use interrupt::protect_writes;
pub use sideload::SideloadBlocker;
pub use snapshot::{Doubtful, DoubtfulFile, SlotView, Snapshot};

/// Version of the program, as shown in reports.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
