//! The guides that ship inside the program.
//!
//! They are Markdown files in `guides/<language>/`, readable on GitHub and
//! embedded at build time, so the Guide tab works without a connection.

mod catalog;
mod diagram;
mod markdown;

pub use catalog::{Category, Guide, all, find, search};
pub use diagram::{Diagram, Edge};
pub use markdown::{Block, NoteKind, Span, Target};
