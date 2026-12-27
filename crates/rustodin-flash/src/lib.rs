//! Prepares, rehearses and runs a flash.
//!
//! The order is fixed: every image is opened, locked and decoded to the end
//! *before* the first byte is written, so that a damaged file is found while
//! the device is still untouched.

mod engine;
mod plan;
mod rate;

pub use engine::{Progress, Summary, run};
pub use plan::{FlashItem, FlashPlan, prepare};
pub use rate::RateMeter;
