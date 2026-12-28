//! What Rustodin keeps between sessions. Everything is a readable JSON file in
//! one folder on this computer; nothing is sent anywhere.

mod history;
mod library;
mod paths;
mod settings;
mod store;

pub use history::{HistoryEntry, Operation, OperationResult};
pub use library::{Library, LibraryEntry};
pub use paths::Paths;
pub use settings::{Accent, Settings, Theme};
pub use store::{DeviceLock, Storage, StorageError};
