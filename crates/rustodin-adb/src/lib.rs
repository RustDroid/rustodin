//! Client for the ADB server that is already running on this computer.
//!
//! Rustodin talks to the server over its local TCP port instead of taking over
//! the USB interface, so it never competes with Android Studio or a terminal,
//! and never handles the ADB authorization keys.

mod client;
mod download;
mod identify;
mod program;
mod sideload;

pub use client::{AdbDevice, AdbError, AdbState, Client, RebootTarget};
pub use download::{Release, TERMS, download, release};
pub use identify::{parse_battery, parse_properties, parse_storage, profile_from};
pub use program::{find_program, start_server};
pub use sideload::{InstallLog, SideloadEnd, Sideloaded, installed};
