//! The graphical interface.
//!
//! It only draws what `rustodin-app` reports and sends commands to it. The
//! application runs on its own thread, so the window never waits for a device
//! or a file.

mod desktop;
mod dialogs;
mod files;
mod gui;
mod icon;
mod motion;
mod palette;
mod screen;
mod tasks;
mod theme;
mod views;
mod widgets;
mod worker;

pub use gui::{Page, Rustodin, SideTab};
pub use worker::{Command, Worker};

/// Icon of the window and of the About section.
pub const ICON: &[u8] = include_bytes!("../../../assets/icons/rustodin-128.png");
