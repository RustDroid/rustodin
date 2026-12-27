//! Starts the graphical interface.

// Without this, Windows opens a console window next to the program.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

use eframe::egui::{IconData, ViewportBuilder};
use rustodin_ui::{ICON, Rustodin};

fn main() -> ExitCode {
    let icon = eframe::icon_data::from_png_bytes(ICON).unwrap_or_else(|_| IconData::default());
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Rustodin")
            // Matches the .desktop file, so that Linux shows the right icon.
            .with_app_id("rustodin")
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([860.0, 600.0])
            .with_icon(icon),
        ..eframe::NativeOptions::default()
    };
    match eframe::run_native(
        "Rustodin",
        options,
        Box::new(|cc| Ok(Box::new(Rustodin::for_user(&cc.egui_ctx)))),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Rustodin: {error}");
            // There is no console on Windows and no window to show this in.
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Rustodin")
                .set_description(error.to_string())
                .show();
            ExitCode::FAILURE
        }
    }
}
