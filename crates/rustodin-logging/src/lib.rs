//! Structured operation log.
//!
//! Records keep a translation key and arguments instead of finished text, so
//! the same log can be read in either language and in simple or technical form.
//! Everything that leaves the program passes through the sanitizer.

mod export;
mod hub;
mod record;

pub use export::{export_json, export_text};
pub use hub::{LogHub, LogView};
pub use record::{Filter, Level, LogRecord, Module, RecordBuilder};
