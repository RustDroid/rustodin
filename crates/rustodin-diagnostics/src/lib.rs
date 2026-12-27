//! Turns failures into explanations a person can act on.

mod codes;
mod diagnosis;
mod mapping;
mod report;
mod texts;

pub use codes::{ErrorCode, Retry, Severity};
pub use diagnosis::{DeviceCondition, Diagnosis, Stage};
pub use mapping::Coded;
pub use report::SupportReport;
pub use texts::ErrorText;
