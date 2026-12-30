//! Firmware Compatibility Engine.
//!
//! Every check states what it compared and what it could not know. The verdict
//! is the worst answer among them, and an answer nobody could give is never
//! counted as a good one.
//!
//! A green verdict means "no known reason against it", not "this cannot fail".

mod checks;
mod mapping;
mod report;

pub use checks::{CheckId, Context, DeviceIdentity, evaluate};
pub use mapping::{Mapping, Planned, map_images};
pub use report::{Check, Exception, Outcome, Report, Verdict};
